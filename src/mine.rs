//! Zwergenmine mit der Stollenbahn, Wasserfall und das Tropfsteinlabyrinth dahinter.

use crate::den::Glow;
use crate::drive::{GATE_HALF, ROOM_DEEP};
use crate::game::{Bit, Bits, Camera, DT, Game, Pad};
use crate::grotto::{Exit, Rail, Under, crystals, lay, smooth, ties};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Gesture, Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::things::flat;
use crate::world::{World, hash};
use macroquad::math::{Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Ursprung von Labyrinth und Stollen, tief unter allem anderen.
const PIT: Vec3 = vec3(0.0, -500.0, 0.0);
const FINE: f32 = 2.0;
const G: f32 = 9.5;
const START: f32 = 4.0;
const SLOW: f32 = 6.0;
const FAST: f32 = 19.0;
/// Anschieben, bevor es bergab geht
const PUSH: f32 = 9.0;
/// Halbe Breite des Stollens, Boden unter der Schiene, Tiefe der Schächte
const WIDE: f32 = 2.3;
const LOW: f32 = 0.32;
const ABYSS: f32 = 13.0;

const ROCK: Vec3 = vec3(0.44, 0.37, 0.36);
const DRIP: Vec3 = vec3(0.66, 0.58, 0.48);
const TIMBER: Vec3 = vec3(0.46, 0.29, 0.15);
const WATERY: Vec3 = vec3(0.30, 0.62, 0.74);

/// Wie `world::unit`, mischt aber nach: auch aus den oberen Bits allein wird 0..1.
fn unit(h: u32) -> f32 {
    let h = h.wrapping_add(0x51).wrapping_mul(0x9E37_79B1);
    crate::world::unit(h ^ (h >> 15))
}

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

// ---------- Stollenbahn ----------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sight {
    /// Nische mit Zwergen auf dieser Seite
    Dwarfs(f32),
    /// Kein Boden: unten glüht es oder fließt Wasser
    Abyss(bool),
}

/// Stelle am Gleis: Anfang, Länge, was es zu sehen gibt.
type Stop = (f32, f32, Sight);

fn track() -> (Vec<Rail>, f32) {
    let mut pts = vec![
        vec3(0.0, 0.0, 0.0), vec3(0.0, -0.1, -7.0), vec3(1.0, -0.8, -14.0), vec3(7.0, -4.5, -25.0), vec3(18.0, -9.0, -33.0), vec3(30.0, -11.0, -42.0), vec3(33.0, -13.0, -57.0), vec3(24.0, -17.0, -69.0),
        vec3(9.0, -19.0, -75.0), vec3(-5.0, -18.0, -84.0), vec3(-9.0, -14.0, -98.0), vec3(-2.0, -12.5, -111.0), vec3(6.0, -17.0, -123.0), vec3(8.0, -26.0, -136.0), vec3(4.0, -31.0, -150.0),
    ];
    // Schneckengang: eine ganze Runde in die Tiefe
    let mid = vec3(-9.0, 0.0, -166.0);
    for k in 0..=9 {
        let a = k as f32 / 9.0 * TAU * 1.12;
        pts.push(mid + vec3(a.cos() * 12.0, -33.0 - 13.0 * k as f32 / 9.0, -a.sin() * 12.0));
    }
    pts.extend([
        vec3(-13.0, -47.5, -194.0), vec3(-26.0, -48.0, -204.0), vec3(-33.0, -47.0, -218.0), vec3(-27.0, -46.0, -233.0), vec3(-12.0, -48.0, -241.0), vec3(2.0, -53.0, -248.0), vec3(9.0, -58.0, -261.0),
        vec3(4.0, -60.0, -276.0), vec3(-9.0, -60.0, -285.0), vec3(-24.0, -58.0, -291.0), vec3(-31.0, -53.5, -304.0), vec3(-26.0, -49.0, -318.0), vec3(-18.0, -46.0, -331.0), vec3(-16.0, -45.0, -345.0),
    ]);
    let (mut rails, _) = lay(&pts, FINE, Some(PUSH), SLOW);
    // Im engen Stollen neigt sich die Lore nur halb so stark
    for r in &mut rails {
        let u = r.up + Vec3::Y * 0.9;
        r.up = (u - r.dir * u.dot(r.dir)).normalize();
    }
    (rails, PUSH)
}

/// Nischen und Schächte, wo das Gleis halbwegs eben liegt.
fn stops(rails: &[Rail]) -> Vec<Stop> {
    let len = rails.len() as f32 / FINE;
    let mut out: Vec<Stop> = Vec::new();
    let mut s = 14.0;
    while s < len - 26.0 {
        let k = out.len() as i32;
        let (long, tilt) = if k % 2 == 0 { (11.0, 0.30) } else { (17.0, 0.42) };
        let part = &rails[(s * FINE) as usize..((s + long) * FINE) as usize];
        // Kein Gleis darunter, sonst fiele der Schacht hinein
        let free = k % 2 == 0 || part.iter().all(|r| rails.iter().all(|q| q.at.y > r.at.y - 3.0 || flat(q.at - r.at).length() > 6.0));
        if part.iter().all(|r| r.dir.y.abs() < tilt) && free {
            out.push((s, long, if k % 2 == 0 {
                // Außen in der Kurve ist mehr zu sehen
                let bend = flat(part[0].dir).perp_dot(flat(part[part.len() - 1].dir));
                Sight::Dwarfs(if bend > 0.0 { 1.0 } else { -1.0 })
            } else {
                Sight::Abyss(k % 4 == 1)
            }));
            s += long + 5.0;
        } else {
            s += 2.0;
        }
    }
    out
}

fn bump(s: f32, q: &Stop, ramp: f32) -> f32 {
    smooth(q.0, q.0 + ramp, s) * (1.0 - smooth(q.0 + q.1 - ramp, q.0 + q.1, s))
}

/// Querschnitt des Stollens: Boden, Wände, Decke.
const RING: [(f32, f32); 13] = [(-1.0, 0.0), (-0.55, 0.0), (0.0, 0.0), (0.55, 0.0), (1.0, 0.0), (1.15, 1.0), (1.10, 2.0), (0.80, 3.0), (0.30, 3.6), (-0.30, 3.6), (-0.80, 3.0), (-1.10, 2.0), (-1.15, 1.0)];

/// Seite und „oben“ im Stollen, ungeneigt.
fn frame(r: &Rail) -> (Vec3, Vec3) {
    let side = Vec3::Y.cross(r.dir).normalize();
    (side, r.dir.cross(side))
}

