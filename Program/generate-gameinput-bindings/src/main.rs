// Regenerates GameInputBindingsRaw's src/lib.rs from GameInput.h. Run it from anywhere
// in the repository after changing this generator or the package's version:
//
//     cargo run -p generate-gameinput-bindings
//
// It reads the header from the NuGet package that GameInputBindingsRaw's build script
// restores. The generated file is committed, so building the programs doesn't
// need this tool.

use std::path::Path;

fn main() {
    let generator = Path::new(env!("CARGO_MANIFEST_DIR"));
    let header = generate_gameinput_bindings::header();
    generate_gameinput_bindings::generate(&header, &generator.join("../../Library/gameinput-bindings-raw/src/lib.rs"));
}
