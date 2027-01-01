//! Gegenstände der Figur: Auswahl, Bilder und die Inventarseite.

use crate::fishing::Job;
use crate::fun::Fun;
use crate::models::{self, Item};
use crate::sports::{Club, Offer, Sports};
use crate::lang::tr;
use crate::textures::{Canvas, Rgb};
use macroquad::math::{Quat, Vec3, vec3};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Tool {
    /// Nimmt, was gerade passt
    #[default]
    Hands,
    Stones,
    Spade,
    Axe,
    Golf,
    Hammer,
    Bat,
    Harpoon,
    Rod,
    Camp,
    Saw,
    Can,
    Gun,
    Duck,
    Fish,
    Wood,
    Grate,
    Stick,
    Coin,
    Drink,
    Remote,
    Rockets,
    Matches,
    Ski,
    Sled,
    Knife,
    Machete,
    Bow,
    Flute,
    Salt,
    Mud,
    Picker,
    Fruit,
    Fork,
    Band,
    Sling,
    Banger,
    Nuts,
    Icicle,
    Chisel,
    Cord,
    Walkman,
    Beans,
    Pot,
    Pail,
    Stool,
    Pits,
    Bowl,
    Rope,
    Egg,
    Feed,
    Net,
    Shells,
}

pub const TOOLS: [Tool; 53] = [
    Tool::Hands, Tool::Stones, Tool::Spade, Tool::Axe, Tool::Golf, Tool::Hammer, Tool::Bat, Tool::Harpoon, Tool::Rod, Tool::Camp, Tool::Saw, Tool::Can, Tool::Gun, Tool::Duck, Tool::Fish, Tool::Wood, Tool::Grate, Tool::Stick, Tool::Coin, Tool::Drink, Tool::Remote, Tool::Rockets, Tool::Matches, Tool::Ski, Tool::Sled, Tool::Knife, Tool::Machete, Tool::Bow, Tool::Flute, Tool::Salt,
    Tool::Mud, Tool::Picker, Tool::Fruit, Tool::Fork, Tool::Band, Tool::Sling, Tool::Banger, Tool::Nuts, Tool::Icicle, Tool::Chisel, Tool::Cord, Tool::Walkman, Tool::Beans, Tool::Pot, Tool::Pail, Tool::Stool, Tool::Pits, Tool::Bowl, Tool::Rope, Tool::Egg, Tool::Feed, Tool::Net, Tool::Shells,
];
const COLS: i32 = 10;

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Hands => "HÄNDE",
            Tool::Stones => "STEINE",
            Tool::Spade => "SPATEN",
            Tool::Axe => "AXT",
            Tool::Golf => "GOLFSCHLÄGER",
            Tool::Hammer => "HAMMER",
            Tool::Bat => "SCHLÄGER",
            Tool::Harpoon => "HARPUNE",
            Tool::Rod => "ANGEL",
            Tool::Camp => "FEUERSTELLE",
            Tool::Fish => "FISCH",
            Tool::Wood => "HOLZ",
            Tool::Grate => "GRILLROST",
            Tool::Stick => "STOCK",
            Tool::Saw => "SÄGE",
            Tool::Can => "SPRÜHDOSE",
            Tool::Gun => "PISTOLE",
            Tool::Duck => "ENTE",
            Tool::Coin => "GOLDMÜNZE",
            Tool::Drink => "ENERGYDRINK",
            Tool::Remote => "FERNBEDIENUNG",
            Tool::Rockets => "FEUERWERK",
            Tool::Matches => "ZÜNDHÖLZER",
            Tool::Ski => "SKI",
            Tool::Sled => "SCHLITTEN",
            Tool::Knife => "MESSER",
            Tool::Machete => "MACHETE",
            Tool::Bow => "BOGEN",
            Tool::Flute => "SCHILFFLÖTE",
            Tool::Salt => "SALZ",
            Tool::Mud => "SCHLAMM",
            Tool::Picker => "OBSTPFLÜCKER",
            Tool::Fruit => "OBST",
            Tool::Fork => "ASTGABEL",
            Tool::Band => "GUMMIBAND",
            Tool::Sling => "ZWILLE",
            Tool::Banger => "BÖLLER",
            Tool::Nuts => "NÜSSE",
            Tool::Icicle => "EISZAPFEN",
            Tool::Chisel => "MEISSEL",
            Tool::Cord => "GUMMISEIL",
            Tool::Walkman => "WALKMAN",
            Tool::Beans => "ZAUBERBOHNEN",
            Tool::Pot => "GIESSKANNE",
            Tool::Pail => "EIMER",
            Tool::Stool => "MELKSCHEMEL",
            Tool::Pits => "KIRSCHKERNE",
            Tool::Bowl => "SCHÜSSEL",
            Tool::Rope => "KLETTERSEIL",
            Tool::Egg => "EIER",
            Tool::Feed => "FISCHFUTTER",
            Tool::Net => "KESCHER",
            Tool::Shells => "PATRONEN",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Tool::Hands => "NIMMT VON SELBST, WAS GERADE PASST.",
            Tool::Stones => "WIRFT STEINE, SO VIELE DU WILLST.",
            Tool::Spade => "GRÄBT NACH MÜNZEN UND ANDEREN FUNDEN.",
            Tool::Axe => "FÄLLT BÄUME.",
            Tool::Golf => "FÜR GOLFBÄLLE, NAH UND WEIT.",
            Tool::Hammer => "FÜR ROTE MAUERN UND AUTOWRACKS.",
            Tool::Bat => "FÜR AUTOWRACKS.",
            Tool::Harpoon => "FÄNGT FISCHE BEIM TAUCHEN.",
            Tool::Rod => "ZUM ANGELN VOM BOOT AUS ODER AM EISLOCH.",
            Tool::Camp => "LEGT EINEN STEINKREIS FÜR EIN LAGERFEUER.",
            Tool::Fish => "ÜBER DEM LAGERFEUER GRILLEN.",
            Tool::Wood => "DREI SCHEITE REICHEN FÜR EIN FEUER.",
            Tool::Grate => "ÜBER DEM FEUER GART DARAUF DER FISCH.",
            Tool::Stick => "SPIESST EINEN FISCH AUF UND HÄLT IHN INS FEUER.",
            Tool::Saw => "ZERSÄGT HOLZBRÜCKEN.",
            Tool::Can => "BESPRÜHT MAUERN UND FELSEN.",
            Tool::Gun => "VERSCHIESST FARBKUGELN.",
            Tool::Duck => "SCHWIMMT IM SEE ODER FLIEGT GEGEN WÄNDE.",
            Tool::Coin => "WECHSELT AN DER JUKEBOX DIE MUSIK.",
            Tool::Drink => "TRINKEN UND LOSFLIEGEN.",
            Tool::Remote => "ÖFFNET UND SCHLIESST DIE GARAGE.",
            Tool::Rockets => "BRAUCHT ZÜNDHÖLZER.",
            Tool::Matches => "ZÜNDEN DAS FEUERWERK AN.",
            Tool::Ski => "ANSCHNALLEN UND DEN BERG HINUNTER.",
            Tool::Sled => "DRAUFSETZEN UND INS TAL RODELN.",
            Tool::Knife => "SCHNITZT AUS SCHILF EINE FLÖTE.",
            Tool::Machete => "SCHLÄGT EINEN WEG DURCHS DICKICHT.",
            Tool::Bow => "FÜR DIE ZIELSCHEIBEN AN DEN RUINEN.",
            Tool::Flute => "SPIEL SIE, WENN DU MUTIG BIST.",
            Tool::Salt => "FÜR GEKOCHTE EIER UND FÜR DIE ZIEGE.",
            Tool::Mud => "ZUM WERFEN. NACHSCHUB GIBT ES AM SCHLAMMLOCH.",
            Tool::Picker => "HOLT ÄPFEL, BIRNEN UND PFLAUMEN VOM BAUM.",
            Tool::Fruit => "SÜSS UND SAFTIG. EINFACH AUFESSEN.",
            Tool::Fork => "MIT EINEM GUMMIBAND WIRD DARAUS EINE ZWILLE.",
            Tool::Band => "MIT EINER ASTGABEL WIRD DARAUS EINE ZWILLE.",
            Tool::Sling => "FÜR DEN DOSENTURM. HALTEN, ZIELEN, LOSLASSEN.",
            Tool::Banger => "SPRENGT KUHFLADEN. BRAUCHT ZÜNDHÖLZER.",
            Tool::Nuts => "AN EINEN BAUM LEGEN UND STILL WARTEN.",
            Tool::Icicle => "AM UFER WERFEN. DANN FRIERT DER SEE ZU.",
            Tool::Chisel => "MACHT MIT DEM HAMMER AUS EINEM FELSEN KUNST.",
            Tool::Cord => "FÜR DEN SPRUNG VON EINER BRÜCKE.",
            Tool::Walkman => "WECHSELT ÜBERALL DIE MUSIK, OHNE MÜNZE.",
            Tool::Beans => "AUF FREIEM BODEN EINPFLANZEN, DANN GIESSEN.",
            Tool::Pot => "OHNE WASSER WÄCHST KEINE BOHNE.",
            Tool::Pail => "MIT EINEM SCHEMEL ZUSAMMEN ZUM KÜHEMELKEN.",
            Tool::Stool => "MIT EINEM EIMER ZUSAMMEN ZUM KÜHEMELKEN.",
            Tool::Pits => "ZUM SPUCKEN. WER TRIFFT DIE SCHÜSSEL?",
            Tool::Bowl => "SCHWIMMT AUF DEM SEE. SPUCK KIRSCHKERNE HINEIN.",
            Tool::Rope => "ZUM ABSEILEN AM BAUMSTUMPF ÜBER DER SCHLUCHT.",
            Tool::Egg => "ZUM WERFEN. ÜBER DEM LAGERFEUER WERDEN SIE GEKOCHT.",
            Tool::Feed => "AUFS WASSER STREUEN, DANN KOMMEN FISCHE.",
            Tool::Net => "HOLT FISCHE HERAUS, DIE NAH AM UFER FRESSEN.",
            Tool::Shells => "FÜR DAS GEWEHR AN DER SCHIESSBUDE.",
        }
    }

    fn item(self) -> Item {
        match self {
            Tool::Hands => Item::Hand,
            Tool::Stones => Item::Pebble,
            Tool::Spade => Item::Spade,
            Tool::Axe => Item::Axe,
            Tool::Golf => Item::Driver,
            Tool::Hammer => Item::Hammer,
            Tool::Bat => Item::Bat,
            Tool::Harpoon => Item::Harpoon,
            Tool::Rod => Item::Rod,
            Tool::Camp => Item::Ring,
            Tool::Fish => Item::Perch,
            Tool::Wood => Item::Log,
            Tool::Grate => Item::Grate,
            Tool::Stick => Item::Stick,
            Tool::Saw => Item::Saw,
            Tool::Can => Item::Can,
            Tool::Gun => Item::Gun,
            Tool::Duck => Item::Duck,
            Tool::Coin => Item::Coin,
            Tool::Drink => Item::Drink,
            Tool::Remote => Item::Remote,
            Tool::Rockets => Item::Rockets,
            Tool::Matches => Item::Match,
            Tool::Ski => Item::Ski,
            Tool::Sled => Item::Sled,
            Tool::Knife => Item::Knife,
            Tool::Machete => Item::Machete,
            Tool::Bow => Item::Bow,
            Tool::Flute => Item::Flute,
            Tool::Salt => Item::Salt,
            Tool::Mud => Item::Mudball,
            Tool::Picker => Item::Picker,
            Tool::Fruit => Item::Apple,
            Tool::Fork => Item::Fork,
            Tool::Band => Item::Band,
            Tool::Sling => Item::Sling,
            Tool::Banger => Item::Banger,
            Tool::Nuts => Item::Nuts,
            Tool::Icicle => Item::Icicle,
            Tool::Chisel => Item::Chisel,
            Tool::Cord => Item::Cord,
            Tool::Walkman => Item::Walkman,
            Tool::Beans => Item::Beans,
            Tool::Pot => Item::Pot,
            Tool::Pail => Item::Pail,
            Tool::Stool => Item::Stool,
            Tool::Pits => Item::Cherry,
            Tool::Bowl => Item::Bowl,
            Tool::Rope => Item::Coil,
            Tool::Egg => Item::Egg,
            Tool::Feed => Item::FeedTin,
            Tool::Net => Item::Net,
            Tool::Shells => Item::Shell,
        }
    }

    /// Gehört diese Aktion zum Gegenstand?
    pub fn fits(self, o: &Offer) -> bool {
        match self {
            Tool::Axe => matches!(o, Offer::Chop(_)),
            Tool::Knife => matches!(o, Offer::Carve(..)),
            Tool::Machete => matches!(o, Offer::Hack),
            Tool::Salt => matches!(o, Offer::Feed | Offer::Camp(Job::Peel, _)),
            Tool::Golf => matches!(o, Offer::Putt(_)),
            Tool::Hammer => matches!(o, Offer::Smash(_, Club::Hammer) | Offer::Fun(Fun::Chip(_))),
            Tool::Icicle => matches!(o, Offer::Fun(Fun::Freeze(_))),
            Tool::Nuts => matches!(o, Offer::Fun(Fun::Nuts(_))),
            Tool::Cord => matches!(o, Offer::Fun(Fun::Leap(_))),
            Tool::Chisel => matches!(o, Offer::Fun(Fun::Rock(..) | Fun::Sculpt(_))),
            Tool::Bat => matches!(o, Offer::Smash(_, Club::Bat)),
            Tool::Saw => matches!(o, Offer::Saw(_)),
            Tool::Harpoon => matches!(o, Offer::Spear(_)),
            Tool::Rod => matches!(o, Offer::Cast(_)),
            Tool::Camp => matches!(o, Offer::Camp(..)),
            Tool::Fish | Tool::Grate | Tool::Stick => matches!(o, Offer::Camp(Job::Grill, _)),
            Tool::Wood => matches!(o, Offer::Camp(Job::Stack, _)),
            Tool::Can => matches!(o, Offer::Spray(..)),
            Tool::Duck => matches!(o, Offer::Float(_) | Offer::Fling(_)),
            Tool::Coin => matches!(o, Offer::Juke(_) | Offer::Fun(Fun::Cone(_))),
            Tool::Beans => matches!(o, Offer::Fun(Fun::Sow(_))),
            Tool::Pot => matches!(o, Offer::Fun(Fun::Water)),
            Tool::Pail | Tool::Stool => matches!(o, Offer::Fun(Fun::Milk(_))),
            Tool::Rope => matches!(o, Offer::Fun(Fun::Abseil(_) | Fun::Spelunk(_))),
            Tool::Bowl => matches!(o, Offer::Fun(Fun::Dish | Fun::Regain)),
            Tool::Egg => matches!(o, Offer::Camp(Job::Boil | Job::Peel, _) | Offer::Fun(Fun::Steal(_))),
            Tool::Feed => matches!(o, Offer::Fun(Fun::Strew(_))),
            Tool::Net => matches!(o, Offer::Fun(Fun::Scoop(_))),
            Tool::Shells => matches!(o, Offer::Fun(Fun::Shoot(_))),
            Tool::Remote => matches!(o, Offer::Door(_)),
            Tool::Rockets => matches!(o, Offer::Light(_)),
            Tool::Matches => matches!(o, Offer::Light(_) | Offer::Bang(_)),
            Tool::Banger => matches!(o, Offer::Bang(_)),
            Tool::Picker => matches!(o, Offer::Harvest(..)),
            Tool::Fork | Tool::Band => matches!(o, Offer::Craft),
            _ => false,
        }
    }

    /// Geht immer, auch ohne Ziel vor der Figur.
    pub fn anywhere(self) -> bool {
        matches!(self, Tool::Stones | Tool::Spade | Tool::Gun | Tool::Drink | Tool::Ski | Tool::Sled | Tool::Flute | Tool::Bow | Tool::Mud | Tool::Fruit | Tool::Sling | Tool::Walkman | Tool::Pits | Tool::Egg)
    }
}

