// WinUI's MenuFlyout, which a button, a MenuBar's item or a right-click on an
// element opens, and MenuBar. Items are named "<menu>/<label>".

use crate::core::interaction::{ControlState, Id, Interaction, Part, Sense, id};
use crate::core::interface::Ui;
use crate::core::tree::{Dispatch, Draw, Parts, Widget};
use crate::design::controls::{
    MENU_BAR_ITEM_MARGIN, MENU_BAR_ITEM_PADDING, MENU_FLYOUT_MIN_WIDTH, MENU_FLYOUT_PADDING, MENU_ITEM_ACCELERATOR_GAP, MENU_ITEM_CHECK_GLYPH,
    MENU_ITEM_CHEVRON_SIZE, MENU_ITEM_HEIGHT, MENU_ITEM_ICON_SIZE, MENU_ITEM_MARGIN, MENU_ITEM_PADDING, MENU_ITEM_PLACEHOLDER,
    MENU_SEPARATOR_HEIGHT,
};
use crate::design::icons::Icon;
use crate::design::tokens::{BODY, CAPTION, RADIUS_CONTROL, RADIUS_OVERLAY, SPACE_S};
use crate::drawing::geometry::{Point, Rect};
use crate::drawing::painter::{Align, Border, Layer};
use crate::drawing::text::Fonts;

pub struct MenuItem<M> {
    label: String,
    icon: Option<Icon>,
    accelerator: Option<String>,
    enabled: bool,
    checked: Option<bool>,
    message: Option<M>,
    submenu: Option<Vec<MenuItem<M>>>,
    separator: bool,
}

impl<M: Clone + 'static> MenuItem<M> {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            accelerator: None,
            enabled: true,
            checked: None,
            message: None,
            submenu: None,
            separator: false,
        }
    }

    pub fn submenu(label: impl Into<String>, items: Vec<MenuItem<M>>) -> Self {
        Self {
            submenu: Some(items),
            ..Self::new(label)
        }
    }

    pub fn separator() -> Self {
        Self {
            separator: true,
            ..Self::new("")
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn accelerator(mut self, text: impl Into<String>) -> Self {
        self.accelerator = Some(text.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn on_choose(mut self, message: M) -> Self {
        self.message = Some(message);
        self
    }

    fn is_enabled(&self) -> bool {
        self.enabled && !self.separator
    }

    fn height(&self) -> f32 {
        if self.separator { MENU_SEPARATOR_HEIGHT } else { MENU_ITEM_HEIGHT + MENU_ITEM_MARGIN.vertical() }
    }
}

// The menu's bottom goes at `above` if there's no room under its origin.
#[derive(Default, Clone)]
pub(crate) struct MenuState {
    origin: Point,
    above: f32,
    open_submenu: Option<usize>,
}

struct MenuLayout {
    panel: Rect,
    has_icons: bool,
    has_checks: bool,
}

fn layout<M: Clone + 'static>(fonts: &mut Fonts, bounds: Rect, origin: Point, above: f32, items: &[MenuItem<M>]) -> MenuLayout {
    let has_icons = items.iter().any(|item| item.icon.is_some());
    let has_checks = items.iter().any(|item| item.checked.is_some());
    let indent = MENU_ITEM_PLACEHOLDER * (has_icons as u32 + has_checks as u32) as f32;
    let mut width: f32 = MENU_FLYOUT_MIN_WIDTH;
    for item in items {
        let text = if item.separator {
            0.0
        } else if item.submenu.is_some() {
            fonts.measure(&item.label, BODY).width + MENU_ITEM_ACCELERATOR_GAP + MENU_ITEM_CHEVRON_SIZE
        } else {
            fonts.measure(&item.label, BODY).width + item.accelerator.as_ref().map_or(0.0, |text| MENU_ITEM_ACCELERATOR_GAP + fonts.measure(text, CAPTION).width)
        };
        width = width.max(MENU_ITEM_MARGIN.horizontal() + MENU_ITEM_PADDING.horizontal() + indent + text);
    }
    let width = width.ceil();
    let height = MENU_FLYOUT_PADDING.vertical() + items.iter().map(MenuItem::height).sum::<f32>();
    let mut y = origin.y;
    if y + height > bounds.bottom() - SPACE_S {
        y = (above - height).max(bounds.y + SPACE_S);
    }
    let x = origin.x.clamp(bounds.x + SPACE_S, (bounds.right() - width - SPACE_S).max(bounds.x));
    MenuLayout {
        panel: Rect::new(x.round(), y.round(), width, height),
        has_icons,
        has_checks,
    }
}

fn slots<M: Clone + 'static>(panel: Rect, items: &[MenuItem<M>]) -> Vec<Rect> {
    let mut top = panel.y + MENU_FLYOUT_PADDING.top;
    items
        .iter()
        .map(|item| {
            let slot = Rect::new(panel.x, top, panel.width, item.height());
            top += item.height();
            slot
        })
        .collect()
}

fn item_name<M>(menu: &str, item: &MenuItem<M>) -> String {
    format!("{menu}/{}", item.label)
}

fn child_name(item_name: &str) -> String {
    format!("{item_name}/Menu")
}

pub(crate) fn open_menu<M>(ctx: &mut Dispatch<M>, owner: Id, name: &str, origin: Point, above: f32) {
    ctx.open_popup_of(owner, name);
    let state = ctx.memory_of::<MenuState>(id(name));
    state.origin = origin;
    state.above = above;
    state.open_submenu = None;
}

pub(crate) fn parts_menu<M: Clone + 'static>(ctx: &mut Parts, name: &str, owner: Id, items: &[MenuItem<M>]) {
    if !ctx.popup_open_of(owner) {
        return;
    }
    let state = ctx.memory_of::<MenuState>(id(name)).clone();
    let bounds = ctx.bounds();
    let layout = layout(ctx.fonts(), bounds, state.origin, state.above, items);
    ctx.part_on(Layer::Popup, Part::Named(name.to_string()), name, layout.panel, Sense::NONE, "MenuFlyout", None);
    for (item, slot) in items.iter().zip(slots(layout.panel, items)) {
        if item.separator {
            continue;
        }
        let rect = slot.pad(MENU_ITEM_MARGIN);
        let item_name = item_name(name, item);
        ctx.part_on_enabled(Layer::Popup, Part::Named(item_name.clone()), &item_name, rect, Sense::CLICK, "MenuFlyoutItem", Some(item.label.clone()), item.enabled);
    }
    if let Some(index) = state.open_submenu
        && let Some(item) = items.get(index)
        && let Some(children) = &item.submenu
    {
        let item_name = item_name(name, item);
        parts_menu(ctx, &child_name(&item_name), id(&item_name), children);
    }
}

