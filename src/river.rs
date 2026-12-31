//! Ein Wildfluss frisst sich durch die Schlucht bis in einen See. Oben liegt ein Schlauchboot.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Player, State};
use crate::sports::{Noise, Offer};
use crate::things::{Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Halbe Breite bis zur Böschung und bis zum unberührten Gelände, Tiefe.
const BED: f32 = 4.2;
const BANK: f32 = 6.6;
const DEEP: f32 = -1.7;
/// So weit darf das Boot zur Seite.
const SIDE: f32 = 3.0;
/// Mindestlänge und längste Suche
const SHORT: usize = 85;
const LONG: usize = 190;

/// Lauf des Flusses, ein Punkt je Meter.
pub struct River {
    pub line: Vec<Vec2>,
    lo: Vec2,
    hi: Vec2,
}

impl River {
    /// Sucht vom Ufer eines Sees aus einen Weg durchs Hochland zu einem anderen Ufer.
    /// `at` liefert die Höhe des Geländes, `free`, ob dort nichts Wichtiges steht.
    pub fn find(seed: u32, at: &dyn Fn(Vec2) -> f32, free: &dyn Fn(Vec2) -> bool) -> Option<Self> {
        for ring in 0..30 {
            let r = 48.0 + 6.0 * ring as f32;
            let n = (r * TAU / 7.0) as i32;
            for k in 0..n {
                let p = Vec2::from_angle((k as f32 + unit(seed ^ ring)) / n as f32 * TAU) * r;
                if !(0.2..1.0).contains(&at(p)) || !free(p) {
                    continue;
                }
                for a in 0..16 {
                    for bend in [0.55, -0.55, 0.25] {
                        if let Some(line) = Self::trace(p, a as f32 / 16.0 * TAU, bend, at, free) {
                            let (lo, hi) = line.iter().fold((p, p), |(l, h), q| (l.min(*q), h.max(*q)));
                            return Some(River { line, lo, hi });
                        }
                    }
                }
            }
        }
        None
    }

    fn trace(p: Vec2, a: f32, bend: f32, at: &dyn Fn(Vec2) -> f32, free: &dyn Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
        let mut q = p;
        let mut line = vec![p];
        let (mut high, mut wet) = (0, 0);
        for s in 1..LONG {
            q += Vec2::from_angle(a + bend * (s as f32 / 15.0).sin());
            line.push(q);
            if s % 4 != 0 {
                continue;
            }
            let h = at(q);
            // Bald nach dem Start muss es bergan gehen, sonst ist es keine Schlucht
            if (s < 60 && s > 16 && h < 2.0) || !free(q) {
                return None;
            }
            high += (h > 4.5) as i32;
            wet = if h < -1.2 { wet + 1 } else { 0 };
            if wet >= 3 {
                return (line.len() > SHORT && high >= 10).then_some(line);
            }
        }
        None
    }

    /// Abstand zur Mitte des Flusses.
    pub fn off(&self, p: Vec2) -> f32 {
        let far = (self.lo - p).max(p - self.hi).max(Vec2::ZERO).length();
        if far > 40.0 {
            return far;
        }
        self.line.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt()
    }

    /// Höhe nach dem Aushub, wenn der Fluss hier etwas ändert.
    pub fn carve(&self, p: Vec2, h: f32) -> Option<f32> {
        if p.cmplt(self.lo - BANK).any() || p.cmpgt(self.hi + BANK).any() {
            return None;
        }
        let d = self.off(p);
        let k = 1.0 - smooth(BED - 0.4, BANK, d);
        (k > 0.0).then(|| h + (h.min(DEEP) - h) * k)
    }

    /// Ort und Richtung nach `s` Metern.
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let k = s.clamp(0.0, self.line.len() as f32 - 1.01);
        let i = k as usize;
        let (a, b) = (self.line[i.saturating_sub(1)], self.line[(i + 2).min(self.line.len() - 1)]);
        (self.line[i].lerp(self.line[i + 1], k.fract()), (b - a).normalize())
    }

    fn place(&self, s: f32, x: f32) -> Vec3 {
        let (q, d) = self.at(s);
        let q = q + vec2(-d.y, d.x) * x;
        vec3(q.x, WATER, q.y)
    }

    /// Schmale Stelle zwischen gleich hohen Ufern für eine Hängebrücke.
    pub fn bridge(&self, at: &dyn Fn(Vec2) -> f32) -> Option<(Vec3, Vec3)> {
        (24..self.line.len().saturating_sub(24)).filter_map(|s| {
            let (q, d) = self.at(s as f32);
            let side = vec2(-d.y, d.x) * (BANK + 0.9);
            let end = |k: f32| { let e = q + side * k; vec3(e.x, at(e), e.y) };
            let (a, b) = (end(1.0), end(-1.0));
            ((a.y - b.y).abs() < 0.6 && a.y.min(b.y) > 5.0).then_some(((a.y - b.y).abs(), a, b))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| (q.1, q.2))
    }
}

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Stromschnellen: 0 ruhig, 1 wild.
fn wild(s: f32) -> f32 {
    smooth(8.0, 26.0, s) * (0.45 + 0.55 * (s * 0.11).sin())
}

/// Boot, Felsen und Münzen im Fluss.
pub struct Raft {
    /// Weg, Seite, Größe
    pub rocks: Vec<Vec3>,
    pub coins: Vec<(f32, f32, bool)>,
}

/// Eine Fahrt: Weg, Tempo, Seite und Drift, Drehung nach einem Stoß.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Run {
    pub s: f32,
    pub v: f32,
    pub x: f32,
    side: f32,
    spin: f32,
    t: f32,
    coins: u32,
    bumps: u32,
    last: usize,
}

