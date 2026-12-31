//! Softeisautomat, dazu Bohnen: einpflanzen, gießen, an der Riesenranke hinauf zum fliegenden Teppich.

use crate::bird::{Hoop, WIDE};
use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model, STEEL};
use crate::player::{Gesture, Player, State};
use crate::relics::Solid;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

/// Winkel auf -PI..PI gebracht.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn dice(i: i32, k: i32, s: u32) -> f32 {
    unit(hash(i, k, s))
}

// ---------- Eisautomat ----------

/// Münze einwerfen, Eis zapfen, aufessen: Ende der Abschnitte.
const COIN: f32 = 0.9;
const POUR: f32 = 2.3;
const LICK: f32 = 6.0;
const CONES: [Item; 3] = [Item::Cone, Item::ConePink, Item::ConeBrown];

/// Automat für Softeis, vorn ist +Z.
pub struct Gelato {
    pub pos: Vec3,
    pub yaw: f32,
}

impl Gelato {
    pub fn new(w: &World, taken: &[Vec3]) -> Option<Self> {
        let pos = w.free_spot(12, 9.0, 1.0, taken)?;
        Some(Self { pos, yaw: yaw_of(-flat(pos)) })
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.pos)
    }

    pub fn solid(&self) -> Solid {
        Solid { mid: flat(self.pos), axis: vec2(self.yaw.cos(), -self.yaw.sin()), half: vec2(0.58, 0.42), low: self.pos.y - 0.5, top: self.pos.y + 1.7, metal: false, roof: false }
    }

    /// Steht die Figur davor und schaut hin?
    pub fn reach(&self, p: &Player) -> bool {
        let d = flat(self.pos - p.pos);
        d.length() < 1.7 && p.face.dot(d.normalize_or_zero()) > 0.4 && (self.pos.y - p.pos.y).abs() < 0.8
    }
}

pub fn gelato_model() -> Model {
    let mut m = Model::default();
    let (pink, cream, dark) = (vec3(0.96, 0.52, 0.66), vec3(0.98, 0.95, 0.86), vec3(0.20, 0.18, 0.26));
    m.cuboid(vec3(0.0, 0.08, 0.0), vec3(0.54, 0.10, 0.38), dark);
    m.cuboid(vec3(0.0, 0.50, 0.0), vec3(0.56, 0.34, 0.40), pink);
    for k in 0..4 {
        m.cuboid(vec3(-0.42 + 0.28 * k as f32, 0.50, 0.403), vec3(0.07, 0.34, 0.006), cream);
    }
    // Nische, in der gezapft wird
    m.cuboid(vec3(0.0, 1.10, -0.16), vec3(0.56, 0.28, 0.24), cream);
    m.cuboid(vec3(0.0, 1.08, 0.085), vec3(0.34, 0.24, 0.006), dark * 1.5);
    m.cuboid(vec3(0.0, 0.86, 0.22), vec3(0.40, 0.02, 0.18), STEEL);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * 0.48, 1.10, 0.20), vec3(0.08, 0.28, 0.18), pink);
    }
    m.cuboid(vec3(0.0, 1.50, 0.0), vec3(0.58, 0.13, 0.42), pink);
    m.cuboid(vec3(0.0, 1.50, 0.425), vec3(0.46, 0.08, 0.006), cream);
    // Drei bunte Knöpfe, Düse, Hebel, Münzschlitz
    for (x, c) in [(-0.28, vec3(0.99, 0.94, 0.72)), (0.0, vec3(0.96, 0.40, 0.56)), (0.28, vec3(0.44, 0.26, 0.16))] {
        m.rod(vec3(x, 1.50, 0.42), vec3(x, 1.50, 0.46), 0.045, 0.04, 8, c, 0.0);
    }
    m.rod(vec3(0.0, 1.38, 0.22), vec3(0.0, 1.27, 0.22), 0.05, 0.03, 8, STEEL, 0.0);
    m.rod(vec3(0.10, 1.33, 0.22), vec3(0.19, 1.24, 0.30), 0.014, 0.014, 5, STEEL, 0.0);
    m.blob(vec3(0.19, 1.24, 0.30), Vec3::splat(0.032), 0.0, 1, false, vec3(0.90, 0.22, 0.20), 0.0, 1);
    m.cuboid(vec3(0.48, 1.14, 0.385), vec3(0.045, 0.07, 0.008), STEEL);
    m.cuboid(vec3(0.48, 1.15, 0.395), vec3(0.008, 0.035, 0.004), dark);
    // Riesiges Eis auf dem Dach
    m.append(&cone(vec3(0.99, 0.95, 0.80)), Mat4::from_scale_rotation_translation(Vec3::splat(4.2), Quat::IDENTITY, vec3(0.0, 1.95, 0.0)));
    m
}

/// Waffel mit Softeis, Griff im Ursprung.
fn cone(c: Vec3) -> Model {
    let mut m = Model::default();
    let waffle = vec3(0.86, 0.60, 0.30);
    m.rod(vec3(0.0, -0.09, 0.0), vec3(0.0, 0.05, 0.0), 0.012, 0.042, 9, waffle, 0.2);
    m.rod(vec3(0.0, 0.045, 0.0), vec3(0.0, 0.068, 0.0), 0.050, 0.052, 9, waffle * 0.9, 0.2);
    // Gedrehte Haube
    for k in 0..26 {
        let q = k as f32 / 26.0;
        let a = q * TAU * 3.0;
        let r = 0.034 * (1.0 - q).powf(0.8);
        let s = 0.030 * (1.0 - 0.62 * q);
        m.blob(vec3(a.cos() * r, 0.080 + 0.115 * q, a.sin() * r), vec3(s, s * 0.8, s), 0.0, 1, false, c * (0.93 + 0.07 * (k % 2) as f32), 0.0, k);
    }
    m.rod(vec3(0.0, 0.185, 0.0), vec3(0.008, 0.222, 0.0), 0.013, 0.002, 6, c, 0.0);
    m
}

