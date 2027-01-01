//! Ameisenhaufen mit Straße zu einem Obstbaum. Wer einen violetten Pilz isst, wird winzig und
//! kann den Bau von innen besuchen.

use crate::den::Glow;
use crate::fun::Fun;
use crate::fungus::Magic;
use crate::game::{Bit, Bits, Camera, DT, Game, Pad};
use crate::grotto::{Exit, Under};
use crate::mine::{Hollow, PIT, Tube, unit};
use crate::models::{Item, Model};
use crate::player::{Gesture, Player, State};
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{PropKind, WATER, World, hash, smooth};
use macroquad::math::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Größe der Figur nach dem violetten Pilz
pub const SMALL: f32 = 0.14;
/// Halbmesser und Höhe des Haufens
const R: f32 = 1.25;
const H: f32 = 0.95;
/// Abstand der Stützpunkte auf der Straße, Tempo und Länge der Ameisen
const STEP: f32 = 0.20;
const PACE: f32 = 0.34;
const ANT: f32 = 0.085;
const SWARM: i32 = 70;
/// So oft will die Königin gefüttert werden.
pub const MEALS: u32 = 3;
const EARTH: Vec3 = vec3(0.47, 0.33, 0.21);

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

pub struct Hill {
    pub pos: Vec3,
    /// Zum Baum hin; dort ist auch das Loch.
    pub dir: Vec2,
    pub tree: Vec3,
    /// Die Straße: Ort und Richtung vom Boden weg, am Ende den Stamm hinauf
    trail: Vec<(Vec3, Vec3)>,
}

fn dome(r: f32) -> f32 {
    H * (0.5 + 0.5 * (PI * (r / R).min(1.0)).cos())
}

