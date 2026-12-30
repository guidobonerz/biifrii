//! Spielfigur: Laufen, Springen, Klettern, Schwimmen, Bälle treten.

use crate::world::World;

/// Eingabe eines Simulationsschritts; Achsen -1..1, y nach unten positiv.
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub jump: bool,
    pub jump_held: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum State {
    Ground,
    Air,
    Climb,
    Swim,
}

const HALF: f32 = 6.0; // halbe Körperbreite
const HEIGHT: f32 = 44.0;
const STEP: f32 = 10.0; // so hohe Stufen werden einfach überlaufen
const RUN: f32 = 135.0;
const SWIM: f32 = 80.0;
const CLIMB: f32 = 80.0;
const GRAVITY: f32 = 720.0;
const JUMP: f32 = 285.0;
const FLOAT: f32 = 16.0; // Tiefe der Füße unter dem Wasserspiegel beim Schwimmen
/// Tiefer als so weit unter die Schluchtkante kommt die Figur nie.
pub const GORGE_LIMIT: f32 = 80.0;

pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub dir: f32,
    pub state: State,
    /// Animationsfortschritt (Sekunden, bzw. zurückgelegte Pixel beim Laufen/Klettern).
    pub anim: f32,
    pub kick_t: f32,
    pub kicks: u32,
    pub splash: bool,
    /// Optischer Versatz, der Sprünge der Position (Kante hochziehen) glättet.
    pub off: (f32, f32),
    coyote: f32,
    buffer: f32,
}

impl Player {
    pub fn new(world: &World) -> Self {
        Player {
            x: 20.0,
            y: world.ground(20.0),
            vx: 0.0,
            vy: 0.0,
            dir: 1.0,
            state: State::Ground,
            anim: 0.0,
            kick_t: 0.0,
            kicks: 0,
            splash: false,
            off: (0.0, 0.0),
            coyote: 0.0,
            buffer: 0.0,
        }
    }

    fn set(&mut self, s: State) {
        if self.state != s {
            self.splash |= s == State::Swim;
            self.state = s;
            self.anim = 0.0;
        }
    }

    /// Verschiebt horizontal; liefert die Seite einer Wand, falls eine blockiert.
    fn move_x(&mut self, w: &World, dx: f32) -> Option<f32> {
        if dx == 0.0 {
            return None;
        }
        let d = dx.signum();
        self.x += dx;
        let end = (self.x + d * HALF).floor() as i32;
        let mut c = (self.x - dx).floor() as i32;
        loop {
            if w.col(c).y < self.y - STEP {
                self.x = if d > 0.0 { c as f32 - HALF - 0.01 } else { c as f32 + 1.0 + HALF + 0.01 };
                self.vx = 0.0;
                return Some(d);
            }
            if c == end {
                return None;
            }
            c += d as i32;
        }
    }

    fn accelerate(&mut self, target: f32, rate: f32, dt: f32) {
        let dv = target - self.vx;
        self.vx += dv.clamp(-rate * dt, rate * dt);
    }

    fn grab(&mut self, side: f32) {
        self.dir = side;
        self.vx = 0.0;
        self.vy = 0.0;
        self.set(State::Climb);
    }

    fn jump(&mut self, v: f32) {
        self.vy = -v;
        self.buffer = 0.0;
        self.coyote = 0.0;
        self.set(State::Air);
    }

    pub fn update(&mut self, w: &World, i: &Input, dt: f32) {
        self.buffer = if i.jump { 0.12 } else { self.buffer - dt };
        self.coyote -= dt;
        self.kick_t -= dt;
        let k = (-14.0 * dt).exp();
        self.off = (self.off.0 * k, self.off.1 * k);
        if i.x.abs() > 0.2 && self.state != State::Climb {
            self.dir = i.x.signum();
        }
        match self.state {
            State::Ground => self.ground(w, i, dt),
            State::Air => self.air(w, i, dt),
            State::Climb => self.climb(w, i, dt),
            State::Swim => self.swim(w, i, dt),
        }
        self.y = self.y.min(w.ground(self.x));
    }

    fn ground(&mut self, w: &World, i: &Input, dt: f32) {
        self.accelerate(i.x * RUN, 900.0, dt);
        self.anim += if self.vx.abs() > 8.0 { self.vx.abs() * dt } else { dt };
        if let Some(side) = self.move_x(w, self.vx * dt)
            && i.x * side > 0.3 && i.y < 0.5 {
                self.grab(side);
                return;
            }
        if self.buffer > 0.0 {
            self.jump(JUMP);
            return;
        }
        let c = w.at(self.x);
        if c.y - self.y > 6.0 {
            self.vy = 0.0;
            self.coyote = 0.1;
            self.set(State::Air);
            return;
        }
        self.y = c.y;
        if c.water.is_some_and(|l| self.y > l + FLOAT + 2.0) {
            self.vy = 0.0;
            self.set(State::Swim);
        }
    }

    fn air(&mut self, w: &World, i: &Input, dt: f32) {
        self.anim += dt;
        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.jump(JUMP);
        }
        // Taste kurz tippen = kleiner Sprung.
        let g = if self.vy < 0.0 && !i.jump_held { GRAVITY * 2.0 } else { GRAVITY };
        self.vy = (self.vy + g * dt).min(420.0);
        self.accelerate(i.x * RUN, 650.0, dt);

