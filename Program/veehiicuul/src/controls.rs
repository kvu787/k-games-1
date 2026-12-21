use gui_1::{GamepadButtons, Key, Ui};

use crate::driving::DeadZone;

// So that resting a thumb on the left stick while holding RB doesn't zoom.
const ZOOM_DEAD_ZONE: DeadZone = DeadZone {
    inner: 0.05,
    outer: 0.95,
};

// Any braking takes the push away, so a trigger that rests a little off its
// end mustn't brake.
const BRAKE_DEAD_ZONE: DeadZone = DeadZone {
    inner: 0.05,
    outer: 0.95,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    // On the screen, +X right and +Y up, about 1 long at most, before the dead
    // zones.
    pub push: [f64; 2],
    // From 0 to 1.
    pub brake: f64,
    // -1 is the previous vehicle or scene, and 1 the next.
    pub vehicle: i32,
    pub scene: i32,
    pub restart: bool,
    pub toggle_camera: bool,
    // `zoom` is from -1, out, to 1, and `notches` the wheel's, positive in.
    pub zoom: f64,
    pub notches: f64,
    pub default_zoom: bool,
    pub toggle_card: bool,
}

impl Controls {
    pub fn read(ui: &Ui, notches: f64) -> Controls {
        let gamepad = *ui.gamepad();
        let input = ui.input();
        // Ctrl is for the editors' shortcuts, like Ctrl+S, which mustn't push
        // the car.
        let control = input.modifiers().control;
        let held = |keys: [Key; 2]| !control && keys.iter().any(|&key| ui.key_down(key));
        let key = |key: Key| ui.key_pressed(key) && !control;
        let pressed = |button: u32, other: Key| input.gamepad_pressed(button) || key(other);
        let keys = [
            held([Key::RIGHT, Key::D]) as i32 - held([Key::LEFT, Key::A]) as i32,
            held([Key::UP, Key::W]) as i32 - held([Key::DOWN, Key::S]) as i32,
        ];
        let push = if keys == [0, 0] {
            [f64::from(gamepad.right_stick.x), f64::from(gamepad.right_stick.y)]
        } else {
            let length = f64::from(keys[0] * keys[0] + keys[1] * keys[1]).sqrt();
            keys.map(|key| f64::from(key) / length)
        };
        let brake = if ui.key_down(Key::SPACE) {
            1.0
        } else {
            BRAKE_DEAD_ZONE.apply(f64::from(gamepad.left_trigger))
        };
        let zoom = if gamepad.buttons.contains(GamepadButtons::RIGHT_SHOULDER) {
            ZOOM_DEAD_ZONE.apply(f64::from(gamepad.left_stick.y))
        } else {
            0.0
        };
        let step = |previous: bool, next: bool| next as i32 - previous as i32;
        Controls {
            push,
            brake,
            vehicle: step(
                pressed(GamepadButtons::DPAD_LEFT, Key::Q),
                pressed(GamepadButtons::DPAD_RIGHT, Key::E),
            ),
            scene: step(
                pressed(GamepadButtons::DPAD_DOWN, Key::PAGE_DOWN),
                pressed(GamepadButtons::DPAD_UP, Key::PAGE_UP),
            ),
            restart: pressed(GamepadButtons::X, Key::R),
            toggle_camera: pressed(GamepadButtons::MENU, Key::C),
            zoom,
            notches,
            default_zoom: pressed(GamepadButtons::Y, Key::HOME),
            toggle_card: pressed(GamepadButtons::VIEW, Key::F2),
        }
    }
}
