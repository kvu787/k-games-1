# SpinningCarTest2

A car moves back and forth at 8 units per second while it turns at 90 degrees per second, past a
sphere and a red cube, on green ground, seen by an orthographic camera. The car and the sphere
are painted with [SimplePaint](../../Library/simple-paint/README.md), and the ground and the cube
are each one color, unlit, as SimplePaint's
[unlit shader](../../Library/simple-paint/Usage.md#unlit-models) draws them. Every frame draws
all of it. It's built on [Library/gui-2](../../Library/gui-2/README.md), with Win32 and
Direct3D 12, ignores input without focus, and supports the one
[window setup](../../Library/gui-2/README.md#window-setup). The interface is in the exact pixel
style that [gui.aseprite](../../Library/gui-2/gui.aseprite) draws, and its only widgets are the
PerfBar and the card of text at the bottom left.

## Scene

| Part       | What it is                                                                                                                                                                                                                                                                                                                                                                                         |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Camera     | Orthographic, 5 units tall, from 1 to 20 units in front of it. It looks at the origin from 5 units away, 45 degrees above the horizon and 45 degrees from +Z toward +X                                                                                                                                                                                                                             |
| Car        | The car of Library/meshes, at a quarter of its size. It goes from the middle to X = 7, back to -7, and again, at 8 units per second, and turns at 90 degrees per second, by the time since the test started, so it keeps going while the window is minimized. `S` keeps it in the middle, facing +X                                                                                                |
| Sphere     | Radius 0.4, on the ground at X = 1.5 and Z = -1.5                                                                                                                                                                                                                                                                                                                                                  |
| Ground     | A plane 10 units along X and 5 along Z, at Y = 0                                                                                                                                                                                                                                                                                                                                                   |
| Cube       | 1 unit on each side, on the ground at Z = -1.5                                                                                                                                                                                                                                                                                                                                                     |
| Colors     | The ground and the cube are each one sRGB color, the C++ scene's, on every face, without lights. SimplePaint's unlit shader draws them                                                                                                                                                                                                                                                             |
| Background | #4c4c4c                                                                                                                                                                                                                                                                                                                                                                                            |
| Frames     | Through Library/gui-2's main loop, always with vertical sync. Its frame pacers keep frames to 115 a second on a display that Windows says runs at 119.998 Hz, like a 120 Hz PA278QGV, for the lowest latency (see [Documentation/FramePacer.md](../../Documentation/FramePacer.md)). KGames' pacer paces them as it starts, and `Ctrl+Shift+Alt+F9` switches to NVIDIA Reflex's, to none, and back |

Every frame draws the whole scene, with one depth buffer as big as the window: the ground and the
cube, in colors that are stored as they are, then the car and the sphere, whose linear colors are
encoded to sRGB. The view is as big as the window, and the card goes over it.

## Use

| Key  | Action                                                  |
| ---- | ------------------------------------------------------- |
| `F2` | Shows or hides the card at the bottom left              |
| `S`  | Keeps the car in the middle, facing +X, or lets it move |

The PerfBar's [buttons](../../Library/gui-2/README.md#buttons), at the top right, switch the
cursor's mode, and close the test. `Ctrl+Shift+Alt` with the wheel or a middle click changes the
[mouse sensitivity](../../Library/gui-2/README.md#mouse-sensitivity). `Ctrl+Shift+Alt+F9` switches
between the [frame pacers](../../Library/gui-2/README.md#input), from KGames' to NVIDIA Reflex's, to
none, and back, to compare the input latency with each: the PerfBar's `Pacer` says which, with its
cap, like `KGames 115.0` or `Reflex 115.0`, or `off`, from the frame that it's pressed in.

The card floats over the scene at the bottom left, 10 pixels from the window's edges, which the car
never crosses, and is as big as what it says, a line each: the test's name and what the scene
shows, the GPU, the display, whether the car moves, the keys, and what's wrong with
`Settings.json`, if anything. Each key does what it does on the frame that presses it.

```text
Spinning Car Test 2
A car moving at 8 units and turning at 90 degrees per second
GPU = NVIDIA GeForce RTX 5090 Laptop GPU
Display = CVVNY2 PA278QV
Car = Moving
F2 = Hide this
S = Stationary car
```

```powershell
cargo run --release
```

Or run `HumanRun.cmd`, which opens the test on the primary display. `--display` and
`--no-activate` work as in every program.

It needs G-SYNC, and NVIDIA's settings that the [README](../../README.md#prerequisites) says,
which it doesn't check. If it can't start, it says why, and `HumanRun.cmd` then waits for a key, so
that what it said stays on screen.

## Settings

`Settings.json` has the settings every program has, then a SimplePaint material for each part
of the car and for the sphere, in the format of
[Library/paint-settings](../../Library/paint-settings/README.md), and the sphere's resolution:

| Setting                        | Value                                                                                                            |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| `SimplePaintShader_Axles`      | The axles' material                                                                                              |
| `SimplePaintShader_Body`       | The body's material                                                                                              |
| `SimplePaintShader_Cabin`      | The cabin's material                                                                                             |
| `SimplePaintShader_Headlights` | The headlights' material                                                                                         |
| `SimplePaintShader_Wheels`     | The wheels' material                                                                                             |
| `SimplePaintShader_Sphere`     | The sphere's material                                                                                            |
| `Sphere`                       | `UResolution`, from 4 to 512 vertices around each ring, and `VResolution`, from 2 to 512 bands from pole to pole |

A setting that's wrong, like a material that SimplePaint rejects, keeps its default, and the
card says what's wrong with it. Tune a material in
[MeshModeler](../mesh-modeler/README.md), save the model, and copy the paint from its
`Models/<name>.json`.

## Testing

```powershell
cargo test -p spinning-car-test-2-tests
Program\RunInBackground\RunInBackground.ps1 spinning-car-test-2 --all-scripts
```

The tests in `Test/spinning-car-test-2` check, without a window, the car's path and turn, the
stationary car, what S, F2 and the window's focus do, that the card stays out of the car's path,
the settings file, and frames drawn offscreen with the GPU. `Test/meshes` checks that the car
mesh is what SimplePaint accepts. The scripts in `Test/spinning-car-test-2/Scripts` run the real
test on a fixed clock, as [Library/gui-2](../../Library/gui-2/README.md#testing) describes, and
check where the car is frame by frame, and what S, F2, the PerfBar's buttons, the mouse
sensitivity's shortcuts and the window's focus do. The state that scripts save and check has
`CarPosition`, `CarTurn`, `Stationary` and `TextShown`, and the interface's, whose widgets have
the card as `InfoCard`, of kind `Card`, its lines as `InfoCard/0`, `InfoCard/1` and so on, with
what each says as its `Label`, like `InfoCard/4`'s `Car = Moving`, and what's wrong with
`Settings.json` as `Notice/0`, `Notice/1` and so on.

## Layout

| Path                  | Contents                                                                                                   |
| --------------------- | ---------------------------------------------------------------------------------------------------------- |
| `src/main.rs`         | Runs the test with Library/gui-2                                                                           |
| `src/lib.rs`          | The test's parts, as a library that `Test/spinning-car-test-2` tests                                       |
| `src/spinning_car.rs` | The test as a `Program`: where the car is, the keys, and the state                                         |
| `src/controls.rs`     | What S does                                                                                                |
| `src/scene.rs`        | The objects and their colors, the camera and the animation                                                 |
| `src/settings.rs`     | The materials and the sphere's resolution, and their defaults                                              |
| `build.rs`            | Compiles SimplePaint's shaders for six materials, and its unlit one for the ground's and the cube's colors |
| `HumanRun.ps1`        | Builds the test and runs it on the primary display, for people to use                                      |
| `HumanRun.cmd`        | Runs `HumanRun.ps1`, for double-clicking in File Explorer                                                  |
| `Settings.json`       | The settings, which the test writes if it's missing                                                        |
