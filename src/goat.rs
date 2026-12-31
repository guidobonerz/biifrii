//! Die Ziege: Wer auf der Schilfflöte spielt, wird sie nicht mehr los, bis sie Salz bekommt.

use crate::drive::yaw_of;
use crate::models::Item;
use crate::things::{Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Mat4, Vec2, Vec3, vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    /// Läuft der Figur hinterher.
    Follow,
    /// Leckt Salz, so lange schon.
    Lick(f32),
    /// Zufrieden, geht ihrer Wege.
    Free(f32),
}

/// So nah kommt sie heran, so schnell rennt sie höchstens.
const NEAR: f32 = 1.9;
const FAST: f32 = 12.5;
const LICK: f32 = 2.4;

pub struct Goat {
    pub pos: Vec3,
    pub mood: Mood,
    face: Vec2,
    rise: f32,
    /// Schrittphase und Tempo
    walk: f32,
    speed: f32,
    /// Kopf unten: 0..1
    low: f32,
    /// So lange kommt sie schon nicht voran
    lost: f32,
    /// Zeit bis zum nächsten Meckern
    bleat: f32,
    count: u32,
}

/// Kommt die Ziege über diesen Höhenunterschied, und ist es dort trocken?
fn steps(h: f32, from: f32) -> bool {
    h > WATER - 0.25 && (-2.0..1.1).contains(&(h - from))
}

/// Freier Weg von `a` nach `b`, in Schritten geprüft.
fn path(w: &World, a: Vec2, b: Vec2) -> bool {
    let n = (a.distance(b) / 0.7).ceil() as i32;
    let mut was = w.height(a.x, a.y);
    (1..=n).all(|k| {
        let q = a.lerp(b, k as f32 / n as f32);
        let h = w.height(q.x, q.y);
        steps(h, std::mem::replace(&mut was, h))
    })
}

/// Trockene, erreichbare Stelle im Abstand `r`, am liebsten hinter der Figur.
fn spot(w: &World, p: Vec3, face: Vec2, r: f32) -> Option<Vec3> {
    [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.3, -2.3, 3.1].into_iter().find_map(|a| {
        let q = flat(p) + Vec2::from_angle(a).rotate(-face) * r;
        let h = w.height(q.x, q.y);
        (h > WATER + 0.1 && (h - p.y).abs() < 6.0 && w.slope(q.x, q.y, 0.6).length() < 0.9 && path(w, q, flat(p))).then(|| vec3(q.x, h, q.y))
    })
}

impl Goat {
    /// Kommt hinter der Figur angelaufen; None, wenn ringsum nur Wasser ist.
    pub fn called(w: &World, p: Vec3, face: Vec2) -> Option<Self> {
        let pos = [20.0, 14.0, 9.0, 5.0].into_iter().find_map(|r| spot(w, p, face, r))?;
        Some(Goat { pos, mood: Mood::Follow, face: flat(p - pos).normalize_or(Vec2::Y), rise: 0.0, walk: 0.0, speed: 0.0, low: 0.0, lost: 0.0, bleat: 0.6, count: 0 })
    }

    pub fn follows(&self) -> bool {
        self.mood == Mood::Follow
    }

    /// Nah genug, um ihr Salz hinzuhalten?
    pub fn reach(&self, p: Vec3) -> bool {
        self.follows() && flat(self.pos - p).length() < 3.0 && (self.pos.y - p.y).abs() < 1.6
    }

    pub fn hop(&mut self) {
        self.rise = self.rise.max(4.2);
    }

