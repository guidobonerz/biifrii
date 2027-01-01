//! Surfbecken mit stehender Welle: so lange wie möglich oben bleiben und allem ausweichen, was angeschwommen kommt.

use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bits, Camera, DT, Game};
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::sports::{Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{Spot, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Becken: halbe Breite, hinteres und vorderes Ende. Die Welle steht quer, das Wasser strömt von vorn heran.
pub const WIDE: f32 = 7.0;
pub const BACK: f32 = -9.0;
pub const FRONT: f32 = 10.0;
/// Breite der Plattform ringsum, ihr Abstand und der des Wasserspiegels vom Boden
const DECK: f32 = 2.3;
const RISE: f32 = 0.07;
const LEVEL: f32 = -0.24;
const DEEP: f32 = 1.85;
/// So weit ist der Boden ringsum eben, so weit läuft er aus.
pub const EVEN: f32 = 14.8;
pub const BLEND: f32 = 20.0;
/// Ort des Wellenkamms und seine Höhe
const CREST: f32 = -1.5;
const TALL: f32 = 1.45;
/// Weiter vorn trägt die Welle nicht mehr.
const TROUGH: f32 = 3.3;
const JUMP: f32 = 5.3;
const FALL: f32 = 13.0;

/// Abstand zum Beckenrand, innen positiv.
fn inside(l: Vec2) -> f32 {
    (WIDE - l.x.abs()).min(l.y - BACK).min(FRONT - l.y)
}

/// Tiefe des Beckens unter dem Boden; hinten läuft es flach aus.
fn depth(z: f32) -> f32 {
    0.12 + (DEEP - 0.12) * smooth(BACK + 0.3, BACK + 4.5, z)
}

/// Höhe des Bodens an der Stelle `p`, wenn das Becken hier etwas ändert.
pub fn carve(s: &Spot, p: Vec2, h: f32) -> Option<f32> {
    let l = s.local(p);
    let far = l.length();
    if far > BLEND {
        return None;
    }
    let h = h + (s.pos.y - h) * (1.0 - smooth(EVEN, BLEND, far));
    Some(h - depth(l.y) * smooth(-2.2, -1.35, inside(l)))
}

/// Wasserspiegel im Becken.
pub fn level(s: &Spot, p: Vec2) -> Option<f32> {
    (flat(s.pos).distance_squared(p) < 220.0 && inside(s.local(p)) > -2.3).then_some(s.pos.y + LEVEL)
}

/// Form der Welle: Höhe über dem Spiegel bei voller Kraft.
fn swell(x: f32, z: f32) -> f32 {
    let u = z - CREST;
    let k = if u > 0.0 { (u / 5.6).min(1.0) } else { (-u / 2.9).min(1.0) };
    let side = 1.0 - 0.35 * smooth(WIDE - 1.6, WIDE, x.abs());
    TALL * side * (1.0 + 0.07 * (x * 1.3).sin()) * (0.5 + 0.5 * (k * PI).cos())
}

/// Was den Surfern entgegenkommt.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drift {
    Buoy,
    Crate,
    Ring,
    Log,
    Duck,
    Coin,
}

impl Drift {
    /// Halbe Breite, Höhe (darüber kommt man im Sprung), Körper.
    fn shape(self) -> (f32, f32, Item, f32) {
        match self {
            Drift::Buoy => (0.42, 9.0, Item::BuoyRed, 0.8),
            Drift::Crate => (0.45, 0.48, Item::SurfCrate, 1.0),
            Drift::Ring => (0.62, 0.30, Item::SurfRing, 1.0),
            Drift::Log => (1.9, 0.34, Item::SurfLog, 1.0),
            Drift::Duck => (0.40, 0.55, Item::Duck, 2.3),
            Drift::Coin => (0.55, 9.0, Item::Coin, 2.4),
        }
    }
}

struct Thing {
    kind: Drift,
    x: f32,
    z: f32,
    gone: bool,
}

pub struct Surf {
    pub spot: Spot,
    /// Kraft der Welle; ohne Surfer plätschert sie nur
    power: f32,
    things: Vec<Thing>,
    /// Zeit bis zum nächsten Hindernis, laufende Nummer
    wait: f32,
    count: i32,
}

/// Ein Ritt: Zeit, Ort und Tempo auf der Welle, Höhe im Sprung, Drehung.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wave {
    pub t: f32,
    pub at: Vec2,
    vel: Vec2,
    pub hop: f32,
    vy: f32,
    spin: f32,
    turn: f32,
    held: bool,
    tricks: u32,
    pub quit: bool,
}

/// Solange ist der Start geschützt.
const CALM: f32 = 2.5;

impl Surf {
    pub fn new(spot: Spot) -> Self {
        Surf { spot, power: 0.22, things: Vec::new(), wait: 0.0, count: 0 }
    }

