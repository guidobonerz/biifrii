//! Die drei aus der Wurfbude: Köpfe im Stil der Spielfiguren mit durchgehender Haut, dazu alles, was sich
//! daran bewegt. Augen springen von Ziel zu Ziel, Lider blinzeln, der Kopf folgt träge, Hände wehren ab und wischen.

use crate::models::{Item, Model};
use crate::world::{hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Halbe Breite, Höhe und Tiefe des Kopfs
const SIZE: Vec3 = vec3(0.325, 0.43, 0.345);
const EYE: Vec2 = vec2(0.130, 0.030);
const BALL: f32 = 0.076;
const MOUTH: f32 = -0.225;
const ARM: (f32, f32) = (0.32, 0.30);
const SKIN: Vec3 = vec3(0.84, 0.58, 0.47);
const DARK: Vec3 = vec3(0.26, 0.16, 0.11);
const FAIR: Vec3 = vec3(0.40, 0.235, 0.135);

/// Was die drei unterscheidet.
struct Look {
    /// Kiefer voller (>0) oder schmaler, Kinn, Nase
    jaw: f32,
    chin: f32,
    nose: f32,
    /// Lider in Ruhe je Auge (0 offen, 1 zu), Brauenhöhe je Auge
    lids: [f32; 2],
    brows: [f32; 2],
    /// Lächeln in Ruhe, schief, Mund leicht offen
    smile: f32,
    tilt: f32,
    grin: f32,
}

const LOOKS: [Look; 3] = [
    Look { jaw: 0.30, chin: 0.030, nose: 1.0, lids: [0.28, 0.28], brows: [0.0, 0.008], smile: 0.75, tilt: 0.16, grin: 0.0 },
    Look { jaw: -0.02, chin: 0.020, nose: 1.1, lids: [0.04, 0.04], brows: [0.030, 0.030], smile: 0.35, tilt: 0.0, grin: 0.0 },
    Look { jaw: 0.10, chin: 0.040, nose: 1.15, lids: [0.10, 0.38], brows: [0.045, -0.005], smile: 1.0, tilt: -0.06, grin: 0.55 },
];

fn bump(x: f32, y: f32, at: (f32, f32), wide: (f32, f32)) -> f32 {
    let (a, b) = ((x - at.0) / wide.0, (y - at.1) / wide.1);
    (-a * a - b * b).exp()
}

/// Breite auf dieser Höhe (`v` = -1..1): unten bestimmt der Kiefer.
fn wide(l: &Look, v: f32) -> f32 {
    let low = (-v).max(0.0);
    SIZE.x * (1.0 + l.jaw * low * (1.0 - low * 0.4) - 0.10 * low * low)
}

/// Wölbungen des Gesichts: Nase, Wangen, Brauenbogen, Augenhöhlen, Lippen, Kinn.
fn relief(l: &Look, x: f32, y: f32) -> f32 {
    let a = x.abs();
    l.nose * (0.032 * bump(x, y, (0.0, 0.0), (0.034, 0.085)) + 0.062 * bump(x, y, (0.0, -0.085), (0.044, 0.040)) + 0.018 * bump(a, y, (0.045, -0.100), (0.026, 0.024)))
        + 0.022 * bump(a, y, (0.175, -0.135), (0.085, 0.075))
        + 0.014 * bump(a, y, (0.125, 0.125), (0.085, 0.030))
        - 0.018 * bump(a, y, (EYE.x, EYE.y), (0.065, 0.050))
        + 0.012 * bump(x, y, (0.0, MOUTH), (0.100, 0.050))
        + l.chin * bump(x, y, (0.0, -0.365), (0.095, 0.050))
}

/// Punkt der Haut in Richtung `p`.
fn hide(l: &Look, p: Vec3) -> Vec3 {
    let (x, y) = (p.x * wide(l, p.y), p.y * SIZE.y);
    // Hinterkopf etwas tiefer, Gesicht flacher
    let deep = if p.z > 0.0 { SIZE.z } else { SIZE.z * 1.06 };
    vec3(x, y, p.z * deep + relief(l, x, y) * smooth(0.0, 0.35, p.z))
}

/// So weit vorn liegt die Haut an der Stelle `x`, `y` des Gesichts.
fn front(l: &Look, x: f32, y: f32) -> f32 {
    let v = (y / SIZE.y).clamp(-0.95, 0.95);
    let u = (x / wide(l, v)).clamp(-0.95, 0.95);
    hide(l, vec3(u, v, (1.0 - u * u - v * v).max(0.04).sqrt())).z
}

/// Ort eines Kleckses auf dem Gesicht.
pub fn stain(who: usize, out: Vec3) -> Vec3 {
    let (x, y) = (out.x * 0.34, out.y * 0.42);
    vec3(x, y, front(&LOOKS[who], x, y) + 0.012)
}

/// Feder mit Dämpfung: folgt träge, schwingt kaum nach.
fn spring(a: &mut f32, v: &mut f32, to: f32, pace: f32, dt: f32) {
    *v += ((to - *a) * pace * pace - *v * 1.5 * pace) * dt;
    *a += *v * dt;
}

/// Was die Figur gerade erlebt; Richtungen von ihrem Kopf aus, +Z ist ihr Blick geradeaus.
#[derive(Clone, Copy, Default)]
pub struct Scene {
    /// Kopf der Spielfigur
    pub guest: Vec3,
    /// Anfliegende Torte und Zeit bis zum Einschlag
    pub threat: Option<(Vec3, f32)>,
    /// Seitliches Tempo
    pub pace: f32,
    pub near: bool,
}

#[derive(Default)]
pub struct Pal {
    t: f32,
    /// Kopf: Drehung, Nicken, Neigen mit Geschwindigkeit
    turn: [(f32, f32); 3],
    lean: (f32, f32),
    step: f32,
    /// Blick der Augen und wohin es als Nächstes geht
    gaze: Vec2,
    goal: u32,
    hold: f32,
    /// Zeit im Blinzeln, Zeit bis zum nächsten
    blink: f32,
    wait: f32,
    count: i32,
    lids: f32,
    open: f32,
    smile: f32,
    brow: f32,
    /// Getroffen, wischt, lacht über einen Fehlwurf, erschrickt
    hurt: f32,
    wipe: f32,
    joy: f32,
    scare: f32,
    hands: [(Vec3, Vec3); 2],
}

const REST: [Vec3; 2] = [vec3(0.50, -1.12, 0.10), vec3(-0.50, -1.12, 0.10)];
const WIPE: f32 = 1.3;

impl Pal {
    pub fn new() -> Self {
        Pal { wait: 1.0, hands: REST.map(|h| (h, Vec3::ZERO)), ..Default::default() }
    }

    /// Treffer von der Seite `x`, `y`: Der Kopf fliegt zurück.
    pub fn hit(&mut self, at: Vec3, stun: f32) {
        self.turn[0].1 -= at.x * 9.0;
        self.turn[1].1 -= 8.0;
        self.turn[2].1 += at.x * 6.0;
        (self.hurt, self.wipe, self.joy) = (stun, stun + WIPE, 0.0);
    }

    pub fn missed(&mut self) {
        if self.wipe <= 0.0 {
            self.joy = 1.7;
        }
    }

    pub fn update(&mut self, s: &Scene, dt: f32) {
        self.t += dt;
        let t = self.t;
        for q in [&mut self.hurt, &mut self.wipe, &mut self.joy] {
            *q = (*q - dt).max(0.0);
        }
        let wiping = self.hurt <= 0.0 && self.wipe > 0.0;
        let soft = |pace: f32| 1.0 - (-pace * dt).exp();
        let scared = s.threat.is_some_and(|(_, t)| t < 0.34) && self.hurt <= 0.0;
        self.scare += (scared as i32 as f32 - self.scare) * soft(if scared { 22.0 } else { 7.0 });

        // Wohin schauen? Meist zum Gast, zwischendurch kurz woandershin; eine Torte geht vor
        self.hold -= dt;
        if self.hold <= 0.0 {
            self.count += 1;
            let h = hash(self.count, 7, 631);
            self.goal = if s.near && h % 10 < 6 { 0 } else { 1 + h % 3 };
            self.hold = if self.goal == 0 { 1.2 + 1.8 * unit(h >> 8) } else { 0.5 + 0.7 * unit(h >> 8) };
        }
        let angle = |d: Vec3| vec2(d.x.atan2(d.z.max(0.1)), d.y.atan2(vec2(d.x, d.z).length().max(0.1)));
        let to = match (s.threat, self.goal) {
            (Some((d, _)), _) => angle(d),
            (_, 0) => angle(s.guest),
            (_, 1) => vec2(0.55 * s.pace.signum(), -0.05),
            (_, 2) => vec2(0.35 * (self.count as f32 * 2.1).sin(), 0.22),
            _ => vec2(-0.40 * (self.count as f32 * 1.3).sin(), -0.16),
        }.clamp(vec2(-0.9, -0.5), vec2(0.9, 0.5));

        // Der Kopf geht nur einen Teil mit und kommt später an, den Rest machen die Augen sofort
        let laugh = self.joy.min(1.0);
        let shake = if wiping { 0.26 * (t * 15.0).sin() * smooth(0.0, 0.3, self.wipe) * (1.0 - smooth(0.35, 0.6, self.wipe)) } else { 0.0 };
        let away = if to.x > 0.0 { -1.0 } else { 1.0 };
        let yaw = to.x * 0.62 + shake + 0.45 * away * self.scare;
        let nod = to.y * 0.55 + 0.02 * (t * 1.3).sin() - 0.20 * self.scare - 0.10 * wiping as i32 as f32 + laugh * (0.10 + 0.07 * (t * 19.0).sin());
        let tip = 0.05 * (t * 0.7).sin() - s.pace * 0.05 + 0.06 * (self.goal == 0) as i32 as f32 * (self.count as f32 * 1.7).sin() + 0.10 * laugh * (t * 2.6).sin();
        for (q, to) in self.turn.iter_mut().zip([yaw, nod, tip]) {
            spring(&mut q.0, &mut q.1, to, if self.hurt > 0.0 { 8.0 } else { 12.0 }, dt);
            q.0 = q.0.clamp(-0.9, 0.9);
        }
        spring(&mut self.lean.0, &mut self.lean.1, -s.pace * 0.09, 6.0, dt);
        self.step += s.pace.abs() * dt / 0.42;
        let eyes = (to - vec2(self.turn[0].0, self.turn[1].0)).clamp(vec2(-0.55, -0.35), vec2(0.55, 0.35));
        self.gaze += (eyes - self.gaze) * soft(38.0);

        // Blinzeln: schnell zu, etwas langsamer auf, manchmal doppelt; auch beim großen Blickwechsel
        self.wait -= dt;
        self.blink += dt;
        if self.wait <= 0.0 {
            let h = hash(self.count, (t * 10.0) as i32, 632);
            self.blink = 0.0;
            self.wait = if h % 6 == 0 { 0.28 } else { 1.6 + 3.0 * unit(h >> 8) };
        }
        let wink = smooth(0.0, 0.07, self.blink) * (1.0 - smooth(0.10, 0.24, self.blink));
        let shut = if self.hurt > 0.0 { 1.0 } else if wiping { 0.75 } else { (0.85 * self.scare).max(0.35 * laugh) };
        self.lids += (shut - self.lids) * soft(25.0);
        self.lids = self.lids.max(wink).min(1.0);

        let open = if self.hurt > 0.0 { 0.75 } else if self.scare > 0.3 { 0.6 } else if laugh > 0.0 { laugh * (0.75 + 0.25 * (t * 19.0).sin()) } else { 0.0 };
        self.open += (open - self.open) * soft(18.0);
        let smile = if self.hurt > 0.0 || wiping || self.scare > 0.3 { 0.0 } else { 1.0 };
        self.smile += (smile - self.smile) * soft(8.0);
        let brow = if self.hurt > 0.0 || wiping { -0.030 } else { 0.045 * self.scare + 0.030 * laugh + 0.016 * (to.y * 2.0).clamp(-1.0, 1.0) };
        self.brow += (brow - self.brow) * soft(14.0);

        // Hände: hängen, winken, abwehren, durchs Gesicht wischen, auf den Gast zeigen
        let wave = s.near && self.wipe <= 0.0 && self.goal == 0 && self.count % 3 == 0;
        for (k, h) in self.hands.iter_mut().enumerate() {
            let x = [1.0, -1.0][k];
            let swing = 0.10 * (self.step * TAU / 2.0).sin() * x;
            let to = if self.hurt > 0.0 {
                vec3(0.62 * x, 0.02 + 0.03 * (t * 21.0 + x).sin(), 0.22)
            } else if self.scare > 0.25 {
                vec3(0.47 * x, -0.02, 0.42)
            } else if wiping && k == 0 {
                vec3(0.20 * (t * 11.0).sin(), -0.02 + 0.08 * (t * 5.5).cos(), 0.56)
            } else if laugh > 0.0 && k == 1 {
                vec3(-0.46, -0.34 + 0.04 * (t * 19.0).sin(), 0.44)
            } else if wave && k == 0 {
                vec3(0.60 + 0.09 * (t * 11.0).sin(), -0.10, 0.20)
            } else {
                REST[k] + vec3(0.0, 0.01 * (t * 1.9).sin(), swing)
            };
            let pace = if self.scare > 0.25 || self.hurt > 0.0 { 22.0 } else { 13.0 };
            for i in 0..3 {
                spring(&mut h.0[i], &mut h.1[i], to[i], pace, dt);
            }
        }
    }

    /// Drehung des Kopfs und wie er beim Gehen und Atmen auf und ab geht
    pub fn head(&self) -> (Quat, f32) {
        let up = 0.030 * (self.step * TAU / 2.0).sin().abs() + 0.006 * (self.t * 1.9).sin();
        (Quat::from_rotation_y(self.turn[0].0) * Quat::from_rotation_x(-self.turn[1].0) * Quat::from_rotation_z(self.turn[2].0), up)
    }

    /// Alle Teile; `skull` und `body` stehen in der Kopfmitte.
    pub fn parts(&self, who: usize, skull: Mat4, body: Mat4, out: &mut Vec<(Item, Mat4)>) {
        let l = &LOOKS[who];
        out.push(([Item::MuskHead, Item::ZuckHead, Item::BezosHead][who], skull));
        let body = body * Mat4::from_rotation_z(self.lean.0);
        out.push(([Item::MuskBody, Item::ZuckBody, Item::BezosBody][who], body));
        for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let at = vec3(EYE.x * s, EYE.y, front(l, EYE.x, EYE.y) - BALL + 0.034);
            let look = Quat::from_rotation_y(self.gaze.x) * Quat::from_rotation_x(-self.gaze.y);
            out.push((Item::PalEye, skull * Mat4::from_rotation_translation(look, at)));
            // Das Lid folgt dem Blick nach unten ein Stück
            let shut = l.lids[k] + (1.0 - l.lids[k]) * self.lids - 0.35 * self.gaze.y * (1.0 - self.lids) - 0.25 * self.scare * (1.0 - self.lids);
            out.push((Item::PalLid, skull * Mat4::from_rotation_translation(Quat::from_rotation_x(-0.80 + 1.30 * shut.clamp(0.0, 1.0)), at)));
            let y = 0.128 + l.brows[k] + self.brow;
            // Bei Schmerz ziehen sich die Brauen zur Mitte hinunter
            let slant = s * (0.10 + if self.brow < 0.0 { -self.brow * 9.0 } else { -self.brow * 4.0 });
            let at = vec3(EYE.x * s, y, front(l, EYE.x, y) + 0.008);
            let turn = Quat::from_rotation_y(s * 0.38) * Quat::from_rotation_z(slant);
            out.push((if who == 1 { Item::PalBrowFair } else { Item::PalBrow }, skull * Mat4::from_scale_rotation_translation(vec3(s, 1.0, 1.0).abs(), turn, at)));
        }
        let open = self.open.max(l.grin * self.smile);
        let at = vec3(0.0, MOUTH - 0.02 * open, front(l, 0.0, MOUTH) + 0.002);
        let tilt = Quat::from_rotation_z(l.tilt * self.smile) * Quat::from_rotation_x(0.10);
        if open > 0.10 {
            let wide = 0.80 + 0.45 * self.smile;
            out.push((Item::PalMouth, skull * Mat4::from_scale_rotation_translation(vec3(wide, open * 1.25, 1.0), tilt, at)));
        } else {
            out.push((Item::PalLips, skull * Mat4::from_scale_rotation_translation(vec3(1.0, (l.smile * self.smile).max(0.08), 1.0), tilt, at)));
        }
        for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let from = vec3(0.40 * s, -0.70, 0.02);
            let to = self.hands[k].0;
            let d = (to - from).clamp_length_max(ARM.0 + ARM.1 - 0.01);
            let (to, long) = (from + d, d.length().max(0.05));
            let along = d / long;
            // Ellbogen nach außen und unten
            let a = ((ARM.0 * ARM.0 - ARM.1 * ARM.1 + long * long) / (2.0 * long)).clamp(-ARM.0, ARM.0);
            let out_dir = vec3(s, -0.7, -0.2);
            let bend = (out_dir - along * out_dir.dot(along)).normalize_or(Vec3::X * s);
            let elbow = from + along * a + bend * (ARM.0 * ARM.0 - a * a).max(0.0).sqrt();
            let limb = |a: Vec3, b: Vec3| Mat4::from_scale_rotation_translation(vec3(1.0, (b - a).length().max(0.01), 1.0), Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)), a);
            out.push(([Item::PalSleeveBlack, Item::PalSleeveGrey, Item::PalSleeveWhite][who], body * limb(from, elbow)));
            out.push((Item::PalFore, body * limb(elbow, to)));
            let up = Quat::from_rotation_arc(Vec3::Y, (to - elbow).normalize_or(Vec3::Y));
            out.push((Item::MuskHand, body * Mat4::from_scale_rotation_translation(Vec3::ONE, up, to) * Mat4::from_rotation_y(if s > 0.0 { 0.0 } else { std::f32::consts::PI })));
        }
    }
}

