# RunInBackground

Builds one of the GUI programs in `Program`, opens it on one display without taking focus,
saves a screenshot of its window, and closes it. Or runs it with scripts of input, which test
it without your mouse and keyboard. It's how coding agents run the programs while you work in
other windows, or while your machine is locked, which works the same.

```powershell
Program\RunInBackground\RunInBackground.ps1 game-input-demo
Program\RunInBackground\RunInBackground.ps1 ui-showcase --display KXGR16 --keep-open
Program\RunInBackground\RunInBackground.ps1 ui-showcase --script Test\ui-showcase\Scripts\Sliders.json
Program\RunInBackground\RunInBackground.ps1 ui-showcase --all-scripts
```

The program opens with `--display`, `--no-activate` and `--no-input`, which every program built on
[Library/gui-1](../../Library/gui-1/README.md) or [Library/gui-2](../../Library/gui-2/README.md)
takes, so it opens beneath the other windows on that display, without taking focus, and typing in
the window that has focus stays there. It doesn't start GameInput, or the helper process that
GameInput starts to read keyboards and mice. A program on Library/gui-1 opens with `--vsync` too,
and those on Library/gui-2 always wait for vertical sync, so its frames come at most one a refresh,
and it waits between them instead of spinning, which keeps it light on the GPU and the CPU for
someone who's using the computer, like playing a game. Without focus, programs ignore all input. A run fails if the
program's window ever becomes the foreground window, which would mean that it took focus from you.
Windows reports every change of the foreground window to RunInBackground, so even one that lasts a
moment counts, and RunInBackground stops the program as soon as it does, so that it has focus for
as short a time as can be.

A run's `--vsync` turns vertical sync on even if a gui-1 program's Settings.json says
`"VerticalSync": false`. A run also starts a program on Library/gui-1 light, with `--theme Light`,
whatever its `Theme` setting says, so that its scripts and screenshots start the same way whatever
you set for yourself. `--arguments`, which come after it, can say otherwise, like
`--arguments "--theme Dark"`. Other programs don't get it: SpinningCarTest2, on Library/gui-2, has
no themes.

Scripts run on their own fixed clock, so their frames and expectations are the same with vertical
sync or without. `--no-vsync` runs a program on Library/gui-1 with `--no-vsync`, as fast as it can
draw, like for measuring frame times, which keeps a core and the GPU busy. It can't run one on
Library/gui-2, and says so. A script's `Ctrl+Shift+Alt+F10` in a gui-1 program switches vertical
sync as the user's would, so the program draws as fast as it can from then until the script
switches it back, or ends. The state's `VerticalSync` says which. It starts on, or off with
`--no-vsync`, and UiShowcase's `VerticalSync.json` expects it to start on.

RunInBackground runs [lightly](../RunLightly/README.md), and so do the build and the program that it
starts: only on the CPU's efficiency cores, at idle priority, with at most a third of the CPU's time.
So run it directly, not through RunLightly, in whose job it stops and says so.

The program runs in a job that ends it when RunInBackground exits, unless `--keep-open` says
to leave it running. So a run that's stopped partway, like by Ctrl+C or a coding agent's time
limit, doesn't leave it running on the display. A program that's kept open holds a handle to
RunLightly's job, which would otherwise end it with RunInBackground, so it keeps running with the
job's limits until it's stopped.

The script only runs `RunInBackground.cs`, a .NET file-based app, with `dotnet run`, which
builds it into its own cache first. It needs the .NET 10 SDK.

| Argument              | Value                                                                                                                            |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `<program>`           | The program to run, like `game-input-demo`: its folder in `Program`. Its exe has its package's name, like `game-input-demo.exe`  |
| `--display <id>`      | The identifier of the display to open on. `CVVNY2` by default                                                                    |
| `--seconds <seconds>` | How long the program runs before the screenshot. 3 by default                                                                    |
| `--screenshot <path>` | Where to save the screenshot, as a PNG. `target\RunInBackground\<program>.png` by default                                        |
| `--keep-open`         | Leaves the program running after the screenshot                                                                                  |
| `--debug-build`       | Builds with Cargo's dev profile, which turns on the D3D12 debug layer                                                            |
| `--no-vsync`          | Runs without vertical sync, drawing frames as fast as it can. Runs are vertically synced by default, and always on Library/gui-2 |
| `--script <path>`     | Runs the program with a script of input instead, and saves what it captures in `target\RunInBackground\<program>\<script>`       |
| `--all-scripts`       | Runs every script in `Test\<program>\Scripts`, one at a time                                                                     |
| `--timeout <seconds>` | How long a script may run before it fails. 60 by default                                                                         |
| `--arguments <text>`  | More arguments for the program, after the others, like `"--theme Dark"`                                                          |

The screenshot is of what the program draws in its window's client area. It comes
from `PrintWindow`, so it doesn't matter if other windows are in front of the program's. What
the program writes to standard output and standard error, like why it couldn't start, goes to
`target\RunInBackground\<program>Output.log` and `<program>Errors.log`.

## Scripts

A script run passes the program `--script` and `--output`, and the program takes its input
from the script instead of you, on a fixed clock, as
[Library/gui-1](../../Library/gui-1/README.md#testing) and
[Library/gui-2](../../Library/gui-2/README.md#testing) describe. It opens on the
display without taking focus, like any run, and exits after the last frame of the script's
input, like the release of a drag that's its last step. The run fails if the program exits with
an error, which includes expectations in the script that weren't met, if it runs past
`--timeout`, or if its window ever becomes the foreground window.

RunInBackground prints whether each script passed, and the frames it captured. Each script's
folder in `target\RunInBackground\<program>` has its captures, as `<name>.png`, the program's
state at each, as `<name>.json`, and `Output.log` and `Errors.log`. Files that the program
writes, like MeshModeler's models, go there too, not in the program's folder.
