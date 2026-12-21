# Streamline

NVIDIA Reflex for a Direct3D 12 program, through NVIDIA's
[Streamline](https://github.com/NVIDIA-RTX/Streamline) SDK 2.14.16, hooked by hand.
[Library/graphics](../graphics/README.md) starts its session, and
[Library/gui-2](../gui-2/README.md) paces every frame with it.

## What's in `bin`

The SDK's production DLLs, from `bin/x64` of
[`streamline-sdk-v2.14.16.zip`](https://github.com/NVIDIA-RTX/Streamline/releases/tag/v2.14.16), in
Git LFS, and their licenses: `license.txt` is Streamline's, MIT, and `reflex.license.txt` is
NVIDIA's for the Reflex SDK that `sl.reflex.dll` is from. The DLLs need the Visual C++ 2015-2022
runtime.

## Using it

1. `Session::start`, before the program makes a swap chain. A process has one session at a time, so
   it waits for the last one to end.
2. `Session::set_d3d12_device`, with the program's own device. Then `Session::reflex` gives
   `Reflex`.
3. `Session::upgrade` gives Streamline's proxies of the DXGI factory and the device. Make the swap
   chain's command queue and the swap chain with them, and call the swap chain's `Present`,
   `GetBuffer`, `ResizeBuffers` and `GetCurrentBackBufferIndex` through its proxy. Everything else
   goes to the native objects, which `Session::native` gives.
4. For each frame, `Reflex::sleep` before it reads input, and `Reflex::mark` in `Marker`'s order.
5. Drop the session before the device, the swap chains and the factory.
