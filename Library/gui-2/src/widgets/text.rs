// A line of text, cut at its rectangle's right edge.

use crate::core::tree::{Draw, Widget};
use crate::drawing::geometry::Color;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    text: String,
}

impl Text {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Widget for Text {
    fn kind(&self) -> &'static str {
        "Text"
    }

    fn label(&self) -> Option<String> {
        Some(self.text.clone())
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        painter.push_clip(rect);
        painter.text(rect.origin(), &self.text, Color::BLACK);
        painter.pop_clip();
    }
}
