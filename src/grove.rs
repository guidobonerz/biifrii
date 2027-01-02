//! Urwald: knorrige Eichen und Mammutbäume, bemooste Stämme, Farne, ein Bach, der sich zu einem
//! kleinen See hinabschlängelt, und dort eine Hütte. Die Bewohner stehen in `folk.rs`.
//!
//! Bäume, Hütte und Tiere stammen aus Higgsfield, `tools/build_wood.py` macht daraus `assets/wood.bin`.

use crate::drive::yaw_of;
use crate::game::{Bit, Bits, Game};
use crate::models::{Model, PropVert};
use crate::relics::Solid;
use crate::things::flat;
use crate::world::{CHUNK, Prop, PropKind, Spot, World, hash, noise, smooth, unit};
use macroquad::math::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;
use std::sync::LazyLock;

/// Ganz Urwald bis hier, ab `WIDE` unberührtes Gelände.
const DENSE: f32 = 50.0;
pub const WIDE: f32 = 62.0;
/// Mitte des Sees und Platz der Hütte, von der Waldmitte aus (seitlich, voraus)
const LAKE: Vec2 = vec2(0.0, 28.0);
const HUT: Vec2 = vec2(-16.5, 30.0);
const DEEP: f32 = -2.2;
/// Höhe des Ufers und des Platzes um die Hütte
const SHORE: f32 = 1.15;
/// Quelle und Mündung des Bachs, Stufen mit kleinen Wasserfällen, Höhe einer Stufe
const BROOK: (f32, f32) = (-46.0, 22.0);
const STEPS: f32 = 6.0;
const DROP: f32 = 0.8;
/// So weit reicht der Spiegel des Bachs zur Seite; die Böschung ist dort schon höher.
const BED: f32 = 3.2;
/// Steg von der Hütte aufs Wasser: von, bis, Höhe, halbe Breite
const PIER: (f32, f32, f32, f32) = (-11.6, -5.4, 0.42, 0.62);
/// Umgestürzter Stamm: halbe Länge, halbe Dicke, Oberkante
const LOG: (f32, f32, f32) = (3.3, 0.52, 1.20);
/// Hütte: halbe Grundfläche, Fenster (vor, zurück), Schornstein
const WALLS: Vec2 = vec2(2.05, 2.15);
const RIDGE: f32 = 5.0;
const CHIMNEY: Vec3 = vec3(1.45, 5.3, -0.9);

/// Körper in `wood.bin`, Reihenfolge wie in `tools/build_wood.py`
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    OakA,
    OakAFar,
    OakB,
    OakBFar,
    Sequoia,
    SequoiaFar,
    Log,
    Hut,
    Fox,
    FoxFore,
    FoxHind,
    Badger,
    BadgerFore,
    BadgerHind,
    Hedgehog,
    Owl,
    OwlHead,
}

static PARTS: LazyLock<Vec<Model>> = LazyLock::new(|| read(include_bytes!("../assets/wood.bin")));

fn read(b: &[u8]) -> Vec<Model> {
    let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().expect("vier Bytes"));
    let real = |at: usize| f32::from_bits(word(at));
    let mut at = 4;
    (0..word(0)).map(|_| {
        let (n, m) = (word(at) as usize, word(at + 4) as usize);
        at += 8;
        let v = (0..n).map(|k| {
            let p = at + k * 19;
            let dir = |i: usize| b[p + 12 + i] as i8 as f32;
            let tone = |i: usize| b[p + 15 + i] as f32 / 255.0;
            // 255: erleuchtetes Fenster, die Farbe ist überhell
            let lit = b[p + 18] == 255;
            PropVert {
                pos: vec3(real(p), real(p + 4), real(p + 8)),
                normal: vec3(dir(0), dir(1), dir(2)).normalize_or(Vec3::Y),
                color: vec3(tone(0), tone(1), tone(2)) * if lit { 2.4 } else { 1.0 },
                rough: if lit { 0.0 } else { b[p + 18] as f32 / 10.0 },
            }
        }).collect();
        at += n * 19;
        let i = (0..m).map(|k| u16::from_le_bytes([b[at + k * 2], b[at + k * 2 + 1]]) as u32).collect();
        at += m * 2;
        Model { v, i }
    }).collect()
}

pub fn part(p: Part) -> Model {
    PARTS[p as usize].clone()
}

/// Stamm eines Baumriesen: Halbmesser und Höhe, bis zu der er im Weg steht.
pub fn bulk(p: &Prop) -> Option<(f32, f32)> {
    let k = crate::models::scale(p);
    match p.kind {
        PropKind::Oak => Some((1.85 * k, 6.0 * k)),
        PropKind::Sequoia => Some((2.7 * k, 30.0 * k)),
        _ => None,
    }
}

/// Umgestürzter Baum: Mitte und Richtung des Stamms (mit Gefälle)
#[derive(Clone, Copy, Debug)]
pub struct Log {
    pub pos: Vec3,
    pub dir: Vec3,
}

impl Log {
    fn frame(&self) -> Mat4 {
        let x = Vec3::Y.cross(self.dir).normalize();
        Mat4::from_rotation_translation(Quat::from_mat3(&Mat3::from_cols(x, self.dir.cross(x), self.dir)), self.pos)
    }

