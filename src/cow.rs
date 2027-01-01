//! Kühe auf der Weide: umkippen im richtigen Takt, und wer über eine Kiste hinaufkommt, reitet.

use crate::models::Item;
use crate::player::{Player, State};
use crate::relics::Solid;
use crate::things::{HALF, SIZE, Things, flat};
use crate::world::{WATER, World, hash, smooth, unit};
use macroquad::math::{Mat4, Vec2, Vec3, vec2, vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Graze,
    /// Liegt auf der Seite, so lange schon.
    Down(f32),
    /// Trabt beleidigt davon, so lange noch.
    Off(f32),
}

/// Eine Kuh muht frühestens nach so vielen Sekunden wieder, dazu eine zufällige Spanne; die ganze Herde hält diese Pause ein.
const MOO: (f32, f32) = (70.0, 110.0);
const HUSH: f32 = 35.0;

/// Was ein Schubs bewirkt hat.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shove {
    Good,
    Early,
    Fed,
}

/// Rückenhöhe; so hoch über den Hufen muss abspringen, wer hinaufwill
pub const BACK: f32 = 1.6;
const PERCH: f32 = 0.7;
/// Schaukeln: Federkraft, Dämpfung, Ausschlag je Schubs, Kipppunkt, liegend
const SWAY: (f32, f32, f32, f32, f32) = (23.0, 0.5, 0.24, 0.60, 1.45);
/// So oft darf man danebenliegen.
const PATIENCE: u32 = 3;
const LIE: f32 = 7.0;
/// Reittempo: Schritt und Galopp
const PACE: (f32, f32) = (2.8, 8.6);
/// Steiler geht eine Kuh nicht hinauf, auch nicht schräg.
const CLIMB: f32 = 0.9;
/// Hüfthöhe, Schrittweite am Boden und wie tief der Leib beim Gehen einsinkt
const HIP: f32 = 0.80;
const STEP: f32 = 0.56;
const DIP: f32 = 0.07;
/// Umkreis der Hufe, erlaubte Unebenheit darin und steilster Hang, auf dem sie steht
const REACH: f32 = 0.72;
const BUMP: f32 = 0.20;
const LEAN: f32 = 0.80;

/// Gelenk von der Hüfte aus: vorn das Knie, hinten das Sprunggelenk.
pub fn knee(hind: bool) -> Vec3 {
    if hind { vec3(0.0, -0.33, -0.09) } else { vec3(0.0, -0.37, 0.0) }
}

/// Weg je Schrittfolge: Je schneller, desto länger.
fn stride(speed: f32) -> f32 {
    0.75 + 0.26 * speed
}

pub struct Cow {
    pub pos: Vec3,
    pub face: Vec2,
    pub mood: Mood,
    /// Neigung zur eigenen rechten (+) oder linken Seite und ihre Geschwindigkeit
    pub tilt: f32,
    spin: f32,
    misses: u32,
    /// Ist schon aufgeschlagen
    thud: bool,
    home: Vec2,
    seed: i32,
    time: f32,
    /// Schrittfolge, 2π sind einmal alle vier Beine
    pub walk: f32,
    pub speed: f32,
    low: f32,
    moo: f32,
    /// So lange lässt sie niemanden mehr aufsitzen.
    wait: f32,
    /// Bis zum nächsten Fladen
    drop: f32,
    /// Wird gemolken und hält still, so lange noch
    pub held: f32,
    /// Bis das Euter wieder voll ist
    pub milk: f32,
    /// Gefälle unter ihr, nach vorn und zur Seite; der Leib neigt sich mit
    grade: Vec2,
    /// Wie weit der Boden unter jedem Huf von der Standebene abweicht
    under: [f32; 4],
    /// Wie weit jedes Bein ausgreift: An der Kante macht sie kürzere Schritte.
    short: [f32; 4],
    /// So tief sinkt der Leib, damit alle Hufe hinunterreichen.
    sink: f32,
    settled: bool,
    /// Lage beim letzten Hinstellen und seit wie vielen Schritten sie gilt
    stood: Option<((Vec3, Vec2, f32, f32), u32)>,
    /// So weit rutscht sie beim Umfallen noch von der Kante weg.
    slip: f32,
    /// Sprung über einen Absatz: von, nach, wie weit (0..1)
    hop: Option<(Vec3, Vec3, f32)>,
}

impl Cow {
    pub fn new(pos: Vec3) -> Self {
        let seed = hash((pos.x * 8.0) as i32, (pos.z * 8.0) as i32, 311) as i32 & 0xffff;
        let face = Vec2::from_angle(unit(hash(seed, 1, 5)) * std::f32::consts::TAU);
        Cow { pos, face, mood: Mood::Graze, tilt: 0.0, spin: 0.0, misses: 0, thud: false, home: flat(pos), seed, time: unit(hash(seed, 2, 5)) * 30.0, walk: 0.0, speed: 0.0, low: 1.0, moo: 12.0 + MOO.1 * unit(hash(seed, 3, 5)), wait: 0.0, drop: 6.0 + 50.0 * unit(hash(seed, 4, 5)), held: 0.0, milk: 0.0, grade: Vec2::ZERO, under: [0.0; 4], short: [1.0; 4], sink: 0.0, settled: false, stood: None, slip: 0.0, hop: None }
    }

    /// Richtung der lokalen x-Achse in der Welt
    pub fn side(&self) -> Vec2 {
        vec2(self.face.y, -self.face.x)
    }

    pub fn local(&self, p: Vec3) -> Vec2 {
        let d = flat(p - self.pos);
        vec2(d.dot(self.side()), d.dot(self.face))
    }

    pub fn standing(&self) -> bool {
        !matches!(self.mood, Mood::Down(_)) && self.tilt.abs() < SWAY.3
    }

    pub fn solid(&self) -> Solid {
        let down = !self.standing();
        let (mid, half, top) = if down { (flat(self.pos) + self.side() * 0.85 * self.tilt.signum(), vec2(0.72, 0.90), 0.85) } else { (flat(self.pos), vec2(0.42, 0.90), BACK) };
        Solid { mid, axis: self.side(), half, low: self.pos.y - 0.3, top: self.pos.y + top, metal: false, roof: false }
    }

    /// Steht die Figur an der Flanke und schaut die Kuh an?
    pub fn flank(&self, p: &Player) -> bool {
        let l = self.local(p.pos);
        self.standing() && self.mood == Mood::Graze && (0.4..1.35).contains(&l.x.abs()) && l.y.abs() < 1.0 && (p.pos.y - self.pos.y).abs() < 0.6 && p.face.dot(-self.side() * l.x.signum()) > 0.3
    }

    /// Kommt man von hier aus auf den Rücken? Dazu muss man erhöht stehen.
    pub fn saddle(&self, p: Vec3) -> bool {
        let l = self.local(p).abs();
        self.standing() && self.wait <= 0.0 && self.tilt.abs() < 0.12 && l.x < 1.55 && l.y < 1.7 && (PERCH..BACK + 1.0).contains(&(p.y - self.pos.y))
    }

