//! Geheimes Großraumbüro unter einem Gullydeckel: In jeder Kabine sitzt ein Erwachsener.
//! Wer ihm einen Streich spielt, wird verfolgt, bis er ein Ei hergibt.

use crate::den::Glow;
use crate::fun::Fun;
use crate::game::{Bit, Bits, Camera, DT, Pad};
use crate::grotto::{Exit, Under, smooth};
use crate::mine::PIT;
use crate::models::{Item, Model};
use crate::mummy::{bone, limb};
use crate::player::{Gesture, Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

/// Halbe Breite, Höhe, halbe Tiefe des Saals
const HALL: Vec3 = vec3(8.6, 3.0, 8.0);
/// Kabine: halbe Breite, Tiefe, Höhe der Stellwände; Mitte der Doppelreihen
const WIDE: f32 = 1.5;
const DEEP: f32 = 2.4;
const PANEL: f32 = 1.36;
const ROW: f32 = 3.6;
pub const CUBES: usize = 16;
pub const PRANKS: usize = 4;
/// Halbmesser der Figur und der Erwachsenen
const BODY: f32 = 0.26;
const ADULT: f32 = 0.20;
/// Dauer eines Streichs, Schreck, Aufstehen und Hinsetzen, Freude über das Ei
const PRANK: f32 = 0.55;
const SHOCK: f32 = 0.9;
const RISE: f32 = 0.7;
const JOY: f32 = 1.7;
/// Tempo beim Verfolgen und auf dem Rückweg; so nah hat er einen, so weit reicht man ein Ei.
const CHASE: f32 = 3.1;
const STROLL: f32 = 1.5;
const CAUGHT: f32 = 0.56;
const GIVE: f32 = 2.3;
/// Sitzplatz und Stehplatz in der Kabine
const SEAT: Vec2 = vec2(0.0, 1.12);
const STAND: Vec2 = vec2(0.0, 1.85);
/// Fahrstuhl in der linken Wand
const LIFT: Vec2 = vec2(-HALL.x, 0.0);
/// Raster für die Wege
const CELL: f32 = 0.25;
const NX: i32 = (HALL.x * 2.0 / CELL) as i32;
const NZ: i32 = (HALL.z * 2.0 / CELL) as i32;
const FAR: u16 = u16::MAX;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

fn yaw(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

// ---------- Kabinen ----------

/// Mitte der Rückwand und Richtung zur offenen Seite.
fn cube(k: usize) -> (Vec2, f32) {
    let (col, row) = (k % 4, k / 4);
    (vec2(-4.5 + 3.0 * col as f32, if row < 2 { -ROW } else { ROW }), if row % 2 == 0 { -1.0 } else { 1.0 })
}

/// Kabinenmaß: x nach rechts, y von der Rückwand zur offenen Seite.
fn spot(k: usize, q: Vec2) -> Vec2 {
    let (at, o) = cube(k);
    at + q * o
}

fn frame(k: usize) -> Mat4 {
    let (at, o) = cube(k);
    Mat4::from_rotation_translation(Quat::from_rotation_y(if o > 0.0 { 0.0 } else { PI }), PIT + up3(at, 0.0))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Prank {
    Papers,
    Folders,
    Plug,
    Desk,
}

const ALL: [Prank; PRANKS] = [Prank::Papers, Prank::Folders, Prank::Plug, Prank::Desk];

impl Prank {
    /// Ort in der Kabine, dort schwebt auch die Marke.
    fn at(self) -> Vec3 {
        match self {
            Prank::Papers => vec3(0.98, 0.84, 0.50),
            Prank::Folders => vec3(1.18, 1.00, 1.55),
            Prank::Plug => vec3(-1.44, 0.32, 1.45),
            Prank::Desk => vec3(-0.95, 0.90, 0.50),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Prank::Papers => "ZETTEL VERTEILEN",
            Prank::Folders => "ORDNERBERG UMSTOSSEN",
            Prank::Plug => "STECKER ZIEHEN",
            Prank::Desk => "SCHREIBTISCH VERWÜSTEN",
        }
    }

    fn cheer(self) -> &'static str {
        match self {
            Prank::Papers => "ES SCHNEIT FORMULARE! +5",
            Prank::Folders => "RUMMS! ALLE ORDNER AM BODEN! +5",
            Prank::Plug => "BILDSCHIRM SCHWARZ! WAR DAS GESPEICHERT? +5",
            Prank::Desk => "SO EIN DURCHEINANDER! +5",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Work,
    Shock,
    Rise,
    Chase,
    /// Freut sich über das Ei
    Joy,
    Home,
    Sit,
}

struct Worker {
    phase: Phase,
    t: f32,
    pos: Vec2,
    face: Vec2,
    walk: f32,
    egg: bool,
    /// Weg zurück in die Kabine
    way: Vec<u16>,
}

pub struct Office {
    workers: Vec<Worker>,
    /// Zeit seit jedem Streich
    done: [[Option<f32>; PRANKS]; CUBES],
    now: Option<(usize, Prank)>,
    work: Option<(usize, Prank, f32)>,
    /// Diesem Erwachsenen könnte man gerade ein Ei geben
    near: Option<usize>,
    lift: bool,
    eggs: bool,
    held: bool,
    /// Wege zur Figur
    field: Vec<u16>,
    grid: Vec<bool>,
    tick: u32,
    seed: u32,
}

/// Stellwände: Mitte und halbe Maße.
fn panels() -> Vec<(Vec2, Vec2)> {
    [-ROW, ROW].into_iter().flat_map(|z| (0..5).map(move |k| (vec2(-6.0 + 3.0 * k as f32, z), vec2(0.03, DEEP))).chain([(vec2(0.0, z), vec2(6.03, 0.03))])).collect()
}

/// Was sonst im Saal herumsteht: Kopierer, Wasserspender, Pflanzen.
const STUFF: [(Vec2, Vec2); 5] = [
    (vec2(8.05, -1.0), vec2(0.45, 0.45)),
    (vec2(8.25, 0.6), vec2(0.25, 0.22)),
    (vec2(8.10, 7.50), vec2(0.28, 0.28)),
    (vec2(-8.10, -7.50), vec2(0.28, 0.28)),
    (vec2(-8.10, 1.60), vec2(0.28, 0.28)),
];

fn cell(q: Vec2) -> (i32, i32) {
    (((q.x + HALL.x) / CELL).floor() as i32, ((q.y + HALL.z) / CELL).floor() as i32)
}

fn middle(x: i32, z: i32) -> Vec2 {
    vec2((x as f32 + 0.5) * CELL - HALL.x, (z as f32 + 0.5) * CELL - HALL.z)
}

fn index(x: i32, z: i32) -> Option<usize> {
    ((0..NX).contains(&x) && (0..NZ).contains(&z)).then(|| (z * NX + x) as usize)
}

impl Office {
    pub fn new(seed: u32, p: &mut Player, cam: &mut Camera, eggs: bool) -> Self {
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.suit, p.vel) = (None, 0.0, false, false, false, false, Vec3::ZERO);
        p.enter(State::Ground);
        p.tour = None;
        (p.pos, p.face) = (PIT + up3(LIFT + vec2(1.05, 0.0), 0.0), Vec2::X);
        (cam.yaw, cam.pitch) = (p.face.x.atan2(-p.face.y), 0.42);
        cam.focus = p.pos + Vec3::Y * 1.2;
        let workers = (0..CUBES).map(|k| Worker { phase: Phase::Work, t: unit(hash(k as i32, 3, seed)) * 9.0, pos: spot(k, SEAT), face: vec2(0.0, -cube(k).1), walk: 0.0, egg: false, way: Vec::new() }).collect();
        let mut q = Office { workers, done: [[None; PRANKS]; CUBES], now: None, work: None, near: None, lift: false, eggs, held: true, field: Vec::new(), grid: Vec::new(), tick: 0, seed };
        q.survey();
        q.film(p, cam, &Pad::default());
        q
    }

    /// Für Prüfbilder: vor den Ordnerberg oder die Steckdose einer Kabine.
    pub fn visit(p: &mut Player, cam: &mut Camera, plug: bool) {
        let (k, t, q) = if plug { (5, Prank::Plug, vec2(-0.5, 1.9)) } else { (6, Prank::Folders, vec2(0.72, 1.75)) };
        p.pos = PIT + up3(spot(k, q), 0.0);
        p.face = (spot(k, vec2(t.at().x, t.at().z)) - spot(k, q)).normalize();
        (cam.yaw, cam.pitch) = (if plug { -0.35 } else { 0.35 }, 0.62);
        cam.focus = p.pos + Vec3::Y * 1.2;
    }

    /// Alles, wogegen man läuft.
    fn blocks(&self) -> Vec<(Vec2, Vec2)> {
        let mut out = panels();
        out.extend(STUFF);
        for k in 0..CUBES {
            out.push((spot(k, vec2(0.0, 0.40)), vec2(1.46, 0.37)));
            out.push((spot(k, vec2(0.0, 1.16)), vec2(0.24, 0.26)));
            if self.done[k][1].is_none() {
                out.push((spot(k, vec2(1.20, 1.55)), vec2(0.20, 0.18)));
            }
        }
        out
    }

    /// Freie Felder des Rasters
    fn survey(&mut self) {
        let blocks = self.blocks();
        let r = ADULT + 0.04;
        self.grid = (0..NZ).flat_map(|z| (0..NX).map(move |x| middle(x, z))).map(|q| {
            q.x.abs() < HALL.x - r && q.y.abs() < HALL.z - r && blocks.iter().all(|(m, h)| { let d = (q - *m).abs() - *h; d.x > r || d.y > r })
        }).collect();
    }

    /// Schritte von jedem Feld bis `to`.
    fn flood(&self, to: Vec2) -> Vec<u16> {
        let mut out = vec![FAR; self.grid.len()];
        let mut line = VecDeque::new();
        let (cx, cz) = cell(to);
        for r in 0..4 {
            for (x, z) in (-r..=r).flat_map(|a| (-r..=r).map(move |b| (cx + a, cz + b))) {
                if let Some(i) = index(x, z).filter(|i| self.grid[*i] && middle(x, z).distance(to) < 0.2 + 0.25 * r as f32) {
                    out[i] = 0;
                    line.push_back((x, z));
                }
            }
            if !line.is_empty() {
                break;
            }
        }
        while let Some((x, z)) = line.pop_front() {
            let n = out[index(x, z).unwrap()] + 1;
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let open = |x: i32, z: i32| index(x, z).filter(|i| self.grid[*i]);
                if let Some(i) = open(x + a, z + b).filter(|i| out[*i] == FAR && open(x + a, z).is_some() && open(x, z + b).is_some()) {
                    out[i] = n;
                    line.push_back((x + a, z + b));
                }
            }
        }
        out
    }

    /// Nächster Schritt auf dem Weg, den `field` beschreibt.
    fn along(&self, field: &[u16], q: Vec2) -> Option<Vec2> {
        let (x, z) = cell(q);
        let at = |x: i32, z: i32| index(x, z).map_or(FAR, |i| field[i]);
        let mine = at(x, z);
        let open = |x: i32, z: i32| index(x, z).is_some_and(|i| self.grid[i]);
        let all = (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b))).filter(|(a, b)| (*a, *b) != (0, 0));
        // Steht er auf einem gesperrten Feld, erst einmal auf das nächste freie
        let best = all.filter(|(a, b)| at(x + a, z + b) != FAR && (mine == FAR || (a.abs() < 2 && b.abs() < 2 && open(x + a, z) && open(x, z + b))))
            .min_by_key(|(a, b)| if mine == FAR { (a * a + b * b) as u32 * 1000 + at(x + a, z + b) as u32 } else { at(x + a, z + b) as u32 * 10 + (a * a + b * b) as u32 })?;
        if mine != FAR && at(x + best.0, z + best.1) >= mine {
            return None;
        }
        Some((middle(x + best.0, z + best.1) - q).normalize_or_zero())
    }

    fn walk(&self, p: &mut Player, cam: &Camera, pad: &Pad) -> Vec2 {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let v = flat(p.vel);
        let v = v + (dir * if pad.run { 5.0 } else { 2.6 } - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - PIT);
        let mut q = old + v * DT;
        let blocks = self.blocks();
        for _ in 0..2 {
            shove(&mut q, &blocks, BODY);
        }
        p.pos = PIT + up3(q, 0.0);
        p.vel = up3(q - old, 0.0) / DT;
        p.anim += (q - old).length();
        p.lean = Vec2::ZERO;
        q
    }

    /// Was vor der Figur liegt und noch heil ist.
    fn choose(&self, q: Vec2, face: Vec2) -> Option<(usize, Prank)> {
        let rate = |k: usize, t: Prank| {
            let at = t.at();
            let d = spot(k, vec2(at.x, at.z)) - q;
            let off = face.angle_between(d).abs();
            // Nicht über die Stellwand hinweg
            let (mid, o) = cube(k);
            let l = (q - mid) * o;
            let inside = l.x.abs() < WIDE && (0.0..DEEP + 0.3).contains(&l.y);
            (inside && d.length() < 1.15 && (off < 1.5 || d.length() < 0.5)).then(|| d.length() + 0.5 * off)
        };
        (0..CUBES).flat_map(|k| ALL.map(|t| (k, t))).filter(|(k, t)| self.done[*k][*t as usize].is_none()).filter_map(|(k, t)| Some((rate(k, t)?, (k, t)))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1)
    }

    fn strike(&mut self, k: usize, t: Prank, s: &mut Sports, bits: &mut Vec<Bit>) {
        self.done[k][t as usize] = Some(0.0);
        s.points += 5;
        s.pranks += 1;
        s.message = Some((t.cheer().to_string(), 1.9));
        s.noises.extend(match t {
            Prank::Papers => [Noise::Rustle, Noise::Rustle],
            Prank::Folders => [Noise::Crash, Noise::Rustle],
            Prank::Plug => [Noise::Pop, Noise::Fizz],
            Prank::Desk => [Noise::Clang, Noise::Crack],
        });
        let at = frame(k).transform_point3(t.at());
        for i in 0..8 {
            let h = hash(i, k as i32, 31);
            let v = vec3(unit(h) - 0.5, 0.7 + unit(h >> 8), unit(h >> 16) - 0.5) * 2.2;
            bits.push(Bit { pos: at, vel: v, life: 0.5, kind: if t == Prank::Plug { Bits::Spark } else { Bits::Dust } });
        }
        let w = &mut self.workers[k];
        if w.phase == Phase::Work {
            (w.phase, w.t, w.egg) = (Phase::Shock, 0.0, false);
        }
        self.survey();
    }

    /// Alle Erwachsenen einen Schritt weiter; `true`: Einer hat die Figur erwischt.
    fn staff(&mut self, q: Vec2, s: &mut Sports) -> bool {
        if self.tick.is_multiple_of(10) && self.workers.iter().any(|w| matches!(w.phase, Phase::Rise | Phase::Chase)) {
            self.field = self.flood(q);
        }
        let mut caught = false;
        for k in 0..CUBES {
            let others: Vec<Vec2> = self.workers.iter().enumerate().filter(|(i, w)| *i != k && matches!(w.phase, Phase::Chase | Phase::Home)).map(|(_, w)| w.pos).collect();
            let (seat, stand, desk) = (spot(k, SEAT), spot(k, STAND), vec2(0.0, -cube(k).1));
            let w = &self.workers[k];
            let way = match w.phase {
                // Aus der Nähe geradewegs, sonst um die Stellwände herum
                Phase::Chase if w.pos.distance(q) < 0.9 && self.clear(w.pos, q) => Some((q - w.pos).normalize_or_zero()),
                Phase::Chase if !self.field.is_empty() => self.along(&self.field, w.pos),
                Phase::Home if w.pos.distance(stand) < 0.45 && self.clear(w.pos, stand) => Some((stand - w.pos).normalize_or_zero()),
                Phase::Home => self.along(&w.way, w.pos),
                _ => None,
            };
            let home = (w.phase == Phase::Joy && w.t + DT >= JOY).then(|| self.flood(stand));
            let blocks = if matches!(w.phase, Phase::Chase | Phase::Home) { self.blocks() } else { Vec::new() };
            let w = &mut self.workers[k];
            w.t += DT;
            let look;
            match w.phase {
                Phase::Work => look = desk,
                Phase::Shock => {
                    // Der Drehstuhl schwenkt herum
                    look = q - w.pos;
                    if w.t >= SHOCK {
                        (w.phase, w.t) = (Phase::Rise, 0.0);
                    }
                }
                Phase::Rise => {
                    look = -desk;
                    w.pos = seat.lerp(stand, smooth(0.0, RISE, w.t));
                    w.walk += 1.1 * DT;
                    if w.t >= RISE {
                        (w.phase, w.t) = (Phase::Chase, 0.0);
                        s.message = Some((if s.eggs > 0 { "DER ERWACHSENE KOMMT! GIB IHM EIN EI." } else { "DER ERWACHSENE KOMMT! KEIN EI DABEI? LAUF!" }.to_string(), 2.8));
                    }
                }
                Phase::Chase | Phase::Home => {
                    let pace = if w.phase == Phase::Chase { CHASE } else { STROLL };
                    let was = w.pos;
                    if let Some(d) = way {
                        look = d;
                        w.pos += d * pace * DT;
                        for o in &others {
                            let d = w.pos - *o;
                            if d.length() < 0.5 {
                                w.pos += d.normalize_or(Vec2::X) * (0.5 - d.length()) * 0.2;
                            }
                        }
                        shove(&mut w.pos, &blocks, ADULT);
                    } else {
                        look = q - w.pos;
                    }
                    w.walk += w.pos.distance(was);
                    caught |= w.phase == Phase::Chase && w.pos.distance(q) < CAUGHT;
                    if w.phase == Phase::Home && w.pos.distance(stand) < 0.10 {
                        (w.phase, w.t) = (Phase::Sit, 0.0);
                    }
                }
                Phase::Joy => {
                    look = q - w.pos;
                    if let Some(f) = home {
                        (w.phase, w.t, w.way) = (Phase::Home, 0.0, f);
                    }
                }
                Phase::Sit => {
                    look = desk;
                    w.pos = stand.lerp(seat, smooth(0.0, RISE, w.t));
                    if w.t >= RISE + 2.5 {
                        // Aufgegessen, weiter geht die Arbeit
                        (w.phase, w.t, w.egg) = (Phase::Work, 0.0, false);
                    }
                }
            }
            if look.length() > 0.01 {
                let turn = w.face.angle_between(look);
                w.face = Vec2::from_angle(turn * (1.0 - (-9.0 * DT).exp())).rotate(w.face).normalize_or(desk);
            }
        }
        caught
    }

    /// Steht nichts zwischen `a` und `b`?
    fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let blocks = self.blocks();
        (1..10).all(|i| { let q = a.lerp(b, i as f32 / 10.0); blocks.iter().all(|(m, h)| { let d = (q - *m).abs() - *h; d.x > 0.0 || d.y > 0.0 }) })
    }

    fn film(&self, p: &Player, cam: &mut Camera, pad: &Pad) {
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.2, 1.1);
        if pad.look.length() < 0.05 && p.speed() > 0.8 {
            let turn = (p.face.x.atan2(-p.face.y) - cam.yaw + PI).rem_euclid(TAU) - PI;
            cam.yaw += turn * (1.0 - smooth(1.7, 2.6, turn.abs())) * 1.9 * DT;
        }
        cam.fov = 1.05;
        cam.focus += (p.pos + Vec3::Y * 1.2 - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let back = -vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos());
        let walls = panels();
        // Über die Stellwände hinweg, aber nicht hindurch
        let free = (1..=17).map(|k| 0.2 * k as f32).take_while(|l| {
            let e = cam.focus + back * *l - PIT;
            e.y > PANEL + 0.12 || walls.iter().all(|(m, h)| { let d = (flat(e) - *m).abs() - *h; d.x > 0.14 || d.y > 0.14 })
        }).last().unwrap_or(0.2);
        let dist = cam.eye.distance(cam.focus);
        let dist = dist + (free - dist) * (1.0 - (-(if free < dist { 24.0 } else { 3.0 }) * DT).exp());
        let r = vec3(0.25, 0.30, 0.25);
        cam.eye = (cam.focus + back * dist.min(free + 0.1)).clamp(PIT + vec3(-HALL.x, 0.0, -HALL.z) + r, PIT + HALL - r);
    }
}

