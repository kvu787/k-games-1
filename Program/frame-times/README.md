# FrameTimes

Measures another process's frame times, like a game's, for checking what something running next to
it does to it, like a build, as
[RunLightly](../RunLightly/README.md#checking-a-builds-effect-on-a-game) describes. It's a
console program, without a window: it reads the process's presents with
[Library/present-timing](../../Library/present-timing/README.md) for a while, and prints the
statistics of the times between its frames on the screen. With `--scan-line`, it also checks their
screen times against a display's refreshes (see [The scan line](#the-scan-line)).

```powershell
Program\RunLightly\RunLightly.ps1 cargo build --release --bin frame-times
target\release\frame-times.exe AceCombat8
target\release\frame-times.exe AceCombat8.exe --seconds 60
target\release\frame-times.exe 1234
target\release\frame-times.exe spinning-car-test-2 --scan-line Primary
```

Name the process by its exe's name, without regard to case and with or without `.exe`, or by its
ID. If more than one process has the name, FrameTimes lists their IDs, to name one by. It measures
for 10 seconds, or as many as `--seconds` says, and then prints something like:

```text
Measuring AceCombat8.exe, process 1234, for 10 seconds.

  Frames           1199
  Frames a second  119.9
  Mean             8.34 ms
  Median           8.33 ms
  99th percentile  10.12 ms
  Maximum          25.03 ms
  Stutters         3, frames over twice the median (16.67 ms)
  Present mode     Independent flip
```

| Line            | What it is                                                                                                                                             |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Frames          | How many frame times there are: one fewer than the presents that reached the screen                                                                    |
| Frames a second | The frames over the time from the first one on the screen to the last                                                                                  |
| Mean            | The frame times' mean                                                                                                                                  |
| Median          | The middle frame time, or halfway between the middle two                                                                                               |
| 99th percentile | The nearest rank's: the shortest frame time that 99% of them are at or under                                                                           |
| Maximum         | The longest frame time                                                                                                                                 |
| Stutters        | How many frames took more than twice the median, which shows as a hitch                                                                                |
| Present mode    | How most of the presents reached the screen, one of PresentTiming's present modes, like a composed flip, or a legacy flip in fullscreen exclusive mode |

A frame time is the time from one frame on the screen to the next: the difference between the screen
times of two presents in a row that reached the screen, which PresentTiming gives on the performance
counter, as PresentMon times them. A present that never reached the screen, like one that a newer
one replaced before the display took it, doesn't count. So a game that presents faster than the
display refreshes, without tearing, has the display's frame times, not its own.

The mean, the median and the frames a second say how fast the game runs. The 99th percentile, the
maximum and the stutters say how smoothly, and they're what something running next to it changes
first.

## The scan line

`--scan-line` names a display, by its identifier, which
[IdentifyDisplays](../identify-displays/README.md) prints, or `Primary`. While FrameTimes measures,
[Library/scan-line](../../Library/scan-line/README.md) reads where that display's scanout is as fast
as it can, which keeps a core busy, at a priority above the process's, so a game's frame times can
change. It finds when each refresh's vertical blank started and when its first line did, and checks
each screen time against the first line that follows it, and prints something like:

```text
  Refreshes        6895, 8.69 ms apart (median)
  At a refresh     6526, 0.34 ms before its first line (median), 0.31 to 0.38 ms (5th to 95th percentile)
  Mid-refresh      18
  Unchecked        354
```

| Line         | What it is                                                                                                                                                                                              |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Refreshes    | How many refreshes started while FrameTimes read the scan line, and the median time between them. With a variable refresh rate, like G-SYNC's, it's the frames' time, down to the display's lowest rate |
| At a refresh | Screen times in the vertical blank before a refresh's first line, where the display takes a frame without tearing, and how long before the first line they were                                         |
| Mid-refresh  | Screen times among a refresh's lines, after its first: a frame that tears, or a time that's wrong                                                                                                       |
| Unchecked    | Screen times next to an edge that the readings don't place well enough, when Windows held up the reads, or outside the refreshes that FrameTimes saw                                                    |

With vertical sync, every screen time is at a refresh, and it's the time from it to the first line
that's the same each time: the rest of the vertical blank, less the 0.1 ms or so that Windows takes
to hear that the display took the frame. On a 2560 × 1440 monitor at 120 Hz, that's 0.30 to 0.38 ms,
with G-SYNC or without. A screen time milliseconds before the refresh that showed its frame, like
PresentMon's with G-SYNC at the display's highest rate, which the NVIDIA settings that KGames needs
rule out (see
[Screen times and G-SYNC](../../Library/present-timing/README.md#screen-times-and-g-sync)), is
mid-refresh. Without vertical sync, frames that tear are mid-refresh too.

A blank's start is known to within 0.25 ms, as the display's interrupt there often holds up the
reading that would see it, and a first line to within 50 microseconds. A screen time up to 0.1 ms
before the blank's start, at the earliest that it can be, is at the refresh.

## Privileges

Reading the presents takes an ETW session, which needs the **Performance Log Users** group, or an
elevated administrator. Without either, FrameTimes says how to join the group, as
[Library/present-timing](../../Library/present-timing/README.md#privileges) does. A FrameTimes
that's stopped with `Ctrl+C` leaves its session running, until the next FrameTimes, or the next
program that reads its presents, stops it.

## Testing

```powershell
cargo test -p frame-times-tests
```

The tests in `Test/frame-times` give the statistics made-up presents, some of which never reached
the screen, and none at all, give the scan line's check made-up refreshes, and check the command
line and finding a process. They don't start an ETW session, or read a scan line.

## Layout

| Path          | Contents                                                                                                                                                   |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/main.rs` | Reads the command line, finds the process, and reads its presents for a while, and the display's scan line, with `--scan-line`                             |
| `src/lib.rs`  | The statistics, as functions of the presents, the scan line's check, the command line, finding a process, and the report, as a library that the tests test |
