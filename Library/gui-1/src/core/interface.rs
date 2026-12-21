// A frame takes its input in steps, one for each event that does something (see
// `Input::steps`), so that each event sees the state that those before it left.
// A step finds its input on the tree that the step before laid out, which for a
// frame's first step is the tree the user saw, applies the messages that come
// of it, and then builds and lays out its own tree. The last step's is drawn.
//
// A widget is known by its name from frame to frame, for what it keeps, and to
// scripts and tests.

use std::any::{Any, TypeId};
use std::collections::VecDeque;
use std::ops::Deref;

use crate::application::program::{Notice, Program};
use crate::core::interaction::{Cursor, Hit, Id, Interaction, Part, Sense, Target, Wheel, id};
use crate::core::tree::{Dispatch, Draw, Element, Look, Parts, Tooltip, Tree};
use crate::design::theme::{Theme, ThemeKind};
use crate::design::tokens::TOOLTIP_DELAY;
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::hashing::{QuickMap, QuickSet};
use crate::drawing::painter::{DrawList, Layer, Painter};
use crate::drawing::text::{Fonts, TextStyle};
use crate::input::devices::{Gamepad, Key, Modifiers, MouseButton};
use crate::input::events::{Event, FrameInput, Input};

#[derive(Clone, Debug, Default)]
pub struct Environment {
    pub gpu: String,
    // The display's identifier and its model.
    pub display: String,
    pub display_name: String,
    pub scripted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Close,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub frames_per_second: f32,
    // Milliseconds.
    pub frame_time: f32,
}

// What the parts of the last frame cost the CPU, in milliseconds, over all of
// its steps. For benchmarks.
#[derive(Clone, Copy, Debug, Default)]
pub struct FramePhases {
    pub input: f64,
    pub update: f64,
    pub view: f64,
    pub layout: f64,
    pub draw: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct TooltipState {
    candidate: Option<Id>,
    since: f64,
    // Where the pointer is until the tooltip shows, and was then.
    anchor: Point,
    shown: bool,
    dismissed: bool,
}

// Popups stack: a submenu opens over its menu.
#[derive(Clone, Debug)]
pub(crate) struct Popup {
    pub owner: Id,
    pub name: String,
}

// Stops a chain of messages that never ends. It's per step, as a frame can have
// any number of steps.
const MOST_MESSAGES: usize = 10_000;

// The targets that decide how elements look this frame, by owner and part.
struct LookSources {
    hovered: Option<(Id, Part)>,
    active: Option<(Id, Part, MouseButton)>,
    // With whether the keys reach it: no dialog over it takes them.
    focused: Option<(Id, bool)>,
}

impl LookSources {
    fn look(&self, element: Id, enabled: bool) -> Look {
        let mut look = Look {
            enabled,
            ..Look::default()
        };
        if let Some((owner, part)) = &self.hovered
            && *owner == element
            && enabled
        {
            look.hovered_part = Some(part.clone());
            if *part == Part::Whole {
                look.hit.hovered = true;
            }
        }
        if let Some((owner, part, button)) = &self.active
            && *owner == element
        {
            look.held_part = Some(part.clone());
            look.held_button = Some(*button);
            if *part == Part::Whole {
                look.hit.held = true;
                look.hit.held_button = Some(*button);
            }
        }
        if let Some((owner, keys_here)) = &self.focused
            && *owner == element
        {
            look.focused = *keys_here;
        }
        look
    }
}

pub struct Interface {
    pub(crate) theme: Theme,
    // The theme that toggle_theme asked for, which the step's view is built
    // in.
    next_theme: Option<Theme>,
    pub(crate) fonts: Fonts,
    pub(crate) draw: DrawList,
    pub(crate) input: Input,
    size: Size,
    // The targets of the last tree laid out, which the next step's input is
    // on.
    pub(crate) targets: Vec<Target>,
    pub(crate) hovered: Option<Id>,
    // The target with a press, and the last of `active_buttons` to go down.
    active: Option<(Id, MouseButton)>,
    // The buttons whose presses went to that target and are still down, in
    // the order they went down. Each press ends only with its own release.
    active_buttons: Vec<MouseButton>,
    pub(crate) focused: Option<Id>,
    // Whether a text field takes the keys typed in this step.
    typing: bool,
    pub(crate) popups: Vec<Popup>,
    // Whether the tree that the step's input is on had a dialog, and whether
    // the tree laid out has one.
    pub(crate) modal_shown: bool,
    modal: bool,
    // Presses that only closed a popup, which no widget may take.
    press_consumed: [bool; 3],
    tooltip: TooltipState,
    tooltips_enabled: bool,
    // Its widget's name, and its area.
    shown_tooltip: Option<(String, Rect)>,
    memory: QuickMap<(Id, TypeId), Box<dyn Any>>,
    pub(crate) cursor: Cursor,
    frame: u64,
    pub(crate) environment: Environment,
    pub(crate) requests: Vec<Request>,
    pub(crate) notices: Vec<Notice>,
    // None in a test's window of a size of its own.
    pub(crate) performance: Option<crate::application::performance::Performance>,
    pub(crate) messages_applied: usize,
    // Only while the window keeps Windows' cursor hidden.
    pub(crate) draws_pointer: bool,
    // While the window doesn't keep Windows' cursor, nothing is under the
    // pointer, and no tooltip shows.
    pointer_away: bool,
    // Whether the step running is its frame's last, which has the frame's
    // delta.
    last_step: bool,
    phases: FramePhases,
}

impl Interface {
    pub fn new(fonts: Fonts, theme: ThemeKind) -> Self {
        Self {
            theme: Theme::new(theme),
            next_theme: None,
            fonts,
            draw: DrawList::default(),
            input: Input::default(),
            size: Size::default(),
            targets: Vec::new(),
            hovered: None,
            active: None,
            active_buttons: Vec::new(),
            focused: None,
            typing: false,
            popups: Vec::new(),
            modal_shown: false,
            modal: false,
            press_consumed: [false; 3],
            tooltip: TooltipState::default(),
            tooltips_enabled: true,
            shown_tooltip: None,
            memory: QuickMap::default(),
            cursor: Cursor::Arrow,
            frame: 0,
            environment: Environment::default(),
            requests: Vec::new(),
            notices: Vec::new(),
            performance: None,
            messages_applied: 0,
            draws_pointer: false,
            pointer_away: false,
            last_step: true,
            phases: FramePhases::default(),
        }
    }

