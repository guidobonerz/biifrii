//! Die Spielfigur als 3D-Körper mit Skelett. Alle Bewegungen werden berechnet:
//! Hände und Füße bekommen Ziele, Arme und Beine folgen über zwei Gelenke.
//!
//! Koordinaten der Figur: x nach links, y nach oben, z nach vorn, Meter.

use crate::fungus::Magic;
use crate::models::Item;
use crate::player::{Board, CLIMB_CYCLE, Gesture, MANTLE, Player, RUN, State};
use crate::world::{WATER, smooth};
use macroquad::math::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

// Gelenknummern im Modell
const HEAD: usize = 5;
/// Ansatz der langen Nase und Mitte zwischen den Augen, vom Kopfgelenk aus
const NOSE: Vec3 = vec3(0.0, 0.115, 0.225);
const EYES: Vec3 = vec3(0.0, 0.175, 0.200);
const L_ARM: usize = 9;
const R_ARM: usize = 14;
const L_LEG: usize = 18;
const R_LEG: usize = 23;
/// Mitte zwischen den Schultern; Handziele gelten relativ dazu und drehen sich mit der Brust.
const CHEST: Vec3 = vec3(0.0, 1.10, 0.06);
/// Der Körper steht im Modell etwas vor dem Ursprung.
const MIDDLE: f32 = 0.09;
const ANKLE: f32 = 0.147;
/// Kleiner als ein Erwachsener, dafür mit großem Kopf
const SMALL: f32 = 0.90;
const SKULL: f32 = 1.13;

struct Joint {
    parent: Option<usize>,
    rest: Vec3,
}

struct Point {
    pos: Vec3,
    normal: Vec3,
    /// Lage und Normale in Badesachen
    swim: (Vec3, Vec3),
    /// Dasselbe in Fliegerkleidung
    pilot: (Vec3, Vec3),
    /// und in Winterkleidung
    winter: (Vec3, Vec3),
    uv: Vec2,
    joints: [usize; 4],
    weights: [f32; 4],
}

/// Haltung: genug Angaben, um das ganze Skelett zu stellen.
#[derive(Clone, Copy)]
pub struct Pose {
    /// Verschiebung der Hüfte
    pub hip: Vec3,
    /// Drehungen (Neigung nach vorn, nach links, seitlich)
    pub pelvis: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    /// Links, rechts, relativ zur Brust
    pub hand: [Vec3; 2],
    /// Links, rechts: seitlich, Höhe über Boden, nach vorn
    pub foot: [Vec3; 2],
    /// Fußspitze nach unten
    pub toe: [f32; 2],
    /// Drehung der ganzen Figur (beim Golf steht sie quer zum Ball)
    pub yaw: f32,
    /// Stiel und Schneide des Werkzeugs, relativ zur Brust
    pub shaft: Vec3,
    pub edge: Vec3,
    /// Knie nach außen (0..1)
    pub knee: f32,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Weicher Übergang 0..1.
pub fn ease(a: f32, b: f32, t: f32) -> f32 {
    smooth(a, b, t)
}

impl Pose {
    const STAND: Pose = Pose {
        hip: vec3(0.0, -0.012, 0.0),
        pelvis: Vec3::ZERO,
        chest: Vec3::ZERO,
        head: Vec3::ZERO,
        hand: [vec3(0.27, -0.375, 0.03), vec3(-0.27, -0.375, 0.03)],
        foot: [vec3(0.11, 0.0, 0.0), vec3(-0.11, 0.0, 0.0)],
        toe: [0.0; 2],
        yaw: 0.0,
        shaft: vec3(0.0, -1.0, 0.3),
        edge: Vec3::Z,
        knee: 0.0,
    };

    pub fn lerp(&self, o: &Pose, t: f32) -> Pose {
        let two = |a: [Vec3; 2], b: [Vec3; 2]| [a[0].lerp(b[0], t), a[1].lerp(b[1], t)];
        Pose {
            hip: self.hip.lerp(o.hip, t),
            pelvis: self.pelvis.lerp(o.pelvis, t),
            chest: self.chest.lerp(o.chest, t),
            head: self.head.lerp(o.head, t),
            hand: two(self.hand, o.hand),
            foot: two(self.foot, o.foot),
            toe: [mix(self.toe[0], o.toe[0], t), mix(self.toe[1], o.toe[1], t)],
            yaw: mix(self.yaw, o.yaw, t),
            shaft: self.shaft.lerp(o.shaft, t),
            edge: self.edge.lerp(o.edge, t),
            knee: mix(self.knee, o.knee, t),
        }
    }

    /// Links und rechts vertauscht
    fn mirrored(&self) -> Pose {
        let flip = |v: Vec3| vec3(-v.x, v.y, v.z);
        let turned = |v: Vec3| vec3(v.x, -v.y, -v.z);
        Pose {
            hip: flip(self.hip),
            pelvis: turned(self.pelvis),
            chest: turned(self.chest),
            head: turned(self.head),
            hand: [flip(self.hand[1]), flip(self.hand[0])],
            foot: [flip(self.foot[1]), flip(self.foot[0])],
            toe: [self.toe[1], self.toe[0]],
            ..*self
        }
    }

