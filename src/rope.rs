//! Abseilen: Baumstümpfe am Rand der Schluchten, das gefundene Seil und der Weg an der Wand hinab
//! bis zur Edelsteinhöhle.

use crate::fun::Fun;
use crate::game::{Camera, DT, Game};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::World;
use macroquad::math::{Mat4, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// So tief unter dem Rand liegt der Boden der Höhle, so viel länger ist das Seil.
const DEEP: f32 = 7.0;
const SPARE: f32 = 1.4;
const MANY: usize = 3;
/// Abstand der Füße von der Wand, Tempo am Seil
const OFF: f32 = 0.36;
const SPEED: f32 = 2.1;
/// Hand über Hand nach oben geht es langsamer, im Sprung von der Wand weg saust man hinab.
const CLIMB: f32 = 1.75;
const DASH: f32 = 3.6;
/// Schwerkraft des Pendels, Schwung beim Abstoßen
const PULL: f32 = 9.8;
const KICK: f32 = 2.3;
/// Glieder des losen Seils, Länge ab der Kante
const LINK: f32 = 0.35;
const LONG: f32 = DEEP + SPARE + 1.0;
/// Erst ab dieser Tiefe hängt man; davor geht es in einem Zug über die Kante.
const OVER: f32 = 0.95;
/// Höhe der oberen Hand über den Füßen: am Anfang tief am Seil, später ausgestreckt
const HAND: (f32, f32) = (0.77, 1.42);

/// Baumstumpf über der Schlucht; `dir` zeigt hinein.
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    pub stump: Vec3,
    pub dir: Vec2,
    /// Boden des Höhleneingangs an der Wand
    pub mouth: Vec3,
}

/// Wer gerade am Seil hängt: welcher Stumpf, Tiefe, Abstand vom Stumpf, Auge der Kamera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    pub at: usize,
    pub deep: f32,
    out: f32,
    eye: Option<Vec3>,
    /// Tempo am Seil; Ausschlag von der Wand weg und seitlich, je mit Geschwindigkeit
    v: f32,
    off: (f32, f32),
    side: (f32, f32),
    /// Sprungtaste war schon gedrückt, Zahl der Sprünge
    held: bool,
    hops: u32,
}

impl Hang {
    fn new(at: usize, deep: f32, out: f32) -> Self {
        Hang { at, deep, out, eye: None, v: 0.0, off: (0.0, 0.0), side: (0.0, 0.0), held: true, hops: 0 }
    }
}

impl Hang {
    /// Die obere Hand bleibt unter der Kante, damit das Seil nie nach oben läuft.
    fn hand(&self) -> f32 {
        (self.deep - 0.12).clamp(HAND.0, HAND.1)
    }

    /// Wie weit die Arme dafür noch unten sind (0..1)
    pub fn reach(&self) -> f32 {
        (HAND.1 - self.hand()) / (HAND.1 - HAND.0)
    }
}

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

impl Ledge {
    /// Abstand vom Stumpf, in dem die Wand unter die Höhe `y` fällt.
    fn wall(&self, w: &World, y: f32, side: f32) -> f32 {
        let from = flat(self.stump) + self.dir.perp() * side;
        (4..90).map(|k| k as f32 * 0.05).find(|s| { let q = from + self.dir * *s; w.height(q.x, q.y) < y }).unwrap_or(4.5)
    }

    /// Passt hier alles? Ebener Rand, tiefe Schlucht, glatte Wand.
    fn fit(w: &World, mid: Vec2, dir: Vec2) -> Option<Self> {
        let (h, rim, _) = w.sample(mid.x, mid.y);
        let at = mid - dir * 3.3;
        let (y, edge, _) = w.sample(at.x, at.y);
        let even = |r: f32, k: i32| {
            let q = at - dir * 0.4 + Vec2::from_angle(k as f32 * TAU / 8.0) * r;
            let (a, b, _) = w.sample(q.x, q.y);
            (a - y).abs() < 0.7 && b - a < 0.1
        };
        if rim - h < 14.0 || edge - y > 0.1 || y < 1.5 || !(0..8).all(|k| even(0.9, k)) || !(2..7).all(|k| { let q = at - dir * 1.6 + Vec2::from_angle(k as f32 * TAU / 8.0) * 0.5; (w.height(q.x, q.y) - y).abs() < 1.0 }) || !w.vacant(at, 1.5) {
            return None;
        }
        let mut l = Ledge { stump: up3(at, y), dir, mouth: Vec3::ZERO };
        let low = y - DEEP;
        let reach: Vec<f32> = [-0.9, 0.0, 0.9].iter().flat_map(|t| [0.0, 1.0, 2.0].map(|u| l.wall(w, low + u, *t))).collect();
        let (near, far) = reach.iter().fold((9.0f32, 0.0f32), |(a, b), s| (a.min(*s), b.max(*s)));
        // Vor dem Eingang muss Platz zum Hängen sein
        let open = [0.3, 0.7, 1.1].iter().all(|s| [-0.3, 0.3].iter().all(|t| { let q = at + dir * (far + s) + dir.perp() * *t; w.height(q.x, q.y) < low - 1.8 }));
        if far - near > 1.0 || far > 3.4 || !open {
            return None;
        }
        // Fällt der Boden schon vor der Kante ab, müsste das Seil dort wieder hinauf zur Hand
        let ground = |s: f32| { let q = at + dir * s; w.height(q.x, q.y) };
        let bend = (8..90).map(|k| k as f32 * 0.05).find(|s| ground(*s) - ground(*s + 0.05) > 0.05)?;
        if ground(bend) < y - 0.17 {
            return None;
        }
        l.mouth = up3(at + dir * far, low);
        Some(l)
    }

