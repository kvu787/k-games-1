# Meshes

Meshes for [SimplePaint](../simple-paint/README.md): a UV sphere, a box and a plane, made in code,
and a car, `meshes::car`, made in Blender.

`build.rs` makes the car from `Program/veehiicuul/Models/SlopeCar.glb`, so to change the car, change
the model. The build fails if the model's materials aren't the ones that `build.rs` names.
