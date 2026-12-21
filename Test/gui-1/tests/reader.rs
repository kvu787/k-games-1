// The readings, the focus changes and the moves of Windows' cursor are made up.

use gui_1::gameinput_bindings_raw::*;
use gui_1::input::reader::{Connections, InputReader, WindowState, connections};
use gui_1::{CursorMode, CursorMove, FocusChange};
use gui_1::{Event, GamepadButtons, Input, Key, MouseButton, Point, Reading};

const KEYBOARD: usize = 1;
const MOUSE: usize = 2;
const GAMEPAD: usize = 3;
const A: (u8, u32) = (0x41, 0x1E);
const LEFT_SHIFT: (u8, u32) = (0xA0, 0x2A);
const RIGHT_SHIFT: (u8, u32) = (0xA1, 0x36);
const LEFT_CONTROL: (u8, u32) = (0xA2, 0x1D);
const LEFT_ALT: (u8, u32) = (0xA4, 0x38);
const BACKSPACE: (u8, u32) = (0x08, 0x0E);
const F1: (u8, u32) = (0x70, 0x3B);
const F11: (u8, u32) = (0x7A, 0x57);
const F12: (u8, u32) = (0x7B, 0x58);

fn keyboard(time: i64, keys: &[(u8, u32)]) -> (i64, Reading) {
    let keys = keys
        .iter()
        .map(|(virtual_key, scan_code)| GameInputKeyState {
            scanCode: *scan_code,
            codePoint: 0,
            virtualKey: *virtual_key,
            isDeadKey: false,
        })
        .collect();
    let reading = Reading {
        device: Some(KEYBOARD),
        kinds: GameInputKindKeyboard,
        keys,
        ..Default::default()
    };
    (time, reading)
}

fn mouse(time: i64, buttons: GameInputMouseButtons, wheel: i64) -> (i64, Reading) {
    let reading = Reading {
        device: Some(MOUSE),
        kinds: GameInputKindMouse,
        mouse: GameInputMouseState {
            buttons,
            positions: GameInputMouseRelativePosition,
            wheelY: wheel,
            ..Default::default()
        },
        ..Default::default()
    };
    (time, reading)
}

// The position is the motion's running total, in counts.
fn mouse_at(time: i64, buttons: GameInputMouseButtons, x: i64, y: i64) -> (i64, Reading) {
    let (time, mut reading) = mouse(time, buttons, 0);
    reading.mouse.positionX = x;
    reading.mouse.positionY = y;
    (time, reading)
}

// The totals of the motion and the wheel.
fn mouse_with(time: i64, x: i64, y: i64, wheel: i64) -> (i64, Reading) {
    let (time, mut reading) = mouse_at(time, GameInputMouseNone, x, y);
    reading.mouse.wheelY = wheel;
    (time, reading)
}

fn gamepad(time: i64, buttons: GameInputGamepadButtons) -> (i64, Reading) {
    gamepad_of(GAMEPAD, time, buttons)
}

fn gamepad_of(device: usize, time: i64, buttons: GameInputGamepadButtons) -> (i64, Reading) {
    let reading = Reading {
        device: Some(device),
        kinds: GameInputKindGamepad,
        gamepad: GameInputGamepadState {
            buttons,
            ..Default::default()
        },
        ..Default::default()
    };
    (time, reading)
}

// The window lets the cursor go as it finds that it lost focus, before the
// frame's readings are read.
fn window(focus: Option<(i64, bool)>) -> WindowState {
    WindowState {
        focus_changes: focus.map(|(time, gained)| FocusChange { time, gained }).into_iter().collect(),
        keeps_cursor: focus.is_none_or(|(_, gained)| gained),
        ..WindowState::default()
    }
}

fn following(focus: Option<(i64, bool)>, moves: &[(i64, Point)]) -> WindowState {
    WindowState {
        cursor_mode: CursorMode::Windows,
        cursor_moves: moves.iter().map(|(time, at)| CursorMove { time: *time, at: *at }).collect(),
        ..window(focus)
    }
}

fn placing(focus: Option<(i64, bool)>, at: Point) -> WindowState {
    WindowState {
        pointer_placed: Some(at),
        ..window(focus)
    }
}

// The window doesn't keep the cursor while a click that was going on elsewhere
// as it got focus is held.
fn letting_go(focus: Option<(i64, bool)>) -> WindowState {
    WindowState {
        keeps_cursor: false,
        ..window(focus)
    }
}

fn buttons(events: &[Event]) -> Vec<Event> {
    events.iter().filter(|event| matches!(event, Event::ButtonPressed(_) | Event::ButtonReleased(_))).cloned().collect()
}

fn mouse_events(events: &[Event]) -> Vec<Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::MouseMoved { .. } | Event::PointerPlaced(_) | Event::PointerMoved(_) | Event::ButtonPressed(_) | Event::ButtonReleased(_) | Event::Wheel(_)))
        .cloned()
        .collect()
}

fn reader() -> InputReader {
    InputReader::new(true)
}

fn focused() -> InputReader {
    let mut reader = reader();
    reader.read(&[], &[], &window(Some((1, true))));
    reader
}

// `now` is both the counter's ticks and milliseconds.
fn step(reader: &mut InputReader, input: &mut Input, readings: &[(i64, Reading)], focus: Option<(i64, bool)>, now: i64) {
    let frame = reader.read(readings, &[], &window(focus));
    input.begin(now as f64 / 1000.0, &frame.events);
}

fn keys(events: &[Event]) -> Vec<Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::KeyPressed { .. } | Event::KeyReleased(_)))
        .cloned()
        .collect()
}

#[test]
fn a_key_press_is_its_key_and_the_interface_types_its_text() {
    let mut reader = focused();
    let mut input = Input::default();
    let mut typed = String::new();
    let mut type_frame = |events: &[Event]| {
        for step in input.steps(events) {
            input.begin(0.0, step);
            typed.push_str(&input.text);
        }
    };
    let frame = reader.read(&[keyboard(10, &[A])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A)]);
    type_frame(&frame.events);
    let frame = reader.read(&[keyboard(20, &[]), keyboard(30, &[LEFT_SHIFT]), keyboard(40, &[LEFT_SHIFT, A])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::A), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::A)]);
    type_frame(&frame.events);
    assert_eq!(typed, "aA");
}

// Otherwise a Ctrl+Backspace in one reading would be a Backspace.
#[test]
fn a_reading_s_keys_go_down_after_its_modifiers_and_up_before_them() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[LEFT_CONTROL, BACKSPACE])], &[], &window(None));
    let position = |events: &[Event], wanted: Event| events.iter().position(|event| *event == wanted);
    let control = position(&frame.events, Event::KeyPressed(Key::CONTROL));
    let backspace = position(&frame.events, Event::KeyPressed(Key::BACKSPACE));
    assert!(control.is_some() && backspace.is_some() && control < backspace, "{:?}", frame.events);
    let mut input = Input::default();
    let mut seen = false;
    for step in input.steps(&frame.events) {
        input.begin(0.0, step);
        if input.key_pressed(Key::BACKSPACE) {
            assert!(input.modifiers().control);
            seen = true;
        }
    }
    assert!(seen);
    let frame = reader.read(&[keyboard(20, &[])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::BACKSPACE), Event::KeyReleased(Key::CONTROL)]);
}

