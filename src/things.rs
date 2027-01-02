//! Bewegliche Gegenstände: Bälle zum Treten und Kisten zum Schieben.

use crate::fishing::{COOK, Camp, Shoal};
use crate::drive::{Garage, Vehicle, table_solid, tower_solids};
use crate::models::Model;
use crate::paint::{COLORS, Decal, MUD, On, SPLATS};
use crate::relics::{Bridge, Solid, Wall, Wreck};
use crate::sports::ROLL;
use crate::world::{Prop, STEEP, Spawn, World, Spot, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

pub const G: f32 = 16.0;
const ACTIVE: f32 = 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Soccer,
    Golf,
    Basket,
}

#[derive(Clone)]
pub struct Ball {
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub r: f32,
    pub rot: Quat,
    pub kind: Kind,
    pub cooldown: f32,
    /// Wird gerade getragen, keine eigene Bewegung.
    pub held: bool,
    /// Position im vorigen Schritt.
    pub last: Vec3,
    /// Ort des letzten Schusses, für den Weitenbonus.
    pub from: Vec2,
    pub scored: bool,
    pub in_net: bool,
    /// Restzeit bis der Ball zum Spielfeld zurückkehrt.
    pub reset: f32,
    pub paint: Vec<Decal>,
}

pub struct Crate {
    /// Mitte der Unterseite.
    pub pos: Vec3,
    pub vy: f32,
    /// Geglättete Oben-Richtung, neigt die Kiste am Hang (nur Optik).
    pub up: Vec3,
    pub phase: f32,
    pub paint: Vec<Decal>,
    /// Schläge mit Hammer oder Schläger
    pub hits: u32,
}

pub const HALF: f32 = 0.6;
pub const SIZE: f32 = HALF * 2.0;
const DRAFT: f32 = 0.65; // Eintauchtiefe im Wasser

/// Gefällter Baum: kippt um `angle` in Richtung `dir`, bleibt kurz liegen und verschwindet.
pub struct Falling {
    pub tree: Prop,
    pub dir: Vec2,
    pub angle: f32,
    spin: f32,
    pub rest: f32,
    /// Schon nach einer Astgabel durchsucht
    pub searched: bool,
}

/// So lange bleibt ein gefällter Baum liegen.
const REST: f32 = 10.0;

impl Falling {
    /// Stelle am liegenden Stamm in Reichweite von `p`, solange er nicht durchsucht ist.
    pub fn reach(&self, w: &World, p: Vec3) -> Option<Vec3> {
        if self.searched || self.rest >= REST {
            return None;
        }
        let l = flat(p - self.tree.pos).dot(self.dir).clamp(0.6, 4.2);
        let q = flat(self.tree.pos) + self.dir * l;
        let at = vec3(q.x, w.height(q.x, q.y), q.y);
        (at.distance(p) < 1.8).then_some(at)
    }
}

/// Geworfener Stein.
pub struct Stone {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    /// Wie oft er übers Wasser gehüpft ist.
    pub skips: u32,
    /// Mit der Zwille geschossen
    pub sling: bool,
    /// Kleiner als 1, wenn ein Winzling ihn warf
    pub size: f32,
}

/// Was ein Stein gerade getroffen hat, für Partikel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Water,
    Ground,
    Tree,
    Wood,
    Ball,
    Stone,
    Metal,
    Paint,
    Mud,
    /// Schlamm auf eine Kuh
    Cow,
    Tin,
    /// Eine Wasserbombe platzt
    Splash,
    Egg,
}

/// Gegrabenes Loch, `depth` zählt die Spatenstiche.
pub struct Hole {
    pub pos: Vec3,
    pub depth: u32,
    pub size: f32,
}

/// Versteck unter einer Kiste. Offen, sobald keine mehr darauf steht.
pub struct Cache {
    pub pos: Vec3,
    pub open: bool,
}

/// Gestrüpp vor der Höhle; `hits` zählt die Hiebe mit der Machete.
pub struct Thicket {
    pub spot: Spot,
    pub hits: u32,
}

/// Danach ist der Weg frei.
pub const HACKS: u32 = 5;

impl Thicket {
    /// Vor dem Gestrüpp, auch oben auf den Kisten?
    pub fn reach(&self, p: Vec3, face: Vec2) -> bool {
        let l = self.spot.local(flat(p));
        self.hits < HACKS && l.x.abs() < 2.6 && (-1.9..0.4).contains(&l.y) && (-1.0..3.2).contains(&(p.y - self.spot.pos.y)) && face.dot(self.spot.dir) > 0.3
    }

    fn solid(&self) -> Option<Solid> {
        let y = self.spot.pos.y;
        (self.hits < HACKS).then(|| self.spot.solid(0.0, 0.25, vec2(crate::drive::GATE_HALF, 0.25), y - 1.0, y + crate::drive::GATE_HIGH, false))
    }
}

/// Ausgegrabene Goldmünze; `t` läuft ab dem Fund.
pub struct Coin {
    pub pos: Vec3,
    pub t: f32,
}

/// Quietscheente: liegt an Land oder schwimmt auf einem See.
pub struct Duck {
    pub pos: Vec3,
    pub vel: Vec2,
    pub yaw: f32,
    pub afloat: bool,
    /// Eigene Zeit, für Schaukeln und Kurs
    pub t: f32,
    pub paint: Vec<Decal>,
    /// Geworfen: Geschwindigkeit im Flug
    pub fly: Option<Vec3>,
    /// Wurde schon einmal eingesammelt
    pub known: bool,
}

impl Duck {
    pub fn new(pos: Vec3, yaw: f32) -> Self {
        Duck { pos, vel: Vec2::ZERO, yaw, afloat: false, t: pos.x.abs() + pos.z.abs(), paint: Vec::new(), fly: None, known: false }
    }
}

/// Fliegende Farbkugel.
/// Was in einem Geschoss steckt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fill {
    Paint,
    Mud,
    Water,
    Egg,
}

pub struct Pellet {
    pub pos: Vec3,
    pub vel: Vec3,
    pub color: usize,
    pub life: f32,
    pub fill: Fill,
    pub size: f32,
}

/// Herausgebrochener Stein oder zersplittertes Brett.
pub struct Debris {
    pub pos: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    pub wood: bool,
    pub life: f32,
    vel: Vec3,
    spin: Vec3,
}

