//! Ein Wasserlauf verbindet den See des Motorboots mit einem anderen und führt dabei durch einen Tunnel.
//! Liegt kein zweiter See günstig, entsteht hinter dem Berg einer.

use crate::models::Model;
use crate::world::{Point, WATER, World, hash, interpolate, smooth, unit};
use macroquad::math::{IVec2, Mat4, Vec2, Vec3, ivec2, vec2, vec3};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

/// Halbe Breite und Scheitelhöhe des Gewölbes
pub const HALF: f32 = 3.9;
pub const HIGH: f32 = 3.8;
/// Halbe Breite bis zur Böschung und bis zum unberührten Gelände, Tiefe
const BED: f32 = 4.7;
const BANK: f32 = 6.8;
const DEEP: f32 = -1.8;
/// Halbe Breite der Decke über dem Tunnel, so viel Fels braucht es darüber mindestens
const WIDE: f32 = 7.7;
const ROCK: f32 = 5.0;
/// So hoch muss das Land dort wenigstens sein; was fehlt, wird als Hügel aufgeschüttet.
const LAND: f32 = 1.5;
/// Kürzester Tunnel, längster Weg über Land
const SHORT: f32 = 14.0;
const LONG: usize = 100;
/// Bergsee: Halbmesser des tiefen Wassers und des ganzen Kessels, Abstand der Mitte vom Tunnel
const POOL: f32 = 15.0;
const BOWL: f32 = 27.0;
const GAP: f32 = 23.0;
/// So weit vom Boot darf der Wasserlauf höchstens beginnen.
const REACH: f32 = 130.0;

#[derive(Clone)]
pub struct Canal {
    /// Mitte des Wassers, ein Punkt je Meter, vom See des Boots zum anderen
    pub line: Vec<Vec2>,
    /// Anfang und Ende des Tunnels
    pub tunnel: (f32, f32),
    /// Mitte des ausgehobenen Bergsees, falls es dort keinen natürlichen gibt
    pool: Option<Vec2>,
    /// Höhe des aufgeschütteten Hügels
    lift: f32,
    /// Gelände über dem Tunnel an den Gitterpunkten
    roof: HashMap<IVec2, f32>,
    lo: Vec2,
    hi: Vec2,
}

/// Höhe des Gewölbes `x` Meter neben der Mitte.
fn vault(x: f32) -> f32 {
    WATER + HIGH * (1.0 - (x.abs() / HALF).min(1.0).powf(2.6)).powf(1.0 / 2.6)
}

/// Zusammenhängendes Wasser in 4-m-Feldern.
fn flood(first: Vec2, most: usize, at: &dyn Fn(Vec2) -> Point) -> HashSet<IVec2> {
    let first = (first / 4.0).round().as_ivec2();
    let (mut seen, mut todo) = (HashSet::from([first]), vec![first]);
    while let Some(c) = todo.pop().filter(|_| seen.len() < most) {
        for d in [(1, 0), (-1, 0), (0, 1), (0, -1)].map(IVec2::from) {
            if !seen.contains(&(c + d)) && at((c + d).as_vec2() * 4.0).h < -0.3 {
                seen.insert(c + d);
                todo.push(c + d);
            }
        }
    }
    seen
}

