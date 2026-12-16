// Tests the program's window before its first frame, where it keeps
// Windows' cursor, and the cursor's mode. The window is made hidden and
// never shown, so nothing opens on a display, and nothing takes focus.

use gui_2::{CursorMode, Window};
use windows_api_raw::*;

// Until its first frame is presented, a window shows what it paints with GDI,
// which is white wherever Windows asks it to: printed into a bitmap, as
// WM_PRINT and PrintWindow ask, its client area is white.
#[test]
fn a_window_shows_white_before_its_first_frame() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let window = Window::create("Background", monitor, true).unwrap();
        let (width, height) = window.client_size();
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        // A new bitmap is black, so only what the window paints is white.
        let bitmap = CreateCompatibleBitmap(screen, width as i32, height as i32);
        let previous = SelectObject(memory, HGDIOBJ(bitmap.0));
        let flags = (PRF_CLIENT | PRF_ERASEBKGND) as isize;
        SendMessageW(window.hwnd(), WM_PRINT as u32, WPARAM(memory.0 as usize), LPARAM(flags));
        let points = [(0, 0), (width / 2, height / 2), (width - 1, height - 1)];
        let pixels: Vec<u32> = points.iter().map(|&(x, y)| GetPixel(memory, x as i32, y as i32).0).collect();
        SelectObject(memory, previous);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        assert_eq!(pixels, vec![0x00FF_FFFF; points.len()], "the client area at {points:?}, as 0x00BBGGRR");
    }
}

// Windows' cursor is kept in, and placed in, the client area on the screen,
// and a minimized window has none: its client area is off the screen
// then, where a cursor kept in it would be lost, and Windows can give a
// minimized window focus, as it does as one is restored. Minimized here by
// its style, as showing it would put it on the taskbar.
#[test]
fn a_minimized_window_keeps_no_cursor() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let window = Window::create("Cursor", monitor, true).unwrap();
        let (width, height) = window.client_size();
        let area = window.cursor_area().expect("the client area");
        assert_eq!((area.right - area.left, area.bottom - area.top), (width as i32, height as i32));
        let style = GetWindowLongPtrW(window.hwnd(), GWL_STYLE);
        SetWindowLongPtrW(window.hwnd(), GWL_STYLE, style | WS_MINIMIZE as isize);
        assert!(IsIconic(window.hwnd()).as_bool());
        assert!(window.cursor_area().is_none());
    }
}

// The window covers its display, and its client area must be the whole
// display, where it is too, not only its size: one that's moved, or whose
// displays were arranged anew under it, says so. Moved here while hidden,
// without activating it.
#[test]
fn a_window_moved_off_its_display_says_so() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let window = Window::create("Moved", monitor, true).unwrap();
        let about_the_client_area = |problems: &[String]| problems.iter().any(|problem| problem.starts_with("The window's client area"));
        assert!(!about_the_client_area(&window.setup_problems()), "{:?}", window.setup_problems());
        let area = window.cursor_area().unwrap();
        let flags = (SWP_NOSIZE | SWP_NOACTIVATE) as u32;
        assert!(SetWindowPos(window.hwnd(), None, area.left + 10, area.top, 0, 0, flags).as_bool());
        assert!(about_the_client_area(&window.setup_problems()), "{:?}", window.setup_problems());
    }
}

// A window without focus, like this hidden one, doesn't keep Windows'
// cursor, so switching the cursor's mode only changes how it keeps it next:
// it says the mode that the next frame starts in, and finds nothing of where
// Windows' cursor goes, which it follows only while it keeps it.
#[test]
fn a_window_without_focus_switches_the_cursor_s_mode_without_keeping_it() {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32) };
    let mut window = Window::create("Mode", monitor, true).unwrap();
    assert_eq!(window.cursor_mode(), CursorMode::GameInput);
    window.set_cursor_mode(CursorMode::Windows);
    window.check_focus();
    assert_eq!((window.cursor_mode(), window.keeps_cursor()), (CursorMode::Windows, false));
    assert_eq!(window.take_cursor_moves(), []);
    window.set_cursor_mode(CursorMode::GameInput);
    assert_eq!(window.cursor_mode(), CursorMode::GameInput);
}

// NVIDIA's PC Latency Stats posts its ping to the foreground window as a
// registered message, which the window hands on, once, to the frame that
// reads its input next (see application/reflex.rs), and only once it knows
// the message: one that `pump` took, or one that came since, which it takes
// from the queue on its own, and leaves the other messages there.
#[test]
fn a_window_hands_on_pc_latency_stats_ping() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let mut window = Window::create("Ping", monitor, false).unwrap();
        let ping = RegisterWindowMessageW(windows_core::w!("PC_Latency_Stats_Ping"));
        assert_ne!(ping, 0);
        let hwnd = window.hwnd();
        let post = || assert!(PostMessageW(Some(hwnd), ping, WPARAM(0), LPARAM(0)).as_bool());

        post();
        window.pump();
        assert!(!window.take_ping());

        window.set_ping_message(ping);
        window.pump();
        assert!(!window.take_ping());
        post();
        post();
        window.pump();
        assert!(window.take_ping());
        assert!(!window.take_ping());

        let other = RegisterWindowMessageW(windows_core::w!("KGamesWindowTestOther"));
        assert_ne!(other, 0);
        window.pump();
        post();
        assert!(PostMessageW(Some(hwnd), other, WPARAM(0), LPARAM(0)).as_bool());
        post();
        assert!(window.take_ping());
        assert!(!window.take_ping());
        let mut message = MSG::default();
        assert!(PeekMessageW(&mut message, Some(hwnd), other, other, PM_REMOVE as u32).as_bool());
        window.pump();
        assert!(!window.take_ping());
    }
}
