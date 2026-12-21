# PolygonMesh

The geometry of a polygon mesh modeler, like Blender's edit mode, without an interface or a GPU: a
mesh of polygons, its topology, selections, primitives, a modeler's edits, Catmull-Clark
subdivision, triangles for [SimplePaint](../simple-paint/README.md), picking, and files.

```rust
use polygon_mesh::{Shading, primitives};
use std::path::Path;

let mut mesh = primitives::cube(2.0);
let top = mesh.extrude_faces([3]);
mesh.translate(top.vertices.iter().copied(), [0.0, 1.0, 0.0]);
let surface = mesh.catmull_clark(2);
let triangles = surface.mesh.triangulate(Shading::Smooth { angle: 0.5 });
simple_paint::validate_mesh(&triangles.vertices, &triangles.indices, mesh.material_count())?;
let picked = surface.ray_cast([0.0, 5.0, 0.0], [0.0, -1.0, 0.0]).map(|hit| hit.face);
mesh.save(Path::new("Mesh.json"))?;
```

- Faces go counterclockwise when seen from their front.
- Edges are the faces' sides, so there are no edges without faces. Where Blender would leave one,
  like after `delete_only_faces`, only its vertices stay.
- Element numbers aren't stable across edits that change topology. Each edit returns the selection
  that results.
- Meshes don't need to be manifolds: an edge can have any number of faces.
- Extruded vertices start where the ones that they're copied from are, so a modeler then moves the
  selection that the edit returns.

## Files

`save` and `load` keep all of a mesh in JSON:

```json
{
  "Positions": [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0.5]
  ],
  "Faces": [
    [0, 1, 2]
  ],
  "Materials": [2],
  "Creases": [
    [0, 1, 2.5]
  ]
}
```

| Member      | What it has                                                                                                  |
| ----------- | ------------------------------------------------------------------------------------------------------------ |
| `Positions` | Each vertex's X, Y and Z                                                                                     |
| `Faces`     | Each face's vertices, by their places in `Positions` from 0, counterclockwise when seen from the front       |
| `Materials` | Each face's material, a whole number from 0. It can be left out, for all 0                                   |
| `Creases`   | Each creased edge's two vertices and its sharpness, more than 0 and at most 10. It can be left out, for none |

`to_obj` gives the mesh as Wavefront OBJ, for other programs, without its creases.
