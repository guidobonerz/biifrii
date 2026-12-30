#!/bin/sh
# Nimmt Szenen als Rohfilm auf: sh tools/film.sh <ordner> szene:von:bis ...   (Schritte, 120 je Sekunde)
cd "$(dirname "$0")/.." || exit 1
D=$1; shift
mkdir -p "$D"
# Eigener Ordner, damit ein laufendes Spiel den Bau nicht blockiert
T=${FILM_TARGET:-target/film}
cargo build --release --target-dir "$T" || exit 1
for g in 0 1 2 3; do
    part=$(printf '%s\n' "$@" | awk "NR % 4 == $g" | paste -sd, -)
    only=$(echo "$part" | tr ',' '\n' | cut -d: -f1 | sort -u | paste -sd, -)
    [ -n "$part" ] && PIXEL_ONLY=$only PIXEL_FILM=$part PIXEL_SHOTS=$D timeout 300 "$T/release/biifrii.exe" &
done
wait
