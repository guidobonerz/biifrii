//! Fünf Minigolfbahnen, jede steht genau einmal in der Welt: Banden, Hindernisse, Filz.

use crate::models::{Item, Model, STEEL};
use crate::things::{Ball, bounce, flat};
use crate::world::{Site, Spot};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const COURSES: usize = 5;
pub const MILL: u8 = 0;
const HILL: u8 = 1;
const VOLCANO: u8 = 4;
/// Filz über dem Gras, Bande über dem Filz, halbe Dicke der Bretter
const LIFT: f32 = 0.05;
const CURB: f32 = 0.16;
const BOARD: f32 = 0.05;
/// Windmühle: Nabe über dem Filz, Flügellänge, Abstand vor der Mitte, Drehung je Sekunde
const HUB: f32 = 1.50;
const WING: f32 = 1.46;
const AHEAD: f32 = 0.62;
const TURN: f32 = 1.0;
/// Halbe Breite des Tors in der Mühle
const GAP: f32 = 0.36;
/// Vulkan: Mitte, Halbmesser am Fuß und am Krater, Höhe
const CONE: (Vec2, f32, f32, f32) = (vec2(0.0, 4.2), 1.9, 0.32, 0.46);

type Rect = (f32, f32, f32, f32);
type Line = (f32, f32, f32, f32);

/// Maße einer Bahn: seitlich (x) und in Spielrichtung (y), gemessen von der Platzmitte.
pub struct Plan {
    pub sign: &'static str,
    pub spot: Vec2,
    pub hole: Vec2,
    /// So viele Schläge gelten als gut.
    pub par: u32,
    /// Filzflächen, stoßen aneinander: x0, y0, x1, y1
    beds: &'static [Rect],
    /// Banden und Hindernisse: x0, y0, x1, y1
    walls: &'static [Line],
    felt: Vec3,
}

pub const PLANS: [Plan; COURSES] = [
    Plan {
        sign: "MINIGOLF: WINDMÜHLE",
        spot: vec2(0.0, -6.0),
        hole: vec2(0.0, 5.4),
        par: 2,
        beds: &[(-1.0, -7.0, 1.0, 7.0)],
        walls: &[
            (-1.0, -7.0, 1.0, -7.0), (-1.0, 7.0, 1.0, 7.0), (-1.0, -7.0, -1.0, 7.0), (1.0, -7.0, 1.0, 7.0),
            (-1.0, -0.4, -GAP, -0.4), (-GAP, -0.4, -GAP, 0.4), (-GAP, 0.4, -1.0, 0.4),
            (1.0, -0.4, GAP, -0.4), (GAP, -0.4, GAP, 0.4), (GAP, 0.4, 1.0, 0.4),
        ],
        felt: vec3(0.20, 0.58, 0.32),
    },
    Plan {
        sign: "MINIGOLF: HÜGEL",
        spot: vec2(0.0, -6.0),
        hole: vec2(0.0, 5.0),
        par: 2,
        beds: &[(-1.0, -7.0, 1.0, 7.0)],
        walls: &[(-1.0, -7.0, 1.0, -7.0), (-1.0, 7.0, 1.0, 7.0), (-1.0, -7.0, -1.0, 7.0), (1.0, -7.0, 1.0, 7.0)],
        felt: vec3(0.16, 0.52, 0.62),
    },
    Plan {
        sign: "MINIGOLF: KNICK",
        spot: vec2(-4.0, -5.5),
        hole: vec2(4.0, 3.0),
        par: 2,
        beds: &[(-5.0, -6.5, -3.0, 2.0), (-5.0, 2.0, 5.2, 4.0)],
        walls: &[
            (-5.0, -6.5, -3.0, -6.5), (-3.0, -6.5, -3.0, 2.0), (-3.0, 2.0, 5.2, 2.0), (5.2, 2.0, 5.2, 4.0),
            (5.2, 4.0, -5.0, 4.0), (-5.0, 4.0, -5.0, -6.5),
            // Schräge Bande in der Ecke
            (-5.0, 2.0, -3.0, 4.0),
        ],
        felt: vec3(0.70, 0.30, 0.30),
    },
    Plan {
        sign: "MINIGOLF: ZICKZACK",
        spot: vec2(0.0, -6.5),
        hole: vec2(0.0, 6.2),
        par: 3,
        beds: &[(-1.6, -7.5, 1.6, 7.5)],
        walls: &[
            (-1.6, -7.5, 1.6, -7.5), (-1.6, 7.5, 1.6, 7.5), (-1.6, -7.5, -1.6, 7.5), (1.6, -7.5, 1.6, 7.5),
            (-1.6, -3.2, 0.25, -3.2), (1.6, 0.0, -0.25, 0.0), (-1.6, 3.2, 0.25, 3.2),
        ],
        felt: vec3(0.46, 0.34, 0.66),
    },
    Plan {
        sign: "MINIGOLF: VULKAN",
        spot: vec2(0.0, -6.0),
        hole: CONE.0,
        par: 3,
        beds: &[(-1.0, -7.0, 1.0, 1.9), (-2.3, 1.9, 2.3, 6.5)],
        walls: &[
            (-1.0, -7.0, 1.0, -7.0), (-1.0, -7.0, -1.0, 1.9), (1.0, -7.0, 1.0, 1.9), (-1.0, 1.9, -2.3, 1.9), (1.0, 1.9, 2.3, 1.9),
            (-2.3, 1.9, -2.3, 6.5), (2.3, 1.9, 2.3, 6.5), (-2.3, 6.5, 2.3, 6.5),
        ],
        felt: vec3(0.80, 0.46, 0.18),
    },
];