/// Schiebt `q` aus allen Rechtecken und hält es im Saal.
fn shove(q: &mut Vec2, blocks: &[(Vec2, Vec2)], r: f32) {
    for (m, h) in blocks {
        let near = q.clamp(*m - *h, *m + *h);
        let d = *q - near;
        if d == Vec2::ZERO {
            let l = *q - *m;
            let gap = *h - l.abs();
            if gap.x < gap.y { q.x = m.x + (h.x + r) * l.x.signum() } else { q.y = m.y + (h.y + r) * l.y.signum() }
        } else if d.length() < r {
            *q = near + d.normalize() * r;
        }
    }
    let far = vec2(HALL.x, HALL.z) - r;
    *q = q.clamp(-far, far);
}

impl Under for Office {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.tick += 1;
        p.gesture = Gesture::None;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        for t in self.done.iter_mut().flatten().flatten() {
            *t += DT;
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        let q = self.walk(p, cam, &if self.work.is_some() { Pad { mv: Vec2::ZERO, ..*pad } } else { *pad });
        self.eggs = s.eggs > 0;
        self.now = self.choose(q, p.face);
        self.lift = q.distance(LIFT) < 1.15;
        self.near = (0..CUBES).filter(|k| matches!(self.workers[*k].phase, Phase::Shock | Phase::Rise | Phase::Chase) && self.workers[*k].pos.distance(q) < GIVE).min_by(|a, b| self.workers[*a].pos.distance(q).total_cmp(&self.workers[*b].pos.distance(q)));
        if let Some((k, t, age)) = self.work {
            let at = t.at();
            p.face = (spot(k, vec2(at.x, at.z)) - q).normalize_or(p.face);
            p.gesture = if t == Prank::Plug { Gesture::Tug(age) } else { Gesture::Work(age / PRANK) };
            self.work = (age + DT < PRANK).then_some((k, t, age + DT));
            if self.work.is_none() {
                self.strike(k, t, s, bits);
            }
        } else if press {
            if let Some(k) = self.near.filter(|_| self.eggs) {
                let w = &mut self.workers[k];
                (w.phase, w.t, w.egg) = (Phase::Joy, 0.0, true);
                p.face = (w.pos - q).normalize_or(p.face);
                s.eggs -= 1;
                s.bribed += 1;
                s.points += 10;
                s.noises.push(Noise::Found);
                s.message = Some(("OH, EIN EI! NA GUT, ICH HABE NICHTS GESEHEN. +10".to_string(), 2.8));
            } else if let Some((k, t)) = self.now {
                self.work = Some((k, t, 0.0));
            } else if self.lift {
                return Some(Exit::Hatch(false));
            }
        }
        let caught = self.staff(q, s);
        self.film(p, cam, pad);
        caught.then_some(Exit::Hatch(true))
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        if self.work.is_some() {
            ""
        } else if self.near.is_some() && self.eggs {
            "DEM ERWACHSENEN EIN EI GEBEN"
        } else if let Some((_, t)) = self.now {
            t.label()
        } else if self.lift {
            "MIT DEM FAHRSTUHL NACH OBEN"
        } else {
            ""
        }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        (0.10, vec3(0.05, 0.06, 0.05))
    }

