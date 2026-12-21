// WinUI's ToolTip. It opens above where the pointer is, or below if there's no
// room, and stays there while it shows.

use crate::core::interface::Interface;
use crate::core::tree::{Tooltip, TooltipLine};
use crate::design::controls::{TOOLTIP_OFFSET, TOOLTIP_PADDING};
use crate::design::tokens::{CAPTION, CAPTION_STRONG, RADIUS_CONTROL, SPACE_S, SPACE_XS};
use crate::drawing::geometry::{Point, Rect, Size};
use crate::drawing::painter::{Align, Border, Layer};

pub(crate) struct PlacedTooltip {
    pub(crate) rect: Rect,
    lines: Vec<TooltipLine>,
    label_width: f32,
    heights: Vec<f32>,
}

pub(crate) fn place_tooltip(ui: &mut Interface, tooltip: Tooltip, anchor: Point) -> Option<PlacedTooltip> {
    let lines = tooltip.lines;
    if lines.is_empty() {
        return None;
    }
    let bounds = ui.bounds();
    let inner_width = tooltip.max_width.min(bounds.width - SPACE_S * 2.0) - TOOLTIP_PADDING.horizontal();
    let label_width = lines
        .iter()
        .filter_map(|line| if let TooltipLine::Pair(label, _) = line { Some(ui.fonts.measure(label, CAPTION).width) } else { None })
        .fold(0.0, f32::max);
    let mut heights = Vec::with_capacity(lines.len());
    let mut width: f32 = 0.0;
    for line in &lines {
        let (size, line_width) = match line {
            TooltipLine::Heading(text) => (ui.fonts.measure_wrapped(text, CAPTION_STRONG, inner_width), ui.fonts.measure(text, CAPTION_STRONG).width),
            TooltipLine::Text(text) => (ui.fonts.measure_wrapped(text, CAPTION, inner_width), ui.fonts.measure(text, CAPTION).width),
            TooltipLine::Pair(_, value) => {
                let value_width = inner_width - label_width - SPACE_S;
                (ui.fonts.measure_wrapped(value, CAPTION, value_width), label_width + SPACE_S + ui.fonts.measure(value, CAPTION).width)
            }
            TooltipLine::Separator => (Size::new(0.0, SPACE_S + 1.0), 0.0),
        };
        heights.push(size.height);
        width = width.max(line_width.min(inner_width));
    }
    let content = Size::new(width.ceil(), heights.iter().sum::<f32>() + SPACE_XS * (lines.len() - 1) as f32);
    let size = Size::new(content.width + TOOLTIP_PADDING.horizontal(), content.height + TOOLTIP_PADDING.vertical());
    let mut x = anchor.x - size.width / 2.0;
    let mut y = anchor.y - TOOLTIP_OFFSET - size.height;
    if y < bounds.y + SPACE_S {
        y = anchor.y + TOOLTIP_OFFSET;
    }
    x = x.clamp(bounds.x + SPACE_S, (bounds.right() - size.width - SPACE_S).max(bounds.x + SPACE_S));
    y = y.clamp(bounds.y + SPACE_S, (bounds.bottom() - size.height - SPACE_S).max(bounds.y + SPACE_S));
    let rect = Rect::new(x.round(), y.round(), size.width, size.height);
    Some(PlacedTooltip { rect, lines, label_width, heights })
}

pub(crate) fn draw_tooltip(ui: &mut Interface, tooltip: &PlacedTooltip) {
    let PlacedTooltip { rect, lines, label_width, heights } = tooltip;
    let (rect, label_width) = (*rect, *label_width);
    let bounds = ui.bounds();
    let mut painter = ui.painter();
    let theme = painter.theme();
    painter.set_layer(Layer::Tooltip);
    painter.push_clip(bounds);
    painter.shape(rect, RADIUS_CONTROL, theme.acrylic, Some(Border::new(theme.surface_stroke_flyout, 1.0)));
    let mut area = rect.pad(TOOLTIP_PADDING);
    for (line, &height) in lines.iter().zip(heights) {
        let row = area.cut_top(height, SPACE_XS);
        match line {
            TooltipLine::Heading(text) => {
                painter.text_wrapped(row, text, CAPTION_STRONG, theme.text_primary);
            }
            TooltipLine::Text(text) => {
                painter.text_wrapped(row, text, CAPTION, theme.text_primary);
            }
            TooltipLine::Pair(label, value) => {
                painter.text_in(Rect::new(row.x, row.y, label_width, CAPTION.line_height), label, CAPTION, theme.text_secondary, Align::Start);
                let value_rect = Rect::new(row.x + label_width + SPACE_S, row.y, row.width - label_width - SPACE_S, row.height);
                painter.text_wrapped(value_rect, value, CAPTION, theme.text_primary);
            }
            TooltipLine::Separator => {
                let y = row.y + (SPACE_S / 2.0).round();
                painter.fill(Rect::new(rect.x, y, rect.width, 1.0), theme.divider);
            }
        }
    }
    painter.pop_clip();
    painter.set_layer(Layer::Base);
}
