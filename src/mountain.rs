//! Skiberg mit Sessellift und die Gänseblümchenwiese mit den Engeln.

use crate::drive::yaw_of;
use crate::models::Model;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::things::flat;
use crate::world::{Spot, World, hash, smooth, unit};
use macroquad::math::{Mat4, Vec2, Vec3, vec2, vec3};

/// Vom Fuß der Piste bis zum Gipfel, Höhe des Bergs
pub const LONG: f32 = 125.0;
pub const HIGH: f32 = 42.0;
/// So weit um den Gipfel reicht der Berg.
pub const FOOT: f32 = 150.0;
/// Schanzen auf der Piste: Kante, gemessen vom Fuß bergauf
pub const KICKERS: [f32; 2] = [42.0, 78.0];

/// Nur in gut der Hälfte der Welten steht ein Schneeberg.
pub fn exists(seed: u32) -> bool {
    hash(seed as i32, 7, 4711) % 5 < 3
}

/// Anteil und Höhe des Bergs an der Stelle `l` (seitlich, bergauf ab dem Fuß der Piste).
pub fn shape(l: Vec2, base: f32) -> (f32, f32) {
    let d = l.distance(vec2(0.0, LONG));
    let mut h = base + HIGH * (1.0 - smooth(8.0, LONG, d));
    for z in KICKERS {
        let t = (z + 6.0 - l.y) / 6.0;
        if (0.0..=1.0).contains(&t) {
            h += 0.95 * t * t * (1.0 - smooth(4.5, 6.5, l.x.abs()));
        }
    }
    (1.0 - smooth(LONG + 3.0, FOOT, d), h)
}

/// Schnee 0..1: oben überall, auf der Piste bis ins Tal.
pub fn snow(l: Vec2) -> f32 {
    let d = l.distance(vec2(0.0, LONG));
    let piste = (1.0 - smooth(12.0, 16.0, l.x.abs())) * smooth(-9.0, -4.0, l.y) * (1.0 - smooth(LONG, LONG + 10.0, l.y));
    (1.0 - smooth(66.0, 76.0, d)).max(piste)
}

/// Piste und Lifttrasse bleiben frei von Gewächsen.
pub fn cleared(l: Vec2) -> bool {
    (-15.0..24.0).contains(&l.x) && (-14.0..LONG + 10.0).contains(&l.y)
}

// ---------- Sessellift ----------

/// Länge der Strecke, Abschnitte zwischen den Stützen, Tempo
pub const TRACK: f32 = 116.0;
const PARTS: usize = 8;
const PACE: f32 = 4.5;
const CHAIRS: usize = 18;
/// Abstand der beiden Seile von der Mitte, Füße der Sitzenden unter dem Seil
const SIDE: f32 = 1.2;
const HANG: f32 = 3.45;
/// Hier steigt man zu: Strecke hinter der Station
const BOARD: f32 = 1.5;

pub struct Lift {
    /// Talstation, Richtung bergauf
    pub spot: Spot,
    /// Seilhöhen an den Stützen
    rope: Vec<f32>,
    ground: Vec<f32>,
    /// Weg des ersten Sessels
    way: f32,
}

impl Lift {
    pub fn new(w: &World, hill: &Spot) -> Self {
        let q = hill.place(18.0, 2.0);
        let spot = Spot { pos: vec3(q.x, w.height(q.x, q.y), q.y), ..*hill };
        let ground: Vec<f32> = (0..=PARTS).map(|k| { let q = spot.place(0.0, Self::node(k)); w.height(q.x, q.y) }).collect();
        let rope = ground.iter().enumerate().map(|(k, h)| h + if k == 0 || k == PARTS { 4.0 } else { 6.5 }).collect();
        Lift { spot, rope, ground, way: 0.0 }
    }

    fn node(k: usize) -> f32 {
        TRACK * k as f32 / PARTS as f32
    }

    fn height(&self, z: f32) -> f32 {
        let t = (z / TRACK * PARTS as f32).clamp(0.0, PARTS as f32 - 0.001);
        let k = t as usize;
        self.rope[k] + (self.rope[k + 1] - self.rope[k]) * (t - k as f32)
    }

    /// Weg eines Sessels auf der Runde: erst hinauf, dann hinunter.
    fn way(&self, chair: usize) -> f32 {
        (self.way + chair as f32 * 2.0 * TRACK / CHAIRS as f32).rem_euclid(2.0 * TRACK)
    }

