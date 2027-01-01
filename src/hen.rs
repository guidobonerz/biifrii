//! Hühner: brüten auf ihren Nestern, scharren in der Nähe, manche führen Küken.
//! Eier lassen sich stehlen, werfen und über dem Lagerfeuer kochen.

use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::inventory::Tool;
use crate::models::{Item, Model};
use crate::player::{Gesture, Player};
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Fill, HALF, Pellet, Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

/// So viele Eier passen ins Nest, so lange dauert das nächste, so viele kann man tragen.
const CLUTCH: u32 = 3;
const LAY: f32 = 45.0;
const CARRY: u32 = 12;
/// Kochzeit, und so viele Eier passen in den Kessel.
pub const BOIL: f32 = 8.0;
pub const KETTLE: u32 = 3;
/// Griff ins Nest: Dauer und Zugriff; Wurf ebenso.
const STEAL: (f32, f32) = (0.9, 0.5);
const LOB: (f32, f32) = (0.46, 0.25);
/// Schritt, Lauf, und so weit entfernt sie sich höchstens vom Nest.
const PACE: (f32, f32) = (0.7, 3.4);
const ROAM: f32 = 3.2;
const LEASH: f32 = 14.0;
/// Etwas größer als in echt, damit man sie erkennt.
const SIZE: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Geht zum Nest und setzt sich.
    Sit,
    Stroll,
    Peck,
    /// Rennt dem Eierdieb hinterher.
    Angry,
    Flee,
}

/// Was eine Henne gerade tut, für Töne und Meldungen.
enum News {
    Cluck,
    /// Hat den Dieb erwischt
    Pecked,
}

/// Füße, die nur dorthin laufen, wo es eben, trocken und frei ist.
#[derive(Clone, Copy)]
pub struct Feet {
    pub pos: Vec3,
    pub face: Vec2,
    pub speed: f32,
    pub walk: f32,
}

impl Feet {
    fn free(&self, w: &World, t: &Things, q: Vec2, r: f32) -> bool {
        let h = w.height(q.x, q.y);
        h > w.water(q.x, q.y).max(WATER) + 0.06
            && (h - self.pos.y).abs() < 0.35
            && w.slope(q.x, q.y, 0.3).length() < 0.8
            && t.solids.iter().all(|s| h > s.top - 0.1 || h < s.low - 1.0 || !s.covers(q, r))
            && t.crates.iter().all(|c| (c.pos.y - h).abs() > 1.2 || flat(c.pos).distance(q) > HALF * 1.42 + r)
    }

    /// Läuft in Richtung `dir`, an Hindernissen vorbei. Kommt sie voran?
    pub fn go(&mut self, w: &World, t: &Things, dir: Vec2, want: f32, r: f32, dt: f32) -> bool {
        let way = (want > 0.02).then(|| [0.0, 0.5, -0.5, 1.0, -1.0, 1.7, -1.7].into_iter().map(|a| Vec2::from_angle(a).rotate(dir)).find(|d| self.free(w, t, flat(self.pos) + *d * 0.35, r))).flatten();
        self.speed += (if way.is_some() { want } else { 0.0 } - self.speed) * (9.0 * dt).min(1.0);
        if let Some(d) = way {
            let a = self.face.angle_between(d);
            self.face = Vec2::from_angle(a.clamp(-8.0 * dt, 8.0 * dt)).rotate(self.face).normalize_or(Vec2::Y);
        }
        let was = self.pos;
        if self.speed > 0.02 {
            let step = self.face * self.speed * dt;
            self.pos += vec3(step.x, 0.0, step.y);
            w.keep_out(&mut self.pos, r);
            if !self.free(w, t, flat(self.pos), 0.0) {
                self.pos = was;
            }
            self.walk += flat(self.pos - was).length() * 16.0;
        }
        self.pos.y = w.height(self.pos.x, self.pos.z);
        self.pos != was
    }
}

pub struct Chick {
    feet: Feet,
    seed: u32,
}

pub struct Hen {
    pub nest: Vec3,
    pub eggs: u32,
    /// Zeit bis zum nächsten Ei
    lay: f32,
    feet: Feet,
    pub mood: Mood,
    t: f32,
    goal: Vec2,
    /// Kopf unten, Flügel schlagen, sitzt: je 0..1
    low: f32,
    flap: f32,
    sit: f32,
    clock: f32,
    cluck: f32,
    n: i32,
    seed: u32,
    pub chicks: Vec<Chick>,
}

