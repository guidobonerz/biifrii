//! Endlose 3D-Landschaft als Höhenfeld (y zeigt nach oben, 1 Einheit = 1 Meter).
//! Alles folgt deterministisch aus Startwert und Koordinate, daher in jede Richtung endlos.

use macroquad::math::{Vec2, Vec3, vec2, vec3};
use crate::mountain;
use crate::things::Kind;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

pub const CHUNK: i32 = 32;
const N: usize = CHUNK as usize + 1;
/// Wasserspiegel aller Seen.
pub const WATER: f32 = 0.0;
/// Ab dieser Steigung wird geklettert statt gelaufen.
pub const STEEP: f32 = 1.25;

/// Jukebox am Start
pub const JUKEBOX: Vec2 = vec2(5.4, -1.8);

pub fn hash(x: i32, z: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

pub fn unit(h: u32) -> f32 {
    (h & 0xFF_FFFF) as f32 / 0x100_0000 as f32
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gradientenrauschen, ungefähr im Bereich -1..1.
pub fn noise(x: f64, z: f64, s: u32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = ((x - ix) as f32, (z - iz) as f32);
    let (ix, iz) = (ix as i32, iz as i32);
    let g = |dx: i32, dz: i32| {
        let a = unit(hash(ix.wrapping_add(dx), iz.wrapping_add(dz), s)) * std::f32::consts::TAU;
        a.cos() * (fx - dx as f32) + a.sin() * (fz - dz as f32)
    };
    let f = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (f(fx), f(fz));
    let a = g(0, 0) + (g(1, 0) - g(0, 0)) * u;
    let b = g(0, 1) + (g(1, 1) - g(0, 1)) * u;
    (a + (b - a) * v) * 1.5
}

/// Höhe des Geländes und Höhe, die es ohne Schlucht hätte.
#[derive(Clone, Copy)]
pub struct Point {
    pub h: f32,
    pub rim: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PropKind {
    Tree,
    /// Obstbaum mit reifen Früchten; abgeerntet ist er ein `Tree`.
    Fruit,
    Autumn,
    Pine,
    Bush,
    Flower,
    Grass,
    Rock,
    Reed,
    Stump,
    /// Seerosen, `pos` liegt auf dem Wasser; die übrigen wurzeln am Grund.
    Lily,
    Weed,
    Kelp,
    /// Am Seegrund: Haufen kleiner Steine, einzelne Felsen
    Pebbles,
    Boulder,
    /// Nur im und am Salzwasser
    Coral,
    Anemone,
    Shells,
    /// Nur im Urwald
    Oak,
    Sequoia,
    Fern,
    /// Bemooster Stein
    Moss,
    /// Gepflückt, wird nicht gezeichnet.
    Gone,
}

/// So weit bleibt es vor den Buden frei von Bäumen.
pub const VIEW: f32 = 18.0;

#[derive(Clone, Copy)]
pub struct Prop {
    pub pos: Vec3,
    pub kind: PropKind,
    pub seed: u32,
}

impl Prop {
    /// Wächst im Wasser.
    pub fn wet(&self) -> bool {
        matches!(self.kind, PropKind::Lily | PropKind::Weed | PropKind::Kelp | PropKind::Pebbles | PropKind::Boulder | PropKind::Coral | PropKind::Anemone | PropKind::Shells)
    }

    /// Halbmesser und Oberkante dessen, was im Weg steht: Stämme, unter Wasser auch Felsen.
    fn bulk(&self) -> (f32, f32) {
        if let Some(q) = crate::grove::bulk(self) {
            return q;
        }
        if self.kind == PropKind::Boulder { let k = crate::models::scale(self); (0.62 * k, 0.55 * k) } else { (self.solid(), 3.0) }
    }

    /// Radius des Hindernisses (Baumstämme), 0 = durchlässig.
    pub fn solid(&self) -> f32 {
        match self.kind {
            PropKind::Tree | PropKind::Fruit | PropKind::Autumn => 0.28,
            PropKind::Pine => 0.22,
            PropKind::Oak | PropKind::Sequoia => crate::grove::bulk(self).map_or(0.0, |q| q.0),
            _ => 0.0,
        }
    }
}

pub struct Chunk {
    pts: Vec<Point>,
    pub props: Vec<Prop>,
    /// Zählt Änderungen an den Gewächsen, damit die Darstellung nachzieht.
    pub rev: u32,
}

/// Sportplatz: ebene Fläche mit Tor, Golfloch oder Basketballkorb.
#[derive(Clone, Copy)]
pub struct Site {
    pub kind: Kind,
    pub center: Vec2,
    /// Richtung vom Spielfeld zum Ziel.
    pub dir: Vec2,
    pub h: f32,
    /// Welche Minigolfbahn, nur bei `Kind::Golf`
    pub course: u8,
}

pub const SITE_R: f32 = 11.0;
pub type PropId = (i32, i32, usize);
/// So viele Hiebe braucht ein Baum.
pub const CHOPS: u32 = 4;

impl Site {
    /// Mitte von Torlinie, Loch oder Ring.
    pub fn target(&self) -> Vec2 {
        match self.kind {
            Kind::Soccer => self.center + self.dir * 6.0,
            Kind::Golf => { let l = self.plan().hole; self.frame().place(l.x, l.y) }
            Kind::Basket => self.center + self.dir * 4.0,
        }
    }
    /// Hier liegt der Ball bereit.
    pub fn spot(&self) -> Vec2 {
        match self.kind {
            Kind::Soccer => self.center - self.dir * 3.0,
            Kind::Golf => { let l = self.plan().spot; self.frame().place(l.x, l.y) }
            Kind::Basket => self.center - self.dir,
        }
    }
    pub fn pole(&self) -> Vec2 {
        self.target() + self.dir * 0.95
    }
    /// Feste Pfosten: Lage und Radius.
    fn solids(&self) -> Vec<(Vec2, f32)> {
        let u = vec2(-self.dir.y, self.dir.x) * crate::sports::GOAL_HALF;
        match self.kind {
            Kind::Soccer => vec![(self.target() + u, 0.08), (self.target() - u, 0.08)],
            Kind::Golf => self.posts(),
            Kind::Basket => vec![(self.pole(), 0.12)],
        }
    }
}

/// Ruine oder Autowrack.
#[derive(Clone, Copy)]
pub struct Relic {
    pub center: Vec2,
    pub h: f32,
    pub yaw: f32,
    pub ruin: bool,
    pub seed: u32,
}

/// Ebene Fläche um eine Ruine.
const RUIN_R: f32 = 6.2;

impl Relic {
    /// Hier wächst nichts Großes und liegt nichts herum.
    fn room(&self) -> f32 {
        if self.ruin { 6.4 } else { 2.9 }
    }
}

/// Besonderer Ort, den es genau einmal gibt.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub pos: Vec3,
    /// Garage: in den Fels. Boot: Bug. Sprungturm: aufs Wasser hinaus.
    pub dir: Vec2,
    /// Garage: Oberkante der Felswand
    pub top: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub garage: Spot,
    /// Versteckte Höhle, ebenfalls in einer Felswand
    pub cave: Spot,
    /// Wasserfall mit der Kammer dahinter, Eingang der Zwergenmine
    pub falls: Spot,
    pub mine: Spot,
    pub boat: Spot,
    pub tower: Spot,
    /// Fuß der Skipiste, Richtung bergauf; nicht jede Welt hat einen Schneeberg
    pub hill: Option<Spot>,
    /// Mitte der Gänseblümchenwiese
    pub meadow: Spot,
    /// Baumhaus, von dort nach beiden Seiten Wipfelpfad und Hochseilgarten
    pub forest: Spot,
}

impl Spot {
    /// Lage eines Punkts: seitlich, in Blickrichtung.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - vec2(self.pos.x, self.pos.z);
        vec2(d.dot(vec2(self.dir.y, -self.dir.x)), d.dot(self.dir))
    }
}

pub struct World {
    pub seed: u32,
    /// Fehlt nur, während die Orte gesucht werden.
    places: Option<Places>,
    relics: RefCell<HashMap<(i32, i32), Option<Relic>>>,
    start_relics: Vec<Relic>,
    searched: HashSet<PropId>,
    sites: RefCell<HashMap<(i32, i32), Option<Site>>>,
    start_sites: Vec<Site>,
    /// Feste Reihenfolge, damit jeder Lauf gleich ausgeht
    pub chunks: BTreeMap<(i32, i32), Chunk>,
    /// Axthiebe je Baum (Chunk, Nummer); ab `CHOPS` steht nur noch ein Stumpf.
    chops: HashMap<PropId, u32>,
    picked: HashSet<PropId>,
    /// Abgeerntete Obstbäume
    harvested: HashSet<PropId>,
    /// Chunks, deren Bälle und Kisten schon ausgelegt wurden.
    spawned: HashSet<(i32, i32)>,
    pub spawns: Vec<Spawn>,
    pub river: Option<crate::river::River>,
    /// Wasserlauf mit Tunnel vom See des Boots in einen anderen
    pub canal: Option<crate::canal::Canal>,
    /// Surfbecken und Bullenarena
    pub surf: Option<Spot>,
    pub rodeo: Option<Spot>,
    /// Wurfbude
    pub booth: Option<Spot>,
    /// Schießbude
    pub range: Option<Spot>,
    /// Seen mit Stöpsel am Grund
    pub plugs: Vec<crate::plug::Plug>,
    /// Tiefes Becken mitten in einem See
    pub deep: Option<crate::abyss::Basin>,
    /// Urwald mit Bach, See und Hütte
    pub grove: Option<crate::grove::Grove>,
    /// Hier wächst nichts: Mitte und Halbmesser
    pub bald: Vec<(Vec2, f32)>,
    /// Welcher See salzig ist und welcher süß
    pub waters: RefCell<crate::sea::Waters>,
    /// Dorf am Grund eines Süßwassersees
    pub village: Option<crate::village::Village>,
}

pub enum Spawn {
    Ball(Vec3, Kind),
    Crate(Vec3),
    /// Zielscheibe an der zuletzt genannten Mauer: Richtung von der Mauer weg.
    Target(Vec2),
    Duck(Vec3),
    Cow(Vec3),
    /// Henne mit Nest: Ort, Zufall, mit Küken
    Hen(Vec3, u32, bool),
    /// Schlammloch
    Mud(Vec3),
    Fungus(Vec3, crate::fungus::Magic),
    /// Mauerstück: Fuß, Drehung, halbe Länge, Höhe, brüchig, Zufall
    Wall(Vec3, f32, f32, f32, bool, u32),
    /// Autowrack: Ort, Drehung, Bodennormale, Zufall
    Wreck(Vec3, f32, Vec3, u32),
    Gun(Vec3),
    Bridge(Vec3, Vec3),
}

/// Seerosen sinken mit dem Wasser, trockene Wasserpflanzen verschwinden. Hat sich etwas geändert?
fn parch(plugs: &[crate::plug::Plug], c: &mut Chunk, ox: i32, oz: i32) -> bool {
    if plugs.iter().all(|q| q.sunk == 0.0) {
        return false;
    }
    let mut moved = false;
    for i in 0..c.props.len() {
        let q = c.props[i];
        if !q.wet() {
            continue;
        }
        let level = crate::plug::level(plugs, q.pos.x, q.pos.z);
        if q.kind == PropKind::Lily {
            let y = level.max(c.sample(q.pos.x - ox as f32, q.pos.z - oz as f32).0 + 0.02);
            moved |= y != q.pos.y && level < WATER;
            c.props[i].pos.y = y;
        } else if matches!(q.kind, PropKind::Weed | PropKind::Kelp) && level < WATER && level - q.pos.y < 0.4 {
            c.props[i].kind = PropKind::Gone;
            moved = true;
        }
    }
    moved
}

pub fn chunk_of(x: f32, z: f32) -> (i32, i32) {
    ((x / CHUNK as f32).floor() as i32, (z / CHUNK as f32).floor() as i32)
}

impl World {
    pub fn new(seed: u32) -> Self {
        let mut w = World {
            seed,
            places: None,
            relics: RefCell::default(),
            start_relics: Vec::new(),
            searched: HashSet::new(),
            sites: RefCell::default(),
            start_sites: Vec::new(),
            chunks: BTreeMap::new(),
            chops: HashMap::new(),
            picked: HashSet::new(),
            harvested: HashSet::new(),
            spawned: HashSet::new(),
            spawns: Vec::new(),
            river: None,
            canal: None,
            surf: None,
            rodeo: None,
            booth: None,
            range: None,
            plugs: Vec::new(),
            deep: None,
            grove: None,
            bald: Vec::new(),
            waters: RefCell::default(),
            village: None,
        };
        // Von jeder Sportart liegt ein Platz offen vor dem Startpunkt, alle auf einer Höhe.
        let h = w.natural(0, 0).rim.max(2.5);
        for (kind, x, z, a) in [(Kind::Soccer, -13.0, -13.0, -1.85), (Kind::Basket, 13.0, -13.0, -1.29), (Kind::Golf, 0.0, -31.0, -1.57)] {
            w.start_sites.push(Site { kind, center: vec2(x, z), dir: Vec2::from_angle(a), h, course: crate::minigolf::MILL });
        }
        // Ein Autowrack und eine Ruine in Sichtweite
        w.start_relics.push(Relic { center: vec2(6.4, -20.0), h, yaw: 0.7, ruin: false, seed: 3 });
        let r = w.natural(21, -34).h.max(2.5);
        w.start_relics.push(Relic { center: vec2(21.0, -34.0), h: r, yaw: -0.55, ruin: true, seed: seed ^ 5 });
        w.places = Some(w.find_places());
        // Das Motorboot fährt auf dem Meer, der Sprungturm steht am Badesee
        let q = *w.places();
        w.pin(vec2(q.boat.pos.x, q.boat.pos.z), true);
        w.pin(q.tower.place(0.0, 11.0), false);
        w.lay_courses();
        w.river = w.find_river();
        if let Some((a, b)) = w.river.as_ref().and_then(|r| r.bridge(&|q| w.height(q.x, q.y))) {
            w.spawns.push(Spawn::Bridge(a, b));
        }
        if let Some(p) = w.river.as_ref().map(|r| r.line[0]) {
            w.pin(p, false);
        }
        w.canal = w.find_canal();
        if let Some(p) = w.canal.as_ref().and_then(|c| c.line.last().copied()) {
            w.pin(p, true);
        }
        w.surf = w.find_yard(1, 48.0, crate::surf::EVEN, crate::surf::BLEND);
        w.rodeo = w.find_yard(2, 42.0, crate::rodeo::EVEN, crate::rodeo::BLEND);
        w.booth = w.find_yard(3, 30.0, crate::booth::EVEN, crate::booth::BLEND);
        w.range = w.find_yard(4, 40.0, crate::range::EVEN, crate::range::BLEND);
        w.grove = w.find_grove();
        // Was dort schon geplant war, weicht
        w.sites.borrow_mut().clear();
        w.relics.borrow_mut().clear();
        w.deep = crate::abyss::find(&w);
        if let Some(d) = w.deep {
            w.pin(d.mid, true);
        }
        w.village = crate::village::find(&w);
        if let Some(v) = &w.village {
            w.pin(v.mid, false);
        }
        w.sites.borrow_mut().clear();
        w.relics.borrow_mut().clear();
        w.plugs = crate::plug::find(&w);
        w.plugs.iter().for_each(|q| { w.pin(vec2(q.pos.x, q.pos.z), false); });
        // Ein Golfball gleich am Start, zum weiten Abschlagen
        let y = w.height(2.5, -1.5);
        w.spawns.push(Spawn::Ball(vec3(2.5, y, -1.5), Kind::Golf));
        // und die erste Quietscheente
        let y = w.height(-3.5, -3.0);
        w.spawns.push(Spawn::Duck(vec3(-3.5, y, -3.0)));
        w
    }

    /// Abstand zum nächsten eingeebneten Platz am Start.
    pub fn beside_sites(&self, p: Vec2) -> f32 {
        self.start_sites.iter().map(|s| s.center.distance(p) - SITE_R - 7.0).fold(f32::MAX, f32::min)
    }

    /// Die Minigolfbahnen dieser Welt.
    pub fn golf(&self) -> impl Iterator<Item = &Site> {
        self.start_sites.iter().filter(|s| s.kind == Kind::Golf)
    }

    /// Verteilt die übrigen Minigolfbahnen, jede in eine andere Himmelsrichtung.
    fn lay_courses(&mut self) {
        use std::f32::consts::TAU;
        let turn = unit(hash(3, 9, self.seed)) * TAU;
        let more = crate::minigolf::COURSES as i32 - 1;
        for c in 1..=more {
            let site = (0..).find_map(|i| {
                let r = 62.0 + 5.0 * i as f32;
                // Erst in der eigenen Richtung suchen, notfalls ringsum
                let n = (3 + i / 2).min(16);
                (-n..=n).find_map(|k| {
                    let p = (Vec2::from_angle(turn + c as f32 / more as f32 * TAU + k as f32 * 0.1) * r).round();
                    let at = |q: Vec2| self.natural(q.x.round() as i32, q.y.round() as i32);
                    let h = at(p).h;
                    let level = (0..24).all(|k| { let q = at(p + Vec2::from_angle(k as f32 * 0.7854) * (4.0 + 4.0 * (k / 8) as f32)); q.h > 1.6 && q.rim - q.h < 0.1 && (q.h - h).abs() < 3.0 });
                    let far = self.start_sites.iter().all(|s| s.center.distance(p) > 58.0) && self.start_relics.iter().all(|s| s.center.distance(p) > 30.0);
                    (h > 2.2 && level && far && self.apart(p, 34.0)).then(|| Site { kind: Kind::Golf, center: p, dir: Vec2::from_angle(unit(hash(c, 4, self.seed)) * TAU), h, course: c as u8 })
                })
            });
            // Hinter den drei Plätzen am Start: Nur zu denen bleibt der Weg vom Start frei
            self.start_sites.extend(site);
        }
        // Vorher bestimmte Plätze könnten jetzt zu dicht liegen
        self.sites.borrow_mut().clear();
        self.relics.borrow_mut().clear();
    }

    pub fn places(&self) -> &Places {
        self.places.as_ref().expect("Orte stehen nach World::new fest")
    }

    /// Ein Fluss, der allen Orten und Plätzen am Start aus dem Weg geht.
    fn find_river(&self) -> Option<crate::river::River> {
        let q = self.places();
        let far = |p: Vec2| {
            [q.garage, q.cave, q.falls, q.mine, q.boat, q.tower].iter().all(|s| vec2(s.pos.x, s.pos.z).distance(p) > 25.0)
                && vec2(q.meadow.pos.x, q.meadow.pos.z).distance(p) > mountain::MEADOW + 9.0
                && crate::canopy::distance(&q.forest, p) > 13.0
                && p.length() > 40.0
                && self.start_sites.iter().all(|s| s.center.distance(p) > SITE_R + 14.0)
                && self.start_relics.iter().all(|s| s.center.distance(p) > 19.0)
                && q.hill.is_none_or(|s| s.place(0.0, mountain::LONG).distance(p) > mountain::FOOT + 10.0)
        };
        crate::river::River::find(self.seed, &|p| self.natural(p.x.round() as i32, p.y.round() as i32).h, &far)
    }

    /// Ein Wasserlauf vom See des Boots in einen anderen, abseits von allem Übrigen.
    fn find_canal(&self) -> Option<crate::canal::Canal> {
        let q = self.places();
        let free = |p: Vec2| {
            [q.garage, q.cave, q.falls, q.mine, q.tower].iter().all(|s| vec2(s.pos.x, s.pos.z).distance(p) > 24.0)
                && vec2(q.boat.pos.x, q.boat.pos.z).distance(p) > 12.0
                && vec2(q.meadow.pos.x, q.meadow.pos.z).distance(p) > mountain::MEADOW + 10.0
                && crate::canopy::distance(&q.forest, p) > 14.0
                && p.length() > 30.0
                && self.river.as_ref().is_none_or(|r| r.off(p) > 17.0)
                && self.start_sites.iter().all(|s| s.center.distance(p) > SITE_R + 15.0)
                && self.start_relics.iter().all(|s| s.center.distance(p) > 20.0)
                && q.hill.is_none_or(|s| s.place(0.0, mountain::LONG).distance(p) > mountain::FOOT + 11.0)
        };
        crate::canal::Canal::find(self, vec2(q.boat.pos.x, q.boat.pos.z), &free)
    }

    /// Ein Urwald weit draußen, der keinem besonderen Ort zu nahe kommt.
    fn find_grove(&self) -> Option<crate::grove::Grove> {
        let q = self.places();
        let free = |p: Vec2| {
            let spots = [q.garage, q.cave, q.falls, q.mine, q.boat, q.tower].iter().map(|s| vec2(s.pos.x, s.pos.z).distance(p) - 14.0).fold(f32::MAX, f32::min);
            let yards = [(self.surf, crate::surf::BLEND), (self.rodeo, crate::rodeo::BLEND), (self.booth, VIEW + 4.0), (self.range, VIEW + 4.0)].iter().filter_map(|(s, r)| s.map(|s| vec2(s.pos.x, s.pos.z).distance(p) - r)).fold(f32::MAX, f32::min);
            let start = self.start_sites.iter().map(|s| s.center.distance(p) - SITE_R - 6.0).chain(self.start_relics.iter().map(|s| s.center.distance(p) - RUIN_R - 4.0)).fold(f32::MAX, f32::min);
            let hill = q.hill.map_or(f32::MAX, |s| s.place(0.0, mountain::LONG).distance(p) - mountain::FOOT);
            let water = self.river.as_ref().map_or(f32::MAX, |r| r.off(p) - 12.0).min(self.canal.as_ref().map_or(f32::MAX, |c| c.away(p) - 15.0));
            let green = (vec2(q.meadow.pos.x, q.meadow.pos.z).distance(p) - mountain::MEADOW - 2.0).min(crate::canopy::distance(&q.forest, p) - 8.0).min(crate::tarn::middle(&q.falls).distance(p) - crate::tarn::BLEND - 6.0);
            spots.min(yards).min(start).min(hill).min(water).min(green)
        };
        crate::grove::Grove::find(self.seed, &|p| { let q = self.natural(p.x.round() as i32, p.y.round() as i32); (q.h, q.rim) }, &free)
    }

    /// Gehört diese Stelle samt Rand zum Urwald?
    pub fn wooded(&self, p: Vec2) -> bool {
        self.grove.as_ref().is_some_and(|g| g.off(p) < 6.0)
    }

    /// Bauplatz, der eingeebnet wird: bis `even` ganz flach, bis `blend` auslaufend.
    fn find_yard(&self, turn: i32, from: f32, even: f32, blend: f32) -> Option<Spot> {
        use std::f32::consts::TAU;
        let at = |q: Vec2| self.natural(q.x.round() as i32, q.y.round() as i32);
        let start = unit(hash(turn, 21, self.seed)) * TAU;
        (0..50).map(|i| from + 4.0 * i as f32).find_map(|r| {
            let n = (r * TAU / 6.0) as i32;
            (0..n).find_map(|k| {
                let p = (Vec2::from_angle(start + k as f32 / n as f32 * TAU) * r).round();
                let h = at(p).h;
                if !(2.2..14.0).contains(&h) {
                    return None;
                }
                let level = (0..32).all(|k| { let q = at(p + Vec2::from_angle(k as f32 * 0.7854 + (k / 8) as f32 * 0.3) * blend * ((k / 8 + 1) as f32 / 4.0)); q.h > 0.9 && q.rim - q.h < 0.1 && (q.h - h).abs() < 4.2 });
                let lane = self.start_sites.iter().take(3).all(|s| { let t = (p.dot(s.center) / s.center.length_squared()).clamp(0.0, 1.0); p.distance(s.center * t) > even + 4.0 });
                let far = self.start_sites.iter().all(|s| s.center.distance(p) > SITE_R + 4.0 + blend) && self.start_relics.iter().all(|s| s.center.distance(p) > 8.0 + blend);
                (level && lane && far && self.apart(p, blend + 15.0)).then(|| Spot { pos: vec3(p.x, h, p.y), dir: Vec2::from_angle(unit(hash(turn, 22, self.seed)) * TAU), top: h })
            })
        })
    }

    /// Boden an dieser Stelle, über dem Tunnel dessen Decke: Höhe und Normale.
    pub fn floor(&self, p: Vec3) -> (f32, Vec3) {
        match self.canal.as_ref().and_then(|c| c.cover(vec2(p.x, p.z))).filter(|q| p.y > q.0 - 0.6) {
            Some((h, g)) => (h, vec3(-g.x, 1.0, -g.y).normalize()),
            None => (self.height(p.x, p.z), self.normal(p.x, p.z)),
        }
    }

    /// Weit genug weg von allen besonderen Orten und vom Urwald?
    fn apart(&self, p: Vec2, r: f32) -> bool {
        self.grove.as_ref().is_none_or(|g| g.off(p) > r) && self.village.as_ref().is_none_or(|v| v.off(p) > r) && self.clear_of(p, r)
    }

    /// Weit genug weg von Garage, Höhle, Boot und Sprungturm?
    fn clear_of(&self, p: Vec2, r: f32) -> bool {
        self.river.as_ref().is_none_or(|q| q.off(p) > r) && self.canal.as_ref().is_none_or(|q| q.away(p) > r) && self.surf.is_none_or(|s| vec2(s.pos.x, s.pos.z).distance(p) > r * 0.6 + crate::surf::EVEN) && self.rodeo.is_none_or(|s| vec2(s.pos.x, s.pos.z).distance(p) > r * 0.6 + crate::rodeo::EVEN) && self.booth.is_none_or(|s| vec2(s.pos.x, s.pos.z).distance(p) > r * 0.6 + crate::booth::EVEN) && self.range.is_none_or(|s| vec2(s.pos.x, s.pos.z).distance(p) > r * 0.6 + crate::range::EVEN) && self.places.is_none_or(|q| crate::tarn::middle(&q.falls).distance(p) > r * 0.6 + crate::tarn::BLEND && [q.garage, q.cave, q.falls, q.mine, q.boat, q.tower, q.meadow].iter().all(|s| vec2(s.pos.x, s.pos.z).distance(p) > r) && crate::canopy::distance(&q.forest, p) > r && q.hill.is_none_or(|s| s.place(0.0, mountain::LONG).distance(p) > mountain::FOOT + 20.0))
    }

    /// Geht in wachsenden Ringen um den Start, bis `ok` etwas liefert.
    fn ring<T>(&self, from: f32, step: f32, mut ok: impl FnMut(Vec2) -> Option<T>) -> T {
        let mut r = from;
        loop {
            let n = (r * std::f32::consts::TAU / step) as i32;
            let turn = unit(self.seed ^ r as u32) * std::f32::consts::TAU;
            for k in 0..n {
                let p = Vec2::from_angle(turn + k as f32 / n as f32 * std::f32::consts::TAU) * r;
                let near = self.start_sites.iter().any(|s| s.center.distance(p) < 26.0) || self.start_relics.iter().any(|s| s.center.distance(p) < 20.0);
                if !near && let Some(t) = ok(p) {
                    return t;
                }
            }
            r += step;
        }
    }

    fn find_places(&self) -> Places {
        let at = |q: Vec2| { let q = q.round(); self.natural(q.x as i32, q.y as i32) };
        let ground = |q: Vec2| vec3(q.x, at(q).h, q.y);
        // Ein See: zusammenhängende Wasserfläche in 4-m-Feldern
        let lake = |p: Vec2| {
            let first = (p / 4.0).round().as_ivec2();
            let mut seen = HashSet::from([first]);
            let mut todo = vec![first];
            while let Some(c) = todo.pop().filter(|_| seen.len() < 1600) {
                for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let q = c + macroquad::math::IVec2::from(d);
                    if !seen.contains(&q) && self.natural(q.x * 4, q.y * 4).h < -0.3 {
                        seen.insert(q);
                        todo.push(q);
                    }
                }
            }
            seen
        };
        // Ufer mit Richtung aufs offene Wasser
        let shore = |p: Vec2, reach: &[(f32, f32)]| {
            let h = at(p).h;
            if !(0.3..0.95).contains(&h) {
                return None;
            }
            (0..12).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_6)).find(|d| reach.iter().all(|(l, deep)| [-0.22, 0.0, 0.22].iter().all(|a| at(p + Vec2::from_angle(*a).rotate(*d) * *l).h < *deep)))
        };
        let mut known: Vec<HashSet<macroquad::math::IVec2>> = Vec::new();
        let (boat, water) = self.ring(34.0, 3.0, |p| {
            let d = shore(p, &[(6.0, -0.9), (11.0, -1.8), (17.0, -1.5)])?;
            let cell = ((p + d * 11.0) / 4.0).round().as_ivec2();
            if known.iter().any(|k| k.contains(&cell)) {
                return None;
            }
            let l = lake(p + d * 11.0);
            if l.len() < 110 {
                known.push(l);
                return None;
            }
            let q = p + d * 5.8;
            // Der ganze Rumpf braucht Wasser unter dem Kiel
            let afloat = [-2.5, 0.0, 2.5].iter().all(|x| [-1.5, 0.0, 1.5].iter().all(|z| at(q + vec2(-d.y, d.x) * *x + d * *z).h < -0.6));
            if !afloat {
                return None;
            }
            Some((Spot { pos: vec3(q.x, WATER, q.y), dir: vec2(-d.y, d.x), top: 0.0 }, l))
        });
        let mut small: Vec<HashSet<macroquad::math::IVec2>> = Vec::new();
        let tower = self.ring(34.0, 3.0, |p| {
            let d = shore(p, &[(6.0, -0.5), (11.0, -1.2), (16.0, -0.8)])?;
            let cell = ((p + d * 11.0) / 4.0).round().as_ivec2();
            // Anderer See als der mit dem Boot
            if water.contains(&cell) || small.iter().any(|k| k.contains(&cell)) {
                return None;
            }
            let l = lake(p + d * 11.0);
            if l.len() < 35 || l.intersection(&water).next().is_some() {
                small.push(l);
                return None;
            }
            Some(Spot { pos: ground(p), dir: d, top: 0.0 })
        });
        let cliff = |taken: &[(Vec3, f32)], ok: &dyn Fn(Vec2, Vec2) -> bool| self.ring(58.0, 3.0, |p| {
            // Kante eines Tafelbergs in der Nähe?
            let (dist, g) = self.line(p.x as i32, p.y as i32, 62.0, 4, 0.16);
            if dist.abs() > 2.5 || g < 0.004 {
                return None;
            }
            let v = |x: f32, z: f32| self.n(x as i32, z as i32, 62.0, 4);
            let d = vec2(v(p.x + 2.0, p.y) - v(p.x - 2.0, p.y), v(p.x, p.y + 2.0) - v(p.x, p.y - 2.0)).normalize_or_zero();
            let door = p - d * (dist + 1.3);
            let side = vec2(d.y, -d.x);
            let q = |x: f32, z: f32| at(door + side * x + d * z);
            let floor = q(0.0, -4.0).h;
            let apron = [-10.0, -7.0, -4.0, -1.5].iter().all(|z| [-3.5, 0.0, 3.5].iter().all(|x| { let q = q(*x, *z); (q.h - floor).abs() < 0.9 && q.rim - q.h < 0.1 }));
            if floor < 2.2 || !apron {
                return None;
            }
            let back: Vec<Point> = [3.0, 5.5, 8.0].iter().flat_map(|z| [-4.5, 0.0, 4.5].map(|x| q(x, *z))).collect();
            let rock = back.iter().all(|q| q.rim - q.h < 0.1 && (3.3..7.0).contains(&(q.h - floor)));
            let far = taken.iter().all(|(b, r)| vec2(b.x, b.z).distance(door) > *r);
            let top = back.iter().map(|q| q.h).fold(f32::MIN, f32::max) + 0.15;
            (rock && far && ok(door, d)).then(|| Spot { pos: vec3(door.x, floor, door.y), dir: d, top })
        });
        let garage = cliff(&[(boat.pos, 26.0), (tower.pos, 26.0)], &|_, _| true);
        let cave = cliff(&[(boat.pos, 26.0), (tower.pos, 26.0), (garage.pos, 45.0)], &|_, _| true);
        // Skiberg: weit draußen, der Fuß der Piste zeigt zum Start
        let away = |p: Vec2, s: &[(Vec3, f32)]| s.iter().all(|(q, r)| vec2(q.x, q.z).distance(p) > *r);
        let old = [garage.pos, cave.pos, boat.pos, tower.pos];
        let hill = mountain::exists(self.seed).then(|| self.ring(362.0, 9.0, |c| {
            let d = c.normalize();
            let foot = c - d * mountain::LONG;
            let side = vec2(d.y, -d.x);
            let dry = [-18.0, -12.0, -6.0, 0.0, 6.0].iter().all(|z| [-8.0, 0.0, 8.0, 18.0, 28.0].iter().all(|x| { let q = at(foot + side * *x + d * *z); q.h > 2.0 && q.rim - q.h < 0.1 }));
            (dry && away(c, &old.map(|p| (p, mountain::FOOT + 12.0)))).then(|| Spot { pos: ground(foot), dir: d, top: 0.0 })
        }));
        let top = hill.map(|s| s.place(0.0, mountain::LONG));
        // Wiese: eine sanfte, trockene Stelle
        let meadow = self.ring(42.0, 3.0, |p| {
            let h = at(p).h;
            let even = (0..24).all(|k| { let q = at(p + Vec2::from_angle(k as f32 * 0.785) * (4.0 + (k / 8) as f32 * 3.5)); (q.h - h).abs() < 1.3 && q.rim - q.h < 0.05 });
            (h > 2.4 && even && away(p, &old.map(|p| (p, 27.0))) && top.is_none_or(|t| t.distance(p) > mountain::FOOT + 14.0)).then(|| Spot { pos: ground(p), dir: vec2(0.0, -1.0), top: 0.0 })
        });
        // Kletterwald: ein langer, halbwegs ebener Streifen
        let forest = self.ring(46.0, 4.0, |p| {
            (0..12).map(|k| Spot { pos: ground(p), dir: Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_6), top: 0.0 }).find(|s| {
                let far = |q: Vec2, r: f32| crate::canopy::distance(s, q) > r;
                let clear = far(Vec2::ZERO, 16.0) && self.start_sites.iter().all(|q| far(q.center, 17.0)) && self.start_relics.iter().all(|q| far(q.center, 12.0));
                clear
                    && old.iter().chain([&meadow.pos]).all(|q| far(vec2(q.x, q.z), 24.0))
                    && top.is_none_or(|t| far(t, mountain::FOOT + 14.0))
                    && crate::canopy::fits(s, &|q| { let q = at(q); (q.h, q.rim) })
            })
        });
        // Wasserfall und Mine halten auch von Berg, Wiese und Kletterwald Abstand
        let taken = [(boat.pos, 26.0), (tower.pos, 26.0), (garage.pos, 45.0), (cave.pos, 45.0), (meadow.pos, 30.0)];
        let free = |p: Vec2, _: Vec2| crate::canopy::distance(&forest, p) > 26.0 && top.is_none_or(|t| t.distance(p) > mountain::FOOT + 16.0);
        // Hinter der Kante braucht der Wasserfall Platz für seinen See
        let lake = |c: Vec2| crate::canopy::distance(&forest, c) > crate::tarn::BLEND + 2.0 && top.is_none_or(|t| t.distance(c) > mountain::FOOT + crate::tarn::BLEND) && taken.iter().all(|(q, _)| vec2(q.x, q.z).distance(c) > 27.0) && self.start_sites.iter().all(|s| s.center.distance(c) > SITE_R + 7.0 + crate::tarn::BLEND);
        let falls = cliff(&taken, &|p, d| free(p, d) && lake(p + d * 16.0));
        let mine = cliff(&taken, &|p, d| free(p, d) && vec2(falls.pos.x, falls.pos.z).distance(p) > 45.0 && crate::tarn::middle(&falls).distance(p) > 34.0);
        Places { falls, mine, garage, cave, boat, tower, hill, meadow, forest }
    }

    /// Alle Sportplätze, deren Mitte höchstens `r` entfernt ist.
    pub fn sites_near(&self, p: Vec2, r: f32) -> Vec<Site> {
        const CELL: f32 = 48.0;
        let mut out: Vec<Site> = self.start_sites.iter().filter(|s| s.center.distance(p) < r).copied().collect();
        let cell = |v: f32| (v / CELL).floor() as i32;
        for i in cell(p.x - r)..=cell(p.x + r) {
            for j in cell(p.y - r)..=cell(p.y + r) {
                let known = self.sites.borrow().get(&(i, j)).copied();
                let site = known.unwrap_or_else(|| {
                    let k = hash(i, j, self.seed ^ 21);
                    let c = vec2((i as f32 + 0.3 + 0.4 * unit(k)) * CELL, (j as f32 + 0.3 + 0.4 * unit(k >> 6)) * CELL).round();
                    let q = self.natural(c.x as i32, c.y as i32);
                    let ok = k >> 28 < 12 && q.h > 2.2 && q.rim - q.h < 0.1 && c.length() > 34.0 && self.start_sites.iter().all(|s| s.center.distance(c) > 34.0) && self.apart(c, 34.0);
                    let kind = [Kind::Soccer, Kind::Basket][(k >> 20) as usize % 2];
                    let dir = Vec2::from_angle(unit(k >> 3) * std::f32::consts::TAU);
                    let s = ok.then_some(Site { kind, center: c, dir, h: q.h, course: 0 });
                    self.sites.borrow_mut().insert((i, j), s);
                    s
                });
                out.extend(site.filter(|s| s.center.distance(p) < r));
            }
        }
        out
    }

    /// Ruinen und Wracks, deren Mitte höchstens `r` entfernt ist.
    pub fn relics_near(&self, p: Vec2, r: f32) -> Vec<Relic> {
        const CELL: f32 = 52.0;
        let mut out: Vec<Relic> = self.start_relics.iter().filter(|s| s.center.distance(p) < r).copied().collect();
        let cell = |v: f32| (v / CELL).floor() as i32;
        for i in cell(p.x - r)..=cell(p.x + r) {
            for j in cell(p.y - r)..=cell(p.y + r) {
                let known = self.relics.borrow().get(&(i, j)).copied();
                let relic = known.unwrap_or_else(|| {
                    let k = hash(i, j, self.seed ^ 31);
                    let c = vec2((i as f32 + 0.3 + 0.4 * unit(k)) * CELL, (j as f32 + 0.3 + 0.4 * unit(k >> 6)) * CELL).round();
                    let at = |x: i32, z: i32| self.natural(c.x as i32 + x, c.y as i32 + z);
                    let q = at(0, 0);
                    let ruin = k >> 9 & 1 == 0;
                    let tilt = (at(2, 0).h - at(-2, 0).h).abs().max((at(0, 2).h - at(0, -2).h).abs());
                    let ok = k >> 28 < 14 && q.h > 2.0 && q.rim - q.h < 0.1 && tilt < if ruin { 2.4 } else { 1.0 }
                        && c.length() > 46.0 && self.sites_near(c, 27.0).is_empty() && self.apart(c, 26.0);
                    let s = ok.then_some(Relic { center: c, h: q.h, yaw: unit(k >> 3) * std::f32::consts::TAU, ruin, seed: k });
                    self.relics.borrow_mut().insert((i, j), s);
                    s
                });
                out.extend(relic.filter(|s| s.center.distance(p) < r));
            }
        }
        out
    }

    pub fn n(&self, x: i32, z: i32, scale: f64, s: u32) -> f32 {
        // Versatz, damit der Ursprung nicht auf einem Gitterpunkt aller Ebenen liegt.
        noise((x as f64 + 0.37 * scale) / scale, (z as f64 + 0.61 * scale) / scale, self.seed ^ s)
    }

    /// Wert und Abstand (m) zur Linie `rauschen = level`, plus Gradientstärke.
    fn line(&self, x: i32, z: i32, scale: f64, s: u32, level: f32) -> (f32, f32) {
        let v = self.n(x, z, scale, s);
        let g = vec2(self.n(x + 1, z, scale, s) - v, self.n(x, z + 1, scale, s) - v).length();
        ((v - level) / g.max(0.002), g)
    }

    /// Nächste Schlucht bei `p`: ein Punkt auf ihrer Mittellinie und die Richtung quer dazu.
    pub fn rift(&self, p: Vec2) -> Option<(Vec2, Vec2)> {
        let (d, g) = self.line(p.x as i32, p.y as i32, 78.0, 6, 0.0);
        if d.abs() > 3.5 || g < 0.010 {
            return None;
        }
        let p = vec2(p.x.trunc(), p.y.trunc());
        let v = |x: f32, z: f32| self.n((p.x + x) as i32, (p.y + z) as i32, 78.0, 6);
        let across = vec2(v(2.0, 0.0) - v(-2.0, 0.0), v(0.0, 2.0) - v(0.0, -2.0)).normalize_or_zero();
        (across != Vec2::ZERO).then(|| (p - across * d, across))
    }

    /// Gelände mit eingeebneten Sportplätzen.
    fn raw(&self, x: i32, z: i32) -> Point {
        let mut p = self.natural(x, z);
        if let Some(hill) = self.places.as_ref().and_then(|q| q.hill) {
            let l = hill.local(vec2(x as f32, z as f32));
            if l.distance(vec2(0.0, mountain::LONG)) < mountain::FOOT {
                let (k, mut h) = mountain::shape(l, hill.pos.y);
                if !mountain::cleared(l) {
                    h += 0.7 * self.n(x, z, 11.0, 12);
                }
                p.h += (h - p.h) * k;
                p.rim += (h - p.rim) * k;
            }
        }
        for s in self.sites_near(vec2(x as f32, z as f32), SITE_R + 6.0) {
            let k = 1.0 - smooth(SITE_R, SITE_R + 6.0, s.center.distance(vec2(x as f32, z as f32)));
            p.h += (s.h - p.h) * k;
            p.rim += (s.h - p.rim) * k;
        }
        for s in self.relics_near(vec2(x as f32, z as f32), RUIN_R + 4.0).iter().filter(|s| s.ruin) {
            let k = 1.0 - smooth(RUIN_R, RUIN_R + 4.0, s.center.distance(vec2(x as f32, z as f32)));
            p.h += (s.h - p.h) * k;
            p.rim += (s.h - p.rim) * k;
        }
        if let Some(q) = &self.places {
            let at = vec2(x as f32, z as f32);
            for s in [&q.garage, &q.cave, &q.falls, &q.mine] {
                let l = s.local(at);
                let floor = s.pos.y;
                if l.x.abs() < 7.0 && (-13.0..8.0).contains(&l.y) {
                    // Vorplatz eben, dahinter eine Kammer im Fels
                    let k = if l.y < -0.4 {
                        (1.0 - smooth(4.4, 6.8, l.x.abs())) * smooth(-12.5, -8.0, l.y)
                    } else {
                        (l.x.abs() < 3.2 && l.y < 7.4) as i32 as f32
                    };
                    p.h += (floor - p.h) * k;
                    p.rim += (floor - p.rim) * k;
                }
            }
            if p.rim > p.h {
                p.h += (p.rim - p.h) * crate::tarn::fill(&q.falls, at);
            }
            if let Some(h) = crate::tarn::carve(&q.falls, at, p.h) {
                (p.h, p.rim) = (h, h);
            }
            let l = q.tower.local(at);
            // Auf der Seite der Wasserrutsche reicht das tiefe Becken weiter
            let l = vec2(if l.x < 0.0 { l.x / 1.8 } else { l.x }, l.y);
            if l.x.abs() < 8.0 && (1.0..20.0).contains(&l.y) {
                // Unter den Sprungbrettern ist der See tief
                let k = smooth(1.8, 5.5, l.y) * (1.0 - smooth(13.0, 19.0, l.y)) * (1.0 - smooth(4.5, 7.5, l.x.abs()));
                p.h += (p.h.min(-3.9) - p.h) * k;
                p.rim = if k > 0.0 { p.h } else { p.rim };
            }
        }
        if p.rim > p.h && let Some(r) = &self.river {
            p.h += (p.rim - p.h) * r.fill(vec2(x as f32, z as f32));
        }
        if let Some(h) = self.river.as_ref().and_then(|r| r.carve(vec2(x as f32, z as f32), p.h)) {
            (p.h, p.rim) = (h, h);
        }
        let at = vec2(x as f32, z as f32);
        if let Some(c) = &self.canal {
            p.h += (p.rim - p.h) * c.fill(at);
            let up = c.mound(at, p.h);
            (p.h, p.rim) = (p.h + up, p.rim + up);
            if let Some(h) = c.carve(at, p.h) {
                (p.h, p.rim) = (h, h);
            }
        }
        if p.rim > p.h && let Some(s) = &self.surf {
            // Auch das Surfbecken darf keine Schlucht anschneiden
            p.h += (p.rim - p.h) * (1.0 - smooth(crate::surf::BLEND + 0.5, crate::surf::BLEND + 5.5, vec2(s.pos.x, s.pos.z).distance(at)));
        }
        if let Some(h) = self.surf.as_ref().and_then(|s| crate::surf::carve(s, at, p.h)) {
            (p.h, p.rim) = (h, h);
        }
        if let Some(h) = self.deep.as_ref().and_then(|d| d.carve(at, p.h)) {
            (p.h, p.rim) = (h, h);
        }
        if let Some(h) = self.village.as_ref().and_then(|v| v.carve(at, p.h)) {
            (p.h, p.rim) = (h, h);
        }
        for (s, even, blend) in [(self.rodeo, crate::rodeo::EVEN, crate::rodeo::BLEND), (self.booth, crate::booth::EVEN, crate::booth::BLEND), (self.range, crate::range::EVEN, crate::range::BLEND)] {
            let Some(s) = s.filter(|s| vec2(s.pos.x, s.pos.z).distance(at) < blend) else { continue };
            let k = 1.0 - smooth(even, blend, vec2(s.pos.x, s.pos.z).distance(at));
            p.h += (s.pos.y - p.h) * k;
            p.rim += (s.pos.y - p.rim) * k;
        }
        if let Some(q) = self.grove.as_ref().and_then(|g| g.carve(at, p.h, p.rim)) {
            (p.h, p.rim) = q;
        }
        p
    }

    /// Geländeformel am Gitterpunkt.
    pub fn natural(&self, x: i32, z: i32) -> Point {
        let far = ((x as f32).powi(2) + (z as f32).powi(2)).sqrt();
        let start = smooth(10.0, 34.0, far); // flacher Startplatz
        let mut b = 3.5 + 15.0 * (self.n(x, z, 105.0, 1) * 0.75 + self.n(x, z, 48.0, 2) * 0.3);
        b = 3.0 + (b - 3.0) * start;
        b += 1.9 * self.n(x, z, 19.0, 3) * smooth(0.5, 3.5, b) * (0.25 + 0.75 * start);

        // Tafelberge mit Kletterwänden, zwei Stufen
        let land = smooth(1.6, 3.2, b) * smooth(44.0, 62.0, far);
        for (level, up) in [(0.16, 5.0), (0.42, 4.5)] {
            let (d, _) = self.line(x, z, 62.0, 4, level);
            b += up * smooth(-0.8, 0.8, d) * land;
        }

        // Seen: begrenzte Tiefe, darin Inseln
        if b < 1.8 {
            b = b.max(-4.5);
            const CELL: i32 = 34;
            let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
            for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))) {
                let k = hash(i, j, self.seed ^ 5);
                let ix = i as f32 * CELL as f32 + 8.0 + unit(k) * 18.0;
                let iz = j as f32 * CELL as f32 + 8.0 + unit(k >> 7) * 18.0;
                let r = 5.0 + unit(k >> 3) * 3.0;
                let d = vec2(x as f32 - ix, z as f32 - iz).length() / r;
                b = b.max(1.7 - 1.7 * d * d);
            }
        }

        // Schluchten: schmale, überspringbare Risse
        let (d, g) = self.line(x, z, 78.0, 6, 0.0);
        let part = smooth(-0.02, 0.02, self.n(x, z, 52.0, 7) + 0.1);
        let mask = part * smooth(0.006, 0.010, g) * smooth(1.8, 2.8, b) * smooth(42.0, 50.0, far);
        let depth = 17.0 * (1.0 - smooth(1.0, 1.9, d.abs())) * mask;
        Point { h: b - depth, rim: b }
    }

    fn make(&self, cx: i32, cz: i32) -> Chunk {
        let (ox, oz) = (cx * CHUNK, cz * CHUNK);
        let mut pts = Vec::with_capacity(N * N);
        for z in 0..N as i32 {
            for x in 0..N as i32 {
                pts.push(self.raw(ox + x, oz + z));
            }
        }
        let mut c = Chunk { pts, props: Vec::new(), rev: 0 };
        let middle = vec2(ox as f32 + 16.0, oz as f32 + 16.0);
        let sites = self.sites_near(middle, 40.0);
        let relics = self.relics_near(middle, 34.0);
        for i in 0..150 {
            let k = hash(cx * 157 + i, cz, self.seed ^ 8);
            let k2 = hash(cx, cz * 163 + i, self.seed ^ 9);
            let (lx, lz) = (unit(k) * 31.98, unit(k2) * 31.98);
            let (h, _, s) = c.sample(lx, lz);
            let rim = c.pts[lz as usize * N + lx as usize].rim;
            let (wx, wz) = (ox as f32 + lx, oz as f32 + lz);
            let on_site = sites.iter().any(|s| s.center.distance(vec2(wx, wz)) < SITE_R - 1.0);
            if s.length() > 0.8 || rim - h > 0.5 || h < -0.8 || on_site {
                continue;
            }
            let forest = self.n(wx as i32, wz as i32, 40.0, 10);
            let near_start = vec2(wx, wz).length() < 7.0;
            // Freie Sicht vom Start auf die ersten Plätze
            let meadow = wx.abs() < 27.0 && (-44.0..9.0).contains(&wz);
            let tree_room = !near_start && !meadow && c.props.iter().all(|p: &Prop| p.solid() == 0.0 || (p.pos - vec3(wx, h, wz)).length() > 2.6);
            let p = unit(k ^ (k2 << 3));
            let kind = if h < 0.15 {
                // Am Salzwasser wächst kein Schilf, dort liegen Muscheln
                match h > -0.7 && p < 0.6 {
                    true if !self.salty(vec2(wx, wz)) => PropKind::Reed,
                    true if p < 0.2 => PropKind::Shells,
                    _ => continue,
                }
            } else if h < 0.7 {
                if p < 0.10 && self.salty(vec2(wx, wz)) { PropKind::Shells } else { continue }
            } else if p < 0.05 + 0.22 * smooth(0.0, 0.4, forest) && tree_room {
                match k2 >> 27 {
                    0..=12 => PropKind::Pine,
                    13..=17 => PropKind::Autumn,
                    28..=31 => PropKind::Fruit,
                    _ => PropKind::Tree,
                }
            } else if p < 0.34 && !meadow {
                PropKind::Bush
            } else if p < 0.58 {
                PropKind::Flower
            } else if p < 0.62 {
                PropKind::Rock
            } else {
                PropKind::Grass
            };
            // Im Urwald wächst anderes
            if !matches!(kind, PropKind::Reed | PropKind::Shells) && self.grove.as_ref().is_some_and(|g| g.holds(vec2(wx, wz))) {
                continue;
            }
            // Im Schnee stehen nur Tannen und Felsen
            let kind = match kind {
                k if self.snow(vec2(wx, wz)) < 0.4 => k,
                PropKind::Tree | PropKind::Fruit | PropKind::Autumn | PropKind::Pine => PropKind::Pine,
                PropKind::Rock => PropKind::Rock,
                _ => continue,
            };
            // In Ruinen wächst nur Gras und Kleines
            let near = relics.iter().map(|r| r.center.distance(vec2(wx, wz)) - r.room()).fold(9.0, f32::min);
            if self.cleared(vec2(wx, wz), kind == PropKind::Grass || kind == PropKind::Flower) {
                continue;
            }
            if near < 0.0 && !matches!(kind, PropKind::Grass | PropKind::Flower) {
                continue;
            }
            c.props.push(Prop { pos: vec3(wx, h, wz), kind, seed: k2 });
        }
        // Wasserpflanzen zuletzt, damit die Nummern der übrigen Gewächse gleich bleiben
        for i in 0..170 {
            let k = hash(cx * 181 + i, cz, self.seed ^ 31);
            let k2 = hash(cx, cz * 191 + i, self.seed ^ 32);
            let (lx, lz) = (unit(k) * 31.98, unit(k2) * 31.98);
            let (h, _, s) = c.sample(lx, lz);
            let rim = c.pts[lz as usize * N + lx as usize].rim;
            let at = vec2(ox as f32 + lx, oz as f32 + lz);
            let deep = WATER - h;
            if deep < 0.5 || rim - h > 0.5 || s.length() > 1.2 || self.cleared(at, false) || self.snow(at) > 0.05 {
                continue;
            }
            // Seerosen treiben in Gruppen, nicht über den ganzen See
            let patch = self.n(at.x as i32, at.y as i32, 13.0, 33) > 0.12;
            let p = unit(k ^ (k2 << 3));
            let room = |r: f32, lily: bool| c.props.iter().all(|q| (q.kind == PropKind::Lily) != lily || vec2(q.pos.x, q.pos.z).distance(at) > r);
            let kind = if self.salty(at) {
                match crate::sea::growth(self, at, deep, p) {
                    Some(k) if room(0.7, false) => k,
                    _ => continue,
                }
            } else if patch && deep < 2.6 && p < 0.7 {
                if !room(1.5, true) { continue }
                PropKind::Lily
            } else if deep > 9.0 {
                // So tief unten fehlt das Licht
                continue;
            } else if deep > 2.7 && p > 0.45 {
                PropKind::Kelp
            } else if deep > 1.2 {
                PropKind::Weed
            } else {
                continue;
            };
            let y = if kind == PropKind::Lily { WATER } else { h };
            c.props.push(Prop { pos: vec3(at.x, y, at.y), kind, seed: k2 });
        }
        // Steine am Seegrund, im Seichten kleine, in der Tiefe auch große Felsen in Gruppen
        for i in 0..110 {
            let k = hash(cx * 211 + i, cz, self.seed ^ 35);
            let k2 = hash(cx, cz * 223 + i, self.seed ^ 36);
            let (lx, lz) = (unit(k) * 31.98, unit(k2) * 31.98);
            let (h, _, s) = c.sample(lx, lz);
            let rim = c.pts[lz as usize * N + lx as usize].rim;
            let at = vec2(ox as f32 + lx, oz as f32 + lz);
            let deep = WATER - h;
            if deep < 0.5 || rim - h > 0.5 || s.length() > 1.4 || self.cleared(at, false) || self.snow(at) > 0.05 {
                continue;
            }
            let group = self.n(at.x as i32, at.y as i32, 9.0, 37) > 0.0;
            let q = Prop { pos: vec3(at.x, h, at.y), kind: if deep > 1.3 && unit(k ^ (k2 << 3)) < if group { 0.75 } else { 0.25 } { PropKind::Boulder } else if k2 & 64 == 0 && self.salty(at) { PropKind::Shells } else { PropKind::Pebbles }, seed: k2 };
            let size = crate::models::scale(&q);
            // Nichts ragt heraus oder kommt Booten in den Weg
            let (high, wide) = if q.kind == PropKind::Boulder { (1.05 * size + 0.6, 0.9 * size) } else { (0.45, 0.5) };
            if deep > high && c.props.iter().all(|o| o.kind == PropKind::Lily || vec2(o.pos.x, o.pos.z).distance(at) > wide + if o.kind == PropKind::Boulder { 0.6 } else { 0.25 }) {
                c.props.push(q);
            }
        }
        if let Some(g) = &self.grove {
            let mut out = Vec::new();
            g.plants(self, (cx, cz), &|p| c.sample((p.x - ox as f32).clamp(0.0, 31.98), (p.y - oz as f32).clamp(0.0, 31.98)).0, &mut out);
            c.props.extend(out);
        }
        // Gefällte Bäume bleiben gefällt
        for ((x, z, i), n) in &self.chops {
            if (*x, *z) == (cx, cz) && *n >= CHOPS {
                c.props[*i].kind = PropKind::Stump;
            }
        }
        for (x, z, i) in &self.picked {
            if (*x, *z) == (cx, cz) {
                c.props[*i].kind = PropKind::Gone;
            }
        }
        for (x, z, i) in &self.harvested {
            if (*x, *z) == (cx, cz) && c.props[*i].kind == PropKind::Fruit {
                c.props[*i].kind = PropKind::Tree;
            }
        }
        parch(&self.plugs, &mut c, ox, oz);
        for (at, r) in &self.bald {
            c.props.iter_mut().filter(|q| vec2(q.pos.x, q.pos.z).distance(*at) < *r).for_each(|q| q.kind = PropKind::Gone);
        }
        c
    }

    /// Wasserstand bei (x, z): überall gleich, nur wo der Stöpsel gezogen ist, sinkt er.
    pub fn water(&self, x: f32, z: f32) -> f32 {
        let tarn = || self.places.as_ref().and_then(|q| crate::tarn::level(&q.falls, vec2(x, z)));
        self.surf.as_ref().and_then(|s| crate::surf::level(s, vec2(x, z))).or_else(tarn).or_else(|| self.grove.as_ref().and_then(|g| g.level(vec2(x, z)))).unwrap_or_else(|| crate::plug::level(&self.plugs, x, z))
    }

    /// Was im sinkenden See wächst, sinkt mit oder verschwindet.
    pub fn wither(&mut self) {
        for (k, c) in &mut self.chunks {
            c.rev += parch(&self.plugs, c, k.0 * CHUNK, k.1 * CHUNK) as u32;
        }
    }

    /// Garage, Höhle, Vorplatz und Turm bleiben frei von Gewächsen (`low`: Gras und Blumen).
    pub fn cleared(&self, p: Vec2, low: bool) -> bool {
        let q = self.places();
        let t = q.tower.local(p);
        if self.plugs.iter().any(|q| vec2(q.pos.x, q.pos.z).distance(p) < 2.2) {
            return true;
        }
        if self.river.as_ref().is_some_and(|r| r.off(p) < if low { 5.0 } else { 7.0 }) {
            return true;
        }
        if self.canal.as_ref().is_some_and(|c| { let d = c.off(p); d < if low { 5.0 } else { 7.0 } || (d < 9.0 && c.cover(p).is_some()) }) {
            return true;
        }
        if [(self.surf, crate::surf::EVEN), (self.rodeo, crate::rodeo::EVEN), (self.booth, crate::booth::EVEN), (self.range, crate::range::EVEN)].iter().any(|(s, r)| s.is_some_and(|s| vec2(s.pos.x, s.pos.z).distance(p) < if low { r - 1.0 } else { r + 1.0 })) {
            return true;
        }
        if crate::tarn::cleared(&q.falls, p, low) {
            return true;
        }
        // Vor den Buden stehen keine Bäume, sonst sieht man weder die Ziele noch hat die Kamera Platz
        if !low && self.stalls(p) {
            return true;
        }
        // Vor der Höhle darf es weiter hinten zuwachsen
        let room = |s: &Spot, yard: f32| { let g = s.local(p); g.x.abs() < 5.2 && (if low { -1.0 } else { yard }..9.2).contains(&g.y) };
        room(&q.garage, -13.0) || q.falls.local(p).distance(vec2(0.0, -2.3)) < 3.3 || room(&q.falls, -13.0) || room(&q.mine, -13.0) || room(&q.cave, -6.0) || q.hill.is_some_and(|s| mountain::cleared(s.local(p))) || q.meadow.local(p).length() < mountain::MEADOW + 0.8 || p.distance(JUKEBOX) < 1.7 || crate::canopy::cleared(&q.forest, p, low) || (!low && t.x.abs() < 4.5 && (-6.0..12.0).contains(&t.y))
    }

    /// Im Blickfeld vor Schieß- oder Wurfbude, nach vorn hin breiter?
    fn stalls(&self, p: Vec2) -> bool {
        [self.booth, self.range].iter().flatten().any(|s| { let l = s.local(p); (-VIEW..4.0).contains(&l.y) && l.x.abs() < 6.5 + 0.2 * (-l.y).max(0.0) })
    }

    /// Wie viel Schnee liegt hier (0..1)?
    pub fn snow(&self, p: Vec2) -> f32 {
        self.places.and_then(|q| q.hill).map_or(0.0, |s| mountain::snow(s.local(p)))
    }

    fn spawn_things(&mut self, cx: i32, cz: i32) {
        let c = &self.chunks[&(cx, cz)];
        let mut out = Vec::new();
        let middle = vec2((cx * CHUNK) as f32 + 16.0, (cz * CHUNK) as f32 + 16.0);
        let sites = self.sites_near(middle, 45.0);
        let relics = self.relics_near(middle, 34.0);
        let clear = |p: Vec3| !self.cleared(vec2(p.x, p.z), false) && self.bald.iter().all(|(q, r)| q.distance(vec2(p.x, p.z)) > *r) && relics.iter().all(|r| r.center.distance(vec2(p.x, p.z)) > r.room());
        for s in &sites {
            let p = s.spot();
            if chunk_of(p.x, p.y) == (cx, cz) {
                out.push(Spawn::Ball(vec3(p.x, s.h, p.y), s.kind));
            }
        }
        for i in 0..9 {
            let k = hash(cx * 31 + i, cz * 17 - i, self.seed ^ 11);
            let (lx, lz) = (1.0 + unit(k) * 30.0, 1.0 + unit(k >> 8 ^ k << 9) * 30.0);
            let (h, _, s) = c.sample(lx, lz);
            let p = vec3((cx * CHUNK) as f32 + lx, h, (cz * CHUNK) as f32 + lz);
            let rim = c.pts[lz as usize * N + lx as usize].rim;
            let free = c.props.iter().all(|q| q.solid() == 0.0 || (q.pos - p).length() > 1.6);
            if h < 0.4 || s.length() > 0.45 || rim - h > 0.3 || !free || !clear(p) || p.length() < 5.0 || sites.iter().any(|s| s.center.distance(vec2(p.x, p.z)) < SITE_R) {
                continue;
            }
            let kind = match k >> 27 { 0..=13 => Kind::Soccer, 14..=24 => Kind::Basket, _ => Kind::Golf };
            if i < 5 { out.push(Spawn::Ball(p, kind)) } else if i < 8 { out.push(Spawn::Crate(p)) }
        }
        // Manchmal grast eine kleine Herde auf ebenem Gras
        let k = hash(cx, cz, self.seed ^ 61);
        if k.is_multiple_of(7) {
            let mut herd: Vec<Vec3> = Vec::new();
            for i in 0..14 {
                let q = hash(cx * 19 + i, cz * 23, self.seed ^ 62);
                let (lx, lz) = (3.0 + unit(q) * 26.0, 3.0 + unit(q >> 7 ^ q << 11) * 26.0);
                let (h, _, s) = c.sample(lx, lz);
                let p = vec3((cx * CHUNK) as f32 + lx, h, (cz * CHUNK) as f32 + lz);
                let at = vec2(p.x, p.z);
                let rim = c.pts[lz as usize * N + lx as usize].rim;
                let free = c.props.iter().all(|q| q.solid() == 0.0 || (q.pos - p).length() > 2.2) && herd.iter().all(|q| q.distance(p) > 3.2);
                if herd.len() < 2 + (k >> 8) as usize % 3 && h > 0.5 && s.length() < 0.35 && rim - h < 0.2 && free && clear(p) && p.length() > 14.0 && self.snow(at) < 0.05 && sites.iter().all(|s| s.center.distance(at) > SITE_R + 2.0) {
                    herd.push(p);
                }
            }
            out.extend(herd.into_iter().map(Spawn::Cow));
        }
        // Ab und zu ein Schlammloch in einer Mulde ohne Bäume und Büsche
        let k = hash(cx, cz, self.seed ^ 71);
        if k.is_multiple_of(5) {
            let spot = (0..12).find_map(|i| {
                let q = hash(cx * 11 + i, cz * 31, self.seed ^ 72);
                let at = vec2((cx * CHUNK) as f32 + 4.0 + unit(q) * 24.0, (cz * CHUNK) as f32 + 4.0 + unit(q >> 7 ^ q << 11) * 24.0);
                let far = relics.iter().all(|r| r.center.distance(at) > r.room() + 3.0) && sites.iter().all(|s| s.center.distance(at) > SITE_R + 3.0);
                (far && at.length() > 62.0).then(|| self.level(at, crate::mess::PIT)).flatten()
            });
            out.extend(spot.map(Spawn::Mud));
        }
        // Hier und da eine kleine Schar Hühner; am Start sitzt schon eine
        let k = hash(cx, cz, self.seed ^ 81);
        if k.is_multiple_of(6) {
            let spot = (0..12).find_map(|i| {
                let q = hash(cx * 13 + i, cz * 41, self.seed ^ 82);
                let at = vec2((cx * CHUNK) as f32 + 4.0 + unit(q) * 24.0, (cz * CHUNK) as f32 + 4.0 + unit(q >> 7 ^ q << 11) * 24.0);
                let far = relics.iter().all(|r| r.center.distance(at) > r.room() + 3.0) && sites.iter().all(|s| s.center.distance(at) > SITE_R + 3.0) && out.iter().all(|s| !matches!(s, Spawn::Mud(p) if vec2(p.x, p.z).distance(at) < 6.0));
                (far && at.length() > 72.0).then(|| self.level(at, 2.2)).flatten()
            });
            if let Some(p) = spot {
                out.extend(crate::hen::flock(self, p, k >> 4, false).into_iter().map(|(p, s, m)| Spawn::Hen(p, s, m)));
            }
        }
        // Pilze, einzeln verstreut
        let k = hash(cx, cz, self.seed ^ 73);
        for i in 0..(k % 4) as i32 - 1 {
            let q = hash(cx * 17 + i, cz * 37, self.seed ^ 74);
            let at = vec2((cx * CHUNK) as f32 + 1.0 + unit(q) * 30.0, (cz * CHUNK) as f32 + 1.0 + unit(q >> 7 ^ q << 11) * 30.0);
            let (h, rim, _) = self.sample(at.x, at.y);
            let far = relics.iter().all(|r| r.center.distance(at) > r.room()) && sites.iter().all(|s| s.center.distance(at) > SITE_R);
            if far && h > 0.6 && rim - h < 0.05 && self.snow(at) < 0.05 && self.slope(at.x, at.y, 0.4).length() < 0.6 && !self.cleared(at, true) {
                out.push(Spawn::Fungus(vec3(at.x, h, at.y), crate::fungus::Magic::ALL[(q >> 13) as usize % 3]));
            }
        }
        // In jedem dritten Stück hat jemand eine Quietscheente verloren
        let k = hash(cx, cz, self.seed ^ 21);
        if k.is_multiple_of(3) {
            for i in 0..12 {
                let q = hash(cx * 13 + i, cz * 29, self.seed ^ 22);
                let (lx, lz) = (1.0 + unit(q) * 30.0, 1.0 + unit(q >> 7 ^ q << 11) * 30.0);
                let (h, _, s) = c.sample(lx, lz);
                let p = vec3((cx * CHUNK) as f32 + lx, h, (cz * CHUNK) as f32 + lz);
                let rim = c.pts[lz as usize * N + lx as usize].rim;
                let free = c.props.iter().all(|q| q.kind == PropKind::Grass || q.kind == PropKind::Flower || q.wet() || (q.pos - p).length() > 1.4);
                if h > 0.3 && s.length() < 0.5 && rim - h < 0.3 && free && clear(p) && p.length() > 5.0 {
                    out.push(Spawn::Duck(p));
                    break;
                }
            }
        }
        for r in relics.iter().filter(|r| chunk_of(r.center.x, r.center.y) == (cx, cz)) {
            let turn = |v: Vec2| r.center + vec2(r.yaw.cos(), -r.yaw.sin()) * v.x + vec2(r.yaw.sin(), r.yaw.cos()) * v.y;
            if r.ruin {
                for (k, (at, yaw, half, high, weak)) in crate::relics::ruin(r.seed).into_iter().enumerate() {
                    let q = turn(at);
                    out.push(Spawn::Wall(vec3(q.x, r.h, q.y), r.yaw + yaw, half, high, weak, r.seed ^ (k as u32 * 977)));
                    if high > 1.4 && half > 0.9 && hash(k as i32, 31, r.seed).is_multiple_of(5) {
                        // Nach außen, da ist Platz zum Schießen
                        let n = vec2((r.yaw + yaw).sin(), (r.yaw + yaw).cos());
                        out.push(Spawn::Target(if n.dot(q - r.center) < 0.0 { -n } else { n }));
                    }
                }
                let q = turn(vec2(-1.6, 0.4));
                out.push(Spawn::Gun(vec3(q.x, r.h, q.y)));
            } else {
                let h = self.height(r.center.x, r.center.y);
                out.push(Spawn::Wreck(vec3(r.center.x, h, r.center.y), r.yaw, self.normal(r.center.x, r.center.y), r.seed));
            }
        }
        // Im Urwald liegt kein Spielzeug herum, und dort leben andere Tiere
        out.retain(|s| match s {
            Spawn::Ball(p, _) | Spawn::Crate(p) | Spawn::Duck(p) | Spawn::Cow(p) | Spawn::Hen(p, ..) | Spawn::Mud(p) => !self.wooded(vec2(p.x, p.z)),
            _ => true,
        });
        out.extend(self.find_bridge(cx, cz));
        self.spawns.extend(out);
    }

    /// Ebene, trockene Stelle mit Halbmesser `r`, auf der höchstens Gras und Blumen wachsen.
    pub fn level(&self, p: Vec2, r: f32) -> Option<Vec3> {
        let (h, rim, _) = self.sample(p.x, p.y);
        let even = (0..16).all(|k| {
            let q = p + Vec2::from_angle(k as f32 * 0.785) * r * if k < 8 { 0.55 } else { 1.1 };
            let s = self.sample(q.x, q.y);
            (s.0 - h).abs() < 0.28 && s.1 - s.0 < 0.05
        });
        let (cx, cz) = chunk_of(p.x, p.y);
        let free = |q: &Prop| q.wet() || matches!(q.kind, PropKind::Grass | PropKind::Flower | PropKind::Fern | PropKind::Gone) || vec2(q.pos.x, q.pos.z).distance(p) > r + 1.2;
        let open = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))).filter_map(|k| self.chunks.get(&k)).all(|c| c.props.iter().all(free));
        (h > 0.6 && rim - h < 0.05 && even && open && !self.cleared(p, false) && self.snow(p) < 0.05).then_some(vec3(p.x, h, p.y))
    }

    /// Platz für etwas Neues nahe dem Start, abseits der Sportplätze, Ruinen und Laufwege dorthin.
    pub fn free_spot(&self, turn: u32, from: f32, r: f32, taken: &[Vec3]) -> Option<Vec3> {
        self.free_place(turn, from, r, taken, Some)
    }

    /// Wie `free_spot`; `fit` prüft den Platz genauer und macht daraus, was gebraucht wird.
    pub fn free_place<T>(&self, turn: u32, from: f32, r: f32, taken: &[Vec3], fit: impl Fn(Vec3) -> Option<T>) -> Option<T> {
        let start = unit(hash(turn as i32, 7, self.seed)) * std::f32::consts::TAU;
        let away = |p: Vec2, a: Vec2, d: f32| p.distance(a) > d + r;
        (0..24).map(|k| from + k as f32 * 2.0).take_while(|l| *l < from.max(14.0) + 46.0).find_map(|l| {
            (0..32).find_map(|k| {
                let p = Vec2::from_angle(start + k as f32 / 32.0 * std::f32::consts::TAU) * l;
                // Zwischen Start und den ersten Plätzen bleibt der Weg frei
                let lane = self.start_sites.iter().take(3).all(|s| { let t = (p.dot(s.center) / s.center.length_squared()).clamp(0.0, 1.0); away(p, s.center * t, 3.0) });
                let ok = lane && self.apart(p, 18.0) && taken.iter().all(|q| away(p, vec2(q.x, q.z), 4.0)) && self.sites_near(p, SITE_R + 2.0 + r).is_empty() && self.relics_near(p, 8.0 + r).is_empty();
                ok.then(|| self.level(p, r)).flatten().and_then(&fit)
            })
        })
    }

    /// Findet auch in dicht bebauten oder hügeligen Welten noch einen Platz: Die Ansprüche sinken
    /// Stufe um Stufe. Bäume und Büsche zählen nicht, die muss der Aufrufer roden.
    pub fn nook(&self, turn: u32, from: f32, r: f32, taken: &[Vec3]) -> Option<Vec3> {
        let start = unit(hash(turn as i32, 7, self.seed)) * std::f32::consts::TAU;
        [(12.0, 0.45, 2.5, true), (9.0, 0.8, 2.0, true), (7.0, 1.2, 1.5, false), (5.0, 1.7, 1.0, false)].into_iter().find_map(|(gap, bump, off, lanes)| {
            (0..30).map(|k| from + k as f32 * 1.6).take_while(|l| *l < 61.0).find_map(|l| {
                (0..48).find_map(|k| {
                    let p = Vec2::from_angle(start + k as f32 / 48.0 * std::f32::consts::TAU) * l;
                    let lane = !lanes || self.start_sites.iter().take(3).all(|s| { let t = (p.dot(s.center) / s.center.length_squared()).clamp(0.0, 1.0); p.distance(s.center * t) > 2.0 + r });
                    let free = lane && self.apart(p, gap) && taken.iter().all(|q| p.distance(vec2(q.x, q.z)) > off + r) && self.sites_near(p, SITE_R + 1.0 + r).is_empty() && self.relics_near(p, 6.0 + r).is_empty();
                    let (h, rim, _) = self.sample(p.x, p.y);
                    let even = || (0..16).all(|k| {
                        let q = p + Vec2::from_angle(k as f32 * 0.785) * r * if k < 8 { 0.55 } else { 1.1 };
                        let s = self.sample(q.x, q.y);
                        s.0 > 0.5 && (s.0 - h).abs() < bump && s.1 - s.0 < 0.08
                    });
                    (free && h > 0.6 && rim - h < 0.08 && !self.cleared(p, false) && self.snow(p) < 0.05 && even()).then_some(vec3(p.x, h, p.y))
                })
            })
        })
    }

    /// Kein Sportplatz, keine Ruine und kein besonderer Ort im Umkreis `r`.
    pub fn vacant(&self, p: Vec2, r: f32) -> bool {
        let lane = self.start_sites.iter().take(3).all(|s| { let t = (p.dot(s.center) / s.center.length_squared()).clamp(0.0, 1.0); p.distance(s.center * t) > r + 3.0 });
        // Tiere (`r` negativ) dürfen in den Urwald, Bauten nicht
        let wood = r < 0.0 || self.grove.as_ref().is_none_or(|g| g.off(p) > 15.0 + r);
        lane && wood && self.clear_of(p, 15.0 + r) && self.sites_near(p, SITE_R + 2.0 + r).is_empty() && self.relics_near(p, 8.0 + r).is_empty() && !self.cleared(p, false) && self.snow(p) < 0.05
    }

    /// Entfernt Gras und Blumen um `at`.
    pub fn mow(&mut self, at: Vec3, r: f32) {
        self.weed(at, r, false);
    }

    /// Rodet alles um `at`, auch Bäume und Felsen.
    pub fn grub(&mut self, at: Vec3, r: f32) {
        self.weed(at, r, true);
    }

    fn weed(&mut self, at: Vec3, r: f32, all: bool) {
        let (cx, cz) = chunk_of(at.x, at.z);
        for key in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))) {
            let Some(c) = self.chunks.get_mut(&key) else { continue };
            let mut cut = false;
            for (i, q) in c.props.iter_mut().enumerate() {
                if (all || matches!(q.kind, PropKind::Grass | PropKind::Flower)) && q.kind != PropKind::Gone && vec2(q.pos.x - at.x, q.pos.z - at.z).length() < r {
                    q.kind = PropKind::Gone;
                    self.picked.insert((key.0, key.1, i));
                    cut = true;
                }
            }
            c.rev += cut as u32;
        }
    }

    /// Sucht in einem Landschaftsstück eine schmale Stelle der Schlucht für eine Brücke.
    fn find_bridge(&self, cx: i32, cz: i32) -> Option<Spawn> {
        let c = &self.chunks[&(cx, cz)];
        let o = vec2((cx * CHUNK) as f32, (cz * CHUNK) as f32);
        for i in 0..70 {
            let k = hash(cx * 71 + i, cz * 37, self.seed ^ 41);
            let m = vec2(6.5 + unit(k) * 19.0, 6.5 + unit(k >> 8 ^ k << 9) * 19.0);
            let gap = |q: Vec2| { let s = c.sample(q.x, q.y); (s.1 - s.0, s.0) };
            if gap(m).0 < 14.0 {
                continue;
            }
            let mut best: Option<(f32, Vec2, Vec2)> = None;
            for a in 0..12 {
                let d = Vec2::from_angle(a as f32 / 12.0 * std::f32::consts::PI);
                // Bis zum festen Rand und noch ein Stück weiter
                let edge = |s: f32| (1..16).map(|n| n as f32 * 0.25).find(|l| gap(m + d * s * *l).0 < 0.12).map(|l| m + d * s * (l + 0.7));
                if let (Some(p), Some(q)) = (edge(1.0), edge(-1.0)) {
                    let ((gp, hp), (gq, hq)) = (gap(p), gap(q));
                    let l = p.distance(q);
                    let open = |e: Vec2| c.props.iter().all(|t| t.solid() == 0.0 || vec2(t.pos.x, t.pos.z).distance(e + o) > 1.6);
                    if gp < 0.12 && gq < 0.12 && (hp - hq).abs() < 0.9 && hp > 1.0 && open(p) && open(q) && best.is_none_or(|(b, _, _)| l < b) {
                        best = Some((l, p, q));
                    }
                }
            }
            if let Some((_, p, q)) = best {
                let at = |e: Vec2| vec3(e.x + o.x, gap(e).1, e.y + o.y);
                return Some(Spawn::Bridge(at(p), at(q)));
            }
        }
        None
    }

    /// Erzeugt fehlende Chunks um (x, z); höchstens `budget` außerhalb des Nahbereichs.
    pub fn ensure(&mut self, x: f32, z: f32, radius: i32, mut budget: usize) {
        let (cx, cz) = chunk_of(x, z);
        let mut want: Vec<(i32, i32)> =
            (-radius..=radius).flat_map(|i| (-radius..=radius).map(move |j| (i, j))).filter(|(i, j)| i * i + j * j <= radius * radius + 1).collect();
        want.sort_by_key(|(i, j)| i * i + j * j);
        for (i, j) in want {
            let key = (cx + i, cz + j);
            if !self.chunks.contains_key(&key) {
                if i.abs().max(j.abs()) > 1 {
                    if budget == 0 {
                        break;
                    }
                    budget -= 1;
                }
                let c = self.make(key.0, key.1);
                self.chunks.insert(key, c);
                if self.spawned.insert(key) {
                    self.spawn_things(key.0, key.1);
                }
            }
        }
        let keep = radius + 2;
        self.chunks.retain(|k, _| (k.0 - cx).abs() <= keep && (k.1 - cz).abs() <= keep);
    }

    pub fn point(&self, x: i32, z: i32) -> Point {
        let key = (x.div_euclid(CHUNK), z.div_euclid(CHUNK));
        match self.chunks.get(&key) {
            Some(c) => c.pts[z.rem_euclid(CHUNK) as usize * N + x.rem_euclid(CHUNK) as usize],
            None => self.raw(x, z),
        }
    }

    /// (Höhe, Schluchtrand, Gradient) wie die gezeichneten Dreiecke.
    pub fn sample(&self, x: f32, z: f32) -> (f32, f32, Vec2) {
        let (ix, iz) = (x.floor() as i32, z.floor() as i32);
        let p = [self.point(ix, iz), self.point(ix + 1, iz), self.point(ix, iz + 1), self.point(ix + 1, iz + 1)];
        interpolate(&p, x - x.floor(), z - z.floor())
    }
    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.sample(x, z).0
    }
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let g = self.slope(x, z, 0.4);
        vec3(-g.x, 1.0, -g.y).normalize()
    }
    /// Über den Radius `r` gemittelter Gradient (zeigt bergauf).
    pub fn slope(&self, x: f32, z: f32, r: f32) -> Vec2 {
        vec2(self.height(x + r, z) - self.height(x - r, z), self.height(x, z + r) - self.height(x, z - r)) / (2.0 * r)
    }

    /// Nächster Baum in Reichweite der Axt.
    pub fn tree_near(&self, p: Vec3, face: Vec2) -> Option<(PropId, Vec3)> {
        let (cx, cz) = chunk_of(p.x, p.z);
        let mut best = None;
        for key in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))) {
            let Some(c) = self.chunks.get(&key) else { continue };
            for (i, t) in c.props.iter().enumerate().filter(|(_, t)| t.solid() > 0.0 && !matches!(t.kind, PropKind::Oak | PropKind::Sequoia)) {
                let d = vec2(t.pos.x - p.x, t.pos.z - p.z);
                let l = d.length();
                if l < 1.5 && d.dot(face) > 0.2 * l && (t.pos.y - p.y).abs() < 1.2 && best.is_none_or(|(b, _, _)| l < b) {
                    best = Some((l, (key.0, key.1, i), t.pos));
                }
            }
        }
        best.map(|(_, id, pos)| (id, pos))
    }

    /// Nächste Blume in Griffweite.
    pub fn flower_near(&self, p: Vec3) -> Option<(PropId, Vec3)> {
        let (cx, cz) = chunk_of(p.x, p.z);
        (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
            .filter_map(|k| self.chunks.get(&k).map(|c| (k, c)))
            .flat_map(|(k, c)| c.props.iter().enumerate().map(move |(i, f)| ((k.0, k.1, i), f)))
            .filter(|(_, f)| f.kind == PropKind::Flower && f.pos.distance(p) < 1.25)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
            .map(|(id, f)| (id, f.pos))
    }

    /// Busch in Griffweite, der noch nicht durchsucht wurde.
    pub fn bush_near(&self, p: Vec3, face: Vec2) -> Option<(PropId, Vec3)> {
        let (cx, cz) = chunk_of(p.x, p.z);
        let near = |f: &Prop| vec2(f.pos.x - p.x, f.pos.z - p.z);
        (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
            .filter_map(|k| self.chunks.get(&k).map(|c| (k, c)))
            .flat_map(|(k, c)| c.props.iter().enumerate().map(move |(i, f)| ((k.0, k.1, i), f)))
            .filter(|(id, f)| f.kind == PropKind::Bush && f.pos.distance(p) < 1.7 && near(f).dot(face) > -0.3 && !self.searched.contains(id))
            .min_by(|a, b| near(a.1).length().total_cmp(&near(b.1).length()))
            .map(|(id, f)| (id, f.pos))
    }

    /// Schilf in Griffweite.
    pub fn reed_near(&self, p: Vec3, face: Vec2) -> Option<(PropId, Vec3)> {
        let (cx, cz) = chunk_of(p.x, p.z);
        let near = |f: &Prop| vec2(f.pos.x - p.x, f.pos.z - p.z);
        (-1..=1)
            .flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j)))
            .filter_map(|k| self.chunks.get(&k).map(|c| (k, c)))
            .flat_map(|(k, c)| c.props.iter().enumerate().map(move |(i, f)| ((k.0, k.1, i), f)))
            .filter(|(_, f)| f.kind == PropKind::Reed && near(f).length() < 1.9 && (f.pos.y - p.y).abs() < 1.4 && near(f).dot(face) > -0.3)
            .min_by(|a, b| near(a.1).length().total_cmp(&near(b.1).length()))
            .map(|(id, f)| (id, f.pos))
    }

    /// Obstbaum mit Früchten direkt vor der Figur.
    pub fn fruit_near(&self, p: Vec3, face: Vec2) -> Option<(PropId, Vec3)> {
        self.tree_near(p, face).filter(|(id, _)| self.chunks.get(&(id.0, id.1)).is_some_and(|c| c.props[id.2].kind == PropKind::Fruit))
    }

    /// Erntet einen Obstbaum ab; liefert ihn, wenn noch etwas daran hing.
    pub fn harvest(&mut self, id: PropId) -> Option<Prop> {
        let c = self.chunks.get_mut(&(id.0, id.1))?;
        let t = c.props.get_mut(id.2).filter(|t| t.kind == PropKind::Fruit)?;
        let tree = *t;
        t.kind = PropKind::Tree;
        c.rev += 1;
        self.harvested.insert(id);
        Some(tree)
    }

    /// Merkt sich einen durchsuchten Busch; false, wenn er es schon war.
    pub fn search(&mut self, id: PropId) -> bool {
        self.searched.insert(id)
    }

    pub fn pick(&mut self, id: PropId) -> bool {
        let Some(c) = self.chunks.get_mut(&(id.0, id.1)) else { return false };
        c.rev += 1;
        let Some(f) = c.props.get_mut(id.2) else { return false };
        f.kind = PropKind::Gone;
        self.picked.insert(id)
    }

    /// Ein Axthieb. Liefert den Baum, wenn er dadurch fällt.
    pub fn chop(&mut self, id: PropId) -> Option<Prop> {
        let n = self.chops.entry(id).or_insert(0);
        *n += 1;
        let done = *n >= CHOPS;
        let c = self.chunks.get_mut(&(id.0, id.1))?;
        let t = c.props.get_mut(id.2)?;
        if !done || t.solid() == 0.0 {
            return None;
        }
        let tree = *t;
        t.kind = PropKind::Stump;
        c.rev += 1;
        Some(tree)
    }

    /// Schiebt einen Kreis aus Baumstämmen heraus; true bei Berührung.
    /// Wie `push_out`, dazu die Netze der Fußballtore: hinein geht es nur von vorn, hindurch gar nicht.
    /// Bälle fängt das Tor selbst.
    pub fn keep_out(&self, p: &mut Vec3, radius: f32) -> bool {
        use crate::sports::{GOAL_DEEP, GOAL_HALF, GOAL_HIGH};
        let mut hit = self.push_out(p, radius);
        for s in self.sites_near(vec2(p.x, p.z), SITE_R).iter().filter(|s| s.kind == Kind::Soccer) {
            if p.y > s.h + GOAL_HIGH - 0.1 || p.y < s.h - 1.5 {
                continue;
            }
            let u = vec2(-s.dir.y, s.dir.x) * GOAL_HALF;
            let (a, b) = (s.target() - u, s.target() + u);
            let back = s.dir * GOAL_DEEP;
            for (a, b) in [(a, a + back), (a + back, b + back), (b, b + back)] {
                let at = vec2(p.x, p.z);
                let near = a + (b - a) * ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                let d = at - near;
                if d.length() < radius {
                    let q = near + d.normalize_or(-s.dir) * radius;
                    (p.x, p.z) = (q.x, q.y);
                    hit = true;
                }
            }
        }
        hit
    }

    pub fn push_out(&self, p: &mut Vec3, radius: f32) -> bool {
        let (cx, cz) = chunk_of(p.x, p.z);
        let mut hit = false;
        let mut push = |p: &mut Vec3, at: Vec2, r: f32| {
            let d = vec2(p.x, p.z) - at;
            if d.length() < r + radius {
                let q = at + d.normalize_or(vec2(1.0, 0.0)) * (r + radius);
                p.x = q.x;
                p.z = q.y;
                hit = true;
            }
        };
        for s in self.sites_near(vec2(p.x, p.z), SITE_R) {
            for (at, r) in s.solids() {
                push(p, at, r);
            }
        }
        for key in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))) {
            let Some(c) = self.chunks.get(&key) else { continue };
            for (t, (r, high)) in c.props.iter().map(|t| (t, t.bulk())).filter(|q| q.1.0 > 0.0) {
                if p.y < t.pos.y + high && p.y > t.pos.y - 1.5 {
                    push(p, vec2(t.pos.x, t.pos.z), r);
                }
            }
        }
        hit
    }
}

pub fn interpolate(p: &[Point; 4], fx: f32, fz: f32) -> (f32, f32, Vec2) {
    let lerp = |a: f32, b: f32, c: f32, d: f32| {
        if fx + fz < 1.0 {
            (a + (b - a) * fx + (c - a) * fz, vec2(b - a, c - a))
        } else {
            (d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz), vec2(d - c, d - b))
        }
    };
    let (h, g) = lerp(p[0].h, p[1].h, p[2].h, p[3].h);
    (h, lerp(p[0].rim, p[1].rim, p[2].rim, p[3].rim).0, g)
}

impl Chunk {
    fn sample(&self, lx: f32, lz: f32) -> (f32, f32, Vec2) {
        let i = lz as usize * N + lx as usize;
        interpolate(&[self.pts[i], self.pts[i + 1], self.pts[i + N], self.pts[i + N + 1]], lx.fract(), lz.fract())
    }
}