    // `shown` is the tree the user saw, which this leaves as the new one.
    // `sent` are a test's messages, applied before the input's. Once a step
    // closes the window, the frame's later steps don't happen, as their input
    // came after.
    pub(crate) fn frame<P: Program>(&mut self, program: &mut P, shown: &mut Option<Tree<P::Message>>, input: &FrameInput, sent: Vec<P::Message>, size: Size) {
        let time = self.begin_frame(input, size);
        let events = &input.events;
        let mut phases = FramePhases::default();
        let mut applied = 0;
        let mut sent = Some(sent);
        let delta = input.delta.max(0.0) as f32;
        let steps = self.input.steps(events);
        let last = steps.len() - 1;
        for (index, step) in steps.into_iter().enumerate() {
            self.last_step = index == last;
            let step_delta = if self.last_step { delta } else { 0.0 };
            let tree = self.step(program, shown.as_ref(), step, sent.take().unwrap_or_default(), time, step_delta, &mut applied, &mut phases);
            *shown = Some(tree);
            if self.requests.contains(&Request::Close) {
                break;
            }
        }
        self.messages_applied = applied;

        let started = std::time::Instant::now();
        if let Some(tree) = shown.as_ref() {
            self.draw_tree(tree);
        }
        phases.draw = (std::time::Instant::now() - started).as_secs_f64() * 1000.0;
        self.phases = phases;
    }

    // Returns the frame's time.
    fn begin_frame(&mut self, input: &FrameInput, size: Size) -> f64 {
        no_platform_shortcut(self.input.modifiers(), &input.events);
        let time = self.input.time + input.delta.max(0.0);
        self.frame += 1;
        self.size = size;
        self.input.resize(size);
        self.requests.clear();
        self.fonts.begin_frame();
        if let Some(performance) = &mut self.performance {
            performance.frame_started(time);
            performance.update();
        }
        time
    }

    // `applied` counts the frame's messages so far.
    #[allow(clippy::too_many_arguments)]
    fn step<P: Program>(&mut self, program: &mut P, shown: Option<&Tree<P::Message>>, events: &[Event], sent: Vec<P::Message>, time: f64, delta: f32, applied: &mut usize, phases: &mut FramePhases) -> Tree<P::Message> {
        self.input.begin(time, events);
        self.input.delta = delta;

        let started = std::time::Instant::now();
        self.begin_input();
        let mut messages = sent;
        if let Some(tree) = shown {
            self.dispatch(tree, &mut messages);
        }
        self.end_input();
        {
            let ui = Ui { inner: self };
            messages.extend(program.input(&ui));
        }
        let mut mark = started;
        let mut lap = |phase: &mut f64| {
            let now = std::time::Instant::now();
            *phase += (now - mark).as_secs_f64() * 1000.0;
            mark = now;
        };
        lap(&mut phases.input);

        let mut queue: VecDeque<P::Message> = messages.into_iter().collect();
        let mut step_applied = 0;
        while let Some(message) = queue.pop_front() {
            assert!(step_applied < MOST_MESSAGES, "the step stopped after {MOST_MESSAGES} messages: a message sends messages without end");
            step_applied += 1;
            *applied += 1;
            let mut context = Context { inner: self, queue: &mut queue };
            program.update(message, &mut context);
        }
        lap(&mut phases.update);

        if let Some(theme) = self.next_theme.take() {
            self.theme = theme;
        }
        let tree = {
            let mut ui = Ui { inner: self };
            program.view(&mut ui)
        };
        self.tooltips_enabled = tree.tooltips;
        lap(&mut phases.view);
        self.layout(&tree);
        lap(&mut phases.layout);
        tree
    }

