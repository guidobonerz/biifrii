//! Kleine Abenteuer draußen: Holzkisten zerschlagen, Nüsse für die Tiere, Skulpturen aus Fels.

use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::player::{Gesture, Input, Player};
use crate::paint::On;
use crate::sports::{Club, Noise, Offer, Sports};
use crate::things::{HALF, SIZE, Things, flat};
use crate::world::{Prop, PropId, PropKind, World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

/// Was die Aktionstaste hier bewirken kann.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fun {
    /// Nüsse an diesen Baum legen.
    Nuts(Vec3),
    /// Mit Hammer und Meißel an diesem Felsen beginnen.
    Rock(PropId, Vec3),
    /// An dieser Skulptur weiterarbeiten.
    Sculpt(usize),
    /// Auf die Torwand schießen; so weit ist das Ziel verschoben.
    Kick(Vec2),
    /// Auf die Wasserrutsche, am Gummiseil von dieser Brücke.
    Slide,
    Leap(usize),
    /// Eiszapfen in diesen See werfen, hier ein Loch ins Eis schlagen.
    Freeze(Vec3),
    Chip(Vec3),
    /// Ins Schlauchboot steigen.
    Raft,
    /// In die Höhle am Seegrund tauchen.
    Cave,
    Glow,
    Nest,
    /// In die Lore der Zwergenmine, hinter dem Wasserfall ins Labyrinth.
    Mine,
    Maze,
    /// Softeis dieser Sorte, Bohne hier einpflanzen, gießen, auf den Teppich.
    Cone(usize),
    Sow(Vec3),
    Water,
    Rug,
    /// Diese Kuh melken.
    Milk(usize),
    /// Schüssel aufs Wasser setzen, wieder einsammeln, Kirschkerne spucken.
    Dish,
    Regain,
    Spit,
    /// Stöpsel im See ziehen
    Pull(usize),
    /// Am Baumstumpf abseilen, vom Seil in die Edelsteinhöhle
    Abseil(usize),
    Spelunk(usize),
    /// Aufs Surfbrett, auf den Bullen
    Surf,
    Bull,
    /// Ei aus diesem Nest stehlen, Ei werfen
    Steal(usize),
    Lob,
    /// Durch den Gullydeckel ins Büro
    Office,
    /// Hier eine Sandburg anfangen, an dieser weiterbauen
    Castle(Vec3),
    Heap(usize),
    /// Fischfutter hierher streuen, diesen Fisch keschern
    Strew(Vec3),
    Scoop(u32),
    /// Torte (true) oder Schokokuss werfen
    Pie(bool),
    /// Schalter am Seegrund, ins U-Boot
    Lever,
    Sub,
    /// Schießbude: Tierfiguren (true) oder Tontauben
    Shoot(bool),
}

impl Fun {
    pub fn label(self) -> &'static str {
        match self {
            Fun::Nuts(_) => "NÜSSE AN DEN BAUM LEGEN",
            Fun::Rock(..) => "SKULPTUR MEISSELN",
            Fun::Sculpt(_) => "WEITER MEISSELN",
            Fun::Kick(_) => "AUF DIE TORWAND SCHIESSEN",
            Fun::Slide => "RUTSCHEN",
            Fun::Leap(_) => "AM GUMMISEIL SPRINGEN",
            Fun::Freeze(_) => "EISZAPFEN IN DEN SEE WERFEN",
            Fun::Chip(_) => "LOCH INS EIS SCHLAGEN",
            Fun::Raft => "INS SCHLAUCHBOOT STEIGEN",
            Fun::Cave => "IN DIE HÖHLE TAUCHEN",
            Fun::Glow => "IN DIE LEUCHTHÖHLE TAUCHEN",
            Fun::Nest => "IN DEN AMEISENBAU KRIECHEN",
            Fun::Mine => "IN DIE LORE STEIGEN",
            Fun::Maze => "TIEFER IN DIE HÖHLE GEHEN",
            Fun::Cone(_) => "SOFTEIS KAUFEN",
            Fun::Sow(_) => "BOHNE EINPFLANZEN",
            Fun::Water => "BOHNE GIESSEN",
            Fun::Rug => "AUF DEN TEPPICH SETZEN",
            Fun::Milk(_) => "KUH MELKEN",
            Fun::Dish => "SCHÜSSEL AUFS WASSER SETZEN",
            Fun::Regain => "SCHÜSSEL MITNEHMEN",
            Fun::Spit => "KIRSCHKERN SPUCKEN",
            Fun::Pull(_) => "STÖPSEL ZIEHEN",
            Fun::Abseil(_) => "ABSEILEN",
            Fun::Spelunk(_) => "IN DIE HÖHLE KLETTERN",
            Fun::Surf => "SURFEN",
            Fun::Bull => "AUF DEN BULLEN STEIGEN",
            Fun::Steal(_) => "EI STEHLEN",
            Fun::Lob => "EI WERFEN",
            Fun::Office => "GULLYDECKEL ÖFFNEN",
            Fun::Castle(_) => "SANDBURG BAUEN",
            Fun::Heap(_) => "WEITERBAUEN",
            Fun::Strew(_) => "FISCHFUTTER STREUEN",
            Fun::Scoop(_) => "FISCH KESCHERN",
            Fun::Pie(true) => "TORTE WERFEN",
            Fun::Pie(false) => "SCHOKOKUSS WERFEN",
            Fun::Lever => "SCHALTER UMLEGEN",
            Fun::Sub => "INS U-BOOT STEIGEN",
            Fun::Shoot(true) => "AUF BLECHTIERE SCHIESSEN",
            Fun::Shoot(false) => "AUF TONTAUBEN SCHIESSEN",
        }
    }

    pub fn gesture(self, t: f32) -> Gesture {
        match self {
            Fun::Nuts(_) => Gesture::Work((t / LAY).min(1.0)),
            Fun::Kick(_) | Fun::Slide | Fun::Leap(_) | Fun::Raft | Fun::Cave | Fun::Glow | Fun::Nest | Fun::Mine | Fun::Maze => Gesture::None,
            Fun::Cone(_) | Fun::Sow(_) | Fun::Water | Fun::Rug => crate::vine::gesture(self, t),
            Fun::Milk(_) => crate::milk::gesture(t),
            Fun::Dish | Fun::Regain | Fun::Spit => crate::cherry::gesture(self, t),
            Fun::Pull(_) => Gesture::Tug(t),
            Fun::Strew(_) | Fun::Scoop(_) => crate::bait::gesture(self, t, false),
            Fun::Castle(_) | Fun::Heap(_) => crate::castle::gesture(t),
            Fun::Steal(_) | Fun::Lob => crate::hen::gesture(self, t),
            Fun::Abseil(_) | Fun::Spelunk(_) | Fun::Surf | Fun::Bull | Fun::Office | Fun::Lever | Fun::Sub | Fun::Shoot(_) => Gesture::None,
            Fun::Pie(pie) => crate::booth::gesture(t, pie),
            Fun::Freeze(_) => Gesture::Toss((t / THROW).min(1.0)),
            Fun::Chip(_) => Gesture::Hammer((t / PICK).fract()),
            Fun::Rock(..) | Fun::Sculpt(_) => Gesture::Chisel((t / BLOW).fract()),
        }
    }
}

