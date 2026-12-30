//! Von Hand programmierte Pixelgrafik: Bodenkacheln, Bälle, Kisten, Schrift.

use crate::paint::{COLORS, SPLATS, TAGS};
use crate::things::Kind;
use crate::world::hash;

pub type Rgb = [u8; 3];

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    /// Zeichenbereich x0, y0, x1, y1
    clip: [i32; 4],
}


impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas { w, h, px: vec![0; (w * h * 4) as usize], clip: [0, 0, w, h] }
    }
    pub fn clear(&mut self) {
        self.px.fill(0);
    }
    fn seta(&mut self, x: i32, y: i32, c: Rgb, a: u8) {
        let c4 = self.clip;
        if x >= c4[0] && y >= c4[1] && x < c4[2] && y < c4[3] {
            let i = ((y * self.w + x) * 4) as usize;
            self.px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], a]);
        }
    }
    fn set(&mut self, x: i32, y: i32, c: Rgb) {
        self.seta(x, y, c, 255);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    pub fn shade(&mut self, a: u8) {
        for y in 0..self.h {
            for x in 0..self.w {
                self.seta(x, y, [16, 18, 40], a);
            }
        }
    }

    /// Schriftzug „biifrii“ mit Kontur und Verlauf, mittig ab Höhe `y`.
    pub fn logo(&mut self, y: i32, s: i32) {
        const ROWS: [&str; 9] = [
            "##...........###..........",
            "##....##.##.##.......##.##",
            "##..........##............",
            "####..##.##.####.###.##.##",
            "##.##.##.##.##..##...##.##",
            "##.##.##.##.##..##...##.##",
            "##.##.##.##.##..##...##.##",
            "##.##.##.##.##..##...##.##",
            "####..##.##.##..##...##.##",
        ];
        let x0 = (self.w - ROWS[0].len() as i32 * s) / 2;
        for outline in [true, false] {
            for (j, row) in ROWS.iter().enumerate() {
                for (i, _) in row.bytes().enumerate().filter(|(_, c)| *c == b'#') {
                    let (x, y) = (x0 + i as i32 * s, y + j as i32 * s);
                    if outline {
                        self.rect(x - 2, y - 2, s + 4, s + 5, [24, 26, 44]);
                    } else {
                        let c = [[255, 226, 96], [255, 206, 74], [255, 184, 60], [255, 160, 50], [255, 136, 44], [250, 112, 44], [242, 90, 48], [232, 70, 54], [220, 56, 62]][j];
                        self.rect(x, y, s, s, c);
                    }
                }
            }
        }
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
        self.text((self.w - t.chars().count() as i32 * 4 * s) / 2, y, s, t, c);
    }

    /// Kleines Ballsymbol (Radius 5) für die Wegweiser.
    pub fn ball_icon(&mut self, x: i32, y: i32, kind: Kind) {
        for dy in -6..=6i32 {
            for dx in -6..=6i32 {
                let d = dx * dx + dy * dy;
                if d > 38 {
                    continue;
                }
                let col: Rgb = if d > 24 {
                    [24, 26, 44]
                } else {
                    match kind {
                        Kind::Soccer if d < 4 || (d > 14 && (dx + dy) % 3 == 0) => [44, 46, 62],
                        Kind::Soccer => [248, 248, 244],
                        Kind::Golf if (dx + dy * 2).rem_euclid(4) == 0 => [206, 214, 222],
                        Kind::Golf => [252, 252, 252],
                        Kind::Basket if dx == 0 || dy == 0 || d == 13 => [84, 40, 32],
                        Kind::Basket => [236, 126, 46],
                    }
                };
                self.set(x + dx, y + dy, col);
            }
        }
    }

}

/// Bereich im Atlas in Pixeln: x, y, Breite, Höhe.
pub type Area = [f32; 4];
pub const ATLAS: i32 = 512;
pub fn ball_area(kind: usize) -> Area {
    [kind as f32 * 32.0, 200.0, 32.0, 16.0]
}
pub const CRATE: Area = [0.0, 224.0, 20.0, 20.0];
pub const SHADOW: Area = [32.0, 224.0, 24.0, 24.0];
pub const DUST: Area = [64.0, 224.0, 2.0, 2.0];
pub const DROP: Area = [72.0, 224.0, 2.0, 2.0];
/// Einfarbige Felder ab x = 80.
pub const fn swatch(i: usize) -> Area {
    [80.0 + i as f32 * 8.0, 224.0, 2.0, 2.0]
}
pub const WHITE: Area = swatch(0);
pub const STEEL: Area = swatch(1);
pub const ORANGE: Area = swatch(2);
pub const RED: Area = swatch(3);
pub const LEAF: Area = swatch(4);
pub const WOOD: Area = swatch(5);
pub const BLUE: Area = swatch(6);
pub const YELLOW: Area = swatch(7);
pub const EARTH: Area = swatch(8);
pub const NET: Area = [0.0, 256.0, 64.0, 32.0];
pub const BOARD: Area = [72.0, 256.0, 32.0, 22.0];
pub const HOLE: Area = [112.0, 256.0, 16.0, 16.0];

