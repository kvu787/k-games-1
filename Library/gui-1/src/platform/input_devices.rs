// Every program's input devices, read with GameInput: gamepads, keyboards and
// mice, which are all the input there is. The main loop reads them once a
// frame, right before the frame, and turns what they read into the
// interface's events (input/reader.rs). Programs that show the devices
// themselves, like GameInputDemo, read the same frame's readings and device
// events from here, through Startup::devices, and run gamepads' motors.
//
// GameInput's input is readings, not presses and releases: each reading is a
// snapshot of one device's whole state, with the time that it came. GameInput
// puts every device's readings in one stream, "in the order that the input
// occurred", and keeps a short history of it. Each frame walks the stream, as
// Microsoft's documentation and its GameInputSequential sample do: from the
// last reading handed out, with GetNextReading, until there's nothing newer,
// filtered to gamepad, keyboard and mouse input together, so that the frame
// hands out every reading since the last frame once, in the stream's order.
// The reading objects are where the walk is: GameInput's readings are
// singletons, which compare by pointer, while two readings can have the same
// timestamp, so nothing here orders or tells readings apart by their times.
//
// The history is short: about 513 readings, which is about 70 ms of a gamepad
// that reports thousands of times a second, measured on the development
// machine with GameInput 4.0.306. A frame that takes longer than that loses
// its place in the stream, and starts over from the history's start (see
// `Walker`), so that only the readings that left the history in between are
// lost, and no device keeps what it held before them. Readings' times are
// GameInput's microseconds, which `qpc` turns into the performance counter's
// ticks, on the clock that frames, the window's focus changes and the
// display's flips are timed on.

use std::ffi::c_void;
use std::sync::Mutex;

use game_input::Runtime;
use gameinput_bindings_raw::*;
use windows_core::{GUID, HRESULT, Interface};

use crate::platform::clock;
use crate::platform::window::FocusChange;

// A gamepad, keyboard or mouse, with everything that GameInput says about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    // Tells devices apart, and stays the same while a device is connected.
    pub id: usize,
    // What it calls itself, like "Xbox Controller".
    pub name: String,
    // Its name, then its vendor and product IDs, like "Xbox Controller
    // (045E:0B13)".
    pub label: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub revision: u16,
    // Its HID usage page and usage, like 0x01 and 0x06 for a keyboard.
    pub usage: GameInputUsage,
    pub hardware_version: GameInputVersion,
    pub firmware_version: GameInputVersion,
    pub family: GameInputDeviceFamily,
    pub supported_input: GameInputKind,
    pub rumble_motors: GameInputRumbleMotors,
    pub system_buttons: GameInputSystemButtons,
    // Windows' container of the physical device, which the devices it makes
    // up share, like a mouse's keyboard for its macros.
    pub container_id: GUID,
    // The path of its device interface, or "" if it has none.
    pub pnp_path: String,
    pub xinput_index: Option<u32>,
    pub keyboard: Option<GameInputKeyboardInfo>,
    pub mouse: Option<GameInputMouseInfo>,
    pub gamepad: Option<GameInputGamepadInfo>,
}

// A snapshot of one device's whole state, at a time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    // The ID of the device it's from (see Device), or None when GameInput
    // doesn't say.
    pub device: Option<usize>,
    // On GameInput's clock, in microseconds.
    pub timestamp: u64,
    // Which kinds of input the reading has, like a gamepad's, or both a
    // keyboard's and a mouse's.
    pub kinds: GameInputKind,
    pub gamepad: GameInputGamepadState,
    // The keys held down.
    pub keys: Vec<GameInputKeyState>,
    // The buttons held, and running totals of the motion and the wheels.
    pub mouse: GameInputMouseState,
    // Whether it's only its device's state as the walk first found the
    // device, from before GameInput's history, like a device's state at rest
    // from before the process's first input (see Walker): what the device
    // holds, but no input of the frame's, so that no input latency starts at
    // it.
    pub state: bool,
}