/// So lange dauert Hinlegen und ein Schlag auf den Meißel.
const LAY: f32 = 1.0;
const BLOW: f32 = 0.55;
/// Eiszapfen werfen, ein Hieb aufs Eis
const THROW: f32 = 0.9;
const PICK: f32 = 0.85;
/// Schläge bis zur fertigen Skulptur.
pub const BLOWS: u32 = 15;
/// Bis dahin lässt sich das Motiv noch wechseln.
const SKETCH: u32 = 4;
/// Schläge, bis eine Kiste birst.
pub const PLANKS: u32 = 2;

// ---------- Nüsse ----------

/// Nüsse an einem Baum; eine Weile kommen Tiere zum Fressen.
pub struct Feast {
    /// Fuß des Stamms und Platz der Nüsse
    tree: Vec3,
    pub at: Vec3,
    pub t: f32,
    seen: bool,
}

/// Etwas größer als in echt, damit man sie erkennt.
const CRITTER: f32 = 1.45;
/// Die Tiere sind da, gehen wieder, alles vorbei.
const COME: f32 = 5.0;
const GO: f32 = 24.0;
const OVER: f32 = 31.0;

fn ease(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn frame(at: Vec3, yaw: f32, pitch: f32, size: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch), at)
}

impl Feast {
    fn new(tree: Vec3, from: Vec3) -> Self {
        let d = flat(from - tree).normalize_or(Vec2::Y);
        Self { tree, at: tree + vec3(d.x, 0.0, d.y) * 0.95, t: 0.0, seen: false }
    }

    /// So viele Nüsse liegen noch da.
    fn left(&self) -> usize {
        (7.0 * (1.0 - ease(COME + 1.0, GO, self.t))).ceil() as usize
    }

    fn squirrel(&self, k: usize, w: &World) -> Option<Mat4> {
        let out = flat(self.at - self.tree).normalize();
        let sign = 1.0 - 2.0 * k as f32;
        let ground = |q: Vec2| vec3(q.x, w.height(q.x, q.y), q.y);
        let foot = flat(self.tree) + Vec2::from_angle(0.7 * sign).rotate(out) * 0.46;
        let seat = flat(self.at) + Vec2::from_angle(1.35 * sign).rotate(out) * 0.42;
        let own = self.t - 1.4 - 0.9 * k as f32;
        let back = GO + 0.7 * k as f32;
        // Weg: 0 oben im Baum, 1 am Fuß des Stamms, 2 bei den Nüssen
        let way = if self.t < back { (own / 1.6).clamp(0.0, 1.0) + ((own - 1.6) / 1.1).clamp(0.0, 1.0) } else { 2.0 - ((self.t - back) / 0.8).clamp(0.0, 1.0) - ((self.t - back - 0.8) / 1.4).clamp(0.0, 1.0) };
        if way <= 0.0 {
            return None;
        }
        let home = self.t > back;
        if way < 1.0 {
            // In einer Schraube um den Stamm
            let a = Vec2::from_angle((0.7 + (1.0 - way) * 3.4) * sign).rotate(out);
            let q = flat(self.tree) + a * 0.36;
            let y = ground(foot).y + 0.10 + (1.0 - way) * 3.0;
            let away = vec3(a.x, 0.0, a.y);
            let nose = if home { Vec3::Y } else { -Vec3::Y };
            let side = away.cross(nose);
            return Some(Mat4::from_cols(side.extend(0.0), away.extend(0.0), nose.extend(0.0), vec3(q.x, y, q.y).extend(1.0)) * Mat4::from_scale(Vec3::splat(CRITTER)));
        }
        let k2 = way - 1.0;
        let mut p = ground(foot.lerp(seat, k2));
        if k2 < 1.0 {
            // Kleine Sprünge
            let hop = (k2 * 3.0).fract();
            p.y += 0.16 * (hop * TAU / 2.0).sin();
            let d = (seat - foot) * if home { -1.0 } else { 1.0 };
            return Some(frame(p, d.x.atan2(d.y), 0.35 - 0.7 * hop, CRITTER));
        }
        // Sitzt aufrecht und knabbert
        let d = flat(self.at) - seat;
        let nod = 0.06 * (self.t * 17.0 + k as f32).sin();
        Some(frame(p, d.x.atan2(d.y) + 0.3 * (self.t * 0.7 + k as f32 * 2.0).sin(), -0.75 + nod, CRITTER))
    }

