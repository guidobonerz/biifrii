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
| Salto beim Sprung vom Turm | A in der Luft | Leertaste in der Luft |
| Tauchen | B | C oder Strg |
| Hilfe öffnen und schließen (Blättern: LB/RB, Pfeile) | rechten Stick drücken | H oder F1 |
| Setup öffnen | in der Pause X | O oder F2 |
| Pause | Start | P oder Esc |
| Musik an/aus | Select | M |
| Vollbild / Beenden | – | F11 / Esc in der Pause |

## Regeln

- Kein festes Ziel. Punkte: Treffer 10, aus großer Entfernung 15.
- Fußball: einfach dagegenlaufen, er fliegt in Laufrichtung ins Tor.
- Wegweiser zeigen Richtung und Entfernung zum nächsten Tor, Loch und Korb.
- Golf: am Ball Aktion halten, mit der Bewegung zielen, an der weißen Marke loslassen.
  Weiter als 13 m vom Loch wird automatisch abgeschlagen (bis rund 100 m), näher wird geputtet.
  Direkt eingelocht gibt 50 Punkte. Aus dem Wasser kommt der Ball zum Abschlagsort zurück.
- Basketball: Aktion nimmt den Ball auf, danach Aktion halten und an der Marke loslassen.
- Blumen pflücken: davor stehen und Aktion drücken.
- Steine gehen auch im Rennen und Springen; sie stoßen Bälle und Kisten an und hüpfen übers Wasser.
- Graben geht jederzeit auf festem Boden. Drei Stiche ergeben ein Loch; manchmal liegt eine Goldmünze darin (20 Punkte).
- Jukebox: Eine steht rechts vom Start, eine in der Garage. Sieben Titel sind drin, von Rock und Surf bis Metal. Eine Goldmünze schaltet zum nächsten Lied, das dann läuft, bis die nächste Münze fällt.
- Inventar: Die Aktionstaste benutzt den Gegenstand in der Hand. Mit leeren Händen nimmt die Figur, was gerade passt. Tastennamen stehen nur in Pause, Hilfe und Setup.
- Ruinen: Rötliche, rissige Mauern stürzen nach vier Hammerschlägen ein (10 Punkte), graue halten.
- Autowracks lassen sich mit Hammer oder Baseballschläger verbeulen, nach zehn Treffern gibt es 15 Punkte.
- In jeder Ruine liegt eine Paintball-Pistole. Farbkugeln hinterlassen Kleckse auf allem, was sie treffen.
- Beim Graben kommt manchmal eine Sprühdose zum Vorschein. Damit lassen sich Mauern, Felsen, Wracks und Kisten besprühen.
- Tauchen: Tauchen halten sinkt, Springen halten taucht auf. Unter Wasser fängt die Harpune Fische; vom Motorboot aus geht es mit der Angel (10 Punkte je Fisch).
- Lagerfeuer: Baum fällen, drei Holzscheite sammeln, mit der Feuerstelle einen Steinkreis legen, Holz auflegen, Feuer machen, Fisch grillen und essen (20 Punkte). Gegrillt wird auf einem Rost, den man beim Graben findet und behält, oder an einem Stock aus dem Gebüsch oder von einem gefällten Baum, der dabei verbrennt.
- In Büschen steckt manchmal ein Energydrink. Im Inventar auswählen und austrinken: Danach kann die Figur 45 Sekunden fliegen. Springen halten steigt, Tauchen halten sinkt und landet, zweimal springen hebt wieder ab. Die Zeit läuft nur in der Luft. In der Luft trägt sie Lederjacke, Fliegerkappe und Brille; nach der Landung rennt sie einfach weiter. Die Aktionstaste springt ab, dann hängt sie am Fallschirm. Der öffnet sich auch, wenn die Flugzeit weit oben endet.
- In Büschen steckt manchmal eine Säge. Damit lassen sich die Holzbrücken über den Schluchten zersägen (10 Punkte).
- Quietscheenten liegen überall verstreut und werden im Vorbeilaufen eingesammelt. Am oder im See setzt Aktion sie aufs Wasser (5 Punkte je Ente), dort treiben sie umher und lassen sich wieder mitnehmen.
- In genau einer Felswand steckt eine Garage. Die Fernbedienung bekommt, wer eine Quietscheente gegen eine Mauer oder Felswand wirft (Aktion vor der Wand). Bis 16 m Entfernung öffnet Aktion damit das Tor.
- Irgendwo verdecken Kisten eine geheime Höhle (25 Punkte beim ersten Betreten). Drinnen steht auf einem Tisch eine alte Spielekonsole mit zwei eigenen Spielen: Stollenflitzer (Lorenfahrt: springen und ducken) und Funkelwerk (klettern und Zahnräder sammeln). Die beiden Spielmodule stecken im Boden oder im Gebüsch; mit dem ersten zeigt ein Schild „???“ den Weg. Das erste Durchspielen gibt je 50 Punkte.
- In gut der Hälfte der Welten steht weit draußen ein Schneeberg, ein Sessellift führt hinauf (Aktion an der Station). Ski und Schlitten muss man erst finden. Die Abfahrt gibt 20 Punkte, ein Salto über die Schanze 5. Im Schnee trägt die Figur Winterkleidung.
- Irgendwo blüht eine dichte Gänseblümchenwiese. Aktion wirft die Figur hinein, zurück bleibt ein Engel-Abdruck (10 Punkte).
- Der Höhleneingang ist zugewachsen. Den Weg macht nur die Machete frei, die man erst finden muss.
- Unter manchen Kisten liegt ein Loch mit einem Fund. Kiste wegschieben, dann Aktion.
- Pfeil und Bogen sind versteckt, Zielscheiben hängen an manchen Mauern der Ruinen. Aktion halten und im richtigen Moment loslassen (5, 10 oder 15 Punkte).
- Mit dem Messer schnitzt man am Ufer aus Schilf eine Flöte. Wer sie spielt, wird von einer Ziege verfolgt, bis sie Salz bekommt (15 Punkte).
- Manchmal grasen Kühe auf der Weide. Mit Aktion an der Flanke schubst man sie; im richtigen Takt schaukelt sie sich auf und kippt um (15 Punkte). Schiebt man eine Kiste an die Kuh, kommt man darüber auf ihren Rücken und kann reiten (20 Punkte beim ersten Mal).
- Kühe lassen manchmal einen Kuhfladen fallen. Mit einem gefundenen Böller und Zündhölzern lässt er sich sprengen (10 Punkte).
- Schlammlöcher: Am Rand nimmt Aktion Schlamm zum Werfen auf, in der Mitte wälzt sich die Figur darin. Wasser wäscht sie wieder sauber.
- Zwille: Eine Astgabel findet sich manchmal in gefällten Bäumen (Aktion durchsucht sie), ein Gummiband im Boden oder Gebüsch. Aus beidem baut Aktion eine Zwille, damit lässt sich der Dosenturm umschießen.
- Obstbäume tragen Äpfel, Birnen oder Pflaumen. Pflücken geht nur mit dem Obstpflücker, den man erst finden muss.
- Die Sprühdose zeichnet freihändig: Aktion setzt an, die Bewegung führt das Fadenkreuz, gehaltene Aktion sprüht. Steuerkreuz oder Mausrad wählen die Farbe.
- Kletterwald: Eine Leiter führt zum Baumhaus, am Geländer wirft Aktion Wasserbomben. Rechts geht es über den Baumwipfelpfad zum Ausguck, links durch den Hochseilgarten zur Seilrutsche (50 Punkte).
- Pilze wirken 15 Sekunden. Gelbgrün: Drache, Aktion halten speit Feuer. Braungrün: lange Nase. Fliegenpilz: große Augen, die Figur sitzt im Schneidersitz auf der Wiese.
- Sprachen: Deutsch, Englisch, Französisch und Spanisch, einstellbar im Setup.
- Goldmünzen, Sprühdose, Grillrost, Obstpflücker, Gummiband, Böller, Spielmodule, Messer, Machete, Pfeil und Bogen, Salz, Ski und Schlitten stecken mal im Boden, mal im Gebüsch.
- In der Garage steht der Beachbuggy. Er lässt sich überall abstellen, nur ins Wasser fährt er nicht. Brüchige Mauern rammt er um, Bälle und Kisten schiebt er weg.
- Auf einem See liegt ein Motorboot, an einem anderen steht ein Sprungturm mit zwei Brettern. Leitern: einfach dagegenlaufen. Punkte nach Höhe, 5 je Salto.
- Am Sprungturm und im Wasser trägt die Figur Badesachen. Blaue Schilder zeigen den Weg zu Garage, Boot und Turm.
- „Neue Welt“ im Setup erschafft eine andere, zufällige Welt; Punkte und Funde beginnen von vorn, die Einstellungen bleiben.
- Nacht: Im Setup einstellbar, fest oder automatisch nach der Uhr des Rechners (Dämmerung 6 bis 8 und 20 bis 22 Uhr). Nachts kommen beim Graben Feuerwerk und Zündhölzer zum Vorschein, zusammen angezündet geben sie ein Feuerwerk (10 Punkte).
- Bäume fallen nach vier Axthieben (Aktion halten).
- Vor einem Abgrund bleibt die Figur stehen, hinüber oder hinunter geht es nur mit einem Sprung.
- Kühe gehen keine Wände hinauf, auch nicht mit Reiter.
- Abstürzen geht nicht: In Schluchten hält sich die Figur an der Wand fest und klettert heraus.

