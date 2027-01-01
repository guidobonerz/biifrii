//! Ein Eiszapfen lässt den See zufrieren: Schlittschuhlaufen, Eisloch mit dem Hammer, Eisangeln.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::Model;
use crate::player::{Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Reichweite einer Eisfläche und wie lange sie wächst.
pub const REACH: f32 = 18.0;
const FREEZE: f32 = 4.5;
/// Oberkante über dem Wasserspiegel.
pub const TOP: f32 = 0.03;
/// So viele Stufen zeichnet der Renderer beim Wachsen.
const STEPS: f32 = 16.0;
/// Hammerschläge für ein Loch und sein Halbmesser.
pub const BLOWS: u32 = 3;
const HOLE: f32 = 0.42;
/// Meter auf dem Eis bis zu den ersten Punkten.
const GLIDE: f32 = 25.0;

pub struct Ice {
    pub pos: Vec3,
    pub t: f32,
}

impl Ice {
    pub fn reach(&self) -> f32 {
        REACH * (self.t / FREEZE).clamp(0.05, 1.0)
    }

    pub fn step(&self) -> u32 {
        ((self.t / FREEZE).min(1.0) * STEPS).ceil() as u32
    }

    /// Eisplatte aus Feldern überall dort, wo Seewasser ist; Rand leicht zerfranst.
    pub fn model(&self, w: &World) -> Model {
        let mut m = Model::default();
        let r = REACH * (self.step() as f32 / STEPS).max(0.05);
        let n = REACH.ceil() as i32;
        let (cx, cz) = (self.pos.x.round() as i32, self.pos.z.round() as i32);
        for (i, j) in (-n..n).flat_map(|i| (-n..n).map(move |j| (i, j))) {
            let k = hash(cx + i, cz + j, 77);
            let mid = vec2((cx + i) as f32 + 0.5, (cz + j) as f32 + 0.5);
            if mid.distance(flat(self.pos)) > r - 0.8 * unit(k) || !lake(w, mid, 0.75) {
                continue;
            }
            let at = |x: i32, z: i32| vec3((cx + i + x) as f32 - self.pos.x, TOP, (cz + j + z) as f32 - self.pos.z);
            // Blankes Eis mit helleren, verschneiten Stellen
            let c = if k.is_multiple_of(9) { vec3(0.66, 0.74, 0.80) } else { vec3(0.36, 0.55, 0.68) * (0.95 + 0.10 * unit(k >> 5)) };
            m.plate([at(0, 0), at(1, 0), at(1, 1), at(0, 1)], vec3(0.0, -50.0, 0.0), c);
            if k % 7 == 3 {
                // Feine Risse
                let d = Vec2::from_angle(unit(k >> 8) * TAU) * 0.5;
                let s = vec2(-d.y, d.x) * 0.05;
                let q = |v: Vec2| at(0, 0) + vec3(0.5 + v.x, 0.004, 0.5 + v.y);
                m.plate([q(-d - s), q(d - s), q(d + s), q(-d + s)], vec3(0.0, -50.0, 0.0), vec3(0.74, 0.80, 0.84));
            }
        }
        m
    }
}

/// Loch im Eis; `blows` zählt, bis es offen ist.
pub struct Hole {
    pub pos: Vec3,
    pub blows: u32,
}

/// Offenes Seewasser bei `p`, auch `r` weit ringsum.
fn lake(w: &World, p: Vec2, r: f32) -> bool {
    [Vec2::ZERO, vec2(r, 0.0), vec2(-r, 0.0), vec2(0.0, r), vec2(0.0, -r)].into_iter().any(|d| {
        let (h, rim, _) = w.sample(p.x + d.x, p.y + d.y);
        h < WATER && rim - h < 1.0
    }) && { let (h, rim, _) = w.sample(p.x, p.y); rim - h < 1.0 } && w.water(p.x, p.y) == WATER
}

impl Things {
    /// Oberfläche des Eises bei `p`.
    pub fn frozen(&self, p: Vec3) -> Option<f32> {
        self.ice.iter().any(|q| flat(q.pos - p).length() < q.reach() - 0.4).then_some(WATER + TOP)
    }

    /// Offenes Eisloch in Reichweite.
    pub fn ice_hole(&self, p: Vec3) -> Option<Vec3> {
        self.ice_holes.iter().filter(|h| h.blows >= BLOWS && flat(h.pos - p).length() < 2.0 && (h.pos.y - p.y).abs() < 0.8).map(|h| h.pos).next()
    }
}

fn on_ice(p: &Player, things: &Things, w: &World) -> bool {
    things.frozen(p.pos).is_some_and(|y| (p.pos.y - y).abs() < 0.1) && w.height(p.pos.x, p.pos.z) < WATER
}

pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    if on_ice(p, things, w) {
        if let Some(at) = things.ice_hole(p.pos) {
            out.insert(0, Offer::Cast(vec3(at.x, WATER, at.z)));
            return;
        }
        let q = flat(p.pos) + p.face * 0.95;
        // Nur wo darunter tiefes Wasser ist, aber nicht gleich neben einem anderen Loch
        let old = things.ice_holes.iter().any(|h| h.blows >= BLOWS && flat(h.pos).distance(q) < 2.5);
        if !old && w.height(q.x, q.y) < WATER - 0.5 && things.frozen(vec3(q.x, WATER, q.y)).is_some() {
            out.push(Offer::Fun(Fun::Chip(vec3(q.x, WATER + TOP, q.y))));
        }
    } else if s.icicles > 0 && let Some(q) = [2.0, 3.0, 4.5, 6.0].into_iter().map(|l| flat(p.pos) + p.face * l).find(|q| lake(w, *q, 0.0) && w.height(q.x, q.y) < WATER - 0.25) {
        if p.pos.y < WATER + 2.5 && things.frozen(vec3(q.x, WATER, q.y)).is_none() {
            out.push(Offer::Fun(Fun::Freeze(vec3(q.x, WATER, q.y))));
        }
    }
}

