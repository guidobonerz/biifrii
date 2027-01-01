//! Freizeitpark: Trampolin, Torwand, Wasserrutsche am Sprungturm, Bungee von der Brücke.

use crate::fun::Fun;
use crate::game::{Bits, DT, Game};
use crate::models::{Item, Model};
use crate::player::{Input, Player, State};
use crate::sports::{Noise, Offer, Sports};
use crate::relics::Solid;
use crate::things::{Things, flat};
use crate::world::{Spot, WATER, World, smooth};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Halbmesser und Höhe des Sprungtuchs.
pub const BED: f32 = 2.4;
const HIGH: f32 = 0.85;
/// Höchstes Tempo beim Abheben vom Trampolin.
const SPRING: f32 = 15.5;

/// Löcher der Torwand: seitlich, Höhe, Punkte. Das unterste ist das leichteste.
pub const HOLES: [(f32, f32, u32); 3] = [(1.05, 0.62, 10), (0.0, 1.30, 15), (-1.05, 1.98, 20)];
pub const HOLE: f32 = 0.36;
const BALL: f32 = 0.15;
const BOARD: Vec2 = vec2(1.6, 2.45);

/// Geführte Fahrt, bei der die Figur nicht selbst läuft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tour {
    /// Weg und Tempo auf der Wasserrutsche.
    Slide { s: f32, v: f32 },
    Bungee(Drop),
    /// Im Schlauchboot durch die Schlucht
    Raft(crate::river::Run),
    /// In der Lore; die Fahrt führt die Höhle
    Cart,
    /// Am Seil in der Schluchtwand
    Rope(crate::rope::Hang),
    /// Auf der stehenden Welle
    Surf(crate::surf::Wave),
    /// Auf dem mechanischen Bullen
    Bull(crate::rodeo::Buck),
    /// Im U-Boot
    Sub(crate::sub::Dive),
    /// Am Tresen der Schießbude
    Range(crate::range::Round),
}

/// Sprung am Gummiseil: Befestigung, Richtung hinaus, Tiefe der Füße unter der Brücke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub anchor: Vec3,
    out: Vec2,
    x: f32,
    v: f32,
    t: f32,
    /// Tiefster Punkt und entspannte Seillänge
    deep: f32,
    pub reel: bool,
}

/// Torwand mit dem Ball auf dem Punkt.
pub struct Board {
    /// Mitte der Wand am Boden, Richtung vom Ball zur Wand
    pub pos: Vec3,
    pub dir: Vec2,
    pub spot: Vec3,
    ball: Vec3,
    vel: Vec3,
    /// Zeit seit dem Schuss
    t: Option<f32>,
    through: bool,
    pub made: [bool; 3],
}

#[derive(Default)]
pub struct Park {
    pub tramp: Option<Vec3>,
    /// Wie tief das Tuch gerade durchhängt
    sag: f32,
    last: (f32, f32),
    /// Gelungene Sprünge mit Kunststück hintereinander
    streak: u32,
    /// Aktion, Graben und Tauchen im letzten Schritt; nach der Landung gelten sie erst losgelassen
    keys: [bool; 3],
    pub board: Option<Board>,
    /// Wasserrutsche: Punkte in Weltkoordinaten, alle `STEP` Meter
    pub slide: Vec<Vec3>,
}

const STEP: f32 = 0.35;

impl Park {
    pub fn new(w: &World, tower: &Spot, taken: &mut Vec<Vec3>) -> Self {
        // Ist nahe beim Start alles belegt, dann eben weiter draußen
        let tramp = [3.0, 2.4, 1.9].into_iter().find_map(|r| w.free_spot(8, 15.0, r, taken)).or_else(|| w.free_spot(8, 58.0, 2.4, taken));
        taken.extend(tramp);
        // Vor der Wand muss die Schussbahn frei und halbwegs eben sein
        let fit = |p: Vec3| {
            (0..16).map(|k| Vec2::from_angle(k as f32 * TAU / 16.0)).find_map(|dir| {
                let at = |l: f32| w.level(flat(p) - dir * l, 0.6).filter(|q| (q.y - p.y).abs() < 0.45);
                let spot = at(7.0)?;
                [2.0, 3.2, 4.4, 5.7, 8.0].into_iter().all(|l| at(l).is_some()).then(|| Board { pos: p, dir, spot, ball: spot + Vec3::Y * BALL, vel: Vec3::ZERO, t: None, through: false, made: [false; 3] })
            })
        };
        let board = [14.0, 58.0, 100.0].into_iter().find_map(|from| w.free_place(9, from, 1.7, taken, fit));
        taken.extend(board.iter().flat_map(|b| [b.pos, b.spot]));
        let slide = path().into_iter().map(|p| { let q = tower.place(p.x, p.z); vec3(q.x, WATER + p.y, q.y) }).collect();
        Self { tramp, board, slide, ..Default::default() }
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let mut out = Vec::new();
        if let Some(p) = self.tramp {
            out.push((frame_model(), Mat4::from_translation(p), 3.2));
        }
        if let Some(b) = &self.board {
            out.push((board_model(), b.frame(), 3.0));
        }
        out
    }

    pub fn solids(&self) -> Option<Solid> {
        self.board.as_ref().map(|b| Solid { mid: flat(b.pos), axis: vec2(b.dir.y, -b.dir.x), half: vec2(BOARD.x + 0.05, 0.12), low: b.pos.y - 0.5, top: b.pos.y + BOARD.y, metal: false, roof: false })
    }

    /// Auf dem Trampolin oder in der Luft darüber?
    pub fn on_tramp(&self, p: Vec3) -> bool {
        self.tramp.is_some_and(|q| flat(q - p).length() < BED && p.y > q.y + HIGH - 0.3)
    }

