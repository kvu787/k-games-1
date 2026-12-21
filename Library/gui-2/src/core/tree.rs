// The tree that a program's `view` describes a frame with.

use std::ops::Deref;

use crate::core::interface::Interface;
use crate::drawing::geometry::Rect;
use crate::drawing::painter::Painter;

// In the order they're drawn.
#[derive(Default)]
pub struct Tree {
    pub(crate) elements: Vec<Element>,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, name: &str, rect: Rect, widget: impl Widget) -> &mut Element {
        self.push(Some(name), rect, widget, Vec::new())
    }

    // Adds a widget that scripts and tests don't see.
    pub fn draw(&mut self, rect: Rect, widget: impl Widget) -> &mut Element {
        self.push(None, rect, widget, Vec::new())
    }

    // Adds a container, like a card. The children that `build` adds draw over
    // it.
    pub fn container(&mut self, name: Option<&str>, rect: Rect, widget: impl Widget, build: impl FnOnce(&mut Tree)) -> &mut Element {
        let mut children = Tree::new();
        build(&mut children);
        self.push(name, rect, widget, children.elements)
    }

    fn push(&mut self, name: Option<&str>, rect: Rect, widget: impl Widget, children: Vec<Element>) -> &mut Element {
        self.elements.push(Element {
            name: name.map(str::to_string),
            rect,
            label: None,
            widget: Box::new(widget),
            children,
        });
        self.elements.last_mut().unwrap()
    }
}

pub struct Element {
    pub(crate) name: Option<String>,
    pub(crate) rect: Rect,
    // For scripts, if the widget doesn't say.
    pub(crate) label: Option<String>,
    pub(crate) widget: Box<dyn Widget>,
    pub(crate) children: Vec<Element>,
}

impl Element {
    pub fn set_label(&mut self, label: impl Into<String>) -> &mut Self {
        self.label = Some(label.into());
        self
    }
}

// A program may make its own.
pub trait Widget: 'static {
    // Like "Card" or "Text".
    fn kind(&self) -> &'static str;

    // What it says, for scripts and tests.
    fn label(&self) -> Option<String> {
        None
    }

    fn draw(&self, _ctx: &mut Draw) {}
}

pub struct Draw<'a> {
    pub(crate) ui: &'a mut Interface,
    pub(crate) rect: Rect,
}

impl Deref for Draw<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.ui
    }
}

impl Draw<'_> {
    pub fn painter(&mut self) -> Painter<'_> {
        self.ui.painter()
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }
}
