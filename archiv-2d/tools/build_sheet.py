"""Baut assets/hero.png aus den Higgsfield-Bögen assets/raw/s_*.png.

Figuren freistellen, über die Haargröße auf einen Maßstab bringen, am Kopf
ausrichten, verkleinern und auf eine gemeinsame Palette reduzieren.
"""
from pathlib import Path
from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
CW, CH, FOOT = 80, 80, 64  # muss zu src/sprites.rs passen
HAIR_W = 17.0  # Haarbreite im Spiel -> Figur ca. 48 Pixel hoch
ROWS = [("idle", 1, 4), ("run", 2, 8), ("jump", 1, 5), ("climb", 1, 5), ("swim", 2, 6), ("kick", 1, 5)]


def runs(flags, gap):
    """Zusammenhängende True-Bereiche, kleine Lücken überbrückt."""
    out, start, last = [], None, None
    for i, f in enumerate(flags):
        if f:
            if start is None:
                start = i
            elif i - last > gap:
                out.append((start, last + 1))
                start = i
            last = i
    if start is not None:
        out.append((start, last + 1))
    return [r for r in out if r[1] - r[0] > 40]


def cutout(im):
    r, g, b = im.convert("RGB").split()
    # Magenta: Rot und Blau deutlich über Grün
    key = ImageChops.subtract(ImageChops.darker(r, b), g).point(lambda v: 0 if v > 70 else 255)
    out = im.convert("RGBA")
    out.putalpha(key)
    return out


def hair(fr):
    """Bounding Box der orangefarbenen Haare."""
    r, g, b, a = fr.split()
    m = ImageChops.multiply(r.point(lambda v: 255 * (v > 205)), g.point(lambda v: 255 * (90 < v < 165)))
    m = ImageChops.multiply(m, b.point(lambda v: 255 * (v < 85)))
    m = ImageChops.multiply(m, a)
    cols = [v > 255 * 0.012 for v in m.resize((m.width, 1), Image.BOX).get_flattened_data()]
    x0, x1 = max(runs(cols, 12), key=lambda t: t[1] - t[0])
    _, y0, _, y1 = m.crop((x0, 0, x1, m.height)).getbbox()
    return x0, y0, x1, y1


frames = []  # (Zeile, Index, Bild, Anker-x, Anker-y)
for row, (name, lines, count) in enumerate(ROWS):
    im = cutout(Image.open(ROOT / f"assets/raw/s_{name}.png"))
    a = im.getchannel("A")
    found = []
    ys = runs([v > 1 for v in a.resize((1, im.height), Image.BOX).get_flattened_data()], 25)
    assert len(ys) == lines, (name, ys)
    for y0, y1 in ys:
        strip = im.crop((0, y0, im.width, y1))
        sa = strip.getchannel("A")
        for x0, x1 in runs([v > 0 for v in sa.resize((im.width, 1), Image.BOX).get_flattened_data()], 8):
            fr = strip.crop((x0, 0, x1, strip.height))
            found.append((fr, hair(fr)))
    assert len(found) >= count, (name, len(found))
    found = found[:count]
    widths = sorted(h[2] - h[0] for _, h in found)
    scale = HAIR_W / widths[len(widths) // 2]
    reach = max((fr.width - (h[0] + h[2]) / 2) * scale for fr, h in found)
    print(name, len(found), "Maßstab", round(scale, 4), "Haarbreiten", widths)
    for i, (fr, h) in enumerate(found):
        hx, hy = (h[0] + h[2]) / 2 * scale, (h[1] + h[3]) / 2 * scale
        ax = hx - 2
        ay = fr.height * scale
        if name == "jump":
            ay = fr.getbbox()[3] * scale
        elif name == "climb":
            ax = hx + reach - 7  # Hände reichen bis an die Wand
        elif name == "swim":
            ax, ay = hx - 14, hy + 23  # Kopf schaut aus dem Wasser
        w, hh = max(1, round(fr.width * scale)), max(1, round(fr.height * scale))
        rgb = Image.composite(fr, Image.new("RGBA", fr.size), fr.getchannel("A"))
        frames.append((row, i, rgb.resize((w, hh), Image.BOX), ax, ay))

sheet = Image.new("RGBA", (CW * max(r[2] for r in ROWS), CH * len(ROWS)))
for row, i, fr, ax, ay in frames:
    x, y = round(CW / 2 - ax), round(FOOT - ay)
    assert x >= 0 and y >= 0 and x + fr.width <= CW and y + fr.height <= CH, (ROWS[row][0], i, x, y, fr.size)
    sheet.paste(fr, (i * CW + x, row * CH + y))

alpha = sheet.getchannel("A").point(lambda v: 255 if v >= 128 else 0)
flat = Image.new("RGB", sheet.size, (40, 26, 30))
flat.paste(sheet.convert("RGB"), (0, 0), alpha)
out = flat.quantize(32, method=Image.MEDIANCUT, dither=Image.Dither.NONE).convert("RGBA")
out.putalpha(alpha)
out.save(ROOT / "assets/hero.png")
