//! Versteckte Höhle im Berg, die auf dem Mond endet. Dort zieht es einen nur schwach nach unten, am Horizont
//! steht die Erde, und wer seine Flagge gefunden hat, kann sie hissen. Zurück geht es durch verschachtelte
//! Gänge zu einem Portal, das in der verschlossenen Waldhütte herauskommt.

use crate::den::Glow;
use crate::drive::yaw_of;
use crate::game::{Bit, Bits, Camera, DT, Game, Pad};
use crate::grotto::{Exit, Under, crystals};
use crate::mine::{Hollow, PIT, Tube};
use crate::models::{Item, Model};
use crate::player::{Gesture, Player, State};
use crate::relics::Solid;
use crate::sports::{Noise, Sports};
use crate::things::flat;
use crate::world::{World, hash, noise, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Mitte der Mondlandschaft und der Hüttenstube, weit weg von allem anderen
const LAND: Vec3 = vec3(0.0, -900.0, 0.0);
const ROOM: Vec3 = vec3(0.0, -1200.0, 0.0);
/// Ein Sechstel der Erdanziehung, Absprung und der wiegende Laufschritt
const PULL: f32 = 1.62;
const LEAP: f32 = 4.0;
const LOPE: f32 = 0.95;
/// So weit kommt man, dahinter liegen nur noch Hügel.
const EDGE: f32 = 57.0;
/// Krater: Ort, Halbmesser, Tiefe
const CRATERS: [(f32, f32, f32, f32); 12] = [
    (9.0, 2.0, 7.5, 1.9), (-14.0, 12.0, 5.5, 1.3), (24.0, -18.0, 11.0, 2.8), (-6.0, -20.0, 4.5, 1.1), (30.0, 18.0, 6.5, 1.6), (-36.0, 20.0, 9.0, 2.3),
    (8.0, 32.0, 5.0, 1.2), (2.0, -42.0, 8.5, 2.1), (-44.0, -4.0, 5.0, 1.2), (44.0, 2.0, 5.5, 1.3), (-16.0, 42.0, 6.0, 1.5), (19.0, 9.0, 2.6, 0.7),
];
/// Eingang in die Mondhöhle und Richtung hinaus, dahinter der Hügel
const DOOR: (Vec2, Vec2) = (vec2(-25.0, -23.0), vec2(0.707, 0.707));
const START: Vec2 = vec2(0.0, 20.0);
/// Richtung zur Erde
const EARTH: Vec3 = vec3(-0.16, 0.20, -1.0);
const SKY: f32 = 130.0;
/// Grauer Staub; gleicht das warme Sonnenlicht der Erde aus
const DUST: Vec3 = vec3(0.68, 0.75, 0.94);
const HISS: f32 = 1.6;

/// Mondhöhle: Gänge und Kammern; die letzte ist die mit dem Portal
const NODES: [(Vec2, f32, f32); 13] = [
    (vec2(0.0, -2.0), 1.4, 2.9), (vec2(0.0, 9.0), 4.0, 5.2), (vec2(-9.0, 13.0), 2.4, 3.6), (vec2(10.0, 12.0), 2.6, 3.8), (vec2(1.0, 20.0), 2.8, 4.2),
    (vec2(18.0, 20.0), 2.8, 4.0), (vec2(26.0, 16.0), 2.1, 3.2), (vec2(13.0, 29.0), 2.4, 3.6), (vec2(2.5, 31.0), 2.8, 4.0), (vec2(-8.5, 25.0), 2.4, 3.6),
    (vec2(-16.5, 20.0), 2.2, 3.4), (vec2(-6.0, 39.0), 2.3, 3.4), (vec2(-16.0, 46.0), 4.4, 5.8),
];
const PATHS: [(usize, usize); 13] = [(0, 1), (1, 2), (1, 3), (1, 4), (3, 5), (5, 6), (5, 7), (7, 8), (4, 8), (4, 9), (9, 10), (8, 11), (11, 12)];
/// Der richtige Weg durch die Gänge
const ROUTE: [usize; 6] = [0, 1, 4, 8, 11, 12];

/// Hüttenstube: halbe Grundfläche, Wand- und Firsthöhe, Platz des Portals an der Rückwand
const HALF: Vec2 = vec2(2.8, 2.6);
const WALL: f32 = 2.25;
const RIDGE: f32 = 3.9;
const RING: f32 = -0.55;
/// Möbel: Mitte und halbe Ausdehnung: Kamin, Bett, Tisch, Truhe
const FITTINGS: [(Vec2, Vec2); 4] = [(vec2(-2.45, 0.1), vec2(0.45, 0.80)), (vec2(2.15, -1.55), vec2(0.60, 1.05)), (vec2(2.25, 1.25), vec2(0.45, 0.55)), (vec2(-2.35, 1.95), vec2(0.40, 0.45))];

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

// ---------- Auf der Erde: Eingang und Flagge ----------

/// Eingang am Hang: Ort und Richtung hinaus
#[derive(Clone, Copy)]
pub struct Crag {
    pub pos: Vec3,
    pub dir: Vec2,
}

impl Crag {
    /// Hoch am steilsten Hang weit und breit, abseits der Piste. Ohne Waldhütte gäbe es kein Zurück.
    pub fn find(w: &World, taken: &[Vec3]) -> Option<Self> {
        w.grove.as_ref()?;
        let hill = w.places().hill;
        let fit = |p: Vec2, steep: f32| {
            let (h, rim, _) = w.sample(p.x, p.y);
            let g = w.slope(p.x, p.y, 3.0);
            let even = || (0..8).all(|k| { let q = p + Vec2::from_angle(k as f32 * TAU / 8.0) * 3.2; let (y, r, _) = w.sample(q.x, q.y); r - y < 0.05 && (y - h).abs() < 3.2 * steep * 2.0 });
            let calm = h > w.water(p.x, p.y) + 1.5 && rim - h < 0.05 && (steep..1.0).contains(&g.length()) && !w.wooded(p);
            let free = || taken.iter().all(|q| flat(*q).distance(p) > 12.0) && hill.is_none_or(|s| !crate::mountain::cleared(s.local(p)));
            (calm && even() && free() && w.vacant(p, 4.0)).then(|| (h, Crag { pos: vec3(p.x, h, p.y), dir: -g.normalize() }))
        };
        [0.34, 0.24, 0.15, 0.08].into_iter().find_map(|steep| {
            let on = hill.into_iter().flat_map(|s| { let top = s.place(0.0, crate::mountain::LONG); (0..14).flat_map(move |r| (0..40).map(move |k| top + Vec2::from_angle(k as f32 * TAU / 40.0) * (95.0 + 7.0 * r as f32))) });
            let off = (0..30).flat_map(|r| (0..36).map(move |k| Vec2::from_angle((k as f32 + 0.5 * (r % 2) as f32) * TAU / 36.0) * (50.0 + 6.0 * r as f32)));
            let best = |list: &mut dyn Iterator<Item = Vec2>| list.filter_map(|p| fit(p, steep)).max_by(|a, b| (a.0 - 0.15 * flat(a.1.pos).length()).total_cmp(&(b.0 - 0.15 * flat(b.1.pos).length()))).map(|q| q.1);
            best(&mut on.into_iter()).or_else(|| best(&mut off.into_iter()))
        })
    }

    fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.dir)), self.pos)
    }

    /// Felsblöcke am Hang, dazwischen ein dunkler Spalt hinter Ranken
    pub fn build(&self) -> (Model, Mat4, f32) {
        let mut m = Model::default();
        arch(&mut m, vec3(0.46, 0.45, 0.43), 17);
        m.blob(vec3(0.0, 1.3, -2.5), vec3(3.0, 2.5, 2.2), 0.24, 2, true, vec3(0.43, 0.42, 0.40), 1.0, 5);
        for k in 0..9 {
            let u = |s: i32| unit(hash(k, s, 77));
            let at = vec3(-1.25 + 0.31 * k as f32, 2.15 + 0.35 * u(1), 0.80 + 0.12 * u(8));
            // Ranken hängen vor dem Spalt
            let l = 0.75 + 0.95 * u(2);
            m.rod(at, at - Vec3::Y * l, 0.025, 0.012, 4, vec3(0.20, 0.33, 0.13), 0.0);
            for i in 0..6 {
                m.blob(at - Vec3::Y * l * (0.05 + 0.19 * i as f32) + Vec3::X * 0.06 * (i % 2 * 2 - 1) as f32, vec3(0.17, 0.12, 0.10), 0.3, 1, true, vec3(0.18, 0.37, 0.14) * (0.8 + 0.5 * u(3 + i)), 1.0, i);
            }
        }
        for (k, x) in [(0, 2.3_f32), (1, -2.4), (2, 1.9), (3, -1.9)] {
            m.blob(vec3(x, 0.35, 0.9 - 0.9 * (k / 2) as f32), vec3(0.75, 0.62, 0.65), 0.3, 2, true, vec3(0.20, 0.40, 0.17), 1.0, 30 + k);
        }
        (m, self.frame(), 5.0)
    }

    /// Felsen links, rechts und hinten; in der Mitte bleibt der Spalt frei.
    pub fn solids(&self) -> Vec<Solid> {
        let (x, side) = (vec2(self.dir.y, -self.dir.x), |s: f32, z: f32| flat(self.pos) + vec2(self.dir.y, -self.dir.x) * s + self.dir * z);
        [(1.95, -1.6, vec2(0.85, 1.7)), (-1.95, -1.6, vec2(0.85, 1.7)), (0.0, -2.6, vec2(1.2, 1.1))]
            .map(|(s, z, half)| Solid { mid: side(s, z), axis: x, half, low: self.pos.y - 2.0, top: self.pos.y + 3.0, metal: false, roof: false }).to_vec()
    }

    pub fn out(&self) -> Vec2 {
        flat(self.pos) + self.dir * 2.6
    }
}

