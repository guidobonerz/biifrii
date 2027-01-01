//! Fledermäuse: Sie hängen in der Edelsteinhöhle an der Decke. Kommt jemand herein, flattern sie auf
//! und über seinen Kopf hinweg ins Freie.

use crate::drive::yaw_of;
use crate::game::DT;
use crate::mine::{Hollow, PIT, unit};
use crate::models::{Item, Model};
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{hash, smooth};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::PI;

const MANY: usize = 18;
/// Erst schrecken sie auf, dann fliegt eine nach der anderen los.
const WAIT: f32 = 0.7;
const SPREAD: f32 = 2.0;
const PACE: f32 = 4.6;
/// Flughöhe im Gang, über allen Köpfen
const HIGH: f32 = 2.15;

struct Bat {
    /// Abflug, Tempo, Lage quer zur Flugbahn, Takt der Flügel
    wait: f32,
    pace: f32,
    side: f32,
    beat: f32,
    roost: Vec3,
}

pub struct Swarm {
    t: f32,
    path: Vec<Vec2>,
    bats: Vec<Bat>,
    /// Gewölbe über jedem Punkt der Bahn, damit keine durch den Fels fliegt
    rock: Hollow,
}

impl Swarm {
    /// Von der großen Kammer durch den Gang zum Eingang; `out` liegt draußen.
    pub fn new(seed: u32, rock: &Hollow, hall: Vec2, room: Vec2, out: Vec2) -> Self {
        let bats = (0..MANY as i32).map(|k| {
            let u = |n: i32| unit(hash(k, n, seed ^ 0x77));
            let at = hall + Vec2::from_angle(u(1) * 2.0 * PI) * 1.8 * u(2).sqrt();
            Bat { wait: WAIT + SPREAD * k as f32 / MANY as f32, pace: PACE * (0.9 + 0.25 * u(3)), side: u(4) * 2.0 - 1.0, beat: 24.0 + 8.0 * u(5), roost: vec3(at.x, rock.high(at) - 0.10, at.y) }
        }).collect();
        Swarm { t: 0.0, path: vec![hall, room, out], bats, rock: Hollow { seed: rock.seed, tubes: rock.tubes.clone() } }
    }

    fn long(&self) -> f32 {
        self.path.windows(2).map(|q| q[0].distance(q[1])).sum()
    }

    /// Punkt nach `s` Metern, Knicke sind abgerundet.
    fn along(&self, s: f32) -> Vec2 {
        let sharp = |mut s: f32| {
            for q in self.path.windows(2) {
                let l = q[0].distance(q[1]);
                if s <= l {
                    return q[0].lerp(q[1], (s / l).max(0.0));
                }
                s -= l;
            }
            self.path[self.path.len() - 1]
        };
        (-2..=2).map(|k| sharp(s + 0.5 * k as f32)).sum::<Vec2>() / 5.0
    }

    /// Ort einer Fledermaus `t` Sekunden nach dem Betreten; `None`, wenn sie draußen ist.
    fn place(&self, b: &Bat, t: f32) -> Option<Vec3> {
        let s = (t - b.wait).max(0.0) * b.pace;
        if s >= self.long() {
            return None;
        }
        let mid = self.along(s);
        let across = (self.along(s + 0.2) - self.along(s - 0.2)).normalize_or(Vec2::Y).perp();
        let q = mid + across * (0.45 * b.side + 0.16 * (t * 5.0 + b.beat).sin());
        // Mit Schwung von der Decke lösen
        let k = smooth(0.0, 2.6, s);
        let q = flat(b.roost).lerp(q, k);
        let y = b.roost.y + (HIGH + 0.14 * (t * 7.0 + b.beat * 3.0).sin() - b.roost.y) * k;
        Some(vec3(q.x, y.min(self.rock.high(q) - 0.10), q.y))
    }

    pub fn step(&mut self, noises: &mut Vec<Noise>) {
        let was = self.t;
        self.t += DT;
        // Jede dritte fiept beim Abflug
        if self.bats.iter().step_by(3).any(|b| (was..self.t).contains(&b.wait)) {
            noises.push(Noise::Chirp);
        }
        if (was..self.t).contains(&WAIT) {
            noises.push(Noise::Rustle);
        }
    }

    pub fn draw(&self, out: &mut Vec<(Item, Mat4)>) {
        for b in &self.bats {
            let Some(at) = self.place(b, self.t) else { continue };
            let fly = self.t > b.wait;
            let next = self.place(b, self.t + 0.05).unwrap_or(at);
            let yaw = if fly { yaw_of(flat(next - at).normalize_or(vec2(0.0, -1.0))) } else { b.beat };
            // Kopfunter mit angelegten Flügeln, kurz vor dem Abflug zittern sie
            let (tip, flap) = if fly {
                (PI * (1.0 - smooth(0.0, 0.35, self.t - b.wait)) - 0.15, 0.75 * ((self.t - b.wait) * b.beat).sin() + 0.1)
            } else {
                (PI, 1.25 + 0.12 * smooth(0.0, 0.3, self.t) * (self.t * 40.0).sin())
            };
            let body = Mat4::from_scale_rotation_translation(Vec3::splat(1.7), Quat::from_rotation_y(yaw) * Quat::from_rotation_x(tip), PIT + at);
            out.push((Item::Flitter, body));
            for (item, s) in [(Item::FlitterLeft, 1.0), (Item::FlitterRight, -1.0)] {
                out.push((item, body * Mat4::from_rotation_translation(Quat::from_rotation_z(s * flap), vec3(s * 0.035, 0.02, 0.0))));
            }
        }
    }
}

