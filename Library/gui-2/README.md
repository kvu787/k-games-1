# gui.aseprite

- Background = #ffffff
- Everything else = #ffffff and #000000
- Spacing
  - 1 px between character on the same line
  - 2 px between lines of text
  - Minimum 2 px between the edge of the screen and anything else
- Widgets
  - Cursor
  - Card
  - Perfbar
  - Select box
    - This is still WIP and shouldn't be implemented
  - Menu bar
    - This is still WIP and shouldn't be implemented
- Top-right corner icons
  - Cursor button = Switch between Windows OS cursor and GameInput cursor
  - X button = Close program

# Gui2

KGames' second user interface library, for Win32 and Direct3D 12, in the pixel style that
[gui.aseprite](gui.aseprite) draws: black and white, in one pixel font. Each pixel of the art is
2 × 2 of the screen's. [SpinningCarTest2](../../Program/spinning-car-test-2/README.md) is a program
on it.

Programs need an NVIDIA GPU, as NVIDIA Reflex paces every frame, and
[GameInput](../game-input/README.md) installed.

## A program

A program is its state, what input means to it, and a description of what it shows:

```rust
use gui_2::{Context, InfoCard, Key, Options, Program, Startup, Tree, Ui};

#[derive(Clone)]
enum Message {
    Count,
}

struct Counter {
    count: u32,
}

impl Program for Counter {
    type Message = Message;

    fn title(&self) -> String {
        "Counter".to_string()
    }

    // Space counts.
    fn input(&self, ui: &Ui) -> Vec<Message> {
        if ui.key_pressed(Key::SPACE) { vec![Message::Count] } else { Vec::new() }
    }

    fn update(&mut self, message: Message, _ui: &mut Context<Message>) {
        match message {
            Message::Count => self.count += 1,
        }
    }

    // A test program's card, at the window's bottom left.
    fn view(&self, ui: &Ui) -> Tree {
        let mut tree = Tree::new();
        let count = self.count.to_string();
        let card = InfoCard {
            title: "Counter",
            description: "Counts the presses of Space",
            rows: &[("Presses", &count)],
            keys: &[("Space", "Count")],
        };
        tree.info_card(ui, &card);
        tree
    }
}

fn main() -> std::process::ExitCode {
    gui_2::run(Options::new("Counter", env!("CARGO_MANIFEST_DIR")), |_startup: &mut Startup| Ok(Counter { count: 0 }))
}
```

A frame takes its input in steps, one for each event that does something, like a press or the wheel.
In each step, `input` makes messages, and `update` applies them in order, with any that it sends.
After the last step, `view` builds the tree of widgets that the frame shows.

- `ui.delta()` is 0 before a frame's last step, so a simulation that `input` ticks in every step
  moves once a frame, as long as a tick of no time moves nothing.
- `prepare` makes what the program draws with on the GPU, once, and `render` draws its 3D under the
  interface, in the screen's pixels.