#[test]
fn shift_is_one_key_on_the_left_and_the_right() {
    let mut reader = focused();
    reader.read(&[keyboard(10, &[LEFT_SHIFT]), keyboard(20, &[LEFT_SHIFT, RIGHT_SHIFT])], &[], &window(None));
    let frame = reader.read(&[keyboard(30, &[RIGHT_SHIFT])], &[], &window(None));
    assert_eq!(keys(&frame.events), Vec::new());
    let frame = reader.read(&[keyboard(40, &[])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::SHIFT)]);
}

// GameInput's keyboard readings come only when the keys held change.
#[test]
fn a_held_key_does_not_repeat() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[A])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A)]);
    let frame = reader.read(&[], &[], &window(None));
    assert_eq!(keys(&frame.events), Vec::new());
    let frame = reader.read(&[keyboard(10 + gui_1::clock::frequency() * 2, &[])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::A)]);
}

#[test]
fn a_gamepad_button_pressed_and_let_go_of_within_a_frame_is_two_changes() {
    let mut reader = focused();
    let frame = reader.read(&[gamepad(10, GameInputGamepadA), gamepad(20, GameInputGamepadNone), gamepad(30, GameInputGamepadNone)], &[], &window(None));
    let buttons: Vec<Vec<&str>> = frame.events.iter().filter_map(|event| if let Event::Gamepad(state) = event { Some(state.buttons.names()) } else { None }).collect();
    assert_eq!(buttons, [vec!["A"], vec![], vec![]]);
    let mut input = Input::default();
    input.begin(0.0, &[Event::Gamepad(Default::default())]);
    let pressed = input.steps(&frame.events).into_iter().filter(|step| {
        input.begin(0.0, step);
        input.gamepad_pressed(GamepadButtons::A)
    });
    assert_eq!(pressed.count(), 1);
}

// GameInput's device events have no times, so they count after the frame's
// readings.
#[test]
fn a_device_s_reading_in_the_frame_it_is_unplugged_doesn_t_bring_it_back() {
    let mut reader = focused();
    reader.read(&[keyboard(10, &[A]), mouse(11, GameInputMouseLeftButton, 0)], &[], &window(None));
    let frame = reader.read(&[keyboard(15, &[A]), mouse(16, GameInputMouseLeftButton, 0)], &[KEYBOARD, MOUSE], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::A)]);
    assert!(frame.events.contains(&Event::ButtonReleased(MouseButton::Left)));
    assert!(!frame.events.contains(&Event::ButtonPressed(MouseButton::Left)));
    let frame = reader.read(&[], &[], &window(None));
    assert!(!frame.events.iter().any(|event| matches!(event, Event::KeyReleased(_) | Event::ButtonReleased(_))));
}

#[test]
fn without_focus_keys_count_for_nothing_and_ones_held_when_it_comes_count_once_let_go() {
    let mut reader = reader();
    let frame = reader.read(&[keyboard(10, &[A])], &[], &window(None));
    assert_eq!(keys(&frame.events), Vec::new());
    assert_eq!(frame.input_times, Vec::<i64>::new());
    let frame = reader.read(&[], &[], &window(Some((20, true))));
    assert_eq!(keys(&frame.events), Vec::new());
    let frame = reader.read(&[keyboard(30, &[])], &[], &window(None));
    assert_eq!(keys(&frame.events), Vec::new());
    let frame = reader.read(&[keyboard(40, &[A])], &[], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A)]);
}

#[test]
fn readings_and_focus_changes_happen_in_the_order_of_their_times() {
    let mut reader = reader();
    let frame = reader.read(&[keyboard(10, &[A]), keyboard(30, &[]), keyboard(40, &[A])], &[], &window(Some((20, true))));
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A)]);
}

// As focus goes, GameInput gives each device a reading at rest, before or
// after the frame that sees the window lose focus.
#[test]
fn a_key_held_as_focus_goes_counts_again_once_pressed_with_focus_back() {
    const ALT: (u8, u32) = (0xA4, 0x38);
    const F4: (u8, u32) = (0x73, 0x3E);
    for at_rest in [19, 21] {
        let mut reader = focused();
        let frame = reader.read(&[keyboard(10, &[ALT])], &[], &window(None));
        assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::ALT)]);
        reader.read(&[keyboard(at_rest, &[])], &[], &window(Some((20, false))));
        // GameInput doesn't report keys that are held as focus comes back.
        let frame = reader.read(&[], &[], &window(Some((40, true))));
        assert_eq!(keys(&frame.events), Vec::new());
        let frame = reader.read(&[keyboard(50, &[ALT, F4])], &[], &window(None));
        assert_eq!(
            keys(&frame.events),
            vec![Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F4)],
            "with GameInput's reading at rest at {at_rest}"
        );
    }
}

#[test]
fn a_key_held_as_focus_goes_is_released_once_on_that_frame() {
    const ALT: (u8, u32) = (0xA4, 0x38);
    for at_rest in [19, 21] {
        let mut reader = reader();
        let mut input = Input::default();
        step(&mut reader, &mut input, &[keyboard(10, &[ALT])], Some((1, true)), 10);
        assert!(input.key_down(Key::ALT));
        let frame = reader.read(&[keyboard(at_rest, &[])], &[], &window(Some((20, false))));
        let mut released = Vec::new();
        for events in input.steps(&frame.events) {
            input.begin(0.03, events);
            released.extend(input.keys_released().iter().copied());
        }
        assert_eq!(released, [Key::ALT], "with GameInput's reading at rest at {at_rest}");
        assert!(!input.key_down(Key::ALT), "with GameInput's reading at rest at {at_rest}");
        step(&mut reader, &mut input, &[], None, 40);
        assert_eq!(input.keys_released(), [], "with GameInput's reading at rest at {at_rest}");
    }
}

// As focus comes, GameInput reports a gamepad's buttons held too, unlike keys
// and mice's buttons, and may time that reading before the focus change or
// after it.
#[test]
fn a_gamepad_button_held_as_focus_comes_counts_once_let_go_of() {
    for as_focus_comes in [39, 45] {
        let mut reader = focused();
        let mut input = Input::default();
        step(&mut reader, &mut input, &[], None, 5);
        // GameInput's reading at rest, then its reading with A held as focus
        // comes back.
        step(&mut reader, &mut input, &[gamepad(19, GameInputGamepadNone)], Some((20, false)), 20);
        step(&mut reader, &mut input, &[gamepad(as_focus_comes, GameInputGamepadA)], Some((40, true)), 48);
        let context = format!("with GameInput's reading as focus comes at {as_focus_comes}");
        assert!(!input.gamepad.buttons.contains(GamepadButtons::A) && !input.gamepad_pressed(GamepadButtons::A), "{context}");
        step(&mut reader, &mut input, &[gamepad(50, GameInputGamepadNone)], None, 50);
        assert!(!input.gamepad_released(GamepadButtons::A), "{context}");
        step(&mut reader, &mut input, &[gamepad(60, GameInputGamepadA)], None, 60);
        assert!(input.gamepad_pressed(GamepadButtons::A), "{context}");
    }
}