    /// Beide Hände am Stiel, die linke um `off` versetzt.
    fn grip(&mut self, off: f32) {
        self.hand[0] = self.hand[1] + self.shaft.normalize_or(Vec3::Y) * off + vec3(0.03, 0.0, 0.0);
    }
}

/// Zeitleiste: (Zeitpunkt, Haltung), dazwischen weich überblendet.
fn keys(k: &[(f32, Pose)], t: f32) -> Pose {
    let i = k.iter().rposition(|(a, _)| *a <= t).unwrap_or(0);
    let Some((b, q)) = k.get(i + 1) else { return k[i].1 };
    k[i].1.lerp(q, ease(k[i].0, *b, t))
}

/// Laufzyklus: `c` 0..1 über zwei Schritte, `a` 0 = gehen, 1 = Sprint.
fn stride(c: f32, a: f32) -> Pose {
    let mut p = Pose::STAND;
    let bounce = (c * 2.0 * TAU).cos();
    p.hip = vec3(0.0, mix(-0.03, -0.075, a) - bounce * mix(0.012, 0.055, a), 0.0);
    let swing = (c * TAU).cos();
    p.pelvis = vec3(mix(0.04, 0.20, a), -swing * mix(0.10, 0.28, a), 0.0);
    p.chest = vec3(mix(0.02, 0.24, a), swing * mix(0.20, 0.66, a), 0.0);
    p.head = vec3(-mix(0.03, 0.36, a), -swing * mix(0.10, 0.32, a), 0.0);
    for k in 0..2 {
        // Linkes Bein setzt bei c = 0 vorn auf
        let s = [1.0, -1.0][k];
        let u = (c + k as f32 * 0.5).rem_euclid(1.0);
        let (reach, ground, lift) = (mix(0.21, 0.44, a), mix(0.55, 0.32, a), mix(0.10, 0.46, a));
        let (z, y, toe) = if u < ground {
            let q = u / ground;
            (mix(reach, -reach, q), 0.05 * a * ease(0.75, 1.0, q), mix(-0.25, 0.15, ease(0.0, 0.3, q)) + 0.6 * ease(0.6, 1.0, q))
        } else {
            // Ferse zieht zum Gesäß, dann schwingt das Knie nach vorn
            let q = (u - ground) / (1.0 - ground);
            let z = mix(-reach, reach, ease(0.0, 0.92, q));
            (z, lift * (q * TAU / 2.0).sin().powf(0.8) * (1.1 - 0.35 * q), mix(0.95, -0.25, ease(0.15, 0.9, q)) * mix(0.6, 1.0, a))
        };
        p.foot[k] = vec3(s * mix(0.10, 0.075, a), y, z);
        p.toe[k] = toe;
        // Arme gegengleich
        let f = 0.5 - 0.5 * swing * s;
        let fore = vec3(s * mix(0.17, 0.12, a), mix(-0.30, 0.02, a), mix(0.17, 0.31, a));
        let back = vec3(s * 0.29, mix(-0.36, -0.22, a), mix(-0.12, -0.27, a));
        p.hand[k] = back.lerp(fore, f);
    }
    p
}

fn airborne(p: &Player) -> Pose {
    let mut up = Pose::STAND;
    up.hip = vec3(0.0, 0.03, 0.0);
    up.pelvis.x = 0.10;
    up.chest = vec3(-0.12, 0.25, 0.0);
    up.head = vec3(-0.15, -0.1, 0.0);
    up.hand = [vec3(0.30, 0.02, -0.20), vec3(-0.20, 0.34, 0.20)];
    up.foot = [vec3(0.09, 0.42, 0.26), vec3(-0.10, 0.10, -0.36)];
    up.toe = [0.35, 1.0];
    // Scheitelpunkt: Spreizsprung mit offenen Armen
    let mut top = up;
    top.hand = [vec3(0.40, 0.12, 0.06), vec3(-0.40, 0.16, 0.06)];
    top.foot = [vec3(0.10, 0.30, 0.38), vec3(-0.10, 0.22, -0.40)];
    top.chest = vec3(0.05, 0.0, 0.0);
    let mut down = Pose::STAND;
    down.hand = [vec3(0.36, 0.24, 0.02), vec3(-0.36, 0.24, 0.02)];
    down.foot = [vec3(0.12, 0.10, 0.20), vec3(-0.12, 0.16, -0.04)];
    down.toe = [-0.1, 0.4];
    down.pelvis.x = 0.08;
    down.chest.x = 0.12;
    down.head.x = 0.15;
    keys(&[(-9.0, down), (-3.0, top), (2.0, top), (7.0, up)], p.vel.y)
}

/// Weiter Satz aus vollem Lauf: ein Knie zieht hoch, die Arme holen Schwung, zur Landung kommen beide Füße nach vorn.
fn leaping(p: &Player) -> Pose {
    if p.flow.split {
        // Beine weit auseinander, Hände zu den Zehen
        let mut q = Pose::STAND;
        q.hip.y = 0.06;
        q.pelvis.x = 0.25;
        q.chest.x = 0.42;
        q.head.x = -0.35;
        q.hand = [vec3(0.50, 0.00, 0.26), vec3(-0.50, 0.00, 0.26)];
        q.foot = [vec3(0.68, 0.62, 0.28), vec3(-0.68, 0.62, 0.28)];
        q.toe = [-1.25; 2];
        return q;
    }
    let mut up = Pose::STAND;
    up.hip.y = 0.04;
    up.pelvis = vec3(0.14, 0.15, 0.0);
    up.chest = vec3(0.02, -0.35, 0.0);
    up.head = vec3(-0.15, 0.15, 0.0);
    up.hand = [vec3(0.32, -0.10, -0.26), vec3(-0.16, 0.34, 0.26)];
    up.foot = [vec3(0.09, 0.50, 0.28), vec3(-0.09, 0.04, -0.44)];
    up.toe = [0.1, 1.1];
    let mut top = up;
    top.pelvis = vec3(0.20, 0.0, 0.0);
    top.chest = vec3(0.26, 0.0, 0.0);
    top.head.x = -0.30;
    top.hand = [vec3(0.44, 0.06, 0.02), vec3(-0.36, 0.16, 0.20)];
    top.foot = [vec3(0.10, 0.44, 0.42), vec3(-0.10, 0.36, -0.30)];
    top.toe = [0.0, 1.0];
    let mut down = Pose::STAND;
    down.hip = vec3(0.0, -0.02, -0.04);
    down.pelvis.x = 0.12;
    down.chest.x = 0.38;
    down.head.x = -0.15;
    down.hand = [vec3(0.30, -0.02, 0.28), vec3(-0.30, -0.02, 0.28)];
    down.foot = [vec3(0.11, 0.18, 0.34), vec3(-0.11, 0.22, 0.22)];
    down.toe = [-0.2, -0.1];
    let mut q = keys(&[(-9.0, down), (-3.5, top), (1.5, top), (7.0, up)], p.vel.y);
    if p.flow.left {
        q = q.mirrored();
    }
    // Hände stützen auf, die Knie fliegen zwischen den Armen hindurch
    let mut over = Pose::STAND;
    over.hip.y = 0.10;
    over.pelvis.x = 0.55;
    over.chest.x = 0.45;
    over.head.x = -0.60;
    over.hand = [vec3(0.27, -0.42, 0.30), vec3(-0.27, -0.42, 0.30)];
    over.foot = [vec3(0.10, 0.56, 0.20), vec3(-0.10, 0.52, 0.14)];
    over.toe = [0.5; 2];
    q.lerp(&over, p.flow.vault)
}

fn climbing(p: &Player) -> Pose {
    let c = (p.anim / CLIMB_CYCLE).rem_euclid(1.0);
    let mut q = Pose::STAND;
    let swing = (c * TAU).cos();
    q.hip = vec3(swing * 0.05, -0.02 + 0.04 * (c * 2.0 * TAU).sin(), -0.20);
    q.pelvis = vec3(-0.02, 0.0, swing * 0.10);
    q.chest = vec3(0.10, -swing * 0.22, -swing * 0.10);
    q.head = vec3(-0.45, swing * 0.15, 0.0);
    for k in 0..2 {
        let s = [1.0, -1.0][k];
        // Greifen: Hand löst sich, schwingt außen hoch, packt zu; der Fuß gegenüber folgt
        let u = (c + k as f32 * 0.5).rem_euclid(1.0);
        let (h, off) = if u < 0.35 { (ease(0.0, 0.35, u), (u / 0.35 * TAU / 2.0).sin()) } else { (1.0 - ease(0.35, 1.0, u), 0.0) };
        q.hand[k] = vec3(s * (0.17 + 0.07 * off), mix(0.00, 0.38, h), 0.22 - 0.10 * off);
        let v = (u + 0.5).rem_euclid(1.0);
        let (f, away) = if v < 0.35 { (ease(0.0, 0.35, v), (v / 0.35 * TAU / 2.0).sin()) } else { (1.0 - ease(0.35, 1.0, v), 0.0) };
        q.foot[k] = vec3(s * (0.15 + 0.04 * f), mix(0.02, 0.34, f), 0.06 - 0.10 * away);
        q.toe[k] = 0.25;
    }
    q
}

/// An der Kante hängen, hochziehen, aufstützen, Knie nachsetzen, aufstehen.
fn mantling(t: f32) -> Pose {
    let mut hang = Pose::STAND;
    hang.hip = vec3(0.0, 0.0, -0.22);
    hang.hand = [vec3(0.17, 0.40, 0.18), vec3(-0.17, 0.40, 0.18)];
    hang.foot = [vec3(0.10, 0.05, -0.12), vec3(-0.09, 0.12, -0.06)];
    hang.toe = [0.7, 0.5];
    hang.head.x = -0.5;
    let mut pull = hang;
    pull.hand = [vec3(0.22, 0.02, 0.22), vec3(-0.22, 0.02, 0.22)];
    pull.foot = [vec3(0.10, 0.22, -0.12), vec3(-0.12, 0.34, -0.02)];
    pull.chest.x = 0.15;
    let mut press = pull;
    press.hip.z = -0.10;
    press.hand = [vec3(0.24, -0.33, 0.22), vec3(-0.24, -0.33, 0.22)];
    press.pelvis.x = 0.35;
    press.chest.x = 0.45;
    press.foot = [vec3(0.10, 0.10, -0.30), vec3(-0.16, 0.36, 0.16)];
    press.toe = [0.9, 0.0];
    let mut crouch = Pose::STAND;
    crouch.hip = vec3(0.0, -0.24, -0.06);
    crouch.pelvis.x = 0.35;
    crouch.chest.x = 0.35;
    crouch.head.x = -0.4;
    crouch.hand = [vec3(0.24, -0.30, 0.24), vec3(-0.26, -0.26, 0.22)];
    crouch.foot = [vec3(0.12, 0.02, -0.16), vec3(-0.13, 0.0, 0.14)];
    crouch.toe = [0.5, 0.0];
    keys(&[(0.0, hang), (0.28, pull), (0.52, press), (0.76, crouch), (1.0, Pose::STAND)], t)
}

/// Lage der Hüftgelenke im Ruhezustand: Wurzel und Abstand davon.
const ROOT: Vec3 = vec3(0.0, 0.715, 0.099);

/// Stellt ein Bein relativ zum Becken: seitlich, nach unten, nach vorn; `point` streckt den Fuß.
fn leg(q: &mut Pose, s: usize, at: Vec3, point: f32) {
    let x = [1.0, -1.0][s];
    let r = turn(q.pelvis);
    q.toe[s] = q.pelvis.x + point;
    let to = ROOT + q.hip + r * vec3(x * (0.09 + at.x), -0.06 - at.y, at.z);
    q.foot[s] = to - vec3(0.0, ANKLE + 0.10 * q.toe[s].max(0.0).sin(), MIDDLE + 0.02);
}

/// Geschlossene, glatte Bahn durch die Punkte; `u` läuft von 0 bis 1.
fn path(k: &[(f32, Vec3)], u: f32) -> Vec3 {
    let n = k.len() as i32;
    let u = u.rem_euclid(1.0);
    let get = |i: i32| { let (t, p) = k[i.rem_euclid(n) as usize]; (t + i.div_euclid(n) as f32, p) };
    let i = k.iter().rposition(|(t, _)| *t <= u).map_or(-1, |i| i as i32);
    let ((t0, a), (t1, b)) = (get(i), get(i + 1));
    let slope = |i: i32| { let ((ta, a), (tb, b)) = (get(i - 1), get(i + 1)); (b - a) / (tb - ta) };
    let (l, t) = (t1 - t0, (u - t0) / (t1 - t0));
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + slope(i) * l * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + slope(i + 1) * l * (t3 - t2)
}

fn mirror(v: Vec3, s: usize) -> Vec3 {
    vec3(v.x * [1.0, -1.0][s], v.y, v.z)
}

/// Aufrecht im Wasser: Die Beine kreisen gegeneinander, die Hände schaufeln flache Achten.
fn treading(p: &Player, deep: bool) -> Pose {
    let a = p.anim / 1.5 * TAU;
    let mut q = Pose::STAND;
    q.hip.y = 0.10 + 0.025 * (a * 2.0).sin();
    q.pelvis = vec3(if deep { 0.38 } else { 0.20 }, 0.05 * a.sin(), 0.04 * a.cos());
    q.head.x = if deep { -0.25 } else { -0.18 };
    q.knee = 0.45;
    for s in 0..2 {
        let b = a * 2.0 + s as f32 * TAU / 2.0;
        q.hand[s] = mirror(vec3(0.36 + 0.09 * (a * 2.0).cos(), -0.13 + 0.025 * (a * 4.0).sin(), 0.20 + 0.03 * (a * 2.0).sin()), s);
        leg(&mut q, s, vec3(0.08 + 0.07 * b.cos(), 0.36 + 0.05 * b.sin(), 0.10 + 0.12 * b.sin()), 0.55 + 0.4 * b.cos());
    }
    q
}

/// Kraulen: langer Zug unter dem Körper, hoher Ellbogen über Wasser, die Brust rollt mit.
fn crawling(p: &Player) -> Pose {
    const ARM: [(f32, Vec3); 7] = [
        (0.00, vec3(0.13, 0.41, 0.00)),
        (0.22, vec3(0.13, 0.40, 0.09)),
        (0.38, vec3(0.16, 0.16, 0.33)),
        (0.50, vec3(0.13, -0.14, 0.31)),
        (0.62, vec3(0.23, -0.36, 0.05)),
        (0.76, vec3(0.38, -0.08, -0.17)),
        (0.88, vec3(0.27, 0.25, -0.15)),
    ];
    let c = p.anim / 1.35;
    let u = c.fract();
    let mut q = Pose::STAND;
    q.hip = vec3(0.0, 0.34, -0.10);
    q.pelvis.x = 1.42;
    let roll = -0.52 * ((u - 0.14) * TAU).cos();
    q.chest.y = roll;
    // Der Kopf bleibt ruhig, bei jedem zweiten Zug dreht er sich zum Atmen aus dem Wasser
    let air = if (c as i32) % 2 == 0 { smooth(0.02, 0.14, u) * (1.0 - smooth(0.26, 0.42, u)) } else { 0.0 };
    q.head = vec3(-0.45 + 0.2 * air, -roll * (1.0 - air) - 0.95 * air, 0.0);
    for s in 0..2 {
        q.hand[s] = mirror(path(&ARM, u + s as f32 * 0.5), s);
        // Sechs lockere Schläge je Zyklus, beim Abwärtsschlag gibt das Knie nach
        let b = u * 3.0 * TAU + s as f32 * TAU / 2.0;
        leg(&mut q, s, vec3(-0.02, 0.495 - 0.03 * (b + 0.9).cos().max(0.0), 0.02 + 0.10 * b.sin()), 1.25 + 0.25 * b.cos());
    }
    q
}

/// Brustschwimmen: Zug, Grätsche, gleiten. `rise`: steigt der Oberkörper zum Atmen?
fn breast(p: &Player, slant: f32, rise: f32) -> Pose {
    const ARM: [(f32, Vec3); 7] = [
        (0.00, vec3(0.05, 0.42, 0.04)),
        (0.12, vec3(0.20, 0.38, 0.08)),
        (0.25, vec3(0.34, 0.22, 0.15)),
        (0.36, vec3(0.20, 0.03, 0.27)),
        (0.45, vec3(0.07, 0.06, 0.26)),
        (0.62, vec3(0.05, 0.38, 0.10)),
        (0.80, vec3(0.05, 0.42, 0.04)),
    ];
    // Anziehen, Füße nach außen, im Bogen schließen, strecken
    const LEG: [(f32, Vec3); 7] = [
        (0.00, vec3(-0.04, 0.51, 0.00)),
        (0.30, vec3(-0.03, 0.50, 0.00)),
        (0.52, vec3(0.05, 0.22, -0.04)),
        (0.60, vec3(0.17, 0.27, -0.03)),
        (0.68, vec3(0.22, 0.42, 0.00)),
        (0.77, vec3(-0.02, 0.51, 0.00)),
        (0.88, vec3(-0.04, 0.51, 0.00)),
    ];
    let u = (p.anim / crate::player::STROKE).fract();
    let up = smooth(0.14, 0.36, u) * (1.0 - smooth(0.46, 0.64, u));
    let mut q = Pose::STAND;
    q.hip = vec3(0.0, 0.33 - 0.03 * up * rise, -0.10);
    q.pelvis.x = 1.46 - slant - 0.22 * up * rise;
    q.chest.x = -(0.10 + 0.28 * rise) * up;
    q.head.x = -0.30 - 0.65 * up * rise;
    let bent = smooth(0.32, 0.52, u) * (1.0 - smooth(0.62, 0.76, u));
    q.knee = 0.75 * bent;
    for s in 0..2 {
        q.hand[s] = mirror(path(&ARM, u), s);
        leg(&mut q, s, path(&LEG, u), mix(1.35, 0.10, smooth(0.42, 0.56, u) * (1.0 - smooth(0.66, 0.78, u))));
    }
    q
}

/// Delfinschlag: Arme gestreckt voraus, eine Welle läuft von der Brust bis in die Füße.
fn dolphin(p: &Player, slant: f32) -> Pose {
    let b = p.anim * 1.5 * TAU;
    let mut q = Pose::STAND;
    q.hip = vec3(0.0, 0.33 + 0.05 * (b - 0.6).sin(), -0.10);
    q.pelvis.x = 1.48 - slant + 0.20 * (b - 0.9).sin();
    q.chest.x = 0.24 * b.sin() - 0.14 * (b - 0.9).sin();
    q.head.x = -0.12 - 0.12 * b.sin();
    q.hand = [vec3(0.04, 0.42, 0.04), vec3(-0.04, 0.42, 0.04)];
    for s in 0..2 {
        let k = (b - 2.0).sin();
        leg(&mut q, s, vec3(-0.05, 0.485 - 0.05 * (b - 1.2).cos().max(0.0), 0.02 + 0.15 * k), 1.35 - 0.30 * (b - 2.8).sin());
    }
    q
}

fn swimming(p: &Player) -> Pose {
    let v = p.speed();
    let sprint = ease(3.2, 4.1, v);
    if !p.deep {
        let go = breast(p, 0.0, 1.0).lerp(&crawling(p), sprint);
        return treading(p, false).lerp(&go, ease(0.4, 1.7, v));
    }
    // Unter Wasser zeigt der Körper dorthin, wohin es geht, auch steil nach unten oder oben
    let all = p.vel.length();
    let slant = p.vel.y.atan2(v.max(0.05)).clamp(-1.35, 1.35);
    let go = breast(p, slant, 0.0).lerp(&dolphin(p, slant), sprint);
    treading(p, true).lerp(&go, ease(0.4, 1.6, all))
}

/// Fliegen: im Stand schweben, im Tempo gestreckt mit den Fäusten voraus.
/// Flügelschläge je Sekunde.
const BEATS: f32 = 2.6;

fn flying(p: &Player) -> Pose {
    let a = p.anim * 2.4;
    let mut hover = Pose::STAND;
    hover.hip.y = 0.10 + 0.04 * a.sin();
    hover.pelvis.x = 0.10;
    hover.hand = [vec3(0.42, -0.10 + 0.05 * a.sin(), 0.08), vec3(-0.42, -0.10 + 0.05 * a.sin(), 0.08)];
    hover.foot = [vec3(0.10, 0.16 + 0.03 * a.sin(), -0.06), vec3(-0.10, 0.10 - 0.03 * a.sin(), -0.16)];
    hover.toe = [1.0; 2];
    let mut fast = Pose::STAND;
    fast.hip = vec3(0.0, 0.27, -0.25);
    fast.pelvis.x = 1.24 - 0.4 * (p.vel.y * 0.14).clamp(-1.0, 1.0);
    fast.chest.x = 0.04;
    fast.head.x = -0.90;
    fast.hand = [vec3(0.13, 0.41, 0.08), vec3(-0.13, 0.41, 0.08)];
    fast.foot = [vec3(0.07, 0.70 + 0.03 * (a * 2.0).sin(), -0.78), vec3(-0.07, 0.70 - 0.03 * (a * 2.0).sin(), -0.78)];
    fast.toe = [1.5; 2];
    let mut q = hover.lerp(&fast, ease(1.5, 8.0, p.speed()));
    // Jeder Abschlag hebt den Körper
    q.hip.y -= 0.05 * crate::bird::effort(p) * (p.anim * BEATS * TAU - 0.6).cos();
    q
}

/// Am Fallschirm: Hände an den Gurten, Beine baumeln.
fn dangling(p: &Player) -> Pose {
    let a = p.anim * 2.2;
    let mut q = Pose::STAND;
    q.hip.y = 0.08;
    q.pelvis.x = 0.08 * a.sin();
    q.head.x = 0.12;
    q.hand = [vec3(0.17, 0.36, 0.06), vec3(-0.17, 0.36, 0.06)];
    q.foot = [vec3(0.11, 0.12 + 0.03 * a.sin(), 0.10 * a.sin()), vec3(-0.11, 0.09, 0.10 * (a + 0.9).sin())];
    q.toe = [0.8; 2];
    q
}

/// Dose ansetzen, Kopf in den Nacken, austrinken.
fn drinking(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let up = ease(0.08, 0.30, t) * (1.0 - ease(0.84, 1.0, t));
    let tip = ease(0.25, 0.60, t) * (1.0 - ease(0.84, 0.95, t));
    p.chest.x = -0.16 * tip;
    p.head.x = -0.42 * tip;
    p.foot = [vec3(0.13, 0.0, 0.08), vec3(-0.14, 0.0, -0.06)];
    p.hand[1] = p.hand[1].lerp(vec3(-0.07, 0.20 + 0.05 * tip, 0.27), up);
    p.shaft = vec3(0.0, 1.0 - 1.3 * tip, -tip).normalize_or(Vec3::Y);
    p.edge = Vec3::X;
    p
}

/// Am Steuer sitzen; `k` ist der Lenkeinschlag nach rechts.
fn driving(k: f32) -> Pose {
    let mut p = Pose::STAND;
    p.hip = vec3(0.0, -0.33, -0.22);
    p.pelvis = vec3(-0.16, 0.0, 0.0);
    p.chest = vec3(0.10, -0.10 * k, -0.08 * k);
    p.head = vec3(0.04, -0.35 * k, 0.0);
    p.hand = [vec3(0.17, -0.20 + 0.10 * k, 0.34), vec3(-0.17, -0.20 - 0.10 * k, 0.34)];
    p.foot = [vec3(0.13, 0.03, 0.30), vec3(-0.13, 0.03, 0.30)];
    p.toe = [-0.35; 2];
    p
}

/// Bogen nach vorn gestreckt, die andere Hand zieht die Sehne zum Kinn.
fn drawing(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.0, 1.0, t);
    p.pelvis.y = 0.25;
    p.chest = vec3(0.0, 0.20, 0.0);
    p.head.y = -0.35;
    p.foot = [vec3(0.14, 0.0, -0.12), vec3(-0.13, 0.0, 0.14)];
    p.hand[1] = vec3(-0.08, 0.10, 0.38);
    p.hand[0] = vec3(0.04, 0.10, 0.34).lerp(vec3(0.12, 0.12, 0.06), k);
    if t < 0.0 {
        p.hand[0] = vec3(0.24, 0.14, -0.02);
    }
    p
}