    /// Aufhängung am Seil und Fahrtrichtung.
    pub fn chair(&self, k: usize) -> (Vec3, Vec2) {
        let u = self.way(k);
        let up = u < TRACK;
        let z = if up { u } else { 2.0 * TRACK - u };
        let x = SIDE * (z.min(TRACK - z) / 1.5).min(1.0) * if up { -1.0 } else { 1.0 };
        let q = self.spot.place(x, z);
        (vec3(q.x, self.height(z), q.y), if up { self.spot.dir } else { -self.spot.dir })
    }

    pub fn chairs(&self) -> impl Iterator<Item = (Vec3, Vec2)> + '_ {
        (0..CHAIRS).map(|k| self.chair(k))
    }

    /// Einstieg in Reichweite: 0 im Tal, 1 auf dem Berg.
    pub fn gate(&self, p: Vec3) -> Option<usize> {
        [(-SIDE, BOARD, 0), (SIDE, TRACK - BOARD, PARTS)].into_iter().position(|(x, z, k)| self.spot.place(x, z).distance(flat(p)) < 2.6 && (p.y - self.ground[k]).abs() < 1.6)
    }

    /// Sessel, der gerade am Einstieg vorbeikommt.
    pub fn arriving(&self, gate: usize) -> Option<usize> {
        (0..CHAIRS).find(|k| (self.way(*k) - (gate as f32 * TRACK + BOARD)).abs() < 0.3)
    }

    /// Bewegt die Sessel und wer darauf sitzt; meldet die Ankunft.
    pub fn update(&mut self, w: &World, p: &mut Player, dt: f32) -> bool {
        self.way = (self.way + PACE * dt).rem_euclid(2.0 * TRACK);
        let Some(k) = p.chair.filter(|_| p.state == State::Lift) else { return false };
        let (at, dir) = self.chair(k);
        p.pos = at - Vec3::Y * HANG;
        p.face = dir;
        p.vel = vec3(dir.x, 0.0, dir.y) * PACE;
        let u = self.way(k);
        let up = u < TRACK;
        if u.rem_euclid(TRACK) < TRACK - 1.0 {
            return false;
        }
        // Aussteigen: ein Stück neben dem Seil, dem Hang zugewandt
        let q = if up { self.spot.place(-3.2, TRACK - 1.0) } else { self.spot.place(3.2, 1.0) };
        p.pos = vec3(q.x, w.height(q.x, q.y), q.y);
        p.vel = Vec3::ZERO;
        p.chair = None;
        p.enter(State::Ground);
        true
    }

    fn frame(&self, k: usize) -> Mat4 {
        let q = self.spot.place(0.0, Self::node(k));
        Spot { pos: vec3(q.x, self.ground[k], q.y), ..self.spot }.frame()
    }

    /// Stützen samt Seilstück bis zur nächsten, je ein Körper.
    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        (0..=PARTS)
            .map(|k| {
                let next = (k < PARTS).then(|| vec3(0.0, self.rope[k + 1] - self.ground[k], TRACK / PARTS as f32));
                let end = if k == 0 { -1.0 } else if k == PARTS { 1.0 } else { 0.0 };
                (crate::models::pylon(self.rope[k] - self.ground[k], next, SIDE, end), self.frame(k), 17.0)
            })
            .collect()
    }

    pub fn solids(&self) -> Vec<Solid> {
        (0..=PARTS)
            .map(|k| {
                // An den Stationen steht der Mast hinter der Umlenkrolle
                let back = if k == 0 { -1.6 } else if k == PARTS { 1.6 } else { 0.0 };
                self.spot.solid(0.0, Self::node(k) + back, Vec2::splat(0.24), self.ground[k] - 1.0, self.rope[k], false)
            })
            .collect()
    }
}

// ---------- Gänseblümchenwiese ----------

pub const MEADOW: f32 = 9.5;
/// So viele Engel bleiben liegen, bevor sich die ältesten Blumen aufrichten.
const ANGELS: u32 = 10;

struct Daisy {
    at: Vec3,
    seed: u32,
    /// Nummer des Engels, der sie plattgedrückt hat
    flat: Option<u32>,
}

pub struct Meadow {
    pub spot: Spot,
    daisies: Vec<Daisy>,
    /// Zählt Änderungen, damit die Darstellung nachzieht
    pub rev: u32,
    pub angels: u32,
}