    pub(crate) fn set_pointer_away(&mut self, away: bool) {
        if away && !self.pointer_away {
            self.popups.clear();
        }
        self.pointer_away = away;
    }

    pub fn phases(&self) -> FramePhases {
        self.phases
    }

    // Runs a frame of a tree that isn't a program's, like the unsupported
    // setup's.
    pub(crate) fn frame_of<M: Clone + 'static>(&mut self, tree: &Tree<M>, input: &FrameInput, size: Size) {
        let time = self.begin_frame(input, size);
        let events = &input.events;
        let delta = input.delta.max(0.0) as f32;
        let steps = self.input.steps(events);
        let last = steps.len() - 1;
        for (index, step) in steps.into_iter().enumerate() {
            self.last_step = index == last;
            self.input.begin(time, step);
            self.input.delta = if self.last_step { delta } else { 0.0 };
            self.begin_input();
            self.end_input();
            if let Some(theme) = self.next_theme.take() {
                self.theme = theme;
            }
            self.layout(tree);
        }
        self.draw_tree(tree);
    }

    fn begin_input(&mut self) {
        self.press_consumed = [false; 3];

        let topmost = self.topmost(&self.targets, self.modal_shown);
        self.hovered = self.under_pointer(topmost);

        // A press outside the open popups only closes them, even on what a
        // popup belongs to, like a combo box.
        if !self.popups.is_empty() {
            for button in MouseButton::ALL {
                if !self.input.button_pressed(button) {
                    continue;
                }
                let inside = topmost.is_some_and(|hit| self.targets.iter().any(|target| target.id == hit && target.layer == Layer::Popup));
                if !inside {
                    self.popups.clear();
                    self.press_consumed[button.index()] = true;
                }
            }
        }

        // A press or the wheel puts the tooltip away until the pointer moves
        // to another widget.
        if MouseButton::ALL.iter().any(|button| self.input.button_pressed(*button)) || self.input.wheel != Point::ZERO {
            self.tooltip.dismissed = true;
        }

        self.typing = self.text_field_has_focus();

        if self.input.key_pressed(Key::F9) {
            self.toggle_theme();
        }
    }

    fn dispatch<M: Clone + 'static>(&mut self, tree: &Tree<M>, messages: &mut Vec<M>) {
        let shown = std::mem::take(&mut self.targets);
        let mut interactions: QuickMap<Id, Interaction> = QuickMap::default();
        for target in &shown {
            let hit = self.hit(target);
            let anything = hit.hovered || hit.pressed || hit.held || hit.released || hit.secondary_pressed || hit.middle_pressed || hit.wheel != Point::ZERO;
            if !anything {
                continue;
            }
            let interaction = interactions.entry(target.owner).or_default();
            interaction.hits.push((target.part.clone(), hit));
        }
        let wheel_free = self.input.wheel != Point::ZERO && !self.hovered_takes_wheel(&shown);
        let hovered_layer = self.hovered.and_then(|hovered| shown.iter().rev().find(|target| target.id == hovered).map(|target| target.layer));
        self.targets = shown;

        let focused_owner = owner_of_focus(&self.targets, self.modal_shown, self.focused);

