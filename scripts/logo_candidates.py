"""Luch: варианты знака/логотипа + производные иконки трея.

Выход:
  design/brand/logo-candidates.png   — сравнительный лист (тёмный фон)
  design/brand/tray-candidates.png   — как знаки читаются в трее (16/20/24 px)
  design/brand/<name>.png            — знак 512 px с прозрачностью
  design/brand/<name>.ico            — многор��змерная иконка для exe/трея
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path("design/brand")
OUT.mkdir(parents=True, exist_ok=True)

S = 512
BG = "#15161E"
INK = "#F0F3F8"
RED = "#E11D1D"
FONT_SB = r"C:\Windows\Fonts\seguisb.ttf"
FONT_R = r"C:\Windows\Fonts\segoeui.ttf"


def mark_canvas():
    return Image.new("RGBA", (S, S), (0, 0, 0, 0))


def tile(d, inset=int(S * 0.08), radius=int(S * 0.22), color=BG):
    d.rounded_rectangle([inset, inset, S - inset, S - inset], radius=radius, fill=color)


def brackets(d, color=INK, inset=int(S * 0.27), length=int(S * 0.15), width=int(S * 0.052)):
    r, b = inset + length, S - inset
    for pts in (
        [(inset, r), (inset, inset), (r, inset)],
        [(b - length, inset), (b, inset), (b, r)],
        [(inset, b - length), (inset, b), (r, b)],
        [(b, b - length), (b, b), (b - length, b)],
    ):
        d.line(pts, fill=color, width=width, joint="curve")


def a_frame_beam():
    """A. Кадр съёмки + красный луч по диагонали."""
    img = mark_canvas(); d = ImageDraw.Draw(img)
    tile(d); brackets(d)
    d.line([(int(S * 0.37), int(S * 0.63)), (int(S * 0.63), int(S * 0.37))],
           fill=RED, width=int(S * 0.072))
    return img


def b_beam_gradient():
    """B. Без плитки: две градиентные полосы света, только знак."""
    img = mark_canvas()
    px = img.load()
    c1, c2 = (47, 134, 255), (225, 29, 29)
    w = int(S * 0.13)
    # луч: параллелограмм с градиентом по диагонали
    d = ImageDraw.Draw(img)
    d.polygon([(int(S * 0.12), int(S * 0.78)), (int(S * 0.55), int(S * 0.12)),
               (int(S * 0.55) + w, int(S * 0.12) + w), (int(S * 0.12) + w, int(S * 0.78) + w)],
              fill=(255, 255, 255, 255))
    # залить градиентом только непрозрачные пиксели
    grad = Image.new("RGBA", (S, S))
    gp = grad.load()
    for y in range(S):
        for x in range(S):
            t = (x + (S - y)) / (2 * S)
            r = int(c1[0] + (c2[0] - c1[0]) * t)
            g = int(c1[1] + (c2[1] - c1[1]) * t)
            b = int(c1[2] + (c2[2] - c1[2]) * t)
            gp[x, y] = (r, g, b, 255)
    mask = img.split()[3]
    grad.putalpha(mask)
    return grad


def c_monogram():
    """C. Монограмма L в плитке + красная точка-луч."""
    img = mark_canvas(); d = ImageDraw.Draw(img)
    tile(d)
    w = int(S * 0.085)
    d.line([(int(S * 0.34), int(S * 0.28)), (int(S * 0.34), int(S * 0.69))], fill=INK, width=w)
    d.line([(int(S * 0.34), int(S * 0.69)), (int(S * 0.67), int(S * 0.69))], fill=INK, width=w)
    r = int(S * 0.072)
    cx, cy = int(S * 0.63), int(S * 0.30)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=RED)
    return img


def d_aperture():
    """D. Просвет: круг с диагональным срезом и красным сегментом."""
    img = mark_canvas(); d = ImageDraw.Draw(img)
    tile(d)
    r = int(S * 0.20)
    c = S // 2
    d.ellipse([c - r, c - r, c + r, c + r], outline=INK, width=int(S * 0.048))
    # красный сегмент сектора
    d.pieslice([c - r, c - r, c + r, c + r], start=200, end=290,
               fill=RED, outline=None)
    d.ellipse([c - r + int(S * 0.05), c - r + int(S * 0.05), c + r - int(S * 0.05), c + r - int(S * 0.05)],
              fill=BG)
    # рассекающая диагональ
    d.line([(int(S * 0.30), int(S * 0.70)), (int(S * 0.70), int(S * 0.30))],
           fill=INK, width=int(S * 0.036))
    return img


CANDS = {
    "a-frame-beam": (a_frame_beam, "Кадр + луч"),
    "b-beam": (b_beam_gradient, "Луч"),
    "c-monogram": (c_monogram, "Монограмма L"),
    "d-aperture": (d_aperture, "Просвет"),
}

# --- производные: PNG знака и ICO трея -------------------------------------
for name, (fn, _) in CANDS.items():
    img = fn()
    img.save(OUT / f"{name}.png")
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    ico_imgs = [img.resize((s, s), Image.LANCZOS) for s in sizes]
    ico_imgs[0].save(OUT / f"{name}.ico", format="ICO",
                     sizes=[(s, s) for s in sizes], append_images=ico_imgs[1:])

# --- лист сравнения ---------------------------------------------------------
CARD_W, CARD_H = 760, 360
sheet = Image.new("RGB", (CARD_W * 2, CARD_H * 2), "#0B0D12")
sh = ImageDraw.Draw(sheet)
try:
    f_mark = ImageFont.truetype(FONT_SB, 96)
    f_name = ImageFont.truetype(FONT_SB, 30)
    f_sub = ImageFont.truetype(FONT_R, 22)
except OSError:
    f_mark = f_name = f_sub = ImageFont.load_default()

for i, (name, (fn, title)) in enumerate(CANDS.items()):
    cx, cy = (i % 2) * CARD_W, (i // 2) * CARD_H
    card = Image.new("RGB", (CARD_W, CARD_H), "#12141C")
    cd = ImageDraw.Draw(card)
    icon = fn().resize((150, 150), Image.LANCZOS)
    card.paste(icon, (48, 60), icon)
    cd.text((222, 84), "Luch", font=f_mark, fill=INK)
    cd.text((222, 196), title, font=f_sub, fill="#8A93A6")
    cd.text((48, 262), name, font=f_sub, fill="#5E6779")
    # как читается в трее: 16/20/24/32 на тёмной и светлой панели
    y = 300
    for bi, bg in enumerate(("#1F2430", "#DDE1EA")):
        bx = 48 + bi * 340
        cd.rounded_rectangle([bx, y - 6, bx + 300, y + 44], radius=10, fill=bg)
        x = bx + 10
        for s in (16, 20, 24, 32):
            small = fn().resize((s, s), Image.LANCZOS)
            card.paste(small, (x, y + 18 - s // 2), small)
            x += s + 26
    sheet.paste(card, (cx + 4, cy + 4))
    sh.text((cx + 20, cy + 10), name, font=f_sub, fill="#4A5266")

sheet.save(OUT / "logo-candidates.png")
print("ok")
