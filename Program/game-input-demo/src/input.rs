// Keeps what the cards show from gamepads, keyboards and mice: the latest
// state of each, the connected devices, and a log of input events. The
// readings come from an InputSource (see devices.rs): GameInput, or a script
// or a test.
//
// Each reading is a snapshot of one device's whole state, so this compares
// each one with the same device's reading before it to say what changed. It
// keeps every device's last reading itself for that, because GameInput's
// GetPreviousReading fails once that reading has left its short history,
// like after a pause in input. Then a held key would show as pressed again.

use std::collections::VecDeque;

use game_input::Runtime;
use gameinput_bindings_raw::*;
use json::Value;
use windows_bindings_raw::GetKeyNameTextW;

use crate::devices::{Device, InputSource, Reading};
use crate::scripted_source::ScriptedSource;

const LOG_CAPACITY: usize = 200;
// Virtual-key codes of the demo's own shortcuts. F9, which switches the
// theme, and Ctrl+Shift+Alt+F10, which switches vertical sync, are
// Library/gui-1's, which reads them from the same readings, and so are
// Ctrl+Shift+Alt+F11, which switches the cursor, and Ctrl+Shift+Alt+F12,
// which quits.
const KEY_TOGGLE_RUMBLE: u8 = 0x72; // F3
const KEY_CLEAR_LOG: u8 = 0x71; // F2

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Gamepad,
    Keyboard,
    Mouse,
    Device,
    Demo,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Gamepad => "Gamepad",
            Source::Keyboard => "Keyboard",
            Source::Mouse => "Mouse",
            Source::Device => "Device",
            Source::Demo => "Demo",
        }
    }
}

const READING_KINDS: [(Source, GameInputKind); 3] = [
    (Source::Gamepad, GameInputKindGamepad),
    (Source::Keyboard, GameInputKindKeyboard),
    (Source::Mouse, GameInputKindMouse),
];

pub struct LogEntry {
    pub time: f64,
    pub source: Source,
    pub text: String,
    // How many readings were merged into this entry. See Input::log.
    pub count: u32,
    // The entry as the log card shows it, made when the entry changes
    // instead of every frame: the time, the source from `source_at`, and the
    // text and count from `text_at`.
    pub line: String,
    pub source_at: usize,
    pub text_at: usize,
    merge_key: Option<(Source, usize)>,
}

impl LogEntry {
    fn format_line(&mut self) {
        let time = format!("{:>8.3}  ", self.time);
        let source = format!("{:<9}", self.source.name());
        self.source_at = time.len();
        self.text_at = time.len() + source.len();
        self.line = time + &source + &self.text;
        if self.count > 1 {
            self.line += &format!("  (x{})", self.count);
        }
    }
}

// The most recent reading that changed something, described in full.
pub struct LatestEvent {
    pub number: u64,
    pub time: f64,
    pub source: Source,
    pub device: String,
    pub kinds: String,
    pub changes: Vec<String>,
    pub state: Vec<String>,
    // GameInput's own timestamp, in microseconds.
    pub timestamp: u64,
    // Since the same device's previous reading. None for the first reading
    // of the device that the demo has seen, so the changes are from an idle
    // state.
    pub interval: Option<f64>,
}

// Counts readings per second.
#[derive(Default)]
pub struct RateCounter {
    window_start: f64,
    count: u32,
    pub per_second: u32,
}

impl RateCounter {
    fn add(&mut self, now: f64) {
        self.tick(now);
        self.count += 1;
    }

    fn tick(&mut self, now: f64) {
        if now - self.window_start >= 1.0 {
            // A second with no readings at all reads as 0, not the last rate.
            self.per_second = if now - self.window_start >= 2.0 {
                0
            } else {
                self.count
            };
            self.count = 0;
            self.window_start = now;
        }
    }
}

// How many readings a second a gamepad gives, on average over the last two
// seconds: the readings of it that the demo handled in that time, divided by
// two. A reading is in them until two seconds after its own time, by the
// source's clock, so the average moves on every frame, not once a second.
#[derive(Default)]
pub struct AverageRate {
    // The handled readings' times, in the source's microseconds, oldest first.
    timestamps: VecDeque<u64>,
}

impl AverageRate {
    // How far back the average looks, in microseconds.
    pub const LOOKBACK: u64 = 2_000_000;

    fn add(&mut self, timestamp: u64) {
        self.timestamps.push_back(timestamp);
    }

    // Forgets the readings that are two seconds old or older at `now`.
    fn tick(&mut self, now: u64) {
        while self.timestamps.front().is_some_and(|&timestamp| now.saturating_sub(timestamp) >= Self::LOOKBACK) {
            self.timestamps.pop_front();
        }
    }

    // Readings a second, over the last two seconds.
    pub fn per_second(&self) -> f64 {
        self.timestamps.len() as f64 * 1_000_000.0 / Self::LOOKBACK as f64
    }
}

#[derive(Default)]
pub struct GamepadView {
    // The device's ID. See Device.
    pub device: Option<usize>,
    pub layout: Option<GameInputGamepadButtons>,
    pub rumble_motors: GameInputRumbleMotors,
    pub state: GameInputGamepadState,
    // Its readings that the demo handled in the last two seconds, since the
    // card started showing it.
    pub rate: AverageRate,
}

// How far a gamepad's left and right sticks last were from their centers,
// and the rumble last sent to it.
struct Rumble {
    device: usize,
    sticks: [f32; 2],
    sent: GameInputRumbleParams,
}

// A device's newest reading with one kind of input, handled or not, which
// its next one is compared with.
struct LastReading {
    kind: GameInputKind,
    reading: Reading,
    masked: Masked,
}

// One device's keys or buttons of one kind of input that were held when the
// window got focus, or while it didn't have it, and haven't been let go of
// since. The demo ignores them until they are: it doesn't show them as held,
// and doesn't say they were pressed or let go of. So the click that gives the
// window focus, or the Alt of the Alt+Tab that switches to it, does only
// that, and a shortcut held down in another window doesn't run here.
#[derive(Default)]
struct Masked {
    // Gamepad or mouse buttons.
    buttons: i32,
    // Keyboard keys, by scan code.
    keys: Vec<u32>,
}

impl Masked {
    // Everything held in the reading, of this kind of input.
    fn held(kind: GameInputKind, reading: &Reading) -> Self {
        Self {
            buttons: buttons(kind, reading),
            keys: if kind == GameInputKindKeyboard {
                reading.keys.iter().map(|key| key.scanCode).collect()
            } else {
                Vec::new()
            },
        }
    }

