"""Luch mark (an L corner of a selection with a beam out of it) -> SVG, ICO, tray PNGs, promo.

Every raster size is drawn on its own pixel grid: the tile and the L are snapped to whole
pixels at 16, 20, 24 px and up, the beam is antialiased and starts exactly at the L's inner
corner, so nothing blurs and no gap opens at small sizes.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "brand"
ASSETS = ROOT / "assets"
BRAND.mkdir(parents=True, exist_ok=True)
ASSETS.mkdir(parents=True, exist_ok=True)

TILE = "#30343F"  # light enough to keep its edge on a dark taskbar
INK = "#F0F3F8"
RED = "#E11D1D"

# Geometry in viewBox 256 units (matches the SVG below)
V = 256
TILE_INSET, TILE_RADIUS = 16, 56
L_INSET, L_LEN, L_W = 48, 108, 36  # bottom-left corner of a selection
BEAM_END, BEAM_W = (196, 60), 36  # from the L's inner corner, as thick as the L

SS = 8  # supersampling of the antialiased parts


def render(n):
    """The mark at n x n px, snapped to that pixel grid."""
    k = n / V
    img = Image.new("RGBA", (n * SS, n * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    def px(v, lo=0):
        return max(lo, round(v * k))

    def rect(x0, y0, x1, y1, c):
        d.rectangle([x0 * SS, y0 * SS, x1 * SS - 1, y1 * SS - 1], fill=c)

    t = px(TILE_INSET)
    d.rounded_rectangle([t * SS, t * SS, (n - t) * SS - 1, (n - t) * SS - 1],
                        radius=TILE_RADIUS * k * SS, fill=TILE)

    a, ln, w = px(L_INSET), px(L_LEN, 2), px(L_W, 1)
    bottom = n - a
    # Beam first, from the snapped inner corner: its butt end hides under the L
    x0, y0 = (a + w) * SS, (bottom - w) * SS
    x1, y1 = BEAM_END[0] * k * SS, BEAM_END[1] * k * SS
    r = BEAM_W * k * SS / 2
    d.line([(x0, y0), (x1, y1)], fill=RED, width=round(2 * r))
    for x, y in ((x0, y0), (x1, y1)):
        d.ellipse([x - r, y - r, x + r, y + r], fill=RED)

    rect(a, bottom - w, a + ln, bottom, INK)  # horizontal arm
    rect(a, bottom - ln, a + w, bottom, INK)  # vertical arm
    return img.reduce(SS)


# Tray and window icons; the tray picks the size for the screen's scale (src/tray.rs)
for s in (16, 20, 24, 28, 32, 40, 48, 64, 128, 256, 512):
    render(s).save(ASSETS / f"luch-{s}.png", optimize=True)

sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
ico = [render(s) for s in sizes]
ico[-1].save(BRAND / "luch.ico", format="ICO", sizes=[(s, s) for s in sizes],
             append_images=ico[:-1])

# SVG source of the mark
inner = (L_INSET + L_W, V - L_INSET - L_W)
bottom = V - L_INSET
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
  <rect x="{TILE_INSET}" y="{TILE_INSET}" width="{V - 2 * TILE_INSET}" height="{V - 2 * TILE_INSET}"
        rx="{TILE_RADIUS}" fill="{TILE}"/>
  <path d="M{inner[0]} {inner[1]}L{BEAM_END[0]} {BEAM_END[1]}" stroke="{RED}" stroke-width="{BEAM_W}"
        stroke-linecap="round" fill="none"/>
  <path d="M{L_INSET} {bottom - L_LEN}H{L_INSET + L_W}V{inner[1]}H{L_INSET + L_LEN}V{bottom}H{L_INSET}Z"
        fill="{INK}"/>
</svg>
'''
(BRAND / "luch.svg").write_text(svg, encoding="utf-8", newline="\n")

# Logo promo image: mark + wordmark on a dark background
W, H = 1600, 600
promo = Image.new("RGB", (W, H), "#0B0D12")
p = ImageDraw.Draw(promo)
mark = render(300)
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