/// Felsbogen mit schwarzem Loch, Öffnung nach +z
fn arch(m: &mut Model, rock: Vec3, seed: i32) {
    for k in 0..9 {
        let a = PI * k as f32 / 8.0;
        let r = 0.58 + 0.20 * unit(hash(k, 1, seed as u32));
        m.blob(vec3(a.cos() * 1.50, a.sin() * 2.15 + 0.1, 0.0), vec3(r, r, r * 1.2), 0.25, 1, true, rock * (0.85 + 0.3 * unit(hash(k, 2, seed as u32))), 1.0, k + seed);
    }
    m.disc(vec3(0.0, 1.05, 0.0), Vec3::Z, 1.45, 14, vec3(0.012, 0.012, 0.02), 0.0);
}

/// Auf einer Kuppe steckt die zusammengerollte Flagge.
pub fn hide(w: &World, taken: &[Vec3]) -> Option<Vec3> {
    let spots = (0..26).flat_map(|r| (0..30).map(move |k| Vec2::from_angle((k as f32 + 0.3 * r as f32) * TAU / 30.0) * (34.0 + 3.0 * r as f32)));
    spots.filter_map(|p| {
        let (h, rim, _) = w.sample(p.x, p.y);
        let fits = h > w.water(p.x, p.y) + 0.8 && rim - h < 0.05 && w.slope(p.x, p.y, 0.6).length() < 0.35 && !w.wooded(p) && taken.iter().all(|q| flat(*q).distance(p) > 4.0) && w.vacant(p, 1.5);
        fits.then_some(vec3(p.x, h, p.y))
    }).max_by(|a, b| a.y.total_cmp(&b.y))
}

/// Flagge einsammeln und in den Spalt im Fels laufen, beides ohne Tastendruck.
pub fn update(g: &mut Game) {
    let p = &g.player;
    let walks = matches!(p.state, State::Ground | State::Air) && p.ride.is_none() && p.trip.is_none();
    if walks && g.things.flag.is_some_and(|f| f.distance(p.pos) < 1.1) {
        let at = g.things.flag.take().expect("eben noch da");
        g.sports.flag = true;
        g.sports.points += 10;
        g.sports.noises.push(Noise::Found);
        g.sports.message = Some(("DEINE EIGENE FLAGGE! WO KANN MAN DIE HISSEN? +10".to_string(), 3.6));
        g.burst(14, at + Vec3::Y * 0.8, 2.0, 2.6, Bits::Spark);
    }
    let Some(c) = g.things.crag else { return };
    let l = vec2((flat(g.player.pos) - flat(c.pos)).dot(vec2(c.dir.y, -c.dir.x)), (flat(g.player.pos) - flat(c.pos)).dot(c.dir));
    if walks && l.x.abs() < 1.05 && (-1.6..0.55).contains(&l.y) && (g.player.pos.y - c.pos.y).abs() < 1.8 {
        g.sports.launch = true;
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let c = g.things.crag.as_ref()?;
    (!g.sports.mooned && g.player.state == State::Ground && flat(c.pos).distance(flat(g.player.pos)) < 6.5).then_some("HINTER DEN RANKEN IST EIN SPALT IM FELS...")
}

// ---------- Drinnen ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// Gang und große Halle im Berg
    Hill,
    Land,
    /// Verschachtelte Gänge unter dem Mond
    Caves,
    Hut,
}

pub struct Moon {
    pub stage: Stage,
    hill: Hollow,
    caves: Hollow,
    rocks: Vec<(Vec2, f32)>,
    flag: Option<(Vec2, f32)>,
    /// Die Flagge wird gerade aufgestellt.
    hoist: Option<f32>,
    steps: Vec<(Vec3, f32)>,
    stride: f32,
    /// Höhe und Steigen über dem Boden in den Gängen
    hop: (f32, f32),
    up: bool,
    /// Gerade woanders herausgekommen: Bild weich einblenden
    pub flash: bool,
    eye: Vec3,
    can: bool,
    held: bool,
    told: u32,
    tick: i32,
    t: f32,
}

/// Mondboden
fn ground(p: Vec2) -> f32 {
    let n = |s: f64, k: u32| noise(p.x as f64 / s + 0.3, p.y as f64 / s + 0.7, k);
    let mut h = 0.9 * n(17.0, 71) + 0.28 * n(5.5, 72);
    for (x, z, r, deep) in CRATERS {
        let t = p.distance(vec2(x, z)) / r;
        if t < 2.0 {
            h += if t < 1.0 { -deep * (1.0 - t * t) } else { 0.0 } + 0.38 * deep * (-((t - 1.0) / 0.24).powi(2)).exp();
        }
    }
    // Hügel über der Höhle, davor eine ebene Stelle
    let (at, d) = DOOR;
    h *= smooth(2.0, 8.0, p.distance(at + d * 1.5));
    h += 7.5 * (1.0 - smooth(2.5, 9.2, p.distance(at - d * 8.8)));
    h + 7.0 * smooth(EDGE - 2.0, 76.0, p.length()) * (0.75 + 0.6 * n(21.0, 73))
}

fn rocks() -> Vec<(Vec2, f32)> {
    (0..70).filter_map(|k| {
        let h = hash(k, 3, 74);
        let p = Vec2::from_angle(unit(h) * TAU) * (6.0 + 56.0 * unit(h.rotate_right(8)).sqrt());
        let r = 0.22 + 0.95 * unit(h.rotate_right(17)).powi(3);
        (p.distance(START) > 4.0 && p.distance(DOOR.0) > 5.0).then_some((p, r))
    }).collect()
}

fn hill() -> Hollow {
    let pts = [vec2(0.0, -2.0), vec2(0.0, 5.0), vec2(-4.5, 11.0), vec2(0.5, 18.0), vec2(1.0, 29.0)];
    let mut tubes: Vec<Tube> = pts.windows(2).map(|w| Tube { a: w[0], b: w[1], r: 1.45, h: 2.9 }).collect();
    tubes.push(Tube { a: pts[4], b: pts[4], r: 8.5, h: 9.5 });
    Hollow { seed: 4711, tubes }
}

fn caves() -> Hollow {
    let mut tubes: Vec<Tube> = PATHS.iter().map(|(a, b)| Tube { a: NODES[*a].0, b: NODES[*b].0, r: 1.4, h: 2.8 }).collect();
    tubes.extend(NODES.iter().skip(1).map(|(at, r, h)| Tube { a: *at, b: *at, r: *r, h: *h }));
    Hollow { seed: 1969, tubes }
}

/// Portal in der letzten Kammer: Ort und Richtung, in die es schaut
fn gate() -> (Vec2, Vec2) {
    let d = (NODES[11].0 - NODES[12].0).normalize();
    (NODES[12].0 - d * 2.4, d)
}

