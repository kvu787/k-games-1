// The program's window: borderless, over the whole display.
//
// 1. A window class says how every window of the class behaves: its window
//    procedure, which handles its messages, its cursor, and its background.
// 2. The window is one of the class, with no border or title bar, over the
//    whole display.
// 3. The main loop hands the window the messages that Windows sends it,
//    with handle_messages, before every frame.

use windows_bindings_raw::*;
use windows_core::{Error, PCWSTR, Result, w};

// RunInBackground finds programs' windows by this class.
const CLASS: PCWSTR = w!("MainWindow");

const TITLE: PCWSTR = w!("GuiPrototype");

// Opens the window over the area, and shows it. Without `activate`, it opens
// beneath the other windows, without taking focus.
pub fn create(area: RECT, activate: bool) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_procedure),
            hInstance: instance,
            // Without one, the cursor keeps whatever shape it had when it
            // came over the window, like a resize arrow.
            hCursor: LoadCursorW(None, IDC_ARROW),
            // What the window shows until the first frame is presented:
            // Windows fills it with this brush, as DefWindowProcW handles
            // WM_ERASEBKGND. Stock objects belong to Windows, so they're
            // never deleted.
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class).0 == 0 {
            return Err(Error::from_thread());
        }

        // WS_POPUP: no border or title bar. WS_EX_APPWINDOW: a button on
        // the taskbar. WS_EX_NOACTIVATE: clicks on it never give it focus.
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
            None,
            None,
            Some(instance),
            None,
        );
        if window.0.is_null() {
            return Err(Error::from_thread());
        }

        if activate {
            let _ = ShowWindow(window, SW_SHOW);
        } else {
            // Shown without taking focus, beneath the other windows, where it
            // never covers them.
            let _ = ShowWindow(window, SW_SHOWNA);
            let flags = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32;
            let _ = SetWindowPos(window, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
        }
        Ok(window)
    }
}

// Hands the window procedure every message that's waiting, without waiting
// for more, so the main loop goes on to draw the next frame. False once the
// window is destroyed, which ends the main loop.
pub fn handle_messages() -> bool {
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE as u32).as_bool() {
            if message.message == WM_QUIT as u32 {
                return false;
            }
            DispatchMessageW(&message);
        }
    }
    true
}

// Handles each message that Windows sends the window. DefWindowProcW does
// what windows do by default, like closing the window, which destroys it, on
// WM_CLOSE: from Alt+F4, the taskbar button's Close window, or
// RunInBackground.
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
            return LRESULT(0);
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}
