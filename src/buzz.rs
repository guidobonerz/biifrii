//! Bienen und dicke Hummeln an den Blumen, Libellen auf Mückenjagd über den Seen.

use crate::game::{DT, Game};
use crate::models::{self, Item, Model};
use crate::things::flat;
use crate::world::{CHUNK, Prop, PropKind, WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

const BEES: usize = 6;
const BUMBLES: usize = 3;
const DRAGONS: usize = 5;
/// So weit von der Figur sind noch Insekten unterwegs.
const FAR: f32 = 24.0;

pub struct Bee {
    pub pos: Vec3,
    vel: Vec3,
    face: f32,
    pub fat: bool,
    /// Blüte, zu der sie will
    pub bloom: Vec3,
    /// Restliche Zeit auf der Blüte
    pub sip: f32,
    n: i32,
    seed: u32,
}

pub struct Dragonfly {
    pub pos: Vec3,
    vel: Vec3,
    face: f32,
    to: Vec3,
    /// Steht in der Luft
    wait: f32,
    /// Jagt diesen Mückenschwarm
    prey: Option<usize>,
    pub caught: u32,
    n: i32,
    seed: u32,
}

/// Tanzende Mücken überm Wasser
pub struct Swarm {
    pub mid: Vec3,
    left: [bool; 7],
    back: f32,
}

#[derive(Default)]
pub struct Buzz {
    pub bees: Vec<Bee>,
    pub dragons: Vec<Dragonfly>,
    pub swarms: Vec<Swarm>,
    blooms: Vec<Vec3>,
    tick: i32,
}

/// Offenes Wasser eines Sees, kein Bach und kein Becken
fn lake(w: &World, q: Vec2) -> bool {
    let (h, rim, _) = w.sample(q.x, q.y);
    !w.salty(q) && rim - h < 0.3 && h < WATER - 0.35 && w.water(q.x, q.y) > WATER - 0.05 && !w.river.as_ref().is_some_and(|r| r.off(q) < 7.0) && w.surf.is_none_or(|s| flat(s.pos).distance(q) > crate::surf::EVEN + 2.0)
}

fn blooms(w: &World, p: Vec3) -> Vec<Vec3> {
    let c = (flat(p) / CHUNK as f32).floor().as_ivec2();
    (-1..=1).flat_map(|i| (-1..=1).map(move |j| (c.x + i, c.y + j))).filter_map(|k| w.chunks.get(&k)).flat_map(|c| &c.props).filter(|q| q.kind == PropKind::Flower && q.pos.distance(p) < FAR).flat_map(|q: &Prop| (0..3).map(|k| q.pos + models::turn(q) * (models::bloom(q.seed, k) * models::scale(q)))).collect()
}

/// Mücke `k` im Schwarm
fn midge(s: &Swarm, k: usize, t: f32) -> Vec3 {
    let a = k as f32 * 1.7;
    s.mid + vec3((t * 1.9 + a * 2.0).sin() * 0.34, (t * 3.1 + a).sin() * 0.26, (t * 2.3 + a * 3.0).cos() * 0.34)
}

impl Bee {
    fn step(&mut self, all: &[Vec3], dt: f32) {
        self.n += 1;
        let t = self.n as f32 * dt + unit(self.seed) * 50.0;
        if self.sip > 0.0 {
            self.sip -= dt;
            // Auf der Blüte trippeln
            self.pos += (self.bloom + Vec3::Y * 0.035 - self.pos) * (8.0 * dt).min(1.0);
            (self.vel, self.face) = (Vec3::ZERO, self.face + 0.9 * (t * 1.3).sin() * dt);
            if self.sip <= 0.0 {
                let h = hash(self.n, 3, self.seed);
                // Meistens zur Nachbarblüte, manchmal weiter
                let reach = if h % 4 == 0 { 14.0 } else { 3.0 };
                let near: Vec<Vec3> = all.iter().copied().filter(|b| (0.05..reach).contains(&b.distance(self.pos))).collect();
                self.bloom = near.get((h >> 4) as usize % near.len().max(1)).copied().unwrap_or(self.bloom);
            }
            return;
        }
        let d = self.bloom + Vec3::Y * 0.05 - self.pos;
        let far = flat(d).length();
        if d.length() < 0.07 {
            self.sip = if self.fat { 2.6 } else { 1.4 } * (0.6 + 0.8 * unit(hash(self.n, 4, self.seed)));
            return;
        }
        // Im Bogen und mit Schlenkern, die Hummel schwerfälliger
        let fast = if self.fat { 1.5 } else { 2.4 };
        let sway = smooth(0.2, 1.2, far) * if self.fat { 0.5 } else { 0.9 };
        let want = (d + Vec3::Y * (far * 0.45).min(0.7)).normalize_or_zero() * fast * (0.25 + 0.75 * smooth(0.0, 0.9, d.length())) + vec3((t * 5.1).sin(), 0.7 * (t * 6.7).sin(), (t * 4.3).cos()) * sway;
        self.vel += (want - self.vel) * (5.0 * dt).min(1.0);
        self.pos += self.vel * dt;
        let turn = (self.vel.x.atan2(self.vel.z) - self.face + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        self.face += turn * (7.0 * dt).min(1.0);
    }

    fn draw(&self, time: f32, out: &mut Vec<(Item, Mat4)>) {
        let size = if self.fat { 1.9 } else { 1.4 };
        let air = self.sip <= 0.0;
        let pitch = if air { -0.25 } else { 0.25 };
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_y(self.face) * Quat::from_rotation_x(pitch), self.pos);
        out.push((if self.fat { Item::Bumble } else { Item::Bee }, m));
        // So schnell, dass nur ein Flirren bleibt; auf der Blüte liegen sie an
        let flap = if air { 0.35 + 0.75 * (time * 190.0 + self.seed as f32).sin() } else { 0.25 };
        let sweep = if air { 0.25 } else { 1.0 };
        for s in [1.0, -1.0] {
            out.push((Item::BeeWing, m * Mat4::from_translation(vec3(0.016 * s, 0.036, 0.008)) * Mat4::from_scale(vec3(s, 1.0, 1.0)) * Mat4::from_rotation_y(sweep) * Mat4::from_rotation_z(flap)));
        }
    }
}

impl Dragonfly {
    fn step(&mut self, w: &World, swarms: &mut [Swarm], time: f32, dt: f32) {
        self.n += 1;
        if let Some(k) = self.prey {
            // Auf die nächste Mücke zu
            let s = &mut swarms[k];
            match (0..s.left.len()).filter(|i| s.left[*i]).min_by(|a, b| midge(s, *a, time).distance(self.pos).total_cmp(&midge(s, *b, time).distance(self.pos))) {
                Some(i) => {
                    self.to = midge(s, i, time);
                    if self.to.distance(self.pos) < 0.16 {
                        (s.left[i], s.back, self.prey, self.wait) = (false, 9.0, None, 0.5);
                        self.caught += 1;
                    }
                }
                None => self.prey = None,
            }
        } else if self.wait > 0.0 {
            self.wait -= dt;
            if self.wait <= 0.0 {
                let h = hash(self.n, 5, self.seed);
                let prey = (0..swarms.len()).filter(|k| swarms[*k].left.contains(&true) && swarms[*k].mid.distance(self.pos) < 14.0).min_by(|a, b| swarms[*a].mid.distance(self.pos).total_cmp(&swarms[*b].mid.distance(self.pos)));
                if h % 5 < 2 && prey.is_some() {
                    self.prey = prey;
                } else {
                    // Ruckartig an eine andere Stelle über dem See
                    let q = (0..8).map(|k| flat(self.pos) + Vec2::from_angle(unit(hash(self.n, 6 + k, self.seed)) * TAU) * (1.5 + 5.0 * unit(h >> 6))).find(|q| (1..=4).all(|k| lake(w, flat(self.pos).lerp(*q, k as f32 / 4.0))));
                    if let Some(q) = q {
                        self.to = vec3(q.x, WATER + 0.35 + 1.1 * unit(h >> 12), q.y);
                    } else {
                        self.wait = 0.4;
                    }
                }
            }
        }
        let d = self.to - self.pos;
        let want = if self.prey.is_none() && self.wait > 0.0 { d * 3.0 } else { d.normalize_or_zero() * (d.length() * 7.0).min(7.5) };
        self.vel += (want - self.vel) * (9.0 * dt).min(1.0);
        self.pos += self.vel * dt;
        self.pos.y = self.pos.y.max(WATER + 0.15);
        if self.prey.is_none() && self.wait <= 0.0 && d.length() < 0.15 {
            self.wait = 0.5 + 1.8 * unit(hash(self.n, 7, self.seed));
        }
        if flat(self.vel).length() > 0.5 {
            let turn = (self.vel.x.atan2(self.vel.z) - self.face + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            self.face += turn * (14.0 * dt).min(1.0);
        }
    }

    fn draw(&self, time: f32, out: &mut Vec<(Item, Mat4)>) {
        let t = time + unit(self.seed) * 20.0;
        let pitch = (flat(self.vel).length() * 0.05).min(0.35);
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.5), Quat::from_rotation_y(self.face) * Quat::from_rotation_x(pitch), self.pos + Vec3::Y * 0.02 * (t * 2.7).sin());
        out.push((if self.seed % 2 == 0 { Item::Dragonfly } else { Item::DragonflyRed }, m));
        // Vorder- und Hinterflügel schlagen gegeneinander
        for (z, phase, sweep) in [(0.055, 0.0, -0.12), (0.020, 2.2, 0.20)] {
            let flap = 0.10 + 0.42 * (t * 120.0 + phase).sin();
            for s in [1.0, -1.0] {
                out.push((Item::DragonflyWing, m * Mat4::from_translation(vec3(0.010 * s, 0.022, z)) * Mat4::from_scale(vec3(s, 1.0, 1.0)) * Mat4::from_rotation_y(sweep) * Mat4::from_rotation_z(flap)));
            }
        }
    }
}

