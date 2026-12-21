// Turns a frame's GameInput readings into the interface's events, in the order
// of GameInput's stream. The window's focus changes and Windows' cursor's
// moves, which GameInput doesn't have, go among them by their times.
//
// - As focus goes, GameInput gives each device a reading at rest, and nothing
//   more until focus comes back. The reader lets go of everything held itself
//   too, in case that reading is lost.
// - As focus comes, GameInput doesn't report the keys and mouse buttons held
//   from before, but reports each gamepad's whole state, whatever time it gives
//   that reading. The reader ignores the buttons in it until they're let go of.
// - A mouse's motion and wheels are running totals, which GameInput goes on
//   adding up without focus, and which the reading at rest has as 0, without
//   relative positions. So as focus comes, a mouse's first reading with
//   relative positions only says where its totals are.
// - The interface gets the release only of what it got the press of.

use gameinput_bindings_raw::*;
use windows_bindings_raw::*;

use crate::drawing::geometry::Point;
use crate::input::devices::{Gamepad, GamepadButtons, Key, Modifiers, MouseButton as Button, Shortcut};
use crate::input::events::Event;
use crate::platform::cursor::CursorMode;
use crate::platform::input_devices::{Device, Devices, Reading};
use crate::platform::window::{CursorMove, FocusChange, Window};

#[derive(Clone, Debug, Default)]
pub struct FrameRead {
    pub events: Vec<Event>,
    // When the readings that count for input latency came, in the counter's
    // ticks.
    pub input_times: Vec<i64>,
    // Whether the shortcut that quits was pressed. `events` are only what came
    // before it.
    pub quit: bool,
    // As the frame's input leaves it.
    pub cursor_mode: CursorMode,
}

type HeldKeys = Vec<Key>;

// The totals are the last reading's, or none if it had no relative positions,
// and none again once focus goes.
#[derive(Clone, Copy, Debug, Default)]
struct Mouse {
    buttons: GameInputMouseButtons,
    totals: Option<Totals>,
}

#[derive(Clone, Copy, Debug)]
struct Totals {
    x: i64,
    y: i64,
    wheel_x: i64,
    wheel_y: i64,
}

pub struct InputReader {
    // Whether the gamepad goes to the interface, as Options::gamepad says.
    gamepad: bool,
    focused: bool,
    // When the window last got focus, in the counter's ticks.
    focus_time: i64,
    // By device, like the mice and the gamepads.
    keyboards: Vec<(Option<usize>, HeldKeys)>,
    keys_down: [bool; 256],
    // The keys whose presses the interface got.
    keys_sent: [bool; 256],
    mice: Vec<(Option<usize>, Mouse)>,
    // The buttons held on any mouse, as bits by Button.
    buttons_down: u32,
    // Those whose presses the interface didn't get.
    ignored_buttons: u32,
    gamepads: Vec<(Option<usize>, Gamepad)>,
    // The gamepads' buttons held since before focus came.
    gamepad_ignored: u32,
    // The gamepads whose first reading since focus came hasn't come.
    catching_up: Vec<Option<usize>>,
    // The buttons in the last Gamepad event.
    gamepad_sent: u32,
    // Whether the window keeps Windows' cursor, at this point in the frame's
    // input, and at its end.
    keeping: bool,
    keeps_after: bool,
    // Where the window placed the pointer since the last frame, if it did.
    placed: Option<Point>,
    quit: bool,
    // At this point in the frame's input.
    cursor_mode: CursorMode,
}

// By each device's last connection or disconnection in the frame, so that one
// that disconnects and connects again stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connections {
    pub gamepads: Vec<usize>,
    pub disconnected: Vec<usize>,
}

pub fn connections(events: &[(GameInputDeviceEvent, Device)]) -> Connections {
    let connection = |event: &GameInputDeviceEvent| *event == GameInputDeviceEventConnected || *event == GameInputDeviceEventDisconnected;
    let mut connections = Connections::default();
    for (index, (event, device)) in events.iter().enumerate() {
        let later = events[index + 1..].iter().any(|(later, other)| other.id == device.id && connection(later));
        if !connection(event) || later {
            continue;
        }
        if *event == GameInputDeviceEventDisconnected {
            connections.disconnected.push(device.id);
        } else if device.supported_input & GameInputKindGamepad != 0 {
            connections.gamepads.push(device.id);
        }
    }
    connections
}

