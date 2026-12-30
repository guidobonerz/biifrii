//! Hilfe im Spiel: mehrere Seiten, passend zum benutzten Eingabegerät.

use crate::textures::{Canvas, Rgb};

enum Row {
    /// Taste am Controller, auf der Tastatur, Wirkung
    Key(&'static str, &'static str, &'static str),
    Head(&'static str),
    Line(&'static str),
}
use Row::{Head, Key, Line};

const PAGES: &[(&str, &[Row])] = &[
    ("STEUERUNG", &[
        Key("L-STICK", "WASD", "RENNEN, SCHWIMMEN"),
        Key("L-STICK LEICHT", "SHIFT", "LANGSAM GEHEN"),
        Key("R-STICK", "MAUS, PFEILE", "KAMERA"),
        Key("A", "LEERTASTE", "SPRINGEN"),
        Key("X", "F, LINKE MAUST.", "AKTION"),
        Key("LB", "I, T, TAB", "INVENTAR"),
        Key("STEUERKREUZ", "MAUSRAD", "GEGENSTAND WECHSELN"),
        Key("Y", "G", "GRABEN"),
        Key("RT", "R, RECHTE MAUST.", "STEIN WERFEN"),
        Key("LT", "V, MITTL. MAUST.", "FARBKUGELN"),
        Key("B", "C, STRG", "TAUCHEN"),
        Key("SELECT", "M", "MUSIK AN UND AUS"),
        Key("START", "P, ESC", "PAUSE"),
        Key("START, DANN X", "O, F2", "SETUP"),
    ]),
    ("UNTERWEGS", &[
        Head("KLETTERN"),
        Line("LAUF EINFACH GEGEN EINE FELSWAND ODER LEITER."),
        Line("ABSTÜRZEN KANNST DU NICHT."),
        Head("KISTEN"),
        Line("DAGEGENLAUFEN SCHIEBT SIE WEG."),
        Head("AKTIONEN"),
        Line("BÄUME FÄLLEN: AKTION HALTEN, VIER HIEBE."),
        Line("BLUMEN PFLÜCKEN, BÜSCHE DURCHSUCHEN: DAVORSTELLEN."),
        Head("GRABEN UND SUCHEN"),
        Line("GRABEN: DREI STICHE AUF FESTEM BODEN."),
        Line("GOLD UND ANDERES STECKT AUCH IN BÜSCHEN UND IN"),
        Line("LÖCHERN UNTER KISTEN. SCHIEB SIE BEISEITE."),
        Line("DIE JUKEBOX WECHSELT DAFÜR DIE MUSIK."),
    ]),
    ("INVENTAR", &[
        Head("ÖFFNEN"),
        Key("LB", "I, T, TAB", "INVENTAR AUF UND ZU"),
        Key("A", "ENTER", "IN DIE HAND NEHMEN"),
        Key("STEUERKREUZ", "MAUSRAD", "SCHNELL WECHSELN"),
        Head("BENUTZEN"),
        Line("AKTION BENUTZT DEN GEGENSTAND IN DER HAND."),
        Line("MIT LEEREN HÄNDEN NIMMST DU, WAS GERADE PASST."),
        Head("JUKEBOX"),
        Line("EINE STEHT RECHTS VOM START, EINE IN DER GARAGE."),
        Line("EINE GOLDMÜNZE SCHALTET ZUM NÄCHSTEN LIED."),
    ]),
    ("FLIEGEN", &[
        Head("ENERGYDRINK"),
        Line("IN BÜSCHEN STECKT MANCHMAL EINE DOSE."),
        Line("NIMM SIE IM INVENTAR IN DIE HAND UND TRINK SIE."),
        Line("SIE REICHT FÜR 45 SEKUNDEN IN DER LUFT."),
        Head("IN DER LUFT"),
        Key("L-STICK", "WASD", "FLIEGEN"),
        Key("A HALTEN", "LEERTASTE HALTEN", "STEIGEN"),
        Key("B HALTEN", "C HALTEN", "SINKEN UND LANDEN"),
        Key("X", "F", "ABSPRINGEN"),
        Key("ZWEIMAL A", "ZWEIMAL LEERTASTE", "WIEDER ABHEBEN"),
        Head("FALLSCHIRM"),
        Line("ER ÖFFNET SICH BEIM ABSPRINGEN HOCH IN DER LUFT."),
        Line("AUCH WENN DIE FLUGZEIT DORT OBEN ENDET."),
    ]),
    ("FISCHEN UND GRILLEN", &[
        Head("TAUCHEN"),
        Key("B HALTEN", "C HALTEN", "ABTAUCHEN"),
        Key("A HALTEN", "LEERTASTE HALTEN", "AUFTAUCHEN"),
        Line("MIT DER HARPUNE IN DER HAND SCHIESST AKTION."),
        Head("ANGELN"),
        Line("IM BOOT DIE ANGEL NEHMEN UND AUSWERFEN."),
        Line("ERST AKTION DRÜCKEN, WENN EINER ANBEISST."),
        Head("GRILLEN"),
        Line("FÄLLE EINEN BAUM UND SAMMLE DREI SCHEITE."),
        Line("LEGE MIT DER FEUERSTELLE EINEN STEINKREIS."),
        Line("HOLZ AUFLEGEN, FEUER MACHEN, FISCH GRILLEN."),
        Line("DAZU BRAUCHST DU EINEN ROST ODER EINEN STOCK."),
    ]),
    ("BALLSPIELE", &[
        Head("FUSSBALL"),
        Line("LAUF GEGEN DEN BALL, ER FLIEGT RICHTUNG TOR."),
        Head("GOLF"),
        Line("AKTION HALTEN, ZIELEN, AN DER MARKE LOSLASSEN."),
        Line("BEIM ZIELEN WECHSELT DIE SPRUNGTASTE DEN SCHLÄGER."),
        Line("DIREKT EINGELOCHT GIBT ES 50 PUNKTE."),
        Head("BASKETBALL"),
        Line("AKTION NIMMT DEN BALL AUF. DANN AKTION HALTEN"),
        Line("UND AN DER MARKE LOSLASSEN."),
        Head("PUNKTE"),
        Line("TREFFER 10, AUS GROSSER ENTFERNUNG 15."),
        Line("BALLSYMBOLE ZEIGEN DEN WEG ZU TOR, LOCH UND KORB."),
    ]),
    ("WERKZEUG UND FUNDE", &[
        Head("HAMMER UND SCHLÄGER"),
        Line("HAST DU IMMER DABEI. FÜR ROTE MAUERN UND AUTOWRACKS."),
        Head("PAINTBALL-PISTOLE"),
        Line("LIEGT IN JEDER RUINE."),
        Head("SPRÜHDOSE"),
        Line("IM BODEN ODER IM GEBÜSCH. FÜR MAUERN UND FELSEN."),
        Head("SÄGE"),
        Line("STECKT IN BÜSCHEN. DAMIT ZERSÄGST DU HOLZBRÜCKEN."),
        Head("QUIETSCHEENTEN"),
        Line("IM VORBEILAUFEN SAMMELN. AM SEE SETZT AKTION SIE"),
        Line("AUFS WASSER. VOR EINER WAND WIRFST DU SIE."),
    ]),
    ("GARAGE, BOOT, SPRUNGTURM", &[
        Head("GARAGE"),
        Line("WIRF EINE ENTE GEGEN EINE MAUER ODER FELSWAND."),
        Line("DU BEKOMMST DIE FERNBEDIENUNG FÜR DAS TOR."),
        Head("BUGGY UND BOOT"),
        Key("X", "F", "EIN- UND AUSSTEIGEN"),
        Key("L-STICK", "A, D", "LENKEN"),
        Key("RT, STICK VOR", "W", "GAS"),
        Key("LT, STICK ZURÜCK", "S", "BREMSE, RÜCKWÄRTS"),
        Head("SPRUNGTURM"),
        Line("LEITER HOCH, VOM BRETT SPRINGEN."),
        Key("A IN DER LUFT", "LEERT. IN DER LUFT", "SALTO"),
        Line("BLAUE SCHILDER ZEIGEN DEN WEG."),
    ]),
    ("HÖHLE UND KONSOLE", &[
        Head("GEHEIME HÖHLE"),
        Line("IRGENDWO VERDECKEN KISTEN EIN LOCH IM FELS."),
        Line("DAHINTER WUCHERT GESTRÜPP. DA HILFT NUR EINE"),
        Line("MACHETE, DIE DU ERST FINDEN MUSST."),
        Head("SPIELMODULE"),
        Line("ZWEI GIBT ES, IM BODEN ODER IM GEBÜSCH. DANN ZEIGT"),
        Line("EIN SCHILD MIT FRAGEZEICHEN DEN WEG ZUR HÖHLE."),
        Head("AN DER KONSOLE"),
        Key("X", "F", "EINSCHALTEN"),
        Key("L-STICK, KREUZ", "WASD, PFEILE", "LAUFEN, KLETTERN, DUCKEN"),
        Key("A", "LEERTASTE", "SPRINGEN"),
        Key("B", "ESC", "AUSSCHALTEN"),
        Line("DAS ERSTE DURCHSPIELEN GIBT JE 50 PUNKTE."),
    ]),
    ("BERG UND BLUMENWIESE", &[
        Head("SESSELLIFT"),
        Line("NICHT JEDE WELT HAT EINEN SCHNEEBERG. WENN DOCH,"),
        Line("FÜHRT EIN SCHILD ZUR TALSTATION."),
        Head("SKI UND SCHLITTEN"),
        Line("STECKEN IRGENDWO IM BODEN ODER IM GEBÜSCH."),
        Key("X", "F", "ANSCHNALLEN, ABSTEIGEN"),
        Key("L-STICK", "WASD", "LENKEN"),
        Key("L-STICK ZURÜCK", "GEGENRICHTUNG", "BREMSEN"),
        Key("A", "LEERTASTE", "SPRINGEN"),
        Key("A IN DER LUFT", "LEERT. IN DER LUFT", "SALTO"),
        Head("GÄNSEBLÜMCHEN"),
        Line("IRGENDWO BLÜHT EINE DICHTE WIESE. WIRF DICH MIT"),
        Line("AKTION HINEIN, DANN BLEIBT EIN ENGEL ZURÜCK."),
    ]),
    ("FLÖTE, ZIEGE, BOGEN", &[
        Head("MESSER"),
        Line("STECKT IM BODEN ODER IM GEBÜSCH. DAMIT SCHNITZT DU"),
        Line("AM UFER AUS SCHILF EINE FLÖTE."),
        Head("FLÖTE"),
        Line("IM INVENTAR WÄHLEN, DANN MIT AKTION SPIELEN."),
        Line("ABER VORSICHT: EINE ZIEGE LIEBT DIESE MUSIK"),
        Line("UND LÄUFT DIR FORTAN ÜBERALL HINTERHER."),
        Head("SALZ"),
        Line("FINDEST DU EBENSO. GIB ES DER ZIEGE MIT AKTION,"),
        Line("DANN LÄSST SIE DICH IN RUHE."),
        Head("PFEIL UND BOGEN"),
        Line("SIND VERSTECKT. ZIELSCHEIBEN HÄNGEN AN RUINEN. AKTION"),
        Line("HALTEN, LOSLASSEN, WENN DAS KREUZ IN DER MITTE IST."),
    ]),
    ("KÜHE", &[
        Head("AUF DER WEIDE"),
        Line("MANCHMAL GRAST EINE KLEINE HERDE AUF EBENEM GRAS."),
        Head("UMKIPPEN"),
        Line("STELL DICH NEBEN DIE KUH UND SCHUBSE MIT AKTION."),
        Line("SIE SCHAUKELT. SCHUBSE WIEDER, SOBALD SIE VON DIR"),
        Line("WEGSCHWINGT, DANN SCHAUKELT SIE SICH AUF."),
        Line("DREIMAL IM FALSCHEN MOMENT, UND SIE GEHT."),
        Head("REITEN"),
        Line("DER RÜCKEN IST ZU HOCH. SCHIEB EINE KISTE HERAN,"),
        Line("SPRING HINAUF UND VON DORT AUF DIE KUH."),
        Key("L-STICK", "WASD", "REITEN"),
        Key("L-STICK LEICHT", "SHIFT", "IM SCHRITT"),
        Key("A ODER X", "LEERTASTE ODER F", "ABSTEIGEN"),
    ]),
    ("NACHT UND FEUERWERK", &[
        Head("TAG UND NACHT"),
        Line("IM SETUP WÄHLST DU TAG, NACHT ODER AUTOMATISCH."),
        Line("AUTOMATISCH RICHTET SICH NACH DER ECHTEN UHRZEIT."),
        Key("START, DANN X", "O, F2", "SETUP ÖFFNEN"),
        Head("FEUERWERK"),
        Line("NACHTS FINDEST DU BEIM GRABEN FEUERWERK UND"),
        Line("ZÜNDHÖLZER. HAST DU BEIDES, ZÜNDET AKTION ES AN."),
        Line("SCHAU DANN IN DEN HIMMEL!"),
        Head("TIPP"),
        Line("NIMM DAS FEUERWERK DAFÜR IM INVENTAR IN DIE HAND."),
    ]),
];

pub const COUNT: usize = PAGES.len();

/// Platz für die Tastenspalte in Zeichen.
const KEYS: i32 = 20;

const TOP: i32 = 15;

/// Etwas Luft vor jeder Überschrift.
fn gap(k: usize, r: &Row, s: i32) -> i32 {
    if k > 0 && matches!(r, Head(_)) { 3 * s / 2 } else { 0 }
}

/// Zeichnet Seite `n` (0 bis `COUNT` - 1) über das ganze Bild.
pub fn draw(c: &mut Canvas, n: usize, pad: bool) {
    const WHITE: Rgb = [255, 252, 240];
    const GOLD: Rgb = [255, 226, 96];
    const BLUE: Rgb = [134, 214, 236];
    c.clear();
    c.shade(226);
    let (title, rows) = PAGES[n % COUNT];
    // In kleinen Fenstern rückt alles auf halbe Größe zusammen
    let s = if c.w >= 460 && c.h >= 250 { 2 } else { 1 };
    let left = if s == 2 { (c.w - 440) / 2 } else { ((c.w - 220) / 2).max(4) };
    c.text_center(5 * s, s + 1, title, GOLD);
    let mut y = TOP * s;
    for (k, r) in rows.iter().enumerate() {
        y += gap(k, r, s);
        match r {
            Key(p, k, what) => {
                c.text(left, y, s, if pad { p } else { k }, BLUE);
                c.text(left + KEYS * 4 * s, y, s, what, WHITE);
            }
            Head(t) => c.text(left, y, s, t, BLUE),
            Line(t) => c.text(left, y, s, t, WHITE),
        }
        y += 7 * s + matches!(r, Line(_)) as i32;
    }
    let foot = if pad { "LB, RB: BLÄTTERN   B: ZURÜCK" } else { "PFEILE: BLÄTTERN   H: ZURÜCK" };
    c.text(left, c.h - 9 * s, s, foot, GOLD);
    let page = format!("{}/{COUNT}", n % COUNT + 1);
    c.text(left + (55 - page.len() as i32) * 4 * s, c.h - 9 * s, s, &page, GOLD);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::glyph;

    /// Alles passt in die Zeile, jedes Zeichen gibt es in der Schrift, nichts läuft in die Fußzeile.
    #[test]
    fn pages_fit_and_are_readable() {
        for (title, rows) in PAGES {
            let mut texts = vec![(*title, 36)];
            for r in *rows {
                match r {
                    Key(p, k, what) => texts.extend([(*p, KEYS - 1), (*k, KEYS - 1), (*what, 55 - KEYS)]),
                    Head(t) | Line(t) => texts.push((*t, 55)),
                }
            }
            for (t, max) in texts {
                assert!(t.chars().count() as i32 <= max, "zu lang: {t}");
                for ch in t.chars().filter(|c| *c != ' ') {
                    assert!(glyph(ch) != 0, "{ch} fehlt in der Schrift: {t}");
                }
            }
            let high: i32 = rows.iter().enumerate().map(|(k, r)| gap(k, r, 2) + 14 + matches!(r, Line(_)) as i32).sum();
            assert!(TOP * 2 + high <= 250 - 18, "{title} ist zu hoch");
        }
        for (w, h) in [(480, 270), (460, 250), (270, 203), (900, 300)] {
            let mut c = Canvas::new(w, h);
            (0..COUNT).for_each(|n| { draw(&mut c, n, true); draw(&mut c, n, false); });
        }
    }
}
