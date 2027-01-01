//! Tore auf dem Wasser: Wer sie mit dem Motorboot der Reihe nach durchfährt, fährt gegen die Uhr.

use crate::drive::{Ride, yaw_of};
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{IVec2, Mat4, Quat, Vec2, Vec3, ivec2, vec2, vec3};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;

/// Tore je Kurs, halbe Breite, Punkte je Tor und für alle
pub const GATES: usize = 8;
pub const GATE: f32 = 2.7;
pub const EACH: u32 = 5;
pub const ALL: u32 = 30;
const HIGH: f32 = 2.75;
/// Abstand der Wegpunkte, weitester Weg von Tor zu Tor
const GRID: f32 = 5.0;
const FAR: f32 = 34.0;

pub struct Gate {
    pub pos: Vec2,
    pub dir: Vec2,
    pub done: bool,
}

pub struct Regatta {
    pub gates: Vec<Gate>,
    /// Seit dem ersten Tor vergangene Zeit
    pub t: f32,
    /// Bestzeiten, eine je Kurs
    best: HashMap<usize, f32>,
    pub round: usize,
    /// Wegpunkte im tiefen Wasser: See des Boots, zweiter See
    nodes: [Vec<Vec2>; 2],
    seed: u32,
}

/// Tiefe des Wassers, jedes Feld nur einmal berechnet.
struct Chart<'a> {
    w: &'a World,
    known: RefCell<HashMap<IVec2, bool>>,
}

impl Chart<'_> {
    fn deep(&self, p: Vec2) -> bool {
        let k = p.round().as_ivec2();
        *self.known.borrow_mut().entry(k).or_insert_with(|| self.w.point(k.x, k.y).h < WATER - 0.8)
    }

    /// Kommt ein Boot geradewegs von `a` nach `b`?
    fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let side = d.perp().normalize_or_zero() * 2.0;
        let n = (d.length() / 1.5).ceil().max(1.0) as i32;
        (0..=n).all(|i| { let q = a + d * (i as f32 / n as f32); [-1.0, 0.0, 1.0].iter().all(|k| self.deep(q + side * *k)) })
    }

    /// Alle Wegpunkte, die vom Wasser bei `from` aus erreichbar sind.
    fn nodes(&self, from: Vec2, shut: &dyn Fn(Vec2) -> bool) -> Vec<Vec2> {
        let first = (from / GRID).round().as_ivec2();
        let (mut seen, mut todo, mut out) = (HashSet::from([first]), VecDeque::from([first]), Vec::new());
        while let Some(c) = todo.pop_front() {
            let p = c.as_vec2() * GRID;
            if p.distance(from) > 170.0 || shut(p) {
                continue;
            }
            // Auch die Bojen brauchen Wasser unter sich
            if self.deep(p) && (0..8).all(|k| self.deep(p + Vec2::from_angle(k as f32 * TAU / 8.0) * 3.4)) {
                out.push(p);
            }
            for d in [ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1)] {
                if !seen.contains(&(c + d)) && self.clear(p, (c + d).as_vec2() * GRID) {
                    seen.insert(c + d);
                    todo.push_back(c + d);
                }
            }
        }
        out
    }
}