    // Of these, what's still held in the reading.
    fn still_held(&self, kind: GameInputKind, reading: &Reading) -> Self {
        Self {
            buttons: self.buttons & buttons(kind, reading),
            keys: self
                .keys
                .iter()
                .copied()
                .filter(|&code| reading.keys.iter().any(|key| key.scanCode == code))
                .collect(),
        }
    }

    // The state without what's masked.
    fn gamepad(&self, mut state: GameInputGamepadState) -> GameInputGamepadState {
        state.buttons &= !self.buttons;
        state
    }

    fn mouse(&self, mut state: GameInputMouseState) -> GameInputMouseState {
        state.buttons &= !self.buttons;
        state
    }

    fn keys(&self, keys: &[GameInputKeyState]) -> Vec<GameInputKeyState> {
        keys.iter()
            .filter(|key| !self.keys.contains(&key.scanCode))
            .copied()
            .collect()
    }
}

// The buttons held in the reading, of this kind of input. Keys aren't
// buttons.
fn buttons(kind: GameInputKind, reading: &Reading) -> i32 {
    if kind == GameInputKindGamepad {
        reading.gamepad.buttons
    } else if kind == GameInputKindMouse {
        reading.mouse.buttons
    } else {
        0
    }
}

// Which gamepad the demo listens to, if any, chosen in the Gamepad card's
// combo box, or by gamepads connecting and disconnecting, as
// handle_device_event says. The others are ignored, along with any keyboard
// or mouse input they have: a GameSir in Xbox 360 mode is one device with a
// gamepad, a keyboard and a mouse. There's only one choice at a time, so its
// device's data isn't boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Listen {
    // A connected gamepad, with its device's data, which names it.
    Gamepad(Device),
    NoGamepad,
}

// The same choice, whatever the device's data says now.
impl PartialEq for Listen {
    fn eq(&self, other: &Listen) -> bool {
        match (self, other) {
            (Listen::Gamepad(chosen), Listen::Gamepad(other)) => chosen.id == other.id,
            (Listen::NoGamepad, Listen::NoGamepad) => true,
            _ => false,
        }
    }
}

impl Listen {
    fn includes(&self, device: &Device) -> bool {
        match self {
            Listen::Gamepad(chosen) => chosen.id == device.id || !device.is_gamepad(),
            Listen::NoGamepad => !device.is_gamepad(),
        }
    }

    // Like "Xbox Controller (045E:0B13)", or "None".
    pub fn label(&self) -> &str {
        match self {
            Listen::Gamepad(device) => &device.label,
            Listen::NoGamepad => "None",
        }
    }
}

// The Keyboard and Mouse cards each show one device: the last one whose
// reading changed their kind of input. A reading can have several kinds, like
// one from a keyboard that is also a mouse, and a reading that doesn't change
// a card's kind leaves the card showing the device it was showing. The rate
// counts the readings that the card took.
#[derive(Default)]
pub struct KeyboardView {
    pub device: Option<usize>,
    pub label: String,
    pub keys: Vec<GameInputKeyState>,
    // Each key's name and key_details, in the same order, made when the keys
    // change instead of every frame, as GetKeyNameTextW and the formatting
    // take a third of a microsecond a key.
    pub descriptions: Vec<(String, String)>,
    pub rate: RateCounter,
}

#[derive(Default)]
pub struct MouseView {
    pub device: Option<usize>,
    pub label: String,
    pub state: GameInputMouseState,
    pub delta: [i64; 2],
    // Relative motion added up and kept inside -1..1, for the motion pad.
    pub pad: [f32; 2],
    pub sample_rate: Option<u32>,
    pub rate: RateCounter,
}

pub struct Input {
    source: Box<dyn InputSource>,
    // The source's timestamps are in microseconds. Shown relative to this.
    start_timestamp: u64,
    pub now: f64,
    pub devices: Vec<Device>,
    pub gamepad: GamepadView,
    pub keyboard: KeyboardView,
    pub mouse: MouseView,
    pub latest: Option<LatestEvent>,
    pub log: VecDeque<LogEntry>,
    pub reading_count: u64,
    pub rumble_enabled: bool,
    // The rumble test's inner dead zone for both sticks, as a fraction of
    // full deflection, from the settings. GameInput reports raw stick values,
    // so applying a dead zone is up to the game. The demo applies this one
    // only to the rumble test. Everything else, from the cards to the log,
    // shows the raw values, and the stick graphs draw this as a ring.
    pub rumble_dead_zone: f32,
    // One for each gamepad listened to that has sent a reading.
    rumbles: Vec<Rumble>,
    // For each device and kind of input it has sent a reading of. A device's
    // are dropped when it disconnects, so one that reconnects starts from an
    // idle state.
    last_readings: Vec<LastReading>,
    // Changed with pick_listen, and by handle_device_event, as gamepads
    // connect and disconnect.
    pub listen: Listen,
    // Virtual keys of the demo's shortcuts, pressed in the reading being handled.
    shortcuts: Vec<u8>,
    // The run of motion-only readings from one device that's going, which
    // the log and the Latest card show once it ends.
    motion: Option<MotionRun>,
    // Whether the window had focus at the last update, so input was handled.
    focused: bool,
    // When the window last got focus, in the source's clock. Readings from
    // before then are input without focus too, like the click that gave it.
    focus_timestamp: u64,
    // Whether the window lost focus in this frame, which the update takes.
    lost: bool,
}

// A reading that changed something, to log and show on the Latest card.
struct Report {
    number: u64,
    time: f64,
    source: Source,
    device: Option<usize>,
    kinds: GameInputKind,
    timestamp: u64,
    interval: Option<f64>,
    change: Change,
}

// Motion-only readings in a row from one device, of which the last is
// described.
struct MotionRun {
    report: Report,
    count: u32,
}

// What a reading changed, without what's masked. A keyboard's changes are
// described as it's read, and a gamepad's and a mouse's only once they're
// shown, as their motion can come thousands of times a second.
enum Change {
    Gamepad {
        state: GameInputGamepadState,
        old: GameInputGamepadState,
    },
    Keyboard {
        changes: Vec<String>,
        summary: Vec<String>,
    },
    Mouse {
        state: GameInputMouseState,
        old: Option<GameInputMouseState>,
    },
}

