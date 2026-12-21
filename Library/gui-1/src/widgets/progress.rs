// WinUI's ProgressBar and ProgressRing, whose value is a fraction, or None
// while how long is unknown. They move, unlike the rest of the library, as
// their motion says that the work goes on.

use crate::core::tree::{Draw, Widget};
use crate::design::controls::{
    PROGRESS_BAR_CURVE, PROGRESS_BAR_HEIGHT, PROGRESS_BAR_RADIUS, PROGRESS_BAR_TRACK_HEIGHT, PROGRESS_BAR_TRACK_RADIUS, PROGRESS_RING_CURVE,
    PROGRESS_RING_RADIUS, PROGRESS_RING_SIZE, PROGRESS_RING_STROKE,
};
use crate::drawing::geometry::Rect;

pub struct ProgressBar {
    value: Option<f32>,
}

impl ProgressBar {
    pub fn new(value: Option<f32>) -> Self {
        Self { value }
    }
}

impl<M: 'static> Widget<M> for ProgressBar {
    fn kind(&self) -> &'static str {
        "ProgressBar"
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let time = ctx.time();
        let mut painter = ctx.painter();
        let theme = painter.theme();
        let middle = rect.center().y;
        let bar = Rect::new(rect.x, (middle - PROGRESS_BAR_HEIGHT / 2.0).round(), rect.width, PROGRESS_BAR_HEIGHT);
        match self.value {
            Some(value) => {
                let track = Rect::new(rect.x, (middle - PROGRESS_BAR_TRACK_HEIGHT / 2.0).round(), rect.width, PROGRESS_BAR_TRACK_HEIGHT);
                painter.rounded(track, PROGRESS_BAR_TRACK_RADIUS, theme.control_strong_stroke);
                let width = rect.width * value.clamp(0.0, 1.0);
                if width > 0.0 {
                    painter.rounded(Rect::new(bar.x, bar.y, width, bar.height), PROGRESS_BAR_RADIUS, theme.accent);
                }
            }
            None => {
                // WinUI's two indicators, in widths of the bar.
                let cycle = (time % 2.0) as f32;
                let width = rect.width;
                let first = -0.4 + 1.6 * PROGRESS_BAR_CURVE.ease((cycle / 1.5).min(1.0));
                let second = if cycle < 0.75 { -0.9 } else { -0.9 + 1.896 * PROGRESS_BAR_CURVE.ease((cycle - 0.75) / 1.25) };
                painter.push_clip(Rect::new(rect.x, bar.y, rect.width, bar.height));
                for (offset, length) in [(first, 0.4), (second, 0.6)] {
                    let indicator = Rect::new(rect.x + width * offset, bar.y, width * length, bar.height);
                    painter.rounded(indicator, PROGRESS_BAR_RADIUS, theme.accent);
                }
                painter.pop_clip();
            }
        }
    }
}

pub struct ProgressRing {
    value: Option<f32>,
    size: f32,
}

impl ProgressRing {
    pub fn new(value: Option<f32>) -> Self {
        Self {
            value,
            size: PROGRESS_RING_SIZE,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl<M: 'static> Widget<M> for ProgressRing {
    fn kind(&self) -> &'static str {
        "ProgressRing"
    }

    fn draw(&self, ctx: &mut Draw) {
        let center = ctx.rect().center();
        let time = ctx.time();
        let radius = self.size * PROGRESS_RING_RADIUS;
        let stroke = self.size * PROGRESS_RING_STROKE;
        let mut painter = ctx.painter();
        let theme = painter.theme();
        match self.value {
            Some(value) => {
                // WinUI's track is transparent.
                painter.arc(center, radius, stroke, 0.0, std::f32::consts::TAU * value.clamp(0.0, 1.0), theme.accent);
            }
            None => {
                // Its head runs half way round, and then its tail catches up.
                let cycle = (time % 2.0) as f32;
                let (half, t) = if cycle < 1.0 { (0, cycle) } else { (1, cycle - 1.0) };
                let eased = PROGRESS_RING_CURVE.ease(t);
                let rotation = (450.0 * (half as f32 + eased)).to_radians();
                let (start, end) = if half == 0 { (0.0, 0.0001 + 0.4999 * eased) } else { (0.5 * eased, 0.5) };
                let tau = std::f32::consts::TAU;
                painter.arc(center, radius, stroke, rotation + start * tau, (end - start).max(0.0001) * tau, theme.accent);
            }
        }
    }
}
