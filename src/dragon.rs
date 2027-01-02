//! Der freundliche Drache: Skelett, Gang und Flug.
//!
//! Das Modell stammt aus Higgsfield, `tools/build_dragon.py` macht daraus `assets/dragon.bin`.

use crate::bird::{beat, effort};
use crate::hero::ease;
use crate::models::{Model, PropVert};
use crate::player::{Player, State};
use crate::world::World;
use macroquad::math::{Mat3, Quat, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

/// Länge des Modells von 1 in Metern
const SIZE: f32 = 4.2;
/// Höhe des Rumpfgelenks über den Sohlen und Maul davor, im Modell
const WAIST: f32 = 0.174;
const SNOUT: Vec3 = vec3(0.0, 0.065, 0.345);
/// Ein ganzer Schritt aller vier Beine in Metern, Flügelschläge je Sekunde
const STRIDE: f32 = 2.5;
const BEATS: f32 = 1.55;

/// Gelenke, Reihenfolge wie in `tools/build_dragon.py`
const NECK: usize = 1;
const TAIL: usize = 4;
const FORE: [usize; 2] = [9, 12];
const HIND: [usize; 2] = [15, 18];
const WING: [usize; 2] = [21, 32];
const JOINTS: usize = 43;

struct Point {
    pos: Vec3,
    normal: Vec3,
    color: Vec3,
    joints: [usize; 4],
    weights: [f32; 4],
}

struct Rig {
    /// Elterngelenk und Ruhelage
    joints: Vec<(usize, Vec3)>,
    points: Vec<Point>,
    index: Vec<u32>,
}

static RIG: LazyLock<Rig> = LazyLock::new(|| {
    let b: &[u8] = include_bytes!("../assets/dragon.bin");
    let word = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let real = |at: usize| f32::from_bits(word(at));
    let v3 = |at: usize| vec3(real(at), real(at + 4), real(at + 8));
    let (j, n, m) = (word(0) as usize, word(4) as usize, word(8) as usize);
    let (p, i) = (12 + j * 16, 12 + j * 16 + n * 26);
    assert!(j == JOINTS && b.len() == i + m * 2, "assets/dragon.bin ist beschädigt");
    Rig {
        joints: (0..j).map(|k| ((word(12 + k * 16) as i32).max(0) as usize, v3(16 + k * 16))).collect(),
        points: (0..n).map(|k| p + k * 26).map(|o| Point {
            pos: v3(o),
            normal: Vec3::from_array([12, 13, 14].map(|q| b[o + q] as i8 as f32 / 127.0)),
            color: Vec3::from_array([15, 16, 17].map(|q| b[o + q] as f32 / 255.0)),
            joints: [18, 19, 20, 21].map(|q| b[o + q] as usize),
            weights: [22, 23, 24, 25].map(|q| b[o + q] as f32 / 255.0),
        }).collect(),
        index: (0..m).map(|k| u16::from_le_bytes([b[i + k * 2], b[i + k * 2 + 1]]) as u32).collect(),
    }
});

pub fn index() -> &'static [u32] {
    &RIG.index
}

pub fn points() -> usize {
    RIG.points.len()
}

/// Kopf und Hals, für die Steinskulptur.
pub fn bust() -> Model {
    let inside = |i: &u32| (NECK..TAIL).contains(&RIG.points[*i as usize].joints[0]);
    Model {
        v: RIG.points.iter().map(|p| PropVert { pos: if (NECK..TAIL).contains(&p.joints[0]) { p.pos } else { RIG.joints[NECK].1 }, normal: p.normal, color: p.color, rough: 0.0 }).collect(),
        i: RIG.index.chunks_exact(3).filter(|t| t.iter().all(inside)).flatten().copied().collect(),
    }
}

/// Neigung des Rumpfs im Flug: in der Luft stehend aufgerichtet, in Fahrt gestreckt.
fn pitch(p: &Player) -> f32 {
    (-p.vel.y * 0.050).clamp(-0.45, 0.50) - 0.50 * (1.0 - ease(1.0, 7.0, p.speed()))
}