    /// Lage und Flügelausschlag (0 = angelegt).
    fn finch(&self, k: usize, w: &World) -> Option<(Mat4, Option<f32>)> {
        let a = k as f32 * 2.1 + unit(hash(self.at.x as i32, self.at.z as i32, 5)) * TAU;
        let spot = flat(self.at) + Vec2::from_angle(a) * (0.75 + 0.18 * k as f32);
        let spot = vec3(spot.x, w.height(spot.x, spot.y), spot.y);
        let come = COME - 2.0 + 0.9 * k as f32;
        let go = GO - 1.5 + 0.45 * k as f32;
        let far = |turn: f32| { let d = Vec2::from_angle(a + turn) * 16.0; spot + vec3(d.x, 8.0, d.y) };
        if self.t < come || self.t > go + 2.6 {
            return None;
        }
        let fly = |from: Vec3, to: Vec3, s: f32| from.lerp(to, s) + Vec3::Y * (-2.0 * (s * TAU / 2.0).sin());
        let flap = Some(0.2 + 0.9 * (self.t * 38.0 + k as f32).sin());
        if self.t < come + 2.2 {
            let s = ease(-0.4, 2.2, self.t - come);
            let (p, q) = (fly(far(0.4), spot, s), fly(far(0.4), spot, (s + 0.02).min(1.0)));
            let d = if s < 0.97 { q - p } else { spot - far(0.4) };
            return Some((frame(p, d.x.atan2(d.z), 0.15, CRITTER), flap));
        }
        if self.t > go {
            let s = ((self.t - go) / 2.6).powf(1.3);
            let (p, q) = (fly(spot, far(-1.2), s), fly(spot, far(-1.2), s + 0.02));
            let d = q - p;
            return Some((frame(p, d.x.atan2(d.z), -0.45, CRITTER), flap));
        }
        // Hüpft herum und pickt
        let beat = self.t * 1.3 + k as f32 * 0.37;
        let (n, f) = (beat.floor(), beat.fract());
        let turn = unit(hash(n as i32, k as i32, 9)) * 1.6 - 0.8;
        let d = flat(self.at - spot);
        let peck = if f > 0.4 { 0.9 * ((f - 0.4) / 0.6 * TAU * 1.5).sin().max(0.0) } else { 0.0 };
        let hop = if f < 0.3 { 0.07 * (f / 0.3 * TAU / 2.0).sin() } else { 0.0 };
        Some((frame(spot + Vec3::Y * hop, d.x.atan2(d.y) + turn, peck, CRITTER), None))
    }
}

// ---------- Skulptur ----------

pub const MOTIFS: usize = 4;
const STATUES: [Item; MOTIFS] = [Item::StatueSquirrel, Item::StatueDuck, Item::StatueCow, Item::StatueDragon];
const NAMES: [&str; MOTIFS] = ["MOTIV: EICHHÖRNCHEN", "MOTIV: ENTE", "MOTIV: KUH", "MOTIV: DRACHE"];

pub struct Statue {
    pub pos: Vec3,
    pub yaw: f32,
    pub motif: usize,
    pub blows: u32,
}

impl Statue {
    pub fn done(&self) -> bool {
        self.blows >= BLOWS
    }

    /// So viel vom rohen Block steht noch (1 = ganz).
    fn block(&self) -> f32 {
        1.0 - (self.blows as f32 / BLOWS as f32)
    }
}

/// Sockelhöhe und Höhe der Figur darauf.
const BASE: f32 = 0.42;
const TALL: f32 = 1.10;

/// Fertige Figur auf ihrem Sockel, ganz aus Stein.
pub fn statue(motif: usize) -> Model {
    let stone = vec3(0.74, 0.72, 0.68);
    let mut m = Model::default();
    m.cuboid(vec3(0.0, 0.10, 0.0), vec3(0.56, 0.14, 0.56), stone * 0.86);
    m.cuboid(vec3(0.0, 0.32, 0.0), vec3(0.46, 0.10, 0.46), stone * 0.95);
    let o = crate::models::item([Item::Squirrel, Item::Duck, Item::CowHead, Item::DragonHead][motif]);
    let lo = o.v.iter().fold(Vec3::splat(9.0), |a, v| a.min(v.pos));
    let hi = o.v.iter().fold(Vec3::splat(-9.0), |a, v| a.max(v.pos));
    let k = (TALL / (hi.y - lo.y)).min(1.15 / (hi.x - lo.x)).min(1.25 / (hi.z - lo.z));
    let from = m.v.len();
    let mid = (lo + hi) / 2.0;
    m.append(&o, Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(vec3(-mid.x, -lo.y, -mid.z)));
    for v in &mut m.v[from..] {
        v.pos.y += BASE - 0.02;
        v.color = stone * (0.72 + 0.42 * v.color.dot(vec3(0.3, 0.6, 0.1)));
    }
    m
}

