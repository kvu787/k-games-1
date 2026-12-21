// A program's Win32 window. Its input comes from GameInput, and not from its
// messages.
//
// - The main loop checks its focus on every pass, instead of from Windows'
//   focus messages, which a window can get without being the foreground window.
// - Until its first frame is presented, it fills itself with the theme's
//   background with GDI, as a window that paints nothing shows white. GDI shows
//   only until the first present of a flip-model swap chain.

use std::cell::Cell;
use std::ptr::{NonNull, null, null_mut};

use windows_bindings_raw::*;
use windows_core::{Error, PCWSTR, Result, w};

use crate::core::interaction::Cursor;
use crate::design::tokens::SCALE;
use crate::drawing::geometry::{Color, Point};
use crate::platform::clock;
use crate::platform::cursor::{CursorAction, CursorFacts, CursorKeeper, CursorMode};

// RunInBackground finds programs' windows by this class.
const CLASS: PCWSTR = w!("MainWindow");

// The supported display, in the screen's pixels, and its scale, 150%.
pub const DISPLAY_WIDTH: i32 = 3840;
pub const DISPLAY_HEIGHT: i32 = 2160;
pub const DISPLAY_DPI: u32 = 144;

// At a time on the counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusChange {
    pub time: i64,
    pub gained: bool,
}

// Where Windows' cursor went, in the client area, at a time on the counter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorMove {
    pub time: i64,
    pub at: Point,
}

// What the window procedure shares with the window, by GWLP_USERDATA.
//
// The window procedure runs inside Windows calls that the window's methods and
// itself make. So both only ever hold `&Shared`, and change it through its
// cells: a `&mut Shared` would alias the other's reference, which is undefined
// behavior.
struct Shared {
    focus_changes: Cell<Vec<FocusChange>>,
    focused: Cell<bool>,
    close_requested: Cell<bool>,
    setup_changed: Cell<bool>,
    // Whether a click on the window activated it since the last check of its
    // focus.
    clicked: Cell<bool>,
    cursor_hidden: Cell<bool>,
    // While it isn't hidden.
    cursor_shape: Cell<HCURSOR>,
    arrow: HCURSOR,
    // Until the first frame is presented.
    background: COLORREF,
}

impl Shared {
    fn focus_changed(&self, gained: bool) {
        let time = clock::now();
        self.focused.set(gained);
        let mut changes = self.focus_changes.take();
        changes.push(FocusChange { time, gained });
        self.focus_changes.set(changes);
    }
}

pub struct Window {
    hwnd: HWND,
    // From Box::into_raw, not a Box, which claims its contents as uniquely as
    // a `&mut` does: writing through it, or moving the Window, would
    // invalidate GWLP_USERDATA's copy.
    shared: NonNull<Shared>,
    cursor: CursorKeeper,
    // Since the last frame read its input, in the client area's pixels.
    pointer_placed: Option<POINT>,
    // Since the last frame read its input.
    cursor_moves: Vec<CursorMove>,
    // By Cursor::ALL.
    shapes: [HCURSOR; Cursor::ALL.len()],
    pointer_shape: HCURSOR,
}