/// Farbklecks oder Graffiti, Nummer wie in `paint`.
pub fn art_area(k: usize) -> Area {
    if k < SPLATS { [k as f32 * 20.0, 300.0, 18.0, 18.0] } else { [(k - SPLATS) as f32 * 50.0, 330.0, 48.0, 32.0] }
}

const PAINT: [Rgb; COLORS] = [[238, 62, 74], [255, 196, 44], [56, 148, 240], [250, 104, 188], [70, 206, 120], [255, 128, 40]];

fn splat(c: &mut Canvas, k: usize) {
    let a = art_area(k);
    let col = PAINT[k % COLORS];
    let deep = col.map(|v| (v as f32 * 0.72) as u8);
    for y in 0..18i32 {
        for x in 0..18i32 {
            let p = (x as f32 - 8.5, y as f32 - 8.5);
            let (r, w) = ((p.0 * p.0 + p.1 * p.1).sqrt(), p.1.atan2(p.0) + k as f32);
            // Zackiger Rand mit einzelnen Spritzern
            let rim = 5.4 + 1.5 * (w * 5.0).sin() + 1.3 * (w * 8.0 + 1.0).cos();
            let drop = hash(x / 2, y / 2, 70 + k as u32).is_multiple_of(9) && r < 8.6;
            if r < rim || drop {
                let shine = r < rim && (p.0 + 2.0).abs() < 1.2 && (p.1 + 2.5).abs() < 0.8;
                c.set(a[0] as i32 + x, a[1] as i32 + y, if shine { [255, 250, 240] } else if r > rim - 1.2 { deep } else { col });
            }
        }
    }
}

/// Graffiti: vier Schriftzüge und vier Bilder, mit Kontur, Verlauf und Farbnasen.
fn graffiti(c: &mut Canvas, k: usize) {
    const W: i32 = 48;
    const H: i32 = 32;
    let mut body = vec![false; (W * H) as usize];
    let mut dot = |x: i32, y: i32| {
        if (3..W - 3).contains(&x) && (3..H - 3).contains(&y) {
            body[(y * W + x) as usize] = true;
        }
    };
    if k < 4 {
        for (i, ch) in ["BIIF", "ROCK", "YEAH", "COOL"][k].chars().enumerate() {
            let g = glyph(ch);
            let lift = [0, 3, 1, 4][i];
            for b in (0..15).filter(|b| g >> (14 - b) & 1 == 1) {
                for (dx, dy) in (0..4).flat_map(|x| (0..4).map(move |y| (x, y))) {
                    let y = b / 3 * 4 + dy;
                    dot(3 + i as i32 * 11 + b % 3 * 3 + dx + (20 - y) / 9, 4 + y + lift - 1);
                }
            }
        }
    } else {
        for y in 0..H {
            for x in 0..W {
                let (u, v) = ((x as f32 - 23.5) / 13.0, (y as f32 - 15.5) / 13.0);
                let r = (u * u + v * v).sqrt();
                let inside = match k {
                    // Stern, Herz, Grinsegesicht, Krone
                    4 => {
                        let a = (u.atan2(-v) / std::f32::consts::TAU * 5.0).rem_euclid(1.0) - 0.5;
                        r < 0.45 + 0.55 * (a.abs() * 2.0).powf(1.2).mul_add(-1.0, 1.0).max(0.0)
                    }
                    5 => { let (p, q) = (u * 1.15, -v * 1.15 + 0.1); (p * p + q * q - 0.8).powi(3) - p * p * q * q * q < 0.0 }
                    6 => {
                        let eye = (u.abs() - 0.35).abs() < 0.13 && (v + 0.28).abs() < 0.22;
                        let grin = v > 0.12 && r < 0.72 && r > 0.45;
                        r < 0.98 && !eye && !grin
                    }
                    _ => u.abs() < 1.0 && v < 0.75 && v > 0.05 - 0.9 * ((u * 1.5).rem_euclid(1.0) - 0.5).abs() * 1.7 - 0.15,
                };
                if inside {
                    dot(x, y);
                }
            }
        }
    }
    let a = art_area(SPLATS + k);
    let on = |x: i32, y: i32| (0..W).contains(&x) && (0..H).contains(&y) && body[(y * W + x) as usize];
    let (top, low) = (PAINT[(k * 2 + 1) % COLORS], PAINT[(k * 2 + 3 + k / 3) % COLORS]);
    for y in 0..H {
        for x in 0..W {
            let near = (-2..=2).any(|i: i32| (-2..=2).any(|j: i32| i.abs() + j.abs() < 4 && on(x + i, y + j)));
            let col = if on(x, y) {
                let t = (y - 5) as f32 / 20.0 + ((x + y) % 2) as f32 * 0.12;
                let mixed = if t < 0.5 { top } else { low };
                if !on(x - 1, y - 1) && on(x + 1, y + 1) { [255, 252, 240] } else { mixed }
            } else if near {
                [28, 24, 44]
            } else {
                // Farbnasen laufen herunter
                let above = (1..7).any(|d| on(x, y - d - 2) && !on(x, y - d - 1));
                if above && hash(x, k as i32, 91).is_multiple_of(7) { low } else { continue }
            };
            c.set(a[0] as i32 + x, a[1] as i32 + y, col);
        }
    }
}

