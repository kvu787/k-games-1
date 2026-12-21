// Turns a frame's GameInput readings (platform/input_devices.rs) into the
// interface's events (input/events.rs), in the order of GameInput's stream,
// which is the order the input happened in, with the window's focus changes,
// and in Windows' cursor mode, where Windows' cursor went, which come from
// the window and not from GameInput, put among them by their times. Nothing
// here reorders the readings:
//
// - Keys come from keyboards' readings, which are the keys held down. Shift,
//   Ctrl and Alt are the same keys on the left and the right. A held key
//   doesn't repeat: GameInput's readings don't, and the reader doesn't make
//   repeats of its own. Typed text isn't the reader's: the interface makes
//   it from the keys (see input/typing.rs).
// - The mouse's buttons, wheels and motion come from mice's readings, in
//   the stream's order, the motion in GameInput's counts, which move the
//   interface's pointer (see input/events.rs) in GameInput's cursor mode,
//   while the window keeps Windows' cursor, hidden (see platform/window.rs
//   and platform/cursor.rs).
//   Only mice's relative motion counts, not the absolute positions of a pen
//   or a touch screen.
// - In Windows' cursor mode, which Ctrl+Shift+Alt+F11 switches to, the
//   mice's motion moves nothing, and Windows' cursor moves the pointer
//   instead, to where the window found it went, with Event::PointerMoved,
//   at the time it found it, which can be a little after the cursor moved,
//   while the mice's input reaches the interface. Their buttons and wheels
//   still come from their readings. The press of Ctrl+Shift+Alt+F11 changes
//   the mode from its point in the stream on: the mice's motion before it
//   moves the pointer, and Windows' cursor after it, or the other way
//   around. Windows' cursor's moves come only while the window is in
//   Windows' cursor mode, which it switches to as the frame's input left it
//   once the frame has had it, so a frame that switches to it has none
//   after its press, and Windows' cursor shows where the frame left the
//   pointer.
//   A mouse's motion and wheels are running totals, which only its readings
//   with relative positions have: GameInput gives each mouse a reading as
//   focus goes that has none, and whose totals are 0, and goes on adding up
//   a mouse's motion and wheels while the program doesn't have focus, as
//   measured with GameInput 4.0.306. So such a reading neither moves nor
//   turns the wheel, and each mouse starts over as focus goes:
//   its first reading with relative positions after that only says where its
//   totals are, and motion and turns made in another program never count.
// - Each gamepad keeps its own state, from its own readings, and the
//   interface's gamepad is all of them at once: a button is held while any
//   gamepad holds it, a trigger is pulled as far as any gamepad pulls it, and
//   each stick is the one that's pushed furthest, so that a gamepad at rest,
//   whose sticks may read thousands of times a second, never covers the one
//   in use. Each change of its buttons is an event at its reading, so that a
//   button pressed and let go of within a frame counts, and the frame's last
//   event is its state as the frame leaves it.
// - A gamepad is known from when it connects, and a device that's unplugged
//   lets go of what it held after the frame's readings, as GameInput doesn't
//   say when it went.
// - Ctrl+Shift+Alt+F12 and Ctrl+Shift+Alt+F11 are the platform's, and never
//   reach the interface: F12's press while the interface has Ctrl, Shift and
//   Alt held quits, and F11's switches the cursor's mode (see
//   platform/cursor.rs), from that point in the stream on. F12 and F11
//   alone, or with fewer of them, are keys like any other.
// - The mice's input reaches the interface only while the window keeps
//   Windows' cursor, hidden or, in Windows' cursor mode, shown (see
//   platform/cursor.rs): not while it doesn't, when Windows' arrow moves
//   free and the pointer would move apart from it, like
//   while a click that was going on elsewhere as the window got focus is
//   held, before the window keeps it. A click on the window that gives it
//   focus keeps it at once, so the mice's motion moves the pointer while
//   that click is held, though the click itself does only that. As the
//   mice's input starts, the pointer is placed where the window placed it
//   as it started to keep the cursor, where Windows' cursor was, or the
//   middle (see platform/cursor.rs), with Event::PointerPlaced, and as it
//   stops, the buttons it pressed are let go of.
//
// The window's focus isn't the interface's: it gets no events of focus, and
// none without it. GameInput gives none either, as the library leaves its
// background input off (see platform/input_devices.rs): as focus goes, it
// gives each device a reading at rest, which lets go of everything held.
// The reader lets go of it all itself, in case that reading was lost: a
// release for each key and mouse button whose press the interface got, and
// the gamepad at rest, so that nothing stays held. GameInput doesn't report
// keys and mouse buttons held from before focus at all, like the click that
// gives the window focus, but reports a gamepad's whole state, whose held
// buttons the reader ignores until they're let go of. The interface gets a
// key's or a button's release only if it got its press. A reading from
// before the window got focus is input without it even when it comes in a
// later frame than the focus change, like that reading of a gamepad if
// GameInput is late with it. Whatever time GameInput gives that reading,
// each gamepad's first reading in the frame that gets focus, or after it, is
// that one, and the buttons that it holds were held before focus came, so
// the reader ignores them too, unless the interface has them already, from
// another gamepad.

