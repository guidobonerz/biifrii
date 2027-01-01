//! Wurfbude: Torten und Schokoküsse auf Comicfiguren, die hinter der Mars-Kulisse hin und her laufen:
//! Elon Musk, Mark Zuckerberg und Jeff Bezos wechseln sich nach jeder Runde ab.

use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, Camera, DT, Game};
use crate::models::{Item, Model};
use crate::pal::{Pal, Scene};
use crate::player::{Gesture, Input, Player, State};
use crate::relics::Solid;
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{G, Things, flat};
use crate::world::{Spot, World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Ebene Fläche ringsum, Auslauf ins Gelände
pub const EVEN: f32 = 5.5;
pub const BLEND: f32 = 9.5;
/// Halbe Breite der Bude; Tresen, Kulisse, Figur und Rückwand entlang der Wurfrichtung
const WIDE: f32 = 2.7;
const DESK: f32 = -1.5;
const BOARD: f32 = 1.35;
const LANE: f32 = 1.95;
const WALL: f32 = 2.6;
const HIGH: f32 = 3.65;
/// Mitte des Kopfs über dem Boden, sein Halbmesser, Ausschlag zur Seite
const HEAD: f32 = 1.95;
const BIG: f32 = 0.46 * GROWN.y;
const SWAY: f32 = 1.25;
/// Die Figuren sind übergroß, aber flach genug für den Platz hinter der Kulisse.
const GROWN: Vec3 = vec3(1.5, 1.5, 1.2);
/// Am Tresen rückt die Kamera näher heran.
const ZOOM: f32 = 0.66;
/// Hand, Abwurfwinkel, Tempo bei leichtestem und stärkstem Druck
const HAND: f32 = 1.40;
const ANGLE: f32 = 0.34;
const PACE: (f32, f32) = (6.0, 15.0);
/// So nah am idealen Druck sitzt der Wurf.
const FORGIVE: f32 = 0.10;
/// Würfe je Runde, Punkte je Treffer und für eine volle Runde
pub const ROUND: u32 = 10;
const HIT: (u32, u32) = (5, 10);
const ALL: u32 = 50;
/// Benommen nach einem Treffer, so lange klebt die Sahne, so lange dauert der Ausschwung.
const STUN: f32 = 1.1;
const STICK: f32 = 9.0;
pub const FLING: f32 = 0.45;
/// Namensschild der drei, die sich abwechseln; so lange dauert ein Wechsel hinter der Kulisse.
const FACES: [Item; 3] = [Item::SignElon, Item::SignMark, Item::SignJeff];
const SWAP: f32 = 1.4;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

struct Toss {
    pos: Vec3,
    vel: Vec3,
    pie: bool,
    t: f32,
}

/// Klecks: Ort (am Kopf oder an der Bude), Blickrichtung, Alter, Torte?
struct Blot {
    at: Vec3,
    out: Vec3,
    t: f32,
    pie: bool,
}

pub struct Booth {
    pub spot: Spot,
    t: f32,
    /// Seitliche Lage des Kopfs und wie weit er sich duckt (0..1)
    x: f32,
    duck: f32,
    stun: f32,
    /// Wer gerade dran ist, Rest des Wechsels
    pub who: usize,
    swap: f32,
    /// Mimik und Gestik
    pal: Pal,
    /// Jemand steht am Tresen
    near: bool,
    flying: Vec<Toss>,
    face: Vec<Blot>,
    walls: Vec<Blot>,
    /// Geworfen und getroffen in dieser Runde, Würfe insgesamt
    thrown: u32,
    hits: u32,
    count: u32,
}

impl Booth {
    pub fn new(spot: Spot) -> Self {
        let who = hash(spot.pos.x as i32, spot.pos.z as i32, 618) as usize % FACES.len();
        Booth { spot, t: 0.0, x: 0.0, duck: 0.0, stun: 0.0, who, swap: 0.0, pal: Pal::new(), near: false, flying: Vec::new(), face: Vec::new(), walls: Vec::new(), thrown: 0, hits: 0, count: 0 }
    }

    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        up3(self.spot.place(x, z), self.spot.pos.y + y)
    }

    pub fn head(&self) -> Vec3 {
        self.at(self.x, HEAD - 1.90 * self.duck, LANE)
    }

    /// Lage des Kopfs; das Gesicht schaut zum Tresen.
    fn skull(&self) -> Mat4 {
        let (turn, up) = self.pal.head();
        Mat4::from_scale_rotation_translation(GROWN, Quat::from_rotation_y(yaw_of(-self.spot.dir)) * turn, self.head() + Vec3::Y * up)
    }

    /// Was von `p` aus Sicht der Figur zu sehen ist
    fn seen(&self, p: Vec3) -> Vec3 {
        Quat::from_rotation_y(-yaw_of(-self.spot.dir)) * (p - self.head())
    }

    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let y = self.spot.pos.y;
        let put = move |x: f32, z: f32, half: Vec2, top: f32| self.spot.solid(x, z, half, y - 0.5, y + top, false);
        let mid = (DESK + WALL) / 2.0;
        [put(0.0, DESK, vec2(WIDE, 0.24), 1.0), put(-WIDE, mid, vec2(0.08, WALL - mid), HIGH), put(WIDE, mid, vec2(0.08, WALL - mid), HIGH), put(0.0, WALL, vec2(WIDE, 0.08), HIGH)].into_iter()
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        vec![(stand(), self.spot.frame(), 7.0)]
    }

    /// Steht `p` vorn am Tresen?
    fn front(&self, p: Vec3) -> bool {
        let l = self.spot.local(flat(p));
        l.x.abs() < WIDE - 0.1 && (DESK - 2.0..DESK - 0.2).contains(&l.y) && (p.y - self.spot.pos.y).abs() < 1.0
    }

    /// Ist als Nächstes eine Torte dran? Sonst ein Schokokuss.
    fn pie(&self) -> bool {
        self.count % 2 == 1
    }
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    if p.state == State::Ground && let Some(b) = things.booth.as_ref().filter(|b| b.front(p.pos)) {
        out.insert(0, Offer::Fun(Fun::Pie(b.pie())));
    }
}

