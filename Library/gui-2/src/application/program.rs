// What a GUI program is to the library.
//
// A frame takes its input in steps, one for each event that does something, so
// that each event sees what the ones before it did. In each step, `input` makes
// messages, and `update` applies them, with any that they send in turn. After
// the last step, `view` describes what the frame shows.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use graphics::{Frame, Gpu};

use crate::application::settings::{CommonSettings, Settings};
use crate::core::interface::{Context, Ui};
use crate::core::tree::Tree;
use crate::platform::input_devices::Devices;

pub trait Program {
    type Message: Clone + 'static;

    fn title(&self) -> String;

    // Called once a step. The frame's delta, `Ui::delta`, comes in its last
    // step, and is 0 before it.
    fn input(&self, _ui: &Ui) -> Vec<Self::Message> {
        Vec::new()
    }

    fn update(&mut self, message: Self::Message, ui: &mut Context<Self::Message>);

    // Called once a frame, after its steps.
    fn view(&self, ui: &Ui) -> Tree;

    // Called once, before the first frame.
    fn prepare(&mut self, _gpu: &mut Gpu) -> windows_core::Result<()> {
        Ok(())
    }

    // Draws over white, and under the interface.
    fn render(&mut self, _gpu: &mut Gpu, _frame: &Frame) -> windows_core::Result<()> {
        Ok(())
    }

    // What scripts save and check, as a JSON object.
    fn state(&self) -> json::Value {
        json::Value::Object(Vec::new())
    }

    // Does a script's Program step.
    fn script(&mut self, step: &json::Value) -> Result<(), String> {
        Err(format!("This program has no Program steps, but got {}.", step.to_json()))
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub name: &'static str,
    // The program's folder: env!("CARGO_MANIFEST_DIR").
    pub folder: &'static str,
    // Whether the program reads the gamepads. Their readings then count for the
    // input latency.
    pub gamepad: bool,
    // The program's own arguments.
    pub arguments: &'static [&'static str],
}

impl Options {
    pub fn new(name: &'static str, folder: &'static str) -> Self {
        Self {
            name,
            folder,
            gamepad: false,
            arguments: &[],
        }
    }

    pub fn gamepad(mut self) -> Self {
        self.gamepad = true;
        self
    }

    pub fn arguments(mut self, arguments: &'static [&'static str]) -> Self {
        self.arguments = arguments;
        self
    }
}

// What a test program's card says is wrong, like with a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub message: String,
}

pub struct Startup {
    pub settings: Settings,
    pub common: CommonSettings,
    // Where the program reads and writes its files: a script's output folder in
    // a scripted run, so that scripts never change its files.
    pub data_folder: PathBuf,
    pub scripted: bool,
    pub arguments: Vec<String>,
    // For programs that show the devices themselves, or run their motors. Each
    // frame's readings are there when the program's messages are applied. None
    // in a scripted run, and with --no-input.
    pub devices: Option<Rc<RefCell<Devices>>>,
    pub(crate) notices: Vec<Notice>,
}

impl Startup {
    pub fn new(mut settings: Settings, data_folder: &Path, scripted: bool) -> Startup {
        let common = CommonSettings::read(&mut settings);
        Startup {
            settings,
            common,
            data_folder: data_folder.to_path_buf(),
            scripted,
            arguments: Vec::new(),
            devices: None,
            notices: Vec::new(),
        }
    }

    pub fn for_tests(settings: &str, data_folder: &Path) -> Startup {
        Startup::new(Settings::from_text(settings), data_folder, true)
    }

    pub fn notify(&mut self, title: &str, message: &str) {
        self.notices.push(Notice {
            title: title.to_string(),
            message: message.to_string(),
        });
    }

    pub(crate) fn take_notices(&mut self) -> Vec<Notice> {
        let mut notices: Vec<Notice> = self
            .settings
            .problems()
            .iter()
            .map(|problem| Notice {
                title: "Settings.json".to_string(),
                message: problem.clone(),
            })
            .collect();
        notices.append(&mut self.notices);
        notices
    }
}

#[derive(Clone, Debug, Default)]
pub struct Arguments {
    pub display: String,
    pub no_activate: bool,
    pub no_input: bool,
    // Overrides the ReflexBoost setting.
    pub reflex_boost: Option<bool>,
    pub script: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub own: Vec<String>,
}

impl Arguments {
    pub fn parse(arguments: impl IntoIterator<Item = String>, own: &[&str]) -> Result<Arguments, String> {
        let mut parsed = Arguments::default();
        let mut display = None;
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let mut value = |name: &str| arguments.next().ok_or_else(|| format!("{name} needs a value after it."));
            match argument.as_str() {
                "--display" => display = Some(value("--display")?),
                "--no-activate" => parsed.no_activate = true,
                "--no-input" => parsed.no_input = true,
                "--reflex-boost" => {
                    parsed.reflex_boost = Some(match value("--reflex-boost")?.to_ascii_lowercase().as_str() {
                        "on" => true,
                        "off" => false,
                        other => return Err(format!("--reflex-boost takes on or off, not {other}.")),
                    })
                }
                "--script" => parsed.script = Some(PathBuf::from(value("--script")?)),
                "--output" => parsed.output = Some(PathBuf::from(value("--output")?)),
                other if own.contains(&other) => parsed.own.push(other.to_string()),
                other => {
                    return Err(format!(
                        "Unknown argument {other}. Every program takes --display <identifier>, --no-activate, --no-input, --reflex-boost <on or off>, and --script <path> with --output <folder>."
                    ));
                }
            }
        }
        if parsed.script.is_some() != parsed.output.is_some() {
            return Err("--script and --output go together.".to_string());
        }
        parsed.display = display.ok_or("--display <identifier> is missing. IdentifyDisplays prints the displays' identifiers.")?;
        Ok(parsed)
    }
}
