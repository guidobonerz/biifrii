//! Schießbude wie auf dem Jahrmarkt: Tontauben steigen auf, Tierfiguren aus Blech ziehen auf Schienen vorbei.

use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, DT, Game, Pad};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::textures::Canvas;
use crate::things::{Things, flat};
use crate::world::{Spot, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Ebene Fläche ringsum, Auslauf ins Gelände
pub const EVEN: f32 = 7.0;
pub const BLEND: f32 = 11.0;
/// Halbe Breite; Standplatz, Tresen, vordere und hintere Schiene, Rückwand entlang der Schussrichtung
const WIDE: f32 = 3.3;
const STAND: f32 = -3.1;
const DESK: f32 = -2.2;
const RAILS: [(f32, f32); 2] = [(3.6, 0.45), (4.3, 1.30)];
const WALL: f32 = 4.9;
/// Auge der Kamera: Höhe und Lage hinter dem Standplatz
const EYE: (f32, f32) = (2.50, -5.7);
/// Seitlicher Versatz der Kamera, damit der Lauf zu sehen ist, und ihr Blickwinkel
const BESIDE: f32 = -0.55;
const ZOOM: f32 = 0.74;
/// Blechfiguren und Tontauben sind größer als echte
const TALL: f32 = 1.35;
const DISC: f32 = 2.3;
/// Wie weit sich das Gewehr schwenken lässt: seitlich, hinab, hinauf; Tempo mit dem Stick
const SWING: f32 = 0.72;
const LOW: f32 = -0.30;
const HIGH: f32 = 0.66;
const TURN: f32 = 0.95;
/// Die Kamera schwenkt so viel davon mit.
const PAN: f32 = 0.72;
/// Zeit zwischen zwei Schüssen
const RELOAD: f32 = 0.55;
/// Ziele je Runde, Punkte je Treffer und für alle
pub const CLAYS: u32 = 10;
pub const TINS: u32 = 12;
const HIT: (u32, u32) = (5, 4);
const ALL: u32 = 50;
/// Treffer so nah an der Schusslinie; Schrot streut
const SPREAD: (f32, f32) = (0.46, 0.38);
const FALL: f32 = 5.6;
const KINDS: [Item; 4] = [Item::TinHare, Item::TinDuck, Item::TinStag, Item::TinBear];

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

struct Clay {
    pos: Vec3,
    vel: Vec3,
}

/// Blechfigur: Schiene, Weg seit dem Start, Tempo, seit wann umgefallen
struct Tin {
    row: usize,
    kind: usize,
    x: f32,
    v: f32,
    down: Option<f32>,
}

pub struct Range {
    pub spot: Spot,
    clays: Vec<Clay>,
    tins: Vec<Tin>,
}

/// Eine Runde am Tresen; gezielt wird als Winkel zur Schussrichtung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub tins: bool,
    pub side: f32,
    pub up: f32,
    pub t: f32,
    sent: u32,
    hits: u32,
    pub cool: f32,
    pub fire: bool,
    /// Pause nach dem letzten Ziel
    over: f32,
    seed: u32,
    /// So stand die Kamera zuletzt; was seither dazukam, war die Maus oder der rechte Stick
    gaze: Option<(f32, f32)>,
}

impl Range {
    pub fn new(spot: Spot) -> Self {
        Range { spot, clays: Vec::new(), tins: Vec::new() }
    }

    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        up3(self.spot.place(x, z), self.spot.pos.y + y)
    }

    /// Rechts aus Sicht des Schützen
    fn right(&self) -> Vec2 {
        vec2(-self.spot.dir.y, self.spot.dir.x)
    }

    fn along(&self, side: f32, up: f32) -> Vec3 {
        let d = self.spot.dir * side.cos() + self.right() * side.sin();
        up3(d * up.cos(), up.sin())
    }

    /// Winkel, unter denen `to` vom Auge aus liegt.
    fn angles(&self, eye: Vec3, to: Vec3) -> (f32, f32) {
        let d = (to - eye).normalize();
        (flat(d).dot(self.right()).atan2(flat(d).dot(self.spot.dir)), d.y.asin())
    }

    fn foot(&self, q: &Tin) -> Vec3 {
        let (z, y) = RAILS[q.row];
        let x = (q.x - WIDE) * if q.row == 0 { 1.0 } else { -1.0 };
        self.at(x, y - 0.10 + 0.03 * (q.x * 5.0).sin(), z)
    }

    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let y = self.spot.pos.y;
        let put = move |x: f32, z: f32, half: Vec2, top: f32| self.spot.solid(x, z, half, y - 0.5, y + top, false);
        let (mid, deep) = ((RAILS[0].0 + WALL) / 2.0 - 0.1, (WALL - RAILS[0].0) / 2.0 + 0.2);
        [put(0.0, DESK, vec2(2.9, 0.26), 1.0), put(0.0, mid, vec2(WIDE, deep), 2.2), put(-WIDE - 0.45, mid, vec2(0.55, deep), 2.4), put(WIDE + 0.45, mid, vec2(0.55, deep), 2.4)].into_iter()
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        vec![(stand(), self.spot.frame(), 8.0)]
    }

    /// Am Tresen: `Some(true)` rechts, bei den Tierfiguren. Links liegt für den Schützen bei positivem x.
    fn front(&self, p: Vec3) -> Option<bool> {
        let l = self.spot.local(flat(p));
        (l.x.abs() < 2.9 && (DESK - 2.0..DESK).contains(&l.y) && (p.y - self.spot.pos.y).abs() < 1.0).then_some(l.x < 0.0)
    }
}

