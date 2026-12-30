"""Baut assets/hero.png aus den Higgsfield-Bildern in assets/raw/.

Figuren freistellen, über die Haarbreite auf einen Maßstab bringen, am Kopf
ausrichten, verkleinern und auf eine gemeinsame Palette reduzieren.
Zeilen: 3 Ansichten (Seite, vorn, hinten) x 15 Animationen, siehe src/sprites.rs.
"""
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter

RAW = Path(__file__).resolve().parent.parent / "assets/raw"
CW, CH, FOOT = 128, 112, 92  # muss zu src/sprites.rs passen
HEIGHT = 72  # Höhe der stehenden Figur
ANIMS = ["idle", "walk", "run", "jump", "climb", "swim", "push", "kick", "putt", "throw", "mantle", "chop", "pick", "drive", "stone"]
FILES = {"side_idle": "s_idle", **{f"{v}_{a}": f"n_{v}_{a}" for v in ("side", "front", "back") for a in ("run", "jump", "pick", "drive", "stone")},          "side_swim": "s_swim", "side_kick": "s_kick", "front_climb": "s_back_climb", "front_mantle": "s_back_mantle",
         "front_idle": "b_front", "back_idle": "b_back"}
# Geneigte Köpfe messen sich zu schmal, hier von Hand korrigiert
FIX = {"front_walk": 1.07, "front_climb": 0.95, "back_climb": 0.95, "side_throw": 0.95, "back_throw": 0.93}


def runs(flags, gap, least=40):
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
    return [r for r in out if r[1] - r[0] > least]


def cutout(im):
    out = im.convert("RGBA")
    if min(im.convert("RGB").getpixel((3, 3))) > 230:  # weißer Hintergrund
        rgb = im.convert("RGB")
        ImageDraw.floodfill(rgb, (0, 0), (255, 0, 255), thresh=60)
        im = rgb
    r, g, b = im.convert("RGB").split()
    out.putalpha(ImageChops.subtract(ImageChops.darker(r, b), g).point(lambda v: 0 if v > 70 else 255))
    return out


def hair(fr):
    r, g, b, a = fr.split()
    m = ImageChops.multiply(r.point(lambda v: 255 * (v > 180)), g.point(lambda v: 255 * (60 < v < 175)))
    m = ImageChops.multiply(m, ImageChops.subtract(r, b).point(lambda v: 255 * (v > 135)))
    m = ImageChops.multiply(m, ImageChops.subtract(g, b).point(lambda v: 255 * (v > 25)))
    m = ImageChops.multiply(m, a)
    cols = [v > 255 * 0.02 for v in m.resize((m.width, 1), Image.BOX).get_flattened_data()]
    x0, x1 = max(runs(cols, 14, 10), key=lambda t: t[1] - t[0])
    strip = m.crop((x0, 0, x1, m.height)).resize((1, m.height), Image.BOX)
    y0, y1 = max(runs([v > 60 for v in strip.get_flattened_data()], 14, 10), key=lambda t: t[1] - t[0])
    return x0, y0, x1, y1


