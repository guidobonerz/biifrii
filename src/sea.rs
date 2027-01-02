//! Salz- und Süßwasser: Jeder See hat seine eigene Kennung, danach richtet sich, was darin lebt und wächst.

use crate::abyss::{Basin, Octo};
use crate::fauna::{Home, Pose, Sort, Swimmer, octopus};
use crate::game::{DT, Game};
use crate::models::{Item, Model};
use crate::spine::Wavy;
use crate::things::flat;
use crate::world::{PropKind, WATER, World, hash, unit};
use macroquad::math::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

/// Kantenlänge eines Felds beim Abtasten der Seen
const CELL: f32 = 4.0;
/// So viele Felder Ufer gehören noch zum See.
const SHORE: i32 = 3;
/// Kleinere Gewässer sind immer süß.
const SEA: usize = 90;
const MOST: usize = 6000;

struct Lake {
    salt: bool,
    /// Steht fest, weil etwas darin liegt, das dazu passen muss
    fixed: bool,
}

/// Bisher erkundete Seen
#[derive(Default)]
pub struct Waters {
    lakes: Vec<Lake>,
    cells: HashMap<IVec2, usize>,
    wet: HashMap<IVec2, bool>,
    /// Welcher See liegt einem Feld am nächsten?
    near: HashMap<IVec2, Option<usize>>,
}

impl Waters {
    fn wet(&mut self, w: &World, c: IVec2) -> bool {
        *self.wet.entry(c).or_insert_with(|| w.natural(c.x * CELL as i32, c.y * CELL as i32).h < -0.3)
    }

    /// See in diesem Feld; unbekannte werden ganz abgelaufen.
    fn lake(&mut self, w: &World, c: IVec2) -> Option<usize> {
        if let Some(k) = self.cells.get(&c) {
            return Some(*k);
        }
        if !self.wet(w, c) {
            return None;
        }
        let (mut seen, mut todo) = (HashSet::from([c]), vec![c]);
        while let Some(c) = todo.pop().filter(|_| seen.len() < MOST) {
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)].map(IVec2::from) {
                if !seen.contains(&(c + d)) && self.wet(w, c + d) {
                    seen.insert(c + d);
                    todo.push(c + d);
                }
            }
        }
        // Das Los hängt am kleinsten Feld, nicht daran, von wo aus jemand fragt
        let first = seen.iter().min_by_key(|c| (c.x, c.y))?;
        let salt = seen.len() >= SEA && unit(hash(first.x, first.y, w.seed ^ 0x5EA)) < 0.5;
        let k = self.lakes.len();
        self.lakes.push(Lake { salt, fixed: false });
        self.cells.extend(seen.into_iter().map(|c| (c, k)));
        Some(k)
    }

    fn near(&mut self, w: &World, p: Vec2) -> Option<usize> {
        let c = (p / CELL).round().as_ivec2();
        if let Some(k) = self.near.get(&c) {
            return *k;
        }
        let mut ring: Vec<IVec2> = (-SHORE..=SHORE).flat_map(|i| (-SHORE..=SHORE).map(move |j| ivec2(i, j))).collect();
        ring.sort_by_key(|d| (d.length_squared(), d.x, d.y));
        let k = ring.into_iter().find_map(|d| self.lake(w, c + d));
        self.near.insert(c, k);
        k
    }
}

impl World {
    /// Nummer des Sees bei `p`, auch vom Ufer aus.
    pub fn lake(&self, p: Vec2) -> Option<usize> {
        self.waters.borrow_mut().near(self, p)
    }

    /// Legt fest, ob der See bei `p` salzig ist. Wer zuerst kommt, bestimmt.
    pub fn pin(&self, p: Vec2, salt: bool) -> bool {
        let Some(k) = self.lake(p) else { return false };
        let l = &mut self.waters.borrow_mut().lakes[k];
        if !l.fixed {
            *l = Lake { salt, fixed: true };
        }
        l.salt == salt
    }

    /// Darf der See bei `p` noch salzig oder süß werden?
    pub fn may(&self, p: Vec2, salt: bool) -> bool {
        self.lake(p).is_some_and(|k| { let l = &self.waters.borrow().lakes[k]; !l.fixed || l.salt == salt })
    }