// ---------- Bohnenranke ----------

/// Höhe der Plattform, ihr Halbmesser, und wie weit ihre Mitte neben dem Stamm liegt.
pub const HIGH: f32 = 22.0;
const PAD: f32 = 2.4;
const BESIDE: f32 = 1.95;
/// So lange wächst sie.
const GROW: f32 = 7.0;
/// Hier hängt die Figur vor dem Stamm.
const HANG: f32 = 0.50;
const SOW: f32 = 1.3;
const POT: f32 = 2.4;
/// Ringe eines Kurses, Punkte je Ring und für alle.
pub const RINGS: usize = 12;
const EACH: u32 = 10;
const ALL: u32 = 50;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rug {
    /// Liegt da und wartet
    Lies,
    Flies,
    /// Kehrt allein zur Ranke zurück
    Homing,
}

pub struct Vine {
    pub pos: Vec3,
    /// Von hier aus geht es oben auf die Plattform
    pub front: Vec2,
    /// Zeit seit dem Gießen
    pub wet: Option<f32>,
    pub rug: Rug,
    pub at: Vec3,
    pub yaw: f32,
    pub hoops: Vec<Hoop>,
    course: u32,
    /// Höhe der Figur im letzten Schritt
    was: f32,
}

impl Vine {
    pub fn new(pos: Vec3, front: Vec2) -> Self {
        Vine { pos, front, wet: None, rug: Rug::Lies, at: Vec3::ZERO, yaw: yaw_of(front), hoops: Vec::new(), course: 0, was: 0.0 }
    }

    pub fn grown(&self) -> bool {
        self.wet.is_some_and(|t| t >= GROW)
    }

    fn pad(&self) -> Vec3 {
        self.pos + up3(self.front * BESIDE, HIGH)
    }

    /// Platz des Teppichs auf der Plattform.
    pub fn home(&self) -> Vec3 {
        self.pad() + up3(self.front * 0.45, 0.05)
    }

    pub fn top(&self, p: Vec3) -> Option<f32> {
        (self.grown() && flat(self.pad() - p).length() < PAD && p.y > self.pos.y + HIGH - 0.45).then_some(self.pos.y + HIGH)
    }

    /// Greift nach der Ranke wie nach einer Leiter, von allen Seiten.
    pub fn ladder(&self, p: Vec3, dir: Vec2) -> Option<(Vec3, f32, Vec2)> {
        let d = flat(self.pos - p);
        let to = d.normalize_or(self.front);
        (self.grown() && d.length() < 1.0 && (p.y - self.pos.y).abs() < 0.9 && dir.dot(to) > 0.35).then(|| (up3(flat(self.pos) - to * HANG, self.pos.y), self.pos.y + HIGH, to))
    }

    /// Stamm und Blätter, soweit schon gewachsen.
    fn parts(&self) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        let Some(t) = self.wet else { return out };
        let tall = HIGH * smooth(0.0, GROW, t).powf(1.3);
        let at = |k: f32, y: f32| {
            // Oben ruhig, unten gespreizt
            let a = k * PI + y * 0.62;
            let r = 0.17 + 0.16 * (-y * 0.9).exp();
            self.pos + vec3(a.cos() * r, y - 0.15, a.sin() * r)
        };
        const L: f32 = 0.8;
        for i in 0..(tall / L).ceil() as i32 {
            for k in 0..2 {
                let y = i as f32 * L;
                let (a, b) = (at(k as f32, y), at(k as f32, (y + L * 1.06).min(tall + 0.1)));
                let r = (0.19 - 0.06 * y / HIGH) * ((tall - y) * 0.35 + 0.25).min(1.0);
                let d = b - a;
                out.push((Item::VineStem, Mat4::from_scale_rotation_translation(vec3(r, d.length(), r), Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)), a)));
            }
        }
        for i in 0..34 {
            let y = 0.7 + i as f32 * 0.61;
            let big = ((tall - y) / 3.0).clamp(0.0, 1.0) * (0.75 + 0.45 * dice(i, 3, 41));
            if big > 0.02 {
                let a = i as f32 * 2.4;
                let m = Quat::from_rotation_y(a) * Quat::from_rotation_x(0.25 + 0.3 * dice(i, 4, 41));
                out.push((Item::VineLeaf, Mat4::from_scale_rotation_translation(Vec3::splat(big), m, self.pos + Vec3::Y * y)));
            }
        }
        let open = smooth(GROW * 0.86, GROW, t);
        if open > 0.0 {
            out.push((Item::VinePad, Mat4::from_scale_rotation_translation(vec3(open, 1.0, open), Quat::from_rotation_y(yaw_of(self.front)), self.pad())));
        }
        out
    }

    /// Die ausgewachsene Ranke als ein Körper.
    fn model(&self) -> Model {
        let mut m = Model::default();
        for (i, f) in self.parts() {
            m.append(&model(i), Mat4::from_translation(-self.pos) * f);
        }
        m
    }

    /// Neuer Kurs: von `from` aus in Bögen durch die Gegend, nie weit weg von der Ranke.
    fn lay(&mut self, w: &World, spire: Option<Vec3>, from: Vec3, dir: Vec2) {
        self.course += 1;
        let seed = w.seed ^ (self.course * 977);
        let clear = |q: Vec2| crate::canopy::distance(&w.places().forest, q) > 10.0 && flat(self.pos).distance(q) > 8.0 && spire.is_none_or(|s| flat(s).distance(q) > 9.0);
        let mut at = vec![from];
        let mut d = dir;
        for k in 0..RINGS as i32 {
            let last = *at.last().unwrap();
            let back = flat(self.pos - last);
            // Weit draußen geht es in großem Bogen zurück
            let want = if back.length() > 95.0 { d.angle_between(back).clamp(-0.8, 0.8) } else { (dice(k, 1, seed) * 2.0 - 1.0) * 0.75 };
            let turns = [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.7, -1.7];
            let step = |a: f32| flat(last) + Vec2::from_angle(want + a).rotate(d) * 24.0;
            let a = turns.into_iter().find(|a| clear(step(*a))).unwrap_or(0.0);
            let q = step(a);
            d = Vec2::from_angle(want + a).rotate(d);
            // Auch ringsum darf keine Felswand im Weg stehen
            let top = |o: Vec2| { let (h, rim, _) = w.sample(q.x + o.x, q.y + o.y); h.max(rim).max(WATER) };
            let floor = (0..16).map(|i| top(Vec2::from_angle(i as f32 * TAU / 8.0) * if i < 8 { 4.0 } else { 8.0 })).fold(top(Vec2::ZERO), f32::max);
            let y = floor + 6.0 + 11.0 * dice(k, 2, seed);
            at.push(up3(q, y.clamp(last.y - 9.0, last.y + 7.0).max(floor + 5.0)));
        }
        self.hoops = (1..at.len()).map(|k| {
            let v = at[(k + 1).min(at.len() - 1)] - at[k - 1];
            Hoop { pos: at[k], dir: vec3(v.x, v.y * 0.5, v.z).normalize_or(Vec3::X), done: false }
        }).collect();
    }
}