    fn place(&self, x: f32, z: f32, up: f32) -> Vec3 {
        let q = self.spot.place(x, z);
        vec3(q.x, self.spot.pos.y + LEVEL + swell(x, z) * self.power + up, q.y)
    }

    /// Plattform um das Becken; sie ist zugleich die Beckenwand.
    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let (long, mid, y) = ((FRONT - BACK) / 2.0, (FRONT + BACK) / 2.0, self.spot.pos.y);
        let half = DECK / 2.0;
        [(WIDE + half, mid, half, long + DECK), (-WIDE - half, mid, half, long + DECK), (0.0, FRONT + half, WIDE + 0.1, half), (0.0, BACK - half, WIDE + 0.1, half)]
            .into_iter().map(move |(x, z, a, b)| self.spot.solid(x, z, vec2(a, b), y - DEEP - 0.5, y + RISE, false))
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        vec![(basin(), self.spot.frame(), 16.0)]
    }

    /// Lässt alle Hindernisse weg, für Prüfbilder und Tests.
    #[cfg(test)]
    fn clear(&mut self) {
        self.things.clear();
        self.wait = 9.0;
    }

    /// Schwierigkeit: Tempo der Hindernisse und Pause dazwischen.
    fn pace(t: f32) -> (f32, f32) {
        ((3.0 + 0.055 * t).min(9.5), (2.2 - 0.022 * t).max(0.50))
    }

    /// Hindernisse schwimmen heran, die Welle hinauf und hinten hinunter.
    fn flow(&mut self, t: f32, x: f32, seed: u32) {
        let (v, pause) = Self::pace(t);
        self.things.iter_mut().for_each(|q| q.z -= v * DT);
        self.things.retain(|q| q.z > BACK + 2.2 && !q.gone);
        self.wait -= DT;
        if self.wait > 0.0 || t < CALM {
            return;
        }
        self.count += 1;
        let h = hash(self.count, 3, seed ^ 0x5f1);
        // Die Hälfte kommt genau auf die Figur zu, damit niemand einfach stehen bleibt
        let free = (unit(h) * 2.0 - 1.0) * (WIDE - 1.0);
        let at = if h & 1 == 0 { (x + (unit(h >> 6) - 0.5) * 1.2).clamp(-WIDE + 1.0, WIDE - 1.0) } else { free };
        // Breite Stämme lassen sich nur überspringen, darum erst später
        let kind = match (h >> 13) % 10 {
            0..=2 => Drift::Buoy,
            3 | 4 => Drift::Crate,
            5 => Drift::Ring,
            6 => Drift::Duck,
            7 if t > 12.0 => Drift::Log,
            7 => Drift::Ring,
            _ => Drift::Coin,
        };
        let limit = if kind == Drift::Log { WIDE - 2.1 } else { WIDE - 0.8 };
        self.things.push(Thing { kind, x: at.clamp(-limit, limit), z: FRONT - 0.6, gone: false });
        self.wait = pause * (0.8 + 0.4 * unit(h >> 20));
    }
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    let Some(s) = &things.surf else { return };
    let l = s.spot.local(flat(p.pos));
    let d = inside(l);
    if d > -DECK && l.x.abs() < WIDE + DECK && (p.pos.y - s.spot.pos.y).abs() < 2.4 && matches!(p.state, State::Ground | State::Swim) {
        out.insert(0, Offer::Fun(Fun::Surf));
    }
}

impl Sports {
    pub fn paddle_out(&mut self, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let s = things.surf.as_mut()?;
        s.things.clear();
        (s.wait, s.count) = (0.0, self.surfed as i32 * 100);
        p.enter(State::Tour);
        (p.vel, p.roll) = (Vec3::ZERO, 0.0);
        p.tour = Some(Tour::Surf(Wave { t: 0.0, at: vec2(0.0, 0.9), vel: Vec2::ZERO, hop: 0.0, vy: 0.0, spin: 0.0, turn: 0.0, held: true, tricks: 0, quit: false }));
        self.surfed += 1;
        self.noises.push(Noise::Splash);
        self.message = Some(("BLEIB OBEN, SO LANGE DU KANNST!".to_string(), 2.4));
        None
    }
}

