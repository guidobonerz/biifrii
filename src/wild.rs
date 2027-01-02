//! Wilde Tiere: Kaninchen und Rehe hoppeln und äsen an Land, im See ziehen manchmal ein Krokodil
//! oder ein Süßwasserhai ihre Runden. Ein geworfenes Ei macht sie satt.

use crate::game::{Bits, Camera, DT, Game};
use crate::hen::Feet;
use crate::models::{Item, Model};
use crate::mummy::limb;
use crate::player::{Player, State};
use crate::sports::{Act, Noise};
use crate::spine::{Wavy, joint, wave};
use crate::things::{Fill, Things, flat};
use crate::world::{WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, Vec4, vec3};
use std::f32::consts::{PI, TAU};

/// So viele Landtiere leben höchstens um die Figur, in diesem Abstand tauchen sie auf und verschwinden sie.
const HERD: usize = 7;
const COMES: (f32, f32) = (26.0, 48.0);
const LEAVES: f32 = 75.0;
/// Tempo von Kaninchen und Reh: gemächlich, auf der Flucht
const RABBIT: (f32, f32) = (1.3, 5.6);
const DEER: (f32, f32) = (1.0, 7.0);
/// Raubtiere: gemächlich, auf der Jagd; so weit sehen sie, so nah schnappen sie zu.
const PROWL: f32 = 0.8;
const HUNT: f32 = 2.5;
const SIGHT: f32 = 11.0;
const SNAP: f32 = 1.35;
/// Ruhe nach einem Auftritt, und so lange bleibt ein Raubtier
const REST: f32 = 50.0;
const STAY: f32 = 90.0;
/// So lange taucht es auf und wieder ab.
const DIVE: f32 = 2.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Rabbit,
    Deer,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mind {
    Graze,
    Stroll,
    /// Hebt den Kopf und schaut zur Figur
    Alert,
    Flee,
}

pub struct Critter {
    pub kind: Kind,
    feet: Feet,
    pub mind: Mind,
    t: f32,
    goal: Vec2,
    /// Kopf am Boden (0..1)
    low: f32,
    /// Zurückgelegter Weg, bestimmt Sprung und Schritt
    gait: f32,
    clock: f32,
    n: i32,
    seed: u32,
    /// Hat die Figur schon einmal dicht herangelassen
    met: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Jaws {
    Croc,
    Shark,
}

pub struct Beast {
    pub kind: Jaws,
    pub pos: Vec3,
    pub face: Vec2,
    speed: f32,
    beat: f32,
    /// Krümmung des Körpers in der Kurve
    bend: f32,
    /// So kräftig schlägt der Schwanz.
    force: f32,
    t: f32,
    /// Hat die Figur gewittert
    pub hunt: bool,
    /// Zeit seit dem Abtauchen
    pub gone: Option<f32>,
    /// Maul offen (0..1)
    gape: f32,
}

/// Schonzeit nach dem Sprung ins Wasser
const CALM: f32 = 4.0;

#[derive(Default)]
pub struct Wild {
    pub critters: Vec<Critter>,
    pub beast: Option<Beast>,
    tick: u32,
    /// So lange schwimmt die Figur schon; am Anfang lassen die Raubtiere sie in Ruhe.
    swum: f32,
    /// Zeit bis zum nächsten Raubtier; erst darf man in Ruhe schwimmen.
    rest: Option<f32>,
}

// ---------- An Land ----------

impl Critter {
    fn new(kind: Kind, pos: Vec3, seed: u32) -> Self {
        let face = Vec2::from_angle(unit(seed) * TAU);
        Critter { kind, feet: Feet { pos, face, speed: 0.0, walk: 0.0 }, mind: Mind::Graze, t: 1.0 + 4.0 * unit(seed >> 5), goal: flat(pos), low: 1.0, gait: 0.0, clock: unit(seed >> 9) * 9.0, n: 0, seed, met: false }
    }

    pub fn pos(&self) -> Vec3 {
        self.feet.pos
    }

    fn pace(&self) -> (f32, f32) {
        if self.kind == Kind::Deer { DEER } else { RABBIT }
    }

    /// Ziel in Richtung `d`, notfalls seitlich davon, aber nie in Gebäude oder Wasser.
    fn aim(&mut self, w: &World, d: Vec2, l: f32) {
        let here = flat(self.feet.pos);
        let ok = |q: &Vec2| w.height(q.x, q.y) > WATER + 0.4 && w.vacant(*q, -6.0);
        self.goal = [0.0, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9].into_iter().map(|a| here + Vec2::from_angle(a).rotate(d) * l).find(ok).unwrap_or(here + d * l);
    }

