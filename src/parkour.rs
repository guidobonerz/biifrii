//! Parkour: Salto vorwärts, rückwärts und seitwärts, Grätsche im Sprung und Abrollen aus großer Höhe.

use crate::game::Game;
use crate::park::judge_run;
use crate::player::{Gesture, Input, Player, State};
use crate::sports::Noise;
use crate::things::Things;
use crate::world::World;
use macroquad::math::{Mat3, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Front,
    Back,
    Side,
}

/// Was die Figur aus vollem Lauf gerade zeigt.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Flow {
    /// Laufende Drehung und wie weit sie ist
    pub turn: Option<Move>,
    pub spun: f32,
    /// Rollt über den Boden ab (0..1, weich eingeblendet)
    pub low: f32,
    /// Grätscht gerade, und wie lange schon in diesem Sprung
    pub split: bool,
    long: f32,
    /// Aus vollem Lauf abgesprungen; welches Bein vorn ist, wechselt von Sprung zu Sprung
    pub leap: bool,
    pub left: bool,
    /// Stützt sich über ein Hindernis
    pub vault: f32,
    /// Fertige Saltos in diesem Sprung: vorwärts, rückwärts, seitwärts
    flips: [u32; 3],
    /// Gerade gelandet: Saltos und Grätsche
    pub done: Option<([u32; 3], bool)>,
    /// Gelungene Sprünge in Folge und Zeit am Boden seitdem
    streak: u32,
    rest: f32,
    keys: [bool; 2],
}

/// Ab diesem Tempo geht es los.
const FAST: f32 = 4.5;
/// So schnell dreht es sich in der Luft und beim Abrollen.
const SPIN: f32 = 11.5;
const QUICK: f32 = 17.0;
const TUMBLE: f32 = 11.0;
/// Aus dieser Höhe federt man nicht mehr ab, sondern rollt.
const HIGH: f32 = 3.4;

/// Zeit bis zur Landung, vorsichtig geschätzt.
fn left(p: &Player, w: &World, t: &Things) -> f32 {
    let (x, z) = (p.pos.x + p.vel.x * 0.25, p.pos.z + p.vel.z * 0.25);
    let floor = |x: f32, z: f32| w.height(x, z).max(w.water(x, z) - 0.5).max(t.support(vec3(x, p.pos.y, z)).unwrap_or(f32::MIN));
    let high = (p.pos.y - floor(x, z).max(floor(p.pos.x, p.pos.z))).max(0.0);
    (p.vel.y + (p.vel.y * p.vel.y + 2.0 * 24.0 * high).sqrt()) / 24.0
}

/// Vor der Bewegung: Tasten in der Luft. Liefert, ob die Sprungtaste verbraucht ist.
pub fn start(p: &mut Player, w: &World, t: &Things, i: &Input, dt: f32) -> bool {
    let now = [i.act && !i.toss && !i.shoot, i.dig];
    let hit = [now[0] && !p.flow.keys[0], now[1] && !p.flow.keys[1]];
    p.flow.keys = now;
    p.flow.split = false;
    if p.state != State::Air || !p.flow.leap || p.bounce {
        return false;
    }
    let time = left(p, w, t);
    // Drachen fliegen, statt Salti zu schlagen
    let free = !p.magic(crate::fungus::Magic::Dragon) && p.flow.turn.is_none() && p.gesture == Gesture::None && p.anim > 0.05;
    let tap = i.jump && p.flight <= 0.0 && p.roll == 0.0 && p.turns == 0;
    let want = if tap { Some(Move::Front) } else if hit[0] { Some(Move::Back) } else if hit[1] { Some(Move::Side) } else { None };
    if free && time > 0.36 && want.is_some() {
        (p.flow.turn, p.flow.spun) = (want, 0.0);
        return tap;
    }
    // Vor dem Aufkommen gehen die Beine von selbst wieder zusammen
    p.flow.split = free && i.dive && time > 0.12;
    p.flow.long += if p.flow.split { dt } else { 0.0 };
    false
}