fn shaft(rails: &[Rail], stops: &[Stop]) -> Model {
    let mut m = Model::default();
    let ring = |i: usize, k: usize| {
        let r = &rails[i];
        let s = i as f32 / FINE;
        let (side, v) = frame(r);
        let (mut x, mut y) = RING[k];
        let mut drop = 0.0;
        for q in stops {
            match q.2 {
                Sight::Dwarfs(d) if x * d > 0.0 => {
                    let b = bump(s, q, 3.0);
                    x += d * 1.35 * b * x.abs().min(1.0);
                    y *= 1.0 + 0.12 * b;
                }
                Sight::Abyss(_) if (1..=3).contains(&k) => {
                    let b = bump(s, q, 1.0);
                    x += x.signum() * 0.75 * b * (x != 0.0) as i32 as f32;
                    drop += ABYSS * b;
                }
                // Der ganze Stollen weitet sich, damit man hinuntersieht
                Sight::Abyss(_) => x *= 1.0 + 0.55 * bump(s, q, 1.0),
                _ => {}
            }
        }
        let rough = if k < 5 { 0.04 } else { 0.30 };
        let n = rough * (unit(hash(i as i32, k as i32, 61)) - 0.25);
        r.at + side * (x * WIDE + x.signum() * n) + v * (y - LOW + if k < 5 { 0.0 } else { n }) - Vec3::Y * drop
    };
    let n = RING.len();
    for i in (0..rails.len() - 2).step_by(2) {
        let s = i as f32 / FINE;
        let (_, v) = frame(&rails[i]);
        let mid = rails[i].at + v * 1.4;
        let deep = stops.iter().find(|q| matches!(q.2, Sight::Abyss(_)) && s > q.0 + 0.9 && s + 1.0 < q.0 + q.1 - 0.9);
        for k in 0..n {
            let c = [ring(i, k), ring(i, (k + 1) % n), ring(i + 2, (k + 1) % n), ring(i + 2, k)];
            let q = unit(hash(i as i32, k as i32, 63));
            let color = match deep {
                Some(q) if k == 1 || k == 2 => if q.2 == Sight::Abyss(true) { vec3(2.3, 0.85, 0.22) } else { vec3(0.20, 0.95, 1.25) },
                // Die Wände des Schachts glühen im Widerschein
                Some(q) if k == 0 || k == 3 => ROCK.lerp(if q.2 == Sight::Abyss(true) { vec3(1.3, 0.45, 0.16) } else { vec3(0.16, 0.62, 0.80) }, 0.55),
                _ if k < 4 => ROCK * vec3(0.95, 0.90, 0.85) * (0.75 + 0.2 * q),
                _ => ROCK * (0.72 + 0.42 * q),
            };
            // Die Rückseite liegt immer vom Gleis abgewandt
            let from = if deep.is_some() && (k == 0 || k == 3) { c[0] + (c[0] - rails[i].at) * vec3(3.0, 0.0, 3.0) } else { mid + ((c[0] + c[2]) / 2.0 - mid) * 6.0 };
            m.plate(c, from, color);
        }
        if s % 3.0 == 0.0 && hash(i as i32, 5, 65) % 3 == 0 {
            // Edelsteine in den Wänden
            let k = 5 + hash(i as i32, 6, 65) as usize % 8;
            let at = ring(i, k);
            crystals(&mut m, at, (mid - at).normalize(), hash(i as i32, 7, 65) as i32 & 3, 0.55);
        }
        let clear = stops.iter().all(|q| s < q.0 - 0.6 || s > q.0 + q.1 + 0.6);
        if i % 14 == 8 && clear {
            // Türstock, an jedem zweiten hängt eine Laterne
            let r = &rails[i];
            let (side, v) = frame(r);
            let p = |x: f32, y: f32| r.at + side * x + v * (y - LOW);
            for x in [-1.0, 1.0] {
                m.rod(p(x * 2.25, -0.1), p(x * 1.95, 2.75), 0.15, 0.13, 6, TIMBER, 0.4);
            }
            m.rod(p(-2.25, 2.85), p(2.25, 2.85), 0.16, 0.16, 6, TIMBER * 1.1, 0.4);
            if i % 28 == 8 {
                m.block(p(1.45, 2.40), side * 0.09, v * 0.13, r.dir * 0.09, vec3(2.9, 2.1, 0.9));
                m.block(p(1.45, 2.56), side * 0.13, v * 0.03, r.dir * 0.13, vec3(0.22, 0.22, 0.26));
            }
        }
    }
    // Am Anfang ist Schluss
    let r = &rails[0];
    m.plate([ring(0, 0), ring(0, 4), ring(0, 7), ring(0, 10)], r.at - r.dir * 3.0, ROCK * 0.6);
    for (q, d) in stops.iter().filter_map(|q| if let Sight::Dwarfs(d) = q.2 { Some((q, d)) } else { None }) {
        // Goldader und Edelsteine hinten in der Nische, davor ein Haufen Beute
        let i = ((q.0 + q.1 / 2.0) * FINE) as usize;
        let (side, v) = frame(&rails[i]);
        let p = |x: f32, y: f32, z: f32| rails[i].at + side * (d * x) + v * (y - LOW) + rails[i].dir * z;
        for k in 0..26 {
            let h = hash(k, i as i32, 67);
            let (a, b, c) = (unit(h), unit(h >> 8), unit(h >> 16));
            let r = 0.07 + 0.13 * c;
            m.blob(p(WIDE * 2.38, 0.4 + 2.0 * a, (b * 2.0 - 1.0) * 2.6), vec3(r, r, r), 0.3, 1, true, vec3(1.9, 1.35, 0.30), 0.0, k);
        }
        for (k, z) in [-2.3, 0.2, 2.4].into_iter().enumerate() {
            crystals(&mut m, p(WIDE * 2.2, 0.0, z), (v - side * d * 0.4).normalize(), k as i32, 0.95);
        }
        for k in 0..14 {
            let h = hash(k, i as i32, 69);
            let r = 0.09 + 0.06 * unit(h >> 16);
            m.blob(p(3.0 + 0.45 * unit(h), 0.05 + 0.18 * unit(h >> 4), 1.0 + 0.6 * unit(h >> 9)), vec3(r, r, r), 0.25, 1, true, if k % 3 == 0 { vec3(0.5, 2.2, 2.4) } else { vec3(1.8, 1.3, 0.3) }, 0.0, k);
        }
        m.block(p(2.7, 0.9, -2.0), side * 0.07, v * 0.10, rails[i].dir * 0.07, vec3(2.9, 2.1, 0.9));
        m.rod(p(2.7, 0.0, -2.0), p(2.7, 0.8, -2.0), 0.04, 0.04, 5, TIMBER, 0.0);
    }
    m
}

/// Zwerge in den Nischen: Fuß, Blickrichtung, Farbe, ob er winkt.
fn miners(rails: &[Rail], stops: &[Stop]) -> Vec<(f32, Vec3, Vec3, bool, bool)> {
    let mut out = Vec::new();
    for (n, q) in stops.iter().filter(|q| matches!(q.2, Sight::Dwarfs(_))).enumerate() {
        let Sight::Dwarfs(d) = q.2 else { continue };
        for (k, z) in [-1.2, 1.7].into_iter().enumerate() {
            let s = q.0 + q.1 / 2.0 + z;
            let r = &rails[(s * FINE) as usize];
            let (side, v) = frame(r);
            // Jeder dritte legt die Hacke weg und winkt
            let wave = (n * 2 + k) % 3 == 1;
            let look = if wave { -side * d - r.dir * 0.5 } else { side * d + r.dir * 0.25 };
            out.push((s, r.at + side * (d * if wave { 3.3 } else { 4.2 }) - v * LOW, look, k == 0, wave));
        }
    }
    out
}

/// Ein Zwerg samt Arm und Hacke. `t`: Takt der Arbeit.
fn dwarf(out: &mut Vec<(Item, Mat4)>, at: Vec3, look: Vec3, red: bool, wave: bool, t: f32) {
    let turn = Quat::from_rotation_y(look.x.atan2(look.z));
    let bob = if wave { 0.04 * (t * 9.0).sin().abs() } else { 0.0 };
    let base = Mat4::from_rotation_translation(turn, at + Vec3::Y * bob);
    out.push((if red { Item::Dwarf } else { Item::DwarfGreen }, base));
    if wave {
        let a = Quat::from_rotation_z(0.35 * (t * 9.0).sin());
        out.push((Item::DwarfHand, base * Mat4::from_rotation_translation(a, vec3(0.24, 0.62, 0.0))));
    } else {
        // Langsam ausholen, schnell zuschlagen
        let u = (t / SWING).rem_euclid(1.0);
        let a = if u < HIT - 0.12 { -2.0 * smooth(0.0, HIT - 0.12, u) } else { -2.0 + 2.25 * smooth(HIT - 0.12, HIT, u) - 0.25 * smooth(HIT, 1.0, u) };
        out.push((Item::DwarfPick, base * Mat4::from_rotation_translation(Quat::from_rotation_x(a), vec3(0.0, 0.62, 0.10))));
    }
}

const SWING: f32 = 1.5;
const HIT: f32 = 0.72;

/// Trifft die Hacke genau in diesem Schritt?
fn strikes(t: f32) -> bool {
    let u = |t: f32| (t / SWING).rem_euclid(1.0);
    u(t) >= HIT && u(t - DT) < HIT
}

// ---------- Labyrinth ----------

const SIDE: i32 = 5;
const GAP: f32 = 8.5;
const POOL: f32 = 2.6;

/// Gang oder Kammer: Strecke, Halbmesser, Höhe.
#[derive(Clone, Copy)]
struct Tube {
    a: Vec2,
    b: Vec2,
    r: f32,
    h: f32,
}

impl Tube {
    fn away(&self, p: Vec2) -> f32 {
        let d = self.b - self.a;
        let k = if d.length_squared() < 1e-4 { 0.0 } else { ((p - self.a).dot(d) / d.length_squared()).clamp(0.0, 1.0) };
        p.distance(self.a + d * k)
    }
}

pub struct Maze {
    seed: u32,
    cells: Vec<Vec2>,
    tubes: Vec<Tube>,
    /// Stalagmiten: Ort, Halbmesser, Höhe
    stones: Vec<(Vec2, f32, f32)>,
    pond: usize,
    /// Kammern am Ende von Sackgassen, mit der Richtung hinein
    cart: (usize, Vec2),
    chest: (usize, Vec2),
    dwarfs: Vec<(usize, Vec2)>,
    /// Wege ans Tageslicht: Ort, Richtung, Ziel
    gates: Vec<(Vec2, Vec2, Exit)>,
}

impl Maze {
    pub fn new(seed: u32) -> Self {
        (0..).find_map(|salt| Self::grow(seed, salt)).expect("Labyrinth")
    }

