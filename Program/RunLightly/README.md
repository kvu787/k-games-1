# RunLightly

Runs a command, like a build or tests, so that it doesn't make a game that you're playing stutter.

```powershell
Program\RunLightly\RunLightly.ps1 cargo test --workspace
Program\RunLightly\RunLightly.ps1 cargo test -p present-timing-tests '--' --ignored
```

- Quote a `--`, which PowerShell otherwise takes for itself.
- Run it from PowerShell, or from another shell with `pwsh -Command`: `pwsh -File` splits an argument
  like `-name:value` in two.
- Give it `cargo` as the command, not a script that runs it: rustup's cargo puts itself in a job of
  its own, which RunLightly can't take it out of.
- Don't run [RunInBackground](../RunInBackground/README.md) through it, which runs itself lightly.

It exits with the command's exit code.

The command and every process that it starts run in a Windows job object: only on the CPU's
efficiency cores, at idle priority, with at most a share of its time, `KGAMES_LIGHT_CPU_PERCENT`, at
low I/O and memory priority, and in efficiency mode. They end when RunLightly does. Programs that draw
with [Library/graphics](../../Library/graphics/README.md#gpu-priority) also put their GPU work after
other processes'.

It can't limit Windows Defender's scans of what a build writes, or the last level cache and memory
bandwidth that all cores share. A Dev Drive, or an exclusion for the `target` folder, stops the scans.

## Checking a build's effect on a game

[FrameTimes](../frame-times/README.md) measures a game's frame times. Go somewhere in the game that
draws steadily, start a build that has work to do, and measure the game while it runs. Then measure it
again, in the same place, without the build:

```powershell
Program\RunLightly\RunLightly.ps1 cargo build --release --workspace --target-dir target\BuildCheck
target\release\frame-times.exe AceCombat8 --seconds 60
```