    /// Ein Schritt; `true`: Die Figur hat sich gerade angeschlichen.
    fn step(&mut self, w: &World, things: &Things, p: &Player, dt: f32) -> bool {
        self.t -= dt;
        self.clock += dt;
        let deer = self.kind == Kind::Deer;
        let to = flat(p.pos - self.feet.pos);
        let l = to.length();
        // Rennen hört man weit, Schleichen kaum
        let fear = if p.ride.is_some() { 16.0 } else if p.speed() > 4.3 { if deer { 11.0 } else { 7.0 } } else if p.speed() > 0.3 { if deer { 2.9 } else { 2.0 } } else { 0.9 };
        if l < fear && (p.pos.y - self.feet.pos.y).abs() < 6.0 && (self.mind != Mind::Flee || self.t < 0.3) {
            (self.mind, self.t) = (Mind::Flee, if deer { 3.2 } else { 2.2 });
            self.aim(w, -to.normalize_or(Vec2::Y), if deer { 24.0 } else { 13.0 });
        } else if l < if deer { 13.0 } else { 6.0 } && matches!(self.mind, Mind::Graze | Mind::Stroll) && self.n % 3 != 2 {
            (self.mind, self.t) = (Mind::Alert, 1.6 + 1.5 * unit(hash(self.n, 2, self.seed)));
        }
        if self.t <= 0.0 {
            self.n += 1;
            let k = hash(self.n, 9, self.seed);
            (self.mind, self.t) = match self.mind {
                Mind::Graze | Mind::Flee => (Mind::Stroll, 4.0),
                _ => (Mind::Graze, 2.5 + 5.0 * unit(k >> 4)),
            };
            if self.mind == Mind::Stroll {
                self.aim(w, Vec2::from_angle(unit(k >> 8) * TAU), 1.5 + 4.5 * unit(k >> 14));
            }
        }
        let d = self.goal - flat(self.feet.pos);
        let (slow, fast) = self.pace();
        let want = match self.mind {
            Mind::Graze | Mind::Alert => 0.0,
            _ if d.length() < 0.3 => 0.0,
            // Kaninchen hoppeln ein Stück und halten inne
            Mind::Stroll if !deer && (self.clock * 0.9).fract() > 0.6 => 0.0,
            Mind::Stroll => slow,
            Mind::Flee => fast,
        };
        if want == 0.0 && self.mind == Mind::Stroll && d.length() < 0.3 {
            self.t = 0.0;
        }
        if self.mind == Mind::Alert && l > 0.1 {
            let a = self.feet.face.angle_between(to / l);
            self.feet.face = Vec2::from_angle(a.clamp(-2.5 * dt, 2.5 * dt)).rotate(self.feet.face).normalize_or(Vec2::Y);
        }
        let was = self.feet.pos;
        let went = self.feet.go(w, things, d.normalize_or(self.feet.face), want, if deer { 0.35 } else { 0.18 }, dt);
        if want > 0.0 && !went && self.feet.speed < 0.05 {
            // Kein Durchkommen: anderswohin
            let k = hash(self.clock.to_bits() as i32, 4, self.seed);
            self.aim(w, Vec2::from_angle(unit(k) * TAU), 6.0);
        }
        self.gait += flat(self.feet.pos - was).length();
        self.low += ((self.mind == Mind::Graze) as u8 as f32 - self.low) * (5.0 * dt).min(1.0);
        let close = !self.met && l < if deer { 3.6 } else { 2.6 } && self.mind != Mind::Flee && p.state == State::Ground;
        self.met |= close;
        close
    }

    fn draw(&self, out: &mut Vec<(Item, Mat4)>) {
        let size = 0.88 + 0.24 * unit(self.seed >> 11);
        let turn = Quat::from_rotation_y(self.feet.face.x.atan2(self.feet.face.y));
        let run = (self.feet.speed / self.pace().1).min(1.0);
        let moving = (self.feet.speed / 0.6).min(1.0);
        let chew = self.low * 0.05 * (self.clock * 11.0).sin();
        if self.kind == Kind::Rabbit {
            // Ein Sprung nach dem anderen: strecken, fliegen, landen
            let hop = (self.gait / (0.5 + 0.9 * run)).fract();
            let up = (hop * PI).sin() * moving;
            let s = 1.5 * size;
            let base = Mat4::from_scale_rotation_translation(Vec3::splat(s), turn, self.feet.pos + Vec3::Y * up * (0.10 + 0.16 * run));
            let pitch = (hop - 0.5) * 0.9 * moving;
            // Aufmerksam macht es Männchen
            let sit = if self.mind == Mind::Alert { 0.75 } else { 0.0 };
            let body = base * Mat4::from_rotation_x(pitch - sit);
            let grey = self.seed.is_multiple_of(3);
            out.push((if grey { Item::RabbitGrey } else { Item::Rabbit }, body));
            let head = body * Mat4::from_translation(vec3(0.0, 0.185, 0.115)) * Mat4::from_rotation_x(0.55 * self.low + chew + sit * 0.9 - pitch * 0.6);
            out.push((if grey { Item::RabbitHeadGrey } else { Item::RabbitHead }, head));
            for side in [-1.0, 1.0] {
                out.push((if grey { Item::RabbitLegGrey } else { Item::RabbitLeg }, base * Mat4::from_translation(vec3(0.065 * side, 0.065, -0.07)) * Mat4::from_rotation_x((0.5 - hop) * 1.7 * moving)));
            }
            return;
        }
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, self.feet.pos);
        // Schritt im Kreuzgang, auf der Flucht in weiten Sprüngen
        let a = self.gait * if run > 0.4 { 2.3 } else { 5.5 };
        let leap = smooth(0.35, 0.6, run);
        let up = leap * 0.28 * a.sin().max(0.0);
        let body = base * Mat4::from_translation(Vec3::Y * up) * Mat4::from_translation(Vec3::Y * 0.80) * Mat4::from_rotation_x(-0.16 * leap * a.cos());
        out.push((Item::Deer, body));
        let buck = self.seed.is_multiple_of(3);
        let neck = body * Mat4::from_translation(vec3(0.0, 0.10, 0.36)) * Mat4::from_rotation_x(1.75 * self.low + 0.25 * leap + chew);
        out.push((if buck { Item::DeerBuck } else { Item::DeerHead }, neck));
        for (k, (x, z)) in [(0.10, 0.30), (-0.10, 0.30), (0.10, -0.32), (-0.10, -0.32)].into_iter().enumerate() {
            let front = k < 2;
            let phase = a + if run > 0.4 { (if front { 0.3 } else { PI + 0.3 }) + 0.35 * (k % 2) as f32 } else { [0.0, PI, PI, 0.0][k] };
            let reach = moving * (0.16 + 0.24 * leap);
            let hip = body.transform_point3(vec3(x, -0.04, z));
            let foot = base.transform_point3(vec3(x, 0.05 + up * 0.8 + moving * (0.07 + 0.12 * leap) * phase.cos().max(0.0), z + reach * phase.sin()));
            let (end, d) = limb(out, Item::DeerLeg, hip, foot, 0.395 * size, base.transform_vector3(if front { Vec3::Z } else { -Vec3::Z }));
            out.push((Item::Hoof, Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, end + d * 0.01)));
        }
    }
}

// ---------- Im See ----------

