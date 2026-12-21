# Benchmarks

Times KGames' hot paths, and counts what they hold in memory.

```powershell
Program\RunLightly\RunLightly.ps1 cargo build --release -p benchmarks
Program\RunLightly\RunLightly.ps1 target\release\benchmarks.exe
target\release\benchmarks.exe --filter mesh --quick
```

| Argument          | What it does                                                  |
| ----------------- | ------------------------------------------------------------- |
| `--filter <text>` | Runs only the groups whose names have the text                |
| `--quick`         | Runs each benchmark for less time                             |
| `--json <path>`   | Writes the measurements, and what they were taken on, as JSON |
| `--list`          | Lists the groups instead of running them                      |

The minimum is what the work costs when nothing else is in the way, and the median is what it
usually costs. Through [RunLightly](../RunLightly/README.md), the times are a few times what the
performance cores would take, and the maximum shows the stops of its cap on CPU time. Run it
directly for the performance cores' times, when no game is running.

The `gpu` and `memory/gpu` groups use the fastest GPU, not the one that a window's monitor is wired
to. The other `memory` groups count the Rust heap, which leaves out what DirectWrite, Direct3D and
the driver allocate.