/// So viele Stiche braucht ein fertiges Loch.
pub const DIGS: u32 = 3;
const STONE_R: f32 = 0.08;

#[derive(Default)]
pub struct Things {
    pub stones: Vec<Stone>,
    pub holes: Vec<Hole>,
    pub coins: Vec<Coin>,
    pub shoal: Shoal,
    /// Holzscheite zum Aufsammeln
    pub logs: Vec<Vec3>,
    /// Stöcke zum Aufspießen
    pub sticks: Vec<Vec3>,
    pub camps: Vec<Camp>,
    pub hens: Vec<crate::hen::Hen>,
    /// Gullydeckel über dem Großraumbüro
    pub hatch: Option<Vec3>,
    pub castles: Vec<crate::castle::Castle>,
    pub baits: Vec<crate::bait::Bait>,
    /// Loses Ende des Kletterseils: Ort und voriger Ort jedes Glieds
    pub cord: Vec<(Vec3, Vec3)>,
    pub wild: crate::wild::Wild,
    /// Jukeboxen: Ort und Richtung der Vorderseite
    pub jukes: Vec<(Vec3, f32)>,
    pub ducks: Vec<Duck>,
    pub walls: Vec<Wall>,
    pub wrecks: Vec<Wreck>,
    pub bridges: Vec<Bridge>,
    pub guns: Vec<Vec3>,
    pub pellets: Vec<Pellet>,
    pub debris: Vec<Debris>,
    /// Farbe auf Boden, Pflanzen und Felsen
    pub paint: Vec<Decal>,
    pub vehicles: Vec<Vehicle>,
    /// Fahrzeug, in dem die Figur sitzt
    pub driven: Option<usize>,
    pub garage: Option<Garage>,
    /// Höhle: gebaut wie die Garage, nur ohne Tor
    pub cave: Option<Garage>,
    /// Kammer hinter dem Wasserfall, Zwergenmine
    pub rooms: Vec<Garage>,
    pub lift: Option<crate::mountain::Lift>,
    pub goat: Option<crate::goat::Goat>,
    pub cows: Vec<crate::cow::Cow>,
    /// Auf dieser Kuh sitzt die Figur.
    pub ridden: Option<usize>,
    /// So viele Hindernisse stehen fest, dahinter folgen die Kühe
    fixed: usize,
    pub thicket: Option<Thicket>,
    pub targets: Vec<crate::archery::Target>,
    pub shafts: Vec<crate::archery::Shaft>,
    /// Frische Treffer auf Scheiben und Einschläge anderswo
    pub scores: Vec<crate::archery::Score>,
    pub thuds: Vec<Vec3>,
    pub caches: Vec<Cache>,
    /// Hier wurde gerade ein Versteck frei.
    pub bared: Option<Vec3>,
    pub meadow: Option<crate::mountain::Meadow>,
    /// Schlammlöcher und Kuhfladen
    pub puddles: Vec<Vec3>,
    pub pats: Vec<crate::mess::Pat>,
    pub fungi: Vec<crate::fungus::Fungus>,
    /// Ausgelegte Nüsse und Skulpturen
    pub feasts: Vec<crate::fun::Feast>,
    pub statues: Vec<crate::fun::Statue>,
    pub park: crate::park::Park,
    /// Turm mit Wendeltreppe
    /// Bewohner des Urwalds und was dort fest im Weg liegt
    pub band: crate::folk::Band,
    pub timber: Vec<Solid>,
    pub spire: Option<crate::bird::Spire>,
    /// Fußballtore in der Nähe, ihr Dachnetz trägt
    pub goals: Vec<crate::world::Site>,
    /// Minigolfbahnen, zum Darüberlaufen
    pub golf: Vec<crate::world::Site>,
    pub slalom: Option<crate::mountain::Slalom>,
    /// Softeisautomat und die gepflanzte Bohne
    pub gelato: Option<crate::vine::Gelato>,
    pub vine: Option<crate::vine::Vine>,
    /// Kirschbaum, schwimmende Schüssel, fliegende Kerne
    pub cherry: Option<crate::cherry::Tree>,
    pub bowl: Option<crate::cherry::Bowl>,
    pub pits: Vec<crate::cherry::Pit>,
    /// Baumstümpfe über den Schluchten
    pub ledges: Vec<crate::rope::Ledge>,
    /// Schlauchboot, Felsen und Münzen im Fluss
    pub raft: Option<crate::river::Raft>,
    /// Tore auf dem Wasser, Flusstunnel, Surfbecken, Bullenarena
    pub regatta: Option<crate::regatta::Regatta>,
    pub canal: Option<crate::canal::Canal>,
    pub surf: Option<crate::surf::Surf>,
    pub rodeo: Option<crate::rodeo::Rodeo>,
    pub booth: Option<crate::booth::Booth>,
    pub range: Option<crate::range::Range>,
    /// Luke zur U-Boot-Garage
    pub dock: Option<crate::sub::Dock>,
    /// Eingang der Leuchthöhle
    pub glow: Option<crate::glow::Mouth>,
    /// Spalt im Fels, der zum Mond führt, und die versteckte Flagge
    pub crag: Option<crate::moon::Crag>,
    pub drift: crate::sea::Drift,
    pub sunken: crate::village::Finds,
    pub flag: Option<Vec3>,
    /// So lange muht keine Kuh mehr
    pub hush: f32,
    /// Ameisenhaufen, Kleintiere und Insekten
    pub hill: Option<crate::ants::Hill>,
    pub tiny: crate::tiny::Tiny,
    pub buzz: crate::buzz::Buzz,
    /// Bewohner der Tiefsee
    pub deep: Option<crate::abyss::Deep>,
    /// Zugefrorene Seen und Löcher darin
    pub ice: Vec<crate::ice::Ice>,
    pub ice_holes: Vec<crate::ice::Hole>,
    /// Bank mit dem Dosenturm
    pub stall: Option<crate::cans::Stall>,
    /// Baumhaus, Wipfelpfad und Hochseilgarten
    pub forest: Option<crate::canopy::Forest>,
    /// Hier sind gerade Wasserbomben geplatzt.
    pub splashes: Vec<Vec3>,
    pub tower: Option<Spot>,
    /// Körper der festen Bauten: Form, Lage, Reichweite
    pub builds: Vec<(Model, Mat4, f32)>,
    /// Hier ist gerade eine Ente gegen eine Wand geprallt.
    pub thump: Option<Vec3>,
    /// Feste Hindernisse der Umgebung, aus Mauern und Wracks
    pub solids: Vec<Solid>,
    around: Option<Vec2>,
    pub hits: Vec<(Vec3, Hit)>,
    pub falling: Vec<Falling>,
    pub balls: Vec<Ball>,
    pub crates: Vec<Crate>,
    next_id: u32,
}