/// Höhe des Filzes über dem flachen Teil.
fn bump(course: u8, l: Vec2) -> f32 {
    match course {
        HILL if l.y.abs() < 2.2 => 0.55 * (l.y / 2.2 * FRAC_PI_2).cos().powi(2),
        VOLCANO => {
            let (mid, foot, rim, high) = CONE;
            high * ((foot - l.distance(mid)) / (foot - rim)).clamp(0.0, 1.0)
        }
        _ => 0.0,
    }
}

/// Stellung der Flügel zur Zeit `clock`.
fn wings(clock: f32) -> f32 {
    clock * TURN
}

fn segment(l: &Line) -> (Vec2, Vec2) {
    (vec2(l.0, l.1), vec2(l.2, l.3))
}

fn nearest(p: Vec2, (a, b): (Vec2, Vec2)) -> Vec2 {
    a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)
}

fn crosses(p: Vec2, q: Vec2, (a, b): (Vec2, Vec2)) -> bool {
    let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a) > 0.0;
    side(a, b, p) != side(a, b, q) && side(p, q, a) != side(p, q, b)
}

impl Site {
    pub fn plan(&self) -> &'static Plan {
        &PLANS[self.course as usize % COURSES]
    }

    /// Platz als Ort mit Achsen: seitlich und in Spielrichtung.
    pub fn frame(&self) -> Spot {
        Spot { pos: vec3(self.center.x, self.h, self.center.y), dir: self.dir, top: 0.0 }
    }

    /// Höhe des Filzes unter `p`, falls dort die Bahn liegt.
    pub fn felt(&self, p: Vec2) -> Option<f32> {
        let l = self.frame().local(p);
        self.plan().beds.iter().any(|b| l.x >= b.0 && l.y >= b.1 && l.x <= b.2 && l.y <= b.3).then(|| self.h + LIFT + bump(self.course, l))
    }

    /// Höhe, auf der das Loch liegt.
    pub fn cup(&self) -> f32 {
        self.felt(self.target()).unwrap_or(self.h)
    }

    pub fn felt_normal(&self, p: Vec2) -> Vec3 {
        const E: f32 = 0.03;
        let l = self.frame().local(p);
        let d = vec2(bump(self.course, l + Vec2::X * E) - bump(self.course, l - Vec2::X * E), bump(self.course, l + Vec2::Y * E) - bump(self.course, l - Vec2::Y * E)) / (2.0 * E);
        let to = self.frame();
        let g = to.place(d.x, d.y) - to.place(0.0, 0.0);
        vec3(-g.x, 1.0, -g.y).normalize()
    }

    /// Schwung, mit dem ein gerader Putt von `from` ins Loch rollt; `None`, wenn eine Bande im Weg ist.
    pub fn pace(&self, from: Vec2, roll: f32, g: f32) -> Option<f32> {
        let to = self.target();
        let (a, b) = (self.frame().local(from), self.frame().local(to));
        if self.felt(from).is_some() && self.plan().walls.iter().any(|w| crosses(a, b, segment(w))) {
            return None;
        }
        let l = a.distance(b);
        let base = bump(self.course, a);
        let need = |s: f32| 2.0 * roll * s + 2.0 * g * (bump(self.course, a.lerp(b, s / l.max(0.01))) - base);
        // Genug für jede Kuppe unterwegs und noch ein Stück über das Loch hinaus
        let most = (0..=40).map(|k| need(l * k as f32 / 40.0) * 1.12).fold(0.0, f32::max);
        Some(most.max(need(l) + 0.7 * roll).max(0.1).sqrt())
    }

    /// Bande, Hindernisse und Mühlenflügel; ein Ball von außen darf herein, aber keiner hinaus.
    pub fn cushion(&self, b: &mut Ball, clock: f32) {
        let at = self.frame();
        let Some(floor) = self.felt(flat(b.last)) else { return };
        if b.pos.y - b.r > floor + CURB {
            return;
        }
        let was = at.local(flat(b.last));
        let turned = |v: Vec2| at.place(v.x, v.y) - at.place(0.0, 0.0);
        let r = b.r + BOARD;
        for w in self.plan().walls {
            let s = segment(w);
            let l = at.local(flat(b.pos));
            let q = nearest(l, s);
            let through = crosses(was, l, s);
            if l.distance(q) >= r && !through {
                continue;
            }
            // Immer auf die Seite zurück, von der er kam
            let n = if through { was - nearest(was, s) } else { l - q }.normalize_or(-self.dir);
            let to = at.place(q.x + n.x * r, q.y + n.y * r);
            (b.pos.x, b.pos.z) = (to.x, to.y);
            let n = turned(n);
            bounce(b, vec3(n.x, 0.0, n.y), 0.70);
        }
        if self.course == MILL {
            let l = at.local(flat(b.pos));
            // Der Flügel, der gerade unten steht
            let a = (wings(clock) + PI / 4.0).rem_euclid(FRAC_PI_2) - PI / 4.0;
            let deep = HUB - b.r;
            let hit = deep / a.cos() < WING && (l.x + a.tan() * deep).abs() < 0.13 + b.r;
            if hit && (l.y + AHEAD).abs() < b.r + 0.04 {
                let s = if was.y < -AHEAD { -1.0 } else { 1.0 };
                let to = at.place(l.x, -AHEAD + s * (b.r + 0.045));
                (b.pos.x, b.pos.z) = (to.x, to.y);
                let n = turned(vec2(0.0, s));
                bounce(b, vec3(n.x, 0.0, n.y), 0.55);
            }
        }
        if self.felt(flat(b.pos)).is_none() && b.pos.y - b.r < floor + CURB {
            (b.pos.x, b.pos.z) = (b.last.x, b.last.z);
            b.vel *= -0.3;
        }
    }

    /// Pfeiler der Mühle.
    pub fn posts(&self) -> Vec<(Vec2, f32)> {
        if self.course != MILL {
            return Vec::new();
        }
        let at = self.frame();
        vec![(at.place(-0.74, 0.0), 0.34), (at.place(0.74, 0.0), 0.34)]
    }
}

