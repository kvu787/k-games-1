# Aseprite

Reads the first frame of [Aseprite](https://www.aseprite.org/)'s `.aseprite` files: `load` flattens
its visible layers, as its canvas shows it, and `load_layer` reads one layer on its own, by its
name, whether it's visible or not.

It fails, saying why, for what it doesn't read: sprites that aren't in RGBA color mode, and tilemap
layers, and layers with a blend mode other than Normal, that show.