#[test]
fn a_gamepad_reading_as_focus_comes_counts_as_without_it_even_when_it_comes_late() {
    for as_focus_comes in [39, 45] {
        let mut reader = focused();
        let mut input = Input::default();
        step(&mut reader, &mut input, &[gamepad(19, GameInputGamepadNone)], Some((20, false)), 20);
        step(&mut reader, &mut input, &[], Some((40, true)), 40);
        step(&mut reader, &mut input, &[gamepad(as_focus_comes, GameInputGamepadA)], None, 48);
        let context = format!("with GameInput's reading as focus comes at {as_focus_comes}");
        assert!(!input.gamepad.buttons.contains(GamepadButtons::A) && !input.gamepad_pressed(GamepadButtons::A), "{context}");
        step(&mut reader, &mut input, &[gamepad(50, GameInputGamepadNone)], None, 50);
        assert!(!input.gamepad_released(GamepadButtons::A), "{context}");
        step(&mut reader, &mut input, &[gamepad(60, GameInputGamepadA)], None, 60);
        assert!(input.gamepad_pressed(GamepadButtons::A), "{context}");
    }
}

#[test]
fn a_gamepad_s_reading_as_focus_comes_keeps_a_button_that_another_holds_with_focus() {
    const OTHER: usize = 4;
    let mut reader = focused();
    let mut input = Input::default();
    step(&mut reader, &mut input, &[gamepad(5, GameInputGamepadNone), gamepad_of(OTHER, 6, GameInputGamepadNone)], None, 10);
    step(&mut reader, &mut input, &[], Some((20, false)), 20);
    // The first gamepad's reading as focus comes, A pressed on it, then the
    // other's reading as focus comes, with A held.
    let readings = [gamepad(39, GameInputGamepadNone), gamepad(42, GameInputGamepadA), gamepad_of(OTHER, 45, GameInputGamepadA)];
    step(&mut reader, &mut input, &readings, Some((40, true)), 48);
    assert!(input.gamepad_pressed(GamepadButtons::A) && input.gamepad.buttons.contains(GamepadButtons::A));
    step(&mut reader, &mut input, &[gamepad(50, GameInputGamepadNone)], None, 50);
    assert!(input.gamepad.buttons.contains(GamepadButtons::A) && !input.gamepad_released(GamepadButtons::A));
    step(&mut reader, &mut input, &[gamepad_of(OTHER, 60, GameInputGamepadNone)], None, 60);
    assert!(input.gamepad_released(GamepadButtons::A));
}

// GameInput reports the click's press from before focus, or not at all.
#[test]
fn the_click_that_gives_the_window_focus_does_only_that() {
    let mut released = reader();
    let frame = released.read(
        &[mouse(10, GameInputMouseLeftButton, 0), mouse(30, GameInputMouseNone, 0)],
        &[],
        &window(Some((20, true))),
    );
    assert!(!frame.events.iter().any(|event| matches!(event, Event::ButtonPressed(_) | Event::ButtonReleased(_))));

    let mut held = reader();
    let frame = held.read(
        &[mouse_at(10, GameInputMouseLeftButton, 0, 0), mouse_at(30, GameInputMouseLeftButton, 10, 0), mouse_at(40, GameInputMouseLeftButton, 25, 5)],
        &[],
        &window(Some((20, true))),
    );
    assert_eq!(mouse_events(&frame.events), [Event::MouseMoved { x: 10.0, y: 0.0 }, Event::MouseMoved { x: 15.0, y: 5.0 }]);
    let frame = held.read(&[mouse_at(50, GameInputMouseNone, 25, 5)], &[], &window(None));
    assert_eq!(mouse_events(&frame.events), []);
    let frame = held.read(&[mouse_at(60, GameInputMouseLeftButton, 25, 5)], &[], &window(None));
    assert_eq!(mouse_events(&frame.events), [Event::ButtonPressed(MouseButton::Left)]);
}

#[test]
fn ctrl_shift_alt_f12_is_the_platform_s() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT]), keyboard(20, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F12])], &[], &window(None));
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT)]);
    assert!(frame.quit);
}

#[test]
fn ctrl_shift_alt_f12_in_one_reading_quits() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F12])], &[], &window(None));
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT)]);
    assert!(frame.quit);
}

#[test]
fn f12_otherwise_is_a_key() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[F12]), keyboard(20, &[]), keyboard(30, &[F1]), keyboard(40, &[])], &[], &window(None));
    assert_eq!(
        keys(&frame.events),
        [Event::KeyPressed(Key::F12), Event::KeyReleased(Key::F12), Event::KeyPressed(Key::F1), Event::KeyReleased(Key::F1)]
    );
    assert!(!frame.quit);

    let frame = reader.read(&[keyboard(50, &[LEFT_CONTROL, LEFT_ALT]), keyboard(60, &[LEFT_CONTROL, LEFT_ALT, F12]), keyboard(70, &[])], &[], &window(None));
    assert_eq!(
        keys(&frame.events),
        [
            Event::KeyPressed(Key::CONTROL),
            Event::KeyPressed(Key::ALT),
            Event::KeyPressed(Key::F12),
            Event::KeyReleased(Key::F12),
            Event::KeyReleased(Key::CONTROL),
            Event::KeyReleased(Key::ALT),
        ]
    );
    assert!(!frame.quit);

    let frame = reader.read(&[keyboard(80, &[F12]), keyboard(90, &[F12, LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT])], &[], &window(None));
    assert_eq!(
        keys(&frame.events),
        [Event::KeyPressed(Key::F12), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT)]
    );
    assert!(!frame.quit);
}

#[test]
fn ctrl_shift_alt_f12_without_focus_does_nothing() {
    let mut unfocused = reader();
    let frame = unfocused.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F12])], &[], &window(None));
    assert!(!frame.quit);

    let mut focusing = reader();
    let frame = focusing.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT]), keyboard(30, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F12])], &[], &window(Some((20, true))));
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::F12)]);
    assert!(!frame.quit);
}

#[test]
fn ctrl_shift_alt_f11_is_the_platform_s() {
    let mut reader = focused();
    let frame = reader.read(
        &[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT]), keyboard(20, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11]), keyboard(30, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT])],
        &[],
        &window(None),
    );
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT)]);
    assert_eq!((frame.cursor_mode, frame.quit), (CursorMode::Windows, false));
    let frame = reader.read(&[keyboard(40, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11])], &[], &following(None, &[]));
    assert_eq!(keys(&frame.events), []);
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);
    let frame = reader.read(&[keyboard(50, &[])], &[], &window(None));
    assert_eq!(keys(&frame.events), [Event::KeyReleased(Key::SHIFT), Event::KeyReleased(Key::CONTROL), Event::KeyReleased(Key::ALT)]);
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);

    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11])], &[], &window(None));
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT)]);
    assert_eq!(frame.cursor_mode, CursorMode::Windows);
}

#[test]
fn f11_otherwise_is_a_key() {
    let mut focused = focused();
    let frame = focused.read(&[keyboard(10, &[F11]), keyboard(20, &[]), keyboard(30, &[LEFT_CONTROL, LEFT_ALT]), keyboard(40, &[LEFT_CONTROL, LEFT_ALT, F11])], &[], &window(None));
    assert_eq!(
        keys(&frame.events),
        [Event::KeyPressed(Key::F11), Event::KeyReleased(Key::F11), Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::ALT), Event::KeyPressed(Key::F11)]
    );
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);
    let frame = focused.read(&[keyboard(50, &[]), keyboard(60, &[F11]), keyboard(70, &[F11, LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT])], &[], &following(None, &[]));
    assert_eq!(frame.cursor_mode, CursorMode::Windows);

    let mut unfocused = reader();
    let frame = unfocused.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11])], &[], &window(None));
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);
    let mut focusing = reader();
    let frame = focusing.read(&[keyboard(10, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT]), keyboard(30, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11])], &[], &window(Some((20, true))));
    assert_eq!(keys(&frame.events), [Event::KeyPressed(Key::F11)]);
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);
}

