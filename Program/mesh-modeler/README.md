# MeshModeler

A polygon mesh modeler, after Blender's edit mode, that can show the mesh subdivided by
Catmull-Clark. It paints faces with [SimplePaint](../../Library/simple-paint/README.md), or unlit,
in their paints' base colors. It's built on [Library/gui-1](../../Library/gui-1/README.md) and
[Library/polygon-mesh](../../Library/polygon-mesh/README.md).

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.

## Controls

The menus have every command, with its shortcut. In the view:

| Input         | Action                                                                        |
| ------------- | ----------------------------------------------------------------------------- |
| Click         | Selects the vertex, edge or face under the pointer, or nothing                |
| `Shift`+click | Adds it to the selection, or takes it away if it's selected                   |
| `Alt`+click   | Selects the edge loop through the nearest edge, or the face loop in face mode |
| Drag          | Selects what's in the box: `Shift` adds to the selection, `Ctrl` takes away   |
| Middle drag   | Orbits around the target; with `Shift`, pans                                  |
| Wheel         | Zooms at the pointer                                                          |
| Right-click   | Opens a menu of edits                                                         |

The Paint tool paints the faces that it drags over with the paint picked, and the Loop cut tool cuts
the loop across the edge that you click. `Esc` goes back to the Select tool.

Moving, rotating, scaling, insetting and extruding follow the pointer until you end them:

| Input              | Action                                                                   |
| ------------------ | ------------------------------------------------------------------------ |
| `X`, `Y`, `Z`      | Limits the edit to the axis, or frees it again; an inset has no axis     |
| `N`                | Limits it to the selection's normal, as an extrusion of faces starts     |
| `Ctrl`             | While held, snaps to 0.1, a rotation to 15 degrees, and an inset to 0.05 |
| Click, `Enter`     | Keeps it                                                                 |
| Right-click, `Esc` | Takes it back, with the extrusion that began it                          |

A click doesn't pick what the mesh hides, unless X-ray is on, but a box selects it. When the mesh is
subdivided, the smooth surface is what hides, and what faces are picked on.

## Files

Models are saved in `Models/<name>.json` in this folder, or in a script's output folder: a JSON
object with the `Mesh`, in PolygonMesh's format, and the `Paints`, each a `Name` and a `Paint` in
[Library/paint-settings](../../Library/paint-settings/README.md)'s format. Export OBJ writes the
positions and faces to `Models/<name>.obj`. Closing the window quits without asking to save changes.

## Testing

```powershell
cargo test -p mesh-modeler-tests
Program\RunInBackground\RunInBackground.ps1 mesh-modeler --display <id> --all-scripts
```

A script points at the view with `{ "Target": "View", "At": [x, y] }`, in fractions of it.
