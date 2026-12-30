//! Die alte Spielekonsole in der Höhle mit zwei eigenen kleinen Spielen.
//! Stollenflitzer: Maulwurf in der Lore. Funkelwerk: Roboter sammelt Zahnräder im Uhrwerk.

use crate::sports::Noise;
use crate::textures::{Canvas, Rgb};
use crate::world::{hash, unit};
use macroquad::math::{Vec2, vec2};

/// Bildgröße des alten Fernsehers.
pub const W: i32 = 160;
pub const H: i32 = 104;
pub const NAMES: [&str; 2] = ["STOLLENFLITZER", "FUNKELWERK"];

const NIGHT: Rgb = [20, 18, 34];
const CREAM: Rgb = [255, 244, 214];
const GOLD: Rgb = [255, 206, 74];
const TEAL: Rgb = [84, 214, 196];
const PINK: Rgb = [240, 104, 150];
const RUST: Rgb = [196, 98, 56];
const GREY: Rgb = [112, 112, 136];

// ---------- Stollenflitzer ----------

const RAIL: f32 = 80.0;
const CART: f32 = 34.0;
const CART_W: f32 = 14.0;
const HOP: f32 = 135.0;
const PULL: f32 = 420.0;
/// Länge des Stollens in Pixeln.
const TUNNEL: f32 = 5200.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Bar {
    /// Fehlende Schienen
    Gap,
    Rock,
    /// Tief hängender Balken
    Beam,
    /// Kristall in dieser Höhe
    Gem(f32),
}

pub struct Mine {
    seed: u32,
    way: f32,
    /// Höhe über den Schienen
    up: f32,
    vy: f32,
    duck: bool,
    want: f32,
    next: f32,
    count: i32,
    bars: Vec<(f32, f32, Bar)>,
}

impl Mine {
    fn new(seed: u32) -> Self {
        Mine { seed, way: 0.0, up: 0.0, vy: 0.0, duck: false, want: 0.0, next: 200.0, count: 0, bars: Vec::new() }
    }

    fn speed(&self) -> f32 {
        62.0 + 58.0 * (self.way / TUNNEL).min(1.0)
    }

    fn step(&mut self, r: &mut Round, mv: Vec2, press: bool, dt: f32) {
        let speed = self.speed();
        self.way += speed * dt;
        while self.next < self.way + W as f32 + 20.0 && self.next < TUNNEL - 60.0 {
            let k = hash(self.count, 3, self.seed);
            let (kind, wide) = match k % 3 { 0 => (Bar::Gap, speed * (0.24 + 0.10 * unit(k >> 5))), 1 => (Bar::Rock, 8.0), _ => (Bar::Beam, 10.0) };
            self.bars.push((self.next, wide, kind));
            let room = speed * (1.2 + 0.6 * unit(k >> 9));
            let high = if (k >> 3).is_multiple_of(2) { 5.0 } else { 22.0 };
            self.bars.extend((0..3).map(|g| (self.next + wide + room * 0.5 + g as f32 * 9.0 - 9.0, 5.0, Bar::Gem(high))));
            self.next += wide + room;
            self.count += 1;
        }
        self.want = if press { 0.12 } else { self.want - dt };
        if self.up <= 0.0 && self.want > 0.0 {
            (self.vy, self.want) = (HOP, 0.0);
            r.noises.push(Noise::Pop);
        }
        self.duck = mv.y > 0.5;
        self.vy -= PULL * if self.duck { 1.8 } else { 1.0 } * dt;
        self.up += self.vy * dt;
        if self.up <= 0.0 {
            (self.up, self.vy) = (0.0, 0.0);
        }
        let (a, b) = (self.way + CART, self.way + CART + CART_W);
        let tall = if self.duck { 8.0 } else { 15.0 };
        let (up, safe) = (self.up, r.safe > 0.0);
        let mut hurt = false;
        self.bars.retain(|(x, wide, kind)| {
            let over = b > *x && a < x + wide;
            match kind {
                Bar::Gem(h) if over && up < h + 5.0 && up + tall > *h => {
                    r.score += 5;
                    r.noises.push(Noise::Coin);
                    return false;
                }
                Bar::Gap => hurt |= up <= 0.0 && (a + b) / 2.0 > *x && (a + b) / 2.0 < x + wide,
                Bar::Rock => hurt |= over && up < 6.0,
                Bar::Beam => hurt |= over && up + tall > 10.0,
                _ => {}
            }
            x + wide > a - 60.0
        });
        if hurt && !safe {
            r.hurt();
            self.vy = HOP * 0.8;
        }
        if self.way >= TUNNEL {
            r.score += 100 + 25 * r.lives;
            r.end = Some(true);
        }
    }

