use gameinput_bindings_raw::*;
use game_input_demo::devices::InputSource;
use game_input_demo::input::{Input, Listen, key_name};
use game_input_demo::scripted_source::{ScriptedSource, key_state};
use gui_1::testing::script::compare;

const PAD_ONE: &str = r#"{ "Connect": { "Id": 1, "Name": "Pad One", "Input": ["Gamepad"],
                                        "Motors": ["LowFrequency", "HighFrequency"] } }"#;
const PAD_TWO: &str = r#"{ "Connect": { "Id": 2, "Name": "Pad Two", "Input": ["Gamepad"],
                                        "Motors": ["LowFrequency", "HighFrequency"] } }"#;
const KEYS: &str = r#"{ "Connect": { "Id": 3, "Name": "Keys", "Input": ["Keyboard"] } }"#;
const RODENT: &str = r#"{ "Connect": { "Id": 4, "Name": "Rodent", "Input": ["Mouse"] } }"#;

fn input() -> Input {
    Input::new(Box::new(ScriptedSource::default()), 0.1)
}

fn source(input: &mut Input) -> &mut ScriptedSource {
    input.scripted().unwrap()
}

fn step(input: &mut Input, step: &str) {
    source(input).apply(&json::parse(step).unwrap()).unwrap();
}

fn wait(input: &mut Input, microseconds: u64) {
    source(input).now += microseconds;
}

fn expect(input: &Input, expected: &str) {
    let mut problems = Vec::new();
    compare(&json::parse(expected).unwrap(), &input.state(), &mut String::new(), &mut problems);
    assert!(problems.is_empty(), "{problems:#?}");
}

fn log(input: &Input) -> Vec<&str> {
    input.log.iter().map(|entry| entry.text.as_str()).collect()
}

fn gamepad(input: &Input, label: &str) -> Listen {
    let device = input.gamepads().find(|device| device.label == label).unwrap();
    Listen::Gamepad(device.clone())
}