    /// Sprungtuch unter `p`.
    pub fn top(&self, p: Vec3) -> Option<f32> {
        self.tramp.filter(|q| flat(*q - p).length() < BED).map(|q| q.y + HIGH)
    }

    fn at(&self, s: f32) -> (Vec3, Vec3) {
        let k = (s / STEP).clamp(0.0, self.slide.len() as f32 - 1.01);
        let (a, b) = (self.slide[k as usize], self.slide[k as usize + 1]);
        (a.lerp(b, k.fract()), (b - a).normalize())
    }
}

impl Board {
    pub fn frame(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.dir.x.atan2(self.dir.y)), self.pos)
    }

    /// Fadenkreuz beim Zielen: folgt dem Stick und schwankt.
    fn sight(&self, aim: Vec2, t: f32) -> Vec2 {
        aim + vec2((t * 2.9).sin(), (t * 2.1 + 0.8).sin()) * (0.10 + 0.35 * (-1.6 * t).exp())
    }
}

/// Verlauf der Rutsche im Raster des Sprungturms, Höhe über dem Wasser.
fn path() -> Vec<Vec3> {
    // Grundriss: seitlich hinaus, einmal ganz herum, noch ein Viertel, dann aufs Wasser
    let (c, r) = (vec2(-4.8, 2.9), 2.6);
    let mut flat = vec![vec2(-1.7, 0.3)];
    let line = |v: &mut Vec<Vec2>, to: Vec2| { let a = *v.last().unwrap(); let n = (a.distance(to) / 0.05).ceil(); v.extend((1..=n as i32).map(|k| a.lerp(to, k as f32 / n))); };
    line(&mut flat, c - vec2(0.0, r));
    let turn = 1.25 * TAU;
    flat.extend((1..=400).map(|k| { let a = -TAU / 4.0 - turn * k as f32 / 400.0; c + Vec2::from_angle(a) * r }));
    let from = *flat.last().unwrap();
    flat.extend((1..=160).map(|k| { let z = k as f32 / 160.0; from + vec2(2.4 * smooth(0.25, 1.0, z), 7.6 * z) }));
    // In gleich langen Schritten, dabei gleichmäßig bergab
    let long: f32 = flat.windows(2).map(|q| q[0].distance(q[1])).sum();
    let (mut out, mut s, mut next) = (Vec::new(), 0.0, 0.0);
    for q in flat.windows(2) {
        let l = q[0].distance(q[1]);
        while next < s + l {
            let p = q[0].lerp(q[1], (next - s) / l);
            let k = next / long;
            // Am Einstieg und am Ende flacher
            let y = 6.28 - 5.5 * (0.35 * k + 0.65 * smooth(-0.12, 1.06, k) - 0.65 * smooth(-0.12, 1.06, 0.0)) / (0.35 + 0.65 * (smooth(-0.12, 1.06, 1.0) - smooth(-0.12, 1.06, 0.0)));
            out.push(vec3(p.x, y, p.y));
            next += STEP;
        }
        s += l;
    }
    out
}

/// Zusätzliche Angebote am Boden.
pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, out: &mut Vec<Offer>) {
    let park = &things.park;
    if park.slide.first().is_some_and(|q| (p.pos - *q).length() < 1.1) {
        out.insert(0, Offer::Fun(Fun::Slide));
    }
    if park.board.as_ref().is_some_and(|b| b.t.is_none() && flat(b.spot - p.pos).length() < 1.7) {
        out.insert(0, Offer::Fun(Fun::Kick(Vec2::ZERO)));
    }
    if s.cord && let Some((i, _)) = leap(p, things, w) {
        out.insert(0, Offer::Fun(Fun::Leap(i)));
    }
}

/// Brücke unter den Füßen, wenn darunter Platz zum Springen ist.
fn leap(p: &Player, things: &Things, w: &World) -> Option<(usize, Drop)> {
    things.bridges.iter().enumerate().find_map(|(i, b)| {
        let (s, _) = b.place(flat(p.pos));
        let top = b.top(flat(p.pos), 0.0)?;
        if (p.pos.y - top).abs() > 0.5 || (s - b.length() / 2.0).abs() > (b.length() / 2.0 - 1.0).min(2.2) {
            return None;
        }
        let along = flat(b.b - b.a).normalize_or(Vec2::X);
        let side = vec2(-along.y, along.x);
        let first = if side.dot(p.face) < 0.0 { -side } else { side };
        let mid = b.a.lerp(b.b, 0.5);
        // Auf der Seite, zu der man schaut, sonst auf der anderen
        [first, -first].into_iter().find_map(|out| {
            let q = flat(mid) + out * 1.9;
            let room = (0..8).map(|k| { let e = q + Vec2::from_angle(k as f32 * TAU / 8.0) * 0.6; w.height(e.x, e.y) }).fold(w.height(q.x, q.y), f32::max);
            let deep = (top - room - 2.4).min(24.0);
            (deep > 5.0).then(|| (i, Drop { anchor: vec3(mid.x, top, mid.z), out, x: 0.0, v: -2.2, t: 0.0, deep, reel: false }))
        })
    })
}