    /// Bewegt die Ziege; true, wenn sie gerade meckert. `calm`: Die Figur steht oder geht am Boden.
    pub fn update(&mut self, w: &World, t: &Things, p: Vec3, face: Vec2, calm: bool, dt: f32) -> bool {
        let to = flat(p - self.pos);
        let far = to.length();
        let (dir, want, graze) = match &mut self.mood {
            Mood::Follow => (to.normalize_or(self.face), ((far - NEAR) * 2.4).clamp(0.0, FAST), false),
            Mood::Lick(k) => {
                *k += dt;
                if *k >= LICK {
                    self.mood = Mood::Free(0.0);
                }
                (to.normalize_or(self.face), 0.0, true)
            }
            Mood::Free(k) => {
                *k += dt;
                // Erst fröhlich davon, dann grasend umher
                let turn = unit(hash((*k / 4.0) as i32, 9, 71)) * 2.4 - 1.2;
                let rest = *k > 7.0 && (*k / 4.0) as i32 % 2 == 0;
                (Vec2::from_angle(turn).rotate(-to.normalize_or(-self.face)), if *k < 7.0 || (far < 14.0 && *k < 25.0) { 6.5 } else if rest { 0.0 } else { 1.1 }, rest)
            }
        };
        // Um Wasser, Schluchten und Wände herum
        let ok = |a: &f32| {
            let q = flat(self.pos) + Vec2::from_angle(*a).rotate(dir) * 0.7;
            let h = w.height(q.x, q.y);
            steps(h, self.pos.y)
        };
        let way = if want > 0.1 { [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6].into_iter().find(ok) } else { Some(0.0) };
        let was = self.pos;
        let want = if way.is_some() { want } else { 0.0 };
        self.speed += (want - self.speed) * (7.0 * dt).min(1.0);
        let head = Vec2::from_angle(way.unwrap_or(0.0)).rotate(dir);
        let a = self.face.angle_between(head);
        self.face = Vec2::from_angle(a.clamp(-7.0 * dt, 7.0 * dt)).rotate(self.face).normalize_or(Vec2::Y);
        if self.speed > 0.05 && ok(&dir.angle_between(self.face)) {
            self.pos.x += self.face.x * self.speed * dt;
            self.pos.z += self.face.y * self.speed * dt;
        }
        w.keep_out(&mut self.pos, 0.3);
        for s in &t.solids {
            s.push(&mut self.pos, 0.3);
        }
        if far < 1.0 && self.follows() {
            let q = flat(p) - to.normalize_or(Vec2::X);
            (self.pos.x, self.pos.z) = (q.x, q.y);
        }
        // Boden oder Kiste; mit Schwung geht es hinauf
        let h = w.height(self.pos.x, self.pos.z);
        let floor = t.support(self.pos + Vec3::Y * 1.25).map_or(h, |y| y.max(h));
        self.rise -= 20.0 * dt;
        self.pos.y += self.rise * dt;
        if self.pos.y <= floor {
            self.pos.y += (floor - self.pos.y).min(9.0 * dt).max(h - self.pos.y);
            self.rise = 0.0;
            self.count = self.count.wrapping_add(1);
            // Bocksprünge beim Rennen
            if self.speed > 5.0 && hash(self.count as i32, 3, 5).is_multiple_of(140) {
                self.hop();
            }
        }
        let gone = flat(self.pos - was).length();
        self.walk += gone * 5.2;
        self.low += (graze as u8 as f32 - self.low) * (5.0 * dt).min(1.0);
        // Abgehängt? Dann steht sie plötzlich wieder hinter einem.
        let stuck = far > NEAR + 1.5 && gone < 0.4 * dt;
        self.lost = if self.follows() && (stuck || far > 32.0) { self.lost + dt } else { (self.lost - dt).max(0.0) };
        if self.lost > 3.0 && far > 5.0 && calm && let Some(q) = [15.0, 7.0, 3.0].into_iter().find_map(|r| spot(w, p, face, r)) {
            (self.pos, self.lost, self.rise, self.bleat) = (q, 0.0, 0.0, 0.4);
        }
        self.bleat -= dt;
        let loud = self.bleat <= 0.0;
        if loud {
            self.bleat = 5.0 + 7.0 * unit(hash(self.count as i32, 1, 77));
        }
        loud && far < 26.0
    }

    /// Körperteile mit ihrer Lage.
    pub fn parts(&self) -> [(Item, Mat4); 6] {
        let swing = (self.speed / 5.0).min(1.0) * 0.65;
        let bob = (self.walk * 2.0).sin().abs() * 0.05 * swing;
        let base = Mat4::from_translation(self.pos + Vec3::Y * bob) * Mat4::from_rotation_y(yaw_of(self.face));
        let nod = 1.05 * self.low + 0.06 * (self.walk * 2.0).sin() * swing + if self.low > 0.5 { 0.08 * (self.lick() * 14.0).sin() } else { 0.0 };
        let leg = |x: f32, z: f32, phase: f32| (Item::GoatLeg, base * Mat4::from_translation(vec3(x, 0.50, z)) * Mat4::from_rotation_x((self.walk + phase).sin() * swing));
        [
            (Item::Goat, base),
            (Item::GoatHead, base * Mat4::from_translation(vec3(0.0, 0.80, 0.40)) * Mat4::from_rotation_x(nod)),
            leg(0.13, 0.30, 0.0),
            leg(-0.13, 0.30, std::f32::consts::PI),
            leg(0.13, -0.32, std::f32::consts::PI),
            leg(-0.13, -0.32, 0.0),
        ]
    }