impl Hen {
    /// `mother`: Sie führt schon Küken.
    pub fn new(nest: Vec3, seed: u32, mother: bool) -> Self {
        let face = Vec2::from_angle(unit(seed) * TAU);
        let feet = |pos: Vec3| Feet { pos, face, speed: 0.0, walk: 0.0 };
        let chicks = (0..if mother { 3 + (seed >> 4) % 3 } else { 0 }).map(|k| Chick { feet: feet(nest), seed: hash(k as i32, 7, seed) }).collect();
        Hen {
            nest,
            eggs: if mother { 1 } else { 2 + (seed >> 9) % 2 },
            lay: LAY,
            feet: feet(nest),
            mood: if mother || (seed >> 12).is_multiple_of(3) { Mood::Peck } else { Mood::Sit },
            t: 1.0 + 12.0 * unit(seed >> 3),
            goal: flat(nest),
            low: 0.0,
            flap: 0.0,
            sit: 0.0,
            clock: unit(seed >> 5) * 20.0,
            cluck: 2.0 + 8.0 * unit(seed >> 7),
            n: 0,
            seed,
            chicks,
        }
    }

    pub fn pos(&self) -> Vec3 {
        self.feet.pos
    }

    pub fn flee(&mut self, from: Vec3) {
        if self.mood != Mood::Angry {
            (self.mood, self.t) = (Mood::Flee, 1.6);
            self.goal = flat(self.feet.pos) + flat(self.feet.pos - from).normalize_or(Vec2::Y) * 6.0;
        }
    }

    fn mother(&self) -> bool {
        !self.chicks.is_empty()
    }

    /// Nächster Einfall, wenn sie mit dem letzten fertig ist.
    fn next(&mut self) {
        self.n += 1;
        let k = hash(self.n, 3, self.seed);
        let far = flat(self.feet.pos).distance(flat(self.nest));
        (self.mood, self.t) = match self.mood {
            Mood::Stroll if far < ROAM * 1.5 => (Mood::Peck, 1.8 + 2.5 * unit(k)),
            _ if far < ROAM * 1.5 && k.is_multiple_of(if self.mother() { 9 } else { 4 }) => (Mood::Sit, 14.0 + 14.0 * unit(k >> 4)),
            _ => {
                self.goal = flat(self.nest) + Vec2::from_angle(unit(k >> 6) * TAU) * (0.8 + (ROAM - 0.8) * unit(k >> 13));
                (Mood::Stroll, 7.0)
            }
        };
    }

    fn step(&mut self, w: &World, t: &Things, p: &Player, dt: f32) -> Option<News> {
        self.t -= dt;
        self.clock += dt;
        let most = if self.mother() { 1 } else { CLUTCH };
        if self.eggs < most {
            self.lay -= dt;
            if self.lay <= 0.0 {
                (self.eggs, self.lay) = (self.eggs + 1, LAY);
            }
        }
        let here = flat(self.feet.pos);
        let to = flat(p.pos - self.feet.pos);
        let mut news = None;
        if to.length() < 1.6 && p.speed() > 3.5 && self.sit < 0.5 {
            self.flee(p.pos);
        }
        if self.mood == Mood::Angry {
            self.goal = flat(p.pos);
            if to.length() < 0.75 && (p.pos.y - self.feet.pos.y).abs() < 0.8 {
                // Einmal gezwickt, dann ist es gut
                news = Some(News::Pecked);
                self.t = 0.0;
            }
            if here.distance(flat(self.nest)) > LEASH {
                self.t = 0.0;
            }
        }
        if self.mood == Mood::Sit {
            self.goal = flat(self.nest);
        }
        if self.t <= 0.0 {
            self.next();
        }
        let d = self.goal - here;
        let pace = match self.mood {
            Mood::Peck => 0.0,
            Mood::Angry | Mood::Flee => PACE.1,
            _ if here.distance(flat(self.nest)) > ROAM * 2.0 => PACE.1 * 0.6,
            _ => PACE.0,
        };
        let close = d.length() < 0.10;
        if close && self.mood == Mood::Stroll {
            self.next();
        }
        let went = self.feet.go(w, t, d.normalize_or(self.feet.face), if close { 0.0 } else { pace.min(d.length() * 6.0) }, 0.16, dt);
        // Steht etwas im Weg, sucht sie sich ein anderes Ziel
        if !went && pace > 0.0 && !close && self.feet.speed < 0.02 {
            self.t = self.t.min(0.8);
        }
        let ease = |a: &mut f32, b: bool, k: f32| *a += (b as u8 as f32 - *a) * (k * dt).min(1.0);
        ease(&mut self.sit, self.mood == Mood::Sit && d.length() < 0.15, 4.0);
        ease(&mut self.low, self.mood == Mood::Peck && (self.clock * 0.9 + unit(self.seed)).fract() > 0.35, 9.0);
        ease(&mut self.flap, matches!(self.mood, Mood::Angry | Mood::Flee), 8.0);
        for (k, c) in self.chicks.iter_mut().enumerate() {
            // Hinter der Henne her; ruht sie, verteilen sie sich um sie herum
            let a = k as f32 * 2.4 + (self.clock * 0.13 + unit(c.seed)).floor() * 1.7;
            let spot = if self.feet.speed > 0.15 { -self.feet.face * (0.40 + 0.20 * k as f32) + self.feet.face.perp() * if k % 2 == 0 { 0.09 } else { -0.09 } } else { Vec2::from_angle(a) * (0.50 + 0.25 * unit(c.seed >> 5)) };
            let d = flat(self.feet.pos) + spot - flat(c.feet.pos);
            if d.length() > 7.0 {
                // Den Anschluss verloren: Sie kommt es holen
                c.feet.pos = self.feet.pos;
            }
            c.feet.go(w, t, d.normalize_or(c.feet.face), if d.length() < 0.12 { 0.0 } else { (d.length() * 3.0).min(PACE.1 * 1.3) }, 0.07, dt);
        }
        self.cluck -= dt * if self.flap > 0.5 { 6.0 } else { 1.0 };
        if self.cluck <= 0.0 {
            self.cluck = 7.0 + 9.0 * unit(hash(self.n, self.clock as i32, self.seed));
            news = news.or((to.length() < 16.0).then_some(News::Cluck));
        }
        news
    }