    fn grow(seed: u32, salt: i32) -> Option<Self> {
        let r = |a: i32, b: i32| hash(a, b, seed ^ (salt as u32 * 7919) ^ 0x51);
        let n = (SIDE * SIDE) as usize;
        let cells: Vec<Vec2> = (0..n as i32).map(|k| {
            let q = r(k, 1);
            vec2((k % SIDE - SIDE / 2) as f32, (k / SIDE) as f32) * GAP + (vec2(unit(q), unit(q >> 9)) * 2.0 - 1.0) * 0.9
        }).collect();
        let (start, pond) = ((SIDE / 2) as usize, (SIDE * (SIDE / 2) + SIDE / 2) as usize);
        let next = |k: usize| {
            let (x, y) = (k as i32 % SIDE, k as i32 / SIDE);
            [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().map(move |(a, b)| (x + a, y + b)).filter(|(x, y)| (0..SIDE).contains(x) && (0..SIDE).contains(y)).map(|(x, y)| (y * SIDE + x) as usize)
        };
        // Zufällig wachsender Baum: viele Abzweige, viele Sackgassen
        let mut far = vec![usize::MAX; n];
        far[start] = 0;
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        while pairs.len() < n - 1 {
            let open: Vec<(usize, usize)> = (0..n).filter(|k| far[*k] != usize::MAX).flat_map(|k| next(k).map(move |q| (k, q))).filter(|(_, q)| far[*q] == usize::MAX).collect();
            let (a, b) = open[r(pairs.len() as i32, 2) as usize % open.len()];
            far[b] = far[a] + 1;
            pairs.push((a, b));
        }
        let degree = |pairs: &[(usize, usize)], k: usize| pairs.iter().filter(|(a, b)| *a == k || *b == k).count();
        let mut ends: Vec<usize> = (0..n).filter(|k| *k != start && *k != pond && degree(&pairs, *k) == 1).collect();
        ends.sort_by_key(|k| (std::cmp::Reverse(far[*k]), *k));
        if ends.len() < 7 || degree(&pairs, pond) < 2 || far[ends[3]] < 4 {
            return None;
        }
        // Zwei Querverbindungen machen Rundwege, die in die Irre führen
        let mut extra = 0;
        for k in 0..60 {
            let a = r(k, 3) as usize % n;
            let b = next(a).nth(r(k, 4) as usize % next(a).count()).unwrap();
            if extra < 2 && !ends.contains(&a) && !ends.contains(&b) && !pairs.iter().any(|q| *q == (a, b) || *q == (b, a)) {
                pairs.push((a, b));
                extra += 1;
            }
        }
        let links: Vec<(usize, usize, Vec2)> = pairs.iter().enumerate().map(|(k, (a, b))| {
            let d = cells[*b] - cells[*a];
            (*a, *b, (cells[*a] + cells[*b]) / 2.0 + d.perp() * 0.16 * (unit(r(k as i32, 5)) * 2.0 - 1.0))
        }).collect();
        let mut tubes: Vec<Tube> = cells.iter().enumerate().map(|(k, c)| {
            let u = unit(r(k as i32, 6));
            let (r, h) = if k == pond { (4.9, 6.2) } else if ends.contains(&k) { (2.4, 3.4) } else if u > 0.72 { (2.9, 4.8) } else { (1.75, 3.1) };
            Tube { a: *c, b: *c, r, h }
        }).collect();
        for (k, (a, b, mid)) in links.iter().enumerate() {
            let r = 1.25 + 0.25 * unit(r(k as i32, 7));
            tubes.extend([(cells[*a], *mid), (*mid, cells[*b])].map(|(a, b)| Tube { a, b, r, h: 2.8 }));
        }
        // Stumpf in den freien Fels: dorthin, wo am meisten Platz ist
        let stub = |k: usize, tubes: &[Tube]| {
            let c = cells[k];
            (0..24).map(|i| Vec2::from_angle(i as f32 / 24.0 * TAU)).max_by(|a, b| {
                let room = |d: &Vec2| tubes.iter().filter(|t| t.a != c && t.b != c).map(|t| t.away(c + *d * 4.6) - t.r).fold(99.0, f32::min);
                room(a).total_cmp(&room(b))
            }).unwrap()
        };
        let mut gates = Vec::new();
        for (k, exit) in [(start, Exit::Falls), (ends[1], Exit::Top), (ends[3], Exit::Gallery)] {
            let d = stub(k, &tubes);
            let r = tubes[k].r;
            let at = cells[k] + d * (r + 2.0);
            tubes.push(Tube { a: cells[k], b: at, r: 1.25, h: 2.8 });
            gates.push((at, d, exit));
        }
        let (cart, chest) = (stub(ends[0], &tubes), stub(ends[2], &tubes));
        tubes.push(Tube { a: cells[ends[0]], b: cells[ends[0]] + cart * 4.2, r: 1.25, h: 2.8 });
        let dwarfs = ends[4..].iter().take(2).map(|k| (*k, stub(*k, &tubes))).collect();
        let mut m = Maze { seed: seed ^ salt as u32, cells, tubes, stones: Vec::new(), pond, cart: (ends[0], cart), chest: (ends[2], chest), dwarfs, gates };
        m.stones = m.drip();
        Some(m)
    }

    /// Abstand zur Wand, außerhalb negativ.
    fn depth(&self, p: Vec2) -> f32 {
        self.tubes.iter().map(|t| t.r - t.away(p)).fold(f32::MIN, f32::max)
    }

    fn high(&self, p: Vec2) -> f32 {
        self.tubes.iter().map(|t| t.h * ((t.r - t.away(p)) / 1.15).clamp(0.0, 1.0).sqrt()).fold(0.0, f32::max)
    }

    /// Richtung von der Wand weg.
    fn inward(&self, p: Vec2) -> Vec2 {
        const E: f32 = 0.05;
        let d = |x: f32, y: f32| self.depth(p + vec2(x, y));
        vec2(d(E, 0.0) - d(-E, 0.0), d(0.0, E) - d(0.0, -E)).normalize_or_zero()
    }

    fn bounds(&self) -> (Vec2, Vec2) {
        self.tubes.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), t| (l.min(t.a.min(t.b) - t.r - 1.0), h.max(t.a.max(t.b) + t.r + 1.0)))
    }

    fn cart_at(&self) -> Vec2 {
        self.cells[self.cart.0] + self.cart.1 * 1.0
    }

    fn chest_at(&self) -> Vec2 {
        self.cells[self.chest.0] + self.chest.1 * 1.5
    }

    fn dwarf_at(&self, k: usize) -> Vec2 {
        let (c, d) = self.dwarfs[k];
        self.cells[c] + d * 1.55
    }

    /// Stalagmiten am Rand der Gänge, nie im Weg.
    fn drip(&self) -> Vec<(Vec2, f32, f32)> {
        let (lo, hi) = self.bounds();
        let mut out = Vec::new();
        let busy: Vec<Vec2> = self.gates.iter().map(|g| g.0).chain([self.cart_at(), self.cart_at() + self.cart.1 * 2.5, self.chest_at()]).chain((0..self.dwarfs.len()).map(|k| self.dwarf_at(k))).collect();
        let n = ((hi - lo) / 0.8).as_ivec2();
        for (i, j) in (0..n.x).flat_map(|i| (0..n.y).map(move |j| (i, j))) {
            let q = hash(i, j, self.seed ^ 0x77);
            let p = lo + (vec2(i as f32, j as f32) + vec2(unit(q), unit(q >> 7))) * 0.8;
            let d = self.depth(p);
            if (0.12..0.48).contains(&d) && q >> 20 & 3 == 0 && busy.iter().all(|b| b.distance(p) > 1.7) {
                out.push((p, 0.12 + 0.12 * unit(q >> 12), 0.35 + 1.1 * unit(q >> 15)));
            }
        }
        out
    }

    fn models(&self) -> [Model; 3] {
        const STEP: f32 = 0.5;
        let (mut m, mut lights) = (Model::default(), Model::default());
        let (lo, hi) = self.bounds();
        let n = ((hi - lo) / STEP).as_ivec2();
        let w = (n.x + 1) as usize;
        // Gitterpunkte dicht vor der Wand rücken genau auf sie
        let grid: Vec<(Vec3, Vec3, f32)> = (0..=n.y).flat_map(|j| (0..=n.x).map(move |i| (i, j))).map(|(i, j)| {
            let p = lo + vec2(i as f32, j as f32) * STEP;
            let d = self.depth(p);
            let q = if d < 0.0 && d > -0.8 { p + self.inward(p) * -d } else { p };
            let bump = unit(hash(i, j, self.seed ^ 3));
            let up = if d <= 0.0 { 0.0 } else { self.high(p) + 0.45 * bump * d.min(1.0) };
            (up3(q, 0.05 * bump * (d > 0.0) as i32 as f32), up3(q, up), d)
        }).collect();
        for (i, j) in (0..n.x).flat_map(|i| (0..n.y).map(move |j| (i, j))) {
            let k = j as usize * w + i as usize;
            let c = [k, k + 1, k + 1 + w, k + w].map(|k| grid[k]);
            if c.iter().all(|c| c.2 <= 0.0) {
                continue;
            }
            let q = hash(i, j, self.seed ^ 5);
            let u = unit(q);
            let floor = c.map(|c| c.0);
            let roof = c.map(|c| c.1);
            let mid = (roof[0] + roof[2]) / 2.0;
            m.plate(floor, floor[0] - Vec3::Y * 3.0, vec3(0.42, 0.36, 0.32) * (0.80 + 0.25 * u));
            let band = 0.88 + 0.12 * (mid.y * 3.1).sin();
            let tint = vec3(0.60, 0.50, 0.42).lerp(vec3(0.40, 0.46, 0.52), smooth(1.0, 4.5, mid.y));
            let inner = self.inward(vec2(mid.x, mid.z));
            m.plate(roof, mid + vec3(-inner.x, 1.2, -inner.y) * 3.0, tint * band * (0.78 + 0.32 * u));
            let d = c.iter().map(|c| c.2).sum::<f32>() / 4.0;
            if d > 0.35 && (q >> 9).is_multiple_of(5) {
                // Stalaktiten: über den Köpfen kurz, am Rand lang
                let room = mid.y - if d < 0.6 { 1.6 } else { 2.15 };
                let l = room.min(0.3 + 2.2 * unit(q >> 14));
                if l > 0.15 {
                    m.rod(mid + Vec3::Y * 0.3, mid - Vec3::Y * l, 0.09 + 0.07 * l, 0.015, 6, DRIP * (0.8 + 0.3 * u), 0.5);
                }
            }
            if d < 0.35 && (q >> 5).is_multiple_of(41) {
                let at = self.inward(vec2(mid.x, mid.z));
                crystals(&mut lights, vec3(mid.x, 0.05 + mid.y * 0.4 * u, mid.z), (up3(at, 0.6)).normalize(), (q >> 24) as i32 & 3, 0.7 + 0.4 * u);
            }
        }
        for (k, (p, r, h)) in self.stones.iter().enumerate() {
            let c = DRIP * (0.8 + 0.3 * unit(hash(k as i32, 1, 9)));
            m.rod(up3(*p, -0.1), up3(*p, *h), *r, 0.03, 7, c, 0.5);
            m.blob(up3(*p, 0.02), vec3(r * 1.6, 0.10, r * 1.6), 0.2, 1, true, c * 0.9, 0.5, k as i32);
        }
        let pond = self.cells[self.pond];
        for k in 0..20 {
            // Steine am Ufer, darin leuchtet es schwach herauf
            let a = k as f32 / 20.0 * TAU;
            let r = 0.24 + 0.14 * unit(hash(k, 2, self.seed));
            m.blob(up3(pond + Vec2::from_angle(a) * (POOL + 0.1), 0.04), vec3(r, r * 0.7, r), 0.25, 1, true, DRIP * 0.85, 0.6, k);
        }
        for k in 0..5 {
            crystals(&mut lights, up3(pond + Vec2::from_angle(k as f32 * 1.26) * (POOL + 0.75), 0.0), vec3(0.0, 1.0, 0.0), if k % 2 == 0 { 0 } else { 3 }, 0.45);
        }
        // Gleisstück unter der Lore, das im dunklen Stollen verschwindet
        let (c, d) = (self.cells[self.cart.0], self.cart.1);
        let side = up3(d.perp(), 0.0);
        for s in [-0.42, 0.42] {
            m.rod(up3(c, 0.12) + side * s, up3(c + d * 4.6, 0.12) + side * s, 0.045, 0.045, 4, crate::models::STEEL, 0.0);
        }
        for k in 0..8 {
            m.block(up3(c + d * (0.1 + 0.6 * k as f32), 0.06), side * 0.62, Vec3::Y * 0.05, up3(d, 0.0) * 0.11, TIMBER);
        }
        m.disc(up3(c + d * 4.4, 1.2), -up3(d, 0.0), 1.7, 16, vec3(0.02, 0.02, 0.03), 0.0);
        let post = c - d * 0.4 + d.perp() * 1.5;
        m.rod(up3(post, 0.0), up3(post, 1.7), 0.05, 0.05, 5, TIMBER, 0.2);
        lights.cuboid(up3(post, 1.82), vec3(0.11, 0.14, 0.11), vec3(2.9, 2.1, 0.9));
        for k in 0..self.dwarfs.len() {
            let (c, d) = self.dwarfs[k];
            for i in 0..16 {
                let h = hash(i, k as i32, 71);
                let at = self.cells[c] + d * 2.25 + d.perp() * (unit(h) * 2.0 - 1.0) * 0.8;
                let r = 0.06 + 0.10 * unit(h >> 16);
                lights.blob(up3(at, 0.3 + 1.5 * unit(h >> 8)), Vec3::splat(r), 0.3, 1, true, if i % 4 == 0 { vec3(0.5, 2.3, 2.5) } else { vec3(1.9, 1.35, 0.3) }, 0.0, i);
            }
        }
        let mut water = Model::default();
        water.disc(up3(pond, 0.0), Vec3::Y, POOL + 0.15, 22, vec3(0.14, 0.52, 0.60), 0.0);
        [m, lights, water]
    }
}