/// Die Stange in die Krone strecken und ruckeln, bis das Obst fällt.
fn reaching(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.0, 0.18, t) * (1.0 - ease(0.88, 1.0, t));
    let tug = (t * 7.0 * TAU).sin() * ease(0.25, 0.35, t) * (1.0 - ease(0.62, 0.70, t));
    p.chest.x = -0.12 * k;
    p.head.x = -0.50 * k;
    p.foot = [vec3(0.13, 0.0, 0.12), vec3(-0.14, 0.0, -0.08)];
    p.hand[1] = vec3(-0.06, 0.16 + 0.03 * tug, 0.30);
    p.shaft = vec3(0.04, 0.92, 0.34 + 0.05 * tug);
    p.edge = Vec3::Z;
    p.grip(-0.26);
    Pose::STAND.lerp(&p, k)
}

/// Kescher: ausholen, ins Wasser tauchen, mit Schwung nach oben holen und zeigen.
fn scooping(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.0, 0.12, t) * (1.0 - ease(0.92, 1.0, t));
    let (down, up) = (ease(0.12, 0.32, t), ease(0.38, 0.62, t));
    let dip = down * (1.0 - up);
    p.pelvis.x = 0.45 * dip;
    p.chest.x = 0.10 + 0.30 * dip - 0.15 * up;
    p.knee = 0.3;
    p.hip = vec3(0.0, -0.10 * dip, 0.0);
    p.foot = [vec3(0.17, 0.0, 0.20), vec3(-0.17, 0.0, -0.14)];
    p.hand[1] = vec3(-0.06, 0.06 - 0.06 * dip + 0.06 * up, 0.32);
    p.shaft = vec3(0.0, mix(mix(0.75, -0.30, down), 0.42, up), 0.90);
    p.edge = Vec3::Y;
    p.grip(-0.26);
    Pose::STAND.lerp(&p, k)
}

/// Mit beiden Händen ziehen, im Takt zurückgelehnt.
fn tugging(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = 0.5 - 0.5 * (t * 9.0).cos();
    p.hip = vec3(0.0, -0.12, -0.08 - 0.06 * k);
    p.pelvis.x = 0.10 - 0.22 * k;
    p.chest.x = 0.16 - 0.24 * k;
    p.chest.y = 0.10 * (t * 4.5).sin();
    p.foot = [vec3(0.17, 0.0, 0.22), vec3(-0.17, 0.0, -0.14)];
    p.knee = 0.4;
    p.hand = [vec3(0.05, -0.02 + 0.04 * k, 0.46 - 0.20 * k), vec3(-0.06, -0.08 + 0.04 * k, 0.40 - 0.20 * k)];
    p
}

/// Am Seil: zurückgelehnt, Füße an der Wand, eine Hand oben, eine an der Hüfte.
fn abseiling(p: &Player) -> Pose {
    let mut q = Pose::STAND;
    let a = p.anim * 4.4;
    q.hip = vec3(0.0, -0.04, -0.10);
    q.pelvis.x = -0.34;
    q.chest.x = 0.10;
    q.head.x = 0.16;
    q.hand = [vec3(0.05, 0.34 + 0.04 * a.sin(), 0.26), vec3(-0.10, -0.14, 0.20)];
    for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
        let w = (a + i as f32 * std::f32::consts::PI).sin();
        q.foot[i] = vec3(0.13 * s, 0.24 + 0.10 * w, 0.32 - 0.05 * w.max(0.0));
    }
    q.toe = [-0.7; 2];
    q.knee = 0.3;
    // Beim Einstieg greift die obere Hand noch tief an der Kante
    if let Some(crate::park::Tour::Rope(h)) = p.tour {
        q.hand[0].y -= 0.72 * h.reach();
        q.hand[1].y -= 0.20 * h.reach();
    }
    // Abgestoßen: Beine gestreckt voraus, bereit zum Landen; am schrägen Seil neigt sich der Körper
    let k = p.steer;
    q.pelvis.x -= 0.22 * k;
    q.foot[0] = q.foot[0].lerp(vec3(0.15, 0.34, 0.46), k);
    q.foot[1] = q.foot[1].lerp(vec3(-0.15, 0.26, 0.42), k);
    q.pelvis.z = p.wobble;
    q
}

/// Im Sprung beide Arme nach den Kirschen strecken.
fn grabbing(legs: Pose) -> Pose {
    let mut p = legs;
    p.chest = vec3(-0.10, 0.0, 0.0);
    p.head = vec3(-0.45, 0.0, 0.0);
    p.hand = [vec3(0.15, 0.44, 0.14), vec3(-0.13, 0.48, 0.16)];
    p
}

/// Kirschen zum Mund führen, auch in der Luft und im Lauf.
fn munching(t: f32, legs: Pose) -> Pose {
    let mut p = legs;
    let k = ease(0.0, 0.25, t) * (1.0 - ease(0.80, 1.0, t));
    p.hand[1] = p.hand[1].lerp(vec3(-0.07, 0.20, 0.27), k);
    p.head = p.head.lerp(vec3(0.05 * (t * 40.0).sin(), 0.0, 0.0), k);
    p
}

/// Kern spucken: weit zurücklehnen, dann den Kopf nach vorn schnellen lassen.
fn spitting(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let (back, out) = if t < 0.0 { (0.0, 1.0 - ease(0.3, 1.0, -t)) } else { (ease(0.0, 1.0, t), 0.0) };
    p.pelvis.x = -0.10 * back + 0.10 * out;
    p.chest.x = -0.26 * back + 0.30 * out;
    p.head.x = -0.34 * back + 0.12 * out;
    p.foot = [vec3(0.14, 0.0, 0.14), vec3(-0.14, 0.0, -0.12)];
    p.hand = [vec3(0.26, -0.28, -0.05 - 0.08 * back), vec3(-0.26, -0.28, -0.05 - 0.08 * back)];
    p
}

/// Schilf abschneiden, dann vor der Brust schnitzen.
/// Links der Meißel am Stein, rechts schlägt der Hammer darauf.
fn chiselling(t: f32) -> Pose {
    let mut up = Pose::STAND;
    up.hip = vec3(0.0, -0.05, 0.02);
    up.foot = [vec3(0.14, 0.0, 0.14), vec3(-0.15, 0.0, -0.12)];
    up.chest = vec3(0.10, -0.25, 0.0);
    up.head.x = 0.12;
    up.hand[0] = vec3(0.08, 0.02, 0.40);
    up.hand[1] = vec3(-0.30, 0.20, 0.10);
    up.shaft = vec3(0.0, 0.90, -0.30);
    up.edge = vec3(0.35, 0.30, 0.90);
    let mut down = up;
    down.chest = vec3(0.16, 0.10, 0.0);
    down.hand[1] = vec3(-0.06, 0.03, 0.26);
    down.shaft = vec3(0.10, 0.75, 0.40);
    down.edge = vec3(0.20, -0.45, 0.85);
    keys(&[(0.0, up.lerp(&down, 0.4)), (0.35, up), (0.55, down), (0.68, down), (1.0, up.lerp(&down, 0.4))], t)
}

fn carving(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.05, 0.18, t) * (1.0 - ease(0.94, 1.0, t));
    let whittle = 0.05 * (t * 60.0).sin();
    p.chest.x = 0.12 * k;
    p.head.x = 0.35 * k;
    p.hand[0] = p.hand[0].lerp(vec3(0.07, -0.08, 0.30), k);
    p.hand[1] = p.hand[1].lerp(vec3(-0.08, -0.03 + whittle, 0.28 + whittle), k);
    p.shaft = vec3(0.5, 0.5, 0.6);
    p.edge = Vec3::Z;
    if t < 0.40 { picking(t).lerp(&p, ease(0.32, 0.40, t)) } else { p }
}

/// Flöte am Mund, wiegt sich im Takt.
fn fluting(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.0, 0.10, t) * (1.0 - ease(0.93, 1.0, t));
    let sway = (t * 5.0 * TAU).sin();
    p.chest = vec3(-0.04, 0.0, 0.05 * sway) * k;
    p.head = vec3(0.10, 0.0, 0.10 * sway) * k;
    p.hand[0] = p.hand[0].lerp(vec3(0.05, 0.02, 0.33), k);
    p.hand[1] = p.hand[1].lerp(vec3(-0.05, 0.14, 0.27), k);
    p.shaft = vec3(0.0, 0.86, -0.5);
    p.edge = Vec3::Z;
    p.foot = [vec3(0.12, 0.0, 0.05), vec3(-0.13, 0.0, -0.04)];
    p.toe[0] = -0.25 * k * (0.5 + 0.5 * sway);
    p
}