#[test]
fn listens_to_the_gamepad_that_connected_last() {
    let mut input = input();
    for device in [KEYS, PAD_ONE, PAD_TWO] {
        step(&mut input, device);
    }
    input.update(true);
    expect(&input, r#"{ "Devices": ["Pad One", "Pad Two", "Keys"], "Listen": "Pad Two" }"#);
    assert_eq!(
        log(&input)[..4],
        ["Listening to Pad Two only", "Connected: Pad Two [gamepad]", "Listening to Pad One only", "Connected: Pad One [gamepad]"]
    );

    step(&mut input, RODENT);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Two" }"#);

    step(&mut input, r#"{ "Connect": { "Id": 5, "Name": "Pad Five", "Input": ["Gamepad"] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 5, "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 2, "Buttons": ["B"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Five", "ReadingCount": 1, "Gamepad": { "Device": "Pad Five", "Buttons": ["A"] } }"#);
}

#[test]
fn once_its_gamepad_disconnects_it_listens_to_another_or_none() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, PAD_TWO);
    input.update(true);
    step(&mut input, r#"{ "Gamepad": { "Id": 2, "Buttons": ["A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Two", "Gamepad": { "Device": "Pad Two", "Buttons": ["A"] } }"#);

    step(&mut input, r#"{ "Disconnect": 2 }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["X"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad One", "Gamepad": { "Device": "Pad One", "Buttons": ["X"] } }"#);
    assert_eq!(log(&input)[..3], ["Pad One: X pressed", "Listening to Pad One only", "Disconnected: Pad Two"]);

    step(&mut input, r#"{ "Disconnect": 1 }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "None", "Devices": [], "Gamepad": { "Device": null, "Buttons": [] } }"#);
    assert_eq!(input.listen, Listen::NoGamepad);
    assert_eq!(log(&input)[..2], ["Disconnected: Pad One", "Pad One: X pressed"]);

    step(&mut input, PAD_TWO);
    step(&mut input, r#"{ "Gamepad": { "Id": 2, "Buttons": ["B"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Two", "Gamepad": { "Device": "Pad Two", "Buttons": ["B"] } }"#);
}

#[test]
fn a_pick_lasts_until_a_gamepad_connects_or_the_picked_one_disconnects() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, PAD_TWO);
    input.update(true);
    input.pick_listen(gamepad(&input, "Pad One"));
    step(&mut input, r#"{ "Disconnect": 2 }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad One" }"#);
    step(&mut input, PAD_TWO);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Two" }"#);

    input.pick_listen(Listen::NoGamepad);
    step(&mut input, r#"{ "Disconnect": 1 }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "None" }"#);
    step(&mut input, PAD_ONE);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad One", "Gamepad": { "Device": "Pad One" } }"#);

    input.pick_listen(gamepad(&input, "Pad Two"));
    step(&mut input, r#"{ "Disconnect": 2 }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad One" }"#);
}

#[test]
fn a_pick_of_a_gamepad_that_disconnects_in_its_frame_is_over_in_that_frame() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, PAD_TWO);
    input.update(true);
    let one = gamepad(&input, "Pad One");
    step(&mut input, r#"{ "Disconnect": 1 }"#);
    input.pick_listen(one);
    input.update(true);
    expect(&input, r#"{ "Listen": "Pad Two", "Gamepad": { "Device": "Pad Two" } }"#);
    assert_eq!(log(&input)[..3], ["Listening to Pad Two only", "Disconnected: Pad One", "Listening to Pad One only"]);
}

#[test]
fn ignores_gamepads_that_it_does_not_listen_to() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, PAD_TWO);
    step(&mut input, r#"{ "Connect": { "Id": 5, "Name": "Combo", "Input": ["Gamepad", "Keyboard"] } }"#);
    step(&mut input, KEYS);
    input.update(true);
    input.pick_listen(gamepad(&input, "Pad One"));
    step(&mut input, r#"{ "Gamepad": { "Id": 2, "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 5, "Down": ["A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "ReadingCount": 0, "Latest": null, "Gamepad": { "Device": "Pad One", "Buttons": [] } }"#);

    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["A"] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["X"] } }"#);
    input.update(true);
    expect(
        &input,
        r#"{ "ReadingCount": 2, "Keyboard": { "Device": "Keys", "Keys": ["A"] },
             "Gamepad": { "Buttons": ["X"] } }"#,
    );
}

#[test]
fn a_device_that_disconnects_lets_go_of_its_keys_and_buttons() {
    let mut input = input();
    step(&mut input, KEYS);
    step(&mut input, RODENT);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["A"] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Buttons": ["Left"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": ["A"] }, "Mouse": { "Buttons": ["Left"] } }"#);
    step(&mut input, r#"{ "Disconnect": 3 }"#);
    step(&mut input, r#"{ "Disconnect": 4 }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Device": null, "Keys": [] }, "Mouse": { "Device": null, "Buttons": [] } }"#);
}

#[test]
fn a_gamepad_no_longer_listened_to_lets_go_of_its_keys() {
    let mut input = input();
    step(&mut input, r#"{ "Connect": { "Id": 5, "Name": "Combo", "Input": ["Gamepad", "Keyboard"] } }"#);
    step(&mut input, PAD_ONE);
    input.update(true);
    input.pick_listen(gamepad(&input, "Combo"));
    step(&mut input, r#"{ "Keyboard": { "Id": 5, "Down": ["A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Device": "Combo", "Keys": ["A"] } }"#);
    input.pick_listen(gamepad(&input, "Pad One"));
    expect(&input, r#"{ "Keyboard": { "Device": null, "Keys": [] } }"#);
}

#[test]
fn a_device_that_reconnects_starts_idle_even_after_a_reading_with_its_disconnect() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(true);
    // Both come in one update, which handles the disconnect first.
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Disconnect": 1 }"#);
    input.update(true);
    step(&mut input, PAD_ONE);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    input.update(true);
    assert_eq!(log(&input)[0], "Pad One: A pressed");
    expect(&input, r#"{ "Gamepad": { "Device": "Pad One", "Buttons": ["A"] } }"#);
}

#[test]
fn no_gamepad_ignores_every_gamepad() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    input.pick_listen(Listen::NoGamepad);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Space"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Listen": "None", "ReadingCount": 1, "Gamepad": { "Device": null } }"#);
    assert_eq!(log(&input)[..2], ["Keys: Space down", "Ignoring all gamepads"]);
    input.pick_listen(Listen::NoGamepad);
    assert_eq!(log(&input)[0], "Keys: Space down");
}

#[test]
fn input_without_focus_is_dropped() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(false);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    input.update(false);
    expect(&input, r#"{ "ReadingCount": 0, "Gamepad": { "Buttons": [] } }"#);

    // Before the window got focus.
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["B"] } }"#);
    wait(&mut input, 1000);
    input.update(true);
    expect(&input, r#"{ "ReadingCount": 0, "Gamepad": { "Buttons": [] } }"#);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["X"] } }"#);
    input.update(true);
    expect(&input, r#"{ "ReadingCount": 1, "Gamepad": { "Buttons": ["X"] } }"#);
}

#[test]
fn losing_focus_lets_go_of_held_input() {
    let mut input = input();
    for device in [PAD_ONE, KEYS, RODENT] {
        step(&mut input, device);
    }
    input.update(true);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [1, 0], "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["A"] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Buttons": ["Left"] } }"#);
    input.update(true);
    expect(
        &input,
        r#"{ "Gamepad": { "LeftStick": [1.0, 0.0], "Buttons": ["A"] }, "Keyboard": { "Keys": ["A"] },
             "Mouse": { "Buttons": ["Left"] } }"#,
    );

    let released = r#"{ "Gamepad": { "Device": "Pad One", "LeftStick": [0.0, 0.0], "Buttons": [] },
                        "Keyboard": { "Keys": [] }, "Mouse": { "Buttons": [] } }"#;
    input.update(false);
    expect(&input, released);
    input.update(true);
    expect(&input, released);
}