- Hauptseite vor dem grauen Kinderzimmer: Spielen, Spielfigur, Setup (auch für die Sprache), Hilfe und Beenden, mit Stick, Pfeiltasten oder Maus.
- Das Spiel beginnt in einem tristen, grauen Kinderzimmer. Draußen regnet es, dazu spielt ein trauriges Klavier. Licht, Lampe, Schubladen, Zettel, Stift, Fenster und Bett lassen sich benutzen. Durch den Kleiderschrank geht es in die Welt, aber erst, wenn die Antwort auf das Rätsel auf dem Zettel steht. Geschrieben wird mit der Tastatur oder am Controller mit einem Buchstabenfeld, die Lösung gilt in der gewählten Sprache. Ein großes X, an eine Wand gesprüht, führt zurück.
- Spielfigur: Junge oder Mädchen, wählbar auf der Hauptseite, später mit dem Stift im Kinderzimmer oder im Setup.
- Holzkisten lassen sich zerschlagen; darin stecken Funde wie beim Graben und Suchen.
- Nüsse an einem Baum ausgelegt locken Eichhörnchen und Vögel an.
- Mit Hammer und Meißel wird aus einem Felsen eine Skulptur.
- Trampolin: Springen halten bringt immer höher, kurzes Tippen in der Luft macht einen Salto. Dazu gibt es Rückwärtssalto (X/F), Schraube (Y/G) und Grätsche (B/C halten); Kombinationen und Serien bringen mehr Punkte.
- Torwand mit drei Löchern in verschiedenen Höhen (10, 15 und 20 Punkte).
- Vom Sprungturm führt eine Wasserrutsche in den See.
- Bungee: Mit dem gefundenen Gummiseil geht es mitten auf einer Brücke in die Tiefe (25 Punkte).
- Ein Eiszapfen, in den See geworfen, lässt ihn zufrieren: Schlittschuhlaufen, mit dem Hammer ein Loch schlagen und darin angeln.
- Vogelturm: Wer die Wendeltreppe hinaufläuft, wird zum Vogel. Zwölf Ringe geben steigende Punkte, Aktion springt mit dem Fallschirm ab.
- Rafting: Am Anfang des Flusses liegt ein Schlauchboot. Felsen ausweichen, Münzen sammeln, ohne Kratzer gibt es 60 statt 30 Punkte.
- Tauchhöhle: Der Eingang liegt am Grund des Sees mit dem Sprungturm, Luftblasen verraten ihn. Am Ende des Gangs warten eine Schatztruhe und die Minenachterbahn.

