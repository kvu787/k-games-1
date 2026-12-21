// Triangles for SimplePaint to draw. They pass simple_paint::validate_mesh for
// any mesh whose positions it accepts: triangles without area are left out, and
// a triangle whose smooth normals don't share a cone gets its own flat one.

use crate::Mesh;
use math::{Vector3, cross, dot, normalize, subtract};
use simple_paint::Vertex;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shading {
    Flat,
    // Smooth across edges whose faces meet at up to `angle` radians, and split
    // at creased, boundary and non-manifold ones.
    Smooth { angle: f32 },
}

// `faces` has the face that each triangle comes from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Triangles {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub faces: Vec<usize>,
}

// How far validate_mesh needs each normal to project onto the normalized sum of
// the three is 0.125. This asks a little more, so that rounding can't fail what
// passes here.
const CONE_PROJECTION: f64 = 0.13;

impl Mesh {
    pub fn triangulate(&self, shading: Shading) -> Triangles {
        let normals: Vec<Vector3> = (0..self.faces.len()).map(|face| self.face_normal(face)).collect();
        let mut first_corner = Vec::with_capacity(self.faces.len());
        let mut corners = 0;
        for face in &self.faces {
            first_corner.push(corners);
            corners += face.vertices.len();
        }
        // Each corner's normal, and the fan of corners that it shares a vertex
        // with.
        let (corner_normals, fans) = match shading {
            Shading::Flat => {
                let corner_normals = (0..self.faces.len())
                    .flat_map(|face| std::iter::repeat_n(normals[face], self.faces[face].vertices.len()))
                    .collect();
                (corner_normals, (0..corners).collect())
            }
            Shading::Smooth { angle } => {
                let fans = self.smooth_fans(&normals, &first_corner, corners, angle);
                let mut sums = vec![[0.0f64; 3]; corners];
                for (index, face) in self.faces.iter().enumerate() {
                    for place in 0..face.vertices.len() {
                        let weight = self.corner_angle(index, place) as f64;
                        let sum = &mut sums[fans[first_corner[index] + place]];
                        for axis in 0..3 {
                            sum[axis] += normals[index][axis] as f64 * weight;
                        }
                    }
                }
                let corner_normals: Vec<Vector3> =
                    fans.iter().map(|&fan| normalize(sums[fan].map(|s| s as f32))).collect();
                (corner_normals, fans)
            }
        };
        // Made as triangles first use them, as validate_mesh needs every vertex
        // to be used.
        let mut shared: HashMap<(usize, u32), u32> = HashMap::new();
        let mut triangles = Triangles::default();
        for (index, face) in self.faces.iter().enumerate() {
            for triangle in self.face_triangles(index) {
                let positions = triangle.map(|place| self.position(face.vertices[place]));
                let [a, b, c] = positions;
                let flat = normalize(cross(subtract(b, a), subtract(c, a)));
                if flat == [0.0; 3] {
                    continue;
                }
                let corners = triangle.map(|place| first_corner[index] + place);
                if share_cone(corners.map(|corner| corner_normals[corner])) {
                    for (corner, position) in corners.into_iter().zip(positions) {
                        let vertex = *shared.entry((fans[corner], face.material)).or_insert_with(|| {
                            let normal = corner_normals[corner];
                            triangles.vertices.push(Vertex { position, normal, material_index: face.material });
                            triangles.vertices.len() as u32 - 1
                        });
                        triangles.indices.push(vertex);
                    }
                } else {
                    // A face without area, or smooth normals too far apart.
                    for position in positions {
                        triangles.indices.push(triangles.vertices.len() as u32);
                        triangles.vertices.push(Vertex { position, normal: flat, material_index: face.material });
                    }
                }
                triangles.faces.push(index);
            }
        }
        triangles
    }

