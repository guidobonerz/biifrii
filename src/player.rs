//! Spielfigur: Gehen, Rennen, Springen, Klettern, Schwimmen, Treten, Schieben.

use crate::sports::Sports;
use crate::things::{self, Kind, Things, flat};
use crate::world::{STEEP, WATER, World, smooth};
use macroquad::math::{Quat, Vec2, Vec3, vec2, vec3};

/// Eingabe eines Schritts. `dir` ist schon in Weltrichtung gedreht (Länge 0..1).
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub dir: Vec2,
    pub run: bool,
    /// Stein werfen.
    pub toss: bool,
    /// Mit dem Spaten graben.
    pub dig: bool,
    pub jump: bool,
    pub jump_held: bool,
    pub dive: bool,
    /// Aktionstaste gehalten: Putten, Ball aufnehmen, Werfen.
    pub act: bool,
    /// Farbkugel schießen, Werkzeug wechseln
    pub shoot: bool,
    /// Gegenstand wechseln: -1 oder 1
    pub cycle: i32,
    /// Am Steuer: Lenkung und Gas, unabhängig von der Kamera
    pub drive: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum State {
    Ground,
    Air,
    Climb,
    Swim,
    /// Zieht sich über eine Kante hoch.
    Mantle,
    /// Sitzt in einem Fahrzeug
    Drive,
    /// Fliegt nach einem Energydrink.
    Fly,
    /// Hängt am Fallschirm.
    Chute,
    /// Fährt Ski oder Schlitten.
    Slide,
    /// Sitzt im Sessellift.
    Lift,
    /// Reitet auf einer Kuh.
    Cow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Board {
    Ski,
    Sled,
}

/// Bewegung der Arme beim Spielen und Arbeiten, mit Fortschritt 0..1.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Gesture {
    #[default]
    None,
    Putt(f32),
    Throw(f32),
    Chop(f32),
    Pick(f32),
    Drive(f32),
    Stone(f32),
    Dig(f32),
    Hammer(f32),
    Bat(f32),
    Saw(f32),
    Spray(f32),
    Shoot(f32),
    Search(f32),
    /// Wirft eine Ente.
    Fling(f32),
    /// Drückt die Fernbedienung.
    Click(f32),
    /// Zündet eine Lunte an.
    Light(f32),
    /// Wirft eine Münze ein.
    Coin(f32),
    /// Trinkt eine Dose aus.
    Drink(f32),
    /// Zielt und schießt mit der Harpune.
    Spear(f32),
    /// Hält die Angel.
    Angle(f32),
    /// Hantiert am Boden, an der Feuerstelle.
    Work(f32),
    /// Isst einen Fisch.
    Eat(f32),
    /// Schneidet Schilf und schnitzt.
    Carve(f32),
    /// Hackt mit der Machete.
    Hack(f32),
    /// Spannt den Bogen (0..1), negativ: gerade geschossen.
    Bow(f32),
    /// Spielt Flöte.
    Flute(f32),
    /// Hält Salz hin.
    Feed(f32),
    /// Liegt auf dem Rücken; so weit sind Arme und Beine ausgebreitet.
    Angel(f32),
}

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.7;
const WALK: f32 = 3.6;
pub const RUN: f32 = 9.2;
const SWIM: f32 = 3.0;
const PUSH: f32 = 2.1;
/// Fliegen: Tempo, Steigen und Sinken, Höhe über dem Gelände
pub const FLY: f32 = 12.0;
const LIFT: f32 = 6.5;
pub const CEILING: f32 = 24.0;
const CLIMB: f32 = 2.3;
/// Dauer eines Kletterzyklus (rechter und linker Zug) und des Hochziehens.
pub const CLIMB_CYCLE: f32 = 1.15;
pub const MANTLE: f32 = 0.95;
/// So hoch über den Füßen greifen die Hände eine Kante.
const REACH: f32 = 1.95;
const GRAVITY: f32 = 19.0;
const JUMP: f32 = 7.8;
/// Zusätzliche Sprungkraft bei vollem Lauf.
const LEAP: f32 = 1.9;
/// Tiefe der Füße unter Wasser beim Schwimmen.
const FLOAT: f32 = 1.15;
/// So tief unter die Schluchtkante kommt die Figur höchstens.
pub const GORGE_LIMIT: f32 = 4.0;
/// Ab dieser Tiefe zählt ein Riss als Schlucht.
pub const GORGE_DEPTH: f32 = 5.0;

pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Blickrichtung in der Ebene.
    pub face: Vec2,
    pub state: State,
    /// Animationsfortschritt: Meter beim Bewegen, sonst Sekunden.
    pub anim: f32,
    pub kick_t: f32,
    pub kicks: u32,
    pub push_t: f32,
    pub pushed: f32,
    pub splash: bool,
    pub landed: bool,
    pub gesture: Gesture,
    /// Stauchen (<0) und Strecken (>0) der Figur, federt zurück.
    pub squash: f32,
    squash_v: f32,
    /// Geglättete Beschleunigung: Die Figur legt sich in Kurven.
    pub lean: Vec2,
    /// Restzeit der Landehocke.
    pub land_t: f32,
    /// Bremst scharf oder wechselt die Richtung.
    pub skid: bool,
    /// Hängt mit gestreckten Armen an einer Kante.
    pub hanging: bool,
    /// Fahrzeug, Neigung und Lenkung auf dem Sitz
    pub ride: Option<usize>,
    pub tilt: Quat,
    pub steer: f32,
    /// Trägt Badesachen.
    pub suit: bool,
    /// Taucht: schwebt unter Wasser, bis die Sprungtaste nach oben führt.
    pub deep: bool,
    /// Trägt Lederjacke, Fliegerkappe und Brille.
    pub pilot: bool,
    /// Trägt Winterkleidung.
    pub coat: bool,
    /// Liegt auf dem Rücken (0..1)
    pub lie: f32,
    /// Höhe, von der aus zuletzt abgesprungen wurde
    pub from: f32,
    /// Sessel im Lift
    pub chair: Option<usize>,
    pub board: Option<Board>,
    /// Abfahrt: Höhe am Anfang, Spitzentempo, Zeit in der Luft
    begin: f32,
    top: f32,
    hop: f32,
    /// Gerade beendete Abfahrt: Höhenmeter und Spitzentempo
    pub done: Option<(f32, f32)>,
    /// Gelandeter Salto auf Ski oder Schlitten
    pub flipped: bool,
    /// Gegen einen Baum gefahren
    pub bumped: bool,
    /// So weit ist der Fallschirm offen (0..1).
    pub canopy: f32,
    /// Verbleibende Flugzeit in Sekunden, läuft nur in der Luft
    pub flight: f32,
    /// Drehung beim Sprung ins Wasser (nach vorn) und offene Salti
    pub roll: f32,
    turns: u32,
    /// Höchster Punkt des laufenden Sprungs
    apex: f32,
    /// Gerade eingetaucht: Fallhöhe und Salti
    pub dived: Option<(f32, u32)>,
    /// Leiter: Fuß, Oberkante, Richtung
    ladder: Option<(Vec3, f32, Vec2)>,
    /// Start und Ziel beim Hochziehen.
    mantle: (Vec3, Vec3),
    coyote: f32,
    buffer: f32,
    /// Rettungsrichtung beim Sturz in eine Schlucht.
    rescue: Option<Vec2>,
    still: f32,
}

impl Player {
    pub fn new(w: &World) -> Self {
        Player {
            pos: vec3(0.5, w.height(0.5, 0.5), 0.5),
            vel: Vec3::ZERO,
            face: vec2(0.0, -1.0),
            state: State::Ground,
            anim: 0.0,
            kick_t: 0.0,
            kicks: 0,
            push_t: 0.0,
            pushed: 0.0,
            splash: false,
            landed: false,
            gesture: Gesture::None,
            squash: 0.0,
            squash_v: 0.0,
            lean: Vec2::ZERO,
            land_t: 0.0,
            skid: false,
            hanging: false,
            ride: None,
            tilt: Quat::IDENTITY,
            steer: 0.0,
            suit: false,
            deep: false,
            pilot: false,
            coat: false,
            lie: 0.0,
            from: 0.0,
            chair: None,
            board: None,
            begin: 0.0,
            top: 0.0,
            hop: 0.0,
            done: None,
            flipped: false,
            bumped: false,
            canopy: 0.0,
            flight: 0.0,
            roll: 0.0,
            turns: 0,
            apex: 0.0,
            dived: None,
            ladder: None,
            mantle: (Vec3::ZERO, Vec3::ZERO),
            coyote: 0.0,
            buffer: 0.0,
            rescue: None,
            still: 0.0,
        }
    }

    pub fn speed(&self) -> f32 {
        flat(self.vel).length()
    }

    /// Dreht gerade einen Salto?
    pub fn tucked(&self) -> bool {
        self.roll < self.turns as f32 * std::f32::consts::TAU - 0.4
    }

    pub fn enter(&mut self, s: State) {
        self.set(s);
        self.gesture = Gesture::None;
    }

    fn set(&mut self, s: State) {
        if self.state != s {
            if s == State::Swim && self.state == State::Air && self.apex > WATER + 2.4 {
                self.dived = Some((self.apex - WATER, self.turns));
            }
            if s == State::Air {
                self.apex = self.pos.y;
                self.turns = 0;
                self.roll = 0.0;
            } else if s == State::Swim {
                self.roll %= std::f32::consts::TAU;
            } else {
                self.roll = 0.0;
            }
            if s != State::Climb {
                self.ladder = None;
            }
            self.splash |= s == State::Swim;
            if s == State::Ground && self.state == State::Air && self.vel.y < -3.0 {
                self.landed |= self.vel.y < -6.0;
                self.land_t = 0.17;
                self.squash_v = self.vel.y.max(-14.0) * 0.32;
            }
            self.state = s;
            self.deep = false;
            self.anim = 0.0;
            self.rescue = None;
            self.still = 0.0;
        }
    }

