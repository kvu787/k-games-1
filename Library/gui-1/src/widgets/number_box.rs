// WinUI's NumberBox. What's typed takes effect with Enter, and is dropped if
// the box loses focus first.

use crate::core::interaction::{Cursor, Interaction, Part, Sense, Wheel};
use crate::core::interface::Interface;
use crate::core::tree::{Dispatch, Draw, Parts, Widget};
use crate::design::controls::{NUMBER_BOX_SPIN_COLUMN, NUMBER_BOX_SPIN_GLYPH, TEXT_BOX_BUTTON_MARGIN};
use crate::design::icons::Icon;
use crate::drawing::geometry::{Insets, Rect};
use crate::widgets::buttons::draw_text_control_button;
use crate::widgets::text_box::{FieldSettings, field_draw, field_interact, field_parts};
use crate::widgets::widget::{Reaction, WheelRemainder, react};

pub struct NumberBox<M> {
    value: f64,
    minimum: f64,
    maximum: f64,
    step: f64,
    decimals: usize,
    placeholder: String,
    on_change: Option<Reaction<f64, M>>,
}

#[derive(Default)]
struct Draft {
    text: String,
    editing: bool,
}

// The wheel too, as the box does, so that it doesn't also scroll what the box
// is in.
const SPIN_BUTTON: Sense = Sense::CLICK.takes_wheel_while_focused();

fn numeric(character: char) -> bool {
    character.is_ascii_digit() || matches!(character, '.' | '-' | '+' | 'e' | 'E')
}

impl<M: Clone + 'static> NumberBox<M> {
    pub fn new(value: impl Into<f64>) -> Self {
        Self {
            value: value.into(),
            minimum: f64::MIN,
            maximum: f64::MAX,
            step: 1.0,
            decimals: 0,
            placeholder: String::new(),
            on_change: None,
        }
    }

    pub fn on_change(mut self, reaction: impl Fn(f64) -> M + 'static) -> Self {
        self.on_change = Some(react(reaction));
        self
    }

    pub fn range(mut self, minimum: f64, maximum: f64) -> Self {
        self.minimum = minimum.min(maximum);
        self.maximum = minimum.max(maximum);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    fn format(&self, value: f64) -> String {
        format!("{value:.*}", self.decimals)
    }

    fn clamp(&self, value: f64) -> f64 {
        value.clamp(self.minimum, self.maximum)
    }

    fn settings(&self) -> FieldSettings {
        FieldSettings {
            placeholder: self.placeholder.clone(),
            accept: Some(numeric),
            trailing: NUMBER_BOX_SPIN_COLUMN,
            wheel: Wheel::WhileFocused,
            ..FieldSettings::default()
        }
    }

    fn shown_text(&self, draft: &Draft) -> String {
        if draft.editing { draft.text.clone() } else { self.format(self.value) }
    }

    fn spin_buttons(rect: Rect) -> (Rect, Rect) {
        let column = Rect::new(rect.right() - NUMBER_BOX_SPIN_COLUMN, rect.y, NUMBER_BOX_SPIN_COLUMN, rect.height);
        let [up, down] = column.columns::<2>(0.0);
        (up.pad(Insets::new(4.0, 4.0, 0.0, 4.0)), down.pad(TEXT_BOX_BUTTON_MARGIN))
    }
}

impl<M: Clone + 'static> Widget<M> for NumberBox<M> {
    fn kind(&self) -> &'static str {
        "NumberBox"
    }

    fn cursor(&self, _ui: &Interface, hovered: bool, _held: bool) -> Option<Cursor> {
        hovered.then_some(Cursor::Text)
    }

    fn label(&self) -> Option<String> {
        Some(self.format(self.value))
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::TEXT.takes_wheel_while_focused())
    }

    fn parts(&self, ctx: &mut Parts) {
        if !ctx.is_focused() {
            *ctx.memory::<Draft>() = Draft::default();
        }
        let text = self.shown_text(ctx.memory::<Draft>());
        field_parts(ctx, &text, &self.settings());
        let (up, down) = Self::spin_buttons(ctx.rect());
        ctx.part(Part::Named("Up".to_string()), "Up", up, SPIN_BUTTON, "Button", None);
        ctx.part(Part::Named("Down".to_string()), "Down", down, SPIN_BUTTON, "Button", None);
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<M>) {
        let focused = interaction.focused;
        let mut draft = std::mem::take(ctx.memory::<Draft>());
        let current = self.value;
        if !draft.editing {
            draft.text = self.format(current);
        }
        let mut value = current;
        let edited = field_interact(&draft.text, &self.settings(), interaction, ctx);
        if let Some(text) = edited.text {
            draft.text = text;
            draft.editing = true;
        }
        if edited.submitted {
            if let Ok(typed) = draft.text.trim().parse::<f64>() {
                value = self.clamp(typed);
            }
            draft.editing = false;
            draft.text = self.format(value);
        }
        let mut steps = 0.0;
        if interaction.pressed(&Part::Named("Up".to_string())) {
            steps += 1.0;
        }
        if interaction.pressed(&Part::Named("Down".to_string())) {
            steps -= 1.0;
        }
        if focused && interaction.hovered_part().is_some() {
            steps += ctx.memory::<WheelRemainder>().notches(interaction.wheel().y) as f64;
        }
        if steps != 0.0 {
            if draft.editing && let Ok(typed) = draft.text.trim().parse::<f64>() {
                value = typed;
            }
            value = self.clamp(value + steps * self.step);
            draft.editing = false;
            draft.text = self.format(value);
        }
        *ctx.memory::<Draft>() = draft;
        if value != current
            && let Some(reaction) = &self.on_change
        {
            ctx.send(reaction(value));
        }
    }

    fn draw(&self, ctx: &mut Draw) {
        let text = self.shown_text(ctx.memory::<Draft>());
        field_draw(ctx, &text, &self.settings());
        let (up, down) = Self::spin_buttons(ctx.rect());
        draw_text_control_button(ctx, &Part::Named("Up".to_string()), up, Icon::ChevronUp, NUMBER_BOX_SPIN_GLYPH);
        draw_text_control_button(ctx, &Part::Named("Down".to_string()), down, Icon::ChevronDown, NUMBER_BOX_SPIN_GLYPH);
    }
}