## Release

GitHub Actions baut nur dann ein Release (Windows, ZIP mit EXE), wenn ein neues Versions-Tag gepusht wird.
Die Version übernimmt der Workflow aus dem Tag, `Cargo.toml` muss dafür nicht angepasst werden. Das Tag braucht drei Zahlen.

    git tag v0.1.2
    git push origin v0.1.2

## Aufbau

- `world.rs` Gelände, Pflanzen, Sportplätze · `player.rs` Bewegung · `things.rs` Bälle, Kisten, Steine, Löcher, fallende Bäume
- `sports.rs` Ballspiele, Axt, Spaten, Punkte · `game.rs` Spielzustand, Kamera, Tests
- `relics.rs` Mauern, Wracks, Brücken · `paint.rs` Farbkleckse und Graffiti auf Oberflächen
- `drive.rs` Beachbuggy, Motorboot, Garage, Sprungturm
- `arcade.rs` Spielekonsole mit ihren beiden Spielen
- `archery.rs` Bogenschießen
- `cans.rs` Zwille und Dosenturm · `mess.rs` Schlamm, Kuhfladen, Böller · `fungus.rs` Pilze und Drache
- `canopy.rs` Baumhaus, Baumwipfelpfad, Hochseilgarten
- `title.rs` Hauptseite · `spell.rs` Rätsel auf dem Zettel · `pick.rs` Figurenauswahl · `den.rs` Kinderzimmer · `fun.rs` Kisten, Nüsse, Skulpturen · `park.rs` Trampolin, Torwand, Wasserrutsche, Bungee
- `ice.rs` Eis · `bird.rs` Vogelturm, Ringe, Flügelschlag · `river.rs` Fluss und Rafting · `grotto.rs` Tauchhöhle und Minenachterbahn
- `lang.rs` Übersetzung beim Zeichnen; die Tabellen liegen in `assets/lang/`. Neue Texte dort ergänzen, ein Test meldet fehlende.
- `goat.rs` Ziege · `cow.rs` Kühe
- `mountain.rs` Skiberg, Sessellift, Gänseblümchenwiese
- `fishing.rs` Fische und Feuerstellen
- `inventory.rs` Gegenstände, Auswahl und ihre Bilder
- `help.rs` Hilfeseiten im Spiel · `setup.rs` Einstellungen, gespeichert in `%APPDATA%\biifrii\setup.txt` · `fireworks.rs` Feuerwerk
- `hero.rs` Spielfigur: 3D-Körper mit Skelett, alle Bewegungen werden berechnet
- `models.rs` 3D-Körper für Pflanzen, Felsen, Werkzeuge, Jukebox · `render.rs`, `textures.rs` Grafik · `input.rs`, `music.rs`
- `tools/build_hero.py` baut `assets/hero.bin` und `assets/hero_tex.png` aus dem Higgsfield-Modell `assets/raw/hero3d.glb`, dazu die Badesachen (`swim.bin`, `swim_tex.png`).
- `tools/trailer.py` schneidet den Trailer nach `trailer/`, die Szenen nimmt `tools/film.sh` auf.
- `tools/shots.sh` rendert Prüfbilder nach `target/shots3d/`; mit `PIXEL_BENCH=1` misst das Spiel seine Bildzeiten.
- `archiv-2d/` enthält die erste, zweidimensionale Fassung, `archiv-sprites/` die früheren gezeichneten Figurenbilder.