pub fn update(g: &mut Game) {
    let mut q = std::mem::take(&mut g.things.buzz);
    q.tick += 1;
    let me = g.player.pos;
    let (w, day) = (&g.world, g.night < 0.5);
    if q.tick % 60 == 1 {
        q.blooms = if day { blooms(w, me) } else { Vec::new() };
        q.bees.retain(|b| b.pos.distance(me) < FAR + 6.0 && day);
        for k in 0..2 {
            let fat = k == 0;
            if q.bees.iter().filter(|b| b.fat == fat).count() < if fat { BUMBLES } else { BEES } && !q.blooms.is_empty() {
                let h = hash(q.tick, k, w.seed ^ 31);
                let at = q.blooms[(h >> 3) as usize % q.blooms.len()];
                q.bees.push(Bee { pos: at + Vec3::Y * 0.04, vel: Vec3::ZERO, face: unit(h) * TAU, fat, bloom: at, sip: 1.0 + unit(h >> 9), n: 0, seed: h });
            }
        }
    }
    if q.tick % 12 == 0 {
        q.swarms.retain(|s| s.mid.distance(me) < FAR + 8.0);
        let alive: Vec<Vec3> = q.swarms.iter().map(|s| s.mid).collect();
        q.dragons.retain(|d| d.pos.distance(me) < FAR + 8.0 && day);
        // Schwärme können weggefallen sein, die Jagd beginnt dann neu
        q.dragons.iter_mut().filter(|d| d.prey.is_some_and(|k| alive.get(k).is_none_or(|m| m.distance(d.to) > 1.0))).for_each(|d| (d.prey, d.wait) = (None, 0.3));
        let h = hash(q.tick, 9, w.seed ^ 33);
        let at = flat(me) + Vec2::from_angle(unit(h) * TAU) * FAR * (0.15 + 0.8 * unit(h >> 8));
        if day && lake(w, at) {
            if q.swarms.len() < 3 && q.swarms.iter().all(|s| flat(s.mid).distance(at) > 7.0) {
                q.swarms.push(Swarm { mid: vec3(at.x, WATER + 0.9 + 0.5 * unit(h >> 14), at.y), left: [true; 7], back: 0.0 });
            } else if q.dragons.len() < DRAGONS {
                let pos = vec3(at.x, WATER + 0.7, at.y);
                q.dragons.push(Dragonfly { pos, vel: Vec3::ZERO, face: unit(h >> 5) * TAU, to: pos, wait: 0.6, prey: None, caught: 0, n: 0, seed: h });
            }
        }
    }
    for s in &mut q.swarms {
        s.back -= DT;
        if s.back <= 0.0 {
            s.left = [true; 7];
        }
    }
    for d in &mut q.dragons {
        d.step(w, &mut q.swarms, g.time, DT);
    }
    for b in &mut q.bees {
        b.step(&q.blooms, DT);
    }
    g.things.buzz = q;
}

