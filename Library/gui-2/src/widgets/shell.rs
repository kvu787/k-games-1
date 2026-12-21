// The PerfBar, and what the window shows instead of the program in a setup that
// isn't supported.
//
// Every value of the PerfBar's is padded to the width of its longest, and why
// there's no input latency goes at the end, so that everything stays in the
// same columns.

use present_timing::PresentMode;

use crate::application::performance::{LatencyState, Summary, WINDOW_SECONDS};
use crate::core::interface::Interface;
use crate::core::tree::{Draw, Tree, Widget};
use crate::design::tokens::{LINE, PADDING};
use crate::drawing::geometry::{Color, Point, Rect};
use crate::drawing::painter::Painter;
use crate::drawing::text::Fonts;
use crate::widgets::buttons::buttons_left;

pub fn bar_height(fonts: &Fonts) -> f32 {
    PADDING + fonts.glyph_height() + PADDING
}

pub fn content_top(fonts: &Fonts) -> f32 {
    bar_height(fonts) + LINE
}

// How many whole characters fit before the buttons.
pub fn columns(fonts: &Fonts, width: f32) -> usize {
    let room = buttons_left(fonts, width) - PADDING - PADDING;
    // The last character needs no spacing after it.
    let spacing = fonts.advance() - fonts.font().glyph_width as f32;
    ((room + spacing) / fonts.advance()).floor().max(0.0) as usize
}

// Before the first section.
pub const LEAD: &str = " ";

// The bar draws the `|` as a line, the divider.
pub const SEPARATOR: &str = " | ";
// The divider's column in the separator.
const DIVIDER: usize = 1;

pub fn text_of(sections: &[String]) -> String {
    format!("{LEAD}{}", sections.join(SEPARATOR))
}

pub fn divider_columns(sections: &[String]) -> Vec<usize> {
    let mut column = LEAD.len();
    let mut dividers = Vec::new();
    for section in sections.iter().take(sections.len().saturating_sub(1)) {
        column += section.chars().count();
        dividers.push(column + DIVIDER);
        column += SEPARATOR.len();
    }
    dividers
}

pub fn divider_rect(fonts: &Fonts, column: usize) -> Rect {
    let middle = ((fonts.font().glyph_width as f32 - LINE) / 2.0).floor();
    Rect::new(PADDING + column as f32 * fonts.advance() + middle, 0.0, LINE, bar_height(fonts))
}

// The values' widths, in characters: 9999.99, 9999.999 and 99.9.
pub const FPS_WIDTH: usize = 7;
pub const LATENCY_WIDTH: usize = 8;
pub const LOOKBACK_WIDTH: usize = 4;
pub const MODE_WIDTH: usize = {
    let mut width = 0;
    let mut index = 0;
    while index < PresentMode::ALL.len() {
        let name = PresentMode::ALL[index].name();
        if name.len() > width {
            width = name.len();
        }
        index += 1;
    }
    width
};
pub const IMMEDIATE: &str = "immediate";
pub const AT_REFRESH: &str = "at refresh";
pub const FLIP_WIDTH: usize = AT_REFRESH.len();
pub const BOOST_WIDTH: usize = 3;

// A dash if it isn't known, and # if it's too wide for its field, instead of
// pushing what comes after it out of place.
pub fn number(value: Option<f64>, decimals: usize, width: usize) -> String {
    let text = match value {
        Some(value) => format!("{value:>width$.decimals$}"),
        None => format!("{:>width$}", "-"),
    };
    if text.len() > width { "#".repeat(width) } else { text }
}

pub fn words(value: Option<&str>, width: usize) -> String {
    format!("{:>width$.width$}", value.unwrap_or("-"))
}

