//! Runder Turm mit Wendeltreppe: Wer oben ankommt, wird zum Vogel und fliegt durch Ringe.
//! Dazu der Flügelschlag, den auch die Flügel der Figur benutzen.

use crate::game::{Bits, Game};
use crate::models::{Item, Model};
use crate::player::{Player, State};
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Mauerkern, Außenkante der Treppe, Höhe der Plattform.
pub const CORE: f32 = 2.0;
pub const OUTER: f32 = 3.5;
pub const HIGH: f32 = 14.0;
/// Umläufe der Treppe; danach ein ebener Absatz bis zur Plattform.
const TURNS: f32 = 3.2;
const STEPS: i32 = 80;
const LANDING: f32 = 0.9;
/// So lange bleibt man Vogel, jeder Ring schenkt etwas dazu.
pub const TIME: f32 = 60.0;
const EXTRA: f32 = 5.0;
/// Ringe und ihr innerer Halbmesser.
pub const RINGS: usize = 12;
pub const WIDE: f32 = 2.1;

pub struct Hoop {
    pub pos: Vec3,
    /// Flugrichtung hindurch
    pub dir: Vec3,
    pub done: bool,
}

pub struct Spire {
    pub pos: Vec3,
    /// Winkel, bei dem die Treppe unten beginnt
    pub start: f32,
    pub hoops: Vec<Hoop>,
}

impl Spire {
    pub fn new(w: &World, taken: &[Vec3]) -> Option<Self> {
        let around = |p: Vec3, r: f32| (0..12).map(move |k| flat(p) + Vec2::from_angle(k as f32 * TAU / 12.0) * r);
        let turn = unit(hash(10, 7, w.seed)) * TAU;
        // Der Turm verträgt etwas Gefälle; Bäume und Felsen räumt er sich weg
        let fits = |p: Vec2, most: f32| {
            let (h, rim, _) = w.sample(p.x, p.y);
            let at = vec3(p.x, h, p.y);
            let even = [1.4, 2.8, 4.2].into_iter().flat_map(|r| around(at, r)).all(|q| { let (y, rim, _) = w.sample(q.x, q.y); (y - h).abs() < most && rim - y < 0.05 });
            let free = taken.iter().all(|q| flat(*q).distance(p) > 8.5) && w.vacant(p, OUTER + 1.0);
            (h > 0.8 && rim - h < 0.05 && even && free).then_some(at)
        };
        let pos = [0.4, 0.8, 1.2].into_iter().find_map(|most| {
            (0..25).find_map(|l| (0..32).find_map(|k| fits(Vec2::from_angle(turn + k as f32 / 32.0 * TAU) * (22.0 + 2.0 * l as f32), most)))
        })?;
        // Die Treppe beginnt, wo der Boden am besten passt, möglichst zum Start hin
        let score = |q: Vec2| (w.height(q.x, q.y) - pos.y).abs() + q.length() * 0.04;
        let foot = around(pos, 2.8).min_by(|a, b| score(*a).total_cmp(&score(*b)))? - flat(pos);
        let start = foot.y.atan2(foot.x);
        let turn = |k: usize| start + k as f32 * TAU * 0.137;
        let mut at: Vec<Vec3> = (0..RINGS)
            .map(|k| {
                let r = 15.0 + 9.0 * (k as f32 * 1.1).sin().abs() + k as f32 * 1.2;
                // Abstand zu den Riesenbäumen halten, notfalls näher an den Turm heran
                let spots = (0..20).map(|i| if i % 2 == 0 { r - i as f32 } else { r + i as f32 }).filter(|r| *r > 8.0).map(|r| flat(pos) + Vec2::from_angle(turn(k)) * r);
                let q = spots.clone().find(|q| crate::canopy::distance(&w.places().forest, *q) > 7.0).or(spots.clone().next()).unwrap_or(flat(pos));
                // Höchster Punkt im Umkreis, damit keine Felswand im Weg steht
                let top = |d: Vec2| { let (h, rim, _) = w.sample(q.x + d.x, q.y + d.y); h.max(rim).max(WATER) };
                let high = (0..16).map(|i| top(Vec2::from_angle(i as f32 * TAU / 8.0) * if i < 8 { 4.0 } else { 8.0 })).fold(top(Vec2::ZERO), f32::max);
                let y = pos.y + HIGH + 1.0 + 4.0 * (k as f32 * 1.7).sin() - k as f32 * 0.4;
                vec3(q.x, y.max(high + 4.0), q.y)
            })
            .collect();
        // Der letzte Ring führt zurück zum Turm
        at[RINGS - 1] = pos + Vec3::Y * (HIGH + 7.0);
        let hoops = (0..RINGS)
            .map(|k| {
                let (a, b) = (if k == 0 { pos + Vec3::Y * (HIGH + 2.0) } else { at[k - 1] }, at[(k + 1).min(RINGS - 1)]);
                Hoop { pos: at[k], dir: vec3(b.x - a.x, (b.y - a.y) * 0.5, b.z - a.z).normalize_or(Vec3::X), done: false }
            })
            .collect();
        Some(Self { pos, start, hoops })
    }

