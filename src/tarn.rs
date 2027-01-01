//! Bergsee über dem Wasserfall: Aus ihm läuft der Bach über den Fels und stürzt in die Tiefe.

use crate::world::{Spot, smooth};
use macroquad::math::{Vec2, vec2};

/// Mitte hinter der Felskante, Halbmesser der Wasserfläche, flaches Ufer und Auslauf ins Gelände
const BACK: f32 = 16.0;
const WIDE: f32 = 6.2;
const SHORE: f32 = 9.0;
pub const BLEND: f32 = 14.0;
const DEEP: f32 = 2.5;
/// Ufer über der Oberkante des Felsens, Wasserspiegel darunter
const BANK: f32 = 0.12;
const LEVEL: f32 = -0.14;
/// Hier kommt man aus der Höhle wieder ans Licht, trocken am Ufer.
pub const EXIT: Vec2 = vec2(7.9, BACK);

pub fn middle(s: &Spot) -> Vec2 {
    s.place(0.0, BACK)
}

/// Abstand von der Mitte; der Rand ist leicht gewellt.
fn far(l: Vec2) -> f32 {
    let d = l - vec2(0.0, BACK);
    let a = d.y.atan2(d.x);
    d.length() * (1.0 + 0.07 * (a * 3.0 + 0.6).sin() + 0.04 * (a * 5.0).cos())
}

/// Wie weit eine Schlucht hier zugeschüttet ist (0..1), damit sie das Ufer nicht anschneidet.
pub fn fill(s: &Spot, p: Vec2) -> f32 {
    let l = s.local(p);
    (1.0 - smooth(BLEND + 0.5, BLEND + 5.5, far(l))) * smooth(2.5, 6.7, l.y)
}

/// Höhe des Bodens bei `p`, wenn der See hier etwas ändert.
pub fn carve(s: &Spot, p: Vec2, h: f32) -> Option<f32> {
    let l = s.local(p);
    let r = far(l);
    let k = (1.0 - smooth(SHORE, BLEND, r)) * smooth(6.8, 8.4, l.y);
    if k <= 0.0 {
        return None;
    }
    // Am Auslauf ist das Ufer niedriger, darüber fließt der Bach
    let out = (1.0 - smooth(1.6, 3.0, l.x.abs())) * (1.0 - smooth(10.5, 12.5, l.y));
    let bank = s.top + BANK - 0.19 * out;
    Some(h + (bank - DEEP * (1.0 - smooth(WIDE - 3.0, WIDE + 0.6, r)) - h) * k)
}

/// Wasserspiegel des Bergsees; ringsum bis über das Ufer hinaus, das höher liegt.
pub fn level(s: &Spot, p: Vec2) -> Option<f32> {
    // Nicht bis über die Felskammer, deren Boden viel tiefer liegt
    (middle(s).distance_squared(p) < 100.0 && s.local(p).y > 8.6 && far(s.local(p)) < WIDE + 2.0).then_some(s.top + LEVEL)
}

/// Kein Bewuchs im Wasser und am Auslauf; `low` gilt für Gras.
pub fn cleared(s: &Spot, p: Vec2, low: bool) -> bool {
    let l = s.local(p);
    far(l) < WIDE + if low { 0.3 } else { 1.4 } || (l.x.abs() < 2.6 && (6.0..12.0).contains(&l.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::player::{Input, State};
    use macroquad::math::{Vec3, vec3};

    /// Über jedem Wasserfall liegt ein See mit geschlossenem Ufer, in dem man schwimmt und aus dem man wieder herauskommt.
    #[test]
    fn a_lake_feeds_the_waterfall() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let s = g.world.places().falls;
            let mid = middle(&s);
            let y = g.world.water(mid.x, mid.y);
            assert!((y - s.top - LEVEL).abs() < 0.01 && y - s.pos.y > 2.8 && y - g.world.height(mid.x, mid.y) > 2.0, "Welt {seed}: Spiegel {y}, Grund {}", g.world.height(mid.x, mid.y));
            // Ringsum Ufer, nirgends läuft er aus; zum Bach hin bleibt es ganz flach
            for k in 0..48 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 48.0);
                let high = (0..14).map(|i| { let q = mid + d * (5.0 + 0.4 * i as f32); g.world.height(q.x, q.y) }).fold(f32::MIN, f32::max);
                assert!(high > y + 0.02, "Welt {seed}: Ufer fehlt bei {d}: {high} statt {y}");
            }
            let lip = s.place(0.0, 9.0);
            assert!((g.world.height(lip.x, lip.y) - s.top).abs() < 0.12, "Welt {seed}: Stufe am Auslauf");
            g.stream(usize::MAX);
            g.player.enter(State::Air);
            (g.player.pos, g.player.vel) = (vec3(mid.x, y + 1.5, mid.y), Vec3::ZERO);
            (0..240).for_each(|_| g.step_world(&Input::default()));
            assert!(g.player.state == State::Swim && (g.player.pos.y - y).abs() < 1.4, "Welt {seed}: {:?} bei {}", g.player.state, g.player.pos);
            for _ in 0..120 * 12 {
                g.step_world(&Input { dir: s.dir, ..Default::default() });
                if g.player.state == State::Ground {
                    break;
                }
            }
            assert!(g.player.state == State::Ground && g.player.pos.y > y - 1.2, "Welt {seed}: kommt nicht ans Ufer, {:?}", g.player.state);
        }
    }
}
