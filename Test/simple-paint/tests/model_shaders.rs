// Every 3D model is drawn with SimplePaint.hlsl or Unlit.hlsl. A shader that
// draws something else goes on this list, with what it draws.

use std::path::{Path, PathBuf};

// From the root of the repository.
const SHADERS: [(&str, &str); 7] = [
    ("Library/simple-paint/Shaders/SimplePaint.hlsl", "3D models, painted with SimplePaint"),
    ("Library/simple-paint/Shaders/SimplePaintCore.hlsli", "SimplePaint's math, which SimplePaint.hlsl includes"),
    ("Library/simple-paint/Shaders/Unlit.hlsl", "3D models that aren't painted, unlit"),
    ("Library/gui-1/Shaders/Interface.hlsl", "the interface's shapes and glyphs"),
    ("Library/gui-2/Shaders/Pixels.hlsl", "Library/gui-2's pixel font glyphs and rectangles, in whole pixels"),
    ("Library/antialiasing/Shaders/Sprite.hlsl", "sprites of pixel art anywhere between pixels, like Library/gui-2's pointer"),
    ("Program/mesh-modeler/Shaders/Overlay.hlsl", "the modeler's overlay of edges, dots, tints and grid over its mesh"),
];
const EXTENSIONS: [&str; 6] = ["hlsl", "hlsli", "fx", "fxh", "glsl", "wgsl"];

// Folders whose names start with a period have Git's own files, and worktrees.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().unwrap().is_dir() {
            if !name.starts_with('.') && !["target", "bin", "obj"].contains(&name.as_str()) {
                files(&path, found);
            }
        } else {
            found.push(path);
        }
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let mut found = Vec::new();
    files(&root, &mut found);
    let relative = |path: &Path| path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");

    let mut shaders: Vec<String> = found
        .iter()
        .filter(|path| path.extension().is_some_and(|extension| EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str())))
        .map(|path| relative(path))
        .collect();
    shaders.sort();
    let mut listed: Vec<String> = SHADERS.iter().map(|(path, _)| path.to_string()).collect();
    listed.sort();
    assert_eq!(
        shaders, listed,
        "the shaders aren't the ones listed. Every 3D model is drawn with SimplePaint.hlsl or Unlit.hlsl"
    );

    // A pixel shader's output, written into Rust instead of a shader file.
    let output = ["SV_", "TARGET"].concat();
    let this = Path::new(file!()).file_name().unwrap();
    for path in found.iter().filter(|path| path.extension().is_some_and(|extension| extension == "rs") && path.file_name() != Some(this)) {
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).to_uppercase();
        assert!(!text.contains(&output), "{} has a shader in it", relative(path));
    }
    println!("The repository's {} shaders are the ones listed, and no Rust has one in it.", shaders.len());
}
