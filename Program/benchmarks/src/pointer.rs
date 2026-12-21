// What Library/gui-2's pointer costs the GPU: a frame of a test program's
// card, the size of the window's client area, with the pointer over its
// text, moved to another part of a pixel every frame. Timed with timestamp
// queries: the whole frame, the card's quads and the pointer, and the pointer
// alone, from when the GPU has finished the quads.

use graphics::{Gpu, GpuTimer, Offscreen};
use gui_2::tokens::{SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
use gui_2::widgets::pointer::{PointerSprite, cursor_path};
use gui_2::{Context, DrawList, Headless, InfoCard, Point, Program, Renderer, Tree, Ui};

use crate::harness::{Budget, Measurement, measure_timed};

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
            rows: &[("Tab", "\t")],
            keys: &[("S", "Something")],
        });
        tree
    }
}

pub fn pointer(gpu: &mut Gpu, budget: Budget) -> Vec<Measurement> {
    let mut app = Headless::new(Carded);
    // The card's quads, without the pointer, which `pointer` has instead.
    app.draw_pointer(false);
    let sprite = PointerSprite::load(&cursor_path()).expect("the pointer's sprite");
    let mut renderer = Renderer::new(gpu, app.ui.fonts(), &sprite).expect("a renderer");
    // The window's client area, in the screen's pixels.
    let mut target = Offscreen::new(gpu, WINDOW_WIDTH as u32 * SCALE, WINDOW_HEIGHT as u32 * SCALE, [1.0; 4]).expect("an offscreen target");
    let mut timer = GpuTimer::new(gpu, 2).expect("a GPU timer");
    let card = app.area(InfoCard::NAME);
    let mut pointer = DrawList::default();
    let mut step = 0u32;
    let mut pointer_times = Vec::new();
    let frame_time = measure_timed("gpu/gui-2/frame", "frame", budget, 1.0, || {
        step += 1;
        let along = step as f32 * 0.37;
        pointer.draw_pointer(Point::new(card.x + 10.0 + along % 200.0, card.y + 10.0 + (along * 0.61) % 30.0));
        let frame = target.begin().expect("a frame");
        unsafe { frame.clear([1.0; 4]) };
        let whole = timer.begin(&frame);
        renderer.draw(gpu, &frame, app.ui.draw_list()).expect("the card drawn");
        let alone = timer.begin(&frame);
        renderer.draw(gpu, &frame, &pointer).expect("the pointer drawn");
        timer.end(&frame, alone);
        timer.end(&frame, whole);
        timer.resolve(&frame);
        let fence = target.submit(gpu, frame).expect("the frame submitted");
        let times = timer.read(gpu, fence).expect("the GPU's times");
        pointer_times.push(times[1]);
        times[0]
    });
    let note = format!("{} quads", app.ui.draw_list().quads().len());
    let count = frame_time.iterations;
    let alone = Measurement::from_times("gpu/gui-2/pointer", "frame", &pointer_times[pointer_times.len() - count..], 1.0);
    vec![frame_time.with_note(note), alone.with_note("over the card's text")]
}
