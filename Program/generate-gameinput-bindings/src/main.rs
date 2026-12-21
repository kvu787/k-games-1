//! Generates `Library/gameinput-bindings-raw/src/bindings.rs`.
//!
//! The GameInput NuGet package only has C++ headers, and bindgen only reads Windows metadata. So
//! the `.rdl` files in `Library/gameinput-bindings-raw` describe what the headers declare, and this
//! program compiles them to metadata for bindgen.

fn main() {
    // Not `env!`, which bakes the path into the executable, as worktrees that share a target folder
    // can share the executable too, and overwrite each other's bindings.
    let package_dir = std::env::var("CARGO_MANIFEST_DIR").expect("run this with `cargo run`");
    let library_dir = std::path::absolute(format!(
        "{package_dir}/../../Library/gameinput-bindings-raw"
    ))
    .unwrap();
    let output_path = library_dir.join("src").join("bindings.rs");

    let metadata_path = std::env::temp_dir().join(format!(
        "generate-gameinput-bindings-{}.winmd",
        std::process::id()
    ));

    let result = windows_rdl::reader()
        .inputs([
            library_dir.join("GameInput.rdl"),
            library_dir.join("GameInputAutomation.rdl"),
        ])
        // For the Windows types that the `.rdl` files use, such as `IUnknown`.
        .reference_default()
        .output(&metadata_path)
        .write();
    if let Err(error) = result {
        panic!("{error}");
    }

    // Without `full()` or `sys()`, bindgen uses its "minimal" style.
    let changed = windows_bindgen::builder()
        .input(&metadata_path)
        .input_default()
        .filter("GameInput")
        // By default, bindgen imports functions from a DLL, but `GameInputInitialize` is in a
        // static library. This emits a plain `extern` declaration instead.
        .extern_fns()
        .output(&output_path)
        .write();

    std::fs::remove_file(&metadata_path).unwrap();

    let output_path = output_path.display();
    if changed {
        println!("Updated '{output_path}'");
    } else {
        println!("Already up to date: '{output_path}'");
    }
}