pub fn atlas() -> Canvas {
    let mut c = Canvas::new(ATLAS, ATLAS);
    for kind in 0..3 {
        let a = ball_area(kind);
        for y in 0..16i32 {
            for x in 0..32i32 {
                let lat = (y as f32 + 0.5) / 16.0;
                let col: Rgb = match kind {
                    // Fußball: dunkle Fünfecke, versetzt auf drei Breitenkreisen
                    0 => {
                        let lon = x as f32 / 32.0;
                        let near = |la: f32, off: f32, n: f32| {
                            let d = ((lon * n + off).rem_euclid(1.0) - 0.5) / n * std::f32::consts::TAU * (lat * std::f32::consts::PI).sin();
                            (d * d + ((lat - la) * std::f32::consts::PI).powi(2)).sqrt() < 0.33
                        };
                        let spot = !(0.1..0.9).contains(&lat) || near(0.35, 0.0, 5.0) || near(0.65, 0.5, 5.0);
                        if spot { [36, 38, 52] } else { [246, 246, 242] }
                    }
                    1 => if (x + y * 3) % 4 == 0 { [214, 220, 226] } else { [252, 252, 252] },
                    _ => {
                        let seam = x % 16 == 0 || y == 8 || ((x % 16 - 8).abs() == 4 && (3..13).contains(&y));
                        if seam { [74, 36, 30] } else { [232, 124, 44] }
                    }
                };
                c.set(a[0] as i32 + x, a[1] as i32 + y, col);
            }
        }
    }
    // Holzkiste: Rahmen, Bretter, Diagonale
    let (cx, cy) = (CRATE[0] as i32, CRATE[1] as i32);
    for y in 0..20 {
        for x in 0..20 {
            let rim = x.min(y).min(19 - x).min(19 - y);
            let grain = hash(x / 3, y, 6) % 4;
            let diag = (x - y).abs();
            let col: Rgb = if rim == 0 {
                [74, 46, 34]
            } else if rim < 3 {
                if (x < 3 || y < 3) && grain > 0 { [206, 152, 88] } else { [184, 128, 72] }
            } else if rim == 3 {
                [88, 56, 40]
            } else if diag < 2 {
                [198, 142, 82]
            } else if diag == 2 {
                [98, 62, 42]
            } else if y % 4 == 0 {
                [106, 70, 46]
            } else if grain == 0 {
                [138, 92, 56]
            } else {
                [156, 106, 62]
            };
            c.set(cx + x, cy + y, col);
        }
    }
    for (x, y) in [(1, 1), (18, 1), (1, 18), (18, 18)] {
        c.set(cx + x, cy + y, [216, 220, 226]);
    }
    for y in 0..24 {
        for x in 0..24 {
            let d = ((x as f32 - 11.5).powi(2) + (y as f32 - 11.5).powi(2)).sqrt();
            if d < 11.5 {
                c.seta(SHADOW[0] as i32 + x, SHADOW[1] as i32 + y, [22, 26, 48], if d < 8.5 { 105 } else { 60 });
            }
        }
    }
    let flat: [Rgb; 9] = [[248, 248, 246], [128, 136, 150], [236, 96, 40], [226, 54, 60], [104, 172, 70], [204, 156, 94], [70, 140, 230], [250, 214, 80], [112, 74, 48]];
    for (i, col) in flat.into_iter().enumerate() {
        let a = swatch(i);
        c.rect(a[0] as i32, a[1] as i32, 2, 2, col);
    }
    for y in 0..32 {
        for x in 0..64 {
            if x % 4 == 0 || y % 4 == 0 {
                c.seta(NET[0] as i32 + x, NET[1] as i32 + y, [236, 240, 244], 210);
            }
        }
    }
    let (bx, by) = (BOARD[0] as i32, BOARD[1] as i32);
    c.rect(bx, by, 32, 22, [52, 60, 84]);
    c.rect(bx + 1, by + 1, 30, 20, [246, 248, 250]);
    c.rect(bx + 10, by + 8, 12, 11, [226, 60, 52]);
    c.rect(bx + 11, by + 9, 10, 9, [246, 248, 250]);
    for y in 0..16i32 {
        for x in 0..16 {
            let d = (x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2);
            if d < 62.0 {
                c.set(HOLE[0] as i32 + x, HOLE[1] as i32 + y, if d > 44.0 { [226, 236, 214] } else { [22, 28, 30] });
            }
        }
    }
    for k in 0..SPLATS {
        splat(&mut c, k);
    }
    for k in 0..TAGS {
        graffiti(&mut c, k);
    }
    c.rect(DUST[0] as i32, DUST[1] as i32, 2, 2, [222, 206, 170]);
    c.rect(DROP[0] as i32, DROP[1] as i32, 2, 2, [214, 244, 250]);
    c
}

