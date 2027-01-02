//! Kleine Tiere: Krabben und Flusskrebse im flachen Wasser, Frösche auf den Seerosen.
//! Schnecken, Tausendfüßler und Asseln gibt es nur im Urwald.

use crate::game::{Bits, DT, Game};
use crate::models::{self, Item, Model};
use crate::player::State;
use crate::spine::{Wavy, wave};
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{CHUNK, Prop, PropKind, WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Crab,
    Crayfish,
    /// Wasserschnecke
    Pond,
    /// Landschnecke
    Snail,
    Millipede,
    /// Assel
    Louse,
}

/// So viele von jeder Art leben höchstens um die Figur.
const MANY: [(Kind, usize); 6] = [(Kind::Crab, 5), (Kind::Crayfish, 3), (Kind::Pond, 4), (Kind::Snail, 6), (Kind::Millipede, 3), (Kind::Louse, 8)];
/// Tausendfüßler: Ringe hinter dem Kopf, ihr Abstand und der Abstand der Spurpunkte
const RINGS: usize = 17;
const PITCH: f32 = 0.030;
const TRACE: f32 = 0.02;
/// So nah muss die Figur sein, um eine Assel zu berühren
const TOUCH: f32 = 0.45;
const COMES: (f32, f32) = (3.5, 20.0);
const LEAVES: f32 = 28.0;

pub struct Crawler {
    pub kind: Kind,
    pub pos: Vec3,
    face: Vec2,
    /// Laufrichtung: Krabben gehen seitwärts
    way: Vec2,
    v: f32,
    walk: f32,
    t: f32,
    n: i32,
    age: f32,
    /// Erschrocken (0..1): Scheren hoch oder ins Haus zurückgezogen
    fear: f32,
    seed: u32,
    /// Spur des Kopfs, neueste zuerst: Der Körper des Tausendfüßlers folgt ihr
    trail: VecDeque<Vec2>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Sit,
    /// Sprung von hier nach dort; `true`: auf ein anderes Blatt
    Leap { from: Vec3, to: Vec3, pad: bool },
    Gone,
}

pub struct Frog {
    /// Die Seerose, zu der er gehört
    key: (u32, u32),
    pub pos: Vec3,
    face: Vec2,
    pub mood: Mood,
    t: f32,
    /// Zeit bis zum nächsten Quaken
    croak: f32,
    n: i32,
}

#[derive(Default)]
pub struct Tiny {
    pub crawlers: Vec<Crawler>,
    pub frogs: Vec<Frog>,
    tick: u32,
}

/// Darf ein Tier dieser Art hier sein?
fn fits(w: &World, kind: Kind, q: Vec2) -> bool {
    // Diese hier leben nur im Urwald
    if !matches!(kind, Kind::Crab | Kind::Crayfish) && !w.grove.as_ref().is_some_and(|g| g.holds(q) && g.open(q, 0.1)) {
        return false;
    }
    let (h, rim, _) = w.sample(q.x, q.y);
    if rim - h > 0.3 {
        return false;
    }
    let wet = w.water(q.x, q.y) > WATER - 0.05 && !w.river.as_ref().is_some_and(|r| r.off(q) < 7.0) && w.surf.is_none_or(|s| flat(s.pos).distance(q) > crate::surf::EVEN + 2.0);
    match kind {
        // Krabben kommen auch ein Stück auf den Strand
        Kind::Crab => wet && (WATER - 1.9..WATER + 0.35).contains(&h),
        Kind::Crayfish => wet && (WATER - 2.6..WATER - 0.45).contains(&h),
        Kind::Pond => wet && (WATER - 2.4..WATER - 0.30).contains(&h),
        Kind::Snail | Kind::Millipede | Kind::Louse => h > WATER + 0.8 && h > w.water(q.x, q.y) + 0.05,
    }
}

impl Crawler {
    fn new(w: &World, kind: Kind, q: Vec2, seed: u32) -> Self {
        let face = Vec2::from_angle(unit(seed) * TAU);
        let trail = if kind == Kind::Millipede { (0..50).map(|k| q - face * TRACE * k as f32).collect() } else { VecDeque::new() };
        Crawler { trail, kind, pos: vec3(q.x, w.height(q.x, q.y), q.y), face, way: face, v: 0.0, walk: 0.0, t: 2.0 * unit(seed >> 4), n: 0, age: 0.0, fear: 0.0, seed }
    }