#[derive(Clone, Debug, Default)]
pub struct WindowState {
    pub focus_changes: Vec<FocusChange>,
    pub keeps_cursor: bool,
    pub pointer_placed: Option<Point>,
    pub cursor_mode: CursorMode,
    pub cursor_moves: Vec<CursorMove>,
}

impl WindowState {
    pub fn take(window: &mut Window) -> Self {
        Self {
            focus_changes: window.take_focus_changes(),
            keeps_cursor: window.keeps_cursor(),
            pointer_placed: window.take_pointer_placed(),
            cursor_mode: window.cursor_mode(),
            cursor_moves: window.take_cursor_moves(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Found {
    Focus(FocusChange),
    Cursor(CursorMove),
}

impl Found {
    fn time(&self) -> i64 {
        match self {
            Found::Focus(change) => change.time,
            Found::Cursor(moved) => moved.time,
        }
    }
}

impl InputReader {
    pub fn new(gamepad: bool) -> Self {
        Self {
            gamepad,
            focused: false,
            focus_time: i64::MIN,
            keyboards: Vec::new(),
            keys_down: [false; 256],
            keys_sent: [false; 256],
            mice: Vec::new(),
            buttons_down: 0,
            ignored_buttons: 0,
            gamepads: Vec::new(),
            gamepad_ignored: 0,
            catching_up: Vec::new(),
            gamepad_sent: 0,
            keeping: false,
            keeps_after: false,
            placed: None,
            quit: false,
            cursor_mode: CursorMode::default(),
        }
    }

    fn mouse_open(&self) -> bool {
        self.focused && self.keeping
    }

    // The buttons held count again only once they're let go of.
    fn close_mouse(&mut self, events: &mut Vec<Event>) {
        for button in Button::ALL {
            let bit = 1 << button as u32;
            if self.buttons_down & bit != 0 && self.ignored_buttons & bit == 0 {
                events.push(Event::ButtonReleased(button));
            }
        }
        self.ignored_buttons = self.buttons_down;
    }

    fn open_mouse(&mut self, events: &mut Vec<Event>) {
        if let Some(at) = self.placed {
            events.push(Event::PointerPlaced(at));
        }
    }

    pub fn frame(&mut self, devices: Option<&Devices>, window: &WindowState) -> FrameRead {
        let mut readings = Vec::new();
        let mut disconnected = Vec::new();
        if let Some(devices) = devices {
            let connections = connections(devices.device_events());
            for gamepad in connections.gamepads {
                self.gamepad_connected(gamepad);
            }
            disconnected = connections.disconnected;
            for reading in devices.readings() {
                readings.push((devices.qpc(reading.timestamp), reading.clone()));
            }
        }
        self.read(&readings, &disconnected, window)
    }

    // `readings` are in the stream's order, each with its time on the counter.
    pub fn read(&mut self, readings: &[(i64, Reading)], disconnected: &[usize], window: &WindowState) -> FrameRead {
        let mut frame = FrameRead::default();
        // The window lets go of the cursor, or starts to keep it, between
        // frames, so without a focus change, the mice's input stops or starts
        // at the frame's start. With one, it does at the focus change.
        self.keeps_after = window.keeps_cursor;
        self.placed = window.pointer_placed;
        self.cursor_mode = window.cursor_mode;
        if window.focus_changes.is_empty() {
            if self.mouse_open() && !window.keeps_cursor {
                self.close_mouse(&mut frame.events);
            }
            self.keeping = window.keeps_cursor;
            if self.mouse_open() {
                self.open_mouse(&mut frame.events);
            }
        }
        // What the window found goes before the first reading that's later, a
        // focus change first if two have the same time. The readings keep the
        // stream's order, whatever their times.
        let mut changes = window.focus_changes.clone();
        changes.sort_by_key(|change| change.time);
        // GameInput's reading of a gamepad as focus comes can come before the
        // focus change, after it, or in a later frame.
        let mut focused = self.focused;
        let gets_focus = changes.iter().any(|change| {
            let gets = change.gained && !focused;
            focused = change.gained;
            gets
        });
        if gets_focus {
            self.catching_up = self.gamepads.iter().map(|(device, _)| *device).collect();
        }
        let mut found: Vec<Found> = changes.into_iter().map(Found::Focus).chain(window.cursor_moves.iter().copied().map(Found::Cursor)).collect();
        found.sort_by_key(Found::time);
        let mut found = found.into_iter().peekable();
        for (time, reading) in readings {
            while let Some(next) = found.next_if(|next| next.time() <= *time) {
                self.found(next, &mut frame.events);
            }
            self.reading(*time, reading, &mut frame);
            if self.quit {
                frame.quit = std::mem::take(&mut self.quit);
                frame.cursor_mode = self.cursor_mode;
                return frame;
            }
        }
        for next in found {
            self.found(next, &mut frame.events);
        }
        if self.mouse_open() && !window.keeps_cursor {
            self.close_mouse(&mut frame.events);
        }
        self.keeping = window.keeps_cursor;

        // GameInput's device events have no times, so a device that's unplugged
        // lets go of what it held after the frame's readings, which are all
        // from before it went.
        let unplugged = |device: &Option<usize>| device.is_some_and(|device| disconnected.contains(&device));
        if self.gamepads.iter().any(|(device, _)| unplugged(device)) {
            self.gamepads.retain(|(device, _)| !unplugged(device));
            self.catching_up.retain(|device| !unplugged(device));
            self.gamepads_changed(&mut frame.events);
        }
        if self.keyboards.iter().any(|(device, _)| unplugged(device)) {
            self.keyboards.retain(|(device, _)| !unplugged(device));
            self.update_keys(&mut frame.events);
        }
        if self.mice.iter().any(|(device, _)| unplugged(device)) {
            self.mice.retain(|(device, _)| !unplugged(device));
            self.update_buttons(&mut frame.events);
        }

        if self.gamepad && self.focused {
            self.send_gamepad(&mut frame.events);
        }
        frame.cursor_mode = self.cursor_mode;
        frame
    }

    fn found(&mut self, found: Found, events: &mut Vec<Event>) {
        match found {
            Found::Focus(change) => self.focus_change(change, events),
            Found::Cursor(moved) => {
                if self.mouse_open() && self.cursor_mode == CursorMode::Windows {
                    events.push(Event::PointerMoved(moved.at));
                }
            }
        }
    }

    fn focus_change(&mut self, change: FocusChange, events: &mut Vec<Event>) {
        if change.gained {
            if !self.focused {
                self.focused = true;
                self.focus_time = change.time;
                self.keeping = self.keeps_after;
                if self.keeping {
                    self.open_mouse(events);
                }
                // Held since before focus came.
                self.ignored_buttons = self.buttons_down;
                self.gamepad_ignored = self.combined_gamepad().buttons.0;
                // Without the buttons held, so that a press after this in the
                // same frame is a press.
                if self.gamepad {
                    self.send_gamepad(events);
                }
            }
        } else if self.focused {
            if self.mouse_open() {
                self.close_mouse(events);
            }
            // Modifiers go last, as in update_keys.
            let modifiers = [Key::SHIFT.0, Key::CONTROL.0, Key::ALT.0];
            let others = (0..=255u8).filter(|code| !modifiers.contains(code));
            for code in others.chain(modifiers) {
                if std::mem::replace(&mut self.keys_sent[code as usize], false) {
                    events.push(Event::KeyReleased(Key(code)));
                }
            }
            if self.gamepad {
                events.push(Event::Gamepad(Gamepad {
                    connected: !self.gamepads.is_empty(),
                    ..Gamepad::default()
                }));
                self.gamepad_sent = 0;
            }
            self.focused = false;
            self.keyboards.clear();
            self.keys_down = [false; 256];
            self.keys_sent = [false; 256];
            for (_, mouse) in &mut self.mice {
                *mouse = Mouse::default();
            }
            self.buttons_down = 0;
            self.ignored_buttons = 0;
        }
    }

    // It's at rest until it reads.
    pub fn gamepad_connected(&mut self, device: usize) {
        if !self.gamepads.iter().any(|(known, _)| *known == Some(device)) {
            self.gamepads.push((
                Some(device),
                Gamepad {
                    connected: true,
                    ..Gamepad::default()
                },
            ));
        }
    }

    // A reading can have more than one kind of input, like a keyboard's with a
    // trackball.
    fn reading(&mut self, time: i64, reading: &Reading, frame: &mut FrameRead) {
        // A reading from before the window got focus is input without focus,
        // whenever it comes.
        let focused = self.focused;
        self.focused = focused && time >= self.focus_time;
        let kinds = reading.kinds;
        if kinds & GameInputKindKeyboard != 0 {
            self.keyboard(reading, &mut frame.events);
        }
        if kinds & GameInputKindMouse != 0 {
            self.mouse(reading, &mut frame.events);
        }
        if kinds & GameInputKindGamepad != 0 {
            let state = gamepad(&reading.gamepad);
            // What it holds was held before focus came, but the interface keeps
            // what it has already, from another gamepad.
            if let Some(index) = self.catching_up.iter().position(|device| *device == reading.device) {
                self.catching_up.swap_remove(index);
                self.gamepad_ignored |= state.buttons.0 & !self.gamepad_sent;
            }
            match self.gamepads.iter_mut().find(|(device, _)| *device == reading.device) {
                Some((_, known)) => *known = state,
                None => self.gamepads.push((reading.device, state)),
            }
            self.gamepads_changed(&mut frame.events);
        }
        // Not a device's state as the walk first found it, which can be from
        // long before.
        let counts = !reading.state && (kinds & GameInputKindKeyboard != 0 || (kinds & GameInputKindMouse != 0 && self.mouse_open()) || (self.gamepad && kinds & GameInputKindGamepad != 0));
        if self.focused && counts {
            frame.input_times.push(time);
        }
        self.focused = focused;
    }

    // A button is held while any gamepad holds it, a trigger is pulled as far
    // as any pulls it, and each stick is the one that's pushed furthest, so
    // that a gamepad at rest never covers the one in use.
    fn combined_gamepad(&self) -> Gamepad {
        let mut combined = Gamepad {
            connected: !self.gamepads.is_empty(),
            ..Gamepad::default()
        };
        let pushed = |stick: Point| stick.x * stick.x + stick.y * stick.y;
        for (_, pad) in &self.gamepads {
            combined.buttons.0 |= pad.buttons.0;
            combined.left_trigger = combined.left_trigger.max(pad.left_trigger);
            combined.right_trigger = combined.right_trigger.max(pad.right_trigger);
            if pushed(pad.left_stick) > pushed(combined.left_stick) {
                combined.left_stick = pad.left_stick;
            }
            if pushed(pad.right_stick) > pushed(combined.right_stick) {
                combined.right_stick = pad.right_stick;
            }
        }
        combined
    }

    fn gamepads_changed(&mut self, events: &mut Vec<Event>) {
        let held = self.combined_gamepad().buttons.0;
        self.gamepad_ignored = if self.focused { self.gamepad_ignored & held } else { held };
        if self.gamepad && self.focused && self.gamepad_buttons() != self.gamepad_sent {
            self.send_gamepad(events);
        }
    }

    fn gamepad_buttons(&self) -> u32 {
        self.combined_gamepad().buttons.0 & !self.gamepad_ignored
    }

    fn send_gamepad(&mut self, events: &mut Vec<Event>) {
        let mut state = self.combined_gamepad();
        state.buttons.0 = self.gamepad_buttons();
        self.gamepad_sent = state.buttons.0;
        events.push(Event::Gamepad(state));
    }

    fn keyboard(&mut self, reading: &Reading, events: &mut Vec<Event>) {
        let keys: HeldKeys = reading.keys.iter().filter_map(key).collect();
        match self.keyboards.iter_mut().find(|(device, _)| *device == reading.device) {
            Some((_, held)) => *held = keys,
            None => self.keyboards.push((reading.device, keys)),
        }
        self.update_keys(events);
    }

    fn update_keys(&mut self, events: &mut Vec<Event>) {
        let mut down = [false; 256];
        for (_, held) in &self.keyboards {
            for key in held {
                down[key.0 as usize] = true;
            }
        }
        // Of the keys that change in one reading, Shift, Ctrl and Alt are let
        // go of last, and pressed first, so that a Ctrl+Backspace in one
        // reading isn't a Backspace.
        let modifiers = [Key::SHIFT.0, Key::CONTROL.0, Key::ALT.0];
        let others = (0..=255u8).filter(|code| !modifiers.contains(code));
        for code in others.clone().chain(modifiers).map(usize::from) {
            let held = down[code];
            if self.keys_down[code] && !held {
                self.keys_down[code] = false;
                if std::mem::replace(&mut self.keys_sent[code], false) {
                    events.push(Event::KeyReleased(Key(code as u8)));
                }
            }
        }
        for code in modifiers.into_iter().chain(others).map(usize::from) {
            let held = down[code];
            if !self.keys_down[code] && held {
                self.keys_down[code] = true;
                if self.focused {
                    let key = Key(code as u8);
                    let shortcut = Shortcut::new(self.modifiers_sent(), key);
                    if shortcut == Shortcut::QUIT {
                        self.quit = true;
                    } else if shortcut == Shortcut::TOGGLE_CURSOR {
                        self.cursor_mode = self.cursor_mode.other();
                    } else {
                        events.push(Event::KeyPressed(key));
                        self.keys_sent[code] = true;
                    }
                }
            }
        }
    }

    // As the interface has them, so that a shortcut is the same here as there.
    // One held as focus came counts only once it's pressed again.
    fn modifiers_sent(&self) -> Modifiers {
        let sent = |key: Key| self.keys_sent[key.0 as usize];
        Modifiers::new(sent(Key::CONTROL), sent(Key::SHIFT), sent(Key::ALT))
    }

    fn mouse(&mut self, reading: &Reading, events: &mut Vec<Event>) {
        let state = reading.mouse;
        let totals = (state.positions & GameInputMouseRelativePosition != 0).then_some(Totals {
            x: state.positionX,
            y: state.positionY,
            wheel_x: state.wheelX,
            wheel_y: state.wheelY,
        });
        let index = match self.mice.iter().position(|(device, _)| *device == reading.device) {
            Some(index) => index,
            None => {
                self.mice.push((reading.device, Mouse::default()));
                self.mice.len() - 1
            }
        };
        let mouse = &mut self.mice[index].1;
        mouse.buttons = state.buttons;
        let previous = std::mem::replace(&mut mouse.totals, totals);
        // The totals wrap around an i64's ends, and the wheels' are in Windows'
        // units of 120 a notch. The motion comes first: a reading with a press
        // has the motion before it.
        let change = match (previous, totals) {
            (Some(previous), Some(totals)) if self.mouse_open() => Some((previous, totals)),
            _ => None,
        };
        if let Some((previous, totals)) = change {
            let (x, y) = (totals.x.wrapping_sub(previous.x), totals.y.wrapping_sub(previous.y));
            if (x, y) != (0, 0) && self.cursor_mode == CursorMode::GameInput {
                events.push(Event::MouseMoved { x: x as f64, y: y as f64 });
            }
        }
        self.update_buttons(events);
        if let Some((previous, totals)) = change {
            let turned = Point::new(
                totals.wheel_x.wrapping_sub(previous.wheel_x) as f32 / WHEEL_DELTA as f32,
                totals.wheel_y.wrapping_sub(previous.wheel_y) as f32 / WHEEL_DELTA as f32,
            );
            if turned != Point::default() {
                events.push(Event::Wheel(turned));
            }
        }
    }

    fn update_buttons(&mut self, events: &mut Vec<Event>) {
        let mut down = 0;
        for (_, mouse) in &self.mice {
            down |= button_bits(mouse.buttons);
        }
        for button in Button::ALL {
            let bit = 1 << button as u32;
            if down & bit != 0 && self.buttons_down & bit == 0 {
                self.buttons_down |= bit;
                if self.mouse_open() && self.ignored_buttons & bit == 0 {
                    events.push(Event::ButtonPressed(button));
                } else {
                    self.ignored_buttons |= bit;
                }
            } else if down & bit == 0 && self.buttons_down & bit != 0 {
                self.buttons_down &= !bit;
                if self.ignored_buttons & bit != 0 {
                    self.ignored_buttons &= !bit;
                } else if self.mouse_open() {
                    events.push(Event::ButtonReleased(button));
                }
            }
        }
    }
}

fn key(state: &GameInputKeyState) -> Option<Key> {
    let mut code = state.virtualKey as u32;
    if code == 0 {
        code = unsafe { MapVirtualKeyW(state.scanCode, MAPVK_VSC_TO_VK_EX as u32) };
    }
    let code = match code {
        1..=0xFE => code as u8,
        _ => return None,
    };
    Some(Key(code).merged())
}

fn button_bits(buttons: GameInputMouseButtons) -> u32 {
    let mut bits = 0;
    for (button, flag) in [
        (Button::Left, GameInputMouseLeftButton),
        (Button::Right, GameInputMouseRightButton),
        (Button::Middle, GameInputMouseMiddleButton),
    ] {
        if buttons & flag != 0 {
            bits |= 1 << button as u32;
        }
    }
    bits
}

pub fn gamepad(state: &GameInputGamepadState) -> Gamepad {
    Gamepad {
        connected: true,
        left_stick: Point::new(state.leftThumbstickX, state.leftThumbstickY),
        right_stick: Point::new(state.rightThumbstickX, state.rightThumbstickY),
        left_trigger: state.leftTrigger,
        right_trigger: state.rightTrigger,
        // GameInput's bits for these buttons are the interface's.
        buttons: GamepadButtons(state.buttons as u32 & 0x3FFF),
    }
}
