use std::ops::Deref;

use crate::core::interaction::{Hit, Id, Interaction, Part, Sense, id};
use crate::core::interface::Interface;
use crate::drawing::geometry::{Rect, Size};
use crate::drawing::painter::{Layer, Painter};
use crate::drawing::text::{Fonts, TextStyle};
use crate::input::devices::MouseButton;
use crate::widgets::menu::MenuItem;

#[derive(Clone, Debug, PartialEq)]
pub enum TooltipLine {
    Heading(String),
    Text(String),
    // In two columns.
    Pair(String, String),
    Separator,
}

impl TooltipLine {
    pub fn heading(text: impl Into<String>) -> Self {
        TooltipLine::Heading(text.into())
    }

    pub fn text(text: impl Into<String>) -> Self {
        TooltipLine::Text(text.into())
    }

    pub fn pair(label: impl Into<String>, value: impl Into<String>) -> Self {
        TooltipLine::Pair(label.into(), value.into())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    pub lines: Vec<TooltipLine>,
    pub max_width: f32,
}

pub struct Tree<M> {
    pub(crate) elements: Vec<Element<M>>,
    pub(crate) tooltips: bool,
}

impl<M: 'static> Default for Tree<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> Tree<M> {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            tooltips: true,
        }
    }

    pub fn add(&mut self, name: &str, rect: Rect, widget: impl Widget<M>) -> &mut Element<M> {
        self.push(Element::new(name, rect, widget))
    }

    // Adds a widget that's no target, like text.
    pub fn draw(&mut self, rect: Rect, widget: impl Widget<M>) -> &mut Element<M> {
        self.push(Element::unnamed(rect, widget))
    }

    pub fn push(&mut self, element: Element<M>) -> &mut Element<M> {
        self.elements.push(element);
        self.elements.last_mut().unwrap()
    }

    // The children that `build` adds inherit the container's enabling.
    pub fn container(&mut self, name: Option<&str>, rect: Rect, widget: impl Widget<M>, build: impl FnOnce(&mut Tree<M>)) -> &mut Element<M> {
        let mut children = Tree::new();
        children.tooltips = self.tooltips;
        build(&mut children);
        let mut element = match name {
            Some(name) => Element::new(name, rect, widget),
            None => Element::unnamed(rect, widget),
        };
        element.children = children.elements;
        self.push(element)
    }

    pub fn set_tooltips(&mut self, shown: bool) {
        self.tooltips = shown;
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn append(&mut self, mut other: Tree<M>) {
        self.elements.append(&mut other.elements);
    }

    // In drawing order.
    pub fn walk(&self, mut visit: impl FnMut(&Element<M>)) {
        fn go<M>(elements: &[Element<M>], visit: &mut impl FnMut(&Element<M>)) {
            for element in elements {
                visit(element);
                go(&element.children, visit);
            }
        }
        go(&self.elements, &mut visit);
    }

    pub fn find(&self, name: &str) -> Option<&Element<M>> {
        let wanted = id(name);
        let mut found = None;
        self.walk(|element| {
            if found.is_none() && element.id == Some(wanted) {
                found = Some(element as *const Element<M>);
            }
        });
        // The pointer is to an element of self, which lives as long as self.
        found.map(|pointer| unsafe { &*pointer })
    }
}

pub struct Element<M> {
    pub(crate) id: Option<Id>,
    pub(crate) name: Option<String>,
    pub(crate) rect: Rect,
    pub(crate) enabled: bool,
    // What it shows, for scripts, if the widget doesn't say.
    pub(crate) label: Option<String>,
    pub(crate) tooltip: Option<Tooltip>,
    pub(crate) context_menu: Option<Vec<MenuItem<M>>>,
    pub(crate) widget: Box<dyn Widget<M>>,
    pub(crate) children: Vec<Element<M>>,
}