use gameinput_bindings_raw::*;
use windows_bindings_raw::*;

use crate::drawing::geometry::Point;
use crate::input::devices::{Gamepad, GamepadButtons, Key, Modifiers, MouseButton as Button, Shortcut};
use crate::input::events::Event;
use crate::platform::cursor::CursorMode;
use crate::platform::input_devices::{Device, Devices, Reading};
use crate::platform::window::{CursorMove, FocusChange, Window};

// What a frame read: the frame's events, for its FrameInput (see
// input/events.rs), and what the platform does with the rest.
#[derive(Clone, Debug, Default)]
pub struct FrameRead {
    pub events: Vec<Event>,
    // The times of the readings that the frame took, as the counter's ticks,
    // in the stream's order: where each one's input latency starts.
    pub input_times: Vec<i64>,
    // Whether Ctrl+Shift+Alt+F12 was pressed, which quits: the frame's
    // events are what came before it, which happen, and nothing after it
    // does.
    pub quit: bool,
    // The cursor's mode as the frame's input leaves it, which
    // Ctrl+Shift+Alt+F11 switches, for the window to take on.
    pub cursor_mode: CursorMode,
}

// A keyboard's held keys.
type HeldKeys = Vec<Key>;

// A mouse's buttons, and its motion's and wheels' running totals as its last
// reading with relative positions had them, which the next one's motion and
// turns are from: none until it has one, and none again once focus goes, or
// a reading without them comes.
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
    // When the window last got focus, as the counter's ticks.
    focus_time: i64,
    // Each keyboard's held keys, by device.
    keyboards: Vec<(Option<usize>, HeldKeys)>,
    keys_down: [bool; 256],
    // The keys whose presses the interface got, whose releases it gets.
    keys_sent: [bool; 256],
    // Each mouse, by device.
    mice: Vec<(Option<usize>, Mouse)>,
    // The mouse buttons held, as bits by Button, on any mouse.
    buttons_down: u32,
    // Buttons whose presses the interface didn't get, whose releases it
    // doesn't either.
    ignored_buttons: u32,
    // Each gamepad's state, by device.
    gamepads: Vec<(Option<usize>, Gamepad)>,
    // The gamepads' buttons held without focus, which the interface doesn't
    // get until they're let go of.
    gamepad_ignored: u32,
    // The gamepads, by device, whose first reading since the window last got
    // focus hasn't come.
    catching_up: Vec<Option<usize>>,
    // The buttons that the last Gamepad event told the interface of.
    gamepad_sent: u32,
    // Whether the window keeps Windows' cursor as the frame reads, and as the
    // frame's reads end.
    keeping: bool,
    keeps_after: bool,
    // Where the window placed the pointer as it last started to keep the
    // cursor, since the last frame, if it did: see WindowState.
    placed: Option<Point>,
    // Whether Ctrl+Shift+Alt+F12 was pressed in the frame.
    quit: bool,
    // The cursor's mode at this point in the frame's input.
    cursor_mode: CursorMode,
}

// What a frame's device events say about devices' connections: the gamepads
// that connected, and the devices that disconnected, by each device's last
// connection or disconnection in the frame, so that one that disconnects and
// connects again stays, and one that connects and then changes, like its
// XInput index, is connected.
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

