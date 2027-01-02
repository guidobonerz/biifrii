"""Baut assets/hero.bin und assets/hero_tex.png aus dem Higgsfield-Modell assets/raw/hero3d.glb.

hero.bin (little endian): Anzahl Punkte, Indizes, Gelenke (je u32);
je Gelenk: Elterngelenk (i32), Ruhelage (3 f32);
je Punkt: Lage, Normale (je 3 f32), uv (2 f32), 4 Gelenke (u8), 4 Gewichte (f32); dann Indizes (u32).

swim.bin und swim_tex.png: dieselbe Figur in Badesachen (UV-Shirt, Shorts, barfuß), je Punkt Lage und Normale.
Den Rucksack des Modells trägt die Figur nur in der Luft, als Fallschirmpack; sonst liegt er flach am Rücken und ist umgefärbt.
pilot.bin und pilot_tex.png: ebenso mit Lederjacke und Fliegerkappe.
winter.bin und winter_tex.png: ebenso mit Steppjacke, Skihose, Handschuhen und Strickmütze.
"""
import struct
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).parent))
from glb import Glb

ROOT = Path(__file__).resolve().parent.parent
g = Glb(ROOT / "assets/raw/hero3d.glb")
p = g.j["meshes"][0]["primitives"][0]
at = lambda n: g.acc(p["attributes"][n])
v, n, uv, jo, we = at("POSITION"), at("NORMAL"), at("TEXCOORD_0"), at("JOINTS_0"), at("WEIGHTS_0").astype(float)
ix = g.acc(p["indices"]).reshape(-1, 3)
we = we / we.sum(1, keepdims=True)
skin = g.j["skins"][0]
ib = g.acc(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
rest = np.array([np.linalg.inv(m)[:3, 3] for m in ib])
names = [g.j["nodes"][k]["name"] for k in skin["joints"]]
parent = [-1] * len(names)
for a, k in enumerate(skin["joints"]):
    for c in g.j["nodes"][k].get("children", []):
        if c in skin["joints"]:
            parent[skin["joints"].index(c)] = a
assert all(q < k for k, q in enumerate(parent)), "Eltern müssen vor Kindern stehen"

# Textur: rote Flecken auf der Hose braun, Handschuhbraun zu Haut
tex = g.image(0).convert("RGB")
W, H = tex.size
main = jo[np.arange(len(jo)), we.argmax(1)]
hand = {names.index(k) for k in ("LeftHand", "LeftHand_End", "RightHand", "RightHand_End")}
leg = {names.index(k) for k in ("LeftUpLeg", "RightUpLeg", "Hips")}


def area(faces):
    m = Image.new("L", (W, H))
    d = ImageDraw.Draw(m)
    for t in faces:
        d.polygon([(uv[k][0] % 1 * W, uv[k][1] % 1 * H) for k in t], fill=255, outline=255)
    return np.array(m) > 0


px = np.array(tex).astype(float)
red = (px[..., 0] > 90) & (px[..., 0] > 2.3 * px[..., 1]) & (px[..., 0] > 2.3 * px[..., 2])
trousers = area([t for t in ix if all(main[k] in leg for k in t) and v[t][:, 2].mean() > -0.04 and v[t][:, 1].mean() < 0.68])
px[red & trousers] = (62, 34, 26)
hands = area([t for t in ix if all(main[k] in hand for k in t)])
lum = px @ (0.3, 0.6, 0.1)
tone = np.clip(lum / np.median(lum[hands]), 0.75, 1.12)[..., None] * np.array((232, 166, 118))
px[hands] = np.clip(tone, 0, 255)[hands]
# Aufhellen, damit Jacke und Hose im Spiel lesbar bleiben
px = 255 * (px / 255) ** 0.78
out = Image.fromarray(px.astype(np.uint8)).resize((512, 512), Image.BOX)

# ---------- Badesachen ----------
# Lage im Raum für jeden Bildpunkt der Textur
S = 1024
where = np.full((S, S, 3), np.nan)
bone = np.zeros((S, S), int)
for t in ix:
    q = uv[t] % 1 * S
    (x0, y0), (x1, y1) = np.floor(q.min(0)).astype(int) - 1, np.ceil(q.max(0)).astype(int) + 2
    if max(x1 - x0, y1 - y0) > S // 2:
        continue
    gx, gy = np.meshgrid(np.arange(max(x0, 0), min(x1, S)), np.arange(max(y0, 0), min(y1, S)))
    (ax, ay), (bx, by), (cx, cy) = q
    d = (by - cy) * (ax - cx) + (cx - bx) * (ay - cy)
    if abs(d) < 1e-9:
        continue
    a = ((by - cy) * (gx + .5 - cx) + (cx - bx) * (gy + .5 - cy)) / d
    b = ((cy - ay) * (gx + .5 - cx) + (ax - cx) * (gy + .5 - cy)) / d
    c = 1 - a - b
    slack = 1.5 / max(np.sqrt(abs(d)), 1)  # etwas Rand gegen Nähte
    ok = (a > -slack) & (b > -slack) & (c > -slack)
    inside = (a >= 0) & (b >= 0) & (c >= 0)
    ok &= inside | np.isnan(where[gy, gx, 0])
    where[gy[ok], gx[ok]] = a[ok, None] * v[t[0]] + b[ok, None] * v[t[1]] + c[ok, None] * v[t[2]]
    bone[gy[ok], gx[ok]] = main[t[0]]
base = np.array(out.resize((S, S), Image.NEAREST)).astype(float)
X, Y, Z = np.abs(where[..., 0]), where[..., 1], where[..., 2]
light = np.clip((base @ (0.3, 0.6, 0.1)) / 120, 0, 1)
SKIN, SHIRT, SHORTS, WHITE = (np.array(c, float) for c in ((244, 184, 138), (255, 208, 62), (38, 112, 206), (246, 248, 250)))
is_head = np.isin(bone, [names.index(k) for k in names if k.lower().startswith(("head", "neck"))])
is_red = (base[..., 0] > 100) & (base[..., 0] > 2.2 * base[..., 1]) & (base[..., 0] > 2.0 * base[..., 2])
known = ~np.isnan(where[..., 0])
new = base.copy()


def fill(mask, color):
    new[mask] = (color * (0.93 + 0.10 * light[..., None]))[mask]


body = known & ~is_head
arm = body & (X > 0.24) & (Y > 0.9)
fill(body & (Y > 0.66) & ~arm, SHIRT)
fill(arm & (X < 0.36), SHIRT)
fill(arm & (X >= 0.33) & (X < 0.36), WHITE)
fill(arm & (X >= 0.36), SKIN)
fill(body & (Y > 0.88) & (Y < 0.95) & ~arm, WHITE)  # Brustring
fill(body & (Y <= 0.66), SHORTS)
fill(body & (Y <= 0.66) & (Y > 0.36) & (X > 0.185), WHITE)  # Seitenstreifen
fill(body & (Y <= 0.36), SKIN)
fill(known & is_head & is_red & (Y < 1.32), SKIN)  # Schal wird Hals
Image.fromarray(np.clip(new, 0, 255).astype(np.uint8)).resize((512, 512), Image.BOX).quantize(200, dither=Image.Dither.NONE).convert("RGBA").save(ROOT / "assets/swim_tex.png")

w = v.astype(float).copy()
torso = ~np.isin(main, [names.index(k) for k in names if k.lower().startswith(("head", "neck")) or "Hand" in k or "ForeArm" in k])
# Rucksack und Schalende flach an den Rücken legen
back = -0.045 + 0.10 * np.clip(np.abs(w[:, 0]) / 0.24, 0, 1) ** 2
pack = torso & (w[:, 1] > 0.40) & (w[:, 2] < back)
w[pack, 2] = back[pack]
wide = torso & (w[:, 1] > 0.50) & (w[:, 1] < 1.0) & (np.abs(w[:, 0]) > 0.19)
w[wide, 0] = np.sign(w[wide, 0]) * 0.19
# Schal schrumpft auf den Halsumfang
neck = (w[:, 1] > 1.04) & (w[:, 1] < 1.20) & (np.abs(w[:, 0]) < 0.17)
r = np.hypot(w[:, 0], w[:, 2] - 0.06)
k = np.where(neck & (r > 0.10), (0.10 + (r - 0.10) * 0.35) / np.maximum(r, 1e-6), 1)
w[:, 0] *= k
w[:, 2] = 0.06 + (w[:, 2] - 0.06) * k
# Ärmelbündchen schmaler, die Unterarme sind jetzt nackt
cuff = np.clip((np.abs(w[:, 0]) - 0.35) / 0.03, 0, 1) * np.clip((0.60 - np.abs(w[:, 0])) / 0.05, 0, 1) * (w[:, 1] > 0.9)
r = np.hypot(w[:, 1] - 1.075, w[:, 2] - 0.06)
k = 1 - cuff * (1 - np.minimum(1, 0.052 / np.maximum(r, 1e-6)))
w[:, 1] = 1.075 + (w[:, 1] - 1.075) * k
w[:, 2] = 0.06 + (w[:, 2] - 0.06) * k
# Stiefel und Hosenaufschlag werden schlanke Beine und Füße
low = np.clip((0.42 - w[:, 1]) / 0.08, 0, 1) * np.interp(w[:, 1], [0.14, 0.20, 0.34, 0.37], [0.28, 0.42, 0.42, 0.25])
side = np.sign(w[:, 0])
cx = side * np.interp(w[:, 1], [0.0, 0.15, 0.42], [0.160, 0.155, 0.132])
cz = np.interp(w[:, 1], [0.0, 0.15, 0.42], [0.16, 0.138, 0.152])
w[:, 0] = cx * low + w[:, 0] * (1 - low)
w[:, 2] = cz * low + w[:, 2] * (1 - low)


def normals(w):
    """Normalen neu, über Texturnähte hinweg."""
    _, same = np.unique(v.round(4), axis=0, return_inverse=True)
    same = same.ravel()
    fn = np.cross(w[ix[:, 1]] - w[ix[:, 0]], w[ix[:, 2]] - w[ix[:, 0]])
    acc = np.zeros((same.max() + 1, 3))
    for c in range(3):
        np.add.at(acc, same[ix[:, c]], fn)
    m = acc[same]
    l = np.linalg.norm(m, axis=1, keepdims=True)
    return np.where(l > 1e-9, m / np.maximum(l, 1e-9), n)


(ROOT / "assets/swim.bin").write_bytes(np.hstack([w, normals(w)]).astype("<f4").tobytes())

# ---------- Alltagskleidung ohne Rucksack ----------
TEAL = np.array((58, 104, 106), float)
behind = Z < -0.045 + 0.10 * np.clip(X / 0.24, 0, 1) ** 2
new = base.copy()
warm = base[..., 0] > base[..., 2] * 1.12
# Rucksack und Träger bekommen die Farbe der Jacke, die Knopfleiste bleibt
back_side = body & ~arm & ~is_red & behind & (Y > 0.40)
new[back_side & (Y > 0.60)] = TEAL
new[back_side & (Y <= 0.60)] = np.median(base[body & (Y > 0.40) & (Y < 0.55) & ~behind & ~is_red], axis=0)
fill(body & (X < 0.30) & (Y > 0.62) & ~is_red & ~behind & warm & ((X > 0.035) | (Z < 0.1)), TEAL * 1.04)
slim = v.astype(float).copy()
red_point = np.array([(lambda c: c[0] > 100 and c[0] > 2.2 * c[1] and c[0] > 2.0 * c[2])(np.array(out.getpixel((int(a % 1 * 512) % 512, int(b % 1 * 512) % 512)), float)) for a, b in uv])
line = -0.045 + 0.10 * np.clip(np.abs(slim[:, 0]) / 0.24, 0, 1) ** 2
pack = torso & (slim[:, 1] > 0.40) & (slim[:, 2] < line)
# Das Schalende hängt knapp vor der Jacke
slim[pack, 2] = np.where(red_point, line - 0.022, line)[pack]
wide = torso & (slim[:, 1] > 0.50) & (slim[:, 1] < 1.0) & (np.abs(slim[:, 0]) > 0.20)
slim[wide, 0] = np.sign(slim[wide, 0]) * 0.20
slim_n = normals(slim)
smooth_back = np.stack([slim[:, 0] * 3.5, np.zeros(len(slim)), -np.ones(len(slim))], 1)
slim_n[pack] = (smooth_back / np.linalg.norm(smooth_back, axis=1, keepdims=True))[pack]
Image.fromarray(np.clip(new, 0, 255).astype(np.uint8)).resize((512, 512), Image.BOX).quantize(200, dither=Image.Dither.NONE).convert("RGBA").save(ROOT / "assets/hero_tex.png")

with open(ROOT / "assets/hero.bin", "wb") as f:
    f.write(struct.pack("<3I", len(v), ix.size, len(names)))
    for q, r in zip(parent, rest):
        f.write(struct.pack("<i3f", q, *r))
    for k in range(len(v)):
        f.write(struct.pack("<8f4B4f", *slim[k], *slim_n[k], *uv[k], *jo[k], *we[k]))
    f.write(ix.astype("<u4").tobytes())
print(len(v), "Punkte", len(ix), "Dreiecke", len(names), "Gelenke")

def dressed(w):
    """Normalen wie `normals`, am Rücken glatt."""
    m = normals(w)
    m[pack] = slim_n[pack]
    return m


# ---------- Fliegerkleidung: Lederjacke, Kappe, Rucksack des Modells als Fallschirmpack ----------
LEATHER, CAP, FLEECE, STRAP, OLIVE, STEEL = (np.array(c, float) for c in ((134, 74, 38), (98, 56, 34), (240, 226, 196), (44, 32, 30), (112, 122, 70), (206, 208, 204)))
new = base.copy()
jacket = body & (Y > 0.66) & ~is_red & ~(behind & ~arm) & (X < 0.60)
fill(body & (Y > 0.55) & ~arm & (base[..., 2] > base[..., 0]), CAP)  # Jackensaum
fill(jacket, LEATHER)
fill(jacket & (Y < 0.70) & ~arm, CAP)
fill(jacket & arm & (X > 0.55), FLEECE)
fill(jacket & ~arm & (X < 0.012) & (Z > 0.1), STEEL)
fill(jacket & ~arm & (X > 0.095) & (X < 0.135) & (Z > 0.05), OLIVE)
fill(body & ~arm & behind & (Y > 0.40) & ~is_red, OLIVE)


def capped(q):
    """Unter der Kappe: Oberkopf, Hinterkopf und Ohren."""
    x, y, z = np.abs(q[..., 0]), q[..., 1], q[..., 2]
    return ((y > 1.43) | ((y > 1.20) & ((z < 0.10) | ((x > 0.165) & (z < 0.22)))))


cap = known & is_head & capped(where)
fill(cap, CAP)
fill(cap & (Y > 1.36) & (Y < 1.42), STRAP)
fill(cap & (X < 0.012) & (Y > 1.45), STRAP)
Image.fromarray(np.clip(new, 0, 255).astype(np.uint8)).resize((512, 512), Image.BOX).quantize(200, dither=Image.Dither.NONE).convert("RGBA").save(ROOT / "assets/pilot_tex.png")
w = v.astype(float).copy()
head = np.isin(main, [names.index(k) for k in names if k.lower().startswith("head")])
under = head & capped(w)
mid, size = np.array((0.0, 1.40, 0.055)), np.array((0.225, 0.265, 0.235))
d = (w[under] - mid) / size
w[under] = mid + d / np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-6) * size
(ROOT / "assets/pilot.bin").write_bytes(np.hstack([w, normals(w)]).astype("<f4").tobytes())

