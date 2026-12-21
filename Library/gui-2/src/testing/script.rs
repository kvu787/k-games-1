// Scripts: input from a file instead of the user, on a fixed clock. README.md
// describes the format.

use std::collections::BTreeMap;
use std::path::Path;

use json::Value;

use crate::core::interface::Interface;
use crate::drawing::geometry::Point;
use crate::input::devices::{Gamepad, GamepadButtons, Key, Modifiers, MouseButton, Shortcut};
use crate::input::events::Event;
use crate::testing::gestures::{self, Frames, Made};

pub const DEFAULT_FRAME_TIME: f64 = 1.0 / 60.0;

const ACTIONS: [&str; 10] = ["Move", "Press", "Release", "Scroll", "Key", "Hold", "Gamepad", "Capture", "Expect", "Program"];

// Widgets are found in the frame before the step's. A place in one is fractions
// of its size, from its top left.
#[derive(Clone, Debug)]
enum Place {
    Widget(String),
    Window(Point),
    InWidget(String, Point),
}

#[derive(Clone, Debug)]
enum Action {
    Move(Place),
    Press(Place, MouseButton),
    Release(MouseButton),
    Scroll(Place, f32),
    Key(Shortcut),
    Hold(Vec<Key>),
    Gamepad(Gamepad),
    Capture(String),
    Expect(Value),
    Program(Value),
}

#[derive(Clone, Debug)]
struct Step {
    frame: u64,
    // For what a failure says.
    name: String,
    action: Action,
}

#[derive(Debug)]
pub struct Script {
    pub frame_time: f64,
    steps: Vec<Step>,
}

#[derive(Default)]
pub struct ScriptFrame {
    pub events: Vec<Event>,
    pub program_steps: Vec<Value>,
    // After the update.
    pub expectations: Vec<Value>,
    pub captures: Vec<String>,
}

impl Script {
    pub fn load(path: &Path) -> Result<Script, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("Couldn't read the script {}: {error}", path.display()))?;
        Script::parse(&text).map_err(|error| format!("The script {} {error}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Script, String> {
        let root = json::parse(text).map_err(|error| format!("isn't valid JSON, at line {}, column {}: {}", error.line, error.column, error.message))?;
        let frame_time = match root.get("FrameTime") {
            None => DEFAULT_FRAME_TIME,
            Some(Value::Number(time)) if *time > 0.0 => *time,
            Some(other) => return Err(format!("has a FrameTime of {}, which isn't a positive number", other.describe())),
        };
        let Some(Value::Array(items)) = root.get("Steps") else {
            return Err("must have Steps, a list".to_string());
        };
        let mut steps = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let Value::Object(members) = item else {
                return Err(format!("has step {index}, which isn't an object"));
            };
            let frame = match item.get("Frame") {
                Some(Value::Number(frame)) if *frame >= 1.0 && frame.fract() == 0.0 => *frame as u64,
                _ => return Err(format!("has step {index} without a Frame, a whole number from 1")),
            };
            let actions: Vec<&(String, Value)> = members.iter().filter(|(name, _)| name != "Frame").collect();
            let [(name, value)] = actions.as_slice() else {
                return Err(format!("has step {index}, which must have one action besides its Frame"));
            };
            if !ACTIONS.contains(&name.as_str()) {
                return Err(format!("has step {index} with the action {name}, which isn't one of {}", ACTIONS.join(", ")));
            }
            let action = action(name, value).map_err(|error| format!("has step {index}, at frame {frame}, whose {name} {error}"))?;
            steps.push((index, Step { frame, name: name.clone(), action }));
        }
        // A stable sort, so a frame's steps stay in the script's order.
        steps.sort_by_key(|(_, step)| step.frame);
        no_platform_shortcut(&steps)?;
        let steps = steps.into_iter().map(|(_, step)| step).collect();
        Ok(Script { frame_time, steps })
    }

    pub fn last_frame(&self) -> u64 {
        self.steps.last().map_or(1, |step| step.frame)
    }
}

