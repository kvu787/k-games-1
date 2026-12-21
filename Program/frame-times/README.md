# FrameTimes

Measures another process's frame times, like a game's while a build runs.

```powershell
Program\RunLightly\RunLightly.ps1 cargo build --release --bin frame-times
target\release\frame-times.exe AceCombat8
target\release\frame-times.exe 1234 --seconds 60
target\release\frame-times.exe spinning-car-test-2 --scan-line <display>
```

Name the process by its exe's name, with or without `.exe`, or by its ID. It needs the Performance
Log Users group, or an elevated administrator (see
[Library/present-timing](../../Library/present-timing/README.md#privileges)).

A frame time is the time between two presents in a row that reached the screen, as PresentMon times
them. So a game that presents faster than the display refreshes, without tearing, has the display's
frame times, not its own. The mean, the median and the frames a second say how fast the game runs.
The 99th percentile, the maximum and the stutters, frames over twice the median, say how smoothly.

## The scan line

`--scan-line <display>` also checks the screen times against the refreshes of a display, by its
identifier, which [IdentifyDisplays](../identify-displays/README.md) prints. It keeps a core busy,
at a priority above the process's, so a game's frame times can change.

| Line         | What it is                                                                                                                                      |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| At a refresh | Screen times in the vertical blank before a refresh, where the display takes a frame without tearing, and how long before its first line        |
| Mid-refresh  | Screen times among a refresh's lines: a frame that tears, or a [wrong time](../../Library/present-timing/README.md#screen-times-and-g-sync)     |
| Unchecked    | Screen times next to an edge that the readings don't place well enough, as when Windows held them up, or outside the refreshes that it measured |
