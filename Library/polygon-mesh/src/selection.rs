// What's selected, in all three modes at once, as Blender keeps it: vertices
// select the edges and faces whose vertices are all selected, edges select
// their vertices and the faces whose edges all are, and faces select their
// edges and vertices.

use crate::{Edge, Mesh, Topology, mesh::average};
use math::Vector3;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectMode {
    Vertices,
    Edges,
    Faces,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub vertices: BTreeSet<u32>,
    pub edges: BTreeSet<Edge>,
    pub faces: BTreeSet<usize>,
}

impl Selection {
    pub fn new() -> Selection {
        Selection::default()
    }

    pub fn from_vertices(mesh: &Mesh, vertices: impl IntoIterator<Item = u32>) -> Selection {
        let count = mesh.positions.len();
        let vertices: BTreeSet<u32> = vertices.into_iter().filter(|&vertex| (vertex as usize) < count).collect();
        let mut selection = Selection { vertices, ..Selection::default() };
        for (index, face) in mesh.faces.iter().enumerate() {
            for edge in face.edges() {
                let [a, b] = edge.vertices();
                if selection.vertices.contains(&a) && selection.vertices.contains(&b) {
                    selection.edges.insert(edge);
                }
            }
            if face.vertices.iter().all(|vertex| selection.vertices.contains(vertex)) {
                selection.faces.insert(index);
            }
        }
        selection
    }

    pub fn from_edges(mesh: &Mesh, edges: impl IntoIterator<Item = Edge>) -> Selection {
        let existing = mesh.edges();
        let edges: BTreeSet<Edge> = edges.into_iter().filter(|edge| existing.contains(edge)).collect();
        let vertices = edges.iter().flat_map(|edge| edge.vertices()).collect();
        let faces = (0..mesh.faces.len())
            .filter(|&face| mesh.faces[face].edges().all(|edge| edges.contains(&edge)))
            .collect();
        Selection { vertices, edges, faces }
    }

    pub fn from_faces(mesh: &Mesh, faces: impl IntoIterator<Item = usize>) -> Selection {
        let faces: BTreeSet<usize> = faces.into_iter().filter(|&face| face < mesh.faces.len()).collect();
        let mut selection = Selection { faces, ..Selection::default() };
        for &face in &selection.faces {
            let face = &mesh.faces[face];
            selection.vertices.extend(&face.vertices);
            selection.edges.extend(face.edges());
        }
        selection
    }

    pub fn all(mesh: &Mesh) -> Selection {
        Selection::from_vertices(mesh, 0..mesh.positions.len() as u32)
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }

    // What switching to `mode` leaves: what's selected of the mode's own
    // elements, and what that selects.
    pub fn in_mode(&self, mesh: &Mesh, mode: SelectMode) -> Selection {
        match mode {
            SelectMode::Vertices => Selection::from_vertices(mesh, self.vertices.iter().copied()),
            SelectMode::Edges => Selection::from_edges(mesh, self.edges.iter().copied()),
            SelectMode::Faces => Selection::from_faces(mesh, self.faces.iter().copied()),
        }
    }

    pub fn inverted(&self, mesh: &Mesh, mode: SelectMode) -> Selection {
        match mode {
            SelectMode::Vertices => Selection::from_vertices(
                mesh,
                (0..mesh.positions.len() as u32).filter(|vertex| !self.vertices.contains(vertex)),
            ),
            SelectMode::Edges => {
                Selection::from_edges(mesh, mesh.edges().into_iter().filter(|edge| !self.edges.contains(edge)))
            }
            SelectMode::Faces => {
                Selection::from_faces(mesh, (0..mesh.faces.len()).filter(|face| !self.faces.contains(face)))
            }
        }
    }

    pub fn union(&self, other: &Selection, mesh: &Mesh, mode: SelectMode) -> Selection {
        let mut both = self.clone();
        both.vertices.extend(&other.vertices);
        both.edges.extend(&other.edges);
        both.faces.extend(&other.faces);
        both.in_mode(mesh, mode)
    }

    pub fn edge_loop(mesh: &Mesh, edge: Edge) -> Selection {
        Selection::from_edges(mesh, Topology::new(mesh).edge_loop(edge))
    }

    pub fn edge_ring(mesh: &Mesh, edge: Edge) -> Selection {
        Selection::from_edges(mesh, Topology::new(mesh).edge_ring(edge))
    }

    // The quads across the edge ring through an edge.
    pub fn face_loop(mesh: &Mesh, edge: Edge) -> Selection {
        Selection::from_faces(mesh, Topology::new(mesh).face_loop(edge))
    }

    // Blender's median point.
    pub fn center(&self, mesh: &Mesh) -> Option<Vector3> {
        average(self.vertices.iter().filter_map(|&vertex| mesh.positions.get(vertex as usize).copied()))
    }
}