const BERTH: (f32, f32) = (2.0, 1.4);

impl Raft {
    pub fn new(w: &World) -> Option<Self> {
        let r = w.river.as_ref()?;
        let end = r.line.len() as f32 - 14.0;
        let n = ((end - 16.0) / 9.0) as i32;
        let rocks: Vec<Vec3> = (0..n).map(|k| { let q = hash(k, 5, w.seed); vec3(16.0 + 9.0 * k as f32 + 2.0 * unit(q), (unit(q >> 9) * 2.0 - 1.0) * 2.7, 0.65 + 0.45 * unit(q >> 17)) }).collect();
        // Münzen liegen dort, wo der Fels nicht ist
        let coins = rocks.iter().map(|q| (q.x + 0.5, if q.y > 0.0 { q.y - 3.0 } else { q.y + 3.0 }.clamp(-SIDE + 0.4, SIDE - 0.4), false)).collect();
        Some(Raft { rocks, coins })
    }
}

/// Liegeplatz des Boots.
pub fn berth(w: &World) -> Option<Vec3> {
    w.river.as_ref().map(|r| r.place(BERTH.0, BERTH.1))
}

pub fn offers(p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    if things.raft.is_some() && berth(w).is_some_and(|q| flat(q - p.pos).length() < 8.0 && p.pos.y < WATER + 2.5) {
        out.insert(0, Offer::Fun(Fun::Raft));
    }
}

pub fn board(p: &mut Player, things: &mut Things) {
    if let Some(r) = &mut things.raft {
        r.coins.iter_mut().for_each(|c| c.2 = false);
    }
    p.enter(State::Tour);
    p.tour = Some(Tour::Raft(Run { s: BERTH.0, v: 1.0, x: BERTH.1, side: 0.0, spin: 0.0, t: 0.0, coins: 0, bumps: 0, last: usize::MAX }));
}

/// Lage des Boots: hebt und senkt sich mit den Wellen.
fn pose(r: &River, run: &Run) -> Mat4 {
    let (_, d) = r.at(run.s);
    let k = wild(run.s);
    let wave = |s: f32| k * (0.20 * (s * 0.95 + run.t * 1.3).sin() + 0.09 * (s * 2.1 - run.t).sin());
    let at = r.place(run.s, run.x) + Vec3::Y * (0.10 + wave(run.s));
    let pitch = (wave(run.s - 0.8) - wave(run.s + 0.8)) / 1.6;
    let roll = -run.side * 0.07 + 0.08 * k * (run.t * 3.1).sin();
    let turn = Quat::from_rotation_y(crate::drive::yaw_of(d) - run.side * 0.10 + run.spin) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(turn, at)
}