        let gorge = w.at(self.x).gorge;
        if let Some(rim) = gorge {
            // Nicht abstürzen: Die Figur rettet sich an die Wand.
            if self.y > rim + 34.0 {
                let side = if i.x.abs() > 0.3 { i.x.signum() } else { self.nearest_wall(w) };
                self.vx = side * 160.0;
                self.vy = self.vy.min(50.0);
            }
        }
        if let Some(side) = self.move_x(w, self.vx * dt) {
            let in_gorge = gorge.is_some_and(|rim| self.y > rim + STEP);
            if in_gorge || i.x * side > 0.3 {
                self.grab(side);
                return;
            }
        }
        self.y += self.vy * dt;
        let c = w.at(self.x);
        if self.vy >= 0.0 && self.y >= c.y {
            self.off.1 += self.y - c.y;
            self.y = c.y;
            self.vy = 0.0;
            self.set(State::Ground);
        } else if self.y > c.y {
            self.y = c.y; // im Steigen einen Hang gestreift
        }
        if let Some(l) = c.water
            && self.y > l + FLOAT + 2.0 && c.y > l + FLOAT + 2.0 {
                self.vy *= 0.4;
                self.set(State::Swim);
            }
    }

    fn nearest_wall(&self, w: &World) -> f32 {
        let c = self.x.floor() as i32;
        (1..200)
            .find_map(|d| {
                if w.col(c + d).gorge.is_none() {
                    Some(1.0)
                } else if w.col(c - d).gorge.is_none() {
                    Some(-1.0)
                } else {
                    None
                }
            })
            .unwrap_or(1.0)
    }

    fn climb(&mut self, w: &World, i: &Input, dt: f32) {
        let side = self.dir;
        if self.buffer > 0.0 {
            if i.x * side > 0.3 {
                self.vx = 0.0;
                self.jump(190.0); // Satz nach oben, greift danach wieder zu
            } else {
                self.vx = -side * 140.0;
                self.dir = -side;
                self.jump(230.0);
            }
            return;
        }
        let v = if i.y > 0.5 {
            1.0
        } else if i.y < -0.3 || i.x * side > 0.3 {
            -1.0
        } else {
            0.0
        };
        self.y += v * CLIMB * dt;
        self.anim += v.abs() * CLIMB * dt;

        let edge = self.x + side * (HALF + 1.5);
        let top = w.ground(edge);
        if self.y <= top + 2.0 {
            let (ox, oy) = (self.x, self.y);
            self.x = edge + side * 3.0;
            self.y = w.ground(self.x);
            self.off = (ox - self.x, oy - self.y);
            self.set(State::Ground);
            return;
        }
        let c = w.at(self.x);
        if let Some(rim) = c.gorge {
            self.y = self.y.min(rim + GORGE_LIMIT);
        } else if i.x * side < -0.3 {
            self.set(State::Air); // weg von der Wand gedrückt: loslassen
            return;
        }
        if self.y >= c.y {
            self.y = c.y;
            if v > 0.0 {
                self.set(State::Ground);
            }
        }
    }

    fn swim(&mut self, w: &World, i: &Input, dt: f32) {
        self.accelerate(i.x * SWIM, 260.0, dt);
        self.anim += dt * (0.45 + 0.55 * (self.vx.abs() / SWIM).min(1.0));
        self.move_x(w, self.vx * dt);
        let c = w.at(self.x);
        let Some(l) = c.water else {
            self.y = c.y;
            self.set(State::Ground);
            return;
        };
        let target = if i.y > 0.5 { 65.0 } else { ((l + FLOAT - self.y) * 6.0).clamp(-90.0, 90.0) };
        self.vy += (target - self.vy) * (8.0 * dt).min(1.0);
        self.y = (self.y + self.vy * dt).min(c.y);
        if self.buffer > 0.0 && self.y < l + FLOAT + 8.0 {
            self.splash = true;
            self.jump(245.0);
        } else if c.y < l + FLOAT - 2.0 {
            self.off.1 += self.y - c.y;
            self.y = c.y;
            self.set(State::Ground);
        }
    }

    /// Tritt Bälle weg, die die Figur beim Bewegen berührt; bremst nie ab.
    pub fn kick(&mut self, w: &mut World) {
        if self.vx.abs() < 25.0 {
            return;
        }
        let d = self.vx.signum();
        for b in &mut w.balls {
            let ahead = (b.x - self.x) * d;
            let reach = HALF + b.r + 3.0;
            let hit = ahead > -4.0 && ahead < reach && b.y - b.r < self.y + 2.0 && b.y + b.r > self.y - HEIGHT;
            if hit && b.cooldown <= 0.0 {
                let wild = ((b.x * 7.3).sin() + 1.0) * 0.5;
                b.vx = self.vx * 1.1 + d * (110.0 + 90.0 * wild);
                b.vy = -(130.0 + 130.0 * (1.0 - wild));
                b.cooldown = 0.35;
                self.kicks += 1;
                self.kick_t = 0.32;
            }
        }
    }
}