#[test]
fn in_windows_mode_windows_cursor_moves_the_pointer_and_the_mice_s_motion_doesn_t() {
    let (first, second, third) = (Point::new(300.0, 400.0), Point::new(310.0, 404.0), Point::new(330.0, 410.0));
    let mut reader = focused();
    reader.read(&[mouse_at(5, GameInputMouseNone, 0, 0)], &[], &following(None, &[]));
    let frame = reader.read(
        &[mouse_at(10, GameInputMouseNone, 10, 0), mouse_at(20, GameInputMouseLeftButton, 20, 0), mouse_with(30, 30, 0, 120), mouse_with(40, 40, 0, 120)],
        &[],
        &following(None, &[(15, first), (20, second), (35, third)]),
    );
    assert_eq!(
        mouse_events(&frame.events),
        [
            Event::PointerMoved(first),
            Event::PointerMoved(second),
            Event::ButtonPressed(MouseButton::Left),
            Event::ButtonReleased(MouseButton::Left),
            Event::Wheel(Point::new(0.0, 1.0)),
            Event::PointerMoved(third),
        ]
    );
    assert_eq!(frame.cursor_mode, CursorMode::Windows);
    let mut input = Input::default();
    input.resize(gui_1::Size::new(2560.0, 1440.0));
    let mut presses = Vec::new();
    for step in input.steps(&frame.events) {
        input.begin(0.0, step);
        if input.button_pressed(MouseButton::Left) {
            presses.push(input.pointer);
        }
    }
    assert_eq!((presses, input.pointer), (vec![Some(second)], Some(third)));
}

#[test]
fn ctrl_shift_alt_f11_switches_from_its_point_in_the_stream_on() {
    let (first, second) = (Point::new(300.0, 400.0), Point::new(320.0, 400.0));
    let mut reader = focused();
    reader.read(&[mouse_at(5, GameInputMouseNone, 0, 0)], &[], &window(None));
    let frame = reader.read(
        &[mouse_at(10, GameInputMouseNone, 10, 0), keyboard(20, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11]), mouse_at(30, GameInputMouseNone, 20, 0)],
        &[],
        &window(None),
    );
    assert_eq!(motions(&frame.events), [(10.0, 0.0)]);
    assert_eq!(frame.cursor_mode, CursorMode::Windows);
    let frame = reader.read(
        &[
            keyboard(40, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT]),
            mouse_at(45, GameInputMouseNone, 30, 0),
            keyboard(60, &[LEFT_CONTROL, LEFT_SHIFT, LEFT_ALT, F11]),
            mouse_at(70, GameInputMouseNone, 40, 0),
        ],
        &[],
        &following(None, &[(50, first), (65, second)]),
    );
    assert_eq!(mouse_events(&frame.events), [Event::PointerMoved(first), Event::MouseMoved { x: 10.0, y: 0.0 }]);
    assert_eq!(frame.cursor_mode, CursorMode::GameInput);
}

#[test]
fn windows_cursor_moves_the_pointer_only_while_the_mice_s_input_reaches_the_interface() {
    let (placed, first, second) = (Point::new(100.0, 100.0), Point::new(300.0, 400.0), Point::new(320.0, 400.0));
    let mut focusing = reader();
    let frame = focusing.read(&[], &[], &WindowState { pointer_placed: Some(placed), ..following(Some((20, true)), &[(10, first), (20, second)]) });
    assert_eq!(mouse_events(&frame.events), [Event::PointerPlaced(placed), Event::PointerMoved(second)]);

    let mut held = reader();
    held.read(&[], &[], &WindowState { keeps_cursor: false, ..following(Some((1, true)), &[]) });
    let frame = held.read(&[], &[], &WindowState { keeps_cursor: false, ..following(None, &[(10, first)]) });
    assert_eq!(mouse_events(&frame.events), []);
    let frame = held.read(&[], &[], &WindowState { pointer_placed: Some(placed), ..following(None, &[(20, second)]) });
    assert_eq!(mouse_events(&frame.events), [Event::PointerPlaced(placed), Event::PointerMoved(second)]);
    let frame = held.read(&[], &[], &following(Some((30, false)), &[(25, first), (35, second)]));
    assert_eq!(mouse_events(&frame.events), [Event::PointerMoved(first)]);
}

// The window does this as its client area leaves the screens.
#[test]
fn letting_the_cursor_go_with_focus_stops_the_mice_s_input_and_lets_go_of_their_buttons() {
    let mut reader = focused();
    reader.read(&[mouse_at(5, GameInputMouseNone, 0, 0)], &[], &window(None));
    let frame = reader.read(&[mouse_at(10, GameInputMouseLeftButton, 0, 0)], &[], &window(None));
    assert_eq!(mouse_events(&frame.events), [Event::ButtonPressed(MouseButton::Left)]);
    let frame = reader.read(
        &[mouse_at(20, GameInputMouseLeftButton, 10, 0), mouse_at(30, GameInputMouseRightButton, 20, 0), mouse(40, GameInputMouseRightButton, 120)],
        &[],
        &letting_go(None),
    );
    assert_eq!(mouse_events(&frame.events), [Event::ButtonReleased(MouseButton::Left)]);
    let frame = reader.read(&[mouse_at(50, GameInputMouseNone, 20, 0), mouse_at(60, GameInputMouseLeftButton, 20, 0)], &[], &window(None));
    assert_eq!(buttons(&frame.events), [Event::ButtonPressed(MouseButton::Left)]);
}

#[test]
fn the_pointer_is_placed_where_the_cursor_was_as_focus_comes() {
    let at = Point::new(300.0, 400.0);
    let mut reader = reader();
    let frame = reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0), keyboard(15, &[A]), mouse_at(30, GameInputMouseNone, 10, 0)], &[], &placing(Some((20, true)), at));
    let mice_and_keys: Vec<Event> = frame.events.iter().filter(|event| !matches!(event, Event::Gamepad(_))).cloned().collect();
    assert_eq!(mice_and_keys, [Event::PointerPlaced(at), Event::MouseMoved { x: 10.0, y: 0.0 }]);
    let frame = reader.read(&[mouse_at(40, GameInputMouseNone, 15, 0)], &[], &window(None));
    assert_eq!(mouse_events(&frame.events), [Event::MouseMoved { x: 5.0, y: 0.0 }]);
}

// A click that was going on elsewhere puts off keeping the cursor.
#[test]
fn the_pointer_is_placed_as_the_window_starts_to_keep_the_cursor_after_focus() {
    let at = Point::new(50.0, 60.0);
    let mut reader = reader();
    reader.read(&[], &[], &letting_go(Some((1, true))));
    let frame = reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0), mouse_at(20, GameInputMouseNone, 30, 0)], &[], &letting_go(None));
    assert_eq!(mouse_events(&frame.events), []);
    let frame = reader.read(&[mouse_at(30, GameInputMouseNone, 35, 0)], &[], &placing(None, at));
    assert_eq!(mouse_events(&frame.events), [Event::PointerPlaced(at), Event::MouseMoved { x: 5.0, y: 0.0 }]);
}

