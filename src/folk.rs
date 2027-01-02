//! Waldbewohner im Urwald: Füchse, Dachse, Igel und Eulen. Sie tun niemandem etwas, der Fuchs ist
//! sogar neugierig und kommt näher, solange niemand rennt.

use crate::game::{DT, Game};
use crate::grove::Part;
use crate::hen::Feet;
use crate::models::{Item, Model};
use crate::player::{Player, State};
use crate::sports::Noise;
use crate::things::{Things, flat};
use crate::world::{World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Fox,
    Badger,
    Hedgehog,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Rest,
    Roam,
    /// Schaut zur Figur
    Look,
    /// Kommt neugierig näher
    Follow,
    Flee,
}

/// So viele von jeder Art leben im Wald.
const MANY: [(Kind, usize); 3] = [(Kind::Fox, 3), (Kind::Badger, 2), (Kind::Hedgehog, 5)];
/// So weit vom Waldrand weg sind sie noch da.
const AWAKE: f32 = 30.0;

impl Kind {
    /// Größe, halbe Breite, Tempo gemächlich und auf der Flucht
    fn build(self) -> (f32, f32, f32, f32) {
        match self {
            Kind::Fox => (0.76, 0.24, 1.1, 6.2),
            Kind::Badger => (0.62, 0.28, 0.75, 3.4),
            Kind::Hedgehog => (0.36, 0.14, 0.30, 0.30),
        }
    }

    /// So nah muss man kommen, damit es als angeschlichen gilt.
    fn close(self) -> f32 {
        match self { Kind::Fox => 2.8, Kind::Badger => 2.2, Kind::Hedgehog => 1.3 }
    }
}

pub struct Folk {
    pub kind: Kind,
    feet: Feet,
    pub mood: Mood,
    t: f32,
    n: i32,
    goal: Vec2,
    gait: f32,
    clock: f32,
    /// Igel: eingerollt (0..1)
    curl: f32,
    seed: u32,
    met: bool,
}

struct Owl {
    at: Vec3,
    yaw: f32,
    /// Kopfdrehung gegenüber dem Körper
    head: f32,
    seed: u32,
}

#[derive(Default)]
pub struct Band {
    pub folk: Vec<Folk>,
    owls: Vec<Owl>,
}

