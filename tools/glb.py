"""Kleiner GLB-Leser (nur numpy und Pillow)."""
import io, json, struct
import numpy as np
from PIL import Image

TYPES = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
COMP = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}


class Glb:
    def __init__(self, path):
        d = open(path, "rb").read()
        assert d[:4] == b"glTF"
        n = struct.unpack_from("<I", d, 12)[0]
        self.j = json.loads(d[20:20 + n])
        self.bin = d[20 + n + 8:]

    def view(self, i):
        v = self.j["bufferViews"][i]
        o = v.get("byteOffset", 0)
        return self.bin[o:o + v["byteLength"]], v.get("byteStride")

    def acc(self, i):
        a = self.j["accessors"][i]
        raw, stride = self.view(a["bufferView"])
        t, n = np.dtype(COMP[a["componentType"]]), TYPES[a["type"]]
        size, o = t.itemsize * n, a.get("byteOffset", 0)
        if stride and stride != size:
            out = np.stack([np.frombuffer(raw, t, n, o + k * stride) for k in range(a["count"])])
        else:
            out = np.frombuffer(raw, t, n * a["count"], o).reshape(a["count"], n)
        if a.get("normalized"):
            out = out / np.iinfo(t).max
        return out

    def image(self, i):
        return Image.open(io.BytesIO(self.view(self.j["images"][i]["bufferView"])[0]))

    def world(self):
        """Weltmatrix jedes Knotens."""
        out = {}

        def go(k, m):
            n = self.j["nodes"][k]
            if "matrix" in n:
                l = np.array(n["matrix"]).reshape(4, 4).T
            else:
                x, y, z, w = n.get("rotation", [0, 0, 0, 1])
                r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
                l = np.eye(4)
                l[:3, :3] = r * np.array(n.get("scale", [1, 1, 1]))
                l[:3, 3] = n.get("translation", [0, 0, 0])
            out[k] = m @ l
            for c in n.get("children", []):
                go(c, out[k])

        for r in self.j["scenes"][self.j.get("scene", 0)]["nodes"]:
            go(r, np.eye(4))
        return out
