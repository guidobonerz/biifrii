//! Tiefsee: Ein See hat in der Mitte ein tiefes Becken mit steilen Felswänden.

use crate::fauna::{Home, Pose, Sort, Swimmer, octopus};
use crate::game::{Bit, Bits, DT, Game};
use crate::models::Item;
use crate::park::Tour;
use crate::spine::Wavy;
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Halbmesser des Beckens, Tiefe je Meter Halbmesser und größte Tiefe
const WIDE: (f32, f32) = (9.0, 24.0);
const STEEP: f32 = 2.4;
const DEEPEST: f32 = 34.0;
/// Innerhalb dieses Anteils ist der Grund eben.
const FLOOR: f32 = 0.42;

#[derive(Clone, Copy, Debug)]
pub struct Basin {
    pub mid: Vec2,
    pub r: f32,
    /// Höhe des Grunds
    pub bed: f32,
}

impl Basin {
    /// Gelände im Becken; `None` außerhalb.
    pub fn carve(&self, at: Vec2, h: f32) -> Option<f32> {
        let d = at - self.mid;
        // Der Rand ist etwas ausgebuchtet, bleibt aber innerhalb von `r`
        let a = d.y.atan2(d.x);
        let l = d.length() / (self.r * (0.93 + 0.05 * (a * 3.0 + self.mid.x).sin() + 0.02 * (a * 7.0).sin()));
        (l < 1.0).then(|| h + (self.bed.min(h) - h) * (1.0 - smooth(FLOOR, 1.0, l)))
    }

    /// Abstand zum Rand des Beckens, innen negativ.
    pub fn off(&self, p: Vec2) -> f32 {
        p.distance(self.mid) - self.r
    }
}

/// Sucht die weiteste offene Wasserfläche, am liebsten im See des Motorboots.
pub fn find(w: &World) -> Option<Basin> {
    let q = w.places();
    let (mouth, _) = crate::grotto::mouth(w);
    let boat = flat(q.boat.pos);
    let wet = |p: Vec2| { let k = w.natural(p.x.round() as i32, p.y.round() as i32); k.h < -1.1 && k.rim - k.h < 0.1 && w.may(p, true) };
    // So groß darf das Becken bei `p` höchstens sein, ohne anderem in die Quere zu kommen
    let room = |p: Vec2| {
        let mut r = (boat.distance(p) - 8.0).min(q.tower.place(0.0, 8.0).distance(p) - 18.0).min(flat(mouth).distance(p) - 9.0).min(crate::tarn::middle(&q.falls).distance(p) - crate::tarn::BLEND - 6.0);
        r = r.min(w.beside_sites(p));
        r = w.river.as_ref().map_or(r, |k| r.min(k.off(p) - 9.0));
        r = w.canal.as_ref().map_or(r, |k| r.min(k.off(p) - 9.0));
        r = w.grove.as_ref().map_or(r, |k| r.min(k.off(p) - 9.0));
        [w.surf, w.rodeo, w.booth, w.range].iter().flatten().fold(r, |r, s| r.min(flat(s.pos).distance(p) - 26.0)).min(WIDE.1)
    };
    let search = |mid: Vec2, half: i32, step: f32| {
        let n = 2 * half + 1;
        let at = |k: i32| mid + Vec2::new((k % n - half) as f32, (k / n - half) as f32) * step;
        let (lake, land): (Vec<Vec2>, Vec<Vec2>) = (0..n * n).map(at).partition(|p| wet(*p));
        let mut best: Option<(f32, Vec2)> = None;
        for p in lake {
            let most = best.map_or(WIDE.0, |b| b.0 + 0.5);
            let r = room(p);
            if r < most || (p - mid).abs().max_element() + most > half as f32 * step {
                continue;
            }
            let r = land.iter().map(|q| q.distance(p) - 1.5).fold(r, f32::min);
            if r < most {
                continue;
            }
            // Auch zwischen den Stützstellen muss überall Wasser sein
            let round = |r: f32| (0..(r * 6.3) as i32).all(|k| { let q = p + Vec2::from_angle(k as f32 / r) * r; wet(q) && w.point(q.x.round() as i32, q.y.round() as i32).h < -1.0 });
            let r = (1..=(r as i32)).take_while(|k| round(*k as f32)).count() as f32;
            if r >= most {
                best = Some((r, p));
            }
        }
        best
    };
    let (r, mid) = search(boat, 30, 3.0).or_else(|| search(Vec2::ZERO, 60, 4.0))?;
    Some(Basin { mid, r, bed: -(r * STEEP).min(DEEPEST) })
}

