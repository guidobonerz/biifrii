//! Endlose, prozedural erzeugte Landschaft: eine Säule pro Weltpixel,
//! nach rechts und links jeweils bei Bedarf verlängert. y zeigt nach unten.

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deco {
    None,
    Tree(u8),
    Pine(u8),
    Bush(u8),
    Flower(u8),
    Rock(u8),
    Reed(u8),
}

#[derive(Clone, Copy)]
pub struct Col {
    /// Höhe der Oberfläche (in Schluchten: der unsichtbar tiefe Boden).
    pub y: f32,
    /// Wasserspiegel, falls hier ein See ist.
    pub water: Option<f32>,
    /// Höhe der Schluchtkante, falls hier eine Schlucht ist.
    pub gorge: Option<f32>,
    pub deco: Deco,
}

pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub rot: f32,
    pub kind: u8,
    pub cooldown: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Seg {
    Hills,
    Gorge,
    Cliff,
    Lake,
}

const GORGE_DEPTH: f32 = 3000.0;
const START_H: f32 = 0.0;

/// Eine Hälfte der Welt (rechts oder links vom Start).
struct Side {
    cols: Vec<Col>,
    h: f32,
    last: Seg,
    intro: Vec<Seg>,
    rng: Rng,
}

impl Side {
    fn new(seed: u64, intro: &[Seg]) -> Self {
        let mut s = Side {
            cols: Vec::new(),
            h: START_H,
            last: Seg::Hills,
            intro: intro.iter().rev().copied().collect(),
            rng: Rng::new(seed),
        };
        s.ramp(90.0, START_H);
        s
    }

    /// Weicher Übergang zur Höhe `to` über `len` Pixel.
    fn ramp(&mut self, len: f32, to: f32) {
        let (from, n) = (self.h, len.max(1.0) as usize);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let y = from + (to - from) * t * t * (3.0 - 2.0 * t);
            self.cols.push(Col { y, water: None, gorge: None, deco: Deco::None });
        }
        self.h = to;
    }

    /// Bepflanzt die Säulen ab `from` und liefert Ballpositionen (Säulenindex).
    fn decorate(&mut self, from: usize, balls: &mut Vec<usize>, ball_chance: f32) {
        let mut i = from + 8;
        while i + 8 < self.cols.len() {
            let v = self.rng.next() as u8;
            let near_edge = (self.cols[i - 8].y - self.cols[i + 8].y).abs() > 16.0;
            let c = self.cols[i];
            if c.gorge.is_none() && !near_edge {
                let p = self.rng.f();
                self.cols[i].deco = if let Some(level) = c.water {
                    if c.y - level < 14.0 && p < 0.8 { Deco::Reed(v) } else { Deco::None }
                } else if p < 0.16 {
                    Deco::Tree(v)
                } else if p < 0.28 {
                    Deco::Pine(v)
                } else if p < 0.42 {
                    Deco::Bush(v)
                } else if p < 0.72 {
                    Deco::Flower(v)
                } else if p < 0.80 {
                    Deco::Rock(v)
                } else {
                    Deco::None
                };
                if c.water.is_none() && self.rng.chance(ball_chance) {
                    balls.push(i);
                }
            }
            i += self.rng.range(9.0, 34.0) as usize;
        }
    }

    fn extend(&mut self, balls: &mut Vec<usize>) {
        let seg = self.intro.pop().unwrap_or_else(|| {
            let p = self.rng.f();
            let s = match p {
                p if p < 0.28 => Seg::Hills,
                p if p < 0.55 => Seg::Gorge,
                p if p < 0.84 => Seg::Cliff,
                _ => Seg::Lake,
            };
            if s == self.last { Seg::Hills } else { s }
        });
        self.last = seg;
        let start = self.cols.len();
        match seg {
            Seg::Hills => {
                for _ in 0..3 + (self.rng.f() * 4.0) as usize {
                    let len = self.rng.range(60.0, 150.0);
                    // Neigung bleibt laufbar (max. ca. 0.8) und die Welt pendelt um 0.
                    let up = self.rng.chance(0.5 + self.h / 500.0);
                    let dy = len * self.rng.range(0.15, 0.52) * if up { -1.0 } else { 1.0 };
                    let to = self.h + dy;
                    self.ramp(len, to);
                    if self.rng.chance(0.3) {
                        let l = self.rng.range(15.0, 50.0);
                        self.ramp(l, self.h);
                    }
                }
                self.decorate(start, balls, 0.13);
            }
            Seg::Gorge => {
                let h = self.h;
                self.ramp(55.0, h);
                for _ in 0..self.rng.range(42.0, 84.0) as usize {
                    self.cols.push(Col {
                        y: h + GORGE_DEPTH,
                        water: None,
                        gorge: Some(h),
                        deco: Deco::None,
                    });
                }
                self.ramp(55.0, h);
                self.decorate(start, balls, 0.05);
            }
            Seg::Cliff => {
                let up = self.rng.chance((0.5 + self.h / 300.0).clamp(0.1, 0.9));
                self.ramp(45.0, self.h);
                // Oft Tafelberge oder Senken: Wände in beide Richtungen.
                let turn = self.rng.chance(0.65);
                for k in 0..2 + self.rng.chance(0.4) as usize {
                    let up = up ^ (turn && k > 0);
                    let d = self.rng.range(42.0, 105.0) * if up { -1.0 } else { 1.0 };
                    self.h += d;
                    let len = self.rng.range(50.0, 110.0);
                    self.ramp(len, self.h);
                }
                self.decorate(start, balls, 0.1);
            }
            Seg::Lake => {
                let h = self.h;
                let w = h + 6.0;
                self.ramp(30.0, h);
                let d = w + self.rng.range(38.0, 60.0);
                self.ramp(125.0, d);
                let islands = 1 + self.rng.chance(0.4) as usize;
                for _ in 0..islands {
                    let l = self.rng.range(50.0, 150.0);
                    let d2 = w + self.rng.range(40.0, 60.0);
                    self.ramp(l, d2);
                    let top = w - self.rng.range(9.0, 20.0);
                    self.ramp(150.0, top);
                    let l = self.rng.range(50.0, 110.0);
                    self.ramp(l, top);
                    // Auf jeder Insel wartet ein Ball.
                    balls.push(self.cols.len() - l as usize / 2);
                    self.ramp(150.0, d2);
                }
                let l = self.rng.range(50.0, 150.0);
                self.ramp(l, d);
                self.ramp(125.0, h);
                self.ramp(30.0, h);
                for c in &mut self.cols[start..] {
                    if c.y > w {
                        c.water = Some(w);
                    }
                }
                self.decorate(start, balls, 0.04);
            }
        }
    }
}

