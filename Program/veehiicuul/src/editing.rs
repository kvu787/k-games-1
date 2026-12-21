// What the editors share.

use gui_1::controls::TEXT_BOX_HEADER_GAP;
use gui_1::tokens::{APP_BAR_HEIGHT, BODY, CONTROL_HEIGHT, PAGE_PADDING, SPACE_S, STATUS_BAR_HEIGHT};
use gui_1::{
    Color, ColorField, ComboBox, Cursor, Dispatch, Form, Interaction, Interface, Key, MouseButton, Painter, Point, Rect, Sense, Slider, Swatch,
    Text, Tree, Ui, ViewInput, Widget,
};
use simple_paint::Parameters;

use crate::camera::{self, Eye};
use crate::files::Color as FileColor;
use crate::program::Message;

pub const CARD_WIDTH: f32 = 520.0;
// A control with its header above it, as Form::row puts it.
pub const HEADED_HEIGHT: f32 = BODY.line_height + TEXT_BOX_HEADER_GAP + CONTROL_HEIGHT;

pub fn left_card(page: Rect) -> Rect {
    page.left_strip(CARD_WIDTH)
}

pub fn right_card(page: Rect) -> Rect {
    page.right_strip(CARD_WIDTH)
}

pub fn view_area(ui: &Ui) -> Rect {
    let size = ui.size();
    let top = ui.content_top() + APP_BAR_HEIGHT;
    Rect::new(0.0, top, size.width, size.height - top - STATUS_BAR_HEIGHT)
}

// The part of the view that a card down the left side leaves.
pub fn visible(view: Rect) -> Rect {
    Rect::new(view.x + PAGE_PADDING + CARD_WIDTH, view.y, view.width - PAGE_PADDING - CARD_WIDTH, view.height)
}

pub fn window_size(ui: &Ui) -> [f32; 2] {
    [ui.size().width, ui.size().height]
}

// Takes keyboard focus from a text field when pressed, so that the keys after
// it, like Space, are the view's.
pub struct GroundView {
    pub panning: bool,
}

impl Widget<Message> for GroundView {
    fn kind(&self) -> &'static str {
        "View"
    }

    fn cursor(&self, ui: &Interface, hovered: bool, held: bool) -> Option<Cursor> {
        ((ui.key_down(Key::SPACE) || self.panning) && (hovered || held)).then_some(Cursor::Move)
    }

    fn sense(&self) -> Option<Sense> {
        Some(Sense::VIEW)
    }

    fn always_interacts(&self) -> bool {
        true
    }

    fn interact(&self, interaction: &Interaction, ctx: &mut Dispatch<Message>) {
        let hit = interaction.whole();
        let space = ctx.key_down(Key::SPACE);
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
        ctx.send(Message::View { input, space });
    }
}

// What an editor's view did in a step, on the ground.
#[derive(Clone, Copy, Debug)]
pub struct GroundInput {
    // The left button's.
    pub pressed: bool,
    pub held: bool,
    pub ground: Option<[f64; 2]>,
    pub cursor: Option<[f32; 2]>,
    // Whether a drag pans instead of editing.
    pub panning: bool,
}

// A view of the ground that Space and a drag pan and the wheel zooms.
pub struct Viewport {
    pub eye: Eye,
    // The point on the ground that a pan holds under the pointer.
    grab: Option<[f64; 2]>,
}

impl Viewport {
    pub fn new(center: [f64; 2], height: f64) -> Viewport {
        Viewport {
            eye: Eye::top_down(center, height),
            grab: None,
        }
    }

    pub fn game_angle(&self) -> bool {
        self.eye.pitch < std::f64::consts::FRAC_PI_2 - 1e-6
    }

    pub fn set_game_angle(&mut self, game: bool) {
        self.eye.pitch = if game { camera::PITCH } else { std::f64::consts::FRAC_PI_2 };
    }

    pub fn panning(&self) -> bool {
        self.grab.is_some()
    }

