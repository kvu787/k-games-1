# SimplePaint

SimplePaint colors 3D models in a way that looks good from any angle. It's an opaque,
orthographic-only surface shader, without lights, that paints a surface from its normal relative to
the camera. `Shaders/Unlit.hlsl` draws the models that it doesn't paint.

- [Usage.md](Usage.md) explains the controls, and how to draw with it.
- [Specification.md](Specification.md) defines its mathematics, accepted inputs, GPU layout and
  accuracy. Keep it, the code and `Test/simple-paint` aligned.

The facing-lobe and anchored color-curve mathematical construction is credited to Kevin Vu.
