# Veehiicuul

- The design notes at the end of the README, under "Design doc", are the user's. Don't change them unless the user asks.
- Models come from Blender, as the `.glb` files in `Models`. Don't edit them, or bake models into code. The game only moves, turns, scales and paints them.
- A vehicle looks and drives the same in every scene. A vehicle that drives differently gets paint of its own in `Vehicles.json`, instead of a change in one scene.
- The terrain, the road and its barriers are made from the scene's file as the game runs. Don't bake them into images or meshes.
- The files in this folder are what Save writes, in its format. Edit them with the editors, or keep a hand edit in that format.
- Everything that moves the car happens on the ground, along X and Z. Keep 3D for how it looks.
- Every frame draws the whole scene, over the whole window, under the interface. What an editor draws over its view, like control points, is a `Canvas` added before its cards, so that they cover it.
- Only text fields take keyboard focus, so that Space, the arrows and the keys that drive and pan never go to a control.
