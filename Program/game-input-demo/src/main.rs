#![windows_subsystem = "windows"]

use std::process::ExitCode;

use game_input_demo::demo::Demo;
use gui_1::Options;

fn main() -> ExitCode {
    let options = Options {
        gamepad: true,
        ..Options::new("GameInputDemo", env!("CARGO_MANIFEST_DIR"))
    };
    gui_1::run(options, |startup| Ok(Demo::new(startup)))
}
