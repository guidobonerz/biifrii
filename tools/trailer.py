"""Schneidet den Trailer im Takt der Spielmusik: python tools/trailer.py [Ordner für Rohfilm]

Nimmt fehlende Szenen mit tools/film.sh auf und schreibt trailer/biifrii-trailer.mp4 und trailer/vorschaubild.png.
Braucht ffmpeg, numpy und Pillow; Schrift und Schriftzug kommen aus src/textures.rs.
"""
import re, subprocess, sys, wave
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "target/trailer")
OUT = ROOT / "trailer"
W, H, FPS, RATE = 480, 270, 60, 48000
BEAT = FPS * 60 / 132  # rock1.ogg, erster Schlag bei 0,24 s
SKIP = 0.24
CREAM, GOLD, DARK = (255, 252, 240), (255, 226, 96), (24, 26, 44)

# Aufnahme, erstes Bild, Schläge, Text, Text ab Bild, Geräusche (Bild, Name, Lautstärke)
CUT = [
    ("run:20:460", 0, 8, "DU WOLLTEST NUR SPAZIEREN GEHEN.", 20, []),
    ("gorge:40:260", 0, 4, "KLEINER UMWEG.", 0, []),
    ("cliff:80:300", 0, 4, "NOCH EIN KLEINER UMWEG.", 0, []),
    ("soccer:0:320", 0, 6, "TOR!", 84, [(84, "Found", .9)]),
    ("ducks:200:420", 0, 4, "ENTEN AUSSETZEN.", 0, [(12, "Squeak", .9), (40, "Squeak", .6), (66, "Squeak", .8)]),
    ("hammer:0:660", 0, 4, "EIN AUTO VERSCHÖNERN.", 0, [(18, "Clang", .9), (51, "Clang", .9), (84, "Clang", 1)]),
    ("wall:60:300", 0, 4, "WÄNDE SIND NUR EIN VORSCHLAG.", 0, [(21, "Crack", .9), (54, "Crack", .9), (87, "Crash", 1)]),
    ("saw:200:440", 0, 4, "BRÜCKEN AUCH.", 0, [(0, "Saw", .9), (48, "Crash", 1)]),
    ("tag:40:260", 0, 4, "KUNST!", 0, [(4, "Hiss", .8)]),
    ("paint:200:440", 0, 4, "NOCH MEHR KUNST!", 0, [(k, n, .6) for k in range(4, 105, 13) for n in ("Pop", "Splat")]),
    ("dive:40:260", 0, 4, "ERST MAL ABKÜHLEN.", 0, [(88, "Splash", 1)]),
    ("spear:270:490", 0, 4, "MITTAGESSEN.", 0, [(22, "Pop", .9)]),
    ("firenight:20:240", 0, 4, "ABENDESSEN.", 0, [(0, "Fizz", .5)]),
    ("buggy:60:300", 0, 4, "HEIMFAHREN? NEIN.", 0, []),
    ("sail:210:430", 0, 4, "GANZ SICHER NICHT.", 0, [(0, "Splash", .5)]),
    ("drink:30:250", 0, 4, "WAS IST EIGENTLICH IN DIESER DOSE?", 0, [(8, "Fizz", .7)]),
    ("fly:0:560", 40, 8, "ACH SO.", 30, [(0, "Whistle", .5)]),
    ("chute:120:560", 20, 4, "UND WIEDER RUNTER.", 0, [(2, "Rustle", .9)]),
    ("cave:0:220", 12, 3, "HINTER DEN KISTEN IST NICHTS.", 0, []),
    ("console:0:220", 18, 3, "ÜBERHAUPT NICHTS.", 0, [(60, "Coin", .9)]),
    ("playmine:900:1340", 100, 3, "NA GUT. EIN SPIEL IM SPIEL.", 0, [(24, "Pop", .7), (60, "Coin", .5)]),
    ("playworks:60:280", 55, 2, "ODER ZWEI.", 0, [(12, "Coin", .5)]),
    ("firework:380:1000", 0, 9, "KEIN ZIEL. KEINE EILE. NUR DU.", 20, [(0, "Whistle", .7), (48, "Bang", 1), (100, "Bang", .9), (118, "Bang", .7), (152, "Bang", .9), (204, "Bang", 1)]),
    ("fly:0:560", 60, 14, None, 0, [(0, "Bang", .9)]),
]


def glyphs():
    src = (ROOT / "src/textures.rs").read_text(encoding="utf-8")
    font = {c: int(b.replace("_", ""), 2) for c, b in re.findall(r"'(.)' => 0b([01_]+)", src)}
    rows = re.findall(r'^ +"([.#]{20,30})",', src, re.M)
    assert len(rows) == 9, "Schriftzug nicht gefunden"
    return font, rows