impl Canal {
    /// Sucht vom See bei `boat` aus einen Weg durch einen Berg; `free` sagt, wo nichts Wichtiges steht.
    pub fn find(w: &World, boat: Vec2, free: &dyn Fn(Vec2) -> bool) -> Option<Self> {
        let memo: RefCell<HashMap<IVec2, Point>> = RefCell::default();
        let at = |q: Vec2| {
            let k = q.round().as_ivec2();
            *memo.borrow_mut().entry(k).or_insert_with(|| w.natural(k.x, k.y))
        };
        let home = flood(boat, 1600, &at);
        let mut shore: Vec<IVec2> = home.iter().filter(|c| (c.as_vec2() * 4.0).distance(boat) < REACH && at(c.as_vec2() * 4.0).h < -1.2 && [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|d| !home.contains(&(**c + IVec2::from(d))))).copied().collect();
        shore.sort_by_key(|c| ((c.as_vec2() * 4.0).distance_squared(boat) as i32, c.x, c.y));
        // Seen, die zu klein sind, und solche, die passen
        let mut known: Vec<(HashSet<IVec2>, bool)> = Vec::new();
        let mut best: Option<(f32, Vec<Vec2>, (f32, f32))> = None;
        for c in shore.iter().step_by(1 + shore.len() / 90) {
            for a in 0..20 {
                for bend in [0.0, 0.5, -0.5, 1.0, -1.0] {
                    let Some((line, tunnel, land)) = Self::trace(c.as_vec2() * 4.0, a as f32 / 20.0 * TAU, bend, &home, &at, free) else { continue };
                    let score = (tunnel.1 - tunnel.0).min(38.0) - 0.45 * land - 0.1 * line[0].distance(boat);
                    if best.as_ref().is_some_and(|b| b.0 >= score) {
                        continue;
                    }
                    let end = *line.last()?;
                    let cell = (end / 4.0).round().as_ivec2();
                    let good = known.iter().find(|k| k.0.contains(&cell)).map(|k| k.1).unwrap_or_else(|| {
                        let l = flood(end, 1600, &at);
                        let good = l.len() >= 40 && l.is_disjoint(&home) && w.may(end, true);
                        known.push((l, good));
                        good
                    });
                    if good {
                        best = Some((score, line, tunnel));
                    }
                }
            }
        }
        let mut pool = None;
        if best.is_none() {
            // Kein See in Reichweite: hinter dem Tunnel selbst einen ausheben
            let dry = |p: Vec2| {
                (0..37).all(|k| {
                    let r = [0.0, 10.0, 19.0, BOWL - 1.0][(k + 11) / 12];
                    let q = p + Vec2::from_angle(k as f32 * 0.5236) * r;
                    let g = at(q);
                    free(q) && (-0.5..19.0).contains(&g.rim) && !home.contains(&(q / 4.0).round().as_ivec2())
                })
            };
            for c in shore.iter().step_by(1 + shore.len() / 60) {
                for (a, bend) in (0..24).flat_map(|a| [0.0, 0.6, -0.6].map(|b| (a, b))) {
                    let Some((line, tunnel, land)) = Self::burrow(c.as_vec2() * 4.0, a as f32 / 24.0 * TAU, bend, &home, &at, free) else { continue };
                    let score = (tunnel.1 - tunnel.0).min(34.0) - 0.45 * land - 0.1 * line[0].distance(boat);
                    let p = *line.last()? + (line[line.len() - 1] - line[line.len() - 2]) * (GAP - 20.0);
                    if best.as_ref().is_none_or(|b| b.0 < score) && dry(p) {
                        best = Some((score, line, tunnel));
                        pool = Some(p);
                    }
                }
            }
        }
        let (_, line, tunnel) = best?;
        let (lo, hi) = line.iter().fold((line[0], line[0]), |(l, h), q| (l.min(*q), h.max(*q)));
        let mut c = Canal { line, tunnel, pool, lift: 0.0, roof: HashMap::new(), lo, hi };
        let low = (tunnel.0 as i32..=tunnel.1 as i32).flat_map(|s| [-7.0, -3.5, 0.0, 3.5, 7.0].map(|x| at(c.spot(s as f32, x)).h)).fold(f32::MAX, f32::min);
        c.lift = (ROCK - low).max(0.0);
        for s in (tunnel.0 as i32 - 3)..=(tunnel.1 as i32 + 3) {
            for x in -10..=10 {
                let k = c.spot(s as f32, x as f32).round().as_ivec2();
                for k in [k, k + ivec2(1, 0), k + ivec2(0, 1)] {
                    if !c.roof.contains_key(&k) {
                        let h = at(k.as_vec2()).h;
                        c.roof.insert(k, h + c.mound(k.as_vec2(), h));
                    }
                }
            }
        }
        Some(c)
    }