/// Drehende Flügel.
pub fn props(sites: &[Site], clock: f32, out: &mut Vec<(Item, Mat4)>) {
    for s in sites.iter().filter(|s| s.course == MILL) {
        out.push((Item::Mill, s.frame().frame() * Mat4::from_rotation_translation(Quat::from_rotation_z(-wings(clock)), vec3(0.0, LIFT + HUB, -AHEAD))));
    }
}

/// Vier Gitterflügel um die Nabe, Drehachse z.
pub fn wing_model() -> Model {
    let mut m = Model::default();
    let (wood, cloth) = (vec3(0.52, 0.34, 0.20), vec3(0.97, 0.95, 0.88));
    m.rod(vec3(0.0, 0.0, -0.07), vec3(0.0, 0.0, 0.26), 0.09, 0.09, 8, STEEL, 0.0);
    for k in 0..4 {
        let q = Quat::from_rotation_z(k as f32 * FRAC_PI_2);
        let b = |m: &mut Model, x: f32, y: f32, hx: f32, hy: f32, z: f32, c: Vec3| m.block(q * vec3(x, y, z), q * vec3(hx, 0.0, 0.0), q * vec3(0.0, hy, 0.0), vec3(0.0, 0.0, 0.012), c);
        b(&mut m, 0.0, -WING / 2.0, 0.028, WING / 2.0, 0.0, wood);
        b(&mut m, 0.10, -0.90, 0.10, 0.54, -0.006, cloth);
        for i in 0..5 {
            b(&mut m, 0.10, -0.40 - 0.25 * i as f32, 0.11, 0.014, -0.022, wood);
        }
    }
    m
}

