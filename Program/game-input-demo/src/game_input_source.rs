use std::cell::RefCell;
use std::rc::Rc;

use game_input::Runtime;
use gameinput_bindings_raw::*;
use gui_1::Devices;

use crate::device_tree::Tree;
use crate::devices::{Device, InputSource, Reading};

pub struct GameInputSource {
    devices: Rc<RefCell<Devices>>,
    runtime: Runtime,
    // The last frames that were handed out, so that each is only once.
    events_frame: u64,
    readings_frame: u64,
    focus_frame: u64,
    // Every device seen, so that each is looked up in the device tree once.
    described: Vec<Device>,
    // The devices connected, as the device events handed out say.
    handed: Vec<usize>,
}

// The devices gone and the devices that connected in frames that the source
// didn't see. One that went and came back meanwhile is neither.
pub fn missed_events(handed: &[usize], connected: &[gui_1::Device]) -> (Vec<usize>, Vec<gui_1::Device>) {
    let gone = handed.iter().copied().filter(|id| !connected.iter().any(|device| device.id == *id)).collect();
    let came = connected.iter().filter(|device| !handed.contains(&device.id)).cloned().collect();
    (gone, came)
}

impl GameInputSource {
    pub fn new(devices: Rc<RefCell<Devices>>) -> Self {
        let runtime = {
            let devices = devices.borrow();
            Runtime {
                path: devices.runtime().path.clone(),
                version: devices.runtime().version,
            }
        };
        Self {
            devices,
            runtime,
            events_frame: 0,
            readings_frame: 0,
            focus_frame: 0,
            described: Vec::new(),
            handed: Vec::new(),
        }
    }

    fn describe(&mut self, device: &gui_1::Device, changed: bool) -> Device {
        if changed {
            self.described.retain(|known| known.id != device.id);
        }
        if let Some(known) = self.described.iter().find(|known| known.id == device.id) {
            return known.clone();
        }
        let described = Device::from_game_input(device, Tree::look_up(device.pnp_path.clone()));
        self.described.push(described.clone());
        described
    }
}

impl InputSource for GameInputSource {
    fn runtime(&self) -> Option<&Runtime> {
        Some(&self.runtime)
    }

    fn now(&mut self) -> u64 {
        self.devices.borrow().now()
    }

    // The library hands out a frame's device events in that frame only, and the
    // demo doesn't run in the frames that show the error page of a wrong window
    // setup, so it works out what it missed from the devices connected now.
    #[allow(non_upper_case_globals)]
    fn device_events(&mut self) -> Vec<(GameInputDeviceEvent, Device)> {
        let (events, gone) = {
            let devices = self.devices.borrow();
            if devices.frame() == self.events_frame {
                return Vec::new();
            }
            let missed = devices.frame() > self.events_frame + 1;
            self.events_frame = devices.frame();
            if missed {
                let (gone, came) = missed_events(&self.handed, devices.connected());
                (came.into_iter().map(|device| (GameInputDeviceEventConnected, device)).collect(), gone)
            } else {
                (devices.device_events().to_vec(), Vec::new())
            }
        };
        let gone = gone.into_iter().filter_map(|id| self.described.iter().find(|known| known.id == id).cloned());
        let mut handed: Vec<_> = gone.map(|device| (GameInputDeviceEventDisconnected, device)).collect();
        for (event, device) in events {
            let changed = matches!(
                event,
                GameInputDeviceEventConnected | GameInputDeviceEventKeyboardLayoutUpdated | GameInputDeviceEventXInputIndexUpdated
            );
            handed.push((event, self.describe(&device, changed)));
        }
        for (event, device) in &handed {
            match *event {
                GameInputDeviceEventConnected if !self.handed.contains(&device.id) => self.handed.push(device.id),
                GameInputDeviceEventDisconnected => self.handed.retain(|id| *id != device.id),
                _ => {}
            }
        }
        handed
    }

    fn focus(&mut self) -> (bool, bool) {
        (self.devices.borrow().focused(), false)
    }

    fn focus_changes(&mut self) -> Vec<(u64, bool)> {
        let devices = self.devices.borrow();
        if devices.frame() == self.focus_frame {
            return Vec::new();
        }
        self.focus_frame = devices.frame();
        devices.focus_changes().to_vec()
    }

    fn readings(&mut self) -> Vec<Reading> {
        let devices = self.devices.borrow();
        if devices.frame() == self.readings_frame {
            return Vec::new();
        }
        self.readings_frame = devices.frame();
        devices.readings().to_vec()
    }

    fn set_rumble(&mut self, device: usize, params: Option<&GameInputRumbleParams>) {
        self.devices.borrow_mut().set_rumble(device, params);
    }
}
