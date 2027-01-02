# biifrii

Endlose 3D-Landschaft im Pixelstil, geschrieben in Rust (macroquad/miniquad, gilrs).
Frei herumlaufen, klettern, schwimmen, Kisten schieben, Bäume fällen und Ball spielen.

[![Blick vom Baumwipfelpfad über Schlucht und See](docs/biifrii.png)](https://youtu.be/-aC4Dtr3Th4)

**[Trailer auf YouTube ansehen](https://youtu.be/-aC4Dtr3Th4)**

Fertige Versionen für Windows, Linux und macOS gibt es unter [Releases](https://github.com/guidobonerz/biifrii/releases).
Die macOS-Version ist nicht bei Apple beglaubigt und muss beim ersten Start in den Systemeinstellungen unter „Datenschutz & Sicherheit“ erlaubt werden.

Selbst bauen (unter Linux vorher `libasound2-dev` und `libudev-dev` installieren):

    cargo run --release

Die Tasten gelten nach ihrer Beschriftung. Bei 8BitDo- und Nintendo-Controllern liegen A/B und X/Y andersherum als bei Xbox; das wird automatisch erkannt und lässt sich im Setup umstellen.

| Aktion | Controller | Tastatur / Maus |
|---|---|---|
| Rennen, Klettern, Schwimmen | linker Stick | WASD |
| Langsam gehen | Stick leicht neigen | Shift |
| Stein werfen (halten = weiterwerfen) | RT oder RB | R oder rechte Maustaste |
| Springen | A | Leertaste |
| Kamera | rechter Stick | Maus (nach Klick ins Fenster), Pfeile, Q/E |
| Aktion (Golf, Ball aufnehmen/werfen, Axt, Blume) | X | F oder linke Maustaste |
| Golfschläger wechseln (beim Zielen) | A | Leertaste |
| Mit dem Spaten graben | Y | G |
| Farbkugeln schießen (nach dem Fund der Pistole) | LT | V oder mittlere Maustaste |
| Inventar öffnen | LB | I, T oder Tab |
| Gegenstand schnell wechseln | Steuerkreuz links/rechts | Mausrad |
| Buggy und Boot: ein- und aussteigen | X | F |
| Buggy und Boot: Gas, Bremse/Rückwärts, Lenken | linker Stick oder RT / LT | W, S, A, D |
| Im Sprung aus dem Lauf: Salto vorwärts / rückwärts / seitwärts, Beine auseinander | A / X / Y, B halten | Leertaste / F / G, C halten |
| Salto beim Sprung vom Turm | A in der Luft | Leertaste in der Luft |
| Tauchen | B | C oder Strg |
| Hilfe öffnen und schließen (Blättern: LB/RB, Pfeile) | rechten Stick drücken | H oder F1 |
| Setup öffnen | in der Pause X | O oder F2 |
| Pause | Start | P oder Esc |
| Musik an/aus | Select | M |
| Vollbild / Beenden | – | F11 / Esc in der Pause |

## Release

GitHub Actions baut nur dann ein Release (Windows, ZIP mit EXE), wenn ein neues Versions-Tag gepusht wird.
Die Version übernimmt der Workflow aus dem Tag, `Cargo.toml` muss dafür nicht angepasst werden. Das Tag braucht drei Zahlen.

    git tag v0.1.2
    git push origin v0.1.2

## Version

Die Hauptseite hat den Punkt „Info“ mit der Versionsnummer. Beim Start fragt das Spiel im Hintergrund auf GitHub nach, ob es ein neueres Release gibt, und meldet das dort.
Übertragen werden keine Daten über den Spieler; ohne Internet läuft alles wie gewohnt.

## Aufbau

- `world.rs` Gelände, Pflanzen, Sportplätze · `player.rs` Bewegung · `things.rs` Bälle, Kisten, Steine, Löcher, fallende Bäume
- `sports.rs` Ballspiele, Axt, Spaten, Punkte · `game.rs` Spielzustand, Kamera, Tests
- `relics.rs` Mauern, Wracks, Brücken · `paint.rs` Farbkleckse und Graffiti auf Oberflächen
- `drive.rs` Beachbuggy, Motorboot, Garage, Sprungturm
- `arcade.rs` Spielekonsole mit ihren beiden Spielen
- `archery.rs` Bogenschießen
- `cans.rs` Zwille und Dosenturm · `mess.rs` Schlamm, Kuhfladen, Böller · `fungus.rs` Pilze · `moon.rs` Weg zum Mond, Mondhöhle, Stube der Waldhütte · `dragon.rs` Drache: Skelett, Gang und Flug (`tools/build_dragon.py` baut `assets/dragon.bin`)
- `canopy.rs` Baumhaus, Baumwipfelpfad, Hochseilgarten
- `version.rs` Versionsnummer, Versionsprüfung, Info-Seite · `title.rs` Hauptseite · `spell.rs` Rätsel auf dem Zettel · `pick.rs` Figurenauswahl · `den.rs` Kinderzimmer · `fun.rs` Kisten, Nüsse, Skulpturen · `park.rs` Trampolin, Torwand, Wasserrutsche, Bungee
- `ice.rs` Eis · `bird.rs` Vogelturm, Ringe, Flügelschlag · `river.rs` Fluss und Rafting · `grotto.rs` Tauchhöhle und Minenachterbahn · `mine.rs` Zwergenmine, Wasserfall, Labyrinth · `minigolf.rs` fünf Minigolfbahnen · `vine.rs` Eisautomat, Bohnenranke, fliegender Teppich
- `lang.rs` Übersetzung beim Zeichnen; die Tabellen liegen in `assets/lang/`. Neue Texte dort ergänzen, ein Test meldet fehlende.
- `goat.rs` Ziege · `cow.rs` Kühe · `hen.rs` Hühner, Nester, Eier · `castle.rs` Sandburgen · `bait.rs` Fischfutter und Kescher · `wild.rs` Kaninchen, Rehe, Krokodil, Hai · `office.rs` geheimes Großraumbüro · `milk.rs` Melken · `cherry.rs` Kirschbaum, Schüssel, Kirschkernspucken · `plug.rs` Stöpsel im See · `rope.rs` Abseilen an Schluchten · `booth.rs` Wurfbude · `sub.rs` U-Boot, Luke und Garage · `range.rs` Schießbude · `chest.rs` Patronenkiste mit Rätsel · `geode.rs` Edelsteinhöhle · `mummy.rs` Sarkophag und Mumie · `tendril.rs` Ranken an den Schluchten · `abyss.rs` Tiefseebecken · `fauna.rs` Leuchttiere und Kraken · `glow.rs` Leuchthöhle · `spine.rs` schlängelnde Körper · `tiny.rs` Krabben, Krebse, Frösche, im Urwald Schnecken, Tausendfüßler und Asseln · `grove.rs` Urwald mit Bach, See, Hütte und Augenpaaren im Dunkeln · `folk.rs` Waldbewohner · `buzz.rs` Bienen, Hummeln, Libellen · `ants.rs` Ameisenhaufen
- `sea.rs` Salz- und Süßwasser, Korallen, Muscheln, Quallen · `village.rs` versunkenes Dorf
- `canal.rs` Wasserlauf mit Tunnel zwischen zwei Seen · `regatta.rs` Tore für das Motorboot · `surf.rs` Surfbecken · `rodeo.rs` Bullenreiten
- `mountain.rs` Skiberg, Sessellift, Gänseblümchenwiese
- `fishing.rs` Fische und Feuerstellen
- `inventory.rs` Gegenstände, Auswahl und ihre Bilder
- `help.rs` Hilfeseiten im Spiel · `setup.rs` Einstellungen, gespeichert in `%APPDATA%\biifrii\setup.txt` · `fireworks.rs` Feuerwerk
- `hero.rs` Spielfigur: 3D-Körper mit Skelett, alle Bewegungen werden berechnet
- `models.rs` 3D-Körper für Pflanzen, Felsen, Werkzeuge, Jukebox · `render.rs`, `textures.rs` Grafik · `input.rs`, `music.rs`
- `tools/build_wood.py` baut `assets/wood.bin` (Bäume, Stamm, Hütte und Tiere des Urwalds) aus den Higgsfield-Modellen in `assets/raw/wood/`.
- `tools/build_hero.py` baut `assets/hero.bin` und `assets/hero_tex.png` aus dem Higgsfield-Modell `assets/raw/hero3d.glb`, dazu die Badesachen (`swim.bin`, `swim_tex.png`).
- `tools/trailer.py` schneidet den Trailer nach `trailer/`, die Szenen nimmt `tools/film.sh` auf.
- `tools/shots.sh` rendert Prüfbilder nach `target/shots3d/`; mit `PIXEL_BENCH=1` misst das Spiel seine Bildzeiten.
- `archiv-2d/` enthält die erste, zweidimensionale Fassung, `archiv-sprites/` die früheren gezeichneten Figurenbilder.