#[test]
fn the_pointer_is_placed_only_as_the_mice_s_input_starts() {
    let at = Point::new(50.0, 60.0);
    let mut reader = reader();
    let frame = reader.read(&[], &[], &WindowState { keeps_cursor: false, ..placing(None, at) });
    assert_eq!(mouse_events(&frame.events), []);
    let frame = reader.read(&[], &[], &WindowState { keeps_cursor: false, ..placing(Some((10, true)), at) });
    assert_eq!(mouse_events(&frame.events), []);
}

#[test]
fn the_mice_reach_the_interface_only_while_the_window_keeps_the_cursor() {
    let mut reader = reader();
    reader.read(&[], &[], &letting_go(Some((1, true))));
    let frame = reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0), mouse_at(20, GameInputMouseNone, 30, 0), keyboard(30, &[A])], &[], &letting_go(None));
    assert_eq!(mouse_events(&frame.events), Vec::new());
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A)]);
    let frame = reader.read(&[mouse_at(40, GameInputMouseLeftButton, 30, 0)], &[], &window(None));
    assert_eq!(buttons(&frame.events), [Event::ButtonPressed(MouseButton::Left)]);
    let frame = reader.read(&[], &[], &letting_go(None));
    assert_eq!(buttons(&frame.events), [Event::ButtonReleased(MouseButton::Left)]);
}

// The window let the cursor go before the frame's readings were read.
#[test]
fn a_frame_that_loses_focus_keeps_what_came_before_in_order() {
    let mut reader = focused();
    reader.read(&[mouse_at(5, GameInputMouseNone, 0, 0), mouse_at(6, GameInputMouseLeftButton, 0, 0)], &[], &window(None));
    let frame = reader.read(
        &[keyboard(10, &[A]), mouse_at(12, GameInputMouseLeftButton | GameInputMouseRightButton, 10, 0)],
        &[],
        &window(Some((20, false))),
    );
    let kept: Vec<Event> = frame.events.iter().filter(|event| !matches!(event, Event::Gamepad(_))).cloned().collect();
    assert_eq!(
        kept,
        [
            Event::KeyPressed(Key::A),
            Event::MouseMoved { x: 10.0, y: 0.0 },
            Event::ButtonPressed(MouseButton::Right),
            Event::ButtonReleased(MouseButton::Left),
            Event::ButtonReleased(MouseButton::Right),
            Event::KeyReleased(Key::A),
        ]
    );
}

#[test]
fn ctrl_shift_alt_f12_quits_after_what_came_before_it_and_nothing_after_it() {
    const S: (u8, u32) = (0x53, 0x1F);
    let mut reader = focused();
    let frame = reader.read(
        &[
            keyboard(10, &[LEFT_CONTROL]),
            keyboard(20, &[LEFT_CONTROL, S]),
            keyboard(30, &[LEFT_CONTROL, S, LEFT_SHIFT, LEFT_ALT, F12]),
            keyboard(40, &[A]),
        ],
        &[],
        &window(None),
    );
    assert!(frame.quit);
    assert_eq!(
        keys(&frame.events),
        [Event::KeyPressed(Key::CONTROL), Event::KeyPressed(Key::S), Event::KeyPressed(Key::SHIFT), Event::KeyPressed(Key::ALT)]
    );
}

#[test]
fn the_mice_s_stopped_input_doesn_t_start_the_input_latency() {
    let mut reader = reader();
    reader.read(&[], &[], &letting_go(Some((1, true))));
    let frame = reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0), mouse_at(20, GameInputMouseNone, 30, 0)], &[], &letting_go(None));
    assert_eq!(frame.input_times, Vec::<i64>::new());
    let frame = reader.read(&[mouse_at(30, GameInputMouseNone, 40, 0), keyboard(40, &[A])], &[], &letting_go(None));
    assert_eq!(frame.input_times, [40]);
    let frame = reader.read(&[mouse_at(50, GameInputMouseNone, 50, 0)], &[], &window(None));
    assert_eq!(frame.input_times, [50]);
}

// In counts.
fn motions(events: &[Event]) -> Vec<(f64, f64)> {
    events.iter().filter_map(|event| if let Event::MouseMoved { x, y } = event { Some((*x, *y)) } else { None }).collect()
}

// A mouse's first reading has no motion, as its position adds up from wherever
// GameInput started it.
#[test]
fn the_reader_gives_each_mouse_s_motion_in_counts() {
    let mut reader = focused();
    let frame = reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0)], &[], &window(None));
    assert_eq!(motions(&frame.events), []);
    let frame = reader.read(&[mouse_at(20, GameInputMouseNone, 2, -1), mouse_at(21, GameInputMouseNone, 42, -1)], &[], &window(None));
    assert_eq!(motions(&frame.events), [(2.0, -1.0), (40.0, 0.0)]);
}

// GameInput's reading at rest as focus goes has totals of 0, and its totals go
// on adding up without focus.
#[test]
fn a_mouse_starts_over_across_focus_changes() {
    let mut reader = focused();
    reader.read(&[mouse_with(10, 200, 150, 240)], &[], &window(None));
    let at_rest = (19, Reading {
        device: Some(MOUSE),
        kinds: GameInputKindMouse,
        ..Default::default()
    });
    let frame = reader.read(&[at_rest], &[], &window(Some((20, false))));
    assert!(!frame.events.iter().any(|event| matches!(event, Event::MouseMoved { .. } | Event::Wheel(_))), "{:?}", frame.events);
    let frame = reader.read(&[mouse_with(50, 130, 150, 360)], &[], &window(Some((40, true))));
    assert!(!frame.events.iter().any(|event| matches!(event, Event::MouseMoved { .. } | Event::Wheel(_))), "{:?}", frame.events);
    let frame = reader.read(&[mouse_with(60, 137, 157, 240)], &[], &window(None));
    assert_eq!(motions(&frame.events), [(7.0, 7.0)]);
    assert!(frame.events.contains(&Event::Wheel(Point::new(0.0, -1.0))), "{:?}", frame.events);
}

// GameInput's totals still have what moved in another program.
#[test]
fn a_mouse_starts_over_as_focus_goes_without_its_reading_at_rest() {
    let mut reader = focused();
    reader.read(&[mouse_with(10, 200, 150, 240)], &[], &window(None));
    reader.read(&[], &[], &window(Some((20, false))));
    let frame = reader.read(&[mouse_with(50, 230, 150, 360)], &[], &window(Some((40, true))));
    assert!(!frame.events.iter().any(|event| matches!(event, Event::MouseMoved { .. } | Event::Wheel(_))), "{:?}", frame.events);
}

// Like a pen's.
#[test]
fn a_reading_with_only_absolute_positions_moves_nothing() {
    let mut reader = focused();
    reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0)], &[], &window(None));
    let (time, mut absolute) = mouse_at(20, GameInputMouseNone, 500, 500);
    absolute.mouse.positions = GameInputMouseAbsolutePosition;
    let frame = reader.read(&[(time, absolute), mouse_at(30, GameInputMouseNone, 510, 500)], &[], &window(None));
    assert_eq!(motions(&frame.events), []);
    let frame = reader.read(&[mouse_at(40, GameInputMouseNone, 520, 500)], &[], &window(None));
    assert_eq!(motions(&frame.events), [(10.0, 0.0)]);
}