/// Bodenkacheln nebeneinander: Gras, Erde, Fels, Sand (je 32x32); Alpha = Zufallswert.
pub fn tiles() -> Canvas {
    let mut c = Canvas::new(128, 32);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let r = |s: u32| hash(x, y, s);
            let patch = hash(x / 4, y / 3, 20) % 5;
            let grass = match r(1) % 14 {
                0 => [142, 206, 86],
                1 | 2 => [70, 142, 62],
                _ if patch == 0 => [98, 172, 70],
                _ => [88, 162, 66],
            };
            let dirt = match hash(x / 2, y, 2) % 8 {
                0 => [156, 108, 68],
                1 | 2 => [106, 68, 50],
                _ => [128, 84, 57],
            };
            // Felsblöcke, 8x4 versetzt
            let row = y / 4;
            let sx = (x + row % 2 * 4) % 32;
            let block = hash(sx / 8, row, 3) % 5;
            let rock = if sx % 8 == 0 || y % 4 == 3 {
                [86, 80, 96]
            } else if y % 4 == 0 && block != 4 {
                [150, 142, 150]
            } else {
                [[128, 120, 130], [118, 110, 122], [136, 126, 132], [118, 110, 122], [108, 102, 116]][block as usize]
            };
            let sand = match r(4) % 12 {
                0 => [240, 220, 164],
                1 | 2 => [204, 176, 118],
                _ => [222, 196, 138],
            };
            let a = (hash(x / 2, y / 2, 9) % 200 + 40) as u8 + (r(5) % 16) as u8;
            for (i, col) in [grass, dirt, rock, sand].into_iter().enumerate() {
                c.seta(i as i32 * 32 + x, y, col, a);
            }
        }
    }
    c
}

pub fn glyph(c: char) -> u16 {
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
        'Ö' => 0b101_010_101_101_010,
        'Ü' => 0b101_000_101_101_111,
        '+' => 0b000_010_111_010_000,
        '!' => 0b010_010_010_000_010,
        '?' => 0b110_001_010_000_010,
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
        '<' => 0b001_010_100_010_001,
        '>' => 0b100_010_001_010_100,
        '/' => 0b001_001_010_100_100,
        '-' => 0b000_000_111_000_000,
        '.' => 0b000_000_000_000_010,
        ',' => 0b000_000_000_010_100,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jedes Graffiti und jeder Klecks füllt seinen Bereich sinnvoll; mit ATLAS_RAW wird das Blatt gespeichert.
    #[test]
    fn paint_is_drawn() {
        let c = atlas();
        for k in 0..SPLATS + TAGS {
            let a = art_area(k);
            let n = (0..a[3] as i32).flat_map(|y| (0..a[2] as i32).map(move |x| (x, y))).filter(|(x, y)| c.px[(((a[1] as i32 + y) * c.w + a[0] as i32 + x) * 4 + 3) as usize] > 0).count() as f32;
            let part = n / (a[2] * a[3]);
            assert!((0.2..0.95).contains(&part), "Bild {k} füllt {part}");
        }
        if let Ok(f) = std::env::var("ATLAS_RAW") {
            std::fs::write(f, &c.px).unwrap();
        }
    }
}
