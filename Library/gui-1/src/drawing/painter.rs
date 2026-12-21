// What a frame draws: shapes and text, as instances of one quad.

use std::borrow::Cow;
use crate::design::icons::Icon;
use crate::design::theme::Theme;
use crate::drawing::geometry::{Color, Insets, Point, Rect, Size};
use crate::drawing::text::{Fonts, GlyphQuad, TextStyle};

// As Interface.hlsl numbers them.
const KIND_SHAPE: u32 = 0;
const KIND_GLYPH: u32 = 1;
const KIND_LINE: u32 = 2;
const KIND_ARC: u32 = 3;
const KIND_POLYGON: u32 = 4;
// A flag in the kind, for Painter::unsnapped.
const UNSNAPPED: u32 = 0x100;

// Laid out as Interface.hlsl's Instance.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Instance {
    // A shape's left, top, right and bottom, a line's ends, or an arc's center,
    // radius and width.
    pub bounds: [f32; 4],
    // Top left first, clockwise; or what else the kind needs.
    pub radii: [f32; 4],
    // Left, top, right, bottom.
    pub border: [f32; 4],
    // Gradients from (x, y) to (z, w).
    pub fill_line: [f32; 4],
    pub border_line: [f32; 4],
    // Premultiplied sRGB: the fill from and to, the border from and to.
    pub colors: [u32; 4],
    // With the index of its clip in the top 16 bits.
    pub kind: u32,
    pub padding: [u32; 3],
}

// In the order they draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Layer {
    #[default]
    Base,
    Dialog,
    Popup,
    Tooltip,
}

impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Base, Layer::Dialog, Layer::Popup, Layer::Tooltip];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub const ZERO: Corners = Corners::all(0.0);

    pub const fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    pub const fn top(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    }

    pub const fn bottom(radius: f32) -> Self {
        Self {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    pub const fn left(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: radius,
        }
    }

    pub const fn right(radius: f32) -> Self {
        Self {
            top_left: 0.0,
            top_right: radius,
            bottom_right: radius,
            bottom_left: 0.0,
        }
    }

    fn array(&self) -> [f32; 4] {
        [self.top_left, self.top_right, self.bottom_right, self.bottom_left]
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Corners::all(radius)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brush {
    Solid(Color),
    Linear { from: Point, to: Point, start: Color, end: Color },
}

impl Brush {
    pub fn vertical(rect: Rect, top: Color, bottom: Color) -> Brush {
        Brush::Linear {
            from: Point::new(rect.x, rect.y),
            to: Point::new(rect.x, rect.bottom()),
            start: top,
            end: bottom,
        }
    }

    pub fn horizontal(rect: Rect, left: Color, right: Color) -> Brush {
        Brush::Linear {
            from: Point::new(rect.x, rect.y),
            to: Point::new(rect.right(), rect.y),
            start: left,
            end: right,
        }
    }

    fn is_visible(&self) -> bool {
        match self {
            Brush::Solid(color) => color.a > 0.0,
            Brush::Linear { start, end, .. } => start.a > 0.0 || end.a > 0.0,
        }
    }

    fn encode(&self) -> ([u32; 2], [f32; 4]) {
        match self {
            Brush::Solid(color) => {
                let packed = color.pack_premultiplied();
                ([packed, packed], [0.0, 0.0, 0.0, 1.0])
            }
            Brush::Linear { from, to, start, end } => {
                ([start.pack_premultiplied(), end.pack_premultiplied()], [from.x, from.y, to.x, to.y])
            }
        }
    }
}

impl From<Color> for Brush {
    fn from(color: Color) -> Self {
        Brush::Solid(color)
    }
}

// Inside the shape's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub widths: Insets,
    pub brush: Brush,
}

impl Border {
    pub fn new(brush: impl Into<Brush>, width: f32) -> Self {
        Self {
            widths: Insets::all(width),
            brush: brush.into(),
        }
    }

    pub fn sides(brush: impl Into<Brush>, widths: Insets) -> Self {
        Self { widths, brush: brush.into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Span<'a> {
    pub text: &'a str,
    pub style: TextStyle,
    pub color: Color,
}

impl<'a> Span<'a> {
    pub fn new(text: &'a str, style: TextStyle, color: Color) -> Self {
        Self { text, style, color }
    }
}

#[derive(Default)]
pub struct DrawList {
    layers: [Vec<Instance>; 4],
    pub(crate) clips: Vec<[f32; 4]>,
    pub(crate) points: Vec<[f32; 2]>,
    clip_stack: Vec<u16>,
    layer: Layer,
    unsnapped: bool,
}

impl DrawList {
    // The first clip is the whole frame, which clip_index falls back to.
    pub fn clear(&mut self, size: Size) {
        for layer in &mut self.layers {
            layer.clear();
        }
        self.clips.clear();
        self.points.clear();
        self.clip_stack.clear();
        self.clips.push([0.0, 0.0, size.width, size.height]);
        self.layer = Layer::Base;
    }

    pub fn layer_instances(&self, layer: Layer) -> &[Instance] {
        &self.layers[layer as usize]
    }

    pub fn instance_count(&self) -> usize {
        self.layers.iter().map(Vec::len).sum()
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    pub fn layer_len(&self) -> usize {
        self.layers[self.layer as usize].len()
    }

    // Puts what was drawn from `middle` on under what was drawn from `first`
    // on.
    pub fn move_to_back(&mut self, first: usize, middle: usize) {
        let layer = &mut self.layers[self.layer as usize];
        let moved = layer.len() - middle;
        layer[first..].rotate_right(moved);
    }

    pub fn set_layer(&mut self, layer: Layer) {
        self.layer = layer;
    }

    fn clip_index(&self) -> u32 {
        self.clip_stack.last().copied().unwrap_or(0) as u32
    }

    pub fn clip(&self) -> Rect {
        let [left, top, right, bottom] = self.clips[self.clip_index() as usize];
        Rect::new(left, top, right - left, bottom - top)
    }

    pub fn push_clip(&mut self, rect: Rect, absolute: bool) {
        let rect = if absolute { rect } else { rect.intersect(self.clip()) };
        self.clips.push([rect.left(), rect.top(), rect.right(), rect.bottom()]);
        let index = (self.clips.len() - 1).min(u16::MAX as usize) as u16;
        self.clip_stack.push(index);
    }

    pub fn pop_clip(&mut self) {
        self.clip_stack.pop();
    }

    fn push(&mut self, kind: u32, mut instance: Instance) {
        let unsnapped = if self.unsnapped { UNSNAPPED } else { 0 };
        instance.kind = kind | unsnapped | (self.clip_index() << 16);
        self.layers[self.layer as usize].push(instance);
    }
}

pub struct Painter<'a> {
    pub(crate) list: &'a mut DrawList,
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) theme: &'a Theme,
}

impl<'a> Painter<'a> {
    pub fn theme(&self) -> &'a Theme {
        self.theme
    }

    pub fn layer(&self) -> Layer {
        self.list.layer()
    }

    pub fn set_layer(&mut self, layer: Layer) {
        self.list.set_layer(layer);
    }

    // Draws without rounding shapes' edges to the screen's pixels.
    pub fn unsnapped(&mut self, draw: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.list.unsnapped, true);
        draw(self);
        self.list.unsnapped = before;
    }

    pub fn clip(&self) -> Rect {
        self.list.clip()
    }

    pub fn push_clip(&mut self, rect: Rect) {
        self.list.push_clip(rect, false);
    }

    // Whatever clip it's in, for what floats over everything.
    pub fn push_clip_over(&mut self, rect: Rect) {
        self.list.push_clip(rect, true);
    }

    pub fn pop_clip(&mut self) {
        self.list.pop_clip();
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        self.shape(rect, Corners::ZERO, color, None);
    }

    pub fn rounded(&mut self, rect: Rect, corners: impl Into<Corners>, color: Color) {
        self.shape(rect, corners, color, None);
    }

    pub fn shape(&mut self, rect: Rect, corners: impl Into<Corners>, fill: impl Into<Brush>, border: Option<Border>) {
        let fill = fill.into();
        let border = border.filter(|border| border.brush.is_visible() && !border.widths.is_zero());
        if rect.is_empty() || (!fill.is_visible() && border.is_none()) {
            return;
        }
        let half = rect.width.min(rect.height) / 2.0;
        let radii = corners.into().array().map(|radius| radius.clamp(0.0, half));
        let (fill_colors, fill_line) = fill.encode();
        let (border_colors, border_line, widths) = match border {
            Some(border) => {
                let (colors, line) = border.brush.encode();
                let widths = border.widths;
                (colors, line, [widths.left, widths.top, widths.right, widths.bottom])
            }
            None => ([0, 0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]),
        };
        self.list.push(
            KIND_SHAPE,
            Instance {
                bounds: [rect.left(), rect.top(), rect.right(), rect.bottom()],
                radii,
                border: widths,
                fill_line,
                border_line,
                colors: [fill_colors[0], fill_colors[1], border_colors[0], border_colors[1]],
                ..Default::default()
            },
        );
    }

    // Outside the rectangle.
    pub fn outline(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.shape(rect.expand(width), radius + width, Color::TRANSPARENT, Some(Border::new(color, width)));
    }

    pub fn circle(&mut self, center: Point, radius: f32, color: Color) {
        let rect = Rect::from_center(center, Size::square(radius * 2.0));
        self.shape(rect, radius, color, None);
    }

    // Inside the radius.
    pub fn ring(&mut self, center: Point, radius: f32, width: f32, color: Color) {
        let rect = Rect::from_center(center, Size::square(radius * 2.0));
        self.shape(rect, radius, Color::TRANSPARENT, Some(Border::new(color, width)));
    }

    // Centered on the radius, from `start` clockwise by `sweep`, in radians
    // from straight up, with round ends.
    pub fn arc(&mut self, center: Point, radius: f32, width: f32, start: f32, sweep: f32, color: Color) {
        if sweep == 0.0 {
            return;
        }
        let (start, sweep) = if sweep < 0.0 { (start + sweep, -sweep) } else { (start, sweep) };
        self.list.push(
            KIND_ARC,
            Instance {
                bounds: [center.x, center.y, radius, width],
                radii: [start.rem_euclid(std::f32::consts::TAU), sweep.min(std::f32::consts::TAU), 0.0, 0.0],
                colors: [color.pack_premultiplied(), 0, 0, 0],
                ..Default::default()
            },
        );
    }

    // With round ends.
    pub fn line(&mut self, from: Point, to: Point, width: f32, color: Color) {
        // A line that reaches far past the window would be a huge quad.
        let Some((from, to)) = clip_segment(from, to, self.clip().expand(width)) else {
            return;
        };
        self.list.push(
            KIND_LINE,
            Instance {
                bounds: [from.x, from.y, to.x, to.y],
                radii: [width, 0.0, 0.0, 0.0],
                colors: [color.pack_premultiplied(), 0, 0, 0],
                ..Default::default()
            },
        );
    }

    pub fn polyline(&mut self, points: &[Point], width: f32, color: Color) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, color);
        }
    }

    // Convex, with its corners in either order.
    pub fn polygon(&mut self, points: &[Point], color: Color) {
        if points.len() < 3 || color.a <= 0.0 {
            return;
        }
        let first = self.list.points.len();
        // The shader takes the corners clockwise on screen, where y is down.
        let area: f32 = (0..points.len())
            .map(|index| {
                let (a, b) = (points[index], points[(index + 1) % points.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        if area >= 0.0 {
            self.list.points.extend(points.iter().map(|point| [point.x, point.y]));
        } else {
            self.list.points.extend(points.iter().rev().map(|point| [point.x, point.y]));
        }
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for point in points {
            bounds = [bounds[0].min(point.x), bounds[1].min(point.y), bounds[2].max(point.x), bounds[3].max(point.y)];
        }
        self.list.push(
            KIND_POLYGON,
            Instance {
                bounds,
                radii: [first as f32, points.len() as f32, 0.0, 0.0],
                colors: [color.pack_premultiplied(), 0, 0, 0],
                ..Default::default()
            },
        );
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        self.fonts
    }

    pub fn measure(&mut self, text: &str, style: TextStyle) -> Size {
        self.fonts.measure(text, style)
    }

    pub fn measure_wrapped(&mut self, text: &str, style: TextStyle, width: f32) -> Size {
        self.fonts.measure_wrapped(text, style, width)
    }

    // `origin` is the line box's top left.
    pub fn text(&mut self, origin: Point, text: &str, style: TextStyle, color: Color) -> Size {
        self.glyphs(origin, text, style, None, color)
    }

    pub fn text_wrapped(&mut self, rect: Rect, text: &str, style: TextStyle, color: Color) -> Size {
        self.glyphs(rect.origin(), text, style, Some(rect.width.max(1.0)), color)
    }

    // Centered vertically. Returns where the line box went.
    pub fn text_in(&mut self, rect: Rect, text: &str, style: TextStyle, color: Color, align: Align) -> Rect {
        let size = self.measure(text, style);
        let x = match align {
            Align::Start => rect.x,
            Align::Center => rect.x + (rect.width - size.width) / 2.0,
            Align::End => rect.right() - size.width,
        };
        let y = (rect.y + (rect.height - size.height) / 2.0).round();
        self.glyphs(Point::new(x, y), text, style, None, color);
        Rect::new(x, y, size.width, size.height)
    }

    // Like text_in, but too wide a text is cut short, which the bool says.
    pub fn text_fit(&mut self, rect: Rect, text: &str, style: TextStyle, color: Color, align: Align) -> (Rect, bool) {
        let fitted = self.fit(text, style, rect.width);
        let cut = matches!(fitted, Cow::Owned(_));
        (self.text_in(rect, &fitted, style, color, align), cut)
    }

    // Cuts it short with an ellipsis if it's wider than `width`.
    pub fn fit<'t>(&mut self, text: &'t str, style: TextStyle, width: f32) -> Cow<'t, str> {
        fit_text(self.fonts, text, style, width)
    }

    // Runs that share a baseline. Returns the width.
    pub fn spans(&mut self, origin: Point, spans: &[Span]) -> f32 {
        let line_height = spans.iter().map(|span| span.style.line_height).fold(0.0, f32::max);
        let mut x = origin.x;
        for span in spans {
            let y = origin.y + ((line_height - span.style.line_height) / 2.0).round();
            x += self.text(Point::new(x, y), span.text, span.style, span.color).width;
        }
        x - origin.x
    }

    fn glyphs(&mut self, origin: Point, text: &str, style: TextStyle, wrap: Option<f32>, color: Color) -> Size {
        if text.is_empty() {
            return Size::new(0.0, style.line_height);
        }
        let packed = color.pack_premultiplied();
        // Direct2D's grayscale text blending, as Windows Terminal's copy of
        // DirectWrite's has it: enhanced contrast, and the text's intensity,
        // for the shader's alpha correction.
        let lightness = 0.30 * color.r + 0.59 * color.g + 0.11 * color.b;
        let contrast = (4.0 * (0.75 - lightness)).clamp(0.0, 1.0);
        let intensity = 0.25 * color.r + 0.5 * color.g + 0.25 * color.b;
        let list = &mut *self.list;
        let mut emit = |quad: GlyphQuad| {
            list.push(
                KIND_GLYPH,
                Instance {
                    bounds: [quad.x, quad.y, quad.x + quad.width, quad.y + quad.height],
                    radii: [quad.atlas_x, quad.atlas_y, contrast, intensity],
                    colors: [packed, 0, 0, 0],
                    ..Default::default()
                },
            );
        };
        self.fonts.quads(text, style, wrap, origin, &mut emit)
    }

    pub fn icon(&mut self, center: Point, icon: Icon, size: f32, color: Color) {
        let mut buffer = [0u8; 4];
        let text = icon.glyph().encode_utf8(&mut buffer);
        let style = TextStyle::icons(size);
        let measured = self.measure(text, style);
        let origin = Point::new((center.x - measured.width / 2.0).round(), (center.y - size / 2.0).round());
        self.glyphs(origin, text, style, None, color);
    }
}

pub(crate) fn fit_text<'t>(fonts: &mut Fonts, text: &'t str, style: TextStyle, width: f32) -> Cow<'t, str> {
    if fonts.measure(text, style).width <= width {
        return Cow::Borrowed(text);
    }
    let boundaries: Vec<usize> = text.char_indices().map(|(index, _)| index).skip(1).collect();
    let (mut low, mut high) = (0usize, boundaries.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        let candidate = format!("{}…", text[..boundaries[middle - 1]].trim_end());
        if fonts.measure(&candidate, style).width <= width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    Cow::Owned(if low == 0 { "…".to_string() } else { format!("{}…", text[..boundaries[low - 1]].trim_end()) })
}

// Liang and Barsky's clipping.
fn clip_segment(from: Point, to: Point, rect: Rect) -> Option<(Point, Point)> {
    let delta = to - from;
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for (p, q) in [
        (-delta.x, from.x - rect.left()),
        (delta.x, rect.right() - from.x),
        (-delta.y, from.y - rect.top()),
        (delta.y, rect.bottom() - from.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                enter = enter.max(t);
            } else {
                leave = leave.min(t);
            }
        }
    }
    (enter <= leave).then(|| (from + delta * enter, from + delta * leave))
}