/// Nach der Bewegung: drehen, landen, abrollen.
pub fn turn(p: &mut Player, was: State, w: &World, t: &Things, dt: f32) {
    if p.bounce || p.bird || !matches!(p.state, State::Ground | State::Air) {
        p.flow = Flow { left: p.flow.left, keys: p.flow.keys, ..Flow::default() };
        return;
    }
    let speed = p.speed();
    if p.state == State::Air && was != State::Air {
        let q = &mut p.flow;
        (q.leap, q.left) = (speed > FAST, !q.left);
        (q.flips, q.long) = ([0; 3], 0.0);
    }
    if p.state == State::Ground && was == State::Air {
        // Wer fast herum ist, steht; sonst endet die Drehung als Rolle am Boden
        let fell = p.apex - p.pos.y;
        let q = &mut p.flow;
        if q.turn.is_some() && q.spun > TAU - 1.3 {
            q.flips[q.turn.unwrap() as usize] += 1;
            q.turn = None;
        } else if q.turn.is_none() && fell > HIGH && speed > FAST && !p.skates {
            (q.turn, q.spun) = (Some(Move::Front), 0.0);
        }
        let split = q.long > 0.18;
        if q.flips != [0; 3] || split {
            q.streak += 1;
            q.done = Some((q.flips, split));
        }
        (q.flips, q.long, q.leap, q.rest) = ([0; 3], 0.0, false, 0.0);
        if q.turn.is_some() {
            p.land_t = 0.0;
        }
    }
    let ground = p.state == State::Ground;
    if let Some(m) = p.flow.turn {
        let rest = TAU - p.flow.spun;
        // Wird die Zeit knapp, dreht es sich etwas schneller
        let rate = if ground { TUMBLE } else { (rest / (left(p, w, t) - 0.06).max(0.01)).clamp(SPIN, QUICK) };
        p.flow.spun += rate * dt;
        if p.flow.spun >= TAU {
            if !ground {
                p.flow.flips[m as usize] += 1;
            }
            (p.flow.turn, p.flow.spun) = (None, 0.0);
        }
    }
    // Knapp über Kiste oder Mauer: Hände aufsetzen, Beine hindurch
    let over = p.state == State::Air && p.flow.leap && p.flow.turn.is_none() && {
        let at = p.pos + vec3(p.vel.x, 0.0, p.vel.z) * 0.05;
        t.support(at).is_some_and(|y| y > w.height(at.x, at.z) + 0.5 && (-0.1..1.1).contains(&(p.pos.y - y)))
    };
    let q = &mut p.flow;
    q.vault += (over as i32 as f32 - q.vault) * (16.0 * dt).min(1.0);
    q.low = if ground && q.turn.is_some() { (q.low + dt / 0.08).min(1.0) } else { (q.low - dt / 0.08).max(0.0) };
    if ground && q.turn.is_none() {
        q.rest += dt;
        if q.rest > 1.5 || speed < 1.0 {
            q.streak = 0;
        }
    }
}

impl Flow {
    /// Drehung um die Körpermitte
    pub fn flip(&self) -> Mat3 {
        match self.turn {
            None => Mat3::IDENTITY,
            Some(Move::Front) => Mat3::from_rotation_x(self.spun),
            Some(Move::Back) => Mat3::from_rotation_x(-self.spun),
            Some(Move::Side) => Mat3::from_rotation_z(if self.left { self.spun } else { -self.spun }),
        }
    }

    /// Eng gehockt, solange noch ein gutes Stück fehlt
    pub fn tucked(&self) -> bool {
        self.turn.is_some() && self.spun < TAU - 1.1
    }
}

