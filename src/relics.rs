//! Ruinen, Autowracks und Brücken: was herumsteht, zerfällt und Beulen bekommt.

use crate::models::{self, Model};
use crate::paint::Decal;
use crate::world::{hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

/// Gedrehter Quader als Hindernis.
#[derive(Clone, Copy)]
pub struct Solid {
    pub mid: Vec2,
    /// Richtung der lokalen x-Achse
    pub axis: Vec2,
    pub half: Vec2,
    pub low: f32,
    pub top: f32,
    /// Blech statt Stein
    pub metal: bool,
    /// Man kann darunter hindurch
    pub roof: bool,
}

impl Solid {
    fn new(pos: Vec3, yaw: f32, offset: f32, half: Vec2, low: f32, top: f32) -> Self {
        let mid = vec2(pos.x, pos.z) + vec2(yaw.sin(), yaw.cos()) * offset;
        Solid { mid, axis: vec2(yaw.cos(), -yaw.sin()), half, low: pos.y + low, top: pos.y + top, metal: false, roof: false }
    }
    fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.mid;
        vec2(d.dot(self.axis), d.dot(vec2(-self.axis.y, self.axis.x)))
    }
    fn world(&self, l: Vec2) -> Vec2 {
        self.mid + self.axis * l.x + vec2(-self.axis.y, self.axis.x) * l.y
    }
    /// Nächster Punkt auf dem Umriss oder im Inneren.
    pub fn nearest(&self, p: Vec2) -> Vec2 {
        self.world(self.local(p).clamp(-self.half, self.half))
    }
    pub fn covers(&self, p: Vec2, extra: f32) -> bool {
        let l = self.local(p).abs();
        l.x < self.half.x + extra && l.y < self.half.y + extra
    }
    /// Schiebt einen Kreis heraus; liefert die Richtung nach außen.
    pub fn push(&self, p: &mut Vec3, r: f32) -> Option<Vec2> {
        if p.y > self.top - 0.3 || p.y < self.low - if self.roof { 0.0 } else { 1.9 } {
            return None;
        }
        let at = vec2(p.x, p.z);
        let d = at - self.nearest(at);
        let l = d.length();
        if l >= r {
            return None;
        }
        let (n, to) = if l > 1e-4 {
            (d / l, self.nearest(at) + d / l * r)
        } else {
            // Mittendrin: über die nächste Seite hinaus
            let q = self.local(at);
            let room = self.half - q.abs();
            let e = if room.x < room.y { vec2(q.x.signum() * (self.half.x + r), q.y) } else { vec2(q.x, q.y.signum() * (self.half.y + r)) };
            let to = self.world(e);
            ((to - at).normalize_or(self.axis), to)
        };
        p.x = to.x;
        p.z = to.y;
        Some(n)
    }
}

pub struct Block {
    /// Lage in der Mauer: x entlang, y hoch
    pub at: Vec3,
    pub half: Vec3,
    pub gone: bool,
}

/// Ein Mauerstück aus einzelnen Steinen. Nur brüchige lassen sich einschlagen.
pub struct Wall {
    pub pos: Vec3,
    pub yaw: f32,
    pub weak: bool,
    pub blocks: Vec<Block>,
    pub hits: u32,
    pub seed: u32,
    pub paint: Vec<Decal>,
    half: f32,
    pub high: f32,
}

/// Dicke einer Mauer (halb).
pub const THICK: f32 = 0.24;
/// Hammerschläge bis zum Einsturz.
pub const WALL_HITS: u32 = 4;
/// So viele Treffer, und das Wrack ist schrottreif.
pub const WRECK_HITS: u32 = 10;

