//! Alles, was die Figur mit den Händen tut. Ballspiele: Fußball ins Tor, Golfball ins Loch, Basketball in den Korb.

use crate::drive::Ride;
use crate::fishing::{BURN, Camp, Job, LOGS, RING, Rack};
use crate::inventory::Tool;
use crate::music::TITLES;
use crate::fungus::Magic;
use crate::paint::{COLORS, Contact, On, SPLATS, TAGS, TINTS};
use crate::player::{Board, Gesture, Input, Player, State};
use crate::relics::WRECK_HITS;
use crate::things::{Ball, Coin, Duck, G, Kind, Things, bounce, flat};
use crate::world::{PropId, PropKind, STEEP, Site, WATER, World, hash, smooth, unit};
use macroquad::math::{Quat, Vec2, Vec3, vec2, vec3};

pub const GOAL_HALF: f32 = 2.2;
pub const GOAL_HIGH: f32 = 2.2;
pub const GOAL_DEEP: f32 = 1.4;
pub const RING_R: f32 = 0.36;
pub const RING_H: f32 = 2.9;
pub const BOARD: Vec3 = vec3(0.8, 0.55, 0.42); // halbe Breite, halbe Höhe, Abstand hinter der Ringmitte
/// Bremsung des rollenden Golfballs.
pub const ROLL: f32 = 1.6;
const PUTT: (f32, f32) = (0.8, 8.5);
const THROW: (f32, f32) = (4.5, 13.5);
/// Weiter Abschlag: Tempo und Winkel, trägt bis knapp 100 m.
const DRIVE: (f32, f32) = (12.0, 40.0);
const LOFT: f32 = 0.70;
/// Näher am Loch wird geputtet.
const GREEN: f32 = 13.0;
const ANGLE: f32 = 1.0; // Abwurfwinkel
const RELEASE: f32 = 1.9;
/// So nah am idealen Druck zählt der Schlag als perfekt.
const FORGIVE: f32 = 0.07;

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Act {
    #[default]
    None,
    /// Ausholen am Golfball `id`: Putt oder weiter Abschlag.
    Putt { id: u32, t: f32, drive: bool },
    /// Trägt Basketball `id`; `t` > 0 beim Zielen.
    Carry { id: u32, t: f32 },
    /// Axthieb gegen einen Baum.
    Chop { tree: PropId, t: f32 },
    /// Bückt sich nach einer Blume.
    Pick { flower: PropId, at: Vec3, t: f32 },
    /// Spatenstich.
    Dig { at: Vec3, t: f32 },
    /// Schlag auf eine Mauer oder ein Wrack.
    Smash { on: On, club: Club, t: f32 },
    /// Sägezug an einer Brücke.
    Saw { bridge: usize, t: f32 },
    /// Sprüht freihändig: Fläche, Mitte und Normale, Fadenkreuz (seitlich, hoch), Taste schon losgelassen.
    Spray { on: On, mid: Vec3, n: Vec2, aim: Vec2, free: bool, t: f32 },
    /// Holt mit einer Wasserbombe aus.
    Bomb { t: f32 },
    /// Isst einen Pilz.
    Nibble { at: Vec3, t: f32 },
    /// Wühlt in einem Busch.
    Search { bush: PropId, at: Vec3, t: f32 },
    /// Wirft eine Ente gegen eine Wand.
    Fling { at: Vec3, t: f32 },
    /// Drückt die Fernbedienung.
    Click { t: f32 },
    /// Zündet ein Feuerwerk an.
    Light { at: Vec3, t: f32 },
    /// Wirft eine Münze in die Jukebox.
    Coin { at: Vec3, t: f32 },
    /// Trinkt einen Energydrink.
    Drink { t: f32 },
    /// Hackt sich durchs Gestrüpp.
    Hack { t: f32 },
    /// Spannt den Bogen und zielt.
    Aim { t: f32 },
    /// Greift in ein Versteck.
    Take { at: Vec3, t: f32 },
    /// Schneidet Schilf und schnitzt eine Flöte daraus.
    Carve { reed: PropId, at: Vec3, t: f32 },
    /// Spielt auf der Flöte.
    Flute { t: f32 },
    Walkman { t: f32 },
    /// Hält der Ziege Salz hin.
    Feed { t: f32 },
    /// Nimmt am Rand des Schlammlochs eine Handvoll.
    Scoop { at: Vec3, t: f32 },
    /// Wälzt sich im Schlamm.
    Wallow { mid: Vec3, t: f32 },
    /// Wirft einen Schlammball.
    Muck { t: f32 },
    /// Holt mit der Stange Obst vom Baum.
    Harvest { tree: PropId, at: Vec3, t: f32 },
    /// Isst Obst.
    Snack { t: f32 },
    /// Durchsucht einen gefällten Baum.
    Comb { at: Vec3, t: f32 },
    /// Baut aus Astgabel und Gummiband eine Zwille.
    Craft { t: f32 },
    /// Spannt die Zwille und zielt.
    Sling { t: f32 },
    /// Steckt einen Böller in den Kuhfladen und zündet ihn an.
    Fuse { at: Vec3, t: f32 },
    /// Macht einen Engel in die Gänseblümchen.
    Angel { t: f32 },
    /// Harpunenschuss auf einen Fisch oder ins Leere.
    Spear { t: f32, fish: Option<u32>, aim: Vec3 },
    /// Angelt; bei `bite` beißt einer an.
    Angle { t: f32, bite: f32, at: Vec3 },
    Reel { t: f32, at: Vec3 },
    /// Arbeitet an einer Feuerstelle.
    Camp { job: Job, camp: usize, t: f32 },
    /// Alles aus `fun`.
    Fun { fun: crate::fun::Fun, t: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Club {
    Hammer,
    Bat,
}

/// Geräusche eines Schritts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Noise {
    /// Sanftes Platschen: ins Wasser waten, beim Schwimmen springen.
    Plosh,
    /// Rauschen am Wasserfall
    Rush,
    Squeak,
    /// Hohes Fiepen der Fledermäuse
    Chirp,
    Clang,
    Crack,
    Crash,
    Pop,
    Splat,
    Hiss,
    Saw,
    Rustle,
    Found,
    Door,
    Splash,
    Fizz,
    Whistle,
    Bang,
    Coin,
    Flute,
    Bleat,
    Moo,
    Cluck,
    /// Quaken der Frösche
    Croak,
    /// Muhen von weiter weg
    FarMoo,
    /// Langsames Quietschen der Schranktür
    Creak,
}

/// Was die Aktionstaste gerade bewirken würde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Offer {
    Putt(u32),
    Grab(u32),
    Throw,
    Pick(PropId, Vec3),
    Chop(PropId),
    /// Ente hier aufs Wasser setzen.
    Float(Vec3),
    /// Schwimmende Ente wieder mitnehmen.
    Fetch(usize),
    /// Mauer oder Wrack bearbeiten.
    Smash(On, Club),
    Saw(usize),
    /// Hier sprühen.
    Spray(Vec3, On),
    Search(PropId, Vec3),
    /// Ente an diese Stelle einer Wand werfen.
    Fling(Vec3),
    /// Garagentor öffnen (true) oder schließen.
    Door(bool),
    /// In Fahrzeug steigen.
    Board(usize),
    Leave,
    /// Feuerwerk hier aufstellen und anzünden.
    Light(Vec3),
    /// Münze in diese Jukebox.
    Juke(usize),
    /// Gegenstand benutzen, der kein Ziel braucht.
    Use(Tool),
    /// Aus dem Flug abspringen.
    Bail,
    /// Diesen Fisch harpunieren.
    Spear(u32),
    /// Angel hierhin auswerfen.
    Cast(Vec3),
    Camp(Job, usize),
    /// An der Spielekonsole spielen.
    Play,
    /// Gestrüpp vor der Höhle weghacken.
    Hack,
    /// In das Loch greifen, das unter einer Kiste war.
    Cache(usize),
    /// Aus diesem Schilf eine Flöte schnitzen.
    Carve(PropId, Vec3),
    /// Diese Kuh anschubsen.
    Tip(usize),
    /// Von der Kiste auf diese Kuh steigen.
    Mount(usize),
    Dismount,
    /// Der Ziege Salz geben.
    Feed,
    /// In die Gänseblümchen werfen.
    Flop,
    /// Mit dem Sessellift fahren.
    Lift,
    /// Ski abschnallen, vom Schlitten steigen.
    Unstrap,
    /// Schlamm aus diesem Loch aufnehmen, sich darin wälzen.
    Scoop(Vec3),
    Wallow(Vec3),
    /// Diesen Obstbaum abernten.
    Harvest(PropId, Vec3),
    /// Den gefällten Baum durchsuchen.
    Comb(Vec3),
    /// Zwille bauen.
    Craft,
    /// Diesen Kuhfladen sprengen.
    Bang(usize),
    /// Mit der Seilrutsche hinunter.
    Zip,
    /// Wasserbombe über das Geländer.
    Bomb,
    /// Diesen Pilz essen.
    Nibble(usize),
    /// Als Drache Feuer speien.
    Fire,
    Fun(crate::fun::Fun),
}

/// Steinwurf: Dauer, Loslassen (Restzeit), Tempo, Winkel.
const STONE: (f32, f32, f32, f32) = (0.46, 0.25, 20.0, 0.30);
/// Spatenstich: Dauer, Einstechen, Erde auswerfen.
const DIG: (f32, f32, f32) = (0.80, 0.30, 0.55);
/// Spätestens nach so vielen leeren Löchern kommt eine Goldmünze.
const UNLUCKY: u32 = 6;
/// Spätestens nach so vielen leeren Löchern bzw. Büschen kommt die erste Dose bzw. Säge.
const NO_CAN: u32 = 4;
const NO_SAW: u32 = 4;
/// Spätestens nach so vielen Löchern liegt ein Spielmodul darin, solange eins fehlt.
const NO_GAME: u32 = 5;
/// Ebenso für Ski und Schlitten
const NO_GEAR: u32 = 5;
const NO_KNIFE: u32 = 4;
const NO_MACHETE: u32 = 6;
const NO_BOW: u32 = 8;
const TAKE: (f32, f32) = (1.3, 0.62);
/// Salz, sobald die Ziege hinterherläuft
const NO_SALT: u32 = 4;
/// Dauer: Flöte schnitzen, spielen, Ziege füttern
const CARVE: f32 = 2.4;
const TUNE: f32 = 2.7;
const FEED: f32 = 1.6;
/// Blümchenengel: hinfallen, liegen bleiben, aufstehen
const ANGEL: (f32, f32, f32) = (0.5, 3.2, 4.0);

const NO_PICKER: u32 = 5;
const NO_BAND: u32 = 6;
const NO_BANGER: u32 = 7;
const NO_NUTS: u32 = 6;
const NO_ICICLE: u32 = 8;
const NO_CHISEL: u32 = 9;
const NO_CORD: u32 = 10;
const NO_WALKMAN: u32 = 8;
/// Bohnen: Kisten und Büsche; Gießkanne: überall, schneller, sobald man sie braucht
const NO_BEAN: u32 = 4;
const NO_POT: (u32, u32) = (8, 3);
/// Eimer und Schemel; das zweite Stück kommt schneller
const NO_MILK: (u32, u32) = (9, 5);
/// Schüssel; schneller, sobald Kirschkerne da sind
const NO_BOWL: (u32, u32) = (8, 4);
const NO_ROPE: u32 = 9;
const NO_FEED: u32 = 8;
/// Kescher, und wenn schon Futter da ist
const NO_NET: (u32, u32) = (10, 5);
/// Knopfdruck am Walkman: Dauer und Klick.
const WALKMAN: (f32, f32) = (0.7, 0.35);
/// Zündhölzer im Gebüsch, sobald ein Böller da ist
const NO_MATCH: u32 = 3;
/// Spätestens so viele durchsuchte Bäume liefern eine Astgabel.
const NO_FORK: u32 = 4;
/// Dauer und entscheidender Augenblick: Schlamm aufnehmen, werfen, Obst holen, essen, Baum durchsuchen, Böller zünden
const SCOOP: (f32, f32) = (1.0, 0.45);
const MUCK: (f32, f32) = (0.46, 0.25);
const HARVEST: (f32, f32) = (1.9, 1.15);
const SNACK: (f32, f32) = (1.5, 1.15);
const COMB: (f32, f32) = (1.6, 1.15);
const FUSE: (f32, f32) = (0.95, 0.50);
const NIBBLE: (f32, f32) = (1.8, 1.55);
const CRAFT: f32 = 2.2;
/// Wälzen: hinlegen, rollen bis, aufstehen
const WALLOW: (f32, f32, f32) = (0.5, 3.7, 4.4);
/// So viel hängt an einem Obstbaum.
const CROP: u32 = 3;

/// Fundstücke, die im Boden und im Gebüsch stecken können.
enum Loot {
    Gold,
    Can,
    Grate,
    Module,
}
/// Eine Dose reicht für so viele Graffiti.
pub const FILL: u32 = 10;
/// Schlag: Dauer, Treffer. Sägezug: Dauer. Sprühen: Dauer, Bild erscheint. Büsche durchsuchen.
const SMASH: (f32, f32) = (0.55, 0.30);
const SAW: f32 = 0.75;
/// Sprühen: Tempo des Fadenkreuzes, Dicke der Striche, Meter je Füllung
const SPRAY: (f32, f32, f32) = (1.15, 0.050, 5.0);
const SEARCH: (f32, f32) = (1.10, 0.75);
/// Abstand zwischen zwei Farbkugeln.
/// Entenwurf: Dauer, Loslassen. Fernbedienung: Dauer, Reichweite.
const FLING: (f32, f32) = (0.60, 0.30);
const CLICK: (f32, f32) = (0.45, 16.0);
/// Anzünden: Dauer, Lunte brennt.
const LIGHT: (f32, f32) = (0.95, 0.50);
/// Münzeinwurf: Dauer, Münze fällt.
const COIN: (f32, f32) = (0.80, 0.42);
/// Trinken: Dauer, Dose leer. Danach reicht die Kraft so viele Sekunden zum Fliegen.
const DRINK: (f32, f32) = (1.70, 1.45);
pub const FLIGHT: f32 = 45.0;
/// Spätestens nach so vielen Büschen liegt eine Dose darin.
const NO_DRINK: u32 = 5;
const NO_STICK: u32 = 3;
/// Spätestens nach so vielen Löchern ohne Rost liegt einer darin.
const NO_GRATE: u32 = 5;
/// Mündung der Harpune: aufrecht vor dem Gesicht, beim Kraulen tiefer.
fn muzzle(p: &Player) -> Vec3 {
    let k = (p.speed() / 1.8).min(1.0);
    p.pos + vec3(p.face.x * 0.95, 1.36 - 0.36 * k, p.face.y * 0.95)
}

/// Harpune: Dauer, Treffer. Angeln: Zeit zum Anschlagen.
const SPEAR: (f32, f32) = (1.0, 0.40);
const STRIKE: f32 = 1.2;
const RELOAD: f32 = 0.22;
const PICK: f32 = 0.85;
const PLUCK: f32 = 0.42;

const SWING: f32 = 0.55;
const IMPACT: f32 = 0.33;