    /// Fährt von selbst: rechtzeitig ducken und springen.
    fn pilot(&self) -> (Vec2, bool) {
        let nose = self.way + CART + CART_W;
        let next = self.bars.iter().find(|(x, w, k)| !matches!(k, Bar::Gem(_)) && x + w > nose - CART_W);
        let Some((x, _, k)) = next else { return (Vec2::ZERO, false) };
        let duck = *k == Bar::Beam && x - nose < 14.0;
        (vec2(0.0, duck as i32 as f32), *k != Bar::Beam && self.up <= 0.0 && x - nose < self.speed() * 0.09)
    }

    fn draw(&self, c: &mut Canvas, r: &Round) {
        c.rect(0, 0, W, H, [34, 26, 48]);
        // Fels im Hintergrund zieht langsamer vorbei
        for k in 0..14 {
            let h = hash(k, 1, 9);
            let x = (unit(h) * 200.0 - self.way * 0.35).rem_euclid(200.0) as i32 - 20;
            c.rect(x, 20 + (h >> 8) as i32 % 48, 6 + (h >> 4) as i32 % 12, 3, [48, 38, 64]);
        }
        c.rect(0, 9, W, 7, [62, 46, 54]);
        c.rect(0, RAIL as i32 + 3, W, H, [62, 46, 54]);
        let s = |x: f32| (x - self.way) as i32;
        for k in 0..24 {
            let x = (k as f32 * 8.0 - self.way % 8.0) as i32;
            c.rect(x, RAIL as i32 + 2, 4, 2, RUST);
        }
        c.rect(0, RAIL as i32, W, 2, [176, 180, 200]);
        for (x, wide, kind) in &self.bars {
            let (x, wide) = (s(*x), *wide as i32);
            match kind {
                Bar::Gap => c.rect(x, RAIL as i32, wide, H, NIGHT),
                Bar::Rock => {
                    c.rect(x, RAIL as i32 - 5, 8, 5, GREY);
                    c.rect(x + 2, RAIL as i32 - 7, 4, 2, [150, 150, 172]);
                }
                Bar::Beam => {
                    c.rect(x + 3, 16, 4, RAIL as i32 - 32, [104, 66, 46]);
                    c.rect(x, RAIL as i32 - 16, wide, 6, RUST);
                }
                Bar::Gem(h) => {
                    let y = (RAIL - h) as i32;
                    c.rect(x + 1, y - 5, 3, 5, TEAL);
                    c.rect(x, y - 4, 5, 3, TEAL);
                    c.rect(x + 2, y - 4, 1, 1, CREAM);
                }
            }
        }
        let gate = s(TUNNEL) + CART as i32;
        c.rect(gate, 16, 40, RAIL as i32 - 16, [250, 232, 160]);
        if r.blink() {
            let (x, y) = (CART as i32, (RAIL - self.up) as i32);
            let head = if self.duck { 8 } else { 15 };
            // Maulwurf mit Helmlampe, davor die Lore
            c.rect(x + 3, y - head, 8, head - 3, [92, 80, 104]);
            c.rect(x + 3, y - head, 8, 2, GOLD);
            c.rect(x + 11, y - head, 2, 2, CREAM);
            c.rect(x + 11, y - head + 3, 2, 2, PINK);
            c.rect(x, y - 7, 14, 5, [58, 124, 176]);
            c.rect(x + 1, y - 2, 3, 2, CREAM);
            c.rect(x + 10, y - 2, 3, 2, CREAM);
        }
        c.rect(50, 3, 60, 2, GREY);
        c.rect(50, 3, (60.0 * (self.way / TUNNEL).min(1.0)) as i32, 2, TEAL);
    }
}

