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
    ("KINDERZIMMER", &[
        Head("ANFANG"),
        Line("DAS SPIEL BEGINNT IN EINEM TRISTEN ZIMMER."),
        Line("AUF DEM SCHREIBTISCH LIEGT EIN ZETTEL MIT RÄTSEL."),
        Key("X", "F, LINKE MAUST.", "BENUTZEN, ÖFFNEN"),
        Key("STEUERKREUZ", "MAUSRAD", "ANDERES DING DANEBEN"),
        Head("HINAUS"),
        Line("SCHREIB DIE LÖSUNG AUF, DANN ÖFFNET SICH ETWAS."),
        Head("ZURÜCK"),
        Line("SPRÜH EIN GROSSES X AN EINE WAND."),
        Head("JUNGE ODER MÄDCHEN"),
        Line("MAL DICH MIT DEM STIFT NEU, ODER WÄHL IM SETUP."),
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
    ("PARKOUR", &[
        Head("IM VOLLEN LAUF"),
        Line("RENN LOS, SPRING UND DRÜCK IN DER LUFT EINE TASTE."),
        Key("A", "LEERTASTE", "SALTO VORWÄRTS"),
        Key("X", "F", "SALTO RÜCKWÄRTS"),
        Key("Y", "G", "SALTO SEITWÄRTS"),
        Key("B", "C, STRG", "HALTEN: BEINE AUSEINANDER"),
        Head("ABROLLEN"),
        Line("AUS GROSSER HÖHE ROLLST DU DICH VON SELBST AB."),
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
        Head("WALKMAN"),
        Line("STECKT IN KISTEN, IM BODEN ODER IM GEBÜSCH."),
        Line("NIMM IHN IN DIE HAND: AKTION WECHSELT DAS LIED."),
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
        Head("MINIGOLF"),
        Line("FÜNF BAHNEN LIEGEN IN DER WELT VERTEILT."),
        Line("AKTION HALTEN, ZIELEN, AN DER MARKE LOSLASSEN."),
        Line("BEIM ZIELEN WECHSELT DIE SPRUNGTASTE DEN SCHLÄGER."),
        Line("WENIG SCHLÄGE GEBEN MEHR PUNKTE."),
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
        Line("DEN WEG ZEIGEN SCHILDER, WENN SIE IM SETUP AN SIND."),
    ]),
    ("HÖHLE UND KONSOLE", &[
        Head("GEHEIME HÖHLE"),
        Line("IRGENDWO VERDECKEN KISTEN EIN LOCH IM FELS."),
        Line("DAHINTER WUCHERT GESTRÜPP. DA HILFT NUR EINE"),
        Line("MACHETE, DIE DU ERST FINDEN MUSST."),
        Head("SPIELMODULE"),
        Line("ZWEI GIBT ES, IM BODEN ODER IM GEBÜSCH. SIND DIE"),
        Line("SCHILDER AN, FÜHRT EINS MIT FRAGEZEICHEN ZUR HÖHLE."),
        Head("AN DER KONSOLE"),
        Key("X", "F", "EINSCHALTEN"),
        Key("L-STICK, KREUZ", "WASD, PFEILE", "LAUFEN, KLETTERN, DUCKEN"),
        Key("A", "LEERTASTE", "SPRINGEN"),
        Key("B", "ESC", "AUSSCHALTEN"),
        Line("DAS ERSTE DURCHSPIELEN GIBT JE 50 PUNKTE."),
    ]),
    ("BERG UND BLUMENWIESE", &[
        Head("SESSELLIFT"),
        Line("NICHT JEDE WELT HAT EINEN. SCHILDER: IM SETUP."),
        Head("SKI UND SCHLITTEN"),
        Line("STECKEN IM BODEN, IM GEBÜSCH ODER IN KISTEN."),
        Key("X", "F", "ANSCHNALLEN, ABSTEIGEN"),
        Key("L-STICK", "WASD", "LENKEN"),
        Key("L-STICK ZURÜCK", "GEGENRICHTUNG", "BREMSEN"),
        Key("A", "LEERTASTE", "SPRINGEN"),
        Key("A IN DER LUFT", "LEERT. IN DER LUFT", "SALTO"),
        Line("FAHR ZWISCHEN DEN FÄHNCHEN DURCH: JEDES TOR ZÄHLT."),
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
    ("KÜHE MELKEN", &[
        Head("EIMER UND SCHEMEL"),
        Line("BEIDE STECKEN EINZELN IN KISTEN, BÜSCHEN ODER IM BODEN."),
        Head("MELKEN"),
        Line("NIMM EIMER ODER SCHEMEL IN DIE HAND, STELL DICH"),
        Line("NEBEN DIE KUH UND DRÜCK AKTION."),
        Line("DANACH BRAUCHT SIE EINE PAUSE. ERSCHRICK SIE NICHT!"),
    ]),
    ("HÜHNER UND EIER", &[
        Head("NESTER"),
        Line("NICHT WEIT VOM START LEBEN HÜHNER. IN DEN NESTERN"),
        Line("LIEGEN EIER, MANCHE HENNE FÜHRT SCHON KÜKEN."),
        Line("AKTION STIEHLT EIN EI. DANN KOMMT DIE HENNE!"),
        Head("WERFEN"),
        Line("EIER IN DIE HAND NEHMEN, AKTION WIRFT."),
        Head("KOCHEN"),
        Line("AKTION AM LAGERFEUER HÄNGT EINEN KESSEL DARÜBER."),
        Line("SIND SIE GAR, ISST DU SIE DORT. MIT SALZ"),
        Line("SCHMECKEN SIE BESSER. ES LIEGT IN VERSTECKEN."),
    ]),
    ("WILDE TIERE", &[
        Head("KANINCHEN UND REHE"),
        Line("RENNEN VERSCHEUCHT SIE. WER LANGSAM GEHT, KOMMT"),
        Line("GANZ NAH HERAN UND BEKOMMT PUNKTE."),
        Head("KROKODIL UND HAI"),
        Line("KROKODILE LEBEN IM SÜSSWASSER, HAIE IM MEER."),
        Line("KOMMT EINES, DANN SCHNELL ANS UFER,"),
        Line("ODER WIRF IHM EIN EI ZU, DANN IST ES SATT."),
        Head("KESCHERN"),
        Line("FISCHFUTTER AUFS WASSER STREUEN, WARTEN UND MIT"),
        Line("DEM KESCHER ZUGREIFEN. BEIDES MUSST DU FINDEN."),
    ]),
    ("KLEINE TIERE", &[
        Head("IM WASSER"),
        Line("KRABBEN UND FLUSSKREBSE LEBEN IM FLACHEN."),
        Head("AUF SEEROSEN"),
        Line("DORT QUAKEN FRÖSCHE. KOMMST DU ZU NAHE, SPRINGEN"),
        Line("SIE INS WASSER."),
        Head("IN DER LUFT"),
        Line("BIENEN UND HUMMELN BESUCHEN BLUMEN, LIBELLEN JAGEN"),
        Line("AM SEE NACH MÜCKEN."),
    ]),
    ("URWALD", &[
        Head("WEIT DRAUSSEN"),
        Line("DORT STEHEN URALTE EICHEN UND MAMMUTBÄUME. FOLGE"),
        Line("DEM BACH BERGAB BIS ZUM SEE MIT DER HÜTTE."),
        Head("BEWOHNER"),
        Line("FÜCHSE, DACHSE, IGEL, EULEN UND SCHNECKEN. WER"),
        Line("LANGSAM GEHT, DARF GANZ NAH HERAN. IM LAUB"),
        Line("KRABBELN TAUSENDFÜSSLER UND ASSELN."),
    ]),
    ("AMEISENHAUFEN", &[
        Head("AMEISENSTRASSE"),
        Line("SIE FÜHRT VOM HAUFEN BIS AUF EINEN OBSTBAUM."),
        Head("VIOLETTER PILZ"),
        Line("WER IHN ISST, IST EINE MINUTE LANG WINZIG UND PASST"),
        Line("DURCH DAS LOCH AM FUSS DES HAUFENS."),
        Head("IM BAU"),
        Line("DIE KÖNIGIN HAT HUNGER. IN DER VORRATSKAMMER LIEGEN"),
        Line("KRÜMEL."),
    ]),
    ("GEHEIMES BÜRO", &[
        Head("WO?"),
        Line("FORMULARE IM GRAS, DICHTE BÜSCHE, EIN GULLYDECKEL:"),
        Line("DARUNTER ARBEITEN ERWACHSENE IN IHREN KABINEN."),
        Head("STREICHE"),
        Line("ZETTEL VERTEILEN, ORDNERBERGE UMSTOSSEN, STECKER"),
        Line("ZIEHEN, SCHREIBTISCHE VERWÜSTEN: ALLES MIT AKTION."),
        Head("VERFOLGT"),
        Line("GIB DEM ERWACHSENEN EIN ROHES EI, DANN GEHT ER"),
        Line("WIEDER ARBEITEN. SONST LAUF, ODER DU FLIEGST RAUS."),
    ]),
    ("ZWILLE UND OBST", &[
        Head("ZWILLE BAUEN"),
        Line("FÄLLE BÄUME UND DURCHSUCHE SIE MIT AKTION, BIS DU"),
        Line("EINE ASTGABEL HAST. EIN GUMMIBAND STECKT IM BODEN"),
        Line("ODER IM GEBÜSCH. HAST DU BEIDES, BAUT AKTION SIE."),
        Head("DOSENTURM"),
        Line("EINER STEHT NICHT WEIT VOM START. AKTION HALTEN,"),
        Line("ZIELEN UND LOSLASSEN. ER STELLT SICH WIEDER AUF."),
        Head("OBSTBÄUME"),
        Line("ÄPFEL, BIRNEN UND PFLAUMEN HÄNGEN HOCH. FINDE IM"),
        Line("BODEN ODER IM GEBÜSCH EINEN OBSTPFLÜCKER."),
        Line("OBST KANNST DU AUS DEM INVENTAR ESSEN."),
    ]),
    ("KIRSCHKERNE SPUCKEN", &[
        Head("KIRSCHBAUM"),
        Line("EINER STEHT NICHT WEIT VOM START. SPRING HOCH UND"),
        Line("GREIF IN DER LUFT MIT AKTION NACH DEN KIRSCHEN."),
        Line("DIE KERNE HEBST DU AUF. KIRSCHEN WACHSEN NACH."),
        Head("SCHÜSSEL"),
        Line("SIE IST IN KISTEN, BÜSCHEN ODER IM BODEN VERSTECKT."),
        Line("NIMM SIE AM UFER IN DIE HAND, AKTION SETZT SIE AUF"),
        Line("DEN SEE. ZUM MITNEHMEN SCHWIMMST DU HIN."),
        Head("SPUCKEN"),
        Line("KERNE IN DIE HAND, AKTION HALTEN UND AN DER MARKE"),
        Line("LOSLASSEN. ZEHN KERNE MACHEN DIE SCHÜSSEL VOLL."),
    ]),
    ("STÖPSEL, SEIL UND MUMIE", &[
        Head("SEEN MIT STÖPSEL"),
        Line("IN MANCHEN SEEN STECKT EIN STÖPSEL. TAUCH ZUM GRUND"),
        Line("UND ZIEH IHN: DER SEE LÄUFT LANGSAM LEER."),
        Head("ABSEILEN"),
        Line("DAS KLETTERSEIL IST IRGENDWO VERSTECKT. AM STUMPF"),
        Line("ÜBER EINER SCHLUCHT GEHT ES DAMIT DIE WAND HINAB."),
        Line("SPRINGEN STÖSST DICH VON DER WAND AB. AUF HALBEM"),
        Line("WEG LIEGT EINE HÖHLE VOLLER EDELSTEINE."),
        Head("SARKOPHAG"),
        Line("IN EINER DER HÖHLEN SCHLÄFT EINE MUMIE. LÄUFT SIE"),
        Line("DIR NACH, ZIEH AN IHRER BANDAGE."),
    ]),
    ("TORE, SURFEN UND BULLE", &[
        Head("TORE AUF DEM SEE"),
        Line("FAHR MIT DEM BOOT DURCH DAS TOR MIT DEM PFEIL. IST"),
        Line("DAS LETZTE GESCHAFFT, KOMMT EIN NEUER KURS. MANCHE"),
        Line("SEEN VERBINDET EIN TUNNEL DURCH DEN BERG."),
        Head("SURFBECKEN"),
        Line("BLEIB AUF DER WELLE, SO LANGE DU KANNST. WEICH"),
        Line("BOJEN AUS, ÜBER KISTEN UND STÄMME SPRINGST DU."),
        Line("SPRINGEN UND SCHARF LENKEN MACHT EINE DREHUNG."),
        Head("BULLENREITEN"),
        Line("STEUERE GEGEN, DAMIT DER PUNKT IN DER MITTE BLEIBT."),
        Line("SPRINGEN HALTEN KLAMMERT DICH KURZ FEST."),
    ]),
    ("SCHLAMM UND KUHFLADEN", &[
        Head("SCHLAMMLOCH"),
        Line("AM RAND NIMMT AKTION SCHLAMM AUF. IN DER HAND"),
        Line("WIRFST DU IHN MIT AKTION."),
        Line("IN DER MITTE WÄLZT DU DICH MIT LEEREN HÄNDEN."),
        Line("IM WASSER WIRST DU WIEDER SAUBER."),
        Head("KUHFLADEN"),
        Line("KÜHE LASSEN MANCHMAL EINEN FALLEN. MIT BÖLLER UND"),
        Line("ZÜNDHÖLZERN SPRENGST DU IHN. DANN SCHNELL WEG!"),
        Head("BÖLLER UND ZÜNDHÖLZER"),
        Line("BÖLLER STECKEN IM BODEN ODER IM GEBÜSCH. HAST DU"),
        Line("EINEN, FINDEST DU IM GEBÜSCH AUCH ZÜNDHÖLZER."),
    ]),
    ("TAGS SPRÜHEN", &[
        Head("SPRÜHDOSE"),
        Line("SIE STECKT IM BODEN. NIMM SIE IN DIE HAND UND"),
        Line("STELL DICH VOR MAUER, FELS, WRACK ODER KISTE."),
        Head("FREIHÄNDIG"),
        Key("X", "F", "ANFANGEN, HALTEN: SPRÜHEN"),
        Key("L-STICK", "WASD", "ZIELEN"),
        Key("STEUERKREUZ", "MAUSRAD", "FARBE WÄHLEN"),
        Key("RT", "R", "FERTIGES MOTIV"),
        Key("A", "LEERTASTE", "FERTIG"),
    ]),
    ("WURFBUDE UND U-BOOT", &[
        Head("TORTENWERFEN"),
        Line("AM TRESEN DER BUDE AKTION HALTEN, MIT DER BEWEGUNG"),
        Line("VORHALTEN UND AN DER MARKE LOSLASSEN. ZEHN WÜRFE"),
        Line("SIND EINE RUNDE, TORTEN ZÄHLEN DOPPELT."),
        Head("SCHALTER IM SEE"),
        Line("AM SEEGRUND BLINKT EIN ROTER SCHALTER. ER ÖFFNET"),
        Line("EINE LUKE. TAUCH HINEIN, DARUNTER LIEGT EIN U-BOOT."),
        Key("L-STICK", "WASD", "LENKEN UND FAHREN"),
        Line("SPRINGEN TAUCHT AUF, TAUCHEN SINKT, AKTION STEIGT"),
        Line("AUS. ÜBER DER LUKE PARKT AKTION DAS BOOT EIN."),
    ]),
    ("TIEFSEE UND LEUCHTHÖHLE", &[
        Head("TIEFE BECKEN"),
        Line("MANCHE SEEN FALLEN STEIL AB. TAUCH ODER NIMM DAS"),
        Line("U-BOOT: UNTEN LEBEN SECHS ARTEN ZUM ENTDECKEN."),
        Line("KOMM DEM RIESENKRAKEN NICHT ZU NAHE."),
        Head("LEUCHTHÖHLE"),
        Line("EIN FELSENTOR MIT LEUCHTENDEN KORALLEN AM SEEGRUND."),
        Line("SPRINGEN STEIGT, TAUCHEN SINKT. BEIDE ENDEN FÜHREN"),
        Line("IN DEN SEE ZURÜCK."),
    ]),
    ("SALZ UND SÜSSWASSER", &[
        Head("IM MEER"),
        Line("DORT WACHSEN KORALLEN UND ANEMONEN. ES GIBT"),
        Line("HAIE, QUALLEN UND KRAKEN, AM STRAND MUSCHELN."),
        Head("IM SÜSSWASSER"),
        Line("AN SEEN MIT SCHILF LEBEN FRÖSCHE UND KROKODILE."),
        Line("DARIN SCHWIMMEN KARPFEN, ROTFEDERN UND FORELLEN."),
        Head("VERSUNKENES DORF"),
        Line("AUS EINEM SEE RAGT EINE KIRCHTURMSPITZE."),
        Line("TAUCH HINAB: DIE HÄUSER STEHEN OFFEN, UND IN"),
        Line("DEN TRUHEN LIEGEN NOCH ALTE MÜNZEN."),
    ]),
    ("AUF DEM MOND", &[
        Head("DER WEG"),
        Line("AN EINEM BERGHANG HÄNGEN RANKEN VOR EINEM SPALT."),
        Line("TIEF IM FELS STEHST DU PLÖTZLICH AUF DEM MOND."),
        Line("DORT SPRINGST DU HOCH UND FÄLLST GANZ LANGSAM."),
        Head("FLAGGE"),
        Line("SIE STECKT AUF EINER KUPPE. HISSE SIE AUF DEM MOND."),
        Head("ZURÜCK"),
        Line("NUR DAS PORTAL IN DER MONDHÖHLE FÜHRT ZUR ERDE,"),
        Line("MITTEN IN DIE VERSCHLOSSENE WALDHÜTTE."),
    ]),
    ("SCHIESSBUDE", &[
        Head("PATRONEN"),
        Line("OHNE SIE WIRD NICHT GESCHOSSEN. SIE SIND GUT"),
        Line("VERSTECKT, UND WER SIE WILL, MUSS KLUG SEIN."),
        Head("SCHIESSEN"),
        Line("LINKS AM TRESEN FLIEGEN TONTAUBEN, RECHTS ZIEHEN"),
        Line("BLECHTIERE VORBEI. BEWEGEN ZIELT, AKTION SCHIESST,"),
        Line("SPRINGEN HÖRT AUF. WER ALLES TRIFFT, BEKOMMT"),
        Line("PATRONEN ZURÜCK."),
    ]),
    ("KLETTERWALD", &[
        Head("BAUMHAUS"),
        Line("DIE LEITER FÜHRT HINAUF. AM GELÄNDER WIRFST DU"),
        Line("WASSERBOMBEN AUF DIE ZIELSCHEIBE. LÄNGER HALTEN"),
        Line("WIRFT WEITER."),
        Head("BAUMWIPFELPFAD"),
        Line("VOM BAUMHAUS NACH RECHTS BIS ZUM AUSGUCK."),
        Head("HOCHSEILGARTEN"),
        Line("NACH LINKS: WACKELBRÜCKE, DRAHTSEIL, BALKEN."),
        Line("AUF DEM SEIL STEUERST DU SEITLICH DAGEGEN."),
        Line("BALKEN: LAUF LOS, DU HÜPFST SELBST. EIN SEIL SICHERT."),
        Line("AM ENDE BRINGT DICH DIE SEILRUTSCHE HINUNTER."),
    ]),
    ("KISTEN UND TIERE", &[
        Head("KISTEN ZERSCHLAGEN"),
        Line("ZWEI SCHLÄGE MIT HAMMER ODER SCHLÄGER. ES STECKT"),
        Line("IMMER ETWAS DARIN: EINE MÜNZE ODER EIN GERÄT."),
        Head("NÜSSE"),
        Line("LEG SIE AN EINEN BAUM UND GEH EIN STÜCK WEG."),
        Line("VÖGEL UND EICHHÖRNCHEN KOMMEN. RENNEN VERSCHEUCHT SIE."),
        Head("SKULPTUREN"),
        Line("MIT DEM MEISSEL VOR EINEM FELSEN AKTION HALTEN."),
        Line("DAS MOTIV WECHSELST DU BEI DEN ERSTEN SCHLÄGEN."),
    ]),
    ("SANDBURGEN", &[
        Head("BAUEN"),
        Line("AUF DEM SAND AM UFER AKTION HALTEN, BIS DIE FAHNE"),
        Line("WEHT. AM ANFANG KANNST DU DIE FORM WECHSELN:"),
        Line("BURG, TURM ODER SCHILDKRÖTE."),
        Head("ZERTRETEN"),
        Line("DRAUFSPRINGEN ODER MIT DEM BUGGY DRÜBERFAHREN."),
    ]),
    ("FREIZEITPARK", &[
        Head("TRAMPOLIN"),
        Line("SPRUNGTASTE HALTEN: ES GEHT IMMER HÖHER. OBEN"),
        Line("KURZ TIPPEN MACHT EINEN SALTO."),
        Key("X, Y, B", "F, G, C", "ANDERE KUNSTSTÜCKE"),
        Head("TORWAND"),
        Line("AM BALL AKTION HALTEN, MIT DEM STICK ZIELEN,"),
        Line("LOSLASSEN. DREI LÖCHER, OBEN GIBT ES AM MEISTEN."),
        Head("WASSERRUTSCHE"),
        Line("SIE BEGINNT OBEN AUF DEM SPRUNGTURM."),
        Head("BUNGEE"),
        Line("MIT DEM GUMMISEIL MITTEN AUF EINER BRÜCKE."),
        Line("AKTION ZIEHT DICH WIEDER HOCH."),
    ]),
    ("EIS", &[
        Head("SEE ZUFRIEREN"),
        Line("EISZAPFEN STECKEN IN KISTEN, BÜSCHEN UND IM BODEN."),
        Line("WIRF EINEN VOM UFER AUS INS WASSER."),
        Head("SCHLITTSCHUHLAUFEN"),
        Line("LAUF EINFACH AUFS EIS. BREMSEN BRAUCHT PLATZ."),
        Head("EISANGELN"),
        Line("DREI HAMMERSCHLÄGE MACHEN EIN LOCH INS EIS."),
        Line("NIMM DIE ANGEL IN DIE HAND UND WIRF SIE HINEIN."),
        Line("DRÜCK AKTION, SOBALD EINER ANBEISST."),
    ]),
    ("FLIEGEN", &[
        Head("VOGELTURM"),
        Line("LAUF DIE WENDELTREPPE HINAUF UND TRITT OBEN AUF"),
        Line("DEN KREIS: DU WIRST ZUM VOGEL."),
        Head("RINGE"),
        Line("DER ROTE IST DER NÄCHSTE. JEDER RING ZÄHLT MEHR"),
        Line("UND SCHENKT DIR ZEIT."),
        Head("ABSPRINGEN"),
        Line("AKTION BEENDET DEN FLUG AM FALLSCHIRM."),
    ]),
    ("BOHNENRANKE UND TEPPICH", &[
        Head("ZAUBERBOHNEN"),
        Line("SIE STECKEN NUR IN KISTEN UND BÜSCHEN. NIMM SIE IN"),
        Line("DIE HAND UND PFLANZ SIE AUF FREIEM BODEN EIN."),
        Head("GIESSEN"),
        Line("DIE GIESSKANNE MUSST DU ERST FINDEN."),
        Head("FLIEGENDER TEPPICH"),
        Line("KLETTERE DIE RANKE HINAUF UND SETZ DICH DARAUF."),
        Line("ER FLIEGT, SO LANGE DU WILLST. RINGE GEBEN PUNKTE."),
        Line("WER ABSPRINGT, FINDET IHN WIEDER OBEN."),
        Head("SOFTEIS"),
        Line("DER AUTOMAT NIMMT EINE GOLDMÜNZE."),
    ]),
    ("RAFTING", &[
        Head("SCHLAUCHBOOT"),
        Line("ES LIEGT AM UFER, WO DER FLUSS BEGINNT."),
        Line("STEIG EIN, DIE STRÖMUNG NIMMT DICH MIT."),
        Head("STEUERN"),
        Line("MIT DEM STICK AN DEN FELSEN VORBEI UND DIE"),
        Line("MÜNZEN EINSAMMELN. OHNE KRATZER ZÄHLT DOPPELT."),
        Line("SPRINGEN BRICHT DIE FAHRT AB."),
        Head("STROMSCHNELLEN UND KURVEN"),
        Line("IM SCHAUM FÜHRT DER WEG ZWISCHEN DEN FELSEN DURCH."),
        Line("IN SCHARFEN KURVEN DRÜCKT ES DICH NACH AUSSEN:"),
        Line("LENK RECHTZEITIG DAGEGEN."),
    ]),
    ("TAUCHHÖHLE", &[
        Head("EINGANG"),
        Line("AM GRUND DES SEES MIT DEM SPRUNGTURM. FOLGE DEN"),
        Line("LUFTBLASEN UND TAUCH HINUNTER."),
        Head("GROTTE"),
        Line("AM ENDE DES GANGS WARTEN EINE TRUHE UND EINE LORE."),
        Head("MINENACHTERBAHN"),
        Line("EINSTEIGEN UND FESTHALTEN. SIE FÄHRT DURCH EINEN"),
        Line("LOOPING BIS ANS LICHT."),
    ]),
    ("ZWERGENMINE UND WASSERFALL", &[
        Head("STOLLENBAHN"),
        Line("AM MINENTOR IN DIE LORE STEIGEN. MANCHMAL FEHLT"),
        Line("DER BODEN UNTER DEN SCHIENEN."),
        Head("ZWERGE"),
        Line("SIE HACKEN IN DEN NISCHEN NACH GOLD UND STEINEN."),
        Head("WASSERFALL"),
        Line("GEH HINDURCH: MANCHMAL LIEGT DAHINTER EINE HÖHLE."),
        Head("TROPFSTEINLABYRINTH"),
        Line("VIELE GÄNGE ENDEN IM FELS, NUR WENIGE IM FREIEN."),
        Line("IM TÜMPEL WOHNEN OLME, IRGENDWO STEHT EINE TRUHE."),
    ]),
    ("PILZE", &[
        Head("ESSEN"),
        Line("STELL DICH DAVOR UND DRÜCK AKTION. DIE WIRKUNG"),
        Line("HÄLT 15 SEKUNDEN, DANACH WÄCHST ER NACH."),
        Head("GELBGRÜN"),
        Line("45 SEKUNDEN LANG DRACHE. AKTION HALTEN: FEUER."),
        Line("SPRINGEN HALTEN: FLIEGEN. TAUCHEN: LANDEN."),
        Line("DOSEN, KUHFLADEN UND LAGERFEUER MERKEN DAS."),
        Head("BRAUNGRÜN"),
        Line("DU BEKOMMST EINE LANGE NASE."),
        Head("FLIEGENPILZ"),
        Line("DU MACHST GROSSE AUGEN UND SITZT STAUNEND IM GRAS."),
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
        for (l, (title, rows)) in crate::lang::Lang::ALL.into_iter().flat_map(|l| PAGES.iter().map(move |p| (l, p))) {
            crate::lang::set(l);
            let mut texts = vec![(*title, 36)];
            for r in *rows {
                match r {
                    Key(p, k, what) => texts.extend([(*p, KEYS - 1), (*k, KEYS - 1), (*what, 55 - KEYS)]),
                    Head(t) | Line(t) => texts.push((*t, 55)),
                }
            }
            for (t, max) in texts {
                let t = crate::lang::tr(t);
                assert!(t.chars().count() as i32 <= max, "{l:?} zu lang: {t}");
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
