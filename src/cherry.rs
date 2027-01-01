//! Kirschbaum: hochspringen und zugreifen, die Kerne aufheben. Dazu die versteckte Schüssel,
//! die auf dem See schwimmt, und das Kirschkernspucken.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::inventory::Tool;
use crate::models::{Item, Model};
use crate::player::{Gesture, Input, Player, State};
use crate::relics::Solid;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{G, Things, flat};
use crate::world::{WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// So hoch greifen die Hände über den Füßen, so weit daneben liegt die Kirsche höchstens.
const HANDS: f32 = 1.95;
const WIDE: f32 = 0.75;
const TALL: f32 = 0.42;
/// Nach dieser Zeit hängen neue Kirschen da.
const GROW: f32 = 60.0;
/// Kirschenpaare in Reichweite
const PAIRS: usize = 22;
/// So lange bleiben die Arme oben, so lange dauert das Aufessen.
const GRAB: f32 = 0.25;
pub const MUNCH: f32 = 0.9;

/// Schüssel: Halbmesser innen, Rand über dem Wasser, Kerne bis sie voll ist.
const BOWL: f32 = 0.30;
const RIM: f32 = 0.11;
pub const FULL: u32 = 10;
/// Spucken: Mundhöhe, Winkel, Tempo, ab hier gibt es mehr Punkte.
const MOUTH: f32 = 1.42;
const ANGLE: f32 = 0.5;
const SPIT: (f32, f32) = (2.0, 11.0);
const FAR: f32 = 6.0;
/// So nah am idealen Druck sitzt der Schuss.
const FORGIVE: f32 = 0.06;
pub const RECOIL: f32 = 0.35;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

// ---------- Baum ----------

pub struct Tree {
    pub pos: Vec3,
    /// Stielansatz der Paare und Zeit, bis sie nachgewachsen sind
    pub pairs: Vec<(Vec3, f32)>,
}

/// Laubballen der Krone: Mitte und Halbmesser.
fn crown() -> Vec<(Vec3, Vec3)> {
    let ring = (0..6).map(|k| {
        let d = Vec2::from_angle(k as f32 / 6.0 * TAU + 0.3) * 1.18;
        (vec3(d.x, 3.62 + 0.14 * (k % 2) as f32, d.y), vec3(0.98, 0.80, 0.98))
    });
    ring.chain([(vec3(0.0, 4.25, 0.0), vec3(1.45, 1.05, 1.45)), (vec3(0.25, 4.95, -0.15), vec3(0.95, 0.75, 0.95))]).collect()
}

/// Unterseite der Krone über der Stelle `q`.
fn under(q: Vec2) -> Option<f32> {
    crown().into_iter().filter_map(|(c, r)| {
        let k = 1.0 - ((q - flat(c)) / vec2(r.x, r.z)).length_squared();
        (k > 0.0).then(|| c.y - r.y * k.sqrt())
    }).min_by(f32::total_cmp)
}

impl Tree {
    pub fn new(w: &World, taken: &[Vec3]) -> Option<Self> {
        let pos = w.free_spot(14, 14.0, 2.0, taken).or_else(|| w.free_spot(15, 14.0, 1.2, taken))?;
        let pairs = (0..PAIRS as i32).filter_map(|k| {
            let q = Vec2::from_angle(k as f32 * 2.4) * (0.95 + 0.85 * unit(hash(k, 3, 91)));
            Some((pos + up3(q, under(q)? + 0.04), 0.0))
        }).collect();
        Some(Self { pos, pairs })
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_translation(self.pos)
    }

    /// Nur der Stamm steht im Weg.
    pub fn solid(&self) -> Solid {
        Solid { mid: flat(self.pos), axis: Vec2::X, half: Vec2::splat(0.17), low: self.pos.y - 0.5, top: self.pos.y + 3.0, metal: false, roof: false }
    }

    fn close(&self, p: Vec3) -> bool {
        flat(self.pos - p).length() < 3.0 && (0.0..3.5).contains(&(p.y - self.pos.y + 0.6))
    }

    /// Kirschen in Griffweite der hochgestreckten Hände.
    pub fn reach(&self, p: &Player) -> Option<usize> {
        let hand = p.pos + up3(p.face * 0.2, HANDS);
        let off = |k: usize| self.pairs[k].0 - Vec3::Y * 0.16 - hand;
        (0..self.pairs.len())
            .filter(|k| self.pairs[*k].1 <= 0.0 && flat(off(*k)).length() < WIDE && off(*k).y.abs() < TALL)
            .min_by(|a, b| off(*a).length().total_cmp(&off(*b).length()))
    }
}

pub fn tree_model() -> Model {
    let mut m = Model::default();
    let (bark, leaf) = (vec3(0.40, 0.23, 0.18), vec3(0.24, 0.50, 0.20));
    m.rod(vec3(0.0, -0.3, 0.0), vec3(0.0, 0.3, 0.0), 0.34, 0.20, 9, bark, 2.5);
    m.rod(vec3(0.0, 0.3, 0.0), vec3(0.0, 2.5, 0.0), 0.20, 0.15, 9, bark, 2.5);
    for (k, (c, r)) in crown().into_iter().enumerate() {
        if k < 6 {
            m.rod(vec3(0.0, 2.1 + 0.07 * k as f32, 0.0), c, 0.09, 0.05, 6, bark, 2.5);
        }
        m.blob(c, r, 0.08, 3, false, leaf * (0.94 + 0.06 * (k % 3) as f32), 1.0, 60 + k as i32);
        // Auch außen in der Krone leuchtet es rot, dort kommt niemand hin
        for i in 0..7 {
            let (a, up) = (unit(hash(i, k as i32, 5)) * TAU, 0.1 + 0.8 * unit(hash(i, k as i32, 6)));
            let d = vec3(a.cos() * (1.0 - up * up).sqrt(), up, a.sin() * (1.0 - up * up).sqrt());
            for s in [-1.0, 1.0] {
                m.blob(c + d * r * 1.03 + vec3(-d.z, 0.0, d.x) * 0.06 * s, Vec3::splat(0.065), 0.0, 1, false, vec3(0.70, 0.05, 0.10), 0.0, i);
            }
        }
    }
    m
}

// ---------- Schüssel ----------

/// Schüssel auf dem Wasser; sie treibt langsam um `home`.
pub struct Bowl {
    pub pos: Vec3,
    vel: Vec2,
    home: Vec2,
    pub pits: u32,
    t: f32,
}

/// Fliegender Kirschkern; `from`: hier wurde gespuckt.
pub struct Pit {
    pub pos: Vec3,
    vel: Vec3,
    from: Vec2,
}

/// Wasser vor der Figur und, weiter draußen, genug Tiefe für die Schüssel.
fn berth(p: &Player, things: &Things, w: &World) -> Option<(Vec3, Vec2)> {
    let deep = |q: Vec2, d: f32| w.height(q.x, q.y) < w.water(q.x, q.y) - d;
    let here = flat(p.pos);
    let q = [0.8, 1.2, 1.7].into_iter().map(|d| here + p.face * d).find(|q| deep(*q, 0.25))?;
    let at = up3(q, w.water(q.x, q.y));
    if p.pos.y > at.y + 0.9 {
        return None;
    }
    if things.frozen(at).is_some() {
        return None;
    }
    let far = [4.8, 4.0, 5.6, 3.2].into_iter().flat_map(|l| [0.0, 0.35, -0.35, 0.7, -0.7].map(|a| here + Vec2::from_angle(a).rotate(p.face) * l));
    let free = |h: &Vec2| (1..=6).all(|k| deep(q.lerp(*h, k as f32 / 6.0), 0.25)) && (0..8).all(|k| deep(*h + Vec2::from_angle(k as f32 * TAU / 8.0) * 0.8, 0.25));
    Some((at, far.into_iter().find(free)?))
}

pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    if s.bowl && p.state == State::Ground && berth(p, things, w).is_some() {
        out.push(Offer::Fun(Fun::Dish));
    }
    if things.bowl.as_ref().is_some_and(|b| flat(b.pos - p.pos).length() < 1.5 && (p.pos.y - b.pos.y).abs() < 1.6) {
        out.insert(0, Offer::Fun(Fun::Regain));
    }
}

