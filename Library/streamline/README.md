# Streamline

NVIDIA Reflex for a Direct3D 12 program through NVIDIA's
[Streamline](https://github.com/NVIDIA-RTX/Streamline) SDK 2.14.16, NVIDIA's own way into Reflex
for games, with its Reflex and PC Latency (PCL) plugins, hooked by hand.
[Library/graphics](../graphics/README.md) starts a session for a `Gpu` that asks for one, and
[Library/gui-2](../gui-2/README.md)'s `ReflexPacer` paces every frame of every program on it with
it: they don't run without it.

## What's in `bin`

The SDK's production DLLs, from `bin/x64` of
[`streamline-sdk-v2.14.16.zip`](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16),
each signed by NVIDIA, in Git LFS, and their licenses:

| File                 | Bytes   | What it is                                                        |
| -------------------- | ------- | ----------------------------------------------------------------- |
| `sl.interposer.dll`  | 652,928 | Streamline's API, `slInit` and the rest, and its proxies          |
| `sl.common.dll`      | 843,904 | The plugin that every other needs, which hooks `Present`          |
| `sl.reflex.dll`      | 388,736 | Reflex: its options, sleep and state, through NVAPI in the driver |
| `sl.pcl.dll`         | 360,064 | PC Latency: the markers, for the driver and for ETW               |
| `license.txt`        | 1,591   | Streamline's license, MIT                                         |
| `reflex.license.txt` | 20,504  | NVIDIA's license for the Reflex SDK that `sl.reflex.dll` is from  |

The DLLs need the Visual C++ 2015-2022 runtime, `MSVCP140.dll` and `VCRUNTIME140.dll`, which Rust
programs built for MSVC need too.

## How it works

Streamline sits between a program and DXGI and Direct3D 12. With hooking by hand, it sits only
where the program puts it, and the program never links `sl.interposer.lib`, which would put it
everywhere:

1. `Session::start` checks `sl.interposer.dll`'s signatures as NVIDIA asks, in `src/signature.rs`,
   a port of `sl::security::verifyEmbeddedSignature` from the SDK's `sl_security.h`: Windows'
   `WinVerifyTrust` checks its Authenticode signature, and the signature nested in it must have the
   public key that NVIDIA signs Streamline with. Then it loads the DLL, from its folder, with
   `LoadLibraryExW` and `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`, once for
   the process, and never unloads it, as Streamline's proxies run its code.
2. It calls `slInit` with `eUseManualHooking`, which loads the plugins from `bin` by its absolute
   path, from the crate's folder as Cargo gives it, after `sl.interposer.dll` checks each one's
   signature the same way, as it prints to standard output.
3. A program makes its DXGI factory and its device as it would without Streamline, and gives the
   device to `Session::set_d3d12_device`, which calls `slSetD3DDevice` and starts the plugins.
4. `Session::upgrade` gives Streamline's proxy for the factory and the device, with
   `slUpgradeInterface`. The proxy device's `CreateCommandQueue` gives a proxy queue, and the proxy
   factory's `CreateSwapChainForHwnd`, given the proxy queue, a proxy swap chain.
5. The program calls the proxies only for what Streamline hooks: a swap chain's `Present`,
   `GetBuffer`, `ResizeBuffers` and `GetCurrentBackBufferIndex`, and making command queues and swap
   chains. Everything else goes to the native objects, which `Session::native` gives, with
   `slGetNativeInterface`, like `ExecuteCommandLists` and the swap chain's waitable object.
6. Dropping the session calls `slShutdown`, which unloads the plugins, and must come before the
   program destroys its device and factory.

Streamline keeps one session for a process, with one device, so `Session::start` waits for the
process's last session to shut down: tests run on threads of their own.

`Session::start` asks for its plugins from `bin` and nowhere else: without `eAllowOTA`, Streamline
never downloads newer ones from NVIDIA's servers, and without `eLoadDownloadedPlugins`, it never
loads them, so every run has the same code. Without `eDisableCLStateTracking`, it would track
command lists' resource states for features that read resources, like DLSS, which Reflex doesn't.

Streamline's structures are in `src/sl.rs`, from its headers, which lay them out as `repr(C)` does
on x64, each with Streamline's `BaseStructure` first: its type, a GUID, and its version, which
Streamline checks. Its warnings and errors go to standard error, through its log callback, and an
error's message is in the next `Err` that a call gives.

## Using Reflex

`Session::reflex` gives `Reflex` once the device is set, from `slGetFeatureFunction`, which a
program can keep a clone of, for its frames: its calls fail once its session has shut down, as the
plugins that they're in are gone then.

| Function             | What it does                                                              |
| -------------------- | ------------------------------------------------------------------------- |
| `slReflexSetOptions` | Sets Reflex's mode and frame limit, `Options`, in the driver's sleep mode |
| `slReflexGetState`   | Says whether the GPU has the low latency mode, and the driver's reports   |
| `slReflexSleep`      | Holds the thread until the next frame should start                        |
| `slPCLSetMarker`     | Says where a frame is, to the driver and to PC Latency Stats' ETW         |
| `slPCLGetState`      | Gives the window message of PC Latency Stats' ping                        |
| `slGetNewFrameToken` | Gives the token that each call about a frame takes, for its index         |

`Options::capped(rate)` keeps the latency low, at most `rate` frames a second, with the shortest
interval between frames that `frame_limit_us` gives: `1 / rate` in whole microseconds, rounded up,
so that it's never faster, 4,465 µs at 224, with boost or without it, which keeps the GPU in its
highest power state (see [Library/gui-2](../gui-2/README.md#input-latency)), and without the
markers' optimization. A frame's calls come in `Marker`'s order, as with NVAPI (see
[Library/gui-2](../gui-2/README.md)).

Streamline has Reflex on every GPU: on one that isn't NVIDIA's, like WARP, `State`'s
`low_latency_available` is false, and the sleep and the markers only collect latency stats, as
NVIDIA asks programs to call them on every GPU.

## What it doesn't do

- **Every other feature,** like DLSS, and Vulkan and Direct3D 11.
- **PC Latency Stats' ping by its own thread.** The ping comes as a window message, which a program
  answers with `Marker::PcLatencyPing` on the frame that reads its input next.
- **Streamline's hooking by itself,** which `sl.interposer.lib` would do, and the development DLLs
  of the SDK, with their logging and overlay.

## Testing

`Test/streamline` tests the frame limit that a cap gives, Streamline's statuses' names, and, on the
NVIDIA GPU that KGames needs, that every DLL has NVIDIA's signature, that a session finds Reflex and
upgrades a factory, a device and its queue to proxies, that the driver takes the options, the sleep
and the markers, that sessions follow one another, and that WARP has no low latency mode.
`Test/graphics` tests a `Gpu` with a session, and `Test/gui-2`'s `reflex.rs` has Reflex hold the
frames of a real swap chain, Streamline's proxy, in a window that's never shown.

## Layout

| Path               | Contents                                                |
| ------------------ | ------------------------------------------------------- |
| `bin`              | Streamline's DLLs and their licenses                    |
| `src/lib.rs`       | Loads Streamline, and its `Session` and `Reflex`        |
| `src/signature.rs` | NVIDIA's check of a Streamline DLL's signatures         |
| `src/sl.rs`        | Streamline's structures and functions, from its headers |
