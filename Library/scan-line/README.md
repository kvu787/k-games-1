# ScanLine

When a display's refreshes start, on the performance counter, from reading its scan line over and
over. [FrameTimes](../../Program/frame-times/README.md#the-scan-line) checks a program's screen
times against them.

```rust
let sampler = scan_line::Sampler::start(display.monitor)?;
std::thread::sleep(Duration::from_secs(1));
let recording = sampler.stop();
for event in &recording.events {
    // event.edge is Edge::BlankStart or Edge::FirstLine, at event.time.
}
```

A `Sampler` keeps a core busy until it's stopped. Windows sometimes holds up a read, most often at a
vertical blank's start, so check each edge's `uncertainty`.

With a variable refresh rate, like G-SYNC's, the display waits in the vertical blank until a frame
comes, so a refresh starts when the frame does, and the blank is as long as the wait.