    /// Schwebt oder steht die Figur über dem Rücken?
    fn over(&self, p: Vec3) -> bool {
        self.standing() && (BACK - 0.36..BACK + 0.9).contains(&(p.y - self.pos.y)) && self.solid().covers(flat(p), 0.15)
    }

    /// Schubs von der Figur weg. Er hilft nur, solange die Kuh ruht oder gerade wegschwingt.
    pub fn shove(&mut self, p: Vec3) -> Shove {
        let away = -self.local(p).x.signum();
        let calm = self.tilt.abs() < 0.05 && self.spin.abs() < 0.25;
        if calm || self.spin * away > 0.15 {
            // Jeder gute Schubs vergrößert den Ausschlag um dasselbe Stück
            let w = SWAY.0.sqrt();
            let wide = self.tilt.hypot(self.spin / w) + SWAY.2;
            self.spin = away * w * (wide * wide - self.tilt * self.tilt).sqrt();
            return Shove::Good;
        }
        self.spin *= 0.35;
        self.misses += 1;
        if self.misses < PATIENCE {
            return Shove::Early;
        }
        self.flee();
        Shove::Fed
    }

    /// Der richtige Moment für den nächsten Schubs, für Prüfbilder und Tests
    pub fn ready(&self, p: Vec3) -> bool {
        let away = -self.local(p).x.signum();
        self.tilt == 0.0 || (self.spin * away > 0.5 && self.tilt * away < 0.0)
    }

    pub fn flee(&mut self) {
        self.misses = 0;
        if self.standing() {
            self.mood = Mood::Off(4.0);
        }
    }

    /// Boden oder Lauffläche in Reichweite der Hufe
    fn ground(&self, w: &World, t: &Things, q: Vec2) -> f32 {
        let h = w.height(q.x, q.y);
        t.deck(vec3(q.x, self.pos.y, q.y), 0.2).filter(|y| *y < self.pos.y + 0.6).map_or(h, |y| y.max(h))
    }

    /// Gefälle rund um `q` und wie schlecht man dort steht: Bis 1 finden alle Hufe Halt.
    /// Gilt für jede Blickrichtung, darum kann sie sich dort auch immer umdrehen.
    fn footing(&self, w: &World, t: &Things, q: Vec2) -> (Vec2, f32) {
        let ring: [(Vec2, f32); 12] = std::array::from_fn(|k| {
            let d = Vec2::from_angle(k as f32 / 12.0 * std::f32::consts::TAU) * REACH;
            (d, self.ground(w, t, q + d))
        });
        let mid = ring.iter().map(|r| r.1).sum::<f32>() / 12.0;
        let g = ring.iter().map(|r| r.0 * r.1).sum::<Vec2>() / (6.0 * REACH * REACH);
        let bump = ring.iter().map(|r| (r.1 - mid - g.dot(r.0)).abs()).fold((self.ground(w, t, q) - mid).abs(), f32::max);
        (g, (bump / BUMP).max(g.length() / LEAN))
    }

    /// Darf sie von `from` nach `to`? Steht sie schon schlecht, dann nur dorthin, wo es besser ist.
    fn holds(&self, w: &World, t: &Things, from: Vec2, to: Vec2) -> bool {
        let r = self.footing(w, t, to).1;
        r <= 1.0 || r < self.footing(w, t, from).1 - 1e-5
    }

    /// Stellt sie beim ersten Mal auf den nächsten Platz, an dem sie sicher steht.
    fn settle(&mut self, w: &World, t: &Things) {
        self.settled = true;
        let own = flat(self.pos);
        let free = |q: Vec2| {
            let (h, rim, _) = w.sample(q.x, q.y);
            h > WATER + 0.1 && rim - h < 0.3
                && !w.keep_out(&mut vec3(q.x, h, q.y), 0.55)
                && t.solids.iter().all(|s| s.mid.distance(own) < 0.35 || !s.covers(q, 0.6))
                && t.crates.iter().all(|c| flat(c.pos).distance(q) > 1.2)
        };
        if self.footing(w, t, own).1 > 1.0 {
            let ways = (1..=24).flat_map(|r| (0..16).map(move |a| Vec2::from_angle(a as f32 / 16.0 * std::f32::consts::TAU) * r as f32 * 0.4));
            if let Some(q) = ways.map(|d| own + d).find(|q| free(*q) && self.footing(w, t, *q).1 <= 0.9) {
                self.pos = vec3(q.x, w.height(q.x, q.y), q.y);
                self.home = q;
            }
        }
        self.stand(w, t, 1.0);
    }

