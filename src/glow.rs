//! Leuchthöhle: Unter einem See liegen stockdunkle, geflutete Kammern, in denen nur die Bewohner leuchten.

use crate::den::Glow as Light;
use crate::fauna::{self, Home, Pose, Sort, Swimmer, octopus};
use crate::fun::Fun;
use crate::game::{Bit, Bits, Camera, DT, Game, Pad};
use crate::grotto::{Exit, Under, curve, smooth};
use crate::models::{Item, Model};
use crate::player::{Gesture, Player, State};
use crate::spine::Wavy;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Lage der Höhle, weit unter allem anderen
const HALL: Vec3 = vec3(0.0, -200.0, 0.0);
const SWIM: f32 = 3.6;
/// Weg durch die Höhle mit dem Halbmesser an jeder Stelle: Gänge und drei Kammern
const WAY: [(Vec3, f32); 12] = [
    (vec3(0.0, 0.0, 0.0), 2.1), (vec3(2.0, -1.5, -9.0), 2.1), (vec3(-2.0, -4.0, -18.0), 2.4),
    (vec3(-3.0, -6.0, -32.0), 7.5),
    (vec3(3.0, -7.0, -46.0), 2.5), (vec3(7.0, -9.0, -55.0), 2.6),
    (vec3(6.0, -12.0, -72.0), 10.5),
    (vec3(-2.0, -13.0, -89.0), 2.6), (vec3(-8.0, -12.0, -97.0), 2.6),
    (vec3(-13.0, -10.0, -111.0), 8.0),
    (vec3(-15.0, -4.0, -123.0), 2.5), (vec3(-15.0, 3.0, -129.0), 2.2),
];
/// Kammern in `WAY`
const ROOMS: [usize; 3] = [3, 6, 9];

// ---------- Eingang im See ----------

pub struct Mouth {
    pub pos: Vec3,
    /// Hinaus ins offene Wasser
    pub dir: Vec2,
}

/// Ebene Stelle am Grund eines Sees, abseits von Luke, Becken und der anderen Tauchhöhle.
pub fn find(w: &World, dock: Option<Vec3>) -> Option<Mouth> {
    let q = w.places();
    let (other, _) = crate::grotto::mouth(w);
    let (boat, tower) = (flat(q.boat.pos), q.tower.place(0.0, 6.0));
    let clear = |p: Vec2| w.salty(p) && w.deep.is_none_or(|d| d.off(p) > 4.5) && boat.distance(p) > 9.0 && tower.distance(p) > 17.0 && flat(other).distance(p) > 16.0 && dock.is_none_or(|d| flat(d).distance(p) > 13.0) && w.river.as_ref().is_none_or(|r| r.off(p) > 9.0) && w.canal.as_ref().is_none_or(|c| c.off(p) > 9.0) && w.surf.is_none_or(|s| flat(s.pos).distance(p) > 24.0);
    let bed = |p: Vec2| { let q = w.point(p.x.round() as i32, p.y.round() as i32); if q.rim - q.h > 1.0 || w.plugs.iter().any(|k| k.covers(p.x, p.y)) { 9.0 } else { q.h } };
    let ring = |p: Vec2, r: f32, n: i32| (0..n).map(move |k| p + Vec2::from_angle(k as f32 * TAU / n as f32) * r);
    let fit = |p: Vec2, deep: f32| {
        let h = bed(p);
        if h > deep || !clear(p) || !ring(p, 2.0, 8).all(|q| (bed(q) - h).abs() < 0.6) || !ring(p, 4.0, 8).all(|q| bed(q) < -1.8) {
            return None;
        }
        let run = |d: Vec2| (1..14).take_while(|k| bed(p + d * 1.5 * *k as f32) < -1.6).count();
        let dir = (0..16).map(|k| Vec2::from_angle(k as f32 * TAU / 16.0)).max_by_key(|d| run(*d))?;
        Some(Mouth { pos: vec3(p.x, w.height(p.x, p.y), p.y), dir })
    };
    [-3.0, -2.6].into_iter().find_map(|deep| (30..260).step_by(3).flat_map(|r| ring(Vec2::ZERO, r as f32, (r as f32 * TAU / 4.0) as i32 + 1)).find_map(|p| fit(p, deep)))
}

