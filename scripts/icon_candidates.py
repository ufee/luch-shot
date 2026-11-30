"""Генерация вариантов иконки Luch для трея (сравнительный лист)."""
from PIL import Image, ImageDraw

S = 512          # рабочий размер
BG = "#15161E"
WHITE = "#F0F3F8"
RED = "#E11D1D"


def canvas():
    return Image.new("RGBA", (S, S), (0, 0, 0, 0))


def tile(d, color=BG, inset=int(S * 0.08), radius=int(S * 0.22)):
    d.rounded_rectangle([inset, inset, S - inset, S - inset], radius=radius, fill=color)


def corners(d, color=WHITE, inset=int(S * 0.26), length=int(S * 0.15), width=int(S * 0.055)):
    r = inset + length
    b = S - inset
    for pts in (
        [(inset, r), (inset, inset), (r, inset)],
        [(b - length, inset), (b, inset), (b, r)],
        [(inset, b - length), (inset, b), (r, b)],
        [(b, b - length), (b, b), (b - length, b)],
    ):
        d.line(pts, fill=color, width=width, joint="curve")


def cand_corners():
    img = canvas(); d = ImageDraw.Draw(img)
    tile(d); corners(d)
    return img


def cand_corners_ray():
    img = canvas(); d = ImageDraw.Draw(img)
    tile(d); corners(d)
    d.line([(int(S * 0.36), int(S * 0.66)), (int(S * 0.66), int(S * 0.36))],
           fill=RED, width=int(S * 0.075))
    return img


def cand_frame_full():
    img = canvas(); d = ImageDraw.Draw(img)
    tile(d)
    # полная рамка кадра с разрывом справа снизу + луч
    i = int(S * 0.26); w = int(S * 0.05)
    d.rounded_rectangle([i, i, S - i, S - i], radius=int(S * 0.05), outline=WHITE, width=w)
    d.line([(int(S * 0.34), int(S * 0.66)), (int(S * 0.66), int(S * 0.34))],
           fill=RED, width=w)
    return img


def cand_monogram():
    img = canvas(); d = ImageDraw.Draw(img)
    tile(d)
    w = int(S * 0.085)
    # «L» из двух штрихов + красная точка
    d.line([(int(S * 0.33), int(S * 0.27)), (int(S * 0.33), int(S * 0.70))], fill=WHITE, width=w)
    d.line([(int(S * 0.33), int(S * 0.70)), (int(S * 0.68), int(S * 0.70))], fill=WHITE, width=w)
    r = int(S * 0.075)
    d.ellipse([int(S * 0.60) - r, int(S * 0.26) - r, int(S * 0.60) + r, int(S * 0.26) + r], fill=RED)
    return img


def cand_vignette():
    """Луч света сквозь рамку: углы кадра + диагональный клин."""
    img = canvas(); d = ImageDraw.Draw(img)
    tile(d)
    corners(d, inset=int(S * 0.24), length=int(S * 0.13), width=int(S * 0.05))
    d.polygon([(int(S * 0.40), int(S * 0.62)), (int(S * 0.62), int(S * 0.40)),
               (int(S * 0.70), int(S * 0.48)), (int(S * 0.48), int(S * 0.70))], fill=RED)
    return img


CANDS = {
    "a-corners": cand_corners,
    "b-corners-ray": cand_corners_ray,
    "c-frame-ray": cand_frame_full,
    "d-monogram": cand_monogram,
    "e-beam": cand_vignette,
}

preview_sizes = [16, 20, 24, 32, 48]
zoom = 6
pad = 24
label_h = 28
cell_w = max(preview_sizes) * zoom + pad
sheet = Image.new("RGB", (cell_w * len(CANDS) + pad, 200 + label_h + 40), "#3A3F4B")
d0 = ImageDraw.Draw(sheet)

for idx, (name, fn) in enumerate(CANDS.items()):
    img = fn()
    # размеры под трей
    for j, s in enumerate(preview_sizes):
        small = img.resize((s, s), Image.LANCZOS)
        # два фона: тёмный и светлый
        for bg_i, bg in enumerate(("#1F2430", "#E8EAF0")):
            cell = Image.new("RGB", (zoom * 32 + 16, zoom * 32 + 16), bg)
            big = small.resize((s * zoom, s * zoom), Image.NEAREST)
            cell.paste(big, ((cell.width - big.width) // 2, (cell.height - big.height) // 2), big)
            x = idx * cell_w + pad + bg_i * (cell.width // 2)
            y = 120 + j * 34
            if j == 0:
                pass
            sheet.paste(cell.resize((cell.width // 2, cell.height // 2)), (x, y + j * 32))
    big = img.resize((160, 160), Image.LANCZOS)
    sheet.paste(big, (idx * cell_w + pad, 8), big)
    d0.text((idx * cell_w + pad, 176), name, fill="#FFFFFF")

sheet.save("design/final/icon-candidates.png")
print("ok")