    /// Ein Punkt oben auf dem Stamm, `t` von -1 bis 1.
    pub fn top(&self, t: f32) -> Vec3 {
        self.pos + self.dir * LOG.0 * t + Vec3::Y * LOG.2
    }

    /// Kurze Stücke, damit man auch auf einem schrägen Stamm balancieren kann.
    fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        const N: i32 = 8;
        let d = flat(self.dir).normalize();
        (0..N).map(move |k| {
            let q = self.top((2 * k + 1) as f32 / N as f32 - 1.0);
            Solid { mid: flat(q), axis: d, half: vec2(LOG.0 / N as f32, LOG.1), low: q.y - LOG.2 - 0.3, top: q.y, metal: false, roof: false }
        })
    }
}

pub struct Grove {
    /// Mitte des Walds, Blick zum See
    pub spot: Spot,
    seed: u32,
    /// Lauf des Bachs, alle halbe Meter ein Punkt, von der Quelle an
    pub line: Vec<Vec2>,
    pub logs: Vec<Log>,
    /// Die Baumriesen: Ort, Art, Zufall
    giants: Vec<(Vec2, PropKind, u32)>,
    eyes: Vec<(Vec2, u32)>,
}

/// Waldboden ohne Bach und See, `y` in Richtung See
fn plane(y: f32) -> f32 {
    1.35 + 4.8 * ((20.0 - y) / 66.0).clamp(0.0, 1.25)
}

/// Spiegel des Bachs: flache Strecken, dazwischen kleine Stufen
fn spill(y: f32) -> f32 {
    let t = ((19.0 - y) / 65.0).max(0.0) * STEPS;
    DROP * (t.floor() + smooth(0.0, 0.25, t.fract()))
}

impl Grove {
    fn bare(spot: Spot, seed: u32) -> Self {
        let (a, b) = (unit(hash(1, 2, seed)) * TAU, unit(hash(3, 4, seed)) * TAU);
        let wind = |y: f32| smooth(-52.0, -38.0, y) * (1.0 - smooth(6.0, 20.0, y)) * (8.5 * (0.17 * y + a).sin() + 2.6 * (0.41 * y + b).sin());
        let line = (0..=((BROOK.1 - BROOK.0) * 2.0) as i32).map(|k| BROOK.0 + k as f32 * 0.5).map(|y| vec2(wind(y), y)).collect();
        Grove { spot, seed, line, logs: Vec::new(), giants: Vec::new(), eyes: Vec::new() }
    }

    /// Sucht weit genug vom Start einen Platz, an dem Wald und Umland gut zusammenpassen.
    /// `free`: So weit ist es von dort bis zum nächsten besonderen Ort.
    pub fn find(seed: u32, at: &dyn Fn(Vec2) -> (f32, f32), free: &dyn Fn(Vec2) -> f32) -> Option<Self> {
        let mut best: Option<(f32, Spot)> = None;
        for r in (0..28).map(|i| 108.0 + 12.0 * i as f32) {
            let n = (r * TAU / 14.0) as i32;
            for k in 0..n {
                let p = (Vec2::from_angle((k as f32 + unit(seed)) / n as f32 * TAU) * r).round();
                if free(p) < WIDE + 7.0 {
                    continue;
                }
                let rim: Vec<(Vec2, f32)> = (0..24).map(|k| Vec2::from_angle(k as f32 * TAU / 24.0) * 57.0).map(|d| (d, at(p + d).1)).collect();
                for a in 0..8 {
                    let spot = Spot { pos: vec3(p.x, 0.0, p.y), dir: Vec2::from_angle(a as f32 * TAU / 8.0), top: 0.0 };
                    // Steile Ränder wären Kletterwände, und im Wasser soll er auch nicht stehen
                    let gap = rim.iter().map(|(d, h)| { let off = (h - plane(spot.local(p + *d).y)).abs(); if *h < 0.6 { off + 3.0 } else { off } }).fold(0.0, f32::max);
                    if best.as_ref().is_none_or(|b| gap + 0.01 * r < b.0) {
                        best = Some((gap + 0.01 * r, spot));
                    }
                }
            }
            if best.as_ref().is_some_and(|b| b.0 < 5.5 + 0.01 * r) {
                break;
            }
        }
        best.map(|(_, mut spot)| {
            spot.pos.y = plane(0.0);
            let mut g = Self::bare(spot, hash(7, 7, seed));
            g.logs = g.fell();
            g.giants = g.sprout();
            g.eyes = g.lairs();
            g
        })
    }

    /// Abstand zum Waldrand, innen negativ.
    pub fn off(&self, p: Vec2) -> f32 {
        flat(self.spot.pos).distance(p) - WIDE
    }

    /// Mitten im Wald, nicht nur am Rand?
    pub fn holds(&self, p: Vec2) -> bool {
        self.off(p) < DENSE + 4.0 - WIDE
    }

