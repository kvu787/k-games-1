# UiShowcase

Shows every widget of [Library/gui-1](../../Library/gui-1/README.md), and what input does to each.
Its Interface card shows the pointer, the widgets that have it, the press and the focus, the keys
held and the gamepad, with a log of what happened.

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.

| Input    | Action                                |
| -------- | ------------------------------------- |
| `F2`     | Shows or hides the tooltips           |
| `F9`     | Switches between light and dark theme |
| `Ctrl+R` | Resets every widget                   |

## Testing

```powershell
cargo test -p ui-showcase-tests
Program\RunInBackground\RunInBackground.ps1 ui-showcase --display <id> --all-scripts
```
