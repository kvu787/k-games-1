// Runs a frame: its input in steps (see `Input::steps`), then the drawing of
// what the program shows after them.

use std::collections::VecDeque;
use std::ops::Deref;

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

#[derive(Clone, Debug)]
pub struct Environment {
    pub gpu: String,
    // The display's identifier.
    pub display: String,
    pub display_name: String,
    pub cursor_mode: CursorMode,
    pub reflex_boost: bool,
    pub scripted: bool,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            gpu: String::new(),
            display: String::new(),
            display_name: String::new(),
            cursor_mode: CursorMode::default(),
            reflex_boost: crate::application::reflex::REFLEX_BOOST,
            scripted: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Close,
}

// A named widget that the last frame showed.
#[derive(Clone, Debug)]
pub struct Shown {
    pub name: String,
    // Like "Card" or "Text".
    pub kind: &'static str,
    // As much of it as is in the program's part of the window.
    pub area: Rect,
    pub label: Option<String>,
}

// The most messages that a step applies before it gives up on a chain that
// never ends. Per step, as a frame can have any number of steps.
const MOST_MESSAGES: usize = 10_000;

pub struct Interface {
    pub(crate) fonts: Fonts,
    pub(crate) pointer_sprite: PointerSprite,
    pub(crate) button_sprites: ButtonSprites,
    pub(crate) draw: DrawList,
    pub(crate) input: Input,
    size: Size,
    // The named widgets that the last frame showed, in the order they draw.
    shown: Vec<Shown>,
    pub(crate) environment: Environment,
    pub(crate) requests: Vec<Request>,
    pub(crate) notices: Vec<Notice>,
    pub(crate) performance: Option<crate::application::performance::Performance>,
    // Whether the window keeps Windows' cursor, which it does while it has focus,
    // except in a scripted run, or one without input. The frame draws the pointer
    // only then.
    pub(crate) keeps_cursor: bool,
    last_step: bool,
}

impl Interface {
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

    // `sent` are messages from outside, like a test's, applied before the
    // input's.
    pub(crate) fn frame<P: Program>(&mut self, program: &mut P, input: &FrameInput, mut sent: Vec<P::Message>, size: Size) {
        self.run_steps(input, size, |interface| {
            let mut messages = std::mem::take(&mut sent);
            messages.extend(program.input(&Ui { inner: interface }));
            interface.apply(program, messages);
        });
        let tree = program.view(&Ui { inner: self });
        self.show(&tree);
    }

    // A frame of a tree that isn't a program's, like the error page.
    pub(crate) fn frame_of(&mut self, tree: &Tree, input: &FrameInput, size: Size) {
        self.run_steps(input, size, |_| {});
        self.show(tree);
    }

    // Once a step closes the window, the frame's later steps don't happen:
    // their input came after the program closed, and mustn't change what it
    // closed with.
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
            if self.input.boost_shortcut() {
                self.environment.reflex_boost = !self.environment.reflex_boost;
            }
            self.press_bar_button();
            step(self);
            if self.requests.contains(&Request::Close) {
                break;
            }
        }
    }

    // A button acts on the press. The program gets neither it nor its release.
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

    fn apply<P: Program>(&mut self, program: &mut P, messages: Vec<P::Message>) {
        let mut queue: VecDeque<P::Message> = messages.into_iter().collect();
        let mut applied = 0;
        while let Some(message) = queue.pop_front() {
            assert!(applied < MOST_MESSAGES, "the step stopped after {MOST_MESSAGES} messages: a message sends messages without end");
            applied += 1;
            program.update(message, &mut Context { inner: self, queue: &mut queue });
        }
    }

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

    fn draw_elements(&mut self, elements: &[Element]) {
        for element in elements {
            element.widget.draw(&mut Draw { ui: self, rect: element.rect });
            self.draw_elements(&element.children);
        }
    }

    // The frame is drawn in the new mode, but its input was all read in the
    // mode it started in, so the new mode reads the next frame's.
    fn toggle_cursor_mode(&mut self) {
        self.environment.cursor_mode = self.environment.cursor_mode.other();
    }

    pub fn size(&self) -> Size {
        self.size
    }

    // The part of the client area that the program has, under the PerfBar.
    pub fn bounds(&self) -> Rect {
        let top = self.content_top();
        Rect::new(0.0, top, self.size.width, (self.size.height - top).max(0.0))
    }

    pub fn content_top(&self) -> f32 {
        if self.performance.is_some() { crate::widgets::shell::content_top(&self.fonts) } else { 0.0 }
    }

    pub fn cursor_mode(&self) -> CursorMode {
        self.environment.cursor_mode
    }

    pub fn reflex_boost(&self) -> bool {
        self.environment.reflex_boost
    }

    // Seconds since the program started: the frames' deltas added up.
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

    // Seconds since the last frame, in a frame's last step, and 0 in the steps
    // before it, so that a simulation moves once a frame, after its events.
    pub fn delta(&self) -> f32 {
        self.input.delta
    }

    // For what a program does once a frame, after all of its input, like
    // reading the devices' readings itself.
    pub fn last_step(&self) -> bool {
        self.last_step
    }

    pub fn pointer(&self) -> Option<Point> {
        self.input.pointer
    }

    pub fn modifiers(&self) -> Modifiers {
        self.input.modifiers()
    }

    pub fn key_pressed(&self, key: Key) -> bool {
        self.input.key_pressed(key)
    }

    // Whether the key was pressed with exactly these modifiers.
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

    pub fn draw_list(&self) -> &DrawList {
        &self.draw
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    pub fn widgets(&self) -> &[Shown] {
        &self.shown
    }

    // The first widget with the name, as in the state, if the name is used
    // twice.
    pub fn widget(&self, name: &str) -> Option<&Shown> {
        self.shown.iter().find(|widget| widget.name == name)
    }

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
            ("CursorMode".to_string(), Value::from(self.environment.cursor_mode.name())),
            ("ReflexBoost".to_string(), Value::Bool(self.environment.reflex_boost)),
            ("MouseSensitivity".to_string(), Value::Number(self.input.mouse_sensitivity())),
            ("Pointer".to_string(), pointer),
            ("Widgets".to_string(), Value::Object(widgets)),
        ])
    }
}

// The reader takes Ctrl+Shift+Alt+F12, and scripts can't press it. `held` are
// the modifiers held as the frame starts.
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

// What a program's `view` and `input` read the interface through.
pub struct Ui<'a> {
    pub(crate) inner: &'a Interface,
}

impl Deref for Ui<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.inner
    }
}

// What a program's `update` works with.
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
    pub fn send(&mut self, message: M) {
        self.queue.push_back(message);
    }

    // The frame's later steps don't happen.
    pub fn close(&mut self) {
        self.inner.requests.push(Request::Close);
    }

}
