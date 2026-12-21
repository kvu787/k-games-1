// The geometry of a polygon mesh modeler, without an interface or a GPU.

mod cutting;
mod editing;
mod extrusion;
mod files;
mod mesh;
mod picking;
pub mod primitives;
mod selection;
mod subdivision;
mod topology;
mod triangulation;

pub use mesh::{Edge, Face, INFINITELY_SHARP, Mesh};
pub use picking::Hit;
pub use selection::{SelectMode, Selection};
pub use subdivision::SubdivisionSurface;
pub use topology::{Ring, Topology};
pub use triangulation::{Shading, Triangles};