impl Moon {
    pub fn new(p: &mut Player, cam: &mut Camera, flag: Option<(Vec2, f32)>) -> Self {
        let mut q = Moon { stage: Stage::Hill, hill: hill(), caves: caves(), rocks: rocks(), flag, hoist: None, steps: Vec::new(), stride: 0.0, hop: (0.0, 0.0), up: false, flash: false, eye: Vec3::ZERO, can: false, held: true, told: 0, tick: 0, t: 0.0 };
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.suit) = (None, 0.0, false, false, false, false);
        p.tour = None;
        q.go(Stage::Hill, p, cam);
        q
    }

    /// Stellt die Figur an den Anfang eines Abschnitts.
    pub fn go(&mut self, stage: Stage, p: &mut Player, cam: &mut Camera) {
        let (at, d) = match stage {
            Stage::Hill => (PIT + up3(vec2(0.0, -0.2), 0.0), Vec2::Y),
            Stage::Land => (LAND + up3(START, ground(START)), vec2(EARTH.x, EARTH.z).normalize()),
            Stage::Caves => (PIT + up3(vec2(0.0, -0.2), 0.0), Vec2::Y),
            Stage::Hut => (ROOM + vec3(RING, 0.0, -0.75), Vec2::Y),
        };
        (self.stage, self.flash, self.hop, self.up, self.can, self.t) = (stage, true, (0.0, 0.0), false, false, 0.0);
        p.enter(State::Ground);
        (p.pos, p.vel, p.face, p.gesture, p.lean) = (at, Vec3::ZERO, d, Gesture::None, Vec2::ZERO);
        (cam.yaw, cam.pitch, cam.fov) = (d.x.atan2(-d.y), if stage == Stage::Land { 0.06 } else { 0.22 }, 1.05);
        cam.focus = p.pos + Vec3::Y * 1.2;
        cam.eye = cam.focus - up3(d, -0.2) * 1.2;
        self.eye = cam.eye;
    }

    /// Für Prüfbilder: gleich an eine bestimmte Stelle.
    pub fn pose(&mut self, name: &str, p: &mut Player, cam: &mut Camera, s: &mut Sports) {
        let stage = match name { "moonin" | "moonhall" => Stage::Hill, "mooncave" | "moongate" => Stage::Caves, "moonhut" | "moonbed" | "moonfire" => Stage::Hut, _ => Stage::Land };
        self.go(stage, p, cam);
        (s.flag, self.held) = (true, false);
        let (base, at, d) = match name {
            "moonhall" => (PIT, vec2(0.8, 23.0), Vec2::Y),
            "mooncave" => (PIT, NODES[4].0, (NODES[8].0 - NODES[4].0).normalize()),
            "moongate" => (PIT, NODES[12].0 + gate().1 * 2.6, -gate().1),
            "moondoor" => (LAND, DOOR.0 + DOOR.1 * 9.0, -DOOR.1),
            "moonbed" => (ROOM, vec2(0.4, 0.9), vec2(0.6, -0.8)),
            "moonfire" => (ROOM, vec2(0.6, 0.3), -Vec2::X),
            _ => return,
        };
        (p.pos, p.face) = (base + up3(at, if base == LAND { ground(at) } else { 0.0 }), d);
        (cam.yaw, cam.focus) = (d.x.atan2(-d.y), p.pos + Vec3::Y * 1.2);
        cam.eye = cam.focus - up3(d, -0.2) * 1.2;
    }

    fn say(s: &mut Sports, text: &str, t: f32) {
        s.message = Some((text.to_string(), t));
    }

    /// Meldet sich nur beim ersten Mal.
    fn once(&mut self, bit: u32) -> bool {
        let new = self.told >> bit & 1 == 0;
        self.told |= 1 << bit;
        new
    }

    /// Ein Schritt draußen: weite, langsame Sprünge.
    fn bound(&mut self, p: &mut Player, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let want = dir * if pad.run { 4.6 } else { 2.4 };
        let v = flat(p.vel);
        // Ohne Bodenhaftung lässt sich kaum lenken
        let v = v + (want - v) * (1.0 - (-(if self.up { 1.1 } else { 6.0 }) * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-8.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - LAND);
        let mut y = p.pos.y - LAND.y;
        let mut q = old + v * DT;
        for (at, r) in &self.rocks {
            let d = q - *at;
            if d.length() < r + 0.25 && y < ground(*at) + r * 0.75 {
                q = *at + d.normalize_or(Vec2::X) * (r + 0.25);
            }
        }
        // Fels über dem Höhleneingang
        q = q.clamp_length_max(EDGE);
        let floor = ground(q);
        let mut vy = p.vel.y;
        if self.up {
            vy -= PULL * DT;
            y += vy * DT;
            if y <= floor && vy <= 0.5 {
                for k in 0..(6.0 - 4.0 * vy).min(18.0) as i32 {
                    let h = hash(k, self.tick, 75);
                    let a = Vec2::from_angle(unit(h) * TAU) * (0.5 + 1.1 * unit(h.rotate_right(9)));
                    bits.push(Bit { pos: LAND + up3(q, floor + 0.05), vel: up3(a, 0.9 + 1.2 * unit(h.rotate_right(18))), life: 0.7, kind: Bits::Stone });
                }
                (self.up, vy, y) = (false, 0.0, floor);
                self.print(q, p.face);
            }
        } else {
            (y, vy) = (floor, 0.0);
            self.stride += (q - old).length();
            if self.stride > 0.62 {
                self.stride = 0.0;
                self.print(q, p.face);
            }
        }
        if !self.up && self.hoist.is_none() && (pad.jump || (pad.run && v.length() > 2.6)) {
            (self.up, vy) = (true, if pad.jump { LEAP } else { LOPE });
        }
        y = y.max(floor);
        let state = if self.up && y - floor > 0.02 { State::Air } else { State::Ground };
        if p.state != state && (state == State::Air || !self.up) {
            p.enter(state);
        }
        p.pos = LAND + up3(q, y);
        p.vel = up3((q - old) / DT, vy);
        p.anim += if self.up { DT } else { (q - old).length() };
        cam.focus += (p.pos + Vec3::Y * 1.2 - cam.focus) * (1.0 - (-8.0 * DT).exp());
        let f = cam.forward();
        let back = -vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos());
        cam.eye = cam.focus + back * 5.2;
        let low = ground(flat(cam.eye - LAND)) + 0.45;
        cam.eye.y = cam.eye.y.max(LAND.y + low);
    }

    /// Fußabdruck im Staub; ohne Wind bleibt er liegen.
    fn print(&mut self, q: Vec2, face: Vec2) {
        let side = if self.steps.len().is_multiple_of(2) { 0.10 } else { -0.10 };
        if self.steps.len() >= 90 {
            self.steps.drain(..2);
        }
        let at = q + face.perp() * side;
        self.steps.push((LAND + up3(at, ground(at) + 0.02), yaw_of(face)));
    }

    /// In den Gängen: gehen und federleicht hüpfen, aber nicht durch die Decke.
    fn creep(&mut self, p: &mut Player, cam: &mut Camera, pad: &Pad) -> Vec2 {
        let light = self.stage == Stage::Caves;
        let rock = if light { &self.caves } else { &self.hill };
        let was = p.state;
        let q = rock.stroll(&[], p, cam, pad);
        if light {
            let (mut y, mut v) = self.hop;
            if y <= 0.0 && pad.jump {
                v = 1.9;
            }
            v -= PULL * DT;
            y = (y + v * DT).clamp(0.0, (rock.high(q) - 1.75).max(0.0));
            if y <= 0.0 {
                v = 0.0;
            }
            self.hop = (y, v);
            p.pos.y += y;
            p.vel.y = v;
            let state = if y > 0.02 { State::Air } else { State::Ground };
            if was != state {
                p.enter(state);
            }
        }
        rock.film(p, cam, pad);
        q
    }

    /// In der Stube: an Wänden und Möbeln entlang. Liefert, ob es zur Tür hinausgeht.
    fn pace(&mut self, p: &mut Player, cam: &mut Camera, pad: &Pad) -> bool {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let v = flat(p.vel);
        let v = v + (dir * if pad.run { 3.4 } else { 2.0 } - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - ROOM);
        let mut q = old + v * DT;
        for (mid, half) in FITTINGS {
            let (d, r) = (q - mid, half + 0.26);
            if d.x.abs() < r.x && d.y.abs() < r.y {
                if r.x - d.x.abs() < r.y - d.y.abs() { q.x = mid.x + r.x * d.x.signum() } else { q.y = mid.y + r.y * d.y.signum() }
            }
        }
        let door = q.x.abs() < 0.50 && q.y > HALF.y - 0.45;
        q = q.clamp(-HALF + 0.32, HALF - 0.32);
        p.pos = ROOM + up3(q, 0.0);
        p.vel = up3((q - old) / DT, 0.0);
        p.anim += (q - old).length();
        cam.focus += (p.pos + Vec3::Y * 1.15 - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let back = -vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos());
        // So weit zurück, wie die Wände erlauben
        let at = cam.focus - ROOM;
        let room = |x: f32, d: f32, lo: f32, hi: f32| if d > 1e-4 { (hi - x) / d } else if d < -1e-4 { (lo - x) / d } else { 9.0 };
        let free = room(at.x, back.x, 0.18 - HALF.x, HALF.x - 0.18).min(room(at.z, back.z, 0.18 - HALF.y, HALF.y - 0.18)).min(room(at.y, back.y, 0.25, WALL + 0.35)).clamp(0.35, 3.2);
        let dist = cam.eye.distance(cam.focus);
        let dist = dist + (free - dist) * (1.0 - (-(if free < dist { 24.0 } else { 4.0 }) * DT).exp());
        cam.eye = cam.focus + back * dist.min(free);
        door && dir.y > 0.35
    }
}

