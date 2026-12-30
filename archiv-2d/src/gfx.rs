//! Software-Renderer: zeichnet alles pixelgenau in ein 480x270-Bild.

use crate::player::Player;
use crate::sprites::Sheet;
use crate::world::{Ball, Deco, World};

pub const W: i32 = 480;
pub const H: i32 = 270;

type Rgb = [u8; 3];

pub struct Frame {
    pub px: Vec<u8>,
}

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

const BAYER: [[f32; 4]; 4] = [
    [0.0, 0.5, 0.125, 0.625],
    [0.75, 0.25, 0.875, 0.375],
    [0.1875, 0.6875, 0.0625, 0.5625],
    [0.9375, 0.4375, 0.8125, 0.3125],
];

impl Frame {
    pub fn new() -> Self {
        Frame { px: vec![255; (W * H * 4) as usize] }
    }
    #[inline]
    fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < W && y < H {
            let i = ((y * W + x) * 4) as usize;
            self.px[i..i + 3].copy_from_slice(&c);
        }
    }
    fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x >= 0 && y >= 0 && x < W && y < H {
            let i = ((y * W + x) * 4) as usize;
            let o = [self.px[i], self.px[i + 1], self.px[i + 2]];
            self.px[i..i + 3].copy_from_slice(&mix(o, c, a));
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }

    fn sky(&mut self, cam: (i32, i32), t: f32) {
        const BANDS: [Rgb; 7] = [
            [74, 144, 206],
            [94, 164, 218],
            [118, 184, 228],
            [146, 202, 234],
            [176, 218, 236],
            [206, 230, 230],
            [236, 238, 216],
        ];
        for y in 0..H {
            let v = y as f32 / 215.0 * 6.0;
            for x in 0..W {
                let b = (v + BAYER[(y & 3) as usize][(x & 3) as usize] - 0.5).round().clamp(0.0, 6.0);
                self.set(x, y, BANDS[b as usize]);
            }
        }
        self.disc(388, 48, 17, [255, 240, 186]);
        self.disc(388, 48, 14, [255, 250, 222]);

        // Wolken
        let drift = cam.0 as f32 * 0.06 + t * 3.0;
        let first = (drift / 110.0).floor() as i32 - 1;
        for i in first..first + 7 {
            let h = hash(i, 77);
            let x = (i as f32 * 110.0 - drift) as i32 + (h % 50) as i32;
            let y = 22 + (h >> 8) as i32 % 70 - cam.1 / 25;
            for (col, dy) in [([206, 222, 236], 2), ([250, 252, 252], 0)] {
                for k in 0..4 {
                    let r = 5 + (h >> (k * 3)) as i32 % 6;
                    let cx = x + k * 10;
                    for yy in -r..=0 {
                        for xx in -r * 3 / 2..=r * 3 / 2 {
                            if xx * xx * 4 / 9 + yy * yy <= r * r {
                                self.set(cx + xx, y + yy + dy, col);
                            }
                        }
                    }
                }
            }
        }

        // Berge und ferne Hügel in drei Parallaxebenen
        for (par, base, amp, freq, col, hi) in [
            (0.12, 168.0, 46.0, 0.021, [128, 158, 196], [226, 234, 242]),
            (0.25, 190.0, 26.0, 0.017, [104, 156, 158], [122, 174, 168]),
            (0.42, 212.0, 18.0, 0.024, [82, 142, 112], [100, 160, 120]),
        ] {
            let snow = par < 0.2;
            for x in 0..W {
                let wx = (cam.0 as f32 * par).floor() + x as f32;
                let f = |s: f32, p: f32| (wx * freq * s + p).sin();
                let n = if snow {
                    // spitze Gipfel aus Dreieckswellen
                    let tri = |s: f32, p: f32| 1.0 - 2.0 * ((wx * freq * s / std::f32::consts::PI + p).fract() * 2.0 - 1.0).abs();
                    let _ = f;
                    tri(1.0, 50.3) * 0.6 + tri(2.7, 90.1) * 0.3 + tri(7.0, 33.0) * 0.08
                } else {
                    f(1.0, 0.0) * 0.6 + f(2.3, 1.7) * 0.3 + (hash((wx / 3.0) as i32, 5) % 8) as f32 * 0.02
                };
                let top = (base - n * amp - cam.1 as f32 * par * 0.35) as i32;
                for y in top.max(0)..H {
                    let d = y - top;
                    let c = if snow {
                        if n * amp - d as f32 > 14.0 + (hash(wx as i32 / 2, 9) % 7) as f32 { hi } else { col }
                    } else if d < 3 {
                        hi
                    } else {
                        col
                    };
                    self.set(x, y, c);
                }
            }
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, c: Rgb) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r + r / 2 {
                    self.set(cx + x, cy + y, c);
                }
            }
        }
    }

    /// Laubkugel mit unruhigem Rand und Licht von oben rechts.
    fn leaves(&mut self, cx: i32, cy: i32, r: i32, pal: &[Rgb; 4], seed: i32) {
        for y in -r..=r {
            for x in -r..=r {
                let j = (hash((x + seed * 31) >> 1, (y + seed * 17) >> 1) % 5) as i32;
                let d = x * x + y * y;
                if d > r * r - j * r / 4 {
                    continue;
                }
                let light = (x - y) * 4 / r.max(1) + j - 2;
                let c = if d > (r - 1) * (r - 1) - j * r / 4 && x - y < 2 {
                    pal[0]
                } else if light < -1 {
                    pal[1]
                } else if light < 3 {
                    pal[2]
                } else {
                    pal[3]
                };
                self.set(cx + x, cy + y, c);
            }
        }
    }

    fn deco(&mut self, x: i32, y: i32, d: Deco, t: f32) {
        const GREEN: [Rgb; 4] = [[28, 70, 52], [40, 100, 58], [70, 142, 62], [126, 186, 76]];
        const AUTUMN: [Rgb; 4] = [[104, 48, 34], [156, 74, 38], [206, 112, 46], [240, 170, 74]];
        const TRUNK: [Rgb; 3] = [[58, 38, 34], [98, 64, 44], [134, 92, 58]];
        match d {
            Deco::None => {}
            Deco::Tree(v) => {
                let (v, h) = (v as i32, 26 + v as i32 % 18);
                let pal = if v % 6 == 0 { &AUTUMN } else { &GREEN };
                for k in 0..h {
                    let w = if k < 3 { 3 } else { 2 };
                    self.rect(x - w, y - k, w * 2, 1, TRUNK[1]);
                    self.set(x - w, y - k, TRUNK[0]);
                    self.set(x + w - 1, y - k, TRUNK[2]);
                }
                let r = 11 + v % 5;
                self.leaves(x - r * 3 / 4, y - h, r * 3 / 4, pal, v);
                self.leaves(x + r * 3 / 4, y - h - 2, r * 3 / 4, pal, v + 1);
                self.leaves(x, y - h - r * 2 / 3, r, pal, v + 2);
            }
            Deco::Pine(v) => {
                let v = v as i32;
                let tiers = 3 + v % 3;
                self.rect(x - 1, y - 8, 3, 9, TRUNK[1]);
                self.rect(x - 1, y - 8, 1, 9, TRUNK[0]);
                for k in 0..tiers {
                    let (by, w) = (y - 6 - k * 9, 13 - k * 2);
                    for r in 0..14 {
                        let half = w * (14 - r) / 14;
                        for xx in -half..=half {
                            let c = if xx == -half || r == 0 {
                                [22, 58, 54]
                            } else if xx > half / 3 {
                                [62, 128, 84]
                            } else {
                                [38, 92, 70]
                            };
                            self.set(x + xx, by - r, c);
                        }
                    }
                }
            }
            Deco::Bush(v) => {
                let v = v as i32;
                self.leaves(x - 5, y - 3, 6, &GREEN, v);
                self.leaves(x + 5, y - 4, 7, &GREEN, v + 3);
                if v % 3 == 0 {
                    for k in 0..5 {
                        let h = hash(v, k);
                        self.set(x - 7 + (h % 16) as i32, y - 2 - (h >> 8) as i32 % 6, [222, 62, 70]);
                    }
                }
            }
            Deco::Flower(v) => {
                const PETAL: [Rgb; 4] = [[242, 98, 118], [250, 214, 84], [240, 240, 248], [170, 124, 222]];
                for k in 0..1 + v as i32 % 3 {
                    let (fx, h) = (x + k * 5 - 4, 4 + (v as i32 + k * 3) % 4);
                    self.rect(fx, y - h, 1, h + 2, [58, 124, 54]);
                    let c = PETAL[((v as i32 / 3 + k) % 4) as usize];
                    self.rect(fx - 1, y - h - 1, 3, 1, c);
                    self.rect(fx, y - h - 2, 1, 3, c);
                    self.set(fx, y - h - 1, [252, 236, 150]);
                }
            }
            Deco::Rock(v) => {
                let r = 4 + v as i32 % 4;
                for yy in 0..=r {
                    let half = r + 2 - yy * yy / r;
                    for xx in -half..=half {
                        let c = if xx - yy < -half / 2 { [92, 96, 108] } else if yy >= r - 1 { [176, 180, 184] } else { [132, 136, 146] };
                        self.set(x + xx, y - yy + 1, c);
                    }
                }
            }
            Deco::Reed(v) => {
                for k in 0..4 {
                    let h = 13 + (v as i32 + k * 5) % 9;
                    let sway = ((t * 1.6 + v as f32 + k as f32).sin() * 1.4) as i32;
                    for q in 0..h {
                        self.set(x + k * 3 + sway * q / h, y - q, [74, 134, 66]);
                    }
                    self.rect(x + k * 3 + sway, y - h - 3, 1, 4, [122, 78, 48]);
                }
            }
        }
    }

    fn terrain(&mut self, w: &World, cam: (i32, i32)) {
        const GRASS: [Rgb; 3] = [[132, 200, 80], [88, 164, 66], [56, 122, 60]];
        const DIRT: [Rgb; 3] = [[150, 102, 64], [126, 82, 56], [104, 66, 50]];
        const ROCK: [Rgb; 3] = [[108, 100, 110], [88, 82, 96], [70, 66, 82]];
        const M: i32 = 4;
        let ys: Vec<i32> = (-M..W + M).map(|x| w.col(cam.0 + x).y.round() as i32).collect();
        for sx in 0..W {
            let wx = cam.0 + sx;
            let c = w.col(wx);
            if let Some(rim) = c.gorge {
                // Rückwand der Schlucht, nach unten im Dunst versinkend
                let top = rim as i32 + 5 + (hash(wx / 3, 3) % 5) as i32;
                for sy in (top - cam.1).max(0)..H {
                    let d = sy + cam.1 - top;
                    let n = hash(wx / 7, (sy + cam.1 + (wx / 7 % 2) * 3) / 6) % 3;
                    let base = mix([104, 84, 96], [84, 68, 84], n as f32 / 2.0);
                    let dith = BAYER[(sy & 3) as usize][(sx & 3) as usize] * 0.12;
                    let t = ((d as f32 / 130.0 + dith) * 8.0).floor() / 8.0;
                    let col = if d < 2 { [128, 108, 108] } else { mix(base, [34, 30, 52], t) };
                    self.set(sx, sy, col);
                }
                continue;
            }
            let i = (sx + M) as usize;
            let top = ys[i];
            let under = c.water.is_some();
            for sy in (top - cam.1).max(0)..H {
                let wy = sy + cam.1;
                let d = wy - top;
                // Abstand zur nächsten freiliegenden Seitenfläche (Klippe)
                let side = (1..=3).find_map(|k| {
                    if ys[i + k] > wy + 2 {
                        Some(k as i32)
                    } else if ys[i - k] > wy + 2 {
                        Some(-(k as i32))
                    } else {
                        None
                    }
                });
                let j = (hash(wx, 1) % 3) as i32;
                let brick = hash((wx + (wy / 5 % 2) * 4) / 8, wy / 5);
                let joint = (wx + (wy / 5 % 2) * 4).rem_euclid(8) == 0 || wy.rem_euclid(5) == 0;
                let col = if d < 5 + j && !under {
                    if d == 0 { GRASS[0] } else if d < 3 { GRASS[1] } else { GRASS[2] }
                } else if under && d < 4 {
                    [214, 188, 128]
                } else if d < 30 + (hash(wx / 5, 2) % 9) as i32 {
                    let n = hash(wx / 3, wy / 2) % 9;
                    if n == 0 { DIRT[0] } else if n < 3 { DIRT[2] } else { DIRT[1] }
                } else if joint && !brick.is_multiple_of(3) {
                    ROCK[2]
                } else if brick.is_multiple_of(5) {
                    ROCK[0]
                } else {
                    ROCK[1]
                };
                let col = match side {
                    Some(1 | -1) => mix(col, [30, 24, 40], 0.6),
                    Some(k) if d >= 5 => mix(col, if k > 0 { [255, 236, 200] } else { [40, 30, 50] }, 0.22),
                    _ => col,
                };
                self.set(sx, sy, col);
            }
            if !under && hash(wx, 8).is_multiple_of(3) {
                let h = 1 + (hash(wx, 4) % 3) as i32;
                for k in 1..=h {
                    self.set(sx, top - cam.1 - k, GRASS[(k == 1) as usize]);
                }
            }
        }
    }

    fn water(&mut self, w: &World, cam: (i32, i32), t: f32) {
        for sx in 0..W {
            let wx = cam.0 + sx;
            let c = w.col(wx);
            let Some(l) = c.water else { continue };
            let wave = ((wx as f32 * 0.11 + t * 2.0).sin() + (wx as f32 * 0.05 - t * 1.3).sin()) * 0.8;
            let top = l as i32 + wave.round() as i32 - cam.1;
            for sy in top..(c.y.round() as i32 - cam.1) {
                let d = sy - top;
                if d == 0 {
                    self.set(sx, sy, [222, 246, 250]);
                } else if d == 1 {
                    self.blend(sx, sy, [130, 214, 236], 0.8);
                } else {
                    let col = mix([58, 154, 206], [30, 78, 150], d as f32 / 60.0);
                    self.blend(sx, sy, col, 0.58);
                    let gl = hash((wx + (t * 9.0) as i32) / 7, (sy + cam.1) / 3 + (t * 1.5) as i32 * 50);
                    if d < 26 && gl.is_multiple_of(23) && (sy + cam.1) % 3 == 0 {
                        self.blend(sx, sy, [190, 236, 246], 0.5);
                    }
                }
            }
        }
    }

    fn ball(&mut self, b: &Ball, cam: (i32, i32)) {
        let r = b.r;
        let (cx, cy) = (b.x.floor() as i32 - cam.0, b.y.round() as i32 - cam.1);
        let ri = r as i32;
        let (s, c) = b.rot.sin_cos();
        for y in -ri..=ri {
            for x in -ri..=ri {
                let d2 = (x * x + y * y) as f32;
                if d2 > r * r + 1.0 {
                    continue;
                }
                let (u, v) = (x as f32 * c + y as f32 * s, y as f32 * c - x as f32 * s);
                let mut col: Rgb = match b.kind {
                    // Wasserball
                    0 => match ((v.atan2(u) + std::f32::consts::PI) * 0.955) as i32 {
                        0 | 3 => [232, 70, 66],
                        1 | 4 => [250, 246, 236],
                        _ => [62, 128, 214],
                    },
                    // Fußball
                    1 => {
                        let spot = u * u + v * v < r * r * 0.12 || ((v.atan2(u) * 5.0).cos() > 0.75 && d2 > r * r * 0.5);
                        if spot { [44, 44, 58] } else { [244, 244, 240] }
                    }
                    // Tennisball / Basketball
                    2 => if (u.abs() - r * 0.45).abs() < 0.7 { [250, 252, 226] } else { [186, 214, 58] },
                    _ => if u.abs() < 0.6 || v.abs() < 0.6 { [96, 46, 34] } else { [230, 126, 48] },
                };
                if d2 > (r - 1.0) * (r - 1.0) + 1.0 {
                    col = mix(col, [28, 22, 38], 0.75);
                } else if y > ri / 3 {
                    col = mix(col, [40, 30, 70], 0.22);
                } else if x + 1 >= ri / 3 && y <= -ri / 3 && x <= ri / 2 {
                    col = mix(col, [255, 255, 255], 0.5);
                }
                self.set(cx + x, cy + y, col);
            }
        }
    }

    fn hero(&mut self, p: &Player, cam: (i32, i32), sheet: &Sheet) {
        let (row, frame) = sheet.pick(p);
        let (x, y) = ((p.x + p.off.0).floor() as i32 - cam.0, (p.y + p.off.1).round() as i32 - cam.1);
        sheet.each_pixel(row, frame, |dx, dy, c| {
            let dx = if p.dir < 0.0 { -dx } else { dx };
            self.set(x + dx, y + dy + 1, c);
        });
    }

    /// Text in 3x5-Pixelschrift mit Schatten; `s` ist der Vergrößerungsfaktor.
    pub fn text(&mut self, x: i32, y: i32, s: i32, t: &str, c: Rgb) {
        for (o, col) in [(1, [24, 26, 44]), (0, c)] {
            for (i, ch) in t.chars().enumerate() {
                let g = glyph(ch);
                for b in 0..15 {
                    if g >> (14 - b) & 1 == 1 {
                        self.rect(x + i as i32 * 4 * s + b % 3 * s + o, y + b / 3 * s + o, s, s, col);
                    }
                }
            }
        }
    }
    pub fn text_center(&mut self, y: i32, s: i32, t: &str, c: Rgb) {
        self.text((W - t.chars().count() as i32 * 4 * s) / 2, y, s, t, c);
    }
    pub fn darken(&mut self) {
        for y in 0..H {
            for x in 0..W {
                self.blend(x, y, [16, 18, 40], 0.5);
            }
        }
    }

    pub fn scene(&mut self, w: &World, p: &Player, fx: &[Drop], cam: (i32, i32), t: f32, sheet: &Sheet) {
        self.sky(cam, t);
        for sx in -40..W + 40 {
            let c = w.col(cam.0 + sx);
            if c.deco != Deco::None {
                self.deco(sx, c.y.round() as i32 - cam.1, c.deco, t);
            }
        }
        self.terrain(w, cam);
        for b in &w.balls {
            if (b.x as i32 - cam.0 - W / 2).abs() < W / 2 + 20 {
                self.ball(b, cam);
            }
        }
        self.hero(p, cam, sheet);
        self.water(w, cam, t);
        for d in fx {
            self.rect(d.x as i32 - cam.0, d.y as i32 - cam.1, d.size, d.size, d.col);
        }
    }
}