    /// Höhe der Treppe über dem Fuß nach `a` Umlauf ab dem Anfang.
    fn stair(a: f32) -> f32 {
        (a / (TURNS * TAU)).min(1.0) * HIGH
    }

    /// Trittfläche unter `p`: Treppe oder Plattform.
    pub fn top(&self, p: Vec3) -> Option<f32> {
        let d = flat(p - self.pos);
        let r = d.length();
        let up = p.y - self.pos.y;
        if r > OUTER || up < -0.6 {
            return None;
        }
        if r < CORE {
            return (up > HIGH - 0.45).then_some(self.pos.y + HIGH);
        }
        let a = (d.y.atan2(d.x) - self.start).rem_euclid(TAU);
        // Oberste Windung, die noch unter den Füßen liegt
        (0..=TURNS as i32 + 1).rev().map(|k| a + k as f32 * TAU).filter(|a| *a < TURNS * TAU + LANDING).map(Self::stair).find(|y| up > y - 0.45).map(|y| self.pos.y + y)
    }

    /// Hält die Figur aus dem Mauerkern und hinter dem Geländer.
    fn guide(&self, w: &World, p: &mut Player) {
        let d = flat(p.pos - self.pos);
        let (r, up) = (d.length(), p.pos.y - self.pos.y);
        if !(-1.0..HIGH + 1.0).contains(&up) || r > OUTER + 0.5 || p.tour.is_some() || !matches!(p.state, State::Ground | State::Air) {
            return;
        }
        let n = d.normalize_or(Vec2::X);
        let to = if up < HIGH - 0.4 && r < CORE + 0.28 {
            CORE + 0.28
        } else if p.state == State::Ground && up > 0.9 && r > OUTER - 0.25 {
            OUTER - 0.25
        } else {
            return;
        };
        let q = flat(self.pos) + n * to;
        p.pos = vec3(q.x, p.pos.y.max(w.height(q.x, q.y)), q.y);
        let v = vec2(p.vel.x, p.vel.z);
        let out = v.dot(n);
        if (to > r) == (out < 0.0) {
            let v = v - n * out;
            (p.vel.x, p.vel.z) = (v.x, v.y);
        }
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        vec![(self.model(), Mat4::from_translation(self.pos), HIGH + 6.0)]
    }