// ---------- Funkelwerk ----------

const TILE: f32 = 8.0;
/// `#` Boden, `H` Leiter, `*` Zahnrad, `o` Funke auf Streife, `S` Start
const FLOORS: [[&str; 12]; 3] = [
    [
        "....................",
        ".*......*........*..",
        "#####H#######.######",
        ".....H..............",
        "..*..H....o.....*...",
        "###.######H#########",
        "..........H.........",
        ".*........H...o...*.",
        "###H############.###",
        "...H................",
        "S..H.....*.....*....",
        "####################",
    ],
    [
        "....................",
        "*......o....*......*",
        "###.####H#####.##H##",
        "........H........H..",
        "...*....H..o.....H..",
        "##H##########..#####",
        "..H.................",
        "..H...*...o......*..",
        "######..#######H####",
        "...............H....",
        "S.....*....o...H..*.",
        "####################",
    ],
    [
        "....................",
        "..*....*..o....*...*",
        "##.H###.#####.###H##",
        "...H.............H..",
        "*..H.....*..o....H.*",
        "######H###..########",
        "......H.............",
        "..*...H..o.....*....",
        "H####.#####H###..###",
        "H..........H........",
        "H..*..o....H....S..*",
        "####################",
    ],
];

#[derive(Clone, Copy)]
struct Bot {
    /// Fußpunkt, Mitte
    pos: Vec2,
    vel: Vec2,
    ground: bool,
    climb: bool,
    left: bool,
}

pub struct Works {
    level: usize,
    bot: Bot,
    cogs: Vec<Vec2>,
    /// Ort und Laufrichtung
    sparks: Vec<(Vec2, f32)>,
    want: f32,
    t: f32,
}

fn tile(level: usize, x: f32, y: f32) -> u8 {
    let (i, j) = ((x / TILE).floor(), (y / TILE).floor());
    if i < 0.0 || j < 0.0 || i >= 20.0 || j >= 12.0 { b'.' } else { FLOORS[level][j as usize].as_bytes()[i as usize] }
}

/// Fußpunkte aller Felder mit diesem Zeichen.
fn marks(level: usize, sign: u8) -> Vec<Vec2> {
    let at = |j: usize, i: usize| vec2(i as f32 * TILE + 4.0, j as f32 * TILE + TILE);
    FLOORS[level].iter().enumerate().flat_map(|(j, row)| row.bytes().enumerate().filter(|(_, c)| *c == sign).map(move |(i, _)| at(j, i))).collect()
}

/// Trägt die Oberkante dieses Felds? Boden und oberes Leiterende.
fn holds(level: usize, x: f32, y: f32) -> bool {
    match tile(level, x, y) { b'#' => true, b'H' => tile(level, x, y - TILE) != b'H', _ => false }
}

impl Bot {
    fn new(level: usize) -> Self {
        Bot { pos: marks(level, b'S')[0], vel: Vec2::ZERO, ground: true, climb: false, left: false }
    }