impl Regatta {
    pub fn new(w: &World) -> Option<Self> {
        let q = w.places();
        let chart = Chart { w, known: RefCell::default() };
        let (boat, tower) = (flat(q.boat.pos), q.tower);
        // Kanal, Sprungbretter und Rutsche bleiben frei
        let shut = |p: Vec2| w.canal.as_ref().is_some_and(|c| (c.off(p) < 7.0) && c.locate(p).is_some_and(|(s, _)| s > 2.0 && s < c.line.len() as f32 - 3.0)) || tower.place(0.0, 6.0).distance(p) < 17.0;
        let first = (0..24).map(|k| boat + Vec2::from_angle(k as f32 * 0.8) * (k as f32 * 0.5)).map(|p| (p / GRID).round() * GRID).find(|p| chart.deep(*p) && !shut(*p))?;
        let near = chart.nodes(first, &shut);
        let far = w.canal.as_ref().and_then(|c| {
            let end = *c.line.last()?;
            let first = (0..40).map(|k| end + Vec2::from_angle(k as f32 * 0.8) * (k as f32 * 0.35)).map(|p| (p / GRID).round() * GRID).find(|p| chart.deep(*p) && !shut(*p))?;
            Some(chart.nodes(first, &shut))
        });
        let mut r = Regatta { gates: Vec::new(), t: 0.0, best: HashMap::new(), round: 0, nodes: [near, far.unwrap_or_default()], seed: w.seed };
        r.lay(w, boat, q.boat.dir);
        (r.gates.len() >= 4).then_some(r)
    }

    /// Nummer des nächsten Tors.
    pub fn next(&self) -> usize {
        self.gates.iter().position(|g| !g.done).unwrap_or(0)
    }

    /// Steckt einen neuen Kurs ab, der bei `from` beginnt. Jeder zweite führt durch den Tunnel.
    fn lay(&mut self, w: &World, from: Vec2, dir: Vec2) {
        let chart = Chart { w, known: RefCell::default() };
        let near = |k: usize| self.nodes[k].iter().map(|p| p.distance(from)).fold(f32::MAX, f32::min);
        let here = (near(1) < near(0)) as usize;
        let mut marks = vec![from];
        let (mut lake, mut face) = (here, dir);
        if self.round.is_multiple_of(2) && let Some(c) = &w.canal && !self.nodes[1].is_empty() {
            let end = c.line.len() as f32 - 1.0;
            let (a, b) = if here == 0 { (1.0, end - 1.0) } else { (end - 1.0, 1.0) };
            if let Some(way) = path(&chart, &self.nodes[here], from, c.at(a).0) {
                marks.extend(way);
                marks.extend([c.at(a).0, c.at(b).0]);
                face = c.at(b).1 * (b - a).signum();
                lake = 1 - here;
            }
        }
        while marks.len() <= GATES {
            let at = *marks.last().unwrap();
            let pick = |lo: f32, hi: f32, most: f32| {
                self.nodes[lake].iter().enumerate().filter_map(|(i, p)| {
                    let d = *p - at;
                    let l = d.length();
                    let apart = marks.iter().skip(1).all(|m| m.distance(*p) > 9.0);
                    let turn = face.angle_between(d).abs();
                    if !(lo..hi).contains(&l) || turn > most || !apart || !chart.clear(at, *p) {
                        return None;
                    }
                    Some((unit(hash(i as i32, marks.len() as i32, self.seed ^ self.round as u32)) + 0.35 * turn, *p))
                }).min_by(|a, b| a.0.total_cmp(&b.0))
            };
            let Some((_, p)) = pick(15.0, FAR, 1.2).or_else(|| pick(12.0, FAR, 2.1)).or_else(|| pick(9.5, FAR, 3.2)) else { break };
            face = (p - at).normalize();
            marks.push(p);
        }
        self.gates = (1..marks.len()).take(GATES).map(|i| {
            // Quer zum mittleren Kurs, am Kanal genau in seiner Richtung
            let into = (marks[i] - marks[i - 1]).normalize_or(dir);
            let on = marks.get(i + 1).map_or(into, |q| (*q - marks[i]).normalize_or(into));
            let along = w.canal.as_ref().filter(|c| c.off(marks[i]) < 0.5).and_then(|c| c.locate(marks[i]).map(|q| c.at(q.0).1));
            Gate { pos: marks[i], dir: along.map_or((into + on).normalize_or(into), |d| if d.dot(into) < 0.0 { -d } else { d }), done: false }
        }).collect();
        self.t = 0.0;
    }
}

