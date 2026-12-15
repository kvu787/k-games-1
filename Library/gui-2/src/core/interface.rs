// The interface's frame machinery. A frame takes its input in steps, in the
// order it happened, one for each event that does something, like a press, a
// key or the wheel (see `Input::steps`), so that each event sees the state
// that the events before it left, as a Win32 window's messages do. A step:
// the program says what the step's input means, as messages, and the messages
// are applied, and those they send in turn, until none are left. Then the
// program describes what the frame shows, from the state that its steps left,
// which is drawn. So a frame shows all that its input did. Every step sees the
// frame's time, and the frame's delta comes in its last step, after its
// events.
//
// Widgets may be named, like "InfoCard" or "InfoCard/3". A name is what
// scripts and tests point at and check: the interface lists every named widget
// that the frame shows, with its area and what it says.

use std::collections::VecDeque;
use std::ops::Deref;

use crate::application::pacer::{FramePacer, Pacing};
use crate::application::program::{Notice, Program};
use crate::core::tree::{Draw, Element, Tree};
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::painter::{DrawList, Painter};
use crate::drawing::text::Fonts;
use crate::input::devices::{Gamepad, Key, Modifiers, MouseButton};
use crate::input::events::{Event, FrameInput, Input};
use crate::platform::cursor::CursorMode;
use crate::widgets::buttons::{BarButton, ButtonSprites};
use crate::widgets::pointer::{PointerSprite, cursor_path};

// What the program runs on, for its bars and its title.
#[derive(Clone, Debug, Default)]
pub struct Environment {
    // Like "NVIDIA GeForce RTX 5090 Laptop GPU".
    pub gpu: String,
    // The display's identifier, like "CVVNY2", and its model.
    pub display: String,
    pub display_name: String,
    // The rate that the pacers keep frames to, in frames a second, in a run
    // that can pace them: one in the foreground, not scripted or with
    // --no-activate, on a display whose refresh rate is known. That's
    // NVIDIA's cap, 115 at the 119.998 Hz that Windows says the 120 Hz
    // displays here run at (see application/pacer.rs).
    pub pacer_rate: Option<f64>,
    // Whether NVIDIA Reflex started, for its frame pacer, in a run that can
    // pace: not without NVIDIA's driver or GPU, or once the driver failed a
    // call (see application/reflex.rs).
    pub reflex: bool,
    // Which frame pacer is switched on, KGames' as every run starts, which
    // Ctrl+Shift+Alt+F9 switches, even in a run that doesn't pace.
    pub frame_pacer: FramePacer,
    // Which cursor points, which Ctrl+Shift+Alt+F11 and the PerfBar's button
    // switch.
    pub cursor_mode: CursorMode,
    // Whether input comes from a script instead of the user.
    pub scripted: bool,
}

// What a program asks of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Close,
}

// A named widget that the last frame showed, which scripts and tests point at
// and check.
#[derive(Clone, Debug)]
pub struct Shown {
    pub name: String,
    // Like "Card" or "Text".
    pub kind: &'static str,
    // Its rectangle, as much of it as is in the program's part of the window.
    pub area: Rect,
    // What it says.
    pub label: Option<String>,
}

// The most messages a step of a frame's input applies, counting those that
// messages send in turn, before it gives up on a chain that never ends. Per
// step, as a frame can have any number of steps, like a burst of wheel
// readings after a long stall, each with its own messages, which all settle.
const MOST_MESSAGES: usize = 10_000;

pub struct Interface {
    pub(crate) fonts: Fonts,
    // What the pointer looks like, from cursor.aseprite, which the renderer
    // draws it with.
    pub(crate) pointer_sprite: PointerSprite,
    // What the PerfBar's buttons look like, from their .aseprite files.
    pub(crate) button_sprites: ButtonSprites,
    pub(crate) draw: DrawList,
    pub(crate) input: Input,
    size: Size,
    // The named widgets that the last frame showed, in the order they draw.
    shown: Vec<Shown>,
    pub(crate) environment: Environment,
    pub(crate) requests: Vec<Request>,
    // The notices, which a test program's card says.
    pub(crate) notices: Vec<Notice>,
    // What the PerfBar along the top of the window shows, which every
    // program's window has, and a test's window of a size of its own
    // doesn't.
    pub(crate) performance: Option<crate::application::performance::Performance>,
    // Whether the window keeps Windows' cursor as the frame runs, as a window
    // does while it has focus if its frames read GameInput's mice, and not a
    // script's or a test's, whose captures never showed Windows' cursor. The
    // frame draws the pointer then in GameInput's cursor mode, where Windows'
    // cursor is hidden, and not in Windows', where Windows draws its own.
    pub(crate) keeps_cursor: bool,
    // Whether the step running is its frame's last, which has the frame's
    // delta.
    last_step: bool,
}

