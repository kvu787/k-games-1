// The input of a click, a drag or a key, frame by frame, for scripts and
// Headless. They point at places, which become the mice's motion that takes the
// pointer there.

use crate::drawing::geometry::{Point, Size};
use crate::input::devices::{Key, Modifiers, MouseButton};
use crate::input::events::{Event, motion_to, moved_pointer};
use crate::input::typing::key_for;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Made {
    Event(Event),
    PointTo(Point),
}

pub(crate) type Frames = Vec<Vec<Made>>;

// Each move becomes the motion that takes the pointer there from where the
// input before it left it.
pub(crate) fn events(made: Vec<Made>, mut pointer: Option<Point>, size: Size) -> Vec<Event> {
    made.into_iter()
        .map(|made| {
            let event = match made {
                Made::Event(event) => event,
                Made::PointTo(point) => motion_to(pointer, point, size),
            };
            match event {
                Event::MouseMoved { x, y } => pointer = Some(moved_pointer(pointer, x, y, size)),
                Event::PointerPlaced(at) | Event::PointerMoved(at) => pointer = Some(moved_pointer(Some(at), 0.0, 0.0, size)),
                Event::ButtonPressed(_) | Event::ButtonReleased(_) | Event::Wheel(_) if pointer.is_none() => pointer = Some(moved_pointer(None, 0.0, 0.0, size)),
                _ => {}
            }
            event
        })
        .collect()
}

pub(crate) fn made(events: &[Event]) -> Vec<Made> {
    events.iter().cloned().map(Made::Event).collect()
}

pub(crate) fn press(at: Point, button: MouseButton) -> Frames {
    vec![vec![Made::PointTo(at), Made::Event(Event::ButtonPressed(button))]]
}

pub(crate) fn click(at: Point, button: MouseButton) -> Frames {
    let mut frames = press(at, button);
    frames.push(made(&[Event::ButtonReleased(button)]));
    frames
}

pub(crate) fn double_click(at: Point) -> Frames {
    let click = [Event::ButtonPressed(MouseButton::Left), Event::ButtonReleased(MouseButton::Left)];
    let mut first = vec![Made::PointTo(at)];
    first.extend(made(&click));
    vec![first, made(&click)]
}

// Moves for `steps` frames, and releases the button the frame after.
pub(crate) fn drag(from: Point, to: Point, steps: usize, button: MouseButton) -> Frames {
    let steps = steps.max(1);
    let mut frames = press(from, button);
    frames.extend((1..=steps).map(|step| vec![Made::PointTo(from.lerp(to, step as f32 / steps as f32))]));
    frames.push(made(&[Event::ButtonReleased(button)]));
    frames
}

// Up is more than 0.
pub(crate) fn scroll(at: Point, notches: f32) -> Frames {
    vec![vec![Made::PointTo(at), Made::Event(Event::Wheel(Point::new(0.0, notches)))]]
}

// The modifiers that are already held stay down.
pub(crate) fn key(modifiers: Modifiers, key: Key, held: &[Key]) -> Frames {
    let modifier_keys = [(modifiers.control, Key::CONTROL), (modifiers.shift, Key::SHIFT), (modifiers.alt, Key::ALT)];
    let keys: Vec<Key> = modifier_keys
        .into_iter()
        .filter_map(|(down, modifier)| down.then_some(modifier))
        .chain([key])
        .filter(|key| !held.contains(key))
        .collect();
    vec![
        keys.iter().map(|key| Made::Event(Event::KeyPressed(*key))).collect(),
        keys.iter().rev().map(|key| Made::Event(Event::KeyReleased(*key))).collect(),
    ]
}

// All in one frame, with Shift left as `shift_held` says.
pub(crate) fn type_text(text: &str, shift_held: bool) -> Result<Vec<Event>, String> {
    let shift = |down: bool| if down { Event::KeyPressed(Key::SHIFT) } else { Event::KeyReleased(Key::SHIFT) };
    let mut events = Vec::new();
    let mut shift_down = shift_held;
    for character in text.chars() {
        let (key, needs_shift) = key_for(character).ok_or_else(|| format!("can't type {character:?}, which no key of a US keyboard types"))?;
        if needs_shift != shift_down {
            events.push(shift(needs_shift));
            shift_down = needs_shift;
        }
        events.extend([Event::KeyPressed(key), Event::KeyReleased(key)]);
    }
    if shift_down != shift_held {
        events.push(shift(shift_held));
    }
    Ok(events)
}