impl Under for Moon {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.tick += 1;
        self.t += DT;
        (p.gesture, p.lean) = (Gesture::None, Vec2::ZERO);
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.6, 1.0);
        cam.fov = 1.05;
        let pad = &if self.hoist.is_some() { Pad { mv: Vec2::ZERO, jump: false, ..*pad } } else { *pad };
        let mut exit = None;
        match self.stage {
            Stage::Hill => {
                let q = self.creep(p, cam, pad);
                let mid = self.hill.tubes.last().expect("Halle").a;
                if q.distance(mid) < 7.4 && self.once(0) {
                    Self::say(s, "WAS FUNKELT DA OBEN? DAS SIND JA... STERNE?", 3.4);
                }
                if q.y < -1.1 && pad.mv.length() > 0.1 && flat(p.vel).y < -0.3 {
                    exit = Some(Exit::Crag);
                } else if q.distance(mid) < 3.0 {
                    self.go(Stage::Land, p, cam);
                    bits.clear();
                    s.noises.push(Noise::Found);
                    let first = !std::mem::replace(&mut s.mooned, true);
                    s.points += 50 * first as u32;
                    Self::say(s, if first { "DU STEHST AUF DEM MOND! +50" } else { "WIEDER AUF DEM MOND" }, 3.6);
                }
            }
            Stage::Land => {
                self.bound(p, cam, bits, pad);
                let q = flat(p.pos - LAND);
                let clear = !self.up && q.distance(DOOR.0) > 5.0 && self.rocks.iter().all(|(at, r)| at.distance(q + p.face * 0.7) > r + 0.3);
                self.can = s.flag && self.flag.is_none() && self.hoist.is_none() && clear;
                if let Some(t) = self.hoist {
                    p.gesture = Gesture::Tug(t);
                    self.hoist = Some(t + DT);
                    if t + DT >= HISS {
                        self.hoist = None;
                        s.planted = self.flag;
                        s.points += 50;
                        s.noises.extend([Noise::Found, Noise::Whistle]);
                        Self::say(s, "DEINE FLAGGE STEHT AUF DEM MOND! +50", 3.8);
                        let (at, _) = self.flag.expect("eben aufgestellt");
                        for k in 0..30 {
                            let h = hash(k, 5, 76);
                            bits.push(Bit { pos: LAND + up3(at, ground(at) + 1.9), vel: vec3(unit(h) - 0.5, unit(h.rotate_right(8)), unit(h.rotate_right(16)) - 0.5) * 4.0, life: 1.4, kind: if k % 2 == 0 { Bits::Party } else { Bits::Spark } });
                        }
                    }
                } else if self.can && press {
                    (self.flag, self.hoist, self.can) = (Some((q + p.face * 0.7, yaw_of(p.face))), Some(0.0), false);
                    s.noises.push(Noise::Clang);
                } else if self.t > 6.0 && s.message.is_none() && self.flag.is_none() && self.once(1) {
                    Self::say(s, if s.flag { "GENAU DER RICHTIGE PLATZ FÜR DEINE FLAGGE!" } else { "HIER FEHLT EINE FLAGGE. AUF DER ERDE STECKT EINE." }, 4.2);
                } else if self.t > 22.0 && s.message.is_none() && self.once(2) {
                    Self::say(s, "IM HÜGEL DA DRÜBEN SCHIMMERT EIN EINGANG...", 4.0);
                }
                let l = q - DOOR.0;
                if l.dot(DOOR.1.perp()).abs() < 1.15 && (-1.4..0.55).contains(&l.dot(DOOR.1)) && self.hoist.is_none() {
                    self.go(Stage::Caves, p, cam);
                    bits.clear();
                    Self::say(s, "LAUTER GÄNGE! FOLGE DEN VIOLETTEN KRISTALLEN.", 3.8);
                }
            }
            Stage::Caves => {
                let q = self.creep(p, cam, pad);
                let (at, _) = gate();
                if q.distance(NODES[12].0) < 4.0 && self.once(3) {
                    Self::say(s, "EIN PORTAL! WO ES WOHL HINFÜHRT?", 3.4);
                }
                if self.tick % 5 == 0 && q.distance(at) < 14.0 {
                    let h = hash(self.tick, 2, 78);
                    let a = Vec2::from_angle(unit(h) * TAU);
                    bits.push(Bit { pos: PIT + up3(at + gate().1.perp() * a.x * 1.1, 1.35 + a.y * 1.1), vel: up3(gate().1 * 0.5, 0.2), life: 1.2, kind: Bits::Glim });
                }
                if q.y < -1.1 && flat(p.vel).y < -0.3 {
                    // Wieder hinaus auf den Mond, vor den Eingang
                    self.go(Stage::Land, p, cam);
                    let (at, d) = (DOOR.0 + DOOR.1 * 1.6, DOOR.1);
                    (p.pos, p.face, cam.yaw) = (LAND + up3(at, ground(at)), d, d.x.atan2(-d.y));
                    (cam.focus, self.t) = (p.pos + Vec3::Y * 1.2, 8.0);
                    bits.clear();
                } else if q.distance(at) < 1.0 {
                    self.go(Stage::Hut, p, cam);
                    bits.clear();
                    s.noises.extend([Noise::Whistle, Noise::Door]);
                    let first = !std::mem::replace(&mut s.returned, true);
                    s.points += 25 * first as u32;
                    Self::say(s, if first { "DU BIST IN DER WALDHÜTTE GELANDET! +25" } else { "ZURÜCK IN DER WALDHÜTTE" }, 3.8);
                }
            }
            Stage::Hut => {
                let door = self.pace(p, cam, pad);
                let l = flat(p.pos - ROOM);
                self.can = l.distance(vec2(0.0, HALF.y)) < 1.1;
                if self.tick % 7 == 0 {
                    let h = hash(self.tick, 6, 79);
                    bits.push(Bit { pos: ROOM + vec3(-2.42 + 0.12 * unit(h), 0.34, 0.1 + 0.5 * (unit(h.rotate_right(8)) - 0.5)), vel: Vec3::Y * 0.5, life: 0.45, kind: if self.tick % 21 == 0 { Bits::Spark } else { Bits::Flame } });
                }
                if l.distance(vec2(RING, -HALF.y)) < 0.9 && self.t > 3.0 && s.message.is_none() && self.once(4) {
                    Self::say(s, "VON DIESER SEITE LÄSST DICH DAS PORTAL NICHT DURCH.", 3.4);
                }
                if door || (self.can && press) {
                    exit = Some(Exit::Hut);
                }
            }
        }
        self.eye = cam.eye;
        exit
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        match self.stage {
            Stage::Land if self.can => "FLAGGE HISSEN",
            Stage::Hut if self.can => "HÜTTE VERLASSEN",
            _ => "",
        }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        match self.stage {
            Stage::Hill => (0.62, vec3(0.30, 0.32, 0.46)),
            Stage::Land => (0.0, Vec3::ZERO),
            Stage::Caves => (0.55, vec3(0.42, 0.34, 0.58)),
            Stage::Hut => (0.22, vec3(0.20, 0.13, 0.06)),
        }
    }

    fn vacuum(&self) -> bool {
        self.stage == Stage::Land
    }

    fn mark(&self) -> Option<Vec3> {
        (self.stage == Stage::Hut && self.can).then_some(ROOM + vec3(0.0, 1.55, HALF.y - 0.12))
    }

    fn shadow(&self) -> Option<f32> {
        Some(match self.stage {
            Stage::Hill | Stage::Caves => PIT.y + 0.07,
            // Auf unebenem Boden sähe man die flache Scheibe halb versinken
            Stage::Land => return None,
            Stage::Hut => ROOM.y + 0.045,
        })
    }

    fn frames(&self, time: f32) -> Vec<(usize, Mat4)> {
        let still = |k: usize, at: Vec3| (k, Mat4::from_translation(at));
        let portal = |at: Vec3, d: Vec2, size: f32| {
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(d)), at);
            let spin = |a: f32, s: f32, z: f32| m * Mat4::from_translation(Vec3::Z * z) * Mat4::from_rotation_z(a) * Mat4::from_scale(vec3(s, s, 1.0));
            [(8, spin(time * 0.5, size, 0.0)), (9, spin(-time * 1.4, size * (1.0 + 0.02 * (time * 3.0).sin()), 0.0)), (9, spin(time * 0.9, size * 0.62, 0.04))]
        };
        match self.stage {
            Stage::Hill => vec![still(0, PIT), still(1, PIT)],
            Stage::Land => vec![still(2, LAND), (3, Mat4::from_translation(vec3(self.eye.x, self.eye.y, self.eye.z)))],
            Stage::Caves => {
                let (at, d) = gate();
                let mut out = vec![still(4, PIT), still(5, PIT)];
                out.extend(portal(PIT + up3(at, 1.45), d, 1.25));
                out
            }
            Stage::Hut => {
                let mut out = vec![still(6, ROOM), still(7, ROOM)];
                // Hinter einem schließt es sich und glimmt nur noch
                out.extend(portal(ROOM + vec3(RING, 1.18, 0.10 - HALF.y), Vec2::Y, 0.55 + 0.45 * (1.0 - smooth(0.6, 2.8, self.t))));
                out
            }
        }
    }

    fn extras(&self, _: f32) -> Vec<(Item, Mat4)> {
        if self.stage != Stage::Land {
            return Vec::new();
        }
        let mut out: Vec<(Item, Mat4)> = self.steps.iter().map(|(at, yaw)| (Item::Footprint, Mat4::from_rotation_translation(Quat::from_rotation_y(*yaw), *at))).collect();
        if let Some((at, yaw)) = self.flag {
            let t = self.hoist.map_or(1.0, |t| t / HISS);
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw + 0.5) * Quat::from_rotation_x(0.35 * (1.0 - smooth(0.0, 0.5, t))), LAND + up3(at, ground(at) - 0.1 + 0.5 * (1.0 - smooth(0.0, 0.5, t))));
            // Erst steckt der Mast, dann entrollt sich das Tuch
            out.push(if t < 0.55 { (Item::FlagRoll, m) } else { (Item::Flag, m * Mat4::from_scale(vec3(0.15 + 0.85 * smooth(0.55, 1.0, t), 1.0, 1.0))) });
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        let mut out = Vec::new();
        let mut ring = |mid: Vec3, side: Vec3, r: f32, c: fn() -> Glow| {
            let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 16.0 * TAU) * r; mid + side * a.x + Vec3::Y * a.y };
            (0..8).for_each(|k| out.push(([mid, p(2 * k), p(2 * k + 1), p(2 * k + 2)], c(), 1.1)));
        };
        match self.stage {
            // Tageslicht, auf dem Mond blasses Licht am Ausgang
            Stage::Hill => ring(PIT + vec3(0.0, 1.2, -2.55), Vec3::X, 1.9, || Glow::Sky),
            Stage::Caves => ring(PIT + vec3(0.0, 1.2, -2.55), Vec3::X, 1.9, || Glow::Pale),
            Stage::Land => {}
            Stage::Hut => {
                for (x, z, side) in [(HALF.x - 0.05, 1.25, Vec3::Z), (1.6, HALF.y - 0.05, Vec3::X)] {
                    let mid = ROOM + vec3(x, 1.35, z);
                    let (u, v) = (side * 0.34, Vec3::Y * 0.32);
                    out.push(([mid - u - v, mid + u - v, mid + u, mid - u], Glow::Leaf, 1.1));
                    out.push(([mid - u, mid + u, mid + u + v, mid - u + v], Glow::Sky, 1.1));
                }
            }
        }
        out
    }
}

