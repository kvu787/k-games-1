//! Links `external/GameInput.lib`, which defines `GameInputInitialize`.

fn main() {
    let package_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();

    println!("cargo::rerun-if-changed={package_dir}/external/GameInput.lib");
    // A static library, which goes into this crate's rlib, so every program that uses the crate
    // links it.
    println!("cargo::rustc-link-search=native={package_dir}/external");
    println!("cargo::rustc-link-lib=static=GameInput");
}
