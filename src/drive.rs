//! Beachbuggy und Motorboot, dazu Garage und Sprungturm.

use crate::models::{self, Item, Model};
use crate::paint::Decal;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::things::{G, HALF, SIZE, Things, flat};
use crate::world::{Spot, WATER, World};
use macroquad::math::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::sync::LazyLock;

// Garage, Maße ab der Mitte des Tors; z zeigt in den Fels
pub const GATE_HALF: f32 = 2.0;
pub const GATE_HIGH: f32 = 2.7;
pub const ROOM_DEEP: f32 = 6.5;
pub const ROCK_HALF: f32 = 4.8;
pub const ROCK_DEEP: f32 = 8.8;
// Sprungturm: Höhe der Plattformen über dem Wasser
pub const DECKS: [f32; 2] = [3.2, 6.2];
/// Bretter und Plattformen: Mitte x, Mitte z, halbe Breite, halbe Tiefe, Stockwerk.
pub const FLOORS: [(f32, f32, f32, f32, usize); 4] = [(0.0, -0.55, 2.0, 2.05, 0), (-1.15, 4.2, 0.55, 2.7, 0), (0.0, 0.05, 2.0, 1.45, 1), (1.15, 3.4, 0.55, 1.9, 1)];
/// Leitern: x, z, unteres Stockwerk (0 = Boden).
pub const LADDERS: [(f32, f32); 2] = [(-1.1, -2.95), (0.9, -1.75)];

pub static BUGGY: LazyLock<Model> = LazyLock::new(|| models::item(Item::Buggy));
pub static BOAT: LazyLock<Model> = LazyLock::new(|| models::item(Item::Boat));

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ride {
    Buggy,
    Boat,
}

pub struct Vehicle {
    pub kind: Ride,
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec2,
    pub vy: f32,
    /// Geglättete Oben-Richtung
    pub up: Vec3,
    /// Lenkeinschlag -1..1 und Drehung der Räder
    pub steer: f32,
    pub spin: f32,
    pub grounded: bool,
    pub paint: Vec<Decal>,
    /// Letzte sichere Stelle samt Richtung
    safe: (Vec3, f32),
    since: f32,
    t: f32,
}

/// Was beim Fahren passiert ist, für Geräusche und Partikel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bump {
    Hit(Vec3),
    Land(Vec3),
    /// Eine brüchige Mauer wurde umgefahren.
    Ram(usize),
    /// Ans Wasser gefahren
    Shore,
    /// Zurückgesetzt nach Sturz in Schlucht oder Wasser
    Reset,
}

pub struct Garage {
    pub spot: Spot,
    /// 0 zu, 1 offen
    pub t: f32,
    pub open: bool,
}

fn heading(yaw: f32) -> Vec2 {
    vec2(yaw.sin(), yaw.cos())
}

pub fn yaw_of(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

impl Vehicle {
    pub fn new(kind: Ride, pos: Vec3, yaw: f32) -> Self {
        Vehicle { kind, pos, yaw, vel: Vec2::ZERO, vy: 0.0, up: Vec3::Y, steer: 0.0, spin: 0.0, grounded: true, paint: Vec::new(), safe: (pos, yaw), since: 0.0, t: 0.0 }
    }

    pub fn ahead(&self) -> Vec2 {
        heading(self.yaw)
    }

    pub fn turn(&self) -> Quat {
        let f = self.ahead();
        let z = (vec3(f.x, 0.0, f.y) - self.up * (f.x * self.up.x + f.y * self.up.z)).normalize();
        Quat::from_mat3(&Mat3::from_cols(self.up.cross(z), self.up, z))
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.turn(), self.pos)
    }

    pub fn model(&self) -> &'static Model {
        match self.kind { Ride::Buggy => &BUGGY, Ride::Boat => &BOAT }
    }

    /// Füße der sitzenden Figur.
    fn seat(&self) -> Vec3 {
        self.frame().transform_point3(match self.kind { Ride::Buggy => vec3(0.0, 0.32, -0.12), Ride::Boat => vec3(0.0, 0.16, -0.25) })
    }

    pub fn solid(&self) -> Solid {
        let (half, low, top) = match self.kind { Ride::Buggy => (vec2(0.85, 1.45), -0.4, 0.95), Ride::Boat => (vec2(0.85, 1.95), -1.6, 0.62) };
        let f = self.ahead();
        Solid { mid: flat(self.pos), axis: vec2(f.y, -f.x), half, low: self.pos.y + low, top: self.pos.y + top, metal: true, roof: false }
    }

    /// Punkt im Fahrzeugraster (seitlich, nach vorn).
    fn at(&self, x: f32, z: f32) -> Vec2 {
        let f = self.ahead();
        flat(self.pos) + vec2(f.y, -f.x) * x + f * z
    }

    /// Abstand eines Punkts zum Umriss.
    pub fn distance(&self, p: Vec3) -> f32 {
        flat(p).distance(self.solid().nearest(flat(p)))
    }

    /// Nimmt Tempo in Richtung `n` (zeigt weg vom Hindernis) heraus; liefert die Aufprallstärke.
    fn bounce(&mut self, n: Vec2) -> f32 {
        let hit = -self.vel.dot(n).min(0.0);
        self.vel += n * hit * 1.25;
        hit
    }
}

impl Spot {
    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.dir)), self.pos)
    }
    pub fn place(&self, x: f32, z: f32) -> Vec2 {
        flat(self.pos) + vec2(self.dir.y, -self.dir.x) * x + self.dir * z
    }
    pub fn solid(&self, x: f32, z: f32, half: Vec2, low: f32, top: f32, roof: bool) -> Solid {
        Solid { mid: self.place(x, z), axis: vec2(self.dir.y, -self.dir.x), half, low, top, metal: false, roof }
    }
}