// The kinds of input that every frame reads, in one walk of the stream: a
// reading with any of them.
pub const KINDS: GameInputKind = GameInputKindGamepad | GameInputKindKeyboard | GameInputKindMouse;

type DeviceQueue = Mutex<Vec<(GameInputDeviceEvent, IGameInputDevice)>>;

// GameInput's device callback runs on one of its threads. It only queues the
// event, and the main thread takes it in `read`.
unsafe extern "system" fn on_device_event(
    _token: GameInputCallbackToken,
    context: *mut c_void,
    event: GameInputDeviceEvent,
    device: windows_core::Ref<IGameInputDevice>,
) {
    let queue = unsafe { &*(context as *const DeviceQueue) };
    if let Some(device) = device.cloned() {
        queue.lock().unwrap().push((event, device));
    }
}

pub struct Devices {
    game_input: IGameInput,
    runtime: Runtime,
    callback_token: GameInputCallbackToken,
    // The queue that the callback fills, which it holds a pointer to. It's
    // GameInput's thread that pushes the devices that the main thread takes:
    // GameInput's objects can be used from any thread, though its bindings
    // don't say that they're Send and Sync.
    queue: *mut DeviceQueue,
    // Where the walk of the stream is.
    walker: Walker<IGameInput>,
    // How many times a frame's walk lost its place in the stream, and started
    // over from the history's start.
    restarts: u64,
    // Every device seen, as GameInput's object and as data. GameInput keeps
    // one object per device, so the object's address tells devices apart.
    known: Vec<(IGameInputDevice, Device)>,
    // GameInput's microseconds at the counter's tick 0, which GameInput's
    // clock is a fixed distance from. Checked again every few seconds.
    epoch: i64,
    calibrated: i64,
    // This frame's readings, in the stream's order, device events, and the
    // window's focus changes, on GameInput's clock.
    readings: Vec<Reading>,
    device_events: Vec<(GameInputDeviceEvent, Device)>,
    focus_changes: Vec<(u64, bool)>,
    // The devices connected now, in the order they connected, as every
    // frame's device events so far say.
    connected: Vec<Device>,
    // Whether the window has focus, as the last focus change left it.
    focused: bool,
    frame: u64,
}

// How often GameInput's clock is checked against the counter's, in seconds.
const CALIBRATION_SECONDS: f64 = 10.0;