    /// Weg vom Ufer unter höheres Land, zwanzig Meter über das Ende des Tunnels hinaus.
    fn burrow(p: Vec2, a: f32, bend: f32, home: &HashSet<IVec2>, at: &dyn Fn(Vec2) -> Point, free: &dyn Fn(Vec2) -> bool) -> Option<(Vec<Vec2>, (f32, f32), f32)> {
        let (mut land, mut from) = (None, None);
        let way = |s: i32| Vec2::from_angle(a + bend * (s as f32 / 55.0));
        let mut line = vec![p];
        for s in 1..76 {
            let d = way(s);
            let side = vec2(-d.y, d.x);
            let q = line[line.len() - 1] + d;
            line.push(q);
            if s % 2 != 0 {
                continue;
            }
            let h = at(q).h;
            if land.is_none() && h <= 0.0 {
                if s > 12 { return None } else { continue }
            }
            let first = *land.get_or_insert(s);
            let row = [-9.0, -4.5, 0.0, 4.5, 9.0].map(|x| at(q + side * x));
            if !free(q) || home.contains(&(q / 4.0).round().as_ivec2()) || row.iter().any(|p| p.rim - p.h > 0.1) {
                return None;
            }
            let (low, high) = row.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.h), h.max(p.h)));
            let fine = low > LAND && high - low < 3.4;
            match from {
                None if fine => from = Some(s),
                Some(f) if !fine || s - f >= 32 => {
                    let to = if fine { s } else { s - 2 };
                    // Hinter dem Tunnel geradeaus in den See
                    line.truncate(to as usize + 1);
                    let (end, d) = (line[to as usize], way(to));
                    line.extend((1..=20).map(|k| end + d * k as f32));
                    return (to - f >= 16).then_some((line, (f as f32, to as f32), (f - first) as f32));
                }
                _ => {}
            }
        }
        None
    }

    /// Verfolgt einen Bogen vom Ufer übers Land ins nächste Wasser: Linie, Tunnel, Länge über Land.
    fn trace(p: Vec2, a: f32, bend: f32, home: &HashSet<IVec2>, at: &dyn Fn(Vec2) -> Point, free: &dyn Fn(Vec2) -> bool) -> Option<(Vec<Vec2>, (f32, f32), f32)> {
        let mut q = p;
        let mut line = vec![p];
        let (mut land, mut wet) = (None, 0);
        // Laufendes und längstes Stück unter genug Fels
        let (mut run, mut best): (Option<(f32, f32)>, (f32, f32)) = (None, (0.0, 0.0));
        for s in 1..LONG + 30 {
            let d = Vec2::from_angle(a + bend * (s as f32 / 55.0));
            q += d;
            line.push(q);
            if s % 2 != 0 {
                continue;
            }
            let h = at(q).h;
            let from = match land {
                None if h > 0.0 => *land.insert(s),
                None if s > 12 => return None,
                None => continue,
                Some(from) => from,
            };
            if h < -1.2 {
                if home.contains(&(q / 4.0).round().as_ivec2()) {
                    return None;
                }
                wet += 1;
                if wet == 5 {
                    let over = (s - from - 8) as f32;
                    return (best.1 - best.0 >= SHORT && over >= 20.0).then_some((line, best, over));
                }
                continue;
            }
            wet = 0;
            if s - from > LONG || !free(q) {
                return None;
            }
            let side = vec2(-d.y, d.x);
            let row = [-9.0, -4.5, 0.0, 4.5, 9.0].map(|x| at(q + side * x));
            // Schluchten quer zum Weg würden den Tunnel aufreißen
            if row.iter().any(|p| p.rim - p.h > 0.1) {
                return None;
            }
            let (low, high) = row.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.h), h.max(p.h)));
            run = match run {
                Some((from, mid)) if low > LAND && high - low < 3.4 && (mid - h).abs() < 1.7 => Some((from, h)),
                _ => (low > LAND && high - low < 3.4).then_some((s as f32, h)),
            };
            if let Some((from, _)) = run && s as f32 - from > best.1 - best.0 {
                best = (from, s as f32);
            }
        }
        None
    }

    /// Anteil, zu dem Schluchten hier verfüllt sind, damit sie nicht in den Bergsee münden.
    pub fn fill(&self, p: Vec2) -> f32 {
        self.pool.map_or(0.0, |q| 1.0 - smooth(BOWL, BOWL + 8.0, q.distance(p)))
    }

    /// So viel wird hier auf die natürliche Höhe `h` aufgeschüttet, damit der Tunnel genug Fels über sich hat.
    pub fn mound(&self, p: Vec2, h: f32) -> f32 {
        if self.lift <= 0.0 || h < 0.3 || p.cmplt(self.lo - 15.0).any() || p.cmpgt(self.hi + 15.0).any() {
            return 0.0;
        }
        let Some((s, x)) = self.near(p, 17.0) else { return 0.0 };
        let (a, b) = self.tunnel;
        let long = smooth(a - 7.0, a - 0.6, s) * (1.0 - smooth(b + 0.6, b + 7.0, s));
        self.lift * long * (1.0 - smooth(8.5, 15.5, x.abs())) * smooth(0.3, LAND, h)
    }

    /// Abstand zur Mitte des Wassers.
    pub fn off(&self, p: Vec2) -> f32 {
        let far = (self.lo - p).max(p - self.hi).max(Vec2::ZERO).length();
        if far > 45.0 { far } else { self.line.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt() }
    }

    /// Abstand zum Wasserlauf oder zum Kessel des Bergsees.
    pub fn away(&self, p: Vec2) -> f32 {
        self.pool.map_or(f32::MAX, |q| q.distance(p) - BOWL + 6.0).min(self.off(p))
    }

    /// Höhe nach dem Aushub, wenn der Wasserlauf hier etwas ändert.
    pub fn carve(&self, p: Vec2, h: f32) -> Option<f32> {
        let dug = self.pool.filter(|q| q.distance(p) < BOWL).and_then(|q| {
            // Am Tunnel bleibt die Felswand stehen
            let (from, d) = self.at(self.tunnel.1);
            let wave = 1.6 * ((p.x * 0.21).sin() + (p.y * 0.26).cos());
            let k = (1.0 - smooth(POOL, BOWL, q.distance(p) + wave.max(0.0))) * smooth(1.0, 8.0, (p - from).dot(d));
            (k > 0.0).then(|| h + (h.min(-3.4) - h) * k)
        });
        if p.cmplt(self.lo - BANK).any() || p.cmpgt(self.hi + BANK).any() {
            return dug;
        }
        let h = dug.unwrap_or(h);
        let k = 1.0 - smooth(BED, BANK, self.off(p));
        if k > 0.0 { Some(h + (h.min(DEEP) - h) * k) } else { dug }
    }

    /// Ort und Richtung nach `s` Metern.
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let k = s.clamp(0.0, self.line.len() as f32 - 1.01);
        let i = k as usize;
        let way = |i: usize| self.line[(i + 1).min(self.line.len() - 1)] - self.line[i.saturating_sub(1)];
        (self.line[i].lerp(self.line[i + 1], k.fract()), way(i).normalize().lerp(way(i + 1).normalize(), k.fract()).normalize())
    }

    /// Punkt nach `s` Metern, `x` Meter zur Seite.
    pub fn spot(&self, s: f32, x: f32) -> Vec2 {
        let (q, d) = self.at(s);
        q + vec2(-d.y, d.x) * x
    }

    /// Weg und Seite eines Punkts in der Nähe des Tunnels.
    pub fn locate(&self, p: Vec2) -> Option<(f32, f32)> {
        self.near(p, 9.0)
    }

    fn near(&self, p: Vec2, range: f32) -> Option<(f32, f32)> {
        if p.cmplt(self.lo - range).any() || p.cmpgt(self.hi + range).any() {
            return None;
        }
        let (i, far) = self.line.iter().enumerate().map(|(i, q)| (i, q.distance_squared(p))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        if far > range * range {
            return None;
        }
        let (q, d) = self.at(i as f32);
        Some((i as f32 + (p - q).dot(d), (p - q).dot(vec2(-d.y, d.x))))
    }

    /// Boden auf dem Tunnel: Höhe und Gefälle.
    pub fn cover(&self, p: Vec2) -> Option<(f32, Vec2)> {
        let (s, x) = self.locate(p)?;
        if s < self.tunnel.0 || s > self.tunnel.1 || x.abs() > WIDE {
            return None;
        }
        self.surface(p)
    }

    /// Ursprüngliches Gelände, in denselben Dreiecken wie gezeichnet.
    fn surface(&self, p: Vec2) -> Option<(f32, Vec2)> {
        let k = p.floor().as_ivec2();
        let at = |x: i32, z: i32| self.roof.get(&(k + ivec2(x, z))).map(|h| Point { h: *h, rim: *h });
        let (h, _, g) = interpolate(&[at(0, 0)?, at(1, 0)?, at(0, 1)?, at(1, 1)?], p.x - p.x.floor(), p.y - p.y.floor());
        Some((h, g))
    }

    /// Liegt der Punkt im Fels über oder neben dem Gewölbe?
    pub fn rock(&self, p: Vec3) -> bool {
        let q = vec2(p.x, p.z);
        self.cover(q).is_some_and(|(top, _)| p.y < top && self.locate(q).is_some_and(|(_, x)| x.abs() > HALF - 0.2 || p.y > vault(x) - 0.25))
    }

    /// Hält einen Körper (Halbmesser, Höhe) aus dem Fels heraus; true bei Berührung.
    pub fn keep(&self, p: &mut Vec3, r: f32, tall: f32) -> bool {
        let q = vec2(p.x, p.z);
        let Some((top, _)) = self.cover(q) else { return false };
        if p.y > top - 0.35 {
            return false;
        }
        let Some((s, x)) = self.locate(q) else { return false };
        // So tief steckt er im Berg, am Portal geht es auf kurzem Weg hinaus
        let (a, b) = (s - self.tunnel.0, self.tunnel.1 - s);
        let deep = a.min(b);
        let head = p.y + tall - (WATER + HIGH);
        let y = ((p.y + tall * 0.8 - WATER) / HIGH).clamp(0.0, 0.97);
        let room = (HALF * (1.0 - y.powf(2.6)).powf(1.0 / 2.6) - r).max(0.3);
        let (wide, mut hit) = (x.abs() - room, false);
        if head > 0.0 && p.y > WATER + 0.5 {
            hit = true;
            if deep > head {
                p.y -= head;
            }
        }
        if wide > 0.0 || (head > 0.0 && deep <= head) {
            hit = true;
            let to = if deep < wide.max(head.min(1.0)) {
                self.spot(if a < b { self.tunnel.0 - 0.02 } else { self.tunnel.1 + 0.02 }, x)
            } else {
                self.spot(s, x.clamp(-room, room))
            };
            (p.x, p.z) = (to.x, to.y);
        }
        hit
    }

    /// Beide Portale: Ort auf dem Wasser und Richtung in den Tunnel hinein.
    pub fn portals(&self) -> [(Vec3, Vec2); 2] {
        [(self.tunnel.0, 1.0), (self.tunnel.1, -1.0)].map(|(s, k)| { let (q, d) = self.at(s); (vec3(q.x, WATER, q.y), d * k) })
    }

    /// Streifen Gras auf dem Tunnel, der in das Landschaftsstück `inside` fällt: vier Ecken mit Ort und Normale.
    pub fn turf(&self, inside: impl Fn(Vec2) -> bool) -> Vec<[(Vec3, Vec3); 4]> {
        const N: i32 = 16;
        let corner = |s: f32, j: i32| {
            let q = self.spot(s, (j as f32 / N as f32 * 2.0 - 1.0) * WIDE);
            let (h, g) = self.surface(q).unwrap_or((0.0, Vec2::ZERO));
            // An den Seiten schlüpft er unter den gewachsenen Boden
            let lap = if j == 0 || j == N { -0.10 } else { 0.03 };
            (vec3(q.x, h + lap, q.y), vec3(-g.x, 1.0, -g.y).normalize())
        };
        let n = (self.tunnel.1 - self.tunnel.0) as i32;
        let mut out = Vec::new();
        for i in 0..n {
            let s = self.tunnel.0 + i as f32;
            if inside(self.spot(s + 0.5, 0.0)) {
                out.extend((0..N).map(|j| [corner(s, j), corner(s + 1.0, j), corner(s, j + 1), corner(s + 1.0, j + 1)]));
            }
        }
        out
    }

    /// Gewölbe und Portale, in Stücken von einigen Metern.
    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let (from, to) = self.tunnel;
        let n = ((to - from) / 9.0).round().max(1.0);
        let step = (to - from) / n;
        (0..n as i32).map(|k| {
            let (a, b) = (from + k as f32 * step, from + (k + 1) as f32 * step);
            let mid = self.at((a + b) / 2.0).0;
            let origin = vec3(mid.x, WATER, mid.y);
            let mut m = Model::default();
            self.arch(&mut m, a, b, origin);
            if k == 0 {
                self.portal(&mut m, from, -1.0, origin);
            }
            if k == n as i32 - 1 {
                self.portal(&mut m, to, 1.0, origin);
            }
            (m, Mat4::from_translation(origin), 14.0)
        }).collect()
    }

    fn arch(&self, m: &mut Model, a: f32, b: f32, origin: Vec3) {
        const SIDES: i32 = 12;
        // Halbrund von Kämpfer zu Kämpfer, darunter noch ein Stück Wand bis unter Wasser
        let rib = |k: i32, r: f32| {
            let t = k as f32 / SIDES as f32 * PI;
            let x = -t.cos().signum() * t.cos().abs().powf(1.0 / 1.3) * HALF;
            if k < 0 { (-HALF * r, -1.9) } else if k > SIDES { (HALF * r, -1.9) } else { (x * r, (vault(x) - WATER) * r) }
        };
        let put = |s: f32, (x, y): (f32, f32)| { let q = self.spot(s, x); vec3(q.x, WATER + y, q.y) - origin };
        let dark = |s: f32| 1.0 - 0.62 * smooth(0.0, 11.0, (s - self.tunnel.0).min(self.tunnel.1 - s));
        let n = (b - a).round() as i32;
        let long = (b - a) / n as f32;
        for i in 0..n {
            let (s, e) = (a + i as f32 * long, a + (i + 1) as f32 * long);
            let core = |k: i32| { let (x, y) = rib(k, 1.6); put((s + e) / 2.0, (x, y.max(-1.0))) };
            for k in -1..=SIDES {
                let r = unit(hash(s as i32 * 31 + k, 7, 451));
                // Unten nass und grün
                let c = if (1..SIDES - 1).contains(&k) { vec3(0.47, 0.44, 0.48) } else { vec3(0.34, 0.42, 0.36) } * (0.82 + 0.32 * r) * dark((s + e) / 2.0);
                m.plate([put(s, rib(k, 1.0)), put(e, rib(k, 1.0)), put(e, rib(k + 1, 1.0)), put(s, rib(k + 1, 1.0))], core(k), c);
            }
            // Alle paar Meter ein gemauerter Bogen, dazwischen Laternen
            let nth = s as i32 - self.tunnel.0 as i32;
            if nth % 5 == 2 {
                for k in 0..SIDES {
                    let (p, q) = (put(s, rib(k, 0.985)), put(s, rib(k + 1, 0.985)));
                    m.rod(p, q, 0.15, 0.15, 6, vec3(0.66, 0.56, 0.46) * dark(s), 0.4);
                }
            }
            if nth % 8 == 4 {
                let side = if nth % 16 == 4 { 1.0 } else { -1.0 };
                let (hook, lamp) = (put(s, (side * (HALF - 0.25), 2.1)), put(s, (side * (HALF - 0.62), 1.85)));
                m.rod(hook, lamp + Vec3::Y * 0.22, 0.03, 0.03, 5, vec3(0.16, 0.15, 0.17), 0.0);
                m.blob(lamp, vec3(0.13, 0.17, 0.13), 0.0, 1, false, vec3(1.9, 1.45, 0.62), 0.0, 1);
                m.rod(lamp + Vec3::Y * 0.15, lamp + Vec3::Y * 0.26, 0.14, 0.04, 6, vec3(0.16, 0.15, 0.17), 0.0);
            }
        }
    }

    /// Gemauerte Stirnwand; `out` zeigt entlang der Linie ins Freie.
    fn portal(&self, m: &mut Model, s: f32, out: f32, origin: Vec3) {
        let (_, d) = self.at(s);
        let front = vec3(d.x, 0.0, d.y) * out;
        let side = vec3(-d.y, 0.0, d.x);
        let put = |x: f32, y: f32, z: f32| { let q = self.spot(s, x); vec3(q.x, WATER + y, q.y) + front * z - origin };
        let top = |x: f32| self.surface(self.spot(s, x)).map_or(ROCK, |q| q.0) - WATER;
        const STEP: f32 = 0.7;
        const N: i32 = 22;
        for i in -N / 2..N / 2 {
            let (a, b) = (i as f32 * STEP, (i + 1) as f32 * STEP);
            let mid = (a + b) / 2.0;
            let foot = if mid.abs() < HALF - 0.05 { vault(mid) - 0.1 } else { -1.9 };
            let high = top(mid).max(foot + 0.5) + 0.12;
            // Steine in Reihen, mal heller, mal dunkler
            let mut y = foot;
            let mut row = 0;
            while y < high {
                let up = ((y / 0.55).floor() + 1.0) * 0.55;
                let e = if high - up < 0.2 { high } else { up.min(high) };
                let r = unit(hash(i + (row % 2) * 3, (e * 10.0) as i32, 77 + s as u32));
                let moss = (y < 0.6) as i32 as f32;
                let c = vec3(0.53, 0.50, 0.52).lerp(vec3(0.36, 0.46, 0.34), moss * 0.6) * (0.80 + 0.34 * r);
                m.block((put(mid, y, 0.0) + put(mid, e, 0.0)) / 2.0, side * (STEP / 2.0 - 0.015), Vec3::Y * ((e - y) / 2.0 - 0.015), front * (0.28 + 0.10 * r), c);
                y = e;
                row += 1;
            }
            // Abdeckung, auf der oben das Gras aufliegt
            m.block(put(mid, high + 0.06, 0.06), side * (STEP / 2.0 + 0.01), Vec3::Y * 0.10, front * 0.48, vec3(0.68, 0.63, 0.58) * (0.92 + 0.12 * unit(hash(i, 3, 9))));
            // Ranken hängen über die Kante
            let k = hash(i, s as i32, 517);
            if unit(k) > 0.35 {
                let long = 0.5 + 1.5 * unit(k >> 5);
                let n = (long / 0.22) as i32;
                let x = a + STEP * unit(k >> 11);
                for l in 0..n {
                    let h = hash(l, i, 518);
                    let at = put(x + 0.10 * (l as f32 * 0.9).sin(), high + 0.1 - l as f32 * 0.22, 0.52);
                    let tip = side * (unit(h) - 0.5) * 0.34 - Vec3::Y * 0.22 + front * 0.10;
                    let wide = tip.cross(front).normalize_or(side) * 0.11;
                    m.plate([at, at + tip * 0.5 + wide, at + tip * 1.3, at + tip * 0.5 - wide], at - front, [vec3(0.24, 0.50, 0.18), vec3(0.30, 0.56, 0.20), vec3(0.18, 0.43, 0.22)][(h >> 9) as usize % 3]);
                }
            }
        }
        // Keilsteine rund um die Öffnung
        const KEYS: i32 = 15;
        for k in 0..KEYS {
            let t = (k as f32 + 0.5) / KEYS as f32 * PI;
            let x = -t.cos().signum() * t.cos().abs().powf(1.0 / 1.3) * HALF;
            let n = (side * -t.cos() + Vec3::Y * t.sin()).normalize();
            let mid = k == KEYS / 2;
            let c = vec3(0.72, 0.62, 0.50) * if k % 2 == 0 { 1.0 } else { 0.86 };
            m.block(put(x, vault(x) - WATER, 0.20) + n * 0.16, n * if mid { 0.46 } else { 0.32 }, n.cross(front) * 0.40, front * if mid { 0.42 } else { 0.34 }, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::yaw_of;
    use crate::game::Game;
    use crate::player::{Input, State};
    use crate::things::flat;

    /// Mit dem Boot durch den Tunnel in den anderen See, und oben darüber trockenen Fußes.
    #[test]
    fn lakes_are_joined_by_a_tunnel() {
        let mut found = 0;
        for seed in 0..10 {
            let t = std::time::Instant::now();
            let mut g = Game::new(seed);
            let built = t.elapsed();
            let Some(c) = g.world.canal.clone() else { println!("Welt {seed}: kein Tunnel, {built:?}"); continue };
            found += 1;
            println!("Welt {seed}: {} m, Tunnel {:?}, {:.0} m vom Start, {built:?}", c.line.len(), c.tunnel, c.line[0].length());
            for s in 0..c.line.len() - 1 {
                let q = c.at(s as f32).0;
                assert!(g.world.height(q.x, q.y) < -1.0, "Welt {seed}: bei {s} m verschüttet");
            }
            // Hin und zurück, immer auf die Mitte zu; wer schlingert, bleibt trotzdem im Gewölbe
            g.things.board(&mut g.player, 1);
            for back in [false, true] {
                let far = c.line.len() as f32 - 1.0;
                let (from, to) = if back { (far, 2.0) } else { (1.0, far - 1.0) };
                let (q, d) = c.at(from);
                let d = if back { -d } else { d };
                let v = &mut g.things.vehicles[1];
                (v.pos, v.yaw, v.vel) = (vec3(q.x, WATER, q.y), yaw_of(d), Vec2::ZERO);
                g.player.pos = v.pos;
                let mut n = 0;
                loop {
                    let v = &g.things.vehicles[1];
                    let s = c.locate(flat(v.pos)).map_or(to, |q| q.0);
                    if (s - to).abs() < 3.0 {
                        break;
                    }
                    let aim = c.spot(s + 6.0 * if back { -1.0 } else { 1.0 }, 2.5 * (n as f32 * 0.012).sin()) - flat(v.pos);
                    let turn = (v.ahead().perp_dot(aim.normalize_or(d)) * 3.0).clamp(-1.0, 1.0);
                    if n % 20 == 0 {
                        g.stream(usize::MAX);
                    }
                    g.step_world(&Input { drive: vec2(turn, 0.9), ..Default::default() });
                    let p = g.player.pos;
                    assert!(!c.rock(p + Vec3::Y * 1.2), "Welt {seed}: Kopf im Fels bei {p}");
                    n += 1;
                    assert!(n < 120 * 60, "Welt {seed}: bleibt bei {s:.0} von {to:.0} m hängen");
                }
            }
            g.things.leave(&g.world, &mut g.player);
            // Oben quer über den Tunnel laufen
            let s = (c.tunnel.0 + c.tunnel.1) / 2.0;
            let (a, d) = (c.spot(s, -6.5), c.at(s).1);
            let side = vec2(-d.y, d.x);
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (vec3(a.x, c.cover(a).unwrap().0, a.y), Vec3::ZERO);
            g.stream(usize::MAX);
            g.things.cows.clear();
            for _ in 0..120 * 2 {
                g.step_world(&Input { dir: side, ..Default::default() });
                if let Some((top, _)) = c.cover(flat(g.player.pos)) {
                    assert!((g.player.pos.y - top).abs() < 0.4, "Welt {seed}: bricht ein, {} statt {top}", g.player.pos.y);
                }
            }
            assert!((flat(g.player.pos) - a).dot(side) > 5.0, "Welt {seed}: kommt oben nicht voran, {:?}", g.player.state);
            // Auch Bälle liegen oben
            let top = vec3(a.x, c.cover(a).unwrap().0 + 1.5, a.y);
            g.things.balls.clear();
            g.things.add(crate::world::Spawn::Ball(top, crate::things::Kind::Soccer));
            (0..240).for_each(|_| g.step_world(&Input::default()));
            assert!(g.things.balls.iter().all(|b| b.pos.y > WATER + 2.0), "Welt {seed}: Ball fällt durch");
            // Wer im Tunnel schwimmt, bleibt zwischen den Wänden
            let q = c.at(s).0;
            g.player.enter(State::Swim);
            (g.player.pos, g.player.vel) = (vec3(q.x, WATER - 1.15, q.y), Vec3::ZERO);
            for k in 0..360 {
                g.step_world(&Input { dir: side, jump: k % 90 == 40, jump_held: k % 90 > 40, ..Default::default() });
                let (_, x) = c.locate(flat(g.player.pos)).unwrap();
                assert!(x.abs() < HALF && g.player.pos.y < WATER + HIGH - 1.0, "Welt {seed}: im Fels bei {}", g.player.pos);
            }
        }
        println!("{found} von 10 Welten mit Flusstunnel");
        assert!(found >= 4, "nur {found} Welten mit Flusstunnel");
    }
}
