//! Hauptseite: das graue Kinderzimmer im Regen, davor das Menü.

use crate::den::FLOOR;
use crate::game::{Camera, DT};
use crate::player::{Player, State};
use crate::textures::{Canvas, Rgb};
use crate::version::News;
use macroquad::math::{Vec2, Vec3, vec2, vec3};

pub const ROWS: [&str; 6] = ["SPIELEN", "SPIELFIGUR", "SETUP / LANGUAGE", "HILFE", "INFO", "BEENDEN"];
pub const PLAY: usize = 0;
pub const CHOOSE: usize = 1;
pub const SETUP: usize = 2;
pub const HELP: usize = 3;
pub const INFO: usize = 4;
pub const QUIT: usize = 5;

const LEFT: i32 = 28;
const TOP: i32 = 92;
const STEP: i32 = 22;

pub struct Title {
    pub row: usize,
    /// Wo die Figur in der Welt stand
    pub spot: (Vec3, Vec2),
    t: f32,
}

impl Title {
    pub fn new(p: &mut Player) -> Self {
        let spot = (p.pos, p.face);
        p.enter(State::Ground);
        // Die Figur steht am Fenster und sieht in den Regen
        (p.pos, p.vel, p.face) = (FLOOR + vec3(0.62, 0.0, -1.45), Vec3::ZERO, vec2(-0.12, -1.0).normalize());
        Title { row: PLAY, spot, t: 0.0 }
    }

    /// Die Kamera wiegt sich langsam hin und her.
    pub fn step(&mut self, cam: &mut Camera) {
        self.t += DT;
        cam.eye = FLOOR + vec3(-0.35 + 0.30 * (self.t * 0.17).sin(), 1.42 + 0.05 * (self.t * 0.23).sin(), 2.2);
        cam.focus = FLOOR + vec3(-0.62, 1.22, -2.6);
        cam.fov = 0.86;
    }
}

/// Zeile unter einem Punkt des Bilds, für die Maus.
pub fn hit(x: i32, y: i32) -> Option<usize> {
    let k = (y - TOP + 6).div_euclid(STEP);
    ((LEFT - 12..LEFT + 160).contains(&x) && (0..ROWS.len() as i32).contains(&k)).then_some(k as usize)
}

pub fn draw(c: &mut Canvas, row: usize, news: Option<News>, pad: bool) {
    const PALE: Rgb = [206, 210, 220];
    const GOLD: Rgb = [255, 226, 96];
    c.logo(18, 4);
    for (k, name) in ROWS.into_iter().enumerate() {
        let y = TOP + k as i32 * STEP;
        if k == row {
            c.text(LEFT - 12, y, 2, ">", GOLD);
        }
        c.text(LEFT, y, 2, name, if k == row { GOLD } else { PALE });
    }
    if let Some(News::Newer(v)) = news {
        c.text(LEFT + 48, TOP + INFO as i32 * STEP + 3, 1, &format!("NEUE VERSION {v}"), GOLD);
    }
    c.text_center(c.h - 14, 1, if pad { "STICK: WÄHLEN   A: ÖFFNEN" } else { "PFEILE ODER MAUS: WÄHLEN   ENTER: ÖFFNEN" }, PALE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_finds_every_row() {
        for k in 0..ROWS.len() {
            let y = TOP + k as i32 * STEP;
            assert_eq!((hit(LEFT, y), hit(LEFT + 60, y + 10)), (Some(k), Some(k)));
        }
        assert_eq!((hit(LEFT, 20), hit(LEFT, 260), hit(400, TOP)), (None, None, None));
    }
}
