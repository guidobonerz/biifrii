//! Tauchhöhle unter dem See: ein gefluteter Gang führt in eine große Grotte, dort wartet die Minenachterbahn.

use crate::den::Glow;
use crate::game::{Bit, Bits, Camera, DT, Pad};
use crate::models::{Item, Model, STEEL};
use crate::park::Tour;
use crate::player::{Gesture, Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::things::flat;
use crate::world::{World, hash, unit};
use macroquad::math::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Mitte der Halle, weit unter allem anderen.
const HALL: Vec3 = vec3(0.0, -200.0, 0.0);
/// Halbachsen der Halle
const SIZE: Vec3 = vec3(34.0, 20.0, 46.0);
/// Felsinsel mit Tauchbecken und Bahnhof: Mitte, Halbmesser, Becken
const ISLE: Vec3 = vec3(0.0, 0.0, 32.0);
const SHORE: f32 = 8.2;
const POOL: f32 = 2.2;
/// Halbmesser des Tauchgangs
const TUBE: f32 = 2.3;
const SWIM: f32 = 3.6;
/// Punkte je Meter Gleis
const FINE: f32 = 2.0;
const G: f32 = 9.5;
const LIFT: f32 = 4.5;
const FAST: f32 = 20.0;
const CHEST: Vec3 = vec3(-5.4, 0.0, 33.0);

pub fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Glatte Kurve durch alle Punkte, `1 / fine` Meter zwischen zwei Stützstellen.
pub fn curve(pts: &[Vec3], fine: f32) -> Vec<Vec3> {
    let get = |i: i32| pts[i.clamp(0, pts.len() as i32 - 1) as usize];
    let mut dense = Vec::new();
    for i in 0..pts.len() as i32 - 1 {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..40 {
            let t = k as f32 / 40.0;
            dense.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    dense.push(get(pts.len() as i32));
    // Gleichmäßig neu abtasten
    let mut out = vec![dense[0]];
    let (mut left, step) = (1.0 / fine, 1.0 / fine);
    for q in dense.windows(2) {
        let (mut a, b) = (q[0], q[1]);
        while a.distance(b) >= left {
            a += (b - a).normalize() * left;
            out.push(a);
            left = step;
        }
        left -= a.distance(b);
    }
    out
}

/// Der Tauchgang vom See bis ins Becken.
fn tunnel() -> Vec<Vec3> {
    curve(&[vec3(1.0, -8.0, 84.0), vec3(3.0, -9.5, 75.0), vec3(-2.0, -12.5, 65.0), vec3(2.5, -11.0, 55.0), vec3(1.0, -9.5, 46.0), vec3(0.0, -7.0, 38.0), vec3(0.0, -3.2, 33.2), vec3(0.0, -0.4, 32.0)], 1.0)
}

/// Gleis: Mitte, Fahrtrichtung, oben und Tempo an jeder Stützstelle.
pub struct Rail {
    pub at: Vec3,
    pub dir: Vec3,
    pub up: Vec3,
}

/// Lage auf dem Gleis nach `s` Metern: Ort, Fahrtrichtung, oben.
pub fn rail(rails: &[Rail], s: f32, fine: f32) -> (Vec3, Vec3, Vec3) {
    let k = (s * fine).clamp(0.0, rails.len() as f32 - 1.01);
    let (a, b) = (&rails[k as usize], &rails[k as usize + 1]);
    let k = k.fract();
    let d = a.dir.lerp(b.dir, k).normalize();
    let u = a.up.lerp(b.up, k);
    (a.at.lerp(b.at, k), d, (u - d * u.dot(d)).normalize())
}

/// Was unter Tage spielt, während die Welt ruht.
pub trait Under {
    /// Ein Zeitschritt; am Ende steht, wohin es hinausgeht.
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit>;
    /// „Oben“ der Kamera
    fn up(&self) -> Vec3;
    /// Beschriftung der Aktionstaste
    fn offer(&self) -> &'static str;
    fn wet(&self) -> bool;
    /// Dämmerung und Schein der Kristalle
    fn gloom(&self) -> (f32, Vec3);
    fn mark(&self) -> Option<Vec3>;
    fn shadow(&self) -> Option<f32>;
    /// Feste Teile: Nummer in `parts` und Lage
    fn frames(&self, time: f32) -> Vec<(usize, Mat4)>;
    fn extras(&self, time: f32) -> Vec<(Item, Mat4)>;
    /// Was sich schlängelt
    fn wavy(&self, _: f32) -> Vec<crate::spine::Wavy> {
        Vec::new()
    }
    /// Finsternis (0..1), in der nur noch leuchtet, was von selbst leuchtet
    fn abyss(&self) -> f32 {
        0.0
    }
    /// Ohne Luft verliert sich nichts im Dunst.
    fn vacuum(&self) -> bool {
        false
    }
    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)>;
}

fn track() -> (Vec<Rail>, f32) {
    let mut pts = vec![
        vec3(4.6, 0.3, 33.0), vec3(4.6, 0.3, 28.5), vec3(4.6, 0.4, 24.0), vec3(3.6, 3.0, 18.0), vec3(1.5, 7.6, 11.0), vec3(-2.0, 11.6, 4.0), vec3(-7.0, 12.4, -2.0),
        vec3(-13.0, 9.4, -7.0), vec3(-18.0, 1.5, -12.0), vec3(-18.0, -6.0, -19.0), vec3(-13.0, -9.6, -24.5), vec3(-7.0, -10.0, -26.0),
    ];
    // Looping, seitlich etwas versetzt
    let r = 5.6;
    for k in 0..=12 {
        let a = k as f32 / 12.0 * TAU;
        pts.push(vec3(-1.0 + r * a.sin(), -10.0 + r * (1.0 - a.cos()), -26.0 + 4.2 * k as f32 / 12.0));
    }
    pts.extend([
        vec3(5.0, -10.0, -21.6), vec3(12.0, -8.4, -19.5), vec3(19.0, -4.0, -13.0), vec3(23.0, 0.5, -4.0), vec3(21.0, 3.0, 5.0), vec3(14.0, 1.5, 11.0), vec3(6.0, -3.5, 10.5), vec3(-3.0, -8.0, 7.0),
        vec3(-12.0, -8.5, 7.0), vec3(-20.0, -4.5, 12.0), vec3(-21.5, 0.0, 20.0), vec3(-18.0, 2.6, 28.0), vec3(-14.5, 3.2, 35.0), vec3(-12.5, 3.4, 39.8),
    ]);
    lay(&pts, FINE, None, 6.0)
}

/// Legt Schienen durch die Punkte. `push`: So viele Meter wird angeschoben, sonst bis zum Scheitel des ersten Hügels.
pub fn lay(pts: &[Vec3], fine: f32, push: Option<f32>, slow: f32) -> (Vec<Rail>, f32) {
    let line = curve(pts, fine);
    let n = line.len();
    let dir = |i: usize| (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize();
    // Scheitel des ersten Hügels: bis dorthin zieht die Kette
    let top = push.map_or_else(|| (0..n / 2).max_by(|a, b| line[*a].y.total_cmp(&line[*b].y)).unwrap(), |p| (p * fine) as usize);
    let mut ups = Vec::new();
    let mut v: f32 = LIFT;
    for i in 0..n {
        let d = dir(i);
        v = if i < top { LIFT } else { (v * v - 2.0 * (d.y * G + 0.0025 * v * v) / fine).max(slow * slow).sqrt().min(FAST) };
        // Die Schiene legt sich so in die Kurve, dass man in den Sitz gedrückt wird
        let w = 4.min(i).min(n - 1 - i);
        let bend = if w > 0 { (dir(i + w) - dir(i - w)) * fine / (2.0 * w as f32) } else { Vec3::ZERO };
        let push = Vec3::Y * G + bend * v * v;
        ups.push((push - d * push.dot(d)).normalize_or(Vec3::Y));
    }
    for _ in 0..14 {
        ups = (0..n).map(|i| (ups[i.saturating_sub(1)] + ups[i] * 1.5 + ups[(i + 1).min(n - 1)]).normalize_or(Vec3::Y)).collect();
    }
    let rails = (0..n).map(|i| { let d = dir(i); let u = ups[i]; Rail { at: line[i], dir: d, up: (u - d * u.dot(d)).normalize_or(Vec3::Y) } }).collect();
    (rails, top as f32 / fine)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Taucht im Gang
    Dive,
    /// Auf der Felsinsel
    Walk,
    /// In der Lore: Weg und Tempo
    Ride { s: f32, v: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Cart,
    Chest,
    Pool,
}

pub struct Grotto {
    pub phase: Phase,
    tunnel: Vec<Vec3>,
    rails: Vec<Rail>,
    top: f32,
    held: bool,
    now: Option<Spot>,
    chest: f32,
    open: bool,
    /// „Oben“ der Kamera, im Looping dreht es sich mit
    up: Vec3,
    tick: i32,
}

/// Wohin es aus der Höhle geht.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Exit {
    /// Zurück durch den Gang in den See
    Lake,
    /// Mit der Lore ans Licht
    Light,
    /// Aus dem Labyrinth: durch den Wasserfall, oben auf den Fels, zur Zwergenmine
    Falls,
    Top,
    Gallery,
    /// Die Stollenbahn schießt durch den Wasserfall ins Freie
    Burst,
    /// Aus der Edelsteinhöhle ans Seil unter diesem Baumstumpf
    Rope(usize),
    /// Aus dem Büro zum Gullydeckel; `true`: hinausgeworfen
    Hatch(bool),
    /// Aus der Garage: am Steuer des U-Boots, durch den Schacht
    Sub,
    Dock,
    /// Aus der Leuchthöhle in den See
    Glow,
    /// Aus dem Ameisenbau, noch immer winzig
    Nest,
    /// Vom Gang zum Mond zurück durch den Spalt, aus der Waldhütte vor die Tür
    Crag,
    Hut,
}

impl Grotto {
    pub fn new(p: &mut Player, cam: &mut Camera, looted: bool) -> Self {
        let (rails, top) = track();
        let mut g = Grotto { phase: Phase::Dive, tunnel: tunnel(), rails, top, held: true, now: None, chest: looted as i32 as f32, open: looted, up: Vec3::Y, tick: 0 };
        p.enter(State::Swim);
        (p.trip, p.roll, p.deep, p.suit, p.coat, p.pilot) = (None, 0.0, true, true, false, false);
        g.dive(p, cam, 3.0, 1.0);
        g
    }

    /// Stellt die Figur `s` Meter weit in den Gang.
    fn dive(&mut self, p: &mut Player, cam: &mut Camera, s: f32, way: f32) {
        self.phase = Phase::Dive;
        let (at, d) = self.along(s);
        p.enter(State::Swim);
        p.deep = true;
        (p.pos, p.vel) = (HALL + at - Vec3::Y * 0.7, Vec3::ZERO);
        p.face = flat(d * way).normalize_or(vec2(0.0, -1.0));
        (cam.yaw, cam.pitch) = (p.face.x.atan2(-p.face.y), 0.10);
        cam.focus = p.pos + Vec3::Y * 0.8;
        cam.eye = cam.focus - vec3(p.face.x, 0.0, p.face.y) * 2.6;
    }

    fn along(&self, s: f32) -> (Vec3, Vec3) {
        let k = s.clamp(0.0, self.tunnel.len() as f32 - 1.01);
        let i = k as usize;
        let d = self.tunnel[i + 1] - self.tunnel[i];
        (self.tunnel[i] + d * k.fract(), d.normalize())
    }

    /// Nächste Stelle des Gangs: Weg und Lage der Mitte.
    fn nearest(&self, q: Vec3) -> (f32, Vec3) {
        self.tunnel.windows(2).enumerate().map(|(i, w)| {
            let d = w[1] - w[0];
            let k = ((q - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            (i as f32 + k, w[0] + d * k)
        }).min_by(|a, b| a.1.distance_squared(q).total_cmp(&b.1.distance_squared(q))).unwrap()
    }

    fn rail(&self, s: f32) -> (Vec3, Vec3, Vec3) {
        rail(&self.rails, s, FINE)
    }

    /// Richtung des Gangs ein Stück voraus, für die Bilder.
    pub fn ahead(&self, p: Vec3) -> Vec2 {
        let (way, _) = self.nearest(p - HALL + Vec3::Y * 0.7);
        flat(self.along(way + 1.5).1)
    }

    /// Setzt die Figur gleich in die Lore.
    pub fn sit(&mut self, p: &mut Player) {
        self.phase = Phase::Ride { s: 2.0, v: 0.5 };
        p.enter(State::Tour);
        p.tour = Some(Tour::Cart);
    }

    fn length(&self) -> f32 {
        (self.rails.len() - 1) as f32 / FINE
    }

    /// Beschriftung der Aktionstaste.
    pub fn offer(&self) -> &'static str {
        match self.now {
            Some(Spot::Cart) => "IN DIE LORE STEIGEN",
            Some(Spot::Chest) => "TRUHE ÖFFNEN",
            Some(Spot::Pool) => "ZURÜCKTAUCHEN",
            None => "",
        }
    }

    pub fn wet(&self) -> bool {
        self.phase == Phase::Dive
    }

    /// Dämmerung und Schein der Kristalle.
    pub fn gloom(&self) -> (f32, Vec3) {
        match self.phase {
            Phase::Dive => (0.42, vec3(0.05, 0.22, 0.26)),
            _ => (0.50, vec3(0.42, 0.30, 0.22)),
        }
    }

    pub fn mark(&self) -> Option<Vec3> {
        Some(HALL + match self.now? {
            Spot::Cart => self.rails[4].at + Vec3::Y * 1.7,
            Spot::Chest => CHEST + Vec3::Y * 1.2,
            Spot::Pool => ISLE + Vec3::Y * 0.8,
        })
    }

    pub fn shadow(&self) -> Option<f32> {
        (self.phase == Phase::Walk).then_some(HALL.y + 0.05)
    }

    /// Ein Zeitschritt; am Ende steht, wohin es hinausgeht.
    pub fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.tick += 1;
        p.gesture = Gesture::None;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        self.chest += (self.open as i32 as f32 - self.chest).clamp(-2.0 * DT, 2.0 * DT);
        let press = pad.act && !self.held;
        self.held = pad.act;
        self.now = None;
        p.lean = Vec2::ZERO;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.7, 1.1);
        cam.fov = 1.05;
        match self.phase {
            Phase::Dive => {
                self.up = Vec3::Y;
                self.swim(p, s, cam, bits, pad)
            }
            Phase::Walk => {
                self.up = Vec3::Y;
                self.walk(p, s, cam, pad, press);
                None
            }
            Phase::Ride { s: way, v } => self.ride(p, s, cam, bits, way, v),
        }
    }

    fn swim(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        let mid = p.pos - HALL + Vec3::Y * 0.7;
        let (way, _) = self.nearest(mid);
        let (_, along) = self.along(way);
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        // Der Gang steigt und fällt, die Figur folgt ihm von selbst
        let mut want = vec3(dir.x, 0.0, dir.y);
        let on = dir.dot(flat(along).normalize_or_zero());
        want.y = along.y * on * 1.1 + if pad.jump_held { 0.7 } else if pad.dive { -0.7 } else { 0.0 };
        // Am steilen Ende geht es mit jedem Zug nach oben
        if way > self.tunnel.len() as f32 - 9.0 && on > 0.2 {
            want.y = want.y.max(0.8);
        }
        let v = want * SWIM * if pad.run { 1.35 } else { 1.0 };
        p.vel += (v - p.vel) * (1.0 - (-3.5 * DT).exp());
        let mut q = mid + p.vel * DT;
        let (way, core) = self.nearest(q);
        let off = q - core;
        if off.length() > TUBE - 0.85 {
            q = core + off.normalize() * (TUBE - 0.85);
        }
        p.pos = HALL + q - Vec3::Y * 0.7;
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-7.0 * DT).exp())).rotate(p.face).normalize();
        }
        p.anim += DT * (0.5 + 0.5 * p.vel.length() / SWIM);
        p.deep = true;
        if self.tick % 34 < 6 && self.tick % 3 == 0 {
            let k = hash(self.tick, 5, 3);
            bits.push(Bit { pos: p.pos + vec3(unit(k) * 0.2 - 0.1, 1.3, unit(k >> 9) * 0.2 - 0.1), vel: Vec3::Y * 0.6, life: 1.4, kind: Bits::Bubble });
        }
        // Kamera bleibt im Gang
        let focus = p.pos + Vec3::Y * 0.8;
        cam.focus += (focus - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let eye = cam.focus - vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos()) * 2.9 - HALL;
        let (_, core) = self.nearest(eye);
        cam.eye = HALL + core + (eye - core).clamp_length_max(TUBE - 0.55);
        if way > self.tunnel.len() as f32 - 2.2 {
            self.phase = Phase::Walk;
            p.enter(State::Ground);
            p.deep = false;
            (p.pos, p.vel, p.face) = (HALL + ISLE + vec3(0.0, 0.0, -POOL - 0.7), Vec3::ZERO, vec2(0.0, -1.0));
            (cam.yaw, cam.pitch) = (0.0, 0.32);
            cam.focus = p.pos + Vec3::Y * 1.2;
            s.noises.push(Noise::Splash);
            s.message = Some(("EINE GROTTE! WAS IST DAS FÜR EIN GLEIS?".to_string(), 3.2));
            if !std::mem::replace(&mut s.caved, true) {
                s.points += 25;
            }
        } else if way < 0.8 {
            return Some(Exit::Lake);
        }
        None
    }

    fn walk(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, pad: &Pad, press: bool) {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let want = dir * if pad.run { 5.0 } else { 2.6 };
        let v = flat(p.vel);
        let v = v + (want - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - HALL);
        let mut q = old + v * DT;
        let mid = flat(ISLE);
        let r = (q - mid).length();
        q = mid + (q - mid).normalize_or(Vec2::X) * r.clamp(POOL + 0.35, SHORE - 0.6);
        // Lore und Truhe
        for (at, half) in [(flat(self.rails[4].at), vec2(0.65, 1.0)), (flat(CHEST), vec2(0.35, 0.55))] {
            let near = q.clamp(at - half, at + half);
            let d = q - near;
            if d.length() < 0.3 {
                q = near + d.normalize_or((q - at).normalize_or(Vec2::X)) * 0.3;
            }
        }
        p.pos = HALL + vec3(q.x, 0.0, q.y);
        p.vel = vec3(q.x - old.x, 0.0, q.y - old.y) / DT;
        p.anim += (q - old).length();
        let far = |at: Vec3| flat(at).distance(q);
        self.now = if far(self.rails[4].at) < 2.0 { Some(Spot::Cart) } else if !self.open && far(CHEST) < 1.7 { Some(Spot::Chest) } else if far(ISLE) < POOL + 0.9 { Some(Spot::Pool) } else { None };
        if press {
            match self.now {
                Some(Spot::Cart) => {
                    self.phase = Phase::Ride { s: 2.0, v: 0.5 };
                    p.enter(State::Tour);
                    p.tour = Some(Tour::Cart);
                    s.noises.push(Noise::Clang);
                    s.message = Some(("FESTHALTEN!".to_string(), 2.0));
                }
                Some(Spot::Chest) => {
                    self.open = true;
                    s.looted = true;
                    s.coins += 5;
                    s.points += 50;
                    s.noises.push(Noise::Found);
                    s.message = Some(("EIN SCHATZ! FÜNF GOLDMÜNZEN! +50".to_string(), 3.2));
                }
                Some(Spot::Pool) => {
                    let end = self.tunnel.len() as f32 - 6.0;
                    self.dive(p, cam, end, -1.0);
                    s.noises.push(Noise::Splash);
                    return;
                }
                None => {}
            }
        }
        let want = p.pos + Vec3::Y * 1.2;
        cam.focus += (want - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let eye = cam.focus - vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos()) * 4.2 - HALL;
        // In der Halle bleiben
        let k = (eye / SIZE).length();
        let eye = if k > 0.86 { eye * (0.86 / k) } else { eye };
        cam.eye = HALL + vec3(eye.x, eye.y.max(0.35), eye.z);
    }

    fn ride(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, way: f32, v: f32) -> Option<Exit> {
        let (_, d, _) = self.rail(way);
        let v = if way < self.top { v + (LIFT - v) * (1.5 * DT) } else { v + (-d.y * G - 0.0025 * v * v) * DT };
        let v = v.clamp(if way < self.top { 0.3 } else { 6.0 }, FAST);
        let next = way + v * DT;
        let (at, d, up) = self.rail(next);
        p.pos = HALL + at + up * 0.18;
        p.vel = d * v;
        p.face = flat(d).normalize_or(p.face);
        // Ganze Lage der Lore für die Figur
        p.tilt = Quat::from_mat3(&Mat3::from_cols(up.cross(d), up, d)) * Quat::from_rotation_y(crate::drive::yaw_of(p.face)).inverse();
        p.anim += DT;
        let clack = if next < self.top { 0.8 } else { 6.0 };
        if (next / clack) as i32 != (way / clack) as i32 {
            s.noises.push(if next < self.top { Noise::Pop } else { Noise::Clang });
        }
        if v > 12.0 && self.tick % 3 == 0 {
            // Funken an den Rädern
            let side = up.cross(d) * if self.tick % 2 == 0 { 0.4 } else { -0.4 };
            bits.push(Bit { pos: HALL + at + side, vel: -d * 2.0 + Vec3::Y, life: 0.35, kind: Bits::Spark });
        }
        if way < self.top && next >= self.top {
            s.noises.push(Noise::Whistle);
            s.message = Some(("UUUUND LOS!".to_string(), 1.8));
        }
        self.phase = Phase::Ride { s: next, v };
        // Kamera sitzt hinter der Lore und kippt weich mit
        let soft = 1.0 - (-7.0 * DT).exp();
        self.up = (self.up + (up - self.up) * soft).normalize_or(up);
        let (back, _, bu) = self.rail((next - 4.4).max(0.0));
        let start = smooth(0.0, 6.0, next);
        let eye = back + bu * 2.3 - d * (1.0 - start) * 2.5;
        cam.eye += (HALL + eye - cam.eye) * (1.0 - (-14.0 * DT).exp());
        let (front, ..) = self.rail(next + 2.5);
        cam.focus = HALL + front + up * 1.0;
        cam.fov = 1.05 + 0.25 * smooth(8.0, FAST, v);
        cam.yaw = p.face.x.atan2(-p.face.y);
        if next >= self.length() - 1.5 {
            s.coasted += 1;
            s.points += 40;
            return Some(Exit::Light);
        }
        None
    }

    /// Feste Teile: Nummer in `parts` und Lage.
    pub fn frames(&self, time: f32) -> Vec<(usize, Mat4)> {
        let at = |v: Vec3| Mat4::from_translation(HALL + v);
        if self.phase == Phase::Dive {
            return vec![(0, at(Vec3::ZERO))];
        }
        let mut out: Vec<(usize, Mat4)> = (1..=4).map(|k| (k, at(Vec3::ZERO))).collect();
        out.push((5, at(ISLE - Vec3::Y * (0.12 + 0.02 * (time * 1.5).sin()))));
        out.push((7, at(CHEST)));
        out.push((8, at(CHEST + vec3(-0.30, 0.45, 0.0)) * Mat4::from_rotation_z(1.7 * self.chest)));
        let s = if let Phase::Ride { s, .. } = self.phase { s } else { 2.0 };
        // Zwei Loren hintereinander
        for back in [0.0, 1.75] {
            let (p, d, u) = self.rail((s - back).max(0.2));
            let m = Mat3::from_cols(u.cross(d), u, d);
            out.push((6, Mat4::from_translation(HALL + p) * Mat4::from_mat3(m)));
        }
        out
    }

    /// Fische im Gang.
    pub fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        if self.phase != Phase::Dive {
            return Vec::new();
        }
        (0..9).map(|i| {
            let k = hash(i, 8, 2);
            let back = i % 2 == 0;
            let span = self.tunnel.len() as f32 - 12.0;
            let s = (unit(k) * span + time * (0.5 + 0.5 * unit(k >> 9)) * if back { -1.0 } else { 1.0 }).rem_euclid(span) + 2.0;
            let (at, d) = self.along(s);
            let d = if back { -d } else { d };
            let a = unit(k >> 14) * TAU;
            let off = vec3(a.cos() * 1.3, a.sin() * 1.3, 0.0);
            let turn = Quat::from_rotation_y(d.x.atan2(d.z) + 0.15 * (time * 6.0 + i as f32).sin());
            (if i % 3 == 0 { Item::Carp } else { Item::Perch }, Mat4::from_rotation_translation(turn, HALL + at + off))
        }).collect()
    }

    /// Licht am Ende des Gleises und im Tauchgang.
    pub fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        let disc = |at: Vec3, d: Vec3, r: f32, color: fn() -> Glow| {
            let u = d.any_orthonormal_vector() * r;
            let v = d.cross(u);
            (0..8).map(|k| {
                let p = |a: f32| HALL + at + u * a.cos() + v * a.sin();
                let a = k as f32 / 8.0 * TAU;
                ([HALL + at, p(a), p(a + TAU / 16.0), p(a + TAU / 8.0)], color(), 1.1)
            }).collect::<Vec<_>>()
        };
        if self.phase == Phase::Dive {
            let (at, d) = self.along(0.0);
            return disc(at - d * 0.3, d, TUBE + 0.6, || Glow::Sky);
        }
        let last = self.rails.last().unwrap();
        let mut out = disc(last.at + Vec3::Y * 0.9 + last.dir * 0.4, -last.dir, 2.5, || Glow::Sky);
        out.extend(disc(last.at + Vec3::Y * 0.9 + last.dir * 0.3, -last.dir, 1.7, || Glow::Sun));
        out
    }
}