fn action(name: &str, value: &Value) -> Result<Action, String> {
    let member = |name: &str| value.get(name).ok_or_else(|| format!("needs {name}"));
    Ok(match name {
        "Move" => Action::Move(place(value)?),
        "Press" => match value {
            Value::Object(_) if value.get("Widget").is_none() => Action::Press(place(member("At")?)?, button_of(value.get("Button"))?),
            other => Action::Press(place(other)?, MouseButton::Left),
        },
        "Release" => Action::Release(match value {
            Value::Bool(true) => MouseButton::Left,
            other => button_of(Some(other))?,
        }),
        "Scroll" => Action::Scroll(place(member("At")?)?, number(value.get("Notches")).ok_or("needs Notches, a number")? as f32),
        "Key" => {
            let Value::String(name) = value else {
                return Err("needs a key's name, like \"F2\" or \"Ctrl+S\"".to_string());
            };
            let shortcut = Shortcut::parse(name).ok_or_else(|| format!("names no key: {name}"))?;
            Action::Key(Shortcut::new(shortcut.modifiers, shortcut.key.merged()))
        }
        "Hold" => {
            let Value::Array(names) = value else {
                return Err("needs a list of keys".to_string());
            };
            let keys = names.iter().map(|name| match name {
                Value::String(name) => Key::parse(name).map(Key::merged).ok_or_else(|| format!("names no key: {name}")),
                other => Err(format!("has {}, which isn't a key's name", other.describe())),
            });
            let mut held: Vec<Key> = Vec::new();
            for key in keys {
                let key = key?;
                if !held.contains(&key) {
                    held.push(key);
                }
            }
            Action::Hold(held)
        }
        "Gamepad" => Action::Gamepad(parse_gamepad(value)?),
        "Capture" => match value {
            Value::String(name) => Action::Capture(name.clone()),
            _ => return Err("needs a name for the files".to_string()),
        },
        "Expect" => Action::Expect(value.clone()),
        "Program" => Action::Program(value.clone()),
        _ => unreachable!("the actions were checked first"),
    })
}

pub struct ScriptRunner {
    script: Script,
    // Input for later frames, like a key's release.
    scheduled: BTreeMap<u64, Vec<Made>>,
    held: Vec<Key>,
    gamepad: Gamepad,
    pub failures: Vec<String>,
}

impl ScriptRunner {
    pub fn new(script: Script) -> Self {
        Self {
            script,
            scheduled: BTreeMap::new(),
            held: Vec::new(),
            gamepad: Gamepad::default(),
            failures: Vec::new(),
        }
    }

    pub fn frame_time(&self) -> f64 {
        self.script.frame_time
    }

    // The last frame that the script's input reaches, like a key's release
    // after the last step, so that the run doesn't end with a key held.
    pub fn last_frame(&self) -> u64 {
        let scheduled = self.scheduled.keys().next_back().copied().unwrap_or(0);
        self.script.last_frame().max(scheduled)
    }

    // `ui` has the last frame's widgets and pointer.
    pub fn frame(&mut self, frame: u64, ui: &Interface) -> Result<ScriptFrame, String> {
        let mut output = ScriptFrame::default();
        let mut made: Vec<Made> = self.scheduled.remove(&frame).unwrap_or_default();
        let steps: Vec<Step> = self.script.steps.iter().filter(|step| step.frame == frame).cloned().collect();
        for step in steps {
            let at = |place: &Place| point(place, ui).map_err(|error| format!("Frame {frame}: {} {error}", step.name));
            let gesture: Frames = match step.action {
                Action::Move(place) => vec![vec![Made::PointTo(at(&place)?)]],
                Action::Press(place, button) => gestures::press(at(&place)?, button),
                Action::Release(button) => vec![gestures::made(&[Event::ButtonReleased(button)])],
                Action::Scroll(place, notches) => gestures::scroll(at(&place)?, notches),
                Action::Key(_) => keys_gesture(&step.action, &self.held)?,
                Action::Hold(ref keys) => {
                    let gesture = keys_gesture(&step.action, &self.held)?;
                    self.held = keys.clone();
                    gesture
                }
                Action::Gamepad(gamepad) => {
                    self.gamepad = gamepad;
                    Vec::new()
                }
                Action::Capture(name) => {
                    output.captures.push(name);
                    Vec::new()
                }
                Action::Expect(expected) => {
                    output.expectations.push(expected);
                    Vec::new()
                }
                Action::Program(value) => {
                    output.program_steps.push(value);
                    Vec::new()
                }
            };
            for (index, input) in gesture.into_iter().enumerate() {
                match index {
                    0 => made.extend(input),
                    _ => self.scheduled.entry(frame + index as u64).or_default().extend(input),
                }
            }
        }
        output.events = gestures::events(made, ui.input().clone());
        // The gamepad reads every frame, like a real one.
        output.events.push(Event::Gamepad(self.gamepad));
        Ok(output)
    }

