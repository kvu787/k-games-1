// Reads gamepads, keyboards and mice with GameInput, once a frame. A reading is
// a snapshot of one device's whole state. GameInput puts every device's
// readings in one stream, in the order the input happened, with a short history
// of it.

use std::ffi::c_void;
use std::sync::Mutex;

use game_input::Runtime;
use gameinput_bindings_raw::*;
use windows_core::{GUID, HRESULT, Interface};

use crate::platform::clock;
use crate::platform::window::FocusChange;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    // Stays the same while the device is connected.
    pub id: usize,
    pub name: String,
    // Like "Xbox Controller (045E:0B13)".
    pub label: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub revision: u16,
    pub usage: GameInputUsage,
    pub hardware_version: GameInputVersion,
    pub firmware_version: GameInputVersion,
    pub family: GameInputDeviceFamily,
    pub supported_input: GameInputKind,
    pub rumble_motors: GameInputRumbleMotors,
    pub system_buttons: GameInputSystemButtons,
    // Windows' container of the physical device, which the devices it makes
    // up share.
    pub container_id: GUID,
    // "" if it has none.
    pub pnp_path: String,
    pub xinput_index: Option<u32>,
    pub keyboard: Option<GameInputKeyboardInfo>,
    pub mouse: Option<GameInputMouseInfo>,
    pub gamepad: Option<GameInputGamepadInfo>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    // None when GameInput doesn't say.
    pub device: Option<usize>,
    // On GameInput's clock, in microseconds.
    pub timestamp: u64,
    // A reading can have more than one.
    pub kinds: GameInputKind,
    pub gamepad: GameInputGamepadState,
    pub keys: Vec<GameInputKeyState>,
    // The buttons held, and running totals of the motion and the wheels.
    pub mouse: GameInputMouseState,
    // Whether it's one of `Walked::states`, and so no input of the frame's.
    pub state: bool,
}

pub const KINDS: GameInputKind = GameInputKindGamepad | GameInputKindKeyboard | GameInputKindMouse;

type DeviceQueue = Mutex<Vec<(GameInputDeviceEvent, IGameInputDevice)>>;

// Runs on one of GameInput's threads.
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
    // The callback holds a pointer to it. The main thread takes the devices
    // that GameInput's thread pushes: GameInput's objects can be used from any
    // thread, though the bindings don't say that they're Send and Sync.
    queue: *mut DeviceQueue,
    walker: Walker<IGameInput>,
    restarts: u64,
    // GameInput keeps one object per device, so the object's address tells
    // devices apart.
    known: Vec<(IGameInputDevice, Device)>,
    // GameInput's microseconds at the counter's tick 0.
    epoch: i64,
    calibrated: i64,
    // This frame's.
    readings: Vec<Reading>,
    device_events: Vec<(GameInputDeviceEvent, Device)>,
    focus_changes: Vec<(u64, bool)>,
    // In the order they connected.
    connected: Vec<Device>,
    focused: bool,
    frame: u64,
}

const CALIBRATION_SECONDS: f64 = 10.0;

impl Devices {
    // The callback also reports the devices that are already connected.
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
        // EnableBackgroundInput isn't called, as with it, GameInput reads
        // gamepads in Xbox 360 mode on a slow timer instead of as they report.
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

    // On GameInput's clock, in microseconds.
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

    // From the closest of a few readings of both clocks.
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
            // These change what GameInput says about the device.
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

    // Tells a program whether it has already seen this frame's readings.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    // This frame's, in the stream's order.
    pub fn readings(&self) -> &[Reading] {
        &self.readings
    }

    // How many times a frame took longer than GameInput's history lasts, and
    // lost the readings that left it.
    pub fn restarts(&self) -> u64 {
        self.restarts
    }

    // This frame's, oldest first.
    pub fn device_events(&self) -> &[(GameInputDeviceEvent, Device)] {
        &self.device_events
    }

    // In the order they connected. For a program that didn't run in every
    // frame, like those that showed the unsupported setup's error.
    pub fn connected(&self) -> &[Device] {
        &self.connected
    }

    // Since the last frame, oldest first, on GameInput's clock.
    pub fn focus_changes(&self) -> &[(u64, bool)] {
        &self.focus_changes
    }

    // As the frame's read leaves it.
    pub fn focused(&self) -> bool {
        self.focused
    }