/// Was hier zu tun ist.
pub fn hint(g: &Game) -> Option<&'static str> {
    let (s, p) = (&g.sports, &g.player);
    if !matches!(s.act, Act::None) || p.state != State::Ground {
        return None;
    }
    if s.pits == 0 && g.things.cherry.as_ref().is_some_and(|t| t.close(p.pos)) {
        return Some("KIRSCHEN! SPRING HOCH UND GREIF MIT AKTION DANACH.");
    }
    (s.tool == Tool::Pits && g.things.bowl.is_none() && p.pos.y < WATER + 0.9).then_some(if s.bowl { "SETZ ERST DIE SCHÜSSEL AUFS WASSER." } else { "MIT EINER SCHÜSSEL KÖNNTEST DU ZIELSPUCKEN. SUCH EINE!" })
}

fn mouth(p: &Player) -> Vec3 {
    p.pos + up3(p.face * 0.25, MOUTH)
}

/// Idealer Druck und Richtung zur Schüssel, wenn die Figur ungefähr hinschaut.
pub fn ideal(p: &Player, things: &Things) -> Option<(f32, Vec2)> {
    let b = things.bowl.as_ref()?;
    let d = flat(b.pos - p.pos);
    if d.angle_between(p.face).abs() > 0.35 {
        return None;
    }
    let (x, rise) = (d.length() - 0.25, b.pos.y + RIM - p.pos.y - MOUTH);
    let drop = x * ANGLE.tan() - rise;
    if x < 0.3 || drop <= 0.05 {
        return None;
    }
    let k = (x / ANGLE.cos() * (G / (2.0 * drop)).sqrt() - SPIT.0) / (SPIT.1 - SPIT.0);
    (0.0..=1.0).contains(&k).then(|| (k, d.normalize()))
}

