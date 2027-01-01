//! Dosenturm auf einer Bank, zum Umschießen mit der selbst gebauten Zwille.

use crate::archery::sway;
use crate::drive::yaw_of;
use crate::player::Player;
use crate::relics::Solid;
use crate::things::{G, Hit, Stone, Things, flat};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

/// Bank: halbe Breite, Höhe, halbe Tiefe
pub const BENCH: Vec3 = vec3(0.62, 0.80, 0.20);
/// Dose: Halbmesser, Höhe
pub const TIN: (f32, f32) = (0.10, 0.26);
/// Dosen in der untersten Reihe
const ROWS: usize = 4;
const RANGE: f32 = 30.0;
const SPEED: f32 = 34.0;
/// So lange muss das Gummi mindestens gespannt sein.
pub const DRAW: f32 = 0.35;
/// Danach steht ein abgeräumter Turm wieder.
const AGAIN: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tumble {
    Stand,
    Fly,
    Rest,
}

pub struct Tin {
    /// Mitte der Dose
    pub pos: Vec3,
    pub rot: Quat,
    vel: Vec3,
    spin: Vec3,
    pub state: Tumble,
    row: usize,
    col: usize,
    /// Fiel durch einen Schuss mit der Zwille
    shot: bool,
}

pub struct Stall {
    pub spot: Vec3,
    /// Zeigt zu der Seite, von der man schießt
    pub n: Vec2,
    pub tins: Vec<Tin>,
    /// Zeit, seit alle liegen
    clear: f32,
    /// Mit der Zwille gefallen, noch nicht gewertet
    pub fresh: u32,
}

impl Stall {
    pub fn new(spot: Vec3, n: Vec2) -> Self {
        let mut s = Stall { spot, n, tins: Vec::new(), clear: 0.0, fresh: 0 };
        s.stack();
        s
    }