/// Roher Block, 1 m hoch; wird beim Meißeln immer niedriger.
pub fn block() -> Model {
    let mut m = Model::default();
    m.blob(vec3(0.0, 0.5, 0.0), vec3(0.88, 0.72, 0.88), 0.10, 1, true, vec3(0.62, 0.60, 0.57), 0.5, 3);
    m
}

fn rock_near(w: &World, p: Vec3, face: Vec2) -> Option<(PropId, Prop)> {
    let (cx, cz) = crate::world::chunk_of(p.x, p.z);
    (-1..=1)
        .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
        .filter_map(|k| w.chunks.get(&k).map(|c| (k, c)))
        .flat_map(|(k, c)| c.props.iter().enumerate().map(move |(i, f)| ((k.0, k.1, i), f)))
        .filter(|(_, f)| f.kind == PropKind::Rock && (f.pos.y - p.y).abs() < 1.2)
        .map(|(id, f)| (id, f, flat(f.pos - p)))
        .filter(|(_, _, d)| d.length() < 2.1 && d.normalize_or_zero().dot(face) > 0.5)
        .min_by(|a, b| a.2.length().total_cmp(&b.2.length()))
        .map(|(id, f, _)| (id, *f))
}

// ---------- Anbindung ----------

/// Zusätzliche Angebote am Boden.
pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    let ahead = |q: Vec3, r: f32| { let d = flat(q - p.pos); d.length() < r && d.normalize_or_zero().dot(p.face) > 0.5 && (q.y - p.pos.y).abs() < 1.0 };
    if s.nuts > 0 && let Some((_, tree)) = w.tree_near(p.pos, p.face) {
        out.push(Offer::Fun(Fun::Nuts(tree)));
    }
    if s.chisel {
        if let Some(i) = things.statues.iter().position(|q| !q.done() && ahead(q.pos, 2.1)) {
            out.insert(0, Offer::Fun(Fun::Sculpt(i)));
        } else if let Some((id, f)) = rock_near(w, p.pos, p.face) {
            out.insert(0, Offer::Fun(Fun::Rock(id, f.pos)));
        }
    }
    let near = |c: &crate::things::Crate| ahead(c.pos, HALF + 0.95);
    if let Some(i) = (0..things.crates.len()).filter(|i| near(&things.crates[*i])).min_by(|a, b| { let d = |i: usize| things.crates[i].pos.distance(p.pos); d(*a).total_cmp(&d(*b)) }) {
        out.extend([Offer::Smash(On::Crate(i), Club::Hammer), Offer::Smash(On::Crate(i), Club::Bat)]);
    }
}

impl Sports {
    /// Ein Schritt der Tätigkeit; `None`, wenn sie vorbei ist.
    pub fn have_fun(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, w: &mut World, input: &Input) -> Option<Fun> {
        let next = t + DT;
        match fun {
            Fun::Nuts(tree) => {
                p.face = flat(tree - p.pos).normalize_or(p.face);
                if t < 0.55 && next >= 0.55 {
                    self.nuts -= 1;
                    let mut f = Feast::new(tree, p.pos);
                    f.at.y = w.height(f.at.x, f.at.z);
                    things.feasts.push(f);
                    self.noises.push(Noise::Rustle);
                    self.message = Some(("JETZT EIN STÜCK ZURÜCK UND WARTEN...".to_string(), 2.6));
                }
                (next < LAY).then_some(fun)
            }
            Fun::Rock(id, pos) => {
                w.pick(id);
                let d = flat(p.pos - pos).normalize_or(Vec2::Y);
                let motif = hash((pos.x * 5.0) as i32, (pos.z * 5.0) as i32, 31) as usize % MOTIFS;
                let y = w.height(pos.x, pos.z);
                things.statues.push(Statue { pos: vec3(pos.x, y, pos.z), yaw: d.x.atan2(d.y), motif, blows: 0 });
                Some(Fun::Sculpt(things.statues.len() - 1))
            }
            Fun::Sculpt(i) => {
                let q = &mut things.statues[i];
                p.face = flat(q.pos - p.pos).normalize_or(p.face);
                if input.cycle != 0 && q.blows <= SKETCH {
                    q.motif = (q.motif as i32 + input.cycle.signum()).rem_euclid(MOTIFS as i32) as usize;
                }
                let (a, b) = ((t / BLOW).fract(), (next / BLOW).fract());
                if a < 0.55 && b >= 0.55 {
                    q.blows += 1;
                    let up = BASE + TALL * q.block();
                    self.sparks = Some((q.pos - vec3(p.face.x, 0.0, p.face.y) * 0.6 + Vec3::Y * up, false));
                    self.noises.push(if q.blows % 3 == 0 { Noise::Crack } else { Noise::Clang });
                    if q.done() {
                        self.points += 30;
                        self.statues += 1;
                        self.petals = Some(q.pos + Vec3::Y * 1.6);
                        self.noises.push(Noise::Found);
                        self.message = Some(("EIN KUNSTWERK! +30".to_string(), 3.0));
                        return None;
                    }
                }
                // Ein Schlag wird immer zu Ende geführt
                (input.act || b > a).then_some(fun)
            }
            Fun::Freeze(at) => {
                p.face = flat(at - p.pos).normalize_or(p.face);
                if t < THROW * 0.46 && next >= THROW * 0.46 {
                    self.freeze(at, p, things, w);
                }
                (next < THROW).then_some(fun)
            }
            Fun::Chip(at) => {
                let (a, b) = ((t / PICK).fract(), (next / PICK).fract());
                if a < 0.54 && b >= 0.54 && self.chip_ice(at, things) {
                    return None;
                }
                (input.act || b > a).then_some(fun)
            }
            Fun::Kick(_) | Fun::Slide | Fun::Leap(_) | Fun::Raft | Fun::Cave | Fun::Glow | Fun::Nest | Fun::Mine | Fun::Maze => self.ride(fun, t, p, things, w, input),
            Fun::Cone(_) | Fun::Sow(_) | Fun::Water | Fun::Rug => self.garden(fun, t, p, things, w),
            Fun::Milk(i) => self.milking(i, t, p, things, w),
            Fun::Dish | Fun::Regain | Fun::Spit => self.spitting(fun, t, p, things, w, input),
            Fun::Pull(i) => self.unplug(i, t, p),
            Fun::Abseil(_) | Fun::Spelunk(_) => self.abseil(fun, p),
            Fun::Surf => self.paddle_out(p, things),
            Fun::Bull => self.saddle(p, things),
            Fun::Pie(_) => self.pieing(fun, t, p, things, input),
            Fun::Lever | Fun::Sub => self.boarding(fun, p, things),
            Fun::Shoot(tins) => self.aiming(tins, p, things),
            Fun::Office => {
                self.descend = true;
                None
            }
            Fun::Strew(_) | Fun::Scoop(_) => self.feeding(fun, t, p, things),
            Fun::Castle(_) | Fun::Heap(_) => self.heap(fun, t, p, things, w, input),
            Fun::Steal(_) | Fun::Lob => self.egging(fun, t, p, things),
        }
    }