/// Seewasser, mindestens `deep` tief; Schluchten, Becken und abgelassene Seen zählen nicht.
fn lake(w: &World, q: Vec2, deep: f32) -> bool {
    let (h, rim, _) = w.sample(q.x, q.y);
    // Im Waldsee ist es friedlich
    !w.wooded(q) && w.village.as_ref().is_none_or(|v| v.off(q) > 0.0) && h < WATER - deep && rim - h < 1.0 && w.water(q.x, q.y) > WATER - 0.05 && w.surf.is_none_or(|s| flat(s.pos).distance(q) > crate::surf::EVEN + 2.0)
}

impl Jaws {
    /// Wassertiefe, die es mindestens braucht, und halbe Länge.
    fn needs(self) -> (f32, f32) {
        match self { Jaws::Croc => (0.55, 1.2), Jaws::Shark => (1.15, 1.1) }
    }

    /// Höhe des Körpers: Das Krokodil treibt oben, vom Hai schaut die Flosse heraus.
    fn float(self) -> f32 {
        match self { Jaws::Croc => -0.05, Jaws::Shark => -0.36 }
    }

    /// Mitte und halbe Länge des biegsamen Körpers, von der Hüfte aus nach vorn gemessen.
    fn spine(self) -> (f32, f32) {
        match self { Jaws::Croc => (-0.55, 1.20), Jaws::Shark => (-0.25, 1.17) }
    }

    /// Ringsum genug Platz zum Kreisen?
    fn fits(self, w: &World, q: Vec2) -> bool {
        let (deep, _) = self.needs();
        // Das Krokodil lebt im Süßwasser, der Hai im Meer
        w.salty(q) == (self == Jaws::Shark) && w.village.as_ref().is_none_or(|v| v.off(q) > 4.0) && lake(w, q, deep) && (0..12).all(|k| lake(w, q + Vec2::from_angle(k as f32 * TAU / 12.0) * 3.2, deep))
    }
}

impl Beast {
    pub fn new(kind: Jaws, at: Vec2, face: Vec2) -> Self {
        Beast { kind, pos: vec3(at.x, WATER - 2.0, at.y), face, speed: PROWL, beat: 0.0, bend: 0.0, force: 1.0, t: 0.0, hunt: false, gone: None, gape: 0.0 }
    }

    fn step(&mut self, w: &World, things: &Things, p: &Player, prey: bool, dt: f32) {
        self.t += dt;
        let (deep, half) = self.kind.needs();
        let here = flat(self.pos);
        let to = flat(p.pos) - here;
        let want = match self.gone {
            Some(_) => -to.normalize_or(self.face),
            None if self.hunt => to.normalize_or(self.face),
            // Weite Bögen
            _ => Vec2::from_angle(0.5 * (self.t * 0.23).sin() + 0.25).rotate(self.face),
        };
        let free = |d: Vec2| [0.5, 1.0, 1.8].into_iter().all(|l| { let q = here + d * l * half; lake(w, q, deep) && things.frozen(vec3(q.x, WATER, q.y)).is_none() });
        let way = [0.0, 0.4, -0.4, 0.9, -0.9, 1.5, -1.5, 2.2, -2.2, PI].into_iter().map(|a| Vec2::from_angle(a).rotate(want)).find(|d| free(*d));
        let d = way.unwrap_or(want);
        let most = if self.hunt { 3.2 } else { 1.5 } * dt;
        let turn = self.face.angle_between(d).clamp(-most, most);
        self.face = Vec2::from_angle(turn).rotate(self.face).normalize_or(Vec2::Y);
        // Der ganze Körper legt sich in die Kurve, der Kopf voran
        self.bend += ((-turn / dt * 0.24).clamp(-0.34, 0.34) - self.bend) * (3.0 * dt).min(1.0);
        let goal = if self.gone.is_some() { HUNT } else if self.hunt { HUNT } else { PROWL };
        self.speed += (goal - self.speed) * (2.0 * dt).min(1.0);
        let q = here + self.face * self.speed * dt;
        let nose = q + self.face * half * 0.8;
        if lake(w, q, deep) && lake(w, nose, deep * 0.7) {
            (self.pos.x, self.pos.z) = (q.x, q.y);
        }
        // Ein paar kräftige Schläge, dann gleitet es ein Stück
        let drive = if self.hunt || self.gone.is_some() { 1.25 } else { 0.72 + 0.28 * (self.t * 0.55).sin() };
        self.force += (drive - self.force) * (1.5 * dt).min(1.0);
        self.beat += match self.kind { Jaws::Croc => 1.7 + 2.3 * self.speed, Jaws::Shark => 2.0 + 3.0 * self.speed } * (0.6 + 0.4 * self.force) * dt;
        let dive = self.gone.map_or(0.0, |t| smooth(0.0, DIVE, t)).max(1.0 - smooth(0.0, DIVE, self.t));
        let floor = w.height(self.pos.x, self.pos.z) + 0.3;
        self.pos.y = (WATER + self.kind.float() - 1.6 * dive).max(floor).min(WATER + self.kind.float());
        if let Some(t) = &mut self.gone {
            *t += dt;
        }
        let near = prey && self.hunt && to.length() < 4.5;
        self.gape += (near as u8 as f32 - self.gape) * (5.0 * dt).min(1.0);
    }

    fn draw(&self, out: &mut Vec<Wavy>) {
        // Beim Auf- und Abtauchen kleiner, damit in flachem Wasser nichts aus dem Nichts kommt
        let size = smooth(0.0, 1.2, self.t) * (1.0 - self.gone.map_or(0.0, |t| smooth(DIVE - 0.8, DIVE, t)));
        if size < 0.02 {
            return;
        }
        let yaw = self.face.x.atan2(self.face.y);
        let bob = 0.02 * (self.t * 1.7).sin();
        let lean = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-self.bend * if self.kind == Jaws::Shark { 0.9 } else { 0.25 });
        let base = Mat4::from_scale_rotation_translation(Vec3::splat(size), lean, self.pos + Vec3::Y * bob);
        // Der Körper ist ein Stück und biegt sich als Ganzes, Kopf und Kiefer sitzen daran
        let (mid, half) = self.kind.spine();
        let w = wave(self.force * match self.kind { Jaws::Croc => 0.34, Jaws::Shark => 0.25 }, self.beat, self.bend, half);
        let body = base * Mat4::from_translation(Vec3::Z * mid);
        let hinge = |y: f32, a: f32| joint(body, w, 0.52 - mid) * Mat4::from_translation(Vec3::Y * y) * Mat4::from_rotation_x(a);
        match self.kind {
            Jaws::Shark => {
                out.push((Item::Shark, body, w));
                out.push((Item::SharkJaw, hinge(-0.10, 0.08 + 0.50 * self.gape), Vec4::ZERO));
            }
            Jaws::Croc => {
                out.push((Item::Croc, body, w));
                out.push((Item::CrocHead, hinge(0.03, -0.45 * self.gape), Vec4::ZERO));
                out.push((Item::CrocJaw, hinge(-0.02, 0.16 * self.gape), Vec4::ZERO));
            }
        }
    }
}

