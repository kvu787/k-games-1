// gui.aseprite is the PerfBar's design.

use gui_2::drawing::painter::SOLID;
use gui_2::performance::{LatencyState, Performance, Summary};
use gui_2::tokens::{LINE, PADDING, WINDOW_WIDTH};
use gui_2::widgets::buttons::buttons_left;
use gui_2::widgets::shell::{FLIP_WIDTH, LEAD, MODE_WIDTH, SEPARATOR, bar_height, columns, content_top, divider_columns, perf_bar_sections, perf_bar_text};
use gui_2::{Color, Context, Fonts, Headless, PixelRect, Program, Quad, Tree, Ui};
use present_timing::PresentMode;

fn starting() -> Summary {
    Summary::default()
}

fn measuring(frames_per_second: f64, latency: f64, mode: PresentMode, immediate: bool) -> Summary {
    Summary {
        frames_per_second,
        latency: LatencyState::Measuring,
        samples: 10,
        mean: latency,
        mode,
        immediate,
        ..Summary::default()
    }
}

fn without_latency(reason: &str) -> Summary {
    Summary {
        frames_per_second: 60.0,
        latency: LatencyState::Unavailable(reason.to_string()),
        ..Summary::default()
    }
}

#[test]
fn it_says_each_stat_as_a_label_and_its_padded_value() {
    let text = perf_bar_text(&measuring(144.0, 12.3456, PresentMode::IndependentFlip, true), true);
    assert_eq!(
        text,
        format!(
            " FPS =  144.00 | Input latency =   12.346 ms | Lookback =  1.0 s | Mode = {:>MODE_WIDTH$} | Flip = {:>FLIP_WIDTH$}",
            "Independent flip", "immediate"
        ) + " | Boost =  on"
    );
}

#[test]
fn the_fields_are_as_wide_as_gui_aseprite_draws_them() {
    let summary = measuring(9999.99, 9999.999, PresentMode::ComposedGpuCopy, false);
    let text = perf_bar_text(&summary, true);
    assert!(text.starts_with(" FPS = 9999.99 | Input latency = 9999.999 ms | Lookback =  1.0 s | "), "{text}");
    assert!(text.ends_with("| Mode = Composed GPU copy | Flip = at refresh | Boost =  on"), "{text}");
}

#[test]
fn numbers_that_aren_t_known_are_dashes_and_why_comes_last() {
    let text = perf_bar_text(&starting(), true);
    assert_eq!(
        text,
        format!(
            " FPS =       - | Input latency =        - ms | Lookback =  1.0 s | Mode = {:>MODE_WIDTH$} | Flip = {:>FLIP_WIDTH$} | Boost =  on | Input latency = starting",
            "-", "-"
        )
    );
    let text = perf_bar_text(&without_latency("none without input"), true);
    assert!(text.starts_with(" FPS =   60.00 | Input latency =        - ms"), "{text}");
    assert!(text.ends_with(&format!("| Flip = {:>FLIP_WIDTH$} | Boost =  on | Input latency = none without input", "-")), "{text}");
}

#[test]
fn it_says_whether_reflex_s_boost_is_on() {
    let summary = measuring(224.0, 3.0, PresentMode::OverlayPlane, true);
    assert!(perf_bar_text(&summary, true).ends_with("| Flip =  immediate | Boost =  on"), "{}", perf_bar_text(&summary, true));
    assert!(perf_bar_text(&summary, false).ends_with("| Flip =  immediate | Boost = off"), "{}", perf_bar_text(&summary, false));
    assert_eq!(columns_of(&perf_bar_text(&summary, true)), columns_of(&perf_bar_text(&summary, false)));
}

#[test]
fn a_number_too_wide_for_its_field_fills_it_with_hashes() {
    let summary = measuring(123456.0, 12345.0, PresentMode::OverlayPlane, false);
    let text = perf_bar_text(&summary, true);
    assert!(text.starts_with(" FPS = ####### | Input latency = ######## ms | "), "{text}");
}

// Each label's and separator's column.
fn columns_of(text: &str) -> Vec<usize> {
    text.match_indices(['=', '|']).map(|(at, _)| at).collect()
}