impl Hill {
    /// Platz nahe einem Obstbaum, zu dem ein freier Weg führt.
    pub fn new(w: &World, taken: &[Vec3]) -> Option<Hill> {
        let trees: Vec<Vec3> = w.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Fruit).map(|p| p.pos).collect();
        let solid: Vec<(Vec2, f32)> = w.chunks.values().flat_map(|c| &c.props).filter(|p| !matches!(p.kind, PropKind::Grass | PropKind::Flower | PropKind::Gone) && !p.wet()).map(|p| (flat(p.pos), if p.kind == PropKind::Rock { 1.0 } else { 0.55 })).collect();
        let mut trees = trees;
        trees.sort_by(|a, b| flat(*a).length().total_cmp(&flat(*b).length()));
        // Rings um jeden Obstbaum suchen, der nächste am Start zuerst
        trees.iter().filter(|t| flat(**t).length() > 9.0).find_map(|t| {
            (0..8).flat_map(|k| (0..16).map(move |a| (4.5 + 1.3 * k as f32, a as f32 / 16.0 * TAU))).find_map(|(l, a)| {
                let q = flat(*t) + Vec2::from_angle(a + l) * l;
                if q.length() < 9.0 || !w.vacant(q, R) || taken.iter().any(|s| flat(*s).distance(q) < R + 3.5) {
                    return None;
                }
                w.level(q, R + 0.2).and_then(|pos| Self::pave(w, pos, *t, &solid))
            })
        })
    }

    fn pave(w: &World, pos: Vec3, tree: Vec3, solid: &[(Vec2, f32)]) -> Option<Hill> {
        let (a, b) = (flat(pos), flat(tree));
        let dir = (b - a).normalize();
        let (from, to) = (a + dir * (R + 0.02), b - dir * 0.34);
        let n = (from.distance(to) / STEP) as usize;
        let mut trail = Vec::new();
        for k in 0..=n {
            let u = k as f32 / n as f32;
            // Ameisen gehen nie schnurgerade
            let q = from.lerp(to, u) + dir.perp() * (u * PI).sin() * 0.45 * (u * 9.0 + pos.x).sin();
            let h = w.height(q.x, q.y);
            if h < WATER + 0.4 || (u < 0.95 && solid.iter().any(|(s, r)| s.distance(q) < *r && s.distance(b) > 0.1)) || w.cleared(q, false) {
                return None;
            }
            if trail.last().is_some_and(|l: &(Vec3, Vec3)| (l.0.y - h).abs() > 0.22) {
                return None;
            }
            trail.push((up3(q, h + 0.01), w.normal(q.x, q.y)));
        }
        let foot = trail.last()?.0;
        trail.extend((1..9).map(|k| (foot + Vec3::Y * STEP * k as f32, -up3(dir, 0.0))));
        Some(Hill { pos, dir, tree, trail })
    }

    /// Das Loch am Fuß des Haufens
    pub fn hole(&self) -> Vec3 {
        self.pos + up3(self.dir, 0.0) * (R - 0.10)
    }

    /// Hier wächst ein violetter Pilz.
    pub fn shroom(&self, w: &World) -> Vec3 {
        let q = flat(self.pos) + Vec2::from_angle(1.5).rotate(self.dir) * (R + 0.9);
        up3(q, w.height(q.x, q.y))
    }

    /// Nimmt Gras von Haufen und Straße.
    pub fn clear(&self, w: &mut World) {
        let spots = std::iter::once((self.pos, R + 0.4)).chain(self.trail.iter().filter(|t| t.1.y > 0.5 && flat(t.0 - self.tree).length() > 0.9).step_by(3).map(|t| (t.0, 0.42)));
        for (at, r) in spots {
            w.bald.push((flat(at), r));
            w.grub(at, r);
        }
    }

    pub fn build(&self) -> (Model, Mat4, f32) {
        let mut m = Model::default();
        const N: i32 = 26;
        let at = |i: i32, k: i32| {
            let r = R * i as f32 / 9.0;
            let b = if i == 0 || i == 9 { 0.0 } else { 0.035 * unit(hash(i, k.rem_euclid(N), 61)) };
            up3(Vec2::from_angle(k as f32 / N as f32 * TAU) * r, dome(r) + b - if i == 9 { 0.06 } else { 0.0 })
        };
        for (i, k) in (0..9).flat_map(|i| (0..N).map(move |k| (i, k))) {
            let h = hash(i, k, 62);
            m.plate([at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)], -Vec3::Y, EARTH * (0.72 + 0.5 * unit(h)));
        }
        // Kiefernnadeln und Krümel kreuz und quer
        for k in 0..260 {
            let h = hash(k, 3, 63);
            let q = Vec2::from_angle(unit(h) * TAU) * R * unit(h >> 7).sqrt() * 0.97;
            let p = up3(q, dome(q.length()) + 0.025);
            let d = Quat::from_rotation_y(unit(h >> 13) * TAU) * vec3(1.0, 0.0, 0.0);
            let slope = (dome((q + flat(d) * 0.05).length()) - dome((q - flat(d) * 0.05).length())) / 0.1;
            let d = (d + Vec3::Y * slope).normalize() * (0.05 + 0.06 * unit(h >> 17));
            m.rod(p - d, p + d, 0.006, 0.005, 4, [vec3(0.62, 0.42, 0.20), vec3(0.36, 0.24, 0.14), vec3(0.50, 0.52, 0.24)][(h >> 21) as usize % 3], 0.0);
        }
        // Eingang: dunkles Loch mit Steinchen ringsum
        m.disc(vec3(0.0, 0.10, R - 0.10), vec3(0.0, 0.35, 1.0).normalize(), 0.145, 14, vec3(0.03, 0.02, 0.02), 0.0);
        for k in 0..11 {
            let a = PI * (k as f32 / 10.0 * 1.2 - 0.1);
            m.blob(vec3(a.cos() * 0.165, 0.10 + a.sin() * 0.155, R - 0.11 - a.sin() * 0.05), Vec3::splat(0.036 + 0.014 * unit(hash(k, 4, 64))), 0.25, 1, true, EARTH * (0.9 + 0.5 * unit(hash(k, 5, 64))), 0.5, k);
        }
        (m, Mat4::from_rotation_translation(Quat::from_rotation_y(crate::drive::yaw_of(self.dir)), self.pos), 3.0)
    }

    /// Alle Ameisen auf Haufen und Straße
    fn draw(&self, time: f32, out: &mut Vec<(Item, Mat4)>) {
        let put = |out: &mut Vec<(Item, Mat4)>, p: Vec3, up: Vec3, d: Vec3, k: i32, load: bool| {
            let z = (d - up * d.dot(up)).normalize_or(Vec3::Z);
            let size = ANT * (0.85 + 0.3 * unit(hash(k, 6, 65)));
            let turn = Mat3::from_cols(up.cross(z), up, z);
            let m = Mat4::from_translation(p) * Mat4::from_mat3(turn) * Mat4::from_scale(Vec3::splat(size));
            out.push((if ((time * 11.0 + k as f32 * 0.37) as i32) % 2 == 0 { Item::Ant } else { Item::AntStep }, m));
            if load {
                let what = if k % 4 == 1 { Item::LeafBit } else { Item::AppleBit };
                out.push((what, m * Mat4::from_translation(vec3(0.0, 0.52, 0.42))));
            }
        };
        let long = (self.trail.len() - 1) as f32 * STEP;
        let n = (long * 5.5) as i32;
        for k in 0..n {
            // Hinweg rechts, Rückweg mit Beute links
            let back = k % 2 == 1;
            let s = (k as f32 / n as f32 * long + time * PACE * (0.94 + 0.12 * unit(hash(k, 7, 65)))).rem_euclid(long);
            let s = if back { long - s } else { s };
            let i = ((s / STEP) as usize).min(self.trail.len() - 2);
            let u = s / STEP - i as f32;
            let ((a, na), (b, nb)) = (self.trail[i], self.trail[i + 1]);
            let (d, up) = (if back { a - b } else { b - a }, na.lerp(nb, u).normalize());
            let wide = 0.055 + 0.05 * (time * 1.3 + k as f32).sin();
            put(out, a.lerp(b, u) + d.cross(up).normalize_or_zero() * wide, up, d, k, back && k % 6 != 3);
        }
        // Gewimmel auf dem Haufen: jede läuft ihre eigene Schleife
        for k in 0..SWARM {
            let (a, b, c) = (unit(hash(k, 1, 66)), unit(hash(k, 2, 66)), unit(hash(k, 3, 66)));
            let spot = |t: f32| {
                let t = t * (0.25 + 0.2 * b) + a * 40.0;
                Vec2::from_angle(a * TAU + 1.3 * (t * 0.7).sin() + 0.35 * (t * 2.3).cos()) * (0.10 + (R + 0.25) * (0.5 + 0.5 * (t * 0.9 + c * TAU).sin()).sqrt() * (0.5 + 0.5 * c))
            };
            let on = |q: Vec2| up3(q, dome(q.length()) + 0.030 * (q.length() < R) as i32 as f32);
            let (q, next) = (spot(time), spot(time + 0.1));
            let (e, f) = (on(q + vec2(0.04, 0.0)) - on(q - vec2(0.04, 0.0)), on(q + vec2(0.0, 0.04)) - on(q - vec2(0.0, 0.04)));
            put(out, self.pos + on(q), f.cross(e).normalize(), on(next) - on(q), k, k % 9 == 0);
        }
    }
}

