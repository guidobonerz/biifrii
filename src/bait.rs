//! Fischfutter und Kescher: Futter aufs Wasser streuen, warten, bis Fische kommen, einen herauskeschern.

use crate::fishing::Sort;
use crate::fishing::Shoal;
use crate::fun::Fun;
use crate::game::{DT, Game};
use crate::inventory::Tool;
use crate::models::{Item, Model};
use crate::player::{Gesture, Player};
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

/// So viele Hände voll sind in einer Dose, so lange schwimmt das Futter.
pub const TIN: u32 = 3;
pub const LASTS: f32 = 26.0;
/// Streuen und Keschern: Dauer und der Moment, in dem es geschieht.
const STREW: (f32, f32) = (0.9, 0.42);
const SCOOP: (f32, f32) = (1.3, 0.42);
/// So weit reicht der Kescher, so weit darf der Fisch bis zum Zuschlagen wegschwimmen.
const REACH: f32 = 2.4;
const SLIP: f32 = 0.7;
/// So tief muss es für Fische am Futter sein, und so weit lockt es sie an.
pub const SHALLOW: f32 = 0.6;
pub const SMELL: f32 = 16.0;

pub struct Bait {
    pub pos: Vec3,
    pub t: f32,
}

/// Seewasser, mindestens `deep` tief.
fn lake(w: &World, q: Vec2, deep: f32) -> bool {
    let (h, rim, _) = w.sample(q.x, q.y);
    w.water(q.x, q.y) - h > deep && rim - h < 1.0 && w.surf.is_none_or(|s| flat(s.pos).distance(q) > crate::surf::EVEN + 1.0)
}

/// Wohin das Futter fällt: gleich vor die Füße, aber dorthin, wo Fische hinkommen.
fn target(p: &Player, things: &Things, w: &World) -> Option<Vec3> {
    let q = [1.6, 2.2, 3.0, 4.0, 5.0, 6.0, 7.5].into_iter().map(|l| flat(p.pos) + p.face * l).find(|q| lake(w, *q, 0.95))?;
    let y = w.water(q.x, q.y);
    let roomy = (0..24).any(|k| lake(w, q + Vec2::from_angle(k as f32 * TAU / 8.0) * (3.0 + (k / 8) as f32 * 2.0), 1.3));
    (roomy && p.pos.y < y + 2.5 && things.frozen(vec3(q.x, y, q.y)).is_none()).then_some(vec3(q.x, y, q.y))
}

/// Der nächste Fisch vor dem Kescher.
fn prey(p: &Player, shoal: &Shoal) -> Option<u32> {
    let ok = |at: Vec3| { let d = flat(at - p.pos); d.length() < REACH && d.normalize_or(p.face).dot(p.face) > 0.25 && (at.y - p.pos.y).abs() < 1.7 };
    shoal.fish.iter().filter(|f| !f.hooked && f.t > 0.8 && ok(f.pos)).min_by(|a, b| a.pos.distance(p.pos).total_cmp(&b.pos.distance(p.pos))).map(|f| f.id)
}

pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    if s.net && let Some(id) = prey(p, &things.shoal) {
        out.insert(0, Offer::Fun(Fun::Scoop(id)));
    }
    let fed = things.baits.iter().any(|b| b.pos.distance(p.pos) < 9.0);
    if s.feed > 0 && (!fed || s.tool == Tool::Feed) && let Some(at) = target(p, things, w) {
        out.push(Offer::Fun(Fun::Strew(at)));
    }
}

pub fn gesture(fun: Fun, t: f32, full: bool) -> Gesture {
    match fun {
        Fun::Scoop(_) => Gesture::Scoop(t / SCOOP.0, full && t > SCOOP.1),
        _ => Gesture::Strew(t / STREW.0),
    }
}

