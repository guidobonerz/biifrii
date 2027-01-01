//! Leuchtende Wassertiere für Tiefsee und Leuchthöhle: Fische, Aale, Quallen und Kraken.

use crate::models::{Item, Model};
use crate::spine::{Wavy, joint, wave};
use crate::world::{hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Lantern,
    Neon,
    Angler,
    Viper,
    Eel,
    /// Leuchtqualle in einer von drei Farben
    Jelly(usize),
}

/// Revier: Mitte, Halbmesser und halbe Höhe. Zwischen zwei Zielen darin ist der Weg immer frei.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    pub mid: Vec3,
    pub wide: f32,
    pub high: f32,
}

pub struct Swimmer {
    pub sort: Sort,
    pub pos: Vec3,
    pub home: Home,
    yaw: f32,
    pitch: f32,
    v: f32,
    phase: f32,
    bend: f32,
    goal: Vec3,
    t: f32,
    n: i32,
    seed: u32,
    size: f32,
}

impl Sort {
    /// Tempo, auf der Flucht, Wendigkeit, Schwanzausschlag, halbe Länge des Modells
    fn gait(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Sort::Lantern => (0.75, 3.2, 2.2, 0.050, 0.17),
            Sort::Neon => (0.85, 3.4, 2.6, 0.045, 0.15),
            Sort::Angler => (0.32, 0.8, 0.8, 0.055, 0.34),
            Sort::Viper => (0.70, 2.0, 1.3, 0.170, 0.75),
            Sort::Eel => (0.60, 1.6, 1.3, 0.230, 0.95),
            Sort::Jelly(_) => (0.0, 0.0, 0.0, 0.0, 0.5),
        }
    }

    fn item(self) -> Item {
        match self {
            Sort::Lantern => Item::Lantern,
            Sort::Neon => Item::NeonFish,
            Sort::Angler => Item::Angler,
            Sort::Viper => Item::Viper,
            Sort::Eel => Item::GlowEel,
            Sort::Jelly(k) => [Item::JellyBlue, Item::JellyPink, Item::JellyGreen][k % 3],
        }
    }
}

/// Zusammenziehen der Glocke: schnell zu, langsam auf.
fn pulse(f: f32) -> f32 {
    if f < 0.28 { smooth(0.0, 0.28, f) } else { 1.0 - smooth(0.28, 1.0, f) }
}

impl Swimmer {
    pub fn new(sort: Sort, home: Home, seed: u32) -> Self {
        let size = match sort { Sort::Angler => 1.9, Sort::Viper | Sort::Eel => 1.1, Sort::Jelly(_) => 0.8, _ => 1.1 } * (0.8 + 0.5 * unit(seed >> 3));
        let mut q = Swimmer { sort, pos: home.mid, home, yaw: unit(seed) * TAU, pitch: 0.0, v: 0.3, phase: unit(seed >> 7) * TAU, bend: 0.0, goal: home.mid, t: 0.0, n: 0, seed, size };
        q.pos = q.pick();
        q.goal = q.pick();
        q
    }

    fn pick(&mut self) -> Vec3 {
        self.n += 1;
        let k = hash(self.n, 3, self.seed);
        let d = Vec2::from_angle(unit(k) * TAU) * self.home.wide * unit(k >> 8).sqrt();
        self.home.mid + vec3(d.x, self.home.high * (2.0 * unit(k >> 17) - 1.0), d.y)
    }