impl Garage {
    pub fn solids(&self) -> Vec<Solid> {
        let s = &self.spot;
        let (y, top) = (s.pos.y, s.top);
        let wall = (ROCK_HALF - GATE_HALF) / 2.0;
        let mut out = vec![
            s.solid(GATE_HALF + wall, ROCK_DEEP / 2.0, vec2(wall, ROCK_DEEP / 2.0), y - 1.0, top, false),
            s.solid(-GATE_HALF - wall, ROCK_DEEP / 2.0, vec2(wall, ROCK_DEEP / 2.0), y - 1.0, top, false),
            s.solid(0.0, (ROOM_DEEP + ROCK_DEEP) / 2.0, vec2(GATE_HALF, (ROCK_DEEP - ROOM_DEEP) / 2.0), y - 1.0, top, false),
            s.solid(0.0, ROCK_DEEP / 2.0, vec2(GATE_HALF, ROCK_DEEP / 2.0), y + GATE_HIGH, top, true),
        ];
        if self.t < 0.9 {
            out.push(s.solid(0.0, 0.25, vec2(GATE_HALF, 0.10), y - 1.0, y + GATE_HIGH, false));
        }
        out
    }

    /// Liegt der Punkt im Gestein über oder neben der Kammer?
    pub fn inside(&self, p: Vec3) -> bool {
        let d = flat(p - self.spot.pos);
        let (x, z) = (d.dot(vec2(self.spot.dir.y, -self.spot.dir.x)).abs(), d.dot(self.spot.dir));
        let y = p.y - self.spot.pos.y;
        let room = x < GATE_HALF - 0.1 && z < ROOM_DEEP - 0.1 && y < GATE_HIGH - 0.1;
        let shut = self.t < 0.5 && (0.05..0.45).contains(&z);
        x < ROCK_HALF && (0.0..ROCK_DEEP).contains(&z) && p.y < self.spot.top && (!room || shut)
    }

    /// Steht etwas im Tor?
    pub fn blocked(&self, p: Vec3, r: f32) -> bool {
        let d = flat(p - self.spot.pos);
        d.dot(self.spot.dir).abs() < r && d.length() < 3.5
    }
}

/// Tisch mit der Spielekonsole in der Höhle: Mitte z, halbe Breite, halbe Tiefe, Höhe.
pub const TABLE: (f32, f32, f32, f32) = (5.6, 0.85, 0.42, 0.78);

pub fn table_solid(s: &Spot) -> Solid {
    s.solid(0.0, TABLE.0, vec2(TABLE.1, TABLE.2), s.pos.y - 0.5, s.pos.y + TABLE.3 + 0.75, false)
}

/// Kisten vor dem Höhleneingang, unten eine Reihe, darauf versetzt eine zweite.
pub fn stack(s: &Spot) -> Vec<Vec3> {
    let side = vec2(s.dir.y, -s.dir.x);
    // Kisten stehen immer gerade im Raster, schräge Reihen brauchen mehr Abstand
    let step = (SIZE + 0.02) / side.x.abs().max(side.y.abs());
    let put = |x: f32, k: i32| { let q = s.place(x * step, -1.55); vec3(q.x, s.pos.y + k as f32 * SIZE, q.y) };
    vec![put(-1.5, 0), put(-0.5, 0), put(0.5, 0), put(1.5, 0), put(-0.5, 1), put(0.5, 1)]
}

pub fn tower_solids(s: &Spot) -> Vec<Solid> {
    let mut out: Vec<Solid> = FLOORS.iter().map(|(x, z, hx, hz, k)| s.solid(*x, *z, vec2(*hx, *hz), WATER + DECKS[*k] - 0.16, WATER + DECKS[*k], true)).collect();
    // Vier Stützen
    for (x, z) in [(-1.8, -2.4), (1.8, -2.4), (-1.8, 1.2), (1.8, 1.2)] {
        out.push(s.solid(x, z, vec2(0.10, 0.10), -5.0, WATER + DECKS[0] - 0.2, false));
    }
    out
}

/// Leiter in Reichweite: Fuß, obere Kante, Blickrichtung.
pub fn ladder(s: &Spot, w: &World, p: Vec3, dir: Vec2) -> Option<(Vec3, f32, Vec2)> {
    LADDERS.iter().enumerate().find_map(|(k, (x, z))| {
        let q = s.place(*x, *z);
        let base = if k == 0 { w.height(q.x, q.y) } else { WATER + DECKS[0] };
        let close = flat(p).distance(q) < 0.75 && (p.y - base).abs() < 0.8 && dir.dot(s.dir) > 0.35;
        close.then(|| (vec3(q.x, base, q.y), WATER + DECKS[k], s.dir))
    })
}

impl Things {
    /// Bodenhöhe unter einem Rad: Gelände, Brücke oder Dach.
    fn floor(&self, w: &World, q: Vec2, y: f32) -> f32 {
        w.height(q.x, q.y).max(self.support(vec3(q.x, y + 0.5, q.y)).unwrap_or(f32::MIN))
    }

    pub fn update_garage(&mut self, dt: f32) {
        if let Some(g) = &mut self.garage {
            let before = g.t;
            g.t = (g.t + if g.open { dt } else { -dt } / 1.6).clamp(0.0, 1.0);
            if (before < 0.9) != (g.t < 0.9) {
                self.refresh();
            }
        }
    }

