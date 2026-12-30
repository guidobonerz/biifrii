//! Feuerwerk: Lunte, aufsteigende Raketen, leuchtende Sterne.

use crate::sports::Noise;
use crate::world::{hash, unit};
use macroquad::math::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Lunte, Abstand zwischen den Raketen, Steigzeit.
const FUSE: f32 = 1.5;
const PAUSE: f32 = 0.62;
const RISE: f32 = 1.35;
pub const SHELLS: u32 = 6;
/// Farbnummer für Weiß, darunter die Farben der Farbkugeln.
pub const WHITE: usize = 6;
const LIGHT: [Vec3; 7] = [
    vec3(1.0, 0.3, 0.3), vec3(1.0, 0.8, 0.25), vec3(0.3, 0.6, 1.0), vec3(1.0, 0.45, 0.8), vec3(0.35, 0.9, 0.5), vec3(1.0, 0.55, 0.2), vec3(0.9, 0.9, 1.0),
];

/// Batterie am Boden
pub struct Battery {
    pub pos: Vec3,
    pub dir: Vec2,
    t: f32,
    left: u32,
}

struct Shell {
    pos: Vec3,
    vel: Vec3,
    t: f32,
    k: u32,
}

pub struct Star {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    span: f32,
    pub color: usize,
    drag: f32,
    pub size: f32,
}

impl Star {
    /// Größe, zum Ende hin kleiner und funkelnd.
    pub fn glow(&self) -> f32 {
        let q = self.life / self.span;
        self.size * (q * 2.5).min(1.0) * if q < 0.45 && (self.life * 23.0 + self.vel.x * 9.0).sin() < -0.2 { 0.3 } else { 1.0 }
    }
}

#[derive(Default)]
pub struct Fireworks {
    pub batteries: Vec<Battery>,
    shells: Vec<Shell>,
    pub stars: Vec<Star>,
    /// Lichtschein auf der Landschaft
    pub flash: Vec3,
    pub noises: Vec<Noise>,
    pub bursts: u32,
    count: u32,
}

impl Fireworks {
    pub fn light(&mut self, pos: Vec3, dir: Vec2) {
        self.batteries.push(Battery { pos, dir, t: 0.0, left: SHELLS });
        self.noises.push(Noise::Fizz);
    }

    pub fn active(&self) -> bool {
        !self.batteries.is_empty() || !self.shells.is_empty() || !self.stars.is_empty()
    }

    fn star(&mut self, pos: Vec3, vel: Vec3, life: f32, color: usize, drag: f32, size: f32) {
        self.stars.push(Star { pos, vel, life, span: life, color, drag, size });
    }

