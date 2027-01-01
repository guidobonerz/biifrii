//! Bullenreiten: ein mechanischer Bulle auf einer Hüpfmatte. Gegensteuern und oben bleiben, so lange es geht.

use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{Spot, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Halbmesser und Höhe der Matte, Halbmesser des Zauns
const MAT: f32 = 4.4;
const SOFT: f32 = 0.28;
const FENCE: f32 = 6.0;
const POSTS: i32 = 14;
/// So weit ist der Boden ringsum eben, so weit läuft er aus.
pub const EVEN: f32 = 7.5;
pub const BLEND: f32 = 12.0;
/// Drehpunkt des Bullen über dem Boden, Sitz darüber
const PIVOT: f32 = 1.15;
const SEAT: f32 = 0.17;
/// So viel Kraft hat der Reiter; so viele Sekunden kann er sich festklammern.
const PULL: f32 = 7.5;
pub const GRIP: f32 = 1.6;
/// Wer wie im echten Rodeo so lange oben bleibt, bekommt Punkte dazu.
const EIGHT: f32 = 8.0;
const BONUS: u32 = 20;

/// Lage des Bullen: Drehung, Nicken, Rollen, Hub.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Lie {
    yaw: f32,
    pitch: f32,
    roll: f32,
    up: f32,
}

pub struct Rodeo {
    pub spot: Spot,
    lie: Lie,
}

/// Ein Ritt: Zeit, Übergewicht des Reiters (ab Länge 1 fällt er) und der laufende Ruck.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Buck {
    pub t: f32,
    pub off: Vec2,
    vel: Vec2,
    /// Verbleibende Kraft zum Festklammern
    pub grip: f32,
    /// Nummer des Rucks, vergangene Zeit und Dauer, Drehtempo
    n: i32,
    at: f32,
    long: f32,
    spin: f32,
    held: bool,
    pub quit: bool,
}

/// Wie wild der Bulle nach `t` Sekunden ist.
fn wild(t: f32) -> f32 {
    smooth(0.0, 1.5, t) * (1.0 + 0.055 * t)
}

impl Rodeo {
    pub fn new(spot: Spot) -> Self {
        Rodeo { spot, lie: Lie { yaw: yaw_of(spot.dir), pitch: 0.0, roll: 0.0, up: 0.0 } }
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_y(self.lie.yaw) * Quat::from_rotation_x(self.lie.pitch) * Quat::from_rotation_z(self.lie.roll)
    }

    fn pivot(&self) -> Vec3 {
        self.spot.pos + Vec3::Y * (PIVOT + self.lie.up)
    }

    /// Die Matte trägt.
    pub fn top(&self, p: Vec3) -> Option<f32> {
        (flat(self.spot.pos).distance(flat(p)) < MAT).then_some(self.spot.pos.y + SOFT)
    }

    /// Zaun mit zwei Durchgängen und der Bulle in der Mitte.
    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let y = self.spot.pos.y;
        let fence = (0..POSTS).filter(|k| !gap(*k)).map(move |k| {
            let (a, b) = (post(k), post(k + 1));
            let (a, b) = (self.spot.place(a.x, a.y), self.spot.place(b.x, b.y));
            Solid { mid: (a + b) / 2.0, axis: (b - a).normalize(), half: vec2(a.distance(b) / 2.0, 0.08), low: y - 0.5, top: y + 1.15, metal: false, roof: false }
        });
        let d = vec2(self.lie.yaw.sin(), self.lie.yaw.cos());
        fence.chain([Solid { mid: flat(self.spot.pos), axis: vec2(d.y, -d.x), half: vec2(0.36, 0.95), low: y, top: y + PIVOT + 0.45, metal: false, roof: false }])
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        vec![(arena(), self.spot.frame(), 8.0)]
    }
}

/// Zaunpfosten `k`; unter dem Schild hinter dem Bullen geht es hinein, gegenüber hinaus.
fn post(k: i32) -> Vec2 {
    Vec2::from_angle((k as f32 + 0.5) / POSTS as f32 * TAU - PI / 2.0) * FENCE
}

fn gap(k: i32) -> bool {
    k == POSTS - 1 || k == POSTS / 2 - 1
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if p.state == State::Ground && things.rodeo.as_ref().is_some_and(|r| r.spot.pos.distance(p.pos) < 2.3) {
        out.insert(0, Offer::Fun(Fun::Bull));
    }
}