/// Maul des Drachen, von den Füßen der Figur aus.
pub fn maw(p: &Player) -> Vec3 {
    let up = if p.state == State::Fly { pitch(p) * 0.6 } else { 0.0 };
    let q = Vec3::Y * WAIST + Quat::from_rotation_x(up) * SNOUT;
    vec3(p.face.x * q.z, q.y, p.face.y * q.z) * SIZE
}

/// Dreht `from` nach `to`; `up` und `top` legen fest, wohin die Oberseite zeigt.
fn aim(from: Vec3, up: Vec3, to: Vec3, top: Vec3) -> Quat {
    let frame = |d: Vec3, n: Vec3| {
        let d = d.normalize();
        let s = n.cross(d).normalize();
        Mat3::from_cols(s, d.cross(s), d)
    };
    Quat::from_mat3(&(frame(to, top) * frame(from, up).transpose())).normalize()
}

/// Haltung, die weich nachgeführt wird, dazu Schritt- und Flügeltakt.
#[derive(Default)]
pub struct Dragon {
    last: f32,
    /// 0 am Boden, 1 in der Luft; Flügel gefaltet (0) oder offen (1)
    air: f32,
    open: f32,
    /// 0 steht, 1 rennt
    run: f32,
    pitch: f32,
    bank: f32,
    /// Drehung nach links oder rechts, für Hals und Schwanz
    turn: f32,
    fire: f32,
    power: f32,
    yaw: f32,
    step: f32,
    beat: f32,
}

impl Dragon {
    /// Führt die Haltung nach.
    pub fn update(&mut self, p: &Player, w: &World, fire: bool, time: f32) {
        let gap = time - self.last;
        self.last = time;
        let yaw = crate::drive::yaw_of(p.face);
        if !(0.0..0.5).contains(&gap) {
            *self = Dragon { last: time, yaw, ..Default::default() };
        }
        let dt = gap.clamp(0.0, 0.05);
        let flying = p.state == State::Fly;
        let ground = p.state == State::Ground;
        let pull = |v: &mut f32, to: f32, rate: f32| *v += (to - *v) * (1.0 - (-rate * dt).exp());
        let spin = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw = yaw;
        // Am Hang steht der Rumpf schräg
        let slope = if ground && (w.height(p.pos.x, p.pos.z) - p.pos.y).abs() < 0.15 {
            let at = |l: f32| w.height(p.pos.x + p.face.x * l, p.pos.z + p.face.y * l);
            ((at(-0.35) - at(0.35)) / 0.7).atan().clamp(-0.6, 0.6)
        } else {
            0.0
        };
        pull(&mut self.air, !(ground || p.state == State::Swim) as i32 as f32, 8.0);
        pull(&mut self.open, if flying { 1.0 } else if p.state == State::Air { 0.55 } else { 0.0 }, if flying { 9.0 } else { 5.0 });
        pull(&mut self.run, (p.speed() / 8.0).min(1.0), 8.0);
        pull(&mut self.pitch, if flying { pitch(p) } else if ground { slope } else { (-p.vel.y * 0.05).clamp(-0.4, 0.4) }, 5.0);
        pull(&mut self.bank, if flying { (p.lean.dot(vec2(p.face.y, -p.face.x)) * -0.040).clamp(-0.75, 0.75) } else { 0.0 }, 5.0);
        if dt > 0.0 {
            pull(&mut self.turn, (spin / dt).clamp(-3.0, 3.0), 5.0);
        }
        pull(&mut self.fire, fire as i32 as f32, 9.0);
        pull(&mut self.power, effort(p), 6.0);
        self.step = (self.step + if ground { p.speed() } else { 1.2 } * dt / STRIDE).fract();
        self.beat = (self.beat + BEATS * (0.75 + 0.45 * self.power) * dt).fract();
    }