impl Sports {
    /// Ein Schritt am Startpunkt eines Geräts; `None`, wenn die Hände wieder frei sind.
    pub fn ride(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, w: &World, input: &Input) -> Option<Fun> {
        match fun {
            Fun::Slide => {
                p.enter(State::Tour);
                p.tour = Some(Tour::Slide { s: 0.3, v: 2.0 });
                self.noises.push(Noise::Splash);
                None
            }
            Fun::Leap(_) => {
                let (_, d) = leap(p, things, w)?;
                p.enter(State::Tour);
                p.face = d.out;
                p.tour = Some(Tour::Bungee(d));
                self.noises.push(Noise::Whistle);
                None
            }
            Fun::Cave => {
                self.sink = true;
                None
            }
            Fun::Nest => {
                self.crawl = true;
                None
            }
            Fun::Glow => {
                self.gleam = true;
                None
            }
            Fun::Mine | Fun::Maze => {
                self.burrow = Some(fun == Fun::Mine);
                None
            }
            Fun::Raft => {
                crate::river::board(p, things);
                self.noises.push(Noise::Splash);
                None
            }
            Fun::Kick(mut aim) => {
                let b = things.park.board.as_mut()?;
                let right = vec2(-b.dir.y, b.dir.x);
                aim += vec2(input.dir.dot(right), input.dir.dot(b.dir)) * 1.5 * DT;
                aim = aim.clamp(vec2(-1.4, -1.0), vec2(1.4, 1.0));
                // Figur stellt sich hinter den Ball
                let back = flat(b.spot) - b.dir * 0.75 - right * 0.12;
                let to = back - flat(p.pos);
                p.pos.x += to.x * (8.0 * DT);
                p.pos.z += to.y * (8.0 * DT);
                p.face = b.dir;
                let q = b.sight(aim, t);
                let at = b.pos + vec3(right.x, 0.0, right.y) * q.x + Vec3::Y * (1.30 + q.y).max(0.2);
                self.sight = Some(at);
                if input.act {
                    return Some(Fun::Kick(aim));
                }
                self.sight = None;
                let d = at - b.ball;
                let time = 0.55;
                b.vel = d / time + Vec3::Y * crate::things::G * time / 2.0;
                (b.t, b.through) = (Some(0.0), false);
                p.kick_t = 0.34;
                p.kicks += 1;
                None
            }
            _ => None,
        }
    }
}

pub fn update(g: &mut Game) {
    bounce(g);
    goal(g);
    tour(g);
}

/// In der Luft über dem Trampolin machen Aktion, Graben und Tauchen Kunststücke.
pub fn stunts(p: &mut Player, park: &mut Park, i: &mut crate::player::Input) {
    let now = [i.act, i.dig, i.dive];
    if p.state != State::Air || !p.bounce {
        // Was vom Sprung noch gedrückt ist, zählt hier nicht
        for (was, now) in park.keys.iter_mut().zip(now) {
            *was &= now;
        }
        (i.act, i.dig, i.dive) = (now[0] && !park.keys[0], now[1] && !park.keys[1], now[2] && !park.keys[2]);
        return;
    }
    let hit = |k: usize| now[k] && !park.keys[k] && p.anim > 0.05;
    let q = &mut p.stunt;
    q.back += hit(0) as u32;
    q.twist += hit(1) as u32;
    let (back, twist) = q.rest();
    if back > 0.0 && (q.backing() || p.roll >= p.turns as f32 * TAU) {
        q.rb = (q.rb + 10.5 * DT).min(q.back as f32 * TAU);
    }
    if twist > 0.0 {
        q.rt = (q.rt + 9.5 * DT).min(q.twist as f32 * TAU);
    }
    q.split = now[2];
    q.long += if q.split { DT } else { 0.0 };
    park.keys = now;
    (i.act, i.dig, i.dive, i.toss, i.shoot) = (false, false, false, false, false);
}

/// Was gezeigt wurde, mit Punkten.
fn judge(turns: u32, q: &crate::player::Stunt) -> (String, u32) {
    let mut all = Vec::new();
    let mut points = 0;
    if turns > 0 {
        all.push(if turns == 1 { "SALTO".to_string() } else { format!("{turns}-FACHER SALTO") });
        points += turns * 5;
    }
    if q.back > 0 {
        all.push(if q.back == 1 { "RÜCKWÄRTSSALTO".to_string() } else { format!("{}-FACHER RÜCKWÄRTSSALTO", q.back) });
        points += q.back * 7;
    }
    if q.twist > 0 {
        all.push(if q.twist == 1 { "SCHRAUBE".to_string() } else { format!("{}-FACHE SCHRAUBE", q.twist) });
        points += q.twist * 6;
    }
    if q.long > 0.3 {
        all.push("GRÄTSCHE".to_string());
        points += 5;
    }
    // Kombinationen zählen mehr
    (all.join(" + "), points + 5 * (all.len() as u32).saturating_sub(1))
}

/// Dasselbe für Sprünge aus dem Lauf: vorwärts, rückwärts, seitwärts, Grätsche.
pub fn judge_run(flips: [u32; 3], split: bool) -> (String, u32) {
    let mut all = Vec::new();
    for (n, name) in [(flips[0], "SALTO"), (flips[1], "RÜCKWÄRTSSALTO"), (flips[2], "SEITWÄRTSSALTO")] {
        match n {
            0 => {}
            1 => all.push(name.to_string()),
            _ => all.push(format!("{n}-FACHER {name}")), // unübersetzt
        }
    }
    if split {
        all.push("GRÄTSCHE".to_string());
    }
    let points = flips[0] * 3 + (flips[1] + flips[2]) * 4 + split as u32 * 2;
    (all.join(" + "), points + 2 * (all.len() as u32).saturating_sub(1))
}

