# Antialiasing

Draws pixel art anywhere between the screen's pixels, antialiased, into
[Library/graphics](../graphics/README.md)' frames.

```rust
use antialiasing::AntialiasedSprite;

// 2 x 2 pixels, a row at a time from the top: white and transparent, then black and white.
let white = Some([255, 255, 255]);
let sprite = AntialiasedSprite::new(&mut gpu, 2, 2, &[white, None, Some([0, 0, 0]), white])?;
// In a frame, after what it draws over:
sprite.draw(&frame, 100.25, 40.5);
```

- Each of the sprite's pixels is as big as one of the screen's, and is opaque, in sRGB, or
  transparent.
- `draw` sets its own render target, without a depth buffer, and its own pipeline, so whatever draws
  after it in the frame sets its own again.
- The shader weighs the sprite's pixels itself, as the GPU's bilinear filter's weights have about 8
  bits, and differ between GPUs.

## Blending for sRGB monitors

It blends in the sRGB standard's linear light, on purpose, so a monitor set to a plain gamma of 2.2
shows a sprite's edges a little off. Monitors' curves range from about 2.0 to 2.4, so blending for
2.2 instead wouldn't help in general.
