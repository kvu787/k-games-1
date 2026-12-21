// The window's buttons at the PerfBar's right end, for its cursor mode and
// closing (widgets/buttons.rs): each drawn as its sprite, where gui.aseprite
// draws it, and acting as the left mouse button goes down on it, on that
// frame, with a press that the program doesn't get. And the interface's
// shortcut that does what one of them does, Ctrl+Shift+Alt+F11.

use aseprite::Canvas;
use gui_2::drawing::painter::SOLID;
use gui_2::json::Value;
use gui_2::widgets::buttons::{BarButton, button_sprite};
use gui_2::{Context, CursorMode, Event, Fonts, Headless, Key, MouseButton, Point, Program, Rect, Tree, Ui};

// A program that records what it gets of the left mouse button and the keys.
#[derive(Default)]
struct Watching {
    presses: u32,
    releases: u32,
    // The steps in which it saw the button held.
    held: u32,
    keys: Vec<Key>,
}

#[derive(Clone)]
enum Message {
    Pressed,
    Released,
    Held,
    Key(Key),
}

impl Program for Watching {
    type Message = Message;

    fn title(&self) -> String {
        "Watching".to_string()
    }

    fn input(&self, ui: &Ui) -> Vec<Message> {
        let input = ui.input();
        let mut messages: Vec<Message> = input.keys_pressed().iter().map(|key| Message::Key(*key)).collect();
        if input.button_pressed(MouseButton::Left) {
            messages.push(Message::Pressed);
        }
        if input.button_released(MouseButton::Left) {
            messages.push(Message::Released);
        }
        if input.button_down(MouseButton::Left) {
            messages.push(Message::Held);
        }
        messages
    }

    fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
        match message {
            Message::Pressed => self.presses += 1,
            Message::Released => self.releases += 1,
            Message::Held => self.held += 1,
            Message::Key(key) => self.keys.push(key),
        }
    }

    fn view(&self, _ui: &Ui) -> Tree {
        Tree::new()
    }
}

const PRESS: Event = Event::ButtonPressed(MouseButton::Left);
const RELEASE: Event = Event::ButtonReleased(MouseButton::Left);
// A place in the program's part of the window.
const AWAY: Point = Point::new(100.0, 100.0);

fn new_app() -> Headless<Watching> {
    Headless::new(Watching::default())
}

// The pointer to the button's middle, and the left button down there, on one
// frame.
fn press(app: &mut Headless<Watching>, button: BarButton) {
    let at = app.area(button.name()).center();
    app.queue_move(at).queue(&[PRESS]).frame();
}

// The PerfBar's text as the last frame drew it: its glyphs, in their columns.
fn drawn_bar_text(app: &Headless<Watching>) -> String {
    let advance = app.ui.fonts().advance() as i32;
    let bottom = app.ui.content_top() as i32;
    let mut text = Vec::new();
    for quad in app.ui.draw_list().quads().iter().filter(|quad| quad.glyph != SOLID && quad.area.top < bottom) {
        let column = ((quad.origin[0] - 2) / advance) as usize;
        text.resize(text.len().max(column + 1), b' ');
        text[column] = quad.glyph as u8;
    }
    String::from_utf8(text).unwrap()
}

fn interface_state(app: &Headless<Watching>, name: &str) -> Value {
    app.state().get("Interface").and_then(|interface| interface.get(name)).cloned().unwrap()
}

// Where gui.aseprite draws each button: 17 × 17 pixels, 2 pixels apart, from
// the window's top edge, and the last against its right edge.
const AREAS: [(BarButton, Rect); 2] = [(BarButton::Cursor, Rect::new(1884.0, 0.0, 17.0, 17.0)), (BarButton::Close, Rect::new(1903.0, 0.0, 17.0, 17.0))];

#[test]
fn each_button_is_where_gui_aseprite_draws_it() {
    let app = new_app();
    assert_eq!(BarButton::ALL, AREAS.map(|(button, _)| button));
    for (button, area) in AREAS {
        assert_eq!(app.area(button.name()), area, "{button:?}");
    }
}

