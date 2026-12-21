// SpinningCarTest2 without a window: where the car is over time, the card out
// of its path, and frames drawn offscreen with the GPU, with extra work or
// without. Test/meshes tests the car mesh.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use gui_2::graphics::{AdapterChoice, Gpu, write_png};
use gui_2::tokens::{CORNER_MARGIN, SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::{Color, Headless, InfoCard, Rect};
use spinning_car_test_2::scene::{BACKGROUND, CUBE_COLOR, GROUND_COLOR, SPHERE_CENTER, SPHERE_RADIUS, VIEW_HEIGHT, car_on_screen, car_placement, to_screen};
use spinning_car_test_2::settings::{ExtraWork, SceneSettings};
use spinning_car_test_2::spinning_car::SpinningCar;

fn car() -> Headless<SpinningCar> {
    Headless::new(SpinningCar::new(SceneSettings::default()))
}

fn near(actual: (f32, f32), expected: (f32, f32)) -> bool {
    (actual.0 - expected.0).abs() < 1e-5 && (actual.1 - expected.1).abs() < 1e-5
}

#[test]
fn the_car_goes_from_the_middle_to_7_then_to_minus_7_and_back() {
    for (seconds, expected) in [
        (0.0, (0.0, 0.0)),
        (0.5, (4.0, FRAC_PI_4)),
        (0.875, (7.0, 0.875 * FRAC_PI_2)),
        (1.75, (0.0, 1.75 * FRAC_PI_2)),
        (2.625, (-7.0, 2.625 * FRAC_PI_2)),
        // A cycle after 0.5 seconds, the car is back at 4, and after a whole
        // turn, it starts over.
        (4.0, (4.0, 0.0)),
    ] {
        let placement = car_placement(seconds, false);
        assert!(near(placement, expected), "at {seconds} s, {placement:?} isn't {expected:?}");
    }
    // 3.5 seconds is a whole cycle of 28 units at 8 units a second.
    for seconds in [0.3, 1.1, 2.9] {
        assert!((car_placement(seconds, false).0 - car_placement(seconds + 3.5, false).0).abs() < 1e-5);
    }
}

#[test]
fn a_stationary_car_stays_in_the_middle_facing_plus_x() {
    for seconds in [0.0, 1.0, 123.4] {
        assert_eq!(car_placement(seconds, true), (0.0, FRAC_PI_2));
    }
}

#[test]
fn the_car_keeps_the_frames_clock() {
    let mut app = car();
    app.wait(0.5);
    assert_eq!(app.program.placement, car_placement(app.time(), false));
    let state = app.state();
    assert_eq!(state.get("Stationary"), Some(&false.into()));
    assert_eq!(state.get("TextShown"), Some(&true.into()));
}

// How far apart the rectangles are: less than 0 if they overlap.
fn gap(a: Rect, b: Rect) -> f32 {
    (b.x - a.right()).max(a.x - b.right()).max(b.y - a.bottom()).max(a.y - b.bottom())
}

#[test]
fn the_card_is_at_the_bottom_left_out_of_the_car_s_path() {
    let app = car();
    let height = WINDOW_HEIGHT;
    let card = app.area(InfoCard::NAME);
    assert_eq!((card.x, card.bottom()), (CORNER_MARGIN, height - CORNER_MARGIN));
    // Every place and turn of the car comes in 28 seconds, 8 of its 3.5-second
    // trips and 7 of its 4-second turns.
    let mut closest = f32::MAX;
    for frame in 0..(28 * 60) {
        let placement = car_placement(frame as f64 / 60.0, false);
        closest = closest.min(gap(car_on_screen(placement, WINDOW_WIDTH, height), card));
    }
    closest = closest.min(gap(car_on_screen(car_placement(0.0, true), WINDOW_WIDTH, height), card));
    assert!(closest > 50.0, "the car comes within {closest} pixels of the card");
    // Nor does the card cover the sphere.
    let [x, y] = to_screen(SPHERE_CENTER, WINDOW_WIDTH, height);
    let radius = SPHERE_RADIUS * height / VIEW_HEIGHT;
    assert!(gap(Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0), card) > 50.0);
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).take(3).all(|(a, b)| (*a as i32 - b as i32).abs() <= 2)
}

