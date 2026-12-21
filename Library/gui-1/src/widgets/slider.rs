// WinUI's Slider. Only input moves the value, so one from a file that's between
// steps or past the range stays until the user changes it.

use crate::core::interaction::{ControlState, Interaction, Sense};
use crate::core::tree::{Dispatch, Draw, Widget};
use crate::design::controls::{
    SLIDER_HEADER_GAP, SLIDER_HEIGHT, SLIDER_INNER_THUMB_SCALE, SLIDER_INNER_THUMB_SCALE_DISABLED, SLIDER_INNER_THUMB_SCALE_POINTER_OVER,
    SLIDER_INNER_THUMB_SCALE_PRESSED, SLIDER_INNER_THUMB_SIZE, SLIDER_THUMB_OVERHANG, SLIDER_THUMB_RADIUS, SLIDER_THUMB_SIZE,
    SLIDER_TOOLTIP_FONT_SIZE, SLIDER_TOOLTIP_PADDING, SLIDER_TRACK_HEIGHT, SLIDER_TRACK_RADIUS, TOOLTIP_OFFSET,
};
use crate::design::tokens::{BODY, RADIUS_CONTROL};
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::painter::{Align, Border, Layer};
use crate::drawing::text::TextStyle;
use crate::widgets::widget::{Elevation, Reaction, StateColors, WheelRemainder, react};

pub struct Slider<M> {
    value: f64,
    minimum: f64,
    maximum: f64,
    step: Option<f64>,
    // The values allowed, inside the rail's ends.
    allowed: (f64, f64),
    header: Option<String>,
    show_value: Option<usize>,
    decimals: usize,
    suffix: String,
    on_change: Option<Reaction<f64, M>>,
    on_hold: Option<Reaction<bool, M>>,
    on_wheel: Option<Reaction<f64, M>>,
}

// Where the thumb's center goes at the minimum and the maximum.
pub fn slider_rail(rect: Rect) -> (f32, f32) {
    let track = rect.bottom_strip(SLIDER_HEIGHT);
    (track.x + SLIDER_THUMB_SIZE / 2.0, track.right() - SLIDER_THUMB_SIZE / 2.0)
}

// Rounds away the noise of floating-point steps.
fn tidy(value: f64) -> f64 {
    (value * 1e9).round() / 1e9
}

impl<M: Clone + 'static> Slider<M> {
    pub fn new(value: impl Into<f64>, minimum: f64, maximum: f64) -> Self {
        Self {
            value: value.into(),
            minimum,
            maximum,
            step: None,
            allowed: (minimum.min(maximum), minimum.max(maximum)),
            header: None,
            show_value: None,
            decimals: 2,
            suffix: String::new(),
            on_change: None,
            on_hold: None,
            on_wheel: None,
        }
    }

    pub fn on_change(mut self, reaction: impl Fn(f64) -> M + 'static) -> Self {
        self.on_change = Some(react(reaction));
        self
    }

    // Sends whether a press holds it, as it takes hold and as it lets go.
    pub fn on_hold(mut self, reaction: impl Fn(bool) -> M + 'static) -> Self {
        self.on_hold = Some(react(reaction));
        self
    }

    // Sends the wheel's notches, even for a turn that can't move the value.
    pub fn on_wheel(mut self, reaction: impl Fn(f64) -> M + 'static) -> Self {
        self.on_wheel = Some(react(reaction));
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    pub fn allowed(mut self, minimum: f64, maximum: f64) -> Self {
        self.allowed = (minimum.min(maximum), minimum.max(maximum));
        self
    }

    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }

    pub fn show_value(mut self, decimals: usize) -> Self {
        self.show_value = Some(decimals);
        self.decimals = decimals;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    pub fn height(headed: bool) -> f32 {
        if headed { BODY.line_height + SLIDER_HEADER_GAP + SLIDER_HEIGHT } else { SLIDER_HEIGHT }
    }

    fn format(&self, value: f64) -> String {
        format!("{value:.*}{}", self.decimals, self.suffix)
    }

    fn fraction(&self, value: f64) -> f32 {
        let span = self.maximum - self.minimum;
        if span == 0.0 { 0.0 } else { ((value - self.minimum) / span).clamp(0.0, 1.0) as f32 }
    }

    fn snap(&self, value: f64) -> f64 {
        let snapped = match self.step {
            Some(step) if step > 0.0 => self.minimum + ((value - self.minimum) / step).round() * step,
            _ => value,
        };
        tidy(snapped).clamp(self.allowed.0, self.allowed.1)
    }

    fn track_row(&self, rect: Rect) -> Rect {
        rect.bottom_strip(SLIDER_HEIGHT)
    }
}