    /// Abstand zur Mitte des Bachs und dessen Spiegel dort.
    fn brook(&self, l: Vec2) -> (f32, f32) {
        // So weit schlängelt er sich nie zur Seite
        if l.x.abs() > 21.0 {
            return (99.0, 0.0);
        }
        let k = ((l.y - BROOK.0) * 2.0).round() as i32;
        let n = self.line.len() as i32 - 1;
        let near = ((k - 22).clamp(0, n)..=(k + 22).clamp(0, n)).map(|i| self.line[i as usize]).min_by(|a, b| a.distance_squared(l).total_cmp(&b.distance_squared(l)));
        near.map_or((99.0, 0.0), |q| (q.distance(l), spill(q.y)))
    }

    /// Abstand zur Seemitte, das Ufer ist etwas ausgebuchtet.
    fn lake(&self, l: Vec2) -> f32 {
        let d = l - LAKE;
        let a = d.y.atan2(d.x);
        d.length() * (1.0 + 0.08 * (a * 2.0 + 0.9).sin() + 0.05 * (a * 5.0).cos())
    }

    /// Waldboden an der Stelle `l`.
    fn bed(&self, l: Vec2) -> f32 {
        let bump = |s: f64, k: u32| noise(l.x as f64 / s + 0.3, l.y as f64 / s + 0.7, self.seed ^ k);
        let r = self.lake(l);
        let (d, level) = self.brook(l);
        let wild = plane(l.y) + 0.75 * bump(17.0, 1) + 0.35 * bump(6.5, 2);
        let calm = (1.0 - smooth(4.5, 8.0, l.distance(HUT))).max(1.0 - smooth(12.0, 21.0, r));
        let mut h = wild + (SHORE - wild) * calm;
        // Böschung, dann das Bachbett
        let bank = level + 0.24;
        h = bank + (h.max(bank) - bank) * smooth(2.3, 7.0, d);
        h += (level - 0.38 - h) * (1.0 - smooth(0.6, 2.2, d));
        if r < 13.0 { h.min(DEEP + (SHORE - DEEP) * smooth(3.5, 13.0, r)) } else { h }
    }

    /// Gelände im Wald, am Rand läuft es ins Umland aus.
    pub fn carve(&self, p: Vec2, h: f32, rim: f32) -> Option<(f32, f32)> {
        let off = self.off(p);
        if off > 6.0 {
            return None;
        }
        // Schluchten enden vor dem Wald
        let h = h + (rim - h) * (1.0 - smooth(0.5, 6.0, off));
        let k = 1.0 - smooth(DENSE - WIDE, 0.0, off);
        if k <= 0.0 {
            return Some((h, rim));
        }
        let b = self.bed(self.spot.local(p));
        Some((h + (b - h) * k, rim + (b - rim) * k))
    }

    /// Spiegel des Bachs; der See liegt auf der Höhe aller anderen.
    pub fn level(&self, p: Vec2) -> Option<f32> {
        if self.off(p) > DENSE - WIDE {
            return None;
        }
        let l = self.spot.local(p);
        if l.x.abs() > 11.2 + BED {
            return None;
        }
        let (d, level) = self.brook(l);
        (d < BED && level > 0.0).then_some(level)
    }

    /// Wie düster ist es hier (0..1)? Unter dichten Kronen mehr, am See scheint die Sonne.
    pub fn gloom(&self, p: Vec2) -> f32 {
        let off = self.off(p);
        if off > 0.0 {
            return 0.0;
        }
        let l = self.spot.local(p);
        let patch = smooth(-0.25, 0.35, noise(l.x as f64 / 27.0 + 0.4, l.y as f64 / 27.0 + 0.2, self.seed ^ 9));
        (1.0 - smooth(-22.0, -2.0, off)) * (0.25 + 0.75 * patch) * smooth(13.0, 27.0, self.lake(l))
    }

    /// Wie viel Waldboden liegt hier statt Gras (0..1)?
    pub fn soil(&self, p: Vec2) -> f32 {
        let off = self.off(p);
        if off > 0.0 { 0.0 } else { (1.0 - smooth(-14.0, -1.0, off)) * (0.15 + 0.85 * smooth(12.0, 20.0, self.lake(self.spot.local(p)))) }
    }

    /// Verdeckt ein Baumriese oder die Hütte der Kamera bei `q` den Blick auf `focus`?
    pub fn blocks(&self, focus: Vec3, q: Vec3) -> bool {
        if self.off(flat(q)) > 0.0 {
            return false;
        }
        let hut = self.hut();
        let l = hut.local(flat(q));
        let y = q.y - hut.pos.y;
        if y < RIDGE && l.y.abs() < WALLS.y + 0.6 && l.x.abs() < (WALLS.x + 0.6).min(0.5 + RIDGE - y) {
            return true;
        }
        self.giants.iter().filter(|(p, ..)| p.distance_squared(flat(q)) < 16.0).any(|(p, kind, seed)| {
            let (slim, high) = bulk(&Prop { pos: Vec3::ZERO, kind: *kind, seed: *seed }).unwrap_or((0.0, 0.0));
            // Wurzelanläufe laden unten aus; steht die Figur schon dazwischen, zählt nur der Stamm
            let r = (slim + 0.7 * (1.0 - (q.y - focus.y).max(0.0) / 5.0).max(0.0)).min((p.distance(flat(focus)) - 0.3).max(slim));
            q.y < focus.y + high && p.distance(flat(q)) < r
        })
    }