/// Kürzeste Folge von Wegpunkten von `a` nach `b`, in möglichst langen geraden Stücken.
fn path(chart: &Chart, nodes: &[Vec2], a: Vec2, b: Vec2) -> Option<Vec<Vec2>> {
    let n = nodes.len();
    let mut from: Vec<Option<usize>> = vec![None; n];
    let mut seen: Vec<bool> = nodes.iter().map(|p| p.distance(a) < FAR && chart.clear(a, *p)).collect();
    let mut todo: VecDeque<usize> = (0..n).filter(|i| seen[*i]).collect();
    if a.distance(b) < FAR && chart.clear(a, b) {
        return Some(Vec::new());
    }
    while let Some(i) = todo.pop_front() {
        if nodes[i].distance(b) > 11.0 && nodes[i].distance(b) < FAR && chart.clear(nodes[i], b) {
            let (mut way, mut k) = (vec![nodes[i]], i);
            while let Some(j) = from[k] {
                way.push(nodes[j]);
                k = j;
            }
            way.reverse();
            return Some(way);
        }
        for j in 0..n {
            if !seen[j] && (11.0..FAR).contains(&nodes[i].distance(nodes[j])) && chart.clear(nodes[i], nodes[j]) {
                (seen[j], from[j]) = (true, Some(i));
                todo.push_back(j);
            }
        }
    }
    None
}

pub fn sailing(g: &Game) -> bool {
    g.player.ride.is_some_and(|i| g.things.vehicles[i].kind == Ride::Boat)
}

pub fn update(g: &mut Game) {
    let on = sailing(g);
    let Some(mut r) = g.things.regatta.take() else { return };
    let boat = g.things.vehicles.iter().find(|v| v.kind == Ride::Boat).map(|v| (flat(v.pos), v.vel, v.ahead()));
    if let Some((at, vel, ahead)) = boat.filter(|_| on) {
        let next = r.next();
        if next > 0 {
            r.t += DT;
        }
        let q = &r.gates[next];
        let from = at - vel * DT;
        let (a, b) = ((from - q.pos).dot(q.dir), (at - q.pos).dot(q.dir));
        // Durch das Tor geht es von beiden Seiten
        if a * b <= 0.0 && a != b && (at - q.pos).length() < GATE {
            r.gates[next].done = true;
            let (n, all, at3) = (next + 1, r.gates.len(), vec3(q_pos(&r, next).x, WATER + 0.6, q_pos(&r, next).y));
            g.sports.points += EACH;
            g.sports.gates += 1;
            g.sports.noises.push(Noise::Found);
            g.sports.message = Some((format!("TOR {n} VON {all}! +{EACH}"), 1.2));
            g.burst(16, at3, 2.6, 3.0, Bits::Drop);
            if n == all {
                let t = r.t;
                let record = r.best.get(&r.round).is_none_or(|b| t < *b) && !r.best.is_empty() && r.best.values().all(|b| t < *b);
                r.best.insert(r.round, t);
                g.sports.points += ALL;
                g.sports.message = Some((if record { format!("NEUE BESTZEIT! {} SEKUNDEN +{ALL}", t as i32) } else { format!("ALLE TORE IN {} SEKUNDEN! +{ALL}", t as i32) }, 3.6));
                g.burst(50, at3 + Vec3::Y * 1.5, 5.0, 5.0, Bits::Party);
                r.round += 1;
                r.lay(&g.world, at, vel.normalize_or(ahead));
            }
        }
    } else if r.t > 0.0 || r.next() > 0 {
        // Ausgestiegen: Der Kurs beginnt wieder beim ersten Tor
        r.gates.iter_mut().for_each(|q| q.done = false);
        r.t = 0.0;
    }
    g.things.regatta = (!r.gates.is_empty()).then_some(r);
}

fn q_pos(r: &Regatta, k: usize) -> Vec2 {
    r.gates[k].pos
}