impl Mouth {
    pub fn build(&self) -> (Model, Mat4, f32) {
        let mut m = Model::default();
        let rock = vec3(0.34, 0.34, 0.46);
        for k in 0..9 {
            let a = PI * k as f32 / 8.0;
            let r = 0.50 + 0.18 * unit(hash(k, 1, 14));
            m.blob(vec3(a.cos() * 1.40, a.sin() * 1.45 + 0.1, 0.0), vec3(r, r, r * 1.2), 0.25, 1, true, rock * (0.85 + 0.3 * unit(hash(k, 2, 14))), 1.0, k);
        }
        m.blob(vec3(0.0, 0.45, -1.4), vec3(2.1, 1.5, 1.4), 0.22, 2, true, rock * 0.8, 1.0, 22);
        m.disc(vec3(0.0, 0.80, 0.12), Vec3::Z, 1.30, 14, vec3(0.01, 0.03, 0.06), 0.0);
        for (k, at) in [vec3(1.35, 0.15, 0.65), vec3(-1.45, 0.15, 0.55), vec3(0.95, 1.55, 0.35), vec3(-0.70, 1.75, 0.35)].into_iter().enumerate() {
            fauna::coral(&mut m, at, vec3(at.x * 0.3, 1.0, 0.5).normalize(), [0, 2, 1, 4][k], 0.75);
        }
        (m, Mat4::from_rotation_translation(Quat::from_rotation_y(crate::drive::yaw_of(self.dir)), self.pos), 4.0)
    }

    fn front(&self) -> Vec3 {
        self.pos + vec3(self.dir.x, 0.0, self.dir.y) * 0.8
    }

