//! Fische in den Seen, Holzscheite und Feuerstellen.

use crate::models::{Item, Model};
use crate::things::flat;
use crate::world::{World, hash, unit};
use macroquad::math::{Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

pub struct Fish {
    pub id: u32,
    pub pos: Vec3,
    pub yaw: f32,
    pub t: f32,
    /// Zappelt an der Harpune.
    pub hooked: bool,
    pub sort: Sort,
    speed: f32,
    /// Schwanzschlag: Phase und Stärke 0..1
    pub phase: f32,
    pub beat: f32,
    /// Drehgeschwindigkeit, Neigung nach oben, Schräglage in Kurven
    spin: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Bis hierher schlägt er, danach gleitet er: Restzeit und ob er gerade schlägt
    kick: (f32, bool),
    /// Wunschtiefe zwischen Grund (0) und Oberfläche (1)
    level: f32,
}

/// Fischarten; die Reihenfolge ist die der Modelle beim Zeichnen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Perch,
    Carp,
    Rudd,
    Trout,
    Tang,
    Clown,
}

impl Sort {
    pub const ITEMS: [Item; 6] = [Item::Perch, Item::Carp, Item::Rudd, Item::Trout, Item::Tang, Item::Clown];

    /// Forellen mögen fließendes, kaltes Wasser: Fluss und Bergsee gehören ihnen und den Karpfen kaum.
    fn pick(w: &World, at: Vec2, id: u32) -> Self {
        let cold = w.river.as_ref().is_some_and(|r| r.off(at) < 6.0) || w.water(at.x, at.y) > crate::world::WATER + 0.5;
        match id % 6 {
            0 | 3 if w.salty(at) => Sort::Clown,
            _ if w.salty(at) => Sort::Tang,
            k if cold => if k == 0 { Sort::Rudd } else { Sort::Trout },
            0 | 3 => Sort::Carp,
            1 | 4 => Sort::Rudd,
            2 => Sort::Trout,
            _ => Sort::Perch,
        }
    }
}

/// Rotfeder: hoher goldener Körper mit roten Flossen. Forelle: schlank, rosa Seitenstreifen, dunkle Tupfen.
pub fn model(trout: bool) -> Model {
    let mut m = crate::models::item(Item::Perch);
    for q in &mut m.v {
        let p = q.pos;
        let fin = q.color.x > 0.9 && q.color.y < 0.5;
        let eye = p.x.abs() > 0.027 && (0.12..0.18).contains(&p.z) && p.y > 0.0 && (q.color.max_element() > 0.99 || q.color.max_element() < 0.2);
        if !eye {
            q.color = match (trout, fin) {
                (false, true) => vec3(0.95, 0.20, 0.12),
                (false, _) => if p.y > 0.055 { vec3(0.50, 0.52, 0.24) } else if p.y < -0.05 { vec3(0.97, 0.94, 0.82) } else { vec3(0.90, 0.78, 0.42) },
                (true, true) => vec3(0.66, 0.50, 0.30),
                (true, _) => if p.y > 0.035 { vec3(0.34, 0.40, 0.22) } else if p.y > -0.035 { vec3(0.94, 0.52, 0.50) } else { vec3(0.94, 0.92, 0.80) },
            };
        }
        q.pos *= if trout { vec3(0.95, 0.80, 1.12) } else { vec3(1.0, 1.14, 0.96) };
    }
    if trout {
        for (k, s) in (0..9).flat_map(|k| [-1.0f32, 1.0].map(|s| (k, s))) {
            let (z, y) = (0.135 - 0.034 * k as f32, 0.034 + 0.020 * (k % 3) as f32);
            // Auf der Körperoberfläche, also auf dem Ellipsoid
            let x = 0.052 * (1.0 - (y / 0.084).powi(2) - ((z - 0.022) / 0.235).powi(2)).max(0.02).sqrt();
            m.gem(vec3(x * s, y, z), Vec3::X * 0.004, Vec3::Y * 0.009, Vec3::Z * 0.009, vec3(0.13, 0.13, 0.10));
        }
    }
    m
}