// What the window says for a frame: when it got or lost focus, whether it
// keeps Windows' cursor, where it placed the pointer, in the client area,
// as it last started to keep the cursor, if it did since the last frame:
// where Windows' cursor was, or the middle, which the pointer goes to as the
// mice's input starts, the cursor's mode, which the frame starts in, and in
// Windows' cursor mode, where Windows' cursor went, and when.
#[derive(Clone, Debug, Default)]
pub struct WindowState {
    pub focus_changes: Vec<FocusChange>,
    pub keeps_cursor: bool,
    pub pointer_placed: Option<Point>,
    pub cursor_mode: CursorMode,
    pub cursor_moves: Vec<CursorMove>,
}

impl WindowState {
    // What the window says for the frame that reads its input now.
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

// What the window found, among the readings by its time.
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

    // Whether the mice's input reaches the interface: while the window has
    // focus and keeps Windows' cursor.
    fn mouse_open(&self) -> bool {
        self.focused && self.keeping
    }

    // The mice's input stops: the buttons it pressed are let go of, and
    // those held count again only once they're let go of.
    fn close_mouse(&mut self, events: &mut Vec<Event>) {
        for button in Button::ALL {
            let bit = 1 << button as u32;
            if self.buttons_down & bit != 0 && self.ignored_buttons & bit == 0 {
                events.push(Event::ButtonReleased(button));
            }
        }
        self.ignored_buttons = self.buttons_down;
    }

    // The mice's input starts, as the window started to keep the cursor: the
    // pointer is placed where Windows' cursor was then.
    fn open_mouse(&mut self, events: &mut Vec<Event>) {
        if let Some(at) = self.placed {
            events.push(Event::PointerPlaced(at));
        }
    }

    // The frame's events, from the devices' readings since the last frame, in
    // the stream's order, and what the window says.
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