    /// Ein Schritt; `scare`: Hier schwimmt jemand, vor dem man besser flieht.
    pub fn step(&mut self, scare: Option<Vec3>, dt: f32) {
        self.t += dt;
        if let Sort::Jelly(_) = self.sort {
            return self.drift(scare, dt);
        }
        let (slow, fast, agile, _, half) = self.sort.gait();
        let away = scare.map(|p| self.pos - p).filter(|d| d.length() < 2.0 + half);
        if let Some(d) = away {
            // Weg, aber im Revier bleiben
            let to = self.pos + d.normalize_or(Vec3::X) * 4.0 - self.home.mid;
            let l = vec2(to.x, to.z).clamp_length_max(self.home.wide);
            (self.goal, self.t) = (self.home.mid + vec3(l.x, to.y.clamp(-self.home.high, self.home.high), l.y), 0.0);
        } else if self.goal.distance(self.pos) < 0.6 + half * self.size || self.t > 13.0 {
            (self.goal, self.t) = (self.pick(), 0.0);
        }
        let to = self.goal - self.pos;
        let off = (to.x.atan2(to.z) - self.yaw + PI).rem_euclid(TAU) - PI;
        let most = agile * if away.is_some() { 3.0 } else { 1.0 };
        let turn = (off * 1.8).clamp(-most, most);
        self.yaw += turn * dt;
        self.bend += ((turn * 0.16).clamp(-0.35, 0.35) - self.bend) * (4.0 * dt).min(1.0);
        let want = if away.is_some() { fast } else { slow * (0.75 + 0.45 * (self.t * 0.9 + self.phase * 0.0).sin()) };
        self.v += (want - self.v) * (if away.is_some() { 7.0 } else { 1.5 } * dt).min(1.0);
        let flat = vec2(to.x, to.z).length().max(0.5);
        self.pitch += ((to.y / flat).atan().clamp(-0.55, 0.55) - self.pitch) * (1.6 * dt).min(1.0);
        let o = vec2(self.yaw.sin(), self.yaw.cos()) * self.pitch.cos();
        self.pos += vec3(o.x, self.pitch.sin(), o.y) * self.v * dt;
        self.phase += (1.6 + 5.0 * self.v / half.max(0.3) * 0.5 + 2.0 * turn.abs()) * dt;
    }

    /// Quallen pumpen sich hoch und lassen sich wieder sinken.
    fn drift(&mut self, scare: Option<Vec3>, dt: f32) {
        self.phase += dt * 0.42 * (0.8 + 0.4 * unit(self.seed >> 13));
        if self.goal.distance(self.pos) < 0.7 || self.t > 24.0 {
            (self.goal, self.t) = (self.pick(), 0.0);
        }
        let to = self.goal - self.pos;
        let push = pulse(self.phase.fract());
        let d = vec2(to.x, to.z).normalize_or_zero() * (0.05 + 0.22 * push);
        let mut v = vec3(d.x, if to.y > 0.0 { 0.50 * push - 0.06 } else { 0.22 * push - 0.22 }, d.y);
        if let Some(p) = scare && p.distance(self.pos) < 1.6 {
            // Der Sog des Schwimmers schiebt sie beiseite
            v += (self.pos - p).normalize_or(Vec3::Y) * 0.7;
        }
        let k = (1.5 * dt).min(1.0);
        self.pos += v * dt;
        self.bend += (d.x - self.bend) * k;
        self.pitch += (d.y - self.pitch) * k;
        let l = self.pos - self.home.mid;
        let q = vec2(l.x, l.z).clamp_length_max(self.home.wide);
        self.pos = self.home.mid + vec3(q.x, l.y.clamp(-self.home.high, self.home.high), q.y);
    }

    pub fn draw(&self, out: &mut Vec<Wavy>) {
        if let Sort::Jelly(_) = self.sort {
            let k = pulse(self.phase.fract());
            let tilt = Quat::from_rotation_x(self.pitch * 1.4) * Quat::from_rotation_z(-self.bend * 1.4);
            let base = Mat4::from_rotation_translation(tilt, self.pos);
            let s = self.size * 1.25;
            out.push((self.sort.item(), base * Mat4::from_scale(vec3(s * (1.0 - 0.20 * k), s * (1.0 + 0.20 * k), s * (1.0 - 0.20 * k))), Vec4::ZERO));
            // Die Fäden schleppen hinterher, zwei Bündel gegeneinander versetzt
            for i in 0..2 {
                let w = wave(0.16, self.phase * TAU - 1.0 + i as f32 * 2.1, 0.0, 0.5);
                let hang = base * Mat4::from_rotation_y(i as f32 * 1.57 + self.seed as f32) * Mat4::from_scale(vec3(s * (1.0 - 0.18 * k), s * (1.5 - 0.2 * i as f32), s * (1.0 - 0.18 * k)));
                out.push((Item::JellyTail, hang * Mat4::from_rotation_x(-PI / 2.0) * joint(Mat4::IDENTITY, w, 0.5).inverse(), w));
            }
            return;
        }
        let (.., amp, half) = self.sort.gait();
        let turn = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch) * Quat::from_rotation_z(-self.bend * 0.8);
        out.push((self.sort.item(), Mat4::from_scale_rotation_translation(Vec3::splat(self.size), turn, self.pos), wave(amp * (0.7 + 0.25 * self.v.min(2.0)), self.phase, self.bend * 0.5, half)));
    }
}

