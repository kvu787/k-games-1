use core::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gameinput_bindings_raw::*;

const fn laid_out<T>(size: usize, align: usize) -> bool {
    size_of::<T>() == size && align_of::<T>() == align
}

// As MSVC compiles the v4 header, and the Windows SDK's windef.h, for x64. The
// interfaces' method counts include IUnknown's three.
const _: () = {
    assert!(laid_out::<APP_LOCAL_DEVICE_ID>(32, 1));
    assert!(laid_out::<GameInputGamepadInfo>(116, 4));
    assert!(laid_out::<GameInputGamepadState>(28, 4));
    assert!(laid_out::<GameInputKeyState>(12, 4));
    assert!(laid_out::<GameInputKeyboardInfo>(28, 4));
    assert!(laid_out::<GameInputMouseInfo>(12, 4));
    assert!(laid_out::<GameInputMouseState>(56, 8));
    assert!(laid_out::<GameInputRumbleParams>(16, 4));
    assert!(laid_out::<GameInputUsage>(4, 2));
    assert!(laid_out::<GameInputVersion>(8, 2));
    assert!(size_of::<IGameInput_Vtbl>() == (3 + 13) * size_of::<usize>());
    assert!(size_of::<IGameInputDevice_Vtbl>() == (3 + 60) * size_of::<usize>());
    assert!(size_of::<IGameInputReading_Vtbl>() == (3 + 21) * size_of::<usize>());
};

fn written<T: Default>(write: impl FnOnce(*mut T)) -> T {
    let mut value = T::default();
    write(&mut value);
    value
}

// Writes UTF-8 with a terminating zero.
type Text = unsafe fn(&IGameInputDevice, u32, Option<*mut i8>) -> u32;

#[test]
fn devices_say_what_they_are() {
    // GameInput calls back on a thread of its own.
    unsafe extern "system" fn on_connected(
        _: GameInputCallbackToken,
        context: *mut c_void,
        event: GameInputDeviceEvent,
        device: windows_core::Ref<IGameInputDevice>,
    ) {
        let connected = unsafe { &*(context as *const Mutex<Vec<IGameInputDevice>>) };
        if event == GameInputDeviceEventConnected
            && let Some(device) = device.cloned()
        {
            connected.lock().unwrap().push(device);
        }
    }
    let connected: Mutex<Vec<IGameInputDevice>> = Mutex::new(Vec::new());

    // The callback reports the devices that are already connected, some time
    // after GameInput starts.
    let (game_input, _runtime) = game_input::create().unwrap();
    let kinds = GameInputKindGamepad | GameInputKindKeyboard | GameInputKindMouse;
    let mut token = GameInputCallbackToken::default();
    let context = &raw const connected as *mut c_void;
    unsafe { game_input.RegisterDeviceCallback(None::<&IGameInputDevice>, kinds, Some(context), Some(on_connected), Some(&mut token)) }
        .ok()
        .unwrap();
    assert_ne!(token, GameInputCallbackToken::default());
    let deadline = Instant::now() + Duration::from_secs(10);
    while connected.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "GameInput reported no keyboard, mouse or gamepad");
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(unsafe { game_input.UnregisterCallback(token) });

    let devices = std::mem::take(&mut *connected.lock().unwrap());
    let mut paths = 0;
    for device in &devices {
        unsafe {
            for (text, get) in [("name", IGameInputDevice::GetDisplayName as Text), ("PnP path", IGameInputDevice::GetPnpPath)] {
                // Without a buffer, it gives the size.
                let size = get(device, 0, None);
                if size == 0 {
                    continue;
                }
                let mut buffer = vec![0xFF; size as usize];
                assert_eq!(get(device, size, Some(buffer.as_mut_ptr().cast())), size, "the {text}'s size");
                assert_eq!(buffer.iter().position(|&byte| byte == 0), Some(buffer.len() - 1), "the {text}: {buffer:?}");
                assert!(std::str::from_utf8(&buffer[..buffer.len() - 1]).is_ok(), "the {text}: {buffer:?}");
                paths += usize::from(text == "PnP path");
            }
            assert_eq!(written(|usage| device.GetUsage(usage)), written(|usage| device.GetUsage(usage)));
            assert_eq!(written(|version| device.GetHardwareVersion(version)), written(|version| device.GetHardwareVersion(version)));
            assert_eq!(written(|version| device.GetFirmwareVersion(version)), written(|version| device.GetFirmwareVersion(version)));
            assert_eq!(written(|id| device.GetContainerId(id)), written(|id| device.GetContainerId(id)));
            let supported = device.GetSupportedInput();
            let mut keyboard = GameInputKeyboardInfo::default();
            assert_eq!(device.GetKeyboardInfo(&mut keyboard), supported & GameInputKindKeyboard != 0);
            let mut mouse = GameInputMouseInfo::default();
            assert_eq!(device.GetMouseInfo(&mut mouse), supported & GameInputKindMouse != 0);
            // Slots further down the device's vtable, and the GameInput
            // object's.
            assert!(device.IsConnected());
            let mut id = APP_LOCAL_DEVICE_ID::default();
            device.GetDeviceId(&mut id);
            assert_ne!(id, APP_LOCAL_DEVICE_ID::default());
            assert_eq!(game_input.FindDeviceFromId(&id).unwrap(), *device);
        }
    }
    // Keyboards and mice are on a bus, so they have a path.
    assert!(paths > 0, "no device of {} has a PnP path", devices.len());
}
