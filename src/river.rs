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
const LONG: usize = 240;
/// So stark biegen die scharfen Kurven ab; die Haarnadel dazwischen dreht doppelt so weit.
const KINK: f32 = 1.1;
/// Ab dieser Krümmung (Bogenmaß je Meter) ist eine Kurve scharf.
const SHARP: f32 = 0.055;
/// Wellen je Meter und je Sekunde
const WAVE: (f32, f32) = (1.35, 1.7);

/// Lauf des Flusses, ein Punkt je Meter.
pub struct River {
    pub line: Vec<Vec2>,
    /// Stromschnellen: Anfang und Ende
    pub rapids: Vec<(f32, f32)>,
    lo: Vec2,
    hi: Vec2,
}

impl River {
    /// Sucht vom Ufer eines Sees aus einen Weg durchs Hochland zu einem anderen Ufer.
    /// `at` liefert die Höhe des Geländes, `free`, ob dort nichts Wichtiges steht.
    pub fn find(seed: u32, at: &dyn Fn(Vec2) -> f32, free: &dyn Fn(Vec2) -> bool) -> Option<Self> {
        // Am liebsten mit scharfen Kurven, sonst wenigstens sanft geschwungen
        [&[(0.20, KINK), (-0.20, -KINK), (0.0, -KINK), (0.0, KINK)][..], &[(0.55, 0.0), (-0.55, 0.0), (0.25, 0.0)]].into_iter().find_map(|v| Self::search(seed, v, at, free))
    }

    fn search(seed: u32, variants: &[(f32, f32)], at: &dyn Fn(Vec2) -> f32, free: &dyn Fn(Vec2) -> bool) -> Option<Self> {
        for ring in 0..30 {
            let r = 48.0 + 6.0 * ring as f32;
            let n = (r * TAU / 7.0) as i32;
            for k in 0..n {
                let p = Vec2::from_angle((k as f32 + unit(seed ^ ring)) / n as f32 * TAU) * r;
                if !(0.2..1.0).contains(&at(p)) || !free(p) {
                    continue;
                }
                for a in 0..16 {
                    for bend in variants {
                        if let Some(line) = Self::trace(p, a as f32 / 16.0 * TAU, *bend, at, free) {
                            let (lo, hi) = line.iter().fold((p, p), |(l, h), q| (l.min(*q), h.max(*q)));
                            let mut r = River { line, rapids: Vec::new(), lo, hi };
                            r.rapids = r.straights();
                            return Some(r);
                        }
                    }
                }
            }
        }
        None
    }