/// Zwei Bojen mit Masten, dazwischen eine Wimpelkette; über dem nächsten Tor hüpft ein Pfeil.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(r) = &g.things.regatta else { return };
    let next = r.next();
    for (k, q) in r.gates.iter().enumerate() {
        if q.pos.distance(flat(g.cam.eye)) > 120.0 {
            continue;
        }
        let t = g.time * 1.5 + k as f32 * 1.7;
        let yaw = yaw_of(q.dir);
        let side = vec2(q.dir.y, -q.dir.x);
        for (s, item) in [(1.0, Item::BuoyRed), (-1.0, Item::BuoyGreen)] {
            let p = q.pos + side * s * (GATE + 0.25);
            let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.05 * (t + s).sin()) * Quat::from_rotation_z(0.04 * (t * 0.8 + s).cos());
            out.push((item, Mat4::from_rotation_translation(turn, vec3(p.x, WATER + 0.05 * (t * 1.1).sin(), p.y))));
        }
        let item = if q.done { Item::BuntingDone } else if k == next { Item::BuntingNext } else { Item::Bunting };
        let at = vec3(q.pos.x, WATER + HIGH + 0.05 * (t * 1.1).sin(), q.pos.y);
        out.push((item, Mat4::from_rotation_translation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.16 * (t * 1.7).sin()), at)));
        if k == next {
            out.push((Item::GateArrow, Mat4::from_rotation_translation(Quat::from_rotation_y(g.time * 2.0), at + Vec3::Y * (0.10 + 0.14 * (g.time * 4.0).sin().abs()))));
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let white = vec3(0.96, 0.95, 0.90);
    match i {
        Item::BuoyRed | Item::BuoyGreen => {
            let c = if i == Item::BuoyRed { vec3(0.90, 0.20, 0.16) } else { vec3(0.16, 0.66, 0.34) };
            m.rod(vec3(0.0, -0.35, 0.0), vec3(0.0, 0.12, 0.0), 0.34, 0.50, 14, c, 0.0);
            m.rod(vec3(0.0, 0.12, 0.0), vec3(0.0, 0.34, 0.0), 0.50, 0.44, 14, white, 0.0);
            m.rod(vec3(0.0, 0.34, 0.0), vec3(0.0, 0.95, 0.0), 0.42, 0.09, 14, c, 0.0);
            for k in 0..9 {
                let (a, b) = (0.90 + k as f32 * 0.21, 1.11 + k as f32 * 0.21);
                m.rod(vec3(0.0, a, 0.0), vec3(0.0, b, 0.0), 0.05, 0.05, 7, if k % 2 == 0 { white } else { c }, 0.0);
            }
            m.blob(vec3(0.0, HIGH + 0.08, 0.0), Vec3::splat(0.10), 0.0, 2, false, c * 1.1, 0.0, 1);
        }
        Item::GateArrow => {
            let c = vec3(1.25, 0.95, 0.12);
            m.rod(vec3(0.0, 0.75, 0.0), vec3(0.0, 1.20, 0.0), 0.12, 0.12, 8, c, 0.0);
            m.rod(vec3(0.0, 0.20, 0.0), vec3(0.0, 0.78, 0.0), 0.01, 0.34, 10, c, 0.0);
            m.disc(vec3(0.0, 0.78, 0.0), Vec3::Y, 0.34, 10, c * 0.9, 0.0);
        }
        _ => {
            let (a, b) = match i {
                Item::BuntingNext => (vec3(1.05, 0.80, 0.10), white),
                Item::BuntingDone => (vec3(0.30, 0.74, 0.36), vec3(0.62, 0.86, 0.60)),
                _ => (vec3(0.86, 0.22, 0.20), vec3(0.20, 0.44, 0.84)),
            };
            // Durchhängende Leine mit dreieckigen Wimpeln
            const N: i32 = 12;
            let at = |k: f32| { let x = (k / N as f32 * 2.0 - 1.0) * (GATE + 0.25); vec3(x, -0.34 * (1.0 - (x / (GATE + 0.25)).powi(2)), 0.0) };
            for k in 0..N {
                let (p, q) = (at(k as f32), at(k as f32 + 1.0));
                m.rod(p, q, 0.016, 0.016, 4, white * 0.8, 0.0);
                let (l, r) = (p.lerp(q, 0.12), p.lerp(q, 0.88));
                let tip = (p + q) / 2.0 - Vec3::Y * 0.42;
                for z in [-1.0, 1.0] {
                    m.plate([l, r, tip, tip], vec3(0.0, 0.0, -z * 9.0), if k % 2 == 0 { a } else { b });
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Ein Steuermann fährt drei Kurse ab: alle Tore sind erreichbar, auch durch den Tunnel in den anderen See.
    #[test]
    fn boats_race_through_the_gates() {
        let mut crossed = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let t = std::time::Instant::now();
            let r = Regatta::new(&g.world).unwrap_or_else(|| panic!("Welt {seed}: keine Tore"));
            let took = t.elapsed();
            assert!(r.gates.len() >= 5, "Welt {seed}: nur {} Tore", r.gates.len());
            g.things.board(&mut g.player, 1);
            let mut steps = 0;
            let mut other = false;
            for round in 0..3 {
                let n = g.things.regatta.as_ref().unwrap().gates.len();
                let had = g.sports.points;
                while g.things.regatta.as_ref().unwrap().round == round {
                    let r = g.things.regatta.as_ref().unwrap();
                    let q = &r.gates[r.next()];
                    let v = &g.things.vehicles[1];
                    let at = flat(v.pos);
                    // Erst auf die Achse des Tors, dann hindurch
                    let along = (q.pos - at).dot(q.dir);
                    // Kreist er um das Tor, holt er neu Anlauf
                    let aim = if steps % 2400 > 1900 { q.pos - q.dir * 15.0 } else if along > 0.0 { q.pos - q.dir * (along - 7.0).clamp(-2.0, 7.0) * 0.6 } else { q.pos } - at;
                    let through = g.world.canal.as_ref().and_then(|c| c.locate(at).filter(|(s, x)| *s > c.tunnel.0 - 7.0 && *s < c.tunnel.1 + 7.0 && x.abs() < 4.5).map(|(s, _)| { let k = c.at(s).1.dot(q.pos - at).signum(); c.at(s + 7.0 * k).0 - at }));
                    let aim = through.unwrap_or(aim);
                    let d = v.ahead();
                    let turn = d.angle_between(aim);
                    let gas = if turn.abs() > 1.2 { 0.35 } else if v.vel.length() > 7.0 { 0.3 } else { 0.9 };
                    // Hängt er am Ufer, setzt er zurück
                    let stuck = steps % 900 > 780 && v.vel.length() < 2.0;
                    let drive = if stuck { vec2(0.0, -1.0) } else { vec2((turn * 2.0).clamp(-1.0, 1.0), gas) };
                    if steps % 20 == 0 {
                        g.stream(usize::MAX);
                    }
                    g.step_world(&Input { drive, ..Default::default() });
                    steps += 1;
                    other |= steps % 60 == 0 && g.world.canal.as_ref().is_some_and(|c| c.line.last().unwrap().distance(at) < 9.0);
                    assert!(steps < 120 * 400, "Welt {seed}: Kurs {round}, Tor {} von {n} bei {:?} nicht erreicht, Boot bei {}", g.things.regatta.as_ref().unwrap().next(), g.things.regatta.as_ref().unwrap().gates.iter().map(|q| q.pos).collect::<Vec<_>>(), flat(g.things.vehicles[1].pos));
                }
                assert!(g.sports.points - had >= n as u32 * EACH + ALL);
            }
            crossed += other as i32;
            println!("Welt {seed}: drei Kurse in {} s, zweiter See {other}, Kurs gesucht in {took:?}, Wegpunkte {} und {}", steps / 120, r.nodes[0].len(), r.nodes[1].len());
        }
        println!("{crossed} von 8 Welten mit Ausflug");
        assert!(crossed >= 3);
    }
}
