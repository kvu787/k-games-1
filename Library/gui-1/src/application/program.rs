use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use graphics::{Frame, Gpu};

use crate::application::settings::{CommonSettings, Settings};
use crate::core::interface::{Context, Ui};
use crate::core::tree::Tree;
use crate::design::theme::ThemeKind;
use crate::platform::input_devices::Devices;
use crate::widgets::info_bar::Severity;

pub trait Program {
    type Message: Clone + 'static;

    fn title(&self) -> String;

    // Called once a step (see core/interface.rs), after the widgets' messages
    // and before any is applied. `Ui::delta` is 0 before the frame's last
    // step, so a simulation that's ticked here moves once a frame, as long as
    // a tick of no time moves nothing.
    fn input(&self, _ui: &Ui) -> Vec<Self::Message> {
        Vec::new()
    }

    fn update(&mut self, message: Self::Message, ui: &mut Context<Self::Message>);

    // Called once a step, after its messages are applied.
    fn view(&self, ui: &mut Ui) -> Tree<Self::Message>;

    // Called once, before the first frame.
    fn prepare(&mut self, _gpu: &mut Gpu) -> windows_core::Result<()> {
        Ok(())
    }

    // Draws under the interface. The frame is cleared to the theme's
    // background.
    fn render(&mut self, _gpu: &mut Gpu, _frame: &Frame) -> windows_core::Result<()> {
        Ok(())
    }

    // What scripts save and check: an object.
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
    // env!("CARGO_MANIFEST_DIR"), which has Settings.json.
    pub folder: &'static str,
    // Whether gamepads' input reaches the program.
    pub gamepad: bool,
    // The program's own arguments, which `Startup::arguments` has if they're
    // given.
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

// Shows under the app bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub severity: Severity,
    pub title: String,
    pub message: String,
}

pub struct Startup {
    pub settings: Settings,
    // As the command line overrides them.
    pub common: CommonSettings,
    // The program's folder, or a script's output folder, so that scripts never
    // change the program's files.
    pub data_folder: PathBuf,
    pub scripted: bool,
    pub arguments: Vec<String>,
    // For programs that show the devices or run gamepads' motors. None in a
    // scripted run, and with --no-input.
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

    pub fn notify(&mut self, severity: Severity, title: &str, message: &str) {
        self.notices.push(Notice {
            severity,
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
                severity: Severity::Warning,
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
    pub theme: Option<ThemeKind>,
    pub no_input: bool,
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
                "--theme" => parsed.theme = Some(choose("--theme", value("--theme")?, &[ThemeKind::Light, ThemeKind::Dark], ThemeKind::name)?),
                "--no-input" => parsed.no_input = true,
                "--script" => parsed.script = Some(PathBuf::from(value("--script")?)),
                "--output" => parsed.output = Some(PathBuf::from(value("--output")?)),
                other if own.contains(&other) => parsed.own.push(other.to_string()),
                other => {
                    return Err(format!(
                        "Unknown argument {other}. Every program takes --display <identifier>, --no-activate, --no-input, --theme <Light or Dark>, and --script <path> with --output <folder>."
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

    pub fn override_settings(&self, common: &mut CommonSettings) {
        if let Some(theme) = self.theme {
            common.theme = theme;
        }
    }
}

fn choose<T: Copy>(argument: &str, value: String, choices: &[T], name: impl Fn(T) -> &'static str) -> Result<T, String> {
    choices.iter().copied().find(|choice| name(*choice).eq_ignore_ascii_case(&value)).ok_or_else(|| {
        let names: Vec<&str> = choices.iter().map(|choice| name(*choice)).collect();
        format!("{argument} takes {}, not {value}.", names.join(" or "))
    })
}