pub(crate) fn interact_menu<M: Clone + 'static>(interaction: &Interaction, ctx: &mut Dispatch<M>, name: &str, owner: Id, items: &[MenuItem<M>]) {
    if !ctx.popup_open_of(owner) {
        return;
    }
    let menu_id = id(name);
    let mut state = std::mem::take(ctx.memory_of::<MenuState>(menu_id));
    let mut open_child: Option<usize> = state.open_submenu;
    let mut close_all = false;
    for (index, item) in items.iter().enumerate() {
        if item.separator {
            continue;
        }
        let part = Part::Named(item_name(name, item));
        let Some(hit) = interaction.hit(&part) else {
            continue;
        };
        if hit.hovered {
            if item.submenu.is_some() {
                open_child = Some(index);
            } else if open_child.is_some() {
                open_child = None;
            }
        }
        if hit.pressed && item.is_enabled() {
            match item.submenu {
                Some(_) => open_child = Some(index),
                None => {
                    if let Some(message) = &item.message {
                        ctx.send(message.clone());
                    }
                    close_all = true;
                }
            }
        }
    }
    state.open_submenu = open_child;
    *ctx.memory_of::<MenuState>(menu_id) = state;

    if let Some(index) = open_child
        && let Some(item) = items.get(index)
        && let Some(children) = &item.submenu
    {
        let item_name = item_name(name, item);
        let item_id = id(&item_name);
        let child = child_name(&item_name);
        if !ctx.popup_open_of(item_id) {
            // First, as closing a popup closes those opened after it.
            for sibling in items.iter().filter(|sibling| sibling.submenu.is_some()) {
                let sibling_id = id(&self::item_name(name, sibling));
                if sibling_id != item_id {
                    ctx.close_popup_of(sibling_id);
                }
            }
            let bounds = ctx.bounds();
            let menu = ctx.memory_of::<MenuState>(menu_id).clone();
            let layout = layout(ctx.fonts(), bounds, menu.origin, menu.above, items);
            let slot = slots(layout.panel, items)[index];
            let rect = slot.pad(MENU_ITEM_MARGIN);
            ctx.open_popup_of(item_id, &child);
            let state = ctx.memory_of::<MenuState>(id(&child));
            state.origin = Point::new(rect.right() + MENU_ITEM_MARGIN.right, rect.y - MENU_FLYOUT_PADDING.top - MENU_ITEM_MARGIN.top);
            state.above = state.origin.y;
            state.open_submenu = None;
        }
        interact_menu(interaction, ctx, &child, item_id, children);
    } else {
        for item in items.iter().filter(|item| item.submenu.is_some()) {
            ctx.close_popup_of(id(&item_name(name, item)));
        }
    }
    if close_all {
        ctx.close_popups();
    }
}