/// Kürzester Weg von einem Winkel zum anderen.
fn arc(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Folk {
    pub fn pos(&self) -> Vec3 {
        self.feet.pos
    }

    pub fn width(&self) -> f32 {
        self.kind.build().1 * 1.3
    }

    fn aim(&mut self, w: &World, d: Vec2, l: f32) {
        let here = flat(self.feet.pos);
        let home = w.grove.as_ref();
        let ok = |q: &Vec2| home.is_some_and(|g| g.holds(*q)) && w.height(q.x, q.y) > w.water(q.x, q.y) + 0.1;
        let mid = home.map_or(here, |g| flat(g.spot.pos));
        self.goal = [0.0, 0.6, -0.6, 1.3, -1.3, 2.1, -2.1].into_iter().map(|a| here + Vec2::from_angle(a).rotate(d) * l).find(ok).unwrap_or(here.lerp(mid, 0.2));
    }

    /// Ein Schritt; `true`: Die Figur ist ihm gerade ganz nah gekommen.
    fn step(&mut self, w: &World, things: &Things, p: &Player, dt: f32) -> bool {
        (self.t, self.clock) = (self.t - dt, self.clock + dt);
        let (_, wide, slow, fast) = self.kind.build();
        let to = flat(p.pos - self.feet.pos);
        let l = to.length();
        let loud = p.speed() > 4.3 || p.ride.is_some();
        let level = (p.pos.y - self.feet.pos.y).abs() < 5.0;
        // Der Igel rollt sich ein, statt wegzulaufen
        let scared = self.kind == Kind::Hedgehog && level && l < if loud { 3.5 } else { 0.9 };
        self.curl += (scared as u8 as f32 - self.curl) * (if scared { 8.0 } else { 0.8 } * dt).min(1.0);
        let fear = match self.kind { Kind::Fox if loud => 9.0, Kind::Badger if loud => 6.5, Kind::Hedgehog => 0.0, _ => 1.1 };
        if level && l < fear && (self.mood != Mood::Flee || self.t < 0.3) {
            (self.mood, self.t) = (Mood::Flee, 2.6);
            self.aim(w, -to.normalize_or(Vec2::Y), 16.0);
        } else if self.kind == Kind::Fox && !loud && level && (4.5..17.0).contains(&l) && matches!(self.mood, Mood::Rest | Mood::Roam) && self.n % 3 != 1 {
            (self.mood, self.t) = (Mood::Follow, 5.0);
        } else if level && l < 7.0 && matches!(self.mood, Mood::Rest | Mood::Roam) && self.n % 2 == 0 {
            (self.mood, self.t) = (Mood::Look, 2.5);
            self.n += 1;
        }
        if self.mood == Mood::Follow {
            self.goal = flat(p.pos);
            if l < 4.0 {
                (self.mood, self.t) = (Mood::Look, 3.5);
                self.n += 1;
            }
        }
        if self.t <= 0.0 {
            self.n += 1;
            let k = hash(self.n, 9, self.seed);
            (self.mood, self.t) = if self.mood == Mood::Roam { (Mood::Rest, 1.5 + 3.5 * unit(k >> 4)) } else { (Mood::Roam, 7.0) };
            if self.mood == Mood::Roam {
                self.aim(w, Vec2::from_angle(unit(k >> 8) * TAU), 3.0 + 7.0 * unit(k >> 14));
            }
        }
        let d = self.goal - flat(self.feet.pos);
        let want = match self.mood {
            Mood::Rest | Mood::Look => 0.0,
            _ if d.length() < 0.4 => 0.0,
            Mood::Roam => slow,
            Mood::Follow => slow * 1.25,
            Mood::Flee => fast,
        } * (1.0 - self.curl).powi(2);
        if want == 0.0 && self.mood == Mood::Roam && self.curl < 0.1 {
            self.t = 0.0;
        }
        if self.mood == Mood::Look && l > 0.1 {
            let a = self.feet.face.angle_between(to / l);
            self.feet.face = Vec2::from_angle(a.clamp(-3.0 * dt, 3.0 * dt)).rotate(self.feet.face).normalize_or(Vec2::Y);
        }
        let was = self.feet.pos;
        let went = self.feet.go(w, things, d.normalize_or(self.feet.face), want, wide, dt);
        if want > 0.0 && !went && self.feet.speed < 0.05 {
            let k = hash(self.clock.to_bits() as i32, 4, self.seed);
            self.aim(w, Vec2::from_angle(unit(k) * TAU), 6.0);
            self.mood = Mood::Roam;
        }
        self.gait += flat(self.feet.pos - was).length();
        let near = !self.met && !loud && level && l < self.kind.close() && self.mood != Mood::Flee && p.state == State::Ground;
        self.met |= near;
        near
    }

    fn draw(&self, w: &World, out: &mut Vec<(Item, Mat4)>) {
        let (size, _, slow, fast) = self.kind.build();
        let size = size * (0.9 + 0.2 * unit(self.seed >> 11));
        let n = w.normal(self.feet.pos.x, self.feet.pos.z);
        let turn = Quat::from_rotation_arc(Vec3::Y, n.lerp(Vec3::Y, 0.4).normalize()) * Quat::from_rotation_y(self.feet.face.x.atan2(self.feet.face.y));
        let moving = (self.feet.speed / slow).min(1.0);
        let run = smooth(slow * 1.5, fast.max(slow * 1.6), self.feet.speed);
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, self.feet.pos);
        if self.kind == Kind::Hedgehog {
            // Watschelt; eingerollt bleibt eine Kugel, das Gesicht nach unten
            let a = self.gait * 26.0;
            let tilt = Mat4::from_rotation_z(0.10 * a.sin() * moving) * Mat4::from_translation(Vec3::Y * 0.02 * (a * 2.0).cos().abs() * moving);
            let sniff = 0.05 * (self.clock * 5.0).sin() * (1.0 - moving);
            let roll = Mat4::from_translation(Vec3::Y * 0.5) * Mat4::from_rotation_x(0.95 * self.curl + sniff) * Mat4::from_scale(vec3(1.0, 1.0, 1.0 - 0.22 * self.curl)) * Mat4::from_translation(Vec3::Y * -(0.5 + 0.08 * self.curl));
            out.push((Item::Hedgehog, base * tilt * roll));
            return;
        }
        let fox = self.kind == Kind::Fox;
        let a = self.gait * if fox { 7.5 - 3.5 * run } else { 9.5 } / size;
        let breath = 0.006 * (self.clock * 2.4).sin();
        let bob = moving * (0.015 * (a * 2.0).sin() + 0.10 * run * a.sin().max(0.0));
        let body = base * Mat4::from_translation(Vec3::Y * (bob + breath)) * Mat4::from_rotation_x(-0.10 * run * a.cos());
        let (trunk, fore, hind, front, back) = if fox {
            (Item::Fox, Item::FoxFore, Item::FoxHind, vec3(0.111, 0.43, 0.262), vec3(0.109, 0.43, -0.230))
        } else {
            (Item::Badger, Item::BadgerFore, Item::BadgerHind, vec3(0.199, 0.30, 0.181), vec3(0.210, 0.30, -0.491))
        };
        out.push((trunk, body));
        for (k, (part, at, side)) in [(fore, front, 1.0), (fore, front, -1.0), (hind, back, 1.0), (hind, back, -1.0)].into_iter().enumerate() {
            // Im Kreuzgang, auf der Flucht vorn und hinten gemeinsam
            let phase = a + [0.0, PI, PI, 0.0][k] * (1.0 - run) + if k > 1 { PI * run } else { 0.0 };
            let swing = moving * (0.42 + 0.35 * run) * phase.sin();
            out.push((part, body * Mat4::from_translation(vec3(at.x * side, at.y, at.z)) * Mat4::from_rotation_x(-swing) * Mat4::from_scale(vec3(side, 1.0, 1.0))));
        }
    }
}