/// Haltung eines Kraken: Ort, Blick, Größe, 0 sitzt am Grund bis 1 schießt davon, Schwimmrichtung,
/// Ziel eines ausgestreckten Arms und wie weit die Arme sich heben.
pub struct Pose {
    pub pos: Vec3,
    pub yaw: f32,
    pub size: f32,
    pub jet: f32,
    pub way: Vec3,
    pub reach: Option<(Vec3, f32)>,
    pub rage: f32,
}

/// Halbe Länge eines Fangarms
const ARM: f32 = 0.6;

pub fn octopus(q: &Pose, time: f32, out: &mut Vec<Wavy>) {
    let up = Vec3::Y.lerp(q.way.normalize_or(Vec3::Y), 0.85 * q.jet).normalize_or(Vec3::Y);
    let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(q.yaw);
    let base = Mat4::from_scale_rotation_translation(Vec3::splat(q.size), turn, q.pos);
    let breath = 0.05 * (time * 1.6).sin();
    out.push((Item::OctoHead, base * Mat4::from_translation(Vec3::Y * 0.07) * Mat4::from_rotation_x(-0.35 * (1.0 - q.jet)) * Mat4::from_scale(vec3(1.0 + breath, 1.0 - breath + 0.12 * q.jet, 1.0 + breath)), Vec4::ZERO));
    let inv = base.inverse();
    for k in 0..8 {
        let f = k as f32;
        let a = (f + 0.5) / 8.0 * TAU;
        let out_ = vec3(a.sin(), 0.0, a.cos());
        let slow = (time * 0.5 + f * 1.9).sin();
        // Sitzend breit über den Grund, aufgeregt erhoben, auf der Flucht gebündelt nach hinten
        let lift = -0.085 + q.rage * (0.35 + 0.35 * (time * 0.9 + f * 2.4).sin());
        let mut dir = (out_ + Vec3::Y * lift).lerp(out_ * 0.28 - Vec3::Y, q.jet);
        let mut wild = 1.0;
        if let Some((to, force)) = q.reach {
            // Der nächste Arm streckt sich nach dem Ziel
            let d = inv.transform_point3(to);
            let near = d.x.atan2(d.z).rem_euclid(TAU);
            if ((near / TAU * 8.0) as usize).min(7) == k {
                dir = dir.lerp(d.normalize_or(out_), force);
                wild = 1.0 - 0.5 * force;
            }
        }
        let z = -dir.normalize();
        let flat = vec3(a.cos(), 0.0, -a.sin());
        // Die Arme schlängeln seitlich, erhobene rollen sich auch nach oben ein
        let roll = Quat::from_axis_angle(z, 0.5 * slow + 1.2 * q.rage * (f * 2.3).sin());
        let x = roll * (flat - z * flat.dot(z)).normalize_or(Vec3::X);
        let curl = if k % 2 == 0 { 0.55 } else { -0.55 };
        let w = wave(0.38 * wild * (1.0 - 0.6 * q.jet), time * (1.3 + 0.9 * q.rage + 4.0 * q.jet) + f * 2.2, (curl + 0.30 * slow) * (1.0 - 0.8 * q.jet) * wild, ARM);
        let m = Mat4::from_cols(x.extend(0.0), z.cross(x).extend(0.0), z.extend(0.0), (out_ * 0.075 + Vec3::Y * 0.10).extend(1.0));
        out.push((Item::OctoArm, base * m * joint(Mat4::IDENTITY, w, ARM).inverse(), w));
    }
}

/// Treibende Leuchtpünktchen rund um das Auge; jede Wolke bleibt an ihrem Ort.
pub fn motes(eye: Vec3, time: f32, fits: &dyn Fn(Vec3) -> bool, out: &mut Vec<(Item, Mat4)>) {
    const CELL: f32 = 5.0;
    let c = (eye / CELL).round();
    for (i, j, k) in (-1..=1).flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| (i, j, k)))) {
        let g = c + vec3(i as f32, j as f32, k as f32);
        let h = hash(g.x as i32 * 31 + g.y as i32, g.z as i32, 77);
        let at = g * CELL + vec3((time * 0.11 + unit(h) * 9.0).sin(), (time * 0.17 + unit(h >> 9) * 9.0).sin(), (time * 0.13).cos()) * 0.5;
        if fits(at) {
            out.push((Item::Motes, Mat4::from_rotation_translation(Quat::from_rotation_y(unit(h >> 5) * TAU + time * 0.02) * Quat::from_rotation_x(unit(h >> 12) * TAU), at)));
        }
    }
}