    fn lick(&self) -> f32 {
        match self.mood {
            Mood::Lick(k) | Mood::Free(k) => k,
            Mood::Follow => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::inventory::Tool;
    use crate::player::{Input, State};
    use crate::sports::Offer;
    use crate::world::PropKind;

    fn run(g: &mut Game, secs: usize, dir: Vec2) {
        for i in 0..120 * secs {
            if i % 20 == 0 {
                g.stream(usize::MAX);
            }
            g.step_world(&Input { dir, ..Default::default() });
            if let Some(q) = &g.things.goat {
                assert!(q.pos.is_finite() && q.pos.y > g.world.height(q.pos.x, q.pos.z) - 0.02);
            }
        }
    }

    fn press(g: &mut Game) {
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
    }

    /// Schilf schneiden, spielen, verfolgt werden, Salz geben, Ruhe haben.
    #[test]
    fn goat_follows_the_flute_until_salted() {
        let mut met = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            // Nächstes Schilf, neben dem man stehen kann
            let mut reed = None;
            for r in 0..12 {
                for k in 0..12 {
                    let q = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_6) * r as f32 * 20.0;
                    g.player.pos = vec3(q.x, g.world.height(q.x, q.y).max(0.0), q.y);
                    g.stream(usize::MAX);
                    reed = reed.or_else(|| {
                        g.world.chunks.values().flat_map(|c| &c.props).filter(|f| f.kind == PropKind::Reed && f.pos.y > WATER - 0.45).find_map(|f| {
                            (0..8).map(|a| flat(f.pos) + Vec2::from_angle(a as f32 * 0.785) * 1.3).find(|q| g.world.height(q.x, q.y) > WATER + 0.05 && g.world.slope(q.x, q.y, 0.5).length() < 0.8).map(|q| (f.pos, q))
                        })
                    });
                    if reed.is_some() {
                        break;
                    }
                }
                if reed.is_some() {
                    break;
                }
            }
            let (at, q) = reed.unwrap_or_else(|| panic!("seed {seed}: kein Schilf"));
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.player.vel = Vec3::ZERO;
            g.player.enter(State::Ground);
            g.player.face = (flat(at) - q).normalize();
            g.stream(usize::MAX);
            g.step_world(&Input::default());
            assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Carve(..))), "seed {seed}: Schnitzen ohne Messer");
            g.sports.knife = true;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Carve(..))), "seed {seed}: Schilf nicht erreichbar");
            press(&mut g);
            run(&mut g, 3, Vec2::ZERO);
            assert!(g.sports.flute, "seed {seed}: keine Flöte");
            assert!(g.things.goat.is_none());
            g.sports.tool = Tool::Flute;
            // Die Flöte klingt auch neben Büschen und Blumen
            let garage = g.world.places().garage;
            let clear = (0..9).map(|k| garage.place(k as f32 * 1.5 - 6.0, -8.0)).find(|q| {
                g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
                g.stream(usize::MAX);
                (0..30).for_each(|_| g.step_world(&Input::default()));
                g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Use(Tool::Flute))
            });
            let clear = clear.unwrap_or_else(|| panic!("seed {seed}: kein Flötenspiel"));
            press(&mut g);
            run(&mut g, 9, Vec2::ZERO);
            let near = |g: &Game| g.things.goat.as_ref().map_or(f32::MAX, |q| flat(q.pos - g.player.pos).length());
            assert!(near(&g) < 4.0, "seed {seed}: Ziege {} m entfernt", near(&g));
            // Sie bleibt dran, auch über Stock und Stein
            for k in 0..4 {
                run(&mut g, 6, Vec2::from_angle(k as f32 * 1.3));
                run(&mut g, 9, Vec2::ZERO);
                assert!(g.things.goat.as_ref().is_some_and(|q| q.follows()));
                met += (near(&g) < 5.0) as u32;
            }
            // Weit weggezaubert: Sie taucht wieder auf
            g.player.pos = vec3(clear.x, g.world.height(clear.x, clear.y), clear.y);
            g.player.vel = Vec3::ZERO;
            g.player.enter(State::Ground);
            run(&mut g, 14, Vec2::ZERO);
            assert!(near(&g) < 3.0, "seed {seed}: Ziege abgehängt, {} m", near(&g));
            assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Feed)));
            g.sports.salt = 1;
            // Sie zappelt herum: ein paar Schritte warten, bis sie nah genug ist
            for _ in 0..600 {
                if g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Feed) {
                    break;
                }
                g.step_world(&Input::default());
            }
            let q = g.things.goat.as_ref().unwrap();
            assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Feed), "seed {seed}: Ziege bei {}, Figur bei {} {:?}", q.pos, g.player.pos, g.player.state);
            press(&mut g);
            run(&mut g, 30, Vec2::ZERO);
            assert_eq!(g.sports.salt, 0);
            assert!(near(&g) > 8.0 && g.things.goat.as_ref().is_none_or(|q| !q.follows()), "seed {seed}: Ziege bleibt trotz Salz, {} m", near(&g));
        }
        println!("{met} von 32 Mal direkt eingeholt");
        assert!(met >= 24);
    }

    /// Messer und Salz lassen sich finden, Salz bald, wenn die Ziege nervt.
    #[test]
    fn knife_and_salt_can_be_found() {
        for k in 0..6 {
            let mut s = crate::sports::Sports::default();
            s.haunted = true;
            let n = (1..99).find(|n| { s.extra(hash(*n, k, 5), Vec3::ZERO); s.knife && s.salt > 0 }).unwrap();
            assert!(n < 24 && !s.ski && !s.sled, "Welt {k}: {n} Stellen");
        }
    }
}
