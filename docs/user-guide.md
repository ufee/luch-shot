# User guide

**English** · [Русский](user-guide.ru.md)

Luch lives in the tray. It has no window of its own: everything happens in the overlay that opens on **PrtScn**.

## Capture

1. Press **PrtScn** or click the tray icon. The screen dims. The overlay covers all monitors.
2. Drag to select an area. Its size in pixels shows above the top-left corner; at the top of the screen it moves to the left of the selection, then to the right, and only when there is no room around it, inside. Dragging past the edge of the screen stops at the edge.
3. Release the button. The beam lights the selection and the panel appears under its bottom-right corner (above it, if there is no room below).
4. **Enter** or **Copy** puts the area on the clipboard. **Ctrl S** or **Save** writes a PNG to Downloads and shows its name in a tray notification; a click on it opens the folder with the file selected. The overlay closes either way.

**Esc**, a right click or **Close** cancels; the clipboard does not change. A selection smaller than 4 × 4 pixels counts as a cancel. Dragging inside the selection moves it; dragging an edge or a corner resizes it, and an edge pulled past the opposite one flips the selection. A click outside the selection and the panel starts a new one. The cursor is a hand over buttons, a resize arrow on the selection edges, a move cursor inside the selection and an arrow elsewhere.

The clipboard gets the image twice: as a bitmap for older apps and as PNG for those that understand it.

## Panel

From left to right: arrow, pen, rectangle, steps, mosaic, text, color, undo, save, copy, close. Rest the mouse on a button to see its name and key.

## Drawing

A new capture starts with no tool on: a drag selects the area or moves the selection. Click a tool in the panel: the button stays lit and the cursor changes inside the selection, an I-beam for the text, a crosshair for the others. Every tool takes the current color; sizes come from `tools` in the [settings](settings.md).

A right click on a tool opens its options above the panel (below it, when the panel is above the selection): arrow or line, each 2 or 4 pixels thick; pen 2, 4 or 8; rectangle, rounded rectangle or ellipse; steps in circles or squares; mosaic as blocks or a blur; text 16, 24 (the default) or 36. A pick turns the tool on, and its look is remembered for the next captures; a text size picked while typing resizes that text. **Esc** or another right click closes the options.

- **Arrow**: drag from where the arrow starts to where it points; the head lands under the cursor.
- **Pen**: drag to draw a free line.
- **Rectangle**: drag from one corner to the opposite one. It draws an outline without a fill; `tools.shape` makes it a plain rectangle, a rounded one or an ellipse.
- **Text**: click where the text goes and type. **Enter** starts a new line, **Backspace** erases, a color picked while typing recolors the text. Drag the text being typed to move it. **Esc**, another click or another tool ends the text; a click inside the selection starts the next one. **Ctrl Enter** copies right away.
- **Steps**: each click puts a numbered circle or square, 1, 2, 3 and on, to mark the order of actions. The number is white, dark on light colors. **Undo** takes the last number back; a new selection starts again from 1.
- **Mosaic**: drag over what to hide, such as a password or a name. The area turns into coarse blocks of its average colors, or a blur of them; the original cannot be read back from either. A drag along a line of text covers its whole height.

Draw as many shapes as needed; a click without a drag draws nothing, except a step. Shapes are cut to the selection and go into the picture on copy and save. **Undo** or **Ctrl Z** removes the text being typed, otherwise the last shape. Click the lit tool again to put it down: dragging inside the selection moves it again.

With a tool on, a press outside the selection does not start a new one, so the drawing is not lost by a stray click; the selection edges still resize it. A new selection, once the tool is off, starts a clean picture.

## Palette

Click the color square in the panel to open ten colors: white, red (the default), orange, yellow, green, blue, purple, brown, gray, black. Keys **1**–**9** and **0** pick them in that order, also with the palette closed. The choice is remembered for the next captures.

The palette closes after a choice, on a second click on the color square, on a click elsewhere and on **Esc** (only the palette closes, the selection stays).

## Tray

A left click on the icon starts a capture. The right-click menu:

- **Capture area**
- **Save folder**: opens the folder where PNG files go
- **Show beam**: the beam over the selection, on by default; applies from the next capture
- **Notify on copy**: a tray notification after a copy to the clipboard, off by default
- **Start with Windows**: on by default after the first run
- **Exit**

If Explorer restarts, the icon comes back by itself.

## When PrtScn is taken

Only one program can hold **PrtScn**. If another one has it (Flameshot, Lightshot, Snipping Tool with the **Use the Print screen key** option), Luch shows a notification, writes it to the log and tries again every minute. Close the other program or turn its key off, and **PrtScn** works without restarting Luch. The tray icon works all the time.

## Limits

- Running `luch.exe` a second time does not start a second copy: it says that Luch is already running and exits.
- On the secure desktop (a UAC prompt, the lock screen) **PrtScn** does nothing: Windows does not let apps there.
- Some windows that keep themselves on top of everything (graphics driver overlays, remote access panels) stay above the overlay.
- Notifications are in Russian for now.
