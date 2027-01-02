//! Versunkenes Dorf: In einem Süßwassersee stehen Häuser am Grund, nur der Kirchturm ragt heraus.

use crate::drive::yaw_of;
use crate::game::{Bits, Game};
use crate::models::{Item, Model};
use crate::player::State;
use crate::relics::Solid;
use crate::sports::Noise;
use crate::things::flat;
use crate::world::{Spot, WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Höhe des Grunds und wie weit er eben ist
const BED: f32 = -7.0;
const EVEN: f32 = 0.68;
/// Wandhöhe und halbe Maße der Häuser
const WALL: f32 = 3.0;
const HOUSE: Vec2 = vec2(2.6, 2.1);
/// Kirchenschiff und Turm: halbe Maße, Mitte und Höhe über dem Grund
const NAVE: (Vec2, f32, f32) = (vec2(2.3, 3.6), -1.4, 4.2);
const TOWER: (Vec2, f32, f32) = (vec2(1.45, 1.45), 3.65, 9.6);
const SPIRE: f32 = 5.0;
/// Halbe Türbreite und Wanddicke
const DOOR: f32 = 0.75;
const THICK: f32 = 0.14;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Roof {
    Whole,
    /// Zur Hälfte eingestürzt
    Half,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Village {
    pub mid: Vec2,
    pub r: f32,
    pub church: Spot,
    houses: Vec<(Spot, Roof)>,
    /// Brunnen auf dem Dorfplatz
    well: Vec2,
}

/// Was sich im Dorf verändert
#[derive(Default)]
pub struct Finds {
    pub coins: Vec<Vec3>,
    /// Ausschlag der Glocke und Zeit seit dem letzten Schlag
    bell: (f32, f32),
}

/// Sucht einen Süßwassersee mit genug Platz, nicht zu weit vom Start.
pub fn find(w: &World) -> Option<Village> {
    let q = *w.places();
    let at = |p: Vec2| w.natural(p.x.round() as i32, p.y.round() as i32);
    let clear = |p: Vec2, r: f32| {
        [q.garage, q.cave, q.falls, q.mine, q.boat].iter().all(|s| flat(s.pos).distance(p) > r + 15.0)
            && q.tower.place(0.0, 8.0).distance(p) > r + 24.0
            && flat(q.meadow.pos).distance(p) > r + crate::mountain::MEADOW
            && q.hill.is_none_or(|s| s.place(0.0, crate::mountain::LONG).distance(p) > r + crate::mountain::FOOT)
            && crate::canopy::distance(&q.forest, p) > r + 7.0
            && crate::tarn::middle(&q.falls).distance(p) > r + crate::tarn::BLEND
            && [w.surf, w.rodeo, w.booth, w.range].iter().flatten().all(|s| flat(s.pos).distance(p) > r + 24.0)
            && w.river.as_ref().is_none_or(|k| k.off(p) > r + 7.0)
            && w.canal.as_ref().is_none_or(|k| k.away(p) > r + 9.0)
            && w.grove.as_ref().is_none_or(|k| k.off(p) > r + 7.0)
            && w.deep.is_none_or(|k| k.off(p) > r + 5.0)
            && w.beside_sites(p) > r
    };
    [20.0f32, 17.0].into_iter().find_map(|r| {
        (50..300).step_by(5).find_map(|far| {
            let n = (far as f32 * TAU / 5.0) as i32;
            (0..n).find_map(|k| {
                let p = (Vec2::from_angle(k as f32 / n as f32 * TAU) * far as f32).round();
                if at(p).h > -0.3 || !clear(p, r) || !w.may(p, false) {
                    return None;
                }
                let lake = w.lake(p);
                // Kleine Inseln versinken mit, aber kein Hügel, keine Schlucht und kein Nachbarsee
                let (mut all, mut wet) = (0, 0);
                for (l, n) in [(0.25, 6), (0.5, 12), (0.75, 18), (1.0, 24), (1.12, 24)] {
                    for k in 0..n {
                        let q = p + Vec2::from_angle(k as f32 * TAU / n as f32) * r * l;
                        let g = at(q);
                        if g.h > 1.75 || g.rim - g.h > 0.1 || (g.h < -0.3 && w.lake(q) != lake) {
                            return None;
                        }
                        (all, wet) = (all + 1, wet + (g.h < -0.3) as i32);
                    }
                }
                (wet * 10 >= all * 7).then(|| Village::new(p, r, w.seed))
            })
        })
    })
}

impl Village {
    fn new(mid: Vec2, r: f32, seed: u32) -> Self {
        let turn = unit(hash(3, 1, seed ^ 0xD0F)) * TAU;
        let spot = |p: Vec2, dir: Vec2| Spot { pos: vec3(p.x, BED, p.y), dir, top: 0.0 };
        let ring = r * EVEN - 2.8;
        let houses = [0.9f32, 1.95, 3.14, 4.33, 5.38].into_iter().zip([Roof::Whole, Roof::Half, Roof::Whole, Roof::Gone, Roof::Half]).map(|(a, roof)| {
            let d = Vec2::from_angle(turn + a);
            (spot(mid + d * ring, -d), roof)
        }).collect();
        let d = Vec2::from_angle(turn);
        Village { mid, r, church: spot(mid, d), houses, well: mid + d * (ring + 0.2) }
    }

    pub fn carve(&self, at: Vec2, h: f32) -> Option<f32> {
        let l = at.distance(self.mid) / self.r;
        (l < 1.0).then(|| h + (BED.min(h) - h) * (1.0 - smooth(EVEN, 1.0, l)))
    }

    /// Abstand zum Rand, innen negativ
    pub fn off(&self, p: Vec2) -> f32 {
        p.distance(self.mid) - self.r
    }

    /// Haus (ab 1) oder Kirche (0), in der `p` steckt; `extra` macht die Mauern dicker.
    fn inside(&self, p: Vec3, extra: f32) -> Option<usize> {
        if self.off(flat(p)) > 1.0 {
            return None;
        }
        let y = p.y - BED;
        let within = |l: Vec2, half: Vec2| l.x.abs() < half.x + extra && l.y.abs() < half.y + extra;
        let l = self.church.local(flat(p));
        if (within(l - vec2(0.0, NAVE.1), NAVE.0) && y < NAVE.2 + 1.4) || (within(l - vec2(0.0, TOWER.1), TOWER.0) && y < TOWER.2) {
            return Some(0);
        }
        // Der Durchgang vom Turm ins Schiff
        if extra < 0.0 && l.x.abs() < DOOR && (l.y - TOWER.1 + TOWER.0.y).abs() < 1.0 && y < 3.2 {
            return Some(0);
        }
        self.houses.iter().position(|(s, roof)| within(s.local(flat(p)), HOUSE) && y < if *roof == Roof::Gone { WALL } else { WALL + 1.0 }).map(|k| k + 1)
    }

    /// Steht der Kamera bei `q` eine Wand im Weg?
    pub fn blocks(&self, focus: Vec3, q: Vec3) -> bool {
        if self.off(flat(q)) > 1.0 {
            return false;
        }
        match self.inside(focus, 0.0) {
            None => self.inside(q, 0.25).is_some(),
            Some(k) => self.inside(q, -0.25) != Some(k) && !(k > 0 && self.houses[k - 1].1 == Roof::Gone && q.y > BED + WALL),
        }
    }

    /// Oberkante des Gebäudes bei `p`, für Fische
    pub fn lid(&self, p: Vec2) -> Option<f32> {
        match self.inside(vec3(p.x, BED + 0.5, p.y), 0.3)? {
            0 if (self.church.local(p).y - TOWER.1).abs() < TOWER.0.y + 0.3 => Some(BED + TOWER.2),
            0 => Some(BED + NAVE.2 + 2.0),
            _ => Some(BED + WALL + 1.4),
        }
    }

    pub fn solids(&self) -> Vec<Solid> {
        let mut out = Vec::new();
        // Eine Kammer mit Türen vorn und hinten
        let room = |s: &Spot, half: Vec2, z: f32, high: f32, back: bool, lintel: Option<f32>, out: &mut Vec<Solid>| {
            let (low, top) = (BED - 0.5, BED + high);
            for e in [-1.0, 1.0] {
                out.push(s.solid(half.x * e, z, vec2(THICK, half.y + THICK), low, top, false));
            }
            let seg = (half.x - DOOR) / 2.0;
            for (e, open) in [(1.0, true), (-1.0, back)] {
                let z = z + half.y * e;
                if open {
                    [-1.0, 1.0].iter().for_each(|k| out.push(s.solid(k * (DOOR + seg), z, vec2(seg, THICK), low, top, false)));
                    out.extend(lintel.map(|y| s.solid(0.0, z, vec2(DOOR, THICK), BED + y, top, true)));
                } else {
                    out.push(s.solid(0.0, z, vec2(half.x, THICK), low, top, false));
                }
            }
        };
        let c = &self.church;
        room(c, NAVE.0, NAVE.1, NAVE.2, false, Some(3.2), &mut out);
        out.push(c.solid(0.0, NAVE.1, NAVE.0 + Vec2::splat(0.2), BED + NAVE.2, BED + NAVE.2 + 1.2, true));
        room(c, TOWER.0, TOWER.1, TOWER.2, true, Some(3.2), &mut out);
        for (half, low, top) in [(1.65, 0.0, 0.9), (1.05, 0.9, 2.4), (0.45, 2.4, 4.2)] {
            out.push(c.solid(0.0, TOWER.1, Vec2::splat(half), BED + TOWER.2 + low, BED + TOWER.2 + top, true));
        }
        for (s, roof) in &self.houses {
            room(s, HOUSE, 0.0, WALL, false, None, &mut out);
            let (low, top) = (BED + WALL, BED + WALL + 0.9);
            match roof {
                Roof::Whole => out.push(s.solid(0.0, 0.0, HOUSE + Vec2::splat(0.2), low, top, true)),
                Roof::Half => out.push(s.solid(-1.4, 0.0, vec2(1.4, HOUSE.y + 0.2), low, top, true)),
                Roof::Gone => {}
            }
        }
        out.push(Solid { mid: self.well, axis: Vec2::X, half: Vec2::splat(0.62), low: BED - 0.5, top: BED + 0.95, metal: false, roof: false });
        out
    }

    /// Hier wächst nichts: Mitte und Halbmesser
    pub fn bare(&self) -> Vec<(Vec2, f32)> {
        self.houses.iter().map(|(s, _)| (flat(s.pos), 3.8)).chain([(self.church.place(0.0, -3.0), 4.0), (self.church.place(0.0, 2.8), 3.6), (self.well, 1.6)]).collect()
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let mut out = vec![(church(), self.church.frame(), 12.0)];
        out.extend(self.houses.iter().enumerate().map(|(k, (s, roof))| (house(k as i32, *roof), s.frame(), 4.0)));
        out.push((well(), Mat4::from_translation(vec3(self.well.x, BED, self.well.y)), 2.0));
        out
    }

    /// Truhen in drei Häusern und der Altar
    pub fn finds(&self) -> Finds {
        let up = |p: Vec2, y: f32| vec3(p.x, BED + y, p.y);
        let mut coins: Vec<Vec3> = [0, 2, 4].iter().map(|k| up(self.houses[*k].0.place(1.7, -1.2), 0.95)).collect();
        coins.push(up(self.church.place(0.0, NAVE.1 - 2.6), 1.45));
        Finds { coins, bell: (0.0, 99.0) }
    }

    fn belfry(&self, p: Vec3) -> bool {
        let l = self.church.local(flat(p)) - vec2(0.0, TOWER.1);
        l.abs().max_element() < TOWER.0.x
    }
}

pub fn update(g: &mut Game) {
    let Some(v) = &g.world.village else { return };
    let p = g.player.pos;
    let t = &mut g.things.sunken;
    t.bell.1 += crate::game::DT;
    t.bell.0 = 0.5 * (-0.5 * t.bell.1).exp() * (t.bell.1 * 4.2).sin();
    if v.off(flat(p)) > 4.0 {
        return;
    }
    if !g.sports.sunken && g.player.deep && p.y < -3.0 {
        g.sports.sunken = true;
        g.sports.points += 25;
        g.sports.noises.push(Noise::Found);
        g.sports.message = Some(("EIN VERSUNKENES DORF! WER HAT HIER GEWOHNT? +25".to_string(), 3.4));
    }
    // Wer im Turm hochspringt, stößt mit dem Kopf an die Glocke
    if g.player.state == State::Air && g.player.vel.y > 0.0 && p.y > WATER - 0.6 && p.y < WATER + 2.0 && t.bell.1 > 1.2 && v.belfry(p) {
        t.bell.1 = 0.0;
        g.sports.noises.push(Noise::Clang);
        if !g.sports.tolled {
            g.sports.tolled = true;
            g.sports.points += 15;
            g.sports.message = Some(("DONG! DIE ALTE GLOCKE KLINGT NOCH. +15".to_string(), 2.8));
        }
    }
    let me = p + Vec3::Y * 0.7;
    if let Some(k) = t.coins.iter().position(|c| flat(*c - me).length() < 1.2 && (c.y - me.y).abs() < 1.2) {
        let at = t.coins.swap_remove(k);
        g.sports.coins += 1;
        g.sports.found_coins += 1;
        let last = t.coins.is_empty();
        g.sports.points += if last { 70 } else { 20 };
        g.sports.noises.push(Noise::Coin);
        g.sports.message = Some((if last { "ALLE MÜNZEN DES DORFS GEFUNDEN! +70" } else { "EINE ALTE GOLDMÜNZE! +20" }.to_string(), 2.6));
        g.burst(12, at, 1.2, 1.0, Bits::Gold);
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(v) = g.world.village.as_ref().filter(|v| v.off(flat(g.cam.eye)) < 70.0) else { return };
    let t = &g.things.sunken;
    out.extend(t.coins.iter().map(|c| (Item::Coin, Mat4::from_rotation_translation(Quat::from_rotation_y(g.time * 1.6 + c.x), *c + Vec3::Y * 0.06 * (g.time * 1.3 + c.z).sin()))));
    let top = v.church.place(0.0, TOWER.1);
    let turn = Quat::from_rotation_y(yaw_of(v.church.dir)) * Quat::from_rotation_x(t.bell.0);
    out.push((Item::ChurchBell, Mat4::from_rotation_translation(turn, vec3(top.x, BED + TOWER.2 - 0.05, top.y))));
}

// ---------- Modelle ----------

const PLASTER: [Vec3; 3] = [vec3(0.80, 0.75, 0.62), vec3(0.74, 0.60, 0.50), vec3(0.66, 0.72, 0.70)];
const STONE: Vec3 = vec3(0.62, 0.61, 0.58);
const BEAM: Vec3 = vec3(0.34, 0.24, 0.17);
const TILE: Vec3 = vec3(0.62, 0.30, 0.22);
const ALGA: Vec3 = vec3(0.26, 0.46, 0.24);

/// Wand mit Öffnungen. `o`: Mitte des Fußes, `d`: Richtung entlang; Öffnungen als (Mitte, halbe Breite, unten, oben).
fn wall(m: &mut Model, o: Vec3, d: Vec3, half: f32, high: f32, holes: &[(f32, f32, f32, f32)], color: Vec3) {
    let n = d.cross(Vec3::Y);
    let mut slab = |a: f32, b: f32, low: f32, top: f32| {
        if b - a > 0.01 && top - low > 0.01 {
            m.block(o + d * (a + b) / 2.0 + Vec3::Y * (low + top) / 2.0, d * (b - a) / 2.0, Vec3::Y * (top - low) / 2.0, n * THICK, color);
        }
    };
    let mut from = -half;
    for (x, r, low, top) in holes {
        slab(from, x - r, -0.3, high);
        slab(x - r, x + r, -0.3, *low);
        slab(x - r, x + r, *top, high);
        from = x + r;
    }
    slab(from, half, -0.3, high);
}

/// Dreieck, von beiden Seiten sichtbar
fn gable(m: &mut Model, a: Vec3, b: Vec3, c: Vec3, color: Vec3) {
    let n = (b - a).cross(c - a).normalize();
    for (n, t) in [(n, [a, b, c]), (-n, [a, c, b])] {
        let k = t.map(|p| m.vert(p + n * THICK, n, color, 0.3));
        m.i.extend(k);
    }
}

/// Dachfläche: First bei `top`, Traufe bei `low`, entlang `x` (halbe Länge)
fn slope(m: &mut Model, top: Vec3, low: Vec3, x: Vec3, color: Vec3) {
    let d = low - top;
    let n = x.cross(d).normalize();
    let n = if n.y < 0.0 { -n } else { n };
    let rows = 6;
    for k in 0..rows {
        // Ziegelreihen, jede liegt ein wenig über der nächsten
        let (a, b) = (k as f32 / rows as f32, (k + 1) as f32 / rows as f32);
        let c = color * (0.86 + 0.24 * unit(hash(k, (x.length() * 10.0) as i32, 81)));
        m.block(top + d * (a + b) / 2.0 + n * 0.05, x, n * 0.05, d * (b - a) / 2.0 + n * 0.03, c);
    }
}

/// Algen: lange Fäden, die sich wiegen
fn weeds(m: &mut Model, at: &[Vec3], seed: i32) {
    for (i, p) in at.iter().enumerate() {
        for k in 0..5 {
            let h = hash(i as i32 * 7 + k, seed, 82);
            let d = vec3(unit(h) - 0.5, 0.0, unit(h >> 8) - 0.5) * 0.5;
            let l = 0.35 + 0.5 * unit(h >> 16);
            let from = m.v.len();
            m.rod(*p + d, *p + d * 1.5 + Vec3::Y * l, 0.035, 0.006, 4, ALGA * (0.9 + 0.6 * unit(h >> 20)), 0.0);
            m.v[from..].iter_mut().for_each(|q| q.rough = -0.12 * (q.pos.y - p.y).max(0.0));
        }
    }
}

/// Unten und auf allem, was nach oben zeigt, hat sich Grün angesetzt.
fn age(m: &mut Model, upto: f32) {
    for (k, q) in m.v.iter_mut().enumerate().filter(|(_, q)| q.rough >= 0.0 && q.pos.y < upto) {
        let wild = unit(hash(k as i32, 5, 83));
        let k = (0.55 * (1.0 - q.pos.y / 1.6).clamp(0.0, 1.0) + 0.16 * q.normal.y.max(0.0)) * (0.4 + 0.8 * wild);
        q.color = q.color.lerp(ALGA * 1.1, k.min(0.8));
    }
}

fn chest(m: &mut Model, at: Vec3) {
    let wood = vec3(0.46, 0.31, 0.19);
    m.cuboid(at + Vec3::Y * 0.22, vec3(0.42, 0.22, 0.28), wood);
    m.block(at + vec3(0.0, 0.62, -0.34), Vec3::X * 0.42, vec3(0.0, 0.25, -0.06), vec3(0.0, 0.01, 0.05), wood * 1.1);
    for x in [-0.34, 0.34] {
        m.cuboid(at + vec3(x, 0.22, 0.0), vec3(0.03, 0.23, 0.29), vec3(0.52, 0.48, 0.34));
    }
    m.cuboid(at + Vec3::Y * 0.43, vec3(0.36, 0.02, 0.22), vec3(0.95, 0.76, 0.26));
}

fn house(v: i32, roof: Roof) -> Model {
    let mut m = Model::default();
    let c = PLASTER[v as usize % 3];
    let (x, z) = (HOUSE.x, HOUSE.y);
    wall(&mut m, vec3(0.0, 0.0, z), Vec3::X, x, WALL, &[(0.0, DOOR, -0.3, 2.4)], c);
    wall(&mut m, vec3(0.0, 0.0, -z), Vec3::X, x, WALL, &[(0.0, 0.55, 1.1, 2.1)], c);
    for e in [-1.0, 1.0] {
        wall(&mut m, vec3(x * e, 0.0, 0.0), Vec3::Z, z, WALL, &[(0.0, 0.55, 1.1, 2.1)], c);
    }
    // Fachwerk: Eckpfosten, Schwelle, Rähm und Streben
    let mut beam = |a: Vec3, b: Vec3| m.rod(a, b, 0.10, 0.10, 4, BEAM, 0.4);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        beam(vec3(x * a, -0.2, z * b), vec3(x * a, WALL, z * b));
    }
    for e in [-1.0, 1.0] {
        let o = THICK * 0.7;
        beam(vec3(-x, WALL - 0.06, (z + o) * e), vec3(x, WALL - 0.06, (z + o) * e));
        beam(vec3((x + o) * e, WALL - 0.06, -z), vec3((x + o) * e, WALL - 0.06, z));
        beam(vec3(-x, 0.95, -z - o), vec3(x, 0.95, -z - o));
        beam(vec3((x + o) * e, 0.95, -z), vec3((x + o) * e, 0.95, z));
        beam(vec3((DOOR + 0.06) * e, -0.2, z + o), vec3((DOOR + 0.06) * e, WALL, z + o));
        beam(vec3(x * e, 0.1, z + o), vec3((DOOR + 0.1) * e, WALL - 0.2, z + o));
    }
    m.cuboid(vec3(0.0, -0.05, 0.0), vec3(x, 0.08, z), STONE * 0.8);
    let ridge = WALL + 1.5;
    let over = 0.25;
    for e in [-1.0, 1.0] {
        if roof == Roof::Whole || (roof == Roof::Half && e < 0.0) {
            gable(&mut m, vec3(x * e, WALL, -z), vec3(x * e, WALL, z), vec3(x * e, ridge, 0.0), c * 0.94);
        }
    }
    if roof != Roof::Gone {
        let (mid, half) = if roof == Roof::Whole { (0.0, x + over) } else { (-(x + over) / 2.0, (x + over) / 2.0) };
        for e in [-1.0, 1.0] {
            slope(&mut m, vec3(mid, ridge, 0.0), vec3(mid, WALL - 0.18, (z + over) * e), Vec3::X * half, TILE);
        }
    }
    if roof != Roof::Whole {
        // Was vom Dachstuhl übrig ist
        for k in 0..if roof == Roof::Half { 3 } else { 5 } {
            let at = x - 0.1 - k as f32 * if roof == Roof::Half { 0.85 } else { 1.25 };
            let whole = k % 2 == 0;
            m.rod(vec3(at, WALL, -z), vec3(at, ridge, 0.0), 0.06, 0.06, 4, BEAM, 0.4);
            m.rod(vec3(at, WALL, z), vec3(at, if whole { ridge } else { WALL + 0.8 }, if whole { 0.0 } else { z * 0.45 }), 0.06, 0.05, 4, BEAM, 0.4);
        }
        for k in 0..7 {
            let h = hash(k, v, 84);
            let p = vec3(0.4 + 1.8 * unit(h), 0.08, (unit(h >> 8) - 0.5) * 3.2);
            m.block(p, Vec3::X * 0.22, vec3(0.0, 0.03, 0.01), vec3(0.06 * (unit(h >> 16) - 0.5), 0.05, 0.16), TILE);
        }
    }
    // Möbel
    let wood = vec3(0.50, 0.36, 0.23);
    m.cuboid(vec3(-1.45, 0.72, -0.9), vec3(0.62, 0.04, 0.42), wood);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(vec3(-1.45 + 0.54 * a, 0.0, -0.9 + 0.34 * b), vec3(-1.45 + 0.54 * a, 0.70, -0.9 + 0.34 * b), 0.035, 0.035, 4, wood * 0.8, 0.2);
    }
    m.rod(vec3(-1.3, 0.76, -0.8), vec3(-1.3, 0.96, -0.8), 0.06, 0.08, 7, vec3(0.36, 0.52, 0.62), 0.1);
    m.rod(vec3(-1.9, 0.06, 0.3), vec3(-1.55, 0.14, 0.42), 0.17, 0.17, 7, wood, 0.2);
    if v % 2 == 0 {
        chest(&mut m, vec3(1.7, 0.03, -1.45));
    } else {
        // Ein Bett mit Kissen
        m.cuboid(vec3(1.6, 0.26, -0.9), vec3(0.52, 0.10, 0.98), wood);
        m.cuboid(vec3(1.6, 0.42, -0.9), vec3(0.48, 0.08, 0.94), vec3(0.62, 0.66, 0.70));
        m.cuboid(vec3(1.6, 0.54, -1.55), vec3(0.34, 0.07, 0.22), vec3(0.86, 0.86, 0.80));
        m.cuboid(vec3(1.6, 0.55, -1.94), vec3(0.54, 0.42, 0.05), wood * 0.9);
    }
    // Schornstein und eine Tür, die nur noch an einer Angel hängt
    if roof != Roof::Gone {
        m.cuboid(vec3(-1.6, ridge + 0.05, -0.7), vec3(0.24, 0.75, 0.24), STONE * vec3(1.0, 0.82, 0.74));
    }
    m.block(vec3(-DOOR - 0.46, 1.12, z + 0.42), vec3(0.44, 0.06, 0.26), Vec3::Y * 1.10, vec3(0.02, 0.0, -0.04), wood * 0.9);
    age(&mut m, 9.0);
    weeds(&mut m, &[vec3(-x - 0.3, 0.0, 0.7), vec3(x + 0.35, 0.0, -1.2), vec3(-0.9, WALL + 1.0, 0.9), vec3(1.2, 0.05, z + 0.5), vec3(0.9, 0.03, 1.1)], v);
    m
}

fn church() -> Model {
    let mut m = Model::default();
    let (half, mid, high) = NAVE;
    let c = STONE * 1.12;
    for e in [-1.0, 1.0] {
        wall(&mut m, vec3(half.x * e, 0.0, mid), Vec3::Z, half.y, high, &[(-2.0, 0.42, 1.2, 3.3), (0.2, 0.42, 1.2, 3.3), (2.2, 0.42, 1.2, 3.3)], c);
        for z in [-3.3, -0.9, 1.3] {
            // Strebepfeiler
            m.block(vec3((half.x + 0.28) * e, 1.3, mid + z), Vec3::X * 0.20, Vec3::Y * 1.6, Vec3::Z * 0.17, c * 0.9);
        }
        for z in [-2.0, 0.2, 2.2] {
            // Bogen und Mittelsteg der Fenster
            m.rod(vec3(half.x * e, 1.2, mid + z), vec3(half.x * e, 3.3, mid + z), 0.045, 0.045, 4, c * 0.8, 0.2);
            m.rod(vec3(half.x * e, 2.5, mid + z - 0.42), vec3(half.x * e, 2.5, mid + z + 0.42), 0.035, 0.035, 4, c * 0.8, 0.2);
        }
    }
    let back = mid - half.y;
    wall(&mut m, vec3(0.0, 0.0, back), Vec3::X, half.x, high, &[(0.0, 0.5, 2.0, 3.6)], c);
    wall(&mut m, vec3(0.0, 0.0, mid + half.y - 0.02), Vec3::X, half.x, high, &[(0.0, DOOR, -0.3, 3.2)], c);
    let ridge = high + 2.1;
    for z in [back, mid + half.y - 0.1] {
        gable(&mut m, vec3(-half.x, high, z), vec3(half.x, high, z), vec3(0.0, ridge, z), c * 0.96);
    }
    for e in [-1.0, 1.0] {
        slope(&mut m, vec3(0.0, ridge, mid), vec3((half.x + 0.3) * e, high - 0.25, mid), Vec3::Z * (half.y + 0.15), vec3(0.34, 0.38, 0.44));
    }
    m.cuboid(vec3(0.0, -0.05, mid + 1.3), vec3(half.x, 0.08, half.y + 1.4), STONE * 0.72);
    // Bänke und Altar
    for (k, e) in (0..4).flat_map(|k| [-1.0f32, 1.0].map(|e| (k, e))) {
        let z = mid + 2.5 - k as f32 * 1.05;
        let tilt = if k == 2 && e > 0.0 { 0.25 } else { 0.0 };
        m.block(vec3(1.35 * e, 0.46 - tilt * 0.6, z), vec3(0.62, tilt, 0.0), vec3(0.0, 0.04, 0.0), Vec3::Z * 0.18, BEAM * 1.35);
        m.block(vec3(1.35 * e, 0.74 - tilt * 0.6, z + 0.20), vec3(0.62, tilt, 0.0), vec3(0.0, 0.26, 0.05), Vec3::Z * 0.03, BEAM * 1.35);
        m.cuboid(vec3(1.35 * e, 0.22, z), vec3(0.05, 0.22, 0.16), BEAM);
    }
    m.cuboid(vec3(0.0, 0.48, back + 0.75), vec3(0.85, 0.46, 0.36), c * 1.1);
    m.cuboid(vec3(0.0, 0.97, back + 0.75), vec3(0.95, 0.05, 0.44), c * 1.2);
    for e in [-1.0, 1.0] {
        m.rod(vec3(0.66 * e, 1.0, back + 0.75), vec3(0.66 * e, 1.34, back + 0.75), 0.045, 0.045, 6, vec3(0.93, 0.90, 0.78), 0.1);
    }
    // Der Turm
    let (half, mid, high) = TOWER;
    let t = STONE * vec3(1.06, 1.02, 0.96);
    let bell = (0.0, 0.50, 7.75, 9.05);
    for e in [-1.0, 1.0] {
        wall(&mut m, vec3(half.x * e, 0.0, mid), Vec3::Z, half.y, high, &[bell], t);
        wall(&mut m, vec3(0.0, 0.0, mid + half.y * e), Vec3::X, half.x, 7.0, &[(0.0, DOOR, -0.3, 3.2)], t);
        wall(&mut m, vec3(0.0, 7.3, mid + half.y * e), Vec3::X, half.x, high - 7.3, &[(0.0, 0.50, 0.45, 1.75)], t);
    }
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(vec3(half.x * a, -0.2, mid + half.y * b), vec3(half.x * a, high, mid + half.y * b), 0.24, 0.20, 4, t * 0.92, 0.3);
    }
    for (y, r) in [(4.3, 0.20), (7.45, 0.18), (high, 0.34)] {
        for e in [-1.0, 1.0] {
            m.cuboid(vec3(0.0, y, mid + half.y * e), vec3(half.x + r, 0.09, r), t * 0.86);
            m.cuboid(vec3(half.x * e, y, mid), vec3(r, 0.09, half.y + r), t * 0.86);
        }
    }
    // Glockenstuhl und Spitze mit Wetterhahn
    m.rod(vec3(-half.x, high - 0.05, mid), vec3(half.x, high - 0.05, mid), 0.09, 0.09, 5, BEAM, 0.3);
    let roof = vec3(0.30, 0.42, 0.40);
    let top = vec3(0.0, high + SPIRE, mid);
    for k in 0..4 {
        let d = |k: i32| [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)][k.rem_euclid(4) as usize];
        let at = |k: i32, t: f32| { let r = [1.85, 1.15, 0.62, 0.0][(t * 3.0) as usize]; vec3(d(k).x * r, high + 0.05 + [0.0, 0.95, 2.6, SPIRE][(t * 3.0) as usize], mid + d(k).y * r) };
        for s in 0..3 {
            let (a, b) = (s as f32 / 3.0 + 0.01, (s + 1) as f32 / 3.0 + 0.01);
            let c = roof * [0.92, 1.0, 1.08][s as usize] * if k % 2 == 0 { 1.0 } else { 0.86 };
            let q = [at(k, a), at(k + 1, a), at(k + 1, b), at(k, b)];
            let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize();
            let n = if n.y < 0.0 { -n } else { n };
            // Beide Umlaufrichtungen, innen sieht man ohnehin nur Balken
            let i = q.map(|p| m.vert(p, n, c, 0.35));
            m.i.extend([i[0], i[1], i[2], i[0], i[2], i[3], i[2], i[1], i[0], i[3], i[2], i[0]]);
        }
    }
    m.cuboid(vec3(0.0, high + 0.04, mid), vec3(1.85, 0.05, 1.85), BEAM);
    let gold = vec3(1.0, 0.80, 0.28);
    m.rod(top - Vec3::Y * 0.3, top + Vec3::Y * 0.95, 0.045, 0.03, 5, vec3(0.30, 0.30, 0.32), 0.1);
    m.blob(top + Vec3::Y * 0.16, Vec3::splat(0.14), 0.0, 1, false, gold, 0.1, 1);
    m.gem(top + vec3(0.0, 0.92, 0.02), Vec3::X * 0.035, Vec3::Y * 0.13, Vec3::Z * 0.26, gold);
    m.gem(top + vec3(0.0, 1.10, 0.22), Vec3::X * 0.03, Vec3::Y * 0.12, Vec3::Z * 0.08, gold);
    m.gem(top + vec3(0.0, 1.10, -0.26), Vec3::X * 0.03, Vec3::Y * 0.20, Vec3::Z * 0.12, gold);
    m.gem(top + vec3(0.0, 1.22, 0.22), Vec3::X * 0.02, Vec3::Y * 0.06, Vec3::Z * 0.06, vec3(0.86, 0.24, 0.18));
    age(&mut m, high - 2.5);
    weeds(&mut m, &[vec3(1.2, high - 4.0, mid - 3.0), vec3(-2.9, 0.0, -2.2), vec3(2.9, 0.0, 0.6), vec3(-1.9, 0.0, 5.0), vec3(1.9, 0.0, 4.8), vec3(0.9, 5.2, -3.4), vec3(-1.0, 5.1, -0.6)], 9);
    m
}

