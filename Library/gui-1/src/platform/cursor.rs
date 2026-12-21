// What the window does with Windows' cursor, decided from facts that
// platform/window.rs gathers, as actions that it carries out, so that it can be
// tested without a window that has focus.
//
// While the window has focus, it keeps the cursor inside its client area:
// hidden in GameInput's mode, where the frames draw a pointer that GameInput's
// mice move, and shown in Windows' mode, where the pointer follows it.
//
// - It starts to keep the cursor at once if a click on the window gave it
//   focus. Otherwise it waits until no mouse button is held, as a drag may be
//   going on in another program.
// - The cursor's confinement is shared by every program, and one in the
//   background can change it. So the window confines the cursor again whenever
//   something else changed that, and releases it only if it still holds it.
// - Windows releases a confinement when a normal window is activated, but not
//   when the Start menu opens, or when the program that set it ends.

use windows_bindings_raw::{POINT, RECT};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorMode {
    #[default]
    GameInput,
    Windows,
}

impl CursorMode {
    pub const ALL: [CursorMode; 2] = [CursorMode::GameInput, CursorMode::Windows];

    pub fn name(self) -> &'static str {
        match self {
            CursorMode::GameInput => "GameInput",
            CursorMode::Windows => "Windows",
        }
    }

    pub fn other(self) -> Self {
        match self {
            CursorMode::GameInput => CursorMode::Windows,
            CursorMode::Windows => CursorMode::GameInput,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorFacts {
    // It's the foreground window, and isn't minimized.
    pub focused: bool,
    // The client area, in the screen's pixels. None while the window is
    // minimized, when it's off the screen.
    pub area: Option<RECT>,
    // By Windows' account of the mouse.
    pub button_held: bool,
    // Whether a click on the window gave it focus since the last check.
    pub clicked: bool,
    // In the screen's pixels.
    pub cursor: POINT,
    // The confinement, as GetClipCursor gives it.
    pub clip: RECT,
    // The virtual screen, which GetClipCursor gives without a confinement, and
    // which Windows keeps one within.
    pub screens: RECT,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorAction {
    Confine(RECT),
    Release,
    Hide,
    Show,
    // In the screen's pixels.
    Place(POINT),
    // Moves the interface's pointer, in the client area's pixels.
    PlacePointer(POINT),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipHolder {
    Window,
    Nobody,
    Other,
}

// `kept` is where the window confined it.
pub fn clip_holder(clip: RECT, kept: RECT, screens: RECT) -> ClipHolder {
    if clip == kept {
        ClipHolder::Window
    } else if clip == screens {
        ClipHolder::Nobody
    } else {
        ClipHolder::Other
    }
}

// None if it's empty.
pub fn on_screens(area: RECT, screens: RECT) -> Option<RECT> {
    let part = RECT {
        left: area.left.max(screens.left),
        top: area.top.max(screens.top),
        right: area.right.min(screens.right),
        bottom: area.bottom.min(screens.bottom),
    };
    (part.left < part.right && part.top < part.bottom).then_some(part)
}

fn middle(area: RECT) -> POINT {
    POINT {
        x: area.left + (area.right - area.left) / 2,
        y: area.top + (area.bottom - area.top) / 2,
    }
}

fn nearest(at: POINT, part: RECT) -> POINT {
    POINT {
        x: at.x.clamp(part.left, part.right - 1),
        y: at.y.clamp(part.top, part.bottom - 1),
    }
}

#[derive(Clone, Debug)]
pub struct CursorKeeper {
    // Whether the frames read GameInput's mice. If not, the cursor is left
    // alone.
    mice: bool,
    // Where the window keeps the cursor, in the screen's pixels.
    kept: Option<RECT>,
    // The interface's, in the client area's pixels.
    pointer: Option<POINT>,
    mode: CursorMode,
    // Where the window last found Windows' cursor, or put it, in the client
    // area's pixels, so that only the cursor's own moves are motion.
    followed: Option<POINT>,
}

impl CursorKeeper {
    pub fn new(mice: bool) -> Self {
        Self {
            mice,
            kept: None,
            pointer: None,
            mode: CursorMode::default(),
            followed: None,
        }
    }

    pub fn keeps(&self) -> bool {
        self.kept.is_some()
    }

    pub fn mode(&self) -> CursorMode {
        self.mode
    }

    pub fn follows(&self) -> bool {
        self.kept.is_some() && self.mode == CursorMode::Windows
    }

    // Where Windows' cursor moved since the last time, in the client area's
    // pixels.
    pub fn follow(&mut self, cursor: POINT, area: RECT) -> Option<POINT> {
        if !self.follows() {
            return None;
        }
        let at = POINT {
            x: cursor.x - area.left,
            y: cursor.y - area.top,
        };
        (self.followed.replace(at) != Some(at)).then_some(at)
    }

    pub fn set_mode(&mut self, mode: CursorMode, facts: CursorFacts) -> Vec<CursorAction> {
        if std::mem::replace(&mut self.mode, mode) == mode {
            return Vec::new();
        }
        let Some(kept) = self.kept else {
            return Vec::new();
        };
        match mode {
            CursorMode::GameInput => vec![CursorAction::Hide],
            CursorMode::Windows => {
                let mut actions = vec![CursorAction::Show];
                if let Some(area) = facts.area {
                    let at = nearest(self.pointer_on_screen(area), kept);
                    actions.push(CursorAction::Place(at));
                    self.followed = Some(POINT {
                        x: at.x - area.left,
                        y: at.y - area.top,
                    });
                }
                actions
            }
        }
    }

    // In the screen's pixels: the middle if it was nowhere yet.
    fn pointer_on_screen(&self, area: RECT) -> POINT {
        match self.pointer {
            Some(pointer) => POINT {
                x: area.left + pointer.x,
                y: area.top + pointer.y,
            },
            None => middle(area),
        }
    }

    // In the client area's pixels.
    pub fn set_pointer(&mut self, at: POINT) {
        self.pointer = Some(at);
    }

    pub fn update(&mut self, facts: CursorFacts) -> Vec<CursorAction> {
        let keep = facts.area.filter(|_| self.mice).and_then(|area| Some((area, on_screens(area, facts.screens)?)));
        let mut actions = Vec::new();
        match (facts.focused, keep) {
            (true, Some((area, keep))) if self.kept.is_some() || !facts.button_held || facts.clicked => {
                if facts.clip != keep {
                    actions.push(CursorAction::Confine(keep));
                }
                if self.kept.replace(keep).is_none() {
                    // The middle if it's outside, and not the edge, where the
                    // confinement puts Windows' cursor.
                    let inside = nearest(facts.cursor, keep) == facts.cursor;
                    let at = if inside { facts.cursor } else { nearest(middle(area), keep) };
                    match self.mode {
                        CursorMode::GameInput => actions.push(CursorAction::Hide),
                        CursorMode::Windows if !inside => actions.push(CursorAction::Place(at)),
                        CursorMode::Windows => {}
                    }
                    let placed = POINT {
                        x: at.x - area.left,
                        y: at.y - area.top,
                    };
                    actions.push(CursorAction::PlacePointer(placed));
                    self.followed = Some(placed);
                }
            }
            (true, Some(_)) => {}
            _ => actions = self.let_go(facts),
        }
        actions
    }

    // The cursor shows where the pointer was, unless another program has
    // confined it by then, or there's no client area on the screens.
    pub fn let_go(&mut self, facts: CursorFacts) -> Vec<CursorAction> {
        let Some(kept) = self.kept.take() else {
            return Vec::new();
        };
        self.followed = None;
        let holder = clip_holder(facts.clip, kept, facts.screens);
        let mut actions = Vec::new();
        if holder == ClipHolder::Window {
            actions.push(CursorAction::Release);
        }
        if self.mode == CursorMode::Windows {
            return actions;
        }
        actions.push(CursorAction::Show);
        if holder != ClipHolder::Other
            && let Some(area) = facts.area
            && let Some(visible) = on_screens(area, facts.screens)
        {
            actions.push(CursorAction::Place(nearest(self.pointer_on_screen(area), visible)));
        }
        actions
    }
}
