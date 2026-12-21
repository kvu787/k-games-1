# GuiPrototype

Run the program with `Program\RunInBackground\RunInBackground.ps1 gui-prototype`, and with `--debug-build` after changing how it draws, then check the debug layer's messages in `target\RunInBackground\gui-prototypeErrors.log`.

- It's a much simpler GUI framework than [Library/gui-1](../../Library/gui-1/README.md) and [Library/gui-2](../../Library/gui-2/README.md), which the user builds up a step at a time to understand each part. Keep each step small and easy to read, and add only what the user asks for.
- It's always a game-like program: a main loop that handles the window's messages and then draws a whole frame with Direct3D 12, on every pass, whether anything changed or not. Never make it wait for something to change before it draws, or draw with GDI.
- Keep its pacing the same as KGames' other programs', after [Library/graphics](../../Library/graphics/README.md#pacing): the main loop waits only in `Renderer::wait_ready`, which messages end, and begins a frame only once `Renderer::poll_ready` says so. Never block the loop anywhere else, like on the GPU after a present.
- It isn't built on gui-1 or gui-2, and doesn't use their code. Its code stays in this program until the user asks to move a part of it into a library.
- Keep `--display`, `--no-activate` and `--no-input`, which RunInBackground passes, and the window class `MainWindow`, by which RunInBackground finds the window.
