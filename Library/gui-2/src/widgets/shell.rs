// What every program's window shows that's the library's: the PerfBar along
// the top, and what the window shows instead of the program in a setup that
// programs don't support.
//
// The PerfBar is exactly as the library's gui.aseprite draws
// it: one line of text, 2 pixels from the bar's edges, and a line 2 pixels
// tall under it, across the window. With the font's glyphs 13 pixels tall,
// the bar is 17 pixels tall, and the program has the window from 19 pixels
// down, `Interface::content_top`. Its text starts with a space, and its
// sections go one after another from there, ` | ` between each two, each a
// label, ` = ` and its value:
//
//      FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = ...
//
// Each `|` between sections is a divider, which the bar draws as a black
// line 2 pixels wide instead of the glyph: from the window's top edge down to
// the line under the bar, in the middle of the `|`'s column.
//
// Every value is padded on its left to the width of its longest, so that
// every label and value stays in the same columns whatever the stats are: a
// number that isn't known yet, like the input latency's before the first
// present, is a dash where its last digit goes, and one too wide for its
// field fills it with #. Without input latency, the bar says why at its end,
// after Late, so that the stats before it stay in place when it comes and
// goes. What it says changes every frame (application/performance.rs), and
// Pacer and Late on the frame that Ctrl+Shift+Alt+F9 switches the frame
// pacer.
//
// Its right end has the window's buttons, for its cursor mode and closing
// (widgets/buttons.rs). The text stops 2 pixels before them, at the last
// whole character that fits: what doesn't fit isn't drawn, and no character
// is cut.

use present_timing::PresentMode;

use crate::application::pacer::Pacing;
use crate::application::performance::{LatencyState, Summary, WINDOW_SECONDS};
use crate::core::interface::Interface;
use crate::core::tree::{Draw, Tree, Widget};
use crate::design::tokens::{LINE, PADDING};
use crate::drawing::geometry::{Color, Point, Rect};
use crate::drawing::painter::Painter;
use crate::drawing::text::Fonts;
use crate::widgets::buttons::buttons_left;

// The bar's height, above its line: its text's, and the padding above and
// below it.
pub fn bar_height(fonts: &Fonts) -> f32 {
    PADDING + fonts.glyph_height() + PADDING
}

// Where the program's part of the window starts: under the bar's line.
pub fn content_top(fonts: &Fonts) -> f32 {
    bar_height(fonts) + LINE
}

// How many whole characters of text fit between the bar's left edge and the
// buttons, 2 pixels from each.
pub fn columns(fonts: &Fonts, width: f32) -> usize {
    let room = buttons_left(fonts, width) - PADDING - PADDING;
    // The last character needs no spacing after it.
    let spacing = fonts.advance() - fonts.font().glyph_width as f32;
    ((room + spacing) / fonts.advance()).floor().max(0.0) as usize
}

// What the bar's text starts with, before its first section: a space, a
// character's width between the window's left edge and what the bar says.
pub const LEAD: &str = " ";

// What separates the bar's sections: a space, the divider's column, which has
// a `|` in the bar's text, and a space.
pub const SEPARATOR: &str = " | ";
// The divider's column in the separator.
const DIVIDER: usize = 1;

// The bar's text: the lead, then the sections, with a separator between each
// two.
pub fn text_of(sections: &[String]) -> String {
    format!("{LEAD}{}", sections.join(SEPARATOR))
}

// The columns of the dividers between the sections, in the bar's text.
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

// A divider's area: a line LINE pixels wide, from the window's top edge to
// the bar's line, in the middle of its column, where the glyph would be.
pub fn divider_rect(fonts: &Fonts, column: usize) -> Rect {
    let middle = ((fonts.font().glyph_width as f32 - LINE) / 2.0).floor();
    Rect::new(PADDING + column as f32 * fonts.advance() + middle, 0.0, LINE, bar_height(fonts))
}

// The values' widths, in characters, each its longest value's: frames a
// second with 2 decimals, up to 9999.99, the input latency in milliseconds
// with 3, up to 9999.999, the seconds that the stats look back with 1, up to
// 99.9, the present mode's longest name, and the flip's longer word.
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
// How the display took the newest frame: at once, when Windows' events say
// that its flip was immediate, or at its next refresh. An immediate flip
// tears without a variable refresh rate, but not with G-SYNC, which starts a
// new refresh for the frame, so it's immediate with vertical sync on too.
pub const IMMEDIATE: &str = "immediate";
pub const AT_REFRESH: &str = "at refresh";
pub const FLIP_WIDTH: usize = AT_REFRESH.len();
// The frame pacer that paces the frames, KGames' or Reflex's, and the cap
// that it keeps them to, in frames a second, like KGames 115.0 at 119.998 Hz,
// or off, or no Reflex while Reflex's is switched on without Reflex.
pub const PACER_WIDTH: usize = "KGames 115.0".len();
pub const PACER_RATE_WIDTH: usize = "115.0".len();
pub const LATE_WIDTH: usize = 3;

