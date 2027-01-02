//! Kletterwald: Baumhaus mit Wasserbomben, Baumwipfelpfad und Hochseilgarten mit Seilrutsche.

use crate::drive::yaw_of;
use crate::models::{self, Model};
use crate::player::{Input, Line, Player, State};
use crate::relics::Solid;
use crate::things::{Fill, G, Pellet, Things, flat};
use crate::world::{Spot, World};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

/// Bäume mit Plattform: seitlich, nach vorn, Höhe über dem höchsten Fuß, halbe Breite.
/// Zuerst das Baumhaus, dann der Wipfelpfad bis zum Ausguck, dann der Hochseilgarten.
pub const NODES: [(f32, f32, f32, f32); 7] =
    [(0.0, 0.0, 5.0, 2.4), (9.5, 2.5, 5.4, 1.5), (18.5, -0.5, 6.2, 1.5), (27.5, 2.0, 7.2, 1.9), (-9.0, 1.5, 5.0, 1.5), (-17.5, -1.0, 5.3, 1.5), (-26.0, 1.0, 5.6, 1.5)];
const LINKS: [(usize, usize, Way); 6] = [(0, 1, Way::Path), (1, 2, Way::Path), (2, 3, Way::Path), (0, 4, Way::Wobble), (4, 5, Way::Rope), (5, 6, Way::Logs)];
/// Aufgänge mit Leiter
const CLIMBS: [usize; 3] = [0, 3, 4];
pub const LOOKOUT: usize = 3;
const COURSE: usize = 4;
const LAST: usize = 6;
/// Ende der Seilrutsche
const LANDING: (f32, f32) = (-8.0, -22.0);
const RAIL: f32 = 1.0;
/// Hütte auf dem Baumhaus: halbe Breite, vorn, hinten, Höhe
const HUT: (f32, f32, f32, f32) = (1.9, 0.75, 2.25, 2.3);
/// Baumstamm (halb) und Höhe der Krone über der Plattform
const TRUNK: f32 = 0.36;
/// So hoch über der Plattform beginnt die Krone
const CROWN: f32 = 5.4;
/// Halbe Länge eines hängenden Balkens, seine Aufhängung und ihr Ausschlag
const LOG: f32 = 0.32;
pub const HANG: f32 = 2.6;
const SWING: f32 = 0.30;
/// Absprung von Balken zu Balken
const HOP: f32 = 4.2;
/// Wasserbombe: ganz nah, ganz weit, Zeit bis dahin
const BOMB: (f32, f32, f32) = (1.0, 6.0, 1.3);
/// Hier liegen reihum die Zielscheiben für Wasserbomben.
const MARKS: [(f32, f32); 6] = [(0.8, -5.2), (4.4, -3.2), (-4.2, -3.6), (1.0, 5.4), (-4.4, 3.4), (3.4, -5.4)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// Fester Steg mit Netz
    Path,
    /// Wackelbrücke
    Wobble,
    /// Drahtseil
    Rope,
    /// Hängende Balken
    Logs,
}

/// Übergang zwischen zwei Plattformen, von Kante zu Kante.
pub struct Span {
    pub a: Vec3,
    pub b: Vec3,
    pub way: Way,
}

/// Was in diesem Schritt geschah.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    House,
    Lookout,
    Slipped,
    Course,
}

pub struct Forest {
    pub spot: Spot,
    /// Mitte jeder Plattform und Höhe des Stamms darunter
    pub floors: Vec<(Vec3, f32)>,
    pub spans: Vec<Span>,
    ladders: Vec<(Vec3, f32, Vec2)>,
    /// Seilrutsche, oben und unten
    pub zip: (Vec3, Vec3),
    mark: usize,
    time: f32,
    /// Neigung auf dem Drahtseil (-1..1) und ihre Geschwindigkeit
    lean: (f32, f32),
    /// Steht gerade auf dem Drahtseil
    pub roping: bool,
    /// Ziel des Hüpfers über die Balken
    hop: Option<usize>,
    /// Drahtseil und Balken geschafft
    done: (bool, bool),
    seen: (bool, bool),
}

impl Span {
    fn dir(&self) -> Vec2 {
        flat(self.b - self.a).normalize()
    }

    pub fn long(&self) -> f32 {
        flat(self.b - self.a).length()
    }

    /// Lage eines Punkts: entlang und quer.
    fn local(&self, p: Vec3) -> Vec2 {
        let (d, q) = (self.dir(), flat(p - self.a));
        vec2(q.dot(d), q.dot(vec2(-d.y, d.x)))
    }

    fn sag(&self) -> f32 {
        match self.way { Way::Path => 0.12, Way::Wobble => 0.40, Way::Rope => 0.10, Way::Logs => 0.0 }
    }

    fn high(&self, along: f32) -> f32 {
        let k = (along / self.long()).clamp(0.0, 1.0);
        self.a.y + (self.b.y - self.a.y) * k - self.sag() * 4.0 * k * (1.0 - k)
    }

    fn half(&self) -> f32 {
        match self.way { Way::Path => 0.72, Way::Wobble => 0.50, Way::Rope => 0.22, Way::Logs => 0.48 }
    }

    /// Mitten der hängenden Balken entlang des Wegs
    fn logs(&self) -> impl Iterator<Item = (usize, f32)> {
        let n = (self.long() / 1.4).round().max(2.0) as usize;
        let step = self.long() / n as f32;
        (1..n).map(move |k| (k, step * k as f32))
    }

    /// Oberfläche unter `p`, falls dort eine ist.
    fn top(&self, p: Vec3, extra: f32, time: f32) -> Option<f32> {
        let l = self.local(p);
        // Etwas Überstand schließt die Fuge zur Plattform
        if !(-0.15..self.long() + 0.15).contains(&l.x) || l.y.abs() > self.half() + extra {
            return None;
        }
        if self.way == Way::Logs && !self.logs().any(|(k, x)| (l.x - x).abs() < LOG && (l.y - swing(k, time)).abs() < self.half()) {
            return None;
        }
        Some(self.high(l.x))
    }
}

/// Seitlicher Ausschlag eines Balkens.
pub fn swing(k: usize, time: f32) -> f32 {
    SWING * (time * 1.25 + k as f32 * 1.9).sin()
}

fn sides(k: usize) -> [bool; 4] {
    // Öffnungen: links, rechts, vorn; hinten nie
    let left = LINKS.iter().any(|(a, b, _)| (*a == k && NODES[*b].0 < NODES[k].0) || (*b == k && NODES[*a].0 < NODES[k].0));
    let right = LINKS.iter().any(|(a, b, _)| (*a == k && NODES[*b].0 > NODES[k].0) || (*b == k && NODES[*a].0 > NODES[k].0));
    [left, right, CLIMBS.contains(&k) || k == LAST, false]
}

