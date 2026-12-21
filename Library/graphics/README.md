# Graphics

Direct3D 12 for KGames' programs: the GPU that draws, a swap chain paced for the lowest input
latency, frames to draw into, offscreen targets, readback and PNGs for tests, and a GPU timer for
benchmarks. `Gpu::with_streamline` adds NVIDIA Reflex, through
[Library/streamline](../streamline/README.md).

## Pacing

The swap chain has a maximum frame latency of 1, and only one frame is on the GPU at a time, so no
frame waits behind another. `Presenter::poll_ready` says whether a frame can begin, and
`Presenter::wait_ready` waits until one might, or until a window message comes. The main loop reads
input only once a frame can begin, so that the input doesn't age during the wait.

## GPU priority

`KGAMES_GPU_PRIORITY` sets the process's GPU scheduling priority: `Idle`, `BelowNormal`, `Normal`,
`AboveNormal` or `High`. [RunLightly](../../Program/RunLightly/README.md) sets it to `Idle`, so that
other processes' frames, like a game's, go first. Above `Normal` needs administrator rights. A frame
that's on the GPU runs to its end whatever the priority.

## The debug layer

Debug builds turn on the D3D12 debug layer, if Windows' optional "Graphics Tools" feature is
installed, and write its messages to standard error.