    fn model(&self) -> Model {
        let mut m = Model::default();
        let ring = |a: f32, r: f32, y: f32| vec3(a.cos() * r, y, a.sin() * r);
        // Mauer aus versetzten Quadern
        const N: i32 = 16;
        let rows = 26;
        let tall = (HIGH + 2.0) / rows as f32;
        for j in 0..rows {
            let y = -2.0 + j as f32 * tall;
            for i in 0..N {
                let k = hash(i, j, 61);
                let a = (i as f32 + 0.5 * (j % 2) as f32) / N as f32 * TAU;
                let b = a + TAU / N as f32;
                let r = CORE - 0.05 + 0.05 * unit(k);
                let c = vec3(0.56, 0.52, 0.50) * (0.82 + 0.30 * unit(k >> 7));
                let c = if j < 5 { c * vec3(0.82, 0.92, 0.78) } else { c };
                m.plate([ring(a, r, y), ring(b, r, y), ring(b, r, y + tall), ring(a, r, y + tall)], Vec3::Y * y, c);
            }
        }
        m.disc(Vec3::Y * (HIGH - 0.01), Vec3::Y, CORE, 16, vec3(0.62, 0.58, 0.54), 0.3);
        // Leuchtender Kreis mit Feder als Ziel
        m.disc(Vec3::Y * (HIGH + 0.010), Vec3::Y, 1.05, 16, vec3(0.98, 0.80, 0.26), 0.0);
        m.disc(Vec3::Y * (HIGH + 0.018), Vec3::Y, 0.86, 16, vec3(0.26, 0.52, 0.80), 0.0);
        for s in [-1.0, 1.0] {
            for (k, l) in [0.62, 0.50, 0.36].into_iter().enumerate() {
                let z = 0.20 - 0.17 * k as f32;
                m.plate([vec3(0.0, HIGH + 0.03, z), vec3(s * l, HIGH + 0.03, z + 0.16), vec3(s * l * 0.9, HIGH + 0.03, z + 0.02), vec3(0.0, HIGH + 0.03, z - 0.13)], Vec3::ZERO, vec3(0.98, 0.98, 0.95));
            }
        }
        // Stufen, Wange und Geländer
        let whole = TURNS * TAU;
        let n = STEPS + 4;
        let wood = [vec3(0.60, 0.40, 0.22), vec3(0.54, 0.35, 0.19)];
        for i in 0..n {
            let (a, b) = (i as f32 / STEPS as f32 * whole, (i + 1) as f32 / STEPS as f32 * whole);
            if a > whole + LANDING {
                break;
            }
            let y = Self::stair((a + b) / 2.0);
            let (a, b) = (a + self.start, b + self.start);
            let c = wood[(i % 2) as usize];
            let q = |a: f32, r: f32, d: f32| ring(a, r, y - d);
            let (i0, o0) = (CORE - 0.08, OUTER);
            m.plate([q(a, i0, 0.0), q(b, i0, 0.0), q(b, o0, 0.0), q(a, o0, 0.0)], Vec3::Y * (y - 5.0), c);
            m.plate([q(a, i0, 0.16), q(b, i0, 0.16), q(b, o0, 0.16), q(a, o0, 0.16)], Vec3::Y * (y + 5.0), c * 0.6);
            m.plate([q(a, o0, 0.0), q(b, o0, 0.0), q(b, o0, 0.16), q(a, o0, 0.16)], Vec3::Y * y, c * 0.8);
            for (at, dir) in [(a, b), (b, a)] {
                let beside = (q(dir, 2.8, 0.0) + q(dir, 2.8, 0.16)) / 2.0;
                m.plate([q(at, i0, 0.0), q(at, o0, 0.0), q(at, o0, 0.16), q(at, i0, 0.16)], beside, c * 0.7);
            }
            if i > 3 {
                let next = if a - self.start < whole { HIGH / STEPS as f32 } else { 0.0 };
                m.rod(ring(b, OUTER - 0.06, y + 0.86), ring(a, OUTER - 0.06, y + 0.86 - next), 0.035, 0.035, 5, vec3(0.44, 0.28, 0.15), 0.2);
                if i % 3 == 0 {
                    m.rod(ring(a, OUTER - 0.06, y - 0.1), ring(a, OUTER - 0.06, y + 0.86), 0.030, 0.030, 5, vec3(0.44, 0.28, 0.15), 0.2);
                }
            }
            if i % 6 == 3 {
                // Kragbalken in der Mauer
                let mid = (a + b) / 2.0;
                m.rod(ring(mid, CORE - 0.1, y - 0.85), ring(mid, OUTER - 0.35, y - 0.16), 0.07, 0.06, 5, vec3(0.40, 0.25, 0.14), 0.2);
            }
            if i % 14 == 9 {
                // Schmale Fenster neben der Treppe
                let mid = (a + b) / 2.0;
                let f = |s: f32, up: f32, r: f32| ring(mid + s, r, y + up);
                m.plate([f(-0.13, 1.0, CORE + 0.03), f(0.13, 1.0, CORE + 0.03), f(0.13, 2.0, CORE + 0.03), f(-0.13, 2.0, CORE + 0.03)], Vec3::Y * y, vec3(0.34, 0.31, 0.31));
                m.plate([f(-0.08, 1.1, CORE + 0.05), f(0.08, 1.1, CORE + 0.05), f(0.08, 1.9, CORE + 0.05), f(-0.08, 1.9, CORE + 0.05)], Vec3::Y * y, vec3(0.98, 0.82, 0.42));
            }
        }
        // Zinnen, wo die Treppe nicht ankommt
        let end = self.start + whole + LANDING;
        for i in 0..11 {
            let a = end + 0.25 + i as f32 * (TAU - LANDING - 0.7) / 11.0;
            let o = ring(a, CORE - 0.14, HIGH + 0.26);
            let (u, v) = (vec3(-a.sin(), 0.0, a.cos()), vec3(a.cos(), 0.0, a.sin()));
            m.block(o, u * 0.23, Vec3::Y * if i % 2 == 0 { 0.42 } else { 0.24 }, v * 0.14, vec3(0.60, 0.56, 0.53) * (0.9 + 0.06 * (i % 3) as f32));
        }
        // Fahnen an einem hohen Mast
        let mast = ring(end + PI, CORE - 0.1, HIGH);
        m.rod(mast, mast + Vec3::Y * 3.2, 0.05, 0.03, 6, vec3(0.9, 0.9, 0.88), 0.0);
        let out = vec3(mast.x, 0.0, mast.z).normalize();
        m.plate([mast + Vec3::Y * 3.1, mast + Vec3::Y * 2.3, mast + out * 1.3 + Vec3::Y * 2.6, mast + out * 1.3 + Vec3::Y * 2.8], mast - out.cross(Vec3::Y) * 5.0, vec3(0.90, 0.28, 0.24));
        m.plate([mast + Vec3::Y * 3.1, mast + Vec3::Y * 2.3, mast + out * 1.3 + Vec3::Y * 2.6, mast + out * 1.3 + Vec3::Y * 2.8], mast + out.cross(Vec3::Y) * 5.0, vec3(0.80, 0.24, 0.22));
        m
    }
}

