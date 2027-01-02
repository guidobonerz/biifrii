//! Das Kinderzimmer: Hier beginnt das Spiel, durch den Kleiderschrank geht es hinaus in die Welt.

use crate::game::{Camera, DT, Pad};
use crate::models::{Model, STEEL};
use crate::player::{Gesture, Player, State};
use crate::sports::{Noise, Sports};
use crate::world::{hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

/// Boden des Zimmers, weit über der Welt; dort rechnet niemand mit Wasser.
pub const FLOOR: Vec3 = vec3(0.0, 60.0, 0.0);
/// Halbe Breite, Höhe, halbe Tiefe
const ROOM: Vec3 = vec3(3.0, 2.7, 2.6);
const BODY: f32 = 0.27;
/// Schreibtisch: Mitte, halbe Maße der Platte
const DESK: (Vec3, Vec3) = (vec3(0.35, 0.76, -2.22), vec3(0.95, 0.025, 0.36));
/// Bett: Mitte, halbe Breite und Länge, Höhe der Matratze
const BED: (Vec3, f32, f32, f32) = (vec3(2.42, 0.0, 0.35), 0.52, 1.12, 0.50);
/// So schnell gehen die Schranktüren auf: langsam, solange sie quietschen
const SWING: f32 = 0.23;
/// Zwischenszene, wenn der Schrank aufgeht: erst glüht nur der Spalt, dann zwei Schnitte, dann Schluss
const GLEAM: f32 = 1.1;
const CUTS: [f32; 3] = [3.0, 5.2, 7.6];
/// Schrank: Mitte der Rückwand, Tiefe, halbe Breite, Höhe
const CLOSET: (Vec3, f32, f32, f32) = (vec3(-3.0, 0.0, -0.45), 0.72, 0.72, 2.15);
/// Fenster: Mitte, halbe Breite und Höhe
const PANE: (Vec3, f32, f32) = (vec3(0.35, 1.62, -2.6), 0.72, 0.48);

/// Hindernisse: Mitte und halbe Maße in der Ebene
const BLOCKS: [(Vec2, Vec2); 4] = [
    (vec2(0.35, -2.22), vec2(0.95, 0.38)),
    (vec2(2.42, 0.35), vec2(0.55, 1.18)),
    (vec2(-2.64, -0.45), vec2(0.36, 0.74)),
    (vec2(-1.55, -2.18), vec2(0.24, 0.24)),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Closet,
    Switch,
    Lamp,
    Note,
    Pen,
    /// Schubladen 0 bis 2 von oben, 3 ist die kleine Tür
    Drawer(usize),
    Window,
    Bed,
    Teddy,
    Door,
}

const THINGS: [Thing; 12] = [Thing::Closet, Thing::Note, Thing::Pen, Thing::Lamp, Thing::Drawer(0), Thing::Drawer(1), Thing::Drawer(2), Thing::Drawer(3), Thing::Bed, Thing::Teddy, Thing::Switch, Thing::Door];

impl Thing {
    /// Ort im Zimmer, dort schwebt auch die Marke.
    fn at(self) -> Vec3 {
        match self {
            Thing::Closet => vec3(-2.25, 1.35, -0.45),
            Thing::Switch => vec3(0.62, 1.20, 2.55),
            Thing::Lamp => vec3(-0.35, 1.12, -2.25),
            Thing::Note => vec3(0.18, 0.86, -2.05),
            Thing::Pen => vec3(0.55, 0.86, -2.05),
            Thing::Drawer(k) if k < 3 => vec3(0.98, 0.64 - 0.21 * k as f32, -1.82),
            Thing::Drawer(_) => vec3(-0.28, 0.40, -1.82),
            Thing::Window => PANE.0,
            Thing::Bed => vec3(2.25, 0.62, 0.75),
            Thing::Teddy => vec3(2.20, 0.80, -0.30),
            Thing::Door => vec3(-0.35, 1.10, 2.55),
        }
    }
}

pub struct Den {
    /// Deckenlicht und Schreibtischlampe
    pub light: bool,
    pub lamp: bool,
    /// Drei Schubladen und die kleine Tür: gewollt, tatsächlich offen (0..1), schon geleert
    want: [bool; 4],
    pub open: [f32; 4],
    empty: [bool; 4],
    /// Schranktüren (0..1)
    pub closet: f32,
    opened: bool,
    /// Zwischenszene: So lange läuft sie schon
    pub show: Option<f32>,
    /// Geht gerade durch den Schrank
    leaving: Option<f32>,
    /// Liegt im Bett
    pub asleep: bool,
    /// Der Zettel liegt groß vor der Nase
    pub reading: bool,
    pub spell: crate::spell::Spell,
    /// Das Zauberwort steht auf dem Zettel, der Schrank ist frei
    pub solved: bool,
    /// Was die Aktionstaste nimmt, und ob es noch anderes gäbe
    pub now: Option<Thing>,
    pub more: bool,
    held: bool,
    /// Hierhin in der Welt führt der Schrank
    pub back: (Vec3, Vec2),
    tick: i32,
}

impl Default for Den {
    fn default() -> Self {
        Den { light: false, lamp: false, want: [false; 4], open: [0.0; 4], empty: [false; 4], closet: 0.0, opened: false, show: None, leaving: None, asleep: false, reading: false, spell: Default::default(), solved: false, now: None, more: false, held: true, back: (Vec3::ZERO, vec2(0.0, -1.0)), tick: 0 }
    }
}

impl Den {
    /// Beschriftung der Aktionstaste.
    pub fn offer(&self) -> &'static str {
        if self.leaving.is_some() || self.show.is_some() {
            return "";
        }
        if self.reading {
            return "WEGLEGEN";
        }
        if self.asleep {
            return "AUFSTEHEN";
        }
        match self.now {
            // Durch den offenen Schrank geht man einfach hindurch
            Some(Thing::Closet) if self.opened => "",
            Some(Thing::Closet) => "KLEIDERSCHRANK ÖFFNEN",
            Some(Thing::Switch) if self.light => "LICHT AUS",
            Some(Thing::Switch) => "LICHT AN",
            Some(Thing::Lamp) if self.lamp => "LAMPE AUS",
            Some(Thing::Lamp) => "LAMPE AN",
            Some(Thing::Note) => "ZETTEL LESEN",
            Some(Thing::Pen) => "MIT DEM STIFT MALEN",
            Some(Thing::Drawer(3)) if self.want[3] => "KLEINE TÜR SCHLIESSEN",
            Some(Thing::Drawer(3)) => "KLEINE TÜR ÖFFNEN",
            Some(Thing::Drawer(k)) if self.want[k] => "SCHUBLADE SCHLIESSEN",
            Some(Thing::Drawer(0)) => "OBERE SCHUBLADE ÖFFNEN",
            Some(Thing::Drawer(1)) => "MITTLERE SCHUBLADE ÖFFNEN",
            Some(Thing::Drawer(_)) => "UNTERE SCHUBLADE ÖFFNEN",
            Some(Thing::Window) => "AUS DEM FENSTER SEHEN",
            Some(Thing::Bed) => "INS BETT LEGEN",
            Some(Thing::Teddy) => "TEDDY DRÜCKEN",
            Some(Thing::Door) => "ZIMMERTÜR ÖFFNEN",
            None => "",
        }
    }

    /// Der Zettel liegt vor der Nase und wartet auf das Zauberwort.
    pub fn writing(&self) -> bool {
        self.reading && !self.solved
    }

    /// Ein Bild lang schreiben; das richtige Wort öffnet den Schrank.
    pub fn write(&mut self, q: &crate::spell::Quill, l: crate::lang::Lang, s: &mut Sports) {
        match self.spell.write(q, l) {
            Some(true) => {
                self.reading = false;
                self.unlock(s);
            }
            Some(false) => s.noises.push(Noise::Crack),
            None => {}
        }
    }

    pub fn unlock(&mut self, s: &mut Sports) {
        (self.solved, self.opened, self.show) = (true, true, Some(0.0));
        s.noises.push(Noise::Creak);
        s.message = Some(("WAS IST DAS FÜR EIN LICHT?".to_string(), 2.8));
    }

    pub fn mark(&self) -> Option<Vec3> {
        (!self.reading && !self.asleep && self.leaving.is_none() && self.show.is_none()).then_some(self.now).flatten().map(|t| FLOOR + t.at())
    }

    /// Wie grau das Zimmer ist: Nur der offene Schrank bringt etwas Farbe herein.
    pub fn grey(&self) -> f32 {
        0.94 - 0.44 * self.closet
    }

    /// Dunkelheit im Zimmer und warmer Schein.
    pub fn gloom(&self) -> (f32, Vec3) {
        let lamps = self.lamp as i32 as f32;
        let dark = if self.light { 0.12 } else { 0.62 - 0.12 * lamps };
        (dark - 0.10 * self.closet, vec3(0.42, 0.41, 0.38) * lamps * if self.light { 0.15 } else { 0.75 } + vec3(0.40, 0.42, 0.22) * self.closet)
    }

    /// Stellt die Figur ins Zimmer: beim ersten Mal ans Bett, sonst vor den Schrank.
    pub fn enter(&mut self, p: &mut Player, cam: &mut Camera, first: bool) {
        self.back = (p.pos, p.face);
        (self.opened, self.leaving, self.asleep, self.reading, self.held) = (!first, None, false, false, true);
        // Wer von draußen kommt, kennt den Weg
        self.solved |= !first;
        self.show = None;
        self.closet = !first as i32 as f32;
        let (at, face) = if first { (vec3(1.2, 0.0, 0.9), vec2(-0.75, -0.66)) } else { (vec3(-1.75, 0.0, -0.45), vec2(1.0, 0.0)) };
        p.enter(State::Ground);
        (p.pos, p.vel, p.face) = (FLOOR + at, Vec3::ZERO, face.normalize());
        (p.trip, p.lie, p.roll, p.spin, p.canopy, p.flight) = (None, 0.0, 0.0, 0.0, 0.0, 0.0);
        (p.suit, p.pilot, p.coat) = (false, false, false);
        (cam.yaw, cam.pitch, cam.dist) = (p.face.x.atan2(-p.face.y), 0.34, 2.6);
        cam.focus = p.pos + Vec3::Y * 1.15;
        self.film(cam, p, &Pad::default());
    }

    fn film(&self, cam: &mut Camera, p: &Player, pad: &Pad) {
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.20, 1.10);
        let want = p.pos + Vec3::Y * if self.asleep { 0.5 } else { 1.12 };
        cam.focus += (want - cam.focus) * (1.0 - (-10.0 * DT).exp());
        cam.fov = 1.05;
        let f = cam.forward();
        let eye = cam.focus - vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos()) * 2.9;
        // Im Zimmer bleiben: an der Wand entlang gleiten statt hindurch
        let (lo, hi) = (FLOOR + vec3(-ROOM.x, 0.0, -ROOM.z) + vec3(0.25, 0.35, 0.25), FLOOR + ROOM - vec3(0.25, 0.30, 0.25));
        cam.eye = eye.clamp(lo, hi);
    }

    /// Ein Zeitschritt im Zimmer; `true`: Die Figur ist durch den Schrank gegangen.
    pub fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, pad: &Pad, time: f32) -> bool {
        self.tick += 1;
        p.gesture = Gesture::None;
        for k in 0..4 {
            let to = self.want[k] as i32 as f32;
            self.open[k] += (to - self.open[k]).clamp(-2.6 * DT, 2.6 * DT);
        }
        let to = (self.opened && self.show.is_none_or(|t| t > GLEAM)) as i32 as f32;
        self.closet += (to - self.closet).clamp(-SWING * DT, SWING * DT);
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        if let Some(t) = self.show {
            self.reveal(t + DT, press || pad.jump, p, s, cam);
            return false;
        }
        if let Some(t) = &mut self.leaving {
            // Hinein ins Licht
            *t += DT;
            let to = FLOOR + vec3(CLOSET.0.x + 0.25, 0.0, CLOSET.0.z);
            let d = to - p.pos;
            p.face = vec2(d.x, d.z).normalize_or(vec2(-1.0, 0.0));
            p.vel = vec3(p.face.x, 0.0, p.face.y) * 2.2;
            p.pos += p.vel * DT;
            p.anim += 2.2 * DT;
            let over = *t > 0.62;
            self.film(cam, p, &Pad::default());
            return over;
        }
        if self.asleep || self.reading {
            p.vel = Vec3::ZERO;
            if press || pad.jump {
                if self.asleep {
                    p.pos = FLOOR + vec3(1.55, 0.0, 0.5);
                    (p.lie, p.face) = (0.0, vec2(-1.0, 0.0));
                }
                (self.asleep, self.reading) = (false, false);
                s.noises.push(Noise::Rustle);
            }
            self.film(cam, p, pad);
            return false;
        }
        self.walk(p, cam, pad);
        if self.passing(p, cam, pad) {
            self.use_it(Thing::Closet, p, s);
            self.film(cam, p, pad);
            return false;
        }
        self.choose(p, pad.cycle, time);
        if press && let Some(t) = self.now {
            self.use_it(t, p, s);
        }
        self.film(cam, p, pad);
        false
    }

    /// Zwischenszene wie im Trailer: Licht dringt durch den Spalt, die Türen schwingen auf, Blüten wehen herein.
    fn reveal(&mut self, t: f32, skip: bool, p: &mut Player, s: &mut Sports, cam: &mut Camera) {
        let c = CLOSET.0;
        let was = t - DT;
        self.show = Some(t);
        for (at, n) in [(GLEAM, Noise::Creak), (CUTS[0], Noise::Found), (CUTS[1], Noise::Rustle)] {
            if was < at && t >= at {
                s.noises.push(n);
            }
        }
        // Die Figur steht vor dem Schrank und geht staunend einen Schritt näher
        let near = smooth(CUTS[0] + 0.5, CUTS[1], t);
        let pace = if (CUTS[0] + 0.5..CUTS[1]).contains(&t) { 0.28 } else { 0.0 };
        (p.pos, p.face) = (FLOOR + vec3(-0.85 - 0.40 * near, 0.0, c.z), vec2(-1.0, 0.0));
        p.vel = vec3(-pace, 0.0, 0.0);
        p.anim += pace * DT;
        p.lean = Vec2::ZERO;
        let (eye, focus, fov) = if t < CUTS[0] {
            // Totale quer durchs Zimmer, langsam heran
            let k = smooth(0.0, CUTS[0], t);
            (vec3(1.75, 1.55, 2.25).lerp(vec3(1.25, 1.42, 1.90), k), vec3(-1.25, 1.02, -0.70), 0.98)
        } else if t < CUTS[1] {
            // Über die Schulter in die Öffnung
            let k = smooth(CUTS[0], CUTS[1], t);
            (vec3(1.05, 1.30, 0.55).lerp(vec3(0.55, 1.42, 0.30), k), vec3(-2.5, 1.02, c.z), 0.92)
        } else {
            // Gegenschuss aus dem Schrank ins Gesicht
            let k = smooth(CUTS[1], CUTS[2], t);
            (vec3(-2.45, 1.18, c.z + 0.30).lerp(vec3(-2.60, 1.24, c.z + 0.16), k), p.pos - FLOOR + vec3(0.0, 1.12, 0.0), 0.86)
        };
        (cam.eye, cam.focus, cam.fov) = (FLOOR + eye, FLOOR + focus, fov);
        if t > CUTS[2] || (skip && t > 0.6) {
            (self.show, self.closet) = (None, 1.0);
            // Auch wer überspringt, steht danach direkt vor der Öffnung
            p.pos = FLOOR + vec3(-1.25, 0.0, c.z);
            p.vel = Vec3::ZERO;
            (cam.yaw, cam.pitch) = (p.face.x.atan2(-p.face.y), 0.24);
            cam.focus = p.pos + Vec3::Y * 1.12;
            self.film(cam, p, &Pad::default());
        }
    }

    /// Läuft die Figur gerade in den offenen Schrank hinein?
    fn passing(&self, p: &Player, cam: &Camera, pad: &Pad) -> bool {
        let dir = cam.right() * pad.mv.x - cam.forward() * pad.mv.y;
        let (c, at) = (CLOSET.0, p.pos - FLOOR);
        self.opened && self.closet >= 0.6 && dir.x < -0.3 && at.x < c.x + CLOSET.1 + BODY + 0.10 && (at.z - c.z).abs() < CLOSET.2
    }

    fn walk(&self, p: &mut Player, cam: &Camera, pad: &Pad) {
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let want = dir * if pad.run { 3.3 } else { 1.7 };
        let v = vec2(p.vel.x, p.vel.z);
        let v = v + (want - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let mut q = vec2(p.pos.x, p.pos.z) + v * DT;
        for (mid, half) in BLOCKS {
            let near = q.clamp(mid - half, mid + half);
            let d = q - near;
            if d == Vec2::ZERO {
                // Mitten im Möbel: zur Zimmermitte hinaus
                q += (Vec2::ZERO - q).normalize_or(Vec2::X) * 3.0 * DT;
            } else if d.length() < BODY {
                q = near + d.normalize() * BODY;
            }
        }
        let far = vec2(ROOM.x, ROOM.z) - BODY;
        q = q.clamp(-far, far);
        let moved = q - vec2(p.pos.x, p.pos.z);
        p.pos = vec3(q.x, FLOOR.y, q.y);
        p.vel = vec3(moved.x, 0.0, moved.y) / DT;
        p.anim += moved.length();
        p.lean = Vec2::ZERO;
    }

    /// Das nächstliegende Ding vor der Figur, mit dem Mausrad auch eins daneben.
    fn choose(&mut self, p: &Player, cycle: i32, _time: f32) {
        let here = vec2(p.pos.x, p.pos.z);
        let rate = |t: Thing| {
            let at = t.at();
            let d = vec2(at.x, at.z) - here;
            let off = p.face.angle_between(d).abs();
            let reach = if matches!(t, Thing::Window) { 1.5 } else { 1.25 };
            // Hohes und Niedriges eine Spur nach hinten
            (d.length() < reach && off < 1.0).then(|| d.length() * 0.6 + off + 0.05 * (at.y - 0.9).abs())
        };
        let mut all: Vec<(f32, Thing)> = THINGS.into_iter().chain([Thing::Window]).filter_map(|t| Some((rate(t)?, t))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.more = all.len() > 1;
        let kept = self.now.and_then(|t| all.iter().position(|q| q.1 == t));
        // Wer stehen bleibt, behält seine Wahl
        self.now = match kept {
            Some(k) if cycle != 0 => Some(all[(k as i32 + cycle).rem_euclid(all.len() as i32) as usize].1),
            Some(k) if p.speed() < 0.3 => Some(all[k].1),
            _ => all.first().map(|q| q.1),
        };
    }

    fn use_it(&mut self, t: Thing, p: &mut Player, s: &mut Sports) {
        let say = |s: &mut Sports, m: &str| s.message = Some((m.to_string(), 2.8));
        match t {
            // Erst müssen die Türen weit genug offen stehen
            Thing::Closet if self.opened && self.closet < 0.6 => {}
            Thing::Closet if self.opened => {
                self.leaving = Some(0.0);
                s.noises.push(Noise::Whistle);
            }
            Thing::Closet => {
                s.noises.push(Noise::Clang);
                say(s, "ER KLEMMT. ODER HÖRT ER AUF EIN WORT?");
            }
            Thing::Switch => {
                self.light = !self.light;
                s.noises.push(Noise::Pop);
            }
            Thing::Lamp => {
                self.lamp = !self.lamp;
                s.noises.push(Noise::Pop);
            }
            Thing::Note => {
                self.reading = true;
                self.spell.open();
                s.message = None;
                s.noises.push(Noise::Rustle);
            }
            Thing::Pen => {
                p.girl = !p.girl;
                s.noises.push(Noise::Rustle);
                say(s, if p.girl { "JETZT BIST DU EIN MÄDCHEN!" } else { "JETZT BIST DU EIN JUNGE!" });
            }
            Thing::Drawer(k) => {
                self.want[k] = !self.want[k];
                s.noises.push(if k == 3 { Noise::Crack } else { Noise::Rustle });
                if self.want[k] && !std::mem::replace(&mut self.empty[k], true) {
                    match k {
                        0 => {
                            s.matches += 3;
                            say(s, "DREI ZÜNDHÖLZER!");
                        }
                        2 => {
                            s.drinks += 1;
                            say(s, "EIN ENERGYDRINK!");
                        }
                        3 => {
                            s.spray += crate::sports::FILL;
                            say(s, "EINE SPRÜHDOSE! WOZU DIE WOHL GUT IST?");
                        }
                        _ => say(s, "NUR KRÜMEL UND EIN ALTES PFLASTER."),
                    }
                    if k != 1 {
                        s.noises.push(Noise::Found);
                    }
                } else if self.want[k] {
                    say(s, "LEER.");
                }
            }
            Thing::Window => say(s, "REGEN. WIE IMMER."),
            Thing::Bed => {
                self.asleep = true;
                (p.pos, p.vel, p.lie) = (FLOOR + vec3(BED.0.x, BED.3 + 0.02, BED.0.z + 0.05), Vec3::ZERO, 1.0);
                p.face = vec2(0.0, 1.0);
                s.noises.push(Noise::Rustle);
                say(s, "DU BIST KEIN BISSCHEN MÜDE.");
            }
            Thing::Teddy => {
                s.noises.push(Noise::Squeak);
                say(s, "WENIGSTENS EINER HÖRT ZU.");
            }
            Thing::Door => {
                s.noises.push(Noise::Crack);
                say(s, "ABGESCHLOSSEN. STUBENARREST.");
            }
        }
    }

    /// Bewegliche Teile: Nummer aus `parts` und Lage im Zimmer.
    pub fn frames(&self) -> Vec<(usize, Mat4)> {
        let ease = |k: f32| k * k * (3.0 - 2.0 * k);
        let at = |v: Vec3| Mat4::from_translation(FLOOR + v);
        let swing = |v: Vec3, a: f32| at(v) * Mat4::from_rotation_y(a);
        let (c, w) = (CLOSET.0, CLOSET.2);
        let a = 1.95 * ease(self.closet);
        let mut out = vec![(0, at(Vec3::ZERO)), (1, swing(vec3(c.x + CLOSET.1, 0.0, c.z - w), a)), (2, swing(vec3(c.x + CLOSET.1, 0.0, c.z + w), -a))];
        for k in 0..3 {
            out.push((3, at(vec3(0.98, 0.64 - 0.21 * k as f32, -1.88 + 0.30 * ease(self.open[k])))));
        }
        out.push((4, swing(vec3(-0.55, 0.40, -1.86), -1.9 * ease(self.open[3]))));
        out
    }

    /// Licht und Blüten der Zwischenszene.
    fn shine(&self, out: &mut Vec<([Vec3; 4], Glow, f32)>) {
        let Some(t) = self.show else { return };
        let c = CLOSET.0;
        let front = c.x + CLOSET.1 + 0.03;
        let bright = smooth(0.1, GLEAM, t) * (1.0 + 0.10 * (t * 9.0).sin());
        if self.closet < 0.12 {
            // Erst glüht nur der Spalt zwischen den Türen
            let w = 0.008 + 0.010 * bright;
            out.push(([vec3(front, 2.06, c.z + w), vec3(front, 2.06, c.z - w), vec3(front, 0.10, c.z - w), vec3(front, 0.10, c.z + w)].map(|p| p + FLOOR), Glow::Sun, 1.1 * bright));
        }
        // Strahlen fächern aus der Öffnung ins Zimmer
        let gap = 0.01 + 0.55 * smooth(0.0, 0.8, self.closet);
        let fade = bright * (1.0 - 0.75 * smooth(0.5, 1.0, self.closet));
        for k in 0..11 {
            let u = |n: i32| unit(hash(k, n, 61));
            let a = (k as f32 / 10.0 - 0.5) * 1.9 + 0.05 * (t * (0.5 + u(1)) + k as f32).sin();
            let from = vec3(front, 0.45 + 1.3 * u(2), c.z + gap * (k as f32 / 5.0 - 1.0) * 0.9);
            let long = 1.5 + 1.3 * u(3);
            let to = from + vec3(a.cos(), 0.75 * (u(4) - 0.62), a.sin()) * long;
            let (r, far) = (Vec3::Y * 0.015, Vec3::Y * (0.06 + 0.10 * u(5)));
            out.push(([from + r, to + far, to - far, from - r].map(|p| p + FLOOR), Glow::Beam, (0.30 + 0.30 * u(6)) * fade));
        }
        // Beim Aufgehen ist die Öffnung zuerst reines Licht
        let blaze = bright * (1.0 - smooth(0.25, 0.75, self.closet));
        let (x, w) = (front - 0.22, 0.66);
        for s in [-1.0, 1.0] {
            let (mid, side) = (c.z, c.z + w * s);
            out.push(([vec3(x, 2.08, mid), vec3(x, 2.08, side), vec3(x, 0.08, side), vec3(x, 0.08, mid)].map(|p| p + FLOOR), Glow::Beam, 1.7 * blaze));
        }
        // Schein um den Spalt herum
        for (r, a) in [(0.05, 0.40), (0.20, 0.14)] {
            for s in [-1.0, 1.0] {
                let (x, side) = (front + 0.03, c.z + (gap + r) * s);
                out.push(([vec3(x, 2.10, c.z), vec3(x, 2.10, side), vec3(x, 0.05, side), vec3(x, 0.05, c.z)].map(|p| p + FLOOR), Glow::Beam, a * blaze));
            }
        }
        // Blütenblätter und Laub wehen an der Figur vorbei
        for k in 0..120 {
            let u = |n: i32| unit(hash(k, n, 67));
            let s = t - 2.3 - 4.4 * u(1);
            if !(0.0..3.4).contains(&s) {
                continue;
            }
            let (push, a) = (0.75 + 0.8 * u(2), s * (1.5 + 1.5 * u(3)) + 9.0 * u(4));
            let y = (0.45 + 1.35 * u(5) + 0.10 * (a * 1.3).sin() - 0.05 * s * s).max(0.03);
            let at = vec3(c.x + 0.30 + push * s, y, c.z + (u(6) - 0.5) * (0.9 + 0.55 * s) + 0.16 * a.sin());
            let (q, size) = (Quat::from_rotation_y(a * 1.7) * Quat::from_rotation_x(a * 2.3), (0.014 + 0.012 * u(7)) * smooth(0.0, 0.3, s) * smooth(3.4, 2.8, s));
            let (i, j) = (q * Vec3::X * size * 1.5, q * Vec3::Y * size);
            out.push(([at - i + j, at + i + j, at + i - j, at - i - j].map(|p| p + FLOOR), [Glow::Petal, Glow::Petal, Glow::Sun, Glow::Leaf][k as usize % 4], 1.1));
        }
    }

    /// Selbst leuchtende Flächen: Ecken, Farbe, Deckkraft.
    pub fn glows(&self, time: f32) -> Vec<([Vec3; 4], Glow, f32)> {
        let mut out = Vec::new();
        // Draußen fällt dichter Regen
        out.extend(crate::pick::rain(FLOOR + vec3(PANE.0.x, 3.6, -3.0), vec3(3.4, 4.2, 3.4), 260, 0.011, time));
        // Tropfen kriechen die Scheibe hinab, halten inne und laufen weiter
        for k in 0..26 {
            let h = hash(k, 9, 78);
            let u = (time * (0.05 + 0.07 * unit(h)) + unit(h >> 8)).fract();
            let run = u + 0.045 * (u * 19.0 + k as f32).sin();
            let x = PANE.0.x + (unit(h.rotate_left(9)) * 2.0 - 1.0) * (PANE.1 - 0.07) + 0.012 * (run * 23.0).sin();
            let y = PANE.0.y + PANE.2 - 0.06 - run.clamp(0.0, 1.0) * (2.0 * PANE.2 - 0.14);
            let (w, l) = (0.0065 + 0.004 * unit(h >> 3), 0.022 + 0.05 * unit(h >> 14));
            out.push(([vec3(x - w, y + l, -2.585), vec3(x + w, y + l, -2.585), vec3(x + w, y, -2.585), vec3(x - w, y, -2.585)].map(|p| p + FLOOR), Glow::Rain, 0.9));
        }
        self.shine(&mut out);
        let c = CLOSET.0;
        let quad = |a: Vec3, b: Vec3, up: f32| [a + Vec3::Y * up, b + Vec3::Y * up, b, a].map(|p| p + FLOOR);
        if self.closet > 0.01 {
            // Hinter den Türen: Wiese, Hügel, Himmel und Sonne
            let x = c.x + 0.06;
            let (l, r) = (c.z + 0.64, c.z - 0.64);
            let at = |z: f32, y: f32| vec3(x, y, z);
            out.push((quad(at(l, 0.10), at(r, 0.10), 0.62), Glow::Grass, 1.1));
            out.push((quad(at(l, 0.72), at(r, 0.72), 1.32), Glow::Sky, 1.1));
            for k in 0..5 {
                let (z, h) = (r + 0.16 + k as f32 * 0.24, 0.10 + 0.09 * ((k * 3) % 4) as f32);
                out.push((quad(vec3(x + 0.01, 0.70, z + 0.17), vec3(x + 0.01, 0.70, z - 0.17), h), Glow::Leaf, 1.1));
            }
            // Wolken, ein Baum und Blumen auf der Wiese
            for (z, y, w, h) in [(-0.34, 1.60, 0.17, 0.07), (-0.28, 1.66, 0.09, 0.06), (0.12, 1.26, 0.15, 0.06), (0.18, 1.31, 0.08, 0.05)] {
                let z = c.z + z + 0.02 * (time * 0.4).sin();
                out.push((quad(vec3(x + 0.008, y, z + w), vec3(x + 0.008, y, z - w), h), Glow::Pale, 1.1));
            }
            out.push((quad(vec3(x + 0.03, 0.62, c.z - 0.24), vec3(x + 0.03, 0.62, c.z - 0.30), 0.44), Glow::Bark, 1.1));
            for (z, y, w, h) in [(-0.27, 0.98, 0.22, 0.20), (-0.27, 1.10, 0.14, 0.18)] {
                out.push((quad(vec3(x + 0.035, y, c.z + z + w), vec3(x + 0.035, y, c.z + z - w), h), Glow::Leaf, 1.1));
            }
            for k in 0..22 {
                let u = |n: i32| unit(hash(k, n, 83));
                let (z, y) = (c.z + (u(1) * 2.0 - 1.0) * 0.60, 0.14 + 0.50 * u(2));
                let r = 0.022 - 0.018 * (y - 0.14);
                out.push((quad(vec3(x + 0.04, y, z + r), vec3(x + 0.04, y, z - r), 2.0 * r), [Glow::Petal, Glow::Sun, Glow::Pale][k as usize % 3], 1.1));
            }
            out.push((quad(vec3(x + 0.01, 1.52, c.z + 0.36), vec3(x + 0.01, 1.52, c.z + 0.10), 0.26), Glow::Sun, 1.1));
            // Lichtschein auf dem Boden davor
            let k = self.closet;
            let front = c.x + CLOSET.1 + 0.02;
            for (long, a) in [(1.7, 0.16), (1.1, 0.20)] {
                let beat = a * k * (1.0 + 0.12 * (time * 2.1).sin());
                out.push(([vec3(front, 0.012, c.z - 0.62), vec3(front + long, 0.012, c.z - 0.95), vec3(front + long, 0.012, c.z + 0.95), vec3(front, 0.012, c.z + 0.62)].map(|p| p + FLOOR), Glow::Sun, beat));
            }
        }
        if self.light {
            let y = ROOM.y - 0.42;
            for (a, b) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X)] {
                let _ = b;
                out.push((quad(vec3(0.0, y - 0.05, 0.0) - a * 0.055, vec3(0.0, y - 0.05, 0.0) + a * 0.055, 0.11), Glow::Pale, 1.1));
            }
        }
        if self.lamp {
            out.push(([vec3(-0.45, 0.80, -2.35), vec3(0.20, 0.80, -2.35), vec3(0.20, 0.80, -1.90), vec3(-0.45, 0.80, -1.90)].map(|p| p + FLOOR), Glow::Pale, 0.22));
            out.push((quad(vec3(-0.30, 1.02, -2.10), vec3(-0.16, 1.02, -2.10), 0.07), Glow::Pale, 1.1));
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glow {
    Sky,
    Grass,
    Leaf,
    Sun,
    /// Lampenlicht und Regen im grauen Zimmer
    Pale,
    Rain,
    Petal,
    Bark,
    /// Durchscheinendes Licht: erst Ecken 0 und 3, dort ist es am hellsten
    Beam,
}

const PAPER: Vec3 = vec3(0.50, 0.52, 0.49);
const TRIM: Vec3 = vec3(0.42, 0.40, 0.38);
const PINE: Vec3 = vec3(0.47, 0.36, 0.27);
const WHITE: Vec3 = vec3(0.68, 0.68, 0.66);

/// Körper: Zimmer mit allem Festen, zwei Schranktüren, Schublade, kleine Tür.
pub fn parts() -> Vec<Model> {
    let leaf = |s: f32| {
        // Angel im Ursprung, Tür geht nach `s`
        let mut m = Model::default();
        let (w, h) = (CLOSET.2, CLOSET.3);
        m.cuboid(vec3(0.02, h / 2.0 + 0.03, s * w / 2.0), vec3(0.022, h / 2.0 - 0.09, w / 2.0 - 0.012), PINE * 0.92);
        for y in [0.62, 1.52] {
            m.cuboid(vec3(0.046, y, s * w / 2.0), vec3(0.008, 0.36, w / 2.0 - 0.12), PINE * 0.80);
        }
        m.blob(vec3(0.075, 1.08, s * (w - 0.09)), Vec3::splat(0.030), 0.0, 2, false, STEEL * 0.8, 0.0, 1);
        m
    };
    let (left, right) = (leaf(1.0), leaf(-1.0));
    let mut drawer = Model::default();
    drawer.cuboid(vec3(0.0, 0.0, 0.0), vec3(0.27, 0.092, 0.014), PINE * 1.02);
    drawer.cuboid(vec3(0.0, -0.06, -0.20), vec3(0.24, 0.010, 0.19), PINE * 0.7);
    for s in [-1.0, 1.0] {
        drawer.cuboid(vec3(s * 0.24, -0.01, -0.20), vec3(0.010, 0.055, 0.19), PINE * 0.8);
    }
    drawer.blob(vec3(0.0, 0.0, 0.032), Vec3::splat(0.022), 0.0, 2, false, STEEL * 0.8, 0.0, 1);
    let mut hatch = Model::default();
    hatch.cuboid(vec3(0.27, 0.0, 0.0), vec3(0.262, 0.30, 0.014), PINE * 1.02);
    hatch.cuboid(vec3(0.27, 0.0, 0.016), vec3(0.18, 0.21, 0.006), PINE * 0.86);
    hatch.blob(vec3(0.48, 0.02, 0.034), Vec3::splat(0.022), 0.0, 2, false, STEEL * 0.8, 0.0, 1);
    vec![room(), left, right, drawer, hatch, crate::pick::stage()]
}

fn room() -> Model {
    let mut m = Model::default();
    let r = ROOM;
    // Dielen
    for i in 0..26 {
        let z = -r.z + 0.1 + i as f32 * 0.2;
        let k = hash(i, 3, 5);
        let cut = -1.6 + 3.2 * unit(k);
        let c = vec3(0.34, 0.28, 0.24);
        m.cuboid(vec3((-r.x + cut) / 2.0, -0.05, z), vec3((cut + r.x) / 2.0 - 0.006, 0.05, 0.094), c * (0.84 + 0.2 * unit(k >> 4)));
        m.cuboid(vec3((r.x + cut) / 2.0, -0.05, z), vec3((r.x - cut) / 2.0 - 0.006, 0.05, 0.094), c * (0.84 + 0.2 * unit(k >> 9)));
    }
    m.cuboid(vec3(0.0, -0.12, 0.0), vec3(r.x, 0.04, r.z), vec3(0.12, 0.10, 0.09));
    // Decke mit nackter Glühbirne
    m.cuboid(vec3(0.0, r.y + 0.05, 0.0), vec3(r.x, 0.05, r.z), vec3(0.60, 0.60, 0.58));
    m.rod(vec3(0.0, r.y, 0.0), vec3(0.0, r.y - 0.34, 0.0), 0.008, 0.008, 5, vec3(0.1, 0.1, 0.1), 0.0);
    m.rod(vec3(0.0, r.y - 0.34, 0.0), vec3(0.0, r.y - 0.40, 0.0), 0.025, 0.025, 8, vec3(0.16, 0.16, 0.18), 0.0);
    m.blob(vec3(0.0, r.y - 0.45, 0.0), Vec3::splat(0.05), 0.0, 2, false, vec3(0.75, 0.74, 0.66), 0.0, 1);
    // Tapete in Streifen, das Fenster bleibt frei
    let wide = 0.25;
    let paper = |m: &mut Model, at: Vec3, along: Vec3, out: Vec3, low: f32, high: f32, k: i32| {
        let old = 0.93 + 0.10 * unit(hash(k, 7, 9));
        let c = if k % 2 == 0 { PAPER } else { PAPER * vec3(0.90, 0.90, 0.93) } * old;
        m.block(vec3(at.x, (low + high) / 2.0, at.z) + out * 0.05, along * wide / 2.0, Vec3::Y * ((high - low) / 2.0), out * 0.05, c);
    };
    for i in 0..24 {
        let x = -r.x + wide * (i as f32 + 0.5);
        let hole = (x - PANE.0.x).abs() < PANE.1;
        for (low, high) in if hole { vec![(0.0, PANE.0.y - PANE.2), (PANE.0.y + PANE.2, r.y)] } else { vec![(0.0, r.y)] } {
            paper(&mut m, vec3(x, 0.0, -r.z), Vec3::X, -Vec3::Z, low, high, i);
        }
        paper(&mut m, vec3(x, 0.0, r.z), Vec3::X, Vec3::Z, 0.0, r.y, i + 30);
    }
    for i in 0..21 {
        let z = -r.z + 0.124 + 0.248 * i as f32;
        paper(&mut m, vec3(-r.x, 0.0, z), Vec3::Z, -Vec3::X, 0.0, r.y, i + 60);
        paper(&mut m, vec3(r.x, 0.0, z), Vec3::Z, Vec3::X, 0.0, r.y, i + 90);
    }
    // Fußleisten
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(0.0, 0.05, s * (r.z - 0.015)), vec3(r.x, 0.05, 0.015), TRIM);
        m.cuboid(vec3(s * (r.x - 0.015), 0.05, 0.0), vec3(0.015, 0.05, r.z), TRIM);
    }
    // Wasserfleck an der Decke, Riss in der Wand
    m.disc(vec3(-1.7, r.y - 0.004, 1.3), -Vec3::Y, 0.42, 11, vec3(0.50, 0.47, 0.40), 0.6);
    for (a, b) in [((-0.9, 2.5), (-0.8, 2.2)), ((-0.8, 2.2), (-0.92, 2.0)), ((-0.92, 2.0), (-0.84, 1.8))] {
        m.rod(vec3(a.0, a.1, -r.z + 0.004), vec3(b.0, b.1, -r.z + 0.004), 0.008, 0.005, 4, vec3(0.25, 0.25, 0.25), 0.0);
    }
    window(&mut m);
    desk(&mut m);
    bed(&mut m);
    closet(&mut m);
    // Zimmertür und Lichtschalter
    let z = r.z - 0.02;
    m.cuboid(vec3(-0.35, 1.02, z), vec3(0.46, 1.02, 0.02), WHITE * 0.86);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(-0.35 + s * 0.50, 1.04, z), vec3(0.05, 1.06, 0.035), TRIM * 1.1);
        for y in [0.52, 1.48] {
            m.cuboid(vec3(-0.35 + s * 0.20, y, z - 0.02), vec3(0.14, 0.36, 0.008), WHITE * 0.76);
        }
    }
    m.cuboid(vec3(-0.35, 2.12, z), vec3(0.55, 0.05, 0.035), TRIM * 1.1);
    m.rod(vec3(0.02, 1.02, z - 0.02), vec3(0.02, 1.02, z - 0.09), 0.014, 0.014, 7, STEEL * 0.8, 0.0);
    m.rod(vec3(0.03, 1.02, z - 0.08), vec3(-0.09, 1.02, z - 0.08), 0.013, 0.013, 7, STEEL * 0.8, 0.0);
    m.cuboid(vec3(0.62, 1.20, r.z - 0.012), vec3(0.055, 0.055, 0.012), vec3(0.80, 0.78, 0.70));
    m.block(vec3(0.62, 1.20, r.z - 0.03), Vec3::X * 0.028, vec3(0.0, 0.036, 0.007), vec3(0.0, -0.002, 0.010), vec3(0.90, 0.88, 0.80));
    // Abgewetzter Teppich, verlorene Bauklötze, schiefes Bild
    m.cuboid(vec3(0.2, 0.008, 0.25), vec3(1.05, 0.008, 0.75), vec3(0.36, 0.34, 0.40));
    m.cuboid(vec3(0.2, 0.012, 0.25), vec3(0.88, 0.008, 0.60), vec3(0.42, 0.39, 0.43));
    for (x, z, c, a) in [(-1.6, 1.6, vec3(0.52, 0.30, 0.28), 0.4), (-1.42, 1.72, vec3(0.32, 0.38, 0.50), 1.1), (-1.72, 1.86, vec3(0.55, 0.50, 0.30), 0.0)] {
        let q = Quat::from_rotation_y(a);
        m.block(vec3(x, 0.06, z), q * Vec3::X * 0.06, Vec3::Y * 0.06, q * Vec3::Z * 0.06, c);
    }
    let tilt = Quat::from_rotation_x(0.09);
    m.block(vec3(r.x - 0.02, 1.62, -1.1), Vec3::X * 0.015, tilt * Vec3::Y * 0.26, tilt * Vec3::Z * 0.36, TRIM * 0.7);
    m.block(vec3(r.x - 0.037, 1.62, -1.1), Vec3::X * 0.004, tilt * Vec3::Y * 0.21, tilt * Vec3::Z * 0.31, vec3(0.46, 0.50, 0.54));
    m.block(vec3(r.x - 0.042, 1.53, -1.1), Vec3::X * 0.004, tilt * Vec3::Y * 0.11, tilt * Vec3::Z * 0.31, vec3(0.38, 0.40, 0.36));
    m
}