/// Wie nah Biene, Hummel, Libelle und grasende Kuh sind: 1 direkt am Ohr, 0 außer Hörweite.
pub fn nearby(g: &Game) -> [f32; 4] {
    if g.home || g.player.deep {
        return [0.0; 4];
    }
    let ear = g.player.pos + Vec3::Y * 1.3 * g.player.size();
    let (q, mut out) = (&g.things.buzz, [0.0f32; 4]);
    let mut hear = |k: usize, at: Vec3, reach: f32| {
        let v = (1.0 - at.distance(ear) / reach).max(0.0);
        out[k] = out[k].max(v * v);
    };
    // Auf der Blüte sind sie still
    q.bees.iter().filter(|b| b.sip <= 0.0).for_each(|b| hear(b.fat as usize, b.pos, if b.fat { 7.0 } else { 5.0 }));
    q.dragons.iter().for_each(|d| hear(2, d.pos, 7.0));
    g.things.cows.iter().filter(|c| c.grazes()).for_each(|c| hear(3, c.pos + Vec3::Y * 0.3, 8.0));
    out
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let q = &g.things.buzz;
    let near = |p: Vec3, d: f32| p.distance(g.cam.eye) < d;
    q.bees.iter().filter(|b| near(b.pos, 22.0)).for_each(|b| b.draw(g.time, out));
    q.dragons.iter().filter(|b| near(b.pos, 32.0)).for_each(|b| b.draw(g.time, out));
    for s in q.swarms.iter().filter(|s| near(s.mid, 18.0)) {
        out.extend((0..s.left.len()).filter(|k| s.left[*k]).map(|k| (Item::Midge, Mat4::from_translation(midge(s, k, g.time)))));
    }
}