    /// Steht hier kein Baumriese?
    pub fn open(&self, p: Vec2, r: f32) -> bool {
        self.giants.iter().all(|(q, kind, _)| q.distance(p) > r + if *kind == PropKind::Oak { 2.0 } else { 2.9 })
    }

    pub fn at(&self, l: Vec2) -> Vec2 {
        self.spot.place(l.x, l.y)
    }

    pub fn hut(&self) -> Spot {
        let p = self.at(HUT);
        Spot { pos: vec3(p.x, SHORE, p.y), dir: (self.at(HUT + Vec2::X) - p).normalize(), top: SHORE + RIDGE }
    }

    /// Bleibt dieser Ort für Hütte, Steg und Weg dorthin frei?
    fn kept(&self, l: Vec2, r: f32) -> bool {
        l.distance(HUT) < 4.6 + r || ((l.y - HUT.y).abs() < 1.5 + r && (HUT.x..0.0).contains(&l.x))
    }

    /// Umgestürzte Stämme; zwei davon liegen quer über dem Bach.
    fn fell(&self) -> Vec<Log> {
        let mut out: Vec<(Vec2, Log)> = Vec::new();
        let mut lay = |l: Vec2, a: Vec2, over: bool| {
            let ends = [-1.0, 1.0].map(|s| self.bed(l + a * LOG.0 * 0.85 * s));
            if (ends[0] - ends[1]).abs() > 1.6 || self.kept(l, 3.5) || self.lake(l) < 17.0 || out.iter().any(|q| q.0.distance(l) < 10.0) {
                return;
            }
            // Über dem Bach liegt er auf beiden Ufern, sonst schmiegt er sich an den Boden
            let mid = if over { (ends[0] + ends[1]) / 2.0 - 0.10 } else { ((ends[0] + ends[1]) / 2.0).min(self.bed(l)) - 0.05 };
            let (p, q) = (self.at(l), self.at(l + a));
            let d = q - p;
            let dir = vec3(d.x, (ends[1] - ends[0]) / (LOG.0 * 1.7), d.y).normalize();
            out.push((l, Log { pos: vec3(p.x, mid, p.y), dir }));
        };
        for (k, y) in [(0, -9.0), (1, -30.0)] {
            // Wo der Bach gerade läuft, quer hinüber
            let i = ((y + 5.0 * unit(hash(k, 5, self.seed)) - BROOK.0) * 2.0) as usize;
            let along = (self.line[i + 2] - self.line[i - 2]).normalize();
            lay(self.line[i], along.perp(), true);
        }
        for k in 0..160 {
            let u = |n: i32| unit(hash(k, n, self.seed ^ 41));
            let l = Vec2::from_angle(u(1) * TAU) * 47.0 * u(2).sqrt();
            if self.brook(l).0 > 6.0 {
                lay(l, Vec2::from_angle(u(3) * TAU), false);
            }
        }
        out.truncate(15);
        out.into_iter().map(|q| q.1).collect()
    }

    /// Verteilt die Baumriesen mit Abstand zueinander, zu Bach, See, Hütte und Stämmen.
    fn sprout(&self) -> Vec<(Vec2, PropKind, u32)> {
        let mut out: Vec<(Vec2, PropKind, u32)> = Vec::new();
        for k in 0..1500 {
            let u = |n: i32| unit(hash(k, n, self.seed ^ 51));
            let l = Vec2::from_angle(u(1) * TAU) * 56.0 * u(2).sqrt();
            let p = self.at(l);
            // Mammutbäume stehen in Gruppen beisammen
            let high = noise(l.x as f64 / 22.0, l.y as f64 / 22.0, self.seed ^ 3) + 0.5 * (u(3) - 0.5) > 0.12;
            let (kind, r) = if high { (PropKind::Sequoia, 3.0) } else { (PropKind::Oak, 2.1) };
            let room = |q: &(Vec2, PropKind, u32)| q.0.distance(p) > if q.1 == kind && high { 7.6 } else { 8.4 };
            let dry = self.brook(l).0 > r + 1.9 && self.lake(l) > 16.5 && !self.kept(l, r + 2.0);
            let clear = self.logs.iter().all(|q| (-4..=4).all(|t| flat(q.top(t as f32 / 4.0)).distance(p) > r + 1.3));
            if dry && clear && out.iter().all(room) {
                out.push((p, kind, hash(k, 8, self.seed)));
            }
        }
        out
    }

