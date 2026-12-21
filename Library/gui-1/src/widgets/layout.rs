// Laying out a card's content top to bottom, and a 3D view's area.

use crate::core::interaction::{Cursor, Interaction, Sense};
use crate::core::interface::{Interface, Ui};
use crate::core::tree::{Dispatch, Tree, Widget};
use crate::design::controls::TEXT_BOX_HEADER_GAP;
use crate::design::tokens::{BODY, BODY_STRONG, CAPTION, CARD_PADDING, CONTROL_HEIGHT, FORM_ROW_GAP, SPACE_S, SPACE_XS};
use crate::drawing::geometry::{Point, Rect};
use crate::input::devices::{Modifiers, MouseButton};
use crate::widgets::text::{Divider, Text};
use crate::widgets::widget::{Reaction, react};

pub struct Form {
    area: Rect,
    gap: f32,
    used: f32,
    fits: bool,
}

impl Form {
    pub fn new(area: Rect) -> Self {
        Self {
            area,
            gap: FORM_ROW_GAP,
            used: area.y,
            fits: true,
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn take(&mut self, height: f32) -> Rect {
        self.fits &= height <= self.area.height;
        let rect = self.area.cut_top(height, self.gap);
        self.used = rect.bottom();
        rect
    }

    // Returns the control's rectangle, under its label.
    pub fn row<M: 'static>(&mut self, tree: &mut Tree<M>, label: &str, height: f32) -> Rect {
        if !label.is_empty() {
            let header = self.area.cut_top(BODY.line_height, TEXT_BOX_HEADER_GAP);
            tree.draw(header, Text::label(label));
        }
        self.take(height)
    }

    pub fn control<M: 'static>(&mut self, tree: &mut Tree<M>, label: &str) -> Rect {
        self.row(tree, label, CONTROL_HEIGHT)
    }

    pub fn heading<M: 'static>(&mut self, tree: &mut Tree<M>, text: &str) {
        let row = self.area.cut_top(BODY_STRONG.line_height + SPACE_XS + 1.0, self.gap);
        tree.draw(row.top_strip(BODY_STRONG.line_height), Text::heading(text));
        tree.draw(row.bottom_strip(1.0), Divider);
        self.used = row.bottom();
    }

    pub fn caption<M: 'static>(&mut self, ui: &mut Ui, tree: &mut Tree<M>, text: &str) {
        let height = ui.paragraph_height(self.area.width, text, CAPTION);
        let rect = self.take(height);
        tree.draw(rect, Text::caption(text).wrap());
    }

    pub fn paragraph<M: 'static>(&mut self, ui: &mut Ui, tree: &mut Tree<M>, text: &str) {
        let height = ui.paragraph_height(self.area.width, text, BODY);
        let rect = self.take(height);
        tree.draw(rect, Text::paragraph(text));
    }

    pub fn columns<const N: usize>(&mut self, height: f32) -> [Rect; N] {
        self.take(height).columns::<N>(SPACE_S)
    }

    // Like `row`, side by side.
    pub fn headed_columns<M: 'static, const N: usize>(&mut self, tree: &mut Tree<M>, labels: [&str; N], height: f32) -> [Rect; N] {
        let headed = labels.iter().any(|label| !label.is_empty());
        let header_height = if headed { BODY.line_height + TEXT_BOX_HEADER_GAP } else { 0.0 };
        let area = self.take(header_height + height);
        let columns = area.columns::<N>(CARD_PADDING);
        for (column, label) in columns.iter().zip(labels) {
            if !label.is_empty() {
                tree.draw(Rect::new(column.x, column.y, column.width, BODY.line_height), Text::label(label));
            }
        }
        columns.map(|column| Rect::new(column.x, column.y + header_height, column.width, height))
    }

    pub fn space(&mut self, height: f32) {
        self.area.cut_top(height, 0.0);
    }

    pub fn rest(&self) -> Rect {
        self.area
    }

    pub fn bottom(&self) -> f32 {
        self.used
    }

    pub fn fits(&self) -> bool {
        self.fits
    }

    pub fn width(&self) -> f32 {
        self.area.width
    }
}

// A surface without a widget that the pointer stops at.
pub struct Cover;

impl<M: 'static> Widget<M> for Cover {
    fn kind(&self) -> &'static str {
        "Surface"
    }

    fn covers(&self) -> bool {
        true
    }
}

// Only groups its children, so that they can be disabled at once.
pub struct Group;

impl<M: 'static> Widget<M> for Group {
    fn kind(&self) -> &'static str {
        "Group"
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewInput {
    pub hovered: bool,
    pub pointer: Option<Point>,
    // `pressed`, `double_clicked` and `released` are the left button's.
    pub pressed: bool,
    pub secondary_pressed: bool,
    pub middle_pressed: bool,
    pub double_clicked: bool,
    pub held: bool,
    pub held_button: Option<MouseButton>,
    pub drag_delta: Point,
    pub released: bool,
    // In notches.
    pub wheel: Point,
    pub modifiers: Modifiers,
}

impl ViewInput {
    pub fn pressing(&self) -> bool {
        self.held && self.held_button == Some(MouseButton::Left)
    }

    pub fn holding(&self, button: MouseButton) -> bool {
        self.held && self.held_button == Some(button)
    }
}

// A 3D view's area. It never takes keyboard focus, so that the program's keys
// work while it's used.
pub struct View<M> {
    cursor: Option<Cursor>,
    sense: Sense,
    kind: &'static str,
    every_frame: bool,
    on_input: Option<Reaction<ViewInput, M>>,
}

impl<M: Clone + 'static> View<M> {
    pub fn new() -> Self {
        Self {
            cursor: None,
            sense: Sense::VIEW,
            kind: "View",
            every_frame: false,
            on_input: None,
        }
    }

    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }

    pub fn kind(mut self, kind: &'static str) -> Self {
        self.kind = kind;
        self
    }

    // Sends its input in every step, even where nothing happened to it.
    pub fn every_frame(mut self) -> Self {
        self.every_frame = true;
        self
    }

    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn on_input(mut self, reaction: impl Fn(ViewInput) -> M + 'static) -> Self {
        self.on_input = Some(react(reaction));
        self
    }
}

impl<M: Clone + 'static> Default for View<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: Clone + 'static> Widget<M> for View<M> {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn cursor(&self, _ui: &Interface, hovered: bool, held: bool) -> Option<Cursor> {
        self.cursor.filter(|_| hovered || held)
    }

    fn sense(&self) -> Option<Sense> {
        Some(self.sense)
    }

    fn always_interacts(&self) -> bool {
        self.every_frame
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        let hit = interaction.whole();
        if let Some(reaction) = &self.on_input {
            let input = ViewInput {
                hovered: hit.hovered,
                pointer: interaction.pointer,
                pressed: hit.pressed,
                secondary_pressed: hit.secondary_pressed,
                middle_pressed: hit.middle_pressed,
                double_clicked: hit.double_clicked,
                held: hit.held,
                held_button: hit.held_button,
                drag_delta: interaction.drag_delta,
                released: hit.released,
                wheel: hit.wheel,
                modifiers: ctx.modifiers(),
            };
            ctx.send(reaction(input));
        }
    }
}