    /// Ein Bein: Oberschenkel, Unterschenkel, Fuß. Vorwärts heißt negativ.
    fn leg(&self, fore: bool, u: f32) -> [f32; 3] {
        let u = u.rem_euclid(1.0);
        let wide = ease(0.0, 0.25, self.run) * (0.34 + 0.24 * self.run);
        // Erst steht der Fuß und schiebt nach hinten, dann schwingt er gehoben nach vorn
        let (a, lift) = if u < 0.5 { (-wide + 4.0 * wide * u, 0.0) } else { let s = (u - 0.5) * 2.0; (wide * (s * PI).cos(), (s * PI).sin() * ease(0.0, 0.2, self.run)) };
        let walk = if fore { [a - 0.15 * lift, 0.95 * lift, -a * 0.8 + 0.35 * lift] } else { [a - 0.45 * lift, 0.80 * lift, -a * 0.8 - 0.05 * lift] };
        // Im Flug angelegt, beim Stehen in der Luft hängen sie locker
        let tuck = 0.45 + 0.55 * self.run;
        let sway = 0.06 * (self.beat * TAU - 1.0).sin();
        let fly = if fore { [0.75 * tuck + sway, 0.55 * tuck, 0.50] } else { [0.95 * tuck + sway, -0.15 * tuck, 0.75 * tuck] };
        [0, 1, 2].map(|k| walk[k] + (fly[k] - walk[k]) * self.air)
    }

    /// Rechter Flügel: Drehungen im Raum des Rumpfs für Arm, Unterarm, Hand, dazu das Schließen der vier Finger und das Biegen der Spitzen.
    fn wing(&self, time: f32) -> ([Quat; 3], [f32; 4], f32) {
        let j = |k: usize| RIG.joints[WING[0] + k].1;
        let b = beat(self.beat, self.power);
        let up = |a: f32| Quat::from_rotation_z(a);
        let back = |a: f32| Quat::from_rotation_y(a);
        let twist = Quat::from_rotation_x(b.twist * 0.8);
        let arm = b.arm * 1.05 - 0.14;
        let fly = [
            up(arm) * twist * back(b.fold * 0.10),
            up(arm + b.hand * 0.25) * twist * back(b.fold * 0.30),
            up(arm + b.hand * 0.75) * twist * back(b.fold * 0.22),
        ];
        // Gefaltet: Ellbogen nach hinten, Handgelenk hoch neben dem Hals, Finger am Rumpf entlang
        let breath = 0.03 * (time * 1.7).sin();
        let lay = [
            aim(j(1) - j(0), Vec3::Y, vec3(0.30, 0.42 + breath, -0.80), Vec3::X),
            aim(j(2) - j(1), Vec3::Y, vec3(0.12 + breath, 0.38, 0.90), vec3(0.9, 0.4, 0.0)),
            aim(j(10) - j(2), Vec3::Y, vec3(0.06, -0.30, -0.95), vec3(0.94, 0.34, 0.0)),
        ];
        let open = ease(0.0, 1.0, self.open);
        let shut = (1.0 - open) + open * b.fold * 0.30;
        ([0, 1, 2].map(|k| lay[k].slerp(fly[k], open)), [1.44, 0.90, 0.43, 0.02].map(|a| a * shut), open * (b.hand * 0.40 + 0.10))
    }