/// Ein Zeitschritt auf der Welle.
pub fn run(g: &mut Game, mut q: Wave) {
    let seed = g.world.seed;
    let Some(s) = &mut g.things.surf else { return g.player.enter(State::Air) };
    let p = &mut g.player;
    let d = s.spot.dir;
    let right = vec2(d.y, -d.x);
    let before = q.t;
    q.t += DT;
    s.power += (1.0 - s.power) * (2.2 * DT);
    let want = vec2(p.helm.dot(right), p.helm.dot(d));
    let air = q.hop > 0.0;
    // Die Welle schiebt mal nach vorn, mal nach hinten, mit der Zeit immer heftiger
    let wild = (0.9 + 0.07 * q.t) * smooth(0.0, CALM, q.t);
    let gust = vec2(0.55 * (q.t * 0.9 + 1.0).sin() + 0.45 * (q.t * 2.3).sin(), 0.6 * (q.t * 0.7).sin() + 0.4 * (q.t * 1.9 + 2.0).sin()) * wild;
    let grip = if air { 0.35 } else { 1.0 };
    q.vel += (vec2(want.x * 17.0, want.y * 8.5) * grip + if air { Vec2::ZERO } else { gust } - q.vel * vec2(2.3, 2.1) * grip) * DT;
    q.at += q.vel * DT;
    if q.at.x.abs() > WIDE - 0.7 {
        q.at.x = q.at.x.clamp(-WIDE + 0.7, WIDE - 0.7);
        q.vel.x *= -0.35;
    }
    // Springen; wer dabei scharf lenkt, dreht sich einmal herum
    if p.held && !q.held && !air {
        (q.hop, q.vy) = (0.001, JUMP);
        q.turn = if want.x.abs() > 0.5 { TAU * want.x.signum() } else { 0.0 };
        g.sports.noises.push(Noise::Plosh);
    }
    q.held = p.held;
    if q.hop > 0.0 {
        q.vy -= FALL * DT;
        q.hop += q.vy * DT;
        q.spin += (q.turn / (2.0 * JUMP / FALL)) * DT;
        if q.hop <= 0.0 {
            if q.turn != 0.0 {
                q.tricks += 1;
                g.sports.points += 5;
                g.sports.message = Some(("DREHSPRUNG! +5".to_string(), 1.4));
                g.sports.noises.push(Noise::Found);
            }
            (q.hop, q.spin, q.turn) = (0.0, 0.0, 0.0);
            g.sports.noises.push(Noise::Plosh);
        }
    }
    s.flow(q.t, q.at.x, seed);
    let mut crash = None;
    for k in s.things.iter_mut() {
        let (wide, high, ..) = k.kind.shape();
        if (k.x - q.at.x).abs() < wide + 0.28 && (k.z - q.at.y).abs() < 0.55 && q.hop < high {
            if k.kind == Drift::Coin {
                k.gone = true;
                g.sports.points += 5;
                g.sports.noises.push(Noise::Found);
            } else {
                crash = Some(match k.kind {
                    Drift::Buoy => "RUMMS! EINE BOJE!",
                    Drift::Crate => "RUMMS! EINE KISTE!",
                    Drift::Ring => "RUMMS! EIN REIFEN!",
                    Drift::Log => "RUMMS! EIN BAUMSTAMM!",
                    _ => "QUIETSCH! DIE ENTE!",
                });
            }
        }
    }
    if !air && q.at.y < CREST + 0.15 {
        crash = crash.or(Some("ÜBER DEN KAMM GESPÜLT!"));
    } else if !air && q.at.y > TROUGH {
        crash = crash.or(Some("VON DER WELLE GERUTSCHT!"));
    }
    // Brett: folgt der Schräge der Welle, zeigt in Fahrtrichtung und legt sich in die Kurve
    let at = s.place(q.at.x, q.at.y, q.hop + 0.05);
    let heading = vec2(q.vel.x * 0.20, 1.0).normalize();
    let steep = (s.place(q.at.x, q.at.y + 0.4, 0.0).y - s.place(q.at.x, q.at.y - 0.4, 0.0).y) / 0.8;
    let board = Quat::from_rotation_y(yaw_of(right * heading.x + d * heading.y) + q.spin) * Quat::from_rotation_x(-steep.atan() * 0.85 - 0.06 + 0.10 * (q.vy * (q.hop > 0.0) as i32 as f32 / JUMP)) * Quat::from_rotation_z((q.vel.x * 0.09).clamp(-0.5, 0.5));
    p.pos = at;
    p.vel = Vec3::ZERO;
    // Die Figur steht quer auf dem Brett
    let f = board * Vec3::X;
    p.face = vec2(f.x, f.z).normalize_or(right);
    p.tilt = board * Quat::from_rotation_y(yaw_of(p.face) - PI / 2.0).inverse();
    p.steer = (want.x - q.vel.x * 0.1).clamp(-1.0, 1.0);
    p.wobble = ((q.at.y - 0.9) / 2.0).clamp(-1.0, 1.0);
    let secs = q.t as i32;
    if secs != before as i32 {
        g.sports.points += 1;
        if secs % 15 == 0 {
            g.sports.message = Some((format!("SCHON {secs} SEKUNDEN!"), 1.4));
        }
    }
    let spray = at - vec3(d.x, 0.0, d.y) * 0.8;
    if (q.t * 20.0) as i32 != (before * 20.0) as i32 && q.hop <= 0.0 {
        let side = vec3(right.x, 0.0, right.y) * -q.vel.x.signum() * 0.4;
        g.burst(1 + (q.vel.x.abs() * 0.5) as i32, spray + side, 1.0, 1.2 + q.vel.x.abs() * 0.25, Bits::Drop);
    }
    if crash.is_none() && !q.quit {
        g.player.tour = Some(Tour::Surf(q));
        return;
    }
    let p = &mut g.player;
    p.enter(State::Air);
    (p.tour, p.tilt) = (None, Quat::IDENTITY);
    p.vel = vec3(-d.x * 3.4, 4.6, -d.y * 3.4);
    let record = q.t > g.sports.wave_best && g.sports.wave_best > 0.0;
    g.sports.wave_best = g.sports.wave_best.max(q.t);
    g.sports.verdict = Some((if record { format!("NEUER REKORD: {secs} SEKUNDEN!") } else { format!("{secs} SEKUNDEN OBEN GEBLIEBEN!") }, 3.4));
    if let Some(t) = crash {
        g.sports.message = Some((t.to_string(), 1.5));
        g.sports.noises.push(Noise::Splash);
        g.burst(34, at, 3.0, 3.4, Bits::Drop);
    }
}

