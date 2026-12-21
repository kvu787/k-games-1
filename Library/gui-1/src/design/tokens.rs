// Fluent 2's design tokens on Windows: spacing, corner radii, sizes, the type
// ramp and motion, with the values WinUI 3 gives them. Size and space
// everything with these, and color it with the theme's roles (see theme.rs),
// so that every program looks like one family, and like Windows 11. Controls'
// own sizes, like a checkbox's box, are in controls.rs. Nothing casts a
// shadow: a surface over another, like a flyout, a dialog or a tooltip, is set
// apart by its fill and its stroke alone.
//
// Fluent 2: https://fluent2.microsoft.design. WinUI 3's values come from
// microsoft/microsoft-ui-xaml's theme resources.

use crate::drawing::text::{Font, TextStyle, Weight};

// Spacing, on Fluent's 4-pixel grid, with its 2-pixel and 6-pixel nudges.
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

// Corner radii: ControlCornerRadius for controls, and OverlayCornerRadius
// for what floats or groups, like flyouts, dialogs and cards.
pub const RADIUS_NONE: f32 = 0.0;
pub const RADIUS_SMALL: f32 = 2.0;
pub const RADIUS_CONTROL: f32 = 4.0;
pub const RADIUS_OVERLAY: f32 = 8.0;

// Strokes.
pub const STROKE_THIN: f32 = 1.0;
pub const STROKE_THICK: f32 = 2.0;

// Controls' heights: WinUI's standard, compact and large.
pub const CONTROL_HEIGHT: f32 = 32.0;
pub const CONTROL_HEIGHT_COMPACT: f32 = 24.0;
pub const CONTROL_HEIGHT_LARGE: f32 = 40.0;
// Icons in controls, and on their own: WinUI's glyph sizes.
pub const ICON_SMALL: f32 = 12.0;
pub const ICON: f32 = 16.0;
pub const ICON_LARGE: f32 = 20.0;
pub const ICON_EXTRA_LARGE: f32 = 24.0;

// The type ramp: Windows' sizes and line heights, each in the optical size
// of Segoe UI Variable that Fluent 2 sets it in.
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
// Cascadia Mono, for text whose columns line up, like logs and codes, and at
// the caption's size.
pub const MONO: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 13.0, 20.0);
pub const MONO_STRONG: TextStyle = TextStyle::new(Font::Mono, Weight::Semibold, 13.0, 20.0);
pub const MONO_CAPTION: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 12.0, 16.0);
// The PerfBar along the top of every window: Cascadia Mono at 14 pixels.
// Its ink, from the top of "/", 1610 of its 2048 units a size above the
// baseline, to the bottom of "y", 480 below, is 14.29 pixels tall, which the
// bar centers in the 16 above its divider, in a line as tall as the bar.
pub const PERF_BAR_TEXT: TextStyle = TextStyle::new(Font::Mono, Weight::Regular, 14.0, 17.0);
// How far Cascadia Mono's ink is below the middle of its ascent and descent,
// which a line centers, in sizes: ((1900 - 480) - (1610 - 480)) / 2 / 2048.
pub const MONO_INK_DROP: f32 = 0.0708;

// How long the pointer rests on a control before its tooltip shows.
pub const TOOLTIP_DELAY: f64 = 0.5;

// Motion: nothing moves or fades between states. A hover, a press, a
// selection, or a menu or dialog that opens shows whole on the frame that
// makes it. Only what must move to do its job does: the indeterminate
// progress bar and ring, whose motion says that work goes on, and a text
// field's blinking caret.
//
// An easing curve, as a cubic Bézier from (0, 0) to (1, 1) through two
// points, like XAML's KeySpline: the progress bar's and ring's, in
// controls.rs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve(pub f32, pub f32, pub f32, pub f32);

impl Curve {
    // The curve's progress at time t, both from 0 to 1.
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

// How KGames lays out a program's window, in fixed pixels: the PerfBar
// along the very top, which every program has, an app bar under it, which
// is as tall as WinUI's TitleBar control, a status bar at the bottom,
// and cards between them, PAGE_PADDING from the window's edges and CARD_GAP
// from each other.
pub const PERF_BAR_HEIGHT: f32 = 17.0;
pub const APP_BAR_HEIGHT: f32 = 48.0;
pub const STATUS_BAR_HEIGHT: f32 = 32.0;
pub const PAGE_PADDING: f32 = SPACE_L;
pub const CARD_GAP: f32 = SPACE_L;
pub const CARD_PADDING: f32 = SPACE_L;
// A card's header is a control tall, so that controls fit beside its title,
// with a gap under it.
pub const CARD_HEADER_HEIGHT: f32 = CONTROL_HEIGHT;
pub const CARD_HEADER_GAP: f32 = SPACE_S;
// The gap between a card's form rows.
pub const FORM_ROW_GAP: f32 = SPACE_M;

// The window's client area in the one supported setup, in logical pixels:
// borderless fullscreen on a 3840 × 2160 display at 150% scale, which is
// 2560 × 1440 logical pixels. Everything in the interface, like its layout,
// its input and its draw list, is in logical pixels.
pub const WINDOW_WIDTH: f32 = 2560.0;
pub const WINDOW_HEIGHT: f32 = 1440.0;
// The screen's pixels in a logical pixel, at the display's 150% scale. The
// renderer and the text's rasterizer draw at it, so that edges and text are
// as sharp as the screen's pixels.
pub const SCALE: f32 = 1.5;