fn window(m: &mut Model) {
    let (at, w, h) = PANE;
    let c = WHITE * 0.9;
    for s in [-1.0, 1.0] {
        m.cuboid(at + vec3(s * w, 0.0, 0.0), vec3(0.045, h + 0.045, 0.06), c);
        m.cuboid(at + vec3(0.0, s * h, 0.0), vec3(w, 0.045, 0.06), c);
        // Graue Vorhänge
        for k in 0..4 {
            let x = s * (w + 0.06 + 0.075 * k as f32);
            m.rod(at + vec3(x, -h - 0.22, 0.09 + 0.02 * (k % 2) as f32), at + vec3(x, h + 0.17, 0.09 + 0.02 * (k % 2) as f32), 0.050, 0.042, 7, vec3(0.44, 0.43, 0.48) * (0.92 + 0.08 * (k % 2) as f32), 0.4);
        }
    }
    m.cuboid(at, vec3(0.022, h, 0.03), c);
    m.cuboid(at + Vec3::Y * 0.12, vec3(w, 0.020, 0.03), c);
    m.cuboid(at + vec3(0.0, -h - 0.06, 0.08), vec3(w + 0.10, 0.022, 0.12), c);
    m.rod(at + vec3(-w - 0.42, h + 0.18, 0.10), at + vec3(w + 0.42, h + 0.18, 0.10), 0.014, 0.014, 6, TRIM, 0.0);
    // Draußen: grauer Himmel, gegenüber ein Wohnblock
    m.cuboid(vec3(0.0, 3.0, -9.0), vec3(11.0, 9.0, 0.1), vec3(0.62, 0.65, 0.69));
    m.cuboid(vec3(0.9, 0.0, -7.6), vec3(4.6, 3.3, 0.4), vec3(0.44, 0.44, 0.46));
    m.cuboid(vec3(-6.2, 0.0, -8.0), vec3(2.2, 2.3, 0.4), vec3(0.38, 0.39, 0.42));
    for i in 0..11 {
        for j in 0..5 {
            let lit = (i * 7 + j * 5) % 17 == 0;
            m.cuboid(vec3(-3.2 + i as f32 * 0.82, 2.7 - j as f32 * 1.0, -7.18), vec3(0.22, 0.30, 0.02), if lit { vec3(0.86, 0.74, 0.40) } else { vec3(0.24, 0.27, 0.32) });
        }
    }
}