fn overlaps(a: Vec3, b: Vec3) -> bool {
    (a.x - b.x).abs() < SIZE - 0.01 && (a.z - b.z).abs() < SIZE - 0.01 && (a.y - b.y).abs() < SIZE - 0.05
}

impl Fill {
    fn hit(self) -> Hit {
        match self { Fill::Paint => Hit::Paint, Fill::Mud => Hit::Mud, Fill::Water => Hit::Splash, Fill::Egg => Hit::Egg }
    }
}

impl Things {
    /// Feuer brennen herunter, Fische garen, Eier kochen. Meldet, was gerade fertig wurde.
    pub fn update_camps(&mut self, dt: f32) -> Option<&'static str> {
        let mut done = None;
        for c in self.camps.iter_mut().filter(|c| c.burn > 0.0) {
            c.burn -= dt;
            c.wood = c.burn > 0.0;
            if let Some(t) = &mut c.fish {
                if *t < COOK && *t + dt >= COOK {
                    done = Some("DER FISCH IST FERTIG!");
                }
                *t += dt;
            }
            if let Some((_, t)) = &mut c.pot {
                if *t < crate::hen::BOIL && *t + dt >= crate::hen::BOIL {
                    done = Some("DIE EIER SIND FERTIG!");
                }
                *t += dt;
            }
        }
        done
    }

    /// Hindernisse neu zusammenstellen, z. B. nachdem eine Mauer gefallen ist.
    pub fn refresh(&mut self) {
        self.around = None;
    }

    fn gather(&mut self, center: Vec2) {
        if self.around.is_some_and(|a| a.distance(center) < 8.0) {
            return;
        }
        self.around = Some(center);
        let near = |p: Vec3| flat(p).distance(center) < 75.0;
        self.solids.clear();
        self.solids.extend(self.walls.iter().filter(|w| near(w.pos)).filter_map(Wall::solid));
        self.solids.extend(self.wrecks.iter().filter(|w| near(w.pos)).flat_map(Wreck::solids));
        self.solids.extend(self.garage.iter().chain(&self.cave).chain(&self.rooms).filter(|g| near(g.spot.pos)).flat_map(Garage::solids));
        self.solids.extend(self.lift.iter().flat_map(|l| l.solids()).filter(|s| s.mid.distance(center) < 75.0));
        self.solids.extend(self.thicket.iter().filter(|q| near(q.spot.pos)).filter_map(Thicket::solid));
        self.solids.extend(self.cave.iter().filter(|g| near(g.spot.pos)).map(|g| table_solid(&g.spot)));
        self.solids.extend(self.rooms.get(1).filter(|g| near(g.spot.pos)).map(|g| g.spot.solid(0.0, crate::mine::CART, vec2(0.62, 0.95), g.spot.pos.y - 0.5, g.spot.pos.y + 1.05, false)));
        self.solids.extend(self.gelato.iter().filter(|q| near(q.pos)).map(|q| q.solid()));
        self.solids.extend(self.cherry.iter().filter(|q| near(q.pos)).map(|q| q.solid()));
        self.solids.extend(self.timber.iter().filter(|s| s.mid.distance(center) < 75.0));
        self.solids.extend(self.surf.iter().filter(|q| near(q.spot.pos)).flat_map(|q| q.solids()));
        self.solids.extend(self.rodeo.iter().filter(|q| near(q.spot.pos)).flat_map(|q| q.solids()));
        self.solids.extend(self.range.iter().filter(|q| near(q.spot.pos)).flat_map(|q| q.solids()));
        self.solids.extend(self.booth.iter().filter(|q| near(q.spot.pos)).flat_map(|q| q.solids()));
        self.solids.extend(self.ledges.iter().filter(|q| near(q.stump)).map(|q| q.solid()));
        self.solids.extend(self.jukes.iter().filter(|(p, _)| near(*p)).map(|(p, yaw)| Solid {
            mid: flat(*p),
            axis: vec2(yaw.cos(), -yaw.sin()),
            half: vec2(0.46, 0.31),
            low: p.y - 0.5,
            top: p.y + 1.42,
            metal: false,
            roof: false,
        }));
        self.solids.extend(self.tower.iter().filter(|t| near(t.pos)).flat_map(tower_solids));
        self.solids.extend(self.park.solids().filter(|s| s.mid.distance(center) < 75.0));
        self.solids.extend(self.stall.iter().filter(|s| near(s.spot)).map(|s| s.solid()));
        self.solids.extend(self.forest.iter().filter(|f| crate::canopy::distance(&f.spot, center) < 75.0).flat_map(|f| f.solids()));
        self.solids.extend(self.vehicles.iter().enumerate().filter(|(i, v)| near(v.pos) && self.driven != Some(*i)).map(|(_, v)| v.solid()));
    }

    /// Höchste Fläche unter den Füßen: Kiste, Mauer, Wagendach oder Brücke.
    pub fn support(&self, p: Vec3) -> Option<f32> {
        let on = |top: f32| p.y > top - 0.35;
        let crates = self
            .crates
            .iter()
            .filter(|c| (c.pos.x - p.x).abs() < HALF + 0.2 && (c.pos.z - p.z).abs() < HALF + 0.2)
            .map(|c| c.pos.y + SIZE);
        let solids = self.solids.iter().filter(|s| s.covers(flat(p), 0.12)).map(|s| s.top);
        crates.chain(solids).chain(self.deck(p, 0.1)).filter(|y| on(*y)).max_by(f32::total_cmp)
    }

    /// Stehende Mauer vor `p`, auch wenn dort schon ein Loch klafft.
    pub fn wall_ahead(&self, p: Vec3, face: Vec2, reach: f32) -> Option<(usize, Vec3)> {
        let near = self.walls.iter().enumerate().filter(|(_, q)| q.weak && q.pos.distance(p) < 4.0);
        near.filter_map(|(i, q)| {
            let s = q.solid()?;
            let d = (0..=(reach / 0.1) as i32).map(|k| k as f32 * 0.1).find(|l| s.covers(flat(p) + face * *l, 0.0) && p.y < s.top - 0.3)?;
            Some((d, i, vec3(p.x + face.x * d, p.y + 0.9, p.z + face.y * d)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i, at)| (i, at))
    }

    /// Höhe des Dachnetzes, wenn ein Fußballtor über oder unter `p` steht.
    pub fn net_above(&self, p: Vec3) -> Option<f32> {
        use crate::sports::{GOAL_DEEP, GOAL_HALF, GOAL_HIGH};
        self.goals.iter().find_map(|s| {
            let d = flat(p) - s.target();
            let (x, z) = (d.dot(vec2(-s.dir.y, s.dir.x)), d.dot(s.dir));
            (x.abs() < GOAL_HALF + 0.1 && (-0.1..GOAL_DEEP + 0.1).contains(&z)).then_some(s.h + GOAL_HIGH)
        })
    }

    /// Lauffläche unter `p`: Brücke, Steg, Minigolfbahn, Dachnetz und Ähnliches.
    pub fn deck(&self, p: Vec3, extra: f32) -> Option<f32> {
        self.bridges.iter().filter_map(|b| b.top(flat(p), extra)).chain(self.forest.as_ref().and_then(|f| f.top(p, extra))).chain(self.park.top(p)).chain(self.frozen(p)).chain(self.spire.as_ref().and_then(|s| s.top(p))).chain(self.vine.as_ref().and_then(|v| v.top(p))).chain(self.golf.iter().filter_map(|s| s.felt(flat(p)))).chain(self.canal.as_ref().and_then(|c| c.cover(flat(p))).map(|q| q.0)).chain(self.rodeo.as_ref().and_then(|q| q.top(p))).chain(self.net_above(p).filter(|y| p.y > y - 0.3)).find(|y| p.y > y - 0.45)
    }

    /// Schießt eine Farbkugel ab.
    pub fn shoot(&mut self, pos: Vec3, dir: Vec3, color: usize, size: f32) {
        if self.pellets.len() < 60 {
            self.pellets.push(Pellet { pos, vel: dir * 42.0 * size.sqrt(), color: color % COLORS, life: 2.5, fill: Fill::Paint, size });
        }
    }

    pub fn update_pellets(&mut self, w: &World, dt: f32) {
        let mut pellets = std::mem::take(&mut self.pellets);
        pellets.retain_mut(|p| {
            p.life -= dt;
            // Fliegt zunächst gerade, dann im Bogen
            if p.fill != Fill::Paint || p.life < 2.1 {
                p.vel.y -= G * dt;
            }
            let to = p.pos + p.vel * dt;
            if let Some(at) = self.stall.as_mut().and_then(|q| q.knock(p.pos, to, p.vel, 0.05, false)) {
                self.hits.extend([(at, Hit::Tin), (at, p.fill.hit())]);
                return false;
            }
            if p.fill != Fill::Paint && let Some(c) = self.cows.iter_mut().find(|c| (to - c.pos - Vec3::Y * 1.1).length() < 0.8) {
                c.flee();
                self.hits.extend([(to, Hit::Cow), (to, p.fill.hit())]);
                return false;
            }
            if let Some(c) = self.trace(w, p.pos, to, None) {
                if c.on == On::Ground && c.at.y < w.water(c.at.x, c.at.z) {
                    return false;
                }
                if p.fill == Fill::Water {
                    self.hits.push((c.at, Hit::Splash));
                    self.splashes.push(c.at);
                    return false;
                }
                let k = hash((c.at.x * 90.0) as i32, (c.at.z * 90.0) as i32, 5);
                let size = match c.on {
                    On::Ball(i) => self.balls[i].r * 0.62,
                    On::Duck(_) => 0.12,
                    _ => 0.17 + 0.10 * unit(k),
                };
                let art = p.color + COLORS * (k as usize >> 8 & 1);
                debug_assert!(art < SPLATS);
                let (art, size) = if p.fill == Fill::Mud { (MUD + (k as usize >> 8 & 1), size * 1.5) } else { (art, size) };
                self.stamp(w, &c, -c.n, Vec2::splat(size * p.size), art, 3);
                self.hits.push((c.at, p.fill.hit()));
                // Leichtes bekommt einen kleinen Stoß
                if let On::Ball(i) = c.on {
                    self.balls[i].vel += (p.vel * 0.05 + Vec3::Y * 0.6) * p.size;
                    self.balls[i].from = flat(self.balls[i].pos);
                }
                return false;
            }
            if to.y < w.water(to.x, to.z) && p.pos.y >= w.water(to.x, to.z) {
                self.hits.push((vec3(to.x, w.water(to.x, to.z), to.z), Hit::Water));
                return false;
            }
            p.pos = to;
            p.life > 0.0
        });
        self.pellets = pellets;
    }

    /// Bruchstück, das von `from` wegfliegt.
    pub fn shatter(&mut self, pos: Vec3, half: Vec3, rot: Quat, from: Vec3, wood: bool) {
        if self.debris.len() >= 140 {
            self.debris.remove(0);
        }
        let k = hash((pos.x * 70.0) as i32, (pos.z * 70.0) as i32, (pos.y * 70.0) as u32);
        let d = (pos - from).normalize_or(Vec3::Y);
        let jolt = vec3(unit(k) - 0.5, 0.3 + unit(k >> 4), unit(k >> 8) - 0.5);
        self.debris.push(Debris { pos, half, rot, wood, life: 5.0 + 2.0 * unit(k >> 6), vel: d * 1.8 + jolt * 2.0, spin: jolt * 7.0 });
    }

    pub fn update_debris(&mut self, w: &World, dt: f32) {
        for d in &mut self.debris {
            d.life -= dt;
            if d.vel == Vec3::ZERO {
                continue;
            }
            d.vel.y -= G * dt;
            d.pos += d.vel * dt;
            d.rot = (Quat::from_scaled_axis(d.spin * dt) * d.rot).normalize();
            let r = d.half.min_element() * 1.2;
            let h = w.floor(d.pos).0;
            if d.pos.y < h + r {
                d.pos.y = h + r;
                d.vel = vec3(d.vel.x * 0.5, -d.vel.y * 0.25, d.vel.z * 0.5);
                d.spin *= 0.4;
                if d.vel.length() < 0.7 {
                    d.vel = Vec3::ZERO;
                }
            }
        }
        self.debris.retain(|d| d.life > 0.0);
    }

    pub fn fell(&mut self, tree: Prop, dir: Vec2) {
        self.falling.push(Falling { tree, dir, angle: 0.02, spin: 0.3, rest: REST, searched: false });
    }

    /// Lässt Bäume kippen; liefert, wo gerade einer aufschlägt.
    pub fn update_falling(&mut self, w: &World, dt: f32) -> Option<Vec3> {
        let mut crash = None;
        for f in &mut self.falling {
            let p = f.tree.pos;
            let tip = flat(p) + f.dir * 3.0;
            // Der Boden in Fallrichtung bestimmt, wann der Stamm aufliegt
            let rise = ((w.height(tip.x, tip.y) - p.y) / 3.0).clamp(-0.5, 1.0).atan();
            let flat_angle = std::f32::consts::FRAC_PI_2 - rise - 0.06;
            if f.angle < flat_angle {
                f.spin += 5.5 * f.angle.sin().max(0.05) * dt;
                f.angle += f.spin * dt;
                if f.angle >= flat_angle {
                    f.angle = flat_angle;
                    for k in 0..3 {
                        let q = flat(p) + f.dir * (1.2 + k as f32 * 0.9) + vec2(f.dir.y, -f.dir.x) * (k as f32 - 1.0) * 0.5;
                        self.logs.push(vec3(q.x, w.height(q.x, q.y).max(w.water(q.x, q.y) - 0.05), q.y));
                    }
                    // Jeder zweite Baum lässt auch einen brauchbaren Stock liegen
                    if hash((p.x * 10.0) as i32, (p.z * 10.0) as i32, 61).is_multiple_of(2) {
                        let q = flat(p) - f.dir * 0.9 + vec2(f.dir.y, -f.dir.x) * 0.9;
                        self.sticks.push(vec3(q.x, w.height(q.x, q.y).max(w.water(q.x, q.y) - 0.05), q.y));
                    }
                    crash = Some(vec3(tip.x, w.height(tip.x, tip.y), tip.y));
                }
            } else {
                f.rest -= dt;
            }
        }
        self.falling.retain(|f| f.rest > 0.0);
        crash
    }

    /// Ein Spatenstich bei `at`; liefert die Mitte des Lochs, wenn es gerade fertig wurde.
    /// `size`: Größe der Schaufel, 1 ist normal
    pub fn dig(&mut self, at: Vec3, size: f32) -> Option<Vec3> {
        if let Some(h) = self.holes.iter_mut().find(|h| h.pos.distance(at) < 0.9 * size && (h.size - size).abs() < 0.4) {
            h.depth += 1;
            return (h.depth == DIGS).then_some(h.pos);
        }
        if self.holes.len() >= 80 {
            self.holes.remove(0);
        }
        self.holes.push(Hole { pos: at, depth: 1, size });
        None
    }

    /// Schwimmende Enten treiben gemächlich umher, meiden das Ufer und weichen der Figur aus.
    pub fn update_ducks(&mut self, w: &World, player: Vec3, dt: f32) {
        self.fly_ducks(w, dt);
        for d in self.ducks.iter_mut().filter(|d| d.fly.is_none()) {
            d.t += dt;
            if !d.afloat || d.pos.distance(player) > ACTIVE {
                continue;
            }
            let p = flat(d.pos);
            let level = w.water(p.x, p.y);
            let mut want = Vec2::from_angle((d.t * 0.23).sin() * 2.4 + d.t * 0.05) * 0.35;
            // Zum tieferen Wasser hin, sobald es flach wird
            let depth = level - w.height(p.x, p.y);
            if depth < 0.7 {
                want -= w.slope(p.x, p.y, 0.6).normalize_or_zero() * (0.7 - depth) * 1.6;
            }
            let away = p - flat(player);
            if player.y < level && away.length() < 1.1 {
                want += away.normalize_or(Vec2::X) * 1.6;
            }
            d.vel += (want - d.vel) * (1.6 * dt).min(1.0);
            let q = p + d.vel * dt;
            if w.height(q.x, q.y) < level - 0.12 {
                d.pos.x = q.x;
                d.pos.z = q.y;
            } else {
                d.vel = -w.slope(p.x, p.y, 0.6).normalize_or(-d.vel) * 0.5;
            }
            d.pos.y = level + 0.02 * (d.t * 2.6).sin();
            let ground = w.height(d.pos.x, d.pos.z);
            if ground > level - 0.03 {
                // Der See ist fort, die Ente sitzt auf dem Trockenen
                (d.pos.y, d.afloat) = (ground, false);
            }
            if d.vel.length() > 0.05 {
                let turn = Vec2::from_angle(d.yaw).angle_between(vec2(d.vel.y, d.vel.x));
                d.yaw += turn * (2.5 * dt).min(1.0);
            }
        }
    }

    /// Geworfene Enten: fliegen im Bogen, prallen von Wänden ab, landen oder platschen.
    fn fly_ducks(&mut self, w: &World, dt: f32) {
        if self.ducks.iter().all(|d| d.fly.is_none()) {
            return;
        }
        // Während der Suche nach Treffern zählen die Enten selbst nicht mit
        let mut ducks = std::mem::take(&mut self.ducks);
        for d in &mut ducks {
            let Some(mut v) = d.fly else { continue };
            d.t += dt;
            d.yaw += 9.0 * dt;
            v.y -= G * dt;
            let to = d.pos + v * dt;
            let mid = Vec3::Y * 0.18;
            let ahead = v.normalize_or(Vec3::Y) * 0.22;
            if let Some(c) = self.trace(w, d.pos + mid, to + mid + ahead, None).filter(|c| c.n.y < 0.55) {
                if matches!(c.on, On::Wall(_) | On::Build | On::Ground) {
                    self.thump = Some(c.at);
                }
                v = (v - c.n * v.dot(c.n) * 1.45) * 0.55;
                d.pos += c.n * 0.03;
            } else {
                d.pos = to;
            }
            let h = w.height(d.pos.x, d.pos.z);
            if h < w.water(d.pos.x, d.pos.z) - 0.15 && d.pos.y <= w.water(d.pos.x, d.pos.z) {
                d.pos.y = w.water(d.pos.x, d.pos.z);
                d.afloat = true;
                d.vel = flat(v) * 0.4;
                self.hits.push((d.pos, Hit::Water));
                d.fly = None;
                continue;
            }
            if d.pos.y <= h {
                d.pos.y = h;
                let n = w.normal(d.pos.x, d.pos.z);
                v = (v - n * v.dot(n).min(0.0) * 1.4) * 0.55;
                if v.length() < 1.2 {
                    d.fly = None;
                    continue;
                }
            }
            d.fly = Some(v);
        }
        self.ducks = ducks;
    }

    pub fn toss(&mut self, pos: Vec3, vel: Vec3, size: f32) {
        if self.stones.len() >= 40 {
            self.stones.remove(0);
        }
        self.stones.push(Stone { pos, vel, life: 10.0, skips: 0, sling: false, size });
    }

    pub fn update_stones(&mut self, w: &World, dt: f32) {
        for c in &mut self.coins {
            c.t += dt;
        }
        self.coins.retain(|c| c.t < 1.4);
        let mut stones = std::mem::take(&mut self.stones);
        for s in &mut stones {
            self.step_stone(s, w, dt);
        }
        stones.retain(|s| s.life > 0.0);
        self.stones = stones;
    }

    fn step_stone(&mut self, s: &mut Stone, w: &World, dt: f32) {
        s.life -= dt;
        if s.vel == Vec3::ZERO {
            return;
        }
        let above = s.pos.y > w.water(s.pos.x, s.pos.z);
        s.vel.y -= G * dt;
        let from = s.pos;
        s.pos += s.vel * dt;
        if let Some(at) = self.stall.as_mut().and_then(|q| q.knock(from, s.pos, s.vel, STONE_R, s.sling)) {
            self.hits.push((at, Hit::Tin));
            s.vel *= 0.5;
        }
        let h = w.floor(s.pos).0;
        if above && s.pos.y <= w.water(s.pos.x, s.pos.z) && h < w.water(s.pos.x, s.pos.z) {
            self.hits.push((vec3(s.pos.x, w.water(s.pos.x, s.pos.z), s.pos.z), Hit::Water));
            // Flach und schnell genug: Der Stein hüpft weiter
            let speed = flat(s.vel).length();
            if speed > 5.0 && -s.vel.y < speed * 0.75 {
                s.skips += 1;
                s.pos.y = w.water(s.pos.x, s.pos.z) + 0.01;
                s.vel = vec3(s.vel.x * 0.8, (-s.vel.y * 0.55).max(1.6), s.vel.z * 0.8);
            } else {
                s.life = 0.0;
            }
            return;
        }
        // Bälle bekommen einen Stoß
        for b in self.balls.iter_mut().filter(|b| !b.held) {
            let d = b.pos - s.pos;
            if d.length() < b.r + STONE_R + 0.12 {
                let mass = match b.kind { Kind::Golf => 0.75, Kind::Soccer => 0.5, Kind::Basket => 0.4 };
                b.vel += vec3(s.vel.x, s.vel.y.abs() * 0.4 + 1.5, s.vel.z) * mass * s.size;
                b.from = flat(b.pos);
                self.hits.push((s.pos, Hit::Ball));
                // Der Stein prallt ab, damit er den Ball nicht noch einmal trifft
                s.vel = vec3(-s.vel.x * 0.2, 2.0, -s.vel.z * 0.2);
                s.pos -= d.normalize_or_zero() * 0.1;
                return;
            }
        }
        let inside = |c: &Crate| {
            let q = s.pos - c.pos;
            q.x.abs() < HALF + STONE_R && q.z.abs() < HALF + STONE_R && (0.0..SIZE + STONE_R).contains(&q.y)
        };
        if let Some(i) = self.crates.iter().position(inside) {
            self.hits.push((s.pos, Hit::Wood));
            let q = s.pos - self.crates[i].pos;
            if q.y > SIZE - 0.12 && s.vel.y < 0.0 {
                s.pos.y = self.crates[i].pos.y + SIZE + STONE_R;
                s.vel = if s.vel.length() < 2.0 { Vec3::ZERO } else { vec3(s.vel.x * 0.5, -s.vel.y * 0.3, s.vel.z * 0.5) };
            } else {
                // Seitentreffer schubst die Kiste ein Stück
                self.push(i, flat(s.vel).clamp_length_max(12.0) * 0.012, w);
                s.pos -= s.vel * dt * 2.0;
                s.vel = vec3(-s.vel.x * 0.25, s.vel.y * 0.3, -s.vel.z * 0.25);
            }
            return;
        }
        for q in &self.solids {
            if let Some(n) = q.push(&mut s.pos, STONE_R) {
                self.hits.push((s.pos, if q.metal { Hit::Metal } else { Hit::Stone }));
                let v = flat(s.vel);
                let v = (v - n * 2.0 * v.dot(n).min(0.0)) * 0.3;
                s.vel = vec3(v.x, s.vel.y * 0.5, v.y);
            }
        }
        if w.push_out(&mut s.pos, STONE_R) {
            let foot = vec3(s.pos.x, h, s.pos.z);
            let tree = w.tree_near(foot, flat(s.vel).normalize_or(Vec2::X)).is_some();
            self.hits.push((s.pos, if tree { Hit::Tree } else { Hit::Wood }));
            s.vel = vec3(-s.vel.x * 0.3, s.vel.y * 0.5, -s.vel.z * 0.3);
        }
        let h = w.height(s.pos.x, s.pos.z);
        if s.pos.y < h + STONE_R {
            s.pos.y = h + STONE_R;
            let n = w.normal(s.pos.x, s.pos.z);
            let vn = s.vel.dot(n);
            if vn < -3.0 {
                self.hits.push((s.pos, Hit::Ground));
            }
            s.vel -= n * vn.min(0.0) * 1.3;
            s.vel *= if vn < -2.0 { 0.6 } else { (-6.0 * dt).exp() };
            if s.vel.length() < 0.6 {
                s.vel = Vec3::ZERO;
            }
        }
    }

    pub fn ball(&self, id: u32) -> Option<&Ball> {
        self.balls.iter().find(|b| b.id == id)
    }
    pub fn ball_mut(&mut self, id: u32) -> Option<&mut Ball> {
        self.balls.iter_mut().find(|b| b.id == id)
    }

    pub fn add(&mut self, s: Spawn) {
        match s {
            Spawn::Ball(p, kind) => {
                let r = match kind { Kind::Soccer => 0.24, Kind::Golf => 0.10, Kind::Basket => 0.21 };
                self.next_id += 1;
                self.balls.push(Ball {
                    id: self.next_id,
                    pos: p + Vec3::Y * r,
                    vel: Vec3::ZERO,
                    r,
                    rot: Quat::from_rotation_y(p.x + p.z),
                    kind,
                    cooldown: 0.0,
                    held: false,
                    last: p,
                    from: flat(p),
                    scored: false,
                    in_net: false,
                    reset: 0.0,
                    paint: Vec::new(),
                });
            }
            Spawn::Cow(p) => self.cows.push(crate::cow::Cow::new(p)),
            Spawn::Hen(p, seed, mother) => self.hens.push(crate::hen::Hen::new(p, seed, mother)),
            Spawn::Mud(p) => self.puddles.push(p),
            Spawn::Fungus(pos, kind) => self.fungi.push(crate::fungus::Fungus { pos, kind, gone: 0.0 }),
            Spawn::Duck(p) => self.ducks.push(Duck::new(p, p.x * 7.0)),
            Spawn::Wall(p, yaw, half, high, weak, seed) => {
                self.walls.push(Wall::new(p, yaw, half, high, weak, seed));
                self.refresh();
            }
            Spawn::Wreck(p, yaw, normal, seed) => {
                self.wrecks.push(Wreck::new(p, yaw, normal, seed));
                self.refresh();
            }
            Spawn::Target(n) => {
                if let Some((i, q)) = self.walls.iter().enumerate().next_back() {
                    self.targets.push(crate::archery::Target::on(q.pos, n, q.high, i));
                }
            }
            Spawn::Gun(p) => self.guns.push(p),
            Spawn::Bridge(a, b) => self.bridges.push(Bridge::new(a, b)),
            Spawn::Crate(p) => {
                if self.crates.iter().all(|c| !overlaps(c.pos, p)) {
                    // Unter manchen Kisten, die am Boden stehen, ist etwas versteckt
                    let low = self.crates.iter().all(|c| flat(c.pos).distance(flat(p)) > SIZE);
                    if low && crate::world::hash((p.x * 8.0) as i32, (p.z * 8.0) as i32, 191).is_multiple_of(3) {
                        self.caches.push(Cache { pos: p, open: false });
                    }
                    self.crates.push(Crate { pos: p, vy: 0.0, up: Vec3::Y, phase: p.x + p.z, paint: Vec::new(), hits: 0 });
                }
            }
        }
    }

    pub fn update(&mut self, w: &World, center: Vec3, time: f32, dt: f32) {
        self.solids.truncate(self.fixed);
        self.goals = w.sites_near(flat(center), 40.0).into_iter().filter(|s| s.kind == Kind::Soccer).collect();
        self.gather(flat(center));
        self.fixed = self.solids.len();
        let cows = self.cows.iter().enumerate().filter(|(i, c)| self.ridden != Some(*i) && c.held <= 0.0 && (c.pos - center).length() < 75.0);
        self.solids.extend(cows.map(|(_, c)| c.solid()));
        let near = |p: Vec3| (p.x - center.x).abs().max((p.z - center.z).abs()) < ACTIVE;
        for i in 0..self.crates.len() {
            if near(self.crates[i].pos) {
                self.step_crate(i, w, time, dt);
            }
        }
        for c in self.caches.iter_mut().filter(|c| !c.open && near(c.pos)) {
            if self.crates.iter().all(|q| (q.pos.x - c.pos.x).abs() > 0.8 || (q.pos.z - c.pos.z).abs() > 0.8) {
                c.open = true;
                c.pos.y = w.height(c.pos.x, c.pos.z);
                self.holes.push(Hole { pos: c.pos, depth: DIGS, size: 1.0 });
                self.bared = Some(c.pos);
            }
        }
        let (crates, solids, bridges) = (&self.crates, &self.solids, &self.bridges);
        for b in self.balls.iter_mut().filter(|b| (near(b.pos) || b.vel != Vec3::ZERO) && !b.held) {
            step_ball(b, w, crates, solids, bridges, time, dt);
        }
        // Was in einer Schlucht verschwindet, ist weg.
        let kept = |p: Vec3| w.sample(p.x, p.z).1 - p.y < 11.0;
        self.balls.retain(|b| (!near(b.pos) && b.vel == Vec3::ZERO) || kept(b.pos));
        self.crates.retain(|c| !near(c.pos) || kept(c.pos));
    }

    fn step_crate(&mut self, i: usize, w: &World, time: f32, dt: f32) {
        let mut p = self.crates[i].pos;
        let mut up = Vec3::Y;
        let mut floor = w.height(p.x, p.z);
        let g = w.slope(p.x, p.z, HALF);
        if floor < w.water(p.x, p.z) - DRAFT {
            floor = w.water(p.x, p.z) - DRAFT + 0.05 * (time * 1.7 + self.crates[i].phase).sin();
            up = vec3(0.05 * (time * 1.3 + self.crates[i].phase).sin(), 1.0, 0.05 * (time * 1.1).cos());
        } else if p.y < floor + 0.1 {
            up = vec3(-g.x, 1.0, -g.y);
            if g.length() > STEEP {
                // Auf der Klippe oder am Schluchtrand rutscht die Kiste ab.
                let d = -g.normalize() * 3.0 * dt;
                let q = vec3(p.x + d.x, p.y, p.z + d.y);
                if !self.blocked(i, q) {
                    p = q;
                    floor = w.height(p.x, p.z);
                }
            }
        }
        for (j, o) in self.crates.iter().enumerate() {
            let beside = (o.pos.x - p.x).abs() < SIZE - 0.02 && (o.pos.z - p.z).abs() < SIZE - 0.02;
            if j != i && beside && o.pos.y < p.y - 0.5 {
                floor = floor.max(o.pos.y + SIZE);
                up = Vec3::Y;
            }
        }
        if let Some(y) = self.deck(p, 0.0) {
            floor = floor.max(y);
        }
        let c = &mut self.crates[i];
        c.vy -= G * dt;
        p.y += c.vy * dt;
        if p.y <= floor {
            p.y += (floor - p.y).min(4.0 * dt).max((floor - p.y) * 0.3);
            c.vy = 0.0;
        } else if p.y - floor < 0.12 && c.vy > -1.5 {
            p.y = floor; // bergab am Boden bleiben
            c.vy = 0.0;
        }
        c.pos = p;
        c.up = c.up.lerp(up.normalize(), (10.0 * dt).min(1.0)).normalize();
    }

    fn blocked(&self, i: usize, p: Vec3) -> bool {
        self.crates.iter().enumerate().any(|(j, o)| j != i && overlaps(o.pos, p))
    }

    /// Versucht Kiste `i` um `d` zu schieben; liefert, ob es ging.
    pub fn push(&mut self, i: usize, d: Vec2, w: &World) -> bool {
        let p = self.crates[i].pos;
        let mut q = vec3(p.x + d.x, p.y, p.z + d.y);
        let n = d.normalize_or_zero();
        let ahead = w.height(q.x + n.x * HALF, q.z + n.y * HALF);
        let rise = ahead - w.height(p.x, p.z).max(p.y);
        let walled = self.solids.iter().any(|s| s.nearest(flat(q)).distance(flat(q)) < HALF && q.y < s.top - 0.3 && q.y + SIZE > s.low);
        if walled || rise > 0.75 || self.blocked(i, q) || w.keep_out(&mut q, HALF) {
            return false;
        }
        self.crates[i].pos = q;
        true
    }
}

pub fn step_ball(b: &mut Ball, w: &World, crates: &[Crate], solids: &[Solid], bridges: &[Bridge], clock: f32, dt: f32) {
    // Liegt er auf einer Minigolfbahn, zählt der Filz statt des Rasens
    let course = if b.kind == Kind::Golf { w.golf().find(|s| s.center.distance(flat(b.pos)) < crate::world::SITE_R) } else { None };
    let floor = |p: Vec3| course.and_then(|s| s.felt(flat(p)));
    b.cooldown -= dt;
    b.last = b.pos;
    let ground = floor(b.pos).unwrap_or_else(|| w.floor(b.pos).0);
    // Ruhende Bälle kosten nichts.
    if b.vel == Vec3::ZERO && (b.pos.y - b.r - ground).abs() < 0.02 {
        return;
    }
    b.vel.y -= G * dt;
    let depth = w.water(b.pos.x, b.pos.z) - (b.pos.y - b.r * 0.4);
    if depth > 0.0 && ground < w.water(b.pos.x, b.pos.z) {
        b.vel.y += (G + depth.min(0.6) * 40.0) * dt;
        b.vel *= vec3((-0.9 * dt).exp(), (-5.0 * dt).exp(), (-0.9 * dt).exp());
    }
    b.pos += b.vel * dt;
    if let Some(s) = course {
        s.cushion(b, clock);
    }
    let felt = floor(b.pos);
    let h = felt.unwrap_or_else(|| w.floor(b.pos).0);
    let n = course.filter(|_| felt.is_some()).map_or_else(|| w.floor(b.pos).1, |s| s.felt_normal(flat(b.pos)));
    // Abstand zur Oberfläche entlang der Normalen
    let gap = (b.pos.y - h) * n.y - b.r;
    if gap < 0.0 {
        b.pos -= n * gap;
        b.pos.y = b.pos.y.max(floor(b.pos).unwrap_or_else(|| w.floor(b.pos).0) + b.r * 0.5);
        // Harter Aufprall: Das Gras schluckt beim Golfball viel Vorwärtstempo
        let vn = b.vel.dot(n);
        if b.kind == Kind::Golf && vn < -2.0 {
            b.vel = n * vn + (b.vel - n * vn) * 0.42;
        }
        bounce(b, n, match b.kind { Kind::Soccer => 0.5, Kind::Golf => 0.30, Kind::Basket => 0.72 });
        if b.kind == Kind::Golf {
            let l = b.vel.length();
            b.vel *= (l - ROLL * dt).max(0.0) / l.max(1e-5);
        } else {
            b.vel *= (-0.55 * dt).exp();
        }
        // Auch an sanften Hängen kommt der Golfball im Gras zur Ruhe
        let calm = if felt.is_some() { 0.996 } else if b.kind == Kind::Golf { 0.965 } else { 0.99 };
        if b.vel.length() < 0.25 && n.y > calm {
            b.vel = Vec3::ZERO;
        }
        let axis = n.cross(b.vel);
        if axis.length() > 0.01 {
            b.rot = (Quat::from_axis_angle(axis.normalize(), b.vel.length() / b.r * dt) * b.rot).normalize();
        }
    }
    if let Some(y) = bridges.iter().filter_map(|q| q.top(flat(b.pos), 0.0)).find(|y| b.pos.y > y - 0.4 && b.pos.y < y + b.r) {
        b.pos.y = y + b.r;
        bounce(b, Vec3::Y, 0.4);
        b.vel *= (-0.6 * dt).exp();
    }
    for s in solids {
        if let Some(n) = s.push(&mut b.pos, b.r) {
            bounce(b, vec3(n.x, 0.0, n.y), 0.5);
        }
    }
    if w.push_out(&mut b.pos, b.r) {
        b.vel.x *= -0.5;
        b.vel.z *= -0.5;
    }
    for c in crates {
        let near = b.pos.clamp(c.pos - vec3(HALF, 0.0, HALF), c.pos + vec3(HALF, SIZE, HALF));
        let d = b.pos - near;
        let l = d.length();
        if l < b.r && l > 1e-4 {
            b.pos = near + d / l * b.r;
            bounce(b, d / l, 0.6);
        }
    }
}

pub fn bounce(b: &mut Ball, n: Vec3, e: f32) {
    let vn = b.vel.dot(n);
    if vn < 0.0 {
        b.vel -= n * vn * if vn < -1.2 { 1.0 + e } else { 1.0 };
    }
}

pub fn flat(v: Vec3) -> Vec2 {
    vec2(v.x, v.z)
}