impl Change {
    // None if the reading changed nothing, or else whether it changed only
    // motion: sticks, triggers, the mouse's position or its wheels, and no
    // keys or buttons.
    fn motion_only(&self) -> Option<bool> {
        match self {
            Change::Gamepad { state, old } => {
                let buttons = GAMEPAD_BUTTONS.iter().any(|&(button, _)| (state.buttons ^ old.buttons) & button != 0);
                let motion = (state.leftThumbstickX, state.leftThumbstickY) != (old.leftThumbstickX, old.leftThumbstickY)
                    || (state.rightThumbstickX, state.rightThumbstickY) != (old.rightThumbstickX, old.rightThumbstickY)
                    || state.leftTrigger != old.leftTrigger
                    || state.rightTrigger != old.rightTrigger;
                (buttons || motion).then_some(!buttons)
            }
            Change::Keyboard { changes, .. } => (!changes.is_empty()).then_some(false),
            Change::Mouse { state, old } => mouse_motion_only(state, old.as_ref()),
        }
    }

    // The changes, as the log and the Latest card list them, and the state,
    // as the Latest card shows it.
    fn describe(self) -> (Vec<String>, Vec<String>) {
        match self {
            Change::Gamepad { state, old } => (gamepad_changes(&state, &old), gamepad_summary(&state)),
            Change::Keyboard { changes, summary } => (changes, summary),
            Change::Mouse { state, old } => (mouse_changes(&state, old.as_ref()), mouse_summary(&state)),
        }
    }
}

// What changed since `old`, the previous reading's state, or idle.
fn gamepad_changes(state: &GameInputGamepadState, old: &GameInputGamepadState) -> Vec<String> {
    let mut changes = Vec::new();
    for &(button, name) in GAMEPAD_BUTTONS {
        let (now, before) = (state.buttons & button != 0, old.buttons & button != 0);
        if now && !before {
            changes.push(format!("{name} pressed"));
        } else if before && !now {
            changes.push(format!("{name} released"));
        }
    }
    if (state.leftThumbstickX, state.leftThumbstickY) != (old.leftThumbstickX, old.leftThumbstickY) {
        changes.push(format!("left stick {}", pair(state.leftThumbstickX, state.leftThumbstickY)));
    }
    if (state.rightThumbstickX, state.rightThumbstickY) != (old.rightThumbstickX, old.rightThumbstickY) {
        changes.push(format!("right stick {}", pair(state.rightThumbstickX, state.rightThumbstickY)));
    }
    if state.leftTrigger != old.leftTrigger {
        changes.push(format!("left trigger {:.3}", state.leftTrigger));
    }
    if state.rightTrigger != old.rightTrigger {
        changes.push(format!("right trigger {:.3}", state.rightTrigger));
    }
    changes
}

fn gamepad_summary(state: &GameInputGamepadState) -> Vec<String> {
    let held: Vec<&str> = GAMEPAD_BUTTONS
        .iter()
        .filter(|(button, _)| state.buttons & button != 0)
        .map(|(_, name)| *name)
        .collect();
    vec![
        format!(
            "Left stick {}   Right stick {}",
            pair(state.leftThumbstickX, state.leftThumbstickY),
            pair(state.rightThumbstickX, state.rightThumbstickY)
        ),
        format!("Left trigger {:.3}   Right trigger {:.3}", state.leftTrigger, state.rightTrigger),
        format!("Buttons held: {}", if held.is_empty() { "none".to_string() } else { held.join(" ") }),
        format!("buttons = 0x{:08X}", state.buttons),
    ]
}

// How far the mouse moved since `old`, the previous reading's state: position
// is a running total, so the change is the motion, which goes around an
// i64's ends with it. The positions flags say which of relative and absolute
// position the device reports.
fn mouse_delta(state: &GameInputMouseState, old: Option<&GameInputMouseState>) -> [i64; 2] {
    let relative = GameInputMouseRelativePosition;
    match old {
        Some(old) if state.positions & relative != 0 && old.positions & relative != 0 => [
            state.positionX.wrapping_sub(old.positionX),
            state.positionY.wrapping_sub(old.positionY),
        ],
        _ => [0, 0],
    }
}

// How far the wheels turned since `old`, the previous reading's state, in
// Windows' units of 120 a notch: like the motion, running totals, which go
// around an i64's ends, and only between readings with relative position, as
// the library's reader takes them. GameInput's reading of a mouse at rest as
// the window loses focus has no positions, and totals of 0, while the
// mouse's own totals go on, so the wheels' change from it isn't a turn.
fn wheel_delta(state: &GameInputMouseState, old: Option<&GameInputMouseState>) -> [i64; 2] {
    let relative = GameInputMouseRelativePosition;
    match old {
        Some(old) if state.positions & relative != 0 && old.positions & relative != 0 => [
            state.wheelX.wrapping_sub(old.wheelX),
            state.wheelY.wrapping_sub(old.wheelY),
        ],
        _ => [0, 0],
    }
}

// Whether the absolute position that the device reports changed.
fn absolute_moved(state: &GameInputMouseState, old: &GameInputMouseState) -> bool {
    state.positions & GameInputMouseAbsolutePosition != 0
        && (state.absolutePositionX, state.absolutePositionY) != (old.absolutePositionX, old.absolutePositionY)
}

// As Change::motion_only, for a mouse. Without a previous reading, only its
// buttons count, as they're held from idle.
fn mouse_motion_only(state: &GameInputMouseState, old: Option<&GameInputMouseState>) -> Option<bool> {
    let old_buttons = old.map_or(0, |old| old.buttons);
    let buttons = MOUSE_BUTTONS.iter().any(|&(button, _)| (state.buttons ^ old_buttons) & button != 0);
    let motion = old.is_some_and(|old| {
        mouse_delta(state, Some(old)) != [0, 0] || wheel_delta(state, Some(old)) != [0, 0] || absolute_moved(state, old)
    });
    (buttons || motion).then_some(!buttons)
}

fn mouse_changes(state: &GameInputMouseState, old: Option<&GameInputMouseState>) -> Vec<String> {
    let mut changes = Vec::new();
    let old_buttons = old.map_or(0, |old| old.buttons);
    for &(button, name) in MOUSE_BUTTONS {
        let (now, before) = (state.buttons & button != 0, old_buttons & button != 0);
        if now && !before {
            changes.push(format!("{name} pressed"));
        } else if before && !now {
            changes.push(format!("{name} released"));
        }
    }
    if let Some(old) = old {
        let delta = mouse_delta(state, Some(old));
        if delta != [0, 0] {
            changes.push(format!("moved ({:+}, {:+})", delta[0], delta[1]));
        }
        let wheel = wheel_delta(state, Some(old));
        if wheel[1] != 0 {
            changes.push(format!("wheel {:+}", wheel[1]));
        }
        if wheel[0] != 0 {
            changes.push(format!("horizontal wheel {:+}", wheel[0]));
        }
        if absolute_moved(state, old) {
            changes.push(format!("absolute position ({}, {})", state.absolutePositionX, state.absolutePositionY));
        }
    }
    changes
}

