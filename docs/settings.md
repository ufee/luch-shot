# Settings and data

**English** · [Русский](settings.ru.md)

Luch has no settings window yet. The tray menu turns the beam and autostart on and off, the palette remembers the color, and the rest is in the config file.

## Config

`%APPDATA%\Luch\config.json`, written on the first run:

```json
{
  "version": 2,
  "color": "#E11D1D",
  "save_dir": "%USERPROFILE%\\Downloads",
  "filename_prefix": "luch",
  "autostart": true,
  "hotkey": "PrintScreen",
  "copy_after_capture": false,
  "beam": true,
  "notify_copy": false,
  "tools": { "tool": "", "shape": "rect", "pencil_width": 2, "arrow_width": 3, "arrow_head": true, "rect_width": 3, "text_size": 24, "step_shape": "circle", "mosaic": "pixel" }
}
```

| Key | Meaning |
|---|---|
| `color` | Current color, one of the ten palette colors |
| `save_dir` | Where PNG files go. Environment variables like `%USERPROFILE%` are expanded. Empty means the system Downloads folder |
| `filename_prefix` | File names are `<prefix>_YYYY-MM-DD_HH-MM-SS.png`; if the name is taken, `-1`, `-2` and so on are added |
| `autostart` | Start with Windows, the same as the tray menu item |
| `beam` | Draw the beam over the selection, the same as **Show beam** in the tray menu |
| `notify_copy` | A tray notification after a copy to the clipboard, the same as **Notify on copy** in the tray menu |
| `version` | Format of the file, Luch keeps it; do not change it by hand |
| `tools.tool` | The drawing tool picked last, a new capture starts with it: `arrow`, `pen`, `rect`, `text`, `steps`, `mosaic` or empty for none |
| `tools.arrow_width`, `tools.pencil_width`, `tools.rect_width` | Thickness of the arrow, the pen and the rectangle in logical pixels, 1 to 16 |
| `tools.arrow_head` | The arrow tool draws a head; `false` makes it a plain line |
| `tools.shape` | Outline of the rectangle tool: `rect`, `round` (rounded corners) or `ellipse` |
| `tools.text_size` | Text size in logical pixels, 8 to 96 |
| `tools.step_shape` | Badge of the steps: `circle` or `square` |
| `tools.mosaic` | How the mosaic hides an area: `pixel` blocks or a `blur` |
| `hotkey`, `copy_after_capture` | Reserved for upcoming releases, not used yet |

The tool options, opened by a right click on a tool in the panel, write the same keys: arrow or line 2 and 4 thick, pen 2, 4 and 8, rectangle `rect`, `round` and `ellipse`, steps `circle` and `square`, mosaic `pixel` and `blur`, text 16, 24 and 36.

Edit the file while Luch is not running: it reads the file at start and rewrites it when the color, the beam or autostart changes. Every write is atomic. A file that no longer parses is ignored and Luch starts with the defaults.

## Where data is kept

| What | Where |
|---|---|
| Config | `%APPDATA%\Luch\config.json` |
| Log | `%LOCALAPPDATA%\Luch\luch.log`; past 1 MB it moves to `luch.1.log`, so at most about 2 MB |
| Autostart | Value `Luch` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| Screenshots | `save_dir`, Downloads by default |

Luch never sends anything over the network. Screenshots stay where you save or paste them; the log has events and errors, not images.

## Removing Luch

1. Turn off **Start with Windows** in the tray menu, then **Exit**.
2. Delete `luch.exe` and the folders `%APPDATA%\Luch` and `%LOCALAPPDATA%\Luch`.