// Every pixel of a button's square shows its sprite's, or the bar's white
// through a transparent one, and every pixel around the squares is white.
#[test]
fn each_button_is_drawn_as_its_sprite() {
    let app = new_app();
    let size = app.size();
    let frame = app.ui.draw_list().draw_on_cpu(app.ui.fonts().font(), size.width as u32, size.height as u32, [128; 3]);
    let shown = |x: u32, y: u32| frame[(y * size.width as u32 + x) as usize];
    let mut expected = std::collections::HashMap::new();
    for (button, area) in AREAS {
        let sprite = aseprite::load(&button.sprite_path()).unwrap();
        for y in 0..sprite.height {
            for x in 0..sprite.width {
                let [red, green, blue, alpha] = sprite.pixel(x, y);
                let color = if alpha == 0 { [255; 3] } else { [red, green, blue] };
                expected.insert((area.x as u32 + x, area.y as u32 + y), color);
            }
        }
    }
    // From 2 pixels left of the first button to the window's right edge, and
    // down to the bar's line.
    for y in 0..17 {
        for x in 1882..1920 {
            let color = expected.get(&(x, y)).copied().unwrap_or([255; 3]);
            assert_eq!(shown(x, y), color, "the pixel at x = {x}, y = {y}");
        }
    }
}

// A button's sprite has to be a square as tall as the bar, and pixel art.
#[test]
fn a_sprite_that_can_t_be_a_button_says_why() {
    let fonts = Fonts::new().unwrap();
    let opaque = |width, height| {
        let mut canvas = Canvas::new(width, height);
        canvas.pixels.fill([0, 0, 0, 255]);
        canvas
    };
    button_sprite(&opaque(17, 17), &fonts).unwrap();
    assert_eq!(button_sprite(&opaque(17, 16), &fonts).unwrap_err(), "It's 17 × 16 pixels. It must be 17 × 17, as tall as the bar.");
    assert_eq!(button_sprite(&Canvas::new(17, 17), &fonts).unwrap_err(), "Every pixel is transparent.");
}

// Ctrl+Shift+Alt+F10 switches Reflex's boost, on the frame of its press, as
// the PerfBar and the interface's state say, and the main loop has Reflex
// take it on for the next frame. The program gets the modifiers, but neither
// F10's press nor its release. Programs have no vertical sync of their own,
// so the interface has none to say.
#[test]
fn ctrl_shift_alt_f10_switches_reflex_s_boost_and_never_reaches_the_program() {
    let mut app = new_app();
    assert!(app.ui.reflex_boost());
    assert!(drawn_bar_text(&app).contains("Boost =  on"), "{}", drawn_bar_text(&app));
    assert_eq!(interface_state(&app, "ReflexBoost"), Value::Bool(true));
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F10)]);
    assert!(!app.ui.reflex_boost());
    assert!(drawn_bar_text(&app).contains("Boost = off"), "{}", drawn_bar_text(&app));
    assert_eq!(interface_state(&app, "ReflexBoost"), Value::Bool(false));
    assert!(!app.ui.input().key_down(Key::F10));
    app.send(&[Event::KeyReleased(Key::F10)]);
    assert!(app.ui.input().keys_released().is_empty());
    assert!(!app.ui.reflex_boost());
    app.send(&[Event::KeyPressed(Key::F10)]);
    assert!(app.ui.reflex_boost());
    assert_eq!(app.program.keys, [Key::CONTROL, Key::SHIFT, Key::ALT]);
    assert!(!drawn_bar_text(&app).contains("VSync"), "{}", drawn_bar_text(&app));
    assert!(app.state().get("Interface").unwrap().get("VerticalSync").is_none());
}

// F10 alone, with fewer of the modifiers, or pressed before them, is a key
// like any other, which switches nothing.
#[test]
fn f10_otherwise_is_only_a_key() {
    let mut app = new_app();
    app.send(&[Event::KeyPressed(Key::F10), Event::KeyReleased(Key::F10)]);
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F10), Event::KeyReleased(Key::F10)]);
    app.send(&[Event::KeyPressed(Key::F10), Event::KeyPressed(Key::SHIFT), Event::KeyReleased(Key::F10)]);
    assert!(app.ui.reflex_boost());
    assert_eq!(app.program.keys, [Key::F10, Key::CONTROL, Key::ALT, Key::F10, Key::F10, Key::SHIFT]);
}