fn launch(p: &Player, things: &Things, k: f32) -> Vec3 {
    let (k, d) = match ideal(p, things) {
        Some((i, d)) => (if (i - k).abs() < FORGIVE { i } else { k }, d),
        None => (k, p.face),
    };
    let v = SPIT.0 + (SPIT.1 - SPIT.0) * k;
    up3(d * v * ANGLE.cos(), v * ANGLE.sin())
}

/// Punkte der Flugbahn beim Zielen.
pub fn aim(p: &Player, things: &Things, w: &World, k: f32) -> Vec<Vec3> {
    let (from, v) = (mouth(p), launch(p, things, k));
    (1..24).map(|k| k as f32 * 0.07).map(|t| from + v * t - Vec3::Y * (G * t * t / 2.0)).take_while(|q| q.y > w.height(q.x, q.z).max(w.water(q.x, q.z))).collect()
}

pub fn gesture(fun: Fun, t: f32) -> Gesture {
    match fun {
        Fun::Spit => Gesture::Spit((t / 0.5).min(1.0)),
        _ => Gesture::None,
    }
}

impl Sports {
    /// In der Luft unter dem Kirschbaum greift die Aktionstaste nach oben.
    pub fn grab(&mut self, p: &mut Player, things: &mut Things, input: &mut Input) {
        self.grab_t = (self.grab_t - DT).max(0.0);
        self.munch_t = (self.munch_t - DT).max(0.0);
        self.spat_t = (self.spat_t - DT).max(0.0);
        let Some(tree) = things.cherry.as_mut().filter(|t| t.close(p.pos)) else { return };
        if !input.act || p.state != State::Air || !matches!(self.act, Act::None) {
            return;
        }
        // Hier wird gegriffen und nichts geworfen
        input.act = false;
        if self.munch_t > 0.0 {
            return;
        }
        self.grab_t = GRAB;
        if let Some(k) = tree.reach(p) {
            tree.pairs[k].1 = GROW;
            self.petals = Some(tree.pairs[k].0);
            self.pits += 2;
            self.cherries += 2;
            self.points += 2;
            (self.grab_t, self.munch_t) = (0.0, MUNCH);
            self.noises.push(Noise::Rustle);
            self.message = Some((if self.cherries == 2 { "LECKER! DIE KERNE HEBST DU AUF. +2" } else { "KIRSCHEN GEPFLÜCKT! +2" }.to_string(), 2.0));
        }
    }

