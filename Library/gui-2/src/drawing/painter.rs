// What a frame draws: rectangles of whole pixels, each filled with a color,
// or with a glyph of the pixel font, whose own pixels are each a pixel of the
// screen. Nothing of the interface's is antialiased, filtered or blended
// across pixels' edges, so everything is exactly where its pixels say, like
// Aseprite's GUI, which the library's gui.aseprite draws the interface in.
//
// Over all of it is the pointer, which alone is antialiased, as it's anywhere
// between pixels (see widgets/pointer.rs). It isn't quads: the list only has
// where it is, and the renderer draws it with Library/antialiasing.
//
// Widgets draw with a Painter. What they draw is in the art's pixels: a
// rectangle's edges are rounded to whole pixels, and so is where text starts,
// and everything is cut to the clip that it's drawn in, as its quads are
// made, so that the renderer draws each quad as it is.

use crate::drawing::font::Font;
use crate::drawing::geometry::{Color, Point, Rect, Size};
use crate::drawing::text::Fonts;

// A quad's glyph when it's a rectangle of its color.
pub const SOLID: u32 = u32::MAX;

// Pixels from left and top, in, to right and bottom, out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
        PixelRect { left, top, right, bottom }
    }

    // The rectangle's edges, rounded to whole pixels.
    pub fn of(rect: Rect) -> PixelRect {
        let round = |value: f32| value.round() as i32;
        PixelRect::new(round(rect.left()), round(rect.top()), round(rect.right()), round(rect.bottom()))
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    pub fn intersection(self, other: PixelRect) -> PixelRect {
        PixelRect::new(self.left.max(other.left), self.top.max(other.top), self.right.min(other.right), self.bottom.min(other.bottom))
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

}

// One quad for the GPU, laid out as Pixels.hlsl's Quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    // The pixels that it covers. A glyph's quad covers the part of its glyph
    // that shows.
    pub area: PixelRect,
    // Where its glyph's top left pixel is on the screen, which may be
    // outside the area, when the glyph is cut.
    pub origin: [i32; 2],
    // The character whose glyph it draws, or SOLID.
    pub glyph: u32,
    // Red, green, blue and alpha, a byte each, red lowest.
    pub color: u32,
}

impl Quad {
    // Its color's red, green and blue.
    pub fn rgb(&self) -> [u8; 3] {
        [self.color as u8, (self.color >> 8) as u8, (self.color >> 16) as u8]
    }
}

// A color as the interface's quads have it, opaque, as all of them are.
pub fn pack(color: Color) -> u32 {
    let [r, g, b, _] = color.to_bytes();
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 | 0xFF << 24
}

// Everything a frame draws.
#[derive(Default)]
pub struct DrawList {
    // The interface's quads, in the order they draw.
    quads: Vec<Quad>,
    // Where the pointer's top left corner is, which draws over them all, if
    // the frame draws it.
    pointer: Option<Point>,
    // The clips that are pushed, innermost last, under the frame's bounds.
    clips: Vec<PixelRect>,
    bounds: PixelRect,
}

impl DrawList {
    // Starts over for a frame of the size, whose bounds are the clip.
    pub fn clear(&mut self, size: Size) {
        self.quads.clear();
        self.pointer = None;
        self.clips.clear();
        self.bounds = PixelRect::new(0, 0, size.width.round() as i32, size.height.round() as i32);
    }

    // Every quad, in the order they draw.
    pub fn quads(&self) -> &[Quad] {
        &self.quads
    }