    /// Bewegt das gefahrene Fahrzeug und setzt die Figur auf den Sitz. `input`: Lenkung, Gas.
    pub fn update_vehicles(&mut self, w: &World, p: &mut Player, input: Vec2, dt: f32) -> Vec<Bump> {
        let mut bumps = Vec::new();
        let mut list = std::mem::take(&mut self.vehicles);
        for (i, v) in list.iter_mut().enumerate() {
            v.t += dt;
            let driven = p.ride == Some(i);
            if !driven && v.pos.distance(p.pos) > 60.0 {
                continue;
            }
            let input = if driven { input } else { Vec2::ZERO };
            v.steer += (input.x - v.steer) * (7.0 * dt).min(1.0);
            match v.kind {
                Ride::Buggy if driven || v.vel != Vec2::ZERO || !v.grounded || self.floor(w, flat(v.pos), v.pos.y) < v.pos.y - 0.5 => self.roll(w, v, input.y, driven, dt, &mut bumps),
                Ride::Buggy => {}
                Ride::Boat => self.sail(w, v, input.y, dt, &mut bumps),
            }
            if driven {
                p.pos = v.seat();
                p.vel = vec3(v.vel.x, v.vy, v.vel.y);
                p.face = v.ahead();
                p.steer = v.steer;
                p.tilt = v.turn() * Quat::from_rotation_y(v.yaw).inverse();
            }
        }
        self.vehicles = list;
        bumps
    }

    fn roll(&mut self, w: &World, v: &mut Vehicle, gas: f32, driven: bool, dt: f32, bumps: &mut Vec<Bump>) {
        let f = v.ahead();
        let r = vec2(f.y, -f.x);
        let (mut along, mut side) = (v.vel.dot(f), v.vel.dot(r));
        if v.grounded {
            if !driven {
                along -= along.clamp(-14.0 * dt, 14.0 * dt);
            } else if gas > 0.05 {
                along += gas * 13.0 * (1.0 - along / 20.0).max(0.0) * dt;
            } else if gas < -0.05 {
                along += if along > 0.5 { gas * 24.0 } else { gas * 9.0 * (1.0 + along / 7.0).max(0.0) } * dt;
            } else {
                along -= along.clamp(-3.0 * dt, 3.0 * dt);
            }
            // Reifen halten die Spur, bei hohem Tempo driftet das Heck
            side *= (-(7.0 - along.abs() * 0.2) * dt).exp();
            v.yaw -= along * (v.steer * 0.55 / (1.0 + along.abs() / 9.0)).tan() / 2.3 * dt;
        }
        v.vel = f * along + r * side;
        v.spin += along * dt / 0.38;
        let was = v.pos;

        // Steile Wände und Wasser halten auf
        let lead = if along >= 0.0 { 1.0 } else { -1.0 };
        for x in [-0.75, 0.0, 0.75] {
            let near = v.at(x, lead * 1.25);
            let far = near + f * lead * 0.45;
            let (a, b) = (self.floor(w, near, v.pos.y), self.floor(w, far, v.pos.y));
            let up = w.slope(far.x, far.y, 0.4).normalize_or(f * lead);
            if (b - a) / 0.45 > 1.15 && b > v.pos.y + 0.35 {
                let hit = v.bounce(if up.dot(f * lead) > 0.2 { -up } else { -f * lead });
                if hit > 5.0 {
                    bumps.push(Bump::Hit(vec3(far.x, b, far.y)));
                }
            }
            if b < WATER + 0.10 && v.pos.y < WATER + 1.6 && self.support(vec3(far.x, v.pos.y + 0.5, far.y)).is_none() {
                let hit = v.bounce(if up.dot(f * lead) < -0.2 { up } else { -f * lead });
                if hit > 0.8 {
                    bumps.push(Bump::Shore);
                }
            }
        }
        v.pos.x += v.vel.x * dt;
        v.pos.z += v.vel.y * dt;

        // Hindernisse: zwei Kreise, vorn und hinten
        for z in [0.75, -0.75] {
            let c = v.at(0.0, z);
            let mut q = vec3(c.x, v.pos.y + 0.05, c.y);
            let before = q;
            let mut stone = false;
            let own = flat(v.pos);
            for s in self.solids.iter().filter(|s| !s.metal || s.mid.distance(own) > 0.3) {
                if s.roof && q.y < s.low {
                    continue;
                }
                stone |= s.push(&mut q, 0.92).is_some();
            }
            w.keep_out(&mut q, 0.85);
            for k in 0..self.crates.len() {
                let d = flat(self.crates[k].pos - q);
                let near = d - d.clamp(Vec2::splat(-HALF), Vec2::splat(HALF));
                if near.length() < 0.9 && (self.crates[k].pos.y - q.y).abs() < SIZE {
                    // Kisten schiebt der Buggy einfach weg
                    if !self.push(k, d.normalize_or(f) * (0.9 - near.length() + 0.01), w) {
                        let n = -d.normalize_or(f);
                        q += vec3(n.x, 0.0, n.y) * (0.9 - near.length()).min(0.1);
                    }
                }
            }
            let shift = flat(q - before);
            if shift.length() > 1e-5 {
                v.pos.x += shift.x;
                v.pos.z += shift.y;
                let speed = v.vel.length();
                let hit = v.bounce(shift.normalize());
                if hit > 4.0 {
                    bumps.push(Bump::Hit(q + Vec3::Y * 0.5));
                }
                if stone && hit > 7.5 && speed > 0.0
                    && let Some((i, _)) = self.wall_ahead(vec3(v.pos.x, v.pos.y, v.pos.z), -shift.normalize(), 3.2) {
                        bumps.push(Bump::Ram(i));
                    }
            }
            for b in self.balls.iter_mut().filter(|b| !b.held) {
                let d = flat(b.pos - q);
                if d.length() < 0.95 + b.r && (b.pos.y - q.y).abs() < 1.3 && v.vel.length() > 1.0 {
                    let away = (d.normalize_or(f) + v.vel.normalize_or(f)).normalize_or(f) * v.vel.length() * 1.15;
                    b.vel = vec3(away.x, 2.5 + v.vel.length() * 0.2, away.y);
                    b.from = flat(b.pos);
                }
            }
        }

        // Federung: mittlere Höhe der tragenden Räder
        let wheels = [(-0.72, 1.05), (0.72, 1.05), (-0.72, -1.05), (0.72, -1.05)].map(|(x, z)| { let q = v.at(x, z); self.floor(w, q, v.pos.y) });
        let held: Vec<f32> = wheels.iter().copied().filter(|h| *h > v.pos.y - 1.1).collect();
        let floor = if held.len() >= 2 { held.iter().sum::<f32>() / held.len() as f32 } else { f32::MIN };
        let floor = floor.max(self.floor(w, flat(v.pos), v.pos.y));
        v.vy -= G * 1.15 * dt;
        v.pos.y += v.vy * dt;
        let stick = v.grounded && v.vy < 1.2 && v.pos.y - floor < 0.05 + v.vel.length() * dt * 0.8;
        if v.pos.y <= floor || stick {
            if v.vy < -6.0 {
                bumps.push(Bump::Land(v.pos));
            }
            v.pos.y = floor;
            v.vy = ((floor - was.y) / dt).clamp(-12.0, 7.5);
            v.grounded = true;
        } else {
            v.grounded = false;
        }
        let want = if v.grounded && held.len() == 4 {
            let (front, back) = ((wheels[0] + wheels[1]) / 2.0, (wheels[2] + wheels[3]) / 2.0);
            let (right, left) = ((wheels[0] + wheels[2]) / 2.0, (wheels[1] + wheels[3]) / 2.0);
            let (df, ds) = ((front - back) / 2.1, (left - right) / 1.44);
            (Vec3::Y - vec3(f.x, 0.0, f.y) * df - vec3(r.x, 0.0, r.y) * ds).normalize()
        } else {
            v.up
        };
        v.up = v.up.lerp(want, (11.0 * dt).min(1.0)).normalize();

        // Sichere Stelle merken; aus Schlucht und Wasser dorthin zurück
        let (h, rim, _) = w.sample(v.pos.x, v.pos.z);
        v.since += dt;
        if v.since > 0.4 && v.grounded && held.len() == 4 && rim - h < 0.3 && wheels.iter().all(|h| *h > w.water(v.pos.x, v.pos.z) + 0.3) {
            v.safe = (v.pos, v.yaw);
            v.since = 0.0;
        }
        if (rim - v.pos.y > 2.6 && rim - h > 3.0) || (v.pos.y < w.water(v.pos.x, v.pos.z) - 0.1 && h < w.water(v.pos.x, v.pos.z)) {
            (v.pos, v.yaw) = v.safe;
            v.vel = Vec2::ZERO;
            v.vy = 0.0;
            v.up = Vec3::Y;
            v.grounded = true;
            bumps.push(Bump::Reset);
        }
        if !driven && v.vel.length() < 0.15 && v.grounded {
            v.vel = Vec2::ZERO;
        }
    }