    /// Ein Schritt; liefert, ob gerade abgesprungen wurde.
    fn step(&mut self, level: usize, mv: Vec2, jump: bool, dt: f32) -> bool {
        let mut hop = false;
        let middle = (self.pos.x / TILE).floor() * TILE + 4.0;
        let aligned = (self.pos.x - middle).abs() < 3.5;
        let above = tile(level, self.pos.x, self.pos.y - 0.5) == b'H';
        let below = tile(level, self.pos.x, self.pos.y + 0.5) == b'H';
        if !self.climb && aligned && ((mv.y < -0.5 && above) || (mv.y > 0.5 && below && self.ground)) {
            self.climb = true;
        }
        if self.climb {
            self.pos.x = middle;
            self.vel = Vec2::ZERO;
            let was = self.pos.y;
            self.pos.y += if mv.y.abs() > 0.5 { mv.y.signum() * 34.0 * dt } else { 0.0 };
            self.ground = false;
            if jump {
                (self.climb, self.vel.y, hop) = (false, -60.0, true);
            } else if tile(level, middle, self.pos.y - 0.01) != b'H' && tile(level, middle, was - 0.01) == b'H' && mv.y < 0.0 {
                // Oben angekommen
                self.pos.y = (self.pos.y / TILE).round() * TILE;
                (self.climb, self.ground) = (false, true);
            } else if mv.y > 0.5 && tile(level, middle, self.pos.y + 0.01) != b'H' {
                self.climb = false;
            }
            return hop;
        }
        self.vel.x = if mv.x.abs() > 0.3 { mv.x.signum() * 44.0 } else { 0.0 };
        if self.vel.x != 0.0 {
            self.left = self.vel.x < 0.0;
        }
        if self.ground && jump {
            (self.vel.y, self.ground, hop) = (-98.0, false, true);
        }
        self.vel.y = (self.vel.y + 300.0 * dt).min(130.0);
        self.pos.x = (self.pos.x + self.vel.x * dt).clamp(3.0, W as f32 - 3.0);
        let (was, now) = (self.pos.y, self.pos.y + self.vel.y * dt);
        self.pos.y = now;
        self.ground = false;
        // Böden tragen nur von oben
        let edge = (now / TILE).floor() * TILE;
        if self.vel.y >= 0.0 && was <= edge + 0.01 && [-2.0, 2.0].iter().any(|x| holds(level, self.pos.x + x, edge + 0.5)) {
            (self.pos.y, self.vel.y, self.ground) = (edge, 0.0, true);
        }
        hop
    }

    fn touches(&self, q: Vec2, r: f32) -> bool {
        (self.pos.x - q.x).abs() < r && (self.pos.y - q.y).abs() < r + 1.0
    }
}

impl Works {
    fn new(level: usize) -> Self {
        Works { level, bot: Bot::new(level), cogs: marks(level, b'*'), sparks: marks(level, b'o').into_iter().map(|p| (p, 1.0)).collect(), want: 0.0, t: 0.0 }
    }

    fn step(&mut self, r: &mut Round, mv: Vec2, press: bool, dt: f32) {
        self.t += dt;
        self.want = if press { 0.10 } else { self.want - dt };
        if self.bot.step(self.level, mv, self.want > 0.0, dt) {
            self.want = 0.0;
            r.noises.push(Noise::Pop);
        }
        let speed = 15.0 + 4.0 * self.level as f32;
        for (p, d) in &mut self.sparks {
            let x = p.x + *d * speed * dt;
            let edge = x + *d * 4.0;
            if (0.0..W as f32).contains(&edge) && matches!(tile(self.level, edge, p.y + 0.5), b'#' | b'H') { p.x = x } else { *d = -*d }
        }
        let (bot, before) = (self.bot, self.cogs.len());
        self.cogs.retain(|q| !bot.touches(*q, 6.0));
        if self.cogs.len() < before {
            r.score += 10;
            r.noises.push(Noise::Coin);
        }
        if r.safe <= 0.0 && self.sparks.iter().any(|(p, _)| bot.touches(*p, 5.0)) {
            r.hurt();
            self.bot = Bot::new(self.level);
        }
        if self.cogs.is_empty() {
            r.score += 50;
            r.safe = 2.0;
            if self.level + 1 < FLOORS.len() {
                r.noises.push(Noise::Found);
                *self = Works::new(self.level + 1);
            } else {
                r.score += 25 * r.lives;
                r.end = Some(true);
            }
        }
    }