impl Window {
    // `mice` is whether the program's frames read GameInput's mice.
    pub fn create(title: &str, monitor: HMONITOR, background: Color, mice: bool) -> Result<Window> {
        unsafe {
            prepare_process();
            register_class()?;
            let area = monitor_info(monitor).rcMonitor;
            let title = wide(title);
            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW as u32,
                CLASS,
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                area.left,
                area.top,
                area.right - area.left,
                area.bottom - area.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(PCWSTR::null()),
                null_mut(),
            );
            if hwnd.is_null() {
                return Err(Error::from_thread());
            }
            Ok(Window::wrap(hwnd, background, mice))
        }
    }

    unsafe fn wrap(hwnd: HWND, background: Color, mice: bool) -> Window {
        unsafe {
            let shapes = Cursor::ALL.map(|cursor| LoadCursorW(null_mut(), windows_cursor(cursor)));
            let arrow = shapes[Cursor::Arrow as usize];
            let shared = Box::new(Shared {
                focus_changes: Cell::new(Vec::new()),
                focused: Cell::new(false),
                close_requested: Cell::new(false),
                setup_changed: Cell::new(true),
                clicked: Cell::new(false),
                cursor_hidden: Cell::new(false),
                cursor_shape: Cell::new(arrow),
                arrow,
                background: colorref(background),
            });
            let shared = Box::into_non_null(shared);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, shared.as_ptr() as isize);
            Window {
                hwnd,
                shared,
                cursor: CursorKeeper::new(mice),
                pointer_placed: None,
                cursor_moves: Vec::new(),
                shapes,
                pointer_shape: arrow,
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    fn shared(&self) -> &Shared {
        // Freed only by Drop.
        unsafe { self.shared.as_ref() }
    }

    // Paints the background at once, instead of when the loop next handles
    // messages.
    pub fn show(&mut self, activate: bool) {
        unsafe {
            if activate {
                set_power_throttling(false);
                let _ = ShowWindow(self.hwnd, SW_SHOW);
            } else {
                // Beneath the other windows, where it never covers theirs or
                // takes their pointer, and where a click never activates it.
                set_power_throttling(true);
                let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE as isize);
                let _ = ShowWindow(self.hwnd, SW_SHOWNA);
                let flags = (SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32;
                let _ = SetWindowPos(self.hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            }
            let _ = UpdateWindow(self.hwnd);
        }
    }

    // False once the window should close.
    pub fn pump(&mut self) -> bool {
        unsafe {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE as u32).as_bool() {
                if message.message == WM_QUIT as u32 {
                    return false;
                }
                // No TranslateMessage, as typed text comes from GameInput's
                // keys.
                DispatchMessageW(&message);
            }
        }
        !self.shared().close_requested.get()
    }

    pub fn wait(&self) {
        unsafe {
            let _ = WaitMessage();
        }
    }

    // Since the last call, oldest first.
    pub fn take_focus_changes(&mut self) -> Vec<FocusChange> {
        self.shared().focus_changes.take()
    }

    // Where the pointer was placed since the last call, if it was, in logical
    // pixels.
    pub fn take_pointer_placed(&mut self) -> Option<Point> {
        self.pointer_placed.take().map(logical)
    }

    // In the client area's logical pixels.
    pub fn set_pointer(&mut self, at: Point) {
        self.cursor.set_pointer(POINT {
            x: (at.x * SCALE).floor() as i32,
            y: (at.y * SCALE).floor() as i32,
        });
    }

    // Runs on every pass of the main loop, even without a focus change, as
    // something else may have changed the cursor's confinement. A click that
    // didn't give the window focus by this check counts for nothing after it.
    pub fn check_focus(&mut self) {
        unsafe {
            let focused = GetForegroundWindow() == self.hwnd && !IsIconic(self.hwnd).as_bool();
            let shared = self.shared();
            let clicked = shared.clicked.replace(false);
            if focused != shared.focused.get() {
                shared.focus_changed(focused);
            }
            if focused || self.cursor.keeps() {
                let facts = CursorFacts {
                    focused,
                    button_held: focused && !self.cursor.keeps() && mouse_button_held(),
                    clicked,
                    ..cursor_facts(self.hwnd)
                };
                let actions = self.cursor.update(facts);
                self.carry_out(&actions);
            }
        }
        self.follow_cursor();
    }

    // Windows can't say where the cursor is for a moment as the desktop
    // changes, as when the machine locks.
    fn follow_cursor(&mut self) {
        if !self.cursor.follows() {
            return;
        }
        let Some(area) = self.cursor_area() else {
            return;
        };
        let mut cursor = POINT::default();
        if !unsafe { GetCursorPos(&mut cursor) }.as_bool() {
            return;
        }
        if let Some(at) = self.cursor.follow(cursor, area) {
            self.cursor_moves.push(CursorMove {
                time: clock::now(),
                at: logical(at),
            });
        }
    }

    fn carry_out(&mut self, actions: &[CursorAction]) {
        let mut shown = false;
        for action in actions {
            let shared = self.shared();
            unsafe {
                match *action {
                    CursorAction::Confine(area) => {
                        let _ = ClipCursor(&area);
                    }
                    CursorAction::Release => {
                        let _ = ClipCursor(null());
                    }
                    // At once, as Windows asks for its shape only as it moves.
                    CursorAction::Hide => {
                        shared.cursor_hidden.set(true);
                        SetCursor(null_mut());
                    }
                    CursorAction::Show => {
                        shared.cursor_hidden.set(false);
                        shown = true;
                    }
                    CursorAction::Place(at) => {
                        let _ = SetCursorPos(at.x, at.y);
                    }
                    CursorAction::PlacePointer(at) => self.pointer_placed = Some(at),
                }
            }
        }
        self.update_shape(shown);
    }

    // Windows asks for the shape with WM_SETCURSOR only as the cursor moves,
    // so this sets it at once as it changes, or as the cursor is `shown`
    // again.
    fn update_shape(&mut self, shown: bool) {
        let keeps = self.cursor.keeps();
        let shape = if self.cursor.follows() { self.pointer_shape } else { self.shared().arrow };
        let shared = self.shared();
        let changed = shared.cursor_shape.replace(shape) != shape;
        if (changed || shown) && keeps && !shared.cursor_hidden.get() {
            unsafe {
                SetCursor(shape);
            }
        }
    }

    pub fn cursor_mode(&self) -> CursorMode {
        self.cursor.mode()
    }

    // Goes after set_pointer, as Windows' cursor shows where the pointer is.
    pub fn set_cursor_mode(&mut self, mode: CursorMode) {
        if mode == self.cursor.mode() {
            return;
        }
        let actions = self.cursor.set_mode(mode, unsafe { cursor_facts(self.hwnd) });
        self.carry_out(&actions);
    }

    // Windows' cursor takes the shape in Windows' cursor mode.
    pub fn set_pointer_shape(&mut self, cursor: Cursor) {
        self.pointer_shape = self.shapes[cursor as usize];
        self.update_shape(false);
    }

    // Since the last call, oldest first.
    pub fn take_cursor_moves(&mut self) -> Vec<CursorMove> {
        std::mem::take(&mut self.cursor_moves)
    }

    pub fn keeps_cursor(&self) -> bool {
        self.cursor.keeps()
    }

    // The client area, in the screen's pixels. None while the window is
    // minimized, when it's off the screen.
    pub fn cursor_area(&self) -> Option<RECT> {
        unsafe { cursor_area(self.hwnd) }
    }

    pub fn focused(&self) -> bool {
        self.shared().focused.get()
    }

    pub fn minimized(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    // With WM_CLOSE, like by the taskbar's Close.
    pub fn close_requested(&self) -> bool {
        self.shared().close_requested.get()
    }

    pub fn client_size(&self) -> (u32, u32) {
        let mut rect = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rect);
        }
        ((rect.right - rect.left).max(0) as u32, (rect.bottom - rect.top).max(0) as u32)
    }

    pub fn monitor(&self) -> HMONITOR {
        unsafe { MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST as u32) }
    }

    pub fn set_title(&self, title: &str) {
        let title = wide(title);
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(title.as_ptr()));
        }
    }

    // Since the last call.
    pub fn take_setup_changed(&mut self) -> bool {
        self.shared().setup_changed.replace(false)
    }

    // The client area must also be where the display is, as a window can be
    // moved, or the displays arranged anew under it.
    pub fn setup_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        unsafe {
            let info = monitor_info(self.monitor());
            let monitor = info.rcMonitor;
            let (width, height) = (monitor.right - monitor.left, monitor.bottom - monitor.top);
            if (width, height) != (DISPLAY_WIDTH, DISPLAY_HEIGHT) {
                problems.push(format!("The display is {width} × {height} pixels. It must be {DISPLAY_WIDTH} × {DISPLAY_HEIGHT}."));
            }
            let dpi = GetDpiForWindow(self.hwnd);
            if dpi != DISPLAY_DPI {
                let percent = |dpi: u32| dpi * 100 / USER_DEFAULT_SCREEN_DPI as u32;
                problems.push(format!("The display's scale is {}%. It must be {}%.", percent(dpi), percent(DISPLAY_DPI)));
            }
            let area = cursor_area(self.hwnd).unwrap_or_default();
            if area != monitor {
                problems.push(format!(
                    "The window's client area is {} × {} at ({}, {}). It must be the whole display, {width} × {height} at ({}, {}).",
                    area.right - area.left,
                    area.bottom - area.top,
                    area.left,
                    area.top,
                    monitor.left,
                    monitor.top
                ));
            }
        }
        problems
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            // Before the window goes, while the cursor can still be put where
            // the pointer was.
            let actions = self.cursor.let_go(cursor_facts(self.hwnd));
            self.carry_out(&actions);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            // Nothing can read it now, as the window is gone.
            drop(Box::from_raw(self.shared.as_ptr()));
        }
    }
}