fn mouse_summary(state: &GameInputMouseState) -> Vec<String> {
    let held: Vec<&str> = MOUSE_BUTTONS
        .iter()
        .filter(|(button, _)| state.buttons & button != 0)
        .map(|(_, name)| *name)
        .collect();
    let mut summary = vec![
        format!("Total motion ({}, {})   wheel ({}, {})", state.positionX, state.positionY, state.wheelX, state.wheelY),
        format!("Buttons held: {}", if held.is_empty() { "none".to_string() } else { held.join(", ") }),
    ];
    if state.positions & GameInputMouseAbsolutePosition != 0 {
        summary.push(format!("Absolute position ({}, {})", state.absolutePositionX, state.absolutePositionY));
    }
    summary
}

impl Input {
    pub fn new(mut source: Box<dyn InputSource>, rumble_dead_zone: f32) -> Self {
        let start_timestamp = source.now();
        Self {
            source,
            start_timestamp,
            now: 0.0,
            devices: Vec::new(),
            gamepad: GamepadView::default(),
            keyboard: KeyboardView::default(),
            mouse: MouseView::default(),
            latest: None,
            log: VecDeque::new(),
            reading_count: 0,
            rumble_enabled: false,
            rumble_dead_zone,
            rumbles: Vec::new(),
            last_readings: Vec::new(),
            listen: Listen::NoGamepad,
            shortcuts: Vec::new(),
            motion: None,
            focused: false,
            focus_timestamp: u64::MAX,
            lost: false,
        }
    }

    // The GameInput runtime that was loaded, for the status bar, or None when
    // the input comes from a script.
    pub fn runtime(&self) -> Option<&Runtime> {
        self.source.runtime()
    }

    // The source, if it's a script's or a test's.
    pub fn scripted(&mut self) -> Option<&mut ScriptedSource> {
        self.source.as_scripted()
    }

    // Whether the window has focus as the frame leaves it, and whether it
    // lost it since the last frame, as the source says.
    pub fn source_focus(&mut self) -> (bool, bool) {
        self.source.focus()
    }

    // Whether the window has focus, as the last update left it.
    pub fn focused(&self) -> bool {
        self.focused
    }

    fn seconds(&self, timestamp: u64) -> f64 {
        timestamp.saturating_sub(self.start_timestamp) as f64 / 1_000_000.0
    }

    // Says that the window lost focus in this frame, which the next update
    // takes, even if the window got it back in the same frame.
    pub fn focus_lost(&mut self) {
        self.lost = true;
    }

    // The frame's update, with `focused`, whether the window has focus as the
    // frame leaves it. Input is only handled while it has focus, see
    // take_reading. The window's focus changes go among the readings by their
    // times, as the library's reader puts them, when the source says when
    // they were. A source that doesn't, like a script's, changes focus at
    // the frame's time: losing it before the frame's readings, and getting
    // it after them. A minimized window doesn't have focus, so restoring one
    // counts as getting it, after losing it.
    pub fn update(&mut self, focused: bool) {
        let lost = std::mem::take(&mut self.lost);
        let now = self.source.now();
        self.now = self.seconds(now);
        for (event, device) in self.source.device_events() {
            self.handle_device_event(event, device);
        }
        let mut changes = self.source.focus_changes().into_iter().peekable();
        let timed = changes.peek().is_some();
        if !timed && (lost || !focused) {
            self.focus_change(now, false);
        }

        // Every new reading, in the order the input happened in, as
        // GameInput's stream has them, so the log interleaves devices as
        // they were used. A reading with more than one kind of input, like a
        // keyboard's with a trackball's, is taken as each.
        for reading in self.source.readings() {
            while let Some((time, gained)) = changes.next_if(|(time, _)| *time <= reading.timestamp) {
                self.focus_change(time, gained);
            }
            for &(source, kind) in READING_KINDS.iter() {
                if reading.kinds & kind != 0 {
                    self.take_reading(source, kind, reading.clone());
                }
            }
        }
        for (time, gained) in changes {
            self.focus_change(time, gained);
        }
        // As the frame leaves it, whatever the source said.
        if self.focused != focused {
            self.focus_change(now, focused);
        }
        self.end_motion();

        self.gamepad.rate.tick(now);
        self.keyboard.rate.tick(self.now);
        self.mouse.rate.tick(self.now);
        // Without focus, GameInput turns the motors off itself, and back on
        // as the demo last asked as focus comes back. The sticks aren't read
        // without focus, and are at rest as it goes (see focus_change), so
        // the demo asks the motors to stop then, and they stay stopped as
        // focus comes back, until a stick moves.
        self.update_rumble();
    }

    // The demo listens to the gamepad that connected last, from the first
    // frame, as GameInput reports the devices that are already connected as
    // connecting then. Once the one it listens to disconnects, it listens to
    // another that's connected, or else none. The combo box picks another in
    // between, which lasts until the next of these.
    #[allow(non_upper_case_globals)]
    fn handle_device_event(&mut self, event: GameInputDeviceEvent, device: Device) {
        let existing = self.devices.iter().position(|info| info.id == device.id);
        let label = device.label.clone();
        let connected_gamepad = (event == GameInputDeviceEventConnected && device.is_gamepad()).then(|| device.clone());
        let id = device.id;
        let text = match event {
            GameInputDeviceEventConnected => {
                let text = format!("Connected: {} [{}]", device.label, device.kinds());
                match existing {
                    Some(index) => self.devices[index] = device,
                    None => self.devices.push(device),
                }
                // Gamepads first, then keyboards, then mice.
                self.devices.sort_by_key(|info| {
                    let kinds = info.supported_input;
                    (
                        kinds & GameInputKindGamepad == 0,
                        kinds & GameInputKindKeyboard == 0,
                    )
                });
                text
            }
            GameInputDeviceEventDisconnected => {
                if let Some(index) = existing {
                    self.devices.remove(index);
                }
                if self.gamepad.device == Some(device.id) {
                    self.gamepad = GamepadView::default();
                }
                // Its keys and buttons let go of as it went are never seen.
                if self.keyboard.device == Some(device.id) {
                    self.keyboard = KeyboardView::default();
                }
                if self.mouse.device == Some(device.id) {
                    self.mouse = MouseView::default();
                }
                self.rumbles.retain(|rumble| rumble.device != device.id);
                self.last_readings
                    .retain(|last| last.reading.device != Some(device.id));
                format!("Disconnected: {label}")
            }
            // The source describes the device again, with its new layout.
            GameInputDeviceEventKeyboardLayoutUpdated => {
                if let Some(index) = existing {
                    self.devices[index] = device;
                }
                format!("Keyboard layout changed: {label}")
            }
            GameInputDeviceEventHapticInfoUpdated => format!("Haptic info changed: {label}"),
            GameInputDeviceEventXInputIndexUpdated => {
                if let Some(index) = existing {
                    self.devices[index] = device;
                }
                format!("XInput index changed: {label}")
            }
            other => format!("Device event {other}: {label}"),
        };
        self.log(self.now, Source::Device, text, None);

        if let Some(device) = connected_gamepad {
            self.set_listen(Listen::Gamepad(device));
        } else if event == GameInputDeviceEventDisconnected
            && matches!(&self.listen, Listen::Gamepad(listened) if listened.id == id)
        {
            let other = self.gamepads().next().cloned();
            match other {
                Some(other) => self.set_listen(Listen::Gamepad(other)),
                // Not set_listen, whose log line would say that gamepads are
                // ignored, while the next one to connect is listened to. The
                // disconnect already stopped the gamepad's motors and its
                // view.
                None => self.listen = Listen::NoGamepad,
            }
        }
    }