    /// Lage und Drehung aller Gelenke im Raum der Figur, in Metern.
    fn pose(&self, time: f32) -> [(Vec3, Quat); JOINTS] {
        let mut own = [Quat::IDENTITY; JOINTS];
        let (x, y) = (Quat::from_rotation_x, Quat::from_rotation_y);
        let flap = (self.beat * TAU - 0.6).cos() * self.power * self.air;
        let gallop = ease(0.55, 0.95, self.run) * (1.0 - self.air);
        let walk = ease(0.0, 0.25, self.run) * (1.0 - self.air);
        let phase = self.step * TAU;
        let tilt = self.pitch + 0.09 * gallop * phase.sin() - 0.04 * flap;
        own[0] = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.bank) * x(tilt);
        // Der Hals gleicht das Nicken des Rumpfs aus und schaut in die Kurve; im Stehen sieht er sich um
        let calm = (1.0 - walk) * (1.0 - self.air) * (1.0 - self.fire);
        let look = 0.20 * self.turn.clamp(-1.5, 1.5) + calm * 0.24 * (time * 0.55).sin() * ease(-0.2, 0.6, (time * 0.23).sin());
        for (k, lift) in [-0.16, -0.06, 0.20].into_iter().enumerate() {
            let raise = lift * (1.0 - self.air) * (1.0 - 0.6 * self.run) - tilt * 0.24 + 0.05 * walk * (phase * 2.0 - 0.5 * k as f32).sin() + 0.05 * flap + 0.02 * (time * 1.3 - k as f32).sin();
            own[NECK + k] = y(look * 0.8) * x(raise + self.fire * [0.10, 0.06, 0.02][k]);
        }
        // Der Schwanz schwingt als Welle nach, jedes Glied etwas später
        for k in 0..5 {
            let late = k as f32 * 0.75;
            let side = (0.07 + 0.05 * walk) * (if walk > 0.5 { phase } else { time * 1.5 } - late).sin() * (0.5 + 0.2 * k as f32) - 0.10 * self.turn;
            let down = (1.0 - self.air) * [-0.16, -0.06, 0.06, 0.10, 0.12][k] + self.air * (0.09 * (self.beat * TAU - 1.2 - late).sin() * self.power - 0.05) - tilt.min(0.0) * 0.10 * self.air;
            own[TAIL + k] = y(side) * x(down);
        }
        // Trab über Kreuz, im Galopp vorn und hinten fast zusammen
        let shift = |trot: f32, run: f32| self.step + trot + (run - trot) * gallop;
        for (root, fore, u) in [(FORE[0], true, shift(0.0, 0.0)), (FORE[1], true, shift(0.5, 0.14)), (HIND[0], false, shift(0.55, 0.52)), (HIND[1], false, shift(0.05, 0.64))] {
            for (k, a) in self.leg(fore, u).into_iter().enumerate() {
                own[root + k] = x(a);
            }
        }
        let (arms, close, tip) = self.wing(time);
        for (root, q) in WING.into_iter().zip([1.0, -1.0]) {
            let flip = |r: Quat| Quat::from_xyzw(r.x, r.y * q, r.z * q, r.w);
            own[root] = flip(arms[0]);
            own[root + 1] = flip(arms[0].inverse() * arms[1]);
            own[root + 2] = flip(arms[1].inverse() * arms[2]);
            for (k, a) in close.into_iter().enumerate() {
                own[root + 3 + 2 * k] = flip(Quat::from_rotation_y(a));
                own[root + 4 + 2 * k] = flip(Quat::from_rotation_z(tip * (1.0 - 0.3 * k as f32)));
            }
        }
        let mut out = [(Vec3::ZERO, Quat::IDENTITY); JOINTS];
        // Der Rumpf federt mit den Schritten und hebt sich mit jedem Abschlag
        let bob = -0.010 * walk * (1.0 + (phase * 2.0).cos()) - 0.016 * flap + 0.0015 * (time * 1.7).sin();
        out[0] = (Vec3::Y * (WAIST + bob), own[0]);
        for k in 1..JOINTS {
            let (up, rest) = RIG.joints[k];
            let (at, rot) = out[up];
            out[k] = (at + rot * (rest - RIG.joints[up].1), (rot * own[k]).normalize());
        }
        out
    }

    /// Fertiger Körper, Ursprung an den Füßen der Figur.
    pub fn skin(&self, p: &Player, time: f32) -> Vec<PropVert> {
        let size = SIZE * p.trip.map_or(1.0, |t| t.size()).max(0.05);
        let bones = self.pose(time).map(|(at, rot)| (at, Mat3::from_quat(rot)));
        RIG.points.iter().map(|v| {
            let (mut pos, mut normal) = (Vec3::ZERO, Vec3::ZERO);
            for (j, w) in v.joints.into_iter().zip(v.weights) {
                if w > 0.0 {
                    let (at, rot) = &bones[j];
                    pos += (*at + *rot * (v.pos - RIG.joints[j].1)) * w;
                    normal += *rot * v.normal * w;
                }
            }
            PropVert { pos: pos * size, normal: normal.normalize_or(Vec3::Y), color: v.color, rough: 0.0 }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fungus::{Magic, Trip};
    use crate::game::{DT, Game};
    use crate::player::Input;
    use crate::things::flat;
    use macroquad::math::Vec2;

    fn drake(seed: u32) -> Game {
        let mut g = Game::new(seed);
        g.things.cows.clear();
        g.player.trip = Some(Trip { kind: Magic::Dragon, left: Magic::Dragon.time() - 1.0 });
        g
    }

    fn fly(g: &mut Game, d: &mut Dragon, n: i32, i: Input) {
        for _ in 0..n {
            g.time += DT;
            g.player.update(&g.world, &mut g.things, &i, DT);
            d.update(&g.player, &g.world, false, g.time);
        }
    }

    /// Breite quer zum Blick und tiefster Punkt
    fn extent(g: &Game, d: &Dragon) -> (f32, f32) {
        let side = vec2(-g.player.face.y, g.player.face.x);
        let skin = d.skin(&g.player, g.time);
        assert!(skin.iter().all(|v| v.pos.is_finite() && v.normal.is_finite() && v.pos.length() < 4.5));
        let wide = skin.iter().map(|v| flat(v.pos).dot(side).abs()).fold(0.0, f32::max);
        (wide, skin.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min))
    }

    /// Am Boden sind die Flügel angelegt und die Sohlen unten, in der Luft spannt er sie weit auf.
    #[test]
    fn wings_fold_and_feet_stand() {
        let mut g = drake(3);
        let mut d = Dragon::default();
        for (dir, run) in [(Vec2::ZERO, false), (Vec2::X, false), (Vec2::X, true)] {
            for _ in 0..12 {
                fly(&mut g, &mut d, 17, Input { dir, run, ..Default::default() });
                if g.player.state == State::Ground && d.open < 0.01 && d.air < 0.01 {
                    let (wide, low) = extent(&g, &d);
                    assert!(wide < 1.15, "Flügel stehen {wide} ab");
                    assert!(low.abs() < 0.30, "Füße bei {low}");
                }
            }
        }
        fly(&mut g, &mut d, 2, Input { jump: true, jump_held: true, ..Default::default() });
        fly(&mut g, &mut d, 200, Input { jump_held: true, ..Default::default() });
        let mut wide = 0.0_f32;
        for _ in 0..30 {
            fly(&mut g, &mut d, 4, Input { jump_held: true, ..Default::default() });
            wide = wide.max(extent(&g, &d).0);
        }
        assert!(wide > 2.1, "Flügel nur {wide}");
    }

    /// Springen halten hebt ab, Tauchen landet, und am Ende der Wirkung öffnet sich der Fallschirm.
    #[test]
    fn dragons_fly_and_land() {
        for seed in 0..6 {
            let mut g = drake(seed);
            let mut d = Dragon::default();
            let from = g.player.pos;
            fly(&mut g, &mut d, 1, Input { jump: true, jump_held: true, ..Default::default() });
            fly(&mut g, &mut d, 300, Input { jump_held: true, ..Default::default() });
            assert!(g.player.state == State::Fly && g.player.pos.y > from.y + 6.0, "Welt {seed}: {:?}", g.player.state);
            fly(&mut g, &mut d, 240, Input { dir: Vec2::X, run: true, ..Default::default() });
            assert!(g.player.state == State::Fly && flat(g.player.pos - from).length() > 15.0);
            let maw = g.player.maw() - g.player.pos;
            assert!(flat(maw).dot(g.player.face) > 1.0);
            let mut low = Game::new(seed);
            std::mem::swap(&mut low.player, &mut g.player);
            low.player.trip.as_mut().unwrap().left = 0.01;
            for _ in 0..6 {
                low.step(&Default::default());
            }
            assert!(low.player.trip.is_none() && low.player.state == State::Chute, "Welt {seed}: {:?}", low.player.state);
            let mut g = drake(seed);
            fly(&mut g, &mut d, 1, Input { jump: true, jump_held: true, ..Default::default() });
            fly(&mut g, &mut d, 200, Input { jump_held: true, ..Default::default() });
            fly(&mut g, &mut d, 400, Input { dive: true, ..Default::default() });
            assert!(matches!(g.player.state, State::Ground), "Welt {seed}: {:?}", g.player.state);
        }
    }
}