// ---------- Unter Tage ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Walk,
    Ride { s: f32, v: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Cart,
    Chest,
}

pub struct Mine {
    pub phase: Phase,
    pub maze: Maze,
    rails: Vec<Rail>,
    top: f32,
    stops: Vec<Stop>,
    miners: Vec<(f32, Vec3, Vec3, bool, bool)>,
    held: bool,
    now: Option<Spot>,
    lid: f32,
    open: bool,
    up: Vec3,
    tick: i32,
    clock: f32,
    greeted: bool,
}

impl Mine {
    /// `ride`: gleich in der Lore, sonst am Eingang hinter dem Wasserfall.
    pub fn new(seed: u32, p: &mut Player, cam: &mut Camera, open: bool, ride: bool) -> Self {
        let (rails, top) = track();
        let stops = stops(&rails);
        let miners = miners(&rails, &stops);
        let mut m = Mine { phase: Phase::Walk, maze: Maze::new(seed), rails, top, stops, miners, held: true, now: None, lid: open as i32 as f32, open, up: Vec3::Y, tick: 0, clock: 0.0, greeted: false };
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.vel) = (None, 0.0, false, false, false, Vec3::ZERO);
        if ride {
            m.sit(p, cam);
        } else {
            let (at, d, _) = m.maze.gates[0];
            p.enter(State::Ground);
            (p.pos, p.face) = (PIT + up3(at - d * 1.6, 0.0), -d);
            m.behind(p, cam);
        }
        m
    }

    fn behind(&self, p: &Player, cam: &mut Camera) {
        (cam.yaw, cam.pitch) = (p.face.x.atan2(-p.face.y), 0.24);
        cam.focus = p.pos + Vec3::Y * 1.2;
        cam.eye = cam.focus - up3(p.face, -0.3) * 1.2;
    }

    pub fn sit(&mut self, p: &mut Player, cam: &mut Camera) {
        self.phase = Phase::Ride { s: 5.0, v: 0.5 };
        p.enter(State::Tour);
        p.tour = Some(Tour::Cart);
        let (at, d, _) = self.rail(1.2);
        (cam.eye, cam.focus) = (PIT + at + Vec3::Y * 1.7, PIT + at + d * 6.0);
        self.up = Vec3::Y;
    }

    /// Für Prüfbilder: stellt die Figur vor eine Sehenswürdigkeit.
    pub fn visit(&self, name: &str, p: &mut Player, cam: &mut Camera) {
        let m = &self.maze;
        let (at, face) = match name {
            "mazepond" => { let c = m.cells[m.pond]; (c + Vec2::Y * (POOL + 0.8), -Vec2::Y) }
            "mazecart" => (m.cells[m.cart.0] - m.cart.1 * 0.9, m.cart.1),
            "mazedwarf" => (m.cells[m.dwarfs[0].0] + m.dwarfs[0].1.perp() * 0.9, m.dwarfs[0].1),
            "mazechest" => (m.cells[m.chest.0] + m.chest.1 * 0.3 + m.chest.1.perp() * 0.8, m.chest.1),
            _ => return,
        };
        (p.pos, p.face) = (PIT + up3(at, 0.0), face);
        self.behind(p, cam);
    }

    fn rail(&self, s: f32) -> (Vec3, Vec3, Vec3) {
        crate::grotto::rail(&self.rails, s, FINE)
    }

    fn length(&self) -> f32 {
        (self.rails.len() - 1) as f32 / FINE
    }

    fn walk(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad, press: bool) -> Option<Exit> {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let want = dir * if pad.run { 5.0 } else { 2.6 };
        let v = flat(p.vel);
        let v = v + (want - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - PIT);
        let mut q = old + v * DT;
        let pond = self.maze.cells[self.maze.pond];
        for (at, r) in self.maze.stones.iter().map(|k| (k.0, k.1)).chain([(pond, POOL + 0.1), (self.maze.cart_at(), 0.75), (self.maze.chest_at(), 0.45)]).chain((0..self.maze.dwarfs.len()).map(|k| (self.maze.dwarf_at(k), 0.35))) {
            let d = q - at;
            if d.length() < r + 0.28 {
                q = at + d.normalize_or(Vec2::X) * (r + 0.28);
            }
        }
        for _ in 0..3 {
            let d = self.maze.depth(q);
            if d < 0.42 {
                q += self.maze.inward(q) * (0.42 - d);
            }
        }
        p.pos = PIT + up3(q, 0.0);
        p.vel = up3(q - old, 0.0) / DT;
        p.anim += (q - old).length();
        let near = |at: Vec2, r: f32| at.distance(q) < r;
        self.now = if near(self.maze.cart_at(), 1.9) { Some(Spot::Cart) } else if !self.open && near(self.maze.chest_at(), 1.7) { Some(Spot::Chest) } else { None };
        if !s.olms && near(pond, POOL + 1.7) {
            s.olms = true;
            s.points += 15;
            s.noises.push(Noise::Found);
            s.message = Some(("GROTTENOLME! SIE HABEN NOCH NIE LICHT GESEHEN. +15".to_string(), 3.6));
        }
        for k in 0..self.maze.dwarfs.len() {
            let at = self.maze.dwarf_at(k);
            let t = self.clock + k as f32 * 0.6;
            if strikes(t) && near(at, 9.0) {
                s.noises.push(Noise::Crack);
                sparks(bits, PIT + up3(at + self.maze.dwarfs[k].1 * 0.6, 0.7), self.tick);
            }
            if !self.greeted && near(at, 2.4) {
                self.greeted = true;
                s.message = Some(("GLÜCK AUF, FREMDER!".to_string(), 2.4));
            }
        }
        if self.tick % 50 == 0 {
            // Irgendwo tropft es immer von der Decke
            let h = hash(self.tick, 3, 5);
            let at = q + (vec2(unit(h), unit(h >> 9)) * 2.0 - 1.0) * 4.0;
            if self.maze.depth(at) > 0.4 {
                bits.push(Bit { pos: PIT + up3(at, self.maze.high(at) - 0.4), vel: Vec3::ZERO, life: 0.8, kind: Bits::Drop });
            }
        }
        if press {
            match self.now {
                Some(Spot::Cart) => {
                    self.sit(p, cam);
                    s.noises.push(Noise::Clang);
                    s.message = Some(("FESTHALTEN!".to_string(), 2.0));
                    return None;
                }
                Some(Spot::Chest) => {
                    self.open = true;
                    s.hoard = true;
                    s.coins += 5;
                    s.points += 50;
                    s.noises.push(Noise::Found);
                    s.message = Some(("EIN SCHATZ! FÜNF GOLDMÜNZEN! +50".to_string(), 3.2));
                }
                None => {}
            }
        }
        // In den engen Gängen schwenkt die Kamera von selbst hinter die Figur
        if pad.look.length() < 0.05 && p.speed() > 0.8 {
            let turn = (p.face.x.atan2(-p.face.y) - cam.yaw + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            // Wer auf die Kamera zuläuft, soll nicht im Kreis laufen
            cam.yaw += turn * (1.0 - smooth(1.7, 2.6, turn.abs())) * 1.9 * DT;
        }
        let want = p.pos + Vec3::Y * 1.2;
        cam.focus += (want - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let back = -vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos());
        let mut free = 0.5;
        for k in 1..=16 {
            let l = 0.5 + 3.1 * k as f32 / 16.0;
            let e = cam.focus + back * l - PIT;
            let g = vec2(e.x, e.z);
            if self.maze.depth(g) < 0.32 || e.y > self.maze.high(g) - 0.30 || e.y < 0.25 {
                break;
            }
            free = l;
        }
        let dist = cam.eye.distance(cam.focus);
        let dist = dist + (free - dist) * (1.0 - (-(if free < dist { 24.0 } else { 3.0 }) * DT).exp());
        cam.eye = cam.focus + back * dist.min(free + 0.15);
        // Wer im Licht steht, ist draußen
        self.maze.gates.iter().find(|g| (q - g.0).dot(g.1) > -0.75 && g.0.distance(q) < 1.6).map(|g| g.2)
    }

    fn ride(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, way: f32, v: f32) -> Option<Exit> {
        let (_, d, _) = self.rail(way);
        let slow = way < self.top;
        let v = if slow { v + (START - v) * (1.5 * DT) } else { v + (-d.y * G - 0.0035 * v * v) * DT };
        let v = v.clamp(if slow { 0.3 } else { v.min(SLOW).max(START) }, FAST);
        // Bergauf hilft ein Zugseil nach
        let v = if !slow && v < SLOW { v + 3.0 * DT } else { v };
        let next = way + v * DT;
        let (at, d, up) = self.rail(next);
        p.pos = PIT + at + up * 0.18;
        p.vel = d * v;
        p.face = flat(d).normalize_or(p.face);
        p.tilt = Quat::from_mat3(&Mat3::from_cols(up.cross(d), up, d)) * Quat::from_rotation_y(crate::drive::yaw_of(p.face)).inverse();
        p.anim += DT;
        if (next / 6.0) as i32 != (way / 6.0) as i32 {
            s.noises.push(Noise::Clang);
        }
        if v > 12.0 && self.tick % 3 == 0 {
            let side = up.cross(d) * if self.tick % 2 == 0 { 0.4 } else { -0.4 };
            bits.push(Bit { pos: PIT + at + side, vel: -d * 2.0 + Vec3::Y, life: 0.35, kind: Bits::Spark });
        }
        let passed = |s: f32| (way..next).contains(&s);
        if passed(self.top) {
            s.noises.push(Noise::Whistle);
            s.message = Some(("UUUUND LOS!".to_string(), 1.6));
        }
        if let Some((k, q)) = self.stops.iter().enumerate().find(|(_, q)| passed(q.0 - v * 0.5)) {
            match q.2 {
                Sight::Abyss(_) if k < 4 => s.message = Some((if k == 1 { "HILFE, DA IST KEIN BODEN!" } else { "NICHT HINUNTERSCHAUEN!" }.to_string(), 1.8)),
                Sight::Dwarfs(_) if k == 0 => s.message = Some(("GLÜCK AUF! ZWERGE BEI DER ARBEIT.".to_string(), 2.0)),
                _ => {}
            }
        }
        for (k, (way, at, look, _, wave)) in self.miners.iter().enumerate() {
            if !wave && (way - next).abs() < 16.0 && strikes(self.clock + k as f32 * 0.4) {
                s.noises.push(Noise::Crack);
                sparks(bits, PIT + *at + *look * 0.6 + Vec3::Y * 0.7, self.tick);
            }
        }
        self.phase = Phase::Ride { s: next, v };
        // Dicht hinter der Lore, damit die Kamera im Stollen bleibt
        let soft = 1.0 - (-7.0 * DT).exp();
        self.up = (self.up + (up.lerp(Vec3::Y, 0.35) - self.up) * soft).normalize_or(up);
        let (back, _, bu) = self.rail((next - 3.6).max(0.6));
        cam.eye = PIT + back + bu * 1.75;
        let (front, ..) = self.rail(next + 3.0);
        cam.focus = PIT + front + up * 0.9;
        cam.fov = 1.10 + 0.22 * smooth(8.0, FAST, v);
        cam.yaw = p.face.x.atan2(-p.face.y);
        if next >= self.length() - 1.5 {
            s.mined += 1;
            s.points += 40;
            return Some(Exit::Burst);
        }
        None
    }
}

