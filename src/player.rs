//! Spielfigur: Gehen, Rennen, Springen, Klettern, Schwimmen, Treten, Schieben.

use crate::sports::Sports;
use crate::things::{self, Kind, Things, flat};
use crate::world::{STEEP, WATER, World, smooth};
use macroquad::math::{Quat, Vec2, Vec3, vec2, vec3};

/// Eingabe eines Schritts. `dir` ist schon in Weltrichtung gedreht (Länge 0..1).
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub dir: Vec2,
    pub run: bool,
    /// Stein werfen.
    pub toss: bool,
    /// Mit dem Spaten graben.
    pub dig: bool,
    pub jump: bool,
    pub jump_held: bool,
    pub dive: bool,
    /// Aktionstaste gehalten: Putten, Ball aufnehmen, Werfen.
    pub act: bool,
    /// Farbkugel schießen, Werkzeug wechseln
    pub shoot: bool,
    /// Gegenstand wechseln: -1 oder 1
    pub cycle: i32,
    /// Am Steuer: Lenkung und Gas, unabhängig von der Kamera
    pub drive: Vec2,
}

/// Kunststücke auf dem Trampolin neben dem Vorwärtssalto, der in `turns` und `roll` steckt.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Stunt {
    /// Gewünschte Rückwärtssalti und Schrauben, und wie weit sie gedreht sind
    pub back: u32,
    pub twist: u32,
    pub rb: f32,
    pub rt: f32,
    /// Grätscht gerade, und wie lange schon in diesem Sprung
    pub split: bool,
    pub long: f32,
}

impl Stunt {
    /// Mitten in einem Rückwärtssalto?
    pub fn backing(&self) -> bool {
        let r = self.rb.rem_euclid(std::f32::consts::TAU);
        self.rb < self.back as f32 * std::f32::consts::TAU && r > 0.001 && r < std::f32::consts::TAU - 0.001
    }