    fn mark(&self) -> Option<Vec3> {
        if self.work.is_some() {
            return None;
        }
        if let Some(k) = self.near.filter(|_| self.eggs) {
            return Some(PIT + up3(self.workers[k].pos, 2.05));
        }
        self.now.map(|(k, t)| frame(k).transform_point3(t.at() + Vec3::Y * 0.1)).or(self.lift.then_some(PIT + up3(LIFT + vec2(0.1, 0.0), 2.3)))
    }

    fn shadow(&self) -> Option<f32> {
        Some(PIT.y + 0.02)
    }

    fn frames(&self, _: f32) -> Vec<(usize, Mat4)> {
        vec![(0, Mat4::from_translation(PIT))]
    }

    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        for k in 0..CUBES {
            self.clutter(k, &mut out);
            let w = &self.workers[k];
            let up = matches!(w.phase, Phase::Chase | Phase::Joy | Phase::Home);
            // Der Drehstuhl schaut wie sein Besitzer, solange er darauf sitzt
            let d = if up { vec2(0.0, -cube(k).1) } else { w.face };
            out.push((Item::SwivelChair, Mat4::from_rotation_translation(Quat::from_rotation_y(yaw(d)), PIT + up3(spot(k, SEAT), 0.0))));
            w.draw(k, self.seed, time, &mut out);
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        let mut out = Vec::new();
        let flat4 = |c: Vec3, u: Vec3, v: Vec3| [c - u + v, c + u + v, c + u - v, c - u - v];
        // Leuchtstoffröhren, eine flackert
        for (i, x) in [-6.0f32, -2.0, 2.0, 6.0].into_iter().enumerate() {
            for (j, z) in [-7.0f32, -3.6, 0.0, 3.6, 7.0].into_iter().enumerate() {
                if (i, j) == (2, 1) && hash((self.tick / 7) as i32, 5, 3).is_multiple_of(6) {
                    continue;
                }
                out.push((flat4(PIT + vec3(x, HALL.y - 0.03, z), Vec3::X * 0.75, Vec3::Z * 0.16), Glow::Pale, 1.1));
            }
        }
        // Bildschirme, solange der Stecker steckt: Tabellen auf hellem Grund
        for k in (0..CUBES).filter(|k| self.done[*k][2].is_none()) {
            let m = frame(k);
            let quad = |x: f32, y: f32, w: f32, h: f32, z: f32| flat4(vec3(x, y, z), Vec3::X * w, Vec3::Y * h).map(|p| m.transform_point3(p));
            out.push((quad(0.0, 1.07, 0.225, 0.135, 0.342), if k % 3 == 1 { Glow::Sky } else { Glow::Pale }, 1.1));
            for i in 0..5 {
                let l = 0.05 + 0.11 * unit(hash(i, k as i32, 7 + (self.tick / 200) * (i == 4) as u32));
                out.push((quad(-0.19 + l, 1.155 - 0.042 * i as f32, l, 0.011, 0.346), if i == 0 { Glow::Sun } else if k % 3 == 1 { Glow::Pale } else { Glow::Sky }, 1.1));
            }
        }
        // Anzeige über dem Fahrstuhl
        let at = PIT + up3(LIFT, 2.42) + Vec3::X * 0.07;
        out.push(([at + vec3(0.0, 0.06, 0.07), at + vec3(0.0, 0.06, -0.07), at + vec3(0.0, -0.05, 0.0), at + vec3(0.0, -0.05, 0.0)].map(|p| vec3(p.x, 2.0 * at.y - p.y, p.z)), Glow::Sun, 1.1));
        out
    }
}

