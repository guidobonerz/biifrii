//! Matsch und Mist: Schlammlöcher, Schlammbälle, Kuhfladen und Böller.

use crate::models::Model;
use crate::things::{Fill, Pellet, Things, flat};
use crate::world::{World, hash, unit};
use macroquad::math::{Vec2, Vec3, vec3};

/// Halbmesser eines Schlammlochs.
pub const PIT: f32 = 1.9;
/// So viele Schlammbälle passen in die Hände, so viele kommen je Griff dazu.
pub const BALLS: (u32, u32) = (10, 5);
/// So lange brennt die Lunte, so weit spritzt es.
pub const FUSE: f32 = 1.8;
pub const SPRAY: f32 = 2.8;
const PATS: usize = 40;

/// Kuhfladen; mit Restzeit, wenn ein brennender Böller darin steckt.
pub struct Pat {
    pub pos: Vec3,
    pub fuse: Option<f32>,
}

/// Mitten im Schlammloch: hier kann man sich wälzen.
pub fn wallow(t: &Things, p: Vec3) -> Option<Vec3> {
    t.puddles.iter().copied().find(|q| flat(*q - p).length() < PIT - 0.55 && (q.y - p.y).abs() < 0.8)
}

/// Am Rand: hier kommt man mit den Händen heran.
pub fn rim(t: &Things, p: Vec3) -> Option<Vec3> {
    t.puddles.iter().copied().find(|q| flat(*q - p).length() < PIT + 0.7 && (q.y - p.y).abs() < 0.8)
}

/// Schlammfläche, die dem Boden folgt; Ursprung in der Mitte.
pub fn puddle(w: &World, at: Vec3) -> Model {
    crate::models::puddle(PIT, hash(at.x as i32, at.z as i32, 17) as i32 & 0xff, &|x, z| w.height(at.x + x, at.z + z) - at.y)
}

impl Things {
    /// Fladen vor der Figur, in dem noch kein Böller steckt.
    pub fn pat_near(&self, p: Vec3, face: Vec2) -> Option<usize> {
        let near = |q: &Pat| flat(q.pos - p).length();
        let ok = |q: &Pat| q.fuse.is_none() && near(q) < 1.6 && (q.pos.y - p.y).abs() < 0.8 && face.dot(flat(q.pos - p)) > -0.3;
        self.pats.iter().enumerate().filter(|(_, q)| ok(q)).min_by(|a, b| near(a.1).total_cmp(&near(b.1))).map(|(i, _)| i)
    }

    pub fn drop_pat(&mut self, w: &World, at: Vec2) {
        if self.pats.len() >= PATS {
            // Den ältesten, in dem gerade nichts brennt
            let old = self.pats.iter().position(|q| q.fuse.is_none()).unwrap_or(0);
            self.pats.remove(old);
        }
        self.pats.push(Pat { pos: vec3(at.x, w.height(at.x, at.y), at.y), fuse: None });
    }

    /// Lunten brennen herunter; liefert, wo es gerade knallt. Der Mist fliegt in alle Richtungen.
    pub fn update_pats(&mut self, dt: f32) -> Vec<Vec3> {
        let mut bangs = Vec::new();
        self.pats.retain_mut(|q| {
            let Some(t) = &mut q.fuse else { return true };
            *t -= dt;
            if *t <= 0.0 {
                bangs.push(q.pos);
            }
            *t > 0.0
        });
        for at in &bangs {
            for k in 0..18 {
                let h = hash(k, (at.x * 10.0) as i32, 71);
                let d = Vec2::from_angle((k as f32 + unit(h)) / 18.0 * std::f32::consts::TAU) * (1.5 + 5.0 * unit(h >> 5));
                self.pellets.push(Pellet { pos: *at + Vec3::Y * 0.25, vel: vec3(d.x, 4.0 + 5.0 * unit(h >> 9), d.y), color: 0, life: 4.0, fill: Fill::Mud, size: 1.0 });
            }
            self.cows.iter_mut().filter(|c| (c.pos - *at).length() < 14.0).for_each(|c| c.flee());
        }
        bangs
    }

