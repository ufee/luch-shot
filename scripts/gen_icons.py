"""Rasterizes the panel icons from the layout's SVG paths via headless Edge.

Output: assets/icons.png — an 8 x 56 px atlas (arrow, pen, rect, text, undo, save, copy, close).
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets"
TMP = Path(tempfile.mkdtemp(prefix="luch-icons-"))
CELL = 64
ICONS = [
    ("arrow", '<path d="M5 19L19 5"/><path d="M11 5h8v8"/>'),
    ("pen", '<path d="M4 20l4.2-1 10.4-10.4-3.2-3.2L5 15.8 4 20z"/><path d="M13.6 6.2l4.2 4.2"/>'),
    ("rect", '<rect x="4.5" y="6" width="15" height="12" rx="2.5"/>'),
    ("text", '<path d="M5 6.5h14"/><path d="M12 6.5V19"/>'),
    ("undo", '<path d="M8.5 14.5L4 10l4.5-4.5"/><path d="M4 10h9.5a5.5 5.5 0 010 11H10"/>'),
    ("save", '<path d="M12 4v10"/><path d="M8 10.5l4 4 4-4"/><path d="M5 17.5v1A2.5 2.5 0 007.5 21h9a2.5 2.5 0 002.5-2.5v-1"/>'),
    ("copy", '<rect x="9" y="9" width="11" height="11" rx="2.5"/><path d="M5.5 15V6.5A2.5 2.5 0 018 4h8"/>'),
    ("close", '<path d="M6 6l12 12"/><path d="M18 6L6 18"/>'),
]

cells = "".join(
    f'<div class="cell"><svg viewBox="0 0 24 24" fill="none" stroke="#F0F3F8" '
    f'stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{path}</svg></div>'
    for _, path in ICONS
)
html = f"""<!doctype html><meta charset="utf-8">
<style>
  html,body{{margin:0;padding:0;background:transparent;}}
  body{{display:flex;}}
  .cell{{width:{CELL}px;height:{CELL}px;display:grid;place-items:center;}}
  svg{{width:{CELL}px;height:{CELL}px;display:block;}}
</style>
{cells}
"""
html_path = TMP / "icons.html"
html_path.write_text(html, encoding="utf-8")

edge = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
if not edge.exists():
    sys.exit("Edge не найден")

raw = TMP / "icons-raw.png"
subprocess.run([
    str(edge), "--headless=new", "--disable-gpu", "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--default-background-color=00000000",
    f"--window-size={CELL * len(ICONS)},{CELL}",
    f"--screenshot={raw}",
    html_path.as_uri(),
], check=True, capture_output=True, timeout=120)

img = Image.open(raw).convert("RGBA")
wanted = (CELL * len(ICONS), CELL)
if img.size != wanted:
    img = img.crop((0, 0, wanted[0], wanted[1]))

OUT.mkdir(parents=True, exist_ok=True)
img.save(OUT / "icons.png")
print("icons.png", img.size, "alpha-max", img.getextrema()[3][1])

