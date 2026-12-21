# SpinningCarTest2

A car that moves and spins past a sphere, on [Library/gui-2](../../Library/gui-2/README.md).

## Scene

A car moves back and forth along X while it turns, past a sphere and a red cube, on green ground,
seen by an orthographic camera. The car and the sphere are painted with
[SimplePaint](../../Library/simple-paint/README.md), and the ground and the cube are each one unlit
color. A card of text floats at the bottom left, out of the car's path.

## Run

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.

| Key  | Action                                                  |
| ---- | ------------------------------------------------------- |
| `F2` | Shows or hides the card                                 |
| `S`  | Keeps the car in the middle, facing +X, or lets it move |

## Settings

`Settings.json` has the settings that every program has, and:

| Setting                    | Value                                                                                                                   |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `SimplePaintShader_<Part>` | The material of a part of the car, or of the sphere, in [PaintSettings](../../Library/paint-settings/README.md)' format |
| `Sphere`                   | `UResolution`, from 4 to 512 vertices around each ring, and `VResolution`, from 2 to 512 bands from pole to pole        |

To tune a material, paint it in [MeshModeler](../mesh-modeler/README.md), save the model, and copy
the paint from its `Models/<name>.json`.

## Testing

```powershell
cargo test -p spinning-car-test-2-tests
Program\RunInBackground\RunInBackground.ps1 spinning-car-test-2 --display <id> --all-scripts
```