/// Ohne Surfer beruhigt sich die Welle.
pub fn update(g: &mut Game) {
    if let Some(s) = g.things.surf.as_mut().filter(|_| !matches!(g.player.tour, Some(Tour::Surf(_)))) {
        s.power += (0.22 - s.power) * (0.8 * DT);
        s.things.iter_mut().for_each(|q| q.z -= 2.4 * DT);
        s.things.retain(|q| q.z > BACK + 2.2);
    }
    // Wer gegen den Rand schwimmt, stemmt sich hinauf
    if let Some(s) = &g.things.surf && g.player.state == State::Swim {
        let p = &mut g.player;
        let l = s.spot.local(flat(p.pos));
        let out = if WIDE - l.x.abs() < (l.y - BACK).min(FRONT - l.y) { vec2(l.x.signum(), 0.0) } else { vec2(0.0, if l.y > 0.0 { 1.0 } else { -1.0 }) };
        let out = s.spot.place(out.x, out.y) - flat(s.spot.pos);
        if (0.0..0.55).contains(&inside(l)) && p.helm.dot(out) > 0.4 && !p.deep {
            p.splash = true;
            p.enter(State::Air);
            // Ohne gehaltene Sprungtaste zieht es stärker nach unten
            p.vel = vec3(out.x * 2.6, if p.held { 7.6 } else { 11.4 }, out.y * 2.6);
        }
    }
    // Das Ergebnis erscheint, sobald die Meldung zum Sturz verschwunden ist
    if g.sports.message.is_none() && let Some(t) = g.sports.verdict.take() {
        g.sports.message = Some(t);
        g.sports.noises.push(Noise::Found);
    }
}

/// Kamera hinter der Welle, mit Blick auf alles, was kommt.
pub fn film(things: &Things, p: &Player, cam: &mut Camera, look: bool) {
    let (Some(Tour::Surf(q)), Some(s)) = (p.tour, &things.surf) else { return };
    if look {
        return;
    }
    let d = s.spot.dir;
    let turn = (d.x.atan2(-d.y) - cam.yaw + PI).rem_euclid(TAU) - PI;
    let k = if q.t < 1.0 { 7.0 } else { 2.5 } * DT;
    cam.yaw += turn * k;
    cam.pitch += (0.34 - cam.pitch) * k;
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(s) = g.things.surf.as_ref().filter(|s| s.spot.pos.distance(g.cam.eye) < 115.0) else { return };
    let base = s.spot.frame();
    let yaw = yaw_of(s.spot.dir);
    let mut f = base;
    f.w_axis.y += LEVEL + 0.01;
    out.push((Item::SurfWave, f * Mat4::from_scale(vec3(1.0, s.power * (1.0 + 0.03 * (g.time * 5.0).sin()), 1.0))));
    // Schaumstreifen laufen die Welle hinauf, hinter dem Kamm brodelt es
    let flow = if s.power > 0.4 { Surf::pace(0.0).0 } else { 1.1 };
    let long = FRONT - BACK - 3.5;
    for i in 0..46 {
        let h = hash(i, 5, 733);
        let z = FRONT - 0.5 - (unit(h) * long + g.time * flow).rem_euclid(long);
        let x = (unit(h >> 7) * 2.0 - 1.0) * (WIDE - 0.5);
        let wild = smooth(CREST + 0.5, CREST - 0.8, z) * (1.0 - smooth(CREST - 3.0, BACK + 3.0, z));
        let size = (0.20 + 0.22 * unit(h >> 14) + 0.75 * wild) * s.power.sqrt() * smooth(0.0, 1.2, FRONT - 0.5 - z);
        let up = 0.04 + 0.16 * wild * (g.time * 7.0 + i as f32).sin().max(0.0);
        let steep = swell(x, z + 0.2) - swell(x, z - 0.2);
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-(steep * s.power / 0.4).atan()) * Quat::from_rotation_y(h as f32 % 6.0);
        let turn = if wild < 0.2 { Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-(steep * s.power / 0.4).atan()) } else { turn };
        out.push((Item::Foam, Mat4::from_scale_rotation_translation(vec3(size * 0.5, 1.0 + wild, size * 1.7), turn, s.place(x, z, up))));
    }
    for q in &s.things {
        let (.., item, size) = q.kind.shape();
        let t = g.time * 2.4 + q.x;
        let steep = (swell(q.x, q.z + 0.3) - swell(q.x, q.z - 0.3)) * s.power / 0.6;
        let (turn, up) = match q.kind {
            Drift::Coin => (Quat::from_rotation_y(g.time * 3.0), 0.75),
            _ => (Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-steep.atan() + 0.08 * t.sin()) * Quat::from_rotation_z(0.07 * (t * 1.3).cos()), 0.02),
        };
        out.push((item, Mat4::from_scale_rotation_translation(Vec3::splat(size), turn, s.place(q.x, q.z, up))));
    }
    match g.player.tour {
        Some(Tour::Surf(_)) => {
            let turn = g.player.tilt * Quat::from_rotation_y(yaw_of(g.player.face) - PI / 2.0);
            out.push((Item::Surfboard, Mat4::from_rotation_translation(turn, g.player.pos - turn * Vec3::Y * 0.03)));
        }
        // Sonst lehnt das Brett am Gestell
        _ => out.push((Item::Surfboard, base * Mat4::from_rotation_translation(Quat::from_rotation_z(0.12) * Quat::from_rotation_x(-PI / 2.0), vec3(WIDE + 1.62, 1.18, 0.0)))),
    }
}