#[test]
fn the_mouse_moves_in_the_stream_s_order() {
    let mut reader = focused();
    let frame = reader.read(
        &[
            mouse_at(10, GameInputMouseNone, 5000, 7000),
            mouse_at(11, GameInputMouseLeftButton, 5010, 6995),
            mouse_at(12, GameInputMouseLeftButton, 5030, 6995),
            mouse_at(13, GameInputMouseNone, 5030, 6995),
        ],
        &[],
        &window(None),
    );
    assert_eq!(
        mouse_events(&frame.events),
        vec![
            Event::MouseMoved { x: 10.0, y: -5.0 },
            Event::ButtonPressed(MouseButton::Left),
            Event::MouseMoved { x: 20.0, y: 0.0 },
            Event::ButtonReleased(MouseButton::Left),
        ]
    );
}

#[test]
fn a_key_comes_after_the_motion_before_it() {
    let mut reader = focused();
    let frame = reader.read(
        &[
            mouse_at(10, GameInputMouseNone, 0, 0),
            mouse_at(11, GameInputMouseNone, 10, 0),
            keyboard(12, &[A]),
            mouse_at(13, GameInputMouseNone, 20, 0),
        ],
        &[],
        &window(None),
    );
    let kinds: Vec<&str> = frame
        .events
        .iter()
        .filter_map(|event| match event {
            Event::MouseMoved { .. } => Some("Moved"),
            Event::KeyPressed(_) => Some("Key"),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["Moved", "Key", "Moved"]);
}

#[test]
fn each_mouse_gives_its_own_motion() {
    let mut reader = focused();
    let other = |time: i64, x: i64, y: i64| {
        let (time, mut reading) = mouse_at(time, GameInputMouseNone, x, y);
        reading.device = Some(MOUSE + 10);
        (time, reading)
    };
    reader.read(&[mouse_at(10, GameInputMouseNone, 0, 0), other(11, 900, 900)], &[], &window(None));
    let frame = reader.read(&[mouse_at(20, GameInputMouseNone, 10, 0), other(21, 900, 920)], &[], &window(None));
    assert_eq!(motions(&frame.events), [(10.0, 0.0), (0.0, 20.0)]);
}

#[test]
fn the_motion_goes_around_an_i64_s_ends() {
    let mut reader = focused();
    reader.read(&[mouse_at(10, GameInputMouseNone, i64::MAX - 1, i64::MIN + 1)], &[], &window(None));
    let frame = reader.read(&[mouse_at(20, GameInputMouseNone, i64::MIN + 1, i64::MAX - 1)], &[], &window(None));
    assert_eq!(motions(&frame.events), [(3.0, -3.0)]);
}

#[test]
fn the_wheel_turns_in_notches_of_120() {
    let mut reader = focused();
    reader.read(&[mouse(10, GameInputMouseNone, 0)], &[], &window(None));
    let frame = reader.read(&[mouse(20, GameInputMouseNone, 240)], &[], &window(None));
    assert!(frame.events.contains(&Event::Wheel(Point::new(0.0, 2.0))));
}

#[test]
fn a_frame_s_input_times_are_all_its_readings_in_the_stream_s_order() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[A]), mouse(30, GameInputMouseNone, 0), keyboard(20, &[])], &[], &window(None));
    assert_eq!(frame.input_times, [10, 30, 20]);
    let frame = reader.read(&[], &[], &window(None));
    assert_eq!(frame.input_times, Vec::<i64>::new());
}

// It's from before GameInput's history, so its latency would be as long as the
// program had run.
#[test]
fn a_device_s_state_as_the_walk_first_found_it_starts_no_input_latency() {
    let mut reader = focused();
    let (time, mut state) = keyboard(10, &[A]);
    state.state = true;
    let frame = reader.read(&[(time, state), keyboard(20, &[])], &[], &window(None));
    assert_eq!(frame.input_times, [20]);
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A), Event::KeyReleased(Key::A)]);
}

#[test]
fn the_gamepad_counts_as_input_only_for_a_program_that_reads_it() {
    let mut reader = InputReader::new(false);
    reader.read(&[], &[], &window(Some((1, true))));
    let frame = reader.read(&[gamepad(10, GameInputGamepadA)], &[], &window(None));
    assert_eq!(frame.input_times, Vec::<i64>::new());
    assert!(!frame.events.iter().any(|event| matches!(event, Event::Gamepad(_))));
    let mut reader = focused();
    let frame = reader.read(&[gamepad(10, GameInputGamepadA)], &[], &window(None));
    assert_eq!(frame.input_times, [10]);
}

#[test]
fn the_gamepad_is_its_newest_reading_until_it_disconnects() {
    let mut reader = focused();
    let frame = reader.read(&[gamepad(10, GameInputGamepadA), gamepad(20, GameInputGamepadB)], &[], &window(None));
    let Some(Event::Gamepad(state)) = frame.events.iter().rev().find(|event| matches!(event, Event::Gamepad(_))) else {
        panic!("no gamepad");
    };
    assert!(state.connected);
    assert_eq!(state.buttons.names(), vec!["B"]);
    let frame = reader.read(&[], &[GAMEPAD], &window(None));
    assert_eq!(frame.events.last(), Some(&Event::Gamepad(Default::default())));
}

#[test]
fn keys_and_buttons_held_on_a_device_that_is_unplugged_are_let_go_of() {
    let mut reader = focused();
    reader.read(&[keyboard(10, &[A]), mouse(11, GameInputMouseLeftButton, 0)], &[], &window(None));
    let frame = reader.read(&[], &[KEYBOARD, MOUSE], &window(None));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::A)]);
    assert!(frame.events.contains(&Event::ButtonReleased(MouseButton::Left)));
    let frame = reader.read(&[keyboard(30, &[A])], &[], &window(None));
    assert!(frame.events.contains(&Event::KeyPressed(Key::A)));
}

// GameInput's stream, made up: it keeps the newest `kept` readings, as
// GameInput's history does, and each device's newest reading however old.
struct Stream {
    readings: Vec<(u8, u32)>,
    kept: usize,
}

impl Stream {
    fn kept(&self, index: usize) -> bool {
        index + self.kept >= self.readings.len()
    }
}

impl gui_1::Stream for Stream {
    type Reading = usize;
    type Device = u8;

    fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
        (0..self.readings.len())
            .rev()
            .find(|index| device.is_none_or(|device| self.readings[*index].0 == *device))
            .ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
        if !self.kept(*after) {
            return Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD);
        }
        (*after + 1..self.readings.len())
            .find(|index| device.is_none_or(|device| self.readings[*index].0 == *device))
            .ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
        if !self.kept(*before) {
            return Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD);
        }
        before.checked_sub(1).filter(|index| self.kept(*index)).ok_or(GAMEINPUT_E_READING_NOT_FOUND)
    }

    fn device(&self, reading: &usize) -> Option<u8> {
        Some(self.readings[*reading].0)
    }
}

// Each reading's device and value, and whether the walk lost its place.
fn walk(walker: &mut gui_1::Walker<Stream>, stream: &Stream, devices: &[u8]) -> (Vec<(u8, u32)>, bool) {
    let walked = walker.walk(stream, devices);
    (walked.readings.iter().map(|index| stream.readings[*index]).collect(), walked.restarted)
}

const PAD: u8 = 1;
const KEYS: u8 = 2;
const MICE: u8 = 3;

#[test]
fn a_frame_hands_out_every_reading_after_the_last_once_in_the_stream_s_order() {
    let mut stream = Stream { readings: vec![(PAD, 5)], kept: 100 };
    let mut walker = gui_1::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 5)], false));
    // Readings whose times go back, and two the same.
    stream.readings.extend([(KEYS, 30), (PAD, 20), (PAD, 20), (KEYS, 40)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 30), (PAD, 20), (PAD, 20), (KEYS, 40)], false));
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![], false));
}