/// Platz zum Einpflanzen vor der Figur.
fn bed(p: &Player, things: &Things, w: &World) -> Option<Vec3> {
    let q = flat(p.pos) + p.face * 1.1;
    let at = w.level(q, 1.2)?;
    // Nicht mitten in einen Baum
    if w.push_out(&mut at.clone(), 1.0) {
        return None;
    }
    let free = things.solids.iter().all(|s| !s.covers(q, 1.6))
        && things.crates.iter().all(|c| flat(c.pos).distance(q) > 1.8)
        && w.sites_near(q, crate::world::SITE_R).is_empty()
        && crate::canopy::distance(&w.places().forest, q) > 11.0
        && things.spire.as_ref().is_none_or(|s| flat(s.pos).distance(q) > crate::bird::OUTER + 5.0)
        && things.park.tramp.is_none_or(|t| flat(t).distance(q) > crate::park::BED + 4.0)
        && things.bridges.iter().all(|b| b.a.distance(at).min(b.b.distance(at)) > 4.0);
    (free && (at.y - p.pos.y).abs() < 0.6).then_some(at)
}

pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    if s.coins > 0 && things.gelato.as_ref().is_some_and(|q| q.reach(p)) {
        out.insert(0, Offer::Fun(Fun::Cone(s.cones as usize % CONES.len())));
    }
    match &things.vine {
        None if s.beans > 0 && s.tool == crate::inventory::Tool::Beans => {
            if let Some(at) = bed(p, things, w) {
                out.insert(0, Offer::Fun(Fun::Sow(at)));
            }
        }
        Some(v) if v.wet.is_none() && s.pot && thirsty(v, p) => out.insert(0, Offer::Fun(Fun::Water)),
        Some(v) if v.grown() && v.rug == Rug::Lies && v.at.distance(p.pos) < 1.7 => out.insert(0, Offer::Fun(Fun::Rug)),
        _ => {}
    }
}

fn thirsty(v: &Vine, p: &Player) -> bool {
    v.wet.is_none() && v.pos.distance(p.pos) < 1.9
}

/// Was der Figur hier noch fehlt.
pub fn hint(g: &Game) -> Option<&'static str> {
    let (s, p) = (&g.sports, &g.player);
    if !matches!(s.act, Act::None) || p.state != State::Ground {
        return None;
    }
    if s.coins == 0 && g.things.gelato.as_ref().is_some_and(|q| q.reach(p)) {
        return Some("EIS GIBT ES NUR GEGEN EINE GOLDMÜNZE. GRABE NACH EINER!");
    }
    if !s.pot && g.things.vine.as_ref().is_some_and(|v| thirsty(v, p)) {
        return Some("DIE BOHNE BRAUCHT WASSER. DIR FEHLT NOCH EINE GIESSKANNE.");
    }
    (s.beans > 0 && s.tool == crate::inventory::Tool::Beans && bed(p, &g.things, &g.world).is_none()).then_some("HIER IST KEIN PLATZ FÜR EINE RANKE. SUCH FREIEN, EBENEN BODEN.")
}

pub fn gesture(fun: Fun, t: f32) -> Gesture {
    match fun {
        Fun::Sow(_) => Gesture::Work((t / SOW).min(1.0)),
        Fun::Water => Gesture::Water((t / POT).min(1.0)),
        Fun::Cone(_) if t < COIN => Gesture::Coin(t / COIN),
        Fun::Cone(k) if t > POUR => Gesture::Cone((t - POUR) / (LICK - POUR), k),
        _ => Gesture::None,
    }
}

/// Eis in der Hand; `None`, wenn aufgegessen.
pub fn treat(t: f32, k: usize) -> Option<Item> {
    (t < 0.93).then_some(CONES[k % CONES.len()])
}