fn well() -> Model {
    let mut m = Model::default();
    for k in 0..12 {
        let a = k as f32 * TAU / 12.0;
        for y in 0..3 {
            let b = a + y as f32 * 0.26;
            m.block(vec3(b.cos() * 0.62, 0.14 + 0.28 * y as f32, b.sin() * 0.62), vec3(-b.sin(), 0.0, b.cos()) * 0.17, Vec3::Y * 0.135, vec3(b.cos(), 0.0, b.sin()) * 0.12, STONE * (0.82 + 0.3 * unit(hash(k, y, 85))));
        }
    }
    m.disc(Vec3::Y * 0.3, Vec3::Y, 0.56, 12, vec3(0.05, 0.08, 0.10), 0.0);
    for e in [-1.0, 1.0] {
        m.rod(vec3(0.66 * e, 0.0, 0.0), vec3(0.66 * e, 2.0, 0.0), 0.06, 0.06, 5, BEAM, 0.3);
        slope(&mut m, vec3(0.0, 2.35, 0.0), vec3(0.0, 1.85, 0.7 * e), Vec3::X * 0.85, TILE);
    }
    m.rod(vec3(-0.66, 1.5, 0.0), vec3(0.66, 1.5, 0.0), 0.07, 0.07, 6, BEAM * 1.3, 0.3);
    m.rod(vec3(0.0, 1.5, 0.0), vec3(0.0, 1.0, 0.0), 0.015, 0.015, 3, vec3(0.70, 0.62, 0.44), 0.1);
    m.rod(vec3(0.0, 0.76, 0.0), vec3(0.0, 1.0, 0.0), 0.11, 0.14, 8, BEAM * 1.5, 0.2);
    age(&mut m, 2.0);
    weeds(&mut m, &[vec3(0.95, 0.0, 0.3), vec3(-0.6, 0.0, 0.9)], 12);
    m
}