    fn draw(&self, c: &mut Canvas, r: &Round) {
        const TOP: i32 = 8;
        c.rect(0, 0, W, H, [18, 34, 46]);
        // Große Räder im Hintergrund
        for (x, y, big) in [(38, 40, 22.0f32), (118, 66, 28.0)] {
            for k in 0..40 {
                let a = k as f32 / 40.0 * std::f32::consts::TAU + self.t * 0.2;
                let q = Vec2::from_angle(a) * (big + if k % 4 < 2 { 3.0 } else { 0.0 });
                c.rect(x + q.x as i32, y + q.y as i32, 3, 3, [28, 50, 62]);
            }
        }
        for (j, row) in FLOORS[self.level].iter().enumerate() {
            for (i, ch) in row.bytes().enumerate() {
                let (x, y) = (i as i32 * 8, j as i32 * 8 + TOP);
                if ch == b'#' {
                    c.rect(x, y, 8, 3, [214, 150, 74]);
                    c.rect(x, y + 3, 8, 2, [130, 82, 52]);
                    c.rect(x + 3, y + 1, 1, 1, CREAM);
                } else if ch == b'H' {
                    c.rect(x + 1, y, 1, 8, TEAL);
                    c.rect(x + 6, y, 1, 8, TEAL);
                    c.rect(x + 1, y + 1, 6, 1, TEAL);
                    c.rect(x + 1, y + 5, 6, 1, TEAL);
                }
            }
        }
        for q in &self.cogs {
            let (x, y) = (q.x as i32, q.y as i32 + TOP - 4 + ((self.t * 4.0 + q.x).sin() * 1.2) as i32);
            c.rect(x - 1, y - 3, 2, 6, GOLD);
            c.rect(x - 3, y - 1, 6, 2, GOLD);
            c.rect(x - 2, y - 2, 4, 4, GOLD);
            c.rect(x - 1, y - 1, 2, 2, [18, 34, 46]);
        }
        for (p, _) in &self.sparks {
            let (x, y, k) = (p.x as i32, p.y as i32 + TOP - 4, (self.t * 10.0) as i32 % 2);
            c.rect(x - 1, y - 3 - k, 2, 6 + 2 * k, PINK);
            c.rect(x - 3 - k, y - 1, 6 + 2 * k, 2, PINK);
            c.rect(x - 1, y - 1, 2, 2, CREAM);
        }
        if r.blink() {
            let b = &self.bot;
            let (x, y) = (b.pos.x as i32, b.pos.y as i32 + TOP);
            c.rect(x - 3, y - 6, 6, 5, [226, 232, 240]);
            c.rect(if b.left { x - 3 } else { x }, y - 5, 3, 2, [40, 60, 90]);
            c.rect(x, y - 8, 1, 2, PINK);
            let step = (b.vel.x != 0.0 && (self.t * 12.0) as i32 % 2 == 0) as i32;
            c.rect(x - 3 + step, y - 1, 2, 1, GREY);
            c.rect(x + 1 - step, y - 1, 2, 1, GREY);
        }
        c.text(W / 2 - 14, 1, 1, &format!("WERK {}", self.level + 1), TEAL);
    }
}

// ---------- Konsole ----------

/// Was beide Spiele gemeinsam haben.
struct Round {
    lives: u32,
    score: u32,
    /// Restzeit, in der nichts weh tut
    safe: f32,
    /// Gewonnen oder verloren
    end: Option<bool>,
    noises: Vec<Noise>,
}