impl Sports {
    /// Vorrat; `None` bei Dingen, die nicht weniger werden.
    pub fn amount(&self, t: Tool) -> Option<u32> {
        match t {
            Tool::Can => Some(self.spray),
            Tool::Duck => Some(self.ducks),
            Tool::Fish => Some(self.fish),
            Tool::Wood => Some(self.wood),
            Tool::Stick => Some(self.sticks),
            Tool::Coin => Some(self.coins),
            Tool::Drink => Some(self.drinks),
            Tool::Salt => Some(self.salt),
            Tool::Rockets => Some(self.rockets),
            Tool::Matches => Some(self.matches),
            Tool::Mud => Some(self.mud),
            Tool::Fruit => Some(self.fruit),
            Tool::Banger => Some(self.bangers),
            Tool::Nuts => Some(self.nuts),
            Tool::Beans => Some(self.beans),
            Tool::Icicle => Some(self.icicles),
            Tool::Pits => Some(self.pits),
            Tool::Egg => Some(self.eggs),
            Tool::Feed => Some(self.feed),
            Tool::Shells => Some(self.shells),
            _ => None,
        }
    }

    pub fn owns(&self, t: Tool) -> bool {
        match t {
            Tool::Saw => self.saw,
            Tool::Gun => self.gun,
            Tool::Remote => self.remote,
            Tool::Grate => self.grate,
            Tool::Ski => self.ski,
            Tool::Sled => self.sled,
            Tool::Knife => self.knife,
            Tool::Machete => self.machete,
            Tool::Bow => self.bow,
            Tool::Flute => self.flute,
            Tool::Picker => self.picker,
            Tool::Fork => self.fork,
            Tool::Band => self.band,
            Tool::Sling => self.sling,
            Tool::Chisel => self.chisel,
            Tool::Cord => self.cord,
            Tool::Walkman => self.walkman,
            Tool::Pot => self.pot,
            Tool::Pail => self.pail,
            Tool::Stool => self.stool,
            Tool::Bowl => self.bowl,
            Tool::Rope => self.rope,
            Tool::Net => self.net,
            _ => self.amount(t) != Some(0),
        }
    }