// ---------- Draußen ----------

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if p.magic(Magic::Tiny) && p.state == State::Ground && things.hill.as_ref().is_some_and(|h| flat(h.hole() - p.pos).length() < 0.60) {
        out.insert(0, Offer::Fun(Fun::Nest));
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let h = g.things.hill.as_ref()?;
    let near = flat(h.pos - g.player.pos).length() < 2.6 && g.player.state == State::Ground && matches!(g.sports.act, Act::None);
    (near && g.player.trip.is_none() && !g.sports.nested).then_some("HIER WIMMELT ES! ABER FÜR DAS LOCH BIST DU VIEL ZU GROSS...")
}

pub fn update(g: &mut Game) {
    let Some(h) = &g.things.hill else { return };
    let p = &mut g.player;
    let off = flat(p.pos - h.pos);
    // Niemand trampelt über den Haufen
    let gap = R - 0.05 + 0.28 * p.size();
    if matches!(p.state, State::Ground | State::Air) && off.length() < gap && p.pos.y < h.pos.y + H + 0.3 {
        let q = flat(h.pos) + off.normalize_or(h.dir) * gap;
        (p.pos.x, p.pos.z) = (q.x, q.y);
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    if let Some(h) = g.things.hill.as_ref().filter(|h| h.pos.distance(g.cam.eye) < 32.0) {
        h.draw(g.time, out);
    }
}

// ---------- Im Bau ----------

/// Vorraum, Kreuzung, Vorratskammer, Kinderstube und Saal der Königin
const HALLS: [(Vec2, f32, f32); 5] = [(vec2(0.0, 2.6), 2.3, 3.4), (vec2(0.0, 10.0), 2.9, 3.9), (vec2(-9.0, 13.0), 3.7, 4.4), (vec2(9.0, 12.5), 3.7, 4.2), (vec2(0.5, 21.5), 5.0, 5.6)];
const GATE: (Vec2, Vec2) = (vec2(0.0, -2.0), vec2(0.0, -1.0));
/// Wege der Arbeiterinnen
const ROUTES: [&[Vec2]; 4] = [
    &[vec2(0.0, -2.4), vec2(0.0, 2.6), vec2(0.0, 10.0), vec2(-4.5, 11.6), vec2(-7.4, 11.6)],
    &[vec2(-7.6, 14.6), vec2(-4.5, 11.8), vec2(0.0, 10.0), vec2(4.5, 11.3), vec2(7.6, 11.0)],
    &[vec2(-8.0, 11.0), vec2(-4.5, 11.2), vec2(0.0, 10.6), vec2(0.2, 16.0), vec2(-1.8, 19.4)],
    &[vec2(8.4, 14.8), vec2(4.5, 11.0), vec2(0.0, 10.6), vec2(0.4, 16.0), vec2(2.9, 20.0)],
];
const QUEEN: Vec2 = vec2(0.5, 23.2);
const STORE: Vec2 = vec2(-10.4, 13.9);
const EGGS: Vec2 = vec2(10.4, 13.4);

struct Worker {
    route: usize,
    s: f32,
    v: f32,
    /// Ausgewichen zur Seite
    off: Vec2,
    pos: Vec2,
    dir: Vec2,
    back: bool,
}

pub struct Nest {
    rock: Hollow,
    ants: Vec<Worker>,
    carry: bool,
    meals: u32,
    now: bool,
    held: bool,
    happy: f32,
    /// Über dem Kopf der Figur
    hand: Vec3,
    t: f32,
}

fn rock() -> Hollow {
    let mut tubes: Vec<Tube> = HALLS.iter().map(|(a, r, h)| Tube { a: *a, b: *a, r: *r, h: *h }).collect();
    let pipe = |a: Vec2, b: Vec2| Tube { a, b, r: 1.65, h: 2.9 };
    tubes.extend([pipe(GATE.0, HALLS[0].0), pipe(HALLS[0].0, HALLS[1].0), pipe(HALLS[1].0, HALLS[2].0), pipe(HALLS[1].0, HALLS[3].0), pipe(HALLS[1].0, HALLS[4].0)]);
    Hollow { seed: 77, tubes }
}

fn long(route: &[Vec2]) -> f32 {
    route.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn along(route: &[Vec2], mut s: f32) -> (Vec2, Vec2) {
    for w in route.windows(2) {
        let l = w[0].distance(w[1]);
        if s <= l {
            return (w[0].lerp(w[1], s / l), (w[1] - w[0]) / l);
        }
        s -= l;
    }
    let n = route.len();
    (route[n - 1], (route[n - 1] - route[n - 2]).normalize())
}

impl Nest {
    pub fn new(p: &mut Player, cam: &mut Camera, meals: u32) -> Self {
        let ants = (0..26).map(|k| {
            let h = hash(k, 2, 67);
            let route = k as usize % ROUTES.len();
            Worker { route, s: unit(h) * long(ROUTES[route]), v: 1.3 + 0.7 * unit(h >> 8), off: Vec2::ZERO, pos: Vec2::ZERO, dir: Vec2::Y, back: k % 8 >= 4 }
        }).collect();
        let n = Nest { rock: rock(), ants, carry: false, meals, now: false, held: true, happy: 0.0, hand: PIT, t: 0.0 };
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.vel) = (None, 0.0, false, false, false, Vec3::ZERO);
        p.enter(State::Ground);
        p.tour = None;
        n.put(p, cam, GATE.0 - GATE.1 * 1.9, -GATE.1);
        n
    }

    /// Stellt die Figur irgendwo in den Bau, auch für Prüfbilder.
    pub fn put(&self, p: &mut Player, cam: &mut Camera, at: Vec2, d: Vec2) {
        (p.pos, p.face) = (PIT + up3(at, 0.0), d);
        (cam.yaw, cam.pitch) = (d.x.atan2(-d.y), 0.22);
        cam.focus = p.pos + Vec3::Y * 1.2;
        cam.eye = cam.focus - up3(d, -0.3) * 1.2;
    }

    /// Ort der Kammer `k`
    pub fn hall(k: usize) -> Vec2 {
        HALLS[k].0
    }

    /// Was gerade zu tun ist: hier etwas holen oder abgeben
    fn goal(&self) -> (Vec2, f32) {
        if self.carry { (QUEEN, 3.8) } else { (STORE, 3.0) }
    }
}

impl Under for Nest {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.t += DT;
        self.happy = (self.happy - DT).max(0.0);
        // Den Krümel trägt man wie eine Ameise über dem Kopf
        p.gesture = if self.carry { Gesture::Grab } else { Gesture::None };
        p.lean = Vec2::ZERO;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.5, 0.9);
        cam.fov = 1.05;
        let q = self.rock.stroll(&[(QUEEN, 1.55), (QUEEN + vec2(0.0, 1.6), 1.6), (STORE, 1.35), (EGGS, 1.25)], p, cam, pad);
        self.hand = p.pos + Vec3::Y * 1.72 + up3(p.face, 0.0) * 0.08;
        for a in &mut self.ants {
            let route = ROUTES[a.route];
            a.s += a.v * DT * if a.back { -1.0 } else { 1.0 };
            if a.s <= 0.0 || a.s >= long(route) {
                (a.back, a.s) = (!a.back, a.s.clamp(0.0, long(route)));
            }
            let (at, d) = along(route, a.s);
            let d = if a.back { -d } else { d };
            // Rechts halten und der Figur ausweichen
            let lane = at + d.perp() * 0.60;
            let away = lane + a.off - q;
            let want = if away.length() < 1.15 { d.perp() * if d.perp().dot(away) < 0.0 { -0.95 } else { 0.55 } } else { Vec2::ZERO };
            a.off += (want - a.off) * (5.0 * DT).min(1.0);
            let mut spot = lane + a.off;
            let deep = self.rock.depth(spot);
            if deep < 0.45 {
                spot += self.rock.inward(spot) * (0.45 - deep);
            }
            a.pos += (spot - a.pos) * if a.pos == Vec2::ZERO { 1.0 } else { (9.0 * DT).min(1.0) };
            let turn = a.dir.angle_between(d);
            a.dir = Vec2::from_angle(turn * (6.0 * DT).min(1.0)).rotate(a.dir).normalize();
        }
        let (at, r) = self.goal();
        self.now = at.distance(q) < r && self.meals < MEALS;
        if self.now && press {
            self.now = false;
            p.face = (at - q).normalize_or(p.face);
            if self.carry {
                self.carry = false;
                self.meals += 1;
                self.happy = 2.5;
                s.fed = self.meals;
                let all = self.meals == MEALS;
                s.points += if all { 60 } else { 10 };
                s.noises.push(if all { Noise::Found } else { Noise::Squeak });
                s.message = Some((if all { "DIE KÖNIGIN IST SATT. DU BIST JETZT EHRENAMEISE! +60".to_string() } else { format!("MAMPF! KRÜMEL {} VON {MEALS} FÜR DIE KÖNIGIN. +10", self.meals) }, 3.0));
                for i in 0..16 {
                    let h = hash(i, 3, 68);
                    bits.push(Bit { pos: PIT + up3(QUEEN - vec2(0.0, 1.5), 1.2), vel: vec3(unit(h) - 0.5, 0.8 + unit(h >> 8), unit(h >> 16) - 0.5) * 2.4, life: 0.9, kind: Bits::Party });
                }
            } else {
                self.carry = true;
                s.noises.push(Noise::Rustle);
                s.message = Some(("EIN KRÜMEL, SO GROSS WIE DU! BRING IHN DER KÖNIGIN.".to_string(), 3.0));
            }
        }
        self.rock.film(p, cam, pad);
        let out = |e: Vec3| (flat(e - PIT) - GATE.0).dot(GATE.1) - 0.25;
        let (near, far) = (out(cam.focus), out(cam.eye));
        if far > 0.0 && far > near {
            cam.eye = cam.focus.lerp(cam.eye, (-near / (far - near)).clamp(0.05, 1.0));
        }
        ((q - GATE.0).dot(GATE.1) > -0.75 && GATE.0.distance(q) < 1.8).then_some(Exit::Nest)
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        match (self.now, self.carry) { (false, _) => "", (_, true) => "KÖNIGIN FÜTTERN", _ => "KRÜMEL AUFHEBEN" }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        (0.42, vec3(0.44, 0.36, 0.26))
    }

    fn mark(&self) -> Option<Vec3> {
        self.now.then(|| PIT + up3(self.goal().0, if self.carry { 2.7 } else { 2.2 }))
    }

    fn shadow(&self) -> Option<f32> {
        Some(PIT.y + 0.07)
    }

    fn frames(&self, _: f32) -> Vec<(usize, Mat4)> {
        (0..2).map(|k| (k, Mat4::from_translation(PIT))).collect()
    }

    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        let mirror = Mat4::from_scale(vec3(-1.0, 1.0, 1.0));
        let ant = |out: &mut Vec<(Item, Mat4)>, m: Mat4, step: f32| {
            out.push((Item::AntBody, m * Mat4::from_translation(Vec3::Y * 0.012 * (step * 2.0).sin())));
            // Zwei Dreibeine im Wechsel
            for (flip, s) in [(Mat4::IDENTITY, 0.0), (mirror, PI)] {
                out.push((Item::AntLegs, m * Mat4::from_translation(vec3(0.0, 0.035 * (step + s).cos().max(0.0), 0.07 * (step + s).sin())) * flip));
            }
        };
        for (k, a) in self.ants.iter().enumerate() {
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(a.dir.x.atan2(a.dir.y)), PIT + up3(a.pos, 0.05)) * Mat4::from_scale(Vec3::splat(1.25 + 0.25 * unit(hash(k as i32, 9, 67))));
            ant(&mut out, m, time * 11.0 + k as f32);
            let load = match (a.route, a.back) { (0, false) => Some(Item::AppleBit), (1, false) => Some(Item::AppleBit), (2, false) => Some(Item::LeafBit), (3, true) => Some(Item::Larva), _ => None };
            if let Some(i) = load {
                out.push((i, m * Mat4::from_translation(vec3(0.0, 0.50, 0.42))));
            }
        }
        // Manche krabbeln kopfüber an der Decke
        for k in 0..12 {
            let (mid, r, _) = HALLS[1 + k as usize % 4];
            let a = time * (0.22 + 0.03 * k as f32) * if k % 2 == 0 { 1.0 } else { -1.0 } + k as f32 * 2.1;
            let on = |a: f32| { let q = mid + Vec2::from_angle(a) * r * (0.50 + 0.10 * (a * 3.0).sin()); PIT + up3(q, self.rock.high(q) - 0.02) };
            let (p, d) = (on(a), on(a + if k % 2 == 0 { 0.05 } else { -0.05 }));
            let z = (d - p).normalize();
            let up = (-Vec3::Y + z * z.y).normalize();
            ant(&mut out, Mat4::from_translation(p) * Mat4::from_mat3(Mat3::from_cols(up.cross(z), up, z)), time * 9.0 + k as f32);
        }
        // Die Königin atmet schwer, freut sich über Futter und wird umsorgt
        let joy = smooth(0.0, 0.5, self.happy);
        let m = PIT + up3(QUEEN, 0.06 + 0.10 * joy * (time * 9.0).sin().abs());
        let breath = 1.0 + 0.025 * (time * 1.7).sin();
        out.push((Item::AntQueen, Mat4::from_scale_rotation_translation(vec3(breath, breath, 1.0), Quat::from_rotation_y(PI + 0.08 * (time * 0.8).sin()), m)));
        for k in 0..4 {
            let d = Vec2::from_angle(0.5 + k as f32 * 0.72 + if k > 1 { 0.55 } else { 0.0 }) * vec2(2.6, 2.9);
            let at = QUEEN + vec2(d.x, d.y * 0.9);
            ant(&mut out, Mat4::from_rotation_translation(Quat::from_rotation_y((-d.x).atan2(-d.y) + 0.15 * (time * 3.0 + k as f32).sin()), PIT + up3(at, 0.05)), (time * 2.0 + k as f32).sin() * 2.0);
        }
        // Larven winden sich
        for k in 0..11 {
            let d = Vec2::from_angle(k as f32 * 2.4) * (0.25 + 0.30 * k as f32).sqrt() * 0.95;
            let y = 0.62 * (1.0 - d.length() / 1.9).max(0.0) + 0.18;
            out.push((Item::Larva, Mat4::from_translation(PIT + up3(EGGS + d, y)) * Mat4::from_rotation_y(k as f32 * 1.9 + 0.2 * (time * 2.5 + k as f32).sin()) * Mat4::from_rotation_x(0.14 * (time * 3.1 + k as f32 * 1.7).sin()) * Mat4::from_scale(Vec3::splat(1.7))));
        }
        if self.carry {
            out.push((Item::AppleBit, Mat4::from_translation(self.hand) * Mat4::from_scale(Vec3::splat(1.7))));
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        let (d3, side) = (up3(GATE.1, 0.0), up3(GATE.1.perp(), 0.0));
        let mut out = Vec::new();
        for (r, l, sun) in [(2.1, 0.55, false), (0.9, 0.50, true)] {
            let mid = PIT + up3(GATE.0, 1.2) + d3 * l;
            let p = |k: f32| { let a = Vec2::from_angle(k / 16.0 * TAU) * r; mid + side * a.x + Vec3::Y * a.y };
            out.extend((0..8).map(|k| 2.0 * k as f32).map(|k| ([mid, p(k), p(k + 1.0), p(k + 2.0)], if sun { Glow::Sun } else { Glow::Sky }, 1.1)));
        }
        out
    }
}