        let pointer = self.input.pointer;
        let pointer_delta = self.input.pointer_delta;
        let mut elements: Vec<(&Element<M>, bool, Layer)> = Vec::new();
        collect(&tree.elements, true, Layer::Base, &mut elements);
        // Only the deepest widget that scrolls gets it, so that one notch never
        // scrolls a list and what it's in together.
        let wheel_target: Option<Id> = if wheel_free {
            elements
                .iter()
                .rfind(|(element, _, layer)| {
                    element.id.is_some()
                        && element.widget.takes_free_wheel()
                        && pointer.is_some_and(|point| element.rect.contains(point))
                        && hovered_layer.is_none_or(|hovered| hovered <= *layer)
                })
                .and_then(|(element, _, _)| element.id)
        } else {
            None
        };
        for &(element, enabled, _layer) in &elements {
            let Some(element_id) = element.id else {
                continue;
            };
            let mut interaction = interactions.remove(&element_id).unwrap_or_default();
            let focused = matches!(focused_owner, Some((owner, true)) if owner == element_id);
            let wheel_over = wheel_target == Some(element_id);
            if interaction.hits.is_empty() && !focused && !wheel_over && !element.widget.always_interacts() {
                continue;
            }
            interaction.enabled = enabled;
            interaction.focused = focused;
            let on_it = interaction.hits.iter().any(|(_, hit)| hit.hovered || hit.held);
            interaction.pointer = if on_it { pointer } else { None };
            interaction.drag_delta = if interaction.any_held() { pointer_delta } else { Point::ZERO };
            if wheel_over {
                interaction.wheel_over = self.input.wheel;
            }
            let mut dispatch = Dispatch {
                ui: self,
                messages,
                id: element_id,
                name: element.name.as_deref().unwrap_or(""),
                rect: element.rect,
                enabled,
            };
            element.widget.interact(&interaction, &mut dispatch);
            if let Some(items) = &element.context_menu {
                crate::widgets::menu::interact_context_menu(&interaction, &mut dispatch, items);
            }
        }
        self.take_focus_away();
        // Once the step's press has moved focus, so that on the frame of the
        // press, the program stops hearing the held keys as a text field gets
        // focus, and hears them again as it loses it.
        self.typing = self.text_field_has_focus();
    }

    fn text_field_has_focus(&self) -> bool {
        self.focused.is_some_and(|focused| self.targets.iter().any(|target| target.id == focused && target.sense.text))
    }

    fn hit(&mut self, target: &Target) -> Hit {
        let id = target.id;
        let sense = target.sense;
        let mut hit = Hit {
            hovered: target.enabled && self.hovered == Some(id),
            ..Hit::default()
        };
        if !target.enabled {
            if self.active.is_some_and(|(active, _)| active == id) {
                self.active = None;
                self.active_buttons.clear();
            }
            return hit;
        }
        for button in MouseButton::ALL {
            if !(hit.hovered && sense.takes(button) && self.input.button_pressed(button) && !self.press_consumed[button.index()]) {
                continue;
            }
            // While a target has a press, another button's press joins it.
            if self.active.is_none_or(|(active, _)| active != id) {
                self.active_buttons.clear();
            }
            self.active = Some((id, button));
            self.active_buttons.push(button);
            self.press_consumed[button.index()] = true;
            match button {
                MouseButton::Left => {
                    hit.pressed = true;
                    hit.double_clicked = self.input.clicks(MouseButton::Left) >= 2;
                    if sense.text {
                        self.focused = Some(id);
                    }
                }
                MouseButton::Right => hit.secondary_pressed = true,
                MouseButton::Middle => hit.middle_pressed = true,
            }
        }
        // A widget that doesn't take the right button still hears a right
        // press, for a context menu.
        if hit.hovered && !sense.right && self.input.button_pressed(MouseButton::Right) && !self.press_consumed[MouseButton::Right.index()] {
            hit.secondary_pressed = true;
        }
        if let Some((active, button)) = self.active
            && active == id
        {
            hit.held = true;
            hit.held_button = Some(button);
            // Even if another button went down on it since.
            if self.active_buttons.contains(&MouseButton::Left) && self.input.button_released(MouseButton::Left) {
                hit.released = true;
            }
        }
        if hit.hovered {
            hit.wheel = self.input.wheel;
        }
        hit
    }

    // A left press on a text field gives it focus in `hit`. A press anywhere
    // else takes it away here, once every widget has heard the step's input.
    fn take_focus_away(&mut self) {
        let pressed = MouseButton::ALL.iter().any(|&button| self.input.button_pressed(button));
        if pressed && self.focused.is_some() {
            let on = self.hovered.and_then(|hovered| self.targets.iter().find(|target| target.id == hovered)).map(|target| target.owner);
            if on != self.focused {
                self.focused = None;
            }
        }
    }

    // The target with a press is held by the last of its buttons still down.
    fn end_input(&mut self) {
        if let Some((active, _)) = self.active {
            let input = &self.input;
            self.active_buttons.retain(|button| input.button_down(*button));
            self.active = self.active_buttons.last().map(|button| (active, *button));
        }
    }

    fn layout<M: Clone + 'static>(&mut self, tree: &Tree<M>) {
        self.find_targets(tree);
        // Until every popup that's open stays.
        while self.close_stale_popups() {
            self.find_targets(tree);
        }

        // A target that's gone, disabled, or no longer a text field can't
        // keep focus or a press.
        if let Some(focused) = self.focused
            && !self.targets.iter().any(|target| target.id == focused && target.enabled && target.sense.text)
        {
            self.focused = None;
        }
        if let Some((active, _)) = self.active
            && !self.targets.iter().any(|target| target.id == active && target.enabled)
        {
            self.active = None;
            self.active_buttons.clear();
        }

        let topmost = self.topmost(&self.targets, self.modal);
        self.hovered = self.under_pointer(topmost);
        self.modal_shown = self.modal;

        // From this tree and not the last one, so that a frame's cursor is its
        // drawn tree's.
        let hovered = self.hovered.filter(|hovered| self.targets.iter().any(|target| target.id == *hovered && target.part == Part::Whole && target.enabled));
        let held = self.active.map(|(active, _)| active);
        let mut cursor = None;
        let ui: &Interface = self;
        tree.walk(|element| {
            if cursor.is_none()
                && let Some(id) = element.id
                && (hovered == Some(id) || held == Some(id))
            {
                cursor = element.widget.cursor(ui, hovered == Some(id), held == Some(id));
            }
        });
        self.cursor = cursor.unwrap_or(Cursor::Arrow);

        if self.hovered != self.tooltip.candidate {
            self.tooltip = TooltipState {
                candidate: self.hovered,
                since: self.input.time,
                anchor: self.input.pointer.unwrap_or_default(),
                shown: false,
                dismissed: false,
            };
        } else if !self.tooltip.shown {
            self.tooltip.anchor = self.input.pointer.unwrap_or_default();
        }
    }

    fn find_targets<M: Clone + 'static>(&mut self, tree: &Tree<M>) {
        self.targets.clear();
        self.modal = false;
        let bounds = self.bounds();
        if self.performance.is_some() {
            self.cover_on(Layer::Base, Rect::new(0.0, 0.0, self.size.width, self.content_top()), id("PerfBar"));
        }
        self.layout_elements(&tree.elements, true, Layer::Base, bounds);
    }

    // Returns whether any closed.
    fn close_stale_popups(&mut self) -> bool {
        // A dialog closes the popups of what's under it.
        if self.modal
            && let Some(popup) = self.popups.first()
            && self.targets.iter().any(|target| target.id == popup.owner && target.layer < Layer::Dialog)
        {
            self.popups.clear();
            return true;
        }
        // A popup's owner must still lay out popup content, so that a widget
        // that changes kind under a kept name can't leave a stale popup that
        // captures the keys. The owner may be a part, like a menu bar's menu.
        let open = self.popups.len();
        let popup_owners: QuickSet<Id> = self
            .targets
            .iter()
            .filter(|target| target.layer >= Layer::Popup)
            .map(|target| target.owner)
            .collect();
        self.popups.retain(|popup| {
            self.targets
                .iter()
                .any(|target| target.id == popup.owner && target.enabled && popup_owners.contains(&target.owner))
        });
        self.popups.len() != open
    }

    fn layout_elements<M: Clone + 'static>(&mut self, elements: &[Element<M>], enabled: bool, layer: Layer, clip: Rect) {
        for element in elements {
            let enabled = enabled && element.enabled;
            let layer = layer.max(element.widget.layer());
            if layer == Layer::Dialog {
                self.modal = true;
            }
            let clip = if element.widget.layer() > Layer::Base { self.bounds() } else { clip };
            let element_id = element.id.unwrap_or_else(|| cover_id(element.rect));
            match (element.id, element.widget.sense()) {
                (Some(id), Some(sense)) => {
                    let label = element.label.clone().or_else(|| element.widget.label());
                    self.targets.push(Target {
                        id,
                        name: element.name.clone().unwrap_or_default(),
                        label,
                        rect: element.rect.intersect(clip),
                        layer,
                        enabled,
                        sense,
                        kind: element.widget.kind(),
                        listed: true,
                        owner: id,
                        part: Part::Whole,
                    });
                }
                _ if element.widget.covers() => self.cover_on(layer, element.rect.intersect(clip), element_id),
                _ => {}
            }
            let mut parts = Parts {
                ui: self,
                id: element_id,
                name: element.name.as_deref().unwrap_or(""),
                rect: element.rect,
                enabled,
                layer,
                clip,
            };
            element.widget.parts(&mut parts);
            if let Some(items) = &element.context_menu {
                crate::widgets::menu::parts_context_menu(&mut parts, items);
            }
            let children_clip = element.widget.children_clip(&mut parts).map_or(clip, |own| own.intersect(clip));
            self.layout_elements(&element.children, enabled, layer, children_clip);
        }
    }

    // The tooltip is settled before any element draws, so that one that reads
    // it reads this frame's.
    fn draw_tree<M: Clone + 'static>(&mut self, tree: &Tree<M>) {
        self.draw.clear(self.size);
        let bounds = self.bounds();
        let tooltip = self.due_tooltip(tree).and_then(|(tooltip, name, anchor)| crate::widgets::tool_tip::place_tooltip(self, tooltip, anchor).map(|placed| (placed, name)));
        self.shown_tooltip = tooltip.as_ref().map(|(placed, name)| (name.clone(), placed.rect));
        self.tooltip.shown = tooltip.is_some();
        let sources = self.look_sources();
        self.draw_elements(&tree.elements, true, Layer::Base, bounds, &sources);
        if let Some((placed, _)) = &tooltip {
            crate::widgets::tool_tip::draw_tooltip(self, placed);
        }
        if self.performance.is_some() {
            self.perf_bar();
        }
        if self.draws_pointer
            && let Some(at) = self.input.pointer
        {
            let cursor = self.cursor;
            self.draw.set_layer(Layer::Tooltip);
            self.draw.push_clip(Rect::new(0.0, 0.0, self.size.width, self.size.height), true);
            crate::widgets::pointer::draw_pointer(&mut self.painter(), at, cursor);
            self.draw.pop_clip();
        }
    }

    // The tooltip that's due, with its target's name and its anchor.
    fn due_tooltip<M: Clone + 'static>(&self, tree: &Tree<M>) -> Option<(Tooltip, String, Point)> {
        let anchor = self.tooltip_due()?;
        let target = self.targets.iter().find(|target| Some(target.id) == self.hovered)?;
        let mut tooltip = None;
        tree.walk(|element| {
            if tooltip.is_none() && element.id.unwrap_or_else(|| cover_id(element.rect)) == target.owner {
                tooltip = match &target.part {
                    Part::Whole => element.tooltip.clone(),
                    part => element.widget.part_tooltip(part).or_else(|| element.tooltip.clone()),
                };
            }
        });
        tooltip.map(|tooltip| (tooltip, target.name.clone(), anchor))
    }

    fn draw_elements<M: Clone + 'static>(&mut self, elements: &[Element<M>], enabled: bool, layer: Layer, clip: Rect, sources: &LookSources) {
        for element in elements {
            let enabled = enabled && element.enabled;
            let layer = layer.max(element.widget.layer());
            let clip = if element.widget.layer() > Layer::Base { self.bounds() } else { clip };
            let element_id = element.id.unwrap_or_else(|| cover_id(element.rect));
            let look = sources.look(element_id, enabled);
            self.draw.set_layer(layer);
            self.draw.push_clip(clip, true);
            let mut draw = Draw {
                ui: self,
                id: element_id,
                name: element.name.as_deref().unwrap_or(""),
                rect: element.rect,
                look,
                layer,
            };
            element.widget.draw(&mut draw);
            if let Some(items) = &element.context_menu {
                crate::widgets::menu::draw_context_menu(&mut draw, items);
            }
            self.draw.pop_clip();
            let children_clip = {
                let mut parts = Parts {
                    ui: self,
                    id: element_id,
                    name: element.name.as_deref().unwrap_or(""),
                    rect: element.rect,
                    enabled,
                    layer,
                    clip,
                };
                element.widget.children_clip(&mut parts).map_or(clip, |own| own.intersect(clip))
            };
            self.draw_elements(&element.children, enabled, layer, children_clip, sources);
        }
    }

    fn look_sources(&self) -> LookSources {
        let find = |id: Option<Id>| id.and_then(|id| self.targets.iter().find(|target| target.id == id));
        LookSources {
            hovered: find(self.hovered).map(|target| (target.owner, target.part.clone())),
            active: self.active.and_then(|(active, button)| find(Some(active)).map(|target| (target.owner, target.part.clone(), button))),
            focused: find(self.focused).map(|target| (target.owner, !self.modal || target.layer >= Layer::Dialog)),
        }
    }

    // A dialog leaves nothing under it for the pointer to be on.
    fn topmost(&self, targets: &[Target], modal: bool) -> Option<Id> {
        let point = self.input.pointer?;
        let lowest = if modal { Layer::Dialog } else { Layer::Base };
        targets
            .iter()
            .filter(|target| target.layer >= lowest && target.rect.contains(point))
            .fold(None::<&Target>, |best, target| match best {
                Some(best) if best.layer > target.layer => Some(best),
                _ => Some(target),
            })
            .map(|target| target.id)
    }

    // While a target has a press, the pointer is on it or on nothing.
    fn under_pointer(&self, topmost: Option<Id>) -> Option<Id> {
        if self.pointer_away {
            return None;
        }
        match self.active {
            Some((active, _)) => (topmost == Some(active)).then_some(active),
            None => topmost,
        }
    }

    fn hovered_takes_wheel(&self, targets: &[Target]) -> bool {
        let Some(hovered) = self.hovered else { return false };
        let Some(target) = targets.iter().rev().find(|target| target.id == hovered && target.enabled) else { return false };
        match target.sense.wheel {
            Wheel::Taken => true,
            Wheel::WhileFocused => self.focused == Some(target.owner),
            Wheel::Ignored => false,
        }
    }

    pub fn theme(&self) -> &Theme {
        self.next_theme.as_ref().unwrap_or(&self.theme)
    }

    // From this step's view on.
    pub fn toggle_theme(&mut self) {
        let kind = self.theme().kind.other();
        self.next_theme = Some(Theme::new(kind));
    }

    pub fn size(&self) -> Size {
        self.size
    }

    // The program's part of the client area, under the PerfBar.
    pub fn bounds(&self) -> Rect {
        let top = self.content_top();
        Rect::new(0.0, top, self.size.width, (self.size.height - top).max(0.0))
    }

    pub fn content_top(&self) -> f32 {
        if self.performance.is_some() { crate::design::tokens::PERF_BAR_HEIGHT } else { 0.0 }
    }

    // Seconds since the program started: the frames' deltas added up.
    pub fn time(&self) -> f64 {
        self.input.time
    }

    pub fn frame_number(&self) -> u64 {
        self.frame
    }

    // As the PerfBar measures it. Zero without it.
    pub fn stats(&self) -> FrameStats {
        match &self.performance {
            Some(performance) => {
                let summary = performance.summary();
                FrameStats {
                    frames_per_second: summary.frames_per_second as f32,
                    frame_time: summary.frame_time as f32,
                }
            }
            None => FrameStats::default(),
        }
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
    // steps before it.
    pub fn delta(&self) -> f32 {
        self.input.delta
    }

    // For what a program does once a frame, after all of the frame's input.
    pub fn last_step(&self) -> bool {
        self.last_step
    }

    pub fn pointer(&self) -> Option<Point> {
        self.input.pointer
    }

    pub fn modifiers(&self) -> Modifiers {
        self.input.modifiers()
    }

    pub fn tooltips_enabled(&self) -> bool {
        self.tooltips_enabled
    }

    // Not a key that a text field with focus takes, or any while a dialog is
    // open.
    pub fn key_pressed(&self, key: Key) -> bool {
        self.input.key_pressed(key) && !self.is_typed(key) && !self.modal_shown
    }

    // Likewise, but Shift, Ctrl and Alt are always the program's.
    pub fn key_down(&self, key: Key) -> bool {
        self.input.key_down(key) && !(self.typing && !key.is_modifier() && !key.is_function()) && !self.modal_shown
    }

    // With exactly these modifiers.
    pub fn shortcut(&self, modifiers: Modifiers, key: Key) -> bool {
        self.input.modifiers() == modifiers && self.key_pressed(key)
    }

    pub fn is_focused(&self, name: &str) -> bool {
        self.focused == Some(id(name))
    }

    // Ctrl's shortcuts and the function keys stay the program's.
    fn is_typed(&self, key: Key) -> bool {
        self.typing && !key.is_function() && !self.input.modifiers().control
    }

    pub(crate) fn painter(&mut self) -> Painter<'_> {
        Painter {
            list: &mut self.draw,
            fonts: &mut self.fonts,
            theme: &self.theme,
        }
    }

    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.fonts.measure(text, style)
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.fonts
    }

    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    // Stops the pointer over the area, without a target that scripts see.
    pub(crate) fn cover_on(&mut self, layer: Layer, rect: Rect, owner: Id) {
        self.targets.push(Target {
            id: cover_id(rect),
            name: String::new(),
            label: None,
            rect,
            layer,
            enabled: true,
            sense: Sense::NONE,
            kind: "Surface",
            listed: false,
            owner,
            part: Part::Named("Cover".to_string()),
        });
    }

    // How many shapes, glyphs, lines, arcs and polygons the frame drew. For
    // benchmarks.
    pub fn instance_count(&self) -> usize {
        self.draw.instance_count()
    }

    // A popup whose owner is in an open popup opens over it, like a submenu.
    // Any other closes the open ones first.
    pub(crate) fn open_popup(&mut self, owner: Id, name: &str) {
        let in_popup = self.targets.iter().any(|target| target.id == owner && target.layer == Layer::Popup);
        if !in_popup {
            self.popups.clear();
        } else if let Some(index) = self.popups.iter().position(|popup| popup.owner == owner) {
            self.popups.truncate(index);
        }
        self.popups.push(Popup {
            owner,
            name: name.to_string(),
        });
    }

    // With those over it.
    pub(crate) fn close_popup(&mut self, owner: Id) {
        if let Some(index) = self.popups.iter().position(|popup| popup.owner == owner) {
            self.popups.truncate(index);
        }
    }

    pub(crate) fn popup_open(&self, owner: Id) -> bool {
        self.popups.iter().any(|popup| popup.owner == owner)
    }

    pub fn any_popup(&self) -> bool {
        !self.popups.is_empty()
    }

    // Whether a dialog is open.
    pub fn modal(&self) -> bool {
        self.modal
    }

    // Where the tooltip is anchored, if it should show now.
    fn tooltip_due(&self) -> Option<Point> {
        let due = self.tooltips_enabled
            && self.active.is_none()
            && self.popups.is_empty()
            && self.hovered.is_some()
            && self.tooltip.candidate == self.hovered
            && !self.tooltip.dismissed
            && self.input.time - self.tooltip.since >= TOOLTIP_DELAY;
        due.then_some(self.tooltip.anchor)
    }

    pub(crate) fn memory<T: Default + 'static>(&mut self, id: Id) -> &mut T {
        self.memory
            .entry((id, TypeId::of::<T>()))
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut::<T>()
            .expect("memory is keyed by its type")
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    // Of the last tree laid out.
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    // The first of them, if the name is used twice.
    pub fn target(&self, name: &str) -> Option<&Target> {
        let id = id(name);
        self.targets.iter().find(|target| target.id == id && target.listed)
    }

    fn listed_name(&self, id: Option<Id>) -> Option<&str> {
        let id = id?;
        self.targets.iter().find(|target| target.id == id && target.listed).map(|target| target.name.as_str())
    }

    pub fn hovered_name(&self) -> Option<&str> {
        self.listed_name(self.hovered)
    }

    pub fn pressed_name(&self) -> Option<&str> {
        self.listed_name(self.active.map(|(id, _)| id))
    }

    pub fn focused_name(&self) -> Option<&str> {
        self.listed_name(self.focused)
    }

    pub fn popup_name(&self) -> Option<&str> {
        self.popups.last().map(|popup| popup.name.as_str())
    }

    pub fn tooltip_name(&self) -> Option<&str> {
        self.shown_tooltip.as_ref().map(|(name, _)| name.as_str())
    }

    // What scripts save and check.
    pub fn state(&self) -> json::Value {
        use json::Value;
        let area = |rect: Rect| Value::from(vec![rect.x as f64, rect.y as f64, rect.width as f64, rect.height as f64]);
        let name = |name: Option<&str>| name.map_or(Value::Null, Value::from);
        let mut targets: Vec<(String, Value)> = Vec::new();
        for target in self.targets.iter().filter(|target| target.listed) {
            if targets.iter().any(|(name, _)| *name == target.name) {
                continue;
            }
            let mut members = vec![
                ("Area".to_string(), area(target.rect)),
                ("Kind".to_string(), Value::from(target.kind)),
                ("Enabled".to_string(), Value::from(target.enabled)),
            ];
            if let Some(label) = &target.label {
                members.push(("Label".to_string(), Value::from(label.as_str())));
            }
            targets.push((target.name.clone(), Value::Object(members)));
        }
        let tooltip = match &self.shown_tooltip {
            Some((name, rect)) => Value::Object(vec![("Name".to_string(), Value::from(name.as_str())), ("Area".to_string(), area(*rect))]),
            None => Value::Null,
        };
        let pointer = self.input.pointer.map_or(Value::Null, |point| Value::from(vec![point.x as f64, point.y as f64]));
        Value::Object(vec![
            ("Theme".to_string(), Value::from(self.theme.kind.name())),
            ("Size".to_string(), Value::from(vec![self.size.width as f64, self.size.height as f64])),
            ("Pointer".to_string(), pointer),
            ("Hovered".to_string(), name(self.hovered_name())),
            ("Pressed".to_string(), name(self.pressed_name())),
            ("Focused".to_string(), name(self.focused_name())),
            ("Popup".to_string(), name(self.popup_name())),
            ("Dialog".to_string(), Value::from(self.modal)),
            ("Tooltip".to_string(), tooltip),
            ("Targets".to_string(), Value::Object(targets)),
        ])
    }
}