/// Liegt der Punkt im Abdruck? `q`: seitlich, zu den Füßen hin; `wide`: Arme und Beine schon ausgebreitet.
fn angel(q: Vec2, wide: bool) -> bool {
    let q = vec2(q.x.abs(), q.y);
    let body = (q - vec2(0.0, q.y.clamp(-0.55, 0.25))).length() < 0.27 || q.distance(vec2(0.0, -0.98)) < 0.24;
    let fan = |from: Vec2, r: f32, a: f32, b: f32| { let d = q - from; d.length() < r && (a..b).contains(&d.x.atan2(d.y)) };
    // Winkel ab der Richtung zu den Füßen
    let legs = fan(vec2(0.04, 0.05), 1.10, if wide { 0.05 } else { 0.0 }, if wide { 0.50 } else { 0.18 });
    body || legs || (wide && fan(vec2(0.10, -0.52), 0.92, 0.55, 2.45))
}

impl Meadow {
    pub fn new(w: &World, spot: Spot) -> Self {
        const STEP: f32 = 0.19;
        let n = (MEADOW / STEP) as i32;
        let mut daisies = Vec::new();
        for (i, j) in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))) {
            let k = hash(i, j, 61);
            let q = vec2(i as f32 + unit(k) - 0.5, j as f32 + unit(k >> 7) - 0.5) * STEP;
            // Zum Rand hin wird die Wiese lichter
            if q.length() > MEADOW || unit(k >> 3) < smooth(MEADOW - 2.5, MEADOW, q.length()) {
                continue;
            }
            let p = flat(spot.pos) + q;
            daisies.push(Daisy { at: vec3(q.x, w.height(p.x, p.y) - spot.pos.y, q.y), seed: k, flat: None });
        }
        Meadow { spot, daisies, rev: 0, angels: 0 }
    }

    /// Steht `p` weit genug drin, um sich hineinzuwerfen?
    pub fn holds(&self, p: Vec3) -> bool {
        flat(p - self.spot.pos).length() < MEADOW - 1.6 && (p.y - self.spot.pos.y).abs() < 2.5
    }

    /// Drückt die Blumen unter der liegenden Figur platt; `face` zeigt zu den Füßen.
    pub fn press(&mut self, p: Vec3, face: Vec2, wide: bool) {
        let c = flat(p - self.spot.pos);
        let id = self.angels;
        for d in &mut self.daisies {
            let q = flat(d.at) - c;
            if q.length() < 1.6 && angel(vec2(q.dot(vec2(face.y, -face.x)), q.dot(face)), wide) {
                d.flat = Some(id);
            }
        }
        self.rev += 1;
    }

    /// Der Engel ist fertig.
    pub fn finish(&mut self) {
        self.angels += 1;
        let n = self.angels;
        self.daisies.iter_mut().filter(|d| d.flat.is_some_and(|k| k + ANGELS < n)).for_each(|d| d.flat = None);
        self.rev += 1;
    }

    #[cfg(test)]
    pub fn pressed(&self) -> usize {
        self.daisies.iter().filter(|d| d.flat.is_some()).count()
    }

    pub fn model(&self) -> Model {
        let mut m = Model::default();
        for d in &self.daisies {
            if d.flat.is_some() {
                m.trampled(d.at);
            }
            // Von den plattgedrückten schaut nur hier und da eine Blüte heraus
            if d.flat.is_none() || d.seed.is_multiple_of(9) {
                m.daisy(d.at, d.seed, d.flat.is_some());
            }
        }
        m
    }
}