// ---------- Bewohner ----------

/// Was es zu entdecken gibt; die Nummer ist das Bit in `Sports::deep`.
const FINDS: [&str; 6] = ["LATERNENFISCHE ENTDECKT! +15", "EIN ANGLERFISCH MIT LEUCHTKÖDER! +15", "EIN DRACHENFISCH! +15", "LEUCHTQUALLEN! +15", "EIN KRAKE! +15", "EIN RIESENKRAKE! +15"];
const GIANT: f32 = 3.6;
/// So lange ruht der Riese, nachdem er Tinte gespritzt hat.
const SULK: f32 = 14.0;

pub struct Octo {
    pub pos: Vec3,
    pub yaw: f32,
    pub jet: f32,
    pub way: Vec3,
    goal: Vec2,
    t: f32,
    n: i32,
}

pub struct Deep {
    basin: Basin,
    swim: Vec<Swimmer>,
    octos: [Octo; 2],
    /// Riesenkrake: Ort, Blick, Erregung, Ruhe bis zum nächsten Mal
    giant: (Vec3, f32, f32, f32),
    /// Schlote, Röhrenwürmer und Korallen am Grund
    still: Vec<(Item, Mat4)>,
    smoke: Vec<Vec3>,
    t: f32,
    awake: bool,
}

impl Deep {
    pub fn new(w: &World, basin: Basin) -> Self {
        let on = |q: Vec2| vec3(q.x, w.height(q.x, q.y), q.y);
        let seed = w.seed ^ 0xDEE9;
        // Oben noch freies Wasser, unten Platz über dem Grund
        let (low, high) = (basin.bed + 1.8, (basin.bed * 0.42).min(-7.5));
        let home = |from: f32, to: f32| { let (a, b) = (low + (high - low) * from, low + (high - low) * to); Home { mid: vec3(basin.mid.x, (a + b) / 2.0, basin.mid.y), wide: basin.r * 0.46, high: (b - a) / 2.0 } };
        let mut swim = Vec::new();
        for (sort, n, a, b) in [(Sort::Lantern, 11, 0.35, 1.0), (Sort::Angler, 2, 0.05, 0.45), (Sort::Viper, 2, 0.15, 0.7), (Sort::Jelly(0), 3, 0.25, 1.0), (Sort::Jelly(1), 2, 0.25, 0.9), (Sort::Jelly(2), 2, 0.2, 0.9)] {
            (0..n).for_each(|k| swim.push(Swimmer::new(sort, home(a, b), hash(k, swim.len() as i32, seed))));
        }
        let turn = unit(seed) * TAU;
        let lair = basin.mid + Vec2::from_angle(turn) * basin.r * 0.16;
        let mut still = Vec::new();
        let mut smoke = Vec::new();
        for k in 0..16 {
            let h = hash(k, 7, seed);
            let q = basin.mid + Vec2::from_angle(turn + 1.1 + k as f32 * 2.4) * basin.r * (0.28 + 0.22 * unit(h));
            if q.distance(lair) < 2.6 {
                continue;
            }
            let item = match k { 0 | 1 => Item::Vent, 2..=5 => Item::TubeWorm, _ => Item::GlowCoral };
            if item == Item::Vent {
                smoke.push(on(q) + Vec3::Y * 1.7);
            }
            still.push((item, Mat4::from_scale_rotation_translation(Vec3::splat(0.8 + 0.6 * unit(h >> 9)), Quat::from_rotation_y(unit(h >> 5) * TAU), on(q))));
        }
        let octos = [2.4f32, 4.2].map(|a| { let q = basin.mid + Vec2::from_angle(turn + a) * basin.r * 0.34; Octo::new(on(q), a) });
        Deep { basin, swim, octos, giant: (on(lair), turn, 0.0, 0.0), still, smoke, t: 0.0, awake: false }
    }

    /// Erst wer abtaucht, sieht etwas davon.
    fn near(&self, eye: Vec3) -> bool {
        self.basin.off(flat(eye)) < 6.0 && eye.y < -2.5
    }
}

