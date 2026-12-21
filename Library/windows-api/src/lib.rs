// Additions to the Windows API bindings, which go in
// Library/windows-bindings-raw.

use core::ffi::c_void;

use windows_core::{GUID, HRESULT, Interface};

// Win32 functions report failure with a null handle and set the thread's last error.
pub fn check_handle(handle: *mut core::ffi::c_void) -> windows_core::Result<()> {
    if handle.is_null() {
        Err(windows_core::Error::from_thread())
    } else {
        Ok(())
    }
}

// Calls a function that creates a COM object, like D3D12CreateDevice, with the
// interface's IID and a place for the object.
pub unsafe fn create<T: Interface>(
    function: impl FnOnce(*const GUID, *mut *mut c_void) -> HRESULT,
) -> windows_core::Result<T> {
    // E_POINTER.
    const NO_OBJECT: HRESULT = HRESULT(0x80004003_u32 as i32);
    let mut object = core::ptr::null_mut();
    function(&T::IID, &mut object).ok()?;
    if object.is_null() {
        return Err(NO_OBJECT.into());
    }
    // The function gave the object with a reference that's now T's.
    Ok(unsafe { T::from_raw(object) })
}