impl Interface {
    // Reads what it draws with from their files, the pixel font, the pointer
    // and the PerfBar's buttons, or says which of them can't be read, and why.
    pub(crate) fn load() -> Result<Self, String> {
        let fonts = Fonts::new().map_err(|error| format!("Couldn't read the pixel font: {error}"))?;
        let pointer_sprite = PointerSprite::load(&cursor_path()).map_err(|error| format!("Couldn't read the pointer: {error}"))?;
        let button_sprites = ButtonSprites::load(&fonts).map_err(|error| format!("Couldn't read the buttons: {error}"))?;
        Ok(Self {
            fonts,
            pointer_sprite,
            button_sprites,
            draw: DrawList::default(),
            input: Input::default(),
            size: Size::default(),
            shown: Vec::new(),
            environment: Environment::default(),
            requests: Vec::new(),
            notices: Vec::new(),
            performance: None,
            keeps_cursor: false,
            last_step: true,
        })
    }

    // Runs a frame of the program: its input in steps, then the drawing of
    // what the program shows after them. `sent` are messages from outside,
    // like a test's, applied in the first step, before the input's.
    pub(crate) fn frame<P: Program>(&mut self, program: &mut P, input: &FrameInput, mut sent: Vec<P::Message>, size: Size) {
        self.run_steps(input, size, |interface| {
            let mut messages = std::mem::take(&mut sent);
            messages.extend(program.input(&Ui { inner: interface }));
            interface.apply(program, messages);
        });
        let tree = program.view(&Ui { inner: self });
        self.show(&tree);
    }

    // Runs a frame of a tree that isn't a program's, like the unsupported
    // setup's: the interface's own key and buttons, in steps, and drawing.
    pub(crate) fn frame_of(&mut self, tree: &Tree, input: &FrameInput, size: Size) {
        self.run_steps(input, size, |_| {});
        self.show(tree);
    }

    // Starts a frame, a program's or the error page's alike, and runs its
    // steps: each step's input, the interface's own shortcuts,
    // Ctrl+Shift+Alt+F11 and Ctrl+Shift+Alt+F9, and buttons, and then what
    // `step` does. Once a step closes the window, with the PerfBar's button
    // or Context::close, the frame's later steps don't happen: their input
    // came after the program closed, and mustn't change what it closed with.
    // The frame's time is the frames' deltas added up, which every step sees,
    // and the PerfBar takes what's known about the frames presented so far,
    // so that it goes on measuring whatever the window shows.
    fn run_steps(&mut self, input: &FrameInput, size: Size, mut step: impl FnMut(&mut Interface)) {
        no_platform_shortcut(self.input.modifiers(), &input.events);
        let time = self.input.time + input.delta.max(0.0);
        self.size = size;
        self.input.resize(size);
        self.requests.clear();
        if let Some(performance) = &mut self.performance {
            performance.frame_started(time);
            performance.update();
        }
        let delta = input.delta.max(0.0) as f32;
        let steps = self.input.steps(&input.events);
        let last = steps.len() - 1;
        for (index, events) in steps.into_iter().enumerate() {
            self.last_step = index == last;
            self.input.begin(time, events);
            self.input.delta = if self.last_step { delta } else { 0.0 };
            if self.input.cursor_shortcut() {
                self.toggle_cursor_mode();
            }
            if self.input.pacer_shortcut() {
                self.next_frame_pacer();
            }
            self.press_bar_button();
            step(self);
            if self.requests.contains(&Request::Close) {
                break;
            }
        }
    }

    // Acts on the PerfBar's button that the left mouse button went down on in
    // this step, if it went down on one, where the pointer was then. That's
    // all a button does: no hover, no pressed look, and nothing on release.
    // The press is the button's, so the program gets neither it nor its
    // release.
    fn press_bar_button(&mut self) {
        if self.performance.is_none() || !self.input.button_pressed(MouseButton::Left) {
            return;
        }
        let Some(at) = self.input.pointer else {
            return;
        };
        let Some(button) = BarButton::ALL.into_iter().find(|button| button.rect(&self.fonts, self.size.width).contains(at)) else {
            return;
        };
        self.input.take_press(MouseButton::Left);
        match button {
            BarButton::Cursor => self.toggle_cursor_mode(),
            BarButton::Close => self.requests.push(Request::Close),
        }
    }

    // Applies a step's messages, and those they send, until none are left. A
    // chain that doesn't settle is a bug, and stops the program rather than
    // hiding or dropping what's queued behind it.
    fn apply<P: Program>(&mut self, program: &mut P, messages: Vec<P::Message>) {
        let mut queue: VecDeque<P::Message> = messages.into_iter().collect();
        let mut applied = 0;
        while let Some(message) = queue.pop_front() {
            assert!(applied < MOST_MESSAGES, "the step stopped after {MOST_MESSAGES} messages: a message sends messages without end");
            applied += 1;
            program.update(message, &mut Context { inner: self, queue: &mut queue });
        }
    }

