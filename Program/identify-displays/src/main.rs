// Prints each display's identifier, for a program's --display, with its model,
// mode, place on the desktop and device path.

use std::process::ExitCode;

use identify_displays::{USAGE, check_arguments, report};

fn run() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    check_arguments(&arguments).map_err(|message| format!("{message}\nUsage: {USAGE}"))?;
    let displays = displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    print!("{}", report(&displays));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("IdentifyDisplays: {message}");
            ExitCode::FAILURE
        }
    }
}