// ---------- Körper ----------

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ball = |m: &mut Model, at: Vec3, r: Vec3, rough: f32, c: Vec3| m.blob(at, r, rough, 2, false, c, if rough > 0.0 { 0.8 } else { 0.2 }, 13);
    let (black, yellow) = (vec3(0.09, 0.07, 0.07), vec3(0.98, 0.74, 0.14));
    match i {
        Item::Bee => {
            m.loft(&[(-0.075, 0.002, 0.002), (-0.055, 0.016, 0.015), (-0.030, 0.024, 0.022), (-0.008, 0.021, 0.020), (0.004, 0.008, 0.008)].map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y)), 5, 12, &|p| if (p.z * 46.0).rem_euclid(1.0) < 0.48 { black } else { yellow }, 0.2);
            ball(&mut m, vec3(0.0, 0.006, 0.018), vec3(0.021, 0.021, 0.022), 0.10, vec3(0.78, 0.54, 0.20));
            ball(&mut m, vec3(0.0, 0.000, 0.046), vec3(0.016, 0.017, 0.013), 0.0, black);
            feelers(&mut m, 0.050, 0.014, black);
        }
        Item::Bumble => {
            // Rund und pelzig: schwarz, gelbe Binden, weißes Ende
            ball(&mut m, vec3(0.0, 0.0, -0.030), vec3(0.037, 0.035, 0.042), 0.12, black);
            ball(&mut m, vec3(0.0, 0.002, -0.018), vec3(0.039, 0.037, 0.012), 0.10, yellow);
            ball(&mut m, vec3(0.0, -0.002, -0.062), vec3(0.025, 0.024, 0.018), 0.12, vec3(0.96, 0.95, 0.90));
            ball(&mut m, vec3(0.0, 0.006, 0.018), vec3(0.032, 0.031, 0.026), 0.12, black);
            ball(&mut m, vec3(0.0, 0.010, 0.030), vec3(0.030, 0.028, 0.012), 0.10, yellow);
            ball(&mut m, vec3(0.0, 0.000, 0.052), vec3(0.018, 0.019, 0.014), 0.0, black);
            feelers(&mut m, 0.056, 0.016, black);
        }
        Item::BeeWing => {
            m.gem(vec3(0.034, 0.0, -0.004), Vec3::X * 0.036, Vec3::Y * 0.001, Vec3::Z * 0.014, vec3(0.86, 0.92, 0.97));
            m.gem(vec3(0.024, 0.0, -0.020), vec3(0.022, 0.0, -0.008), Vec3::Y * 0.001, vec3(0.004, 0.0, 0.009), vec3(0.78, 0.86, 0.93));
        }
        Item::Dragonfly | Item::DragonflyRed => {
            let (c, d) = if i == Item::Dragonfly { (vec3(0.12, 0.55, 0.92), vec3(0.06, 0.20, 0.34)) } else { (vec3(0.92, 0.24, 0.16), vec3(0.40, 0.10, 0.08)) };
            m.loft(&[(-0.215, 0.007, 0.007), (-0.195, 0.011, 0.009), (-0.10, 0.008, 0.008), (-0.01, 0.010, 0.010), (0.010, 0.004, 0.004)].map(|(z, x, y)| (vec3(0.0, 0.004, z), x, y, y)), 6, 8, &|p| if (p.z * 34.0).rem_euclid(1.0) < 0.25 { d } else { c }, 0.1);
            ball(&mut m, vec3(0.0, 0.006, 0.040), vec3(0.018, 0.022, 0.038), 0.0, d.lerp(c, 0.5));
            for s in [-1.0, 1.0] {
                // Fast nur Augen
                ball(&mut m, vec3(0.013 * s, 0.010, 0.088), Vec3::splat(0.017), 0.0, vec3(0.20, 0.72, 0.46));
                for k in 0..3 {
                    let z = 0.060 - 0.018 * k as f32;
                    m.rod(vec3(0.010 * s, -0.010, z), vec3(0.026 * s, -0.030, z + 0.012), 0.002, 0.0015, 4, black, 0.0);
                }
            }
        }
        Item::DragonflyWing => {
            m.gem(vec3(0.082, 0.0, 0.0), Vec3::X * 0.086, Vec3::Y * 0.0012, Vec3::Z * 0.017, vec3(0.80, 0.91, 0.97));
            m.gem(vec3(0.140, 0.002, 0.010), Vec3::X * 0.011, Vec3::Y * 0.001, Vec3::Z * 0.004, vec3(0.16, 0.14, 0.16));
        }
        // Mücke
        _ => m.gem(Vec3::ZERO, Vec3::X * 0.011, Vec3::Y * 0.011, Vec3::Z * 0.016, vec3(0.13, 0.12, 0.13)),
    }
    m
}

