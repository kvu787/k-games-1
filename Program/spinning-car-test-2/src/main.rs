#![windows_subsystem = "windows"]

use std::process::ExitCode;

use spinning_car_test_2::options;
use spinning_car_test_2::spinning_car::SpinningCar;

fn main() -> ExitCode {
    gui_2::run(options(), |startup| Ok(SpinningCar::start(startup)))
}
