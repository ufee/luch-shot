"""Тюнинг луча: та же формула, что в Rust, разные параметры."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "design" / "beam"
base = Image.open(OUT / "base.png").convert("RGB")
W, H = base.size
arr = np.asarray(base).astype(np.float32)
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
TINT = np.array([14, 8, 6], dtype=np.float32)  # BGRA затемнения
WARM = np.array([224, 245, 255], dtype=np.float32)  # BGRA тёплого света
SEL = (300, 600, 1200, 1150)  # как в последнем тесте


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def render(taper, w0, strength, spill, power, dim_alpha=0.62):
    x0, y0, x1, y1 = SEL
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    left = cx < W / 2
    ox = -110 if left else W + 110
    oy = -90
    dx, dy = cx - ox, cy - oy
    length = np.hypot(dx, dy)
    ux, uy = dx / length, dy / length

    t = ((xx - ox) * ux + (yy - oy) * uy) / length
    lat = np.abs(-(xx - ox) * uy + (yy - oy) * ux)

    w1 = max(x1 - x0, y1 - y0) * taper
    tc = np.clip(t, 0, 1.2)
    half = w0 + (w1 - w0) * tc
    q = np.clip(lat / half, 0, 1)
    core = (1 - q * q) ** power

    fade_in = smoothstep(0.02, 0.22, t)
    fade_out = 1 - smoothstep(1.0, spill, t)
    bright = 0.35 + 0.65 * tc
    m = np.clip(core * fade_in * fade_out * bright, 0, 1)

    out = arr * (1 - dim_alpha) + TINT * dim_alpha
    out = out + m[..., None] * strength * WARM
    img = Image.fromarray(np.clip(out, 0, 255).astype(np.uint8))

    d = ImageDraw.Draw(img)
    d.rectangle(SEL, outline=(255, 255, 255), width=2)
    try:
        font = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 20)
    except OSError:
        font = ImageFont.load_default()
    text = f"{x1 - x0} × {y1 - y0}"
    tw = d.textlength(text, font=font)
    bx, by = x0 + 8, y0 - 44
    d.rounded_rectangle([bx, by, bx + tw + 22, by + 32], radius=8, fill=(16, 18, 25, 235))
    d.text((bx + 11, by + 4), text, font=font, fill=(255, 255, 255))
    return img


variants = {
    "t1-tight": render(taper=0.22, w0=10, strength=0.42, spill=1.03, power=1.2),
    "t2-medium": render(taper=0.30, w0=14, strength=0.36, spill=1.05, power=1.0),
    "t3-laser": render(taper=0.16, w0=8, strength=0.50, spill=1.02, power=1.6),
}

CARD_W, CARD_H = 760, 507
sheet = Image.new("RGB", (CARD_W * 3, CARD_H), "#0B0D12")
sd = ImageDraw.Draw(sheet)
try:
    f = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 26)
except OSError:
    f = ImageFont.load_default()

for i, (name, img) in enumerate(variants.items()):
    img.save(OUT / f"variant-{name}.png")
    # кроп вокруг выделения — так эффект видно крупнее
    crop = img.crop((0, 300, 1500, 1250)).resize((CARD_W - 20, CARD_H - 60), Image.LANCZOS)
    x = i * CARD_W + 10
    sheet.paste(crop, (x, 50))
    sd.text((x, 12), name, font=f, fill="#E6E9F0")

sheet.save(OUT / "comparison-tune.png")
print("ok")
