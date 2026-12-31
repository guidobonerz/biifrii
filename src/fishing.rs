//! Fische in den Seen, Holzscheite und Feuerstellen.

use crate::things::flat;
use crate::world::{WATER, World, hash};
use macroquad::math::{Vec2, Vec3, vec2, vec3};

pub struct Fish {
    pub id: u32,
    pub pos: Vec3,
    pub yaw: f32,
    pub t: f32,
    /// Zappelt an der Harpune.
    pub hooked: bool,
    speed: f32,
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
}

impl Camp {
    /// Setzt das aufgelegte Holz in Brand.
    pub fn light(&mut self) {
        self.burn = BURN;
    }

    /// Was hier als Nächstes zu tun ist; `Err` sagt, was dafür fehlt.
    pub fn next(&self, wood: u32, fish: u32, rack: bool) -> Result<Job, &'static str> {
        if self.fish.is_some_and(|t| t >= COOK) {
            Ok(Job::Eat)
        } else if self.burn > 0.0 {
            match self.fish {
                Some(_) => Err("DER FISCH BRUTZELT"),
                None if fish > 0 && rack => Ok(Job::Grill),
                None if fish > 0 => Err("DIR FEHLT EIN GRILLROST ODER EIN STOCK"),
                None => Err("FANG EINEN FISCH ZUM GRILLEN"),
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

    pub fn update(&mut self, w: &World, player: Vec3, scary: bool, dt: f32) {
        self.tick += 1;
        self.fish.retain(|f| f.hooked || flat(f.pos - player).length() < 55.0);
        if self.tick % 12 == 0 && self.fish.len() < MANY {
            let r = hash(self.tick, player.x as i32, 31);
            let d = Vec2::from_angle((r % 6283) as f32 / 1000.0) * (7.0 + (r >> 13) as f32 % 32.0);
            let q = flat(player) + d;
            let h = w.height(q.x, q.y);
            if h < WATER - 1.7 {
                let y = h + 0.5 + (WATER - 0.6 - h - 0.5) * ((r >> 7) % 100) as f32 / 100.0;
                self.next_id += 1;
                self.fish.push(Fish { id: self.next_id, pos: vec3(q.x, y, q.y), yaw: (r % 628) as f32 / 100.0, t: 0.0, hooked: false, speed: 0.8 });
            }
        }
        for f in self.fish.iter_mut().filter(|f| !f.hooked) {
            f.t += dt;
            let away = f.pos - player;
            let flee = scary && away.length() < 3.0;
            f.speed += (if flee { 3.2 } else { 0.7 + 0.4 * (f.t * 0.7 + f.id as f32).sin() } - f.speed) * (3.0 * dt).min(1.0);
            let head = |yaw: f32| vec2(yaw.sin(), yaw.cos());
            let q = flat(f.pos) + head(f.yaw) * 1.4;
            let floor = w.height(q.x, q.y);
            if floor > (WATER - 1.3).min(f.pos.y - 0.2) {
                // Zum Ufer hin abdrehen, immer in dieselbe Richtung
                f.yaw += if f.id % 2 == 0 { 3.2 } else { -3.2 } * dt;
            } else if flee {
                let want = away.x.atan2(away.z) - f.yaw;
                f.yaw += want.sin() * 5.0 * dt;
            } else {
                f.yaw += (f.t * 0.6 + f.id as f32 * 1.7).sin() * 0.7 * dt;
            }
            let v = head(f.yaw) * f.speed * dt;
            if w.height(f.pos.x + v.x, f.pos.z + v.y) < WATER - 0.9 {
                f.pos += vec3(v.x, 0.0, v.y);
            }
            let low = w.height(f.pos.x, f.pos.z) + 0.3;
            f.pos.y = (f.pos.y + 0.12 * (f.t * 0.9 + f.id as f32).sin() * dt).max(low).min(WATER - 0.45);
        }
    }
}
