//! Stöpsel am Seegrund: Wer ihn zieht, lässt den See langsam leerlaufen.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::player::{Player, State};
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{CHUNK, WATER, World};
use macroquad::math::{IVec2, Mat4, Quat, Vec2, Vec3, ivec2, vec2, vec3};
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

/// Höchstens so viele Seen haben einen Stöpsel.
const MANY: usize = 3;
/// So schnell sinkt der Spiegel (m/s), in solchen Stufen wird er neu gezeichnet.
const RATE: f32 = 0.06;
const STAGE: f32 = 0.02;
/// Kantenlänge der Felder, aus denen ein See besteht
const CELL: f32 = 2.0;
/// So lange dauert das Ziehen.
pub const PULL: f32 = 1.6;

pub struct Plug {
    pub pos: Vec3,
    pub out: bool,
    /// So weit ist der Spiegel schon gesunken, und so weit sinkt er.
    pub sunk: f32,
    pub full: f32,
    cells: HashSet<IVec2>,
    lo: IVec2,
    hi: IVec2,
}

fn cell(x: f32, z: f32) -> IVec2 {
    vec2(x / CELL, z / CELL).round().as_ivec2()
}

impl Plug {
    /// Gehört (x, z) zu diesem See samt Ufer?
    pub fn covers(&self, x: f32, z: f32) -> bool {
        let c = cell(x, z);
        c.cmpge(self.lo).all() && c.cmple(self.hi).all() && self.cells.contains(&c)
    }

    pub fn dry(&self) -> bool {
        self.sunk >= self.full
    }
}

/// Wasserstand bei (x, z).
pub fn level(plugs: &[Plug], x: f32, z: f32) -> f32 {
    plugs.iter().find(|q| q.sunk > 0.0 && q.covers(x, z)).map_or(WATER, |q| WATER - q.sunk)
}

/// Wie weit der See in diesem Landschaftsstück schon abgelaufen ist, in Stufen; 0 = unberührt.
pub fn stage(plugs: &[Plug], key: (i32, i32)) -> u32 {
    let lo = vec2((key.0 * CHUNK) as f32, (key.1 * CHUNK) as f32);
    plugs.iter().filter(|q| q.sunk > 0.0 && q.hi.as_vec2().x * CELL >= lo.x && q.hi.as_vec2().y * CELL >= lo.y && q.lo.as_vec2().x * CELL <= lo.x + CHUNK as f32 && q.lo.as_vec2().y * CELL <= lo.y + CHUNK as f32)
        .map(|q| (q.sunk / STAGE).ceil() as u32).sum()
}