impl Devices {
    // Starts GameInput, with GameInput.lib's loader, which loads the installed
    // runtime (see Library/game-input), and starts listening for gamepads,
    // keyboards and mice. The callback also reports the devices that are already
    // connected.
    pub fn new() -> Result<Devices, String> {
        let (game_input, runtime) = game_input::create()?;
        let queue = Box::into_raw(Box::new(DeviceQueue::default()));
        let mut callback_token = GameInputCallbackToken::default();
        let registered = unsafe {
            game_input.RegisterDeviceCallback(
                None::<&IGameInputDevice>,
                KINDS,
                Some(queue as *mut c_void),
                Some(on_device_event),
                Some(&mut callback_token),
            )
        };
        if let Err(error) = registered.ok() {
            drop(unsafe { Box::from_raw(queue) });
            return Err(format!("GameInput couldn't listen for devices: {} ({})", error.message(), error.code()));
        }
        // GameInput's background input stays off, as it is by default, so
        // GameInput gives the process input only while it has focus. On, it
        // would give input without focus too, but GameInput then reads a
        // gamepad in Xbox 360 mode on a timer instead of as it reports. On the
        // development machine, with GameInput 4.0.306, two GameSir controllers
        // in Xbox 360 mode that report 8,000 times a second gave a focused
        // window 64 readings a second with background input on, 15.6 ms
        // apart, and about 7,500 with it off.
        let mut devices = Devices {
            game_input,
            runtime,
            callback_token,
            queue,
            walker: Walker::default(),
            restarts: 0,
            known: Vec::new(),
            epoch: 0,
            calibrated: 0,
            readings: Vec::new(),
            device_events: Vec::new(),
            focus_changes: Vec::new(),
            connected: Vec::new(),
            focused: false,
            frame: 0,
        };
        devices.calibrate();
        Ok(devices)
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    // The time now on GameInput's clock, in microseconds.
    pub fn now(&self) -> u64 {
        unsafe { self.game_input.GetCurrentTimestamp() }
    }

    // A time on GameInput's clock as the counter's ticks.
    pub fn qpc(&self, timestamp: u64) -> i64 {
        clock::ticks_from_microseconds(timestamp as i64 - self.epoch)
    }

    // A time on the counter as GameInput's microseconds.
    pub fn microseconds(&self, ticks: i64) -> u64 {
        (self.epoch + clock::microseconds_from_ticks(ticks)).max(0) as u64
    }

    // Finds where GameInput's clock is from the counter's, from the closest
    // of a few readings of both.
    fn calibrate(&mut self) {
        let mut best = (i64::MAX, 0, 0);
        for _ in 0..8 {
            let before = clock::now();
            let game_input = self.now() as i64;
            let after = clock::now();
            if after - before < best.0 {
                best = (after - before, (before + after) / 2, game_input);
            }
        }
        let (_, middle, game_input) = best;
        let middle_microseconds = (middle as i128 * 1_000_000 / clock::frequency() as i128) as i64;
        self.epoch = game_input - middle_microseconds;
        self.calibrated = middle;
    }

    // Reads the frame's input: every reading since the last frame, in the
    // stream's order, and what happened to devices, with the window's focus
    // changes since the last frame, which GameInput doesn't have, for
    // programs that read the readings themselves.
    #[allow(non_upper_case_globals)]
    pub fn read(&mut self, focus_changes: &[FocusChange]) {
        self.frame += 1;
        if clock::seconds(clock::now() - self.calibrated) >= CALIBRATION_SECONDS {
            self.calibrate();
        }
        self.focus_changes = focus_changes.iter().map(|change| (self.microseconds(change.time), change.gained)).collect();
        if let Some(last) = focus_changes.last() {
            self.focused = last.gained;
        }
        self.device_events.clear();
        let events: Vec<_> = unsafe { (*self.queue).lock().unwrap().drain(..).collect() };
        for (event, object) in events {
            // A device that connects, or whose keyboard layout or XInput
            // index changes, is described again.
            if matches!(
                event,
                GameInputDeviceEventConnected | GameInputDeviceEventKeyboardLayoutUpdated | GameInputDeviceEventXInputIndexUpdated
            ) {
                self.known.retain(|(known, _)| *known != object);
            }
            let device = unsafe { self.device(&object) };
            match event {
                GameInputDeviceEventConnected => {
                    self.connected.retain(|known| known.id != device.id);
                    self.connected.push(device.clone());
                }
                GameInputDeviceEventDisconnected => self.connected.retain(|known| known.id != device.id),
                _ => {
                    if let Some(known) = self.connected.iter_mut().find(|known| known.id == device.id) {
                        *known = device.clone();
                    }
                }
            }
            self.device_events.push((event, device));
        }
        let known: Vec<IGameInputDevice> = self.known.iter().map(|(object, _)| object.clone()).collect();
        let walked = self.walker.walk(&self.game_input, &known);
        if walked.restarted {
            self.restarts += 1;
        }
        self.readings = walked
            .readings
            .iter()
            .map(|reading| Reading {
                state: walked.states.contains(reading),
                ..unsafe { self.reading(reading) }
            })
            .collect();
    }

    // How many frames have read input, which tells a program whether it has
    // already seen this frame's readings.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    // This frame's readings, in the stream's order: the order the input
    // happened in.
    pub fn readings(&self) -> &[Reading] {
        &self.readings
    }

    // How many times a frame lost its place in the stream, like after a frame
    // that took longer than GameInput's history lasts, and lost the readings
    // that left the history.
    pub fn restarts(&self) -> u64 {
        self.restarts
    }

    // What happened to devices this frame, oldest first: they connected,
    // disconnected, or changed.
    pub fn device_events(&self) -> &[(GameInputDeviceEvent, Device)] {
        &self.device_events
    }

    // The devices connected now, in the order they connected, as this and
    // every earlier frame's device events say, for a program that didn't see
    // some frames' events, like those that the error page of a wrong window
    // setup showed in, which the program doesn't run in.
    pub fn connected(&self) -> &[Device] {
        &self.connected
    }

    // When the window got or lost focus since the last frame, oldest first,
    // on GameInput's clock, as its readings' timestamps are.
    pub fn focus_changes(&self) -> &[(u64, bool)] {
        &self.focus_changes
    }

    // Whether the window has focus as the frame's read leaves it, for
    // programs that read the readings themselves: the interface never hears
    // of focus.
    pub fn focused(&self) -> bool {
        self.focused
    }

    // Runs a gamepad's motors, or stops them with None.
    pub fn set_rumble(&mut self, device: usize, params: Option<&GameInputRumbleParams>) {
        if let Some((object, _)) = self.known.iter().find(|(_, known)| known.id == device) {
            unsafe { object.SetRumbleState(params.map(|params| params as *const _)) };
        }
    }

    // The device's data, from what's known about it, or from GameInput.
    unsafe fn device(&mut self, device: &IGameInputDevice) -> Device {
        match self.known.iter().position(|(object, _)| object == device) {
            Some(index) => self.known[index].1.clone(),
            None => {
                let described = unsafe { describe(device) };
                self.known.push((device.clone(), described.clone()));
                described
            }
        }
    }

    unsafe fn reading(&mut self, reading: &IGameInputReading) -> Reading {
        unsafe {
            let kinds = reading.GetInputKind();
            // The device's object is kept, even if its device event hasn't
            // come yet, so that no other device can get its address, and with
            // it its ID.
            let mut device = None;
            reading.GetDevice(&mut device);
            let device = device.map(|device| self.device(&device).id);
            let mut data = Reading {
                device,
                timestamp: reading.GetTimestamp(),
                kinds,
                ..Default::default()
            };
            if kinds & GameInputKindGamepad != 0 {
                reading.GetGamepadState(&mut data.gamepad);
            }
            if kinds & GameInputKindKeyboard != 0 {
                let mut keys = vec![GameInputKeyState::default(); reading.GetKeyCount() as usize];
                let count = reading.GetKeyState(keys.len() as u32, keys.as_mut_ptr());
                keys.truncate(count as usize);
                data.keys = keys;
            }
            if kinds & GameInputKindMouse != 0 {
                reading.GetMouseState(&mut data.mouse);
            }
            data
        }
    }
}

// GameInput's stream as a walk sees it: GetCurrentReading, GetNextReading
// and GetPreviousReading, of every kind that frames read, with a device's
// filter or without, each with the HRESULT it fails with, and a reading's
// device. A test makes one up.
pub trait Stream {
    type Reading: Clone + PartialEq;
    type Device: Clone + PartialEq;
    fn current(&self, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn next(&self, after: &Self::Reading, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn previous(&self, before: &Self::Reading) -> Result<Self::Reading, HRESULT>;
    fn device(&self, reading: &Self::Reading) -> Option<Self::Device>;
}

// What a frame's walk of the stream found.
#[derive(Clone, Debug, PartialEq)]
pub struct Walked<R> {
    // The readings to hand out, in the stream's order.
    pub readings: Vec<R>,
    // Those of them that are only their devices' states as the walk first
    // found the devices, from before the history, and no input since the
    // last walk: the newest reading of a device that has none in the history,
    // or GameInput's newest reading before the process's first, which isn't
    // in it, when the walk has handed out none of the device's before. They
    // can be from long before, like from as the program started.
    pub states: Vec<R>,
    // Whether the walk lost its place and started over, which loses the
    // readings that left the history meanwhile, if any did.
    pub restarted: bool,
}

// Walks GameInput's stream, a frame at a time, as Microsoft's documentation
// and its GameInputSequential sample walk it:
//
// - Each walk hands out every reading after the last one handed out, in the
//   stream's order, until GAMEINPUT_E_READING_NOT_FOUND says there's nothing
//   newer.
// - The first walk, and one that loses its place, on any other failure, like
//   the last reading having left GameInput's history, start over: they hand
//   out every reading in the history after the last reading handed out, or
//   all of it, in the stream's order, after the newest reading of each device
//   that has none in it, which is older than the history, whose order the
//   history no longer has, unless it was handed out already. Microsoft's
//   sample starts over from the newest reading of the one device it walks;
//   this keeps what the history still has, so only the readings that left it
//   are lost, which a frame that took longer than the history lasts can't
//   help, and no device keeps what it held before them, like a key that was
//   let go of in them. A reading from before the history, of a device that
//   the walk has handed out none of before, is only the device's state, and
//   no input since the last walk: it's among the walk's `states`. One of a
//   device that the walk knew came since the last walk, like a key let go of
//   while a frame took longer than the history lasts, and is input.
// - Until the process has its first reading, GetCurrentReading gives one
//   that isn't in the history, a device's state at rest, from which
//   GetNextReading and GetPreviousReading fail, as measured with GameInput
//   4.0.306, so each walk starts over until then, and loses nothing: the
//   history holds no reading from before it.
// - If there's no newest reading, the next walk starts as the first did.
//
// Readings are known by their objects, which GameInput's readings compare
// by, never by their times, which can't tell readings apart, so a reading is
// never handed out twice, and nothing is reordered.
pub struct Walker<S: Stream> {
    // The last reading handed out, which the next walk starts after.
    last: Option<S::Reading>,
    // The last reading handed out of each device.
    latest: Vec<(Option<S::Device>, S::Reading)>,
}

impl<S: Stream> Default for Walker<S> {
    fn default() -> Self {
        Walker {
            last: None,
            latest: Vec::new(),
        }
    }
}

impl<S: Stream> Walker<S> {
    // A frame's walk of the stream, with the devices known, which a walk that
    // starts over brings up to date.
    pub fn walk(&mut self, stream: &S, devices: &[S::Device]) -> Walked<S::Reading> {
        let mut walked = Walked {
            readings: Vec::new(),
            states: Vec::new(),
            restarted: false,
        };
        let Some(mut from) = self.last.clone() else {
            self.start_over(stream, devices, None, &mut walked);
            return walked;
        };
        loop {
            match stream.next(&from, None) {
                Ok(reading) => {
                    self.hand_out(stream, reading.clone(), &mut walked.readings);
                    from = reading;
                }
                Err(code) if code == GAMEINPUT_E_READING_NOT_FOUND => {
                    self.last = Some(from);
                    break;
                }
                Err(_) => {
                    walked.restarted = true;
                    self.start_over(stream, devices, Some(&from), &mut walked);
                    break;
                }
            }
        }
        walked
    }

    // Hands a reading out, as its device's last.
    fn hand_out(&mut self, stream: &S, reading: S::Reading, readings: &mut Vec<S::Reading>) {
        let device = stream.device(&reading);
        match self.latest.iter_mut().find(|(known, _)| *known == device) {
            Some((_, latest)) => *latest = reading.clone(),
            None => self.latest.push((device, reading.clone())),
        }
        readings.push(reading);
    }

    // Starts the walk over, and hands out what `start` finds, with the
    // devices' states among the walk's `states`.
    fn start_over(&mut self, stream: &S, devices: &[S::Device], from: Option<&S::Reading>, walked: &mut Walked<S::Reading>) {
        for (reading, state) in self.start(stream, devices, from) {
            if state {
                walked.states.push(reading.clone());
            }
            self.hand_out(stream, reading, &mut walked.readings);
        }
    }

    // Starts the walk over, after `from`, the last reading handed out, if any:
    // the newest reading of each device that has none in the history, which
    // is older than it, then every reading in the history after `from`, in
    // the stream's order, the newest last, leaving out those handed out
    // already. Each with whether it's only its device's state: from before
    // the history, of a device that the walk hasn't handed out a reading of.
    fn start(&mut self, stream: &S, devices: &[S::Device], from: Option<&S::Reading>) -> Vec<(S::Reading, bool)> {
        let Ok(newest) = stream.current(None) else {
            self.last = None;
            return Vec::new();
        };
        // Before the process's first reading, the newest is a device's state
        // at rest, outside the history, which GetNextReading fails from.
        let newest_outside = matches!(stream.next(&newest, None), Err(code) if code != GAMEINPUT_E_READING_NOT_FOUND);
        // The readings in the history, met walking back from the newest, as
        // far as `from` or the history's start.
        let mut met: Vec<(Option<S::Device>, S::Reading)> = vec![(stream.device(&newest), newest.clone())];
        let mut reading = newest.clone();
        while Some(&reading) != from {
            let Ok(previous) = stream.previous(&reading) else {
                break;
            };
            if Some(&previous) == from {
                break;
            }
            met.push((stream.device(&previous), previous.clone()));
            reading = previous;
        }
        met.reverse();
        // The newest reading of each device that the walk back didn't meet,
        // which is older than the history, or at or before `from`, unless it's
        // after the newest, which the next walk hands out: one is, if the
        // device has a reading after the newest, which is looked for after
        // the device's newest reading was taken, so that a reading that comes
        // in between can't be handed out twice.
        let mut older = Vec::new();
        for device in devices {
            if met.iter().any(|(known, _)| known.as_ref() == Some(device)) {
                continue;
            }
            let Ok(current) = stream.current(Some(device)) else {
                continue;
            };
            if matches!(stream.next(&newest, Some(device)), Err(code) if code == GAMEINPUT_E_READING_NOT_FOUND) {
                older.push((Some(device.clone()), current));
            }
        }
        let known = |device: &Option<S::Device>| self.latest.iter().any(|(known, _)| known == device);
        let outside = older.into_iter().map(|(device, reading)| (device, reading, true));
        let inside = met.into_iter().map(|(device, reading)| {
            let outside = newest_outside && reading == newest;
            (device, reading, outside)
        });
        let found = outside
            .chain(inside)
            .filter(|(device, reading, _)| !self.latest.iter().any(|(known, latest)| known == device && latest == reading))
            .map(|(device, reading, outside)| {
                let state = outside && !known(&device);
                (reading, state)
            })
            .collect();
        self.last = Some(newest);
        found
    }
}

// GameInput's stream, read with GetCurrentReading, GetNextReading and
// GetPreviousReading of every kind that frames read, with the HRESULT that
// GameInput returns. GetNextReading fails every frame that has nothing new,
// and the bindings' Result makes each failure a windows_core::Error, which
// asks COM for the thread's error info.
impl Stream for IGameInput {
    type Reading = IGameInputReading;
    type Device = IGameInputDevice;

    fn current(&self, device: Option<&IGameInputDevice>) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        let device = device.map_or(std::ptr::null_mut(), |device| device.as_raw());
        unsafe {
            let code = (Interface::vtable(self).GetCurrentReading)(self.as_raw(), KINDS, device, &mut reading);
            returned(code, reading)
        }
    }

    fn next(&self, after: &IGameInputReading, device: Option<&IGameInputDevice>) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        let device = device.map_or(std::ptr::null_mut(), |device| device.as_raw());
        unsafe {
            let code = (Interface::vtable(self).GetNextReading)(self.as_raw(), after.as_raw(), KINDS, device, &mut reading);
            returned(code, reading)
        }
    }

