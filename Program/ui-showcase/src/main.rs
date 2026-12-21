#![windows_subsystem = "windows"]

use std::process::ExitCode;

use gui_1::Options;
use ui_showcase::showcase::Showcase;

fn main() -> ExitCode {
    let options = Options::new("UiShowcase", env!("CARGO_MANIFEST_DIR")).gamepad();
    gui_1::run(options, |startup| Ok(Showcase::new(startup)))
}