// The reader takes the platform's shortcuts, and scripts can't press them, so
// none may come in a frame's events. `held` are the modifiers held as the frame
// starts.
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

// A cover is no widget, so its id is a hash of where it is.
fn cover_id(rect: Rect) -> Id {
    let mut hash: u64 = 0x84222325_cbf29ce4;
    for value in [rect.x, rect.y, rect.width, rect.height] {
        hash ^= value.to_bits() as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

// With whether the keys reach it under an open dialog.
fn owner_of_focus(targets: &[Target], modal_shown: bool, focused: Option<Id>) -> Option<(Id, bool)> {
    let focused = focused?;
    targets
        .iter()
        .find(|target| target.id == focused)
        .map(|target| (target.owner, !modal_shown || target.layer >= Layer::Dialog))
}

// Every element with its enabling and its layer, in drawing order.
fn collect<'a, M: 'static>(elements: &'a [Element<M>], enabled: bool, layer: Layer, out: &mut Vec<(&'a Element<M>, bool, Layer)>) {
    for element in elements {
        let enabled = enabled && element.enabled;
        let layer = layer.max(element.widget.layer());
        out.push((element, enabled, layer));
        collect(&element.children, enabled, layer, out);
    }
}

// What a program's `view` and `input` see: Interface's getters, and the fonts
// to measure text with.
pub struct Ui<'a> {
    pub(crate) inner: &'a mut Interface,
}

