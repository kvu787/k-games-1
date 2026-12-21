// Regenerates src/bindings.rs from the API names listed in Filters.txt.
// Run it from anywhere in the repository after changing Filters.txt:
//
//     cargo run -p generate-windows-bindings
//
// The generated file is committed, so building the programs doesn't need this tool.

use std::path::Path;

fn main() {
    let generator = Path::new(env!("CARGO_MANIFEST_DIR"));
    generate_windows_bindings::generate(&generator.join("../../Library/windows-bindings-raw/src/bindings.rs"));
}
