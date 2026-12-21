// What the widgets share.

use crate::core::interaction::ControlState;
use crate::design::theme::{Theme, ThemeKind};
use crate::drawing::geometry::{Color, Insets, Point, Rect};
use crate::drawing::painter::{Border, Brush};

// A brush for each of WinUI's visual states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateColors {
    pub normal: Color,
    pub pointer_over: Color,
    pub pressed: Color,
    pub disabled: Color,
}

impl StateColors {
    pub const fn new(normal: Color, pointer_over: Color, pressed: Color, disabled: Color) -> Self {
        Self {
            normal,
            pointer_over,
            pressed,
            disabled,
        }
    }

    pub const fn all(color: Color) -> Self {
        Self::new(color, color, color, color)
    }

    pub fn get(&self, state: ControlState) -> Color {
        match state {
            ControlState::Normal => self.normal,
            ControlState::PointerOver => self.pointer_over,
            ControlState::Pressed => self.pressed,
            ControlState::Disabled => self.disabled,
        }
    }
}

// WinUI's elevation border brushes: gradients that shade one edge, so that a
// control looks raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    Control,
    Accent,
    Circle,
    TextControl,
    TextControlFocused,
}

impl Elevation {
    pub fn brush(self, theme: &Theme, rect: Rect) -> Brush {
        let x = rect.x;
        let top = rect.y;
        let bottom = rect.bottom();
        let line = |from: f32, to: f32, start: Color, end: Color| Brush::Linear {
            from: Point::new(x, from),
            to: Point::new(x, to),
            start,
            end,
        };
        match self {
            // Mirrored to the bottom in the light theme alone.
            Elevation::Control => match theme.kind {
                ThemeKind::Light => line(bottom - 1.0, bottom - 3.0, theme.control_stroke_secondary, theme.control_stroke),
                ThemeKind::Dark => line(top + 1.0, top + 3.0, theme.control_stroke_secondary, theme.control_stroke),
            },
            Elevation::Accent => line(bottom - 1.0, bottom - 3.0, theme.control_stroke_on_accent_secondary, theme.control_stroke_on_accent),
            Elevation::Circle => line(top + rect.height * 0.5, top + rect.height * 0.7, theme.control_stroke, theme.control_stroke_secondary),
            Elevation::TextControl => line(bottom - 1.0, bottom - 2.0, theme.control_strong_stroke, theme.control_stroke),
            Elevation::TextControlFocused => line(bottom - 2.0, bottom - 2.01, theme.accent, theme.control_stroke),
        }
    }

    pub fn border(self, theme: &Theme, rect: Rect) -> Border {
        let widths = if self == Elevation::TextControlFocused { Insets::new(1.0, 1.0, 1.0, 2.0) } else { Insets::all(1.0) };
        Border::sides(self.brush(theme, rect), widths)
    }
}

// Parts of notches that haven't added up to one yet, as some wheels turn by
// less than a notch at a time.
#[derive(Default)]
pub(crate) struct WheelRemainder(f32);

impl WheelRemainder {
    pub(crate) fn notches(&mut self, turned: f32) -> f32 {
        self.0 += turned;
        let notches = self.0.trunc();
        self.0 -= notches;
        notches
    }
}

pub type Reaction<V, M> = Box<dyn Fn(V) -> M>;

pub(crate) fn react<V, M>(reaction: impl Fn(V) -> M + 'static) -> Reaction<V, M> {
    Box::new(reaction)
}
