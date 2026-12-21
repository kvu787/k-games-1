// Runs a program's frames without a window, for tests: input that the test
// makes up, on a fixed clock, through the same interface as a real run, so
// that presses land on the cards' real layout. DirectWrite lays text out
// without a GPU. A test that wants to see a frame draws it offscreen with
// `render`.
//
// Each input method runs its input's frames, as if the user did it at 60
// frames a second, and returns the harness, so that a test reads like what
// it does:
//
//     let mut app = Headless::new(program);
//     app.click("Save").key(Key::F9);
//     assert_eq!(app.ui.theme().kind, ThemeKind::Dark);
//
// Most run one frame, whose output came from their input. A gesture runs one
// for each of its frames: a click or a key two, the second with the
// releases, and a drag one for its press, each of its steps, and its
// release. So a test of what a press does on its very frame presses with
// `press` or `hold`, or queues the events and runs `frame`, and asserts on
// that frame, as one after a gesture sees its last frame.
//
// The frame shows all that the input did: a click's press opens a popup
// whose items the next input can point at, and a message's every effect is
// in the frame that applies it.

use graphics::{Frame, Gpu, Image, Offscreen};

use crate::application::performance::Performance;
use crate::application::program::{Program, Startup};
use crate::core::interface::{Interface, Request};
use crate::core::tree::Tree;
use crate::design::theme::ThemeKind;
use crate::design::tokens::{SCALE, WINDOW_HEIGHT, WINDOW_WIDTH};
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::renderer::Renderer;
use crate::drawing::text::Fonts;
use crate::input::devices::{Gamepad, Key, Modifiers, MouseButton};
use crate::input::events::{Event, FrameInput, moved_pointer};
use crate::testing::gestures::{self, Frames, Made};
use crate::testing::script::DEFAULT_FRAME_TIME;
use crate::widgets::shell::unsupported_setup;

// The pixel of an image that Headless::render drew, in the screen's pixels,
// under the middle of the frame's logical pixel at x and y, for checking
// what's drawn where the layout put it.
pub fn logical_pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let screen = |at: u32| ((at as f32 + 0.5) * SCALE) as u32;
    image.pixel(screen(x), screen(y))
}

// The screen's pixels that a logical rectangle covers in an image that
// Headless::render drew, a row at a time, for checking all that's drawn in
// part of the frame.
pub fn screen_pixels(area: Rect) -> impl Iterator<Item = (u32, u32)> {
    let area = area.scale(SCALE).round();
    let (left, right) = (area.x.max(0.0) as u32, area.right().max(0.0) as u32);
    (area.y.max(0.0) as u32..area.bottom().max(0.0) as u32).flat_map(move |y| (left..right).map(move |x| (x, y)))
}

pub struct Headless<P: Program> {
    pub program: P,
    pub ui: Interface,
    // The tree the last frame showed, which the next frame's input is on.
    shown: Option<Tree<P::Message>>,
    frame: u64,
    pending: Vec<Event>,
    // Messages a test sends, applied in the next frame before the input's.
    sent: Vec<P::Message>,
    gamepad: Gamepad,
    renderer: Option<Renderer>,
    // A window of a size other than the supported setup's, like a test's of
    // the unsupported setup.
    custom_size: Option<Size>,
    closed: bool,
}

impl<P: Program> Headless<P> {
    // The program, in the light theme, in the supported setup.
    pub fn new(program: P) -> Self {
        Self::with_theme(program, ThemeKind::Light)
    }

    pub fn with_theme(program: P, theme: ThemeKind) -> Self {
        let fonts = Fonts::new().expect("DirectWrite couldn't start");
        let mut headless = Self {
            program,
            ui: Interface::new(fonts, theme),
            shown: None,
            frame: 0,
            pending: Vec::new(),
            sent: Vec::new(),
            gamepad: Gamepad::default(),
            renderer: None,
            custom_size: None,
            closed: false,
        };
        headless.ui.environment.scripted = true;
        // Frames would wait for vertical sync, as a real run's start out.
        headless.ui.environment.vertical_sync = true;
        headless.ui.performance = Some(Performance::without_latency("none in a test"));
        headless.run_frame();
        headless
    }

    // The program that `create` makes from the start, in the theme that its
    // settings say, as a real run is, and whose notices show under its app
    // bar.
    pub fn start(mut startup: Startup, create: impl FnOnce(&mut Startup) -> Result<P, String>) -> Self {
        let program = create(&mut startup).expect("the program couldn't start");
        let mut headless = Self::with_theme(program, startup.common.theme);
        headless.ui.notices = startup.take_notices();
        headless.run_frame();
        headless
    }

    // A program in a window of the size, without a PerfBar, like the
    // unsupported setup's in a test.
    pub fn with_size(program: P, theme: ThemeKind, size: Size) -> Self {
        let mut headless = Self::with_theme(program, theme);
        headless.custom_size = Some(size);
        headless.ui.performance = None;
        headless.run_frame();
        headless
    }

