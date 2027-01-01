//! Sandburgen: Wo Sand liegt, wächst mit gehaltener Aktionstaste eine Burg, ein Turm oder eine Schildkröte.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::player::{Gesture, Input, Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{PropKind, World, chunk_of, smooth};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Eine Handvoll Sand, und so viele braucht das Bauwerk.
const BEAT: f32 = 0.5;
pub const LOADS: u32 = 12;
/// Bis dahin lässt sich die Form noch wechseln.
const SKETCH: u32 = 3;
const FORMS: usize = 3;
const NAMES: [&str; FORMS] = ["FORM: BURG", "FORM: TURM", "FORM: SCHILDKRÖTE"];
/// Halbmesser des Bauplatzes, Abstand zur Figur, Abstand zweier Burgen
const ROOM: f32 = 0.75;
const AHEAD: f32 = 1.15;
const APART: f32 = 2.1;
/// So hoch liegt der Sand höchstens über dem Wasser; er reicht so weit wie die Sandkachel in `render`.
const SHORE: f32 = 0.55;
/// Zertreten: So lange sinkt es zusammen, so lange bleibt der Haufen liegen.
const SINK: f32 = 0.35;
const HEAP: f32 = 25.0;
/// Mehr bleiben nicht stehen, die älteste verschwindet.
const MOST: usize = 24;

pub struct Castle {
    pub pos: Vec3,
    yaw: f32,
    form: usize,
    pub loads: u32,
    /// So viel ist schon zu sehen, folgt `loads`
    grown: f32,
    /// Zeit seit dem Zertreten
    pub flat: Option<f32>,
    fresh: bool,
}

impl Castle {
    pub fn done(&self) -> bool {
        self.loads >= LOADS
    }
}

// ---------- Bauplatz ----------

/// Liegt hier Sand: trocken, flach, am Ufer, ohne Schnee.
pub fn sandy(w: &World, q: Vec2) -> bool {
    let (h, rim, _) = w.sample(q.x, q.y);
    let over = h - w.water(q.x, q.y);
    over > 0.04 && h < SHORE && rim - h < 0.6 && w.normal(q.x, q.y).y > 0.84 && w.snow(q) < 0.05
}

/// Platz für eine Burg um `q`.
fn site(w: &World, things: &Things, q: Vec2) -> Option<Vec3> {
    let h = w.height(q.x, q.y);
    let even = (0..8).all(|k| { let e = q + Vec2::from_angle(k as f32 * TAU / 8.0) * ROOM; sandy(w, e) && (w.height(e.x, e.y) - h).abs() < 0.32 });
    let (cx, cz) = chunk_of(q.x, q.y);
    let open = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))).filter_map(|k| w.chunks.get(&k)).all(|c| {
        c.props.iter().all(|f| matches!(f.kind, PropKind::Grass | PropKind::Flower | PropKind::Gone) || flat(f.pos).distance(q) > ROOM + 0.35)
    });
    let at = vec3(q.x, h, q.y);
    let empty = things.castles.iter().all(|c| flat(c.pos).distance(q) > APART) && things.crates.iter().all(|c| flat(c.pos).distance(q) > ROOM + 0.8) && things.support(at + Vec3::Y * 0.3).is_none_or(|y| y < h + 0.05);
    (sandy(w, q) && even && open && empty).then_some(at)
}

pub fn offers(p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    let near = |c: &Castle| flat(c.pos - p.pos).length();
    let mine = things.castles.iter().enumerate().filter(|(_, c)| !c.done() && c.flat.is_none() && near(c) < 1.7 && (c.pos.y - p.pos.y).abs() < 0.8 && flat(c.pos - p.pos).normalize_or_zero().dot(p.face) > 0.3).min_by(|a, b| near(a.1).total_cmp(&near(b.1)));
    if let Some((i, _)) = mine {
        out.insert(0, Offer::Fun(Fun::Heap(i)));
    } else if (w.height(p.pos.x, p.pos.z) - p.pos.y).abs() < 0.3 && let Some(at) = site(w, things, flat(p.pos) + p.face * AHEAD) {
        out.push(Offer::Fun(Fun::Castle(at)));
    }
}

pub fn gesture(t: f32) -> Gesture {
    Gesture::Work((t / BEAT).fract())
}

pub fn motif(fun: Fun, things: &Things) -> Option<&'static str> {
    let Fun::Heap(i) = fun else { return None };
    things.castles.get(i).filter(|c| c.loads <= SKETCH).map(|c| NAMES[c.form])
}