/// Glocke, hängt am Ursprung
pub fn bell() -> Model {
    let mut m = Model::default();
    let c = vec3(0.72, 0.56, 0.26);
    m.rod(Vec3::ZERO, Vec3::Y * -0.16, 0.05, 0.05, 5, vec3(0.30, 0.30, 0.32), 0.1);
    for (a, b, ra, rb) in [(-0.14, -0.24, 0.10, 0.23), (-0.24, -0.50, 0.23, 0.29), (-0.50, -0.70, 0.29, 0.42), (-0.70, -0.77, 0.42, 0.44)] {
        m.rod(Vec3::Y * a, Vec3::Y * b, ra, rb, 14, c * if b < -0.72 { 1.2 } else { 1.0 }, 0.15);
    }
    m.disc(Vec3::Y * -0.771, -Vec3::Y, 0.42, 14, vec3(0.14, 0.11, 0.07), 0.0);
    m.blob(Vec3::Y * -0.82, Vec3::splat(0.08), 0.0, 1, false, vec3(0.34, 0.33, 0.34), 0.1, 2);
    m
}

/// Für Prüfbilder: Platz vor einer Tür und Blickrichtung hinein.
pub fn porch(g: &Game, k: usize) -> (Vec3, Vec2) {
    let v = g.world.village.as_ref().expect("Dorf");
    let (s, z) = if k == 0 { (v.church, TOWER.1 + 3.4) } else { (v.houses[k - 1].0, 4.0) };
    let p = s.place(0.0, z);
    (vec3(p.x, BED + 0.6, p.y), -s.dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::DT;
    use crate::player::Input;

    fn sunk(seed: u32) -> Option<Game> {
        let mut g = Game::new(seed);
        g.home = false;
        let v = g.world.village.clone()?;
        g.player.pos = vec3(v.mid.x, -1.0, v.mid.y);
        g.stream(usize::MAX);
        g.player.enter(State::Swim);
        g.player.deep = true;
        Some(g)
    }

    /// Schwimmt nacheinander zu den Zielen (Seite, vorn) im Raster von `s`.
    fn swim(g: &mut Game, s: &Spot, way: &[(f32, f32)]) -> bool {
        way.iter().all(|(x, z)| {
            let to = s.place(*x, *z);
            (0..120 * 8).any(|_| {
                let d = to - flat(g.player.pos);
                g.step_world(&Input { dir: d.normalize_or_zero() * (d.length() * 2.0).min(1.0), dive: g.player.pos.y > BED + 0.5, ..Input::default() });
                d.length() < 0.3
            })
        })
    }

    /// Die meisten Welten haben ein Dorf in einem Süßwassersee; nur der Kirchturm ragt heraus.
    #[test]
    fn most_worlds_have_a_sunken_village() {
        let n = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| (0..4).for_each(|t| { let n = &n; sc.spawn(move || for seed in (0..24).skip(t).step_by(4) {
            let w = World::new(seed);
            let Some(v) = &w.village else { println!("Welt {seed}: kein Dorf"); continue };
            n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            println!("Welt {seed}: Dorf {:.0} m vom Start, {:.0} m weit", v.mid.length(), 2.0 * v.r);
            assert!(!w.salty(v.mid));
            for (s, _) in v.houses.iter().chain([&(v.church, Roof::Whole)]) {
                for k in 0..12 {
                    let q = flat(s.pos) + Vec2::from_angle(k as f32 * TAU / 12.0) * 2.6;
                    assert!((w.height(q.x, q.y) - BED).abs() < 0.35, "Welt {seed}: Haus steht schief, {}", w.height(q.x, q.y));
                }
            }
            assert!(v.solids().iter().filter(|s| s.top > WATER).all(|s| s.mid.distance(v.church.place(0.0, TOWER.1)) < 2.0));
            assert!(BED + TOWER.2 + SPIRE > WATER + 6.0 && BED + WALL + 2.5 < WATER - 1.0 && BED + NAVE.2 + 2.2 < WATER - 0.4);
        }); }));
        let n = n.into_inner();
        assert!(n >= 18, "nur {n} von 24 Welten");
    }

    /// Durch die Tür kommt man in jedes Haus und in die Kirche, durch die Wand nicht.
    #[test]
    fn dive_into_the_houses() {
        for mut g in (0..6).filter_map(sunk).take(2) {
            let v = g.world.village.clone().unwrap();
            for (k, (s, _)) in v.houses.iter().enumerate() {
                let p = s.place(0.0, 3.6);
                g.player.pos = vec3(p.x, BED + 0.6, p.y);
                assert!(swim(&mut g, s, &[(0.0, 1.0), (0.0, -0.4)]), "Haus {k}: {:?}", s.local(flat(g.player.pos)));
                assert_eq!(v.inside(g.player.pos, 0.0), Some(k + 1));
                assert!(swim(&mut g, s, &[(0.0, 3.4)]), "Haus {k}: nicht hinaus");
                let p = s.place(1.7, 3.6);
                g.player.pos = vec3(p.x, BED + 0.6, p.y);
                assert!(!swim(&mut g, s, &[(1.7, 0.0)]), "Haus {k}: durch die Wand");
            }
            let c = v.church;
            let p = c.place(0.0, 7.0);
            g.player.pos = vec3(p.x, BED + 0.6, p.y);
            assert!(swim(&mut g, &c, &[(0.0, TOWER.1), (0.0, 0.0), (0.0, -3.2)]), "Kirche: {:?}", c.local(flat(g.player.pos)));
            assert!(g.sports.sunken && g.things.sunken.coins.len() < 4, "Münze am Altar");
            // Zurück in den Turm, auftauchen und die Glocke läuten
            assert!(swim(&mut g, &c, &[(0.0, 0.0), (0.0, TOWER.1)]));
            for i in 0..120 * 8 {
                g.step_world(&Input { jump_held: true, jump: i % 40 == 0, ..Input::default() });
            }
            assert!(g.sports.tolled && v.belfry(g.player.pos) && g.player.pos.y < WATER + 2.0, "Glocke: {}", g.player.pos);
        }
    }

    /// Wer von oben auf ein Dach sinkt, bleibt darauf; durchs Loch geht es hinein.
    #[test]
    fn roofs_carry_and_holes_let_through() {
        let mut g = (0..6).find_map(sunk).expect("Dorf");
        let v = g.world.village.clone().unwrap();
        for (s, roof) in &v.houses {
            let p = s.place(if *roof == Roof::Whole { 0.0 } else { 1.3 }, 0.0);
            (g.player.pos, g.player.vel) = (vec3(p.x, -1.6, p.y), Vec3::ZERO);
            (0..(6.0 / DT) as i32).for_each(|_| g.step_world(&Input { dive: true, ..Input::default() }));
            let y = g.player.pos.y - BED;
            assert!(if *roof == Roof::Whole { y > WALL } else { y < 0.5 }, "{roof:?}: {y}");
        }
    }
}
