# SpinningCarTest2

About 3.4 seconds after RunInBackground starts the test, the car is near the middle, so `--seconds 3.4` shows it.

- It's built on [Library/gui-2](../../Library/gui-2/README.md). Keep the scene as the [README](README.md#scene) describes it, and the widgets to the PerfBar and the card of text at the bottom left.
- Every frame draws the whole scene. Don't bake parts of it into images.
- The 3D view fills the window. Keep the card out of the car's path, which `Test/spinning-car-test-2/tests/scene.rs` checks. Lay it out as gui-2 does, in whole pixels, with gui-2's spacing: don't add sizes of its own.
- A script's fixed clock puts the car where you want it, like `Test/spinning-car-test-2/Scripts/Animation.json` does, without guessing `--seconds`.
