# Description

This repo will contain some of the games I make.

I plan to develop the latest versions of Veehiicuul and Automatou in here.

# Motivation

This repo aims to minimize dependencies on things like game engines and UI frameworks like Unreal,
Unity, Godot, WPF, Dear ImGui, SDL, Electron, etc.

This decision was primarily motivated by my experience working with those dependencies, but here are a summary of the reasons:

- Agents are now good enough to help me handle the significantly increased learning and development burden of using lower-level APIs.
- Maintain precise control over window behavior, input latency, vsync behavior.
- Avoid memory performance issues and frametime spikes caused by garbage collection.
- Reduce annoying bugs and quirks caused by dependencies.
- Reduce opinionated workflows and fundamental design decisions that I don't like that are imposed by dependencies.
- Reduce maintenance burden, bugs, churn, etc introduced by new versions of dependencies that don't benefit my specific usage.
- Make it easier to configure a non-disruptive agent workflow.
- Make it easier to understand concepts and code that I am interested in and/or that are relevant to my usage.
- Achieve consistent frametimes of 0.5 milliseconds or less.
- Use a simple custom pixel font and GUI that is GPU-accelerated.
- Use a minimally buffered input-to-display pipeline to minimize input latency.
- Experiment with a primarily Rust stack.

# Prerequisites

Running KGames needs an NVIDIA GPU, for NVIDIA Reflex, which paces every frame of the programs on
[Library/gui-2](Library/gui-2/README.md), and without which they don't start. It also needs these
settings in the NVIDIA Control Panel, for every program, where `R` is the display's refresh rate in
Hz as Windows says it is, not rounded: 240 for the XG27UQDMS, 015JSG, that KGames is developed on.
KGames doesn't check them.

| Page               | Setting            | Value                                     |
| ------------------ | ------------------ | ----------------------------------------- |
| Set up G-SYNC      | Enable G-SYNC      | On                                        |
| Manage 3D settings | Monitor Technology | G-SYNC Compatible                         |
| Manage 3D settings | Vertical sync      | On                                        |
| Manage 3D settings | Max Frame Rate     | `floor(R - R² / 3600)`: 224 FPS at 240 Hz |
| Manage 3D settings | Low Latency Mode   | On                                        |

# References

- SDL 3
- Godot Engine
- Blender
- GLFW
- winit
- Bevy Engine
- iced
- DirectXTK12
- Mindustry

# Design

- Folders
  - Program: Contains things that are runnable.
  - Library: Contains things that aren't runnable and are shared.
  - Test: Contains all tests.
- GUI apps
  - If the window isn't focused, the app must ignore all input.
  - Use Win32, Rust, Direct3D 12, DirectWrite
  - Borderless fullscreen on a 3840 x 2160 display at 150% scale, the one window setup
  - No program has VSync of its own: the NVIDIA Control Panel's syncs every frame
  - Programs on Library/gui-2 pace every frame with NVIDIA Reflex, through NVIDIA Streamline, and
    don't run without it
  - Optimize for minimal input latency

GUI programs are built with [Library/gui-1](Library/gui-1/README.md), a user
interface library for Win32, Direct3D 12 and DirectWrite after Microsoft's Fluent 2 design system,
with WinUI 3's own colors and sizes but none of its animations: its main loop runs them, its widgets are their
controls, and they look and act like Windows 11's, in light or dark. [UiShowcase](Program/ui-showcase/README.md) shows every widget. GUI programs ignore
input without focus, including gamepads, and a click that gives a window focus does only that. The
library's README has the details, and the one window setup that programs support.
[Library/gui-2](Library/gui-2/README.md) is a second one, standalone, with few widgets so far, in
the exact pixel style that [gui.aseprite](Library/gui-2/gui.aseprite) draws, whole pixels in one
pixel font, black and white, which [SpinningCarTest2](Program/spinning-car-test-2/README.md) shows.

KGames was once rewritten in C++, to compare it with the Rust in performance and in the structure
of the code. KGames stayed in Rust, and the C++ is kept on the `cpp-rewrite` branch.

Programs read all input with GameInput 4.1.327, which you install once, from an elevated prompt:

```powershell
winget install --exact --id "Microsoft.GameInput" --source "winget" --version "4.1.327"
```

KGames doesn't build without it, and programs don't start without it.
[Library/game-input](Library/game-input/README.md) says how programs start it.

## Program

| Program                                                          | What it is                                                                                       |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| [Veehiicuul](Program/veehiicuul/README.md)                       | A racing game seen from above, and the editors of its levels                                     |
| [GameInputDemo](Program/game-input-demo/README.md)               | Shows what gamepads, keyboards and mice send through GameInput                                   |
| [MeshModeler](Program/mesh-modeler/README.md)                    | Models polygon meshes, subdivides them, and paints them with SimplePaint                         |
| [UiShowcase](Program/ui-showcase/README.md)                      | Shows every widget of the UI framework, and what input does to it                                |
| [SpinningCarTest2](Program/spinning-car-test-2/README.md)        | A car moving and spinning past a sphere, painted with SimplePaint                                |
| [GuiPrototype](Program/gui-prototype/README.md)                  | A much simpler GUI framework, built up a step at a time, that draws with Direct3D 12 every frame |
| [IdentifyDisplays](Program/identify-displays/README.md)          | Prints each display's identifier, for the programs' `--display`                                  |
| [RunInBackground](Program/RunInBackground/README.md)             | Runs a GUI program without taking focus, and screenshots it                                      |
| [RunLightly](Program/RunLightly/README.md)                       | Runs a command so that a game you're playing doesn't stutter                                     |
| [FrameTimes](Program/frame-times/README.md)                      | Measures another process's frame times, like a game's while a build runs                         |
| [Benchmarks](Program/benchmarks/README.md)                       | Times the hot paths: frames on the CPU and GPU, text, meshes, and more                           |
| [GenerateWindowsBindings](Program/generate-windows-bindings)     | Generates WindowsBindingsRaw's `src/bindings.rs` with windows-bindgen                            |
| [GenerateGameInputBindings](Program/generate-gameinput-bindings) | Generates GameInputBindingsRaw's `src/bindings.rs` from its `.rdl` files                         |

## Library

| Library                                                          | What it is                                                                                                  |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| [Gui1](Library/gui-1/README.md)                                  | The UI library, after Fluent 2: the window, input, text, widgets, the main loop, scripts and headless tests |
| [Gui2](Library/gui-2/README.md)                                  | A standalone pixel-exact UI library: the PerfBar, cards of text, the pixel font, the window and input       |
| [Graphics](Library/graphics/README.md)                           | Direct3D 12: the GPU, the low-latency swap chain, frames, and offscreen targets                             |
| [SimplePaint](Library/simple-paint/README.md)                    | The SimplePaint shader: its specification, Rust and HLSL                                                    |
| [Antialiasing](Library/antialiasing/README.md)                   | Draws pixel art anywhere between the screen's pixels, antialiased in linear light, like Gui2's pointer      |
| [GameInputBindingsRaw](Library/gameinput-bindings-raw/README.md) | GameInput 4.1.327's bindings, and `GameInput.lib` from its NuGet package                                    |
| [GameInput](Library/game-input/README.md)                        | Starts GameInput, once it has checked that GameInput 4.1.327's runtime is installed                         |
| [Displays](Library/displays/README.md)                           | Finds the displays, and gives each a lasting identifier                                                     |
| [PresentTiming](Library/present-timing/README.md)                | When each of a process's presents reached the screen, by PresentMon's rules                                 |
| [Streamline](Library/streamline/README.md)                       | NVIDIA Streamline 2.14.16, hooked by hand, for NVIDIA Reflex and PC Latency                                 |
| [ScanLine](Library/scan-line/README.md)                          | When a display's refreshes start, from where its scanout is                                                 |
| [Math](Library/math/README.md)                                   | Vectors and matrices, in DirectXMath's conventions                                                          |
| [Meshes](Library/meshes/README.md)                               | A UV sphere, a box, a plane and the car, for SimplePaint                                                    |
| [PolygonMesh](Library/polygon-mesh/README.md)                    | Polygon meshes: their edits, selections, Catmull-Clark subdivision, and files                               |
| [PaintSettings](Library/paint-settings/README.md)                | SimplePaint materials in JSON settings files                                                                |
| [Gltf](Library/gltf/README.md)                                   | Reads models from the .glb files that Blender exports                                                       |
| [Aseprite](Library/aseprite/README.md)                           | Reads the first frame of Aseprite's .aseprite files, with its visible layers flattened                      |
| [Json](Library/json/README.md)                                   | A JSON parser and writer                                                                                    |
| [ShaderCompiler](Library/shader-compiler/README.md)              | Compiles HLSL with the Windows SDK's `dxc.exe`, at build time                                               |
| [WindowsBindingsRaw](Library/windows-bindings-raw/README.md)     | The generated Windows API bindings that every crate shares, and nothing else                                |
| [WindowsApi](Library/windows-api/README.md)                      | What KGames adds to the Windows API bindings, like `check_handle` and `create`                              |

