# Using SimplePaint

## Controls

| Parameter   | Accepted values               | Meaning                                                    |
| ----------- | ----------------------------- | ---------------------------------------------------------- |
| R, G, B     | Each from 1/1024 to 1023/1024 | Base color in sRGB                                         |
| Brightness  | 1/1024 to 1023/1024           | Positions the base color on the tone curve                 |
| Shift       | 0 to 1023/1024                | Moves the highlight sideways, in the direction of Rotation |
| Rotation    | 0 to less than 360 degrees    | Counterclockwise on screen: 0 shifts right, 90 up          |
| Dark Point  | 0 to 1023/1024                | Tone of a surface that faces sideways or away              |
| Light Point | 1/1024 to 1                   | Tone of a surface that faces the highlight                 |

Any other value is an error: nothing is clamped or wrapped.

Start with Shift = 0, Dark Point = 0, and Light Point = 1. The base color appears at tone = 1 -
Brightness, so more Brightness makes more of the surface bright. It doesn't multiply the color.

Dark Point and Light Point are tones, not RGB intensities. A Dark Point above the Light Point
inverts the ramp, and equal ones give a constant color.

## Use from a Rust package

Depend on the crate, and compile the shaders in your `build.rs`, with
[Library/shader-compiler](../shader-compiler/README.md) and the number of materials that you bind:

```rust
let shaders = PathBuf::from(std::env::var("DEP_SIMPLE_PAINT_SHADERS").unwrap());
shader_compiler::build_vertex_and_pixel(
    &shaders.join("SimplePaint.hlsl"),
    &["-O3", "-Ges", "-WX", "-D", "SIMPLE_PAINT_MATERIAL_COUNT=3"],
    "SimplePaint",
);
```

Compile each material when its settings change:

```rust
use simple_paint::{Material, Parameters};

let parameters = Parameters {
    base_color_srgb: [0.107, 0.223, 0.578],
    brightness: 0.5,
    shift: 0.6,
    rotation_degrees: 45.0,
    dark_point: 0.05,
    light_point: 0.95,
};
let material = Material::compile(&parameters)?;
let gpu = *material.constants(); // Copy it to an upload buffer.
```

Draw with `direct3d12::Pipeline`, made from `SimplePaintVertex.cso` and `SimplePaintPixel.cso` in
`OUT_DIR`, and `direct3d12::Mesh`. `Mesh::new` waits for the GPU, so make meshes at setup.

- `b0` is an `orthographic::ObjectTransforms`, from `build_object_transforms`. It takes only
  orthographic projections, and rotations, reflections and uniform scale.
- `b1` is a tightly packed array of `GpuMaterial`, in a buffer of `direct3d12::materials_size`.
- The output is linear RGB, so draw it into an sRGB view, such as a frame's `srgb_view`.

A vertex shader of your own calls `SimplePaintRotateNormal`, from `Shaders/SimplePaintCore.hlsli`,
with the view-space normal, and passes the result with `noperspective centroid` and the material
index with `nointerpolation` to a pixel shader that calls `SimplePaintShade`. Call `validate_mesh`
on its meshes before uploading them.

## Unlit models

`Shaders/Unlit.hlsl` draws each triangle in its material's color. Compile it like SimplePaint.hlsl,
with `UNLIT_COLOR_COUNT` instead, and draw with the same `Pipeline`, `Mesh` and `b0`. `b1` is an
array of `direct3d12::UnlitColor`, in a buffer of `direct3d12::unlit_colors_size`.

Its colors are sRGB, a hex code's bytes divided by 255, so draw them into a view that stores them as
they are, such as a frame's `view`. Its `srgb_view` would wash them out.

## Build and verify

```powershell
cargo test -p simple-paint-tests

# Times draws on the GPU instead.
cargo test --release -p simple-paint-tests --test gpu -- --benchmark
```