impl Office {
    /// Alles, was in der Kabine durcheinandergeraten kann.
    fn clutter(&self, k: usize, out: &mut Vec<(Item, Mat4)>) {
        let m = frame(k);
        let put = |out: &mut Vec<(Item, Mat4)>, i: Item, at: Vec3, rot: Quat| out.push((i, m * Mat4::from_rotation_translation(rot, at)));
        let rnd = |i: i32, n: u32| unit(hash(i, k as i32, n));
        match self.done[k][0] {
            None => put(out, Item::Forms, vec3(0.98, 0.765, 0.42), Quat::from_rotation_y(0.15)),
            Some(t) => for i in 0..14 {
                // Segelt im Zickzack herab, auf den Tisch oder auf den Boden
                let to = vec3(-1.3 + 2.6 * rnd(i, 51), 0.0, 0.15 + 2.5 * rnd(i, 52));
                let low = if to.z < 0.78 { 0.775 } else { 0.012 } + 0.002 * i as f32;
                let u = (t / (0.9 + 1.1 * rnd(i, 53))).min(1.0);
                let from = vec3(0.98, 0.80, 0.42);
                let at = from.lerp(to, u);
                let wag = (1.0 - u) * (t * 7.0 + i as f32).sin();
                let y = low + (0.8 - low + 1.5 * u) * (1.0 - u) + if u < 1.0 { 0.06 } else { 0.0 };
                put(out, Item::Form, vec3(at.x + 0.12 * wag, y, at.z), Quat::from_rotation_y(TAU * rnd(i, 54)) * Quat::from_rotation_z(0.7 * wag));
            },
        }
        match self.done[k][1] {
            None => put(out, Item::BinderPile, vec3(1.20, 0.0, 1.55), Quat::IDENTITY),
            Some(t) => for i in 0..9 {
                // Der Turm kippt zur Kabinenmitte, oben fliegt es am weitesten
                let (h, u) = (0.05 + 0.10 * i as f32, smooth(0.0, 0.45 + 0.04 * i as f32, t));
                let to = vec3(1.12 - 0.13 * i as f32 - 0.25 * rnd(i, 61), 0.045 + 0.05 * (i % 2) as f32, 1.55 + 0.9 * (rnd(i, 62) - 0.5));
                let at = vec3(1.20, h, 1.55).lerp(to, u) + Vec3::Y * 0.3 * h * (u * PI).sin();
                let turn = Quat::from_rotation_y(u * (rnd(i, 63) - 0.5) * 4.0) * Quat::from_rotation_z(u * TAU * if i > 3 { 1.0 } else { 0.0 });
                put(out, [Item::BinderBlue, Item::BinderRed, Item::BinderGreen][i as usize % 3], at, turn);
            },
        }
        // Das Kabel führt vom Rechner zur Steckdose; gezogen liegt es am Boden
        let pc = vec3(-1.20, 0.12, 0.72);
        let socket = vec3(-1.44, 0.32, 1.45);
        let end = self.done[k][2].map_or(socket, |t| socket.lerp(vec3(-1.05, 0.03, 1.30), smooth(0.0, 0.35, t)));
        let mid = vec3(-1.36, 0.02, 1.10);
        for (a, b) in [(pc, mid), (mid, end)] {
            bone(out, Item::Cable, m.transform_point3(a), m.transform_point3(b));
        }
        let pulled = self.done[k][2].is_some();
        put(out, Item::MainsPlug, end, if pulled { Quat::from_rotation_y(0.7) } else { Quat::IDENTITY });
        let messy = self.done[k][3].is_some();
        put(out, if messy { Item::DeskMess } else { Item::DeskNeat }, vec3(-0.95, 0.765, 0.42), Quat::IDENTITY);
        put(out, Item::Keyboard, vec3(0.0, 0.765, 0.60), if messy { Quat::from_rotation_y(0.5) } else { Quat::IDENTITY });
    }
}

impl Worker {
    fn draw(&self, k: usize, seed: u32, time: f32, out: &mut Vec<(Item, Mat4)>) {
        use Phase::*;
        let h = hash(k as i32, 77, seed);
        let (trunk, sleeve) = [(Item::ShirtWhite, Item::SleeveWhite), (Item::ShirtBlue, Item::SleeveBlue), (Item::Blazer, Item::SleeveDark)][k % 3];
        // Zum Blazer der Dutt, sonst Glatze, Scheitel oder grauer Schnauzer
        let head = if k % 3 == 2 { Item::HeadBun } else { [Item::HeadBald, Item::HeadParted, Item::HeadGrey][(k + (h % 3) as usize) % 3] };
        // 1 im Sitzen, 0 im Stehen
        let sit = match self.phase { Work | Shock => 1.0, Rise => 1.0 - smooth(0.0, 0.45, self.t), Sit => smooth(0.3, RISE, self.t), _ => 0.0 };
        let big = 1.10;
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(big), Quat::from_rotation_y(yaw(self.face)), PIT + up3(self.pos, 0.0));
        let a = self.walk * if self.phase == Home { 4.4 } else { 3.4 };
        let going = matches!(self.phase, Chase | Home | Rise) && sit < 0.5;
        let (typing, shock) = (self.phase == Work || (self.phase == Sit && !self.egg), self.phase == Shock);
        let hop = if shock { 0.06 * (self.t * 9.0).sin().max(0.0) * (1.0 - self.t / SHOCK) } else { 0.0 };
        let tilt = if self.phase == Chase { 0.20 } else if typing { 0.06 } else { 0.0 };
        let body = base * Mat4::from_translation(vec3(0.0, -0.33 * sit - if self.phase == Chase { 0.05 } else { 0.0 } + hop + if going { 0.03 * (a * 2.0).sin().abs() } else { 0.0 }, 0.0)) * Mat4::from_rotation_x(tilt);
        out.push((trunk, body));
        let calm = (time * 0.7 + k as f32).sin();
        let nod = match self.phase { Chase => 0.06 * (time * 13.0).sin(), Joy => 0.22 * (self.t * 9.0).sin().max(0.0), _ => 0.06 * calm };
        out.push((head, body * Mat4::from_translation(vec3(0.0, 1.38, 0.01)) * Mat4::from_rotation_x(nod - tilt * 0.7) * Mat4::from_rotation_y(if typing { 0.10 * (time * 0.4 + k as f32 * 2.0).sin() } else { 0.0 })));
        let ahead = base.transform_vector3(Vec3::Z).normalize();
        for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let step = a + i as f32 * PI;
            let swing = if going { if self.phase == Chase { 0.36 } else { 0.20 } } else { 0.0 };
            let foot = vec3(s * 0.11, 0.075 + if going { 0.13 * step.cos().max(0.0) } else { 0.0 }, swing * step.sin()).lerp(vec3(s * 0.12, 0.075, 0.38), sit);
            let hip = body.transform_point3(vec3(s * 0.10, 0.80, 0.0));
            let foot = base.transform_point3(foot);
            limb(out, Item::Trouser, hip, foot, 0.375 * big, ahead + Vec3::Y * sit);
            out.push((Item::Shoe, Mat4::from_scale_rotation_translation(Vec3::splat(big), Quat::from_rotation_y(yaw(self.face)), foot)));
            // Tippen, Arme hochreißen, Faust schütteln, Ei halten
            let tap = 0.018 * (time * 17.0 + k as f32 * 3.0 + i as f32 * 2.0).sin() * (calm > -0.5) as i32 as f32;
            let type_at = vec3(s * 0.13, 1.06 + tap, 0.44);
            let hand = match self.phase {
                _ if self.egg && i == 0 => if self.phase == Sit { vec3(0.05, 1.42 + 0.03 * (time * 8.0).sin(), 0.26) } else { vec3(0.16, 1.30, 0.38) },
                Shock => type_at.lerp(vec3(s * 0.36, 1.66, 0.12), smooth(0.0, 0.18, self.t)),
                Chase if i == 0 => vec3(0.24, 1.62 + 0.07 * (time * 15.0).sin(), 0.22),
                Chase => vec3(-0.17, 1.22 + 0.05 * (a + 1.0).sin(), 0.50),
                Rise | Home | Joy => vec3(s * 0.27, 0.80, 0.06 - 0.5 * swing * step.sin()),
                Work | Sit => type_at,
            };
            let (from, to) = (body.transform_point3(vec3(s * 0.215, 1.27, 0.0)), body.transform_point3(hand));
            let end = limb(out, sleeve, from, to, 0.29 * big, body.transform_vector3(vec3(s * 0.7, -1.0, -0.4)));
            let grip = end.0 + end.1 * 0.05;
            out.push((Item::Palm, Mat4::from_scale_rotation_translation(Vec3::splat(big), Quat::from_rotation_arc(Vec3::Y, end.1), grip)));
            if self.egg && i == 0 {
                out.push((Item::Egg, Mat4::from_translation(grip + Vec3::Y * 0.10)));
            }
        }
    }
}

