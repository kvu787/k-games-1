// Runs a program's frames without a window, for tests. See README.md.

use graphics::{Gpu, Image, Offscreen};

use crate::application::performance::Performance;
use crate::application::program::{Program, Startup};
use crate::core::interface::{Interface, Request};
use crate::design::tokens::{SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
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
    // Applied in the next frame, before the input's.
    sent: Vec<P::Message>,
    renderer: Option<Renderer>,
    closed: bool,
}

impl<P: Program> Headless<P> {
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

    // As a real run starts, with its notices.
    pub fn start(mut startup: Startup, create: impl FnOnce(&mut Startup) -> Result<P, String>) -> Self {
        let program = create(&mut startup).expect("the program couldn't start");
        let mut headless = Self::new(program);
        headless.ui.notices = startup.take_notices();
        headless.run_frame();
        headless
    }

    pub fn size(&self) -> Size {
        Size::new(WINDOW_WIDTH, WINDOW_HEIGHT)
    }

    pub fn set_performance(&mut self, performance: Performance) -> &mut Self {
        self.ui.performance = Some(performance);
        self
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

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

    pub fn frame(&mut self) -> &mut Self {
        self.run_frame()
    }

    // Runs a frame of the page that a window shows in a setup that isn't
    // supported.
    pub fn unsupported_frame(&mut self, problems: &[String]) -> &mut Self {
        let mut events = std::mem::take(&mut self.pending);
        events.push(Event::Gamepad(Gamepad::default()));
        let size = self.size();
        let input = FrameInput { delta: DEFAULT_FRAME_TIME, events };
        self.ui.frame_of(&unsupported_setup(problems), &input, size);
        self.take_requests();
        self
    }

    // Runs a frame with a delta of the test's own, after the queued input.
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

    pub fn wait(&mut self, seconds: f64) -> &mut Self {
        self.frames((seconds / DEFAULT_FRAME_TIME).ceil() as usize)
    }

    pub fn send_message(&mut self, message: P::Message) -> &mut Self {
        self.sent.push(message);
        self.run_frame()
    }

    pub fn area(&self, name: &str) -> Rect {
        match self.ui.widget(name) {
            Some(widget) => widget.area,
            None => {
                let names: Vec<&str> = self.ui.widgets().iter().map(|widget| widget.name.as_str()).collect();
                panic!("The last frame didn't show {name}. It showed: {}", names.join(", "));
            }
        }
    }

    pub fn shows(&self, name: &str) -> bool {
        self.ui.widget(name).is_some()
    }

    pub fn label(&self, name: &str) -> Option<String> {
        self.ui.widget(name).and_then(|widget| widget.label.clone())
    }

    pub fn state(&self) -> json::Value {
        crate::application::run::state(&self.program, &self.ui)
    }

    pub fn pointer(&self) -> Point {
        self.ui.pointer().unwrap_or(Point::ZERO)
    }

    // As the queued events will leave it.
    fn queued_input(&self) -> Input {
        let mut input = self.ui.input().clone();
        for event in &self.pending {
            input.apply(event);
        }
        input
    }

    fn queue_made(&mut self, made: Vec<Made>) {
        let events = gestures::events(made, self.queued_input());
        self.pending.extend(events);
    }

    fn play(&mut self, gesture: Frames) -> &mut Self {
        for made in gesture {
            self.queue_made(made);
            self.run_frame();
        }
        self
    }

    // Queues the mice's motion that takes the pointer to the point from where
    // the input queued before it leaves it.
    pub fn queue_move(&mut self, point: Point) -> &mut Self {
        self.queue_made(vec![Made::PointTo(point)]);
        self
    }

    pub fn move_point(&mut self, point: Point) -> &mut Self {
        self.play(vec![vec![Made::PointTo(point)]])
    }

    // Runs two frames, the second with the release.
    pub fn key(&mut self, key: Key) -> &mut Self {
        self.key_with(Modifiers::NONE, key)
    }

    pub fn key_with(&mut self, modifiers: Modifiers, key: Key) -> &mut Self {
        self.play(gestures::key(modifiers, key, &[]))
    }

    // Until release_key.
    pub fn hold(&mut self, key: Key) -> &mut Self {
        self.send(&[Event::KeyPressed(key)])
    }

    pub fn release_key(&mut self, key: Key) -> &mut Self {
        self.send(&[Event::KeyReleased(key)])
    }

    // All in one frame.
    pub fn send(&mut self, events: &[Event]) -> &mut Self {
        self.pending.extend_from_slice(events);
        self.run_frame()
    }

    // For `frame` to run.
    pub fn queue(&mut self, events: &[Event]) -> &mut Self {
        self.pending.extend_from_slice(events);
        self
    }

    // As a window's frames do while it keeps Windows' cursor.
    pub fn draw_pointer(&mut self, draws: bool) -> &mut Self {
        self.ui.keeps_cursor = draws;
        self.run_frame()
    }

    // Draws the last frame offscreen, in the screen's pixels. The first call
    // prepares the program.
    pub fn render(&mut self, gpu: &mut Gpu) -> windows_core::Result<Image> {
        let size = self.size();
        let clear = [1.0; 4];
        let mut target = Offscreen::new(gpu, size.width as u32 * SCALE, size.height as u32 * SCALE, clear)?;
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