    fn parts(&self, out: &mut Vec<(Item, Mat4)>) {
        let brown = self.seed.is_multiple_of(2);
        let pick = |a: Item, b: Item| if brown { b } else { a };
        let stride = (self.feet.speed / 1.5).min(1.0);
        let (s, peck) = (self.feet.walk.sin(), self.low * (0.85 + 0.15 * (self.clock * 16.0).sin()));
        let hop = self.flap * 0.10 * (self.clock * 11.0).sin().abs();
        let at = self.feet.pos + Vec3::Y * hop;
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(SIZE), Quat::from_rotation_y(yaw_of(self.feet.face)), at);
        let hip = Vec3::Y * (0.17 - 0.09 * self.sit);
        let body = base * Mat4::from_translation(hip) * Mat4::from_rotation_x(0.42 * peck) * Mat4::from_rotation_z(0.06 * s * stride);
        out.push((pick(Item::Hen, Item::HenBrown), body));
        let nod = vec3(0.0, 0.16, 0.12 + 0.025 * (self.feet.walk * 2.0).sin() * stride);
        out.push((pick(Item::HenHead, Item::HenHeadBrown), body * Mat4::from_translation(nod) * Mat4::from_rotation_x(1.45 * peck)));
        for side in [1.0, -1.0] {
            let lift = self.flap * (0.9 + 0.7 * (self.clock * 38.0).sin());
            out.push((pick(Item::HenWing, Item::HenWingBrown), body * Mat4::from_translation(vec3(0.115 * side, 0.15, 0.05)) * Mat4::from_rotation_z(lift * side) * Mat4::from_scale(vec3(side, 1.0, 1.0))));
            if self.sit < 0.6 {
                out.push((Item::HenLeg, base * Mat4::from_translation(vec3(0.055 * side, 0.17, 0.0)) * Mat4::from_rotation_x(0.75 * s * side * stride)));
            }
        }
        for c in &self.chicks {
            let pick = if c.feet.speed < 0.1 && (self.clock * 0.7 + unit(c.seed)).fract() > 0.5 { 0.55 + 0.25 * (self.clock * 15.0).sin() } else { 0.0 };
            let up = 0.02 * (c.feet.walk * 1.6).sin().abs() * (c.feet.speed / 0.8).min(1.0);
            out.push((Item::Chick, Mat4::from_scale_rotation_translation(Vec3::splat(SIZE), Quat::from_rotation_y(yaw_of(c.feet.face)) * Quat::from_rotation_x(pick), c.feet.pos + Vec3::Y * up)));
        }
    }
}