    /// Alles, was in diesem Landschaftsstück wächst.
    pub fn plants(&self, w: &World, key: (i32, i32), height: &dyn Fn(Vec2) -> f32, out: &mut Vec<Prop>) {
        let corner = vec2((key.0 * CHUNK) as f32, (key.1 * CHUNK) as f32);
        if self.off(corner + 16.0) > 24.0 {
            return;
        }
        let own = |p: Vec2| (p - corner).cmpge(Vec2::ZERO).all() && (p - corner).cmplt(Vec2::splat(CHUNK as f32 - 0.01)).all();
        for (p, kind, seed) in self.giants.iter().filter(|q| own(q.0)) {
            out.push(Prop { pos: vec3(p.x, height(*p), p.y), kind: *kind, seed: *seed });
        }
        for i in 0..430 {
            let (k, k2) = (hash(key.0 * 131 + i, key.1, self.seed ^ 61), hash(key.0, key.1 * 137 + i, self.seed ^ 62));
            let p = corner + vec2(unit(k), unit(k2)) * (CHUNK as f32 - 0.02);
            if !self.holds(p) || w.cleared(p, true) {
                continue;
            }
            let l = self.spot.local(p);
            let (d, r) = (self.brook(l).0, self.lake(l));
            let free = |r: f32| self.giants.iter().all(|q| q.0.distance(p) > r) && self.logs.iter().all(|q| (-3..=3).all(|t| flat(q.top(t as f32 / 3.0)).distance(p) > 1.0));
            if r < 11.5 || d < 1.5 || self.kept(l, 0.3) || !free(2.9) {
                continue;
            }
            // Farne stehen in Horsten, am Bach besonders dicht; um den See wachsen Gras und Blumen
            let patch = noise(l.x as f64 / 9.0, l.y as f64 / 9.0, self.seed ^ 5) + 0.35 * (1.0 - smooth(3.0, 9.0, d));
            let u = unit(k ^ (k2 << 3));
            let kind = if r < 18.0 {
                if u < 0.45 { PropKind::Grass } else if u < 0.62 { PropKind::Flower } else if u < 0.70 { PropKind::Fern } else { continue }
            } else if u < 0.30 + 0.9 * patch.max(-0.3) {
                PropKind::Fern
            } else if u > 0.965 {
                PropKind::Bush
            } else if u > 0.92 {
                PropKind::Moss
            } else {
                continue;
            };
            out.push(Prop { pos: vec3(p.x, height(p), p.y), kind, seed: k2 });
        }
    }

    /// Hütte, Steg und die umgestürzten Stämme als feste Körper
    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let hut = self.hut();
        let mut out = vec![(part(Part::Hut), hut.frame(), 4.5), (pier(), Mat4::from_translation(Vec3::ZERO) * self.pier_frame(), 5.0)];
        out.extend(self.logs.iter().map(|q| (part(Part::Log), q.frame(), 4.5)));
        out
    }

    fn pier_frame(&self) -> Mat4 {
        let p = self.at(vec2(0.0, HUT.y));
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.hut().dir)), vec3(p.x, 0.0, p.y))
    }

    pub fn solids(&self) -> Vec<Solid> {
        let hut = self.hut();
        let d = hut.dir;
        let mid = self.at(vec2((PIER.0 + PIER.1) / 2.0, HUT.y));
        let deck = Solid { mid, axis: d, half: vec2((PIER.1 - PIER.0) / 2.0, PIER.3), low: PIER.2 - 0.14, top: PIER.2, metal: false, roof: true };
        let house = Solid { mid: flat(hut.pos), axis: vec2(d.y, -d.x), half: WALLS, low: hut.pos.y - 0.5, top: hut.top, metal: false, roof: false };
        self.logs.iter().flat_map(|q| q.solids()).chain([deck, house]).collect()
    }

    /// Hier sitzen die Eulen: auf dem Dachfirst und auf einigen Stämmen. Dazu ihre Blickrichtung.
    pub fn perches(&self) -> Vec<(Vec3, f32)> {
        let hut = self.hut();
        let roof = hut.place(0.0, 1.6);
        let mut out = vec![(vec3(roof.x, hut.top + 0.06, roof.y), yaw_of(hut.dir))];
        out.extend(self.logs.iter().enumerate().filter(|(k, _)| k % 4 == 2).map(|(k, q)| (q.top(0.55), k as f32 * 2.1)));
        out
    }

    /// Lichtbahnen, die durch das Kronendach fallen: Fuß und Halbmesser
    pub fn shafts(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        (0..46).filter_map(|k| {
            let u = |n: i32| unit(hash(k, n, self.seed ^ 71));
            let p = self.at(Vec2::from_angle(u(1) * TAU) * 46.0 * u(2).sqrt());
            (self.giants.iter().all(|q| q.0.distance(p) > 3.6) && self.lake(self.spot.local(p)) > 14.0).then_some((p, 0.35 + 0.5 * u(3)))
        })
    }

    /// Dunkle Stellen, von denen aus jemand die Figur beobachtet: Ort und Zufall
    fn lairs(&self) -> Vec<(Vec2, u32)> {
        let mut out: Vec<(Vec2, u32)> = Vec::new();
        for k in 0..600 {
            let u = |n: i32| unit(hash(k, n, self.seed ^ 91));
            let l = Vec2::from_angle(u(1) * TAU) * 45.0 * u(2).sqrt();
            let p = self.at(l);
            let hidden = self.gloom(p) > 0.55 && self.open(p, 0.3) && !self.open(p, 2.2) && self.brook(l).0 > 3.0;
            if hidden && out.iter().all(|q| q.0.distance(p) > 6.0) {
                out.push((p, hash(k, 5, self.seed)));
            }
        }
        out
    }

    /// Augenpaare im Dunkeln: Ort, wie weit offen (0..1), Zufall. Sie blinzeln, kommen und gehen,
    /// und wer näher kommt, findet niemanden.
    pub fn eyes(&self, w: &World, me: Vec2, time: f32) -> Vec<(Vec3, f32, u32)> {
        if self.off(me) > 20.0 {
            return Vec::new();
        }
        self.eyes.iter().filter_map(|&(p, k)| {
            let d = p.distance(me);
            let u = |n: u32| unit(hash(k as i32, n as i32, 17));
            let shy = smooth(5.5, 7.5, d) * (1.0 - smooth(30.0, 34.0, d));
            let t = (time / (16.0 + 10.0 * u(1)) + u(2)).fract();
            let there = smooth(0.0, 0.012, t) * (1.0 - smooth(0.62, 0.632, t));
            // Ab und zu blinzelt es, manchmal zweimal
            let b = (time / (2.8 + 2.5 * u(3)) + u(4)).fract() * 4.0;
            let blink = smooth(0.03, 0.10, (b - 0.1).abs()).min(if u(5) > 0.5 { smooth(0.03, 0.10, (b - 0.4).abs()) } else { 1.0 });
            let open = shy * there * blink;
            (open > 0.03).then(|| (vec3(p.x, w.height(p.x, p.y) + 0.45 + 0.75 * u(6), p.y), open, k))
        }).collect()
    }

    /// Glühwürmchen über Farnen und Bach: Ort und Helligkeit
    pub fn sparks(&self, w: &World, near: Vec2, time: f32) -> Vec<(Vec3, f32)> {
        if self.off(near) > 30.0 {
            return Vec::new();
        }
        (0..150).filter_map(|k| {
            let u = |n: i32| unit(hash(k, n, self.seed ^ 81));
            let home = self.at(Vec2::from_angle(u(1) * TAU) * 48.0 * u(2).sqrt());
            if home.distance(near) > 32.0 {
                return None;
            }
            let t = time * (0.25 + 0.25 * u(3)) + 40.0 * u(4);
            let q = home + vec2((t * 1.3).sin() + 0.5 * (t * 2.9).cos(), (t * 1.1).cos() + 0.5 * (t * 2.3).sin()) * 1.3;
            let pulse = smooth(0.1, 0.9, (time * (0.7 + 0.5 * u(5)) + 9.0 * u(6)).sin()) * (0.15 + self.gloom(q)).min(1.0);
            (pulse > 0.05).then(|| (vec3(q.x, w.height(q.x, q.y).max(w.water(q.x, q.y)) + 0.7 + 0.5 * u(7) + 0.35 * (t * 1.9).sin(), q.y), pulse))
        }).collect()
    }
}