- `state` and `script` are for [scripts](#testing).
- `Context::close` closes the program.

## Widgets

Everything is laid out in the art's pixels, with the spacing in `tokens`. A program's cards go in
`ui.bounds()`, which is the window under the PerfBar.

`tree.add(name, rect, widget)` adds a widget under a name that scripts and tests find it by, and
`tree.draw(rect, widget)` adds one that they don't see. A program makes its own by implementing
`Widget`. Widgets can't be clicked: a program reads the mouse itself.

| Widget     | What it is                                                                                                                                     |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `Card`     | A white box with a black border, and what's in it: `tree.card`                                                                                 |
| `Text`     | A line of text, cut at its rectangle's right edge                                                                                              |
| `InfoCard` | A test program's card, at the window's bottom left: `tree.info_card`. `InfoCard::toggled` says when `F2`, which shows and hides it, is pressed |

## Input

- `ui.key_pressed` and `ui.shortcut` say what was pressed in the step. `ui.input()` has the rest:
  the keys held, the mouse's buttons and wheel, and the pointer and how far it moved, which already
  has the mouse sensitivity in it.
- With `Options::gamepad`, `ui.gamepad()` is every gamepad at once.
- As the window loses focus, everything held is let go of, and without focus there's no input.
- Windows' window shortcuts, like `Alt+F4`, do nothing.
- A program that shows the devices themselves, or runs gamepads' motors, reads `startup.devices`.

## Settings and the command line

`Settings.json`, in the program's folder, has these settings, and the program's own, which it reads
from `startup.settings`. A missing file is written with every default. A wrong setting has its
default, and `InfoCard` says what's wrong.

| Setting       | Value                                                                                                                       |
| ------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `Cursor`      | The cursor that the program starts with: `"GameInput"`, which the interface draws and GameInput's mice move, or `"Windows"` |
| `ReflexBoost` | `true` or `false`: whether the program starts with NVIDIA Reflex's boost                                                    |

Reflex's boost keeps the GPU in its highest power state, and is on by default because without it, a
program that draws little lets the GPU drop to a lower one, and some frames come late.

| Argument                     | What it does                                                              |
| ---------------------------- | ------------------------------------------------------------------------- |
| `--display <id>`             | Opens on the display, or on the primary one for `Primary`. It's required  |
| `--no-activate`              | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`                 | Reads no input                                                            |
| `--reflex-boost <on or off>` | Overrides `ReflexBoost`                                                   |
| `--script <path>`            | Runs a script instead of the user's input, with `--output <folder>`       |

[IdentifyDisplays](../../Program/identify-displays/README.md) prints the displays' identifiers.

## PerfBar

The bar along the top of every program is about the last second's frames. Its buttons switch the
cursor and close the program.

- `Input latency` is the mean time from when Windows got each input to when the display took the
  first frame that shows it. It leaves out the time in the device, scanout, and the display's own
  processing and response.
- It needs an elevated administrator or the **Performance Log Users** group (see
  [PresentTiming](../present-timing/README.md#privileges)).
- A moving mouse or a gamepad gives most of the inputs. To see the latency of key presses or clicks
  alone, keep the mouse still, and disconnect the gamepads.
- `Flip` is `immediate` if the display took the newest frame at once, which doesn't tear with
  G-SYNC, or `at refresh`.

## The font and the sprites

Programs read these as they start, and one doesn't open if a file breaks these rules, and says
what's wrong.

- [Font/glyphs.aseprite](Font/glyphs.aseprite): its `grid` layer outlines a cell for each glyph,
  over the glyph's outer pixels, and its `glyphs` layer draws the glyphs. The cells are all one
  size, and nothing is drawn outside them. Its other layers are left out.
- [Font/glyphs.txt](Font/glyphs.txt): a line for each row of cells, with each cell's character. A
  character without a cell shows as a box, and one that isn't ASCII as `?`.
- [sprites/cursor.aseprite](sprites/cursor.aseprite): the pointer, whose top left corner is the
  point that clicks.
- `sprites/cursor_button.aseprite` and `sprites/close_button.aseprite`: squares as tall as the
  PerfBar.

Each pixel of a sprite is opaque or transparent.

## Testing

`Headless` runs a program's frames without a window, at 60 frames a second, with input that the test
makes up:

```rust
let mut app = Headless::new(Counter { count: 0 });
app.key(Key::SPACE);
assert_eq!(app.program.count, 1);
```

- `hold`, `release_key`, `move_point`, `send` and `send_message` run one frame. `key` and `key_with`
  run two, the second with the releases, so test what a press does on its own frame with `hold` or
  `send`.
- `queue` and `queue_move` add input to the next frame, which `frame` runs. `frame_input` runs a
  frame with a delta of the test's own.
- `area`, `label` and `shows` find the last frame's widgets by name, and `render` draws that frame
  offscreen, with the program's 3D.

A script gives the program its input instead of the user, on a fixed clock.
[RunInBackground](../../Program/RunInBackground/README.md#scripts) runs them:

```json
{
  "Steps": [
    { "Frame": 1, "Key": "Space" },
    { "Frame": 1, "Expect": { "Interface": { "Widgets": { "InfoCard/4": { "Label": "Presses = 1" } } } } },
    { "Frame": 3, "Key": "Ctrl+Shift+Alt+F11" },
    { "Frame": 3, "Expect": { "Interface": { "CursorMode": "Windows" } } },
    { "Frame": 4, "Capture": "WindowsCursor" }
  ]
}
```

Each step has a `Frame`, from 1, and one of these. `FrameTime`, beside `Steps`, is the seconds
between frames, 1/60 by default.

| Step      | Value                                                                                                                                                             |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Move`    | A point: a widget's name, which is its middle, `[x, y]` in the window, or `{ "Widget": name, "At": [x, y] }`, a place in a widget as fractions of its size        |
| `Press`   | A point, or `{ "At": point, "Button": "Right" }`                                                                                                                  |
| `Release` | `true` for the left button, or a button's name                                                                                                                    |
| `Scroll`  | `{ "At": point, "Notches": n }`, up for more than 0                                                                                                               |
| `Key`     | A key, like `"F2"` or `"Ctrl+S"`: pressed, and let go of the next frame                                                                                           |
| `Hold`    | The keys to hold from now on, like `["W", "Shift"]`; `[]` lets go of them                                                                                         |
| `Gamepad` | The gamepad from now on: `LeftStick` and `RightStick`, each `[x, y]`, `LeftTrigger`, `RightTrigger`, and a list of `Buttons`. `"Connected": false` disconnects it |
| `Capture` | A name: saves the frame as `<name>.png` and the state as `<name>.json`                                                                                            |
| `Expect`  | What the state must have: every member it names must match, numbers to a millionth                                                                                |
| `Program` | A step for the program's `script`                                                                                                                                 |

- Keys and buttons have the names in `src/input/devices.rs`. A script can't press
  `Ctrl+Shift+Alt+F12`.
- A step points at the widgets of the frame before it. Frame 0 draws those that frame 1's point at.
- A frame's `Capture` and `Expect` steps come after its input. Put an `Expect` on the frame of the
  input that it checks: a later one can't tell that an effect was a frame late.
- The run ends after the last frame that the steps' input reaches, like a key's release. It fails if
  the program closes before the script's last step.
- Captures don't show the pointer.
- The program reads and writes its files in the output folder, through `startup.data_folder`.

The state is the program's `state`, and `Interface`: `Size`, `CursorMode`, `ReflexBoost`,
`MouseSensitivity`, `Pointer`, and `Widgets`, with every named widget's `Area`, `Kind` and `Label`.
`InfoCard`'s lines are `InfoCard/0`, `InfoCard/1` and so on, and what's wrong with `Settings.json`
is `Notice/0` and so on. The PerfBar's buttons are `CursorButton` and `CloseButton`.

`Test/gui-2` tests the library. One of its tests times real frames, so run it on an idle machine:

```powershell
cargo test -p gui-2-tests --test reflex -- --ignored
```