/// Plätze der Nester einer kleinen Schar um `at`, dazu ob die Henne Küken führt.
pub fn flock(w: &World, at: Vec3, seed: u32, sure: bool) -> Vec<(Vec3, u32, bool)> {
    let n = if sure { 3 } else { 1 + seed % 3 };
    let turn = unit(seed >> 8) * TAU;
    (0..n).map(|k| {
        let q = flat(at) + if n == 1 { Vec2::ZERO } else { Vec2::from_angle(turn + k as f32 / n as f32 * TAU) * 1.5 };
        let s = hash(k as i32, 11, seed);
        (vec3(q.x, w.height(q.x, q.y), q.y), s, if sure { k == 1 } else { (s >> 6).is_multiple_of(3) })
    }).collect()
}

// ---------- Eier ----------

/// Nest in Griffweite, in dem noch etwas liegt.
fn reach(p: &Player, things: &Things) -> Option<usize> {
    let far = |h: &Hen| flat(h.nest - p.pos).length();
    things.hens.iter().enumerate().filter(|(_, h)| h.eggs > 0 && far(h) < 1.25 && (h.nest.y - p.pos.y).abs() < 0.8).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|q| q.0)
}

pub fn offers(s: &Sports, p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if s.eggs < CARRY && let Some(i) = reach(p, things) {
        out.insert(0, Offer::Fun(Fun::Steal(i)));
    }
}

pub fn gesture(fun: Fun, t: f32) -> Gesture {
    match fun {
        Fun::Lob => Gesture::Lob(t / LOB.0),
        _ => Gesture::Work(t / STEAL.0),
    }
}

impl Sports {
    /// Ei aus dem Nest nehmen, Ei werfen.
    pub fn egging(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let next = t + DT;
        let past = |at: f32| t < at && next >= at;
        if let Fun::Steal(i) = fun {
            let h = things.hens.get_mut(i)?;
            p.face = flat(h.nest - p.pos).normalize_or(p.face);
            if past(STEAL.1) && h.eggs > 0 {
                h.eggs -= 1;
                self.eggs += 1;
                self.stolen += 1;
                self.points += 2;
                self.tool = Tool::Egg;
                self.noises.push(Noise::Rustle);
                let seen = flat(h.feet.pos - h.nest).length() < 9.0;
                if seen {
                    (h.mood, h.t) = (Mood::Angry, 7.0);
                    self.noises.push(Noise::Cluck);
                }
                self.message = Some((if seen { "EI GESTOHLEN! DIE HENNE HAT ES GESEHEN! +2" } else { "EI GESTOHLEN! +2" }.to_string(), 2.4));
            }
            return (next < STEAL.0).then_some(fun);
        }
        if past(LOB.1) && self.eggs > 0 {
            self.eggs -= 1;
            let d = p.face;
            if things.pellets.len() < 60 {
                // Farbe 1 ist dottergelb
                things.pellets.push(Pellet { pos: p.pos + vec3(d.x * 0.45, 1.5, d.y * 0.45), vel: vec3(d.x * 15.0, 3.6, d.y * 15.0), color: 1, life: 6.0, fill: Fill::Egg, size: 1.0 });
            }
        }
        (next < LOB.0).then_some(fun)
    }
}

