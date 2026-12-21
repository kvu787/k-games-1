# SpinningCarTest2

- Keep the widgets to the PerfBar and the card of text at the bottom left.
- Every frame draws the whole scene. Don't bake parts of it into images.
- Keep the card out of the car's path, and lay it out in whole pixels with gui-2's spacing: don't add sizes of its own.
- To capture the car at a certain place, use a script, whose fixed clock says where it is, instead of guessing `--seconds`.