// ---------- Formen ----------

/// 0, 1: Halle im Berg; 2: Mondboden; 3: Himmel mit Erde; 4, 5: Mondhöhle; 6, 7: Stube; 8, 9: Portal
pub fn parts() -> Vec<Model> {
    let (mut a, mut lights) = hill().shell();
    // Der Boden der Halle wird zu Mondstaub, an der Decke stehen Sterne
    let mid = hill().tubes.last().expect("Halle").a;
    for v in &mut a.v {
        let k = 1.0 - smooth(4.0, 9.0, flat(v.pos).distance(mid));
        v.color = v.color.lerp(Vec3::splat(v.color.element_sum() / 3.0) * 1.25, k);
    }
    let rock = hill();
    for k in 0..150 {
        let h = hash(k, 1, 80);
        let q = mid + Vec2::from_angle(unit(h) * TAU) * 8.0 * unit(h.rotate_right(9)).sqrt();
        let high = rock.high(q);
        if high > 3.0 {
            lights.blob(up3(q, high - 0.12), Vec3::splat(0.02 + 0.035 * unit(h.rotate_right(18))), 0.0, 0, true, vec3(2.6, 2.6, 2.9), 0.0, k);
        }
    }
    let (mut b, _) = caves().shell();
    for v in &mut b.v {
        v.color = Vec3::splat(v.color.element_sum() / 3.0) * vec3(1.12, 1.12, 1.24);
    }
    let mut trail = Model::default();
    let rock = caves();
    for (i, w) in ROUTE.windows(2).enumerate() {
        let (from, to) = (NODES[w[0]].0, NODES[w[1]].0);
        let n = (from.distance(to) / 2.4) as i32;
        for k in 1..n {
            let q = from.lerp(to, k as f32 / n as f32);
            let side = (to - from).normalize().perp() * if k % 2 == 0 { 1.0 } else { -1.0 };
            // Bis an die Wand, dort wachsen sie aus dem Boden
            let far = (1..40).map(|s| s as f32 * 0.1).find(|s| rock.depth(q + side * *s) < 0.25).unwrap_or(1.0);
            crystals(&mut trail, up3(q + side * far, 0.03), up3(-side * 0.35, 1.0).normalize(), 1, 0.45 + 0.05 * i as f32);
        }
    }
    let (room, warm) = stube();
    let (ring, core) = portal();
    vec![a, lights, land(), sky(), b, trail, room, warm, ring, core]
}

fn land() -> Model {
    const STEP: f32 = 1.3;
    const N: i32 = 66;
    let mut m = Model::default();
    let at = |i: i32, j: i32| { let p = vec2(i as f32, j as f32) * STEP; up3(p, ground(p)) };
    for (i, j) in (-N..N).flat_map(|i| (-N..N).map(move |j| (i, j))) {
        let c = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        let mid = (c[0] + c[2]) / 2.0;
        // Dunkle Meere, helle Hochländer
        let sea = smooth(-0.15, 0.25, noise(mid.x as f64 / 23.0, mid.z as f64 / 23.0, 81));
        let mut tone = (0.46 + 0.16 * sea) * (0.92 + 0.13 * unit(hash(i, j, 82)));
        // Krater: dunkler Grund, heller Rand
        for (x, z, r, _) in CRATERS {
            let t = flat(mid).distance(vec2(x, z)) / r;
            tone *= 1.0 - 0.30 * (1.0 - smooth(0.55, 0.90, t)) + 0.22 * smooth(0.82, 0.98, t) * (1.0 - smooth(1.05, 1.35, t));
        }
        m.plate(c, mid - Vec3::Y * 5.0, DUST * tone);
    }
    for (k, (at, r)) in rocks().into_iter().enumerate() {
        m.blob(up3(at, ground(at) + r * 0.25), vec3(r, r * 0.75, r), 0.28, 1 + (r > 0.5) as u32, true, DUST * (0.50 + 0.12 * unit(hash(k as i32, 1, 83))), 0.6, k as i32);
    }
    let (p, d) = DOOR;
    let mut a = Model::default();
    arch(&mut a, DUST * 0.55, 41);
    for (k, x) in [1.9_f32, -2.0, 2.5, -2.6].into_iter().enumerate() {
        crystals(&mut a, vec3(x, 0.0, 0.9 - 0.3 * k as f32), vec3(x * 0.1, 1.0, 0.3).normalize(), 1, 0.9);
    }
    m.append(&a, Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(d)), up3(p, ground(p) - 0.1)));
    m
}

/// Weiches Rauschen im Raum, 0..1
fn cloudy(p: Vec3, s: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let at = |x: i32, y: i32, z: i32| unit(hash(i.x as i32 + x + 57 * (i.z as i32 + z), i.y as i32 + y, s));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y: i32, z: i32| mix(at(0, y, z), at(1, y, z), f.x);
    mix(mix(row(0, 0), row(1, 0), f.y), mix(row(0, 1), row(1, 1), f.y), f.z)
}