impl Sports {
    /// Wirft den Eiszapfen: Vom Ufer her friert der See zu.
    pub fn freeze(&mut self, at: Vec3, p: &Player, things: &mut Things, w: &World) {
        self.icicles -= 1;
        // Mitte weiter draußen, wenn dort noch Wasser ist
        let out = [11.0, 8.0, 5.0, 2.0].into_iter().map(|l| flat(at) + p.face * l).find(|q| lake(w, *q, 0.0)).unwrap_or(flat(at));
        things.ice.push(Ice { pos: vec3(out.x, WATER, out.y), t: 0.0 });
        self.plop = Some(at);
        self.points += 15;
        self.noises.push(Noise::Fizz);
        self.message = Some(("DER SEE FRIERT ZU! +15".to_string(), 3.0));
    }

    /// Ein Schlag mit dem Hammer aufs Eis; der letzte öffnet das Loch.
    pub fn chip_ice(&mut self, at: Vec3, things: &mut Things) -> bool {
        self.sparks = Some((at, false));
        self.noises.push(Noise::Crack);
        let i = things.ice_holes.iter().position(|h| h.pos.distance(at) < 1.0).unwrap_or_else(|| {
            things.ice_holes.push(Hole { pos: at, blows: 0 });
            things.ice_holes.len() - 1
        });
        let h = &mut things.ice_holes[i];
        h.blows += 1;
        if h.blows == BLOWS {
            self.points += 5;
            self.plop = Some(at);
            self.message = Some(("EIN EISLOCH! JETZT DIE ANGEL. +5".to_string(), 2.8));
        }
        h.blows >= BLOWS
    }
}