    fn step(&mut self, w: &World, me: Vec3, rush: bool, dt: f32) {
        (self.t, self.age) = (self.t - dt, self.age + dt);
        let to = flat(self.pos - me);
        let wood = matches!(self.kind, Kind::Millipede | Kind::Louse);
        // Wer langsam geht, kann den Krabblern im Laub aus der Nähe zusehen
        let near = to.length() < if self.kind == Kind::Louse { TOUCH } else if rush { 2.6 } else if wood { 0.6 } else { 1.3 } && (me.y - self.pos.y).abs() < 2.6;
        let snail = wood || matches!(self.kind, Kind::Pond | Kind::Snail);
        self.fear += ((near as i32 as f32) - self.fear) * (if near { 9.0 } else if self.kind == Kind::Louse { 0.2 } else { 0.9 } * dt).min(1.0);
        if near && !snail && self.t < 0.6 {
            // Die Krabbe rennt quer davon, der Krebs schnellt rückwärts
            self.way = if self.kind == Kind::Crab { let s = self.face.perp(); if s.dot(to) < 0.0 { -s } else { s } } else { -self.face };
            if self.way.dot(to) < 0.0 && self.kind == Kind::Crayfish {
                self.face = -to.normalize_or(Vec2::Y);
                self.way = -self.face;
            }
            self.t = 1.1;
        } else if self.t <= 0.0 {
            self.n += 1;
            let k = hash(self.n, 6, self.seed);
            self.t = 1.0 + 3.5 * unit(k >> 5);
            let turn = Vec2::from_angle((unit(k) - 0.5) * 2.4);
            self.face = turn.rotate(self.face).normalize_or(Vec2::Y);
            self.way = match self.kind { Kind::Crab => self.face.perp() * if k >> 19 & 1 == 0 { 1.0 } else { -1.0 }, _ => self.face };
        }
        let pause = self.n % 3 == 1 && !near;
        let fast = near || self.fear > 0.5;
        let want = match self.kind {
            _ if pause => 0.0,
            Kind::Crab => if fast { 1.7 } else { 0.32 },
            Kind::Crayfish => if fast && self.way.dot(self.face) < 0.0 { 2.4 * (0.4 + 0.6 * (self.t * 13.0).sin().abs()) } else { 0.16 },
            Kind::Millipede => 0.15 * (1.0 - 1.5 * self.fear).max(0.0),
            Kind::Louse => 0.10 * (1.0 - 1.5 * self.fear).max(0.0),
            _ => 0.045 * (1.0 - self.fear).max(0.0) * (1.0 + 0.3 * (self.walk * 40.0).sin()),
        };
        self.v += (want - self.v) * (8.0 * dt).min(1.0);
        let long = self.kind == Kind::Millipede;
        if long {
            // Er biegt in weiten Bögen ab, dabei schlängelt er etwas
            let a = self.face.angle_between(self.way) + 0.5 * (self.walk * 9.0).sin();
            self.face = Vec2::from_angle(a.clamp(-1.3, 1.3) * dt * (1.0 - self.fear)).rotate(self.face).normalize_or(Vec2::Y);
        }
        let go = if long { self.face } else { self.way };
        let q = flat(self.pos) + go * self.v * dt;
        if fits(w, self.kind, flat(self.pos) + go * 0.25) && fits(w, self.kind, q) {
            self.pos = vec3(q.x, w.height(q.x, q.y), q.y);
            self.walk += self.v * dt;
            if long && self.trail.front().is_none_or(|t| t.distance(q) >= TRACE) {
                self.trail.push_front(q);
                self.trail.truncate(64);
            }
        } else if long {
            self.way = Vec2::from_angle(2.0).rotate(self.face);
            self.v = 0.0;
        } else {
            self.way = -self.way;
            if self.kind != Kind::Crab {
                self.face = self.way;
            }
            self.v = 0.0;
        }
    }