impl Round {
    fn hurt(&mut self) {
        self.lives -= 1;
        self.safe = 1.8;
        self.noises.push(Noise::Crack);
        if self.lives == 0 {
            self.end = Some(false);
        }
    }
    fn blink(&self) -> bool {
        self.safe <= 0.0 || (self.safe * 10.0) as i32 % 2 == 0
    }
}

enum Cart {
    Mine(Mine),
    Works(Works),
}

pub struct Console {
    owned: [bool; 2],
    pub records: [u32; 2],
    /// Spiel, das gerade zum ersten Mal durchgespielt wurde
    pub won: Option<usize>,
    pub noises: Vec<Noise>,
    pick: usize,
    run: Option<(Cart, Round)>,
    fresh: bool,
    /// Restzeit, bevor der Schlussbildschirm weggedrückt werden kann
    wait: f32,
    held: bool,
    tilt: i32,
    plays: u32,
    screen: Canvas,
}

impl Console {
    pub fn new(owned: [bool; 2], records: [u32; 2]) -> Self {
        let pick = if owned[0] { 0 } else { 1 };
        // Die Taste vom Einschalten ist noch gedrückt
        Console { owned, records, won: None, noises: Vec::new(), pick, run: None, fresh: false, wait: 0.0, held: true, tilt: 0, plays: 0, screen: Canvas::new(W, H) }
    }

    fn start(&mut self) {
        self.plays += 1;
        self.fresh = false;
        let cart = if self.pick == 0 { Cart::Mine(Mine::new(self.plays * 31 + self.records[0])) } else { Cart::Works(Works::new(0)) };
        self.run = Some((cart, Round { lives: 3, score: 0, safe: 1.5, end: None, noises: Vec::new() }));
        self.noises.push(Noise::Found);
    }

    /// `mv` mit y nach unten, `fire`: Knopf ist gedrückt.
    pub fn step(&mut self, mv: Vec2, fire: bool, dt: f32) {
        let press = fire && !self.held;
        self.held = fire;
        let tilt = if mv.y > 0.5 { 1 } else if mv.y < -0.5 { -1 } else { 0 };
        let moved = tilt != 0 && tilt != self.tilt;
        self.tilt = tilt;
        self.wait -= dt;
        let Some((cart, r)) = &mut self.run else {
            if moved && self.owned[1 - self.pick] {
                self.pick = 1 - self.pick;
                self.noises.push(Noise::Pop);
            }
            if press && self.owned[self.pick] {
                self.start();
            }
            return;
        };
        if r.end.is_some() {
            if press && self.wait <= 0.0 {
                self.run = None;
            }
            return;
        }
        r.safe -= dt;
        match cart {
            Cart::Mine(m) => m.step(r, mv, press, dt),
            Cart::Works(w) => w.step(r, mv, press, dt),
        }
        self.noises.append(&mut r.noises);
        if let Some(good) = r.end {
            self.wait = 0.7;
            self.fresh = r.score > self.records[self.pick];
            self.records[self.pick] = r.score.max(self.records[self.pick]);
            self.noises.push(if good { Noise::Found } else { Noise::Crash });
            if good {
                self.won = Some(self.pick);
            }
        }
    }

    /// Spielt sich selbst vor, für Filmaufnahmen.
    pub fn demo(&mut self, dt: f32) {
        let (mv, fire) = match &self.run {
            None => (Vec2::ZERO, true),
            Some((Cart::Mine(m), _)) => m.pilot(),
            // Einmal quer durchs Werk, mit kleinen Hüpfern
            Some((Cart::Works(w), _)) => (vec2(1.0, 0.0), (w.t * 1.4).fract() < 0.1),
        };
        self.step(mv, fire && !self.held, dt);
    }