    /// Lage des Leibs ohne Schaukeln: Er folgt dem Hang, quer dazu nicht ganz.
    fn frame(&self) -> Mat4 {
        let lying = smooth(0.6, SWAY.4, self.tilt.abs());
        let z = vec3(self.face.x, self.grade.x, self.face.y).normalize();
        let s = self.side();
        let x = vec3(s.x, self.grade.y * (0.75 + 0.25 * lying), s.y);
        let x = (x - z * x.dot(z)).normalize();
        let y = z.cross(x);
        Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), (self.pos + Vec3::Y * (self.bob() - self.sink)).extend(1.0))
    }

    fn hip(k: usize) -> Vec3 {
        let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        if k > 1 { vec3(0.23 * side, HIP, -0.66) } else { vec3(0.21 * side, HIP, 0.56) }
    }

    /// Wo sie landet, wenn sie jetzt geradeaus über den Absatz springt: nie eine Wand hinauf,
    /// nie ins Wasser oder in eine Schlucht und nur auf Boden, auf dem alle Hufe stehen.
    fn leap(&self, w: &World, t: &Things) -> Option<Vec3> {
        let own = flat(self.pos);
        let mut last = self.pos.y;
        for k in 1..=48 {
            let q = own + self.face * (k as f32 * 0.05);
            let (h, rim, _) = w.sample(q.x, q.y);
            let at = vec3(q.x, h, q.y);
            let steep = w.slope(q.x, q.y, 0.3).length() > CLIMB;
            if h < WATER + 0.05 || rim - h > 0.6 || !(-1.3..0.5).contains(&(h - self.pos.y)) || (steep && h > last)
                || w.keep_out(&mut at.clone(), 0.55)
                || t.solids.iter().any(|s| s.mid.distance(own) > 0.35 && s.covers(q, 0.6) && (s.low - 1.9..s.top).contains(&h))
                || t.crates.iter().any(|c| (c.pos.y - h).abs() < SIZE && flat(c.pos).distance(q) < 1.2)
            {
                return None;
            }
            last = h;
            // Von dort muss es auch weitergehen
            let onward = || (0..8).filter(|a| self.footing(w, t, q + Vec2::from_angle(*a as f32 * 0.785) * 0.7).1 <= 1.0).count() >= 3;
            if k >= 12 && self.footing(w, t, q).1 <= 0.95 && onward() {
                return Some(at);
            }
        }
        None
    }

    /// Fliegt ein Stück weiter; die Beine laufen dabei in der Luft.
    fn fly(&mut self, w: &World, dt: f32) {
        let Some((a, b, u)) = self.hop else { return };
        self.speed = self.speed.max(PACE.0);
        let u = (u + self.speed * dt / flat(b - a).length()).min(1.0);
        self.pos = a.lerp(b, u) + Vec3::Y * 1.6 * u * (1.0 - u);
        self.pos.y = self.pos.y.max(w.height(self.pos.x, self.pos.z));
        self.walk += self.speed * dt * std::f32::consts::TAU / stride(self.speed);
        self.hop = (u < 1.0).then_some((a, b, u));
    }

    /// Setzt jeden Huf auf den Boden unter ihm. `k`: wie schnell sich der Leib neigt, 1 sofort.
    fn stand(&mut self, w: &World, t: &Things, k: f32) {
        // Steht sie still, bleibt alles, wie es ist
        let now = (self.pos, self.face, self.tilt, self.walk);
        if self.speed < 0.01 && self.stood.is_some_and(|(s, n)| s == now && n > 120) {
            return;
        }
        self.stood = Some((now, self.stood.filter(|q| q.0 == now).map_or(0, |q| q.1 + 1)));
        let (g, _) = self.footing(w, t, flat(self.pos));
        let g = vec2(g.dot(self.face), g.dot(self.side())).clamp_length_max(LEAN);
        self.grade += (g - self.grade) * k;
        (self.sink, self.under, self.short) = (0.0, [0.0; 4], [1.0; 4]);
        // Im Liegen strampeln die Beine frei
        let firm = 1.0 - smooth(0.6, 1.2, self.tilt.abs());
        if firm <= 0.0 || self.hop.is_some() {
            return;
        }
        let f = self.frame();
        for k in 0..4 {
            let (ahead, hip) = (self.hoof(k).0, Self::hip(k));
            let firm = |s: f32| {
                // Auch ein Stück weiter muss noch Boden sein
                [s, s + 0.15].iter().all(|s| {
                    let p = f.transform_point3(vec3(hip.x, 0.0, hip.z + ahead * s));
                    (self.ground(w, t, flat(p)) - p.y).abs() < 0.28
                })
            };
            self.short[k] = (0..=10).map(|n| 1.0 - n as f32 * 0.1).find(|s| firm(*s)).unwrap_or(0.0);
        }
        for _ in 0..6 {
            let f = self.frame();
            let mut need = 0.0f32;
            for k in 0..4 {
                let (ahead, up) = self.hoof(k);
                let ahead = ahead * self.short[k];
                let (hip, long) = (Self::hip(k), HIP - 0.001);
                // Halbieren findet die Höhe auch dort, wo der Boden steil ist
                let (mut lo, mut hi) = (up - self.bob() - 0.35, up - self.bob() + 0.35 + self.sink);
                for _ in 0..11 {
                    let y = (lo + hi) / 2.0;
                    let p = f.transform_point3(vec3(hip.x, y, hip.z + ahead + if k > 1 { 0.01 } else { 0.0 }));
                    if self.ground(w, t, flat(p)) + up > p.y { lo = y } else { hi = y }
                }
                let y = (lo + hi) / 2.0;
                self.under[k] = y - up + self.bob();
                need = need.max(HIP - y - (long * long - ahead * ahead).max(0.01).sqrt());
            }
            if need < 0.002 {
                break;
            }
            self.sink += need;
        }
        self.sink *= firm;
        self.under = self.under.map(|u| u * firm);
    }

    /// Liegt sie, zur Seite `sign` gekippt, von `q` aus ganz auf dem Boden?
    fn bed(&self, w: &World, t: &Things, q: Vec2, sign: f32) -> bool {
        let (g, r) = self.footing(w, t, q);
        let mid = self.ground(w, t, q);
        r <= 1.0 && [0.5, 1.1, 1.7].into_iter().flat_map(|x| [-0.9, 0.0, 0.9].map(|z| self.side() * sign * x + self.face * z)).all(|d| {
            (self.ground(w, t, q + d) - mid - g.dot(d)).abs() < 0.30
        })
    }

    /// Wie weit muss sie zurückrutschen, um nicht über eine Kante zu fallen?
    fn room(&self, w: &World, t: &Things) -> Option<f32> {
        let sign = self.tilt.signum();
        let at = |s: f32| flat(self.pos) - self.side() * sign * s;
        (0..=10).map(|k| k as f32 * 0.1).take_while(|s| self.footing(w, t, at(*s)).1 <= 1.0).find(|s| self.bed(w, t, at(*s), sign))
    }

    /// Kommt sie dort hin? Trocken, nicht zu steil und nicht in eine Schlucht.
    fn passable(&self, w: &World, t: &Things, dir: Vec2) -> bool {
        let q = flat(self.pos) + dir * 0.9;
        let (h, rim, _) = w.sample(q.x, q.y);
        // Schräg zum Hang wirkt jede Wand flach; darum zählt dort das volle Gefälle
        let wall = |l: f32| {
            let p = flat(self.pos) + dir * l;
            let g = w.slope(p.x, p.y, 0.3);
            g.length() > CLIMB && g.dot(dir) > -0.1 * g.length()
        };
        h > w.water(q.x, q.y).max(WATER) + 0.02 && rim - h < 0.6 && (-1.3..0.85).contains(&(h - self.pos.y)) && !wall(0.3) && !wall(0.6) && !wall(0.9) && [0.04, 0.3].iter().all(|l| self.holds(w, t, flat(self.pos), flat(self.pos) + dir * *l))
    }

    fn go(&mut self, w: &World, t: &Things, dir: Vec2, want: f32, turn: f32, dt: f32) {
        let ways = || [0.0, 0.4, -0.4, 0.9, -0.9, 1.4, -1.4].into_iter().map(|a| Vec2::from_angle(a).rotate(dir)).filter(|d| self.passable(w, t, *d));
        // Am liebsten dorthin, wo auch kein Baum im Weg steht
        let clear = |d: &Vec2| { let q = self.pos + vec3(d.x, 0.0, d.y) * 0.05; !w.keep_out(&mut q.clone(), 0.55) };
        let way = if want > 0.05 { ways().find(clear).or_else(|| ways().next()) } else { None };
        self.speed += (if way.is_some() { want } else { 0.0 } - self.speed) * (3.5 * dt).min(1.0);
        // Ist rundum kein Weg, dreht sie sich wenigstens auf der Stelle
        if let Some(d) = way.or((want > 0.05).then_some(dir)) {
            let a = self.face.angle_between(d);
            self.face = Vec2::from_angle(a.clamp(-turn * dt, turn * dt)).rotate(self.face).normalize_or(Vec2::Y);
        }
        if self.speed > 0.04 {
            let was = self.pos;
            if self.passable(w, t, self.face) {
                self.pos.x += self.face.x * self.speed * dt;
                self.pos.z += self.face.y * self.speed * dt;
            } else {
                self.speed *= 0.8;
            }
            let (own, y) = (flat(self.pos), self.pos.y);
            w.keep_out(&mut self.pos, 0.55);
            for s in t.solids.iter().filter(|s| s.mid.distance(own) > 0.35 && !(s.roof && y < s.low)) {
                s.push(&mut self.pos, 0.6);
            }
            for c in t.crates.iter().filter(|c| (c.pos.y - y).abs() < SIZE) {
                let d = flat(self.pos - c.pos);
                let n = d - d.clamp(Vec2::splat(-HALF), Vec2::splat(HALF));
                if n.length() < 0.5 && self.face.dot(n) < 0.0 {
                    let q = n.normalize_or(-self.face) * (0.5 - n.length());
                    self.pos += vec3(q.x, 0.0, q.y);
                }
            }
            // Auch Bäume und Mauern schieben sie nicht die Wand hinauf
            let g = w.slope(self.pos.x, self.pos.z, 0.3);
            if g.length() > CLIMB && w.height(self.pos.x, self.pos.z) > w.height(was.x, was.z) {
                (self.pos.x, self.pos.z) = (was.x, was.z);
            }
            // Nichts bringt sie so nah an eine Kante, dass ein Huf in der Luft hinge
            let old = self.footing(w, t, flat(was)).1;
            // Auf der neuen Höhe geprüft: Dort können Stege in Reichweite kommen, die es vorher nicht waren
            self.pos.y = self.ground(w, t, flat(self.pos)).clamp(y - 7.0 * dt, y + 7.0 * dt);
            let new = self.footing(w, t, flat(self.pos)).1;
            // Ein Hauch darüber ist erlaubt, wenn es gleich dahinter wieder gut wird
            let fine = new <= 1.0 || new < old - 1e-5 || (new <= 1.06 && self.footing(w, t, flat(self.pos) + self.face * 0.04).1 <= 1.0);
            self.pos.y = y;
            if flat(self.pos) != flat(was) && !fine {
                (self.pos.x, self.pos.z) = (was.x, was.z);
                self.speed *= 0.6;
            }
            self.walk += self.speed * dt * std::f32::consts::TAU / stride(self.speed);
        }
        let h = w.height(self.pos.x, self.pos.z);
        let floor = self.ground(w, t, flat(self.pos));
        self.pos.y += (floor - self.pos.y).clamp(-7.0 * dt, 7.0 * dt);
        self.pos.y = self.pos.y.max(h);
    }

    /// Bewegt die Kuh. `rider`: Richtung und Galopp; `None` heißt, sie ist für sich.
    /// Meldet (muht, ist gerade umgefallen).
    /// Rupft gerade Gras
    pub fn grazes(&self) -> bool {
        self.mood == Mood::Graze && self.low > 0.6 && self.tilt == 0.0
    }

    pub fn update(&mut self, w: &World, t: &Things, p: Vec3, rider: Option<(Vec2, bool)>, dt: f32) -> (bool, bool) {
        self.time += dt;
        self.wait -= dt;
        self.held -= dt;
        self.milk -= dt;
        self.moo -= dt;
        let far = flat(p - self.pos).length();
        let mut fell = false;
        let mut low = 0.0;
        if self.hop.is_some() {
            self.fly(w, dt);
        } else if let Some((dir, fast)) = rider {
            (self.tilt, self.spin, self.mood) = (0.0, 0.0, Mood::Graze);
            self.home = flat(self.pos);
            let want = dir.length() * if fast { PACE.1 } else { PACE.0 };
            if want > 0.05 && self.face.dot(dir.normalize_or_zero()) > 0.85 && !self.passable(w, t, self.face) && let Some(to) = self.leap(w, t) {
                self.hop = Some((self.pos, to, 0.0));
            } else {
                self.go(w, t, dir.normalize_or(self.face), want, 3.2, dt);
            }
        } else {
            match self.mood {
                Mood::Down(k) => {
                    self.mood = Mood::Down(k + dt);
                    if self.slip > 0.0 {
                        let d = (2.5 * dt).min(self.slip);
                        self.slip -= d;
                        let q = flat(self.pos) - self.side() * self.tilt.signum() * d;
                        self.pos = vec3(q.x, self.ground(w, t, q), q.y);
                    }
                    if k < LIE {
                        self.spin += 14.0 * self.tilt.signum() * dt;
                        self.tilt += self.spin * dt;
                        if self.tilt.abs() > SWAY.4 {
                            fell = !std::mem::replace(&mut self.thud, true);
                            self.tilt = SWAY.4 * self.tilt.signum();
                            self.spin *= -0.22;
                        }
                    } else {
                        // Rappelt sich auf
                        self.spin = 0.0;
                        self.tilt *= 1.0 - (3.0 * dt).min(1.0);
                        if self.tilt.abs() < 0.04 {
                            self.tilt = 0.0;
                            self.mood = Mood::Graze;
                            self.flee();
                        }
                    }
                }
                Mood::Off(k) => {
                    self.mood = if k > dt { Mood::Off(k - dt) } else { Mood::Graze };
                    self.home = flat(self.pos);
                    self.tilt *= 1.0 - (6.0 * dt).min(1.0);
                    self.spin = 0.0;
                    self.go(w, t, flat(self.pos - p).normalize_or(self.face), 4.2, 3.0, dt);
                }
                Mood::Graze => {
                    self.spin += (-SWAY.0 * self.tilt - SWAY.1 * self.spin) * dt;
                    self.tilt += self.spin * dt;
                    if self.tilt.abs() >= SWAY.3 {
                        if let Some(s) = self.room(w, t) {
                            self.mood = Mood::Down(0.0);
                            (self.misses, self.thud, self.slip) = (0, false, s);
                        } else {
                            // Kein Platz zum Umfallen: Sie fängt sich und läuft weg
                            self.tilt = (SWAY.3 - 0.01) * self.tilt.signum();
                            self.flee();
                        }
                    } else if self.tilt.abs() < 0.01 && self.spin.abs() < 0.08 {
                        (self.tilt, self.spin) = (0.0, 0.0);
                    }
                    // Grast und geht ab und zu ein paar Schritte; in Gesellschaft bleibt sie stehen
                    let slot = (self.time / 5.0) as i32;
                    let strolls = self.held <= 0.0 && far > 7.0 && hash(slot, self.seed, 9).is_multiple_of(3);
                    let back = self.home - flat(self.pos);
                    let dir = if back.length() > 7.0 { back.normalize() } else { Vec2::from_angle(unit(hash(slot, self.seed, 10)) * std::f32::consts::TAU) };
                    self.go(w, t, dir, if strolls { 0.7 } else { 0.0 }, 1.1, dt);
                    low = if strolls || self.tilt != 0.0 || (far < 5.0 && slot % 2 == 0) { 0.0 } else { 1.0 };
                }
            }
        }
        self.stand(w, t, (10.0 * dt).min(1.0));
        self.low += (low - self.low) * (3.0 * dt).min(1.0);
        let loud = self.moo <= 0.0;
        if loud {
            self.moo = MOO.0 + MOO.1 * unit(hash(self.time as i32, self.seed, 12));
        }
        ((loud && far < 28.0) || fell, fell)
    }

    /// Sitzplatz; die Figur sitzt mit dem Becken auf dem Rücken.
    pub fn seat(&self) -> Vec3 {
        self.frame().transform_point3(Vec3::Y * (BACK - 0.62))
    }

    /// Wie sehr sie geht: 0 steht, 1 in vollem Schritt
    fn gait(&self) -> f32 {
        smooth(0.05, 0.40, self.speed)
    }

    /// Anteil der Schrittfolge, in dem ein Huf am Boden steht
    fn duty(&self) -> f32 {
        (STEP / stride(self.speed)).min(0.62)
    }

    /// Der Leib sinkt in den Schritt ein und schwingt zwischen den Tritten hoch.
    fn bob(&self) -> f32 {
        let up = (self.walk - std::f32::consts::PI * self.duty()).sin();
        up * up * 0.05 * (self.speed / PACE.1).min(1.0) - DIP * self.gait()
    }

    /// Huf vor (+) oder hinter der Hüfte und Höhe über dem Boden; Beine: vorn links, rechts, hinten links, rechts.
    fn hoof(&self, k: usize) -> (f32, f32) {
        if matches!(self.mood, Mood::Down(t) if t < LIE) {
            // Strampelt auf der Seite
            let t = self.time * 7.0 + k as f32 * 2.2;
            return (0.24 * t.sin(), 0.16 + 0.10 * t.cos());
        }
        // Schritt: ein Huf nach dem andern; Trab: über Kreuz; Galopp: hinten, dann vorn
        let (trot, run) = (smooth(1.2, 2.8, self.speed), smooth(4.5, 7.5, self.speed));
        let (a, b, c) = [(0.25, 0.50, 0.55), (0.75, 1.0, 0.45), (0.0, 0.0, 0.0), (0.50, 0.50, 0.12)][k];
        let late = a + (b - a) * trot + (c - b) * run;
        let u = (self.walk / std::f32::consts::TAU + late).rem_euclid(1.0);
        let (duty, g) = (self.duty(), self.gait());
        let wide = duty * stride(self.speed) * g;
        if u < duty {
            // Steht fest, während der Leib darüber hinwegzieht
            (wide * (0.5 - u / duty), 0.0)
        } else {
            let v = (u - duty) / (1.0 - duty);
            (wide * (smooth(0.0, 1.0, v) - 0.5), (v * std::f32::consts::PI).sin() * g * (0.13 + 0.12 * (self.speed / PACE.1).min(1.0)))
        }
    }

    /// Ober- und Unterschenkel, sodass der Huf dort steht, wo `hoof` ihn haben will.
    fn leg(&self, base: Mat4, k: usize) -> [(Item, Mat4); 2] {
        let hind = k > 1;
        let hip = Self::hip(k);
        let (ahead, up) = self.hoof(k);
        let (joint, sole) = (knee(hind), vec3(0.0, -HIP, if hind { 0.01 } else { 0.0 }));
        let (l1, l2) = (joint.length(), (sole - joint).length());
        let to = sole + vec3(0.0, self.under[k] + up - self.bob(), ahead * self.short[k]);
        let d = to.length().clamp(0.2, l1 + l2 - 0.0005);
        // Winkel zur Senkrechten, nach hinten positiv wie bei der Drehung um x
        let lean = |v: Vec3| (-v.z).atan2(-v.y);
        let bend = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0).acos();
        // Vorn knickt das Bein nach vorn, hinten nach hinten
        let a = lean(to) + if hind { bend } else { -bend };
        let at = vec3(0.0, -a.cos(), -a.sin()) * l1;
        let b = lean(to.normalize() * d - at);
        let top = base * Mat4::from_translation(hip);
        let items = if hind { (Item::CowHind, Item::CowHindShin) } else { (Item::CowLeg, Item::CowShin) };
        [
            (items.0, top * Mat4::from_rotation_x(a - lean(joint))),
            (items.1, top * Mat4::from_translation(at) * Mat4::from_rotation_x(b - lean(sole - joint))),
        ]
    }

    /// Körperteile mit ihrer Lage.
    pub fn parts(&self) -> [(Item, Mat4); 10] {
        // Gekippt wird über die Hufe der Seite, zu der sie sich neigt
        let edge = vec3(0.30 * self.tilt.signum(), 0.0, 0.0);
        let lift = 0.10 * (self.tilt.abs() / SWAY.4);
        let lean = Mat4::from_translation(edge + Vec3::Y * lift) * Mat4::from_rotation_z(-self.tilt) * Mat4::from_translation(-edge);
        let base = self.frame() * lean;
        let chew = 0.03 * (self.time * 6.0).sin() * self.low;
        let nod = 1.18 * self.low + chew + 0.035 * (self.walk * 2.0).sin() * self.gait();
        let [[a, b], [c, d], [e, f], [g, h]] = [0, 1, 2, 3].map(|k| self.leg(base, k));
        let coat = if self.seed % 2 == 0 { Item::Cow } else { Item::CowBrown };
        let head = if self.seed % 2 == 0 { Item::CowHead } else { Item::CowHeadBrown };
        [
            (coat, base),
            (head, base * Mat4::from_translation(vec3(0.0, 1.24 - 0.10 * self.low, 0.76 + 0.05 * self.low)) * Mat4::from_rotation_x(nod)),
            a, b, c, d, e, f, g, h,
        ]
    }
}