/// Geländerstücke einer Plattform: Mitte und halbe Größe.
fn rails(k: usize) -> Vec<(Vec2, Vec2)> {
    const GAP: f32 = 0.78;
    let half = NODES[k].3;
    let mut out = Vec::new();
    for (i, open) in sides(k).into_iter().enumerate() {
        let parts = if open { vec![(-half, -GAP), (GAP, half)] } else { vec![(-half, half)] };
        for (a, b) in parts {
            let (m, l) = ((a + b) / 2.0, (b - a) / 2.0);
            let e = half - 0.05;
            out.push(match i { 0 => (vec2(-e, m), vec2(0.05, l)), 1 => (vec2(e, m), vec2(0.05, l)), 2 => (vec2(m, -e), vec2(l, 0.05)), _ => (vec2(m, e), vec2(l, 0.05)) });
        }
    }
    out
}

/// Geländerpfosten einer Plattform
fn posts(k: usize) -> Vec<Vec2> {
    rails(k).into_iter().flat_map(|(c, h)| { let along = if h.x > h.y { vec2(h.x, 0.0) } else { vec2(0.0, h.y) } * 0.96; [c - along, c + along] }).collect()
}

/// Halbmesser des Stamms `y` Meter über der Plattform
fn girth(y: f32, deep: f32) -> f32 {
    let k = ((y + deep - 0.6) / (CROWN + deep - 0.6)).clamp(0.0, 1.0);
    TRUNK * (1.15 - 0.53 * k)
}

/// Verlängert die Seile eines Übergangs bis an Stamm oder Geländerpfosten, damit keins in der Luft endet:
/// Anfang, Ende, Dicke, Farbe. Ursprung wie bei `span`; `deep` sind die Stammhöhen beider Plattformen.
fn ties(link: usize, s: &Span, d: Vec3, deep: [f32; 2]) -> Vec<(Vec3, Vec3, f32, Vec3)> {
    let (a, b, way) = LINKS[link];
    let steel = models::STEEL * 0.9;
    let dir = vec3(d.x, 0.0, d.z).normalize();
    let side = vec3(-dir.z, 0.0, dir.x);
    let mut out = Vec::new();
    for (end, k, sign) in [(Vec3::ZERO, a, -1.0), (d, b, 1.0)] {
        // Mitte der Plattform: hinter der Kante, an der der Übergang ansetzt
        let mid = end + vec3(sign * d.x.signum() * NODES[k].3, 0.0, 0.0);
        let trunk = |y: f32, off: f32| mid + vec3(0.0, y, off * girth(y, deep[(sign > 0.0) as usize]) * 0.8);
        match way {
            Way::Path | Way::Wobble => for q in [-1.0, 1.0] {
                let e = end + side * q * s.half();
                let p = posts(k).into_iter().map(|p| mid + vec3(p.x, 0.0, p.y)).min_by(|p, r| p.distance(e).total_cmp(&r.distance(e))).unwrap();
                out.push((e + Vec3::Y * RAIL, p + Vec3::Y * RAIL, 0.028, CORD));
                out.push((e - Vec3::Y * 0.10, p - Vec3::Y * 0.08, 0.035, if way == Way::Path { PLANK * 0.7 } else { CORD }));
            },
            Way::Rope => {
                out.push((end - Vec3::Y * 0.03, trunk(-0.26, 0.0), 0.035, steel));
                out.push((end + Vec3::Y * HANG, trunk(HANG + 0.06, 0.0), 0.022, steel));
            }
            Way::Logs => for q in [-1.0, 1.0] {
                let e = end + side * q * 0.40 + Vec3::Y * HANG;
                out.push((e, trunk(HANG + 0.06, (e.z - mid.z).signum()), 0.022, steel));
            },
        }
    }
    out
}

fn segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0))
}

/// Abstand eines Punkts zur ganzen Anlage.
pub fn distance(s: &Spot, p: Vec2) -> f32 {
    let at = |k: usize| s.place(NODES[k].0, NODES[k].1);
    segment(p, at(LAST), at(LOOKOUT)).min(segment(p, at(LAST), s.place(LANDING.0, LANDING.1)))
}

/// Hier wächst kein Baum (`low`: nicht einmal Gras).
pub fn cleared(s: &Spot, p: Vec2, low: bool) -> bool {
    if distance(s, p) > 9.0 {
        return false;
    }
    let at = |k: usize| s.place(NODES[k].0, NODES[k].1);
    if low {
        return NODES.iter().enumerate().any(|(k, _)| at(k).distance(p) < 0.9);
    }
    LINKS.iter().any(|(a, b, _)| segment(p, at(*a), at(*b)) < 2.9)
        || NODES.iter().enumerate().any(|(k, n)| at(k).distance(p) < n.3 + 2.6)
        || segment(p, at(LAST), s.place(LANDING.0, LANDING.1)) < 2.4
        || MARKS.iter().any(|m| s.place(m.0, m.1).distance(p) < 1.6)
}

/// Taugt die Stelle? `at` liefert Bodenhöhe und Kante einer Schlucht.
pub fn fits(s: &Spot, at: &dyn Fn(Vec2) -> (f32, f32)) -> bool {
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    let feet = NODES.iter().map(|n| (n.0, n.1)).chain(CLIMBS.map(|k| (NODES[k].0, NODES[k].1 - NODES[k].3 - 0.6))).chain([LANDING, (LANDING.0, LANDING.1 - 2.5)]);
    for (x, z) in feet {
        let (h, rim) = at(s.place(x, z));
        (low, high) = (low.min(h), high.max(h));
        if h < 1.0 || rim - h > 0.1 || high - low > 5.0 {
            return false;
        }
    }
    // Kein Hügel ragt in Stege oder Seile
    let mid = |a: (f32, f32), b: (f32, f32), k: f32| at(s.place(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)).0;
    let n = |k: usize| (NODES[k].0, NODES[k].1);
    LINKS.iter().all(|(a, b, _)| [0.35, 0.65].iter().all(|k| mid(n(*a), n(*b), *k) < high + 1.5))
        && [0.2, 0.4, 0.6, 0.8, 0.9].iter().all(|k| mid(n(LAST), LANDING, *k) < high + 3.6 * (1.0 - k))
}

impl Forest {
    pub fn new(w: &World, spot: Spot) -> Self {
        let ground = |x: f32, z: f32| { let q = spot.place(x, z); w.height(q.x, q.y) };
        let base = NODES.iter().map(|n| ground(n.0, n.1)).fold(f32::MIN, f32::max);
        let put = |x: f32, y: f32, z: f32| { let q = spot.place(x, z); vec3(q.x, y, q.y) };
        let floors = NODES.iter().map(|n| (put(n.0, base + n.2, n.1), base + n.2 - ground(n.0, n.1))).collect();
        let spans = LINKS.iter().map(|(a, b, way)| {
            let (p, q) = (NODES[*a], NODES[*b]);
            let s = (q.0 - p.0).signum();
            Span { a: put(p.0 + s * p.3, base + p.2, p.1), b: put(q.0 - s * q.3, base + q.2, q.1), way: *way }
        }).collect();
        let ladders = CLIMBS.iter().map(|k| {
            let n = NODES[*k];
            let z = n.1 - n.3 - 0.28;
            (put(n.0, ground(n.0, z), z), base + n.2, spot.dir)
        }).collect();
        let l = NODES[LAST];
        let zip = (put(l.0, base + l.2 + 2.45, l.1 - l.3 + 0.1), put(LANDING.0, ground(LANDING.0, LANDING.1) + 2.15, LANDING.1));
        Forest { spot, floors, spans, ladders, zip, mark: 0, time: 0.0, lean: (0.0, 0.0), roping: false, hop: None, done: (false, false), seen: (false, false) }
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_y(yaw_of(self.spot.dir))
    }

