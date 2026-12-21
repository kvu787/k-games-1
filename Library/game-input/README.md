# GameInput

Starts
[Microsoft GameInput](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-overview),
once it has checked that the runtime that KGames needs is installed. The bindings are in
[Library/gameinput-bindings-raw](../gameinput-bindings-raw/README.md).

Building or running anything that uses it needs GameInput 4.1.327. Install it with this, from an
elevated prompt:

```powershell
winget install --exact --id "Microsoft.GameInput" --source "winget" --version "4.1.327"
```

Never put a `GameInputRedist.dll` beside an exe: GameInput would load it instead of the installed
one, and
[it can do less](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-agility-redistributable#limitations).

## Updating GameInput

1. Update [GameInputBindingsRaw](../gameinput-bindings-raw/README.md#updating-gameinput).
2. Set `VERSION` and `INSTALL_COMMAND` in `src/installation.rs`, and change the version in every
   README that names it.