/// Schwarzer Himmel mit Sternen, davor die Erde; folgt der Kamera.
fn sky() -> Model {
    let mut m = Model::default();
    let on = |i: i32, j: i32| { let (a, b) = (i as f32 / 24.0 * TAU, (j as f32 / 12.0 - 0.5) * PI); vec3(a.cos() * b.cos(), b.sin(), a.sin() * b.cos()) * SKY };
    for (i, j) in (0..24).flat_map(|i| (0..12).map(move |j| (i, j))) {
        let c = [on(i, j), on(i + 1, j), on(i + 1, j + 1), on(i, j + 1)];
        m.plate(c, (c[0] + c[2]) * 2.0, vec3(0.006, 0.006, 0.014));
    }
    let bright = vec3(0.55, 0.75, 0.35).normalize();
    for k in 0..900 {
        let (h, g) = (hash(k, 1, 84), hash(k, 2, 84));
        let y = 1.0 - 1.15 * unit(h);
        let a = unit(h.rotate_right(11)) * TAU;
        let d = vec3(a.cos() * (1.0 - y * y).max(0.0).sqrt(), y, a.sin() * (1.0 - y * y).max(0.0).sqrt());
        let r = 0.34 + 0.42 * unit(g).powi(4);
        let (u, v) = (d.any_orthonormal_vector() * r, d.cross(d.any_orthonormal_vector()) * r);
        let c = [vec3(1.0, 0.98, 0.9), vec3(0.8, 0.9, 1.0), vec3(1.0, 0.85, 0.7)][k as usize % 3] * (0.35 + 0.65 * unit(g.rotate_right(12)));
        let from = m.v.len();
        m.plate([-u, -v, u, v].map(|q| d * (SKY - 6.0) + q), d * SKY * 2.0, c);
        m.v[from..].iter_mut().for_each(|v| v.normal = bright);
    }
    // Die Erde: Meere, Kontinente, Eis und Wolken
    let (at, r) = (EARTH.normalize() * 108.0, 13.0);
    let mut e = Model::default();
    e.blob(Vec3::ZERO, Vec3::splat(r), 0.0, 5, false, Vec3::ONE, 0.0, 1);
    for v in &mut e.v {
        let p = v.pos / r;
        let earth = cloudy(p * 1.9, 85) + 0.45 * cloudy(p * 4.6, 88);
        // Wolken ziehen in Bändern um die Erde
        let cloud = cloudy(p * vec3(2.6, 6.5, 2.6), 91) + 0.5 * cloudy(p * vec3(6.0, 13.0, 6.0), 94);
        v.color = if p.y.abs() > 0.88 + 0.06 * cloudy(p * 6.0, 97) { vec3(0.66, 0.74, 0.90) } else if cloud > 0.95 { vec3(0.64, 0.71, 0.86) } else if earth > 0.80 { if p.y.abs() < 0.28 { vec3(0.44, 0.38, 0.22) } else { vec3(0.14, 0.34, 0.14) } } else if earth > 0.74 { vec3(0.18, 0.40, 0.20) } else { vec3(0.04, 0.16 + 0.10 * smooth(0.55, 0.74, earth), 0.48) };
        v.normal = p;
    }
    m.append(&e, Mat4::from_translation(at));
    m
}

/// Ring aus Mondgestein mit Runen und die wirbelnde Scheibe darin, beide in der Ebene z = 0
fn portal() -> (Model, Model) {
    let (mut ring, mut core) = (Model::default(), Model::default());
    for k in 0..18 {
        let a = Vec2::from_angle(k as f32 / 18.0 * TAU);
        ring.blob(vec3(a.x, a.y, 0.0), vec3(0.17, 0.17, 0.12), 0.22, 1, true, if k % 3 == 0 { vec3(1.5, 0.5, 1.9) } else { Vec3::splat(0.40 + 0.06 * (k % 2) as f32) }, 0.3, k);
    }
    // Drei Spiralarme aus hellen und dunklen Feldern
    const ROWS: i32 = 7;
    const COLS: i32 = 30;
    let p = |i: i32, j: i32| { let r = i as f32 / ROWS as f32; let a = Vec2::from_angle(j as f32 / COLS as f32 * TAU + 1.9 * r) * r * 0.94; vec3(a.x, a.y, 0.0) };
    for (i, j) in (0..ROWS).flat_map(|i| (0..COLS).map(move |j| (i, j))) {
        let c = match j % 10 { 0..=2 => vec3(1.45, 0.75, 1.9), 3..=5 => vec3(0.70, 0.30, 1.5), _ => vec3(0.28, 0.10, 0.8) } * (1.25 - 0.45 * i as f32 / ROWS as f32);
        core.plate([p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)], -Vec3::Z * 3.0, c);
    }
    (ring, core)
}