    /// Alle festen Teile mit Lage und Reichweite.
    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let back = self.turn().inverse();
        let put = |p: Vec3| Mat4::from_rotation_translation(self.turn(), p);
        let mut out: Vec<_> = self.floors.iter().enumerate().map(|(k, (p, deep))| (platform(k, *deep), put(*p), deep + 9.0)).collect();
        out.extend(self.spans.iter().enumerate().map(|(i, s)| {
            let d = back * (s.b - s.a);
            let mut m = span(s, d);
            for (a, b, r, c) in ties(i, s, d, [self.floors[LINKS[i].0].1, self.floors[LINKS[i].1].1]) {
                m.rod(a, b, r, r, 5, c, 0.1);
            }
            (m, put(s.a), s.long() + 6.0)
        }));
        let d = back * (self.zip.1 - self.zip.0);
        out.push((models::zipline(d, 2.45, 2.15), put(self.zip.0), d.length() + 3.0));
        out
    }

    pub fn solids(&self) -> Vec<Solid> {
        let s = &self.spot;
        let mut out = Vec::new();
        for (k, (n, (p, deep))) in NODES.iter().zip(&self.floors).enumerate() {
            let y = p.y;
            let put = |x: f32, z: f32, half: Vec2, low: f32, top: f32, roof: bool| s.solid(n.0 + x, n.1 + z, half, low, top, roof);
            out.push(put(0.0, 0.0, Vec2::splat(TRUNK), y - deep - 1.0, y + 4.5, false));
            out.push(put(0.0, 0.0, Vec2::splat(n.3), y - 0.22, y, true));
            out.extend(rails(k).into_iter().map(|(m, h)| put(m.x, m.y, h, y - 0.1, y + RAIL, true)));
            if k == 0 {
                let (w, a, b, high) = HUT;
                let mid = (a + b) / 2.0;
                out.push(put(0.0, b, vec2(w, 0.06), y - 0.1, y + high, true));
                out.extend([-w, w].map(|x| put(x, mid, vec2(0.06, (b - a) / 2.0), y - 0.1, y + high, true)));
                out.push(put(0.0, mid, vec2(w + 0.2, (b - a) / 2.0 + 0.2), y + high, y + high + 0.25, true));
            }
        }
        let l = self.spot.solid(LANDING.0, LANDING.1 - 0.9, vec2(0.12, 0.12), self.zip.1.y - 4.0, self.zip.1.y + 0.4, false);
        out.push(l);
        out
    }

    /// Steg, Seil oder Balken unter `p`.
    pub fn top(&self, p: Vec3, extra: f32) -> Option<f32> {
        self.spans.iter().filter_map(|s| s.top(p, extra, self.time)).next()
    }

    pub fn ladder(&self, p: Vec3, dir: Vec2) -> Option<(Vec3, f32, Vec2)> {
        self.ladders.iter().copied().find(|(q, _, d)| flat(*q).distance(flat(p)) < 0.75 && (p.y - q.y).abs() < 0.8 && dir.dot(*d) > 0.35)
    }

    /// Fuß der Leitern zu Baumhaus, Wipfelpfad und Hochseilgarten.
    pub fn feet(&self) -> [Vec3; 3] {
        [0, 1, 2].map(|k| self.ladders[k].0)
    }

    /// Plattform unter den Füßen
    pub fn floor(&self, p: Vec3) -> Option<usize> {
        self.floors.iter().zip(NODES).position(|((q, _), n)| {
            let l = self.spot.local(flat(p)) - vec2(n.0, n.1);
            l.abs().max_element() < n.3 + 0.1 && (p.y - q.y).abs() < 0.5
        })
    }

    /// Irgendwo oben in der Anlage?
    pub fn aloft(&self, p: Vec3) -> bool {
        self.floor(p).is_some() || self.top(p, 0.1).is_some_and(|y| (p.y - y).abs() < 0.5)
    }

    /// Lässt sich hier eine Wasserbombe über das Geländer werfen? Liefert die Abwurfstelle.
    pub fn sill(&self, p: Vec3, face: Vec2) -> Option<Vec3> {
        if self.floor(p) != Some(0) {
            return None;
        }
        let out = |l: f32| { let q = self.spot.local(flat(p) + face * l); q.abs().max_element() > NODES[0].3 + 0.22 };
        let l = (0..=16).map(|k| k as f32 * 0.1).find(|l| out(*l))?;
        Some(p + vec3(face.x * l, 1.25, face.y * l))
    }

    /// Hier beginnt die Seilrutsche.
    pub fn launch(&self, p: Vec3) -> bool {
        self.floor(p) == Some(LAST)
    }

    pub fn ride(&self) -> Line {
        let down = Vec3::Y * 2.05;
        Line { from: self.zip.0 - down, to: self.zip.1 - down, at: 0.0, speed: 2.0, zip: true }
    }

    pub fn target(&self, w: &World) -> Vec3 {
        let m = MARKS[self.mark];
        let q = self.spot.place(m.0, m.1);
        vec3(q.x, w.height(q.x, q.y), q.y)
    }

    /// Wasser klatscht auf: Punkte für die Zielscheibe, die dann woanders liegt.
    pub fn splash(&mut self, w: &World, at: Vec3) -> u32 {
        let d = flat(at).distance(flat(self.target(w)));
        let n = if d < 0.45 { 10 } else if d < 1.0 { 5 } else { 0 };
        if n > 0 {
            self.mark = (self.mark + 1) % MARKS.len();
        }
        n
    }

    /// Hängende Balken: Aufhängepunkt und Neigung.
    pub fn beams(&self) -> Vec<Mat4> {
        let mut out = Vec::new();
        for s in self.spans.iter().filter(|s| s.way == Way::Logs) {
            let d = s.dir();
            for (k, x) in s.logs() {
                let at = flat(s.a) + d * x;
                let tilt = Quat::from_rotation_x((swing(k, self.time) / HANG).asin());
                let turn = Quat::from_mat3(&macroquad::math::Mat3::from_cols(vec3(d.x, 0.0, d.y), Vec3::Y, vec3(-d.y, 0.0, d.x)));
                out.push(Mat4::from_rotation_translation(turn * tilt.inverse(), vec3(at.x, s.high(x) + HANG, at.y)));
            }
        }
        out
    }

    /// Balance auf dem Drahtseil, solange die Figur darauf steht.
    pub fn balance(&self) -> Option<f32> {
        self.roping.then_some(self.lean.0)
    }

    /// Verdeckt das Dach oder eine Wand der Hütte die Sicht der Kamera?
    pub fn blocks(&self, focus: Vec3, q: Vec3) -> bool {
        let y = self.floors[0].0.y;
        let (w, a, b, high) = HUT;
        let room = |p: Vec3, e: f32| { let l = self.spot.local(flat(p)); l.x.abs() < w + e && (a - e..b + e).contains(&l.y) };
        if !(room(focus, 0.0) && (y..y + high).contains(&focus.y)) {
            // Von draußen nicht durch die Hütte hindurch
            return room(q, 0.4) && (y - 0.2..y + high + 1.0).contains(&q.y);
        }
        !(room(q, -0.12) && q.y < y + high - 0.1) && self.spot.local(flat(q)).y > a - 0.1
    }

    /// Auf den hängenden Balken: An der Kante hüpft die Figur von selbst weiter und landet sicher auf dem nächsten.
    fn hop(&mut self, p: &mut Player, input: &mut Input, dt: f32) {
        let Some(s) = self.spans.iter().find(|s| s.way == Way::Logs) else { return };
        let (d, l, long) = (s.dir(), s.local(p.pos), s.long());
        let side = vec2(-d.y, d.x);
        let n = s.logs().count() + 1;
        // Halt 0 ist die Plattform davor, dann kommen die Balken, `n` ist die Plattform dahinter
        let stop = |k: usize| if k == 0 { -0.2 } else if k == n { long + 0.2 } else { long / n as f32 * k as f32 };
        let above = p.pos.y - s.high(l.x);
        if p.state == State::Air && self.hop.is_none() && p.vel.y < 0.0 && (0.0..long).contains(&l.x) && l.y.abs() < 0.9 && (0.0..3.0).contains(&above) {
            // Auch wer selbst gesprungen ist, findet beim Herunterkommen den nächsten Balken
            self.hop = (0..=n).min_by(|a, b| (stop(*a) - l.x).abs().total_cmp(&(stop(*b) - l.x).abs()));
        }
        if p.state == State::Air && let Some(k) = self.hop {
            let at = stop(k);
            let drop = (p.pos.y - s.high(at)).max(0.0);
            let left = ((p.vel.y + (p.vel.y * p.vel.y + 2.0 * G * drop).sqrt()) / G).max(dt);
            let across = if (1..n).contains(&k) { swing(k, self.time + left) } else { l.y.clamp(-0.5, 0.5) };
            let go = (d * (at - l.x) + side * (across - l.y)) / left;
            let go = go.clamp_length_max(4.5);
            (p.vel.x, p.vel.z) = (go.x, go.y);
            // Wie mit gehaltener Taste, sonst fiele der Hüpfer zu kurz aus
            (input.dir, input.jump, input.jump_held, input.run) = (go / 4.5, false, true, false);
            return;
        }
        self.hop = None;
        if p.state != State::Ground || l.y.abs() > 0.95 || above.abs() > 0.3 {
            return;
        }
        let Some(now) = (if (-0.8..=0.15).contains(&l.x) { Some(0) } else if (long - 0.15..long + 0.8).contains(&l.x) { Some(n) } else { (1..n).find(|k| (l.x - stop(*k)).abs() < LOG + 0.1) }) else { return };
        let on_log = (1..n).contains(&now);
        let along = input.dir.dot(d);
        let way = if along > 0.3 { 1 } else if along < -0.3 { -1 } else { 0 };
        let edge = if now == 0 { 0.0 } else if now == n { long } else { stop(now) + LOG * way as f32 };
        let near = way != 0 && (edge - l.x) * (way as f32) < 0.14;
        let next = now as i32 + way;
        let press = input.jump && (on_log || near);
        if on_log {
            input.run = false;
        }
        if (0..=n as i32).contains(&next) && ((way != 0 && near) || press) {
            self.hop = Some(next as usize);
            p.enter(State::Air);
            p.vel.y = HOP;
            p.face = if way == 0 { p.face } else { d * way as f32 };
            (input.jump, input.jump_held, input.run) = (false, true, false);
        }
    }

    /// Vor der Bewegung der Figur: Gleichgewicht, mitschwingen, Geländer.
    pub fn guide(&mut self, p: &mut Player, input: &mut Input, dt: f32) {
        let before = self.time;
        self.time += dt;
        self.roping = false;
        let time = self.time;
        self.hop(p, input, dt);
        if p.state != State::Ground {
            return;
        }
        let Some(s) = self.spans.iter().find(|s| s.top(p.pos, 0.1, before).is_some_and(|y| (p.pos.y - y).abs() < 0.3)) else { return };
        let (d, l) = (s.dir(), s.local(p.pos));
        let side = vec2(-d.y, d.x);
        let inside = (0.1..s.long() - 0.1).contains(&l.x);
        match s.way {
            Way::Rope if inside => {
                self.roping = true;
                (input.jump, input.run) = (false, false);
                let steer = input.dir.dot(side);
                let (x, v) = self.lean;
                let gust = 0.75 * (time * 1.7).sin() + 0.55 * (time * 2.9 + 1.0).sin();
                let v = v + (1.5 * x + gust * (0.6 + 0.12 * p.speed()) + 5.5 * steer - 1.3 * v) * dt;
                self.lean = (x + v * dt, v);
                input.dir = d * input.dir.dot(d) * 0.45;
                let pull = side * -l.y * (8.0 * dt).min(1.0);
                (p.pos.x, p.pos.z) = (p.pos.x + pull.x, p.pos.z + pull.y);
            }
            Way::Logs => {
                if let Some((k, _)) = s.logs().find(|(_, x)| (l.x - x).abs() < LOG + 0.1) {
                    // Der Balken nimmt die Figur mit, seine beiden Seile halten sie
                    let off = l.y - swing(k, before);
                    let move_ = side * (swing(k, time) - swing(k, before) + off.clamp(-0.28, 0.28) - off);
                    (p.pos.x, p.pos.z) = (p.pos.x + move_.x, p.pos.z + move_.y);
                }
            }
            Way::Path | Way::Wobble if inside => {
                // Netz und Handseile halten
                let most = s.half() - 0.22;
                let pull = side * (l.y.clamp(-most, most) - l.y);
                (p.pos.x, p.pos.z) = (p.pos.x + pull.x, p.pos.z + pull.y);
            }
            _ => {}
        }
        if !self.roping {
            self.lean = (0.0, 0.0);
        }
    }

    /// Nach der Bewegung: Stürze auffangen, Erreichtes melden.
    pub fn watch(&mut self, p: &mut Player) -> Option<Event> {
        if self.roping {
            let s = self.spans.iter().find(|s| s.way == Way::Rope)?;
            let d = s.dir();
            let side = vec2(-d.y, d.x);
            p.lean = side * self.lean.0 * 22.0;
            if self.lean.0.abs() > 1.0 {
                let out = side * self.lean.0.signum() * 1.8;
                self.lean = (0.0, 0.0);
                p.enter(State::Air);
                p.vel = vec3(out.x, 0.5, out.y);
                p.pos += vec3(out.x, 0.0, out.y) * 0.2;
            }
        }
        if p.state == State::Air && p.vel.y < 0.0 {
            // Im Hochseilgarten hängt jeder am Sicherungsseil
            let caught = self.spans.iter().find(|s| {
                let l = s.local(p.pos);
                let under = s.high(l.x) - p.pos.y;
                s.way != Way::Path && (-0.2..s.long() + 0.2).contains(&l.x) && l.y.abs() < 1.9 && (0.75..2.5).contains(&under)
            });
            if let Some(s) = caught {
                let d = s.dir();
                let to = s.a - vec3(d.x, 0.0, d.y) * 0.55;
                p.enter(State::Zip);
                p.line = Some(Line { from: p.pos, to, at: 0.0, speed: 0.0, zip: false });
                return Some(Event::Slipped);
            }
        }
        if p.state != State::Ground {
            return None;
        }
        match self.floor(p.pos)? {
            0 if !std::mem::replace(&mut self.seen.0, true) => return Some(Event::House),
            LOOKOUT if !std::mem::replace(&mut self.seen.1, true) => return Some(Event::Lookout),
            COURSE => self.done = (false, false),
            5 => self.done.0 = true,
            LAST => self.done.1 = self.done.0,
            _ => {}
        }
        None
    }

    /// Unten angekommen: War es der ganze Parcours?
    pub fn landed(&mut self) -> bool {
        std::mem::take(&mut self.done) == (true, true)
    }
}

