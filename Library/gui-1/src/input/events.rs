// A frame's input: the events from GameInput's readings, a script or a test, in
// the order they happened, and what each step of the frame sees of them.
//
// The pointer is the interface's own. Events move it in their order, so that a
// press happens where the pointer was as the button went down.

use crate::drawing::geometry::{Point, Size};
use crate::input::devices::{Gamepad, Key, Modifiers, MouseButton, Shortcut};
use crate::input::typing::typed;

// Logical pixels for each count of the mice's motion.
pub const MOUSE_SENSITIVITY: f64 = 0.8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameInput {
    // Seconds since the frame before.
    pub delta: f64,
    // In the order they happened.
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    // The mice's motion, in GameInput's counts. Only a test's has parts of one,
    // to land the pointer on a point.
    MouseMoved { x: f64, y: f64 },
    // The pointer put somewhere as the mice's input starts. It isn't motion,
    // so that a drag, or a camera that the pointer turns, doesn't jump with it.
    PointerPlaced(Point),
    // The pointer following Windows' cursor, in Windows' cursor mode, which is
    // motion.
    PointerMoved(Point),
    ButtonPressed(MouseButton),
    ButtonReleased(MouseButton),
    // In notches, +y away from the user, +x to the right.
    Wheel(Point),
    KeyPressed(Key),
    KeyReleased(Key),
    Gamepad(Gamepad),
}

impl Event {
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

// Windows' defaults.
pub const DOUBLE_CLICK_TIME: f64 = 0.5;
pub const DOUBLE_CLICK_DISTANCE: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default)]
struct ButtonState {
    down: bool,
    pressed: bool,
    released: bool,
    // Presses in a row, close in time and place.
    clicks: u32,
    press_time: f64,
    press_position: Point,
}

#[derive(Clone, Debug)]
pub struct Input {
    // Seconds since the program started, and since the last frame, which is 0
    // in the steps before a frame's last.
    pub time: f64,
    pub delta: f32,
    // The frame's size, which the pointer stays inside.
    pub size: Size,
    pub pointer: Option<Point>,
    // How far motion moved the pointer in this step, without PointerPlaced.
    pub pointer_delta: Point,
    // In notches.
    pub wheel: Point,
    // What was typed in this step.
    pub text: String,
    pub gamepad: Gamepad,
    // As the step before left it.
    pub previous_gamepad: Gamepad,
    buttons: [ButtonState; 3],
    keys_down: [bool; 256],
    // In this step.
    keys_pressed: Vec<Key>,
    keys_released: Vec<Key>,
    // As the last Gamepad event that `steps` saw had them, to tell a change of
    // the buttons, which is a step, from one of the sticks, which isn't.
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
            text: String::new(),
            gamepad: Gamepad::default(),
            previous_gamepad: Gamepad::default(),
            buttons: [ButtonState::default(); 3],
            keys_down: [false; 256],
            keys_pressed: Vec::new(),
            keys_released: Vec::new(),
            step_gamepad_buttons: 0,
        }
    }
}

impl Input {
    // Splits a frame's events into its steps. Each event that does something
    // ends a step: a press, a release, the wheel, or a change of the gamepad's
    // buttons. What only moves the pointer or the sticks before it is in its
    // step, so that it happens where they left the pointer. Moves of the
    // pointer after the last such event are a step of their own, so that the
    // event happens where the pointer was then. A frame with no events is one
    // step with none.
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
        self.text.clear();
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.previous_gamepad = self.gamepad;
        let before = self.pointer;
        // How far the placements took the pointer, which isn't motion.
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