pub fn update(g: &mut Game) {
    let Some(s) = &mut g.things.spire else { return };
    let p = &mut g.player;
    s.guide(&g.world, p);
    if p.bird && p.state != State::Fly {
        p.bird = false;
        p.flight = 0.0;
        let at = p.pos + Vec3::Y * 0.9;
        let n = s.hoops.iter().filter(|h| h.done).count();
        if n > 0 && n < RINGS {
            g.sports.message = Some((format!("{n} VON {RINGS} RINGEN GESCHAFFT"), 3.0));
        }
        g.burst(20, at, 2.0, 1.6, Bits::Smoke);
        return;
    }
    if !p.bird {
        let on = p.state == State::Ground && flat(p.pos - s.pos).length() < 1.1 && (p.pos.y - s.pos.y - HIGH).abs() < 0.3;
        if on && matches!(g.sports.act, crate::sports::Act::None) {
            p.bird = true;
            p.flight = TIME;
            p.take_off();
            p.vel.y = 7.0;
            s.hoops.iter_mut().for_each(|h| h.done = false);
            let at = p.pos + Vec3::Y * 0.9;
            g.sports.message = Some(("DU BIST EIN VOGEL! FLIEG DURCH DIE RINGE".to_string(), 3.5));
            g.sports.noises.push(Noise::Found);
            g.burst(26, at, 2.4, 1.8, Bits::Smoke);
        }
        return;
    }
    let mid = p.pos + Vec3::Y * 0.5;
    let from = mid - p.vel * crate::game::DT;
    let mut hit = None;
    for h in s.hoops.iter_mut().filter(|h| !h.done) {
        let (a, b) = ((from - h.pos).dot(h.dir), (mid - h.pos).dot(h.dir));
        if a.signum() != b.signum() && (mid - h.pos).length() < WIDE + 0.15 {
            h.done = true;
            hit = Some(h.pos);
        }
    }
    let Some(at) = hit else { return };
    let n = s.hoops.iter().filter(|h| h.done).count();
    p.flight = (p.flight + EXTRA).min(TIME);
    // Jeder weitere Ring zählt mehr
    let won = 5 + 5 * n as u32;
    g.sports.points += won;
    g.sports.noises.push(Noise::Found);
    g.sports.message = Some((format!("RING {n} VON {RINGS}! +{won}"), 1.8));
    if n == RINGS {
        g.sports.points += 100;
        g.sports.message = Some(("ALLE RINGE! DU FLIEGST WIE EIN ADLER! +100".to_string(), 4.0));
        g.burst(60, at, 6.0, 5.0, Bits::Dust);
    }
    g.burst(24, at, 3.0, 2.4, Bits::Dust);
}

