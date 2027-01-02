"""Baut assets/wood.bin aus den Higgsfield-Modellen in assets/raw/wood (Urwald: Bäume, Hütte, Tiere).

Braucht `pip install fast-simplification`. Die Texturfarben wandern in die Punkte, das Spiel zeichnet ohne Textur.
wood.bin (little endian): Anzahl der Körper (u32); je Körper: Anzahl Punkte, Indizes (je u32);
je Punkt: Lage (3 f32), Normale (3 i8), Farbe (3 u8), Unruhe in Zehnteln (u8); dann Indizes (u16).
Die Reihenfolge steht in PARTS und muss zu `grove::Part` passen.
Mit `--view` entsteht dazu assets/raw/wood/view.png.
"""
import struct
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
import fast_simplification

sys.path.insert(0, str(Path(__file__).parent))
from glb import Glb

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "assets/raw/wood"


def load(name):
    """Punkte, Dreiecke und je Punkt Farbe und Normale (sechs Spalten) in Weltlage."""
    g = Glb(RAW / f"{name}.glb")
    world = g.world()
    V, F, C, base = [], [], [], 0
    for k, n in enumerate(g.j["nodes"]):
        if "mesh" not in n:
            continue
        for p in g.j["meshes"][n["mesh"]]["primitives"]:
            v = g.acc(p["attributes"]["POSITION"]).astype(float)
            v = v @ world[k][:3, :3].T + world[k][:3, 3]
            uv = g.acc(p["attributes"]["TEXCOORD_0"])
            m = g.j["materials"][p["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
            t = g.j["textures"][m]
            src = t.get("source", t.get("extensions", {}).get("EXT_texture_webp", {}).get("source"))
            tex = np.array(g.image(src).convert("RGB"), float) / 255
            h, w = tex.shape[:2]
            c = tex[np.clip((uv[:, 1] % 1 * h).astype(int), 0, h - 1), np.clip((uv[:, 0] % 1 * w).astype(int), 0, w - 1)]
            nor = g.acc(p["attributes"]["NORMAL"]) @ world[k][:3, :3].T
            V.append(v); C.append(np.hstack([c, nor])); F.append(g.acc(p["indices"]).reshape(-1, 3).astype(int) + base)
            base += len(v)
    V, C, F = np.concatenate(V), np.concatenate(C), np.concatenate(F)
    # Nähte der Textur verschweißen, sonst reißt das Netz beim Vereinfachen auf
    _, first, inv = np.unique((V * 1e5).round().astype(int), axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    col = np.stack([np.bincount(inv, C[:, k]) for k in range(6)], 1) / np.bincount(inv)[:, None]
    F = inv[F]
    F = F[(F[:, 0] != F[:, 1]) & (F[:, 1] != F[:, 2]) & (F[:, 2] != F[:, 0])]
    return V[first], F, col


def nearest(P, V, C, k):
    """Mittlere Farbe und Normale der `k` nächsten Punkte des feinen Netzes."""
    out = np.empty((len(P), 6))
    for a in range(0, len(P), 256):
        d = ((P[a:a + 256, None] - V[None]) ** 2).sum(2)
        out[a:a + 256] = C[np.argpartition(d, k, 1)[:, :k]].mean(1)
    return out


def unit(n):
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def cluster(v, f, faces):
    """Fasst Punkte in Rasterzellen zusammen, bis höchstens `faces` Dreiecke bleiben.

    Loses Laub aus vielen Einzelteilen lässt sich anders nicht weit genug vereinfachen."""
    lo, hi = 0.0, float(np.ptp(v, axis=0).max()) / 4
    best = (v, f)
    for _ in range(14):
        cell = (lo + hi) / 2
        _, inv = np.unique(np.floor(v / cell).astype(int), axis=0, return_inverse=True)
        inv = inv.ravel()
        q = np.stack([np.bincount(inv, v[:, k]) for k in range(3)], 1) / np.bincount(inv)[:, None]
        g = inv[f]
        g = g[(g[:, 0] != g[:, 1]) & (g[:, 1] != g[:, 2]) & (g[:, 2] != g[:, 0])]
        g = g[np.unique(np.sort(g, 1), axis=0, return_index=True)[1]]
        if len(g) > faces:
            lo = cell
        else:
            hi, best = cell, (q, g)
    return best


def thin(mesh, faces, flat=False, soft=6):
    """Vereinfacht auf `faces` Dreiecke; `flat`: kantig, eine Farbe je Dreieck."""
    V, F, C = mesh
    v, f = fast_simplification.simplify(V.astype(np.float32), F.astype(np.int32), target_count=min(faces, len(F) - 1), agg=4)
    v, f = v.astype(float), f.astype(int)
    if len(f) > faces * 1.1:
        v, f = cluster(v, f, faces)
    if flat:
        mid = nearest(v[f].mean(1), V, C, soft)
        n = unit(np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]]))
        n *= np.where((n * mid[:, 3:]).sum(1, keepdims=True) < 0, -1, 1)
        v = v[f].reshape(-1, 3)
        return v, np.arange(len(v)).reshape(-1, 3), np.repeat(mid[:, :3], 3, 0), np.repeat(n, 3, 0)
    used, inv = np.unique(f, return_inverse=True)
    v, f = v[used], inv.reshape(-1, 3)
    c = nearest(v, V, C, soft)
    return v, f, c[:, :3], unit(c[:, 3:])