impl<M: Clone + 'static> Widget<M> for Slider<M> {
    fn kind(&self) -> &'static str {
        "Slider"
    }

    fn label(&self) -> Option<String> {
        Some(self.format(self.value))
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::CLICK.takes_wheel())
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        let hit = interaction.whole();
        if hit.pressed && let Some(reaction) = &self.on_hold {
            ctx.send(reaction(true));
        }
        let rect = ctx.rect();
        let (left, right) = slider_rail(rect);
        let before = self.value;
        let mut value = before;
        let span = self.maximum - self.minimum;
        // The wheel's direction signs it, whichever way the rail goes.
        let step = self.step.unwrap_or(span / 100.0).abs();

        if hit.pressing()
            && let Some(pointer) = interaction.pointer
        {
            let fraction = ((pointer.x - left) / (right - left).max(1.0)).clamp(0.0, 1.0) as f64;
            value = self.snap(self.minimum + span * fraction);
        }
        if hit.wheel.y != 0.0 {
            if let Some(reaction) = &self.on_wheel {
                ctx.send(reaction(hit.wheel.y as f64));
            }
            let notches = ctx.memory::<WheelRemainder>().notches(hit.wheel.y);
            if notches != 0.0 {
                let direction = (notches as f64) * span.signum();
                let current = match self.step {
                    Some(step) if step > 0.0 => {
                        // Between steps, it goes from the one behind the value.
                        let index = (value - self.minimum) / step;
                        let nearest = index.round();
                        let snapped = if (index - nearest).abs() < 1e-6 {
                            nearest
                        } else if direction > 0.0 {
                            index.floor()
                        } else {
                            index.ceil()
                        };
                        self.minimum + snapped * step
                    }
                    _ => value,
                };
                let moved = tidy(current + direction * step).clamp(self.allowed.0, self.allowed.1);
                // Never back against the wheel, like from a value past what's
                // allowed.
                if (moved - value) * direction > 0.0 {
                    value = moved;
                }
            }
        }
        if value != before
            && let Some(reaction) = &self.on_change
        {
            ctx.send(reaction(value));
        }
        if hit.released && let Some(reaction) = &self.on_hold {
            ctx.send(reaction(false));
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let track_row = self.track_row(rect);
        let (left, right) = slider_rail(rect);
        let value = self.value;
        let text = self.format(value);
        let state = ctx.state();
        let pressed = ctx.look().hit.pressing();
        let visual_state = if pressed { ControlState::Pressed } else { state };
        let scale = match visual_state {
            ControlState::PointerOver => SLIDER_INNER_THUMB_SCALE_POINTER_OVER,
            ControlState::Pressed => SLIDER_INNER_THUMB_SCALE_PRESSED,
            ControlState::Disabled => SLIDER_INNER_THUMB_SCALE_DISABLED,
            ControlState::Normal => SLIDER_INNER_THUMB_SCALE,
        };
        let theme = ctx.theme();
        let rail = StateColors::new(theme.control_strong_fill, theme.control_strong_fill, theme.control_strong_fill, theme.control_strong_fill_disabled);
        let accent = StateColors::new(theme.accent, theme.accent_secondary, theme.accent_tertiary, theme.accent_disabled);
        let header_color = if state == ControlState::Disabled { theme.text_disabled } else { theme.text_primary };
        let value_color = if state == ControlState::Disabled { theme.text_disabled } else { theme.text_secondary };
        let thumb_x = left + (right - left) * self.fraction(value);
        let center_y = track_row.center().y.round();
        let bounds = ctx.bounds();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        if let Some(header) = &self.header {
            let header_row = Rect::new(rect.x, rect.y, rect.width, BODY.line_height);
            painter.text_fit(header_row, header, BODY, header_color, Align::Start);
            if self.show_value.is_some() {
                painter.text_in(header_row, &text, BODY, value_color, Align::End);
            }
        }
        let track = Rect::new(track_row.x, center_y - SLIDER_TRACK_HEIGHT / 2.0, track_row.width, SLIDER_TRACK_HEIGHT);
        painter.rounded(track, SLIDER_TRACK_RADIUS, rail.get(state));
        let origin = if self.minimum < 0.0 && self.maximum > 0.0 { left + (right - left) * self.fraction(0.0) } else { track.x };
        let (from, to) = if thumb_x >= origin { (origin, thumb_x) } else { (thumb_x, origin) };
        painter.rounded(Rect::new(from, track.y, to - from, track.height), SLIDER_TRACK_RADIUS, accent.get(state));
        let thumb = Rect::from_center(Point::new(thumb_x, center_y), Size::square(SLIDER_THUMB_SIZE));
        let disc = thumb.expand(SLIDER_THUMB_OVERHANG);
        painter.shape(disc, SLIDER_THUMB_RADIUS, theme.control_solid_fill, Some(Elevation::Control.border(theme, disc)));
        let inner = SLIDER_INNER_THUMB_SIZE * scale;
        painter.circle(thumb.center(), inner / 2.0, accent.get(visual_state));

        // WinUI's thumb tooltip.
        if pressed {
            let style = TextStyle::new(BODY.font, BODY.weight, SLIDER_TOOLTIP_FONT_SIZE, 20.0);
            let size = painter.measure(&text, style);
            let tip = Size::new(size.width.ceil() + SLIDER_TOOLTIP_PADDING.horizontal(), size.height + SLIDER_TOOLTIP_PADDING.vertical());
            let tip_rect = Rect::new((thumb_x - tip.width / 2.0).round(), (disc.y - TOOLTIP_OFFSET / 2.0 - tip.height).round(), tip.width, tip.height);
            let layer = painter.layer();
            painter.set_layer(Layer::Tooltip);
            painter.push_clip_over(bounds);
            painter.shape(tip_rect, RADIUS_CONTROL, theme.acrylic, Some(Border::new(theme.surface_stroke_flyout, 1.0)));
            painter.text_in(tip_rect.pad(SLIDER_TOOLTIP_PADDING), &text, style, theme.text_primary, Align::Center);
            painter.pop_clip();
            painter.set_layer(layer);
        }
    }
}