fn sparks(bits: &mut Vec<Bit>, at: Vec3, tick: i32) {
    for k in 0..5 {
        let h = hash(tick, k, 17);
        bits.push(Bit { pos: at, vel: vec3(unit(h) * 2.0 - 1.0, 1.0 + unit(h >> 8), unit(h >> 16) * 2.0 - 1.0) * 1.6, life: 0.4, kind: Bits::Spark });
    }
}

impl Under for Mine {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.tick += 1;
        self.clock += DT;
        p.gesture = Gesture::None;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        self.lid += (self.open as i32 as f32 - self.lid).clamp(-2.0 * DT, 2.0 * DT);
        let press = pad.act && !self.held;
        self.held = pad.act;
        self.now = None;
        p.lean = Vec2::ZERO;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.5, 0.9);
        cam.fov = 1.05;
        match self.phase {
            Phase::Walk => {
                self.up = Vec3::Y;
                self.walk(p, s, cam, bits, pad, press)
            }
            Phase::Ride { s: way, v } => self.ride(p, s, cam, bits, way, v),
        }
    }

    fn up(&self) -> Vec3 {
        self.up
    }

    fn offer(&self) -> &'static str {
        match self.now {
            Some(Spot::Cart) => "IN DIE LORE STEIGEN",
            Some(Spot::Chest) => "TRUHE ÖFFNEN",
            None => "",
        }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        match self.phase {
            Phase::Walk => (0.52, vec3(0.32, 0.34, 0.36)),
            _ => (0.50, vec3(0.44, 0.31, 0.20)),
        }
    }

    fn mark(&self) -> Option<Vec3> {
        Some(PIT + match self.now? {
            Spot::Cart => up3(self.maze.cart_at(), 1.6),
            Spot::Chest => up3(self.maze.chest_at(), 1.2),
        })
    }

    fn shadow(&self) -> Option<f32> {
        (self.phase == Phase::Walk).then_some(PIT.y + 0.07)
    }

    fn frames(&self, time: f32) -> Vec<(usize, Mat4)> {
        let at = |v: Vec3| Mat4::from_translation(PIT + v);
        let turn = |d: Vec2| Mat4::from_rotation_y(crate::drive::yaw_of(d));
        if let Phase::Ride { s, .. } = self.phase {
            let mut out = vec![(3, at(Vec3::ZERO)), (4, at(Vec3::ZERO))];
            for back in [0.0, 1.75] {
                let (p, d, u) = self.rail((s - back).max(0.2));
                out.push((5, Mat4::from_translation(PIT + p) * Mat4::from_mat3(Mat3::from_cols(u.cross(d), u, d))));
            }
            return out;
        }
        let m = &self.maze;
        // Der Truhendeckel klappt zur Wand hin auf
        let chest = at(up3(m.chest_at(), 0.0)) * turn(m.chest.1.perp());
        vec![
            (0, at(Vec3::ZERO)), (1, at(Vec3::ZERO)), (2, at(Vec3::Y * (0.10 + 0.012 * (time * 1.4).sin()))),
            (5, at(up3(m.cart_at(), 0.12)) * turn(m.cart.1)),
            (6, chest), (7, chest * Mat4::from_translation(vec3(-0.30, 0.45, 0.0)) * Mat4::from_rotation_z(1.7 * self.lid)),
        ]
    }

    fn extras(&self, _: f32) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        if let Phase::Ride { s, .. } = self.phase {
            for (k, (way, at, look, red, wave)) in self.miners.iter().enumerate() {
                if (way - s).abs() < 70.0 {
                    dwarf(&mut out, PIT + *at, *look, *red, *wave, self.clock + k as f32 * 0.4);
                }
            }
            return out;
        }
        for k in 0..self.maze.dwarfs.len() {
            dwarf(&mut out, PIT + up3(self.maze.dwarf_at(k), 0.0), up3(self.maze.dwarfs[k].1, 0.0), k == 0, false, self.clock + k as f32 * 0.6);
        }
        // Olme ziehen langsam schlängelnd ihre Runden
        let pond = self.maze.cells[self.maze.pond];
        for i in 0..6 {
            let h = hash(i, 9, self.maze.seed);
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let r = 0.65 + 0.27 * i as f32;
            let path = |t: f32| {
                let a = unit(h) * TAU + way * t * (0.30 + 0.1 * unit(h >> 8)) / r.max(0.8);
                pond + Vec2::from_angle(a) * (r + 0.12 * (t * 0.7 + i as f32).sin())
            };
            let t = self.clock;
            let d = (path(t + 0.1) - path(t)).normalize_or(Vec2::X);
            let wag = 0.32 * (t * 4.0 + i as f32 * 1.7).sin();
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(crate::drive::yaw_of(d) - wag * 0.4), PIT + up3(path(t), 0.13));
            out.push((Item::Olm, m));
            out.push((Item::OlmTail, m * Mat4::from_rotation_translation(Quat::from_rotation_y(wag * 1.6), vec3(0.0, 0.0, -0.20))));
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        let mut out = Vec::new();
        let mut disc = |at: Vec3, d: Vec3, r: f32, color: fn() -> Glow| {
            let u = d.any_orthonormal_vector() * r;
            let v = d.cross(u);
            for k in 0..8 {
                let p = |a: f32| PIT + at + u * a.cos() + v * a.sin();
                let a = k as f32 / 8.0 * TAU;
                out.push(([PIT + at, p(a), p(a + TAU / 16.0), p(a + TAU / 8.0)], color(), 1.1));
            }
        };
        if let Phase::Ride { .. } = self.phase {
            let r = self.rails.last().unwrap();
            disc(r.at + Vec3::Y * 1.2 + r.dir * 0.4, -r.dir, 3.2, || Glow::Sky);
            disc(r.at + Vec3::Y * 1.2 + r.dir * 0.3, -r.dir, 1.8, || Glow::Sun);
        } else {
            for (at, d, _) in &self.maze.gates {
                disc(up3(*at + *d * 0.55, 1.2), -up3(*d, 0.0), 1.9, || Glow::Sky);
                disc(up3(*at + *d * 0.50, 1.2), -up3(*d, 0.0), 0.8, || Glow::Sun);
            }
        }
        out
    }
}