/// Stellung eines Flügels: Schulter, Handgelenk, Faltung nach hinten und Neigung der Fläche.
pub struct Beat {
    pub arm: f32,
    pub hand: f32,
    pub fold: f32,
    pub twist: f32,
}

/// Ein Schlag; `u` zählt Schläge, `k` ist die Kraft (0 = Gleiten).
/// Kräftig und gestreckt nach unten, dann mit eingeklapptem Handflügel locker nach oben.
pub fn beat(u: f32, k: f32) -> Beat {
    const DOWN: f32 = 0.42;
    let u = u.rem_euclid(1.0);
    let (arm, hand, fold, twist) = if u < DOWN {
        let q = u / DOWN;
        let s = (q * PI).sin();
        // Der Luftdruck biegt die Spitze nach oben
        ((q * PI).cos() * 0.62 + 0.10, 0.30 * s - 0.10 * (1.0 - q), 0.06, 0.24 * s)
    } else {
        let q = (u - DOWN) / (1.0 - DOWN);
        let s = (q * PI).sin();
        (-(q * PI).cos() * 0.62 + 0.10, -1.05 * s - 0.10 * q, 0.06 + 0.85 * s, -0.30 * s)
    };
    let mix = |glide: f32, v: f32| glide + (v - glide) * k;
    Beat { arm: mix(0.16, arm), hand: mix(-0.06, hand), fold: mix(0.10, fold), twist: mix(0.0, twist) }
}

/// Arm- und Handflügel im Gelenk: x zeigt zur Spitze, y zur Vorderkante, -z nach oben.
pub fn wing(b: &Beat, arm_len: f32) -> [Mat4; 2] {
    let arm = Mat4::from_quat(Quat::from_rotation_y(b.arm) * Quat::from_rotation_x(b.twist) * Quat::from_rotation_z(b.fold * 0.45));
    let hand = arm * Mat4::from_translation(Vec3::X * arm_len) * Mat4::from_quat(Quat::from_rotation_y(b.hand) * Quat::from_rotation_z(-b.fold * 1.25));
    [arm, hand]
}

/// Armlänge der Flügel an der Figur und am Vogel.
pub const ARM: f32 = 0.36;
const BIRD_ARM: f32 = 0.55;

/// Wie kräftig geschlagen wird: im Sinken gleiten, im Steigen und Schweben schlagen.
pub fn effort(p: &Player) -> f32 {
    let calm = crate::hero::ease(2.0, 9.0, p.speed());
    let up = crate::hero::ease(-3.0, 2.5, p.vel.y);
    // In schneller Fahrt wechseln einige Schläge und Gleiten
    let cruise = 0.35 + 0.65 * crate::hero::ease(-0.2, 0.5, (p.anim * 1.1).sin());
    let level = 1.0 - calm + calm * cruise;
    (level * (0.12 + 0.88 * up)).max(crate::hero::ease(1.0, 4.0, p.vel.y)).clamp(0.10, 1.0)
}