// ---------- Körper ----------

const CYAN: Vec3 = vec3(0.5, 2.3, 2.7);
const AQUA: Vec3 = vec3(0.4, 2.6, 1.5);
const ROSE: Vec3 = vec3(2.7, 0.7, 1.9);

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 2, false, c, 0.1, 5);
    let dot = |m: &mut Model, at: Vec3, r: f32, c: Vec3| m.blob(at, Vec3::splat(r), 0.0, 1, false, c, 0.0, 5);
    let fin = |m: &mut Model, a: (Vec3, f32, f32), b: (Vec3, f32, f32), c: Vec3| m.loft(&[a, b].map(|(at, x, z)| (at, x, z, z)), 2, 6, &|_| c, 0.0);
    let (black, white) = (vec3(0.03, 0.03, 0.04), vec3(0.92, 0.93, 0.88));
    match i {
        Item::Lantern => {
            let skin = |p: Vec3| if p.y > 0.0 { vec3(0.16, 0.22, 0.34) } else { vec3(0.40, 0.50, 0.60) };
            m.loft(&[(-0.13, 0.008, 0.014), (-0.05, 0.022, 0.032), (0.05, 0.032, 0.050), (0.12, 0.028, 0.040), (0.17, 0.010, 0.014)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y)), 3, 10, &skin, 0.1);
            for s in [1.0, -1.0] {
                fin(&mut m, (vec3(0.0, 0.0, -0.12), 0.004, 0.012), (vec3(0.0, 0.055 * s, -0.19), 0.002, 0.014), vec3(0.25, 0.33, 0.45));
                // Großes Auge und die Lichterkette am Bauch
                ball(&mut m, vec3(0.024 * s, 0.010, 0.128), Vec3::splat(0.014), white * 0.8);
                ball(&mut m, vec3(0.032 * s, 0.010, 0.130), Vec3::splat(0.009), black);
                for k in 0..7 {
                    let z = 0.10 - 0.034 * k as f32;
                    dot(&mut m, vec3(s * (0.022 - 0.0016 * (k * k) as f32 * 0.3).max(0.008), -0.030 + 0.003 * k as f32, z), 0.0065, CYAN);
                }
            }
            fin(&mut m, (vec3(0.0, 0.035, 0.01), 0.004, 0.030), (vec3(0.0, 0.075, -0.02), 0.002, 0.012), vec3(0.25, 0.33, 0.45));
        }
        Item::NeonFish => {
            // Leuchtstreifen vom Auge bis zum Schwanz
            let skin = |p: Vec3| if p.y > 0.010 { vec3(0.10, 0.20, 0.45) } else if p.y > -0.010 { CYAN } else if p.z < 0.02 { ROSE } else { vec3(0.35, 0.40, 0.55) };
            m.loft(&[(-0.11, 0.008, 0.014), (-0.04, 0.020, 0.034), (0.04, 0.026, 0.044), (0.11, 0.020, 0.030), (0.15, 0.006, 0.010)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y)), 3, 14, &skin, 0.0);
            for s in [1.0, -1.0] {
                fin(&mut m, (vec3(0.0, 0.0, -0.10), 0.004, 0.012), (vec3(0.0, 0.050 * s, -0.17), 0.002, 0.016), ROSE * 0.8);
                ball(&mut m, vec3(0.018 * s, 0.010, 0.115), Vec3::splat(0.011), white);
                ball(&mut m, vec3(0.024 * s, 0.010, 0.117), Vec3::splat(0.007), black);
            }
        }
        Item::Angler => {
            let skin = |p: Vec3| vec3(0.30, 0.20, 0.19) * (0.8 + 0.5 * unit(hash((p.x * 40.0) as i32, (p.z * 40.0) as i32, 3)));
            m.loft(&[(-0.26, 0.018, 0.035), (-0.16, 0.055, 0.070), (-0.02, 0.140, 0.155), (0.12, 0.175, 0.190), (0.24, 0.150, 0.150)].map(|(z, x, y)| (vec3(0.0, 0.01, z), x, y, y)), 3, 14, &skin, 0.8);
            // Riesiges Maul mit vorgeschobenem Unterkiefer
            m.blob(vec3(0.0, -0.01, 0.235), vec3(0.130, 0.090, 0.045), 0.0, 2, false, vec3(0.20, 0.03, 0.05), 0.0, 1);
            m.loft(&[(0.10, 0.145, 0.040), (0.24, 0.150, 0.045), (0.34, 0.080, 0.030)].map(|(z, x, y)| (vec3(0.0, -0.115, z), x, y, y)), 3, 12, &skin, 0.8);
            for k in -4i32..=4 {
                let (x, c) = (0.032 * k as f32, 0.006 * (k * k) as f32);
                let l = 0.055 + 0.030 * (k.rem_euclid(2)) as f32;
                m.rod(vec3(x, -0.085, 0.325 - c), vec3(x * 1.05, -0.085 + l, 0.330 - c), 0.009, 0.001, 4, white, 0.0);
                m.rod(vec3(x, 0.070, 0.270 - c * 0.6), vec3(x, 0.070 - l, 0.300 - c * 0.6), 0.008, 0.001, 4, white, 0.0);
            }
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.105 * s, 0.110, 0.200), Vec3::splat(0.024), white);
                ball(&mut m, vec3(0.115 * s, 0.114, 0.218), Vec3::splat(0.013), black);
                fin(&mut m, (vec3(0.14 * s, -0.02, 0.02), 0.010, 0.035), (vec3(0.25 * s, 0.03, -0.06), 0.004, 0.045), vec3(0.42, 0.27, 0.24));
                fin(&mut m, (vec3(0.0, 0.01, -0.24), 0.010, 0.030), (vec3(0.0, 0.10 * s, -0.34), 0.003, 0.030), vec3(0.42, 0.27, 0.24));
            }
            // Angel mit Leuchtköder
            let line = [vec3(0.0, 0.17, 0.14), vec3(0.0, 0.31, 0.20), vec3(0.0, 0.36, 0.32), vec3(0.0, 0.31, 0.43)];
            line.windows(2).for_each(|q| m.rod(q[0], q[1], 0.011, 0.008, 6, vec3(0.38, 0.26, 0.24), 0.0));
            ball(&mut m, vec3(0.0, 0.285, 0.445), Vec3::splat(0.036), vec3(1.6, 2.8, 2.2));
            for k in 0..3 {
                let a = Vec2::from_angle(k as f32 * 2.1) * 0.03;
                m.rod(vec3(a.x, 0.26, 0.445 + a.y), vec3(a.x * 2.2, 0.21, 0.445 + a.y * 2.2), 0.006, 0.002, 4, AQUA, 0.0);
            }
        }
        Item::Viper => {
            let skin = |p: Vec3| if p.y > 0.0 { vec3(0.10, 0.13, 0.17) } else { vec3(0.24, 0.27, 0.32) };
            m.loft(&[(-0.72, 0.006, 0.010), (-0.45, 0.018, 0.028), (-0.10, 0.028, 0.042), (0.25, 0.036, 0.052), (0.52, 0.044, 0.056), (0.64, 0.040, 0.040), (0.75, 0.014, 0.016)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y)), 5, 10, &skin, 0.1);
            m.loft(&[(0.50, 0.032, 0.014), (0.66, 0.032, 0.014), (0.75, 0.012, 0.008)].map(|(z, x, y)| (vec3(0.0, -0.065 - 0.10 * (z - 0.5), z), x, y, y)), 3, 8, &skin, 0.1);
            for s in [-1.0, 1.0] {
                // Fangzähne, Auge, Lichterkette
                for (z, l) in [(0.72, 0.075), (0.67, 0.045), (0.62, 0.035)] {
                    m.rod(vec3(0.016 * s, -0.020, z), vec3(0.020 * s, -0.020 - l, z + 0.01), 0.0055, 0.001, 4, white, 0.0);
                    m.rod(vec3(0.018 * s, -0.075, z - 0.01), vec3(0.022 * s, -0.075 + l, z), 0.0050, 0.001, 4, white, 0.0);
                }
                ball(&mut m, vec3(0.034 * s, 0.022, 0.64), Vec3::splat(0.015), vec3(0.8, 0.9, 0.5));
                ball(&mut m, vec3(0.045 * s, 0.022, 0.643), Vec3::splat(0.008), black);
                dot(&mut m, vec3(0.040 * s, -0.004, 0.60), 0.011, vec3(2.8, 0.5, 0.5));
                for k in 0..20 {
                    let z = 0.48 - 0.055 * k as f32;
                    dot(&mut m, vec3(s * (0.028 - 0.0011 * k as f32), -0.030 + 0.0011 * k as f32, z), 0.0065, CYAN);
                }
                fin(&mut m, (vec3(0.0, 0.0, -0.68), 0.004, 0.02), (vec3(0.0, 0.055 * s, -0.75), 0.002, 0.015), vec3(0.25, 0.30, 0.36));
            }
        }
        Item::GlowEel => {
            // Leuchtbänder in zwei Farben, dazwischen dunkel
            let skin = |p: Vec3| { let b = ((p.z + 1.0) * 8.0).rem_euclid(2.0); if b < 0.7 { AQUA } else if (1.0..1.7).contains(&b) { vec3(0.6, 1.0, 2.8) } else { vec3(0.10, 0.16, 0.22) } };
            m.loft(&[(-0.95, 0.005, 0.014), (-0.60, 0.020, 0.040), (-0.10, 0.032, 0.050), (0.40, 0.040, 0.052), (0.72, 0.042, 0.050), (0.88, 0.032, 0.034), (0.95, 0.012, 0.014)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y)), 12, 10, &skin, 0.0);
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.032 * s, 0.018, 0.86), Vec3::splat(0.014), white);
                ball(&mut m, vec3(0.041 * s, 0.018, 0.864), Vec3::splat(0.008), black);
            }
        }
        Item::JellyBlue | Item::JellyPink | Item::JellyGreen => {
            let c = match i { Item::JellyBlue => vec3(0.55, 1.7, 3.0), Item::JellyPink => vec3(2.9, 0.9, 2.4), _ => vec3(0.7, 2.8, 1.4) };
            // Glocke mit leuchtenden Adern, der Saum am hellsten
            let skin = |p: Vec3| {
                let rib = (0.5 + 0.5 * (p.z.atan2(p.x) * 8.0).cos()).powi(2);
                c * (0.58 + 0.24 * rib + 0.34 * (1.0 - smooth(0.0, 0.09, p.y)))
            };
            m.loft(&[(0.0, 0.285), (0.04, 0.325), (0.12, 0.320), (0.21, 0.255), (0.28, 0.150), (0.315, 0.030)].map(|(y, r)| (Vec3::Y * y, r, r, r)), 3, 24, &skin, 0.0);
            for k in 0..16 {
                let d = Vec2::from_angle(k as f32 / 16.0 * TAU) * 0.30;
                dot(&mut m, vec3(d.x, -0.005, d.y), 0.020, c * 1.1);
            }
            for k in 0..4 {
                let d = Vec2::from_angle(k as f32 / 4.0 * TAU + 0.4) * 0.11;
                ball(&mut m, vec3(d.x, 0.245, d.y), vec3(0.060, 0.045, 0.060), vec3(3.0, 2.6, 2.9));
            }
        }
        Item::JellyTail => {
            const N: i32 = 12;
            for k in 0..8 {
                let d = Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.25;
                let long = 0.72 + 0.28 * unit(hash(k, 1, 4));
                for s in 0..N {
                    let p = |s: i32| { let u = s as f32 / N as f32; vec3(d.x * (1.0 - 0.45 * u) + 0.02 * (u * 9.0 + k as f32).sin(), d.y * (1.0 - 0.45 * u) + 0.02 * (u * 8.0 + k as f32).cos(), 0.5 - long * u) };
                    let u = s as f32 / N as f32;
                    m.rod(p(s), p(s + 1), 0.0075 * (1.0 - 0.6 * u), 0.0075 * (1.0 - 0.6 * (u + 0.08)), 4, vec3(1.3, 1.7, 2.4) * (1.0 - 0.3 * u), 0.0);
                }
            }
            for k in 0..3 {
                let d = Vec2::from_angle(k as f32 / 3.0 * TAU + 0.5) * 0.06;
                for s in 0..N {
                    let p = |s: i32| { let u = s as f32 / N as f32; vec3(d.x + 0.035 * (u * 14.0 + k as f32 * 2.0).sin(), d.y + 0.035 * (u * 12.0 + k as f32).cos(), 0.56 - 0.62 * u) };
                    m.rod(p(s), p(s + 1), 0.030 * (1.0 - 0.06 * s as f32), 0.030 * (1.0 - 0.06 * (s + 1) as f32), 5, vec3(2.0, 1.5, 2.4), 0.0);
                }
            }
        }
        Item::OctoHead => {
            let (skin, pale) = (vec3(0.72, 0.28, 0.20), vec3(0.88, 0.56, 0.42));
            m.blob(vec3(0.0, 0.0, 0.0), vec3(0.120, 0.075, 0.120), 0.03, 2, false, skin, 0.5, 3);
            m.blob(vec3(0.0, 0.085, 0.02), vec3(0.095, 0.085, 0.095), 0.03, 2, false, skin, 0.5, 4);
            // Mantelsack nach hinten oben, etwas warzig
            m.blob(vec3(0.0, 0.215, -0.095), vec3(0.135, 0.170, 0.150), 0.05, 3, false, skin * 0.95, 0.7, 7);
            m.rod(vec3(0.07, 0.08, -0.05), vec3(0.12, 0.05, -0.10), 0.028, 0.020, 8, pale, 0.1);
            for k in 0..18 {
                let (a, y) = (k as f32 * 2.4, 0.10 + 0.014 * k as f32);
                let r = (1.0 - ((y - 0.215) / 0.17f32).powi(2)).max(0.0).sqrt() * 0.145;
                let at = vec3(a.sin() * r, y, -0.095 + a.cos() * r * 1.05);
                dot(&mut m, at, 0.012, if k % 3 == 0 { vec3(0.5, 1.5, 2.8) } else { pale });
            }
            for s in [-1.0, 1.0] {
                // Augen mit waagerechter Pupille
                ball(&mut m, vec3(0.072 * s, 0.135, 0.070), Vec3::splat(0.040), skin * 1.1);
                ball(&mut m, vec3(0.088 * s, 0.140, 0.088), Vec3::splat(0.030), vec3(1.45, 1.10, 0.35));
                ball(&mut m, vec3(0.100 * s, 0.140, 0.106), vec3(0.018, 0.006, 0.014), black);
            }
        }
        Item::OctoArm => {
            let skin = |p: Vec3| if p.y > -0.012 { vec3(0.70, 0.27, 0.20) } else { vec3(0.90, 0.62, 0.50) };
            m.loft(&[(-0.60, 0.006), (-0.35, 0.018), (0.0, 0.032), (0.35, 0.048), (0.60, 0.062)].map(|(z, r)| (vec3(0.0, 0.0, z), r, r * 0.9, r * 0.7)), 7, 9, &skin, 0.4);
            for k in 0..20 {
                let z = 0.50 - 0.055 * k as f32;
                let r = 0.056 - 0.0024 * k as f32;
                for s in [-1.0, 1.0] {
                    m.blob(vec3(r * 0.42 * s, -r * 0.60, z + 0.012 * s), vec3(r * 0.24, r * 0.16, r * 0.24), 0.0, 1, false, vec3(0.98, 0.84, 0.76), 0.0, 3);
                }
                if k % 4 == 1 {
                    dot(&mut m, vec3(0.0, r * 0.82, z), r * 0.22, vec3(0.5, 1.5, 2.8));
                }
            }
        }
        Item::Motes => {
            for k in 0..44 {
                let (a, b) = (hash(k, 1, 51), hash(k, 2, 51));
                let at = vec3(unit(a) - 0.5, unit(a >> 10) - 0.5, unit(b) - 0.5) * 5.6;
                let c = [CYAN, AQUA, vec3(1.0, 1.6, 2.8)][(b >> 9) as usize % 3];
                m.blob(at, Vec3::splat(0.008 + 0.010 * unit(b >> 14)), 0.0, 0, true, c, 0.0, k);
            }
        }
        Item::Vent => {
            // Schwarzer Raucher: krumme Schlote aus Stein
            for (x, z, h, r) in [(0.0, 0.0, 1.7, 0.30), (0.42, 0.20, 1.0, 0.22), (-0.30, 0.34, 0.7, 0.20)] {
                let n = 6;
                for k in 0..n {
                    let p = |k: i32| { let u = k as f32 / n as f32; (vec3(x + 0.07 * (u * 7.0 + x * 9.0).sin(), h * u - 0.1, z + 0.06 * (u * 5.0).cos()), r * (1.0 - 0.5 * u) * (0.9 + 0.2 * unit(hash(k, 3, 8)))) };
                    let ((a, ra), (b, rb)) = (p(k), p(k + 1));
                    m.rod(a, b, ra, rb, 8, vec3(0.30, 0.27, 0.27) * (0.8 + 0.1 * (k % 3) as f32), 0.9);
                }
                m.disc(vec3(x + 0.07 * (7.0 + x * 9.0).sin(), h - 0.09, z + 0.06 * 5.0f32.cos()), Vec3::Y, r * 0.34, 8, vec3(2.6, 0.9, 0.25), 0.0);
            }
        }
        Item::TubeWorm => {
            // Röhrenwürmer mit rotem Federbusch
            for k in 0..9 {
                let d = Vec2::from_angle(k as f32 * 2.4) * (0.10 + 0.045 * k as f32);
                let h = 0.45 + 0.5 * unit(hash(k, 5, 9));
                let (a, b) = (vec3(d.x, -0.05, d.y), vec3(d.x * 1.25, h, d.y * 1.25));
                m.rod(a, b, 0.040, 0.032, 7, vec3(0.90, 0.88, 0.80), 0.1);
                for q in 0..5 {
                    let e = Vec2::from_angle(q as f32 * 1.26) * 0.05;
                    m.rod(b, b + vec3(e.x, 0.15, e.y), 0.016, 0.005, 4, vec3(1.9, 0.30, 0.22), 0.0);
                }
            }
        }
        Item::GlowCoral => coral(&mut m, Vec3::ZERO, Vec3::Y, 1, 1.0),
        Item::Clam => {
            for (s, tone) in [(1.0, 1.0), (-1.0, 0.85)] {
                // Zwei gewellte Schalen, die obere steht offen
                let turn = if s > 0.0 { Quat::from_rotation_x(-0.95) } else { Quat::IDENTITY };
                for k in 0..9 {
                    let a = (k as f32 - 4.0) * 0.34;
                    let tip = vec3(a.sin() * 0.62, 0.10 * s, a.cos() * 0.62 + 0.05);
                    let p = |v: Vec3| turn * v + Vec3::Y * 0.16;
                    m.rod(p(Vec3::Z * -0.05), p(tip), 0.05, 0.13, 7, vec3(0.62, 0.55, 0.70) * tone, 0.4);
                }
            }
            m.blob(vec3(0.0, 0.15, 0.24), vec3(0.36, 0.05, 0.26), 0.0, 2, false, vec3(1.2, 0.5, 0.9), 0.0, 3);
        }
        // Perle
        _ => m.blob(Vec3::ZERO, Vec3::splat(0.15), 0.0, 3, false, vec3(2.9, 2.8, 2.6), 0.0, 3),
    }
    m
}