def stand(mesh, high=None, long=None, turn=0.0, sink=0.0, slim=1.0, trunk=False):
    """Dreht um die Hochachse, stellt auf den Boden und bringt auf Größe (m). `trunk`: Die Stammmitte kommt in den Ursprung."""
    V, F, C = mesh
    c, s = np.cos(turn), np.sin(turn)
    R = np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])
    V, C = V @ R, np.hstack([C[:, :3], C[:, 3:] @ R])
    lo, hi = V.min(0), V.max(0)
    k = high / (hi - lo)[1] if high else long / (hi - lo)[2]
    V = (V - [(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2]) * k
    V[:, 1] -= sink
    V[:, [0, 2]] *= slim
    if trunk:
        low = V[(V[:, 1] > 1.0) & (V[:, 1] < 1.8)][:, [0, 2]]
        mid = (np.percentile(low, 10, 0) + np.percentile(low, 90, 0)) / 2
        V[:, [0, 2]] -= mid
        print("Stamm: Halbmesser", np.percentile(np.linalg.norm(low - mid, axis=1), [50, 80, 95]).round(2))
    return V, F, C


def cut(mesh, keep):
    """Nur die Dreiecke, deren Mitte `keep` erfüllt."""
    V, F, C = mesh
    F = F[keep(V[F].mean(1))]
    used, inv = np.unique(F, return_inverse=True)
    return V[used], inv.reshape(-1, 3), C[used]


def even(part, mesh):
    """Ruhige Normalen aus der vereinfachten Form; die der feinen Felloberfläche ergäben Flecken."""
    v, f, c, _ = part
    V, _, C = mesh
    out = nearest(v[f].mean(1), V, C, 40)[:, 3:]
    n = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
    n *= np.where((n * out).sum(1, keepdims=True) < 0, -1, 1)
    m = np.zeros_like(v)
    for _ in range(3):
        m[:] = 0
        for k in range(3):
            np.add.at(m, f[:, k], n)
        # Nachbarflächen angleichen, die Fläche bleibt das Gewicht
        n = unit(m[f].mean(1)) * np.linalg.norm(n, axis=1, keepdims=True)
    return v, f, c, unit(m)


def plant(part):
    """Unruhe: Laub und Moos 1, Rinde 2,3."""
    c = part[2]
    green = (c[:, 1] > c[:, 0] * 1.02) & (c[:, 1] > c[:, 2])
    return np.where(green, 10, 23)


def build():
    parts = []

    def add(name, part, rough, tone=1.0):
        v, f, c, n = part
        assert len(v) < 65536, name
        parts.append((name, v, f, np.clip(c * tone, 0, 1), n, np.broadcast_to(rough, len(v))))

    for name, src, high, sink, near, far in [("OakA", "oak1", 15.0, 0.5, 4200, 800), ("OakB", "oak3", 13.0, 0.45, 4200, 800), ("Sequoia", "sequoia", 40.0, 0.7, 2600, 500)]:
        m = stand(load(src), high=high, sink=sink, slim=0.5 if src == "sequoia" else 1.0, trunk=True)
        for suffix, count in [("", near), ("Far", far)]:
            q = thin(m, count)
            add(name + suffix, q, plant(q), 1.25)
    m = stand(load("log"), long=7.5, sink=0.75)
    q = thin(m, 1500)
    add("Log", q, plant(q), 1.25)
    q = thin(stand(load("hut2"), high=5.2, sink=0.05), 7000, flat=True, soft=3)
    # Erleuchtete Fenster: Unruhe 255 heißt, die Farbe ist überhell
    c, v = q[2], q[0]
    lit = (c[:, 0] > 0.75) & (c[:, 1] > 0.42) & (c[:, 1] - c[:, 2] > 0.15) & (v[:, 1] < 2.6)
    print("Fensterpunkte", lit.sum(), v[lit].min(0).round(2), v[lit].max(0).round(2))
    add("Hut", q, np.where(lit, 255, 4), 1.1)
    animals(add)
    return parts


def animals(add):
    """Blick nach +z. Beine und Eulenkopf einzeln, Ursprung im Gelenk; am Schnitt überlappen sie sich."""
    # `tail`: Dahinter hängt der Schwanz, auch wenn er tiefer reicht als der Bauch
    for name, src, top, low, count, fore, hind, tail, tone in [("Fox", "fox2", 0.47, 0.40, 3600, (0.12, 0.45), (-0.40, -0.08), -0.42, 1.6), ("Badger", "badger", 0.34, 0.24, 2200, (0.02, 0.36), (-0.68, -0.30), -9, 1.1)]:
        m = stand(load(src), high=1.0)
        if name == "Fox":
            # Die Beine stehen nicht ganz mittig; das Fell darf kräftiger leuchten
            m[0][:, 0] += 0.05
            c = m[2][:, :3]
            grey = c.mean(1, keepdims=True)
            m[2][:, :3] = np.clip(grey + (c - grey) * 1.25, 0, 1)
        add(name, even(thin(cut(m, lambda q: (q[:, 1] > low) | (q[:, 2] < tail)), count, soft=2), m), 3, tone)
        for part, (a, b) in [("Fore", fore), ("Hind", hind)]:
            V, F, C = cut(m, lambda q: (q[:, 1] < top) & (q[:, 0] > 0.04) & (q[:, 2] > a) & (q[:, 2] < b))
            at = np.array([V[V[:, 1] < low][:, 0].mean(), top - 0.04, V[V[:, 1] < low][:, 2].mean()])
            print(name, part, "Gelenk", at.round(3))
            add(name + part, even(thin((V - at, F, C), 300, soft=2), (V - at, F, C)), 3, tone)
    add("Hedgehog", thin(stand(load("hedgehog"), high=1.0), 2400, soft=2), 3, 1.1)
    m = stand(load("owl"), high=1.0)
    add("Owl", even(thin(cut(m, lambda q: q[:, 1] < 0.62), 1800, soft=2), m), 3, 1.1)
    V, F, C = cut(m, lambda q: q[:, 1] > 0.56)
    add("OwlHead", even(thin((V - [0, 0.58, 0], F, C), 2200, soft=2), (V - [0, 0.58, 0], F, C)), 3, 1.1)


def view(parts):
    S = 300
    out = Image.new("RGB", (S * 3, S * len(parts)), "white")
    sun = np.array([0.55, 0.75, 0.35]) / np.linalg.norm([0.55, 0.75, 0.35])
    for row, (name, v, f, c, n, _) in enumerate(parts):
        mid, k = (v.min(0) + v.max(0)) / 2, S * 0.92 / (v.max(0) - v.min(0)).max()
        # Von vorn (+z), von rechts (+x), von oben
        for col, (x, y, z) in enumerate([((1, 0, 0), (0, 1, 0), (0, 0, 1)), ((0, 0, -1), (0, 1, 0), (1, 0, 0)), ((1, 0, 0), (0, 0, -1), (0, 1, 0))]):
            q = (v - mid) @ np.array([x, y, z], float).T * k
            im = Image.new("RGB", (S, S), "white")
            d = ImageDraw.Draw(im)
            light = 0.55 + 0.55 * np.clip(n[f].mean(1) @ sun, -0.4, 1)
            shade = np.clip(c[f].mean(1) * light[:, None] * 300, 0, 255).astype(int)
            for t in np.argsort(q[f][:, :, 2].mean(1)):
                d.polygon([(S / 2 + a, S / 2 - b) for a, b, _ in q[f[t]]], fill=tuple(shade[t]))
            d.text((4, 4), f"{name} {['+z', '+x', 'oben'][col]} {len(f)}", fill="red")
            out.paste(im, (col * S, row * S))
    return out


if __name__ == "__main__":
    parts = build()
    with open(ROOT / "assets/wood.bin", "wb") as o:
        o.write(struct.pack("<I", len(parts)))
        for name, v, f, c, n, r in parts:
            o.write(struct.pack("<II", len(v), f.size))
            row = np.zeros(len(v), [("p", "<f4", 3), ("n", "i1", 3), ("c", "u1", 3), ("r", "u1")])
            row["p"], row["n"], row["c"], row["r"] = v, (n * 127).round(), (c * 255).round(), r
            o.write(row.tobytes() + f.astype("<u2").tobytes())
            print(name, len(v), "Punkte", len(f), "Dreiecke", v.min(0).round(2), v.max(0).round(2))
    if "--view" in sys.argv:
        view(parts).save(RAW / "view.png")