fn hand(p: &Player) -> Vec3 {
    p.pos + up3(p.face * 0.3, HAND)
}

/// Idealer Druck und Richtung zum Kopf, wenn die Figur ungefähr hinschaut.
pub fn ideal(p: &Player, things: &Things) -> Option<(f32, Vec2)> {
    let b = things.booth.as_ref()?;
    let (from, head) = (hand(p), b.at(b.x, HEAD, LANE));
    let d = flat(head - from);
    if d.angle_between(p.face).abs() > 0.8 {
        return None;
    }
    let (x, rise) = (d.length() - BIG * 0.7, head.y - from.y);
    let drop = x * ANGLE.tan() - rise;
    if x < 0.5 || drop <= 0.05 {
        return None;
    }
    let k = (x / ANGLE.cos() * (G / (2.0 * drop)).sqrt() - PACE.0) / (PACE.1 - PACE.0);
    (0.0..=1.0).contains(&k).then(|| (k, d.normalize()))
}

fn launch(p: &Player, things: &Things, k: f32) -> Vec3 {
    // Der Druck rastet ein, zielen muss man selbst
    let k = ideal(p, things).map_or(k, |(i, _)| if (i - k).abs() < FORGIVE { i } else { k });
    let v = PACE.0 + (PACE.1 - PACE.0) * k;
    up3(p.face * v * ANGLE.cos(), v * ANGLE.sin())
}

/// Punkte der Flugbahn beim Zielen.
pub fn aim(p: &Player, things: &Things, w: &World, k: f32) -> Vec<Vec3> {
    let (from, v) = (hand(p), launch(p, things, k));
    let Some(b) = &things.booth else { return Vec::new() };
    (1..24).map(|k| k as f32 * 0.045).map(|t| from + v * t - Vec3::Y * (G * t * t / 2.0)).take_while(|q| q.y > w.height(q.x, q.z) && b.spot.local(flat(*q)).y < WALL).collect()
}

pub fn gesture(t: f32, pie: bool) -> Gesture {
    Gesture::Pie((t / 0.25).min(1.0) * 0.40, pie)
}

impl Sports {
    /// Zielen, solange die Taste gehalten wird; Loslassen wirft.
    pub fn pieing(&mut self, fun: Fun, t: f32, p: &mut Player, things: &mut Things, input: &Input) -> Option<Fun> {
        let Fun::Pie(pie) = fun else { return None };
        let b = things.booth.as_ref()?;
        if t == 0.0 {
            p.face = flat(b.head() - p.pos).normalize_or(b.spot.dir);
        }
        if input.dir.length() > 0.3 {
            let turn = p.face.angle_between(input.dir);
            p.face = Vec2::from_angle(turn.clamp(-1.0, 1.0) * 1.5 * DT).rotate(p.face);
            // Immer zur Bude hin
            let off = b.spot.dir.angle_between(p.face);
            p.face = Vec2::from_angle(off.clamp(-0.9, 0.9)).rotate(b.spot.dir);
        }
        if input.act {
            return Some(fun);
        }
        let toss = Toss { pos: hand(p), vel: launch(p, things, self.charging().unwrap_or(0.0)), pie, t: 0.0 };
        let b = things.booth.as_mut()?;
        b.flying.push(toss);
        b.count += 1;
        b.thrown += 1;
        self.fling = Some((FLING, pie));
        self.noises.push(Noise::Rustle);
        None
    }
}

