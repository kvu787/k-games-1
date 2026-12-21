// A frame's input, from GameInput's readings, or made up by a script or a test,
// which is all that the interface and programs get of the devices and the
// clock.

use windows_bindings_raw::WHEEL_DELTA;

use crate::drawing::geometry::{Point, Size};
use crate::input::devices::{Gamepad, Key, Modifiers, MouseButton, Shortcut};

// In pixels for each count of the mice's motion.
pub const MOUSE_SENSITIVITY: f64 = 0.7777777;

// How many times MOUSE_SENSITIVITY can be doubled, or halved.
pub const MOST_SENSITIVITY_DOUBLINGS: i32 = 8;

const SENSITIVITY_MODIFIERS: Modifiers = Modifiers::CONTROL_SHIFT_ALT;

// By one power of two, so that changes don't add up rounding errors.
fn doubled_sensitivity(doublings: i32) -> f64 {
    let power = f64::from(1u32 << doublings.unsigned_abs());
    if doublings < 0 { MOUSE_SENSITIVITY / power } else { MOUSE_SENSITIVITY * power }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameInput {
    // Seconds since the frame before.
    pub delta: f64,
    // In the order they happened.
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    // The mice's motion, in GameInput's counts. A real mouse moves by whole
    // counts; a test may move by parts of one, to land the pointer on a point.
    MouseMoved { x: f64, y: f64 },
    // Where the pointer is put as the window starts to keep Windows' cursor.
    // It's no motion, so it isn't in `Input::pointer_delta`, and a camera that
    // the pointer turns doesn't jump with it.
    PointerPlaced(Point),
    // Where Windows' cursor went, in Windows' cursor mode. It's motion, like
    // MouseMoved.
    PointerMoved(Point),
    ButtonPressed(MouseButton),
    ButtonReleased(MouseButton),
    // In notches of the wheel, +y away from the user, +x to the right.
    Wheel(Point),
    KeyPressed(Key),
    KeyReleased(Key),
    Gamepad(Gamepad),
}

impl Event {
    // `held` are the modifiers held before the event.
    pub(crate) fn shortcut(&self, held: Modifiers) -> Option<Shortcut> {
        match self {
            Event::KeyPressed(key) => Some(Shortcut::new(held, *key)),
            _ => None,
        }
    }

    pub(crate) fn modifiers_after(&self, held: Modifiers) -> Modifiers {
        let (key, down) = match self {
            Event::KeyPressed(key) => (*key, true),
            Event::KeyReleased(key) => (*key, false),
            _ => return held,
        };
        let mut after = held;
        match key {
            Key::CONTROL => after.control = down,
            Key::SHIFT => after.shift = down,
            Key::ALT => after.alt = down,
            _ => {}
        }
        after
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ButtonState {
    down: bool,
    pressed: bool,
    released: bool,
}

#[derive(Clone, Debug)]
pub struct Input {
    // In seconds, as Interface::time and Interface::delta say.
    pub time: f64,
    pub delta: f32,
    // The frame's, which the pointer stays inside.
    pub size: Size,
    pub pointer: Option<Point>,
    // How far the pointer moved in this step, without where it was placed.
    pub pointer_delta: Point,
    // In notches.
    pub wheel: Point,
    // How many times it's been doubled, less how many times it's been halved.
    sensitivity_doublings: i32,
    // How far the wheel has turned toward the next notch, in units of
    // WHEEL_DELTA a notch, for wheels that turn by parts of one.
    sensitivity_turn: i32,
    pub gamepad: Gamepad,
    // As the step before left it.
    pub previous_gamepad: Gamepad,
    buttons: [ButtonState; 3],
    keys_down: [bool; 256],
    keys_pressed: Vec<Key>,
    keys_released: Vec<Key>,
    cursor_shortcut: bool,
    boost_shortcut: bool,
    // The gamepad's buttons that `steps` saw last, which tell a change of them,
    // which is a step, from a reading of the sticks, which isn't.
    step_gamepad_buttons: u32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            time: 0.0,
            delta: 0.0,
            size: Size::default(),
            pointer: None,
            pointer_delta: Point::ZERO,
            wheel: Point::ZERO,
            sensitivity_doublings: 0,
            sensitivity_turn: 0,
            gamepad: Gamepad::default(),
            previous_gamepad: Gamepad::default(),
            buttons: [ButtonState::default(); 3],
            keys_down: [false; 256],
            keys_pressed: Vec::new(),
            keys_released: Vec::new(),
            cursor_shortcut: false,
            boost_shortcut: false,
            step_gamepad_buttons: 0,
        }
    }
}

impl Input {
    // Splits a frame's events into its steps, in order. Each event that does
    // something ends a step: a press, a release, the wheel, or a change of the
    // gamepad's buttons. Those before it that only move or place something are
    // its step's too. Those after the frame's last such event are a step of
    // their own if they move the pointer, so that the event before them happens
    // where the pointer was then. A frame with no events is one step.
    pub fn steps<'a>(&mut self, events: &'a [Event]) -> Vec<&'a [Event]> {
        let mut steps: Vec<&'a [Event]> = Vec::new();
        let mut start = 0;
        let mut last_start = 0;
        let mut index = 0;
        while index < events.len() {
            let acts = match &events[index] {
                Event::MouseMoved { .. } | Event::PointerPlaced(_) | Event::PointerMoved(_) => false,
                Event::Gamepad(gamepad) => std::mem::replace(&mut self.step_gamepad_buttons, gamepad.buttons.0) != gamepad.buttons.0,
                _ => true,
            };
            index += 1;
            if !acts {
                continue;
            }
            steps.push(&events[start..index]);
            last_start = start;
            start = index;
        }
        let rest = &events[start..];
        let moves_pointer = rest.iter().any(|event| matches!(event, Event::MouseMoved { .. } | Event::PointerPlaced(_) | Event::PointerMoved(_)));
        if steps.is_empty() || moves_pointer {
            steps.push(rest);
        } else if !rest.is_empty() {
            *steps.last_mut().unwrap() = &events[last_start..];
        }
        steps
    }

    pub fn begin(&mut self, time: f64, events: &[Event]) {
        self.delta = (time - self.time).max(0.0) as f32;
        self.time = time;
        for button in &mut self.buttons {
            button.pressed = false;
            button.released = false;
        }
        self.wheel = Point::ZERO;
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.cursor_shortcut = false;
        self.boost_shortcut = false;
        self.previous_gamepad = self.gamepad;
        let before = self.pointer;
        // How far the step's placements took the pointer, which isn't motion.
        let mut placed = Point::ZERO;
        for event in events {
            let from = self.pointer;
            self.apply(event);
            if let (Event::PointerPlaced(_), Some(from), Some(to)) = (event, from, self.pointer) {
                placed += to - from;
            }
        }
        self.pointer_delta = match (self.pointer, before) {
            (Some(now), Some(before)) => now - before - placed,
            _ => Point::ZERO,
        };
    }

    // Made-up input is applied here too, to know where a move starts from.
    pub(crate) fn apply(&mut self, event: &Event) {
        let sensitivity = self.mouse_sensitivity();
        // The pointer starts with the mice's first event.
        if matches!(event, Event::MouseMoved { .. } | Event::ButtonPressed(_) | Event::ButtonReleased(_) | Event::Wheel(_)) && self.pointer.is_none() {
            self.pointer = Some(moved_pointer(None, 0.0, 0.0, sensitivity, self.size));
        }
        match event {
            Event::MouseMoved { x, y } => self.pointer = Some(moved_pointer(self.pointer, *x, *y, sensitivity, self.size)),
            Event::PointerPlaced(at) | Event::PointerMoved(at) => self.pointer = Some(moved_pointer(Some(*at), 0.0, 0.0, sensitivity, self.size)),
            // The program never sees the button go down, so its release does
            // nothing either.
            Event::ButtonPressed(MouseButton::Middle) if self.modifiers() == SENSITIVITY_MODIFIERS => {
                self.sensitivity_doublings = 0;
                self.sensitivity_turn = 0;
            }
            Event::ButtonPressed(button) => {
                let state = &mut self.buttons[button.index()];
                state.down = true;
                state.pressed = true;
            }
            Event::ButtonReleased(button) => {
                let state = &mut self.buttons[button.index()];
                if state.down {
                    state.down = false;
                    state.released = true;
                }
            }
            Event::Wheel(notches) => {
                let mut notches = *notches;
                // A turn to the side is still the program's.
                if self.modifiers() == SENSITIVITY_MODIFIERS {
                    self.turn_sensitivity(std::mem::take(&mut notches.y));
                }
                self.wheel += notches;
            }
            Event::KeyPressed(key) if Shortcut::new(self.modifiers(), *key) == Shortcut::TOGGLE_CURSOR => self.cursor_shortcut = true,
            Event::KeyPressed(key) if Shortcut::new(self.modifiers(), *key) == Shortcut::TOGGLE_REFLEX_BOOST => self.boost_shortcut = true,
            Event::KeyPressed(key) => {
                self.keys_down[key.0 as usize] = true;
                self.keys_pressed.push(*key);
            }
            Event::KeyReleased(key) => {
                let index = key.0 as usize;
                if self.keys_down[index] {
                    self.keys_down[index] = false;
                    self.keys_released.push(*key);
                }
                // A part of a notch counts only while they all stay held.
                if self.modifiers() != SENSITIVITY_MODIFIERS {
                    self.sensitivity_turn = 0;
                }
            }
            Event::Gamepad(reading) => self.gamepad = *reading,
        }
    }

    fn turn_sensitivity(&mut self, notches: f32) {
        let turn = self.sensitivity_turn.saturating_add((notches * WHEEL_DELTA as f32).round() as i32);
        self.sensitivity_turn = turn % WHEEL_DELTA;
        self.sensitivity_doublings = self
            .sensitivity_doublings
            .saturating_add(turn / WHEEL_DELTA)
            .clamp(-MOST_SENSITIVITY_DOUBLINGS, MOST_SENSITIVITY_DOUBLINGS);
    }

    pub fn mouse_sensitivity(&self) -> f64 {
        doubled_sensitivity(self.sensitivity_doublings)
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
        if let Some(pointer) = self.pointer {
            self.pointer = Some(moved_pointer(Some(pointer), 0.0, 0.0, self.mouse_sensitivity(), size));
        }
    }

    pub fn button_down(&self, button: MouseButton) -> bool {
        self.buttons[button.index()].down
    }

    pub fn button_pressed(&self, button: MouseButton) -> bool {
        self.buttons[button.index()].pressed
    }

    pub fn button_released(&self, button: MouseButton) -> bool {
        self.buttons[button.index()].released
    }

    // As if the button had never gone down: the program doesn't see its release
    // either.
    pub(crate) fn take_press(&mut self, button: MouseButton) {
        self.buttons[button.index()] = ButtonState::default();
    }

    pub fn key_down(&self, key: Key) -> bool {
        self.keys_down[key.0 as usize]
    }

    pub fn key_pressed(&self, key: Key) -> bool {
        self.keys_pressed.contains(&key)
    }

    pub fn key_released(&self, key: Key) -> bool {
        self.keys_released.contains(&key)
    }

    pub fn keys_released(&self) -> &[Key] {
        &self.keys_released
    }

    pub fn keys_pressed(&self) -> &[Key] {
        &self.keys_pressed
    }

    pub(crate) fn cursor_shortcut(&self) -> bool {
        self.cursor_shortcut
    }

    pub(crate) fn boost_shortcut(&self) -> bool {
        self.boost_shortcut
    }

    pub fn modifiers(&self) -> Modifiers {
        Modifiers::new(self.key_down(Key::CONTROL), self.key_down(Key::SHIFT), self.key_down(Key::ALT))
    }

    pub fn shortcut_pressed(&self, shortcut: Shortcut) -> bool {
        self.modifiers() == shortcut.modifiers && self.key_pressed(shortcut.key)
    }

    pub fn gamepad_pressed(&self, button: u32) -> bool {
        self.gamepad.buttons.contains(button) && !self.previous_gamepad.buttons.contains(button)
    }

    pub fn gamepad_released(&self, button: u32) -> bool {
        !self.gamepad.buttons.contains(button) && self.previous_gamepad.buttons.contains(button)
    }
}

// Moves from the frame's middle if `from` is none. Worked out in f64, so that
// `motion_to` lands on its point exactly.
pub fn moved_pointer(from: Option<Point>, x: f64, y: f64, sensitivity: f64, size: Size) -> Point {
    let from = from.unwrap_or(Point::new(size.width / 2.0, size.height / 2.0));
    let inside = |at: f64, extent: f32| at.clamp(0.0, (extent as f64 - 1.0).max(0.0)) as f32;
    Point::new(inside(from.x as f64 + x * sensitivity, size.width), inside(from.y as f64 + y * sensitivity, size.height))
}

// For tests and scripts, which point at places.
pub fn motion_to(from: Option<Point>, to: Point, sensitivity: f64, size: Size) -> Event {
    let from = from.unwrap_or(Point::new(size.width / 2.0, size.height / 2.0));
    Event::MouseMoved {
        x: (to.x as f64 - from.x as f64) / sensitivity,
        y: (to.y as f64 - from.y as f64) / sensitivity,
    }
}