impl Fish {
    /// Karpfen und Clownfische ziehen allein am Grund entlang, die übrigen im Schwarm.
    pub fn carp(&self) -> bool {
        matches!(self.sort, Sort::Carp | Sort::Clown)
    }

    /// Richtung des Körpers samt Nicken und Schräglage.
    pub fn turned(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch) * Quat::from_rotation_z(self.roll)
    }
}

/// Bilder je Schwanzschlag und Stufen seiner Stärke
pub const PHASES: usize = 16;
pub const FORCES: usize = 4;

/// Fisch mitten im Schlag: Die Welle läuft vom Kopf nach hinten und wird dort größer.
pub fn bent(m: &Model, phase: usize, force: usize) -> Model {
    let mut m = m.clone();
    let a = phase as f32 / PHASES as f32 * TAU;
    let k = 0.25 + 0.75 * force as f32 / (FORCES - 1) as f32;
    for v in &mut m.v {
        // 0 am Maul, 1 am Schwanzende
        let q = ((0.23 - v.pos.z) / 0.50).clamp(0.0, 1.0);
        let wide = |q: f32| 0.016 - 0.035 * q + 0.125 * q * q;
        let wave = |q: f32| k * wide(q) * (a - q * 4.6).sin();
        let slope = (wave(q + 0.01) - wave(q - 0.01)) / (0.02 * -0.50);
        v.pos.x += wave(q);
        v.normal = Quat::from_rotation_y(slope.atan()) * v.normal;
    }
    m
}

/// Steine im fertigen Kreis, Scheite je Feuer, Brenn- und Garzeit in Sekunden.
pub const RING: u32 = 8;
pub const LOGS: u32 = 3;
pub const BURN: f32 = 120.0;
pub const COOK: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Ring,
    Stack,
    Kindle,
    Grill,
    Eat,
    /// Eier kochen, ein gekochtes Ei essen
    Boil,
    Peel,
}

/// Worauf der Fisch gart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rack {
    Grate,
    Stick,
}

pub struct Camp {
    pub pos: Vec3,
    pub stones: u32,
    pub wood: bool,
    /// Restliche Brenndauer
    pub burn: f32,
    /// Fisch am Spieß: so lange gart er schon
    pub fish: Option<f32>,
    pub rack: Rack,
    /// Kessel über dem Feuer: Eier darin und wie lange sie schon kochen
    pub pot: Option<(u32, f32)>,
}

impl Camp {
    /// Setzt das aufgelegte Holz in Brand.
    pub fn light(&mut self) {
        self.burn = BURN;
    }

    /// Was hier als Nächstes zu tun ist; `Err` sagt, was dafür fehlt.
    pub fn next(&self, wood: u32, fish: u32, rack: bool, eggs: u32) -> Result<Job, &'static str> {
        if self.fish.is_some_and(|t| t >= COOK) {
            Ok(Job::Eat)
        } else if self.pot.is_some_and(|q| q.1 >= crate::hen::BOIL) {
            Ok(Job::Peel)
        } else if self.burn > 0.0 {
            match self.fish {
                _ if self.pot.is_some() => Err("DIE EIER KOCHEN"),
                Some(_) => Err("DER FISCH BRUTZELT"),
                None if fish > 0 && rack => Ok(Job::Grill),
                None if eggs > 0 => Ok(Job::Boil),
                None if fish > 0 => Err("DIR FEHLT EIN GRILLROST ODER EIN STOCK"),
                None => Err("HOL EINEN FISCH ZUM GRILLEN ODER EIER ZUM KOCHEN"),
            }
        } else if self.wood {
            Ok(Job::Kindle)
        } else if wood >= LOGS {
            Ok(Job::Stack)
        } else {
            Err("SAMMLE 3 HOLZSCHEITE. FÄLLE DAZU EINEN BAUM")
        }
    }
}

