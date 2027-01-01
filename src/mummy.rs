//! Sarkophag in einer der Höhlen: Die Mumie läuft hinterher, bis jemand an der Bandage zieht.
//! Dann steht da nur noch ein Skelett, schämt sich und geht wieder hinein.

use crate::game::{Camera, DT, Game};
use crate::grotto::smooth;
use crate::mine::PIT;
use crate::models::{Item, Model};
use crate::player::{Gesture, Player};
use crate::sports::{Noise, Sports};
use crate::things::flat;
use crate::world::hash;
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Deckel auf, heraustreten, abwickeln, schämen, hineinsteigen (Sekunden)
const OPEN: f32 = 1.5;
const RISE: f32 = 1.2;
const PULL: f32 = 2.6;
const SHAME: f32 = 2.4;
const BACK: f32 = 1.2;
/// Tempo der Mumie und des verlegenen Skeletts; so nah kommt sie heran.
const SLOW: f32 = 2.0;
const HASTE: f32 = 3.4;
const CLOSE: f32 = 1.25;
/// Länge eines Glieds im Modell
const LIMB: f32 = 0.36;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Shut,
    Open,
    Rise,
    Follow,
    Pull,
    Shame,
    Home,
    Back,
    /// Wieder zu, für immer
    Done,
}

pub struct Tomb {
    /// Mitte des Sarkophags und Richtung in die Wand
    at: Vec2,
    dir: Vec2,
    pub phase: Phase,
    t: f32,
    pos: Vec2,
    face: Vec2,
    /// Spur der Figur, auf ihr läuft die Mumie hin und das Skelett zurück
    trail: Vec<Vec2>,
    next: usize,
    walk: f32,
    lid: f32,
    me: Vec2,
    hand: Vec3,
}

/// In welcher Höhle steht er: im Labyrinth (0) oder hinter dem Baumstumpf `n - 1`?
pub fn home(g: &Game) -> Option<usize> {
    let maze = crate::mine::hollow(g.world.seed).then_some(0);
    let all: Vec<usize> = maze.into_iter().chain((0..g.things.ledges.len()).map(|k| k + 1)).collect();
    (!all.is_empty()).then(|| all[hash(g.world.seed as i32, 41, 0x3a11) as usize % all.len()])
}

impl Tomb {
    pub fn new(at: Vec2, dir: Vec2, done: bool) -> Self {
        Tomb { at, dir, phase: if done { Phase::Done } else { Phase::Shut }, t: 0.0, pos: at, face: -dir, trail: Vec::new(), next: 0, walk: 0.0, lid: 0.0, me: at - dir * 9.0, hand: Vec3::ZERO }
    }

    /// Hindernis für die Figur
    pub fn block(&self) -> (Vec2, f32) {
        (self.at, 0.55)
    }

    /// Solange gezogen wird, steht die Figur still.
    pub fn busy(&self) -> bool {
        self.phase == Phase::Pull
    }

    fn front(&self) -> Vec2 {
        self.at - self.dir * 0.95
    }