#[derive(Default)]
pub struct Sports {
    pub act: Act,
    held_before: bool,
    /// Ausschwung nach Putt oder Wurf (Restzeit).
    pub swing_putt: f32,
    drove: bool,
    /// Fliegender Golfball und Abschlagsort, für Weitenmessung und Wegweiser.
    pub shot: Option<(u32, Vec2)>,
    pub longest: f32,
    pub swing_throw: f32,
    pub points: u32,
    pub hits: [u32; 3],
    pub message: Option<(String, f32)>,
    pub felled: u32,
    pub flowers: u32,
    /// Quietscheenten im Rucksack und insgesamt gefunden.
    pub ducks: u32,
    pub found: u32,
    /// So viele durften schon schwimmen (zählt Punkte nur einmal je Ente).
    pub floated: u32,
    /// Nacht: Beim Graben kommen Feuerwerk und Zündhölzer zum Vorschein.
    pub dark: bool,
    pub rockets: u32,
    pub matches: u32,
    no_spark: u32,
    /// Hier brennt jetzt eine Lunte, Raketen fliegen in diese Richtung.
    pub lit: Option<(Vec3, Vec2)>,
    /// Fernbedienung für die Garage gefunden
    pub remote: bool,
    /// Höhle entdeckt, ausgegrabene Spielmodule, Rekorde
    pub cave: bool,
    pub games: [bool; 2],
    pub records: [u32; 2],
    pub beaten: [bool; 2],
    no_game: u32,
    /// Ausrüstung für den Berg, Abfahrten, Engel, schon Lift gefahren
    pub ski: bool,
    pub sled: bool,
    no_gear: u32,
    pub knife: bool,
    pub machete: bool,
    no_machete: u32,
    pub bow: bool,
    no_bow: u32,
    /// Fadenkreuz beim Zielen, Zeit seit dem letzten Schuss
    pub sight: Option<Vec3>,
    bow_t: f32,
    pub bulls: u32,
    /// Geleerte Verstecke unter Kisten
    pub caches: u32,
    pub flute: bool,
    pub salt: u32,
    no_knife: u32,
    no_salt: u32,
    /// Schlammbälle, Obst und Böller im Rucksack
    pub mud: u32,
    pub fruit: u32,
    pub bangers: u32,
    pub picker: bool,
    pub fork: bool,
    pub band: bool,
    pub sling: bool,
    /// Durchsuchte Bäume ohne Astgabel und so weiter
    no_fork: u32,
    no_picker: u32,
    no_band: u32,
    no_banger: u32,
    /// Nüsse, Eiszapfen, Meißel und Gummiseil
    pub nuts: u32,
    pub icicles: u32,
    pub chisel: bool,
    pub cord: bool,
    no_nuts: u32,
    no_icicle: u32,
    no_chisel: u32,
    no_cord: u32,
    /// Schaltet überall die Musik weiter
    pub walkman: bool,
    /// Bohnen, Gießkanne; schon gepflanzt; gegessene Eis, durchflogene Ringe
    pub beans: u32,
    pub pot: bool,
    /// Zum Melken: Eimer, Schemel, gemolkene Kühe
    pub pail: bool,
    pub stool: bool,
    pub milked: u32,
    no_pail: u32,
    /// Kirschkerne im Beutel, gepflückte Kirschen, Treffer in die Schüssel
    pub pits: u32,
    pub cherries: u32,
    /// Rohe Eier, je gestohlene und gegessene; das Ei in der Hand ist gesalzen
    pub eggs: u32,
    pub stolen: u32,
    pub boiled: u32,
    salted: bool,
    pub spat: u32,
    /// Schüssel im Gepäck; überhaupt schon gefunden
    pub bowl: bool,
    bowled: bool,
    no_bowl: u32,
    /// Kletterseil, herausgebrochene Steine (Höhle, Nummer), Ziel vom Seil aus
    pub rope: bool,
    no_rope: u32,
    /// Fischfutter, Kescher; wohin er gerade taucht, ob etwas darin ist, so viele Fische damit
    pub feed: u32,
    no_feed: u32,
    pub net: bool,
    no_net: u32,
    pub dip: Option<Vec3>,
    pub netted: bool,
    pub scooped: u32,
    pub gems: Vec<(usize, usize)>,
    /// Geöffnete Kisten in den Höhlen, Patronen, Runden an der Schießbude, Treffer und beste Runden
    pub unlocked: Vec<usize>,
    pub shells: u32,
    pub rounds: u32,
    pub shot_down: u32,
    pub clay_best: u32,
    pub tin_best: u32,
    pub spelunk: Option<usize>,
    /// Büro: gleich hinab, schon dort gewesen, Streiche, verschenkte Eier
    pub descend: bool,
    pub clocked: bool,
    /// Durch die Luke in die U-Boot-Garage (true: im Boot); schon dort gewesen?
    pub garage: Option<bool>,
    /// Entdeckte Tiefseetiere, je Art ein Bit
    pub deep: u32,
    /// Leuchthöhle: gleich hineintauchen, schon besucht, Perle gefunden
    pub gleam: bool,
    pub gleamed: bool,
    pub pearl: bool,
    /// Mond: gleich hinein, schon dort gewesen, Flagge dabei, gehisst (Ort, Drehung), durchs Portal zurück
    pub launch: bool,
    pub mooned: bool,
    /// Das versunkene Dorf besucht, seine Glocke geläutet
    pub sunken: bool,
    pub tolled: bool,
    pub flag: bool,
    pub planted: Option<(Vec2, f32)>,
    pub returned: bool,
    /// Ameisenhaufen: gleich hinein, schon besucht, Mahlzeiten der Königin
    pub crawl: bool,
    pub nested: bool,
    pub fed: u32,
    pub moored: bool,
    /// Wurfbude: Ausschwung nach dem Wurf, Treffer insgesamt und in der besten Runde
    pub fling: Option<(f32, bool)>,
    pub pied: u32,
    pub pie_best: u32,
    /// Fertige Sandburgen
    pub castles: u32,
    /// So oft an ein wildes Tier herangeschlichen
    pub stalked: u32,
    /// Schon im Urwald gewesen
    pub wooded: bool,
    pub pranks: u32,
    pub bribed: u32,
    /// Die Mumie ist schon abgewickelt
    pub unwrapped: bool,
    /// Gerade gezogener Stöpsel, leere Seen
    pub pulled: Option<usize>,
    pub drained: u32,
    /// Restzeit: Arme oben, kauen, nach dem Spucken
    pub grab_t: f32,
    pub munch_t: f32,
    pub spat_t: f32,
    no_stool: u32,
    pub sown: bool,
    pub cones: u32,
    pub ringed: u32,
    /// Geschaffte Minigolfbahnen als Bits, Schläge auf der laufenden, Lage vor dem letzten Putt
    pub courses: u8,
    strokes: u32,
    lie: Option<(u32, Vec3)>,
    no_bean: u32,
    no_pot: u32,
    no_walkman: u32,
    /// Zerschlagene Kisten, Tierbesuche, fertige Skulpturen
    pub smashed: u32,
    pub guests: u32,
    pub statues: u32,
    /// Trampolinsalti, Treffer an der Torwand, Rutschpartien, Bungeesprünge
    pub flips: u32,
    pub holed: u32,
    pub slides: u32,
    pub leaps: u32,
    /// Meter auf dem Eis
    pub skated: f32,
    pub rafted: u32,
    /// Durchfahrene Tore auf dem Wasser
    pub gates: u32,
    /// Ritte auf der Welle und auf dem Bullen, dazu die längsten in Sekunden
    pub surfed: u32,
    pub wave_best: f32,
    pub tossed: u32,
    pub bull_best: f32,
    /// Ergebnis, das nach der laufenden Meldung erscheint
    pub verdict: Option<(String, f32)>,
    /// Taucht gleich in die Höhle; war schon dort; Fahrten mit der Lore
    pub sink: bool,
    pub caved: bool,
    pub coasted: u32,
    pub looted: bool,
    /// Gleich in Labyrinth (`false`) oder Lore (`true`); schon dort gewesen; Truhe, Olme, Stollenfahrten
    pub burrow: Option<bool>,
    pub strayed: bool,
    pub hoard: bool,
    pub olms: bool,
    pub mined: u32,
    no_match: u32,
    sling_t: f32,
    /// Die Welt hat einen Schneeberg; die Ziege läuft hinterher
    pub snowy: bool,
    /// Kein Baumstumpf zum Abseilen, kein Kirschbaum: Dann stecken auch Seil und Schüssel nirgends.
    pub flat_land: bool,
    pub no_cherry: bool,
    pub haunted: bool,
    pub runs: u32,
    pub angels: u32,
    /// Umgekippte Kühe, und ob schon einmal geritten wurde
    pub tipped: u32,
    pub rode: bool,
    pub lifted: bool,
    /// Wartet auf den nächsten Sessel.
    pub queue: bool,
    /// Die Konsole wurde gerade eingeschaltet.
    pub play: bool,
    /// Schon gefahren: Buggy, Boot
    pub drove_car: bool,
    pub drove_boat: bool,
    pub dives: u32,
    pub noises: Vec<Noise>,
    /// Gegenstand in der Hand
    pub tool: Tool,
    pub gun: bool,
    pub saw: bool,
    /// Vorrat an Graffiti und wie viele schon gesprüht sind.
    pub spray: u32,
    pub tags: u32,
    /// Der Drache speit gerade Feuer.
    pub flaming: bool,
    /// Gewählte Farbe der Sprühdose
    pub color: usize,
    /// Gesprühte Meter seit der letzten Füllung und an diesem Tag, letzter Punkt des Strichs
    drip: f32,
    drawn: f32,
    stroke: Option<Vec3>,
    /// Striche des laufenden Tags in der Ebene der Wand
    marks: Vec<Vec<Vec2>>,
    /// Ein X an der Wand öffnet den Weg ins Kinderzimmer.
    pub portal: bool,
    pub searched: u32,
    no_can: u32,
    gun_t: f32,
    hammered: u32,
    pub shots: u32,
    pub walls: u32,
    pub scrap: u32,
    pub sawn: u32,
    /// Funken, Staub oder Sägespäne an dieser Stelle.
    pub sparks: Option<(Vec3, bool)>,
    /// Laub aus einem durchsuchten Busch.
    pub leaves: Option<Vec3>,
    /// Hier platscht es.
    pub plop: Option<Vec3>,
    /// Goldmünzen in der Tasche und insgesamt gefunden
    pub coins: u32,
    /// Dosen Energydrink, und Büsche ohne eine
    pub drinks: u32,
    /// Fische und Holzscheite im Rucksack, gegessene Fische
    pub fish: u32,
    pub wood: u32,
    pub meals: u32,
    /// Grillrost (bleibt) und Stöcke (verbrennen)
    pub grate: bool,
    pub sticks: u32,
    no_grate: u32,
    no_stick: u32,
    no_drink: u32,
    casts: u32,
    pub found_coins: u32,
    /// So oft wurde an einer Jukebox weitergeschaltet.
    pub song: usize,
    pub holes: u32,
    /// Leere Löcher seit dem letzten Fund.
    pub dry: u32,
    /// Erde fliegt hier in diesem Schritt; true beim Auswerfen.
    pub dirt: Option<(Vec3, bool)>,
    /// Gerade gefundene Goldmünze.
    pub treasure: Option<Vec3>,
    /// Restzeit der Wurfbewegung mit einem Stein.
    stone_t: f32,
    /// Ort einer gerade gepflückten Blume.
    pub petals: Option<Vec3>,
    /// Ort eines Axttreffers in diesem Schritt.
    pub chip: Option<Vec3>,
}

/// Druck 0..1, der steigt und wieder fällt.
fn power(t: f32) -> f32 {
    let k = (t / 1.2).rem_euclid(2.0);
    if k < 1.0 { k } else { 2.0 - k }
}

fn side(d: Vec2) -> Vec2 {
    vec2(-d.y, d.x)
}

impl Sports {
    pub fn charging(&self) -> Option<f32> {
        match self.act {
            Act::Putt { t, .. } => Some(power(t)),
            Act::Carry { t, .. } if t > 0.0 => Some(power(t)),
            Act::Fun { fun: crate::fun::Fun::Spit | crate::fun::Fun::Pie(_), t } => Some(power(t)),
            _ => None,
        }
    }
    pub fn driving(&self) -> bool {
        matches!(self.act, Act::Putt { drive: true, .. })
    }
    /// Nah genug an einem Loch, um zu putten?
    pub fn on_green(&self, w: &World, p: Vec2) -> bool {
        w.golf().any(|s| s.felt(p).is_some() || s.target().distance(p) < GREEN)
    }
    pub fn putting(&self) -> bool {
        matches!(self.act, Act::Putt { .. })
    }

    /// Passendes Ziel in Blickrichtung: Lage und Winkelabweichung.
    fn target(&self, w: &World, from: Vec2, face: Vec2, kind: Kind, range: f32, cone: f32) -> Option<Vec2> {
        w.sites_near(from, range + 12.0)
            .into_iter()
            .filter(|s| s.kind == kind)
            .map(|s| s.target())
            .filter(|t| t.distance(from) < range && t.distance(from) > 0.4 && face.angle_between(*t - from).abs() < cone)
            .min_by(|a, b| face.angle_between(*a - from).abs().total_cmp(&face.angle_between(*b - from).abs()))
    }

    /// Idealer Druck für das anvisierte Ziel, zum Anzeigen und Einrasten.
    pub fn ideal(&self, w: &World, p: &Player, things: &Things) -> Option<(f32, Vec2)> {
        let (v, dir, lim) = match self.act {
            Act::Fun { fun: crate::fun::Fun::Spit, .. } => return crate::cherry::ideal(p, things),
            Act::Fun { fun: crate::fun::Fun::Pie(_), .. } => return crate::booth::ideal(p, things),
            Act::Putt { id, drive: true, .. } => {
                let b = things.ball(id)?;
                let from = flat(b.pos);
                let t = self.target(w, from, p.face, Kind::Golf, 110.0, 0.2).filter(|t| t.distance(from) > 14.0)?;
                // Kurz vor dem Loch aufkommen, der Rest ist Ausrollen
                let x = from.distance(t) * 0.88;
                let k = x * LOFT.tan() - (w.height(t.x, t.y) - b.pos.y);
                if k <= 0.5 {
                    return None;
                }
                (x / LOFT.cos() * (G / (2.0 * k)).sqrt(), t - from, DRIVE)
            }
            Act::Putt { id, .. } => {
                let from = flat(things.ball(id)?.pos);
                let t = self.target(w, from, p.face, Kind::Golf, 21.0, 0.16)?;
                // Etwas mehr, damit der Ball sicher bis ins Loch rollt; über Bande muss man selbst zielen
                (w.golf().find(|s| s.target() == t)?.pace(from, ROLL, G)?, t - from, PUTT)
            }
            Act::Carry { t, .. } if t > 0.0 => {
                let from = flat(p.pos) + p.face * 0.3;
                let t = self.target(w, from, p.face, Kind::Basket, 14.0, 0.26)?;
                let x = from.distance(t);
                let ground = w.sites_near(t, 12.0).into_iter().find(|s| s.target() == t)?.h;
                let rise = ground + RING_H - (p.pos.y + RELEASE);
                let k = x * ANGLE.tan() - rise;
                if k <= 0.1 {
                    return None;
                }
                (x / ANGLE.cos() * (G / (2.0 * k)).sqrt(), t - from, THROW)
            }
            _ => return None,
        };
        let k = (v - lim.0) / (lim.1 - lim.0);
        (0.0..=1.0).contains(&k).then(|| (k, dir.normalize()))
    }

    /// Geschwindigkeit, mit der jetzt geschlagen bzw. geworfen würde.
    pub fn launch(&self, w: &World, p: &Player, things: &Things) -> Vec3 {
        let k = self.charging().unwrap_or(0.0);
        let (k, d) = match self.ideal(w, p, things) {
            Some((i, d)) => (if (i - k).abs() < FORGIVE { i } else { k }, d),
            None => (k, p.face),
        };
        if self.driving() {
            let v = DRIVE.0 + (DRIVE.1 - DRIVE.0) * k;
            let h = d * v * LOFT.cos();
            vec3(h.x, v * LOFT.sin(), h.y)
        } else if self.putting() {
            let v = d * (PUTT.0 + (PUTT.1 - PUTT.0) * k);
            vec3(v.x, 0.0, v.y)
        } else {
            let v = THROW.0 + (THROW.1 - THROW.0) * k;
            let h = d * v * ANGLE.cos();
            vec3(h.x, v * ANGLE.sin(), h.y)
        }
    }

    /// Punkte der Flugbahn bzw. Puttlinie beim Zielen.
    pub fn aim(&self, w: &World, p: &Player, things: &Things) -> Vec<Vec3> {
        let v = self.launch(w, p, things);
        match self.act {
            Act::Putt { id, drive: true, .. } => {
                let Some(b) = things.ball(id) else { return Vec::new() };
                (1..70)
                    .map(|k| k as f32 * 0.06)
                    .map(|t| b.pos + v * t - Vec3::Y * (G * t * t / 2.0))
                    .take_while(|q| q.y > w.height(q.x, q.z))
                    .collect()
            }
            Act::Putt { id, .. } => {
                let Some(b) = things.ball(id) else { return Vec::new() };
                // Vorausrollen, samt Banden und Hügeln, aber nur ein Stück weit
                let mut q = b.clone();
                q.vel = v;
                let (mut out, mut way, mut mark) = (Vec::new(), 0.0, 0.5);
                for _ in 0..480 {
                    crate::things::step_ball(&mut q, w, &[], &[], &[], f32::NAN, 1.0 / 120.0);
                    way += flat(q.pos - q.last).length();
                    if way >= mark {
                        mark += 0.5;
                        out.push(q.pos - Vec3::Y * (q.r - 0.06));
                    }
                    if way > 7.5 || q.vel == Vec3::ZERO {
                        break;
                    }
                }
                out
            }
            Act::Carry { t, .. } if t > 0.0 => {
                let from = Self::throw_from(p);
                (1..22).map(|k| k as f32 * 0.075).map(|t| from + v * t - Vec3::Y * (G * t * t / 2.0)).take_while(|q| q.y > w.height(q.x, q.z)).collect()
            }
            Act::Fun { fun: crate::fun::Fun::Spit, t } => crate::cherry::aim(p, things, w, power(t)),
            Act::Fun { fun: crate::fun::Fun::Pie(_), t } => crate::booth::aim(p, things, w, power(t)),
            _ => Vec::new(),
        }
    }

    pub fn throw_from(p: &Player) -> Vec3 {
        p.pos + vec3(p.face.x * 0.3, RELEASE, p.face.y * 0.3)
    }

    /// Was die Aktionstaste gerade bewirkt.
    pub fn offer(&self, p: &Player, things: &Things, w: &World) -> Option<Offer> {
        if p.breathes() {
            return Some(Offer::Fire);
        }
        if p.state == State::Fly {
            return Some(Offer::Bail);
        }
        if p.state == State::Lift {
            return Some(Offer::Bail);
        }
        if p.state == State::Cow {
            return Some(Offer::Dismount);
        }
        if p.state == State::Slide {
            return Some(Offer::Unstrap);
        }
        let mut all = self.choices(p, things, w);
        if p.magic(Magic::Tiny) {
            // Was man bei sich trägt, ist mitgeschrumpft; alles andere ringsum ist viel zu groß
            all.retain(|o| matches!(o, Offer::Fun(crate::fun::Fun::Nest)));
            let own = matches!(self.tool, Tool::Stones | Tool::Spade | Tool::Gun | Tool::Drink | Tool::Flute | Tool::Walkman);
            let ready = p.state == State::Ground || (p.state == State::Air && matches!(self.tool, Tool::Stones | Tool::Gun));
            return all.first().copied().or((own && ready && matches!(self.act, Act::None)).then_some(Offer::Use(self.tool)));
        }
        // Einsteigen geht immer vor, dann der gewählte Gegenstand, dann was sonst passt
        if let Some(o) = all.iter().find(|o| matches!(o, Offer::Board(_) | Offer::Play | Offer::Lift | Offer::Feed | Offer::Cache(_) | Offer::Hack | Offer::Tip(_) | Offer::Mount(_) | Offer::Zip | Offer::Nibble(_) | Offer::Fun(crate::fun::Fun::Raft | crate::fun::Fun::Cave | crate::fun::Fun::Glow | crate::fun::Fun::Nest | crate::fun::Fun::Mine | crate::fun::Fun::Maze | crate::fun::Fun::Water | crate::fun::Fun::Rug | crate::fun::Fun::Milk(_) | crate::fun::Fun::Regain | crate::fun::Fun::Pull(_) | crate::fun::Fun::Abseil(_) | crate::fun::Fun::Spelunk(_) | crate::fun::Fun::Surf | crate::fun::Fun::Bull | crate::fun::Fun::Steal(_) | crate::fun::Fun::Scoop(_) | crate::fun::Fun::Office))).or_else(|| all.iter().find(|o| self.tool.fits(o))) {
            return Some(*o);
        }
        if self.tool == Tool::Harpoon && p.state == State::Swim && matches!(self.act, Act::None) {
            return Some(Offer::Use(Tool::Harpoon));
        }
        if self.tool == Tool::Camp && p.state == State::Ground && matches!(self.act, Act::None) && self.camp_spot(p, things, w).is_some() {
            return Some(Offer::Use(Tool::Camp));
        }
        let ready = p.state == State::Ground || (matches!(p.state, State::Air | State::Fly) && matches!(self.tool, Tool::Stones | Tool::Gun));
        if self.tool.anywhere() && ready && matches!(self.act, Act::None) {
            return Some(Offer::Use(self.tool));
        }
        all.first().copied()
    }

    /// Feuerstelle in Reichweite.
    pub fn camp_near(p: &Player, things: &Things) -> Option<usize> {
        things.camps.iter().position(|c| c.pos.distance(p.pos) < 1.9)
    }

    /// Ebener, trockener Platz für einen Steinkreis vor der Figur.
    fn camp_spot(&self, p: &Player, things: &Things, w: &World) -> Option<Vec3> {
        let q = flat(p.pos) + p.face * 1.25;
        let at = vec3(q.x, w.height(q.x, q.y), q.y);
        let free = things.camps.iter().all(|c| c.pos.distance(at) > 3.0) && things.support(at).is_none_or(|y| y <= at.y);
        (free && at.y > w.water(q.x, q.y) + 0.2 && (at.y - p.pos.y).abs() < 0.5 && w.slope(q.x, q.y, 0.5).length() < 0.45).then_some(at)
    }