impl Sports {
    /// Eine Handvoll Sand nach der anderen, solange die Taste gehalten wird.
    pub fn heap(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, w: &mut World, input: &Input) -> Option<Fun> {
        let i = match fun {
            Fun::Castle(at) => {
                if things.castles.len() >= MOST {
                    things.castles.remove(0);
                }
                w.mow(at, ROOM + 0.2);
                // Das Tor zeigt zum Erbauer
                let d = flat(p.pos - at).normalize_or(Vec2::Y);
                things.castles.push(Castle { pos: at, yaw: d.x.atan2(d.y), form: self.castles as usize % FORMS, loads: 0, grown: 0.0, flat: None, fresh: false });
                return Some(Fun::Heap(things.castles.len() - 1));
            }
            Fun::Heap(i) => i,
            _ => return None,
        };
        let c = things.castles.get_mut(i).filter(|c| c.flat.is_none())?;
        p.face = flat(c.pos - p.pos).normalize_or(p.face);
        if input.cycle != 0 && c.loads <= SKETCH {
            c.form = (c.form as i32 + input.cycle.signum()).rem_euclid(FORMS as i32) as usize;
        }
        let next = t + DT;
        let (a, b) = ((t / BEAT).fract(), (next / BEAT).fract());
        if a < 0.55 && b >= 0.55 {
            c.loads += 1;
            c.fresh = true;
            self.noises.push(Noise::Rustle);
            if c.done() {
                self.points += 20;
                self.castles += 1;
                self.petals = Some(c.pos + Vec3::Y * 1.2);
                self.noises.push(Noise::Found);
                self.message = Some((["EINE PRÄCHTIGE SANDBURG! +20", "WAS FÜR EIN SANDTURM! +20", "EINE SCHILDKRÖTE AUS SAND! +20"][c.form].to_string(), 3.0));
                return None;
            }
        }
        (input.act || b > a).then_some(fun)
    }
}

/// Burgen wachsen, stehen im Weg und werden zertreten.
pub fn update(g: &mut Game) {
    let p = &mut g.player;
    let mut dust = Vec::new();
    for c in &mut g.things.castles {
        c.grown += (c.loads as f32 - c.grown).clamp(-3.0 * DT, 3.0 * DT);
        if std::mem::take(&mut c.fresh) {
            dust.push((3, c.pos + Vec3::Y * 0.3));
        }
        if let Some(t) = &mut c.flat {
            *t += DT;
            continue;
        }
        let d = flat(p.pos - c.pos);
        let up = p.pos.y - c.pos.y;
        let jumped = p.state == State::Air && p.vel.y < -0.5 && d.length() < 0.75 && (-0.3..0.55).contains(&up);
        let ran_over = p.ride.is_some() && d.length() < 1.3 && up.abs() < 1.2;
        if c.loads > 0 && (jumped || ran_over) {
            c.flat = Some(0.0);
            dust.push((16, c.pos + Vec3::Y * 0.2));
            g.sports.noises.push(Noise::Splat);
            g.sports.message = Some(("SANDBURG ZERTRAMPELT!".to_string(), 2.0));
        } else if p.state == State::Ground && d.length() < ROOM + 0.1 && up.abs() < 0.9 {
            let to = flat(c.pos) + d.normalize_or(Vec2::Y) * (ROOM + 0.1);
            p.pos = vec3(to.x, p.pos.y.max(g.world.height(to.x, to.y)), to.y);
        }
    }
    // Die Nummern in `Fun::Heap` bleiben gültig, solange gerade gebaut wird
    if !matches!(g.sports.act, crate::sports::Act::Fun { fun: Fun::Heap(_), .. }) {
        g.things.castles.retain(|c| c.flat.is_none_or(|t| t < HEAP));
    }
    for (n, at) in dust {
        g.burst(n, at, 1.1, 1.2, Bits::Dust);
    }
}

/// Teil, Ort, Drehung, Größe und die Handvoll, mit der es entsteht.
type Part = (Item, Vec3, f32, f32, u32);