/// Steg auf Pfählen, im Koordinatensystem der Hütte: +z aufs Wasser hinaus
fn pier() -> Model {
    let mut m = Model::default();
    let wood = vec3(0.46, 0.34, 0.23);
    let n = ((PIER.1 - PIER.0) / 0.30) as i32;
    for k in 0..n {
        let j = unit(hash(k, 1, 5));
        let z = PIER.0 + (k as f32 + 0.5) * 0.30;
        m.cuboid(vec3(0.03 * (j - 0.5), PIER.2 - 0.04, z), vec3(PIER.3 + 0.05 * j, 0.04, 0.135), wood * (0.85 + 0.3 * j));
    }
    for x in [-0.5, 0.5] {
        m.cuboid(vec3(x, PIER.2 - 0.12, (PIER.0 + PIER.1) / 2.0), vec3(0.06, 0.05, (PIER.1 - PIER.0) / 2.0), wood * 0.7);
        for z in [PIER.0 + 1.0, PIER.0 + 3.2, PIER.1 - 0.15] {
            m.rod(vec3(x * 1.2, -2.4, z), vec3(x * 1.2, PIER.2 + 0.16, z), 0.085, 0.075, 7, wood * 0.75, 2.3);
        }
    }
    m
}

/// Farn: ein Kranz überhängender Wedel, jeder aus Fiederpaaren, die zur Spitze hin kleiner werden
pub fn fern(v: i32) -> Model {
    let mut m = Model::default();
    let n = 7 + v;
    for k in 0..n {
        let j = unit(hash(k, v, 91));
        let a = (k as f32 + 0.5 * j) / n as f32 * TAU;
        let (out, side) = (vec3(a.cos(), 0.0, a.sin()), vec3(-a.sin(), 0.0, a.cos()));
        let (long, high) = (0.95 + 0.35 * j, 0.62 + 0.22 * unit(hash(k, v, 92)));
        // Der Wedel steigt auf und hängt dann über
        let at = |t: f32| out * long * t + Vec3::Y * (high * (2.3 * t - 1.75 * t * t) - 0.04);
        let tone = vec3(0.23, 0.47, 0.17) * (0.82 + 0.36 * j);
        const S: i32 = 7;
        for s in 0..S {
            let (p, q) = (at(s as f32 / S as f32), at((s + 1) as f32 / S as f32));
            let t = (s as f32 + 0.5) / S as f32;
            let w = 0.25 * (1.0 - t).powf(0.7) * smooth(0.0, 0.25, t + 0.12);
            let up = (q - p).cross(side).normalize();
            let up = if up.y < 0.0 { -up } else { up };
            for e in [-1.0, 1.0] {
                // Fiederblatt: vom Stiel nach außen und leicht nach vorn
                let c = tone * (0.85 + 0.4 * t);
                let tip = p.lerp(q, 1.15) + side * w * e - Vec3::Y * 0.10 * w;
                let i = [(p, up), (q, up), (tip, up + side * e * 0.5), (p.lerp(q, 0.25) + side * w * e * 0.55, up)].map(|(x, y)| m.vert(x, y, c, 0.5));
                m.i.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
            }
        }
    }
    m
}