fn bounce(g: &mut Game) {
    let p = &mut g.player;
    let park = &mut g.things.park;
    let Some(q) = park.tramp else { return };
    let over = flat(q - p.pos).length() < BED;
    park.sag -= park.sag * (9.0 * DT).min(1.0);
    let (vy, roll) = park.last;
    park.last = (p.vel.y, p.roll);
    if over && p.state == State::Ground && (p.pos.y - q.y - HIGH).abs() < 0.1 && vy < -1.0 {
        let turns = if p.bounce { p.turns } else { 0 };
        let q = if p.bounce { p.stunt } else { Default::default() };
        let clean = turns as f32 * TAU - roll < 0.9 && q.rest().0 < 0.9 && q.rest().1 < 0.9 && !q.split;
        let (name, points) = judge(turns, &q);
        p.stunt = Default::default();
        // Gehalten geht es jedes Mal höher, sonst schwingt es aus
        let up = if p.held { (-vy * 0.97 + 2.4).min(SPRING) } else { -vy * 0.78 };
        park.sag = (-vy / SPRING).min(1.0);
        if up > 3.0 {
            p.launch(up);
            park.last = (up, 0.0);
            g.sports.noises.push(Noise::Pop);
        }
        if points > 0 && clean {
            // Mehrere gelungene Sprünge hintereinander bringen bis zu zehn Punkte dazu
            let points = points + (2 * park.streak).min(10);
            park.streak += 1;
            g.sports.message = Some((format!("{name}! +{points}"), 1.8));
            g.sports.points += points;
            g.sports.flips += turns + q.back;
        } else if points > 0 || !clean {
            park.streak = 0;
            g.sports.message = Some((if q.split { "AUTSCH! BEINE ZUSAMMEN BEIM LANDEN." } else { "AUTSCH! NICHT GANZ HERUM." }.to_string(), 1.8));
        }
    } else if p.state != State::Air {
        (p.bounce, p.stunt, park.streak) = (false, Default::default(), 0);
        // Von der Seite stößt man an den Rahmen
        let d = flat(p.pos - q);
        if d.length() < BED + 0.35 && p.pos.y < q.y + HIGH - 0.36 && p.pos.y > q.y - 1.0 && p.ride.is_none() {
            let to = flat(q) + d.normalize_or(Vec2::Y) * (BED + 0.35);
            p.pos = vec3(to.x, p.pos.y.max(g.world.height(to.x, to.y)), to.y);
        }
    }
}

fn goal(g: &mut Game) {
    let Some(b) = &mut g.things.park.board else { return };
    let Some(t) = &mut b.t else { return };
    *t += DT;
    let was = b.ball;
    b.vel.y -= crate::things::G * DT;
    b.ball += b.vel * DT;
    let floor = g.world.height(b.ball.x, b.ball.z) + BALL;
    if b.ball.y < floor {
        b.ball.y = floor;
        b.vel = vec3(b.vel.x * 0.75, b.vel.y.abs() * 0.45, b.vel.z * 0.75);
    }
    let side = |p: Vec3| flat(p - b.pos).dot(b.dir);
    let mut news = None;
    if !b.through && side(was) < 0.0 && side(b.ball) >= -BALL * 0.4 {
        let x = flat(b.ball - b.pos).dot(vec2(-b.dir.y, b.dir.x));
        let y = b.ball.y - b.pos.y;
        if let Some(k) = HOLES.iter().position(|h| vec2(-h.0, h.1).distance(vec2(x, y)) < HOLE - BALL * 0.45) {
            b.through = true;
            b.made[k] = true;
            let all = b.made == [true; 3];
            let n = HOLES[k].2 + 30 * all as u32;
            if all {
                b.made = [false; 3];
            }
            news = Some((if all { format!("ALLE DREI LÖCHER! +{n}") } else { format!("{} +{n}", ["UNTEN DRIN!", "MITTE DRIN!", "OBEN DRIN!"][k]) }, n));
        } else if x.abs() < BOARD.x + BALL && y < BOARD.y + BALL {
            // Prallt ab
            let into = flat(b.vel).dot(b.dir);
            b.vel -= vec3(b.dir.x, 0.0, b.dir.y) * into * 1.45;
            b.ball -= vec3(b.dir.x, 0.0, b.dir.y) * 0.1;
            g.sports.noises.push(Noise::Crack);
        } else {
            b.through = true;
        }
    }
    if b.t.is_some_and(|t| t > 1.9) {
        (b.t, b.ball, b.vel) = (None, b.spot + Vec3::Y * BALL, Vec3::ZERO);
    }
    let at = b.pos + Vec3::Y * 1.4;
    if let Some((m, n)) = news {
        g.sports.points += n;
        g.sports.holed += 1;
        g.sports.message = Some((m, 2.4));
        g.sports.noises.push(Noise::Found);
        g.burst(20, at, 2.0, 3.0, Bits::Party);
    }
}

fn tour(g: &mut Game) {
    if g.player.state != State::Tour {
        g.player.tour = None;
        return;
    }
    match g.player.tour {
        Some(Tour::Slide { s, v }) => {
            let (at, d) = g.things.park.at(s);
            let v = (v + (-d.y * 26.0 - 0.10 * v * v * 0.5) * DT).clamp(2.0, 11.0);
            let s = s + v * DT;
            let p = &mut g.player;
            p.pos = at + Vec3::Y * 0.04;
            p.vel = d * v;
            p.face = flat(d).normalize_or(p.face);
            p.tour = Some(Tour::Slide { s, v });
            if s >= (g.things.park.slide.len() - 2) as f32 * STEP {
                p.enter(State::Air);
                p.tour = None;
                p.vel = vec3(d.x, 0.05, d.z) * v;
                g.sports.points += 10;
                g.sports.slides += 1;
                g.sports.message = Some(("JUHUUU! +10".to_string(), 2.2));
                g.sports.noises.push(Noise::Splash);
            } else if (s * 3.0) as i32 != ((s - v * DT) * 3.0) as i32 {
                g.burst(2, at + Vec3::Y * 0.2, 0.9, 1.4, Bits::Drop);
            }
        }
        Some(Tour::Bungee(mut d)) => {
            d.t += DT;
            let loose = d.deep * 0.42;
            if d.reel {
                d.v = -5.5;
            } else {
                // Federkonstante so, dass der Fall genau am tiefsten Punkt endet
                let k = 2.0 * 14.0 * d.deep / (d.deep - loose).powi(2);
                d.v += (14.0 - k * (d.x - loose).max(0.0) - if d.x > loose { 0.30 * d.v } else { 0.0 }) * DT;
            }
            d.x += d.v * DT;
            let k = smooth(0.0, 0.55, d.t);
            let p = &mut g.player;
            let feet = d.anchor + vec3(d.out.x, 0.0, d.out.y) * 1.9 * k - Vec3::Y * d.x;
            p.roll = TAU / 2.0 * k;
            // Kopfüber hängt der Körper unter den Füßen
            p.pos = feet - Vec3::Y * 1.7 * k;
            p.vel = vec3(0.0, -d.v, 0.0);
            p.face = d.out;
            if d.t > 15.0 && !d.reel {
                d.reel = true;
            }
            if d.reel && d.x <= 0.0 {
                p.enter(State::Ground);
                (p.tour, p.pos, p.vel, p.roll) = (None, d.anchor, Vec3::ZERO, 0.0);
                g.sports.points += 25;
                g.sports.leaps += 1;
                g.sports.noises.push(Noise::Found);
                g.sports.message = Some((format!("{} M TIEF GESPRUNGEN! +25", d.deep as i32), 3.0));
            } else {
                p.tour = Some(Tour::Bungee(d));
            }
        }
        Some(Tour::Raft(run)) => crate::river::run(g, run),
        Some(Tour::Rope(h)) => crate::rope::run(g, h),
        Some(Tour::Surf(q)) => crate::surf::run(g, q),
        Some(Tour::Bull(q)) => crate::rodeo::run(g, q),
        Some(Tour::Sub(q)) => crate::sub::run(g, q),
        Some(Tour::Range(q)) => crate::range::run(g, q),
        Some(Tour::Cart) | None => g.player.enter(State::Air),
    }
}