/// Waagerechtes Tempo einer Wasserbombe nach `t` Sekunden Ausholen.
pub fn reach(t: f32) -> f32 {
    BOMB.0 + (BOMB.1 - BOMB.0) * (t / BOMB.2).min(1.0)
}

/// Wo eine Wasserbombe aufschlägt.
pub fn falls(w: &World, mut p: Vec3, face: Vec2, t: f32) -> Vec3 {
    let mut v = vec3(face.x, 0.0, face.y) * reach(t);
    for _ in 0..300 {
        v.y -= G / 60.0;
        p += v / 60.0;
        let h = w.height(p.x, p.z);
        if p.y < h {
            p.y = h;
            break;
        }
    }
    p
}

impl Things {
    pub fn drop_bomb(&mut self, pos: Vec3, face: Vec2, t: f32) {
        self.pellets.push(Pellet { pos, vel: vec3(face.x, 0.0, face.y) * reach(t), color: 2, life: 8.0, fill: Fill::Water, size: 1.0 });
    }
}

const PLANK: Vec3 = vec3(0.62, 0.43, 0.26);
const BARK: Vec3 = vec3(0.42, 0.29, 0.20);
const CORD: Vec3 = vec3(0.86, 0.76, 0.54);
const LEAVES: [Vec3; 3] = [vec3(0.24, 0.50, 0.20), vec3(0.30, 0.58, 0.23), vec3(0.20, 0.43, 0.20)];