    fn previous(&self, before: &IGameInputReading) -> Result<IGameInputReading, HRESULT> {
        let mut reading = std::ptr::null_mut();
        unsafe {
            let code = (Interface::vtable(self).GetPreviousReading)(self.as_raw(), before.as_raw(), KINDS, std::ptr::null_mut(), &mut reading);
            returned(code, reading)
        }
    }

    fn device(&self, reading: &IGameInputReading) -> Option<IGameInputDevice> {
        let mut device = None;
        unsafe { reading.GetDevice(&mut device) };
        device
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        unsafe {
            // Once it returns, the callback doesn't run again, so its queue
            // can go.
            self.game_input.UnregisterCallback(self.callback_token);
            drop(Box::from_raw(self.queue));
        }
    }
}

// The reading that a GameInput call returned, which is now ours to release,
// or the HRESULT that it failed with.
unsafe fn returned(code: HRESULT, reading: *mut c_void) -> Result<IGameInputReading, HRESULT> {
    if code.is_ok() {
        Ok(unsafe { IGameInputReading::from_raw(reading) })
    } else {
        Err(code)
    }
}

// A device's data, from GameInput.
unsafe fn describe(device: &IGameInputDevice) -> Device {
    unsafe {
        let name = utf8(|size, buffer| device.GetDisplayName(size, buffer));
        let name = if name.is_empty() { "Unnamed device".to_string() } else { name };
        let (vendor_id, product_id) = (device.GetVendorId(), device.GetProductId());
        let mut usage = GameInputUsage::default();
        device.GetUsage(&mut usage);
        let mut hardware_version = GameInputVersion::default();
        device.GetHardwareVersion(&mut hardware_version);
        let mut firmware_version = GameInputVersion::default();
        device.GetFirmwareVersion(&mut firmware_version);
        let mut container_id = GUID::default();
        device.GetContainerId(&mut container_id);
        let mut xinput_index = 0;
        let mut keyboard = GameInputKeyboardInfo::default();
        let mut mouse = GameInputMouseInfo::default();
        let mut gamepad = GameInputGamepadInfo::default();
        Device {
            id: device.as_raw() as usize,
            label: format!("{name} ({vendor_id:04X}:{product_id:04X})"),
            name,
            vendor_id,
            product_id,
            revision: device.GetRevisionNumber(),
            usage,
            hardware_version,
            firmware_version,
            family: device.GetDeviceFamily(),
            supported_input: device.GetSupportedInput(),
            rumble_motors: device.GetSupportedRumbleMotors(),
            system_buttons: device.GetSupportedSystemButtons(),
            container_id,
            pnp_path: utf8(|size, buffer| device.GetPnpPath(size, buffer)),
            xinput_index: device.GetXInputDeviceIndex(&mut xinput_index).then_some(xinput_index),
            keyboard: device.GetKeyboardInfo(&mut keyboard).then_some(keyboard),
            mouse: device.GetMouseInfo(&mut mouse).then_some(mouse),
            gamepad: device.GetGamepadInfo(&mut gamepad).then_some(gamepad),
        }
    }
}

// A string that a GameInput method writes as UTF-8 with a terminating zero,
// into a buffer of the size it's given, after saying how big it is when given
// no buffer.
fn utf8(get: impl Fn(u32, Option<*mut i8>) -> u32) -> String {
    let mut buffer = vec![0u8; get(0, None) as usize];
    if !buffer.is_empty() {
        get(buffer.len() as u32, Some(buffer.as_mut_ptr().cast()));
    }
    String::from_utf8_lossy(&buffer).trim_end_matches('\0').to_string()
}