    /// Salzwasser oder der Strand daran. Bäche, Becken und der Waldsee sind süß.
    pub fn salty(&self, p: Vec2) -> bool {
        if self.wooded(p) || crate::tarn::middle(&self.places().falls).distance(p) < crate::tarn::BLEND + 2.0 || self.surf.is_some_and(|s| flat(s.pos).distance(p) < crate::surf::EVEN + 2.0) || self.river.as_ref().is_some_and(|r| r.off(p) < 6.0) {
            return false;
        }
        self.canal.as_ref().is_some_and(|c| c.away(p) < 7.0) || self.lake(p).is_some_and(|k| self.waters.borrow().lakes[k].salt)
    }
}

// ---------- Gewächse ----------

/// Was am Grund eines Meeres bei dieser Tiefe wächst; `p` ist eine Zufallszahl.
pub fn growth(w: &World, at: Vec2, deep: f32, p: f32) -> Option<PropKind> {
    let reef = w.n(at.x as i32, at.y as i32, 15.0, 41) > -0.02;
    match deep {
        d if d > 9.0 || d < 0.9 => None,
        d if d > 1.3 && reef && p < 0.34 => Some(PropKind::Coral),
        d if d > 1.3 && reef && p < 0.56 => Some(PropKind::Anemone),
        _ if p > 0.84 => Some(PropKind::Shells),
        d if d > 2.7 && p > 0.66 => Some(PropKind::Kelp),
        d if d > 1.2 && p > 0.60 => Some(PropKind::Weed),
        _ => None,
    }
}

const PINK: Vec3 = vec3(0.98, 0.50, 0.58);
const SAND: Vec3 = vec3(0.96, 0.88, 0.74);