pub fn update(g: &mut Game) {
    let Some(mut d) = g.things.deep.take() else { return };
    d.awake = d.near(g.player.pos);
    if d.awake {
        d.t += DT;
        let sub = matches!(g.player.tour, Some(Tour::Sub(_)));
        let me = g.player.pos + Vec3::Y * if sub { 0.0 } else { 0.8 };
        d.swim.iter_mut().for_each(|q| q.step(Some(me), DT));
        for o in &mut d.octos {
            o.step(&g.world, &d.basin, me, &mut g.bits);
        }
        // Der Riese wird unruhig, tastet nach dem Besucher und hüllt ihn schließlich in Tinte
        let (at, yaw, rage, rest) = &mut d.giant;
        let to = me - *at;
        let l = to.length();
        *rest = (*rest - DT).max(0.0);
        *rage += (if l < 8.0 && *rest <= 0.0 { 1.0 } else { 0.0 } - *rage) * (1.3 * DT);
        let off = (to.x.atan2(to.z) - *yaw + PI).rem_euclid(TAU) - PI;
        *yaw += (off * 0.5).clamp(-0.4, 0.4) * DT * (*rage + 0.1);
        if l < 4.4 && *rage > 0.75 {
            *rest = SULK;
            for i in 0..70 {
                let h = hash(i, g.tick, 71);
                let v = vec3(unit(h) - 0.5, 0.2 + 0.6 * unit(h >> 8), unit(h >> 16) - 0.5) * 3.0 + to / l * 1.6;
                g.bits.push(Bit { pos: *at + Vec3::Y * 1.3 + v * 0.3, vel: v, life: 2.6 + 1.6 * unit(h >> 20), kind: Bits::Ink });
            }
            let push = (to / l + Vec3::Y * 0.6) * 4.0;
            if sub { crate::sub::shove(&mut g.player, push) } else { g.player.vel += push }
            g.sports.noises.extend([Noise::Splat, Noise::Plosh]);
            g.sports.message = Some(("PFFFT! DER RIESENKRAKE SPRITZT TINTE!".to_string(), 2.8));
        }
        if g.tick % 11 == 0 {
            for at in &d.smoke {
                let h = hash(g.tick, at.x as i32, 72);
                g.bits.push(Bit { pos: *at + vec3(unit(h) - 0.5, 0.0, unit(h >> 8) - 0.5) * 0.15, vel: Vec3::Y * 1.5, life: 2.4, kind: Bits::Ink });
            }
        }
        // Entdeckungen zählen nur aus der Nähe
        let close = |p: Vec3, l: f32| p.distance(me) < l;
        let seen = |s: fn(Sort) -> bool, l: f32| d.swim.iter().any(|q| s(q.sort) && close(q.pos, l));
        let all = [seen(|s| s == Sort::Lantern, 5.0), seen(|s| s == Sort::Angler, 5.5), seen(|s| s == Sort::Viper, 5.5), seen(|s| matches!(s, Sort::Jelly(_)), 5.0), d.octos.iter().any(|o| close(o.pos, 5.0)), close(d.giant.0, 7.5)];
        if g.sports.message.is_none() && let Some(k) = (0..FINDS.len()).find(|k| all[*k] && g.sports.deep >> k & 1 == 0) {
            g.sports.deep |= 1 << k;
            let full = g.sports.deep + 1 == 1 << FINDS.len();
            g.sports.points += 15 + 100 * full as u32;
            g.sports.message = Some((if full { "ALLE TIEFSEETIERE ENTDECKT! +115" } else { FINDS[k] }.to_string(), 3.0));
            g.sports.noises.push(Noise::Found);
        }
        if g.player.deep && !sub && g.player.pos.y < -11.0 {
            glimmer(g.tick, &g.player, &mut g.bits);
        }
    }
    g.things.deep = Some(d);
}

/// Meeresleuchten: Wer sich bewegt, lässt das Wasser um Hände und Füße aufglimmen.
pub fn glimmer(tick: i32, p: &crate::player::Player, bits: &mut Vec<Bit>) {
    if p.vel.length() > 0.8 && tick % 3 == 0 {
        let h = hash(tick, 9, 73);
        let off = vec3(unit(h) - 0.5, unit(h >> 8) - 0.3, unit(h >> 16) - 0.5) * vec3(1.3, 0.8, 1.3);
        bits.push(Bit { pos: p.pos + Vec3::Y * 0.8 + off, vel: p.vel * 0.15 + off * 0.2, life: 1.0 + 0.8 * unit(h >> 20), kind: Bits::Glim });
    }
}

