// Decides what the window does with Windows' cursor, from facts that
// platform/window.rs gathers, as actions that it carries out, so that tests
// need no window with focus.
//
// - The window starts to keep the cursor only once no mouse button is held,
//   unless a click on the window gave it focus: the button may be a click that
//   goes on elsewhere, like a drag in another program.
// - Every program shares the cursor's confinement, and one in the background
//   can change it, so the window confines it again whenever something else
//   changed it, and releases it only if it still holds it.
// - Windows releases a confinement when a normal window is activated, but not
//   when the Start menu opens, or when the program that set it ends.
// - Windows keeps a confinement within the screens, and GetClipCursor gives the
//   virtual screen without one.

use windows_bindings_raw::{POINT, RECT};

// Whether the interface draws the pointer, which GameInput's mice move, or
// Windows moves and draws its cursor, which the interface's pointer follows.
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
    pub focused: bool,
    // The client area, in the screen's pixels. None while the window is
    // minimized.
    pub area: Option<RECT>,
    // By Windows' account of the mouse.
    pub button_held: bool,
    // Whether a click on the window gave it focus since the last check.
    pub clicked: bool,
    // In the screen's pixels.
    pub cursor: POINT,
    // As GetClipCursor gives it.
    pub clip: RECT,
    // The virtual screen.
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
    // The interface's pointer, in the client area's pixels.
    PlacePointer(POINT),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipHolder {
    Window,
    Nobody,
    // Another program, which confined it as it got focus.
    Other,
}

// `kept` is what the window confined it to.
pub fn clip_holder(clip: RECT, kept: RECT, screens: RECT) -> ClipHolder {
    if clip == kept {
        ClipHolder::Window
    } else if clip == screens {
        ClipHolder::Nobody
    } else {
        ClipHolder::Other
    }
}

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
    // Whether the frames read GameInput's mice. If not, the window leaves the
    // cursor alone.
    mice: bool,
    // Where the window keeps the cursor, in the screen's pixels.
    kept: Option<RECT>,
    // The interface's pointer, in the client area's pixels.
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

    // Where the pointer follows Windows' cursor to, in the client area's
    // pixels, if it moved.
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

    // The area's middle if the pointer was nowhere yet.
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
                    // Not the area's edge, where the confinement puts a cursor
                    // that's outside it.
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

    // As focus goes, or the window closes.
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