    // Pans and zooms, and returns what's left for the editor's tool.
    pub fn apply(&mut self, input: &ViewInput, space: bool, size: [f32; 2]) -> GroundInput {
        let held = input.holding(MouseButton::Left);
        let cursor = input.pointer.map(|point| [point.x, point.y]);
        if input.wheel.y != 0.0
            && let Some(cursor) = cursor
        {
            self.eye.zoom_at(camera::NOTCH.powf(-f64::from(input.wheel.y)), cursor, size);
        }
        if input.pressed && space {
            self.grab = cursor.map(|cursor| self.eye.to_ground(cursor, size));
        }
        if !held {
            self.grab = None;
        }
        if let (Some(grab), Some(cursor)) = (self.grab, cursor) {
            let under = self.eye.to_ground(cursor, size);
            self.eye.center[0] += grab[0] - under[0];
            self.eye.center[1] += grab[1] - under[1];
        }
        GroundInput {
            pressed: input.pressed,
            held,
            ground: cursor.map(|cursor| self.eye.to_ground(cursor, size)),
            cursor,
            panning: space || self.grab.is_some(),
        }
    }
}

// `reach` is in pixels.
pub fn nearest(eye: &Eye, size: [f32; 2], cursor: [f32; 2], points: &[[f64; 2]], reach: f32) -> Option<usize> {
    points
        .iter()
        .map(|&point| {
            let [x, y] = eye.ground_to_screen(point, size);
            (x - cursor[0]).hypot(y - cursor[1])
        })
        .enumerate()
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

// In degrees from +Z toward +X.
pub fn heading_toward(from: [f64; 2], to: [f64; 2]) -> f64 {
    (to[0] - from[0]).atan2(to[1] - from[1]).to_degrees()
}

pub fn interface_color([red, green, blue]: FileColor) -> Color {
    Color::from_bytes([red, green, blue, 255])
}

// Where points on the ground are on the screen.
#[derive(Clone, Copy)]
pub struct Projection {
    eye: Eye,
    size: [f32; 2],
}

impl Projection {
    pub fn new(eye: Eye, size: [f32; 2]) -> Projection {
        Projection { eye, size }
    }

    pub fn point(&self, ground: [f64; 2]) -> Point {
        let [x, y] = self.eye.ground_to_screen(ground, self.size);
        Point::new(x, y)
    }

    pub fn outline(&self, painter: &mut Painter, points: &[[f64; 2]], width: f32, color: Color) {
        let mut screen: Vec<Point> = points.iter().map(|&point| self.point(point)).collect();
        if let Some(&first) = screen.first() {
            screen.push(first);
        }
        painter.polyline(&screen, width, color);
    }
}

// A slider goes from `start` to `end`, and its values stay between `minimum`
// and `maximum`, which can be inside its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderRange {
    pub start: f64,
    pub end: f64,
    pub minimum: f64,
    pub maximum: f64,
    // Steps per unit, like 1000 for steps of 0.001.
    pub steps: f64,
    pub decimals: usize,
    pub suffix: &'static str,
}

impl SliderRange {
    pub const fn new(start: f64, end: f64, steps: f64, decimals: usize) -> SliderRange {
        SliderRange {
            start,
            end,
            minimum: start,
            maximum: end,
            steps,
            decimals,
            suffix: "",
        }
    }

    pub const fn between(self, minimum: f64, maximum: f64) -> SliderRange {
        SliderRange { minimum, maximum, ..self }
    }

    pub const fn suffix(self, suffix: &'static str) -> SliderRange {
        SliderRange { suffix, ..self }
    }

    // Dividing whole numbers gives the double nearest the decimal, so values
    // save as they show, like 0.107.
    pub fn nearest(&self, value: f64) -> f64 {
        ((value * self.steps).round() / self.steps).clamp(self.minimum, self.maximum)
    }
}

pub fn slider_height() -> f32 {
    Slider::<Message>::height(true)
}

// Only input moves the value, so one from a file that's between steps stays as
// it is until then.
pub fn slider(label: &str, value: f64, range: SliderRange, to: impl Fn(f64) -> Message + 'static) -> Slider<Message> {
    Slider::new(value, range.start, range.end)
        .step(1.0 / range.steps)
        .allowed(range.minimum, range.maximum)
        .header(label)
        .show_value(range.decimals)
        .suffix(range.suffix)
        .on_change(move |value| to(range.nearest(value)))
}

