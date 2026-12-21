// A program's Win32 window, borderless fullscreen on its display. Its input
// comes from GameInput, not from its messages.

use std::cell::Cell;
use std::ptr::{NonNull, null, null_mut};

use windows_bindings_raw::*;
use windows_core::{Error, PCWSTR, Result, w};

use crate::design::tokens::SCALE;
use crate::drawing::geometry::Point;
use crate::platform::clock;
use crate::platform::cursor::{CursorAction, CursorFacts, CursorKeeper, CursorMode};

// RunInBackground finds programs' windows by this class.
const CLASS: PCWSTR = w!("MainWindow");

// What the window shows until its first frame is presented, as 0x00BBGGRR.
const BACKGROUND: COLORREF = 0x00FF_FFFF;

// The one supported display, in the screen's pixels.
pub const DISPLAY_WIDTH: i32 = 3840;
pub const DISPLAY_HEIGHT: i32 = 2160;
pub const DISPLAY_DPI: u32 = 144;

// `time` is in the counter's ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusChange {
    pub time: i64,
    pub gained: bool,
}

// Where Windows' cursor went, in the client area, in Windows' cursor mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorMove {
    pub time: i64,
    pub at: Point,
}

// What the window procedure shares with the window, by GWLP_USERDATA. It runs
// inside the window's methods, and inside its own calls, so both only ever hold
// `&Shared`, and change it through its cells: a `&mut Shared` would alias the
// other's reference, which is undefined behavior.
struct Shared {
    focus_changes: Cell<Vec<FocusChange>>,
    focused: Cell<bool>,
    close_requested: Cell<bool>,
    setup_changed: Cell<bool>,
    // Whether a click activated the window since the last check of its focus.
    // Windows sends WM_MOUSEACTIVATE inside the PeekMessageW that activates the
    // window, so the check after it finds the focus that the click gave.
    clicked: Cell<bool>,
    cursor_hidden: Cell<bool>,
    arrow: HCURSOR,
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
    // From Box::into_raw, not a Box, which claims its contents as uniquely as a
    // `&mut` does, and would invalidate GWLP_USERDATA's copy.
    shared: NonNull<Shared>,
    cursor: CursorKeeper,
    // Where the window put the interface's pointer, in the client area's
    // pixels, as it started to keep Windows' cursor.
    pointer_placed: Option<POINT>,
    cursor_moves: Vec<CursorMove>,
    // The window message of PC Latency Stats' ping, or 0.
    ping_message: u32,
    pinged: bool,
}