/// Der Vogel an der Stelle der Figur.
pub fn body(p: &Player) -> Vec<(Item, Mat4)> {
    let k = effort(p);
    let u = p.anim * 2.3;
    let pitch = (-p.vel.y * 0.055).clamp(-0.55, 0.65) - 0.35 * (1.0 - crate::hero::ease(1.0, 7.0, p.speed()));
    // In der Kurve neigt er sich nach innen
    let tilt = (p.lean.dot(vec2(p.face.y, -p.face.x)) * -0.030).clamp(-0.8, 0.8);
    let turn = Quat::from_rotation_y(crate::drive::yaw_of(p.face)) * Quat::from_rotation_z(tilt) * Quat::from_rotation_x(pitch);
    // Der Körper hebt sich mit jedem Abschlag
    let bob = -0.07 * k * ((u * TAU) - 0.6).cos();
    let base = Mat4::from_rotation_translation(turn, p.pos + Vec3::Y * (0.55 + bob));
    let b = beat(u, k);
    let mirror = Mat4::from_scale(vec3(-1.0, 1.0, 1.0));
    let mut out = vec![(Item::Bird, base), (Item::BirdTail, base * Mat4::from_rotation_translation(Quat::from_rotation_x(0.20 * (pitch + 0.1)) * Quat::from_rotation_z(-0.4 * tilt), vec3(0.0, 0.02, -0.42)))];
    for side in [Mat4::IDENTITY, mirror] {
        let root = base * side * Mat4::from_translation(vec3(0.10, 0.10, 0.12)) * Mat4::from_rotation_x(PI / 2.0);
        let [arm, hand] = wing(&b, BIRD_ARM);
        out.push((Item::BirdArm, root * arm));
        out.push((Item::BirdHand, root * hand));
    }
    out
}

/// Ringe, solange man Vogel ist.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(s) = g.things.spire.as_ref().filter(|_| g.player.bird) else { return };
    let next = s.hoops.iter().position(|h| !h.done);
    for (k, h) in s.hoops.iter().enumerate().filter(|(_, h)| !h.done) {
        // Der nächste pulsiert
        let big = if Some(k) == next { 1.0 + 0.06 * (g.time * 6.0).sin() } else { 1.0 };
        let item = if Some(k) == next { Item::HoopNext } else { Item::Hoop };
        out.push((item, Mat4::from_scale_rotation_translation(Vec3::splat(big), Quat::from_rotation_arc(Vec3::Z, h.dir), h.pos)));
    }
}

/// Feder: läuft von `a` nach `b`, flach in der Ebene des Flügels.
fn feather(m: &mut Model, a: Vec2, b: Vec2, wide: f32, z: f32, c: Vec3) {
    let d = (b - a) / 2.0;
    let s = vec2(-d.y, d.x).normalize_or_zero() * wide;
    let mid = (a + b) / 2.0;
    m.block(mid.extend(z), d.extend(0.0), s.extend(0.0), Vec3::Z * 0.008, c);
}

/// Flügelteile: `size` Armlänge, Farben für Arm, Schwungfedern und Spitzen.
fn arm_model(m: &mut Model, l: f32, bone: Vec3, plume: Vec3) {
    m.rod(vec3(0.0, 0.0, 0.0), vec3(l, 0.02 * l, 0.0), 0.075 * l, 0.055 * l, 6, bone, 0.1);
    for k in 0..5 {
        let x = l * (0.06 + 0.21 * k as f32);
        feather(m, vec2(x, 0.0), vec2(x - 0.02 * l, -l * (0.62 + 0.05 * k as f32)), 0.125 * l, 0.004 * k as f32, plume * (0.94 + 0.03 * (k % 3) as f32));
        feather(m, vec2(x, 0.02 * l), vec2(x, -l * 0.30), 0.125 * l, -0.016 + 0.002 * k as f32, bone * (0.95 + 0.04 * (k % 2) as f32));
    }
}

fn hand_model(m: &mut Model, l: f32, bone: Vec3, plume: Vec3, tip: Vec3) {
    m.rod(Vec3::ZERO, vec3(l * 0.55, -0.04 * l, 0.0), 0.055 * l, 0.03 * l, 5, bone, 0.1);
    for k in 0..6 {
        // Fächer von hinten nach außen
        let a = -PI / 2.0 + 0.28 * k as f32 + 0.05;
        let from = vec2(l * 0.09 * k as f32, 0.0);
        let to = from + Vec2::from_angle(a) * l * (0.72 + 0.07 * k as f32);
        let z = 0.004 * k as f32;
        feather(m, from, from.lerp(to, 0.72), 0.095 * l, z, plume * (0.94 + 0.03 * (k % 3) as f32));
        feather(m, from.lerp(to, 0.68), to, 0.075 * l, z, tip);
    }
    feather(m, vec2(0.0, 0.01), vec2(l * 0.42, -0.10 * l), 0.11 * l, -0.016, bone);
}

