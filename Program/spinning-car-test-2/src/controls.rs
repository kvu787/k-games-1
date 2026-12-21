use gui_2::{Input, Key};

pub fn toggles_stationary(input: &Input) -> bool {
    input.key_pressed(Key::S)
}