fn parts(form: usize) -> Vec<Part> {
    use Item::*;
    let mut v: Vec<Part> = vec![(SandBase, Vec3::ZERO, 0.0, 1.0, 0)];
    match form {
        0 => {
            for k in 0..4 {
                let a = k as f32 * FRAC_PI_2;
                let q = Vec2::from_angle(a + PI / 4.0) * 0.55;
                v.push((SandTower, vec3(q.x, 0.08, q.y), a, 1.0, 1 + k));
                // Die vordere Mauer hat das Tor
                let d = vec2(a.sin(), a.cos()) * 0.39;
                v.push((if k == 0 { SandGate } else { SandWall }, vec3(d.x, 0.08, d.y), a, 1.0, 5 + k));
            }
            v.push((SandTower, vec3(0.0, 0.08, -0.05), 0.4, 1.55, 9));
            v.push((SandShells, Vec3::ZERO, 0.0, 1.0, 10));
            v.push((SandFlag, vec3(0.0, 0.90, -0.05), 0.0, 1.0, 11));
        }
        1 => {
            for k in 0..9u32 {
                let s = 1.0 - 0.085 * k as f32;
                v.push((SandTier, vec3(0.0, 0.06 + 0.118 * k as f32, 0.0), k as f32 * 0.9, s, 1 + k));
            }
            v.push((SandShells, Vec3::ZERO, 0.0, 1.0, 10));
            v.push((SandFlag, vec3(0.0, 1.11, 0.0), 0.0, 1.0, 11));
        }
        _ => {
            v.push((SandShell, vec3(0.0, 0.06, 0.0), 0.0, 1.0, 1));
            v.push((SandHead, vec3(0.0, 0.06, 0.46), 0.0, 1.0, 5));
            for (k, (x, z)) in [(0.42, 0.30), (-0.42, 0.30), (0.40, -0.34), (-0.40, -0.34)].into_iter().enumerate() {
                v.push((SandFoot, vec3(x, 0.06, z), f32::atan2(x, z), 1.0, 6 + k as u32));
            }
            v.push((SandShells, Vec3::ZERO, 0.0, 1.0, 10));
            v.push((SandFlag, vec3(0.0, 0.44, -0.05), 0.0, 1.0, 11));
        }
    }
    v
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    for c in g.things.castles.iter().filter(|c| c.pos.distance(g.cam.eye) < 60.0) {
        let sunk = c.flat.map_or(0.0, |t| smooth(0.0, SINK, t));
        // Der Haufen verrinnt am Ende im Sand
        let gone = c.flat.map_or(0.0, |t| smooth(HEAP - 3.0, HEAP, t));
        let base = Mat4::from_rotation_translation(Quat::from_rotation_y(c.yaw), c.pos - Vec3::Y * 0.3 * gone);
        if sunk > 0.0 {
            out.push((Item::SandHeap, base * Mat4::from_scale(vec3(1.0, sunk, 1.0))));
        }
        if sunk >= 1.0 {
            continue;
        }
        for (i, at, yaw, size, from) in parts(c.form) {
            // Die Schildkröte wölbt ihren Panzer über vier Ladungen auf
            let k = ((c.grown - from as f32) / if i == Item::SandShell { 4.0 } else { 1.0 }).clamp(0.0, 1.0);
            if k > 0.0 {
                let wide = size * (0.75 + 0.25 * k);
                out.push((i, base * Mat4::from_scale_rotation_translation(vec3(wide, size * k * (1.0 - 0.95 * sunk), wide), Quat::from_rotation_y(yaw), vec3(at.x, at.y * (1.0 - sunk), at.z))));
            }
        }
    }
}