/// Kleinere, abgeschlossene Seen ohne Boot, Sprungturm und Fluss; der Stöpsel sitzt an der tiefsten Stelle.
pub fn find(w: &World) -> Vec<Plug> {
    let under = |p: crate::world::Point| p.h < WATER && p.rim - p.h < 1.0;
    let wet = |q: Vec2| under(w.point(q.x as i32, q.y as i32));
    // Zum Suchen genügt die reine Geländeformel, sie ist viel schneller
    let maybe = |q: Vec2| under(w.natural(q.x as i32, q.y as i32));
    let near = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)].map(IVec2::from);
    // Zusammenhängende Wasserfelder der Kantenlänge `size`, höchstens `most`
    let flood = |first: IVec2, size: f32, most: usize, wet: &dyn Fn(Vec2) -> bool, memo: &mut HashMap<IVec2, bool>| {
        let (mut seen, mut todo) = (HashSet::from([first]), vec![first]);
        while let Some(c) = todo.pop().filter(|_| seen.len() < most) {
            for d in near {
                if !seen.contains(&(c + d)) && *memo.entry(c + d).or_insert_with(|| wet((c + d).as_vec2() * size)) {
                    seen.insert(c + d);
                    todo.push(c + d);
                }
            }
        }
        seen
    };
    let q = w.places();
    let mut known: HashSet<IVec2> = HashSet::new();
    // Jedes Feld nur einmal berechnen
    let mut coarse = HashMap::new();
    let mut out: Vec<Plug> = Vec::new();
    for r in (30..210).step_by(9) {
        let n = (r as f32 * TAU / 9.0) as i32;
        for k in 0..n {
            let p = Vec2::from_angle(k as f32 / n as f32 * TAU) * r as f32;
            let first = (p / 4.0).round().as_ivec2();
            if known.contains(&first) || w.natural(first.x * 4, first.y * 4).h > -1.2 {
                continue;
            }
            let rough = flood(first, 4.0, 320, &maybe, &mut coarse);
            let whole = rough.len() < 320;
            known.extend(&rough);
            let special = |c: &IVec2| {
                let p = c.as_vec2() * 4.0;
                [q.boat, q.tower].iter().any(|s| flat(s.pos).distance(p) < 24.0) || w.river.as_ref().is_some_and(|r| r.off(p) < 12.0) || w.canal.as_ref().is_some_and(|c| c.off(p) < 7.0) || w.deep.is_some_and(|d| d.off(p) < 5.0) || w.grove.as_ref().is_some_and(|g| g.off(p) < 10.0) || w.village.as_ref().is_some_and(|v| v.off(p) < 6.0)
            };
            if !whole || rough.len() < 9 || !w.may(p, false) || rough.iter().any(special) {
                continue;
            }
            let mut memo = HashMap::new();
            let fine = flood(first * 2, CELL, 1600, &wet, &mut memo);
            // Ein Streifen Ufer gehört dazu, aber kein Nachbarsee
            let wide: HashSet<IVec2> = fine.iter().flat_map(|c| (-2..=2).flat_map(move |i| (-2..=2).map(move |j| *c + ivec2(i, j)))).collect();
            if fine.len() >= 1600 || wide.iter().any(|c| !fine.contains(c) && memo.get(c).copied().unwrap_or_else(|| wet(c.as_vec2() * CELL))) {
                continue;
            }
            let h = |p: Vec2| w.height(p.x, p.y);
            let level = |p: Vec2| (0..6).all(|k| (h(p + Vec2::from_angle(k as f32 * TAU / 6.0) * 0.9) - h(p)).abs() < 0.35);
            // Die tiefsten Felder zuerst, das erste ebene gewinnt
            let mut depths: Vec<(f32, IVec2)> = fine.iter().map(|c| (w.point(c.x * CELL as i32, c.y * CELL as i32).h, *c)).collect();
            depths.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1.x, a.1.y).cmp(&(b.1.x, b.1.y))));
            let low = depths[0].0;
            let Some(deep) = depths.iter().take_while(|q| q.0 < -2.0).map(|q| q.1.as_vec2() * CELL).find(|p| level(*p)) else { continue };
            let (lo, hi) = wide.iter().fold((IVec2::MAX, IVec2::MIN), |(l, h), c| (l.min(*c), h.max(*c)));
            out.push(Plug { pos: vec3(deep.x, h(deep), deep.y), out: false, sunk: 0.0, full: 0.3 - low, cells: wide, lo, hi });
            if out.len() == MANY {
                return out;
            }
        }
    }
    out
}

pub fn offers(p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    let close = |q: &Plug| !q.out && flat(q.pos - p.pos).length() < 1.5 && p.pos.y - q.pos.y < 1.5;
    if let Some(i) = w.plugs.iter().position(close).filter(|_| things.frozen(p.pos).is_none()) {
        out.insert(0, Offer::Fun(Fun::Pull(i)));
    }
}

/// Wer darüber schwimmt, sieht ihn unten blinken.
pub fn hint(g: &Game) -> Option<&'static str> {
    let p = &g.player;
    (p.state == State::Swim && !p.deep && matches!(g.sports.act, Act::None) && g.world.plugs.iter().any(|q| !q.out && flat(q.pos - p.pos).length() < 6.0)).then_some("DA UNTEN STECKT EIN STÖPSEL! TAUCH HINUNTER.")
}

impl Sports {
    /// Ein Schritt beim Ziehen; der Ruck am Ende löst ihn.
    pub fn unplug(&mut self, i: usize, t: f32, p: &mut Player) -> Option<Fun> {
        p.vel *= 0.9;
        if t < PULL {
            return Some(Fun::Pull(i));
        }
        self.pulled = Some(i);
        None
    }
}