fn desk(m: &mut Model) {
    let (at, half) = DESK;
    m.cuboid(at, half, PINE);
    let (front, back) = (at.z + half.z - 0.03, at.z - half.z + 0.02);
    // Zwei Seitenteile, je mit Rahmen für Tür und Schubladen
    for (x, w) in [(-0.28, 0.30), (0.98, 0.30)] {
        for s in [-1.0, 1.0] {
            m.cuboid(vec3(x + s * w, 0.37, (front + back) / 2.0), vec3(0.014, 0.37, (front - back) / 2.0), PINE * 0.86);
        }
        m.cuboid(vec3(x, 0.40, back), vec3(w, 0.34, 0.012), PINE * 0.6);
        m.cuboid(vec3(x, 0.05, (front + back) / 2.0), vec3(w, 0.03, (front - back) / 2.0), PINE * 0.7);
    }
    // Lampe: Fuß, Arm, Schirm
    let l = vec3(-0.42, 0.785, -2.36);
    let grey = vec3(0.36, 0.44, 0.42);
    m.rod(l, l + Vec3::Y * 0.022, 0.085, 0.075, 12, grey, 0.0);
    m.rod(l, l + vec3(-0.05, 0.24, 0.0), 0.011, 0.011, 6, STEEL * 0.8, 0.0);
    m.rod(l + vec3(-0.05, 0.24, 0.0), l + vec3(0.14, 0.38, 0.16), 0.011, 0.011, 6, STEEL * 0.8, 0.0);
    m.rod(l + vec3(0.13, 0.40, 0.15), l + vec3(0.20, 0.27, 0.24), 0.035, 0.095, 12, grey * 1.1, 0.0);
    // Zettel mit Gekritzel, Stift
    let q = Quat::from_rotation_y(0.14);
    m.block(vec3(0.18, 0.789, -2.10), q * Vec3::X * 0.105, Vec3::Y * 0.003, q * Vec3::Z * 0.145, vec3(0.86, 0.85, 0.78));
    for k in 0..5 {
        m.block(vec3(0.18, 0.793, -2.19 + 0.04 * k as f32), q * Vec3::X * (0.075 - 0.012 * (k % 3) as f32), Vec3::Y * 0.001, Vec3::Z * 0.005, vec3(0.25, 0.27, 0.42));
    }
    m.rod(vec3(0.44, 0.795, -2.04), vec3(0.58, 0.795, -2.13), 0.010, 0.010, 6, vec3(0.78, 0.56, 0.20), 0.0);
    m.rod(vec3(0.58, 0.795, -2.13), vec3(0.605, 0.795, -2.146), 0.010, 0.002, 6, vec3(0.20, 0.18, 0.18), 0.0);
    // Hocker daneben
    let s = vec3(-1.55, 0.0, -2.18);
    m.cuboid(s + Vec3::Y * 0.44, vec3(0.20, 0.022, 0.20), PINE * 0.9);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.rod(s + vec3(x * 0.19, 0.0, z * 0.19), s + vec3(x * 0.15, 0.43, z * 0.15), 0.018, 0.020, 6, PINE * 0.8, 0.0);
    }
}