    fn sail(&mut self, w: &World, v: &mut Vehicle, gas: f32, dt: f32, bumps: &mut Vec<Bump>) {
        let f = v.ahead();
        let r = vec2(f.y, -f.x);
        let (mut along, mut side) = (v.vel.dot(f), v.vel.dot(r));
        along += if gas > 0.0 { gas * 9.0 * (1.0 - along / 15.0).max(0.0) } else { gas * 6.0 * (1.0 + along / 5.0).max(0.0) } * dt;
        along *= (-0.45 * dt).exp();
        side *= (-1.9 * dt).exp();
        let bite = (along.abs() / 3.0).min(1.0).max(gas.abs() * 0.35) * if along < -0.3 { -1.0 } else { 1.0 };
        v.yaw -= v.steer * bite * 1.35 * dt;
        v.vel = f * along + r * side;
        let was = v.pos;
        v.pos.x += v.vel.x * dt;
        v.pos.z += v.vel.y * dt;
        // Rumpf läuft am Ufer auf und rutscht ins Tiefe zurück
        let mut hardest: f32 = 0.0;
        for (x, z) in [(0.0, 2.0), (0.7, 1.2), (-0.7, 1.2), (0.8, -0.2), (-0.8, -0.2), (0.7, -1.7), (-0.7, -1.7)] {
            let q = v.at(x, z);
            if w.height(q.x, q.y) > WATER - 0.30 {
                let up = w.slope(q.x, q.y, 0.7).normalize_or(q - flat(v.pos));
                v.pos.x -= up.x * 1.5 * dt;
                v.pos.z -= up.y * 1.5 * dt;
                hardest = hardest.max(v.bounce(-up));
            }
        }
        let own = flat(v.pos);
        for z in [1.1, -1.0] {
            let c = v.at(0.0, z);
            let mut q = vec3(c.x, WATER, c.y);
            for s in self.solids.iter().filter(|s| !s.roof && s.mid.distance(own) > 0.6) {
                if let Some(n) = s.push(&mut q, 0.8) {
                    hardest = hardest.max(v.bounce(n));
                }
            }
            v.pos.x += q.x - c.x;
            v.pos.z += q.z - c.y;
        }
        if let Some(tunnel) = &w.canal {
            for z in [1.3, -1.2] {
                let c = v.at(0.0, z);
                let mut q = vec3(c.x, WATER, c.y);
                if tunnel.keep(&mut q, 0.9, 1.7) {
                    let d = vec2(q.x - c.x, q.z - c.y);
                    v.pos.x += d.x;
                    v.pos.z += d.y;
                    hardest = hardest.max(v.bounce(d.normalize_or(-f)));
                }
            }
        }
        if hardest > 4.0 {
            bumps.push(Bump::Hit(vec3(v.pos.x + f.x * 1.8, WATER + 0.3, v.pos.z + f.y * 1.8)));
        }
        if w.height(v.pos.x, v.pos.z) > WATER - 0.35 {
            v.pos = was;
            v.vel = Vec2::ZERO;
        }
        // Gleitfahrt hebt den Bug, Kurven legen das Boot schräg
        let lift = (along / 15.0).clamp(-0.2, 1.0);
        v.pos.y = WATER + 0.05 * (v.t * 1.6).sin() + 0.08 * lift;
        let roll = v.steer * lift * 0.30 + 0.03 * (v.t * 1.3).sin();
        let want = (Vec3::Y - vec3(f.x, 0.0, f.y) * (0.16 * lift + 0.02 * (v.t * 1.9).cos()) - vec3(r.x, 0.0, r.y) * roll).normalize();
        v.up = v.up.lerp(want, (6.0 * dt).min(1.0)).normalize();
        v.spin += (gas.abs() * 30.0 + along) * dt;
    }

