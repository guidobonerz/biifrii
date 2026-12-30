//! Auswahl des passenden Figurenbilds (Bogen siehe tools/build_sheet.py).

use crate::player::{CLIMB_CYCLE, Gesture, MANTLE, Player, State};
use macroquad::math::Vec2;
use macroquad::prelude::{Image, ImageFormat};

pub const CELL_W: usize = 128;
pub const CELL_H: usize = 112;
/// Bildzeile der Füße innerhalb der Zelle.
pub const FOOT: f32 = 92.0;
/// Bildpunkte pro Meter: 72 Pixel Körpergröße entsprechen 1,75 m.
pub const SCALE: f32 = 41.0;
const ANIMS: usize = 15;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Side,
    Front,
    Back,
}

#[derive(Clone, Copy)]
enum Anim {
    Idle,
    Walk,
    Run,
    Jump,
    Climb,
    Swim,
    Push,
    Kick,
    Putt,
    Throw,
    Mantle,
    Chop,
    Pick,
    Drive,
    Stone,
}

pub struct Sheet {
    pub img: Image,
    counts: Vec<usize>,
    view: View,
}

pub struct Pose {
    pub row: usize,
    pub col: usize,
    pub flip: bool,
}

impl Sheet {
    pub fn load() -> Self {
        let img = Image::from_file_with_format(include_bytes!("../assets/hero.png"), Some(ImageFormat::Png))
            .expect("assets/hero.png ist ungültig");
        assert_eq!((img.width as usize, img.height as usize), (8 * CELL_W, 3 * ANIMS * CELL_H));
        let filled = |row: usize, col: usize| {
            (0..CELL_H).any(|y| {
                let i = ((row * CELL_H + y) * img.width as usize + col * CELL_W) * 4;
                img.bytes[i..i + CELL_W * 4].chunks(4).any(|p| p[3] > 0)
            })
        };
        let counts = (0..3 * ANIMS).map(|r| (0..8).take_while(|c| filled(r, *c)).count()).collect();
        Sheet { img, counts, view: View::Back }
    }

    /// `fwd`/`right`: Blickrichtung der Kamera in der Ebene.
    pub fn pose(&mut self, p: &Player, fwd: Vec2, right: Vec2) -> Pose {
        let (f, r) = (p.face.dot(fwd), p.face.dot(right));
        // Etwas Trägheit, damit die Ansicht an der Grenze nicht flackert
        let edge = |v: View| if self.view == v { 0.60 } else { 0.74 };
        self.view = if f > edge(View::Back) {
            View::Back
        } else if f < -edge(View::Front) {
            View::Front
        } else {
            View::Side
        };
        let speed = p.speed();
        use Anim::*;
        // (Animation, Fortschritt, Schleife)
        let (anim, t, looped) = match p.state {
            State::Mantle => (Mantle, p.anim / MANTLE, false),
            State::Climb if p.hanging => (Mantle, 0.0, false),
            State::Climb => (Climb, p.anim / CLIMB_CYCLE, true),
            State::Swim => (Swim, p.anim / 1.1, true),
            _ if p.gesture != Gesture::None => match p.gesture {
                Gesture::Putt(t) => (Putt, t, false),
                Gesture::Throw(t) => (Throw, t, false),
                Gesture::Chop(t) => (Chop, t, false),
                Gesture::Drive(t) => (Drive, t, false),
                Gesture::Stone(t) => (Stone, t, false),
                Gesture::Dig(t) => (Chop, t, false),
                Gesture::Pick(t) => (Pick, t, false),
                Gesture::None => (Idle, 0.0, false),
            },
            _ if p.kick_t > 0.0 => (Kick, 1.0 - p.kick_t / 0.34, false),
            // Acht Phasen: Absprung, Strecken, Steigen, Scheitel, Fallen, Beine vor
            State::Air if p.vel.y > 0.0 => (Jump, (4.0 - p.vel.y / 9.7 * 3.0).max(1.0) / 8.0, false),
            State::Air => (Jump, (4.2 - p.vel.y / 11.0 * 2.8).min(6.9) / 8.0, false),
            State::Ground if p.land_t > 0.0 => (Jump, 0.95, false),
            State::Ground if p.push_t > 0.0 => (Push, p.anim / 1.6, true),
            State::Ground if speed > 2.4 => (Run, p.anim / 4.6, true),
            State::Ground if speed > 0.3 => (Walk, p.anim / 2.3, true),
            State::Ground => (Idle, p.anim / 1.6, true),
        };
        let row = self.view as usize * ANIMS + anim as usize;
        let n = self.counts[row];
        let k = if looped { t.rem_euclid(1.0) } else { t.clamp(0.0, 0.999) };
        Pose { row, col: ((k * n as f32) as usize).min(n - 1), flip: self.view == View::Side && r < 0.0 }
    }
}