/// Teile unter Tage: Labyrinth, Kristalle, Tümpel, Stollen, Gleis, Lore, Truhe, Deckel.
pub fn parts(q: &Mine) -> Vec<Model> {
    let mut out: Vec<Model> = q.maze.models().into();
    out.push(shaft(&q.rails, &q.stops));
    let mut m = Model::default();
    ties(&mut m, &q.rails);
    out.push(m);
    out.push(crate::grotto::cart());
    out.extend(crate::grotto::chest());
    out
}

// ---------- Über Tage ----------

/// Nur manchmal liegt hinter dem Wasserfall mehr als eine Nische.
pub fn hollow(seed: u32) -> bool {
    hash(seed as i32, 11, 0x0a11) % 5 < 3
}

/// Wasserfall vor einer Felskammer. Örtliche Achsen wie bei der Garage.
pub fn falls_model(top: f32, open: bool) -> Model {
    let mut m = crate::models::cave(top, false);
    // Bach oben auf dem Fels
    for k in 0..8 {
        let z = |k: i32| -0.35 + 0.95 * k as f32;
        let x = |k: i32| 1.75 - 0.10 * k as f32 + 0.14 * unit(hash(k, 1, 23));
        let y = top + 0.05;
        m.plate([vec3(-x(k), y, z(k)), vec3(x(k), y, z(k)), vec3(x(k + 1), y, z(k + 1)), vec3(-x(k + 1), y, z(k + 1))], Vec3::ZERO, WATERY * (0.95 + 0.12 * (k % 2) as f32));
        for s in [-1.0, 1.0] {
            let r = 0.28 + 0.2 * unit(hash(k, s as i32, 25));
            m.blob(vec3(s * (x(k) + 0.2), top + 0.05, z(k) + 0.4), vec3(r, r * 0.8, r * 1.3), 0.22, 1, true, vec3(0.45, 0.43, 0.50), 0.5, k);
        }
    }
    // Becken, in das es stürzt
    m.disc(vec3(0.0, 0.07, -2.3), Vec3::Y, 2.7, 22, WATERY, 0.0);
    for k in 0..18 {
        let a = k as f32 / 18.0 * TAU;
        let at = vec3(a.cos() * 2.75, 0.05, -2.3 + a.sin() * 2.75);
        if at.z < -0.3 && at.x.abs() > 1.2 {
            let r = 0.24 + 0.2 * unit(hash(k, 3, 27));
            m.blob(at, vec3(r, r * 0.7, r), 0.25, 1, true, vec3(0.47, 0.46, 0.52), 0.5, k);
        }
    }
    if open {
        let z = ROOM_DEEP - 0.10;
        m.disc(vec3(0.0, 1.05, z), -Vec3::Z, 1.10, 16, vec3(0.01, 0.02, 0.03), 0.0);
        for k in 0..11 {
            let a = k as f32 / 10.0 * TAU / 2.0;
            let r = 0.24 + 0.12 * unit(hash(k, 5, 29));
            m.blob(vec3(a.cos() * 1.2, 1.0 + a.sin() * 1.15, z), Vec3::splat(r), 0.25, 1, true, DRIP * 0.8, 0.5, k);
        }
        crystals(&mut m, vec3(1.45, 0.0, z - 0.3), Vec3::Y, 0, 0.7);
        crystals(&mut m, vec3(-1.45, 0.0, z - 0.3), Vec3::Y, 3, 0.6);
    }
    m
}

/// Eingang der Zwergenmine: Türstock, Gleis und eine Lore, die schon wartet.
pub fn mine_model(top: f32) -> Model {
    let mut m = crate::models::cave(top, false);
    for z in [-0.35, 3.2, 6.0] {
        for s in [-1.0, 1.0] {
            m.rod(vec3(s * 1.80, -0.2, z), vec3(s * 1.70, 2.45, z), 0.15, 0.13, 6, TIMBER, 0.4);
        }
        m.rod(vec3(-2.05, 2.50, z), vec3(2.05, 2.50, z), 0.16, 0.16, 6, TIMBER * 1.1, 0.4);
        m.cuboid(vec3(1.30, 2.10, z - 0.05), vec3(0.09, 0.13, 0.09), vec3(2.9, 2.1, 0.9));
    }
    // Schild mit gekreuzten Hacken
    m.cuboid(vec3(0.0, 2.98, -0.50), vec3(0.85, 0.32, 0.05), TIMBER * 1.35);
    for s in [-1.0, 1.0] {
        m.rod(vec3(-s * 0.32, 2.76, -0.58), vec3(s * 0.32, 3.18, -0.58), 0.035, 0.035, 5, vec3(0.28, 0.17, 0.09), 0.0);
        m.rod(vec3(s * 0.12, 3.24, -0.60), vec3(s * 0.44, 3.04, -0.60), 0.045, 0.02, 5, crate::models::STEEL, 0.0);
    }
    for s in [-0.42, 0.42] {
        m.rod(vec3(s, 0.12, -1.6), vec3(s, 0.12, 6.4), 0.045, 0.045, 4, crate::models::STEEL, 0.0);
    }
    for k in 0..14 {
        m.cuboid(vec3(0.0, 0.05, -1.5 + 0.6 * k as f32), vec3(0.62, 0.05, 0.11), TIMBER * (0.9 + 0.2 * unit(hash(k, 1, 6))));
    }
    m.disc(vec3(0.0, 1.15, ROOM_DEEP - 0.10), -Vec3::Z, 1.35, 16, vec3(0.01, 0.01, 0.02), 0.0);
    m.append(&crate::grotto::cart(), Mat4::from_translation(vec3(0.0, 0.12, CART)));
    m
}

/// So weit drin steht die Lore.
pub const CART: f32 = 4.2;