/// Erdwände mit Wurzeln, dazu Vorräte, Eier und leuchtende Tropfen Honigtau.
pub fn parts() -> Vec<Model> {
    let rock = rock();
    let (mut m, _) = rock.shell();
    for v in &mut m.v {
        // Aus Fels wird warme Erde
        let k = (v.color.x + v.color.y + v.color.z) / 3.0;
        v.color = vec3(0.96, 0.72, 0.50) * k * 1.05;
    }
    let mut lights = Model::default();
    let (lo, hi) = rock.bounds();
    for k in 0..900 {
        let h = hash(k, 1, 69);
        let q = lo + (hi - lo) * vec2(unit(h), unit(hash(k, 2, 69)));
        let d = rock.depth(q);
        if !(0.25..0.9).contains(&d) || q.distance(GATE.0) < 2.5 {
            continue;
        }
        let y = rock.high(q);
        let n = up3(rock.inward(q), -0.5).normalize();
        if k % 3 == 0 {
            // Honigtau hängt in Tropfen an der Wand
            lights.blob(up3(q, y) + n * 0.04, vec3(0.07, 0.10, 0.07) * (0.7 + 0.6 * unit(h >> 9)), 0.0, 1, false, vec3(2.3, 1.35, 0.35), 0.0, k);
        } else if k % 3 == 1 {
            let (a, side) = (up3(q, y) - n * 0.1, n.any_orthonormal_vector());
            let b = a + n * 0.28 + side * 0.5;
            m.rod(a, b, 0.045, 0.035, 6, vec3(0.62, 0.47, 0.30), 0.4);
            m.rod(b, b + side * 0.5 - n * 0.35, 0.035, 0.015, 6, vec3(0.62, 0.47, 0.30), 0.4);
        } else {
            m.blob(up3(q, 0.04), vec3(0.16, 0.10, 0.14) * (0.6 + unit(h >> 9)), 0.3, 1, true, EARTH * (0.8 + 0.5 * unit(h >> 14)), 0.6, k);
        }
    }
    // Vorräte: Apfelstücke, Körner und Blattschnipsel
    for k in 0..46 {
        let h = hash(k, 3, 69);
        let d = Vec2::from_angle(k as f32 * 2.4) * 1.25 * (k as f32 / 46.0).sqrt();
        let p = up3(STORE + d, 0.12 + 1.15 * (1.0 - d.length() / 1.3).max(0.0) * unit(h >> 3).max(0.55));
        match k % 3 {
            0 => m.append(&model(Item::AppleBit), Mat4::from_scale_rotation_translation(Vec3::splat(1.6), Quat::from_rotation_y(k as f32) * Quat::from_rotation_x(k as f32 * 0.7), p)),
            1 => m.blob(p, vec3(0.15, 0.11, 0.24), 0.05, 2, false, vec3(0.90, 0.70, 0.34), 0.2, k),
            _ => m.append(&model(Item::LeafBit), Mat4::from_scale_rotation_translation(Vec3::splat(1.5), Quat::from_rotation_y(k as f32 * 1.3), p)),
        }
    }
    for k in 0..60 {
        let d = Vec2::from_angle(k as f32 * 2.4) * 1.15 * (k as f32 / 60.0).sqrt();
        m.blob(up3(EGGS + d, 0.10 + 0.5 * (1.0 - d.length() / 1.2)), vec3(0.11, 0.10, 0.17), 0.0, 1, false, vec3(0.96, 0.93, 0.84), 0.1, k);
    }
    // Blätterbett der Königin
    for k in 0..26 {
        let d = Vec2::from_angle(k as f32 * 2.4) * vec2(1.9, 2.6) * (k as f32 / 26.0).sqrt();
        m.append(&model(Item::LeafBit), Mat4::from_scale_rotation_translation(vec3(3.2, 0.6, 3.2), Quat::from_rotation_y(k as f32), up3(QUEEN + d + vec2(0.0, 0.8), 0.05)));
    }
    vec![m, lights]
}