/// Richtung eines Sessels als Drehung.
pub fn chair_frame(at: Vec3, dir: Vec2) -> Mat4 {
    Mat4::from_rotation_translation(macroquad::math::Quat::from_rotation_y(yaw_of(dir)), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Pad};
    use crate::inventory::Tool;
    use crate::player::Input;
    use crate::sports::Offer;

    fn put(g: &mut Game, q: Vec2, face: Vec2) {
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.player.vel = Vec3::ZERO;
        g.player.face = face;
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        g.step_world(&Input::default());
    }

    fn press(g: &mut Game) {
        g.step_world(&Input { act: true, ..Default::default() });
        g.step_world(&Input::default());
    }

    /// Berg und Wiese gibt es in jeder Welt, abseits der anderen Orte und gut begehbar.
    #[test]
    fn hill_and_meadow_fit() {
        let hills = (0..1000).filter(|s| exists(*s)).count();
        assert!((500..700).contains(&hills), "{hills} von 1000 Welten mit Berg");
        for seed in 0..24 {
            let g = Game::new(seed);
            let (w, q) = (&g.world, *g.world.places());
            let m = g.things.meadow.as_ref().unwrap();
            assert!(m.daisies.len() > 3500 && m.daisies.iter().all(|d| d.at.y.abs() < 2.0), "seed {seed}: Wiese zu dünn oder schief");
            let Some(hill) = q.hill else {
                assert!(!exists(seed) && g.things.lift.is_none());
                continue;
            };
            let h = |p: Vec2| w.sample(p.x, p.y);
            let top = hill.place(0.0, LONG);
            assert!(h(top).0 > h(hill.place(0.0, 0.0)).0 + HIGH * 0.9, "seed {seed}: Berg zu niedrig");
            for s in [q.garage, q.cave, q.boat, q.tower, q.meadow] {
                assert!(flat(s.pos).distance(top) > FOOT + 8.0, "seed {seed}: Berg auf anderem Ort");
            }
            for z in -8..LONG as i32 {
                let p = h(hill.place(3.0, z as f32));
                assert!(p.0 > 1.0 && p.1 - p.0 < 0.1, "seed {seed}: Piste unterbrochen bei {z}");
            }
            let lift = g.things.lift.as_ref().unwrap();
            for k in 0..=1160 {
                let z = k as f32 * 0.1;
                let q = lift.spot.place(0.0, z);
                assert!(lift.height(z) - HANG > h(q).0 + 0.2, "seed {seed}: Sessel streift den Hang bei {z}");
            }
            println!("seed {seed}: Wiese {:.0} m, Talstation {:.0} m", flat(m.spot.pos).length(), flat(lift.spot.pos).length());
        }
    }

    /// Hineinwerfen, Engel machen, aufstehen; der Abdruck bleibt.
    #[test]
    fn daisies_keep_the_angel() {
        for seed in 0..4 {
            let mut g = Game::new(seed);
            let q = g.world.places().meadow;
            put(&mut g, q.place(1.0, -2.0), q.dir);
            assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Flop), "seed {seed}");
            let all = g.things.meadow.as_ref().unwrap().daisies.len();
            press(&mut g);
            let mut lay = 0.0f32;
            for _ in 0..120 * 6 {
                g.step_world(&Input::default());
                lay = lay.max(g.player.lie);
            }
            let m = g.things.meadow.as_ref().unwrap();
            assert!(lay > 0.99 && g.player.lie == 0.0 && g.player.state == State::Ground);
            assert!((40..all / 20).contains(&m.pressed()), "seed {seed}: {} platt", m.pressed());
            assert_eq!((m.angels, g.sports.angels, g.sports.points), (1, 1, 10));
            // Viele Engel: die ältesten Blumen stehen wieder auf
            let m = g.things.meadow.as_mut().unwrap();
            (0..20).for_each(|_| m.finish());
            assert_eq!(m.pressed(), 0);
        }
        // Arme und Beine sind als Flügel und Rock zu erkennen
        assert!(angel(vec2(0.8, -0.6), true) && !angel(vec2(0.8, -0.6), false) && !angel(vec2(0.7, 0.3), true));
    }

    /// Mit dem Lift hinauf, mit Ski und Schlitten hinunter.
    #[test]
    fn lift_up_and_slide_down() {
        for (k, seed) in (0..).filter(|s| exists(*s)).take(4).enumerate() {
            let tool = [Tool::Ski, Tool::Sled][k % 2];
            let mut g = Game::new(seed);
            let hill = g.world.places().hill.unwrap();
            let spot = g.things.lift.as_ref().unwrap().spot;
            put(&mut g, spot.place(-2.0, 1.5), spot.dir);
            assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Lift), "seed {seed}: kein Einstieg");
            press(&mut g);
            let mut sat = false;
            for i in 0..120 * 40 {
                if i % 30 == 0 {
                    g.stream(usize::MAX);
                }
                g.step_world(&Input::default());
                sat |= g.player.state == State::Lift;
                if sat && g.player.state == State::Ground {
                    break;
                }
            }
            let l = hill.local(flat(g.player.pos));
            assert!(sat && l.y > 110.0 && g.player.state == State::Ground, "seed {seed}: nicht oben, {l}");
            // Ohne Ausrüstung geht nichts
            assert!(!g.sports.owns(tool));
            (g.sports.ski, g.sports.sled) = (tool == Tool::Ski, tool == Tool::Sled);
            g.sports.tool = tool;
            put(&mut g, hill.place(0.0, 112.0), -hill.dir);
            let (from, points) = (g.player.pos.y, g.sports.points);
            press(&mut g);
            assert_eq!(g.player.state, State::Slide, "seed {seed}");
            let (mut fast, mut air) = (0.0f32, 0.0f32);
            for i in 0..120 * 40 {
                if i % 20 == 0 {
                    g.stream(usize::MAX);
                }
                let l = hill.local(flat(g.player.pos));
                // Auf der Piste halten, im Tal auslaufen lassen
                let dir = (-hill.dir * 8.0 - vec2(hill.dir.y, -hill.dir.x) * l.x).normalize();
                g.step_world(&Input { dir: if l.y > 5.0 { dir } else { Vec2::ZERO }, ..Default::default() });
                fast = fast.max(g.player.speed());
                air = air.max(g.player.pos.y - g.world.height(g.player.pos.x, g.player.pos.z));
                assert!(g.player.pos.is_finite());
                if l.y < 8.0 && g.player.speed() < 1.0 {
                    break;
                }
            }
            println!("{tool:?}: {:.0} km/h, Sprung {air:.1} m", fast * 3.6);
            assert!(from - g.player.pos.y > 30.0 && (10.0..32.0).contains(&fast), "seed {seed}: {fast} m/s, {} m tiefer", from - g.player.pos.y);
            assert!(air > 0.3, "seed {seed}: Schanze trägt nicht");
            if g.player.state == State::Slide {
                press(&mut g);
            }
            (0..240).for_each(|_| g.step_world(&Input::default()));
            let l = hill.local(flat(g.player.pos));
            // Im Auslauf kann eine Felswand kommen, dann klettert die Figur
            assert!(matches!(g.player.state, State::Ground | State::Climb), "seed {seed}: bei {l}, {} über Grund, {:?}, Neigung {}, Auflage {:?}", g.player.pos.y - g.world.height(g.player.pos.x, g.player.pos.z), g.player.vel, g.world.slope(g.player.pos.x, g.player.pos.z, 0.6), g.things.support(g.player.pos));
            assert!(g.sports.points >= points + 20 && g.sports.runs == 1, "seed {seed}: Abfahrt zählt nicht");
        }
    }

    /// Ski und Schlitten stecken im Gebüsch oder im Boden und kommen beide irgendwann zum Vorschein.
    #[test]
    fn gear_can_be_found() {
        for k in 0..4 {
            // Ohne Schneeberg bleiben sie verborgen
            let mut s = crate::sports::Sports::default();
            assert!((0..50).all(|n| !s.gear(hash(n, k, 5), Vec3::ZERO)));
            s.snowy = true;
            let mut n = 0;
            while !(s.ski && s.sled) {
                n += 1;
                s.gear(hash(n, k, 5), Vec3::ZERO);
                assert!(n < 20, "Welt {k}: nach {n} Stellen nicht beides");
            }
        }
    }

    /// Wildes Lenken auf dem ganzen Berg geht immer gut aus.
    #[test]
    fn wild_sliding_is_safe() {
        for seed in (0..).filter(|s| exists(*s)).take(4) {
            let mut g = Game::new(seed);
            let hill = g.world.places().hill.unwrap();
            (g.sports.ski, g.sports.sled) = (true, true);
            put(&mut g, hill.place(0.0, LONG), hill.dir);
            for i in 0..120 * 60 {
                if i % 20 == 0 {
                    g.stream(usize::MAX);
                }
                let h = hash(i / 50, 3, seed);
                if g.player.state == State::Ground {
                    g.sports.tool = if h.is_multiple_of(2) { Tool::Ski } else { Tool::Sled };
                }
                let a = unit(h) * 6.3;
                g.cam.yaw += 0.001;
                g.step(&Pad { mv: Vec2::from_angle(a), jump: h.is_multiple_of(5) && i % 50 == 0, act: g.player.state == State::Ground && i % 60 < 5, ..Default::default() });
                let p = g.player.pos;
                assert!(p.is_finite() && p.y >= g.world.height(p.x, p.z) - 0.01, "seed {seed}: {p}");
            }
        }
    }
}