    /// Hinweis unter der Tätigkeit.
    pub fn motif(&self, things: &Things) -> Option<&'static str> {
        match self.act {
            crate::sports::Act::Fun { fun: Fun::Sculpt(i), .. } => things.statues.get(i).filter(|q| q.blows <= SKETCH).map(|q| NAMES[q.motif]),
            crate::sports::Act::Fun { fun, .. } => crate::castle::motif(fun, things),
            _ => None,
        }
    }

    /// Schlag auf eine Kiste; beim letzten birst sie und gibt her, was darin war.
    pub fn crack(&mut self, i: usize, p: &Player, things: &mut Things) {
        let Some(c) = things.crates.get_mut(i).filter(|c| flat(c.pos - p.pos).length() < 2.6) else { return };
        c.hits += 1;
        let mid = c.pos + Vec3::Y * HALF;
        self.noises.push(Noise::Crack);
        self.chip = Some(mid);
        if c.hits < PLANKS {
            return;
        }
        things.crates.remove(i);
        for k in 0..12 {
            let a = Quat::from_rotation_y((k % 4) as f32 * TAU / 4.0);
            let at = mid + a * vec3((k / 4) as f32 * 0.3 - 0.3, 0.0, HALF * 0.9);
            things.shatter(at, vec3(0.09, SIZE * 0.36, 0.03), a, p.pos + Vec3::Y * 0.9, true);
        }
        self.noises.push(Noise::Crash);
        self.smashed += 1;
        let luck = hash((mid.x * 9.0) as i32, (mid.z * 9.0) as i32, 311 + self.smashed);
        self.crate_loot(luck, mid);
    }
}

/// Feste läuft, Tiere kommen, wer rennt, verscheucht sie. Skulpturen stehen im Weg.
pub fn update(g: &mut Game) {
    let p = &mut g.player;
    let mut said = None;
    for f in &mut g.things.feasts {
        let near = flat(f.at - p.pos).length() < 3.0 && p.speed() > 3.5;
        if near && (COME..GO - 1.5).contains(&f.t) {
            f.t = GO - 1.5;
        }
        f.t += DT;
        if f.t > COME + 0.6 && !f.seen {
            f.seen = true;
            g.sports.points += 10;
            g.sports.guests += 1;
            said = Some(f.at);
        }
    }
    g.things.feasts.retain(|f| f.t < OVER);
    for q in &g.things.statues {
        let d = flat(p.pos - q.pos);
        if d.length() < 1.0 && (p.pos.y - q.pos.y).abs() < 1.4 && p.ride.is_none() {
            let to = flat(q.pos) + d.normalize_or(Vec2::Y);
            p.pos = vec3(to.x, p.pos.y.max(g.world.height(to.x, to.y)), to.y);
        }
    }
    if let Some(at) = said {
        g.sports.message = Some(("BESUCH IST DA! NICHT RENNEN! +10".to_string(), 3.0));
        g.sports.noises.push(Noise::Squeak);
        g.burst(5, at + Vec3::Y * 0.6, 0.9, 0.8, Bits::Leaf);
    }
}

/// Was sich schlängelt
pub fn waves(g: &Game) -> Vec<crate::spine::Wavy> {
    let mut out = Vec::new();
    crate::wild::waves(g, &mut out);
    crate::abyss::waves(g, &mut out);
    crate::sea::waves(g, &mut out);
    crate::tiny::waves(g, &mut out);
    out
}