pub fn model(kind: PropKind, v: i32, fine: u32) -> Model {
    let mut m = Model::default();
    let rnd = |k: i32, s: u32| unit(hash(k, v, s));
    match kind {
        PropKind::Shells => {
            shells(&mut m, v);
            m.v.iter_mut().for_each(|q| q.pos *= 1.45);
        }
        PropKind::Anemone => {
            let (tube, arm, tip) = [(vec3(0.60, 0.28, 0.44), vec3(0.95, 0.52, 0.72), vec3(1.0, 0.86, 0.92)), (vec3(0.72, 0.40, 0.20), vec3(0.98, 0.72, 0.30), vec3(1.0, 0.95, 0.66)), (vec3(0.30, 0.34, 0.60), vec3(0.50, 0.82, 0.78), vec3(0.88, 1.0, 0.80))][v as usize % 3];
            for (k, (at, s)) in [(vec2(0.0, 0.0), 1.0), (vec2(0.52, 0.22), 0.62), (vec2(-0.30, 0.48), 0.72)].into_iter().enumerate() {
                let foot = vec3(at.x, -0.06, at.y);
                let top = foot + Vec3::Y * 0.34 * s;
                m.rod(foot, top, 0.24 * s, 0.20 * s, 9, tube, 0.2);
                m.disc(top, Vec3::Y, 0.20 * s, 9, arm * 0.7, 0.1);
                let n = if fine > 1 { 20 } else { 9 };
                for i in 0..n {
                    // Arme in zwei Kränzen, außen flacher
                    let inner = i % 3 == 0;
                    let a = i as f32 / n as f32 * TAU + k as f32;
                    let d = vec3(a.cos(), 0.0, a.sin());
                    let root = top + d * if inner { 0.08 } else { 0.17 } * s;
                    let way = (d * if inner { 0.35 } else { 0.95 } + Vec3::Y).normalize();
                    let l = (0.30 + 0.10 * rnd(i, 51 + k as u32)) * s;
                    m.rod(root, root + way * l, 0.030 * s, 0.022 * s, 4, arm, 0.0);
                    m.blob(root + way * l, Vec3::splat(0.036 * s), 0.0, 0, false, tip, 0.0, i);
                }
            }
            sway(&mut m, 0.30);
        }
        _ => match v {
            // Geweihkoralle
            0 => {
                let c = vec3(0.98, 0.42, 0.30);
                for k in 0..7 {
                    let a = k as f32 * 2.4;
                    let way = vec3(a.cos() * 0.55, 1.0, a.sin() * 0.55).normalize();
                    let foot = vec3(a.cos(), -0.6, a.sin()) * 0.10;
                    let l = 0.50 + 0.28 * rnd(k, 52);
                    let knee = foot + way * l;
                    m.rod(foot, knee, 0.060, 0.045, 6, c * 0.85, 0.3);
                    for i in 0..3 {
                        let b = a + i as f32 * 2.1;
                        let twig = (way + vec3(b.cos(), 0.2, b.sin()) * 0.6).normalize();
                        let (from, to) = (foot + way * l * (0.55 + 0.2 * i as f32), 0.20 + 0.10 * rnd(k * 3 + i, 53));
                        m.rod(from, from + twig * to, 0.040, 0.026, 5, c, 0.3);
                        m.blob(from + twig * to, Vec3::splat(0.034), 0.0, 0, false, vec3(1.0, 0.86, 0.74), 0.1, i);
                    }
                }
            }
            // Hirnkoralle mit Röhrenschwämmen
            1 => {
                m.blob(vec3(0.0, 0.14, 0.0), vec3(0.46, 0.38, 0.42), 0.07, 2, false, vec3(0.90, 0.78, 0.34), 0.9, 54);
                m.blob(vec3(0.50, 0.04, 0.26), vec3(0.24, 0.20, 0.24), 0.07, 1, false, vec3(0.52, 0.76, 0.46), 0.9, 55);
                for k in 0..5 {
                    let a = k as f32 * 1.3 + 2.2;
                    let foot = vec3(a.cos() * 0.52, -0.05, a.sin() * 0.46);
                    let top = foot + vec3(a.cos() * 0.08, 0.34 + 0.30 * rnd(k, 56), a.sin() * 0.08);
                    m.rod(foot, top, 0.060, 0.085, 7, vec3(0.62, 0.42, 0.84), 0.3);
                    m.disc(top + Vec3::Y * 0.002, Vec3::Y, 0.060, 7, vec3(0.24, 0.13, 0.36), 0.0);
                }
            }
            // Fächerkoralle: ein flaches Netz aus Zweigen
            _ => {
                let c = vec3(0.74, 0.34, 0.80);
                m.blob(vec3(0.0, 0.0, 0.0), vec3(0.24, 0.14, 0.22), 0.14, 1, true, vec3(0.50, 0.48, 0.50), 0.4, 57);
                let n = 9;
                for k in 0..n {
                    let a = (k as f32 / (n - 1) as f32 - 0.5) * 2.0;
                    let at = |t: f32| vec3(a.sin() * t * 0.85, 0.05 + a.cos() * t, 0.10 * (t * 3.0 + a).sin());
                    let l = 0.86 + 0.12 * rnd(k, 58);
                    (0..3).for_each(|s| { let (p, q) = (s as f32 / 3.0 * l, (s + 1) as f32 / 3.0 * l); m.rod(at(p), at(q), 0.034 - 0.008 * s as f32, 0.026 - 0.008 * s as f32, 4, c, 0.2) });
                    if k + 1 < n {
                        let b = ((k + 1) as f32 / (n - 1) as f32 - 0.5) * 2.0;
                        let next = |t: f32| vec3(b.sin() * t * 0.85, 0.05 + b.cos() * t, 0.10 * (t * 3.0 + b).sin());
                        [0.38, 0.58, 0.78].iter().for_each(|t| m.rod(at(*t), next(*t + 0.06), 0.014, 0.014, 3, c * 1.15, 0.1));
                    }
                }
                sway(&mut m, 0.05);
            }
        },
    }
    m
}

/// Jakobsmuschel: gewölbter, gerippter Fächer, Schloss im Ursprung, Rand nach +z
fn scallop(m: &mut Model, at: Vec3, turn: f32, s: f32, color: Vec3) {
    let (d, side) = (Vec2::from_angle(turn), Vec2::from_angle(turn).perp());
    let p = |x: f32, y: f32, z: f32| at + vec3(side.x * x + d.x * z, y, side.y * x + d.y * z) * s;
    let n = 12;
    let rib = |k: i32, r: f32| { let a = (k as f32 / n as f32 - 0.5) * 2.3; p(a.sin() * r, (1.0 - (r - 0.35).powi(2) * 2.2).max(0.05) * 0.34 + if k % 2 == 0 { 0.035 } else { 0.0 }, a.cos() * r) };
    for k in 0..n {
        for (i, (a, b)) in [(0.03f32, 0.42f32), (0.42, 0.78), (0.78, 1.0)].into_iter().enumerate() {
            let c = color * [0.86, 1.0, 1.08][i] * if k % 2 == 0 { 1.04 } else { 0.92 };
            let q = [rib(k, a), rib(k, b), rib(k + 1, b), rib(k + 1, a)];
            m.plate(q, at - Vec3::Y, c);
            m.plate([q[3], q[2], q[1], q[0]], at + Vec3::Y * 9.0, c * 0.7);
        }
    }
    for e in [-1.0, 1.0] {
        m.gem(p(0.16 * e, 0.06, 0.02), vec3(side.x, 0.0, side.y) * 0.14 * s, Vec3::Y * 0.05 * s, vec3(d.x, 0.0, d.y) * 0.09 * s, color * 0.9);
    }
}