impl Octo {
    pub fn new(pos: Vec3, yaw: f32) -> Self {
        Octo { pos, yaw, jet: 0.0, way: Vec3::Y, goal: flat(pos), t: 2.0 + yaw, n: yaw as i32 }
    }

    pub fn step(&mut self, w: &World, b: &Basin, me: Vec3, bits: &mut Vec<Bit>) {
        self.t -= DT;
        let scared = self.pos.distance(me) < 3.0 && self.jet < 0.2;
        if scared || self.t < 0.0 {
            self.n += 1;
            let h = hash(self.n, 5, b.mid.x.to_bits());
            let side = if scared { flat(self.pos - me).normalize_or(Vec2::X).rotate(Vec2::from_angle(unit(h) - 0.5)) } else { Vec2::from_angle(unit(h) * TAU) };
            let to = flat(self.pos) + side * if scared { 7.0 } else { 2.5 } - b.mid;
            self.goal = b.mid + to.clamp_length_max(b.r * 0.42);
            self.t = if scared { 5.0 } else { 4.0 + 5.0 * unit(h >> 9) };
            if scared {
                self.jet = 1.0;
                for i in 0..22 {
                    let h = hash(i, self.n, 74);
                    let v = vec3(unit(h) - 0.5, unit(h >> 8) - 0.2, unit(h >> 16) - 0.5) * 1.3;
                    bits.push(Bit { pos: self.pos + Vec3::Y * 0.25, vel: v, life: 1.6 + unit(h >> 20), kind: Bits::Ink });
                }
            }
        }
        let to = self.goal - flat(self.pos);
        let l = to.length();
        // Auf der Flucht im Bogen durchs Wasser, sonst kriecht er auf den Armen
        let fast = self.jet > 0.05;
        if fast && l < 1.2 {
            self.jet = (self.jet - 1.6 * DT).max(0.0);
        }
        let v = if fast { 0.6 + 2.6 * self.jet } else { 0.28 } * (l * 2.0).min(1.0);
        let q = flat(self.pos) + to.normalize_or_zero() * v * DT;
        let ground = w.height(q.x, q.y);
        let want = ground + if fast { 1.3 * smooth(0.3, 2.5, l) } else { 0.0 };
        let was = self.pos;
        self.pos = vec3(q.x, (self.pos.y + (want - self.pos.y) * (2.5 * DT)).max(ground), q.y);
        if fast {
            self.way = (self.pos - was).normalize_or(Vec3::Y);
        }
        if l > 0.3 && !fast {
            let off = (to.x.atan2(to.y) - self.yaw + PI).rem_euclid(TAU) - PI;
            self.yaw += off.clamp(-0.8, 0.8) * DT;
        }
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(d) = g.things.deep.as_ref().filter(|d| d.awake) else { return };
    out.extend(d.still.iter().copied());
    let b = d.basin;
    crate::fauna::motes(g.cam.eye, d.t, &|p| p.y < -10.0 && p.y > b.bed && b.off(flat(p)) < -2.0, out);
}

pub fn waves(g: &Game, out: &mut Vec<Wavy>) {
    let Some(d) = g.things.deep.as_ref().filter(|d| d.awake) else { return };
    d.swim.iter().for_each(|q| q.draw(out));
    for (k, o) in d.octos.iter().enumerate() {
        octopus(&Pose { pos: o.pos, yaw: o.yaw, size: 0.9 + 0.3 * k as f32, jet: o.jet, way: o.way, reach: None, rage: 0.0 }, d.t + k as f32 * 4.0, out);
    }
    let (pos, yaw, rage, _) = d.giant;
    octopus(&Pose { pos, yaw, size: GIANT, jet: 0.0, way: Vec3::Y, reach: Some((g.player.pos + Vec3::Y * 0.5, rage * 0.95)), rage }, d.t * 0.7, out);
}

/// Für Prüfbilder: Ort des Riesenkraken.
pub fn lair(g: &Game) -> Option<Vec3> {
    g.things.deep.as_ref().map(|d| d.giant.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WATER;

    /// Fast jede Welt hat ein tiefes Becken, rundum von Wasser umgeben und mit ebenem Grund.
    #[test]
    fn lakes_get_really_deep() {
        let n = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| (0..3).for_each(|t| { let n = &n; sc.spawn(move || {
            for seed in (0..24).skip(t).step_by(3) {
                let w = World::new(seed);
                let Some(b) = w.deep else { println!("Welt {seed}: kein Becken"); continue };
                n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!("Welt {seed}: Becken {:.0} m vom Start, {:.0} m weit, {:.0} m tief", b.mid.length(), 2.0 * b.r, -b.bed);
                assert!(w.height(b.mid.x, b.mid.y) < -15.0);
                for k in 0..90 {
                    let d = Vec2::from_angle(k as f32 * 0.0698);
                    let h = |l: f32| { let q = b.mid + d * b.r * l; w.height(q.x, q.y) };
                    assert!(h(1.0) < WATER - 0.7, "Welt {seed}: Ufer am Becken bei {k}");
                    assert!((h(0.30) - b.bed).abs() < 0.3, "Welt {seed}: Grund uneben");
                }
            }
        }); }));
        let n = n.into_inner();
        assert!(n >= 19, "nur {n} von 24 Welten");
    }

    /// Alles bleibt im Becken über dem Grund, und wer sich umsieht, entdeckt jede Art.
    #[test]
    fn the_deep_is_alive() {
        use crate::game::Pad;
        for seed in [0, 3, 5] {
            let mut g = Game::new(seed);
            g.home = false;
            let b = g.world.deep.expect("Becken");
            g.player.enter(crate::player::State::Swim);
            (g.player.pos, g.player.deep) = (vec3(b.mid.x, b.bed * 0.6, b.mid.y), true);
            g.stream(usize::MAX);
            for i in 0..120 * 60 {
                // Nacheinander zu jedem Bewohner
                let d = g.things.deep.as_ref().unwrap();
                let stops: Vec<Vec3> = d.swim.iter().step_by(2).map(|q| q.pos).chain(d.octos.iter().map(|o| o.pos)).chain([d.giant.0]).collect();
                let to = stops[i / 400 % stops.len()] + vec3(0.0, 1.0, 2.4);
                (g.player.pos, g.player.vel) = (to, Vec3::ZERO);
                g.step(&Pad::default());
                let d = g.things.deep.as_ref().unwrap();
                for q in d.swim.iter().map(|q| q.pos).chain(d.octos.iter().map(|o| o.pos)) {
                    let h = g.world.height(q.x, q.z);
                    assert!(q.is_finite() && q.y > h - 0.1 && q.y < -5.0, "Welt {seed}: {q} über {h}");
                }
            }
            assert_eq!(g.sports.deep + 1, 1 << FINDS.len(), "Welt {seed}: {:b}", g.sports.deep);
            assert!(g.bits.len() < 1500 && crate::fun::waves(&g).len() > 40);
        }
    }

    /// Das U-Boot erreicht den Grund und kommt wieder hinauf; die Felswand hält es auf.
    #[test]
    fn the_sub_reaches_the_bottom() {
        use crate::game::Pad;
        for seed in [0, 4, 7] {
            let mut g = Game::new(seed);
            g.home = false;
            let b = g.world.deep.expect("Becken");
            crate::sub::launch(&mut g.player, vec3(b.mid.x, -1.5, b.mid.y), 0.3);
            g.stream(usize::MAX);
            let at = |g: &Game| { let Some(Tour::Sub(q)) = g.player.tour else { panic!("nicht im Boot") }; q.pos };
            (0..120 * 20).for_each(|_| g.step(&Pad { dive: true, ..Default::default() }));
            assert!(at(&g).y < b.bed + 2.0, "Welt {seed}: {} statt {}", at(&g).y, b.bed);
            for i in 0..120 * 14 {
                let was = at(&g);
                g.step(&Pad { mv: Vec2::from_angle((i / 560) as f32 * 2.0), ..Default::default() });
                assert!(at(&g).y - was.y < 0.2, "Welt {seed}: springt die Wand hinauf");
            }
            assert!(at(&g).y < -8.0, "Welt {seed}: klettert von selbst heraus, {}", at(&g));
            (0..120 * 25).for_each(|_| g.step(&Pad { jump_held: true, ..Default::default() }));
            assert!(at(&g).y > -1.5, "Welt {seed}: bleibt unten, {}", at(&g));
        }
    }
}