pub fn update(g: &mut Game) {
    let mut hens = std::mem::take(&mut g.things.hens);
    let p = &g.player;
    for h in hens.iter_mut().filter(|h| h.feet.pos.distance(p.pos) < 60.0) {
        match h.step(&g.world, &g.things, p, DT) {
            Some(News::Cluck) => g.sports.noises.push(Noise::Cluck),
            Some(News::Pecked) => {
                g.sports.noises.push(Noise::Cluck);
                g.sports.message = Some(("AUTSCH! DIE HENNE HAT DICH GEZWICKT.".to_string(), 2.2));
            }
            None => {}
        }
    }
    g.things.hens = hens;
    if (g.time * 2.5) as i32 != ((g.time - DT) * 2.5) as i32 {
        let steam: Vec<Vec3> = g.things.camps.iter().filter(|c| c.pot.is_some() && c.burn > 0.0 && c.pos.distance(g.player.pos) < 30.0).map(|c| c.pos).collect();
        for at in steam {
            g.burst(1, at + Vec3::Y * 0.72, 0.25, 0.7, Bits::Smoke);
        }
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for h in g.things.hens.iter().filter(|h| h.nest.distance(g.player.pos) < 70.0) {
        h.parts(out);
        let n = g.world.normal(h.nest.x, h.nest.z);
        let nest = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(unit(h.seed) * TAU), h.nest);
        out.push((Item::Nest, nest));
        for k in 0..h.eggs {
            let q = Vec2::from_angle(k as f32 * 2.09) * if h.eggs == 1 { 0.0 } else { 0.08 };
            out.push((Item::Egg, nest * Mat4::from_translation(vec3(q.x, 0.075, q.y)) * Mat4::from_rotation_y(k as f32 * 1.9) * Mat4::from_rotation_x(1.2)));
        }
    }
    for q in g.things.pellets.iter().filter(|q| q.fill == Fill::Egg) {
        out.push((Item::Egg, Mat4::from_rotation_translation(Quat::from_rotation_x(q.life * 14.0), q.pos)));
    }
    for c in &g.things.camps {
        if let Some((n, _)) = c.pot {
            let at = Mat4::from_translation(c.pos);
            out.push((Item::Kettle, at));
            for k in 0..n {
                let q = Vec2::from_angle(k as f32 * 2.09 + 0.15 * (g.time * 1.7).sin()) * 0.085;
                let bob = if c.burn > 0.0 { 0.008 * (g.time * 9.0 + k as f32 * 2.0).sin() } else { 0.0 };
                out.push((Item::Egg, at * Mat4::from_translation(vec3(q.x, 0.63 + bob, q.y)) * Mat4::from_rotation_x(1.1)));
            }
        }
    }
}

// ---------- Körper ----------

