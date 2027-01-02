"""Baut assets/dragon.bin aus dem Higgsfield-Modell assets/raw/dragon/f1.glb: Netz mit Farben, Skelett und Gewichten.

Braucht `pip install fast-simplification`. dragon.bin (little endian): Anzahl Gelenke, Punkte, Indizes (je u32);
je Gelenk: Elterngelenk (i32), Ruhelage (3 f32);
je Punkt: Lage (3 f32), Normale (3 i8), Farbe (3 u8), 4 Gelenke (u8), 4 Gewichte (u8); dann Indizes (u16).
Der Drache schaut nach +z, rechts ist +x. Die Reihenfolge der Gelenke muss zu `dragon.rs` passen.
"""
import struct
import sys
from pathlib import Path
import numpy as np
import fast_simplification

sys.path.insert(0, str(Path(__file__).parent))
import build_wood as wood

ROOT = Path(__file__).resolve().parent.parent
wood.RAW = ROOT / "assets/raw/dragon"
FACES = 20000
# Die Flügel des Modells sind etwas kurz, sie wachsen ab der Schulter
SPAN = 1.32
ROOT_R = np.array((0.055, 0.045, 0.165))


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def wing_part(v):
    """Wie sehr ein Punkt zum Flügel gehört."""
    x = np.abs(v[:, 0])
    return smooth(0.046, 0.082, x) * smooth(-0.006, 0.014, v[:, 1] - np.minimum(0.4 * (x - 0.05), 0.02))


V, F, C = wood.load("f1")
V[:, 0] -= (V[:, 0].min() + V[:, 0].max()) / 2
# Der Kopf wird zum Vereinfachen aufgeblasen und behält so mehr Dreiecke je Fläche
Z0, YC = 0.33, 0.07
blow = lambda z: 1 + 34 * np.maximum(z - Z0, 0)
# Die dünne Flughaut franst sonst beim Vereinfachen aus
V += wood.unit(C[:, 3:]) * (0.0035 * wing_part(V))[:, None]
U = V.copy()
U[:, 0] *= blow(V[:, 2]); U[:, 1] = YC + (V[:, 1] - YC) * blow(V[:, 2]); U[:, 2] += np.maximum(V[:, 2] - Z0, 0) * 1.5
v, f = fast_simplification.simplify(U.astype(np.float32), F.astype(np.int32), target_count=FACES, agg=3)
used, inv = np.unique(f.astype(int), return_inverse=True)
v, f = v.astype(float)[used], inv.reshape(-1, 3)
v[:, 2] = np.where(v[:, 2] > Z0, Z0 + (v[:, 2] - Z0) / 2.5, v[:, 2])
v[:, 0] /= blow(v[:, 2]); v[:, 1] = YC + (v[:, 1] - YC) / blow(v[:, 2])
head = v[:, 2] > 0.33
c = np.empty((len(v), 6))
c[head], c[~head] = wood.nearest(v[head], V, C, 1), wood.nearest(v[~head], V, C, 3)
col = c[:, :3]
# Frischere, hellere Farben passend zum Spiel
mean = col.mean(1, keepdims=True)
col = np.clip(mean + (col - mean) * 1.45, 0, 1) ** 0.72

w = wing_part(v)
side = np.sign(v[:, 0])
root = ROOT_R * np.stack([side, np.ones(len(v)), np.ones(len(v))], 1)
v += (v - root) * ((SPAN - 1) * w)[:, None]
grow = lambda p: ROOT_R + (np.array(p, float) - ROOT_R) * SPAN

# ---------- Skelett ----------
names, parent, rest = [], [], []


def bone(name, up, at):
    names.append(name); parent.append(names.index(up) if up else -1); rest.append(np.array(at, float))


bone("body", None, (0, -0.02, 0.12))
for k, (up, at) in enumerate((("body", (0, 0.0, 0.235)), ("neck0", (0, 0.03, 0.30)), ("neck1", (0, 0.062, 0.355)))):
    bone(f"neck{k}", up, at)