    fn accelerate(&mut self, target: Vec2, rate: f32, dt: f32) {
        let v = flat(self.vel);
        let v = v + (target - v).clamp_length_max(rate * dt);
        self.vel.x = v.x;
        self.vel.z = v.y;
    }

    fn jump(&mut self, v: f32) {
        self.squash_v = 3.4;
        self.set(State::Air);
        self.vel.y = v;
        self.buffer = 0.0;
        self.coyote = 0.0;
    }

    fn grab(&mut self, uphill: Vec2) {
        self.set(State::Climb);
        self.vel = Vec3::ZERO;
        self.face = uphill;
    }

    pub fn update(&mut self, w: &World, t: &mut Things, i: &Input, dt: f32) {
        if matches!(self.state, State::Drive | State::Lift | State::Cow) {
            self.anim += dt;
            self.lean = Vec2::ZERO;
            self.squash = 0.0;
            return;
        }
        self.buffer = if i.jump { 0.12 } else { self.buffer - dt };
        self.coyote -= dt;
        self.kick_t -= dt;
        self.push_t -= dt;
        self.land_t -= dt;
        if self.state != State::Chute {
            self.canopy = (self.canopy - 1.5 * dt).max(0.0);
        }
        self.squash_v += (-260.0 * self.squash - 17.0 * self.squash_v) * dt;
        self.squash = (self.squash + self.squash_v * dt).clamp(-0.28, 0.24);
        let speed_before = flat(self.vel);
        if !matches!(self.state, State::Climb | State::Mantle | State::Slide) && i.dir.length() > 0.15 {
            // Weich in die Laufrichtung drehen
            let a = self.face.angle_between(i.dir);
            self.face = Vec2::from_angle(a * (16.0 * dt).min(1.0)).rotate(self.face).normalize();
        }
        let before = self.pos;
        match self.state {
            State::Ground => self.ground(w, t, i, dt),
            State::Air => self.air(w, t, i, dt),
            State::Climb => self.climb(w, i, dt),
            State::Swim => self.swim(w, i, dt),
            State::Mantle => self.pull_up(dt),
            State::Fly => self.fly(w, t, i, dt),
            State::Chute => self.chute(w, t, i, dt),
            State::Slide => self.slide(w, t, i, dt),
            State::Drive | State::Lift | State::Cow => {}
        }
        let acc = (flat(self.vel) - speed_before) / dt;
        self.lean += (acc - self.lean) * (9.0 * dt).min(1.0);
        self.collide_crates(w, t, i, dt);
        if !matches!(self.state, State::Climb | State::Mantle) {
            for s in &t.solids {
                // Unter einer Decke stößt nur der Kopf an
                if s.roof && self.pos.y < s.low {
                    if self.pos.y > s.low - 1.75 && s.covers(flat(self.pos), 0.0) && self.vel.y > 0.0 {
                        self.vel.y = 0.0;
                        self.pos.y = s.low - 1.75;
                    }
                    continue;
                }
                if let Some(n) = s.push(&mut self.pos, RADIUS) {
                    let into = flat(self.vel).dot(n).min(0.0);
                    self.vel -= vec3(n.x, 0.0, n.y) * into;
                }
            }
        }
        let mut p = self.pos;
        if w.push_out(&mut p, RADIUS) && self.state == State::Slide && self.speed() > 3.0 {
            self.vel *= 0.2;
            self.bumped = true;
        }
        self.pos = p;
        // Nie unter die Oberfläche und nie tiefer in eine Schlucht als erlaubt.
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        self.pos.y = self.pos.y.max(h);
        if rim - h > GORGE_DEPTH && self.pos.y < rim - GORGE_LIMIT {
            let (bh, brim, _) = w.sample(before.x, before.z);
            let was_ok = brim - before.y <= GORGE_LIMIT || brim - bh <= GORGE_DEPTH;
            if was_ok && !matches!(self.state, State::Air | State::Fly | State::Chute) {
                self.pos = before;
                self.vel = Vec3::ZERO;
            } else {
                self.pos.y = rim - GORGE_LIMIT;
                self.vel.y = self.vel.y.max(0.0);
            }
        }
    }

    /// Bergauf-Richtung, falls in Richtung `dir` eine Wand beginnt.
    fn wall(&self, w: &World, dir: Vec2) -> Option<Vec2> {
        let d = dir.normalize_or_zero();
        let q = flat(self.pos) + d * 0.35;
        let rise = (w.height(q.x, q.y) - self.pos.y) / 0.35;
        let g = w.slope(q.x, q.y, 0.3);
        (rise > STEEP && g.dot(d) > 0.0).then(|| g.normalize())
    }

