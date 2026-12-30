#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gfx;
mod input;
mod player;
mod sprites;
mod world;

use gfx::{Drop, Frame, H, W};
use macroquad::prelude::*;
use player::{Input, Player, State};
use world::{Rng, World};

const DT: f32 = 1.0 / 120.0;

struct Game {
    world: World,
    player: Player,
    fx: Vec<Drop>,
    rng: Rng,
    cam: (f32, f32),
    time: f32,
    farthest: f32,
    step_dust: f32,
}

impl Game {
    fn new(seed: u64) -> Self {
        let world = World::new(seed);
        let player = Player::new(&world);
        let cam = (player.x, player.y);
        Game { world, player, fx: Vec::new(), rng: Rng::new(seed), cam, time: 0.0, farthest: 0.0, step_dust: 0.0 }
    }

    fn burst(&mut self, n: usize, x: f32, y: f32, speed: f32, up: f32, col: [u8; 3]) {
        for _ in 0..n {
            let r = &mut self.rng;
            self.fx.push(Drop {
                x: x + r.range(-5.0, 5.0),
                y,
                vx: r.range(-speed, speed),
                vy: -r.range(0.3, 1.0) * up,
                life: r.range(0.2, 0.6),
                size: 1 + r.chance(0.4) as i32,
                col,
            });
        }
    }

    fn step(&mut self, input: &Input) {
        self.time += DT;
        self.world.ensure(self.player.x - 1500.0, self.player.x + 1500.0);
        let before = (self.player.state, self.player.vy);
        self.player.update(&self.world, input, DT);
        self.player.kick(&mut self.world);
        self.world.update_balls(DT, self.player.x);

        let (x, y, vx) = (self.player.x, self.player.y, self.player.vx);
        self.farthest = self.farthest.max(x.abs());
        if std::mem::take(&mut self.player.splash) {
            let level = self.world.at(x).water.unwrap_or(y);
            self.burst(18, x, level, 60.0, 150.0, [206, 240, 248]);
        }
        const DUST: [u8; 3] = [214, 196, 158];
        if before.0 == State::Air && self.player.state == State::Ground && before.1 > 150.0 {
            self.burst(7, x, y, 45.0, 40.0, DUST);
        }
        if self.player.state == State::Ground && vx.abs() > 100.0 {
            self.step_dust += DT;
            if self.step_dust > 0.16 {
                self.step_dust = 0.0;
                let col = if self.world.at(x).water.is_some() { [206, 240, 248] } else { DUST };
                self.burst(2, x - vx.signum() * 6.0, y, 15.0, 45.0, col);
            }
        }
        self.fx.retain_mut(|d| {
            d.vy += 380.0 * DT;
            d.x += d.vx * DT;
            d.y += d.vy * DT;
            d.life -= DT;
            d.life > 0.0
        });

        let target = (x + vx * 0.4 + self.player.dir * 14.0, y - 34.0);
        self.cam.0 += (target.0 - self.cam.0) * (1.0 - (-4.0 * DT).exp());
        self.cam.1 += (target.1 - self.cam.1) * (1.0 - (-5.0 * DT).exp());
    }

    fn draw(&self, f: &mut Frame, sheet: &sprites::Sheet) {
        let cam = (self.cam.0.round() as i32 - W / 2, self.cam.1.round() as i32 - H / 2);
        f.scene(&self.world, &self.player, &self.fx, cam, self.time, sheet);
        const WHITE: [u8; 3] = [255, 252, 240];
        f.text(8, 8, 2, &format!("{} M", (self.farthest / 16.0) as i32), WHITE);
        let kicks = format!("BÄLLE {}", self.player.kicks);
        f.text(W - 8 - kicks.chars().count() as i32 * 8, 8, 2, &kicks, WHITE);
    }
}

