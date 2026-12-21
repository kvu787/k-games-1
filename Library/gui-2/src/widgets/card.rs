use crate::core::tree::{Draw, Element, Tree, Widget};
use crate::design::tokens::{CARD_PADDING, LINE};
use crate::drawing::geometry::{Color, Rect, Size};

#[derive(Clone, Copy, Debug, Default)]
pub struct Card;

impl Card {
    pub const INSET: f32 = LINE + CARD_PADDING;

    pub fn size_around(content: Size) -> Size {
        Size::new(content.width + Card::INSET * 2.0, content.height + Card::INSET * 2.0)
    }

    pub fn content(rect: Rect) -> Rect {
        rect.inset(Card::INSET)
    }
}

impl Widget for Card {
    fn kind(&self) -> &'static str {
        "Card"
    }

    fn draw(&self, ctx: &mut Draw) {
        let rect = ctx.rect();
        let mut painter = ctx.painter();
        painter.fill(rect, Color::WHITE);
        painter.outline(rect, LINE, Color::BLACK);
    }
}

impl Tree {
    // `build` is given the card's content area.
    pub fn card(&mut self, name: Option<&str>, rect: Rect, build: impl FnOnce(&mut Tree, Rect)) -> &mut Element {
        self.container(name, rect, Card, |tree| build(tree, Card::content(rect)))
    }
}
