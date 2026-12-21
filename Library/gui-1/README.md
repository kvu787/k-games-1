# Gui1

KGames' user interface library, after Microsoft's [Fluent 2](https://fluent2.microsoft.design)
design system as WinUI 3 implements it on Windows 11. It owns the window, the input, the main loop,
text, widgets, scripts and headless tests. [UiShowcase](../../Program/ui-showcase/README.md) shows
every widget.

## A program

```rust
use gui_1::{AppBar, Button, Card, Context, Icon, Options, Program, Slider, Startup, Status, Tree, Ui};

struct Volume {
    level: f64,
}

#[derive(Clone)]
enum Message {
    Set(f64),
    Mute,
}

impl Program for Volume {
    type Message = Message;

    fn title(&self) -> String {
        "Volume".to_string()
    }

    fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
        match message {
            Message::Set(level) => self.level = level,
            Message::Mute => self.level = 0.0,
        }
    }

    fn view(&self, ui: &mut Ui) -> Tree<Message> {
        let mut tree = Tree::new();
        let shell = tree.shell(ui, AppBar::new(Icon::Volume, "Volume"), false, Some(vec![Status::shortcut("F9", "Theme")]));
        tree.card(ui, None, shell.page.left_strip(400.0).top_strip(200.0), Card::new("Output"), |_, card, area| {
            let mut area = area.content;
            let slider = Slider::new(self.level, 0.0, 100.0).step(1.0).header("Level").show_value(0).on_change(Message::Set);
            card.add("Level", area.cut_top(Slider::<Message>::height(true), 8.0), slider);
            card.add("Mute", area.cut_top(32.0, 0.0).left_strip(120.0), Button::new("Mute").on_press(Message::Mute));
        });
        tree
    }
}

fn main() -> std::process::ExitCode {
    gui_1::run(Options::new("Volume", env!("CARGO_MANIFEST_DIR")), |_startup: &mut Startup| {
        Ok(Volume { level: 50.0 })
    })
}
```

| `Program` item | What it's for                                                                                        |
| -------------- | ---------------------------------------------------------------------------------------------------- |
| `Message`      | What a frame's input means to the program                                                            |
| `title`        | The window's title                                                                                   |
| `input`        | The program's own messages from a step's input, like shortcuts or a tick, applied after the widgets' |
| `update`       | Applies a message to the state, and can send more messages, ask the time, or close the window        |
| `view`         | Describes the interface from the state, as a `Tree` of widgets                                       |
| `prepare`      | Creates the program's GPU resources, once                                                            |
| `render`       | Draws the program's 3D into the frame, under the interface                                           |
| `state`        | What scripts save and check, as a JSON object                                                        |
| `script`       | Does a script's `Program` step                                                                       |

A frame takes its input in steps, in the order it happened, one for each event that does something,
like a press, a key or the wheel. Each step finds its input on the tree that the step before laid
out, then calls `input`, `update` for each message, and `view`. The last step's tree is drawn, so a
second click in a frame lands on the menu that the first one opened, and everything that a frame's
input causes shows in that frame.

`ui.time()` is the frame's in each of its steps. `ui.delta()` is 0 until the frame's last step, so a
simulation that `input` ticks by it moves once a frame, after all of the frame's events. That holds
only if a tick of no time moves nothing: skip the simulation's step then, but still take one-off
presses. `ui.last_step()` is for what a program does once a frame.

## The design system

Use the theme's roles, the tokens and the controls' metrics instead of values of your own:

- `ui.theme()` has WinUI's theme resources, like `text_primary` for TextFillColorPrimary, and
  `theme.data`, the colors of graphs' series. Color with it every frame, as `F9` or
  `ui.toggle_theme()` switches it.
- `tokens` has Fluent's spacing, corner radii and type ramp, and the page's sizes.
- `controls` has the sizes, paddings and parts of WinUI's controls.
- `Icon` has Fluent's system icons.

Unlike in WinUI, nothing casts a shadow, and changes show whole in the frame that makes them. Only
what must move to do its job does, like an indeterminate progress ring. Widgets of a program's own
follow the same rules.

## Widgets

A widget is a value that `view` adds with `tree.add(name, rect, widget)`, or with `tree.draw(rect,
widget)` if it's only looked at, like text. Its reaction is a message, like
`on_press(Message::Save)`, or a function that makes one from its value, like
`on_change(Message::Set)`. Its name must stay the same from frame to frame, and is what scripts and
tests point at. The element that `tree.add` returns has `set_enabled`, which a container's children
inherit, `set_tooltip` and `set_context_menu`.

WinUI's controls have WinUI's names: `Button`, `HyperlinkButton`, `ToggleButton`, `CheckBox`,
`RadioButton`, `ToggleSwitch`, `Slider`, `NumberBox`, `ComboBox`, `TextBox`, `ColorPicker`,
`ListView`, `SelectorBar`, `MenuBar`, `Expander`, `InfoBar`, `ScrollBar`, `ProgressBar` and
`ProgressRing`. The others are:

| Widget                                                            | What it is                                                              |
| ----------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `Tree::shell`                                                     | The page's app bar, menu row, notices and status bar, around its `page` |
| `Tree::card`, `Tree::sized_card`                                  | A card with children, and one as tall as its content                    |
| `Form`                                                            | Lays a card's content out from top to bottom, with headers              |
| `Dialog`                                                          | WinUI's ContentDialog                                                   |
| `Button::menu`                                                    | A button that opens a menu                                              |
| `RadioGroup`                                                      | A column of radio buttons that picks an item by its index               |
| `Segmented`                                                       | Segments of equal width, with text, icons, or both                      |
| `ColorField`, `Palette`                                           | A color's hex field, and swatches to pick one from                      |
| `ScrollArea`                                                      | Content taller than its area                                            |
| `View`                                                            | A 3D view's area, which sends what the pointer does in it               |
| `Canvas`                                                          | A program's own graphics, drawn with a `Painter`                        |
| `Cover`, `Group`                                                  | A surface that stops the pointer, and a bare grouping                   |
| `CursorView`                                                      | One of the pointer's looks, as a picture                                |
| `Text`, `Spans`, `Field`, `Badge`, `Keycaps`, `Swatch`, `Divider` | Text, label-value rows, and other things that are only looked at        |

For a 3D view in a card, give the card `with_view()`, which leaves a hole for what `render` draws.

A widget of a program's own implements `Widget`. What it keeps between frames, like a scroll offset,
goes in `ctx.memory::<T>()`, which `view` reads with `Ui::memory`. If it takes the wheel, its
`Sense` must say so, or what it's in scrolls under it.

## Input

All input comes from [GameInput](../game-input/README.md), which every program needs installed to
start, even one that doesn't read it.

- Widgets act on a press and not on its release, which only ends a drag.
- The mouse's motion moves the interface's own pointer, which the frames draw. In Windows' cursor
  mode, which `Ctrl+Shift+Alt+F11` switches to and from, the pointer follows Windows' cursor
  instead. Windows' cursor can't leave the window in either while the window has focus.
- Only text fields take keyboard focus, so menus and dialogs close with a press, and not with Esc.
  Text is typed as on a US keyboard, whatever Windows' keyboard layout is, without Caps Lock or key
  repeat.
- `ui.key_pressed`, `ui.key_down` and `ui.shortcut` don't see the keys that a text field with focus
  takes, or any keys while a dialog is open. `ui.input()` has all of the step's input.
- `F9` is the library's, and switches the theme.
- Without focus, a program gets no input. As focus goes, everything held is let go of, as if the
  user had. A program that reads GameInput itself finds focus in `Devices::focused`.
- With `Options::gamepad`, `ui.gamepad()` is every gamepad at once.
- `startup.devices` has the devices and their readings, for programs that show them or run gamepads'
  motors.

## Window setup

Everything is in logical pixels, each 1.5 of the screen's: layout, the pointer, tests and scripts.
The renderer, and a program's 3D, draw in the screen's. The program has `ui.bounds()`, the window
without the [PerfBar](#perfbar) along its top. A 3D view may fill the whole window.

## Settings and the command line

`Settings.json`, in the program's folder, has these settings, which the library reads into
`startup.common`, and the program's own, which it reads from `startup.settings`. A missing file is
written with every default. A wrong setting has its default, and a notice under the app bar says
what's wrong.

| Setting  | Value                                                                       |
| -------- | --------------------------------------------------------------------------- |
| `Theme`  | `"Light"` or `"Dark"`                                                       |
| `Cursor` | `"GameInput"`, the interface's own pointer, or `"Windows"`, Windows' cursor |

| Argument          | What it does                                                              |
| ----------------- | ------------------------------------------------------------------------- |
| `--display <id>`  | Opens on the display. It's required                                       |
| `--no-activate`   | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`      | Reads no input                                                            |
| `--theme <theme>` | Starts `Light` or `Dark`, whatever `Theme` says                           |
| `--script <path>` | Runs a script instead of the user's input, with `--output <folder>`       |

## Input latency

The main loop waits until the GPU has finished the last frame and DXGI can take another. Only then
does it read the input, build the frame, draw it and present it, so that a frame's input is as fresh
as it can be.

## PerfBar

The PerfBar, along the top of every program's window, shows:

| Stat            | What it is                                                                                       |
| --------------- | ------------------------------------------------------------------------------------------------ |
| `FPS`           | Frames a second                                                                                  |
| `Input latency` | The mean input latency of every GameInput reading                                                |
| `Lookback`      | How many seconds back the stats look                                                             |
| `Mode`          | How frames reach the screen, one of [PresentTiming](../present-timing/README.md)'s present modes |
| `Flip`          | `immediate` if the display took the newest frame at once, or `at refresh` at its next refresh    |

A reading's input latency is from when Windows got the device's report to when the display took the
first frame that shows it. It leaves out what software can't see: the time in the device before
that, and the display's scanout and response after it. To see the latency of clicks or keys alone,
keep the mouse still and disconnect the gamepads. In Windows' cursor mode, it's still the frames'
latency, and not the cursor's.

Input latency needs an elevated administrator, or the **Performance Log Users** group.

## Testing

### Headless

`Headless` runs a program's frames without a window or a GPU, with input that the test makes up, on
a fixed clock:

```rust
let mut app = Headless::new(Volume { level: 50.0 });
app.click("Mute");
assert_eq!(app.program.level, 0.0);
app.key(Key::F9);
assert_eq!(app.ui.theme().kind, ThemeKind::Dark);
```

A gesture, like `click`, `key` or `drag`, runs a frame for its press and more for the rest, so a
test after one can't tell that an effect came a frame late. To test what an input does in its own
frame, use `press`, `hold` or `send`, or `queue` several events and run them with `frame`.

`render` draws the last frame with the GPU, for tests that check pixels.

### Scripts

A program run with `--script` takes its input from the script, on a fixed clock, and saves its
frames and state. [RunInBackground](../../Program/RunInBackground/README.md#scripts) runs them.

```json
{
  "Steps": [
    { "Frame": 1, "Click": "Mute" },
    { "Frame": 3, "Drag": { "From": "Level", "To": [400, 300], "Frames": 10 } },
    { "Frame": 20, "Key": "Ctrl+S" },
    { "Frame": 20, "Expect": { "Level": 100, "Interface": { "Popup": null } } },
    { "Frame": 22, "Capture": "Saved" }
  ]
}
```

Each step has a `Frame`, from 1, and one of these. A frame is a 60th of a second, or the script's
`FrameTime` in seconds.

| Step          | Value                                                                                                                                                          |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Move`        | A point: a target's name, for its middle, `[x, y]` in the window, or `{ "Target": name, "At": [x, y] }`, with `At` in fractions of the target's size           |
| `Press`       | A point, or `{ "At": point, "Button": "Right" }`                                                                                                               |
| `Release`     | `true` for the left button, or `"Right"` or `"Middle"`                                                                                                         |
| `Click`       | A point: a press, and its release the next frame                                                                                                               |
| `DoubleClick` | A point: two clicks, a frame apart                                                                                                                             |
| `Drag`        | `{ "From": point, "To": point, "Frames": n, "Button": name }`: a press, a move a frame, and a release. `Frames` and `Button` are optional                      |
| `Scroll`      | `{ "At": point, "Notches": n }`, up for more than 0                                                                                                            |
| `Key`         | A key, like `"F2"` or `"Ctrl+S"`: pressed, and let go of the next frame                                                                                        |
| `Hold`        | The keys to hold from now on, like `["W", "Shift"]`. `[]` lets go of them                                                                                      |
| `Type`        | Text that a US keyboard can type                                                                                                                               |
| `Gamepad`     | The gamepad from now on: `LeftStick` and `RightStick`, each `[x, y]`, `LeftTrigger`, `RightTrigger`, and `Buttons`, a list of names in `GamepadButtons::NAMES` |
| `Capture`     | A name: saves the frame as `<name>.png` and the state as `<name>.json`                                                                                         |
| `Expect`      | What the state must have: only the members it names are checked                                                                                                |
| `Program`     | A step for the program's `script`                                                                                                                              |

A step points at targets where the frame before it showed them. `Capture` and `Expect` see the state
after the frame's input, so put an `Expect` on the frame of the input that it checks: a later one
can't tell that an effect came a frame late. For an effect of time, like a tooltip, expect it on the
frame that it starts, and expect that it hasn't on the frame before.

The state is the program's, and the interface's as `Interface`: `Theme`, `Size`, `Pointer`,
`Hovered`, `Pressed`, `Focused`, `Popup`, `Dialog`, `Tooltip`, and `Targets`, which has every
widget's `Area`, `Kind`, `Enabled` and `Label` by name. Menu items are named after their menu and
label, like `Menu/File/Menu/Save`, and a dialog's buttons like `Question/Primary`.

A scripted run must read and write its files in `startup.data_folder`, which is its output folder.