pub fn offers(s: &Sports, p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if s.shells > 0 && p.state == State::Ground && let Some(tins) = things.range.as_ref().and_then(|r| r.front(p.pos)) {
        out.insert(0, Offer::Fun(Fun::Shoot(tins)));
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let p = &g.player;
    let here = g.sports.shells == 0 && p.state == State::Ground && matches!(g.sports.act, Act::None) && g.things.range.as_ref().is_some_and(|r| r.front(p.pos).is_some());
    here.then_some("DU HAST KEINE PATRONEN.")
}

impl Sports {
    pub fn aiming(&mut self, tins: bool, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let r = things.range.as_mut()?;
        (r.clays, r.tins) = (Vec::new(), Vec::new());
        p.enter(State::Tour);
        (p.vel, p.roll, p.face) = (Vec3::ZERO, 0.0, r.spot.dir);
        self.rounds += 1;
        p.tour = Some(Tour::Range(Round { tins, side: 0.0, up: 0.05, t: 0.0, sent: 0, hits: 0, cool: 0.0, fire: false, over: 0.0, seed: self.rounds, gaze: None }));
        self.noises.push(Noise::Clang);
        self.message = Some((if tins { "HIER KOMMEN DIE TIERE! ALLE AUS BLECH." } else { "ACHTUNG, TONTAUBEN!" }.to_string(), 1.8));
        None
    }
}

pub fn run(g: &mut Game, mut q: Round) {
    let Some(r) = &mut g.things.range else { return g.player.enter(State::Air) };
    let (s, seed) = (&mut g.sports, g.world.seed ^ q.seed.wrapping_mul(977));
    q.t += DT;
    q.cool = (q.cool - DT).max(0.0);
    let want = g.player.helm;
    q.side += want.dot(r.right()) * TURN * DT;
    q.up += want.dot(r.spot.dir) * TURN * 0.8 * DT;
    (q.side, q.up) = (q.side.clamp(-SWING, SWING), q.up.clamp(LOW, HIGH));
    let all = if q.tins { TINS } else { CLAYS };
    let h = |k: u32| hash(q.sent as i32, k as i32, seed);
    if q.sent < all {
        if q.tins {
            if q.t > 1.4 + 1.5 * q.sent as f32 {
                let row = (q.sent % 2) as usize;
                let kind = (h(1) % 4) as usize;
                // Hasen sausen, Bären trotten
                let v = [2.5, 1.9, 1.7, 1.35][kind] * (0.9 + 0.3 * unit(h(2)));
                r.tins.push(Tin { row, kind, x: -0.5, v, down: None });
                q.sent += 1;
            }
        } else {
            // Einzeln, die vierte und die siebte Ansage als Paar
            let call = [0, 1, 2, 3, 3, 4, 5, 6, 6, 7][q.sent as usize];
            if q.t > 1.5 + 2.5 * call as f32 {
                let side = if q.sent == 4 || q.sent == 8 || h(3).is_multiple_of(2) && q.sent != 3 && q.sent != 7 { 1.0 } else { -1.0 };
                let pos = r.at(side * (WIDE + 0.45), 2.3, 4.2);
                let v = vec2(-side * (1.3 + 1.5 * unit(h(4))), 2.2 + 1.8 * unit(h(5)));
                let d = r.spot.place(v.x, v.y) - flat(r.spot.pos);
                r.clays.push(Clay { pos, vel: up3(d, 6.6 + 1.5 * unit(h(6))) });
                s.noises.push(Noise::Whistle);
                q.sent += 1;
            }
        }
    }
    r.clays.iter_mut().for_each(|c| {
        c.vel.y -= FALL * DT;
        c.pos += c.vel * DT;
    });
    let world = &g.world;
    let mut burst: Vec<(i32, Vec3, f32, f32, Bits)> = Vec::new();
    r.clays.retain(|c| {
        let low = c.pos.y < world.height(c.pos.x, c.pos.z).max(r.spot.pos.y) + 0.05;
        if low {
            burst.push((5, c.pos, 0.8, 1.0, Bits::Dust));
        }
        !low
    });
    for t in &mut r.tins {
        t.x += t.v * DT;
        if let Some(d) = &mut t.down {
            *d += DT;
        }
    }
    r.tins.retain(|t| t.x < 2.0 * WIDE + 0.5);
    if std::mem::take(&mut q.fire) && q.cool <= 0.0 && s.shells > 0 && q.t > 0.4 {
        q.cool = RELOAD;
        s.shells -= 1;
        s.noises.push(Noise::Bang);
        let (eye, d) = (g.cam.eye, r.along(q.side, q.up));
        let off = |p: Vec3| (p - eye - d * (p - eye).dot(d).max(0.0)).length();
        let muzzle = g.player.pos + Vec3::Y * 1.35 + d * 1.1;
        burst.push((7, muzzle, 0.5, 0.6, Bits::Smoke));
        burst.push((6, muzzle, 1.2, 0.8, Bits::Spark));
        let had = q.hits;
        r.clays.retain(|c| {
            let hit = off(c.pos) < SPREAD.0;
            if hit {
                q.hits += 1;
                burst.push((16, c.pos, 3.0, 1.5, Bits::Stone));
                burst.push((8, c.pos, 2.0, 1.0, Bits::Dust));
            }
            !hit
        });
        // Auf der Schiene fällt nur die Figur, die am nächsten am Kreuz steht
        let spot: Vec<f32> = r.tins.iter().map(|t| if t.down.is_none() && t.x > 0.1 && t.x < 2.0 * WIDE - 0.1 { off(r.foot(t) + Vec3::Y * 0.36 * TALL) } else { 9.0 }).collect();
        if let Some(k) = (0..spot.len()).min_by(|a, b| spot[*a].total_cmp(&spot[*b])).filter(|k| spot[*k] < SPREAD.1) {
            let at = r.foot(&r.tins[k]) + Vec3::Y * 0.36 * TALL;
            r.tins[k].down = Some(0.0);
            q.hits += 1;
            burst.push((8, at, 1.8, 1.6, Bits::Spark));
        }
        let n = q.hits - had;
        if n > 0 {
            s.points += n * if q.tins { HIT.1 } else { HIT.0 };
            s.shot_down += n;
            s.noises.push(if q.tins { Noise::Clang } else { Noise::Crack });
            if n == 2 {
                s.message = Some(("DOPPELTREFFER!".to_string(), 1.2));
            }
        }
    }
    for (n, at, side, up, kind) in burst {
        g.burst(n, at, side, up, kind);
    }
    let (Some(r), s) = (&mut g.things.range, &mut g.sports) else { return };
    let clear = q.sent == all && r.clays.is_empty() && r.tins.iter().all(|t| t.down.is_some());
    let empty = s.shells == 0 && q.cool <= 0.0;
    q.over = if clear || empty { q.over + DT } else { 0.0 };
    let quit = q.t > 0.5 && (g.player.held || g.player.sink);
    let p = &mut g.player;
    p.pos = r.at(0.0, 0.0, STAND);
    p.face = r.spot.dir * q.side.cos() + r.right() * q.side.sin();
    p.vel = Vec3::ZERO;
    if q.over < 0.7 && !quit {
        p.tour = Some(Tour::Range(q));
        return;
    }
    p.enter(State::Ground);
    p.tour = None;
    (r.clays, r.tins) = (Vec::new(), Vec::new());
    if q.sent < all && !empty {
        return;
    }
    let best = if q.tins { &mut s.tin_best } else { &mut s.clay_best };
    *best = (*best).max(q.hits);
    let (hits, back) = (q.hits, all);
    s.verdict = Some((if hits == all {
        s.points += ALL;
        s.shells += back;
        s.noises.push(Noise::Found);
        format!("ALLE {all} GETROFFEN! +{ALL} UND {back} PATRONEN!")
    } else if empty && q.sent < all {
        format!("PATRONEN ALLE! {hits} VON {all} GETROFFEN.")
    } else {
        format!("{hits} VON {all} ZIELEN GETROFFEN!")
    }, 3.4));
}

/// Kamera über der Schulter; Maus und rechter Stick zielen mit.
pub fn film(g: &mut Game, pad: &Pad) {
    let (Some(r), Some(Tour::Range(q))) = (&g.things.range, &mut g.player.tour) else { return };
    if let Some((yaw, pitch)) = q.gaze {
        q.side = (q.side + (g.cam.yaw - yaw) * 0.7).clamp(-SWING, SWING);
        q.up = (q.up - (g.cam.pitch - pitch) * 0.7).clamp(LOW, HIGH);
    }
    q.fire |= pad.shoot && q.cool <= 0.0;
    let (side, up) = (q.side * PAN, q.up * PAN);
    let mut eye = r.at(BESIDE, EYE.0, EYE.1);
    eye.y = eye.y.max(g.world.height(eye.x, eye.z) + 0.5);
    let (c, k) = (&mut g.cam, 1.0 - (-9.0 * DT).exp());
    let k = if q.t < 0.8 { k } else { 1.0 - (-30.0 * DT).exp() };
    c.eye += (eye - c.eye) * k;
    c.focus += (eye + r.along(side, up) * 3.0 - c.focus) * k;
    c.fov += (ZOOM - c.fov) * k.max(0.15);
    (c.yaw, c.pitch) = (r.spot.dir.x.atan2(-r.spot.dir.y) + side, 0.15);
    q.gaze = Some((c.yaw, c.pitch));
}

/// Ruhige Hand für Prüfbilder und Tests: Abstand des Kreuzes zum nächsten Ziel, und ob es sitzt.
pub fn lead(g: &Game) -> Option<(Vec2, bool)> {
    let (r, Some(Tour::Range(q))) = (g.things.range.as_ref()?, g.player.tour) else { return None };
    let tins = r.tins.iter().filter(|t| t.down.is_none() && (0.5..2.0 * WIDE - 0.3).contains(&t.x)).map(|t| r.foot(t) + Vec3::Y * 0.36 * TALL);
    let goals = r.clays.iter().filter(|c| c.vel.y < 3.5).map(|c| c.pos).chain(tins);
    let d = goals.map(|p| r.angles(g.cam.eye, p)).map(|(a, b)| vec2(a - q.side, b - q.up)).min_by(|a, b| a.length().total_cmp(&b.length()))?;
    Some((d, d.length() < 0.020))
}

/// Fadenkreuz, Patronen und Treffer der Runde.
pub fn draw(c: &mut Canvas, g: &Game, pad: bool) {
    let (Some(r), Some(Tour::Range(q))) = (&g.things.range, g.player.tour) else { return };
    const GOLD: [u8; 3] = [255, 226, 96];
    const WHITE: [u8; 3] = [255, 252, 240];
    let (at, seen) = crate::render::project(g, g.cam.eye + r.along(q.side, q.up) * 12.0, c.w as f32, c.h as f32);
    if seen {
        let (x, y) = (at.x as i32, at.y as i32);
        let ink = if q.cool > 0.0 { [200, 206, 214] } else { GOLD };
        let gap = 5 + (q.cool * 14.0) as i32;
        for (dx, dy, w, h) in [(-gap - 6, 0, 6, 1), (gap + 1, 0, 6, 1), (0, -gap - 6, 1, 6), (0, gap + 1, 1, 6), (0, 0, 1, 1)] {
            c.rect(x + dx - 1, y + dy - 1, w + 2, h + 2, [24, 26, 44]);
            c.rect(x + dx, y + dy, w, h, ink);
        }
    }
    c.text_center(14, 2, &format!("{} VON {} GETROFFEN", q.hits, if q.tins { TINS } else { CLAYS }), WHITE);
    c.text_center(28, 1, &format!("PATRONEN: {}", g.sports.shells), if g.sports.shells < 4 { [240, 110, 84] } else { GOLD });
    c.text_center(c.h - 16, 1, if pad { "STICK ZIELT. X: SCHIESSEN   A: AUFHÖREN" } else { "WASD ODER MAUS ZIELT. F: SCHIESSEN   LEERTASTE: AUFHÖREN" }, WHITE);
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(r) = g.things.range.as_ref().filter(|r| r.spot.pos.distance(g.cam.eye) < 110.0) else { return };
    let busy = matches!(g.player.tour, Some(Tour::Range(_)));
    let f = r.spot.frame();
    if !busy {
        // Auf dem Tresen: Gewehr, ein Stapel Tontauben links, ein Hase rechts
        out.push((Item::Shotgun, f * Mat4::from_rotation_translation(Quat::from_rotation_y(1.35) * Quat::from_rotation_z(1.5), vec3(-0.35, 1.07, DESK))));
        for k in 0..4 {
            out.push((Item::ClayDisc, f * Mat4::from_translation(vec3(1.7, 1.05 + 0.035 * k as f32, DESK))));
        }
        out.push((Item::TinHare, f * Mat4::from_rotation_translation(Quat::from_rotation_y(std::f32::consts::PI), vec3(-1.7, 1.03, DESK)) * Mat4::from_scale(Vec3::splat(0.7))));
        for (k, x) in [1.3, 2.9, 4.6, 5.6].into_iter().enumerate() {
            let t = Tin { row: k % 2, kind: k, x, v: 0.0, down: None };
            out.push((KINDS[k], tin(r, &t)));
        }
    }
    for c in &r.clays {
        let spin = Quat::from_rotation_y(g.time * 14.0) * Quat::from_rotation_z(0.25);
        out.push((Item::ClayDisc, Mat4::from_scale_rotation_translation(Vec3::splat(DISC), spin, c.pos)));
    }
    for t in &r.tins {
        out.push((KINDS[t.kind], tin(r, t)));
    }
}

/// Die Figuren zeigen dem Schützen ihre Seite und schauen in Fahrtrichtung.
fn tin(r: &Range, t: &Tin) -> Mat4 {
    let yaw = yaw_of(r.spot.dir) + if t.row == 0 { 0.0 } else { std::f32::consts::PI };
    let sign = if t.row == 0 { 1.0 } else { -1.0 };
    let tip = t.down.map_or(0.0, |d| 1.75 * smooth(0.0, 0.28, d));
    Mat4::from_rotation_translation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(sign * tip), r.foot(t)) * Mat4::from_scale(Vec3::splat(TALL))
}