    fn trace(p: Vec2, a: f32, (bend, kink): (f32, f32), at: &dyn Fn(Vec2) -> f32, free: &dyn Fn(Vec2) -> bool) -> Option<Vec<Vec2>> {
        let mut q = p;
        let mut line = vec![p];
        let (mut high, mut wet) = (0, 0);
        for s in 1..LONG {
            q += Vec2::from_angle(a + bend * (s as f32 / 15.0).sin() + kink * zigzag(s as f32));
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

    /// Gerade Stücke, auf denen das Wasser schäumt.
    fn straights(&self) -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        let mut from = 16;
        for s in 16..self.line.len().saturating_sub(12) {
            if s < from {
                continue;
            }
            if self.curve(s as f32).abs() > SHARP {
                from = s + 1;
            } else if s - from >= 15 && (s - from >= 22 || self.curve(s as f32 + 1.0).abs() > SHARP) {
                out.push((from as f32, s as f32));
                from = s + 14;
            }
        }
        out
    }

    /// Krümmung nach `s` Metern: positiv dreht der Fluss zur Seite von `right`.
    pub fn curve(&self, s: f32) -> f32 {
        let ((_, a), (_, b)) = (self.at(s - 2.0), self.at(s + 2.0));
        a.perp_dot(b).clamp(-1.0, 1.0).asin() / 4.0
    }

    /// Wie wild das Wasser ist: 0 ruhig, 1 Stromschnelle.
    pub fn wild(&self, s: f32) -> f32 {
        let fast = self.rapids.iter().map(|(a, b)| smooth(a - 3.0, a + 3.0, s) * (1.0 - smooth(b - 2.0, b + 4.0, s))).fold(0.0, f32::max);
        smooth(8.0, 20.0, s) * (0.22 + 0.78 * fast)
    }

    /// Abstand zur Mitte des Flusses.
    pub fn off(&self, p: Vec2) -> f32 {
        let far = (self.lo - p).max(p - self.hi).max(Vec2::ZERO).length();
        if far > 40.0 {
            return far;
        }
        self.line.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt()
    }

    /// Schluchten reichen nicht bis an den Fluss, sonst stünde sein Wasser als Stufe über dem Abgrund:
    /// So weit (0..1) ist der Spalt hier verfüllt.
    pub fn fill(&self, p: Vec2) -> f32 {
        if p.cmplt(self.lo - BANK - 7.0).any() || p.cmpgt(self.hi + BANK + 7.0).any() {
            return 0.0;
        }
        1.0 - smooth(BANK + 1.5, BANK + 6.5, self.off(p))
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
        // Richtung weich zwischen den Punkten, sonst ruckt das Boot in engen Kurven
        let way = |i: usize| self.line[(i + 1).min(self.line.len() - 1)] - self.line[i.saturating_sub(1)];
        (self.line[i].lerp(self.line[i + 1], k.fract()), way(i).normalize().lerp(way(i + 1).normalize(), k.fract()).normalize())
    }

    pub fn place(&self, s: f32, x: f32) -> Vec3 {
        let (q, d) = self.at(s);
        let q = q + vec2(-d.y, d.x) * x;
        vec3(q.x, WATER, q.y)
    }

    /// Schmale Stelle zwischen gleich hohen Ufern für eine Hängebrücke.
    pub fn bridge(&self, at: &dyn Fn(Vec2) -> f32) -> Option<(Vec3, Vec3)> {
        (24..self.line.len().saturating_sub(24)).filter(|s| self.curve(*s as f32).abs() < SHARP).filter_map(|s| {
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

/// Richtung im Zickzack (-1..1): Kurve, Gerade, Haarnadel, Gerade, Kurve zurück, dann andersherum.
fn zigzag(s: f32) -> f32 {
    let s = s - 20.0;
    if s < 0.0 {
        return 0.0;
    }
    let (n, u) = ((s / 104.0) as i32, s % 104.0);
    let k = smooth(0.0, 13.0, u) - 2.0 * smooth(31.0, 57.0, u) + smooth(75.0, 88.0, u);
    if n % 2 == 0 { k } else { -k }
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
    /// Bis dahin sind Kurven und Stromschnellen angesagt; Ruhe nach einem Stoß an die Wand
    ahead: f32,
    wall: f32,
    /// Wohin gelenkt wird (-1 links .. 1 rechts), weich
    steer: f32,
}

/// Paddelschlag: Takt, Neigung beim Eintauchen, Länge bis zur Blattspitze, Höhe der Hände
const ROW: f32 = 3.6;
const DIP: f32 = 0.50;
const REACH: f32 = 2.05;
const HANDS: f32 = 0.82;
/// Die Figur sitzt so im Boot.
const SEAT: Vec3 = vec3(0.0, 0.20, -0.25);
/// Abstand der Hände von der Bootsmitte
const GRIP: f32 = 0.33;

impl Run {
    /// Wie tief das Blatt gerade auf welcher Seite eintaucht: 1 links, -1 rechts, 0 liegt das Paddel waagerecht.
    fn dip(&self, t: f32) -> f32 {
        let a = (t * ROW).sin();
        let s = a.signum();
        // Wer nach rechts will, zieht links kräftig durch und umgekehrt
        let k = 1.0 - 0.85 * (-s * self.steer).clamp(0.0, 1.0);
        s * k * smooth(0.15, 0.75, a.abs())
    }

    /// Paddel im Boot: quer vor der Brust, mal links, mal rechts im Wasser, dort von vorn nach hinten gezogen.
    fn paddle(&self) -> Mat4 {
        let k = self.dip(self.t);
        let turn = Quat::from_rotation_y(-0.42 * (self.t * ROW).cos()) * Quat::from_rotation_z(-DIP * k);
        Mat4::from_rotation_translation(turn, vec3(0.20 * k, HANDS, -0.04))
    }

    /// Griffe links und rechts, von den Füßen der sitzenden Figur aus.
    pub fn grips(&self) -> [Vec3; 2] {
        let m = self.paddle();
        let mid = m.w_axis.x;
        [1.0, -1.0].map(|s| m.transform_point3(vec3(s * GRIP - mid, 0.0, 0.0)) - SEAT)
    }
}

/// So tief reicht der Sockel der Felsen, als Vielfaches ihrer Größe.
const FOOT: f32 = 9.0;

const BERTH: (f32, f32) = (2.0, 1.4);

impl Raft {
    pub fn new(w: &World) -> Option<Self> {
        let r = w.river.as_ref()?;
        let end = r.line.len() as f32 - 14.0;
        let (mut rocks, mut coins) = (Vec::new(), Vec::new());
        let (mut s, mut lane) = (16.0, 0.0f32);
        for k in 0.. {
            if s > end {
                break;
            }
            let q = hash(k, 5, w.seed);
            let (a, b, c) = (unit(q), unit(q >> 9), unit(q >> 17));
            if r.rapids.iter().any(|z| (z.0 - 1.0..z.1 + 1.0).contains(&s)) {
                // Stromschnelle: enge Tore, die Durchfahrt wandert nur so weit, wie man lenken kann
                lane = (lane + (b * 2.0 - 1.0) * 1.7).clamp(-1.8, 1.8);
                for side in [-1.0, 1.0] {
                    let (x, z) = (lane + side * (2.25 + 0.3 * a), 0.55 + 0.3 * if side > 0.0 { c } else { 1.0 - c });
                    if x.abs() < 3.9 {
                        rocks.push(vec3(s + side * 0.5, x, z));
                    }
                }
                coins.push((s, lane, false));
                s += 6.5;
            } else if r.curve(s).abs() > SHARP {
                // In der Kurve liegt nur innen ein Fels, die Münze lockt in die Mitte
                let inside = r.curve(s).signum();
                if k % 2 == 0 {
                    rocks.push(vec3(s, inside * 3.0, 0.6 + 0.2 * c));
                }
                lane = -inside * 0.4;
                coins.push((s + 0.5, lane, false));
                s += 8.0 + 2.0 * a;
            } else {
                let x = (b * 2.0 - 1.0) * 2.7;
                // Münzen liegen dort, wo der Fels nicht ist
                lane = if x > 0.0 { x - 3.0 } else { x + 3.0 }.clamp(-SIDE + 0.4, SIDE - 0.4);
                rocks.push(vec3(s, x, 0.65 + 0.45 * c));
                coins.push((s + 0.5, lane, false));
                s += 9.0 + 2.0 * a;
            }
        }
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
    p.tour = Some(Tour::Raft(Run { s: BERTH.0, v: 1.0, x: BERTH.1, side: 0.0, spin: 0.0, t: 0.0, coins: 0, bumps: 0, last: usize::MAX, ahead: BERTH.0, wall: 0.0, steer: 0.0 }));
}

/// Wellen stehen fast auf der Stelle, das Boot reitet darüber.
fn swell(r: &River, s: f32, t: f32) -> f32 {
    r.wild(s) * (0.30 * (s * WAVE.0 + t * WAVE.1).sin() + 0.08 * (s * 2.9 - t).sin())
}

/// Lage des Boots: hebt und senkt sich mit den Wellen.
fn pose(r: &River, run: &Run) -> Mat4 {
    let (_, d) = r.at(run.s);
    let k = r.wild(run.s);
    let wave = |s: f32| swell(r, s, run.t);
    let at = r.place(run.s, run.x) + Vec3::Y * (0.10 + 0.12 * k + wave(run.s));
    let pitch = (wave(run.s - 0.8) - wave(run.s + 0.8)) / 1.6;
    let roll = -run.side * 0.07 + 0.08 * k * (run.t * 3.1).sin();
    let turn = Quat::from_rotation_y(crate::drive::yaw_of(d) - run.side * 0.10 - r.curve(run.s + 1.5) * run.v * 0.35 + run.spin) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(turn, at)
}

/// Ein Zeitschritt im Boot.
pub fn run(g: &mut Game, mut q: Run) {
    let Some(r) = &g.world.river else { return };
    let Some(raft) = &mut g.things.raft else { return };
    let p = &mut g.player;
    let (_, d) = r.at(q.s);
    let right = vec2(-d.y, d.x);
    let old = q.dip(q.t);
    q.t += DT;
    q.steer += (p.helm.dot(right).clamp(-1.0, 1.0) - q.steer) * (5.0 * DT);
    let now = q.dip(q.t);
    // Das Blatt taucht gerade ein
    let stroke = (old.abs() < 0.6 && now.abs() >= 0.6).then_some(now.signum());
    let mut splash = 0;
    // Paddeln hilft ein wenig, die Strömung bestimmt das Tempo
    let want = 5.6 + 5.4 * r.wild(q.s) + 1.8 * p.helm.dot(d);
    q.v += (want - q.v) * (1.1 * DT);
    let (_, ahead) = r.at(q.s + 3.0);
    // In Kurven drückt es nach außen
    let push = -d.perp_dot(ahead) * q.v * 2.6;
    q.side += (p.helm.dot(right) * 13.0 + push - q.side * 2.6) * DT;
    q.x += q.side * DT;
    if q.x.abs() > SIDE {
        q.x = q.x.clamp(-SIDE, SIDE);
        // Wer in der scharfen Kurve nicht gegenlenkt, kracht außen an die Wand
        if q.side.abs() > 1.4 && r.curve(q.s).abs() > SHARP && q.t > q.wall {
            q.wall = q.t + 1.2;
            q.bumps += 1;
            q.v *= 0.5;
            q.spin = -0.9 * q.x.signum();
            q.side = -3.5 * q.x.signum();
            g.sports.noises.push(Noise::Splash);
            g.sports.message = Some(("RUMMS! DIE FELSWAND!".to_string(), 1.2));
            splash = 26;
        } else {
            q.side *= -0.5;
        }
    }
    let before = q.s;
    q.s += q.v * DT;
    q.spin -= q.spin * (1.8 * DT);
    let at = r.place(q.s, q.x);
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
    p.pos = pos + turn * SEAT;
    p.vel = vec3(d.x, 0.0, d.y) * q.v;
    let f = turn * Vec3::Z;
    p.face = vec2(f.x, f.z).normalize_or(d);
    p.tilt = turn * Quat::from_rotation_y(crate::drive::yaw_of(p.face)).inverse();
    let over = q.s >= r.line.len() as f32 - 3.0;
    let quit = p.held && q.t > 1.0;
    let total = raft.coins.len();
    let rapid = r.wild(q.s) > 0.5;
    if (q.s * 2.0) as i32 != (before * 2.0) as i32 && rapid {
        splash = splash.max(5);
    }
    // Ansage rechtzeitig vorher; in der Stromschnelle klatscht jede Welle an den Bug
    let ahead = q.s + q.v * 1.1;
    let passed = |s: f32| (q.ahead..ahead).contains(&s);
    if r.rapids.iter().any(|z| passed(z.0)) {
        g.sports.message = Some(("STROMSCHNELLEN! FESTHALTEN!".to_string(), 1.6));
    } else if ahead > q.ahead && r.curve(ahead).abs() > SHARP && r.curve(q.ahead).abs() <= SHARP {
        let to_right = r.curve(ahead) > 0.0;
        g.sports.message = Some((if to_right { "SCHARFE KURVE NACH RECHTS!" } else { "SCHARFE KURVE NACH LINKS!" }.to_string(), 1.4));
    }
    q.ahead = q.ahead.max(ahead);
    let crest = |s: f32, t: f32| ((s * WAVE.0 + t * WAVE.1) / TAU) as i32;
    if rapid && crest(q.s, q.t) != crest(before, q.t - DT) {
        g.sports.noises.push(Noise::Plosh);
        splash = splash.max(14);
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
    if let Some(s) = stroke {
        let tip = (m * q.paddle()).transform_point3(Vec3::X * s * (REACH - 0.2));
        g.burst(5, vec3(tip.x, WATER + 0.08, tip.z), 0.5, 1.2, Bits::Drop);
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
            out.push((Item::Paddle, m * q.paddle()));
        }
        _ => {
            let run = Run { s: BERTH.0, v: 0.0, x: BERTH.1, side: 0.0, spin: 0.3, t: g.time, coins: 0, bumps: 0, last: 0, ahead: 0.0, wall: 0.0, steer: 0.0 };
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
    // Wellenkämme in den Stromschnellen, genau unter dem Boot
    let t = if let Some(Tour::Raft(q)) = g.player.tour { q.t } else { g.time };
    for (a, b) in &r.rapids {
        let first = ((a * WAVE.0 + t * WAVE.1 - TAU / 4.0) / TAU).ceil() as i32;
        for n in first.. {
            let s = ((n as f32 + 0.25) * TAU - t * WAVE.1) / WAVE.0;
            if s > *b {
                break;
            }
            let at = r.place(s, 0.0);
            if near(at, 90.0) {
                let high = 0.30 * r.wild(s) + 0.04 * (g.time * 6.0 + n as f32 * 2.0).sin();
                let yaw = crate::drive::yaw_of(r.at(s).1);
                // Jeder zweite Kamm ist gespiegelt, damit sie nicht gleich aussehen
                let turn = Quat::from_rotation_y(yaw + PI * n.rem_euclid(2) as f32);
                for j in 0..4 {
                    let q = hash(n, j, 45);
                    let (x, z) = ((unit(q) * 2.0 - 1.0) * 3.2, 0.7 + 1.6 * unit(q >> 8));
                    let size = 0.7 + 0.6 * unit(q >> 16);
                    out.push((Item::Foam, Mat4::from_scale_rotation_translation(vec3(size, 1.0, size * 0.8), Quat::from_rotation_y(yaw + q as f32 % 6.0), r.place(s - z, x) + Vec3::Y * 0.05)));
                }
                out.push((Item::Wave, Mat4::from_scale_rotation_translation(vec3(1.0, high.max(0.02), 1.0), turn, at)));
            }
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
            let k = r.wild(s).max(0.12);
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
        Item::Wave => {
            // Breiter Wasserrücken mit Schaumkrone, in Fließrichtung +Z, Höhe 1
            let up = |x: f32, z: f32| {
                let k = (1.0 - (x / 3.9).powi(4)).max(0.0) * (0.78 + 0.22 * (x * 2.6).sin());
                let z0 = 0.26 * (x * 1.7).sin() + 0.12 * (x * 4.1).sin();
                vec3(x, k * (z / 1.25 * PI / 2.0).cos().powi(2) - 0.04, z + z0)
            };
            for i in 0..24 {
                for j in 0..8 {
                    let (x, z) = (-3.9 + 0.325 * i as f32, -1.25 + 0.3125 * j as f32);
                    let r = hash(i, j, 77) % 10;
                    // Die Krone reißt auf, einzelne Fetzen laufen über den Rücken
                    let white = match j { 3 | 4 => r < 8, 2 | 5 => r < 4, _ => r < 1 };
                    let c = if white { vec3(0.92, 0.96, 0.98) } else { vec3(0.37, 0.63, 0.73) };
                    let q = [up(x, z), up(x, z + 0.3125), up(x + 0.325, z + 0.3125), up(x + 0.325, z)];
                    let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
                    let k = q.map(|p| m.vert(p, n, c, 0.0));
                    m.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
                }
            }
        }
        Item::RiverRock => {
            // Ragt deutlich heraus und steht mit breitem Sockel auf dem Grund, auch der kleinste
            let c = vec3(0.42, 0.40, 0.44);
            m.blob(vec3(0.0, -0.10, 0.0), vec3(1.0, 1.15, 0.9), 0.22, 2, true, c, 1.0, 4);
            m.blob(vec3(0.5, -0.45, 0.45), vec3(0.65, 0.85, 0.6), 0.25, 2, true, c * 0.88, 1.0, 8);
            m.blob(vec3(-0.5, -0.9, -0.35), vec3(0.7, 0.9, 0.7), 0.25, 2, true, c * 0.92, 1.0, 11);
            m.blob(vec3(0.0, -1.9, 0.0), vec3(1.35, 1.7, 1.25), 0.20, 2, true, c * 0.84, 1.0, 15);
            m.rod(Vec3::Y * -FOOT, Vec3::Y * -1.0, 1.55, 0.95, 9, c * 0.80, 1.0);
        }
        Item::Paddle => {
            // Doppelpaddel quer vor dem Bauch
            m.rod(vec3(0.44 - REACH, 0.0, 0.0), vec3(REACH - 0.44, 0.0, 0.0), 0.026, 0.026, 6, vec3(0.92, 0.90, 0.84), 0.0);
            for s in [-1.0, 1.0] {
                // Die Fläche steht quer zum Zug
                m.cuboid(vec3(s * (REACH - 0.24), 0.0, 0.0), vec3(0.24, 0.115, 0.014), vec3(0.98, 0.82, 0.20));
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

    /// Wer die Hände in den Schoß legt, kracht gegen Felsen und Wände, kommt aber trotzdem an.
    #[test]
    fn idle_rafters_get_bumped() {
        for seed in 0..5 {
            let mut g = Game::new(seed);
            let Some(len) = g.world.river.as_ref().map(|r| r.line.len() as f32) else { continue };
            board(&mut g.player, &mut g.things);
            let (mut last, mut said, mut walls) = (None, std::collections::HashSet::new(), 0.0);
            for _ in 0..120 * 90 {
                let Some(Tour::Raft(run)) = g.player.tour else { break };
                last = Some(run);
                walls = run.wall;
                g.step_world(&Input::default());
                said.extend(g.sports.message.as_ref().map(|m| m.0.clone()));
            }
            let last = last.expect("Fahrt");
            println!("Welt {seed}: {} Rempler in {:.0} s", last.bumps, last.t);
            assert!(last.s > len - 5.0 && last.bumps >= 1 && walls > 0.0, "Welt {seed}: {last:?}");
            assert!(said.iter().any(|m| m.starts_with("STROMSCHNELLEN")) && said.iter().any(|m| m.starts_with("SCHARFE KURVE")), "Welt {seed}: {said:?}");
        }
    }

    /// Kein Fels schwimmt: Jeder Sockel steckt ringsum im Flussgrund.
    #[test]
    fn rocks_stand_on_the_bed() {
        let mut count = 0;
        for seed in 0..12 {
            let w = World::new(seed);
            let (Some(r), Some(raft)) = (&w.river, Raft::new(&w)) else { continue };
            for k in &raft.rocks {
                count += 1;
                let at = r.place(k.x, k.y);
                for a in 0..8 {
                    let q = flat(at) + Vec2::from_angle(a as f32 * TAU / 8.0) * 1.3 * k.z;
                    assert!(w.height(q.x, q.y) > at.y - FOOT * k.z + 0.05, "Welt {seed}: Fels bei {at} schwebt");
                }
            }
        }
        assert!(count > 60, "nur {count} Felsen");
    }

    /// Das Paddel liegt waagerecht, taucht abwechselnd links und rechts ein und geht nie durch den Schlauch.
    #[test]
    fn the_paddle_dips_on_both_sides() {
        let mut q = Run { s: 0.0, v: 0.0, x: 0.0, side: 0.0, spin: 0.0, t: 0.0, coins: 0, bumps: 0, last: 0, ahead: 0.0, wall: 0.0, steer: 0.0 };
        for steer in [0.0, 1.0, -1.0] {
            q.steer = steer;
            let (mut low, mut flat_for, mut pulled) = ([f32::MAX; 2], 0, [0.0f32; 2]);
            let n = (TAU / ROW / DT) as i32;
            let mut old = [None::<Vec3>; 2];
            for i in 0..n {
                q.t = i as f32 * DT;
                let m = q.paddle();
                flat_for += (m.x_axis.y.abs() < 0.05) as i32;
                for (k, s) in [1.0, -1.0].into_iter().enumerate() {
                    let tip = m.transform_point3(Vec3::X * s * REACH);
                    low[k] = low[k].min(tip.y);
                    if let Some(o) = old[k].filter(|o| o.y < -0.10 && tip.y < -0.10) {
                        pulled[k] += tip.z - o.z;
                    }
                    old[k] = Some(tip);
                    let side = (0..60).map(|j| m.transform_point3(Vec3::X * s * REACH * j as f32 / 60.0)).find(|p| p.x.abs() > 0.94).unwrap();
                    assert!(side.y > 0.39, "Schaft im Schlauch: {side}");
                }
            }
            assert!(flat_for > n / 12, "nur {flat_for} von {n} waagerecht");
            // Geradeaus beide Seiten, in der Kurve nur die äußere
            assert!((low[0] < -0.14) == (steer >= 0.0) && (low[1] < -0.14) == (steer <= 0.0), "{steer}: {low:?}");
            assert!(pulled.iter().zip(low).all(|(z, l)| l > -0.14 || *z < -0.3), "{steer}: zieht nicht nach hinten {pulled:?}");
        }
    }

    /// Fluss in fast jeder Welt; ein geschickter Steuermann kommt trocken und mit Münzen an.
    #[test]
    fn rafting_through_the_gorge() {
        let (mut found, mut clean, mut wildest) = (0, 0, 0);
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
            let r = g.world.river.as_ref().unwrap();
            let most = (0..r.line.len()).map(|s| r.curve(s as f32).abs()).fold(0.0, f32::max);
            wildest += (most > 0.1 && !r.rapids.is_empty()) as u32;
            println!("Welt {seed}: {len} m in {:.1} s, Schnellen {:?}, engste Kurve {most:.3}, {} Rempler, {} von {all} Münzen", last.t, r.rapids, last.bumps, last.coins);
            // Danach schwimmt man im See
            for _ in 0..200 {
                g.step_world(&Input::default());
            }
            assert!(g.player.state == State::Swim, "Welt {seed}: {:?}", g.player.state);
        }
        println!("{found} Flüsse in 10 Welten, {clean} ohne Kratzer");
        assert!(wildest >= 8, "nur {wildest} Flüsse mit scharfen Kurven und Stromschnellen");
        assert!(found >= 8 && clean >= found / 2, "{found} Flüsse, {clean} ohne Kratzer");
    }
}
