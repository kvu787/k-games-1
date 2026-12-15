// Runs a program's frames without a window, for tests: input that the test
// makes up, on a fixed clock, through the same interface as a real run. The
// pixel font lays text out without a GPU. A test that wants to see a frame
// draws it offscreen with `render`.
//
// Each input method runs its input's frames, as if the user did it at 60
// frames a second, and returns the harness, so that a test reads like what
// it does:
//
//     let mut app = Headless::new(program);
//     app.key(Key::SPACE).key_with(Modifiers::CONTROL_SHIFT_ALT, Key::F11);
//     assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
//
// Most run one frame, whose output came from their input. A key is a gesture
// of two, the second with the releases. So a test of what a press does on its
// very frame holds the key, or queues the events and runs `frame`, and asserts
// on that frame, as one after a gesture sees its last frame.

use graphics::{Gpu, Image, Offscreen};

use crate::application::performance::Performance;
use crate::application::program::{Program, Startup};
use crate::core::interface::{Interface, Request};
use crate::design::tokens::{WINDOW_HEIGHT, WINDOW_WIDTH};
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::renderer::Renderer;
use crate::input::devices::{Gamepad, Key, Modifiers};
use crate::input::events::{Event, FrameInput, Input};
use crate::testing::gestures::{self, Frames, Made};
use crate::testing::script::DEFAULT_FRAME_TIME;
use crate::widgets::shell::unsupported_setup;

pub struct Headless<P: Program> {
    pub program: P,
    pub ui: Interface,
    pending: Vec<Event>,
    // Messages a test sends, applied in the next frame before the input's.
    sent: Vec<P::Message>,
    renderer: Option<Renderer>,
    closed: bool,
}

impl<P: Program> Headless<P> {
    // The program, in the supported setup.
    pub fn new(program: P) -> Self {
        let mut headless = Self {
            program,
            ui: Interface::load().expect("the interface's files can be read"),
            pending: Vec::new(),
            sent: Vec::new(),
            renderer: None,
            closed: false,
        };
        headless.ui.environment.scripted = true;
        headless.ui.performance = Some(Performance::without_latency("none in a test"));
        headless.run_frame();
        headless
    }

    // The program that `create` makes from the start, as a real run is, and
    // whose notices show on a test program's card.
    pub fn start(mut startup: Startup, create: impl FnOnce(&mut Startup) -> Result<P, String>) -> Self {
        let program = create(&mut startup).expect("the program couldn't start");
        let mut headless = Self::new(program);
        headless.ui.notices = startup.take_notices();
        headless.run_frame();
        headless
    }

    // The window's client area, the supported setup's.
    pub fn size(&self) -> Size {
        Size::new(WINDOW_WIDTH, WINDOW_HEIGHT)
    }

    // What the PerfBar measures from the next frame on, like stats that say
    // why there's no input latency at length.
    pub fn set_performance(&mut self, performance: Performance) -> &mut Self {
        self.ui.performance = Some(performance);
        self
    }

    // Has the frames be as a live run's that paces them at `rate` frames a
    // second, or as a run's that doesn't, for the PerfBar.
    pub fn set_pacer_rate(&mut self, rate: Option<f64>) -> &mut Self {
        self.ui.environment.pacer_rate = rate;
        self
    }

    // Has the frames be as a live run's in which NVIDIA Reflex started, for
    // its frame pacer, or didn't, as in a test, for the PerfBar.
    pub fn set_reflex(&mut self, reflex: bool) -> &mut Self {
        self.ui.environment.reflex = reflex;
        self
    }

    // Whether the program closed its window with Context::close.
    pub fn closed(&self) -> bool {
        self.closed
    }

    // The frames' deltas added up, as Ui::time has them: a 60th of a second
    // a frame, but for those of frame_input.
    pub fn time(&self) -> f64 {
        self.ui.time()
    }

    fn run_frame(&mut self) -> &mut Self {
        self.run_frame_of(DEFAULT_FRAME_TIME)
    }

    fn run_frame_of(&mut self, delta: f64) -> &mut Self {
        let mut events = std::mem::take(&mut self.pending);
        events.push(Event::Gamepad(Gamepad::default()));
        let sent = std::mem::take(&mut self.sent);
        let size = self.size();
        let input = FrameInput { delta, events };
        self.ui.frame(&mut self.program, &input, sent, size);
        self.take_requests();
        self
    }

    fn take_requests(&mut self) {
        for request in std::mem::take(&mut self.ui.requests) {
            match request {
                Request::Close => self.closed = true,
            }
        }
    }

    // Runs a frame with whatever input is pending.
    pub fn frame(&mut self) -> &mut Self {
        self.run_frame()
    }

    // Runs a frame of the page that a window shows instead of the program in
    // a setup that isn't supported, which says what the problems are, with
    // whatever input is pending, as the window does until its setup is
    // right.
    pub fn unsupported_frame(&mut self, problems: &[String]) -> &mut Self {
        let mut events = std::mem::take(&mut self.pending);
        events.push(Event::Gamepad(Gamepad::default()));
        let size = self.size();
        let input = FrameInput { delta: DEFAULT_FRAME_TIME, events };
        self.ui.frame_of(&unsupported_setup(problems), &input, size);
        self.take_requests();
        self
    }

