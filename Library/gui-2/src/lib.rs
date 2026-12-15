// KGames' second user interface library, for Win32 and Direct3D 12, in the
// exact pixel style that its gui.aseprite draws, in which everything is whole
// pixels of the screen, in one pixel font, black and white, with nothing
// antialiased, filtered or blended across pixels' edges, but for the pointer,
// which is anywhere between them. See README.md.
//
// - application: what a program is, its settings, the main loop, its frame
//   pacers, and its PerfBar's stats.
// - platform: the window, Windows' cursor, the clock, and GameInput's
//   devices.
// - input: keys, buttons and the gamepad, and a frame's input from GameInput,
//   in steps.
// - design: the spacing that every size comes from.
// - drawing: geometry, the pixel font and its text, the painter of whole
//   pixels, and the GPU renderer.
// - core: a frame, in steps, with its messages, and the tree of widgets that
//   the program shows after them.
// - widgets: the PerfBar and its buttons, cards, text, a test program's card,
//   and the pointer.
// - testing: scripts, and running a program without a window.

mod application {
    pub mod pacer;
    pub mod performance;
    pub mod program;
    pub mod reflex;
    pub mod run;
    pub mod settings;
}

mod platform {
    pub mod clock;
    pub mod cursor;
    pub mod input_devices;
    pub mod window;
}

pub mod input {
    pub mod devices;
    pub mod events;
    pub mod reader;
}

pub mod design {
    pub mod tokens;
}

pub mod drawing {
    pub mod font;
    pub mod geometry;
    pub mod painter;
    pub mod renderer;
    pub mod sprite;
    pub mod text;
}

mod core {
    pub mod interface;
    pub mod tree;
}

pub mod widgets {
    pub mod buttons;
    pub mod card;
    pub mod info_card;
    pub mod pointer;
    pub mod shell;
    pub mod text;
}

pub mod testing {
    mod gestures;
    pub mod headless;
    pub mod script;
}

// The spacing that every size comes from.
pub use design::tokens;
// The frame pacers, the clock that input, frames and the screen's flips are
// timed on, and the stats with the input latency that every program's
// PerfBar shows.
pub use application::pacer::{FramePacer, GRACE_MS, LATE_TOLERANCE_MS, Pace, Pacer, Pacing, SPIN_TAIL_MS, WORST_FRAME_TIME_MS, WaitTimer, capped_rate, spin_until, takes_frames_directly};
pub use application::reflex::ReflexPacer;
pub use application::performance;
pub use platform::clock;

pub use application::program::{Arguments, Notice, Options, Program, Startup};
pub use application::run::{run, state};
pub use application::settings::{CommonSettings, Settings};
pub use core::interface::{Context, Environment, Interface, Shown, Ui};
pub use core::tree::{Draw, Element, Tree, Widget};
pub use drawing::geometry::{Color, Point, Rect, Size};
pub use drawing::painter::{DrawList, Painter, PixelRect, Quad};
pub use drawing::renderer::Renderer;
pub use drawing::text::Fonts;
pub use input::devices::{Gamepad, GamepadButtons, Key, Modifiers, MouseButton, Shortcut};
pub use input::events::{Event, FrameInput, Input};
pub use platform::cursor::{ClipHolder, CursorAction, CursorFacts, CursorKeeper, CursorMode, clip_holder, on_screens};
pub use platform::input_devices::{Device, Devices, Reading, Stream, Walked, Walker};
pub use platform::window::{CursorMove, FocusChange, Window};
pub use testing::headless::Headless;
pub use testing::script::{Script, ScriptRunner};
pub use widgets::card::Card;
pub use widgets::info_card::InfoCard;
pub use widgets::shell::unsupported_setup;
pub use widgets::text::Text;

// The crates that programs use with the interface, so that they share them.
pub use game_input;
pub use game_input_raw;
pub use graphics;
pub use json;