fn feelers(m: &mut Model, z: f32, wide: f32, c: Vec3) {
    for s in [-1.0, 1.0] {
        m.rod(vec3(0.005 * s, 0.014, z), vec3(wide * s, 0.030, z + 0.018), 0.0018, 0.0014, 4, c, 0.0);
        for k in 0..3 {
            let b = 0.026 - 0.016 * k as f32;
            m.rod(vec3(wide * s, -0.014, b), vec3(wide * 1.4 * s, -0.036, b - 0.004), 0.0024, 0.0016, 4, c, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{Input, State};

    /// Bienen und Hummeln gehen von Blüte zu Blüte; nachts schlafen sie.
    #[test]
    fn bees_visit_flowers() {
        let (mut thin, mut fat) = (0, 0);
        for seed in 0..6 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            let mut seen = std::collections::HashSet::new();
            for _ in 0..120 * 40 {
                g.step_world(&Input::default());
                for b in &g.things.buzz.bees {
                    assert!(b.pos.is_finite() && b.pos.y > g.world.height(b.pos.x, b.pos.z), "Welt {seed}: Biene im Boden bei {}", b.pos);
                    if b.sip > 0.0 && seen.insert((b.seed, b.bloom.x.to_bits())) {
                        if b.fat { fat += 1 } else { thin += 1 }
                    }
                }
            }
            g.night = 1.0;
            (0..70).for_each(|_| g.step_world(&Input::default()));
            assert!(g.things.buzz.bees.is_empty() || g.night < 0.5);
        }
        let mut g = Game::new(1);
        g.things.buzz.dragons.clear();
        assert!(nearby(&g)[..3] == [0.0; 3]);
        let at = g.player.pos + Vec3::Y * 1.3;
        g.things.buzz.dragons.push(Dragonfly { pos: at, vel: Vec3::ZERO, face: 0.0, to: at, wait: 1.0, prey: None, caught: 0, n: 0, seed: 1 });
        assert!(nearby(&g)[2] > 0.95);
        g.player.pos.x += 9.0;
        assert!(nearby(&g)[2] == 0.0);
        println!("Besuche: Bienen {thin}, Hummeln {fat}");
        assert!(thin > 30 && fat > 10, "{thin} {fat}");
    }

    /// Libellen gibt es nur über Seen, und sie fangen dort Mücken.
    #[test]
    fn dragonflies_hunt_over_lakes() {
        let mut caught = 0;
        for seed in 0..5 {
            let mut g = Game::new(seed);
            // Am Badesee, denn übers Meer fliegen sie nicht
            let b = g.world.places().tower.place(0.0, 9.0);
            let b = vec3(b.x, WATER, b.y);
            g.player.enter(State::Swim);
            g.player.pos = b;
            g.stream(usize::MAX);
            let mut best = 0;
            for _ in 0..120 * 40 {
                g.step_world(&Input::default());
                let q = &g.things.buzz;
                assert!(q.dragons.iter().all(|d| d.pos.y > WATER && g.world.height(d.pos.x, d.pos.z) < WATER + 0.1), "Welt {seed}: Libelle über Land");
                best = best.max(q.dragons.iter().map(|d| d.caught).sum::<u32>());
            }
            caught += best;
        }
        println!("{caught} Mücken gefangen");
        assert!(caught >= 10);
    }
}