    /// Hierhin geht es wieder hinaus.
    pub fn out(&self) -> Vec3 {
        self.pos + vec3(self.dir.x, 0.0, self.dir.y) * 2.6 + Vec3::Y * 0.6
    }
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if p.state == State::Swim && things.glow.as_ref().is_some_and(|m| flat(m.front() - p.pos).length() < 2.6) {
        out.insert(0, Offer::Fun(Fun::Glow));
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let m = g.things.glow.as_ref()?;
    (g.player.state == State::Swim && matches!(g.sports.act, Act::None) && !g.player.deep && flat(m.front() - g.player.pos).length() < 7.0).then_some("DA UNTEN SCHIMMERT ETWAS IM DUNKELN. TAUCH HINUNTER!")
}

/// Schimmernde Pünktchen steigen aus dem Eingang.
pub fn update(g: &mut Game) {
    let Some(m) = &g.things.glow else { return };
    if g.tick % 8 == 0 && m.pos.distance(g.player.pos) < 45.0 {
        let k = hash(g.tick, 7, 15);
        g.bits.push(Bit { pos: m.front() + vec3(unit(k) - 0.5, 0.9, unit(k >> 8) - 0.5) * 1.2, vel: vec3(unit(k >> 12) - 0.5, 1.5, unit(k >> 20) - 0.5), life: 2.4, kind: if g.tick % 24 == 0 { Bits::Bubble } else { Bits::Glim } });
    }
}

// ---------- In der Höhle ----------

pub struct Glow {
    line: Vec<Vec3>,
    /// Halbmesser an jeder Stützstelle
    wide: Vec<f32>,
    swim: Vec<Swimmer>,
    /// Ein Krake hängt in der letzten Kammer.
    octo: Vec3,
    pearl: Vec3,
    left: bool,
    near: bool,
    /// Hier ist gerade die Figur, ringsum treiben Leuchtpunkte.
    here: Vec3,
    held: bool,
    rooms: u32,
    tick: i32,
    t: f32,
}

fn cave() -> (Vec<Vec3>, Vec<f32>) {
    let line = curve(&WAY.map(|q| q.0), 1.0);
    // Stützstelle jedes Wegpunkts, dazwischen weich überblenden
    let knots: Vec<f32> = WAY.iter().map(|q| (0..line.len()).min_by(|a, b| line[*a].distance_squared(q.0).total_cmp(&line[*b].distance_squared(q.0))).unwrap() as f32).collect();
    let wide = (0..line.len()).map(|i| {
        let s = i as f32;
        let k = knots.windows(2).position(|k| s <= k[1]).unwrap_or(knots.len() - 2);
        WAY[k].1 + (WAY[k + 1].1 - WAY[k].1) * smooth(knots[k], knots[k + 1], s)
    }).collect();
    (line, wide)
}

impl Glow {
    pub fn new(p: &mut Player, cam: &mut Camera, taken: bool) -> Self {
        let (line, wide) = cave();
        let mut swim = Vec::new();
        for (room, list) in ROOMS.iter().zip([
            &[(Sort::Neon, 14), (Sort::Jelly(0), 3), (Sort::Jelly(2), 2), (Sort::Eel, 1)][..],
            &[(Sort::Jelly(0), 6), (Sort::Jelly(1), 6), (Sort::Jelly(2), 4), (Sort::Lantern, 10), (Sort::Eel, 1)],
            &[(Sort::Neon, 10), (Sort::Jelly(1), 3), (Sort::Viper, 1), (Sort::Eel, 1)],
        ]) {
            let (mid, r) = WAY[*room];
            for (sort, n) in list {
                (0..*n).for_each(|k| swim.push(Swimmer::new(*sort, Home { mid: HALL + mid, wide: r * 0.60, high: r * 0.42 }, hash(k, swim.len() as i32, 83))));
            }
        }
        let (last, r) = WAY[9];
        let mut g = Glow { line, wide, swim, octo: HALL + last + vec3(2.5, -1.5, 1.0), pearl: HALL + last + vec3(-1.2, 0.35 - r, 1.5), left: !taken, near: false, here: HALL, held: true, rooms: 0, tick: 0, t: 0.0 };
        (p.trip, p.roll, p.suit, p.coat, p.pilot) = (None, 0.0, true, false, false);
        p.enter(State::Swim);
        g.put(p, cam, 3.0);
        g
    }

    /// Stellt die Figur `s` Meter weit in die Höhle.
    pub fn put(&mut self, p: &mut Player, cam: &mut Camera, s: f32) {
        let i = (s as usize).min(self.line.len() - 2);
        let d = flat(self.line[i + 1] - self.line[i]).normalize_or(-Vec2::Y);
        p.deep = true;
        (p.pos, p.vel, p.face) = (HALL + self.line[i] - Vec3::Y * 0.7, Vec3::ZERO, d);
        (cam.yaw, cam.pitch, cam.fov) = (d.x.atan2(-d.y), 0.10, 1.05);
        cam.focus = p.pos + Vec3::Y * 0.8;
        cam.eye = cam.focus - vec3(d.x, 0.0, d.y) * 1.6;
    }