/// Punkte, Meldung, Staub.
pub fn update(g: &mut Game) {
    if let Some((flips, split)) = g.player.flow.done.take() {
        let (name, points) = judge_run(flips, split);
        // Ohne Pause hintereinander gibt es bis zu fünf Punkte dazu
        let points = points + g.player.flow.streak.saturating_sub(1).min(5);
        g.sports.points += points;
        g.sports.flips += flips.iter().sum::<u32>();
        g.sports.message = Some((format!("{name}! +{points}"), 1.6));
        g.sports.noises.push(Noise::Pop);
    }
    let p = &g.player;
    if p.state == State::Ground && p.flow.turn.is_some() && g.tick % 6 == 0 {
        g.burst(3, p.pos + vec3(0.0, 0.1, 0.0), 1.0, 0.9, crate::game::Bits::Dust);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hero::Hero;
    use crate::things::flat;
    use macroquad::math::{Vec2, Vec3, vec2};

    /// Ebene Strecke am Start, auf der man in eine Richtung rennen kann
    fn running(seed: u32) -> (Game, Input) {
        let mut g = Game::new(seed);
        g.stream(usize::MAX);
        let open = |g: &Game, at: Vec2, d: Vec2| {
            let h = g.world.height(at.x, at.y);
            (0..50).all(|k| {
                let q = at + d * k as f32 * 0.6;
                (g.world.height(q.x, q.y) - h).abs() < 0.5 && g.world.height(q.x, q.y) > 0.6 && g.world.tree_near(vec3(q.x, h, q.y), d).is_none() && g.things.support(vec3(q.x, h + 1.0, q.y)).is_none()
            })
        };
        let (at, d) = (0..4000).map(|k| (Vec2::from_angle(k as f32 * 2.4) * (k as f32).sqrt() * 0.9, Vec2::from_angle(k as f32 * 0.7))).find(|(at, d)| open(&g, *at, *d)).expect("keine ebene Strecke");
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel, g.player.face) = (vec3(at.x, g.world.height(at.x, at.y), at.y), Vec3::ZERO, d);
        g.stream(usize::MAX);
        g.things.cows.clear();
        let run = Input { dir: d, run: true, jump_held: true, ..Default::default() };
        (0..70).for_each(|_| g.step_world(&run));
        assert!(g.player.speed() > 7.0 && g.player.state == State::Ground, "kein Anlauf: {}", g.player.speed());
        (g, run)
    }

    fn jump(g: &mut Game, run: Input, key: Input, held: i32) -> (u32, String, bool) {
        (g.sports.points, g.sports.message, g.player.flow.streak) = (0, None, 0);
        g.step_world(&Input { jump: true, ..run });
        assert!(g.player.state == State::Air && g.player.flow.leap);
        (0..14).for_each(|_| g.step_world(&run));
        (0..held).for_each(|_| g.step_world(&key));
        let mut rolled = false;
        for _ in 0..200 {
            if g.player.state == State::Ground {
                break;
            }
            g.step_world(&run);
        }
        let said = (g.sports.points, g.sports.message.clone().map(|m| m.0).unwrap_or_default());
        for _ in 0..90 {
            rolled |= g.player.state == State::Ground && g.player.flow.turn.is_some();
            g.step_world(&run);
        }
        assert!(g.player.flow.turn.is_none() && g.player.flow.low == 0.0, "dreht sich weiter");
        (said.0, said.1, rolled)
    }

    /// Aus dem Lauf gelingt jeder Salto im normalen Sprung, auch die Grätsche; ohne Taste ist es nur ein Sprung.
    #[test]
    fn flips_while_running() {
        let keys: [(fn(&mut Input), i32, u32, &str); 5] = [
            (|i| i.jump = true, 1, 3, "SALTO! +3"),
            (|i| i.act = true, 8, 4, "RÜCKWÄRTSSALTO! +4"),
            (|i| i.dig = true, 8, 4, "SEITWÄRTSSALTO! +4"),
            (|i| i.dive = true, 50, 2, "GRÄTSCHE! +2"),
            (|_| {}, 1, 0, ""),
        ];
        for (set, held, points, name) in keys {
            let (mut g, run) = running(1);
            let mut key = run;
            set(&mut key);
            assert_eq!(jump(&mut g, run, key, held), (points, name.to_string(), false));
            assert!(g.player.speed() > 7.0, "{name}: aus dem Lauf gekommen");
        }
    }

    /// Im Stand gibt es keinen Salto, und aus großer Höhe wird abgerollt, ohne im Boden zu verschwinden oder zu schweben.
    #[test]
    fn rolls_after_a_deep_fall() {
        let (mut g, run) = running(1);
        g.player.vel = Vec3::ZERO;
        g.step_world(&Input { jump: true, jump_held: true, ..Default::default() });
        (0..14).for_each(|_| g.step_world(&Input { jump_held: true, ..Default::default() }));
        g.step_world(&Input { jump: true, jump_held: true, ..Default::default() });
        assert!(g.player.flow.turn.is_none());

        let (mut g, _) = running(1);
        g.step_world(&Input { jump: true, ..run });
        g.player.pos.y += 3.0;
        let mut hero = Hero::load();
        let (mut rolled, mut time) = (0, 0.0);
        for _ in 0..260 {
            g.step_world(&run);
            time += 1.0 / 120.0;
            hero.update(&g.player, false, time);
            if g.player.state == State::Ground && g.player.flow.turn.is_some() {
                rolled += 1;
                if g.player.flow.low >= 1.0 {
                    let low = hero.build(&g.player, Vec3::ZERO).0.iter().map(|q| q.0.y).fold(f32::MAX, f32::min);
                    assert!((low - g.player.pos.y).abs() < 0.03, "{low} statt {}", g.player.pos.y);
                }
            }
        }
        assert!((40..100).contains(&rolled), "{rolled} Schritte gerollt");
        assert!(g.player.flow.turn.is_none() && g.player.speed() > 7.0);
        assert!(flat(g.player.pos).is_finite() && vec2(g.player.vel.x, g.player.vel.z).length() > 7.0);
    }
}