// ---------- Anbindung ----------

impl Wild {
    /// Ab und zu kommt eine kleine Gruppe dazu, möglichst außer Sicht.
    fn settle(&mut self, w: &World, p: &Player, cam: &Camera) {
        self.critters.retain(|c| flat(c.pos() - p.pos).length() < LEAVES);
        let first = self.tick < 120;
        if !self.tick.is_multiple_of(if first { 6 } else { 40 }) || self.critters.len() >= HERD {
            return;
        }
        let k = hash(self.tick as i32, p.pos.x as i32, w.seed ^ 91);
        let d = Vec2::from_angle(unit(k) * TAU);
        if !first && d.dot(cam.forward()) > 0.35 {
            return;
        }
        let at = flat(p.pos) + d * (COMES.0 + (COMES.1 - COMES.0) * unit(k >> 7));
        // Von beiden Arten soll jemand da sein
        let count = |kind: Kind| self.critters.iter().filter(|c| c.kind == kind).count();
        let kind = if count(Kind::Deer) * 2 > count(Kind::Rabbit) { Kind::Rabbit } else { Kind::Deer };
        if !w.vacant(at, -4.0) || w.level(at, 1.2).is_none() {
            return;
        }
        let n = if kind == Kind::Deer { 1 + (k >> 20) as usize % 2 } else { 2 + (k >> 20) as usize % 3 };
        for i in 0..n.min(HERD - self.critters.len()) {
            let q = at + Vec2::from_angle(i as f32 * 2.3) * if i == 0 { 0.0 } else { 1.0 };
            self.critters.push(Critter::new(kind, vec3(q.x, w.height(q.x, q.y), q.y), hash(i as i32, 13, k)));
        }
    }

    /// Manchmal zieht ein Raubtier in einem See in der Nähe seine Runden.
    fn lurk(&mut self, w: &World, things: &Things, p: &Player, dt: f32) {
        let rest = self.rest.get_or_insert(20.0);
        if self.beast.is_some() {
            return;
        }
        *rest -= dt;
        if *rest > 0.0 || !self.tick.is_multiple_of(15) {
            return;
        }
        let k = hash(self.tick as i32, p.pos.z as i32, w.seed ^ 92);
        let d = Vec2::from_angle(unit(k) * TAU);
        let at = flat(p.pos) + d * (12.0 + 26.0 * unit(k >> 8));
        let kind = if w.salty(at) { Jaws::Shark } else { Jaws::Croc };
        if kind.fits(w, at) && things.frozen(vec3(at.x, WATER, at.y)).is_none() {
            self.beast = Some(Beast::new(kind, at, d.perp()));
        }
    }
}

/// Richtung zum nächsten Ufer.
fn shore(w: &World, at: Vec2) -> Vec2 {
    (1..40).flat_map(|l| (0..16).map(move |k| (l as f32, Vec2::from_angle(k as f32 * TAU / 16.0)))).find(|(l, d)| { let q = at + *d * *l; w.height(q.x, q.y) > WATER }).map_or(Vec2::Y, |q| q.1)
}

pub fn update(g: &mut Game) {
    let mut wild = std::mem::take(&mut g.things.wild);
    wild.tick += 1;
    wild.swum = if g.player.state == State::Swim { wild.swum + DT } else { 0.0 };
    let calm = wild.swum < CALM;
    wild.settle(&g.world, &g.player, &g.cam);
    for c in &mut wild.critters {
        if c.step(&g.world, &g.things, &g.player, DT) {
            g.sports.points += 10;
            g.sports.stalked += 1;
            g.sports.noises.push(Noise::Found);
            g.sports.message = Some((if c.kind == Kind::Deer { "GANZ LEISE AN EIN REH ANGESCHLICHEN! +10" } else { "GANZ LEISE AN EIN KANINCHEN ANGESCHLICHEN! +10" }.to_string(), 2.6));
        }
    }
    wild.lurk(&g.world, &g.things, &g.player, DT);
    if let Some(b) = &mut wild.beast {
        // Nur wer oben schwimmt und gerade nichts anderes tut, ist Beute
        let p = &mut g.player;
        let prey = !calm && p.state == State::Swim && !p.deep && matches!(g.sports.act, Act::None) && !p.breathes();
        let l = flat(p.pos - b.pos).length();
        let had = b.hunt;
        b.hunt = prey && b.gone.is_none() && b.t > DIVE && l < if had { SIGHT * 1.6 } else { SIGHT };
        if b.hunt && !had {
            g.sports.message = Some((if b.kind == Jaws::Croc { "EIN KROKODIL! SCHNELL ANS UFER!" } else { "EIN HAI! SCHNELL ANS UFER!" }.to_string(), 2.6));
            g.sports.noises.push(Noise::Plosh);
        }
        b.step(&g.world, &g.things, p, prey, DT);
        // Ein Ei, das dicht daneben landet, schnappt es aus der Luft
        let fed = b.gone.is_none() && { let n = g.things.pellets.len(); let at = b.pos; g.things.pellets.retain(|q| q.fill != Fill::Egg || q.pos.distance(at + Vec3::Y * 0.2) > 1.7); g.things.pellets.len() < n };
        let snap = b.hunt && flat(p.pos - b.pos).length() < SNAP;
        let at = vec3(b.pos.x, WATER, b.pos.z);
        if fed {
            g.sports.points += 10;
            g.sports.message = Some(("MJAM, EIN EI! JETZT IST ES SATT. +10".to_string(), 2.6));
            g.sports.noises.extend([Noise::Splash, Noise::Found]);
        } else if snap {
            // In hohem Bogen Richtung Ufer, mehr passiert nicht
            let d = shore(&g.world, flat(p.pos));
            p.enter(State::Air);
            (p.pos.y, p.vel) = (WATER + 0.1, vec3(d.x * 5.5, 6.5, d.y * 5.5));
            g.sports.message = Some(("SCHNAPP! BÄH, DU SCHMECKST NACH ALTEN SOCKEN.".to_string(), 3.0));
            g.sports.noises.extend([Noise::Splash, Noise::Crack]);
        }
        if fed || snap {
            (b.gone, b.hunt) = (Some(0.0), false);
        } else if b.gone.is_none() && ((b.t > STAY && !b.hunt) || l > 60.0) {
            b.gone = Some(0.0);
        }
        let over = b.gone.is_some_and(|t| t > DIVE);
        if fed || snap {
            g.burst(26, at, 2.0, 3.4, Bits::Drop);
        }
        if over {
            (wild.beast, wild.rest) = (None, Some(REST));
        }
    }
    g.things.wild = wild;
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for c in g.things.wild.critters.iter().filter(|c| c.pos().distance(g.cam.eye) < 70.0) {
        c.draw(out);
    }
}

