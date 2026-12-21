mod modules;

use core::ffi::c_void;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use game_input::installation::{self, INSTALL_COMMAND, RUNTIME, VERSION};
use gameinput_bindings_raw::{
    GameInputCallbackToken, GameInputDeviceEvent, GameInputKindGamepad, GameInputKindKeyboard, GameInputKindMouse,
    IGameInputDevice,
};

const USERS_COMMAND: &str = r#"winget install --exact --id "Microsoft.GameInput" --source "winget" --version "4.1.327""#;

#[test]
fn the_runtime_is_4_1_327_in_system32() {
    assert_eq!(VERSION, [4, 1, 327, 0]);
    assert_eq!(RUNTIME, r"C:\Windows\System32\GameInputRedist.dll");
    assert_eq!(installation::installed_runtime().unwrap(), Path::new(RUNTIME));

    let (_game_input, runtime) = game_input::create().unwrap();
    assert!(modules::same(&runtime.path, Path::new(RUNTIME)), "{:?}", runtime.path);
    assert_eq!(runtime.version, VERSION);
}

#[test]
fn the_version_is_read_from_the_dll_itself() {
    assert_eq!(installation::version_in(&std::fs::read(RUNTIME).unwrap()), Some(VERSION));
    assert_eq!(installation::version_in(&[]), None);

    let mut bytes = vec![0u8; 64];
    bytes[4..12].copy_from_slice(&[0xBD, 0x04, 0xEF, 0xFE, 0x00, 0x00, 0x02, 0x00]);
    assert_eq!(installation::version_in(&bytes), None);

    // 4.1.2.3, as its most significant half, 4 and 1, and its least, 2 and 3.
    bytes[32..48].copy_from_slice(&[
        0xBD, 0x04, 0xEF, 0xFE, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x04, 0x00, 0x03, 0x00, 0x02, 0x00,
    ]);
    assert_eq!(installation::version_in(&bytes), Some([4, 1, 2, 3]));
}

// System32 takes an administrator to change, so this checks a copy.
#[test]
fn a_dll_thats_being_written_isnt_checked() {
    let folder = std::env::current_exe().unwrap().with_file_name(format!("CheckedRuntime{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let _removed = RemovedOnDrop(folder.clone());
    let dll = folder.join("GameInputRedist.dll");
    std::fs::copy(RUNTIME, &dll).unwrap();
    assert_eq!(installation::check(&dll).unwrap(), dll);

    let writing = OpenOptions::new().write(true).open(&dll).unwrap();
    assert!(installation::check(&dll).is_err());
    drop(writing);
    std::fs::remove_file(&dll).unwrap();
    assert!(installation::check(&dll).unwrap_err().contains("isn't installed"));
}

// The loader picks a runtime once a process, and a loaded DLL can't be deleted,
// so a copy of this test's exe, with a copy of the runtime beside it, runs this
// test again.
#[test]
fn a_runtime_beside_the_exe_of_the_same_version_is_loaded() {
    const IN_THE_COPY: &str = "KGAMES_GAME_INPUT_TEST_IN_THE_COPY";
    if std::env::var_os(IN_THE_COPY).is_some() {
        let (_game_input, runtime) = game_input::create().unwrap();
        println!("Loaded {}", runtime.path.display());
        return;
    }

    let exe = std::env::current_exe().unwrap();
    let folder = exe.with_file_name(format!("SideloadedRuntime{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let _removed = RemovedOnDrop(folder.clone());
    let copy = folder.join(exe.file_name().unwrap());
    std::fs::copy(&exe, &copy).unwrap();
    let beside = folder.join("GameInputRedist.dll");
    std::fs::copy(RUNTIME, &beside).unwrap();

    let output = Command::new(&copy)
        .args(["--exact", "a_runtime_beside_the_exe_of_the_same_version_is_loaded", "--nocapture"])
        .env(IN_THE_COPY, "1")
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{printed}{}", String::from_utf8_lossy(&output.stderr));
    let loaded = printed.lines().find_map(|line| line.strip_prefix("Loaded ")).expect(&printed);
    assert!(modules::same(Path::new(loaded), &beside), "{loaded}");
}

// COM loads System32's copy to carry calls to GameInput's service, as the
// runtime connects to it on a thread of its own. The runtime reports devices
// after that, so this waits for the first one.
#[test]
fn one_copy_of_the_runtime_runs() {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    unsafe extern "system" fn reported(
        _: GameInputCallbackToken,
        _: *mut c_void,
        _: GameInputDeviceEvent,
        _: windows_core::Ref<IGameInputDevice>,
    ) {
        REPORTED.store(true, Ordering::Release);
    }

    let (game_input, _runtime) = game_input::create().unwrap();
    let kinds = GameInputKindGamepad | GameInputKindKeyboard | GameInputKindMouse;
    let mut token = GameInputCallbackToken::default();
    unsafe { game_input.RegisterDeviceCallback(None::<&IGameInputDevice>, kinds, None, Some(reported), Some(&mut token)) }
        .ok()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !REPORTED.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "GameInput reported no keyboard, mouse or gamepad");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(unsafe { game_input.UnregisterCallback(token) });

    let loaded = modules::named("GameInputRedist.dll");
    assert_eq!(loaded.len(), 1, "{loaded:?}");
    assert!(modules::same(&loaded[0], Path::new(RUNTIME)), "{loaded:?}");
}

#[test]
fn threads_can_create_and_release_game_input_at_once() {
    for _ in 0..20 {
        let barrier = Arc::new(Barrier::new(2));
        let threads: Vec<_> = (0..2)
            .map(|index| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    // The second thread creates while the first releases.
                    if index == 1 {
                        std::thread::sleep(Duration::from_micros(200));
                    }
                    drop(game_input::create().unwrap());
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
    }
}

#[test]
fn without_4_1_327_it_says_how_to_install_it() {
    assert_eq!(INSTALL_COMMAND, USERS_COMMAND);

    let runtime = Path::new(RUNTIME);
    let message = installation::not_installed_message(runtime);
    assert!(message.contains("GameInput 4.1.327 isn't installed") && message.contains(USERS_COMMAND), "{message}");

    // GameInputRedist.msi doesn't replace a newer version, but does an older
    // one.
    let message = installation::wrong_version_message(runtime, Some([4, 2, 0, 0]));
    assert!(message.contains("is GameInput 4.2.0.0") && message.contains("uninstall Microsoft GameInput first"), "{message}");
    assert!(message.contains(USERS_COMMAND), "{message}");

    let message = installation::wrong_version_message(runtime, Some([4, 0, 306, 0]));
    assert!(message.contains("is GameInput 4.0.306.0") && !message.contains("uninstall"), "{message}");
    assert!(message.contains(USERS_COMMAND), "{message}");
}

#[test]
fn the_package_is_the_runtimes_version() {
    let version = VERSION[..3].iter().map(|part| part.to_string()).collect::<Vec<_>>().join(".");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Library/gameinput-bindings-raw");
    for file in ["README.md", "GameInput-LICENSE.txt", "src/lib.rs"] {
        let text = std::fs::read_to_string(folder.join(file)).unwrap();
        assert!(text.contains(&format!("Microsoft.GameInput {version}")), "{file} doesn't name Microsoft.GameInput {version}");
    }
}

struct RemovedOnDrop(PathBuf);

impl Drop for RemovedOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
