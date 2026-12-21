# Graphics

Direct3D 12 for KGames' programs: the GPU that draws, a swap chain paced for the lowest input
latency, frames to draw into, offscreen targets for tests, readback of what was drawn, PNGs, and the
helpers that every user of the device needs. [Library/gui-1](../gui-1/README.md)
draws its widgets with it, and programs draw their 3D views into the same frames, before the
widgets go on top.

| Type or function                                            | What it is                                                                                                                                 |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `Gpu`                                                       | The adapter, device, command queue and fence, and `run`, which records, runs and waits for setup work, like copying meshes into GPU memory |
| `Gpu::with_streamline`, `Gpu::reflex`                       | A Gpu with an NVIDIA Streamline session, and its Reflex                                                                                    |
| `AdapterChoice`                                             | The GPU that a monitor is an output of, the fastest one, or WARP                                                                           |
| `GpuPriority`, `set_gpu_priority`, `gpu_priority`           | Where the GPU's scheduler puts the process's work among other processes'                                                                   |
| `Presenter`                                                 | A window's swap chain, with `poll_ready`, `begin` and `present`                                                                            |
| `Frame`                                                     | What a frame draws into: its command list, its target, and two views of it                                                                 |
| `Offscreen`                                                 | A texture to draw frames into without a window, and read back or time                                                                      |
| `Readback`, `Image`                                         | A copy of a frame's pixels that the CPU reads                                                                                              |
| `write_png`                                                 | Writes an image as a PNG, with the Windows Imaging Component                                                                               |
| `DepthBuffer`                                               | A depth buffer as big as the frame, for 3D views                                                                                           |
| `GpuTimer`                                                  | Times spans of a frame's GPU work with timestamp queries, for benchmarks                                                                   |
| `UploadBuffer`                                              | A buffer in an upload heap that stays mapped                                                                                               |
| `DescriptorHeap`                                            | A descriptor heap and its descriptors' handles                                                                                             |
| `create_shader_texture`                                     | A texture of pixels for pixel shaders, copied to the GPU, and its view                                                                     |
| `create_buffer`, `create_texture`, `transition`, `bytecode` | The rest of the basics                                                                                                                     |

## Frames

Every frame's target is `TARGET_FORMAT`, 8-bit BGRA, with two views: `Frame::view`, which stores
colors as they are, for colors that are sRGB already, like the interface's and unlit 3D models', and
`Frame::srgb_view`, which encodes linear colors to sRGB, for 3D shading like SimplePaint's.
`DEPTH_FORMAT` is for 3D views' depth buffers. A frame's target is in the render target state while
its commands are recorded.

`Presenter::present` returns the fence value that the GPU signals once it has drawn the frame, which
a `Readback` of the frame reads after. When Present fails, it waits for the GPU to finish the frame
before it returns the error, so that what the frame's commands use, like a `Readback`'s buffer, can
go with the error, and the presenter waits for the frame before its own buffers go.
`Presenter::present_marked` does the same, and says where the frame is as it goes, a
`PresentStep`, for latency markers like [NVIDIA Reflex](../reflex/README.md)'s: its commands are on
the GPU, and right before and after its `Present` call.

## Pacing

The swap chain is a flip model one, with a frame latency waitable object and a maximum frame latency
of 1, so no frame waits behind another in DXGI's queue, and only one frame is on the GPU at a time.
`Presenter::poll_ready` says, without blocking, whether the GPU has finished the last frame and DXGI
can take another, so the main loop can keep handling messages while it waits, and read input only
once a frame can start. With vertical sync, which a presenter starts with, frames wait for the
display's refresh, and never tear. Without it, as with `"VerticalSync": false` in a gui-1 program's
Settings.json, or `--no-vsync`, frames present without waiting, and may tear: a frame can reach the
screen mid-refresh when Windows flips it straight there. There's no way between the two, of frames
that don't wait and don't tear either, and `Presenter::new` fails where Windows can't present frames
that tear. `Presenter::set_vsync` switches between the two from the next frame on, as
`Ctrl+Shift+Alt+F10` does in programs on [Library/gui-1](../gui-1/README.md). Programs on
[Library/gui-2](../gui-2/README.md) never switch it. DXGI's Alt+Enter, which would switch the
display's mode, is off. `Presenter::wait_ready` waits, without spinning, until the GPU finishes the
last frame or DXGI has room for another, a window message comes, or the time it's given passes,
whichever is first, in one `MsgWaitForMultipleObjects` on the frame latency waitable object and an
event that the GPU's fence sets, so that a long frame, like one at the GPU's idle priority behind a
game's, holds up neither the window's messages nor the main loop.

The GPU that draws is the one that the window's monitor is an output of: drawing with another would
add a copy between GPUs to every frame, and keep Windows from flipping frames straight to the screen.

## NVIDIA Streamline

`Gpu::with_streamline` starts an NVIDIA Streamline session before it makes the factory and the
device, for NVIDIA Reflex (see [Library/streamline](../streamline/README.md)), which
`Gpu::reflex` gives, and which Library/gui-2's frame pacer with Reflex paces frames with. Streamline
is hooked by hand: the Gpu's `factory`, `device` and `queue` are the program's own, and take all
its work, but the Gpu keeps Streamline's proxies for a factory, a device and a queue, which only
swap chains are made with, so a `Presenter`'s swap chain is Streamline's proxy, whose `Present`,
`ResizeBuffers`, `GetBuffer` and `GetCurrentBackBufferIndex` Streamline hooks. Its waitable object
and its maximum frame latency come from the native swap chain. As the Gpu drops, the proxies go,
then the session shuts down, before the device, the queue and the factory go, as NVIDIA asks.
Streamline has one session for a process at a time, so `with_streamline` waits for another Gpu's
session to end.

## GPU priority

Windows' job objects can't limit the GPU, so a process that must stay out of a game's way lowers
its own GPU scheduling priority. `Gpu::new` reads `KGAMES_GPU_PRIORITY`, which
[RunLightly](../../Program/RunLightly/README.md) sets to `Idle` for coding agents' tests and test
runs, and sets the process's priority before it creates the device, so the GPU's scheduler puts
the process's frames after other processes', like a game's. The other values are `BelowNormal`,
`Normal`, which is the default, `AboveNormal` and `High`; raising it above `Normal` needs a
privilege that only administrators have. A frame that's on the GPU runs to its end either way, so
test runs also draw small frames, at most one a refresh.

## The debug layer

Debug builds turn on the D3D12 debug layer, if Windows' optional "Graphics Tools" feature is
installed, and `Gpu::report_messages` writes what it says to standard error. The main loop calls
it every frame; RunInBackground's `--debug-build` puts it in `<program>Errors.log`.