// Ctrl+Shift+Alt+F11 does what the cursor button does, on the frame of its
// press, which draws the pointer, or doesn't, as the new mode has it, while
// the window keeps Windows' cursor. The program gets the modifiers, but
// neither F11's press nor its release.
#[test]
fn ctrl_shift_alt_f11_switches_the_cursor_s_mode_and_never_reaches_the_program() {
    let mut app = new_app();
    app.draw_pointer(true).move_point(AWAY);
    assert!(app.ui.draw_list().pointer().is_some());
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F11)]);
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    assert!(app.ui.draw_list().pointer().is_none(), "Windows draws its own cursor");
    assert_eq!(interface_state(&app, "CursorMode"), Value::from("Windows"));
    assert_eq!(app.program.keys, [Key::CONTROL, Key::SHIFT, Key::ALT]);
    assert!(!app.ui.input().key_down(Key::F11));
    app.send(&[Event::KeyReleased(Key::F11)]);
    assert!(app.ui.input().keys_released().is_empty());
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    app.send(&[Event::KeyPressed(Key::F11)]);
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    assert!(app.ui.draw_list().pointer().is_some());
    assert_eq!(app.program.keys, [Key::CONTROL, Key::SHIFT, Key::ALT]);
}

// F11 alone, with fewer of the modifiers, or pressed before them, is a key
// like any other, which switches nothing.
#[test]
fn f11_otherwise_is_only_a_key() {
    let mut app = new_app();
    app.send(&[Event::KeyPressed(Key::F11), Event::KeyReleased(Key::F11)]);
    app.send(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F11), Event::KeyReleased(Key::F11)]);
    app.send(&[Event::KeyPressed(Key::F11), Event::KeyPressed(Key::SHIFT), Event::KeyReleased(Key::F11)]);
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    assert_eq!(app.program.keys, [Key::F11, Key::CONTROL, Key::ALT, Key::F11, Key::F11, Key::SHIFT]);
}

// Each switch of a frame switches the mode, by the shortcut or the button,
// so two leave it as the frame found it.
#[test]
fn two_switches_in_a_frame_cancel_out() {
    let mut app = new_app();
    app.queue(&[Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)])
        .queue(&[Event::KeyPressed(Key::F11), Event::KeyReleased(Key::F11), Event::KeyPressed(Key::F11)])
        .frame();
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    let at = app.area("CursorButton").center();
    app.queue(&[Event::KeyReleased(Key::F11), Event::KeyPressed(Key::F11)]).queue_move(at).queue(&[PRESS]).frame();
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    assert_eq!(app.program.presses, 0);
}

