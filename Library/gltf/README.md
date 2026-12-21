# Gltf

Reads the default scene of binary glTF files, `.glb`, like the ones that Blender exports with
File > Export > glTF 2.0, as one list of triangles with their materials.

```rust
let model = gltf::load(Path::new("Models/SlopeCar.glb"))?;
for material in &model.material_list {
    println!("{}: {:?}", material.name, material.base_color);
}
```

A model that faces -Y in Blender faces +Z here, with Y up. Texture coordinates, textures,
animations, skins, cameras and lights are ignored. A primitive that isn't triangles, sparse
accessors, and data in other files are errors.