fn bed(m: &mut Model) {
    let (at, w, l, h) = BED;
    let iron = vec3(0.30, 0.31, 0.34);
    m.cuboid(at + Vec3::Y * 0.26, vec3(w, 0.035, l), iron);
    for z in [-l, l] {
        let high = if z < 0.0 { 0.98 } else { 0.74 };
        for x in [-w, w] {
            m.rod(at + vec3(x, 0.0, z), at + vec3(x, high, z), 0.024, 0.024, 8, iron, 0.0);
            m.blob(at + vec3(x, high + 0.02, z), Vec3::splat(0.036), 0.0, 2, false, iron * 1.2, 0.0, 1);
        }
        m.rod(at + vec3(-w, high - 0.05, z), at + vec3(w, high - 0.05, z), 0.018, 0.018, 7, iron, 0.0);
        for k in 1..5 {
            let x = -w + 2.0 * w * k as f32 / 5.0;
            m.rod(at + vec3(x, 0.28, z), at + vec3(x, high - 0.05, z), 0.010, 0.010, 5, iron, 0.0);
        }
    }
    // Matratze, Kissen, graue Decke mit Falten
    m.cuboid(at + Vec3::Y * 0.39, vec3(w - 0.03, 0.10, l - 0.03), vec3(0.66, 0.64, 0.60));
    m.blob(at + vec3(0.0, h + 0.02, -l + 0.24), vec3(0.36, 0.085, 0.19), 0.03, 3, false, vec3(0.74, 0.73, 0.70), 0.1, 3);
    m.cuboid(at + vec3(0.0, 0.415, 0.33), vec3(w + 0.008, 0.095, l - 0.36), vec3(0.34, 0.38, 0.46));
    m.cuboid(at + vec3(0.0, 0.512, -0.40), vec3(w + 0.012, 0.018, 0.13), vec3(0.62, 0.62, 0.62));
    for k in 0..4 {
        let z = -0.15 + 0.32 * k as f32;
        m.rod(at + vec3(-w + 0.05, 0.505, z), at + vec3(w - 0.05, 0.505, z + 0.16), 0.022, 0.014, 6, vec3(0.31, 0.35, 0.43), 0.2);
    }
    // Teddy, dem ein Auge fehlt
    let t = at + vec3(-0.22, h + 0.03, -0.62);
    let fur = vec3(0.50, 0.37, 0.25);
    m.blob(t + Vec3::Y * 0.10, vec3(0.085, 0.10, 0.075), 0.03, 2, false, fur, 0.8, 1);
    m.blob(t + vec3(-0.01, 0.25, 0.0), Vec3::splat(0.078), 0.03, 2, false, fur, 0.8, 2);
    m.blob(t + vec3(-0.075, 0.235, 0.0), Vec3::splat(0.034), 0.0, 2, false, fur * 1.35, 0.2, 3);
    m.blob(t + vec3(-0.105, 0.245, 0.0), Vec3::splat(0.011), 0.0, 1, false, Vec3::splat(0.08), 0.0, 4);
    m.blob(t + vec3(-0.070, 0.285, 0.032), Vec3::splat(0.012), 0.0, 1, false, Vec3::splat(0.08), 0.0, 5);
    for s in [-1.0, 1.0] {
        m.blob(t + vec3(0.0, 0.315, s * 0.055), Vec3::splat(0.027), 0.0, 2, false, fur * 0.9, 0.3, 6);
        m.blob(t + vec3(-0.06, 0.12, s * 0.09), vec3(0.055, 0.030, 0.030), 0.0, 2, false, fur * 0.95, 0.5, 7);
        m.blob(t + vec3(-0.09, 0.035, s * 0.055), vec3(0.075, 0.036, 0.036), 0.0, 2, false, fur * 0.95, 0.5, 8);
    }
}