    // Shows the tree: lists its named widgets, and draws it, with the PerfBar
    // and the pointer over it.
    fn show(&mut self, tree: &Tree) {
        let bounds = self.bounds();
        self.shown.clear();
        self.list(&tree.elements, bounds);
        if self.performance.is_some() {
            self.list_bar_buttons();
        }
        self.draw.clear(self.size);
        self.draw.push_clip(bounds);
        self.draw_elements(&tree.elements);
        self.draw.pop_clip();
        if self.performance.is_some() {
            self.perf_bar();
        }
        // The pointer, over everything.
        if self.keeps_cursor
            && self.environment.cursor_mode == CursorMode::GameInput
            && let Some(at) = self.input.pointer
        {
            self.draw.draw_pointer(at);
        }
    }

    fn list(&mut self, elements: &[Element], bounds: Rect) {
        for element in elements {
            if let Some(name) = &element.name {
                self.shown.push(Shown {
                    name: name.clone(),
                    kind: element.widget.kind(),
                    area: element.rect.intersect(bounds),
                    label: element.label.clone().or_else(|| element.widget.label()),
                });
            }
            self.list(&element.children, bounds);
        }
    }

    // Lists the PerfBar's buttons, which are the library's, after the
    // program's widgets, as they draw over them.
    fn list_bar_buttons(&mut self) {
        for button in BarButton::ALL {
            self.shown.push(Shown {
                name: button.name().to_string(),
                kind: "BarButton",
                area: button.rect(&self.fonts, self.size.width),
                label: None,
            });
        }
    }

    // Draws each element, and its children over it.
    fn draw_elements(&mut self, elements: &[Element]) {
        for element in elements {
            element.widget.draw(&mut Draw { ui: self, rect: element.rect });
            self.draw_elements(&element.children);
        }
    }

    // Switches the cursor's mode, as Ctrl+Shift+Alt+F11 and the PerfBar's
    // button do. The frame is drawn in the new mode, which the window takes
    // on before it's presented, but every frame's mouse input is read in one
    // mode, the one it starts in (see input/reader.rs), so the new mode reads
    // the next frame's.
    fn toggle_cursor_mode(&mut self) {
        self.environment.cursor_mode = self.environment.cursor_mode.other();
    }

    // Switches to the next frame pacer, as Ctrl+Shift+Alt+F9 does: from none
    // to KGames', to Reflex's, and back to none. The frame's PerfBar says the
    // new one, but the frame has started already, so the new one starts the
    // next frame. The PerfBar's late frames start over, so that they count
    // only those that KGames' pacer paced since.
    fn next_frame_pacer(&mut self) {
        self.environment.frame_pacer = self.environment.frame_pacer.next();
        if let Some(performance) = &mut self.performance {
            performance.clear_late();
        }
    }

    // The window's client area.
    pub fn size(&self) -> Size {
        self.size
    }

    // The part of the client area that the program has: all of it, under the
    // PerfBar along its top.
    pub fn bounds(&self) -> Rect {
        let top = self.content_top();
        Rect::new(0.0, top, self.size.width, (self.size.height - top).max(0.0))
    }

    // Where the program's part of the window starts: under the PerfBar and
    // the line under it, or at the top without one.
    pub fn content_top(&self) -> f32 {
        if self.performance.is_some() { crate::widgets::shell::content_top(&self.fonts) } else { 0.0 }
    }

    // What paces the frames: the frame pacer that's switched on, at the cap
    // that it keeps them to, in a run that can pace them, or nothing.
    pub fn pacing(&self) -> Pacing {
        let Some(rate) = self.environment.pacer_rate else {
            return Pacing::Off;
        };
        match self.environment.frame_pacer {
            FramePacer::Off => Pacing::Off,
            FramePacer::KGames => Pacing::KGames(rate),
            FramePacer::Reflex if self.environment.reflex => Pacing::Reflex(rate),
            FramePacer::Reflex => Pacing::NoReflex,
        }
    }

    // Which frame pacer is switched on, which Ctrl+Shift+Alt+F9 switches, even
    // in a run that doesn't pace.
    pub fn frame_pacer(&self) -> FramePacer {
        self.environment.frame_pacer
    }

    // Which cursor points.
    pub fn cursor_mode(&self) -> CursorMode {
        self.environment.cursor_mode
    }

    // Seconds since the program started: the frames' deltas added up, which
    // come at a fixed rate for scripts and tests.
    pub fn time(&self) -> f64 {
        self.input.time
    }

    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    pub fn input(&self) -> &Input {
        &self.input
    }

    pub fn gamepad(&self) -> &Gamepad {
        &self.input.gamepad
    }