/// Sitzt vorgebeugt auf dem Schemel, die Hände ziehen abwechselnd.
fn milking(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let (k, pull) = crate::milk::posture(t);
    p.hip = p.hip.lerp(vec3(0.0, -0.40, -0.20), k);
    p.pelvis.x = 0.10 * k;
    p.chest.x = 0.22 * k;
    p.chest.z = 0.03 * pull;
    p.head.x = 0.12 * k;
    p.knee = 0.8 * k;
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        p.hand[i] = p.hand[i].lerp(vec3(0.08 * s, -0.17 - 0.05 * s * pull, 0.52), k);
        p.foot[i] = p.foot[i].lerp(vec3(0.22 * s, 0.0, 0.16), k);
    }
    p
}

/// Hält der Ziege die offene Hand hin.
fn feeding(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let k = ease(0.0, 0.22, t) * (1.0 - ease(0.85, 1.0, t));
    p.hip = p.hip.lerp(vec3(0.0, -0.10, -0.06), k);
    p.chest.x = 0.35 * k;
    p.hand[1] = p.hand[1].lerp(vec3(-0.10, -0.16, 0.38), k);
    p
}

/// Engel in den Blumen, auf dem Rücken: `k` breitet Arme und Beine aus.
fn angel(k: f32) -> Pose {
    let mut p = Pose::STAND;
    let a = mix(0.45, 2.45, k);
    let (x, y) = (0.15 + 0.29 * a.sin(), 0.02 - 0.34 * a.cos());
    p.hand = [vec3(x, y, -0.03), vec3(-x, y, -0.03)];
    let s = mix(0.10, 0.36, k);
    p.foot = [vec3(s, 0.07 * k, -0.03), vec3(-s, 0.07 * k, -0.03)];
    p.head.x = 0.10;
    p
}

/// Schneidersitz, Hände auf den Knien; wiegt sich leicht und staunt.
fn lotus(t: f32) -> Pose {
    let mut p = Pose::STAND;
    p.hip = vec3(0.0, -0.66, -0.10);
    p.knee = 1.0;
    p.chest = vec3(0.04, 0.0, 0.07 * (t * 1.3).sin());
    p.head = vec3(-0.12, 0.30 * (t * 0.8).sin(), 0.14 * (t * 1.1).sin());
    p.hand = [vec3(0.27, -0.34, 0.24), vec3(-0.27, -0.34, 0.24)];
    p.foot = [vec3(-0.12, 0.03, 0.22), vec3(0.12, 0.03, 0.30)];
    p.toe = [0.5; 2];
    p
}

/// Auf Ski: in der Hocke, je schneller, desto tiefer; Stöcke nach hinten.
/// Lange Schritte zur Seite, ein Bein stößt ab, das andere gleitet.
fn skating(p: &Player) -> Pose {
    let k = ease(1.0, 9.0, p.speed());
    let mut q = Pose::STAND;
    let c = (p.anim * 0.55).sin();
    q.hip = vec3(0.10 * c * k, mix(-0.05, -0.15, k), -0.04);
    q.pelvis = vec3(mix(0.06, 0.34, k), 0.18 * c * k, 0.10 * c * k);
    q.chest = vec3(0.16 * k, -0.35 * c * k, 0.0);
    q.head = vec3(-0.35 * k, 0.15 * c * k, 0.0);
    for (i, s) in [(0, 1.0), (1, -1.0)] {
        // Auf dieser Seite wird gerade abgestoßen
        let push = (-c * s).max(0.0) * k;
        q.foot[i] = vec3(s * (0.09 + 0.26 * push), 0.04 + 0.12 * (push - 0.55).max(0.0), 0.10 - 0.34 * push);
        q.toe[i] = 0.35 * push;
        q.hand[i] = vec3(s * (0.26 + 0.16 * push), -0.28 + 0.10 * push, mix(0.05, -0.22, 0.5 + 0.5 * c * s) * k + 0.05);
    }
    if p.skid {
        q.hip.y = -0.20;
        q.chest.x = -0.05;
        q.foot = [vec3(0.18, 0.04, 0.16), vec3(-0.14, 0.04, -0.06)];
        q.hand = [vec3(0.44, -0.14, 0.10), vec3(-0.44, -0.14, 0.10)];
    }
    q
}
fn skiing(p: &Player) -> Pose {
    let k = ease(3.0, 16.0, p.speed());
    let mut q = Pose::STAND;
    q.hip = vec3(0.0, mix(-0.08, -0.24, k), mix(-0.03, -0.12, k));
    q.pelvis.x = mix(0.18, 0.62, k);
    q.chest.x = mix(0.10, 0.30, k);
    q.head.x = mix(-0.15, -0.70, k);
    q.hand = [vec3(0.27, -0.20, 0.27), vec3(-0.27, -0.20, 0.27)];
    q.foot = [vec3(0.12, 0.05, 0.02), vec3(-0.12, 0.05, 0.02)];
    if p.skid {
        // Schneepflug
        q.hip.y -= 0.06;
        q.foot = [vec3(0.20, 0.05, 0.0), vec3(-0.20, 0.05, 0.0)];
    } else if p.speed() < 3.6 {
        // Mit den Stöcken anschieben
        let a = (p.anim * 2.2).sin();
        q.hand = [vec3(0.27, -0.20, 0.20 + 0.12 * a), vec3(-0.27, -0.20, 0.20 + 0.12 * a)];
    }
    q
}

/// Auf dem Surfbrett: breit und tief, Arme ausgestreckt, im Sprung angehockt; der Blick geht über die Schulter nach vorn.
fn surfing(p: &Player, hop: f32, time: f32) -> Pose {
    let up = (hop / 0.8).min(1.0);
    let mut q = Pose::STAND;
    let sway = 0.03 * (time * 3.1).sin();
    q.hip = vec3(0.04 * p.wobble, -0.24 - 0.12 * up + sway * 0.5, -0.06);
    q.pelvis = vec3(0.16, 0.0, 0.0);
    q.chest = vec3(0.22 + 0.12 * p.steer, -0.30, 0.10 * p.wobble);
    q.head = vec3(-0.10, -0.85, 0.0);
    q.hand = [vec3(0.44, 0.06 - 0.16 * p.steer + sway, 0.02), vec3(-0.44, 0.02 + 0.16 * p.steer - sway, 0.10)];
    q.foot = [vec3(0.34, 0.03, -0.02), vec3(-0.34, 0.03, 0.02)];
    q.knee = 0.6;
    q
}

/// Kopfsprung: gestreckt, beim Salto (`tuck`) eng gehockt.
fn diving(tuck: bool) -> Pose {
    let mut p = Pose::STAND;
    if tuck {
        p.pelvis.x = 0.5;
        p.chest.x = 0.6;
        p.head.x = 0.35;
        p.hand = [vec3(0.20, -0.36, 0.26), vec3(-0.20, -0.36, 0.26)];
        p.foot = [vec3(0.09, 0.40, 0.16), vec3(-0.09, 0.40, 0.16)];
        p.toe = [0.5; 2];
    } else {
        p.hand = [vec3(0.05, 0.42, 0.06), vec3(-0.05, 0.42, 0.06)];
        p.foot = [vec3(0.05, -0.02, -0.03), vec3(-0.05, -0.02, -0.03)];
        p.toe = [1.4; 2];
    }
    p
}

/// Kunststücke auf dem Trampolin: gehockt, gestreckt mit gekreuzten Armen oder gegrätscht.
fn stunting(p: &Player) -> Pose {
    let (back, twist) = p.stunt.rest();
    if twist > 0.4 {
        // Lang gestreckt dreht es sich schöner
        let mut q = diving(false);
        q.chest.x = -0.05;
        q.hand = [vec3(-0.10, -0.12, 0.20), vec3(0.10, -0.06, 0.23)];
        return q;
    }
    if back > 0.4 || p.tucked() {
        return diving(true);
    }
    if p.stunt.split {
        // Beine weit auseinander nach vorn oben, Hände an den Zehen
        let mut q = Pose::STAND;
        q.pelvis.x = 0.30;
        q.chest.x = 0.45;
        q.head.x = -0.25;
        q.hand = [vec3(0.50, 0.02, 0.30), vec3(-0.50, 0.02, 0.30)];
        q.foot = [vec3(0.66, 0.66, 0.34), vec3(-0.66, 0.66, 0.34)];
        q.toe = [-1.25; 2];
        return q;
    }
    airborne(p)
}

/// Aufrechter Schwung mit dem Golfschläger; `a` ist der Winkel des Schlägers zur Seite.
fn golf(a: f32, full: f32) -> Pose {
    let mut p = Pose::STAND;
    p.yaw = -TAU / 4.0;
    p.hip = vec3(a * 0.02 * full, -0.05, -0.04);
    p.pelvis = vec3(0.18, a * 0.14 * full, 0.0);
    p.chest = vec3(0.32, a * 0.34 * full, 0.0);
    p.head = vec3(0.10, -a * 0.36 * full, 0.0);
    p.foot = [vec3(0.18, 0.0, 0.0), vec3(-0.18, 0.05 * ease(1.0, 2.4, a), 0.0)];
    p.toe[1] = 0.8 * ease(1.0, 2.4, a);
    // Hände auf einem Kreisbogen vor dem Körper
    let r = mix(0.10, 0.36, full);
    p.hand[1] = vec3(-0.02 + a.sin() * r * 0.8, -0.34 + (1.0 - a.cos()) * r * 0.95, 0.25);
    p.shaft = vec3(a.sin(), -a.cos() * 0.88, 0.42 - 0.25 * (1.0 - a.cos()) * full);
    p.edge = vec3(a.cos(), a.sin() * 0.88, 0.0);
    p.grip(-0.07);
    p
}

fn chopping(t: f32) -> Pose {
    let mut back = Pose::STAND;
    back.hip = vec3(-0.03, -0.05, 0.0);
    back.pelvis.y = -0.35;
    back.chest = vec3(0.02, -0.75, 0.0);
    back.head.y = 0.9;
    back.foot = [vec3(0.15, 0.0, 0.14), vec3(-0.15, 0.0, -0.12)];
    back.hand[1] = vec3(-0.20, 0.18, 0.12);
    back.shaft = vec3(-0.55, 0.75, -0.35);
    back.edge = vec3(0.75, 0.3, 0.6);
    back.grip(-0.13);
    let mut hit = back;
    hit.hip = vec3(0.03, -0.10, 0.06);
    hit.pelvis = vec3(0.12, 0.25, 0.0);
    hit.chest = vec3(0.22, 0.45, 0.0);
    hit.head.y = -0.5;
    hit.foot[0] = vec3(0.15, 0.0, 0.24);
    hit.toe[1] = 0.45;
    hit.hand[1] = vec3(-0.06, -0.12, 0.34);
    hit.shaft = vec3(-0.35, 0.05, 0.94);
    hit.edge = vec3(0.94, 0.0, 0.35);
    hit.grip(-0.13);
    let ready = back.lerp(&hit, 0.35);
    keys(&[(0.0, ready), (0.34, back), (0.58, hit), (0.72, hit), (1.0, ready)], t)
}

/// Hammer von oben: weit ausholen, mit dem ganzen Körper herunterziehen.
fn hammering(t: f32) -> Pose {
    let mut up = Pose::STAND;
    up.hip = vec3(0.0, 0.01, -0.03);
    up.pelvis.x = -0.08;
    up.chest = vec3(-0.22, -0.20, 0.0);
    up.head.x = 0.15;
    up.foot = [vec3(0.15, 0.0, 0.16), vec3(-0.15, 0.03, -0.14)];
    up.toe[1] = 0.4;
    up.hand[1] = vec3(-0.07, 0.36, 0.08);
    up.shaft = vec3(0.10, 0.55, -0.83);
    up.edge = vec3(0.0, 0.83, 0.55);
    up.grip(-0.15);
    let mut down = up;
    down.hip = vec3(0.0, -0.16, 0.04);
    down.pelvis.x = 0.22;
    down.chest = vec3(0.42, 0.12, 0.0);
    down.head.x = -0.2;
    down.hand[1] = vec3(-0.04, -0.12, 0.36);
    down.shaft = vec3(0.02, 0.10, 0.99);
    down.edge = vec3(0.0, -0.99, 0.10);
    down.grip(-0.15);
    let ready = up.lerp(&down, 0.3);
    keys(&[(0.0, ready), (0.32, up), (0.54, down), (0.70, down), (1.0, ready)], t)
}