pub fn update(g: &mut Game) {
    if let Some((t, _)) = &mut g.sports.fling {
        *t -= DT;
        if *t <= 0.0 {
            g.sports.fling = None;
        }
    }
    let Some(b) = &mut g.things.booth else { return };
    let (s, p) = (&mut g.sports, &g.player);
    b.near = b.spot.pos.distance(p.pos) < 9.0;
    b.stun = (b.stun - DT).max(0.0);
    if b.stun <= 0.0 {
        // Mit jedem Treffer wird er etwas flinker
        b.t += DT * if b.near { 1.0 + 0.05 * b.hits as f32 } else { 0.6 };
    }
    let from = b.x;
    b.x = SWAY * (0.75 * (b.t * 0.85).sin() + 0.25 * (b.t * 1.9 + 1.0).sin());
    // Ab und zu taucht er hinter der Kulisse ab
    let (n, u) = ((b.t / 5.0) as i32, b.t % 5.0);
    let hide = b.near && n > 0 && hash(n, 3, 611) % 5 < 2;
    let was = b.swap;
    b.swap = (b.swap - DT).max(0.0);
    if was > SWAP / 2.0 && b.swap <= SWAP / 2.0 {
        // Unten wird getauscht, der Nächste kommt sauber hoch
        b.who = (b.who + 1) % FACES.len();
        b.face.clear();
        b.pal = Pal::new();
    }
    b.duck = if b.swap > 0.0 { (1.0 - smooth(SWAP * 0.7, SWAP, b.swap)) * smooth(0.0, SWAP * 0.3, b.swap) } else if hide { smooth(0.0, 0.25, u) * (1.0 - smooth(0.9, 1.2, u)) } else { 0.0 };
    for q in &mut b.face {
        q.t += DT;
        // Die Sahne rutscht langsam herunter
        q.at.y -= 0.022 * DT * (1.0 + q.t);
    }
    b.face.retain(|q| q.t < STICK);
    b.walls.iter_mut().for_each(|q| q.t += DT);
    b.walls.retain(|q| q.t < 25.0);
    // Anfliegendes sieht er kommen, aber ausweichen kann er nicht mehr
    let threat = b.flying.iter().map(|q| (b.seen(q.pos), q.pos.distance(b.head()) / q.vel.length().max(1.0))).filter(|(d, _)| d.z > 0.0).min_by(|a, b| a.1.total_cmp(&b.1));
    let pace = b.seen(b.head() + b.at(b.x, 0.0, LANE) - b.at(from, 0.0, LANE)).x / DT;
    let scene = Scene { guest: b.seen(p.pos + Vec3::Y * 1.45), threat, pace, near: b.near };
    b.pal.update(&scene, DT);
    let (head, skull) = (b.head(), b.skull());
    let mut flying = std::mem::take(&mut b.flying);
    let mut splats = Vec::new();
    flying.retain_mut(|q| {
        q.t += DT;
        q.vel.y -= G * DT;
        q.pos += q.vel * DT;
        let l = b.spot.local(flat(q.pos));
        let y = q.pos.y - b.spot.pos.y;
        let wide = BIG + if q.pie { 0.12 } else { 0.05 };
        if q.pos.distance(head) < wide && y > 1.1 {
            let at = skull.inverse().transform_point3(q.pos).normalize_or(Vec3::Z);
            // Nur das Gesicht wird bekleckert
            let at = vec3(at.x.clamp(-0.55, 0.55), at.y.clamp(-0.45, 0.45), at.z.max(0.55)).normalize();
            b.face.push(Blot { at: crate::pal::stain(b.who, at), out: at, t: 0.0, pie: q.pie });
            b.stun = STUN;
            b.pal.hit(at, STUN);
            b.hits += 1;
            let n = if q.pie { HIT.1 } else { HIT.0 };
            s.points += n;
            s.pied += 1;
            s.noises.extend([Noise::Splat, Noise::Found]);
            s.message = Some((if q.pie { "VOLLTREFFER! TORTE INS GESICHT! +10" } else { "SCHOKOKUSS MITTEN AUF DIE NASE! +5" }.to_string(), 1.8));
            splats.push((q.pos, q.pie, true));
            return false;
        }
        let inside = l.x.abs() < WIDE;
        let hit = if inside && l.y >= WALL - 0.12 && y < HIGH {
            Some((vec3(l.x, y, WALL - 0.10), -Vec3::Z))
        } else if inside && (BOARD - 0.08..BOARD + 0.10).contains(&l.y) && y < 1.2 {
            Some((vec3(l.x, y, BOARD - 0.09), -Vec3::Z))
        } else if inside && (DESK - 0.24..DESK + 0.24).contains(&l.y) && y < 1.04 {
            Some((vec3(l.x, 1.04, l.y), Vec3::Y))
        } else {
            None
        };
        if let Some((at, out)) = hit {
            b.walls.push(Blot { at, out, t: 0.0, pie: q.pie });
            if b.walls.len() > 14 {
                b.walls.remove(0);
            }
        }
        if hit.is_some() || q.pos.y < g.world.height(q.pos.x, q.pos.z) || q.t > 4.0 {
            b.pal.missed();
            s.noises.push(Noise::Splat);
            splats.push((q.pos, q.pie, false));
            return false;
        }
        true
    });
    b.flying = flying;
    if b.thrown >= ROUND && b.flying.is_empty() {
        let all = b.hits >= ROUND;
        s.points += ALL * all as u32;
        s.pie_best = s.pie_best.max(b.hits);
        s.verdict = Some((if all { format!("ALLE {ROUND} GETROFFEN! +{ALL}") } else { format!("{} VON {ROUND} WÜRFEN GETROFFEN!", b.hits) }, 3.4));
        (b.thrown, b.hits) = (0, 0);
        b.swap = SWAP + 0.8;
    }
    for (at, pie, face) in splats {
        g.burst(if pie { 16 } else { 9 }, at, 1.6, 2.0, Bits::Drop);
        if face {
            g.burst(8, at, 1.8, 2.6, Bits::Party);
        }
    }
}

