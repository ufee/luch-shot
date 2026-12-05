# Architecture

**English** · [Русский](architecture.ru.md)

One process, one thread, plain Win32. The main thread runs the message loop: the tray icon, the global hotkey and the overlay window all live there. There is no WebView, no async runtime and no network code.

```
main.rs ── message loop, hidden main window, tray menu, single instance
  └─ app.rs ── App: hotkey, capture flow, overlay state machine
       ├─ capture.rs    screen → DIB          ├─ clipboard.rs  CF_DIB + PNG
       ├─ ui.rs         GDI+ panel, palette   ├─ storage.rs    PNG files
       ├─ tray.rs       icon, notifications   ├─ config.rs     config.json
       ├─ autostart.rs  HKCU\…\Run            └─ log.rs        luch.log
       ├─ beam.rs       beam, dimming
       └─ winutil.rs    DIB buffers, screen bounds, wide strings
```

## Modules: `src`

| File | What it does |
|---|---|
| `main.rs` | Arguments, DPI awareness, the single-instance mutex, the hidden main window, the tray menu, the message loop |
| `app.rs` | The app state: hotkey registration and retry, the overlay window, selection, beam, panel and palette hit testing, the active tool and its shapes, undo, copy, save, cancel |
| `beam.rs` | The beam geometry, painting the dimmed screen, the beam and the bright selection into the back buffer, `--beam-preview` |
| `ui.rs` | GDI+ drawing: the panel, the palette, the size label, the vector panel icons |
| `draw.rs` | Drawing tools and their shapes (arrow, pen, rectangle, text, steps, mosaic): geometry, bounds, painting; the mosaic averages blocks of the snapshot |
| `capture.rs` | One GDI snapshot of the whole virtual screen |
| `clipboard.rs` | Puts the image on the clipboard as `CF_DIB` and as the registered `PNG` format, with retries |
| `storage.rs` | PNG encoding, file names, the Downloads folder |
| `tray.rs` | `Shell_NotifyIcon`: icon, tooltip, balloon notifications |
| `autostart.rs` | The `Luch` value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| `config.rs` | `config.json`: defaults, atomic write, palette colors |
| `log.rs` | Append-only log with one rotation at 1 MB |
| `winutil.rs` | DIB sections, virtual screen bounds, UTF-16 strings |

`assets/` holds what is compiled into the exe: the tray icon in seven sizes (`luch-16.png` … `luch-48.png`), each drawn on its own pixel grid; `tray.rs` takes the one for the system scale, so the shell does not blur a resampled icon. The panel icons are vector paths in `ui.rs`, drawn at the screen's scale on a 16 px grid, so their lines stay on whole pixels at any DPI.

## Capture flow

1. **PrtScn** arrives as `WM_HOTKEY` (`RegisterHotKey` binds it to the main thread). If registration fails, a timer retries every 60 s and on `TaskbarCreated`.
2. `capture.rs` copies the virtual screen into a 32-bit DIB with one `BitBlt`, before anything is shown. The process is Per-Monitor V2 DPI aware, so coordinates are physical pixels across all monitors.
3. The overlay is one topmost tool window over the virtual screen. It keeps three buffers: the snapshot, the dimmed snapshot and the back buffer it paints into. Each frame repaints only the 16-row bands where the selection, the beam or the label changed, and shows them with one clipped `BitBlt`.
4. The panel, the palette and the size label are layers drawn into that same window, not separate windows: no flicker, no extra topmost windows, nothing in Alt+Tab. Their sizes are logical pixels times `GetDpiForSystem() / 96`.
5. The beam is a light cone from just outside the far top corner of the screen. Its edges touch the outer corners of the selection, and it ends at the selection. It has no image of its own: every frame computes the light on a 4 px grid and blends it straight into the back buffer with integer math, about 4 ms at 2520 × 1680.
6. Copy and save crop the snapshot, not the screen, so the overlay never ends up in the picture.
7. Shapes are vectors in overlay pixels. On screen they are painted with GDI+ over the repainted areas, cut to the selection; while dragging, only the old and new bounds of the shape are repainted, for the pen only the new segment. Text is drawn as glyph outlines (Segoe UI), so it looks the same on screen and in the file; the text being typed is kept apart and joins the shapes when typing ends. Copy and save draw the same shapes over a crop of the snapshot.

Overlay states: Armed (dimmed) → Selecting (dragging) → Selected (panel) ⇄ Palette; dragging inside the selection goes through Moving back to Selected, or through Drawing when a tool is on; Done or cancel returns to idle with only the tray icon.

## Errors

Nothing panics on a user path: a failed capture, clipboard or save shows a tray notification and goes to the log. Release builds use `panic = "abort"`, so a bug ends the process rather than leaving a frozen overlay on top of the screen.
