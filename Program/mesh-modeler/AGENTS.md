# MeshModeler

- Keep the mesh's data structure and its edits in [Library/polygon-mesh](../../Library/polygon-mesh/README.md), and test them in `Test/polygon-mesh`. The modeler's `src/editing.rs` only picks, selects, and runs them as steps of the history.
- Every command is in `COMMANDS` in `src/modeler.rs`, with its label and shortcuts, which the menus, the buttons' tooltips and the keys all use. Add a command there, and run it with `Modeler::run`.
- `src/cards.rs` has the layout's constants. The view and the cards at the bottom of the side columns get what's left of the window's height.
- Build the cards from Library/gui-1's widgets, theme roles and tokens, as [its README](../../Library/gui-1/README.md) says. Color the overlay with the theme's roles too.
- In scripts, point at the view with fractions of the `View` target.
- Keep SimplePaint's math in [Library/simple-paint](../../Library/simple-paint/README.md). `build.rs` compiles its shader for `MAXIMUM_PAINTS` materials, so change the two together.