    pub fn board(&mut self, p: &mut Player, i: usize) {
        p.ride = Some(i);
        self.driven = Some(i);
        p.enter(State::Drive);
        self.refresh();
    }

    /// Aussteigen: neben dem Fahrzeug an Land, notfalls ins Wasser.
    pub fn leave(&mut self, w: &World, p: &mut Player) {
        let Some(i) = p.ride.take() else { return };
        let v = &self.vehicles[i];
        let y = v.pos.y;
        p.tilt = Quat::IDENTITY;
        p.vel = Vec3::ZERO;
        let spots: &[(f32, f32)] = match v.kind {
            Ride::Buggy => &[(1.45, 0.0), (-1.45, 0.0), (0.0, -2.1), (0.0, 2.1)],
            Ride::Boat => &[(1.6, 0.0), (-1.6, 0.0), (0.0, 2.8), (2.4, 0.8), (-2.4, 0.8), (1.6, 2.9), (-1.6, 2.9), (0.0, 3.4), (0.0, -2.8)],
        };
        let (face, roof) = (v.ahead(), v.pos + Vec3::Y * 1.0);
        let others: Vec<Solid> = self.solids.clone();
        let free = |q: Vec2, y: f32| {
            let mut t = vec3(q.x, y, q.y);
            let (h, rim, _) = w.sample(q.x, q.y);
            rim - h < 1.0 && !others.iter().any(|s| !(s.roof && y < s.low) && s.push(&mut t, 0.36).is_some()) && !w.keep_out(&mut t, 0.36)
        };
        let boat = v.kind == Ride::Boat;
        let land = spots.iter().map(|(x, z)| v.at(*x, *z)).find_map(|q| {
            let h = self.floor(w, q, y);
            (h > WATER - 0.5 && (h - y).abs() < if boat { 1.6 } else { 1.2 } && free(q, h)).then_some(vec3(q.x, h, q.y))
        });
        let swim = spots.iter().map(|(x, z)| v.at(*x, *z)).find(|q| w.height(q.x, q.y) < WATER - 1.3);
        p.pos = match (land, swim) {
            (Some(q), _) => { p.enter(State::Ground); q }
            (None, Some(q)) if boat => { p.enter(State::Swim); vec3(q.x, WATER - 1.15, q.y) }
            // Rundum versperrt: aufs Fahrzeug steigen
            _ => { p.enter(State::Air); roof }
        };
        p.face = face;
        self.vehicles[i].vel = Vec2::ZERO;
        self.driven = None;
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DT, Game};
    use crate::inventory::Tool;
    use crate::player::Input;
    use crate::sports::Offer;

    fn put(g: &mut Game, q: Vec2, y: f32, face: Vec2) {
        g.player.pos = vec3(q.x, y, q.y);
        g.player.vel = Vec3::ZERO;
        g.player.face = face;
        g.stream(usize::MAX);
        g.step_world(&Input::default());
    }

    /// Hält `i`, bis `done` gilt; liefert die Schritte.
    fn hold(g: &mut Game, i: Input, max: usize, done: impl Fn(&Game) -> bool) -> Option<usize> {
        for k in 0..max {
            if done(g) {
                return Some(k);
            }
            if k % 30 == 0 {
                g.stream(usize::MAX);
            }
            g.step_world(&Input { jump: i.jump && k == 0, ..i });
        }
        None
    }

    fn press(g: &mut Game) {
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
    }