impl Wall {
    pub fn new(pos: Vec3, yaw: f32, half: f32, high: f32, weak: bool, seed: u32) -> Self {
        const H: f32 = 0.29;
        let rows = (high / H).round().max(2.0) as i32;
        let mut blocks = Vec::new();
        for r in -2..rows {
            let mut x = -half;
            let mut k = 0;
            while x < half - 0.05 {
                let q = hash(k, r, seed);
                let w = (0.36 + 0.34 * unit(q)).min(half - x);
                let w = if half - x - w < 0.2 { half - x } else { w };
                // Oben unregelmäßig abgebrochen
                let edge = (rows - r) as f32;
                if r < 1 || edge > 2.0 || unit(q >> 5) < edge * 0.36 {
                    let deep = THICK - 0.05 * unit(q >> 9);
                    blocks.push(Block { at: vec3(x + w / 2.0, (r as f32 + 0.5) * H, 0.0), half: vec3(w / 2.0 - 0.012, H / 2.0 - 0.012, deep), gone: false });
                }
                x += w;
                k += 1;
            }
        }
        Wall { pos, yaw, weak, blocks, hits: 0, seed, paint: Vec::new(), half, high }
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.pos)
    }

    pub fn down(&self) -> bool {
        self.hits >= WALL_HITS
    }

    pub fn solid(&self) -> Option<Solid> {
        (!self.down()).then(|| Solid::new(self.pos, self.yaw, 0.0, vec2(self.half, THICK), -0.6, self.high))
    }

    /// Hammerschlag bei `at`; liefert die herausgebrochenen Steine (Lage, halbe Größe).
    pub fn strike(&mut self, at: Vec3) -> Vec<(Vec3, Vec3)> {
        if !self.weak || self.down() {
            return Vec::new();
        }
        self.hits += 1;
        let rot = Quat::from_rotation_y(self.yaw);
        let hit = rot.inverse() * (at - self.pos);
        let last = self.down();
        let reach = 0.42 + 0.12 * self.hits as f32;
        let mut out = Vec::new();
        for b in self.blocks.iter_mut().filter(|b| !b.gone) {
            let d = vec2(b.at.x - hit.x, b.at.y - hit.y);
            // Beim letzten Schlag stürzt alles bis auf die unterste Reihe ein
            if (d.length() < reach && b.at.y > 0.0) || (last && b.at.y > 0.29) {
                b.gone = true;
                out.push((self.pos + rot * b.at, b.half));
            }
        }
        // Farbe fällt mit den Steinen ab
        let blocks = &self.blocks;
        for d in &mut self.paint {
            d.cells.retain(|(p, _)| {
                let m = (p[0] + p[2]) / 2.0;
                blocks.iter().any(|b| !b.gone && (m.x - b.at.x).abs() < b.half.x + 0.02 && (m.y - b.at.y).abs() < b.half.y + 0.02)
            });
        }
        self.paint.retain(|d| !d.cells.is_empty());
        out
    }
}

pub struct Dent {
    pub at: Vec3,
    pub push: Vec3,
    pub r: f32,
}

impl Dent {
    /// Verschiebt einen Punkt der Karosserie.
    pub fn bend(&self, p: Vec3) -> Vec3 {
        let k = 1.0 - (p - self.at).length_squared() / (self.r * self.r);
        if k > 0.0 { p + self.push * k * k } else { p }
    }
}

/// Autowrack; Ursprung am Boden in der Mitte, Front nach +z.
pub struct Wreck {
    pub pos: Vec3,
    pub yaw: f32,
    pub tilt: Quat,
    pub seed: u32,
    pub dents: Vec<Dent>,
    pub hits: u32,
    pub paint: Vec<Decal>,
    /// Verbeulter Körper
    pub model: Model,
}

impl Wreck {
    pub fn new(pos: Vec3, yaw: f32, normal: Vec3, seed: u32) -> Self {
        let mut w = Wreck { pos, yaw, tilt: Quat::from_rotation_arc(Vec3::Y, normal), seed, dents: Vec::new(), hits: 0, paint: Vec::new(), model: Model::default() };
        w.model = models::wreck(&w);
        w
    }

    /// Karosserie und Dach.
    pub fn solids(&self) -> [Solid; 2] {
        [
            Solid::new(self.pos, self.yaw, 0.0, vec2(0.80, 1.85), -0.5, 0.86),
            Solid::new(self.pos, self.yaw, -0.25, vec2(0.66, 0.80), 0.5, 1.36),
        ]
        .map(|s| Solid { metal: true, ..s })
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.turn(), self.pos)
    }

    pub fn turn(&self) -> Quat {
        self.tilt * Quat::from_rotation_y(self.yaw)
    }

    /// Schlag aus Richtung `from`: drückt das Blech an der Stelle ein.
    pub fn strike(&mut self, at: Vec3, dir: Vec3, depth: f32, r: f32) {
        self.hits += 1;
        let back = self.turn().inverse();
        // Sehr viele Beulen würden das Wrack verschlingen
        let depth = depth / (1.0 + self.dents.len() as f32 * 0.07);
        if self.dents.len() < 40 {
            let dent = Dent { at: back * (at - self.pos), push: back * dir * depth, r };
            for p in self.paint.iter_mut().flat_map(|d| &mut d.cells).flat_map(|c| &mut c.0) {
                *p = dent.bend(*p);
            }
            self.dents.push(dent);
        }
        self.model = models::wreck(self);
    }
}