/// Kräftiger Rundschlag mit dem Baseballschläger.
fn batting(t: f32) -> Pose {
    let mut back = Pose::STAND;
    back.hip = vec3(-0.03, -0.07, 0.0);
    back.pelvis.y = -0.45;
    back.chest = vec3(0.05, -0.75, 0.0);
    back.head.y = 1.0;
    back.foot = [vec3(0.17, 0.0, 0.14), vec3(-0.17, 0.0, -0.14)];
    back.hand[1] = vec3(-0.18, 0.12, 0.14);
    back.shaft = vec3(-0.35, 0.90, -0.25);
    back.grip(-0.09);
    let mut hit = back;
    hit.hip = vec3(0.03, -0.09, 0.05);
    hit.pelvis.y = 0.30;
    hit.chest = vec3(0.12, 0.45, 0.0);
    hit.head.y = -0.6;
    hit.toe[1] = 0.5;
    hit.hand[1] = vec3(-0.02, -0.12, 0.36);
    hit.shaft = vec3(-0.30, 0.0, 0.95);
    hit.grip(-0.09);
    let mut out = hit;
    out.pelvis.y = 0.45;
    out.chest.y = 0.85;
    out.head.y = -1.0;
    out.hand[1] = vec3(0.10, 0.02, 0.30);
    out.shaft = vec3(0.80, 0.25, 0.35);
    out.grip(-0.09);
    keys(&[(0.0, back), (0.30, back), (0.54, hit), (0.72, out), (1.0, back)], t)
}

fn sawing(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let s = (t * 2.0 * TAU).cos();
    p.hip = vec3(0.0, -0.27, -0.06);
    p.pelvis.x = 0.42;
    p.chest = vec3(0.52, 0.12 * s, 0.0);
    p.head.x = -0.15;
    p.foot = [vec3(0.15, 0.0, 0.16), vec3(-0.14, 0.02, -0.14)];
    p.toe[1] = 0.5;
    p.hand = [vec3(0.18, -0.30, 0.26), vec3(-0.12, -0.26, 0.20 - 0.13 * s)];
    p.shaft = vec3(0.12, 0.10, 0.98);
    p.edge = vec3(0.0, -0.98, 0.10);
    p
}

/// Arm ausgestreckt, malt mit großen Bewegungen.
fn spraying(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let a = t * 2.5 * TAU;
    let on = ease(0.0, 0.15, t) * (1.0 - ease(0.88, 1.0, t));
    p.pelvis.x = 0.04;
    p.chest = vec3(0.05, 0.25 * on + 0.15 * a.sin() * on, 0.0);
    p.foot = [vec3(0.13, 0.0, 0.10), vec3(-0.14, 0.0, -0.08)];
    p.hand[1] = p.hand[1].lerp(vec3(-0.08 + 0.17 * a.sin(), 0.06 + 0.13 * (a * 0.5).cos(), 0.38), on);
    p.shaft = Vec3::Y;
    p.edge = Vec3::Z;
    p
}

/// Beide Hände wühlen im Laub.
fn rummaging(t: f32) -> Pose {
    let mut p = Pose::STAND;
    let a = t * 4.0 * TAU;
    let mut in_ = p;
    in_.hip = vec3(0.0, -0.20, -0.08);
    in_.pelvis.x = 0.40;
    in_.chest = vec3(0.45, 0.20 * a.sin(), 0.0);
    in_.head = vec3(-0.1, 0.2 * (a * 0.5).sin(), 0.0);
    in_.foot = [vec3(0.14, 0.0, 0.12), vec3(-0.14, 0.02, -0.10)];
    in_.hand = [vec3(0.16 + 0.10 * a.sin(), -0.16 + 0.08 * a.cos(), 0.34), vec3(-0.16 + 0.10 * a.sin(), -0.16 - 0.08 * a.cos(), 0.34)];
    p = p.lerp(&in_, ease(0.0, 0.15, t) * (1.0 - ease(0.80, 1.0, t)));
    p
}

/// Nur Oberkörper: zielen und Rückstoß.
fn shooting(t: f32, legs: Pose) -> Pose {
    let mut p = legs;
    let kick = 1.0 - ease(0.0, 0.5, t);
    p.chest = vec3(0.02 - 0.05 * kick, 0.0, 0.0);
    p.pelvis.y *= 0.4;
    p.head = vec3(0.0, 0.0, 0.0);
    p.hand = [vec3(0.03, -0.08, 0.36 - 0.05 * kick), vec3(-0.06, 0.0 + 0.05 * kick, 0.40 - 0.07 * kick)];
    p
}

fn digging(t: f32) -> Pose {
    let mut lift = Pose::STAND;
    lift.hip = vec3(0.0, -0.03, 0.0);
    lift.pelvis.x = 0.10;
    lift.chest = vec3(0.18, -0.10, 0.0);
    lift.foot = [vec3(0.13, 0.0, 0.10), vec3(-0.14, 0.0, -0.08)];
    lift.hand[1] = vec3(-0.08, -0.14, 0.33);
    lift.shaft = vec3(0.04, -0.93, 0.36);
    lift.edge = vec3(0.0, 0.36, 0.93);
    let mut stab = lift;
    stab.hip.y = -0.12;
    stab.pelvis.x = 0.28;
    stab.chest = vec3(0.48, 0.0, 0.0);
    stab.head.x = 0.1;
    stab.hand[1] = vec3(-0.06, -0.30, 0.28);
    stab.shaft = vec3(0.02, -0.80, 0.60);
    let mut lever = stab;
    lever.hip.y = -0.16;
    lever.hand[1] = vec3(-0.10, -0.28, 0.31);
    lever.shaft = vec3(-0.05, -0.25, 0.97);
    lever.edge = vec3(0.0, 0.97, 0.25);
    // Erde schwungvoll zur Seite werfen
    let mut fling = lift;
    fling.pelvis.y = -0.40;
    fling.chest = vec3(0.02, -0.65, 0.0);
    fling.head.y = 0.2;
    fling.toe[0] = 0.5;
    fling.hand[1] = vec3(-0.12, -0.02, 0.36);
    fling.shaft = vec3(-0.25, 0.35, 0.90);
    fling.edge = vec3(0.0, 0.93, -0.35);
    let mut k = [(0.0, lift), (0.18, lift), (0.375, stab), (0.54, lever), (0.70, fling), (1.0, lift)];
    for (_, p) in &mut k {
        p.grip(-0.24);
    }
    keys(&k, t)
}

fn picking(t: f32) -> Pose {
    let mut down = Pose::STAND;
    down.hip = vec3(0.0, -0.27, -0.10);
    down.pelvis.x = 0.45;
    down.chest = vec3(0.55, 0.15, 0.0);
    down.head.x = -0.15;
    down.hand = [vec3(0.22, -0.22, 0.20), vec3(-0.10, -0.32, 0.26)];
    down.foot = [vec3(0.13, 0.0, 0.12), vec3(-0.13, 0.03, -0.14)];
    down.toe[1] = 0.6;
    let mut show = Pose::STAND;
    show.hand[1] = vec3(-0.16, 0.16, 0.34);
    show.head = vec3(-0.2, -0.25, 0.0);
    keys(&[(0.0, Pose::STAND), (0.34, down), (0.56, down), (0.80, show), (1.0, show)], t)
}

/// Nur Oberkörper: der Unterkörper rennt oder springt weiter.
fn stone(t: f32, legs: Pose) -> Pose {
    let mut wind = legs;
    wind.chest = vec3(-0.12, -0.85, 0.0);
    wind.head.y = 0.75;
    wind.hand = [vec3(0.30, 0.02, 0.26), vec3(-0.32, 0.20, -0.16)];
    let mut whip = legs;
    whip.chest = vec3(0.38, 0.60, 0.0);
    whip.head = vec3(-0.25, -0.5, 0.0);
    whip.hand = [vec3(0.30, -0.18, -0.16), vec3(-0.12, 0.20, 0.38)];
    let mut end = whip;
    end.hand[1] = vec3(0.08, -0.26, 0.30);
    end.chest = vec3(0.42, 0.55, 0.0);
    keys(&[(0.0, legs), (0.28, wind), (0.40, wind), (0.54, whip), (0.74, end), (1.0, legs)], t)
}

fn throwing(t: f32) -> Pose {
    let mut set = Pose::STAND;
    set.hip.y = -0.13;
    set.pelvis.x = 0.10;
    set.hand = [vec3(0.13, 0.26, 0.26), vec3(-0.13, 0.26, 0.24)];
    set.head.x = -0.3;
    set.foot = [vec3(0.13, 0.0, 0.05), vec3(-0.13, 0.0, -0.04)];
    let mut out = Pose::STAND;
    out.hip.y = 0.03;
    out.chest.x = -0.05;
    out.head.x = -0.35;
    out.hand = [vec3(0.12, 0.36, 0.18), vec3(-0.10, 0.36, 0.24)];
    out.foot = [vec3(0.12, 0.05, 0.03), vec3(-0.12, 0.05, -0.02)];
    out.toe = [0.7; 2];
    keys(&[(0.0, Pose::STAND), (0.35, set), (0.5, set), (0.62, out), (0.9, out), (1.0, Pose::STAND)], t)
}

