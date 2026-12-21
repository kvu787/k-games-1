// Tests the mouse's sensitivity (input/events.rs): Ctrl+Shift+Alt with a notch
// of the wheel doubles or halves it, and with the middle button sets it back,
// on that frame, from its point in the frame's input, without adding up
// rounding errors, and without the program seeing the turn or the button.

use gui_2::input::events::{MOST_SENSITIVITY_DOUBLINGS, MOUSE_SENSITIVITY};
use gui_2::json;
use gui_2::{Context, Event, Headless, Key, MouseButton, Point, Program, Script, ScriptRunner, Tree, Ui};

// What a step sees of the wheel and the middle button.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Seen {
    wheel: Point,
    pressed: bool,
    down: bool,
    released: bool,
}

// A program that records each step in which it sees any of them.
#[derive(Default)]
struct Watching {
    seen: Vec<Seen>,
}

impl Program for Watching {
    type Message = Seen;

    fn title(&self) -> String {
        "Watching".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Seen> {
        let input = ui.input();
        let seen = Seen {
            wheel: input.wheel,
            pressed: input.button_pressed(MouseButton::Middle),
            down: input.button_down(MouseButton::Middle),
            released: input.button_released(MouseButton::Middle),
        };
        if seen == Seen::default() { Vec::new() } else { vec![seen] }
    }

    fn update(&mut self, seen: Seen, _ui: &mut Context<Seen>) {
        self.seen.push(seen);
    }

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

const HOLD: [Event; 3] = [Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)];
const LET_GO: [Event; 3] = [Event::KeyReleased(Key::ALT), Event::KeyReleased(Key::SHIFT), Event::KeyReleased(Key::CONTROL)];
const PRESS: Event = Event::ButtonPressed(MouseButton::Middle);
const RELEASE: Event = Event::ButtonReleased(MouseButton::Middle);

// A turn of the wheel, away from the user for more than 0.
fn wheel(notches: f32) -> Event {
    Event::Wheel(Point::new(0.0, notches))
}

fn moved(x: f64) -> Event {
    Event::MouseMoved { x, y: 0.0 }
}

// The program, with Ctrl, Shift and Alt held.
fn holding() -> Headless<Watching> {
    let mut app = Headless::new(Watching::default());
    app.send(&HOLD);
    app
}

fn sensitivity(app: &Headless<Watching>) -> f64 {
    app.ui.input().mouse_sensitivity()
}

// A notch away from the user doubles the sensitivity, and one toward them
// halves it, on the frame of the turn, which the state says, and the program
// sees no turn of the wheel.
#[test]
fn a_notch_of_the_wheel_doubles_or_halves_the_sensitivity() {
    let mut app = Headless::new(Watching::default());
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
    app.send(&HOLD);
    app.send(&[wheel(1.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0);
    assert_eq!(app.ui.input().wheel, Point::ZERO);
    let state = app.state();
    let said = state.get("Interface").and_then(|interface| interface.get("MouseSensitivity"));
    assert_eq!(said, Some(&json::Value::Number(MOUSE_SENSITIVITY * 2.0)));
    app.send(&[wheel(-1.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
    app.send(&[wheel(-1.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY / 2.0);
    // A turn of several notches is as many doublings, and every turn in a
    // frame counts.
    app.send(&[wheel(3.0), wheel(1.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 8.0);
    assert_eq!(app.program.seen, []);
}

// The sensitivity changes at the turn's or the press's point in the frame's
// input, even with the modifiers pressed earlier in that frame: motion before
// it moves the pointer as far as it did, and motion after it as far as it then
// does, all on that frame.
#[test]
fn motion_moves_the_pointer_by_the_sensitivity_at_its_point_in_the_frame() {
    let mut app = Headless::new(Watching::default());
    let mut events = HOLD.to_vec();
    events.extend([moved(100.0), wheel(1.0), moved(100.0), wheel(-1.0), wheel(-1.0), moved(100.0), PRESS, moved(100.0)]);
    app.send(&events);
    let sensitivities = [MOUSE_SENSITIVITY, MOUSE_SENSITIVITY * 2.0, MOUSE_SENSITIVITY / 2.0, MOUSE_SENSITIVITY];
    let x = sensitivities.iter().fold(960.0_f32, |x, sensitivity| (x as f64 + 100.0 * sensitivity) as f32);
    assert_eq!(app.pointer(), Point::new(x, 540.0));
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
}

// The middle button sets the sensitivity back, from above it and from below,
// and the program never sees the button go down or come up, even if it's let
// go of after the modifiers are.
#[test]
fn the_middle_button_sets_the_sensitivity_back() {
    for notches in [3.0, -3.0] {
        let mut app = holding();
        app.send(&[wheel(notches)]);
        assert_ne!(sensitivity(&app), MOUSE_SENSITIVITY);
        app.send(&[PRESS]);
        assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
        assert!(!app.ui.input().button_down(MouseButton::Middle) && !app.ui.input().button_pressed(MouseButton::Middle));
        app.send(&LET_GO);
        app.send(&[RELEASE]);
        assert!(!app.ui.input().button_released(MouseButton::Middle));
        assert_eq!(app.program.seen, []);
    }
}

// Without all three of Ctrl, Shift and Alt, the wheel and the middle button
// are the program's, and the sensitivity stays as it was.
#[test]
fn without_all_three_modifiers_the_wheel_and_the_button_are_the_program_s() {
    let held: [&[Key]; 4] = [&[], &[Key::CONTROL, Key::SHIFT], &[Key::CONTROL, Key::ALT], &[Key::SHIFT, Key::ALT]];
    for keys in held {
        let mut app = Headless::new(Watching::default());
        let mut doubled_twice = HOLD.to_vec();
        doubled_twice.push(wheel(2.0));
        doubled_twice.extend(LET_GO);
        app.send(&doubled_twice);
        for key in keys {
            app.hold(*key);
        }
        app.send(&[wheel(1.0)]);
        app.send(&[PRESS]);
        app.send(&[RELEASE]);
        assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 4.0, "{keys:?}");
        let turned = Seen { wheel: Point::new(0.0, 1.0), ..Seen::default() };
        let pressed = Seen { pressed: true, down: true, ..Seen::default() };
        let released = Seen { released: true, ..Seen::default() };
        assert_eq!(app.program.seen, [turned, pressed, released], "{keys:?}");
    }
}

// Only the wheel's turn up or down changes the sensitivity: a turn to the
// side is still the program's.
#[test]
fn the_wheel_s_turn_to_the_side_is_the_program_s() {
    let mut app = holding();
    app.send(&[Event::Wheel(Point::new(1.0, 1.0))]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0);
    assert_eq!(app.program.seen, [Seen { wheel: Point::new(1.0, 0.0), ..Seen::default() }]);
}

// However often it's doubled and halved, the sensitivity is exactly
// MOUSE_SENSITIVITY times a power of two, which stops at a 256th of it and at
// 256 times it, where turning back takes one notch.
#[test]
fn doubling_and_halving_never_add_up_rounding_errors() {
    assert_eq!(MOST_SENSITIVITY_DOUBLINGS, 8);
    let mut app = holding();
    let mut doublings: i32 = 0;
    for run in [3, -7, 20, -1, 1, -30, 5, -2, 9, -4, 13, -17, 6].repeat(20) {
        for _ in 0..i32::abs(run) {
            app.send(&[wheel(run.signum() as f32)]);
            doublings = (doublings + run.signum()).clamp(-8, 8);
            assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0_f64.powi(doublings), "{doublings}");
        }
    }
    for _ in 0..doublings.abs() {
        app.send(&[wheel(-doublings.signum() as f32)]);
    }
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
    // A turn of any size goes no further than the ends.
    app.send(&[wheel(1000.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 256.0);
    app.send(&[wheel(-1000.0)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY / 256.0);
}

// A wheel that turns by parts of a notch, like by GameInput's 120ths of one,
// doubles once they add up to a whole notch, while Ctrl, Shift and Alt stay
// held.
#[test]
fn parts_of_a_notch_add_up_while_the_modifiers_stay_held() {
    let mut app = holding();
    let part = 1.0 / 120.0;
    for _ in 0..119 {
        app.send(&[wheel(part)]);
    }
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
    app.send(&[wheel(part)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0);
    // Turning back takes back what was turned.
    app.send(&[wheel(0.5), wheel(-0.5), wheel(0.5)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0);
    // Letting go of one of them forgets the part.
    app.release_key(Key::ALT).hold(Key::ALT);
    app.send(&[wheel(0.5)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 2.0);
    app.send(&[wheel(0.5)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY * 4.0);
    // So does the middle button.
    app.send(&[wheel(0.5), PRESS, wheel(0.5)]);
    assert_eq!(sensitivity(&app), MOUSE_SENSITIVITY);
}

// Tests' and scripts' moves still land the pointer exactly where they point,
// even with the sensitivity changed earlier in the same frame.
#[test]
fn made_up_moves_land_exactly_whatever_the_sensitivity() {
    let there = Point::new(123.25, 456.75);
    let away = Point::new(1800.5, 900.25);
    let mut app = Headless::new(Watching::default());
    app.queue(&HOLD).queue(&[wheel(1.0)]).queue_move(there).frame();
    assert_eq!((app.pointer(), sensitivity(&app)), (there, MOUSE_SENSITIVITY * 2.0));
    app.queue(&[wheel(-3.0)]).queue_move(away).queue(&[PRESS]).queue_move(there).frame();
    assert_eq!((app.pointer(), sensitivity(&app)), (there, MOUSE_SENSITIVITY));

    let script = Script::parse(
        r#"{ "Steps": [
            { "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] },
            { "Frame": 1, "Scroll": { "At": [100, 300], "Notches": -1 } },
            { "Frame": 1, "Move": [1800.5, 900.25] }
        ] }"#,
    )
    .unwrap();
    let mut app = Headless::new(Watching::default());
    let events = ScriptRunner::new(script).frame(1, &app.ui).unwrap().events;
    app.send(&events);
    assert_eq!((app.pointer(), sensitivity(&app)), (away, MOUSE_SENSITIVITY / 2.0));
}