/// Ein Zeitschritt im Boot.
pub fn run(g: &mut Game, mut q: Run) {
    let Some(r) = &g.world.river else { return };
    let Some(raft) = &mut g.things.raft else { return };
    let p = &mut g.player;
    let (_, d) = r.at(q.s);
    let right = vec2(-d.y, d.x);
    q.t += DT;
    // Paddeln hilft ein wenig, die Strömung bestimmt das Tempo
    let want = 5.0 + 5.5 * wild(q.s) + 1.8 * p.helm.dot(d);
    q.v += (want - q.v) * (1.1 * DT);
    let (_, ahead) = r.at(q.s + 3.0);
    // In Kurven drückt es nach außen
    let push = -d.perp_dot(ahead) * q.v * 1.6;
    q.side += (p.helm.dot(right) * 13.0 + push - q.side * 2.6) * DT;
    q.x += q.side * DT;
    if q.x.abs() > SIDE {
        q.x = q.x.clamp(-SIDE, SIDE);
        q.side *= -0.5;
    }
    let before = q.s;
    q.s += q.v * DT;
    q.spin -= q.spin * (1.8 * DT);
    let at = r.place(q.s, q.x);
    let mut splash = 0;
    for (i, k) in raft.rocks.iter().enumerate() {
        if i != q.last && (k.x - q.s).abs() < 0.7 + k.z && (k.y - q.x).abs() < 0.75 + k.z {
            // Abgeprallt: das Boot dreht sich und wird langsam
            q.last = i;
            q.bumps += 1;
            let away = if q.x > k.y { 1.0 } else { -1.0 };
            (q.side, q.spin, q.v) = (5.0 * away, 1.6 * away, q.v * 0.35);
            g.sports.noises.push(Noise::Splash);
            g.sports.message = Some(("RUMMS! EIN FELS!".to_string(), 1.2));
            splash = 26;
        }
    }
    for c in raft.coins.iter_mut().filter(|c| !c.2 && (c.0 - q.s).abs() < 0.9 && (c.1 - q.x).abs() < 1.1) {
        c.2 = true;
        q.coins += 1;
        g.sports.points += 5;
        g.sports.noises.push(Noise::Found);
    }
    let m = pose(r, &q);
    let (_, turn, pos) = m.to_scale_rotation_translation();
    p.pos = pos + turn * vec3(0.0, 0.20, -0.25);
    p.vel = vec3(d.x, 0.0, d.y) * q.v;
    let f = turn * Vec3::Z;
    p.face = vec2(f.x, f.z).normalize_or(d);
    p.tilt = turn * Quat::from_rotation_y(crate::drive::yaw_of(p.face)).inverse();
    let over = q.s >= r.line.len() as f32 - 3.0;
    let quit = p.held && q.t > 1.0;
    let total = raft.coins.len();
    if (q.s * 2.0) as i32 != (before * 2.0) as i32 && wild(q.s) > 0.5 {
        splash = splash.max(3);
    }
    if over || quit {
        p.enter(State::Air);
        p.tour = None;
        p.tilt = Quat::IDENTITY;
        p.vel = vec3(d.x * 4.0, 5.5, d.y * 4.0);
    } else {
        p.tour = Some(Tour::Raft(q));
    }
    if over {
        let clean = q.bumps == 0;
        g.sports.rafted += 1;
        g.sports.points += 30 + if clean { 30 } else { 0 };
        g.sports.message = Some((if clean { "GANZ OHNE KRATZER! +60".to_string() } else { format!("DURCH DIE SCHLUCHT! {} VON {total} MÜNZEN +30", q.coins) }, 3.5));
        g.sports.noises.push(Noise::Found);
    }
    if splash > 0 {
        g.burst(splash, at + vec3(d.x, 0.2, d.y), 1.5, 1.9, Bits::Drop);
    }
}