/// Gewünschte Haltung für den Zustand der Spielfigur.
pub fn target(p: &Player, carry: bool, time: f32) -> Pose {
    let speed = p.speed();
    let ground = || {
        let mut q = if speed > 0.3 {
            let a = ease(1.5, RUN * 0.75, speed);
            stride((p.anim / mix(1.5, 4.0, a)).rem_euclid(1.0), a)
        } else {
            let b = (time * 2.2).sin();
            let mut q = Pose::STAND;
            q.hip.y = -0.018 + 0.006 * b;
            q.chest.x = 0.02 - 0.015 * b;
            q.hand = [vec3(0.275, -0.372 + 0.008 * b, 0.03), vec3(-0.275, -0.372 + 0.008 * b, 0.03)];
            q.head.y = 0.25 * (time * 0.6).sin().powi(5);
            q
        };
        if p.skid {
            // Bremsen: Oberkörper zurück, Füße voraus
            q.pelvis.x = -0.25;
            q.hip.y = -0.16;
            q.foot = [vec3(0.13, 0.0, 0.34), vec3(-0.13, 0.0, 0.16)];
            q.toe = [-0.35, -0.2];
        }
        if carry {
            if speed > 0.5 {
                let hop = (p.anim * if speed > 5.0 { 1.0 } else { 1.7 }).sin().abs();
                q.hand[1] = vec3(-0.27, -0.36 + 0.22 * hop, 0.26);
            } else {
                q.hand = [vec3(0.17, -0.20, 0.28), vec3(-0.17, -0.20, 0.28)];
            }
        }
        q
    };
    if p.carpet {
        // Im Schneidersitz auf dem Teppich, die Hände auf den Knien
        let mut q = lotus(time);
        q.head.z *= 0.3;
        return q;
    }
    let legs = || match p.state {
        State::Air if p.flow.leap => leaping(p),
        State::Air => airborne(p),
        State::Fly => flying(p),
        State::Chute => dangling(p),
        State::Slide => skiing(p),
        _ => ground(),
    };
    if p.flow.tucked() && p.gesture == Gesture::None {
        return diving(true);
    }
    match p.state {
        State::Mantle => return mantling(p.anim / MANTLE),
        State::Climb if p.hanging => {
            let mut q = mantling(0.0);
            q.foot[0].z += 0.05 * (time * 2.0).sin();
            q.foot[1].z -= 0.05 * (time * 2.0).sin();
            return q;
        }
        State::Climb => return climbing(p),
        State::Swim if matches!(p.gesture, Gesture::Spear(_)) => {
            let mut q = swimming(p);
            q.hand[1] = vec3(-0.15, 0.20, 0.30);
            return q;
        }
        State::Swim if p.roll < 0.9 => return swimming(p),
        State::Swim => return diving(false),
        State::Drive if matches!(p.gesture, Gesture::Angle(_)) => {
            let mut q = driving(0.0);
            let Gesture::Angle(t) = p.gesture else { return q };
            // Ausholen, auswerfen, dann ruhig halten
            let back = ease(0.0, 0.35, t) * (1.0 - ease(0.45, 0.70, t));
            q.hand = [vec3(0.12, -0.14, 0.32), vec3(-0.10, -0.06 + 0.22 * back, 0.34 - 0.12 * back)];
            q.shaft = vec3(0.0, 0.75, 0.66 - 1.3 * back).normalize();
            q.edge = Vec3::X;
            return q;
        }
        State::Drive => return driving(p.steer),
        State::Slide if p.board == Some(Board::Sled) => {
            let mut q = driving(0.0);
            q.chest.x = if p.skid { -0.30 } else { 0.10 };
            q.hand = [vec3(0.12, -0.24, 0.33), vec3(-0.12, -0.24, 0.33)];
            return q;
        }
        State::Slide => return skiing(p),
        State::Ground if matches!(p.gesture, Gesture::Angle(_)) => {
            // Hockt am Eisloch
            let mut q = driving(0.0);
            q.hip = vec3(0.0, -0.40, -0.12);
            q.hand = [vec3(0.12, -0.14, 0.32), vec3(-0.10, -0.06, 0.34)];
            q.shaft = vec3(0.0, 0.75, 0.66).normalize();
            q.edge = Vec3::X;
            return q;
        }
        State::Ground if p.skates && p.gesture == Gesture::None && p.kick_t <= 0.0 && speed > 0.5 => return skating(p),
        State::Lift => {
            let mut q = driving(0.0);
            q.hand = [vec3(0.13, -0.33, 0.22), vec3(-0.13, -0.33, 0.22)];
            q.foot = [vec3(0.11, 0.0, 0.18 + 0.04 * (time * 2.1).sin()), vec3(-0.11, 0.0, 0.18 - 0.04 * (time * 2.1).sin())];
            q.head.y = 0.45 * (time * 0.7).sin();
            return q;
        }
        State::Cow => {
            let mut q = driving(0.0);
            let sway = 0.04 * (time * 5.0).sin() * (p.speed() / 8.0).min(1.0);
            q.chest.x = 0.10 + sway;
            q.hand = [vec3(0.12, -0.24, 0.32), vec3(-0.12, -0.24, 0.32)];
            q.foot = [vec3(0.46, 0.02 + sway, -0.02), vec3(-0.46, 0.02 + sway, -0.02)];
            return q;
        }
        State::Chute | State::Zip => return dangling(p),
        State::Tour if matches!(p.tour, Some(crate::park::Tour::Bungee(_))) => {
            // Kopfüber, die Arme weit ausgebreitet
            let mut q = diving(false);
            let k = 0.05 * (time * 3.0).sin();
            q.hand = [vec3(0.42, 0.16 + k, 0.10), vec3(-0.42, 0.16 - k, 0.10)];
            return q;
        }
        State::Tour if matches!(p.tour, Some(crate::park::Tour::Rope(_))) => return abseiling(p),
        State::Tour if matches!(p.tour, Some(crate::park::Tour::Sub(_))) => return driving(p.steer),
        State::Tour if let Some(crate::park::Tour::Range(q)) = p.tour => {
            // Kolben an der Schulter, die linke Hand stützt den Lauf; der Schuss stößt zurück
            let kick = ease(0.35, 0.55, q.cool);
            let mut n = Pose::STAND;
            n.foot = [vec3(0.14, 0.0, 0.12), vec3(-0.13, 0.0, -0.12)];
            n.chest = vec3(0.04 - 0.12 * kick - 0.25 * q.up, 0.15, 0.0);
            n.hand = [vec3(0.00, 0.13 + 0.10 * q.up, 0.40 - 0.05 * kick), vec3(-0.11, 0.08, 0.22 - 0.05 * kick)];
            return n;
        }
        State::Tour if let Some(crate::park::Tour::Surf(q)) = p.tour => return surfing(p, q.hop, time),
        State::Tour if matches!(p.tour, Some(crate::park::Tour::Bull(_))) => {
            // Eine Hand am Griff, die andere rudert in der Luft
            let mut q = driving(0.0);
            q.chest.x = 0.10 - 0.28 * p.wobble;
            q.head.x = 0.16 * p.wobble;
            q.hand = [vec3(0.05, -0.26, 0.30), vec3(-0.36 + 0.06 * (time * 7.0).cos(), 0.34 + 0.08 * (time * 9.0).sin(), 0.02)];
            q.foot = [vec3(0.44, 0.02 + 0.08 * p.wobble, 0.04), vec3(-0.44, 0.02 + 0.08 * p.wobble, 0.04)];
            return q;
        }
        State::Tour if let Some(crate::park::Tour::Raft(run)) = p.tour => {
            // Sitzt aufrecht, die Hände führen das Paddel
            let mut q = driving(0.0);
            (q.pelvis, q.chest) = (Vec3::ZERO, Vec3::ZERO);
            let hub = CHEST + q.hip - Vec3::Z * MIDDLE;
            // Das Handgelenk bleibt ein Stück hinter dem Schaft
            q.hand = run.grips().map(|g| g / SMALL - hub - vec3(0.0, 0.03, 0.06));
            return q;
        }
        State::Tour => {
            // Sitzt zurückgelehnt, Arme hoch
            let mut q = driving(0.0);
            q.pelvis.x = -0.45;
            q.foot = [vec3(0.10, 0.10, 0.42), vec3(-0.10, 0.10, 0.42)];
            q.hand = [vec3(0.30, 0.30 + 0.05 * (time * 9.0).sin(), 0.12), vec3(-0.30, 0.30 - 0.05 * (time * 8.0).sin(), 0.12)];
            return q;
        }
        State::Fly if p.gesture == Gesture::None => return flying(p),
        State::Air if p.bounce && (p.stunt.split || p.stunt.rb > 0.3 || p.stunt.rt > 0.0) => return stunting(p),
        State::Air if p.roll > 0.3 => return diving(p.tucked()),
        _ => {}
    }
    match p.gesture {
        Gesture::Putt(t) => return golf(if t < 0.5 { -t } else { mix(-0.4, 0.6, ease(0.5, 0.66, t)) }, 0.0),
        Gesture::Drive(t) => return golf(if t < 0.5 { -0.3 - 4.8 * t } else { mix(-2.5, 2.6, ease(0.48, 0.78, t)) }, 1.0),
        Gesture::Throw(t) => return throwing(t),
        Gesture::Chop(t) => return chopping(t),
        Gesture::Dig(t) => return digging(t),
        Gesture::Pick(t) | Gesture::Light(t) => return picking(t),
        Gesture::Stone(t) => return stone(t, legs()),
        Gesture::Hammer(t) => return hammering(t),
        Gesture::Bat(t) => return batting(t),
        Gesture::Saw(t) => return sawing(t),
        Gesture::Spray(t) => return spraying(t),
        Gesture::Search(t) => return rummaging(t),
        Gesture::Shoot(t) => return shooting(t, legs()),
        Gesture::Fling(t) | Gesture::Muck(t) | Gesture::Lob(t) | Gesture::Pie(t, _) | Gesture::Toss(t) | Gesture::Strew(t) => return stone(t, legs()),
        Gesture::Sling(t) => return drawing(t),
        Gesture::Bomb(t) => return stone(0.42 * t, legs()),
        Gesture::Nibble(t) => return if t < 0.45 { picking((t / 0.45).min(1.0)) } else { drinking((t - 0.45) / 0.55) },
        Gesture::Lotus(t) => return lotus(t),
        Gesture::Craft(t) => return carving(0.42 + 0.58 * t),
        Gesture::Harvest(t) => return reaching(t),
        Gesture::Scoop(t, _) => return scooping(t),
        Gesture::Click(t) | Gesture::Coin(t) | Gesture::Walkman(t) => return shooting(t, legs()),
        Gesture::Drink(t) | Gesture::Eat(t) | Gesture::Snack(t) => return drinking(t),
        Gesture::Peel(t, _) => return if t < 0.40 { carving(0.5 + t) } else { drinking((t - 0.40) / 0.60) },
        Gesture::Work(t) => return picking(t),
        Gesture::Angel(k) => return angel(k),
        Gesture::Carve(t) => return carving(t),
        Gesture::Chisel(t) => return chiselling(t),
        Gesture::Bow(t) => return drawing(t),
        Gesture::Hack(t) => return chopping(t),
        Gesture::Flute(t) => return fluting(t),
        Gesture::Feed(t) | Gesture::Water(t) => return feeding(t),
        Gesture::Milk(t) => return milking(t),
        Gesture::Grab => return grabbing(legs()),
        Gesture::Munch(t) => return munching(t, legs()),
        Gesture::Spit(t) => return spitting(t),
        Gesture::Tug(t) => return tugging(t),
        Gesture::Cone(t, _) => {
            // Hält das Eis vor den Mund und schleckt
            let mut q = drinking(0.24);
            q.head.x = 0.10 + 0.10 * (t * 60.0).sin();
            return q;
        }
        Gesture::Spear(_) | Gesture::Angle(_) => {}
        Gesture::None => {}
    }
    if p.kick_t > 0.0 {
        let t = 1.0 - p.kick_t / 0.34;
        let mut q = legs();
        q.foot[0] = vec3(0.10, 0.0, -0.02);
        q.toe[0] = 0.1;
        let k = ease(0.0, 0.5, t);
        q.foot[1] = vec3(-0.09, mix(0.16, 0.05, (k * 2.0).min(1.0)) + 0.34 * ease(0.5, 1.0, k), mix(-0.36, 0.46, k));
        q.toe[1] = mix(1.0, 0.35, k);
        q.hip.y = -0.04;
        q.pelvis = vec3(-0.12, mix(-0.35, 0.40, k), 0.0);
        q.chest = vec3(0.12, mix(0.40, -0.55, k), 0.0);
        q.hand = [vec3(0.32, -0.02, mix(-0.16, 0.24, k)), vec3(-0.36, -0.08, mix(0.20, -0.20, k))];
        return q;
    }
    if p.state == State::Ground && p.land_t > 0.0 {
        // Landung federt tief in die Knie, im Lauf weniger
        let mut q = legs();
        let k = 1.0 - 0.6 * ease(3.0, RUN, speed);
        q.hip.y = -0.26 * k - 0.05;
        q.pelvis.x += 0.25 * k;
        q.chest.x += 0.30 * k;
        q.hand = [vec3(0.36, -0.22, 0.14), vec3(-0.36, -0.22, 0.14)];
        return q;
    }
    if p.state == State::Ground && p.push_t > 0.0 {
        let mut q = stride((p.anim / 1.3).rem_euclid(1.0), 0.15);
        q.hip = vec3(0.0, -0.13, -0.10);
        q.pelvis = vec3(0.35, 0.0, 0.0);
        q.chest = vec3(0.18, 0.0, 0.0);
        q.head.x = -0.35;
        q.hand = [vec3(0.17, -0.04, 0.35), vec3(-0.17, -0.04, 0.35)];
        for f in &mut q.foot {
            f.z -= 0.16;
        }
        return q;
    }
    legs()
}

fn turn(e: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, e.y, e.x, e.z)
}

/// Achsenkreuz aus Richtung und Knickrichtung.
fn frame(dir: Vec3, hint: Vec3) -> Mat3 {
    let h = (hint - dir * hint.dot(dir)).normalize_or(dir.any_orthonormal_vector());
    Mat3::from_cols(dir, h, dir.cross(h))
}

/// In der Hand gehaltener Gegenstand, Matrix relativ zur Kamera.
pub struct Held {
    pub item: Item,
    pub at: Mat4,
}

pub struct Hero {
    joints: Vec<Joint>,
    points: Vec<Point>,
    pub index: Vec<u32>,
    now: Pose,
    last: f32,
}

/// Fertig gestellter Körper: je Punkt Lage, Normale, uv.
pub type Skin = Vec<(Vec3, Vec3, Vec2)>;

impl Hero {
    pub fn load() -> Self {
        let raw: &[u8] = include_bytes!("../assets/hero.bin");
        let floats = |b: &[u8]| -> Vec<f32> { b.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect() };
        let (wet, air) = (floats(include_bytes!("../assets/swim.bin")), floats(include_bytes!("../assets/pilot.bin")));
        let warm = floats(include_bytes!("../assets/winter.bin"));
        let pair = |f: &[f32], k: usize| (Vec3::from_slice(&f[k * 6..]), Vec3::from_slice(&f[k * 6 + 3..]));
        let word = |k: usize| u32::from_le_bytes([raw[k], raw[k + 1], raw[k + 2], raw[k + 3]]);
        let num = |k: usize| f32::from_bits(word(k));
        let v3 = |k: usize| vec3(num(k), num(k + 4), num(k + 8));
        let (points, index, joints) = (word(0) as usize, word(4) as usize, word(8) as usize);
        let (a, b) = (12, 12 + joints * 16);
        let c = b + points * 52;
        assert_eq!(raw.len(), c + index * 4, "assets/hero.bin ist beschädigt");
        assert_eq!(wet.len(), points * 6, "assets/swim.bin passt nicht zu hero.bin");
        assert_eq!(air.len(), points * 6, "assets/pilot.bin passt nicht zu hero.bin");
        assert_eq!(warm.len(), points * 6, "assets/winter.bin passt nicht zu hero.bin");
        Hero {
            joints: (0..joints).map(|k| Joint { parent: usize::try_from(word(a + k * 16) as i32).ok(), rest: v3(a + k * 16 + 4) }).collect(),
            points: (0..points)
                .map(|k| {
                    let o = b + k * 52;
                    Point {
                        pos: v3(o),
                        normal: v3(o + 12),
                        swim: pair(&wet, k),
                        pilot: pair(&air, k),
                        winter: pair(&warm, k),
                        uv: vec2(num(o + 24), num(o + 28)),
                        joints: [0, 1, 2, 3].map(|q| raw[o + 32 + q] as usize),
                        weights: [0, 1, 2, 3].map(|q| num(o + 36 + q * 4)),
                    }
                })
                .collect(),
            index: (0..index).map(|k| word(c + k * 4)).collect(),
            now: Pose::STAND,
            last: f32::NAN,
        }
    }

