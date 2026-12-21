// The window's buttons at the PerfBar's right end.

use std::path::{Path, PathBuf};

use aseprite::Canvas;

use crate::design::tokens::PADDING;
use crate::drawing::geometry::Rect;
use crate::drawing::painter::Painter;
use crate::drawing::sprite::Sprite;
use crate::drawing::text::Fonts;
use crate::widgets::shell::bar_height;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarButton {
    Cursor,
    Close,
}

impl BarButton {
    // From left to right.
    pub const ALL: [BarButton; 2] = [BarButton::Cursor, BarButton::Close];

    pub fn name(self) -> &'static str {
        match self {
            BarButton::Cursor => "CursorButton",
            BarButton::Close => "CloseButton",
        }
    }

    pub fn sprite_path(self) -> PathBuf {
        let file = match self {
            BarButton::Cursor => "cursor_button.aseprite",
            BarButton::Close => "close_button.aseprite",
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("sprites").join(file)
    }

    // `width` is the window's.
    pub fn rect(self, fonts: &Fonts, width: f32) -> Rect {
        let size = bar_height(fonts);
        let index = self as usize as f32;
        Rect::new(buttons_left(fonts, width) + index * (size + PADDING), 0.0, size, size)
    }
}

pub fn buttons_left(fonts: &Fonts, width: f32) -> f32 {
    let count = BarButton::ALL.len() as f32;
    width - count * bar_height(fonts) - (count - 1.0) * PADDING
}

pub fn button_sprite(canvas: &Canvas, fonts: &Fonts) -> Result<Sprite, String> {
    let sprite = Sprite::from_canvas(canvas)?;
    let size = bar_height(fonts) as i32;
    let (width, height) = (sprite.width(), sprite.height());
    if (width, height) != (size, size) {
        return Err(format!("It's {width} × {height} pixels. It must be {size} × {size}, as tall as the bar."));
    }
    Ok(sprite)
}

#[derive(Clone, Debug)]
pub struct ButtonSprites([Sprite; BarButton::ALL.len()]);

impl ButtonSprites {
    pub fn load(fonts: &Fonts) -> Result<ButtonSprites, String> {
        let load = |button: BarButton| {
            let path = button.sprite_path();
            let canvas = aseprite::load(&path)?;
            button_sprite(&canvas, fonts).map_err(|error| format!("{} has no button that can be drawn: {error}", path.display()))
        };
        let [cursor, close] = BarButton::ALL.map(load);
        Ok(ButtonSprites([cursor?, close?]))
    }

    pub(crate) fn draw(&self, painter: &mut Painter, width: f32) {
        for (button, sprite) in BarButton::ALL.into_iter().zip(&self.0) {
            sprite.draw(painter, button.rect(painter.fonts(), width).origin());
        }
    }
}
