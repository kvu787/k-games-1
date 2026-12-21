// WinUI's SelectorBar, and the Windows Community Toolkit's Segmented.

use crate::core::interaction::{ControlState, Interaction, Part, Sense};
use crate::core::interface::Ui;
use crate::core::tree::{Dispatch, Draw, Parts, Widget};
use crate::design::controls::{BUTTON_ICON_GAP, SELECTOR_BAR_ITEM_PADDING, SELECTOR_BAR_PADDING, SELECTOR_BAR_PILL_HEIGHT, SELECTOR_BAR_PILL_WIDTH};
use crate::design::icons::Icon;
use crate::design::tokens::{BODY, ICON, RADIUS_CONTROL};
use crate::drawing::geometry::{Point, Rect};
use crate::drawing::painter::{Align, Border};
use crate::drawing::text::Fonts;
use crate::widgets::widget::{Elevation, Reaction, react};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub icon: Option<Icon>,
}

impl From<&str> for Choice {
    fn from(label: &str) -> Self {
        Choice { label: label.to_string(), icon: None }
    }
}

impl From<String> for Choice {
    fn from(label: String) -> Self {
        Choice { label, icon: None }
    }
}

impl From<(Icon, &str)> for Choice {
    fn from((icon, label): (Icon, &str)) -> Self {
        Choice {
            label: label.to_string(),
            icon: Some(icon),
        }
    }
}

fn choice_width(fonts: &mut Fonts, choice: &Choice) -> f32 {
    let icon = if choice.icon.is_some() { ICON + BUTTON_ICON_GAP } else { 0.0 };
    (icon + fonts.measure(&choice.label, BODY).width).ceil()
}

// An item's target is named by its label, or its index if the label is empty or
// another item's too.
fn suffix(items: &[Choice], index: usize) -> String {
    let label = &items[index].label;
    if label.is_empty() || items.iter().filter(|item| item.label == *label).count() > 1 { index.to_string() } else { label.clone() }
}

fn chosen(interaction: &Interaction, selected: usize) -> Option<usize> {
    interaction.hits.iter().find_map(|(part, hit)| if hit.pressed { part.index() } else { None }).filter(|index| *index != selected)
}

pub struct SelectorBar<M> {
    selected: usize,
    items: Vec<Choice>,
    on_select: Option<Reaction<usize, M>>,
}

impl<M: Clone + 'static> SelectorBar<M> {
    pub fn new<C: Into<Choice> + Clone>(selected: usize, items: &[C]) -> Self {
        Self {
            selected,
            items: items.iter().map(|item| item.clone().into()).collect(),
            on_select: None,
        }
    }

    pub fn on_select(mut self, reaction: impl Fn(usize) -> M + 'static) -> Self {
        self.on_select = Some(react(reaction));
        self
    }

    pub fn width<C: Into<Choice> + Clone>(ui: &mut Ui, items: &[C]) -> f32 {
        items.iter().map(|item| choice_width(ui.fonts(), &item.clone().into()) + SELECTOR_BAR_ITEM_PADDING.horizontal() + 2.0).sum()
    }

    fn item_rects(&self, fonts: &mut Fonts, rect: Rect) -> Vec<Rect> {
        let items_area = rect.pad(SELECTOR_BAR_PADDING);
        let mut x = items_area.x;
        self.items
            .iter()
            .map(|item| {
                let width = choice_width(fonts, item) + SELECTOR_BAR_ITEM_PADDING.horizontal() + 2.0;
                let item_rect = Rect::new(x, items_area.y, width, items_area.height);
                x += width;
                item_rect
            })
            .collect()
    }
}

impl<M: Clone + 'static> Widget<M> for SelectorBar<M> {
    fn kind(&self) -> &'static str {
        "SelectorBar"
    }

    fn label(&self) -> Option<String> {
        self.items.get(self.selected).map(|item| item.label.clone())
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::CLICK)
    }

    fn parts(&self, ctx: &mut Parts) {
        let rect = ctx.rect();
        let rects = self.item_rects(ctx.fonts(), rect);
        for (index, (item, item_rect)) in self.items.iter().zip(rects).enumerate() {
            ctx.part(Part::Index(index), &suffix(&self.items, index), item_rect, Sense::CLICK, "SelectorBarItem", Some(item.label.clone()));
        }
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        if let Some(index) = chosen(interaction, self.selected)
            && let Some(reaction) = &self.on_select
        {
            ctx.send(reaction(index));
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let rects = self.item_rects(ctx.fonts(), rect);
        let look = ctx.look().clone();
        for (index, (item, item_rect)) in self.items.iter().zip(rects).enumerate() {
            let part = Part::Index(index);
            let selected = self.selected == index;
            let state = look.part_state(&part);
            {
                let mut painter = ctx.painter();
                let theme = painter.theme();
                let color = match (selected, state) {
                    (_, ControlState::Disabled) => theme.text_disabled,
                    (false, ControlState::Pressed) => theme.text_tertiary,
                    (_, ControlState::PointerOver) | (true, ControlState::Pressed) => theme.text_secondary,
                    _ => theme.text_primary,
                };
                let pill_color = if state == ControlState::Disabled { theme.accent_disabled } else { theme.accent };
                let content = item_rect.pad(SELECTOR_BAR_ITEM_PADDING);
                let text_line = Rect::new(content.x, content.y, content.width, BODY.line_height);
                let mut text_x = content.x;
                if let Some(icon) = item.icon {
                    painter.icon(Point::new(text_x + ICON / 2.0, text_line.center().y), icon, ICON * 0.8, color);
                    text_x += ICON + BUTTON_ICON_GAP;
                }
                painter.text_in(Rect::new(text_x, text_line.y, content.right() - text_x, text_line.height), &item.label, BODY, color, Align::Start);
                if selected {
                    let pill = Rect::new(item_rect.center().x - SELECTOR_BAR_PILL_WIDTH / 2.0, text_line.bottom() + 3.0, SELECTOR_BAR_PILL_WIDTH, SELECTOR_BAR_PILL_HEIGHT);
                    painter.rounded(pill, 1.0, pill_color);
                }
            }
            if selected {
            }
        }
    }
}