pub struct World {
    right: Side,
    left: Side,
    pub balls: Vec<Ball>,
    rng: Rng,
}

impl World {
    pub fn new(seed: u64) -> Self {
        use Seg::*;
        let mut w = World {
            right: Side::new(seed, &[Hills, Gorge, Hills, Cliff, Lake]),
            left: Side::new(seed ^ 0xABCD_EF01, &[Hills]),
            balls: Vec::new(),
            rng: Rng::new(seed ^ 0x55),
        };
        w.add_ball(70.0, START_H);
        w.ensure(-800.0, 800.0);
        w
    }

    fn add_ball(&mut self, x: f32, ground: f32) {
        let r = self.rng.range(5.0, 7.9).floor();
        self.balls.push(Ball {
            x,
            y: ground - r,
            vx: 0.0,
            vy: 0.0,
            r,
            rot: self.rng.range(0.0, std::f32::consts::TAU),
            kind: (self.rng.next() % 4) as u8,
            cooldown: 0.0,
        });
    }

    /// Stellt sicher, dass der Bereich x0..x1 erzeugt ist.
    pub fn ensure(&mut self, x0: f32, x1: f32) {
        let mut idx = Vec::new();
        while (self.right.cols.len() as f32) < x1 + 4.0 {
            self.right.extend(&mut idx);
        }
        for i in idx.drain(..) {
            self.add_ball(i as f32 + 0.5, self.right.cols[i].y);
        }
        while (self.left.cols.len() as f32) < -x0 + 4.0 {
            self.left.extend(&mut idx);
        }
        for i in idx {
            self.add_ball(-(i as f32) - 0.5, self.left.cols[i].y);
        }
    }

    pub fn col(&self, i: i32) -> &Col {
        let (side, k) = if i >= 0 { (&self.right, i as usize) } else { (&self.left, (-1 - i) as usize) };
        &side.cols[k.min(side.cols.len() - 1)]
    }
    pub fn at(&self, x: f32) -> &Col {
        self.col(x.floor() as i32)
    }
    pub fn ground(&self, x: f32) -> f32 {
        self.at(x).y
    }

    /// Bewegt alle Bälle im Umkreis von `cx`.
    pub fn update_balls(&mut self, dt: f32, cx: f32) {
        let mut balls = std::mem::take(&mut self.balls);
        balls.retain_mut(|b| {
            if (b.x - cx).abs() > 700.0 {
                return true;
            }
            b.cooldown -= dt;
            self.step_ball(b, dt);
            // In eine Schlucht gefallene Bälle sind weg.
            self.at(b.x).gorge.is_none_or(|rim| b.y < rim + 400.0)
        });
        self.balls = balls;
    }

    fn step_ball(&self, b: &mut Ball, dt: f32) {
        b.vy += 620.0 * dt;
        if let Some(w) = self.at(b.x).water {
            let depth = b.y + b.r * 0.3 - w;
            if depth > 0.0 {
                b.vy -= (620.0 + depth.min(12.0) * 90.0) * dt;
                b.vy *= (-5.0 * dt).exp();
                b.vx *= (-1.2 * dt).exp();
            }
        }
        // Wände: Oberfläche vor dem Ball liegt über seinem Scheitel.
        if b.vx != 0.0 {
            let nx = b.x + b.vx * dt;
            if self.ground(nx + b.vx.signum() * b.r) < b.y - b.r {
                b.vx *= -0.6;
            } else {
                b.x = nx;
            }
        }
        b.y += b.vy * dt;
        let g = self.ground(b.x);
        if b.y + b.r > g {
            b.y = g - b.r;
            let mut s = (self.ground(b.x + 3.0) - self.ground(b.x - 3.0)) / 6.0;
            if s.abs() > 1.3 {
                s = 0.0;
            }
            let len = (1.0 + s * s).sqrt();
            let (nx, ny) = (s / len, -1.0 / len);
            let vn = b.vx * nx + b.vy * ny;
            if vn < 0.0 {
                let bounce = if vn < -45.0 { 1.55 } else { 1.0 };
                b.vx -= bounce * vn * nx;
                b.vy -= bounce * vn * ny;
            }
            b.vx *= (-0.7 * dt).exp();
            if b.vx.abs() < 6.0 && s.abs() < 0.12 {
                b.vx = 0.0;
            }
        }
        b.rot += b.vx / b.r * dt;
    }
}