/// Ein Baum mit Plattform; Ursprung in der Mitte des Bodens.
fn platform(k: usize, deep: f32) -> Model {
    let half = NODES[k].3;
    let mut m = Model::default();
    let up = CROWN;
    // Stamm mit Wurzelanlauf
    m.rod(vec3(0.0, -deep - 0.8, 0.0), vec3(0.0, -deep + 0.7, 0.0), TRUNK * 1.75, TRUNK * 1.15, 12, BARK, 0.8);
    m.rod(vec3(0.0, -deep + 0.6, 0.0), vec3(0.0, up, 0.0), TRUNK * 1.15, TRUNK * 0.62, 12, BARK, 0.8);
    for i in 0..5 {
        let a = Vec2::from_angle(i as f32 * 1.257 + k as f32);
        m.rod(vec3(a.x * 0.2, -deep + 0.35, a.y * 0.2), vec3(a.x * 0.95, -deep - 0.25, a.y * 0.95), 0.20, 0.08, 7, BARK * 0.95, 0.8);
        // Äste tragen die Krone
        m.rod(vec3(0.0, up - 1.3 + 0.1 * i as f32, 0.0), vec3(a.x * 1.7, up + 0.2, a.y * 1.7), 0.13, 0.06, 6, BARK, 0.7);
    }
    for i in 0..8 {
        let a = Vec2::from_angle(i as f32 * 0.785 + k as f32 * 0.7) * if i % 2 == 0 { 1.75 } else { 1.35 };
        let r = 1.25 + 0.12 * ((i * 5 + k) % 4) as f32;
        m.blob(vec3(a.x, up + 0.45 + 0.35 * (i % 3) as f32, a.y), vec3(r, r * 0.82, r), 0.12, 2, false, LEAVES[(i + k) % 3], 1.0, (i * 7 + k) as i32);
    }
    m.blob(vec3(0.0, up + 1.9, 0.0), vec3(1.75, 1.35, 1.75), 0.10, 2, false, LEAVES[1] * 1.08, 1.0, 40 + k as i32);
    // Bohlen, Rahmen und Streben
    let n = (half * 2.0 / 0.34).round() as i32;
    let w = half / n as f32;
    for i in 0..n {
        let z = -half + w * (2 * i + 1) as f32;
        let shade = 0.92 + 0.05 * ((i * 7 + k as i32) % 4) as f32;
        m.cuboid(vec3(0.0, -0.05, z), vec3(half, 0.05, w * 0.93), PLANK * shade);
    }
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * half * 0.72, -0.17, 0.0), vec3(0.08, 0.07, half), PLANK * 0.75);
        for t in [-1.0, 1.0] {
            m.rod(vec3(s * TRUNK * 0.8, -1.5, t * TRUNK * 0.8), vec3(s * half * 0.8, -0.18, t * half * 0.8), 0.07, 0.07, 6, PLANK * 0.8, 0.4);
        }
    }
    if k >= COURSE {
        // Schelle, an der die Stahlseile hängen
        let r = girth(HANG, deep) + 0.03;
        m.rod(vec3(0.0, HANG - 0.02, 0.0), vec3(0.0, HANG + 0.14, 0.0), r, r, 12, models::STEEL * 0.7, 0.0);
    }
    for (c, h) in rails(k) {
        let along = if h.x > h.y { Vec3::X * h.x } else { Vec3::Z * h.y };
        let c = vec3(c.x, 0.0, c.y);
        for s in [-1.0, 1.0] {
            m.rod(c + along * s * 0.96 - Vec3::Y * 0.1, c + along * s * 0.96 + Vec3::Y * (RAIL + 0.04), 0.05, 0.045, 7, BARK * 1.3, 0.4);
        }
        for (y, r) in [(RAIL, 0.045), (0.52, 0.032)] {
            m.rod(c - along + Vec3::Y * y, c + along + Vec3::Y * y, r, r, 7, PLANK * 1.1, 0.4);
        }
    }
    if CLIMBS.contains(&k) {
        let foot = -deep - 0.4;
        let z = -half - 0.10;
        for s in [-0.27, 0.27] {
            m.rod(vec3(s, foot, z), vec3(s, 0.95, z), 0.045, 0.045, 7, PLANK * 1.15, 0.3);
        }
        let steps = ((deep + 0.8) / 0.34) as i32;
        for i in 0..steps {
            m.rod(vec3(-0.27, -0.1 - 0.34 * i as f32, z), vec3(0.27, -0.1 - 0.34 * i as f32, z), 0.030, 0.030, 6, PLANK * 1.25, 0.2);
        }
    }
    match k {
        0 => hut(&mut m),
        LOOKOUT => {
            // Fernrohr und Wimpel auf dem Ausguck
            let at = vec3(1.2, 0.0, 1.2);
            m.rod(at, at + Vec3::Y * 1.15, 0.05, 0.04, 7, models::STEEL * 0.8, 0.1);
            m.rod(at + vec3(-0.16, 1.16, -0.16), at + vec3(0.24, 1.30, 0.24), 0.055, 0.085, 10, vec3(0.86, 0.66, 0.24), 0.0);
            m.rod(vec3(-1.7, 0.0, 1.7), vec3(-1.7, 3.0, 1.7), 0.035, 0.030, 6, PLANK, 0.2);
            m.block(vec3(-1.35, 2.72, 1.7), Vec3::X * 0.35, Vec3::Y * 0.2, Vec3::Z * 0.012, vec3(0.90, 0.28, 0.24));
        }
        _ => {}
    }
    m
}

