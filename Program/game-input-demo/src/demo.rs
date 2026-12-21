// The demo, as a Program that Library/gui-1's main loop runs: what
// it does each frame, before cards.rs describes what it read.
//
// The demo reads its input from the devices that Library/gui-1 reads
// with GameInput, or from a script's Program steps in a scripted run, its
// shortcuts F2 and F3 too. F9 is the library's, from the same readings, and
// Ctrl+Shift+Alt+F11 and Ctrl+Shift+Alt+F12 the platform's, which switch the
// cursor and quit. Without GameInput the window still opens, and the
// library's notice under the app bar says why there's no input.

use gui_1::testing::script::DEFAULT_FRAME_TIME;
use gui_1::{Context, Program, Startup, Tree, Ui};
use json::Value;

use crate::NAME;
use crate::cards;
use crate::devices::InputSource;
use crate::game_input_source::GameInputSource;
use crate::input::{Input, Listen};
use crate::scripted_source::ScriptedSource;
use crate::settings::DemoSettings;

// What a frame means to the demo. A Listen carries its gamepad's data, about
// 300 bytes, which clippy would box, but a frame has only a few messages, so
// it isn't.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Message {
    // Once a frame, in its last step, after all of the frame's input, so
    // with the window's focus as the frame leaves it: the title, and the
    // frame's readings, which the devices hand out once a frame.
    Tick,
    // The combo box picked which gamepad to listen to.
    Listen(Listen),
}

pub struct Demo {
    // The input, or why GameInput isn't available.
    pub input: Result<Input, String>,
    // The window's title, with the GPU that draws, once a frame knows it.
    title: String,
    // The last frame's time, and the time between it and the one before, in
    // seconds, which give a script's readings the time of the frame that
    // they're for.
    last_time: f64,
    last_delta: f64,
}

impl Demo {
    // The demo as the main loop starts it: on GameInput, or on a script's
    // devices and readings in a scripted run.
    pub fn new(startup: &mut Startup) -> Demo {
        let settings = DemoSettings::read(&mut startup.settings);
        let source: Result<Box<dyn InputSource>, String> = if startup.scripted {
            Ok(Box::new(ScriptedSource::default()))
        } else {
            match &startup.devices {
                Some(devices) => Ok(Box::new(GameInputSource::new(devices.clone()))),
                None => Err("GameInput isn't available".to_string()),
            }
        };
        Demo::with_input(source.map(|source| Input::new(source, settings.rumble_dead_zone)))
    }

    // The demo with this input, like a test's.
    pub fn with_input(input: Result<Input, String>) -> Demo {
        Demo {
            input,
            title: NAME.to_string(),
            last_time: 0.0,
            last_delta: 0.0,
        }
    }

    // Input from a test's devices and readings, with the rumble test's dead
    // zone.
    pub fn scripted(rumble_dead_zone: f32) -> Demo {
        Demo::with_input(Ok(Input::new(Box::new(ScriptedSource::default()), rumble_dead_zone)))
    }
}

impl Program for Demo {
    type Message = Message;

    fn title(&self) -> String {
        self.title.clone()
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        let mut messages = Vec::new();
        if ui.last_step() {
            messages.push(Message::Tick);
        }
        messages
    }

    fn update(&mut self, message: Message, ui: &mut Context<Message>) {
        match message {
            Message::Listen(listen) => {
                if let Ok(input) = &mut self.input {
                    // The pick applies before the frame's Tick advances the
                    // clock, so bring the clock to the step's time first,
                    // and the log line carries it: the frame's in its last
                    // step, and the last frame's in a step before it.
                    input.align_clock(ui.time());
                    input.pick_listen(listen);
                }
            }
            Message::Tick => {
                self.last_time = ui.time();
                self.last_delta = ui.delta() as f64;
                let gpu = &ui.environment().gpu;
                if self.title == NAME && !gpu.is_empty() {
                    self.title = format!("{NAME} - {gpu}");
                }
                if let Ok(input) = &mut self.input {
                    if let Some(scripted) = input.scripted() {
                        scripted.now = scripted.now.max(microseconds(ui.time()));
                    }
                    // The interface never hears of focus, so the source
                    // says. A frame can both lose focus and get it back,
                    // like when focus goes to another window and back
                    // between two frames: losing it drops what came
                    // meanwhile, and makes getting it back count as getting
                    // focus.
                    let (focused, lost) = input.source_focus();
                    if lost {
                        input.focus_lost();
                    }
                    input.update(focused);
                }
            }
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Message> {
        cards::view(ui, &self.input)
    }

    // What the cards show, for scripts to save and check. The main loop adds
    // the interface's, like whether the combo box's list is open, and which
    // device's tooltip shows.
    fn state(&self) -> Value {
        match &self.input {
            Ok(input) => input.state(),
            Err(_) => Value::Object(Vec::new()),
        }
    }

    // Connects and disconnects a script's devices, and gives their readings.
    fn script(&mut self, step: &Value) -> Result<(), String> {
        let input = self.input.as_mut().map_err(|message| format!("GameInput isn't available: {message}"))?;
        let scripted = input.scripted().ok_or("the input doesn't come from a script")?;
        // The step comes before its frame's update, so its readings are at
        // the time of that frame: the last one's, and the time between
        // frames, which a script keeps the same.
        let frame_time = if self.last_delta > 0.0 { self.last_delta } else { DEFAULT_FRAME_TIME };
        scripted.now = scripted.now.max(microseconds(self.last_time + frame_time));
        scripted.apply(step)
    }
}

fn microseconds(seconds: f64) -> u64 {
    (seconds * 1_000_000.0).round() as u64
}