fn logical(at: POINT) -> Point {
    Point::new(at.x as f32 / SCALE, at.y as f32 / SCALE)
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) unsafe fn monitor_info(monitor: HMONITOR) -> MONITORINFO {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(monitor, &mut info);
        info
    }
}

// Per-monitor DPI awareness, so that Windows never scales the window.
unsafe fn prepare_process() {
    static PREPARED: std::sync::Once = std::sync::Once::new();
    PREPARED.call_once(|| unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

// Whether Windows may run the process at efficient clocks, on efficiency cores,
// as it otherwise decides by whether its window is in the background.
unsafe fn set_power_throttling(throttle: bool) {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION as u32,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED as u32,
        StateMask: if throttle { PROCESS_POWER_THROTTLING_EXECUTION_SPEED as u32 } else { 0 },
    };
    unsafe {
        let _ = SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &state as *const PROCESS_POWER_THROTTLING_STATE as *mut core::ffi::c_void,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

unsafe fn register_class() -> Result<()> {
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_procedure),
            hInstance: GetModuleHandleW(PCWSTR::null()),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // ERROR_CLASS_ALREADY_EXISTS: a second window of the class.
        if RegisterClassExW(&class) == 0 {
            let error = Error::from_thread();
            if error.code().0 as u32 != 0x8007_0582 {
                return Err(error);
            }
        }
        Ok(())
    }
}

// GDI has red in the low byte.
fn colorref(color: Color) -> COLORREF {
    let [r, g, b, _] = color.to_bytes();
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

unsafe fn fill(hdc: HDC, rect: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(hdc, color);
        FillRect(hdc, rect, GetStockObject(DC_BRUSH) as HBRUSH);
    }
}

// Windows can give a minimized window focus, as it does just before one is
// restored.
unsafe fn cursor_area(hwnd: HWND) -> Option<RECT> {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let mut origin = POINT::default();
        let _ = ClientToScreen(hwnd, &mut origin);
        Some(RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + client.right,
            bottom: origin.y + client.bottom,
        })
    }
}