#[test]
fn input_while_minimized_is_dropped_and_restoring_counts_as_getting_focus() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [1, 0] } }"#);
    input.update(true);
    assert_eq!(source(&mut input).rumble(1).unwrap().lowFrequency, 1.0);

    // The main loop runs no frames while the window is minimized.
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    wait(&mut input, 1000);
    input.focus_lost();
    input.update(true);
    assert!(input.rumble_enabled);
    let presses = log(&input).iter().filter(|line| line.contains("F3")).count();
    assert_eq!(presses, 2, "{:?}", log(&input));
    assert_eq!(source(&mut input).rumble(1).unwrap().lowFrequency, 0.0);
}

#[test]
fn focus_changes_go_among_the_readings_by_their_times() {
    let mut input = input();
    step(&mut input, KEYS);
    source(&mut input).now = 1_000;
    input.update(false);
    source(&mut input).focus.push((1_500, true));
    source(&mut input).now = 2_000;
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    source(&mut input).now = 3_000;
    input.update(true);
    assert_eq!(log(&input).iter().filter(|line| line.contains("F3 down")).count(), 1, "{:?}", log(&input));
    source(&mut input).now = 3_500;
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    source(&mut input).focus.push((4_000, false));
    source(&mut input).now = 4_500;
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F2"] } }"#);
    source(&mut input).now = 5_000;
    input.update(false);
    let lines = log(&input);
    assert_eq!(lines.iter().filter(|line| line.contains("F3 up")).count(), 1, "{lines:?}");
    assert!(!lines.iter().any(|line| line.contains("F2")), "{lines:?}");
}

