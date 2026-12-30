//! Spritebogen der Figur (mit Higgsfield erzeugt, siehe tools/build_sheet.py).

use crate::player::{Player, State};
use macroquad::prelude::{Image, ImageFormat};

// Aufbau des Bogens, muss zu tools/build_sheet.py passen.
pub const CELL_W: usize = 80;
pub const CELL_H: usize = 80;
const FOOT: i32 = 64; // Bildzeile der Füße innerhalb der Zelle

#[derive(Clone, Copy)]
pub enum Row {
    Idle,
    Run,
    Jump,
    Climb,
    Swim,
    Kick,
}
const ROWS: usize = 6;

pub struct Sheet {
    img: Image,
    counts: [usize; ROWS],
}

impl Sheet {
    pub fn load() -> Self {
        let img = Image::from_file_with_format(include_bytes!("../assets/hero.png"), Some(ImageFormat::Png))
            .expect("assets/hero.png ist ungültig");
        assert_eq!(img.height as usize, ROWS * CELL_H);
        // Leere Zellen am Zeilenende zählen nicht als Bild.
        let max = img.width as usize / CELL_W;
        let counts = std::array::from_fn(|r| {
            (0..max).take_while(|f| Self::pixels(&img, r, *f).next().is_some()).count()
        });
        Sheet { img, counts }
    }

    fn pixels(img: &Image, row: usize, frame: usize) -> impl Iterator<Item = (usize, usize, [u8; 3])> + '_ {
        (0..CELL_W * CELL_H).filter_map(move |k| {
            let (x, y) = (k % CELL_W, k / CELL_W);
            let i = ((row * CELL_H + y) * img.width as usize + frame * CELL_W + x) * 4;
            let p = &img.bytes[i..i + 4];
            (p[3] > 127).then_some((x, y, [p[0], p[1], p[2]]))
        })
    }

    pub fn each_pixel(&self, row: Row, frame: usize, mut f: impl FnMut(i32, i32, [u8; 3])) {
        for (x, y, c) in Self::pixels(&self.img, row as usize, frame) {
            f(x as i32 - CELL_W as i32 / 2, y as i32 - FOOT, c);
        }
    }

    pub fn pick(&self, p: &Player) -> (Row, usize) {
        let looped = |r: Row, t: f32| (r, (t.max(0.0) * self.counts[r as usize] as f32) as usize % self.counts[r as usize]);
        let once = |r: Row, t: f32| {
            let n = self.counts[r as usize];
            (r, ((t.clamp(0.0, 1.0) * n as f32) as usize).min(n - 1))
        };
        match p.state {
            State::Climb => looped(Row::Climb, p.anim / 56.0),
            State::Swim => looped(Row::Swim, p.anim / 1.0),
            _ if p.kick_t > 0.0 => once(Row::Kick, 1.0 - p.kick_t / 0.32),
            // Sprungbild folgt der Vertikalgeschwindigkeit: Absprung bis Landung.
            State::Air => once(Row::Jump, (p.vy + 285.0) / 600.0),
            State::Ground if p.vx.abs() > 8.0 => looped(Row::Run, p.anim / 88.0),
            State::Ground => looped(Row::Idle, p.anim / 1.6),
        }
    }
}