impl Under for Grotto {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        Grotto::step(self, p, s, cam, bits, pad)
    }
    fn up(&self) -> Vec3 {
        self.up
    }
    fn offer(&self) -> &'static str {
        Grotto::offer(self)
    }
    fn wet(&self) -> bool {
        Grotto::wet(self)
    }
    fn gloom(&self) -> (f32, Vec3) {
        Grotto::gloom(self)
    }
    fn mark(&self) -> Option<Vec3> {
        Grotto::mark(self)
    }
    fn shadow(&self) -> Option<f32> {
        Grotto::shadow(self)
    }
    fn frames(&self, time: f32) -> Vec<(usize, Mat4)> {
        Grotto::frames(self, time)
    }
    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        Grotto::extras(self, time)
    }
    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        Grotto::glows(self)
    }
}

/// Eingang am Grund des Sees mit dem Sprungturm: Fuß und Blickrichtung hinaus.
pub fn mouth(w: &World) -> (Vec3, Vec2) {
    let t = &w.places().tower;
    let q = t.place(4.6, 11.0);
    (vec3(q.x, w.height(q.x, q.y), q.y), -t.dir)
}

pub fn offers(p: &Player, w: &World, out: &mut Vec<Offer>) {
    let (at, d) = mouth(w);
    let front = at + vec3(d.x, 0.0, d.y) * 0.8;
    if p.state == State::Swim && flat(front - p.pos).length() < 3.0 {
        out.insert(0, Offer::Fun(crate::fun::Fun::Cave));
    }
}

