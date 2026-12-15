# Reflex

NVIDIA Reflex's low latency mode for a Direct3D 12 device, through NVAPI, which NVIDIA's driver
installs as `nvapi64.dll` in System32. [Library/gui-2](../gui-2/README.md)'s frame pacer with
Reflex paces its frames with it (see [Documentation/FramePacer.md](../../Documentation/FramePacer.md#nvidia-reflex)).

## How it works

`nvapi64.dll` exports one function, `nvapi_QueryInterface`, which gives the address of each of
NVAPI's functions for its ID, from `nvapi_interface.h` in NVIDIA's
[NVAPI SDK](https://github.com/NVIDIA/nvapi), as the SDK's static library does. The library loads
the DLL from System32 alone, with `LoadLibraryExW` and `LOAD_LIBRARY_SEARCH_SYSTEM32`, so a DLL of
the same name beside the exe or in the current folder is never loaded instead, and calls
`NvAPI_Initialize`, once for the process, the first time that a `Reflex` is made. It never unloads
it. The structures are `nvapi.h`'s, which it packs to 8 bytes, as `repr(C)` lays them out on x64,
and each says its size and version in its first field, as `MAKE_NVAPI_VERSION` makes it, which the
driver checks:

| Function                     | ID           | What it does                                                  |
| ---------------------------- | ------------ | ------------------------------------------------------------- |
| `NvAPI_Initialize`           | `0x0150e828` | Starts NVAPI                                                  |
| `NvAPI_GetErrorMessage`      | `0x6c2d048c` | Names a status, like `NVAPI_NOT_SUPPORTED`                    |
| `NvAPI_D3D_SetSleepMode`     | `0xac1ca9e0` | Sets the device's sleep mode, `SleepMode`                     |
| `NvAPI_D3D_GetSleepStatus`   | `0xaef96ca1` | Says whether the driver keeps the device's latency low        |
| `NvAPI_D3D_Sleep`            | `0x852cd1d2` | Holds the thread until the next frame should start            |
| `NvAPI_D3D_SetLatencyMarker` | `0xd9984c05` | Says where a frame is, like the start of its simulation       |

`Reflex::new` fails, and says why, without NVIDIA's driver, or for a device that isn't NVIDIA's,
like WARP's, whose sleep status the driver doesn't give.

## Using it

The sleep mode lasts until it's set again, so it's set when it changes, not every frame.
`SleepMode::capped(rate)` keeps the latency low, at most `rate` frames a second, with the shortest
interval between frames that `minimum_interval_us` gives: `1 / rate` in whole microseconds, rounded
up, so that it's never faster, 8,696 µs at 115. It doesn't ask for boost, which runs the GPU at its
highest clocks whatever its load, or for the driver to optimize with the markers. `SleepMode::OFF`
switches it all off, as a device starts.

Once a program calls `Reflex::sleep`, it must call it once every frame, or after a few frames the
driver holds them where it would without it: in `Present`. A frame's first call is the sleep, then
its markers, in `Marker`'s order, with the frame's number, which only ever goes up:

1. `sleep`, which holds the thread until the frame should start.
2. `SimulationStart`, then the frame reads its input and does what it does.
3. `SimulationEnd`.
4. `RenderSubmitStart`, before the frame's first Direct3D call.
5. `RenderSubmitEnd`, after its last, before `Present`.
6. `PresentStart` and `PresentEnd`, right before and after `Present`.

The driver holds frames only for a device that presents them: with a swap chain, on 2026-12-15, at
a cap of 60, `sleep` held the thread about 16.2 ms a frame, `Present` took about 0.2 ms, and the
driver said that it kept the latency low from the 20th frame or so. Without one, `sleep` returned
at once, and it never said so.

## What it doesn't do

- **PC Latency stats.** NVIDIA asks games with Reflex to report the same markers in ETW events, the
  PCL Stats that NVIDIA's overlay and FrameView read, which this doesn't. The driver still gets
  them.
- **`NvAPI_D3D_GetLatency`,** the driver's report of each frame's times from the markers.
- **`INPUT_SAMPLE`,** a marker that NVIDIA's Reflex SDK no longer has, `TRIGGER_FLASH` and
  `PC_LATENCY_PING`, for NVIDIA's latency analyzer.
- **Frame generation's markers and out-of-band queues,** like `NvAPI_D3D12_SetAsyncFrameMarker`.

## Testing

`Test/reflex` tests the interval that a cap gives, and on the NVIDIA GPU that KGames needs, that the
driver takes the sleep mode, the sleep and the markers, and that WARP has no Reflex.
`Test/gui-2`'s `reflex.rs` has Reflex hold a real swap chain's frames, in a window that's never
shown.

## Layout

| Path         | Contents                                                          |
| ------------ | ----------------------------------------------------------------- |
| `src/lib.rs` | Loads NVAPI, its structures and functions, and `Reflex` over them |