/// Hütte mit offener Vorderseite, Fenstern und einem Eimer voller Wasserbomben.
fn hut(m: &mut Model) {
    let (w, a, b, high) = HUT;
    let board = vec3(0.70, 0.46, 0.27);
    let red = vec3(0.80, 0.30, 0.22);
    for i in 0..9 {
        let y = high * (i as f32 + 0.5) / 9.0;
        let c = board * (0.90 + 0.06 * (i % 3) as f32);
        let t = high / 18.0 * 1.02;
        // Fenster in Augenhöhe
        let window = (4..7).contains(&i);
        let row = |m: &mut Model, back: bool, s: f32| {
            let (mid, long) = if back { (vec3(0.0, y, b), w) } else { (vec3(s * w, y, (a + b) / 2.0), (b - a) / 2.0) };
            let dir = if back { Vec3::X } else { Vec3::Z };
            let thick = if back { Vec3::Z } else { Vec3::X } * 0.05;
            let hole = if back { 0.55 } else { 0.34 };
            if window {
                for q in [-1.0, 1.0] {
                    let l = (long - hole) / 2.0;
                    m.block(mid + dir * q * (hole + l), dir * l, Vec3::Y * t, thick, c);
                }
            } else {
                m.block(mid, dir * long, Vec3::Y * t, thick, c);
            }
        };
        row(m, true, 0.0);
        row(m, false, -1.0);
        row(m, false, 1.0);
    }
    for x in [-w, w] {
        for z in [a, b] {
            m.rod(vec3(x, 0.0, z), vec3(x, high + 0.1, z), 0.075, 0.07, 8, BARK * 1.2, 0.4);
        }
    }
    // Satteldach aus Schindeln
    let ridge = 0.85;
    for s in [-1.0, 1.0] {
        let slope = vec3(s * (w + 0.35), -ridge, 0.0);
        for i in 0..6 {
            let mid = vec3(0.0, high + ridge + 0.08, (a + b) / 2.0) + slope * ((i as f32 + 0.5) / 6.0);
            let n = vec3(ridge, w + 0.35, 0.0).normalize() * vec3(s, 1.0, 1.0);
            m.block(mid + n * 0.03, slope / 12.0 * 1.12, n * 0.05, Vec3::Z * ((b - a) / 2.0 + 0.32), red * (0.88 + 0.08 * (i % 3) as f32));
        }
    }
    for z in [a, b] {
        // Giebel
        for i in 0..4 {
            let k = (i as f32 + 0.5) / 4.0;
            m.cuboid(vec3(0.0, high + ridge * k, z), vec3(w * (1.0 - k), ridge / 8.0, 0.04), board * 0.95);
        }
    }
    // Eimer mit Wasserbomben neben dem Eingang
    let at = vec3(1.35, 0.0, 0.25);
    m.rod(at, at + Vec3::Y * 0.36, 0.20, 0.26, 12, vec3(0.32, 0.56, 0.80), 0.1);
    for i in 0..6 {
        let d = Vec2::from_angle(i as f32 * 1.05) * if i == 0 { 0.0 } else { 0.14 };
        let c = [vec3(0.26, 0.56, 0.94), vec3(0.94, 0.34, 0.42), vec3(0.98, 0.80, 0.28)][i % 3];
        m.blob(at + vec3(d.x, 0.40 + 0.06 * (i == 0) as i32 as f32, d.y), vec3(0.10, 0.115, 0.10), 0.0, 2, false, c, 0.0, i as i32);
    }
    // Schild mit Tropfen über dem Eingang, Laterne daneben
    m.cuboid(vec3(0.0, high - 0.12, a - 0.06), vec3(0.50, 0.15, 0.03), PLANK * 1.35);
    m.blob(vec3(0.0, high - 0.14, a - 0.10), vec3(0.06, 0.08, 0.02), 0.0, 1, false, vec3(0.26, 0.56, 0.94), 0.0, 3);
    m.rod(vec3(-1.45, high - 0.30, a - 0.12), vec3(-1.45, high - 0.08, a - 0.12), 0.07, 0.07, 8, vec3(1.0, 0.84, 0.40), 0.0);
    m.rod(vec3(-1.45, high - 0.08, a - 0.12), vec3(-1.45, high + 0.04, a - 0.12), 0.10, 0.02, 8, models::STEEL * 0.6, 0.0);
}

/// Übergang; Ursprung an der ersten Kante, `d` führt zur zweiten.
fn span(s: &Span, d: Vec3) -> Model {
    let mut m = Model::default();
    let long = s.long();
    let dir = vec3(d.x, 0.0, d.z).normalize();
    let side = vec3(-dir.z, 0.0, dir.x);
    let at = |x: f32| dir * x + Vec3::Y * (s.high(x) - s.a.y);
    let half = s.half();
    let cable = |m: &mut Model, off: Vec3, r: f32, c: Vec3| {
        for i in 0..10 {
            m.rod(at(long * i as f32 / 10.0) + off, at(long * (i + 1) as f32 / 10.0) + off, r, r, 5, c, 0.1);
        }
    };
    let steel = models::STEEL * 0.9;
    match s.way {
        Way::Path | Way::Wobble => {
            let path = s.way == Way::Path;
            let step = if path { 0.30 } else { 0.46 };
            let n = (long / step).round() as i32;
            for i in 0..n {
                let x = (i as f32 + 0.5) * long / n as f32;
                let k = (at(x + 0.05) - at(x - 0.05)).normalize();
                let skew = if path { 0.0 } else { 0.05 * ((i * 7 % 5) as f32 - 2.0) };
                m.block(at(x) - Vec3::Y * 0.045, side * half + k * skew, k.cross(side) * -0.04, k * if path { 0.138 } else { 0.15 }, PLANK * (0.90 + 0.06 * (i * 5 % 4) as f32));
            }
            for q in [-1.0, 1.0] {
                cable(&mut m, side * q * half - Vec3::Y * 0.10, 0.035, if path { PLANK * 0.7 } else { CORD });
                cable(&mut m, side * q * half + Vec3::Y * RAIL, 0.028, CORD);
                // Geflochtenes Netz
                let n = (long / 0.7).round() as i32;
                for i in 0..n {
                    let (a, b) = (long * i as f32 / n as f32, long * (i + 1) as f32 / n as f32);
                    let e = side * q * half;
                    m.rod(at(a) + e, at(b) + e + Vec3::Y * RAIL, 0.011, 0.011, 4, CORD * 0.92, 0.0);
                    m.rod(at(a) + e + Vec3::Y * RAIL, at(b) + e, 0.011, 0.011, 4, CORD * 0.92, 0.0);
                }
            }
        }
        Way::Rope => {
            cable(&mut m, -Vec3::Y * 0.03, 0.035, steel);
            cable(&mut m, Vec3::Y * HANG, 0.022, steel);
        }
        Way::Logs => {
            for q in [-1.0, 1.0] {
                cable(&mut m, side * q * 0.40 + Vec3::Y * HANG, 0.022, steel);
            }
        }
    }
    m
}

