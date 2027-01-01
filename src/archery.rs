//! Bogenschießen: Zielscheiben an den Mauern der Ruinen, Pfeile, Zielen.

use crate::drive::yaw_of;
use crate::paint::On;
use crate::player::Player;
use crate::relics::THICK;
use crate::things::{G, Things, flat};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

pub const RADIUS: f32 = 0.52;
/// So weit reicht die Zielhilfe.
const RANGE: f32 = 45.0;
const SPEED: f32 = 32.0;
/// So lange muss die Sehne mindestens gespannt sein.
pub const DRAW: f32 = 0.35;
/// Ringe: Abstand zur Mitte und Punkte
pub const RINGS: [(f32, u32); 3] = [(0.13, 15), (0.31, 10), (RADIUS, 5)];

pub struct Target {
    pub pos: Vec3,
    /// Von der Mauer weg
    pub n: Vec2,
    /// Mauer, an der sie hängt
    pub wall: usize,
}

pub struct Shaft {
    /// Pfeilspitze
    pub pos: Vec3,
    pub vel: Vec3,
    /// Steckt fest; bei beweglichen Dingen verschwindet er nach dieser Zeit
    pub stuck: Option<f32>,
    /// Steckt in dieser Mauer, die da so viele Schläge hatte
    wall: Option<(usize, u32)>,
    from: Vec3,
}

/// Treffer auf einer Scheibe: Abstand zur Mitte, Schussweite.
pub type Score = (f32, f32);

impl Target {
    pub fn on(wall: Vec3, n: Vec2, high: f32, index: usize) -> Self {
        let q = n * (THICK + 0.05);
        Target { pos: wall + vec3(q.x, (high - 0.62).min(1.35), q.y), n, wall: index }
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.n)), self.pos)
    }

    /// Schnitt der Strecke mit der Scheibe: Anteil und Abstand zur Mitte.
    fn hit(&self, a: Vec3, b: Vec3) -> Option<(f32, f32)> {
        let n = vec3(self.n.x, 0.0, self.n.y);
        let (p, q) = ((a - self.pos).dot(n) - 0.06, (b - self.pos).dot(n) - 0.06);
        if p < 0.0 || q >= 0.0 {
            return None;
        }
        let t = p / (p - q);
        let d = (a.lerp(b, t) - self.pos - n * 0.06).length();
        (d < RADIUS).then_some((t, d))
    }
}

/// Scheibe vor der Figur, am liebsten genau in Blickrichtung.
pub fn target<'a>(p: &Player, things: &'a Things) -> Option<&'a Target> {
    let off = |t: &Target| p.face.angle_between(flat(t.pos - p.pos)).abs();
    let near = things.targets.iter().filter(|t| t.pos.distance(p.pos) < RANGE && t.n.dot(flat(p.pos - t.pos)) > 1.0 && (off(t) < 0.6));
    near.min_by(|a, b| (off(a) + a.pos.distance(p.pos) * 0.01).total_cmp(&(off(b) + b.pos.distance(p.pos) * 0.01)))
}

/// Wohin der Schuss nach `t` Sekunden Zielen ginge. Die Hand schwankt, erst stark, dann ruhiger.
pub fn sight(p: &Player, things: &Things, t: f32) -> Vec3 {
    let side = |d: Vec2| vec3(d.y, 0.0, -d.x);
    let (at, far, u) = match target(p, things) {
        Some(q) => (q.pos, q.pos.distance(p.pos), side(q.n)),
        None => (p.pos + vec3(p.face.x * 30.0, 1.5, p.face.y * 30.0), 30.0, side(p.face)),
    };
    wobble(at, u, far, t)
}

/// Dasselbe Schwanken quer zur Blickrichtung `face`, für die Zwille.
pub fn sway(at: Vec3, face: Vec2, far: f32, t: f32) -> Vec3 {
    wobble(at, vec3(face.y, 0.0, -face.x), far, t)
}