    /// Nächster vorhandener Gegenstand in Richtung `d`.
    pub fn cycle(&mut self, d: i32) {
        let n = TOOLS.len() as i32;
        let mut k = TOOLS.iter().position(|t| *t == self.tool).unwrap_or(0) as i32;
        loop {
            k = (k + d.signum()).rem_euclid(n);
            if self.owns(TOOLS[k as usize]) {
                break;
            }
        }
        self.tool = TOOLS[k as usize];
    }
}

/// Verschiebt die Markierung im Raster.
pub fn step(k: usize, dx: i32, dy: i32) -> usize {
    // Die letzte Zeile ist nicht voll: leere Felder überspringen
    let rows = (TOOLS.len() as i32 + COLS - 1) / COLS;
    let (mut x, mut y) = (k as i32 % COLS, k as i32 / COLS);
    loop {
        (x, y) = ((x + dx).rem_euclid(COLS), (y + dy).rem_euclid(rows));
        let to = (y * COLS + x) as usize;
        if to < TOOLS.len() || (dx, dy) == (0, 0) {
            return to;
        }
    }
}

type Icon = Vec<Option<Rgb>>;
const BIG: i32 = 34;
const MIDDLE: i32 = 26;
const SMALL: i32 = 22;

/// Zeichnet das 3D-Modell eines Gegenstands als Pixelbild mit Kontur.
fn icon(t: Tool, size: i32) -> Icon {
    let m = models::item(t.item());
    let tilt = match t {
        Tool::Spade | Tool::Axe | Tool::Golf | Tool::Hammer | Tool::Bat | Tool::Saw | Tool::Matches | Tool::Harpoon | Tool::Rod | Tool::Stick | Tool::Picker | Tool::Net => -0.75,
        Tool::Ski => 0.6,
        _ => 0.0,
    };
    let side = match t { Tool::Gun | Tool::Duck | Tool::Fish | Tool::Sled => 1.0, Tool::Ski => 1.35, Tool::Axe | Tool::Hammer | Tool::Saw | Tool::Golf => 1.45, _ => 0.45 };
    let nod = if t == Tool::Grate { 1.0 } else { 0.3 };
    let rot = Quat::from_rotation_z(tilt) * Quat::from_rotation_x(nod) * Quat::from_rotation_y(side);
    let v: Vec<(Vec3, Vec3)> = m.v.iter().map(|p| (rot * p.pos, rot * p.normal)).collect();
    let lo = v.iter().fold(Vec3::splat(9.0), |a, p| a.min(p.0));
    let hi = v.iter().fold(Vec3::splat(-9.0), |a, p| a.max(p.0));
    let k = (size - 3) as f32 / (hi - lo).truncate().max_element();
    let mid = (lo + hi) / 2.0;
    let half = size as f32 / 2.0;
    let at = |p: Vec3| vec3(half + (p.x - mid.x) * k, half - (p.y - mid.y) * k, p.z);
    let mut px: Icon = vec![None; (size * size) as usize];
    let mut deep = vec![f32::MIN; px.len()];
    let light = vec3(0.4, 0.7, 0.6).normalize();
    for t in m.i.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| at(v[i as usize].0));
        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        if d.abs() < 1e-6 {
            continue;
        }
        let n = (v[t[0] as usize].1 + v[t[1] as usize].1 + v[t[2] as usize].1).normalize_or(Vec3::Z);
        let col = m.v[t[0] as usize].color * (0.62 + 0.62 * n.dot(light).max(0.0));
        let span = |a: f32, b: f32, c: f32| (a.min(b).min(c).floor().max(0.0) as i32, (a.max(b).max(c).ceil() as i32).min(size - 1));
        let ((x0, x1), (y0, y1)) = (span(a.x, b.x, c.x), span(a.y, b.y, c.y));
        for (x, y) in (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))) {
            let (u, w) = (x as f32 + 0.5, y as f32 + 0.5);
            let p = ((b.y - c.y) * (u - c.x) + (c.x - b.x) * (w - c.y)) / d;
            let q = ((c.y - a.y) * (u - c.x) + (a.x - c.x) * (w - c.y)) / d;
            // Etwas Zugabe, damit dünne Stiele nicht abreißen
            let r = 1.0 - p - q;
            if p.min(q).min(r) < -0.02 {
                continue;
            }
            let i = (y * size + x) as usize;
            let z = p * a.z + q * b.z + r * c.z;
            if z > deep[i] {
                deep[i] = z;
                px[i] = Some([col.x, col.y, col.z].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            }
        }
    }
    let solid = |x: i32, y: i32| (0..size).contains(&x) && (0..size).contains(&y) && px[(y * size + x) as usize].is_some();
    (0..size * size)
        .map(|i| {
            let (x, y) = (i % size, i / size);
            px[i as usize].or_else(|| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| solid(x + a, y + b)).then_some([20, 20, 34]))
        })
        .collect()
}

