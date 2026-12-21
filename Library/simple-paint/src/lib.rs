// SimplePaint colors 3D models from their normals relative to the camera.
// Specification.md defines it, and Usage.md explains how to use it.
//
// The facing-lobe and anchored color-curve mathematical construction is
// credited to Kevin Vu.

pub mod direct3d12;
mod geometry;
mod material;
pub mod orthographic;

pub use geometry::{PaintVertex, Vertex, validate_mesh};
pub use material::{GpuMaterial, INTERIOR_MAXIMUM, MARGIN, Material, Parameters, validate_parameters};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

// For compiling the shaders at run time. Build scripts get it from
// DEP_SIMPLE_PAINT_SHADERS instead.
pub const SHADER_DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), r"\Shaders");