def islands(im):
    """Trennt Figuren über zusammenhängende Flächen (Äxte ragen in Nachbarspalten)."""
    q = 3
    m = im.getchannel("A").resize((im.width // q, im.height // q), Image.BOX).point(lambda v: 255 if v > 150 else 0)
    w, h = m.size
    left = {i for i, v in enumerate(m.get_flattened_data()) if v}
    parts = []
    while left:
        todo = [left.pop()]
        part = []
        while todo:
            i = todo.pop()
            part.append(i)
            for j in (i - 1, i + 1, i - w, i + w, i - w - 1, i - w + 1, i + w - 1, i + w + 1):
                if j in left:
                    left.remove(j)
                    todo.append(j)
        parts.append(part)
    big = sorted((p for p in parts if len(p) > w * h // 150), key=lambda p: sum(i % w for i in p) / len(p))
    out = []
    for p in big:
        mask = Image.new("L", (w, h))
        px = mask.load()
        for i in p:
            px[i % w, i // w] = 255
        mask = mask.filter(ImageFilter.MaxFilter(3)).resize(im.size, Image.NEAREST)
        one = im.copy()
        one.putalpha(ImageChops.multiply(im.getchannel("A"), mask))
        out.append(one)
    top = min(o.getbbox()[1] for o in out)
    low = max(o.getbbox()[3] for o in out)
    return [o.crop((o.getbbox()[0], top, o.getbbox()[2], low)) for o in out]


def frames_of(key):
    im = cutout(Image.open(RAW / f"{FILES.get(key, 's_' + key)}.png"))
    if key.endswith("chop"):
        return [(fr, hair(fr)) for fr in islands(im)]
    a = im.getchannel("A")
    found = []
    if key.endswith(("drive", "stone")):
        # Zwei Reihen; der Schläger ragt unter die Füße, daher zählt die mittlere Unterkante
        for y0, y1 in runs([v > 0 for v in a.resize((1, im.height), Image.BOX).get_flattened_data()], 25):
            part = islands(im.crop((0, y0, im.width, y1)))
            foot = sorted(f.getbbox()[3] for f in part)[len(part) // 2]
            for f in part:
                f.info["foot"] = foot
                found.append((f, hair(f)))
        return found
    for y0, y1 in runs([v > 1 for v in a.resize((1, im.height), Image.BOX).get_flattened_data()], 25):
        strip = im.crop((0, y0, im.width, y1))
        for x0, x1 in runs([v > 0 for v in strip.getchannel("A").resize((im.width, 1), Image.BOX).get_flattened_data()], 8):
            fr = strip.crop((x0, 0, x1, strip.height))
            found.append((fr, hair(fr)))
    return found[:8]


rows = [f"{v}_{a}" for v in ("side", "front", "back") for a in ANIMS]
# Haarbreite im Verhältnis zur Körpergröße, je Ansicht an der stehenden Figur gemessen
HAIR = {}
for v in ("side", "front", "back"):
    fr, h = frames_of(f"{v}_idle")[0]
    HAIR[v] = (h[2] - h[0]) / (fr.getbbox()[3] - fr.getbbox()[1]) * HEIGHT
print(HAIR)
sheet = Image.new("RGBA", (CW * 8, CH * len(rows)))
for row, key in enumerate(rows):
    found = frames_of(key)
    widths = sorted(h[2] - h[0] for _, h in found)
    scale = HAIR['back' if key.endswith('_climb') and key != 'side_climb' else key.split('_')[0]] / (widths[-1] if key.endswith("throw") else widths[len(widths) // 2]) * FIX.get(key, 1.0)
    reach = max((fr.width - (h[0] + h[2]) / 2) * scale for fr, h in found)
    print(f"{key:12} {len(found)} Bilder, Höhe {max(f.height for f, _ in found) * scale:.0f}, Haare {widths}")
    cells = []
    for fr, h in found:
        ax = (h[0] + h[2]) / 2 * scale - (2 if key.startswith("side") else 0)
        ay = fr.height * scale
        if "foot" in fr.info:
            ay = fr.info["foot"] * scale
        if key.endswith("jump"):
            ay = fr.getbbox()[3] * scale
        elif key == "side_climb":
            ax = (h[0] + h[2]) / 2 * scale + reach - 9  # Hände reichen bis an die Wand
        elif key.endswith("swim"):
            ay = (h[1] + h[3]) / 2 * scale + 55  # Kopf schaut aus dem Wasser
            ax += -18 if key == "side_swim" else 0
        elif key in ("front_throw", "back_throw"):
            ax = fr.width / 2 * scale  # Hände verdecken die Haare
        size = (max(1, round(fr.width * scale)), max(1, round(fr.height * scale)))
        small = Image.composite(fr, Image.new("RGBA", fr.size), fr.getchannel("A")).resize(size, Image.BOX)
        cells.append((small, round(CW / 2 - ax), round(FOOT - ay)))
    if key in ("front_idle", "back_idle"):  # Atmen: Oberkörper sinkt um einen Pixel
        im, x, y = cells[0]
        low = im.copy()
        cut = im.height * 3 // 5
        low.paste(im.crop((0, 0, im.width, cut)), (0, 1))
        low.paste((0, 0, 0, 0), (0, 0, im.width, 1))
        cells.append((low, x, y))
    for i, (im, x, y) in enumerate(cells):
        assert x >= 0 and y >= 0 and x + im.width <= CW and y + im.height <= CH, (key, i, x, y, im.size)
        sheet.paste(im, (i * CW + x, row * CH + y))

# Halbtransparente Randpixel durch volle Farbe ersetzen (Farbe war vorher auf Schwarz gemischt)
alpha = sheet.getchannel("A").point(lambda v: 255 if v >= 128 else 0)
flat = Image.new("RGB", sheet.size, (40, 26, 30))
flat.paste(sheet.convert("RGB"), (0, 0), alpha)
out = flat.quantize(40, method=Image.MEDIANCUT, dither=Image.Dither.NONE).convert("RGBA")
out.putalpha(alpha)
out.save(RAW.parent / "hero.png")