    // Shows another gamepad in the card, starting from an idle state.
    fn view_gamepad(&mut self, device: Option<usize>) {
        let info = self.devices.iter().find(|info| Some(info.id) == device);
        self.gamepad = GamepadView {
            device,
            layout: info
                .and_then(|info| info.gamepad)
                .map(|gamepad| gamepad.supportedLayout),
            rumble_motors: info.map_or(0, |info| info.rumble_motors),
            ..Default::default()
        };
    }

    // The connected gamepads, which the combo box offers besides none.
    pub fn gamepads(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|info| info.is_gamepad())
    }

    // Whether the demo handles the device's readings.
    pub fn listens_to(&self, info: &Device) -> bool {
        self.listen.includes(info)
    }

    // For a choice picked in the combo box, which lasts until a gamepad
    // connects, or the picked one disconnects.
    pub fn pick_listen(&mut self, listen: Listen) {
        self.set_listen(listen);
    }

    // Brings the log's clock up to a moment, in seconds, for an entry made
    // before the frame's readings, like the combo box's pick.
    pub fn align_clock(&mut self, seconds: f64) {
        self.now = self.now.max(seconds);
    }

    fn set_listen(&mut self, listen: Listen) {
        if listen == self.listen {
            return;
        }
        self.listen = listen;
        // Gamepads no longer listened to stop rumbling. Only gamepads rumble.
        let listened = match &self.listen {
            Listen::Gamepad(device) => Some(device.id),
            Listen::NoGamepad => None,
        };
        let source = &mut self.source;
        self.rumbles.retain(|rumble| {
            let keep = Some(rumble.device) == listened;
            if !keep {
                source.set_rumble(rumble.device, None);
            }
            keep
        });
        let text = match self.listen.clone() {
            Listen::Gamepad(device) => {
                if self.gamepad.device != Some(device.id) {
                    self.view_gamepad(Some(device.id));
                    if let Some(state) = self.gamepad_state(device.id) {
                        self.gamepad.state = state;
                    }
                }
                format!("Listening to {} only", device.label)
            }
            Listen::NoGamepad => {
                self.gamepad = GamepadView::default();
                "Ignoring all gamepads".to_string()
            }
        };
        // The Keyboard and Mouse cards stop showing a gamepad that's also a
        // keyboard or a mouse, once it isn't listened to, as its keys and
        // buttons let go of after that are never seen.
        let ignored = |device: Option<usize>| {
            device
                .and_then(|id| self.devices.iter().find(|info| info.id == id))
                .is_some_and(|info| !self.listen.includes(info))
        };
        let (keyboard, mouse) = (ignored(self.keyboard.device), ignored(self.mouse.device));
        if keyboard {
            self.keyboard = KeyboardView::default();
        }
        if mouse {
            self.mouse = MouseView::default();
        }
        self.log(self.now, Source::Demo, text, None);
    }

    // The window got or lost focus, at a time on the readings' clock.
    fn focus_change(&mut self, time: u64, gained: bool) {
        if gained && !self.focused {
            self.focused = true;
            self.focus_timestamp = time;
            // What's held now was pressed without focus.
            for last in &mut self.last_readings {
                last.masked = Masked::held(last.kind, &last.reading);
            }
        } else if !gained && self.focused {
            self.focused = false;
            // Keys, buttons and sticks let go of after the window lost focus
            // are never seen, so stop showing them as held, and stop the
            // rumble test's motors, which GameInput would otherwise run
            // again as focus comes back, with sticks that may be at rest.
            self.keyboard.keys.clear();
            self.keyboard.descriptions.clear();
            self.mouse.state.buttons = 0;
            let device = self.gamepad.device;
            self.view_gamepad(device);
            for rumble in &mut self.rumbles {
                rumble.sticks = [0.0; 2];
            }
        }
    }

    // A gamepad's state from its last reading, without what's masked, to
    // show it as soon as it's listened to. None without focus, or when that
    // reading came before the window got focus, as that's input without it.
    fn gamepad_state(&self, device: usize) -> Option<GameInputGamepadState> {
        if !self.focused {
            return None;
        }
        let last = self.last_readings.iter().find(|last| {
            last.kind == GameInputKindGamepad && last.reading.device == Some(device)
        })?;
        (last.reading.timestamp >= self.focus_timestamp)
            .then(|| last.masked.gamepad(last.reading.gamepad))
    }

    // Handles a reading if the window had focus for it, and keeps it as its
    // device's last reading of this kind, which the next one is compared with.
    fn take_reading(&mut self, source: Source, kind: GameInputKind, reading: Reading) {
        // A reading of a device that isn't connected is dropped: the device
        // has disconnected, like when its reading came just before its
        // disconnect was handled, or its connection hasn't been reported
        // yet. Handled, the reading would bring back the device's view and
        // its rumble, and kept, a device that reconnects would start from it
        // instead of an idle state.
        if let Some(id) = reading.device
            && !self.devices.iter().any(|info| info.id == id)
        {
            return;
        }
        let index = self.last_readings.iter().position(|last| {
            last.kind == kind && last.reading.device == reading.device
        });
        let (previous, masked_before) = match index {
            Some(index) => {
                let last = self.last_readings.swap_remove(index);
                (Some(last.reading), last.masked)
            }
            None => (None, Masked::default()),
        };
        // KGames programs ignore all input while their window doesn't have
        // focus. The library leaves GameInput's background input off, so
        // GameInput gives none then, but for a reading of each device at
        // rest as focus goes, and a gamepad's whole state as focus comes,
        // which came before the frame that saw the window get focus on the
        // development machine. The demo drops what came without focus
        // itself, along with input from before the window got focus by its
        // timestamp, whichever frame it comes in, and keeps it as the
        // device's last reading, with what it holds masked until it's let go
        // of.
        let focused = self.focused && reading.timestamp >= self.focus_timestamp;
        let masked = if focused {
            masked_before.still_held(kind, &reading)
        } else {
            Masked::held(kind, &reading)
        };
        if focused {
            self.handle_reading(source, kind, &reading, previous.as_ref(), &masked_before, &masked);
        }
        self.last_readings.push(LastReading {
            kind,
            reading,
            masked,
        });
    }

    // `masked_before` is what was masked for the previous reading, and
    // `masked` what is for this one.
    fn handle_reading(
        &mut self,
        source: Source,
        kind: GameInputKind,
        reading: &Reading,
        previous: Option<&Reading>,
        masked_before: &Masked,
        masked: &Masked,
    ) {
        // Connected, as take_reading drops readings of other devices.
        let device = reading
            .device
            .and_then(|id| self.devices.iter().find(|info| info.id == id));
        if let Some(device) = device
            && !self.listen.includes(device)
        {
            return;
        }
        // A reading with several kinds of input comes up once for each, so
        // it's counted only for the first.
        let first_kind = READING_KINDS
            .iter()
            .map(|&(_, kind)| kind)
            .find(|&kind| reading.kinds & kind != 0);
        if first_kind == Some(kind) {
            self.reading_count += 1;
        }
        let time = self.seconds(reading.timestamp);
        let id = reading.device;

        // Both readings without what's masked, so it's neither reported nor
        // shown.
        let change = match source {
            Source::Gamepad => {
                let state = masked.gamepad(reading.gamepad);
                let old = previous.map(|previous| masked_before.gamepad(previous.gamepad));
                self.handle_gamepad(reading.timestamp, state, id);
                Change::Gamepad {
                    state,
                    old: old.unwrap_or_default(),
                }
            }
            Source::Keyboard => {
                let keys = masked.keys(&reading.keys);
                let old = previous.map(|previous| masked_before.keys(&previous.keys));
                let label = self.label(id);
                let (changes, summary) = self.handle_keyboard(time, keys, old.unwrap_or_default(), id, label);
                Change::Keyboard { changes, summary }
            }
            _ => {
                let state = masked.mouse(reading.mouse);
                let old = previous.map(|previous| masked_before.mouse(previous.mouse));
                self.handle_mouse(time, state, old, id);
                Change::Mouse { state, old }
            }
        };
        // A reading can repeat the previous state, or change only another
        // kind of input on a device with several kinds. Those are counted but
        // not reported.
        let Some(motion_only) = change.motion_only() else {
            return;
        };
        let report = Report {
            number: self.reading_count,
            time,
            source,
            device: id,
            kinds: reading.kinds,
            timestamp: reading.timestamp,
            interval: previous.map(|previous| {
                reading.timestamp.saturating_sub(previous.timestamp) as f64 / 1000.0
            }),
            change,
        };

        // Analog motion arrives up to thousands of times a second, so a run
        // of motion-only readings from one device shares one log entry, and
        // only the run's last reading is described, once the run ends or the
        // update does.
        if motion_only {
            match &mut self.motion {
                Some(run) if run.report.source == source && run.report.device == id => {
                    run.count += 1;
                    run.report = report;
                }
                _ => {
                    self.end_motion();
                    self.motion = Some(MotionRun { report, count: 1 });
                }
            }
            return;
        }
        self.end_motion();
        self.report(report, 1, false);

        // After logging the key press, so the log shows cause before effect.
        for key in std::mem::take(&mut self.shortcuts) {
            match key {
                KEY_TOGGLE_RUMBLE => self.toggle_rumble(),
                KEY_CLEAR_LOG => self.log.clear(),
                _ => {}
            }
        }
    }

    // Logs the run of motion-only readings that's going, if one is, and
    // shows its last reading on the Latest card.
    fn end_motion(&mut self) {
        if let Some(run) = self.motion.take() {
            self.report(run.report, run.count, true);
        }
    }

    // Logs a reading's changes as one entry for `count` readings, which is
    // merged with the log's newest entry if both are the same device's
    // motion, and shows the reading on the Latest card.
    fn report(&mut self, report: Report, count: u32, motion: bool) {
        let label = self.label(report.device);
        let (changes, state) = report.change.describe();
        let merge_key = motion.then(|| (report.source, report.device.unwrap_or(0)));
        self.log_readings(report.time, report.source, format!("{label}: {}", changes.join(", ")), merge_key, count);
        self.latest = Some(LatestEvent {
            number: report.number,
            time: report.time,
            source: report.source,
            device: label,
            kinds: kind_names(report.kinds),
            changes,
            state,
            timestamp: report.timestamp,
            interval: report.interval,
        });
    }

    // A device's label, by its ID.
    fn label(&self, device: Option<usize>) -> String {
        device
            .and_then(|id| self.devices.iter().find(|info| info.id == id))
            .map_or_else(|| "Unknown device".to_string(), |device| device.label.clone())
    }

    // Shows the reading on the Gamepad card, if its device is listened to,
    // and keeps its sticks for the rumble test. `timestamp` is the reading's.
    fn handle_gamepad(&mut self, timestamp: u64, state: GameInputGamepadState, device: Option<usize>) {
        if let Some(device) = device {
            let sticks = [
                deflection(state.leftThumbstickX, state.leftThumbstickY),
                deflection(state.rightThumbstickX, state.rightThumbstickY),
            ];
            match self.rumbles.iter_mut().find(|rumble| rumble.device == device) {
                Some(rumble) => rumble.sticks = sticks,
                None => self.rumbles.push(Rumble {
                    device,
                    sticks,
                    sent: GameInputRumbleParams::default(),
                }),
            }
        }

        // The card shows the gamepad listened to. Its view is reset when it
        // disconnects, so this sets it up again after it reconnects.
        if self.gamepad.device != device {
            self.view_gamepad(device);
        }
        let view = &mut self.gamepad;
        view.state = state;
        // After the view is set up, so the reading that sets it up counts.
        view.rate.add(timestamp);
    }

    // `old` is the keys of the device's previous reading, or none.
    fn handle_keyboard(
        &mut self,
        time: f64,
        keys: Vec<GameInputKeyState>,
        old: Vec<GameInputKeyState>,
        device: Option<usize>,
        label: String,
    ) -> (Vec<String>, Vec<String>) {
        let mut changes = Vec::new();
        for key in &keys {
            if !old.iter().any(|old| old.scanCode == key.scanCode) {
                changes.push(format!("{} down", key_name(key)));
                if matches!(key.virtualKey, KEY_TOGGLE_RUMBLE | KEY_CLEAR_LOG) {
                    self.shortcuts.push(key.virtualKey);
                }
            }
        }
        for key in &old {
            if !keys.iter().any(|new| new.scanCode == key.scanCode) {
                changes.push(format!("{} up", key_name(key)));
            }
        }

        let descriptions: Vec<(String, String)> = keys.iter().map(|key| (key_name(key), key_details(key))).collect();
        let mut summary: Vec<String> = descriptions.iter().map(|(name, details)| format!("{name}  {details}")).collect();
        if summary.is_empty() {
            summary.push("No keys down".to_string());
        }
        let view = &mut self.keyboard;
        if !changes.is_empty() || view.device == device {
            view.rate.add(time);
            view.device = device;
            view.label = label;
            view.keys = keys;
            view.descriptions = descriptions;
        }
        (changes, summary)
    }

    // Shows the reading on the Mouse card, if it changed something or its
    // device is the one shown. `old` is the state of the device's previous
    // reading, if there was one.
    fn handle_mouse(&mut self, time: f64, state: GameInputMouseState, old: Option<GameInputMouseState>, device: Option<usize>) {
        let changed = mouse_motion_only(&state, old.as_ref()).is_some();
        if !changed && self.mouse.device != device {
            return;
        }
        let info = device.and_then(|id| self.devices.iter().find(|info| info.id == id));
        let sample_rate = info.and_then(|info| info.mouse_sample_rate());
        // Copied only when it changes, as a mouse can read thousands of times
        // a second.
        let label = info.map_or("Unknown device", |info| info.label.as_str());
        if self.mouse.label != label {
            self.mouse.label = label.to_string();
        }
        let delta = mouse_delta(&state, old.as_ref());
        let view = &mut self.mouse;
        view.rate.add(time);
        view.device = device;
        view.state = state;
        view.delta = delta;
        view.sample_rate = sample_rate;
        // 400 counts cross half the pad. Raw counts have no pointer
        // acceleration, unlike the cursor.
        for (pad, delta) in view.pad.iter_mut().zip(delta) {
            *pad = (*pad + delta as f32 / 400.0).clamp(-1.0, 1.0);
        }
    }

    fn log(&mut self, time: f64, source: Source, text: String, merge_key: Option<(Source, usize)>) {
        self.log_readings(time, source, text, merge_key, 1);
    }

    // Logs an entry for `count` readings, merged with the newest entry if
    // both have the same merge key.
    fn log_readings(&mut self, time: f64, source: Source, text: String, merge_key: Option<(Source, usize)>, count: u32) {
        if let (Some(key), Some(last)) = (merge_key, self.log.front_mut())
            && last.merge_key == Some(key)
        {
            last.time = time;
            last.text = text;
            last.count += count;
            last.format_line();
            return;
        }
        let mut entry = LogEntry {
            time,
            source,
            text,
            count,
            line: String::new(),
            source_at: 0,
            text_at: 0,
            merge_key,
        };
        entry.format_line();
        self.log.push_front(entry);
        self.log.truncate(LOG_CAPACITY);
    }

    fn toggle_rumble(&mut self) {
        self.rumble_enabled = !self.rumble_enabled;
        let text = if self.rumble_enabled {
            "Rumble test on: the gamepad's sticks drive its motors"
        } else {
            "Rumble test off"
        };
        self.log(self.now, Source::Demo, text.to_string(), None);
    }

    // With the rumble test on, a gamepad's left stick drives its
    // low-frequency (left grip) motor and its right stick the high-frequency
    // (right grip) one. Each motor is off while its stick is inside its dead
    // zone, which keeps a stick at rest from running it with its noise. Past
    // the dead zone, the motor's strength grows linearly with how far the
    // stick is pushed, up to full at the edge. Only those two motors, the
    // standard rumble that Xbox 360, PlayStation 4 and 5 and most other
    // gamepads with rumble have. Xbox One and Series gamepads' trigger motors
    // stay off.
    fn update_rumble(&mut self) {
        for rumble in &mut self.rumbles {
            let [left, right] = rumble.sticks;
            let params = if self.rumble_enabled {
                GameInputRumbleParams {
                    lowFrequency: past_dead_zone(left, self.rumble_dead_zone),
                    highFrequency: past_dead_zone(right, self.rumble_dead_zone),
                    ..Default::default()
                }
            } else {
                GameInputRumbleParams::default()
            };
            if params != rumble.sent {
                self.source.set_rumble(rumble.device, Some(&params));
                rumble.sent = params;
            }
        }
    }

    // What the cards show, for scripted runs to save and check.
    pub fn state(&self) -> Value {
        let gamepad = &self.gamepad;
        let label = |device: Option<usize>| {
            device.and_then(|id| self.devices.iter().find(|info| info.id == id)).map(|info| info.label.clone())
        };
        let names = |flags: i32, buttons: &[(i32, &str)]| -> Vec<String> {
            buttons
                .iter()
                .filter(|(button, _)| flags & button != 0)
                .map(|(_, name)| name.to_string())
                .collect()
        };
        let state = gamepad.state;
        json::object([
            ("ReadingCount", self.reading_count.into()),
            ("Listen", self.listen.label().into()),
            ("Devices", self.devices.iter().map(|info| info.label.clone()).collect::<Vec<_>>().into()),
            (
                "Gamepad",
                json::object([
                    ("Device", label(gamepad.device).into()),
                    ("LeftStick", [state.leftThumbstickX, state.leftThumbstickY].into()),
                    ("RightStick", [state.rightThumbstickX, state.rightThumbstickY].into()),
                    ("LeftTrigger", state.leftTrigger.into()),
                    ("RightTrigger", state.rightTrigger.into()),
                    ("Buttons", names(state.buttons, GAMEPAD_BUTTONS).into()),
                    ("ReadingsPerSecond", gamepad.rate.per_second().into()),
                ]),
            ),
            (
                "Keyboard",
                json::object([
                    ("Device", label(self.keyboard.device).into()),
                    ("Keys", self.keyboard.keys.iter().map(key_name).collect::<Vec<_>>().into()),
                ]),
            ),
            (
                "Mouse",
                json::object([
                    ("Device", label(self.mouse.device).into()),
                    ("Buttons", names(self.mouse.state.buttons, MOUSE_BUTTONS).into()),
                    ("Delta", self.mouse.delta.into()),
                    ("Wheel", [self.mouse.state.wheelX, self.mouse.state.wheelY].into()),
                ]),
            ),
            (
                "Latest",
                self.latest.as_ref().map(|latest| latest.changes.clone()).into(),
            ),
            ("Log", self.log.iter().take(10).map(|entry| entry.text.clone()).collect::<Vec<_>>().into()),
            ("RumbleTest", self.rumble_enabled.into()),
            (
                "Rumble",
                Value::Array(
                    self.rumbles
                        .iter()
                        .map(|rumble| {
                            json::object([
                                ("Device", label(Some(rumble.device)).into()),
                                ("LowFrequency", rumble.sent.lowFrequency.into()),
                                ("HighFrequency", rumble.sent.highFrequency.into()),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        for rumble in &self.rumbles {
            self.source.set_rumble(rumble.device, None);
        }
    }
}

pub const GAMEPAD_BUTTONS: &[(GameInputGamepadButtons, &str)] = &[
    (GameInputGamepadA, "A"),
    (GameInputGamepadB, "B"),
    (GameInputGamepadX, "X"),
    (GameInputGamepadY, "Y"),
    (GameInputGamepadC, "C"),
    (GameInputGamepadZ, "Z"),
    (GameInputGamepadView, "View"),
    (GameInputGamepadMenu, "Menu"),
    (GameInputGamepadLeftShoulder, "LB"),
    (GameInputGamepadRightShoulder, "RB"),
    (GameInputGamepadLeftTriggerButton, "LT"),
    (GameInputGamepadRightTriggerButton, "RT"),
    (GameInputGamepadLeftThumbstick, "LS"),
    (GameInputGamepadRightThumbstick, "RS"),
    (GameInputGamepadDPadUp, "Up"),
    (GameInputGamepadDPadDown, "Down"),
    (GameInputGamepadDPadLeft, "Left"),
    (GameInputGamepadDPadRight, "Right"),
    (GameInputGamepadLeftThumbstickUp, "LS Up"),
    (GameInputGamepadLeftThumbstickDown, "LS Down"),
    (GameInputGamepadLeftThumbstickLeft, "LS Left"),
    (GameInputGamepadLeftThumbstickRight, "LS Right"),
    (GameInputGamepadRightThumbstickUp, "RS Up"),
    (GameInputGamepadRightThumbstickDown, "RS Down"),
    (GameInputGamepadRightThumbstickLeft, "RS Left"),
    (GameInputGamepadRightThumbstickRight, "RS Right"),
    (GameInputGamepadPaddleLeft1, "P1"),
    (GameInputGamepadPaddleRight1, "P2"),
    (GameInputGamepadPaddleLeft2, "P3"),
    (GameInputGamepadPaddleRight2, "P4"),
];

pub const MOUSE_BUTTONS: &[(GameInputMouseButtons, &str)] = &[
    (GameInputMouseLeftButton, "Left"),
    (GameInputMouseRightButton, "Right"),
    (GameInputMouseMiddleButton, "Middle"),
    (GameInputMouseButton4, "Back"),
    (GameInputMouseButton5, "Forward"),
    (GameInputMouseWheelTiltLeft, "Tilt left"),
    (GameInputMouseWheelTiltRight, "Tilt right"),
];

const KIND_NAMES: &[(GameInputKind, &str)] = &[
    (GameInputKindGamepad, "gamepad"),
    (GameInputKindKeyboard, "keyboard"),
    (GameInputKindMouse, "mouse"),
    (GameInputKindArcadeStick, "arcade stick"),
    (GameInputKindFlightStick, "flight stick"),
    (GameInputKindRacingWheel, "racing wheel"),
    (GameInputKindControllerAxis, "axes"),
    (GameInputKindControllerButton, "buttons"),
    (GameInputKindControllerSwitch, "switches"),
    (GameInputKindSensors, "sensors"),
    (GameInputKindTouch, "touch"),
    (GameInputKindLighting, "lighting"),
    (GameInputKindSystemButton, "system buttons"),
    (GameInputKindRawDeviceReport, "raw reports"),
];

pub fn kind_names(kinds: GameInputKind) -> String {
    let names: Vec<&str> = KIND_NAMES
        .iter()
        .filter(|(kind, _)| kinds & kind != 0)
        .map(|(_, name)| *name)
        .collect();
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

// How far a stick is from its center: 0 at rest, 1 at its edge. Toward the
// corners, many sticks read a little past 1, so that's cut off at 1.
fn deflection(x: f32, y: f32) -> f32 {
    x.hypot(y).min(1.0)
}

// A stick's deflection rescaled to 0 at the dead zone's edge and 1 at the
// stick's, and 0 inside the dead zone, so there's no jump where it starts.
fn past_dead_zone(deflection: f32, dead_zone: f32) -> f32 {
    ((deflection - dead_zone) / (1.0 - dead_zone)).max(0.0)
}

fn pair(x: f32, y: f32) -> String {
    format!("({x:+.3}, {y:+.3})")
}

// The key's name in the current keyboard layout, like "Left Shift" or "Num 7".
pub fn key_name(key: &GameInputKeyState) -> String {
    // GetKeyNameTextW takes the scan code the way WM_KEYDOWN's lParam holds
    // it: in bits 16-23, with bit 24 set for keys that send an 0xE0 prefix.
    let extended = (key.scanCode & 0xFF00) == 0xE000;
    let lparam = ((key.scanCode & 0xFF) << 16) | if extended { 1 << 24 } else { 0 };
    let mut buffer = [0u16; 64];
    let length =
        unsafe { GetKeyNameTextW(lparam as i32, windows_core::PWSTR(buffer.as_mut_ptr()), 64) };
    if length > 0 {
        String::from_utf16_lossy(&buffer[..length as usize])
    } else {
        format!("Key 0x{:02X}", key.virtualKey)
    }
}

// What the Keyboard card says about a key after its name: its codes, and the
// character it types, if any. DirectWrite draws a character that Cascadia
// Mono doesn't have with a font that does.
pub fn key_details(key: &GameInputKeyState) -> String {
    let mut text = format!("scan 0x{:04X}  VK 0x{:02X}", key.scanCode, key.virtualKey);
    if let Some(character) = char::from_u32(key.codePoint).filter(|c| !c.is_control() && *c != '\0') {
        text += &format!("  '{character}'  U+{:04X}", key.codePoint);
    }
    if key.isDeadKey {
        text += "  dead key";
    }
    text
}
