# GameInputBindingsRaw

Rust bindings for the whole GameInput API, as the Microsoft.GameInput 4.1.327 NuGet package declares
it. This crate holds only what `windows-bindgen` generates, and `GameInputCreate`, the counterpart
of the inline function in `GameInput.h`. [Library/game-input](../game-input/README.md) starts
GameInput.

GameInput has C++ headers but no Windows metadata, which `windows-bindgen` reads. So the `.rdl`
files describe what the package's `native/include/v4/GameInput.h` and `GameInputAutomation.h`
declare, in the headers' order, in the RDL language of
[`windows-rdl`](https://crates.io/crates/windows-rdl). To change `src/bindings.rs`, change the
`.rdl` files and regenerate it:

```powershell
cargo run -p generate-gameinput-bindings
```

Commit them together.

`external/GameInput.lib` is a copy of the package's `native/lib/x64/GameInput.lib`, a static library
whose `GameInputInitialize` finds the installed GameInput runtime, and loads it. Its source is the
package's `native/src/GameInput.cpp`. Microsoft licenses it, and what the `.rdl` files and
`src/bindings.rs` come from, under MIT: see `GameInput-LICENSE.txt`.

## Updating GameInput

1. Download the new version from https://www.nuget.org/packages/Microsoft.GameInput. The `.nupkg`
   file is a zip file.
2. Replace `external/GameInput.lib`.
3. Change the `.rdl` files to match the new headers, and regenerate `src/bindings.rs`.
4. Change the version in this file, `GameInput-LICENSE.txt` and `src/lib.rs`.