/// Bewegliche Teile.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let park = &g.things.park;
    if let Some(q) = park.tramp {
        // Das Tuch hängt durch, solange jemand daraufsteht oder gerade abspringt
        let on = g.player.state == State::Ground && park.top(g.player.pos).is_some_and(|y| (y - g.player.pos.y).abs() < 0.1);
        let sag = 0.06 + 0.10 * on as i32 as f32 + 0.45 * park.sag;
        out.push((Item::Bed, Mat4::from_scale_rotation_translation(vec3(1.0, sag, 1.0), Quat::IDENTITY, q + Vec3::Y * HIGH)));
    }
    if let Some(b) = &park.board {
        let spin = b.t.map_or(0.0, |t| t * 12.0 * (1.2 - 0.6 * t).max(0.0));
        let turn = Quat::from_rotation_y(b.dir.x.atan2(b.dir.y)) * Quat::from_rotation_x(spin);
        out.push((Item::Football, Mat4::from_rotation_translation(turn, b.ball)));
    }
    if let (Some(first), Some(t)) = (park.slide.first(), g.things.tower) {
        if first.distance(g.player.pos) < 124.0 {
            let mut f = t.frame();
            f.w_axis.y = WATER;
            out.push((Item::Chute2, f));
        }
    }
    if let Some(Tour::Bungee(d)) = g.player.tour {
        let k = smooth(0.0, 0.55, d.t);
        out.push(rope(d.anchor + Vec3::Y * 0.1, g.player.pos + Vec3::Y * (0.2 + 1.5 * k), 1.0));
    }
}

/// Seil von `a` nach `b`.
pub fn rope(a: Vec3, b: Vec3, thick: f32) -> (Item, Mat4) {
    let d = b - a;
    (Item::Rope, Mat4::from_scale_rotation_translation(vec3(thick, d.length().max(0.01), thick), Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)), a))
}

/// Rahmen des Trampolins mit Polster, Beinen und Tritt.
fn frame_model() -> Model {
    let mut m = Model::default();
    let steel = vec3(0.62, 0.66, 0.72);
    let n = 24;
    let p = |k: i32, r: f32, y: f32| { let a = Vec2::from_angle(k as f32 / n as f32 * TAU) * r; vec3(a.x, y, a.y) };
    for k in 0..n {
        m.rod(p(k, BED, HIGH - 0.02), p(k + 1, BED, HIGH - 0.02), 0.05, 0.05, 6, steel, 0.0);
        let c = [vec3(0.95, 0.34, 0.26), vec3(0.98, 0.78, 0.24), vec3(0.24, 0.62, 0.90)][(k / 2 % 3) as usize];
        m.plate([p(k, BED - 0.30, HIGH + 0.03), p(k + 1, BED - 0.30, HIGH + 0.03), p(k + 1, BED + 0.10, HIGH + 0.03), p(k, BED + 0.10, HIGH + 0.03)], Vec3::ZERO, c);
        m.plate([p(k, BED + 0.10, HIGH + 0.03), p(k + 1, BED + 0.10, HIGH + 0.03), p(k + 1, BED + 0.10, HIGH - 0.10), p(k, BED + 0.10, HIGH - 0.10)], Vec3::ZERO, c * 0.85);
        if k % 4 == 0 {
            m.rod(p(k, BED, HIGH), p(k, BED + 0.12, -0.7), 0.045, 0.045, 6, steel * 0.9, 0.0);
        }
    }
    m.cuboid(vec3(0.0, 0.36, BED + 0.42), vec3(0.42, 0.04, 0.22), vec3(0.70, 0.48, 0.26));
    for x in [-0.34, 0.34] {
        m.rod(vec3(x, 0.34, BED + 0.42), vec3(x, -0.6, BED + 0.46), 0.035, 0.035, 6, steel, 0.0);
    }
    m
}