fn closet(m: &mut Model) {
    let (at, deep, w, h) = CLOSET;
    let c = PINE * 0.80;
    for s in [-1.0, 1.0] {
        m.cuboid(at + vec3(deep / 2.0, h / 2.0, s * (w - 0.015)), vec3(deep / 2.0, h / 2.0, 0.015), c);
    }
    m.cuboid(at + vec3(deep / 2.0 + 0.02, h + 0.02, 0.0), vec3(deep / 2.0 + 0.05, 0.035, w + 0.05), PINE * 0.95);
    m.cuboid(at + vec3(deep / 2.0, 0.045, 0.0), vec3(deep / 2.0, 0.045, w), c * 0.9);
    m.cuboid(at + vec3(0.03, h / 2.0, 0.0), vec3(0.015, h / 2.0, w), c * 0.6);
    m.rod(at + vec3(0.34, 1.86, -w), at + vec3(0.34, 1.86, w), 0.014, 0.014, 7, STEEL * 0.7, 0.0);
    // Ein einsamer Bügel
    m.rod(at + vec3(0.34, 1.80, 0.56), at + vec3(0.12, 1.70, 0.56), 0.010, 0.010, 5, PINE, 0.0);
    m.rod(at + vec3(0.34, 1.80, 0.56), at + vec3(0.56, 1.70, 0.56), 0.010, 0.010, 5, PINE, 0.0);
    // Karton obendrauf
    m.cuboid(at + vec3(0.36, h + 0.20, 0.22), vec3(0.24, 0.145, 0.30), vec3(0.50, 0.41, 0.30));
}