// ---------- Gullydeckel in der Welt ----------

/// Versteckter Platz zwischen Büschen, ein gutes Stück vom Start.
pub fn hide(w: &crate::world::World, taken: &[Vec3]) -> Option<Vec3> {
    [(36.0, 2.0), (22.0, 2.0), (16.0, 1.6), (12.0, 1.2)].into_iter().find_map(|(from, r)| w.free_spot(17, from, r, taken)).or_else(|| w.nook(17, 22.0, 1.6, taken))
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if p.state == State::Ground && things.hatch.is_some_and(|h| flat(h - p.pos).length() < 1.0 && (h.y - p.pos.y).abs() < 0.9) {
        out.insert(0, Offer::Fun(Fun::Office));
    }
}

/// Deckel, Buschwerk ringsum und verlorene Formulare als Spur.
pub fn hatch_model(w: &crate::world::World, at: Vec3) -> Model {
    let mut m = Model::default();
    let ground = |q: Vec2| w.height(at.x + q.x, at.z + q.y) - at.y;
    let (iron, rim) = (vec3(0.34, 0.35, 0.38), vec3(0.62, 0.60, 0.56));
    m.rod(vec3(0.0, -0.25, 0.0), vec3(0.0, 0.05, 0.0), 0.52, 0.50, 18, rim, 0.4);
    m.rod(vec3(0.0, 0.0, 0.0), vec3(0.0, 0.075, 0.0), 0.41, 0.41, 18, iron, 0.2);
    for k in -3i32..=3 {
        let z = k as f32 * 0.105;
        m.cuboid(vec3(0.0, 0.08, z), vec3((0.15f32 - z * z).sqrt() * 0.94, 0.012, 0.022), iron * 1.25);
    }
    let gap = unit(hash(at.x as i32, at.z as i32, 5)) * TAU;
    for k in 0..7 {
        // Rundherum bis auf eine Lücke
        let h = hash(k, at.x as i32, 8);
        let q = Vec2::from_angle(gap + 0.75 + k as f32 * 0.80) * (1.12 + 0.18 * unit(h));
        let r = 0.50 + 0.14 * unit(h >> 8);
        m.blob(up3(q, ground(q) + 0.30), vec3(r, r * 1.05, r), 0.10, 3, false, vec3(0.20, 0.46, 0.19) * (0.90 + 0.2 * unit(h >> 14)), 1.0, 70 + k);
    }
    for k in 0..5 {
        let h = hash(k, at.z as i32, 9);
        let q = Vec2::from_angle(gap + 0.5 * (unit(h) - 0.5)) * (0.85 + 0.75 * k as f32);
        let turn = Vec2::from_angle(TAU * unit(h >> 9));
        let (u, v) = (turn * 0.105, turn.perp() * 0.148);
        let c = |p: Vec2| up3(p, ground(p) + 0.05);
        m.plate([c(q - u - v), c(q + u - v), c(q + u + v), c(q - u + v)], -Vec3::Y * 9.0, vec3(0.96, 0.96, 0.93));
        m.plate([c(q - u * 0.7 + v * 0.5), c(q + u * 0.7 + v * 0.5), c(q + u * 0.7 + v * 0.7), c(q - u * 0.7 + v * 0.7)].map(|p| p + Vec3::Y * 0.006), -Vec3::Y * 9.0, vec3(0.30, 0.40, 0.66));
    }
    m
}

// ---------- Körper ----------