/// Was in diesem Schritt mit den Kühen geschah.
#[derive(Default)]
pub struct News {
    /// So weit weg muht eine
    pub moo: Option<f32>,
    /// Hier ist eine umgefallen.
    pub fell: Option<Vec3>,
    pub mounted: bool,
    /// Vom Boden aus zu hoch
    pub slipped: bool,
}

/// Setzt die Figur auf Kuh `i`.
pub fn mount(p: &mut Player, t: &mut Things, i: usize) {
    p.enter(State::Cow);
    p.vel = Vec3::ZERO;
    t.ridden = Some(i);
}

/// Steigt seitlich ab, wo Platz ist.
pub fn dismount(p: &mut Player, t: &mut Things, w: &World) {
    let Some(i) = t.ridden.take() else { return };
    let c = &mut t.cows[i];
    c.wait = 1.0;
    let (at, side, face) = (c.pos, c.side(), c.face);
    let free = |d: &Vec2, dry: bool| {
        let mut q = at + vec3(d.x, 0.1, d.y);
        let (h, rim, _) = w.sample(q.x, q.z);
        q.y = h;
        let own = flat(at);
        h - at.y < 1.2 && (!dry || (at.y - h < 1.2 && rim - h < 0.6 && h > WATER - 0.4))
            && !w.keep_out(&mut q, 0.36)
            && !t.solids.iter().any(|s| s.mid.distance(own) > 0.35 && s.push(&mut q, 0.36).is_some())
            && t.crates.iter().all(|c| flat(c.pos - q).abs().max_element() > HALF + 0.36)
    };
    let ways = [side, -side, -face * 1.6, face * 1.9, side - face, -side - face, side + face, face - side];
    // Am liebsten auf festen Boden, sonst auch ins Wasser
    let to = [true, false].into_iter().find_map(|dry| ways.into_iter().find(|d| free(d, dry)));
    p.enter(State::Air);
    // Rundum versperrt: Sprung nach oben, dann sitzt man eben wieder auf
    let d = to.unwrap_or_default();
    p.pos = at + vec3(d.x, if to.is_some() { 0.7 } else { BACK + 0.3 }, d.y);
    p.vel = vec3(d.x, 2.6, d.y);
}

