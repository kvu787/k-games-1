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
            // Windows drops what a program without a console writes to one that
            // it isn't attached to.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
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
    let area = display_area(&arguments.display)?;
    let window = window::create(area, arguments.activate)
        .map_err(|error| format!("Couldn't open the window: {error}"))?;
    let mut renderer = Renderer::new(window)
        .map_err(|error| format!("Couldn't set up Direct3D 12: {error}"))?;

    while window::handle_messages() {
        // A frame can't begin until DXGI can take another frame and the GPU
        // has finished the last one. The loop waits for that, or for a
        // message, which it handles at once, and checks again.
        if !renderer.poll_ready() {
            renderer
                .wait_ready()
                .map_err(|error| format!("Couldn't wait for a frame: {error}"))?;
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

// The whole area of the display with this identifier, in physical pixels on
// the desktop.
fn display_area(identifier: &str) -> Result<RECT, String> {
    let displays =
        displays::enumerate().map_err(|error| format!("Couldn't find the displays: {error}"))?;
    Ok(displays::find(&displays, identifier)?.area)
}

struct Arguments {
    // The identifier of the display to open on.
    display: String,
    // Whether the window takes focus as it opens.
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
                // RunInBackground passes it to every program. This one reads
                // no input yet, so it changes nothing.
                "--no-input" => {}
                _ => return Err(format!("Unknown argument {word}")),
            }
        }
        let display = display.ok_or("--display <identifier> is missing. IdentifyDisplays prints the displays' identifiers.")?;
        Ok(Arguments { display, activate })
    }
}