fn wobble(at: Vec3, u: Vec3, far: f32, t: f32) -> Vec3 {
    let r = (0.95 * (-2.4 * t).exp() + 0.20) * (0.7 + far / 30.0);
    at + u * (t * 3.1).sin() * r + Vec3::Y * (t * 2.3 + 0.9).sin() * r * 0.8
}

impl Things {
    /// Schießt einen Pfeil so, dass er bei `to` ankommt.
    pub fn loose(&mut self, from: Vec3, to: Vec3) {
        let d = to - from;
        let time = (d.length() / SPEED).max(0.02);
        if self.shafts.len() >= 40 {
            self.shafts.remove(0);
        }
        self.shafts.push(Shaft { pos: from, vel: d / time + Vec3::Y * G * time / 2.0, stuck: None, wall: None, from });
    }

    pub fn update_shafts(&mut self, w: &World, dt: f32) {
        // Fällt die Mauer, fällt auch die Scheibe
        let walls = &self.walls;
        let mut lost = Vec::new();
        self.targets.retain(|t| {
            let keep = walls[t.wall].hits == 0;
            if !keep {
                lost.push(t.frame());
            }
            keep
        });
        for f in lost {
            for (x, y) in [(-0.25, -0.2), (0.25, -0.2), (-0.2, 0.25), (0.25, 0.2)] {
                self.shatter(f.transform_point3(vec3(x, y, 0.0)), vec3(0.18, 0.18, 0.05), f.to_scale_rotation_translation().1, f.transform_point3(vec3(0.0, 0.0, -1.0)), true);
            }
        }
        let mut shafts = std::mem::take(&mut self.shafts);
        shafts.retain_mut(|s| {
            if let Some(t) = &mut s.stuck {
                *t -= dt;
                return *t > 0.0 && s.wall.is_none_or(|(i, hits)| self.walls[i].hits == hits);
            }
            let to = s.pos + s.vel * dt - Vec3::Y * G * dt * dt / 2.0;
            let d = to - s.pos;
            let disc = self.targets.iter().filter_map(|t| t.hit(s.pos, to).map(|h| (h, t.wall))).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
            if let Some(at) = self.stall.as_mut().and_then(|q| q.knock(s.pos, to, s.vel, 0.02, false)) {
                self.hits.push((at, crate::things::Hit::Tin));
            }
            let other = self.trace(w, s.pos, to, None);
            if let Some(((t, off), i)) = disc && other.as_ref().is_none_or(|c| c.at.distance(s.pos) >= t * d.length() - 1e-3) {
                s.pos += d * t;
                s.stuck = Some(f32::MAX);
                s.wall = Some((i, self.walls[i].hits));
                self.scores.push((off, flat(s.pos - s.from).length()));
                return true;
            }
            if let Some(c) = other {
                if c.on == On::Ground && c.at.y < w.water(c.at.x, c.at.z) {
                    return false;
                }
                s.pos = c.at;
                s.stuck = Some(match c.on {
                    On::Ground | On::Build | On::Board | On::Wall(_) | On::Plant(_) => f32::MAX,
                    _ => 1.5,
                });
                s.wall = if let On::Wall(i) = c.on { Some((i, self.walls[i].hits)) } else { None };
                self.thuds.push(c.at);
                return true;
            }
            if to.y < w.water(to.x, to.z) && s.pos.y >= w.water(to.x, to.z) {
                self.hits.push((vec3(to.x, w.water(to.x, to.z), to.z), crate::things::Hit::Water));
                return false;
            }
            s.pos = to;
            s.vel.y -= G * dt;
            s.pos.distance(s.from) < 160.0
        });
        self.shafts = shafts;
    }
}

impl Shaft {
    /// Lage des Pfeils, Spitze nach +Z; steckt ein Stück drin.
    pub fn frame(&self) -> Mat4 {
        let d = self.vel.normalize_or(Vec3::Z);
        let deep = if self.stuck.is_some() { 0.10 } else { 0.0 };
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(flat(d).normalize_or(vec2(0.0, 1.0)))) * Quat::from_rotation_x(-d.y.clamp(-1.0, 1.0).asin()), self.pos + d * deep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WATER;
    use crate::game::Game;
    use crate::inventory::Tool;
    use crate::player::{Input, State};
    use crate::sports::Offer;