/// Torwand; der Ball kommt aus Richtung -z. Modell-x zeigt nach links, vom Ball aus gesehen.
fn board_model() -> Model {
    let mut m = Model::default();
    let (white, blue, red) = (vec3(0.95, 0.95, 0.92), vec3(0.20, 0.42, 0.78), vec3(0.90, 0.24, 0.20));
    let foot = 0.12;
    for (k, (hx, hy, _)) in HOLES.into_iter().enumerate() {
        let hx = -hx;
        let (x0, x1) = [(-BOARD.x, -0.52), (-0.52, 0.52), (0.52, BOARD.x)][k];
        let c = if k == 1 { white } else { blue };
        let (y0, y1) = ((hy - 0.46).max(foot), (hy + 0.46).min(BOARD.y));
        for (z, from) in [(-0.05, 1.0), (0.05, -1.0)] {
            let mut rect = |a: f32, b: f32| if b - a > 0.01 {
                m.plate([vec3(x0, a, z), vec3(x1, a, z), vec3(x1, b, z), vec3(x0, b, z)], vec3(0.0, 1.0, from * 9.0), c);
            };
            rect(foot, y0);
            rect(y1, BOARD.y);
            // Vom Kreis bis zum Rand des Felds
            let n = 28;
            let edge = |j: i32| {
                let d = Vec2::from_angle(j as f32 / n as f32 * TAU);
                let fx = if d.x > 1e-4 { (x1 - hx) / d.x } else if d.x < -1e-4 { (x0 - hx) / d.x } else { 99.0 };
                let fy = if d.y > 1e-4 { (y1 - hy) / d.y } else if d.y < -1e-4 { (y0 - hy) / d.y } else { 99.0 };
                (vec2(hx, hy) + d * HOLE, vec2(hx, hy) + d * (HOLE + 0.07), vec2(hx, hy) + d * fx.min(fy))
            };
            for j in 0..n {
                let (a, b) = (edge(j), edge(j + 1));
                let v = |p: Vec2| p.extend(z);
                m.plate([v(a.1), v(b.1), v(b.2), v(a.2)], vec3(0.0, 1.0, from * 9.0), c);
                m.plate([v(a.0), v(b.0), v(b.1), v(a.1)], vec3(0.0, 1.0, from * 9.0), red);
                // Lücken in den Ecken der Felder
                for corner in [vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)] {
                    let t = |p: Vec2| (p - vec2(hx, hy)).to_angle().rem_euclid(TAU);
                    let (lo, hi, q) = (j as f32 / n as f32 * TAU, (j + 1) as f32 / n as f32 * TAU, t(corner));
                    if q > lo && q < hi {
                        m.plate([v(a.2), v(corner), v(b.2), v(b.2)], vec3(0.0, 1.0, from * 9.0), c);
                    }
                }
                if from > 0.0 {
                    let w = |p: Vec2| p.extend(0.05);
                    m.plate([v(a.0), v(b.0), w(b.0), w(a.0)], vec3(hx + (a.0.x - hx) * 3.0, hy + (a.0.y - hy) * 3.0, 0.0), red * 0.8);
                }
            }
        }
    }
    let wood = vec3(0.60, 0.40, 0.22);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * (BOARD.x + 0.04), 1.05, 0.0), vec3(0.06, 1.46, 0.08), wood);
        m.rod(vec3(s * BOARD.x, 1.7, 0.05), vec3(s * BOARD.x, -0.1, 1.0), 0.045, 0.045, 6, wood * 0.9, 0.2);
    }
    m.cuboid(vec3(0.0, BOARD.y + 0.04, 0.0), vec3(BOARD.x + 0.10, 0.05, 0.08), wood);
    m.cuboid(vec3(0.0, foot - 0.04, 0.0), vec3(BOARD.x, 0.05, 0.08), wood);
    m
}