// The mice's newest reading left the history.
#[test]
fn the_first_walk_hands_out_the_history() {
    let stream = Stream {
        readings: vec![(MICE, 1), (KEYS, 2), (PAD, 3), (KEYS, 4), (PAD, 5)],
        kept: 4,
    };
    let mut walker = gui_1::Walker::default();
    assert_eq!(
        walk(&mut walker, &stream, &[PAD, KEYS, MICE]),
        (vec![(MICE, 1), (KEYS, 2), (PAD, 3), (KEYS, 4), (PAD, 5)], false)
    );
}

// A key let go of in the readings that left the history mustn't stay held.
#[test]
fn a_frame_that_loses_its_place_starts_over_from_the_history_s_start() {
    let mut stream = Stream { readings: vec![(KEYS, 1)], kept: 3 };
    let mut walker = gui_1::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 1)], false));
    // The key let go of, then enough of the gamepad's readings to push it out.
    stream.readings.extend([(KEYS, 0), (PAD, 10), (PAD, 11), (PAD, 12), (PAD, 13), (PAD, 14)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 0), (PAD, 12), (PAD, 13), (PAD, 14)], true));
    stream.readings.push((PAD, 15));
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 15)], false));
    // The keyboard's newest reading went out already.
    stream.readings.extend([(PAD, 16), (PAD, 17), (PAD, 18), (PAD, 19)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 17), (PAD, 18), (PAD, 19)], true));
}

// Of a device that the walk knew, the reading came since the last walk, so it's
// input.
#[test]
fn readings_from_before_the_history_are_states_only_of_devices_found_anew() {
    let stream = Stream {
        readings: vec![(MICE, 1), (KEYS, 2), (PAD, 3), (KEYS, 4), (PAD, 5)],
        kept: 4,
    };
    let mut walker = gui_1::Walker::default();
    let walked = walker.walk(&stream, &[PAD, KEYS, MICE]);
    assert_eq!((walked.readings, walked.states), (vec![0, 1, 2, 3, 4], vec![0]));

    let mut stream = Stream { readings: vec![(KEYS, 1)], kept: 3 };
    let mut walker = gui_1::Walker::default();
    assert_eq!(walker.walk(&stream, &[PAD, KEYS]).states, Vec::<usize>::new());
    stream.readings.extend([(KEYS, 0), (PAD, 10), (PAD, 11), (PAD, 12), (PAD, 13), (PAD, 14)]);
    let walked = walker.walk(&stream, &[PAD, KEYS]);
    assert_eq!((walked.readings, walked.states, walked.restarted), (vec![1, 4, 5, 6], vec![], true));
}

#[test]
fn a_tap_still_in_the_history_counts_after_losing_the_place() {
    let mut stream = Stream { readings: vec![(KEYS, 1)], kept: 4 };
    let mut walker = gui_1::Walker::default();
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(KEYS, 1)], false));
    stream.readings.extend([(PAD, 10), (KEYS, 2), (KEYS, 3), (PAD, 11)]);
    assert_eq!(walk(&mut walker, &stream, &[PAD, KEYS]), (vec![(PAD, 10), (KEYS, 2), (KEYS, 3), (PAD, 11)], true));
}

// Until the process has its first reading, GetNextReading and
// GetPreviousReading fail from GameInput's newest reading, which isn't in the
// history.
#[test]
fn the_walk_starts_from_the_state_at_rest_that_gameinput_gives_before_any_reading() {
    struct Starting(Stream);
    const AT_REST: usize = 1000;
    impl gui_1::Stream for Starting {
        type Reading = usize;
        type Device = u8;
        fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            self.0.current(device).or(Ok(AT_REST + device.copied().unwrap_or(MICE) as usize))
        }
        fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            if *after >= AT_REST { Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD) } else { self.0.next(after, device) }
        }
        fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
            if *before >= AT_REST { Err(GAMEINPUT_E_REFERENCE_READING_TOO_OLD) } else { self.0.previous(before) }
        }
        fn device(&self, reading: &usize) -> Option<u8> {
            if *reading >= AT_REST { Some((*reading - AT_REST) as u8) } else { self.0.device(reading) }
        }
    }
    let mut stream = Starting(Stream { readings: Vec::new(), kept: 100 });
    let mut walker = gui_1::Walker::default();
    let walked = walker.walk(&stream, &[KEYS, MICE]);
    assert_eq!((walked.readings, walked.states), (vec![AT_REST + MICE as usize], vec![AT_REST + MICE as usize]));
    assert_eq!(walker.walk(&stream, &[KEYS, MICE]).readings, Vec::<usize>::new());
    stream.0.readings.extend([(KEYS, 1), (KEYS, 0), (MICE, 5)]);
    let walked = walker.walk(&stream, &[KEYS, MICE]);
    assert_eq!((walked.readings, walked.states), (vec![0, 1, 2], vec![]));
    stream.0.readings.push((KEYS, 7));
    let walked = walker.walk(&stream, &[KEYS, MICE]);
    assert_eq!((walked.readings, walked.restarted), (vec![3], false));
}

#[test]
fn a_restart_in_the_history_hands_out_only_what_came_after_the_last_reading() {
    // GetNextReading may fail for other reasons than age.
    struct Failing(Stream);
    impl gui_1::Stream for Failing {
        type Reading = usize;
        type Device = u8;
        fn current(&self, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            self.0.current(device)
        }
        fn next(&self, after: &usize, device: Option<&u8>) -> Result<usize, windows_core::HRESULT> {
            if device.is_none() { Err(GAMEINPUT_E_DEVICE_DISCONNECTED) } else { self.0.next(after, device) }
        }
        fn previous(&self, before: &usize) -> Result<usize, windows_core::HRESULT> {
            self.0.previous(before)
        }
        fn device(&self, reading: &usize) -> Option<u8> {
            self.0.device(reading)
        }
    }
    let mut stream = Failing(Stream { readings: vec![(KEYS, 1), (PAD, 2)], kept: 100 });
    let mut walker = gui_1::Walker::default();
    let walked = walker.walk(&stream, &[PAD, KEYS]);
    assert_eq!(walked.readings, [0, 1]);
    stream.0.readings.extend([(PAD, 3), (KEYS, 4), (PAD, 5)]);
    let walked = walker.walk(&stream, &[PAD, KEYS]);
    assert_eq!((walked.readings, walked.restarted), (vec![2, 3, 4], true));
    let empty = Stream { readings: Vec::new(), kept: 100 };
    let mut walker = gui_1::Walker::default();
    assert_eq!(walk(&mut walker, &empty, &[PAD]), (vec![], false));
}

// Two devices' readings may have times out of order.
#[test]
fn a_frame_s_events_are_in_the_stream_s_order_not_its_times() {
    let mut reader = focused();
    let frame = reader.read(&[keyboard(30, &[A]), mouse(20, GameInputMouseLeftButton, 0)], &[], &window(None));
    let key = frame.events.iter().position(|event| *event == Event::KeyPressed(Key::A));
    let button = frame.events.iter().position(|event| *event == Event::ButtonPressed(MouseButton::Left));
    assert!(key.is_some() && button.is_some() && key < button, "{:?}", frame.events);
}

