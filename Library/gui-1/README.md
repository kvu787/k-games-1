# Gui1

KGames' user interface library, for Win32, Direct3D 12 and DirectWrite, after Microsoft's
[Fluent 2](https://fluent2.microsoft.design) design system as WinUI 3 implements it on Windows 11,
with WinUI 3's own values: its theme resources' colors, its controls' sizes, paddings and parts,
and its elevation borders, but not its shadows or its animations. Every GUI program is built on
it: it owns the window, reads the input, runs the main loop, lays out text, draws the widgets on
the GPU, and runs scripts and headless tests. [UiShowcase](../../Program/ui-showcase/README.md)
shows every widget.

A program is its state, what each frame's input means to it, and a description of its interface
from that state. Each frame, the main loop reads the newest input and takes it in steps, in the
order it happened, one for each event that does something, like a press, a key or the wheel, so
that each event sees the state that the ones before it left, as a Win32 window's messages do. Each
step hit-tests its input against the tree that the step before laid out, which for the frame's
first step is the tree the user saw; the widgets it landed on turn it into the program's messages,
and the program's `input` adds its own, like shortcuts; `update` applies each message to the state,
in order, each seeing what the one before left; and a read-only `view` builds the step's tree of
widgets from the state, which is laid out for the next step. The last step's tree is drawn and
presented. So a second click in a frame lands on the menu that the first one opened, everything a
frame's input causes shows on that same frame, and nothing is retained between frames but the
program's state and what only a widget needs, like a text field's caret or a list's scroll, which
the library keeps by the widget's name.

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

`run` reads `Settings.json` and the command line, creates the program, opens the window on the
chosen display, and runs the main loop until the window closes. A program can also draw 3D: its
`prepare` creates GPU resources once, and its `render` records commands into each frame, after
the frame is cleared to the theme's background and before the interface draws over it, where a
card made with `card_with_view` leaves a hole.

| `Program` item | What it's for                                                                                                    |
| -------------- | ---------------------------------------------------------------------------------------------------------------- |
| `Message`      | What a frame's input means to the program; `Clone`, and usually an enum                                          |
| `title`        | The window's title                                                                                               |
| `input`        | The program's own messages from a step's input, like shortcuts or a tick, queued after the widgets', once a step |
| `update`       | Applies one message to the program's state, with the `Context` to send more, ask the time, or close the window   |
| `view`         | Describes the interface from the state, read-only, as a `Tree` of widgets, once a step                           |
| `prepare`      | Creates the program's GPU resources, once                                                                        |
| `render`       | Draws the program's 3D views into the frame, under the interface                                                 |
| `state`        | What scripts save and check, as a JSON object                                                                    |
| `script`       | Does a script's `Program` step, like connecting a made-up device                                                 |

A message sent from `update`, with `Context::send`, joins the same step's queue. A message that
`input` sends every step, queued last, is the place for what runs after everything else, like
committing an edit once the button is up, or rebuilding what a 3D view shows.

A frame's input is a `FrameInput`: its delta, the seconds since the frame before, and its events,
in the order they happened, which is all that the interface and programs get of the devices and the
clock. Every step of a frame sees the frame's time, `ui.time()`, the frames' deltas added up, so an
event's time doesn't hang on what follows it in the frame. The frame's delta, `ui.delta()`, comes
in its last step, after its
events, and is 0 in the steps before it, so a simulation that `input` ticks every step, and moves
by `ui.delta()`, moves once a frame, by the frame's time, with every event of the frame applied
before it moves. A simulation that keeps a clock of its own takes `ui.time()` in the frame's last
step, as Veehiicuul's does, so that it moves by exactly the frame's delta. That holds only if a
tick of no time moves nothing: a simulation skips its step when no time passed, and still takes
the step's one-off presses, like a jump. `ui.last_step()` says whether a
step is its frame's last, for what a program does once a frame, after all of its input, like
reading the devices' readings itself, as GameInputDemo does. A frame without input, or with one
event that does something, like a press or a key, is one step, like most frames. A key's press and
the text it types are one step.

## The design system

Color with the theme's roles and size with the tokens and the controls' metrics, instead of values
of your own, so that every program looks like one family, and like Windows 11.

- **Themes** (`design/theme.rs`): light and dark, which `F9` switches between in every program,
  which starts in the one that `Theme` in its [settings](#settings-and-the-command-line) says.
  The roles are WinUI's theme resources, like `text_primary` for TextFillColorPrimary,
  `control_fill` for ControlFillColorDefault, and `card_background` for
  CardBackgroundFillColorDefault, with Windows 11's default blue accent and its ramp. Status
  colors, like `critical`, and colors that tell graphs' series apart, `theme.data`, are there too.
- **Tokens** (`design/tokens.rs`): Fluent's 4-pixel spacing ramp (`SPACE_XXS` to `SPACE_XXXL`),
  corner radii (4 for controls, 8 for cards, flyouts and dialogs), the control height (32), the type
  ramp (`CAPTION`, `BODY`, `BODY_STRONG`, `BODY_LARGE`, `SUBTITLE`, `TITLE`, `TITLE_LARGE`,
  `DISPLAY`, and `MONO` and `MONO_CAPTION` in Cascadia Mono), and the page's sizes.
- **Controls** (`design/controls.rs`): WinUI 3's controls' own metrics, like a button's padding of
  11, 5, 11 and 6, a toggle switch's 40 × 20 track, a slider's thumb, a combo box's chevron column,
  a list item's backplate and selection pill, and a menu item's padding, each from WinUI's styles.
- **Elevation borders**: controls' borders shade from their top to their bottom, as WinUI's
  ControlElevationBorderBrush does, and text fields' bottom edge is strong, and the accent's two
  pixels while they have focus.
- **No shadows**: nothing casts one, unlike WinUI's ThemeShadow. A surface over another, like a
  flyout, a menu, a combo box's list, a tooltip, a dialog or a floating card, is set apart by its
  fill and its stroke alone, and a dialog by the smoke under it too.
- **Motion**: none between states. A hover, a press, a selection, a switch that's flipped, and a
  menu, submenu or dialog that opens or closes all show whole on the frame that makes them, without
  WinUI's fades, slides and eases. Only what has to move to do its job moves: the indeterminate
  progress bar and ring, whose motion says that the work goes on and the program isn't frozen, and
  a text field's caret, which blinks. Widgets of a program's own follow the same rule.
- **Type**: Segoe UI Variable, in its optical sizes: Small for captions, Text for body text, and
  Display for titles, laid out by DirectWrite with kerning and font fallback, each line as tall as
  the type ramp says.
- **Icons** (`design/icons.rs`): Fluent's system icons, from Segoe Fluent Icons.
- **The page** (`widgets/shell.rs`): an app bar along the top with the program's icon, title, and
  its own menus, tabs and commands, a menu row under it for a menu bar whose menus' names line up
  with the page's left edge, if the program wants one, notices under them, a status bar along the
  bottom with shortcuts and status, and cards between them, `PAGE_PADDING` from the window's edges
  and `CARD_GAP` from each other.

## Widgets

A widget is a value that `view` builds, like `Button::new("Save").accent()`, and adds to the
frame's tree with `tree.add(name, rect, widget)`, or `tree.draw(rect, widget)` for what's only
looked at, like text. What it does is a reaction given where it's built: a message, like
`on_press(Message::Save)`, or a function of the widget's value that makes one, like
`on_change(Message::Set)`. The name is what it's known by from frame to frame, and what scripts and
tests point at. Each named widget is a target, whose area, kind and label the interface's state
lists. A widget of a program's own implements `Widget<M>`: its `kind`, `sense` and `parts` say what
it is to the input, `interact` turns what happened to it into messages through `Dispatch`, and
`draw` paints it through `Draw`, whose `look` has the frame's hover, press and focus. Every
context, the program's `Ui` and `Context` and a widget's `Parts`, `Dispatch` and `Draw`, reads the
frame's state through `Interface`'s getters, like `theme()`, `time()`, `input()` and `bounds()`.

| Widget                             | WinUI's                   | Notes                                                                                             |
| ---------------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------- |
| `Button`, `HyperlinkButton`        | Button, HyperlinkButton   | Standard, accent or subtle; text, an icon, or both                                                |
| `ToggleButton`                     | ToggleButton              | In the accent color while it's on                                                                 |
| `CheckBox`, `RadioButton`          | CheckBox, RadioButton     | A radio button is checked while the value is its own                                              |
| `RadioGroup`                       | RadioButtons              | A column of radios that picks one of its items, by index                                          |
| `ToggleSwitch`                     | ToggleSwitch              |                                                                                                   |
| `Slider`                           | Slider                    | Steps, the wheel, a header, and the value as dragged                                              |
| `NumberBox`                        | NumberBox                 | Typed, stepped with its buttons or the wheel                                                      |
| `ComboBox`                         | ComboBox                  | Its list opens over it, with the chosen item where it is                                          |
| `TextBox`                          | TextBox                   | Typing and Backspace, a clear button, and a button of its own                                     |
| `ColorPicker`, `ColorField`        | ColorPicker               | A spectrum with a value slider, and a hex field                                                   |
| `Palette`                          |                           | Swatches of colors to pick one from, with a ring around it                                        |
| `ListView`                         | ListView                  | Rows that scroll and are virtualized, one selected                                                |
| `SelectorBar`                      | SelectorBar               | Tabs, with a pill under the selected one                                                          |
| `Segmented`                        | Toolkit's Segmented       | Segments of equal width, with text, icons, or both                                                |
| `MenuBar`, `Button::menu`          | MenuBar, MenuFlyout       | Icons, accelerators, checks, separators and submenus                                              |
| `Element::context_menu`            | MenuFlyout                | Opens at the pointer on a right press, on any element                                             |
| `Dialog`                           | ContentDialog             | Over smoke, with up to three buttons and content of your own                                      |
| `Expander`                         | Expander                  | A header that shows and hides what's under it                                                     |
| `InfoBar`                          | InfoBar                   | Informational, success, warning or error; closable                                                |
| `ScrollArea`, `ScrollBar`          | ScrollViewer              | Content taller than its area, with the wheel                                                      |
| `Element::tooltip`                 | ToolTip                   | 0.5 s after the pointer gets on it, above it; wider with `set_tooltip_wide`                       |
| `ProgressBar`, `ProgressRing`      | ProgressBar, ProgressRing | Determinate, or of unknown length                                                                 |
| `Tree::card`                       | Card                      | A card with children; `with_view` leaves a hole for 3D                                            |
| `Tree::sized_card`                 | Card                      | A card as tall as its content                                                                     |
| `Tree::shell`                      |                           | The page's bars and notices, with its `page` between them                                         |
| `View`                             |                           | A 3D view's area, which takes every button but never focus, and sends what the pointer does in it |
| `Canvas`                           |                           | Draws a program's own graphics, with the frame's `Painter`                                        |
| `CursorView`                       |                           | One of the pointer's looks, `Cursor::ALL`, as a picture                                           |
| `Cover`, `Group`                   |                           | A surface that stops the pointer, and a bare grouping                                             |
| `Form`                             |                           | Lays a card's content out top to bottom, with headers                                             |
| `Keycaps`, `Badge`, `Divider`      | InfoBadge, and others     | Keycaps of shortcuts, counts on a pill, and lines                                                 |
| `Text`, `Field`, `Swatch`, `Spans` |                           | Labels, captions, label-value rows, color squares, mixed runs                                     |

`tree.add(...)` returns the element, whose `set_enabled`, `set_tooltip` and `set_context_menu`
say more about it. A container's children, like a card's, inherit its enabling,
so a disabled card can't have a working widget.
A widget that takes the wheel says so in its `Sense` - `takes_wheel()`, like a slider's, or
`takes_wheel_while_focused()`, like a number box's and its buttons', while the box has focus - so
what it's in doesn't scroll under it; `Sense::VIEW` takes it already.
`Canvas::new(|painter, rect| ...)` draws a program's own graphics, like graphs and previews:
rounded rectangles with borders and gradients, circles, rings, arcs, lines, polygons, text and
icons, with clipping. State that a widget of a program's own keeps between
frames, like a scroll offset, lives in the interface's memory, `ctx.memory::<T>()` in its contexts,
by the widget's id; `Ui::memory` reads it in `view`, like for laying out a scrolled list.

## Input

All input comes from [GameInput](../game-input/README.md): keyboards, mice and gamepads. Every
program needs GameInput 4.1.327 installed, as that README says, and doesn't start without it, not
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
- Typed text is ASCII, which the interface makes from the keys with a fixed table of a US keyboard,
  in `input/typing.rs`, whatever Windows' keyboard layout is: the letters, the digits, space and the
  punctuation, each with its form under Shift, and the numpad's digits and operators. It has no
  Caps Lock, no accents and no IME, and a key held with Ctrl or Alt types nothing. A key's press
  and the text it types are one step.
- The mouse's buttons, wheels and motion come from mice, the motion as `Event::MouseMoved`, in
  GameInput's counts. The pointer is the interface's, as SDL's relative mode keeps one: it starts in
  the middle of the window with the mice's first event, and carries on from where it is after that,
  except that as the window starts to keep Windows' cursor, below, it's placed where Windows' cursor
  is, or in the middle if that's outside the window, as `Event::PointerPlaced`, which isn't motion
  and isn't in `Input::pointer_delta`. The motion moves it, its counts times `MOUSE_SENSITIVITY` in
  `input/events.rs`, in parts of a logical pixel, worked out in f64, inside the window, in the
  events' order, so a press lands where the pointer was as its button went down, and a key after a
  move sees the pointer where it went. Only mice's relative motion moves it, not a pen's or a touch
  screen's absolute positions. Tests and scripts point at places, which become the motion that takes
  the pointer there from where it is, and lands on the place exactly. In Windows' cursor mode,
  below, Windows' cursor moves it instead.
- In GameInput's cursor mode, which programs start in by default, while the window has focus and is
  the foreground window, Windows' cursor is hidden over it and kept inside its client area, as far
  as it's on the screens, so that no click goes to a window beside it, and the interface draws the
  pointer over everything, in the shape that the widget under it asks for with `Widget::cursor`, in
  exactly the frames in which Windows' cursor is hidden. It's drawn where the pointer is, in parts
  of a pixel, with antialiased edges, in the theme's accent, without an outline, and its arrow is a
  dart, so that it's easy to tell from Windows' cursor. A click on the window that gives it focus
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
  confinement puts Windows' cursor, hidden. The pointer is away then: nothing is under it, no
  tooltip shows, and the popups that were open close as it goes, though the program never hears
  why. As it loses focus, like with Alt+Tab, the Windows key or minimizing, and as it closes,
  Windows' cursor goes where the pointer was, as SDL puts it, where it shows once the window is
  left, unless the program that got focus has confined the cursor already, whose confinement the
  window leaves alone, or the window is minimized. The next bullet says how Windows' cursor mode
  differs. `platform/cursor.rs` decides all of it, on what Windows says as the main loop checks
  focus on every pass, and `Test/gui-1/tests/cursor.rs` tests it. So the windows beside it
  and the taskbar can't be reached with the mouse while the window has focus: Alt+Tab or the
  Windows key leave it. A window that's always on top over it, like Task Manager's can be, still
  gets the clicks under Windows' hidden cursor, which goes its own way inside the client area,
  apart from the pointer. A run whose input is a script's, or that has none, leaves Windows' cursor
  alone and doesn't draw the pointer, and `Headless::draw_pointer` makes a test's frames draw it.
- `Ctrl+Shift+Alt+F11` switches between that pointer, GameInput's cursor mode, and Windows' cursor
  mode, from whichever the `Cursor` setting started the program in. In Windows' cursor mode,
  Windows' own cursor points: Windows moves it, with its pointer speed and acceleration, and draws
  it over the frames, as its hardware cursor, so it moves at once, whatever the frame rate, in the
  shape that the widget under the pointer asks for, as Windows' cursor of the same look: the arrow,
  the I-beam, the hand, the arrows that move and resize, the crosshair or the circle that's crossed
  out. The interface doesn't draw the pointer then, which follows Windows' cursor: the window finds
  where it went as the main loop checks focus, on every pass, which a move of the cursor over the
  window wakes, timed on the clock that input is, and the reader puts each of those moves among
  GameInput's readings by its time, as `Event::PointerMoved`, which is motion, unlike
  `Event::PointerPlaced`, so a drag, or a camera that the pointer turns, moves with it. So a press
  lands where Windows' cursor was found last before the button went down, which can be a little
  before it went. The mice's motion moves nothing in that mode, but their buttons and wheels come
  from GameInput as ever, in the stream's order with the keys. The window keeps the cursor as in
  GameInput's mode, inside the client area, shown, and as the window starts to keep it, Windows'
  cursor goes to the middle of the client area if it was outside, where the pointer is placed. As
  focus goes, it's let go of where it is. The switch is in the frame that it's pressed in: the
  mice's motion before the press moves the pointer, and Windows' cursor after it, or the other way
  around, and as the frame leaves GameInput's mode, Windows' cursor shows where the frame left the
  pointer, which it went its own way from while it was hidden, before the frame is presented, or as
  it leaves Windows' mode, Windows' cursor hides, and the pointer goes on from where it is. A
  switch while the window doesn't keep the cursor only changes how it keeps it next, and so does
  the `Cursor` setting, which the window takes on before it ever has focus.
- A device that's unplugged lets go of what it held after the frame's readings, as GameInput
  doesn't say when it went.
- The pointer is on the topmost target under it, in the tree that the step's input came on: the
  tree the user saw, or for a later event in the frame, the tree that the events before it left.
  So a combo box's list, a menu or a dialog takes the pointer from what's under it, from the very
  next event after the one that opened it. A card, and `Cover`, cover
  what's under them, like a 3D view.
- Widgets act on a press, on the frame that the button goes down, and never wait for its release,
  which only ends a drag: a button sends its message, a switch flips, a combo box's list or a menu
  opens, an item is chosen, and a right press opens a context menu. Sliding off before letting go
  doesn't take a press back. `Hit::pressed` is a left press, and `ViewInput::pressed` is a click
  in a 3D view. The pointer stays inside the window, so a drag ends only with its release. Each
  press ends only with its own button's release: another button that goes down on the same widget
  meanwhile, like the middle one that orbits a 3D view in the middle of a left drag, holds it, as
  `held_button` says, until it's let go of, and then the left one holds it again, and the left
  press still ends with the left release, as `released`.
- Only text fields take keyboard focus, and only they take keys: a press on one gives it focus,
  and a press anywhere else takes it away, once the field has taken what was typed before it.
  What's typed goes in at the caret, which a press places, Backspace deletes the character before
  it, and Enter takes what's typed in a number box or a color field, which goes if the field loses
  focus first.
  No other widget does anything with the keyboard, so menus, combo boxes' lists and dialogs close
  with a press, and there's no Tab, Esc or arrows between widgets. A text field under an open
  dialog gets no keys.
- `ui.key_pressed` and `ui.shortcut` are for programs' shortcuts. They don't see the keys that a
  text field with focus takes, which are those pressed without Ctrl held, but the function keys,
  or any while a dialog is open, from the very step after the one that opens it, so a key's press
  after the click that opens a dialog, in the same frame, is the dialog's. `ui.key_down` doesn't
  see a key held while a text field has focus, with Ctrl or without, but Shift, Ctrl, Alt, the
  Windows keys and the function keys, or any while a dialog is open.
  `ui.input()` has all of the step's input, for programs that read keys themselves, like for
  driving. A shortcut is its key's press with the modifiers held as the key went down, and two of
  its presses in a frame are two.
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
- `F9` switches between the light and dark themes, whichever the `Theme` setting started it in.
  The frame that `F9` is pressed in is all in the new theme. A program's own command for it calls
  `ui.toggle_theme()` in `update`, and `ui.theme()` reports the new theme for the rest of that
  frame, `view` too, so no frame mixes the two; `ui.theme().kind` says which it is. Every widget,
  card and color role follows by itself, as long as the program colors with `ui.theme()` each
  frame.
- `Ctrl+Shift+Alt+F10` switches vertical sync on or off, whatever `VerticalSync`, `--vsync` or
  `--no-vsync` started it as, and the [PerfBar](#perfbar) says which. It's the interface's: it's
  `F10`'s press while Ctrl, Shift and Alt are held, which the interface takes in its step, so no
  program gets that press, or the key's release. The presses of the modifiers before it reach the
  program, as any keys do, and `F10` alone, with fewer of them, or pressed before them, is a key
  like any other. Scripts and tests press it like any shortcut. A program's own command for it calls
  `ui.toggle_vertical_sync()`, and `ui.vertical_sync()` says whether it's on.
- `Ctrl+Shift+Alt+F12` quits at once, without asking the program, and so does the taskbar's Close,
  which sends `WM_CLOSE`, whether the window is minimized, shows the error page, or neither. The
  frame's input before it happens, and nothing after it does. A program closes itself with
  `Context::close`, and the steps of its frame after the one that closes don't happen. In a
  scripted run, that frame is still drawn, and its `Capture` and `Expect` steps happen, and a
  script with steps in later frames, which never run, fails.
- `Ctrl+Shift+Alt+F12` and `Ctrl+Shift+Alt+F11` are the platform's, under the interface: each is
  its key's press while Ctrl, Shift and Alt are held, as the interface has them, in any order
  before it, and the reader takes it from GameInput's keys, so no program gets that press, or the
  key's release. The presses of the modifiers before it reach the program, as any keys do. The
  interface stops the program if a frame's events press either, whoever made the events, and a
  script that presses either, whichever steps hold the modifiers, says so before it runs. `F12`
  and `F11` alone, with fewer of the modifiers, or pressed before them, are keys like any other,
  and so is `F1`.
- `Alt+F4` is only two keys. Windows' own window shortcuts do nothing in the window, which
  swallows the system keys' messages, so Alt and F10 don't open the menu's keyboard mode,
  Alt+Space doesn't open the window's menu, and Windows doesn't close the window on Alt+F4. The
  shortcuts that Windows handles before any window sees them, like Alt+Tab and the Windows key,
  stay Windows'.
- `F9` and `Ctrl+Shift+Alt+F10` are the library's in every program, even while a text field has
  focus or a dialog is open, so a program mustn't also use `F9` for something else, and never gets
  the other.
- With `Options::gamepad`, `ui.gamepad()` is every gamepad at once: a button is held while any
  gamepad holds it, a trigger is pulled as far as any pulls it, and each stick is the one pushed
  furthest, so a gamepad at rest never covers the one in use. Each change of its buttons is an
  event at its reading, so that a button pressed and let go of within a frame is a step with the
  press and one with the release, which `ui.input().gamepad_pressed` and `gamepad_released` see.
- Programs that show the devices themselves, or run gamepads' motors, like GameInputDemo, read the
  frame's readings and device events from `startup.devices`, which the interface reads them with,
  and the devices connected now, `connected()`, for the frames that they don't run in, like those
  that show the error page of a wrong window setup.

## Window setup

Programs support exactly one window setup: borderless fullscreen, a window without a frame that
covers a 3840 × 2160 display at 150% scale. Its client area is the whole display, 3840 × 2160 of
the screen's pixels, which is 2560 × 1440 logical pixels, `WINDOW_WIDTH` × `WINDOW_HEIGHT` in
`design/tokens.rs`.

Everything in the interface is in logical pixels, each `SCALE`, 1.5, of the screen's: its layout,
its widgets' rectangles, the pointer, the mice's motion, tests and scripts. The renderer draws in
the screen's pixels, as WinUI does at 150%. It rounds a shape's edges, its borders' widths and the
clips to the screen's pixels, as XAML rounds its layout, so that edges are sharp wherever the layout
puts them, but for the pointer's, which is drawn where it is. Text is laid out in logical pixels,
and its glyphs are rasterized at 1.5 times their size, on the screen's pixels, so that text is as
sharp as the screen. A 3D view draws in the screen's pixels too. `Headless::render` draws frames
3840 × 2160, and `logical_pixel` and `screen_pixels` find the screen's pixels under the layout's.

In any other setup, the window says what's wrong instead of showing the program, like a client
area that's moved off the display. It checks again whenever the window moves or changes size, or
the displays, the scale or Windows' settings change, once it isn't minimized. The PerfBar stays
along its top meanwhile, and goes on measuring its frames. `Headless::unsupported_frame` runs a
frame of the error page in a test.

The top `PERF_BAR_HEIGHT`, 17 pixels, of every program's client area is the library's: its
[PerfBar](#perfbar). The program has the rest, `ui.bounds()`, which starts at
`ui.content_top()`, with the app bar at its top. Lay out cards in fixed pixels for the client
area, in logical pixels, which leaves the program 2560 × 1423. A 3D view may still fill the
window, under the PerfBar.

## Settings and the command line

`Settings.json`, in the program's folder, has the settings every program has, which the library
reads first, into `startup.common`, then the program's own, which it reads from `startup.settings`
with their defaults. A missing file is written with every default; a wrong setting keeps its
default, and a notice under the app bar says what's wrong. A file that's there but can't be read,
like one that isn't UTF-8, is never written over: every setting has its default, and a notice
says why. `Headless::start` starts a program in
the theme that its `Startup`'s settings say, as a run does. Every program's `Settings.json` lists
every one of the settings that every program has, which `Test/gui-1` checks.

| Setting        | Value                                                                                                                                                                                                 |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Display`      | `"Primary"`, or the identifier of the display to open on                                                                                                                                              |
| `VerticalSync` | `true`, by default: frames wait for the screen's refresh, and never tear. `false`: frames present at once, and may tear                                                                               |
| `Theme`        | `"Light"`, by default, or `"Dark"`: the theme that the program starts in                                                                                                                              |
| `Cursor`       | `"GameInput"`, by default: the pointer that the interface draws, which GameInput's mice move. `"Windows"`: Windows' own cursor, which the pointer follows. The cursor mode that the program starts in |

| Argument          | What it does                                                              |
| ----------------- | ------------------------------------------------------------------------- |
| `--display <id>`  | Opens on the display, which must be connected. `Primary` for the primary  |
| `--no-activate`   | Opens beneath the other windows, without taking focus, in efficiency mode |
| `--no-input`      | Doesn't start GameInput, so the program reads no input at all             |
| `--vsync`         | Waits for vertical sync, whatever `VerticalSync` says                     |
| `--no-vsync`      | Doesn't wait for vertical sync, whatever `VerticalSync` says              |
| `--theme <theme>` | Starts `Light` or `Dark`, whatever `Theme` says                           |
| `--script <path>` | Runs a script instead of the user's input, with `--output <folder>`       |

What the command line says goes into `startup.common` too, so a program sees the theme and vertical
sync that it starts in. Of an argument given twice, the last one says.

## Input latency

The main loop (`application/run.rs`) handles the window's messages without waiting, and waits until
the GPU has finished the last frame and DXGI can take another. Only then does it read the input,
build the frame's interface, draw it and present it, so a frame's input is as fresh as it can be.
The swap chain has a frame latency waitable object and a maximum frame latency of 1, and draws on
the GPU that the window's monitor is an output of. The whole interface is one draw call of
instanced quads, whose pixel shader computes each shape's coverage from its signed distance. Text
layouts are cached, so a frame that shows the same text as the last one asks DirectWrite for
nothing, and glyphs are rasterized once each into an atlas. Minimizing the window stops the loop
drawing.

Programs start with vertical sync on or off as `VerticalSync` says, unless `--vsync` or
`--no-vsync` says otherwise. With it on, frames wait for the screen's refresh, and DXGI can take
another only once the last one has gone to the screen, so the loop waits for that, and for
messages, instead of spinning: a frame couldn't begin any sooner, and the input is still read as
soon as one can. `Ctrl+Shift+Alt+F10` switches it on and off while the program runs. With it off,
frames present as soon as they're drawn, and may tear, and the loop spins, so that the input that
reaches the screen is as fresh as it can be.

RunInBackground's test runs also start light, with `--theme Light`, whatever the program's
settings say, so that scripts start the same way whatever someone set for themselves. They use
`--no-activate`, `--vsync` and `--no-input`, so that they share the computer lightly with someone
using it, like playing a game: the window opens
beneath the others and the process asks Windows for efficiency mode, where a window that someone
uses asks for full execution speed; frames wait for vertical sync, whatever the program's settings
say, at most one a refresh, and the loop waits on DXGI between them, instead of spinning; GameInput,
with its helper process that reads keyboards and mice, doesn't start; and without input there's no
input latency to measure, so the ETW session that every process's presents would go through isn't
started either. RunLightly, which RunInBackground runs through, also has the process put its GPU
work after other processes' (see [Library/graphics](../graphics/README.md#gpu-priority)).

## PerfBar

Every program's window shows its performance along its top, in the PerfBar
(`application/performance.rs`, drawn by `widgets/shell.rs`): the frames and the input latency over
the last second. Its sections go one after another from its left, in this order, a `|` between each
two, and a `=` between each label and its value, as in `FPS = 100.00`. It changes what it says
every frame:

| Stat            | What it is                                                                                    |
| --------------- | --------------------------------------------------------------------------------------------- |
| `FPS`           | Frames a second that the main loop draws, with two decimals                                   |
| `Input latency` | The mean of every reading's input latency                                                     |
| `Lookback`      | How many seconds back the stats look, 1                                                       |
| `Mode`          | How frames reach the screen, one of PresentTiming's present modes                             |
| `Flip`          | `immediate` if the display took the newest frame at once, or `at refresh` at its next refresh |
| `VSync`         | Whether frames wait for vertical sync, `on` or `off`. `Ctrl+Shift+Alt+F10` switches it        |

`Flip` is what Windows' events say about the flip of the newest frame on the screen, like
PresentMon's `AllowsTearing`, not whether the program lets frames tear. Without a variable refresh
rate, a frame that the display takes at once replaces the one that it's scanning out, mid-refresh,
which tears. With G-SYNC, or another variable refresh rate, the display waits for the frame and
starts a new refresh for it instead, which doesn't tear, so `Flip` can say `immediate` with VSync
on too.

The PerfBar is pure black and white: `#000000` text on `#FFFFFF` in the light theme, and
`#FFFFFF` on `#000000` in the dark one. Its text is set in Cascadia Mono at 14 pixels,
`PERF_BAR_TEXT`, centered above its divider, in fields whose widths never change, so that every
label and value stays in the same place: numbers are right-aligned in their fields, a number that
isn't known yet, like the input latency's before the first present, is a dash, and one too wide for
its field fills it with `#`. Without input latency, the PerfBar says why at its end, after `VSync`,
so that the stats before it stay in place when it comes and goes.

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
did to the interface, like what's under the pointer: Windows' cursor itself moves without waiting
for a frame, which the PerfBar doesn't measure.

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

## Testing

**Headless.** `Headless` runs a program's frames without a window or a GPU, with input that the test
makes up, on a fixed clock, through the same interface as a real run, so presses land on the cards'
real layout, at 60 frames a second. `move_to`, `press`, `release`, `scroll`, `hold`, `release_key`,
`send`, `type_text`, `set_gamepad` and `send_message` each run one frame with their input, so a test
that asserts after one asserts on exactly what that input made, on its frame. A gesture runs a
frame for each of its frames: `click`, `right_click`, `double_click`, `key` and `key_with` run two,
the second with the releases, and `drag` one for its press, one for each of its steps, and one for
its release. A test that asserts after a gesture sees its last frame, so it can't tell an effect of
the press from one that came a frame late: a test of the law of the frame presses with `press` or
`hold`, or queues the events with `queue` and runs them with `frame`, and asserts on that frame.
`queue` only queues events, for `frame` to run, and `queue_move` the mice's motion to a place among
them; `frame_input` runs a frame of a delta of the test's own, like at 100 frames a second; and
`send_message` and `queue_message` feed the program messages directly, for testing `update` on the
real pipeline:

```rust
let mut app = Headless::new(Volume { level: 50.0 });
app.click("Mute");
assert_eq!(app.program.level, 0.0);
app.key(Key::F9);
assert_eq!(app.ui.theme().kind, ThemeKind::Dark);
```

`render` draws the last frame offscreen with the GPU, with the program's 3D, for tests that check
pixels, and `record` draws it into a frame of the caller's, for timing frames into one target, as
[Benchmarks](../../Program/benchmarks/README.md) does.

**Scripts.** A program run with `--script` takes its input from the script, on a fixed clock,
instead of from the user, and saves frames and its state. RunInBackground runs them (see its
[README](../../Program/RunInBackground/README.md#scripts)). A script is a JSON object with its
`Steps`, each at a `Frame`. Frame 0 draws what frame 1's steps point at. The run ends after the
last frame that the steps' input reaches, like the release of a drag, a click or a key that's the
last step, so that nothing is left held.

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

| Step          | Value                                                                                                                                                      |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Move`        | A point: a target's name, which is its middle, `[x, y]` in the window, or `{ "Target": name, "At": [x, y] }`, a place in a target as fractions of its size |
| `Press`       | A point, or `{ "At": point, "Button": "Right" }`                                                                                                           |
| `Release`     | `true` for the left button, or a button's name                                                                                                             |
| `Click`       | A point: a press, released the next frame                                                                                                                  |
| `DoubleClick` | A point: two clicks, a frame apart                                                                                                                         |
| `Drag`        | `{ "From", "To", "Frames", "Button" }`: a press, a move a frame, and a release                                                                             |
| `Scroll`      | `{ "At": point, "Notches": n }`, up for more than 0                                                                                                        |
| `Key`         | A key, like `"F2"` or `"Ctrl+S"`: pressed, and let go of the next frame                                                                                    |
| `Hold`        | The keys to hold from now on, like `["W", "Shift"]`; `[]` lets go of them                                                                                  |
| `Type`        | Text, typed with the keys that type it on a US keyboard, Shift and all                                                                                     |
| `Gamepad`     | The gamepad from now on: `LeftStick`, `RightStick`, `LeftTrigger`, `RightTrigger`, and `Buttons`                                                           |
| `Capture`     | A name: saves the frame as `<name>.png` and the state as `<name>.json`                                                                                     |
| `Expect`      | What the state must have: every member it names must match, numbers to a millionth                                                                         |
| `Program`     | A step for the program's `script`                                                                                                                          |

A frame's input steps happen before its update, and its `Capture` and `Expect` steps after it. So
an `Expect` goes on the frame of the input whose effect it checks, which the law of the frame says
has all of it, like a click's press, a key's press or a drag's release: a later one can't tell that
an effect was a frame late. One that checks an effect of time, like a tooltip's, goes on the frame
that it starts, with one that says that it hasn't the frame before.

A step's keys are what a keyboard's readings give the interface, which doesn't tell the left Shift,
Ctrl and Alt from the right ones, so `LeftCtrl`, `RightShift` and the like are `Ctrl`, `Shift` and
`Alt`, and `Hold ["LeftCtrl"]` then `Key "S"` is `Ctrl+S`, as it is with a real keyboard.

The state is the program's, and the interface's as `Interface`: the `Theme`, `Size`,
`VerticalSync`, the `Pointer`, what's `Hovered`, `Pressed` and `Focused`, the open
`Popup` and `Dialog`, the `Tooltip` that shows, and `Targets`: every widget's `Area`, `Kind`,
`Enabled` and `Label`, by name. Menu items are named after their menu and label, like
`Menu/File/Menu/Save`, and a dialog's buttons like `Question/Primary`. A scripted run reads and
writes its files in its output folder, through `startup.data_folder`.

`Test/gui-1` tests the library itself, with a GPU test that draws offscreen.

## Layout

| Path                             | Contents                                                                                                                                                                |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib.rs`                     | The library's modules and what it exports                                                                                                                               |
| `src/application/program.rs`     | `Program`, `Options`, `Startup`, and the command line                                                                                                                   |
| `src/application/run.rs`         | The main loop                                                                                                                                                           |
| `src/application/settings.rs`    | `Settings.json`                                                                                                                                                         |
| `src/application/performance.rs` | What the PerfBar shows, and the input latency from GameInput to the screen                                                                                              |
| `src/core/interaction.rs`        | What a widget is to the input: `Sense`, `Target`, `Interaction` and `Hit`                                                                                               |
| `src/core/tree.rs`               | The view tree: `Tree`, `Element`, `Widget`, and its contexts                                                                                                            |
| `src/core/interface.rs`          | The interface: a frame's steps, each step's input against the tree laid out before it, messages, layout, focus, popups, tooltips, widget memory, and the frame's phases |
| `src/platform/window.rs`         | The Win32 window, its focus, Windows' cursor over it, its setup and its check, and the theme's background that it shows until its first frame                           |
| `src/platform/cursor.rs`         | What the window does with Windows' cursor, in GameInput's cursor mode and Windows', decided from what Windows says                                                      |
| `src/platform/input_devices.rs`  | Reads gamepads, keyboards and mice with GameInput, once a frame                                                                                                         |
| `src/platform/clock.rs`          | The performance counter, which input and frames are timed on                                                                                                            |
| `src/input/devices.rs`           | Keys, shortcuts, mouse buttons and the gamepad                                                                                                                          |
| `src/input/events.rs`            | A frame's events in steps, and each step's input, from its events                                                                                                       |
| `src/input/reader.rs`            | Turns a frame's GameInput readings into events                                                                                                                          |
| `src/design/theme.rs`            | WinUI's theme resources, light and dark                                                                                                                                 |
| `src/design/tokens.rs`           | Fluent's spacing, radii, type ramp, motion, and the page's sizes                                                                                                        |
| `src/design/controls.rs`         | WinUI 3's controls' sizes, paddings and parts                                                                                                                           |
| `src/design/icons.rs`            | Segoe Fluent Icons                                                                                                                                                      |
| `src/drawing/geometry.rs`        | Points, sizes, insets, rectangles and colors                                                                                                                            |
| `src/drawing/text.rs`            | DirectWrite: fonts, cached layouts, hit testing, and the glyph atlas                                                                                                    |
| `src/drawing/painter.rs`         | The draw list, and the Painter that programs draw their own graphics with                                                                                               |
| `src/drawing/renderer.rs`        | Draws the draw list with Direct3D 12, in one draw call                                                                                                                  |
| `Shaders/Interface.hlsl`         | The shapes' and glyphs' shader                                                                                                                                          |
| `src/widgets/*.rs`               | The widgets, cards, menus, dialogs, and the page's bars                                                                                                                 |
| `src/testing/script.rs`          | Scripts                                                                                                                                                                 |
| `src/testing/gestures.rs`        | The input of a click, a drag or a key, frame by frame, for scripts and `Headless`                                                                                       |
| `src/testing/headless.rs`        | Runs a program's frames without a window, for tests                                                                                                                     |
| `build.rs`                       | Compiles the shader at build time                                                                                                                                       |
