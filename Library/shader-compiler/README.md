# ShaderCompiler

Compiles HLSL to DXIL with `dxc.exe` from the newest installed Windows SDK, for build scripts and
tests. A crate's `build.rs` calls `build_vertex_and_pixel`, and the crate embeds the DXIL from
`OUT_DIR` with `include_bytes!`.