    pub fn size(&self) -> Size {
        self.custom_size.unwrap_or(Size::new(WINDOW_WIDTH, WINDOW_HEIGHT))
    }

    // Whether frames would wait for vertical sync, which a test's frames
    // start with, as a real run's do, and Ctrl+Shift+Alt+F10 switches.
    pub fn vertical_sync(&self) -> bool {
        self.ui.vertical_sync()
    }

    // Whether the program closed its window with Context::close.
    pub fn closed(&self) -> bool {
        self.closed
    }

    pub fn frame_number(&self) -> u64 {
        self.frame
    }

    // The frames' deltas added up, as Ui::time has them: a 60th of a second
    // a frame, but for those of frame_input.
    pub fn time(&self) -> f64 {
        self.ui.time()
    }

    // How many messages the last frame applied, counting those that
    // messages sent in turn.
    pub fn messages_applied(&self) -> usize {
        self.ui.messages_applied
    }

    fn run_frame(&mut self) -> &mut Self {
        self.run_frame_of(DEFAULT_FRAME_TIME)
    }

    fn run_frame_of(&mut self, delta: f64) -> &mut Self {
        self.frame += 1;
        let mut events = std::mem::take(&mut self.pending);
        events.push(Event::Gamepad(self.gamepad));
        let sent = std::mem::take(&mut self.sent);
        let size = self.size();
        let input = FrameInput { delta, events };
        self.ui.frame(&mut self.program, &mut self.shown, &input, sent, size);
        self.take_requests();
        self
    }

