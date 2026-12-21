// Frames drawn offscreen with the GPU, as the window draws them, against the
// same frames drawn on the CPU from their quads: each pixel of a glyph is a
// pixel of the frame, on the display's pixel grid, with nothing filtered or
// blended across pixels' edges. The font's pixels are opaque or
// transparent, so the frames match exactly: the PerfBar, a test program's
// card, and the error page of a setup that isn't supported.
// The pointer alone is antialiased, by Library/antialiasing, whose own tests
// check its pixels against how much of each of the sprite's lies on them. And
// the pointer is what cursor.aseprite draws, with its top left corner at the
// pointer, wherever between pixels that is. Each of the art's pixels is
// SCALE × SCALE of the frame's, the screen's.

use antialiasing::AntialiasedSprite;
use gui_2::graphics::{AdapterChoice, Gpu, Image, Offscreen};
use gui_2::tokens::{SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::widgets::pointer::cursor_path;
use gui_2::{Context, Headless, InfoCard, PixelRect, Point, Program, Tree, Ui};

// A program with a test program's card, which draws no 3D.
struct Carded;

impl Program for Carded {
    type Message = ();

    fn title(&self) -> String {
        "Carded".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, ui: &Ui) -> Tree {
        let mut tree = Tree::new();
        let printable: String = (0x20u8..0x7F).map(char::from).collect();
        tree.info_card(ui, &InfoCard {
            title: "Every character",
            description: &printable,
            rows: &[("Tab", "\t"), ("Past ASCII", "é")],
            keys: &[("S", "Something")],
        });
        tree
    }
}

// What the last frame drew, on the CPU, over white.
fn on_cpu(app: &Headless<Carded>) -> Vec<[u8; 3]> {
    app.ui.draw_list().draw_on_cpu(app.ui.fonts().font(), WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32, [255; 3])
}

// The frame's pixels that the pointer that the last frame drew lies across.
fn pointer_area(app: &Headless<Carded>) -> PixelRect {
    let at = app.ui.draw_list().pointer().expect("the frame draws the pointer");
    let sprite = aseprite::load(&cursor_path()).unwrap();
    let scale = SCALE as f32;
    let (left, top) = ((at.x * scale).floor() as i32, (at.y * scale).floor() as i32);
    PixelRect::new(left, top, left + (sprite.width * SCALE) as i32 + 1, top + (sprite.height * SCALE) as i32 + 1)
}

// Each of the frame's pixels is the expected one, of the art's pixel that
// it's in, exactly, but where the pointer is, which the tests of the pointer
// check.
fn assert_matches(image: &Image, expected: &[[u8; 3]], pointer: PixelRect, what: &str) {
    let mut wrong = 0;
    let mut first = None;
    for y in 0..image.height {
        for x in 0..image.width {
            let [r, g, b, _] = image.pixel(x, y);
            let want = expected[((y / SCALE) * (image.width / SCALE) + x / SCALE) as usize];
            if [r, g, b] != want && !pointer.contains(x as i32, y as i32) {
                wrong += 1;
                first.get_or_insert((x, y, [r, g, b], want));
            }
        }
    }
    assert_eq!(wrong, 0, "{what}: {wrong} pixels differ, the first at {first:?} (x, y, drawn, expected)");
}

#[test]
fn frames_on_the_gpu_match_their_quads_pixel_for_pixel() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = Headless::new(Carded);
    // With the pointer over the card, which it draws over, between pixels.
    let card = app.area(InfoCard::NAME);
    app.move_point(Point::new(card.x + 20.5, card.y + 10.25)).draw_pointer(true);
    let image = app.render(&mut gpu).unwrap();
    assert_matches(&image, &on_cpu(&app), pointer_area(&app), "the card");

    let problems = ["The display is 2560 x 1440 pixels. It must be 3840 x 2160.".to_string()];
    app.unsupported_frame(&problems);
    let image = app.render(&mut gpu).unwrap();
    assert_matches(&image, &on_cpu(&app), pointer_area(&app), "unsupported");
}