    // Seconds since the last frame, in a frame's last step, and 0 in the
    // steps before it, so that a simulation moves once a frame, after its
    // events.
    pub fn delta(&self) -> f32 {
        self.input.delta
    }

    // Whether this is the frame's last step, which has the frame's delta, after
    // all of the frame's input: for what a program does once a frame, like
    // reading the devices' readings itself (see Startup::devices), which
    // come once a frame.
    pub fn last_step(&self) -> bool {
        self.last_step
    }

    pub fn pointer(&self) -> Option<Point> {
        self.input.pointer
    }

    // Shift, Ctrl and Alt, as they're held.
    pub fn modifiers(&self) -> Modifiers {
        self.input.modifiers()
    }

    // Whether the key was pressed in this step.
    pub fn key_pressed(&self, key: Key) -> bool {
        self.input.key_pressed(key)
    }

    // Whether the key was pressed with exactly these modifiers, like Ctrl+S.
    pub fn shortcut(&self, modifiers: Modifiers, key: Key) -> bool {
        self.input.modifiers() == modifiers && self.key_pressed(key)
    }

    pub(crate) fn painter(&mut self) -> Painter<'_> {
        Painter {
            list: &mut self.draw,
            fonts: &self.fonts,
        }
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    // What the last frame drew, which tests read, and draw on the CPU.
    pub fn draw_list(&self) -> &DrawList {
        &self.draw
    }

    // The notices, which a test program's card says.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    // The named widgets that the last frame showed.
    pub fn widgets(&self) -> &[Shown] {
        &self.shown
    }

    // The first of the last frame's widgets with the name, as the state
    // lists it if the name is used twice.
    pub fn widget(&self, name: &str) -> Option<&Shown> {
        self.shown.iter().find(|widget| widget.name == name)
    }

    // What scripts save and check of the interface.
    pub fn state(&self) -> json::Value {
        use json::Value;
        let area = |rect: Rect| Value::from(vec![rect.x as f64, rect.y as f64, rect.width as f64, rect.height as f64]);
        let mut widgets: Vec<(String, Value)> = Vec::new();
        for widget in &self.shown {
            if widgets.iter().any(|(name, _)| *name == widget.name) {
                continue;
            }
            let mut members = vec![("Area".to_string(), area(widget.area)), ("Kind".to_string(), Value::from(widget.kind))];
            if let Some(label) = &widget.label {
                members.push(("Label".to_string(), Value::from(label.as_str())));
            }
            widgets.push((widget.name.clone(), Value::Object(members)));
        }
        let pointer = self.input.pointer.map_or(Value::Null, |point| Value::from(vec![point.x as f64, point.y as f64]));
        Value::Object(vec![
            ("Size".to_string(), Value::from(vec![self.size.width as f64, self.size.height as f64])),
            ("FramePacer".to_string(), Value::from(self.environment.frame_pacer.name())),
            ("CursorMode".to_string(), Value::from(self.environment.cursor_mode.name())),
            ("MouseSensitivity".to_string(), Value::Number(self.input.mouse_sensitivity())),
            ("Pointer".to_string(), pointer),
            ("Widgets".to_string(), Value::Object(widgets)),
        ])
    }
}

// The platform's shortcut, Ctrl+Shift+Alt+F12, which quits, never reaches the
// interface, whoever made the frame's events: the reader takes F12's press
// while Ctrl, Shift and Alt are held, and scripts can't press it. `held` are
// the modifiers held as the frame starts. F12 is otherwise a key like any
// other.
fn no_platform_shortcut(mut held: Modifiers, events: &[Event]) {
    for event in events {
        if let Some(shortcut) = event.shortcut(held)
            && shortcut.platform().is_some()
        {
            let name = shortcut.name();
            panic!("{name} is the platform's, and never reaches the interface, but the frame's events pressed it");
        }
        held = event.modifiers_after(held);
    }
}

// What a program's `view` and `input` see of the interface: the frame as it
// stands, which they read and don't change, through Interface's getters,
// like `fonts`, to measure text with.
pub struct Ui<'a> {
    pub(crate) inner: &'a Interface,
}

impl Deref for Ui<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.inner
    }
}

// What a program's `update` works with: the interface's state, which it
// reads through Interface's getters and changes with the requests here, and
// where the messages it sends go.
pub struct Context<'a, M> {
    pub(crate) inner: &'a mut Interface,
    pub(crate) queue: &'a mut VecDeque<M>,
}

impl<M> Deref for Context<'_, M> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.inner
    }
}

impl<M> Context<'_, M> {
    // Sends a message, which is applied after those before it, in this step.
    pub fn send(&mut self, message: M) {
        self.queue.push_back(message);
    }

    // Closes the window once the step's messages are applied: the frame's
    // later steps don't happen.
    pub fn close(&mut self) {
        self.inner.requests.push(Request::Close);
    }

}
