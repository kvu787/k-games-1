use antialiasing::AntialiasedSprite;
use graphics::{AdapterChoice, Gpu, Image, Offscreen, Readback};

const SIZE: u32 = 40;
// Give or take parts of a pixel.
const AT: (f32, f32) = (13.0, 11.0);

// A row at a time from the top. It has dark colors, where each of sRGB's steps
// is the least light.
const SPRITE: [&str; 6] = [
    "K..WWR.",
    ".KWdgRB",
    "KWo.dGB",
    "WdgKo.W",
    "RGB.WKd",
    ".oKWg..",
];

fn color(character: char) -> Option<[u8; 3]> {
    match character {
        '.' => None,
        'K' => Some([0, 0, 0]),
        'W' => Some([255, 255, 255]),
        'g' => Some([128, 128, 128]),
        'R' => Some([255, 0, 0]),
        'G' => Some([0, 255, 0]),
        'B' => Some([0, 0, 255]),
        'o' => Some([255, 160, 32]),
        'd' => Some([3, 12, 40]),
        _ => unreachable!("{character} has no color"),
    }
}

fn sprite_pixels() -> (u32, u32, Vec<Option<[u8; 3]>>) {
    let pixels: Vec<_> = SPRITE.iter().flat_map(|row| row.chars().map(color)).collect();
    (SPRITE[0].len() as u32, SPRITE.len() as u32, pixels)
}

fn background_pixels() -> Vec<Option<[u8; 3]>> {
    (0..SIZE * SIZE)
        .map(|index| {
            let (x, y) = (index % SIZE, index / SIZE);
            Some([(x * 37 + y * 11) % 256, (x * 7 + y * 53 + 90) % 256, ((x ^ y) * 29) % 256].map(|value| value as u8))
        })
        .collect()
}

struct Scene {
    gpu: Gpu,
    background: AntialiasedSprite,
    sprite: AntialiasedSprite,
    width: u32,
    height: u32,
    pixels: Vec<Option<[u8; 3]>>,
}

impl Scene {
    fn new(adapter: AdapterChoice) -> Scene {
        let mut gpu = Gpu::new(adapter).unwrap();
        let background = AntialiasedSprite::new(&mut gpu, SIZE, SIZE, &background_pixels()).unwrap();
        let (width, height, pixels) = sprite_pixels();
        let sprite = AntialiasedSprite::new(&mut gpu, width, height, &pixels).unwrap();
        assert_eq!(gpu.report_messages(), 0, "the D3D12 debug layer reported errors making the sprites");
        Scene {
            gpu,
            background,
            sprite,
            width,
            height,
            pixels,
        }
    }

    fn draw(&mut self, sprite_at: Option<(f32, f32)>) -> Image {
        let clear = [1.0; 4];
        let mut target = Offscreen::new(&self.gpu, SIZE, SIZE, clear).unwrap();
        let frame = target.begin().unwrap();
        unsafe { frame.clear(clear) };
        self.background.draw(&frame, 0.0, 0.0);
        if let Some((x, y)) = sprite_at {
            self.sprite.draw(&frame, x, y);
        }
        // Offscreen::finish only writes out what the debug layer reports, and
        // clears it, so its errors wouldn't fail here.
        let readback = unsafe { Readback::record(&self.gpu.device, &frame).unwrap() };
        let fence = target.submit(&mut self.gpu, frame).unwrap();
        let image = readback.read(&self.gpu, fence).unwrap();
        assert_eq!(self.gpu.report_messages(), 0, "the D3D12 debug layer reported errors drawing the frame");
        image
    }

    fn pixel(&self, column: u32, row: u32) -> Option<[u8; 3]> {
        self.pixels[(row * self.width + column) as usize]
    }
}

#[test]
fn on_a_whole_pixel_the_sprite_is_its_own_pixels() {
    let mut scene = Scene::new(AdapterChoice::HighPerformance);
    let without = scene.draw(None);
    for (x, y) in [AT, (0.0, 0.0), (1.0, 30.0)] {
        let with = scene.draw(Some((x, y)));
        let (x, y) = (x as u32, y as u32);
        for top in 0..SIZE {
            for left in 0..SIZE {
                let own = left
                    .checked_sub(x)
                    .zip(top.checked_sub(y))
                    .filter(|&(column, row)| column < scene.width && row < scene.height)
                    .and_then(|(column, row)| scene.pixel(column, row));
                let below = without.pixel(left, top);
                let expected = own.unwrap_or([below[0], below[1], below[2]]);
                assert_eq!(with.pixel(left, top)[..3], expected, "at {x}, {y}, the frame's pixel {left}, {top}");
            }
        }
    }
}