    /// Nächste Stelle der Mittellinie im Verhältnis zur Weite dort: Weg, Mitte, Halbmesser.
    fn core(&self, q: Vec3) -> (f32, Vec3, f32) {
        self.line.windows(2).enumerate().map(|(i, w)| {
            let d = w[1] - w[0];
            let k = ((q - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            (i as f32 + k, w[0] + d * k, self.wide[i] + (self.wide[i + 1] - self.wide[i]) * k)
        }).min_by(|a, b| (a.1.distance(q) - a.2).total_cmp(&(b.1.distance(q) - b.2))).unwrap()
    }

    /// Schiebt einen Punkt so weit in die Höhle, dass er `gap` Abstand zur Wand hat.
    fn keep(&self, q: Vec3, gap: f32) -> Vec3 {
        let (_, mid, r) = self.core(q);
        mid + (q - mid).clamp_length_max(r - gap)
    }
}

impl Under for Glow {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, bits: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.tick += 1;
        self.t += DT;
        (p.gesture, p.lean) = (Gesture::None, Vec2::ZERO);
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.9, 1.1);
        cam.fov = 1.05;
        let mid = p.pos - HALL + Vec3::Y * 0.7;
        let (way, _, r) = self.core(mid);
        let i = (way as usize).min(self.line.len() - 2);
        let along = (self.line[i + 1] - self.line[i]).normalize();
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        // In den engen Gängen folgt die Figur Anstieg und Gefälle von selbst, in den Kammern schwimmt sie frei
        let on = dir.dot(flat(along).normalize_or_zero());
        let tight = 1.0 - smooth(2.8, 4.5, r);
        let mut want = vec3(dir.x, along.y * on * 1.3 * tight, dir.y);
        want.y += if pad.jump_held { 0.8 } else if pad.dive { -0.8 } else { 0.0 };
        if way > self.line.len() as f32 - 9.0 && on > 0.2 {
            want.y = want.y.max(0.8);
        }
        p.vel += (want * SWIM * if pad.run { 1.35 } else { 1.0 } - p.vel) * (1.0 - (-3.5 * DT).exp());
        let q = self.keep(mid + p.vel * DT, 0.85);
        p.pos = HALL + q - Vec3::Y * 0.7;
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-7.0 * DT).exp())).rotate(p.face).normalize();
        }
        p.anim += DT * (0.5 + 0.5 * p.vel.length() / SWIM);
        p.deep = true;
        if self.tick % 40 < 6 && self.tick % 3 == 0 {
            let k = hash(self.tick, 5, 3);
            bits.push(Bit { pos: p.pos + vec3(unit(k) * 0.2 - 0.1, 1.3, unit(k >> 9) * 0.2 - 0.1), vel: Vec3::Y * 0.6, life: 1.4, kind: Bits::Bubble });
        }
        crate::abyss::glimmer(self.tick, p, bits);
        let me = p.pos + Vec3::Y * 0.8;
        self.here = me;
        for f in &mut self.swim {
            // Was weit weg im Dunkeln ist, darf ruhen
            if f.pos.distance(me) < 34.0 {
                f.step(Some(me), DT);
            }
        }
        // Kamera bleibt in der Höhle, in den Kammern etwas weiter weg
        cam.focus += (p.pos + Vec3::Y * 0.8 - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let back = vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos()) * (2.9 + 1.6 * (1.0 - tight));
        cam.eye = HALL + self.keep(cam.focus - back - HALL, 0.55);
        // Erste Male
        for (k, room) in ROOMS.iter().enumerate() {
            let (at, r) = WAY[*room];
            if self.rooms >> k & 1 == 0 && q.distance(at) < r * 0.9 {
                self.rooms |= 1 << k;
                s.message = Some((["ALLES LEUCHTET VON SELBST!", "DIE KAMMER DER LEUCHTQUALLEN", if self.left { "DA UNTEN GLÄNZT ETWAS IN EINER MUSCHEL..." } else { "DIE MUSCHEL IST LEER" }][k].to_string(), 3.0));
            }
        }
        self.near = self.left && self.pearl.distance(me) < 2.4;
        if self.near && press {
            (self.left, self.near, s.pearl) = (false, false, true);
            s.points += 50;
            s.noises.push(Noise::Found);
            s.message = Some(("EINE LEUCHTENDE RIESENPERLE! +50".to_string(), 3.2));
            for i in 0..24 {
                let h = hash(i, 4, 84);
                bits.push(Bit { pos: self.pearl, vel: vec3(unit(h) - 0.5, unit(h >> 8), unit(h >> 16) - 0.5) * 3.0, life: 1.6, kind: Bits::Glim });
            }
        }
        (way < 0.8 || way > self.line.len() as f32 - 2.6).then_some(Exit::Glow)
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        if self.near { "PERLE NEHMEN" } else { "" }
    }

    fn wet(&self) -> bool {
        true
    }

    fn gloom(&self) -> (f32, Vec3) {
        (0.85, vec3(0.55, 0.85, 1.0))
    }

    fn abyss(&self) -> f32 {
        1.0
    }

    fn mark(&self) -> Option<Vec3> {
        self.near.then_some(self.pearl + Vec3::Y * 0.5)
    }

    fn shadow(&self) -> Option<f32> {
        None
    }

    fn frames(&self, _: f32) -> Vec<(usize, Mat4)> {
        (0..2).map(|k| (k, Mat4::from_translation(HALL))).collect()
    }

    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        let mut out = vec![(Item::Clam, Mat4::from_translation(self.pearl - Vec3::Y * 0.30))];
        if self.left {
            out.push((Item::Pearl, Mat4::from_scale_rotation_translation(Vec3::splat(1.0 + 0.05 * (time * 2.0).sin()), Quat::IDENTITY, self.pearl)));
        }
        fauna::motes(self.here, self.t, &|p| { let (_, mid, r) = self.core(p - HALL); mid.distance(p - HALL) < r - 0.5 }, &mut out);
        out
    }

    fn wavy(&self, _: f32) -> Vec<Wavy> {
        let mut out = Vec::new();
        self.swim.iter().for_each(|q| q.draw(&mut out));
        octopus(&Pose { pos: self.octo + Vec3::Y * 0.3 * (self.t * 0.6).sin(), yaw: 0.5 * (self.t * 0.2).sin(), size: 1.5, jet: 0.35 + 0.2 * (self.t * 0.7).sin(), way: Vec3::Y, reach: None, rage: 0.5 }, self.t, &mut out);
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Light, f32)> {
        // Tageslicht an beiden Enden
        let n = self.line.len();
        [(self.line[0], self.line[0] - self.line[1]), (self.line[n - 1], self.line[n - 1] - self.line[n - 2])].into_iter().flat_map(|(at, d)| {
            let d = d.normalize();
            let u = d.any_orthonormal_vector() * 2.8;
            let v = d.cross(u);
            (0..8).map(move |k| {
                let p = |a: f32| HALL + at + d * 0.3 + u * a.cos() + v * a.sin();
                let a = k as f32 / 8.0 * TAU;
                ([HALL + at + d * 0.3, p(a), p(a + TAU / 16.0), p(a + TAU / 8.0)], Light::Sky, 1.1)
            })
        }).collect()
    }
}