/// Umriss des Bretts: halbe Breite bei `z`.
fn outline(z: f32) -> f32 {
    let k = z / 1.05;
    0.27 * (1.0 - k.abs().powf(2.6)).max(0.0).sqrt() * if k > 0.0 { 1.0 - 0.25 * k } else { 1.0 }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    match i {
        Item::SurfWave => {
            let up = |x: f32, z: f32| vec3(x, swell(x, z) / TALL * TALL, z);
            const STEP: f32 = 0.35;
            let n = ((WIDE * 2.0) / STEP) as i32;
            for i in 0..n {
                for j in 0..26 {
                    let (x, z) = (-WIDE + STEP * i as f32, CREST - 2.9 + 0.327 * j as f32);
                    let r = unit(hash(i, j, 78));
                    let rib = unit(hash(i, 0, 79));
                    let high = swell(x + STEP / 2.0, z + 0.16) / TALL;
                    // Glasklar blau, zum Kamm hin heller, obenauf und dahinter weiß
                    let c = vec3(0.16, 0.46, 0.66).lerp(vec3(0.42, 0.80, 0.86), smooth(0.1, 0.9, high)) * (0.93 + 0.12 * rib);
                    // Schaum: am Kamm dicht, dahinter in Fetzen, vorn nur einzelne Fäden
                    let patch = 0.5 + 0.25 * ((x * 2.1 + (z * 1.7).sin() * 1.3).sin() + (z * 2.9 + x * 0.8).sin());
                    let foam = if z < CREST - 0.3 { 0.20 + 0.55 * smooth(0.35, 0.65, patch) } else { 0.95 * (1.0 - smooth(CREST + 0.1, CREST + 0.8, z + 0.5 * (x * 3.1).sin() * patch)) };
                    let c = c.lerp(vec3(0.72, 0.82, 0.86) * (0.94 + 0.08 * r), foam);
                    let q = [up(x, z), up(x, z + 0.327), up(x + STEP, z + 0.327), up(x + STEP, z)];
                    let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
                    let k = q.map(|p| m.vert(p, if n.y < 0.0 { -n } else { n }, c, 0.0));
                    m.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
                }
            }
        }
        Item::Surfboard => {
            const N: i32 = 16;
            let (body, band) = (vec3(0.98, 0.92, 0.74), vec3(0.95, 0.38, 0.22));
            for k in 0..N {
                let (a, b) = (-1.05 + 2.1 * k as f32 / N as f32, -1.05 + 2.1 * (k + 1) as f32 / N as f32);
                let y = |z: f32| 0.16 * (z / 1.05).max(0.0).powi(3) + 0.05 * (-z / 1.05).max(0.0).powi(3);
                let c = if (9..11).contains(&k) { band } else { body };
                for (lift, from) in [(0.028, -9.0), (-0.028, 9.0)] {
                    let p = |x: f32, z: f32| vec3(x * outline(z), y(z) + lift, z);
                    m.plate([p(-1.0, a), p(-0.12, a), p(-0.12, b), p(-1.0, b)], vec3(0.0, from, 0.0), c);
                    m.plate([p(1.0, a), p(0.12, a), p(0.12, b), p(1.0, b)], vec3(0.0, from, 0.0), c);
                    m.plate([p(-0.12, a), p(0.12, a), p(0.12, b), p(-0.12, b)], vec3(0.0, from, 0.0), vec3(0.20, 0.56, 0.70));
                }
                for s in [-1.0, 1.0] {
                    m.rod(vec3(s * outline(a), y(a), a), vec3(s * outline(b), y(b), b), 0.030, 0.030, 5, band, 0.0);
                }
            }
            m.block(vec3(0.0, -0.11, -0.80), vec3(0.0, 0.0, 0.10), vec3(0.0, 0.09, -0.04), vec3(0.008, 0.0, 0.0), vec3(0.20, 0.22, 0.28));
        }
        Item::SurfCrate => {
            let wood = vec3(0.72, 0.50, 0.28);
            m.cuboid(vec3(0.0, 0.14, 0.0), Vec3::splat(0.36), wood * 0.85);
            for y in [-0.12, 0.14, 0.40] {
                m.cuboid(vec3(0.0, y, 0.0), vec3(0.385, 0.09, 0.385), wood);
            }
            for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                m.cuboid(vec3(x * 0.36, 0.14, z * 0.36), vec3(0.055, 0.39, 0.055), wood * 0.65);
            }
        }
        Item::SurfRing => {
            for k in 0..16 {
                let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 16.0 * TAU) * 0.48; vec3(a.x, 0.10, a.y) };
                m.rod(p(k), p(k + 1), 0.17, 0.17, 8, if k / 2 % 2 == 0 { vec3(0.96, 0.36, 0.56) } else { vec3(0.98, 0.95, 0.90) }, 0.0);
            }
        }
        _ => {
            // Treibender Baumstamm, quer zur Strömung
            m.rod(vec3(-1.9, 0.05, 0.0), vec3(1.9, 0.09, 0.05), 0.25, 0.20, 10, vec3(0.43, 0.29, 0.19), 2.6);
            for (x, s) in [(-1.9, -1.0), (1.9, 1.0)] {
                m.disc(vec3(x + 0.005 * s, if s < 0.0 { 0.05 } else { 0.09 }, if s < 0.0 { 0.0 } else { 0.05 }), vec3(s, 0.0, 0.0), if s < 0.0 { 0.25 } else { 0.20 }, 10, vec3(0.80, 0.62, 0.40), 0.0);
            }
            m.rod(vec3(0.7, 0.15, 0.0), vec3(1.0, 0.42, 0.12), 0.06, 0.03, 6, vec3(0.43, 0.29, 0.19), 2.6);
            m.blob(vec3(1.04, 0.46, 0.13), vec3(0.14, 0.08, 0.12), 0.3, 1, true, vec3(0.30, 0.56, 0.24), 0.5, 3);
        }
    }
    m
}