#[test]
fn the_click_that_gives_focus_does_only_that() {
    let mut input = input();
    step(&mut input, RODENT);
    input.update(false);
    // Just before the window has focus.
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Buttons": ["Left"] } }"#);
    wait(&mut input, 1000);
    input.update(true);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Motion": [5, 0], "Buttons": ["Left"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Mouse": { "Buttons": [], "Delta": [5, 0] }, "Latest": ["moved (+5, +0)"] }"#);

    step(&mut input, r#"{ "Mouse": { "Id": 4 } }"#);
    input.update(true);
    expect(&input, r#"{ "Mouse": { "Buttons": [] }, "Latest": ["moved (+5, +0)"] }"#);
    assert!(!log(&input).iter().any(|line| line.contains("Left")), "{:?}", log(&input));

    step(&mut input, r#"{ "Mouse": { "Id": 4, "Buttons": ["Left"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Mouse": { "Buttons": ["Left"] }, "Latest": ["Left pressed"] }"#);
}

#[test]
fn keys_held_when_the_window_gets_focus_are_ignored_until_let_go_of() {
    let mut input = input();
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Shift"] } }"#);
    input.update(true);
    input.update(false);
    // In another window.
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Shift", "F3", "Alt"] } }"#);
    wait(&mut input, 1000);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": [] } }"#);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Shift", "F3", "Alt", "A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": ["A"] }, "Latest": ["A down"], "RumbleTest": false }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": [] }, "Latest": ["A up"] }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    input.update(true);
    expect(&input, r#"{ "Latest": ["A up"], "RumbleTest": false }"#);

    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": ["F3"] }, "Latest": ["F3 down"], "RumbleTest": true }"#);
}

#[test]
fn a_key_held_as_focus_goes_counts_again_once_pressed_with_focus_back() {
    let mut input = input();
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Alt"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": ["Alt"] }, "Latest": ["Alt down"] }"#);

    // GameInput's reading at rest as the window loses focus.
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    input.update(false);
    wait(&mut input, 1000);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": [] } }"#);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Alt", "F4"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Keyboard": { "Keys": ["Alt", "F4"] }, "Latest": ["Alt down", "F4 down"] }"#);
}

#[test]
fn gamepad_buttons_held_when_the_window_gets_focus_are_ignored_until_let_go_of() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(false);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [1, 0], "Buttons": ["A"] } }"#);
    wait(&mut input, 1000);
    input.update(true);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0], "Buttons": ["A", "B"] } }"#);
    input.update(true);
    expect(
        &input,
        r#"{ "Gamepad": { "LeftStick": [0.5, 0.0], "Buttons": ["B"] },
             "Latest": ["B pressed", "left stick (+0.500, +0.000)"] }"#,
    );
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0] } }"#);
    input.update(true);
    expect(&input, r#"{ "Gamepad": { "Buttons": [] }, "Latest": ["B released"] }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0], "Buttons": ["A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Gamepad": { "Buttons": ["A"] }, "Latest": ["A pressed"] }"#);
}

#[test]
fn a_gamepad_reading_from_before_focus_is_masked_even_when_it_comes_late() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(false);
    wait(&mut input, 2000);
    input.update(true);
    // From 1 ms before focus came.
    source(&mut input).now -= 1000;
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    wait(&mut input, 2000);
    input.update(true);
    expect(&input, r#"{ "ReadingCount": 0, "Gamepad": { "Buttons": [] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1 } }"#);
    input.update(true);
    expect(&input, r#"{ "Gamepad": { "Buttons": [] } }"#);
    assert!(!log(&input).iter().any(|line| line.contains("A released")), "{:?}", log(&input));
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Gamepad": { "Buttons": ["A"] }, "Latest": ["A pressed"] }"#);
}

#[test]
fn a_gamepad_listened_to_shows_none_of_its_input_from_without_focus() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, PAD_TWO);
    input.update(false);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 2, "LeftStick": [1, 0], "Buttons": ["A"] } }"#);
    input.update(false);
    step(&mut input, r#"{ "Disconnect": 1 }"#);
    input.update(false);
    let idle = r#"{ "Listen": "Pad Two", "Gamepad": { "Device": "Pad Two", "LeftStick": [0.0, 0.0], "Buttons": [] } }"#;
    expect(&input, idle);
    wait(&mut input, 1000);
    input.update(true);
    expect(&input, idle);

    step(&mut input, PAD_ONE);
    input.update(true);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0, 1], "Buttons": ["B"] } }"#);
    input.update(true);
    input.pick_listen(gamepad(&input, "Pad One"));
    expect(&input, r#"{ "Gamepad": { "Device": "Pad One", "LeftStick": [0.0, 1.0], "Buttons": ["B"] } }"#);
    input.pick_listen(gamepad(&input, "Pad Two"));
    expect(&input, idle);
}

#[test]
fn readings_of_a_disconnected_device_are_ignored() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [1, 0], "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["A"] } }"#);
    step(&mut input, r#"{ "Disconnect": 1 }"#);
    step(&mut input, r#"{ "Disconnect": 3 }"#);
    input.update(true);
    expect(
        &input,
        r#"{ "ReadingCount": 0, "Listen": "None", "Gamepad": { "Device": null, "Buttons": [] },
             "Keyboard": { "Device": null, "Keys": [] }, "Rumble": [] }"#,
    );
    assert_eq!(log(&input)[..2], ["Disconnected: Keys", "Disconnected: Pad One"]);
}