/// Bemooster Stein
pub fn moss(v: i32, fine: u32) -> Model {
    let mut m = Model::default();
    let r = 0.50 + 0.14 * v as f32;
    m.blob(vec3(0.0, r * 0.25, 0.0), vec3(r * 1.2, r * 0.75, r), 0.14, 1, true, vec3(0.40, 0.41, 0.40), 0.4, v + 120);
    m.blob(vec3(0.03, r * 0.42, 0.02), vec3(r * 1.12, r * 0.68, r * 0.94), 0.10, fine, false, vec3(0.25, 0.42, 0.14), 1.0, v + 130);
    m.blob(vec3(r * 0.95, 0.04, r * 0.4), vec3(0.42, 0.34, 0.38) * r, 0.14, fine.min(1), false, vec3(0.28, 0.44, 0.16), 1.0, v + 140);
    m
}

// ---------- Anbindung ----------

pub fn update(g: &mut Game) {
    let Some(q) = &g.world.grove else { return };
    let me = g.player.pos;
    let off = q.off(flat(me));
    if off > 60.0 {
        return;
    }
    // Rauch aus dem Schornstein
    let hut = q.hut();
    if g.tick % 34 == 0 && hut.pos.distance(me) < 75.0 {
        let c = hut.place(0.0, 0.0);
        let k = Quat::from_rotation_y(yaw_of(hut.dir)) * CHIMNEY;
        let j = unit(hash(g.tick, 3, 9)) - 0.5;
        g.bits.push(Bit { pos: vec3(c.x, hut.pos.y, c.y) + k, vel: vec3(0.25 + 0.2 * j, 0.5, 0.2 * j), life: 3.2, kind: Bits::Smoke });
    }
    // Gischt an den Stufen des Bachs
    if g.tick % 9 == 0 {
        for n in 0..STEPS as i32 {
            let y = 19.0 - (n as f32 + 0.06) * 65.0 / STEPS;
            let i = (((y - BROOK.0) * 2.0).max(0.0) as usize).min(q.line.len() - 1);
            let j = |s: i32| unit(hash(g.tick, n, s as u32)) - 0.5;
            let p = q.at(q.line[i]) + vec2(j(1), j(2)) * 1.3;
            if p.distance(flat(me)) < 26.0 {
                g.bits.push(Bit { pos: vec3(p.x, spill(y) + 0.06, p.y), vel: vec3(j(3), 1.0 + j(4), j(5)), life: 0.4, kind: Bits::Drop });
            }
        }
    }
    if off < -16.0 && !std::mem::replace(&mut g.sports.wooded, true) {
        g.sports.points += 25;
        g.sports.noises.push(crate::sports::Noise::Found);
        g.sports.message = Some(("EIN URALTER WALD... WER HIER WOHL WOHNT? +25".to_string(), 3.6));
    }
}

