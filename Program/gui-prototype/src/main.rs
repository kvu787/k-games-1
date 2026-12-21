// GuiPrototype: a game-like program that draws a white (#ffffff) frame, over
// and over, in a borderless fullscreen window.
//
// - window.rs opens the window, and hands it the messages that Windows sends
//   it.
// - renderer.rs draws the frames with Direct3D 12.
//
// The main loop is a game's: handle the window's messages, then draw a
// frame as soon as one can begin, again and again, until the window closes.

// No console window in any build.
#![windows_subsystem = "windows"]

mod renderer;
mod window;

use std::process::ExitCode;

use renderer::Renderer;
use windows_bindings_raw::*;

// #ffffff, as red, green, blue and alpha.
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // There's no console, but RunInBackground saves standard error,
            // and so does a terminal that runs it with cargo run.
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let arguments = Arguments::parse()?;
    // Per-monitor DPI awareness: Windows gives the program coordinates in
    // physical pixels, like the display's area, and never scales the window.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let area = display_area(arguments.display.as_deref())?;
    let window = window::create(area, arguments.activate)
        .map_err(|error| format!("Couldn't open the window: {error}"))?;
    let mut renderer = Renderer::new(window, arguments.vsync)
        .map_err(|error| format!("Couldn't set up Direct3D 12: {error}"))?;

    while window::handle_messages() {
        // A frame can't begin until DXGI can take another frame and the GPU
        // has finished the last one. With vertical sync, the loop waits for
        // that, or for a message, which it handles at once, and checks
        // again. Without it, the loop spins instead, so that the frame
        // begins the moment that it can, without waiting for the thread to
        // wake.
        if !renderer.poll_ready() {
            if arguments.vsync {
                renderer
                    .wait_ready()
                    .map_err(|error| format!("Couldn't wait for a frame: {error}"))?;
            }
            continue;
        }
        // Input, once the program reads any, is read here, right as the
        // frame begins, so that it doesn't age while the loop waits.
        renderer
            .draw_frame(WHITE)
            .map_err(|error| format!("Couldn't draw a frame: {error}"))?;
    }
    Ok(())
}

// The whole area of the display with this identifier, or of the primary
// display, in physical pixels on the desktop.
fn display_area(identifier: Option<&str>) -> Result<RECT, String> {
    let displays =
        displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    let display = match identifier {
        None => displays::primary(&displays).ok_or("There are no displays.")?,
        Some(identifier) => displays::find(&displays, identifier).ok_or_else(|| {
            let connected: Vec<&str> = displays
                .iter()
                .map(|display| display.identifier.as_str())
                .collect();
            format!(
                "The display {identifier} isn't connected. These are: {}.",
                connected.join(", ")
            )
        })?,
    };
    Ok(display.area)
}

struct Arguments {
    // The identifier of the display to open on, as IdentifyDisplays prints
    // it, or None for the primary display.
    display: Option<String>,
    // Whether the window takes focus as it opens.
    activate: bool,
    // Whether frames wait for the display's refresh.
    vsync: bool,
}

impl Arguments {
    fn parse() -> Result<Arguments, String> {
        let mut arguments = Arguments {
            display: None,
            activate: true,
            vsync: true,
        };
        let mut words = std::env::args().skip(1);
        while let Some(word) = words.next() {
            match word.as_str() {
                "--display" => {
                    arguments.display = Some(
                        words
                            .next()
                            .ok_or("--display needs a display's identifier after it.")?,
                    );
                }
                "--no-activate" => arguments.activate = false,
                "--vsync" => arguments.vsync = true,
                "--no-vsync" => arguments.vsync = false,
                // RunInBackground passes it to every program. This one reads
                // no input yet, so it changes nothing.
                "--no-input" => {}
                _ => return Err(format!("Unknown argument {word}")),
            }
        }
        Ok(arguments)
    }
}