/// Aufsteigende Blasen verraten den Eingang.
pub fn bubble(w: &World, tick: i32, p: Vec3) -> Option<Bit> {
    let (at, d) = mouth(w);
    let k = hash(tick, 7, 13);
    (tick % 9 == 0 && tick / 9 % 14 < 9 && at.distance(p) < 45.0).then(|| Bit { pos: at + vec3(d.x, 0.0, d.y) * 0.7 + vec3(unit(k) - 0.5, 1.2, unit(k >> 8) - 0.5) * 0.8, vel: Vec3::Y, life: 4.0, kind: Bits::Bubble })
}

const ROCK: Vec3 = vec3(0.42, 0.38, 0.46);

/// Leuchtende Kristalle.
pub fn crystals(m: &mut Model, at: Vec3, n: Vec3, k: i32, size: f32) {
    let c = [vec3(0.5, 2.6, 2.6), vec3(2.4, 0.8, 2.6), vec3(2.8, 1.9, 0.6), vec3(0.8, 2.6, 1.0)][k.rem_euclid(4) as usize];
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    for i in 0..4 {
        let q = hash(k, i, 9);
        let a = unit(q) * TAU;
        let d = (n + (u * a.cos() + v * a.sin()) * 0.55 * unit(q >> 8)).normalize();
        let l = size * (0.5 + 0.6 * unit(q >> 15));
        let foot = at + (u * a.cos() + v * a.sin()) * size * 0.16;
        m.rod(foot - d * 0.1, foot + d * l * 0.75, size * 0.11, size * 0.12, 5, c, 0.0);
        m.rod(foot + d * l * 0.75, foot + d * l, size * 0.12, 0.004, 5, c * 1.15, 0.0);
    }
}

