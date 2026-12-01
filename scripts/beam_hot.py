"""Луч с чёткой кромкой и ярким ядром: должен читаться как свет, а не как дымка."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "design" / "beam"
base = Image.open(OUT / "base.png").convert("RGB")
W, H = base.size
arr = np.asarray(base).astype(np.float32)
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
TINT = np.array([6, 8, 14], dtype=np.float32)
WARM = np.array([255, 250, 240], dtype=np.float32)
SEL = (300, 600, 1200, 1150)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def shaft(w_start, w_end, soft, spill=1.04):
    x0, y0, x1, y1 = SEL
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    ox = -110 if cx < W / 2 else W + 110
    oy = -70
    dx, dy = cx - ox, cy - oy
    length = np.hypot(dx, dy)
    ux, uy = dx / length, dy / length
    t = ((xx - ox) * ux + (yy - oy) * uy) / length
    lat = np.abs(-(xx - ox) * uy + (yy - oy) * ux)
    tc = np.clip(t, 0, 1.1)
    half = w_start + (w_end - w_start) * tc
    q = np.clip(lat / half, 0, 1)
    # почти плато в центре, мягкая кромка заданной ширины
    body = 1.0 - smoothstep(1.0 - soft, 1.0, q)
    fade = smoothstep(0.0, 0.12, t) * (1.0 - smoothstep(1.0, spill, t))
    return np.clip(body * fade * (0.45 + 0.55 * tc), 0, 1)


def render(name, w_start, w_end, soft=0.25, strength=0.55, reveal=0.65, dim_alpha=0.68):
    m = shaft(w_start, w_end, soft)
    a_eff = dim_alpha * (1 - m * reveal)
    out = arr * (1 - a_eff[..., None]) + TINT * a_eff[..., None]
    out = out + m[..., None] * strength * WARM
    img = Image.fromarray(np.clip(out, 0, 255).astype(np.uint8))

    d = ImageDraw.Draw(img)
    d.rectangle(SEL, outline=(255, 255, 255), width=2)
    font = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 20)
    text = f"{SEL[2]-SEL[0]} × {SEL[3]-SEL[1]}"
    tw = d.textlength(text, font=font)
    d.rounded_rectangle([SEL[0]+8, SEL[1]-44, SEL[0]+8+tw+22, SEL[1]-12], radius=8, fill=(16,18,25,235))
    d.text((SEL[0]+19, SEL[1]-40), text, font=font, fill=(255,255,255))
    img.save(OUT / f"variant-{name}.png")
    return img


variants = {
    "w1-narrow-hot": render("w1-narrow-hot", 28, 55, soft=0.35, strength=0.70, reveal=0.7),
    "w2-mid": render("w2-mid", 45, 95, soft=0.28, strength=0.55, reveal=0.65),
    "w3-wide-soft": render("w3-wide-soft", 70, 150, soft=0.4, strength=0.40, reveal=0.6),
}

CARD_W, CARD_H = 760, 507
sheet = Image.new("RGB", (CARD_W * 3, CARD_H), "#0B0D12")
sd = ImageDraw.Draw(sheet)
f = ImageFont.truetype(r"C:\Windows\Fonts\seguisb.ttf", 26)
for i, (name, img) in enumerate(variants.items()):
    crop = img.crop((0, 300, 1500, 1250)).resize((CARD_W - 20, CARD_H - 60), Image.LANCZOS)
    sheet.paste(crop, (i * CARD_W + 10, 50))
    sd.text((i * CARD_W + 10, 12), name, font=f, fill="#E6E9F0")
sheet.save(OUT / "comparison-hot.png")
print("ok")