// A script presses Ctrl+Shift+Alt+F11 like any of the interface's shortcuts.
#[test]
fn a_script_can_press_ctrl_shift_alt_f11() {
    let presses = [r#"{ "Frame": 1, "Key": "Ctrl+Shift+Alt+F11" }"#, r#"{ "Frame": 1, "Hold": ["Ctrl", "Shift", "Alt"] }, { "Frame": 2, "Key": "F11" }"#];
    for steps in presses {
        let script = format!(r#"{{ "Steps": [ {steps} ] }}"#);
        assert!(gui_2::Script::parse(&script).is_ok(), "{steps}");
    }
}

// The frame that switches the mode draws the pointer, or doesn't, as the new
// mode has it, while the window keeps Windows' cursor.
#[test]
fn the_cursor_button_switches_the_cursor_s_mode_on_the_frame_of_its_press() {
    let mut app = new_app();
    app.draw_pointer(true);
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    press(&mut app, BarButton::Cursor);
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    assert!(app.ui.draw_list().pointer().is_none(), "Windows draws its own cursor");
    assert_eq!(interface_state(&app, "CursorMode"), Value::from("Windows"));
    // It stays, through its release and the frames after it.
    app.send(&[RELEASE]).frames(2);
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    // The pointer follows Windows' cursor then, which presses it again.
    app.send(&[Event::PointerMoved(AWAY)]);
    let at = app.area("CursorButton").center();
    app.send(&[Event::PointerMoved(at), PRESS]);
    assert_eq!(app.ui.cursor_mode(), CursorMode::GameInput);
    assert!(app.ui.draw_list().pointer().is_some());
    assert_eq!(interface_state(&app, "CursorMode"), Value::from("GameInput"));
}

#[test]
fn the_close_button_closes_on_the_frame_of_its_press() {
    let mut app = new_app();
    press(&mut app, BarButton::Close);
    assert!(app.closed());
}

// As with Ctrl+Shift+Alt+F12, the frame's input before the press happens, and
// nothing after it does.
#[test]
fn nothing_after_the_close_button_s_press_happens() {
    let mut app = new_app();
    let at = app.area("CloseButton").center();
    app.queue(&[Event::KeyPressed(Key::A)]).queue_move(at).queue(&[PRESS, Event::KeyPressed(Key::B), RELEASE]).frame();
    assert!(app.closed());
    assert_eq!(app.program.keys, [Key::A]);
}

// A button is its square, counting its left and top edges and not its right
// and bottom ones, so a press half a pixel off it, or between two, is the
// program's. Its top is the window's, which the pointer can't go above.
#[test]
fn a_press_acts_on_a_button_only_inside_its_square() {
    let area = new_app().area("CursorButton");
    let points = [
        (Point::new(area.x, area.y), true),
        (Point::new(area.right() - 0.5, area.bottom() - 0.5), true),
        (Point::new(area.x - 0.5, area.y), false),
        (Point::new(area.right(), area.y), false),
        (Point::new(area.x, area.bottom()), false),
    ];
    for (point, hits) in points {
        let mut app = new_app();
        app.queue_move(point).queue(&[PRESS]).frame();
        assert_eq!(app.ui.cursor_mode() == CursorMode::Windows, hits, "{point:?}");
        assert_eq!(app.program.presses, u32::from(!hits), "{point:?}");
        assert!(!app.closed(), "{point:?}");
    }
}

// Only the left button's going down on it: not the pointer over it, another
// button's press, or a left press elsewhere that's dragged onto it and let go
// of there.
#[test]
fn only_a_left_press_on_a_button_acts() {
    let mut app = new_app();
    let at = app.area("CloseButton").center();
    app.move_point(at);
    for button in [MouseButton::Right, MouseButton::Middle] {
        app.send(&[Event::ButtonPressed(button)]);
        app.send(&[Event::ButtonReleased(button)]);
    }
    app.queue_move(AWAY).queue(&[PRESS]).queue_move(at).frame();
    app.send(&[RELEASE]);
    assert!(!app.closed());
    assert_eq!((app.program.presses, app.program.releases), (1, 1));
}

// The program gets neither the press of a button nor its release, and never
// sees the mouse button held by it. A press elsewhere is the program's again.
#[test]
fn a_button_s_press_is_not_the_program_s() {
    let mut app = new_app();
    press(&mut app, BarButton::Cursor);
    app.frames(2).move_point(AWAY).send(&[RELEASE]);
    assert_eq!((app.program.presses, app.program.releases, app.program.held), (0, 0, 0));
    app.queue(&[PRESS]).frame();
    app.send(&[RELEASE]);
    assert_eq!((app.program.presses, app.program.releases, app.program.held), (1, 1, 1));
}

// A press lands where the pointer was as the button went down, whatever the
// frame's motion does after it, and each of a frame's presses counts.
#[test]
fn a_press_lands_where_the_pointer_was_as_the_button_went_down() {
    // Whether a frame with the events that `queue` queues, with the cursor
    // button's middle, switched the cursor's mode.
    let switched = |queue: fn(&mut Headless<Watching>, Point)| {
        let mut app = new_app();
        let at = app.area("CursorButton").center();
        queue(&mut app, at);
        app.frame();
        app.ui.cursor_mode() == CursorMode::Windows
    };
    assert!(switched(|app, at| {
        app.queue_move(at).queue(&[PRESS]).queue_move(AWAY).queue(&[RELEASE]);
    }));
    assert!(!switched(|app, at| {
        app.queue_move(AWAY).queue(&[PRESS]).queue_move(at).queue(&[RELEASE]);
    }));
    assert!(!switched(|app, at| {
        app.queue_move(at).queue(&[PRESS, RELEASE, PRESS, RELEASE]);
    }));
    assert!(switched(|app, at| {
        app.queue_move(at).queue(&[PRESS, RELEASE, PRESS, RELEASE, PRESS]);
    }));
}

// The buttons work over the error page of a setup that isn't supported, where
// closing matters most.
#[test]
fn the_buttons_work_over_the_error_page() {
    let mut app = new_app();
    let problems = ["The display is 2560 x 1440 pixels. It must be 3840 x 2160.".to_string()];
    for button in BarButton::ALL {
        let at = app.area(button.name()).center();
        app.queue_move(at).queue(&[PRESS, RELEASE]).unsupported_frame(&problems);
    }
    assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
    assert!(app.closed());
}
