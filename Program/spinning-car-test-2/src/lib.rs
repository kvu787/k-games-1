pub mod controls;
pub mod scene;
pub mod settings;
pub mod spinning_car;

use gui_2::Options;

pub fn options() -> Options {
    Options::new("SpinningCarTest2", env!("CARGO_MANIFEST_DIR"))
}