/// Glatte Fläche über Breiten- und Längengrade; `f` liefert Ort und Farbe, `None` lässt die Stelle frei.
fn shell(m: &mut Model, f: &dyn Fn(Vec3) -> Option<(Vec3, Vec3)>) {
    const N: (i32, i32) = (46, 72);
    let p = |i: f32, j: f32| {
        let (a, b) = (i / N.0 as f32 * TAU / 2.0, j / N.1 as f32 * TAU);
        vec3(a.sin() * b.sin(), a.cos(), a.sin() * b.cos())
    };
    let mut at = vec![None; ((N.0 + 1) * (N.1 + 1)) as usize];
    for i in 0..=N.0 {
        for j in 0..=N.1 {
            let (u, v) = ((i as f32).clamp(0.02, N.0 as f32 - 0.02), j as f32);
            let Some((q, c)) = f(p(u, v)) else { continue };
            let side = |du: f32, dv: f32| f(p((u + du).clamp(0.01, N.0 as f32 - 0.01), v + dv)).map_or(q, |t| t.0);
            let n = (side(0.3, 0.0) - side(-0.3, 0.0)).cross(side(0.0, 0.3) - side(0.0, -0.3)).normalize_or(q.normalize_or(Vec3::Y));
            let n = if n.dot(q) < 0.0 { -n } else { n };
            m.v.push(crate::models::PropVert { pos: q, normal: n, color: c, rough: 0.0 });
            at[(i * (N.1 + 1) + j) as usize] = Some(m.v.len() as u32 - 1);
        }
    }
    let get = |i: i32, j: i32| at[(i * (N.1 + 1) + j) as usize];
    for i in 0..N.0 {
        for j in 0..N.1 {
            let c = [get(i, j), get(i + 1, j), get(i + 1, j + 1), get(i, j + 1)];
            for t in [[0, 1, 2], [0, 2, 3]] {
                if let [Some(a), Some(b), Some(c)] = t.map(|k: usize| c[k]) {
                    m.i.extend([a, b, c]);
                }
            }
        }
    }
}