/// Leuchtende Koralle oder Anemone auf einem Untergrund mit der Normalen `n`.
pub fn coral(m: &mut Model, at: Vec3, n: Vec3, k: i32, size: f32) {
    let c = [CYAN, ROSE, AQUA, vec3(2.8, 1.5, 0.4), vec3(1.3, 0.8, 2.9)][k.rem_euclid(5) as usize];
    let (u, dark) = (n.any_orthonormal_vector(), vec3(0.16, 0.16, 0.24));
    let v = n.cross(u);
    let arms = 5 + k.rem_euclid(5);
    for i in 0..arms {
        let q = hash(k, i, 61);
        let d = Vec2::from_angle(i as f32 / arms as f32 * TAU + unit(q));
        let lean = 0.25 + 0.6 * unit(q >> 8);
        let way = (n + (u * d.x + v * d.y) * lean).normalize();
        let l = size * (0.35 + 0.5 * unit(q >> 15));
        let foot = at + (u * d.x + v * d.y) * size * 0.08 - n * 0.04;
        if k % 2 == 0 {
            // Anemone: Arme mit hellen Spitzen
            m.rod(foot, foot + way * l * 0.8, size * 0.034, size * 0.022, 5, c * 0.38, 0.0);
            m.blob(foot + way * l * 0.85, Vec3::splat(size * 0.045), 0.0, 1, false, c, 0.0, i);
        } else {
            // Hutkoralle: dunkler Stiel, leuchtender Schirm
            m.rod(foot, foot + way * l * 0.7, size * 0.030, size * 0.022, 5, dark, 0.0);
            let top = foot + way * l * 0.7;
            m.rod(top, top + way * size * 0.07, size * 0.15, size * 0.05, 8, c * 0.9, 0.0);
            m.disc(top, -way, size * 0.15, 8, c * 0.6, 0.0);
        }
    }
}