    pub fn offer(&self) -> &'static str {
        let near = |p: Vec2, r: f32| self.me.distance(p) < r;
        match self.phase {
            Phase::Shut if near(self.at, 1.8) => "SARKOPHAG ÖFFNEN",
            Phase::Follow if near(self.pos, 1.9) => "AN DER BANDAGE ZIEHEN",
            Phase::Done if near(self.at, 1.6) => "ANKLOPFEN",
            _ => "",
        }
    }

    pub fn mark(&self) -> Option<Vec3> {
        (!self.offer().is_empty()).then(|| PIT + if self.phase == Phase::Follow { up3(self.pos, 2.0) } else { up3(self.at - self.dir * 0.3, 2.35) })
    }

    /// Solange es etwas zu sehen gibt, schaut die Kamera schräg an der Figur vorbei.
    pub fn frame(&self, rock: &crate::mine::Hollow, p: &Player, cam: &mut Camera) {
        if !matches!(self.phase, Phase::Open | Phase::Rise | Phase::Pull | Phase::Shame) {
            return;
        }
        let d = (self.pos - flat(p.pos - PIT)).normalize_or(p.face);
        // Auf die Seite, auf der hinter der Figur mehr Platz ist
        let room = |a: f32| {
            let back = -Vec2::from_angle(a).rotate(d);
            (1..=7).take_while(|k| rock.depth(flat(p.pos - PIT) + back * *k as f32 * 0.5) > 0.35).count()
        };
        let side = if room(0.75) >= room(-0.75) { 0.75 } else { -0.75 };
        let turn = (d.x.atan2(-d.y) + side - cam.yaw + PI).rem_euclid(TAU) - PI;
        cam.yaw += turn * (1.0 - (-2.6 * DT).exp());
    }

    fn go(&mut self, phase: Phase) {
        (self.phase, self.t) = (phase, 0.0);
    }

    /// Geht auf `to` zu; ist sie angekommen?
    fn toward(&mut self, to: Vec2, speed: f32) -> bool {
        let d = to - self.pos;
        let step = (speed * DT).min(d.length());
        if d.length() > 0.02 {
            let turn = self.face.angle_between(d);
            self.face = Vec2::from_angle(turn * (1.0 - (-9.0 * DT).exp())).rotate(self.face).normalize();
        }
        self.pos += d.normalize_or_zero() * step;
        self.walk += step;
        d.length() - step < 0.08
    }

    /// `q`: Ort der Figur in der Höhle, `press`: Aktion gerade gedrückt.
    pub fn step(&mut self, q: Vec2, press: bool, p: &mut Player, s: &mut Sports) {
        self.me = q;
        self.t += DT;
        let press = press && !self.offer().is_empty();
        let wide = matches!(self.phase, Phase::Open | Phase::Rise | Phase::Follow | Phase::Pull | Phase::Shame | Phase::Home) || (self.phase == Phase::Back && self.t < BACK);
        self.lid += (wide as i32 as f32 - self.lid).clamp(-DT / 0.9, DT / OPEN);
        match self.phase {
            Phase::Shut if press => {
                s.points += 10;
                s.noises.extend([Noise::Crack, Noise::Rustle]);
                s.message = Some(("KNAAARZ... DA DRIN BEWEGT SICH WAS! +10".to_string(), 2.6));
                self.go(Phase::Open);
            }
            Phase::Open if self.t >= OPEN => self.go(Phase::Rise),
            Phase::Rise => {
                // Wer direkt davorsteht, wird sanft zur Seite geschoben
                self.pos = self.at.lerp(self.front(), smooth(0.0, RISE, self.t));
                self.walk += 0.8 * DT;
                if self.t >= RISE {
                    self.trail = vec![self.front()];
                    self.next = 0;
                    s.message = Some(("DIE MUMIE LÄUFT DIR NACH! ZIEH AN DER BANDAGE.".to_string(), 3.6));
                    self.go(Phase::Follow);
                }
            }
            Phase::Follow => {
                if self.trail.last().is_none_or(|l| l.distance(q) > 0.25) {
                    self.trail.push(q);
                }
                if press {
                    s.noises.push(Noise::Rustle);
                    self.go(Phase::Pull);
                } else if self.pos.distance(q) > CLOSE {
                    let to = self.trail[self.next];
                    if self.toward(to, SLOW) && self.next + 1 < self.trail.len() {
                        self.next += 1;
                    }
                } else {
                    let turn = self.face.angle_between(q - self.pos);
                    self.face = Vec2::from_angle(turn * (1.0 - (-5.0 * DT).exp())).rotate(self.face).normalize();
                }
                if (self.t / 4.0) as i32 != ((self.t - DT) / 4.0) as i32 {
                    s.noises.push(Noise::Rustle);
                }
            }
            Phase::Pull => {
                p.face = (self.pos - q).normalize_or(p.face);
                p.gesture = Gesture::Tug(self.t);
                // Sie dreht sich wie ein Kreisel
                self.face = Vec2::from_angle(4.0 * TAU / PULL * DT).rotate(self.face).normalize();
                if (self.t / 0.4) as i32 != ((self.t - DT) / 0.4) as i32 {
                    s.noises.push(Noise::Rustle);
                }
                if self.t >= PULL {
                    self.face = (q - self.pos).normalize_or(self.face);
                    s.unwrapped = true;
                    s.points += 50;
                    s.noises.extend([Noise::Pop, Noise::Found]);
                    s.message = Some(("HUCH, NUR NOCH KNOCHEN! WIE PEINLICH... +50".to_string(), 3.6));
                    self.go(Phase::Shame);
                }
            }
            Phase::Shame if self.t >= SHAME => self.go(Phase::Home),
            Phase::Home => {
                let to = self.trail[self.next];
                if self.toward(to, HASTE) {
                    if self.next == 0 {
                        self.go(Phase::Back);
                    } else {
                        self.next -= 1;
                    }
                }
            }
            Phase::Back => {
                // Rückwärts hinein, damit der Deckel zugeht
                let k = smooth(0.0, BACK, self.t);
                self.pos = self.front().lerp(self.at, k);
                let turn = self.face.angle_between(-self.dir);
                self.face = Vec2::from_angle(turn * (1.0 - (-8.0 * DT).exp())).rotate(self.face).normalize();
                if self.t >= BACK && self.lid <= 0.0 {
                    s.noises.push(Noise::Crack);
                    self.go(Phase::Done);
                }
            }
            Phase::Done if press => {
                s.noises.push(Noise::Crack);
                s.message = Some(("BESETZT! ICH HABE NICHTS AN!".to_string(), 2.2));
            }
            _ => {}
        }
        self.hand = p.pos + up3(p.face * 0.42, 1.02) - PIT;
    }

    /// Wie weit ist die Bandage schon ab (0..1)?
    fn bare(&self) -> f32 {
        match self.phase {
            Phase::Pull => self.t / PULL,
            Phase::Shame | Phase::Home | Phase::Back | Phase::Done => 1.0,
            _ => 0.0,
        }
    }

    pub fn draw(&self, out: &mut Vec<(Item, Mat4)>) {
        let turn = Mat4::from_rotation_y(yaw(-self.dir));
        let chest = Mat4::from_translation(PIT + up3(self.at, 0.0)) * turn;
        out.push((Item::Tomb, chest));
        let k = self.lid * self.lid * (3.0 - 2.0 * self.lid);
        out.push((Item::TombLid, chest * Mat4::from_translation(vec3(-0.50, 0.0, 0.30)) * Mat4::from_rotation_y(-1.9 * k)));
        if self.lid <= 0.0 && matches!(self.phase, Phase::Shut | Phase::Done) {
            return;
        }
        self.body(out);
        if self.phase == Phase::Pull {
            self.ribbon(out);
        }
    }

    fn body(&self, out: &mut Vec<(Item, Mat4)>) {
        let bare = self.bare();
        let base = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw(self.face)), PIT + up3(self.pos, 0.03));
        let going = matches!(self.phase, Phase::Rise | Phase::Follow | Phase::Home);
        let shy = match self.phase {
            Phase::Shame => smooth(0.2, 0.8, self.t),
            Phase::Home | Phase::Back => 1.0,
            _ => 0.0,
        };
        // Schlurfen in kurzen, steifen Schritten, das Skelett trippelt
        let a = self.walk * if shy > 0.0 { 7.0 } else { 4.6 };
        let sway = if going { 0.07 * a.sin() } else { 0.0 };
        let shake = if self.phase == Phase::Shame { 0.012 * (self.t * 38.0).sin() * shy } else { 0.0 };
        let body = base * Mat4::from_translation(vec3(shake, -0.07 * shy, 0.0)) * Mat4::from_rotation_z(sway) * Mat4::from_rotation_x(0.22 * shy);
        let wrapped = |from: f32| bare < from;
        out.push((if wrapped(0.72) { Item::MummyTrunk } else { Item::Ribs }, body));
        let nod = Mat4::from_translation(vec3(0.0, 1.38, 0.02)) * Mat4::from_rotation_x(0.55 * shy + 0.06 * (a * 0.5).sin()) * Mat4::from_rotation_z(if shy > 0.0 { 0.18 } else { -1.4 * sway });
        out.push((if wrapped(0.92) { Item::MummyHead } else { Item::Skull }, body * nod));
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let w = (a + i as f32 * PI).sin();
            let lift = (a + i as f32 * PI).cos().max(0.0);
            let (stride, lift) = if going { (0.20 * w, 0.07 * lift) } else { (0.03 * s, 0.0) };
            let leg = if wrapped(if i == 0 { 0.22 } else { 0.34 }) { Item::MummyLimb } else { Item::BoneLimb };
            let foot = vec3(s * (0.11 - 0.05 * shy), 0.07 + lift, stride);
            let hip = body.transform_point3(vec3(s * 0.10, 0.80, 0.0));
            let foot = base.transform_point3(foot);
            let ahead = base.transform_vector3(Vec3::Z);
            limb(out, leg, hip, foot, 0.39, ahead + base.transform_vector3(Vec3::X) * -0.7 * s * shy);
            bone(out, leg, foot, foot + ahead * 0.17 - Vec3::Y * 0.03);
            // Arme: erst nach vorn gestreckt, dann verschämt vor Gesicht und Becken
            let arm = if wrapped(if i == 0 { 0.48 } else { 0.60 }) { Item::MummyLimb } else { Item::BoneLimb };
            let reach = vec3(s * 0.18, 1.20 + 0.04 * (a + s).sin(), 0.54);
            let spin = vec3(s * 0.56, 1.16, 0.10);
            let cover = if i == 0 { vec3(0.02, 1.44, 0.25) } else { vec3(0.02, 0.76, 0.25) };
            let out_k = if self.phase == Phase::Pull { smooth(0.0, 0.4, self.t) } else { 0.0 };
            // Im Sarkophag liegen die Arme an
            let rest = vec3(s * 0.23, 0.78, 0.08);
            let up = match self.phase {
                Phase::Open | Phase::Shut => 0.0,
                Phase::Rise => smooth(0.3, RISE, self.t),
                _ => 1.0,
            };
            let hand = rest.lerp(reach, up).lerp(spin, out_k).lerp(cover, shy);
            let (from, to) = (body.transform_point3(vec3(s * 0.21, 1.27, 0.0)), body.transform_point3(hand));
            let pole = body.transform_vector3(vec3(s * 0.8, -1.0, -0.1));
            let end = limb(out, arm, from, to, 0.30, pole);
            bone(out, arm, end.0, end.0 + end.1 * 0.11);
        }
    }

    /// Flatterndes Band von der Mumie zu den Händen der Figur.
    fn ribbon(&self, out: &mut Vec<(Item, Mat4)>) {
        let k = self.t / PULL;
        // Es löst sich von unten nach oben
        let from = up3(self.pos + (flat(self.hand) - self.pos).normalize_or(Vec2::X) * 0.20, 0.25 + 1.30 * k);
        let n = 14;
        let at = |i: i32| {
            let u = i as f32 / n as f32;
            let wave = 0.10 * (u * 9.0 - self.t * 16.0).sin() * (u * PI).sin();
            PIT + from.lerp(self.hand, u) + vec3(0.0, wave - 0.25 * u * (1.0 - u), 0.0)
        };
        (0..n).for_each(|i| bone(out, Item::Bandage, at(i), at(i + 1)));
        // Was schon abgewickelt ist, fällt in Schlaufen vor die Füße der Figur
        let heap = self.hand - Vec3::Y * 0.98;
        for i in 0..(k * 26.0) as i32 {
            let p = |i: i32| PIT + heap + up3(Vec2::from_angle(i as f32 * 1.1) * (0.14 + 0.05 * (i % 4) as f32), 0.03 + 0.006 * i as f32);
            bone(out, Item::Bandage, p(i), p(i + 1));
        }
    }
}