impl Sports {
    /// Ein Schritt am Eisautomaten, am Beet oder zum Teppich.
    pub fn garden(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, w: &mut World) -> Option<Fun> {
        let next = t + DT;
        let hit = |s: f32| t < s && next >= s;
        match fun {
            Fun::Cone(k) => {
                let q = things.gelato.as_ref()?;
                if t < POUR {
                    p.face = flat(q.pos - p.pos).normalize_or(p.face);
                }
                if hit(0.5) {
                    self.coins -= 1;
                    self.noises.push(Noise::Coin);
                }
                if hit(COIN) {
                    self.noises.push(Noise::Fizz);
                }
                if hit(LICK) {
                    self.cones += 1;
                    self.points += 5;
                    self.petals = Some(p.pos + Vec3::Y * 1.5);
                    self.noises.push(Noise::Found);
                    self.message = Some((["LECKER! VANILLE! +5", "LECKER! ERDBEERE! +5", "LECKER! SCHOKOLADE! +5"][k % 3].to_string(), 2.4));
                }
                (next < LICK).then_some(fun)
            }
            Fun::Sow(at) => {
                p.face = flat(at - p.pos).normalize_or(p.face);
                if hit(SOW * 0.6) {
                    self.beans = 0;
                    self.sown = true;
                    things.vine = Some(Vine::new(at, p.face));
                    w.mow(at, 1.5);
                    self.dirt = Some((at, true));
                    self.noises.push(Noise::Rustle);
                    self.message = Some((if self.pot { "EINGEPFLANZT! JETZT GIESSEN." } else { "EINGEPFLANZT! JETZT FEHLT EINE GIESSKANNE." }.to_string(), 3.2));
                }
                (next < SOW).then_some(fun)
            }
            Fun::Water => {
                let v = things.vine.as_mut()?;
                p.face = flat(v.pos - p.pos).normalize_or(p.face);
                if (0.6..1.9).contains(&t) && (t * 7.0) as i32 != (next * 7.0) as i32 {
                    self.plop = Some(v.pos + Vec3::Y * 0.25);
                }
                if hit(0.6) {
                    self.noises.push(Noise::Plosh);
                }
                if hit(POT) {
                    (v.wet, v.front) = (Some(0.0), p.face);
                    v.yaw = yaw_of(v.front);
                    self.points += 20;
                    self.noises.push(Noise::Found);
                    self.message = Some(("ES WÄCHST... UND WÄCHST... UND WÄCHST! +20".to_string(), 4.0));
                }
                (next < POT).then_some(fun)
            }
            Fun::Rug => {
                let v = things.vine.as_mut()?;
                v.rug = Rug::Flies;
                p.pos = p.pos.with_y(p.pos.y.max(v.at.y));
                p.carpet = true;
                p.take_off();
                if v.hoops.is_empty() {
                    let from = if v.at.distance(v.home()) < 1.0 { v.home() } else { p.pos };
                    v.lay(w, things.spire.as_ref().map(|s| s.pos), from, v.front);
                }
                self.noises.push(Noise::Found);
                self.message = Some(("DER TEPPICH FLIEGT, SO LANGE DU WILLST!".to_string(), 3.2));
                None
            }
            _ => None,
        }
    }
}

pub fn update(g: &mut Game) {
    let Some(v) = &mut g.things.vine else { return };
    let p = &mut g.player;
    let mut bursts = Vec::new();
    if let Some(t) = &mut v.wet && *t < GROW {
        let was = *t;
        *t += DT;
        if (was * 5.0) as i32 != (*t * 5.0) as i32 {
            bursts.push((6, v.pos + Vec3::Y * 0.4, Bits::Leaf));
            bursts.push((4, v.pos, Bits::Dirt));
        }
        if (was / 0.7) as i32 != (*t / 0.7) as i32 {
            g.sports.noises.push(Noise::Rustle);
        }
        if *t >= GROW {
            v.at = v.home();
            let m = v.model();
            g.things.builds.push((m, Mat4::from_translation(v.pos), HIGH + 4.0));
            g.sports.noises.push(Noise::Found);
            g.sports.message = Some(("EINE RIESENRANKE! KLETTERE HINAUF!".to_string(), 3.4));
        }
    }
    // Der Stamm steht im Weg
    let d = flat(p.pos - v.pos);
    let near = if v.wet.is_some() { 0.62 } else { 0.0 };
    if d.length() < near && p.pos.y < v.pos.y + HIGH - 2.0 && p.pos.y > v.pos.y - 1.0 && matches!(p.state, State::Ground | State::Air | State::Fly | State::Chute) {
        let q = flat(v.pos) + d.normalize_or(-v.front) * near;
        p.pos = up3(q, p.pos.y.max(g.world.height(q.x, q.y)));
    }
    // Beim Klettern geht es in einer Schraube zur offenen Seite der Plattform, die Kamera kommt mit
    if p.state == State::Climb && v.grown() && let Some((base, top, dir)) = &mut p.ladder && *top == v.pos.y + HIGH && flat(*base - v.pos).length() < HANG + 0.1 {
        let up = p.pos.y - v.pos.y;
        let rise = (up - v.was).clamp(0.0, 0.1);
        let rest = wrap(dir.angle_between(v.front));
        let left = (HIGH - 4.0 - up).max(0.05);
        let a = (rest * (rise / left).min(1.0)).clamp(-3.0 * DT, 3.0 * DT);
        let to = Vec2::from_angle(a).rotate(*dir).normalize();
        *dir = to;
        *base = up3(flat(v.pos) - to * HANG, base.y);
        let q = flat(*base);
        (p.pos.x, p.pos.z) = (q.x, q.y);
        g.cam.yaw += a;
    }
    v.was = p.pos.y - v.pos.y;
    fly(g);
    for (n, at, kind) in bursts {
        g.burst(n, at, 1.6, 2.6, kind);
    }
}