/// Grundriss einer Ruine: Mauern mit Lage relativ zur Mitte, Drehung, halber Länge, Höhe, brüchig.
pub fn ruin(seed: u32) -> Vec<(Vec2, f32, f32, f32, bool)> {
    let mut out = Vec::new();
    let (w, d) = (4.0, 3.0);
    let r = |k: i32, s: u32| unit(hash(k, 77, seed ^ s));
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut k = 0;
    let mut wall = |at: Vec2, yaw: f32, half: f32, door: bool| {
        k += 1;
        let high = 1.0 + 1.9 * r(k, 1);
        // Jedes zweite Stück ist brüchig, einige fehlen ganz
        if !door && r(k, 2) > 0.14 {
            out.push((at, yaw, half, high, k % 2 == 0));
        }
    };
    for i in 0..4 {
        let x = -w + 1.0 + i as f32 * 2.0;
        wall(vec2(x, d), 0.0, 0.97, i == 1);
        wall(vec2(x, -d), 0.0, 0.97, false);
    }
    for i in 0..3 {
        let z = -d + 1.0 + i as f32 * 2.0;
        wall(vec2(w, z), quarter, 0.97, false);
        wall(vec2(-w, z), quarter, 0.97, i == 2);
    }
    // Halbe Zwischenwand
    wall(vec2(0.0, -1.7), quarter, 0.97, false);
    // Eckpfeiler stehen fest
    for (x, z) in [(-w, -d), (w, -d), (-w, d), (w, d)] {
        out.push((vec2(x, z), 0.0, 0.34, 2.2 + 1.1 * r((x + z * 3.0) as i32, 3), false));
    }
    out
}

/// Sägeschnitte, bis die Brücke bricht.
pub const CUTS: u32 = 3;
pub const BRIDGE_HALF: f32 = 0.75;

/// Holzbrücke über eine Schlucht.
pub struct Bridge {
    pub a: Vec3,
    pub b: Vec3,
    pub cuts: u32,
    /// Ort des Schnitts, Meter ab `a`.
    pub cut: f32,
}

impl Bridge {
    pub fn new(a: Vec3, b: Vec3) -> Self {
        Bridge { a, b, cuts: 0, cut: 0.0 }
    }
    pub fn length(&self) -> f32 {
        (self.b - self.a).length()
    }
    pub fn broken(&self) -> bool {
        self.cuts >= CUTS
    }
    /// Meter ab `a` und seitlicher Abstand.
    pub fn place(&self, p: Vec2) -> (f32, f32) {
        let (a, d) = (vec2(self.a.x, self.a.z), vec2(self.b.x - self.a.x, self.b.z - self.a.z));
        let u = d.normalize_or(Vec2::X);
        ((p - a).dot(u) * self.length() / d.length().max(0.1), (p - a).perp_dot(u).abs())
    }
    /// Höhe der Lauffläche.
    pub fn top(&self, p: Vec2, extra: f32) -> Option<f32> {
        let (s, side) = self.place(p);
        let l = self.length();
        (!self.broken() && side < BRIDGE_HALF + extra && s > -extra && s < l + extra).then(|| self.a.y + (self.b.y - self.a.y) * (s / l).clamp(0.0, 1.0) + 0.08)
    }
    /// Ursprung bei `a`, z zeigt nach `b`.
    pub fn frame(&self) -> Mat4 {
        let z = (self.b - self.a).normalize();
        let x = Vec3::Y.cross(z).normalize();
        Mat4::from_cols(x.extend(0.0), z.cross(x).extend(0.0), z.extend(0.0), self.a.extend(1.0))
    }
    /// Bretter: (Meter ab `a`, Tiefe), und ob sie noch liegen.
    pub fn planks(&self) -> impl Iterator<Item = (f32, bool)> {
        let n = (self.length() / 0.30).round().max(3.0) as i32;
        let (l, cut, broken) = (self.length(), self.cut, self.broken());
        (0..n).map(move |k| {
            let s = (k as f32 + 0.5) * l / n as f32;
            // Beim Bruch bleibt nur das kurze Stück am nahen Ende
            let stays = if cut < l / 2.0 { s < cut } else { s > cut };
            (s, !broken || stays)
        })
    }
}
