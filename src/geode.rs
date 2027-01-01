//! Edelsteinhöhle mitten in der Schluchtwand: In den Wänden stecken Steine zum Herausbrechen.

use crate::chest::Chest;
use crate::den::Glow;
use crate::game::{Bit, Bits, Camera, DT, Pad};
use crate::grotto::{Exit, Under};
use crate::mine::{Hollow, PIT, Tube, unit};
use crate::models::{Item, Model};
use crate::mummy::Tomb;
use crate::player::{Gesture, Player, State};
use crate::sports::{Noise, Sports};
use crate::things::flat;
use crate::world::hash;
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Steine je Höhle, Zeit zum Herausbrechen
pub const GEMS: usize = 12;
const BREAK: f32 = 0.8;
const KINDS: [Item; 4] = [Item::Ruby, Item::Sapphire, Item::Emerald, Item::Amethyst];

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

struct Gem {
    at: Vec3,
    out: Vec3,
    kind: usize,
}

pub struct Geode {
    /// Nummer des Baumstumpfs, unter dem sie liegt
    pub id: usize,
    pub rock: Hollow,
    gems: Vec<Gem>,
    left: Vec<bool>,
    gate: (Vec2, Vec2),
    niche: (Vec2, Vec2),
    pub tomb: Option<Tomb>,
    pub chest: Chest,
    pub bats: crate::flitter::Swarm,
    now: Option<usize>,
    work: Option<(usize, f32)>,
    held: bool,
}

impl Geode {
    pub fn new(seed: u32, id: usize, taken: &[(usize, usize)], p: &mut Player, cam: &mut Camera) -> Self {
        let g = Self::carve(seed, id, taken);
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.vel) = (None, 0.0, false, false, false, Vec3::ZERO);
        p.enter(State::Ground);
        p.tour = None;
        let (at, d) = g.gate;
        (p.pos, p.face) = (PIT + up3(at - d * 1.6, 0.0), -d);
        (cam.yaw, cam.pitch) = (p.face.x.atan2(-p.face.y), 0.24);
        cam.focus = p.pos + Vec3::Y * 1.2;
        cam.eye = cam.focus - up3(p.face, -0.3) * 1.2;
        g
    }

    fn carve(seed: u32, id: usize, taken: &[(usize, usize)]) -> Self {
        let seed = seed ^ (id as u32 + 1).wrapping_mul(0x9E37);
        let u = |k: i32| unit(hash(k, 17, seed));
        let side = if u(1) < 0.5 { 1.0 } else { -1.0 };
        // Vorraum, Gang, große Kammer, Nische
        let (a, b) = (vec2(0.0, 2.6), vec2(side * (1.5 + 2.0 * u(2)), 10.2 + 1.5 * u(3)));
        let d = Vec2::from_angle(TAU / 4.0 - side * (0.9 + 0.5 * u(4)));
        let c = b + d * 6.0;
        let gate = (vec2(0.0, -2.0), vec2(0.0, -1.0));
        let tubes = vec![
            Tube { a, b: a, r: 2.4, h: 3.6 },
            Tube { a: b, b, r: 3.9, h: 5.2 },
            Tube { a: c, b: c, r: 2.3, h: 3.6 },
            Tube { a: gate.0, b: a, r: 1.25, h: 2.8 },
            Tube { a, b, r: 1.45, h: 2.9 },
            Tube { a: b, b: c, r: 1.40, h: 2.9 },
        ];
        let rock = Hollow { seed, tubes };
        let niche = (c + d * 1.35, d);
        let (lo, hi) = rock.bounds();
        let mut gems: Vec<Gem> = Vec::new();
        for k in 0..4000 {
            if gems.len() == GEMS {
                break;
            }
            let h = hash(k, 29, seed);
            let mut q = lo + (hi - lo) * vec2(unit(h), unit(hash(k, 31, seed)));
            let y = 0.55 + 1.0 * unit(h >> 6);
            if !(-0.3..0.9).contains(&rock.depth(q)) {
                continue;
            }
            // Dorthin, wo das Gewölbe gerade die Höhe `y` hat
            for _ in 0..12 {
                q += rock.inward(q) * ((y - rock.high(q)) * 0.05).clamp(-0.1, 0.1);
            }
            let n = rock.inward(q);
            let fits = (rock.high(q) - y).abs() < 0.12 && n != Vec2::ZERO && q.distance(gate.0) > 2.2 && q.distance(niche.0) > 1.6;
            if fits && gems.iter().all(|g| vec2(g.at.x, g.at.z).distance(q) > 1.3) {
                gems.push(Gem { at: up3(q, y), out: up3(n, -0.15).normalize(), kind: gems.len() % KINDS.len() });
            }
        }
        let left = (0..gems.len()).map(|k| !taken.contains(&(id, k))).collect();
        let taken: Vec<Vec2> = gems.iter().map(|g| vec2(g.at.x, g.at.z)).collect();
        let chest = Chest::new(seed, &rock, (b, 3.9), &taken, a);
        let bats = crate::flitter::Swarm::new(seed, &rock, b, a, gate.0 + vec2(0.0, -0.45));
        Geode { bats, id, rock, gems, left, gate, niche, tomb: None, chest, now: None, work: None, held: true }
    }

    /// Hier steht der Sarkophag dieser Welt.
    pub fn bury(&mut self, done: bool) {
        self.tomb = Some(Tomb::new(self.niche.0, self.niche.1, done));
    }

    /// Für Prüfbilder: in die große Kammer oder vor den Sarkophag.
    pub fn visit(&self, tomb: bool, p: &mut Player, cam: &mut Camera) {
        let (at, d) = if tomb { (self.niche.0 - self.niche.1 * 1.5, self.niche.1) } else { (self.rock.tubes[1].a - vec2(0.0, 2.2), vec2(0.0, 1.0)) };
        (p.pos, p.face) = (PIT + up3(at, 0.0), d);
        (cam.yaw, cam.pitch) = (d.x.atan2(-d.y), 0.2);
        cam.focus = p.pos + Vec3::Y * 1.2;
    }
}

