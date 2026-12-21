use std::ptr::null_mut;

use windows_bindings_raw::*;
use windows_core::{Error, PCWSTR, Result, w};

// RunInBackground finds programs' windows by this class.
const CLASS: PCWSTR = w!("MainWindow");

const TITLE: PCWSTR = w!("GuiPrototype");

// Without `activate`, the window opens beneath the others, without taking
// focus.
pub fn create(area: RECT, activate: bool) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null());
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            // Without one, the cursor keeps the shape it had when it came over
            // the window.
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // Shown until the first frame is presented. Stock objects are never
            // deleted.
            hbrBackground: GetStockObject(WHITE_BRUSH) as HBRUSH,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(Error::from_thread());
        }

        // WS_EX_APPWINDOW gives it a taskbar button. With WS_EX_NOACTIVATE,
        // clicks on it never give it focus.
        let mut extended_style = WS_EX_APPWINDOW as u32;
        if !activate {
            extended_style |= WS_EX_NOACTIVATE as u32;
        }
        let window = CreateWindowExW(
            extended_style,
            CLASS,
            TITLE,
            WS_POPUP,
            area.left,
            area.top,
            area.right - area.left,
            area.bottom - area.top,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if window.is_null() {
            return Err(Error::from_thread());
        }

        if activate {
            let _ = ShowWindow(window, SW_SHOW);
        } else {
            let _ = ShowWindow(window, SW_SHOWNA);
            let flags = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32;
            let _ = SetWindowPos(window, HWND_BOTTOM, 0, 0, 0, 0, flags);
        }
        Ok(window)
    }
}

// Handles the messages that are waiting. False once the window is destroyed.
pub fn handle_messages() -> bool {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE as u32).as_bool() {
            if message.message == WM_QUIT as u32 {
                return false;
            }
            DispatchMessageW(&message);
        }
    }
    true
}

// DefWindowProcW destroys the window on WM_CLOSE.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_DESTROY as u32 {
            // Posts WM_QUIT, which ends the main loop.
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}
