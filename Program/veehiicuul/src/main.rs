#![windows_subsystem = "windows"]

use std::process::ExitCode;

use gui_1::Options;
use veehiicuul::program::Veehiicuul;

fn main() -> ExitCode {
    let options = Options::new(veehiicuul::NAME, veehiicuul::FOLDER).gamepad();
    gui_1::run(options, Veehiicuul::start)
}