#[test]
fn readings_are_compared_with_the_devices_own_last_one() {
    let mut input = input();
    step(&mut input, KEYS);
    step(&mut input, RODENT);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Shift"] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4 } }"#);
    input.update(true);
    wait(&mut input, 10_000_000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Shift", "A"] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Motion": [3, 4] } }"#);
    input.update(true);
    assert_eq!(log(&input)[..2], ["Rodent: moved (+3, +4)", "Keys: A down"]);

    // Readings without focus count too.
    input.update(false);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    wait(&mut input, 1000);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["B"] } }"#);
    input.update(true);
    expect(&input, r#"{ "Latest": ["B down"] }"#);

    step(&mut input, r#"{ "Disconnect": 3 }"#);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["B"] } }"#);
    input.update(true);
    assert_eq!(log(&input)[..2], ["Keys: B down", "Connected: Keys [keyboard]"]);
}

#[test]
fn a_mouse_s_reading_at_rest_as_focus_goes_neither_moves_nor_turns_it() {
    let mut input = input();
    step(&mut input, RODENT);
    input.update(true);
    step(&mut input, r#"{ "Mouse": { "Id": 4 } }"#);
    input.update(true);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Wheel": [0, 360] } }"#);
    input.update(true);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Wheel": [0, 120] } }"#);
    input.update(true);
    expect(&input, r#"{ "Latest": ["wheel +120"] }"#);

    wait(&mut input, 1000);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "AtRest": true } }"#);
    input.update(false);
    wait(&mut input, 1000);
    input.update(true);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Mouse": { "Id": 4 } }"#);
    input.update(true);
    expect(&input, r#"{ "Latest": ["wheel +120"], "Mouse": { "Wheel": [0, 480] } }"#);
    assert!(!log(&input).iter().any(|line| line.contains("+480")), "{:?}", log(&input));

    step(&mut input, r#"{ "Mouse": { "Id": 4, "Motion": [3, 0], "Wheel": [0, -120] } }"#);
    input.update(true);
    expect(&input, r#"{ "Latest": ["moved (+3, +0)", "wheel -120"], "Mouse": { "Wheel": [0, 360] } }"#);
}

#[test]
fn the_rumble_test_drives_the_motors_past_the_dead_zone() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    input.update(true);
    assert!(input.rumble_enabled);

    // Halfway from the dead zone's edge to the stick's, and inside it.
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.55, 0], "RightStick": [0, 0.05] } }"#);
    input.update(true);
    let rumble = source(&mut input).rumble(1).unwrap();
    assert!((rumble.lowFrequency - 0.5).abs() < 1e-6, "{}", rumble.lowFrequency);
    assert_eq!(rumble.highFrequency, 0.0);

    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0, 0], "RightStick": [-0.8, 0.8] } }"#);
    input.update(true);
    let rumble = source(&mut input).rumble(1).unwrap();
    assert_eq!((rumble.lowFrequency, rumble.highFrequency), (0.0, 1.0));
    assert_eq!((rumble.leftTrigger, rumble.rightTrigger), (0.0, 0.0));

    wait(&mut input, 1000);
    input.update(false);
    assert_eq!(source(&mut input).rumble(1).unwrap().highFrequency, 0.0);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1 } }"#);
    input.update(false);
    wait(&mut input, 1000);
    input.update(true);
    assert_eq!(source(&mut input).rumble(1).unwrap().highFrequency, 0.0);
    wait(&mut input, 1000);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "RightStick": [0.55, 0] } }"#);
    input.update(true);
    let rumble = source(&mut input).rumble(1).unwrap();
    assert!((rumble.highFrequency - 0.5).abs() < 1e-6, "{}", rumble.highFrequency);

    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    input.update(true);
    assert!(!input.rumble_enabled);
    assert_eq!(source(&mut input).rumble(1).unwrap().highFrequency, 0.0);
}

#[test]
fn gamepads_no_longer_listened_to_stop_rumbling() {
    let mut input = input();
    step(&mut input, PAD_TWO);
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [1, 0] } }"#);
    input.update(true);
    assert_eq!(source(&mut input).rumble(1).unwrap().lowFrequency, 1.0);

    input.pick_listen(gamepad(&input, "Pad Two"));
    assert!(source(&mut input).rumble(1).is_none());
    expect(&input, r#"{ "Rumble": [] }"#);
}

#[test]
fn shortcuts_run_once_for_each_press() {
    let mut input = input();
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    input.update(true);
    assert!(input.rumble_enabled);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3", "A"] } }"#);
    input.update(true);
    assert!(input.rumble_enabled);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F3"] } }"#);
    input.update(true);
    assert!(!input.rumble_enabled);

    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["Ctrl", "Shift", "Alt", "F10"] } }"#);
    input.update(true);
    assert!(log(&input)[0].starts_with("Keys: Ctrl down, Shift down, Alt down, F10 down"), "{:?}", log(&input));

    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["F2"] } }"#);
    input.update(true);
    assert!(input.log.is_empty());
}