## Documentation

`Documentation` holds design notes for what isn't code yet, like
[VeehiicuulFly](Documentation/VeehiicuulFly.md), a flying game.

## Test

Each folder in `Test` tests the library or program of the same name. A GUI program's folder
also has `Scripts`, which run the real program with input from a script instead of yours, on a
fixed clock, without taking focus (see [RunInBackground](Program/RunInBackground/README.md#scripts)).
Every Rust package is in one Cargo workspace, whose `Cargo.lock` and `target` folder are at the
root.

```powershell
cargo build --release --workspace
cargo test --workspace
Program\RunInBackground\RunInBackground.ps1 ui-showcase --all-scripts
```

The GPU tests need a GPU with Shader Model 6.0, and run on WARP too. Scripts open the program
on display 015JSG unless `--display` names another.

## Editor setup

- This section explains how to setup Visual Studio Code and RustRover so that you can open any
  worktree in them simultaneously without causing issues.
- You don't need to configure VS Code because `.vscode\settings.json` sets
  `"rust-analyzer.cargo.targetDir": "target/VsCode"`, and `.vscode\settings.json` is checked into
  the Git repo.
- However, you do need to configure RustRover because it would be brittle and cumbersome to commit
  RustRover's configuration to the Git repo.
- For RustRover, do the following once:
  - Create a temporary project called `RustRoverTempProject` so you can open it and access the necessary settings stuff.
  - Access "File > New Projects Setup > Settings for New Projects... > Languages & Frameworks > Rust > Environment Variables"
  - Set this environment variable
    - Name = `CARGO_BUILD_BUILD_DIR`
    - Value = `{workspace-root}\target\RustRover`
  - RustRover persists this in `%AppData%\JetBrains\RustRover2026.3\options\project.default.xml`

VS Code with rust-analyzer and RustRover can have the repository, or any of its worktrees, open at
once. Each builds what its analysis needs, build scripts, proc macros and `cargo check`, in a
folder of its own, so that neither waits on the other's build, or on a `cargo test --workspace` in
`target`, nor rebuilds over it:

| Editor                  | Its folder         | Where it's set                          |
| ----------------------- | ------------------ | --------------------------------------- |
| VS Code (rust-analyzer) | `target/VsCode`    | `.vscode/settings.json`                 |
| RustRover               | `target/RustRover` | Settings > Rust > Environment variables |

The programs that their Run buttons build still go in `target`, like the terminal's.

RustRover keeps its settings in `.idea`, which Git leaves out, so its folder is yours to set:
`CARGO_BUILD_BUILD_DIR={workspace-root}\target\RustRover`. Set it once in File, New Projects Setup,
Settings for New Projects, which RustRover copies into each worktree the first time it opens it,
and once in each project that already has its `.idea`. It sets cargo's build folder, not its
target folder, because cargo fills in `{workspace-root}` itself, whichever folder RustRover starts
it in, where a relative `CARGO_TARGET_DIR` follows that folder.

# License

KGames is free software under the GNU General Public License, version 3 or (at your option) any
later version: GPL-3.0-or-later. [LICENSE.txt](LICENSE.txt) has its text.