    fn stack(&mut self) {
        let frame = self.frame();
        self.tins.clear();
        for row in 0..ROWS {
            for col in 0..ROWS - row {
                let x = (col as f32 - (ROWS - row - 1) as f32 / 2.0) * (TIN.0 * 2.0 + 0.02);
                let at = vec3(x, BENCH.y + (row as f32 + 0.5) * (TIN.1 + 0.002), 0.0);
                let rot = Quat::from_rotation_y((row * 3 + col) as f32 * 1.3);
                self.tins.push(Tin { pos: frame.transform_point3(at), rot, vel: Vec3::ZERO, spin: Vec3::ZERO, state: Tumble::Stand, row, col, shot: false });
            }
        }
        self.clear = 0.0;
    }

    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.n)), self.spot)
    }

    pub fn solid(&self) -> Solid {
        Solid { mid: flat(self.spot), axis: vec2(self.n.y, -self.n.x), half: vec2(BENCH.x, BENCH.z), low: self.spot.y - 0.3, top: self.spot.y + BENCH.y, metal: false, roof: false }
    }

    pub fn standing(&self) -> usize {
        self.tins.iter().filter(|t| t.state == Tumble::Stand).count()
    }

    /// Etwas mit Halbmesser `r` fliegt von `a` nach `b`: Die erste Dose im Weg fliegt davon.
    pub fn knock(&mut self, a: Vec3, b: Vec3, vel: Vec3, r: f32, shot: bool) -> Option<Vec3> {
        if a.distance(self.spot) > 6.0 {
            return None;
        }
        let d = b - a;
        let along = |p: Vec3| ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let hit = |t: &&mut Tin| {
            let q = a + d * along(t.pos) - t.pos;
            t.state == Tumble::Stand && flat(q).length() < TIN.0 + r && q.y.abs() < TIN.1 / 2.0 + r
        };
        let t = self.tins.iter_mut().filter(|t| hit(t)).min_by(|p, q| along(p.pos).total_cmp(&along(q.pos)))?;
        let at = a + d * along(t.pos);
        let push = vel.clamp_length_max(26.0) * 0.28;
        t.fall(vec3(push.x, push.y.max(0.0) + 1.6, push.z) + (t.pos - at) * vec3(6.0, 2.0, 6.0), shot);
        self.fresh += shot as u32;
        Some(at)
    }

    /// Liefert die Stellen, an denen gerade eine Dose aufschlägt.
    pub fn update(&mut self, w: &World, p: Vec3, dt: f32) -> Vec<Vec3> {
        let mut clinks = Vec::new();
        if p.distance(self.spot) > 60.0 && self.standing() == self.tins.len() {
            return clinks;
        }
        // Ohne zwei Dosen darunter hält keine
        for row in 1..ROWS {
            for i in 0..self.tins.len() {
                let (r, c) = (self.tins[i].row, self.tins[i].col);
                if r != row || self.tins[i].state != Tumble::Stand {
                    continue;
                }
                let lost = |c: usize| self.tins.iter().find(|t| (t.row, t.col) == (row - 1, c) && t.state != Tumble::Stand).map(|t| t.shot);
                let (left, right) = (lost(c), lost(c + 1));
                if left.is_some() || right.is_some() {
                    let lean = right.is_some() as i32 as f32 - left.is_some() as i32 as f32;
                    let side = vec3(self.n.y, 0.0, -self.n.x) * lean * 0.7;
                    let shot = left == Some(true) || right == Some(true);
                    self.tins[i].fall(side - vec3(self.n.x, 0.0, self.n.y) * 0.4, shot);
                    self.fresh += shot as u32;
                }
            }
        }
        let (frame, spot) = (self.frame(), self.spot);
        let back = frame.inverse();
        for t in self.tins.iter_mut().filter(|t| t.state == Tumble::Fly) {
            t.vel.y -= G * dt;
            t.pos += t.vel * dt;
            t.rot = (Quat::from_scaled_axis(t.spin * dt) * t.rot).normalize();
            let l = back.transform_point3(t.pos);
            let on = l.x.abs() < BENCH.x && l.z.abs() < BENCH.z && l.y > BENCH.y - 0.12;
            let floor = if on { spot.y + BENCH.y } else { w.height(t.pos.x, t.pos.z) } + TIN.0;
            if t.pos.y < floor {
                t.pos.y = floor;
                if t.vel.y < -1.5 {
                    clinks.push(t.pos);
                }
                t.vel = vec3(t.vel.x * 0.7, -t.vel.y * 0.35, t.vel.z * 0.7);
                t.spin *= 0.6;
                if t.vel.length() < 0.6 {
                    // Bleibt auf der Seite liegen
                    let up = t.rot * Vec3::Y;
                    let lie = vec3(up.x, 0.0, up.z).normalize_or(Vec3::X);
                    t.rot = (Quat::from_rotation_arc(up, lie) * t.rot).normalize();
                    t.state = Tumble::Rest;
                }
            }
        }
        // Abgeräumt, oder niemand mehr da: wieder aufstellen
        let broken = self.standing() < self.tins.len();
        if self.standing() == 0 {
            self.clear += dt;
        }
        if broken && ((self.clear > AGAIN && flat(p - self.spot).length() > 1.6) || p.distance(self.spot) > 45.0) {
            self.stack();
        }
        // Wer auf die Bank steigt, wirft sie selbst um
        if flat(p - self.spot).length() < 0.9 && p.y > self.spot.y + 0.5 {
            let a = p + Vec3::Y * 0.5;
            self.knock(a - Vec3::Y * 0.4, a, vec3(0.0, 0.0, 0.1), 0.35, false);
        }
        clinks
    }
}

impl Tin {
    fn fall(&mut self, vel: Vec3, shot: bool) {
        self.state = Tumble::Fly;
        self.vel = vel;
        self.spin = vec3(vel.z, 1.0, -vel.x) * 2.5;
        self.shot = shot;
    }
}