impl Deref for Ui<'_> {
    type Target = Interface;

    fn deref(&self) -> &Interface {
        self.inner
    }
}

impl Ui<'_> {
    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.inner.fonts.measure(text, style)
    }

    pub fn measure_wrapped(&mut self, text: &str, style: TextStyle, width: f32) -> Size {
        self.inner.fonts.measure_wrapped(text, style, width)
    }

    pub fn paragraph_height(&mut self, width: f32, text: &str, style: TextStyle) -> f32 {
        self.inner.fonts.measure_wrapped(text, style, width).height
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.inner.fonts
    }

    // What a widget keeps between frames, like how far it's scrolled.
    pub fn memory<T: Default + Clone + 'static>(&mut self, name: &str) -> T {
        self.inner.memory::<T>(id(name)).clone()
    }
}

// What a program's `update` works with: Interface's getters, and requests.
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
    // It's applied after the messages before it, in this step.
    pub fn send(&mut self, message: M) {
        self.queue.push_back(message);
    }

    pub fn toggle_theme(&mut self) {
        self.inner.toggle_theme();
    }

    // Once the step's messages are applied. The frame's later steps don't
    // happen.
    pub fn close(&mut self) {
        self.inner.requests.push(Request::Close);
    }

    pub fn notify(&mut self, notice: Notice) {
        self.inner.notices.push(notice);
    }

    // Whether the tree that the step's input was on had a dialog.
    #[allow(clippy::misnamed_getters)]
    pub fn modal(&self) -> bool {
        self.inner.modal_shown
    }

    pub fn close_popups(&mut self) {
        self.inner.popups.clear();
    }
}