/// Schlauchboot, Felsen, Schaum und Münzen.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let (Some(r), Some(raft)) = (&g.world.river, &g.things.raft) else { return };
    let near = |q: Vec3, l: f32| flat(q - g.cam.eye).length() < l;
    match g.player.tour {
        Some(Tour::Raft(q)) => {
            let m = pose(r, &q);
            out.push((Item::Raft, m));
            // Paddel taucht abwechselnd links und rechts ein
            let a = q.t * 4.2;
            let s = if a.sin() > 0.0 { 1.0 } else { -1.0 };
            let turn = Quat::from_rotation_y(0.6 * a.cos() * s) * Quat::from_rotation_z(-s * (0.95 + 0.25 * (2.0 * a).cos()));
            out.push((Item::Paddle, m * Mat4::from_rotation_translation(turn, vec3(0.0, 0.72, 0.15))));
        }
        _ => {
            let run = Run { s: BERTH.0, v: 0.0, x: BERTH.1, side: 0.0, spin: 0.3, t: g.time, coins: 0, bumps: 0, last: 0 };
            out.push((Item::Raft, pose(r, &run) * Mat4::from_translation(Vec3::Y * 0.03 * (g.time * 1.7).sin())));
        }
    }
    for (i, k) in raft.rocks.iter().enumerate() {
        let at = r.place(k.x, k.y);
        if near(at, 90.0) {
            out.push((Item::RiverRock, Mat4::from_scale_rotation_translation(Vec3::splat(k.z), Quat::from_rotation_y(i as f32 * 2.1), at)));
            // Der Schaum staut sich davor
            let (_, d) = r.at(k.x);
            let grow = 1.0 + 0.12 * (g.time * 5.0 + i as f32).sin();
            out.push((Item::Foam, Mat4::from_scale_rotation_translation(vec3(k.z * 1.7 * grow, 1.0, k.z * 1.1 * grow), Quat::from_rotation_y(crate::drive::yaw_of(d)), at + vec3(-d.x, 0.0, -d.y) * k.z * 0.9 + Vec3::Y * 0.05)));
        }
    }
    let wander = |s: f32| (s * 0.31).sin() * 1.6;
    for (s, x, gone) in &raft.coins {
        let at = r.place(*s, *x);
        if !gone && near(at, 60.0) && matches!(g.player.tour, Some(Tour::Raft(_))) {
            out.push((Item::Coin, Mat4::from_scale_rotation_translation(Vec3::splat(2.4), Quat::from_rotation_y(g.time * 3.0), at + Vec3::Y * (0.75 + 0.08 * (g.time * 3.0 + s).sin()))));
        }
    }
    // Schaumfetzen treiben mit der Strömung
    let len = r.line.len() as f32 - 8.0;
    for i in 0..(len / 2.2) as i32 {
        let q = hash(i, 3, 91);
        let s = (i as f32 * 2.2 + g.time * 5.5).rem_euclid(len);
        let at = r.place(s, wander(s + i as f32 * 7.0) + (unit(q) * 2.0 - 1.0) * 1.9);
        if near(at, 70.0) {
            let k = wild(s).max(0.12);
            let size = (0.35 + 0.65 * unit(q >> 9)) * (0.35 + 0.9 * k) * smooth(0.0, 5.0, s) * smooth(0.0, 6.0, len - s);
            let (_, d) = r.at(s);
            let up = 0.04 + 0.16 * k * (s * 0.95 + g.time * 1.3).sin().max(0.0);
            out.push((Item::Foam, Mat4::from_scale_rotation_translation(vec3(size * 0.6, 1.0 + k, size * 1.6), Quat::from_rotation_y(crate::drive::yaw_of(d)), at + Vec3::Y * up)));
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    match i {
        Item::Foam => {
            for (k, (x, z, r)) in [(0.0, 0.0, 0.55), (-0.45, 0.25, 0.34), (0.42, -0.22, 0.38), (0.12, 0.55, 0.28), (-0.2, -0.55, 0.26)].into_iter().enumerate() {
                m.disc(vec3(x, 0.02 + 0.006 * k as f32, z), vec3(0.05 * (k as f32 - 2.0), 1.0, 0.04), r, 7, vec3(0.78, 0.86, 0.90), 0.0);
            }
        }
        Item::RiverRock => {
            m.blob(vec3(0.0, -0.15, 0.0), vec3(1.0, 0.95, 0.9), 0.30, 2, true, vec3(0.42, 0.40, 0.44), 1.0, 4);
            m.blob(vec3(0.5, -0.3, 0.45), vec3(0.6, 0.6, 0.55), 0.30, 1, true, vec3(0.36, 0.35, 0.40), 1.0, 8);
        }
        Item::Paddle => {
            // Doppelpaddel quer vor dem Bauch
            m.rod(vec3(-0.95, 0.0, 0.0), vec3(0.95, 0.0, 0.0), 0.022, 0.022, 6, vec3(0.92, 0.90, 0.84), 0.0);
            for s in [-1.0, 1.0] {
                m.cuboid(vec3(s * 1.08, 0.0, 0.0), vec3(0.20, 0.012, 0.09), vec3(0.98, 0.82, 0.20));
            }
        }
        _ => {
            // Schlauchboot: dicker Ring, vorn hochgezogen
            const N: usize = 20;
            let at = |k: usize| {
                let a = k as f32 / N as f32 * TAU;
                let (x, z) = (a.sin().signum() * a.sin().abs().powf(0.65) * 0.72, a.cos().signum() * a.cos().abs().powf(0.65) * 1.25);
                vec3(x, 0.16 + 0.16 * smooth(0.6, 1.25, z), z)
            };
            for k in 0..N {
                let c = if k % 5 == 0 { vec3(0.96, 0.92, 0.86) } else { vec3(0.95, 0.40, 0.14) };
                m.rod(at(k), at((k + 1) % N), 0.235, 0.235, 8, c, 0.0);
                m.rod(at(k) + Vec3::Y * 0.22, at((k + 1) % N) + Vec3::Y * 0.22, 0.035, 0.035, 4, vec3(0.20, 0.22, 0.30), 0.0);
            }
            m.cuboid(vec3(0.0, 0.05, 0.0), vec3(0.62, 0.05, 1.12), vec3(0.32, 0.34, 0.42));
            m.rod(vec3(-0.62, 0.24, -0.35), vec3(0.62, 0.24, -0.35), 0.15, 0.15, 7, vec3(0.90, 0.36, 0.12), 0.0);
            m.rod(vec3(-0.60, 0.22, 0.55), vec3(0.60, 0.22, 0.55), 0.13, 0.13, 7, vec3(0.90, 0.36, 0.12), 0.0);
        }
    }
    let _ = PI;
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Fluss in fast jeder Welt; ein geschickter Steuermann kommt trocken und mit Münzen an.
    #[test]
    fn rafting_through_the_gorge() {
        let (mut found, mut clean) = (0, 0);
        for seed in 0..10 {
            let mut g = Game::new(seed);
            let Some(r) = &g.world.river else { continue };
            found += 1;
            let len = r.line.len() as f32;
            let steep = (20..r.line.len() - 20).filter(|s| { let (q, d) = r.at(*s as f32); let e = q + vec2(-d.y, d.x) * 8.0; g.world.height(e.x, e.y) > 4.0 }).count();
            assert!(steep > 25, "Welt {seed}: keine Schlucht, nur {steep} m");
            for s in 0..r.line.len() - 2 {
                let q = r.at(s as f32).0;
                assert!(g.world.height(q.x, q.y) < -1.0, "Welt {seed}: Fluss bei {s} m verschüttet");
            }
            let (q, d) = r.at(BERTH.0);
            // Vom Ufer aus einsteigen
            let bank = (0..60).map(|k| q + Vec2::from_angle(k as f32 * 0.105) * 5.6).find(|q| (0.05..2.0).contains(&g.world.height(q.x, q.y))).expect("Ufer");
            g.player.enter(State::Ground);
            (g.player.pos, g.player.face) = (vec3(bank.x, g.world.height(bank.x, bank.y), bank.y), d);
            g.stream(usize::MAX);
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Raft))), "Welt {seed}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            for _ in 0..3 {
                g.step_world(&Input { act: true, ..Default::default() });
            }
            let mut last = None;
            for _ in 0..120 * 60 {
                let Some(Tour::Raft(run)) = g.player.tour else { break };
                last = Some(run);
                let r = g.world.river.as_ref().unwrap();
                let (_, d) = r.at(run.s);
                let to = g.things.raft.as_ref().unwrap().coins.iter().find(|c| c.0 > run.s - 0.3).map_or(0.0, |c| c.1);
                let dir = vec2(-d.y, d.x) * ((to - run.x) * 1.2 - run.side * 0.25).clamp(-1.0, 1.0);
                g.step_world(&Input { dir, ..Default::default() });
                assert!(g.player.pos.is_finite() && g.player.pos.y > -0.5);
            }
            let last = last.expect("Fahrt");
            assert!(last.s > len - 5.0 && g.player.tour.is_none(), "Welt {seed}: endet bei {} von {len}", last.s);
            let all = g.things.raft.as_ref().unwrap().coins.len() as u32;
            assert!(last.coins * 10 >= all * 7, "Welt {seed}: {} von {all} Münzen", last.coins);
            clean += (last.bumps == 0) as u32;
            // Danach schwimmt man im See
            for _ in 0..200 {
                g.step_world(&Input::default());
            }
            assert!(g.player.state == State::Swim, "Welt {seed}: {:?}", g.player.state);
        }
        println!("{found} Flüsse in 10 Welten, {clean} ohne Kratzer");
        assert!(found >= 8 && clean >= found / 2, "{found} Flüsse, {clean} ohne Kratzer");
    }
}
