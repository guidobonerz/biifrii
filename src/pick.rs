//! Auswahl der Spielfigur: Junge und Mädchen stehen im Regen nebeneinander.

use crate::den::Glow;
use crate::game::{Camera, DT, Pad};
use crate::models::Model;
use crate::player::{Player, State};
use crate::sports::{Noise, Sports};
use crate::world::{World, hash, unit};
use macroquad::math::{Mat4, Vec3, vec2, vec3};

/// Mitte der Bühne, neben dem Kinderzimmer.
pub const STAGE: Vec3 = vec3(40.0, 60.0, 0.0);
/// Abstand der beiden von der Mitte
const APART: f32 = 0.85;
/// So lange freut sich die gewählte Figur, bevor es zurückgeht.
const CHEER: f32 = 0.7;

pub struct Pick {
    /// Junge, Mädchen
    pub kids: [Player; 2],
    /// Wie weit jede Figur vorgetreten ist (0..1)
    pub front: [f32; 2],
    held: bool,
    tilt: i32,
    t: f32,
    pub going: Option<f32>,
}

impl Pick {
    pub fn new(w: &World, girl: bool) -> Self {
        let kid = |k: usize| {
            let mut p = Player::new(w);
            p.enter(State::Ground);
            p.girl = k == 1;
            p
        };
        let mut q = Pick { kids: [kid(0), kid(1)], front: [!girl as i32 as f32, girl as i32 as f32], held: true, tilt: 0, t: 0.0, going: None };
        q.pose(girl);
        q
    }

    fn pose(&mut self, girl: bool) {
        for (k, p) in self.kids.iter_mut().enumerate() {
            let f = self.front[k];
            let chosen = (k == 1) == girl;
            let hop = match self.going {
                Some(t) if chosen => 0.45 * (t / CHEER * std::f32::consts::PI).sin().max(0.0),
                _ => 0.0,
            };
            let side = if k == 0 { -APART } else { APART };
            p.pos = STAGE + vec3(side * (1.0 - 0.12 * f), 0.16 + hop, 0.45 * f);
            p.vel = Vec3::ZERO;
            // Wer gewählt ist, schaut sich um, der andere lässt den Kopf zur Seite gehen
            let a = if chosen { 0.35 * (self.t * 1.4).sin() } else if k == 0 { 0.35 } else { -0.35 };
            p.face = vec2(a.sin(), a.cos());
            p.anim += DT;
        }
    }

    pub fn film(cam: &mut Camera) {
        cam.eye = STAGE + vec3(0.0, 1.30, 4.6);
        cam.focus = STAGE + vec3(0.0, 0.92, 0.0);
        cam.fov = 0.72;
    }

    /// Ein Zeitschritt; `girl` ist die Wahl. `true`: Gewählt.
    pub fn step(&mut self, girl: &mut bool, s: &mut Sports, cam: &mut Camera, pad: &Pad) -> bool {
        self.t += DT;
        Self::film(cam);
        let press = (pad.act && !self.held) || pad.jump;
        self.held = pad.act;
        // Stick, Tasten, Pfeile oder Steuerkreuz: je Ausschlag eine Wahl
        let x = if pad.mv.x.abs() > 0.5 { pad.mv.x } else if pad.look.x.abs() > 0.1 { pad.look.x } else { 0.0 };
        let tilt = if x == 0.0 { 0 } else { x.signum() as i32 };
        let turn = if tilt != self.tilt && tilt != 0 { tilt } else { pad.cycle };
        self.tilt = tilt;
        if let Some(t) = &mut self.going {
            *t += DT;
        } else {
            if turn != 0 && *girl != (turn > 0) {
                *girl = turn > 0;
                s.noises.push(Noise::Pop);
            }
            if press {
                self.going = Some(0.0);
                s.noises.push(Noise::Found);
            }
        }
        for (k, f) in self.front.iter_mut().enumerate() {
            let to = ((k == 1) == *girl) as i32 as f32;
            *f += (to - *f) * (1.0 - (-9.0 * DT).exp());
        }
        self.pose(*girl);
        self.going.is_some_and(|t| t > CHEER)
    }

