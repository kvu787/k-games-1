# WindowsBindingsRaw

The Windows API bindings that every Rust package in KGames uses, in one crate, so that a type like
`HWND` is the same type in all of them. It holds only what
[`windows-bindgen`](https://crates.io/crates/windows-bindgen) generates, in its "minimal" style.
What KGames adds to the bindings goes in [Library/windows-api](../windows-api/README.md).

To use more of the Windows API, add its names to
[Program/generate-windows-bindings/src/main.rs](../../Program/generate-windows-bindings/src/main.rs),
which says how, and regenerate `src/bindings.rs`:

```powershell
cargo run -p generate-windows-bindings
```

Commit the two together.
