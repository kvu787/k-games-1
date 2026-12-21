// How the interface is laid out, in the art's pixels, as the library's
// gui.aseprite draws it, each of which is SCALE × SCALE of the screen's:
//
// - Text is the pixel font at its own size, with 1 pixel between characters.
// - What's in a card is 4 pixels inside the card's border.
// - Everything else is 2 pixels apart: lines of text from each other, text
//   from the edges of what it's in, like the PerfBar's, and widgets from each
//   other, but a card in a corner of the window, like a test program's, which
//   is 10 pixels from the window's edges, and the window's buttons, which
//   fill the PerfBar's height against the window's top and right edges.
// - Lines, like the one under the PerfBar, its dividers and a card's border,
//   are 2 pixels thick.
//
// So every size comes from the font's glyphs and these, and the layout
// follows the font if its glyphs change size.

// The client area of the one supported setup, in the art's pixels:
// borderless fullscreen on a 3840 × 2160 display at 150% scale.
pub const WINDOW_WIDTH: f32 = 1920.0;
pub const WINDOW_HEIGHT: f32 = 1080.0;
// The screen's pixels across, and down, each of the art's pixels. Everything
// in the interface, like its layout, its input and its draw list, is in the
// art's pixels, which the renderer draws at SCALE.
pub const SCALE: u32 = 2;

// Between characters, in the font's pixels.
pub const CHARACTER_SPACING: u32 = 1;
// Between lines of text.
pub const LINE_SPACING: f32 = 2.0;
// Between a card's border and what's in it.
pub const CARD_PADDING: f32 = 4.0;
// Everywhere else.
pub const PADDING: f32 = 2.0;
// Between a card in a corner of the window and the window's edges.
pub const CORNER_MARGIN: f32 = 10.0;
// Dividers' and borders' thickness.
pub const LINE: f32 = 2.0;