// ---------- Körper ----------

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    // Feuchter Sand ist dunkler als der Strand ringsum
    let (sand, wet, dark) = (vec3(0.66, 0.52, 0.31), vec3(0.50, 0.38, 0.22), vec3(0.26, 0.19, 0.12));
    let lump = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3, s: i32| m.blob(at, r, 0.06, 2, false, c, 0.6, s);
    match i {
        Item::SandBase => {
            // Graben und Sockel, tief genug für schrägen Strand
            m.rod(vec3(0.0, -0.35, 0.0), vec3(0.0, 0.035, 0.0), 0.84, 0.78, 22, wet, 0.5);
            m.rod(vec3(0.0, -0.30, 0.0), vec3(0.0, 0.085, 0.0), 0.72, 0.68, 20, sand, 0.5);
        }
        Item::SandTower => {
            // Aus dem Eimer gestürzt, mit Zinnen
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.40, 0.0), 0.165, 0.130, 14, sand, 0.5);
            m.rod(vec3(0.0, 0.40, 0.0), vec3(0.0, 0.445, 0.0), 0.150, 0.150, 14, sand * 1.04, 0.5);
            for k in 0..6 {
                let d = Vec2::from_angle(k as f32 * TAU / 6.0) * 0.118;
                m.cuboid(vec3(d.x, 0.475, d.y), vec3(0.028, 0.035, 0.028), sand * 1.06);
            }
            for k in 0..2 {
                let d = Vec2::from_angle(0.8 + k as f32 * PI) * 0.138;
                m.cuboid(vec3(d.x, 0.27, d.y), vec3(0.018, 0.034, 0.018), dark);
            }
        }
        Item::SandWall | Item::SandGate => {
            m.cuboid(vec3(0.0, 0.09, 0.0), vec3(0.30, 0.15, 0.055), sand * 0.97);
            for k in -2..=2 {
                m.cuboid(vec3(0.115 * k as f32, 0.262, 0.0), vec3(0.034, 0.028, 0.050), sand * 1.05);
            }
            if i == Item::SandGate {
                m.cuboid(vec3(0.0, 0.075, 0.05), vec3(0.060, 0.075, 0.012), dark);
                lump(&mut m, vec3(0.0, 0.150, 0.048), vec3(0.060, 0.045, 0.014), dark, 2);
                // Brücke aus einem Stöckchen über den Graben
                m.cuboid(vec3(0.0, 0.0, 0.24), vec3(0.060, 0.012, 0.17), vec3(0.48, 0.33, 0.20));
            }
        }
        Item::SandTier => {
            m.rod(vec3(0.0, -0.05, 0.0), vec3(0.0, 0.118, 0.0), 0.50, 0.46, 18, sand, 0.5);
            // Der Weg windet sich hinauf
            for k in 0..9 {
                let a = k as f32 * 0.35;
                let d = Vec2::from_angle(a) * 0.48;
                lump(&mut m, vec3(d.x, 0.015 + 0.010 * k as f32, d.y), vec3(0.080, 0.040, 0.080), sand * 1.07, k);
            }
            for k in 0..3 {
                let d = Vec2::from_angle(3.9 + k as f32 * 0.75) * 0.474;
                m.cuboid(vec3(d.x, 0.055, d.y), vec3(0.022, 0.030, 0.022), dark);
            }
        }
        Item::SandShell => {
            lump(&mut m, Vec3::ZERO, vec3(0.50, 0.40, 0.54), sand, 4);
            m.rod(vec3(0.0, -0.05, 0.0), vec3(0.0, 0.05, 0.0), 0.56, 0.54, 20, wet * 1.1, 0.5);
            // Platten: eine oben, sechs ringsum
            for k in 0..7 {
                let (a, r, y) = if k == 6 { (0.0, 0.0, 0.385) } else { (k as f32 * TAU / 6.0, 0.335, 0.265) };
                let d = Vec2::from_angle(a) * r;
                lump(&mut m, vec3(d.x, y, d.y), vec3(0.135, 0.045, 0.135), wet, 9 + k);
            }
        }
        Item::SandHead => {
            lump(&mut m, vec3(0.0, 0.10, 0.12), vec3(0.150, 0.140, 0.165), sand * 1.03, 5);
            for s in [-1.0, 1.0] {
                lump(&mut m, vec3(0.075 * s, 0.165, 0.225), Vec3::splat(0.028), vec3(0.14, 0.13, 0.15), 1);
            }
            m.cuboid(vec3(0.0, 0.065, 0.272), vec3(0.060, 0.008, 0.012), dark);
        }
        Item::SandFoot => lump(&mut m, vec3(0.0, 0.03, 0.10), vec3(0.120, 0.075, 0.190), sand * 1.02, 6),
        Item::SandShells => {
            for k in 0..8 {
                let d = Vec2::from_angle(0.35 + k as f32 * TAU / 8.0) * 0.70;
                let c = [vec3(0.97, 0.90, 0.84), vec3(0.95, 0.68, 0.64), vec3(0.70, 0.80, 0.90)][k % 3];
                lump(&mut m, vec3(d.x, 0.080, d.y), vec3(0.048, 0.026, 0.040), c, k as i32);
                lump(&mut m, vec3(d.x * 0.95, 0.095, d.y * 0.95), vec3(0.022, 0.018, 0.020), c * 0.88, k as i32);
            }
        }
        Item::SandFlag => {
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.36, 0.0), 0.011, 0.009, 6, vec3(0.50, 0.34, 0.20), 0.1);
            m.cuboid(vec3(0.095, 0.295, 0.0), vec3(0.090, 0.055, 0.006), vec3(0.86, 0.20, 0.20));
            m.cuboid(vec3(0.095, 0.295, 0.0), vec3(0.091, 0.016, 0.007), vec3(0.97, 0.96, 0.92));
        }
        // Zertretener Haufen
        _ => {
            lump(&mut m, Vec3::ZERO, vec3(0.80, 0.10, 0.78), sand * 0.96, 7);
            for k in 0..9 {
                let d = Vec2::from_angle(k as f32 * 2.4) * (0.16 + 0.065 * k as f32);
                let r = 0.15 - 0.009 * k as f32;
                lump(&mut m, vec3(d.x, 0.06, d.y), vec3(r, r * 0.65, r), sand, 20 + k);
            }
        }
    }
    m
}