#[derive(Default)]
pub struct Shoal {
    pub fish: Vec<Fish>,
    tick: i32,
    next_id: u32,
}

const MANY: usize = 14;

impl Shoal {
    pub fn get(&mut self, id: u32) -> Option<&mut Fish> {
        self.fish.iter_mut().find(|f| f.id == id)
    }

    /// Bester Fisch vor der Figur, in Reichweite der Harpune.
    pub fn target(&self, from: Vec3, face: Vec2) -> Option<&Fish> {
        let score = |f: &&Fish| {
            let d = f.pos - from;
            d.length() * (1.6 - flat(d).normalize_or_zero().dot(face))
        };
        self.fish
            .iter()
            .filter(|f| f.pos.distance(from) < 9.0 && !f.hooked && flat(f.pos - from).normalize_or_zero().dot(face) > 0.45)
            .min_by(|a, b| score(a).total_cmp(&score(b)))
    }

    fn hatch(&mut self, w: &World, pos: Vec3, r: u32) {
        self.next_id += 1;
        self.fish.push(Fish { id: self.next_id, pos, yaw: (r % 628) as f32 / 100.0, t: 0.0, hooked: false, sort: Sort::pick(w, flat(pos), self.next_id), speed: 0.8, phase: unit(r) * TAU, beat: 0.5, spin: 0.0, pitch: 0.0, roll: 0.0, kick: (0.5, true), level: unit(hash(self.tick, 5, 32)) });
    }

    /// Für Prüfbilder: Karpfen, Rotfeder und Forelle von der Seite.
    pub fn show(&mut self, w: &World, at: Vec3) {
        self.fish.clear();
        for (k, sort) in [Sort::Carp, Sort::Rudd, Sort::Trout].into_iter().enumerate() {
            self.hatch(w, at + vec3(0.75 * (k as f32 - 1.0), 0.0, 0.0), 0);
            let f = self.fish.last_mut().expect("eben geschlüpft");
            (f.sort, f.yaw, f.t) = (sort, 1.3, 1.0);
        }
    }