/// Kreuzen sich in den Strichen zwei Schrägen etwa in der Mitte zu einem X?
pub fn is_cross(strokes: &[Vec<Vec2>]) -> bool {
    let mut lines: Vec<(Vec2, Vec2)> = Vec::new();
    strokes.iter().for_each(|s| straight(s, &mut lines));
    let lean = |(a, b): (Vec2, Vec2)| { let d = b - a; if d.x < 0.0 { -d } else { d } };
    let slanted: Vec<_> = lines.into_iter().filter(|l| { let d = lean(*l); d.length() > 0.30 && (0.35..2.9).contains(&(d.y.abs() / d.x.max(0.001))) }).collect();
    slanted.iter().enumerate().any(|(i, p)| {
        slanted[..i].iter().any(|q| {
            let (u, v) = (p.1 - p.0, q.1 - q.0);
            let turn = u.perp_dot(v);
            if lean(*p).y * lean(*q).y >= 0.0 || turn.abs() < 1e-5 {
                return false;
            }
            let w = q.0 - p.0;
            let (s, t) = (w.perp_dot(v) / turn, w.perp_dot(u) / turn);
            let ratio = u.length() / v.length();
            (0.2..0.8).contains(&s) && (0.2..0.8).contains(&t) && (0.4..2.5).contains(&ratio)
        })
    })
}