/// Nächster Bauplatz am Strand, für Tests und Prüfbilder: Stand der Figur und Platz der Burg.
pub fn beach(g: &Game) -> Option<(Vec2, Vec3)> {
    let spots = (8..60).flat_map(|l| (0..90).map(move |k| Vec2::from_angle(k as f32 * TAU / 90.0) * l as f32));
    spots.filter(|q| sandy(&g.world, *q)).find_map(|q| {
        let at = site(&g.world, &g.things, q)?;
        (0..12).map(|k| q + Vec2::from_angle(k as f32 * TAU / 12.0) * AHEAD).find(|p| sandy(&g.world, *p) && sandy(&g.world, *p + (*p - q) * 0.3)).map(|p| (p, at))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(g: &mut Game, n: i32, act: bool) {
        (0..n).for_each(|_| g.step_world(&Input { act, ..Default::default() }));
    }

    fn stand(g: &mut Game) -> Vec3 {
        let (q, at) = beach(g).expect("Strand");
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.player.face = (flat(at) - q).normalize();
        g.sports.tool = crate::inventory::Tool::Hands;
        hold(g, 3, false);
        at
    }

    /// Am Strand entsteht jede der drei Formen; sie steht im Weg und lässt sich zertreten.
    #[test]
    fn castles_grow_on_sand() {
        let mut built = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            if beach(&g).is_none() {
                println!("Welt {seed}: kein Strand nahe dem Start");
                continue;
            }
            stand(&mut g);
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Castle(_)))), "Welt {seed}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
            g.sports.castles = seed;
            let had = g.sports.points;
            // Mittendrin loslassen und weiterbauen
            hold(&mut g, 200, true);
            hold(&mut g, 70, false);
            let n = g.things.castles[0].loads;
            assert!((2..LOADS).contains(&n), "Welt {seed}: {n}");
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Heap(0))), "Welt {seed}");
            for _ in 0..1200 {
                if g.things.castles[0].done() { break }
                hold(&mut g, 1, true);
            }
            assert!(g.things.castles[0].done() && g.sports.points == had + 20 && g.things.castles.len() == 1, "Welt {seed}");
            hold(&mut g, 60, false);
            // Dagegenlaufen geht nicht
            let at = g.things.castles[0].pos;
            let d = flat(at - g.player.pos).normalize();
            for _ in 0..90 {
                g.step_world(&Input { dir: d, ..Default::default() });
                assert!(flat(g.player.pos - at).length() > ROOM, "Welt {seed}: in der Burg");
            }
            assert!(flat(g.player.pos - at).length() > ROOM && g.things.castles[0].flat.is_none(), "Welt {seed}");
            // Draufspringen schon
            g.player.enter(State::Air);
            (g.player.pos, g.player.vel) = (at + Vec3::Y * 1.6, Vec3::ZERO);
            hold(&mut g, 120, false);
            assert!(g.things.castles[0].flat.is_some(), "Welt {seed}");
            hold(&mut g, (HEAP / DT) as i32, false);
            assert!(g.things.castles.is_empty());
            built += 1;
        }
        assert!(built >= 5, "nur {built} Strände");
    }

    /// Auf Gras, im Wasser und im Schnee gibt es kein Angebot.
    #[test]
    fn only_sand_will_do() {
        let g = Game::new(1);
        for (x, z) in (-60..60).flat_map(|x| (-60..60).map(move |z| (x as f32, z as f32))) {
            let h = g.world.height(x, z);
            if let Some(at) = site(&g.world, &g.things, vec2(x, z)) {
                assert!(at.y < SHORE && at.y > g.world.water(x, z) && at.y == h && g.world.snow(vec2(x, z)) < 0.05);
            }
        }
    }

    /// Umschalten wechselt die Form nur am Anfang.
    #[test]
    fn the_form_can_be_changed_early() {
        let mut g = Game::new((0..).find(|s| beach(&Game::new(*s)).is_some()).unwrap());
        stand(&mut g);
        hold(&mut g, 20, true);
        let f = g.things.castles[0].form;
        g.step_world(&Input { act: true, cycle: 1, ..Default::default() });
        assert_eq!(g.things.castles[0].form, (f + 1) % FORMS);
        assert!(g.sports.motif(&g.things).is_some());
        while g.things.castles[0].loads <= SKETCH {
            hold(&mut g, 1, true);
        }
        g.step_world(&Input { act: true, cycle: 1, ..Default::default() });
        assert_eq!(g.things.castles[0].form, (f + 1) % FORMS);
    }
}
