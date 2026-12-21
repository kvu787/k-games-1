// Made-up input that scripts and Headless share. They point at places, and a
// frame's input has only the mice's motion, so a move becomes the motion that
// takes the pointer there from where it is.

use crate::drawing::geometry::Point;
use crate::input::devices::{Key, Modifiers, MouseButton};
use crate::input::events::{Event, Input, motion_to};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Made {
    Event(Event),
    PointTo(Point),
}

pub(crate) type Frames = Vec<Vec<Made>>;

// Each event is applied to a copy of the input, to know where the next move
// starts from.
pub(crate) fn events(made: Vec<Made>, mut input: Input) -> Vec<Event> {
    made.into_iter()
        .map(|made| {
            let event = match made {
                Made::Event(event) => event,
                Made::PointTo(point) => motion_to(input.pointer, point, input.mouse_sensitivity(), input.size),
            };
            input.apply(&event);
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

pub(crate) fn scroll(at: Point, notches: f32) -> Frames {
    vec![vec![Made::PointTo(at), Made::Event(Event::Wheel(Point::new(0.0, notches)))]]
}

// Let go of the next frame, but for the keys already held, which stay down.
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