impl Sports {
    pub fn saddle(&mut self, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let r = things.rodeo.as_ref()?;
        p.enter(State::Tour);
        (p.vel, p.roll) = (Vec3::ZERO, 0.0);
        p.face = vec2(r.lie.yaw.sin(), r.lie.yaw.cos());
        p.tour = Some(Tour::Bull(Buck { t: 0.0, off: Vec2::ZERO, vel: Vec2::ZERO, grip: GRIP, n: 0, at: 0.0, long: 1.6, spin: 0.0, held: true, quit: false }));
        self.tossed += 1;
        self.noises.push(Noise::Moo);
        self.message = Some(("HALT DICH FEST!".to_string(), 1.6));
        None
    }
}

/// Ein Zeitschritt auf dem Bullen.
pub fn run(g: &mut Game, mut q: Buck) {
    let seed = g.world.seed ^ g.sports.tossed.wrapping_mul(977);
    let Some(r) = &mut g.things.rodeo else { return g.player.enter(State::Air) };
    let before = q.t;
    q.t += DT;
    q.at += DT;
    if q.at > q.long {
        q.n += 1;
        q.at = 0.0;
        // Die Rucke folgen immer schneller aufeinander
        q.long = (1.25 - 0.008 * q.t).max(0.65) * (0.75 + 0.5 * unit(hash(q.n, 2, seed)));
        g.sports.noises.push(if hash(q.n, 9, seed) % 4 == 0 { Noise::Moo } else { Noise::Rustle });
    }
    let force = wild(q.t);
    let calm = force.min(2.2) / 2.2;
    let h = hash(q.n, 1, seed);
    let side = if h & 16 == 0 { 1.0 } else { -1.0 };
    let k = q.at / q.long;
    let ahead = vec2(r.lie.yaw.sin(), r.lie.yaw.cos());
    let across = vec2(ahead.y, -ahead.x);
    let wave = (k * TAU).sin();
    // Bocken, kreiseln oder zur Seite ausbrechen; der Reiter bekommt den Ruck in die Gegenrichtung ab
    let (spin, pitch, roll, push) = match h % 5 {
        0 | 1 => (0.3 * side, 0.50 * wave, 0.0, ahead * wave * 2.4),
        2 | 3 => (2.4 * side, 0.10 * wave, 0.14 * side, across * -side * 1.5),
        _ => (0.9 * side * wave, 0.14 * wave, 0.34 * side * (k * PI).sin(), across * side * (k * PI).sin() * 2.1),
    };
    let soft = (7.0 * DT).min(1.0);
    q.spin += (spin * (0.5 + 0.6 * calm) * force.min(1.0) - q.spin) * soft;
    r.lie.yaw = (r.lie.yaw + q.spin * DT).rem_euclid(TAU);
    r.lie.pitch += (pitch * (0.45 + 0.55 * calm) * force.min(1.0) - r.lie.pitch) * soft;
    r.lie.roll += (roll * (0.45 + 0.55 * calm) * force.min(1.0) - r.lie.roll) * soft;
    r.lie.up += (0.13 * (q.t * 6.5).sin() * calm - r.lie.up) * soft;
    // Festklammern dämpft den Ruck, kostet aber Kraft
    let cling = g.player.held && !q.held && q.grip > 0.0;
    q.held &= g.player.held;
    q.grip = if cling { q.grip - DT } else { (q.grip + 0.16 * DT).min(GRIP) };
    if q.grip <= 0.0 {
        q.held = true;
    }
    let want = g.player.helm.clamp_length_max(1.0);
    let jolt = push * force * if cling { 0.25 } else { 1.0 };
    q.vel += (jolt + q.off * 3.2 + want * PULL - q.vel * if cling { 5.0 } else { 2.2 }) * DT;
    q.off += q.vel * DT;
    let (turn, seat) = (r.turn(), r.pivot());
    let spot = r.spot;
    let p = &mut g.player;
    p.face = ahead;
    // Der Reiter kippt mit seinem Übergewicht
    let lean = Quat::from_scaled_axis(vec3(q.off.y, 0.0, -q.off.x) * 0.75);
    p.tilt = lean * turn * Quat::from_rotation_y(yaw_of(ahead)).inverse();
    p.pos = seat + turn * Vec3::Y * SEAT;
    p.vel = Vec3::ZERO;
    p.steer = want.x;
    p.wobble = wave * calm;
    let secs = q.t as i32;
    if secs != before as i32 {
        g.sports.points += 1;
        if secs == EIGHT as i32 {
            g.sports.points += BONUS;
            g.sports.noises.push(Noise::Found);
            g.sports.message = Some((format!("ACHT SEKUNDEN! +{BONUS}"), 1.8));
            g.burst(30, p_above(seat), 3.5, 4.0, Bits::Party);
        } else if secs % 15 == 0 {
            g.sports.message = Some((format!("SCHON {secs} SEKUNDEN!"), 1.4));
        }
    }
    let fell = q.off.length() >= 1.0;
    if !fell && !q.quit {
        g.player.tour = Some(Tour::Bull(q));
        return;
    }
    // Abgeworfen: im Bogen auf die Matte
    let way = if fell { q.off.normalize() } else { -flat(vec3(ahead.y, 0.0, -ahead.x)) };
    let p = &mut g.player;
    p.enter(State::Air);
    (p.tour, p.tilt) = (None, Quat::IDENTITY);
    p.pos = vec3(spot.pos.x, seat.y + 0.65, spot.pos.z) + vec3(way.x, 0.0, way.y) * 0.5;
    p.vel = vec3(way.x * 3.4, if fell { 5.2 } else { 3.0 }, way.y * 3.4);
    p.face = way;
    let record = q.t > g.sports.bull_best && g.sports.bull_best > 0.0;
    g.sports.bull_best = g.sports.bull_best.max(q.t);
    g.sports.verdict = Some((if record { format!("NEUER REKORD: {secs} SEKUNDEN!") } else { format!("{secs} SEKUNDEN OBEN GEBLIEBEN!") }, 3.4));
    if fell {
        g.sports.message = Some(("ABGEWORFEN!".to_string(), 1.3));
        g.sports.noises.push(Noise::Moo);
    }
}