/// Bewegliche Dinge aus diesem Modul und `park`.
pub fn props(g: &Game) -> Vec<(Item, Mat4)> {
    let mut out = Vec::new();
    crate::park::props(g, &mut out);
    crate::bird::props(g, &mut out);
    crate::river::props(g, &mut out);
    crate::mine::props(g, &mut out);
    crate::vine::props(g, &mut out);
    crate::milk::props(g, &mut out);
    crate::cherry::props(g, &mut out);
    crate::hen::props(g, &mut out);
    crate::castle::props(g, &mut out);
    crate::bait::props(g, &mut out);
    crate::wild::props(g, &mut out);
    crate::plug::props(g, &mut out);
    crate::rope::props(g, &mut out);
    crate::regatta::props(g, &mut out);
    crate::surf::props(g, &mut out);
    crate::rodeo::props(g, &mut out);
    crate::booth::props(g, &mut out);
    crate::range::props(g, &mut out);
    crate::sub::props(g, &mut out);
    crate::abyss::props(g, &mut out);
    crate::village::props(g, &mut out);
    crate::tiny::props(g, &mut out);
    crate::buzz::props(g, &mut out);
    crate::ants::props(g, &mut out);
    crate::folk::props(g, &mut out);
    crate::minigolf::props(&g.things.golf, g.time, &mut out);
    if let Some(q) = &g.things.slalom {
        q.props(&g.world, &mut out);
    }
    for q in &g.things.ice_holes {
        let k = q.blows as f32 / crate::ice::BLOWS as f32;
        out.push((Item::IceHole, Mat4::from_scale_rotation_translation(vec3(k, 1.0, k), Quat::from_rotation_y(q.pos.x), q.pos)));
    }
    for q in &g.things.statues {
        let turn = Quat::from_rotation_y(q.yaw);
        out.push((STATUES[q.motif], Mat4::from_rotation_translation(turn, q.pos)));
        if !q.done() {
            let k = q.block();
            out.push((Item::Block, Mat4::from_scale_rotation_translation(vec3(1.0, (BASE + TALL * 1.12) * k.max(0.25), 1.0), turn, q.pos - Vec3::Y * 0.02)));
        }
    }
    for f in &g.things.feasts {
        for k in 0..f.left() {
            let d = Vec2::from_angle(k as f32 * 2.4) * (0.06 + 0.035 * k as f32);
            out.push((Item::Nut, frame(f.at + vec3(d.x, 0.035, d.y), k as f32, 1.2, 0.8)));
        }
        out.extend((0..2).filter_map(|k| f.squirrel(k, &g.world)).map(|m| (Item::Squirrel, m)));
        for (m, flap) in (0..3).filter_map(|k| f.finch(k, &g.world)) {
            out.push((Item::Finch, m));
            for s in [0.0, TAU / 2.0] {
                // Angelegte Flügel zeigen nach hinten
                let own = match flap { Some(a) => Quat::from_rotation_y(s) * Quat::from_rotation_z(a), None => Quat::from_rotation_y(if s == 0.0 { 1.35 } else { TAU / 2.0 - 1.35 }) * Quat::from_rotation_z(-0.35) };
                let x = if s == 0.0 { 0.045 } else { -0.045 };
                out.push((Item::FinchWing, m * Mat4::from_rotation_translation(own, vec3(x, 0.135, 0.02))));
            }
        }
    }
    out
}