pub fn update(g: &mut Game) {
    for q in &mut g.things.ice {
        q.t += DT;
    }
    if let Some(q) = g.things.ice.iter().find(|q| q.t < FREEZE) {
        // Reif am wachsenden Rand
        let a = q.t * 40.0;
        let at = q.pos + vec3(a.cos(), 0.0, a.sin()) * q.reach();
        if lake(&g.world, flat(at), 0.0) && (q.t * 30.0) as i32 % 3 == 0 {
            g.burst(2, at + Vec3::Y * 0.1, 0.8, 0.9, Bits::Smoke);
        }
    }
    // Wer schwimmt, klettert auf das Eis
    if g.player.state == State::Swim && !g.player.deep && let Some(y) = g.things.frozen(g.player.pos) {
        g.player.enter(State::Ground);
        g.player.pos.y = y;
    }
    let ice = on_ice(&g.player, &g.things, &g.world);
    let p = &mut g.player;
    p.skates = ice && matches!(p.state, State::Ground) || p.skates && p.state == State::Air;
    // Eisiges Loch: Man rutscht nicht hinein
    if ice && let Some(h) = g.things.ice_holes.iter().find(|h| h.blows >= BLOWS && flat(h.pos - p.pos).length() < HOLE + 0.25) {
        let d = flat(p.pos - h.pos).normalize_or(Vec2::Y) * (HOLE + 0.25);
        (p.pos.x, p.pos.z) = (h.pos.x + d.x, h.pos.z + d.y);
    }
    if ice {
        let before = g.sports.skated;
        g.sports.skated += p.speed() * DT;
        if before < GLIDE && g.sports.skated >= GLIDE {
            g.sports.points += 15;
            g.sports.message = Some(("DU LÄUFST SCHLITTSCHUH! +15".to_string(), 2.6));
            g.sports.noises.push(Noise::Found);
        }
        if p.speed() > 6.0 && p.skid && (g.time * 40.0) as i32 % 2 == 0 {
            let at = p.pos;
            g.burst(1, at, 1.0, 0.8, Bits::Smoke);
        }
    }
    // Boote stecken fest
    let ice = &g.things.ice;
    for v in g.things.vehicles.iter_mut().filter(|v| v.kind == crate::drive::Ride::Boat && ice.iter().any(|q| flat(q.pos - v.pos).length() < q.reach())) {
        v.vel = Vec2::ZERO;
    }
}

/// Loch mit Eisbrocken am Rand.
pub fn hole_model() -> Model {
    let mut m = Model::default();
    m.disc(vec3(0.0, 0.010, 0.0), Vec3::Y, HOLE, 11, vec3(0.05, 0.20, 0.36), 0.0);
    for k in 0..11 {
        let a = Vec2::from_angle(k as f32 / 11.0 * TAU);
        let r = 0.05 + 0.04 * unit(hash(k, 3, 8));
        m.blob(vec3(a.x * (HOLE + 0.05), 0.02, a.y * (HOLE + 0.05)), vec3(r * 1.5, r, r * 1.5), 0.2, 1, true, vec3(0.84, 0.95, 1.0), 0.2, k);
    }
    m
}