impl Window {
    // `mice` is whether the frames read GameInput's mice.
    pub fn create(title: &str, monitor: HMONITOR, mice: bool) -> Result<Window> {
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
            Ok(Window::wrap(hwnd, mice))
        }
    }

    unsafe fn wrap(hwnd: HWND, mice: bool) -> Window {
        unsafe {
            let arrow = LoadCursorW(null_mut(), IDC_ARROW);
            let shared = Box::new(Shared {
                focus_changes: Cell::new(Vec::new()),
                focused: Cell::new(false),
                close_requested: Cell::new(false),
                setup_changed: Cell::new(true),
                clicked: Cell::new(false),
                cursor_hidden: Cell::new(false),
                arrow,
            });
            let shared = Box::into_non_null(shared);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, shared.as_ptr() as isize);
            Window {
                hwnd,
                shared,
                cursor: CursorKeeper::new(mice),
                pointer_placed: None,
                cursor_moves: Vec::new(),
                ping_message: 0,
                pinged: false,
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

    // Without `activate`, it opens beneath the others, without taking focus,
    // and a click on it doesn't activate it.
    pub fn show(&mut self, activate: bool) {
        unsafe {
            if activate {
                set_power_throttling(false);
                let _ = ShowWindow(self.hwnd, SW_SHOW);
            } else {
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
                if self.ping_message != 0 && message.message == self.ping_message {
                    self.pinged = true;
                    continue;
                }
                // No TranslateMessage, as keys come from GameInput.
                DispatchMessageW(&message);
            }
        }
        !self.shared().close_requested.get()
    }

    pub fn set_ping_message(&mut self, message: u32) {
        self.ping_message = message;
    }

    // Whether the ping came since the last call. It takes the ping from the
    // queue itself, and leaves the other messages for the next `pump`.
    pub fn take_ping(&mut self) -> bool {
        if self.ping_message != 0 {
            let mut message = MSG::default();
            unsafe {
                while PeekMessageW(&mut message, null_mut(), self.ping_message, self.ping_message, PM_REMOVE as u32).as_bool() {
                    self.pinged = true;
                }
            }
        }
        std::mem::take(&mut self.pinged)
    }

    pub fn wait(&self) {
        unsafe {
            let _ = WaitMessage();
        }
    }

    // Oldest first.
    pub fn take_focus_changes(&mut self) -> Vec<FocusChange> {
        self.shared().focus_changes.take()
    }

    // In the client area, in the art's pixels.
    pub fn take_pointer_placed(&mut self) -> Option<Point> {
        self.pointer_placed.take().map(in_art)
    }

    // In the client area, in the art's pixels.
    pub fn set_pointer(&mut self, at: Point) {
        self.cursor.set_pointer(POINT {
            x: (at.x * SCALE as f32).floor() as i32,
            y: (at.y * SCALE as f32).floor() as i32,
        });
    }

    // Asks for the foreground window, as a window can get Windows' focus
    // messages without being it. Windows can also make a minimized window the
    // foreground one, as it's restored.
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

    // Windows can't always say where the cursor is, like as the machine locks.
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
                at: in_art(at),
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
                    // At once, as Windows asks for the cursor's look only as it
                    // moves.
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
        // At once, as for Hide. While the window keeps the cursor, it's over
        // the client area.
        if shown && self.cursor.keeps() && !self.shared().cursor_hidden.get() {
            unsafe {
                SetCursor(self.shared().arrow);
            }
        }
    }

    pub fn cursor_mode(&self) -> CursorMode {
        self.cursor.mode()
    }

    // Call set_pointer first: Windows' cursor shows where the pointer is.
    pub fn set_cursor_mode(&mut self, mode: CursorMode) {
        if mode == self.cursor.mode() {
            return;
        }
        let actions = self.cursor.set_mode(mode, unsafe { cursor_facts(self.hwnd) });
        self.carry_out(&actions);
    }

    // Oldest first.
    pub fn take_cursor_moves(&mut self) -> Vec<CursorMove> {
        std::mem::take(&mut self.cursor_moves)
    }

    pub fn keeps_cursor(&self) -> bool {
        self.cursor.keeps()
    }

    // The client area, in the screen's pixels. None while the window is
    // minimized, whose client area is off the screen.
    pub fn cursor_area(&self) -> Option<RECT> {
        unsafe { cursor_area(self.hwnd) }
    }

    pub fn minimized(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    // When check_focus last looked.
    pub fn focused(&self) -> bool {
        self.shared().focused.get()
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

    pub fn take_setup_changed(&mut self) -> bool {
        self.shared().setup_changed.replace(false)
    }

    pub fn setup_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        unsafe {
            let info = monitor_info(self.monitor());
            let monitor = info.rcMonitor;
            let (width, height) = (monitor.right - monitor.left, monitor.bottom - monitor.top);
            if (width, height) != (DISPLAY_WIDTH, DISPLAY_HEIGHT) {
                problems.push(format!("The display is {width} x {height} pixels. It must be {DISPLAY_WIDTH} x {DISPLAY_HEIGHT}."));
            }
            let dpi = GetDpiForWindow(self.hwnd);
            if dpi != DISPLAY_DPI {
                let percent = |dpi: u32| dpi * 100 / USER_DEFAULT_SCREEN_DPI as u32;
                problems.push(format!("The display's scale is {} percent. It must be {} percent.", percent(dpi), percent(DISPLAY_DPI)));
            }
            let area = cursor_area(self.hwnd).unwrap_or_default();
            if area != monitor {
                problems.push(format!(
                    "The window's client area is {} x {} at ({}, {}). It must be the whole display, {width} x {height} at ({}, {}).",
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
            // Windows doesn't let go of the cursor for a window that closes.
            let actions = self.cursor.let_go(cursor_facts(self.hwnd));
            self.carry_out(&actions);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            // The window is gone, so nothing can read it now.
            drop(Box::from_raw(self.shared.as_ptr()));
        }
    }
}

fn in_art(at: POINT) -> Point {
    Point::new(at.x as f32 / SCALE as f32, at.y as f32 / SCALE as f32)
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

// So that Windows never scales the window.
unsafe fn prepare_process() {
    static PREPARED: std::sync::Once = std::sync::Once::new();
    PREPARED.call_once(|| unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

// With `throttle`, asks for efficiency mode. Without it, asks Windows not to
// throttle the process, even in the background.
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

unsafe fn fill_background(hdc: HDC, rect: &RECT) {
    unsafe {
        SetDCBrushColor(hdc, BACKGROUND);
        FillRect(hdc, rect, GetStockObject(DC_BRUSH) as HBRUSH);
    }
}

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

// Without focus, a held button and a click, which check_focus adds.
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

// By Windows' account of the mouse, which has a click that was going on as the
// window got focus, as GameInput's doesn't.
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
            // Swallowed, as Windows would turn Alt and F10 into the menu's
            // keyboard mode, Alt+Space into the window's menu, and Alt+F4 into
            // a close.
            WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SYSCHAR => 0,
            WM_SETCURSOR => {
                if low_word(lparam) == HTCLIENT {
                    let cursor = if shared.cursor_hidden.get() { null_mut() } else { shared.arrow };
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
                // It keeps its size: the check says what's wrong instead.
                shared.setup_changed.set(true);
                0
            }
            // GDI shows only until the first present of the flip-model swap
            // chain.
            WM_ERASEBKGND => {
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                fill_background(wparam as HDC, &client);
                1
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut paint);
                fill_background(hdc, &paint.rcPaint);
                let _ = EndPaint(hwnd, &paint);
                0
            }
            WM_CLOSE => {
                shared.close_requested.set(true);
                0
            }
            WM_MOUSEACTIVATE => {
                shared.clicked.set(true);
                DefWindowProcW(hwnd, message as u32, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, message as u32, wparam, lparam),
        }
    }
}
