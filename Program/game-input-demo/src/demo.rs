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

// A frame has only a few messages, so the large one isn't boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Message {
    // Once a frame, in its last step, as the devices hand out readings once a
    // frame.
    Tick,
    Listen(Listen),
}

pub struct Demo {
    // Or why GameInput isn't available.
    pub input: Result<Input, String>,
    title: String,
    // In seconds, for the times of a script's readings.
    last_time: f64,
    last_delta: f64,
}

impl Demo {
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

    pub fn with_input(input: Result<Input, String>) -> Demo {
        Demo {
            input,
            title: NAME.to_string(),
            last_time: 0.0,
            last_delta: 0.0,
        }
    }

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
                    // The pick comes before the frame's Tick advances the
                    // clock, so bring the clock to the step's time first, for
                    // the log.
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
                    // A frame can both lose focus and get it back, which drops
                    // what came meanwhile.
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

    fn state(&self) -> Value {
        match &self.input {
            Ok(input) => input.state(),
            Err(_) => Value::Object(Vec::new()),
        }
    }

    fn script(&mut self, step: &Value) -> Result<(), String> {
        let input = self.input.as_mut().map_err(|message| format!("GameInput isn't available: {message}"))?;
        let scripted = input.scripted().ok_or("the input doesn't come from a script")?;
        // The step comes before its frame's update, so that frame's time is the
        // last one's and the time between frames, which a script keeps the
        // same.
        let frame_time = if self.last_delta > 0.0 { self.last_delta } else { DEFAULT_FRAME_TIME };
        scripted.now = scripted.now.max(microseconds(self.last_time + frame_time));
        scripted.apply(step)
    }
}

fn microseconds(seconds: f64) -> u64 {
    (seconds * 1_000_000.0).round() as u64
}