impl Band {
    /// Bevölkert den Wald, sobald jemand in die Nähe kommt.
    fn settle(&mut self, w: &World, me: Vec3) {
        let Some(g) = w.grove.as_ref().filter(|g| g.off(flat(me)) < AWAKE) else {
            self.folk.clear();
            self.owls.clear();
            return;
        };
        if !self.folk.is_empty() {
            return;
        }
        self.owls = g.perches().into_iter().enumerate().map(|(k, (at, yaw))| Owl { at, yaw, head: 0.0, seed: hash(k as i32, 3, w.seed) }).collect();
        for (kind, many) in MANY {
            let spots = (0..400).filter_map(|k| {
                let h = hash(k, kind as i32, w.seed ^ 101);
                let q = flat(g.spot.pos) + Vec2::from_angle(unit(h) * TAU) * 46.0 * unit(h >> 7).sqrt();
                let y = w.height(q.x, q.y);
                let mut out = vec3(q.x, y, q.y);
                let ok = y > w.water(q.x, q.y) + 0.15 && w.slope(q.x, q.y, 0.4).length() < 0.5 && g.solids().iter().all(|s| !s.covers(q, 0.6)) && !w.keep_out(&mut out, 0.4) && flat(me).distance(q) > 8.0;
                ok.then_some((vec3(q.x, y, q.y), h))
            });
            self.folk.extend(spots.take(many).map(|(pos, seed)| {
                let feet = Feet { pos, face: Vec2::from_angle(unit(seed >> 3) * TAU), speed: 0.0, walk: 0.0 };
                Folk { kind, feet, mood: Mood::Rest, t: 3.0 * unit(seed >> 5), n: 0, goal: flat(pos), gait: 0.0, clock: 9.0 * unit(seed >> 9), curl: 0.0, seed, met: false }
            }));
        }
    }
}

pub fn update(g: &mut Game) {
    let mut band = std::mem::take(&mut g.things.band);
    band.settle(&g.world, g.player.pos);
    for c in &mut band.folk {
        if c.step(&g.world, &g.things, &g.player, DT) {
            g.sports.points += 10;
            g.sports.stalked += 1;
            g.sports.noises.push(Noise::Found);
            g.sports.message = Some((match c.kind {
                Kind::Fox => "DER FUCHS IST GENAUSO NEUGIERIG WIE DU! +10",
                Kind::Badger => "EIN DACHS! ER LÄSST SICH NICHT STÖREN. +10",
                Kind::Hedgehog => "EIN IGEL SCHNÜFFELT IM LAUB! +10",
            }.to_string(), 2.8));
        }
    }
    for o in &mut band.owls {
        // Nur der Kopf folgt der Figur, und der kommt weit herum
        let to = g.player.pos - o.at;
        let want = if to.length() < 22.0 { arc(to.x.atan2(to.z) - o.yaw).clamp(-2.7, 2.7) } else { 0.9 * (g.time * 0.23 + unit(o.seed) * TAU).sin().signum() };
        o.head += (want - o.head).clamp(-3.0 * DT, 3.0 * DT);
    }
    g.things.band = band;
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for c in g.things.band.folk.iter().filter(|c| c.pos().distance(g.cam.eye) < 60.0) {
        c.draw(&g.world, out);
    }
    for o in g.things.band.owls.iter().filter(|o| o.at.distance(g.cam.eye) < 70.0) {
        let breath = 1.0 + 0.012 * (g.time * 2.0 + unit(o.seed) * TAU).sin();
        let base = Mat4::from_scale_rotation_translation(vec3(0.52, 0.52 * breath, 0.52), Quat::from_rotation_y(o.yaw), o.at - Vec3::Y * 0.03);
        out.push((Item::Owl, base));
        // Ab und zu legt sie den Kopf schief
        let tilt = 0.32 * smooth(0.55, 0.95, (g.time * 0.5 + unit(o.seed >> 4) * TAU).sin());
        out.push((Item::OwlHead, base * Mat4::from_translation(Vec3::Y * 0.58) * Mat4::from_rotation_y(o.head) * Mat4::from_rotation_z(tilt)));
    }
}