    /// Welt mit geladener Umgebung einiger Ruinen.
    fn ruins(seed: u32) -> Game {
        let mut g = Game::new(seed);
        for k in 0..9 {
            g.player.pos = vec3((k % 3 - 1) as f32 * 90.0, 20.0, (k / 3 - 1) as f32 * 90.0);
            g.stream(usize::MAX);
        }
        g
    }

    /// Scheiben hängen manchmal an Mauern; geduldiges Zielen trifft ins Schwarze.
    #[test]
    fn arrows_hit_the_targets() {
        let (mut walls, mut discs, mut shots, mut hits, mut gold) = (0, 0, 0, 0, 0);
        for seed in 0..6 {
            let mut g = ruins(seed);
            walls += g.things.walls.len();
            discs += g.things.targets.len();
            for i in 0..g.things.targets.len() {
                let (at, n) = (g.things.targets[i].pos, g.things.targets[i].n);
                for far in [4.0, 10.0] {
                    let q = flat(at) + n * far;
                    let h = g.world.height(q.x, q.y);
                    if h < WATER + 0.1 || (h - at.y + 1.3).abs() > 1.5 {
                        continue;
                    }
                    g.player.pos = vec3(q.x, h, q.y);
                    g.player.vel = Vec3::ZERO;
                    g.player.face = -n;
                    g.player.enter(State::Ground);
                    g.stream(usize::MAX);
                    (0..20).for_each(|_| g.step_world(&Input::default()));
                    g.sports.tool = Tool::Bow;
                    g.sports.bow = true;
                    if g.sports.offer(&g.player, &g.things, &g.world) != Some(Offer::Use(Tool::Bow)) || target(&g.player, &g.things).is_none_or(|t| t.pos != at) {
                        continue;
                    }
                    let before = g.sports.points;
                    // Spannen, warten, bis das Kreuz auf der Mitte steht, loslassen
                    for k in 0..120 * 8 {
                        let close = g.sports.sight.is_some_and(|s| s.distance(at) < 0.10);
                        g.step_world(&Input { act: k < 60 || !close, ..Default::default() });
                        if k > 60 && close {
                            break;
                        }
                    }
                    (0..120).for_each(|_| g.step_world(&Input::default()));
                    shots += 1;
                    hits += (g.sports.points > before) as u32;
                    gold += (g.sports.points == before + 15) as u32;
                }
            }
            // Eine Mauer mit Scheibe einreißen: Scheibe und Pfeile fallen mit
            if let Some(i) = g.things.targets.iter().map(|t| t.wall).find(|i| g.things.walls[*i].weak) {
                let at = g.things.walls[i].pos + Vec3::Y * 0.7;
                g.things.walls[i].strike(at);
                g.step_world(&Input::default());
                assert!(g.things.targets.iter().all(|t| t.wall != i));
            }
        }
        println!("{discs} Scheiben an {walls} Mauern, {hits} von {shots} getroffen, {gold} ins Schwarze");
        assert!(discs > 6 && discs * 4 < walls && shots >= 10);
        assert!(hits * 10 >= shots * 7 && gold * 10 >= shots * 6);
    }

    /// Pfeile ohne Ziel bleiben irgendwo stecken oder verschwinden.
    #[test]
    fn stray_arrows_come_to_rest() {
        let mut g = ruins(3);
        g.player.pos = vec3(0.0, g.world.height(0.0, 0.0), 0.0);
        for k in 0..60 {
            let d = Vec2::from_angle(k as f32 * 0.7);
            let a = g.player.pos + Vec3::Y * 1.3;
            g.things.loose(a, a + vec3(d.x * 20.0, (k % 7) as f32 - 2.0, d.y * 20.0));
        }
        (0..120 * 9).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.shafts.len() <= 40 && g.things.shafts.iter().all(|s| s.stuck.is_some() && s.pos.is_finite()));
    }
}