/// Die ganze Bahn als ein Körper, Ursprung in der Platzmitte.
pub fn model(s: &Site) -> Model {
    const CELL: f32 = 0.2;
    let plan = s.plan();
    let mut m = Model::default();
    let top = |x: f32, y: f32| vec3(x, LIFT + bump(s.course, vec2(x, y)), y);
    let edge = vec3(0.96, 0.94, 0.88);
    for b in plan.beds {
        let (nx, ny) = (((b.2 - b.0) / CELL).round().max(1.0) as i32, ((b.3 - b.1) / CELL).round().max(1.0) as i32);
        // Ebene Bahnen brauchen quer keine Unterteilung
        let nx = if s.course == VOLCANO { nx } else { 1 };
        for (i, j) in (0..nx).flat_map(|i| (0..ny).map(move |j| (i, j))) {
            let x = |i: i32| b.0 + (b.2 - b.0) * i as f32 / nx as f32;
            let y = |j: i32| b.1 + (b.3 - b.1) * j as f32 / ny as f32;
            let c = top((x(i) + x(i + 1)) / 2.0, (y(j) + y(j + 1)) / 2.0);
            let hot = if s.course == VOLCANO { ((c.y - LIFT) / CONE.3).clamp(0.0, 1.0) } else { 0.0 };
            // Gemähte Streifen, am Vulkan nach oben hin Lava
            let tint = (plan.felt * if j % 6 < 3 { 1.0 } else { 0.92 }).lerp(vec3(0.42, 0.14, 0.10), hot);
            m.plate([top(x(i), y(j)), top(x(i + 1), y(j)), top(x(i + 1), y(j + 1)), top(x(i), y(j + 1))], c - Vec3::Y * 9.0, tint);
        }
    }
    for (k, w) in plan.walls.iter().enumerate() {
        if s.course == MILL && k > 3 {
            continue; // steckt im Mauerwerk der Mühle
        }
        let (a, b) = segment(w);
        let n = (a.distance(b) / 0.5).ceil() as i32;
        let d = (b - a).normalize();
        for i in 0..n {
            let (p, q) = (a.lerp(b, i as f32 / n as f32), a.lerp(b, (i + 1) as f32 / n as f32));
            let (p, q) = (if i == 0 { p - d * BOARD } else { p }, if i == n - 1 { q + d * BOARD } else { q });
            let mid = (p + q) / 2.0;
            let rise = |v: Vec2| bump(s.course, v);
            let along = vec3((q.x - p.x) / 2.0, (rise(q) - rise(p)) / 2.0, (q.y - p.y) / 2.0);
            m.block(vec3(mid.x, LIFT + rise(mid) - 0.02, mid.y), along, vec3(0.0, CURB + 0.02, 0.0), vec3(-d.y, 0.0, d.x) * BOARD, if i % 2 == 0 { edge } else { vec3(0.86, 0.22, 0.20) });
        }
    }
    // Abschlagmatte
    m.cuboid(vec3(plan.spot.x, LIFT + 0.004, plan.spot.y), vec3(0.34, 0.006, 0.34), vec3(0.24, 0.26, 0.30));
    if s.course == MILL {
        let (wall, red, dark) = (vec3(0.95, 0.90, 0.78), vec3(0.78, 0.24, 0.18), vec3(0.24, 0.18, 0.16));
        for x in [-1.0, 1.0] {
            m.cuboid(vec3(x * (GAP + 1.06) / 2.0, 0.34, 0.0), vec3((1.06 - GAP) / 2.0, 0.36, 0.42), vec3(0.62, 0.58, 0.54));
        }
        m.cuboid(vec3(0.0, 0.76, 0.0), vec3(1.10, 0.07, 0.46), dark);
        m.rod(vec3(0.0, 0.82, 0.0), vec3(0.0, 2.05, 0.0), 0.66, 0.46, 8, wall, 0.1);
        m.rod(vec3(0.0, 2.05, 0.0), vec3(0.0, 2.62, 0.0), 0.58, 0.03, 8, red, 0.1);
        m.cuboid(vec3(0.0, 1.10, 0.62), vec3(0.14, 0.18, 0.03), dark);
    }
    if s.course == VOLCANO {
        // Ein paar Brocken am Rand
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU + 0.4;
            let q = CONE.0 + vec2(a.cos(), a.sin()) * 3.6;
            if q.y > 2.6 {
                m.blob(vec3(q.x, 0.05, q.y), vec3(0.30, 0.24, 0.26), 0.25, 1, true, vec3(0.30, 0.22, 0.20), 0.6, k);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DT, Game};
    use crate::player::Input;
    use crate::things::{Kind, step_ball};
    use crate::world::World;

    fn courses(w: &World) -> Vec<Site> {
        w.golf().copied().collect()
    }

    /// Jede Welt hat alle fünf Bahnen, weit auseinander, und keine weiteren Golfplätze.
    #[test]
    fn five_courses_in_five_places() {
        for seed in 0..16 {
            let w = World::new(seed);
            let all = courses(&w);
            let mut kinds: Vec<u8> = all.iter().map(|s| s.course).collect();
            kinds.sort();
            assert_eq!(kinds, [0, 1, 2, 3, 4], "Welt {seed}");
            for (i, s) in all.iter().enumerate() {
                assert!(all[..i].iter().all(|q| q.center.distance(s.center) > 55.0), "Welt {seed}: zu dicht");
                for k in 0..60 {
                    let q = s.center + Vec2::from_angle(k as f32 * 0.7) * (k as f32 * 0.17);
                    assert!((w.sample(q.x, q.y).0 - s.h).abs() < 0.02, "Welt {seed}: Bahn {} nicht eben", s.course);
                }
            }
            assert_eq!(w.sites_near(Vec2::ZERO, 300.0).iter().filter(|s| s.kind == Kind::Golf).count(), all.iter().filter(|s| s.center.length() < 300.0).count());
            println!("Welt {seed}: {:?}", all.iter().map(|s| s.center.length() as i32).collect::<Vec<_>>());
        }
    }

    /// Rollt einen Ball aus; `None`, wenn er im Loch landet, sonst wo er liegen bleibt.
    fn roll(w: &World, s: &Site, from: Vec2, d: Vec2, v: f32, clock: f32) -> Option<Vec2> {
        let mut t = crate::things::Things::default();
        t.add(crate::world::Spawn::Ball(vec3(from.x, s.felt(from).unwrap(), from.y), Kind::Golf));
        let mut b = t.balls.pop().unwrap();
        b.vel = vec3(d.x, 0.0, d.y) * v;
        for i in 0..120 * 12 {
            step_ball(&mut b, w, &[], &[], &[], clock + i as f32 * DT, DT);
            if crate::sports::hole(s, &mut b) {
                return None;
            }
            if b.vel == Vec3::ZERO {
                break;
            }
            let l = s.frame().local(flat(b.pos));
            assert!(s.felt(flat(b.pos)).is_some() || b.pos.y > s.h + CURB, "Bahn {}: durch die Bande bei {l}", s.course);
        }
        Some(flat(b.pos))
    }

    /// Jede Bahn ist mit der vorgesehenen Zahl von Schlägen zu schaffen.
    #[test]
    fn every_course_can_be_beaten() {
        let mut g = Game::new(2);
        for s in courses(&g.world) {
            g.player.pos = vec3(s.center.x, s.h, s.center.y);
            g.stream(usize::MAX);
            let mut from = vec![s.spot()];
            let mut strokes = 0;
            'play: loop {
                strokes += 1;
                assert!(strokes <= s.plan().par, "Bahn {} nicht zu schaffen, zuletzt {:?}", s.course, from.iter().map(|q| s.frame().local(*q)).collect::<Vec<_>>());
                let mut next = Vec::new();
                for (at, a, v) in from.iter().flat_map(|q| (0..60).flat_map(move |a| (1..9).map(move |v| (*q, a, v)))) {
                    let d = Vec2::from_angle(a as f32 / 60.0 * TAU).rotate(s.dir);
                    match roll(&g.world, &s, at, d, v as f32, 0.8) {
                        None => break 'play,
                        Some(q) => if s.felt(q).is_some() { next.push(q) },
                    }
                }
                next.sort_by(|a, b| s.frame().local(*b).y.total_cmp(&s.frame().local(*a).y));
                from = next.into_iter().step_by(9).take(6).collect();
            }
            println!("Bahn {}: {strokes} Schläge", s.course);
        }
    }

    /// Mal kommt der Ball durch die Mühle, mal hält ihn ein Flügel auf.
    #[test]
    fn the_mill_blocks_and_opens() {
        let mut g = Game::new(1);
        let s = *courses(&g.world).iter().find(|s| s.course == MILL).unwrap();
        g.player.pos = vec3(s.center.x, s.h, s.center.y);
        g.stream(usize::MAX);
        let v = s.pace(s.spot(), crate::sports::ROLL, crate::things::G).unwrap();
        let open = (0..40).filter(|k| roll(&g.world, &s, s.spot(), s.dir, v, *k as f32 * 0.04).is_none()).count();
        println!("{open} von 40 Bällen kommen durch");
        assert!((18..38).contains(&open));
    }

    /// Von Hand gespielt: Aktion halten, an der Marke loslassen, Schläge zählen, alle fünf Bahnen abhaken.
    #[test]
    fn playing_counts_strokes() {
        let mut g = Game::new(3);
        for s in courses(&g.world).into_iter().filter(|s| matches!(s.course, HILL | VOLCANO)) {
            let p = s.spot() - s.dir * 0.6;
            g.player.enter(crate::player::State::Ground);
            (g.player.pos, g.player.vel, g.player.face) = (vec3(p.x, s.h, p.y), Vec3::ZERO, s.dir);
            g.stream(usize::MAX);
            g.stream(usize::MAX);
            g.things.balls.retain(|b| b.kind == Kind::Golf);
            (0..60).for_each(|_| g.step_world(&Input::default()));
            let (had, done) = (g.sports.points, g.sports.courses.count_ones());
            let mut fired = false;
            for _ in 0..1500 {
                let ideal = g.sports.ideal(&g.world, &g.player, &g.things);
                fired |= matches!((ideal, g.sports.charging()), (Some((i, _)), Some(k)) if (i - k).abs() < 0.03);
                g.step_world(&Input { act: !fired, ..Default::default() });
                if g.sports.courses.count_ones() > done { break }
            }
            assert!(fired && g.sports.courses.count_ones() == done + 1, "Bahn {}: nicht eingelocht, {:?}", s.course, g.things.balls.iter().map(|b| s.frame().local(flat(b.pos))).collect::<Vec<_>>());
            assert_eq!(g.sports.points - had, 30, "Bahn {}: Hole-in-One", s.course);
        }
    }
}