pub fn slider_row(form: &mut Form, tree: &mut Tree<Message>, name: &str, label: &str, value: f64, range: SliderRange, to: impl Fn(f64) -> Message + 'static) {
    let rect = form.take(slider_height());
    tree.add(name, rect, slider(label, value, range, to));
}

// Puts a control's header above it in a column that's HEADED_HEIGHT tall, and
// returns the control's rectangle.
pub fn header(tree: &mut Tree<Message>, column: Rect, label: &str) -> Rect {
    tree.draw(column.top_strip(BODY.line_height), Text::label(label));
    column.bottom_strip(CONTROL_HEIGHT)
}

pub fn color_field(tree: &mut Tree<Message>, name: &str, rect: Rect, color: FileColor, to: impl Fn(FileColor) -> Message + 'static) {
    let field = ColorField::new(interface_color(color)).on_change(move |color| {
        let [red, green, blue, _] = color.to_bytes();
        to([red, green, blue])
    });
    tree.add(name, rect, field);
}

// The controls of the SimplePaint material of the slot that the combo box
// picks.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    form: &mut Form,
    tree: &mut Tree<Message>,
    name: &str,
    slots: &[String],
    slot: usize,
    parameters: Parameters,
    to_slot: impl Fn(usize) -> Message + 'static,
    to_paint: impl Fn(Parameters) -> Message + Clone + 'static,
) {
    let mut row = form.control(tree, "Slot");
    let swatch_area = row.cut_right(CONTROL_HEIGHT, SPACE_S);
    let names: Vec<&str> = slots.iter().map(String::as_str).collect();
    tree.add(&format!("{name}/Slot"), row, ComboBox::new(slot, &names).on_select(to_slot));
    let [red, green, blue] = parameters.base_color_srgb.map(|channel| channel as f32);
    tree.draw(swatch_area, Swatch::new(Color::rgb(red, green, blue)));
    let unit = SliderRange::new(0.0, 1.0, 1000.0, 3);
    let (lowest, highest) = (simple_paint::MARGIN, simple_paint::INTERIOR_MAXIMUM);
    let degrees = SliderRange::new(0.0, 360.0, 10.0, 1).between(0.0, 359.9).suffix("°");
    type Set = fn(&mut Parameters, f64);
    #[allow(clippy::type_complexity)]
    let rows: [[(&str, &str, f64, SliderRange, Set); 2]; 4] = [
        [
            ("Red", "Red", parameters.base_color_srgb[0], unit.between(lowest, highest), |p, v| p.base_color_srgb[0] = v),
            ("Brightness", "Brightness", parameters.brightness, unit.between(lowest, highest), |p, v| p.brightness = v),
        ],
        [
            ("Green", "Green", parameters.base_color_srgb[1], unit.between(lowest, highest), |p, v| p.base_color_srgb[1] = v),
            ("Shift", "Shift", parameters.shift, unit.between(0.0, highest), |p, v| p.shift = v),
        ],
        [
            ("Blue", "Blue", parameters.base_color_srgb[2], unit.between(lowest, highest), |p, v| p.base_color_srgb[2] = v),
            ("Rotation", "Rotation", parameters.rotation_degrees, degrees, |p, v| p.rotation_degrees = v),
        ],
        [
            ("DarkPoint", "Dark point", parameters.dark_point, unit.between(0.0, highest), |p, v| p.dark_point = v),
            ("LightPoint", "Light point", parameters.light_point, unit.between(lowest, 1.0), |p, v| p.light_point = v),
        ],
    ];
    for sliders in rows {
        let columns = form.columns::<2>(slider_height());
        for ((part, label, value, range, set), column) in sliders.into_iter().zip(columns) {
            let to = to_paint.clone();
            let widget = slider(label, value, range, move |value| {
                let mut edited = parameters;
                set(&mut edited, value);
                to(edited)
            });
            tree.add(&format!("{name}/{part}"), column, widget);
        }
    }
}