// ---------- Körper ----------

/// Eine Ameise ist eine Einheit lang, +Z ist vorn, die Füße stehen auf y = 0.
fn body(m: &mut Model, c: Vec3, queen: bool) {
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 2, false, c, 0.35, 12);
    let black = vec3(0.04, 0.03, 0.04);
    ball(m, vec3(0.0, 0.27, 0.36), vec3(0.105, 0.095, 0.115), c);
    m.rod(vec3(0.0, 0.26, 0.28), vec3(0.0, 0.25, 0.20), 0.030, 0.035, 7, c, 0.1);
    ball(m, vec3(0.0, 0.26, 0.10), vec3(0.080, 0.085, 0.14), c);
    ball(m, vec3(0.0, 0.25, -0.07), vec3(0.030, 0.050, 0.030), c);
    if !queen {
        // Hinterleib mit matten Ringen
        m.loft(&[(-0.50, 0.012, 0.012), (-0.44, 0.070, 0.066), (-0.34, 0.118, 0.110), (-0.22, 0.125, 0.115), (-0.13, 0.060, 0.055), (-0.10, 0.018, 0.018)].map(|(z, x, y)| (vec3(0.0, 0.27, z), x, y, y)), 4, 14, &|p| if (p.z * 11.0).rem_euclid(1.0) < 0.25 { c * 1.45 } else { c }, 0.35);
    }
    for s in [-1.0, 1.0] {
        ball(m, vec3(0.085 * s, 0.295, 0.395), vec3(0.024, 0.030, 0.030), black);
        ball(m, vec3(0.098 * s, 0.308, 0.410), Vec3::splat(0.009), vec3(1.0, 1.0, 1.0));
        // Geknickte Fühler und Zangen
        let knee = vec3(0.105 * s, 0.420, 0.520);
        m.rod(vec3(0.040 * s, 0.330, 0.440), knee, 0.012, 0.011, 6, c, 0.0);
        m.rod(knee, vec3(0.150 * s, 0.350, 0.690), 0.011, 0.014, 6, c, 0.0);
        m.rod(vec3(0.045 * s, 0.225, 0.450), vec3(0.055 * s, 0.215, 0.515), 0.018, 0.013, 6, c * 1.5, 0.0);
        m.rod(vec3(0.055 * s, 0.215, 0.515), vec3(0.012 * s, 0.215, 0.545), 0.013, 0.004, 6, c * 1.5, 0.0);
    }
}