    // Runs a frame with the input as it is, its delta and its events, after
    // whatever input is pending, like a frame at 100 a second, or a long
    // one.
    pub fn frame_input(&mut self, input: FrameInput) -> &mut Self {
        self.pending.extend(input.events);
        self.run_frame_of(input.delta)
    }

    pub fn frames(&mut self, count: usize) -> &mut Self {
        for _ in 0..count {
            self.run_frame();
        }
        self
    }

    // Runs frames for the seconds.
    pub fn wait(&mut self, seconds: f64) -> &mut Self {
        self.frames((seconds / DEFAULT_FRAME_TIME).ceil() as usize)
    }

    // Sends a message to the program, and runs the frame that applies it.
    pub fn send_message(&mut self, message: P::Message) -> &mut Self {
        self.sent.push(message);
        self.run_frame()
    }

    // The area of the widget with the name, in the last frame.
    pub fn area(&self, name: &str) -> Rect {
        match self.ui.widget(name) {
            Some(widget) => widget.area,
            None => {
                let names: Vec<&str> = self.ui.widgets().iter().map(|widget| widget.name.as_str()).collect();
                panic!("The last frame didn't show {name}. It showed: {}", names.join(", "));
            }
        }
    }

    // Whether the last frame showed a widget with the name.
    pub fn shows(&self, name: &str) -> bool {
        self.ui.widget(name).is_some()
    }

    pub fn label(&self, name: &str) -> Option<String> {
        self.ui.widget(name).and_then(|widget| widget.label.clone())
    }

    // What scripts save: the program's state and the interface's.
    pub fn state(&self) -> json::Value {
        crate::application::run::state(&self.program, &self.ui)
    }

    // Where the pointer is, as the last frame's input left it.
    pub fn pointer(&self) -> Point {
        self.ui.pointer().unwrap_or(Point::ZERO)
    }

    // The input as the events queued for the next frame will leave it, like
    // where they'll have moved the pointer.
    fn queued_input(&self) -> Input {
        let mut input = self.ui.input().clone();
        for event in &self.pending {
            input.apply(event);
        }
        input
    }

    // Queues made-up input for the next frame: moves of the pointer become
    // the mice's motion that takes it there.
    fn queue_made(&mut self, made: Vec<Made>) {
        let events = gestures::events(made, self.queued_input());
        self.pending.extend(events);
    }

    // Runs a frame for each of a gesture's frames, with its input.
    fn play(&mut self, gesture: Frames) -> &mut Self {
        for made in gesture {
            self.queue_made(made);
            self.run_frame();
        }
        self
    }

    // Queues the mice's motion that moves the pointer to the point, from
    // where the input queued before it leaves it, without running the frame,
    // for a test's own events around it, like a press.
    pub fn queue_move(&mut self, point: Point) -> &mut Self {
        self.queue_made(vec![Made::PointTo(point)]);
        self
    }

    pub fn move_point(&mut self, point: Point) -> &mut Self {
        self.play(vec![vec![Made::PointTo(point)]])
    }

    // Presses the key, and lets go of it the next frame.
    pub fn key(&mut self, key: Key) -> &mut Self {
        self.key_with(Modifiers::NONE, key)
    }

    // Presses the key with the modifiers, like Ctrl+S, and lets go of them.
    pub fn key_with(&mut self, modifiers: Modifiers, key: Key) -> &mut Self {
        self.play(gestures::key(modifiers, key, &[]))
    }

    // Presses the key and holds it, until release_key.
    pub fn hold(&mut self, key: Key) -> &mut Self {
        self.send(&[Event::KeyPressed(key)])
    }

    pub fn release_key(&mut self, key: Key) -> &mut Self {
        self.send(&[Event::KeyReleased(key)])
    }

    // Sends the events as they are, all in one frame.
    pub fn send(&mut self, events: &[Event]) -> &mut Self {
        self.pending.extend_from_slice(events);
        self.run_frame()
    }

    // Queues the events for the next frame without running it, unlike
    // send, so that a test can look at the very frame that reads them,
    // which frame runs.
    pub fn queue(&mut self, events: &[Event]) -> &mut Self {
        self.pending.extend_from_slice(events);
        self
    }

    // Draws the pointer, as a window's frames do while it keeps Windows'
    // cursor, in GameInput's cursor mode, which a test's frames don't, so that
    // what they draw is what a script captures, or stops drawing it, as a
    // window's frames do once it lets the cursor go.
    pub fn draw_pointer(&mut self, draws: bool) -> &mut Self {
        self.ui.keeps_cursor = draws;
        self.run_frame()
    }

    // Draws the last frame offscreen, as the window would, over white: the
    // program's 3D, then the interface. The first call prepares the program.
    pub fn render(&mut self, gpu: &mut Gpu) -> windows_core::Result<Image> {
        let size = self.size();
        let clear = [1.0; 4];
        let mut target = Offscreen::new(gpu, size.width as u32, size.height as u32, clear)?;
        let frame = target.begin()?;
        unsafe { frame.clear(clear) };
        if self.renderer.is_none() {
            self.program.prepare(gpu)?;
            self.renderer = Some(Renderer::new(gpu, &self.ui.fonts, &self.ui.pointer_sprite)?);
        }
        self.program.render(gpu, &frame)?;
        self.renderer.as_mut().unwrap().draw(gpu, &frame, &self.ui.draw)?;
        target.finish(gpu, frame)
    }
}