    pub fn update(&mut self, dt: f32) {
        if !self.active() {
            self.flash = Vec3::ZERO;
            return;
        }
        let mut start = Vec::new();
        for b in &mut self.batteries {
            let before = b.t;
            b.t += dt;
            if b.left > 0 && b.t > FUSE + (SHELLS - b.left) as f32 * PAUSE {
                b.left -= 1;
                start.push((b.pos + Vec3::Y * 0.35, b.dir, true));
            } else if b.t < FUSE && (before * 40.0) as i32 != (b.t * 40.0) as i32 {
                start.push((b.pos + Vec3::Y * 0.38, b.dir, false));
            }
        }
        // Leere Batterien verschwinden nach einer Weile
        self.batteries.retain(|b| b.left > 0 || b.t < FUSE + SHELLS as f32 * PAUSE + 3.0);
        for (pos, dir, rocket) in start {
            self.count += 1;
            let r = |s: u32| unit(hash(self.count as i32, s as i32, 41));
            if rocket {
                // Schräg nach vorn, damit alles im Bild zerplatzt
                let side = vec2(-dir.y, dir.x) * (r(1) - 0.5) * 22.0;
                let to = dir * (24.0 + 8.0 * r(2)) + side;
                let vel = vec3(to.x, 13.0 + 6.0 * r(3), to.y) / RISE + Vec3::Y * 3.0 * RISE;
                self.shells.push(Shell { pos, vel, t: 0.0, k: self.count });
                self.noises.push(Noise::Whistle);
            } else {
                let vel = vec3(r(1) - 0.5, 0.6 + r(2), r(3) - 0.5) * 2.4;
                self.star(pos, vel, 0.3, if r(4) < 0.5 { 1 } else { WHITE }, 1.0, 0.03);
            }
        }
        let mut done = Vec::new();
        let mut trail = Vec::new();
        self.shells.retain_mut(|s| {
            let before = s.t;
            s.t += dt;
            s.vel.y -= 6.0 * dt;
            s.pos += s.vel * dt;
            if (before * 60.0) as i32 != (s.t * 60.0) as i32 {
                trail.push((s.pos, s.k));
            }
            if s.t >= RISE {
                done.push((s.pos, s.k));
            }
            s.t < RISE
        });
        for (pos, k) in trail {
            let r = unit(hash(k as i32, (pos.y * 50.0) as i32, 5));
            self.star(pos, vec3(r - 0.5, -1.5, 0.5 - r), 0.45, 1, 1.0, 0.09);
        }
        for (pos, k) in done {
            self.burst(pos, k);
        }
        for s in &mut self.stars {
            s.vel *= (-s.drag * dt).exp();
            s.vel.y -= 2.6 * dt;
            s.pos += s.vel * dt;
            s.life -= dt;
        }
        self.stars.retain(|s| s.life > 0.0);
        self.flash *= (-4.5 * dt).exp();
    }

    /// Vier Arten: zweifarbige Kugel, Ring mit Kern, goldene Weide, kleine Sträuße.
    fn burst(&mut self, at: Vec3, k: u32) {
        self.bursts += 1;
        self.noises.push(Noise::Bang);
        let r = |i: i32, s: u32| unit(hash(i, k as i32, s));
        let (a, b) = ((hash(k as i32, 1, 3) % 6) as usize, (hash(k as i32, 2, 3) % 7) as usize);
        let kind = k % 4;
        self.flash += LIGHT[if kind == 2 { 1 } else { a }] * 0.8;
        let n = 130;
        let turn = r(0, 9) * TAU;
        for i in 0..n {
            // Gleichmäßig auf der Kugel verteilt
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let w = i as f32 * 2.399_963;
            let q = (1.0 - y * y).sqrt();
            let d = vec3(q * w.cos(), y, q * w.sin());
            let wild = 0.9 + 0.2 * r(i, 7);
            match kind {
                0 => self.star(at, d * if i % 3 == 0 { 7.0 } else { 14.0 } * wild, 1.7 + 0.5 * r(i, 8), if i % 3 == 0 { b } else { a }, 1.6, 0.17),
                1 if i % 2 == 0 => {
                    let w = i as f32 / n as f32 * TAU;
                    let ring = vec3(w.cos(), w.sin() * 0.45 * turn.cos(), w.sin());
                    self.star(at, ring * 15.0, 1.7 + 0.3 * r(i, 8), a, 1.6, 0.19);
                }
                1 => self.star(at, d * 5.5 * wild, 1.4 + 0.4 * r(i, 8), WHITE, 1.6, 0.13),
                2 => self.star(at, (d + Vec3::Y * 0.25) * 10.0 * wild, 2.5 + 0.9 * r(i, 8), if i % 4 == 0 { WHITE } else { 1 }, 1.1, 0.15),
                _ => {
                    let c = i % 6;
                    let w = c as f32 / 6.0 * TAU + turn;
                    let heart = vec3(w.cos(), 0.6 * (w * 2.0).sin(), w.sin()) * 10.0;
                    self.star(at, heart + d * 3.6 * wild, 1.6 + 0.6 * r(i, 8), (a + c as usize) % 6, 1.4, 0.15);
                }
            }
        }
    }
}
