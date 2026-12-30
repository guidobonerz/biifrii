"""Rendert das Modell als Kontrollbild von vorn, Seite, hinten."""
import sys
import numpy as np
from PIL import Image
sys.path.insert(0, "tools")
from glb import Glb
g = Glb("assets/raw/hero3d.glb")
print({k: len(v) for k, v in g.j.items() if isinstance(v, list)})
W = g.world()
print([ (i.get("mimeType")) for i in g.j.get("images", [])])
for m in g.j["meshes"]:
    for p in m["primitives"]:
        print(p["attributes"].keys(), g.j["accessors"][p["indices"]]["count"] // 3, "Dreiecke")
if "skins" in g.j:
    s = g.j["skins"][0]
    ib = g.acc(s["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    for k, n in enumerate(s["joints"]):
        print(k, g.j["nodes"][n].get("name"), np.linalg.inv(ib[k])[:3, 3].round(3), "Kinder", [g.j["nodes"][c].get("name") for c in g.j["nodes"][n].get("children", [])])
p = g.j["meshes"][0]["primitives"][0]
v = g.acc(p["attributes"]["POSITION"]).astype(float); uv = g.acc(p["attributes"]["TEXCOORD_0"]); ix = g.acc(p["indices"]).reshape(-1, 3)
print("Maße", v.min(0), v.max(0), len(v))
tex = g.image(0).convert("RGB"); print(tex.size); tex = np.array(tex)
S = 500
out = Image.new("RGB", (S * 3, S), "white")
for n, a in enumerate((0, np.pi / 2, np.pi)):
    r = np.array([[np.cos(a), 0, -np.sin(a)], [0, 1, 0], [np.sin(a), 0, np.cos(a)]])
    q = v @ r.T
    c = (v.min(0) + v.max(0)) / 2; k = S * 0.95 / (v.max(0) - v.min(0)).max()
    x = q[:, 0] * k + S / 2; y = S / 2 - (q[:, 1] - c[1]) * k
    im = np.full((S, S, 3), 255, np.uint8); zb = np.full((S, S), -1e9)
    for t in ix:
        X, Y, Z = x[t], y[t], q[t, 2]
        d = (Y[1] - Y[2]) * (X[0] - X[2]) + (X[2] - X[1]) * (Y[0] - Y[2])
        if abs(d) < 1e-9: continue
        gx, gy = np.meshgrid(np.arange(max(0, int(X.min())), min(S, int(X.max()) + 2)), np.arange(max(0, int(Y.min())), min(S, int(Y.max()) + 2)))
        a0 = ((Y[1] - Y[2]) * (gx - X[2]) + (X[2] - X[1]) * (gy - Y[2])) / d; a1 = ((Y[2] - Y[0]) * (gx - X[2]) + (X[0] - X[2]) * (gy - Y[2])) / d; a2 = 1 - a0 - a1
        z = a0 * Z[0] + a1 * Z[1] + a2 * Z[2]
        ok = (a0 >= -.001) & (a1 >= -.001) & (a2 >= -.001) & (z > zb[gy, gx])
        if not ok.any(): continue
        U = a0[ok, None] * uv[t[0]] + a1[ok, None] * uv[t[1]] + a2[ok, None] * uv[t[2]]
        im[gy[ok], gx[ok]] = tex[np.clip((U[:, 1] % 1 * tex.shape[0]).astype(int), 0, tex.shape[0] - 1), np.clip((U[:, 0] % 1 * tex.shape[1]).astype(int), 0, tex.shape[1] - 1)]
        zb[gy[ok], gx[ok]] = z[ok]
    out.paste(Image.fromarray(im), (n * S, 0))
out.save("assets/raw/hero3d_view.png")
