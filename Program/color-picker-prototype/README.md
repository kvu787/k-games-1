# Color picker prototype

An HSV color picker that can snap to exact 24-bit sRGB colors. Open `index.html` in a browser. It's
plain HTML, CSS and JavaScript, with no build step and no network access.

- The square has saturation rising from left to right and value rising from bottom to top.
- The hue slider, to the right of the square, is as tall as the square and a quarter as wide, with
  hue rising from bottom (0 degrees) to top (360 degrees).
- It starts at `#2e22bc`, with snapping off (mode 1). "Reset" goes back to both.
- While you drag, the position follows the pointer freely. In modes 2 and 3, when you let go of the
  left mouse button, the picker snaps to the nearest exact 24-bit color.
- While you drag, in any mode, the mouse pointer and the handles are hidden, and six markers show
  where each mode would leave the handles when you let go: mode 1 where the pointer is, and modes 2
  and 3 where they would snap to. Mode 1's markers are red (`#ff0000`), mode 2's green (`#00ff00`)
  and mode 3's blue (`#0000ff`). On the square, each mode has a dot, with a badge labeled 1, 2 or 3
  beside it; when the dots are at the same point, the badges stack from 1 at the top to 3 at the
  bottom. The square's dots and badges are see-through, so that where they overlap, the ones
  underneath still show. On the slider, each mode has a line across a third of it, the left third for mode 1, the
  middle for mode 2 and the right for mode 3, with its badge on the line. When you let go, the
  markers go away and the pointer and the handles come back.

## Exact positions

Every 24-bit color `(r, g, b)` is one triple of integers `(m, c, j)`, and its exact HSV position is:

| Integer                | Range           | Position         |
| ---------------------- | --------------- | ---------------- |
| `m = max(r, g, b)`     | `0 <= m <= 255` | `v = m / 255`    |
| `c = m - min(r, g, b)` | `0 <= c <= m`   | `s = c / m`      |
| `j`, the hue index     | `0 <= j < 6c`   | `h = 60 * j / c` |

Grays (`c = 0`) leave the hue free, and black (`m = 0`) leaves the saturation free too, so snapping
to them keeps those handles where they are. Every `(m, c, j)` in those ranges is a valid color, so
for a given `m` and `c`, the exact hues are every multiple of `60 / c` degrees.

## Snapping

The "Snap to" menu turns snapping off, or picks what "nearest" means:

- Mode 1 = Off, the default: keeps the HSV value where you let go, which is usually in between 24-bit
  colors. The panel then shows the unrounded RGB values, and no hex value, since a color in between
  24-bit colors takes a snap to get one. Under "Would snap to", it also shows the colors that modes
  2 and 3 would snap to, and how far each would move the handles, updated as you drag. Choosing mode
  2 or 3 snaps to the one it shows.
- Mode 2 = Nearest picker position: the exact color that moves the handles the least,
  measured as the straight-line distance in `(h / 360, s, v)`. The hue slider is as tall as the
  square, so that's in units of the picker's height. It tries every `m` and `c` and, for each, the
  nearest exact hue, `round(h * c / 60)`, so it's exact. It starts from the mode 3 color, which is
  always close, so that it can skip the `m` and `c` too far away to beat it: it tries about 250 of
  the 32,895 pairs, on average.
- Mode 3 = Nearest RGB value: rounds each sRGB channel. In dark and grayish areas, where few 24-bit
  colors are, this can move the handles a long way, since a small change in RGB is a large change in
  hue or saturation there.

Whatever the mode, when the handles are exactly on a 24-bit color's position, the panel says so and
shows its hex value, even mid-drag. That's mostly at the square's edges and corners and the
slider's ends, where the pointer is clamped to exactly 0 or 1: the bottom edge is black, for
example, and the top-left corner white.

The panel shows the exact fractions for `h`, `s` and `v`, and how far the last snap moved the
handles.

## Files

| File            | Contents                                                     |
| --------------- | ------------------------------------------------------------ |
| `index.html`    | The page                                                     |
| `style.css`     | The layout and the gradients of the square and the slider    |
| `color-math.js` | Conversions between HSV, `(m, c, j)` and RGB, and snapping   |
| `picker.js`     | Dragging, snapping on release, the markers, and the readouts |