FONT, LOGO = glyphs()


def text(im, y, s, t, color, x=None):
    assert all(c == " " or c in FONT for c in t), t
    wide = (len(t) * 4 - 1) * s
    assert wide <= W - 12, f"zu breit: {t}"
    x = (W - wide) // 2 if x is None else x
    # Umlaute: normaler Buchstabe mit Punkten darüber, das liest sich im Film leichter
    plain = t.translate(str.maketrans("ÄÖÜ", "AOU"))
    spots = [(x + (4 * i + b % 3) * s, y + b // 3 * s) for i, c in enumerate(plain) for b in range(15) if FONT.get(c, 0) >> (14 - b) & 1]
    spots += [(x + (4 * i + k) * s, y - 2 * s) for i, c in enumerate(t) if c in "ÄÖÜ" for k in (0, 2)]
    for px, py in spots:
        im[py - 2:py + s + 3, px - 2:px + s + 2] = DARK
    for px, py in spots:
        im[py:py + s, px:px + s] = color


# Kleinbuchstaben für die Adresse, die Spielschrift kennt nur große; acht Zeilen, die letzten zwei unter der Linie
LINK = "https://github.com/guidobonerz/biifrii"
SMALL = {
    "h": "#..,#..,##.,#.#,#.#,#.#", "t": ".#.,.#.,###,.#.,.#.,.##", "p": "...,...,##.,#.#,#.#,##.,#..,#..", "s": "...,...,.##,##.,.##,##.",
    ":": ".,.,.,#,.,#", "/": "..#,..#,.#.,.#.,#..,#..", "g": "...,...,.##,#.#,#.#,.##,..#,##.", "i": "#,.,#,#,#,#", "u": "...,...,#.#,#.#,#.#,.##",
    "b": "#..,#..,##.,#.#,#.#,##.", ".": ".,.,.,.,.,#", "c": "...,...,.##,#..,#..,.##", "o": "...,...,.#.,#.#,#.#,.#.", "m": ".....,.....,##.#.,#.#.#,#.#.#,#.#.#",
    "d": "..#,..#,.##,#.#,#.#,.##", "n": "...,...,##.,#.#,#.#,#.#", "e": "...,...,.#.,###,#..,.##", "r": "...,...,#.#,##.,#..,#..",
    "z": "...,...,###,.##,##.,###", "f": ".##,.#.,###,.#.,.#.,.#.",
}


def link_wide():
    return sum(len(SMALL[c].split(",")[0]) + 1 for c in LINK) - 1


def link(im, y, s):
    x, spots = (W - link_wide() * s) // 2, []
    for c in LINK:
        rows = SMALL[c].split(",")
        spots += [(x + i * s, y + j * s) for j, r in enumerate(rows) for i, q in enumerate(r) if q == "#"]
        x += (len(rows[0]) + 1) * s
    for px, py in spots:
        im[py - 2:py + s + 3, px - 2:px + s + 2] = DARK
    for px, py in spots:
        im[py:py + s, px:px + s] = GOLD


def logo(im, y, s):
    x0 = (W - len(LOGO[0]) * s) // 2
    spots = [(x0 + i * s, y + j * s, j) for j, row in enumerate(LOGO) for i, c in enumerate(row) if c == "#"]
    for x, yy, _ in spots:
        im[yy - 3:yy + s + 5, x - 3:x + s + 3] = DARK
    top, low = np.array([255, 226, 96]), np.array([220, 56, 62])
    for x, yy, j in spots:
        im[yy:yy + s, x:x + s] = top + (low - top) * j / 8


def path(take):
    name, a, _ = take.split(":")
    return RAW / f"{name}_{a}.raw"


def grab(film, k):
    im = np.array(film[min(k, len(film) - 1)])[::-1, :, :3]
    return im.copy()


def big(im, zoom):
    """Auf 1920x1080 mit harten Pixeln, `zoom` ab 1 schneidet mittig hinein."""
    ys = ((np.arange(1080) - 540) / (4 * zoom) + H / 2).astype(int).clip(0, H - 1)
    xs = ((np.arange(1920) - 960) / (4 * zoom) + W / 2).astype(int).clip(0, W - 1)
    return im[ys][:, xs]


def sound(name):
    with wave.open(str(RAW / f"{name}.wav")) as f:
        x = np.frombuffer(f.readframes(f.getnframes()), np.int16).astype(np.float32) / 32768
        n = int(len(x) * RATE / f.getframerate())
        return np.interp(np.linspace(0, len(x) - 1, n), np.arange(len(x)), x)


def render(jobs, to):
    """Zeichnet die Schnitte `jobs` und kodiert sie nach `to`."""
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080", "-r", str(FPS), "-i", "-",
        "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-threads", "3", "-pix_fmt", "yuv420p",
        "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", str(to)], stdin=subprocess.PIPE)
    for c, a, b in jobs:
        film = np.memmap(path(c[0]), np.uint8, "r").reshape(-1, H, W, 4)
        for k in range(b - a):
            # Das Schlussbild fliegt in halbem Tempo, damit die Adresse lange genug steht
            im = grab(film, c[1] + (k // 2 if c[3] is None else k))
            left = b - a - k
            if c[3] is None:
                # Schlussbild
                im = (im * 0.55).astype(np.uint8)
                logo(im, 62 + max(0, 8 - k) * 3, 9)
                if k >= 2 * BEAT:
                    text(im, 172, 4, "DAS ALLES IST MÖGLICH.", GOLD)
                if k >= 4 * BEAT:
                    text(im, 206, 2, "EINE ENDLOSE WELT. MIT ENTEN.", CREAM)
                if k >= 5 * BEAT:
                    link(im, 228, 3 if link_wide() * 3 <= W - 24 else 2)
                if left < 50:
                    im = (im * (left / 50)).astype(np.uint8)
            elif k >= c[4]:
                t, age = c[3], k - c[4]
                s = 4 if len(t) <= 26 else 3
                text(im, 222 + max(0, 4 - age) * 4, s, t, GOLD if age < 6 else CREAM)
            if a and k < 3:
                im = (im + (255 - im.astype(int)) * (0.55 - 0.18 * k)).astype(np.uint8)
            enc.stdin.write(big(im, 1 + 0.07 * max(0, 1 - k / 9) ** 2 * (a > 0)).tobytes())
    enc.stdin.close()
    assert enc.wait() == 0


def main():
    missing = sorted({c[0] for c in CUT if not path(c[0]).exists()})
    if not (RAW / "Bang.wav").exists():
        missing.append("sounds:0:0")
    if missing:
        subprocess.run(["sh", str(ROOT / "tools/film.sh"), RAW.as_posix(), *missing], check=True)
    OUT.mkdir(exist_ok=True)
    marks = np.round(np.cumsum([0] + [c[2] for c in CUT]) * BEAT).astype(int)
    total = marks[-1]

    # Ton: Musik, Geräusche darüber, am Schluss ausblenden
    song = subprocess.run(["ffmpeg", "-v", "error", "-ss", str(SKIP), "-i", str(ROOT / "assets/rock1.ogg"), "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    song = np.frombuffer(song, np.float32).reshape(-1, 2)
    mix = np.zeros((total * RATE // FPS, 2), np.float32)
    n = min(len(mix), len(song))
    mix[:n] = song[:n] * 0.85
    for c, m in zip(CUT, marks):
        for k, name, loud in c[5]:
            s, at = sound(name), (m + k) * RATE // FPS
            s = s[:len(mix) - at]
            mix[at:at + len(s)] += (s * loud * 0.55)[:, None]
    fade = int(1.8 * RATE)
    mix[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    mix = np.tanh(mix * 1.6) * 0.89
    mix.astype("<f4").tofile(RAW / "ton.f32")

    # Bild: vier Abschnitte gleichzeitig, danach ohne Verlust aneinandergehängt
    video = OUT / "biifrii-trailer.mp4"
    jobs = list(zip(CUT, marks.tolist(), marks.tolist()[1:]))
    groups = [[j for j in jobs if j[1] * 4 // total == g] for g in range(4)]
    parts = [RAW / f"teil{g}.mp4" for g in range(4)]
    with ProcessPoolExecutor(4) as pool:
        list(pool.map(render, groups, parts))
    (RAW / "teile.txt").write_text("".join(f"file '{p.name}'\n" for p in parts))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-i", str(RAW / "teile.txt"), "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", str(RAW / "ton.f32"),
        "-c:v", "copy", "-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart", str(video)], check=True)

    # Vorschaubild für YouTube
    film = np.memmap(path("fly:0:560"), np.uint8, "r").reshape(-1, H, W, 4)
    im = grab(film, 150)
    logo(im, 20, 11)
    text(im, 222, 6, "ALLES MÖGLICH!", GOLD)
    Image.fromarray(big(im, 1)).resize((1280, 720), Image.LANCZOS).save(OUT / "vorschaubild.png")
    print(f"{video}: {total / FPS:.1f} s")


if __name__ == "__main__":
    main()