    fn draw(&self, w: &World, out: &mut Vec<Wavy>) {
        let n = w.normal(self.pos.x, self.pos.z);
        let turn = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(self.face.x.atan2(self.face.y));
        let size = smooth(0.0, 0.6, self.age) * (1.25 + 0.5 * unit(self.seed >> 8));
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, self.pos);
        let mut put = |i: Item, m: Mat4| out.push((i, m, macroquad::math::Vec4::ZERO));
        match self.kind {
            Kind::Crab => {
                let a = self.walk * 30.0;
                let bob = 0.008 * (a * 2.0).sin() * (self.v * 3.0).min(1.0);
                let up = base * Mat4::from_translation(Vec3::Y * (0.075 + bob));
                put(Item::Crab, up);
                // Zwei Beinsätze im Wechsel, die Füße greifen seitwärts
                for (s, k) in [(0.0, 1.0), (PI, -1.0)] {
                    let lift = (a + s).cos().max(0.0) * 0.022 * (self.v * 4.0).min(1.0);
                    put(Item::CrabLegs, up * Mat4::from_translation(vec3(0.035 * (a + s).sin() * (self.v * 4.0).min(1.0), lift, 0.0)) * Mat4::from_rotation_y(s) * Mat4::from_rotation_z(0.06 * k * a.sin()));
                }
                let wave = 0.10 * (self.age * 2.1).sin() + self.fear * (0.75 + 0.2 * (self.age * 9.0).sin());
                for s in [1.0, -1.0] {
                    put(Item::CrabClaw, up * Mat4::from_translation(vec3(0.085 * s, 0.005, 0.075)) * Mat4::from_rotation_y(0.45 * s) * Mat4::from_rotation_x(-0.15 - wave));
                }
            }
            Kind::Crayfish => {
                let dart = self.fear * (self.v / 2.0).min(1.0);
                let m = base * Mat4::from_translation(Vec3::Y * (0.055 + 0.16 * dart)) * Mat4::from_rotation_x(-0.25 * dart);
                out.push((Item::Crayfish, m, wave(0.030, self.walk * 22.0 + self.age, 0.0, 0.20)));
            }
            Kind::Millipede => {
                // Jeder Ring sitzt auf der Spur des Kopfs; im Schreck rollt er sich zur Spirale ein
                let curl = smooth(0.25, 0.9, self.fear);
                let here = flat(self.pos);
                let ahead = self.trail.front().map_or(0.0, |t| t.distance(here)) / TRACE;
                let at = |s: f32| {
                    let k = s / TRACE - ahead;
                    if k <= 0.0 {
                        return here.lerp(self.trail.front().copied().unwrap_or(here), if ahead > 0.0 { s / TRACE / ahead } else { 0.0 });
                    }
                    let i = (k as usize).min(self.trail.len().saturating_sub(2));
                    self.trail[i].lerp(self.trail[i + 1], (k - i as f32).min(1.0))
                };
                let size = size * 0.9;
                let coil = |k: f32| { let a = 0.9 + 0.47 * k; here - self.face * 0.10 * size + Vec2::from_angle(a).rotate(self.face) * (0.022 + 0.0052 * k) * size };
                for k in (0..=RINGS).rev() {
                    let s = k as f32;
                    let spot = |s: f32| at(s * PITCH * size).lerp(coil(RINGS as f32 - s), curl);
                    let (p, d) = (spot(s), (spot((s - 0.5).max(0.0)) - spot(s + 0.5)).normalize_or(self.face));
                    // Die Beine laufen in Wellen von hinten nach vorn
                    let gait = (self.walk * 75.0 + s * 1.15).sin() * (self.v * 12.0).min(1.0);
                    let n = w.normal(p.x, p.y);
                    let turn = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(d.x.atan2(d.y) + 0.20 * gait) * Quat::from_rotation_z(0.10 * gait);
                    let thin = if k == RINGS { 0.75 } else { 1.0 };
                    let m = Mat4::from_scale_rotation_translation(vec3(thin, thin, 1.0) * size, turn, vec3(p.x, w.height(p.x, p.y), p.y));
                    put(if k == 0 { Item::MilliHead } else { Item::MilliRing }, m);
                }
            }
            Kind::Louse => {
                // Rollt sich bei Berührung zur Kugel
                let (size, curl) = (1.0, smooth(0.3, 0.8, self.fear));
                let hop = Mat4::from_scale(Vec3::splat(size)) * Mat4::from_rotation_y(0.07 * (self.walk * 130.0).sin());
                if curl < 0.5 {
                    put(Item::Louse, base * hop * Mat4::from_scale(vec3(1.0, 1.0 + 0.5 * curl, 1.0 - 0.6 * curl)));
                } else {
                    put(Item::LouseBall, base * hop);
                }
            }
            Kind::Pond | Kind::Snail => {
                // Im Schreck zieht sich die Schnecke ins Haus zurück
                let k = 1.0 - smooth(0.15, 0.8, self.fear);
                let creep = 1.0 + 0.09 * (self.walk * 90.0).sin();
                let body = base * Mat4::from_scale(vec3(0.5 + 0.5 * k, 0.35 + 0.65 * k, (0.25 + 0.75 * k) * creep));
                out.push((if self.kind == Kind::Pond { Item::PondBody } else { Item::SnailBody }, body, wave(0.016, self.age * 1.3, 0.05 * (self.age * 0.7).sin(), 0.16)));
                let tilt = Mat4::from_rotation_z(0.07 * (self.walk * 45.0).sin()) * Mat4::from_rotation_x(0.05 * (self.walk * 90.0).sin());
                out.push((if self.kind == Kind::Pond { Item::PondShell } else { Item::SnailShell }, base * Mat4::from_translation(Vec3::Y * (0.012 + 0.022 * k)) * tilt, macroquad::math::Vec4::ZERO));
            }
        }
    }
}

// ---------- Frösche ----------

fn key(p: &Prop) -> (u32, u32) {
    (p.pos.x.to_bits(), p.pos.z.to_bits())
}

/// Sitzplatz mitten auf einem der Blätter dieser Seerose.
fn seat(p: &Prop, k: i32) -> Vec3 {
    let a = k as f32 * 2.4 + (p.seed % 3) as f32;
    let at = vec3(a.cos(), 0.0, a.sin()) * (0.16 + 0.17 * k as f32) + Vec3::Y * (0.106 + 0.012 * (k % 3) as f32);
    p.pos + models::turn(p) * (at * models::scale(p))
}

impl Frog {
    fn new(p: &Prop) -> Self {
        let pos = seat(p, 2 + (p.seed >> 6) as i32 % 3);
        Frog { key: key(p), pos, face: Vec2::from_angle(unit(p.seed) * TAU), mood: Mood::Sit, t: 0.0, croak: 2.0 + 8.0 * unit(p.seed >> 7), n: 0 }
    }