/// Dose, auf die gezielt wird: die stehende, die der Mitte des Turms am nächsten ist.
pub fn target(p: &Player, things: &Things) -> Option<Vec3> {
    let s = things.stall.as_ref()?;
    let d = flat(s.spot - p.pos);
    if d.length() > RANGE || p.face.angle_between(d).abs() > 0.6 {
        return None;
    }
    let up = || s.tins.iter().filter(|t| t.state == Tumble::Stand).map(|t| t.pos);
    let mid = up().sum::<Vec3>() / up().count().max(1) as f32;
    up().min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)))
}

/// Wohin der Schuss nach `t` Sekunden Zielen ginge.
pub fn sight(p: &Player, things: &Things, t: f32) -> Vec3 {
    match target(p, things) {
        Some(q) => sway(q, p.face, q.distance(p.pos), t),
        None => sway(p.pos + vec3(p.face.x * 20.0, 1.2, p.face.y * 20.0), p.face, 20.0, t),
    }
}

impl Things {
    /// Schießt einen Kiesel so, dass er bei `to` ankommt.
    pub fn sling(&mut self, from: Vec3, to: Vec3) {
        let d = to - from;
        let time = (d.length() / SPEED).max(0.02);
        if self.stones.len() >= 40 {
            self.stones.remove(0);
        }
        self.stones.push(Stone { pos: from, vel: d / time + Vec3::Y * G * time / 2.0, life: 10.0, skips: 0, sling: true, size: 1.0 });
    }

    pub fn update_stall(&mut self, w: &World, p: Vec3, dt: f32) {
        if let Some(s) = &mut self.stall {
            self.hits.extend(s.update(w, p, dt).into_iter().map(|at| (at, Hit::Tin)));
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

    fn before(seed: u32, far: f32) -> Game {
        let mut g = Game::new(seed);
        let s = g.things.stall.as_ref().unwrap_or_else(|| panic!("Welt {seed} ohne Dosenturm"));
        let (n, q) = (s.n, flat(s.spot) + s.n * far);
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.player.face = -n;
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        g.things.balls.clear();
        g.things.crates.clear();
        g.things.cows.clear();
        (0..20).for_each(|_| g.step_world(&Input::default()));
        g
    }

    /// Mit der Zwille lässt sich der Turm abräumen; danach steht er wieder da.
    #[test]
    fn sling_clears_the_tower() {
        for seed in 0..12 {
            let mut g = before(seed, 6.5);
            assert_eq!(g.things.stall.as_ref().unwrap().standing(), 10, "steht nicht von selbst");
            (g.sports.sling, g.sports.tool) = (true, Tool::Sling);
            assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Use(Tool::Sling)), "Welt {seed}");
            let mut shots = 0;
            while g.things.stall.as_ref().unwrap().standing() > 0 && shots < 20 {
                for k in 0..120 * 8 {
                    let close = k > 60 && target(&g.player, &g.things).zip(g.sports.sight).is_some_and(|(a, b)| a.distance(b) < 0.08);
                    g.step_world(&Input { act: !close, ..Default::default() });
                    if close {
                        break;
                    }
                }
                shots += 1;
                (0..90).for_each(|_| g.step_world(&Input::default()));
            }
            println!("Welt {seed}: abgeräumt mit {shots} Schüssen, {} Punkte", g.sports.points);
            assert!((2..=10).contains(&shots) && g.sports.points == 40, "Welt {seed}: {shots} Schüsse, {} Punkte", g.sports.points);
            (0..120 * 8).for_each(|_| g.step_world(&Input::default()));
            assert_eq!(g.things.stall.as_ref().unwrap().standing(), 10);
        }
    }

    /// Geworfene Steine werfen Dosen um, zählen aber nicht.
    #[test]
    fn thrown_stones_do_not_score() {
        let mut g = before(3, 5.0);
        let at = g.things.stall.as_ref().unwrap().tins[1].pos;
        let from = g.player.pos + Vec3::Y * 1.2;
        let time = from.distance(at) / 20.0;
        g.things.toss(from, (at - from) / time + Vec3::Y * G * time / 2.0, 1.0);
        (0..240).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.stall.as_ref().unwrap().standing() < 10 && g.sports.points == 0);
    }
}