/// Die Waldhütte von innen: Balkenwände, Dielen, Kamin, Bett, Teppich; dazu alles, was selbst leuchtet.
fn stube() -> (Model, Model) {
    let (mut m, mut warm) = (Model::default(), Model::default());
    let wood = |k: i32, s: u32| vec3(0.40, 0.29, 0.19) * (0.80 + 0.35 * unit(hash(k, 4, s)));
    let (x, z) = (HALF.x, HALF.y);
    for k in 0..14 {
        let w = 2.0 * x / 14.0;
        m.cuboid(vec3(-x + w * (k as f32 + 0.5), -0.04, 0.0), vec3(w * 0.485, 0.06, z), wood(k, 1) * 0.85);
    }
    m.cuboid(vec3(0.0, -0.10, 0.0), vec3(x, 0.03, z), vec3(0.10, 0.07, 0.05));
    // Rundbalken ringsum, in der Giebelwand nach oben kürzer
    for k in 0..15 {
        let y = 0.14 + 0.27 * k as f32;
        let wide = if y < WALL { x } else { x * (1.0 - (y - WALL) / (RIDGE - WALL)) };
        if wide <= 0.1 {
            break;
        }
        for s in [-1.0_f32, 1.0] {
            m.rod(vec3(-wide - 0.1, y, s * (z + 0.06)), vec3(wide + 0.1, y, s * (z + 0.06)), 0.15, 0.15, 7, wood(k, 2 + s as u32), 1.0);
            if y < WALL {
                m.rod(vec3(s * (x + 0.06), y, -z - 0.1), vec3(s * (x + 0.06), y, z + 0.1), 0.15, 0.15, 7, wood(k, 5 + s as u32), 1.0);
            }
        }
    }
    // Dach mit Sparren und Firstbalken
    for s in [-1.0_f32, 1.0] {
        for k in 0..7 {
            let (a, b) = (k as f32 / 7.0, (k + 1) as f32 / 7.0);
            let at = |t: f32, z: f32| vec3(s * (x + 0.45) * (1.0 - t), WALL - 0.22 + (RIDGE - WALL + 0.22) * t, z * 1.05);
            m.plate([at(a, -z), at(a, z), at(b, z), at(b, -z)], vec3(0.0, 9.0, 0.0), wood(k, 9) * 0.72);
        }
        for k in 0..4 {
            let q = -z + 0.5 + 1.4 * k as f32;
            m.rod(vec3(s * x, WALL - 0.05, q), vec3(0.0, RIDGE - 0.12, q), 0.07, 0.07, 5, wood(k, 10) * 0.7, 1.0);
        }
    }
    m.rod(vec3(0.0, RIDGE - 0.12, -z), vec3(0.0, RIDGE - 0.12, z), 0.11, 0.11, 6, wood(3, 11) * 0.7, 1.0);
    // Tür mit Brettern, Querriegeln und Klinke
    for k in 0..5 {
        m.cuboid(vec3(-0.40 + 0.20 * k as f32, 0.98, z - 0.10), vec3(0.095, 0.96, 0.03), vec3(0.42, 0.24, 0.13) * (0.9 + 0.2 * unit(hash(k, 1, 86))));
    }
    for y in [0.45, 1.55] {
        m.cuboid(vec3(0.0, y, z - 0.14), vec3(0.47, 0.06, 0.02), vec3(0.30, 0.17, 0.09));
    }
    for s in [-1.0_f32, 1.0] {
        m.cuboid(vec3(s * 0.56, 1.0, z - 0.11), vec3(0.06, 1.05, 0.06), vec3(0.34, 0.21, 0.12));
    }
    m.cuboid(vec3(0.0, 2.02, z - 0.11), vec3(0.62, 0.07, 0.06), vec3(0.34, 0.21, 0.12));
    m.blob(vec3(0.36, 0.98, z - 0.18), Vec3::splat(0.045), 0.0, 1, false, vec3(0.80, 0.62, 0.25), 0.0, 1);
    // Fensterrahmen mit Kreuz
    for (at, side) in [(vec3(x - 0.08, 1.35, 1.25), Vec3::Z), (vec3(1.6, 1.35, z - 0.08), Vec3::X)] {
        let c = vec3(0.34, 0.21, 0.12);
        let thin = Vec3::ONE - side - Vec3::Y;
        for s in [-1.0_f32, 0.0, 1.0] {
            let r = if s == 0.0 { 0.016 } else { 0.045 };
            m.cuboid(at + side * 0.36 * s, side * r + Vec3::Y * 0.36 + thin * 0.04, c);
            m.cuboid(at + Vec3::Y * 0.34 * s, side * 0.38 + Vec3::Y * r + thin * 0.04, c);
        }
    }
    // Kamin aus Feldsteinen, darin das Feuer
    let (hearth, _) = FITTINGS[0];
    let stone = |k: i32| vec3(0.48, 0.46, 0.44) * (0.75 + 0.45 * unit(hash(k, 2, 87)));
    m.cuboid(vec3(hearth.x, 0.06, hearth.y), vec3(0.50, 0.08, 0.85), vec3(0.36, 0.35, 0.35));
    m.cuboid(vec3(-x + 0.02, 0.7, hearth.y), vec3(0.03, 0.55, 0.42), vec3(0.06, 0.05, 0.05));
    for k in 0..26 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        m.blob(vec3(-x + 0.25, 0.22 + 0.20 * (k / 2) as f32 * 0.9, hearth.y + s * (0.60 - 0.018 * (k / 2) as f32)), vec3(0.30, 0.15, 0.21), 0.20, 1, true, stone(k), 0.6, k);
    }
    for k in 0..5 {
        m.blob(vec3(-x + 0.26, 1.18, hearth.y - 0.44 + 0.22 * k as f32), vec3(0.28, 0.16, 0.15), 0.18, 1, true, stone(40 + k), 0.6, 40 + k);
    }
    m.cuboid(vec3(-x + 0.14, 2.3, hearth.y), vec3(0.16, 1.05, 0.42), vec3(0.40, 0.38, 0.37));
    m.cuboid(vec3(-x + 0.30, 1.38, hearth.y), vec3(0.30, 0.045, 0.82), vec3(0.34, 0.20, 0.11));
    for (k, (a, b)) in [(-0.24, 0.20), (0.22, -0.18), (-0.05, 0.05)].into_iter().enumerate() {
        m.rod(vec3(hearth.x - 0.12, 0.20 + 0.05 * k as f32, hearth.y + a), vec3(hearth.x + 0.22, 0.20 + 0.05 * k as f32, hearth.y + b), 0.05, 0.05, 6, vec3(0.20, 0.12, 0.08), 1.0);
    }
    for k in 0..9 {
        let h = hash(k, 3, 88);
        warm.blob(vec3(hearth.x - 0.05 + 0.2 * unit(h), 0.20, hearth.y - 0.25 + 0.5 * unit(h.rotate_right(8))), vec3(0.06, 0.04, 0.06), 0.3, 1, true, [vec3(2.8, 1.0, 0.25), vec3(2.6, 0.5, 0.15)][k as usize % 2], 0.0, k);
    }
    // Auf dem Sims: Kerze, Becher, ein Stück Mondgestein
    m.rod(vec3(-x + 0.30, 1.42, hearth.y + 0.55), vec3(-x + 0.30, 1.60, hearth.y + 0.55), 0.035, 0.035, 7, vec3(0.92, 0.88, 0.76), 0.0);
    warm.blob(vec3(-x + 0.30, 1.66, hearth.y + 0.55), vec3(0.022, 0.05, 0.022), 0.0, 1, false, vec3(3.0, 2.2, 0.8), 0.0, 1);
    m.blob(vec3(-x + 0.30, 1.49, hearth.y - 0.50), vec3(0.10, 0.08, 0.09), 0.3, 1, true, Vec3::splat(0.62), 0.4, 3);
    m.rod(vec3(-x + 0.30, 1.42, hearth.y), vec3(-x + 0.30, 1.54, hearth.y), 0.05, 0.055, 8, vec3(0.28, 0.42, 0.60), 0.0);
    // Bett mit Kissen und Flickendecke
    let (bed, r) = FITTINGS[1];
    let dark = vec3(0.36, 0.22, 0.12);
    m.cuboid(vec3(bed.x, 0.24, bed.y), vec3(r.x, 0.08, r.y), dark);
    m.cuboid(vec3(bed.x, 0.40, bed.y), vec3(r.x - 0.05, 0.11, r.y - 0.06), vec3(0.86, 0.82, 0.74));
    for (a, b) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let high = if b < 0.0 { 0.95 } else { 0.60 };
        m.rod(vec3(bed.x + a * (r.x - 0.05), 0.0, bed.y + b * (r.y - 0.05)), vec3(bed.x + a * (r.x - 0.05), high, bed.y + b * (r.y - 0.05)), 0.055, 0.05, 7, dark, 0.5);
    }
    m.cuboid(vec3(bed.x, 0.70, bed.y - r.y + 0.05), vec3(r.x - 0.06, 0.16, 0.035), dark);
    m.blob(vec3(bed.x, 0.56, bed.y - r.y + 0.34), vec3(0.38, 0.10, 0.20), 0.08, 2, false, vec3(0.94, 0.92, 0.88), 0.0, 2);
    for (i, j) in (0..4).flat_map(|i| (0..5).map(move |j| (i, j))) {
        let c = [vec3(0.72, 0.24, 0.22), vec3(0.90, 0.72, 0.34), vec3(0.26, 0.46, 0.55), vec3(0.36, 0.52, 0.28)][(i + j * 3) as usize % 4];
        m.cuboid(vec3(bed.x - 0.435 + 0.29 * i as f32, 0.53, bed.y - 0.38 + 0.29 * j as f32), vec3(0.143, 0.035, 0.143), c);
    }
    // Runder Teppich aus Ringen
    for (k, c) in [vec3(0.50, 0.16, 0.15), vec3(0.88, 0.74, 0.48), vec3(0.22, 0.40, 0.42), vec3(0.88, 0.74, 0.48), vec3(0.66, 0.26, 0.18)].into_iter().enumerate() {
        m.disc(vec3(0.1, 0.026 + 0.003 * k as f32, 0.35), Vec3::Y, 1.15 - 0.22 * k as f32, 22, c, 0.6);
    }
    // Tisch mit Laterne und Buch, daneben eine Truhe
    let (t, r) = FITTINGS[2];
    m.cuboid(vec3(t.x, 0.72, t.y), vec3(r.x, 0.035, r.y), wood(2, 12));
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.cuboid(vec3(t.x + a * (r.x - 0.06), 0.34, t.y + b * (r.y - 0.06)), vec3(0.035, 0.35, 0.035), dark);
    }
    m.cuboid(vec3(t.x - 0.08, 0.79, t.y - 0.22), vec3(0.13, 0.03, 0.17), vec3(0.24, 0.34, 0.52));
    m.cuboid(vec3(t.x + 0.05, 0.77, t.y + 0.22), vec3(0.08, 0.02, 0.08), vec3(0.16, 0.16, 0.18));
    m.cuboid(vec3(t.x + 0.05, 1.03, t.y + 0.22), vec3(0.08, 0.02, 0.08), vec3(0.16, 0.16, 0.18));
    warm.blob(vec3(t.x + 0.05, 0.90, t.y + 0.22), vec3(0.055, 0.10, 0.055), 0.0, 1, false, vec3(2.8, 2.0, 0.8), 0.0, 1);
    let (c, r) = FITTINGS[3];
    m.cuboid(vec3(c.x, 0.24, c.y), vec3(r.x - 0.03, 0.24, r.y - 0.03), vec3(0.44, 0.27, 0.14));
    m.cuboid(vec3(c.x, 0.52, c.y), vec3(r.x, 0.06, r.y), vec3(0.36, 0.21, 0.11));
    m.cuboid(vec3(c.x + r.x, 0.44, c.y), vec3(0.02, 0.07, 0.05), vec3(0.78, 0.62, 0.28));
    (m, warm)
}