fn yaw(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

/// Ein Glied von `a` nach `b`.
pub fn bone(out: &mut Vec<(Item, Mat4)>, item: Item, a: Vec3, b: Vec3) {
    let d = b - a;
    out.push((item, Mat4::from_scale_rotation_translation(vec3(1.0, d.length().max(0.01) / LIMB, 1.0), Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)), a)));
}

/// Zwei gleich lange Glieder mit Gelenk, das nach `pole` zeigt; liefert Ende und Richtung.
pub fn limb(out: &mut Vec<(Item, Mat4)>, item: Item, a: Vec3, b: Vec3, l: f32, pole: Vec3) -> (Vec3, Vec3) {
    let way = (b - a).normalize_or(Vec3::NEG_Y);
    let far = (b - a).length().min(2.0 * l - 0.004);
    let bend = (pole - way * pole.dot(way)).normalize_or(Vec3::Z);
    let mid = a + way * far / 2.0 + bend * (l * l - far * far / 4.0).max(0.0).sqrt();
    let end = a + way * far;
    bone(out, item, a, mid);
    bone(out, item, mid, end);
    (end, (end - mid).normalize_or(way))
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (linen, seam) = (vec3(0.80, 0.74, 0.58), vec3(0.50, 0.43, 0.30));
    let ivory = vec3(0.90, 0.87, 0.76);
    let dark = vec3(0.05, 0.04, 0.06);
    // Gewickelte Lagen: abwechselnd hell und dunkel, leicht schräg
    let wrap = |m: &mut Model, a: Vec3, b: Vec3, r: (Vec3, Vec3), n: i32| {
        for k in 0..n {
            let (u, v) = (k as f32 / n as f32, (k as f32 + 0.86) / n as f32);
            let mid = a.lerp(b, (u + v) / 2.0);
            let size = r.0.lerp(r.1, (u + v) / 2.0);
            let h = (b - a).length() / n as f32;
            m.blob(mid, vec3(size.x, h * 0.72, size.z), 0.03, 2, false, linen * (0.88 + 0.12 * ((k * 5) % 3) as f32 / 2.0), 0.15, k);
            m.blob(a.lerp(b, v), vec3(size.x * 0.90, h * 0.25, size.z * 0.90), 0.0, 1, false, seam, 0.0, k);
        }
    };
    match i {
        Item::MummyTrunk => {
            wrap(&mut m, vec3(0.0, 0.74, 0.0), vec3(0.0, 1.06, 0.0), (vec3(0.19, 0.0, 0.14), vec3(0.17, 0.0, 0.13)), 4);
            wrap(&mut m, vec3(0.0, 1.05, 0.0), vec3(0.0, 1.36, 0.0), (vec3(0.19, 0.0, 0.14), vec3(0.23, 0.0, 0.14)), 4);
            m.rod(vec3(0.0, 1.30, 0.0), vec3(0.0, 1.44, 0.01), 0.10, 0.08, 8, linen * 0.9, 0.0);
            // Über Kreuz gewickelt, hinten hängt ein loses Ende
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.20 * s, 1.34, 0.06), vec3(-0.15 * s, 0.98, 0.145), 0.035, 0.035, 5, linen * 1.05, 0.0);
            }
            let tail = [vec3(0.06, 0.96, -0.14), vec3(0.09, 0.78, -0.22), vec3(0.06, 0.58, -0.25), vec3(0.11, 0.40, -0.31), vec3(0.08, 0.26, -0.30)];
            for q in tail.windows(2) {
                m.block((q[0] + q[1]) / 2.0, Vec3::X * 0.04, (q[1] - q[0]) * 0.55, Vec3::Z * 0.008, linen);
            }
        }
        Item::MummyHead => {
            wrap(&mut m, vec3(0.0, -0.02, 0.0), vec3(0.0, 0.27, 0.0), (vec3(0.125, 0.0, 0.135), vec3(0.115, 0.0, 0.125)), 5);
            m.blob(vec3(0.0, 0.25, 0.0), vec3(0.11, 0.06, 0.12), 0.0, 2, false, linen, 0.1, 2);
            // Schlitz mit leuchtenden Augen
            m.cuboid(vec3(0.0, 0.140, 0.120), vec3(0.098, 0.030, 0.030), dark);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.045 * s, 0.140, 0.150), vec3(0.021, 0.019, 0.010), 0.0, 1, false, vec3(2.8, 2.2, 0.5), 0.0, 1);
            }
            m.block(vec3(0.12, 0.02, 0.02), vec3(0.008, 0.0, 0.0), vec3(0.03, -0.10, 0.0), vec3(0.0, 0.0, 0.03), linen);
        }
        Item::MummyLimb => {
            wrap(&mut m, vec3(0.0, 0.0, 0.0), vec3(0.0, LIMB, 0.0), (vec3(0.072, 0.0, 0.072), vec3(0.062, 0.0, 0.062)), 5);
        }
        Item::Bandage => m.cuboid(vec3(0.0, LIMB / 2.0, 0.0), vec3(0.035, LIMB / 2.0, 0.006), linen * 1.05),
        Item::BoneLimb => {
            m.rod(Vec3::ZERO, Vec3::Y * LIMB, 0.026, 0.024, 7, ivory, 0.0);
            for y in [0.01, LIMB - 0.01] {
                for s in [-1.0, 1.0] {
                    m.blob(vec3(0.018 * s, y, 0.0), vec3(0.030, 0.030, 0.030), 0.0, 1, false, ivory * 0.97, 0.0, 1);
                }
            }
        }
        Item::Ribs => {
            for k in 0..9 {
                m.blob(vec3(0.0, 0.80 + 0.07 * k as f32, -0.05), vec3(0.036, 0.030, 0.036), 0.0, 1, false, ivory * 0.94, 0.0, k);
            }
            for k in 0..5 {
                // Rippenbögen von der Wirbelsäule zum Brustbein
                let (y, r) = (1.02 + 0.068 * k as f32, [0.135, 0.155, 0.165, 0.155, 0.125][k]);
                for s in [-1.0, 1.0] {
                    let p = |j: i32| { let a = -PI / 2.0 + j as f32 / 6.0 * PI; vec3(s * r * a.cos(), y - 0.035 * (j as f32 / 6.0), 0.02 + 0.105 * a.sin()) };
                    (0..6).for_each(|j| m.rod(p(j), p(j + 1), 0.016, 0.016, 5, ivory, 0.0));
                }
            }
            m.rod(vec3(0.0, 0.98, 0.125), vec3(0.0, 1.30, 0.115), 0.022, 0.026, 6, ivory, 0.0);
            m.rod(vec3(-0.21, 1.32, 0.0), vec3(0.21, 1.32, 0.0), 0.022, 0.022, 6, ivory, 0.0);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.085 * s, 0.82, -0.01), vec3(0.085, 0.070, 0.055), 0.0, 2, false, ivory * 0.96, 0.0, 1);
                m.blob(vec3(0.090 * s, 0.83, 0.035), vec3(0.036, 0.034, 0.022), 0.0, 1, false, dark, 0.0, 1);
            }
        }
        Item::Skull => {
            m.blob(vec3(0.0, 0.16, -0.01), vec3(0.120, 0.125, 0.135), 0.0, 3, false, ivory, 0.0, 1);
            m.blob(vec3(0.0, 0.055, 0.045), vec3(0.080, 0.065, 0.080), 0.0, 2, false, ivory * 0.97, 0.0, 1);
            m.block(vec3(0.0, 0.000, 0.055), vec3(0.060, 0.0, 0.0), vec3(0.0, 0.020, 0.0), vec3(0.0, 0.0, 0.058), ivory * 0.92);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.047 * s, 0.140, 0.100), vec3(0.034, 0.038, 0.030), 0.0, 2, false, dark, 0.0, 1);
                // Sogar die Wangenknochen werden rot
                m.blob(vec3(0.078 * s, 0.078, 0.078), vec3(0.026, 0.018, 0.022), 0.0, 1, false, vec3(1.00, 0.42, 0.42), 0.0, 1);
            }
            m.blob(vec3(0.0, 0.088, 0.120), vec3(0.013, 0.019, 0.012), 0.0, 1, false, dark, 0.0, 1);
            for k in -2..=2 {
                m.cuboid(vec3(0.019 * k as f32, 0.030, 0.116 - 0.004 * (k * k) as f32), vec3(0.003, 0.018, 0.006), dark);
            }
        }
        // Stehender Sarkophag mit Schulterform; vorn ist +Z
        _ => {
            let (gold, blue, red) = (vec3(0.86, 0.60, 0.16), vec3(0.10, 0.24, 0.56), vec3(0.62, 0.14, 0.12));
            // Halbe Breite in den Höhen
            let shape = [(0.0, 0.34), (0.30, 0.36), (1.10, 0.48), (1.50, 0.50), (1.66, 0.40), (1.76, 0.30), (2.02, 0.27), (2.14, 0.16)];
            let lid = i == Item::TombLid;
            // Der Deckel dreht sich um seine linke Kante
            let (x0, back, front) = if lid { (0.50, 0.0, 0.14) } else { (0.0, -0.34, 0.30) };
            for (k, q) in shape.windows(2).enumerate() {
                let (a, b) = (q[0], q[1]);
                let c = if k % 2 == 0 { gold } else { blue };
                for s in [-1.0, 1.0] {
                    m.plate([vec3(x0 + s * a.1, a.0, back), vec3(x0 + s * a.1, a.0, front), vec3(x0 + s * b.1, b.0, front), vec3(x0 + s * b.1, b.0, back)], vec3(x0, a.0, 0.0), c * 0.85);
                    if !lid {
                        // Innenwand
                        m.plate([vec3(s * (a.1 - 0.05), a.0, back), vec3(s * (a.1 - 0.05), a.0, front), vec3(s * (b.1 - 0.05), b.0, front), vec3(s * (b.1 - 0.05), b.0, back)], vec3(s * 9.0, a.0, 0.0), vec3(0.20, 0.13, 0.10));
                        m.plate([vec3(s * (a.1 - 0.05), a.0, front), vec3(s * a.1, a.0, front), vec3(s * b.1, b.0, front), vec3(s * (b.1 - 0.05), b.0, front)], Vec3::ZERO, gold);
                    }
                }
                let face = |z: f32, from: f32, c: Vec3, m: &mut Model| m.plate([vec3(x0 - a.1, a.0, z), vec3(x0 + a.1, a.0, z), vec3(x0 + b.1, b.0, z), vec3(x0 - b.1, b.0, z)], vec3(x0, a.0, from), c);
                face(back, 9.0 * if lid { 1.0 } else { -1.0 }, vec3(0.16, 0.10, 0.09), &mut m);
                if lid {
                    face(front, -9.0, if k < 2 { gold * 0.92 } else { gold }, &mut m);
                } else {
                    face(back - 0.01, 9.0, blue * 0.7, &mut m);
                }
            }
            let a = shape[7];
            m.plate([vec3(x0 - a.1, a.0, back), vec3(x0 + a.1, a.0, back), vec3(x0 + a.1, a.0, front), vec3(x0 - a.1, a.0, front)], Vec3::ZERO, gold);
            if lid {
                let z = front;
                // Kopftuch mit Streifen, Gesicht, Bart
                m.blob(vec3(x0, 1.88, z), vec3(0.24, 0.24, 0.10), 0.0, 2, false, gold, 0.0, 1);
                for k in 0..5 {
                    let y = 1.50 + 0.085 * k as f32;
                    for s in [-1.0, 1.0] {
                        m.cuboid(vec3(x0 + s * (0.215 - 0.008 * k as f32), y, z + 0.03), vec3(0.060, 0.022, 0.035), blue);
                        m.cuboid(vec3(x0 + s * (0.215 - 0.008 * k as f32), y + 0.043, z + 0.03), vec3(0.060, 0.021, 0.033), gold);
                    }
                }
                m.blob(vec3(x0, 1.84, z + 0.05), vec3(0.145, 0.175, 0.09), 0.0, 2, false, vec3(0.80, 0.50, 0.28), 0.0, 1);
                for s in [-1.0, 1.0] {
                    m.cuboid(vec3(x0 + 0.055 * s, 1.875, z + 0.135), vec3(0.034, 0.013, 0.008), dark);
                    m.cuboid(vec3(x0 + 0.055 * s, 1.915, z + 0.130), vec3(0.036, 0.007, 0.008), blue);
                }
                m.cuboid(vec3(x0, 1.765, z + 0.128), vec3(0.036, 0.008, 0.008), red);
                m.rod(vec3(x0, 1.70, z + 0.10), vec3(x0, 1.52, z + 0.12), 0.030, 0.038, 6, blue, 0.0);
                // Gekreuzte Arme mit Krummstab und Geißel
                for s in [-1.0, 1.0] {
                    m.rod(vec3(x0 + 0.33 * s, 1.34, z + 0.03), vec3(x0 - 0.12 * s, 1.20, z + 0.06), 0.055, 0.045, 7, vec3(0.80, 0.50, 0.28), 0.0);
                    m.rod(vec3(x0 - 0.12 * s, 1.08, z + 0.09), vec3(x0 - 0.20 * s, 1.46, z + 0.07), 0.018, 0.018, 5, if s > 0.0 { blue } else { red }, 0.0);
                }
                // Bänder und Zeichen bis zu den Füßen
                for k in 0..5 {
                    let y = 0.14 + 0.19 * k as f32;
                    let r = 0.30 + 0.022 * k as f32;
                    m.cuboid(vec3(x0, y, z), vec3(r, 0.020, 0.012), if k % 2 == 0 { blue } else { red });
                    for j in -2..=2 {
                        let q = vec3(x0 + 0.11 * j as f32, y + 0.095, z + 0.006);
                        m.cuboid(q, if (j + k) % 2 == 0 { vec3(0.014, 0.045, 0.008) } else { vec3(0.036, 0.014, 0.008) }, blue * 0.9);
                    }
                }
            } else {
                // Sockel
                m.cuboid(vec3(0.0, 0.02, -0.02), vec3(0.52, 0.05, 0.42), vec3(0.42, 0.38, 0.36));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;
    use crate::game::Pad;

    /// Öffnen, verfolgt werden, ziehen, zurück in den Sarkophag: im Labyrinth und in der Edelsteinhöhle.
    #[test]
    fn mummy_follows_and_is_ashamed() {
        for seed in 0..6 {
            for maze in [true, false] {
                let mut g = Game::new(seed);
                g.sports.unwrapped = false;
                if maze {
                    g.enter_mine(false);
                    g.mine.as_mut().unwrap().bury(false);
                } else {
                    g.geode = Some(crate::geode::Geode::new(seed, 0, &(0..crate::geode::GEMS).map(|k| (0, k)).collect::<Vec<_>>(), &mut g.player, &mut g.cam));
                    g.home = true;
                    g.geode.as_mut().unwrap().bury(false);
                }
                fn tomb(g: &Game) -> &Tomb {
                    g.mine.as_ref().and_then(|m| m.tomb.as_ref()).or_else(|| g.geode.as_ref()?.tomb.as_ref()).unwrap()
                }
                let name = format!("Welt {seed}, Labyrinth {maze}");
                let (at, dir) = (tomb(&g).at, tomb(&g).dir);
                g.player.pos = PIT + up3(at - dir * 1.3, 0.0);
                g.cam.yaw = (-dir.x).atan2(dir.y);
                let go = |g: &mut Game, n: i32, pad: Pad| (0..n).for_each(|_| g.step(&pad));
                go(&mut g, 4, Pad::default());
                assert_eq!(g.under().unwrap().offer(), "SARKOPHAG ÖFFNEN", "{name}");
                go(&mut g, 2, Pad { act: true, ..Default::default() });
                go(&mut g, 340, Pad::default());
                assert_eq!(tomb(&g).phase, Phase::Follow, "{name}");
                // Vom Sarkophag weg: Sie kommt hinterher, bleibt aber im Gang
                let away = -dir;
                for _ in 0..360 {
                    let yaw = away.x.atan2(-away.y);
                    g.cam.yaw = yaw;
                    go(&mut g, 1, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                }
                go(&mut g, 400, Pad::default());
                let (me, it) = (flat(g.player.pos - PIT), tomb(&g).pos);
                assert!(me.distance(at) > 2.2, "{name}: Figur kam nicht weg");
                assert!(me.distance(it) < CLOSE + 0.2 && it.distance(at) > 1.0, "{name}: Mumie bei {it}, Figur bei {me}");
                assert_eq!(g.under().unwrap().offer(), "AN DER BANDAGE ZIEHEN", "{name}");
                let had = g.sports.points;
                go(&mut g, 2, Pad { act: true, ..Default::default() });
                assert!(tomb(&g).busy());
                go(&mut g, 340, Pad::default());
                assert!(g.sports.unwrapped && g.sports.points == had + 50 && matches!(tomb(&g).phase, Phase::Shame), "{name}: {:?}", tomb(&g).phase);
                for _ in 0..120 * 15 {
                    go(&mut g, 1, Pad::default());
                }
                assert!(tomb(&g).phase == Phase::Done && tomb(&g).lid == 0.0 && tomb(&g).pos.distance(at) < 0.1, "{name}: {:?}", tomb(&g).phase);
            }
        }
    }

    /// Jede Welt mit Höhle hat genau einen Sarkophag, mal hier, mal dort.
    #[test]
    fn tombs_stand_in_different_caves() {
        let all: Vec<Option<usize>> = (0..12).map(|seed| home(&Game::new(seed))).collect();
        println!("{all:?}");
        assert!(all.iter().filter(|q| q.is_some()).count() >= 10, "{all:?}");
        assert!(all.contains(&Some(0)) && all.iter().flatten().any(|k| *k > 0), "{all:?}");
    }
}