    pub fn fling_mud(&mut self, pos: Vec3, vel: Vec3) {
        if self.pellets.len() < 60 {
            self.pellets.push(Pellet { pos, vel, color: 0, life: 6.0, fill: Fill::Mud, size: 1.0 });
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
    use crate::world::WATER;
    use macroquad::math::vec2;

    fn hold(g: &mut Game, steps: i32, act: bool) {
        (0..steps).for_each(|_| g.step_world(&Input { act, ..Default::default() }));
    }

    fn near(g: &Game) -> Vec3 {
        *g.things.puddles.iter().min_by(|a, b| flat(**a).length().total_cmp(&flat(**b).length())).expect("Schlammloch")
    }

    fn put(g: &mut Game, x: f32, z: f32, face: Vec2) {
        g.player.pos = vec3(x, g.world.height(x, z), z);
        g.player.vel = Vec3::ZERO;
        g.player.face = face;
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        hold(g, 10, false);
    }

    /// In jeder Welt liegt nahe dem Start ein Schlammloch: wälzen, dreckig sein, im See wieder sauber werden.
    #[test]
    fn wallowing_makes_dirty_and_water_clean() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let q = near(&g);
            assert!(flat(q).length() < 62.0 && q.y > WATER);
            put(&mut g, q.x + 0.5, q.z, vec2(0.0, -1.0));
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Wallow(_))), "Welt {seed}: {:?} {} {q} {:?}", g.player.state, g.player.pos, g.sports.offer(&g.player, &g.things, &g.world));
            hold(&mut g, 3, true);
            hold(&mut g, 200, false);
            assert!(g.player.lie > 0.9 && g.player.muddy);
            hold(&mut g, 420, false);
            assert!(g.player.lie == 0.0 && g.player.spin == 0.0 && g.player.muddy && g.sports.points == 10);
            assert!(flat(g.player.pos - q).length() < 3.0);
            let b = g.world.places().tower.place(0.0, 10.0);
            g.player.pos = vec3(b.x, -1.15, b.y);
            g.player.enter(State::Swim);
            hold(&mut g, 5, false);
            assert!(!g.player.muddy);
        }
    }

    /// Schlamm aufnehmen, werfen; er klebt am Boden und wird weniger.
    #[test]
    fn mud_can_be_thrown() {
        let mut g = Game::new(4);
        let q = near(&g);
        put(&mut g, q.x, q.z + PIT + 0.2, vec2(0.0, -1.0));
        assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Scoop(_))));
        hold(&mut g, 3, true);
        hold(&mut g, 200, false);
        assert_eq!((g.sports.mud, g.sports.tool), (BALLS.1, Tool::Mud));
        for n in 1..=BALLS.1 {
            hold(&mut g, 3, true);
            hold(&mut g, 200, false);
            assert_eq!(g.sports.mud, BALLS.1 - n);
        }
        assert!(g.sports.tool == Tool::Hands);
        let decals = g.things.paint.len() + g.things.balls.iter().map(|b| b.paint.len()).sum::<usize>() + g.things.crates.iter().map(|b| b.paint.len()).sum::<usize>();
        assert!(decals >= 4, "nur {decals} Flecken");
    }

    /// Kühe lassen auf Dauer Fladen fallen; gesprengt wird nur mit Böller und Zündhölzern.
    #[test]
    fn pats_are_dropped_and_blown_up() {
        let mut g = Game::new(2);
        g.things.cows.clear();
        g.things.cows.push(crate::cow::Cow::new(vec3(0.0, g.world.height(0.0, 12.0), 12.0)));
        hold(&mut g, 120 * 100, false);
        let n = g.things.pats.len();
        assert!((1..8).contains(&n), "{n} Fladen nach 100 Sekunden");
        g.things.cows.clear();
        let q = g.things.pats[0].pos;
        put(&mut g, q.x, q.z + 0.8, vec2(0.0, -1.0));
        let bang = |g: &Game| g.sports.choices(&g.player, &g.things, &g.world).iter().any(|o| matches!(o, Offer::Bang(_)));
        assert!(!bang(&g));
        g.sports.bangers = 1;
        assert!(!bang(&g), "ohne Zündhölzer");
        g.sports.matches = 2;
        assert!(bang(&g));
        g.sports.tool = Tool::Banger;
        let before = g.sports.points;
        hold(&mut g, 3, true);
        hold(&mut g, 90, false);
        assert!(g.things.pats.iter().any(|p| p.fuse.is_some()));
        assert_eq!((g.sports.bangers, g.sports.matches), (0, 1));
        // Stehen geblieben: Es spritzt
        hold(&mut g, 400, false);
        assert!(g.player.muddy && g.things.pats.len() == n - 1 && g.sports.points == before + 10);
        assert!(!g.things.paint.is_empty());
    }

    /// Böller und Zündhölzer findet man auch am Tag, wenn man Büsche durchsucht.
    #[test]
    fn bangers_and_matches_can_be_found_by_day() {
        for seed in 0..5 {
            let mut g = Game::new(seed);
            let mut n = 0;
            'far: for k in 0..12 {
                let c = Vec2::from_angle(k as f32 * 0.9) * (40.0 + 12.0 * k as f32);
                g.player.pos = vec3(c.x, g.world.height(c.x, c.y), c.y);
                g.stream(usize::MAX);
                // Die nächsten Büsche, damit nicht dieselben mehrmals an die Reihe kommen
                let mut bushes: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == crate::world::PropKind::Bush).map(|p| p.pos).collect();
                bushes.sort_by(|a, b| flat(*a).distance(c).total_cmp(&flat(*b).distance(c)));
                bushes.truncate(25);
                for b in bushes {
                    put(&mut g, b.x, b.z + 1.1, vec2(0.0, -1.0));
                    g.sports.tool = Tool::Hands;
                    if !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Search(..))) {
                        continue;
                    }
                    n += 1;
                    hold(&mut g, 3, true);
                    hold(&mut g, 150, false);
                    if g.sports.bangers > 0 && g.sports.matches > 0 {
                        break 'far;
                    }
                }
            }
            println!("Welt {seed}: Böller und Zündhölzer nach {n} Büschen");
            assert!(g.sports.bangers > 0 && g.sports.matches > 0 && n < 80);
        }
    }
}