/// Modelle dieses Moduls.
pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let nut = vec3(0.62, 0.38, 0.18);
    match i {
        Item::StatueSquirrel => return statue(0),
        Item::StatueDuck => return statue(1),
        Item::StatueCow => return statue(2),
        Item::StatueDragon => return statue(3),
        Item::Block => return block(),
        Item::Nut => {
            m.blob(Vec3::ZERO, vec3(0.045, 0.055, 0.045), 0.02, 1, false, nut, 0.2, 1);
            m.blob(vec3(0.0, 0.030, 0.0), vec3(0.050, 0.030, 0.050), 0.08, 1, false, nut * 0.62, 0.5, 2);
            m.rod(vec3(0.0, 0.05, 0.0), vec3(0.008, 0.085, 0.0), 0.007, 0.006, 4, nut * 0.5, 0.0);
        }
        Item::Nuts => {
            for (k, (x, y, z)) in [(-0.07, 0.0, 0.0), (0.07, 0.0, 0.02), (0.0, 0.01, 0.07), (0.0, 0.10, 0.03)].into_iter().enumerate() {
                m.append(&model(Item::Nut), frame(vec3(x, y, z), k as f32 * 1.7, 0.5, 1.4));
            }
        }
        Item::Icicle => {
            let ice = vec3(0.72, 0.90, 1.0);
            m.rod(vec3(0.0, 0.16, 0.0), vec3(0.0, 0.04, 0.0), 0.050, 0.042, 7, ice, 0.1);
            m.rod(vec3(0.0, 0.04, 0.0), vec3(0.006, -0.10, 0.0), 0.042, 0.024, 7, ice * 0.94, 0.1);
            m.rod(vec3(0.006, -0.10, 0.0), vec3(0.0, -0.24, 0.0), 0.024, 0.003, 7, vec3(0.88, 0.97, 1.0), 0.0);
            m.blob(vec3(0.0, 0.17, 0.0), vec3(0.075, 0.035, 0.070), 0.10, 1, false, vec3(0.96, 0.98, 1.0), 0.2, 4);
        }
        Item::Cord => {
            // Aufgerolltes Seil mit Karabiner
            for k in 0..3 {
                let r = 0.15 - 0.012 * k as f32;
                let p = |j: i32| { let a = j as f32 / 18.0 * TAU; vec3(a.cos() * r, a.sin() * r * 0.8, 0.03 * k as f32 - 0.03) };
                (0..18).for_each(|j| m.rod(p(j), p(j + 1), 0.017, 0.017, 5, if j % 6 < 3 { vec3(0.98, 0.52, 0.14) } else { vec3(0.20, 0.36, 0.72) }, 0.0));
            }
            m.rod(vec3(0.0, 0.15, 0.0), vec3(0.0, -0.15, 0.03), 0.028, 0.028, 6, vec3(0.24, 0.24, 0.28), 0.0);
            m.rod(vec3(0.0, -0.13, 0.0), vec3(0.02, -0.23, 0.0), 0.016, 0.016, 6, crate::models::STEEL, 0.0);
        }
        Item::Chisel => {
            m.rod(vec3(0.0, 0.02, 0.0), vec3(0.0, 0.17, 0.0), 0.024, 0.030, 8, vec3(0.86, 0.60, 0.24), 0.2);
            m.disc(vec3(0.0, 0.171, 0.0), Vec3::Y, 0.030, 8, vec3(0.70, 0.46, 0.18), 0.0);
            m.rod(vec3(0.0, 0.02, 0.0), vec3(0.0, -0.12, 0.0), 0.014, 0.014, 6, crate::models::STEEL, 0.0);
            m.cuboid(vec3(0.0, -0.155, 0.0), vec3(0.026, 0.040, 0.007), crate::models::STEEL * 1.15);
        }
        Item::Mallet => {
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.20, 0.0), 0.016, 0.014, 7, vec3(0.62, 0.40, 0.20), 0.2);
            m.cuboid(vec3(0.0, 0.21, 0.0), vec3(0.036, 0.036, 0.075), vec3(0.42, 0.44, 0.48));
        }
        Item::Squirrel => {
            let fur = vec3(0.76, 0.36, 0.14);
            let pale = vec3(0.96, 0.88, 0.76);
            m.blob(vec3(0.0, 0.11, -0.02), vec3(0.070, 0.075, 0.115), 0.04, 2, false, fur, 0.4, 1);
            m.blob(vec3(0.0, 0.085, 0.02), vec3(0.052, 0.060, 0.090), 0.02, 2, false, pale, 0.2, 2);
            m.blob(vec3(0.0, 0.185, 0.115), vec3(0.055, 0.052, 0.062), 0.03, 2, false, fur * 1.05, 0.3, 3);
            m.blob(vec3(0.0, 0.168, 0.160), vec3(0.028, 0.024, 0.030), 0.0, 1, false, pale, 0.0, 4);
            m.blob(vec3(0.0, 0.178, 0.190), Vec3::splat(0.009), 0.0, 1, false, vec3(0.10, 0.07, 0.07), 0.0, 5);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.044 * s, 0.200, 0.135), Vec3::splat(0.013), 0.0, 1, false, vec3(0.05, 0.04, 0.05), 0.0, 6);
                m.rod(vec3(0.030 * s, 0.220, 0.095), vec3(0.040 * s, 0.290, 0.085), 0.018, 0.002, 5, fur * 0.8, 0.0);
                m.blob(vec3(0.050 * s, 0.050, -0.07), vec3(0.032, 0.050, 0.060), 0.0, 1, false, fur * 0.95, 0.2, 7);
                m.rod(vec3(0.045 * s, 0.015, -0.08), vec3(0.045 * s, 0.012, 0.00), 0.016, 0.012, 5, fur * 0.7, 0.0);
                m.rod(vec3(0.036 * s, 0.10, 0.075), vec3(0.030 * s, 0.015, 0.11), 0.017, 0.011, 5, fur * 0.9, 0.0);
            }
            // Buschiger Schwanz, oben nach hinten gerollt
            for (k, (y, z, r)) in [(0.10, -0.15, 0.040), (0.15, -0.20, 0.056), (0.22, -0.225, 0.068), (0.295, -0.225, 0.072), (0.36, -0.245, 0.062), (0.395, -0.295, 0.044)].into_iter().enumerate() {
                m.blob(vec3(0.0, y, z), vec3(r * 0.85, r, r), 0.10, 2, false, fur * (0.85 + 0.07 * k as f32), 0.7, 10 + k as i32);
            }
        }
        Item::Finch => {
            let (blue, red, dark) = (vec3(0.32, 0.50, 0.74), vec3(0.90, 0.46, 0.28), vec3(0.14, 0.14, 0.20));
            m.blob(vec3(0.0, 0.115, 0.0), vec3(0.052, 0.054, 0.085), 0.02, 2, false, blue, 0.2, 1);
            m.blob(vec3(0.0, 0.103, 0.028), vec3(0.044, 0.048, 0.066), 0.0, 2, false, red, 0.1, 2);
            m.blob(vec3(0.0, 0.175, 0.066), vec3(0.040, 0.038, 0.042), 0.0, 2, false, blue * 1.08, 0.1, 3);
            m.rod(vec3(0.0, 0.172, 0.100), vec3(0.0, 0.166, 0.138), 0.013, 0.001, 5, vec3(0.94, 0.72, 0.24), 0.0);
            m.block(vec3(0.0, 0.118, -0.115), vec3(0.020, 0.0, 0.0), vec3(0.0, 0.005, 0.0), vec3(0.0, 0.012, -0.055), dark);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.030 * s, 0.184, 0.086), Vec3::splat(0.008), 0.0, 1, false, dark, 0.0, 4);
                m.rod(vec3(0.020 * s, 0.075, 0.0), vec3(0.022 * s, 0.0, 0.008), 0.005, 0.005, 4, vec3(0.72, 0.44, 0.30), 0.0);
            }
        }
        Item::FinchWing => {
            let blue = vec3(0.26, 0.42, 0.66);
            for (k, (x, l)) in [(0.03, 0.050), (0.07, 0.056), (0.11, 0.048), (0.15, 0.032)].into_iter().enumerate() {
                m.cuboid(vec3(x, 0.0, -0.25 * l), vec3(0.022, 0.005, l), if k > 1 { blue * 0.7 } else { blue });
            }
        }
        _ => {}
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Tool;

    fn hold(g: &mut Game, n: i32, input: Input) {
        (0..n).for_each(|_| g.step_world(&input));
    }

    fn put(g: &mut Game, at: Vec3, turn: f32, off: f32) {
        let d = Vec2::from_angle(turn);
        let q = flat(at) - d * off;
        g.player.enter(crate::player::State::Ground);
        (g.player.pos, g.player.face, g.player.vel) = (vec3(q.x, g.world.height(q.x, q.y), q.y), d, Vec3::ZERO);
    }

    fn props(g: &Game, kind: impl Fn(&Prop) -> bool) -> Vec<Vec3> {
        let mut v: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| kind(p)).map(|p| p.pos).collect();
        v.sort_by(|a, b| a.length().total_cmp(&b.length()));
        v
    }

    /// Kisten bersten nach zwei Schlägen, mit Hammer wie mit Schläger, und immer kommt etwas zum Vorschein.
    #[test]
    fn crates_break_and_give_something() {
        for (seed, tool) in [(1, Tool::Hammer), (2, Tool::Bat), (3, Tool::Hands)] {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            g.things.balls.clear();
            hold(&mut g, 60, Input::default());
            let c = g.things.crates.iter().map(|c| c.pos).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
            let n = g.things.crates.len();
            put(&mut g, c, 0.0, 1.35);
            g.sports.tool = tool;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Smash(On::Crate(_), _))), "{tool:?}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            let bag = |s: &Sports| (s.points, s.nuts, s.icicles, s.chisel, s.cord || s.walkman, s.matches) != (0, 0, 0, false, false, 0) || s.knife || s.machete || s.bow || s.picker || s.band || s.spray + s.salt + s.drinks + s.bangers + s.coins + s.beans > 0 || s.pot || s.pail || s.stool || s.bowl || s.rope || s.net || s.feed > 0;
            assert!(!bag(&g.sports));
            hold(&mut g, 260, Input { act: true, ..Default::default() });
            assert_eq!((g.things.crates.len(), g.sports.smashed), (n - 1, 1));
            assert!(bag(&g.sports) && g.things.debris.iter().filter(|d| d.wood).count() >= 10);
        }
    }

    /// Alle neuen Funde kommen beim Zerschlagen, Graben und Suchen zusammen.
    #[test]
    fn new_finds_turn_up() {
        for seed in 0..6 {
            let mut s = Sports::default();
            let n = (0..200).find(|k| {
                s.crate_loot(hash(*k, seed, 3), Vec3::ZERO);
                s.nuts > 0 && s.icicles > 0 && s.chisel && s.cord && s.walkman && s.pail && s.stool
            });
            assert!(n.is_some_and(|n| n < 60), "{n:?}");
        }
    }

    /// Nüsse locken Eichhörnchen und Vögel an; wer rennt, verscheucht sie.
    #[test]
    fn nuts_bring_visitors() {
        for (seed, rush) in [(1, false), (2, true)] {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            g.sports.nuts = 1;
            g.sports.tool = Tool::Nuts;
            let tree = props(&g, |p| p.solid() > 0.0).into_iter().find(|t| {
                put(&mut g, *t, 1.0, 1.2);
                matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Nuts(_))))
            });
            assert!(tree.is_some());
            hold(&mut g, 3, Input { act: true, ..Default::default() });
            hold(&mut g, 150, Input::default());
            assert!(g.sports.nuts == 0 && g.things.feasts.len() == 1);
            hold(&mut g, 120 * 9, Input::default());
            let count = |g: &Game, i: Item| super::props(g).iter().filter(|(k, _)| *k == i).count();
            assert_eq!((count(&g, Item::Squirrel), count(&g, Item::Finch), g.sports.guests), (2, 3, 1));
            if rush {
                let d = flat(g.player.pos - g.things.feasts[0].at).normalize();
                g.player.vel = vec3(d.x, 0.0, d.y) * 6.0;
                hold(&mut g, 2, Input { dir: d, run: true, ..Default::default() });
                assert!(g.things.feasts[0].t > GO - 2.0);
            }
            hold(&mut g, 120 * 24, Input::default());
            assert!(g.things.feasts.is_empty());
        }
    }

    /// Aus einem Felsen wird eine Skulptur; das Motiv lässt sich am Anfang wechseln.
    #[test]
    fn rocks_become_sculptures() {
        for seed in 0..3 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            let rocks = props(&g, |p| p.kind == PropKind::Rock);
            let near = |g: &mut Game| rocks.iter().any(|t| {
                put(g, *t, 0.4, 1.5);
                matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Rock(..))))
            });
            assert!(!near(&mut g), "ohne Meißel geht es nicht");
            g.sports.chisel = true;
            assert!(near(&mut g));
            hold(&mut g, 100, Input { act: true, ..Default::default() });
            let was = g.things.statues[0].motif;
            g.step_world(&Input { act: true, cycle: 1, ..Default::default() });
            assert_eq!(g.things.statues[0].motif, (was + 1) % MOTIFS);
            // Pause machen und weiterarbeiten
            hold(&mut g, 100, Input::default());
            assert!(!g.things.statues[0].done() && matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Sculpt(0)))));
            hold(&mut g, 1200, Input { act: true, ..Default::default() });
            assert!(g.things.statues[0].done() && g.sports.statues == 1 && g.things.statues.len() == 1);
        }
    }
}