/// Seen laufen ab.
pub fn update(g: &mut Game) {
    if let Some(i) = g.sports.pulled.take() {
        let at = g.world.plugs[i].pos;
        g.world.plugs[i].out = true;
        g.sports.points += 25;
        g.sports.noises.extend([Noise::Pop, Noise::Splash]);
        g.sports.message = Some(("PLOPP! DER SEE LÄUFT LANGSAM LEER. +25".to_string(), 3.4));
        g.burst(24, at + Vec3::Y * 0.3, 1.6, 2.4, Bits::Bubble);
    }
    let (me, beat) = (g.player.pos, (g.time / DT).round() as i32);
    for i in 0..g.world.plugs.len() {
        let q = &mut g.world.plugs[i];
        let (at, near) = (q.pos, flat(q.pos - me).length() < 45.0);
        if !q.out {
            // Ab und zu steigen Blasen auf
            if near && beat % 150 < 24 && beat % 8 == 0 {
                g.burst(1, at + Vec3::Y * 0.3, 0.3, 0.8, Bits::Bubble);
            }
            continue;
        }
        if q.dry() {
            continue;
        }
        q.sunk = (q.sunk + RATE * DT).min(q.full);
        let (level, dry) = (WATER - q.sunk, q.dry());
        if beat % 24 == 0 || dry {
            g.world.wither();
        }
        if near && !dry && beat % 200 == 0 && level > at.y {
            g.sports.noises.push(Noise::Plosh);
        }
        if near && beat % 5 == 0 && level > at.y {
            let a = Vec2::from_angle(g.time * 5.0) * 0.8;
            g.burst(1, vec3(at.x + a.x, level, at.z + a.y), 0.3, 0.7, Bits::Drop);
        }
        if dry {
            g.sports.points += 25;
            g.sports.drained += 1;
            if near {
                g.sports.noises.push(Noise::Found);
                g.sports.message = Some(("DER SEE IST LEER! DU KANNST AUF DEM GRUND LAUFEN. +25".to_string(), 3.6));
            }
        }
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for q in g.world.plugs.iter().filter(|q| q.pos.distance(g.player.pos) < 90.0) {
        out.push((Item::Drain, Mat4::from_translation(q.pos)));
        let busy = matches!(g.sports.act, Act::Fun { fun: Fun::Pull(i), .. } if g.world.plugs[i].pos == q.pos);
        if !q.out {
            let wag = if busy { 0.16 * (g.time * 19.0).sin() } else { 0.0 };
            out.push((Item::Plug, Mat4::from_rotation_translation(Quat::from_rotation_z(wag), q.pos + Vec3::Y * if busy { 0.06 } else { 0.0 })));
        } else {
            let at = vec2(q.pos.x + 1.15, q.pos.z + 0.4);
            out.push((Item::Plug, Mat4::from_rotation_translation(Quat::from_rotation_z(-1.25), vec3(at.x, g.world.height(at.x, at.y) + 0.34, at.y))));
            let deep = WATER - q.sunk - q.pos.y;
            if deep > 0.05 {
                // Der Strudel wird zum Schluss kleiner
                let size = (0.35 + 0.5 * deep).min(1.25);
                out.push((Item::Swirl, Mat4::from_scale_rotation_translation(vec3(size, 1.0, size), Quat::from_rotation_y(g.time * 5.0), vec3(q.pos.x, WATER - q.sunk + 0.03, q.pos.z))));
            }
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let at = |a: f32, r: f32, y: f32| { let d = Vec2::from_angle(a * TAU) * r; vec3(d.x, y, d.y) };
    match i {
        Item::Plug => {
            // Roter Gummistöpsel mit Ring und Kette
            let (red, steel) = (vec3(0.86, 0.12, 0.10), vec3(0.72, 0.74, 0.78));
            m.rod(Vec3::Y * -0.18, Vec3::Y * 0.10, 0.34, 0.42, 16, red * 0.8, 0.0);
            m.rod(Vec3::Y * 0.10, Vec3::Y * 0.17, 0.50, 0.48, 16, red, 0.0);
            m.disc(Vec3::Y * 0.17, Vec3::Y, 0.48, 16, red, 0.0);
            m.blob(Vec3::Y * 0.19, vec3(0.13, 0.07, 0.13), 0.0, 1, false, red * 0.75, 0.0, 1);
            for k in 0..10 {
                let p = |k: i32| { let d = Vec2::from_angle(k as f32 / 10.0 * TAU) * 0.15; vec3(d.x, 0.38 + d.y, 0.0) };
                m.rod(p(k), p(k + 1), 0.032, 0.032, 5, steel, 0.0);
            }
            for k in 0..7 {
                // Kettenglieder, die am Boden auslaufen
                let p = |k: i32| vec3(0.14 * k as f32, (0.50 - 0.13 * k as f32).max(0.03) + if k > 3 { 0.0 } else { 0.06 }, 0.05 * (k % 2) as f32);
                m.rod(p(k), p(k + 1), 0.030, 0.030, 5, steel * if k % 2 == 0 { 1.0 } else { 0.8 }, 0.0);
            }
        }
        Item::Drain => {
            let brass = vec3(0.70, 0.52, 0.20);
            m.disc(Vec3::Y * 0.05, Vec3::Y, 0.50, 18, vec3(0.02, 0.03, 0.05), 0.0);
            for k in 0..18 {
                let (a, b) = (k as f32 / 18.0, (k + 1) as f32 / 18.0);
                m.rod(at(a, 0.58, 0.05), at(b, 0.58, 0.05), 0.09, 0.09, 6, brass, 0.0);
            }
            for x in [-0.25, 0.0, 0.25_f32] {
                let z = (0.25 - x * x).sqrt();
                m.rod(vec3(x, 0.03, -z), vec3(x, 0.03, z), 0.022, 0.022, 4, brass * 0.7, 0.0);
            }
        }
        _ => {
            // Strudel: weiße Spiralarme, in der Mitte ein dunkles Loch
            m.disc(Vec3::Y * 0.004, Vec3::Y, 0.20, 12, vec3(0.05, 0.16, 0.28), 0.0);
            for arm in 0..4 {
                for k in 0..12 {
                    let p = |k: i32, s: f32| at(arm as f32 / 4.0 + 0.055 * k as f32, 0.20 + 0.105 * k as f32 + s, 0.008);
                    let wide = |k: i32| 0.035 + 0.05 * (k as f32 / 12.0 * TAU / 2.0).sin();
                    m.plate([p(k, -wide(k)), p(k + 1, -wide(k + 1)), p(k + 1, wide(k + 1)), p(k, wide(k))], -Vec3::Y * 9.0, vec3(0.72, 0.84, 0.90));
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;

    /// Manche Seen haben einen Stöpsel; er sitzt im Tiefen, und nur dieser See läuft ab.
    #[test]
    fn plugs_drain_one_lake_slowly() {
        let (mut lakes, mut worlds) = (0, 0);
        for seed in 0..8 {
            let mut g = Game::new(seed);
            worlds += (!g.world.plugs.is_empty()) as i32;
            lakes += g.world.plugs.len();
            let Some(at) = g.world.plugs.first().map(|q| q.pos).filter(|_| seed < 5) else { continue };
            (g.player.pos, g.player.vel) = (at + Vec3::Y * 0.6, Vec3::ZERO);
            g.player.enter(State::Swim);
            g.player.deep = true;
            g.stream(usize::MAX);
            g.things.ice.clear();
            g.step_world(&Input::default());
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Pull(0))), "Welt {seed}");
            g.step_world(&Input { act: true, ..Default::default() });
            (0..260).for_each(|_| g.step_world(&Input::default()));
            assert!(g.world.plugs[0].out && g.world.water(at.x, at.z) < WATER);
            let other = g.world.places().tower.place(0.0, 9.0);
            assert_eq!(g.world.water(other.x, other.y), WATER, "der andere See läuft mit ab");
            let (full, mut n) = (g.world.plugs[0].full, 260);
            while !g.world.plugs[0].dry() {
                g.step_world(&Input::default());
                n += 1;
                assert!(n < 120 * 130, "Welt {seed}: dauert ewig");
            }
            assert!(n > 120 * 30, "Welt {seed}: viel zu schnell");
            (0..240).for_each(|_| g.step_world(&Input::default()));
            // Der See ist überall trocken, die Figur steht auf dem Grund
            for c in &g.world.plugs[0].cells {
                let p = c.as_vec2() * CELL;
                assert!(g.world.height(p.x, p.y) > g.world.water(p.x, p.y), "Welt {seed}: Pfütze bei {p}, {full}");
            }
            assert!(g.player.state != State::Swim && g.player.pos.y < -1.0, "Welt {seed}: {:?} {}", g.player.state, g.player.pos);
            assert!(g.sports.drained == 1 && g.things.shoal.fish.iter().all(|f| !g.world.plugs[0].covers(f.pos.x, f.pos.z)), "Welt {seed}");
            assert!(g.world.chunks.values().flat_map(|c| &c.props).filter(|q| g.world.plugs[0].covers(q.pos.x, q.pos.z)).all(|q| !matches!(q.kind, crate::world::PropKind::Kelp | crate::world::PropKind::Weed)));
        }
        println!("{lakes} Stöpsel in {worlds} von 8 Welten");
        assert!(worlds >= 5, "nur {worlds} Welten mit Stöpsel");
    }
}