pub fn waves(g: &Game, out: &mut Vec<Wavy>) {
    if let Some(b) = &g.things.wild.beast {
        b.draw(out);
    }
}

// ---------- Körper ----------

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 2, false, c, 0.3, 21);
    let black = vec3(0.06, 0.05, 0.06);
    let (cream, pink) = (vec3(0.93, 0.89, 0.80), vec3(0.90, 0.62, 0.60));
    let fur = if matches!(i, Item::RabbitGrey | Item::RabbitHeadGrey | Item::RabbitLegGrey) { vec3(0.56, 0.55, 0.56) } else { vec3(0.60, 0.44, 0.28) };
    let hide = vec3(0.66, 0.40, 0.20);
    let (blue, belly) = (vec3(0.36, 0.45, 0.55), vec3(0.88, 0.90, 0.92));
    let (green, pale) = (vec3(0.27, 0.40, 0.19), vec3(0.72, 0.72, 0.46));
    match i {
        Item::Rabbit | Item::RabbitGrey => {
            ball(&mut m, vec3(0.0, 0.115, -0.045), vec3(0.095, 0.100, 0.125), fur);
            ball(&mut m, vec3(0.0, 0.125, 0.065), vec3(0.075, 0.080, 0.090), fur);
            ball(&mut m, vec3(0.0, 0.085, 0.045), vec3(0.060, 0.055, 0.090), cream);
            ball(&mut m, vec3(0.0, 0.130, -0.170), vec3(0.042, 0.045, 0.040), vec3(0.97, 0.96, 0.93));
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.040 * s, 0.090, 0.095), vec3(0.040 * s, 0.014, 0.115), 0.023, 0.018, 6, fur, 0.3);
            }
        }
        Item::RabbitLeg | Item::RabbitLegGrey => {
            ball(&mut m, vec3(0.0, 0.020, -0.005), vec3(0.036, 0.062, 0.066), fur * 0.95);
            ball(&mut m, vec3(0.0, -0.045, 0.035), vec3(0.024, 0.020, 0.066), fur * 0.95);
        }
        Item::RabbitHead | Item::RabbitHeadGrey => {
            ball(&mut m, vec3(0.0, 0.035, 0.040), vec3(0.058, 0.058, 0.072), fur);
            ball(&mut m, vec3(0.0, 0.018, 0.090), vec3(0.034, 0.030, 0.032), cream);
            ball(&mut m, vec3(0.0, 0.032, 0.120), vec3(0.010, 0.008, 0.008), pink);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.030 * s, 0.155, 0.005), vec3(0.020, 0.090, 0.012), 0.0, 2, false, fur, 0.3, 3);
                m.blob(vec3(0.030 * s, 0.155, 0.013), vec3(0.011, 0.068, 0.008), 0.0, 1, false, pink, 0.1, 3);
                ball(&mut m, vec3(0.049 * s, 0.050, 0.062), vec3(0.010, 0.015, 0.015), black);
            }
        }
        Item::Deer => {
            // Ursprung in der Körpermitte auf Hüfthöhe
            ball(&mut m, vec3(0.0, 0.03, 0.0), vec3(0.165, 0.185, 0.42), hide);
            ball(&mut m, vec3(0.0, 0.05, 0.26), vec3(0.150, 0.185, 0.19), hide);
            ball(&mut m, vec3(0.0, 0.05, -0.28), vec3(0.160, 0.180, 0.19), hide);
            ball(&mut m, vec3(0.0, -0.06, 0.02), vec3(0.120, 0.105, 0.33), cream);
            ball(&mut m, vec3(0.0, 0.05, -0.44), vec3(0.100, 0.110, 0.045), vec3(0.97, 0.95, 0.90));
            m.rod(vec3(0.0, 0.14, -0.45), vec3(0.0, 0.06, -0.51), 0.032, 0.020, 7, hide * 0.8, 0.2);
            for (k, (y, z)) in [(0.14, 0.12), (0.10, -0.02), (0.15, -0.14), (0.09, -0.26), (0.06, 0.22), (0.17, 0.02)].into_iter().enumerate() {
                for s in [-1.0, 1.0] {
                    let x = (1.0f32 - ((y - 0.04) / 0.18f32).powi(2)).max(0.1).sqrt() * 0.158;
                    ball(&mut m, vec3(x * s, y, z), vec3(0.016, 0.019, 0.022 + 0.002 * (k % 2) as f32), cream);
                }
            }
        }
        Item::DeerHead | Item::DeerBuck => {
            // Ursprung am Halsansatz
            m.rod(vec3(0.0, -0.08, -0.04), vec3(0.0, 0.40, 0.14), 0.115, 0.062, 10, hide, 0.3);
            ball(&mut m, vec3(0.0, 0.42, 0.18), vec3(0.072, 0.078, 0.105), hide);
            m.rod(vec3(0.0, 0.41, 0.22), vec3(0.0, 0.375, 0.36), 0.056, 0.036, 9, hide * 1.05, 0.2);
            ball(&mut m, vec3(0.0, 0.375, 0.365), vec3(0.033, 0.030, 0.026), black);
            ball(&mut m, vec3(0.0, 0.345, 0.315), vec3(0.030, 0.020, 0.050), cream);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.118 * s, 0.490, 0.125), vec3(0.070, 0.036, 0.018), 0.0, 2, false, hide * 0.92, 0.2, 2);
                m.blob(vec3(0.118 * s, 0.490, 0.136), vec3(0.050, 0.022, 0.012), 0.0, 1, false, cream, 0.1, 2);
                ball(&mut m, vec3(0.063 * s, 0.440, 0.215), vec3(0.014, 0.019, 0.019), black);
                if i == Item::DeerBuck {
                    let horn = vec3(0.62, 0.50, 0.34);
                    let (a, b, c) = (vec3(0.035 * s, 0.48, 0.13), vec3(0.10 * s, 0.64, 0.08), vec3(0.12 * s, 0.78, 0.13));
                    m.rod(a, b, 0.017, 0.013, 6, horn, 0.1);
                    m.rod(b, c, 0.013, 0.006, 6, horn, 0.1);
                    m.rod(b, vec3(0.19 * s, 0.72, 0.03), 0.011, 0.005, 6, horn, 0.1);
                    m.rod(a.lerp(b, 0.5), vec3(0.075 * s, 0.62, 0.20), 0.011, 0.005, 6, horn, 0.1);
                }
            }
        }
        Item::DeerLeg => {
            m.rod(Vec3::ZERO, Vec3::Y * 0.36, 0.046, 0.026, 8, hide * 0.92, 0.2);
            ball(&mut m, Vec3::ZERO, Vec3::splat(0.045), hide * 0.92);
        }
        Item::Hoof => m.rod(vec3(0.0, 0.02, 0.0), vec3(0.0, -0.05, 0.012), 0.024, 0.034, 7, black * 2.2, 0.0),
        Item::Shark => {
            // Ursprung in der Körpermitte, Blick nach +Z
            let skin = |p: Vec3| if p.y < -0.02 - 0.05 * (p.z * 2.0).cos() { belly } else { blue };
            m.loft(&[(-1.16, 0.022, 0.040), (-1.02, 0.040, 0.055), (-0.80, 0.075, 0.085), (-0.50, 0.140, 0.155), (-0.15, 0.215, 0.235), (0.20, 0.235, 0.255), (0.50, 0.195, 0.195), (0.72, 0.135, 0.120), (0.92, 0.035, 0.035)].map(|(z, x, y)| (vec3(0.0, 0.03, z), x, y, y)), 4, 16, &skin, 0.1);
            // Schwanzflosse wie eine Sichel, die obere Hälfte länger, und die kleine zweite Rückenflosse
            m.loft(&[(vec3(0.0, 0.03, -1.10), 0.020, 0.06), (vec3(0.0, 0.22, -1.21), 0.014, 0.085), (vec3(0.0, 0.46, -1.38), 0.005, 0.030)].map(|(c, x, z)| (c, x, z, z)), 3, 8, &|_| blue * 0.92, 0.0);
            m.loft(&[(vec3(0.0, 0.03, -1.10), 0.020, 0.06), (vec3(0.0, -0.10, -1.18), 0.013, 0.070), (vec3(0.0, -0.26, -1.29), 0.005, 0.025)].map(|(c, x, z)| (c, x, z, z)), 3, 8, &|_| blue * 0.92, 0.0);
            m.loft(&[(vec3(0.0, 0.10, -0.72), 0.014, 0.07), (vec3(0.0, 0.21, -0.80), 0.006, 0.025)].map(|(c, x, z)| (c, x, z, z)), 2, 8, &|_| blue * 0.92, 0.0);
            // Rückenflosse
            m.loft(&[(vec3(0.0, 0.20, 0.06), 0.028, 0.20), (vec3(0.0, 0.40, -0.06), 0.018, 0.12), (vec3(0.0, 0.60, -0.17), 0.008, 0.035)].map(|(c, x, z)| (c, x, z, z)), 2, 10, &|_| blue * 0.92, 0.0);
            for s in [-1.0, 1.0] {
                m.block(vec3(0.36 * s, -0.10, 0.10), vec3(0.19 * s, -0.06, -0.10), vec3(0.0, 0.010, 0.0), vec3(0.0, 0.0, 0.085), blue * 0.95);
                ball(&mut m, vec3(0.145 * s, 0.085, 0.62), Vec3::splat(0.026), black);
                for k in 0..3 {
                    m.cuboid(vec3(0.232 * s, 0.02, 0.28 + 0.05 * k as f32), vec3(0.006, 0.055, 0.008), blue * 0.55);
                }
            }
            for k in -3i32..=3 {
                let x = 0.030 * k as f32;
                m.rod(vec3(x, -0.070, 0.72 - 0.02 * (k * k) as f32), vec3(x, -0.125, 0.72 - 0.02 * (k * k) as f32), 0.014, 0.001, 4, vec3(1.0, 1.0, 0.97), 0.0);
            }
            m.v.iter_mut().for_each(|v| v.pos.z -= Jaws::Shark.spine().0);
        }
        Item::SharkJaw => {
            ball(&mut m, vec3(0.0, -0.02, 0.10), vec3(0.115, 0.035, 0.150), belly);
            ball(&mut m, vec3(0.0, 0.004, 0.10), vec3(0.090, 0.016, 0.125), vec3(0.70, 0.24, 0.26));
            for k in -3i32..=3 {
                let (x, z) = (0.028 * k as f32, 0.215 - 0.016 * (k * k) as f32);
                m.rod(vec3(x, 0.0, z), vec3(x, 0.050, z), 0.012, 0.001, 4, vec3(1.0, 1.0, 0.97), 0.0);
            }
        }
        Item::Croc => {
            // Rumpf und Schwanz in einem Stück, der Schwanz ist hoch und schmal wie ein Ruder
            let ribs = [(-1.74, 0.012, 0.030), (-1.45, 0.035, 0.075), (-1.10, 0.070, 0.105), (-0.75, 0.120, 0.120), (-0.45, 0.205, 0.135), (-0.05, 0.265, 0.145), (0.30, 0.235, 0.135), (0.52, 0.165, 0.110), (0.64, 0.110, 0.080)];
            let skin = |p: Vec3| if p.y < -0.045 { pale } else { green };
            m.loft(&ribs.map(|(z, x, y)| (vec3(0.0, 0.0, z), x, y, y * 0.92)), 4, 16, &skin, 0.5);
            let girth = |z: f32| { let k = ribs.windows(2).find(|k| z <= k[1].0).unwrap_or(&ribs[7..9]); let u = ((z - k[0].0) / (k[1].0 - k[0].0)).clamp(0.0, 1.0); (k[0].1 + (k[1].1 - k[0].1) * u, k[0].2 + (k[1].2 - k[0].2) * u) };
            // Hornplatten: auf dem Rücken vier Reihen, auf dem Schwanz zwei, am Ende ein Kamm
            for i in 0..17 {
                let z = 0.44 - 0.125 * i as f32;
                let (wide, high) = girth(z);
                let rows: &[f32] = if z > -0.60 { &[-0.62, -0.22, 0.22, 0.62] } else if z > -1.10 { &[-0.45, 0.45] } else { &[0.0] };
                for x in rows {
                    let y = high * (1.0 - x * x).sqrt();
                    m.rod(vec3(x * wide, y - 0.03, z), vec3(x * wide * 1.06, y + 0.045, z - 0.025), 0.036, 0.006, 5, green * 0.75, 0.3);
                }
            }
            // Beim Schwimmen liegen die Beine am Körper an
            for (x, z) in [(1.0, 0.30), (-1.0, 0.30), (1.0, -0.42), (-1.0, -0.42)] {
                m.rod(vec3(0.19 * x, -0.04, z), vec3(0.285 * x, -0.085, z - 0.17), 0.062, 0.044, 8, green * 0.95, 0.4);
                m.rod(vec3(0.285 * x, -0.085, z - 0.17), vec3(0.265 * x, -0.115, z - 0.32), 0.044, 0.030, 8, green * 0.95, 0.4);
                ball(&mut m, vec3(0.265 * x, -0.125, z - 0.38), vec3(0.046, 0.018, 0.075), green * 0.9);
            }
            m.v.iter_mut().for_each(|v| v.pos.z -= Jaws::Croc.spine().0);
        }
        Item::CrocHead => {
            // Ursprung am Kiefergelenk
            m.blob(vec3(0.0, 0.045, 0.10), vec3(0.165, 0.085, 0.19), 0.03, 2, false, green, 0.4, 5);
            m.loft(&[(0.14, 0.135, 0.055), (0.35, 0.090, 0.042), (0.56, 0.082, 0.042), (0.64, 0.040, 0.022)].map(|(z, x, y)| (vec3(0.0, 0.040, z), x, y, y)), 3, 14, &|_| green, 0.3);
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.090 * s, 0.125, 0.10), vec3(0.046, 0.046, 0.052), green * 0.9);
                ball(&mut m, vec3(0.108 * s, 0.136, 0.128), vec3(0.027, 0.028, 0.028), vec3(0.95, 0.82, 0.25));
                ball(&mut m, vec3(0.118 * s, 0.138, 0.146), vec3(0.008, 0.021, 0.014), black);
                ball(&mut m, vec3(0.034 * s, 0.080, 0.58), vec3(0.018, 0.014, 0.018), green * 0.5);
                for k in 0..6 {
                    let z = 0.24 + 0.065 * k as f32;
                    m.rod(vec3(0.082 * s, 0.022, z), vec3(0.084 * s, -0.032, z), 0.013, 0.001, 4, vec3(1.0, 1.0, 0.95), 0.0);
                }
            }
        }
        // Unterkiefer
        _ => {
            m.loft(&[(0.0, 0.140, 0.040), (0.30, 0.090, 0.028), (0.54, 0.072, 0.026), (0.61, 0.030, 0.014)].map(|(z, x, y)| (vec3(0.0, -0.020, z), x, y, y)), 3, 14, &|_| pale, 0.2);
            m.cuboid(vec3(0.0, 0.006, 0.30), vec3(0.055, 0.006, 0.24), vec3(0.80, 0.40, 0.40));
            for (s, k) in [-1.0f32, 1.0].into_iter().flat_map(|s| (0..5).map(move |k| (s, k))) {
                let z = 0.27 + 0.065 * k as f32;
                m.rod(vec3(0.066 * s, 0.0, z), vec3(0.070 * s, 0.048, z), 0.012, 0.001, 4, vec3(1.0, 1.0, 0.95), 0.0);
            }
        }
    }
    m
}