    fn take_requests(&mut self) {
        for request in std::mem::take(&mut self.ui.requests) {
            match request {
                // The environment already switched when the request was
                // made, so the frame that asked says the new setting; a
                // window would switch its presenter here.
                Request::ToggleVerticalSync => {}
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
    // right. The program's tree is gone meanwhile, as it is for the window.
    pub fn unsupported_frame(&mut self, problems: &[String]) -> &mut Self {
        self.frame += 1;
        let mut events = std::mem::take(&mut self.pending);
        events.push(Event::Gamepad(self.gamepad));
        let size = self.size();
        let input = FrameInput { delta: DEFAULT_FRAME_TIME, events };
        self.shown = None;
        self.ui.frame_of(&unsupported_setup::<P::Message>(problems), &input, size);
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

    // Sends a message to the program, as a widget would, and runs the frame
    // that applies it.
    pub fn send_message(&mut self, message: P::Message) -> &mut Self {
        self.sent.push(message);
        self.run_frame()
    }

    // Queues a message for the next frame without running it, so that
    // several go in one frame.
    pub fn queue_message(&mut self, message: P::Message) -> &mut Self {
        self.sent.push(message);
        self
    }

    // The area of the widget with the name, in the last frame.
    pub fn target(&self, name: &str) -> Rect {
        match self.ui.target(name) {
            Some(target) => target.rect,
            None => {
                let names: Vec<&str> = self.ui.targets().iter().filter(|target| target.listed).map(|target| target.name.as_str()).collect();
                panic!("The last frame didn't show {name}. It showed: {}", names.join(", "));
            }
        }
    }

    pub fn has_target(&self, name: &str) -> bool {
        self.ui.target(name).is_some()
    }

    pub fn label(&self, name: &str) -> Option<String> {
        self.ui.target(name).and_then(|target| target.label.clone())
    }

    pub fn is_enabled(&self, name: &str) -> bool {
        self.ui.target(name).is_some_and(|target| target.enabled)
    }

    // What scripts save: the program's state and the interface's.
    pub fn state(&self) -> json::Value {
        crate::application::run::state(&self.program, &self.ui)
    }

    // Where the pointer is, as the last frame's input left it.
    pub fn pointer(&self) -> Point {
        self.ui.pointer().unwrap_or(Point::ZERO)
    }

    // Where the pointer will be once the input queued for the next frame
    // moves it.
    fn queued_pointer(&self) -> Option<Point> {
        let size = self.size();
        self.pending.iter().fold(self.ui.pointer(), |pointer, event| match event {
            Event::MouseMoved { x, y } => Some(moved_pointer(pointer, *x, *y, size)),
            Event::PointerPlaced(at) | Event::PointerMoved(at) => Some(moved_pointer(Some(*at), 0.0, 0.0, size)),
            Event::ButtonPressed(_) | Event::ButtonReleased(_) | Event::Wheel(_) => Some(pointer.unwrap_or_else(|| moved_pointer(None, 0.0, 0.0, size))),
            _ => pointer,
        })
    }

    // Queues made-up input for the next frame: moves of the pointer become
    // the mice's motion that takes it there.
    fn queue_made(&mut self, made: Vec<Made>) {
        let events = gestures::events(made, self.queued_pointer(), self.size());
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

    // Moves the pointer to the middle of the widget.
    pub fn move_to(&mut self, name: &str) -> &mut Self {
        let point = self.target(name).center();
        self.move_point(point)
    }

    pub fn move_point(&mut self, point: Point) -> &mut Self {
        self.play(vec![vec![Made::PointTo(point)]])
    }

    // Presses the left button on the widget, and holds it.
    pub fn press(&mut self, name: &str) -> &mut Self {
        let point = self.target(name).center();
        self.press_point(point)
    }

    pub fn press_point(&mut self, point: Point) -> &mut Self {
        self.press_button(point, MouseButton::Left)
    }

    pub fn press_button(&mut self, point: Point, button: MouseButton) -> &mut Self {
        self.play(gestures::press(point, button))
    }

    pub fn release(&mut self) -> &mut Self {
        self.release_button(MouseButton::Left)
    }

    pub fn release_button(&mut self, button: MouseButton) -> &mut Self {
        self.send(&[Event::ButtonReleased(button)])
    }

    // A press on the widget, and its release the next frame.
    pub fn click(&mut self, name: &str) -> &mut Self {
        let point = self.target(name).center();
        self.click_point(point)
    }

    pub fn click_point(&mut self, point: Point) -> &mut Self {
        self.play(gestures::click(point, MouseButton::Left))
    }

    // A right press and its release, which asks for a context menu.
    pub fn right_click(&mut self, name: &str) -> &mut Self {
        let point = self.target(name).center();
        self.play(gestures::click(point, MouseButton::Right))
    }

    pub fn double_click(&mut self, name: &str) -> &mut Self {
        let point = self.target(name).center();
        self.play(gestures::double_click(point))
    }

    // Presses at one point, moves to the other over `steps` frames, and lets
    // go there.
    pub fn drag(&mut self, from: Point, to: Point, steps: usize) -> &mut Self {
        self.drag_button(from, to, steps, MouseButton::Left)
    }

    pub fn drag_button(&mut self, from: Point, to: Point, steps: usize, button: MouseButton) -> &mut Self {
        self.play(gestures::drag(from, to, steps, button))
    }

    // Turns the wheel over the widget, by notches, up for more than 0.
    pub fn scroll(&mut self, name: &str, notches: f32) -> &mut Self {
        let point = self.target(name).center();
        self.scroll_point(point, notches)
    }

    pub fn scroll_point(&mut self, point: Point, notches: f32) -> &mut Self {
        self.play(gestures::scroll(point, notches))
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

    // Types the text, all in one frame, with the keys that type it on a US
    // keyboard: each character's key, with Shift if it needs it, and a Shift
    // that the test holds still held after. A character that no key types
    // fails the test.
    pub fn type_text(&mut self, text: &str) -> &mut Self {
        let typed = gestures::type_text(text, self.ui.input().key_down(Key::SHIFT)).unwrap_or_else(|error| panic!("{error}"));
        self.send(&typed)
    }

    pub fn set_gamepad(&mut self, gamepad: Gamepad) -> &mut Self {
        self.gamepad = gamepad;
        self.run_frame()
    }

    // Takes the pointer away, as a window's frames do while it doesn't keep
    // Windows' cursor, like once focus went, or brings it back, and runs a
    // frame.
    pub fn pointer_away(&mut self, away: bool) -> &mut Self {
        self.ui.set_pointer_away(away);
        self.run_frame()
    }

    // Draws the pointer, as a window's frames do while it keeps Windows'
    // cursor, which a test's frames don't, so that what they draw is what a
    // script captures, or stops drawing it, as a window's frames do once it
    // lets the cursor go.
    pub fn draw_pointer(&mut self, draws: bool) -> &mut Self {
        self.ui.draws_pointer = draws;
        self.run_frame()
    }

    // Draws the last frame offscreen, as the window would, with the
    // program's 3D, in the screen's pixels, SCALE of them in each of the
    // frame's logical pixels. The first call prepares the program.
    pub fn render(&mut self, gpu: &mut Gpu) -> windows_core::Result<Image> {
        let size = self.size();
        let background = self.ui.theme().background;
        let clear = [background.r, background.g, background.b, 1.0];
        let (width, height) = ((size.width * SCALE).round() as u32, (size.height * SCALE).round() as u32);
        let mut target = Offscreen::new(gpu, width, height, clear)?;
        let frame = target.begin()?;
        unsafe { frame.clear(clear) };
        self.record(gpu, &frame)?;
        target.finish(gpu, frame)
    }

    // Records the last frame's drawing into a frame of the caller's, as
    // the window would draw it over the theme's background: the program's
    // 3D, then the interface. For drawing a frame into a target that's kept
    // from frame to frame, like a benchmark's. The first call prepares the
    // program.
    pub fn record(&mut self, gpu: &mut Gpu, frame: &Frame) -> windows_core::Result<()> {
        if self.renderer.is_none() {
            self.program.prepare(gpu)?;
            self.renderer = Some(Renderer::new(gpu)?);
        }
        self.program.render(gpu, frame)?;
        self.renderer.as_mut().unwrap().draw(gpu, frame, &self.ui.draw, &mut self.ui.fonts)
    }
}