/// Fels und alles Festgewachsene, das leuchtet.
pub fn parts() -> Vec<Model> {
    let (line, wide) = cave();
    let (mut m, mut lights) = (Model::default(), Model::default());
    const N: i32 = 28;
    let ring = |i: usize, k: i32| {
        let d = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize();
        let u = Vec3::X.cross(d).normalize();
        let v = d.cross(u);
        let a = k as f32 / N as f32 * TAU;
        let h = hash(i as i32, k.rem_euclid(N), 91);
        line[i] + (u * a.cos() + v * a.sin()) * wide[i] * (1.0 + 0.14 * unit(h))
    };
    for i in 0..line.len() - 1 {
        for k in 0..N {
            let c = [ring(i, k), ring(i, k + 1), ring(i + 1, k + 1), ring(i + 1, k)];
            let q = hash(i as i32, k, 93);
            let mid = (line[i] + line[i + 1]) / 2.0;
            let at = (c[0] + c[2]) / 2.0;
            m.plate(c, mid + (at - mid) * 8.0, vec3(0.26, 0.28, 0.40) * (0.7 + 0.5 * unit(q)));
            let n = (mid - at).normalize();
            // Am Boden mehr Bewuchs, überall glimmende Flecken
            let chance = if n.y > 0.4 { 7 } else { 22 };
            if (q >> 5) % chance == 0 {
                fauna::coral(&mut lights, at, n, (q >> 12) as i32 & 255, 0.55 + 0.35 * unit(q >> 9) + wide[i] * 0.05);
            } else if (q >> 5).is_multiple_of(3) {
                let side = n.any_orthonormal_vector();
                for j in 0..3 {
                    let h = hash(i as i32 * 37 + k, j, 95);
                    let p = at + (side * (unit(h) - 0.5) + n.cross(side) * (unit(h >> 8) - 0.5)) * 0.7 + n * 0.02;
                    lights.blob(p, Vec3::splat(0.018 + 0.030 * unit(h >> 16)), 0.0, 0, true, [vec3(0.5, 2.1, 2.4), vec3(0.5, 2.3, 1.1), vec3(1.2, 0.9, 2.6)][(h >> 24) as usize % 3], 0.0, j);
                }
            }
        }
    }
    vec![m, lights]
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    impl Glow {
        /// Richtung des Wegs ein Stück voraus
        fn ahead(&self, p: Vec3) -> Vec3 {
            let (s, ..) = self.core(p - HALL + Vec3::Y * 0.7);
            self.line[(s as usize + 3).min(self.line.len() - 1)] - (p - HALL + Vec3::Y * 0.7)
        }
    }

    /// In den meisten Welten liegt der Eingang frei am Grund eines Sees.
    #[test]
    fn most_worlds_have_a_glowing_cave() {
        let n = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| (0..3).for_each(|t| { let n = &n; sc.spawn(move || {
            for seed in (0..18).skip(t).step_by(3) {
                let w = World::new(seed);
                let d = crate::sub::find(&w).map(|d| d.hatch);
                let Some(m) = find(&w, d) else { println!("Welt {seed}: keine Leuchthöhle"); continue };
                n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!("Welt {seed}: Leuchthöhle {:.0} m vom Start, {:.1} m tief", flat(m.pos).length(), -m.pos.y);
                let q = m.out();
                assert!(m.pos.y < -2.4 && w.height(q.x, q.z) < -1.5, "Welt {seed}");
            }
        }); }));
        assert!(n.into_inner() >= 15);
    }

    /// Hineintauchen, durch alle drei Kammern, die Perle holen und am anderen Ende wieder in den See.
    #[test]
    fn dive_through_the_glowing_cave() {
        let mut g = Game::new(1);
        g.home = false;
        let at = g.things.glow.as_ref().expect("Eingang").front();
        g.player.enter(State::Swim);
        (g.player.pos, g.player.deep) = (at + Vec3::Y * 0.5, true);
        g.stream(usize::MAX);
        g.step(&Pad::default());
        assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Glow)));
        (0..4).for_each(|i| g.step(&Pad { act: i < 2, ..Default::default() }));
        assert!(g.glow.is_some() && g.home);
        for i in 0..120 * 90 {
            let Some(q) = &g.glow else { break };
            // Erst zur Perle, dann weiter
            let me = g.player.pos + Vec3::Y * 0.7;
            let d = if q.left && q.rooms >> 2 & 1 == 1 { q.pearl - me } else { q.ahead(g.player.pos) };
            let act = q.near && i % 2 == 0;
            let f = flat(d).normalize_or_zero();
            let pad = Pad { mv: vec2(f.dot(g.cam.right()), -f.dot(g.cam.forward())) * (flat(d).length() * 2.0).min(1.0), jump_held: d.y > 0.4, dive: d.y < -0.4, act, ..Default::default() };
            g.step(&pad);
            if let Some(q) = &g.glow {
                for p in [g.cam.eye, me].into_iter().chain(q.swim.iter().map(|f| f.pos)) {
                    let (_, mid, r) = q.core(p - HALL);
                    assert!(mid.distance(p - HALL) < r + 0.1, "{p} steckt im Fels");
                }
            }
        }
        assert!(g.glow.is_none(), "kommt nicht hindurch: {}", g.player.pos - HALL);
        assert!(g.sports.pearl && !g.home && g.player.state == State::Swim && g.player.deep);
        assert!(g.player.pos.distance(at) < 4.0);
    }
}