// On a whole pixel, the pointer is cursor.aseprite's pixels, in their own
// colors, each SCALE × SCALE of the frame's, with the top left one at the
// pointer's pixel, over everything. Where the sprite is transparent, and
// around it, the frame is as it is without the pointer.
#[test]
fn on_a_whole_pixel_the_pointer_is_cursor_aseprite_s_pixels() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let sprite = aseprite::load(&cursor_path()).unwrap();
    let mut app = Headless::new(Carded);
    let card = app.area(InfoCard::NAME);
    let at = Point::new(card.x + 30.0, card.y + 5.0);
    let without = app.move_point(at).render(&mut gpu).unwrap();
    let with = app.draw_pointer(true).render(&mut gpu).unwrap();
    // In the frame's pixels.
    let (x, y) = (at.x as u32 * SCALE, at.y as u32 * SCALE);
    let (width, height) = (sprite.width * SCALE, sprite.height * SCALE);
    let around = 4;
    for row in 0..height + 2 * around {
        for column in 0..width + 2 * around {
            let (left, top) = (x + column - around, y + row - around);
            // The sprite's pixel there, if it has one that's opaque.
            let own = column
                .checked_sub(around)
                .zip(row.checked_sub(around))
                .filter(|&(column, row)| column < width && row < height)
                .map(|(column, row)| sprite.pixel(column / SCALE, row / SCALE))
                .filter(|pixel| pixel[3] == 255);
            let expected = own.unwrap_or_else(|| without.pixel(left, top));
            assert_eq!(with.pixel(left, top)[..3], expected[..3], "the frame's pixel {left}, {top}");
        }
    }
}

// Between pixels, the pointer is cursor.aseprite's pixels as
// Library/antialiasing draws them, each SCALE × SCALE of the frame's, with
// their top left corner at the pointer, which Test/antialiasing checks
// against how much of each lies on each of the frame's pixels: where the
// frame is white under it, the same pixels as the sprite drawn on its own
// over white, at the same place, exactly.
#[test]
fn between_pixels_the_pointer_is_its_sprite_as_library_antialiasing_draws_it() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let canvas = aseprite::load(&cursor_path()).unwrap();
    let (width, height) = (canvas.width * SCALE, canvas.height * SCALE);
    let pixels: Vec<_> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x / SCALE, y / SCALE)))
        .map(|(x, y)| canvas.pixel(x, y))
        .map(|[red, green, blue, alpha]| (alpha == 255).then_some([red, green, blue]))
        .collect();
    let sprite = AntialiasedSprite::new(&mut gpu, width, height, &pixels).unwrap();
    let mut app = Headless::new(Carded);
    let scale = SCALE as f32;
    // Over the white in the window's middle, above the card.
    for (x, y) in [(0.5, 0.0), (0.25, 0.75), (0.377, 0.613), (0.999, 0.002)] {
        let at = Point::new(1500.0 + x, 500.0 + y);
        let without = app.draw_pointer(false).move_point(at).render(&mut gpu).unwrap();
        let with = app.draw_pointer(true).render(&mut gpu).unwrap();
        let clear = [1.0; 4];
        let mut target = Offscreen::new(&gpu, WINDOW_WIDTH as u32 * SCALE, WINDOW_HEIGHT as u32 * SCALE, clear).unwrap();
        let frame = target.begin().unwrap();
        unsafe { frame.clear(clear) };
        sprite.draw(&frame, at.x * scale, at.y * scale);
        let alone = target.finish(&mut gpu, frame).unwrap();
        let (left, top) = ((at.x * scale) as u32, (at.y * scale) as u32);
        for y in top - 3..top + height + 4 {
            for x in left - 3..left + width + 4 {
                assert_eq!(without.pixel(x, y), [255; 4], "at {at:?}, the frame's pixel {x}, {y} without the pointer");
                assert_eq!(with.pixel(x, y), alone.pixel(x, y), "at {at:?}, the frame's pixel {x}, {y}");
            }
        }
    }
}
