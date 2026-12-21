#![windows_subsystem = "windows"]

use std::process::ExitCode;

use gui_1::Options;
use mesh_modeler::modeler::Modeler;

fn main() -> ExitCode {
    gui_1::run(Options::new("MeshModeler", env!("CARGO_MANIFEST_DIR")), |startup| Ok(Modeler::start(startup)))
}
