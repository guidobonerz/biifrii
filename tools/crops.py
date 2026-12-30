"""Legt Prüfbilder nebeneinander: python tools/crops.py [-f] name name ...  (-f: ganze Bilder statt Ausschnitte)"""
import glob, sys
from PIL import Image
names = sys.argv[1:]
full = names[0] == "-f"
f = [x for n in names[full:] for x in sorted(glob.glob(f"target/shots3d/{n}_*.png"))]
w, h, cols, z = (480, 270, 4, 1) if full else (150, 135, 6, 2)
c = Image.new("RGB", (cols * w * z, (len(f) + cols - 1) // cols * h * z))
for i, x in enumerate(f):
    im = Image.open(x).convert("RGB")
    k = im if full else im.crop((240 - w // 2, 82, 240 + w - w // 2, 82 + h)).resize((w * z, h * z), Image.NEAREST)
    k.paste(im.crop((0, 0, 70, 14)), (0, 0))
    c.paste(k, (i % cols * w * z, i // cols * h * z))
c.save("target/shots3d/sel.png")
print(len(f))