// Parts of a pixel that no power of two divides, places next to whole pixels,
// where the slivers of the sprite's pixels are thinnest, and places partly off
// the frame.
fn places() -> Vec<(f32, f32)> {
    let mut parts = vec![(0.5, 0.0), (0.0, 0.5), (0.25, 0.75), (0.9, 0.1), (0.004, 0.996)];
    parts.extend((1..=11).map(|step| ((step as f32 * 0.377) % 1.0, (step as f32 * 0.613) % 1.0)));
    parts.extend([(0.0013, 0.0007), (0.0073, 0.7386), (0.999, 0.002)]);
    let mut places: Vec<_> = parts.into_iter().map(|(x, y)| (AT.0 + x, AT.1 + y)).collect();
    places.extend([(-3.4, -2.7), (SIZE as f32 - 3.4, SIZE as f32 - 2.8)]);
    places
}

// Only the GPU's blending into the frame's sRGB view rounds in between, so it's
// checked to within 2/256 in linear light. A sprite snapped to sixteenths of a
// pixel, or blended in sRGB, fails that.
#[test]
fn between_pixels_each_pixel_shows_as_much_of_the_sprite_as_lies_on_it() {
    assert_between_pixels(AdapterChoice::HighPerformance, 2.0 / 256.0);
}

// WARP's blending is precise, so this checks the shader's weights themselves. A
// GPU's bilinear filter's, of 8 bits, fail it.
#[test]
fn between_pixels_each_pixel_shows_as_much_of_the_sprite_as_lies_on_it_on_warp() {
    assert_between_pixels(AdapterChoice::Warp, 1.0 / 1024.0);
}

// `within` is in linear light, before the frame rounds it.
fn assert_between_pixels(adapter: AdapterChoice, within: f64) {
    let mut scene = Scene::new(adapter);
    // An sRGB code from 0 to 255, whole or not, in linear light.
    let decode = |code: f64| {
        let encoded = (code / 255.0).clamp(0.0, 1.0);
        if encoded <= 0.040_45 { encoded / 12.92 } else { ((encoded + 0.055) / 1.055).powf(2.4) }
    };
    let encode = |linear: f64| 255.0 * if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
    // How much of the pixel from `pixel` a pixel of the sprite from `own`
    // covers, across or down.
    let overlap = |own: f64, pixel: f64| ((own + 1.0).min(pixel + 1.0) - own.max(pixel)).max(0.0);
    let without = scene.draw(None);
    for at in places() {
        let with = scene.draw(Some(at));
        let (at_x, at_y) = (f64::from(at.0), f64::from(at.1));
        for top in 0..SIZE {
            for left in 0..SIZE {
                let mut sum = [0.0; 3];
                let mut covered = 0.0;
                for row in 0..scene.height {
                    for column in 0..scene.width {
                        let Some(own) = scene.pixel(column, row) else {
                            continue;
                        };
                        let area = overlap(at_x + f64::from(column), f64::from(left)) * overlap(at_y + f64::from(row), f64::from(top));
                        for (sum, &code) in sum.iter_mut().zip(&own) {
                            *sum += decode(f64::from(code)) * area;
                        }
                        covered += area;
                    }
                }
                let what = format!("on {adapter:?}, at {at:?}, the frame's pixel {left}, {top}");
                let (drawn, below) = (with.pixel(left, top), without.pixel(left, top));
                if covered == 0.0 {
                    assert_eq!(drawn, below, "{what}");
                    continue;
                }
                for channel in 0..3 {
                    let exact = sum[channel] + decode(f64::from(below[channel])) * (1.0 - covered);
                    // What's within `within` of it rounds to these.
                    let (lowest, highest) = (encode(exact - within).round(), encode(exact + within).round());
                    let drawn = f64::from(drawn[channel]);
                    assert!((lowest..=highest).contains(&drawn), "{what}: channel {channel} is {drawn}, not {lowest} to {highest}, around {:.3}", encode(exact));
                }
            }
        }
    }
}
