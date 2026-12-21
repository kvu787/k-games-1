# MeshModeler

- Keep the mesh's data structure and its edits in [Library/polygon-mesh](../../Library/polygon-mesh/README.md), and test them in `Test/polygon-mesh`. The modeler's `src/editing.rs` only picks, selects, and runs them as steps of the history.
- Every command is in `COMMANDS` in `src/modeler.rs`, with its label and shortcuts. Add a command there, and run it with `Modeler::run`.
- Color the overlay with the theme's roles.
- In scripts, point at the view with fractions of the `View` target.
- `build.rs` compiles SimplePaint's shader for `MAXIMUM_PAINTS` materials, so change the two together.