fn leg(m: &mut Model, s: f32, z: f32, out: f32, c: Vec3) {
    let (a, b, e) = (vec3(0.06 * s, 0.22, 0.10 + z * 0.25), vec3(0.24 * s, 0.37, 0.10 + z * 0.75), vec3(out * s, 0.03, 0.10 + z * 1.25));
    m.rod(a, b, 0.020, 0.016, 6, c, 0.0);
    m.rod(b, e, 0.016, 0.009, 6, c * 0.9, 0.0);
    m.rod(e, e + vec3(0.05 * s, -0.025, z.signum() * 0.02), 0.009, 0.006, 5, c * 0.9, 0.0);
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let c = vec3(0.40, 0.17, 0.10);
    match i {
        Item::Ant | Item::AntStep => {
            body(&mut m, c, false);
            let k = if i == Item::Ant { 0.07 } else { -0.07 };
            for (n, (s, z)) in [(1.0, 0.28), (-1.0, 0.0), (1.0, -0.30), (-1.0, 0.28), (1.0, 0.0), (-1.0, -0.30)].into_iter().enumerate() {
                leg(&mut m, s, z + if n < 3 { k } else { -k }, 0.40, c);
            }
        }
        Item::AntBody => body(&mut m, c, false),
        Item::AntLegs => [(1.0, 0.28), (-1.0, 0.0), (1.0, -0.30)].into_iter().for_each(|(s, z)| leg(&mut m, s, z, 0.40, c)),
        Item::AntQueen => {
            let (mut q, c) = (Model::default(), vec3(0.46, 0.20, 0.12));
            body(&mut q, c, true);
            for (s, z) in [(1.0, 0.28), (-1.0, 0.28), (1.0, 0.0), (-1.0, 0.0), (1.0, -0.22), (-1.0, -0.22)] {
                leg(&mut q, s, z, 0.42, c);
            }
            m.append(&q, Mat4::from_translation(Vec3::Z * 0.55) * Mat4::from_scale(Vec3::splat(2.7)));
            // Riesiger heller Hinterleib mit dunklen Platten
            m.loft(&[(-3.10, 0.05, 0.05), (-2.85, 0.45, 0.42), (-2.2, 0.90, 0.85), (-1.3, 1.02, 0.98), (-0.5, 0.80, 0.72), (0.10, 0.34, 0.30), (0.34, 0.08, 0.08)].map(|(z, x, y)| (vec3(0.0, 0.95, z), x, y, f32::min(y, 0.90))), 6, 22, &|p| if p.y > 1.25 && (p.z * 1.9).rem_euclid(1.0) < 0.42 { c } else { vec3(0.93, 0.76, 0.52) }, 0.4);
            // Krone aus Blütenblättern
            for k in 0..7 {
                let a = Vec2::from_angle(k as f32 / 7.0 * TAU) * 0.17;
                let at = vec3(a.x, 0.98, 1.50 + a.y);
                m.rod(at, at + vec3(a.x * 0.35, 0.24, a.y * 0.35), 0.055, 0.012, 6, vec3(1.0, 0.80, 0.22), 0.2);
            }
        }
        Item::Larva => m.loft(&[(-0.14, 0.010, 0.010), (-0.11, 0.050, 0.050), (-0.03, 0.070, 0.066), (0.05, 0.062, 0.058), (0.11, 0.040, 0.040), (0.15, 0.010, 0.010)].map(|(z, x, y)| (vec3(0.0, 3.0 * z * z, z), x, y, y)), 4, 10, &|p| vec3(0.97, 0.93, 0.80) * if (p.z * 26.0).rem_euclid(1.0) < 0.25 { 0.86 } else { 1.0 }, 0.3),
        Item::AppleBit => {
            m.blob(Vec3::ZERO, vec3(0.19, 0.14, 0.16), 0.22, 1, true, vec3(0.98, 0.92, 0.70), 0.3, 5);
            m.blob(vec3(0.0, 0.060, 0.0), vec3(0.17, 0.10, 0.14), 0.15, 1, true, vec3(0.88, 0.20, 0.16), 0.2, 6);
        }
        _ => {
            // Blattschnipsel
            let (g, t) = (vec3(0.38, 0.66, 0.24), 0.012);
            m.gem(Vec3::ZERO, Vec3::Z * 0.24, Vec3::Y * t, Vec3::X * 0.15, g);
            m.gem(vec3(0.05, 0.01, -0.06), vec3(0.16, 0.0, -0.06), Vec3::Y * t, vec3(0.05, 0.0, 0.12), g * 0.85);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Fast jede Welt hat einen Haufen, dessen Straße trocken und frei bis an einen Obstbaum führt.
    #[test]
    fn trails_lead_to_a_fruit_tree() {
        let mut met = 0;
        for seed in 0..14 {
            let g = Game::new(seed);
            let Some(h) = &g.things.hill else { println!("Welt {seed}: kein Ameisenhaufen"); continue };
            met += 1;
            println!("Welt {seed}: Haufen {:.0} m vom Start, Straße {:.1} m", flat(h.pos).length(), h.trail.len() as f32 * STEP);
            assert!(g.world.chunks.values().flat_map(|c| &c.props).any(|p| p.kind == PropKind::Fruit && p.pos == h.tree), "Welt {seed}: Baum fehlt");
            assert!(flat(h.trail.last().unwrap().0 - h.tree).length() < 0.5 && flat(h.trail[0].0 - h.hole()).length() < 0.3);
            assert!(h.trail.iter().filter(|t| t.1.y > 0.5).all(|t| (t.0.y - g.world.height(t.0.x, t.0.z)).abs() < 0.05 && t.0.y > WATER));
            assert!(g.things.fungi.iter().any(|f| f.kind == Magic::Tiny && f.pos.distance(h.pos) < 3.0));
            let mut out = Vec::new();
            h.draw(3.0, &mut out);
            assert!(out.len() > 100);
        }
        assert!(met >= 11, "nur {met} Haufen");
    }

    /// Pilz essen, schrumpfen, in den Bau, die Königin dreimal füttern und winzig wieder hinaus.
    #[test]
    fn shrink_and_visit_the_queen() {
        let mut g = (0..14).map(Game::new).find(|g| g.things.hill.is_some()).expect("Haufen");
        g.home = false;
        let (at, hole, d) = { let h = g.things.hill.as_ref().unwrap(); (h.shroom(&g.world), h.hole(), h.dir) };
        let to = |g: &mut Game, q: Vec2| {
            g.player.enter(State::Ground);
            g.player.pos = up3(q, g.world.height(q.x, q.y));
            g.stream(usize::MAX);
            (0..5).for_each(|_| g.step(&Pad::default()));
        };
        // Groß passt niemand hinein
        to(&mut g, flat(hole) + d * 0.5);
        assert_ne!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Nest)));
        to(&mut g, flat(at) + vec2(0.0, 0.6));
        (0..3).for_each(|_| g.step(&Pad { act: true, ..Default::default() }));
        (0..300).for_each(|_| g.step(&Pad::default()));
        assert!(g.player.magic(Magic::Tiny) && (g.player.size() - SMALL).abs() < 0.01, "{}", g.player.size());
        // Winzig kommt man nur langsam voran und springt nicht hoch
        let from = g.player.pos;
        g.step_world(&Input { jump: true, jump_held: true, ..Default::default() });
        let mut top = 0.0f32;
        for _ in 0..120 {
            g.step_world(&Input { dir: vec2(1.0, 0.0), run: true, ..Default::default() });
            top = top.max(g.player.pos.y - from.y);
        }
        assert!(top < 0.9 && flat(g.player.pos - from).length() < 2.5, "Sprung {top}, Weg {}", flat(g.player.pos - from).length());
        // Was man bei sich trägt, ist mitgeschrumpft: Schaufel, Loch, Stein und Farbkugel
        g.step_world(&Input::default());
        (0..120).for_each(|_| g.step_world(&Input::default()));
        let mut body = crate::hero::Hero::load();
        let mut spade = None;
        for _ in 0..3 * 110 {
            g.step_world(&Input { dig: true, ..Default::default() });
            body.update(&g.player, false, g.time);
            let (_, held) = body.build(&g.player, g.cam.eye);
            spade = held.iter().find(|h| h.item == Item::Spade).map(|h| h.at.x_axis.length()).or(spade);
        }
        assert!(spade.is_some_and(|k| (k - SMALL).abs() < 0.02), "Schaufel {spade:?}");
        let pit = g.things.holes.last().expect("Loch");
        assert!(pit.size < 0.2 && pit.pos.distance(g.player.pos) < 0.3);
        (0..120).for_each(|_| g.step_world(&Input::default()));
        g.step_world(&Input { toss: true, ..Default::default() });
        (0..60).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.stones.last().is_some_and(|s| s.size < 0.2), "Stein zu groß");
        g.player.trip = Some(crate::fungus::Trip { kind: Magic::Tiny, left: 40.0 });
        to(&mut g, flat(hole) + d * 0.35);
        assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Nest)));
        (0..4).for_each(|i| g.step(&Pad { act: i < 2, ..Default::default() }));
        assert!(g.nest.is_some() && g.home);
        let had = g.sports.points;
        // Jeweils zu Fuß durch die Gänge
        let walk = |g: &mut Game, way: &[Vec2]| for q in way {
            for _ in 0..120 * 12 {
                let d = *q - flat(g.player.pos - PIT);
                if d.length() < 0.5 || g.nest.is_none() {
                    break;
                }
                let d = d.normalize();
                g.step(&Pad { mv: vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward())), ..Default::default() });
                if let Some(n) = &g.nest {
                    assert!(n.ants.iter().all(|a| n.rock.depth(a.pos) > 0.1), "Ameise in der Wand");
                    assert!(n.rock.depth(flat(g.cam.eye - PIT)) > 0.0);
                }
            }
            assert!(g.nest.is_none() || flat(g.player.pos - PIT).distance(*q) < 0.6, "kommt nicht nach {q}");
        };
        let act = |g: &mut Game| (0..4).for_each(|i| g.step(&Pad { act: i < 2, ..Default::default() }));
        for k in 0..MEALS {
            walk(&mut g, &[HALLS[1].0, vec2(-8.6, 12.4)]);
            assert_eq!(g.nest.as_ref().unwrap().offer(), "KRÜMEL AUFHEBEN", "Gang {k}");
            act(&mut g);
            walk(&mut g, &[HALLS[1].0, vec2(0.5, 20.2)]);
            assert_eq!(g.nest.as_ref().unwrap().offer(), "KÖNIGIN FÜTTERN");
            act(&mut g);
        }
        assert_eq!((g.sports.fed, g.sports.points - had), (MEALS, 80));
        walk(&mut g, &[HALLS[1].0, HALLS[0].0, GATE.0]);
        assert!(g.nest.is_none() && !g.home && g.player.magic(Magic::Tiny));
        assert!(flat(g.player.pos - hole).length() < 1.5);
    }
}