    /// Ein Schritt; liefert, was zu hören und zu sehen ist: Quaken oder ein Platscher.
    fn step(&mut self, w: &World, me: Vec3, pads: &[Prop], dt: f32) -> Option<Noise> {
        self.t += dt;
        match self.mood {
            Mood::Gone => {
                if self.t > 18.0 && flat(self.pos - me).length() > 9.0 && let Some(p) = pads.iter().find(|p| key(p) == self.key) {
                    *self = Frog { n: self.n, ..Frog::new(p) };
                }
                None
            }
            Mood::Leap { from, to, pad } => {
                let k = (self.t / 0.62).min(1.0);
                self.pos = from.lerp(to, k) + Vec3::Y * 2.2 * k * (1.0 - k);
                if k < 1.0 {
                    return None;
                }
                (self.mood, self.t, self.pos) = (if pad { Mood::Sit } else { Mood::Gone }, 0.0, to);
                (!pad).then_some(Noise::Plosh)
            }
            Mood::Sit => {
                let off = flat(self.pos - me);
                if off.length() < 2.7 && (me.y - self.pos.y).abs() < 3.0 {
                    // Mit einem Satz ins Wasser
                    let d = off.normalize_or(self.face);
                    let way = [0.0, 0.7, -0.7, 1.4, -1.4].into_iter().map(|a| Vec2::from_angle(a).rotate(d)).find(|d| { let q = flat(self.pos) + *d * 1.7; w.height(q.x, q.y) < WATER - 0.35 }).unwrap_or(d);
                    self.leap(self.pos + vec3(way.x * 1.7, WATER - 0.05 - self.pos.y, way.y * 1.7), false);
                    return None;
                }
                self.croak -= dt;
                if self.croak > 0.0 {
                    return None;
                }
                self.n += 1;
                let h = hash(self.n, 8, self.key.0);
                self.croak = 4.0 + 7.0 * unit(h);
                // Manchmal springt er aufs Nachbarblatt
                if self.n % 3 == 0 && let Some(p) = pads.iter().filter(|p| key(p) != self.key && flat(p.pos - self.pos).length() < 3.2).min_by(|a, b| a.pos.distance(self.pos).total_cmp(&b.pos.distance(self.pos))) {
                    self.key = key(p);
                    self.leap(seat(p, 2 + (h >> 9) as i32 % 3), true);
                    return None;
                }
                Some(Noise::Croak)
            }
        }
    }

    fn leap(&mut self, to: Vec3, pad: bool) {
        self.face = flat(to - self.pos).normalize_or(self.face);
        (self.mood, self.t) = (Mood::Leap { from: self.pos, to, pad }, 0.0);
    }

    fn draw(&self, out: &mut Vec<(Item, Mat4)>) {
        let turn = Quat::from_rotation_y(self.face.x.atan2(self.face.y));
        match self.mood {
            Mood::Gone => {}
            Mood::Sit => {
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.35), turn, self.pos);
                out.push((Item::Frog, m));
                // Kurz vor dem Quaken bläht sich die Schallblase
                let puff = smooth(0.9, 0.1, self.croak) * (0.75 + 0.25 * (self.t * 22.0).sin()) + 0.10 * (self.t * 7.0).sin();
                out.push((Item::FrogThroat, m * Mat4::from_translation(vec3(0.0, 0.058, 0.082)) * Mat4::from_scale(Vec3::splat(0.55 + 0.9 * puff.max(0.0)))));
            }
            Mood::Leap { .. } => {
                let k = (self.t / 0.62).min(1.0);
                out.push((Item::FrogLeap, Mat4::from_scale_rotation_translation(Vec3::splat(1.35), turn * Quat::from_rotation_x(-0.75 + 1.7 * k), self.pos)));
            }
        }
    }
}

// ---------- Anbindung ----------

/// Seerosen in der Nähe
fn pads(w: &World, p: Vec3) -> Vec<Prop> {
    let c = (flat(p) / CHUNK as f32).floor().as_ivec2();
    (-1..=1).flat_map(|i| (-1..=1).map(move |j| (c.x + i, c.y + j))).filter_map(|k| w.chunks.get(&k)).flat_map(|c| &c.props).filter(|q| q.kind == PropKind::Lily && q.pos.distance(p) < 32.0).copied().collect()
}

pub fn update(g: &mut Game) {
    let mut q = std::mem::take(&mut g.things.tiny);
    q.tick += 1;
    let me = g.player.pos;
    let rush = g.player.speed() > 2.2;
    q.crawlers.retain(|c| c.pos.distance(me) < LEAVES);
    if q.tick % 5 == 0 {
        let k = hash(q.tick as i32, me.x as i32, g.world.seed ^ 97);
        let (kind, most) = MANY[(k >> 3) as usize % MANY.len()];
        // Am Anfang dürfen sie überall auftauchen, später nur in einiger Entfernung
        let near = if q.tick < 400 { COMES.0 } else { 9.0 };
        let mut at = flat(me) + Vec2::from_angle(unit(k >> 5) * TAU) * (near + (COMES.1 - near) * unit(k >> 13));
        // Asseln leben gesellig
        if kind == Kind::Louse && let Some(c) = q.crawlers.iter().find(|c| c.kind == kind && c.pos.distance(me) > near) && k & 3 != 0 {
            at = flat(c.pos) + Vec2::from_angle(unit(k >> 5) * TAU) * (0.25 + 0.5 * unit(k >> 13));
        }
        if q.crawlers.iter().filter(|c| c.kind == kind).count() < most && fits(&g.world, kind, at) && (matches!(kind, Kind::Crab | Kind::Crayfish | Kind::Pond) || g.world.vacant(at, -5.0)) {
            q.crawlers.push(Crawler::new(&g.world, kind, at, k));
        }
    }
    for c in &mut q.crawlers {
        c.step(&g.world, me, rush, DT);
    }
    if q.tick % 40 == 1 {
        let all = pads(&g.world, me);
        // Ab und zu sitzt einer da, nicht auf jedem Blatt
        q.frogs.retain(|f| all.iter().any(|p| key(p) == f.key));
        for p in all.iter().filter(|p| (p.seed >> 4).is_multiple_of(4)) {
            if q.frogs.len() < 9 && q.frogs.iter().all(|f| f.key != key(p)) {
                q.frogs.push(Frog::new(p));
            }
        }
    }
    if !q.frogs.is_empty() {
        let busy = q.frogs.iter().any(|f| f.croak < DT * 2.0 || f.t > 18.0);
        let all = if busy { pads(&g.world, me) } else { Vec::new() };
        for f in &mut q.frogs {
            match f.step(&g.world, me + Vec3::Y * if g.player.state == State::Swim { 1.0 } else { 0.0 }, &all, DT) {
                Some(Noise::Plosh) => {
                    g.burst(12, f.pos, 1.1, 2.0, Bits::Drop);
                    g.sports.noises.push(Noise::Plosh);
                }
                Some(n) if f.pos.distance(me) < 15.0 => g.sports.noises.push(n),
                _ => {}
            }
        }
    }
    g.things.tiny = q;
}

