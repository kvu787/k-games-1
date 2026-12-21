// The interface's text: one style of a monospaced font, so measuring is
// counting.

use crate::design::tokens::{CHARACTER_SPACING, LINE_SPACING};
use crate::drawing::font::{Font, glyphs_path, mapping_path};
use crate::drawing::geometry::Size;

pub struct Fonts {
    font: Font,
}

impl Fonts {
    pub fn new() -> Result<Fonts, String> {
        Ok(Fonts::with(Font::load(&glyphs_path(), &mapping_path())?))
    }

    pub fn with(font: Font) -> Fonts {
        Fonts { font }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    pub fn advance(&self) -> f32 {
        (self.font.glyph_width + CHARACTER_SPACING) as f32
    }

    pub fn glyph_height(&self) -> f32 {
        self.font.glyph_height as f32
    }

    pub fn line_height(&self) -> f32 {
        self.glyph_height() + LINE_SPACING
    }

    pub fn measure(&self, text: &str) -> Size {
        Size::new(self.width(text.chars().count()), self.glyph_height())
    }

    pub fn width(&self, characters: usize) -> f32 {
        if characters == 0 { 0.0 } else { characters as f32 * self.advance() - CHARACTER_SPACING as f32 }
    }

    pub fn measure_lines<'a>(&self, lines: impl IntoIterator<Item = &'a str>) -> Size {
        let (mut width, mut count) = (0.0f32, 0);
        for line in lines {
            width = width.max(self.measure(line).width);
            count += 1;
        }
        let height = if count == 0 { 0.0 } else { count as f32 * self.line_height() - LINE_SPACING };
        Size::new(width, height)
    }
}