/// Wassertropfen oder Staubteilchen.
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub size: i32,
    pub col: Rgb,
}

fn glyph(c: char) -> u16 {
    match c {
        '0' => 0b111_101_101_101_111,
        '1' => 0b010_110_010_010_111,
        '2' => 0b111_001_111_100_111,
        '3' => 0b111_001_111_001_111,
        '4' => 0b101_101_111_001_001,
        '5' => 0b111_100_111_001_111,
        '6' => 0b111_100_111_101_111,
        '7' => 0b111_001_010_010_010,
        '8' => 0b111_101_111_101_111,
        '9' => 0b111_101_111_001_111,
        'A' => 0b010_101_111_101_101,
        'Ä' => 0b101_010_101_111_101,
        'B' => 0b110_101_110_101_110,
        'C' => 0b011_100_100_100_011,
        'D' => 0b110_101_101_101_110,
        'E' => 0b111_100_110_100_111,
        'F' => 0b111_100_110_100_100,
        'G' => 0b011_100_101_101_011,
        'H' => 0b101_101_111_101_101,
        'I' => 0b111_010_010_010_111,
        'J' => 0b001_001_001_101_010,
        'K' => 0b101_101_110_101_101,
        'L' => 0b100_100_100_100_111,
        'M' => 0b101_111_111_101_101,
        'N' => 0b110_101_101_101_101,
        'O' => 0b010_101_101_101_010,
        'P' => 0b110_101_110_100_100,
        'Q' => 0b010_101_101_110_011,
        'R' => 0b110_101_110_101_101,
        'S' => 0b011_100_010_001_110,
        'T' => 0b111_010_010_010_010,
        'U' => 0b101_101_101_101_111,
        'V' => 0b101_101_101_101_010,
        'W' => 0b101_101_111_111_101,
        'X' => 0b101_101_010_101_101,
        'Y' => 0b101_101_010_010_010,
        'Z' => 0b111_001_010_100_111,
        ':' => 0b000_010_000_010_000,
        '/' => 0b001_001_010_100_100,
        '-' => 0b000_000_111_000_000,
        '.' => 0b000_000_000_000_010,
        _ => 0,
    }
}