fn window() -> Conf {
    Conf {
        window_title: "Pixel Runner".into(),
        window_width: W * 3,
        window_height: H * 3,
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    let sheet = sprites::Sheet::load();
    let mut controls = input::Controls::new();
    let mut game = Game::new(macroquad::miniquad::date::now() as u64);
    let mut frame = Frame::new();
    let mut image = Image::gen_image_color(W as u16, H as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    let (mut acc, mut paused, mut full, mut hint) = (0.0, false, false, 9.0f32);

    loop {
        let input = controls.poll();
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::F11) {
            full = !full;
            set_fullscreen(full);
        }
        paused ^= controls.pause;
        if paused {
            controls.consume_jump();
        } else {
            acc = (acc + get_frame_time()).min(0.1);
            hint -= get_frame_time();
            let mut step = input;
            while acc >= DT {
                game.step(&step);
                step.jump = false;
                controls.consume_jump();
                acc -= DT;
            }
        }

        game.draw(&mut frame, &sheet);
        if paused {
            frame.darken();
            frame.text_center(110, 5, "PAUSE", [255, 240, 186]);
        }
        if paused || hint > 0.0 {
            let lines = if controls.has_pad() {
                ["STICK: LAUFEN / KLETTERN / SCHWIMMEN", "A: SPRINGEN   START: PAUSE"]
            } else {
                ["WASD / PFEILE: LAUFEN / KLETTERN / SCHWIMMEN", "LEERTASTE: SPRINGEN   P: PAUSE   F11: VOLLBILD"]
            };
            frame.text_center(H - 34, 2, lines[0], [255, 252, 240]);
            frame.text_center(H - 18, 2, lines[1], [255, 252, 240]);
        }

        image.bytes.copy_from_slice(&frame.px);
        texture.update(&image);
        clear_background(BLACK);
        // Ganzzahlig skalieren, damit alle Pixel gleich groß bleiben.
        let fit = (screen_width() / W as f32).min(screen_height() / H as f32);
        let s = if fit >= 1.0 { fit.floor() } else { fit };
        let size = vec2(W as f32 * s, H as f32 * s);
        let (x, y) = (((screen_width() - size.x) / 2.0).floor(), ((screen_height() - size.y) / 2.0).floor());
        draw_texture_ex(&texture, x, y, WHITE, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use player::GORGE_LIMIT;
    use std::collections::HashSet;

    /// Läuft stur in eine Richtung; `jumps`: springt vor Schluchten.
    fn bot(g: &Game, dir: f32, jumps: bool) -> Input {
        let p = &g.player;
        let ahead = g.world.at(p.x + dir * 12.0).gorge.is_some();
        Input { x: dir, y: 0.0, jump: jumps && ahead && p.state == State::Ground, jump_held: true }
    }

    fn check(g: &Game) {
        let p = &g.player;
        let c = g.world.at(p.x);
        assert!(p.x.is_finite() && p.y.is_finite());
        match c.gorge {
            Some(rim) => assert!(p.y <= rim + GORGE_LIMIT + 1.0, "abgestürzt bei x={} y={} rim={rim}", p.x, p.y),
            None => assert!(p.y <= c.y + 0.01, "im Boden bei x={} y={} g={}", p.x, p.y, c.y),
        }
    }

    #[test]
    fn bot_never_falls_or_gets_stuck() {
        for (seed, dir, jumps) in (0..12).flat_map(|s| [(s, 1.0, true), (s, 1.0, false), (s, -1.0, true), (s, -1.0, false)]) {
            let mut g = Game::new(seed);
            let mut seen = HashSet::new();
            let mut last = g.player.x;
            for i in 1..=120 * 180 {
                let input = bot(&g, dir, jumps);
                g.step(&input);
                check(&g);
                seen.insert(g.player.state);
                if i % 1200 == 0 {
                    assert!((g.player.x - last) * dir > 100.0, "hängt: seed={seed} dir={dir} x={}", g.player.x);
                    last = g.player.x;
                }
            }
            assert_eq!(seen.len(), 4, "seed={seed}: {seen:?}");
            assert!(g.player.kicks > 5, "seed={seed}: {} Tritte", g.player.kicks);
        }
    }

    #[test]
    fn random_input_never_falls() {
        for seed in 0..30 {
            let mut g = Game::new(seed);
            let mut r = Rng::new(seed);
            let mut input = Input::default();
            for i in 0..120 * 90 {
                input.jump = false;
                if i % 25 == 0 {
                    input.x = (r.range(-1.2, 1.9)).round().clamp(-1.0, 1.0);
                    input.y = (r.range(-1.2, 1.2)).round();
                    input.jump = r.chance(0.3);
                    input.jump_held = r.chance(0.6);
                }
                g.step(&input);
                check(&g);
            }
        }
    }

    #[test]
    fn every_gorge_can_be_jumped() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            for _ in 0..120 * 120 {
                let input = bot(&g, 1.0, true);
                g.step(&input);
                let in_gorge = g.world.at(g.player.x).gorge.is_some();
                assert!(!(in_gorge && g.player.state == State::Climb), "seed={seed} x={}", g.player.x);
            }
        }
    }

    #[test]
    fn world_stays_bounded_and_has_walls() {
        for seed in 0..12 {
            let mut w = World::new(seed);
            w.ensure(-24000.0, 24000.0);
            for r in [-24000..-1, 0..24000] {
                let cols: Vec<_> = r.map(|i| *w.col(i)).filter(|c| c.gorge.is_none()).collect();
                let hi = cols.iter().map(|c| c.y).fold(f32::MAX, f32::min);
                let lo = cols.iter().map(|c| c.y).fold(f32::MIN, f32::max);
                let walls = cols.windows(2).filter(|p| (p[0].y - p[1].y).abs() > 40.0).count();
                println!("seed={seed} hi={hi} lo={lo} walls={walls}");
                assert!(hi > -700.0 && lo < 700.0 && walls >= 3);
            }
        }
    }

    /// Schreibt Beispielbilder: cargo test shots -- --ignored
    #[test]
    #[ignore]
    fn shots() {
        let sheet = sprites::Sheet::load();
        let mut g = Game::new(3);
        let mut f = Frame::new();
        std::fs::create_dir_all("target/shots").unwrap();
        for i in 0..120 * 60 {
            let input = bot(&g, 1.0, g.time > 14.0);
            g.step(&input);
            if i % 180 == 60 {
                g.draw(&mut f, &sheet);
                std::fs::write(format!("target/shots/{:03}.rgba", i / 180), &f.px).unwrap();
            }
        }
    }
}
