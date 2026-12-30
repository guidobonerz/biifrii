#!/bin/sh
# Rendert Prüfszenen nach target/shots3d, vier Gruppen gleichzeitig.
# Ohne Angabe alle Szenen, sonst nur die genannten: sh tools/shots.sh wall wreck
cd "$(dirname "$0")/.." || exit 1
D=target/shots3d
mkdir -p $D
cargo build 2>&1 | grep -E '^(warning|error)' -A9
all=${*:-$(grep -oE '^ {8}\("[a-z]+"' src/shots.rs | tr -d ' ("')}
for g in 0 1 2 3; do
    part=$(echo $all | tr ' ' '\n' | awk "NR % 4 == $g" | paste -sd, -)
    [ -n "$part" ] && PIXEL_ONLY=$part PIXEL_SHOTS=$D timeout 80 ./target/debug/biifrii.exe &
done
wait
python - <<'P'
from PIL import Image, ImageDraw
import glob, os
for f in glob.glob('target/shots3d/*.rgba'):
    im = Image.frombytes('RGBA', (480, 270), open(f, 'rb').read()).convert('RGB').transpose(Image.FLIP_TOP_BOTTOM)
    ImageDraw.Draw(im).text((4, 4), os.path.basename(f)[:-5], fill=(255, 0, 0))
    im.save(f[:-5] + '.png')
    os.remove(f)
P