fn hoop(c: [Vec3; 2]) -> Model {
    let mut m = Model::default();
    const N: usize = 20;
    let at = |k: usize| { let a = k as f32 / N as f32 * TAU; vec3(a.cos(), a.sin(), 0.0) * (WIDE + 0.12) };
    for k in 0..N {
        m.rod(at(k), at(k + 1), 0.13, 0.13, 6, c[k / 2 % 2], 0.0);
    }
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let brown = vec3(0.46, 0.28, 0.15);
    let dark = vec3(0.24, 0.15, 0.10);
    let white = vec3(0.98, 0.97, 0.93);
    match i {
        Item::WingArm => arm_model(&mut m, ARM, vec3(1.0, 1.0, 0.98), vec3(0.90, 0.93, 0.97)),
        Item::WingHand => hand_model(&mut m, 0.50, vec3(1.0, 1.0, 0.98), vec3(0.92, 0.95, 0.99), vec3(0.74, 0.84, 0.96)),
        Item::BirdArm => arm_model(&mut m, BIRD_ARM, brown, dark * 1.35),
        Item::BirdHand => hand_model(&mut m, 0.80, brown, dark * 1.35, dark * 0.8),
        Item::Hoop => m = hoop([vec3(0.98, 0.76, 0.20), vec3(0.94, 0.62, 0.14)]),
        Item::HoopNext => m = hoop([vec3(0.98, 0.34, 0.26), vec3(1.0, 0.96, 0.90)]),
        Item::BirdTail => {
            for k in -2..=2 {
                let a = k as f32 * 0.22;
                let d = vec3(a.sin(), 0.0, -a.cos());
                let s = vec3(d.z, 0.0, -d.x);
                m.block(d * 0.18 + Vec3::Y * 0.004 * k as f32, d * 0.20, s * 0.055, Vec3::Y * 0.008, white * (0.95 + 0.02 * (k & 1) as f32));
            }
        }
        _ => {
            // Körper mit weißem Kopf, Blick nach +z
            m.blob(vec3(0.0, 0.0, -0.02), vec3(0.155, 0.150, 0.34), 0.06, 2, false, brown, 0.4, 3);
            m.blob(vec3(0.0, -0.045, 0.10), vec3(0.135, 0.125, 0.22), 0.05, 2, false, brown * 1.25, 0.4, 5);
            m.blob(vec3(0.0, 0.02, -0.30), vec3(0.095, 0.075, 0.17), 0.05, 1, false, brown * 0.85, 0.4, 7);
            m.blob(vec3(0.0, 0.085, 0.33), vec3(0.105, 0.105, 0.135), 0.05, 2, false, white, 0.3, 9);
            m.blob(vec3(0.0, 0.030, 0.24), vec3(0.120, 0.110, 0.12), 0.10, 1, false, white * 0.96, 0.4, 11);
            let gold = vec3(0.98, 0.74, 0.18);
            m.rod(vec3(0.0, 0.075, 0.43), vec3(0.0, 0.055, 0.53), 0.048, 0.030, 6, gold, 0.0);
            m.rod(vec3(0.0, 0.055, 0.525), vec3(0.0, 0.005, 0.555), 0.030, 0.006, 6, gold * 0.92, 0.0);
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.082, 0.115, 0.395), vec3(0.020, 0.024, 0.024), 0.0, 1, false, vec3(0.08, 0.07, 0.08), 0.0, 1);
                // Strenge Braue
                m.block(vec3(s * 0.080, 0.146, 0.400), vec3(s * 0.022, 0.006, -0.006), vec3(0.0, 0.007, 0.0), vec3(0.0, -0.004, 0.035), white * 0.86);
                m.rod(vec3(s * 0.07, -0.10, -0.12), vec3(s * 0.07, -0.13, -0.30), 0.040, 0.018, 5, brown * 0.9, 0.3);
                for t in [-0.02, 0.0, 0.02] {
                    m.rod(vec3(s * 0.07, -0.13, -0.29), vec3(s * 0.07 + t, -0.15, -0.36), 0.010, 0.005, 4, gold, 0.0);
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::DT;
    use crate::player::Input;
    use macroquad::math::Vec3Swizzles;

    /// Läuft die Treppe hinauf, wird Vogel, fliegt durch alle Ringe und springt ab.
    #[test]
    fn stairs_lead_into_the_sky() {
        let mut found = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let Some(s) = &g.things.spire else { continue };
            found += 1;
            let (pos, start) = (s.pos, s.start);
            let foot = flat(pos) + Vec2::from_angle(start + 0.1) * 2.8;
            g.player.enter(State::Ground);
            g.player.pos = vec3(foot.x, g.world.height(foot.x, foot.y), foot.y);
            g.stream(usize::MAX);
            g.things.crates.clear();
            let mut a = 0.1;
            for i in 0..120 * 60 {
                if g.player.bird {
                    break;
                }
                let d = flat(g.player.pos - pos);
                let now = (d.y.atan2(d.x) - start).rem_euclid(TAU);
                a += (now - a + PI).rem_euclid(TAU) - PI;
                let aim = if a > TURNS * TAU + 0.2 { Vec2::ZERO } else { Vec2::from_angle(start + now + 0.3) * 2.8 };
                g.step_world(&Input { dir: (aim - d).normalize_or_zero(), run: true, ..Default::default() });
                assert!(i < 120 * 58, "Welt {seed}: bleibt bei {a} Umlauf hängen, {} {:?}", g.player.pos - pos, g.player.state);
            }
            assert!(g.player.state == State::Fly);
            for k in 0..RINGS {
                let h = &g.things.spire.as_ref().unwrap().hoops[k];
                let (at, dir) = (h.pos - Vec3::Y * 0.5, h.dir);
                let floor = g.world.height(at.x, at.z);
                assert!(at.y > floor + 3.0, "Welt {seed}: Ring {k} zu tief");
                // Erst davor, dann hindurch
                for (to, n) in [(at - dir * 3.5, 900), (at + dir * 2.5, 500)] {
                    for _ in 0..n {
                        let mut d = to - g.player.pos;
                        // Unterwegs höher, falls ein Berg dazwischen liegt
                        d.y += (d.xz().length() - 5.0).clamp(0.0, 12.0);
                        if d.length() < 0.4 || g.things.spire.as_ref().unwrap().hoops[k].done {
                            break;
                        }
                        g.player.flight = g.player.flight.max(20.0);
                        g.step_world(&Input { dir: (d.xz() / 3.0).clamp_length_max(1.0), run: true, jump_held: d.y > 0.25, dive: d.y < -0.25, ..Default::default() });
                    }
                }
                assert!(g.things.spire.as_ref().unwrap().hoops[k].done, "Welt {seed}: Ring {k} nicht getroffen: {} statt {}, {:?} v {} Boden {} Stütze {:?}", g.player.pos, at, g.player.state, g.player.vel, g.world.height(g.player.pos.x, g.player.pos.z), g.things.support(g.player.pos));
            }
            assert!(g.sports.points >= 100);
            g.step_world(&Input { act: true, ..Default::default() });
            g.step_world(&Input::default());
            assert!(g.player.state == State::Chute && !g.player.bird && g.player.flight == 0.0, "{:?}", g.player.state);
            for _ in 0..(40.0 / DT) as i32 {
                g.step_world(&Input::default());
            }
            assert!(!matches!(g.player.state, State::Chute | State::Fly));
        }
        println!("{found} Türme in 8 Welten");
        assert!(found >= 7, "nur {found} Türme");
    }

    /// Der Flügel bleibt an den Nahtstellen des Schlags ohne Sprung.
    #[test]
    fn wings_beat_smoothly() {
        let tip = |u: f32| (wing(&beat(u, 1.0), ARM)[1] * vec3(0.5, 0.0, 0.0).extend(1.0)).truncate();
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for i in 0..400 {
            let u = i as f32 / 200.0;
            assert!(tip(u).distance(tip(u + 0.005)) < 0.06, "Sprung bei {u}");
            low = low.min(-tip(u).z);
            high = high.max(-tip(u).z);
        }
        assert!(high > 0.3 && low < -0.2, "Ausschlag {low} bis {high}");
        // Beim Heben ist der Flügel eingeklappt
        assert!(tip(0.71).x < tip(0.21).x - 0.15);
    }
}