pub(crate) fn draw_menu<M: Clone + 'static>(ctx: &mut Draw, name: &str, owner: Id, items: &[MenuItem<M>]) {
    if !ctx.popup_open_of(owner) {
        return;
    }
    let state = ctx.memory_of::<MenuState>(id(name)).clone();
    let bounds = ctx.bounds();
    let layout = layout(ctx.fonts(), bounds, state.origin, state.above, items);
    let panel = layout.panel;
    let look = ctx.look().clone();
    let theme = ctx.theme().clone();
    let mut painter = ctx.painter();
    let layer_before = painter.layer();
    painter.set_layer(Layer::Popup);
    painter.push_clip_over(bounds);
    painter.shape(panel, RADIUS_OVERLAY, theme.acrylic, Some(Border::new(theme.surface_stroke_flyout, 1.0)));
    for (index, (item, slot)) in items.iter().zip(slots(panel, items)).enumerate() {
        if item.separator {
            let line = Rect::new(panel.x + 1.0, slot.y + 1.0, panel.width - 2.0, 1.0);
            painter.fill(line, theme.divider);
            continue;
        }
        let rect = slot.pad(MENU_ITEM_MARGIN);
        let part = Part::Named(item_name(name, item));
        let state_now = if item.enabled { look.part_state(&part) } else { ControlState::Disabled };
        let submenu_open = state.open_submenu == Some(index);
        let background = match state_now {
            ControlState::Pressed => theme.subtle_fill_tertiary,
            ControlState::PointerOver => theme.subtle_fill_secondary,
            _ if submenu_open => theme.subtle_fill_secondary,
            _ => theme.subtle_fill_transparent,
        };
        let foreground = if state_now == ControlState::Disabled { theme.text_disabled } else { theme.text_primary };
        let secondary = match state_now {
            ControlState::Disabled => theme.text_disabled,
            ControlState::Pressed => theme.text_tertiary,
            _ => theme.text_secondary,
        };
        let content = rect.pad(MENU_ITEM_PADDING);
        painter.rounded(rect, RADIUS_CONTROL, background);
        let mut x = content.x;
        if layout.has_checks {
            if item.checked == Some(true) {
                painter.icon(Point::new(x + MENU_ITEM_CHECK_GLYPH / 2.0, rect.center().y), Icon::CheckMark, MENU_ITEM_CHECK_GLYPH, foreground);
            }
            x += MENU_ITEM_PLACEHOLDER;
        }
        if layout.has_icons {
            if let Some(icon) = item.icon {
                painter.icon(Point::new(x + MENU_ITEM_ICON_SIZE / 2.0, rect.center().y), icon, MENU_ITEM_ICON_SIZE, foreground);
            }
            x += MENU_ITEM_PLACEHOLDER;
        }
        painter.text_in(Rect::new(x, rect.y, content.right() - x, rect.height), &item.label, BODY, foreground, Align::Start);
        if item.submenu.is_some() {
            let center = Point::new(content.right() - MENU_ITEM_CHEVRON_SIZE / 2.0, rect.center().y);
            painter.icon(center, Icon::ChevronRightMed, MENU_ITEM_CHEVRON_SIZE, secondary);
        } else if let Some(text) = &item.accelerator {
            painter.text_in(content, text, CAPTION, secondary, Align::End);
        }
    }
    painter.pop_clip();
    painter.set_layer(layer_before);
    if let Some(index) = state.open_submenu
        && let Some(item) = items.get(index)
        && let Some(children) = &item.submenu
    {
        let item_name = item_name(name, item);
        draw_menu(ctx, &child_name(&item_name), id(&item_name), children);
    }
}

fn context_menu_name(element: &str) -> String {
    format!("{element}/ContextMenu")
}

pub(crate) fn parts_context_menu<M: Clone + 'static>(ctx: &mut Parts, items: &[MenuItem<M>]) {
    let name = context_menu_name(ctx.name());
    let owner = ctx.id();
    parts_menu(ctx, &name, owner, items);
}

pub(crate) fn interact_context_menu<M: Clone + 'static>(interaction: &Interaction, ctx: &mut Dispatch<M>, items: &[MenuItem<M>]) {
    let name = context_menu_name(ctx.name());
    let owner = ctx.id();
    let hit = interaction.whole();
    if hit.secondary_pressed
        && let Some(pointer) = ctx.pointer()
    {
        open_menu(ctx, owner, &name, pointer, pointer.y);
    }
    interact_menu(interaction, ctx, &name, owner, items);
}