fn p_above(at: Vec3) -> Vec3 {
    at + Vec3::Y * 1.8
}

/// Ohne Reiter pendelt der Bulle aus.
pub fn update(g: &mut Game) {
    if matches!(g.player.tour, Some(Tour::Bull(_))) {
        return;
    }
    if let Some(r) = &mut g.things.rodeo {
        let k = (2.5 * DT).min(1.0);
        r.lie.pitch += (0.02 * (g.time * 1.3).sin() - r.lie.pitch) * k;
        r.lie.roll -= r.lie.roll * k;
        r.lie.up -= r.lie.up * k;
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(r) = g.things.rodeo.as_ref().filter(|r| r.spot.pos.distance(g.cam.eye) < 110.0) else { return };
    out.push((Item::Bull, Mat4::from_rotation_translation(r.turn(), r.pivot())));
}

/// Bulle ohne Beine, Ursprung im Drehpunkt unter dem Bauch.
pub fn bull_model() -> Model {
    let mut m = Model::default();
    let hide = |p: Vec3| vec3(0.36, 0.20, 0.13) * (0.90 + 0.12 * ((p.z * 9.0).sin() * (p.y * 11.0 + p.x * 7.0).cos())) * if p.y < 0.0 { 0.78 } else { 1.0 };
    m.loft(&[
        (vec3(0.0, 0.20, -0.98), 0.06, 0.07, 0.08),
        (vec3(0.0, 0.17, -0.92), 0.22, 0.22, 0.22),
        (vec3(0.0, 0.14, -0.70), 0.34, 0.33, 0.33),
        (vec3(0.0, 0.10, -0.30), 0.35, 0.34, 0.36),
        (vec3(0.0, 0.11, 0.10), 0.37, 0.36, 0.38),
        (vec3(0.0, 0.17, 0.48), 0.37, 0.43, 0.40),
        (vec3(0.0, 0.21, 0.74), 0.29, 0.37, 0.35),
        (vec3(0.0, 0.24, 0.96), 0.20, 0.25, 0.25),
        (vec3(0.0, 0.25, 1.06), 0.15, 0.17, 0.17),
    ], 4, 24, &hide, 0.15);
    // Kopf gesenkt, breite Stirn, helles Maul
    let face = |p: Vec3| if p.z > 1.50 { vec3(0.78, 0.60, 0.50) } else { hide(p) };
    m.loft(&[
        (vec3(0.0, 0.34, 0.98), 0.10, 0.11, 0.12),
        (vec3(0.0, 0.33, 1.06), 0.20, 0.17, 0.18),
        (vec3(0.0, 0.27, 1.20), 0.20, 0.17, 0.18),
        (vec3(0.0, 0.17, 1.38), 0.145, 0.13, 0.14),
        (vec3(0.0, 0.10, 1.52), 0.15, 0.11, 0.115),
        (vec3(0.0, 0.07, 1.60), 0.12, 0.08, 0.085),
        (vec3(0.0, 0.06, 1.63), 0.05, 0.03, 0.035),
    ], 4, 20, &face, 0.1);
    let black = vec3(0.07, 0.05, 0.06);
    for s in [-1.0, 1.0] {
        let x = |v: Vec3| vec3(v.x * s, v.y, v.z);
        m.blob(x(vec3(0.155, 0.36, 1.25)), vec3(0.045, 0.045, 0.05), 0.0, 2, false, vec3(0.98, 0.96, 0.90), 0.0, 3);
        m.blob(x(vec3(0.180, 0.355, 1.275)), vec3(0.027, 0.032, 0.030), 0.0, 1, false, black, 0.0, 4);
        // Zornige Braue
        m.rod(x(vec3(0.11, 0.39, 1.33)), x(vec3(0.20, 0.44, 1.20)), 0.030, 0.034, 6, vec3(0.20, 0.11, 0.08), 0.0);
        m.blob(x(vec3(0.06, 0.10, 1.625)), vec3(0.026, 0.020, 0.018), 0.0, 1, false, black, 0.0, 5);
        m.blob(x(vec3(0.30, 0.34, 1.03)), vec3(0.13, 0.045, 0.07), 0.0, 2, false, vec3(0.30, 0.16, 0.11), 0.1, 6);
        // Weit ausladendes Horn, vorn dunkel
        let horn = [vec3(0.13, 0.45, 1.06), vec3(0.30, 0.50, 1.07), vec3(0.43, 0.58, 1.12), vec3(0.48, 0.72, 1.20)];
        for (k, w) in horn.windows(2).enumerate() {
            m.rod(x(w[0]), x(w[1]), 0.062 - 0.016 * k as f32, 0.046 - 0.019 * k as f32, 10, vec3(0.95, 0.90, 0.76).lerp(vec3(0.30, 0.25, 0.22), k as f32 * 0.45), 0.0);
        }
    }
    // Nasenring
    for k in 0..12 {
        let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 12.0 * TAU) * 0.062; vec3(a.x, 0.015 + a.y, 1.64) };
        m.rod(p(k), p(k + 1), 0.011, 0.011, 5, vec3(1.0, 0.80, 0.26), 0.0);
    }
    // Sattel mit Decke und Griff
    m.loft(&[
        (vec3(0.0, 0.14, -0.34), 0.385, 0.355, 0.10),
        (vec3(0.0, 0.14, -0.30), 0.395, 0.375, 0.12),
        (vec3(0.0, 0.14, 0.16), 0.405, 0.390, 0.12),
        (vec3(0.0, 0.14, 0.20), 0.395, 0.370, 0.10),
    ], 2, 22, &|p| if p.z.abs() > 0.24 { vec3(0.96, 0.80, 0.34) } else { vec3(0.78, 0.16, 0.16) }, 0.0);
    m.rod(vec3(-0.13, 0.54, 0.20), vec3(0.13, 0.54, 0.20), 0.030, 0.030, 8, vec3(0.20, 0.12, 0.09), 0.0);
    for s in [-0.13, 0.13] {
        m.rod(vec3(s, 0.46, 0.20), vec3(s, 0.55, 0.20), 0.028, 0.028, 7, vec3(0.20, 0.12, 0.09), 0.0);
    }
    // Schwanz in der Luft
    let tail = [vec3(0.0, 0.34, -0.96), vec3(0.03, 0.44, -1.12), vec3(0.08, 0.40, -1.27), vec3(0.11, 0.24, -1.33)];
    for w in tail.windows(2) {
        m.rod(w[0], w[1], 0.032, 0.026, 7, vec3(0.34, 0.19, 0.12), 0.0);
    }
    m.blob(vec3(0.115, 0.15, -1.34), vec3(0.065, 0.12, 0.065), 0.2, 1, false, vec3(0.16, 0.09, 0.07), 0.3, 7);
    // Gelenk unter dem Bauch
    m.blob(vec3(0.0, -0.22, 0.0), vec3(0.26, 0.14, 0.34), 0.0, 2, false, vec3(0.30, 0.32, 0.36), 0.0, 8);
    m
}

