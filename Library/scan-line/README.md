# ScanLine

When a display's refreshes start, on the performance counter, from where its scanout is: which line
it's on, and whether it's in the vertical blank, which `D3DKMTGetScanLine` reads from the GPU.
[FrameTimes](../../Program/frame-times/README.md#the-scan-line) checks a program's screen times
against them.

```rust
let sampler = scan_line::Sampler::start(display.monitor)?;
std::thread::sleep(Duration::from_secs(1));
let recording = sampler.stop();
for event in &recording.events {
    // event.edge is Edge::BlankStart or Edge::FirstLine, at event.time.
}
```

`ScanLine::open` opens the scan line of the display that shows an `HMONITOR`, like a
[Display](../displays/README.md)'s, and `read` reads it once. A `Sampler` reads it every 30
microseconds or so, on a thread of its own at `THREAD_PRIORITY_TIME_CRITICAL`, so that other
threads of the process don't hold it up, until `stop`, or until it's dropped. It keeps a core busy
all the while.

Between reads, it waits 20 microseconds without calling Windows, `READ_GAP_MICROSECONDS`. Reads
back to back hold up the presents of the process that makes them, though not another process's: as
SpinningCarTest2 read its own display's scan line so, while it presented 100 frames a second with
G-SYNC, a third of its frames were late, and the display refreshed at fixed times. A wait of even 5
microseconds lets the presents through.

## Edges

Each refresh scans out the display's lines from the top, and then waits in the vertical blank before
the next. `Edges` finds where that changes between two readings in a row. A reading read the scan
line at some time during its call, so the edge is somewhere from the first's call's start to the
second's end: at the time halfway, to within half that, its `uncertainty`:

| Edge         | Between readings                                                              |
| ------------ | ----------------------------------------------------------------------------- |
| `BlankStart` | The first in a line, the second in the vertical blank                         |
| `FirstLine`  | The first in the vertical blank, the second in a line, which starts a refresh |
| Both         | Both in lines, the second above the first, with the whole blank between       |

With a fixed refresh rate, refreshes start a refresh interval apart. With a variable refresh rate,
like G-SYNC's, the display waits in the vertical blank until a frame comes, up to its lowest rate's
interval, so a refresh starts when the frame does, and the blank is as long as the wait.

On a 2560 × 1440 monitor at 120 Hz, the scanout is in the vertical blank for 0.47 ms of each 8.33 ms
refresh, without a wait.
[Library/present-timing](../present-timing/README.md#screen-times-and-g-sync)'s screen times,
PresentMon's, are 0.30 to 0.38 ms before the first line of the refresh that shows the frame, about
0.1 ms after the display took it, at the blank's start, or as a wait ended.

A call takes about 9 microseconds, so with the wait between calls, most edges are known to within
20. But the call that would see a blank's start often takes 0.1 ms, held up by the display's
interrupt there, and every so often Windows holds up a call by 0.3 ms or more, so a reader of the
edges checks each one's uncertainty.
`refresh_intervals` gives the times between first lines in a row, of the refreshes whose first lines
are known well enough.

## Testing

```powershell
cargo test -p scan-line-tests
```

`Test/scan-line/tests/edges.rs` gives `Edges` made-up readings. `display.rs` reads the primary
display's real scan line for a quarter of a second, and checks that it refreshes at a rate between
24 Hz and 500 Hz, that nearly all of its first lines are known to within 50 microseconds, and its
edges to within 0.25 ms.
