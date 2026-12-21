# RunLightly

Runs a command lightly, so that it doesn't make a game that you're playing stutter: builds, tests,
and RunInBackground, which runs through it. Coding agents run their builds and tests with it.

```powershell
Program\RunLightly\RunLightly.ps1 cargo test --workspace
Program\RunLightly\RunLightly.ps1 cargo build --release -p ui-showcase
```

The command is a program, by its name or its path, or anything else that PowerShell runs, like a
script or a cmdlet. It gets its arguments as it would if PowerShell ran it, like `-name:value`
whole, but for `--`, which PowerShell takes for itself, before RunLightly sees it, unless it's
quoted:

```powershell
Program\RunLightly\RunLightly.ps1 cargo test -p present-timing-tests '--' --ignored
```

Run it from PowerShell, or from another shell with `pwsh -Command`: `pwsh -File` reads an argument
like `-name:value` as two, `-name` and `value`, before RunLightly sees it. Its tests are in
[Test/run-lightly](../../Test/run-lightly).

It runs the command in a PowerShell process of its own (`RunLightlyInJob.ps1`), which puts itself
in a Windows job object first, so that the shell it's run from stays as it is. The job's limits hold
the command and every process that it starts, like Cargo's `rustc` and linker, which can't escape
them:

| Limit    | What it does                                                                                                                                       |
| -------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| Affinity | Only the CPU's efficiency cores                                                                                                                    |
| Priority | Idle: anything else that wants a core gets it first                                                                                                |
| CPU time | At most 33% of the whole CPU's, or `KGAMES_LIGHT_CPU_PERCENT`'s                                                                                    |
| Lifetime | The job's processes are killed when RunLightly ends, however that happens, unless one holds a handle to the job, by the name in `KGAMES_LIGHT_JOB` |

The efficiency cores leave the performance cores, where a game's threads run, to the game. On a
CPU whose cores are all alike, it takes all of them but a quarter. The cap on CPU time also leaves
a laptop's power to the game's cores. The lifetime limit means that a run that's stopped partway,
like by a coding agent's time limit, leaves no build running unseen. A program that
[RunInBackground](../RunInBackground/README.md) keeps open holds a handle to the job, so it keeps
running, with the limits, after RunInBackground ends.

Jobs can't hold the rest, so RunLightly sets it itself:

| Setting         | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| I/O priority    | Low, on itself, which its processes inherit: the game's reads and writes go first                                                                                                                                                                                                                                                                                                                                                                                                      |
| Memory priority | Low, the same way: when memory is short, the build's pages go before the game's                                                                                                                                                                                                                                                                                                                                                                                                        |
| Efficiency mode | On every process in the job, a few times a second, as processes don't inherit it: the efficiency cores run them at efficient clocks, and the chip's power budget stays with the game's cores (Task Manager shows the leaf)                                                                                                                                                                                                                                                             |
| Membership      | The command's process is made suspended, put in the job, and then let run, and a process whose parent is in the job but that Windows left out, like what a .NET process starts here, is put in within a quarter second, unless it's in a job of its own by then, as rustup's cargo is: so run cargo as the command, not from a script. Microsoft's documentation says that Windows puts them in, as the job allows no breakaway, but here it leaves out what PowerShell or .NET starts |
| GPU priority    | `KGAMES_GPU_PRIORITY=Idle` in the environment, which [Library/graphics](../../Library/graphics/README.md) reads: every process that draws, like a test or a test run of a program, puts its GPU work after other processes', like the game's frames                                                                                                                                                                                                                                    |

Cargo runs as many jobs as the cap is worth in cores, and tests run on as many threads
(`CARGO_BUILD_JOBS` and `RUST_TEST_THREADS`), instead of one for each efficiency core, so that the
work is steady rather than bursts that the cap stops, and the other efficiency cores stay free.

On an Intel Core Ultra 9 275HX, with 8 performance cores and 16 efficiency cores, a command
gets the 16 efficiency cores, and Cargo runs 8 jobs, a third of 24. Windows numbers that CPU's
cores with the two kinds mixed: its performance cores are logical processors 0, 1, 10 to 13, 22
and 23. RunLightly asks Windows each core's efficiency class instead of assuming an order.

Some Store apps' aliases in `%LOCALAPPDATA%\Microsoft\WindowsApps`, like `python.exe` and
`winget.exe`, start their program in a job of its own, which Windows won't let join RunLightly's.
RunLightly ends such a command before it runs, and says why: give it the program's own path
instead, like one outside WindowsApps that `Get-Command <name> -All` lists.

It turns off .NET's and MSBuild's build servers, which would otherwise run outside the job and
outlive it. It exits with the command's exit code, and says one that a byte can't hold in full,
like an access violation's `0xC0000005`, which shells and coding agents' tools often show as `5`,
or as a segmentation fault. Commands run slower than they would directly,
which is what a game that's running needs. Run from a command that's already in its job, it just
runs the command, which the job holds already. [RunInBackground](../RunInBackground/README.md)
runs itself lightly, so run it directly: in another RunLightly job, it stops and says so.

What it can't hold:

- **GPU time.** The GPU's scheduler puts the job's work after other processes', and can preempt
  it, but how finely depends on the GPU and its driver, so a game's frame can still wait a little
  behind one that's on the GPU. The programs' test runs draw small frames, at most one a refresh.
- **Windows Defender**, which scans every file that a build writes, in its own process. A Dev
  Drive, or an exclusion for the repository's `target` folder, stops that, and only you can set
  either.
- **The last level cache and memory bandwidth**, which every core shares.

## Checking a build's effect on a game

[FrameTimes](../frame-times/README.md) measures a game's frame times, which shows what a build does
to it. Build FrameTimes once, and go somewhere in the game that draws steadily, to stay in for both
runs. Start a build that has work to do, like the whole workspace into a new target folder, in one
terminal:

```powershell
Program\RunLightly\RunLightly.ps1 cargo build --release --workspace --target-dir target\BuildCheck
```

While it builds, measure the game in another:

```powershell
target\release\frame-times.exe AceCombat8 --seconds 60
```

Then measure the game again, in the same place, without the build, and compare the two. The 99th
percentile, the maximum and the stutters show the hitches that the build adds, more than the mean
does. Run FrameTimes directly, not through RunLightly, so that it reads the game's events as they
come, not at idle priority behind the build. Delete `target\BuildCheck` afterwards, so that the
next check builds everything again.