/// Zerlegt einen Strich in gerade Stücke.
fn straight(s: &[Vec2], out: &mut Vec<(Vec2, Vec2)>) {
    let (Some(a), Some(b)) = (s.first(), s.last()) else { return };
    let d = (*b - *a).normalize_or(Vec2::X);
    let off = |p: &Vec2| if a.distance(*b) < 0.05 { p.distance(*a) } else { d.perp_dot(*p - *a).abs() };
    let (k, far) = s.iter().map(off).enumerate().fold((0, 0.0), |m, q| if q.1 > m.1 { q } else { m });
    if far > 0.10 && s.len() > 2 {
        straight(&s[..=k], out);
        straight(&s[k..], out);
    } else {
        out.push((*a, *b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nach dem ersten Gang durch den Schrank führt eine neue Welt gleich ins Freie, vorher beginnt sie im Zimmer.
    #[test]
    fn a_new_world_goes_on_outside() {
        let mut g = crate::game::Game::new(1);
        g.enter_den(true);
        let fresh = g.renew(2);
        assert!(fresh.home && !fresh.den.solved);
        g.den.unlock(&mut g.sports);
        assert!(g.sports.noises.contains(&Noise::Creak));
        let mut next = g.renew(2);
        assert!(!next.home && next.den.solved && next.world.seed == 2);
        let from = next.player.pos;
        (0..240).for_each(|_| next.step(&Pad { mv: vec2(0.0, -1.0), ..Default::default() }));
        assert!(!next.home && next.player.pos.distance(from) > 2.0, "kommt nicht vom Fleck");
    }
    use crate::lang::Lang;
    use crate::spell::Quill;
    use crate::game::Game;

    fn wait(g: &mut Game, n: i32, pad: Pad) {
        (0..n).for_each(|_| g.step(&pad));
    }

    /// Stellt sich vor ein Ding und benutzt es.
    fn touch(g: &mut Game, t: Thing) {
        let at = t.at();
        let mid = vec2(at.x, at.z);
        // Vom freien Zimmer her nähern
        let spot = (0..200).map(|k| Vec2::from_angle(k as f32 * 0.31) * (0.6 + 0.003 * k as f32) + mid).find(|q| {
            let far = vec2(ROOM.x, ROOM.z) - BODY - 0.05;
            q.abs().cmple(far).all() && BLOCKS.iter().all(|(m, h)| (*q - *m).abs().cmpgt(*h + BODY + 0.02).any())
        });
        let q = spot.unwrap_or_else(|| panic!("{t:?} ist zugestellt"));
        g.player.pos = FLOOR + vec3(q.x, 0.0, q.y);
        g.player.vel = Vec3::ZERO;
        g.player.face = (mid - q).normalize();
        g.den.now = None;
        wait(g, 2, Pad::default());
        for _ in 0..12 {
            if g.den.now == Some(t) {
                break;
            }
            wait(g, 1, Pad { cycle: 1, ..Default::default() });
        }
        assert_eq!(g.den.now, Some(t));
        assert!(!g.den.offer().is_empty() || (t == Thing::Closet && g.den.opened));
        wait(g, 2, Pad { act: true, ..Default::default() });
        wait(g, 2, Pad::default());
    }

    #[test]
    fn everything_in_the_room_works() {
        let mut g = Game::new(3);
        g.enter_den(true);
        assert!(g.home && g.player.pos.y == FLOOR.y);
        let dark = g.den.gloom().0;
        touch(&mut g, Thing::Switch);
        assert!(g.den.light && g.den.gloom().0 < dark - 0.3);
        touch(&mut g, Thing::Lamp);
        assert!(g.den.lamp);
        let (m, d, s) = (g.sports.matches, g.sports.drinks, g.sports.spray);
        for k in 0..4 {
            touch(&mut g, Thing::Drawer(k));
        }
        wait(&mut g, 90, Pad::default());
        assert!(g.den.open.iter().all(|k| *k == 1.0));
        assert!(g.sports.matches > m && g.sports.drinks > d && g.sports.spray > s);
        // Beim zweiten Mal ist nichts mehr drin
        touch(&mut g, Thing::Drawer(2));
        touch(&mut g, Thing::Drawer(2));
        assert_eq!(g.sports.drinks, d + 1);
        touch(&mut g, Thing::Note);
        assert!(g.den.reading);
        wait(&mut g, 2, Pad { act: true, ..Default::default() });
        wait(&mut g, 2, Pad::default());
        assert!(!g.den.reading);
        let girl = g.player.girl;
        touch(&mut g, Thing::Pen);
        assert_ne!(g.player.girl, girl);
        touch(&mut g, Thing::Bed);
        assert!(g.den.asleep && g.player.lie == 1.0);
        wait(&mut g, 2, Pad { jump: true, ..Default::default() });
        assert!(!g.den.asleep && g.player.lie == 0.0);
        for t in [Thing::Window, Thing::Teddy, Thing::Door] {
            touch(&mut g, t);
            assert!(g.home);
        }
    }

    /// Durch den Schrank hinaus, mit einem X an der Wand zurück, und wieder an derselben Stelle hinaus.
    #[test]
    fn the_closet_leads_out_and_back() {
        let mut g = Game::new(3);
        let start = g.player.pos;
        g.enter_den(true);
        // Erst rührt sich nichts, auch nicht beim zweiten Versuch
        for _ in 0..2 {
            touch(&mut g, Thing::Closet);
            wait(&mut g, 120, Pad::default());
            assert!(g.home && g.den.closet == 0.0);
        }
        touch(&mut g, Thing::Note);
        assert!(g.den.writing());
        let word = |g: &mut Game, t: &str| {
            g.den.write(&Quill { typed: t.chars().collect(), ..Default::default() }, Lang::German, &mut g.sports);
            g.den.write(&Quill { enter: true, ..Default::default() }, Lang::German, &mut g.sports);
        };
        word(&mut g, "SIMSALABIM");
        assert!(g.den.writing() && g.den.spell.wrong);
        g.den.spell.text.clear();
        word(&mut g, "Sesam öffne dich");
        assert!(!g.den.reading);
        // Zwischenszene: erst nur Licht im Spalt, dann gehen die Türen langsam auf
        wait(&mut g, 100, Pad::default());
        assert!(g.den.show.is_some() && g.den.closet == 0.0 && g.den.offer().is_empty());
        wait(&mut g, 160, Pad { mv: vec2(1.0, 0.0), ..Default::default() });
        assert!((0.1..0.5).contains(&g.den.closet), "die Türen gehen langsam auf");
        for _ in 0..700 {
            wait(&mut g, 1, Pad::default());
            let (lo, hi) = (FLOOR - vec3(ROOM.x, 0.0, ROOM.z), FLOOR + ROOM);
            assert!(g.cam.eye.cmpgt(lo).all() && g.cam.eye.cmplt(hi).all(), "Kamera außerhalb: {}", g.cam.eye);
        }
        assert!(g.den.show.is_none() && g.den.closet == 1.0);
        assert!(g.home);
        touch(&mut g, Thing::Closet);
        wait(&mut g, 120, Pad::default());
        assert!(!g.home && g.player.pos.distance(start) < 1.0, "{}", g.player.pos);
        g.player.pos.x += 3.0;
        let was = g.player.pos;
        g.sports.portal = true;
        wait(&mut g, 200, Pad::default());
        assert!(g.home);
        touch(&mut g, Thing::Closet);
        wait(&mut g, 120, Pad::default());
        assert!(!g.home && g.player.pos.distance(was) < 0.6);
    }

    /// Die Zwischenszene lässt sich überspringen, danach steht der Schrank offen.
    #[test]
    fn the_reveal_can_be_skipped() {
        let mut g = Game::new(3);
        g.enter_den(true);
        g.den.unlock(&mut g.sports);
        wait(&mut g, 90, Pad::default());
        assert!(g.den.show.is_some());
        wait(&mut g, 1, Pad { jump: true, ..Default::default() });
        wait(&mut g, 2, Pad::default());
        assert!(g.home && g.den.show.is_none() && g.den.closet == 1.0);
        // Stehen bleiben führt nicht hinaus, einfach weiterlaufen schon, ganz ohne Taste
        wait(&mut g, 240, Pad::default());
        assert!(g.home && g.den.offer().is_empty());
        wait(&mut g, 240, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
        assert!(!g.home, "{}", g.player.pos - FLOOR);
    }

    /// Ein geschlossener Schrank lässt niemanden durch, und wer von draußen kommt, läuft nicht gleich wieder hinaus.
    #[test]
    fn only_the_open_closet_lets_you_through() {
        let mut g = Game::new(3);
        g.enter_den(true);
        g.player.pos = FLOOR + vec3(-1.25, 0.0, CLOSET.0.z);
        g.player.face = vec2(-1.0, 0.0);
        g.cam.yaw = g.player.face.x.atan2(-g.player.face.y);
        wait(&mut g, 300, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
        assert!(g.home);
        g.enter_den(false);
        wait(&mut g, 300, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
        assert!(g.home);
    }

    #[test]
    fn nobody_walks_through_furniture() {
        let mut g = Game::new(3);
        g.enter_den(true);
        for k in 0..60 {
            let d = Vec2::from_angle(k as f32 * 1.7);
            wait(&mut g, 90, Pad { mv: d, run: true, ..Default::default() });
            let q = vec2(g.player.pos.x, g.player.pos.z);
            assert!(q.x.abs() < ROOM.x && q.y.abs() < ROOM.z);
            assert!(BLOCKS.iter().all(|(m, h)| (q - *m).abs().cmpgt(*h - 0.02).any()), "steckt bei {q}");
            let e = g.cam.eye - FLOOR;
            assert!(e.x.abs() < ROOM.x && e.z.abs() < ROOM.z && (0.0..ROOM.y).contains(&e.y));
        }
    }

    #[test]
    fn only_a_cross_counts() {
        let line = |a: (f32, f32), b: (f32, f32)| (0..=12).map(|k| vec2(a.0, a.1).lerp(vec2(b.0, b.1), k as f32 / 12.0)).collect::<Vec<_>>();
        let x = [line((0.0, 0.0), (0.6, 0.7)), line((0.0, 0.7), (0.6, 0.0))];
        assert!(is_cross(&x));
        // In einem Zug, mit einer Seite dazwischen
        let mut one = x[0].clone();
        one.extend(line((0.6, 0.7), (0.6, 0.0)));
        one.extend(line((0.6, 0.0), (0.0, 0.7)));
        assert!(is_cross(&[one]));
        assert!(!is_cross(&x[..1]));
        assert!(!is_cross(&[line((0.0, 0.3), (0.6, 0.3)), line((0.3, 0.0), (0.3, 0.7))]), "Plus");
        assert!(!is_cross(&[line((0.0, 0.7), (0.3, 0.0)), line((0.3, 0.0), (0.6, 0.7))]), "V");
        assert!(!is_cross(&[line((0.0, 0.0), (0.6, 0.7)), line((0.2, 0.0), (0.8, 0.7))]), "parallel");
        let round: Vec<Vec2> = (0..=30).map(|k| Vec2::from_angle(k as f32 * 0.21) * 0.4).collect();
        assert!(!is_cross(&[round]), "Kreis");
    }
}