/// Kurzform für glatte Ballen.
fn ball(m: &mut Model, at: Vec3, r: Vec3, c: Vec3) {
    m.blob(at, r, 0.0, 2, false, c, 0.3, 21);
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (white, brown) = (vec3(0.95, 0.93, 0.88), vec3(0.66, 0.36, 0.17));
    let (red, horn, black) = (vec3(0.86, 0.14, 0.12), vec3(0.96, 0.66, 0.18), vec3(0.06, 0.05, 0.06));
    let coat = if matches!(i, Item::HenBrown | Item::HenHeadBrown | Item::HenWingBrown) { brown } else { white };
    match i {
        Item::Hen | Item::HenBrown => {
            // Ursprung an der Hüfte, Blick nach +Z
            ball(&mut m, vec3(0.0, 0.085, 0.0), vec3(0.125, 0.115, 0.165), coat);
            ball(&mut m, vec3(0.0, 0.115, 0.09), vec3(0.100, 0.110, 0.095), coat);
            ball(&mut m, vec3(0.0, 0.010, 0.0), vec3(0.085, 0.060, 0.110), coat * 0.9);
            // Schwanzfedern als Fächer
            let tail = if i == Item::Hen { coat * 0.90 } else { vec3(0.16, 0.13, 0.14) };
            for k in -2..=2 {
                let x = k as f32;
                m.rod(vec3(0.016 * x, 0.11, -0.12), vec3(0.034 * x, 0.285 - 0.022 * x.abs(), -0.225), 0.034, 0.022, 6, tail, 0.3);
            }
        }
        Item::HenHead | Item::HenHeadBrown => {
            // Ursprung am Halsansatz
            m.rod(vec3(0.0, -0.05, -0.02), vec3(0.0, 0.12, 0.045), 0.078, 0.046, 9, coat, 0.3);
            ball(&mut m, vec3(0.0, 0.140, 0.055), vec3(0.052, 0.052, 0.058), coat);
            m.rod(vec3(0.0, 0.132, 0.100), vec3(0.0, 0.120, 0.160), 0.022, 0.003, 6, horn, 0.0);
            for (z, r) in [(0.085, 0.020), (0.055, 0.026), (0.022, 0.021)] {
                ball(&mut m, vec3(0.0, 0.195, z), vec3(0.011, r, r * 0.85), red);
            }
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.014 * s, 0.083, 0.108), vec3(0.012, 0.026, 0.012), red);
                ball(&mut m, vec3(0.045 * s, 0.150, 0.080), vec3(0.010, 0.012, 0.012), black);
            }
        }
        Item::HenWing | Item::HenWingBrown => {
            // Ursprung an der Schulter, liegt am Leib an
            ball(&mut m, vec3(0.012, -0.045, -0.05), vec3(0.022, 0.062, 0.105), coat * 0.92);
            for k in 0..3 {
                let y = -0.035 - 0.028 * k as f32;
                m.rod(vec3(0.014, y, -0.10), vec3(0.010, y - 0.012, -0.185 + 0.018 * k as f32), 0.019, 0.010, 5, coat * 0.80, 0.2);
            }
        }
        Item::HenLeg => {
            m.rod(vec3(0.0, 0.03, 0.0), vec3(0.0, -0.06, 0.005), 0.036, 0.016, 7, vec3(0.80, 0.66, 0.50), 0.2);
            m.rod(vec3(0.0, -0.05, 0.005), vec3(0.0, -0.158, 0.0), 0.011, 0.010, 5, horn, 0.0);
            for a in [-0.5f32, 0.0, 0.5, std::f32::consts::PI] {
                let l = if a > 3.0 { 0.032 } else { 0.062 };
                m.rod(vec3(0.0, -0.158, 0.0), vec3(a.sin() * l, -0.164, a.cos() * l), 0.010, 0.005, 5, horn, 0.0);
            }
        }
        Item::Chick => {
            let down = vec3(0.99, 0.85, 0.28);
            ball(&mut m, vec3(0.0, 0.075, 0.0), vec3(0.046, 0.044, 0.056), down);
            ball(&mut m, vec3(0.0, 0.128, 0.032), vec3(0.034, 0.034, 0.034), down);
            m.rod(vec3(0.0, 0.124, 0.060), vec3(0.0, 0.119, 0.086), 0.011, 0.002, 5, horn * 0.92, 0.0);
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.027 * s, 0.135, 0.050), vec3(0.007, 0.008, 0.008), black);
                ball(&mut m, vec3(0.044 * s, 0.078, -0.010), vec3(0.010, 0.022, 0.034), down * 0.92);
                m.rod(vec3(0.018 * s, 0.045, 0.0), vec3(0.020 * s, 0.004, 0.004), 0.006, 0.005, 5, horn * 0.9, 0.0);
                m.rod(vec3(0.020 * s, 0.004, -0.004), vec3(0.022 * s, 0.003, 0.028), 0.007, 0.004, 5, horn * 0.9, 0.0);
            }
        }
        Item::Nest => {
            let straw = |k: i32| vec3(0.84, 0.68, 0.34) * (0.78 + 0.26 * unit(hash(k, 5, 3)));
            m.blob(vec3(0.0, 0.0, 0.0), vec3(0.25, 0.045, 0.25), 0.0, 2, false, straw(1) * 0.75, 0.5, 4);
            let at = |a: f32, r: f32, y: f32| vec3(a.cos() * r, y, a.sin() * r);
            for k in 0..46 {
                // Halme ringsum, leicht schief übereinander
                let (a, h) = (k as f32 * 0.83, hash(k, 2, 9));
                let (r, y) = (0.23 + 0.07 * unit(h), 0.03 + 0.085 * unit(h >> 8));
                m.rod(at(a, r, y), at(a + 0.75, r + 0.05 * (unit(h >> 14) - 0.4), y + 0.035 * (unit(h >> 18) - 0.3)), 0.022, 0.013, 5, straw(k), 0.2);
            }
        }
        Item::Kettle => {
            // Dreibein, Kette und Kessel über der Glut; Ursprung am Boden
            let (iron, steel) = (vec3(0.20, 0.20, 0.23), vec3(0.42, 0.42, 0.46));
            let top = vec3(0.0, 1.12, 0.0);
            for k in 0..3 {
                let d = Vec2::from_angle(k as f32 * TAU / 3.0 + 0.5);
                m.rod(vec3(d.x * 0.74, -0.04, d.y * 0.74), top - vec3(d.x, 0.0, d.y) * 0.05 + Vec3::Y * 0.08, 0.024, 0.020, 6, vec3(0.48, 0.32, 0.18), 1.0);
            }
            m.rod(top, vec3(0.0, 0.90, 0.0), 0.010, 0.010, 5, steel, 0.0);
            let ribs = [(0.38, 0.06), (0.40, 0.15), (0.48, 0.21), (0.58, 0.215), (0.655, 0.19), (0.67, 0.21), (0.685, 0.205), (0.67, 0.18), (0.62, 0.18)].map(|(y, r)| (vec3(0.0, y, 0.0), r, r, r));
            m.loft(&ribs, 2, 16, &|_| iron, 0.1);
            m.rod(vec3(0.0, 0.60, 0.0), vec3(0.0, 0.625, 0.0), 0.19, 0.19, 16, vec3(0.50, 0.74, 0.84), 0.0);
            // Henkel
            let arc = |k: i32| { let a = k as f32 / 8.0 * TAU / 2.0; vec3(a.cos() * 0.205, 0.67 + a.sin() * 0.23, 0.0) };
            for k in 0..8 {
                m.rod(arc(k), arc(k + 1), 0.010, 0.010, 5, steel, 0.0);
            }
        }
        _ => {
            // Ei, steht auf der dicken Seite
            let ribs = [(-0.046, 0.004), (-0.040, 0.020), (-0.018, 0.037), (0.006, 0.038), (0.030, 0.028), (0.048, 0.012), (0.053, 0.002)].map(|(y, r)| (vec3(0.0, y * 1.25, 0.0), r * 1.25, r * 1.25, r * 1.25));
            m.loft(&ribs, 2, 14, &|_| vec3(0.97, 0.90, 0.80), 0.0);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fishing::{Camp, Job, Rack};
    use crate::player::{Input, State};

    fn hold(g: &mut Game, steps: i32, act: bool) {
        (0..steps).for_each(|_| g.step_world(&Input { act, ..Default::default() }));
    }

    fn put(g: &mut Game, at: Vec3, face: Vec2) {
        g.player.pos = vec3(at.x, g.world.height(at.x, at.z), at.z);
        (g.player.vel, g.player.face) = (Vec3::ZERO, face);
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        hold(g, 5, false);
    }

    /// In jeder Welt lebt nahe dem Start eine Schar mit Nestern, Eiern und Küken. Sie bleibt am Boden und beim Nest.
    #[test]
    fn hens_live_near_the_start() {
        for seed in 0..10 {
            let mut g = Game::new(seed);
            let at = g.things.hens.first().unwrap_or_else(|| panic!("Welt {seed}: keine Hühner")).nest;
            assert!(flat(at).length() < 64.0);
            put(&mut g, at + vec3(3.5, 0.0, 0.0), -Vec2::X);
            let n = g.things.hens.iter().filter(|h| h.nest.distance(at) < 4.0).count();
            assert!(n == 3 && g.things.hens.iter().take(3).any(|h| h.mother()) && g.things.hens.iter().take(3).all(|h| h.eggs > 0));
            let (mut roamed, mut sat) = (0.0f32, false);
            for i in 0..120 * 50 {
                // Zwischendurch aufscheuchen
                if i % 1900 == 1000 {
                    let p = g.player.pos;
                    g.things.hens.iter_mut().for_each(|h| h.flee(p));
                }
                g.step_world(&Input::default());
                for h in g.things.hens.iter().take(3) {
                    sat |= h.sit > 0.9;
                    roamed = roamed.max(h.feet.pos.distance(h.nest));
                    for f in h.chicks.iter().map(|c| &c.feet).chain([&h.feet]) {
                        let y = g.world.height(f.pos.x, f.pos.z);
                        assert!((f.pos.y - y).abs() < 0.01 && y > WATER && f.face.is_finite(), "Welt {seed}: schwebt bei {}", f.pos);
                    }
                    assert!(h.chicks.iter().all(|c| c.feet.pos.distance(h.feet.pos) < 7.5));
                }
            }
            assert!(sat && roamed > 0.8 && roamed < LEASH + 6.0, "Welt {seed}: sitzt {sat}, läuft {roamed} m");
        }
    }

    /// Stehlen, verfolgt werden, werfen; das Nest füllt sich wieder.
    #[test]
    fn eggs_are_stolen_and_thrown() {
        for seed in 0..5 {
            let mut g = Game::new(seed);
            let nest = g.things.hens[0].nest;
            let others: Vec<Vec3> = g.things.hens[1..3].iter().map(|h| h.nest).collect();
            let d = flat(nest * 2.0 - others[0] - others[1]).normalize();
            put(&mut g, nest + vec3(d.x, 0.0, d.y) * 0.8, -d);
            let n = g.things.hens[0].eggs;
            for k in 1..=n {
                assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Steal(0))), "Welt {seed}");
                hold(&mut g, 2, true);
                hold(&mut g, 130, false);
                assert_eq!((g.sports.eggs, g.sports.tool), (k, Tool::Egg));
            }
            assert_eq!(g.things.hens[0].eggs, 0);
            g.player.face = d;
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Use(Tool::Egg)));
            let marks = |g: &Game| g.things.paint.len() + g.things.balls.iter().map(|b| b.paint.len()).sum::<usize>() + g.things.crates.iter().map(|b| b.paint.len()).sum::<usize>();
            let before = marks(&g);
            for k in 1..=n {
                hold(&mut g, 2, true);
                hold(&mut g, 200, false);
                assert_eq!(g.sports.eggs, n - k);
            }
            assert!(g.sports.tool == Tool::Hands && marks(&g) > before, "Welt {seed}: kein Klecks");
            hold(&mut g, (LAY * 120.0) as i32, false);
            assert!(g.things.hens[0].eggs > 0);
        }
    }

    /// Die bestohlene Henne rennt hinterher und zwickt einmal.
    #[test]
    fn robbed_hens_chase_the_thief() {
        let mut g = Game::new(3);
        let nest = g.things.hens[0].nest;
        put(&mut g, nest + vec3(0.9, 0.0, 0.0), -Vec2::X);
        hold(&mut g, 2, true);
        hold(&mut g, 70, false);
        assert_eq!(g.things.hens[0].mood, Mood::Angry);
        let ouch = (0..120 * 7).any(|_| { hold(&mut g, 1, false); g.sports.message.as_ref().is_some_and(|m| m.0.starts_with("AUTSCH")) });
        assert!(ouch && g.things.hens[0].mood != Mood::Angry);
    }

    /// Kochen braucht Feuer und Zeit; mit Salz gibt es mehr Punkte, und es wird verbraucht.
    #[test]
    fn eggs_are_boiled_and_salted() {
        let mut g = Game::new(1);
        g.things.crates.clear();
        g.things.balls.clear();
        let at = vec3(0.0, g.world.height(0.0, -1.3), -1.3);
        put(&mut g, Vec3::ZERO, -Vec2::Y);
        g.things.camps.push(Camp { pos: at, stones: 8, wood: true, burn: 0.0, fish: None, rack: Rack::Grate, pot: None });
        (g.sports.eggs, g.sports.salt, g.sports.tool) = (4, 1, Tool::Egg);
        let offer = |g: &Game| g.sports.offer(&g.player, &g.things, &g.world);
        assert_eq!(offer(&g), Some(Offer::Use(Tool::Egg)), "ohne Feuer wird nicht gekocht");
        g.things.camps[0].burn = 100.0;
        // Mit Eiern in der Hand geht Kochen vor Grillen
        (g.sports.fish, g.sports.grate) = (1, true);
        assert_eq!(offer(&g), Some(Offer::Camp(Job::Boil, 0)));
        hold(&mut g, 2, true);
        hold(&mut g, 200, false);
        assert!(g.sports.eggs == 1 && g.things.camps[0].pot.is_some_and(|q| q.0 == KETTLE));
        g.sports.tool = Tool::Hands;
        assert!(!matches!(offer(&g), Some(Offer::Camp(..))), "noch nicht gar");
        hold(&mut g, (BOIL * 120.0) as i32, false);
        for (k, gain) in [(1, 25), (2, 10), (3, 10)] {
            assert_eq!(offer(&g), Some(Offer::Camp(Job::Peel, 0)));
            let before = g.sports.points;
            hold(&mut g, 2, true);
            hold(&mut g, 400, false);
            assert_eq!((g.sports.points - before, g.sports.salt, g.sports.boiled), (gain, 0, k));
        }
        assert!(g.things.camps[0].pot.is_none());
        assert_eq!(offer(&g), Some(Offer::Camp(Job::Grill, 0)));
    }

    /// Auch in engen und hügeligen Welten fehlen weder die Hühner am Start noch der Gullydeckel.
    #[test]
    fn no_world_is_without_hens() {
        std::thread::scope(|sc| (0..4).for_each(|t| { sc.spawn(move || {
            // Darunter Welten, in denen es früher keine Hühner gab
            let known = [3299546734, 1693784917, 423937893, 1291296495, 2560024371, 2827984575, 3101069812, 1450863400, 1600959423, 1085995056, 4204332748, 228496994];
            for seed in known.into_iter().chain((0..36).map(|k| hash(k, 5, 77))).skip(t).step_by(4) {
                let g = Game::new(seed);
                let near = g.things.hens.iter().filter(|h| flat(h.nest).length() < 64.0 && h.eggs > 0 && h.nest.y > WATER + 0.4).count();
                assert!(near >= 3, "Welt {seed}: {near} Nester am Start");
                assert!(g.things.hatch.is_some(), "Welt {seed}: kein Gullydeckel");
            }
        }); }));
    }
}