/// Für Prüfbilder: drei Tiere um `at`, die nach einer Weile davonlaufen.
pub fn show(g: &mut Game, at: Vec3, deer: bool) {
    let kind = if deer { Kind::Deer } else { Kind::Rabbit };
    g.things.wild.critters = (0..3).map(|k| {
        let q = flat(at) + Vec2::from_angle(k as f32 * 2.1) * if deer { 1.3 } else { 0.8 };
        let mut c = Critter::new(kind, vec3(q.x, g.world.height(q.x, q.y), q.y), 3 + k * 7);
        (c.t, c.goal, c.n) = (1.4, flat(at) + Vec2::X * 12.0, 2);
        c
    }).collect();
}

/// Wasserstelle für ein Raubtier nahe dem Start, für Tests und Prüfbilder.
pub fn haunt(w: &World, kind: Jaws) -> Option<Vec2> {
    (5..110).flat_map(|l| (0..72).map(move |k| Vec2::from_angle(k as f32 * TAU / 72.0) * 2.0 * l as f32)).find(|q| kind.fits(w, *q))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    fn run(g: &mut Game, n: i32) {
        (0..n).for_each(|_| g.step_world(&Input::default()));
    }

    /// In jeder Welt sind bald Kaninchen und Rehe da; sie stehen immer auf trockenem Boden.
    #[test]
    fn rabbits_and_deer_roam() {
        for seed in 0..8 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            let (mut seen, mut far) = ([false; 2], 0.0f32);
            for i in 0..120 * 40 {
                run(&mut g, 1);
                // Zwischendurch rennt jemand mitten hinein
                if i % 1200 == 900 && let Some(c) = g.things.wild.critters.first_mut() {
                    (c.mind, c.t) = (Mind::Flee, 3.0);
                    c.aim(&g.world, Vec2::from_angle(i as f32), 20.0);
                }
                for c in &g.things.wild.critters {
                    seen[(c.kind == Kind::Deer) as usize] = true;
                    far = far.max(c.gait);
                    let q = c.pos();
                    let h = g.world.height(q.x, q.z);
                    assert!((q.y - h).abs() < 0.01 && h > WATER && c.feet.face.is_finite(), "Welt {seed}: {:?} bei {q}", c.kind);
                }
            }
            assert!(seen == [true; 2] && far > 6.0, "Welt {seed}: {seen:?}, {far} m");
        }
    }

    /// Wer rennt, verscheucht sie, wer schleicht, wird belohnt.
    #[test]
    fn sneaking_pays_off() {
        let mut g = Game::new(1);
        g.stream(usize::MAX);
        let at = g.world.free_spot(40, 10.0, 2.0, &[]).expect("Platz");
        for (kind, speed, l) in [(Kind::Deer, 5.0, 6.0), (Kind::Rabbit, 5.0, 4.0), (Kind::Deer, 1.0, 3.3), (Kind::Rabbit, 3.6, 2.4)] {
            let mut c = Critter::new(kind, at, 5);
            let mut p = Player::new(&g.world);
            p.enter(State::Ground);
            p.pos = at + vec3(l, 0.0, 0.0);
            p.vel = vec3(-speed, 0.0, 0.0);
            let close = c.step(&g.world, &g.things, &p, DT);
            assert_eq!((c.mind == Mind::Flee, close), (speed > 4.0, speed < 4.0), "{kind:?} bei {speed} m/s");
        }
    }

    fn lake_with(kind: Jaws) -> (Game, Vec2) {
        for seed in 0..30 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            if let Some(q) = haunt(&g.world, kind) {
                g.things.wild.beast = Some(Beast::new(kind, q, Vec2::X));
                g.things.wild.beast.as_mut().unwrap().t = DIVE;
                return (g, q);
            }
        }
        panic!("kein See für {kind:?}");
    }

    /// Krokodil und Hai bleiben im Wasser, schnappen nach Schwimmern, werfen sie hinaus und verschwinden.
    #[test]
    fn beasts_hunt_swimmers() {
        for kind in [Jaws::Croc, Jaws::Shark] {
            let (mut g, q) = lake_with(kind);
            // Zuerst schwimmt niemand: Es zieht nur seine Runden
            g.player.pos = vec3(0.0, g.world.height(0.0, 0.0), 0.0);
            let mut moved = 0.0f32;
            for _ in 0..120 * 50 {
                run(&mut g, 1);
                let Some(b) = &g.things.wild.beast else { break };
                assert!(!b.hunt && g.world.height(b.pos.x, b.pos.z) < b.pos.y, "{kind:?} an Land bei {}", b.pos);
                moved = moved.max(flat(b.pos).distance(q));
            }
            assert!(moved > 2.0, "{kind:?} rührt sich nicht: {moved}");
            g.things.wild.beast = Some(Beast::new(kind, q, Vec2::X));
            g.things.wild.beast.as_mut().unwrap().t = DIVE;
            let d = (0..16).map(|k| Vec2::from_angle(k as f32 * TAU / 16.0)).find(|d| lake(&g.world, q + *d * 3.2, 1.3)).unwrap_or(Vec2::X);
            g.player.pos = vec3(q.x + d.x * 3.2, WATER - 1.15, q.y + d.y * 3.2);
            g.player.enter(State::Swim);
            let snapped = (0..120 * 12).any(|_| { run(&mut g, 1); g.things.wild.beast.as_ref().is_some_and(|b| b.gone.is_some()) });
            assert!(snapped && g.player.vel.y > 3.0 && g.sports.message.as_ref().unwrap().0.starts_with("SCHNAPP"), "{kind:?}");
            run(&mut g, 120 * 5);
            assert!(g.things.wild.beast.is_none() && g.player.pos.is_finite());
        }
    }

    /// Mit einem Ei lässt es einen in Ruhe.
    #[test]
    fn an_egg_fills_them_up() {
        let (mut g, q) = lake_with(Jaws::Croc);
        g.things.pellets.push(crate::things::Pellet { pos: vec3(q.x, WATER + 1.0, q.y), vel: Vec3::ZERO, color: 0, life: 5.0, fill: Fill::Egg, size: 1.0 });
        let had = g.sports.points;
        run(&mut g, 60);
        assert!(g.sports.points == had + 10 && g.things.wild.beast.as_ref().is_some_and(|b| b.gone.is_some()));
    }

    /// Am See lässt sich mit der Zeit von selbst eines blicken.
    #[test]
    fn beasts_turn_up_by_themselves() {
        let mut met = Vec::new();
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let Some(q) = haunt(&g.world, if seed % 2 == 0 { Jaws::Shark } else { Jaws::Croc }) else { continue };
            g.player.pos = vec3(q.x, WATER + 0.5, q.y);
            g.stream(usize::MAX);
            let mut wild = Wild::default();
            for _ in 0..120 * 60 {
                wild.tick += 1;
                wild.lurk(&g.world, &g.things, &g.player, DT);
            }
            met.push(wild.beast.map(|b| b.kind));
        }
        println!("{met:?}");
        assert!(met.len() >= 3 && met.iter().filter(|q| q.is_some()).count() * 3 >= met.len() * 2);
        assert!(met.contains(&Some(Jaws::Croc)) && met.contains(&Some(Jaws::Shark)));
    }
}
