use crate::drawing::geometry::{Point, Rect};
use crate::drawing::painter::Layer;
use crate::input::devices::MouseButton;

pub type Id = u64;

// FNV-1a, which is fast for short names.
pub fn id(name: &str) -> Id {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wheel {
    // Leaves it to what the widget is in, like a scroll area.
    #[default]
    Ignored,
    Taken,
    // Takes it only while the widget has keyboard focus, as WinUI's
    // NumberBox does.
    WhileFocused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sense {
    // Presses of each button.
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    // It's a text field, which takes keyboard focus when pressed.
    pub text: bool,
    pub wheel: Wheel,
}

impl Sense {
    // Covers what's under it, and nothing else, like a card.
    pub const NONE: Sense = Sense::new(false, false, false);
    pub const CLICK: Sense = Sense::new(true, false, false);
    pub const TEXT: Sense = Sense {
        text: true,
        ..Sense::CLICK
    };
    pub const VIEW: Sense = Sense::new(true, true, true).takes_wheel();

    pub const fn new(left: bool, right: bool, middle: bool) -> Self {
        Self {
            left,
            right,
            middle,
            text: false,
            wheel: Wheel::Ignored,
        }
    }

    pub const fn takes_wheel(mut self) -> Self {
        self.wheel = Wheel::Taken;
        self
    }

    pub const fn takes_wheel_while_focused(mut self) -> Self {
        self.wheel = Wheel::WhileFocused;
        self
    }

    pub(crate) fn takes(&self, button: MouseButton) -> bool {
        match button {
            MouseButton::Left => self.left,
            MouseButton::Right => self.right,
            MouseButton::Middle => self.middle,
        }
    }
}

// A part of a widget that's a target of its own, like a list's row. The
// target is named "<widget>/<suffix>".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    Index(usize),
    Named(String),
}

impl Part {
    pub fn index(&self) -> Option<usize> {
        match self {
            Part::Index(index) => Some(*index),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Target {
    pub id: Id,
    pub name: String,
    // What it shows, for scripts and tests.
    pub label: Option<String>,
    // Inside the clip it was in.
    pub rect: Rect,
    pub layer: Layer,
    pub enabled: bool,
    pub sense: Sense,
    pub kind: &'static str,
    // Whether scripts and tests see it, unlike surfaces that only cover what's
    // under them.
    pub listed: bool,
    pub owner: Id,
    pub part: Part,
}

// WinUI's visual states of a control, which pick its brushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ControlState {
    #[default]
    Normal,
    PointerOver,
    Pressed,
    Disabled,
}

// What a step's input did to a target.
#[derive(Clone, Debug, Default)]
pub struct Hit {
    // The pointer is on it, and it's enabled.
    pub hovered: bool,
    // The left button went down on it in this step.
    pub pressed: bool,
    // A button that went down on it is still down.
    pub held: bool,
    // Its left press ended in this step, wherever the pointer was.
    pub released: bool,
    pub double_clicked: bool,
    pub secondary_pressed: bool,
    pub middle_pressed: bool,
    // Of the buttons that went down on it and are still down, the last.
    pub held_button: Option<MouseButton>,
    // In notches.
    pub wheel: Point,
}

impl Hit {
    pub fn pressing(&self) -> bool {
        self.held && self.held_button == Some(MouseButton::Left)
    }

    pub fn state(&self, enabled: bool) -> ControlState {
        if !enabled {
            ControlState::Disabled
        } else if self.pressing() && self.hovered {
            ControlState::Pressed
        } else if self.hovered || self.pressing() {
            ControlState::PointerOver
        } else {
            ControlState::Normal
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Interaction {
    pub enabled: bool,
    // Only the parts that something happened to.
    pub hits: Vec<(Part, Hit)>,
    // It has keyboard focus, and no dialog over it takes the keys.
    pub focused: bool,
    // While it's on the widget or the widget is held.
    pub pointer: Option<Point>,
    // How far the pointer moved in this step while the widget was held.
    pub drag_delta: Point,
    // Notches of the wheel that nothing under the pointer takes, for what
    // scrolls.
    pub wheel_over: Point,
}

impl Interaction {
    pub fn hit(&self, part: &Part) -> Option<&Hit> {
        self.hits.iter().find(|(at, _)| at == part).map(|(_, hit)| hit)
    }

    pub fn whole(&self) -> Hit {
        self.hit(&Part::Whole).cloned().unwrap_or_default()
    }

    pub fn hovered_part(&self) -> Option<&Part> {
        self.hits.iter().find(|(_, hit)| hit.hovered).map(|(part, _)| part)
    }

    pub fn held_part(&self) -> Option<&Part> {
        self.hits.iter().find(|(_, hit)| hit.held).map(|(part, _)| part)
    }

    pub fn pressed_part(&self) -> Option<&Part> {
        self.hits.iter().find(|(_, hit)| hit.pressed).map(|(part, _)| part)
    }

    pub fn pressed(&self, part: &Part) -> bool {
        self.hit(part).is_some_and(|hit| hit.pressed)
    }

    pub fn held(&self, part: &Part) -> bool {
        self.hit(part).is_some_and(|hit| hit.held)
    }

    pub fn hovered(&self, part: &Part) -> bool {
        self.hit(part).is_some_and(|hit| hit.hovered)
    }

    pub fn any_held(&self) -> bool {
        self.hits.iter().any(|(_, hit)| hit.held)
    }

    pub fn wheel(&self) -> Point {
        self.hits.iter().map(|(_, hit)| hit.wheel).fold(Point::ZERO, |sum, wheel| sum + wheel)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Arrow,
    Text,
    Hand,
    Move,
    ResizeHorizontal,
    ResizeVertical,
    ResizeDiagonal,
    ResizeAntidiagonal,
    Crosshair,
    NotAllowed,
}

impl Cursor {
    pub const ALL: [Cursor; 10] = [
        Cursor::Arrow,
        Cursor::Text,
        Cursor::Hand,
        Cursor::Move,
        Cursor::ResizeHorizontal,
        Cursor::ResizeVertical,
        Cursor::ResizeDiagonal,
        Cursor::ResizeAntidiagonal,
        Cursor::Crosshair,
        Cursor::NotAllowed,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Cursor::Arrow => "Arrow",
            Cursor::Text => "Text",
            Cursor::Hand => "Hand",
            Cursor::Move => "Move",
            Cursor::ResizeHorizontal => "ResizeHorizontal",
            Cursor::ResizeVertical => "ResizeVertical",
            Cursor::ResizeDiagonal => "ResizeDiagonal",
            Cursor::ResizeAntidiagonal => "ResizeAntidiagonal",
            Cursor::Crosshair => "Crosshair",
            Cursor::NotAllowed => "NotAllowed",
        }
    }
}