    fn ground(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        let want = i.dir.length();
        let max = if self.push_t > 0.0 {
            PUSH * if i.run { 1.5 } else { 1.0 }
        } else if i.run {
            RUN
        } else {
            WALK
        };
        // Kräftiger Antritt, dann Schwung bis zur Höchstgeschwindigkeit; Richtungswechsel rutschen.
        let turn = flat(self.vel).normalize_or_zero().dot(i.dir);
        self.skid = self.speed() > 5.0 && turn < 0.1;
        let rate = if self.skid {
            30.0
        } else if want < 0.1 {
            26.0
        } else if i.run {
            34.0 - 20.0 * (self.speed() / RUN).min(1.0)
        } else {
            40.0
        };
        self.accelerate(i.dir * max, rate, dt);
        self.anim += if self.speed() > 0.3 { self.speed() * dt } else { dt };
        if self.buffer > 0.0 {
            self.jump(JUMP + LEAP * (self.speed() / RUN).min(1.0));
            return;
        }
        if want > 0.2
            && let Some(l) = t.tower.as_ref().and_then(|s| crate::drive::ladder(s, w, self.pos, i.dir)) {
                self.grab(l.2);
                self.pos = l.0 + Vec3::Y * 0.05;
                self.ladder = Some(l);
                return;
            }
        let top = t.support(self.pos);
        let on_crate = top.is_some_and(|y| y > w.height(self.pos.x, self.pos.z));
        if want > 0.2 && !on_crate && self.push_t <= 0.0
            && let Some(up) = self.wall(w, i.dir) {
                self.grab(up);
                return;
            }
        self.pos += vec3(self.vel.x, 0.0, self.vel.z) * dt;
        let h = w.height(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        let drop = self.pos.y - floor;
        // Bergab folgt die Figur dem Boden, über Kanten hinweg fällt sie.
        if drop > 0.04 + self.speed() * dt * 1.4 {
            self.vel.y = 0.0;
            self.set(State::Air);
            self.coyote = 0.12;
            return;
        }
        self.pos.y = floor;
        self.vel.y = 0.0;
        if floor == h && h < WATER - FLOAT - 0.1 {
            self.set(State::Swim);
        }
    }

    fn air(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        self.apex = self.apex.max(self.pos.y);
        // Mit Flugzeit im Bauch hebt der zweite Sprung ab
        if i.jump && self.flight > 0.0 && self.coyote <= 0.0 && self.anim > 0.05 {
            self.take_off();
            return;
        }
        // Hoch über dem See: Sprungtaste dreht Salti, vor dem Eintauchen Kopf nach unten
        let below = w.height(self.pos.x, self.pos.z);
        if self.suit && below < WATER - 1.5 && self.pos.y > WATER {
            use std::f32::consts::TAU;
            if i.jump && self.coyote <= 0.0 && self.pos.y > WATER + 1.0 {
                self.turns += 1;
                self.buffer = 0.0;
            }
            let full = self.turns as f32 * TAU;
            if self.roll < full {
                self.roll = (self.roll + 10.5 * dt).min(full);
            } else if self.vel.y < -5.5 {
                self.roll = (self.roll + 6.0 * dt).min(full + 2.7);
            }
        }
        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.jump(JUMP + LEAP * (self.speed() / RUN).min(1.0));
        }
        // Schneller Absprung, kurzes Schweben am höchsten Punkt, kräftiger Fall
        let g = if self.vel.y > 0.0 && !i.jump_held {
            GRAVITY * 2.0
        } else if self.vel.y.abs() < 1.6 {
            GRAVITY * 0.62
        } else if self.vel.y < 0.0 {
            GRAVITY * 1.35
        } else {
            GRAVITY
        };
        self.vel.y = (self.vel.y - g * dt).max(-22.0);
        let max = if i.run { RUN } else { WALK }.max(self.speed().min(RUN));
        if i.dir.length() > 0.1 {
            self.accelerate(i.dir * max, 16.0, dt);
        } else {
            self.accelerate(Vec2::ZERO, 5.0, dt);
        }

        // Nicht abstürzen: In der Schlucht rettet sich die Figur an die Wand.
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let in_gorge = rim - h > GORGE_DEPTH;
        if in_gorge && self.pos.y < rim - 0.9 {
            let d = *self.rescue.get_or_insert_with(|| nearest_wall(w, self.pos, i.dir));
            self.vel = vec3(d.x * 5.0, self.vel.y.max(-1.5), d.y * 5.0);
        }

        self.pos += self.vel * dt;
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let top = t.support(self.pos).filter(|y| *y > h);
        if let Some(y) = top
            && self.vel.y <= 0.0 && self.pos.y <= y {
                self.pos.y = y;
                self.set(State::Ground);
                self.vel.y = 0.0;
                return;
            }
        if h < WATER - FLOAT - 0.1 && self.pos.y < WATER - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
            return;
        }
        if self.pos.y <= h {
            let g = w.slope(self.pos.x, self.pos.z, 0.3);
            let depth = h - self.pos.y;
            self.pos.y = h;
            if g.length() > STEEP {
                let up = g.normalize();
                if self.rescue.is_some() || rim - h > 1.5 || i.dir.dot(up) > 0.2 {
                    self.grab(up);
                    return;
                }
                // An der Wand entlang nach unten rutschen
                let n = vec3(-g.x, 1.0, -g.y).normalize();
                let vn = self.vel.dot(n).min(0.0);
                self.vel -= n * vn;
                let out = up * (depth / g.length()).min(0.1);
                self.pos.x -= out.x;
                self.pos.z -= out.y;
                self.pos.y = w.height(self.pos.x, self.pos.z);
                self.still = if self.vel.length() < 0.8 { self.still + dt } else { 0.0 };
                if self.still > 0.15 {
                    self.set(State::Ground);
                }
            } else if self.vel.y <= 0.5 {
                self.set(State::Ground);
                self.vel.y = 0.0;
            }
        }
    }

    pub fn take_off(&mut self) {
        self.set(State::Fly);
        self.buffer = 0.0;
        self.squash_v = 3.0;
        self.vel.y = self.vel.y.max(5.0);
    }

    /// Springt ab: Hoch genug öffnet sich der Fallschirm, sonst fällt die Figur das kurze Stück.
    pub fn bail(&mut self, w: &World, t: &Things) {
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).unwrap_or(h).max(rim).max(WATER);
        self.set(if self.pos.y > floor + 3.0 { State::Chute } else { State::Air });
    }

    /// Kurzer Fall, dann trägt der Schirm; der Stick lenkt, Tauchen sinkt schneller.
    fn chute(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        self.canopy = ((self.anim - 0.2) / 0.6).clamp(0.0, 1.0);
        if i.jump && self.flight > 0.0 && self.anim > 0.4 {
            self.take_off();
            return;
        }
        let sink = if i.dive { -5.5 } else { -2.8 };
        if self.canopy > 0.3 {
            self.vel.y += (sink - self.vel.y).clamp(-20.0 * dt, 34.0 * dt);
        } else {
            self.vel.y -= GRAVITY * dt;
        }
        self.accelerate(i.dir * 5.5, 9.0, dt);
        let next = flat(self.pos) + flat(self.vel) * dt;
        if w.height(next.x, next.y) > self.pos.y + 0.3 {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
        self.pos += self.vel * dt;
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        if h < WATER - FLOAT - 0.1 && self.pos.y < WATER - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
        } else if self.pos.y <= floor {
            self.pos.y = floor;
            self.vel.y = 0.0;
            // Auf ebenem Boden geht es im Laufen weiter
            let flat = floor > h || w.slope(self.pos.x, self.pos.z, 0.3).length() < STEEP;
            self.set(if flat { State::Ground } else { State::Air });
        } else if rim - h > GORGE_DEPTH && self.pos.y < rim - 0.6 {
            // In der Schlucht rettet sich die Figur wie beim Sprung
            self.set(State::Air);
        }
    }

    /// Schwebt ohne Eingabe auf der Stelle; Springen steigt, Tauchen sinkt und landet.
    fn fly(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        self.flight = (self.flight - dt).max(0.0);
        if self.flight <= 0.0 {
            self.bail(w, t);
            return;
        }
        self.accelerate(i.dir * if i.run { FLY } else { WALK }, 20.0, dt);
        let level = |q: Vec2| { let (h, rim, _) = w.sample(q.x, q.y); (h.max(WATER), rim.max(WATER)) };
        let (_, rim) = level(flat(self.pos));
        let mut lift = if i.jump_held { LIFT } else if i.dive { -LIFT } else { 0.0 };
        if self.pos.y > rim + CEILING {
            lift = lift.min(-1.5);
        }
        // Vor einer Felswand rechtzeitig hochziehen
        let ahead = (1..=5).map(|k| level(flat(self.pos) + flat(self.vel) * (k as f32 * 0.12)).0).fold(f32::MIN, f32::max);
        if !i.dive && self.speed() > 0.5 && ahead + 0.6 > self.pos.y {
            lift = 10.0;
        }
        self.vel.y += (lift - self.vel.y).clamp(-26.0 * dt, 26.0 * dt);
        let next = flat(self.pos) + flat(self.vel) * dt;
        if w.height(next.x, next.y) > self.pos.y + 0.3 {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
        self.pos += self.vel * dt;
        let h = w.height(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        if self.pos.y <= floor && (self.vel.y <= 0.0 || floor > h) {
            self.pos.y = floor;
            self.vel.y = 0.0;
            if i.dive && (floor > h || w.slope(self.pos.x, self.pos.z, 0.3).length() < STEEP) {
                self.set(State::Ground);
            }
        }
        if h < WATER - FLOAT - 0.1 && self.pos.y < WATER - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
        }
    }

    /// Schnallt Ski an oder setzt sich auf den Schlitten.
    pub fn strap(&mut self, b: Board) {
        self.set(State::Slide);
        self.board = Some(b);
        self.vel.y = 0.0;
        (self.begin, self.top, self.hop) = (self.pos.y, 0.0, 0.0);
        (self.turns, self.roll) = (0, 0.0);
    }

    pub fn unstrap(&mut self) {
        self.finish_run();
        self.board = None;
        self.roll = 0.0;
        self.set(if self.hop > 0.0 { State::Air } else { State::Ground });
    }

    fn finish_run(&mut self) {
        if self.begin - self.pos.y > 10.0 {
            self.done = Some((self.begin - self.pos.y, self.top));
        }
        (self.begin, self.top) = (self.pos.y, 0.0);
    }

    /// Hangabwärts gleiten: Der Stick lenkt, nach hinten bremst, auf Ebenen schiebt man an.
    fn slide(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        use std::f32::consts::TAU;
        let ski = self.board != Some(Board::Sled);
        let g = w.slope(self.pos.x, self.pos.z, 0.6);
        let along = g.dot(self.face);
        let mut v = self.speed();
        self.anim += v * dt;
        let want = i.dir.length();
        let turn = |face: Vec2, to: Vec2, most: f32| Vec2::from_angle(face.angle_between(to).clamp(-most, most)).rotate(face).normalize();
        let air = self.hop > 0.0;
        self.skid = false;
        if air {
            self.hop += dt;
            let floor = w.height(self.pos.x, self.pos.z);
            if i.jump && self.hop > 0.08 && self.pos.y > floor + 0.35 {
                self.turns += 1;
                self.buffer = 0.0;
            }
            if self.roll < self.turns as f32 * TAU {
                self.roll = (self.roll + 11.0 * dt).min(self.turns as f32 * TAU);
            }
        } else {
            self.skid = want > 0.3 && i.dir.dot(self.face) < -0.45 * want;
            if want > 0.2 && !self.skid {
                let before = self.face;
                self.face = turn(self.face, i.dir, want * if ski { 2.6 } else { 1.7 } * dt);
                // Enge Kurven kosten Schwung
                v *= 1.0 - 0.18 * before.angle_between(self.face).abs();
            } else if g.length() > 0.08 && v < 3.0 {
                self.face = turn(self.face, -g.normalize(), 2.0 * dt);
            }
            v -= 9.8 * along / (1.0 + along * along) * dt;
            let drag = if ski { 0.25 + 0.0065 * v * v } else { 0.40 + 0.0080 * v * v };
            v = (v - (drag + if self.skid { 9.0 } else { 0.0 }) * dt).max(0.0);
            if want > 0.2 && !self.skid && along < 0.25 && v < if ski { 3.6 } else { 2.4 } {
                v += 4.5 * dt;
            }
            if self.buffer > 0.0 {
                self.buffer = 0.0;
                self.vel.y = self.vel.y.max(0.0) + 5.6;
                self.squash_v = 2.4;
                self.hop = dt;
            }
        }
        self.vel.x = self.face.x * v;
        self.vel.z = self.face.y * v;
        self.vel.y -= 15.0 * dt;
        let was = self.pos;
        self.pos += self.vel * dt;
        let ground = |p: Vec3| { let h = w.height(p.x, p.z); t.support(p).map_or(h, |y| y.max(h)) };
        let mut floor = ground(self.pos);
        if v > 0.0 && (floor - was.y) / (v * dt) > 1.5 && floor > self.pos.y {
            // Vor einer Wand ist Schluss
            self.pos = vec3(was.x, self.pos.y, was.z);
            (self.vel.x, self.vel.z) = (0.0, 0.0);
            floor = ground(self.pos);
        }
        if self.pos.y <= floor {
            self.vel.y = if air { 0.0 } else { ((floor - was.y) / dt).clamp(-20.0, 8.0) };
            self.pos.y = floor;
            if self.hop > 0.25 {
                self.landed = true;
                self.squash_v = -2.6;
                self.flipped |= self.turns > 0 && self.roll > self.turns as f32 * TAU - 1.2;
            }
            (self.hop, self.turns, self.roll) = (0.0, 0, 0.0);
        } else if self.hop == 0.0 && self.pos.y > floor + 0.05 {
            self.hop = dt;
        }
        self.top = self.top.max(self.speed());
        let up = if self.hop > 0.0 { Vec3::Y } else { w.normal(self.pos.x, self.pos.z) };
        self.tilt = self.tilt.slerp(Quat::from_rotation_arc(Vec3::Y, up), (9.0 * dt).min(1.0));
        if self.hop == 0.0 && self.speed() < 0.8 {
            self.finish_run();
        }
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        if (h < WATER - 0.35 && self.pos.y < WATER + 0.1) || (rim - h > 1.5 && self.pos.y < rim - 0.4) {
            // Ins Wasser oder in eine Schlucht: Ausrüstung weg, dann geht es zu Fuß weiter
            let wet = h < WATER - 0.35 && self.pos.y < WATER + 0.1;
            self.unstrap();
            self.set(if wet { State::Swim } else { State::Air });
        }
    }

    /// Kante über der Figur, an der sie sich hochziehen kann.
    fn ledge(&self, w: &World, up: Vec2) -> Option<Vec3> {
        for k in 1..=16 {
            let q = flat(self.pos) + up * (k as f32 * 0.1);
            let h = w.height(q.x, q.y);
            if h - self.pos.y > REACH {
                return None;
            }
            let ahead = q + up * 0.35;
            let rise = (w.height(ahead.x, ahead.y) - h) / 0.35;
            if rise < 0.75 {
                return (h - self.pos.y > 0.45).then(|| vec3(ahead.x, w.height(ahead.x, ahead.y), ahead.y));
            }
        }
        None
    }

    /// Erst hoch, dann nach vorn über die Kante.
    fn pull_up(&mut self, dt: f32) {
        self.anim += dt;
        let t = self.anim / MANTLE;
        let (a, b) = self.mantle;
        let rise = 0.62 * smooth(0.05, 0.45, t) + 0.38 * smooth(0.45, 0.80, t);
        let go = smooth(0.40, 0.90, t);
        self.pos = vec3(a.x + (b.x - a.x) * go, a.y + (b.y - a.y) * rise, a.z + (b.z - a.z) * go);
        if t >= 1.0 {
            self.pos = b;
            self.vel = Vec3::ZERO;
            self.set(State::Ground);
        }
    }

    fn climb(&mut self, w: &World, i: &Input, dt: f32) {
        if let Some((base, top, dir)) = self.ladder {
            self.face = dir;
            self.hanging = false;
            if self.buffer > 0.0 {
                self.vel = vec3(-dir.x * 3.0, 0.0, -dir.y * 3.0);
                self.jump(3.5);
                return;
            }
            let go = i.dir.dot(dir);
            if go.abs() > 0.15 {
                self.pos.y += go * 2.9 * dt;
                self.anim += go * 1.3 * dt;
            }
            if self.pos.y > top - 1.55 && go > 0.15 {
                self.set(State::Mantle);
                self.mantle = (self.pos, vec3(base.x + dir.x * 0.75, top, base.z + dir.y * 0.75));
            } else if self.pos.y < base.y {
                self.pos.y = base.y;
                self.set(State::Ground);
            }
            return;
        }
        let q = flat(self.pos) + self.face * 0.2;
        let g = w.slope(q.x, q.y, 0.3);
        let here = w.slope(self.pos.x, self.pos.z, 0.3);
        let steep = g.length().max(here.length());
        if steep < STEEP * 0.85 {
            self.set(State::Ground);
            return;
        }
        let up = if g.length() > here.length() { g } else { here }.normalize();
        self.face = self.face.lerp(up, (10.0 * dt).min(1.0)).normalize_or(up);
        let ledge = self.ledge(w, up);
        self.hanging = ledge.is_some();
        if self.buffer > 0.0 {
            if i.dir.dot(up) > 0.3 {
                self.vel = Vec3::ZERO;
                self.jump(5.2); // Satz nach oben, greift danach wieder zu
            } else {
                let d = (i.dir - up).normalize_or(-up);
                self.vel = vec3(d.x * 5.0, 0.0, d.y * 5.0);
                self.face = d;
                self.jump(5.5);
            }
            return;
        }
        let want = i.dir.length();
        if want < 0.15 {
            return;
        }
        if let Some(to) = ledge.filter(|_| i.dir.dot(up) > 0.3) {
            self.set(State::Mantle);
            self.mantle = (self.pos, to);
            return;
        }
        // In der Schlucht von der Wand weg gedrückt: zur Gegenseite springen
        let (_, rim, _) = w.sample(self.pos.x, self.pos.z);
        if i.dir.dot(up) < -0.35 && rim - self.pos.y > GORGE_LIMIT - 0.8 {
            let d = i.dir.normalize();
            self.vel = vec3(d.x * 5.0, 0.0, d.y * 5.0);
            self.face = d;
            self.jump(5.0);
            return;
        }
        // Gleiche Geschwindigkeit entlang der Oberfläche, egal wie steil.
        let d = i.dir / want;
        // Kraftvolle Züge statt gleichmäßigem Gleiten: greifen, ziehen, nachsetzen
        let pace = want * if i.run { 1.4 } else { 1.0 };
        let half = (self.anim / CLIMB_CYCLE * 2.0).rem_euclid(1.0);
        let surge = 1.0 - ((half - 0.12) * std::f32::consts::TAU).cos();
        let speed = CLIMB * pace * surge.max(0.05);
        let p = flat(self.pos) + d * 0.05;
        let s = (w.height(p.x, p.y) - self.pos.y) / 0.05;
        let step = speed * dt / (1.0 + s * s).sqrt();
        self.pos.x += d.x * step;
        self.pos.z += d.y * step;
        self.pos.y = w.height(self.pos.x, self.pos.z);
        self.anim += pace * dt * if d.dot(up) < -0.3 { -1.0 } else { 1.0 };
    }

    fn swim(&mut self, w: &World, i: &Input, dt: f32) {
        self.roll -= self.roll * (5.0 * dt).min(1.0);
        let speed = SWIM * if i.run { 1.5 } else { 1.0 };
        self.accelerate(i.dir * speed, 9.0, dt);
        self.anim += dt * (0.5 + 0.5 * (self.speed() / SWIM));
        let top = WATER - FLOAT;
        self.deep = (self.deep || i.dive) && !(self.pos.y > top - 0.25 && !i.dive);
        let target = if i.dive { -2.2 } else if self.deep && i.jump_held { 3.0 } else if self.deep { 0.0 } else { ((WATER - FLOAT - self.pos.y) * 5.0).clamp(-2.5, 2.5) };
        self.vel.y += (target - self.vel.y) * (8.0 * dt).min(1.0);
        self.pos += self.vel * dt;
        let h = w.height(self.pos.x, self.pos.z);
        self.pos.y = self.pos.y.max(h);
        if self.buffer > 0.0 && self.pos.y > WATER - FLOAT - 0.3 {
            self.splash = true;
            self.jump(6.8);
        } else if h > WATER - FLOAT + 0.1 {
            self.pos.y = h;
            self.set(State::Ground);
        }
    }

    fn collide_crates(&mut self, w: &World, t: &mut Things, i: &Input, dt: f32) {
        if matches!(self.state, State::Climb | State::Mantle) {
            return;
        }
        for k in 0..t.crates.len() {
            let c = t.crates[k].pos;
            if self.pos.y > c.y + things::SIZE - 0.35 || self.pos.y + HEIGHT < c.y {
                continue;
            }
            let rel = flat(self.pos - c);
            let near = rel.clamp(Vec2::splat(-things::HALF), Vec2::splat(things::HALF));
            let d = rel - near;
            if d.length() >= RADIUS + 0.02 {
                continue;
            }
            // Seite der Kiste, an der die Figur steht
            let side = if rel.x.abs() > rel.y.abs() { vec2(rel.x.signum(), 0.0) } else { vec2(0.0, rel.y.signum()) };
            let toward = -side;
            if i.dir.dot(toward) > 0.55 && !matches!(self.state, State::Air | State::Fly | State::Chute) {
                let step = PUSH * if i.run { 1.5 } else { 1.0 } * i.dir.length() * dt;
                if t.push(k, toward * step, w) {
                    self.pushed += step;
                }
                self.push_t = 0.15;
                self.face = toward;
            }
            // Aus der Kiste herausschieben
            let c = t.crates[k].pos;
            let rel = flat(self.pos - c);
            let near = rel.clamp(Vec2::splat(-things::HALF), Vec2::splat(things::HALF));
            let d = rel - near;
            let l = d.length();
            let out = if l < 1e-4 {
                near * (Vec2::ONE - side.abs()) + side * (things::HALF + RADIUS)
            } else if l < RADIUS {
                near + d / l * RADIUS
            } else {
                rel
            };
            self.pos.x = c.x + out.x;
            self.pos.z = c.z + out.y;
        }
    }

    /// Tritt berührte Bälle in Bewegungsrichtung weg, ohne langsamer zu werden.
    pub fn kick(&mut self, w: &World, t: &mut Things, sports: &Sports) {
        let v = flat(self.vel);
        if v.length() < 1.2 || matches!(self.state, State::Climb | State::Mantle | State::Drive | State::Lift | State::Cow) {
            return;
        }
        let d = v.normalize();
        for b in t.balls.iter_mut().filter(|b| b.kind != Kind::Golf && !b.held) {
            let rel = b.pos - self.pos;
            let p = flat(rel);
            let touch = p.length() < RADIUS + b.r + 0.15 && p.dot(d) > -0.1 && rel.y > -0.4 && rel.y < HEIGHT;
            if touch && b.cooldown <= 0.0 {
                // Leicht seitlich, je nachdem wo der Ball getroffen wird
                let aim = (d + p.normalize_or_zero() * 0.45).normalize();
                let s = v.length() * 1.15 + 3.5;
                b.vel = vec3(aim.x * s, 3.2 + v.length() * 0.35, aim.y * s);
                b.cooldown = 0.35;
                b.from = flat(b.pos);
                if b.kind == Kind::Soccer {
                    sports.assist_kick(w, b);
                }
                self.kicks += 1;
                self.kick_t = 0.34;
            }
        }
    }
}

/// Günstigste Wand aus der Schlucht heraus, bevorzugt in Eingaberichtung.
fn nearest_wall(w: &World, p: Vec3, wish: Vec2) -> Vec2 {
    let mut best = (f32::MAX, vec2(1.0, 0.0));
    for k in 0..24 {
        let d = Vec2::from_angle(k as f32 / 24.0 * std::f32::consts::TAU);
        for s in 1..24 {
            let l = s as f32 * 0.25;
            let q = flat(p) + d * l;
            if w.height(q.x, q.y) > p.y - 0.5 {
                let cost = l - 4.0 * d.dot(wish);
                if cost < best.0 {
                    best = (cost, d);
                }
                break;
            }
        }
    }
    best.1
}
