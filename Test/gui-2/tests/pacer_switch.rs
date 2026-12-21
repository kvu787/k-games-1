// Ctrl+Shift+Alt+F9, the interface's shortcut that switches the frame pacer
// off and on: the PerfBar and the state say the new state on the frame of its
// press (law of the frame), the program gets neither F9's press nor its
// release, F9 is otherwise a key like any other, and switching starts the
// PerfBar's late frames over. That the main loop then paces the next frame,
// or doesn't, needs a window in the foreground, which tests don't open.

use gui_2::json::Value;
use gui_2::performance::Performance;
use gui_2::{Context, Event, Headless, Key, Program, Tree, Ui, clock};

// A program that records the keys that it gets.
#[derive(Default)]
struct Watching {
    pressed: Vec<Key>,
    released: Vec<Key>,
}

#[derive(Clone)]
enum Message {
    Pressed(Key),
    Released(Key),
}

impl Program for Watching {
    type Message = Message;

    fn title(&self) -> String {
        "Watching".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        let input = ui.input();
        let pressed = input.keys_pressed().iter().map(|key| Message::Pressed(*key));
        let released = input.keys_released().iter().map(|key| Message::Released(*key));
        pressed.chain(released).collect()
    }

    fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
        match message {
            Message::Pressed(key) => self.pressed.push(key),
            Message::Released(key) => self.released.push(key),
        }
    }

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

const MODIFIERS: [Event; 3] = [Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)];

// The program, with its frames as a live run's that paces them at 115 frames
// a second, the cap at 119.998 Hz.
fn paced_app() -> Headless<Watching> {
    let mut app = Headless::new(Watching::default());
    app.set_pacer_rate(Some(115.0)).frame();
    app
}

fn frame_pacer_state(app: &Headless<Watching>) -> Value {
    app.state().get("Interface").and_then(|interface| interface.get("FramePacer")).cloned().unwrap()
}

fn bar(app: &Headless<Watching>) -> String {
    app.ui.perf_bar_text().unwrap()
}

#[test]
fn the_pacer_starts_switched_on() {
    let app = paced_app();
    assert!(app.ui.frame_pacer());
    assert_eq!(app.ui.pacing(), Some(115.0));
    assert_eq!(frame_pacer_state(&app), Value::from(true));
    assert!(bar(&app).contains("| Pacer = 115.0 | Late =   0"), "{}", bar(&app));
}

// The frame that presses it says the new state, in the PerfBar and the
// state, and the program gets the modifiers, but neither F9's press nor its
// release. Pressing F9 again while the modifiers are still held switches it
// back.
#[test]
fn ctrl_shift_alt_f9_switches_the_pacer_on_the_frame_of_its_press_and_never_reaches_the_program() {
    let mut app = paced_app();
    app.send(&MODIFIERS).send(&[Event::KeyPressed(Key::F9)]);
    assert!(!app.ui.frame_pacer());
    assert_eq!(app.ui.pacing(), None);
    assert_eq!(frame_pacer_state(&app), Value::from(false));
    assert!(bar(&app).contains("| Pacer =   off | Late =   -"), "{}", bar(&app));
    assert_eq!(app.program.pressed, [Key::CONTROL, Key::SHIFT, Key::ALT]);
    assert!(!app.ui.input().key_down(Key::F9));

    app.send(&[Event::KeyReleased(Key::F9)]);
    assert!(app.ui.input().keys_released().is_empty());
    assert!(app.program.released.is_empty());
    assert!(!app.ui.frame_pacer());

    app.send(&[Event::KeyPressed(Key::F9)]);
    assert!(app.ui.frame_pacer());
    assert_eq!(app.ui.pacing(), Some(115.0));
    assert_eq!(frame_pacer_state(&app), Value::from(true));
    assert!(bar(&app).contains("| Pacer = 115.0 | Late =   0"), "{}", bar(&app));
    assert_eq!(app.program.pressed, [Key::CONTROL, Key::SHIFT, Key::ALT]);
}

