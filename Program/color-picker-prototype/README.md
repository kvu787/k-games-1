# Color picker prototype

An HSV color picker that can snap to exact 24-bit sRGB colors. Open `index.html` in a browser.

"Snap to" picks where the handles go when you let go of the mouse button:

- Mode 1 = Off: where you let go, usually in between 24-bit colors, so there's no hex value.
- Mode 2 = Nearest picker position: the exact color that moves the handles the least.
- Mode 3 = Nearest RGB value: rounds each sRGB channel. In dark and grayish areas, this can move the
  handles a long way.

While you drag, markers labeled 1, 2 and 3 show where each mode would leave the handles.
