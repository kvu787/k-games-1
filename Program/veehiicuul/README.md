# Veehiicuul

A racing game seen from above, and the editors of its scenes and vehicles, on
[Library/gui-1](../../Library/gui-1/README.md). Drive a car around a track without touching the
road's edges, which put it back at the start.

## Run

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.

## Play

The player pushes the car toward where they want it to go, and it always faces the way it moves.
While the brake is on, the push does nothing.

| Gamepad               | Keyboard               | Does                                                           |
| --------------------- | ---------------------- | -------------------------------------------------------------- |
| Right stick           | Arrows or WASD         | Pushes the car toward where it points on the screen            |
| Left trigger          | Space                  | Brakes                                                         |
| D-pad left and right  | Q and E                | The previous and the next vehicle                              |
| D-pad down and up     | PageDown and PageUp    | The previous and the next scene                                |
| X                     | R                      | Puts the car back at the start                                 |
| Menu                  | C                      | Switches between the fixed camera and one that follows the car |
| RB and the left stick | The wheel, on the view | Zooms                                                          |
| Y                     | Home                   | Zooms back to the camera's own height                          |
| View                  | F2                     | Hides or shows the card                                        |

## Make a level

Model vehicles and decorations in Blender, and export each with File > Export > glTF 2.0, as a
`.glb` with Y up and modifiers applied, into `Models`. A model's origin is its pivot, on the
ground, and it faces -Y in Blender, which is +Z here. Each of its materials is a slot for a
SimplePaint material: the one in the material's custom property `SimplePaint`, in
[PaintSettings](../../Library/paint-settings/README.md)' format, or else one with its base color.

The tabs edit the rest:

| Tab      | What it edits                                                                                                   |
| -------- | --------------------------------------------------------------------------------------------------------------- |
| Scene    | Decorations, parked vehicles, the background, the cameras, and the paint of a model, everywhere it's used       |
| Terrain  | The hexels under the track, and their palette                                                                   |
| Track    | The curves of the road's outer edge and of the islands in it, the car's start, and the barriers                 |
| Vehicles | Each vehicle's model, acceleration, paint, and footprint, which is the rectangle that touches the track's edges |

Space and a drag pan the view, and the wheel zooms it. A color that's typed in takes effect with
Enter. `Ctrl+Z` and `Ctrl+Y` undo and redo, and `Ctrl+S` saves the files that changed.

## Files

Points are `[X, Z]` on the ground, in units, headings are in degrees from +Z toward +X, and colors
are sRGB, like `"#1CDA61"`.

| Path                 | What it has                                                                                                   |
| -------------------- | ------------------------------------------------------------------------------------------------------------- |
| `Models/<Name>.glb`  | A model from Blender. [Library/meshes](../../Library/meshes/README.md) builds its car from `SlopeCar.glb` too |
| `Models/<Name>.json` | The model's paint: a SimplePaint material for some of its slots, by name                                      |
| `Vehicles.json`      | The vehicles, in the order that the controls go through them. A vehicle's `Paint` goes over its model's       |
| `Scenes/<Name>.json` | A scene                                                                                                       |

A vehicle's `Acceleration` is in units per second per second, and it brakes at its `Reverse` rate.
Names of vehicles match without case.

In a scene:

- The `Terrain`'s `Rows` have a character for each hexel, from the axial coordinates of its `Origin`
  on: its color's index in the `Palette`, as 0 to 9, A to Z, then a to z, or `.` for none. `Size` is
  from a hexel's middle to its corners.
- The `Track`'s `Road` and `Islands` are the control points of closed uniform cubic B-splines, like
  Blender's cyclic NURBS curves with every weight 1, which pass near the points, not through them.
- `Camera` is the fixed camera, and `FollowHeight` the height of the view that follows the car. Play
  zooms between 2 and 300 units, so it shows a height past them as the nearest.

## Settings

`Settings.json` has the settings that every program has, and:

| Setting     | Value                                                                                                                                                                       |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Scene`     | The scene to start in                                                                                                                                                       |
| `Vehicle`   | The vehicle to start with                                                                                                                                                   |
| `Camera`    | `"Fixed"`, or `"Follow"`, which follows the car                                                                                                                             |
| `DeadZones` | The push's `Sideways` and `ForwardAndBack` dead zones, along the car, each `[inner, outer]`, from 0 to 1. A gamepad whose sticks drift at rest needs wider inner dead zones |

## Testing

```powershell
cargo test -p veehiicuul-tests
Program\RunInBackground\RunInBackground.ps1 veehiicuul --display <id> --all-scripts
```

# Design doc

Question: Figure out how to maintain a consistent representation for visual objects (car, cone, house, etc.) throughout the workflow

Question: Should different underlying stats always be visually distinguisable?
- Vice versa: Should different looking vehicles always imply different underlying stats?
- In previous versions of Veehiicuul and ZoomTracks, a vehicle had different stats depending on the
  track to make it easy to experiment with different vehicle physics without affecting the
  experience in all tracks
  - This shouldn't be done this version of Veehiicuul, meaning a single visually distinct vehicle
    should globally correspond to a consistent set of stats

## Simple paint

The simple paint shader needs to be available in all parts of the flow, which currently is Blender
and Veehiicuul which is written in Rust and DX12.

The canonical implementation of simple paint for Blender will be a Blender Python script that
generates the shader node graph for simple paint.

## Blender

- Model mesh in Blender
- Types of meshes
  - Single mesh object:
    - This is when you export a single mesh object in blender
    - To assign different colors to different faces, you must use blender material slots
    - In blender, it seems like you can have zero material slots, so I'll need to test glb this exports to
    - This can be made by joining multiple separate mesh objects together
      - Alternatively, you can keep the objects separate but under a single root
  - Single root, multiple objects
    - Can contain empty or mesh object types
  - In any case, the mesh must have a single "pivot point" to make it easy to work with on the Veehiicuul side
    - This means if you have multiple mesh objects you want to export, you need to parent them to an empty first
- When an object gets in the veehiicuul program boundary, edits should be limited to this:
  - Transform: Position, scale, rotation
  - Setting colors
  - Veehiicuul shouldn't support general mesh editing like adjusting vertex positions, editing mesh object hierarchy, or modeling new meshes
- To make adjustments easy, you should be able to color in a mesh on the Blender side or the Veehiicuul side

## Veehiicuul

- Hexel terrain editor
- Track builder
- Vehicle footprint creator
- Player

## Overall creation flow

- Create mesh objects for vehicles and decorations in Blender
- Color in objects in any part of the flow
- Create curves to represent the track, which automatically generates barriers
- Paint a hex grid that will be the terrain
- Arrange the hex grid, track, decorations, and vehicles in a scene