/// Mauerwerk des Eingangs am Seegrund.
pub fn mouth_model() -> Model {
    let mut m = Model::default();
    for k in 0..9 {
        let a = PI * k as f32 / 8.0;
        let r = 0.55 + 0.18 * unit(hash(k, 1, 4));
        m.blob(vec3(a.cos() * 1.45, a.sin() * 1.55 + 0.1, 0.0), vec3(r, r, r * 1.2), 0.25, 1, true, ROCK * (0.85 + 0.3 * unit(hash(k, 2, 4))), 1.0, k);
    }
    m.blob(vec3(0.0, 0.5, -1.5), vec3(2.2, 1.7, 1.5), 0.22, 2, true, ROCK * 0.8, 1.0, 21);
    m.disc(vec3(0.0, 0.85, 0.12), Vec3::Z, 1.35, 14, vec3(0.02, 0.05, 0.08), 0.0);
    crystals(&mut m, vec3(1.5, 0.1, 0.7), vec3(0.2, 1.0, 0.3), 0, 0.8);
    crystals(&mut m, vec3(-1.6, 0.1, 0.6), vec3(-0.2, 1.0, 0.3), 1, 0.7);
    m
}

/// Teile der Höhle: Gang, Halle, Insel, Gleis, Kristalle, Becken, Lore, Truhe, Deckel.
pub fn parts() -> Vec<Model> {
    let path = tunnel();
    let mut out = Vec::new();
    // Gang, Wände nach innen
    let mut m = Model::default();
    const N: i32 = 12;
    let ring = |i: usize, k: i32| {
        let d = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize();
        let u = Vec3::X.cross(d).normalize();
        let v = d.cross(u);
        let a = k as f32 / N as f32 * TAU;
        path[i] + (u * a.cos() + v * a.sin()) * (TUBE + 0.55 * unit(hash(i as i32, k.rem_euclid(N), 31)))
    };
    for i in 0..path.len() - 1 {
        for k in 0..N {
            let q = hash(i as i32, k, 33);
            let mid = path[i];
            let c = [ring(i, k), ring(i, k + 1), ring(i + 1, k + 1), ring(i + 1, k)];
            let out = mid + (c[0] - mid) * 8.0;
            m.plate(c, out, ROCK * vec3(0.9, 1.05, 1.0) * (0.72 + 0.45 * unit(q)));
            if q % 23 == 0 {
                let n = (mid - c[0]).normalize();
                crystals(&mut m, c[0] + n * 0.05, n, q as i32 >> 8 & 3, 0.75);
            } else if q % 17 == 0 && c[0].y < mid.y - 1.0 {
                // Wasserpflanzen
                for l in 0..3 {
                    let at = c[0] + vec3(0.12 * l as f32, 0.0, 0.1 * l as f32);
                    m.rod(at, at + vec3(0.1 * l as f32 - 0.1, 0.9 + 0.2 * l as f32, 0.1), 0.05, 0.01, 4, vec3(0.20, 0.62, 0.30), 0.0);
                }
            }
        }
    }
    out.push(m);
    // Halle
    let mut m = Model::default();
    let mut lights = Model::default();
    let (nu, nv) = (36, 18);
    let wall = |i: i32, j: i32| {
        let (a, b) = (i as f32 / nu as f32 * TAU, (j as f32 / nv as f32 - 0.5) * PI);
        let k = 1.0 + 0.09 * unit(hash(i.rem_euclid(nu), j, 41));
        vec3(b.cos() * a.cos(), b.sin(), b.cos() * a.sin()) * SIZE * k
    };
    for i in 0..nu {
        for j in 0..nv {
            let c = [wall(i, j), wall(i + 1, j), wall(i + 1, j + 1), wall(i, j + 1)];
            let mid = (c[0] + c[2]) / 2.0;
            // Durchlass für den Tauchgang
            if path.iter().any(|p| p.distance(mid) < 4.5) {
                continue;
            }
            let q = hash(i, j, 43);
            let band = 0.85 + 0.15 * (mid.y * 0.7).sin();
            let color = ROCK * mix3(vec3(1.15, 0.92, 0.80), vec3(0.75, 0.85, 1.15), smooth(-14.0, 14.0, mid.y));
            m.plate(c, mid * 1.6, color * band * (0.75 + 0.35 * unit(q)));
            let n = -mid.normalize();
            if q % 9 == 0 && mid.y > -11.0 {
                crystals(&mut lights, mid * 0.98, n, q as i32 >> 7 & 3, 1.6 + 1.3 * unit(q >> 12));
            }
            if mid.y > 9.0 && q % 3 == 0 {
                // Tropfsteine, aber nicht im Weg der Bahn
                let l = 1.2 + 2.8 * unit(q >> 10);
                m.rod(mid * 1.02, mid * 1.02 - Vec3::Y * l, 0.55, 0.05, 6, color * 0.9, 0.6);
            }
        }
    }
    // Dunkler See unten
    m.disc(vec3(0.0, -14.0, 0.0), Vec3::Y, 40.0, 24, vec3(0.05, 0.20, 0.28), 0.0);
    out.push(m);
    // Insel
    let mut m = Model::default();
    const E: i32 = 22;
    let edge = |k: i32, r: f32, y: f32| { let a = k as f32 / E as f32 * TAU; ISLE + vec3(a.cos() * r, y, a.sin() * r) };
    let rough = |k: i32| SHORE + 0.9 * unit(hash(k.rem_euclid(E), 2, 51));
    for k in 0..E {
        let q = hash(k, 3, 51);
        let c = vec3(0.50, 0.45, 0.44) * (0.85 + 0.25 * unit(q));
        let half = (POOL + SHORE) / 2.0;
        m.plate([edge(k, POOL, 0.0), edge(k + 1, POOL, 0.0), edge(k + 1, half, 0.0), edge(k, half, 0.0)], ISLE - Vec3::Y * 5.0, c);
        m.plate([edge(k, half, 0.0), edge(k + 1, half, 0.0), edge(k + 1, rough(k + 1), 0.0), edge(k, rough(k), 0.0)], ISLE - Vec3::Y * 5.0, c * 0.94);
        // Beckenrand nach innen, Felsfuß nach außen
        m.plate([edge(k, POOL, 0.0), edge(k + 1, POOL, 0.0), edge(k + 1, POOL, -0.6), edge(k, POOL, -0.6)], edge(k, POOL + 3.0, -0.3), c * 0.8);
        let foot = [edge(k, rough(k), 0.0), edge(k + 1, rough(k + 1), 0.0), edge(k + 1, 5.0, -15.0), edge(k, 5.0, -15.0)];
        m.plate(foot, ISLE - Vec3::Y * 7.0, c * 0.7);
        if k % 2 == 0 {
            m.blob(edge(k, POOL + 0.12, 0.02), vec3(0.24, 0.14, 0.24), 0.25, 1, true, c * 1.15, 0.8, k);
        }
    }
    // Bahnsteig, Laterne und Schild
    for k in 0..7 {
        m.cuboid(ISLE + vec3(3.35, 0.06, -3.0 + 0.75 * k as f32), vec3(0.42, 0.06, 0.34), vec3(0.52, 0.34, 0.18) * (0.9 + 0.05 * (k % 3) as f32));
    }
    let post = ISLE + vec3(2.9, 0.0, 2.4);
    m.rod(post, post + Vec3::Y * 2.4, 0.06, 0.05, 6, vec3(0.36, 0.23, 0.13), 0.3);
    m.cuboid(post + vec3(0.0, 2.55, 0.0), vec3(0.14, 0.18, 0.14), vec3(2.9, 2.1, 0.9));
    m.cuboid(post + vec3(0.0, 2.77, 0.0), vec3(0.19, 0.04, 0.19), vec3(0.22, 0.22, 0.26));
    m.cuboid(post + vec3(0.0, 1.55, -0.08), vec3(0.62, 0.26, 0.03), vec3(0.62, 0.42, 0.22));
    // Pfeil auf dem Schild zeigt zum Gleis
    m.cuboid(post + vec3(-0.05, 1.55, -0.12), vec3(0.32, 0.05, 0.02), vec3(0.95, 0.90, 0.80));
    out.push(m);
    // Gleis mit Schwellen und Stützen
    let mut m = Model::default();
    let (rails, _) = track();
    ties(&mut m, &rails);
    for (i, q) in rails.iter().enumerate() {
        let side = q.up.cross(q.dir);
        if i % 9 == 4 && q.up.y > 0.5 {
            // Holzbock bis zum Wasser, außer auf der Insel
            let isle = flat(q.at - ISLE).length() < SHORE + 0.5;
            let low = if isle { 0.0 } else { -14.2 };
            if q.at.y - low > 0.8 && !rails.iter().enumerate().any(|(k, r)| k.abs_diff(i) > 14 && r.at.y < q.at.y - 0.5 && flat(r.at - q.at).length() < 1.7) {
                for s in [-0.5, 0.5] {
                    let head = q.at + side * s - q.up * 0.12;
                    let foot = vec3(head.x + side.x * s * 0.9, low, head.z + side.z * s * 0.9);
                    m.rod(foot, head, 0.11, 0.09, 5, vec3(0.38, 0.24, 0.13), 0.4);
                }
                let mut y = q.at.y - 1.6;
                while y > low + 1.0 {
                    m.rod(vec3(q.at.x - side.x * 0.75, y, q.at.z - side.z * 0.75), vec3(q.at.x + side.x * 0.75, y - 0.7, q.at.z + side.z * 0.75), 0.06, 0.06, 4, vec3(0.34, 0.21, 0.12), 0.4);
                    y -= 3.0;
                }
            }
        }
    }
    out.push(m);
    out.push(lights);
    // Wasser im Becken
    let mut m = Model::default();
    m.disc(Vec3::ZERO, Vec3::Y, POOL + 0.05, 18, vec3(0.14, 0.52, 0.62), 0.0);
    out.push(m);
    out.push(cart());
    out.extend(chest());
    out
}