static ICONS: LazyLock<HashMap<(Tool, i32), Icon>> = LazyLock::new(|| TOOLS.iter().flat_map(|t| [BIG, MIDDLE, SMALL].map(|s| ((*t, s), icon(*t, s)))).collect());

fn stamp(c: &mut Canvas, t: Tool, size: i32, x: i32, y: i32, known: bool) {
    for (i, p) in ICONS[&(t, size)].iter().enumerate() {
        if let Some(p) = p {
            c.rect(x + i as i32 % size, y + i as i32 / size, 1, 1, if known { *p } else { [38, 42, 70] });
        }
    }
}

const WHITE: Rgb = [255, 252, 240];
const GOLD: Rgb = [255, 226, 96];

/// Kleines Feld unten links mit dem gewählten Gegenstand.
pub fn badge(c: &mut Canvas, s: &Sports) {
    let (x, y) = (8, c.h - 34);
    c.rect(x - 1, y - 1, 28, 28, [255, 226, 96]);
    c.rect(x, y, 26, 26, [44, 50, 84]);
    stamp(c, s.tool, SMALL, x + 2, y + 2, true);
    c.text(x + 31, y + 3, 1, s.tool.name(), WHITE);
    if let Some(n) = s.amount(s.tool) {
        c.text(x + 31, y + 12, 2, &n.to_string(), GOLD);
    }
}

