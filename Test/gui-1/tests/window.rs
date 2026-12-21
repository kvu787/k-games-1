// The windows are made hidden and never shown, so nothing opens on a display
// or takes focus.

use gui_1::{Cursor, CursorMode, Theme, ThemeKind, Window};
use windows_bindings_raw::*;

// Until its first frame, a window shows what it paints with GDI, or white.
#[test]
fn a_window_shows_its_themes_background_before_its_first_frame() {
    for kind in [ThemeKind::Light, ThemeKind::Dark] {
        let background = Theme::new(kind).background;
        let [r, g, b, _] = background.to_bytes();
        let expected = r as u32 | (g as u32) << 8 | (b as u32) << 16;
        unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
            let window = Window::create("Background", monitor, background, true).unwrap();
            let (width, height) = window.client_size();
            let screen = GetDC(std::ptr::null_mut());
            let memory = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, width as i32, height as i32);
            let previous = SelectObject(memory, bitmap as HGDIOBJ);
            let flags = (PRF_CLIENT | PRF_ERASEBKGND) as isize;
            SendMessageW(window.hwnd(), WM_PRINT as u32, memory as WPARAM, flags);
            let points = [(0, 0), (width / 2, height / 2), (width - 1, height - 1)];
            let pixels: Vec<u32> = points.iter().map(|&(x, y)| GetPixel(memory, x as i32, y as i32)).collect();
            SelectObject(memory, previous);
            let _ = DeleteObject(bitmap as HGDIOBJ);
            let _ = DeleteDC(memory);
            ReleaseDC(std::ptr::null_mut(), screen);
            assert_eq!(pixels, vec![expected; points.len()], "{kind:?}: the client area at {points:?}, as 0x00BBGGRR");
        }
    }
}

// Windows can give a minimized window focus. Minimized by its style, as
// showing it would put it on the taskbar.
#[test]
fn a_minimized_window_keeps_no_cursor() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let window = Window::create("Cursor", monitor, Theme::light().background, true).unwrap();
        let (width, height) = window.client_size();
        let area = window.cursor_area().expect("the client area");
        assert_eq!((area.right - area.left, area.bottom - area.top), (width as i32, height as i32));
        let style = GetWindowLongPtrW(window.hwnd(), GWL_STYLE);
        SetWindowLongPtrW(window.hwnd(), GWL_STYLE, style | WS_MINIMIZE as isize);
        assert!(IsIconic(window.hwnd()).as_bool());
        assert!(window.cursor_area().is_none());
    }
}

#[test]
fn a_window_moved_off_its_display_says_so() {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32);
        let window = Window::create("Moved", monitor, Theme::light().background, true).unwrap();
        let about_the_client_area = |problems: &[String]| problems.iter().any(|problem| problem.starts_with("The window's client area"));
        assert!(!about_the_client_area(&window.setup_problems()), "{:?}", window.setup_problems());
        let area = window.cursor_area().unwrap();
        let flags = (SWP_NOSIZE | SWP_NOACTIVATE) as u32;
        assert!(SetWindowPos(window.hwnd(), std::ptr::null_mut(), area.left + 10, area.top, 0, 0, flags).as_bool());
        assert!(about_the_client_area(&window.setup_problems()), "{:?}", window.setup_problems());
    }
}

#[test]
fn a_window_without_focus_switches_the_cursor_s_mode_without_keeping_it() {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY as u32) };
    let mut window = Window::create("Mode", monitor, Theme::light().background, true).unwrap();
    assert_eq!(window.cursor_mode(), CursorMode::GameInput);
    window.set_cursor_mode(CursorMode::Windows);
    window.set_pointer_shape(Cursor::Text);
    window.check_focus();
    assert_eq!((window.cursor_mode(), window.keeps_cursor()), (CursorMode::Windows, false));
    assert_eq!(window.take_cursor_moves(), []);
    window.set_cursor_mode(CursorMode::GameInput);
    assert_eq!(window.cursor_mode(), CursorMode::GameInput);
}