/// Schneckenhaus: Windungen, die zur Spitze hin kleiner werden
fn conch(m: &mut Model, at: Vec3, turn: f32, s: f32, color: Vec3) {
    let d = vec3(turn.cos(), 0.0, turn.sin());
    let mut x = 0.0;
    for k in 0..6 {
        let r = 0.26 * 0.74f32.powi(k) * s;
        m.blob(at + d * x + Vec3::Y * r * 0.8, vec3(r, r, r), 0.03, 1, false, color * if k % 2 == 0 { 1.0 } else { 0.86 }, 0.2, 60 + k);
        x += r * 0.95;
    }
    m.rod(at + Vec3::Y * 0.16 * s - d * 0.06 * s, at + Vec3::Y * 0.08 * s - d * 0.42 * s, 0.17 * s, 0.03 * s, 8, color, 0.2);
    let side = d.cross(Vec3::Y);
    m.gem(at + side * 0.17 * s + Vec3::Y * 0.17 * s - d * 0.10 * s, d * 0.20 * s, Vec3::Y * 0.11 * s, side * 0.10 * s, PINK);
}

fn star(m: &mut Model, at: Vec3, turn: f32, s: f32, color: Vec3) {
    m.blob(at + Vec3::Y * 0.03 * s, vec3(0.13, 0.07, 0.13) * s, 0.0, 1, false, color, 0.5, 70);
    for k in 0..5 {
        let a = turn + k as f32 * TAU / 5.0;
        let d = vec3(a.cos(), 0.0, a.sin());
        m.rod(at + Vec3::Y * 0.03 * s, at + (d * 0.42 + Vec3::Y * 0.01) * s, 0.085 * s, 0.022 * s, 6, color, 0.5);
        (1..4).for_each(|i| m.blob(at + (d * 0.10 * i as f32 + Vec3::Y * (0.095 - 0.014 * i as f32)) * s, Vec3::splat(0.018 * s), 0.0, 0, false, vec3(1.0, 0.90, 0.72), 0.0, i));
    }
}

fn shells(m: &mut Model, v: i32) {
    match v {
        0 => {
            scallop(m, vec3(0.0, 0.0, 0.0), 0.6, 0.34, PINK);
            scallop(m, vec3(0.42, 0.0, -0.20), 2.6, 0.22, SAND);
            scallop(m, vec3(-0.34, 0.0, -0.30), 4.4, 0.17, vec3(0.80, 0.56, 0.72));
        }
        1 => {
            conch(m, vec3(0.0, 0.0, 0.0), 0.8, 0.72, vec3(0.95, 0.76, 0.52));
            scallop(m, vec3(0.46, 0.0, 0.34), 1.6, 0.20, vec3(0.94, 0.66, 0.42));
            conch(m, vec3(-0.42, 0.0, 0.10), 3.4, 0.34, SAND);
        }
        _ => {
            star(m, vec3(0.0, 0.01, 0.0), 0.3, 0.80, vec3(0.94, 0.42, 0.22));
            scallop(m, vec3(0.50, 0.0, -0.16), 5.2, 0.22, vec3(0.98, 0.92, 0.84));
            conch(m, vec3(-0.44, 0.0, -0.26), 2.0, 0.30, vec3(0.70, 0.50, 0.44));
        }
    }
}

/// Oberhalb von `from` wiegt es sich in der Strömung.
fn sway(m: &mut Model, from: f32) {
    m.v.iter_mut().filter(|q| q.pos.y > from).for_each(|q| q.rough = -0.11 * (q.pos.y - from + 0.05));
}