/// Die Inventarseite; `k` ist das markierte Feld.
pub fn draw(c: &mut Canvas, s: &Sports, k: usize, pad: bool) {
    c.clear();
    c.shade(214);
    let (wide, high) = ((c.w / COLS).min(78), ((c.h - 74) / ((TOOLS.len() as i32 + COLS - 1) / COLS)).clamp(32, 64));
    let left = (c.w - wide * COLS) / 2;
    c.text_center(8, 3, "INVENTAR", GOLD);
    for (i, t) in TOOLS.into_iter().enumerate() {
        let (x, y) = (left + i as i32 % COLS * wide, 30 + i as i32 / COLS * high);
        let known = s.owns(t);
        if i == k {
            c.rect(x + 1, y + 1, wide - 2, high - 2, GOLD);
        }
        c.rect(x + 2, y + 2, wide - 4, high - 4, if t == s.tool { [70, 82, 140] } else { [44, 50, 84] });
        let size = if high >= 48 { BIG } else if high >= 38 { MIDDLE } else { SMALL };
        stamp(c, t, size, x + (wide - size) / 2, y + 3, known);
        let name = tr(if known { t.name() } else { "-" });
        c.raw(x + (wide - name.chars().count() as i32 * 4) / 2, y + high - 10, 1, &name, if known { WHITE } else { [110, 116, 150] });
        if let Some(n) = s.amount(t).filter(|n| *n > 0) {
            let n = n.to_string();
            c.text(x + wide - 5 - n.len() as i32 * 8, y + 5, 2, &n, GOLD);
        }
    }
    let t = TOOLS[k % TOOLS.len()];
    let big = if c.w >= 400 { 2 } else { 1 };
    c.text_center(c.h - 37, big, if s.owns(t) { t.about() } else { "HAST DU NOCH NICHT GEFUNDEN." }, WHITE);
    c.text_center(c.h - 18, big, if pad { "A: IN DIE HAND NEHMEN   B: ZURÜCK" } else { "ENTER: IN DIE HAND NEHMEN   I: ZURÜCK" }, GOLD);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::glyph;

    #[test]
    fn icons_and_texts_are_complete() {
        for t in TOOLS {
            for (size, least) in [(BIG, 70), (MIDDLE, 45), (SMALL, 35)] {
                let n = ICONS[&(t, size)].iter().flatten().count();
                assert!(n > least, "{t:?} in {size}: nur {n} Pixel");
            }
            for l in crate::lang::Lang::ALL {
                crate::lang::set(l);
                let (name, about) = (tr(t.name()), tr(t.about()));
                assert!(about.chars().count() <= 55 && name.chars().count() <= 13, "{l:?}: {name}, {about}");
                assert!(about.chars().chain(name.chars()).filter(|c| *c != ' ').all(|c| glyph(c) != 0), "{t:?}");
            }
        }
        for (w, h) in [(480, 270), (270, 203), (900, 300)] {
            draw(&mut Canvas::new(w, h), &Sports::default(), 7, true);
            badge(&mut Canvas::new(w, h), &Sports::default());
        }
    }

    #[test]
    fn cycling_skips_missing_things() {
        let mut s = Sports::default();
        let mut seen = vec![s.tool];
        loop {
            s.cycle(1);
            if s.tool == Tool::Hands {
                break;
            }
            seen.push(s.tool);
        }
        assert_eq!(seen, [Tool::Hands, Tool::Stones, Tool::Spade, Tool::Axe, Tool::Golf, Tool::Hammer, Tool::Bat, Tool::Harpoon, Tool::Rod, Tool::Camp]);
        s.coins = 2;
        s.cycle(-1);
        assert_eq!(s.tool, Tool::Coin);
        assert_eq!((step(0, -1, 0), step(0, 0, -1), step(22, 1, 1)), (9, 50, 33));
    }
}