#[test]
fn every_label_and_value_stays_in_the_same_columns() {
    let reference = perf_bar_text(&starting(), true);
    // The end is a note that comes and goes.
    let stats = &reference[..reference.rfind(SEPARATOR).unwrap()];
    let mut cases = vec![
        perf_bar_text(&starting(), true),
        perf_bar_text(&without_latency("needs the Performance Log Users group"), true),
        perf_bar_text(&measuring(0.5, 0.001, PresentMode::Unknown, false), true),
        perf_bar_text(&measuring(9999.99, 9999.999, PresentMode::LegacyCopy, true), true),
        perf_bar_text(&starting(), false),
        perf_bar_text(&measuring(224.0, 3.0, PresentMode::OverlayPlane, true), false),
    ];
    for mode in PresentMode::ALL {
        for immediate in [false, true] {
            cases.push(perf_bar_text(&measuring(60.0, 5.0, mode, immediate), true));
        }
    }
    for text in cases {
        assert_eq!(&columns_of(&text)[..columns_of(stats).len()], columns_of(stats), "{text}");
        assert!(text.len() == stats.len() || text[stats.len()..].starts_with(SEPARATOR), "{text}");
    }
}

struct Empty;

impl Program for Empty {
    type Message = ();

    fn title(&self) -> String {
        "Empty".to_string()
    }

