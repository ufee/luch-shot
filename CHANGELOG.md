# Changelog

## v26.12.5

Screenshots go to the system Downloads folder, even when it is moved.

- PNG files go to the system Downloads folder by default, so a folder moved to another drive, for example `D:\Downloads`, is followed. The default `save_dir` in the config is empty now; an existing config with the old default `%USERPROFILE%\Downloads` moves to it, a folder set by hand stays.

## v26.12.4

Smaller arrow heads and a capture that starts without a tool.

- The arrow head is about a quarter smaller, same shape.
- A new capture starts with no tool on: a drag selects the area or moves the selection. Picking a tool turns it on and remembers its variant for the next captures.

## v26.12.3

Tooltips, new tool variants and a text you can move.

- Panel buttons show a tooltip with the name and the shortcut; option buttons name their variant.
- **Steps** come as circles or squares; **mosaic** as pixels or a blur. A mosaic drag along a line of text covers the whole line height.
- Text being typed can be dragged to another place before it is done; the default text size is medium.
- Thin arrows get a smaller head; the arrow icons have a filled head, the plain rectangle icon sharp corners.
- The Text button sits right before the color; the size label goes above the selection, then beside it, and inside only when there is no room.
- Clicking the "saved" notification opens Explorer with the file selected; the tray menu can turn on a notification on copy.

## v26.12.2

Two new drawing tools: numbered steps and a mosaic.

- **Steps**: each click puts a numbered circle in the current color, 1, 2, 3 and on; the number turns dark on light colors. Undo takes the last number back.
- **Mosaic**: drag over a password, a name or a number to hide it under coarse blocks of its average colors; the original cannot be read back.
- Install and update with Scoop: `scoop bucket add luch https://github.com/ufee/scoop-luch`, then `scoop install luch/luch`.

## v26.12.1

A new mark, bolder strokes, a faster overlay and an autostart fix.

- New icon: the corner of a selection with a beam, crisp in the tray at every scale; `luch.exe` shows it in Explorer, the taskbar and Alt Tab.
- Arrow and rectangle are thicker by default (3 px); a thick arrow keeps a modest head. Widths set by hand stay as they were.
- The last drawing tool is remembered between captures.
- Panel buttons show the chosen variant: arrow or line, frame shape, stroke width, text size.
- The beam and the drawing repaint several times faster, smoother on large and busy screens.
- Fixed: starting Luch by hand no longer turns autostart back on after it was switched off in the tray.

## v26.12

First release, Windows x64.

- **PrtScn** or a click on the tray icon opens the overlay over all monitors; the selection is lit by a beam.
- **Enter** copies the area to the clipboard (bitmap and PNG), **Ctrl S** saves a PNG to Downloads, **Esc** or a right click cancels.
- Size of the selection next to it, the action panel under it, a palette of 10 colors (**1**–**9**, **0**); the color is remembered.
- The selection moves by a drag inside it and resizes by its edges and corners.
- Drawing tools: arrow, pen, rectangle, text; **Ctrl Z** undoes the last shape.
- A right click on a tool opens its options: arrow or line and thickness, pen thickness, rectangle, rounded rectangle or ellipse, text size; the choice is remembered.
- Tray menu: capture, open the save folder, show the beam, start with Windows, exit.
- Starts with Windows by default, one instance, waits for **PrtScn** if another program holds it.
- Per-monitor DPI, one exe of about 0.6 MB with no dependencies.

[Documentation](https://github.com/ufee/luch-shot/blob/main/docs/README.md)