/// Haut mit rosigen Wangen und Nase, leicht gemalt wie bei den Kindern.
fn tone(who: usize, l: &Look, p: Vec3) -> Vec3 {
    let q = hide(l, p);
    let a = q.x.abs();
    let face = smooth(0.1, 0.5, p.z);
    let blush = (0.75 * bump(a, q.y, (0.185, -0.120), (0.080, 0.060)) + 0.55 * bump(q.x, q.y, (0.0, -0.090), (0.045, 0.035))) * face;
    let socket = 0.16 * bump(a, q.y, (EYE.x, EYE.y + 0.045), (0.085, 0.045)) * face;
    let beard = if who == 0 { 0.13 * smooth(-0.17, -0.25, q.y) * smooth(-0.1, 0.4, p.z) } else { 0.0 };
    let paint = 0.97 + 0.05 * unit(hash((q.x * 22.0) as i32, (q.y * 22.0) as i32, 633));
    let c = SKIN.lerp(vec3(0.88, 0.40, 0.33), blush * 0.55) * (1.0 - socket);
    // Unter dem Kinn liegt Schatten
    c.lerp(vec3(0.52, 0.39, 0.34), beard) * paint * (1.0 - 0.14 * smooth(-0.75, -1.0, p.y))
}

/// Haarlocke: dicker Ansatz, geschwungene Spitze.
fn lock(m: &mut Model, a: Vec3, b: Vec3, c: Vec3, r: f32, color: Vec3) {
    m.blob(a, Vec3::splat(r), 0.0, 1, false, color, 0.0, 3);
    m.rod(a, b, r, r * 0.78, 7, color, 0.0);
    m.blob(b, Vec3::splat(r * 0.78), 0.0, 1, false, color, 0.0, 3);
    m.rod(b, c, r * 0.78, 0.006, 7, color * 1.08, 0.0);
}