    /// Jede Welt hat genau eine Garage in einer Felswand, ein Boot und einen Turm an verschiedenen Seen.
    #[test]
    fn places_exist_once_and_fit() {
        for seed in 0..24 {
            let g = Game::new(seed);
            let q = *g.world.places();
            let mut w = World::new(seed);
            for s in [q.garage, q.cave, q.boat, q.tower] {
                w.ensure(s.pos.x, s.pos.z, 1, usize::MAX);
            }
            let h = |p: Vec2| w.height(p.x, p.y);
            // Garage und Höhle: Vorplatz und Kammer eben, darüber und daneben Fels
            for r in [q.garage, q.cave] { for (x, z) in [(0.0, -7.0), (1.5, -3.0), (-1.5, -3.0), (0.0, 1.0), (1.5, 5.0), (-1.5, 6.0)] {
                assert!((h(r.place(x, z)) - r.pos.y).abs() < 0.25, "seed {seed}: Boden bei {x} {z}");
            }
            assert!(r.top - r.pos.y > GATE_HIGH + 0.4, "seed {seed}: Fels zu niedrig");
            assert!(h(r.place(0.0, 9.5)) > r.pos.y + 3.0, "seed {seed}: kein Berg dahinter"); }
            // Boot schwimmt frei
            for (x, z) in [(0.0, 0.0), (0.8, 1.9), (-0.8, 1.9), (0.8, -1.9), (-0.8, -1.9)] {
                assert!(h(q.boat.place(x, z)) < WATER - 0.3, "seed {seed}: Boot auf Grund");
            }
            // Unter beiden Brettern tiefes Wasser
            for (x, z) in [(-1.15, 7.6), (-1.15, 9.5), (1.15, 6.0), (1.15, 9.0)] {
                assert!(h(q.tower.place(x, z)) < -3.0, "seed {seed}: zu flach unter dem Turm {}", h(q.tower.place(x, z)));
            }
            assert_eq!((g.things.vehicles.len(), g.things.garage.iter().count(), g.things.tower.iter().count()), (2, 1, 1));
            let d = |a: Spot| flat(a.pos).length();
            println!("seed {seed}: Höhle {:.0} m, Garage {:.0} m, Boot {:.0} m, Turm {:.0} m", d(q.cave), d(q.garage), d(q.boat), d(q.tower));
            assert!(d(q.cave).max(d(q.garage)).max(d(q.boat)).max(d(q.tower)) < 420.0, "seed {seed}: zu weit weg");
        }
    }

