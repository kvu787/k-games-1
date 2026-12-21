// What the tests share: a made-up sheet of glyphs, and the programs' font.

#![allow(dead_code)]

use aseprite::Canvas;
use gui_2::drawing::font::{Font, glyphs_path, mapping_path};

pub const MAPPING: &str = "0123\nABCDEFGH\n i.!\n";

// The capitals from E on, and the last row, are a pixel off the others'
// spacing.
pub const CELL_WIDTH: u32 = 3;
pub const CELL_HEIGHT: u32 = 5;
pub const ROW_TOPS: [u32; 3] = [1, 8, 16];

pub fn cell_left(row: u32, column: u32) -> u32 {
    1 + column * 5 + u32::from(row == 1 && column >= 4)
}

// Each character's row and column.
pub fn mapped() -> Vec<(u32, u32, u8)> {
    let mut mapped = Vec::new();
    for (row, line) in MAPPING.lines().enumerate() {
        for (column, character) in line.bytes().enumerate() {
            mapped.push((row as u32, column as u32, character));
        }
    }
    mapped
}

// Tells which glyph a character got.
pub fn alpha(row: u32, column: u32) -> u8 {
    (1 + row * 10 + column) as u8
}

const RED: [u8; 4] = [172, 50, 50, 255];

fn set(canvas: &mut Canvas, x: u32, y: u32, pixel: [u8; 4]) {
    let index = (y * canvas.width + x) as usize;
    canvas.pixels[index] = pixel;
}

// Each cell's outline, over its glyph's outermost pixels, and a baseline
// across it, as in glyphs.aseprite.
pub fn grid() -> Canvas {
    let mut canvas = Canvas::new(45, 25);
    for (row, column, _) in mapped() {
        let (left, top) = (cell_left(row, column), ROW_TOPS[row as usize]);
        for x in 0..CELL_WIDTH {
            for y in 0..CELL_HEIGHT {
                if x == 0 || x == CELL_WIDTH - 1 || y == 0 || y == 3 || y == CELL_HEIGHT - 1 {
                    set(&mut canvas, left + x, top + y, RED);
                }
            }
        }
    }
    canvas
}

pub fn glyphs() -> Canvas {
    let mut canvas = Canvas::new(45, 25);
    for (row, column, character) in mapped() {
        let (left, top) = (cell_left(row, column), ROW_TOPS[row as usize]);
        for x in 0..CELL_WIDTH {
            for y in 0..CELL_HEIGHT {
                let ink = match character {
                    b' ' => false,
                    b'i' => x == 1,
                    _ => true,
                };
                if ink {
                    set(&mut canvas, left + x, top + y, [0, 0, 0, alpha(row, column)]);
                }
            }
        }
    }
    canvas
}

// What characters without a cell show.
pub fn the_box(font: &Font) -> Vec<u8> {
    let (width, height) = (font.glyph_width, font.glyph_height);
    (0..height).flat_map(|y| (0..width).map(move |x| if x == 0 || y == 0 || x == width - 1 || y == height - 1 { 255 } else { 0 })).collect()
}

pub fn sheet_font() -> Font {
    Font::from_sheet(&grid(), &glyphs(), MAPPING).unwrap()
}

pub fn real_font() -> Font {
    Font::load(&glyphs_path(), &mapping_path()).unwrap()
}