#[test]
fn keys_are_named_like_the_keyboard_layout_names_them() {
    for name in ["A", "F3", "Left", "Delete"] {
        assert_eq!(key_name(&key_state(name).unwrap()), name);
    }
    // The prefix sets the arrow keys apart from the keypad's.
    assert_eq!(key_state("Left").unwrap().scanCode, 0xE04B);
    assert_eq!(key_state("A").unwrap().codePoint, 'a' as u32);
    assert!(key_state("Nope").is_none());
}

#[test]
fn runs_of_motion_share_a_log_line() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, RODENT);
    input.update(true);
    step(&mut input, r#"{ "Mouse": { "Id": 4 } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Motion": [10, -5] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Motion": [3, 4] } }"#);
    input.update(true);
    expect(&input, r#"{ "ReadingCount": 3, "Mouse": { "Device": "Rodent", "Delta": [3, 4] } }"#);
    assert_eq!(input.log[0].text, "Rodent: moved (+3, +4)");
    assert_eq!(input.log[0].count, 2);

    step(&mut input, r#"{ "Mouse": { "Id": 4, "Buttons": ["Left"] } }"#);
    step(&mut input, r#"{ "Mouse": { "Id": 4, "Wheel": [0, -120] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.25, 0] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0] } }"#);
    input.update(true);
    assert_eq!(
        log(&input)[..3],
        [
            "Pad One: left stick (+0.500, +0.000)",
            "Rodent: Left released, wheel -120",
            "Rodent: Left pressed",
        ]
    );
    assert_eq!(input.log[0].count, 2);
    expect(&input, r#"{ "Mouse": { "Delta": [0, 0], "Wheel": [0, -120] } }"#);
}

#[test]
fn a_run_of_motion_is_described_from_its_last_reading() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(true);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.25, 0] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0], "RightTrigger": 0.5 } }"#);
    input.update(true);
    assert_eq!(log(&input)[0], "Pad One: right trigger 0.500");
    assert_eq!(input.log[0].count, 3);
    let latest = input.latest.as_ref().unwrap();
    assert_eq!((latest.number, latest.device.as_str()), (3, "Pad One"));
    assert_eq!(latest.changes, ["right trigger 0.500"]);
    assert_eq!(latest.state[..2], ["Left stick (+0.500, +0.000)   Right stick (+0.000, +0.000)", "Left trigger 0.000   Right trigger 0.500"]);

    step(&mut input, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.75, 0], "RightTrigger": 0.5 } }"#);
    input.update(true);
    assert_eq!(log(&input)[..2], ["Pad One: left stick (+0.750, +0.000)", "Listening to Pad One only"]);
    assert_eq!(input.log[0].count, 4);
    assert_eq!(input.latest.as_ref().unwrap().number, 4);
}