/// Meeresfische: die Form der Seefische in anderen Farben
pub fn fish(tang: bool) -> Model {
    let mut m = crate::models::item(Item::Perch);
    for q in &mut m.v {
        let (z, p) = (q.pos.z, q.pos);
        // Die Augen bleiben, wie sie sind
        if p.x.abs() > 0.027 && (0.12..0.18).contains(&z) && p.y > 0.0 && (q.color.max_element() > 0.99 || q.color.max_element() < 0.2) {
            continue;
        }
        q.color = if tang {
            if z < -0.17 { vec3(1.0, 0.86, 0.16) } else if p.y > 0.06 && z < 0.1 { vec3(0.08, 0.10, 0.34) } else { vec3(0.14, 0.36, 0.96) }
        } else if (0.075..0.125).contains(&z) || (-0.055..0.005).contains(&z) || (-0.19..-0.16).contains(&z) {
            vec3(1.0, 0.98, 0.95)
        } else {
            vec3(1.0, 0.46, 0.10)
        };
    }
    m
}

// ---------- Quallen und Kraken ----------

const JELLIES: usize = 7;
const FAR: f32 = 34.0;

/// Was im Meer rund um den Spieler treibt.
#[derive(Default)]
pub struct Drift {
    pub jellies: Vec<Swimmer>,
    pub octo: Option<(Octo, Basin)>,
    tick: i32,
}

/// Offenes Meer, im Umkreis von `r` mindestens `deep` tief und abseits der Tiefsee
fn open(w: &World, p: Vec2, r: f32, deep: f32) -> bool {
    let bed = |q: Vec2| { let (h, rim, _) = w.sample(q.x, q.y); h < WATER - deep && rim - h < 0.5 };
    w.deep.is_none_or(|d| d.off(p) > r) && w.canal.as_ref().is_none_or(|c| c.off(p) > 7.0 + r) && bed(p) && w.salty(p) && (0..8).all(|k| bed(p + Vec2::from_angle(k as f32 * TAU / 8.0) * r))
}

pub fn update(g: &mut Game) {
    let mut q = std::mem::take(&mut g.things.drift);
    q.tick += 1;
    let me = g.player.pos;
    if q.tick % 20 == 0 {
        q.jellies.retain(|j| flat(j.pos - me).length() < FAR + 8.0);
        if q.octo.as_ref().is_some_and(|o| flat(o.0.pos - me).length() > FAR + 8.0) {
            q.octo = None;
        }
        let h = hash(q.tick, me.x as i32, g.world.seed ^ 0x3E11);
        let at = flat(me) + Vec2::from_angle(unit(h) * TAU) * (8.0 + (FAR - 8.0) * unit(h >> 9));
        if q.jellies.len() < JELLIES && open(&g.world, at, 2.2, 2.4) {
            let bed = g.world.height(at.x, at.y).max(-9.0);
            let high = (-bed - 1.9).max(0.2) / 2.0;
            q.jellies.push(Swimmer::new(Sort::Jelly((h >> 5) as usize % 3), Home { mid: vec3(at.x, bed + 1.0 + high, at.y), wide: 1.7, high }, h));
        } else if q.octo.is_none() && open(&g.world, at, 4.5, 2.2) {
            let pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
            q.octo = Some((Octo::new(pos, unit(h >> 4) * TAU), Basin { mid: at, r: 8.0, bed: pos.y }));
        }
    }
    q.jellies.iter_mut().for_each(|j| j.step(Some(me + Vec3::Y * 0.8), DT));
    if let Some((o, b)) = &mut q.octo {
        o.step(&g.world, b, me + Vec3::Y * 0.8, &mut g.bits);
    }
    g.things.drift = q;
}