/// Flug auf dem Teppich, Ringe, Landen und der Heimweg ohne Figur.
fn fly(g: &mut Game) {
    let Some(v) = &mut g.things.vine else { return };
    let p = &mut g.player;
    if v.rug == Rug::Homing {
        let to = v.home();
        let d = to - v.at;
        let step = 18.0 * DT;
        if d.length() < step {
            (v.at, v.yaw, v.rug) = (to, yaw_of(v.front), Rug::Lies);
        } else {
            v.at += d.normalize() * step;
            v.at.y = v.at.y.max(g.world.height(v.at.x, v.at.z) + 1.0);
            if flat(d).length() > 0.5 {
                v.yaw = yaw_of(flat(d).normalize());
            }
        }
    }
    if !p.carpet {
        return;
    }
    if p.state != State::Fly {
        // Gelandet bleibt er liegen, nach einem Absprung fliegt er allein zurück
        (p.carpet, p.tilt) = (false, Quat::IDENTITY);
        (v.at, v.yaw) = (p.pos + Vec3::Y * 0.05, yaw_of(p.face));
        v.rug = if p.state == State::Ground { Rug::Lies } else { Rug::Homing };
        return;
    }
    // Legt sich in die Kurve, steigt und sinkt mit der Nase
    let side = vec2(p.face.y, -p.face.x);
    let want = Quat::from_scaled_axis(up3(side, 0.0) * (-p.vel.y * 0.045).clamp(-0.4, 0.4)) * Quat::from_scaled_axis(up3(p.face, 0.0) * (-p.lean.dot(side) * 0.022).clamp(-0.5, 0.5));
    p.tilt = p.tilt.slerp(want, (6.0 * DT).min(1.0)).normalize();
    let mid = p.pos + Vec3::Y * 0.5;
    let from = mid - p.vel * DT;
    let mut hit = None;
    for h in v.hoops.iter_mut().filter(|h| !h.done) {
        let (a, b) = ((from - h.pos).dot(h.dir), (mid - h.pos).dot(h.dir));
        if a.signum() != b.signum() && (mid - h.pos).length() < WIDE + 0.15 {
            h.done = true;
            hit = Some(h.pos);
        }
    }
    let Some(at) = hit else { return };
    let n = v.hoops.iter().filter(|h| h.done).count();
    g.sports.points += EACH;
    g.sports.ringed += 1;
    g.sports.noises.push(Noise::Found);
    g.sports.message = Some((format!("RING {n} VON {RINGS}! +{EACH}"), 1.8));
    if n == RINGS {
        // Gleich geht es mit neuen Ringen weiter
        g.sports.points += ALL;
        g.sports.message = Some(("ALLE RINGE! +50. UND SCHON KOMMEN NEUE!".to_string(), 3.4));
        v.lay(&g.world, g.things.spire.as_ref().map(|s| s.pos), at, p.face);
        g.burst(50, at, 6.0, 5.0, Bits::Party);
    }
    g.burst(24, at, 3.0, 2.4, Bits::Dust);
}

const RUG: Vec2 = vec2(0.78, 1.15);
const STRIPS: i32 = 10;

