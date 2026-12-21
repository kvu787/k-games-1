# GuiPrototype

The start of a GUI framework that's much simpler than [Library/gui-1](../../Library/gui-1/README.md)
and [Library/gui-2](../../Library/gui-2/README.md), built up a step at a time, so that each step is
small enough to read and understand. So far, it draws white frames, over and over, and reads no
input. Alt+F4, or Close window on its taskbar button, closes it.

It paces its frames as [Library/graphics](../../Library/graphics/README.md#pacing) does. Debug
builds turn on the D3D12 debug layer, if Windows' optional "Graphics Tools" feature is installed,
and write its messages to standard error.

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.
