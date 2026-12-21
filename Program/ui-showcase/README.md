# UiShowcase

Shows every widget of [Library/gui-1](../../Library/gui-1/README.md), the Fluent 2
user interface library of every KGames GUI program, and what the input does to each, in the light
theme or the dark one. Like every KGames GUI program, it ignores input without focus, and supports
the one window setup in
[Library/gui-1](../../Library/gui-1/README.md#window-setup).

## What it shows

An app bar with the showcase's icon and title, a row under it with a menu bar in line with the
icon and the cards, and a button for the theme, five columns of cards, and a status bar:

| Card                       | What it shows                                                                                                                                                                                                                                                                                      |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Buttons                    | Standard, accent, subtle and disabled buttons and how often each was pressed, a hyperlink, a button with an icon and a tooltip, a toggle button, a drop-down button with a menu, and buttons of icons alone                                                                                        |
| Checkboxes and switches    | A checkbox that disables the four under it, and switches for the tooltips, the dark theme, and the progress bar that fills                                                                                                                                                                         |
| Combo boxes and fields     | A color of the theme and what it's for, a name that Greet says hello to, a search of the list, and number boxes with spin buttons                                                                                                                                                                  |
| Sliders and progress       | Sliders of whole numbers, of thousandths and of tenths of a degree, with their headers and values, and a disabled one; progress bars at the volume, filling every 4 seconds, and of unknown length; progress rings                                                                                 |
| Radio buttons and segments | Radio buttons, and a square of the chosen size; segments that align a line of text; and segments with icons, like a tool's modes                                                                                                                                                                   |
| Menus and dialogs          | A content dialog, an area with a context menu, what was chosen from the menus, and an expander                                                                                                                                                                                                     |
| Cursors                    | Every look of the pointer, which takes the look of the one that it's on                                                                                                                                                                                                                            |
| Tabs                       | The type ramp and a line of spans, the icons, the theme's colors, and shapes: the surfaces of cards, flyouts and dialogs, which have no shadows, lines, circles, rings, arcs, polygons, gradients and an elevation border                                                                          |
| Info bars                  | One of each severity, of which the caution closes, and comes back                                                                                                                                                                                                                                  |
| Color                      | A color picker's spectrum and value slider, a hex field, and a palette                                                                                                                                                                                                                             |
| List                       | 120 items that scroll, of which the search shows those it matches, one can be selected, and a double-click opens one                                                                                                                                                                               |
| Interface                  | The pointer; the widget under it, the one with the press, the one with keyboard focus, the open popup, the dialog and the tooltip, in the tree that the frame draws; the keys held; the gamepad's sticks, triggers and buttons; keycaps and badges; a tooltip of lines; and a log of what happened |

The menu bar's File, View and Help menus have icons, keyboard accelerators, a separator, a
submenu and a disabled item. The cards at the bottom of their columns take what's left of the
window's height.

## Input

| Input          | Action                                                                                                                                       |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| A press        | Presses a button, flips a checkbox or a switch, picks a choice, sets a slider, opens a combo box, or puts a text field's caret there         |
| A double-click | Opens a row of the list                                                                                                                      |
| Drag a slider  | Moves it, past its ends too, until the button is let go of                                                                                   |
| The wheel      | Moves a slider a step a notch, or scrolls the list 3 rows                                                                                    |
| `Backspace`    | Deletes the character before a text field's caret                                                                                            |
| `Enter`        | Takes what's typed in a number box or the hex field                                                                                          |
| A right-click  | Opens the context menu, on the area for it                                                                                                   |
| `F2`           | Shows or hides the tooltips                                                                                                                  |
| `Ctrl+R`       | Resets every widget                                                                                                                          |
| `F9`           | Switches between the light and dark themes, as the theme's switch, the button at the right of the menu bar and the View menu's Dark theme do |
| A gamepad      | Shows in the Interface card                                                                                                                  |

The first press on the window while it doesn't have focus only gives it focus.

## Build and run

```powershell
cargo run --release
```

Or run `HumanRun.cmd`, which you can also double-click in File Explorer. It opens the showcase on
the primary display. `--display` and `--no-activate` work as in every program, and
[RunInBackground](../RunInBackground/README.md) runs it for coding agents. `Settings.json` has the
settings that every program has.

## Testing

```powershell
cargo test -p ui-showcase-tests
Program\RunInBackground\RunInBackground.ps1 ui-showcase --all-scripts
```

The tests in `Test/ui-showcase` drive the showcase through its cards' real layout, with
`gui_1::Headless`, which lays them out without a window or a GPU: presses on each kind of
widget, a press that slides off a button, drags past a slider's ends, the wheel, the combo
boxes' lists and what closes them, typing and deleting, the search and its clear button, number
boxes, the menu bar's menus and submenus, the drop-down button's menu, the context menu, the dialog,
the color picker and its field and palette, the expander, the list's rows, scrolling and a
double-click, the caution info bar, tooltips above the pointer, `Ctrl+R`, `F9`, vertical sync, and
the pointer's look on each cursor. They also check that every widget fits the window, in both themes,
and draw frames offscreen with the GPU to check that the Interface card says what the frame it's
drawn in has, and that every cursor is drawn in its area.

The scripts in `Test/ui-showcase/Scripts` run the same kinds of input through the real window and
renderer, pressing widgets by name. The state that scripts save and check has what each widget shows,
like `Volume` and `Selected`, the `Log`'s newest lines, and the interface's, as `Interface`.

## Layout

| Path              | Contents                                                             |
| ----------------- | -------------------------------------------------------------------- |
| `src/main.rs`     | Runs the showcase with Library/gui-1's main loop                     |
| `src/lib.rs`      | The showcase's parts, as a library that `Test/ui-showcase` tests     |
| `src/showcase.rs` | What each widget shows, the list's items, the log, and the shortcuts |
| `src/cards.rs`    | Lays out the cards in fixed pixels, and draws their widgets          |
| `HumanRun.ps1`    | Builds the showcase and runs it on the primary display, for people   |
| `HumanRun.cmd`    | Runs `HumanRun.ps1`, for double-clicking in File Explorer            |
| `Settings.json`   | The settings that every program has                                  |