pub fn waves(g: &Game, out: &mut Vec<Wavy>) {
    g.things.tiny.crawlers.iter().filter(|c| c.pos.distance(g.cam.eye) < 30.0).for_each(|c| c.draw(&g.world, out));
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    g.things.tiny.frogs.iter().filter(|c| c.pos.distance(g.cam.eye) < 40.0).for_each(|f| f.draw(out));
}

/// Für Prüfbilder: von jeder Art eines nebeneinander um `at`.
pub fn show(g: &mut Game, at: Vec3, land: bool) {
    let all: &[Kind] = if land { &[Kind::Snail, Kind::Millipede, Kind::Louse, Kind::Snail, Kind::Louse, Kind::Louse] } else { &[Kind::Crab, Kind::Crayfish, Kind::Pond, Kind::Crab] };
    g.things.tiny.crawlers = all.iter().enumerate().map(|(k, kind)| {
        let q = flat(at) + Vec2::from_angle(k as f32 * 1.7) * 0.45;
        let mut c = Crawler::new(&g.world, *kind, q, 5 + k as u32 * 977);
        c.age = 1.0;
        c
    }).collect();
}

// ---------- Körper ----------

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 2, false, c, 0.3, 11);
    let (black, white) = (vec3(0.05, 0.05, 0.06), vec3(0.97, 0.97, 0.93));
    let (red, dark) = (vec3(0.86, 0.36, 0.20), vec3(0.50, 0.24, 0.17));
    match i {
        Item::Crab => {
            m.loft(&[(-0.085, 0.060, 0.018), (-0.045, 0.115, 0.040), (0.015, 0.140, 0.048), (0.060, 0.115, 0.036), (0.082, 0.080, 0.018)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y * 0.7)), 3, 16, &|p| if p.y > -0.004 { red } else { vec3(0.95, 0.80, 0.62) }, 0.4);
            for s in [-1.0, 1.0] {
                // Stielaugen
                m.rod(vec3(0.032 * s, 0.020, 0.072), vec3(0.038 * s, 0.062, 0.088), 0.007, 0.006, 6, red, 0.0);
                ball(&mut m, vec3(0.039 * s, 0.070, 0.091), Vec3::splat(0.013), black);
                for k in 0..3 {
                    ball(&mut m, vec3(s * (0.03 + 0.025 * k as f32), 0.040, -0.02 + 0.02 * k as f32), Vec3::splat(0.010), red * 1.15);
                }
            }
        }
        Item::CrabLegs => {
            for (s, z) in [(1.0, 0.045), (1.0, -0.025), (-1.0, 0.045), (-1.0, -0.025)] {
                let knee = vec3(0.185 * s, 0.040, z * 1.5);
                m.rod(vec3(0.10 * s, 0.0, z), knee, 0.014, 0.012, 6, red * 0.95, 0.1);
                m.rod(knee, vec3(0.245 * s, -0.078, z * 1.9), 0.012, 0.004, 6, red * 0.85, 0.1);
            }
        }
        Item::CrabClaw => {
            m.rod(Vec3::ZERO, vec3(0.0, 0.015, 0.075), 0.016, 0.018, 7, red, 0.1);
            ball(&mut m, vec3(0.0, 0.020, 0.105), vec3(0.030, 0.026, 0.042), red);
            m.rod(vec3(0.014, 0.025, 0.130), vec3(0.004, 0.035, 0.195), 0.017, 0.004, 6, red * 1.1, 0.0);
            m.rod(vec3(-0.014, 0.012, 0.130), vec3(-0.002, 0.010, 0.190), 0.014, 0.004, 6, white * 0.9, 0.0);
        }
        Item::Crayfish => {
            // Panzer vorn, gegliederter Schwanz mit Fächer hinten
            let skin = |p: Vec3| dark * if p.z < 0.0 && ((p.z * 40.0).rem_euclid(1.0)) < 0.35 { 0.65 } else { 1.0 };
            m.loft(&[(-0.155, 0.020, 0.012), (-0.10, 0.028, 0.020), (-0.02, 0.036, 0.028), (0.05, 0.042, 0.036), (0.12, 0.032, 0.028), (0.17, 0.008, 0.008)].map(|(z, x, y)| (Vec3::Z * z, x, y, y * 0.8)), 6, 10, &skin, 0.3);
            for k in -2..=2 {
                let a = k as f32 * 0.42;
                ball(&mut m, vec3(a.sin() * 0.045, 0.0, -0.165 - 0.030 * a.cos()), vec3(0.014, 0.005, 0.030), dark * 1.15);
            }
            for s in [-1.0, 1.0] {
                for k in 0..4 {
                    let z = 0.075 - 0.032 * k as f32;
                    m.rod(vec3(0.034 * s, -0.008, z), vec3(0.085 * s, 0.012, z * 1.2), 0.006, 0.005, 5, dark, 0.0);
                    m.rod(vec3(0.085 * s, 0.012, z * 1.2), vec3(0.110 * s, -0.050, z * 1.35), 0.005, 0.002, 5, dark, 0.0);
                }
                // Scheren und lange Fühler
                m.rod(vec3(0.028 * s, 0.0, 0.11), vec3(0.070 * s, 0.006, 0.165), 0.010, 0.011, 6, dark, 0.0);
                ball(&mut m, vec3(0.073 * s, 0.008, 0.192), vec3(0.018, 0.013, 0.030), dark * 1.1);
                m.rod(vec3(0.080 * s, 0.010, 0.210), vec3(0.068 * s, 0.012, 0.262), 0.010, 0.003, 5, dark * 1.2, 0.0);
                m.rod(vec3(0.062 * s, 0.006, 0.210), vec3(0.060 * s, 0.008, 0.252), 0.008, 0.002, 5, dark * 1.2, 0.0);
                m.rod(vec3(0.012 * s, 0.012, 0.16), vec3(0.055 * s, 0.050, 0.245), 0.003, 0.002, 4, dark * 1.3, 0.0);
                m.rod(vec3(0.055 * s, 0.050, 0.245), vec3(0.120 * s, 0.045, 0.300), 0.002, 0.001, 4, dark * 1.3, 0.0);
                ball(&mut m, vec3(0.018 * s, 0.024, 0.145), Vec3::splat(0.008), black);
            }
        }
        Item::SnailBody | Item::PondBody => {
            let skin = if i == Item::SnailBody { vec3(0.72, 0.62, 0.48) } else { vec3(0.36, 0.38, 0.34) };
            m.loft(&[(-0.16, 0.006, 0.006), (-0.09, 0.028, 0.016), (0.0, 0.036, 0.026), (0.08, 0.030, 0.034), (0.13, 0.024, 0.038), (0.155, 0.012, 0.022)].map(|(z, x, y)| (vec3(0.0, 0.006, z), x, y, 0.007)), 4, 10, &|p| skin * if p.y < 0.006 { 0.8 } else { 1.0 }, 0.5);
            for s in [-1.0, 1.0] {
                let tip = vec3(0.026 * s, 0.088, 0.168);
                m.rod(vec3(0.011 * s, 0.032, 0.135), tip, 0.005, 0.0035, 5, skin, 0.0);
                ball(&mut m, tip, Vec3::splat(0.007), black);
                m.rod(vec3(0.010 * s, 0.014, 0.148), vec3(0.018 * s, 0.014, 0.176), 0.004, 0.002, 4, skin, 0.0);
            }
        }
        Item::SnailShell | Item::PondShell => {
            // Gewundenes Haus: Kugeln auf einer Spirale, die nach außen wächst
            let land = i == Item::SnailShell;
            let c = if land { [vec3(0.80, 0.56, 0.30), vec3(0.52, 0.31, 0.17)] } else { [vec3(0.34, 0.28, 0.20), vec3(0.22, 0.20, 0.16)] };
            for k in 0..34 {
                let u = k as f32 / 33.0;
                let a = -u * TAU * 2.4 + 2.2;
                let r = 0.008 + 0.052 * u * u;
                let big = 0.016 + 0.034 * u;
                let side = (1.0 - u) * if land { 0.022 } else { 0.050 };
                for s in if land { &[1.0, -1.0][..] } else { &[1.0] } {
                    ball(&mut m, vec3(side * s, 0.078 + a.sin() * r, -0.018 + a.cos() * r), vec3(big * 0.9, big, big), c[(k / 3) % 2]);
                }
            }
        }
        Item::MilliHead | Item::MilliRing => {
            // Glänzende dunkle Ringe mit hellem Saum, darunter zwei Beinpaare
            let (shell, rim, leg) = (vec3(0.34, 0.16, 0.11), vec3(0.78, 0.44, 0.20), vec3(0.86, 0.56, 0.30));
            let head = i == Item::MilliHead;
            let c = vec3(0.0, 0.028, 0.0);
            if head {
                ball(&mut m, c, vec3(0.022, 0.021, 0.024), rim * 0.9);
                for s in [-1.0, 1.0] {
                    ball(&mut m, c + vec3(0.013 * s, 0.009, 0.014), Vec3::splat(0.006), black);
                    m.rod(c + vec3(0.008 * s, 0.006, 0.020), vec3(0.026 * s, 0.040, 0.050), 0.004, 0.003, 5, leg, 0.0);
                    m.rod(vec3(0.026 * s, 0.040, 0.050), vec3(0.034 * s, 0.018, 0.068), 0.003, 0.002, 5, leg, 0.0);
                }
            } else {
                ball(&mut m, c, vec3(0.025, 0.024, 0.019), shell);
                ball(&mut m, c - Vec3::Z * 0.010, vec3(0.0235, 0.0225, 0.009), rim);
                for s in [-1.0, 1.0] {
                    for z in [-0.008, 0.008] {
                        m.rod(vec3(0.014 * s, 0.020, z), vec3(0.036 * s, 0.022, z), 0.0035, 0.003, 4, leg, 0.0);
                        m.rod(vec3(0.036 * s, 0.022, z), vec3(0.047 * s, 0.0, z * 1.3), 0.003, 0.0015, 4, leg, 0.0);
                    }
                }
            }
        }
        Item::Louse => {
            // Sieben überlappende Schilde auf ovalem Umriss
            let skin = vec3(0.43, 0.45, 0.50);
            for k in 0..8 {
                let z = 0.072 - 0.020 * k as f32;
                let w = 0.050 * (1.0 - ((z / 0.100) * (z / 0.100))).max(0.05).sqrt();
                ball(&mut m, vec3(0.0, 0.016, z), vec3(w, w * 0.72, 0.017), skin * if k % 2 == 0 { 1.0 } else { 0.74 });
            }
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.020 * s, 0.030, 0.082), Vec3::splat(0.005), black);
                m.rod(vec3(0.010 * s, 0.018, 0.084), vec3(0.030 * s, 0.026, 0.112), 0.004, 0.003, 5, skin * 0.8, 0.0);
                m.rod(vec3(0.030 * s, 0.026, 0.112), vec3(0.052 * s, 0.010, 0.126), 0.003, 0.0015, 5, skin * 0.8, 0.0);
                for k in 0..6 {
                    let z = 0.050 - 0.021 * k as f32;
                    m.rod(vec3(0.030 * s, 0.014, z), vec3(0.062 * s, 0.0, z * 1.15), 0.004, 0.002, 4, skin * 1.25, 0.0);
                }
            }
        }
        Item::LouseBall => {
            let skin = vec3(0.43, 0.45, 0.50);
            for k in 0..9 {
                let a = k as f32 / 9.0 * TAU;
                ball(&mut m, vec3(0.0, 0.046 + 0.016 * a.sin(), 0.016 * a.cos()), vec3(0.043, 0.031, 0.031), skin * if k % 2 == 0 { 1.0 } else { 0.74 });
            }
        }
        Item::Frog | Item::FrogLeap => {
            let (green, pale) = (vec3(0.36, 0.68, 0.22), vec3(0.90, 0.92, 0.66));
            let leap = i == Item::FrogLeap;
            let tip = if leap { Quat::IDENTITY } else { Quat::from_rotation_x(-0.42) };
            let at = |v: Vec3| tip * v + Vec3::Y * if leap { 0.0 } else { 0.060 };
            m.loft(&[(-0.095, 0.022, 0.016), (-0.05, 0.052, 0.036), (0.01, 0.060, 0.044), (0.06, 0.056, 0.036), (0.10, 0.030, 0.014)].map(|(z, x, y)| (at(Vec3::Z * z), x, y, y)), 4, 14, &|p| if (tip.inverse() * (p - at(Vec3::ZERO))).y > -0.010 { green } else { pale }, 0.3);
            for k in 0..7 {
                let (x, z) = ([0.02, -0.025, 0.035, -0.04, 0.0, 0.03, -0.015][k], -0.07 + 0.018 * k as f32);
                ball(&mut m, at(vec3(x, 0.036 - 6.0 * x * x, z)), vec3(0.010, 0.005, 0.010), green * 0.6);
            }
            for s in [-1.0, 1.0] {
                let eye = at(vec3(0.034 * s, 0.036, 0.062));
                ball(&mut m, eye, Vec3::splat(0.020), green);
                ball(&mut m, eye + vec3(0.008 * s, 0.004, 0.007), Vec3::splat(0.015), vec3(0.96, 0.80, 0.25));
                ball(&mut m, eye + vec3(0.017 * s, 0.005, 0.012), vec3(0.008, 0.004, 0.008), black);
                // Hinterbeine: gefaltet im Sitzen, lang gestreckt im Sprung
                let hip = at(vec3(0.045 * s, -0.008, -0.060));
                let (knee, heel, toe) = if leap {
                    (vec3(0.070 * s, 0.0, -0.150), vec3(0.048 * s, 0.0, -0.245), vec3(0.060 * s, -0.005, -0.320))
                } else {
                    (vec3(0.105 * s, 0.062, 0.020), vec3(0.085 * s, 0.014, -0.075), vec3(0.125 * s, 0.006, 0.010))
                };
                m.rod(hip, knee, 0.024, 0.016, 8, green, 0.2);
                m.rod(knee, heel, 0.016, 0.010, 7, green * 0.9, 0.2);
                m.rod(heel, toe, 0.010, 0.008, 6, green * 0.9, 0.2);
                let d = (toe - heel).normalize();
                for k in -1..=1 {
                    let f = Quat::from_rotation_y(0.5 * k as f32) * d;
                    m.rod(toe, toe + f * 0.040, 0.006, 0.008, 5, green * 0.8, 0.0);
                }
                // Vorderbeine
                let (shoulder, hand) = if leap { (vec3(0.045 * s, -0.018, 0.050), vec3(0.060 * s, -0.030, -0.030)) } else { (at(vec3(0.045 * s, -0.020, 0.045)), vec3(0.068 * s, 0.006, 0.085)) };
                m.rod(shoulder, hand, 0.013, 0.008, 6, green, 0.2);
                for k in -1..=1 {
                    let f = Quat::from_rotation_y(0.6 * k as f32) * if leap { -Vec3::Z } else { Vec3::Z };
                    m.rod(hand, hand + f * 0.022, 0.005, 0.006, 5, green * 0.8, 0.0);
                }
            }
        }
        // Schallblase
        _ => ball(&mut m, Vec3::ZERO, vec3(0.034, 0.026, 0.028), vec3(0.94, 0.94, 0.72)),
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Wer eine Assel berührt, bekommt eine Kugel zu sehen; nach ein paar Sekunden läuft sie weiter.
    #[test]
    fn woodlice_curl_up_when_touched() {
        let mut g = Game::new(4);
        let q = g.world.grove.as_ref().expect("Urwald").hut().place(4.0, 4.5);
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.stream(usize::MAX);
        let me = g.player.pos;
        let ball = |c: &Crawler, w: &World| { let mut out = Vec::new(); c.draw(w, &mut out); out[0].0 == Item::LouseBall };
        let mut c = Crawler::new(&g.world, Kind::Louse, q + Vec2::X * 1.2, 7);
        (0..60).for_each(|_| c.step(&g.world, me, true, DT));
        assert!(!ball(&c, &g.world), "rollt sich schon ohne Berührung ein");
        let at = c.pos;
        (0..60).for_each(|_| c.step(&g.world, at + Vec3::X * 0.3, false, DT));
        assert!(ball(&c, &g.world));
        let at = c.pos;
        (0..120).for_each(|_| c.step(&g.world, at + Vec3::X * 5.0, false, DT));
        assert!(ball(&c, &g.world) && c.pos.distance(at) < 0.05, "bleibt nicht liegen");
        (0..120 * 8).for_each(|_| c.step(&g.world, at + Vec3::X * 5.0, false, DT));
        assert!(!ball(&c, &g.world));
    }

    /// Im Urwald leben Schnecken, Tausendfüßler und Asseln; draußen am See gibt es keine davon.
    #[test]
    fn woodland_crawlers_stay_in_the_forest() {
        let mut seen = std::collections::BTreeMap::new();
        for seed in 0..4 {
            let mut g = Game::new(seed);
            let Some(q) = g.world.grove.as_ref().map(|q| q.hut().place(4.0, 4.5)) else { continue };
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.stream(usize::MAX);
            for i in 0..120 * 40 {
                g.step_world(&Input::default());
                if i % 20 == 0 {
                    for c in &g.things.tiny.crawlers {
                        *seen.entry(format!("{:?}", c.kind)).or_insert(0) += 1;
                        assert!(c.pos.is_finite() && fits(&g.world, c.kind, flat(c.pos)), "Welt {seed}: {:?} bei {}", c.kind, c.pos);
                    }
                    // Der Körper des Tausendfüßlers hängt zusammen
                    for c in g.things.tiny.crawlers.iter().filter(|c| c.kind == Kind::Millipede) {
                        assert!(c.trail.iter().zip(c.trail.iter().skip(1)).all(|(a, b)| a.distance(*b) < TRACE * 1.5));
                    }
                }
            }
        }
        println!("{seen:?}");
        for k in [Kind::Pond, Kind::Snail, Kind::Millipede, Kind::Louse] {
            assert!(seen.contains_key(&format!("{k:?}")), "{k:?} fehlt: {seen:?}");
        }
    }

    /// Am See leben bald alle Arten, jede bleibt in ihrem Revier auf dem Boden.
    #[test]
    fn crawlers_keep_to_their_ground() {
        let mut seen = std::collections::BTreeMap::new();
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let b = g.world.places().boat;
            // Am Ufer, wo Wasser und Land nah sind
            let at = (1..30).map(|k| flat(b.pos) - Vec2::from_angle(0.0).rotate(Vec2::new(-b.dir.y, b.dir.x)) * k as f32 * 0.7).find(|q| g.world.height(q.x, q.y) > WATER + 0.3).unwrap_or(flat(b.pos));
            g.player.pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
            g.stream(usize::MAX);
            for i in 0..120 * 40 {
                g.step_world(&Input::default());
                if i % 20 == 0 {
                    for c in &g.things.tiny.crawlers {
                        *seen.entry(format!("{:?}", c.kind)).or_insert(0) += 1;
                        let h = g.world.height(c.pos.x, c.pos.z);
                        assert!((c.pos.y - h).abs() < 0.02 && fits(&g.world, c.kind, flat(c.pos)), "Welt {seed}: {:?} bei {}", c.kind, c.pos);
                    }
                }
            }
        }
        println!("{seen:?}");
        assert_eq!(seen.keys().collect::<Vec<_>>(), ["Crab", "Crayfish"], "{seen:?}");
    }

    /// Frösche sitzen auf Seerosen; wer ihnen zu nahe kommt, verscheucht sie ins Wasser.
    #[test]
    fn frogs_leap_off_their_pads() {
        let mut met = 0;
        for seed in 0..6 {
            let mut g = Game::new(seed);
            g.player.pos = g.world.places().tower.pos;
            (0..6).for_each(|_| g.stream(usize::MAX));
            g.player.enter(State::Ground);
            (0..90).for_each(|_| g.step_world(&Input::default()));
            let Some(f) = g.things.tiny.frogs.iter().find(|f| f.mood == Mood::Sit) else { continue };
            met += 1;
            let (at, k) = (f.pos, f.key);
            assert!((WATER..WATER + 0.3).contains(&at.y), "Welt {seed}: Frosch bei {at}");
            g.player.enter(State::Swim);
            g.player.pos = at + vec3(1.5, -1.25, 0.0);
            let mut noises = Vec::new();
            for _ in 0..120 {
                g.step_world(&Input::default());
                noises.append(&mut g.sports.noises);
            }
            let f = g.things.tiny.frogs.iter().find(|f| f.key == k).expect("Frosch");
            assert!(f.mood == Mood::Gone && noises.contains(&Noise::Plosh), "Welt {seed}: {:?}", f.mood);
        }
        assert!(met >= 3, "nur {met} Frösche");
    }
}