/// Schienen und Schwellen.
pub fn ties(m: &mut Model, rails: &[Rail]) {
    for (i, q) in rails.iter().enumerate() {
        let side = q.up.cross(q.dir);
        if let Some(n) = rails.get(i + 1) {
            let far = n.up.cross(n.dir);
            for s in [-0.42, 0.42] {
                m.rod(q.at + side * s, n.at + far * s, 0.045, 0.045, 4, STEEL * 1.1, 0.0);
            }
        }
        if i % 2 == 0 {
            m.block(q.at - q.up * 0.09, side * 0.62, q.up * 0.05, q.dir * 0.11, vec3(0.44, 0.28, 0.15) * (0.85 + 0.25 * unit(hash(i as i32, 1, 6))));
        }
    }
}

/// Lore, Räder auf Schienenhöhe, Laterne nach +Z.
pub fn cart() -> Model {
    let mut m = Model::default();
    let (iron, wood) = (vec3(0.36, 0.38, 0.44), vec3(0.56, 0.34, 0.17));
    m.cuboid(vec3(0.0, 0.24, 0.0), vec3(0.46, 0.05, 0.72), iron);
    for s in [-1.0, 1.0] {
        m.block(vec3(s * 0.52, 0.55, 0.0), vec3(0.03, 0.0, 0.0), vec3(s * 0.05, 0.29, 0.0), Vec3::Z * 0.76, wood);
        m.block(vec3(0.0, 0.55, s * 0.76), Vec3::X * 0.52, vec3(0.0, 0.29, s * 0.05), vec3(0.0, 0.0, 0.03), wood * 0.9);
        m.cuboid(vec3(s * 0.57, 0.84, 0.0), vec3(0.04, 0.03, 0.80), iron * 1.2);
        m.cuboid(vec3(0.0, 0.84, s * 0.81), vec3(0.60, 0.03, 0.04), iron * 1.2);
        for z in [-0.45, 0.45] {
            m.rod(vec3(s * 0.40, 0.17, z), vec3(s * 0.49, 0.17, z), 0.17, 0.17, 10, iron * 0.7, 0.0);
        }
    }
    m.cuboid(vec3(0.0, 0.62, 0.84), vec3(0.09, 0.09, 0.05), vec3(2.9, 2.3, 1.1));
    m
}