pub(crate) fn draw_context_menu<M: Clone + 'static>(ctx: &mut Draw, items: &[MenuItem<M>]) {
    let name = context_menu_name(ctx.name());
    let owner = ctx.id();
    draw_menu(ctx, &name, owner, items);
}

// Items are named "<name>/<title>", and their menus "<name>/<title>/Menu".
pub struct MenuBar<M> {
    menus: Vec<(String, Vec<MenuItem<M>>)>,
}

impl<M: Clone + 'static> MenuBar<M> {
    pub fn new(menus: Vec<(impl Into<String>, Vec<MenuItem<M>>)>) -> Self {
        Self {
            menus: menus.into_iter().map(|(title, items)| (title.into(), items)).collect(),
        }
    }

    pub fn width(&self, ui: &mut Ui) -> f32 {
        self.menus.iter().map(|(title, _)| ui.measure(title, BODY).width.ceil() + MENU_BAR_ITEM_PADDING.horizontal() + MENU_BAR_ITEM_MARGIN.horizontal()).sum()
    }

    fn items(&self, fonts: &mut Fonts, rect: Rect) -> Vec<Rect> {
        let mut x = rect.x;
        self.menus
            .iter()
            .map(|(title, _)| {
                let width = fonts.measure(title, BODY).width.ceil() + MENU_BAR_ITEM_PADDING.horizontal();
                let slot = Rect::new(x, rect.y, width + MENU_BAR_ITEM_MARGIN.horizontal(), rect.height);
                x += slot.width;
                slot.pad(MENU_BAR_ITEM_MARGIN)
            })
            .collect()
    }

    fn item_name(name: &str, title: &str) -> String {
        format!("{name}/{title}")
    }
}

impl<M: Clone + 'static> Widget<M> for MenuBar<M> {
    fn kind(&self) -> &'static str {
        "MenuBar"
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::NONE)
    }

    fn parts(&self, ctx: &mut Parts) {
        let rect = ctx.rect();
        let rects = self.items(ctx.fonts(), rect);
        for ((title, items), item) in self.menus.iter().zip(rects) {
            let item_name = Self::item_name(ctx.name(), title);
            ctx.part(Part::Named(item_name.clone()), title, item, Sense::CLICK, "MenuBarItem", Some(title.clone()));
            let menu_name = child_name(&item_name);
            parts_menu(ctx, &menu_name, id(&item_name), items);
        }
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        let rect = ctx.rect();
        let rects = self.items(ctx.fonts(), rect);
        let any_open = self.menus.iter().any(|(title, _)| ctx.popup_open_of(id(&Self::item_name(ctx.name(), title))));
        for ((title, items), item) in self.menus.iter().zip(rects) {
            let item_name = Self::item_name(ctx.name(), title);
            let item_id = id(&item_name);
            let menu_name = child_name(&item_name);
            let part = Part::Named(item_name.clone());
            let hit = interaction.hit(&part).cloned().unwrap_or_default();
            let open = ctx.popup_open_of(item_id);
            if hit.pressed || (any_open && !open && hit.hovered) {
                if open {
                    ctx.close_popup_of(item_id);
                } else {
                    open_menu(ctx, item_id, &menu_name, Point::new(item.x, item.bottom() + 4.0), item.y - 4.0);
                }
            }
            interact_menu(interaction, ctx, &menu_name, item_id, items);
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let rects = self.items(ctx.fonts(), rect);
        let look = ctx.look().clone();
        for ((title, items), item) in self.menus.iter().zip(rects) {
            let item_name = Self::item_name(ctx.name(), title);
            let item_id = id(&item_name);
            let part = Part::Named(item_name.clone());
            let open = ctx.popup_open_of(item_id);
            let state = look.part_state(&part);
            let theme = ctx.theme();
            let background = match state {
                ControlState::Pressed => theme.subtle_fill_tertiary,
                _ if open => theme.subtle_fill_tertiary,
                ControlState::PointerOver => theme.subtle_fill_secondary,
                _ => theme.subtle_fill_transparent,
            };
            let foreground = if state == ControlState::Disabled { theme.text_disabled } else { theme.text_primary };
            let mut painter = ctx.painter();
            painter.rounded(item, RADIUS_CONTROL, background);
            painter.text_in(item, title, BODY, foreground, Align::Center);
            draw_menu(ctx, &child_name(&item_name), item_id, items);
        }
    }
}