# ---------- Winterkleidung: Steppjacke, Skihose, Handschuhe, Strickmütze ----------
JACKET, SEAM, PANTS, WOOL, BRIM, GLOVE = (np.array(c, float) for c in ((44, 150, 196), (28, 104, 150), (52, 58, 92), (226, 62, 58), (248, 244, 232), (250, 196, 64)))
new = base.copy()
coat = body & (Y > 0.62) & ~is_red
fill(body & (Y <= 0.62) & (Y > 0.20) & ~is_red, PANTS)
fill(coat, JACKET)
fill(coat & ~arm & ((Y % 0.085) < 0.014), SEAM)
fill(coat & arm & ((X % 0.085) < 0.014), SEAM)
fill(coat & ~arm & (X < 0.012) & (Z > 0.1), BRIM)
fill(coat & arm & (X > 0.57), GLOVE)
fill(cap, WOOL)
fill(cap & ((Y % 0.05) < 0.012), BRIM)
fill(cap & (Y > 1.40) & (Y < 1.465), BRIM)
Image.fromarray(np.clip(new, 0, 255).astype(np.uint8)).resize((512, 512), Image.BOX).quantize(200, dither=Image.Dither.NONE).convert("RGBA").save(ROOT / "assets/winter_tex.png")
w = slim.copy()
size = np.array((0.235, 0.285, 0.245))
d = (w[under] - mid) / size
w[under] = mid + d / np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-6) * size
# Dicke Polster, zwischen den Nähten am stärksten
thick = ~np.isin(main, [names.index(k) for k in names if k.lower().startswith(("head", "neck")) or "Hand" in k or "Foot" in k or "Toe" in k]) & (v[:, 1] > 0.20)
along = np.where((np.abs(v[:, 0]) > 0.24) & (v[:, 1] > 0.9), np.abs(v[:, 0]), v[:, 1])
puff = np.where(v[:, 1] > 0.62, 0.012 + 0.012 * np.abs(np.sin(along / 0.085 * np.pi)), 0.008)
smooth_n = normals(slim)
w[thick] += (smooth_n * puff[:, None])[thick]
(ROOT / "assets/winter.bin").write_bytes(np.hstack([w, dressed(w)]).astype("<f4").tobytes())