#[test]
fn readings_are_handled_in_the_order_they_came() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    step(&mut input, KEYS);
    input.update(true);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": ["A"] } }"#);
    step(&mut input, r#"{ "Gamepad": { "Id": 1, "Buttons": ["A"] } }"#);
    step(&mut input, r#"{ "Keyboard": { "Id": 3, "Down": [] } }"#);
    input.update(true);
    assert_eq!(log(&input)[..3], ["Keys: A up", "Pad One: A pressed", "Keys: A down"]);
    expect(&input, r#"{ "ReadingCount": 3, "Latest": ["A up"] }"#);
}

fn readings_per_second(input: &Input) -> f64 {
    match input.state().get("Gamepad").and_then(|gamepad| gamepad.get("ReadingsPerSecond")) {
        Some(json::Value::Number(rate)) => *rate,
        other => panic!("no ReadingsPerSecond: {other:?}"),
    }
}

// With a reading every `spacing` microseconds, whose times it adds to `times`.
fn read_for(input: &mut Input, id: usize, length: u64, spacing: u64, times: &mut Vec<u64>) {
    let start = source(input).now;
    let end = start + length;
    let mut next = start + spacing;
    while next <= end {
        source(input).now = next;
        let x = (next % 1000) as f64 / 1000.0;
        step(input, &format!(r#"{{ "Gamepad": {{ "Id": {id}, "LeftStick": [{x}, 0] }} }}"#));
        times.push(next);
        next += spacing;
    }
    source(input).now = end;
}

fn frame_of_readings(input: &mut Input, id: usize, length: u64, spacing: Option<u64>, times: &mut Vec<u64>) {
    match spacing {
        Some(spacing) => read_for(input, id, length, spacing, times),
        None => source(input).now += length,
    }
    input.update(true);
}

// In the source's microseconds.
fn now(input: &Input) -> u64 {
    (input.now * 1_000_000.0).round() as u64
}

#[test]
fn the_gamepad_s_readings_a_second_are_averaged_over_the_last_two_seconds() {
    let mut input = input();
    step(&mut input, PAD_ONE);
    input.update(true);
    assert_eq!(readings_per_second(&input), 0.0);

    // 100 frames a second, of uneven lengths, and a reading every millisecond.
    let lengths = [7_000, 13_000, 10_000, 4_000, 16_000];
    let mut times = Vec::new();
    let check = |input: &Input, times: &[u64]| {
        let now = now(input);
        let recent = times.iter().filter(|&&time| now - time < 2_000_000).count();
        assert_eq!(readings_per_second(input), recent as f64 / 2.0, "at {now} microseconds");
    };
    for frame in 0..300 {
        frame_of_readings(&mut input, 1, lengths[frame % lengths.len()], Some(1_000), &mut times);
        check(&input, &times);
        if now(&input) == 1_000_000 {
            assert_eq!(readings_per_second(&input), 500.0);
        }
    }
    assert_eq!(now(&input), 3_000_000);
    assert_eq!(readings_per_second(&input), 1_000.0);

    for frame in 0..200 {
        frame_of_readings(&mut input, 1, lengths[frame % lengths.len()], None, &mut times);
        check(&input, &times);
        if now(&input) == 4_000_000 {
            assert_eq!(readings_per_second(&input), 500.0);
        }
    }
    assert_eq!(now(&input), 5_000_000);
    assert_eq!(readings_per_second(&input), 0.0);
}

#[test]
fn the_gamepad_s_average_counts_only_the_gamepad_the_card_shows() {
    let mut input = input();
    step(&mut input, PAD_TWO);
    step(&mut input, PAD_ONE);
    input.update(true);
    let mut one = Vec::new();
    frame_of_readings(&mut input, 1, 1_000, Some(1_000), &mut one);
    assert_eq!(readings_per_second(&input), 0.5);
    for _ in 0..99 {
        step(&mut input, r#"{ "Gamepad": { "Id": 2, "LeftStick": [0.5, 0] } }"#);
        frame_of_readings(&mut input, 1, 10_000, Some(1_000), &mut one);
    }
    assert_eq!(readings_per_second(&input), 495.5);

    input.pick_listen(gamepad(&input, "Pad Two"));
    frame_of_readings(&mut input, 1, 10_000, Some(1_000), &mut one);
    assert_eq!(readings_per_second(&input), 0.0);
    let mut two = Vec::new();
    frame_of_readings(&mut input, 2, 10_000, Some(500), &mut two);
    assert_eq!(readings_per_second(&input), 10.0);

    step(&mut input, r#"{ "Disconnect": 2 }"#);
    input.update(true);
    assert_eq!(readings_per_second(&input), 0.0);
    step(&mut input, PAD_TWO);
    frame_of_readings(&mut input, 2, 500, Some(500), &mut two);
    expect(&input, r#"{ "Gamepad": { "Device": "Pad Two", "ReadingsPerSecond": 0.5 } }"#);

    frame_of_readings(&mut input, 2, 10_000, Some(500), &mut two);
    assert_eq!(readings_per_second(&input), 10.5);
    input.update(false);
    assert_eq!(readings_per_second(&input), 0.0);
    read_for(&mut input, 2, 10_000, 500, &mut two);
    input.update(false);
    assert_eq!(readings_per_second(&input), 0.0);
    read_for(&mut input, 2, 10_000, 500, &mut two);
    source(&mut input).now += 1;
    input.update(true);
    assert_eq!(readings_per_second(&input), 0.0);
    frame_of_readings(&mut input, 2, 10_000, Some(500), &mut two);
    assert_eq!(readings_per_second(&input), 10.0);
}

#[test]
fn scripted_readings_are_whole_states() {
    let mut source = ScriptedSource::default();
    let step = |source: &mut ScriptedSource, step: &str| source.apply(&json::parse(step).unwrap()).unwrap();
    step(&mut source, PAD_ONE);
    step(&mut source, RODENT);
    step(&mut source, r#"{ "Gamepad": { "Id": 1, "LeftStick": [0.5, 0], "Buttons": ["A"] } }"#);
    step(&mut source, r#"{ "Gamepad": { "Id": 1, "RightTrigger": 1 } }"#);
    let state = source.readings()[1].gamepad;
    assert_eq!((state.leftThumbstickX, state.buttons, state.rightTrigger), (0.0, 0, 1.0));

    step(&mut source, r#"{ "Mouse": { "Id": 4, "Motion": [10, 0] } }"#);
    step(&mut source, r#"{ "Mouse": { "Id": 4, "Motion": [10, 0] } }"#);
    let readings = source.readings();
    let totals: Vec<_> = readings.iter().map(|reading| (reading.device, reading.mouse.positionX)).collect();
    assert_eq!(totals, [(Some(4), 10), (Some(4), 20)]);
    assert!(readings[1].timestamp > readings[0].timestamp);
    assert!(source.readings().is_empty());

    let events = source.device_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].1.label, "Pad One");
    assert_eq!(events[0].1.rumble_motors, GameInputRumbleLowFrequency | GameInputRumbleHighFrequency);
}

#[test]
fn a_scripted_mouse_s_totals_go_around_an_i64_s_ends() {
    const FAR: &str = r#"{ "Mouse": { "Id": 4, "Motion": [1e300, -1e300], "Wheel": [-1e300, 1e300] } }"#;
    let mut source = ScriptedSource::default();
    for step in [RODENT, FAR, FAR] {
        source.apply(&json::parse(step).unwrap()).unwrap();
    }
    let totals: Vec<_> = source
        .readings()
        .iter()
        .map(|reading| (reading.mouse.positionX, reading.mouse.positionY, reading.mouse.wheelX, reading.mouse.wheelY))
        .collect();
    assert_eq!(totals, [(i64::MAX, i64::MIN, i64::MIN, i64::MAX), (-2, 0, 0, -2)]);

    let mut input = input();
    step(&mut input, RODENT);
    input.update(true);
    step(&mut input, FAR);
    step(&mut input, FAR);
    input.update(true);
    assert_eq!(
        input.log[0].text,
        "Rodent: moved (+9223372036854775807, -9223372036854775808), wheel +9223372036854775807, horizontal wheel -9223372036854775808"
    );
}

#[test]
fn scripted_steps_say_what_is_wrong_with_them() {
    let mut source = ScriptedSource::default();
    let mut problem = |step: &str| source.apply(&json::parse(step).unwrap()).unwrap_err();
    assert_eq!(problem(r#"{ "Gamepad": { "Id": 9 } }"#), "device 9 isn't connected");
    assert_eq!(problem(r#"{ "Connect": { "Id": 1 } }"#), "Connect needs a Name");
    assert_eq!(
        problem(r#"{ "Connect": { "Id": 0, "Name": "Pad" } }"#),
        "a device's Id must be a whole number from 1"
    );
    assert_eq!(problem(r#"{ "Connect": { "Id": 1, "Name": "Pad", "Input": ["Wheel"] } }"#), "Input can't have Wheel");
    assert_eq!(problem(r#"{ "Keyboard": { "Id": 1, "Down": ["Nope"] } }"#), "Nope isn't a key");
    assert_eq!(
        problem(r#"{ "Gamepad": { "Id": 1, "LeftStick": [1] } }"#),
        "LeftStick must be [x, y], not a list of 1"
    );
    assert!(problem(r#"{ "Mouse": { "Id": 1, "Buttons": "Left" } }"#).starts_with("Buttons must be a list of names, not "));
    assert!(problem(r#"{ "Disconnect": "Pad" }"#).starts_with("Disconnect needs a device's Id, not "));
    assert_eq!(problem(r#"{ "Wave": 1 }"#), "Wave isn't a step for the demo");
    assert!(problem(r#"{ "Disconnect": 1, "Wave": 1 }"#).starts_with("a step for the demo has one of "));
    assert!(problem("[]").starts_with("a step for the demo must be an object, not "));
}
