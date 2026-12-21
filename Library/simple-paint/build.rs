// Gives the build scripts of packages that depend on this one
// DEP_SIMPLE_PAINT_SHADERS.

fn main() {
    let manifest_directory = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let shaders = manifest_directory.join("Shaders");
    println!("cargo::metadata=shaders={}", shaders.display());
    println!("cargo::rerun-if-changed=build.rs");
}
