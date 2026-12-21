// Tests that a frame's input applies in the order that it happened, each event
// on the state that the events before it left.

use gui_2::{Context, Event, FrameInput, Gamepad, GamepadButtons, Headless, Key, Modifiers, MouseButton, Program, Tree, Ui};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Add,
    Undo,
    Jump,
    Tick(f32, f64, bool),
    Echo,
}

#[derive(Default)]
struct Order {
    presses: u32,
    undos: u32,
    jumps: u32,
    // Each step's delta, its time, and whether it was its frame's last.
    ticks: Vec<(f32, f64, bool)>,
}

impl Program for Order {
    type Message = Msg;

    fn title(&self) -> String {
        "Order".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Msg> {
        let mut messages = Vec::new();
        if ui.input().button_pressed(MouseButton::Left) {
            messages.push(Msg::Add);
        }
        if ui.shortcut(Modifiers::CONTROL, Key::Z) {
            messages.push(Msg::Undo);
        }
        if ui.input().gamepad_pressed(GamepadButtons::A) {
            messages.push(Msg::Jump);
        }
        messages.push(Msg::Tick(ui.delta(), ui.time(), ui.last_step()));
        messages
    }

    fn update(&mut self, message: Msg, ui: &mut Context<Msg>) {
        match message {
            Msg::Add => self.presses += 1,
            Msg::Undo => self.undos += 1,
            Msg::Jump => self.jumps += 1,
            Msg::Tick(delta, time, last) => self.ticks.push((delta, time, last)),
            Msg::Echo => ui.send(Msg::Echo),
        }
    }

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

fn press(key: Key) -> Event {
    Event::KeyPressed(key)
}

#[test]
fn two_presses_in_one_frame_are_two() {
    let mut app = Headless::new(Order::default());
    let click = [Event::ButtonPressed(MouseButton::Left), Event::ButtonReleased(MouseButton::Left)];
    app.queue(&click).send(&click);
    assert_eq!(app.program.presses, 2);
}

#[test]
fn a_shortcut_sees_the_modifiers_held_as_its_key_went_down() {
    let mut app = Headless::new(Order::default());
    app.send(&[press(Key::CONTROL), press(Key::Z), Event::KeyReleased(Key::CONTROL), Event::KeyReleased(Key::Z)]);
    assert_eq!(app.program.undos, 1, "Ctrl was held as Z went down");
    app.send(&[press(Key::Z), press(Key::CONTROL), Event::KeyReleased(Key::Z), Event::KeyReleased(Key::CONTROL)]);
    assert_eq!(app.program.undos, 1, "Ctrl went down after Z");
    app.send(&[press(Key::CONTROL), press(Key::Z), Event::KeyReleased(Key::Z), press(Key::Z), Event::KeyReleased(Key::Z), Event::KeyReleased(Key::CONTROL)]);
    assert_eq!(app.program.undos, 3, "two presses of Ctrl+Z");
}

#[test]
fn a_gamepad_button_tapped_within_a_frame_is_pressed() {
    let mut app = Headless::new(Order::default());
    let holding_a = Gamepad {
        connected: true,
        buttons: GamepadButtons(GamepadButtons::A),
        ..Gamepad::default()
    };
    app.send(&[Event::Gamepad(holding_a), Event::Gamepad(Gamepad::default())]);
    assert_eq!(app.program.jumps, 1);
    assert!(!app.ui.gamepad().buttons.contains(GamepadButtons::A));
}

#[test]
fn a_frame_s_time_passes_once_after_its_events() {
    let mut app = Headless::new(Order::default());
    let before = app.time();
    app.program.ticks.clear();
    app.send(&[press(Key::Q), Event::KeyReleased(Key::Q), press(Key::W)]);
    let now = app.time();
    assert_eq!(app.program.ticks, [(0.0, now, false), (0.0, now, false), ((now - before) as f32, now, true)]);
    app.program.ticks.clear();
    app.frame();
    assert_eq!(app.program.ticks, [((app.time() - now) as f32, app.time(), true)]);
}

#[test]
fn a_frame_s_time_is_its_delta_added_to_the_frames_before() {
    let mut app = Headless::new(Order::default());
    let before = app.time();
    for delta in [0.01, 0.01, 0.023, 0.0, 0.25] {
        app.program.ticks.clear();
        app.frame_input(FrameInput { delta, events: vec![press(Key::Q)] });
        let ticks = &app.program.ticks;
        assert_eq!(ticks.last(), Some(&(delta as f32, app.time(), true)), "{delta}");
        assert!(ticks[..ticks.len() - 1].iter().all(|(tick, _, last)| *tick == 0.0 && !last), "{delta}");
    }
    assert!((app.time() - before - 0.293).abs() < 1e-12, "{}", app.time() - before);
}

#[test]
fn a_frame_of_many_steps_applies_all_their_messages() {
    let mut app = Headless::new(Order::default());
    app.program.ticks.clear();
    app.send(&vec![Event::KeyReleased(Key::Q); 10_001]);
    assert_eq!(app.program.ticks.len(), 10_001);
}

#[test]
#[should_panic(expected = "messages without end")]
fn a_chain_of_messages_that_never_ends_stops_the_program() {
    let mut app = Headless::new(Order::default());
    app.send_message(Msg::Echo);
}
