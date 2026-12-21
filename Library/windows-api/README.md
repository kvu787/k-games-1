# WindowsApi

What KGames adds to the Windows API bindings in
[Library/windows-bindings-raw](../windows-bindings-raw/README.md), which are only what `windows-bindgen`
generates. Code that goes beyond the bindings, and that more than one crate uses, goes here.
Bindings never do: add them to WindowsBindingsRaw.

## Layout

| Path         | Contents                                                                                                                                                                                                   |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib.rs` | `check_handle`, which turns a Win32 function's null handle into the thread's last error, and `create`, which calls a function that creates a COM object, like `D3D12CreateDevice`, with an interface's IID |
