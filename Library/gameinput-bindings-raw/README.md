# Description

- This crate contains generated Rust bindings for Microsoft's GameInput API, as version 4.1.327 of the Microsoft.GameInput NuGet package declares it.
- It covers the whole API that `GameInput.h` and `GameInputAutomation.h` declare.
- Official docs: https://docs.xbox.com/build/core-features/common/input/overviews/input-overview

# Development rules

- Scope:
  - This crate must not provide anything beyond `windows-bindgen` bindings.
    - Exception: `GameInputCreate` in `src/lib.rs`, the counterpart of the inline function of the same name in `GameInput.h`, which calls `GameInputInitialize`.
- How bindings are generated:
  - GameInput doesn't come with the Windows metadata that `windows-bindgen` reads, only with C++ headers.
  - So, `GameInput.rdl` and `GameInputAutomation.rdl` describe what the headers declare, in the RDL language of [`windows-rdl`](https://crates.io/crates/windows-rdl). They were transcribed by hand from `native/include/v4/GameInput.h` and `native/include/v4/GameInputAutomation.h` of the Microsoft.GameInput 4.1.327 NuGet package, in the headers' order, so that they're easy to compare.
  - [Program/generate-gameinput-bindings](../../Program/generate-gameinput-bindings) compiles the `.rdl` files to metadata with `windows-rdl`, and then generates `src/bindings.rs` from that with `windows-bindgen`.
- Generation rules:
  - `src/bindings.rs` must never be edited by hand.
  - To change `src/bindings.rs`, change the `.rdl` files, and then regenerate it, from anywhere in the repository:

    ```powershell
    cargo run -p generate-gameinput-bindings
    ```

  - Commit the `.rdl` files and `src/bindings.rs` together.

# Explanation of GameInputInitialize

- What it is:
  - `GameInputInitialize` is how a program starts GameInput: it gives the program the `IGameInput` object, which everything else comes from. `GameInputCreate` calls it.
  - It's the only function in the GameInput API. The rest of the API is types, constants, and methods of COM interfaces.
- Why it's different from the rest of the API:
  - A COM method is called through a pointer in its object's vtable, which the object brings at runtime. So, the linker never has to find a method.
  - A function is called by its name, so the linker has to find its code when it builds the exe.
  - So, `GameInputInitialize` is the only thing in the bindings that the linker has to find.
- Where its code is:
  - Its code is in `external/GameInput.lib`, a static library, which `build.rs` links. So, its code becomes part of the exe.
  - It isn't in a DLL, unlike Windows' own functions.
  - `GameInput.lib` is only a small loader. At runtime, it picks a GameInput runtime DLL, loads it, and calls the function of the same name that the DLL exports.
  - It picks the DLL with the highest file version out of three: Windows' own `GameInput.dll`, the installed `GameInputRedist.dll`, and a `GameInputRedist.dll` beside the exe. With GameInput 4.1.327 installed and nothing beside the exe, that's the installed one. See [Library/game-input's README](../game-input/README.md#how-it-works).
  - The NuGet package has the loader's source code, in `native/src/GameInput.cpp`.
- How its binding is declared:
  - By default, `windows-bindgen` declares every function with `windows_core::link!`, which says to import the function from a DLL, because every function in Windows' own APIs is in one.
  - With that declaration, the build would look for `GameInputInitialize` in a DLL, which doesn't have it.
  - So, the generator asks `windows-bindgen` for plain `extern "system"` declarations instead, with `extern_fns()`. Such a declaration only says that the linker will find the function, which it finds in `GameInput.lib`.

# Build prerequisites

None beyond Rust. Build this crate with `cargo build`.

## Where does GameInput.lib come from?

- `external/GameInput.lib` is a copy of `native/lib/x64/GameInput.lib` of the Microsoft.GameInput 4.1.327 NuGet package, at https://www.nuget.org/packages/Microsoft.GameInput.
- Microsoft licenses it under MIT. `GameInput-LICENSE.txt` has its notice, which also applies to the `.rdl` files and `src/bindings.rs`.
- To change the package's version:
  - Download the new version from nuget.org. The `.nupkg` file is a zip file.
  - Replace `external/GameInput.lib` with the new version's `native/lib/x64/GameInput.lib`.
  - Compare the new version's headers with the `.rdl` files, change the `.rdl` files to match, and regenerate `src/bindings.rs`.
  - Change the version everywhere that names it: this README, `GameInput-LICENSE.txt`, `src/lib.rs`, and [Library/game-input](../game-input/README.md), which checks for the runtime of that version.

# Runtime prerequisites

This crate doesn't include any runnable stuff, but if you use this crate in any runnable things
like programs or tests, then you must install these runtime prerequisites.

- Install the GameInput runtime with `winget install --exact --id "Microsoft.GameInput" --source "winget" --version "4.1.327"`.
  - Installing this winget package runs the `GameInputRedist.msi` installer contained in the GameInput NuGet package.
  - That installs the GameInput redistributables to the right location and installs the GameInput background service.
  - KGames requires this to use GameInput at runtime: `Library/game-input` checks for it before it starts GameInput.
- What is the intended flow for an end user and/or game player to install the GameInput runtime?
  - Typically, a game bundles in and runs `GameInputRedist.msi` as part of its own installer.
  - Since GameInput 4.0, a game can instead put the NuGet package's `GameInputRedist.dll` beside its exe, without installing anything, which Microsoft calls sideloading. A sideloaded runtime can do less than an installed one, and KGames doesn't use it:
    https://docs.xbox.com/build/core-features/common/input/overviews/input-agility-redistributable
  - If the game doesn't have its own installer, then it can instruct the user to download and run
    `GameInputRedist.msi`, which can be downloaded from GameInput's GitHub repo releases page:
    https://github.com/microsoftconnect/GameInput/releases
  - Microsoft documents the winget option as another official installation method here:
    https://docs.xbox.com/build/core-features/common/input/overviews/input-nuget
  - Another installation method is to download and extract the NuGet package from
    https://www.nuget.org/packages/Microsoft.GameInput/4.1.327, and then run the `GameInputRedist.msi` it contains.

# Layout

| Path                      | Contents                                                        |
| ------------------------- | --------------------------------------------------------------- |
| `GameInput.rdl`           | What `GameInput.h` declares, as RDL                             |
| `GameInputAutomation.rdl` | What `GameInputAutomation.h` declares, as RDL                   |
| `GameInput-LICENSE.txt`   | Microsoft's MIT license notice for GameInput                    |
| `external/GameInput.lib`  | The NuGet package's loader, which defines `GameInputInitialize` |
| `build.rs`                | Links `external/GameInput.lib`                                  |
| `src/lib.rs`              | Exports the bindings, and adds `GameInputCreate`                |
| `src/bindings.rs`         | The generated bindings; don't edit by hand                      |
