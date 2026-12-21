# GuiPrototype

- The user builds it up a step at a time to understand each part. Keep each step small and easy to read, and add only what the user asks for.
- It's always a game-like program: every pass of the main loop handles the window's messages and then draws a whole frame. Never make it wait for something to change before it draws, or draw with GDI.
- The main loop waits only in `Renderer::wait_ready`, which messages end, and begins a frame only once `Renderer::poll_ready` says so. Never block the loop anywhere else.
- It doesn't use gui-1's or gui-2's code. Its code stays in this program until the user asks to move a part of it into a library.
- Keep `--display`, `--no-activate` and `--no-input`, which RunInBackground passes, and the window class `MainWindow`, by which RunInBackground finds the window.
