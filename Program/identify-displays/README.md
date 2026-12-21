# IdentifyDisplays

Prints each display's identifier, for a program's `--display`.

```powershell
cargo run --release --bin identify-displays
```

Or double-click `HumanRun.cmd` in File Explorer.

An identifier stays the same across restarts, and when the display's resolution, scale or position
changes. It changes when the monitor is plugged into another output or GPU. Without a monitor, like
over Remote Desktop, it can change between restarts. Programs ignore an identifier's case.