pub fn offers(p: &Player, w: &World, out: &mut Vec<Offer>) {
    if p.state != State::Ground {
        return;
    }
    let q = w.places();
    let near = |s: &crate::world::Spot| { let l = s.local(flat(p.pos)); (p.pos.y - s.pos.y).abs() < 1.5 && l.x.abs() < GATE_HALF && l.y < ROOM_DEEP && l.y > 2.0 };
    if near(&q.mine) {
        out.insert(0, Offer::Fun(crate::fun::Fun::Mine));
    }
    if hollow(w.seed) && near(&q.falls) {
        out.insert(0, Offer::Fun(crate::fun::Fun::Maze));
    }
}

/// Stürzendes Wasser und Schaum.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let s = &g.world.places().falls;
    if flat(s.pos - g.cam.eye).length() > 90.0 {
        return;
    }
    let high = s.top - s.pos.y;
    let base = s.frame();
    for i in 0..110 {
        let q = hash(i, 1, 88);
        let x = (unit(q) * 2.0 - 1.0) * 2.1;
        let k = (g.time * (0.85 + 0.25 * unit(q >> 8)) + unit(q >> 14)).fract();
        // Fällt immer schneller und in leichtem Bogen
        let y = high * (1.0 - k * k * 0.75 - k * 0.25);
        let z = -0.50 - 0.75 * k - 0.15 * unit(q >> 20);
        // Nicht mitten in die Kamera
        if base.transform_point3(vec3(x, y, z)).distance(g.cam.eye) < 1.8 {
            continue;
        }
        out.push((Item::Fall, base * Mat4::from_scale_rotation_translation(vec3(0.8 + 0.7 * unit(q >> 5), 0.7 + 0.9 * k, 1.0), Quat::from_rotation_x(0.10), vec3(x, y, z))));
    }
    for i in 0..9 {
        let q = hash(i, 2, 88);
        let grow = 0.7 + 0.35 * (g.time * 5.0 + i as f32 * 2.1).sin();
        out.push((Item::Foam, base * Mat4::from_scale_rotation_translation(vec3(grow, 1.0, grow * 0.7), Quat::from_rotation_y(i as f32), vec3((unit(q) * 2.0 - 1.0) * 1.8, 0.10 + 0.01 * i as f32, -1.5 - 0.7 * unit(q >> 9)))));
    }
}