pub fn perf_bar_sections(summary: &Summary, boost: bool) -> Vec<String> {
    let measuring = summary.latency == LatencyState::Measuring;
    let fps = number((summary.frames_per_second > 0.0).then_some(summary.frames_per_second), 2, FPS_WIDTH);
    let latency = number((measuring && summary.samples > 0).then_some(summary.mean), 3, LATENCY_WIDTH);
    let lookback = number(Some(WINDOW_SECONDS), 1, LOOKBACK_WIDTH);
    let mode = words(measuring.then_some(summary.mode.name()), MODE_WIDTH);
    let flip = words(measuring.then_some(if summary.immediate { IMMEDIATE } else { AT_REFRESH }), FLIP_WIDTH);
    let mut sections = vec![
        format!("FPS = {fps}"),
        format!("Input latency = {latency} ms"),
        format!("Lookback = {lookback} s"),
        format!("Mode = {mode}"),
        format!("Flip = {flip}"),
        format!("Boost = {}", words(Some(if boost { "on" } else { "off" }), BOOST_WIDTH)),
    ];
    let reason = match &summary.latency {
        LatencyState::Unavailable(reason) => Some(reason.as_str()),
        LatencyState::Starting => Some("starting"),
        LatencyState::Measuring => None,
    };
    if let Some(reason) = reason {
        sections.push(format!("Input latency = {reason}"));
    }
    sections
}

pub fn perf_bar_text(summary: &Summary, boost: bool) -> String {
    text_of(&perf_bar_sections(summary, boost))
}

impl Interface {
    pub fn perf_bar_sections(&self) -> Option<Vec<String>> {
        let performance = self.performance.as_ref()?;
        Some(perf_bar_sections(performance.summary(), self.environment.reflex_boost))
    }

    pub fn perf_bar_text(&self) -> Option<String> {
        Some(text_of(&self.perf_bar_sections()?))
    }

    pub(crate) fn perf_bar(&mut self) {
        let Some(sections) = self.perf_bar_sections() else {
            return;
        };
        let width = self.size().width;
        let height = bar_height(&self.fonts);
        let count = columns(&self.fonts, width);
        // The dividers are drawn as lines, so the text has spaces there.
        let dividers: Vec<usize> = divider_columns(&sections).into_iter().filter(|&column| column < count).collect();
        let mut shown: Vec<char> = text_of(&sections).chars().take(count).collect();
        for &column in &dividers {
            shown[column] = ' ';
        }
        let shown: String = shown.into_iter().collect();
        self.draw.push_clip(Rect::new(0.0, 0.0, width, height + LINE));
        // Not self.painter(), which would borrow the buttons' sprites too.
        let mut painter = Painter {
            list: &mut self.draw,
            fonts: &self.fonts,
        };
        painter.fill(Rect::new(0.0, 0.0, width, height), Color::WHITE);
        painter.fill(Rect::new(0.0, height, width, LINE), Color::BLACK);
        for column in dividers {
            painter.fill(divider_rect(painter.fonts(), column), Color::BLACK);
        }
        painter.push_clip(Rect::new(PADDING, PADDING, buttons_left(painter.fonts(), width) - PADDING * 2.0, height - PADDING * 2.0));
        painter.text(Point::new(PADDING, PADDING), &shown, Color::BLACK);
        painter.pop_clip();
        self.button_sprites.draw(&mut painter, width);
        self.draw.pop_clip();
    }
}

pub fn unsupported_setup(problems: &[String]) -> Tree {
    let mut tree = Tree::new();
    tree.draw(Rect::new(0.0, 0.0, 0.0, 0.0), UnsupportedSetup { problems: problems.to_vec() });
    tree
}

pub const SUPPORTED: &str = "This setup isn't supported. Programs support only borderless fullscreen on a 3840 x 2160 display at 150 percent scale.";

struct UnsupportedSetup {
    problems: Vec<String>,
}

impl Widget for UnsupportedSetup {
    fn kind(&self) -> &'static str {
        "UnsupportedSetup"
    }

    fn draw(&self, ctx: &mut Draw) {
        let bounds = ctx.bounds();
        let mut painter = ctx.painter();
        let line_height = painter.fonts().line_height();
        painter.fill(bounds, Color::WHITE);
        let lines = std::iter::once(SUPPORTED).chain(self.problems.iter().map(String::as_str));
        for (index, line) in lines.enumerate() {
            let at = Point::new(bounds.x + PADDING, bounds.y + PADDING + index as f32 * line_height);
            painter.text(at, line, Color::BLACK);
        }
    }
}
