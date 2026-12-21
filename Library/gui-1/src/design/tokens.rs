// Fluent 2's design tokens (https://fluent2.microsoft.design), with the values
// that WinUI 3's theme resources give them.

use crate::drawing::text::{Font, TextStyle, Weight};

pub const SPACE_NONE: f32 = 0.0;
pub const SPACE_XXS: f32 = 2.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_S_NUDGE: f32 = 6.0;
pub const SPACE_S: f32 = 8.0;
pub const SPACE_M_NUDGE: f32 = 10.0;
pub const SPACE_M: f32 = 12.0;
pub const SPACE_L: f32 = 16.0;
pub const SPACE_XL: f32 = 20.0;
pub const SPACE_XXL: f32 = 24.0;
pub const SPACE_XXXL: f32 = 32.0;
pub const SPACE_HUGE: f32 = 40.0;

pub const RADIUS_NONE: f32 = 0.0;
pub const RADIUS_SMALL: f32 = 2.0;
pub const RADIUS_CONTROL: f32 = 4.0;
pub const RADIUS_OVERLAY: f32 = 8.0;

pub const STROKE_THIN: f32 = 1.0;
pub const STROKE_THICK: f32 = 2.0;

pub const CONTROL_HEIGHT: f32 = 32.0;
pub const CONTROL_HEIGHT_COMPACT: f32 = 24.0;
pub const CONTROL_HEIGHT_LARGE: f32 = 40.0;
pub const ICON_SMALL: f32 = 12.0;
pub const ICON: f32 = 16.0;
pub const ICON_LARGE: f32 = 20.0;
pub const ICON_EXTRA_LARGE: f32 = 24.0;

pub const CAPTION: TextStyle = TextStyle::new(Font::Small, Weight::Regular, 12.0, 16.0);
pub const CAPTION_STRONG: TextStyle = TextStyle::new(Font::Small, Weight::Semibold, 12.0, 16.0);
pub const BODY: TextStyle = TextStyle::new(Font::Text, Weight::Regular, 14.0, 20.0);
pub const BODY_STRONG: TextStyle = TextStyle::new(Font::Text, Weight::Semibold, 14.0, 20.0);
pub const BODY_LARGE: TextStyle = TextStyle::new(Font::Text, Weight::Regular, 18.0, 24.0);
pub const BODY_LARGE_STRONG: TextStyle = TextStyle::new(Font::Text, Weight::Semibold, 18.0, 24.0);
pub const SUBTITLE: TextStyle = TextStyle::new(Font::Display, Weight::Semibold, 20.0, 28.0);
pub const TITLE: TextStyle = TextStyle::new(Font::Display, Weight::Semibold, 28.0, 36.0);
pub const TITLE_LARGE: TextStyle = TextStyle::new(Font::Display, Weight::Semibold, 40.0, 52.0);
pub const DISPLAY: TextStyle = TextStyle::new(Font::Display, Weight::Semibold, 68.0, 92.0);
pub const MONO: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 13.0, 20.0);
pub const MONO_STRONG: TextStyle = TextStyle::new(Font::Mono, Weight::Semibold, 13.0, 20.0);
pub const MONO_CAPTION: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 12.0, 16.0);
pub const PERF_BAR_TEXT: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 14.0, 17.0);
// How far Cascadia Mono's ink is below the middle of its ascent and descent,
// which a line centers, in sizes: ((1900 - 480) - (1610 - 480)) / 2 / 2048.
pub const MONO_INK_DROP: f32 = 0.0708;

// In seconds.
pub const TOOLTIP_DELAY: f64 = 0.5;

// A cubic Bezier easing curve from (0, 0) to (1, 1) through two points, like
// XAML's KeySpline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve(pub f32, pub f32, pub f32, pub f32);

impl Curve {
    pub fn ease(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let Curve(x1, y1, x2, y2) = *self;
        let bezier = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
        };
        // x(s) = t by bisection, which never diverges, then y(s).
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if bezier(x1, x2, middle) < t {
                low = middle;
            } else {
                high = middle;
            }
        }
        bezier(y1, y2, (low + high) / 2.0)
    }
}

pub const PERF_BAR_HEIGHT: f32 = 17.0;
pub const APP_BAR_HEIGHT: f32 = 48.0;
pub const STATUS_BAR_HEIGHT: f32 = 32.0;
pub const PAGE_PADDING: f32 = SPACE_L;
pub const CARD_GAP: f32 = SPACE_L;
pub const CARD_PADDING: f32 = SPACE_L;
pub const CARD_HEADER_HEIGHT: f32 = CONTROL_HEIGHT;
pub const CARD_HEADER_GAP: f32 = SPACE_S;
pub const FORM_ROW_GAP: f32 = SPACE_M;

// In logical pixels, as everything in the interface is.
pub const WINDOW_WIDTH: f32 = 2560.0;
pub const WINDOW_HEIGHT: f32 = 1440.0;
// The screen's pixels in a logical pixel.
pub const SCALE: f32 = 1.5;