    /// Zeichnet Fernseher und Spiel über das ganze Bild.
    pub fn draw(&mut self, out: &mut Canvas, pad: bool) {
        let c = &mut self.screen;
        match &self.run {
            None => {
                c.rect(0, 0, W, H, NIGHT);
                for k in 0..H / 4 {
                    c.rect(0, k * 4, W, 1, [26, 24, 44]);
                }
                c.text_center(8, 2, "SPIELAUSWAHL", GOLD);
                for (k, name) in NAMES.iter().enumerate() {
                    let y = 32 + k as i32 * 26;
                    if k == self.pick {
                        c.rect(10, y - 4, W - 20, 21, [52, 44, 84]);
                    }
                    if self.owned[k] {
                        c.text_center(y, 1, name, if k == self.pick { CREAM } else { GREY });
                        c.text_center(y + 8, 1, &format!("REKORD {}", self.records[k]), TEAL);
                    } else {
                        c.text_center(y, 1, "- - -", GREY);
                        c.text_center(y + 8, 1, "MODUL LIEGT NOCH VERGRABEN", GREY);
                    }
                }
                c.text_center(90, 1, if pad { "A: START   B: AUSSCHALTEN" } else { "LEERTASTE: START   ESC: AUS" }, CREAM);
            }
            Some((cart, r)) => {
                match cart {
                    Cart::Mine(m) => m.draw(c, r),
                    Cart::Works(w) => w.draw(c, r),
                }
                c.text(2, 1, 1, &format!("{}", r.score), CREAM);
                for k in 0..r.lives as i32 {
                    c.rect(W - 7 - k * 7, 2, 5, 4, PINK);
                }
                if let Some(good) = r.end {
                    c.rect(14, 30, W - 28, 44, NIGHT);
                    c.text_center(36, 2, if good { "GESCHAFFT!" } else { "ENDE" }, if good { GOLD } else { PINK });
                    c.text_center(52, 1, &format!("{} PUNKTE", r.score), CREAM);
                    c.text_center(62, 1, if self.fresh { "NEUER REKORD!" } else { "NOCH EINMAL?" }, TEAL);
                } else if r.safe > 0.3 && r.score == 0 && r.lives == 3 {
                    let t = match cart {
                        Cart::Mine(_) => ["KNOPF: SPRINGEN  UNTEN: DUCKEN", "KRISTALLE BRINGEN PUNKTE"],
                        Cart::Works(_) => ["SAMMLE ALLE ZAHNRÄDER", "LEITERN: HOCH UND RUNTER"],
                    };
                    c.rect(14, 36, W - 28, 21, NIGHT);
                    c.text_center(40, 1, t[0], CREAM);
                    c.text_center(49, 1, t[1], CREAM);
                }
            }
        }
        out.clear();
        out.shade(210);
        let s = ((out.w - 8) / W).min((out.h - 8) / H).max(1);
        let (x0, y0) = ((out.w - W * s) / 2, (out.h - H * s) / 2);
        // Gehäuse aus Holz, dunkler Rahmen um die Röhre
        out.rect(x0 - 14, y0 - 12, W * s + 28, H * s + 24, [104, 66, 42]);
        out.rect(x0 - 12, y0 - 10, W * s + 24, H * s + 20, [134, 86, 52]);
        out.rect(x0 - 5, y0 - 5, W * s + 10, H * s + 10, [30, 28, 34]);
        for y in 0..H {
            for x in 0..W {
                // Ecken der Bildröhre sind rund
                let (dx, dy) = (x.min(W - 1 - x), y.min(H - 1 - y));
                if dx + dy < 3 {
                    continue;
                }
                let i = ((y * W + x) * 4) as usize;
                let p = [self.screen.px[i], self.screen.px[i + 1], self.screen.px[i + 2]];
                out.rect(x0 + x * s, y0 + y * s, s, s, p);
                if s > 1 {
                    out.rect(x0 + x * s, y0 + y * s + s - 1, s, 1, p.map(|v| (v as u32 * 4 / 5) as u8));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const DT: f32 = 1.0 / 120.0;

    /// Alle Zahnräder sind mit den echten Bewegungen erreichbar.
    #[test]
    fn every_cog_can_be_reached() {
        for (level, rows) in FLOORS.iter().enumerate() {
            assert!(rows.iter().all(|r| r.len() == 20));
            let mut left = marks(level, b'*');
            let key = |b: &Bot| ((b.pos.x / 2.0) as i32, (b.pos.y / 2.0) as i32, (b.vel.y / 20.0) as i32, b.ground, b.climb);
            let first = Bot::new(level);
            let (mut seen, mut todo) = (HashSet::from([key(&first)]), VecDeque::from([first]));
            while let Some(b) = todo.pop_front() {
                for (x, y, jump) in [(1.0, 0.0, false), (-1.0, 0.0, false), (0.0, -1.0, false), (0.0, 1.0, false), (0.0, 0.0, false), (1.0, 0.0, true), (-1.0, 0.0, true)] {
                    let mut n = b;
                    for k in 0..8 {
                        n.step(level, vec2(x, y), jump && k == 0, DT);
                        assert!(n.pos.y <= 88.01, "Werk {level}: durch den Boden gefallen");
                        left.retain(|q| !n.touches(*q, 6.0));
                    }
                    if seen.insert(key(&n)) {
                        todo.push_back(n);
                    }
                }
            }
            assert!(left.is_empty(), "Werk {level}: unerreichbar {left:?}");
        }
    }

    /// Wer rechtzeitig springt und sich duckt, kommt immer durch den Stollen.
    #[test]
    fn the_mine_can_be_beaten() {
        for seed in 0..40 {
            let mut m = Mine::new(seed);
            let mut r = Round { lives: 3, score: 0, safe: 0.0, end: None, noises: Vec::new() };
            for _ in 0..120 * 90 {
                let (mv, jump) = m.pilot();
                m.step(&mut r, mv, jump, DT);
                if r.end.is_some() {
                    break;
                }
            }
            assert_eq!((r.end, r.lives), (Some(true), 3), "Stollen {seed} bei {}", m.way);
        }
    }

    /// Auswahl zeigt nur vorhandene Module, eine Runde endet und merkt sich den Rekord.
    #[test]
    fn modules_menu_and_records() {
        let mut out = Canvas::new(480, 270);
        let mut c = Console::new([false, true], [0, 0]);
        c.step(Vec2::ZERO, true, DT);
        assert!(c.run.is_none(), "die Einschalttaste startet noch nichts");
        c.step(vec2(0.0, 1.0), false, DT);
        assert_eq!(c.pick, 1, "fehlendes Modul ist nicht wählbar");
        let mut c = Console::new([true, true], [0, 0]);
        c.step(Vec2::ZERO, false, DT);
        c.step(Vec2::ZERO, true, DT);
        assert!(c.run.is_some());
        for _ in 0..120 * 60 {
            c.step(Vec2::ZERO, false, DT);
        }
        assert!(c.run.as_ref().is_some_and(|(_, r)| r.end == Some(false)), "ohne Zutun verloren");
        c.draw(&mut out, true);
        c.step(Vec2::ZERO, true, DT);
        assert!(c.run.is_none());
        for (w, h) in [(480, 270), (160, 120), (900, 300)] {
            c.draw(&mut Canvas::new(w, h), false);
        }
    }

    /// Wildes Drücken bringt nichts zum Absturz.
    #[test]
    fn random_buttons_are_safe() {
        let mut out = Canvas::new(480, 270);
        for seed in 0..6 {
            let mut c = Console::new([true, true], [0, 0]);
            for i in 0..120 * 60 {
                let h = hash(i / 17, 5, seed);
                c.step(vec2((h % 3) as f32 - 1.0, (h >> 4) as i32 as f32 % 3.0 - 1.0), (h >> 9).is_multiple_of(3), DT);
                if i % 600 == 0 {
                    c.draw(&mut out, false);
                }
            }
        }
    }
}
