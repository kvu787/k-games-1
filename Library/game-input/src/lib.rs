// Starts GameInput, once it has checked that the runtime that KGames needs is
// installed.

pub mod installation;

use core::ffi::c_void;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::{Mutex, Once, PoisonError};

use gameinput_bindings_raw::{GameInputCreate, IGameInput};
use windows_bindings_raw::*;
use windows_core::{Error, Interface, PCWSTR, PWSTR};

// The runtime that GameInput.lib's loader loaded.
pub struct Runtime {
    pub path: PathBuf,
    pub version: [u16; 4],
}

// GameInput.lib's loader takes the runtime with the newest file version of
// Windows' GameInput.dll, the installed GameInputRedist.dll in System32, and a
// GameInputRedist.dll beside the exe, which wins a tie. So nothing in the repo
// may put one there.
//
// The loader's globals aren't guarded, so one thread at a time calls it.
// GameInput 4.0.306's runtime crashed when one thread released the last
// IGameInput while another created one, and 4.1.327's hasn't been checked, so
// the first one is never released. It's forgotten rather than kept in a static,
// which would need it to be Send and Sync.
pub fn create() -> core::result::Result<(IGameInput, Runtime), String> {
    static KEPT: Once = Once::new();
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    installation::installed_runtime()?;
    let game_input: IGameInput = {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        GameInputCreate().map_err(|error| format!("Couldn't start GameInput: {} ({})", error.message(), error.code()))?
    };
    KEPT.call_once(|| std::mem::forget(game_input.clone()));
    let runtime = runtime_of(&game_input)?;
    Ok((game_input, runtime))
}

// The DLL that holds the object's vtable, which is the first thing in a COM
// object.
fn runtime_of(object: &impl Interface) -> core::result::Result<Runtime, String> {
    let path = unsafe {
        let vtable = *(object.as_raw() as *const *const c_void);
        let mut module: HMODULE = core::ptr::null_mut();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        GetModuleHandleExW(flags as u32, PCWSTR(vtable as *const u16), &mut module)
            .ok()
            .map_err(|error| format!("Couldn't find GameInput's runtime: {} ({})", error.message(), error.code()))?;
        let mut name = vec![0u16; 32768];
        let length = GetModuleFileNameW(module, PWSTR(name.as_mut_ptr()), name.len() as u32) as usize;
        if length == 0 || length == name.len() {
            let error = Error::from_thread();
            return Err(format!("Couldn't find GameInput's runtime: {} ({})", error.message(), error.code()));
        }
        PathBuf::from(OsString::from_wide(&name[..length]))
    };
    let bytes = std::fs::read(&path).map_err(|error| format!("Couldn't read {}: {error}", path.display()))?;
    let version = installation::version_in(&bytes).ok_or_else(|| format!("{} has no version", path.display()))?;
    Ok(Runtime { path, version })
}