/// Kufe unter dem Schuh.
pub fn skate_model() -> Model {
    let mut m = Model::default();
    m.cuboid(vec3(0.0, 0.012, 0.02), vec3(0.008, 0.022, 0.16), crate::models::STEEL * 1.2);
    for z in [-0.07, 0.10] {
        m.cuboid(vec3(0.0, 0.045, z), vec3(0.020, 0.015, 0.03), vec3(0.24, 0.26, 0.32));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Pad;
    use crate::inventory::Tool;
    use crate::player::Input;

    fn hold(g: &mut Game, n: i32, input: Input) {
        (0..n).for_each(|_| g.step_world(&input));
    }

    /// Stellt die Figur ans Ufer des Sees mit dem Sprungturm.
    fn shore(g: &mut Game) -> Vec2 {
        let q = *g.world.places();
        let d = q.tower.dir;
        let at = flat(q.tower.pos) + vec2(d.y, -d.x) * 3.2;
        let at = (0..60).map(|k| at + d * (k as f32 * 0.25 - 4.0)).find(|q| g.world.height(q.x, q.y) < 0.35).unwrap_or(at);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.face, g.player.vel) = (vec3(at.x, g.world.height(at.x, at.y), at.y), d, Vec3::ZERO);
        g.stream(usize::MAX);
        d
    }

    /// Vom Eiszapfen bis zum gefangenen Fisch.
    #[test]
    fn lakes_freeze_over() {
        for seed in 0..5 {
            let mut g = Game::new(seed);
            g.things.ducks.clear();
            let d = shore(&mut g);
            hold(&mut g, 20, Input::default());
            g.sports.tool = Tool::Icicle;
            assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Freeze(_)))));
            g.sports.icicles = 1;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Freeze(_)))), "Welt {seed}: {:?} {}", g.sports.offer(&g.player, &g.things, &g.world), g.player.pos);
            hold(&mut g, 3, Input { act: true, ..Default::default() });
            hold(&mut g, 120 * 6, Input::default());
            assert!(g.sports.icicles == 0 && g.things.ice.len() == 1 && !g.things.ice[0].model(&g.world).v.is_empty());
            // Hinaus aufs Eis und lange ausgleiten
            hold(&mut g, 170, Input { dir: d, run: true, ..Default::default() });
            assert!(g.player.state == State::Ground && g.player.skates && (g.player.pos.y - WATER - TOP).abs() < 0.02, "Welt {seed}: {:?} {}", g.player.state, g.player.pos);
            let (from, fast) = (g.player.pos, g.player.speed());
            hold(&mut g, 60, Input::default());
            assert!(fast > 5.0 && g.player.speed() > fast * 0.6 && g.player.pos.distance(from) > 2.0, "{fast} -> {}", g.player.speed());
            hold(&mut g, 60, Input { dir: -d, ..Default::default() });
            hold(&mut g, 400, Input::default());
            let c = g.things.ice[0].pos;
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (vec3(c.x, WATER + TOP, c.z), Vec3::ZERO);
            hold(&mut g, 20, Input::default());
            assert!(g.player.skates);
            // Loch schlagen
            g.sports.tool = Tool::Hammer;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Chip(_)))), "Welt {seed}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            hold(&mut g, 420, Input { act: true, ..Default::default() });
            hold(&mut g, 60, Input::default());
            assert!(g.things.ice_holes.len() == 1 && g.things.ice_holes[0].blows == BLOWS);
            // Angeln am Loch
            g.sports.tool = Tool::Rod;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Cast(_))));
            hold(&mut g, 2, Input { act: true, ..Default::default() });
            for _ in 0..120 * 12 {
                let act = g.sports.angling() == Some(true);
                hold(&mut g, 1, Input { act, ..Default::default() });
            }
            assert!(g.sports.fish >= 1, "Welt {seed}: kein Fisch");
        }
    }

    /// Das ganze Spiel läuft auf dem Eis weiter: rennen, springen, Haken schlagen.
    #[test]
    fn ice_carries_everywhere() {
        let mut g = Game::new(3);
        shore(&mut g);
        let at = flat(g.player.pos) + g.player.face * 10.0;
        g.things.ice.push(Ice { pos: vec3(at.x, WATER, at.y), t: 9.0 });
        for i in 0..120 * 25 {
            let a = Vec2::from_angle(i as f32 * 0.004);
            g.step(&Pad { mv: a, run: true, jump: i % 200 == 0, jump_held: i % 200 < 20, ..Default::default() });
            let h = g.world.height(g.player.pos.x, g.player.pos.z);
            assert!(g.player.pos.y >= h - 0.01 && g.player.pos.is_finite());
            if g.things.frozen(g.player.pos).is_some() {
                assert!(g.player.state != State::Swim, "eingebrochen bei {}", g.player.pos);
            }
        }
    }
}