    /// Was an Rückwärtssalto und Schraube noch fehlt
    pub fn rest(&self) -> (f32, f32) {
        let full = |n: u32| n as f32 * std::f32::consts::TAU;
        (full(self.back) - self.rb, full(self.twist) - self.rt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum State {
    Ground,
    Air,
    Climb,
    Swim,
    /// Zieht sich über eine Kante hoch.
    Mantle,
    /// Sitzt in einem Fahrzeug
    Drive,
    /// Fliegt nach einem Energydrink.
    Fly,
    /// Hängt am Fallschirm.
    Chute,
    /// Fährt Ski oder Schlitten.
    Slide,
    /// Sitzt im Sessellift.
    Lift,
    /// Reitet auf einer Kuh.
    Cow,
    /// Hängt an einem Seil: Seilrutsche oder Sicherung.
    Zip,
    /// Wird geführt: Wasserrutsche, Gummiseil.
    Tour,
}

/// Weg am Seil, für die Füße.
#[derive(Clone, Copy)]
pub struct Line {
    pub from: Vec3,
    pub to: Vec3,
    /// Zurückgelegt: Meter auf der Rutsche, sonst Sekunden
    pub at: f32,
    pub speed: f32,
    pub zip: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Board {
    Ski,
    Sled,
}

/// Bewegung der Arme beim Spielen und Arbeiten, mit Fortschritt 0..1.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Gesture {
    #[default]
    None,
    Putt(f32),
    Throw(f32),
    Chop(f32),
    Pick(f32),
    Drive(f32),
    Stone(f32),
    Dig(f32),
    Hammer(f32),
    Bat(f32),
    Saw(f32),
    Spray(f32),
    Shoot(f32),
    Search(f32),
    /// Wirft eine Ente.
    Fling(f32),
    /// Drückt die Fernbedienung.
    Click(f32),
    /// Zündet eine Lunte an.
    Light(f32),
    /// Wirft eine Münze ein.
    Coin(f32),
    /// Trinkt eine Dose aus.
    Drink(f32),
    /// Zielt und schießt mit der Harpune.
    Spear(f32),
    /// Hält die Angel.
    Angle(f32),
    /// Hantiert am Boden, an der Feuerstelle.
    Work(f32),
    /// Isst einen Fisch.
    Eat(f32),
    /// Schneidet Schilf und schnitzt.
    Carve(f32),
    /// Hackt mit der Machete.
    Hack(f32),
    /// Spannt den Bogen (0..1), negativ: gerade geschossen.
    Bow(f32),
    /// Spielt Flöte.
    Flute(f32),
    Walkman(f32),
    /// Gießt mit der Kanne.
    Water(f32),
    /// Sitzt auf dem Schemel und melkt; Zeit seit dem Hinsetzen.
    Milk(f32),
    /// Greift im Sprung nach oben; isst die Kirschen; holt zum Spucken aus (0..1), spuckt (negativ).
    Grab,
    Munch(f32),
    Spit(f32),
    /// Zieht mit beiden Händen ruckweise an etwas
    Tug(f32),
    /// Schleckt ein Softeis, dazu die Sorte.
    Cone(f32, usize),
    /// Spannt die Zwille wie den Bogen.
    Sling(f32),
    /// Baut die Zwille zusammen.
    Craft(f32),
    /// Angelt mit der langen Stange nach Obst.
    Harvest(f32),
    /// Wirft Schlamm.
    Muck(f32),
    /// Wirft ein Ei; isst ein gekochtes, mit oder ohne Salz.
    Lob(f32),
    /// An der Wurfbude ausholen und werfen; Torte oder Schokokuss
    Pie(f32, bool),
    /// Streut Fischfutter; taucht den Kescher ein und hebt ihn heraus, am Ende mit Fisch
    Strew(f32),
    Scoop(f32, bool),
    Peel(f32, bool),
    /// Hält eine Wasserbombe wurfbereit.
    Bomb(f32),
    /// Pflückt einen Pilz und isst ihn.
    Nibble(f32),
    /// Sitzt im Schneidersitz.
    Lotus(f32),
    /// Beißt in einen Apfel.
    Snack(f32),
    /// Wirft einen Eiszapfen.
    Toss(f32),
    /// Schlägt mit dem Hammer auf den Meißel.
    Chisel(f32),
    /// Hält Salz hin.
    Feed(f32),
    /// Liegt auf dem Rücken; so weit sind Arme und Beine ausgebreitet.
    Angel(f32),
}

const RADIUS: f32 = 0.35;
const HEIGHT: f32 = 1.7;
const WALK: f32 = 3.6;
pub const RUN: f32 = 9.2;
const SWIM: f32 = 3.0;
/// Dauer eines Brustzugs.
pub const STROKE: f32 = 1.6;
const PUSH: f32 = 2.1;
/// Fliegen: Tempo, Steigen und Sinken, Höhe über dem Gelände
pub const FLY: f32 = 12.0;
const LIFT: f32 = 6.5;
pub const CEILING: f32 = 24.0;
const CLIMB: f32 = 2.3;
/// Auf Leitern: Tempo, im Laufschritt, und Höhe je Kletterzyklus
const LADDER: (f32, f32) = (7.5, 10.0);
const RUNGS: f32 = 4.2;
/// Dauer eines Kletterzyklus (rechter und linker Zug) und des Hochziehens.
pub const CLIMB_CYCLE: f32 = 1.15;
pub const MANTLE: f32 = 0.95;
/// So hoch über den Füßen greifen die Hände eine Kante.
const REACH: f32 = 1.95;
const GRAVITY: f32 = 19.0;
const JUMP: f32 = 7.8;
/// Zusätzliche Sprungkraft bei vollem Lauf.
const LEAP: f32 = 1.9;
/// Tiefe der Füße unter Wasser beim Schwimmen.
const FLOAT: f32 = 1.15;
/// So tief unter die Schluchtkante kommt die Figur höchstens.
pub const GORGE_LIMIT: f32 = 4.0;
/// Ab dieser Tiefe zählt ein Riss als Schlucht.
pub const GORGE_DEPTH: f32 = 5.0;
/// Abgrund: so tief geht es auf drei Metern hinunter, mehr als zwei Kisten; so weit davor ist Schluss.
const ABYSS: f32 = 2.6;
const BRINK: f32 = 0.25;

pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Blickrichtung in der Ebene.
    pub face: Vec2,
    pub state: State,
    /// Animationsfortschritt: Meter beim Bewegen, sonst Sekunden.
    pub anim: f32,
    pub kick_t: f32,
    pub kicks: u32,
    pub push_t: f32,
    pub pushed: f32,
    pub splash: bool,
    pub landed: bool,
    pub gesture: Gesture,
    /// Stauchen (<0) und Strecken (>0) der Figur, federt zurück.
    pub squash: f32,
    squash_v: f32,
    /// Geglättete Beschleunigung: Die Figur legt sich in Kurven.
    pub lean: Vec2,
    /// Restzeit der Landehocke.
    pub land_t: f32,
    /// Bremst scharf oder wechselt die Richtung.
    pub skid: bool,
    /// Hängt mit gestreckten Armen an einer Kante.
    pub hanging: bool,
    /// Fahrzeug, Neigung und Lenkung auf dem Sitz
    pub ride: Option<usize>,
    pub tilt: Quat,
    pub steer: f32,
    /// Wippen auf Brett und Bulle (-1..1)
    pub wobble: f32,
    /// Trägt Badesachen.
    pub suit: bool,
    /// Taucht: schwebt unter Wasser, bis die Sprungtaste nach oben führt.
    pub deep: bool,
    /// Trägt Lederjacke, Fliegerkappe und Brille.
    pub pilot: bool,
    /// Trägt Winterkleidung.
    pub coat: bool,
    /// Liegt auf dem Rücken (0..1)
    pub lie: f32,
    /// Rollt sich dabei um die eigene Achse
    pub spin: f32,
    /// Von oben bis unten voller Schlamm
    pub muddy: bool,
    /// Freches Mädchen statt frechem Jungen
    pub girl: bool,
    pub tour: Option<crate::park::Tour>,
    /// Fliegt gerade vom Trampolin hoch; Sprungtaste gehalten.
    pub bounce: bool,
    pub stunt: Stunt,
    pub held: bool,
    /// Auf Schlittschuhen
    pub skates: bool,
    /// In einen Vogel verwandelt
    pub bird: bool,
    /// Sitzt auf dem fliegenden Teppich
    pub carpet: bool,
    /// Lenkwunsch während einer geführten Fahrt
    pub helm: Vec2,
    /// Tauchen gehalten
    pub sink: bool,
    /// Wirkung eines Pilzes
    pub trip: Option<crate::fungus::Trip>,
    /// Höhe, von der aus zuletzt abgesprungen wurde
    pub from: f32,
    /// Sessel im Lift
    pub chair: Option<usize>,
    pub line: Option<Line>,
    pub board: Option<Board>,
    /// Abfahrt: Höhe am Anfang, Spitzentempo, Zeit in der Luft
    begin: f32,
    top: f32,
    hop: f32,
    /// Gerade beendete Abfahrt: Höhenmeter und Spitzentempo
    pub done: Option<(f32, f32)>,
    /// Gelandeter Salto auf Ski oder Schlitten
    pub flipped: bool,
    /// Gegen einen Baum gefahren
    pub bumped: bool,
    /// So weit ist der Fallschirm offen (0..1).
    pub canopy: f32,
    /// Verbleibende Flugzeit in Sekunden, läuft nur in der Luft
    pub flight: f32,
    /// Drehung beim Sprung ins Wasser (nach vorn) und offene Salti
    pub roll: f32,
    pub turns: u32,
    /// Höchster Punkt des laufenden Sprungs
    pub apex: f32,
    /// Saltos, Grätsche und Abrollen aus dem Lauf
    pub flow: crate::parkour::Flow,
    /// Gerade eingetaucht: Fallhöhe und Salti
    pub dived: Option<(f32, u32)>,
    /// Leiter: Fuß, Oberkante, Richtung
    pub ladder: Option<(Vec3, f32, Vec2)>,
    /// Start und Ziel beim Hochziehen.
    mantle: (Vec3, Vec3),
    coyote: f32,
    buffer: f32,
    /// Rettungsrichtung beim Sturz in eine Schlucht.
    rescue: Option<Vec2>,
    still: f32,
    /// Steht vor einem Abgrund und will weiter; hinüber geht es nur mit einem Sprung.
    pub brink: bool,
    /// Schwung beim Anhalten an der Kante, kurz auch für einen etwas späten Absprung
    rush: (Vec2, f32),
    /// Ohne Absprung in der Luft, von einer Stufe gelaufen
    stepped: bool,
}

impl Player {
    pub fn new(w: &World) -> Self {
        Player {
            pos: vec3(0.5, w.height(0.5, 0.5), 0.5),
            vel: Vec3::ZERO,
            face: vec2(0.0, -1.0),
            state: State::Ground,
            anim: 0.0,
            kick_t: 0.0,
            kicks: 0,
            push_t: 0.0,
            pushed: 0.0,
            splash: false,
            landed: false,
            gesture: Gesture::None,
            squash: 0.0,
            squash_v: 0.0,
            lean: Vec2::ZERO,
            land_t: 0.0,
            skid: false,
            hanging: false,
            ride: None,
            tilt: Quat::IDENTITY,
            steer: 0.0,
            suit: false,
            deep: false,
            pilot: false,
            coat: false,
            lie: 0.0,
            spin: 0.0,
            muddy: false,
            girl: false,
            tour: None,
            bounce: false,
            stunt: Stunt::default(),
            flow: Default::default(),
            held: false,
            skates: false,
            bird: false,
            carpet: false,
            helm: Vec2::ZERO,
            sink: false,
            wobble: 0.0,
            trip: None,
            from: 0.0,
            chair: None,
            line: None,
            board: None,
            begin: 0.0,
            top: 0.0,
            hop: 0.0,
            done: None,
            flipped: false,
            bumped: false,
            canopy: 0.0,
            flight: 0.0,
            roll: 0.0,
            turns: 0,
            apex: 0.0,
            dived: None,
            ladder: None,
            mantle: (Vec3::ZERO, Vec3::ZERO),
            coyote: 0.0,
            buffer: 0.0,
            rescue: None,
            still: 0.0,
            brink: false,
            rush: (Vec2::ZERO, 0.0),
            stepped: false,
        }
    }

    pub fn speed(&self) -> f32 {
        flat(self.vel).length()
    }

    /// Dreht gerade einen Salto?
    pub fn tucked(&self) -> bool {
        self.roll < self.turns as f32 * std::f32::consts::TAU - 0.4
    }

    pub fn enter(&mut self, s: State) {
        self.set(s);
        self.gesture = Gesture::None;
    }

    fn set(&mut self, s: State) {
        if self.state != s {
            if s == State::Swim && self.state == State::Air && self.apex > WATER + 2.4 {
                self.dived = Some((self.apex - WATER, self.turns));
            }
            if s == State::Air {
                self.apex = self.pos.y;
                self.turns = 0;
                self.roll = 0.0;
            } else if s == State::Swim {
                self.roll %= std::f32::consts::TAU;
            } else {
                self.roll = 0.0;
            }
            if s != State::Climb {
                self.ladder = None;
            }
            self.splash |= s == State::Swim;
            if s == State::Ground && self.state == State::Air && self.vel.y < -3.0 {
                self.landed |= self.vel.y < -6.0;
                self.land_t = 0.17;
                self.squash_v = self.vel.y.max(-14.0) * 0.32;
            }
            self.state = s;
            self.stepped = false;
            self.deep = false;
            self.anim = 0.0;
            self.rescue = None;
            self.still = 0.0;
        }
    }

    fn accelerate(&mut self, target: Vec2, rate: f32, dt: f32) {
        let v = flat(self.vel);
        let v = v + (target - v).clamp_length_max(rate * dt);
        self.vel.x = v.x;
        self.vel.z = v.y;
    }

    fn jump(&mut self, v: f32) {
        self.squash_v = 3.4;
        self.set(State::Air);
        self.stepped = false;
        self.vel.y = v;
        self.buffer = 0.0;
        self.coyote = 0.0;
    }

    fn grab(&mut self, uphill: Vec2) {
        self.set(State::Climb);
        self.vel = Vec3::ZERO;
        self.face = uphill;
    }

    pub fn update(&mut self, w: &World, t: &mut Things, i: &Input, dt: f32) {
        self.held = i.jump_held;
        self.helm = i.dir;
        self.sink = i.dive;
        if matches!(self.state, State::Drive | State::Lift | State::Cow | State::Tour) {
            self.anim += dt;
            self.lean = Vec2::ZERO;
            self.squash = 0.0;
            return;
        }
        self.buffer = if i.jump { 0.12 } else { self.buffer - dt };
        self.coyote -= dt;
        self.kick_t -= dt;
        self.push_t -= dt;
        self.land_t -= dt;
        self.rush.1 -= dt;
        self.brink = false;
        if self.state != State::Chute {
            self.canopy = (self.canopy - 1.5 * dt).max(0.0);
        }
        self.squash_v += (-260.0 * self.squash - 17.0 * self.squash_v) * dt;
        self.squash = (self.squash + self.squash_v * dt).clamp(-0.28, 0.24);
        let speed_before = flat(self.vel);
        if !matches!(self.state, State::Climb | State::Mantle | State::Slide | State::Zip) && i.dir.length() > 0.15 {
            // Weich in die Laufrichtung drehen
            let a = self.face.angle_between(i.dir);
            let quick = if self.state == State::Fly && self.magic(crate::fungus::Magic::Dragon) { 3.8 } else { 16.0 };
            self.face = Vec2::from_angle(a * (quick * dt).min(1.0)).rotate(self.face).normalize();
        }
        let (before, was) = (self.pos, self.state);
        if crate::parkour::start(self, w, t, i, dt) {
            // Die Taste gehört dem Salto, nicht dem nächsten Sprung
            self.buffer = 0.0;
        }
        match self.state {
            State::Ground => self.ground(w, t, i, dt),
            State::Air => self.air(w, t, i, dt),
            State::Climb => self.climb(w, i, dt),
            State::Swim => self.swim(w, i, dt),
            State::Mantle => self.pull_up(dt),
            State::Fly => self.fly(w, t, i, dt),
            State::Chute => self.chute(w, t, i, dt),
            State::Slide => self.slide(w, t, i, dt),
            State::Zip => self.glide(dt),
            State::Drive | State::Lift | State::Cow | State::Tour => {}
        }
        crate::parkour::turn(self, was, w, t, dt);
        let acc = (flat(self.vel) - speed_before) / dt;
        self.lean += (acc - self.lean) * (9.0 * dt).min(1.0);
        self.collide_crates(w, t, i, dt);
        if !matches!(self.state, State::Climb | State::Mantle | State::Zip) {
            for s in &t.solids {
                // Wer im Wasser auf ein Dach sinkt, bleibt darauf
                if s.roof && was == State::Swim && before.y > s.top - 0.35 && self.pos.y < s.top && s.covers(flat(self.pos), 0.0) {
                    (self.pos.y, self.vel.y) = (s.top, self.vel.y.max(0.0));
                    continue;
                }
                // Unter einer Decke stößt nur der Kopf an
                if s.roof && self.pos.y < s.low {
                    if self.pos.y > s.low - 1.75 && s.covers(flat(self.pos), 0.0) && self.vel.y > 0.0 {
                        self.vel.y = 0.0;
                        self.pos.y = s.low - 1.75;
                    }
                    continue;
                }
                if let Some(n) = s.push(&mut self.pos, RADIUS) {
                    let into = flat(self.vel).dot(n).min(0.0);
                    self.vel -= vec3(n.x, 0.0, n.y) * into;
                }
            }
        }
        // Im Tor stößt der Kopf ans Dachnetz
        if let Some(top) = t.net_above(self.pos) && self.pos.y < top - 0.3 && self.pos.y > top - HEIGHT && self.vel.y > 0.0 {
            self.vel.y = 0.0;
            self.pos.y = before.y.min(self.pos.y);
        }
        let mut p = self.pos;
        if w.keep_out(&mut p, RADIUS) && self.state == State::Slide && self.speed() > 3.0 {
            self.vel *= 0.2;
            self.bumped = true;
        }
        if let Some(c) = &w.canal && c.keep(&mut p, RADIUS, HEIGHT) {
            let d = flat(p - self.pos).normalize_or_zero();
            self.vel -= vec3(d.x, 0.0, d.y) * flat(self.vel).dot(d).min(0.0);
            if p.y < self.pos.y {
                self.vel.y = self.vel.y.min(0.0);
            }
        }
        self.pos = p;
        // Nie unter die Oberfläche und nie tiefer in eine Schlucht als erlaubt.
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        self.pos.y = self.pos.y.max(h);
        if rim - h > GORGE_DEPTH && self.pos.y < rim - GORGE_LIMIT {
            let (bh, brim, _) = w.sample(before.x, before.z);
            let was_ok = brim - before.y <= GORGE_LIMIT || brim - bh <= GORGE_DEPTH;
            if was_ok && !matches!(self.state, State::Air | State::Fly | State::Chute) {
                self.pos = before;
                self.vel = Vec3::ZERO;
            } else {
                self.pos.y = rim - GORGE_LIMIT;
                self.vel.y = self.vel.y.max(0.0);
            }
        }
    }

    /// Bergauf-Richtung, falls in Richtung `dir` eine Wand beginnt.
    fn wall(&self, w: &World, dir: Vec2) -> Option<Vec2> {
        let d = dir.normalize_or_zero();
        let q = flat(self.pos) + d * 0.35;
        let rise = (w.height(q.x, q.y) - self.pos.y) / 0.35;
        let g = w.slope(q.x, q.y, 0.3);
        (rise > STEEP && g.dot(d) > 0.0).then(|| g.normalize())
    }

    /// Boden bei `q`: Gelände, Kiste, Mauer oder Brücke.
    fn level(&self, w: &World, t: Option<&Things>, q: Vec2) -> f32 {
        let (h, rim, _) = w.sample(q.x, q.y);
        // Ein See fängt den Sturz auf, eine Schlucht nicht
        let h = if rim - h > GORGE_DEPTH { h } else { h.max(w.water(q.x, q.y)) };
        t.and_then(|t| t.support(vec3(q.x, self.pos.y, q.y))).map_or(h, |y| y.max(h))
    }

    /// Abstand von `at` bis zur nächsten Kante eines Abgrunds, höchstens `BRINK`.
    fn margin(&self, w: &World, t: Option<&Things>, at: Vec2) -> f32 {
        const STEP: f32 = 0.05;
        let here = self.level(w, t, at);
        let mut gap = (BRINK / STEP).round() as i32;
        for k in 0..16 {
            let d = Vec2::from_angle(k as f32 / 16.0 * std::f32::consts::TAU);
            let mut high = here;
            for n in 0..gap {
                let next = self.level(w, t, at + d * ((n + 1) as f32 * STEP));
                if high - next > STEEP * STEP {
                    if (1..=12).any(|m| high - self.level(w, t, at + d * (n as f32 * STEP + m as f32 * 0.25)) > ABYSS) {
                        gap = n;
                    }
                    break;
                }
                high = next;
            }
        }
        gap as f32 * STEP
    }

    /// Hält vor einem Abgrund an; an der Kante entlang und von ihr weg geht es weiter.
    fn halt(&mut self, w: &World, t: &Things, dt: f32) {
        let v = flat(self.vel);
        // Oben im Kletterwald gibt es Geländer und Sicherungsseile
        if v.length() < 0.01 || t.forest.as_ref().is_some_and(|f| f.aloft(self.pos)) {
            return;
        }
        let at = flat(self.pos);
        // Kisten, Mauern und Brücken nur beachten, wenn welche in Reichweite sind
        let near = t.crates.iter().any(|c| flat(c.pos).distance(at) < 5.0)
            || t.solids.iter().any(|s| s.nearest(at).distance(at) < 4.0)
            || t.bridges.iter().any(|b| b.a.distance(self.pos).min(b.b.distance(self.pos)) < b.length() + 4.0)
            || t.canal.as_ref().is_some_and(|c| c.off(at) < 12.0)
            || t.vine.as_ref().is_some_and(|v| v.grown() && flat(v.pos).distance(at) < 7.0)
            || t.forest.as_ref().is_some_and(|f| crate::canopy::distance(&f.spot, at) < 4.0);
        let t = near.then_some(t);
        if self.margin(w, t, at + v * dt) >= BRINK - 0.01 {
            return;
        }
        let (now, here) = (self.margin(w, t, at), self.level(w, t, at));
        let fine = |v: Vec2| {
            let q = at + v * dt;
            let m = self.margin(w, t, q);
            m >= now - 0.01 && (m > 0.01 || self.level(w, t, q) > here - 0.6 * v.length() * dt)
        };
        let way = [0.0, 0.3, -0.3, 0.7, -0.7, 1.1, -1.1, 1.4, -1.4].into_iter().map(|a: f32| (a, Vec2::from_angle(a).rotate(v) * a.cos())).find(|(_, v)| fine(*v));
        if way.is_none_or(|(a, _)| a.abs() > 0.9) {
            self.brink = true;
        }
        if v.length() > WALK && way.is_none_or(|(a, _)| a != 0.0) && (self.rush.1 <= 0.0 || v.length() > self.rush.0.length()) {
            self.rush = (v, 0.2);
        }
        (self.vel.x, self.vel.z) = way.map_or(Vec2::ZERO, |(_, v)| v).into();
    }

    fn ground(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        let want = i.dir.length();
        let max = if self.push_t > 0.0 {
            PUSH * if i.run { 1.5 } else { 1.0 }
        } else if i.run {
            RUN
        } else {
            WALK
        };
        // Kräftiger Antritt, dann Schwung bis zur Höchstgeschwindigkeit; Richtungswechsel rutschen.
        let turn = flat(self.vel).normalize_or_zero().dot(i.dir);
        self.skid = self.speed() > 5.0 && turn < 0.1 && (want > 0.1 || !self.skates);
        let rate = if self.skid {
            30.0
        } else if want < 0.1 {
            26.0
        } else if i.run {
            34.0 - 20.0 * (self.speed() / RUN).min(1.0)
        } else {
            40.0
        };
        // Auf dem Eis gleitet es: langsam schneller werden, kaum bremsen
        let (max, rate) = if self.skates { (max * 1.2, if self.skid { 11.0 } else if want < 0.1 { 0.9 } else { 8.0 }) } else { (max, rate) };
        self.accelerate(i.dir * max, rate, dt);
        self.anim += if self.speed() > 0.3 { self.speed() * dt } else { dt };
        if self.buffer > 0.0 {
            if self.rush.1 > 0.0 && self.rush.0.dot(i.dir) > 0.0 {
                // Etwas zu spät gedrückt: mit dem vollen Anlauf in die gewünschte Richtung
                let v = i.dir.normalize() * self.rush.0.length();
                (self.vel.x, self.vel.z) = v.into();
                self.rush.1 = 0.0;
            }
            self.jump(JUMP + LEAP * (self.speed() / RUN).min(1.0));
            return;
        }
        if want > 0.2
            && let Some(l) = t.tower.as_ref().and_then(|s| crate::drive::ladder(s, w, self.pos, i.dir)).or_else(|| t.forest.as_ref()?.ladder(self.pos, i.dir)).or_else(|| t.vine.as_ref()?.ladder(self.pos, i.dir)) {
                self.grab(l.2);
                self.pos = l.0 + Vec3::Y * 0.05;
                self.ladder = Some(l);
                return;
            }
        let top = t.support(self.pos);
        let on_crate = top.is_some_and(|y| y > w.height(self.pos.x, self.pos.z));
        if want > 0.2 && !on_crate && self.push_t <= 0.0
            && let Some(up) = self.wall(w, i.dir) {
                self.grab(up);
                return;
            }
        self.halt(w, t, dt);
        self.pos += vec3(self.vel.x, 0.0, self.vel.z) * dt;
        let h = w.height(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        let drop = self.pos.y - floor;
        // Bergab folgt die Figur dem Boden, über Kanten hinweg fällt sie.
        if drop > 0.04 + self.speed() * dt * 1.4 {
            self.vel.y = 0.0;
            self.set(State::Air);
            self.coyote = 0.12;
            self.stepped = true;
            return;
        }
        self.pos.y = floor;
        self.vel.y = 0.0;
        if floor == h && h < w.water(self.pos.x, self.pos.z) - FLOAT - 0.1 {
            self.set(State::Swim);
        }
    }

    fn air(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        self.apex = self.apex.max(self.pos.y);
        // Mit Flugzeit im Bauch hebt der zweite Sprung ab
        let dragon = self.magic(crate::fungus::Magic::Dragon);
        if (i.jump && self.airtime() > 0.0 && self.coyote <= 0.0 && self.anim > 0.05) || (dragon && i.jump_held && self.vel.y < 3.5) {
            self.take_off();
            return;
        }
        // Hoch über dem See: Sprungtaste dreht Salti, vor dem Eintauchen Kopf nach unten
        let below = w.height(self.pos.x, self.pos.z);
        if self.bounce || (self.suit && below < w.water(self.pos.x, self.pos.z) - 1.5 && self.pos.y > w.water(self.pos.x, self.pos.z)) {
            use std::f32::consts::TAU;
            if i.jump && self.coyote <= 0.0 && (self.pos.y > w.water(self.pos.x, self.pos.z) + 1.0 && (!self.bounce || self.anim > 0.12)) {
                self.turns += 1;
                self.buffer = 0.0;
            }
            let full = self.turns as f32 * TAU;
            if self.roll < full && !self.stunt.backing() {
                self.roll = (self.roll + 10.5 * dt).min(full);
            } else if self.roll >= full && self.vel.y < -5.5 && !self.bounce {
                self.roll = (self.roll + 6.0 * dt).min(full + 2.7);
            }
        }
        if self.buffer > 0.0 && self.coyote > 0.0 {
            self.jump(JUMP + LEAP * (self.speed() / RUN).min(1.0));
        }
        // Schneller Absprung, kurzes Schweben am höchsten Punkt, kräftiger Fall
        let g = if self.bounce {
            GRAVITY
        } else if self.vel.y > 0.0 && !i.jump_held {
            GRAVITY * 2.0
        } else if self.vel.y.abs() < 1.6 {
            GRAVITY * 0.62
        } else if self.vel.y < 0.0 {
            GRAVITY * 1.35
        } else {
            GRAVITY
        };
        self.vel.y = (self.vel.y - g * dt).max(-22.0);
        let max = if i.run { RUN } else { WALK }.max(self.speed().min(RUN));
        if i.dir.length() > 0.1 {
            self.accelerate(i.dir * max, 16.0, dt);
        } else {
            self.accelerate(Vec2::ZERO, 5.0, dt);
        }

        // Nicht abstürzen: In der Schlucht rettet sich die Figur an die Wand.
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let in_gorge = rim - h > GORGE_DEPTH;
        if in_gorge && self.pos.y < rim - 0.9 {
            let d = *self.rescue.get_or_insert_with(|| nearest_wall(w, self.pos, i.dir));
            self.vel = vec3(d.x * 5.0, self.vel.y.max(-1.5), d.y * 5.0);
        }

        if self.stepped {
            self.halt(w, t, dt);
        }
        self.pos += self.vel * dt;
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let top = t.support(self.pos).filter(|y| *y > h);
        if let Some(y) = top
            && self.vel.y <= 0.0 && self.pos.y <= y {
                self.pos.y = y;
                self.set(State::Ground);
                self.vel.y = 0.0;
                return;
            }
        // Nur im Fallen: Wer gerade abspringt, ist nicht schon wieder gelandet
        if self.vel.y <= 0.0 && h < w.water(self.pos.x, self.pos.z) - FLOAT - 0.1 && self.pos.y < w.water(self.pos.x, self.pos.z) - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
            return;
        }
        if self.pos.y <= h {
            let g = w.slope(self.pos.x, self.pos.z, 0.3);
            let depth = h - self.pos.y;
            self.pos.y = h;
            if g.length() > STEEP {
                let up = g.normalize();
                if self.rescue.is_some() || rim - h > 1.5 || i.dir.dot(up) > 0.2 {
                    self.grab(up);
                    return;
                }
                // An der Wand entlang nach unten rutschen
                let n = vec3(-g.x, 1.0, -g.y).normalize();
                let vn = self.vel.dot(n).min(0.0);
                self.vel -= n * vn;
                let out = up * (depth / g.length()).min(0.1);
                self.pos.x -= out.x;
                self.pos.z -= out.y;
                self.pos.y = w.height(self.pos.x, self.pos.z);
                self.still = if self.vel.length() < 0.8 { self.still + dt } else { 0.0 };
                if self.still > 0.15 {
                    self.set(State::Ground);
                }
            } else if self.vel.y <= 0.5 {
                self.set(State::Ground);
                self.vel.y = 0.0;
            }
        }
    }

    /// Das Trampolin schleudert die Figur hoch.
    pub fn launch(&mut self, up: f32) {
        self.jump(up);
        (self.bounce, self.stunt) = (true, Stunt::default());
    }

    pub fn take_off(&mut self) {
        self.set(State::Fly);
        self.buffer = 0.0;
        self.squash_v = 3.0;
        self.vel.y = self.vel.y.max(5.0);
    }

    /// Springt ab: Hoch genug öffnet sich der Fallschirm, sonst fällt die Figur das kurze Stück.
    pub fn bail(&mut self, w: &World, t: &Things) {
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).unwrap_or(h).max(rim).max(w.water(self.pos.x, self.pos.z));
        self.set(if self.pos.y > floor + 3.0 { State::Chute } else { State::Air });
    }

    /// Kurzer Fall, dann trägt der Schirm; der Stick lenkt, Tauchen sinkt schneller.
    fn chute(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        self.canopy = ((self.anim - 0.2) / 0.6).clamp(0.0, 1.0);
        if i.jump && self.airtime() > 0.0 && self.anim > 0.4 {
            self.take_off();
            return;
        }
        let sink = if i.dive { -5.5 } else { -2.8 };
        if self.canopy > 0.3 {
            self.vel.y += (sink - self.vel.y).clamp(-20.0 * dt, 34.0 * dt);
        } else {
            self.vel.y -= GRAVITY * dt;
        }
        self.accelerate(i.dir * 5.5, 9.0, dt);
        let next = flat(self.pos) + flat(self.vel) * dt;
        if w.height(next.x, next.y) > self.pos.y + 0.3 {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
        self.pos += self.vel * dt;
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        if h < w.water(self.pos.x, self.pos.z) - FLOAT - 0.1 && self.pos.y < w.water(self.pos.x, self.pos.z) - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
        } else if self.pos.y <= floor {
            self.pos.y = floor;
            self.vel.y = 0.0;
            // Auf ebenem Boden geht es im Laufen weiter
            let flat = floor > h || w.slope(self.pos.x, self.pos.z, 0.3).length() < STEEP;
            self.set(if flat { State::Ground } else { State::Air });
        } else if rim - h > GORGE_DEPTH && self.pos.y < rim - 0.6 {
            // In der Schlucht rettet sich die Figur wie beim Sprung
            self.set(State::Air);
        }
    }

    /// Schwebt ohne Eingabe auf der Stelle; Springen steigt, Tauchen sinkt und landet.
    fn fly(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        self.anim += dt;
        // Der Teppich fliegt, so lange man will
        let dragon = self.magic(crate::fungus::Magic::Dragon);
        self.flight = if self.carpet || dragon { self.flight } else { (self.flight - dt).max(0.0) };
        if self.airtime() <= 0.0 && !self.carpet {
            self.bail(w, t);
            return;
        }
        if dragon {
            // Schwer und schnell: Er braucht Schwung und gleitet aus
            self.accelerate(i.dir * if i.run { FLY * 1.25 } else { FLY * 0.65 }, if i.dir.length() > 0.1 { 11.0 } else { 6.0 }, dt);
        } else {
            self.accelerate(i.dir * if i.run { FLY } else { WALK }, if self.bird || self.carpet { 15.0 } else { 20.0 }, dt);
        }
        let level = |q: Vec2| { let (h, rim, _) = w.sample(q.x, q.y); (h.max(w.water(q.x, q.y)), rim.max(w.water(q.x, q.y))) };
        let (_, rim) = level(flat(self.pos));
        let mut lift = if i.jump_held { LIFT } else if i.dive { -LIFT } else { 0.0 };
        if self.pos.y > rim + if self.bird || self.carpet || dragon { CEILING * 1.6 } else { CEILING } {
            lift = lift.min(-1.5);
        }
        // Vor einer Felswand rechtzeitig hochziehen
        let ahead = (1..=5).map(|k| level(flat(self.pos) + flat(self.vel) * (k as f32 * 0.12)).0).fold(f32::MIN, f32::max);
        if !i.dive && self.speed() > 0.5 && ahead + 0.6 > self.pos.y {
            lift = 10.0;
        }
        self.vel.y += (lift - self.vel.y).clamp(-26.0 * dt, 26.0 * dt);
        let next = flat(self.pos) + flat(self.vel) * dt;
        if w.height(next.x, next.y) > self.pos.y + 0.3 {
            self.vel.x = 0.0;
            self.vel.z = 0.0;
        }
        self.pos += self.vel * dt;
        if self.carpet {
            // Er mag kein Wasser
            self.pos.y = self.pos.y.max(w.water(self.pos.x, self.pos.z) + 0.15);
        }
        let h = w.height(self.pos.x, self.pos.z);
        let floor = t.support(self.pos).map_or(h, |y| y.max(h));
        if self.pos.y <= floor && (self.vel.y <= 0.0 || floor > h) {
            self.pos.y = floor;
            self.vel.y = 0.0;
            if i.dive && !(self.bird && self.flight > crate::bird::TIME - 2.0) && (floor > h || w.slope(self.pos.x, self.pos.z, 0.3).length() < STEEP) {
                self.set(State::Ground);
            }
        }
        if h < w.water(self.pos.x, self.pos.z) - FLOAT - 0.1 && self.pos.y < w.water(self.pos.x, self.pos.z) - FLOAT + 0.2 {
            self.set(State::Swim);
            self.vel *= 0.4;
        }
    }

    /// Schnallt Ski an oder setzt sich auf den Schlitten.
    pub fn strap(&mut self, b: Board) {
        self.set(State::Slide);
        self.board = Some(b);
        self.vel.y = 0.0;
        (self.begin, self.top, self.hop) = (self.pos.y, 0.0, 0.0);
        (self.turns, self.roll) = (0, 0.0);
    }

    pub fn unstrap(&mut self) {
        self.finish_run();
        self.board = None;
        self.roll = 0.0;
        self.set(if self.hop > 0.0 { State::Air } else { State::Ground });
    }

    fn finish_run(&mut self) {
        if self.begin - self.pos.y > 10.0 {
            self.done = Some((self.begin - self.pos.y, self.top));
        }
        (self.begin, self.top) = (self.pos.y, 0.0);
    }

    /// Hangabwärts gleiten: Der Stick lenkt, nach hinten bremst, auf Ebenen schiebt man an.
    fn slide(&mut self, w: &World, t: &Things, i: &Input, dt: f32) {
        use std::f32::consts::TAU;
        let ski = self.board != Some(Board::Sled);
        let g = w.slope(self.pos.x, self.pos.z, 0.6);
        let along = g.dot(self.face);
        let mut v = self.speed();
        self.anim += v * dt;
        let want = i.dir.length();
        let turn = |face: Vec2, to: Vec2, most: f32| Vec2::from_angle(face.angle_between(to).clamp(-most, most)).rotate(face).normalize();
        let air = self.hop > 0.0;
        self.skid = false;
        if air {
            self.hop += dt;
            let floor = w.height(self.pos.x, self.pos.z);
            if i.jump && self.hop > 0.08 && self.pos.y > floor + 0.35 {
                self.turns += 1;
                self.buffer = 0.0;
            }
            if self.roll < self.turns as f32 * TAU {
                self.roll = (self.roll + 11.0 * dt).min(self.turns as f32 * TAU);
            }
        } else {
            self.skid = want > 0.3 && i.dir.dot(self.face) < -0.45 * want;
            if want > 0.2 && !self.skid {
                let before = self.face;
                self.face = turn(self.face, i.dir, want * if ski { 2.6 } else { 1.7 } * dt);
                // Enge Kurven kosten Schwung
                v *= 1.0 - 0.18 * before.angle_between(self.face).abs();
            } else if g.length() > 0.08 && v < 3.0 {
                self.face = turn(self.face, -g.normalize(), 2.0 * dt);
            }
            v -= 9.8 * along / (1.0 + along * along) * dt;
            let drag = if ski { 0.25 + 0.0065 * v * v } else { 0.40 + 0.0080 * v * v };
            // Auf Gras bleibt man bald stehen
            let drag = drag + 5.0 * (1.0 - w.snow(flat(self.pos))) * (v / 3.0).min(1.0);
            v = (v - (drag + if self.skid { 9.0 } else { 0.0 }) * dt).max(0.0);
            if want > 0.2 && !self.skid && along < 0.25 && v < if ski { 3.6 } else { 2.4 } {
                v += 4.5 * dt;
            }
            if self.buffer > 0.0 {
                self.buffer = 0.0;
                self.vel.y = self.vel.y.max(0.0) + 5.6;
                self.squash_v = 2.4;
                self.hop = dt;
            }
        }
        self.vel.x = self.face.x * v;
        self.vel.z = self.face.y * v;
        self.vel.y -= 15.0 * dt;
        let was = self.pos;
        self.pos += self.vel * dt;
        let ground = |p: Vec3| { let h = w.height(p.x, p.z); t.support(p).map_or(h, |y| y.max(h)) };
        let mut floor = ground(self.pos);
        if v > 0.0 && (floor - was.y) / (v * dt) > 1.5 && floor > self.pos.y {
            // Vor einer Wand ist Schluss
            self.pos = vec3(was.x, self.pos.y, was.z);
            (self.vel.x, self.vel.z) = (0.0, 0.0);
            floor = ground(self.pos);
        }
        if self.pos.y <= floor {
            self.vel.y = if air { 0.0 } else { ((floor - was.y) / dt).clamp(-20.0, 8.0) };
            self.pos.y = floor;
            if self.hop > 0.25 {
                self.landed = true;
                self.squash_v = -2.6;
                self.flipped |= self.turns > 0 && self.roll > self.turns as f32 * TAU - 1.2;
            }
            (self.hop, self.turns, self.roll) = (0.0, 0, 0.0);
        } else if self.hop == 0.0 && self.pos.y > floor + 0.05 {
            self.hop = dt;
        }
        self.top = self.top.max(self.speed());
        let up = if self.hop > 0.0 { Vec3::Y } else { w.normal(self.pos.x, self.pos.z) };
        self.tilt = self.tilt.slerp(Quat::from_rotation_arc(Vec3::Y, up), (9.0 * dt).min(1.0));
        if self.hop == 0.0 && self.speed() < 0.8 {
            self.finish_run();
        }
        let (h, rim, _) = w.sample(self.pos.x, self.pos.z);
        if (h < w.water(self.pos.x, self.pos.z) - 0.35 && self.pos.y < w.water(self.pos.x, self.pos.z) + 0.1) || (rim - h > 1.5 && self.pos.y < rim - 0.4) {
            // Ins Wasser oder in eine Schlucht: Ausrüstung weg, dann geht es zu Fuß weiter
            let wet = h < w.water(self.pos.x, self.pos.z) - 0.35 && self.pos.y < w.water(self.pos.x, self.pos.z) + 0.1;
            self.unstrap();
            self.set(if wet { State::Swim } else { State::Air });
        }
    }

    /// Kante über der Figur, an der sie sich hochziehen kann.
    fn ledge(&self, w: &World, up: Vec2) -> Option<Vec3> {
        for k in 1..=16 {
            let q = flat(self.pos) + up * (k as f32 * 0.1);
            let h = w.height(q.x, q.y);
            if h - self.pos.y > REACH {
                return None;
            }
            let ahead = q + up * 0.35;
            let rise = (w.height(ahead.x, ahead.y) - h) / 0.35;
            if rise < 0.75 {
                return (h - self.pos.y > 0.45).then(|| vec3(ahead.x, w.height(ahead.x, ahead.y), ahead.y));
            }
        }
        None
    }

    /// Erst hoch, dann nach vorn über die Kante.
    /// Am Seil: Die Rutsche wird schneller, die Sicherung zieht zurück auf die Plattform.
    fn glide(&mut self, dt: f32) {
        self.anim += dt;
        let Some(mut l) = self.line else { return self.set(State::Air) };
        let d = l.to - l.from;
        let long = d.length().max(0.01);
        if l.zip {
            l.speed = (l.speed + 5.0 * dt).min(12.0);
            l.at += l.speed * dt;
            let k = (l.at / long).min(1.0);
            self.pos = l.from + d * k - Vec3::Y * 1.1 * k * (1.0 - k);
            self.vel = d / long * l.speed;
            self.face = flat(d).normalize_or(self.face);
        } else {
            l.at += dt / 1.1;
            let k = smooth(0.15, 1.0, l.at);
            self.pos = l.from + d * k + Vec3::Y * 1.3 * k * (1.0 - k);
            self.vel = Vec3::ZERO;
        }
        self.line = Some(l);
        if l.at >= if l.zip { long } else { 1.0 } {
            self.line = None;
            if l.zip {
                self.set(State::Air);
                let f = flat(d).normalize();
                self.vel = vec3(f.x, 0.0, f.y) * 3.0;
            } else {
                self.pos = l.to;
                self.set(State::Ground);
            }
        }
    }

    fn pull_up(&mut self, dt: f32) {
        self.anim += dt;
        let t = self.anim / MANTLE;
        let (a, b) = self.mantle;
        let rise = 0.62 * smooth(0.05, 0.45, t) + 0.38 * smooth(0.45, 0.80, t);
        let go = smooth(0.40, 0.90, t);
        self.pos = vec3(a.x + (b.x - a.x) * go, a.y + (b.y - a.y) * rise, a.z + (b.z - a.z) * go);
        if t >= 1.0 {
            self.pos = b;
            self.vel = Vec3::ZERO;
            self.set(State::Ground);
        }
    }

    fn climb(&mut self, w: &World, i: &Input, dt: f32) {
        if let Some((base, top, dir)) = self.ladder {
            self.face = dir;
            self.hanging = false;
            if self.buffer > 0.0 {
                self.vel = vec3(-dir.x * 3.0, 0.0, -dir.y * 3.0);
                self.jump(3.5);
                return;
            }
            // Auch schräg gehalten geht es mit vollem Tempo hinauf
            let go = (i.dir.dot(dir) * 1.5).clamp(-1.0, 1.0);
            if go.abs() > 0.15 {
                let rise = go * if i.run { LADDER.1 } else { LADDER.0 } * dt;
                self.pos.y += rise;
                self.anim += rise / RUNGS * CLIMB_CYCLE;
            }
            if self.pos.y > top - 1.55 && go > 0.15 {
                self.set(State::Mantle);
                self.mantle = (self.pos, vec3(base.x + dir.x * 0.75, top, base.z + dir.y * 0.75));
            } else if self.pos.y < base.y {
                self.pos.y = base.y;
                self.set(State::Ground);
            }
            return;
        }
        let q = flat(self.pos) + self.face * 0.2;
        let g = w.slope(q.x, q.y, 0.3);
        let here = w.slope(self.pos.x, self.pos.z, 0.3);
        let steep = g.length().max(here.length());
        if steep < STEEP * 0.85 {
            self.set(State::Ground);
            return;
        }
        let up = if g.length() > here.length() { g } else { here }.normalize();
        self.face = self.face.lerp(up, (10.0 * dt).min(1.0)).normalize_or(up);
        let ledge = self.ledge(w, up);
        self.hanging = ledge.is_some();
        if self.buffer > 0.0 {
            if i.dir.dot(up) > 0.3 {
                self.vel = Vec3::ZERO;
                self.jump(5.2); // Satz nach oben, greift danach wieder zu
            } else {
                let d = (i.dir - up).normalize_or(-up);
                self.vel = vec3(d.x * 5.0, 0.0, d.y * 5.0);
                self.face = d;
                self.jump(5.5);
            }
            return;
        }
        let want = i.dir.length();
        if want < 0.15 {
            return;
        }
        if let Some(to) = ledge.filter(|_| i.dir.dot(up) > 0.3) {
            self.set(State::Mantle);
            self.mantle = (self.pos, to);
            return;
        }
        // In der Schlucht von der Wand weg gedrückt: zur Gegenseite springen
        let (_, rim, _) = w.sample(self.pos.x, self.pos.z);
        if i.dir.dot(up) < -0.35 && rim - self.pos.y > GORGE_LIMIT - 0.8 {
            let d = i.dir.normalize();
            self.vel = vec3(d.x * 5.0, 0.0, d.y * 5.0);
            self.face = d;
            self.jump(5.0);
            return;
        }
        // Gleiche Geschwindigkeit entlang der Oberfläche, egal wie steil.
        let d = i.dir / want;
        // Kraftvolle Züge statt gleichmäßigem Gleiten: greifen, ziehen, nachsetzen
        let pace = want * if i.run { 1.4 } else { 1.0 };
        let half = (self.anim / CLIMB_CYCLE * 2.0).rem_euclid(1.0);
        let surge = 1.0 - ((half - 0.12) * std::f32::consts::TAU).cos();
        let speed = CLIMB * pace * surge.max(0.05);
        let p = flat(self.pos) + d * 0.05;
        let s = (w.height(p.x, p.y) - self.pos.y) / 0.05;
        let step = speed * dt / (1.0 + s * s).sqrt();
        self.pos.x += d.x * step;
        self.pos.z += d.y * step;
        self.pos.y = w.height(self.pos.x, self.pos.z);
        self.anim += pace * dt * if d.dot(up) < -0.3 { -1.0 } else { 1.0 };
    }

    fn swim(&mut self, w: &World, i: &Input, dt: f32) {
        self.roll -= self.roll * (5.0 * dt).min(1.0);
        // Brustzüge schieben in Schüben: nach dem Beinschlag am schnellsten, beim Anziehen am langsamsten
        let push = 1.0 + 0.20 * ((self.anim / STROKE - 0.80) * std::f32::consts::TAU).cos();
        let speed = SWIM * if i.run { 1.5 } else { push };
        // Das Wasser trägt: Loslassen lässt die Figur noch ein Stück gleiten
        self.accelerate(i.dir * speed, if i.dir.length() > 0.1 { 7.0 } else { 3.5 }, dt);
        self.anim += dt * (0.5 + 0.5 * (self.speed() / SWIM).min(1.4));
        let top = w.water(self.pos.x, self.pos.z) - FLOAT;
        self.deep = (self.deep || i.dive) && !(self.pos.y > top - 0.25 && !i.dive);
        // In der Tiefe geht es zügiger hinab und hinauf
        let fast = 1.0 + 0.7 * smooth(4.0, 9.0, top - self.pos.y);
        let target = if i.dive { -2.2 * fast } else if self.deep && i.jump_held { 3.0 * fast } else if self.deep { 0.0 } else { ((w.water(self.pos.x, self.pos.z) - FLOAT - self.pos.y) * 5.0).clamp(-2.5, 2.5) };
        self.vel.y += (target - self.vel.y) * (8.0 * dt).min(1.0);
        let was = self.pos;
        self.pos += self.vel * dt;
        let mut h = w.height(self.pos.x, self.pos.z);
        if was.y < -5.0 && h > self.pos.y + 0.02 && h - w.height(was.x, was.z) > 1.4 * flat(self.pos - was).length() {
            // Felswand unter Wasser: nicht hinaufrutschen, sondern davor bleiben
            (self.pos.x, self.pos.z) = (was.x, was.z);
            h = w.height(was.x, was.z);
        }
        self.pos.y = self.pos.y.max(h);
        if self.buffer > 0.0 && self.pos.y > w.water(self.pos.x, self.pos.z) - FLOAT - 0.3 {
            self.splash = true;
            self.jump(6.8);
        } else if h > w.water(self.pos.x, self.pos.z) - FLOAT + 0.1 {
            self.pos.y = h;
            self.set(State::Ground);
        }
    }

    fn collide_crates(&mut self, w: &World, t: &mut Things, i: &Input, dt: f32) {
        if matches!(self.state, State::Climb | State::Mantle) {
            return;
        }
        for k in 0..t.crates.len() {
            let c = t.crates[k].pos;
            if self.pos.y > c.y + things::SIZE - 0.35 || self.pos.y + HEIGHT < c.y {
                continue;
            }
            let rel = flat(self.pos - c);
            let near = rel.clamp(Vec2::splat(-things::HALF), Vec2::splat(things::HALF));
            let d = rel - near;
            if d.length() >= RADIUS + 0.02 {
                continue;
            }
            // Seite der Kiste, an der die Figur steht
            let side = if rel.x.abs() > rel.y.abs() { vec2(rel.x.signum(), 0.0) } else { vec2(0.0, rel.y.signum()) };
            let toward = -side;
            if i.dir.dot(toward) > 0.55 && !matches!(self.state, State::Air | State::Fly | State::Chute) {
                let step = PUSH * if i.run { 1.5 } else { 1.0 } * i.dir.length() * dt;
                if t.push(k, toward * step, w) {
                    self.pushed += step;
                }
                self.push_t = 0.15;
                self.face = toward;
            }
            // Aus der Kiste herausschieben
            let c = t.crates[k].pos;
            let rel = flat(self.pos - c);
            let near = rel.clamp(Vec2::splat(-things::HALF), Vec2::splat(things::HALF));
            let d = rel - near;
            let l = d.length();
            let out = if l < 1e-4 {
                near * (Vec2::ONE - side.abs()) + side * (things::HALF + RADIUS)
            } else if l < RADIUS {
                near + d / l * RADIUS
            } else {
                rel
            };
            self.pos.x = c.x + out.x;
            self.pos.z = c.z + out.y;
        }
    }

    /// Tritt berührte Bälle in Bewegungsrichtung weg, ohne langsamer zu werden.
    pub fn kick(&mut self, w: &World, t: &mut Things, sports: &Sports) {
        let v = flat(self.vel);
        if v.length() < 1.2 || matches!(self.state, State::Climb | State::Mantle | State::Drive | State::Lift | State::Cow | State::Tour) {
            return;
        }
        let d = v.normalize();
        for b in t.balls.iter_mut().filter(|b| b.kind != Kind::Golf && !b.held) {
            let rel = b.pos - self.pos;
            let p = flat(rel);
            let touch = p.length() < RADIUS + b.r + 0.15 && p.dot(d) > -0.1 && rel.y > -0.4 && rel.y < HEIGHT;
            if touch && b.cooldown <= 0.0 {
                // Leicht seitlich, je nachdem wo der Ball getroffen wird
                let aim = (d + p.normalize_or_zero() * 0.45).normalize();
                let s = v.length() * 1.15 + 3.5;
                b.vel = vec3(aim.x * s, 3.2 + v.length() * 0.35, aim.y * s);
                b.cooldown = 0.35;
                b.from = flat(b.pos);
                if b.kind == Kind::Soccer {
                    sports.assist_kick(w, b);
                }
                self.kicks += 1;
                self.kick_t = 0.34;
            }
        }
    }

    /// Bälle sind fest: Freie rollen vor den Füßen her, eingeklemmte halten die Figur auf.
    pub fn bump(&mut self, t: &mut Things, dt: f32) {
        if matches!(self.state, State::Climb | State::Mantle | State::Drive | State::Lift | State::Cow | State::Tour | State::Zip) {
            return;
        }
        for b in t.balls.iter_mut().filter(|b| b.kind != Kind::Golf && !b.held) {
            let d = flat(b.pos - self.pos);
            let deep = RADIUS + b.r - d.length();
            if deep <= 0.0 || b.pos.y + b.r < self.pos.y + 0.05 || b.pos.y - b.r > self.pos.y + HEIGHT {
                continue;
            }
            let n = d.normalize_or(self.face);
            // Eigener Weg zum Ball geht zurück, den Rest weicht der Ball aus
            let walk = flat(self.vel).dot(n).max(0.0);
            let own = deep.min(walk * dt + 0.002);
            self.pos.x -= n.x * own;
            self.pos.z -= n.y * own;
            let rest = (deep - own).min(0.06);
            b.pos.x += n.x * rest;
            b.pos.z += n.y * rest;
            // Der Ball läuft mindestens so schnell davon, wie man schiebt
            let push = walk * 1.1 + 0.3 - flat(b.vel).dot(n);
            if push > 0.0 {
                b.vel.x += n.x * push;
                b.vel.z += n.y * push;
            }
        }
    }
}

/// Günstigste Wand aus der Schlucht heraus, bevorzugt in Eingaberichtung.
fn nearest_wall(w: &World, p: Vec3, wish: Vec2) -> Vec2 {
    let mut best = (f32::MAX, vec2(1.0, 0.0));
    for k in 0..24 {
        let d = Vec2::from_angle(k as f32 / 24.0 * std::f32::consts::TAU);
        for s in 1..24 {
            let l = s as f32 * 0.25;
            let q = flat(p) + d * l;
            if w.height(q.x, q.y) > p.y - 0.5 {
                let cost = l - 4.0 * d.dot(wish);
                if cost < best.0 {
                    best = (cost, d);
                }
                break;
            }
        }
    }
    best.1
}