    // The fan that each corner is in, by the number of one of its corners:
    // corners at a vertex that are joined through smooth edges.
    fn smooth_fans(&self, normals: &[Vector3], first_corner: &[usize], corners: usize, angle: f32) -> Vec<usize> {
        let mut fans: Vec<usize> = (0..corners).collect();
        fn root(fans: &mut [usize], mut corner: usize) -> usize {
            while fans[corner] != corner {
                fans[corner] = fans[fans[corner]];
                corner = fans[corner];
            }
            corner
        }
        let limit = angle.cos() - 1.0e-6;
        let topology = self.topology();
        for edge in 0..topology.edges().len() {
            let &[first, second] = topology.edge_faces(edge) else {
                continue;
            };
            let smooth = !topology.is_non_manifold(edge)
                && self.crease(topology.edge(edge)) == 0.0
                && normals[first] != [0.0; 3]
                && normals[second] != [0.0; 3]
                && dot(normals[first], normals[second]) >= limit;
            if !smooth {
                continue;
            }
            for vertex in topology.edge(edge).vertices() {
                let corner = |face: usize| {
                    first_corner[face] + self.faces[face].vertices.iter().position(|&other| other == vertex).unwrap()
                };
                let (a, b) = (root(&mut fans, corner(first)), root(&mut fans, corner(second)));
                fans[a] = b;
            }
        }
        (0..corners).map(|corner| root(&mut fans, corner)).collect()
    }

    // In radians. It weighs the face's normal in the vertex's, as in Blender.
    fn corner_angle(&self, face: usize, place: usize) -> f32 {
        let vertices = &self.faces[face].vertices;
        let count = vertices.len();
        let position = self.position(vertices[place]);
        let previous = normalize(subtract(self.position(vertices[(place + count - 1) % count]), position));
        let next = normalize(subtract(self.position(vertices[(place + 1) % count]), position));
        dot(previous, next).clamp(-1.0, 1.0).acos()
    }

    // As places in the face's list of vertices, by ear clipping in the plane of
    // its normal. A face without a normal, or one that crosses itself, is cut
    // as well as it can be.
    pub fn face_triangles(&self, face: usize) -> Vec<[usize; 3]> {
        let vertices = &self.faces[face].vertices;
        let normal = self.face_area_vector(face);
        if vertices.len() == 3 {
            return vec![[0, 1, 2]];
        }
        // Axes in the plane whose cross product is the normal.
        let u = normalize(if normal[0].abs() > normal[1].abs() {
            [-normal[2], 0.0, normal[0]]
        } else {
            [0.0, normal[2], -normal[1]]
        });
        let v = normalize(cross(normal, u));
        let points: Vec<[f64; 2]> = vertices
            .iter()
            .map(|&vertex| {
                let position = self.position(vertex);
                [dot(position, u) as f64, dot(position, v) as f64]
            })
            .collect();
        ear_clip(&points)
    }
}

// validate_mesh's check, in the same arithmetic.
fn share_cone(normals: [Vector3; 3]) -> bool {
    let sum: [f64; 3] = std::array::from_fn(|axis| normals.iter().map(|normal| normal[axis] as f64).sum());
    let length = sum.iter().map(|s| s * s).sum::<f64>().sqrt();
    length > 0.0
        && normals.iter().all(|normal| {
            let projection: f64 = (0..3).map(|axis| normal[axis] as f64 * sum[axis]).sum();
            projection >= CONE_PROJECTION * length
        })
}

// Twice the triangle's signed area: positive when it's counterclockwise.
fn turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

// Ear clipping, for a counterclockwise polygon. One without an ear, which is
// degenerate or crosses itself, loses the corner that turns left most.
fn ear_clip(points: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let mut remaining: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2));
    while remaining.len() > 3 {
        let count = remaining.len();
        let corner = |place: usize| {
            [remaining[(place + count - 1) % count], remaining[place], remaining[(place + 1) % count]]
        };
        let is_ear = |place: usize| {
            let [a, b, c] = corner(place).map(|index| points[index]);
            turn(a, b, c) > 0.0
                && remaining.iter().all(|&other| {
                    let p = points[other];
                    [a, b, c].contains(&p) || turn(a, b, p) < 0.0 || turn(b, c, p) < 0.0 || turn(c, a, p) < 0.0
                })
        };
        let place = (0..count).find(|&place| is_ear(place)).unwrap_or_else(|| {
            (0..count)
                .max_by(|&first, &second| {
                    let [a, b, c] = corner(first).map(|index| points[index]);
                    let [d, e, f] = corner(second).map(|index| points[index]);
                    turn(a, b, c).total_cmp(&turn(d, e, f))
                })
                .unwrap()
        });
        triangles.push(corner(place));
        remaining.remove(place);
    }
    if remaining.len() == 3 {
        triangles.push([remaining[0], remaining[1], remaining[2]]);
    }
    triangles
}
