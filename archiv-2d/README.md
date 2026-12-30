# Pixel Runner

Endloses Pixel-Laufspiel in Rust (macroquad + gilrs). Hügel, Schluchten,
Kletterwände und Seen mit Inseln werden in beide Richtungen fortlaufend erzeugt.

    cargo run --release

| Aktion | Controller | Tastatur |
|---|---|---|
| Laufen / Schwimmen | linker Stick, Steuerkreuz | A/D, Pfeile |
| Springen | A oder B (PlayStation: Kreuz/Kreis) | Leertaste |
| Klettern | gegen die Wand drücken oder hoch/runter | ebenso, W/S |
| Tauchen | runter | S |
| Pause | Start | P |
| Vollbild / Beenden | – | F11 / Esc |

- Abstürzen geht nicht: Wer eine Schlucht verfehlt, hält sich an der Wand fest und klettert heraus.
- Bälle werden beim Laufen automatisch weggetreten.

## Aufbau

- `src/world.rs` Landschaft und Ballphysik, `src/player.rs` Bewegung,
  `src/gfx.rs` Software-Renderer (480x270), `src/input.rs` Eingabe, `src/sprites.rs` Animationen
- `assets/hero.png` Spritebogen, mit Higgsfield (Nano Banana 3) erzeugt;
  `tools/build_sheet.py` baut ihn aus den Rohbildern in `assets/raw/`
- `cargo test` lässt Bots minutenlang durch viele Welten laufen