    pub fn check(&mut self, frame: u64, expected: &Value, state: &Value) {
        let mut mismatches = Vec::new();
        compare(expected, state, &mut String::new(), &mut mismatches);
        self.failures.extend(mismatches.into_iter().map(|mismatch| format!("Frame {frame}: {mismatch}")));
    }

    // Returns whether the run is done. A program that closes itself before the
    // script's last steps fails it.
    pub fn end_frame(&mut self, frame: u64, script: &ScriptFrame, state: &Value, closed: bool) -> bool {
        for expectation in &script.expectations {
            self.check(frame, expectation, state);
        }
        if closed {
            let never: Vec<&Step> = self.script.steps.iter().filter(|step| step.frame > frame).collect();
            if let Some(first) = never.first() {
                self.failures.push(format!(
                    "Frame {frame}: the program closed before {} of the script's steps ran, from the {} step at frame {}",
                    never.len(),
                    first.name,
                    first.frame
                ));
            }
            return true;
        }
        frame >= self.last_frame()
    }
}

fn place(value: &Value) -> Result<Place, String> {
    let pair = |items: &[Value]| match items {
        [Value::Number(x), Value::Number(y)] => Some(Point::new(*x as f32, *y as f32)),
        _ => None,
    };
    match value {
        Value::String(name) => Ok(Place::Widget(name.clone())),
        Value::Array(items) => pair(items).map(Place::Window).ok_or_else(|| "needs [x, y]".to_string()),
        Value::Object(_) => {
            let Some(Value::String(name)) = value.get("Widget") else {
                return Err("needs a Widget's name with its At".to_string());
            };
            let fraction = match value.get("At") {
                Some(Value::Array(fractions)) => pair(fractions),
                _ => None,
            };
            fraction.map(|fraction| Place::InWidget(name.clone(), fraction)).ok_or_else(|| "needs At, as [x, y] fractions of the widget".to_string())
        }
        other => Err(format!("needs a widget's name or [x, y], not {}", other.describe())),
    }
}

fn point(place: &Place, ui: &Interface) -> Result<Point, String> {
    let widget = |name: &str| {
        ui.widget(name).map(|widget| widget.area).ok_or_else(|| {
            let names: Vec<&str> = ui.widgets().iter().map(|widget| widget.name.as_str()).collect();
            format!("points at {name}, which the last frame didn't show. It showed: {}", names.join(", "))
        })
    };
    match place {
        Place::Widget(name) => Ok(widget(name)?.center()),
        Place::Window(point) => Ok(*point),
        Place::InWidget(name, fraction) => Ok(widget(name)?.at_fraction(*fraction)),
    }
}

// Nothing for steps other than Key and Hold.
fn keys_gesture(action: &Action, held: &[Key]) -> Result<Frames, String> {
    Ok(match action {
        Action::Key(shortcut) => gestures::key(shortcut.modifiers, shortcut.key, held),
        Action::Hold(keys) => {
            let released = held.iter().filter(|key| !keys.contains(key)).map(|key| Event::KeyReleased(*key));
            let pressed = keys.iter().filter(|key| !held.contains(key)).map(|key| Event::KeyPressed(*key));
            let events: Vec<Event> = released.chain(pressed).collect();
            vec![gestures::made(&events)]
        }
        _ => Vec::new(),
    })
}