/// Becken mit Fliesen, Plattform, Pumpenhaus, Brettständer und Tafel. Ursprung am Boden in der Mitte.
fn basin() -> Model {
    let mut m = Model::default();
    let tile = |k: i32| if k % 2 == 0 { vec3(0.36, 0.68, 0.80) } else { vec3(0.42, 0.74, 0.84) };
    // Boden in Querstreifen, hinten eine flache Rampe
    let n = (FRONT - BACK) as i32;
    for k in 0..n {
        let (a, b) = (BACK + k as f32, BACK + (k + 1) as f32);
        let y = |z: f32| -depth(z) + 0.07;
        for i in 0..7 {
            let x = -WIDE + 2.0 * i as f32;
            m.plate([vec3(x, y(a), a), vec3(x + 2.0, y(a), a), vec3(x + 2.0, y(b), b), vec3(x, y(b), b)], vec3(x, -20.0, a), tile(k + i));
        }
        for s in [-1.0, 1.0] {
            m.plate([vec3(s * WIDE, y(a) - 0.2, a), vec3(s * WIDE, y(b) - 0.2, b), vec3(s * WIDE, RISE, b), vec3(s * WIDE, RISE, a)], vec3(s * 20.0, 0.0, a), tile(k) * 0.92);
        }
    }
    for i in 0..7 {
        let x = -WIDE + 2.0 * i as f32;
        m.plate([vec3(x, -DEEP, FRONT), vec3(x + 2.0, -DEEP, FRONT), vec3(x + 2.0, RISE, FRONT), vec3(x, RISE, FRONT)], vec3(x, 0.0, 30.0), tile(i) * 0.86);
        // Düsen, aus denen das Wasser schießt
        m.cuboid(vec3(x + 1.0, -0.62, FRONT - 0.02), vec3(0.62, 0.16, 0.06), vec3(0.12, 0.15, 0.20));
    }
    // Plattform aus Holzbohlen mit hellem Rand
    let wood = |k: i32| vec3(0.74, 0.58, 0.40) * (0.86 + 0.20 * unit(hash(k, 4, 61)));
    let long = (FRONT - BACK + 2.0 * DECK) / 2.0;
    let mid = (FRONT + BACK) / 2.0;
    for s in [-1.0, 1.0] {
        for k in 0..6 {
            let x = s * (WIDE + 0.12 + DECK * (k as f32 + 0.5) / 6.0);
            m.cuboid(vec3(x, RISE - 0.14, mid), vec3(DECK / 12.0, 0.14, long), wood(k + 9 * s as i32));
        }
        m.cuboid(vec3(s * (WIDE + 0.06), RISE - 0.10, mid), vec3(0.09, 0.13, (FRONT - BACK) / 2.0 + 0.1), vec3(0.94, 0.94, 0.90));
    }
    for (z, s) in [(FRONT, 1.0), (BACK, -1.0)] {
        for k in 0..6 {
            m.cuboid(vec3(0.0, RISE - 0.14, z + s * (0.12 + DECK * (k as f32 + 0.5) / 6.0)), vec3(WIDE + 0.02, 0.14, DECK / 12.0), wood(k + 31 * s as i32));
        }
        m.cuboid(vec3(0.0, RISE - 0.10, z + s * 0.06), vec3(WIDE + 0.14, 0.13, 0.09), vec3(0.94, 0.94, 0.90));
    }
    // Rohre und Wellen-Tafel vor dem Kopf des Beckens
    let steel = vec3(0.72, 0.76, 0.80);
    for s in [-1.0, 1.0] {
        m.rod(vec3(s * 5.4, 0.0, FRONT + 1.5), vec3(s * 5.4, 3.0, FRONT + 1.5), 0.10, 0.10, 8, steel, 0.0);
    }
    m.cuboid(vec3(0.0, 2.55, FRONT + 1.5), vec3(5.6, 0.52, 0.07), vec3(0.13, 0.34, 0.58));
    m.cuboid(vec3(0.0, 2.55, FRONT + 1.52), vec3(5.7, 0.60, 0.04), vec3(0.96, 0.94, 0.88));
    for k in 0..44 {
        // Weiße Wellenlinie auf der Tafel
        let p = |k: i32| { let x = -5.2 + 10.4 * k as f32 / 44.0; vec3(x, 2.50 + 0.26 * (x * 2.4).sin().abs().powf(0.6), FRONT + 1.40) };
        m.rod(p(k), p(k + 1), 0.055, 0.055, 5, vec3(0.90, 0.97, 1.0), 0.0);
    }
    // Ständer für die Bretter
    let x = WIDE + 1.85;
    for z in [-1.3, 1.3] {
        m.rod(vec3(x, 0.0, z), vec3(x, 1.75, z), 0.05, 0.05, 7, steel, 0.0);
    }
    for y in [0.55, 1.65] {
        m.rod(vec3(x, y, -1.35), vec3(x, y, 1.35), 0.04, 0.04, 7, steel, 0.0);
    }
    for (z, c) in [(-0.8, vec3(0.26, 0.66, 0.74)), (0.8, vec3(0.96, 0.78, 0.24))] {
        let b = model(Item::Surfboard);
        let from = m.v.len();
        m.append(&b, Mat4::from_rotation_translation(Quat::from_rotation_z(0.12) * Quat::from_rotation_x(-PI / 2.0), vec3(x - 0.23, 1.18, z)));
        m.v[from..].iter_mut().for_each(|v| v.color *= c);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;
    use crate::world::WATER;

    /// Steuert wie ein halbwegs geschickter Mensch: hält die Mitte der Welle, weicht aus, springt über Stämme.
    fn surfer(g: &Game, q: &Wave) -> Input {
        let s = g.things.surf.as_ref().unwrap();
        let d = s.spot.dir;
        let right = vec2(d.y, -d.x);
        let soon: Vec<&Thing> = s.things.iter().filter(|k| k.kind != Drift::Coin && k.z > q.at.y - 0.7 && k.z < q.at.y + 6.5).collect();
        let jump = soon.iter().any(|k| k.kind == Drift::Log && (q.at.x - k.x).abs() < 2.3 && (0.0..1.5).contains(&(k.z - q.at.y)));
        // Die nächste freie Spur, bevorzugt zur Mitte hin
        let room = |x: f32| soon.iter().filter(|k| k.kind != Drift::Log).map(|k| (x - k.x).abs() - k.kind.shape().0).fold(1.2, f32::min);
        let want = (-11..=11).map(|k| k as f32 * 0.5).max_by(|a, b| { let f = |x: f32| room(x) * 4.0 - (x - q.at.x).abs() * 0.6 - x.abs() * 0.15; f(*a).total_cmp(&f(*b)) }).unwrap();
        let x = (want - q.at.x) * 1.5 - q.vel.x * 0.25;
        let z = ((0.9 - q.at.y) * 1.6 - q.vel.y * 0.6).clamp(-1.0, 1.0);
        Input { dir: (right * x.clamp(-1.0, 1.0) + d * z).clamp_length_max(1.0), jump, jump_held: jump, ..Default::default() }
    }

    fn ride(g: &mut Game, most: f32, steer: impl Fn(&Game, &Wave) -> Input) -> f32 {
        let s = g.things.surf.as_ref().unwrap().spot;
        let q = s.place(WIDE + 1.0, 1.5);
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel) = (vec3(q.x, s.pos.y + RISE, q.y), Vec3::ZERO);
        g.stream(usize::MAX);
        g.things.cows.clear();
        g.sports.act = crate::sports::Act::None;
        (0..20).for_each(|_| g.step_world(&Input::default()));
        assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Surf))), "{:?} {}", g.player.state, g.player.pos - s.pos);
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
        let mut t = 0.0;
        while let Some(Tour::Surf(q)) = g.player.tour {
            t = q.t;
            if t > most {
                break;
            }
            let i = steer(g, &q);
            g.step_world(&i);
            assert!(g.player.pos.is_finite());
        }
        t
    }

    /// Wer steuert, bleibt lange oben; wer nichts tut, geht bald baden und schwimmt dann im Becken.
    #[test]
    fn surfing_rewards_skill() {
        let mut long = Vec::new();
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let s = g.things.surf.as_ref().unwrap_or_else(|| panic!("Welt {seed}: kein Becken")).spot;
            println!("Welt {seed}: Becken {:.0} m vom Start", flat(s.pos).length());
            let idle = ride(&mut g, 60.0, |_, _| Input::default());
            assert!((2.0..25.0).contains(&idle), "Welt {seed}: ohne Steuern {idle} s");
            for _ in 0..120 * 2 {
                g.step_world(&Input::default());
            }
            assert!(g.player.state == State::Swim && inside(s.local(flat(g.player.pos))) > 0.0 && g.player.suit, "Welt {seed}: {:?} {}", g.player.state, g.player.pos - s.pos);
            assert!((g.player.pos.y + 1.15 - s.pos.y - LEVEL).abs() < 0.3 && g.world.water(s.pos.x, s.pos.z) > WATER);
            // Zur Seite und nach hinten kommt man hinaus
            for dir in [vec2(s.dir.y, -s.dir.x), -s.dir] {
                g.player.enter(State::Swim);
                (g.player.pos, g.player.vel) = (s.pos - Vec3::Y * 1.4, Vec3::ZERO);
                let out = (0..120 * 9).any(|_| {
                    g.step_world(&Input { dir, ..Default::default() });
                    g.player.state == State::Ground && inside(s.local(flat(g.player.pos))) < -0.5
                });
                assert!(out, "Welt {seed}: kommt nicht aus dem Becken, {:?} {}", g.player.state, s.local(flat(g.player.pos)));
            }
            let t = ride(&mut g, 300.0, surfer);
            println!("Welt {seed}: ohne Steuern {idle:.1} s, mit {t:.1} s");
            long.push(t);
            assert!(g.sports.wave_best >= idle.max(t) - 0.1 && g.sports.surfed == 2);
        }
        long.sort_by(f32::total_cmp);
        assert!(long[2] > 25.0, "zu schwer: {long:?}");
        assert!(long[5] < 240.0, "zu leicht: {long:?}");
    }

    /// Über Kisten und Stämme kommt man im Sprung, über Bojen nicht.
    #[test]
    fn jumping_clears_low_obstacles() {
        let mut g = Game::new(1);
        for (kind, fine) in [(Drift::Crate, true), (Drift::Log, true), (Drift::Ring, true), (Drift::Duck, true), (Drift::Buoy, false)] {
            let t = ride(&mut g, 1.0, |_, _| Input::default());
            assert!(t > 1.0);
            let s = g.things.surf.as_mut().unwrap();
            s.clear();
            let Some(Tour::Surf(q)) = g.player.tour else { panic!() };
            s.things.push(Thing { kind, x: q.at.x, z: q.at.y + 3.0, gone: false });
            for k in 0..160 {
                let now = g.things.surf.as_ref().unwrap().things.first().is_some_and(|o| matches!(g.player.tour, Some(Tour::Surf(q)) if o.z - q.at.y < 1.1));
                let i = Input { jump: now, jump_held: now, ..Default::default() };
                g.step_world(&i);
                if g.player.tour.is_none() {
                    break;
                }
                let _ = k;
            }
            assert_eq!(g.player.tour.is_some(), fine, "{kind:?}");
            g.player.tour = None;
            (0..200).for_each(|_| g.step_world(&Input::default()));
        }
    }
}
