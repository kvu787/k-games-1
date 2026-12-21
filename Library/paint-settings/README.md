# PaintSettings

Reads and writes [SimplePaint](../simple-paint/README.md) materials in programs' JSON files, in one
format, so that a material can be copied between programs:

```json
{
  "BaseColor": [0.107, 0.223, 0.578],
  "Brightness": 0.5,
  "Shift": 0.0,
  "RotationDegrees": 0.0,
  "DarkPoint": 0.0,
  "LightPoint": 1.0
}
```

A member that's missing keeps its default, and a value that SimplePaint rejects is an error.
