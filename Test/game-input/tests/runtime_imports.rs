// The loader loads the runtime with LoadLibraryW, and the runtime imports
// HID.DLL, which isn't a known DLL, so Windows takes a hid.dll beside the exe
// over System32's: here, one that isn't a DLL at all.
//
// This is the only test in its binary, so that nothing loads the runtime before
// the file beside the exe is there.

#[allow(dead_code)]
mod modules;

use std::path::PathBuf;

#[test]
fn the_runtimes_imports_are_looked_for_beside_the_exe_first() {
    let beside = std::env::current_exe().unwrap().with_file_name("hid.dll");
    std::fs::write(&beside, b"Not a DLL").unwrap();
    let _removed = RemovedOnDrop(beside);
    assert_eq!(modules::named("hid.dll"), Vec::<PathBuf>::new());

    // ERROR_BAD_EXE_FORMAT, as an HRESULT.
    let error = game_input::create().err().unwrap();
    assert!(error.contains("0x800700C1"), "{error}");
    assert_eq!(modules::named("hid.dll"), Vec::<PathBuf>::new());
}

struct RemovedOnDrop(PathBuf);

impl Drop for RemovedOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