/// Blick nach +Z, Flügel zu beiden Seiten.
pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (fur, skin, pink) = (vec3(0.74, 0.52, 0.44), vec3(0.66, 0.42, 0.50), vec3(0.86, 0.55, 0.55));
    if i == Item::Flitter {
        m.blob(Vec3::ZERO, vec3(0.050, 0.050, 0.085), 0.05, 2, false, fur, 0.3, 1);
        m.blob(vec3(0.0, 0.022, 0.095), Vec3::splat(0.046), 0.0, 2, false, fur * 1.15, 0.2, 2);
        m.blob(vec3(0.0, 0.010, 0.138), vec3(0.016, 0.013, 0.012), 0.0, 1, false, pink, 0.0, 3);
        for s in [-1.0, 1.0] {
            m.rod(vec3(0.026 * s, 0.050, 0.090), vec3(0.046 * s, 0.118, 0.085), 0.022, 0.003, 6, fur, 0.0);
            m.rod(vec3(0.027 * s, 0.056, 0.104), vec3(0.043 * s, 0.100, 0.098), 0.011, 0.002, 5, pink, 0.0);
            m.blob(vec3(0.021 * s, 0.032, 0.134), Vec3::splat(0.011), 0.0, 1, false, vec3(1.6, 1.3, 0.4), 0.0, 4);
            m.rod(vec3(0.016 * s, -0.01, -0.075), vec3(0.018 * s, -0.01, -0.118), 0.007, 0.004, 4, pink * 0.7, 0.0);
        }
        return m;
    }
    let s = if i == Item::FlitterLeft { 1.0 } else { -1.0 };
    let p = |x: f32, z: f32| vec3(x * s, 0.0, z);
    // Arm und Finger, dazwischen gespannte Haut mit gezacktem Rand
    let (root, wrist) = (p(0.0, 0.03), p(0.16, 0.075));
    let tips = [p(0.0, -0.075), p(0.10, -0.105), p(0.20, -0.085), p(0.30, -0.020)];
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        let notch = (tips[a] + tips[b]) / 2.0 + Vec3::Z * 0.030;
        let hub = if a == 0 { (root + wrist) / 2.0 } else { wrist };
        for side in [1.0, -1.0] {
            let up = Vec3::Y * 0.002 * side;
            m.plate([hub + up, tips[a] + up, notch + up, tips[b] + up], -Vec3::Y * side, skin * (1.0 + 0.12 * a as f32));
        }
    }
    for side in [1.0, -1.0] {
        let up = Vec3::Y * 0.002 * side;
        m.plate([root + up, wrist + up, tips[1] + up, tips[0] + up], -Vec3::Y * side, skin);
    }
    m.rod(root, wrist, 0.011, 0.008, 5, fur, 0.0);
    for t in &tips[1..] {
        m.rod(wrist, *t, 0.006, 0.003, 4, fur, 0.0);
    }
    m.rod(wrist, wrist + Vec3::Z * 0.028, 0.006, 0.001, 4, pink, 0.0);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Pad};
    use crate::geode::Geode;

    /// Alle fliegen auf, bleiben über den Köpfen und im Gang und sind bald draußen; beim nächsten Besuch hängen sie wieder da.
    #[test]
    fn bats_leave_the_cave() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            for id in 0..2 {
                let mut q = Geode::new(seed, id, &[], &mut g.player, &mut g.cam);
                let seen = |q: &Geode| { let mut out = Vec::new(); q.bats.draw(&mut out); out.iter().filter(|o| o.0 == Item::Flitter).map(|o| o.1.w_axis.truncate() - PIT).collect::<Vec<_>>() };
                assert_eq!(seen(&q).len(), MANY);
                let (mut close, mut time) = (f32::MAX, 0.0);
                for _ in 0..120 * 9 {
                    crate::grotto::Under::step(&mut q, &mut g.player, &mut g.sports, &mut g.cam, &mut g.bits, &Pad::default());
                    let all = seen(&q);
                    // Beim Zuschauen steht die Kamera im Gang und nicht im Tageslicht dahinter
                    assert!((g.cam.eye - PIT).z > -2.4, "Kamera draußen: {}", g.cam.eye - PIT);
                    time += if all.is_empty() { 0.0 } else { DT };
                    for at in all {
                        assert!(at.is_finite() && at.y < q.rock.high(flat(at)) && at.y > 1.5, "Welt {seed}, Höhle {id}: {at}, Decke {}", q.rock.high(flat(at)));
                        close = close.min(flat(at - (g.player.pos - PIT)).length());
                    }
                }
                assert!(seen(&q).is_empty() && (3.0..8.0).contains(&time) && close < 0.6, "Welt {seed}, Höhle {id}: {time} s, {close} m");
            }
        }
    }
}