    // Where the frame draws the pointer, if it does.
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }

    // Draws the pointer over everything, with its top left corner, its hot
    // spot, at the point.
    pub fn draw_pointer(&mut self, at: Point) {
        self.pointer = Some(at);
    }

    fn pixel_clip(&self) -> PixelRect {
        self.clips.last().copied().unwrap_or(self.bounds)
    }

    // Draws only inside the rectangle, and inside the clip it's in, until
    // pop_clip.
    pub fn push_clip(&mut self, rect: Rect) {
        let rect = PixelRect::of(rect).intersection(self.pixel_clip());
        self.clips.push(rect);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, quad: Quad) {
        self.quads.push(quad);
    }

    // Fills the area, as much of it as is in the clip.
    pub fn fill(&mut self, area: PixelRect, color: Color) {
        let area = area.intersection(self.pixel_clip());
        if !area.is_empty() {
            self.push(Quad {
                area,
                origin: [area.left, area.top],
                glyph: SOLID,
                color: pack(color),
            });
        }
    }

    // A character's glyph with its top left pixel at the origin, as much of
    // it as is in the clip, if it isn't blank.
    pub fn glyph(&mut self, font: &Font, character: u8, origin: (i32, i32), color: Color) {
        let (x, y) = origin;
        let whole = PixelRect::new(x, y, x + font.glyph_width as i32, y + font.glyph_height as i32);
        let area = whole.intersection(self.pixel_clip());
        if area.is_empty() || font.glyph(character).iter().all(|&coverage| coverage == 0) {
            return;
        }
        self.push(Quad {
            area,
            origin: [x, y],
            glyph: u32::from(character),
            color: pack(color),
        });
    }

    // The frame that the quads draw over a background, on the CPU, as the
    // renderer draws it on the GPU, without the pointer: each pixel's red,
    // green and blue, a row at a time from the top. Tests check the GPU's
    // frames against it.
    pub fn draw_on_cpu(&self, font: &Font, width: u32, height: u32, background: [u8; 3]) -> Vec<[u8; 3]> {
        let mut pixels = vec![background; (width * height) as usize];
        let frame = PixelRect::new(0, 0, width as i32, height as i32);
        for quad in &self.quads {
            let color = quad.rgb();
            let area = quad.area.intersection(frame);
            for y in area.top..area.bottom {
                for x in area.left..area.right {
                    let pixel = &mut pixels[(y * width as i32 + x) as usize];
                    let coverage = if quad.glyph == SOLID {
                        255
                    } else {
                        let texel_x = (x - quad.origin[0]) as u32;
                        let texel_y = (y - quad.origin[1]) as u32;
                        u32::from(font.coverage(quad.glyph as u8, texel_x, texel_y))
                    };
                    for channel in 0..3 {
                        let blended = (u32::from(color[channel]) * coverage + u32::from(pixel[channel]) * (255 - coverage) + 127) / 255;
                        pixel[channel] = blended as u8;
                    }
                }
            }
        }
        pixels
    }
}

pub struct Painter<'a> {
    pub(crate) list: &'a mut DrawList,
    pub(crate) fonts: &'a Fonts,
}

impl<'a> Painter<'a> {
    pub fn fonts(&self) -> &'a Fonts {
        self.fonts
    }

    // Draws only inside the rectangle, and inside the clip it's in, until
    // pop_clip.
    pub fn push_clip(&mut self, rect: Rect) {
        self.list.push_clip(rect);
    }

    pub fn pop_clip(&mut self) {
        self.list.pop_clip();
    }

    // Fills the rectangle, with its edges rounded to whole pixels.
    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.list.fill(PixelRect::of(rect), color);
    }

    // A rectangle's outline, `width` pixels thick, inside it.
    pub fn outline(&mut self, rect: Rect, width: f32, color: Color) {
        let area = PixelRect::of(rect);
        let width = width.round() as i32;
        let inside = PixelRect::new(area.left + width, area.top + width, area.right - width, area.bottom - width);
        self.list.fill(PixelRect::new(area.left, area.top, area.right, inside.top), color);
        self.list.fill(PixelRect::new(area.left, inside.bottom, area.right, area.bottom), color);
        self.list.fill(PixelRect::new(area.left, inside.top, inside.left, inside.bottom), color);
        self.list.fill(PixelRect::new(inside.right, inside.top, area.right, inside.bottom), color);
    }

    // A line of text with its first glyph's top left pixel at the origin,
    // rounded to a whole pixel, as much of it as is in the clip. A character
    // that isn't ASCII shows as ?, and one that the font has no cell for,
    // like tab, shows as the box.
    pub fn text(&mut self, origin: Point, text: &str, color: Color) {
        let (x, y) = (origin.x.round() as i32, origin.y.round() as i32);
        let advance = self.fonts.advance() as i32;
        let right = self.list.pixel_clip().right;
        for (column, character) in text.chars().enumerate() {
            let left = x + column as i32 * advance;
            if left >= right {
                break;
            }
            let character = if character.is_ascii() { character as u8 } else { b'?' };
            self.list.glyph(self.fonts.font(), character, (left, y), color);
        }
    }
}