impl Sports {
    pub fn feeding(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let next = t + DT;
        let past = |at: f32| t < at && next >= at;
        match fun {
            Fun::Strew(at) => {
                p.face = flat(at - p.pos).normalize_or(p.face);
                if past(STREW.1) {
                    self.feed -= 1;
                    things.baits.push(Bait { pos: at, t: 0.0 });
                    self.plop = Some(at);
                    self.noises.push(Noise::Rustle);
                    self.message = Some((if self.net { "FUTTER GESTREUT! GLEICH KOMMEN DIE FISCHE." } else { "FUTTER GESTREUT! MIT EINEM KESCHER FÄNGST DU SIE." }.to_string(), 2.8));
                    if self.tool == Tool::Feed && self.net {
                        self.tool = Tool::Net;
                    }
                }
                (next < STREW.0).then_some(fun)
            }
            Fun::Scoop(id) => {
                let at = things.shoal.get(id).map(|f| f.pos);
                if t == 0.0 {
                    (self.netted, self.dip) = (false, at);
                }
                if let Some(d) = self.dip {
                    p.face = flat(d - p.pos).normalize_or(p.face);
                }
                if past(SCOOP.1) {
                    self.plop = self.dip.map(|d| vec3(d.x, WATER, d.z));
                    self.noises.push(Noise::Plosh);
                    self.netted = at.zip(self.dip).is_some_and(|(a, d)| a.distance(d) < SLIP);
                    if self.netted {
                        let sort = things.shoal.fish.iter().find(|f| f.id == id).map(|f| f.sort);
                        things.shoal.fish.retain(|f| f.id != id);
                        self.fish += 1;
                        self.scooped += 1;
                        self.points += 10;
                        self.noises.push(Noise::Found);
                        self.message = Some((match sort { Some(Sort::Clown) => "EIN CLOWNFISCH IM KESCHER! +10", Some(Sort::Tang) => "EIN DOKTORFISCH IM KESCHER! +10", Some(Sort::Carp) => "EIN KARPFEN IM KESCHER! +10", Some(Sort::Rudd) => "EINE ROTFEDER IM KESCHER! +10", Some(Sort::Trout) => "EINE FORELLE IM KESCHER! +10", _ => "EIN BARSCH IM KESCHER! +10" }.to_string(), 2.4));
                    } else {
                        self.message = Some(("ENTWISCHT! GLEICH NOCH MAL.".to_string(), 1.8));
                    }
                }
                (next < SCOOP.0).then_some(fun)
            }
            _ => None,
        }
    }
}

