// Compiles HLSL to DXIL with dxc.exe from the newest installed Windows SDK.

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn find_dxc() -> PathBuf {
    let bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(&bin)
        .expect("Windows SDK not found")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join(r"x64\dxc.exe"))
        .filter(|path| path.exists())
        .collect();
    candidates.sort();
    candidates
        .pop()
        .expect("dxc.exe not found; install the Windows SDK")
}

// `arguments` go to dxc before the source, like ["-D", "COUNT=3", "-O3"]. Fails
// with what dxc wrote.
pub fn compile(
    source: &Path,
    entry_point: &str,
    profile: &str,
    arguments: &[&str],
    output: &Path,
) -> Result<(), String> {
    let result = Command::new(find_dxc())
        .args(["-T", profile, "-E", entry_point])
        .args(arguments)
        .arg("-Fo")
        .arg(output)
        .arg(source)
        .output()
        .map_err(|error| format!("failed to run dxc.exe: {error}"))?;
    if result.status.success() {
        Ok(())
    } else {
        Err(format!(
            "dxc.exe failed to compile {entry_point} in {}:\n{}{}",
            source.display(),
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ))
    }
}

// For build scripts. It covers the files that the shader includes from its
// folder.
pub fn rerun_if_changed(source: &Path) {
    let folder = source.parent().unwrap_or(source);
    println!("cargo::rerun-if-changed={}", folder.display());
}

// For build scripts: compiles VSMain and PSMain into `<name>Vertex.cso` and
// `<name>Pixel.cso` in OUT_DIR.
pub fn build_vertex_and_pixel(source: &Path, arguments: &[&str], name: &str) {
    rerun_if_changed(source);
    let output_directory = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (entry_point, profile, stage) in [("VSMain", "vs_6_0", "Vertex"), ("PSMain", "ps_6_0", "Pixel")] {
        let output = output_directory.join(format!("{name}{stage}.cso"));
        compile(source, entry_point, profile, arguments, &output).unwrap_or_else(|error| panic!("{error}"));
    }
}