/// Beim Zielen hinter die Figur schwenken.
pub fn film(things: &Things, s: &Sports, p: &Player, cam: &mut Camera, look: bool) {
    if p.state == State::Ground && things.booth.as_ref().is_some_and(|b| b.front(p.pos)) {
        cam.fov += (ZOOM - cam.fov) * 0.15;
    }
    let Some(b) = things.booth.as_ref().filter(|_| !look && matches!(s.act, Act::Fun { fun: Fun::Pie(_), .. })) else { return };
    let d = b.spot.dir;
    let turn = (d.x.atan2(-d.y) - cam.yaw + PI).rem_euclid(TAU) - PI;
    cam.yaw += turn * 4.0 * DT;
    cam.pitch += (0.22 - cam.pitch) * 3.0 * DT;
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(b) = g.things.booth.as_ref().filter(|b| b.spot.pos.distance(g.cam.eye) < 90.0) else { return };
    let skull = b.skull();
    let (_, up) = b.pal.head();
    let body = Mat4::from_scale_rotation_translation(GROWN, Quat::from_rotation_y(yaw_of(-b.spot.dir)), b.head() + Vec3::Y * up);
    b.pal.parts(b.who, skull, body, out);
    out.push((FACES[b.who], Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(-b.spot.dir)), b.at(1.65, 0.50, DESK - 0.25))));
    let blot = |q: &Blot, life: f32| {
        let big = if q.pie { 1.0 } else { 0.62 } * smooth(0.0, 0.08, q.t + 0.03) * (1.0 - smooth(life - 1.5, life, q.t));
        Mat4::from_scale_rotation_translation(vec3(big, big, big.max(0.01)), Quat::from_rotation_arc(Vec3::Z, q.out), q.at)
    };
    for q in &b.face {
        out.push((if q.pie { Item::Splat } else { Item::SplatDark }, skull * blot(q, STICK)));
    }
    let f = b.spot.frame();
    for q in &b.walls {
        out.push((if q.pie { Item::Splat } else { Item::SplatDark }, f * blot(q, 25.0)));
    }
    for q in &b.flying {
        let d = q.vel.normalize_or(Vec3::Z);
        let turn = if q.pie { Quat::from_rotation_arc(Vec3::Y, d) } else { Quat::from_rotation_y(yaw_of(flat(d))) * Quat::from_rotation_x(q.t * 9.0) };
        out.push((if q.pie { Item::CreamPie } else { Item::ChocoKiss }, Mat4::from_rotation_translation(turn, q.pos)));
    }
    // Nachschub auf dem Tresen
    let left = ROUND.saturating_sub(b.thrown);
    for k in 0..left {
        let pie = (b.count + k) % 2 == 1;
        let x = -WIDE + 0.5 + k as f32 * 0.52;
        out.push((if pie { Item::CreamPie } else { Item::ChocoKiss }, f * Mat4::from_translation(vec3(x, 1.03, DESK))));
    }
}