pub fn model(i: Item) -> Model {
    crate::grove::part(match i {
        Item::Fox => Part::Fox,
        Item::FoxFore => Part::FoxFore,
        Item::FoxHind => Part::FoxHind,
        Item::Badger => Part::Badger,
        Item::BadgerFore => Part::BadgerFore,
        Item::BadgerHind => Part::BadgerHind,
        Item::Hedgehog => Part::Hedgehog,
        Item::Owl => Part::Owl,
        _ => Part::OwlHead,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;
    use macroquad::math::vec2;

    /// Die Bewohner bleiben im Wald und auf dem Boden, und wer stillsteht, bekommt Besuch vom Fuchs.
    #[test]
    fn folk_live_in_the_forest() {
        let mut visits = 0;
        for seed in 0..4 {
            let mut g = Game::new(seed);
            let Some(q) = g.world.grove.as_ref().map(|q| q.hut().place(3.0, 4.5)) else { continue };
            g.player.enter(State::Ground);
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.stream(usize::MAX);
            g.step_world(&Input::default());
            assert_eq!(g.things.band.folk.len(), MANY.iter().map(|m| m.1).sum::<usize>(), "Welt {seed}");
            assert!(g.things.band.owls.len() >= 2);
            // Ein Fuchs in Sichtweite
            let at = q + (flat(g.world.grove.as_ref().unwrap().spot.pos) - q).normalize() * 9.0;
            g.things.band.folk[0].feet.pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
            let mut close = f32::MAX;
            for i in 0..120 * 40 {
                g.step_world(&Input::default());
                close = close.min(g.things.band.folk[0].pos().distance(g.player.pos));
                if i % 30 == 0 {
                    for c in &g.things.band.folk {
                        let p = c.pos();
                        assert!(p.is_finite() && g.world.grove.as_ref().unwrap().off(flat(p)) < 4.0, "Welt {seed}: {:?} bei {p}", c.kind);
                    }
                }
            }
            visits += (close < 5.0) as u32;
        }
        assert!(visits >= 2, "nur {visits} Besuche");
    }

    /// Alle Tiere schauen nach +z, in Laufrichtung: Ohren und Schnauze vorn, der Schwanz hinten.
    #[test]
    fn heads_point_forward() {
        for (trunk, long) in [(Part::Fox, 1.2), (Part::Badger, 1.2), (Part::Hedgehog, 0.9)] {
            let m = crate::grove::part(trunk);
            let (lo, hi) = m.v.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.pos.z), b.max(v.pos.z)));
            assert!(hi - lo > long, "{trunk:?}");
        }
        // Die Ohren sind das Höchste am Fuchs, die helle Schwanzspitze ist das Hinterste
        let m = crate::grove::part(Part::Fox);
        let ears = m.v.iter().max_by(|a, b| a.pos.y.total_cmp(&b.pos.y)).unwrap();
        assert!(ears.pos.z > 0.3, "Fuchsohren bei {}", ears.pos);
        // In Bewegung zeigt der Kopf dorthin, wohin er läuft
        let g = Game::new(4);
        let mut c = Folk { kind: Kind::Fox, feet: Feet { pos: Vec3::ZERO, face: Vec2::X, speed: 1.0, walk: 0.0 }, mood: Mood::Roam, t: 1.0, n: 0, goal: Vec2::X, gait: 0.0, clock: 0.0, curl: 0.0, seed: 5, met: false };
        for d in [Vec2::X, Vec2::Y, -Vec2::X, vec2(0.6, -0.8)] {
            c.feet.face = d;
            let mut out = Vec::new();
            c.draw(&g.world, &mut out);
            let nose = out[0].1.transform_point3(ears.pos) - out[0].1.transform_point3(Vec3::ZERO);
            assert!(flat(nose).normalize().dot(d) > 0.8, "läuft nach {d}, schaut nach {}", flat(nose));
        }
    }

    /// Rennt jemand heran, rollt sich der Igel ein, und der Fuchs läuft davon.
    #[test]
    fn the_hedgehog_curls_up() {
        let mut g = Game::new(4);
        let q = g.world.grove.as_ref().expect("Urwald").hut().place(4.0, 6.0);
        g.player.enter(State::Ground);
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.stream(usize::MAX);
        g.step_world(&Input::default());
        let k = g.things.band.folk.iter().position(|c| c.kind == Kind::Hedgehog).expect("Igel");
        g.things.band.folk[k].feet.pos = g.player.pos + vec3(0.6, 0.0, 0.0);
        (0..60).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.band.folk[k].curl > 0.8);
    }
}