#[test]
fn a_focus_change_goes_before_the_first_later_reading() {
    const B: (u8, u32) = (0x42, 0x30);
    let mut reader = focused();
    let frame = reader.read(&[keyboard(10, &[A]), keyboard(30, &[A, B])], &[], &window(Some((20, false))));
    assert_eq!(keys(&frame.events), vec![Event::KeyPressed(Key::A), Event::KeyReleased(Key::A)]);
}

#[test]
fn the_gamepad_goes_to_rest_as_focus_goes_and_says_nothing_without_it() {
    let mut reader = focused();
    reader.read(&[gamepad(10, GameInputGamepadA)], &[], &window(None));
    let frame = reader.read(&[], &[], &window(Some((20, false))));
    let gamepads: Vec<&Event> = frame.events.iter().filter(|event| matches!(event, Event::Gamepad(_))).collect();
    let at_rest = gui_1::Gamepad {
        connected: true,
        ..Default::default()
    };
    assert_eq!(gamepads, [&Event::Gamepad(at_rest)]);
    let frame = reader.read(&[gamepad(30, GameInputGamepadB), gamepad(40, GameInputGamepadNone)], &[], &window(None));
    assert!(!frame.events.iter().any(|event| matches!(event, Event::Gamepad(_))), "{:?}", frame.events);
}

// Like a keyboard with a trackball.
#[test]
fn a_reading_with_a_keyboard_and_a_mouse_is_both() {
    let mut reader = focused();
    let (time, mut reading) = keyboard(10, &[A]);
    reading.kinds |= GameInputKindMouse;
    reading.mouse.buttons = GameInputMouseLeftButton;
    let frame = reader.read(&[(time, reading)], &[], &window(None));
    assert_eq!(frame.events.iter().filter(|event| **event == Event::KeyPressed(Key::A)).count(), 1);
    assert_eq!(frame.events.iter().filter(|event| **event == Event::ButtonPressed(MouseButton::Left)).count(), 1);
}

// A gamepad whose sticks have no dead zone reads thousands of times a second.
#[test]
fn a_gamepad_at_rest_never_covers_another_in_use() {
    const OTHER: usize = 4;
    let other = |time: i64, buttons: GameInputGamepadButtons, stick: f32| {
        let (time, mut reading) = gamepad(time, buttons);
        reading.device = Some(OTHER);
        reading.gamepad.leftThumbstickX = stick;
        (time, reading)
    };
    let mut reader = focused();
    let mut readings = vec![gamepad(10, GameInputGamepadA)];
    for time in 11..40 {
        readings.push(other(time, GameInputGamepadNone, 0.01 * (time % 3) as f32));
    }
    let frame = reader.read(&readings, &[], &window(None));
    let states: Vec<_> = frame.events.iter().filter_map(|event| if let Event::Gamepad(state) = event { Some(*state) } else { None }).collect();
    // The press, then the frame's last event.
    assert_eq!(states.iter().map(|state| state.buttons.names()).collect::<Vec<_>>(), [vec!["A"], vec!["A"]]);
    // The stick pushed furthest and the trigger pulled furthest count.
    let mut pushed = other(50, GameInputGamepadB, 0.8);
    pushed.1.gamepad.rightTrigger = 0.5;
    let frame = reader.read(&[gamepad(45, GameInputGamepadA), pushed], &[], &window(None));
    let Some(Event::Gamepad(state)) = frame.events.last() else { panic!("no gamepad") };
    assert_eq!((state.buttons.names(), state.left_stick.x, state.right_trigger), (vec!["A", "B"], 0.8, 0.5));
    let frame = reader.read(&[], &[OTHER], &window(None));
    let Some(Event::Gamepad(state)) = frame.events.last() else { panic!("no gamepad") };
    assert_eq!((state.buttons.names(), state.left_stick.x, state.connected), (vec!["A"], 0.0, true));
    let frame = reader.read(&[], &[GAMEPAD], &window(None));
    assert_eq!(frame.events.last(), Some(&Event::Gamepad(Default::default())));
}

#[test]
fn a_gamepad_press_right_after_focus_comes_is_a_press() {
    for as_focus_comes in [39, 41] {
        let mut reader = focused();
        let mut input = Input::default();
        step(&mut reader, &mut input, &[], None, 5);
        step(&mut reader, &mut input, &[gamepad(19, GameInputGamepadNone)], Some((20, false)), 20);
        let readings = [gamepad(as_focus_comes, GameInputGamepadNone), gamepad(45, GameInputGamepadA)];
        let frame = reader.read(&readings, &[], &window(Some((40, true))));
        let pressed = input.steps(&frame.events).into_iter().filter(|events| {
            input.begin(0.05, events);
            input.gamepad_pressed(GamepadButtons::A)
        });
        assert_eq!(pressed.count(), 1, "with GameInput's reading as focus comes at {as_focus_comes}");
    }
}

// The reading is lost when a frame loses its place in GameInput's stream.
#[test]
fn keys_and_buttons_go_with_focus_without_a_reading_at_rest() {
    let mut reader = focused();
    reader.read(&[keyboard(10, &[A]), mouse(11, GameInputMouseLeftButton, 0)], &[], &window(None));
    let frame = reader.read(&[], &[], &window(Some((20, false))));
    assert_eq!(keys(&frame.events), vec![Event::KeyReleased(Key::A)]);
    assert_eq!(buttons(&frame.events), vec![Event::ButtonReleased(MouseButton::Left)]);
    let frame = reader.read(&[keyboard(50, &[A]), mouse(51, GameInputMouseLeftButton, 0)], &[], &window(Some((40, true))));
    assert!(frame.events.contains(&Event::KeyPressed(Key::A)));
    assert!(frame.events.contains(&Event::ButtonPressed(MouseButton::Left)));
}

#[test]
fn a_gamepad_is_connected_from_when_it_connects() {
    let mut reader = focused();
    reader.gamepad_connected(GAMEPAD);
    let frame = reader.read(&[], &[], &window(None));
    let Some(Event::Gamepad(state)) = frame.events.last() else { panic!("no gamepad") };
    assert!(state.connected);
    let frame = reader.read(&[], &[GAMEPAD], &window(None));
    assert_eq!(frame.events.last(), Some(&Event::Gamepad(Default::default())));
}

#[test]
fn a_device_s_last_connection_in_a_frame_counts() {
    let device = |id: usize, kind: GameInputKind| gui_1::Device {
        id,
        supported_input: kind,
        ..Default::default()
    };
    let events = [
        (GameInputDeviceEventConnected, device(5, GameInputKindGamepad)),
        (GameInputDeviceEventXInputIndexUpdated, device(5, GameInputKindGamepad)),
        (GameInputDeviceEventDisconnected, device(6, GameInputKindGamepad)),
        (GameInputDeviceEventConnected, device(6, GameInputKindGamepad)),
        (GameInputDeviceEventConnected, device(7, GameInputKindGamepad)),
        (GameInputDeviceEventDisconnected, device(7, GameInputKindGamepad)),
        (GameInputDeviceEventConnected, device(8, GameInputKindKeyboard)),
        (GameInputDeviceEventKeyboardLayoutUpdated, device(8, GameInputKindKeyboard)),
    ];
    assert_eq!(
        connections(&events),
        Connections {
            gamepads: vec![5, 6],
            disconnected: vec![7],
        }
    );
}

// A test doesn't have focus, so it may get no readings.

#[test]
fn the_devices_start_read_frames_and_stop() {
    let mut devices = gui_1::Devices::new().unwrap();
    for _ in 0..3 {
        devices.read(&[]);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(devices.frame(), 3);
}