    /// Schüssel aussetzen und einsammeln, Kerne spucken.
    pub fn spitting(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, w: &World, input: &Input) -> Option<Fun> {
        match fun {
            Fun::Dish => {
                let (at, home) = berth(p, things, w)?;
                things.bowl = Some(Bowl { pos: at, vel: p.face * 1.4, home, pits: 0, t: 0.0 });
                self.bowl = false;
                self.plop = Some(at);
                self.noises.push(Noise::Plosh);
                self.message = Some((if self.pits > 0 { "SIE SCHWIMMT! JETZT SPUCK DIE KERNE HINEIN." } else { "SIE SCHWIMMT! JETZT FEHLEN NOCH KIRSCHKERNE." }.to_string(), 3.2));
                if self.pits > 0 {
                    self.tool = Tool::Pits;
                }
                None
            }
            Fun::Regain => {
                self.pits += things.bowl.take()?.pits;
                self.bowl = true;
                self.noises.push(Noise::Plosh);
                self.message = Some(("SCHÜSSEL WIEDER EINGEPACKT.".to_string(), 2.0));
                None
            }
            _ => {
                if t == 0.0 && let Some(b) = &things.bowl {
                    // Gleich grob zur Schüssel drehen
                    let d = flat(b.pos - p.pos);
                    if d.length() < 13.0 && d.angle_between(p.face).abs() < 1.2 {
                        p.face = d.normalize_or(p.face);
                    }
                }
                if input.dir.length() > 0.3 {
                    let turn = p.face.angle_between(input.dir);
                    p.face = Vec2::from_angle(turn.clamp(-1.0, 1.0) * 1.6 * DT).rotate(p.face);
                }
                if input.act {
                    return Some(fun);
                }
                let v = launch(p, things, self.charging().unwrap_or(0.0));
                things.pits.push(Pit { pos: mouth(p), vel: v, from: flat(p.pos) });
                self.pits -= 1;
                self.spat_t = RECOIL;
                self.noises.push(Noise::Pop);
                None
            }
        }
    }
}

/// Kirschen wachsen nach, die Schüssel treibt, Kerne fliegen.
pub fn update(g: &mut Game) {
    if let Some(t) = &mut g.things.cherry {
        t.pairs.iter_mut().for_each(|q| q.1 = (q.1 - DT).max(0.0));
    }
    if let Some(b) = &mut g.things.bowl {
        b.t += DT;
        let want = b.home + vec2((b.t * 0.31).sin(), (b.t * 0.23).cos()) * 0.45 - flat(b.pos);
        b.vel += (want.clamp_length_max(1.0) * 0.9 - b.vel) * (1.2 * DT);
        let q = flat(b.pos) + b.vel * DT;
        let (h, level) = (g.world.height(q.x, q.y), g.world.water(q.x, q.y));
        if h < level - 0.1 {
            b.pos = up3(q, level + 0.015 * (b.t * 2.3).sin());
        } else {
            // Ufer, oder der See ist leer und sie liegt am Grund
            b.vel = Vec2::ZERO;
            b.pos.y = g.world.water(b.pos.x, b.pos.z).max(g.world.height(b.pos.x, b.pos.z) + 0.08);
        }
    }
    let mut splashes = Vec::new();
    let (w, s, bowl) = (&g.world, &mut g.sports, &mut g.things.bowl);
    g.things.pits.retain_mut(|k| {
        let was = k.pos;
        k.vel.y -= G * DT;
        k.pos += k.vel * DT;
        let rim = bowl.as_ref().map_or(0.0, |b| b.pos.y) + RIM;
        if let Some(b) = bowl && was.y >= rim && k.pos.y < rim {
            let at = was.lerp(k.pos, (was.y - rim) / (was.y - k.pos.y));
            if flat(at - b.pos).length() < BOWL {
                let far = flat(b.pos).distance(k.from);
                let n = if far >= FAR { 15 } else { 10 };
                b.pits += 1;
                s.spat += 1;
                s.points += n;
                s.noises.push(Noise::Clang);
                s.message = Some((format!("KERN {} VON {FULL} IN DER SCHÜSSEL! +{n}", b.pits), 2.2));
                if b.pits >= FULL {
                    b.pits = 0;
                    s.points += 50;
                    s.petals = Some(b.pos + Vec3::Y * 0.4);
                    s.noises.push(Noise::Found);
                    s.message = Some(("SCHÜSSEL VOLL! MEISTERSPUCKER! +50".to_string(), 3.4));
                }
                return false;
            }
        }
        let h = w.height(k.pos.x, k.pos.z);
        let level = w.water(k.pos.x, k.pos.z);
        if k.pos.y > h.max(level) {
            return true;
        }
        splashes.push((up3(flat(k.pos), h.max(level)), h < level));
        false
    });
    for (at, wet) in splashes {
        if wet {
            g.sports.noises.push(Noise::Plosh);
            g.burst(5, at, 0.6, 1.6, Bits::Drop);
        } else {
            g.burst(2, at, 0.4, 0.8, Bits::Dust);
        }
    }
}

