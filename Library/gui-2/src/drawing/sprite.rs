// Pixel art from an .aseprite file, whose every pixel is opaque or transparent.

use aseprite::Canvas;

use crate::drawing::geometry::{Color, Point, Rect};
use crate::drawing::painter::Painter;

#[derive(Clone, Debug)]
pub struct Sprite {
    width: i32,
    height: i32,
    // Red, green and blue, a row at a time from the top. None is transparent.
    pixels: Vec<Option<[u8; 3]>>,
}

impl Sprite {
    pub fn from_canvas(canvas: &Canvas) -> Result<Sprite, String> {
        let mut pixels = Vec::new();
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let [red, green, blue, alpha] = canvas.pixel(x, y);
                pixels.push(match alpha {
                    0 => None,
                    255 => Some([red, green, blue]),
                    _ => return Err(format!("The pixel at x = {x}, y = {y} is neither opaque nor transparent: its alpha is {alpha}.")),
                });
            }
        }
        if pixels.iter().all(Option::is_none) {
            return Err("Every pixel is transparent.".to_string());
        }
        Ok(Sprite {
            width: canvas.width as i32,
            height: canvas.height as i32,
            pixels,
        })
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn pixels(&self) -> &[Option<[u8; 3]>] {
        &self.pixels
    }

    // `at` is its top left corner, on a whole pixel.
    pub fn draw(&self, painter: &mut Painter, at: Point) {
        for (row, pixels) in self.pixels.chunks(self.width as usize).enumerate() {
            // Pixels side by side in one color are one rectangle.
            let mut column = 0;
            for run in pixels.chunk_by(|left, right| left == right) {
                if let Some([red, green, blue]) = run[0] {
                    let rect = Rect::new(at.x + column as f32, at.y + row as f32, run.len() as f32, 1.0);
                    painter.fill(rect, Color::from_bytes([red, green, blue, 255]));
                }
                column += run.len();
            }
        }
    }
}