    // The frame's events from its readings, in the stream's order, each with
    // its time on the counter, from the devices that disconnected, and from
    // what the window says.
    pub fn read(&mut self, readings: &[(i64, Reading)], disconnected: &[usize], window: &WindowState) -> FrameRead {
        let mut frame = FrameRead::default();
        // The window keeps the cursor or lets it go between frames, as it
        // checks its focus: what it says is as of the frame's end. Without a
        // focus change in the frame, letting it go, while the window has
        // focus, stops the mice's input from the frame's start, as the
        // cursor went before any of the frame's readings could reach the
        // screen. With one, the cursor went as the focus changed, which the
        // reader takes in the stream's order: losing focus lets go of
        // everything held there, and gaining it keeps the cursor as the
        // window does as the frame ends. Where the window started to keep it,
        // the mice's input starts with the pointer where Windows' cursor was:
        // from the frame's start, or as focus comes.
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
        // The window's focus changes, and Windows' cursor's moves, go before
        // the first reading that's later, a focus change first if one was
        // found at the same time, and the readings keep the stream's order,
        // whatever their times. Ctrl+Shift+Alt+F12 quits, so nothing after
        // it happens.
        let mut changes = window.focus_changes.clone();
        changes.sort_by_key(|change| change.time);
        // In a frame that gets focus, each gamepad's first reading is
        // GameInput's reading of it as focus comes, before the focus change
        // or after it, as GameInput's time for it says, or in a later frame.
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

        // A device that's unplugged lets go of what it held: a gamepad's
        // state goes, and a keyboard's keys and a mouse's buttons are
        // released, unless another device holds them. GameInput's device
        // events have no times, so this comes after the frame's readings,
        // which are all from before the device went: a reading of its that
        // came in the same frame mustn't bring it back, with what it held
        // stuck down.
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

    // What the window found: a focus change, or where Windows' cursor went,
    // which the pointer follows in Windows' cursor mode, while the mice's
    // input reaches the interface.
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

    // The window got or lost focus, at a time on the counter.
    fn focus_change(&mut self, change: FocusChange, events: &mut Vec<Event>) {
        if change.gained {
            if !self.focused {
                self.focused = true;
                self.focus_time = change.time;
                self.keeping = self.keeps_after;
                if self.keeping {
                    self.open_mouse(events);
                }
                // What's held now was pressed without focus, which the
                // interface gets nothing of until it's let go of.
                self.ignored_buttons = self.buttons_down;
                self.gamepad_ignored = self.combined_gamepad().buttons.0;
                // The gamepad as it is, without the buttons held, which count
                // once they're let go of, so that a press after this, in the
                // same frame, is a press.
                if self.gamepad {
                    self.send_gamepad(events);
                }
            }
        } else if self.focused {
            // Everything held is let go of, on this step: the buttons that
            // the mice pressed, the keys whose presses the interface got,
            // others before Shift, Ctrl and Alt, as in update_keys, and the
            // gamepad, which goes to rest.
            if self.mouse_open() {
                self.close_mouse(events);
            }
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
            // Keys and mouse buttons go with focus: GameInput gives each
            // device a reading at rest as focus goes, and none of what's
            // held or let go of until focus comes back, so whatever the
            // reader last had is no longer so, even if that reading was lost.
            // Each mouse starts over too, as GameInput goes on adding up its
            // motion and wheels without focus.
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

    // A gamepad that connected, which is known from then on, at rest until it
    // reads, so that the interface's gamepad is connected while one is.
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

    // A reading, at its time on the counter: a keyboard's, a mouse's or a
    // gamepad's, or a device's with more than one of them, like a keyboard
    // with a trackball, which is each.
    fn reading(&mut self, time: i64, reading: &Reading, frame: &mut FrameRead) {
        // A reading from before the window got focus is handled as input
        // without focus, whenever it comes.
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
            // The gamepad's reading as focus comes: what it holds was held
            // before, whatever its time says, but what the interface has
            // already, from another gamepad, it keeps.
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
        // Input that reaches the interface, where the input latency starts:
        // not the mice's while their input is stopped, and not a device's
        // state as the walk first found it, which isn't input of the frame's,
        // and can be from long before, like from as the program started.
        let counts = !reading.state && (kinds & GameInputKindKeyboard != 0 || (kinds & GameInputKindMouse != 0 && self.mouse_open()) || (self.gamepad && kinds & GameInputKindGamepad != 0));
        if self.focused && counts {
            frame.input_times.push(time);
        }
        self.focused = focused;
    }

    // All the gamepads at once: a button is held while any holds it, a
    // trigger is pulled as far as any pulls it, and each stick is the one
    // that's pushed furthest. At rest, and not connected, without any.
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

    // After a gamepad's state changed, or one went: buttons held without
    // focus stay ignored until they're let go of, and a change of the
    // buttons that count is an event, at its reading.
    fn gamepads_changed(&mut self, events: &mut Vec<Event>) {
        let held = self.combined_gamepad().buttons.0;
        self.gamepad_ignored = if self.focused { self.gamepad_ignored & held } else { held };
        if self.gamepad && self.focused && self.gamepad_buttons() != self.gamepad_sent {
            self.send_gamepad(events);
        }
    }

    // The gamepads' buttons that count: those held but not ignored.
    fn gamepad_buttons(&self) -> u32 {
        self.combined_gamepad().buttons.0 & !self.gamepad_ignored
    }

    // Tells the interface the gamepads' state, with the buttons that count.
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

    // The presses and releases since the last time, from what every keyboard
    // holds now.
    fn update_keys(&mut self, events: &mut Vec<Event>) {
        let mut down = [false; 256];
        for (_, held) in &self.keyboards {
            for key in held {
                down[key.0 as usize] = true;
            }
        }
        // Keys that change in one reading are let go of before Shift, Ctrl
        // and Alt are, and pressed after them, as each step sees what's held
        // as its key goes: a Ctrl+Backspace, Shift+Tab or Ctrl+Enter that
        // one reading has is that, and not a Backspace, Tab or Enter.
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

    // Shift, Ctrl and Alt as the interface has them held: those whose
    // presses it got, and whose releases it hasn't, so that a shortcut is
    // the same here as in the interface. A modifier held as the window got
    // focus counts only once it's let go of and pressed again.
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
        // The motion and the wheels are running totals, which go around an
        // i64's ends, the wheels in Windows' units of 120 a notch, from the
        // mouse's last reading with them. The motion comes first: a reading
        // with a press has the motion before it. The interface hears of each
        // motion as it happens, so that what comes after it in the stream,
        // like a key, sees the pointer where it went. In Windows' cursor
        // mode, Windows' cursor moves the pointer instead.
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

    // The presses and releases since the last time, from what every mouse
    // holds now.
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

// The interface's key for a key that GameInput reads: its virtual key, with
// Shift, Ctrl and Alt the same on the left and the right.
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

// GameInput's mouse buttons as bits by Button.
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