/// Vor der Tür der Hütte
pub fn hint(g: &Game) -> Option<&'static str> {
    let hut = g.world.grove.as_ref()?.hut();
    let l = hut.local(flat(g.player.pos));
    (l.x.abs() < 1.3 && (1.8..3.9).contains(&l.y)).then_some("DRINNEN BRENNT LICHT, ABER NIEMAND MACHT AUF.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{Input, State};
    use crate::world::WATER;

    /// Alle Teile aus Higgsfield sind da, und die Indizes passen.
    #[test]
    fn parts_are_complete() {
        assert_eq!(PARTS.len(), Part::OwlHead as usize + 1);
        for (k, m) in PARTS.iter().enumerate() {
            assert!(m.i.len() > 300 && m.i.iter().all(|i| (*i as usize) < m.v.len()), "Teil {k}");
            assert!(m.v.iter().all(|v| v.pos.is_finite() && v.pos.length() < 45.0), "Teil {k}");
        }
        assert!(part(Part::Hut).v.iter().any(|v| v.color.max_element() > 1.2), "keine erleuchteten Fenster");
    }

    /// Fast jede Welt hat einen Urwald, weit weg vom Start und mit allem, was dazugehört.
    #[test]
    fn worlds_have_a_forest() {
        let mut found = 0;
        for seed in 0..16 {
            let w = World::new(seed);
            let Some(g) = &w.grove else { println!("Welt {seed}: kein Urwald"); continue };
            found += 1;
            let mid = flat(g.spot.pos);
            let oaks = g.giants.iter().filter(|q| q.1 == PropKind::Oak).count();
            println!("Welt {seed}: {mid}, {oaks} Eichen, {} Mammutbäume, {} Stämme, {} Augenpaare", g.giants.len() - oaks, g.logs.len(), g.eyes.len());
            assert!(mid.length() > 100.0);
            assert!(oaks >= 6 && g.giants.len() - oaks >= 6 && g.logs.len() >= 5 && g.eyes.len() >= 5, "Welt {seed}");
            // Von den meisten Seiten kommt man zu Fuß hinein
            let open = (0..48).filter(|k| (40..72).all(|r| { let p = mid + Vec2::from_angle(*k as f32 * TAU / 48.0) * r as f32; w.slope(p.x, p.y, 0.7).length() < 1.1 && w.height(p.x, p.y) > w.water(p.x, p.y) - 1.2 })).count();
            println!("    offen: {open} von 48");
            assert!(open >= 12, "Welt {seed}: nur {open} von 48 Wegen hinein");
            // Der Bach fällt bis zum See und führt überall Wasser
            let mut last = f32::MAX;
            for l in g.line.iter().filter(|l| l.y > -42.0 && g.lake(**l) > 12.0) {
                let p = g.at(*l);
                let level = w.water(p.x, p.y);
                assert!(level <= last + 0.001, "Welt {seed}: Bach fließt bergauf bei {l}");
                assert!((0.1..0.8).contains(&(level - w.height(p.x, p.y))), "Welt {seed}: Bachtiefe {} bei {l}", level - w.height(p.x, p.y));
                last = level;
            }
            // See, Ufer und Hütte
            let lake = g.at(LAKE);
            assert!((w.height(lake.x, lake.y) - WATER - DEEP).abs() < 0.3);
            let hut = g.hut();
            for (x, z) in [(0.0, 0.0), (2.5, 2.5), (-2.5, 2.5), (2.5, -2.5), (-2.5, -2.5), (0.0, 3.5)] {
                let p = hut.place(x, z);
                assert!((w.height(p.x, p.y) - SHORE).abs() < 0.3, "Welt {seed}: Hütte steht schief, {} bei {x},{z}", w.height(p.x, p.y));
            }
            // Riesen stehen weder im Wasser noch in der Hütte
            for (p, ..) in &g.giants {
                assert!(w.height(p.x, p.y) > w.water(p.x, p.y) + 0.2 && p.distance(flat(hut.pos)) > 6.0, "Welt {seed}");
            }
        }
        assert!(found >= 14, "nur {found} von 16 Welten haben einen Urwald");
    }

    /// Man kann vom Waldrand zur Hütte laufen, der Wald wird einmal gewürdigt, und der Steg trägt.
    #[test]
    fn the_pier_carries_and_the_forest_is_found() {
        let mut g = Game::new(4);
        let q = g.world.grove.as_ref().expect("Urwald");
        let p = q.at(vec2((PIER.0 + PIER.1) / 2.0, HUT.y));
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel) = (vec3(p.x, PIER.2 + 0.3, p.y), Vec3::ZERO);
        g.stream(usize::MAX);
        let before = g.sports.points;
        (0..120).for_each(|_| g.step_world(&Input::default()));
        assert!((g.player.pos.y - PIER.2).abs() < 0.1, "steht auf {} statt auf dem Steg", g.player.pos.y);
        assert!(g.sports.wooded && g.sports.points >= before + 25);
    }

    /// Auf einem umgestürzten Stamm kann man stehen.
    #[test]
    fn logs_can_be_walked() {
        let mut g = Game::new(4);
        for k in 0..g.world.grove.as_ref().expect("Urwald").logs.len().min(4) {
            let top = g.world.grove.as_ref().unwrap().logs[k].top(0.0);
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (top + Vec3::Y * 0.3, Vec3::ZERO);
            g.stream(usize::MAX);
            (0..90).for_each(|_| g.step_world(&Input::default()));
            assert!((g.player.pos.y - top.y).abs() < 0.3, "Stamm {k}: {} statt {}", g.player.pos.y, top.y);
        }
    }

    /// Augenpaare starren nur aus dem Dunkeln und verschwinden, wenn man näher kommt.
    #[test]
    fn eyes_watch_from_the_dark() {
        let w = World::new(4);
        let g = w.grove.as_ref().expect("Urwald");
        let (p, _) = g.eyes[0];
        let seen = |d: f32| (0..400).filter(|t| g.eyes(&w, p + vec2(d, 0.0), *t as f32 * 0.25).iter().any(|e| flat(e.0) == p)).count();
        assert!(seen(12.0) > 100, "{}", seen(12.0));
        assert_eq!(seen(4.0), 0);
        assert!(g.eyes.iter().all(|e| g.gloom(e.0) > 0.5));
        assert!(g.eyes(&w, flat(g.spot.pos) + vec2(WIDE + 25.0, 0.0), 3.0).is_empty());
    }
}