// All but the focus and the buttons.
unsafe fn cursor_facts(hwnd: HWND) -> CursorFacts {
    unsafe {
        let mut clip = RECT::default();
        let _ = GetClipCursor(&mut clip);
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let (left, top) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        CursorFacts {
            focused: false,
            area: cursor_area(hwnd),
            button_held: false,
            clicked: false,
            cursor,
            clip,
            screens: RECT {
                left,
                top,
                right: left + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                bottom: top + GetSystemMetrics(SM_CYVIRTUALSCREEN),
            },
        }
    }
}

fn windows_cursor(cursor: Cursor) -> PCWSTR {
    match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Text => IDC_IBEAM,
        Cursor::Hand => IDC_HAND,
        Cursor::Move => IDC_SIZEALL,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeDiagonal => IDC_SIZENWSE,
        Cursor::ResizeAntidiagonal => IDC_SIZENESW,
        Cursor::Crosshair => IDC_CROSS,
        Cursor::NotAllowed => IDC_NO,
    }
}

// By Windows' account of the mouse, which, unlike GameInput's, has a click that
// was going on as the window got focus.
fn mouse_button_held() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        .into_iter()
        .any(|button| unsafe { GetAsyncKeyState(button) } < 0)
}

fn low_word(value: isize) -> i32 {
    (value & 0xFFFF) as u16 as i16 as i32
}

unsafe extern "system" fn window_procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let shared = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared;
        if shared.is_null() {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        // Shared, never unique: see Shared.
        let shared = &*shared;
        let message = message as i32;
        match message {
            // Windows' default handling would open the menu's keyboard mode for
            // Alt and F10, open the window's menu for Alt+Space, and close the
            // window for Alt+F4.
            WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SYSCHAR => 0,
            WM_SETCURSOR => {
                if low_word(lparam) == HTCLIENT {
                    let cursor = if shared.cursor_hidden.get() { null_mut() } else { shared.cursor_shape.get() };
                    SetCursor(cursor);
                    1
                } else {
                    DefWindowProcW(hwnd, message as u32, wparam, lparam)
                }
            }
            WM_SIZE => {
                shared.setup_changed.set(true);
                0
            }
            WM_MOVE | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                shared.setup_changed.set(true);
                DefWindowProcW(hwnd, message as u32, wparam, lparam)
            }
            WM_DPICHANGED => {
                // It ignores the size that Windows suggests.
                shared.setup_changed.set(true);
                0
            }
            // WM_PAINT fills what it paints itself. Windows also asks for this
            // in WM_PRINT, as PrintWindow sends it.
            WM_ERASEBKGND => {
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                fill(wparam as HDC, &client, shared.background);
                1
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut paint);
                fill(hdc, &paint.rcPaint, shared.background);
                let _ = EndPaint(hwnd, &paint);
                0
            }
            WM_CLOSE => {
                shared.close_requested.set(true);
                0
            }
            // A click on the window without focus.
            WM_MOUSEACTIVATE => {
                shared.clicked.set(true);
                DefWindowProcW(hwnd, message as u32, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, message as u32, wparam, lparam),
        }
    }
}