pub fn waves(g: &Game, out: &mut Vec<Wavy>) {
    let q = &g.things.drift;
    q.jellies.iter().for_each(|j| j.draw(out));
    if let Some((o, _)) = &q.octo {
        octopus(&Pose { pos: o.pos, yaw: o.yaw, size: 0.9, jet: o.jet, way: o.way, reach: None, rage: 0.0 }, g.time, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Alles liegt im passenden Wasser, und beide Sorten gibt es in jeder Welt.
    #[test]
    fn salt_and_fresh_water_are_apart() {
        std::thread::scope(|sc| (0..4).for_each(|t| { sc.spawn(move || for seed in (0..16).skip(t).step_by(4) {
            let mut g = Game::new(seed);
            let q = *g.world.places();
            assert!(g.world.salty(flat(q.boat.pos)) && !g.world.salty(q.tower.place(0.0, 9.0)), "Welt {seed}");
            assert!(g.world.deep.is_none_or(|b| g.world.salty(b.mid)), "Welt {seed}: Tiefsee");
            assert!(g.things.dock.as_ref().is_none_or(|d| g.world.salty(flat(d.hatch))), "Welt {seed}: U-Boot");
            assert!(g.things.glow.as_ref().is_none_or(|d| g.world.salty(flat(d.pos))), "Welt {seed}: Leuchthöhle");
            assert!(g.world.plugs.iter().all(|p| !g.world.salty(flat(p.pos))), "Welt {seed}: Stöpsel");
            let mut count = HashMap::new();
            for at in [flat(q.boat.pos), q.tower.place(0.0, 9.0)] {
                g.player.pos = vec3(at.x, 0.0, at.y);
                g.stream(usize::MAX);
                for p in g.world.chunks.values().flat_map(|c| &c.props) {
                    let salt = g.world.salty(flat(p.pos));
                    *count.entry((format!("{:?}", p.kind), salt)).or_insert(0) += 1;
                    match p.kind {
                        PropKind::Reed | PropKind::Lily => assert!(!salt, "Welt {seed}: {:?} im Salzwasser bei {}", p.kind, p.pos),
                        PropKind::Coral | PropKind::Anemone | PropKind::Shells => assert!(salt, "Welt {seed}: {:?} im Süßwasser bei {}", p.kind, p.pos),
                        _ => {}
                    }
                }
            }
            let n = |k: &str, salt: bool| count.get(&(k.to_string(), salt)).copied().unwrap_or(0);
            println!("Welt {seed}: {} Korallen, {} Anemonen, {} Muscheln, {} Schilf, {} Seerosen", n("Coral", true), n("Anemone", true), n("Shells", true), n("Reed", false), n("Lily", false));
            assert!(n("Coral", true) > 15 && n("Anemone", true) > 8 && n("Shells", true) > 20 && n("Reed", false) > 10, "Welt {seed}");
        }); }));
    }

    /// Wer im Meer schwimmt, trifft Quallen, einen Kraken und Meeresfische; im Süßwasser nicht.
    #[test]
    fn the_sea_is_alive() {
        use crate::fishing::Sort;
        let mut met = Vec::new();
        for seed in [1, 2] {
            let mut g = Game::new(seed);
            g.home = false;
            let q = *g.world.places();
            for (at, salt) in [(crate::wild::haunt(&g.world, crate::wild::Jaws::Shark).expect("Meer"), true), (q.tower.place(0.0, 9.0), false)] {
                g.things.drift = Drift::default();
                g.things.shoal.fish.clear();
                g.player.pos = vec3(at.x, -1.0, at.y);
                g.player.enter(crate::player::State::Swim);
                g.stream(usize::MAX);
                for _ in 0..120 * 25 {
                    g.step_world(&crate::player::Input::default());
                    if !salt {
                        met.extend(g.things.shoal.fish.iter().filter(|f| f.t < 0.02).map(|f| f.sort));
                    }
                    for j in &g.things.drift.jellies {
                        assert!(j.pos.y < WATER && g.world.salty(flat(j.pos)) && j.pos.y > g.world.height(j.pos.x, j.pos.z) - 0.3, "Welt {seed}: Qualle bei {}", j.pos);
                    }
                    assert!(g.things.shoal.fish.iter().filter(|f| f.t < 0.1).all(|f| matches!(f.sort, Sort::Clown | Sort::Tang) == g.world.salty(flat(f.pos))));
                }
                let d = &g.things.drift;
                println!("Welt {seed}, salzig {salt}: {} Quallen, Krake {}", d.jellies.len(), d.octo.is_some());
                assert!(!salt || d.jellies.len() > 2, "Welt {seed}: {} Quallen", d.jellies.len());
            }
        }
        assert!([Sort::Carp, Sort::Rudd, Sort::Trout].iter().all(|s| met.contains(s)) && !met.contains(&Sort::Clown) && !met.contains(&Sort::Tang), "{met:?}");
    }
}