#[test]
fn a_frame_draws_the_scene_under_the_card() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let mut app = car();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/TestOutput");
    std::fs::create_dir_all(&folder).unwrap();
    let background = BACKGROUND.map(|channel| (channel * 255.0).round() as u8);
    let height = WINDOW_HEIGHT;
    let image = app.render(&mut gpu).unwrap();
    write_png(&folder.join("SpinningCarTest2.png"), &image).unwrap();
    assert_eq!((image.width, image.height), (WINDOW_WIDTH as u32 * SCALE, height as u32 * SCALE));
    // The frame's pixel at the top left of the art's pixel at x and y, which
    // is SCALE × SCALE of the frame's.
    let pixel = |x: u32, y: u32| image.pixel(x * SCALE, y * SCALE);

    // The background, at the top right corner under the PerfBar, which
    // nothing covers.
    let corner = (WINDOW_WIDTH as u32 - 10, app.ui.content_top() as u32 + 10);
    assert!(close(pixel(corner.0, corner.1), background), "{:?}", pixel(corner.0, corner.1));
    // The sphere, in its dark blue, under the light at its middle.
    let [x, y] = to_screen(SPHERE_CENTER, WINDOW_WIDTH, height);
    let below = y + SPHERE_RADIUS * height / VIEW_HEIGHT * 0.6;
    let [red, green, blue, _] = pixel(x as u32, below as u32);
    assert!(blue > green && green > red, "{:?}", [red, green, blue]);
    // The cube, unlit, in its one color on its top and on its +X
    // side, and the ground in its, behind the cube, away from the car.
    for (point, color) in [([0.0, 1.0, -1.5], CUBE_COLOR), ([0.5, 0.5, -1.5], CUBE_COLOR), ([-2.0, 0.0, -2.0], GROUND_COLOR)] {
        let [x, y] = to_screen(point, WINDOW_WIDTH, height);
        let drawn = pixel(x as u32, y as u32);
        let expected = color.map(|channel| (channel * 255.0).round() as u8);
        assert!(drawn.iter().zip(expected).take(3).all(|(a, b)| a.abs_diff(b) <= 1), "{drawn:?} at {point:?}, not {expected:?}");
    }
    // The car, in its blue, in front of the ground's green.
    let middle = car_on_screen(app.program.placement, WINDOW_WIDTH, height).center();
    let [red, green, blue, _] = pixel(middle.x as u32, middle.y as u32);
    assert!(blue > green && blue > red, "{:?}", [red, green, blue]);
    // The card, opaque: its border black, 2 pixels thick, and inside that
    // white.
    let card = app.area(InfoCard::NAME);
    let (left, top, right, bottom) = (card.x as u32, card.y as u32, card.right() as u32, card.bottom() as u32);
    for (x, y) in [(left, top), (left + 1, top + 1), (right - 1, bottom - 1), (right - 2, bottom - 2)] {
        assert_eq!(pixel(x, y), Color::BLACK.to_bytes(), "at {x}, {y}");
    }
    for (x, y) in [(left + 2, top + 2), (right - 3, top + 2), (right - 3, bottom - 3)] {
        assert_eq!(pixel(x, y), Color::WHITE.to_bytes(), "at {x}, {y}");
    }
}

#[test]
fn extra_work_draws_the_same_frame() {
    let mut gpu = Gpu::new(AdapterChoice::HighPerformance).unwrap();
    let frame = |gpu: &mut Gpu, extra_work| {
        let mut program = SpinningCar::new(SceneSettings { extra_work, ..SceneSettings::default() });
        // The card, which says what extra work there is, aside.
        program.text_shown = false;
        Headless::new(program).render(gpu).unwrap()
    };
    let plain = frame(&mut gpu, ExtraWork::default());
    let extra = frame(&mut gpu, ExtraWork { gpu_draws: 8, cpu_microseconds: 200 });
    assert_eq!((extra.width, extra.height), (plain.width, plain.height));
    assert!(extra.pixels == plain.pixels, "the extra draws show");
}
