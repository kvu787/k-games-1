// Library/gameinput-bindings-raw holds the bindings that windows-bindgen
// generates for GameInput, and GameInputCreate, which the header's inline
// function of that name is, and nothing else, and Library/game-input what
// KGames adds to them: GameInputInitialize is declared as a function that the
// linker finds in GameInput.lib, a static library, not one that's imported
// from a DLL, and no bindings are in the other package.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// What only bindings have: declarations of the functions that they call,
// COM interfaces, and structs laid out as C lays them out.
const BINDINGS: [&str; 4] = ["extern \"", "link!", "define_interface!", "#[repr(C)]"];

#[test]
fn the_raw_package_is_only_the_bindings() {
    let raw = library("gameinput-bindings-raw");
    // Its source is the generated file, and the file that exports it, with
    // GameInputCreate.
    assert_eq!(names(&raw.join("src")), ["bindings.rs", "lib.rs"]);
    // The bindings need only windows-core. The build script links
    // GameInput.lib, and has no dependencies.
    assert_eq!(dependencies(&read(&raw.join("Cargo.toml"))), ["windows-core"]);
    assert!(raw.join("external/GameInput.lib").is_file());

    // GameInput.lib's GameInputInitialize is declared with extern, and
    // nothing is imported from a DLL with link!.
    let bindings = read(&raw.join("src/bindings.rs"));
    assert!(bindings.contains("unsafe extern \"system\" {\n    pub fn GameInputInitialize("), "{bindings}");
    assert!(!bindings.contains("link!"));
}

#[test]
fn what_goes_beyond_the_bindings_has_no_bindings() {
    let package = library("game-input");
    for file in rust_files(&package) {
        let text = read(&file);
        for binding in BINDINGS {
            assert!(!text.contains(binding), "{} has {binding}: bindings go in Library/gameinput-bindings-raw", file.display());
        }
    }
    let dependencies = dependencies(&read(&package.join("Cargo.toml")));
    assert!(!dependencies.contains(&"generate-gameinput-bindings".to_string()));
}

fn library(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Library").join(name)
}

// A text file, with the line endings that Git may give it on checkout as
// they're committed.
fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display())).replace("\r\n", "\n")
}

// The names in a folder, in order.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// The package's Rust files: its build script, if it has one, and its source.
fn rust_files(package: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![package.join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.extend(Some(package.join("build.rs")).filter(|build| build.exists()));
    files
}

// The names of what a package's manifest depends on, of every kind: to build,
// to run its build script, and to test.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut names = BTreeSet::new();
    let mut table = String::new();
    for line in manifest.lines().map(str::trim).filter(|line| !line.starts_with('#')) {
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            table = name.to_string();
            if let Some((kind, dependency)) = table.split_once('.')
                && kind.ends_with("dependencies")
            {
                names.insert(dependency.to_string());
            }
        } else if table.ends_with("dependencies")
            && let Some((name, _)) = line.split_once('=')
        {
            names.insert(name.trim().to_string());
        }
    }
    names.into_iter().collect()
}