/// Der Teppich in Wellen; `k` ist ihre Stärke.
fn rug(out: &mut Vec<(Item, Mat4)>, base: Mat4, time: f32, k: f32) {
    let l = 2.0 * RUG.y / STRIPS as f32;
    let y = |z: f32| k * (0.05 * (time * 5.0 - z * 3.2).sin() + 0.02 * (time * 8.3 - z * 5.0).sin());
    for i in 0..STRIPS {
        let z = -RUG.y + l * i as f32;
        let (a, b) = (y(z), y(z + l));
        let m = Mat4::from_rotation_translation(Quat::from_rotation_x(-((b - a) / l).atan()), vec3(0.0, (a + b) / 2.0, z + l / 2.0));
        out.push((if i == 0 || i == STRIPS - 1 { Item::RugEnd } else if i % 2 == 0 { Item::RugStrip } else { Item::RugGold }, base * m));
    }
    for s in [-1.0, 1.0] {
        let turn = if s < 0.0 { PI } else { 0.0 };
        out.push((Item::RugFringe, base * Mat4::from_rotation_translation(Quat::from_rotation_y(turn), vec3(0.0, y(s * RUG.y), s * RUG.y))));
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    if let (Some(q), Act::Fun { fun: Fun::Cone(k), t }) = (&g.things.gelato, g.sports.act) && (COIN..POUR).contains(&t) {
        // Unter der Düse wächst das Eis
        let s = 1.6 * smooth(COIN - 0.3, POUR - 0.2, t).max(0.2);
        out.push((CONES[k % CONES.len()], q.frame() * Mat4::from_scale_rotation_translation(vec3(1.6, s, 1.6), Quat::IDENTITY, vec3(0.0, 0.88 + 0.09 * s, 0.22))));
    }
    let Some(v) = &g.things.vine else { return };
    if v.wet.is_none_or(|t| t < GROW) {
        out.push((Item::Mound, Mat4::from_translation(v.pos)));
        out.extend(v.parts());
        return;
    }
    if g.player.carpet {
        let p = &g.player;
        let turn = p.tilt * Quat::from_rotation_y(yaw_of(p.face));
        rug(out, Mat4::from_rotation_translation(turn, p.pos), g.time, 1.0);
        let next = v.hoops.iter().position(|h| !h.done);
        for (k, h) in v.hoops.iter().enumerate().filter(|(_, h)| !h.done) {
            let on = Some(k) == next;
            let big = if on { 1.0 + 0.06 * (g.time * 6.0).sin() } else { 1.0 };
            out.push((if on { Item::HoopNext } else { Item::Hoop }, Mat4::from_scale_rotation_translation(Vec3::splat(big), Quat::from_rotation_arc(Vec3::Z, h.dir), h.pos)));
        }
        return;
    }
    // Am Boden schmiegt er sich an den Hang, wartend kräuselt er sich leicht
    let h = g.world.height(v.at.x, v.at.z);
    let n = if v.rug == Rug::Lies && v.at.y < h + 0.2 { g.world.normal(v.at.x, v.at.z) } else { Vec3::Y };
    let lift = if v.rug == Rug::Lies { 0.03 + 0.03 * (g.time * 1.6).sin().abs() } else { 0.0 };
    rug(out, Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(v.yaw), v.at + n * lift), g.time, if v.rug == Rug::Lies { 0.35 } else { 1.0 });
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let green = vec3(0.34, 0.68, 0.24);
    match i {
        Item::Cone => return cone(vec3(0.99, 0.95, 0.80)),
        Item::ConePink => return cone(vec3(0.98, 0.56, 0.68)),
        Item::ConeBrown => return cone(vec3(0.50, 0.30, 0.20)),
        Item::Beans => {
            for (k, (x, y, c)) in [(-0.07, 0.02, vec3(0.62, 0.34, 0.78)), (0.06, 0.06, vec3(0.34, 0.76, 0.42)), (0.01, -0.07, vec3(0.94, 0.58, 0.24))].into_iter().enumerate() {
                for s in [-1.0, 1.0] {
                    m.blob(vec3(x + 0.012 * s, y + 0.036 * s, 0.0), vec3(0.040, 0.046, 0.034), 0.0, 2, false, c, 0.0, k as i32);
                }
                m.blob(vec3(x - 0.018, y + 0.045, 0.028), vec3(0.010, 0.014, 0.008), 0.0, 1, false, vec3(1.0, 1.0, 0.95), 0.0, 1);
            }
        }
        Item::Pot => {
            // Griff im Ursprung, Tülle nach +Z
            let (zinc, dark) = (vec3(0.34, 0.62, 0.70), vec3(0.22, 0.44, 0.52));
            m.rod(vec3(0.0, -0.32, 0.03), vec3(0.0, -0.08, 0.03), 0.115, 0.10, 12, zinc, 0.1);
            m.disc(vec3(0.0, -0.079, 0.03), Vec3::Y, 0.09, 12, vec3(0.30, 0.66, 0.90), 0.0);
            m.rod(vec3(0.0, -0.10, 0.03), vec3(0.0, -0.07, 0.03), 0.107, 0.107, 12, dark, 0.0);
            m.rod(vec3(0.0, -0.27, 0.12), vec3(0.0, -0.04, 0.33), 0.030, 0.018, 7, zinc, 0.0);
            m.rod(vec3(0.0, -0.05, 0.32), vec3(0.0, -0.015, 0.35), 0.020, 0.052, 9, dark, 0.0);
            let arc = |k: i32| { let a = k as f32 / 7.0 * PI; vec3(0.0, -0.08 + a.sin() * 0.085, 0.03 - a.cos() * 0.10) };
            (0..7).for_each(|k| m.rod(arc(k), arc(k + 1), 0.013, 0.013, 5, dark, 0.0));
        }
        Item::Mound => {
            let soil = vec3(0.42, 0.27, 0.16);
            m.blob(vec3(0.0, 0.0, 0.0), vec3(0.42, 0.15, 0.42), 0.18, 2, true, soil, 0.6, 3);
            // Ein Keimling spitzt schon heraus
            m.rod(vec3(0.0, 0.10, 0.0), vec3(0.02, 0.27, 0.0), 0.016, 0.012, 5, green, 0.0);
            for s in [-1.0, 1.0] {
                m.blob(vec3(0.02 + 0.055 * s, 0.29, 0.0), vec3(0.055, 0.014, 0.034), 0.0, 1, false, green * 1.2, 0.0, 1);
            }
        }
        Item::VineStem => m.rod(Vec3::ZERO, Vec3::Y, 1.0, 0.94, 8, green * 0.86, 0.3),
        Item::VineLeaf => {
            // Herzförmiges Blatt an einem Stiel, wächst nach +Z
            m.rod(vec3(0.0, 0.0, 0.15), vec3(0.0, 0.10, 0.55), 0.035, 0.022, 5, green * 0.8, 0.0);
            let rim = [(0.0, 0.50), (0.30, 0.44), (0.42, 0.62), (0.34, 0.88), (0.16, 1.10), (0.0, 1.28)];
            for s in [-1.0, 1.0] {
                for w in rim.windows(2) {
                    let q = |(x, z): (f32, f32)| vec3(s * x, 0.10 + 0.16 * x - 0.22 * (z - 0.55).powi(2), z);
                    let c = |z: f32| vec3(0.0, 0.08 - 0.22 * (z - 0.55).powi(2), z);
                    let tint = green * if s > 0.0 { 1.12 } else { 1.0 };
                    let quad = [c(w[0].1), q(w[0]), q(w[1]), c(w[1].1)];
                    m.plate(quad, vec3(0.0, -9.0, 0.8), tint);
                    m.plate(quad.map(|v| v - Vec3::Y * 0.012), vec3(0.0, 9.0, 0.8), tint * 0.7);
                }
            }
        }
        Item::VinePad => {
            // Kranz aus großen Blättern, Oberfläche auf Höhe 0
            const N: i32 = 11;
            for k in 0..N {
                let a = k as f32 / N as f32 * TAU;
                let q = |turn: f32, r: f32, y: f32| vec3((a + turn).sin() * r, y, (a + turn).cos() * r);
                let half = TAU / N as f32 / 2.0;
                let tint = green * (0.95 + 0.14 * (k % 3) as f32);
                let y = -0.004 * (k % 3) as f32;
                let c = Vec3::Y * y;
                for s in [-1.0, 1.0] {
                    let quad = [c, q(s * half * 1.1, PAD * 0.80, y), q(s * half * 0.75, PAD, y + 0.02), q(0.0, PAD + 0.32, y + 0.14)];
                    m.plate(quad, -Vec3::Y * 9.0, tint * if s > 0.0 { 1.0 } else { 0.92 });
                    m.plate(quad.map(|v| v - Vec3::Y * 0.10), Vec3::Y * 9.0, tint * 0.62);
                }
                m.rod(Vec3::Y * (y - 0.03), q(0.0, PAD + 0.2, y + 0.05), 0.045, 0.012, 5, green * 1.45, 0.0);
            }
            // Ranken stützen von unten
            for x in [-1.0, 0.0, 1.0] {
                m.rod(vec3(0.0, -2.6, -BESIDE), vec3(x * 1.2, -0.10, 0.5), 0.12, 0.06, 6, green * 0.8, 0.3);
            }
            for (k, (x, z)) in [(-1.9, 0.7), (1.8, 1.0), (1.2, -1.6)].into_iter().enumerate() {
                for j in 0..6 {
                    let a = j as f32 / 6.0 * TAU;
                    m.blob(vec3(x + a.sin() * 0.11, 0.10, z + a.cos() * 0.11), vec3(0.07, 0.035, 0.07), 0.0, 1, false, [vec3(0.98, 0.98, 0.95), vec3(0.98, 0.60, 0.74), vec3(0.72, 0.60, 0.96)][k], 0.0, 1);
                }
                m.blob(vec3(x, 0.12, z), vec3(0.06, 0.05, 0.06), 0.0, 1, false, vec3(0.98, 0.80, 0.24), 0.0, 1);
            }
        }
        Item::RugFringe => {
            for k in 0..14 {
                let x = -RUG.x + 0.06 + (2.0 * RUG.x - 0.12) * k as f32 / 13.0;
                m.rod(vec3(x, 0.0, 0.0), vec3(x + 0.01, -0.03, 0.14), 0.014, 0.020, 4, vec3(0.98, 0.86, 0.50), 0.0);
            }
        }
        _ => {
            let (red, blue, gold) = (vec3(0.74, 0.14, 0.24), vec3(0.18, 0.26, 0.62), vec3(0.98, 0.76, 0.26));
            let l = RUG.y / STRIPS as f32 * 1.04;
            m.cuboid(Vec3::ZERO, vec3(RUG.x, 0.018, l), if i == Item::RugEnd { blue } else { red });
            for s in [-1.0, 1.0] {
                m.cuboid(vec3(s * (RUG.x - 0.07), 0.004, 0.0), vec3(0.072, 0.018, l), blue);
                m.cuboid(vec3(s * (RUG.x - 0.17), 0.004, 0.0), vec3(0.018, 0.018, l), gold);
            }
            match i {
                Item::RugEnd => m.cuboid(vec3(0.0, 0.004, 0.0), vec3(RUG.x - 0.16, 0.018, 0.02), gold),
                Item::RugGold => {
                    for x in [-0.36, 0.0, 0.36] {
                        m.block(vec3(x, 0.006, 0.0), vec3(0.075, 0.0, 0.075), Vec3::Y * 0.018, vec3(-0.075, 0.0, 0.075), gold);
                    }
                }
                _ => {
                    for x in [-0.18, 0.18] {
                        m.block(vec3(x, 0.006, 0.0), vec3(0.055, 0.0, 0.055), Vec3::Y * 0.018, vec3(-0.055, 0.0, 0.055), blue * 1.3);
                    }
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Tool;
    use crate::player::Input;

    fn offer(g: &Game) -> Option<Offer> {
        g.sports.offer(&g.player, &g.things, &g.world)
    }

    /// Einmal Aktion drücken und `n` Schritte warten.
    fn press(g: &mut Game, n: i32) {
        g.step_world(&Input::default());
        g.step_world(&Input { act: true, ..Default::default() });
        (0..n).for_each(|_| g.step_world(&Input::default()));
    }

    fn put(g: &mut Game, at: Vec3, d: Vec2) {
        g.player.enter(State::Ground);
        let q = flat(at) - d;
        (g.player.pos, g.player.vel, g.player.face) = (up3(q, g.world.height(q.x, q.y)), Vec3::ZERO, d.normalize());
        g.stream(usize::MAX);
    }

    /// Einen Schritt auf `to` zu fliegen, unterwegs etwas höher.
    fn steer(g: &mut Game, to: Vec3) {
        let mut d = to - g.player.pos;
        // Über der Plattform hieße Sinken landen
        let clear = flat(g.player.pos - g.things.vine.as_ref().unwrap().pad()).length() > PAD + 1.0;
        d.y += (flat(d).length() - 5.0).clamp(0.0, 8.0);
        g.step_world(&Input { dir: (flat(d) / 3.0).clamp_length_max(1.0), run: true, jump_held: d.y > 0.25, dive: d.y < -0.25 && clear, ..Default::default() });
        g.stream(usize::MAX);
    }

    /// Pflanzt auf dem ersten freien Platz und lässt die Ranke wachsen.
    pub fn plant(g: &mut Game) {
        (g.sports.beans, g.sports.tool, g.sports.pot) = (1, Tool::Beans, false);
        let spot = (0..2000).find_map(|k| {
            let q = Vec2::from_angle(k as f32 * 2.4) * (8.0 + 0.03 * k as f32);
            put(g, up3(q, 0.0), Vec2::Y);
            g.step_world(&Input::default());
            matches!(offer(g), Some(Offer::Fun(Fun::Sow(_)))).then_some(())
        });
        assert!(spot.is_some(), "kein Platz");
        press(g, 200);
        assert!(g.things.vine.is_some() && g.sports.beans == 0);
        // Ohne Kanne geht es nicht weiter
        assert!(!matches!(offer(g), Some(Offer::Fun(Fun::Water))) && hint(g).is_some());
        g.sports.pot = true;
        assert!(matches!(offer(g), Some(Offer::Fun(Fun::Water))));
        press(g, 120 * 10);
        assert!(g.things.vine.as_ref().unwrap().grown());
    }

    /// Ohne Münze gibt es kein Eis, mit Münze jedes Mal eine andere Sorte.
    #[test]
    fn a_coin_buys_an_ice_cream() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            let q = g.things.gelato.as_ref().unwrap_or_else(|| panic!("Welt {seed}: kein Automat"));
            let (at, yaw) = (q.pos, q.yaw);
            put(&mut g, at, -vec2(yaw.sin(), yaw.cos()) * 1.2);
            g.step_world(&Input::default());
            assert!(!matches!(offer(&g), Some(Offer::Fun(Fun::Cone(_)))) && hint(&g).is_some(), "Welt {seed}");
            g.sports.coins = 2;
            for k in 0..2 {
                assert!(matches!(offer(&g), Some(Offer::Fun(Fun::Cone(n))) if n == k), "Welt {seed}: {:?}", offer(&g));
                press(&mut g, 120 * 7);
                assert_eq!((g.sports.coins, g.sports.cones), (1 - k as u32, 1 + k as u32));
            }
        }
    }

    /// Bohnen stecken in Kisten und Büschen, beim Graben kommt nur die Gießkanne zum Vorschein.
    #[test]
    fn beans_are_never_dug_up() {
        for k in 0..20 {
            let (mut crates, mut soil) = (Sports::default(), Sports::default());
            for n in 0..60 {
                soil.extra(hash(n, k, 5), Vec3::ZERO);
            }
            assert!(soil.pot && soil.beans == 0);
            (0..4).for_each(|n| crates.crate_loot(hash(n, k, 6), Vec3::ZERO));
            assert_eq!(crates.beans, 1);
            // Einmal gepflanzt kommen keine neuen
            (crates.beans, crates.sown) = (0, true);
            (0..60).for_each(|n| crates.crate_loot(hash(n, k, 7), Vec3::ZERO));
            assert_eq!(crates.beans, 0);
        }
    }

    /// Pflanzen, gießen, von allen Seiten hinaufklettern, auf den Teppich, durch alle Ringe, landen, abspringen.
    #[test]
    fn the_beanstalk_leads_to_the_carpet() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            plant(&mut g);
            let foot = g.things.vine.as_ref().unwrap().pos;
            for side in 0..4 {
                let d = Vec2::from_angle(side as f32 * 1.7) * 0.85;
                put(&mut g, foot, d);
                g.cam.yaw = 0.0;
                let mut n = 0;
                while !(g.player.state == State::Ground && g.player.pos.y > foot.y + HIGH - 0.1) {
                    // Wie mit dem Stick: Die Richtung dreht sich mit der Kamera
                    let dir = Vec2::from_angle(g.cam.yaw).rotate(d.normalize());
                    g.step_world(&Input { dir, ..Default::default() });
                    n += 1;
                    assert!(n < 120 * 15, "Welt {seed}, Seite {side}: hängt bei {} {:?}", g.player.pos - foot, g.player.state);
                }
                // Oben fällt man nicht herunter
                for k in 0..500 {
                    g.step_world(&Input { dir: Vec2::from_angle((k / 80) as f32), ..Default::default() });
                }
                assert!((g.player.pos.y - foot.y - HIGH).abs() < 0.1, "Welt {seed}: abgestürzt");
            }
            let home = g.things.vine.as_ref().unwrap().home();
            (g.player.pos, g.player.vel) = (up3(flat(home) - Vec2::X * 0.6, foot.y + HIGH), Vec3::ZERO);
            g.step_world(&Input::default());
            assert!(matches!(offer(&g), Some(Offer::Fun(Fun::Rug))), "{:?}", offer(&g));
            press(&mut g, 60);
            assert!(g.player.carpet && g.player.state == State::Fly && !g.player.pilot);
            // Viel länger, als ein Energydrink reicht
            (0..120 * 100).for_each(|_| g.step_world(&Input::default()));
            assert!(g.player.carpet);
            let had = g.sports.points;
            for k in 0..RINGS {
                let h = &g.things.vine.as_ref().unwrap().hoops[k];
                let (at, dir) = (h.pos - Vec3::Y * 0.5, h.dir);
                for (to, n) in [(at - dir * 3.5, 1200), (at + dir * 2.5, 500)] {
                    for _ in 0..n {
                        if g.sports.ringed > k as u32 || g.player.pos.distance(to) < 0.4 {
                            break;
                        }
                        steer(&mut g, to);
                    }
                }
                assert_eq!(g.sports.ringed, k as u32 + 1, "Welt {seed}: Ring {k} verfehlt, {} statt {at}", g.player.pos);
            }
            assert_eq!(g.sports.points - had, EACH * RINGS as u32 + ALL);
            assert!(g.things.vine.as_ref().unwrap().hoops.iter().all(|h| !h.done), "neuer Kurs");
            // Zurück auf die Plattform und landen
            for _ in 0..120 * 40 {
                if flat(g.player.pos - home).length() < 0.4 { break }
                steer(&mut g, home + Vec3::Y * 3.0);
            }
            for _ in 0..600 {
                g.step_world(&Input { dive: true, ..Default::default() });
            }
            let v = g.things.vine.as_ref().unwrap();
            assert!(!g.player.carpet && g.player.state == State::Ground && v.rug == Rug::Lies && v.at.distance(g.player.pos) < 0.3, "Welt {seed}: {:?} {}", g.player.state, g.player.pos - home);
            // Wieder hinauf und abspringen: Er kehrt allein heim
            press(&mut g, 200);
            assert!(g.player.carpet);
            for _ in 0..200 {
                g.step_world(&Input { dir: Vec2::X, run: true, jump_held: true, ..Default::default() });
            }
            press(&mut g, 60);
            assert!(!g.player.carpet && g.player.state == State::Chute, "{:?}", g.player.state);
            (0..120 * 20).for_each(|_| g.step_world(&Input::default()));
            let v = g.things.vine.as_ref().unwrap();
            assert!(v.rug == Rug::Lies && v.at.distance(v.home()) < 0.1);
        }
    }

    /// Über dem See schwebt der Teppich, landen kann er dort nicht.
    #[test]
    fn the_carpet_stays_dry() {
        let mut g = Game::new(4);
        g.stream(usize::MAX);
        plant(&mut g);
        let q = g.world.places().tower.place(0.0, 9.0);
        g.things.vine.as_mut().unwrap().rug = Rug::Flies;
        g.player.pos = up3(q, WATER + 6.0);
        g.stream(usize::MAX);
        g.player.carpet = true;
        g.player.take_off();
        (0..900).for_each(|_| g.step_world(&Input { dive: true, ..Default::default() }));
        assert!(g.player.state == State::Fly && g.player.pos.y > WATER, "{:?} {}", g.player.state, g.player.pos);
    }
}