impl<M: 'static> Element<M> {
    pub fn new(name: &str, rect: Rect, widget: impl Widget<M>) -> Self {
        Self {
            id: Some(id(name)),
            name: Some(name.to_string()),
            rect,
            enabled: true,
            label: None,
            tooltip: None,
            context_menu: None,
            widget: Box::new(widget),
            children: Vec::new(),
        }
    }

    // An element that's no target, like text.
    pub fn unnamed(rect: Rect, widget: impl Widget<M>) -> Self {
        Self {
            id: None,
            name: None,
            ..Self::new("", rect, widget)
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(Tooltip {
            lines: vec![TooltipLine::Text(text.into())],
            max_width: crate::design::controls::TOOLTIP_MAX_WIDTH,
        });
        self
    }

    pub fn context_menu(mut self, items: Vec<MenuItem<M>>) -> Self {
        self.context_menu = Some(items);
        self
    }

    pub fn children(mut self, children: Tree<M>) -> Self {
        self.children = children.elements;
        self
    }

    pub fn set_enabled(&mut self, enabled: bool) -> &mut Self {
        self.enabled = enabled;
        self
    }

    pub fn set_tooltip(&mut self, text: impl Into<String>) -> &mut Self {
        self.tooltip = Some(Tooltip {
            lines: vec![TooltipLine::Text(text.into())],
            max_width: crate::design::controls::TOOLTIP_MAX_WIDTH,
        });
        self
    }

    pub fn set_tooltip_lines(&mut self, lines: Vec<TooltipLine>) -> &mut Self {
        self.tooltip = Some(Tooltip {
            lines,
            max_width: crate::design::controls::TOOLTIP_MAX_WIDTH,
        });
        self
    }

    pub fn set_tooltip_wide(&mut self, lines: Vec<TooltipLine>, max_width: f32) -> &mut Self {
        self.tooltip = Some(Tooltip { lines, max_width });
        self
    }

    pub fn set_context_menu(&mut self, items: Vec<MenuItem<M>>) -> &mut Self {
        self.context_menu = Some(items);
        self
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
}

// For each element that has the widget, `parts` is called as each step's tree
// is laid out, `interact` for each step's input, and `draw` once a frame.
pub trait Widget<M>: 'static {
    // WinUI's name for it, like "Button".
    fn kind(&self) -> &'static str;

    // What it shows, for scripts and tests.
    fn label(&self) -> Option<String> {
        None
    }

    // None if the pointer goes through it, like text.
    fn sense(&self) -> Option<Sense> {
        None
    }

    // Whether it stops the pointer even without a name, like a card.
    fn covers(&self) -> bool {
        false
    }

    // Whether `interact` is called even when nothing happened to its targets.
    fn always_interacts(&self) -> bool {
        false
    }

    // The pointer's look over its whole area, but not over its parts.
    fn cursor(&self, _ui: &Interface, _hovered: bool, _held: bool) -> Option<crate::core::interaction::Cursor> {
        None
    }

    // Its children draw on it too.
    fn layer(&self) -> Layer {
        Layer::Base
    }

    // Registers its parts that are targets of their own, with `ctx.part`.
    fn parts(&self, _ctx: &mut Parts) {}

    // Whether it scrolls with the wheel that nothing under the pointer takes.
    // The deepest such widget gets it.
    fn takes_free_wheel(&self) -> bool {
        false
    }

    // Sends messages, and changes what it keeps between frames.
    fn interact(&self, _interaction: &Interaction, _ctx: &mut Dispatch<M>) {}

    fn part_tooltip(&self, _part: &Part) -> Option<Tooltip> {
        None
    }

    fn draw(&self, _ctx: &mut Draw) {}

    // What its children are clipped to, if they are.
    fn children_clip(&self, _ctx: &mut Parts) -> Option<Rect> {
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct Look {
    pub enabled: bool,
    // The whole element's.
    pub hit: Hit,
    pub hovered_part: Option<Part>,
    pub held_part: Option<Part>,
    pub held_button: Option<MouseButton>,
    pub focused: bool,
}

impl Look {
    pub fn state(&self) -> crate::core::interaction::ControlState {
        self.hit.state(self.enabled)
    }

    pub fn part_state(&self, part: &Part) -> crate::core::interaction::ControlState {
        let hit = Hit {
            hovered: self.hovered_part.as_ref() == Some(part) && self.enabled,
            held: self.held_part.as_ref() == Some(part),
            held_button: self.held_button,
            ..Hit::default()
        };
        hit.state(self.enabled)
    }

    pub fn hovered(&self, part: &Part) -> bool {
        self.hovered_part.as_ref() == Some(part)
    }

    pub fn held(&self, part: &Part) -> bool {
        self.held_part.as_ref() == Some(part)
    }
}

pub struct Parts<'a> {
    pub(crate) ui: &'a mut Interface,
    pub(crate) id: Id,
    pub(crate) name: &'a str,
    pub(crate) rect: Rect,
    pub(crate) enabled: bool,
    pub(crate) layer: Layer,
    pub(crate) clip: Rect,
}

impl Deref for Parts<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.ui
    }
}