/// Bewegt alle Kühe in der Nähe, die Figur auf dem Rücken und wer gerade darauf landet.
pub fn update(t: &mut Things, p: &mut Player, w: &World, dir: Vec2, fast: bool, dt: f32) -> News {
    let mut news = News::default();
    t.hush = (t.hush - dt).max(0.0);
    if p.state != State::Cow {
        t.ridden = None;
    }
    let mut herd = std::mem::take(&mut t.cows);
    let mut above = false;
    for (i, c) in herd.iter_mut().enumerate() {
        let ridden = t.ridden == Some(i);
        if !c.settled {
            c.settle(w, t);
        }
        // Nur wo das Gelände auch geladen ist
        if !ridden && flat(c.pos - p.pos).length() > 45.0 {
            continue;
        }
        let (moo, fell) = c.update(w, t, p.pos, ridden.then_some((dir, fast)), dt);
        // Wer umfällt, darf immer muhen
        if moo && (fell || t.hush <= 0.0) {
            t.hush = HUSH;
            let far = flat(c.pos - p.pos).length();
            news.moo = Some(news.moo.map_or(far, |m: f32| m.min(far)));
        }
        if !ridden && c.mood == Mood::Graze && c.tilt == 0.0 && c.held <= 0.0 {
            c.drop -= dt;
            if c.drop <= 0.0 {
                c.drop = 45.0 + 70.0 * unit(hash(c.time as i32, c.seed, 13));
                t.drop_pat(w, flat(c.pos) - c.face * 1.15);
            }
        }
        if fell {
            news.fell = Some(c.pos + vec3(c.side().x, 0.0, c.side().y) * 0.9 * c.tilt.signum());
        }
        if ridden {
            p.pos = c.seat();
            p.face = c.face;
            p.vel = vec3(c.face.x, 0.0, c.face.y) * c.speed;
        } else if t.ridden.is_none() && matches!(p.state, State::Air | State::Ground | State::Chute) && c.over(p.pos) {
            above = true;
            if p.vel.y > 0.0 || c.wait > 0.0 {
                continue;
            }
            // Abgesprungen von etwas Hohem, oder mit Schwung über eine Kiste an ihrer Seite
            let step = t.crates.iter().any(|q| flat(q.pos - c.pos).length() < 2.1 && (PERCH..BACK + 1.0).contains(&(q.pos.y + SIZE - c.pos.y)));
            if p.from - c.pos.y >= PERCH || step {
                p.enter(State::Cow);
                p.vel = Vec3::ZERO;
                t.ridden = Some(i);
                news.mounted = true;
            } else {
                // Ohne Kiste rutscht man an der Flanke ab
                let l = c.local(p.pos).x;
                let out = c.side() * if l < 0.0 { -1.0 } else { 1.0 };
                let q = flat(p.pos) + out * (0.42 + 0.40 - l.abs()).max(0.0);
                (p.pos.x, p.pos.z) = (q.x, q.y);
                p.enter(State::Air);
                p.vel = vec3(out.x * 1.5, -1.0, out.y * 1.5);
                news.slipped = true;
            }
        }
    }
    t.cows = herd;
    if !above && p.state != State::Air {
        p.from = p.pos.y;
    }
    news
}