/// Gischt und Rauschen am Wasserfall.
pub fn update(g: &mut Game, tick: i32) {
    let s = g.world.places().falls;
    let d = s.pos.distance(g.player.pos);
    if d < 45.0 && tick % 4 == 0 {
        let q = s.place((unit(hash(tick, 4, 8)) * 2.0 - 1.0) * 1.7, -1.4);
        g.burst(2, up3(q, s.pos.y + 0.2), 1.0, 1.9, Bits::Drop);
    }
    if d < 14.0 && tick % 150 == 0 {
        g.sports.noises.push(Noise::Rush);
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let skin = vec3(0.95, 0.72, 0.58);
    match i {
        Item::Fall => {
            m.cuboid(Vec3::ZERO, vec3(0.13, 0.42, 0.025), vec3(0.66, 0.88, 0.97));
            m.cuboid(vec3(0.05, 0.05, -0.02), vec3(0.04, 0.32, 0.02), vec3(0.96, 0.99, 1.0));
        }
        Item::Olm => {
            // Blassrosa, rote Kiemenbüschel, Augen gibt es nicht. Kopf nach +Z
            let pale = vec3(1.15, 0.88, 0.84);
            m.blob(vec3(0.0, 0.0, 0.26), vec3(0.055, 0.04, 0.10), 0.0, 2, false, pale, 0.0, 1);
            m.blob(vec3(0.0, 0.0, 0.02), vec3(0.048, 0.042, 0.24), 0.0, 2, false, pale * 0.97, 0.0, 1);
            for s in [-1.0, 1.0] {
                for k in 0..3 {
                    m.rod(vec3(s * 0.04, 0.02, 0.17), vec3(s * (0.11 + 0.01 * k as f32), 0.05, 0.10 + 0.05 * k as f32), 0.014, 0.006, 4, vec3(1.3, 0.30, 0.28), 0.0);
                }
                m.rod(vec3(s * 0.03, 0.0, 0.10), vec3(s * 0.12, -0.01, 0.13), 0.012, 0.008, 4, pale * 0.95, 0.0);
                m.rod(vec3(s * 0.03, 0.0, -0.14), vec3(s * 0.11, -0.01, -0.17), 0.012, 0.008, 4, pale * 0.95, 0.0);
            }
        }
        Item::OlmTail => {
            let pale = vec3(1.12, 0.85, 0.81);
            m.blob(vec3(0.0, 0.0, -0.14), vec3(0.028, 0.045, 0.18), 0.0, 2, false, pale, 0.0, 1);
        }
        Item::DwarfPick => {
            // Beide Arme greifen den Stiel, Drehpunkt an den Schultern
            for s in [-1.0, 1.0] {
                m.rod(vec3(s * 0.20, 0.0, -0.05), vec3(s * 0.04, -0.03, 0.26 + 0.05 * s), 0.065, 0.055, 6, vec3(0.62, 0.40, 0.24), 0.1);
                m.blob(vec3(s * 0.02, -0.03, 0.29 + 0.05 * s), Vec3::splat(0.06), 0.0, 1, false, skin, 0.0, 1);
            }
            m.rod(vec3(0.0, -0.04, 0.12), vec3(0.0, 0.0, 0.74), 0.024, 0.024, 6, TIMBER * 1.2, 0.0);
            m.rod(vec3(0.0, 0.0, 0.70), vec3(0.0, -0.30, 0.62), 0.04, 0.012, 6, crate::models::STEEL, 0.0);
            m.rod(vec3(0.0, 0.0, 0.70), vec3(0.0, 0.27, 0.62), 0.04, 0.012, 6, crate::models::STEEL, 0.0);
        }
        Item::DwarfHand => {
            m.rod(Vec3::ZERO, vec3(0.10, 0.34, 0.03), 0.065, 0.055, 6, vec3(0.62, 0.40, 0.24), 0.1);
            m.blob(vec3(0.11, 0.41, 0.03), vec3(0.07, 0.08, 0.05), 0.0, 1, false, skin, 0.0, 1);
        }
        _ => {
            // Zwerg: Stiefel, Kittel, Gürtel, Rauschebart, Knollennase und Zipfelmütze mit Lampe
            let (coat, cap) = if i == Item::Dwarf { (vec3(0.24, 0.40, 0.66), vec3(0.86, 0.20, 0.16)) } else { (vec3(0.60, 0.38, 0.20), vec3(0.24, 0.58, 0.26)) };
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.12, 0.07, 0.04), vec3(0.095, 0.08, 0.15), 0.0, 1, false, vec3(0.26, 0.17, 0.11), 0.1, 1);
                m.rod(vec3(s * 0.11, 0.08, 0.0), vec3(s * 0.11, 0.28, 0.0), 0.085, 0.09, 7, vec3(0.34, 0.27, 0.22), 0.1);
            }
            m.blob(vec3(0.0, 0.46, 0.0), vec3(0.27, 0.27, 0.23), 0.0, 2, false, coat, 0.1, 1);
            m.rod(vec3(0.0, 0.34, 0.0), vec3(0.0, 0.40, 0.0), 0.262, 0.268, 14, vec3(0.20, 0.13, 0.08), 0.0);
            m.cuboid(vec3(0.0, 0.37, 0.235), vec3(0.05, 0.04, 0.02), vec3(0.98, 0.78, 0.24));
            m.blob(vec3(0.0, 0.82, 0.0), vec3(0.17, 0.16, 0.16), 0.0, 2, false, skin, 0.0, 1);
            let beard = vec3(0.94, 0.92, 0.88);
            m.blob(vec3(0.0, 0.66, 0.13), vec3(0.17, 0.19, 0.10), 0.12, 2, false, beard, 0.4, 3);
            m.blob(vec3(0.0, 0.52, 0.18), vec3(0.09, 0.14, 0.06), 0.12, 1, false, beard * 0.97, 0.4, 4);
            m.blob(vec3(0.0, 0.81, 0.17), vec3(0.045, 0.04, 0.045), 0.0, 1, false, vec3(0.98, 0.58, 0.48), 0.0, 1);
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.06, 0.86, 0.145), vec3(0.02, 0.026, 0.02), 0.0, 1, false, vec3(0.08, 0.08, 0.12), 0.0, 1);
            }
            m.rod(vec3(0.0, 0.90, -0.01), vec3(0.0, 0.96, -0.01), 0.20, 0.185, 12, cap * 0.85, 0.1);
            m.rod(vec3(0.0, 0.95, -0.01), vec3(0.0, 1.20, -0.06), 0.175, 0.08, 10, cap, 0.1);
            m.rod(vec3(0.0, 1.20, -0.06), vec3(0.04, 1.36, -0.16), 0.08, 0.015, 8, cap, 0.1);
            m.cuboid(vec3(0.0, 0.96, 0.18), vec3(0.04, 0.04, 0.03), vec3(2.9, 2.4, 1.2));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Stollenbahn ist nirgends geknickt, der Stollen kreuzt sich nicht selbst, es gibt Schächte und Zwerge.
    #[test]
    fn shaft_is_smooth_and_free() {
        let (rails, _) = track();
        for (i, r) in rails.iter().enumerate() {
            if let Some(n) = rails.get(i + 1) {
                assert!(r.dir.dot(n.dir) > 0.97 && r.up.dot(n.up) > 0.90, "Knick bei {i}: {} {} an {}", r.dir.dot(n.dir), r.up.dot(n.up), r.at);
            }
            assert!(r.dir.y.abs() < 0.85 && r.up.y > 0.3, "zu steil bei {i}: {} {}", r.dir, r.up);
            for (k, q) in rails.iter().enumerate().skip(i + 30) {
                let d = q.at - r.at;
                assert!(flat(d).length() > 6.4 || d.y.abs() > 5.2, "{i} und {k} zu nah: {} {}", r.at, q.at);
            }
        }
        let stops = stops(&rails);
        let deep = stops.iter().filter(|q| matches!(q.2, Sight::Abyss(_))).count();
        println!("{} m, {stops:?}", rails.len() as f32 / FINE);
        assert!(deep >= 3 && stops.len() - deep >= 3, "{stops:?}");
        // Unter einem Schacht liegt kein anderer Stollen
        for q in stops.iter().filter(|q| matches!(q.2, Sight::Abyss(_))) {
            for r in &rails[(q.0 * FINE) as usize..((q.0 + q.1) * FINE) as usize] {
                assert!(rails.iter().all(|o| flat(o.at - r.at).length() > 5.0 || o.at.y > r.at.y - 3.0 || o.at.y < r.at.y - ABYSS - 4.0), "Stollen im Schacht {q:?}");
            }
        }
    }

    /// In jeder Welt ist im Labyrinth alles zu Fuß erreichbar, es gibt Sackgassen und wenige Ausgänge.
    #[test]
    fn mazes_can_be_walked() {
        for seed in 0..40 {
            let m = Maze::new(seed);
            let (lo, hi) = m.bounds();
            const E: f32 = 0.25;
            let n = ((hi - lo) / E).as_ivec2();
            let at = |i: i32, j: i32| lo + vec2(i as f32, j as f32) * E;
            let pond = m.cells[m.pond];
            let ok = |p: Vec2| m.depth(p) > 0.42 && p.distance(pond) > POOL + 0.38 && m.stones.iter().all(|s| s.0.distance(p) > s.1 + 0.28) && m.cart_at().distance(p) > 1.03;
            let find = |p: Vec2| { let q = ((p - lo) / E).round().as_ivec2(); (q.x, q.y) };
            let mut seen = vec![-1; ((n.x + 1) * (n.y + 1)) as usize];
            let id = |(i, j): (i32, i32)| (j * (n.x + 1) + i) as usize;
            let first = find(m.gates[0].0 - m.gates[0].1 * 1.6);
            let mut todo = std::collections::VecDeque::from([first]);
            seen[id(first)] = 0;
            while let Some((i, j)) = todo.pop_front() {
                for q in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
                    if (0..=n.x).contains(&q.0) && (0..=n.y).contains(&q.1) && seen[id(q)] < 0 && ok(at(q.0, q.1)) {
                        seen[id(q)] = seen[id((i, j))] + 1;
                        todo.push_back(q);
                    }
                }
            }
            // Kürzester Weg bis in die Nähe des Ziels
            let way = |p: Vec2, r: f32| (0..=n.x).flat_map(|i| (0..=n.y).map(move |j| (i, j))).filter(|q| at(q.0, q.1).distance(p) < r).map(|q| seen[id(q)]).filter(|d| *d >= 0).min().map(|d| d as f32 * E);
            for (k, g) in m.gates.iter().enumerate() {
                let d = way(g.0, 0.7).unwrap_or_else(|| panic!("Welt {seed}: Ausgang {k} unerreichbar"));
                assert!(k == 0 || d > 20.0, "Welt {seed}: Ausgang {k} zu nah: {d}");
            }
            let cart = way(m.cart_at(), 1.8).unwrap_or_else(|| panic!("Welt {seed}: Lore unerreichbar"));
            assert!(cart > 25.0 && way(m.chest_at(), 1.6).is_some() && way(pond, POOL + 1.6).is_some(), "Welt {seed}: {cart}");
            for (k, c) in m.cells.iter().enumerate().filter(|(k, _)| *k != m.pond) {
                assert!(way(*c, 1.4).is_some(), "Welt {seed}: Kammer {k} unerreichbar");
            }
            assert!(m.gates.len() == 3 && m.dwarfs.len() == 2 && m.stones.len() > 20);
        }
    }

    /// Von der Zwergenmine mit der Lore bis hinaus durch den Wasserfall; die Kamera bleibt im Stollen.
    #[test]
    fn mine_train_bursts_through_the_falls() {
        for seed in [1, 4, 9] {
            let mut g = Game::new(seed);
            let s = g.world.places().mine;
            let q = s.place(0.0, 2.7);
            g.player.pos = up3(q, s.pos.y);
            g.player.face = s.dir;
            g.stream(usize::MAX);
            g.step(&Pad::default());
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(crate::fun::Fun::Mine))), "Welt {seed}: {:?}", g.player.pos);
            g.enter_mine(true);
            let mut n = 0;
            while g.mine.is_some() {
                let m = g.mine.as_ref().unwrap();
                let Phase::Ride { s, .. } = m.phase else { panic!("nicht in der Lore") };
                if s > 8.0 {
                    let near = m.rails.iter().map(|r| r.at.distance(g.cam.eye - PIT)).fold(99.0, f32::min);
                    assert!(near < 2.1, "Kamera außerhalb bei {s}: {near}");
                }
                g.step(&Pad::default());
                n += 1;
                assert!(n < 120 * 90, "kommt nicht an");
            }
            println!("Welt {seed}: {:.0} s", n as f32 * DT);
            assert!(n > 120 * 20 && g.sports.mined == 1);
            g.stream(usize::MAX);
            (0..360).for_each(|_| g.step(&Pad::default()));
            let f = g.world.places().falls;
            assert!(g.player.pos.distance(f.pos) < 22.0 && g.player.state == State::Ground, "Welt {seed}: {:?} {}", g.player.state, g.player.pos);
        }
    }

    /// Manchmal führt der Wasserfall in die Höhle; man kommt trockenen Fußes hinein und überall wieder heraus.
    #[test]
    fn falls_hide_the_maze_sometimes() {
        let open = (0..40).filter(|s| hollow(*s)).count();
        assert!((12..34).contains(&open), "{open} von 40");
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let s = g.world.places().falls;
            g.player.pos = up3(s.place(0.0, -3.5), s.pos.y);
            g.player.face = s.dir;
            g.stream(usize::MAX);
            g.cam.yaw = s.dir.x.atan2(-s.dir.y);
            for _ in 0..500 {
                g.cam.yaw = s.dir.x.atan2(-s.dir.y);
                g.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() });
            }
            assert!(s.local(flat(g.player.pos)).y > 4.0, "Welt {seed}: nicht hinter das Wasser gekommen {}", s.local(flat(g.player.pos)));
            let there = matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(crate::fun::Fun::Maze)));
            assert_eq!(there, hollow(seed), "Welt {seed}");
            if !there {
                continue;
            }
            for k in 0..3 {
                g.enter_mine(false);
                let (at, d, _) = g.mine.as_ref().unwrap().maze.gates[k];
                g.player.pos = PIT + up3(at - d * 1.6, 0.0);
                for _ in 0..300 {
                    if g.mine.is_none() { break }
                    g.cam.yaw = d.x.atan2(-d.y);
                    g.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                }
                assert!(g.mine.is_none() && !g.home, "Welt {seed}: Ausgang {k} führt nicht hinaus");
                g.stream(usize::MAX);
                (0..120).for_each(|_| g.step(&Pad::default()));
                assert!(g.player.state == State::Ground && g.player.pos.y > -1.0, "Welt {seed}: Ausgang {k} {:?} {}", g.player.state, g.player.pos);
            }
        }
    }

    /// Im Labyrinth laufen: Figur und Kamera bleiben im Hohlraum, Truhe und Olme zählen einmal.
    #[test]
    fn maze_keeps_everyone_inside() {
        let mut g = Game::new(4);
        g.enter_mine(false);
        for i in 0..6000 {
            let a = (i / 140) as f32 * 2.4;
            g.step(&Pad { mv: Vec2::from_angle(a), run: i % 700 < 300, ..Default::default() });
            let Some(m) = &g.mine else { g.enter_mine(false); continue };
            let (p, e) = (g.player.pos - PIT, g.cam.eye - PIT);
            assert!(m.maze.depth(vec2(p.x, p.z)) > 0.3, "in der Wand {p}");
            assert!(m.maze.depth(vec2(e.x, e.z)) > 0.05, "Kamera in der Wand {e}");
        }
        if g.mine.is_none() { g.enter_mine(false) }
        for (name, act) in [("mazechest", true), ("mazepond", false)] {
            let q = g.mine.take().unwrap();
            q.visit(name, &mut g.player, &mut g.cam);
            g.mine = Some(q);
            let had = g.sports.points;
            g.step(&Pad::default());
            g.step(&Pad { act, ..Default::default() });
            (0..60).for_each(|_| g.step(&Pad::default()));
            assert!(g.sports.points > had || name == "mazepond" && g.sports.olms, "{name}");
        }
        assert!(g.sports.hoard && g.sports.olms);
    }
}