    pub fn solid(&self) -> Solid {
        Solid { mid: flat(self.stump), axis: Vec2::X, half: Vec2::splat(0.30), low: self.stump.y - 0.5, top: self.stump.y + 0.62, metal: false, roof: false }
    }

    pub fn frames(&self) -> [Mat4; 2] {
        let turn = Mat4::from_rotation_y(crate::drive::yaw_of(self.dir));
        [Mat4::from_translation(self.stump) * turn, Mat4::from_translation(self.mouth) * turn]
    }

    fn at_mouth(deep: f32) -> bool {
        (deep - DEEP).abs() < 1.0
    }

    /// Hier hängt man vor dem Eingang.
    pub fn hang(&self, at: usize) -> Hang {
        Hang::new(at, DEEP, flat(self.mouth - self.stump).dot(self.dir) + OFF)
    }

    fn place(&self, h: &Hang) -> Vec3 {
        // Am straffen Seil führt jeder Ausschlag auf einen Bogen nach oben
        let long = h.deep.max(0.8);
        let rise = long - (long * long - h.off.0 * h.off.0 - h.side.0 * h.side.0).max(0.0).sqrt();
        up3(flat(self.stump) + self.dir * (h.out + h.off.0) + self.dir.perp() * h.side.0, self.stump.y - h.deep + rise)
    }
}

/// Die nächsten Stellen rund um den Start, weit genug auseinander.
pub fn find(w: &World, taken: &[Vec3]) -> Vec<Ledge> {
    let mut out: Vec<Ledge> = Vec::new();
    for r in (44..260).step_by(5) {
        let n = (r as f32 * TAU / 5.0) as i32;
        for k in 0..n {
            let p = Vec2::from_angle(k as f32 / n as f32 * TAU) * r as f32;
            if out.iter().any(|l| flat(l.stump).distance(p) < 55.0) || taken.iter().any(|t| flat(*t).distance(p) < 12.0) {
                continue;
            }
            let Some((mid, across)) = w.rift(p) else { continue };
            if let Some(l) = [across, -across].into_iter().find_map(|d| Ledge::fit(w, mid, d)) {
                out.push(l);
                if out.len() == MANY {
                    return out;
                }
            }
        }
    }
    out
}

fn beside(p: &Player, l: &Ledge) -> bool {
    flat(l.stump - p.pos).length() < 1.7 && (l.stump.y - p.pos.y).abs() < 1.2
}

