# Frame pacer

[Library/gui-2](../Library/gui-2/README.md)'s main loop paces its frames for G-SYNC. It starts each
frame a fixed time after DXGI's frame latency waitable object says that the last one got to the
screen, 7.70 ms on the 120 Hz displays here, which Windows says run at 119.998 Hz: the interval of
NVIDIA's cap for G-SYNC, 115 frames a second, less 0.9 ms, which the pacer counts as the longest
that a frame takes from its start to the screen, and 0.1 ms more. Each frame then gets to NVIDIA's
frame rate limiter a little before the limiter can let it go, and the limiter lets it go at its
interval, so frames come at the cap, and the input that each read is only a little older than it
could be. When the waitable signals is the only thing that changes from frame to frame. On
SpinningCarTest2, with Max Frame Rate and the pacer at 116, frames came 116.0 a second, and the
PerfBar's input latency was 5.3 ms, about 7.6 ms less than without the pacer. Every run starts
with it, and in every program on gui-2, `Ctrl+Shift+Alt+F9` switches to a pacer that NVIDIA's driver
does with NVIDIA Reflex's low latency mode, at the same cap, then to none, and back (see
[NVIDIA Reflex](#nvidia-reflex)). With Reflex's, at 115, the PerfBar's input latency was 4.8 to
4.9 ms, about 0.4 ms less than with this one. It needs G-SYNC, and the NVIDIA settings below, which
nothing checks.

## NVIDIA's settings

The pacer needs these settings in the NVIDIA Control Panel, for every program, where `R` is the
display's refresh rate in Hz as Windows says it is, not rounded: 119.998 for the 120 Hz displays
here. They're a prerequisite to running KGames (see the [README](../README.md#prerequisites)), which
KGames doesn't check:

| Page               | Setting          | Value                                         |
| ------------------ | ---------------- | --------------------------------------------- |
| Set up G-SYNC      | Enable G-SYNC    | On                                            |
| Manage 3D settings | Vertical sync    | On                                            |
| Manage 3D settings | Max Frame Rate   | `floor(R - R² / 3600)`: 115 FPS at 119.998 Hz |
| Manage 3D settings | Low Latency Mode | On                                            |

The measurements below were taken with these settings, but with Max Frame Rate and the pacer at 116:
the cap that the pacer took for these displays, from their rate rounded to 120 Hz, until it took `R`
unrounded. Its interval is 8.62 ms, against 8.70 ms at 115.

## Why frames wait

Two things can hold a frame back from the screen. With G-SYNC, the display waits in its vertical
blank until a frame comes, and starts a refresh for it at once, but it can't refresh more often
than its highest rate, 120 Hz on the displays here, so a frame that comes less than 8.33 ms after
the last refresh started waits for the display to be ready. And NVIDIA's Max Frame Rate holds each
frame until its interval after the last one was due to go, 8.70 ms at 115.

Without the pacer, gui-2's loop starts a frame as soon as DXGI can take another, which with a
maximum frame latency of 1 is as soon as the last one went to the screen. A frame takes far less
than that to draw, so the limiter holds it, about 8.3 ms on SpinningCarTest2, and its input is that
much older by the time that it shows: 12.8 ms on the PerfBar. Without Max Frame Rate, the display
held the frames instead, at 120 a second, and the latency was 18.4 ms.

With the pacer, a frame starts so that it gets to the limiter a little before the limiter can let
it go, and waits there only for the rest.

gui-2's frames always present with vertical sync. With NVIDIA's vertical sync on, the driver syncs
every flip whatever the program asks anyway: while gui-2's programs could switch their own off,
SpinningCarTest2's frames and latency were the same with it off, and no frame tore, so the switch
is gone.

## Timing from the screen

The loop presents a frame, then waits for DXGI's frame latency waitable object, waking for window
messages. It signals as the driver lets the frame go to the display, so the time that the wait ends
is when the frame got to the screen. `application/pacer.rs` then has the next frame start:

$$
t_{next} = t_{screen} + \frac{1}{C} - d_{worst} - g
$$

where `C` is the cap for G-SYNC with vertical sync, for a display at `R` Hz, that NVIDIA's Max Frame
Rate is set to: the cap that NVIDIA's Reflex and Ultra Low Latency modes are said to set, by a
formula that NVIDIA doesn't publish, rounded down to a whole number, as Max Frame Rate takes.
`d_worst` is 0.9 ms, which the pacer counts as the longest that a frame takes from its start to the
screen, and `g` is a grace of 0.1 ms:

$$
C = \left\lfloor R - \frac{R^2}{3600} \right\rfloor
$$

| Refresh rate | Cap      | Cap's interval | Refresh interval |
| ------------ | -------- | -------------- | ---------------- |
| 60 Hz        | 59       | 16.95 ms       | 16.67 ms         |
| 119.998 Hz   | 115      | 8.70 ms        | 8.33 ms          |
| 120 Hz       | 116      | 8.62 ms        | 8.33 ms          |
| 144 Hz       | 138      | 7.25 ms        | 6.94 ms          |
| 165 Hz       | 157      | 6.37 ms        | 6.06 ms          |
| 240 Hz       | 224      | 4.46 ms        | 4.17 ms          |

Only the 120 Hz displays here were measured. Rounded down, the cap leaves at least the margin below
the display's rate that the formula does: at 144 Hz, 138 frames a second come 0.30 ms more than a
refresh interval apart, and 139 would come 0.25 ms. The pacer takes `R` as Windows says it is, not
rounded: Windows says that the 120 Hz mode of the displays here runs at 119.998 Hz, for which the
formula gives 115.998, rounded down to 115. The rate of the mode's signal timing, 497.75 MHz over
2720 × 1525 pixels, 119.9976 Hz, gives 115 as well.

`d_worst` and `g` are constants, so in a run that isn't interrupted, `t_screen` is the only thing
that changes from frame to frame. NVIDIA's limiter holds a frame inside `Present`, and `Present`
returns as it lets the frame go: a frame that gets there early waits in `Present` for the rest. It
lets frames go on a fixed schedule, the cap's interval apart: each at its interval after the time
that the last one was due to go, not after the limiter let it go. Without the pacer, over 30 seconds
on 2026-12-12, its releases kept to a fixed 8.62 ms schedule, from 0.05 ms early to 0.33 ms late
(the 1st to 99th percentiles). A frame that it let go late got to the screen late as well, and the
next went on time, less than the interval after it: 4.5% of the frames came less than 8.5 ms after
the last, and 0.7% with the pacer. A frame that's slow, by however much, gets to the screen late,
and the next starts that much later, instead of being held. A frame's time is when it was due, not
the few microseconds later that it started.

The loop sleeps until 1.5 ms before a frame's time on a Windows 11 high-resolution waitable timer,
waking at once for window messages, then spins the rest on the clock alone, so that the frame starts
within a few microseconds of its time: on 2026-12-12, the timer woke up to 1.3 ms after its target,
and frames started 1 microsecond after their time (the median), and 0.07 ms or less for 99% of
them. Messages that come during the spin wait for the frame. When the loop handled messages as it
spun, with other threads keeping every core busy at normal priority, `PeekMessage`, called about
800 times a frame on the empty queue, took up to 2 ms, and a quarter of the frames were late, even
at the thread's highest priorities. Spinning on the clock alone, none were, in three runs with 20
seconds of busy cores each. Then it waits for the GPU to finish the last frame, and for DXGI to take
another, as it does without the pacer, but at a frame's time, both are ready: the wait is only a
backstop. Then the frame reads its input, and is drawn and presented. A frame that starts more than
0.25 ms after its time is late, whatever held it up, and the PerfBar's `Late` counts it. On
2026-12-12, 0 to 2 frames in 45 seconds were, with or without the busy cores.

The pacer starts again, with the next frame at once, as the window is restored after being
minimized, or resized. A change of the display's refresh rate makes a new pacer at the new rate's
cap.

The pacer paces every run in the foreground on a display whose refresh rate is known from its
start, and `Ctrl+Shift+Alt+F9` switches from it to [NVIDIA Reflex](#nvidia-reflex)'s, then to none,
and back. The frame that it's pressed in has started already, so the new one starts the next, but
the PerfBar says it from that frame: `Pacer` the pacer and the cap that it keeps frames to, like
`KGames 115.0` or `Reflex 115.0`, or `off`, as in a run that doesn't pace, like a scripted one or
one with `--no-activate`, and `Late` starts over. Without a pacer, the loop starts each frame as
soon as DXGI can take another, and NVIDIA's limiter holds it in `Present` until the cap lets it go.
Switched to again, this pacer starts again, with the next frame at once.

### While Windows composes the frames

The loop waits for the screen only while the display takes the window's frames directly, in an
independent flip or an overlay plane, as the PerfBar's ETW session says, or without it, while the
window has focus and fills its display. While Windows composes them, like for a few seconds after
Alt+Tab, it shows them at the display's fixed refreshes, and a frame gets to the screen at the next
one, whenever the driver let it go. Timed from those, frames came 94 a second. So the next frame is
then due the cap's interval after the last one's time instead, 115 a second.

A window in front of the program's on its display doesn't make Windows compose its frames, and
doesn't turn G-SYNC off by itself: the program losing focus does. On 2026-12-14, at 115, with a 300
by 200 window always on top over SpinningCarTest2 that didn't take focus, the frames kept G-SYNC,
115.0 a second. Once the program lost focus, to such a window that took it, or to a window on
another display that a click gave it to, the display still took the frames in an overlay plane, as
the PerfBar's ETW session and PresentMon both said, but without G-SYNC: PresentMon said
`SyncInterval` 1 without tearing, instead of 0 with it, and the PerfBar's `Flip` said `at refresh`
instead of `immediate`. The loop doesn't notice that, and timed the frames from the waitable as
before, and they came 60 to 79 a second, one or two refreshes apart, until the program had focus
again (see [What it doesn't do](#what-it-doesnt-do)). On 2026-12-12, at 116, the frames came 67 to
71 a second with a window always on top that had focus, or was meant not to: it was the same window
that, on 2026-12-14, took focus as it went on top.

### The worst frame time

0.9 ms is longer than most of SpinningCarTest2's frames take: from a frame's start to the waitable's
signal, without waiting in the limiter, took 0.64 ms (the median), 0.90 ms for the 95th percentile,
and 1.14 ms for the 99th, and 0.58, 0.77 and 0.93 ms on 2026-12-12, on another display. The
limiter starts its interval when a frame is due to go, which for one that got there on time is as
it lets it go, inside `Present`, before the waitable signals, so the time that the pacer leaves
before the limiter can let the next frame go has to cover the rest of the last frame's way to the
screen, and the next frame's way to `Present`. A frame that gets there after the limiter could let
it go comes later than the cap's interval after the last, by as much, and frames come under the
cap.

With a shorter worst frame time, more frames get there late. With a longer one, each frame waits in
the limiter longer, and its input is older by as much, and more of them come too soon for the
display (see
[Frames that come too soon for the display](#frames-that-come-too-soon-for-the-display)). Over two
runs of 30 seconds of each, with the 0.1 ms grace, with the latency for input that comes evenly,
from it to the frame's screen time, as the PerfBar's, and the share of frames whose `Present`
returned over 9 ms after the last one's, at least 0.38 ms later than the cap's interval. The input
latencies here, and in the sections below, are from when PresentTiming took screen times from the
driver's flip queue log, about 0.1 ms before PresentMon's, which it takes now, so the PerfBar now
says about 0.1 ms more (see [Results](#results)):

| Worst frame time | Next frame after the waitable | Frames a second  | Over 9 ms apart | Input latency   | Mid-refresh |
| ---------------- | ----------------------------- | ---------------- | --------------- | --------------- | ----------- |
| 0.5 ms           | 8.02 ms                       | 115.38 to 115.75 | 0.9% to 3.1%    | 4.79 to 4.84 ms | 0 to 2      |
| 0.8 ms           | 7.72 ms                       | 115.98 to 115.99 | 0.2%            | 5.06 ms         | 2 to 3      |
| 0.9 ms           | 7.62 ms                       | 116.00           | 0% to 0.1%      | 5.15 ms         | 4 to 7      |
| 1.0 ms           | 7.52 ms                       | 115.96 to 116.01 | 0.1% to 0.3%    | 5.25 to 5.26 ms | 3 to 6      |
| 1.1 ms           | 7.42 ms                       | 116.01           | 0.1%            | 5.35 to 5.36 ms | 8 to 14     |

0.9 ms is the shortest that kept frames at 116.00 a second in both runs, for 0.35 ms more input
latency than 0.5 ms. With 0.5 ms and no grace, frames came 113.6 a second, and with the frames due
to get to the limiter 0.1 ms after it could let them go, 112.0. A program whose frames take longer
than SpinningCarTest2's would need a longer worst frame time.

### Why the worst frame time is a constant

A pacer that learns how long frames take from the frames themselves feeds on itself once frames get
to the limiter early: the time that the limiter held a frame looks like a slower frame, so the next
starts sooner, and is held longer. Timed from the waitable, less the quickest that one of the last
8 frames took from its start to the screen, and 0.1 ms early, the limiter held 124 frames in a row
at the start of a run. 0.3 ms early, it held every frame, by about 8 ms, and the input latency was
11.4 ms. A constant can't do that.

### Frames that come too soon for the display

A frame that gets to the display while it's still scanning out the last one, less than a refresh
interval after the last refresh started, waits for the scanout's end, a fraction of a millisecond.
With NVIDIA's vertical sync on, it shouldn't tear, but the scan line can't show that: a flip that
tears and one that waits look the same in it. FrameTimes counts such a frame as mid-refresh.

Frames that waited in the limiter get there too soon in two ways. After the limiter lets a frame go
late, it lets the next go on its schedule, less than its interval later (see
[Timing from the screen](#timing-from-the-screen)). And now and then, a flip comes late: after the
limiter let the frame go and the GPU finished it, while the GPU's own scanout waits in its vertical
blank. So the flip is held on its way through Windows and NVIDIA's driver, which these measurements
can't tell apart, not by the display: with G-SYNC, the display starts a refresh as the GPU sends it
a frame. The limiter lets the next frame go on its schedule, whenever the late one got to the
screen. Without the pacer, whose frames wait about 8.2 ms in the limiter, 23 came mid-refresh in
30 seconds on 2026-12-12: 13 after a release that came late, 3 after a flip that came 0.6 to 0.8 ms
late, 3 during a stall of the whole computer, and 4 of the kind below.

With nothing else measuring, flips came 1.2 to 2.2 ms late on 2026-12-12, at most twice a minute, in
runs of any worst frame time, and once in two minutes with the pacer as it is. With PresentMon and a
scan-line logger running, a stall that held up the whole computer for about 9 ms came 30 seconds
after the program started, in every run, and in one, 4 flips in the next 0.3 seconds came 1.4 to
1.6 ms late. With the pacer, the frame after a late flip starts the fixed time after the late one
got to the screen, so it gets to the limiter after the limiter could let it go, isn't held there,
and gets to the display 8.1 to 8.3 ms after the late one, within 0.1 ms of its scanout's end: none
of them came mid-refresh.

With the pacer, the frames that came mid-refresh, about 5 a minute, came after neither. Their screen
times were 0.01 to 0.43 ms after the first line of a refresh that started too soon to be theirs, as
a frame's first line nearly always comes 0.3 ms or more after the GPU finishes it. So either that
refresh started without a new frame, or the screen time came late. Which isn't known.

### Other ways to time frames

With a test build, over 30 seconds of each:

| Design                                                  | Frames a second | Input latency   | Mid-refresh |
| ------------------------------------------------------- | --------------- | --------------- | ----------- |
| The pacer: 7.62 ms after the waitable                   | 116.0           | 5.15 ms         | 4 to 7      |
| 8.02 ms after the waitable                              | 115.0 to 115.8  | 4.79 to 4.92 ms | 0 to 2      |
| 8.02 ms after `Present` returns                         | 116.0           | 4.96 ms         | 9           |
| The last pacer: from the quickest of 8, 0.1 ms late     | 112.9           | 4.89 ms         | 1           |
| No pacer, only NVIDIA's limiter                         | 116.0           | 12.7 ms         | 20          |

Without the pacer, the input latency is the PerfBar's.

`Present` returns as the limiter lets a frame go, before the waitable signals, so timed from it,
frames get to the limiter sooner, and come at the cap. But they don't follow the display, and after
a late flip, they pile into it. With the same test build spinning in some frames between their input
and their present, over 15 seconds of each, the frames a second, and how many came mid-refresh:

| Design                          | 5 ms slower, 1 a second | 0.5 ms slower, every third |
| ------------------------------- | ----------------------- | -------------------------- |
| The pacer: 0.9 ms               | 115.2, 4                | 115.7, 3                   |
| 0.5 ms worst frame time         | 114.6, 0                | 113.2, 0                   |
| 0.7 ms worst frame time         | 115.1, 0                | 114.8, 2                   |
| 1.0 ms worst frame time         | 115.3, 16               | 115.9, 3                   |
| 8.02 ms after `Present` returns | 115.4, 45               | 114.9, 16                  |
| The last pacer                  | 112.2, 1                | 110.5, 0                   |
| No pacer                        | 116.0, 18               | 116.0, 12                  |

A paced frame after a slow one starts as much later, so a 5 ms slow frame each second costs about
0.8 frames a second, and with every third frame 0.5 ms slower, the frame after each slow one is
late by the part of it that the worst frame time doesn't cover. Without the pacer, frames wait about
8 ms in the limiter, which covers them, at 12.7 ms of input latency. With the slow frames, the
pacer's input latency was 5.25 ms and 5.19 ms.

## NVIDIA Reflex

`Ctrl+Shift+Alt+F9` switches from the pacer above to one that NVIDIA's driver does, with NVIDIA
Reflex's low latency mode, through NVIDIA Streamline 2.14.16, NVIDIA's own way into Reflex for
games, hooked by hand (see [Library/streamline](../Library/streamline/README.md)). A run that can
pace starts Streamline with its GPU, before its swap chain, which is then Streamline's proxy, whose
`Present` Streamline hooks. Until 2026-12-16, KGames called Reflex's functions in NVIDIA's driver
through NVAPI itself, without Streamline: the measurements of 2026-12-15 below are of that, and
[Streamline against NVAPI](#streamline-against-nvapi) compares the two. `application/reflex.rs` has
it pace the frames:

- While Reflex's pacer is switched on, Reflex's options, `slReflexSetOptions`, which set the
  driver's sleep mode, are low latency, at the same cap, `C`, with a frame limit of `1 / C` rounded
  up to a whole microsecond: 8,696 µs at 115, 114.995 frames a second, so that it never lets frames
  go sooner than Max Frame Rate would. It doesn't ask for boost, or for the driver to optimize with
  the markers. While another pacer is switched on, or none, Reflex is off, as it starts, so that the
  driver holds frames as it does without Reflex.
- Each frame waits for DXGI and the GPU, as without a pacer, then calls `slReflexSleep`, which calls
  the driver's `NvAPI_D3D_Sleep`, which holds the thread until the frame can start late enough that
  it doesn't wait for the limiter after it reads its input: the limiter's wait moves from `Present`,
  after the input, to the sleep, before it. The sleep comes after the wait for DXGI, so that the
  time from the sleep to `Present` that the driver sees is the frame's own, and not a wait for the
  last frame to get to the screen. Messages that come during the sleep wait for the frame, as during
  the pacer's spin.
- Then the frame says where it is with PC Latency's markers, `slPCLSetMarker`, with the frame's
  token, for a number that goes up by one a frame: `eSimulationStart` as the sleep ends, before the
  input, `eSimulationEnd` and `eRenderSubmitStart` once the input has done what it does, before the
  frame's first Direct3D call, `eRenderSubmitEnd` once its commands are on the GPU, and
  `ePresentStart` and `ePresentEnd` around `Present`. Streamline gives each to the driver, and to PC
  Latency Stats' ETW events, which tools like PresentMon read. PC Latency Stats' ping, a window
  message that it posts while such a tool measures, goes to the frame that reads its input next,
  which marks `ePCLatencyPing` after its sleep, as the ping most often comes during it, and before
  its input, which comes from GameInput then.

How the driver times each frame, NVIDIA doesn't publish. The loop doesn't know when the driver means
a frame to start, so the PerfBar's `Late` is `-`. If Streamline doesn't start, or on a GPU that
isn't NVIDIA's, for which Streamline has Reflex, but no low latency mode, Reflex's pacer doesn't
start, and while it's switched on, nothing paces the frames: the PerfBar says `Pacer = no Reflex`,
and a notice says why. So it is for the rest of the run if Streamline fails a call later.

On 2026-12-15, through NVAPI, with a swap chain in a window that's never shown, whose frames Windows
composed at the display's fixed 120 Hz, at a cap of 60, the driver held each frame about 16.2 ms in
its sleep, frames started 16.67 ms apart, and `Present` took about 0.2 ms. The driver said that it
kept the latency low from about the 20th frame, and its latency report, `NvAPI_D3D_GetLatency`, had
the last 64 frames' markers, numbered as the frames were, and each frame's in order. Without a swap
chain, its sleep returned at once. On 2026-12-16, both through NVAPI and through Streamline, frames
started 16.67 ms apart, but the sleep held each only 8.8 to 14.5 ms, and the loop waited 1.9 to 7.6
ms for DXGI before it, which takes the frame as the display's next refresh composes the hidden
window: where the frames land among the refreshes changes from run to run.

### Reflex's pacer against KGames'

On 2026-12-15, through NVAPI, on CVVNY2, with Max Frame Rate and the pacers at 115, SpinningCarTest2
in the foreground, a mouse moving in circles from `SendInput` 1000 times a second, and
`Ctrl+Shift+Alt+F9`, also from `SendInput`, switching between the pacers, over two or three runs of
15 seconds of each, with FrameTimes `--scan-line` and PresentMon 2.6.1, which lost events, and gave
no screen times. The input latency is the PerfBar's at each run's end:

| Pacer  | Frames a second | Between presents, 5th to 95th percentile | In `Present` (median) | Mid-refresh | Input latency     |
| ------ | --------------- | ---------------------------------------- | --------------------- | ----------- | ----------------- |
| KGames | 115.0           | 8.57 to 8.82 ms                          | 0.63 to 0.64 ms       | 0 to 5      | 5.27 to 5.30 ms   |
| Reflex | 115.0           | 8.67 to 8.72 ms                          | 0.19 ms               | 4 to 20     | 4.83 to 4.87 ms   |
| None   | 115.0           | 8.50 to 8.92 ms                          | 8.33 ms               | 18 to 30    | 12.99 to 13.02 ms |

In every run, the screen changed 8.70 ms apart (the median), never twice that, and the screen times
were 0.33 ms before the first line (0.29 to 0.36 ms for the 5th to 95th percentiles), of about
1,725 frames a run. NVIDIA's driver starts each frame later than KGames' pacer does, so it waits
less in `Present`, where NVIDIA's limiter holds it, for about 0.4 ms less input latency, and it
starts them more evenly. A build that logged each frame said that DXGI and the GPU were ready about
0.3 ms after the last frame's `Present` returned, the sleep then held the thread 8.13 ms (the
median), and a frame took 0.12 ms from the sleep's end to its `Present` call, as with the other
pacers. `NvAPI_D3D_GetSleepStatus` said that the driver kept the latency low on every frame of
Reflex's pacer, from the first after the switch, and on none of the others'.

With 24 threads keeping every core busy at normal priority, frames came 115.0 a second with each
pacer, and waited 0.13 ms in `Present` with Reflex's, and 0.70 ms with KGames', for 4.77 to 4.79 ms
of input latency, against 5.28 to 5.30 ms, and 13.01 ms without a pacer. Over 60 seconds of each,
Reflex's pacer's frames came 115.0 a second, the screen changed at most 9.21 ms apart, 9 of 6,897
frames came mid-refresh, and the input latency was 4.86 ms, and KGames' pacer's at most 10.06 ms
apart, 18 of 6,896 mid-refresh, at 5.30 ms. In a debug build, the D3D12 debug layer said nothing
as the pacers switched.

With a window always on top on the same display that took focus, so that the display took the
program's frames at its fixed 120 Hz, without G-SYNC, KGames' pacer's frames came 79.4 a second, as
in [While Windows composes the frames](#while-windows-composes-the-frames), but Reflex's came 115.0,
as did those without a pacer: the driver's sleep, like its limiter, keeps to the cap, whatever the
waitable says. With focus again, each was as before.

The PerfBar said the new pacer from each press, also after 11 presses in a row with Ctrl, Shift and
Alt held, which left KGames' pacer on, after 4 more, which left Reflex's, and after the window was
minimized and restored with Reflex's on, which stayed on, at 4.87 ms. `F9` alone switched nothing.
From KGames' pacer to Reflex's, the first frame waited 8.3 ms in the sleep, and presented 9.2 to
9.4 ms after the last, and the next at the cap. From none to KGames', the pacer's first frame
starts at once, and waits about 8.3 ms in `Present` for the limiter, as without a pacer, and the
next presents 16.1 to 16.5 ms after it, the pacer's time after the first got to the screen.

From Reflex's pacer to none, NVIDIA's limiter doesn't hold the frames in `Present` at once. NVIDIA's
`nvapi.h` says that once a program stops calling `NvAPI_D3D_Sleep`, the driver goes back to its own
sleep, in `Present`, only after several frames, and so it did. The first two frames without the
sleep presented 0.7 ms and 1.2 ms after the last with it, and the next 18 the display's refresh
interval apart, 8.33 ms, each waiting about 7.8 ms for DXGI, and 0.2 ms in `Present`. Then the
limiter held each 0.35 ms longer in `Present` than the last, the difference between the cap's
interval and the refresh interval, until 42 frames, 0.34 seconds, after the switch, it held them at
the cap. In the second after the switch, the PerfBar said 118.6 frames a second, and an input
latency that rose to 13.0 ms by 1.25 seconds after it, and never above: the frames meanwhile were
no later than without a pacer. `nvapi.h` recommends calling the sleep with low latency off too, for
Max Frame Rate to benefit from, and Streamline's guide asks programs to call the sleep and the
markers on every frame, for PC Latency Stats, but without a pacer, the loop is meant to leave
NVIDIA's limiter to hold frames in `Present`, and with KGames' pacer, to hold them as without
Reflex, so it calls them only while Reflex's pacer is switched on.

### Streamline against NVAPI

On 2026-12-16, on CVVNY2, as above, a release build of SpinningCarTest2 through NVAPI, as KGames was
on 2026-12-15, and one through Streamline, each of which logged each frame's times, ran in turns:
NVAPI, Streamline, Streamline, NVAPI, and so again, four runs of each, each with 12 seconds of
Reflex's pacer, KGames', none, and Reflex's again, with FrameTimes `--scan-line` and PresentMon
2.6.1. Between presents and in `Present` are PresentMon's, over all of a build's runs. The input
latency is the PerfBar's at each phase's end. CPU is the process's time, as a share of one core:

| Pacer  | Build      | Between presents, 5th to 95th percentile | In `Present` (median) | Mid-refresh | Input latency     | CPU |
| ------ | ---------- | ---------------------------------------- | --------------------- | ----------- | ----------------- | --- |
| Reflex | NVAPI      | 8.56 to 8.82 ms                          | 0.13 ms               | 0 to 20     | 4.88 to 4.95 ms   | 48% |
| Reflex | Streamline | 8.58 to 8.80 ms                          | 0.13 ms               | 1 to 34     | 4.79 to 4.95 ms   | 47% |
| KGames | NVAPI      | 8.59 to 8.80 ms                          | 0.66 ms               | 1 to 2      | 5.27 to 5.32 ms   | 30% |
| KGames | Streamline | 8.61 to 8.79 ms                          | 0.67 ms               | 1 to 2      | 5.29 to 5.34 ms   | 29% |
| None   | NVAPI      | 8.52 to 8.89 ms                          | 8.34 ms               | 15 to 21    | 12.99 to 13.03 ms | 14% |
| None   | Streamline | 8.55 to 8.86 ms                          | 8.36 ms               | 1 to 12     | 12.98 to 13.03 ms | 13% |

In every phase, frames came 115.0 a second, never one twice the median after the last, with the
screen times 0.34 to 0.36 ms before the first line, and Reflex's sleep held each about 8.1 ms (the
median) with either build. With 24 threads keeping every core busy, in two runs of each, the input
latency with Reflex's pacer was 4.82 ms and 4.82 ms through NVAPI, and 4.82 ms and 4.80 ms through
Streamline, and with KGames' pacer, 5.33 ms with each. Over 60 seconds of Reflex's pacer, the screen
changed at most 9.55 ms apart through NVAPI and 9.93 ms through Streamline, 13 and 14 of 6,897
frames came mid-refresh, and frames started 8.696 ms apart, with a standard deviation of 0.024 ms
through NVAPI and 0.030 ms through Streamline. From Reflex's pacer to none, each went as above: two
frames at once, then frames at the display's refresh interval. In the later runs below, one frame
came twice the median after the last in 4 phases through NVAPI and 1 through Streamline, each
waiting a refresh more for DXGI, 4 of them about 9.6 seconds after the switch to KGames' pacer, at
the same time in each run.

The time from the end of Reflex's sleep to the `Present` call was one of two lengths, about 0.12 ms
or about 0.22 ms, with either build: the longer in 57% to 70% of the frames of each run through
NVAPI, and in 2% to 60% through Streamline, depending on the run. The runs with the fewest long
frames had the least input latency, 4.79 and 4.80 ms. A build that logged the time around each of
Reflex's calls found the difference in none of them, but in the frame's draw and
`ExecuteCommandLists`: 70 µs or 200 µs while Reflex's low latency mode was on, with either build, 73
to 76 µs with KGames' pacer, and never long with every core busy, so it's the driver's, or the
CPU's. Over three runs of each, the median from the sleep's end to `Present` was 229.5 µs through
NVAPI and 228.7 µs through Streamline. Each marker took 0.3 to 1.7 µs (the median) through NVAPI,
and 0.5 to 1.8 µs through Streamline, except that in 1% to 2% of Streamline's frames, 0.2 to 0.45
seconds apart, `ePresentStart`'s took 100 to 180 µs, which NVAPI's did in 1 frame of 1,795. Called
in a loop, without frames, the sleep and a marker each took 0.3 µs through NVAPI and 0.4 µs through
Streamline.

PresentMon 2.6.1 `--track_pc_latency` got PC Latency Stats' events only through Streamline, as
NVAPI's markers go to the driver alone. Its PC latency, from the ping to the screen, was 4.77 ms and
5.17 ms (the median) over two runs of Reflex's pacer, whose PerfBar said 4.87 ms and 4.90 ms. Before
KGames marked the ping on the frame whose sleep it came during, which reads the input that came with
it, it marked it on the next frame, and PC latency was 12.96 ms, about a frame more than the
input's.

Streamline costs a little as the program starts, and while it runs, whichever pacer is switched on.
The window showed 390 to 472 ms after the program started, against 242 to 333 ms through NVAPI, as
Streamline checks NVIDIA's signatures on its DLLs, and loads them. The process had 14 MB more
working set and private memory, 113 MB against 99 MB, 4 to 5 more threads, about 155 more handles,
and 11 more modules. The CPU time was the same: 45% to 48% of a core with Reflex's pacer, 24% to 30%
with KGames', and 10% to 14% without a pacer. So the two drive the driver the same way: the same
sleep, the same frames, at the same input latency, and Streamline gives PC Latency Stats what tools
like PresentMon need, for about 140 ms more at the start, and 14 MB.

## Results

SpinningCarTest2 in the foreground on a laptop's RTX 5090, with NVIDIA's driver 621.47, on CVVNY2,
a 2560 × 1440 PA278QGV at 120 Hz over HDMI, with the NVIDIA settings above, Max Frame Rate at 116,
with a mouse moving in circles, while `F5` could still switch the pacer off, which it did for the
middle run. The frames and the screen times are FrameTimes `--scan-line`'s, the latency the
PerfBar's:

| Setup          | Seconds | Frames a second | Frame interval, median and maximum | Refreshes apart | Mid-refresh | Late | Input latency |
| -------------- | ------- | --------------- | ---------------------------------- | --------------- | ----------- | ---- | ------------- |
| Pacer on       | 15      | 116.0           | 8.62 ms, 9.42 ms                   | 8.62 ms         | 0           | 0    | 5.2 ms        |
| Pacer off      | 10      | 116.0           | 8.62 ms, 17.54 ms                  | 8.62 ms         | 5           | -    | 12.8 ms       |
| Pacer on again | 15      | 116.0           | 8.62 ms, 9.87 ms                   | 8.62 ms         | 0           | 0    | 5.2 ms        |

With the pacer, a mouse's readings come evenly through each 8.62 ms, so they wait for the next
frame's start 4.3 ms on average, and the frame reaches the screen about 0.9 ms after it starts, most
of it waiting in the limiter: 5.2 ms. Without the pacer, one frame came 17.54 ms after the last. In
every setup, the screen times were 0.45 ms before the first line of the refresh that showed them
(0.43 to 0.46 ms for the 5th to 95th percentiles), the rest of the vertical blank. A frame that came
mid-refresh waited for the scanout's end, a fraction of a millisecond, and didn't tear.

After Alt+Tab to a window on another display, the display still took the window's frames in an
overlay plane, and the pacer kept them to 116.0 a second, at 5.3 ms, and 116.0 a second, at 5.2 ms,
back with focus. That didn't hold on 2026-12-14: with focus on a window on another display, G-SYNC
was off for the program's frames, which came 64 to 74 a second (see
[While Windows composes the frames](#while-windows-composes-the-frames)). With the last pacer, which
timed the frames that Windows composes as this one does, Windows composed the window's frames with
it behind another, which came 116.0 a second, and switched back, its latency was 4.8 ms again.

The screen times and the latencies above are the driver's flip queue log's, which PresentTiming took
then. With PresentMon's, which it takes now, over three runs of 10 to 15 seconds each in the
foreground, frames came 116.0 a second, the screen times were 0.35 ms before the first line (0.30 to
0.38 ms for the 5th to 95th percentiles), and the input latency was 5.20 to 5.31 ms, against 0.45 ms
and 5.14 to 5.16 ms for the last build, run the same way right after.

Rechecked on 2026-12-12, on 9XH36C, another PA278QGV, at 120 Hz over DisplayPort, on GameInput
4.1.324, with a build that logged each frame's times, and with PresentMon 2.6.1 and a scan-line
logger that aren't KGames': over two runs of 60 seconds, frames came 115.99 to 116.01 a second,
`Present` returned 8.620 ms apart, the waitable signaled 0.06 ms after PresentMon's screen time, the
screen times were 0.31 to 0.33 ms before the first line (0.27 to 0.37 ms for the 5th to 95th
percentiles), and frames started 0.9 microseconds after their time (the median). For input that
comes evenly, the input latency to the screen was 5.25 ms, and 12.88 ms without the pacer.
FrameTimes `--scan-line`, over 15 seconds, said the same: 116.0 a second, the screen times 0.32 ms
before the first line, and none mid-refresh.

With a window on the same display in front of it that took focus, the display still took the frames
in an overlay plane, but without G-SYNC, at its fixed 120 Hz (see
[While Windows composes the frames](#while-windows-composes-the-frames)).

Rechecked on 2026-12-14, on 9XH36C, with Max Frame Rate and the pacer at 115, SpinningCarTest2
started with `HumanRun.cmd`, a mouse moving in circles from `SendInput` 1000 times a second, and
PresentMon 2.6.1, over runs of 20 to 60 seconds: frames came 115.00 to 115.01 a second, all in an
overlay plane with G-SYNC, the screen changed 8.69 ms apart (the median, and 8.53 to 8.89 ms for the
1st to 99th percentiles), and a frame waited 0.62 to 0.69 ms in `Present` (the median), where the
limiter holds it, and got to the screen 0.82 to 0.87 ms after its `Present` call. With every core
busy for 15 to 20 seconds, the same, but 8.52 to 8.95 ms for the 1st to 99th percentiles, 0.69 to
0.73 ms in `Present`, and 0.86 to 0.89 ms to the screen. The PerfBar said `Pacer = 115.0`,
`Flip = immediate`, `Late = 0`, now and then `1`, and an input latency of 5.24 to 5.52 ms.
FrameTimes `--scan-line` said 115.0 a second, 8.69 ms apart (the median), and the screen times 0.32
to 0.34 ms before the first line (0.30 to 0.38 ms for the 5th to 95th percentiles), with 1 of 2,260
frames mid-refresh over 20 seconds, and 2.5 to 3.3 in 1,000 over 40 and 60 seconds with every core
busy for 15 of them. Minimized for 3 seconds, the program presented nothing, and restored, it was
back at 115 a second with G-SYNC 0.12 to 0.13 seconds later. The pacer at 116, against Max Frame
Rate at 115, gave the same 115.01 a second, but each frame waited 0.08 ms longer in `Present`, and
got to the screen as much later.

Rechecked on 2026-12-15, on CVVNY2, a PA278QGV at 120 Hz over HDMI, with Max Frame Rate and the
pacer at 115, SpinningCarTest2 in the foreground, a mouse moving in circles from `SendInput` 1000
times a second, and `Ctrl+Shift+Alt+F9`, also from `SendInput`, switching the pacer off and on
again. Each run was 12 seconds of FrameTimes `--scan-line` and PresentMon 2.6.1, which, not run as
an administrator, gave the time in `Present` but not the screen times. The input latency is the
PerfBar's at each run's end:

| Setup          | Frames a second | Frame interval, median and maximum | Mid-refresh | In `Present` (median) | Late | Input latency |
| -------------- | --------------- | ---------------------------------- | ----------- | --------------------- | ---- | ------------- |
| Pacer on       | 114.8           | 8.69 ms, 14.39 ms                  | 23          | 0.55 ms               | 0    | 5.24 ms       |
| Pacer off      | 114.9           | 8.70 ms, 26.65 ms                  | 74          | 8.19 ms               | -    | 12.91 ms      |
| Pacer on again | 114.9           | 8.69 ms, 15.55 ms                  | 20          | 0.58 ms               | 0    | 5.31 ms       |

Without the pacer, each frame waited about 8 ms in `Present`, where NVIDIA's limiter holds it, and
its input as much longer. In every run, the screen times were 0.34 ms before the first line (0.30 to
0.38 ms for the 5th to 95th percentiles), and no two presents were more than 12 ms apart: the longest
frame intervals were on the screen's side. The PerfBar said `Pacer = off` and `Late = -` 150 ms
after each press that switched the pacer off, and `Pacer = 115.0` and `Late = 0` after each that
switched it on, after 11 presses in a row with Ctrl, Shift and Alt held, which left it off, and
after the window was minimized and restored while it was off. `F9` alone switched nothing.

## Checking it

The PerfBar says `Pacer = KGames 115.0`, `Flip = immediate`, and `Late = 0`, now and then `1`, also
while other programs keep every core busy, and an input latency of about 5.3 ms, about 7.6 ms less
than without the pacer. With Reflex's pacer, after `Ctrl+Shift+Alt+F9`, it says
`Pacer = Reflex 115.0`, `Late = -`, and an input latency of about 4.9 ms, about 0.4 ms less.
[FrameTimes](../Program/frame-times/README.md) measures a running program's frames, and with
`--scan-line`, checks its screen times against the display's scan line:

```powershell
cargo run --release -p frame-times -- spinning-car-test-2 --seconds 10 --scan-line Primary
```

With the pacer, the frames and the refreshes should both be 8.69 ms apart (the median), 115.0 a
second, and nearly every screen time at a refresh, 0.30 to 0.38 ms before its first line.

A script that tests a program with keys that it sends with `SendInput` should send one that the
program ignores first, like Shift: GameInput connects a keyboard for sent keys as the first one
comes, about 0.6 s later, and the program never reads that first key. With a mouse that `SendInput`
moves, the PerfBar says an input latency of 61 to 65 ms for the first second that it moves, then
about 5.3 ms.

## What it doesn't do

- **Checking NVIDIA's settings.** Nothing checks that G-SYNC is on, or the settings above. Without
  G-SYNC, frames wait for the display's fixed refreshes, and come unevenly.
- **Noticing G-SYNC going off as it runs.** While the program doesn't have focus, like while a
  window in front of it or on another display has it, the display takes the frames at its fixed
  refreshes, and the PerfBar's `Flip` says `at refresh`, but KGames' pacer still times them from
  the waitable, and they come 60 to 79 a second at 119.998 Hz (see
  [While Windows composes the frames](#while-windows-composes-the-frames)). With Reflex's pacer,
  or none, they come at the cap.
- **Max Frame Rate under the cap.** The pacer takes it that NVIDIA's limiter is at the cap, or off.
  At a lower one, like 100 at 120 Hz, the limiter would hold every frame.
- **Library/gui-1,** whose main loop is the same, without a pacer.
- **Reflex's sleep and markers in every frame,** which NVIDIA asks for, for PC Latency Stats: the
  other pacers' frames have none (see [NVIDIA Reflex](#nvidia-reflex)).

## The designs that it replaced

The first pacer timed each frame from when the waitable signaled, to start it a `FrameBudget`
before the display's next refresh, at the display's full rate. On G-SYNC at the display's full rate,
the signal, like PresentMon's screen time, came 3 to 7 ms before the display took the frame, as
NVIDIA's driver lets one flip go at most every refresh interval and reports each as it lets it go.
Its frames were timed from the wrong time, and at the full rate, they still waited for refreshes,
as with a fixed one. At the cap, the driver lets each frame go as it gets there, and the signal
says when.

The next started frames on a fixed schedule, at the cap, and then 0.15 ms a frame slower, at 114 a
second, and used the waitable only to start a frame later after a slow one. NVIDIA's limiter held
the frames after any that got to the screen late: at exactly the cap, after one present that got to
the screen 1.3 ms late, it held every later frame, by 1.3 ms at first, and by 0.1 ms less each
second, and at 114 a second, it held the 30 or so after a 5 ms slow frame.

The last had each frame get to the limiter 0.1 ms after the limiter could let it go: the cap's
interval and 0.1 ms after the waitable signaled, less the quickest that one of the last 8 frames
took from its start to the screen, which it learned as the program ran. The limiter didn't hold its
frames, but they came about 113 a second. Without the 0.1 ms, a present that came within about
0.1 ms of a refresh interval after the last frame got to the screen was sometimes held on its way to
the display, by about 1.4 ms: 1.5% of the frames, with a 5 ms slow frame each second. With frames
due to get to the limiter as it could let them go, on 2026-12-12, by a worst frame time of 0.25 ms,
and without the slow frames, 2 of about 7,000 were, by 1.2 and 2.0 ms.