    fn apply(&mut self, event: &Event) {
        // The pointer starts in the middle, with the mice's first event.
        if matches!(event, Event::MouseMoved { .. } | Event::ButtonPressed(_) | Event::ButtonReleased(_) | Event::Wheel(_)) && self.pointer.is_none() {
            self.pointer = Some(moved_pointer(None, 0.0, 0.0, self.size));
        }
        match event {
            Event::MouseMoved { x, y } => self.pointer = Some(moved_pointer(self.pointer, *x, *y, self.size)),
            Event::PointerPlaced(at) | Event::PointerMoved(at) => self.pointer = Some(moved_pointer(Some(*at), 0.0, 0.0, self.size)),
            Event::ButtonPressed(button) => {
                let time = self.time;
                let position = self.pointer.unwrap_or_default();
                let state = &mut self.buttons[button.index()];
                let again = state.clicks > 0
                    && time - state.press_time <= DOUBLE_CLICK_TIME
                    && position.distance(state.press_position) <= DOUBLE_CLICK_DISTANCE;
                state.clicks = if again { state.clicks + 1 } else { 1 };
                state.down = true;
                state.pressed = true;
                state.press_time = time;
                state.press_position = position;
            }
            Event::ButtonReleased(button) => {
                let state = &mut self.buttons[button.index()];
                if state.down {
                    state.down = false;
                    state.released = true;
                }
            }
            Event::Wheel(notches) => self.wheel += *notches,
            Event::KeyPressed(key) => {
                self.keys_down[key.0 as usize] = true;
                self.keys_pressed.push(*key);
                let modifiers = self.modifiers();
                if !modifiers.control
                    && !modifiers.alt
                    && let Some(character) = typed(*key, modifiers.shift)
                {
                    self.text.push(character);
                }
            }
            Event::KeyReleased(key) => {
                let index = key.0 as usize;
                if self.keys_down[index] {
                    self.keys_down[index] = false;
                    self.keys_released.push(*key);
                }
            }
            Event::Gamepad(reading) => self.gamepad = *reading,
        }
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
        if let Some(pointer) = self.pointer {
            self.pointer = Some(moved_pointer(Some(pointer), 0.0, 0.0, size));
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

    // 2 for a double-click.
    pub fn clicks(&self, button: MouseButton) -> u32 {
        self.buttons[button.index()].clicks
    }

    pub fn press_position(&self, button: MouseButton) -> Point {
        self.buttons[button.index()].press_position
    }

    pub fn any_button_down(&self) -> bool {
        self.buttons.iter().any(|button| button.down)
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

    pub fn keys_held(&self) -> Vec<Key> {
        (0..=255u8).map(Key).filter(|key| self.key_down(*key)).collect()
    }

    pub fn modifiers(&self) -> Modifiers {
        Modifiers::new(self.key_down(Key::CONTROL), self.key_down(Key::SHIFT), self.key_down(Key::ALT))
    }

    // With exactly its modifiers.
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

// Where motion of x and y counts moves the pointer from `from`, or from the
// frame's middle if it's nowhere yet. It stays from 0 to the frame's width or
// height less 1, as SDL keeps its own. In f64, so that motion_to's motion lands
// on its point exactly.
pub fn moved_pointer(from: Option<Point>, x: f64, y: f64, size: Size) -> Point {
    let from = from.unwrap_or(Point::new(size.width / 2.0, size.height / 2.0));
    let inside = |at: f64, extent: f32| at.clamp(0.0, (extent as f64 - 1.0).max(0.0)) as f32;
    Point::new(inside(from.x as f64 + x * MOUSE_SENSITIVITY, size.width), inside(from.y as f64 + y * MOUSE_SENSITIVITY, size.height))
}

// The motion that moves the pointer from `from` to `to`, for tests and scripts.
pub fn motion_to(from: Option<Point>, to: Point, size: Size) -> Event {
    let from = from.unwrap_or(Point::new(size.width / 2.0, size.height / 2.0));
    Event::MouseMoved {
        x: (to.x as f64 - from.x as f64) / MOUSE_SENSITIVITY,
        y: (to.y as f64 - from.y as f64) / MOUSE_SENSITIVITY,
    }
}