    pub fn glows(&self, time: f32) -> Vec<([Vec3; 4], Glow, f32)> {
        rain(STAGE + vec3(0.0, 3.4, -0.9), vec3(4.5, 3.6, 3.0), 130, 0.0055, time)
    }

    pub fn frame() -> Mat4 {
        Mat4::from_translation(STAGE)
    }
}

/// `n` Regenfäden, `wide` dick, in einem Kasten: Mitte oben, Breite, Fallhöhe und Tiefe nach hinten.
pub fn rain(at: Vec3, size: Vec3, n: i32, wide: f32, time: f32) -> Vec<([Vec3; 4], Glow, f32)> {
    (0..n)
        .map(|k| {
            let h = hash(k, 4, 77);
            let deep = unit(h >> 9);
            let fall = (time * (1.7 + 0.5 * unit(h >> 15)) + unit(h)).fract();
            let long = 0.16 + 0.12 * unit(h >> 4);
            let foot = at + vec3((unit(h.rotate_left(11)) * 2.0 - 1.0) * size.x + 0.10 * fall, -size.y * fall, -size.z * deep);
            let head = foot + vec3(-0.012, long, 0.0);
            let w = Vec3::X * wide * (1.0 + deep);
            ([head - w, head + w, foot + w, foot - w], Glow::Rain, 0.75)
        })
        .collect()
}

/// Graue Bühne mit zwei Sockeln.
pub fn stage() -> Model {
    let mut m = Model::default();
    let grey = |k: f32| vec3(0.97, 1.0, 1.05) * k;
    m.disc(Vec3::ZERO, Vec3::Y, 9.0, 32, grey(0.27), 0.5);
    for s in [-1.0, 1.0] {
        let at = vec3(s * APART * 0.94, 0.0, 0.22);
        m.rod(at, at + Vec3::Y * 0.15, 0.66, 0.62, 24, grey(0.42), 0.2);
        m.disc(at + Vec3::Y * 0.155, Vec3::Y, 0.62, 24, grey(0.52), 0.3);
    }
    // Triste Häuserzeile im Hintergrund
    for (i, (x, h)) in [(-6.4, 2.6), (-4.1, 3.7), (-1.6, 2.9), (0.9, 4.1), (3.4, 3.1), (5.9, 3.8)].into_iter().enumerate() {
        m.cuboid(vec3(x, h / 2.0, -6.5), vec3(1.18, h / 2.0, 0.4), grey(0.30 + 0.03 * (i % 3) as f32));
        for a in 0..3 {
            for b in 0..(h / 0.75) as i32 {
                m.cuboid(vec3(x - 0.70 + 0.70 * a as f32, 0.45 + 0.72 * b as f32, -6.08), vec3(0.17, 0.22, 0.02), grey(0.18));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use crate::game::{Game, Pad};
    use macroquad::math::vec2;

    #[test]
    fn choosing_belongs_to_the_title() {
        for want in [true, false] {
            let mut g = Game::new(3);
            g.player.girl = !want;
            let start = g.player.pos;
            g.open_title();
            g.choose();
            let wait = |g: &mut Game, n: i32, pad: Pad| (0..n).for_each(|_| g.step(&pad));
            // Eine schon gedrückte Aktionstaste wählt noch nicht
            wait(&mut g, 200, Pad { act: true, ..Default::default() });
            assert!(g.pick.as_ref().is_some_and(|q| q.going.is_none()));
            let side = if want { 1.0 } else { -1.0 };
            wait(&mut g, 30, Pad { mv: vec2(side, 0.0), ..Default::default() });
            assert_eq!(g.player.girl, want);
            wait(&mut g, 5, Pad::default());
            wait(&mut g, 1, Pad { jump: true, ..Default::default() });
            wait(&mut g, 120, Pad::default());
            // Zurück auf der Hauptseite; erst von dort geht es ins Zimmer
            assert!(g.pick.is_none() && g.title.is_some() && g.home && g.player.girl == want);
            g.start();
            assert!(g.title.is_none() && g.home && !g.den.lamp);
            assert_eq!(g.den.back.0, start);
        }
    }
}