    /// Nähert die Haltung der gewünschten an, dadurch fließen alle Bewegungen ineinander.
    pub fn update(&mut self, p: &Player, carry: bool, time: f32) {
        let want = target(p, carry, time);
        let dt = time - self.last;
        self.last = time;
        let k = if (0.0..0.5).contains(&dt) { 1.0 - (-24.0 * dt).exp() } else { 1.0 };
        self.now = self.now.lerp(&want, k);
    }

    /// Stellt jedes Gelenk: (Lage, Drehung gegenüber der Ruhehaltung).
    fn solve(&self, p: &Pose) -> Vec<(Vec3, Quat)> {
        let pelvis = turn(p.pelvis);
        let third = turn(p.chest / 3.0);
        let mut out: Vec<(Vec3, Quat)> = Vec::with_capacity(self.joints.len());
        for (k, j) in self.joints.iter().enumerate() {
            let Some(up) = j.parent else {
                out.push((j.rest + p.hip, pelvis));
                continue;
            };
            let (at, rot) = out[up];
            let pos = at + rot * (j.rest - self.joints[up].rest);
            let own = match k {
                1..=3 => rot * third,
                HEAD => rot * turn(p.head),
                _ => rot,
            };
            out.push((pos, own));
        }
        let chest = out[3];
        let hub = chest.0 + chest.1 * (CHEST - self.joints[3].rest);
        for s in 0..2 {
            let x = [1.0, -1.0][s];
            // Ellbogen nach außen, hinten und unten; bei erhobenen Armen nur nach außen
            let raise = ease(-0.2, 0.3, p.hand[s].y);
            let hint = chest.1 * vec3(x * mix(0.45, 1.0, raise), mix(-0.5, -0.35, raise), mix(-0.85, -0.25, raise));
            self.limb(&mut out, [L_ARM, R_ARM][s], hub + chest.1 * p.hand[s], hint, -Vec3::Z, None);
            let f = p.foot[s];
            let sole = Quat::from_rotation_x(p.toe[s]);
            let to = vec3(f.x, f.y + ANKLE + 0.10 * p.toe[s].max(0.0).sin(), f.z + MIDDLE + 0.02);
            self.limb(&mut out, [L_LEG, R_LEG][s], to, pelvis * vec3(x * mix(0.22, 1.0, p.knee), 0.12, mix(1.0, 0.30, p.knee)), Vec3::Z, Some(sole));
        }
        out
    }

    /// Zwei Gelenke: `first` (Schulter/Hüfte), dann Ellbogen/Knie, dann Hand/Fuß am Ziel.
    fn limb(&self, out: &mut [(Vec3, Quat)], first: usize, to: Vec3, hint: Vec3, rest_hint: Vec3, end: Option<Quat>) {
        let r = [0, 1, 2].map(|k| self.joints[first + k].rest);
        let (l1, l2) = ((r[1] - r[0]).length(), (r[2] - r[1]).length());
        let a = out[first].0;
        let d = to - a;
        let l = d.length().clamp((l1 - l2).abs() + 0.02, (l1 + l2) * 0.997);
        let d = d.normalize_or(-Vec3::Y);
        let side = (hint - d * hint.dot(d)).normalize_or(d.any_orthonormal_vector());
        let c = ((l1 * l1 + l * l - l2 * l2) / (2.0 * l1 * l)).clamp(-1.0, 1.0);
        let mid = a + d * (l1 * c) + side * (l1 * (1.0 - c * c).max(0.0).sqrt());
        let tip = a + d * l;
        let rot = |from: Vec3, now: Vec3| Quat::from_mat3(&(frame(now.normalize(), hint) * frame(from.normalize(), rest_hint).transpose()));
        out[first] = (a, rot(r[1] - r[0], mid - a));
        out[first + 1] = (mid, rot(r[2] - r[1], tip - mid));
        let last = end.unwrap_or(out[first + 1].1);
        out[first + 2] = (tip, last);
        // Finger bzw. Zehen folgen starr
        for k in first + 3..self.joints.len() {
            match self.joints[k].parent {
                Some(q) if q >= first + 2 && q < k => out[k] = (out[q].0 + out[q].1 * (self.joints[k].rest - self.joints[q].rest), last),
                _ => break,
            }
        }
    }