    /// Kisten und Gestrüpp verdecken die Höhle, erst mit der Machete kommt man hinein, man kommt trotzdem hinein, und die Konsole läuft nur mit Modul.
    #[test]
    fn cave_behind_crates_has_a_console() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let q = g.world.places().cave;
            put(&mut g, q.place(0.3, -7.0), q.pos.y, q.dir);
            for _ in 0..240 {
                g.step_world(&Input::default());
            }
            let hidden = g.things.crates.iter().filter(|c| flat(c.pos).distance(q.place(0.0, -1.55)) < 4.0).count();
            assert!(hidden >= 6, "seed {seed}: nur {hidden} Kisten");
            assert!(!g.sports.cave);
            // Hinein: laufen, springen und schieben wie ein Mensch, der es an mehreren Stellen versucht
            let mut inside = false;
            for k in 0..120 * 70 {
                let l = q.local(flat(g.player.pos));
                inside = l.y > 2.0 && l.x.abs() < 1.9;
                if k < 120 * 20 {
                    assert!(l.y < 0.1 || l.x.abs() > 2.0, "seed {seed}: ohne Machete durchs Gestrüpp");
                } else {
                    g.sports.machete = true;
                }
                if inside {
                    break;
                }
                let aim = if l.y > -0.6 { q.place(0.0, 3.5) } else { q.place([0.0, 1.0, -1.0][k / 900 % 3], 0.5) };
                g.step_world(&Input { dir: (aim - flat(g.player.pos)).normalize_or_zero(), act: g.sports.machete && k % 7 < 4 && g.things.thicket.as_ref().is_some_and(|t| t.reach(g.player.pos, g.player.face)), run: true, jump: k % 80 == 0, jump_held: true, ..Default::default() });
            }
            assert_eq!(g.things.thicket.as_ref().unwrap().hits, crate::things::HACKS);
            assert!(inside, "seed {seed}: kommt nicht in die Höhle, steht bei {}", q.local(flat(g.player.pos)));
            assert!(g.sports.cave, "seed {seed}: nicht als entdeckt gemeldet");
            // Kisten, die mit hineingeschoben wurden, stehen hier nicht im Weg
            g.things.crates.clear();
            put(&mut g, q.place(0.0, 3.2), q.pos.y, q.dir);
            hold(&mut g, Input { dir: q.dir, ..Default::default() }, 240, |_| false);
            let l = q.local(flat(g.player.pos));
            assert!(l.y < TABLE.0 - TABLE.2 && (g.player.pos.y - q.pos.y).abs() < 0.3, "seed {seed}: durch den Tisch bis {l}");
            press(&mut g);
            assert!(!g.sports.play, "ohne Modul läuft nichts");
            g.sports.games[seed as usize % 2] = true;
            for tool in [Tool::Hands, Tool::Spade] {
                g.sports.tool = tool;
                assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Play), "seed {seed}: Konsole nicht erreichbar bei {l}");
            }
            press(&mut g);
            assert!(std::mem::take(&mut g.sports.play), "seed {seed}");
        }
    }

    /// Unter manchen Kisten liegt etwas, das erst nach dem Wegschieben zu greifen ist.
    #[test]
    fn crates_hide_things() {
        let mut found = 0;
        for seed in 0..12 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            let all = g.things.caches.len();
            assert!(all <= g.things.crates.len());
            for _ in 0..all {
                let at = g.things.caches[0].pos;
                let beside = flat(at) + vec2(1.1, 0.0);
                put(&mut g, beside, at.y, vec2(-1.0, 0.0));
                g.things.caches[0].open = false;
                assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Cache(_))));
                g.things.crates.retain(|c| flat(c.pos).distance(flat(at)) > 2.5);
                let floor = g.world.height(beside.x, beside.y);
                put(&mut g, beside, floor, vec2(-1.0, 0.0));
                hold(&mut g, Input::default(), 5, |_| false);
                if !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Cache(0))) {
                    // Steht gerade etwas anderes im Weg
                    g.things.caches.remove(0);
                    continue;
                }
                let before = (g.sports.points, g.sports.spray, g.sports.salt, g.sports.knife, g.sports.machete, g.sports.bow, g.sports.ski, g.sports.sled, g.sports.picker, g.sports.band, g.sports.bangers, (g.sports.nuts, g.sports.icicles, g.sports.chisel, g.sports.cord, (g.sports.walkman, g.sports.pot, g.sports.pail, g.sports.stool, g.sports.bowl, g.sports.rope, g.sports.net, g.sports.feed)));
                press(&mut g);
                hold(&mut g, Input::default(), 240, |_| false);
                let s = &g.sports;
                assert!(before != (s.points, s.spray, s.salt, s.knife, s.machete, s.bow, s.ski, s.sled, s.picker, s.band, s.bangers, (s.nuts, s.icicles, s.chisel, s.cord, (s.walkman, s.pot, s.pail, s.stool, s.bowl, s.rope, s.net, s.feed))), "seed {seed}: Loch war leer");
                found += 1;
            }
        }
        println!("{found} Verstecke unter Kisten geleert");
        assert!(found >= 12);
    }

    /// Der ganze Weg: Ente werfen, Fernbedienung, Tor auf, losfahren, aussteigen.
    #[test]
    fn duck_remote_garage_buggy() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let q = g.world.places().garage;
            put(&mut g, q.place(0.5, -5.0), q.pos.y, q.dir);
            assert!(!g.sports.choices(&g.player, &g.things, &g.world).iter().any(|o| matches!(o, Offer::Door(_))), "ohne Fernbedienung kein Tor");
            // Geschlossen kommt man nicht hinein
            hold(&mut g, Input { dir: q.dir, ..Default::default() }, 360, |_| false);
            assert!(flat(g.player.pos - q.pos).dot(q.dir) < 0.1, "seed {seed}: durchs Tor gelaufen");
            g.sports.ducks = 1;
            put(&mut g, q.place(1.0, -5.0), q.pos.y, q.dir);
            g.sports.tool = Tool::Duck;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fling(_))), "seed {seed}: kein Entenwurf");
            press(&mut g);
            hold(&mut g, Input::default(), 240, |g| g.sports.remote).expect("Fernbedienung");
            assert_eq!(g.sports.ducks, 0);
            hold(&mut g, Input::default(), 400, |g| g.things.ducks.iter().all(|d| d.fly.is_none())).expect("Ente liegt");
            g.sports.tool = Tool::Hands;
            let found = g.sports.found;
            put(&mut g, q.place(0.5, -5.0), q.pos.y, q.dir);
            assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Door(true)));
            press(&mut g);
            hold(&mut g, Input::default(), 400, |g| g.things.garage.as_ref().unwrap().t == 1.0).expect("Tor offen");
            hold(&mut g, Input { dir: q.dir, ..Default::default() }, 900, |g| matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Board(0)))).expect("Buggy erreichbar");
            press(&mut g);
            assert_eq!(g.player.state, State::Drive);
            hold(&mut g, Input { drive: vec2(0.0, 1.0), ..Default::default() }, 600, |g| flat(g.things.vehicles[0].pos - q.pos).dot(q.dir) < -7.0).unwrap_or_else(|| panic!("seed {seed}: Buggy steckt bei {}", g.things.vehicles[0].pos));
            assert!(g.things.vehicles[0].vel.length() > 5.0);
            hold(&mut g, Input { drive: vec2(0.0, -1.0), ..Default::default() }, 300, |g| g.things.vehicles[0].vel.length() < 0.5).expect("bremst");
            press(&mut g);
            assert_eq!((g.player.state, g.player.ride), (State::Ground, None), "seed {seed}");
            let (car, me) = (&g.things.vehicles[0], g.player.pos);
            assert!((0.2..3.0).contains(&car.distance(me)), "seed {seed}: ausgestiegen {}", car.distance(me));
            assert!(g.sports.found >= found);
            // Der Buggy bleibt stehen
            let at = car.pos;
            hold(&mut g, Input::default(), 240, |_| false);
            assert!(g.things.vehicles[0].pos.distance(at) < 0.05, "seed {seed}: Buggy rollt weg");
        }
    }

    /// Ausgesetzte Fahrten kreuz und quer: nie ins Wasser, nie in den Boden, nie verloren.
    #[test]
    fn buggy_survives_wild_driving() {
        let mut far = 0.0f32;
        for seed in 0..10u32 {
            let mut g = Game::new(seed);
            let q = g.world.places().garage;
            g.things.garage.as_mut().unwrap().open = true;
            g.things.garage.as_mut().unwrap().t = 1.0;
            put(&mut g, q.place(0.0, -3.0), q.pos.y, -q.dir);
            g.things.board(&mut g.player, 0);
            let mut back = 0;
            let mut last = g.player.pos;
            for i in 0..120 * 40 {
                if i % 20 == 0 {
                    g.stream(usize::MAX);
                }
                if i % 180 == 179 {
                    if g.player.pos.distance(last) < 2.0 {
                        back = 170;
                    }
                    last = g.player.pos;
                }
                back -= 1;
                let steer = (i as f32 * DT * 0.5 + seed as f32).sin() * 0.5;
                g.step_world(&Input { drive: if back > 0 { vec2(0.9, -1.0) } else { vec2(steer, 1.0) }, ..Default::default() });
                let v = &g.things.vehicles[0];
                let h = g.world.height(v.pos.x, v.pos.z);
                assert!(v.pos.is_finite() && v.pos.y > h - 0.8, "seed {seed} {i}: im Boden bei {} ({h})", v.pos);
                assert!(!(v.grounded && v.pos.y < WATER - 0.1), "seed {seed} {i}: im Wasser {}", v.pos);
                assert!(v.vel.length() < 32.0 && v.vy.abs() < 60.0, "seed {seed}: {} {}", v.vel, v.vy);
            }
            far = far.max(flat(g.player.pos - q.pos).length());
        }
        assert!(far > 80.0, "nur {far} m weit gekommen");
    }

    #[test]
    fn boat_stays_on_its_lake() {
        for seed in 0..8u32 {
            let mut g = Game::new(seed);
            let q = g.world.places().boat;
            put(&mut g, q.place(1.7, 0.0), WATER - 1.1, -q.dir);
            hold(&mut g, Input::default(), 60, |_| false);
            assert!(g.sports.choices(&g.player, &g.things, &g.world).contains(&Offer::Board(1)), "seed {seed}: {:?} {}", g.player.state, g.player.pos);
            g.things.board(&mut g.player, 1);
            let mut fast = 0.0f32;
            for i in 0..120 * 30 {
                if i % 20 == 0 {
                    g.stream(usize::MAX);
                }
                let gas = if i / 500 % 3 == 2 { -1.0 } else { 1.0 };
                g.step_world(&Input { drive: vec2((i as f32 * 0.004).sin(), gas), ..Default::default() });
                let v = &g.things.vehicles[1];
                assert!(g.world.height(v.pos.x, v.pos.z) < WATER - 0.3 && v.pos.y.abs() < 0.4, "seed {seed} {i}: an Land {}", v.pos);
                fast = fast.max(v.vel.length());
            }
            assert!(fast > 4.0, "seed {seed}: nur {fast} m/s");
            assert!(!g.player.suit, "im Boot trocken");
            g.things.leave(&g.world, &mut g.player);
            assert!(matches!(g.player.state, State::Swim | State::Ground | State::Air) && g.player.ride.is_none());
        }
    }

    /// Beide Leitern hoch, vom Brett springen, Salto, Badesachen an und an Land wieder aus.
    #[test]
    fn tower_climb_dive_and_swimwear() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let q = g.world.places().tower;
            let foot = q.place(LADDERS[0].0, LADDERS[0].1 - 0.9);
            let y = g.world.height(foot.x, foot.y);
            put(&mut g, foot, y, q.dir);
            assert!(g.player.suit, "seed {seed}: am Turm in Badesachen");
            let up = Input { dir: q.dir, ..Default::default() };
            hold(&mut g, up, 900, |g| g.player.state == State::Ground && g.player.pos.y > DECKS[0] - 0.05).unwrap_or_else(|| panic!("seed {seed}: erste Leiter, {:?} {}", g.player.state, g.player.pos));
            put(&mut g, q.place(LADDERS[1].0, LADDERS[1].1 - 0.5), DECKS[0], q.dir);
            hold(&mut g, up, 900, |g| g.player.state == State::Ground && g.player.pos.y > DECKS[1] - 0.05).unwrap_or_else(|| panic!("seed {seed}: zweite Leiter, {:?} {}", g.player.state, g.player.pos));
            put(&mut g, q.place(1.15, 4.6), DECKS[1], q.dir);
            hold(&mut g, Input { jump: true, jump_held: true, run: true, ..up }, 60, |_| false);
            assert_eq!(g.player.state, State::Air);
            g.step_world(&Input { jump: true, ..up });
            hold(&mut g, up, 600, |g| g.player.state == State::Swim).expect("eintauchen");
            g.step_world(&Input::default());
            assert_eq!(g.sports.dives, 1);
            assert!(g.sports.points >= 11, "Salto zählt: {}", g.sports.points);
            assert!(g.player.suit);
            hold(&mut g, Input::default(), 400, |_| false);
            assert!(g.player.roll.abs() < 0.05, "schwimmt wieder aufrecht");
        }
        let mut g = Game::new(3);
        assert!(!g.player.suit, "an Land in Reisekleidung");
        g.step_world(&Input::default());
        assert!(!g.player.suit);
    }

    /// Der Buggy fährt brüchige Mauern um und bleibt an festen hängen.
    #[test]
    fn buggy_rams_weak_walls() {
        let mut g = Game::new(4);
        g.stream(usize::MAX);
        let (i, at, yaw) = g.things.walls.iter().enumerate().find(|(_, q)| q.weak && q.solid().is_some()).map(|(i, q)| (i, q.pos, q.yaw)).unwrap();
        let d = heading(yaw);
        let q = flat(at) - d * 2.6;
        g.player.pos = vec3(q.x, at.y, q.y);
        g.things.vehicles[0].pos = g.player.pos;
        g.things.vehicles[0].yaw = yaw;
        g.things.board(&mut g.player, 0);
        g.things.vehicles[0].vel = d * 13.0;
        hold(&mut g, Input { drive: vec2(0.0, 1.0), ..Default::default() }, 200, |g| g.things.walls[i].down()).expect("Mauer umgefahren");
        assert_eq!(g.sports.walls, 1);
    }
}