    /// Angelt gerade: Hat schon einer angebissen?
    pub fn angling(&self) -> Option<bool> {
        match self.act {
            Act::Angle { t, bite, .. } => Some(t >= bite),
            _ => None,
        }
    }

    /// Schwimmer der Angel, beim Biss unter Wasser gezogen.
    pub fn bobber(&self) -> Option<Vec3> {
        match self.act {
            Act::Angle { t, bite, at } if t > 0.6 => Some(at + Vec3::Y * if t >= bite { -0.16 + 0.08 * (t * 30.0).sin() } else { 0.02 + 0.02 * (t * 2.5).sin() }),
            Act::Reel { at, .. } => Some(at),
            _ => None,
        }
    }

    /// Fliegender Speer der Harpune: Hand und Spitze.
    pub fn spear(&self, p: &Player) -> Option<(Vec3, Vec3)> {
        let Act::Spear { t, aim, .. } = self.act else { return None };
        let hand = muzzle(p);
        let k = if t < SPEAR.1 { (t - 0.12) / (SPEAR.1 - 0.12) } else { 1.0 - (t - SPEAR.1) / (SPEAR.0 - SPEAR.1) };
        (k > 0.0).then(|| (hand, hand.lerp(aim, k)))
    }

    /// Mögliche Aktionen, die naheliegendste zuerst.
    pub fn choices(&self, p: &Player, things: &Things, w: &World) -> Vec<Offer> {
        let door = things.garage.as_ref().filter(|g| self.remote && g.spot.pos.distance(p.pos) < CLICK.1);
        if let Some(i) = p.ride {
            let mut out = Vec::new();
            // Aus dem Fahrzeug nur kurz vor dem Tor oder mit der Fernbedienung in der Hand
            let close = |g: &crate::drive::Garage| { let d = flat(g.spot.pos - p.pos); d.length() < 10.0 && p.face.dot(d.normalize_or_zero()) > 0.5 };
            if door.is_some_and(|g| !g.open && (close(g) || self.tool == Tool::Remote)) {
                out.push(Offer::Door(true));
            }
            if things.vehicles[i].vel.length() < 5.0 && things.vehicles[i].grounded {
                out.push(Offer::Leave);
            }
            let v = &things.vehicles[i];
            if v.kind == Ride::Boat && self.tool == Tool::Rod && v.vel.length() < 5.0 && matches!(self.act, Act::None) {
                // Dorthin, wo es tief genug ist, am liebsten nach vorn
                let spot = [0.0, 0.5, -0.5, 1.1, -1.1, 1.8, -1.8, 2.5, -2.5, 3.1].into_iter().map(|a| flat(p.pos) + Vec2::from_angle(a).rotate(p.face) * 5.5);
                if let Some(q) = spot.into_iter().find(|q| w.height(q.x, q.y) < WATER - 0.9) {
                    out.push(Offer::Cast(vec3(q.x, WATER, q.y)));
                }
            }
            return out;
        }
        let mut out = self.basics(p, things, w);
        if matches!(self.act, Act::None) && p.state == State::Swim
            && let Some(f) = things.shoal.target(p.pos + Vec3::Y * 0.8, p.face).filter(|_| p.deep || self.tool == Tool::Harpoon) {
                out.insert(0, Offer::Spear(f.id));
            }
        if matches!(self.act, Act::None) && p.state == State::Ground
            && let Some(i) = Self::camp_near(p, things)
            && let Ok(job) = things.camps[i].next(self.wood, if self.tool == Tool::Egg && self.eggs > 0 { 0 } else { self.fish }, self.grate || self.sticks > 0, self.eggs) {
                out.insert(0, Offer::Camp(job, i));
            }
        if matches!(self.act, Act::None) {
            crate::rope::offers(self, p, things, &mut out);
        }
        if !matches!(self.act, Act::None) || !matches!(p.state, State::Ground | State::Swim) {
            return out;
        }
        let near = |i: &usize| things.vehicles[*i].distance(p.pos);
        let ride = (0..things.vehicles.len()).filter(|i| near(i) < 1.2 && (things.vehicles[*i].pos.y - p.pos.y).abs() < 1.9).min_by(|a, b| near(a).total_cmp(&near(b)));
        if p.state == State::Ground {
            if self.ducks > 0 && let Some(at) = self.throw_at(p, things, w) {
                // Was direkt vor der Figur liegt, geht vor
                out.push(Offer::Fling(at));
            }
            if self.tool == Tool::Axe && !out.iter().any(|o| matches!(o, Offer::Chop(_))) && let Some((id, _)) = w.tree_near(p.pos, p.face) {
                out.push(Offer::Chop(id));
            }
            let juke = things.jukes.iter().position(|(q, _)| q.distance(p.pos) < 1.5 && p.face.dot(flat(*q - p.pos).normalize_or_zero()) > 0.4);
            if let Some(i) = juke.filter(|_| self.coins > 0) {
                out.insert(0, Offer::Juke(i));
            }
            if things.lift.as_ref().is_some_and(|l| l.gate(p.pos).is_some()) {
                out.insert(0, Offer::Lift);
            }
            if let Some(i) = things.cows.iter().position(|c| c.flank(p)) {
                out.insert(0, Offer::Tip(i));
            } else if let Some(i) = things.cows.iter().position(|c| c.saddle(p.pos)) {
                out.insert(0, Offer::Mount(i));
            }
            if self.machete && things.thicket.as_ref().is_some_and(|q| q.reach(p.pos, p.face)) {
                out.insert(0, Offer::Hack);
            }
            if let Some(i) = things.caches.iter().position(|c| c.open && flat(c.pos - p.pos).length() < 1.5 && (c.pos.y - p.pos.y).abs() < 1.0) {
                out.insert(0, Offer::Cache(i));
            }
            if self.knife && !self.flute && let Some((id, at)) = w.reed_near(p.pos, p.face) {
                out.insert(0, Offer::Carve(id, at));
            }
            if self.salt > 0 && things.goat.as_ref().is_some_and(|q| q.reach(p.pos)) {
                out.insert(0, Offer::Feed);
            }
            if things.meadow.as_ref().is_some_and(|m| m.holds(p.pos)) {
                out.insert(0, Offer::Flop);
            }
            if self.tool == Tool::Hands && (self.ski || self.sled) && w.snow(flat(p.pos)) > 0.5 {
                out.push(Offer::Use(if self.ski { Tool::Ski } else { Tool::Sled }));
            }
            if self.games.contains(&true) && Self::at_console(p, things) {
                out.insert(0, Offer::Play);
            }
            if self.rockets > 0 && self.matches > 0 {
                let q = flat(p.pos) + p.face * 0.75;
                let h = w.height(q.x, q.y);
                if h > w.water(q.x, q.y) + 0.05 && (h - p.pos.y).abs() < 0.6 {
                    out.push(Offer::Light(vec3(q.x, h, q.y)));
                }
            }
            if let Some(g) = door {
                let sees = p.face.dot(flat(g.spot.pos - p.pos).normalize_or_zero()) > 0.2;
                if !g.open {
                    let first = sees && g.spot.pos.distance(p.pos) < 9.0;
                    out.insert(if first { 0 } else { out.len() }, Offer::Door(true));
                } else if sees && !g.blocked(p.pos, 1.5) && !things.vehicles.iter().any(|v| g.blocked(v.pos, 2.2)) {
                    out.push(Offer::Door(false));
                }
            }
        }
        if p.state == State::Ground && let Some(f) = things.forest.as_ref().filter(|f| f.aloft(p.pos)) {
            // Oben in den Bäumen gibt es nur, was dort hingehört
            out.clear();
            if f.launch(p.pos) {
                out.push(Offer::Zip);
            } else if matches!(self.act, Act::None) && f.sill(p.pos, p.face).is_some() {
                out.push(Offer::Bomb);
            }
        } else if p.state == State::Ground {
            if let Some((id, at)) = w.fruit_near(p.pos, p.face).filter(|_| self.picker) {
                out.insert(0, Offer::Harvest(id, at));
            }
            if let Some(at) = things.falling.iter().find_map(|f| f.reach(w, p.pos)) {
                out.insert(0, Offer::Comb(at));
            }
            if let Some(at) = crate::mess::wallow(things, p.pos) {
                out.insert(0, Offer::Wallow(at));
            } else if let Some(at) = crate::mess::rim(things, p.pos).filter(|_| self.mud < crate::mess::BALLS.0) {
                out.insert(0, Offer::Scoop(at));
            }
            if self.bangers > 0 && self.matches > 0 && let Some(i) = things.pat_near(p.pos, p.face) {
                out.insert(0, Offer::Bang(i));
            }
            if p.trip.is_none() && matches!(self.act, Act::None) && let Some(i) = things.fungus_near(p.pos) {
                out.insert(0, Offer::Nibble(i));
            }
            if self.fork && self.band {
                out.push(Offer::Craft);
            }
            if matches!(self.act, Act::None) {
                crate::fun::offers(self, p, things, w, &mut out);
                crate::park::offers(self, p, things, w, &mut out);
                crate::ice::offers(self, p, things, w, &mut out);
            }
        }
        if matches!(self.act, Act::None) {
            crate::river::offers(p, things, w, &mut out);
            crate::grotto::offers(p, w, &mut out);
            crate::mine::offers(p, w, &mut out);
            crate::cherry::offers(self, p, things, w, &mut out);
            crate::plug::offers(p, things, w, &mut out);
            crate::surf::offers(p, things, &mut out);
            crate::rodeo::offers(p, things, &mut out);
            crate::booth::offers(p, things, &mut out);
            crate::range::offers(self, p, things, &mut out);
            crate::sub::offers(p, things, &mut out);
            crate::glow::offers(p, things, &mut out);
            crate::ants::offers(p, things, &mut out);
            if p.state == State::Ground {
                crate::vine::offers(self, p, things, w, &mut out);
                crate::milk::offers(self, p, things, w, &mut out);
                crate::hen::offers(self, p, things, &mut out);
                crate::office::offers(p, things, &mut out);
                crate::castle::offers(p, things, w, &mut out);
                crate::bait::offers(self, p, things, w, &mut out);
            }
        }
        if let Some(i) = ride {
            out.insert(0, Offer::Board(i));
        }
        out
    }

    /// Steht vor dem Tisch mit der Spielekonsole und schaut hin.
    pub fn at_console(p: &Player, things: &Things) -> bool {
        things.cave.as_ref().is_some_and(|c| {
            let l = c.spot.local(flat(p.pos));
            l.x.abs() < 1.1 && (3.6..5.3).contains(&l.y) && (p.pos.y - c.spot.pos.y).abs() < 0.8 && p.face.dot(c.spot.dir) > 0.4
        })
    }

    /// Ein Fund aus Boden oder Gebüsch; `at` ist die Stelle, an der es funkelt.
    fn loot(&mut self, what: Loot, luck: u32, at: Vec3) {
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        self.message = Some(match what {
            Loot::Gold => {
                self.coins += 1;
                self.found_coins += 1;
                self.points += 20;
                self.treasure = Some(at);
                ("GOLDMÜNZE! +20".to_string(), 2.2)
            }
            Loot::Can => {
                self.no_can = 0;
                self.spray += FILL;
                ("SPRÜHDOSE GEFUNDEN!".to_string(), 2.6)
            }
            Loot::Grate => {
                self.grate = true;
                ("GRILLROST GEFUNDEN!".to_string(), 2.6)
            }
            Loot::Module => {
                // Welches Modul zuerst kommt, ist Zufall
                let k = (luck >> 25) as usize % 2;
                let k = if self.games[k] { 1 - k } else { k };
                self.games[k] = true;
                self.no_game = 0;
                (format!("SPIELMODUL: {}!", crate::arcade::NAMES[k]), 3.4)
            }
        });
    }

    /// Ski oder Schlitten, solange davon etwas fehlt.
    pub fn gear(&mut self, luck: u32, at: Vec3) -> bool {
        if !self.snowy || (self.ski && self.sled) {
            return false;
        }
        self.no_gear += 1;
        if !(luck >> 23).is_multiple_of(5) && self.no_gear < NO_GEAR {
            return false;
        }
        self.no_gear = 0;
        let ski = if self.ski || self.sled { self.sled } else { (luck >> 26).is_multiple_of(2) };
        *(if ski { &mut self.ski } else { &mut self.sled }) = true;
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        self.message = Some((if ski { "SKI GEFUNDEN!" } else { "SCHLITTEN GEFUNDEN!" }.to_string(), 3.0));
        true
    }

    /// Kleinkram: Messer, Machete, Salz, Ski und Schlitten.
    pub fn extra(&mut self, luck: u32, at: Vec3) -> bool {
        // Zuerst, sonst kommen Ski und Schlitten vor lauter anderem Kram nie an die Reihe
        if self.gear(luck, at) {
            return true;
        }
        self.no_knife += !self.knife as u32;
        self.no_machete += !self.machete as u32;
        self.no_bow += !self.bow as u32;
        self.no_salt += ((self.haunted || self.eggs > 0) && self.salt == 0) as u32;
        self.no_picker += !self.picker as u32;
        self.no_band += !(self.band || self.sling) as u32;
        self.no_banger += (self.bangers == 0) as u32;
        self.no_nuts += (self.nuts == 0) as u32;
        self.no_icicle += (self.icicles == 0) as u32;
        self.no_chisel += !self.chisel as u32;
        self.no_cord += !self.cord as u32;
        self.no_walkman += !self.walkman as u32;
        self.no_pot += !self.pot as u32;
        self.no_pail += !self.pail as u32;
        self.no_stool += !self.stool as u32;
        self.no_bowl += !self.bowled as u32;
        self.no_rope += !self.rope as u32;
        self.no_feed += (self.feed == 0) as u32;
        self.no_net += !self.net as u32;
        let late = |other: bool| if other { NO_MILK.1 } else { NO_MILK.0 };
        let needed = self.beans > 0 || self.sown;
        let text = if !self.pot && ((luck >> 15).is_multiple_of(8) || self.no_pot >= if needed { NO_POT.1 } else { NO_POT.0 }) {
            self.pot = true;
            if needed { "GIESSKANNE! JETZT KANN DIE BOHNE WACHSEN." } else { "GIESSKANNE GEFUNDEN!" }
        } else if !self.pail && ((luck >> 14).is_multiple_of(9) || self.no_pail >= late(self.stool)) {
            self.pail = true;
            self.no_stool = 0;
            if self.stool { "EIMER GEFUNDEN! JETZT KANNST DU KÜHE MELKEN." } else { "EIMER GEFUNDEN! FEHLT NOCH EIN SCHEMEL." }
        } else if !self.stool && ((luck >> 17).is_multiple_of(9) || self.no_stool >= late(self.pail)) {
            self.stool = true;
            self.no_pail = 0;
            if self.pail { "SCHEMEL GEFUNDEN! JETZT KANNST DU KÜHE MELKEN." } else { "SCHEMEL GEFUNDEN! FEHLT NOCH EIN EIMER." }
        } else if !self.bowled && !self.no_cherry && ((luck >> 18).is_multiple_of(8) || self.no_bowl >= if self.pits > 0 { NO_BOWL.1 } else { NO_BOWL.0 }) {
            (self.bowl, self.bowled) = (true, true);
            if self.pits > 0 { "SCHÜSSEL GEFUNDEN! SETZ SIE AUFS WASSER." } else { "SCHÜSSEL GEFUNDEN! JETZT BRAUCHST DU KIRSCHKERNE." }
        } else if !self.rope && !self.flat_land && ((luck >> 20).is_multiple_of(9) || self.no_rope >= NO_ROPE) {
            self.rope = true;
            "KLETTERSEIL GEFUNDEN! SUCH EINEN STUMPF AN EINER SCHLUCHT."
        } else if self.feed == 0 && ((luck >> 21).is_multiple_of(8) || self.no_feed >= NO_FEED) {
            (self.feed, self.no_feed) = (crate::bait::TIN, 0);
            "FISCHFUTTER GEFUNDEN! STREU ES AUFS WASSER."
        } else if !self.net && ((luck >> 9).is_multiple_of(10) || self.no_net >= if self.feed > 0 { NO_NET.1 } else { NO_NET.0 }) {
            self.net = true;
            if self.feed > 0 { "KESCHER GEFUNDEN! LOCK DIE FISCHE MIT FUTTER." } else { "KESCHER GEFUNDEN! JETZT FEHLT NUR FISCHFUTTER." }
        } else if !self.knife && ((luck >> 19).is_multiple_of(5) || self.no_knife >= NO_KNIFE) {
            self.knife = true;
            "MESSER GEFUNDEN!"
        } else if !self.machete && ((luck >> 12).is_multiple_of(6) || self.no_machete >= NO_MACHETE) {
            self.machete = true;
            "MACHETE GEFUNDEN!"
        } else if !self.bow && ((luck >> 10).is_multiple_of(7) || self.no_bow >= NO_BOW) {
            self.bow = true;
            "PFEIL UND BOGEN GEFUNDEN!"
        } else if self.salt < 3 && ((luck >> 6).is_multiple_of(9) || self.no_salt >= NO_SALT) {
            self.salt += 1;
            self.no_salt = 0;
            "SALZ GEFUNDEN!"
        } else if !self.picker && ((luck >> 8).is_multiple_of(5) || self.no_picker >= NO_PICKER) {
            self.picker = true;
            "OBSTPFLÜCKER GEFUNDEN!"
        } else if !self.band && !self.sling && ((luck >> 4).is_multiple_of(6) || self.no_band >= NO_BAND) {
            self.band = true;
            if self.fork { "GUMMIBAND! JETZT BAU DIE ZWILLE." } else { "GUMMIBAND GEFUNDEN!" }
        } else if self.bangers < 3 && ((luck >> 16).is_multiple_of(7) || self.no_banger >= NO_BANGER) {
            self.bangers += 1;
            self.no_banger = 0;
            "BÖLLER GEFUNDEN!"
        } else if self.nuts < 4 && ((luck >> 7).is_multiple_of(6) || self.no_nuts >= NO_NUTS) {
            self.nuts += 1;
            self.no_nuts = 0;
            "NÜSSE! LEG SIE AN EINEN BAUM."
        } else if self.icicles < 3 && ((luck >> 11).is_multiple_of(7) || self.no_icicle >= NO_ICICLE) {
            self.icicles += 1;
            self.no_icicle = 0;
            "EIN EISZAPFEN! WIRF IHN IN EINEN SEE."
        } else if !self.chisel && ((luck >> 5).is_multiple_of(7) || self.no_chisel >= NO_CHISEL) {
            self.chisel = true;
            "MEISSEL GEFUNDEN! SUCH EINEN FELSEN."
        } else if !self.cord && ((luck >> 3).is_multiple_of(7) || self.no_cord >= NO_CORD) {
            self.cord = true;
            "GUMMISEIL GEFUNDEN! AUF ZUR BRÜCKE!"
        } else if !self.walkman && ((luck >> 13).is_multiple_of(6) || self.no_walkman >= NO_WALKMAN) {
            self.walkman = true;
            "WALKMAN GEFUNDEN! JETZT GIBT ES MUSIK."
        } else {
            return false;
        };
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        self.message = Some((text.to_string(), 2.8));
        true
    }

