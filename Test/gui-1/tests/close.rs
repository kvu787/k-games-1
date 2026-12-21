use gui_1::{Button, Context, Event, Headless, Key, Program, Rect, Tree, Ui};

#[derive(Default)]
struct Closing {
    typed: u32,
    keys: Vec<Key>,
}

#[derive(Clone)]
enum Message {
    Key(Key),
    Close,
}

impl Program for Closing {
    type Message = Message;

    fn title(&self) -> String {
        "Closing".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        let mut messages: Vec<Message> = ui.input().keys_pressed().iter().map(|key| Message::Key(*key)).collect();
        if ui.key_pressed(Key::Q) {
            messages.push(Message::Close);
        }
        messages
    }

    fn update(&mut self, message: Message, ui: &mut Context<Message>) {
        match message {
            Message::Key(key) => {
                self.keys.push(key);
                if key == Key::A {
                    self.typed += 1;
                }
            }
            Message::Close => ui.close(),
        }
    }

    fn view(&self, _ui: &mut Ui) -> Tree<Message> {
        let mut tree = Tree::new();
        tree.add("Button", Rect::new(100.0, 100.0, 200.0, 32.0), Button::new("Button"));
        tree
    }
}

#[test]
fn alt_f4_is_only_two_keys() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F4), Event::KeyReleased(Key::F4), Event::KeyReleased(Key::ALT)]);
    assert!(!app.closed());
    assert_eq!(app.program.keys, [Key::ALT, Key::F4]);
}

#[test]
fn nothing_happens_after_a_step_that_closes() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::Q), Event::KeyPressed(Key::A)]);
    assert!(app.closed());
    assert_eq!(app.program.typed, 0);
}

#[test]
fn what_comes_before_a_step_that_closes_happens() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::A), Event::KeyReleased(Key::A), Event::KeyPressed(Key::Q)]);
    assert!(app.closed());
    assert_eq!(app.program.typed, 1);
}

#[test]
fn f1_is_only_a_key() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::F1), Event::KeyReleased(Key::F1)]);
    assert!(!app.closed());
    assert_eq!(app.program.keys, [Key::F1]);
}

#[test]
fn f12_otherwise_is_only_a_key() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::F12), Event::KeyReleased(Key::F12)]);
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F12), Event::KeyReleased(Key::F12)]);
    app.send(&[Event::KeyPressed(Key::F12), Event::KeyPressed(Key::SHIFT), Event::KeyReleased(Key::F12)]);
    assert!(!app.closed());
    assert_eq!(app.program.keys, [Key::F12, Key::CONTROL, Key::ALT, Key::F12, Key::F12, Key::SHIFT]);
}

#[test]
#[should_panic(expected = "Ctrl+Shift+Alt+F12 is the platform's")]
fn ctrl_shift_alt_f12_never_reaches_the_interface() {
    Headless::new(Closing::default()).send(&[
        Event::KeyPressed(Key::CONTROL),
        Event::KeyPressed(Key::SHIFT),
        Event::KeyPressed(Key::ALT),
        Event::KeyPressed(Key::F12),
    ]);
}

#[test]
#[should_panic(expected = "Ctrl+Shift+Alt+F12 is the platform's")]
fn ctrl_shift_alt_f12_never_reaches_the_interface_with_the_modifiers_held_before() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)]);
    app.send(&[Event::KeyPressed(Key::F12)]);
}

#[test]
fn a_script_can_t_press_ctrl_shift_alt_f12() {
    let quits = [
        r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+F12" }"#,
        r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt", "F12"] }"#,
        r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] }, { "Frame": 2, "Key": "F12" }"#,
        r#"{ "Frame": 1, "Hold": ["Shift"] }, { "Frame": 1, "Key": "Ctrl+Alt+F12" }"#,
        r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+A" }, { "Frame": 1, "Key": "F12" }"#,
    ];
    for steps in quits {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        let error = gui_1::Script::parse(&script).unwrap_err();
        assert!(error.contains("Ctrl+Shift+Alt+F12 is the platform's"), "{error}");
    }
    // Steps run by frame, but the error names one by its place in the script.
    let script = r#"{ "Steps": [ { "Frame": 2, "Key": "F12" }, { "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] } ] }"#;
    let error = gui_1::Script::parse(script).unwrap_err();
    assert!(error.starts_with("has step 0, whose Key presses Ctrl+Shift+Alt+F12 at frame 2"), "{error}");

    let allowed = [
        r#"{ "Frame": 1, "Key": "F12" }"#,
        r#"{ "Frame": 1, "Key": "Ctrl+Shift+F12" }"#,
        r#"{ "Frame": 1, "Hold": ["W", "F12"] }"#,
        r#"{ "Frame": 1, "Hold": ["F12", "Ctrl", "Shift", "Alt"] }"#,
        r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+A" }, { "Frame": 2, "Key": "F12" }"#,
        r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] }, { "Frame": 2, "Hold": ["Ctrl", "Shift"] }, { "Frame": 2, "Key": "F12" }"#,
        r#"{ "Frame": 1, "Key": "F1" }"#,
    ];
    for steps in allowed {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        assert!(gui_1::Script::parse(&script).is_ok(), "{steps}");
    }
}

#[test]
#[should_panic(expected = "Ctrl+Shift+Alt+F11 is the platform's")]
fn ctrl_shift_alt_f11_never_reaches_the_interface() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)]);
    app.send(&[Event::KeyPressed(Key::F11)]);
}

#[test]
fn f11_otherwise_is_only_a_key() {
    let mut app = Headless::new(Closing::default());
    app.send(&[Event::KeyPressed(Key::F11), Event::KeyReleased(Key::F11)]);
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::F11)]);
    assert!(!app.closed());
    assert_eq!(app.program.keys, [Key::F11, Key::CONTROL, Key::SHIFT, Key::F11]);
}

#[test]
fn a_script_can_t_press_ctrl_shift_alt_f11() {
    let switches = [
        r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+F11" }"#,
        r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] }, { "Frame": 2, "Key": "F11" }"#,
    ];
    for steps in switches {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        let error = gui_1::Script::parse(&script).unwrap_err();
        assert!(error.contains("presses Ctrl+Shift+Alt+F11 at frame"), "{error}");
        assert!(error.contains("Ctrl+Shift+Alt+F11 is the platform's, which switches the cursor, and which a script can't press"), "{error}");
    }
    let allowed = [r#"{ "Frame": 1, "Key": "F11" }"#, r#"{ "Frame": 1, "Key": "Ctrl+Alt+F11" }"#, r#"{ "Frame": 1, "Hold": ["F11", "Ctrl", "Shift", "Alt"] }"#];
    for steps in allowed {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        assert!(gui_1::Script::parse(&script).is_ok(), "{steps}");
    }
}