/// Plätze nahe einer Kante oder am Hang, an denen eine Kuh gerade noch stehen kann.
pub fn brinks(g: &crate::game::Game, edges: bool, most: usize) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = Vec::new();
    for (i, j) in (-45..45).flat_map(|i| (-45..45).map(move |j| (i, j))) {
        let q = flat(g.player.pos) + vec2(i as f32, j as f32) * 0.9;
        let (h, rim, _) = g.world.sample(q.x, q.y);
        let at = vec3(q.x, h, q.y);
        let c = Cow::new(at);
        if h < 0.5 || rim - h > 0.1 || out.iter().any(|o| o.distance(at) < 6.0) || g.world.keep_out(&mut at.clone(), 1.5) || g.things.solids.iter().any(|s| s.covers(q, 2.0)) {
            continue;
        }
        let (s, r) = c.footing(&g.world, &g.things, q);
        let edge = (0..8).any(|a| { let e = q + Vec2::from_angle(a as f32 * 0.785) * 1.5; h - g.world.height(e.x, e.y) > 1.5 });
        let fits = if edges { edge } else { s.length() > 0.45 };
        if r <= 1.0 && fits {
            out.push(at);
        }
    }
    out.truncate(most);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DT, Game};
    use crate::player::Input;
    use crate::sports::Offer;
    use crate::world::Spawn;

    /// Freie, flache Weide mit einer Kuh; die Figur steht rechts daneben.
    fn pasture(seed: u32) -> (Game, Vec2) {
        let mut g = Game::new(seed);
        g.stream(usize::MAX);
        let garage = g.world.places().garage;
        let at = garage.place(0.0, -9.0);
        g.player.pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
        g.stream(usize::MAX);
        g.things.cows.clear();
        g.things.crates.clear();
        g.things.caches.clear();
        g.things.balls.clear();
        g.things.ducks.clear();
        let mut c = Cow::new(g.player.pos);
        c.face = Vec2::Y;
        let side = c.side();
        g.things.cows.push(c);
        g.things.refresh();
        let q = at + side * 0.95;
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.player.vel = Vec3::ZERO;
        g.player.enter(State::Ground);
        g.player.face = -side;
        for _ in 0..30 {
            g.step_world(&Input::default());
        }
        (g, side)
    }

    /// Auch mitten in einer Herde muht es nur ab und zu.
    #[test]
    fn herds_are_mostly_quiet() {
        use crate::sports::Noise;
        let mut g = Game::new(2);
        g.stream(usize::MAX);
        let p = g.player.pos;
        g.things.cows = (0..8).map(|k| { let q = flat(p) + Vec2::from_angle(k as f32 * 0.78) * 8.0; Cow::new(vec3(q.x, g.world.height(q.x, q.y), q.y)) }).collect();
        let mut times = Vec::new();
        for i in 0..120 * 300 {
            g.step_world(&Input::default());
            times.extend(g.sports.noises.drain(..).filter(|n| matches!(n, Noise::Moo | Noise::FarMoo)).map(|_| i as f32 / 120.0));
        }
        println!("Muh nach {times:?} s");
        assert!((2..=8).contains(&times.len()) && times.windows(2).all(|t| t[1] - t[0] > 34.0), "{times:?}");
    }

    /// Im Takt kippt sie um und steht wieder auf; mit Dauerdrücken nicht.
    #[test]
    fn cows_tip_only_in_rhythm() {
        for seed in 0..6 {
            let (mut g, side) = pasture(seed);
            let near = g.things.cows[0].pos;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Tip(0))), "seed {seed}: kein Schubsen möglich");
            let (mut n, mut down) = (0, false);
            let mut held = false;
            for _ in 0..120 * 12 {
                let c = &g.things.cows[0];
                let act = c.ready(g.player.pos) && !held && c.mood == Mood::Graze && g.player.push_t <= 0.0;
                n += act as u32;
                held = act;
                g.step_world(&Input { act, ..Default::default() });
                down |= matches!(g.things.cows[0].mood, Mood::Down(_));
                if down {
                    break;
                }
            }
            assert!(down && (3..=8).contains(&n), "seed {seed}: gekippt {down} nach {n} Schubsern");
            for _ in 0..240 {
                g.step_world(&Input::default());
            }
            let c = &g.things.cows[0];
            assert!(c.tilt < -1.3, "seed {seed}: fällt auf die Figur, {}", c.tilt);
            assert_eq!((g.sports.tipped, g.sports.points), (1, 15));
            for _ in 0..120 * 14 {
                g.step_world(&Input::default());
            }
            let c = &g.things.cows[0];
            assert!(c.standing() && c.tilt.abs() < 0.05 && flat(c.pos - near).length() > 3.0, "seed {seed}: {:?} {}", c.mood, c.tilt);
            // Wildes Drücken in festem Abstand: Ihr reicht es
            for every in [6, 24, 45] {
                let (mut g, _) = pasture(seed);
                for i in 0..120 * 8 {
                    g.step_world(&Input { act: i % every == 0, ..Default::default() });
                }
                assert_eq!(g.sports.tipped, 0, "seed {seed}: Dauerdrücken alle {every} kippt sie um");
            }
            let _ = side;
        }
    }

    /// Vom Boden geht es nicht hinauf, auch nicht mit Anlauf; von der Kiste schon.
    #[test]
    fn riding_needs_a_crate() {
        let mut total = 0.0;
        for seed in 0..6 {
            let (mut g, side) = pasture(seed);
            // Anlauf und Sprung
            let c = g.things.cows[0].pos;
            for back in [0.95, 3.0, 4.5, 6.0] {
                let q = flat(c) + side * back;
                g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
                g.player.enter(State::Ground);
                g.player.vel = Vec3::ZERO;
                for i in 0..200 {
                    let gap = g.things.cows[0].local(g.player.pos).x;
                    g.step_world(&Input { dir: -side, run: true, jump: (gap < 2.6 && g.player.state == State::Ground) || (i == 5 && back < 1.0), jump_held: true, ..Default::default() });
                    assert!(g.player.state != State::Cow, "seed {seed}: aufgesessen ohne Kiste, Anlauf {back}");
                }
            }
            for by_action in [false, true] {
                let (mut g, side) = pasture(seed);
                let c = g.things.cows[0].pos;
                // Kiste wirklich heranschieben, bis sie an der Flanke steht
                let q = flat(c) + side * 3.0;
                g.things.add(Spawn::Crate(vec3(q.x, g.world.height(q.x, q.y), q.y)));
                let q = flat(c) + side * 4.2;
                g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
                for _ in 0..120 * 5 {
                    g.step_world(&Input { dir: -side, run: true, ..Default::default() });
                }
                let gap = g.things.cows[0].local(g.things.crates[0].pos).x;
                assert!((0.8..1.7).contains(&gap), "seed {seed}: Kiste steht {gap} m neben der Kuh");
                // Auf die Kiste springen
                for i in 0..170 {
                    let ahead = g.things.cows[0].local(g.player.pos).x - gap + 0.35 * flat(g.player.vel).dot(side);
                    g.step_world(&Input { dir: if i > 8 { -side * (ahead * 2.0).clamp(-0.6, 0.6) } else { Vec2::ZERO }, jump: i == 2, jump_held: true, ..Default::default() });
                }
                assert!(g.player.pos.y - c.y > 0.9 && g.player.state == State::Ground, "seed {seed}: nicht auf der Kiste, {}", g.player.pos.y - c.y);
                if by_action {
                    assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Mount(0))));
                    g.step_world(&Input { act: true, ..Default::default() });
                } else {
                    for i in 0..120 {
                        if g.player.state != State::Cow {
                            g.step_world(&Input { dir: -side * 0.7, jump: i == 1, jump_held: i < 12, ..Default::default() });
                        }
                    }
                }
                assert_eq!(g.player.state, State::Cow, "seed {seed}: nicht aufgesessen, Aktion {by_action}");
                // Weite Runde reiten: immer trocken und über dem Boden
                let mut way = 0.0;
                for i in 0..120 * 30 {
                    let was = g.player.pos;
                    if i % 20 == 0 {
                        g.stream(usize::MAX);
                    }
                    g.step_world(&Input { dir: Vec2::from_angle(i as f32 / 900.0), run: true, ..Default::default() });
                    let c = &g.things.cows[0];
                    way += flat(g.player.pos - was).length();
                    assert!(c.pos.is_finite() && c.pos.y >= g.world.height(c.pos.x, c.pos.z) - 0.01 && c.pos.y > WATER - 0.1, "seed {seed}: Kuh bei {}", c.pos);
                    assert_eq!(g.player.state, State::Cow);
                }
                println!("von 8: Welt {seed}, {way:.0} m geritten");
                total += way;
                assert!(way > 30.0, "seed {seed}: nur {way} m geritten");
                g.step_world(&Input { act: true, ..Default::default() });
                for _ in 0..240 {
                    g.step_world(&Input::default());
                }
                assert!(g.player.state != State::Cow && g.things.ridden.is_none(), "seed {seed}: kommt nicht herunter, {:?} bei {}", g.player.state, g.player.pos);
            }
        }
        assert!(total / 12.0 > 70.0, "im Schnitt nur {} m geritten", total / 12.0);
    }

    /// Quer durch die Welt geritten, auch schräg an Wänden entlang: nie eine Wand hinauf.
    #[test]
    fn cows_do_not_climb_walls() {
        let mut met = 0;
        for seed in 0..12 {
            let (mut g, _) = pasture(seed);
            mount(&mut g.player, &mut g.things, 0);
            let main = Vec2::from_angle(seed as f32 * 1.3);
            for i in 0..120 * 40 {
                if i % 20 == 0 {
                    g.stream(usize::MAX);
                }
                let was = g.things.cows[0].pos;
                let zigzag = if i / 200 % 2 == 0 { 0.9 } else { -0.9 };
                g.step_world(&Input { dir: Vec2::from_angle(zigzag).rotate(main), run: true, ..Default::default() });
                let c = g.things.cows[0].pos;
                let s = g.world.slope(c.x, c.z, 0.3).length();
                let up = g.world.height(c.x, c.z) - g.world.height(was.x, was.z);
                assert!(s <= CLIMB || up <= 1e-4, "seed {seed}: klettert bei {c}, Steigung {s}");
                let q = flat(c) + main * 1.2;
                met += (g.world.slope(q.x, q.y, 0.3).length() > crate::world::STEEP) as u32;
            }
        }
        assert!(met > 100, "nur {met} Schritte vor einer Wand");
    }

    /// Abstand jedes Hufs vom Boden unter ihm, ohne das Anheben beim Gehen.
    /// Steht er genau neben der Kante eines Bretts, gilt der Boden, der ihn trägt.
    fn gaps(c: &Cow, g: &Game) -> [f32; 4] {
        let parts = c.parts();
        std::array::from_fn(|k| {
            let sole = vec3(0.0, -HIP, if k > 1 { 0.01 } else { 0.0 }) - knee(k > 1);
            let p = parts[2 + 2 * k + 1].1.transform_point3(sole);
            let gap = |d: Vec2| p.y - c.ground(&g.world, &g.things, flat(p) + d) - c.hoof(k).1;
            (0..8).map(|a| gap(Vec2::from_angle(a as f32 * 0.7854) * 0.03)).fold(gap(Vec2::ZERO), |a, b| if b.abs() < a.abs() { b } else { a })
        })
    }

    /// Weder im Stehen noch beim Grasen, Fliehen, Reiten oder Umfallen hängt eine Kuh in der Luft.
    #[test]
    fn cows_never_hang_in_the_air() {
        let (mut spots, mut steep, mut falls, mut refused, mut hops) = (0, 0.0f32, 0, 0, 0);
        for seed in 0..6 {
            let (mut g, _) = pasture(seed);
            for (n, at) in brinks(&g, true, 9).into_iter().chain(brinks(&g, false, 5)).enumerate() {
                spots += 1;
                // Auch auf der Kante selbst abgesetzt findet sie Halt; dann grasen, fliehen, geritten werden
                let mut c = Cow::new(at + vec3(0.4, 0.0, 0.3) * (n % 3) as f32);
                c.face = Vec2::from_angle(n as f32 * 1.1);
                g.things.cows = vec![c];
                g.things.ridden = None;
                g.things.refresh();
                for i in 0..120 * 9 {
                    let mut t = std::mem::take(&mut g.things);
                    let (a, b) = (Vec2::from_angle(n as f32 + i as f32 / 300.0), i < 240);
                    let mut herd = std::mem::take(&mut t.cows);
                    let c = &mut herd[0];
                    if !c.settled {
                        c.settle(&g.world, &t);
                    }
                    if i == 240 {
                        c.flee();
                    }
                    let scare = c.pos - vec3(a.x, 0.0, a.y) * 9.0;
                    c.update(&g.world, &t, scare, (i > 600 && i < 1020).then_some((a, i % 400 > 200)), DT);
                    t.cows = herd;
                    g.things = t;
                    let c = &g.things.cows[0];
                    if c.hop.is_some() {
                        hops += 1;
                        continue;
                    }
                    let r = c.footing(&g.world, &g.things, flat(c.pos));
                    assert!(r.1 <= 1.06, "Welt {seed}, Schritt {i}, still {b}: kein Halt bei {} ({})", c.pos, r.1);
                    steep = steep.max(c.grade.length());
                    let gap = gaps(c, &g);
                    assert!((0..4).filter(|k| c.hoof(*k).1 == 0.0).all(|k| gap[k].abs() < if c.speed < 1.5 { 0.05 } else if c.speed < 4.5 { 0.12 } else { 0.25 }), "Welt {seed}, Schritt {i}: Hufe {gap:?} über dem Boden bei {}", c.pos);
                }
                // Zur Kante hin umgestoßen
                let mut c = Cow::new(at);
                let out = (0..16).map(|a| Vec2::from_angle(a as f32 * 0.3927)).min_by(|a, b| { let h = |d: &Vec2| g.world.height(at.x + d.x * 1.5, at.z + d.y * 1.5); h(a).total_cmp(&h(b)) }).unwrap();
                c.face = vec2(-out.y, out.x);
                c.settle(&g.world, &g.things);
                c.tilt = SWAY.3 + 0.01;
                for _ in 0..240 {
                    c.update(&g.world, &g.things, at + Vec3::X * 20.0, None, DT);
                }
                if matches!(c.mood, Mood::Down(_)) {
                    falls += 1;
                    assert!(c.bed(&g.world, &g.things, flat(c.pos), 1.0), "Welt {seed}: liegt über der Kante bei {}", c.pos);
                } else {
                    refused += 1;
                }
            }
        }
        println!("von 8: {spots} Plätze, steilster Stand {steep:.2}, {falls} umgefallen, {refused} gefangen, {hops} Schritte im Sprung");
        assert!(spots >= 30 && falls >= 10 && steep > 0.4);
    }

    /// Herden gibt es manchmal, auf trockenem, ebenem Gras ohne Schnee.
    #[test]
    fn herds_graze_on_dry_meadows() {
        let mut found = Vec::new();
        for seed in 0..10 {
            let mut g = Game::new(seed);
            for k in 0..9 {
                let q = vec2((k % 3 - 1) as f32, (k / 3 - 1) as f32) * 90.0;
                g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
                g.stream(usize::MAX);
            }
            for c in &g.things.cows {
                assert!(c.pos.y > 0.3 && g.world.snow(flat(c.pos)) < 0.1);
            }
            found.push(g.things.cows.len());
        }
        println!("Kühe je Welt: {found:?}");
        assert!(found.iter().filter(|n| **n > 0).count() >= 7);
    }

    /// Alle vier Beine gehen mit, und ein Huf am Boden rutscht nicht.
    #[test]
    fn legs_walk_without_sliding() {
        let sole = |c: &Cow, k: usize| {
            let l2 = vec3(0.0, -HIP, if k > 1 { 0.01 } else { 0.0 }) - knee(k > 1);
            c.parts()[2 + 2 * k + 1].1.transform_point3(l2)
        };
        for speed in [0.7, 2.8, 4.2, 8.6] {
            let mut c = Cow::new(Vec3::ZERO);
            (c.face, c.speed) = (Vec2::Y, speed);
            let dt = 1.0 / 240.0;
            let (mut reach, mut high) = ([(9.0f32, -9.0f32); 4], [0.0f32; 4]);
            for _ in 0..1200 {
                let was = [0, 1, 2, 3].map(|k| (sole(&c, k), c.hoof(k).1));
                c.pos.z += speed * dt;
                c.walk += speed * dt * std::f32::consts::TAU / stride(speed);
                for k in 0..4 {
                    let q = sole(&c, k);
                    if was[k].1 == 0.0 && c.hoof(k).1 == 0.0 {
                        assert!((q.z - was[k].0.z).abs() < 0.12 * speed * dt + 0.001, "Tempo {speed}, Bein {k} rutscht {}", q.z - was[k].0.z);
                        assert!(q.y.abs() < 0.03, "Tempo {speed}, Bein {k} steht auf {}", q.y);
                    }
                    let z = q.z - c.pos.z;
                    reach[k] = (reach[k].0.min(z), reach[k].1.max(z));
                    high[k] = high[k].max(q.y);
                }
            }
            assert!(reach.iter().all(|r| r.1 - r.0 > 0.45) && high.iter().all(|h| *h > 0.08), "{speed}: {reach:?} {high:?}");
        }
        // Im Stand stehen alle vier Hufe unter der Hüfte
        let mut c = Cow::new(Vec3::ZERO);
        c.face = Vec2::Y;
        assert!((0..4).all(|k| sole(&c, k).y.abs() < 0.002));
    }
}