/// Bude aus Brettern mit Markise, Mars-Kulisse und Sternenhimmel. +Z ist die Wurfrichtung.
fn stand() -> Model {
    let mut m = Model::default();
    let wood = |k: i32| vec3(0.70, 0.48, 0.29) * (0.86 + 0.22 * unit(hash(k, 4, 612)));
    let (red, white) = (vec3(0.88, 0.22, 0.24), vec3(0.97, 0.95, 0.90));
    let mid = (DESK + WALL) / 2.0;
    // Boden
    for k in 0..14 {
        let x = -WIDE + (k as f32 + 0.5) * WIDE / 7.0;
        m.cuboid(vec3(x, -0.02, mid), vec3(WIDE / 14.6, 0.05, WALL - mid), wood(k) * 0.85);
    }
    // Tresen mit Streifen
    m.cuboid(vec3(0.0, 0.99, DESK), vec3(WIDE + 0.08, 0.035, 0.30), wood(20));
    for k in 0..12 {
        let x = -WIDE + (k as f32 + 0.5) * WIDE / 6.0;
        m.cuboid(vec3(x, 0.46, DESK - 0.16), vec3(WIDE / 12.0, 0.50, 0.05), if k % 2 == 0 { red } else { white });
    }
    // Wände; hinten der Nachthimmel
    for s in [-1.0, 1.0] {
        for k in 0..7 {
            m.cuboid(vec3(s * WIDE, 0.24 + 0.5 * k as f32, mid), vec3(0.06, 0.245, WALL - mid), wood(30 + k + s as i32 * 9));
        }
        for z in [DESK, WALL] {
            m.rod(vec3(s * WIDE, -0.5, z), vec3(s * WIDE, HIGH, z), 0.085, 0.08, 8, wood(50), 0.5);
        }
    }
    m.cuboid(vec3(0.0, HIGH / 2.0, WALL), vec3(WIDE, HIGH / 2.0, 0.05), vec3(0.34, 0.46, 0.80));
    for k in 0..46 {
        let h = hash(k, 8, 613);
        let at = vec3((unit(h) * 2.0 - 1.0) * (WIDE - 0.2), 1.2 + 1.8 * unit(h >> 8), WALL - 0.06);
        m.cuboid(at, Vec3::splat(0.012 + 0.016 * unit(h >> 16)), vec3(1.0, 0.96, 0.78));
    }
    m.blob(vec3(-1.75, 2.45, WALL - 0.05), vec3(0.34, 0.34, 0.05), 0.0, 3, false, vec3(0.34, 0.56, 0.84), 0.0, 1);
    m.blob(vec3(-1.68, 2.50, WALL - 0.09), vec3(0.17, 0.12, 0.03), 0.2, 2, false, vec3(0.36, 0.64, 0.34), 0.0, 2);
    // Marsdünen und Krater, davor taucht die Figur ab
    let mars = vec3(0.80, 0.38, 0.22);
    m.cuboid(vec3(0.0, 0.50, BOARD), vec3(WIDE - 0.07, 0.50, 0.05), mars);
    for k in 0..7 {
        let x = -WIDE + 0.45 + k as f32 * 0.86;
        let r = 0.44 + 0.14 * unit(hash(k, 2, 614));
        m.blob(vec3(x.min(WIDE - 0.55), 0.92, BOARD), vec3(r, 0.20 + 0.06 * (k % 2) as f32, 0.05), 0.08, 2, false, mars * (0.90 + 0.05 * (k % 3) as f32), 0.3, k);
    }
    for (x, y, r) in [(-1.9, 0.55, 0.22), (-0.7, 0.34, 0.15), (0.4, 0.62, 0.19), (1.3, 0.30, 0.13)] {
        m.blob(vec3(x, y, BOARD - 0.05), vec3(r, r * 0.6, 0.02), 0.0, 2, false, mars * 0.68, 0.0, 5);
        m.blob(vec3(x + 0.02, y - 0.02, BOARD - 0.06), vec3(r * 0.78, r * 0.44, 0.02), 0.0, 2, false, mars * 0.86, 0.0, 6);
    }
    // Aufgemalte Rakete
    let (x, z) = (2.0, BOARD - 0.12);
    m.rod(vec3(x, 0.22, z), vec3(x, 0.78, z), 0.11, 0.11, 10, white * 0.95, 0.0);
    m.rod(vec3(x, 0.78, z), vec3(x, 1.02, z), 0.11, 0.01, 10, red, 0.0);
    m.blob(vec3(x, 0.64, z - 0.10), vec3(0.045, 0.045, 0.02), 0.0, 1, false, vec3(0.30, 0.62, 0.90), 0.0, 1);
    for s in [-1.0, 1.0] {
        m.block(vec3(x + s * 0.14, 0.28, z), vec3(0.06, -0.05 * s, 0.0), vec3(0.0, 0.08, 0.0), Vec3::Z * 0.015, red);
    }
    m.rod(vec3(x, 0.20, z), vec3(x, 0.02, z), 0.07, 0.01, 8, vec3(1.0, 0.72, 0.22), 0.0);
    // Gestreifte Markise mit Bögen
    for k in 0..12 {
        let x = -WIDE + (k as f32 + 0.5) * WIDE / 6.0;
        let c = if k % 2 == 0 { red } else { white };
        let slope = vec3(0.0, -0.26, -(WALL - DESK + 0.9) / 2.0);
        let top = vec3(x, HIGH + 0.32, WALL + 0.1) + slope;
        m.block(top, Vec3::X * WIDE / 12.0, vec3(0.0, 0.03, 0.0), slope, c);
        let edge = top + slope;
        m.cuboid(edge - Vec3::Y * 0.10, vec3(WIDE / 12.0, 0.11, 0.02), c);
        m.blob(edge - Vec3::Y * 0.21, vec3(WIDE / 12.0, 0.10, 0.02), 0.0, 2, false, c, 0.0, k);
    }
    // Riesentorte auf dem Dach
    let at = vec3(0.0, HIGH + 0.46, 0.2);
    m.rod(at, at + Vec3::Y * 0.34, 0.62, 0.70, 20, vec3(0.86, 0.62, 0.34), 0.2);
    for k in 0..12 {
        let d = Vec2::from_angle(k as f32 / 12.0 * TAU) * 0.58;
        m.blob(at + up3(d, 0.42), vec3(0.19, 0.16, 0.19), 0.0, 2, false, white, 0.0, k);
    }
    m.blob(at + Vec3::Y * 0.46, vec3(0.52, 0.26, 0.52), 0.06, 3, false, white, 0.0, 30);
    m.blob(at + Vec3::Y * 0.80, Vec3::splat(0.15), 0.0, 2, false, red, 0.0, 31);
    m.rod(at + Vec3::Y * 0.92, at + vec3(0.10, 1.14, 0.0), 0.016, 0.012, 5, vec3(0.30, 0.46, 0.20), 0.0);
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let ball = |m: &mut Model, at: Vec3, r: Vec3, c: Vec3| m.blob(at, r, 0.0, 3, false, c, 0.0, 7);
    let skin = vec3(0.84, 0.58, 0.47);
    let (cream, choco) = (vec3(0.99, 0.96, 0.88), vec3(0.27, 0.14, 0.08));
    match i {
        Item::SignElon | Item::SignMark | Item::SignJeff => {
            // Namensschild vorn am Tresen, wird mit der Figur gewechselt
            let t = match i { Item::SignElon => "ELON", Item::SignMark => "MARK", _ => "JEFF" }; // unübersetzt
            let c = 0.080;
            m.cuboid(Vec3::ZERO, vec3(0.78, 0.31, 0.030), vec3(0.52, 0.31, 0.17));
            m.cuboid(vec3(0.0, 0.0, 0.012), vec3(0.72, 0.25, 0.030), vec3(1.0, 0.90, 0.56));
            for (k, ch) in t.chars().enumerate() {
                let g = crate::textures::glyph(ch);
                for b in (0..15).filter(|b| g >> (14 - b) & 1 == 1) {
                    let at = vec3((k * 4 + b % 3) as f32 - 7.0, 2.0 - (b / 3) as f32, 0.0) * c;
                    m.cuboid(at + Vec3::Z * 0.045, vec3(c / 2.0, c / 2.0, 0.012), vec3(0.72, 0.12, 0.16));
                }
            }
        }
        Item::MuskBody | Item::ZuckBody | Item::BezosBody => {
            // Ursprung in der Kopfmitte. Schwarzes T-Shirt mit Rakete, graues T-Shirt, Weste über weißem Hemd
            let shirt = match i {
                Item::MuskBody => vec3(0.10, 0.10, 0.12),
                Item::ZuckBody => vec3(0.56, 0.58, 0.61),
                _ => vec3(0.15, 0.20, 0.33),
            };
            m.rod(vec3(0.0, -0.58, -0.02), vec3(0.0, -0.24, -0.03), 0.140, 0.125, 12, skin * 0.92, 0.0);
            m.loft(&[
                (vec3(0.0, -1.45, 0.0), 0.34, 0.20, 0.20),
                (vec3(0.0, -1.00, 0.0), 0.37, 0.21, 0.21),
                (vec3(0.0, -0.68, 0.0), 0.42, 0.20, 0.20),
                (vec3(0.0, -0.53, 0.0), 0.30, 0.16, 0.16),
                (vec3(0.0, -0.49, 0.0), 0.15, 0.13, 0.13),
            ], 3, 20, &|_| shirt, 0.1);
            for s in [-1.0, 1.0] {
                ball(&mut m, vec3(0.38 * s, -0.68, 0.0), vec3(0.15, 0.14, 0.15), shirt);
            }
            if i == Item::MuskBody {
                m.rod(vec3(0.0, -0.92, 0.215), vec3(0.0, -0.76, 0.215), 0.035, 0.035, 8, cream, 0.0);
                m.rod(vec3(0.0, -0.76, 0.215), vec3(0.0, -0.69, 0.208), 0.035, 0.004, 8, vec3(0.90, 0.28, 0.24), 0.0);
                m.rod(vec3(0.0, -0.92, 0.215), vec3(0.0, -1.00, 0.215), 0.026, 0.004, 8, vec3(1.0, 0.70, 0.20), 0.0);
            } else if i == Item::BezosBody {
                // Hemdkragen und Reißverschluss
                for s in [-1.0, 1.0] {
                    m.rod(vec3(0.15 * s, -0.47, 0.06), vec3(0.03 * s, -0.60, 0.185), 0.040, 0.026, 7, vec3(0.95, 0.96, 0.98), 0.0);
                }
                m.rod(vec3(0.0, -0.64, 0.196), vec3(0.0, -1.30, 0.210), 0.012, 0.012, 5, vec3(0.72, 0.75, 0.80), 0.0);
            }
        }
        Item::MuskHand => {
            ball(&mut m, Vec3::ZERO, vec3(0.070, 0.080, 0.045), skin);
            for k in 0..4 {
                let a = (k as f32 - 1.5) * 0.20;
                m.rod(vec3(0.030 * (k as f32 - 1.5), 0.05, 0.0), vec3(0.030 * (k as f32 - 1.5) + 0.10 * a.sin(), 0.05 + 0.105 * a.cos(), 0.0), 0.019, 0.016, 6, skin, 0.0);
            }
            m.rod(vec3(0.045, 0.0, 0.01), vec3(0.105, 0.055, 0.02), 0.021, 0.017, 6, skin, 0.0);
        }
        Item::ChocoKiss => {
            // Waffel unten, Schokohaube mit Glanz
            m.rod(Vec3::ZERO, Vec3::Y * 0.018, 0.085, 0.085, 14, vec3(0.86, 0.64, 0.36), 0.0);
            ball(&mut m, vec3(0.0, 0.065, 0.0), vec3(0.082, 0.072, 0.082), choco);
            ball(&mut m, vec3(0.0, 0.110, 0.0), vec3(0.058, 0.055, 0.058), choco);
            ball(&mut m, vec3(-0.030, 0.112, 0.042), vec3(0.014, 0.020, 0.010), vec3(0.72, 0.55, 0.46));
        }
        Item::CreamPie => {
            m.rod(Vec3::ZERO, Vec3::Y * 0.065, 0.165, 0.205, 18, vec3(0.86, 0.62, 0.34), 0.2);
            ball(&mut m, vec3(0.0, 0.075, 0.0), vec3(0.185, 0.060, 0.185), cream);
            for k in 0..9 {
                let d = Vec2::from_angle(k as f32 / 9.0 * TAU) * 0.150;
                ball(&mut m, up3(d, 0.095), vec3(0.046, 0.040, 0.046), cream);
            }
            ball(&mut m, vec3(0.0, 0.150, 0.0), Vec3::splat(0.034), vec3(0.84, 0.12, 0.16));
        }
        _ => {
            // Klecks, flach auf der Fläche, +Z zeigt heraus
            let c = if i == Item::Splat { cream } else { choco };
            ball(&mut m, Vec3::ZERO, vec3(0.165, 0.150, 0.045), c);
            for k in 0..9 {
                let h = hash(k, 5, 615);
                let d = Vec2::from_angle(k as f32 * 0.70 + 0.3 * unit(h)) * (0.14 + 0.07 * unit(h >> 8));
                let r = 0.035 + 0.035 * unit(h >> 16);
                ball(&mut m, vec3(d.x, d.y, -0.012), vec3(r, r, 0.026), c);
            }
            for (x, l) in [(-0.07, 0.14), (0.03, 0.20), (0.09, 0.11)] {
                m.rod(vec3(x, -0.08, 0.0), vec3(x, -0.10 - l, -0.012), 0.022, 0.028, 7, c, 0.0);
            }
            if i == Item::SplatDark {
                ball(&mut m, vec3(0.01, 0.01, 0.030), vec3(0.085, 0.075, 0.035), cream);
            } else {
                ball(&mut m, vec3(0.05, 0.05, 0.040), Vec3::splat(0.030), vec3(0.84, 0.12, 0.16));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand_at(seed: u32) -> Game {
        let mut g = Game::new(seed);
        let s = g.things.booth.as_ref().unwrap_or_else(|| panic!("Welt {seed}: keine Wurfbude")).spot;
        let q = s.place(0.0, DESK - 0.9);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel, g.player.face) = (up3(q, s.pos.y), Vec3::ZERO, s.dir);
        g.stream(usize::MAX);
        g.things.cows.clear();
        (0..20).for_each(|_| g.step_world(&Input::default()));
        g
    }

    /// In jeder Welt steht die Bude frei, und wer mit Vorhalt zielt, trifft meistens.
    #[test]
    fn pies_hit_the_face() {
        for seed in 0..8 {
            let mut g = stand_at(seed);
            let s = g.things.booth.as_ref().unwrap().spot;
            let (mut kinds, had) = ([0; 2], g.sports.points);
            for n in 0..ROUND {
                let Some(Offer::Fun(Fun::Pie(pie))) = g.sports.offer(&g.player, &g.things, &g.world) else { panic!("Welt {seed}: {:?} bei {}", g.player.state, s.local(flat(g.player.pos))) };
                kinds[pie as usize] += 1;
                assert_eq!(pie, n % 2 == 1);
                let mut ready = 0;
                for i in 0..120 * 20 {
                    let b = g.things.booth.as_ref().unwrap();
                    // Dorthin zielen, wo der Kopf gleich sein wird
                    let mut next = Booth::new(b.spot);
                    next.x = SWAY * (0.75 * ((b.t + 0.42) * 0.85).sin() + 0.25 * ((b.t + 0.42) * 1.9 + 1.0).sin());
                    let to = flat(next.head() - g.player.pos).normalize();
                    let good = ideal(&g.player, &g.things).zip(g.sports.charging()).is_some_and(|((i, _), k)| (i - k).abs() < 0.07);
                    let calm = b.stun <= 0.0 && b.duck <= 0.0 && b.t % 5.0 > 1.2 && b.t % 5.0 < 4.3;
                    ready = if good && calm && g.player.face.angle_between(to).abs() < 0.04 { ready + 1 } else { 0 };
                    let act = ready < 2 || i < 40;
                    g.step_world(&Input { act, dir: to, ..Default::default() });
                    if !act {
                        break;
                    }
                }
                (0..110).for_each(|_| g.step_world(&Input::default()));
            }
            println!("Welt {seed}: {} von {ROUND} getroffen, {:.0} m vom Start", g.sports.pie_best, flat(s.pos).length());
            assert!(g.sports.pie_best >= 7 && kinds == [5, 5], "Welt {seed}: {} Treffer", g.sports.pie_best);
            assert!(g.sports.points >= had + 7 * 5);
            assert!(g.things.booth.as_ref().unwrap().thrown == 0, "Runde läuft weiter");
        }
    }

    /// Nach jeder Runde kommt der Nächste hoch, nach dreien ist der Erste wieder da.
    #[test]
    fn they_take_turns() {
        let mut g = stand_at(2);
        let first = g.things.booth.as_ref().unwrap().who;
        for n in 1..=3 {
            g.things.booth.as_mut().unwrap().thrown = ROUND;
            let mut low = f32::MAX;
            for _ in 0..120 * 3 {
                let was = g.things.booth.as_ref().unwrap().who;
                g.step_world(&Input::default());
                let b = g.things.booth.as_ref().unwrap();
                low = low.min(b.head().y - b.spot.pos.y);
                assert!(b.who == was || b.duck > 0.95, "Wechsel vor aller Augen: {}", b.duck);
            }
            assert!(low < 0.6 && g.things.booth.as_ref().unwrap().who == (first + n) % FACES.len());
        }
    }

    /// Wer danebenwirft, bekleckert nur die Bude; nach einer Weile ist sie wieder sauber.
    #[test]
    fn misses_make_a_mess() {
        let mut g = stand_at(1);
        let had = g.sports.points;
        let b = g.things.booth.as_mut().unwrap();
        // Ganz außen vorbei, so weit läuft keiner
        let pos = b.at(2.35, 2.4, DESK);
        b.flying.push(Toss { pos, vel: up3(b.spot.dir * 12.0, 0.5), pie: true, t: 0.0 });
        (0..120).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.booth.as_ref().unwrap().walls.len() == 1 && g.sports.points == had);
        (0..120 * 26).for_each(|_| g.step_world(&Input::default()));
        assert!(g.things.booth.as_ref().unwrap().walls.is_empty());
    }
}