for k, at in enumerate(((0, -0.02, 0.01), (0, -0.025, -0.09), (0, -0.025, -0.18), (0, -0.02, -0.27), (0, -0.015, -0.36))):
    bone(f"tail{k}", "body" if k == 0 else f"tail{k - 1}", at)
LEGS = {"fore": ((0.052, -0.035, 0.185), (0.058, -0.100, 0.190), (0.060, -0.160, 0.215)), "hind": ((0.050, -0.040, 0.055), (0.058, -0.095, 0.070), (0.060, -0.132, 0.008))}
for leg, at in LEGS.items():
    for s, q in (("R", 1), ("L", -1)):
        for k, p in enumerate(at):
            bone(f"{leg}{s}{k}", "body" if k == 0 else f"{leg}{s}{k - 1}", (p[0] * q, p[1], p[2]))
E, W = grow((0.135, 0.095, 0.172)), grow((0.205, 0.170, 0.278))
TIPS = [grow(p) for p in ((0.495, 0.165, 0.262), (0.495, 0.135, 0.068), (0.358, 0.110, -0.038), (0.210, 0.085, -0.008))]
for s, q in (("R", 1), ("L", -1)):
    m = np.array((q, 1, 1))
    bone(f"arm{s}", "body", ROOT_R * m)
    bone(f"fore_arm{s}", f"arm{s}", E * m)
    bone(f"hand{s}", f"fore_arm{s}", W * m)
    for k, t in enumerate(TIPS):
        # Die Finger sind leicht gewölbt: Höhe in der Mitte aus dem Netz ablesen
        mid = (W + t) / 2
        near = np.hypot(np.abs(v[:, 0]) - mid[0], v[:, 2] - mid[2]) < 0.03
        mid[1] = v[near & (w > 0.9), 1].mean()
        bone(f"finger{s}{k}", f"hand{s}", W * m)
        bone(f"tip{s}{k}", f"finger{s}{k}", mid * m)
idx = {n: k for k, n in enumerate(names)}

# ---------- Gewichte ----------
G = np.zeros((len(v), len(names)))
add = lambda n, mask, val: np.add.at(G, (np.where(mask)[0], idx[n]), val[mask])
x = np.abs(v[:, 0])

# Rumpf, Hals und Schwanz entlang einer Linie, am Hals schräg gemessen
s = np.where(v[:, 2] > 0.15, v[:, 2] * 0.9 + v[:, 1] * 0.45, v[:, 2] * 0.9)
s = np.where((v[:, 1] > 0.078) & (v[:, 2] > 0.30), 1.0, s)
chain = [("tail4", -0.324), ("tail3", -0.243), ("tail2", -0.162), ("tail1", -0.081), ("tail0", 0.009), ("body", 0.215), ("neck0", 0.284), ("neck1", 0.345), ("neck2", None)]
left = np.ones(len(v))
spine = np.zeros_like(G)
for n, end in chain:
    here = left if end is None else left * (1 - smooth(end - 0.03, end + 0.03, s))
    spine[:, idx[n]] += here
    left = left - here

leg = np.where(v[:, 1] < -0.105, 1.0, smooth(-0.02, -0.075, v[:, 1]) * smooth(0.022, 0.048, x)) * (w < 0.01) * (v[:, 2] > -0.03) * (v[:, 2] < 0.33)
legs = np.zeros_like(G)
for kind, at in LEGS.items():
    zone = (v[:, 2] > 0.125) if kind == "fore" else (v[:, 2] <= 0.125)
    for sn, q in (("R", 1), ("L", -1)):
        m = zone & (v[:, 0] * q > 0)
        knee, foot = smooth(at[1][1] + 0.016, at[1][1] - 0.016, v[:, 1]), smooth(at[2][1] + 0.012, at[2][1] - 0.012, v[:, 1])
        for n, val in ((0, 1 - knee), (1, knee * (1 - foot)), (2, knee * foot)):
            legs[m, idx[f"{kind}{sn}{n}"]] = val[m]

wings = np.zeros_like(G)
deg = lambda a: np.degrees(np.arctan2(-(a[..., 2] - W[2]), a[..., 0] - W[0]))
base = np.array([deg(t) for t in TIPS])
long = np.array([np.hypot(t[0] - W[0], t[2] - W[2]) for t in TIPS])
print("Finger bei", base.round(1), "Grad, Spannweite", 2 * np.abs(v[:, 0]).max().round(3))


