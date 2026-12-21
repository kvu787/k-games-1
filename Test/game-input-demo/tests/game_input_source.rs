use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use game_input_demo::game_input_source::{GameInputSource, missed_events};
use game_input_demo::input::Input;

fn device(id: usize, label: &str) -> gui_1::Device {
    gui_1::Device {
        id,
        label: label.to_string(),
        ..Default::default()
    }
}

#[test]
fn what_frames_that_the_demo_missed_did_to_the_devices() {
    let connected = [device(5, "Pad"), device(2, "Keys"), device(7, "Rodent")];
    let (gone, came) = missed_events(&[1, 2, 3], &connected);
    assert_eq!(gone, [1, 3]);
    assert_eq!(came.iter().map(|device| device.id).collect::<Vec<_>>(), [5, 7]);
    let (gone, came) = missed_events(&[5, 2, 7], &connected);
    assert!(gone.is_empty() && came.is_empty());
}

#[test]
fn the_demo_shows_the_devices_that_connected_in_frames_that_it_did_not_run() {
    let devices = Rc::new(RefCell::new(gui_1::Devices::new().unwrap()));
    // The demo doesn't run in these frames.
    let start = Instant::now();
    loop {
        devices.borrow_mut().read(&[]);
        if devices.borrow().frame() >= 2 && !devices.borrow().connected().is_empty() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "GameInput reported no device: this test needs one connected");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut input = Input::new(Box::new(GameInputSource::new(devices.clone())), 0.1);
    devices.borrow_mut().read(&[]);
    input.update(true);
    let mut connected: Vec<usize> = devices.borrow().connected().iter().map(|device| device.id).collect();
    let mut shown: Vec<usize> = input.devices.iter().map(|device| device.id).collect();
    connected.sort();
    shown.sort();
    assert_eq!(shown, connected);
}