// F9 alone, with fewer of the modifiers, or pressed before them, is a key
// like any other, which switches nothing.
#[test]
fn f9_otherwise_is_only_a_key() {
    let mut app = paced_app();
    app.send(&[Event::KeyPressed(Key::F9), Event::KeyReleased(Key::F9)]);
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F9), Event::KeyReleased(Key::F9)]);
    app.send(&[Event::KeyPressed(Key::F9), Event::KeyPressed(Key::SHIFT), Event::KeyReleased(Key::F9)]);
    assert!(app.ui.frame_pacer());
    assert_eq!(app.program.pressed, [Key::F9, Key::CONTROL, Key::ALT, Key::F9, Key::F9, Key::SHIFT]);
    assert_eq!(app.program.released, [Key::F9, Key::F9, Key::F9]);
}

// Each press switches it, so two in a frame leave it as the frame found it.
#[test]
fn two_switches_in_a_frame_cancel_out() {
    let mut app = paced_app();
    app.queue(&MODIFIERS)
        .queue(&[Event::KeyPressed(Key::F9), Event::KeyReleased(Key::F9), Event::KeyPressed(Key::F9)])
        .frame();
    assert!(app.ui.frame_pacer());
    assert_eq!(app.ui.pacing(), Some(115.0));
}

// Switching starts the PerfBar's late frames over, so that once the pacer
// is on again, Late counts only the frames that it paced since, from the
// frame that switches it.
#[test]
fn switching_the_pacer_starts_its_late_frames_over() {
    let mut performance = Performance::without_latency("none in a test");
    // A second ahead, so that it's in the last second at the frame's start,
    // however long the test takes to get there.
    performance.late_frame(clock::now() + clock::frequency());
    let mut app = paced_app();
    app.set_performance(performance).frame();
    assert!(bar(&app).contains("| Pacer = 115.0 | Late =   1"), "{}", bar(&app));
    app.queue(&MODIFIERS)
        .queue(&[Event::KeyPressed(Key::F9), Event::KeyReleased(Key::F9), Event::KeyPressed(Key::F9)])
        .frame();
    assert!(bar(&app).contains("| Pacer = 115.0 | Late =   0"), "{}", bar(&app));
}

// In a run that can't pace, like a scripted one, the switch still switches,
// and the PerfBar says off either way.
#[test]
fn a_run_that_doesn_t_pace_switches_too() {
    let mut app = Headless::new(Watching::default());
    assert!(app.ui.frame_pacer());
    assert!(bar(&app).contains("| Pacer =   off | Late =   -"), "{}", bar(&app));
    app.send(&MODIFIERS).send(&[Event::KeyPressed(Key::F9)]);
    assert!(!app.ui.frame_pacer());
    assert_eq!(frame_pacer_state(&app), Value::from(false));
    assert!(bar(&app).contains("| Pacer =   off | Late =   -"), "{}", bar(&app));
}

// The page that a window shows instead of the program in a setup that isn't
// supported takes the interface's shortcuts too.
#[test]
fn it_switches_on_the_error_page_too() {
    let mut app = paced_app();
    let problems = vec!["The window isn't 3840 × 2160.".to_string()];
    app.queue(&MODIFIERS).queue(&[Event::KeyPressed(Key::F9)]).unsupported_frame(&problems);
    assert!(!app.ui.frame_pacer());
    assert!(bar(&app).contains("| Pacer =   off | Late =   -"), "{}", bar(&app));
}

// A script presses Ctrl+Shift+Alt+F9 like any of the interface's shortcuts.
#[test]
fn a_script_can_press_ctrl_shift_alt_f9() {
    let presses = [r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+F9" }"#, r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] }, { "Frame": 2, "Key": "F9" }"#];
    for steps in presses {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        assert!(gui_2::Script::parse(&script).is_ok(), "{steps}");
    }
}