impl Parts<'_> {
    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn name(&self) -> &str {
        self.name
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.ui.fonts
    }

    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.ui.fonts.measure(text, style)
    }

    pub fn memory<T: Default + 'static>(&mut self) -> &mut T {
        let id = self.id;
        self.ui.memory(id)
    }

    pub fn memory_of<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        self.ui.memory(id)
    }

    pub fn popup_open(&self) -> bool {
        self.ui.popup_open(self.id)
    }

    pub fn popup_open_of(&self, id: Id) -> bool {
        self.ui.popup_open(id)
    }

    pub fn is_focused(&self) -> bool {
        self.ui.focused == Some(self.id)
    }

    // Adds a target named "<widget>/<suffix>".
    pub fn part(&mut self, part: Part, suffix: &str, rect: Rect, sense: Sense, kind: &'static str, label: Option<String>) {
        let name = format!("{}/{suffix}", self.name);
        let layer = self.layer;
        self.part_on(layer, part, &name, rect, sense, kind, label);
    }

    // Adds a target on a layer, like a popup's item, by its full name.
    #[allow(clippy::too_many_arguments)]
    pub fn part_on(&mut self, layer: Layer, part: Part, name: &str, rect: Rect, sense: Sense, kind: &'static str, label: Option<String>) {
        let enabled = self.enabled;
        self.part_on_enabled(layer, part, name, rect, sense, kind, label, enabled);
    }

    // For a part that's disabled on its own, like a menu item.
    #[allow(clippy::too_many_arguments)]
    pub fn part_on_enabled(&mut self, layer: Layer, part: Part, name: &str, rect: Rect, sense: Sense, kind: &'static str, label: Option<String>, enabled: bool) {
        let clip = if layer > self.layer { self.ui.bounds() } else { self.clip };
        let enabled = enabled && self.enabled;
        self.ui.targets.push(crate::core::interaction::Target {
            id: id(name),
            name: name.to_string(),
            label,
            rect: rect.intersect(clip),
            layer,
            enabled,
            sense,
            kind,
            listed: true,
            owner: self.id,
            part,
        });
    }

    pub fn cover_on(&mut self, layer: Layer, rect: Rect) {
        self.ui.cover_on(layer, rect, self.id);
    }
}

pub struct Dispatch<'a, M> {
    pub(crate) ui: &'a mut Interface,
    pub(crate) messages: &'a mut Vec<M>,
    pub(crate) id: Id,
    pub(crate) name: &'a str,
    pub(crate) rect: Rect,
    pub(crate) enabled: bool,
}

impl<M> Deref for Dispatch<'_, M> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.ui
    }
}

impl<M> Dispatch<'_, M> {
    pub fn send(&mut self, message: M) {
        self.messages.push(message);
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn name(&self) -> &str {
        self.name
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.ui.fonts
    }

    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.ui.fonts.measure(text, style)
    }

    pub fn memory<T: Default + 'static>(&mut self) -> &mut T {
        let id = self.id;
        self.ui.memory(id)
    }

    pub fn memory_of<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        self.ui.memory(id)
    }

    pub fn open_popup(&mut self, name: &str) {
        let id = self.id;
        self.ui.open_popup(id, name);
    }

    pub fn open_popup_of(&mut self, owner: Id, name: &str) {
        self.ui.open_popup(owner, name);
    }

    pub fn close_popup(&mut self) {
        let id = self.id;
        self.ui.close_popup(id);
    }

    pub fn close_popup_of(&mut self, owner: Id) {
        self.ui.close_popup(owner);
    }

    pub fn close_popups(&mut self) {
        self.ui.popups.clear();
    }

    pub fn popup_open(&self) -> bool {
        self.ui.popup_open(self.id)
    }

    pub fn popup_open_of(&self, owner: Id) -> bool {
        self.ui.popup_open(owner)
    }

    pub fn is_focused(&self) -> bool {
        self.ui.focused == Some(self.id)
    }

    pub(crate) fn notices_mut(&mut self) -> &mut Vec<crate::application::program::Notice> {
        &mut self.ui.notices
    }
}

pub struct Draw<'a> {
    pub(crate) ui: &'a mut Interface,
    pub(crate) id: Id,
    pub(crate) name: &'a str,
    pub(crate) rect: Rect,
    pub(crate) look: Look,
    pub(crate) layer: Layer,
}

impl Deref for Draw<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.ui
    }
}

impl Draw<'_> {
    pub fn painter(&mut self) -> Painter<'_> {
        Painter {
            list: &mut self.ui.draw,
            fonts: &mut self.ui.fonts,
            theme: &self.ui.theme,
        }
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn state(&self) -> crate::core::interaction::ControlState {
        self.look.state()
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn id(&self) -> Id {
        self.id
    }

    pub fn name(&self) -> &str {
        self.name
    }

    pub fn enabled(&self) -> bool {
        self.look.enabled
    }

    pub fn focused(&self) -> bool {
        self.look.focused
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.ui.fonts
    }

    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.ui.fonts.measure(text, style)
    }

    pub fn memory<T: Default + 'static>(&mut self) -> &mut T {
        let id = self.id;
        self.ui.memory(id)
    }

    pub fn memory_of<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        self.ui.memory(id)
    }

    pub fn popup_open(&self) -> bool {
        self.ui.popup_open(self.id)
    }

    pub fn popup_open_of(&self, id: Id) -> bool {
        self.ui.popup_open(id)
    }

    // Marks a place in the layer, for drawing something behind what's drawn
    // after it.
    pub fn layer_len(&self) -> usize {
        self.ui.draw.layer_len()
    }

    pub fn move_to_back(&mut self, first: usize, middle: usize) {
        self.ui.draw.move_to_back(first, middle);
    }
}