fn head(who: usize) -> Model {
    let mut m = Model::default();
    let l = &LOOKS[who];
    shell(&mut m, &|p| Some((hide(l, p), tone(who, l, p))));
    for s in [-1.0, 1.0] {
        let x = wide(l, 0.0) * s;
        let out = if who == 2 { 0.030 } else { 0.014 };
        m.blob(vec3(x + out * s, -0.015, -0.01), vec3(0.042, 0.088, 0.060), 0.0, 3, false, SKIN * 0.97, 0.0, 1);
        m.blob(vec3(x + (out + 0.014) * s, -0.010, 0.018), vec3(0.028, 0.055, 0.032), 0.0, 2, false, SKIN * vec3(0.90, 0.72, 0.66), 0.0, 1);
    }
    if who == 2 {
        // Glatze mit Glanz
        m.blob(vec3(-0.10, 0.345, 0.155), vec3(0.085, 0.030, 0.040), 0.0, 2, false, vec3(0.96, 0.78, 0.68), 0.0, 1);
        return m;
    }
    let base = if who == 0 { DARK } else { FAIR };
    // Haaransatz: vorn hoch, an den Schläfen bis zum Ohr, hinten bis in den Nacken
    let line = move |p: Vec3| if p.z > 0.0 { 0.02 + (if who == 0 { 0.64 } else { 0.56 } - 0.02) * smooth(0.10, 0.62, p.z) } else { 0.02 - 0.62 * smooth(0.0, 0.8, -p.z) };
    shell(&mut m, &|p| {
        let c = p.y - line(p);
        (c > -0.04).then(|| (hide(l, p) * (1.0 + (c * 0.5).clamp(-0.004, 0.065)), base * (0.86 + 0.24 * unit(hash((p.x * 9.0) as i32, (p.z * 9.0) as i32, 634)))))
    });
    let shade = |k: i32| base * (0.90 + 0.42 * unit(hash(k, who as i32, 635)));
    if who == 0 {
        // Kräftige Zacken, vorn hochgekämmt und zur Seite gelegt
        for row in 0..4 {
            for k in 0..8 {
                let (f, h) = (k as f32 / 7.0 * 2.0 - 1.0, hash(k, row, 636));
                let z = 0.215 - 0.125 * row as f32;
                let y = [0.335, 0.405, 0.410, 0.350][row as usize] - 0.085 * f * f;
                let a = vec3(0.235 * f, y, z);
                let tall = [0.110, 0.095, 0.075, 0.050][row as usize] * (0.85 + 0.4 * unit(h));
                let b = a + vec3(0.040 + 0.03 * f, tall, -0.030);
                lock(&mut m, a, b, b + vec3(0.085 + 0.03 * f, tall * 0.35, -0.070 - 0.03 * unit(h >> 8)), 0.056, shade(k + row * 9));
            }
        }
        for s in [-1.0, 1.0] {
            for k in 0..5 {
                let z = 0.10 - 0.085 * k as f32;
                let a = vec3(0.305 * s, 0.20 - 0.02 * k as f32, z);
                lock(&mut m, a, a + vec3(0.030 * s, -0.05, -0.03), a + vec3(0.020 * s, -0.13, -0.08), 0.046, shade(60 + k));
            }
        }
    } else {
        // Dichte kurze Locken, vorn ein gerader Pony
        for k in 0..74 {
            let (a, t) = (k as f32 * 2.4, ((k as f32 + 0.5) / 74.0).sqrt() * 1.35);
            let p = vec3(t.sin() * a.cos(), t.cos(), t.sin() * a.sin());
            if p.y < line(p) + 0.06 {
                continue;
            }
            let (q, h) = (hide(l, p) * 1.05, hash(k, 2, 637));
            let n = p.normalize();
            let swirl = vec3(-n.z, 0.15, n.x) * if h % 2 == 0 { 0.055 } else { -0.055 };
            lock(&mut m, q, q + n * 0.035 + swirl * 0.6, q + n * 0.012 + swirl * 1.5, 0.050 + 0.010 * unit(h >> 8), shade(k));
        }
        for k in 0..9 {
            let f = k as f32 / 8.0 * 2.0 - 1.0;
            let (x, y) = (0.215 * f, 0.285 - 0.030 * f * f);
            let a = vec3(x, y, front(l, x, y) + 0.012);
            lock(&mut m, a, a + vec3(0.010, -0.028, 0.016), a + vec3(0.030, -0.058, 0.010), 0.040, shade(90 + k));
        }
    }
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ink = vec3(0.13, 0.08, 0.07);
    match i {
        Item::MuskHead => return head(0),
        Item::ZuckHead => return head(1),
        Item::BezosHead => return head(2),
        Item::PalEye => {
            m.blob(Vec3::ZERO, Vec3::splat(BALL), 0.0, 3, false, vec3(0.99, 0.97, 0.94), 0.0, 1);
            m.blob(vec3(0.0, 0.0, 0.046), vec3(0.044, 0.046, 0.036), 0.0, 3, false, vec3(0.30, 0.20, 0.15), 0.0, 1);
            m.blob(vec3(0.0, 0.0, 0.060), vec3(0.025, 0.028, 0.026), 0.0, 2, false, ink, 0.0, 1);
            m.blob(vec3(-0.014, 0.018, 0.077), vec3(0.010, 0.011, 0.007), 0.0, 1, false, Vec3::ONE, 0.0, 1);
        }
        Item::PalLid => {
            // Obere Halbkugel, vorn mit dunklem Wimpernrand
            let r = BALL + 0.010;
            m.v.clear();
            shell(&mut m, &|p| (p.y > -0.03).then(|| (p * r, SKIN * 0.93)));
            for k in 0..14 {
                let p = |k: i32| { let a = (k as f32 / 14.0 - 0.5) * 2.7; vec3(a.sin() * r, -0.002, a.cos() * r) };
                m.rod(p(k), p(k + 1), 0.0095, 0.0095, 5, ink, 0.0);
            }
        }
        Item::PalBrow | Item::PalBrowFair => {
            let c = if i == Item::PalBrow { DARK * 0.85 } else { FAIR * 0.80 };
            let p = [vec3(-0.080, -0.010, 0.0), vec3(-0.030, 0.008, 0.008), vec3(0.030, 0.008, 0.008), vec3(0.080, -0.010, 0.0)];
            for (q, r) in p.windows(2).zip([(0.012, 0.020), (0.020, 0.020), (0.020, 0.012)]) {
                m.rod(q[0], q[1], r.0, r.1, 7, c, 0.0);
            }
        }
        Item::PalLips => {
            let p = |k: i32| { let x = (k as f32 / 10.0 - 0.5) * 0.21; vec3(x, 4.2 * x * x, 0.006 - 1.5 * x * x) };
            (0..10).for_each(|k| m.rod(p(k), p(k + 1), 0.011, 0.011, 6, vec3(0.62, 0.27, 0.23), 0.0));
        }
        Item::PalMouth => {
            // Lachend: oben fast gerade, unten rund, die Winkel hochgezogen
            let bow = |p: Vec3, r: Vec3, z: f32| vec3(p.x * r.x, p.y * r.y * if p.y > 0.0 { 0.30 } else { 1.0 } + 3.4 * (p.x * r.x).powi(2), p.z * r.z + z - 1.3 * (p.x * r.x).powi(2));
            shell(&mut m, &|p| Some((bow(p, vec3(0.122, 0.092, 0.020), 0.0), vec3(0.62, 0.27, 0.23))));
            shell(&mut m, &|p| Some((bow(p, vec3(0.108, 0.078, 0.022), 0.005), vec3(0.26, 0.06, 0.07))));
            shell(&mut m, &|p| Some((bow(p, vec3(0.096, 0.034, 0.020), 0.013), vec3(1.0, 0.98, 0.94))));
            m.blob(vec3(0.0, -0.052, 0.012), vec3(0.050, 0.018, 0.016), 0.0, 2, false, vec3(0.90, 0.42, 0.40), 0.0, 1);
        }
        Item::PalFore => m.rod(Vec3::ZERO, Vec3::Y, 0.070, 0.052, 10, SKIN * 0.97, 0.0),
        _ => {
            let c = match i { Item::PalSleeveBlack => vec3(0.11, 0.11, 0.13), Item::PalSleeveGrey => vec3(0.52, 0.54, 0.57), _ => vec3(0.93, 0.94, 0.96) };
            m.rod(Vec3::ZERO, Vec3::Y, 0.120, 0.095, 11, c, 0.0);
            m.blob(Vec3::Y, vec3(0.095, 0.10, 0.095), 0.0, 2, false, c, 0.0, 1);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(p: &mut Pal, s: Scene, secs: f32) {
        (0..(secs * 120.0) as i32).for_each(|_| p.update(&s, 1.0 / 120.0));
    }

    /// Sie blinzeln wie Menschen, schauen den Gast an, und der Kopf kommt dem Blick hinterher.
    #[test]
    fn they_look_alive() {
        let mut p = Pal::new();
        let s = Scene { guest: vec3(1.5, -0.3, 3.0), near: true, ..Default::default() };
        let (mut blinks, mut shut, mut seen, mut last) = (0, false, 0, p.turn[0].0);
        for _ in 0..120 * 60 {
            p.update(&s, 1.0 / 120.0);
            let now = p.lids > 0.8;
            blinks += (now && !shut) as i32;
            shut = now;
            let to = 1.5f32.atan2(3.0);
            seen += (p.goal == 0 && (p.turn[0].0 + p.gaze.x - to).abs() < 0.08) as i32;
            assert!((p.turn[0].0 - last).abs() < 0.05, "Kopf ruckt");
            last = p.turn[0].0;
        }
        assert!((10..40).contains(&blinks), "{blinks} Mal geblinzelt");
        assert!(seen > 120 * 20, "schaut zu selten her: {seen}");
    }

    /// Eine Torte lässt sie zurückzucken, ein Treffer wirft den Kopf nach hinten, danach wischen sie sich ab und fangen sich.
    #[test]
    fn they_flinch_and_recover() {
        let mut p = Pal::new();
        let calm = Scene { guest: vec3(0.0, 0.0, 3.0), near: true, ..Default::default() };
        live(&mut p, calm, 2.0);
        live(&mut p, Scene { threat: Some((vec3(0.0, 0.0, 1.0), 0.2)), ..calm }, 0.2);
        assert!(p.scare > 0.8 && p.lids > 0.5 && p.hands.iter().all(|h| h.0.y > -0.5), "erschrickt nicht");
        p.hit(vec3(0.3, 0.0, 0.9), 1.1);
        let mut back = 0.0f32;
        for _ in 0..40 {
            p.update(&calm, 1.0 / 120.0);
            back = back.min(p.turn[1].0);
        }
        assert!(back < -0.2 && p.lids > 0.9 && p.open > 0.4, "{back}");
        live(&mut p, calm, 1.3);
        assert!(p.hands[0].0.z > 0.4 && p.hands[0].0.x.abs() < 0.35, "wischt nicht: {}", p.hands[0].0);
        live(&mut p, calm, 3.0);
        assert!(p.turn.iter().all(|q| q.0.abs() < 0.35) && p.open < 0.1);
        p.missed();
        live(&mut p, calm, 0.5);
        assert!(p.open > 0.3, "lacht nicht");
    }

    /// Augen, Brauen und Mund sitzen bei allen dreien auf der Haut, auch Kleckse.
    #[test]
    fn faces_fit_together() {
        for (who, l) in LOOKS.iter().enumerate() {
            let eye = front(l, EYE.x, EYE.y);
            assert!(eye > 0.24 && front(l, 0.0, -0.085) > eye + 0.05, "Nase ragt nicht vor");
            let m = head(who);
            assert!(m.v.iter().all(|v| v.pos.is_finite() && v.normal.is_normalized() && v.pos.length() < 0.75));
            for q in [vec3(0.4, 0.3, 0.8), vec3(-0.5, -0.4, 0.7)] {
                let at = stain(who, q);
                let skin = m.v.iter().map(|v| v.pos.distance(at)).fold(9.0, f32::min);
                assert!(skin < 0.05, "Klecks schwebt: {skin}");
            }
        }
    }
}