pub fn update(g: &mut Game) {
    for b in &mut g.things.baits {
        b.t += DT;
        b.pos.y = g.world.water(b.pos.x, b.pos.z);
    }
    g.things.baits.retain(|b| b.t < LASTS);
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for b in &g.things.baits {
        // Die Flocken treiben auseinander und werden immer weniger
        let n = (22.0 * (1.0 - b.t / LASTS)).ceil() as i32;
        let wide = 0.25 + 0.75 * (b.t / 4.0).min(1.0);
        for k in 0..n {
            let h = hash(k, (b.pos.x * 10.0) as i32, 41);
            let q = Vec2::from_angle(unit(h) * TAU + 0.05 * b.t) * wide * unit(h >> 7).sqrt();
            let y = 0.012 + 0.012 * (g.time * 2.0 + k as f32).sin();
            out.push((Item::Flake, Mat4::from_rotation_translation(Quat::from_rotation_y(k as f32), b.pos + vec3(q.x, y, q.y))));
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let wood = vec3(0.72, 0.52, 0.30);
    match i {
        Item::Flake => m.blob(Vec3::ZERO, vec3(0.032, 0.012, 0.026), 0.1, 1, false, vec3(0.90, 0.55, 0.22), 0.1, 2),
        Item::FeedTin => {
            // Dose mit einem Fisch auf dem Etikett
            let (tin, label) = (vec3(0.80, 0.82, 0.86), vec3(0.16, 0.52, 0.76));
            m.rod(vec3(0.0, -0.085, 0.0), vec3(0.0, 0.085, 0.0), 0.062, 0.062, 14, tin, 0.0);
            m.rod(vec3(0.0, -0.062, 0.0), vec3(0.0, 0.055, 0.0), 0.065, 0.065, 14, label, 0.0);
            m.rod(vec3(0.0, 0.085, 0.0), vec3(0.0, 0.090, 0.0), 0.056, 0.050, 14, vec3(0.90, 0.55, 0.22), 0.3);
            m.blob(vec3(0.0, 0.0, 0.060), vec3(0.036, 0.022, 0.012), 0.0, 1, false, vec3(0.98, 0.72, 0.22), 0.0, 1);
            m.block(vec3(-0.042, 0.0, 0.062), vec3(0.012, 0.0, 0.0), vec3(0.0, 0.018, 0.0), vec3(0.0, 0.0, 0.006), vec3(0.98, 0.72, 0.22));
        }
        _ => {
            // Langer Stiel, Ring und Netzbeutel nach -Z
            m.rod(vec3(0.0, -0.45, 0.0), vec3(0.0, 1.20, 0.0), 0.022, 0.018, 7, wood, 0.2);
            let r = 0.23;
            let rim = |k: i32| { let a = Vec2::from_angle(k as f32 / 12.0 * TAU) * r; vec3(a.x, 1.20 + r + a.y, 0.0) };
            let low = |k: i32, u: f32| { let a = Vec2::from_angle(k as f32 / 12.0 * TAU) * r * (1.0 - u * u * 0.75); vec3(a.x, 1.20 + r + a.y, -0.34 * u) };
            for k in 0..12 {
                m.rod(rim(k), rim(k + 1), 0.014, 0.014, 5, vec3(0.62, 0.66, 0.72), 0.0);
                for s in 0..3 {
                    let (a, b) = (s as f32 / 3.0, (s + 1) as f32 / 3.0);
                    m.rod(low(k, a), low(k, b), 0.005, 0.005, 3, vec3(0.90, 0.95, 0.92), 0.0);
                    m.rod(low(k, b), low(k + 1, b), 0.005, 0.005, 3, vec3(0.90, 0.95, 0.92), 0.0);
                }
            }
            if i == Item::NetFull {
                let at = Mat4::from_scale_rotation_translation(Vec3::splat(0.85), Quat::from_rotation_y(1.45) * Quat::from_rotation_x(0.3), vec3(0.0, 1.20 + r, -0.20));
                m.append(&crate::models::item(Item::Perch), at);
            }
        }
    }
    m
}

/// Seichtes Ufer mit tiefem Wasser davor, für Tests und Prüfbilder: Stand und Blick.
pub fn bank(g: &Game) -> Option<(Vec2, Vec2)> {
    let mut p = Player::new(&g.world);
    (4..90).flat_map(|l| (0..72).map(move |k| Vec2::from_angle(k as f32 * TAU / 72.0) * 2.0 * l as f32)).find_map(|q| {
        let h = g.world.height(q.x, q.y);
        if !(-0.5..0.3).contains(&(h - WATER)) || g.world.normal(q.x, q.y).y < 0.8 {
            return None;
        }
        p.pos = vec3(q.x, h, q.y);
        (0..16).map(|k| Vec2::from_angle(k as f32 * TAU / 16.0)).find(|d| {
            p.face = *d;
            target(&p, &g.things, &g.world).is_some_and(|t| flat(t).distance(q) < 2.3)
        }).map(|d| (q, d))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{Input, State};

    fn run(g: &mut Game, n: i32, act: bool) {
        (0..n).for_each(|_| g.step_world(&Input { act, ..Default::default() }));
    }

    /// Futter lockt Fische bis ans Ufer, der Kescher holt sie heraus.
    #[test]
    fn feed_lures_fish_into_the_net() {
        let mut lakes = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let Some((q, d)) = bank(&g) else { continue };
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.player.face = d;
            (0..4).for_each(|_| g.stream(usize::MAX));
            g.things.wild = Default::default();
            (g.sports.feed, g.sports.net, g.sports.tool) = (TIN, true, Tool::Feed);
            run(&mut g, 3, false);
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Strew(_)))), "Welt {seed}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            run(&mut g, 2, true);
            run(&mut g, 120, false);
            assert!(g.things.baits.len() == 1 && g.sports.feed == TIN - 1 && g.sports.tool == Tool::Net, "Welt {seed}");
            let mut waited = 0;
            while g.sports.scooped == 0 && waited < 120 * 24 {
                let ready = matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Scoop(_))));
                run(&mut g, 1, ready);
                waited += 1;
                for f in &g.things.shoal.fish {
                    let h = g.world.height(f.pos.x, f.pos.z);
                    assert!(f.pos.y < WATER && f.pos.y >= h, "Welt {seed}: Fisch an Land");
                }
            }
            println!("Welt {seed}: Fisch nach {:.1} s, {} da", waited as f32 * DT, g.things.shoal.fish.len());
            assert!(g.sports.scooped == 1 && g.sports.fish == 1 && g.player.state == State::Ground, "Welt {seed}: nichts gefangen, {} Fische", g.things.shoal.fish.len());
            lakes += 1;
        }
        assert!(lakes >= 5, "{lakes}");
    }

    /// Futter und Kescher stecken in Kisten und Büschen.
    #[test]
    fn feed_and_net_are_found() {
        for seed in 0..8 {
            let mut s = Sports::default();
            let n = (0..200).find(|k| { s.crate_loot(hash(*k, seed, 3), Vec3::ZERO); s.net && s.feed > 0 });
            assert!(n.is_some_and(|n| n < 40), "{n:?}");
        }
    }
}