    /// Jukebox und Walkman teilen sich die Titel.
    fn next_song(&mut self) {
        self.song += 1;
        self.message = Some((format!("ES LÄUFT: {}", TITLES[self.song % TITLES.len()]), 3.0));
    }

    /// Bohnen stecken nur in Kisten und Büschen, nie im Boden; eine Handvoll genügt für die ganze Welt.
    fn beans(&mut self, luck: u32, at: Vec3) -> bool {
        if self.beans > 0 || self.sown {
            return false;
        }
        self.no_bean += 1;
        if !(luck >> 9).is_multiple_of(5) && self.no_bean < NO_BEAN {
            return false;
        }
        self.beans = 1;
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        self.message = Some(("ZAUBERBOHNEN! PFLANZ SIE EIN.".to_string(), 3.0));
        true
    }

    /// In einer Kiste steckt immer etwas.
    pub fn crate_loot(&mut self, luck: u32, at: Vec3) {
        if self.beans(luck, at) {
            return;
        }
        match luck % 7 {
            0 => return self.loot(Loot::Gold, luck, at),
            1 => return self.loot(Loot::Can, luck, at),
            _ if self.extra(luck, at) => return,
            _ => {}
        }
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        let text = match luck >> 27 {
            0..12 => { self.matches += 3; "ZÜNDHÖLZER GEFUNDEN!" }
            12..22 => { self.drinks += 1; "ENERGYDRINK GEFUNDEN!" }
            _ => return self.loot(Loot::Gold, luck, at),
        };
        self.message = Some((text.to_string(), 2.6));
    }

    /// Auch in Büschen steckt manchmal, was sonst vergraben ist.
    fn bush_loot(&mut self, luck: u32, at: Vec3) -> bool {
        if self.beans(luck, at) {
            return true;
        }
        let what = match (luck >> 14) % 14 {
            0 | 1 => Loot::Gold,
            2 => Loot::Can,
            3 if !self.grate => Loot::Grate,
            4 | 5 if self.games.contains(&false) => Loot::Module,
            _ => return self.extra(luck, at),
        };
        self.loot(what, luck, at);
        true
    }

    /// Eine Runde an der Konsole ist vorbei: Rekorde merken, Punkte fürs erste Durchspielen.
    pub fn played(&mut self, records: [u32; 2], won: Option<usize>) {
        self.records = records;
        if let Some(k) = won.filter(|k| !self.beaten[*k]) {
            self.beaten[k] = true;
            self.points += 50;
            self.message = Some((format!("{} GESCHAFFT! +50", crate::arcade::NAMES[k]), 3.0));
        }
    }

    /// Wand in Wurfweite vor der Figur.
    fn throw_at(&self, p: &Player, things: &Things, w: &World) -> Option<Vec3> {
        let a = p.pos + Vec3::Y * 1.3;
        let d = vec3(p.face.x, 0.0, p.face.y);
        [0.0, -0.06, 0.08].into_iter().find_map(|up| {
            let c = things.trace(w, a, a + (d + Vec3::Y * up) * 9.0, None)?;
            (matches!(c.on, On::Wall(_) | On::Build | On::Ground) && c.n.y.abs() < 0.55).then_some(c.at)
        })
    }

    fn basics(&self, p: &Player, things: &Things, w: &World) -> Vec<Offer> {
        if matches!(self.act, Act::None) && p.state == State::Ground {
            let busy = matches!(self.tool, Tool::Hammer | Tool::Bat | Tool::Can);
            let ball = !busy && things.balls.iter().any(|b| b.kind != Kind::Soccer && b.pos.distance(p.pos) < 1.7);
            let c = if ball { None } else { self.surface(p, things, w) };
            if let Some(c) = c {
                let clubs = match c.on {
                    On::Wall(i) if things.walls[i].weak => &[Club::Hammer][..],
                    On::Wreck(_) => &[Club::Hammer, Club::Bat],
                    _ => &[],
                };
                let mut out: Vec<Offer> = clubs.iter().map(|k| Offer::Smash(c.on, *k)).collect();
                let spray = matches!(c.on, On::Wall(_) | On::Plant(PropKind::Rock) | On::Ground) || self.tool == Tool::Can;
                // Eine Blume direkt vor den Füßen geht dem Felsen vor
                let flower = w.flower_near(p.pos).is_some_and(|(_, at)| flat(at).distance(flat(p.pos)) < flat(c.at).distance(flat(p.pos)));
                if spray && self.spray > 0 && (!flower || self.tool == Tool::Can || matches!(c.on, On::Wall(_))) {
                    out.push(Offer::Spray(c.at, c.on));
                }
                if !out.is_empty() {
                    return out;
                }
            }
        }
        self.single(p, things, w).into_iter().collect()
    }

    /// Wand, Felsen oder Wrack direkt vor der Figur.
    pub fn surface(&self, p: &Player, things: &Things, w: &World) -> Option<Contact> {
        let d = vec3(p.face.x, 0.0, p.face.y);
        [1.15, 0.65, 0.40].into_iter().find_map(|y| {
            let a = p.pos + Vec3::Y * y;
            things.trace(w, a, a + d * 1.5, None).filter(|c| match c.on {
                On::Wall(_) | On::Wreck(_) | On::Plant(PropKind::Rock) => true,
                // Mit der Dose in der Hand geht mehr
                On::Build | On::Crate(_) | On::Vehicle(_) => self.tool == Tool::Can && c.n.y.abs() < 0.5,
                // Steile Felswand
                On::Ground => c.n.y < 0.55,
                _ => false,
            })
        })
        .or_else(|| things.wall_ahead(p.pos, p.face, 1.5).map(|(i, at)| Contact { at, n: -d, on: On::Wall(i) }))
    }