// A script can't press the platform's shortcut, whichever steps hold its
// modifiers. This plays the steps' keys as the runner does: in a frame, what
// earlier steps put off to it goes before its own steps'. Each step has its
// index in the script.
fn no_platform_shortcut(steps: &[(usize, Step)]) -> Result<(), String> {
    // Each frame's key events, with the step's index and its action's name.
    let mut frames: BTreeMap<u64, Vec<(Event, usize, &str)>> = BTreeMap::new();
    let mut held: Vec<Key> = Vec::new();
    for (index, step) in steps {
        for (later, made) in keys_gesture(&step.action, &held)?.into_iter().enumerate() {
            let events = made.into_iter().filter_map(|made| if let Made::Event(event) = made { Some((event, *index, step.name.as_str())) } else { None });
            frames.entry(step.frame + later as u64).or_default().extend(events);
        }
        if let Action::Hold(keys) = &step.action {
            held = keys.clone();
        }
    }
    let mut modifiers = Modifiers::NONE;
    for (frame, events) in frames {
        for (event, index, name) in events {
            if let Some(shortcut) = event.shortcut(modifiers)
                && let Some(does) = shortcut.platform()
            {
                let shortcut = shortcut.name();
                return Err(format!(
                    "has step {index}, whose {name} presses {shortcut} at frame {frame}, but {shortcut} is the platform's, which {does}, and which a script can't press"
                ));
            }
            modifiers = event.modifiers_after(modifiers);
        }
    }
    Ok(())
}

fn number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => Some(*number),
        _ => None,
    }
}

fn button_of(value: Option<&Value>) -> Result<MouseButton, String> {
    match value {
        None => Ok(MouseButton::Left),
        Some(Value::String(name)) => MouseButton::parse(name).ok_or_else(|| format!("names no button: {name}")),
        Some(other) => Err(format!("has a Button of {}, which isn't Left, Right or Middle", other.describe())),
    }
}

pub fn parse_gamepad(value: &Value) -> Result<Gamepad, String> {
    let mut gamepad = Gamepad {
        connected: !matches!(value.get("Connected"), Some(Value::Bool(false))),
        ..Gamepad::default()
    };
    let stick = |name: &str| -> Result<Point, String> {
        match value.get(name) {
            None => Ok(Point::ZERO),
            Some(Value::Array(items)) => match items.as_slice() {
                [Value::Number(x), Value::Number(y)] => Ok(Point::new(*x as f32, *y as f32)),
                _ => Err(format!("has {name}, which must be [x, y]")),
            },
            Some(other) => Err(format!("has {name} of {}, which must be [x, y]", other.describe())),
        }
    };
    gamepad.left_stick = stick("LeftStick")?;
    gamepad.right_stick = stick("RightStick")?;
    gamepad.left_trigger = number(value.get("LeftTrigger")).unwrap_or(0.0) as f32;
    gamepad.right_trigger = number(value.get("RightTrigger")).unwrap_or(0.0) as f32;
    if let Some(buttons) = value.get("Buttons") {
        let Value::Array(names) = buttons else {
            return Err("has Buttons, which must be a list".to_string());
        };
        for name in names {
            let Value::String(name) = name else {
                return Err(format!("has a button of {}, which isn't a name", name.describe()));
            };
            gamepad.buttons.0 |= GamepadButtons::parse(name).ok_or_else(|| format!("names no gamepad button: {name}"))?;
        }
    }
    Ok(gamepad)
}

// Objects match if each member that `expected` names matches, and numbers match
// to a millionth.
pub fn compare(expected: &Value, actual: &Value, path: &mut String, mismatches: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Object(members), Value::Object(_)) => {
            for (name, value) in members {
                let length = path.len();
                if !path.is_empty() {
                    path.push('.');
                }
                path.push_str(name);
                match actual.get(name) {
                    Some(actual_value) => compare(value, actual_value, path, mismatches),
                    None => mismatches.push(format!("{path} is missing")),
                }
                path.truncate(length);
            }
        }
        (Value::Array(expected_items), Value::Array(actual_items)) if expected_items.len() == actual_items.len() => {
            for (index, (expected_item, actual_item)) in expected_items.iter().zip(actual_items).enumerate() {
                let length = path.len();
                path.push_str(&format!("[{index}]"));
                compare(expected_item, actual_item, path, mismatches);
                path.truncate(length);
            }
        }
        (Value::Number(expected), Value::Number(actual)) => {
            if (expected - actual).abs() > 1e-6 * expected.abs().max(1.0) {
                mismatches.push(format!("{path} is {actual}, not {expected}"));
            }
        }
        _ => {
            if expected != actual {
                mismatches.push(format!("{path} is {}, not {}", actual.to_json().replace('\n', " "), expected.to_json().replace('\n', " ")));
            }
        }
    }
}
