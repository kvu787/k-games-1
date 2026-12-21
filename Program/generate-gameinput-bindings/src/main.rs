//! Generates `Library/gameinput-bindings-raw/src/bindings.rs`, which is checked in.
//!
//! The GameInput NuGet package only has C++ headers, and bindgen only reads Windows metadata. So
//! the `.rdl` files in `Library/gameinput-bindings-raw` describe what the headers declare, and this
//! program compiles them to metadata for bindgen. To change the bindings, edit the `.rdl` files
//! and run this again.

fn main() {
    // `cargo run` sets this variable. Don't read it with `env!`, because that bakes the path into
    // the executable. Worktrees that share a target folder can also share the executable, so it
    // could overwrite the bindings of another worktree.
    let package_dir = std::env::var("CARGO_MANIFEST_DIR").expect("run this with `cargo run`");
    // `absolute` resolves the `..` segments and makes the separators consistent.
    let library_dir = std::path::absolute(format!(
        "{package_dir}/../../Library/gameinput-bindings-raw"
    ))
    .unwrap();
    let output_path = library_dir.join("src").join("bindings.rs");

    // The metadata is only a step on the way to the bindings, so it goes to a temporary file. The
    // process ID keeps two runs from sharing that file.
    let metadata_path = std::env::temp_dir().join(format!(
        "generate-gameinput-bindings-{}.winmd",
        std::process::id()
    ));

    let result = windows_rdl::reader()
        .inputs([
            library_dir.join("GameInput.rdl"),
            library_dir.join("GameInputAutomation.rdl"),
        ])
        // Resolves the Windows types that the `.rdl` files use, such as `IUnknown`.
        .reference_default()
        .output(&metadata_path)
        .write();
    if let Err(error) = result {
        panic!("{error}");
    }

    // Bindgen's "minimal" style is the default, so there is no method that selects it. Don't call
    // `full()` or `sys()`, because those select the other styles.
    let changed = windows_bindgen::builder()
        .input(&metadata_path)
        // Provides the definitions of those Windows types.
        .input_default()
        // Selects the `GameInput` namespace, which has everything that the `.rdl` files declare.
        .filter("GameInput")
        // By default, bindgen imports functions from a DLL. But `GameInputInitialize` is in a
        // static library, which `Library/gameinput-bindings-raw/build.rs` links. This makes bindgen
        // emit a plain `extern` declaration instead.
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