    fn single(&self, p: &Player, things: &Things, w: &World) -> Option<Offer> {
        match self.act {
            Act::Carry { t, .. } => return (t == 0.0).then_some(Offer::Throw),
            Act::None if p.state == State::Ground => {}
            Act::None if p.state == State::Swim => return self.duck_offer(p, things, w),
            _ => return None,
        }
        let ball = things
            .balls
            .iter()
            .filter(|b| b.kind != Kind::Soccer && b.pos.distance(p.pos) < 1.7)
            .min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos)));
        if let Some(b) = ball {
            return Some(if b.kind == Kind::Golf { Offer::Putt(b.id) } else { Offer::Grab(b.id) });
        }
        if let Some(o) = self.duck_offer(p, things, w) {
            return Some(o);
        }
        if self.saw
            && let Some(i) = things.bridges.iter().position(|b| {
                let (s, side) = b.place(flat(p.pos));
                !b.broken() && side < 1.3 && s > -1.1 && s < b.length() + 1.1 && (p.pos.y - b.a.y).abs() < 1.8
            }) {
                return Some(Offer::Saw(i));
            }
        // Zwischen Baum und Blume entscheidet die Entfernung, der Stamm ist dicker.
        let tree = w.tree_near(p.pos, p.face);
        let flower = w.flower_near(p.pos);
        match (tree, flower) {
            (Some((id, a)), Some((_, b))) if a.distance(p.pos) - 0.4 < b.distance(p.pos) => Some(Offer::Chop(id)),
            (_, Some((id, at))) => Some(Offer::Pick(id, at)),
            (Some((id, _)), None) => Some(Offer::Chop(id)),
            _ => w.bush_near(p.pos, p.face).map(|(id, at)| Offer::Search(id, at)),
        }
    }

    fn duck_offer(&self, p: &Player, things: &Things, w: &World) -> Option<Offer> {
        let here = flat(p.pos);
        if self.ducks > 0 {
            // Freies Wasser vor der Figur
            let spot = [0.8, 1.2, 1.7].into_iter().map(|d| here + p.face * d).find(|q| w.height(q.x, q.y) < w.water(q.x, q.y) - 0.25);
            if let Some(q) = spot.filter(|q| p.pos.y < w.water(q.x, q.y) + 0.9) {
                return Some(Offer::Float(vec3(q.x, w.water(q.x, q.y), q.y)));
            }
        }
        let near = |d: &Duck| flat(d.pos).distance(here);
        let (i, _) = things.ducks.iter().enumerate().filter(|(_, d)| d.afloat && d.fly.is_none() && near(d) < 1.7).min_by(|a, b| near(a.1).total_cmp(&near(b.1)))?;
        ((p.pos.y - things.ducks[i].pos.y).abs() < 1.6).then_some(Offer::Fetch(i))
    }

    /// Enten an Land nimmt die Figur im Vorbeilaufen mit.
    fn collect_ducks(&mut self, p: &Player, things: &mut Things) {
        let before = things.ducks.len();
        let mut fresh = 0;
        things.ducks.retain(|d| {
            let take = !d.afloat && d.fly.is_none() && d.pos.distance(p.pos) < 0.9 && p.ride.is_none();
            fresh += (take && !d.known) as u32;
            !take
        });
        let n = (before - things.ducks.len()) as u32;
        if n > 0 {
            self.ducks += n;
            self.found += fresh;
            self.noises.push(Noise::Squeak);
            self.message = Some(("QUIETSCHEENTE!".to_string(), 2.2));
        }
    }

    /// Ein Treffer mit Hammer oder Schläger.
    fn strike(&mut self, on: On, club: Club, p: &Player, things: &mut Things, w: &World) {
        if let On::Crate(i) = on {
            return self.crack(i, p, things);
        }
        let d = vec3(p.face.x, 0.0, p.face.y);
        let s = vec3(-p.face.y, 0.0, p.face.x);
        self.hammered += 1;
        // Jeder Schlag trifft etwas woanders
        let k = hash(self.hammered as i32, 3, 9);
        let (u, v) = (unit(k) - 0.5, unit(k >> 9) - 0.5);
        let (from, to) = match (on, club) {
            // Der Hammer kommt von schräg oben, der Schläger von der Seite
            (On::Wreck(_), Club::Hammer) => (vec3(0.0, 1.9, 0.0) + d * 0.3, vec3(0.0, 0.35, 0.0) + d * 1.35),
            _ => (Vec3::Y * (1.05 + v * 0.7), Vec3::Y * (1.0 + v * 0.7) + d * 1.9),
        };
        let shift = s * u * 0.9;
        let hit = things.trace(w, p.pos + from + shift, p.pos + to + shift, Some(on)).or_else(|| things.trace(w, p.pos + Vec3::Y * 0.7, p.pos + Vec3::Y * 0.7 + d * 1.9, Some(on)));
        let hit = hit.or_else(|| things.wall_ahead(p.pos, p.face, 1.9).filter(|(i, _)| on == On::Wall(*i)).map(|(_, at)| Contact { at, n: -d, on }));
        let Some(c) = hit else { return };
        match on {
            On::Wall(i) => {
                let rot = Quat::from_rotation_y(things.walls[i].yaw);
                for (at, half) in things.walls[i].strike(c.at) {
                    things.shatter(at, half, rot, c.at - d * 0.6, false);
                }
                self.sparks = Some((c.at, false));
                self.noises.push(Noise::Crack);
                if things.walls[i].down() {
                    things.refresh();
                    self.wall_down();
                }
            }
            On::Wreck(i) => {
                let (depth, r) = if club == Club::Hammer { (0.24, 0.42) } else { (0.15, 0.60) };
                things.wrecks[i].strike(c.at, (d * 0.6 - c.n).normalize_or(d), depth, r);
                self.sparks = Some((c.at, true));
                self.noises.push(Noise::Clang);
                if things.wrecks[i].hits == WRECK_HITS {
                    self.scrap += 1;
                    self.points += 15;
                    self.message = Some(("SCHROTTREIF! +15".to_string(), 2.2));
                }
            }
            _ => {}
        }
    }

    /// Nächtlicher Fund: was zum Feuerwerk noch fehlt, sonst zufällig.
    fn night_find(&mut self, luck: u32) {
        self.no_spark = 0;
        self.noises.push(Noise::Found);
        let rockets = if (self.rockets == 0) != (self.matches == 0) { self.rockets == 0 } else { luck.is_multiple_of(2) };
        let text = if rockets {
            self.rockets += 1;
            "FEUERWERK GEFUNDEN!"
        } else {
            self.matches += 3;
            "ZÜNDHÖLZER GEFUNDEN!"
        };
        self.message = Some((text.to_string(), 2.6));
    }

    /// Beim Sprühen: Punkt an der Wand und Blickrichtung dorthin.
    pub fn canvas(&self) -> Option<(Vec3, Vec2)> {
        match self.act {
            Act::Spray { mid, n, aim, .. } => Some((mid + vec3(n.y, 0.0, -n.x) * aim.x + Vec3::Y * aim.y, -n)),
            _ => None,
        }
    }

    /// Ein Kuhfladen fliegt in die Luft. Wer zu nah steht, bekommt etwas ab.
    pub fn burst(&mut self, at: Vec3, p: &mut Player) {
        self.points += 10;
        self.noises.push(Noise::Bang);
        let near = p.pos.distance(at) < crate::mess::SPRAY && p.ride.is_none();
        p.muddy |= near;
        self.message = Some((if near { "VOLLE LADUNG ABBEKOMMEN! +10" } else { "KUHFLADEN GESPRENGT! +10" }.to_string(), 2.8));
    }

    /// Im Gebüsch liegen Zündhölzer, sobald nur sie noch zum Böller fehlen.
    fn tinder(&mut self, luck: u32, at: Vec3) -> bool {
        if self.bangers == 0 || self.matches > 0 {
            return false;
        }
        self.no_match += 1;
        if !(luck >> 18).is_multiple_of(3) && self.no_match < NO_MATCH {
            return false;
        }
        self.no_match = 0;
        self.matches += 3;
        self.noises.push(Noise::Found);
        self.petals = Some(at);
        self.message = Some(("ZÜNDHÖLZER GEFUNDEN!".to_string(), 2.6));
        true
    }

    /// Was in der Krone eines gefällten Baums steckt.
    fn comb(&mut self, at: Vec3) {
        let luck = hash((at.x * 10.0) as i32, (at.z * 10.0) as i32, 95);
        let want = !self.fork && !self.sling;
        self.no_fork += want as u32;
        let (text, long) = if want && (luck.is_multiple_of(3) || self.no_fork >= NO_FORK) {
            self.fork = true;
            self.petals = Some(at + Vec3::Y * 0.6);
            self.noises.push(Noise::Found);
            (if self.band { "ASTGABEL! JETZT BAU DIE ZWILLE." } else { "ASTGABEL GEFUNDEN!" }, 2.8)
        } else if (luck >> 5).is_multiple_of(2) {
            self.sticks += 1;
            ("NUR EIN STOCK", 1.6)
        } else {
            ("NICHTS BRAUCHBARES", 1.4)
        };
        self.message = Some((text.to_string(), long));
    }

    fn wall_down(&mut self) {
        self.walls += 1;
        self.points += 10;
        self.noises.push(Noise::Crash);
        self.message = Some(("MAUER EINGERISSEN! +10".to_string(), 2.2));
    }

    /// Der Buggy durchbricht eine brüchige Mauer.
    pub fn ram(&mut self, i: usize, dir: Vec2, things: &mut Things) {
        let q = &mut things.walls[i];
        if q.down() {
            return;
        }
        let (at, rot) = (q.pos + Vec3::Y * 0.8, Quat::from_rotation_y(q.yaw));
        let mut parts = Vec::new();
        while !q.down() {
            parts.extend(q.strike(at));
        }
        for (p, half) in parts {
            things.shatter(p, half, rot, at - vec3(dir.x, 0.0, dir.y) * 1.2, false);
        }
        things.refresh();
        self.sparks = Some((at, false));
        self.wall_down();
    }

    /// Wertung für Sprünge vom Turm.
    fn dive(&mut self, (high, turns): (f32, u32)) {
        self.dives += 1;
        let points = high as u32 + turns * 5;
        self.points += points;
        let name = match turns { 0 => "PLATSCH!".to_string(), 1 => "SALTO!".to_string(), n => format!("{n}-FACHER SALTO!") };
        self.message = Some((format!("{name} +{points}"), 2.2));
    }

    /// Richtung zum lohnendsten Ziel vor der Figur, sonst geradeaus.
    pub fn aim_gun(&self, from: Vec3, p: &Player, things: &Things, w: &World) -> Vec3 {
        let mut best: Option<(f32, Vec3)> = None;
        let mut look = |at: Vec3, wide: f32| {
            let d = at - from;
            let l = d.length();
            let angle = p.face.angle_between(flat(d)).abs();
            let cost = l * (1.0 + 4.0 * angle);
            if l > 0.8 && l < 22.0 && angle < 0.42 && d.y.abs() < l && best.is_none_or(|(c, _)| cost < c) {
                let k = hash(self.shots as i32, 11, 3);
                let j = vec3(unit(k) - 0.5, unit(k >> 6) - 0.5, unit(k >> 12) - 0.5) * wide;
                best = Some((cost, (at + j - from).normalize()));
            }
        };
        things.crates.iter().for_each(|c| look(c.pos + Vec3::Y * 0.6, 0.8));
        things.balls.iter().filter(|b| !b.held).for_each(|b| look(b.pos, 0.05));
        things.ducks.iter().for_each(|d| look(d.pos + Vec3::Y * 0.2, 0.1));
        things.vehicles.iter().filter(|_| p.ride.is_none()).for_each(|c| look(c.pos + Vec3::Y * 0.5, 0.6));
        things.wrecks.iter().for_each(|c| look(c.pos + Vec3::Y * 0.65, 1.2));
        things.walls.iter().filter(|q| !q.down()).for_each(|q| look(q.pos + Vec3::Y * (q.high * 0.45), 0.9));
        let (cx, cz) = crate::world::chunk_of(from.x, from.z);
        for c in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))).filter_map(|k| w.chunks.get(&k)) {
            for q in &c.props {
                match q.kind {
                    PropKind::Rock => look(q.pos + Vec3::Y * 0.25, 0.4),
                    _ if q.solid() > 0.0 => look(q.pos + Vec3::Y * 1.2, 0.3),
                    _ => {}
                }
            }
        }
        best.map_or(vec3(p.face.x, 0.0, p.face.y), |(_, d)| d)
    }

    /// Schießen geht wie Steinwurf im Stehen, Rennen und Springen.
    fn fire(&mut self, p: &mut Player, things: &mut Things, w: &World, input: &Input, dt: f32) {
        self.gun_t = (self.gun_t - dt).max(0.0);
        let free = matches!(self.act, Act::None) && self.stone_t <= 0.0 && self.swing_putt <= 0.0 && self.swing_throw <= 0.0;
        if !self.gun || !input.shoot || !free || self.gun_t > 0.0 || !matches!(p.state, State::Ground | State::Air | State::Fly) {
            return;
        }
        self.gun_t = RELOAD;
        let size = p.size();
        let chest = p.pos + Vec3::Y * 1.12 * size;
        let d = self.aim_gun(chest, p, things, w);
        if input.dir.length() < 0.2 {
            p.face = flat(d).normalize_or(p.face);
        }
        self.shots += 1;
        things.shoot(chest + d * 0.45 * size, d, hash(self.shots as i32, 5, 5) as usize % COLORS, size);
        self.noises.push(Noise::Pop);
    }

    /// Vor der Figur aufrufen; darf die Eingabe verändern (beim Zielen bleibt sie stehen).
    pub fn control(&mut self, p: &mut Player, things: &mut Things, w: &mut World, input: &mut Input, dt: f32) {
        self.flaming = input.act && p.breathes();
        if p.magic(Magic::Dragon) {
            // Drachen haben keine Hände
            (input.act, input.toss, input.dig, input.shoot) = (input.act && !p.breathes(), false, false, false);
        }
        if p.magic(Magic::Eyes) && p.state == State::Ground && matches!(self.act, Act::None) {
            *input = Input::default();
        }
        self.grab(p, things, input);
        // Gegenstände ohne festes Ziel wirken wie ihre eigene Taste
        if !self.owns(self.tool) {
            self.tool = Tool::Hands;
        }
        if input.act && self.tool.anywhere() {
            match self.offer(p, things, w) {
                Some(Offer::Use(Tool::Stones)) => input.toss = true,
                Some(Offer::Use(Tool::Spade)) => input.dig = true,
                Some(Offer::Use(Tool::Gun)) => input.shoot = true,
                _ => {}
            }
        }
        self.swing_putt -= dt;
        self.swing_throw -= dt;
        if let Some((_, t)) = &mut self.message {
            *t -= dt;
            if *t <= 0.0 {
                self.message = None;
            }
        }
        // Steine gehen im Stehen, Rennen und Springen, solange die Hände frei sind
        let before = self.stone_t;
        self.stone_t = (self.stone_t - dt).max(0.0);
        let free = matches!(self.act, Act::None) && self.swing_putt <= 0.0 && self.swing_throw <= 0.0;
        if !free || !matches!(p.state, State::Ground | State::Air | State::Fly) {
            self.stone_t = 0.0;
        } else if input.toss && self.stone_t <= 0.0 {
            self.stone_t = STONE.0;
        } else if before > STONE.1 && self.stone_t <= STONE.1 {
            let d = p.face;
            // Winzlinge werfen Körnchen, und die fliegen nicht weit
            let size = p.size();
            let from = p.pos + vec3(d.x * 0.45, 1.5, d.y * 0.45) * size;
            let fast = STONE.2 * size.sqrt();
            let h = d * fast * STONE.3.cos() + flat(p.vel) * 0.5;
            things.toss(from, vec3(h.x, fast * STONE.3.sin(), h.y), size);
        }
        self.fire(p, things, w, input, dt);
        if matches!(self.act, Act::Fun { .. }) {
            // Das Steuerkreuz wechselt hier das Motiv
        } else if matches!(self.act, Act::Spray { .. }) {
            self.color = (self.color as i32 + input.cycle).rem_euclid(TINTS as i32) as usize;
        } else if input.cycle != 0 {
            self.cycle(input.cycle);
        }
        if !self.gun && things.guns.iter().any(|g| g.distance(p.pos) < 1.1) {
            self.gun = true;
            self.noises.push(Noise::Found);
            self.message = Some(("PAINTBALL-PISTOLE GEFUNDEN!".to_string(), 3.0));
        }
        let pressed = input.act && !self.held_before;
        let released = !input.act && self.held_before;
        self.held_before = input.act;

        if pressed {
            // Aktion beendet den Ritt
            match &mut p.tour {
                Some(crate::park::Tour::Surf(q)) => q.quit = true,
                Some(crate::park::Tour::Bull(q)) => q.quit = true,
                Some(crate::park::Tour::Sub(q)) => q.quit = true,
                Some(crate::park::Tour::Range(q)) => q.fire = q.cool <= 0.0,
                _ => {}
            }
        }
        if pressed && p.state == State::Fly {
            p.bail(w, things);
        }
        self.snowy = w.places().hill.is_some();
        (self.flat_land, self.no_cherry) = (things.ledges.is_empty(), things.cherry.is_none());
        self.haunted = things.goat.as_ref().is_some_and(|q| q.follows());
        if pressed && let Some(crate::park::Tour::Bungee(d)) = &mut p.tour {
            d.reel = true;
        }
        if pressed && p.state == State::Lift {
            p.chair = None;
            p.enter(State::Air);
        }
        if (pressed || input.jump) && p.state == State::Cow {
            crate::cow::dismount(p, things, w);
            input.jump = false;
        }
        if self.queue {
            // Setzt sich, sobald ein Sessel vorbeikommt
            let gate = things.lift.as_ref().and_then(|l| l.gate(p.pos).filter(|_| p.state == State::Ground).map(|k| l.arriving(k)));
            self.queue = gate == Some(None);
            if let Some(Some(k)) = gate {
                p.enter(State::Lift);
                p.chair = Some(k);
                self.noises.push(Noise::Rustle);
            }
        }
        for (off, far) in std::mem::take(&mut things.scores) {
            let (_, n) = *crate::archery::RINGS.iter().find(|(r, _)| off < *r).unwrap_or(&crate::archery::RINGS[2]);
            self.points += n;
            self.bulls += (n == 15) as u32;
            self.noises.push(if n == 15 { Noise::Found } else { Noise::Splat });
            self.message = Some((format!("{} AUS {} M! +{n}", if n == 15 { "INS SCHWARZE" } else { "TREFFER" }, far.round() as i32), 2.4));
        }
        if let Some(s) = &mut things.stall {
            let n = std::mem::take(&mut s.fresh);
            if n > 0 {
                let all = s.standing() == 0;
                self.points += n * 2 + 20 * all as u32;
                self.noises.extend(all.then_some(Noise::Found));
                self.message = Some((if all { format!("ALLES ABGERÄUMT! +{}", n * 2 + 20) } else if n == 1 { "EINE DOSE! +2".to_string() } else { format!("{n} DOSEN! +{}", n * 2) }, 2.4));
            }
        }
        // Wasser wäscht den Schlamm ab
        if p.muddy && p.ride.is_none() && (p.state == State::Swim || p.pos.y < w.water(p.pos.x, p.pos.z) - 0.35) {
            p.muddy = false;
            self.message = Some(("WIEDER SAUBER!".to_string(), 1.8));
        }
        if let Some((drop, top)) = p.done.take() {
            self.runs += 1;
            self.points += 20;
            self.noises.push(Noise::Found);
            self.message = Some((format!("{} M ABFAHRT, {} KM/H! +20", drop as i32, (top * 3.6) as i32), 3.4));
        }
        if std::mem::take(&mut p.flipped) {
            self.points += 5;
            self.message = Some(("SALTO! +5".to_string(), 1.6));
        }
        if !self.cave && let Some(c) = &things.cave {
            let l = c.spot.local(flat(p.pos));
            if l.x.abs() < 2.0 && (0.8..6.5).contains(&l.y) && (p.pos.y - c.spot.pos.y).abs() < 2.6 {
                self.cave = true;
                self.points += 25;
                self.noises.push(Noise::Found);
                self.message = Some(("GEHEIME HÖHLE! +25".to_string(), 3.2));
            }
        }
        self.collect_ducks(p, things);
        let before = things.sticks.len();
        things.sticks.retain(|q| q.distance(p.pos) > 1.2);
        if things.sticks.len() < before {
            self.sticks += (before - things.sticks.len()) as u32;
            self.noises.push(Noise::Rustle);
            self.message = Some(("STOCK GEFUNDEN!".to_string(), 1.8));
        }
        let before = things.logs.len();
        things.logs.retain(|q| q.distance(p.pos) > 1.2);
        if things.logs.len() < before {
            self.wood += (before - things.logs.len()) as u32;
            self.noises.push(Noise::Rustle);
            if self.message.is_none() {
                self.message = Some(("HOLZ GESAMMELT".to_string(), 1.0));
            }
        }
        if let Some(d) = p.dived.take() {
            self.dive(d);
        }
        if let Some(at) = things.thump.take() {
            self.noises.push(Noise::Squeak);
            if !self.remote {
                self.remote = true;
                self.petals = Some(at);
                self.noises.push(Noise::Found);
                self.message = Some(("FERNBEDIENUNG GEFUNDEN!".to_string(), 3.2));
            }
        }

        // Graben geht jederzeit auf festem Boden, ein getragener Ball wird dafür abgelegt
        if input.dig && p.state == State::Ground && matches!(self.act, Act::None | Act::Carry { t: 0.0, .. }) {
            let q = flat(p.pos) + p.face * 0.8 * p.size();
            let at = vec3(q.x, w.height(q.x, q.y), q.y);
            if at.y > w.water(q.x, q.y) + 0.02 && (at.y - p.pos.y).abs() < 0.8 && w.slope(q.x, q.y, 0.4).length() < STEEP {
                if let Act::Carry { id, .. } = self.act {
                    self.drop(things, id);
                }
                self.act = Act::Dig { at, t: 0.0 };
            }
        }

        match self.act {
            Act::Dig { at, t } => {
                let next = t + dt;
                self.act = if next < DIG.0 { Act::Dig { at, t: next } } else { Act::None };
                if t < DIG.1 && next >= DIG.1 {
                    self.dirt = Some((at, false));
                }
                if t < DIG.2 && next >= DIG.2 {
                    self.dirt = Some((at, true));
                    let size = p.size();
                    let hole = things.dig(at, size);
                    if size < 0.5 {
                        // In ein Loch wie ein Fingerhut passt kein Schatz, höchstens ein Körnchen
                        if hole.is_some_and(|q| hash((q.x * 50.0) as i32, (q.z * 50.0) as i32, 78).is_multiple_of(3)) {
                            self.points += 1;
                            self.noises.push(Noise::Coin);
                            self.message = Some(("EIN GOLDKÖRNCHEN! +1".to_string(), 2.0));
                        }
                    } else if let Some(hole) = hole {
                        self.holes += 1;
                        self.dry += 1;
                        let luck = hash((hole.x * 10.0) as i32, (hole.z * 10.0) as i32, 77 + self.holes);
                        if luck.is_multiple_of(6) || self.dry >= UNLUCKY {
                            self.dry = 0;
                            self.loot(Loot::Gold, luck, hole);
                            self.petals = None;
                            things.coins.push(Coin { pos: hole, t: 0.0 });
                        } else {
                            // Statt Gold liegt manchmal eine Sprühdose im Loch
                            self.no_grate += !self.grate as u32;
                            self.no_can += 1;
                            self.no_game += self.games.contains(&false) as u32;
                            self.no_spark += self.dark as u32;
                            if self.dark && ((luck >> 13).is_multiple_of(2) || self.no_spark >= 3) {
                                self.night_find(luck >> 15);
                                self.petals = Some(hole + Vec3::Y * 0.3);
                            } else if !self.grate && ((luck >> 17).is_multiple_of(5) || self.no_grate >= NO_GRATE) {
                                self.loot(Loot::Grate, luck, hole + Vec3::Y * 0.3);
                            } else if (luck >> 9).is_multiple_of(5) || (self.tags + self.spray == 0 && self.no_can >= NO_CAN) {
                                self.loot(Loot::Can, luck, hole + Vec3::Y * 0.3);
                            } else if self.games.contains(&false) && ((luck >> 21).is_multiple_of(5) || self.no_game >= NO_GAME) {
                                self.loot(Loot::Module, luck, hole + Vec3::Y * 0.3);
                            } else {
                                self.extra(luck, hole + Vec3::Y * 0.3);
                            }
                        }
                    }
                }
            }
            Act::None if pressed && matches!(p.state, State::Ground | State::Swim | State::Drive | State::Slide) || (pressed && matches!(p.tour, Some(crate::park::Tour::Rope(_)))) => {
                match self.offer(p, things, w) {
                    Some(Offer::Putt(id)) => {
                        let pos = things.ball(id).map_or(p.pos, |b| b.pos);
                        let look = (flat(pos - p.pos) + p.face * 0.8).normalize_or(p.face);
                        // Gleich grob zum Loch ausrichten
                        let drive = !self.on_green(w, flat(pos));
                        let clear = |t: &Vec2| drive || w.golf().any(|s| s.target() == *t && s.pace(flat(pos), ROLL, G).is_some());
                        let aim = self.target(w, flat(pos), look, Kind::Golf, if drive { 110.0 } else { 21.0 }, if drive { 0.6 } else { 1.2 }).filter(clear);
                        p.face = aim.map_or(look, |t| (t - flat(pos)).normalize());
                        self.act = Act::Putt { id, t: 0.0, drive };
                    }
                    Some(Offer::Grab(id)) => {
                        self.act = Act::Carry { id, t: 0.0 };
                        if let Some(b) = things.ball_mut(id) {
                            b.held = true;
                            b.scored = false;
                        }
                    }
                    Some(Offer::Pick(flower, at)) => self.act = Act::Pick { flower, at, t: 0.0 },
                    Some(Offer::Float(at)) => {
                        self.ducks -= 1;
                        let yaw = p.face.x.atan2(p.face.y);
                        things.ducks.push(Duck { vel: p.face * 0.9, afloat: true, known: true, ..Duck::new(at, yaw) });
                        self.noises.push(Noise::Squeak);
                        self.plop = Some(at);
                        // Jede gefundene Ente bringt beim ersten Bad Punkte
                        if self.floated < self.found {
                            self.floated += 1;
                            self.points += 5;
                            self.message = Some(("QUIETSCH! +5".to_string(), 2.2));
                        }
                    }
                    Some(Offer::Fetch(i)) => {
                        things.ducks.swap_remove(i);
                        self.ducks += 1;
                        self.noises.push(Noise::Squeak);
                    }
                    Some(Offer::Fling(at)) => {
                        p.face = flat(at - p.pos).normalize_or(p.face);
                        self.act = Act::Fling { at, t: 0.0 };
                    }
                    Some(Offer::Door(open)) => {
                        if let Some(g) = &mut things.garage {
                            g.open = open;
                        }
                        self.noises.push(Noise::Door);
                        if p.ride.is_none() {
                            self.act = Act::Click { t: 0.0 };
                        }
                    }
                    Some(Offer::Board(i)) => {
                        things.board(p, i);
                        match things.vehicles[i].kind {
                            Ride::Buggy => self.drove_car = true,
                            Ride::Boat => self.drove_boat = true,
                        }
                    }
                    Some(Offer::Spear(id)) => {
                        self.noises.push(Noise::Hiss);
                        self.act = Act::Spear { t: 0.0, fish: Some(id), aim: p.pos };
                    }
                    Some(Offer::Use(Tool::Harpoon)) => {
                        self.noises.push(Noise::Hiss);
                        self.act = Act::Spear { t: 0.0, fish: None, aim: p.pos + vec3(p.face.x * 6.0, 0.9, p.face.y * 6.0) };
                    }
                    Some(Offer::Cast(at)) => {
                        self.casts += 1;
                        self.act = Act::Angle { t: 0.0, bite: 2.5 + (hash(self.casts as i32, at.x as i32, 9) % 35) as f32 / 10.0, at };
                    }
                    Some(Offer::Use(Tool::Camp)) => {
                        if let Some(at) = self.camp_spot(p, things, w) {
                            if things.camps.len() >= 8 {
                                things.camps.remove(0);
                            }
                            things.camps.push(Camp { pos: at, stones: 0, wood: false, burn: 0.0, fish: None, rack: Rack::Grate, pot: None });
                            self.act = Act::Camp { job: Job::Ring, camp: things.camps.len() - 1, t: 0.0 };
                        }
                    }
                    Some(Offer::Camp(job, camp)) => {
                        self.act = Act::Camp { job, camp, t: 0.0 };
                        if job == Job::Kindle {
                            self.noises.push(Noise::Fizz);
                        }
                    }
                    Some(Offer::Use(Tool::Drink)) => {
                        self.noises.push(Noise::Hiss);
                        self.act = Act::Drink { t: 0.0 };
                    }
                    Some(Offer::Flop) => {
                        self.act = Act::Angel { t: 0.0 };
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Carve(reed, at)) => {
                        self.act = Act::Carve { reed, at, t: 0.0 };
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Hack) => self.act = Act::Hack { t: 0.0 },
                    Some(Offer::Cache(i)) => {
                        // Gleich herausnehmen, damit nichts doppelt gefunden wird
                        self.act = Act::Take { at: things.caches.remove(i).pos, t: 0.0 };
                    }
                    Some(Offer::Tip(i)) if p.push_t <= 0.0 => {
                        use crate::cow::Shove;
                        p.push_t = 0.32;
                        let c = &mut things.cows[i];
                        let (say, long) = match c.shove(p.pos) {
                            Shove::Good => ("HAU RUCK!", 0.8),
                            Shove::Early => ("FALSCHER MOMENT! SCHUBSE, WENN SIE WEGSCHWINGT.", 2.4),
                            Shove::Fed => {
                                self.noises.push(Noise::Moo);
                                ("DER KUH REICHT ES, SIE GEHT.", 2.6)
                            }
                        };
                        self.noises.push(Noise::Rustle);
                        self.message = Some((say.to_string(), long));
                    }
                    Some(Offer::Tip(_) | Offer::Dismount) => {}
                    Some(Offer::Mount(i)) => {
                        crate::cow::mount(p, things, i);
                        self.noises.push(Noise::Moo);
                    }
                    Some(Offer::Scoop(at)) => self.act = Act::Scoop { at, t: 0.0 },
                    Some(Offer::Wallow(mid)) => {
                        self.act = Act::Wallow { mid, t: 0.0 };
                        self.noises.push(Noise::Splat);
                    }
                    Some(Offer::Harvest(tree, at)) => {
                        self.act = Act::Harvest { tree, at, t: 0.0 };
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Comb(at)) => {
                        self.act = Act::Comb { at, t: 0.0 };
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Craft) => self.act = Act::Craft { t: 0.0 },
                    Some(Offer::Bang(i)) => self.act = Act::Fuse { at: things.pats[i].pos, t: 0.0 },
                    Some(Offer::Use(Tool::Mud)) => self.act = Act::Muck { t: 0.0 },
                    Some(Offer::Use(Tool::Fruit)) => self.act = Act::Snack { t: 0.0 },
                    Some(Offer::Use(Tool::Egg)) => self.act = Act::Fun { fun: crate::fun::Fun::Lob, t: 0.0 },
                    Some(Offer::Use(Tool::Pits)) => self.act = Act::Fun { fun: crate::fun::Fun::Spit, t: 0.0 },
                    Some(Offer::Use(Tool::Sling)) => {
                        if let Some(q) = crate::cans::target(p, things) {
                            p.face = flat(q - p.pos).normalize_or(p.face);
                        }
                        self.act = Act::Sling { t: 0.0 };
                    }
                    Some(Offer::Feed) => self.act = Act::Feed { t: 0.0 },
                    Some(Offer::Use(Tool::Bow)) => {
                        if let Some(q) = crate::archery::target(p, things) {
                            p.face = flat(q.pos - p.pos).normalize_or(p.face);
                        }
                        self.act = Act::Aim { t: 0.0 };
                    }
                    Some(Offer::Use(Tool::Flute)) => {
                        self.act = Act::Flute { t: 0.0 };
                        self.noises.push(Noise::Flute);
                    }
                    Some(Offer::Use(Tool::Walkman)) => self.act = Act::Walkman { t: 0.0 },
                    Some(Offer::Lift) => self.queue = true,
                    Some(Offer::Unstrap) => p.unstrap(),
                    Some(Offer::Use(Tool::Ski)) => {
                        p.strap(Board::Ski);
                        self.noises.push(Noise::Clang);
                    }
                    Some(Offer::Use(Tool::Sled)) => {
                        p.strap(Board::Sled);
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Play) => {
                        self.play = true;
                        self.noises.push(Noise::Coin);
                    }
                    Some(Offer::Juke(i)) => self.act = Act::Coin { at: things.jukes[i].0, t: 0.0 },
                    Some(Offer::Light(at)) => self.act = Act::Light { at, t: 0.0 },
                    Some(Offer::Leave) => things.leave(w, p),
                    Some(Offer::Smash(on, club)) => self.act = Act::Smash { on, club, t: 0.0 },
                    Some(Offer::Saw(bridge)) => {
                        let b = &mut things.bridges[bridge];
                        let l = b.length();
                        let (s, _) = b.place(flat(p.pos));
                        if b.cuts == 0 {
                            // Schnitt ein Stück vor den Füßen, in Richtung Mitte
                            b.cut = (s + if s < l / 2.0 { 0.75 } else { -0.75 }).clamp(0.6, l - 0.6);
                        }
                        self.act = Act::Saw { bridge, t: 0.0 };
                    }
                    Some(Offer::Spray(at, on)) => {
                        let d = vec3(p.face.x, 0.0, p.face.y);
                        let hit = things.trace(w, at - d * 0.6, at + d * 0.4, Some(on));
                        // An Mauern steht man gerade davor
                        let n = match on {
                            On::Wall(i) => { let q = vec2(things.walls[i].yaw.sin(), things.walls[i].yaw.cos()); if q.dot(p.face) > 0.0 { -q } else { q } }
                            On::Plant(_) => -p.face,
                            _ => hit.map_or(-p.face, |c| flat(c.n).normalize_or(-p.face)),
                        };
                        (self.drawn, self.stroke) = (0.0, None);
                        self.marks.clear();
                        self.tool = Tool::Can;
                        self.act = Act::Spray { on, mid: at, n, aim: vec2(0.0, 0.0), free: false, t: 0.0 };
                    }
                    Some(Offer::Zip) => {
                        if let Some(f) = &things.forest {
                            p.enter(State::Zip);
                            p.line = Some(f.ride());
                            self.noises.push(Noise::Hiss);
                        }
                    }
                    Some(Offer::Nibble(i)) => {
                        self.act = Act::Nibble { at: things.fungi[i].pos, t: 0.0 };
                        self.noises.push(Noise::Rustle);
                    }
                    Some(Offer::Bomb) => self.act = Act::Bomb { t: 0.0 },
                    Some(Offer::Search(bush, at)) => {
                        self.noises.push(Noise::Rustle);
                        self.act = Act::Search { bush, at, t: 0.0 };
                    }
                    Some(Offer::Chop(tree)) => self.act = Act::Chop { tree, t: 0.0 },
                    Some(Offer::Fun(fun)) => self.act = Act::Fun { fun, t: 0.0 },
                    _ => {}
                }
            }
            Act::Fling { at, t } => {
                let next = t + dt;
                self.act = if next < FLING.0 { Act::Fling { at, t: next } } else { Act::None };
                if t < FLING.1 && next >= FLING.1 && self.ducks > 0 {
                    self.ducks -= 1;
                    let from = p.pos + vec3(p.face.x * 0.4, 1.35, p.face.y * 0.4);
                    let d = at - from;
                    // Flacher Bogen, der genau an der Wand ankommt
                    let time = (flat(d).length() / 11.0).max(0.08);
                    let v = vec3(d.x / time, (d.y - 0.18) / time + G * time / 2.0, d.z / time);
                    let yaw = p.face.x.atan2(p.face.y);
                    things.ducks.push(Duck { fly: Some(v), known: true, ..Duck::new(from, yaw) });
                }
            }
            Act::Spear { t, fish, mut aim } => {
                let next = t + dt;
                let hand = muzzle(p);
                if let Some(f) = fish.and_then(|id| things.shoal.get(id)) {
                    if next < SPEAR.1 {
                        aim = f.pos;
                        p.face = flat(aim - p.pos).normalize_or(p.face);
                    } else {
                        f.hooked = true;
                        f.pos = hand.lerp(aim, 1.0 - (next - SPEAR.1) / (SPEAR.0 - SPEAR.1));
                    }
                }
                if t < SPEAR.1 && next >= SPEAR.1 && fish.is_some() {
                    self.noises.push(Noise::Splat);
                }
                self.act = if next < SPEAR.0 { Act::Spear { t: next, fish, aim } } else { Act::None };
                if next >= SPEAR.0 && let Some(id) = fish {
                    things.shoal.fish.retain(|f| f.id != id);
                    self.caught();
                }
            }
            Act::Angle { t, mut bite, at } => {
                let next = t + dt;
                let away = (p.ride.is_none() && things.ice_hole(p.pos).is_none()) || flat(at - p.pos).length() > 9.0;
                if t < 0.65 && next >= 0.65 {
                    self.plop = Some(at);
                    self.noises.push(Noise::Pop);
                }
                if t < bite && next >= bite {
                    self.plop = Some(at);
                    self.noises.push(Noise::Splash);
                }
                if next > bite + STRIKE {
                    // Zu langsam: Der Nächste kommt bestimmt
                    bite = next + 2.0 + (hash(self.casts as i32, (next * 10.0) as i32, 10) % 30) as f32 / 10.0;
                    self.message = Some(("WEG IST ER!".to_string(), 1.2));
                }
                self.act = Act::Angle { t: next, bite, at };
                if away {
                    self.act = Act::None;
                } else if pressed && next > 0.8 {
                    if next >= bite {
                        self.act = Act::Reel { t: 0.0, at };
                    } else {
                        self.act = Act::None;
                        self.message = Some(("ZU FRÜH!".to_string(), 1.2));
                    }
                }
            }
            Act::Reel { t, at } => {
                let next = t + dt;
                let hand = p.pos + Vec3::Y * 1.2;
                self.act = if next < 0.8 { Act::Reel { t: next, at: at + (hand - at) * (4.0 * dt) } } else { Act::None };
                if next >= 0.8 {
                    self.caught();
                }
            }
            Act::Camp { job, camp, t } => {
                let next = t + dt;
                let (long, ready) = match job { Job::Ring => (2.6, 2.5), Job::Stack => (1.3, 0.7), Job::Kindle => (2.0, 1.7), Job::Grill => (1.1, 0.6), Job::Eat => (1.8, 1.4), Job::Boil => (1.3, 0.7), Job::Peel => (2.6, 2.0) };
                self.act = if next < long { Act::Camp { job, camp, t: next } } else { Act::None };
                let hit = t < ready && next >= ready;
                let c = &mut things.camps[camp];
                p.face = flat(c.pos - p.pos).normalize_or(p.face);
                match job {
                    Job::Ring => {
                        let n = ((next / ready * RING as f32) as u32).min(RING);
                        if n > c.stones {
                            c.stones = n;
                            self.noises.push(Noise::Crack);
                        }
                    }
                    Job::Stack if hit => {
                        self.wood -= LOGS;
                        c.wood = true;
                        self.noises.push(Noise::Crack);
                    }
                    Job::Kindle => {
                        if (t / 0.4) as i32 != (next / 0.4) as i32 && next < ready {
                            self.sparks = Some((c.pos + Vec3::Y * 0.25, true));
                        }
                        if hit {
                            c.burn = BURN;
                            self.message = Some(("DAS FEUER BRENNT!".to_string(), 1.8));
                        }
                    }
                    Job::Grill if hit => {
                        self.fish -= 1;
                        c.fish = Some(0.0);
                        c.rack = if self.grate && !(self.tool == Tool::Stick && self.sticks > 0) { Rack::Grate } else { Rack::Stick };
                        if c.rack == Rack::Stick {
                            self.sticks -= 1;
                        }
                        self.noises.push(Noise::Fizz);
                    }
                    Job::Boil if hit => {
                        let n = self.eggs.min(crate::hen::KETTLE);
                        self.eggs -= n;
                        c.pot = Some((n, 0.0));
                        self.noises.push(Noise::Plosh);
                    }
                    Job::Peel => {
                        // Erst salzen, dann hineinbeißen
                        if t == 0.0 {
                            self.salted = self.salt > 0;
                            self.noises.push(Noise::Crack);
                        }
                        if self.salted && t < 0.9 && next >= 0.9 {
                            self.salt -= 1;
                        }
                        if hit {
                            c.pot = c.pot.filter(|q| q.0 > 1).map(|q| (q.0 - 1, q.1));
                            self.boiled += 1;
                            self.points += if self.salted { 25 } else { 10 };
                            self.noises.push(Noise::Found);
                            self.message = Some((if self.salted { "LECKER, MIT SALZ! +25" } else { "ETWAS FAD. MIT SALZ SCHMECKT ES BESSER. +10" }.to_string(), 2.6));
                        }
                    }
                    Job::Eat => {
                        c.fish = None;
                        if hit {
                            self.meals += 1;
                            self.points += 20;
                            self.noises.push(Noise::Found);
                            self.message = Some(("LECKER! +20".to_string(), 2.2));
                        }
                    }
                    _ => {}
                }
            }
            Act::Hack { t } => {
                let next = t + dt;
                self.act = Act::Hack { t: next };
                let near = things.thicket.as_ref().is_some_and(|q| q.reach(p.pos, p.face));
                if t < IMPACT && next >= IMPACT && near && let Some(q) = &mut things.thicket {
                    q.hits += 1;
                    self.leaves = Some(p.pos + vec3(p.face.x, 1.2, p.face.y));
                    self.noises.push(Noise::Rustle);
                    self.noises.push(Noise::Crack);
                    if q.hits >= crate::things::HACKS {
                        self.points += 10;
                        self.message = Some(("DER WEG IST FREI! +10".to_string(), 2.6));
                        things.refresh();
                    }
                }
                if next >= SWING {
                    self.act = if input.act && near { Act::Hack { t: 0.0 } } else { Act::None };
                }
            }
            Act::Aim { t } => {
                let at = crate::archery::sight(p, things, t);
                if p.state != State::Ground {
                    self.act = Act::None;
                } else if !input.act && t > crate::archery::DRAW {
                    let from = p.pos + vec3(p.face.x * 0.55, 1.18, p.face.y * 0.55);
                    things.loose(from, at);
                    self.noises.push(Noise::Pop);
                    self.bow_t = 0.4;
                    self.act = Act::None;
                } else {
                    self.act = Act::Aim { t: t + dt };
                    turn(p, input.dir, dt);
                }
            }
            Act::Sling { t } => {
                let at = crate::cans::sight(p, things, t);
                if p.state != State::Ground {
                    self.act = Act::None;
                } else if !input.act && t > crate::cans::DRAW {
                    things.sling(p.pos + vec3(p.face.x * 0.55, 1.30, p.face.y * 0.55), at);
                    self.noises.push(Noise::Pop);
                    self.sling_t = 0.3;
                    self.act = Act::None;
                } else {
                    self.act = Act::Sling { t: t + dt };
                    turn(p, input.dir, dt);
                }
            }
            Act::Scoop { at, t } => {
                let next = t + dt;
                self.act = if next < SCOOP.0 { Act::Scoop { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < SCOOP.1 && next >= SCOOP.1 {
                    self.mud = (self.mud + crate::mess::BALLS.1).min(crate::mess::BALLS.0);
                    self.tool = Tool::Mud;
                    self.noises.push(Noise::Splat);
                    self.dirt = Some((p.pos + vec3(p.face.x, 0.1, p.face.y) * 0.6, false));
                    self.message = Some(("SCHLAMM! WIRF IHN MIT AKTION.".to_string(), 2.0));
                }
            }
            Act::Muck { t } => {
                let next = t + dt;
                self.act = if next < MUCK.0 { Act::Muck { t: next } } else { Act::None };
                if t < MUCK.1 && next >= MUCK.1 && self.mud > 0 {
                    self.mud -= 1;
                    let d = p.face;
                    things.fling_mud(p.pos + vec3(d.x * 0.45, 1.5, d.y * 0.45), vec3(d.x * 15.0, 3.6, d.y * 15.0));
                }
            }
            Act::Wallow { mid, t } => {
                let next = t + dt;
                self.act = if next < WALLOW.2 { Act::Wallow { mid, t: next } } else { Act::None };
                p.vel = Vec3::ZERO;
                if next < WALLOW.0 {
                    let d = (mid - p.pos) * (6.0 * dt);
                    p.pos += vec3(d.x, 0.0, d.z);
                } else if next < WALLOW.1 {
                    // Eine halbe Drehung zur einen, eine ganze zurück, wieder in die Mitte
                    let long = WALLOW.1 - WALLOW.0;
                    let was = p.spin;
                    p.spin = std::f32::consts::PI * ((next - WALLOW.0) / long * std::f32::consts::TAU).sin();
                    let roll = (p.spin - was) * 0.25;
                    p.pos += vec3(p.face.y, 0.0, -p.face.x) * roll;
                } else {
                    p.spin = 0.0;
                    p.pos += vec3(p.face.x, 0.0, p.face.y) * 1.3 * dt;
                }
                p.pos.y = w.height(p.pos.x, p.pos.z);
                if (t / 0.45) as i32 != (next / 0.45) as i32 && next < WALLOW.1 {
                    self.noises.push(Noise::Splat);
                    self.dirt = Some((p.pos + Vec3::Y * 0.1, true));
                }
                if t < 1.1 && next >= 1.1 && !p.muddy {
                    p.muddy = true;
                    self.points += 10;
                    self.message = Some(("HERRLICH, SCHLAMM! +10".to_string(), 2.4));
                }
            }
            Act::Harvest { tree, at, t } => {
                let next = t + dt;
                self.act = if next < HARVEST.0 { Act::Harvest { tree, at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if (t / 0.3) as i32 != (next / 0.3) as i32 && next < HARVEST.1 {
                    self.leaves = Some(at + Vec3::Y * 2.3);
                }
                if t < HARVEST.1 && next >= HARVEST.1 && let Some(q) = w.harvest(tree) {
                    self.fruit += CROP;
                    self.points += 5;
                    self.noises.push(Noise::Found);
                    self.petals = Some(at + Vec3::Y * 2.2);
                    let name = ["ÄPFEL", "BIRNEN", "PFLAUMEN"][q.seed as usize % 3];
                    self.message = Some((format!("{CROP} {name} GEPFLÜCKT! +5"), 2.4));
                }
            }
            Act::Snack { t } => {
                let next = t + dt;
                self.act = if next < SNACK.0 { Act::Snack { t: next } } else { Act::None };
                if t < 0.5 && next >= 0.5 {
                    self.noises.push(Noise::Crack);
                }
                if t < SNACK.1 && next >= SNACK.1 && self.fruit > 0 {
                    self.fruit -= 1;
                    self.points += 2;
                    self.message = Some(("SAFTIG! +2".to_string(), 1.6));
                }
            }
            Act::Comb { at, t } => {
                let next = t + dt;
                self.act = if next < COMB.0 { Act::Comb { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if (t / 0.25) as i32 != (next / 0.25) as i32 && next < COMB.1 {
                    self.leaves = Some(at + Vec3::Y * 0.6);
                }
                if let Some(f) = things.falling.iter_mut().find(|f| f.reach(w, p.pos).is_some()) {
                    // Solange jemand darin wühlt, verschwindet er nicht
                    f.rest = f.rest.max(2.5);
                    if t < COMB.1 && next >= COMB.1 {
                        f.searched = true;
                        self.comb(at);
                    }
                }
            }
            Act::Craft { t } => {
                let next = t + dt;
                self.act = if next < CRAFT { Act::Craft { t: next } } else { Act::None };
                if t < 0.4 && next >= 0.4 {
                    self.noises.push(Noise::Saw);
                }
                if next >= CRAFT {
                    (self.fork, self.band, self.sling) = (false, false, true);
                    self.tool = Tool::Sling;
                    self.points += 10;
                    self.noises.push(Noise::Found);
                    self.message = Some(("ZWILLE GEBAUT! AUF ZU DEN DOSEN! +10".to_string(), 3.2));
                }
            }
            Act::Fuse { at, t } => {
                let next = t + dt;
                self.act = if next < FUSE.0 { Act::Fuse { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < FUSE.1 && next >= FUSE.1 && let Some(q) = things.pats.iter_mut().find(|q| q.pos == at) {
                    q.fuse = Some(crate::mess::FUSE);
                    self.bangers -= 1;
                    self.matches -= 1;
                    self.noises.push(Noise::Fizz);
                    self.message = Some(("SCHNELL WEG HIER!".to_string(), 1.6));
                }
            }
            Act::Take { at, t } => {
                let next = t + dt;
                self.act = if next < TAKE.0 { Act::Take { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < TAKE.1 && next >= TAKE.1 {
                    // Hier liegt immer etwas
                    self.caches += 1;
                    let luck = hash((at.x * 10.0) as i32, (at.z * 10.0) as i32, 93);
                    let at = at + Vec3::Y * 0.3;
                    if !self.extra(luck, at) {
                        self.loot(if luck.is_multiple_of(3) { Loot::Can } else { Loot::Gold }, luck, at);
                    }
                }
            }
            Act::Carve { reed, at, t } => {
                let next = t + dt;
                self.act = if next < CARVE { Act::Carve { reed, at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < 0.9 && next >= 0.9 {
                    w.pick(reed);
                    self.leaves = Some(at + Vec3::Y * 0.6);
                    self.noises.push(Noise::Saw);
                }
                if next >= CARVE {
                    self.flute = true;
                    self.tool = Tool::Flute;
                    self.points += 10;
                    self.noises.push(Noise::Found);
                    self.message = Some(("SCHILFFLÖTE GESCHNITZT! +10".to_string(), 3.0));
                }
            }
            Act::Flute { t } => {
                let next = t + dt;
                self.act = if next < TUNE { Act::Flute { t: next } } else { Act::None };
                if let Some(q) = things.goat.as_mut().filter(|q| q.follows()) {
                    // Sie tanzt mit
                    if (t / 0.55) as i32 != (next / 0.55) as i32 {
                        q.hop();
                    }
                } else if next >= TUNE && let Some(q) = crate::goat::Goat::called(w, p.pos, p.face) {
                    things.goat = Some(q);
                    self.message = Some(("EINE ZIEGE HAT DICH GEHÖRT!".to_string(), 3.0));
                }
            }
            Act::Feed { t } => {
                let next = t + dt;
                self.act = if next < FEED { Act::Feed { t: next } } else { Act::None };
                if let Some(q) = &mut things.goat {
                    p.face = flat(q.pos - p.pos).normalize_or(p.face);
                    if t < 0.4 && next >= 0.4 && self.salt > 0 {
                        q.mood = crate::goat::Mood::Lick(0.0);
                        self.salt -= 1;
                        self.points += 15;
                        self.noises.push(Noise::Bleat);
                        self.message = Some(("DIE ZIEGE IST ZUFRIEDEN! +15".to_string(), 3.0));
                    }
                }
            }
            Act::Angel { t } => {
                let next = t + dt;
                let over = |a: f32| t < a && next >= a;
                self.act = if next < ANGEL.2 { Act::Angel { t: next } } else { Act::None };
                p.vel = Vec3::ZERO;
                if let Some(m) = &mut things.meadow {
                    if over(ANGEL.0) {
                        m.press(p.pos, p.face, false);
                        self.petals = Some(p.pos + Vec3::Y * 0.3);
                        self.noises.push(Noise::Splat);
                    }
                    if over(ANGEL.0 + 0.9) {
                        m.press(p.pos, p.face, true);
                    }
                    if over(ANGEL.1) {
                        m.finish();
                        self.angels += 1;
                        self.points += 10;
                        self.message = Some(("BLÜMCHENENGEL! +10".to_string(), 2.4));
                    }
                }
                if [0.7, 1.4, 2.1].into_iter().any(|k| over(ANGEL.0 + k)) {
                    self.noises.push(Noise::Rustle);
                }
                if next > ANGEL.1 {
                    // Über die Füße aufstehen und aus dem Abdruck treten
                    p.pos.x += p.face.x * 1.9 * dt;
                    p.pos.z += p.face.y * 1.9 * dt;
                    p.pos.y = w.height(p.pos.x, p.pos.z);
                }
            }
            Act::Drink { t } => {
                let next = t + dt;
                self.act = if next < DRINK.0 { Act::Drink { t: next } } else { Act::None };
                if t < DRINK.1 && next >= DRINK.1 && self.drinks > 0 {
                    self.drinks -= 1;
                    p.flight = FLIGHT;
                    self.noises.push(Noise::Found);
                    self.petals = Some(p.pos + Vec3::Y * 1.4);
                    self.message = Some(("DU KANNST FLIEGEN!".to_string(), 2.6));
                }
                if next >= DRINK.0 && p.flight > 0.0 && p.state == State::Ground {
                    p.take_off();
                }
            }
            Act::Coin { at, t } => {
                let next = t + dt;
                self.act = if next < COIN.0 { Act::Coin { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < COIN.1 && next >= COIN.1 && self.coins > 0 {
                    self.coins -= 1;
                    self.next_song();
                    self.noises.push(Noise::Coin);
                    self.petals = Some(at + Vec3::Y * 1.3);
                }
            }
            Act::Walkman { t } => {
                let next = t + dt;
                self.act = if next < WALKMAN.0 { Act::Walkman { t: next } } else { Act::None };
                if t < WALKMAN.1 && next >= WALKMAN.1 {
                    self.next_song();
                    self.noises.push(Noise::Pop);
                }
            }
            Act::Light { at, t } => {
                let next = t + dt;
                self.act = if next < LIGHT.0 { Act::Light { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < LIGHT.1 && next >= LIGHT.1 {
                    self.rockets -= 1;
                    self.matches -= 1;
                    self.points += 10;
                    self.lit = Some((at, p.face));
                    self.message = Some(("FEUERWERK! +10".to_string(), 2.2));
                }
            }
            Act::Click { t } => self.act = if t + dt < CLICK.0 { Act::Click { t: t + dt } } else { Act::None },
            Act::Pick { flower, at, t } => {
                let next = t + dt;
                self.act = if next < PICK { Act::Pick { flower, at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < PLUCK && next >= PLUCK && w.pick(flower) {
                    self.flowers += 1;
                    self.petals = Some(at + Vec3::Y * 0.4);
                }
            }
            Act::Fun { fun, t } => {
                self.act = match self.have_fun(fun, t, p, things, w, input) {
                    Some(fun) => Act::Fun { fun, t: t + dt },
                    None => Act::None,
                };
            }
            Act::Smash { on, club, t } => {
                let next = t + dt;
                self.act = Act::Smash { on, club, t: next };
                if t < SMASH.1 && next >= SMASH.1 {
                    self.strike(on, club, p, things, w);
                }
                if next >= SMASH.0 {
                    let up = match on {
                        On::Wall(i) => !things.walls[i].down(),
                        // Die nächste Kiste bekommt einen eigenen Tastendruck
                        On::Crate(i) => things.crates.get(i).is_some_and(|c| c.hits > 0),
                        _ => true,
                    };
                    self.act = if input.act && up { Act::Smash { on, club, t: 0.0 } } else { Act::None };
                }
            }
            Act::Saw { bridge, t } => {
                let next = t + dt;
                self.act = Act::Saw { bridge, t: next };
                let b = &mut things.bridges[bridge];
                let at = b.a + (b.b - b.a) * (b.cut / b.length()) + Vec3::Y * 0.1;
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t == 0.0 {
                    self.noises.push(Noise::Saw);
                }
                if (t / 0.19) as i32 != (next / 0.19) as i32 {
                    self.sparks = Some((at, false));
                }
                if next >= SAW {
                    b.cuts += 1;
                    let broken = b.broken();
                    if broken {
                        let (frame, l) = (b.frame(), b.length());
                        let rot = Quat::from_mat4(&frame);
                        let parts: Vec<f32> = b.planks().filter(|(_, stays)| !stays).map(|(s, _)| s).collect();
                        for s in parts {
                            let q = frame.transform_point3(vec3(0.0, 0.05, s));
                            things.shatter(q, vec3(0.75, 0.03, 0.135), rot, q + Vec3::Y, true);
                        }
                        debug_assert!(l > 0.0);
                        self.sawn += 1;
                        self.points += 10;
                        self.noises.push(Noise::Crash);
                        self.message = Some(("BRÜCKE ZERSÄGT! +10".to_string(), 2.2));
                    }
                    self.act = if input.act && !broken { Act::Saw { bridge, t: 0.0 } } else { Act::None };
                }
            }
            Act::Spray { on, mid, n, mut aim, mut free, t } => {
                let d = -n;
                let right = vec2(-d.y, d.x);
                aim += vec2(input.dir.dot(right), input.dir.dot(d)) * SPRAY.0 * dt;
                // Die Figur steht links neben dem Fadenkreuz und geht mit
                let here = flat(p.pos - mid);
                let along = here.dot(right);
                aim.x = aim.x.clamp(along - 0.5, along + 1.7);
                aim.y = aim.y.clamp(p.pos.y + 0.12 - mid.y, p.pos.y + 2.35 - mid.y);
                let off = vec2(aim.x - 0.62 - along, 0.95 - here.dot(n));
                let go = right * off.x + n * off.y;
                input.dir = if go.length() > 0.16 { go.clamp_length_max(0.45) } else { Vec2::ZERO };
                p.face = (d + right * 0.35).normalize();
                free |= !input.act;
                let side = |v: Vec2| vec3(v.x, 0.0, v.y);
                let q = mid + side(right) * aim.x + Vec3::Y * aim.y;
                let hit = things.trace(w, q + side(n) * 0.8, q - side(n) * 0.8, Some(on)).filter(|c| flat(c.n).dot(n) > if matches!(on, On::Plant(_)) { 0.0 } else { 0.25 });
                self.sight = Some(hit.map_or(q, |c| c.at));
                let mut over = false;
                match hit.filter(|_| input.act && free) {
                    Some(c) => {
                        let far = self.stroke.map(|q| q.distance(c.at));
                        if far.is_none_or(|l| l > 0.045) {
                            // Über Kanten hinweg beginnt ein neuer Strich
                            let last = self.stroke.filter(|_| far.is_some_and(|l| l < 0.22));
                            things.spray(&c, last, self.color, SPRAY.1);
                            let l = last.map_or(0.06, |q| q.distance(c.at));
                            self.stroke = Some(c.at);
                            let dot = vec2(flat(c.at - mid).dot(right), c.at.y - mid.y);
                            match self.marks.last_mut().filter(|_| last.is_some()) {
                                Some(m) => m.push(dot),
                                None => self.marks.push(vec![dot]),
                            }
                            self.drawn += l;
                            self.drip += l;
                            if self.drip > SPRAY.2 {
                                self.drip = 0.0;
                                self.spray -= 1;
                                if self.spray == 0 {
                                    over = true;
                                    self.message = Some(("DIE DOSE IST LEER.".to_string(), 2.0));
                                }
                            }
                        }
                        if (t / 0.3) as i32 != ((t + dt) / 0.3) as i32 {
                            self.noises.push(Noise::Hiss);
                        }
                    }
                    None => self.stroke = None,
                }
                if input.toss && free && self.stroke.is_none() && !over && t > 0.4 && let Some(c) = hit.or_else(|| things.trace(w, mid + side(n) * 0.8, mid - side(n) * 0.8, Some(on))) {
                    // Fertiges Motiv, das auf die Fläche passt
                    let art = SPLATS + (self.tags as usize + self.spray as usize * 3) % TAGS;
                    let high = if matches!(on, On::Plant(_) | On::Crate(_)) { 0.32 } else { 0.55 };
                    // Auf flachen Felsen liegt es schräg oder ganz auf
                    let half = vec2(high * 1.5, high);
                    if [-side(n), -(side(n) + c.n).normalize_or(c.n), -c.n].into_iter().any(|d| things.stamp(w, &c, d, half, art, 14)) {
                        self.noises.push(Noise::Hiss);
                        self.drawn += 1.5;
                        self.spray -= 1;
                        over = true;
                    }
                }
                self.act = Act::Spray { on, mid, n, aim, free, t: t + dt };
                if self.stroke.is_none() && self.marks.len() < 9 && matches!(on, On::Wall(_) | On::Ground | On::Build) && crate::den::is_cross(&self.marks) {
                    // Erst wenn der Strich fertig ist
                    self.portal = true;
                    self.petals = Some(q);
                    self.noises.push(Noise::Whistle);
                    self.message = Some(("DAS X LEUCHTET!".to_string(), 2.0));
                    over = true;
                }
                if over || input.jump || p.state != State::Ground {
                    input.jump = false;
                    if self.drawn > 1.0 {
                        self.tags += 1;
                        self.points += 5;
                        if self.message.is_none() {
                            self.message = Some(("DEIN TAG! +5".to_string(), 2.0));
                        }
                    }
                    self.stroke = None;
                    self.marks.clear();
                    self.act = Act::None;
                }
                (input.toss, input.run) = (false, false);
            }
            Act::Nibble { at, t } => {
                let next = t + dt;
                self.act = if next < NIBBLE.0 { Act::Nibble { at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < 1.0 && next >= 1.0 {
                    self.noises.push(Noise::Crack);
                }
                if t < NIBBLE.1 && next >= NIBBLE.1 && let Some(kind) = things.eat_fungus(at) {
                    p.trip = Some(crate::fungus::Trip { kind, left: kind.time() });
                    self.points += 5;
                    self.message = Some((kind.news().to_string(), 2.8));
                    self.act = Act::None;
                }
            }
            Act::Bomb { t } => {
                let sill = things.forest.as_ref().and_then(|f| f.sill(p.pos, p.face));
                turn(p, input.dir, dt);
                match sill {
                    _ if p.state != State::Ground => self.act = Act::None,
                    Some(from) if !input.act && t > 0.12 => {
                        things.drop_bomb(from, p.face, t);
                        self.noises.push(Noise::Rustle);
                        self.sling_t = 0.0;
                        self.act = Act::None;
                    }
                    None if !input.act => self.act = Act::None,
                    _ => self.act = Act::Bomb { t: t + dt },
                }
            }
            Act::Search { bush, at, t } => {
                let next = t + dt;
                self.act = if next < SEARCH.0 { Act::Search { bush, at, t: next } } else { Act::None };
                p.face = flat(at - p.pos).normalize_or(p.face);
                if (t / 0.2) as i32 != (next / 0.2) as i32 && next < SEARCH.1 {
                    self.leaves = Some(at + Vec3::Y * 0.6);
                }
                if t < SEARCH.1 && next >= SEARCH.1 && w.search(bush) {
                    self.searched += 1;
                    self.no_drink += 1;
                    self.no_stick += 1;
                    let luck = hash(bush.0 * 64 + bush.2 as i32, bush.1, 88);
                    if !self.saw && (luck.is_multiple_of(4) || self.searched >= NO_SAW) {
                        self.saw = true;
                        self.noises.push(Noise::Found);
                        self.petals = Some(at + Vec3::Y * 0.7);
                        self.message = Some(("SÄGE GEFUNDEN!".to_string(), 2.6));
                    } else if self.tinder(luck, at + Vec3::Y * 0.7) {
                        // Schon gemeldet
                    } else if self.no_drink < NO_DRINK && self.bush_loot(luck, at + Vec3::Y * 0.7) {
                        // Was sonst vergraben ist, steckt auch mal im Gebüsch
                    } else if (luck >> 8).is_multiple_of(4) || self.no_drink >= NO_DRINK {
                        self.no_drink = 0;
                        self.drinks += 1;
                        self.noises.push(Noise::Found);
                        self.petals = Some(at + Vec3::Y * 0.7);
                        self.message = Some(("ENERGYDRINK GEFUNDEN!".to_string(), 2.6));
                    } else if (luck >> 11).is_multiple_of(3) || self.no_stick >= NO_STICK {
                        self.no_stick = 0;
                        self.sticks += 1;
                        self.noises.push(Noise::Found);
                        self.message = Some(("STOCK GEFUNDEN!".to_string(), 2.2));
                    } else if luck % 7 == 3 {
                        self.ducks += 1;
                        self.found += 1;
                        self.noises.push(Noise::Squeak);
                        self.message = Some(("EINE ENTE IM BUSCH!".to_string(), 2.2));
                    } else {
                        self.message = Some(("NICHTS DRIN".to_string(), 1.0));
                    }
                }
            }
            Act::Chop { tree, t } => {
                let next = t + dt;
                self.act = Act::Chop { tree, t: next };
                let found = w.tree_near(p.pos, p.face).filter(|(id, _)| *id == tree);
                if let Some((_, at)) = found {
                    p.face = flat(at - p.pos).normalize_or(p.face);
                    if t < IMPACT && next >= IMPACT {
                        self.chip = Some(at + Vec3::Y * 0.8 - vec3(p.face.x, 0.0, p.face.y) * 0.3);
                        if let Some(trunk) = w.chop(tree) {
                            things.strip(trunk.pos);
                            things.fell(trunk, Vec2::from_angle(0.7).rotate(p.face));
                            self.felled += 1;
                        }
                    }
                }
                if next >= SWING {
                    // Taste halten = weiterhacken
                    self.act = if input.act && found.is_some() { Act::Chop { tree, t: 0.0 } } else { Act::None };
                }
            }
            Act::Putt { id, t, drive } => {
                let Some(ball) = things.ball(id).map(|b| b.pos) else {
                    self.act = Act::None;
                    return;
                };
                if released {
                    let v = self.launch(w, p, things);
                    if let Some(b) = things.ball_mut(id) {
                        b.vel = v;
                        b.from = flat(b.pos);
                        self.lie = None;
                        if !drive && let Some(s) = w.golf().find(|s| s.felt(b.from).is_some()) {
                            self.strokes = if s.spot().distance(b.from) < 0.5 { 1 } else { self.strokes + 1 };
                            self.lie = Some((id, b.pos));
                        } else {
                            self.strokes = 0;
                        }
                    }
                    if drive {
                        self.shot = Some((id, flat(ball)));
                    }
                    self.drove = drive;
                    self.act = Act::None;
                    self.swing_putt = 0.45;
                } else {
                    // Sprungtaste wechselt beim Zielen den Schläger
                    let drive = drive ^ input.jump;
                    self.act = Act::Putt { id, t: if input.jump { 0.0 } else { t + dt }, drive };
                    turn(p, input.dir, dt);
                    // Hinter dem Ball aufstellen
                    let want = flat(ball) - p.face * 0.35 - side(p.face) * 0.5;
                    let d = (want - flat(p.pos)) * (12.0 * dt).min(1.0);
                    p.pos.x += d.x;
                    p.pos.z += d.y;
                }
            }
            Act::Carry { id, t } => {
                if !matches!(p.state, State::Ground | State::Air) || things.ball(id).is_none() {
                    self.drop(things, id);
                } else if t > 0.0 && released {
                    let v = self.launch(w, p, things);
                    if let Some(b) = things.ball_mut(id) {
                        b.held = false;
                        b.pos = Self::throw_from(p);
                        b.vel = v;
                        b.from = flat(p.pos);
                        b.cooldown = 0.6;
                    }
                    self.act = Act::None;
                    self.swing_throw = 0.45;
                } else if t > 0.0 || pressed {
                    if t == 0.0
                        && let Some(goal) = self.target(w, flat(p.pos), p.face, Kind::Basket, 14.0, 1.0) {
                            p.face = (goal - flat(p.pos)).normalize();
                        }
                    self.act = Act::Carry { id, t: t + dt };
                    turn(p, input.dir, dt);
                }
            }
            _ => {}
        }
        self.bow_t = (self.bow_t - dt).max(0.0);
        self.sling_t = (self.sling_t - dt).max(0.0);
        self.sight = match self.act {
            Act::Aim { t } => Some(crate::archery::sight(p, things, t)),
            Act::Sling { t } => Some(crate::cans::sight(p, things, t)),
            Act::Bomb { t } => things.forest.as_ref().and_then(|f| f.sill(p.pos, p.face)).map(|q| crate::canopy::falls(w, q, p.face, t)),
            Act::Spray { .. } | Act::Fun { .. } => self.sight,
            _ => None,
        };
        if !matches!(self.act, Act::Wallow { .. }) {
            p.spin = 0.0;
        }
        p.lie = match self.act {
            Act::Angel { t } => crate::world::smooth(0.05, ANGEL.0, t) * (1.0 - crate::world::smooth(ANGEL.1, ANGEL.2 - 0.05, t)),
            Act::Wallow { t, .. } => crate::world::smooth(0.05, WALLOW.0, t) * (1.0 - crate::world::smooth(WALLOW.1, WALLOW.2 - 0.05, t)),
            _ => 0.0,
        };
        p.gesture = match self.act {
            Act::Hack { t } => Gesture::Hack(t / SWING),
            Act::Aim { t } => Gesture::Bow((t / crate::archery::DRAW).min(1.0)),
            _ if self.bow_t > 0.0 => Gesture::Bow(-self.bow_t),
            Act::Take { t, .. } => Gesture::Work(t / TAKE.0),
            Act::Carve { t, .. } => Gesture::Carve(t / CARVE),
            Act::Flute { t } => Gesture::Flute(t / TUNE),
            Act::Feed { t } => Gesture::Feed(t / FEED),
            Act::Sling { t } => Gesture::Sling((t / crate::cans::DRAW).min(1.0)),
            _ if self.sling_t > 0.0 => Gesture::Sling(-self.sling_t),
            Act::None if self.grab_t > 0.0 && p.state == State::Air => Gesture::Grab,
            Act::None if self.munch_t > 0.0 && matches!(p.state, State::Air | State::Ground) => Gesture::Munch(1.0 - self.munch_t / crate::cherry::MUNCH),
            Act::None if let Some((t, pie)) = self.fling && p.state == State::Ground => Gesture::Pie(1.0 - 0.58 * t / crate::booth::FLING, pie),
            Act::None if self.spat_t > 0.0 && p.state == State::Ground => Gesture::Spit(-1.0 + self.spat_t / crate::cherry::RECOIL),
            Act::Scoop { t, .. } => Gesture::Work(t / SCOOP.0),
            Act::Muck { t } => Gesture::Muck(t / MUCK.0),
            Act::Wallow { t, .. } if t < WALLOW.1 + 0.2 => Gesture::Angel(0.35 + 0.3 * (t * 7.0).sin()),
            Act::Harvest { t, .. } => Gesture::Harvest(t / HARVEST.0),
            Act::Snack { t } => Gesture::Snack(t / SNACK.0),
            Act::Comb { t, .. } => Gesture::Search(t / COMB.0),
            Act::Craft { t } => Gesture::Craft(t / CRAFT),
            Act::Fuse { t, .. } => Gesture::Light(t / FUSE.0),
            // Dreimal mit Armen und Beinen wedeln
            Act::Angel { t } if t < ANGEL.1 + 0.2 => Gesture::Angel(0.5 - 0.5 * ((t - ANGEL.0).clamp(0.0, 2.7) / 0.9 * std::f32::consts::TAU).cos()),
            Act::Putt { drive: true, .. } => Gesture::Drive(self.charging().unwrap_or(0.0) * 0.49),
            Act::Putt { .. } => Gesture::Putt(self.charging().unwrap_or(0.0) * 0.49),
            Act::Carry { t, .. } if t > 0.0 => Gesture::Throw((t * 2.0).min(0.49)),
            Act::Chop { t, .. } => Gesture::Chop(t / SWING),
            Act::Pick { t, .. } => Gesture::Pick(t / PICK),
            Act::Dig { t, .. } => Gesture::Dig(t / DIG.0),
            Act::Fun { fun: fun @ crate::fun::Fun::Scoop(_), t } => crate::bait::gesture(fun, t, self.netted),
            Act::Fun { fun, t } => fun.gesture(t),
            Act::Smash { club: Club::Hammer, t, .. } => Gesture::Hammer(t / SMASH.0),
            Act::Smash { t, .. } => Gesture::Bat(t / SMASH.0),
            Act::Saw { t, .. } => Gesture::Saw(t / SAW),
            Act::Spray { t, .. } => Gesture::Spray(if self.stroke.is_some() { 0.2 + 0.6 * (t * 0.5).fract() } else { 0.2 }),
            Act::Bomb { t } => Gesture::Bomb((t / 0.4).min(1.0)),
            Act::Nibble { t, .. } => Gesture::Nibble(t / NIBBLE.0),
            Act::None if p.magic(Magic::Eyes) && p.state == State::Ground && p.trip.is_some_and(|t| t.left > 0.5) => Gesture::Lotus(p.trip.map_or(0.0, |t| t.left)),
            Act::Search { t, .. } => Gesture::Search(t / SEARCH.0),
            Act::Fling { t, .. } => Gesture::Fling(t / FLING.0),
            Act::Spear { t, .. } => Gesture::Spear(t),
            Act::Angle { t, .. } => Gesture::Angle(t),
            Act::Reel { .. } => Gesture::Angle(0.4),
            Act::Camp { job: Job::Eat, t, .. } => Gesture::Eat(t / 1.8),
            Act::Camp { job: Job::Peel, t, .. } => Gesture::Peel(t / 2.6, self.salted),
            Act::Camp { job, t, .. } => Gesture::Work(if matches!(job, Job::Ring | Job::Kindle) { 0.3 + 0.12 * (t * 9.0).sin() } else { t / 1.3 }),
            _ if self.tool == Tool::Harpoon && p.deep => Gesture::Spear(0.0),
            Act::Drink { t } => Gesture::Drink(t / DRINK.0),
            Act::Coin { t, .. } => Gesture::Coin(t / COIN.0),
            Act::Light { t, .. } => Gesture::Light(t / LIGHT.0),
            Act::Click { t } => Gesture::Click(t / CLICK.0),
            Act::Walkman { t } => Gesture::Walkman(t / WALKMAN.0),
            _ if self.swing_putt > 0.0 && self.drove => Gesture::Drive(1.0 - self.swing_putt / 0.9),
            _ if self.swing_putt > 0.0 => Gesture::Putt(1.0 - self.swing_putt / 0.9),
            _ if self.stone_t > 0.0 => Gesture::Stone(1.0 - self.stone_t / STONE.0),
            _ if self.gun_t > 0.0 || (self.gun && input.shoot && matches!(self.act, Act::None)) => Gesture::Shoot(1.0 - self.gun_t / RELOAD),
            _ if self.swing_throw > 0.0 => Gesture::Throw(1.0 - self.swing_throw / 0.9),
            _ => Gesture::None,
        };
        let busy = matches!(self.act, Act::Chop { .. } | Act::Pick { .. } | Act::Dig { .. } | Act::Smash { .. } | Act::Saw { .. } | Act::Search { .. } | Act::Fling { .. } | Act::Light { .. } | Act::Coin { .. } | Act::Drink { .. } | Act::Camp { .. } | Act::Angel { .. } | Act::Carve { .. } | Act::Flute { .. } | Act::Feed { .. } | Act::Hack { .. } | Act::Take { .. } | Act::Aim { .. })
            || matches!(self.act, Act::Nibble { .. } | Act::Bomb { .. } | Act::Sling { .. } | Act::Scoop { .. } | Act::Muck { .. } | Act::Wallow { .. } | Act::Harvest { .. } | Act::Snack { .. } | Act::Comb { .. } | Act::Craft { .. } | Act::Fuse { .. } | Act::Fun { .. });
        if busy || self.charging().is_some() || self.swing_putt > 0.1 || self.swing_throw > 0.1 {
            input.dir = Vec2::ZERO;
            input.jump = false;
        }
    }

    fn caught(&mut self) {
        self.fish += 1;
        self.points += 10;
        self.noises.push(Noise::Found);
        self.message = Some(("FISCH GEFANGEN! +10".to_string(), 2.0));
    }

    fn drop(&mut self, things: &mut Things, id: u32) {
        if let Some(b) = things.ball_mut(id) {
            b.held = false;
            b.vel = Vec3::ZERO;
            b.cooldown = 1.0;
        }
        self.act = Act::None;
    }

    /// Nach der Figur: getragenen Ball mitführen, beim Gehen dribbeln.
    pub fn carry(&self, p: &Player, things: &mut Things) {
        let Act::Carry { id, t } = self.act else { return };
        let Some(b) = things.ball_mut(id) else { return };
        let ahead = vec3(p.face.x, 0.0, p.face.y);
        let r = side(p.face);
        if t > 0.0 {
            b.pos = p.pos + ahead * 0.28 + Vec3::Y * (1.05 + 0.75 * smooth(0.0, 0.25, t));
        } else if p.speed() > 0.5 && p.state == State::Ground {
            let hop = (p.anim * if p.speed() > 5.0 { 1.0 } else { 1.7 }).sin().abs();
            b.pos = p.pos + ahead * 0.5 + vec3(r.x, 0.0, r.y) * 0.3 + Vec3::Y * (b.r + 0.75 * hop);
            b.rot = macroquad::math::Quat::from_rotation_x(p.anim * 3.0);
        } else {
            b.pos = p.pos + ahead * 0.34 + Vec3::Y * 0.95;
        }
        b.vel = Vec3::ZERO;
    }

    /// Lenkt einen Tritt leicht zum Tor, wenn es ungefähr in Schussrichtung steht.
    pub fn assist_kick(&self, w: &World, b: &mut Ball) {
        let v = flat(b.vel);
        if let Some(t) = self.target(w, flat(b.pos), v, Kind::Soccer, 17.0, 0.42) {
            let d = (t - flat(b.pos)).normalize() * v.length();
            b.vel = vec3(d.x, b.vel.y, d.y);
        }
    }

    /// Bälle mit Toren, Löchern und Körben: Treffer zählen, danach Ball zurücklegen.
    pub fn score(&mut self, w: &World, things: &mut Things, center: Vec3, dt: f32) -> Option<Vec3> {
        // Weite melden, sobald der abgeschlagene Ball liegen bleibt
        if let Some((id, from)) = self.shot {
            let mut say = |s: String| self.message = Some((s, 2.2));
            match things.ball_mut(id) {
                Some(b) if !b.scored => {
                    let far = flat(b.pos).distance(from);
                    let level = w.water(b.pos.x, b.pos.z);
                    let wet = w.height(b.pos.x, b.pos.z) < level && b.pos.y < level + b.r;
                    if wet && flat(b.vel).length() < 3.0 {
                        // Wasserhindernis: zurück an den Abschlagsort
                        b.pos = vec3(from.x, w.height(from.x, from.y) + b.r, from.y);
                        b.vel = Vec3::ZERO;
                        say(format!("INS WASSER! {} M", far as i32));
                        self.shot = None;
                    } else if b.vel == Vec3::ZERO {
                        let best = far > self.longest && far > 20.0;
                        self.longest = self.longest.max(far);
                        say(format!("WEITE {} M{}", far as i32, if best { " REKORD!" } else { "" }));
                        self.shot = None;
                    }
                }
                Some(_) => self.shot = None,
                None => {
                    say("BALL VERLOREN".to_string());
                    self.shot = None;
                }
            }
        }
        // Von der Bahn gesprungen: zurück an die alte Stelle, der Schlag zählt
        if let Some((id, at)) = self.lie
            && let Some(b) = things.ball_mut(id).filter(|b| b.vel == Vec3::ZERO && !b.scored) {
                if w.golf().all(|s| s.felt(flat(b.pos)).is_none()) {
                    b.pos = at;
                    self.message = Some(("IM AUS! NOCH EINMAL VON DER ALTEN STELLE.".to_string(), 2.4));
                }
                self.lie = None;
            }
        let mut hit = None;
        for s in w.sites_near(flat(center), 60.0) {
            for b in things.balls.iter_mut().filter(|b| !b.held && b.kind == s.kind) {
                if flat(b.pos).distance(s.target()) > 6.0 {
                    continue;
                }
                let scored = match s.kind {
                    Kind::Soccer => goal(&s, b),
                    Kind::Golf => hole(&s, b),
                    Kind::Basket => hoop(&s, b),
                };
                if scored && !b.scored {
                    b.scored = true;
                    b.reset = if s.kind == Kind::Golf { 1.2 } else { 2.5 };
                    let far = b.from.distance(s.target());
                    let (word, long) = match s.kind {
                        Kind::Soccer => ("TOR!", 12.0),
                        Kind::Golf => ("EINGELOCHT!", 9.0),
                        Kind::Basket => ("KORB!", 6.75),
                    };
                    let bonus = far > long;
                    let ace = s.kind == Kind::Golf && far > GREEN;
                    let word = if ace { "HOLE-IN-ONE!" } else { word };
                    let points = if ace { 50 } else if bonus { 15 } else { 10 };
                    self.hits[s.kind as usize] += 1;
                    if s.kind == Kind::Golf && self.strokes > 0 {
                        let n = std::mem::take(&mut self.strokes);
                        let points = if n == 1 { 30 } else if n <= s.plan().par { 20 } else { 10 };
                        self.points += points;
                        self.lie = None;
                        let fresh = self.courses >> s.course & 1 == 0;
                        self.courses |= 1 << s.course;
                        let done = self.courses.count_ones();
                        let text = if n == 1 { format!("HOLE-IN-ONE! +{points}") } else { format!("EINGELOCHT MIT {n} SCHLÄGEN! +{points}") };
                        self.message = Some((text, 2.6));
                        if fresh && done as usize == crate::minigolf::COURSES {
                            self.points += 100;
                            self.message = Some(("ALLE FÜNF MINIGOLFBAHNEN GESCHAFFT! +100".to_string(), 4.0));
                        } else if fresh {
                            self.message = Some((format!("BAHN {done} VON 5: {n} SCHLÄGE! +{points}"), 3.0));
                        }
                        hit = Some(b.pos);
                        continue;
                    }
                    self.points += points;
                    let text = format!("{word} +{points}{}", if bonus { " WEIT!" } else { "" });
                    self.message = Some((text, 2.2));
                    hit = Some(b.pos);
                }
                if b.scored && b.reset > 0.0 {
                    b.reset -= dt;
                    if b.reset <= 0.0 {
                        b.scored = false;
                        b.in_net = false;
                        let p = s.spot();
                        b.pos = vec3(p.x, w.height(p.x, p.y) + b.r + 0.6, p.y);
                        b.vel = Vec3::ZERO;
                        b.from = p;
                    }
                }
            }
        }
        hit
    }
}

fn turn(p: &mut Player, dir: Vec2, dt: f32) {
    if dir.length() > 0.2 {
        let a = p.face.angle_between(dir).clamp(-1.1 * dt, 1.1 * dt);
        p.face = Vec2::from_angle(a).rotate(p.face).normalize();
    }
}

/// Kugel gegen dünne Stange von `a` nach `c`.
fn bar(b: &mut Ball, a: Vec3, c: Vec3, thick: f32) {
    let ac = c - a;
    let t = ((b.pos - a).dot(ac) / ac.length_squared()).clamp(0.0, 1.0);
    let d = b.pos - (a + ac * t);
    let l = d.length();
    if l < b.r + thick && l > 1e-4 {
        b.pos += d / l * (b.r + thick - l);
        bounce(b, d / l, 0.6);
    }
}

fn goal(s: &Site, b: &mut Ball) -> bool {
    let (d, u) = (s.dir, side(s.dir));
    let base = s.target();
    let post = |k: f32, h: f32| vec3(base.x + u.x * k, s.h + h, base.y + u.y * k);
    let local = |p: Vec3| { let r = flat(p) - base; (r.dot(u), r.dot(d), p.y - s.h) };
    if !b.in_net {
        bar(b, post(-GOAL_HALF, 0.0), post(-GOAL_HALF, GOAL_HIGH), 0.06);
        bar(b, post(GOAL_HALF, 0.0), post(GOAL_HALF, GOAL_HIGH), 0.06);
        bar(b, post(-GOAL_HALF, GOAL_HIGH), post(GOAL_HALF, GOAL_HIGH), 0.06);
    }
    let (x, z, y) = local(b.pos);
    let (_, z0, _) = local(b.last);
    let within = x.abs() < GOAL_HALF && y < GOAL_HIGH && z > 0.0 && z < GOAL_DEEP;
    if within && !b.in_net {
        if z0 <= 0.02 {
            b.in_net = true;
        } else {
            // Von außen gegen das Netz
            b.pos = b.last;
            b.vel = vec3(b.vel.x * -0.3, b.vel.y, b.vel.z * -0.3);
        }
    }
    if b.in_net {
        if z < -b.r {
            b.in_net = false;
            return false;
        }
        // Netz fängt den Ball weich ab
        let cx = x.clamp(-GOAL_HALF + b.r, GOAL_HALF - b.r);
        let cz = z.min(GOAL_DEEP - b.r);
        let cy = y.min(GOAL_HIGH - b.r);
        if cx != x || cz != z || cy != y {
            let q = base + u * cx + d * cz;
            b.pos = vec3(q.x, s.h + cy, q.y);
            b.vel *= vec3(0.1, 0.5, 0.1);
        }
        return z > b.r;
    }
    false
}

pub fn hole(s: &Site, b: &mut Ball) -> bool {
    let d = s.target() - flat(b.pos);
    if b.scored {
        b.pos = vec3(s.target().x, s.cup() - 0.3, s.target().y);
        b.vel = Vec3::ZERO;
        return true;
    }
    d.length() < 0.24 && b.pos.y < s.cup() + 0.35 && flat(b.vel).length() < 4.5
}

fn hoop(s: &Site, b: &mut Ball) -> bool {
    let (d, u) = (s.dir, side(s.dir));
    let c = vec3(s.target().x, s.h + RING_H, s.target().y);
    let rel = b.pos - c;
    // Ring
    let f = flat(rel);
    if rel.y.abs() < b.r + 0.05 && f.length() > 0.05 {
        let n = f.normalize() * RING_R;
        let v = b.pos - (c + vec3(n.x, 0.0, n.y));
        let l = v.length();
        if l < b.r + 0.02 && l > 1e-4 {
            b.pos += v / l * (b.r + 0.02 - l);
            bounce(b, v / l, 0.45);
        }
    }
    // Brett
    let (x, z, y) = (f.dot(u), f.dot(d), rel.y - 0.35);
    if x.abs() < BOARD.x + b.r * 0.5 && y.abs() < BOARD.y + b.r * 0.5 && (z - BOARD.z).abs() < b.r + 0.03 {
        let front = flat(b.last - c).dot(d) < BOARD.z;
        let n = if front { -d } else { d };
        let push = b.r + 0.03 - (z - BOARD.z).abs();
        b.pos += vec3(n.x, 0.0, n.y) * push;
        bounce(b, vec3(n.x, 0.0, n.y), 0.55);
    }
    let pole = s.pole();
    bar(b, vec3(pole.x, s.h, pole.y), vec3(pole.x, s.h + RING_H, pole.y), 0.08);
    let through = b.last.y > c.y && b.pos.y <= c.y && flat(b.pos - c).length() < RING_R - b.r * 0.4;
    if through {
        b.vel *= vec3(0.25, 0.6, 0.25); // das Netz bremst
    }
    through
}
