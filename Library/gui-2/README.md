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

KGames' second user interface library, for Win32 and Direct3D 12, in the exact pixel style that
[gui.aseprite](gui.aseprite) draws. Everything is whole pixels of the screen, in one pixel font,
pure black and white, with nothing antialiased, filtered or blended across pixels' edges, but for
[the pointer](#the-pointers-sprite), which is anywhere between them. It owns the window, reads the
input, runs the main loop, draws the widgets on the GPU, and runs scripts and headless tests. Its
widgets so far are the [PerfBar](#perfbar), its [buttons](#buttons), cards of text, and a test
program's card, which [SpinningCarTest2](../../Program/spinning-car-test-2/README.md) shows. Only
the buttons can be clicked so far.

A program is its state, what each frame's input means to it, and a description of what it shows
from that state. Each frame, the main loop reads the newest input and takes it in steps, in the
order it happened, one for each event that does something, like a press, a key or the wheel, so
that each event sees the state that the ones before it left, as a Win32 window's messages do. In
each step, the program's `input` turns the step's input into messages, and `update` applies each
message to the state, in order, each seeing what the one before left. After the frame's last step,
a read-only `view` builds a tree of widgets from the state, which is drawn and presented. So
everything a frame's input causes shows on that same frame, and nothing is retained between frames
but the program's state. A program's widgets can't be clicked: they only show, and programs read
the mice themselves.

## A program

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

`Test/gui-2/tests/basics.rs` runs this example. A program that draws 3D draws it in `render`,
under the interface, as SpinningCarTest2 does, and `prepare` makes what it draws with, once.

## Layout

Everything is laid out in the screen's pixels, as gui.aseprite draws it (`design/tokens.rs`):

| Between                                                                                        | Pixels |
| ---------------------------------------------------------------------------------------------- | ------ |
| Characters                                                                                     | 1      |
| Lines of text                                                                                  | 2      |
| A card in a corner of the window, like a test program's, and the window's edges                | 10     |
| The PerfBar's [buttons](#buttons), which fill its height, and the window's top and right edges | 0      |
| A card's border and what's in it                                                               | 4      |
| Everything else: text and the edges of what it's in, like the PerfBar's, and widgets           | 2      |

Lines, like the one under the PerfBar, its dividers and a card's border, are 2 pixels thick. Text
is the pixel font at its own size, in one style. So every size comes from the font's glyphs and
these, and follows the font if its glyphs change size: with 6 × 13 glyphs, characters are 7 pixels
apart, and lines 15. A widget's rectangle is in the window's pixels, with its edges at whole pixels.

## Colors

Everything is in gui.aseprite's two colors: white for surfaces, like the window's, the PerfBar's
and a card's, and black for text and lines.

## Widgets

A widget is a value that implements `Widget`, which says its kind, what it says, and how it draws.
`view` adds widgets to the frame's tree with `tree.add(name, rect, widget)`, whose name scripts and
tests find it by, or with `tree.draw(rect, widget)` for one they don't see. gui-2 has these so far:

| Widget                                                   | What it is                                                                                                                                                                                                                                                                                                        |
| -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Card` (`widgets/card.rs`)                               | A white box with a black border 2 pixels thick, and what's in it 4 pixels inside the border, `tree.card`                                                                                                                                                                                                          |
| `Text` (`widgets/text.rs`)                               | A line of text, cut at its rectangle's right edge                                                                                                                                                                                                                                                                 |
| `InfoCard` (`widgets/info_card.rs`)                      | A test program's card, `tree.info_card`: a line each for the program's name and what it shows, the GPU, the display, its own fields and keys as `<label> = <value>`, and what's wrong with `Settings.json`. It's as big as its lines, 10 pixels from the window's bottom left corner, and `F2` shows and hides it |
| The PerfBar, its buttons, the error page and the pointer | The library's own (`widgets/shell.rs`, `widgets/buttons.rs`, `widgets/pointer.rs`)                                                                                                                                                                                                                                |

A program can make widgets of its own.

## The pixel font

The font is what [Font/glyphs.aseprite](Font/glyphs.aseprite) draws and
[Font/glyphs.txt](Font/glyphs.txt) maps, which programs read as they start, with
[Library/aseprite](../aseprite/README.md) (`src/drawing/font.rs`). It reads two of
`glyphs.aseprite`'s layers, in its first frame, whether they're visible or not, and leaves out the
rest, like its background:

| Layer    | What it has                                                                   |
| -------- | ----------------------------------------------------------------------------- |
| `grid`   | A cell for each glyph, which its outline marks, over the glyph's outer pixels |
| `glyphs` | The glyphs, each in its cell                                                  |

`glyphs.txt`'s lines are the grid's rows of cells, top to bottom, and each line's characters are
its row's cells, left to right:

| Row | Glyphs                                                   |
| --- | -------------------------------------------------------- |
| 1   | `0` to `9`                                               |
| 2   | `A` to `Z`                                               |
| 3   | `a` to `z`                                               |
| 4   | Space, which is blank, then the symbols, from `'` to `_` |

So every one of ASCII's printable characters has a glyph. Every other character, like tab, shows
the box: the outline of a glyph's whole cell. A character that isn't ASCII shows as `?`. The font
finds the cells in the grid, rather than at fixed places, so rows and cells can be added:

- A row of cells is a run of the grid's rows of pixels with ink, and a cell is a run of columns of
  pixels with ink, in its row, from the first to the last of its rows with ink in them. So a cell's
  outline and the lines across it, like its baseline, are all one cell. A pixel has ink if it isn't
  wholly transparent.
- The cells are all the same size, which is a glyph's, so the font is monospaced. A glyph is every
  pixel of the `glyphs` layer in its cell, with its alpha as its coverage. The `glyphs` layer
  draws nothing outside the cells.
- `glyphs.txt` has as many lines as the grid has rows, each with as many characters as its row has
  cells, and each character once, of ASCII's printable characters and tab.

If any of that doesn't hold, a program doesn't open, and prints what's wrong. The interface's
characters are 1 pixel apart, and its lines 2, whatever the gaps between the cells are.

## The pointer's sprite

The pointer that the interface draws, in GameInput's cursor mode (see [Input](#input)), is what
[cursor.aseprite](sprites/cursor.aseprite) draws: an arrow, white with a black outline, so that it shows on
the interface's white and over a 3D view. Programs read it as they start, with
[Library/aseprite](../aseprite/README.md) (`src/widgets/pointer.rs`): its first frame, with its
visible layers flattened, whatever its size.

- Each of its pixels is as big as a pixel of the screen, in its own color.
- Its hot spot, the point that clicks, is the canvas's top left corner.
- Each pixel is opaque or transparent, as it's pixel art, and at least one is opaque.

If the file can't be read, or any of that doesn't hold, a program doesn't open, and prints what's
wrong.

The canvas's top left corner is drawn at the pointer's position, which is anywhere between pixels:
nothing snaps it to them. So the pointer is antialiased, by
[Library/antialiasing](../antialiasing/README.md): each pixel of the screen shows the sprite's
pixels that lie on it, each by how much of it they cover, over what's there, all of it added up in
linear light, so that the pointer is as bright wherever it is. On a whole pixel, those are the
sprite's own pixels, and between pixels, its edges are spread over two.

That linear light is the sRGB standard's, for sRGB monitors, on purpose:
[Library/antialiasing](../antialiasing/README.md#blending-for-srgb-monitors) says why.

## Drawing

What the interface draws is quads (`drawing/painter.rs`): rectangles of whole pixels, each filled
with a color, or with a glyph whose pixels are each a pixel of the screen. A widget draws with a
`Painter`, in the window's pixels: `fill` and `outline` round a rectangle's edges to whole pixels,
`text` starts at a whole pixel, and everything is cut to the clip that it's drawn in as its quads
are made. They draw in the order they're made: the program's widgets, then the PerfBar. Over all of
them is [the pointer](#the-pointers-sprite), which isn't one of them: the list only has where it is.
The renderer (`drawing/renderer.rs`) draws the frame's quads in one instanced draw call, over what
the program drew, and their pixel shader (`Shaders/Pixels.hlsl`) finds the glyph's pixel under each
of the screen's with integer math, from an atlas of the glyphs that goes to the GPU once. Then
[Library/antialiasing](../antialiasing/README.md) draws the pointer, in a draw call of its own, from
its sprite, which goes to the GPU once too. `DrawList::draw_on_cpu` draws the quads on the CPU,
which the tests check the GPU's frames against, pixel for pixel. They check that the pointer is its
sprite's pixels on a whole pixel, and Library/antialiasing's drawing of them between pixels, whose
own tests check its pixels against how much of each of the sprite's lies on them.

## Input

All input comes from [GameInput](../game-input/README.md): keyboards, mice and gamepads. Every
program needs GameInput 4.1.324 installed, as that README says, and doesn't start without it, not
even in a scripted run or with `--no-input`, which don't read it. `platform/input_devices.rs`
reads every device's readings once a frame, right before the frame, and `input/reader.rs` turns
them into the interface's events, with the window's focus changes among them. The window's
messages bring none of it. GameInput puts every device's readings in one stream, in the order the
input happened in, and each frame walks it as Microsoft's documentation and its GameInputSequential
sample do: from the last reading it handed out, with `GetNextReading`, until there's nothing newer.
So a frame hands out every reading since the last one once, in the stream's order, which nothing
after it changes: the readings aren't sorted, merged or told apart by their times, which GameInput
says can't tell readings apart. GameInput's history is short, about 513 readings, about 70 ms of a
gamepad that reads thousands of times a second, so a frame that takes longer than that loses its
place, and starts over from the history's start, after the newest reading of each device that has
none left in it. Only the readings that left the history are lost, and no device keeps what it
held before them, like a key let go of in them.

The library leaves GameInput's background input off, as it is by default, so GameInput gives a
program input only while it has focus. On, it would give input without focus too, but GameInput
then reads gamepads in Xbox 360 mode on a timer instead of as they report: on the development
machine, with GameInput 4.0.306, two GameSir controllers in Xbox 360 mode that report 8,000 times a
second gave a focused window 64 readings a second with it on, and about 7,500 with it off.
Nothing in KGames calls `EnableBackgroundInput`, so it stays off. As a window
loses focus, GameInput gives it a reading of each device at rest, which lets go of everything held,
and none after that. As focus comes back, it doesn't report keys or mouse buttons that are held from
before, but reports gamepads' whole state, their held buttons too.

- Keys are the keys that keyboards hold down. Shift, Ctrl and Alt are the same keys on the left
  and the right. A held key doesn't repeat: GameInput's readings don't, and KGames doesn't make
  repeats of its own.
- The mouse's buttons, wheels and motion come from mice, the motion as `Event::MouseMoved`, in
  GameInput's counts. The pointer is the interface's, as SDL's relative mode keeps one: it starts
  in the middle of the window with the mice's first event, and carries on from where it is after
  that, except that as the window starts to keep Windows' cursor, below, it's placed where
  Windows' cursor is, or in the middle if that's outside the window, as `Event::PointerPlaced`,
  which isn't motion and isn't in `Input::pointer_delta`. The motion moves it, its counts times
  the [mouse's sensitivity](#mouse-sensitivity), in parts of a pixel, worked out in f64, inside
  the window, in the events' order, so a press lands where the pointer was as its button went
  down, and a key after a move sees the pointer where it went. Only mice's relative motion moves
  it, not a pen's or a touch screen's absolute positions. Tests and scripts point at places, which
  become the motion that takes the pointer there from where it is, and lands on the place exactly.
  In Windows' cursor mode, below, Windows' cursor moves it instead.
- In GameInput's cursor mode, which programs start in by default, while the window has focus and is
  the foreground window, Windows' cursor is hidden over it and kept inside its client area, as far
  as it's on the screens, so that no click goes to a window beside it, and the interface draws the
  pointer over everything, in exactly the frames in which Windows' cursor is hidden. It's the pixel
  art that [cursor.aseprite](#the-pointers-sprite) draws, antialiased, with its top left corner
  where the pointer is, parts of a pixel and all. A click on the window that gives it focus
  keeps the cursor as its button goes down, which Windows says with `WM_MOUSEACTIVATE`. A click
  that was going on elsewhere as the window got focus, like a drag in another program, or onto the
  window's taskbar button, which brings it to the front, puts that off until it's let go of, so
  that the drag isn't kept on the window. While the window doesn't keep the cursor, the mice's
  input doesn't reach the interface, so the pointer stays where it was, undrawn, and the buttons
  that the mice pressed are let go of as that starts. As the window starts to keep the cursor
  again, the pointer is placed where Windows' cursor is, so it shows where the click that gave the
  window focus was, or where the cursor was left, and not where focus last went. If Windows' cursor
  is outside the client area, like on another display as Alt+Tab gives the window focus, the
  pointer is placed in the middle of the client area instead, and not at its edge, where the
  confinement puts Windows' cursor, hidden. As it loses focus, like with Alt+Tab, the Windows key or minimizing, and as it closes,
  Windows' cursor goes where the pointer was, as SDL puts it, where it shows once the window is
  left, unless the program that got focus has confined the cursor already, whose confinement the
  window leaves alone, or the window is minimized. The next bullet says how Windows' cursor mode
  differs. `platform/cursor.rs` decides all of it, on what Windows says as the main loop checks
  focus on every pass, and `Test/gui-2/tests/cursor.rs` tests it. So the windows beside it
  and the taskbar can't be reached with the mouse while the window has focus: Alt+Tab or the
  Windows key leave it. A window that's always on top over it, like Task Manager's can be, still
  gets the clicks under Windows' hidden cursor, which goes its own way inside the client area,
  apart from the pointer. A run whose input is a script's, or that has none, leaves Windows' cursor
  alone and doesn't draw the pointer, and `Headless::draw_pointer` makes a test's frames draw it.
- `Ctrl+Shift+Alt+F11`, or the [cursor button](#buttons), switches between that pointer,
  GameInput's cursor mode, and Windows' cursor mode, from whichever the `Cursor` setting started
  the program in. In Windows' cursor mode,
  Windows' own cursor points: Windows moves it, with its pointer speed and acceleration, and draws
  it over the frames, as its hardware cursor, so it moves at once, whatever the frame rate, as the
  arrow. The interface doesn't draw the pointer then, which follows Windows' cursor: the window finds
  where it went as the main loop checks focus, on every pass, which a move of the cursor over the
  window wakes, timed on the clock that input is, and the reader puts each of those moves among
  GameInput's readings by its time, as `Event::PointerMoved`, which is motion, unlike
  `Event::PointerPlaced`, so a camera that the pointer turns moves with it. So a press
  lands where Windows' cursor was found last before the button went down, which can be a little
  before it went. The mice's motion moves nothing in that mode, but their buttons and wheels come
  from GameInput as ever, in the stream's order with the keys. The window keeps the cursor as in
  GameInput's mode, inside the client area, shown, and as the window starts to keep it, Windows'
  cursor goes to the middle of the client area if it was outside, where the pointer is placed. As
  focus goes, it's let go of where it is. A frame's input is all read in one mode, the one that
  the frame before left. So the switch is in the frame that it's pressed in, which is drawn in the
  new mode, and the next frame's input is read in it: all of that frame's motion, after the press
  too, moves the pointer as the old mode does. As the frame leaves GameInput's mode, Windows'
  cursor shows where the frame left the pointer, which it went its own way from while it was
  hidden, before the frame is presented, and as it leaves Windows' mode, Windows' cursor hides,
  and the pointer goes on from where Windows' cursor took it. Two switches in a frame leave the
  mode as it was. A switch while the window doesn't keep the cursor only changes how it keeps it
  next, and so does the `Cursor` setting, which the window takes on before it ever has focus. The
  shortcut is the interface's: it's `F11`'s press while Ctrl, Shift and Alt are held, which the
  interface takes in its step, so no program gets that press, or the key's release. The presses of
  the modifiers before it reach the program, as any keys do, and `F11` alone, with fewer of them, or
  pressed before them, is a key like any other. Scripts and tests press it like any shortcut.
- A device that's unplugged lets go of what it held after the frame's readings, as GameInput
  doesn't say when it went.
- `ui.key_pressed` and `ui.shortcut` are for programs' shortcuts, and `ui.key_down` for keys held.
  `ui.input()` has all of the step's input: the mice's buttons and wheels, and the pointer and how far
  it moved, too. A shortcut is its key's press with the modifiers held as the key went down, and two
  of its presses in a frame are two.
- The window's focus isn't input, and a program never hears of it. Without focus, the window
  has no input at all, including the gamepad's. As focus goes, the reader lets go of everything
  still held on that step: a release for each key and mouse button whose press the interface
  got, and the gamepad at rest, so a program sees them let go of, as if the user had, and
  nothing stays held. GameInput's readings at rest as focus goes may come first, and let go of
  what they say on their own steps, as any reading does. The click that gives the window focus
  does only that, though the mice's motion moves the pointer while it's held, as the window keeps
  the cursor from its press. Keys and gamepad buttons held when it gets focus count once they're
  let go of, and their releases are never given: GameInput doesn't report the keys and the click,
  and the reader ignores the gamepad's held buttons until they're let go of. A reading from before
  the window got focus is input without it, even if GameInput is late with it and it comes in a
  later frame. Each gamepad's first reading in the frame that gets focus, or after it, is
  GameInput's reading of it as focus comes, whatever time GameInput gives it, so the buttons that
  it holds count once they're let go of too, but for those that another gamepad held already, with
  focus. A program that reads GameInput's readings itself, like GameInputDemo, gets the
  window's focus from `Devices::focused` and `Devices::focus_changes`.
- `Ctrl+Shift+Alt+F9` switches between the [frame pacers](#input-latency): from KGames' own, which
  every run starts with, to NVIDIA Reflex's, to none, and back to KGames'. The frame that it's
  pressed in has started already, so the PerfBar's `Pacer` and `Late` say the new one from that
  frame, and the new one starts the next frame. Each press in a frame switches it, so three leave
  it as it was. Switched to again, KGames' pacer starts again, with the next frame at once, and
  `Late` starts over on every switch. It switches in a run that doesn't pace too, like a scripted
  one, whose `Pacer` stays `off`. The shortcut is the interface's, like
  `Ctrl+Shift+Alt+F11`: it's `F9`'s press while Ctrl, Shift and Alt are held, which the interface
  takes in its step, so no program gets that press, or the key's release. `F9` alone, with fewer
  of the modifiers, or pressed before them, is a key like any other. Scripts and tests press it
  like any shortcut.
- Frames always wait for vertical sync (see [Input latency](#input-latency)), so there's nothing
  to switch: `Ctrl+Shift+Alt+F10`, which switches it in programs on
  [Library/gui-1](../gui-1/README.md), is keys like any others here, which reach the program.
- `Ctrl+Shift+Alt+F12` quits at once, without asking the program, and so does the taskbar's Close,
  which sends `WM_CLOSE`, whether the window is minimized, shows the error page, or neither. The
  [close button](#buttons) quits at once too. The frame's input before it happens, and nothing
  after it does. A program closes itself with `Context::close`, and the steps of its frame after
  the one that closes don't happen, as after the close button's. In a scripted run, that frame is
  still drawn, and its `Capture` and `Expect` steps happen, and a script with steps in later
  frames, which never run, fails.
- `Ctrl+Shift+Alt+F12` is the platform's, under the interface: it's `F12`'s press while Ctrl,
  Shift and Alt are held, as the interface has them, in any order before it, and the reader takes
  it from GameInput's keys, so no program gets that press, or the key's release. The presses of the
  modifiers before it reach the program, as any keys do. The interface stops the program if a
  frame's events press it, whoever made the events, and a script that presses it, whichever steps
  hold the modifiers, says so before it runs. `F12` alone, with fewer of the modifiers, or pressed
  before them, is a key like any other, and so is `F1`.
- `Alt+F4` is only two keys. Windows' own window shortcuts do nothing in the window, which
  swallows the system keys' messages, so Alt and F10 don't open the menu's keyboard mode,
  Alt+Space doesn't open the window's menu, and Windows doesn't close the window on Alt+F4. The
  shortcuts that Windows handles before any window sees them, like Alt+Tab and the Windows key,
  stay Windows'.
- `Ctrl+Shift+Alt+F9`, `Ctrl+Shift+Alt+F11` and `Ctrl+Shift+Alt+F12` are the library's in every
  program, which never gets them.
- With `Options::gamepad`, `ui.gamepad()` is every gamepad at once: a button is held while any
  gamepad holds it, a trigger is pulled as far as any pulls it, and each stick is the one pushed
  furthest, so a gamepad at rest never covers the one in use. Each change of its buttons is an
  event at its reading, so that a button pressed and let go of within a frame is a step with the
  press and one with the release, which `ui.input().gamepad_pressed` and `gamepad_released` see.
- Programs that show the devices themselves, or run gamepads' motors, like GameInputDemo, read the
  frame's readings and device events from `startup.devices`, which the interface reads them with,
  and the devices connected now, `connected()`, for the frames that they don't run in, like those
  that show the error page of a wrong window setup.

### Mouse sensitivity

The mouse's sensitivity is how far the pointer moves for each count of the mice's motion, in
pixels. Every run starts with `MOUSE_SENSITIVITY` in `input/events.rs`, the default, and these
change it, in every program:

| Shortcut                            | What it does                |
| ----------------------------------- | --------------------------- |
| `Ctrl+Shift+Alt` and the wheel up   | Doubles it, for each notch  |
| `Ctrl+Shift+Alt` and the wheel down | Halves it, for each notch   |
| `Ctrl+Shift+Alt` and a middle click | Sets it back to the default |

- It's doubled up to 8 times, to 256 times the default, and halved up to 8 times, to a 256th of
  it. It's kept as how many times it's been doubled, and worked out from the default by a power of
  two, so it's exact however often it changes: rounding errors never add up.
- It changes at its point in the frame's input, so motion before a turn moves the pointer as far
  as it did, and motion after it as far as it then does, on the same frame.
- The library takes the wheel's turn up or down, and the middle button's press, so a program sees
  neither, nor the button's release. The modifiers' presses reach it, as any keys do, and so does
  the wheel's turn to the side.
- A wheel that turns by parts of a notch adds them up while the three modifiers stay held.
- `ui.input().mouse_sensitivity()` is the sensitivity, and `Input::pointer_delta` is in pixels, so
  it changes with it, as a camera that it turns does. Windows' cursor mode doesn't use it:
  Windows' own pointer speed moves its cursor.
- It isn't kept in `Settings.json`.

## Window setup

Programs support exactly one window setup: borderless fullscreen, a window without a frame that
covers a 2560 × 1440 display at 100% scale, where logical and physical pixels are the same. Its
client area is the whole display, 2560 × 1440, `WINDOW_WIDTH` × `WINDOW_HEIGHT` in
`design/tokens.rs`.

In any other setup, the window says what's wrong instead of showing the program, like a client
area that's moved off the display. It checks again whenever the window moves or changes size, or
the displays, the scale or Windows' settings change, once it isn't minimized. The PerfBar stays
along its top meanwhile, goes on measuring its frames, and its [buttons](#buttons) work.
`Headless::unsupported_frame` runs a frame of the error page in a test.

The top of every program's client area is the library's: its [PerfBar](#perfbar), and the line
under it, 19 pixels with the font's 13-pixel glyphs. The program has the rest, `ui.bounds()`, which
starts at `ui.content_top()`. Lay out cards in fixed pixels for the client area, which leaves the
program 2560 × 1421. A 3D view may still fill the window, under the PerfBar. The error page says
what's wrong in the pixel font, a line each, from 2 pixels inside the program's part of the
window.

## Settings and the command line

`Settings.json`, in the program's folder, has the settings every program has, which the library
reads first, into `startup.common`, then the program's own, which it reads from `startup.settings`
with their defaults. A missing file is written with every default; a wrong setting keeps its
default, and a notice says what's wrong, which a test program's card shows. A file that's there but can't be read,
like one that isn't UTF-8, is never written over: every setting has its default, and a notice
says why. Every program's `Settings.json` lists every one of the settings that every program has,
which `Test/gui-2` checks.

| Setting   | Value                                                                                                                                                                                                 |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Display` | `"Primary"`, or the identifier of the display to open on                                                                                                                                              |
| `Cursor`  | `"GameInput"`, by default: the pointer that the interface draws, which GameInput's mice move. `"Windows"`: Windows' own cursor, which the pointer follows. The cursor mode that the program starts in |

| Argument          | What it does                                                              |
| ----------------- | ------------------------------------------------------------------------- |
| `--display <id>`  | Opens on the display, which must be connected. `Primary` for the primary  |
| `--no-activate`   | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`      | Doesn't start GameInput, so the program reads no input at all             |
| `--script <path>` | Runs a script instead of the user's input, with `--output <folder>`       |

Of an argument given twice, the last one says. Library/gui-1's `--vsync` and `--no-vsync` are
unknown arguments here, as frames always wait for vertical sync.

A program that can't start, like with an unknown argument, says why on standard error, and exits
with a failure. It has no console of its own, so it says it in the console of the process that
started it, like cargo's in `HumanRun.cmd`'s window, which it attaches to: Windows drops what a
process writes to a console that it isn't attached to.

## Input latency

The main loop (`application/run.rs`) handles the window's messages without waiting, and waits until
the GPU has finished the last frame and DXGI can take another. Only then does it read the input,
build the frame's interface, draw it and present it, so a frame's input is as fresh as it can be.
The swap chain has a frame latency waitable object and a maximum frame latency of 1, and draws on
the GPU that the window's monitor is an output of. The whole interface is one draw call of
instanced quads of whole pixels, from an atlas of the pixel font's glyphs that goes to the GPU once,
and a second for the pointer, one quad whose pixel shader antialiases it, so the CPU only says where
it is. Text is laid out by counting its characters. Minimizing the window stops the loop drawing.

Frames always present with vertical sync: at the screen's refreshes, or with G-SYNC, as soon as the
display is ready for them, and never tearing. DXGI can take another only once the last one has gone
to the screen. There's no setting, argument, shortcut or button to switch it, as with G-SYNC and the
NVIDIA Control Panel's vertical sync on, NVIDIA's driver syncs every flip whatever the program asks:
on SpinningCarTest2 with the pacer, the input latency was the same with the program's own vertical
sync off, within a run's noise. A run in the foreground, not scripted or with `--no-activate`, needs
G-SYNC, and NVIDIA's settings that the [README](../../README.md#prerequisites) says, which nothing
checks. Its frame pacers keep frames to NVIDIA's cap for G-SYNC with vertical sync,
`floor(R - R² / 3600)` frames a second on a display that Windows says runs at `R` Hz, not rounded,
115 at the 119.998 Hz of the 120 Hz displays here (see
[Documentation/FramePacer.md](../../Documentation/FramePacer.md)).

KGames' own pacer times each frame from when DXGI's frame latency waitable object says that the
last one got to the screen: the next starts the cap's interval after it, less a worst frame time of
0.9 ms and a grace of 0.1 ms, both constants, 7.70 ms at 119.998 Hz. The loop waits for the
waitable, then sleeps until the frame's time on a high-resolution waitable timer, waking for window
messages, and spins its last 1.5 ms on the clock alone, without handling messages, then waits for
DXGI and the GPU, which are ready by then unless the frame is late. Each frame reaches a display
that has finished its last refresh, which starts a new one for it at once, and gets to NVIDIA's
frame rate limiter at the cap a little before it can let it go, and after a slow one, the next
starts later instead of being held: on SpinningCarTest2, with NVIDIA's Max Frame Rate and the pacer
at 116, frames came 116.0 a second, and the input latency was 5.3 ms with the pacer, about 7.6 ms
less than without it. While Windows composes the window's frames, at the display's fixed refreshes,
the next is due the cap's interval after the last instead.

NVIDIA Reflex's pacer has NVIDIA's driver do it, through NVIDIA Streamline, hooked by hand (see
[Library/streamline](../streamline/README.md)), with Reflex's low latency mode on at the cap while
it's switched on, and off otherwise. A run that can pace starts Streamline with its GPU, before its
swap chain, whose frames then present through Streamline's proxies. The loop waits for DXGI and the
GPU, as without a pacer, then the driver holds the thread in `slReflexSleep`, without handling
messages, until the frame can start late enough that it doesn't wait for the limiter after it reads
its input, and the frame says where it is with PC Latency's markers, as it goes, which the driver
gets, and PC Latency Stats' ETW events too, for tools like PresentMon. The window hands on PC
Latency Stats' ping, a window message, to the frame that reads its input next, which marks it after
its sleep, as the ping most often comes during it. NVIDIA asks programs to sleep and mark every
frame, with Reflex's low latency mode on or off, for the latency stats, but only the frames that
Reflex's pacer paces do, so that the other pacers' frames are as they'd be without Reflex. On
SpinningCarTest2, with Max Frame Rate and both pacers at 115, frames came 115.0 a second with
either, and the input latency was 4.8 to 4.9 ms with Reflex's, about 0.4 ms less than with KGames'.
Without NVIDIA's driver or GPU, Reflex doesn't start, and its pacer paces nothing, which the
PerfBar's `Pacer` says, as `no Reflex`, and a notice too.

Every run starts with KGames' pacer, and `Ctrl+Shift+Alt+F9` switches between them (see
[Input](#input)). Without a pacer, and in a scripted or `--no-activate` run, or on a display whose
refresh rate isn't known, the loop waits for DXGI and messages instead, and with G-SYNC, NVIDIA's
limiter holds each frame in `Present` until its cap lets it go.

RunInBackground's test runs use `--no-activate` and `--no-input`, so that they share the computer
lightly with someone using it, like playing a game: the window opens beneath the others and the
process asks Windows for efficiency mode, where a window that someone uses asks for full execution
speed; frames wait for vertical sync, at most one a refresh, and the loop waits on DXGI between
them, instead of spinning; GameInput, with its helper process that reads keyboards and mice, doesn't
start; and without input there's no input latency to measure, so the ETW session that every
process's presents would go through isn't started either. RunLightly, which RunInBackground runs
through, also has the process put its GPU work after other processes' (see
[Library/graphics](../graphics/README.md#gpu-priority)).

## PerfBar

Every program's window shows its performance along its top, in the PerfBar
(`application/performance.rs`, drawn by `widgets/shell.rs`), exactly as gui.aseprite draws it: one
line of text, black, 2 pixels inside a white bar, with a black line 2 pixels tall under it, across
the window. It shows the frames and the input latency over the last second. Its text starts with a
space, a character's width between the window's left edge and its first section. Its sections go
one after another from there, ` | ` between each two, each `<label> = <value>`, with the value
padded on its left to the width of its longest:

```text
 FPS = 9999.99 | Input latency = 9999.999 ms | Lookback = 99.9 s | Mode = Composed GPU copy | Flip = at refresh | Pacer = KGames 115.0 | Late = 999
```

Each `|` between sections is a divider, which the bar draws as a black line 2 pixels wide instead
of the glyph: from the window's top edge down to the line under the bar, in the middle of the `|`'s
column. A `|` in what a section says, like why there's no input latency, is a glyph like any other.

| Stat            | Its widest value      | What it is                                                                                                                                                                                                                                 |
| --------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `FPS`           | `9999.99`             | Frames a second that the main loop draws                                                                                                                                                                                                   |
| `Input latency` | `9999.999`, then `ms` | The mean of every reading's input latency                                                                                                                                                                                                  |
| `Lookback`      | `99.9`, then `s`      | How many seconds back the stats look, 1                                                                                                                                                                                                    |
| `Mode`          | `Composed GPU copy`   | How frames reach the screen, one of PresentTiming's present modes                                                                                                                                                                          |
| `Flip`          | `at refresh`          | `immediate` if the display took the newest frame at once, or `at refresh` at its next refresh                                                                                                                                              |
| `Pacer`         | `KGames 115.0`        | The frame pacer that paces the frames, `KGames` or `Reflex`, and the cap that it keeps them to, in frames a second, or `off`, like while `Ctrl+Shift+Alt+F9` has none switched on, or `no Reflex` while Reflex's is, without NVIDIA Reflex |
| `Late`          | `999`                 | Frames that KGames' pacer paced in the last second that started more than 0.25 ms after their time, or `-` without it                                                                                                                      |

So every label and value stays in the same columns whatever the stats are. A number that isn't
known yet, like the input latency's before the first present, is a dash where its last digit goes,
and one too wide for its field fills it with `#`. Without input latency, the bar says why at its
end, after `Late`, as in `| Input latency = none without input`, so that the stats before it stay
in place when it comes and goes. It changes what it says every frame.

The bar's right end has the window's [buttons](#buttons). The text stops 2 pixels before them, at
the last whole character that fits, 360 of them with 6-pixel glyphs, the leading space among them:
what doesn't fit isn't drawn, and no character is cut.

`Flip` is what Windows' events say about the flip of the newest frame on the screen, like
PresentMon's `AllowsTearing`, not whether the program lets frames tear. Without a variable refresh
rate, a frame that the display takes at once replaces the one that it's scanning out, mid-refresh,
which tears. With G-SYNC, or another variable refresh rate, the display waits for the frame and
starts a new refresh for it instead, which doesn't tear, so `Flip` can say `immediate` though
frames always wait for vertical sync.

Every GameInput reading that a frame takes has an input latency of its own: from the reading's
time, when Windows got the device's report, to when the display took the first frame that shows
it, both on the performance counter's clock. The PerfBar keeps each one as a sample, drops those
that reached the screen a second ago or longer, and shows the mean of the rest.

Every reading counts, of every kind alike: a mouse that reports 8000 times a second as it moves
gives 8000 samples a second. Readings of the gamepad count only in programs whose
`Options::gamepad` is on. To see the latency of key presses or clicks alone, keep the mouse still,
and disconnect the gamepads.

A frame that never reaches the screen, like one that a newer one replaced, passes its readings on to
the next frame that does, as that's when they first show. Readings that no frame shows within 5
seconds are dropped.

The screen time comes from Windows' own events about presents, through
[Library/present-timing](../present-timing/README.md), which reads it as PresentMon does: when
Windows heard that the display took the frame, about 0.1 ms after it did. With G-SYNC and frames at
the display's highest rate, NVIDIA's driver says that a frame is shown up to a refresh before the
display takes it, which would make the latency that much too low, but NVIDIA's Max Frame Rate, which
KGames needs (see [Prerequisites](../../README.md#prerequisites)), keeps frames under it. The input
latency isn't PresentMon's `MsAllInputToPhotonLatency`, though, which starts at the newest input
that a frame took. In Windows' cursor mode, it's still the frames' latency, which show what the mice
did to the program: Windows' cursor itself moves without waiting for a frame, which the PerfBar
doesn't measure.

What it leaves out is what software can't see: the time before Windows gets the device's report, in
the device and on its way, and after the screen time: the rest of the vertical blank before the
frame's first line, 0.30 to 0.38 ms on a 2560 × 1440 monitor at 120 Hz, then scanout reaching the
part of the screen you look at, and the display's own processing and response. With tearing, the
display takes a frame mid-refresh, where it shows from the tear down, so the screen time is when the
frame starts to show anywhere. [FrameTimes](../../Program/frame-times/README.md#the-scan-line)
checks the screen times against the display's scan line.

Reading Windows' events about presents needs an elevated administrator, or the
**Performance Log Users** group (see [Library/present-timing](../present-timing/README.md#privileges)).
Without either, the PerfBar says that input latency needs the group. A scripted run, or a test, has
no input latency.

## Buttons

Every program's window has two buttons at the PerfBar's right end (`widgets/buttons.rs`), as
gui.aseprite draws them: squares as tall as the bar, 2 pixels apart, from the window's top edge,
the last against its right edge. Each is what its file in [sprites](sprites) draws, from left to
right:

| Button         | Its sprite                                               | What it does                                             |
| -------------- | -------------------------------------------------------- | -------------------------------------------------------- |
| `CursorButton` | [cursor_button.aseprite](sprites/cursor_button.aseprite) | Switches the cursor's mode, as `Ctrl+Shift+Alt+F11` does |
| `CloseButton`  | [close_button.aseprite](sprites/close_button.aseprite)   | Quits at once, as `Ctrl+Shift+Alt+F12` does              |

A button acts as the left mouse button goes down on its square, where the pointer is then, on that
frame. That's all it does: it has no hover or pressed look, and nothing happens as the button is
let go of. The press is the library's, so the program gets neither it nor its release
(`core/interface.rs`). As anywhere in the window, the click that gives the window focus does only
that.

The frame that presses the cursor button is in the new mode, as one that presses
`Ctrl+Shift+Alt+F11` is: it draws the pointer, or hides it and shows Windows' cursor where it is.
Each frame's [input](#input) is read in one mode, the one that the frame before left, so any
motion after the press, in that frame, moves the pointer as it did before. The new mode's
GameInput mice, or Windows' cursor, move it from the next frame on.

Programs read the sprites as they start, with [Library/aseprite](../aseprite/README.md): each
file's first frame, with its visible layers flattened. Each has to be a square as tall as the
bar, 17 × 17 pixels with the font's 13-pixel glyphs, with each pixel opaque or transparent, and
at least one opaque. If a file can't be read, or any of that doesn't hold, a program doesn't open,
and prints what's wrong.

## Testing

**Headless.** `Headless` runs a program's frames without a window or a GPU, with input that the test
makes up, on a fixed clock, through the same interface as a real run, at 60 frames a second.
`move_point`, `hold`, `release_key`, `send` and `send_message` each run one frame with their input,
so a test that asserts after one asserts on exactly what that input made, on its frame. The mouse's
buttons and wheel are events, like `Event::ButtonPressed` and `Event::Wheel`, which `send` takes. `key` and `key_with` are gestures of two frames, the second with the releases.
A test that asserts after a gesture sees its last frame, so it can't tell an effect of the press
from one that came a frame late: a test of the law of the frame presses with `hold` or `send`, or
queues the events with `queue` and runs them with `frame`, and asserts on that frame. `queue` only
queues events, for `frame` to run, and `queue_move` the mice's motion to a place among them;
`frame_input` runs a frame of a delta of the test's own, like at 100 frames a second; and
`send_message` feeds the program a message directly, for testing `update` on the real pipeline:

```rust
let mut app = Headless::new(Counter { count: 0 });
app.key(Key::SPACE);
assert_eq!(app.program.count, 1);
app.key_with(Modifiers::CONTROL_SHIFT_ALT, Key::F11);
assert_eq!(app.ui.cursor_mode(), CursorMode::Windows);
```

`render` draws the last frame offscreen with the GPU, with the program's 3D, for tests that check
pixels. `area`, `label` and `shows` find the widgets that the last frame showed, by name.

**Scripts.** A program run with `--script` takes its input from the script, on a fixed clock,
instead of from the user, and saves frames and its state. RunInBackground runs them (see its
[README](../../Program/RunInBackground/README.md#scripts)). A script is a JSON object with its
`Steps`, each at a `Frame`. Frame 0 draws what frame 1's steps point at. The run ends after the
last frame that the steps' input reaches, like the release of a key that's the last step, so that
nothing is left held that the script doesn't hold.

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

| Step      | Value                                                                                                                                                      |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Move`    | A point: a widget's name, which is its middle, `[x, y]` in the window, or `{ "Widget": name, "At": [x, y] }`, a place in a widget as fractions of its size |
| `Press`   | A point, or `{ "At": point, "Button": "Right" }`                                                                                                           |
| `Release` | `true` for the left button, or a button's name                                                                                                             |
| `Scroll`  | `{ "At": point, "Notches": n }`, up for more than 0                                                                                                        |
| `Key`     | A key, like `"F2"` or `"Ctrl+S"`: pressed, and let go of the next frame                                                                                    |
| `Hold`    | The keys to hold from now on, like `["W", "Shift"]`; `[]` lets go of them                                                                                  |
| `Gamepad` | The gamepad from now on: `LeftStick`, `RightStick`, `LeftTrigger`, `RightTrigger`, and `Buttons`                                                           |
| `Capture` | A name: saves the frame as `<name>.png` and the state as `<name>.json`                                                                                     |
| `Expect`  | What the state must have: every member it names must match, numbers to a millionth                                                                         |
| `Program` | A step for the program's `script`                                                                                                                          |

A frame's input steps happen before its update, and its `Capture` and `Expect` steps after it. So
an `Expect` goes on the frame of the input whose effect it checks, which the law of the frame says
has all of it, like a key's press: a later one can't tell that an effect was a frame late. One that checks an effect of time, like where a moving thing is, goes on
the frame that it's due, with one that says that it isn't the frame before.

A step's keys are what a keyboard's readings give the interface, which doesn't tell the left Shift,
Ctrl and Alt from the right ones, so `LeftCtrl`, `RightShift` and the like are `Ctrl`, `Shift` and
`Alt`, and `Hold ["LeftCtrl"]` then `Key "S"` is `Ctrl+S`, as it is with a real keyboard.

The state is the program's, and the interface's as `Interface`: the `Size`, `FramePacer`,
`"KGames"`, `"Reflex"` or `"Off"`, the frame pacer that's switched on, `CursorMode`, `"GameInput"`
or `"Windows"`, the `MouseSensitivity`,
the `Pointer`, and `Widgets`: every named widget's `Area`, `Kind` and `Label`, by name. A test
program's card is `InfoCard`, its lines `InfoCard/0`, `InfoCard/1` and so on, with what each says as
its `Label`, and what's wrong with `Settings.json` `Notice/0`, `Notice/1` and so on. The PerfBar's
[buttons](#buttons) are `CursorButton` and `CloseButton`. A scripted run reads and writes its files
in its output folder, through `startup.data_folder`.

`Test/gui-2` tests the library itself, with GPU tests that draw offscreen and check every pixel
against the same frame drawn on the CPU, and the pointer's against its sprite's, and between pixels
against Library/antialiasing's drawing of them, which `Test/antialiasing` tests. `pacer.rs` tests
when KGames' pacer starts each frame, from when the last got to the screen, what the main loop does
on each pass for it, and that its wait timer wakes for window messages, `pacer_switch.rs` what
`Ctrl+Shift+Alt+F9` switches, and `reflex.rs` that Reflex's pacer has NVIDIA's driver take a real
swap chain's frames, its sleep and its markers, in a window that's never shown, on the NVIDIA GPU
that KGames needs. Two of KGames' pacer's tests, and one of Reflex's, time real waits, and a real
swap chain's frames, so they run only when asked, on an otherwise idle machine:

```powershell
cargo test -p gui-2-tests --test pacer -- --ignored
```

```powershell
cargo test -p gui-2-tests --test reflex -- --ignored
```

## Layout of the code

| Path                             | Contents                                                                                                                         |
| -------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib.rs`                     | The library's modules and what it exports                                                                                        |
| `src/application/program.rs`     | `Program`, `Options`, `Startup`, notices, and the command line                                                                   |
| `src/application/run.rs`         | The main loop                                                                                                                    |
| `src/application/pacer.rs`       | Which frame pacer paces, and KGames' pacer: its schedule, each pass's step, and the timer it sleeps on                           |
| `src/application/reflex.rs`      | NVIDIA Reflex's frame pacer, through Library/streamline                                                                          |
| `src/application/settings.rs`    | `Settings.json`                                                                                                                  |
| `src/application/performance.rs` | What the PerfBar shows, and the input latency from GameInput to the screen                                                       |
| `src/core/tree.rs`               | The view tree: `Tree`, `Element`, `Widget`, and what it draws with                                                               |
| `src/core/interface.rs`          | The interface: a frame's steps, their messages, the buttons' presses, and drawing what the program shows after them              |
| `src/platform/window.rs`         | The Win32 window, its focus, Windows' cursor over it, its setup and its check, and the white that it shows until its first frame |
| `src/platform/cursor.rs`         | What the window does with Windows' cursor, in GameInput's cursor mode and Windows', decided from what Windows says               |
| `src/platform/input_devices.rs`  | Reads gamepads, keyboards and mice with GameInput, once a frame                                                                  |
| `src/platform/clock.rs`          | The performance counter, which input and frames are timed on                                                                     |
| `src/input/devices.rs`           | Keys, shortcuts, mouse buttons and the gamepad                                                                                   |
| `src/input/events.rs`            | A frame's events in steps, each step's input, from its events, and the mouse's sensitivity                                       |
| `src/input/reader.rs`            | Turns a frame's GameInput readings into events                                                                                   |
| `src/design/tokens.rs`           | The spacing that every size comes from                                                                                           |
| `src/drawing/font.rs`            | The pixel font, from `Font/glyphs.aseprite` and `Font/glyphs.txt`                                                                |
| `src/drawing/geometry.rs`        | Points, sizes, insets, rectangles and colors                                                                                     |
| `src/drawing/text.rs`            | Text in the pixel font, and measuring it                                                                                         |
| `src/drawing/sprite.rs`          | Sprites of pixel art from `.aseprite` files, like the pointer's                                                                  |
| `src/drawing/painter.rs`         | The draw list of quads of whole pixels, and the Painter that widgets draw with                                                   |
| `src/drawing/renderer.rs`        | Draws the draw list with Direct3D 12, in one draw call, and the pointer with Library/antialiasing                                |
| `Shaders/Pixels.hlsl`            | The quads' shader                                                                                                                |
| `src/widgets/shell.rs`           | The PerfBar, and the error page of a setup that isn't supported                                                                  |
| `src/widgets/buttons.rs`         | The window's buttons, from their sprites                                                                                         |
| `src/widgets/card.rs`            | Cards                                                                                                                            |
| `src/widgets/text.rs`            | Text                                                                                                                             |
| `src/widgets/info_card.rs`       | A test program's card                                                                                                            |
| `src/widgets/pointer.rs`         | The pointer, in GameInput's cursor mode, from `cursor.aseprite`                                                                  |
| `src/testing/script.rs`          | Scripts                                                                                                                          |
| `src/testing/gestures.rs`        | The input of a press, the wheel or a key, frame by frame, for scripts and `Headless`                                             |
| `src/testing/headless.rs`        | Runs a program's frames without a window, for tests                                                                              |
| `build.rs`                       | Compiles the shader at build time                                                                                                |
| `Font`                           | The font's glyphs and their mapping, which the user draws                                                                        |
| `sprites/cursor.aseprite`        | The pointer's sprite, which the user draws                                                                                       |
| `sprites/*_button.aseprite`      | The buttons' sprites, which the user draws                                                                                       |
| `gui.aseprite`                   | The interface's design, which the library follows                                                                                |