/// Rinne der Wasserrutsche samt Stützen, im Raster des Turms.
fn slide_model() -> Model {
    let mut m = Model::default();
    let pts = path();
    let n = pts.len() - 1;
    let cross = |k: usize| {
        let d = pts[(k + 1).min(n)] - pts[k.saturating_sub(1)];
        let side = vec3(d.z, 0.0, -d.x).normalize();
        // Flache Mitte, hochgezogene Ränder
        [(-0.56, 0.42), (-0.44, 0.10), (-0.20, 0.0), (0.20, 0.0), (0.44, 0.10), (0.56, 0.42)].map(|(x, y)| pts[k] + side * x + Vec3::Y * y)
    };
    for k in 0..n {
        let (a, b) = (cross(k), cross(k + 1));
        let mid = pts[k] + Vec3::Y * 0.6;
        let c = if k / 4 % 2 == 0 { vec3(0.16, 0.62, 0.92) } else { vec3(0.98, 0.80, 0.22) };
        for j in 0..5 {
            let inner = if j == 2 { vec3(0.62, 0.90, 1.0) } else { c };
            let q = [a[j], a[j + 1], b[j + 1], b[j]];
            m.plate(q, pts[k] - Vec3::Y * 3.0, inner);
            let low = q.map(|p| p + (p - mid).normalize() * 0.05);
            m.plate(low, mid, c * 0.75);
        }
        for j in [0, 5] {
            m.rod(a[j], b[j], 0.035, 0.035, 5, c * 0.9, 0.0);
        }
        if k % 13 == 7 {
            // Stütze außen neben der Rinne
            let d = pts[k + 1] - pts[k];
            let out = vec3(d.z, 0.0, -d.x).normalize();
            let c = vec3(-4.8, 0.0, 2.9);
            let out = if (pts[k] - c).dot(out) < 0.0 { -out } else { out };
            let top = pts[k] + out * 0.70 + Vec3::Y * 0.30;
            let steel = vec3(0.90, 0.92, 0.94);
            m.rod(top, vec3(top.x, -5.0, top.z), 0.07, 0.07, 7, steel, 0.0);
            m.rod(top, pts[k] - Vec3::Y * 0.06, 0.05, 0.05, 6, steel * 0.9, 0.0);
        }
    }
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    match i {
        Item::Bed => {
            // Schwarzes Tuch, in der Mitte 1 tief; wird beim Zeichnen gestaucht
            let (n, rings) = (20, 5);
            let p = |k: i32, r: i32| { let q = r as f32 / rings as f32; let a = Vec2::from_angle(k as f32 / n as f32 * TAU) * q * (BED - 0.28); vec3(a.x, q * q - 1.0, a.y) };
            for (k, r) in (0..n).flat_map(|k| (0..rings).map(move |r| (k, r))) {
                let c = if r == rings - 1 { vec3(0.30, 0.32, 0.38) } else { vec3(0.13, 0.14, 0.18) };
                m.plate([p(k, r), p(k + 1, r), p(k + 1, r + 1), p(k, r + 1)], vec3(0.0, -90.0, 0.0), c);
            }
        }
        Item::Football => {
            m.blob(Vec3::ZERO, Vec3::splat(BALL), 0.0, 2, false, vec3(0.96, 0.96, 0.96), 0.0, 1);
            let g = 1.618;
            for (a, b) in [(1.0, g), (1.0, -g), (-1.0, g), (-1.0, -g)] {
                for d in [vec3(0.0, a, b), vec3(a, b, 0.0), vec3(b, 0.0, a)] {
                    let d = d.normalize();
                    m.disc(d * BALL * 1.012, d, 0.052, 5, vec3(0.10, 0.10, 0.13), 0.0);
                }
            }
        }
        Item::Rope => m.rod(Vec3::ZERO, Vec3::Y, 0.028, 0.028, 6, vec3(0.98, 0.52, 0.14), 0.0),
        Item::Chute2 => return slide_model(),
        _ => {}
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(g: &mut Game, n: i32, input: Input) {
        (0..n).for_each(|_| g.step_world(&input));
    }

    /// Rückwärtssalto, Schraube und Grätsche zählen, auch zusammen; unfertig gelandet gibt es nichts.
    #[test]
    fn stunts_on_the_trampoline() {
        let mut g = (0..8).map(Game::new).find(|g| g.things.park.tramp.is_some()).unwrap();
        let q = g.things.park.tramp.unwrap();
        let act = Input { act: true, ..Default::default() };
        let dig = Input { dig: true, ..Default::default() };
        let dive = Input { dive: true, ..Default::default() };
        let mut go = |up: f32, keys: &[(Input, i32)]| {
            put(&mut g, q + Vec3::Y * HIGH, Vec2::Y);
            hold(&mut g, 5, Input::default());
            (g.sports.points, g.sports.message, g.things.park.streak) = (0, None, 0);
            g.player.launch(up);
            hold(&mut g, 12, Input::default());
            for (i, n) in keys {
                hold(&mut g, *n, *i);
                hold(&mut g, 2, Input::default());
            }
            // Bis zur nächsten Landung
            for _ in 0..600 {
                hold(&mut g, 1, Input::default());
                if g.sports.message.is_some() {
                    break;
                }
            }
            assert!(g.player.stunt == Default::default());
            (g.sports.points, g.sports.message.clone().map(|m| m.0).unwrap_or_default())
        };
        assert_eq!(go(12.0, &[(act, 3)]), (7, "RÜCKWÄRTSSALTO! +7".into()));
        assert_eq!(go(12.0, &[(dig, 3)]), (6, "SCHRAUBE! +6".into()));
        assert_eq!(go(12.0, &[(dive, 60)]), (5, "GRÄTSCHE! +5".into()));
        assert_eq!(go(15.0, &[(act, 3), (act, 3), (dig, 3)]), (25, "2-FACHER RÜCKWÄRTSSALTO + SCHRAUBE! +25".into()));
        let jump = Input { jump: true, ..Default::default() };
        assert_eq!(go(15.0, &[(Input::default(), 10), (jump, 1), (act, 3)]), (17, "SALTO + RÜCKWÄRTSSALTO! +17".into()));
        assert_eq!(go(5.0, &[(act, 3), (act, 3), (act, 3)]).0, 0);
        assert_eq!(go(8.0, &[(dive, 400)]).0, 0);
    }

    fn put(g: &mut Game, q: Vec3, face: Vec2) {
        g.player.enter(State::Ground);
        (g.player.pos, g.player.face, g.player.vel) = (q, face, Vec3::ZERO);
        g.stream(usize::MAX);
    }

    /// Mit gehaltener Taste geht es immer höher, Salti zählen, ohne Taste schwingt es aus.
    #[test]
    fn trampoline_throws_you_up() {
        let mut found = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let Some(q) = g.things.park.tramp else { continue };
            found += 1;
            put(&mut g, q + Vec3::Y * HIGH, Vec2::Y);
            hold(&mut g, 10, Input::default());
            assert!((g.player.pos.y - q.y - HIGH).abs() < 0.05, "trägt nicht");
            let mut high: f32 = 0.0;
            hold(&mut g, 1, Input { jump: true, jump_held: true, ..Default::default() });
            for _ in 0..120 * 14 {
                hold(&mut g, 1, Input { jump_held: true, ..Default::default() });
                high = high.max(g.player.pos.y - q.y);
            }
            assert!((5.0..9.5).contains(&high), "{high}");
            // Im Steigen einmal tippen: ein Salto
            for _ in 0..400 {
                hold(&mut g, 1, Input { jump_held: true, ..Default::default() });
                if g.player.state == State::Air && (4.0..9.0).contains(&g.player.vel.y) {
                    break;
                }
            }
            hold(&mut g, 1, Input { jump: true, jump_held: true, ..Default::default() });
            hold(&mut g, 260, Input { jump_held: true, ..Default::default() });
            assert_eq!(g.sports.flips, 1);
            hold(&mut g, 120 * 12, Input::default());
            assert_eq!(g.player.state, State::Ground);
        }
        assert!(found >= 6, "nur {found} Trampoline");
    }

    /// Trampolin und Torwand finden trotz aller anderen Bauten fast überall Platz.
    #[test]
    fn most_worlds_have_a_park() {
        let all: Vec<(u32, bool, bool)> = std::thread::scope(|sc| {
            let jobs: Vec<_> = (0..3).map(|t| sc.spawn(move || (0..36).skip(t).step_by(3).map(|seed| { let g = Game::new(seed); (seed, g.things.park.tramp.is_some(), g.things.park.board.is_some()) }).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let (tramps, boards) = (all.iter().filter(|q| q.1).count(), all.iter().filter(|q| q.2).count());
        println!("{tramps} Trampoline, {boards} Torwände in {} Welten, ohne Torwand: {:?}", all.len(), all.iter().filter(|q| !q.2).map(|q| q.0).collect::<Vec<_>>());
        assert!(tramps >= 28 && boards >= 28);
    }

    /// Ruhig gezielt fällt der Ball in jedes der drei Löcher; daneben prallt er ab.
    #[test]
    fn all_three_holes_can_be_hit() {
        let mut found = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let Some((spot, dir)) = g.things.park.board.as_ref().map(|b| (b.spot, b.dir)) else { continue };
            found += 1;
            put(&mut g, spot - vec3(dir.x, 0.0, dir.y), dir);
            let shoot = |g: &mut Game, want: Vec2| {
                assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Kick(_)))));
                let right = vec2(-dir.y, dir.x);
                for k in 0..1500 {
                    let b = g.things.park.board.as_ref().unwrap();
                    let off = g.sports.sight.map(|q| want - vec2(flat(q - b.pos).dot(right), q.y - b.pos.y));
                    if k > 200 && off.is_some_and(|o| o.length() < 0.08) {
                        break;
                    }
                    let o = off.unwrap_or(Vec2::ZERO).clamp_length_max(0.2) * 5.0;
                    hold(g, 1, Input { act: true, dir: right * o.x + dir * o.y, ..Default::default() });
                }
                hold(g, 300, Input::default());
            };
            for (k, (x, y, _)) in HOLES.into_iter().enumerate() {
                shoot(&mut g, vec2(-x, y));
                assert_eq!(g.sports.holed, k as u32 + 1, "Welt {seed}, Loch {k}");
            }
            assert_eq!(g.sports.points, 10 + 15 + 20 + 30);
            shoot(&mut g, vec2(1.2, 0.7));
            assert_eq!(g.sports.holed, 3);
        }
        assert!(found >= 6, "nur {found} Torwände");
    }

    /// Die Rutsche läuft frei über dem Boden und endet im tiefen Wasser.
    #[test]
    fn slide_ends_in_the_lake() {
        for seed in 0..12 {
            let mut g = Game::new(seed);
            let q = g.things.park.slide.clone();
            put(&mut g, q[0], Vec2::X);
            for (k, p) in q.iter().enumerate() {
                assert!(p.y - 0.1 > g.world.height(p.x, p.z), "Welt {seed}: Punkt {k} steckt im Boden");
            }
            assert!(q.windows(2).all(|a| a[1].y < a[0].y + 1e-3));
            hold(&mut g, 40, Input::default());
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Slide))), "Welt {seed}: {}", g.player.pos - q[0]);
            hold(&mut g, 2, Input { act: true, ..Default::default() });
            let n = (0..120 * 14).find(|_| { hold(&mut g, 1, Input::default()); g.player.state == State::Swim });
            assert!(n.is_some_and(|n| n > 300), "Welt {seed}: {n:?}, {:?} {}", g.player.state, g.player.pos);
            assert_eq!(g.sports.slides, 1);
        }
    }

    /// Am Gummiseil geht es tief hinunter, wieder hoch und zurück auf die Brücke.
    #[test]
    fn bungee_from_the_bridge() {
        let (mut done, mut seen) = (0, 0);
        for seed in 0..12 {
            let mut g = Game::new(seed);
            'far: for k in 0..10 {
                let c = Vec2::from_angle(k as f32 * 0.8) * (50.0 + 14.0 * k as f32);
                put(&mut g, vec3(c.x, 0.0, c.y), Vec2::X);
                for i in 0..g.things.bridges.len() {
                    let b = &g.things.bridges[i];
                    let mid = b.a.lerp(b.b, 0.5);
                    let d = flat(b.b - b.a).normalize();
                    let top = b.top(flat(mid), 0.0).unwrap();
                    put(&mut g, vec3(mid.x, top, mid.z), vec2(-d.y, d.x));
                    g.sports.cord = false;
                    hold(&mut g, 5, Input::default());
                    assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Leap(_)))));
                    g.sports.cord = true;
                    seen += 1;
                    if !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Leap(_)))) {
                        continue;
                    }
                    hold(&mut g, 2, Input { act: true, ..Default::default() });
                    let (mut low, mut ups, mut was) = (f32::MAX, 0, 0.0);
                    for _ in 0..120 * 40 {
                        hold(&mut g, 1, Input::default());
                        low = low.min(g.player.pos.y);
                        assert!(g.player.pos.y > g.world.height(g.player.pos.x, g.player.pos.z), "Welt {seed}: Aufprall");
                        ups += (was < 0.0 && g.player.vel.y > 0.0) as i32;
                        was = g.player.vel.y;
                        if g.player.state != State::Tour {
                            break;
                        }
                    }
                    assert!(top - low > 6.0 && ups >= 2, "{} {ups}", top - low);
                    assert!(g.player.state == State::Ground && (g.player.pos.y - top).abs() < 0.2 && g.sports.leaps == 1);
                    done += 1;
                    break 'far;
                }
            }
        }
        println!("{done} von {seen} Brücken taugen zum Springen");
        assert!(done >= 8 && done * 10 >= seen * 8, "nur {done} von {seen} Brücken");
    }
}