impl Under for Geode {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        p.gesture = Gesture::None;
        p.lean = Vec2::ZERO;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        self.bats.step(&mut s.noises);
        let press = pad.act && !self.held;
        self.held = pad.act;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.5, 0.9);
        cam.fov = 1.05;
        let busy = self.work.is_some() || self.chest.reading || self.tomb.as_ref().is_some_and(|t| t.busy());
        let pad = &if busy { Pad { mv: Vec2::ZERO, ..*pad } } else { *pad };
        let blocks: Vec<(Vec2, f32)> = self.tomb.iter().map(|t| t.block()).chain([self.chest.block()]).collect();
        let q = self.rock.stroll(&blocks, p, cam, pad);
        let far = |g: &Gem| vec2(g.at.x, g.at.z).distance(q);
        self.now = (0..self.gems.len()).filter(|k| !self.chest.reading && self.left[*k] && far(&self.gems[*k]) < 1.25).min_by(|a, b| far(&self.gems[*a]).total_cmp(&far(&self.gems[*b])));
        if let Some((k, t)) = self.work {
            let g = &self.gems[k];
            p.face = (vec2(g.at.x, g.at.z) - q).normalize_or(p.face);
            p.gesture = Gesture::Tug(t);
            self.work = Some((k, t + DT));
            if t + DT >= BREAK {
                (self.work, self.left[k]) = (None, false);
                s.gems.push((self.id, k));
                let have = self.left.iter().filter(|l| !**l).count();
                let all = have == self.gems.len();
                s.points += 10 + 50 * all as u32;
                s.noises.extend([Noise::Crack, Noise::Found]);
                s.message = Some((if all { "ALLE EDELSTEINE DIESER HÖHLE! +60".to_string() } else { format!("EDELSTEIN {have} VON {}! +10", self.gems.len()) }, 2.4));
                for i in 0..10 {
                    let h = hash(i, k as i32, 23);
                    let v = g.out * 1.5 + vec3(unit(h) - 0.5, 0.6 + unit(h >> 8), unit(h >> 16) - 0.5) * 2.0;
                    bits.push(Bit { pos: PIT + g.at, vel: v, life: 0.6, kind: if i % 2 == 0 { Bits::Spark } else { Bits::Party } });
                }
            }
        } else if let Some(k) = self.now.filter(|_| press) {
            self.work = Some((k, 0.0));
            s.noises.push(Noise::Crack);
        }
        let free = press && self.now.is_none() && self.work.is_none();
        let tomb = self.tomb.as_ref().is_some_and(|t| !t.offer().is_empty());
        self.chest.step(self.id, q, free && !tomb, p, s, bits);
        if let Some(t) = &mut self.tomb {
            t.step(q, free && !self.chest.reading, p, s);
        }
        if let Some(t) = &self.tomb {
            t.frame(&self.rock, p, cam);
        }
        self.rock.film(p, cam, pad);
        let (at, d) = self.gate;
        // Nicht durch das Tageslicht am Eingang zurückweichen, sonst ist das ganze Bild hell
        let out = |e: Vec3| (flat(e - PIT) - at).dot(d) - 0.25;
        let (near, far) = (out(cam.focus), out(cam.eye));
        if far > 0.0 && far > near {
            cam.eye = cam.focus.lerp(cam.eye, (-near / (far - near)).clamp(0.05, 1.0));
        }
        ((q - at).dot(d) > -0.75 && at.distance(q) < 1.6).then_some(Exit::Rope(self.id))
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        if self.work.is_some() {
            ""
        } else if self.now.is_some() {
            "EDELSTEIN HERAUSBRECHEN"
        } else if self.chest.reading {
            ""
        } else {
            // Wem die Mumie folgt, der kümmert sich erst um sie
            self.tomb.as_ref().map(|t| t.offer()).filter(|t| !t.is_empty()).unwrap_or(self.chest.offer())
        }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        (0.50, vec3(0.36, 0.33, 0.44))
    }

    fn mark(&self) -> Option<Vec3> {
        match self.now {
            Some(k) => self.work.is_none().then(|| PIT + self.gems[k].at + self.gems[k].out * 0.2 + Vec3::Y * 0.35),
            None => self.tomb.as_ref().and_then(|t| t.mark()).or_else(|| self.chest.mark()),
        }
    }

    fn shadow(&self) -> Option<f32> {
        Some(PIT.y + 0.07)
    }

    fn frames(&self, _: f32) -> Vec<(usize, Mat4)> {
        (0..2).map(|k| (k, Mat4::from_translation(PIT))).collect()
    }

    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        for (k, g) in self.gems.iter().enumerate().filter(|(k, _)| self.left[*k]) {
            let wag = if self.work.is_some_and(|w| w.0 == k) { 0.12 * (time * 24.0).sin() } else { 0.0 };
            let turn = Quat::from_rotation_arc(Vec3::Y, g.out) * Quat::from_rotation_z(wag);
            out.push((KINDS[g.kind], Mat4::from_scale_rotation_translation(Vec3::splat(1.75), turn, PIT + g.at)));
        }
        self.chest.draw(&mut out);
        self.bats.draw(&mut out);
        if let Some(t) = &self.tomb {
            t.draw(&mut out);
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        // Tageslicht am Eingang
        let (at, d) = self.gate;
        let (d3, side) = (up3(d, 0.0), up3(d.perp(), 0.0));
        let mut out = Vec::new();
        for (r, l, sun) in [(1.9, 0.55, false), (0.8, 0.50, true)] {
            let mid = PIT + up3(at, 1.2) + d3 * l;
            let p = |k: f32| { let a = Vec2::from_angle(k / 16.0 * TAU) * r; mid + side * a.x + Vec3::Y * a.y };
            for k in 0..8 {
                let k = 2.0 * k as f32;
                out.push(([mid, p(k), p(k + 1.0), p(k + 2.0)], if sun { Glow::Sun } else { Glow::Sky }, 1.1));
            }
        }
        out
    }
}

