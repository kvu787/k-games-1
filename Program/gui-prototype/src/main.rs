#![windows_subsystem = "windows"]

mod renderer;
mod window;

use std::process::ExitCode;

use renderer::Renderer;
use windows_bindings_raw::*;

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // A program without a console must attach to its parent's for this
            // to show.
            unsafe {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let arguments = Arguments::parse()?;
    // So that coordinates are in physical pixels, and Windows never scales the
    // window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let area = display_area(&arguments.display)?;
    let window = window::create(area, arguments.activate)
        .map_err(|error| format!("Couldn't open the window: {error}"))?;
    let mut renderer = Renderer::new(window)
        .map_err(|error| format!("Couldn't set up Direct3D 12: {error}"))?;

    while window::handle_messages() {
        if !renderer.poll_ready() {
            renderer
                .wait_ready()
                .map_err(|error| format!("Couldn't wait for a frame: {error}"))?;
            continue;
        }
        // Read input here, as the frame begins, so that it doesn't age during
        // the wait.
        renderer
            .draw_frame(WHITE)
            .map_err(|error| format!("Couldn't draw a frame: {error}"))?;
    }
    Ok(())
}

// In physical pixels on the desktop.
fn display_area(identifier: &str) -> Result<RECT, String> {
    let displays =
        displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    Ok(displays::find(&displays, identifier)?.area)
}

struct Arguments {
    // The display's identifier.
    display: String,
    activate: bool,
}

impl Arguments {
    fn parse() -> Result<Arguments, String> {
        let mut display = None;
        let mut activate = true;
        let mut words = std::env::args().skip(1);
        while let Some(word) = words.next() {
            match word.as_str() {
                "--display" => display = words.next(),
                "--no-activate" => activate = false,
                // RunInBackground passes it to every program. This one reads no
                // input yet.
                "--no-input" => {}
                _ => return Err(format!("Unknown argument {word}")),
            }
        }
        let display = display.ok_or("--display <identifier> is missing. IdentifyDisplays prints the displays' identifiers.")?;
        Ok(Arguments { display, activate })
    }
}