/// Kirschen am Baum, Schüssel samt Kernen, fliegende Kerne.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    if let Some(t) = &g.things.cherry {
        for (k, (at, gone)) in t.pairs.iter().enumerate() {
            let big = 1.0 - smooth(0.0, 8.0, *gone);
            if big > 0.05 {
                let sway = Quat::from_rotation_y(k as f32 * 1.7) * Quat::from_rotation_x(0.10 * (g.time * 1.6 + k as f32).sin());
                out.push((Item::Cherry, Mat4::from_scale_rotation_translation(Vec3::splat(big * 1.25), sway, *at)));
            }
        }
    }
    if let Some(b) = &g.things.bowl {
        let tilt = Quat::from_rotation_y(b.t * 0.2) * Quat::from_rotation_x(0.05 * (b.t * 2.1).sin());
        let f = Mat4::from_rotation_translation(tilt, b.pos);
        out.push((Item::Bowl, f));
        for k in 0..b.pits.min(FULL) {
            let d = Vec2::from_angle(k as f32 * 2.4) * 0.05 * (k as f32).sqrt();
            out.push((Item::Pit, f * Mat4::from_translation(up3(d, 0.0))));
        }
    }
    for k in &g.things.pits {
        out.push((Item::Pit, Mat4::from_scale_rotation_translation(Vec3::splat(1.5), Quat::from_rotation_x(k.pos.y * 9.0), k.pos)));
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    match i {
        Item::Cherry => {
            // Ein Paar an langen Stielen, der Ansatz liegt im Ursprung
            let (red, stem) = (vec3(0.70, 0.05, 0.10), vec3(0.36, 0.50, 0.18));
            for (x, y) in [(-0.055, -0.155), (0.055, -0.180)] {
                m.rod(Vec3::ZERO, vec3(x * 0.7, y * 0.5, 0.0), 0.007, 0.006, 5, stem, 0.0);
                m.rod(vec3(x * 0.7, y * 0.5, 0.0), vec3(x, y + 0.045, 0.0), 0.006, 0.006, 5, stem, 0.0);
                m.blob(vec3(x, y, 0.0), vec3(0.052, 0.050, 0.052), 0.0, 2, false, red, 0.0, 1);
                m.blob(vec3(x - 0.018, y + 0.022, 0.036), Vec3::splat(0.011), 0.0, 1, false, vec3(0.95, 0.70, 0.70), 0.0, 1);
            }
            m.blob(vec3(0.045, 0.004, 0.0), vec3(0.055, 0.008, 0.026), 0.0, 1, false, vec3(0.28, 0.56, 0.22), 0.3, 1);
        }
        Item::Pit => m.blob(Vec3::ZERO, vec3(0.022, 0.027, 0.020), 0.0, 1, false, vec3(0.66, 0.46, 0.28), 0.1, 1),
        _ => {
            // Emailschüssel, innen hell, mit blauem Rand; die Wasserlinie liegt im Ursprung
            let (out, inside, blue) = (vec3(0.84, 0.30, 0.22), vec3(0.78, 0.76, 0.68), vec3(0.16, 0.26, 0.56));
            const N: usize = 20;
            let wall = [(0.13, -0.07), (0.22, -0.035), (0.285, 0.03), (0.32, RIM)];
            let at = |k: usize, r: f32, y: f32| up3(Vec2::from_angle(k as f32 / N as f32 * TAU) * r, y);
            for (q, e) in wall.windows(2).map(|q| (q[0], q[1])) {
                for k in 0..N {
                    m.plate([at(k, q.0, q.1), at(k + 1, q.0, q.1), at(k + 1, e.0, e.1), at(k, e.0, e.1)], Vec3::Y * 0.4, out);
                    let c = [at(k, q.0 - 0.014, q.1 + 0.012), at(k + 1, q.0 - 0.014, q.1 + 0.012), at(k + 1, e.0 - 0.014, e.1), at(k, e.0 - 0.014, e.1)];
                    let mid = (c[0] + c[2]) / 2.0;
                    m.plate(c, vec3(mid.x, 0.0, mid.z) * 3.0 - Vec3::Y * 0.4, inside);
                }
            }
            m.disc(Vec3::Y * -0.058, Vec3::Y, 0.125, N as u32, inside * 0.92, 0.0);
            (0..N).for_each(|k| m.rod(at(k, 0.315, RIM), at(k + 1, 0.315, RIM), 0.014, 0.014, 5, blue, 0.0));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(g: &mut Game, n: i32, i: Input) {
        (0..n).for_each(|_| g.step_world(&i));
    }

    fn under_tree(seed: u32) -> Option<Game> {
        let mut g = Game::new(seed);
        g.stream(usize::MAX);
        let t = g.things.cherry.as_ref()?;
        let q = flat(t.pairs[0].0);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel) = (up3(q, g.world.height(q.x, q.y)), Vec3::ZERO);
        g.player.face = flat(g.player.pos - g.things.cherry.as_ref().unwrap().pos).normalize();
        hold(&mut g, 30, Input::default());
        Some(g)
    }

    /// Fast jede Welt hat einen Kirschbaum; Kirschen gibt es nur im Sprung und nur mit Zugreifen.
    #[test]
    fn cherries_need_a_jump_and_a_grab() {
        let mut found = 0;
        for seed in 0..8 {
            let Some(mut g) = under_tree(seed) else { continue };
            found += 1;
            g.sports.tool = Tool::Stones;
            hold(&mut g, 40, Input { act: true, ..Default::default() });
            assert_eq!(g.sports.pits, 0, "Welt {seed}: im Stehen gepflückt");
            hold(&mut g, 60, Input::default());
            let leap = |g: &mut Game, act: bool| {
                for k in 0..90 {
                    g.step_world(&Input { jump: k == 0, jump_held: k < 30, act: act && k > 8, ..Default::default() });
                }
            };
            leap(&mut g, false);
            assert_eq!(g.sports.pits, 0, "Welt {seed}: ohne Zugreifen gepflückt");
            g.sports.tool = Tool::Hands;
            leap(&mut g, true);
            assert!(g.sports.pits >= 2 && g.sports.cherries == g.sports.pits, "Welt {seed}: nichts erwischt");
            let gone = |g: &Game| g.things.cherry.as_ref().unwrap().pairs.iter().filter(|q| q.1 > 0.0).count();
            assert_eq!(gone(&g) as u32 * 2, g.sports.pits);
            hold(&mut g, 120 * 61, Input::default());
            assert_eq!(gone(&g), 0, "nichts nachgewachsen");
        }
        assert!(found >= 6, "nur {found} Kirschbäume");
    }

    /// Ufer, an dem sich die Schüssel aussetzen lässt.
    fn shore(seed: u32) -> Option<Game> {
        let mut g = Game::new(seed);
        let c = flat(g.world.places().tower.pos);
        g.player.pos = up3(c, 2.0);
        g.stream(usize::MAX);
        g.player.enter(State::Ground);
        for (a, l) in (0..48).flat_map(|a| (0..60).map(move |l| (a, l))) {
            let d = Vec2::from_angle(a as f32 / 48.0 * TAU);
            let q = c + d * l as f32 * 0.5;
            let h = g.world.height(q.x, q.y);
            if !(WATER + 0.05..WATER + 0.6).contains(&h) || g.things.solids.iter().any(|s| s.covers(q, 1.0)) {
                continue;
            }
            for f in [d, -d] {
                (g.player.pos, g.player.face, g.player.vel) = (up3(q, h), f, Vec3::ZERO);
                if berth(&g.player, &g.things, &g.world).is_some() {
                    hold(&mut g, 20, Input::default());
                    if g.player.state == State::Ground && berth(&g.player, &g.things, &g.world).is_some() {
                        return Some(g);
                    }
                }
            }
        }
        None
    }

    /// Aussetzen, zielen, treffen, danebenspucken und die Schüssel wieder einsammeln.
    #[test]
    fn pits_land_in_the_bowl() {
        let mut tried = 0;
        for seed in 1..6 {
            let Some(mut g) = shore(seed) else { continue };
            tried += 1;
            (g.sports.bowl, g.sports.pits, g.sports.tool) = (true, 12, Tool::Bowl);
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Dish)));
            hold(&mut g, 1, Input { act: true, ..Default::default() });
            hold(&mut g, 700, Input::default());
            assert!(g.things.bowl.is_some() && !g.sports.bowl && g.sports.tool == Tool::Pits);
            let had = g.sports.points;
            for _ in 0..FULL {
                for k in 0..600 {
                    // Loslassen, wenn der Druck die Marke erreicht
                    let ready = k > 10 && ideal(&g.player, &g.things).zip(g.sports.charging()).is_some_and(|((i, _), k)| (i - k).abs() < 0.03);
                    hold(&mut g, 1, Input { act: !ready, ..Default::default() });
                    if ready {
                        break;
                    }
                }
                hold(&mut g, 200, Input::default());
            }
            assert_eq!((g.sports.spat, g.sports.pits), (FULL, 2), "Welt {seed}");
            assert!(g.sports.points - had >= 10 * FULL + 50 && g.things.pits.is_empty());
            // Kurz angetippt fliegt der Kern ins Wasser
            hold(&mut g, 2, Input { act: true, ..Default::default() });
            hold(&mut g, 200, Input::default());
            assert_eq!((g.sports.spat, g.sports.pits), (FULL, 1), "Welt {seed}");
            let at = g.things.bowl.as_ref().unwrap().pos;
            g.player.pos = at + vec3(0.9, -1.1, 0.0);
            g.player.enter(State::Swim);
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Regain)));
            hold(&mut g, 1, Input { act: true, ..Default::default() });
            hold(&mut g, 2, Input::default());
            assert!(g.things.bowl.is_none() && g.sports.bowl);
        }
        assert!(tried >= 3, "nur {tried} Ufer");
    }

    /// Die Schüssel steckt irgendwo und kommt recht bald zum Vorschein, aber nur einmal.
    #[test]
    fn the_bowl_turns_up_once() {
        for seed in 0..20 {
            let mut s = Sports::default();
            let when = (0..60).find(|k| { s.crate_loot(hash(*k, seed, 3), Vec3::ZERO); s.bowl });
            assert!(when.is_some_and(|k| k < 40), "{when:?}");
            s.bowl = false;
            (60..160).for_each(|k| s.crate_loot(hash(k, seed, 3), Vec3::ZERO));
            assert!(!s.bowl, "zweite Schüssel");
        }
    }
}