    pub fn update(&mut self, w: &World, player: Vec3, scary: bool, baits: &[crate::bait::Bait], dt: f32) {
        use crate::bait::{SHALLOW, SMELL};
        self.tick += 1;
        // In trockenen Schluchten liegt der Boden unter dem Seespiegel, Wasser ist dort trotzdem keins
        let bed = |x: f32, z: f32| { let (h, rim, _) = w.sample(x, z); if rim - h < 1.0 && w.surf.is_none_or(|s| flat(s.pos).distance(vec2(x, z)) > crate::surf::EVEN + 1.0) { w.village.as_ref().and_then(|v| v.lid(vec2(x, z))).map_or(h, |y| h.max(y)) } else { rim.max(h) + 9.0 } };
        // Wird der See zu flach, sind die Fische fort
        self.fish.retain(|f| f.hooked || (flat(f.pos - player).length() < 55.0 && w.water(f.pos.x, f.pos.z) - bed(f.pos.x, f.pos.z) > if baits.is_empty() { 0.8 } else { SHALLOW - 0.15 }));
        // Futter lockt von weiter draußen welche an
        if self.tick % 25 == 0 && let Some(b) = baits.iter().find(|b| b.t > 0.8 && b.t < crate::bait::LASTS * 0.7) && self.fish.iter().filter(|f| f.pos.distance(b.pos) < 9.0).count() < 6 {
            let r = hash(self.tick, 8, 35);
            let q = flat(b.pos) + Vec2::from_angle(unit(r) * TAU) * (3.5 + 5.0 * unit(r >> 9));
            if w.water(q.x, q.y) - bed(q.x, q.y) > 1.25 {
                self.hatch(w, vec3(q.x, w.height(q.x, q.y) + 0.45, q.y), r);
            }
        }
        if self.tick % 12 == 0 && self.fish.len() < MANY {
            let r = hash(self.tick, player.x as i32, 31);
            let d = Vec2::from_angle((r % 6283) as f32 / 1000.0) * (7.0 + (r >> 13) as f32 % 32.0);
            let q = flat(player) + d;
            let h = bed(q.x, q.y);
            // Auch der Wildfluss ist tief genug
            if h < w.water(q.x, q.y) - 1.5 {
                let h = h.max(w.water(q.x, q.y) - 7.0);
                let y = h + 0.5 + (w.water(q.x, q.y) - 0.6 - h - 0.5) * ((r >> 7) % 100) as f32 / 100.0;
                self.hatch(w, vec3(q.x, y, q.y), r);
            }
        }
        let head = |yaw: f32| vec2(yaw.sin(), yaw.cos());
        let others: Vec<(u32, Vec3, Vec2, Sort)> = self.fish.iter().filter(|f| !f.hooked).map(|f| (f.id, f.pos, head(f.yaw), f.sort)).collect();
        for f in &mut self.fish {
            f.t += dt;
            if f.hooked {
                f.beat = 1.0;
                f.phase = (f.phase + 26.0 * dt) % TAU;
                continue;
            }
            let carp = f.carp();
            let away = f.pos - player;
            let flee = scary && away.length() < 3.0;
            let food = baits.iter().map(|b| (b.pos - f.pos, b)).filter(|q| !flee && q.1.t > 0.6 && flat(q.0).length() < SMELL).min_by(|a, b| a.0.length().total_cmp(&b.0.length())).map(|q| flat(q.0));
            let ease = |rate: f32| (rate * dt).min(1.0);
            // Umherziehen, dem Schwarm folgen, niemanden anrempeln
            let dir = head(f.yaw);
            let mut want = dir + vec2(dir.y, -dir.x) * 0.55 * (f.t * 0.45 + f.id as f32 * 1.7).sin();
            let (mut mid, mut along, mut n, mut tight) = (Vec3::ZERO, Vec2::ZERO, 0.0, Vec2::ZERO);
            for (id, pos, d, other) in &others {
                let to = *pos - f.pos;
                let l = to.length();
                if *id == f.id || l > 7.0 {
                    continue;
                }
                if l < 0.8 {
                    tight -= flat(to).normalize_or(dir) * (1.0 - l / 0.8);
                }
                if !carp && *other == f.sort {
                    (mid, along, n) = (mid + to, along + *d, n + 1.0);
                }
            }
            if n > 0.0 {
                want += along / n * 0.7 + flat(mid / n) * 0.16;
            }
            want += tight * 1.6;
            if flee {
                want = flat(away).normalize_or(dir);
            }
            if let Some(d) = food {
                // Jeder umkreist das Futter auf seiner eigenen Bahn
                let orbit = Vec2::from_angle(f.t * 0.9 + f.id as f32 * 2.1) * (0.25 + 0.5 * f.level);
                want = (d + orbit).normalize_or(dir) + tight * 0.8;
            }
            // Vor dem Ufer rechtzeitig zur tieferen Seite abdrehen
            let shallow = |a: f32, l: f32| { let q = flat(f.pos) + head(f.yaw + a) * l; bed(q.x, q.y) };
            let wall = w.water(f.pos.x, f.pos.z) - 1.3;
            let wall = if food.is_some() { w.water(f.pos.x, f.pos.z) - SHALLOW - 0.05 } else { wall.min(f.pos.y - 0.2) };
            let look = if food.is_some() { 0.6 } else { 1.2 + f.speed * 0.6 };
            let blocked = shallow(0.0, look) > wall || shallow(0.0, look * 0.5) > wall;
            let bend = if blocked {
                let (a, b) = (shallow(0.9, look), shallow(-0.9, look));
                let side = if (a - b).abs() > 0.15 && a.min(b) < wall { (b - a).signum() } else if f.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                side * 3.4
            } else {
                let a = dir.angle_between(want);
                // `yaw` läuft andersherum als der Winkel der Ebene
                -a * if flee { 7.0 } else if food.is_some() { 3.5 } else { 1.6 }
            };
            let most = if flee { 8.0 } else if blocked || food.is_some() { 3.4 } else { 1.5 };
            f.spin += (bend.clamp(-most, most) - f.spin) * ease(if flee { 16.0 } else { 5.0 });
            f.yaw += f.spin * dt;
            // Ein paar kräftige Schläge, dann gleiten
            f.kick.0 -= dt;
            if f.kick.0 <= 0.0 {
                let r = unit(hash(self.tick, f.id as i32, 33));
                f.kick = if f.kick.1 { (0.5 + 1.6 * r, false) } else { (0.5 + 0.7 * r, true) };
                if r > 0.8 {
                    f.level = unit(hash(self.tick, f.id as i32, 34));
                }
            }
            let (goal, rate) = if flee { (3.6, 9.0) } else if let Some(d) = food { (if d.length() > 1.5 { 1.9 } else { 0.5 }, 3.0) } else if f.kick.1 { (if carp { 0.9 } else { 1.3 }, 3.0) } else { (0.35, 0.8) };
            f.speed += (goal - f.speed) * ease(rate);
            let beat: f32 = if flee { 1.0 } else if f.kick.1 { 0.7 } else { 0.08 };
            let beat = beat.max(f.spin.abs() * 0.18).min(1.0);
            f.beat += (beat - f.beat) * ease(6.0);
            f.phase = (f.phase + TAU * (0.7 + 1.3 * f.beat + 0.7 * f.speed) * dt) % TAU;
            let v = head(f.yaw) * f.speed * dt;
            if bed(f.pos.x + v.x, f.pos.z + v.y) < w.water(f.pos.x, f.pos.z) - if food.is_some() { SHALLOW } else { 0.9 } {
                f.pos += vec3(v.x, 0.0, v.y);
            }
            // In die Tiefsee trauen sie sich nicht
            let low = (w.height(f.pos.x, f.pos.z) + 0.3).max(w.water(f.pos.x, f.pos.z) - 7.0);
            let high = w.water(f.pos.x, f.pos.z) - 0.45;
            // Steigen und Sinken nur aus der Fahrt heraus, die Nase zeigt den Weg
            let aim = if food.is_some_and(|d| d.length() < 3.0) { high } else { low + (high - low) * if carp { 0.25 * f.level } else { 0.15 + 0.8 * f.level } };
            let climb = ((aim - f.pos.y) * 0.6).clamp(-0.45, 0.45) * f.speed.min(1.5);
            f.pos.y = (f.pos.y + climb * dt).max(low).min(high);
            f.pitch += (climb.atan2(f.speed.max(0.3)) - f.pitch) * ease(3.0);
            f.roll += ((-f.spin * 0.12).clamp(-0.5, 0.5) - f.roll) * ease(6.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WATER;

    /// Fische schwimmen dorthin, wohin sie zeigen, drehen sich weich, bilden Schwärme und bleiben im Wasser.
    #[test]
    fn fish_swim_like_fish() {
        for seed in 0..4 {
            let mut g = crate::game::Game::new(seed);
            g.stream(usize::MAX);
            let q = g.world.places().tower.place(0.0, 9.0);
            let at = vec3(q.x, WATER - 1.0, q.y);
            let mut s = Shoal::default();
            let (mut fast, mut slow, mut jerk, mut stuck, mut all) = (0, 0, 0.0f32, 0, 0);
            for i in 0..120 * 60 {
                let old: Vec<(u32, Vec3, f32)> = s.fish.iter().map(|f| (f.id, f.pos, f.yaw)).collect();
                s.update(&g.world, at, i > 120 * 40, &[], 1.0 / 120.0);
                for f in &s.fish {
                    let Some((_, pos, yaw)) = old.iter().find(|o| o.0 == f.id) else { continue };
                    let step = flat(f.pos - *pos);
                    all += 1;
                    stuck += (step.length() < 1e-4) as i32;
                    jerk = jerk.max((f.yaw - yaw).abs() * 120.0);
                    fast += (f.speed > 1.0) as i32;
                    slow += (f.speed < 0.7) as i32;
                    assert!(step.length() < 1e-4 || step.normalize().dot(vec2(f.yaw.sin(), f.yaw.cos())) > 0.9, "Welt {seed}: schwimmt seitwärts");
                    assert!(f.pos.y < WATER - 0.4 && f.pos.y >= g.world.height(f.pos.x, f.pos.z) && f.pitch.abs() < 0.9 && f.roll.abs() <= 0.51);
                }
            }
            println!("Welt {seed}: {} Fische, schnell {fast}, gleitend {slow}, fest {stuck} von {all}, Drehung bis {jerk:.1}", s.fish.len());
            assert!(fast * 20 > all && slow * 20 > all && stuck * 10 < all && jerk < 8.5, "Welt {seed}");
        }
    }

    /// An trockenen Schluchten gibt es keine Fische, auch nicht wenn nebenan ein See liegt.
    #[test]
    fn no_fish_in_dry_gorges() {
        let mut low = 0;
        for seed in 0..6 {
            let g = crate::game::Game::new(seed);
            for l in &g.things.ledges {
                let at = l.mouth;
                low += (0..400).filter(|k| { let q = flat(at) + Vec2::from_angle(*k as f32 * 2.4) * (*k as f32 * 0.08); let (h, rim, _) = g.world.sample(q.x, q.y); rim - h >= 1.0 && h < WATER - 1.7 }).count();
                let mut s = Shoal::default();
                for _ in 0..120 * 20 {
                    s.update(&g.world, at, false, &[], 1.0 / 120.0);
                    for f in &s.fish {
                        let (h, rim, _) = g.world.sample(f.pos.x, f.pos.z);
                        assert!(rim - h < 1.0 && f.pos.y > h, "Welt {seed}: Fisch in der Schlucht bei {}", f.pos);
                    }
                }
            }
        }
        assert!(low > 100, "keine Schlucht reicht unter den Seespiegel: {low}");
    }

    /// In der Schlucht des Wildflusses und im Bergsee ist Wasser, also gibt es dort auch Fische.
    #[test]
    fn fish_live_in_the_river_and_the_tarn() {
        let (mut river, mut tarn) = (0, 0);
        for seed in 0..6 {
            let w = crate::world::World::new(seed);
            let falls = w.places().falls;
            let mid = crate::tarn::middle(&falls);
            let spots = [w.river.as_ref().map(|r| r.place(r.line.len() as f32 * 0.5, 0.0)), Some({ let q = mid + falls.dir * 11.0; vec3(q.x, falls.top, q.y) })];
            for (k, at) in spots.into_iter().enumerate().filter_map(|(k, q)| q.map(|q| (k, q))) {
                let (mut s, mut seen) = (Shoal::default(), false);
                for _ in 0..120 * 25 {
                    s.update(&w, at, false, &[], 1.0 / 120.0);
                    for f in &s.fish {
                        assert!(f.pos.y < w.water(f.pos.x, f.pos.z) && f.pos.y > w.height(f.pos.x, f.pos.z), "Welt {seed}: Fisch an Land");
                        seen |= if k == 0 { w.river.as_ref().unwrap().off(flat(f.pos)) < 3.5 } else { flat(f.pos).distance(mid) < 7.0 };
                    }
                }
                if k == 0 { river += seen as u32 } else { tarn += seen as u32 }
            }
        }
        assert!(river >= 4 && tarn >= 4, "Fluss {river}, Bergsee {tarn}");
    }
}