/// Balken an zwei Seilen; Ursprung an der Aufhängung, x entlang des Wegs.
pub fn beam() -> Model {
    let mut m = Model::default();
    m.rod(vec3(0.0, -HANG - 0.14, -0.62), vec3(0.0, -HANG - 0.14, 0.62), 0.14, 0.14, 10, BARK * 1.25, 0.5);
    m.cuboid(vec3(0.0, -HANG - 0.05, 0.0), vec3(LOG, 0.045, 0.52), PLANK);
    for z in [-0.40, 0.40] {
        m.rod(vec3(0.0, -HANG - 0.14, z), vec3(0.0, 0.0, z), 0.018, 0.018, 5, CORD, 0.1);
    }
    m
}

/// Laufrolle mit Griff, Ursprung an den Händen.
pub fn grip() -> Model {
    let mut m = Model::default();
    m.rod(vec3(-0.20, 0.0, 0.0), vec3(0.20, 0.0, 0.0), 0.022, 0.022, 7, vec3(0.90, 0.30, 0.22), 0.0);
    m.rod(Vec3::ZERO, vec3(0.0, 0.12, 0.0), 0.016, 0.016, 5, models::STEEL, 0.0);
    m.rod(vec3(-0.03, 0.13, 0.0), vec3(0.03, 0.13, 0.0), 0.05, 0.05, 10, models::STEEL * 1.2, 0.0);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DT, Game};
    use crate::sports::Offer;

    fn stand(g: &mut Game, at: Vec3, face: Vec2) {
        g.player.pos = at;
        g.player.vel = Vec3::ZERO;
        g.player.face = face;
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        (0..5).for_each(|_| g.step_world(&Input::default()));
    }

    fn walk(g: &mut Game, dir: Vec2, steps: i32, mut done: impl FnMut(&Game) -> bool) -> bool {
        (0..steps).any(|_| { g.step_world(&Input { dir, ..Default::default() }); done(g) })
    }

    /// Jede Welt hat einen Kletterwald in Reichweite, frei von Bäumen; alle Leitern führen hinauf, der Pfad bis zum Ausguck.
    /// Jedes Seil reicht bis an einen Stamm oder einen Pfosten.
    #[test]
    fn every_rope_ends_at_a_mast() {
        for seed in 0..12 {
            let w = World::new(seed);
            let f = Forest::new(&w, w.places().forest);
            let back = f.turn().inverse();
            for (i, s) in f.spans.iter().enumerate() {
                let d = back * (s.b - s.a);
                let (a, b, way) = LINKS[i];
                let t = ties(i, s, d, [f.floors[a].1, f.floors[b].1]);
                assert_eq!(t.len(), match way { Way::Path | Way::Wobble => 8, _ => 4 });
                for (from, to, ..) in t {
                    // Im Modell eingezeichnete Plattformen, auf die Welt zurückgerechnet
                    let q = s.a + f.turn() * to;
                    let near = [a, b].into_iter().any(|k| {
                        let (mid, deep) = f.floors[k];
                        let l = back * (q - mid);
                        flat(l).length() <= girth(l.y, deep) || posts(k).iter().any(|p| p.distance(flat(l)) < 0.06 && (-0.11..RAIL + 0.05).contains(&l.y))
                    });
                    assert!(near, "Welt {seed}, Übergang {i}: Seil endet bei {q} in der Luft");
                    assert!(from.distance(to) < 2.8, "Welt {seed}, Übergang {i}: {from} {to}");
                }
            }
        }
    }

    /// Hinauf zum Hochseilgarten dauert es nicht lange, auch wenn man schräg drückt.
    #[test]
    fn the_ropes_are_reached_quickly() {
        for seed in 0..10 {
            for (k, n) in CLIMBS.into_iter().enumerate() {
                for tilt in [0.0, 0.6] {
                    let mut g = Game::new(seed);
                    let f = g.things.forest.as_ref().unwrap();
                    let (d, foot, high) = (f.spot.dir, f.feet()[k], f.ladders[k].1 - f.ladders[k].0.y);
                    stand(&mut g, foot, d);
                    let mut steps = 0;
                    assert!(walk(&mut g, Vec2::from_angle(tilt).rotate(d), 120 * 12, |g| { steps += 1; g.player.state == State::Ground && g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(n) }));
                    let t = steps as f32 * DT;
                    println!("Welt {seed}, Leiter {k}: {high:.1} m in {t:.1} s");
                    assert!(t < 1.4 + high / 7.0, "Welt {seed}, Leiter {k}: {high} m in {t} s");
                }
            }
        }
    }

    /// Über die hängenden Balken kommt jeder, der einfach geradeaus läuft: hin und zurück, auch schräg, im Laufschritt oder mit Springen.
    #[test]
    fn walking_crosses_the_swinging_logs() {
        for seed in 0..8 {
            for (k, (tilt, run, jump)) in [(0.0, false, false), (0.0, true, false), (0.35, false, false), (-0.35, true, false), (0.0, false, true)].into_iter().enumerate() {
                let mut g = Game::new(seed);
                let s = &g.things.forest.as_ref().unwrap().spans[5];
                let (a, b) = (s.a, s.b);
                let d = flat(b - a).normalize();
                for (from, d, goal) in [(a, d, LAST), (b, -d, 5)] {
                    stand(&mut g, from - vec3(d.x, 0.0, d.y) * 0.9, d);
                    // Wer zu einem anderen Zeitpunkt losläuft, trifft die Balken woanders
                    (0..k * 90).for_each(|_| g.step_world(&Input::default()));
                    let there = (0..120 * 12).any(|i| {
                        // Über der Zielplattform ist Schluss mit Springen
                        let over = flat(g.player.pos - from).dot(d) > flat(b - a).length() - 0.2;
                        g.step_world(&Input { dir: Vec2::from_angle(tilt).rotate(d), run, jump: jump && !over && i % 20 == 0, ..Default::default() });
                        assert!(g.player.state != State::Zip, "Welt {seed}, Lauf {k}: abgestürzt");
                        g.player.state == State::Ground && g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(goal)
                    });
                    assert!(there, "Welt {seed}, Lauf {k}: {:?} {}", g.player.state, g.player.pos);
                }
            }
        }
    }

    #[test]
    fn ladders_and_path_lead_to_the_lookout() {
        for seed in 0..10 {
            let mut g = Game::new(seed);
            let f = g.things.forest.as_ref().unwrap();
            let (d, feet) = (f.spot.dir, f.feet());
            println!("Welt {seed}: Kletterwald {} m entfernt", flat(f.spot.pos).length() as i32);
            assert!(flat(f.spot.pos).length() < 330.0);
            for (foot, k) in feet.into_iter().zip(CLIMBS) {
                stand(&mut g, foot, d);
                assert!(walk(&mut g, d, 120 * 12, |g| g.player.state == State::Ground && g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(k)), "Welt {seed}: Leiter {k} endet bei {:?} {}", g.player.state, g.player.pos);
            }
            // Vom Baumhaus über drei Stege
            for k in 0..3 {
                let f = g.things.forest.as_ref().unwrap();
                let (a, b) = (f.spans[k].a, f.spans[k].b);
                let dir = flat(b - a).normalize();
                stand(&mut g, a - vec3(dir.x, 0.0, dir.y) * 0.5, dir);
                assert!(walk(&mut g, dir, 120 * 6, |g| g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(k + 1)), "Welt {seed}: Steg {k}, {:?} {}", g.player.state, g.player.pos);
                // Quer laufen hält das Netz
                stand(&mut g, (a + b) / 2.0, dir);
                walk(&mut g, vec2(-dir.y, dir.x), 240, |_| false);
                assert!(g.things.forest.as_ref().unwrap().aloft(g.player.pos), "Welt {seed}: durchs Netz gefallen");
            }
            assert!(g.sports.points >= 40);
        }
    }

    /// Wer nicht gegensteuert, rutscht vom Seil und wird aufgefangen; wer balanciert, springt und rutscht, bekommt den Parcours gutgeschrieben.
    #[test]
    fn ropes_course_can_be_finished() {
        for seed in 0..8 {
            let mut g = Game::new(seed);
            let spans = |g: &Game, k: usize| { let s = &g.things.forest.as_ref().unwrap().spans[k]; (s.a, s.b, flat(s.b - s.a).normalize()) };
            let (a, _, dir) = spans(&g, 4);
            let v = |d: Vec2| vec3(d.x, 0.0, d.y);
            stand(&mut g, a - v(dir) * 0.5, dir);
            // Stehen bleiben geht nicht gut
            walk(&mut g, dir, 200, |g| g.things.forest.as_ref().unwrap().roping);
            assert!(walk(&mut g, Vec2::ZERO, 120 * 20, |g| g.player.state == State::Zip), "Welt {seed}: nie abgerutscht");
            assert!(walk(&mut g, Vec2::ZERO, 240, |g| g.player.state == State::Ground) && g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(COURSE));
            let side = vec2(-dir.y, dir.x);
            let mut over = false;
            for _ in 0..120 * 15 {
                let f = g.things.forest.as_ref().unwrap();
                let (x, s) = f.lean;
                let steer = (-x * 1.6 - s * 0.8).clamp(-0.7, 0.7);
                g.step_world(&Input { dir: dir * 0.7 + side * if f.roping { steer } else { 0.0 }, ..Default::default() });
                if g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(5) {
                    over = true;
                    break;
                }
            }
            assert!(over, "Welt {seed}: Seil nicht geschafft, {:?}", g.player.state);
            // Von Balken zu Balken springen, notfalls mehrmals
            let (a, b, dir) = spans(&g, 5);
            let mut over = false;
            for _ in 0..8 {
                stand(&mut g, a - v(dir) * 0.5, dir);
                for i in 0..120 * 12 {
                    let f = g.things.forest.as_ref().unwrap();
                    let s = &f.spans[5];
                    let l = s.local(g.player.pos);
                    let edge = l.x > -0.2 && s.logs().map(|q| q.1).chain([-0.1]).any(|x| (0.05..0.4).contains(&(l.x - x)));
                    let next = s.logs().find(|(_, x)| *x > l.x + 0.3).map_or(0.0, |(k, _)| swing(k, f.time + 0.4));
                    let aim = dir + vec2(-dir.y, dir.x) * (next - l.y).clamp(-0.5, 0.5);
                    let ground = g.player.state == State::Ground;
                    g.step_world(&Input { dir: aim.normalize() * 0.75, jump: ground && edge && i % 3 == 0, jump_held: false, ..Default::default() });
                    if g.things.forest.as_ref().unwrap().floor(g.player.pos) == Some(LAST) && g.player.state == State::Ground {
                        over = true;
                    }
                    if over || g.player.state == State::Zip {
                        break;
                    }
                }
                walk(&mut g, Vec2::ZERO, 240, |g| g.player.state == State::Ground);
                if over {
                    break;
                }
            }
            assert!(over, "Welt {seed}: Balken nicht geschafft, {} statt {b}", g.player.pos);
            assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Zip));
            let before = g.sports.points;
            g.step_world(&Input { act: true, ..Default::default() });
            assert_eq!(g.player.state, State::Zip);
            assert!(walk(&mut g, Vec2::ZERO, 120 * 12, |g| g.player.state == State::Ground));
            let end = g.things.forest.as_ref().unwrap().zip.1;
            assert!(flat(end).distance(flat(g.player.pos)) < 4.0 && g.sports.points == before + 50, "Welt {seed}: {} Punkte", g.sports.points - before);
        }
    }

    /// Vom Baumhaus fallen Wasserbomben genau dorthin, wo das Fadenkreuz steht.
    #[test]
    fn bombs_hit_the_mark() {
        for seed in 0..8 {
            let mut g = Game::new(seed);
            g.things.cows.clear();
            let f = g.things.forest.as_ref().unwrap();
            let (house, spot) = (f.floors[0].0, f.spot);
            let mut hits = 0;
            for _ in 0..MARKS.len() {
                let f = g.things.forest.as_ref().unwrap();
                let goal = f.target(&g.world);
                let l = spot.local(flat(goal));
                let q = spot.place(l.x.clamp(-1.9, 1.9), if l.y > 0.0 { 1.9 } else { -1.9 });
                let at = vec3(q.x, house.y, q.y);
                stand(&mut g, at, flat(goal - at).normalize());
                g.player.face = flat(goal - g.player.pos).normalize();
                assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Bomb), "Welt {seed}");
                let before = g.sports.points;
                for _ in 0..400 {
                    let near = g.sports.sight.is_some_and(|s| flat(s).distance(flat(goal)) < 0.25);
                    g.step_world(&Input { act: !near, ..Default::default() });
                    if near {
                        break;
                    }
                }
                (0..300).for_each(|_| g.step_world(&Input::default()));
                hits += (g.sports.points > before) as i32;
            }
            assert!(hits >= 5, "Welt {seed}: nur {hits} Treffer");
        }
    }
}