    fn update(&mut self, _message: (), _ui: &mut Context<()>) {}

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

fn bar_quads(app: &Headless<Empty>) -> Vec<Quad> {
    let bottom = content_top(app.ui.fonts()) as i32;
    app.ui.draw_list().quads().iter().filter(|quad| quad.area.top < bottom).copied().collect()
}

fn text_quads(app: &Headless<Empty>) -> Vec<Quad> {
    bar_quads(app).into_iter().filter(|quad| quad.glyph != SOLID).collect()
}

// The dividers' columns, and those of any `|` in what the bar says.
fn bars(text: &str) -> Vec<usize> {
    text.match_indices('|').map(|(at, _)| at).collect()
}

fn rgb(color: Color) -> [u8; 3] {
    let [r, g, b, _] = color.to_bytes();
    [r, g, b]
}

#[test]
fn the_bar_is_its_text_and_2_pixels_around_it_over_a_line_2_pixels_tall() {
    let app = Headless::new(Empty);
    let fonts = app.ui.fonts();
    let (height, width) = (bar_height(fonts) as i32, WINDOW_WIDTH as i32);
    assert_eq!(height, 2 + fonts.font().glyph_height as i32 + 2);
    assert_eq!(content_top(fonts), height as f32 + LINE);
    assert_eq!(app.ui.content_top(), content_top(fonts));
    let quads = bar_quads(&app);
    assert_eq!((quads[0].area, quads[0].rgb()), (PixelRect::new(0, 0, width, height), rgb(Color::WHITE)));
    assert_eq!((quads[1].area, quads[1].rgb()), (PixelRect::new(0, height, width, height + 2), rgb(Color::BLACK)));
    // Blank glyphs draw nothing, and the dividers are lines.
    let text = app.ui.perf_bar_text().unwrap();
    let advance = fonts.advance() as i32;
    let expected: Vec<(u32, [i32; 2])> = text
        .bytes()
        .enumerate()
        .filter(|(_, character)| *character != b' ' && *character != b'|')
        .map(|(column, character)| (u32::from(character), [PADDING as i32 + column as i32 * advance, PADDING as i32]))
        .collect();
    let glyphs: Vec<(u32, [i32; 2])> = text_quads(&app).iter().map(|quad| (quad.glyph, quad.origin)).collect();
    assert_eq!(glyphs, expected, "{text}");
    assert!(text_quads(&app).iter().all(|quad| quad.rgb() == rgb(Color::BLACK)));
}

#[test]
fn the_text_starts_a_space_in() {
    let app = Headless::new(Empty);
    let text = app.ui.perf_bar_text().unwrap();
    assert!(text.starts_with(" FPS = "), "{text}");
    let first = text_quads(&app)[0];
    assert_eq!((first.glyph, first.origin), (u32::from(b'F'), [PADDING as i32 + app.ui.fonts().advance() as i32, PADDING as i32]));
}

#[test]
fn a_line_as_tall_as_the_bar_divides_each_two_sections() {
    let app = Headless::new(Empty);
    let fonts = app.ui.fonts();
    let (height, advance, glyph_width) = (bar_height(fonts) as i32, fonts.advance() as i32, fonts.font().glyph_width as i32);
    let text = app.ui.perf_bar_text().unwrap();
    let columns = bars(&text);
    assert_eq!(columns.len(), app.ui.perf_bar_sections().unwrap().len() - 1, "{text}");
    // The bar's and its line's quads come first.
    let lines = &bar_quads(&app)[2..2 + columns.len()];
    for (line, column) in lines.iter().zip(columns) {
        let left = PADDING as i32 + column as i32 * advance;
        assert_eq!((line.glyph, line.rgb()), (SOLID, rgb(Color::BLACK)), "{line:?}");
        assert_eq!((line.area.top, line.area.bottom, line.area.width()), (0, height, LINE as i32), "{line:?}");
        // A pixel off the middle if the glyph's width is odd.
        let (before, after) = (line.area.left - left, left + glyph_width - line.area.right);
        assert!(before == after || before == after - 1, "{line:?} isn't in the middle of column {column}");
    }
}

#[test]
fn only_the_bars_between_sections_are_dividers() {
    let mut app = Headless::new(Empty);
    app.set_performance(Performance::without_latency("a | b")).frame();
    let text = app.ui.perf_bar_text().unwrap();
    let own = text.rfind("a | b").unwrap() + 2;
    let mut expected = divider_columns(&app.ui.perf_bar_sections().unwrap());
    expected.push(own);
    assert_eq!(bars(&text), expected, "{text}");
    let advance = app.ui.fonts().advance() as i32;
    let glyphs: Vec<[i32; 2]> = text_quads(&app).iter().filter(|quad| quad.glyph == u32::from(b'|')).map(|quad| quad.origin).collect();
    assert_eq!(glyphs, [[PADDING as i32 + own as i32 * advance, PADDING as i32]]);
}

#[test]
fn the_dividers_are_the_separators_bars() {
    let summary = measuring(144.0, 12.3456, PresentMode::IndependentFlip, true);
    let sections = perf_bar_sections(&summary, true);
    assert_eq!(format!("{LEAD}{}", sections.join(SEPARATOR)), perf_bar_text(&summary, true));
    assert_eq!(divider_columns(&sections), bars(&perf_bar_text(&summary, true)));
}

#[test]
fn the_text_stops_in_whole_characters_2_pixels_before_the_buttons() {
    let fonts = Fonts::new().unwrap();
    let height = bar_height(&fonts);
    assert_eq!(buttons_left(&fonts, WINDOW_WIDTH), WINDOW_WIDTH - 2.0 * height - 2.0);
    let advance = fonts.advance();
    let spacing = advance - fonts.font().glyph_width as f32;
    // The width that `count` characters take, with their padding.
    let room = |count: f32| PADDING + count * advance - spacing + PADDING;
    let width = |room: f32| room + WINDOW_WIDTH - buttons_left(&fonts, WINDOW_WIDTH);
    assert_eq!(columns(&fonts, width(room(10.0))), 10);
    assert_eq!(columns(&fonts, width(room(10.0) + 1.0)), 10);
    assert_eq!(columns(&fonts, width(room(10.0) - 1.0)), 9);

    let mut app = Headless::new(Empty);
    app.set_performance(Performance::without_latency(&"W".repeat(1000))).frame();
    let glyphs = text_quads(&app);
    let last = glyphs.last().unwrap().area;
    let stop = buttons_left(&fonts, WINDOW_WIDTH) - PADDING;
    assert!(glyphs.iter().all(|quad| quad.area.width() == fonts.font().glyph_width as i32), "a glyph is cut");
    assert!(last.right as f32 <= stop && last.right as f32 + advance > stop, "{last:?} doesn't stop at {stop}");
    let shown = app.ui.perf_bar_text().unwrap().bytes().take(columns(&fonts, WINDOW_WIDTH)).filter(|character| *character != b' ' && *character != b'|').count();
    assert_eq!(glyphs.len(), shown);
}

// A setup that isn't supported shows its error page instead of the program.
#[test]
fn the_perf_bar_goes_on_measuring_over_the_error_page() {
    let mut app = Headless::new(Empty);
    let problems = ["The display is 2560 x 1440 pixels. It must be 3840 x 2160.".to_string()];
    for _ in 0..60 {
        app.unsupported_frame(&problems);
    }
    let text = app.ui.perf_bar_text().unwrap();
    assert!(text.starts_with(" FPS =   60.00 |"), "{text}");
}