/// Mast am Ursprung, das Tuch hängt an einer Querstange nach +x.
pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    if i == Item::Footprint {
        // Sohle mit Querrillen
        for k in 0..5 {
            let z = -0.12 + 0.055 * k as f32;
            let w = if k == 1 { 0.040 } else { 0.055 };
            m.plate([vec3(-w, 0.0, z), vec3(w, 0.0, z), vec3(w, 0.0, z + 0.036), vec3(-w, 0.0, z + 0.036)], -Vec3::Y, Vec3::splat(0.24));
        }
        return m;
    }
    m.rod(Vec3::ZERO, Vec3::Y * 2.3, 0.032, 0.026, 7, vec3(0.80, 0.80, 0.84), 0.0);
    m.blob(Vec3::Y * 2.33, Vec3::splat(0.055), 0.0, 1, false, vec3(0.95, 0.76, 0.28), 0.0, 1);
    let cloth = |u: f32, v: f32| {
        // Rot, Gelb und Türkis, in der Mitte ein Stern
        let d = vec2((u - 0.5) * 1.5, v - 0.5);
        let a = (d.x.atan2(-d.y) / TAU * 5.0).rem_euclid(1.0);
        if d.length() < 0.15 + 0.17 * (2.0 * (a - 0.5).abs()) { vec3(1.0, 0.98, 0.92) } else if v < 0.34 { vec3(0.86, 0.22, 0.24) } else if v < 0.67 { vec3(0.97, 0.72, 0.16) } else { vec3(0.10, 0.58, 0.62) }
    };
    if i == Item::FlagRoll {
        for k in 0..8 {
            let y = 1.40 + 0.10 * k as f32;
            m.rod(Vec3::Y * y, Vec3::Y * (y + 0.11), 0.085, 0.085, 7, cloth(0.05, 1.0 - k as f32 / 8.0), 0.0);
        }
        return m;
    }
    m.rod(vec3(0.0, 2.22, 0.0), vec3(1.28, 2.22, 0.0), 0.014, 0.014, 5, vec3(0.80, 0.80, 0.84), 0.0);
    const COLS: i32 = 30;
    const ROWS: i32 = 20;
    let at = |i: i32, j: i32| { let (u, v) = (i as f32 / COLS as f32, j as f32 / ROWS as f32); vec3(0.03 + 1.25 * u, 2.21 - 0.84 * v, 0.045 * (u * 11.0 + v * 1.7).sin() * (0.35 + 0.65 * v)) };
    for (i, j) in (0..COLS).flat_map(|i| (0..ROWS).map(move |j| (i, j))) {
        let c = cloth((i as f32 + 0.5) / COLS as f32, (j as f32 + 0.5) / ROWS as f32);
        let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        for s in [-1.0_f32, 1.0] {
            m.plate(q.map(|q| q + Vec3::Z * 0.006 * s), (q[0] + q[2]) / 2.0 - Vec3::Z * s, c);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> Game {
        (1..20).map(Game::new).find(|g| g.things.crag.is_some() && g.things.flag.is_some()).expect("Welt mit Spalt und Flagge")
    }

    /// Läuft geradewegs auf `to` zu (im Raum des Abschnitts `base`).
    fn walk(g: &mut Game, base: Vec3, to: Vec2, secs: i32, done: &dyn Fn(&Game) -> bool) -> bool {
        for _ in 0..secs * 120 {
            if done(g) {
                return true;
            }
            let d = (to - flat(g.player.pos - base)).normalize_or_zero();
            let mv = vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward()));
            g.step(&Pad { mv, ..Default::default() });
        }
        done(g)
    }

    /// Eingang und Flagge liegen frei, am Hang und weit genug auseinander.
    #[test]
    fn most_worlds_hide_a_way_to_the_moon() {
        let n = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| (0..3).for_each(|t| { let n = &n; sc.spawn(move || {
            for seed in (0..12).skip(t).step_by(3) {
                let g = Game::new(seed);
                let (Some(c), Some(f)) = (g.things.crag, g.things.flag) else { println!("Welt {seed}: kein Mond, Wald {}", g.world.grove.is_some()); continue };
                n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!("Welt {seed}: Spalt {:.0} m vom Start auf {:.0} m, Steigung {:.2}, Flagge {:.0} m", flat(c.pos).length(), c.pos.y, g.world.slope(c.pos.x, c.pos.z, 3.0).length(), flat(f).length());
                let q = c.out();
                assert!(g.world.height(q.x, q.y) > g.world.water(q.x, q.y) && f.distance(c.pos) > 8.0);
            }
        }); }));
        assert!(n.into_inner() >= 10);
    }

    /// Der ganze Weg: Flagge holen, durch den Fels auf den Mond, hissen, durch die Gänge, aus der Hütte hinaus.
    #[test]
    fn to_the_moon_and_back() {
        let mut g = world();
        g.home = false;
        g.things.cows.clear();
        let f = g.things.flag.unwrap();
        (g.player.pos, g.player.face) = (f + Vec3::X * 0.5, -Vec2::X);
        g.stream(usize::MAX);
        g.step(&Pad::default());
        assert!(g.sports.flag && g.things.flag.is_none(), "Flagge nicht eingesammelt");
        let c = g.things.crag.unwrap();
        let q = c.out();
        (g.player.pos, g.player.face) = (vec3(q.x, g.world.height(q.x, q.y), q.y), -c.dir);
        g.stream(usize::MAX);
        assert!(walk(&mut g, Vec3::ZERO, flat(c.pos) - c.dir, 8, &|g| g.moon.is_some()), "kommt nicht hinein: {} {:?}", g.player.pos - c.pos, g.player.state);
        // Umkehren geht noch
        assert!(walk(&mut g, PIT, vec2(0.0, -4.0), 6, &|g| g.moon.is_none()));
        assert!(!g.home && flat(g.player.pos).distance(q) < 1.0);
        assert!(walk(&mut g, Vec3::ZERO, flat(c.pos) - c.dir, 8, &|g| g.moon.is_some()));
        for t in hill().tubes.iter().map(|t| t.b) {
            walk(&mut g, PIT, t, 12, &|g| g.moon.as_ref().unwrap().stage != Stage::Hill || flat(g.player.pos - PIT).distance(t) < 0.5);
        }
        let stage = |g: &Game| g.moon.as_ref().map(|m| m.stage);
        assert_eq!(stage(&g), Some(Stage::Land));
        assert!(g.sports.mooned);
        // Ein Sprung geht hoch hinaus und dauert lang
        let from = g.player.pos.y;
        g.step(&Pad { jump: true, ..Default::default() });
        let (mut top, mut n) = (0.0_f32, 0);
        while g.moon.as_ref().unwrap().up {
            g.step(&Pad::default());
            (top, n) = (top.max(g.player.pos.y - from), n + 1);
            assert!(n < 1200);
        }
        assert!((4.0..6.0).contains(&top) && (500..700).contains(&n), "Sprung {top} m, {n} Schritte");
        // Flagge
        walk(&mut g, LAND, START + vec2(-2.0, -4.0), 6, &|_| false);
        assert_eq!(g.under().unwrap().offer(), "FLAGGE HISSEN");
        (0..240).for_each(|i| g.step(&Pad { act: i < 3, ..Default::default() }));
        assert!(g.sports.planted.is_some() && g.under().unwrap().offer().is_empty());
        // Zur Höhle und dem richtigen Weg nach zum Portal
        let to = DOOR.0 + DOOR.1 * 3.0;
        walk(&mut g, LAND, to, 60, &|g| flat(g.player.pos - LAND).distance(to) < 0.6);
        assert!(walk(&mut g, LAND, DOOR.0 - DOOR.1, 10, &|g| stage(g) == Some(Stage::Caves)), "{}", g.player.pos - LAND);
        for k in ROUTE.iter().skip(1) {
            let to = NODES[*k].0;
            assert!(walk(&mut g, PIT, to, 20, &|g| flat(g.player.pos - PIT).distance(to) < 0.5), "kommt nicht bis Kammer {k}");
            assert!(caves().depth(flat(g.cam.eye - PIT)) > 0.0);
        }
        assert!(walk(&mut g, PIT, gate().0, 8, &|g| stage(g) == Some(Stage::Hut)));
        // Umsehen, dann zur Tür hinaus
        for to in [vec2(-1.2, 0.5), vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            walk(&mut g, ROOM, to, 3, &|_| false);
            let e = g.cam.eye - ROOM;
            assert!(e.x.abs() < HALF.x && e.z.abs() < HALF.y && flat(g.player.pos - ROOM).distance(to) < 0.4, "{e} {}", g.player.pos - ROOM);
        }
        assert!(walk(&mut g, ROOM, vec2(0.0, 4.0), 5, &|g| g.moon.is_none()), "kommt nicht hinaus");
        let hut = g.world.grove.as_ref().unwrap().hut();
        assert!(!g.home && g.player.state == State::Ground && flat(hut.pos).distance(flat(g.player.pos)) < 6.0);
        // Von außen bleibt sie zu
        (0..360).for_each(|i| { let d = (flat(hut.pos) - flat(g.player.pos)).normalize(); let mv = vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward())); g.step(&Pad { mv, act: i % 20 == 0, ..Default::default() }) });
        assert!(!g.home && g.moon.is_none());
    }

    /// Jede Kammer der Mondhöhle hängt am Netz, und es gibt echte Sackgassen.
    #[test]
    fn the_caves_are_nested() {
        let rock = caves();
        for (a, b) in PATHS {
            assert!((0..=40).all(|k| rock.depth(NODES[a].0.lerp(NODES[b].0, k as f32 / 40.0)) > 0.9));
        }
        // Sackgassen hängen nur an ihrem einen Gang
        for dead in [2, 6, 10] {
            assert_eq!(PATHS.iter().filter(|(a, b)| *a == dead || *b == dead).count(), 1);
            let (at, r, _) = NODES[dead];
            let gaps = (0..90).filter(|k| rock.depth(at + Vec2::from_angle(*k as f32 * TAU / 90.0) * (r + 1.0)) > 0.0).count();
            assert!((3..40).contains(&gaps), "Kammer {dead}: {gaps}");
        }
        assert!(ROUTE.windows(2).all(|w| PATHS.contains(&(w[0], w[1]))));
    }
}