pub fn offers(s: &Sports, p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if let Some(Tour::Rope(h)) = p.tour {
        if p.state == State::Tour && Ledge::at_mouth(h.deep) {
            out.insert(0, Offer::Fun(Fun::Spelunk(h.at)));
        }
    } else if s.rope && p.state == State::Ground && let Some(i) = things.ledges.iter().position(|l| beside(p, l)) {
        out.insert(0, Offer::Fun(Fun::Abseil(i)));
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let p = &g.player;
    if p.state == State::Tour && let Some(Tour::Rope(h)) = p.tour {
        return Some(if h.deep >= DEEP + SPARE - 0.05 { "DAS SEIL IST ZU ENDE. WIEDER HINAUF!" } else { "VOR UND ZURÜCK: HINAUF, HINAB. SPRUNG: ABSTOSSEN" });
    }
    let here = p.state == State::Ground && !g.sports.rope && matches!(g.sports.act, Act::None) && g.things.ledges.iter().any(|l| beside(p, l));
    here.then_some("HIER KÖNNTE MAN SICH ABSEILEN. ES FEHLT NUR EIN SEIL.")
}

impl Sports {
    pub fn abseil(&mut self, fun: Fun, p: &mut Player) -> Option<Fun> {
        match fun {
            Fun::Abseil(at) => {
                p.enter(State::Tour);
                p.tour = Some(Tour::Rope(Hang::new(at, 0.45, 0.9)));
                self.noises.push(Noise::Rustle);
                self.message = Some(("GUT FESTHALTEN UND LANGSAM HINAB...".to_string(), 2.6));
            }
            Fun::Spelunk(at) => self.spelunk = Some(at),
            _ => {}
        }
        None
    }
}

/// Ein Schritt am Seil; oben steigt man wieder aus.
pub fn run(g: &mut Game, mut h: Hang) {
    let l = g.things.ledges[h.at];
    let p = &mut g.player;
    let want = -p.helm.dot(g.cam.forward());
    let old = (h.deep, p.pos);
    let air = h.off.0 > 0.04;
    // Abstoßen: mit der Sprungtaste oder von der Wand weg gelenkt
    let push = (p.held && !h.held) || p.helm.dot(l.dir) > 0.75;
    h.held = p.held;
    if push && !air && h.deep > 1.3 {
        h.off.1 = KICK;
        h.hops += 1;
        h.side.1 += if h.hops.is_multiple_of(2) { 0.45 } else { -0.45 };
        g.sports.noises.push(Noise::Rustle);
    }
    // In der Luft läuft das Seil schnell durch, hinauf geht es nur Griff um Griff
    let pace = if want > 0.0 { if air { DASH } else { SPEED } } else if air { 0.0 } else { CLIMB * (1.0 + 0.45 * (h.deep * 9.0).sin()) };
    // Über die Kante geht es in einem Zug, hinunter wie hinauf
    let (want, pace) = if h.deep < OVER { (if want < -0.1 { -1.0 } else { 1.0 }, 2.4) } else { (want, pace) };
    h.v += (want * pace - h.v) * (if want * pace > h.v { 5.0 } else { 9.0 } * DT).min(1.0);
    h.deep += h.v * DT;
    if h.deep >= DEEP + SPARE {
        (h.deep, h.v) = (DEEP + SPARE, 0.0);
    }
    let long = h.deep.max(1.2);
    // Pendel: Die Schwerkraft zieht zurück unter die Kante, an der Wand bremsen die Füße
    h.off.1 += (-PULL * h.off.0 / long - if air { 1.1 } else { 0.0 }) * DT;
    h.off.0 += h.off.1 * DT;
    if h.off.0 <= 0.0 {
        if h.off.1 < -0.5 {
            g.sports.noises.push(Noise::Rustle);
            // Die Knie federn den Aufprall ab
            h.off.1 *= -0.22;
        } else {
            h.off.1 = 0.0;
        }
        h.off.0 = 0.0;
    }
    h.side.1 += (-PULL * h.side.0 / long - h.side.1 * if air { 0.25 } else { 2.6 }) * DT;
    h.side.0 = (h.side.0 + h.side.1 * DT).clamp(-0.7, 0.7);
    let y = l.stump.y - h.deep.max(0.3);
    let mut out = l.wall(&g.world, y, h.side.0);
    if (h.deep - DEEP).abs() < 2.4 {
        out = out.max(flat(l.mouth - l.stump).dot(l.dir));
    }
    h.out += (out + OFF - h.out).clamp(-3.0 * DT, 3.0 * DT);
    // Gegenüber ist auch Fels
    let far = l.place(&h) + up3(l.dir * 0.4, 0.0);
    if h.off.0 > 0.0 && g.world.height(far.x, far.z) > far.y - 0.1 {
        h.off.0 = (h.off.0 - 3.0 * DT).max(0.0);
        h.off.1 = h.off.1.min(0.0);
    }
    let up = h.deep <= 0.0 && want < 0.0;
    h.deep = h.deep.max(0.0);
    p.pos = l.place(&h);
    // Die ersten Schritte gehen noch über den Boden bis zur Kante
    p.pos.y = p.pos.y.max(g.world.height(p.pos.x, p.pos.z));
    p.vel = (p.pos - old.1).clamp_length_max(6.0 * DT) / DT;
    p.face = Vec2::from_angle(0.35 * h.side.1).rotate(-l.dir);
    // Das Seil neigt den Körper, die Beine strecken sich zur Wand
    p.wobble = (h.side.0 / long * 2.2).clamp(-0.6, 0.6);
    p.steer = (h.off.0 / 0.45).min(1.0);
    p.anim += (h.deep - old.0).abs() * (1.0 - p.steer);
    if (h.deep * 1.4) as i32 != (old.0 * 1.4) as i32 {
        g.sports.noises.push(Noise::Rustle);
    }
    if up {
        let q = flat(l.stump) - l.dir * 0.2 + l.dir.perp() * 0.95;
        p.enter(State::Ground);
        (p.tour, p.pos, p.vel, p.wobble, p.steer) = (None, up3(q, g.world.height(q.x, q.y)), Vec3::ZERO, 0.0, 0.0);
        g.things.cord.clear();
        g.sports.message = Some(("WIEDER OBEN!".to_string(), 1.8));
        return;
    }
    p.tour = Some(Tour::Rope(h));
    let hip = brake(p.pos, &l, &h);
    dangle(&g.world, &mut g.things.cord, hip, LONG - h.deep, &l);
}

/// Die Bremshand an der Hüfte, von hier an hängt das Seil lose.
fn brake(pos: Vec3, l: &Ledge, h: &Hang) -> Vec3 {
    pos + Vec3::Y * (0.80 - 0.25 * h.reach()) + up3(l.dir * 0.12 + l.dir.perp() * 0.16, 0.0)
}

/// Das lose Seil unter der Hand, Glied für Glied: Es fällt, schwingt nach und liegt an der Wand an.
/// Jedes Glied trägt Ort und vorigen Ort; `left` ist die Länge, die noch nicht durchgelaufen ist.
fn dangle(w: &World, cord: &mut Vec<(Vec3, Vec3)>, hand: Vec3, left: f32, l: &Ledge) {
    let n = (left / LINK).ceil().max(2.0) as usize;
    if cord.first().is_none_or(|q| q.0.distance(hand) > 3.0) {
        // Schon ausgeworfen: über die Kante und an der Wand entlang hinab
        let s = |p: Vec3| flat(p - l.stump).dot(l.dir);
        let lip = l.wall(w, l.stump.y - 0.25, 0.0).max(s(hand)) + 0.08;
        let side = l.dir.perp() * flat(hand - l.stump).dot(l.dir.perp());
        let edge = up3(flat(l.stump) + side + l.dir * lip, l.stump.y.min(hand.y));
        let first = hand.distance(edge);
        *cord = (0..=n).map(|k| {
            let long = k as f32 * LINK;
            let q = if long < first { hand.lerp(edge, long / first) } else {
                let y = edge.y - (long - first);
                up3(flat(l.stump) + side + l.dir * (l.wall(w, y, 0.0) + 0.08).max(lip), y)
            };
            (q, q)
        }).collect();
    }
    // Oben läuft das Seil durch die Hand
    while cord.len() > n + 1 {
        cord.remove(1);
    }
    while cord.len() < n + 1 {
        let q = cord[0].0.lerp(cord[1].0, 0.3);
        cord.insert(1, (q, q));
    }
    for q in cord.iter_mut().skip(1) {
        let v = (q.0 - q.1) * 0.996;
        q.1 = q.0;
        q.0 += v.clamp_length_max(0.12) - Vec3::Y * 9.8 * DT * DT;
    }
    let first = (left - (n - 1) as f32 * LINK).max(0.05);
    for _ in 0..14 {
        cord[0].0 = hand;
        for k in 1..cord.len() {
            let d = cord[k].0 - cord[k - 1].0;
            let over = d.length() - if k == 1 { first } else { LINK };
            // Ein Seil zieht, aber es schiebt nicht
            if over > 0.0 {
                let fix = d.normalize_or(Vec3::NEG_Y) * over;
                let share = if k == 1 { 0.0 } else { 0.5 };
                cord[k - 1].0 += fix * share;
                cord[k].0 -= fix * (1.0 - share);
            }
        }
    }
    for q in cord.iter_mut().skip(1) {
        if w.height(q.0.x, q.0.z) > q.0.y - 0.03 {
            let from = q.0;
            let free = (1..50).map(|k| from + up3(l.dir * 0.04 * k as f32, 0.0)).find(|t| w.height(t.x, t.z) < t.y - 0.03);
            // Auf dem Boden bleibt es liegen, an der Wand rutscht es entlang
            q.0 = match free { Some(t) if t.distance(from) < 0.9 => t, _ => vec3(from.x, w.height(from.x, from.z) + 0.03, from.z) };
            q.1 = q.1.lerp(q.0, 0.35);
        }
    }
    cord[0] = (hand, hand);
}

/// Vom Knoten fällt das Seil locker ins Gras, liegt dort bis zur Kante, biegt sich darüber und
/// läuft an allen Vorsprüngen der Wand hinab zur oberen Hand.
fn drape(w: &World, l: &Ledge, hand: Vec3) -> Vec<Vec3> {
    const THICK: f32 = 0.045;
    let (right, y) = (l.dir.perp(), l.stump.y);
    let end = vec2(flat(hand - l.stump).dot(l.dir), hand.y - y);
    let side = flat(hand - l.stump).dot(right);
    let ground = |s: f32| { let q = flat(l.stump) + l.dir * s; w.height(q.x, q.y) - y };
    let knot = vec2(0.37, 0.34);
    let lip = l.wall(w, y - 0.25, 0.0).min(end.x);
    // So weit vorn berührt es den Boden
    let down = mix(knot.x, lip, 0.62);
    let mut line: Vec<Vec2> = (0..8).map(|k| {
        let u = k as f32 / 8.0;
        vec2(mix(knot.x, down, u), 0.0)
    }).map(|q| {
        let u = (q.x - knot.x) / (down - knot.x).max(0.01);
        let low = ground(q.x) + THICK;
        vec2(q.x, low + (knot.y - low).max(0.0) * (1.0 - u) * (1.0 - u))
    }).collect();
    // Im Gras folgt es jeder Mulde, bis der Boden abknickt
    let bend = (0..60).map(|k| down + k as f32 * 0.05).find(|s| ground(*s) - ground(*s + 0.05) > 0.05).unwrap_or(down).min(end.x - 0.05).max(down);
    let flat_to = (bend - 0.05).max(down);
    line.extend((0..60).map(|k| down + k as f32 * 0.1).take_while(|s| *s < flat_to).map(|s| vec2(s, ground(s) + THICK)));
    // Dahinter ist es straff: die obere Hülle des Geländes bis zur Hand
    let mut hull: Vec<Vec2> = Vec::new();
    let n = ((end.x - flat_to) / 0.05).floor().max(0.0) as i32;
    for q in (0..=n).map(|k| flat_to + k as f32 * 0.05).filter(|s| *s < end.x - 0.02).map(|s| vec2(s, ground(s))).chain([end]) {
        while let [.., a, b] = hull[..] && (b - a).perp_dot(q - b) >= 0.0 {
            hull.pop();
        }
        hull.push(q);
    }
    // Um jede Ecke legt es sich in einem kleinen Bogen
    let normal = |k: usize| (hull[k + 1] - hull[k]).normalize_or(Vec2::X).perp() * THICK;
    for k in 0..hull.len() - 1 {
        let (a, b) = (normal(k.max(1) - 1), normal(k));
        for t in [0.0, 0.5, 1.0] {
            line.push(hull[k] + a.lerp(b, t).normalize_or(Vec2::Y) * THICK);
        }
    }
    line.push(end);
    let low = (lip, (-end.y).max(0.1));
    line.into_iter().map(|q| {
        // Im Gras liegt es nicht schnurgerade, an der Wand folgt es dem Pendel
        let u = ((q.x - knot.x) / (low.0 - knot.x).max(0.01)).clamp(0.0, 1.0);
        let t = if q.x >= end.x - 0.001 { 1.0 } else { (-q.y / low.1).clamp(0.0, 1.0) * (q.x > lip - 0.1) as i32 as f32 };
        let mut p = l.stump + up3(l.dir * q.x + right * (0.07 * (u * TAU).sin() + side * t), q.y);
        if q.x < lip + 0.05 {
            // Seitlich versetzt kann der Boden etwas höher sein
            p.y = p.y.max(w.height(p.x, p.z) + 0.02);
        }
        p
    }).collect()
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Kamera in der Schlucht, seitlich an der Wand entlang; so weit weg, wie Platz ist.
pub fn film(w: &World, ledges: &[Ledge], p: &mut Player, cam: &mut Camera) {
    let Some(Tour::Rope(h)) = &mut p.tour else { return };
    let l = &ledges[h.at];
    // Der Ruhelage folgen, sonst springt die Kamera bei jedem Abstoßen
    let rest = up3(flat(l.stump) + l.dir * h.out, p.pos.y);
    let (at, y) = (flat(rest), rest.y + 1.9);
    let view = |t: Vec2| {
        let mut eye = None;
        for k in 3..=11 {
            let q = at + t * k as f32 * 0.45;
            // In die Mitte des Spalts rücken
            let q = (-6..=6).map(|i| q + l.dir * i as f32 * 0.25).min_by(|a, b| (w.height(a.x, a.y) + 0.3 * a.distance(q)).total_cmp(&(w.height(b.x, b.y) + 0.3 * b.distance(q)))).unwrap();
            if [Vec2::ZERO, l.dir * 0.3, l.dir * -0.3, t * 0.3].iter().any(|d| w.height(q.x + d.x, q.y + d.y) > y - 0.4) {
                break;
            }
            eye = Some(q);
        }
        eye
    };
    let far = |q: &Option<Vec2>| q.map_or(0.0, |q| q.distance(at));
    let (a, b) = (view(l.dir.perp()), view(-l.dir.perp()));
    let best = if far(&a) >= far(&b) { a } else { b }.map_or(rest + up3(l.dir, 0.0) * 1.2 + Vec3::Y * 2.2, |q| up3(q, y));
    let soft = 1.0 - (-3.5 * DT).exp();
    let eye = h.eye.map_or(best, |e| e + (best - e) * soft);
    h.eye = Some(eye);
    cam.eye = eye;
    cam.focus = p.pos + Vec3::Y * 0.9;
    let d = flat(cam.focus - eye).normalize_or(-l.dir);
    cam.yaw = d.x.atan2(-d.y);
    (cam.pitch, cam.fov) = (0.25, 1.05);
}

/// Das Seil vom Stumpf über die Kante zu den Händen und weiter hinab.
pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(Tour::Rope(h)) = g.player.tour.filter(|_| g.player.state == State::Tour) else { return };
    let l = &g.things.ledges[h.at];
    let hand = g.player.pos + up3(-l.dir * 0.12 + l.dir.perp() * 0.05, h.hand());
    let line = drape(&g.world, l, hand);
    let hip = brake(g.player.pos, l, &h);
    let loose = g.things.cord.iter().skip(1).map(|q| q.0);
    let all: Vec<Vec3> = line.into_iter().chain([hip]).chain(loose).collect();
    out.extend(all.windows(2).map(|q| crate::park::rope(q[0], q[1], 1.0)));
}

pub fn stump_model() -> Model {
    let mut m = Model::default();
    let (bark, wood) = (vec3(0.36, 0.24, 0.16), vec3(0.72, 0.54, 0.34));
    m.rod(Vec3::Y * -0.4, Vec3::Y * 0.16, 0.52, 0.38, 11, bark, 2.0);
    m.rod(Vec3::Y * 0.16, Vec3::Y * 0.60, 0.38, 0.36, 11, bark, 2.0);
    for (k, r) in [0.35, 0.26, 0.17, 0.08].into_iter().enumerate() {
        m.disc(Vec3::Y * (0.602 + 0.004 * k as f32), Vec3::Y, r, 14, wood * if k % 2 == 0 { 1.0 } else { 0.78 }, 0.0);
    }
    for k in 0..5 {
        let d = Vec2::from_angle(k as f32 * 1.26 + 0.4);
        m.rod(up3(d * 0.30, 0.14), up3(d * 0.85, -0.16), 0.13, 0.05, 6, bark * 0.9, 1.5);
    }
    // Kerbe, in der schon manches Seil gescheuert hat
    for k in 0..14 {
        let p = |k: i32| up3(Vec2::from_angle(k as f32 / 14.0 * TAU) * 0.375, 0.36);
        m.rod(p(k), p(k + 1), 0.035, 0.035, 5, wood * 0.9, 0.0);
    }
    m
}

/// Eingang in der Wand: dunkles Loch zwischen Felsbrocken, darin funkelt es. +Z zeigt aus der Wand.
pub fn mouth_model() -> Model {
    let mut m = Model::default();
    // So dunkel wie die Wand in dieser Tiefe
    let rock = vec3(0.20, 0.18, 0.23);
    m.blob(vec3(0.0, 0.95, -0.45), vec3(1.75, 1.85, 0.52), 0.12, 2, true, rock * 0.9, 1.0, 3);
    let hole = |a: f32, r: f32| vec3(a.cos() * 0.78 * r, 0.98 + a.sin() * if a.sin() > 0.0 { 1.02 } else { 0.95 } * r, 0.14);
    for k in 0..18 {
        let (a, b) = (k as f32 / 18.0 * TAU, (k + 1) as f32 / 18.0 * TAU);
        m.plate([hole(a, 0.0), hole(a, 1.0), hole(b, 1.0), hole(b, 0.0)], Vec3::Z * -9.0, vec3(0.03, 0.02, 0.05));
        let c = hole(a, 1.08);
        let r = 0.20 + 0.07 * ((k * 7 % 5) as f32 / 5.0);
        m.blob(vec3(c.x, c.y, 0.08), vec3(r, r, 0.24), 0.25, 1, true, rock * (0.85 + 0.06 * (k % 4) as f32), 1.0, k);
    }
    m.blob(vec3(0.0, 0.0, 0.10), vec3(0.85, 0.12, 0.34), 0.15, 2, true, rock, 1.0, 9);
    for (k, (x, y)) in [(-0.50, 0.30), (0.46, 0.42), (0.30, 1.50), (-0.36, 1.35)].into_iter().enumerate() {
        crate::grotto::crystals(&mut m, vec3(x, y, 0.15), vec3(-x * 0.5, 0.3, 1.0).normalize(), k as i32, 0.26);
    }
    m
}

/// Aufgeschossenes Seil.
pub fn coil_model() -> Model {
    let mut m = Model::default();
    let hemp = vec3(0.66, 0.50, 0.28);
    for (row, r) in [0.20, 0.185, 0.20, 0.19].into_iter().enumerate() {
        for k in 0..18 {
            let p = |k: i32| up3(Vec2::from_angle(k as f32 / 18.0 * TAU) * r, 0.03 + 0.05 * row as f32);
            m.rod(p(k), p(k + 1), 0.028, 0.028, 5, hemp * (0.85 + 0.15 * ((k + row as i32) % 2) as f32), 0.0);
        }
    }
    m.rod(vec3(0.20, 0.18, 0.0), vec3(0.34, 0.02, 0.10), 0.026, 0.022, 5, hemp, 0.0);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Pad;

    fn hold(g: &mut Game, n: i32, pad: Pad) {
        (0..n).for_each(|_| g.step(&pad));
    }

    /// Stumpf, Seil, Höhle und zurück; ohne Seil geht nichts.
    #[test]
    fn rope_leads_to_the_cave_and_back() {
        let mut worlds = 0;
        for seed in 0..8 {
            let mut g = Game::new(seed);
            worlds += (!g.things.ledges.is_empty()) as i32;
            for i in 0..g.things.ledges.len().min(if seed < 4 { 3 } else { 0 }) {
                let l = g.things.ledges[i];
                let q = flat(l.stump) - l.dir * 1.0;
                g.player.enter(State::Ground);
                (g.player.pos, g.player.vel, g.player.face) = (up3(q, g.world.height(q.x, q.y)), Vec3::ZERO, l.dir);
                g.stream(usize::MAX);
                let name = format!("Welt {seed}, Stumpf {i} bei {}", l.stump);
                (g.sports.rope, g.home) = (false, false);
                hold(&mut g, 20, Pad::default());
                assert!(hint(&g).is_some(), "{name}: kein Hinweis {:?}", g.player.pos);
                assert!(!matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Abseil(_)))), "{name}: ohne Seil");
                g.sports.rope = true;
                assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Abseil(i))), "{name}");
                hold(&mut g, 2, Pad { act: true, ..Default::default() });
                for _ in 0..120 * 6 {
                    hold(&mut g, 1, Pad { mv: vec2(0.0, 1.0), ..Default::default() });
                    let (p, e) = (g.player.pos, g.cam.eye);
                    assert!(g.player.state == State::Tour, "{name}: {:?}", g.player.state);
                    assert!(g.world.height(p.x, p.z) < p.y + 0.3, "{name}: Figur im Fels bei {p}");
                    assert!(g.world.height(e.x, e.z) < e.y && e.distance(p) > 1.2, "{name}: Kamera im Fels bei {e}, Figur {p}");
                }
                let deep = l.stump.y - g.player.pos.y;
                assert!((deep - DEEP - SPARE).abs() < 0.1, "{name}: {deep} m tief");
                while l.stump.y - g.player.pos.y > DEEP {
                    hold(&mut g, 1, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                }
                hold(&mut g, 2, Pad::default());
                assert_eq!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Spelunk(i))), "{name}");
                hold(&mut g, 4, Pad { act: true, ..Default::default() });
                assert!(g.geode.is_some() && g.home, "{name}: nicht in der Höhle");
                // Gleich wieder hinaus und hinauf
                g.leave_cave(crate::grotto::Exit::Rope(i));
                hold(&mut g, 10, Pad::default());
                assert!(g.player.state == State::Tour && (l.stump.y - g.player.pos.y - DEEP).abs() < 0.2, "{name}");
                for _ in 0..120 * 5 {
                    if g.player.state == State::Tour {
                        hold(&mut g, 1, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
                    }
                }
                assert!(g.player.state != State::Tour && (g.player.pos.y - l.stump.y).abs() < 2.5, "{name}: {:?} {}", g.player.state, g.player.pos);
            }
        }
        println!("{worlds} von 8 Welten mit Baumstumpf");
        assert!(worlds >= 6, "nur {worlds} Welten");
    }

    /// Abstoßen lässt den Körper ausschwingen, er kommt zur Wand zurück; das lose Ende hängt frei, reißt
    /// nicht auseinander und wird beim Abstieg kürzer.
    #[test]
    fn the_rope_swings_and_hangs() {
        for seed in 0..4 {
            let mut g = Game::new(seed);
            let Some(l) = g.things.ledges.first().copied() else { continue };
            g.player.pos = l.stump - up3(l.dir, 0.0);
            g.stream(usize::MAX);
            g.sports.abseil(Fun::Abseil(0), &mut g.player);
            hold(&mut g, 190, Pad { mv: vec2(0.0, 1.0), ..Default::default() });
            let hang = |g: &Game| match g.player.tour { Some(Tour::Rope(h)) => h, _ => panic!("nicht am Seil") };
            let n = g.things.cord.len();
            hold(&mut g, 2, Pad { jump: true, jump_held: true, ..Default::default() });
            let (mut far, mut back) = (0.0f32, 0);
            for i in 0..120 * 6 {
                hold(&mut g, 1, Pad::default());
                let h = hang(&g);
                far = far.max(h.off.0);
                back = if h.off.0 > 0.0 { i } else { back };
                let (p, c) = (g.player.pos, &g.things.cord);
                assert!(g.world.height(p.x, p.z) < p.y + 0.3, "Welt {seed}: Figur im Fels");
                assert!(c.iter().all(|q| q.0.is_finite() && g.world.height(q.0.x, q.0.z) < q.0.y + 0.05), "Welt {seed}: Seil im Fels");
                assert!(i < 60 || c.windows(2).all(|q| q[0].0.distance(q[1].0) < LINK * 1.4), "Welt {seed}: Seil gedehnt");
            }
            println!("Welt {seed}: {far:.2} m ausgeschwungen, ruhig nach {:.1} s, {n} Glieder", back as f32 * DT);
            assert!(far > 0.35 && back < 120 * 5);
            // Ausgependelt hängt es fast senkrecht
            let c = &g.things.cord;
            assert!(flat(c[0].0 - c[c.len() - 1].0).length() < 1.6 && c[0].0.y - c[c.len() - 1].0.y > 2.0, "Welt {seed}: hängt nicht");
            hold(&mut g, 300, Pad { mv: vec2(0.0, 1.0), ..Default::default() });
            assert!(g.things.cord.len() < n, "Welt {seed}: wird nicht kürzer");
        }
    }

    #[test]
    fn rope_turns_up() {
        for seed in 0..20 {
            let mut s = Sports::default();
            let when = (0..60).find(|k| { s.crate_loot(crate::world::hash(*k, seed, 5), Vec3::ZERO); s.rope });
            assert!(when.is_some_and(|k| k < 40), "{when:?}");
        }
    }

    /// Vom Stumpf an geht es nur bergab: erst ins Gras, dann über die Kante; nie schräg hinauf und nie frei durch die Luft.
    #[test]
    fn the_rope_lies_over_the_edge() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            for i in 0..g.things.ledges.len() {
                let l = g.things.ledges[i];
                // Hier knickt der Boden ab
                let tall = |g: &Game, s: f32| { let q = flat(l.stump) + l.dir * s; g.world.height(q.x, q.y) };
                let bend = (8..90).map(|k| k as f32 * 0.05).find(|s| tall(&g, *s) - tall(&g, *s + 0.05) > 0.05).unwrap();
                g.player.pos = l.stump - up3(l.dir, 0.0);
                g.stream(usize::MAX);
                g.player.enter(State::Ground);
                g.sports.abseil(Fun::Abseil(i), &mut g.player);
                for n in 0..120 * 5 {
                    hold(&mut g, 1, Pad { mv: if n < 30 { Vec2::ZERO } else { vec2(0.0, 1.0) }, ..Default::default() });
                    let Some(Tour::Rope(h)) = g.player.tour else { panic!("nicht am Seil") };
                    let hand = g.player.pos + Vec3::Y * h.hand();
                    let line = drape(&g.world, &l, hand);
                    let name = format!("Welt {seed}, Stumpf {i}, Schritt {n}, {:.2} tief", h.deep);
                    let lip = l.wall(&g.world, l.stump.y - 0.25, 0.0);
                    for q in &line {
                        let s = flat(*q - l.stump).dot(l.dir);
                        let over = q.y - g.world.height(q.x, q.z);
                        assert!(over > -0.06 || q.distance(hand) < 0.3, "{name}: im Boden bei {s:.2}: {over}");
                        // Ab der Mitte zwischen Stumpf und Kante liegt es auf; kurz vor dem Knick beginnt der Bogen
                        assert!(n < 30 || s < 0.37 + 0.63 * (lip - 0.37) || s > bend - 0.05 || over < 0.12, "{name}: schwebt bei {s:.2}: {over}");
                    }
                    if n >= 30 {
                        assert!(hand.y < l.stump.y + 0.05, "{name}: Hand über der Kante");
                        let past: Vec<_> = line.iter().filter(|q| flat(**q - l.stump).dot(l.dir) > lip + 0.05).collect();
                        assert!(past.windows(2).all(|q| q[1].y < q[0].y + 0.01), "{name}: steigt hinter der Kante");
                    }
                }
            }
        }
    }
}