/// Tresen, zwei Schienen hinter Grasbrettern, Waldkulisse und die Wurfhäuschen. +Z ist die Schussrichtung.
fn stand() -> Model {
    let mut m = Model::default();
    let wood = |k: i32| vec3(0.66, 0.45, 0.27) * (0.86 + 0.24 * unit(hash(k, 4, 651)));
    let (blue, white, red) = (vec3(0.18, 0.40, 0.72), vec3(0.97, 0.95, 0.90), vec3(0.88, 0.24, 0.22));
    // Tresen mit Zielscheiben
    m.cuboid(vec3(0.0, 0.99, DESK), vec3(3.0, 0.035, 0.32), wood(1));
    for k in 0..12 {
        let x = -2.9 + (k as f32 + 0.5) * 2.9 / 6.0;
        m.cuboid(vec3(x, 0.46, DESK - 0.18), vec3(2.9 / 12.0, 0.50, 0.05), if k % 2 == 0 { blue } else { white });
    }
    for x in [-1.7, 1.7] {
        for (k, (rad, c)) in [(0.34, red), (0.25, white), (0.16, red), (0.07, white)].into_iter().enumerate() {
            m.disc(vec3(x, 0.50, DESK - 0.235 - 0.006 * k as f32), -Vec3::Z, rad, 20, c, 0.0);
        }
    }
    for s in [-1.0, 1.0] {
        m.rod(vec3(s * 2.95, -0.5, DESK), vec3(s * 2.95, 1.25, DESK), 0.075, 0.07, 8, wood(5), 0.4);
        m.blob(vec3(s * 2.95, 1.33, DESK), Vec3::splat(0.12), 0.0, 2, false, red, 0.0, 1);
    }
    // Kulisse: Himmel und Tannen
    m.cuboid(vec3(0.0, 1.20, WALL), vec3(WIDE, 1.20, 0.05), vec3(1.75, 1.55, 1.10));
    for k in 0..11 {
        let (h, x) = (hash(k, 7, 652), -WIDE + 0.35 + k as f32 * 0.58);
        let (w, top, c) = (0.30 + 0.10 * unit(h), 1.45 + 0.60 * unit(h >> 8), vec3(0.85, 1.20, 0.62) * (0.80 + 0.35 * unit(h >> 16)));
        for (j, (a, b)) in [(0.0, 1.0), (0.32, 0.78), (0.60, 0.52)].into_iter().enumerate() {
            let z = WALL - 0.06 - 0.008 * (k % 2) as f32 - 0.004 * j as f32;
            let (lo, hi) = (0.55 + (top - 0.55) * a, 0.55 + (top - 0.55) * (a + 0.48).min(1.0));
            m.plate([vec3(x - w * b, lo, z), vec3(x + w * b, lo, z), vec3(x, hi, z), vec3(x, hi, z)], Vec3::Z * 99.0, c * (1.0 + 0.08 * j as f32));
        }
    }
    // Grasbretter verdecken die Schienen
    for (row, (z, y)) in RAILS.into_iter().enumerate() {
        let grass = [vec3(0.55, 1.15, 0.42), vec3(0.72, 1.30, 0.50)][row];
        m.cuboid(vec3(0.0, y / 2.0, z - 0.16), vec3(WIDE, y / 2.0, 0.04), grass);
        m.rod(vec3(-WIDE, y - 0.12, z), vec3(WIDE, y - 0.12, z), 0.025, 0.025, 6, crate::models::STEEL * 0.7, 0.0);
        for k in 0..44 {
            let h = hash(k, row as i32, 653);
            let x = -WIDE + 0.05 + k as f32 * 2.0 * (WIDE - 0.05) / 43.0;
            m.block(vec3(x, y + 0.02, z - 0.16), vec3(0.045, 0.0, 0.0), vec3(0.03 * (unit(h) - 0.5), 0.06 + 0.05 * unit(h >> 8), 0.0), Vec3::Z * 0.03, grass * (0.92 + 0.2 * unit(h >> 16)));
        }
    }
    // Wurfhäuschen links und rechts, oben offen für die Tontauben
    for s in [-1.0, 1.0] {
        let x = s * (WIDE + 0.45);
        for k in 0..5 {
            m.cuboid(vec3(x, 0.22 + 0.44 * k as f32, 4.2), vec3(0.50, 0.215, 0.85), if k % 2 == 0 { red } else { white });
        }
        m.cuboid(vec3(x, 2.24, 4.2), vec3(0.58, 0.05, 0.93), wood(9));
        m.cuboid(vec3(x, 2.30, 4.2), vec3(0.26, 0.02, 0.50), vec3(0.10, 0.10, 0.13));
        m.disc(vec3(x, 1.25, 3.335), -Vec3::Z, 0.34, 20, vec3(0.98, 0.84, 0.30), 0.0);
        m.disc(vec3(x, 1.25, 3.325), -Vec3::Z, 0.27, 20, if s < 0.0 { vec3(0.94, 0.48, 0.20) } else { vec3(0.30, 0.34, 0.42) }, 0.0);
        m.rod(vec3(x, 2.2, 4.9), vec3(x, 4.1, 4.9), 0.045, 0.035, 7, wood(11), 0.3);
        m.plate([vec3(x, 4.05, 4.9), vec3(x + 0.85, 3.80, 4.9), vec3(x, 3.50, 4.9), vec3(x, 3.50, 4.9)], Vec3::Z * 99.0, if s < 0.0 { red } else { blue });
        m.plate([vec3(x, 4.05, 4.91), vec3(x + 0.85, 3.80, 4.91), vec3(x, 3.50, 4.91), vec3(x, 3.50, 4.91)], -Vec3::Z * 99.0, if s < 0.0 { red } else { blue });
    }
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (steel, wood) = (crate::models::STEEL, vec3(0.50, 0.28, 0.14));
    // Silhouetten: flach, Nase nach +X, Ursprung unten auf der Schiene
    const FLAT: f32 = 0.022;
    let dark = vec3(0.10, 0.09, 0.13);
    let part = |m: &mut Model, x: f32, y: f32, rx: f32, ry: f32| m.blob(vec3(x, y, 0.0), vec3(rx, ry, FLAT), 0.0, 3, false, dark, 0.0, 1);
    let limb = |m: &mut Model, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32| m.rod(vec3(a.0, a.1, 0.0), vec3(b.0, b.1, 0.0), ra, rb, 7, dark, 0.0);
    let target = |m: &mut Model, x: f32, y: f32| {
        for s in [-1.0, 1.0] {
            for (k, (r, c)) in [(0.095, vec3(0.96, 0.94, 0.88)), (0.055, vec3(0.90, 0.22, 0.20))].into_iter().enumerate() {
                m.disc(vec3(x, y, s * (0.036 + 0.006 * k as f32)), Vec3::Z * s, r, 16, c, 0.0);
            }
        }
        m.rod(vec3(0.0, -0.06, 0.0), vec3(0.0, 0.14, 0.0), 0.022, 0.022, 6, steel * 0.7, 0.0);
    };
    match i {
        Item::TinHare => {
            part(&mut m, -0.04, 0.27, 0.25, 0.16);
            part(&mut m, -0.16, 0.25, 0.15, 0.17);
            part(&mut m, 0.22, 0.42, 0.105, 0.085);
            part(&mut m, -0.31, 0.32, 0.055, 0.055);
            limb(&mut m, (0.19, 0.47), (0.09, 0.74), 0.034, 0.022);
            limb(&mut m, (0.24, 0.48), (0.20, 0.76), 0.034, 0.022);
            limb(&mut m, (0.12, 0.22), (0.24, 0.06), 0.045, 0.030);
            limb(&mut m, (-0.18, 0.14), (-0.02, 0.06), 0.045, 0.032);
            target(&mut m, -0.06, 0.28);
        }
        Item::TinDuck => {
            part(&mut m, -0.03, 0.26, 0.27, 0.16);
            part(&mut m, 0.21, 0.55, 0.105, 0.10);
            limb(&mut m, (0.14, 0.30), (0.20, 0.52), 0.085, 0.060);
            limb(&mut m, (0.28, 0.54), (0.42, 0.52), 0.040, 0.022);
            limb(&mut m, (-0.22, 0.30), (-0.38, 0.42), 0.075, 0.020);
            target(&mut m, -0.04, 0.27);
        }
        Item::TinStag => {
            part(&mut m, -0.05, 0.42, 0.26, 0.125);
            limb(&mut m, (0.13, 0.46), (0.25, 0.68), 0.085, 0.055);
            part(&mut m, 0.31, 0.70, 0.095, 0.052);
            for (x, d) in [(0.14, 0.03), (0.08, -0.03), (-0.20, 0.03), (-0.26, -0.03)] {
                limb(&mut m, (x, 0.38), (x + d, 0.03), 0.034, 0.020);
            }
            limb(&mut m, (-0.29, 0.47), (-0.35, 0.40), 0.030, 0.015);
            // Geweih
            for (a, b) in [((0.26, 0.74), (0.17, 0.95)), ((0.17, 0.95), (0.22, 1.05)), ((0.22, 0.84), (0.31, 0.94)), ((0.18, 0.92), (0.08, 1.00)), ((0.28, 0.74), (0.33, 0.88))] {
                limb(&mut m, a, b, 0.018, 0.011);
            }
            target(&mut m, -0.05, 0.42);
        }
        Item::TinBear => {
            part(&mut m, -0.05, 0.38, 0.33, 0.215);
            part(&mut m, 0.30, 0.50, 0.140, 0.125);
            part(&mut m, 0.42, 0.46, 0.070, 0.052);
            part(&mut m, 0.25, 0.63, 0.042, 0.042);
            part(&mut m, -0.38, 0.40, 0.040, 0.040);
            for x in [0.17, 0.06, -0.20, -0.30] {
                limb(&mut m, (x, 0.28), (x + 0.02, 0.06), 0.070, 0.058);
            }
            target(&mut m, -0.05, 0.40);
        }
        Item::ClayDisc => {
            let c = vec3(0.98, 0.46, 0.14);
            m.rod(Vec3::ZERO, Vec3::Y * 0.022, 0.135, 0.130, 20, c, 0.0);
            m.rod(Vec3::Y * 0.022, Vec3::Y * 0.045, 0.095, 0.080, 18, c * 1.05, 0.0);
            m.rod(Vec3::Y * 0.045, Vec3::Y * 0.048, 0.040, 0.038, 14, vec3(0.16, 0.14, 0.15), 0.0);
        }
        _ => {
            // Doppelflinte: Ursprung am Griff, Läufe nach +Z, oben ist +Y
            m.rod(vec3(0.0, -0.005, -0.04), vec3(0.0, 0.035, 0.12), 0.026, 0.032, 9, wood, 0.0);
            m.block(vec3(0.0, -0.030, -0.20), vec3(0.020, 0.0, 0.0), vec3(0.0, 0.055, 0.0), vec3(0.0, 0.025, 0.15), wood);
            m.block(vec3(0.0, -0.062, -0.345), vec3(0.022, 0.0, 0.0), vec3(0.0, 0.070, 0.0), vec3(0.0, 0.0, 0.012), vec3(0.15, 0.13, 0.13));
            m.cuboid(vec3(0.0, 0.045, 0.14), vec3(0.030, 0.034, 0.075), steel * 0.8);
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.018 * s, 0.062, 0.20), vec3(0.018 * s, 0.062, 0.90), 0.019, 0.017, 9, steel * 0.55, 0.0);
            }
            m.block(vec3(0.0, 0.035, 0.38), vec3(0.030, 0.0, 0.0), vec3(0.0, 0.022, 0.0), vec3(0.0, 0.0, 0.14), wood * 1.1);
            m.blob(vec3(0.0, 0.085, 0.88), Vec3::splat(0.008), 0.0, 1, false, vec3(0.95, 0.80, 0.30), 0.0, 1);
            for k in 0..8 {
                let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.032; vec3(0.0, -0.015 + a.y, 0.10 + a.x) };
                m.rod(p(k), p(k + 1), 0.006, 0.006, 5, steel * 0.6, 0.0);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(g: &mut Game, n: i32, pad: Pad) {
        (0..n).for_each(|_| g.step(&pad));
    }

    fn stand_at(seed: u32, tins: bool) -> Game {
        let mut g = Game::new(seed);
        g.home = false;
        let s = g.things.range.as_ref().unwrap_or_else(|| panic!("Welt {seed}: keine Schießbude")).spot;
        let q = s.place(if tins { -1.5 } else { 1.5 }, DESK - 0.9);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel, g.player.face) = (up3(q, s.pos.y), Vec3::ZERO, s.dir);
        g.stream(usize::MAX);
        g.things.cows.clear();
        go(&mut g, 20, Pad::default());
        g
    }

    /// Ohne Patronen geht nichts; wer ruhig zielt, trifft fast alles, auch nur mit dem Stick.
    #[test]
    fn targets_can_be_hit() {
        std::thread::scope(|sc| (0..3).for_each(|t| { sc.spawn(move || {
            for seed in (0..6).skip(t).step_by(3) {
                for tins in [false, true] {
                    let mut g = stand_at(seed, tins);
                    assert!(hint(&g).is_some() && !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Shoot(_)))), "Welt {seed}: ohne Patronen");
                    g.sports.shells = 30;
                    assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Shoot(tins))), "Welt {seed}");
                    go(&mut g, 2, Pad { act: true, ..Default::default() });
                    let (mut shots, mut i) = (0, 0);
                    while let Some(Tour::Range(q)) = g.player.tour {
                        let eye = g.cam.eye;
                        assert!(i < 60 || g.world.height(eye.x, eye.z) < eye.y, "Welt {seed}: Kamera im Boden");
                        let mut pad = Pad::default();
                        if let Some((d, near)) = lead(&g) {
                            // Stick relativ zur Kamera, die leicht mitschwenkt
                            pad.mv = (vec2(d.x, -d.y) * 14.0).clamp_length_max(1.0);
                            pad.act = near && q.cool <= 0.0 && i % 2 == 0;
                        }
                        let had = g.sports.shells;
                        g.step(&pad);
                        shots += (g.sports.shells < had) as u32;
                        i += 1;
                        assert!(i < 120 * 60, "Welt {seed}: Runde endet nicht");
                    }
                    let (best, all) = if tins { (g.sports.tin_best, TINS) } else { (g.sports.clay_best, CLAYS) };
                    println!("Welt {seed}, {}: {best} von {all} mit {shots} Schüssen in {} s", if tins { "Blech" } else { "Ton" }, i / 120);
                    assert!(best * 10 >= all * 8 && g.player.state == State::Ground, "Welt {seed}: {best} von {all}");
                    assert!(g.sports.shells == 30 - shots + if best == all { all } else { 0 });
                }
            }
        }); }));
    }

    /// Auch die Maus zielt: Sie dreht die Kamera, das Gewehr folgt.
    #[test]
    fn the_mouse_aims_too() {
        let mut g = stand_at(2, true);
        g.sports.shells = 5;
        go(&mut g, 2, Pad { act: true, ..Default::default() });
        go(&mut g, 60, Pad::default());
        let now = |g: &Game| match g.player.tour { Some(Tour::Range(q)) => (q.side, q.up), _ => panic!("nicht am Tresen") };
        let was = now(&g);
        for _ in 0..30 {
            (g.cam.yaw, g.cam.pitch) = (g.cam.yaw + 0.01, g.cam.pitch - 0.01);
            go(&mut g, 1, Pad::default());
        }
        let is = now(&g);
        assert!((is.0 - was.0 - 0.21).abs() < 0.03 && (is.1 - was.1 - 0.21).abs() < 0.03, "{was:?} {is:?}");
        go(&mut g, 60, Pad::default());
        assert!((now(&g).0 - is.0).abs() < 0.01, "Gewehr wandert von selbst");
    }

    /// Vor Schieß- und Wurfbude steht nichts Hohes im Blickfeld.
    #[test]
    fn no_trees_block_the_view() {
        use crate::world::PropKind;
        for seed in 0..12 {
            let mut g = Game::new(seed);
            for s in [g.things.range.as_ref().map(|q| q.spot), g.things.booth.as_ref().map(|q| q.spot)].into_iter().flatten() {
                g.player.pos = s.pos;
                g.stream(usize::MAX);
                for q in g.world.chunks.values().flat_map(|c| &c.props).filter(|q| !q.wet() && !matches!(q.kind, PropKind::Grass | PropKind::Flower | PropKind::Gone)) {
                    let l = s.local(flat(q.pos));
                    assert!(!(-crate::world::VIEW + 0.1..3.9).contains(&l.y) || l.x.abs() > 6.4, "Welt {seed}: {} steht im Weg", l);
                }
            }
        }
    }

    /// Springen beendet die Runde; sind die Patronen alle, ist auch Schluss.
    #[test]
    fn a_round_can_end_early() {
        let mut g = stand_at(1, false);
        g.sports.shells = 2;
        go(&mut g, 2, Pad { act: true, ..Default::default() });
        go(&mut g, 90, Pad::default());
        go(&mut g, 3, Pad { jump_held: true, ..Default::default() });
        assert!(g.player.tour.is_none() && g.sports.shells == 2);
        go(&mut g, 120, Pad::default());
        go(&mut g, 2, Pad { act: true, ..Default::default() });
        assert!(g.player.tour.is_some());
        for i in 0..120 * 5 {
            go(&mut g, 1, Pad { act: i > 80 && i % 90 < 3, ..Default::default() });
            if g.player.tour.is_none() {
                break;
            }
        }
        assert!(g.sports.shells == 0 && g.player.tour.is_none(), "{} Patronen", g.sports.shells);
    }
}