/// Truhe und Deckel, Scharnier an der Wandseite.
pub fn chest() -> [Model; 2] {
    let wood = vec3(0.56, 0.34, 0.17);
    let mut out = [Model::default(), Model::default()];
    let mut m = Model::default();
    m.cuboid(vec3(0.0, 0.23, 0.0), vec3(0.32, 0.22, 0.50), wood);
    for z in [-0.38, 0.0, 0.38] {
        m.cuboid(vec3(0.0, 0.23, z), vec3(0.335, 0.225, 0.04), vec3(0.80, 0.62, 0.20));
    }
    for k in 0..12 {
        let q = hash(k, 1, 71);
        m.rod(vec3(unit(q) * 0.5 - 0.25, 0.44, unit(q >> 9) * 0.8 - 0.4), vec3(unit(q) * 0.5 - 0.25, 0.475, unit(q >> 9) * 0.8 - 0.4), 0.07, 0.07, 7, vec3(1.6, 1.2, 0.3), 0.0);
    }
    out[0] = m;
    let mut m = Model::default();
    m.cuboid(vec3(0.32, 0.08, 0.0), vec3(0.33, 0.09, 0.51), wood * 1.1);
    for z in [-0.38, 0.0, 0.38] {
        m.cuboid(vec3(0.32, 0.085, z), vec3(0.34, 0.10, 0.04), vec3(0.80, 0.62, 0.20));
    }
    out[1] = m;
    out
}