/// Fels und leuchtende Kristalle.
pub fn parts(q: &Geode) -> Vec<Model> {
    let (mut m, mut lights) = q.rock.shell();
    for (k, g) in q.gems.iter().enumerate() {
        // Splitter ringsum, zu fest zum Herausbrechen
        let (u, v) = (g.out.any_orthonormal_vector(), g.out.cross(g.out.any_orthonormal_vector()));
        for i in 0..5 {
            let h = hash(i, k as i32, 37);
            let a = Vec2::from_angle(i as f32 * 1.26 + unit(h)) * (0.34 + 0.22 * unit(h >> 8));
            let at = g.at + u * a.x + v * a.y - g.out * 0.02;
            lights.blob(at, Vec3::splat(0.035 + 0.04 * unit(h >> 14)), 0.3, 1, true, color(KINDS[(g.kind + (i == 4) as usize) % 4]) * 0.9, 0.0, i);
        }
        // Dunkle Fassung, sie bleibt als Loch zurück
        m.blob(g.at - g.out * 0.03, Vec3::splat(0.27), 0.3, 1, true, vec3(0.24, 0.20, 0.24), 0.4, k as i32);
        if k % 3 == 0 {
            crate::grotto::crystals(&mut lights, vec3(g.at.x, 0.03, g.at.z) + up3(flat(g.out), 0.0) * 0.1, vec3(g.out.x, 1.2, g.out.z).normalize(), k as i32, 0.4);
        }
    }
    vec![m, lights]
}