pub struct Segmented<M> {
    selected: usize,
    items: Vec<Choice>,
    on_select: Option<Reaction<usize, M>>,
}

impl<M: Clone + 'static> Segmented<M> {
    pub fn new<C: Into<Choice> + Clone>(selected: usize, items: &[C]) -> Self {
        Self {
            selected,
            items: items.iter().map(|item| item.clone().into()).collect(),
            on_select: None,
        }
    }

    pub fn on_select(mut self, reaction: impl Fn(usize) -> M + 'static) -> Self {
        self.on_select = Some(react(reaction));
        self
    }

    fn segment(&self, rect: Rect, index: usize) -> Rect {
        let count = self.items.len().max(1);
        let inner = rect.inset(2.0);
        let segment_width = inner.width / count as f32;
        Rect::new(inner.x + segment_width * index as f32, inner.y, segment_width, inner.height).round()
    }
}

impl<M: Clone + 'static> Widget<M> for Segmented<M> {
    fn kind(&self) -> &'static str {
        "Segmented"
    }

    fn label(&self) -> Option<String> {
        self.items.get(self.selected).map(|item| item.label.clone())
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::CLICK)
    }

    fn parts(&self, ctx: &mut Parts) {
        let rect = ctx.rect();
        for (index, item) in self.items.iter().enumerate() {
            ctx.part(Part::Index(index), &suffix(&self.items, index), self.segment(rect, index), Sense::CLICK, "SegmentedItem", Some(item.label.clone()));
        }
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        if let Some(index) = chosen(interaction, self.selected)
            && let Some(reaction) = &self.on_select
        {
            ctx.send(reaction(index));
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let look = ctx.look().clone();
        let enabled = ctx.enabled();
        {
            let mut painter = ctx.painter();
            let theme = painter.theme();
            painter.shape(rect, RADIUS_CONTROL, theme.control_alt_fill_secondary, Some(Border::new(theme.control_stroke, 1.0)));
            let raised = self.segment(rect, self.selected);
            let fill = if enabled { theme.control_fill } else { theme.control_fill_disabled };
            painter.shape(raised, RADIUS_CONTROL - 1.0, fill, Some(Elevation::Control.border(theme, raised)));
        }
        for (index, item) in self.items.iter().enumerate() {
            let part = Part::Index(index);
            let segment = self.segment(rect, index);
            let selected = self.selected == index;
            let state = look.part_state(&part);
            {
                let mut painter = ctx.painter();
                let theme = painter.theme();
                let hover = match (selected, state) {
                    (false, ControlState::PointerOver) => theme.subtle_fill_secondary,
                    (false, ControlState::Pressed) => theme.subtle_fill_tertiary,
                    _ => theme.subtle_fill_transparent,
                };
                let color = match state {
                    ControlState::Disabled => theme.text_disabled,
                    ControlState::Pressed => theme.text_secondary,
                    _ => theme.text_primary,
                };
                let accent = theme.accent;
                painter.rounded(segment.inset(1.0), RADIUS_CONTROL - 1.0, hover);
                let width = item.icon.map_or(0.0, |_| ICON + if item.label.is_empty() { 0.0 } else { BUTTON_ICON_GAP })
                    + if item.label.is_empty() { 0.0 } else { painter.measure(&item.label, BODY).width };
                let mut x = (segment.center().x - width / 2.0).max(segment.x + 4.0).round();
                if let Some(icon) = item.icon {
                    painter.icon(Point::new(x + ICON / 2.0, segment.center().y), icon, ICON, color);
                    x += ICON + BUTTON_ICON_GAP;
                }
                if !item.label.is_empty() {
                    painter.text_fit(Rect::new(x, segment.y, segment.right() - x - 4.0, segment.height), &item.label, BODY, color, Align::Start);
                }
                if selected {
                    let pill = Rect::new(segment.center().x - 8.0, segment.bottom() - 4.0, 16.0, 3.0);
                    painter.rounded(pill, 1.5, accent);
                }
            }
            if selected {
            }
        }
    }
}