def far(a, b, p):
    """Abstand zur Strecke a-b."""
    d = b - a
    t = np.clip(((p - a) @ d) / (d @ d), 0, 1)
    return np.linalg.norm(p - a - t[:, None] * d, axis=1)


p = np.stack([x, v[:, 1], v[:, 2]], 1)
phi, r = deg(p), np.hypot(p[:, 0] - W[0], p[:, 2] - W[2])
phi = np.where(phi < -90, phi + 360, phi)
close = deg(E)
inner = smooth(0, 1, (phi - base[3] - 2) / (close - base[3] - 2))
fan = np.zeros((len(v), 4))
fan[:, 0] = np.interp(phi, [base[0], base[1]], [1, 0])
fan[:, 1] = np.interp(phi, base[:3], [0, 1, 0])
fan[:, 2] = np.interp(phi, base[1:], [0, 1, 0])
fan[:, 3] = np.interp(phi, base[2:], [0, 1])
outer = smooth(0.40, 0.62, r / np.maximum((fan * long).sum(1), 1e-6))
palm = 1 - smooth(0.008, 0.035, r)
da, db = far(ROOT_R, E, p), far(E, W, p)
fore = da ** 2 / (da ** 2 + db ** 2 + 1e-12)
# Der Arm selbst ist steif, auch dicht neben der Haut
inner = np.maximum(inner, smooth(0.030, 0.012, np.minimum(da, db)) * (phi > base[3] + 6))
for sn, q in (("R", 1), ("L", -1)):
    m = v[:, 0] * q > 0
    val = {f"arm{sn}": inner * (1 - fore), f"fore_arm{sn}": inner * fore, f"hand{sn}": (1 - inner) * palm}
    for k in range(4):
        val[f"finger{sn}{k}"] = (1 - inner) * (1 - palm) * fan[:, k] * (1 - outer)
        val[f"tip{sn}{k}"] = (1 - inner) * (1 - palm) * fan[:, k] * outer
    for n, a in val.items():
        wings[m, idx[n]] = a[m]
G = wings * w[:, None] + (1 - w)[:, None] * (legs * leg[:, None] + spine * (1 - leg)[:, None])
G /= G.sum(1, keepdims=True)
# Entlang des Netzes glätten, dann bleiben die vier wichtigsten
edge = np.vstack([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
edge = np.vstack([edge, edge[:, ::-1]])
count = np.bincount(edge[:, 0], minlength=len(v))[:, None]
for _ in range(4):
    around = np.stack([np.bincount(edge[:, 0], G[edge[:, 1], k], len(v)) for k in range(G.shape[1])], 1)
    G = 0.5 * G + 0.5 * around / np.maximum(count, 1)
top = np.argsort(-G, 1)[:, :4]
val = np.take_along_axis(G, top, 1)
val = np.round(255 * val / val.sum(1, keepdims=True)).astype(int)
val[:, 0] += 255 - val.sum(1)

nor = np.zeros_like(v)
fn = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
for k in range(3):
    np.add.at(nor, f[:, k], fn)
nor = wood.unit(nor)
with open(ROOT / "assets/dragon.bin", "wb") as o:
    o.write(struct.pack("<3I", len(names), len(v), f.size))
    for q, a in zip(parent, rest):
        o.write(struct.pack("<i3f", q, *a))
    for k in range(len(v)):
        o.write(struct.pack("<3f3b3B4B4B", *v[k], *np.round(nor[k] * 127).astype(int), *np.round(col[k] * 255).astype(int), *top[k], *val[k]))
    o.write(f.astype("<u2").tobytes())
print(len(v), "Punkte", len(f), "Dreiecke,", int(head.sum()), "Punkte am Kopf,", len(names), "Gelenke")
print("\n".join(f"{k:2} {n:10} {parent[k]:3} {rest[k].round(3)}" for k, n in enumerate(names)))
if "--view" in sys.argv:
    np.savez(wood.RAW / "rig.npz", v=v, f=f, col=col, G=G)