// A number with so many decimals, padded on its left to a field so many
// characters wide, or a dash where its last digit would go if it isn't
// known. One too wide for its field fills it with #, as a spreadsheet's cell
// does, instead of pushing what comes after it out of place.
pub fn number(value: Option<f64>, decimals: usize, width: usize) -> String {
    let text = match value {
        Some(value) => format!("{value:>width$.decimals$}"),
        None => format!("{:>width$}", "-"),
    };
    if text.len() > width { "#".repeat(width) } else { text }
}

// Words, padded on their left to a field so many characters wide, or a dash
// if they aren't known.
pub fn words(value: Option<&str>, width: usize) -> String {
    format!("{:>width$.width$}", value.unwrap_or("-"))
}

// The bar's sections, for the stats, with what paces the frames.
pub fn perf_bar_sections(summary: &Summary, pacing: Pacing) -> Vec<String> {
    let measuring = summary.latency == LatencyState::Measuring;
    let fps = number((summary.frames_per_second > 0.0).then_some(summary.frames_per_second), 2, FPS_WIDTH);
    let latency = number((measuring && summary.samples > 0).then_some(summary.mean), 3, LATENCY_WIDTH);
    let lookback = number(Some(WINDOW_SECONDS), 1, LOOKBACK_WIDTH);
    let mode = words(measuring.then_some(summary.mode.name()), MODE_WIDTH);
    let flip = words(measuring.then_some(if summary.immediate { IMMEDIATE } else { AT_REFRESH }), FLIP_WIDTH);
    let pacer = match pacing {
        Pacing::KGames(rate) => format!("KGames {}", number(Some(rate), 1, PACER_RATE_WIDTH)),
        Pacing::Reflex(rate) => format!("Reflex {}", number(Some(rate), 1, PACER_RATE_WIDTH)),
        Pacing::NoReflex => words(Some("no Reflex"), PACER_WIDTH),
        Pacing::Off => words(Some("off"), PACER_WIDTH),
    };
    // Only KGames' pacer knows when each frame was due.
    let late = number(matches!(pacing, Pacing::KGames(_)).then_some(summary.late as f64), 0, LATE_WIDTH);
    let mut sections = vec![
        format!("FPS = {fps}"),
        format!("Input latency = {latency} ms"),
        format!("Lookback = {lookback} s"),
        format!("Mode = {mode}"),
        format!("Flip = {flip}"),
        format!("Pacer = {pacer}"),
        format!("Late = {late}"),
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

// What the bar says.
pub fn perf_bar_text(summary: &Summary, pacing: Pacing) -> String {
    text_of(&perf_bar_sections(summary, pacing))
}

impl Interface {
    // The PerfBar's sections this frame.
    pub fn perf_bar_sections(&self) -> Option<Vec<String>> {
        let performance = self.performance.as_ref()?;
        Some(perf_bar_sections(performance.summary(), self.pacing()))
    }

    // What the PerfBar says this frame.
    pub fn perf_bar_text(&self) -> Option<String> {
        Some(text_of(&self.perf_bar_sections()?))
    }

    // Draws the PerfBar along the top of the window, over everything under
    // it: opaque, even over a 3D view. The frame draws it every frame;
    // programs don't.
    pub(crate) fn perf_bar(&mut self) {
        let Some(sections) = self.perf_bar_sections() else {
            return;
        };
        let width = self.size().width;
        let height = bar_height(&self.fonts);
        let count = columns(&self.fonts, width);
        // The dividers that are among the characters shown, which are lines,
        // with a space in their columns of the text instead of the `|`.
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

// What the window shows instead of the program in a setup that programs
// don't support: what's supported, and what's wrong, a line each, from the
// top left of the program's part of the window.
pub fn unsupported_setup(problems: &[String]) -> Tree {
    let mut tree = Tree::new();
    tree.draw(Rect::new(0.0, 0.0, 0.0, 0.0), UnsupportedSetup { problems: problems.to_vec() });
    tree
}

// The line above what's wrong.
pub const SUPPORTED: &str = "This setup isn't supported. Programs support only borderless fullscreen on a 2560 x 1440 display at 100 percent scale.";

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