fn color(i: Item) -> Vec3 {
    match i {
        Item::Ruby => vec3(2.6, 0.35, 0.5),
        Item::Sapphire => vec3(0.4, 0.9, 2.9),
        Item::Emerald => vec3(0.4, 2.5, 0.9),
        _ => vec3(1.8, 0.6, 2.8),
    }
}

/// Geschliffener Stein, die Spitze zeigt nach +Y aus der Wand.
pub fn gem_model(i: Item) -> Model {
    let c = color(i);
    let mut m = Model::default();
    let p = |k: i32, r: f32, y: f32| up3(Vec2::from_angle(k as f32 / 6.0 * TAU) * r, y);
    for k in 0..6 {
        let shade = 0.72 + 0.14 * ((k * 2) % 5) as f32 / 2.0;
        m.plate([p(k, 0.05, -0.10), p(k + 1, 0.05, -0.10), p(k + 1, 0.15, 0.06), p(k, 0.15, 0.06)], Vec3::ZERO, c * shade * 0.8);
        m.plate([p(k, 0.15, 0.06), p(k + 1, 0.15, 0.06), p(k + 1, 0.085, 0.15), p(k, 0.085, 0.15)], Vec3::ZERO, c * shade);
        m.plate([p(k, 0.085, 0.15), p(k + 1, 0.085, 0.15), Vec3::Y * 0.15, Vec3::Y * 0.15], -Vec3::Y, c * 1.15);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    /// Alle Steine sind zu Fuß erreichbar, jeder zählt nur einmal, und am Licht geht es zum Seil zurück.
    #[test]
    fn gems_can_be_broken_out() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            for id in 0..2 {
                let mut q = Geode::new(seed, id, &[], &mut g.player, &mut g.cam);
                assert_eq!(q.gems.len(), GEMS, "Welt {seed}, Höhle {id}");
                let had = g.sports.points;
                for k in 0..GEMS {
                    let gem = &q.gems[k];
                    let at = vec2(gem.at.x, gem.at.z);
                    g.player.pos = PIT + up3(at + flat(gem.out).normalize() * 0.5, 0.0);
                    for i in 0..130 {
                        let pad = Pad { act: i == 3, ..Default::default() };
                        assert!(q.step(&mut g.player, &mut g.sports, &mut g.cam, &mut g.bits, &pad).is_none());
                    }
                }
                assert!(q.left.iter().all(|l| !l), "Welt {seed}, Höhle {id}: {:?}", q.left);
                assert_eq!(g.sports.points - had, GEMS as u32 * 10 + 50);
                assert!(Geode::carve(seed, id, &g.sports.gems).left.iter().all(|l| !l), "Steine wieder da");
                // Vom Vorraum geradewegs hinaus
                g.player.pos = PIT + up3(q.rock.tubes[0].a, 0.0);
                g.cam.yaw = 0.0;
                let exit = (0..600).find_map(|_| q.step(&mut g.player, &mut g.sports, &mut g.cam, &mut g.bits, &Pad { mv: vec2(0.0, -1.0), look: vec2(0.06, 0.0), ..Default::default() }));
                assert_eq!(exit, Some(Exit::Rope(id)));
            }
        }
    }
}
