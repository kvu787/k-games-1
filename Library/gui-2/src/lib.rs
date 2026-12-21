// KGames' second user interface library, for Win32 and Direct3D 12, in the
// pixel style that gui.aseprite draws. See README.md.

mod application {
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

pub use design::tokens;
pub use application::reflex::{REFLEX_BOOST, ReflexPacer, capped_rate};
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
pub use gameinput_bindings_raw;
pub use graphics;
pub use json;