fn mix3(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    a + (b - a) * k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::world::WATER;

    /// Das Gleis bleibt in der Halle, ist nirgends geknickt und stößt nirgends an sich selbst.
    #[test]
    fn track_is_smooth_and_inside() {
        let (rails, top) = track();
        assert!(top > 20.0);
        for (i, r) in rails.iter().enumerate() {
            assert!((r.at / SIZE).length() < 0.97, "bei {i} außerhalb: {}", r.at);
            assert!(r.at.y > -13.0);
            if let Some(n) = rails.get(i + 1) {
                assert!(r.dir.dot(n.dir) > 0.97 && r.up.dot(n.up) > 0.90, "Knick bei {i}: {} {} an {}", r.dir.dot(n.dir), r.up.dot(n.up), r.at);
            }
            for (k, q) in rails.iter().enumerate().skip(i + 16) {
                let d = q.at - r.at;
                // Übereinander braucht es Kopfhöhe
                assert!(d.length() > 1.5 && (flat(d).length() > 1.3 || d.y.abs() > 2.4), "{i} und {k} zu nah: {} {}", r.at, q.at);
            }
        }
        let down = rails.iter().filter(|r| r.up.y < -0.8).count();
        assert!(down >= 4, "kein Looping");
    }

    /// Vom See durch den Gang, Truhe öffnen, mit der Lore hinaus und zurück in den See.
    #[test]
    fn cave_leads_to_the_mine_ride() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let (at, d) = mouth(&g.world);
            assert!(at.y < -2.6, "Welt {seed}: Eingang zu flach, {at}");
            g.player.enter(State::Swim);
            g.player.deep = true;
            g.player.pos = at + vec3(d.x, 0.0, d.y) * 1.5 + Vec3::Y * 0.4;
            g.stream(usize::MAX);
            let act = Pad { act: true, ..Default::default() };
            (0..4).for_each(|_| g.step(&Pad::default()));
            (0..4).for_each(|_| g.step(&act));
            assert!(g.grotto.is_some(), "Welt {seed}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            let phase = |g: &Game| g.grotto.as_ref().map(|q| q.phase);
            for i in 0..120 * 40 {
                if phase(&g) == Some(Phase::Walk) {
                    break;
                }
                // Immer dem Gang nach schauen
                let q = g.grotto.as_ref().expect("noch in der Höhle");
                let (way, _) = q.nearest(g.player.pos - HALL + Vec3::Y * 0.7);
                let f = flat(q.along(way + 1.5).1);
                g.cam.yaw = f.x.atan2(-f.y);
                g.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                assert!(i < 120 * 39, "Welt {seed}: im Gang stecken geblieben bei {way}");
            }
            let go = |g: &mut Game, to: Vec3| {
                for _ in 0..120 * 8 {
                    let d = flat(HALL + to - g.player.pos);
                    // Um das Becken herum
                    let r = flat(g.player.pos - HALL - ISLE);
                    let around = vec2(-r.y, r.x).normalize() * if vec2(-r.y, r.x).dot(d) > 0.0 { 1.0 } else { -1.0 };
                    let d = if r.length() < POOL + 1.0 && r.dot(d) < 0.0 { around } else { d.normalize_or_zero() };
                    (g.cam.yaw, g.cam.pitch) = (d.x.atan2(-d.y), 0.3);
                    g.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                }
            };
            go(&mut g, CHEST);
            let coins = g.sports.coins;
            g.step(&act);
            assert!(g.sports.coins == coins + 5, "Welt {seed}: Truhe bei {} nicht erreicht", g.player.pos - HALL);
            g.step(&Pad::default());
            go(&mut g, vec3(4.6, 0.0, 31.0));
            g.step(&act);
            assert!(matches!(phase(&g), Some(Phase::Ride { .. })), "Welt {seed}: Lore nicht erreicht, {}", g.player.pos - HALL);
            let (mut fast, mut time) = (0.0f32, 0);
            while let Some(Phase::Ride { v, .. }) = phase(&g) {
                fast = fast.max(v);
                time += 1;
                g.step(&Pad::default());
                assert!(g.player.pos.is_finite() && g.cam.eye.is_finite() && time < 120 * 60);
            }
            assert!(fast > 14.0 && g.grotto.is_none() && !g.home, "Tempo {fast}");
            (0..120 * 4).for_each(|_| g.step(&Pad::default()));
            assert!(g.player.state == State::Swim && g.player.pos.y > -3.0, "Welt {seed}: {:?} {}", g.player.state, g.player.pos);
            assert!(g.sports.coasted == 1);
        }
    }

    /// Die Kamera bleibt auf der ganzen Fahrt über und hinter der Lore.
    #[test]
    fn camera_follows_through_the_loop() {
        let mut g = Game::new(1);
        g.enter_cave();
        g.grotto.as_mut().unwrap().sit(&mut g.player);
        let mut bad = Vec::new();
        while let Some(Phase::Ride { s, v }) = g.grotto.as_ref().map(|q| q.phase) {
            g.step(&Pad::default());
            let Some(q) = &g.grotto else { break };
            let (at, d, up) = q.rail(s);
            let e = g.cam.eye - HALL - at;
            if s > 8.0 && (e.dot(up) < 0.6 || e.dot(d) > -1.5 || q.up.dot(up) < 0.6) && bad.last().is_none_or(|b: &(f32, f32, f32, f32, f32, Vec3, Vec3)| s - b.0 > 1.5) {
                bad.push((s, v, e.dot(up), e.dot(d), q.up.dot(up), at, up));
            }
        }
        assert!(bad.is_empty(), "{bad:#.1?}");
    }

    /// Wer umkehrt, kommt wieder im See heraus.
    #[test]
    fn turning_back_leads_to_the_lake() {
        let mut g = Game::new(1);
        g.enter_cave();
        for _ in 0..120 * 8 {
            if g.grotto.is_none() {
                break;
            }
            g.cam.yaw = PI;
            g.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() });
        }
        assert!(g.grotto.is_none() && g.player.state == State::Swim && g.player.pos.y < WATER && g.player.pos.y > -6.0);
        (0..240).for_each(|_| g.step(&Pad::default()));
    }
}