    /// Körper und gehaltene Gegenstände relativ zur Kamera.
    pub fn build(&self, p: &Player, eye: Vec3) -> (Skin, Vec<Held>) {
        let bones = self.solve(&self.now);
        // Figurenachsen in der Welt
        let fwd = vec3(p.face.x, 0.0, p.face.y);
        let axes = Mat3::from_cols(Vec3::Y.cross(fwd), Vec3::Y, fwd) * Mat3::from_rotation_y(self.now.yaw);
        // In Kurven und beim Antritt hineinlegen, beim Springen und Landen federn
        let lean = p.lean * 0.010;
        let axis = vec3(lean.y, 0.0, -lean.x);
        let tilt = if matches!(p.state, State::Ground | State::Slide) { axis.clamp_length_max(0.24) } else { Vec3::ZERO };
        let axes = Mat3::from_quat(Quat::from_scaled_axis(tilt)) * axes;
        let wide = 1.0 - p.squash * 0.5;
        let axes = axes * Mat3::from_diagonal(vec3(wide, 1.0 + p.squash, wide) * SMALL * p.size());
        let mut base = p.pos - eye;
        if p.state == State::Swim {
            // Sanft auf den Wellen
            base.y += 1.1 * (1.0 - p.size()) + 0.03 * p.size() * (self.last * 1.7).sin() * (p.pos.y > WATER - 1.4) as i32 as f32;
        }
        let axes = if p.carpet || matches!(p.state, State::Drive | State::Slide) || matches!(p.tour, Some(crate::park::Tour::Raft(_) | crate::park::Tour::Cart | crate::park::Tour::Surf(_) | crate::park::Tour::Bull(_))) { Mat3::from_quat(p.tilt) * axes } else { axes };
        // Salto und Kopfsprung drehen um die Körpermitte
        let flip = Mat3::from_rotation_x(p.roll - p.stunt.rb - p.lie * TAU / 4.0) * Mat3::from_rotation_y(p.spin + p.stunt.rt) * p.flow.flip();
        base.y -= 0.68 * p.lie;
        let sled = p.state == State::Slide && p.board == Some(Board::Sled);
        if sled {
            base += axes * Vec3::Y * 0.20;
        }
        let waist = vec3(0.0, 0.85, MIDDLE);
        if p.flow.low > 0.0 {
            // Beim Abrollen berührt immer der tiefste Punkt des Körpers den Boden
            let least = self.points.iter().map(|v| {
                let here = if p.pilot { v.pilot.0 } else if p.coat { v.winter.0 } else if p.suit { v.swim.0 } else { v.pos };
                let at = v.joints.into_iter().zip(v.weights).filter(|(_, w)| *w > 0.0).fold(Vec3::ZERO, |at, (j, w)| {
                    let grow = if j == HEAD { SKULL } else { 1.0 };
                    at + (bones[j].0 + bones[j].1 * (here - self.joints[j].rest) * grow) * w
                });
                (axes * (waist + flip * (at - waist) - Vec3::Z * MIDDLE)).y
            }).fold(f32::MAX, f32::min);
            base.y -= least * p.flow.low;
        }
        let place = |q: Vec3| base + axes * (waist + flip * (q - waist) - Vec3::Z * MIDDLE);
        let skin = self
            .points
            .iter()
            .map(|v| {
                let (here, normal) = if p.pilot { v.pilot } else if p.coat { v.winter } else if p.suit { v.swim } else { (v.pos, v.normal) };
                let (mut at, mut n) = (Vec3::ZERO, Vec3::ZERO);
                for (j, w) in v.joints.into_iter().zip(v.weights) {
                    if w > 0.0 {
                        let (pos, rot) = bones[j];
                        let grow = if j == HEAD { SKULL } else { 1.0 };
                        at += (pos + rot * (here - self.joints[j].rest) * grow) * w;
                        n += rot * normal * w;
                    }
                }
                (place(at), (axes * (flip * n)).normalize_or(Vec3::Y), v.uv)
            })
            .collect();

        let mut held = Vec::new();
        let (palm, turned) = bones[R_ARM + 2];
        let palm = palm + turned * vec3(-0.085, -0.01, 0.01);
        let chest = bones[3].1;
        // Was die Figur hält, schrumpft mit ihr
        let size = p.size();
        let mut hold = |item: Item, shaft: Vec3, edge: Vec3| {
            let y = (axes * (chest * shaft)).normalize_or(Vec3::Y);
            let z = axes * (chest * edge);
            let z = (z - y * z.dot(y)).normalize_or(y.any_orthonormal_vector());
            held.push(Held { item, at: Mat4::from_cols((y.cross(z) * size).extend(0.0), (y * size).extend(0.0), (z * size).extend(0.0), place(palm).extend(1.0)) });
        };
        let n = &self.now;
        if let Some(crate::park::Tour::Range(q)) = p.tour {
            // Der Lauf zeigt dorthin, wo das Kreuz steht
            let up = q.up + 0.16 * ease(0.35, 0.55, q.cool);
            hold(Item::Shotgun, chest.inverse() * vec3(0.0, up.cos(), -up.sin()), chest.inverse() * vec3(0.0, up.sin(), up.cos()));
        }
        match p.gesture {
            Gesture::Putt(_) => hold(Item::Putter, n.shaft, n.edge),
            Gesture::Drive(_) => hold(Item::Driver, n.shaft, n.edge),
            Gesture::Chop(_) => hold(Item::Axe, n.shaft, n.edge),
            Gesture::Dig(_) => hold(Item::Spade, n.shaft, n.edge),
            Gesture::Hammer(_) => hold(Item::Hammer, n.shaft, n.edge),
            Gesture::Bat(_) => hold(Item::Bat, n.shaft, n.edge),
            Gesture::Saw(_) => hold(Item::Saw, n.shaft, n.edge),
            Gesture::Spray(_) => hold(Item::Can, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Shoot(_) => hold(Item::Gun, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Fling(t) if t < 0.52 => hold(Item::Duck, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Toss(t) if t < 0.46 => hold(Item::Icicle, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Light(_) => hold(Item::Match, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Drink(t) if t < 0.92 => hold(Item::Drink, n.shaft, n.edge),
            // Der Bogen zeigt genau in Blickrichtung
            Gesture::Bow(t) => hold(if t > 0.6 { Item::BowDrawn } else { Item::Bow }, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Hack(_) => hold(Item::Machete, n.shaft, n.edge),
            Gesture::Sling(t) => hold(if t > 0.5 { Item::SlingDrawn } else { Item::Sling }, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Craft(t) => hold(if t > 0.7 { Item::Sling } else { Item::Fork }, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Harvest(_) => hold(Item::Picker, n.shaft, n.edge),
            Gesture::Scoop(_, full) => hold(if full { Item::NetFull } else { Item::Net }, n.shaft, n.edge),
            Gesture::Strew(t) if t < 0.60 => hold(Item::FeedTin, Vec3::Y, Vec3::Z),
            Gesture::Muck(t) if t < 0.52 => hold(Item::Mudball, Vec3::Y, Vec3::Z),
            Gesture::Pie(t, pie) if t < 0.52 => hold(if pie { Item::CreamPie } else { Item::ChocoKiss }, Vec3::Y, Vec3::Z),
            Gesture::Lob(t) if t < 0.52 => hold(Item::Egg, Vec3::Y, Vec3::Z),
            Gesture::Peel(t, salt) if t < 0.86 => hold(if salt && t < 0.38 { Item::Salt } else { Item::Egg }, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Bomb(_) => hold(Item::Balloon, Vec3::Y, Vec3::Z),
            Gesture::Nibble(t) if (0.25..0.88).contains(&t) => hold(Item::ShroomBit, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Munch(t) if t < 0.60 => hold(Item::Cherry, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Snack(t) if t < 0.80 => hold(Item::Apple, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Carve(_) => hold(Item::Knife, n.shaft, n.edge),
            Gesture::Chisel(_) => {
                hold(Item::Mallet, n.shaft, n.edge);
                // Der Meißel in der linken Hand zeigt schräg nach vorn auf den Stein
                let y = (axes * (chest * vec3(-0.10, 0.45, -0.85))).normalize_or(Vec3::Y);
                let x = y.any_orthonormal_vector();
                let left = bones[L_ARM + 2].0 + bones[L_ARM + 2].1 * vec3(0.085, -0.01, 0.01);
                held.push(Held { item: Item::Chisel, at: Mat4::from_cols((x * size).extend(0.0), (y * size).extend(0.0), (x.cross(y) * size).extend(0.0), place(left).extend(1.0)) });
            }
            Gesture::Flute(_) => hold(Item::Flute, n.shaft, n.edge),
            Gesture::Feed(t) if t < 0.8 => hold(Item::Salt, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Eat(t) if t < 0.80 => hold(Item::Roast, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::X),
            Gesture::Spear(_) => hold(Item::Harpoon, chest.inverse() * Vec3::Z, chest.inverse() * Vec3::Y),
            Gesture::Angle(_) => hold(Item::Rod, n.shaft, n.edge),
            Gesture::Coin(t) if t < 0.55 => hold(Item::Coin, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::X),
            Gesture::Water(t) => {
                let a = 0.95 * ease(0.12, 0.28, t) * (1.0 - ease(0.80, 0.95, t));
                hold(Item::Pot, chest.inverse() * vec3(0.0, a.cos(), a.sin()), chest.inverse() * vec3(0.0, -a.sin(), a.cos()));
            }
            Gesture::Cone(t, k) if crate::vine::treat(t, k).is_some() => hold(crate::vine::treat(t, k).unwrap(), chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Walkman(_) => hold(Item::Walkman, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Click(_) => hold(Item::Remote, chest.inverse() * Vec3::Y, chest.inverse() * Vec3::Z),
            Gesture::Stone(t) if t < 0.46 => hold(Item::Pebble, Vec3::Y, Vec3::Z),
            Gesture::Pick(t) if t > 0.5 => hold(Item::Bloom, Vec3::Y, Vec3::Z),
            _ => {}
        }
        if p.state == State::Slide {
            let m = axes * flip;
            let mut fix = |item: Item, m: Mat3, at: Vec3| held.push(Held { item, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), at.extend(1.0)) });
            if sled {
                fix(Item::Sled, m, place(vec3(0.0, -0.20, 0.12)));
            } else {
                for (s, x) in [(0, 1.0), (1, -1.0)] {
                    // Beim Pflügen zeigen die Spitzen zueinander
                    let toe = Mat3::from_rotation_y(if p.skid { -0.32 * x } else { 0.0 });
                    let f = n.foot[s];
                    fix(Item::Ski, m * toe, place(vec3(f.x, f.y - 0.045, f.z + MIDDLE + 0.10)));
                    let (hand, _) = bones[[L_ARM, R_ARM][s] + 2];
                    fix(Item::Pole, m * Mat3::from_rotation_x(mix(0.35, 1.15, ease(3.0, 14.0, p.speed()))), place(hand));
                }
            }
        }
        if p.skates {
            for leg in [L_LEG, R_LEG] {
                let (at, rot) = bones[leg + 2];
                let m = axes * flip * Mat3::from_quat(rot);
                held.push(Held { item: Item::Skate, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at + rot * vec3(0.0, -ANKLE + 0.01, 0.02)).extend(1.0)) });
            }
        }
        let head = Mat3::from_diagonal(Vec3::splat(SKULL));
        if p.girl && !p.pilot && !p.coat {
            let (at, rot) = bones[HEAD];
            for s in [0.0, TAU / 2.0] {
                let x = if s == 0.0 { 1.0 } else { -1.0 };
                // Beim Rennen hüpfen die Zöpfe
                let hop = 0.10 * (self.last * 2.3).sin() + 0.30 * (p.anim * 1.6).sin() * (p.speed() / RUN).min(1.0) - 0.10 * p.vel.y.clamp(-4.0, 4.0) * (p.state == State::Air) as i32 as f32;
                let m = axes * flip * Mat3::from_quat(rot) * head * Mat3::from_rotation_y(s) * Mat3::from_rotation_z(0.25 + hop);
                held.push(Held { item: Item::Pigtail, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at + rot * vec3(x * 0.165, 0.27, -0.03) * SKULL).extend(1.0)) });
            }
            if !p.suit {
                let (at, rot) = bones[0];
                let m = axes * flip * Mat3::from_quat(rot);
                held.push(Held { item: Item::Skirt, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at + rot * vec3(0.0, 0.02, 0.0)).extend(1.0)) });
            }
        }
        if p.coat {
            // Bommel auf der Mütze
            let (at, rot) = bones[HEAD];
            let m = axes * flip * Mat3::from_quat(rot) * head;
            held.push(Held { item: Item::Bobble, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at + rot * (vec3(0.0, 1.72, 0.04) - self.joints[HEAD].rest) * SKULL).extend(1.0)) });
        }
        if let Some(t) = p.trip.filter(|t| matches!(t.kind, Magic::Nose | Magic::Eyes)) {
            // Lange Nase oder Riesenaugen, am Kopf festgewachsen
            let (at, rot) = bones[HEAD];
            let k = t.size().max(0.02);
            let wag = Quat::from_rotation_x(0.05 * (self.last * 3.1).sin()) * Quat::from_rotation_y(0.05 * (self.last * 2.3).cos());
            let (item, spot, size, own) = if t.kind == Magic::Nose {
                (Item::Nose, NOSE, vec3(mix(0.7, 1.25, k), mix(0.7, 1.25, k), 1.35 * k), wag)
            } else {
                (Item::Eyes, EYES, Vec3::splat(k * (1.0 + 0.04 * (self.last * 5.0).sin())), Quat::IDENTITY)
            };
            let m = axes * flip * Mat3::from_quat(rot * own) * head * Mat3::from_diagonal(size);
            held.push(Held { item, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at + rot * spot * SKULL).extend(1.0)) });
        }
        if p.pilot {
            // Fliegerbrille, sitzt am Kopf
            let (at, rot) = bones[HEAD];
            let m = axes * flip * Mat3::from_quat(rot) * head;
            held.push(Held { item: Item::Goggles, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), place(at).extend(1.0)) });
        }
        if p.canopy > 0.0 {
            // Der Schirm pendelt; nach der Landung fällt er hinter der Figur zusammen
            let k = ease(0.0, 1.0, p.canopy);
            let side = Vec3::Y.cross(fwd);
            let hang = p.state == State::Chute;
            let back = if hang { 0.06 * (p.anim * 1.1).sin() } else { 1.5 * (1.0 - k) };
            let sway = if hang { 0.08 * (p.anim * 1.5).sin() } else { 0.0 };
            let rot = Mat3::from_axis_angle(side, -back) * Mat3::from_axis_angle(fwd, sway) * Mat3::from_cols(side, Vec3::Y, fwd);
            let m = rot * Mat3::from_diagonal(vec3(mix(0.12, 1.0, k), mix(0.45, 1.0, k), mix(0.12, 1.0, k)) * size);
            let at = place(bones[3].0 + vec3(0.0, 0.08, -0.06));
            held.push(Held { item: Item::Chute, at: Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), at.extend(1.0)) });
        }
        if p.state == State::Fly && !p.carpet {
            // Gestreckt nach unten, eingeklappt nach oben; in Fahrt zwischendurch gleiten
            let k = crate::bird::effort(p);
            let mut b = crate::bird::beat(p.anim * BEATS, k);
            if p.flight < 5.0 {
                // Kurz vor Schluss zittern sie
                b.hand += 0.22 * (p.anim * 41.0).sin();
            }
            // Im Schweben stehen sie schräg nach oben
            let raise = 0.55 * (1.0 - ease(1.5, 8.0, p.speed()));
            let (mid, rot) = bones[3];
            for s in [1.0, -1.0] {
                let root = place(mid + rot * vec3(s * 0.07, 0.20, -0.17));
                let m = axes * flip * Mat3::from_quat(rot) * Mat3::from_diagonal(vec3(s, 1.0, 1.0)) * Mat3::from_rotation_z(raise);
                let base = Mat4::from_cols(m.x_axis.extend(0.0), m.y_axis.extend(0.0), m.z_axis.extend(0.0), root.extend(1.0));
                let [arm, hand] = crate::bird::wing(&b, crate::bird::ARM);
                held.push(Held { item: Item::WingArm, at: base * arm });
                held.push(Held { item: Item::WingHand, at: base * hand });
            }
        }
        (skin, held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DT, Game, Pad};

    /// Beim Grätschen zeigen die Fußspitzen nach oben, im Lauf wie auf dem Trampolin.
    #[test]
    fn toes_point_up_in_the_split() {
        let mut p = Game::new(1).player;
        p.flow.split = true;
        p.stunt.split = true;
        for q in [leaping(&p), stunting(&p)] {
            for s in 0..2 {
                let toe = Quat::from_rotation_x(q.toe[s]) * Vec3::Z;
                assert!(toe.y > 0.8, "Fußspitze zeigt nach {toe}");
                assert!(q.foot[s].x.abs() > 0.5);
            }
        }
    }

    /// Arme und Beine behalten in jeder Haltung ihre Länge, Hände und Füße erreichen ihr Ziel.
    #[test]
    fn limbs_never_stretch() {
        let hero = Hero::load();
        let mut poses: Vec<(String, Pose)> = Vec::new();
        for k in 0..=20 {
            let t = k as f32 / 20.0;
            for (n, q) in [
                ("gehen", stride(t, 0.0)), ("rennen", stride(t, 1.0)), ("hochziehen", mantling(t)), ("hacken", chopping(t)),
                ("graben", digging(t)), ("pflücken", picking(t)), ("werfen", throwing(t)), ("golf", golf(-2.5 + 5.0 * t, 1.0)), ("putten", golf(t - 0.5, 0.0)),
                ("hämmern", hammering(t)), ("schlagen", batting(t)), ("sägen", sawing(t)), ("sprühen", spraying(t)), ("wühlen", rummaging(t)), ("schießen", shooting(t, stride(t, 1.0))),
                ("stein", stone(t, stride(t, 1.0))), ("fahren", driving(t * 2.0 - 1.0)), ("springen", diving(t > 0.5)), ("trinken", drinking(t)), ("engel", angel(t)), ("schnitzen", carving(t)), ("meißeln", chiselling(t)), ("flöten", fluting(t)), ("füttern", feeding(t)), ("melken", milking(t * 7.0)), ("kirschen", grabbing(stride(t, 0.0))), ("naschen", munching(t, stride(t, 1.0))), ("spucken", spitting(t * 2.0 - 1.0)), ("ziehen", tugging(t)), ("bogen", drawing(t)), ("obst", reaching(t)), ("schneidersitz", lotus(t * 9.0)),
            ] {
                poses.push((format!("{n} {t:.2}"), q));
            }
        }
        for (name, q) in &poses {
            let b = hero.solve(q);
            for first in [L_ARM, R_ARM, L_LEG, R_LEG] {
                for k in 0..2 {
                    let rest = (hero.joints[first + k + 1].rest - hero.joints[first + k].rest).length();
                    let now = (b[first + k + 1].0 - b[first + k].0).length();
                    assert!((rest - now).abs() < 0.003, "{name}: Gelenk {first}+{k} {rest} -> {now}");
                }
            }
            assert!(b.iter().all(|(p, r)| p.is_finite() && r.is_finite()), "{name}");
        }
        // Beide Hände greifen dieselbe Werkzeugachse
        for t in [0.0, 0.375, 0.55, 0.7] {
            let b = hero.solve(&digging(t));
            assert!(b[L_ARM + 2].0.distance(b[R_ARM + 2].0) < 0.42, "Spaten {t}");
        }
    }

    /// Beim Rennen und Stehen berühren die Füße den Boden, ohne einzusinken.
    #[test]
    fn feet_stay_on_the_ground() {
        let mut hero = Hero::load();
        let mut g = Game::new(3);
        let mut lows = Vec::new();
        for i in 0..240 {
            g.step(&Pad { mv: vec2(1.0, 0.0), run: i > 60, ..Default::default() });
            hero.update(&g.player, false, i as f32 * DT);
            if i % 4 == 0 && g.player.state == State::Ground {
                let (skin, _) = hero.build(&g.player, Vec3::ZERO);
                lows.push(skin.iter().map(|v| v.0.y).fold(f32::MAX, f32::min) - g.player.pos.y);
            }
        }
        let (lo, hi) = (lows.iter().copied().fold(9.0, f32::min), lows.iter().copied().fold(-9.0, f32::max));
        println!("Fußsohlen zwischen {lo:.2} und {hi:.2} m über Boden");
        assert!(lo > -0.13 && hi < 0.25);
    }
}
