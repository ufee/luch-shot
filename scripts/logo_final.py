"""Final Luch mark (A: frame + beam) -> SVG source, PNG/ICO for the exe and tray."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "brand"
ASSETS = ROOT / "assets"
BRAND.mkdir(parents=True, exist_ok=True)
ASSETS.mkdir(parents=True, exist_ok=True)

BG = "#15161E"
INK = "#F0F3F8"
RED = "#E11D1D"

# Geometry in viewBox 256 units (matches the SVG below)
V = 256
TILE_INSET, TILE_RADIUS = 20, 56
BRACKET_INSET, BRACKET_LEN, BRACKET_W = 69, 38, 13
BEAM = ((95, 161), (161, 95))  # beam line, thickness 20

S = 1024  # render size, downscaled afterwards


def render():
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    k = S / V
    d.rounded_rectangle(
        [TILE_INSET * k, TILE_INSET * k, (V - TILE_INSET) * k, (V - TILE_INSET) * k],
        radius=TILE_RADIUS * k, fill=BG)
    b = BRACKET_INSET * k
    r = (BRACKET_INSET + BRACKET_LEN) * k
    ln = BRACKET_LEN * k
    w = BRACKET_W * k
    far = (V - BRACKET_INSET) * k
    for pts in (
        [(b, r), (b, b), (r, b)],
        [(far - ln, b), (far, b), (far, r)],
        [(b, far - ln), (b, far), (r, far)],
        [(far, far - ln), (far, far), (far - ln, far)],
    ):
        d.line(pts, fill=INK, width=round(w), joint="curve")
    d.line([(BEAM[0][0] * k, BEAM[0][1] * k), (BEAM[1][0] * k, BEAM[1][1] * k)],
           fill=RED, width=round(20 * k))
    return img


img = render()
for s in (16, 20, 24, 32, 40, 48, 64, 128, 256, 512):
    img.resize((s, s), Image.LANCZOS).save(ASSETS / f"luch-{s}.png")

sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
ico = [img.resize((s, s), Image.LANCZOS) for s in sizes]
ico[0].save(BRAND / "luch.ico", format="ICO", sizes=[(s, s) for s in sizes],
            append_images=ico[1:])

# SVG source of the mark
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
  <rect x="{TILE_INSET}" y="{TILE_INSET}" width="{V - 2 * TILE_INSET}" height="{V - 2 * TILE_INSET}"
        rx="{TILE_RADIUS}" fill="{BG}"/>
  <g fill="none" stroke="{INK}" stroke-width="{BRACKET_W}" stroke-linecap="round" stroke-linejoin="round">
    <path d="M{BRACKET_INSET} {BRACKET_INSET + BRACKET_LEN}V{BRACKET_INSET}H{BRACKET_INSET + BRACKET_LEN}"/>
    <path d="M{V - BRACKET_INSET - BRACKET_LEN} {BRACKET_INSET}H{V - BRACKET_INSET}V{BRACKET_INSET + BRACKET_LEN}"/>
    <path d="M{BRACKET_INSET} {V - BRACKET_INSET - BRACKET_LEN}V{V - BRACKET_INSET}H{BRACKET_INSET + BRACKET_LEN}"/>
    <path d="M{V - BRACKET_INSET} {V - BRACKET_INSET - BRACKET_LEN}V{V - BRACKET_INSET}H{V - BRACKET_INSET - BRACKET_LEN}"/>
  </g>
  <path d="M{BEAM[0][0]} {BEAM[0][1]}L{BEAM[1][0]} {BEAM[1][1]}" stroke="{RED}" stroke-width="20"
        stroke-linecap="round" fill="none"/>
</svg>
'''
(BRAND / "luch.svg").write_text(svg, encoding="utf-8")

# Logo promo image: mark + wordmark on a dark background
W, H = 1600, 600
promo = Image.new("RGB", (W, H), "#0B0D12")
p = ImageDraw.Draw(promo)
mark = img.resize((300, 300), Image.LANCZOS)
promo.paste(mark, (110, 150), mark)
try:
    f = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 190)
    f2 = ImageFont.truetype(r"C:\Windows\Fonts\segoeui.ttf", 40)
except OSError:
    f = f2 = ImageFont.load_default()
p.text((470, 190), "Luch", font=f, fill=INK)
p.text((478, 400), "Скриншот в два движения: PrtScn → Enter", font=f2, fill="#8A93A6")
promo.save(BRAND / "luch-logo.png")

print("ok")