    // None stops the motors.
    pub fn set_rumble(&mut self, device: usize, params: Option<&GameInputRumbleParams>) {
        if let Some((object, _)) = self.known.iter().find(|(_, known)| known.id == device) {
            unsafe { object.SetRumbleState(params.map(|params| params as *const _)) };
        }
    }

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
            // Keeps the device's object even before its device event comes, so
            // that no other device can get its address, which is its ID.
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

// GameInput's stream, which a test can make up. The errors are GameInput's own.
pub trait Stream {
    type Reading: Clone + PartialEq;
    type Device: Clone + PartialEq;
    fn current(&self, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn next(&self, after: &Self::Reading, device: Option<&Self::Device>) -> Result<Self::Reading, HRESULT>;
    fn previous(&self, before: &Self::Reading) -> Result<Self::Reading, HRESULT>;
    fn device(&self, reading: &Self::Reading) -> Option<Self::Device>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Walked<R> {
    // In the stream's order.
    pub readings: Vec<R>,
    // Those that are only a device's state from before the history, and no
    // input since the last walk, as the walk handed out none of the device's
    // before.
    pub states: Vec<R>,
    // Whether the walk lost its place, and maybe readings with it.
    pub restarted: bool,
}

// Walks GameInput's stream, a frame at a time, as Microsoft's
// GameInputSequential sample does:
//
// - A walk hands out every reading after the last one handed out, until
//   GAMEINPUT_E_READING_NOT_FOUND says there's nothing newer.
// - On any other failure, like the last reading having left the history, it
//   starts over, as the first walk does. It hands out the newest reading of
//   each device that has none in the history, so that no device keeps what it
//   held in the readings that were lost, and then what's in the history.
// - Before the process's first reading, GetCurrentReading gives one that isn't
//   in the history, from which GetNextReading and GetPreviousReading fail, so
//   each walk starts over until then.
//
// Readings are told apart by their objects, as two can have the same time.
pub struct Walker<S: Stream> {
    last: Option<S::Reading>,
    // Each device's last reading handed out.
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

    fn hand_out(&mut self, stream: &S, reading: S::Reading, readings: &mut Vec<S::Reading>) {
        let device = stream.device(&reading);
        match self.latest.iter_mut().find(|(known, _)| *known == device) {
            Some((_, latest)) => *latest = reading.clone(),
            None => self.latest.push((device, reading.clone())),
        }
        readings.push(reading);
    }

    fn start_over(&mut self, stream: &S, devices: &[S::Device], from: Option<&S::Reading>, walked: &mut Walked<S::Reading>) {
        for (reading, state) in self.start(stream, devices, from) {
            if state {
                walked.states.push(reading.clone());
            }
            self.hand_out(stream, reading, &mut walked.readings);
        }
    }

    // The readings to hand out as the walk starts over after `from`, each with
    // whether it's only its device's state.
    fn start(&mut self, stream: &S, devices: &[S::Device], from: Option<&S::Reading>) -> Vec<(S::Reading, bool)> {
        let Ok(newest) = stream.current(None) else {
            self.last = None;
            return Vec::new();
        };
        // Before the process's first reading, the newest is outside the
        // history.
        let newest_outside = matches!(stream.next(&newest, None), Err(code) if code != GAMEINPUT_E_READING_NOT_FOUND);
        // The history's readings, from the newest back to `from` or its start.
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
        // unless it's after `newest`, when the next walk hands it out. That's
        // looked for after taking the reading, so that one that comes in
        // between can't be handed out twice.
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

// It doesn't use the bindings' Result, which asks COM for the thread's error
// info at each failure, as GetNextReading fails every frame.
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

// The reading is ours to release.
unsafe fn returned(code: HRESULT, reading: *mut c_void) -> Result<IGameInputReading, HRESULT> {
    if code.is_ok() {
        Ok(unsafe { IGameInputReading::from_raw(reading) })
    } else {
        Err(code)
    }
}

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

// `get` writes UTF-8 with a terminating zero into a buffer of the size it's
// given, and says how big it is when given none.
fn utf8(get: impl Fn(u32, Option<*mut i8>) -> u32) -> String {
    let mut buffer = vec![0u8; get(0, None) as usize];
    if !buffer.is_empty() {
        get(buffer.len() as u32, Some(buffer.as_mut_ptr().cast()));
    }
    String::from_utf8_lossy(&buffer).trim_end_matches('\0').to_string()
}
