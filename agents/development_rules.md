# Correctness

- The law of the frame: given the state and the frame's input at its start, everything the input causes is in that frame's output.
  - This applies to the GUI, the game simulation, and everything.
- An effect delayed any number of frames is a bug.
- When you test what an input or event does, run the one frame it happens in, then check everything it should lead to in that frame's output.

# GUI program rules

- For 3D models, only use SimplePaint or unlit shader.
- These shortcuts are owned by `Library/gui-1` and `Library/gui-2`, and never reach a program:
  - `Ctrl + Shift + Alt + F9`: Toggles the frame pacer on and off, in `Library/gui-2` only.
    - `Library/gui-1` has no frame pacer, so there it's keys like any others.
  - `Ctrl + Shift + Alt + F10`: Toggles VSync on and off, in `Library/gui-1` only.
    - `Library/gui-2`'s frames always wait for VSync, so there it's keys like any others.
  - `Ctrl + Shift + Alt + F11`: Toggles between GameInput cursor and Windows hardware cursor.
  - `Ctrl + Shift + Alt + F12`: Quits the program at once without asking
    - Closing the window from its taskbar button does the same.
- These are owned by `Library/gui-2` alone, and their wheel turns and clicks never reach a program:
  - `Ctrl + Shift + Alt + mouse wheel up`: Doubles the mouse sensitivity.
  - `Ctrl + Shift + Alt + mouse wheel down`: Halves the mouse sensitivity.
  - `Ctrl + Shift + Alt + middle click`: Sets the mouse sensitivity back to its default.

# Supported window setup

- To keep development simple for now, programs mostly only support my own setup.
- For now, this means this window setup, which is display 015JSG's:
  - Borderless fullscreen
  - 3840 × 2160 monitor at 150% scaling (144 DPI)
  - Client area of 3840 × 2160 that covers the whole monitor
  - `Library/gui-1` lays out in 2560 × 1440 logical pixels, 1.5 of the screen's pixels each, and draws in the screen's pixels
  - `Library/gui-2` lays out in 1920 × 1080 pixels of its pixel art, 2 × 2 of the screen's pixels each
- In any other setup, the window shows an error that says what's wrong.
  - `Library/gui-1` and `Library/gui-2` do the check.
- Don't add other scales, other window sizes, a windowed mode, minimum sizes, or layouts that adapt to the window's size.
- Don't keep programs working in other setups beyond showing the error.

# Testing input

Test what programs do with input in two layers, which never touch the user's input or focus:

1. **Tests**, in `Test/<program>`. Each GUI program is a library (`src/lib.rs`) and a small `src/main.rs`, so tests drive its parts without a window: what input does, where clicks land in the cards' real layout, which the library lays out without a GPU, and its motion and settings. `gui_1::Headless` runs a program's frames that way, with input that the test makes up, and can draw them offscreen, and `gui_2::Headless` does the same for programs on gui-2, where only the PerfBar's buttons can be clicked. Put a program's logic in its library, and test it there. Run them with `Program\RunLightly\RunLightly.ps1 cargo test --workspace`.
2. **Scripts**, in `Test/<program>/Scripts`. `Program\RunInBackground\RunInBackground.ps1 <program> --script <path>` runs the real program with a script's input instead of the user's, on a fixed clock, and `--all-scripts` runs every script in that folder. Steps move, click, drag, scroll, press and hold keys in the window, move the gamepad, save frames and the program's state, and check the state. [Library/gui-1's README](Library/gui-1/README.md#testing) describes gui-1's format, and [Library/gui-2's](Library/gui-2/README.md#testing) gui-2's, which has no click or drag steps. A run fails if an expectation isn't met, or if the window takes focus. Read the saved PNGs to see the frames.

To write a script, run one that captures, and read the state it saves: `Interface.Targets`, or gui-2's `Interface.Widgets`, has every widget's name and area, like UiShowcase's sliders. Point at widgets by name, like `{ "Frame": 1, "Press": "Volume" }`, instead of by pixels, so that scripts keep working when a layout changes. GameInputDemo's scripts also connect and press gamepads, keyboards and mice, which its README describes.

After changing a program, run `cargo test --workspace`, with RunLightly, and its scripts with `--all-scripts`. Neither covers real devices, Windows' input path, the user taking or giving focus, or input latency. Ask the user to try those.