/// Der leere Saal mit Stellwänden, Tischen und allem, was fest steht.
pub fn hall() -> Model {
    let mut m = Model::default();
    let (x, y, z) = (HALL.x, HALL.y, HALL.z);
    let (wall, trim, steel, dark) = (vec3(0.80, 0.80, 0.74), vec3(0.46, 0.48, 0.50), vec3(0.66, 0.68, 0.71), vec3(0.13, 0.13, 0.15));
    // Teppichfliesen im Schachbrett, Decke in Platten
    for (i, j) in (0..14).flat_map(|i| (0..13).map(move |j| (i, j))) {
        let (a, b) = (vec2(-x + 2.0 * x * i as f32 / 14.0, -z + 2.0 * z * j as f32 / 13.0), vec2(2.0 * x / 14.0, 2.0 * z / 13.0));
        let quad = |h: f32, e: f32| [vec3(a.x + e, h, a.y + e), vec3(a.x + b.x - e, h, a.y + e), vec3(a.x + b.x - e, h, a.y + b.y - e), vec3(a.x + e, h, a.y + b.y - e)];
        m.plate(quad(0.0, 0.0), -Vec3::Y * 9.0, if (i + j) % 2 == 0 { vec3(0.34, 0.39, 0.46) } else { vec3(0.38, 0.43, 0.50) });
        m.plate(quad(y, 0.02), Vec3::Y * 99.0, vec3(0.88, 0.88, 0.85));
        m.plate(quad(y + 0.02, 0.0), Vec3::Y * 99.0, vec3(0.58, 0.58, 0.56));
    }
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * (x + 0.1), y / 2.0, 0.0), vec3(0.1, y / 2.0, z + 0.2), wall);
        m.cuboid(vec3(0.0, y / 2.0, s * (z + 0.1)), vec3(x, y / 2.0, 0.1), wall);
        m.cuboid(vec3(s * (x - 0.01), 0.06, 0.0), vec3(0.02, 0.06, z), trim);
        m.cuboid(vec3(0.0, 0.06, s * (z - 0.01)), vec3(x, 0.06, 0.02), trim);
    }
    for (mid, half) in panels() {
        m.cuboid(up3(mid, PANEL / 2.0), up3(half, PANEL / 2.0 - 0.02), vec3(0.56, 0.62, 0.64));
        m.cuboid(up3(mid, PANEL), up3(half + 0.008, 0.022), trim);
    }
    for k in 0..CUBES {
        let (at, o) = cube(k);
        let p = |a: f32, h: f32, b: f32| up3(at + vec2(a, b) * o, h);
        let wood = vec3(0.78, 0.66, 0.48);
        m.cuboid(p(0.0, 0.74, 0.40), vec3(1.45, 0.022, 0.36), wood);
        for s in [-1.40, 1.40] {
            m.cuboid(p(s, 0.36, 0.40), vec3(0.025, 0.36, 0.33), wood * 0.8);
        }
        // Bildschirm, Rechner, Steckdose, Rollcontainer
        m.cuboid(p(0.0, 1.07, 0.31), vec3(0.25, 0.16, 0.025), dark);
        m.cuboid(p(0.0, 0.85, 0.28), vec3(0.03, 0.09, 0.02), dark);
        m.cuboid(p(0.0, 0.77, 0.30), vec3(0.13, 0.010, 0.08), dark);
        m.cuboid(p(-1.20, 0.24, 0.45), vec3(0.10, 0.22, 0.24), vec3(0.24, 0.25, 0.28));
        m.cuboid(p(-1.20, 0.38, 0.695), vec3(0.07, 0.012, 0.006), vec3(0.5, 0.9, 0.6));
        m.cuboid(p(-1.462, 0.32, 1.45), vec3(0.010, 0.055, 0.055), vec3(0.95, 0.95, 0.93));
        m.cuboid(p(1.10, 0.32, 0.42), vec3(0.20, 0.30, 0.28), steel);
        for i in 0..3 {
            m.cuboid(p(1.10, 0.14 + 0.18 * i as f32, 0.705), vec3(0.06, 0.010, 0.010), dark);
        }
        // Zettel und ein Urlaubsfoto an der Stellwand
        for i in 0..4 {
            let h = hash(i, k as i32, 15);
            let c = [vec3(0.98, 0.88, 0.35), vec3(0.98, 0.60, 0.66), vec3(0.95, 0.95, 0.92), vec3(0.50, 0.78, 0.90)][(h % 4) as usize];
            m.cuboid(p(0.45 + 0.22 * i as f32, 1.10 + 0.12 * unit(h >> 6), 0.036), vec3(0.055, 0.055, 0.003), c);
        }
        m.cuboid(p(-0.80, 1.12, 0.036), vec3(0.15, 0.10, 0.004), vec3(0.96, 0.96, 0.94));
        m.cuboid(p(-0.80, 1.145, 0.041), vec3(0.135, 0.060, 0.003), vec3(0.45, 0.76, 0.94));
        m.cuboid(p(-0.80, 1.060, 0.041), vec3(0.135, 0.028, 0.003), vec3(0.94, 0.84, 0.56));
    }
    // Fahrstuhl
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(-x + 0.02, 1.08, s * 0.33), vec3(0.03, 1.07, 0.32), steel);
        m.cuboid(vec3(-x + 0.04, 1.14, s * 0.72), vec3(0.05, 1.14, 0.07), trim);
    }
    m.cuboid(vec3(-x + 0.04, 2.22, 0.0), vec3(0.05, 0.07, 0.79), trim);
    m.cuboid(vec3(-x + 0.03, 2.42, 0.0), vec3(0.03, 0.11, 0.20), dark);
    m.cuboid(vec3(-x + 0.02, 1.15, 1.0), vec3(0.02, 0.09, 0.05), steel);
    // Kopierer, Wasserspender
    let c = STUFF[0].0;
    m.cuboid(up3(c, 0.48), vec3(0.42, 0.48, 0.42), vec3(0.82, 0.82, 0.80));
    m.cuboid(up3(c, 1.00), vec3(0.40, 0.045, 0.40), vec3(0.30, 0.31, 0.34));
    m.cuboid(up3(c - vec2(0.44, 0.0), 0.70), vec3(0.10, 0.012, 0.22), vec3(0.95, 0.95, 0.93));
    let c = STUFF[1].0;
    m.cuboid(up3(c, 0.50), vec3(0.17, 0.50, 0.17), vec3(0.92, 0.93, 0.94));
    m.rod(up3(c, 1.0), up3(c, 1.38), 0.15, 0.15, 12, vec3(0.50, 0.76, 0.92), 0.0);
    m.cuboid(up3(c - vec2(0.18, 0.0), 0.80), vec3(0.02, 0.03, 0.05), vec3(0.3, 0.5, 0.9));
    for (k, (c, _)) in STUFF[2..].iter().enumerate() {
        // Büropflanze
        m.rod(up3(*c, 0.0), up3(*c, 0.36), 0.18, 0.24, 10, vec3(0.88, 0.88, 0.86), 0.0);
        for i in 0..11 {
            let d = Vec2::from_angle(i as f32 * 2.4) * (0.10 + 0.022 * i as f32);
            m.rod(up3(*c, 0.34), up3(*c + d, 1.42 - 0.055 * i as f32), 0.018, 0.012, 5, vec3(0.28, 0.44, 0.20), 0.2);
            m.blob(up3(*c + d * 1.15, 1.42 - 0.055 * i as f32), vec3(0.13, 0.05, 0.13), 0.1, 1, false, vec3(0.20, 0.50, 0.24), 0.3, i + k as i32);
        }
    }
    // Uhr am Ende des Mittelgangs, sie steht kurz vor Feierabend
    let at = vec3(x - 0.02, 2.35, 0.0);
    m.rod(at, at - Vec3::X * 0.03, 0.27, 0.27, 20, dark, 0.0);
    m.rod(at, at - Vec3::X * 0.04, 0.24, 0.24, 20, vec3(0.97, 0.97, 0.95), 0.0);
    m.block(at + vec3(-0.05, 0.085, 0.0), Vec3::X * 0.004, Vec3::Y * 0.09, Vec3::Z * 0.008, dark);
    m.block(at + vec3(-0.05, -0.045, -0.028), Vec3::X * 0.004, vec3(0.0, -0.055, -0.036), vec3(0.0, 0.007, -0.010), dark);
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (skin, dark, paper) = (vec3(0.93, 0.72, 0.58), vec3(0.14, 0.14, 0.17), vec3(0.96, 0.96, 0.93));
    let (white, blue, coal) = (vec3(0.94, 0.95, 0.97), vec3(0.50, 0.68, 0.90), vec3(0.30, 0.22, 0.38));
    const LIMB: f32 = 0.36;
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 2, false, c, 0.1, 3);
    let binder = |m: &mut Model, at: Vec3, c: Vec3| {
        m.cuboid(at, vec3(0.155, 0.040, 0.135), c);
        m.cuboid(at + vec3(0.006, 0.0, 0.006), vec3(0.155, 0.030, 0.135), paper);
        m.cuboid(at - vec3(0.157, 0.0, 0.0), vec3(0.003, 0.024, 0.070), paper);
    };
    let colors = [vec3(0.20, 0.38, 0.72), vec3(0.76, 0.20, 0.20), vec3(0.22, 0.54, 0.34)];
    match i {
        Item::ShirtWhite | Item::ShirtBlue | Item::Blazer => {
            let (c, tie) = match i { Item::ShirtWhite => (white, vec3(0.74, 0.16, 0.18)), Item::ShirtBlue => (blue, vec3(0.16, 0.22, 0.46)), _ => (coal, white) };
            let trousers = vec3(0.22, 0.24, 0.32);
            ball(&mut m, vec3(0.0, 0.82, 0.0), vec3(0.185, 0.12, 0.140), trousers);
            let ribs = [(0.86, 0.175, 0.135), (0.98, 0.180, 0.145), (1.12, 0.195, 0.145), (1.26, 0.225, 0.130), (1.34, 0.170, 0.105), (1.39, 0.075, 0.070)].map(|(y, x, z)| (vec3(0.0, y, 0.0), x, z, z));
            m.loft(&ribs, 3, 16, &|_| c, 0.1);
            m.rod(vec3(0.0, 0.865, 0.0), vec3(0.0, 0.900, 0.0), 0.172, 0.172, 14, dark, 0.0);
            m.rod(vec3(0.0, 1.34, 0.0), vec3(0.0, 1.43, 0.01), 0.060, 0.056, 9, skin, 0.0);
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.195 * s, 1.275, 0.0), vec3(0.075, 0.075, 0.080), c);
                m.block(vec3(0.040 * s, 1.365, 0.080), vec3(0.036, -0.020 * s, 0.0), vec3(0.008 * s, 0.022, -0.010), Vec3::Z * 0.008, if i == Item::Blazer { coal * 0.8 } else { white });
            }
            if i == Item::Blazer {
                m.block(vec3(0.0, 1.24, 0.128), Vec3::X * 0.045, Vec3::Y * 0.11, Vec3::Z * 0.010, white);
            } else {
                m.block(vec3(0.0, 1.335, 0.105), Vec3::X * 0.022, Vec3::Y * 0.018, Vec3::Z * 0.012, tie);
                m.block(vec3(0.0, 1.16, 0.148), Vec3::X * 0.030, Vec3::Y * 0.160, vec3(0.0, 0.0, 0.008), tie);
            }
            // Ausweis am Band
            m.cuboid(vec3(-0.10, 1.08, 0.148), vec3(0.032, 0.042, 0.005), vec3(0.95, 0.85, 0.40));
        }
        Item::SleeveWhite | Item::SleeveBlue | Item::SleeveDark => {
            let c = match i { Item::SleeveWhite => white, Item::SleeveBlue => blue, _ => coal };
            m.rod(Vec3::ZERO, Vec3::Y * LIMB, 0.060, 0.052, 9, c * 0.97, 0.1);
            ball(&mut m, Vec3::ZERO, Vec3::splat(0.060), c * 0.97);
        }
        Item::Trouser => {
            m.rod(Vec3::ZERO, Vec3::Y * LIMB, 0.082, 0.068, 9, vec3(0.22, 0.24, 0.32), 0.1);
            ball(&mut m, Vec3::ZERO, Vec3::splat(0.080), vec3(0.22, 0.24, 0.32));
        }
        Item::Shoe => {
            ball(&mut m, vec3(0.0, -0.020, 0.055), vec3(0.055, 0.045, 0.130), vec3(0.16, 0.10, 0.08));
            m.cuboid(vec3(0.0, -0.060, 0.055), vec3(0.050, 0.014, 0.120), dark * 0.7);
        }
        Item::Palm => {
            ball(&mut m, vec3(0.0, 0.030, 0.0), vec3(0.046, 0.058, 0.036), skin);
            ball(&mut m, vec3(0.040, 0.035, 0.010), vec3(0.016, 0.032, 0.016), skin);
        }
        Item::HeadBald | Item::HeadParted | Item::HeadGrey | Item::HeadBun => {
            // Ursprung am Hals, Gesicht nach +Z
            let hair = match i { Item::HeadParted => vec3(0.34, 0.20, 0.11), Item::HeadGrey => vec3(0.66, 0.66, 0.68), Item::HeadBun => vec3(0.52, 0.24, 0.12), _ => vec3(0.30, 0.22, 0.16) };
            m.blob(vec3(0.0, 0.155, 0.0), vec3(0.118, 0.145, 0.128), 0.0, 3, false, skin, 0.1, 1);
            ball(&mut m, vec3(0.0, 0.070, 0.035), vec3(0.082, 0.060, 0.085), skin);
            ball(&mut m, vec3(0.0, 0.135, 0.135), vec3(0.022, 0.030, 0.028), skin * 0.95);
            m.cuboid(vec3(0.0, 0.066, 0.113), vec3(0.034, 0.006, 0.006), vec3(0.55, 0.24, 0.22));
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.118 * s, 0.140, -0.005), vec3(0.020, 0.036, 0.026), skin * 0.94);
                ball(&mut m, vec3(0.044 * s, 0.172, 0.108), vec3(0.021, 0.018, 0.014), vec3(0.98, 0.98, 0.97));
                ball(&mut m, vec3(0.043 * s, 0.171, 0.119), vec3(0.009, 0.011, 0.007), dark * 0.6);
                m.block(vec3(0.046 * s, 0.204, 0.114), vec3(0.028, 0.004 * s, 0.0), Vec3::Y * 0.006, Vec3::Z * 0.008, hair * 0.8);
                if matches!(i, Item::HeadBald | Item::HeadBun) {
                    // Brille
                    for (x, y, w, h) in [(0.0, 0.026, 0.034, 0.004), (0.0, -0.026, 0.034, 0.004), (0.032, 0.0, 0.004, 0.026), (-0.032, 0.0, 0.004, 0.026)] {
                        m.cuboid(vec3(0.046 * s + x, 0.172 + y, 0.134), vec3(w, h, 0.004), dark);
                    }
                    m.cuboid(vec3(0.096 * s, 0.176, 0.070), vec3(0.004, 0.004, 0.064), dark);
                }
            }
            match i {
                Item::HeadBald => for s in [-1.0, 1.0] {
                    ball(&mut m, vec3(0.092 * s, 0.150, -0.055), vec3(0.036, 0.060, 0.066), hair);
                    ball(&mut m, vec3(0.045 * s, 0.140, -0.100), vec3(0.060, 0.060, 0.038), hair);
                },
                Item::HeadBun => {
                    ball(&mut m, vec3(0.0, 0.215, -0.030), vec3(0.130, 0.105, 0.125), hair);
                    ball(&mut m, vec3(0.0, 0.130, -0.065), vec3(0.122, 0.115, 0.085), hair);
                    ball(&mut m, vec3(0.0, 0.315, -0.065), vec3(0.062, 0.058, 0.062), hair * 1.08);
                }
                _ => {
                    ball(&mut m, vec3(0.0, 0.225, -0.028), vec3(0.128, 0.092, 0.122), hair);
                    ball(&mut m, vec3(0.0, 0.150, -0.070), vec3(0.116, 0.095, 0.070), hair);
                    ball(&mut m, vec3(0.045, 0.268, 0.050), vec3(0.082, 0.034, 0.060), hair * 1.06);
                }
            }
            if i == Item::HeadGrey {
                for s in [-1.0, 1.0] {
                    m.blob(vec3(0.030 * s, 0.092, 0.122), vec3(0.036, 0.016, 0.018), 0.1, 1, false, hair, 0.3, 2);
                }
            }
        }
        Item::SwivelChair => {
            // Sitz in 0.44 m Höhe, Blick nach +Z
            let c = vec3(0.24, 0.26, 0.32);
            m.cuboid(vec3(0.0, 0.43, 0.0), vec3(0.23, 0.035, 0.22), c);
            m.cuboid(vec3(0.0, 0.78, -0.235), vec3(0.20, 0.22, 0.025), c * 1.1);
            m.cuboid(vec3(0.0, 0.50, -0.245), vec3(0.03, 0.10, 0.015), dark);
            m.rod(vec3(0.0, 0.10, 0.0), vec3(0.0, 0.42, 0.0), 0.030, 0.026, 8, vec3(0.5, 0.5, 0.54), 0.0);
            for k in 0..5 {
                let d = Vec2::from_angle(k as f32 * TAU / 5.0) * 0.25;
                m.rod(vec3(0.0, 0.11, 0.0), up3(d, 0.07), 0.024, 0.016, 5, dark, 0.0);
                ball(&mut m, up3(d, 0.035), Vec3::splat(0.033), dark * 0.7);
            }
        }
        Item::Form => {
            m.cuboid(Vec3::ZERO, vec3(0.105, 0.002, 0.148), paper);
            m.cuboid(vec3(0.0, 0.003, -0.11), vec3(0.075, 0.001, 0.012), vec3(0.30, 0.40, 0.66));
            for k in 0..5 {
                m.cuboid(vec3(-0.01, 0.003, -0.06 + 0.036 * k as f32), vec3(0.068, 0.001, 0.005), vec3(0.62, 0.64, 0.68));
            }
        }
        Item::Forms => {
            for k in 0..7 {
                let s = 0.006 * ((k * 5) % 3) as f32;
                m.cuboid(vec3(s, 0.008 + 0.016 * k as f32, -s), vec3(0.105, 0.0075, 0.148), paper * (0.93 + 0.01 * k as f32));
            }
            m.cuboid(vec3(0.0, 0.114, -0.11), vec3(0.075, 0.001, 0.012), vec3(0.30, 0.40, 0.66));
            for k in 0..5 {
                m.cuboid(vec3(-0.01, 0.114, -0.06 + 0.036 * k as f32), vec3(0.068, 0.001, 0.005), vec3(0.62, 0.64, 0.68));
            }
        }
        Item::BinderBlue => binder(&mut m, Vec3::ZERO, colors[0]),
        Item::BinderRed => binder(&mut m, Vec3::ZERO, colors[1]),
        Item::BinderGreen => binder(&mut m, Vec3::ZERO, colors[2]),
        Item::BinderPile => {
            for k in 0..9 {
                let lean = vec3(0.022 * (k as f32 * 1.9).sin() - 0.004 * k as f32, 0.05 + 0.10 * k as f32 * 0.84, 0.022 * (k as f32 * 2.7).cos());
                binder(&mut m, lean, colors[k % 3]);
            }
        }
        Item::Cable => m.rod(Vec3::ZERO, Vec3::Y * LIMB, 0.011, 0.011, 5, dark, 0.0),
        Item::MainsPlug => {
            m.cuboid(vec3(0.030, 0.0, 0.0), vec3(0.028, 0.026, 0.026), dark * 1.4);
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.0, 0.0, 0.012 * s), vec3(-0.030, 0.0, 0.012 * s), 0.005, 0.005, 5, vec3(0.80, 0.78, 0.60), 0.0);
            }
        }
        Item::Keyboard => {
            m.cuboid(vec3(0.0, 0.010, 0.0), vec3(0.20, 0.010, 0.065), vec3(0.28, 0.29, 0.32));
            for (i, j) in (0..9).flat_map(|i| (0..3).map(move |j| (i, j))) {
                m.cuboid(vec3(-0.172 + 0.043 * i as f32, 0.023, -0.038 + 0.038 * j as f32), vec3(0.017, 0.005, 0.014), vec3(0.86, 0.87, 0.86));
            }
        }
        // Schreibtischkram, ordentlich oder verwüstet: Tasse, Stiftebecher, Foto, Kaktus
        _ => {
            let neat = i == Item::DeskNeat;
            let pens = [vec3(0.20, 0.36, 0.80), vec3(0.82, 0.20, 0.20), vec3(0.20, 0.60, 0.32), vec3(0.95, 0.75, 0.20)];
            let (mug, tin, pot) = (vec3(0.94, 0.94, 0.90), vec3(0.34, 0.36, 0.42), vec3(0.78, 0.42, 0.26));
            if neat {
                m.rod(vec3(0.18, 0.0, 0.10), vec3(0.18, 0.10, 0.10), 0.042, 0.044, 10, mug, 0.0);
                m.rod(vec3(0.18, 0.096, 0.10), vec3(0.18, 0.102, 0.10), 0.036, 0.036, 10, vec3(0.26, 0.15, 0.09), 0.0);
                m.rod(vec3(-0.06, 0.0, -0.06), vec3(-0.06, 0.11, -0.06), 0.040, 0.044, 9, tin, 0.0);
                for (k, c) in pens.into_iter().enumerate() {
                    let d = Vec2::from_angle(k as f32 * 1.6) * 0.026;
                    m.rod(vec3(-0.06 + d.x, 0.02, -0.06 + d.y), vec3(-0.06 + d.x * 1.9, 0.19, -0.06 + d.y * 1.9), 0.008, 0.008, 5, c, 0.0);
                }
                m.rod(vec3(-0.30, 0.0, -0.10), vec3(-0.30, 0.08, -0.10), 0.040, 0.055, 9, pot, 0.0);
                ball(&mut m, vec3(-0.30, 0.13, -0.10), vec3(0.045, 0.070, 0.045), vec3(0.30, 0.58, 0.30));
                m.block(vec3(-0.25, 0.085, 0.12), Vec3::X * 0.075, vec3(0.0, 0.08, -0.025), vec3(0.0, 0.002, 0.008), vec3(0.50, 0.34, 0.20));
                m.block(vec3(-0.25, 0.087, 0.130), Vec3::X * 0.060, vec3(0.0, 0.064, -0.020), vec3(0.0, 0.001, 0.003), vec3(0.62, 0.84, 0.94));
            } else {
                // Kaffee läuft über den Tisch
                m.blob(vec3(0.16, 0.0, 0.08), vec3(0.20, 0.006, 0.13), 0.35, 2, false, vec3(0.32, 0.19, 0.11), 0.0, 5);
                m.rod(vec3(0.10, 0.044, 0.02), vec3(0.19, 0.044, 0.06), 0.042, 0.044, 10, mug, 0.0);
                m.rod(vec3(-0.12, 0.042, -0.08), vec3(-0.02, 0.042, -0.05), 0.040, 0.044, 9, tin, 0.0);
                for k in 0..8 {
                    let (a, r) = (Vec2::from_angle(k as f32 * 2.3), 0.10 + 0.04 * k as f32);
                    let (c, d) = (vec2(0.05, -0.02) + a * vec2(r, r * 0.6), Vec2::from_angle(k as f32 * 1.7) * 0.085);
                    m.rod(up3(c - d, 0.012), up3(c + d, 0.012), 0.008, 0.008, 5, pens[k % 4], 0.0);
                }
                m.rod(vec3(-0.34, 0.055, -0.06), vec3(-0.27, 0.050, -0.10), 0.040, 0.055, 9, pot, 0.0);
                ball(&mut m, vec3(-0.21, 0.05, -0.13), vec3(0.070, 0.045, 0.045), vec3(0.30, 0.58, 0.30));
                m.blob(vec3(-0.30, 0.004, 0.0), vec3(0.11, 0.014, 0.08), 0.4, 2, false, vec3(0.28, 0.18, 0.12), 0.5, 6);
                m.cuboid(vec3(-0.22, 0.010, 0.17), vec3(0.075, 0.008, 0.08), vec3(0.50, 0.34, 0.20));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::player::Input;

    fn enter(seed: u32, eggs: u32) -> Game {
        let mut g = Game::new(seed);
        g.sports.eggs = eggs;
        g.enter_office();
        go(&mut g, 3, Pad::default());
        g
    }

    fn go(g: &mut Game, n: i32, pad: Pad) {
        (0..n).for_each(|_| g.step(&pad));
    }

    fn hall(g: &Game) -> &Office {
        g.office.as_ref().expect("im Büro")
    }

    /// Stellt die Figur vor einen Streich in Kabine `k`.
    fn face(g: &mut Game, k: usize, t: Prank) {
        let at = vec2(t.at().x, t.at().z);
        let q = match t { Prank::Papers => vec2(0.85, 1.08), Prank::Desk => vec2(-0.75, 1.08), Prank::Folders => vec2(0.72, 1.60), Prank::Plug => vec2(-0.95, 1.50) };
        (g.player.pos, g.player.vel) = (PIT + up3(spot(k, q), 0.0), Vec3::ZERO);
        g.player.face = (spot(k, at) - spot(k, q)).normalize();
        go(g, 2, Pad::default());
    }

    /// In jeder Welt liegt der Deckel irgendwo, führt hinab und mit dem Fahrstuhl wieder hinauf.
    #[test]
    fn a_hatch_leads_to_the_office() {
        for seed in 0..10 {
            let mut g = Game::new(seed);
            let h = g.things.hatch.unwrap_or_else(|| panic!("Welt {seed}: kein Deckel"));
            println!("Welt {seed}: Gullydeckel {:.0} m vom Start", flat(h).length());
            g.player.pos = h + vec3(0.6, 0.3, 0.0);
            g.stream(usize::MAX);
            (0..30).for_each(|_| g.step_world(&Input::default()));
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Office)), "Welt {seed}");
            go(&mut g, 4, Pad { act: true, ..Default::default() });
            assert!(g.office.is_some() && g.home && hall(&g).lift, "Welt {seed}");
            go(&mut g, 2, Pad::default());
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            assert!(g.office.is_none() && !g.home);
            go(&mut g, 20, Pad::default());
            assert!(g.player.pos.distance(h) < 2.5 && g.player.state == State::Ground, "Welt {seed}: {} statt {h}", g.player.pos);
        }
    }

    /// Jeder Streich in jeder Kabine geht, scheucht den Richtigen auf, und ein Ei schickt ihn heim.
    #[test]
    fn eggs_send_them_back_to_work() {
        let mut g = enter(1, 99);
        for k in 0..CUBES {
            let t = ALL[k % 4];
            for (i, t) in ALL.into_iter().enumerate() {
                face(&mut g, k, t);
                assert_eq!(hall(&g).now, Some((k, t)), "Kabine {k}");
                let _ = i;
            }
            face(&mut g, k, t);
            let had = g.sports.points;
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 70, Pad::default());
            assert!(g.sports.points == had + 5 && hall(&g).workers[k].phase == Phase::Shock, "Kabine {k}, {t:?}");
            // Hinaus auf den Gang und ein Stück weg, er kommt hinterher
            let out = spot(k, vec2(0.9, 3.1));
            g.player.pos = PIT + up3(out, 0.0);
            go(&mut g, 200, Pad::default());
            assert_eq!(hall(&g).workers[k].phase, Phase::Chase);
            for _ in 0..600 {
                if hall(&g).near.is_some() { break }
                go(&mut g, 1, Pad::default());
            }
            assert_eq!(hall(&g).offer(), "DEM ERWACHSENEN EIN EI GEBEN", "Kabine {k}");
            let eggs = g.sports.eggs;
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            assert_eq!((g.sports.eggs, hall(&g).workers[k].phase), (eggs - 1, Phase::Joy));
            // Der Figur aus dem Weg gehen
            g.player.pos = PIT + up3(vec2(7.3, 2.0), 0.0);
            go(&mut g, 120 * 12, Pad::default());
            let w = &hall(&g).workers[k];
            assert!(w.phase == Phase::Work && w.pos.distance(spot(k, SEAT)) < 0.05, "Kabine {k}: {:?} bei {}", w.phase, w.pos);
        }
    }

    /// Verfolger finden durch die Gänge, laufen nie durch Wände, und wer stehen bleibt, fliegt raus.
    #[test]
    fn chasers_find_the_way_and_throw_out() {
        for (k, to) in [(0, vec2(7.0, 7.0)), (5, vec2(-7.0, -7.0)), (10, vec2(7.0, -7.0)), (15, vec2(-7.4, 0.0)), (6, vec2(-4.5, 6.8))] {
            let mut g = enter(2, 0);
            face(&mut g, k, Prank::Folders);
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 70, Pad::default());
            g.player.pos = PIT + up3(to, 0.0);
            let mut out = false;
            for i in 0..120 * 14 {
                go(&mut g, 1, Pad::default());
                let Some(q) = &g.office else { out = true; break };
                let w = &q.workers[k];
                if w.phase == Phase::Chase {
                    assert!(panels().iter().all(|(m, h)| { let d = (w.pos - *m).abs() - *h; d.x > 0.1 || d.y > 0.1 }), "Kabine {k}, Schritt {i}: in der Wand bei {}", w.pos);
                }
            }
            assert!(out, "Kabine {k}: nicht erwischt");
            assert!(!g.home && g.things.hatch.unwrap().distance(g.player.pos) < 2.5);
        }
    }

    /// Wer rennt, entkommt; die Kamera bleibt im Saal.
    #[test]
    fn running_keeps_you_ahead() {
        let mut g = enter(3, 0);
        face(&mut g, 4, Prank::Papers);
        go(&mut g, 2, Pad { act: true, ..Default::default() });
        go(&mut g, 70, Pad::default());
        // Aus der Kabine hinaus und rund um die Reihen
        let path = [vec2(-4.0, -0.6), vec2(7.2, -0.3), vec2(7.2, 6.9), vec2(-7.2, 6.9), vec2(-7.2, 0.3), vec2(7.2, 0.3)];
        for to in path {
            for _ in 0..900 {
                let d = to - flat(g.player.pos - PIT);
                if d.length() < 0.3 { break }
                let d = d.normalize();
                let mv = vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward()));
                go(&mut g, 1, Pad { mv, run: true, ..Default::default() });
                assert!(g.office.is_some(), "erwischt auf dem Weg nach {to}");
                let e = g.cam.eye - PIT;
                assert!(e.x.abs() < HALL.x && e.z.abs() < HALL.z && e.y > 0.1 && e.y < HALL.y);
            }
            assert!(flat(g.player.pos - PIT).distance(to) < 0.5, "kommt nicht nach {to}: {}", g.player.pos - PIT);
        }
    }
}