/// Matte, Sockel, Zaun und Schild. Ursprung am Boden in der Mitte.
fn arena() -> Model {
    let mut m = Model::default();
    const N: i32 = 24;
    let (red, gold) = (vec3(0.88, 0.24, 0.20), vec3(0.98, 0.80, 0.30));
    for k in 0..N {
        let d = |k: i32| { let a = Vec2::from_angle(k as f32 / N as f32 * TAU); vec3(a.x, 0.0, a.y) };
        let c = if k / 2 % 2 == 0 { red } else { gold };
        let (a, b) = (d(k), d(k + 1));
        for (l, r) in [(0.0, MAT * 0.5), (MAT * 0.5, MAT - 0.1)] {
            let y = Vec3::Y * SOFT;
            m.plate([a * l + y, a * r + y, b * r + y, b * l + y], (a + b) * (l + r) / 4.0, if l > 0.0 { c } else { c * 0.86 });
        }
        // Aufgeblasener Rand
        m.rod(a * (MAT - 0.02) + Vec3::Y * 0.17, b * (MAT - 0.02) + Vec3::Y * 0.17, 0.21, 0.21, 9, if k % 2 == 0 { vec3(0.22, 0.46, 0.82) } else { vec3(0.96, 0.95, 0.90) }, 0.0);
    }
    // Sockel mit Faltenbalg
    let steel = vec3(0.34, 0.36, 0.42);
    m.rod(vec3(0.0, SOFT, 0.0), vec3(0.0, SOFT + 0.10, 0.0), 0.62, 0.56, 18, steel, 0.0);
    for k in 0..5 {
        let y = SOFT + 0.10 + k as f32 * 0.13;
        m.rod(vec3(0.0, y, 0.0), vec3(0.0, y + 0.065, 0.0), 0.24, 0.31, 14, steel * 0.72, 0.0);
        m.rod(vec3(0.0, y + 0.065, 0.0), vec3(0.0, y + 0.13, 0.0), 0.31, 0.24, 14, steel * 0.60, 0.0);
    }
    let wood = |k: i32| vec3(0.66, 0.46, 0.28) * (0.84 + 0.24 * unit(hash(k, 5, 88)));
    for k in 0..POSTS {
        let p = vec3(post(k).x, 0.0, post(k).y);
        let high = if k == 0 || k == POSTS - 1 { 2.9 } else { 1.25 };
        m.rod(p - Vec3::Y * 0.5, p + Vec3::Y * high, 0.09, 0.08, 8, wood(k) * 0.8, 1.5);
        m.blob(p + Vec3::Y * high, vec3(0.10, 0.05, 0.10), 0.0, 1, false, wood(k), 0.0, k);
        if !gap(k) {
            let q = vec3(post(k + 1).x, 0.0, post(k + 1).y);
            for (i, y) in [0.42, 0.78, 1.10].into_iter().enumerate() {
                let w = 0.04 * (unit(hash(k, i as i32, 89)) - 0.5);
                m.rod(p + Vec3::Y * (y + w), q + Vec3::Y * (y - w), 0.055, 0.055, 7, wood(k * 3 + i as i32), 1.5);
            }
        }
    }
    // Torschild mit Stierhörnern
    let (a, b) = (post(POSTS - 1), post(POSTS));
    let (a, b) = (vec3(a.x, 0.0, a.y), vec3(b.x, 0.0, b.y));
    let (mid, along) = ((a + b) / 2.0 + Vec3::Y * 2.62, (b - a).normalize());
    let out = along.cross(Vec3::Y) * if along.cross(Vec3::Y).dot(a) > 0.0 { 1.0 } else { -1.0 };
    m.block(mid, along * (a.distance(b) / 2.0 + 0.25), Vec3::Y * 0.26, out * 0.05, wood(7));
    m.blob(mid + out * 0.12 + Vec3::Y * 0.06, vec3(0.19, 0.24, 0.17), 0.0, 2, false, vec3(0.93, 0.90, 0.80), 0.0, 9);
    for s in [-1.0, 1.0] {
        let p = |x: f32, y: f32| mid + out * 0.14 + along * s * x + Vec3::Y * y;
        m.rod(p(0.12, 0.16), p(0.42, 0.20), 0.06, 0.05, 8, vec3(0.86, 0.78, 0.62), 0.0);
        m.rod(p(0.42, 0.20), p(0.64, 0.44), 0.05, 0.01, 8, vec3(0.36, 0.28, 0.24), 0.0);
        m.blob(p(0.08, 0.08) + out * 0.13, vec3(0.045, 0.06, 0.05), 0.0, 1, false, vec3(0.10, 0.08, 0.09), 0.0, 10);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Steigt auf und reitet; `steer` sieht das Übergewicht mit der Verzögerung eines Menschen.
    fn ride(g: &mut Game, most: f32, steer: impl Fn(Vec2, Vec2) -> Input) -> f32 {
        let at = g.things.rodeo.as_ref().unwrap().spot;
        let q = at.place(1.5, 0.0);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel) = (vec3(q.x, at.pos.y + SOFT, q.y), Vec3::ZERO);
        g.stream(usize::MAX);
        g.things.cows.clear();
        g.sports.act = crate::sports::Act::None;
        (0..30).for_each(|_| g.step_world(&Input::default()));
        assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Bull))), "{:?} {}", g.player.state, g.player.pos - at.pos);
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
        let mut seen = vec![(Vec2::ZERO, Vec2::ZERO); 22];
        let mut t = 0.0;
        while let Some(Tour::Bull(q)) = g.player.tour {
            t = q.t;
            if t > most {
                break;
            }
            seen.push((q.off, q.vel));
            let (off, vel) = seen[seen.len() - 22];
            g.step_world(&steer(off, vel));
            assert!(g.player.pos.is_finite() && g.player.pos.distance(at.pos) < 4.0);
        }
        t
    }

    #[test]
    fn bulls_throw_everyone_in_the_end() {
        let mut long = Vec::new();
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let at = g.things.rodeo.as_ref().unwrap_or_else(|| panic!("Welt {seed}: kein Bulle")).spot;
            let idle = ride(&mut g, 60.0, |_, _| Input::default());
            assert!((1.0..9.0).contains(&idle), "Welt {seed}: ohne Steuern {idle} s");
            (0..240).for_each(|_| g.step_world(&Input::default()));
            assert!(g.player.state == State::Ground && g.player.pos.distance(at.pos) < FENCE, "Welt {seed}: {:?} {}", g.player.state, g.player.pos - at.pos);
            let t = ride(&mut g, 200.0, |off, vel| {
                let hold = off.length() > 0.55;
                Input { dir: (-off * 2.2 - vel * 0.5).clamp_length_max(1.0), jump: hold, jump_held: hold, ..Default::default() }
            });
            println!("Welt {seed}: Bulle {:.0} m vom Start, ohne Steuern {idle:.1} s, mit {t:.1} s", flat(at.pos).length());
            long.push(t);
            assert!(g.sports.bull_best >= t.max(idle) - 0.1 && g.sports.tossed == 2);
        }
        long.sort_by(f32::total_cmp);
        assert!(long[2] > 10.0, "zu schwer: {long:?}");
        assert!(long[5] < 150.0, "zu leicht: {long:?}");
    }

    /// Aktion lässt los, der Zaun hält, durch die Lücken geht es hinein und hinaus.
    #[test]
    fn the_arena_is_fenced() {
        let mut g = Game::new(2);
        ride(&mut g, 1.0, |_, _| Input::default());
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
        assert!(g.player.tour.is_none(), "{:?}", g.player.tour);
        let at = g.things.rodeo.as_ref().unwrap().spot;
        for (from, enters) in [(vec2(0.0, -8.0), true), (vec2(0.0, 8.0), true), (vec2(8.0, 0.0), false)] {
            let q = at.place(from.x, from.y);
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (vec3(q.x, g.world.height(q.x, q.y), q.y), Vec3::ZERO);
            let dir = (flat(at.pos) - q).normalize();
            (0..120 * 3).for_each(|_| g.step_world(&Input { dir, ..Default::default() }));
            let far = flat(g.player.pos).distance(flat(at.pos));
            assert_eq!(far < MAT - 1.0, enters, "von {from}: {far} m");
        }
    }
}
