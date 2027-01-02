//! Spielzustand ohne Grafik und Eingabegeräte, dadurch vollständig testbar.

use crate::drive::{Bump, Garage, Ride, Vehicle, yaw_of};
use crate::fireworks::Fireworks;
use crate::models;
use crate::player::{Input, Player, RUN, State};
use crate::sports::{Noise, Sports};
use crate::things::{Hit, Kind, Things, flat};
use crate::world::{WATER, World, hash, unit};
use macroquad::math::{Vec2, Vec3, vec2, vec3};

pub const DT: f32 = 1.0 / 120.0;
/// Sichtweite in Chunks.
pub const VIEW: i32 = 4;

/// Rohe Steuerung: Bewegung und Kamera relativ zum Bild, y nach unten positiv.
#[derive(Clone, Copy, Default)]
pub struct Pad {
    pub mv: Vec2,
    pub look: Vec2,
    pub run: bool,
    pub jump: bool,
    pub jump_held: bool,
    pub dive: bool,
    pub act: bool,
    pub toss: bool,
    pub dig: bool,
    pub shoot: bool,
    pub cycle: i32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Bits {
    Dust,
    Drop,
    Leaf,
    Wood,
    Party,
    Dirt,
    Gold,
    Spark,
    Stone,
    Bubble,
    Smoke,
    Flame,
    /// Tinte und schwarzer Rauch unter Wasser
    Ink,
    /// Meeresleuchten
    Glim,
}

pub const FLAME_LIFE: f32 = 0.62;

pub struct Bit {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub kind: Bits,
}

pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub focus: Vec3,
    pub eye: Vec3,
    pub fov: f32,
    idle: f32,
    /// Neigung vor dem Feuerwerk, dorthin geht es danach zurück
    before: Option<f32>,
}

impl Camera {
    pub fn forward(&self) -> Vec2 {
        vec2(self.yaw.sin(), -self.yaw.cos())
    }
    pub fn right(&self) -> Vec2 {
        vec2(self.yaw.cos(), self.yaw.sin())
    }

    /// Hebt beim Feuerwerk den Blick zum Himmel, schaut beim Blümchenengel von oben, solange niemand selbst schaut.
    fn admire(&mut self, show: Option<f32>, dt: f32) {
        if self.idle < 1.2 {
            self.before = None;
        } else if let Some(want) = show {
            self.before.get_or_insert(self.pitch);
            self.pitch += (want - self.pitch) * (2.2 * dt).min(1.0);
        } else if let Some(b) = self.before {
            self.pitch += (b - self.pitch) * (2.2 * dt).min(1.0);
            if (b - self.pitch).abs() < 0.01 {
                self.before = None;
            }
        }
    }

    fn update(&mut self, w: &World, p: &Player, rooms: &[Option<&Garage>], hut: Option<&crate::canopy::Forest>, canvas: Option<(Vec3, Vec2)>, near: Option<f32>, pad: &Pad, dt: f32) {
        if let Some((at, d)) = canvas {
            // Beim Sprühen über die Schulter auf die Wand schauen
            let k = 1.0 - (-7.0 * dt).exp();
            let turn = d.x.atan2(-d.y) - 0.30 - self.yaw;
            self.yaw += ((turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * k;
            self.pitch += (0.10 - self.pitch) * k;
            self.dist += (2.9 - self.dist) * k;
            self.focus += (at - self.focus) * k;
            let f = self.forward();
            self.eye = self.focus - vec3(f.x * self.pitch.cos(), -self.pitch.sin(), f.y * self.pitch.cos()) * self.dist;
            self.eye.y = self.eye.y.max(w.height(self.eye.x, self.eye.z) + 0.35);
            return;
        }
        self.yaw += pad.look.x * 2.6 * dt;
        self.pitch = (self.pitch + pad.look.y * 1.8 * dt).clamp(-0.25, 1.25);
        self.idle = if pad.look.length() > 0.05 { 0.0 } else { self.idle + dt };
        let rolling = p.ride.is_some() || matches!(p.state, State::Slide | State::Lift | State::Zip | State::Tour);
        if rolling {
            // Hinter dem Fahrzeug bleiben, beim Zurücksetzen nicht herumschwenken
            if self.idle > 0.5 && p.speed() > 1.0 {
                let turn = p.face.x.atan2(-p.face.y) - self.yaw;
                let turn = (turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                self.yaw += turn * 3.2 * dt;
            }
        } else if self.idle > 0.8 && p.speed() > 0.5 {
            // Schwenkt beim Laufen sanft mit
            self.yaw += pad.mv.x * 0.75 * dt;
        }
        let chute = p.state == State::Chute;
        let target = p.pos + Vec3::Y * if matches!(p.gesture, crate::player::Gesture::Lotus(_)) { 0.8 } else if chute { 2.3 } else { 1.35 * p.size() + 1.1 * (1.0 - p.size()) * (p.state == State::Swim) as i32 as f32 };
        let mut target = target;
        if near.is_some() && !matches!(p.gesture, crate::player::Gesture::Lotus(_)) {
            // Über die Schulter, am Baumstamm vorbei
            let f = self.forward();
            target += vec3(-f.y, 0.0, f.x) * 0.9;
        }
        let k = |r: f32| 1.0 - (-r * dt).exp();
        self.focus.x += (target.x - self.focus.x) * k(14.0);
        self.focus.z += (target.z - self.focus.z) * k(14.0);
        self.focus.y += (target.y - self.focus.y) * k(7.0);

        // Tempo öffnet das Blickfeld, harte Landungen drücken die Kamera kurz nach unten
        let fast = ((p.speed() - 4.0) / (RUN - 4.0)).clamp(0.0, 1.0);
        self.fov += (0.92 + 0.17 * fast - self.fov) * k(3.5);
        self.focus.y += p.squash.min(0.0) * 3.0 * dt;

        let f = self.forward();
        let back = -vec3(f.x * self.pitch.cos(), -self.pitch.sin(), f.y * self.pitch.cos());
        // Kamera nicht durchs Gelände schieben
        let level = w.water(p.pos.x, p.pos.z);
        let deep = p.deep && self.focus.y < level - 0.45;
        let far = if let Some(l) = near { l } else if deep && matches!(p.tour, Some(crate::park::Tour::Sub(_))) { 6.4 } else if deep { 4.6 } else if chute { 10.0 } else if p.carpet || (p.magic(crate::fungus::Magic::Dragon) && p.state == State::Fly) { 8.6 } else if rolling { 7.8 } else { 6.6 * (0.10 + 0.90 * p.size()) };
        // Winzig darf die Kamera dicht über den Boden
        let gap = 0.05 + 0.30 * p.size();
        let mut free = far;
        for s in 4..=26 {
            let l = s as f32 * far / 26.0;
            let q = self.focus + back * l;
            if q.y < w.height(q.x, q.z) + gap - 0.05 || w.canal.as_ref().is_some_and(|c| c.rock(q)) || rooms.iter().flatten().any(|g| g.inside(q)) || hut.is_some_and(|f| f.blocks(self.focus, q)) || w.grove.as_ref().is_some_and(|f| f.blocks(self.focus, q)) || w.village.as_ref().is_some_and(|f| f.blocks(self.focus, q)) {
                free = l - 0.3 * p.size();
                break;
            }
        }
        self.dist += (free - self.dist) * k(if free < self.dist { 18.0 } else { 3.0 });
        self.eye = self.focus + back * self.dist;
        let floor = w.height(self.eye.x, self.eye.z).max(w.water(self.eye.x, self.eye.z)) + gap;
        self.eye.y = self.eye.y.max(floor);
        if deep {
            // Mit unter Wasser, zwischen Grund und Oberfläche
            let q = self.focus + back * self.dist;
            let ground = w.height(q.x, q.z) + 0.3;
            if ground < level - 0.35 {
                self.eye.y = q.y.min(level - 0.35).max(ground);
            }
        }
    }
}

pub struct Game {
    pub world: World,
    pub things: Things,
    pub player: Player,
    pub sports: Sports,
    pub cam: Camera,
    pub bits: Vec<Bit>,
    pub time: f32,
    /// Dunkelheit 0..1
    pub night: f32,
    pub fireworks: Fireworks,
    /// Kinderzimmer, und ob die Figur gerade darin ist
    pub den: crate::den::Den,
    pub home: bool,
    /// Auswahl der Figur vor dem Spiel; auch dann ist `home` gesetzt
    pub pick: Option<crate::pick::Pick>,
    /// Hauptseite; auch dann ist `home` gesetzt
    pub title: Option<crate::title::Title>,
    /// Begrüßung im Kinderzimmer statt der üblichen
    pub hello: Option<String>,
    /// In der Tauchhöhle; dann ist auch `home` gesetzt, denn die Welt ruht
    pub grotto: Option<crate::grotto::Grotto>,
    /// Im Labyrinth oder auf der Stollenbahn; auch dann ist `home` gesetzt
    pub mine: Option<crate::mine::Mine>,
    /// In der Edelsteinhöhle; auch dann ist `home` gesetzt
    pub geode: Option<crate::geode::Geode>,
    pub office: Option<crate::office::Office>,
    pub garage: Option<crate::sub::Garage>,
    pub glow: Option<crate::glow::Glow>,
    pub moon: Option<crate::moon::Moon>,
    pub nest: Option<crate::ants::Nest>,
    /// Weißes Licht beim Wechsel (1 bis 0)
    pub fade: f32,
    /// So lange leuchtet das gesprühte X schon
    portal: f32,
    pub tick: i32,
}

impl Game {
    pub fn new(seed: u32) -> Self {
        let mut world = World::new(seed);
        world.ensure(0.0, 0.0, 2, usize::MAX);
        let player = Player::new(&world);
        let focus = player.pos + Vec3::Y * 1.35;
        let cam = Camera { yaw: 0.0, pitch: 0.32, dist: 6.0, focus, eye: focus, fov: 0.92, idle: 0.0, before: None };
        let mut g = Game { world, things: Things::default(), player, sports: Sports::default(), cam, bits: Vec::new(), time: 0.0, night: 0.0, fireworks: Fireworks::default(), den: Default::default(), home: false, pick: None, title: None, hello: None, grotto: None, mine: None, geode: None, office: None, garage: None, glow: None, moon: None, nest: None, fade: 0.0, portal: 0.0, tick: 0 };
        let q = *g.world.places();
        let c = q.garage.place(0.0, 3.5);
        g.things.vehicles.push(Vehicle::new(Ride::Buggy, vec3(c.x, q.garage.pos.y, c.y), yaw_of(-q.garage.dir)));
        g.things.vehicles.push(Vehicle::new(Ride::Boat, q.boat.pos, yaw_of(q.boat.dir)));
        g.things.builds.push((models::garage(q.garage.top - q.garage.pos.y), q.garage.frame(), 15.0));
        let mut frame = q.tower.frame();
        frame.w_axis.y = WATER;
        g.things.builds.push((models::tower(), frame, 12.0));
        g.things.garage = Some(Garage { spot: q.garage, t: 0.0, open: false });
        g.things.tower = Some(q.tower);
        // Höhle mit der alten Spielekonsole
        g.things.builds.push((models::cave(q.cave.top - q.cave.pos.y, true), q.cave.frame(), 15.0));
        g.things.cave = Some(Garage { spot: q.cave, t: 1.0, open: true });
        // Wasserfall mit Kammer und die Zwergenmine
        g.things.builds.push((crate::mine::falls_model(q.falls.top - q.falls.pos.y, crate::mine::hollow(seed)), q.falls.frame(), 15.0));
        g.things.builds.push((crate::mine::mine_model(q.mine.top - q.mine.pos.y), q.mine.frame(), 15.0));
        g.things.rooms = [q.falls, q.mine].map(|spot| Garage { spot, t: 1.0, open: true }).into();
        // Eine Jukebox am Start, eine in der Garage
        let j = crate::world::JUKEBOX;
        g.things.jukes.push((vec3(j.x, g.world.height(j.x, j.y), j.y), yaw_of(vec2(0.5, 1.5) - j)));
        let c = q.garage.place(-1.4, 5.95);
        g.things.jukes.push((vec3(c.x, q.garage.pos.y, c.y), yaw_of(-q.garage.dir)));
        // Am Start liegt gleich etwas zum Ausprobieren.
        for (x, z, ball) in [(0.6, -5.0, true), (-3.0, -7.0, false), (3.5, -6.0, false)] {
            let p = vec3(x, g.world.height(x, z), z);
            g.things.add(if ball { crate::world::Spawn::Ball(p, Kind::Soccer) } else { crate::world::Spawn::Crate(p) });
        }
        // Skiberg mit Lift und die Gänseblümchenwiese
        if let Some(hill) = &q.hill {
            let lift = crate::mountain::Lift::new(&g.world, hill);
            g.things.slalom = Some(crate::mountain::Slalom::new(&g.world, hill));
            g.things.builds.extend(lift.builds());
            g.things.lift = Some(lift);
        }
        g.things.meadow = Some(crate::mountain::Meadow::new(&g.world, q.meadow));
        let forest = crate::canopy::Forest::new(&g.world, q.forest);
        g.things.builds.extend(forest.builds());
        g.things.forest = Some(forest);
        // Schlammloch und Dosenturm nicht weit vom Start
        let mut taken: Vec<Vec3> = g.things.crates.iter().map(|c| c.pos).chain(g.things.jukes.iter().map(|j| j.0)).collect();
        taken.extend(g.world.spawns.iter().filter_map(|s| match s { crate::world::Spawn::Crate(p) | crate::world::Spawn::Ball(p, _) => Some(*p), _ => None }));
        if let Some(p) = g.world.free_spot(1, 13.0, 1.0, &taken) {
            let stall = crate::cans::Stall::new(p, -flat(p).normalize());
            g.things.builds.push((models::bench(), stall.frame(), 3.0));
            g.things.stall = Some(stall);
            taken.extend([p, p * 0.75, p * 0.5]);
        }
        // Das Schlammloch braucht viel Platz und kommt deshalb vor den Pilzen
        if let Some(p) = g.world.free_spot(2, 11.0, crate::mess::PIT, &taken) {
            g.world.spawns.push(crate::world::Spawn::Mud(p));
            taken.push(p);
            g.stream(0);
        }
        // Von jeder Pilzsorte einer in der Nähe
        for (i, kind) in crate::fungus::Magic::ALL.into_iter().enumerate() {
            if let Some(p) = g.world.free_spot(3 + i as u32, 7.0 + 3.0 * i as f32, 0.3, &taken) {
                g.things.add(crate::world::Spawn::Fungus(p, kind));
                taken.push(p);
            }
        }
        let park = crate::park::Park::new(&g.world, &q.tower, &mut taken);
        g.things.builds.extend(park.builds());
        if let Some(b) = &park.board {
            g.world.mow((b.pos + b.spot) / 2.0, b.pos.distance(b.spot) / 2.0 + 0.6);
        }
        if let Some(p) = park.tramp {
            g.world.mow(p, crate::park::BED + 0.3);
        }
        g.things.park = park;
        g.things.raft = crate::river::Raft::new(&g.world);
        // Tunnel zum zweiten See, Tore auf dem Wasser, Surfbecken und Bulle
        g.things.canal = g.world.canal.clone();
        g.things.builds.extend(g.things.canal.iter().flat_map(|c| c.builds()).collect::<Vec<_>>());
        g.things.regatta = crate::regatta::Regatta::new(&g.world);
        g.things.surf = g.world.surf.map(crate::surf::Surf::new);
        g.things.builds.extend(g.things.surf.iter().flat_map(|s| s.builds()).collect::<Vec<_>>());
        g.things.rodeo = g.world.rodeo.map(crate::rodeo::Rodeo::new);
        g.things.builds.extend(g.things.rodeo.iter().flat_map(|s| s.builds()).collect::<Vec<_>>());
        g.things.booth = g.world.booth.map(crate::booth::Booth::new);
        g.things.builds.extend(g.things.booth.iter().flat_map(|s| s.builds()).collect::<Vec<_>>());
        // Schalter und Luke am Seegrund, dort liegt nichts im Weg
        g.things.deep = g.world.deep.map(|b| crate::abyss::Deep::new(&g.world, b));
        g.things.dock = crate::sub::find(&g.world);
        if let Some(d) = &g.things.dock {
            for (at, r) in [(d.hatch, 3.4), (d.switch, 1.6)] {
                g.world.bald.push((vec2(at.x, at.z), r));
                g.world.grub(at, r);
            }
            g.things.builds.extend(d.builds());
        }
        if let Some(v) = g.world.village.clone() {
            for (at, r) in v.bare() {
                g.world.bald.push((at, r));
                g.world.grub(vec3(at.x, v.church.pos.y, at.y), r);
            }
            g.things.builds.extend(v.builds());
            g.things.timber.extend(v.solids());
            g.things.sunken = v.finds();
        }
        g.things.glow = crate::glow::find(&g.world, g.things.dock.as_ref().map(|d| d.hatch));
        if let Some(m) = &g.things.glow {
            g.world.bald.push((flat(m.pos), 3.6));
            g.world.grub(m.pos, 3.6);
            g.things.builds.push(m.build());
        }
        let near: Vec<Vec3> = taken.iter().copied().chain(g.things.fungi.iter().map(|f| f.pos)).collect();
        g.things.hill = crate::ants::Hill::new(&g.world, &near);
        if let Some(h) = &g.things.hill {
            h.clear(&mut g.world);
            g.things.builds.push(h.build());
            let at = h.shroom(&g.world);
            taken.extend([h.pos, h.pos.lerp(h.tree, 0.5), at]);
            g.things.add(crate::world::Spawn::Fungus(at, crate::fungus::Magic::Tiny));
        }
        let (at, d) = crate::grotto::mouth(&g.world);
        g.things.builds.push((crate::grotto::mouth_model(), macroquad::math::Mat4::from_rotation_translation(macroquad::math::Quat::from_rotation_y(yaw_of(d)), at), 4.0));
        g.things.spire = crate::bird::Spire::new(&g.world, &taken);
        if let Some(s) = &g.things.spire {
            g.things.builds.extend(s.builds());
            // Auch die Kronen dürfen nicht in die Treppe ragen
            g.world.grub(s.pos, crate::bird::OUTER + 2.0);
        }
        taken.extend(g.things.spire.as_ref().map(|s| s.pos));
        g.things.golf = g.world.golf().copied().collect();
        for s in &g.things.golf {
            let mut f = s.frame().frame();
            f.w_axis.y = s.h;
            g.things.builds.push((crate::minigolf::model(s), f, 9.0));
        }
        g.things.gelato = crate::vine::Gelato::new(&g.world, &taken);
        if let Some(q) = &g.things.gelato {
            g.things.builds.push((crate::vine::gelato_model(), q.frame(), 3.0));
            g.world.grub(q.pos, 2.4);
        }
        taken.extend(g.things.gelato.as_ref().map(|q| q.pos));
        // Weg zum Mond und die Flagge dafür
        g.things.crag = crate::moon::Crag::find(&g.world, &taken);
        if let Some(c) = g.things.crag {
            g.world.bald.push((flat(c.pos), 3.4));
            g.world.grub(c.pos, 4.2);
            g.things.builds.push(c.build());
            g.things.timber.extend(c.solids());
            taken.push(c.pos);
            g.things.flag = crate::moon::hide(&g.world, &taken);
            if let Some(f) = g.things.flag {
                g.world.grub(f, 3.6);
                taken.push(f);
            }
        }
        g.things.cherry = crate::cherry::Tree::new(&g.world, &taken);
        if let Some(q) = &g.things.cherry {
            g.things.builds.push((crate::cherry::tree_model(), q.frame(), 3.5));
            g.world.grub(q.pos, 3.4);
            taken.push(q.pos);
        }
        g.things.ledges = crate::rope::find(&g.world, &taken);
        // Patronen gibt es nur in den Höhlen unter den Baumstümpfen; ohne sie keine Schießbude
        g.things.range = g.world.range.filter(|_| !g.things.ledges.is_empty()).map(crate::range::Range::new);
        g.things.builds.extend(g.things.range.iter().flat_map(|s| s.builds()).collect::<Vec<_>>());
        for q in g.things.ledges.clone() {
            let [stump, mouth] = q.frames();
            g.world.bald.push((vec2(q.stump.x, q.stump.z), 3.0));
            g.world.bald.push((vec2(q.mouth.x, q.mouth.z), 2.0));
            g.world.grub(q.stump, 3.0);
            g.things.builds.push((crate::rope::stump_model(), stump, 1.0));
            g.things.builds.push((crate::rope::mouth_model(), mouth, 2.0));
        }
        // Eine Schar Hühner nicht weit vom Start
        taken.extend(g.things.ledges.iter().map(|q| q.stump));
        if let Some(p) = [2.6, 2.0, 1.5].into_iter().find_map(|r| g.world.free_spot(16, 14.0, r, &taken)).or_else(|| g.world.nook(16, 14.0, 2.0, &taken)) {
            // Im Notfall müssen Büsche und Bäume weichen
            g.world.grub(p, 2.6);
            let hens = crate::hen::flock(&g.world, p, hash(5, 16, seed), true);
            for (k, (p, s, m)) in hens.into_iter().enumerate() {
                g.world.mow(p, 0.5);
                // Ganz vorn, damit die Schar am Start immer die erste ist
                g.things.hens.insert(k, crate::hen::Hen::new(p, s, m));
            }
        }
        // Irgendwo zwischen Büschen liegt ein Gullydeckel
        taken.extend(g.things.hens.iter().map(|h| h.nest));
        g.things.hatch = crate::office::hide(&g.world, &taken);
        if let Some(q) = g.things.hatch {
            g.world.grub(q, 1.7);
            g.things.builds.push((crate::office::hatch_model(&g.world, q), macroquad::math::Mat4::from_translation(q), 2.0));
        }
        if let Some(q) = &g.world.grove {
            g.things.builds.extend(q.builds());
            g.things.timber.extend(q.solids());
        }
        // Gestrüpp und Kisten verdecken den Eingang der Höhle
        g.things.thicket = Some(crate::things::Thicket { spot: q.cave, hits: 0 });
        for p in crate::drive::stack(&q.cave) {
            g.things.add(crate::world::Spawn::Crate(p));
        }
        g
    }

    /// Lädt Gelände nach; einmal pro Bild.
    pub fn stream(&mut self, budget: usize) {
        let at = if self.home { self.den.back.0 } else { self.player.pos };
        self.world.ensure(at.x, at.z, VIEW, budget);
        for s in std::mem::take(&mut self.world.spawns) {
            if let crate::world::Spawn::Mud(p) = s {
                self.world.mow(p, crate::mess::PIT + 0.2);
            }
            if let crate::world::Spawn::Hen(p, ..) = s {
                self.world.mow(p, 0.5);
            }
            self.things.add(s);
        }
    }

    pub fn step(&mut self, pad: &Pad) {
        self.time += DT;
        self.tick += 1;
        self.fade = (self.fade - 1.4 * DT).max(0.0);
        if let Some(q) = &mut self.pick {
            if q.step(&mut self.player.girl, &mut self.sports, &mut self.cam, pad) {
                self.unpick();
            }
            return;
        }
        if let Some(q) = &mut self.title {
            q.step(&mut self.cam);
            return;
        }
        if let Some(q) = &mut self.grotto {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.mine {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.geode {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.garage {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.nest {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.glow {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.moon {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if std::mem::take(&mut q.flash) {
                self.fade = 1.0;
            }
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if let Some(q) = &mut self.office {
            let exit = crate::grotto::Under::step(q, &mut self.player, &mut self.sports, &mut self.cam, &mut self.bits, pad);
            if let Some(e) = exit {
                self.leave_cave(e);
            }
            self.drift();
            return;
        }
        if self.home {
            if self.den.step(&mut self.player, &mut self.sports, &mut self.cam, pad, self.time) {
                self.leave_den();
            }
            self.drift();
            return;
        }
        if std::mem::take(&mut self.sports.sink) {
            self.enter_cave();
            return;
        }
        if std::mem::take(&mut self.sports.crawl) {
            self.enter_nest();
            return;
        }
        if std::mem::take(&mut self.sports.gleam) {
            self.enter_glow();
            return;
        }
        if std::mem::take(&mut self.sports.launch) {
            self.enter_moon();
            return;
        }
        if let Some(ride) = self.sports.burrow.take() {
            self.enter_mine(ride);
            return;
        }
        if std::mem::take(&mut self.sports.descend) {
            self.enter_office();
            return;
        }
        if let Some(aboard) = self.sports.garage.take() {
            self.enter_garage(aboard);
            return;
        }
        if let Some(i) = self.sports.spelunk.take() {
            self.enter_geode(i);
            return;
        }
        if self.sports.portal {
            // Das X leuchtet auf, dann öffnet es sich
            self.portal += DT;
            self.fade = self.fade.max((self.portal - 0.7) * 2.0).min(1.0);
            if self.portal > 1.2 {
                self.enter_den(false);
                return;
            }
        }
        // Am Steuer: Stick lenkt, vor und zurück geben Gas und bremsen, ebenso die Schultertasten
        let gas = if pad.toss { 1.0 } else if pad.shoot { -1.0 } else { (-pad.mv.y * 1.3).clamp(-1.0, 1.0) };
        let drive = vec2((pad.mv.x * 1.2).clamp(-1.0, 1.0), gas);
        let dir = (self.cam.right() * pad.mv.x - self.cam.forward() * pad.mv.y).clamp_length_max(1.0);
        self.step_world(&Input { dir, run: pad.run, jump: pad.jump, jump_held: pad.jump_held, dive: pad.dive, act: pad.act, toss: pad.toss, dig: pad.dig, shoot: pad.shoot, cycle: pad.cycle, drive });
        // Bis die Bombe gelandet ist, bleibt die Kamera, wo sie war
        let falling = self.things.pellets.iter().any(|q| q.fill == crate::things::Fill::Water);
        let up = self.things.forest.as_ref().is_some_and(|f| f.floor(self.player.pos) == Some(0));
        let bombing = matches!(self.sports.act, crate::sports::Act::Bomb { .. }) || (falling && up);
        let sits = matches!(self.player.gesture, crate::player::Gesture::Lotus(_));
        if sits && pad.look.length() < 0.05 {
            // Von vorn in die großen Augen schauen
            let f = self.player.face;
            let turn = (-f.x).atan2(f.y) + 0.45 * (self.time * 0.6).sin() - self.cam.yaw;
            self.cam.yaw += ((turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * (2.2 * DT);
        }
        if matches!(self.player.tour, Some(crate::park::Tour::Bungee(_))) && pad.look.length() < 0.05 {
            // Von der Absprungseite her schauen, sonst verdeckt die Brücke den Sprung
            let f = self.player.face;
            let turn = (-f.x).atan2(f.y) + 0.5 - self.cam.yaw;
            self.cam.yaw += ((turn + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI) * (4.0 * DT);
            self.cam.pitch += (0.12 - self.cam.pitch) * (3.0 * DT);
        }
        if bombing && pad.look.length() < 0.05 {
            self.cam.pitch += (0.72 - self.cam.pitch) * (3.0 * DT);
        }
        let near = if bombing { Some(2.9) } else { sits.then_some(3.0) };
        let show = if self.player.lie > 0.0 { Some(1.2) } else { (self.fireworks.active() && self.player.ride.is_none()).then_some(-0.20) };
        self.cam.admire(show, DT);
        self.cam.update(&self.world, &self.player, &[self.things.garage.as_ref(), self.things.cave.as_ref(), self.things.rooms.first(), self.things.rooms.get(1)], self.things.forest.as_ref(), self.sports.canvas(), near, pad, DT);
        crate::rope::film(&self.world, &self.things.ledges, &mut self.player, &mut self.cam);
        crate::surf::film(&self.things, &self.player, &mut self.cam, pad.look.length() > 0.05);
        crate::booth::film(&self.things, &self.sports, &self.player, &mut self.cam, pad.look.length() > 0.05);
        crate::range::film(self, pad);
    }

    /// Durch den Eingang am Seegrund in die Höhle.
    pub fn enter_cave(&mut self) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.grotto = Some(crate::grotto::Grotto::new(&mut self.player, &mut self.cam, self.sports.looted));
        self.sports.noises.push(Noise::Splash);
        self.sports.message = Some(("HIER GEHT ES TIEF HINEIN...".to_string(), 3.0));
    }

    /// Hinter den Wasserfall ins Labyrinth oder gleich in die Lore der Zwergenmine.
    pub fn enter_mine(&mut self, ride: bool) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.mine = Some(crate::mine::Mine::new(self.world.seed, &mut self.player, &mut self.cam, self.sports.hoard, ride));
        if crate::mummy::home(self) == Some(0) {
            self.mine.as_mut().expect("gerade gebaut").bury(self.sports.unwrapped);
        }
        self.sports.noises.push(if ride { Noise::Clang } else { Noise::Plosh });
        self.sports.message = Some((if ride { "AB IN DEN STOLLEN! FESTHALTEN!" } else { "TROPFSTEINE! MERK DIR DEN WEG..." }.to_string(), 3.0));
        if !ride && !std::mem::replace(&mut self.sports.strayed, true) {
            self.sports.points += 25;
        }
    }

    /// Vom Seil in die Edelsteinhöhle unter Baumstumpf `i`.
    pub fn enter_geode(&mut self, i: usize) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        let mut q = crate::geode::Geode::new(self.world.seed, i, &self.sports.gems, &mut self.player, &mut self.cam);
        if crate::mummy::home(self) == Some(i + 1) {
            q.bury(self.sports.unwrapped);
        }
        q.chest.here = self.things.range.is_some();
        self.geode = Some(q);
        self.sports.noises.push(Noise::Rustle);
        self.sports.message = Some(("ÜBERALL FUNKELT ES! BRICH DIE EDELSTEINE HERAUS.".to_string(), 3.4));
    }

    /// Durch den Eingang am Seegrund in die Leuchthöhle.
    pub fn enter_glow(&mut self) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.glow = Some(crate::glow::Glow::new(&mut self.player, &mut self.cam, self.sports.pearl));
        self.sports.noises.push(Noise::Splash);
        let first = !std::mem::replace(&mut self.sports.gleamed, true);
        self.sports.points += 25 * first as u32;
        self.sports.message = Some((if first { "STOCKDUNKEL... NUR DAS MEER LEUCHTET. +25" } else { "ZURÜCK BEI DEN LEUCHTENDEN TIEREN" }.to_string(), 3.2));
    }

    /// Durch den Spalt im Fels in die Halle, hinter der der Mond beginnt.
    pub fn enter_moon(&mut self) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.moon = Some(crate::moon::Moon::new(&mut self.player, &mut self.cam, self.sports.planted));
        self.sports.noises.push(Noise::Rustle);
        self.sports.message = Some(("EIN GANG TIEF IN DEN BERG HINEIN...".to_string(), 3.0));
    }

    /// Winzig durch das Loch in den Ameisenhaufen.
    pub fn enter_nest(&mut self) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.nest = Some(crate::ants::Nest::new(&mut self.player, &mut self.cam, self.sports.fed));
        self.sports.noises.push(Noise::Rustle);
        let first = !std::mem::replace(&mut self.sports.nested, true);
        self.sports.points += 25 * first as u32;
        self.sports.message = Some((if first { "MITTEN IM AMEISENHAUFEN! +25" } else { "DIE AMEISEN KENNEN DICH SCHON" }.to_string(), 3.2));
    }

    /// Durch den Gullydeckel ins Großraumbüro.
    pub fn enter_office(&mut self) {
        self.sports.act = crate::sports::Act::None;
        self.den.back = (self.player.pos, self.player.face);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.office = Some(crate::office::Office::new(self.world.seed, &mut self.player, &mut self.cam, self.sports.eggs > 0));
        self.sports.noises.push(Noise::Clang);
        let first = !std::mem::replace(&mut self.sports.clocked, true);
        self.sports.points += 25 * first as u32;
        self.sports.message = Some((if first { "EIN GEHEIMES GROSSRAUMBÜRO! ZEIT FÜR STREICHE. +25" } else { "SCHON WIEDER MONTAG IM BÜRO..." }.to_string(), 3.4));
    }

    /// Durch die Luke im See in die Garage; `aboard`: mit dem U-Boot.
    pub fn enter_garage(&mut self, aboard: bool) {
        let Some(d) = &mut self.things.dock else { return };
        d.home |= aboard;
        let home = d.home;
        self.sports.act = crate::sports::Act::None;
        self.den.back = (d.hatch, d.dir);
        (self.home, self.fade) = (true, 1.0);
        self.bits.clear();
        self.garage = Some(crate::sub::Garage::new(home, aboard, &mut self.player, &mut self.cam));
        self.sports.noises.push(Noise::Splash);
        let first = !std::mem::replace(&mut self.sports.moored, true);
        self.sports.points += 25 * first as u32;
        self.sports.message = Some((if first { "EINE GEHEIME U-BOOT-GARAGE! +25" } else if aboard { "SAUBER EINGEPARKT!" } else if home { "DAS U-BOOT WARTET SCHON." } else { "DAS U-BOOT TREIBT NOCH IRGENDWO IM SEE." }.to_string(), 3.2));
    }

    /// Wird gerade auf einen Zettel geschrieben, im Zimmer oder an der Kiste in der Höhle?
    pub fn writing(&self) -> bool {
        self.home && self.title.is_none() && (self.geode.as_ref().is_some_and(|q| q.chest.reading) || (self.den.writing() && self.under().is_none()))
    }

    pub fn write(&mut self, q: &crate::spell::Quill, l: crate::lang::Lang) {
        match &mut self.geode {
            Some(g) => g.chest.write(q, l, &mut self.sports),
            None => self.den.write(q, l, &mut self.sports),
        }
    }

    /// Zettel weglegen
    pub fn fold(&mut self) {
        match &mut self.geode {
            Some(g) => g.chest.reading = false,
            None => self.den.reading = false,
        }
    }

    /// Wovon die Figur gerade unter Tage umgeben ist.
    pub fn under(&self) -> Option<&dyn crate::grotto::Under> {
        self.grotto.as_ref().map(|q| q as &dyn crate::grotto::Under).or(self.mine.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.geode.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.office.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.garage.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.glow.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.nest.as_ref().map(|q| q as &dyn crate::grotto::Under)).or(self.moon.as_ref().map(|q| q as &dyn crate::grotto::Under))
    }

    pub fn leave_cave(&mut self, e: crate::grotto::Exit) {
        (self.home, self.fade, self.grotto, self.mine, self.geode, self.office, self.garage, self.glow, self.nest, self.moon) = (false, 1.0, None, None, None, None, None, None, None, None);
        self.bits.clear();
        let p = &mut self.player;
        (p.tour, p.tilt, p.roll) = (None, macroquad::math::Quat::IDENTITY, 0.0);
        let t = self.world.places().tower;
        let q = *self.world.places();
        let out = |s: &crate::world::Spot, x: f32, z: f32| { let q = s.place(x, z); vec3(q.x, self.world.height(q.x, q.y), q.y) };
        let face = match e {
            crate::grotto::Exit::Falls | crate::grotto::Exit::Top | crate::grotto::Exit::Gallery => {
                use crate::grotto::Exit;
                let (s, x, z, say) = match e { Exit::Falls => (&q.falls, 0.0, -5.6, "WIEDER AM WASSERFALL"), Exit::Top => (&q.falls, crate::tarn::EXIT.x, crate::tarn::EXIT.y, "OBEN AUF DEM FELSEN! ENDLICH TAGESLICHT."), _ => (&q.mine, 0.0, -3.0, "DAS IST DOCH DIE ZWERGENMINE!") };
                p.enter(State::Ground);
                (p.pos, p.vel) = (out(s, x, z), Vec3::ZERO);
                self.sports.message = Some((say.to_string(), 3.0));
                if e == Exit::Top { s.dir } else { -s.dir }
            }
            crate::grotto::Exit::Burst => {
                let s = &q.falls;
                p.enter(State::Air);
                (p.pos, p.vel) = (out(s, 0.0, -1.6) + Vec3::Y * 1.4, vec3(-s.dir.x * 6.0, 4.6, -s.dir.y * 6.0));
                self.sports.message = Some(("MITTEN DURCH DEN WASSERFALL! +40".to_string(), 3.4));
                self.sports.noises.extend([Noise::Splash, Noise::Found]);
                -s.dir
            }
            crate::grotto::Exit::Hatch(out) => {
                let h = self.things.hatch.unwrap_or(self.den.back.0);
                let face = self.den.back.1;
                p.enter(State::Ground);
                (p.pos, p.vel) = (h + Vec3::Y * 0.1, Vec3::ZERO);
                self.sports.message = Some((if out { "ERWISCHT UND RAUSGEFLOGEN! NIMM EIER MIT." } else { "WIEDER AN DER FRISCHEN LUFT" }.to_string(), 3.2));
                self.sports.noises.push(if out { Noise::Crash } else { Noise::Clang });
                face
            }
            crate::grotto::Exit::Sub | crate::grotto::Exit::Dock => {
                let (at, d) = self.things.dock.as_mut().map_or((self.den.back.0, self.den.back.1), |d| {
                    d.home &= e != crate::grotto::Exit::Sub;
                    (d.hatch, d.dir)
                });
                if e == crate::grotto::Exit::Sub {
                    crate::sub::launch(p, at + Vec3::Y * 1.5, yaw_of(d));
                    self.sports.message = Some(("LEINEN LOS! VOLLE KRAFT VORAUS!".to_string(), 2.8));
                } else {
                    p.enter(State::Swim);
                    p.deep = true;
                    (p.pos, p.vel) = (at + vec3(d.x, 0.0, d.y) * 2.4 + Vec3::Y * 0.8, Vec3::ZERO);
                }
                self.sports.noises.push(Noise::Plosh);
                d
            }
            crate::grotto::Exit::Rope(i) => {
                let l = self.things.ledges[i];
                p.enter(State::Tour);
                p.tour = Some(crate::park::Tour::Rope(l.hang(i)));
                (p.pos, p.vel) = (l.mouth + vec3(l.dir.x, 0.0, l.dir.y) * 0.36, Vec3::ZERO);
                self.sports.message = Some(("WIEDER AM SEIL. HINAUF GEHT ES NACH VORN.".to_string(), 2.8));
                -l.dir
            }
            crate::grotto::Exit::Lake => {
                let (at, d) = crate::grotto::mouth(&self.world);
                p.enter(State::Swim);
                p.deep = true;
                (p.pos, p.vel) = (at + vec3(d.x, 0.0, d.y) * 2.6 + Vec3::Y * 0.6, Vec3::ZERO);
                d
            }
            crate::grotto::Exit::Nest => {
                let (at, d) = self.things.hill.as_ref().map_or(self.den.back, |h| (h.hole() + vec3(h.dir.x, 0.0, h.dir.y) * 0.45, h.dir));
                p.enter(State::Ground);
                (p.pos, p.vel) = (vec3(at.x, self.world.height(at.x, at.z), at.z), Vec3::ZERO);
                // Draußen bleibt noch Zeit, sich umzusehen
                let kind = crate::fungus::Magic::Tiny;
                p.trip = Some(crate::fungus::Trip { kind, left: kind.time() * 0.5 });
                d
            }
            crate::grotto::Exit::Crag => {
                let (at, d) = self.things.crag.as_ref().map_or((vec2(self.den.back.0.x, self.den.back.0.z), self.den.back.1), |c| (c.out(), c.dir));
                p.enter(State::Ground);
                (p.pos, p.vel) = (vec3(at.x, self.world.height(at.x, at.y), at.y), Vec3::ZERO);
                d
            }
            crate::grotto::Exit::Hut => {
                let hut = self.world.grove.as_ref().map(|g| g.hut());
                let (at, d) = hut.map_or((vec2(self.den.back.0.x, self.den.back.0.z), self.den.back.1), |h| (h.place(0.0, 3.4), h.dir));
                p.enter(State::Ground);
                (p.pos, p.vel) = (vec3(at.x, self.world.height(at.x, at.y), at.y), Vec3::ZERO);
                self.sports.noises.push(Noise::Door);
                self.sports.message = Some(("KLACK! DIE TÜR IST HINTER DIR ZUGEFALLEN.".to_string(), 3.2));
                d
            }
            crate::grotto::Exit::Glow => {
                let (at, d) = self.things.glow.as_ref().map_or(self.den.back, |m| (m.out(), m.dir));
                p.enter(State::Swim);
                p.deep = true;
                (p.pos, p.vel) = (at, Vec3::ZERO);
                d
            }
            crate::grotto::Exit::Light => {
                // In hohem Bogen hinaus und in den See
                let q = t.place(1.0, 7.5);
                p.enter(State::Air);
                (p.pos, p.vel) = (vec3(q.x, WATER + 3.5, q.y), vec3(t.dir.x * 3.0, 5.0, t.dir.y * 3.0));
                self.sports.message = Some(("WAS FÜR EINE FAHRT! +40".to_string(), 3.4));
                self.sports.noises.push(Noise::Found);
                t.dir
            }
        };
        p.face = face;
        let pos = p.pos;
        self.cam = Camera { yaw: face.x.atan2(-face.y), pitch: 0.32, dist: 4.0, focus: pos + Vec3::Y * 1.35, eye: pos, fov: 0.92, idle: 0.0, before: None };
        self.things.refresh();
    }

    /// Hauptseite vor dem Spiel, mit dem Kinderzimmer im Hintergrund.
    pub fn open_title(&mut self) {
        (self.home, self.fade, self.den.lamp) = (true, 1.0, true);
        let mut q = crate::title::Title::new(&mut self.player);
        q.step(&mut self.cam);
        self.title = Some(q);
    }

    /// Von der Hauptseite ins Spiel.
    pub fn start(&mut self) {
        if let Some(q) = self.title.take() {
            (self.player.pos, self.player.face) = q.spot;
            self.den.lamp = false;
        }
        self.enter_den(true);
    }

    /// Von der Auswahl zurück zur Hauptseite.
    pub fn unpick(&mut self) {
        (self.pick, self.fade) = (None, 1.0);
        if let Some(q) = &mut self.title {
            q.step(&mut self.cam);
        }
    }

    /// Auswahl: Wer möchtest du sein?
    pub fn choose(&mut self) {
        (self.home, self.fade) = (true, 1.0);
        self.pick = Some(crate::pick::Pick::new(&self.world, self.player.girl));
        crate::pick::Pick::film(&mut self.cam);
    }

    /// Auswahl und Kinderzimmer: Regen und traurige Musik.
    pub fn gloomy(&self) -> bool {
        self.home && self.under().is_none()
    }

    /// Eine neue Welt. War der Schrank schon offen, geht es gleich draußen weiter, sonst beginnt das Spiel im Zimmer.
    pub fn renew(&self, seed: u32) -> Game {
        let mut g = Game::new(seed);
        (g.sports.song, g.night, g.player.girl) = (self.sports.song, self.night, self.player.girl);
        g.stream(usize::MAX);
        let hello = if g.world.places().hill.is_some() { "NEUE WELT, MIT SCHNEEBERG!" } else { "NEUE WELT!" }.to_string();
        if self.den.solved {
            g.den.solved = true;
            g.den.back = (g.player.pos, g.player.face);
            g.leave_den();
            g.sports.message = Some((hello, 3.4));
        } else {
            g.hello = Some(hello);
            g.enter_den(true);
        }
        g
    }

    /// Ins Kinderzimmer; `first`: Das Spiel beginnt gerade.
    pub fn enter_den(&mut self, first: bool) {
        self.sports.act = crate::sports::Act::None;
        (self.sports.portal, self.portal, self.sports.sight) = (false, 0.0, None);
        self.home = true;
        self.fade = 1.0;
        self.bits.clear();
        self.den.enter(&mut self.player, &mut self.cam, first);
        let hello = self.hello.take().unwrap_or_else(|| if first { "SO EIN TRISTER TAG..." } else { "WIEDER IM KINDERZIMMER" }.to_string());
        self.sports.message = Some((hello, 3.4));
    }

    fn leave_den(&mut self) {
        self.home = false;
        self.fade = 1.0;
        self.bits.clear();
        let (pos, face) = self.den.back;
        self.player.enter(State::Ground);
        (self.player.pos, self.player.face, self.player.vel) = (pos, face, Vec3::ZERO);
        self.cam = Camera { yaw: face.x.atan2(-face.y), pitch: 0.32, dist: 2.0, focus: pos + Vec3::Y * 1.35, eye: pos, fov: 0.92, idle: 0.0, before: None };
        self.sports.message = Some(("ENDLICH DRAUSSEN!".to_string(), 3.0));
        self.things.refresh();
    }

    pub fn step_world(&mut self, input: &Input) {
        let mut input = *input;
        self.sports.dark = self.night > 0.5;
        crate::park::stunts(&mut self.player, &mut self.things.park, &mut input);
        self.sports.control(&mut self.player, &mut self.things, &mut self.world, &mut input, DT);
        if let Some(f) = &mut self.things.forest {
            f.guide(&mut self.player, &mut input, DT);
        }
        let small = self.player.size();
        if small < 1.0 {
            // Kurze Beine: langsamer, und Sprünge nur so hoch wie Grashalme
            input.run = false;
            input.dir *= 0.25 + 0.75 * small;
        }
        let flew = self.player.state;
        self.player.update(&self.world, &mut self.things, &input, DT);
        if small < 1.0 && flew != State::Air && self.player.state == State::Air {
            self.player.vel.y *= 0.35 + 0.65 * small;
        }
        self.canopy(flew == State::Zip);
        self.trip();
        if flew != State::Chute && self.player.state == State::Chute {
            self.sports.noises.push(Noise::Rustle);
        }
        if let Some((at, dir)) = self.sports.lit.take() {
            self.fireworks.light(at, dir);
        }
        self.fireworks.update(DT);
        self.sports.noises.append(&mut self.fireworks.noises);
        // Beim Angeln bleibt das Boot liegen
        let still = self.sports.angling().is_some();
        self.drive(if still { Vec2::ZERO } else { input.drive });
        if let Some(l) = &mut self.things.lift && l.update(&self.world, &mut self.player, DT) {
            self.sports.lifted = true;
        }
        if let Some(mut goat) = self.things.goat.take() {
            let p = &self.player;
            let calm = matches!(p.state, State::Ground | State::Drive);
            if goat.update(&self.world, &self.things, p.pos, p.face, calm, DT) {
                self.sports.noises.push(Noise::Bleat);
            }
            // Zufrieden und weit weg: sie bleibt verschwunden
            if goat.follows() || flat(goat.pos - self.player.pos).length() < 60.0 {
                self.things.goat = Some(goat);
            }
        }
        let news = crate::cow::update(&mut self.things, &mut self.player, &self.world, input.dir, input.run, DT);
        if let Some(far) = news.moo {
            self.sports.noises.push(if far < 9.0 { Noise::Moo } else { Noise::FarMoo });
        }
        if let Some(at) = news.fell {
            self.sports.tipped += 1;
            self.sports.points += 15;
            self.sports.message = Some(("KUH UMGEKIPPT! +15".to_string(), 3.0));
            self.sports.noises.push(Noise::Splat);
            self.burst(26, at, 2.8, 1.6, Bits::Dust);
        }
        if news.slipped {
            self.sports.message = Some(("ZU HOCH! SCHIEB EINE KISTE AN DIE KUH.".to_string(), 3.0));
        }
        if news.mounted {
            self.sports.noises.push(Noise::Moo);
        }
        if self.things.ridden.is_some() && !self.sports.rode {
            self.sports.rode = true;
            self.sports.points += 20;
            self.sports.message = Some(("HÜH! DU REITEST EINE KUH! +20".to_string(), 3.2));
        }
        self.things.shoal.update(&self.world, self.player.pos, self.player.state == State::Swim, &self.things.baits, DT);
        if let Some(t) = self.things.update_camps(DT) {
            self.sports.message = Some((t.to_string(), 2.4));
        }
        self.dress();
        self.player.kick(&self.world, &mut self.things, &self.sports);
        self.player.bump(&mut self.things, DT);
        self.things.update(&self.world, self.player.pos, self.time, DT);
        self.things.update_ducks(&self.world, self.player.pos, DT);
        self.things.update_stones(&self.world, DT);
        self.things.update_stall(&self.world, self.player.pos, DT);
        crate::fun::update(self);
        crate::park::update(self);
        crate::parkour::update(self);
        crate::mine::update(self, self.tick);
        crate::ice::update(self);
        crate::bird::update(self);
        crate::vine::update(self);
        crate::cherry::update(self);
        crate::hen::update(self);
        crate::castle::update(self);
        crate::bait::update(self);
        crate::wild::update(self);
        crate::plug::update(self);
        crate::regatta::update(self);
        crate::surf::update(self);
        crate::rodeo::update(self);
        crate::booth::update(self);
        crate::sub::update(self);
        crate::abyss::update(self);
        crate::sea::update(self);
        crate::village::update(self);
        crate::glow::update(self);
        crate::moon::update(self);
        crate::tiny::update(self);
        crate::grove::update(self);
        crate::folk::update(self);
        crate::buzz::update(self);
        crate::ants::update(self);
        crate::mountain::update(self);
        self.bits.extend(crate::grotto::bubble(&self.world, self.tick, self.player.pos));
        for at in self.things.update_pats(DT) {
            self.sports.burst(at, &mut self.player);
            self.burst(60, at + Vec3::Y * 0.2, 4.0, 8.0, Bits::Dirt);
            self.burst(14, at + Vec3::Y * 0.2, 2.6, 4.0, Bits::Spark);
            self.burst(12, at + Vec3::Y * 0.4, 1.2, 1.4, Bits::Smoke);
        }
        self.things.update_pellets(&self.world, DT);
        self.things.update_shafts(&self.world, DT);
        for at in std::mem::take(&mut self.things.thuds) {
            self.burst(4, at, 0.9, 1.0, Bits::Wood);
            self.sports.noises.push(Noise::Splat);
        }
        self.things.update_debris(&self.world, DT);
        for (at, hit) in std::mem::take(&mut self.things.hits) {
            match hit {
                Hit::Water => self.burst(12, at, 1.3, 3.0, Bits::Drop),
                Hit::Ground => self.burst(4, at, 0.9, 1.4, Bits::Dust),
                Hit::Tree => {
                    self.burst(4, at, 1.2, 1.4, Bits::Wood);
                    self.burst(12, at + Vec3::Y * 1.6, 1.8, 0.8, Bits::Leaf);
                }
                Hit::Wood => self.burst(6, at, 1.4, 1.8, Bits::Wood),
                Hit::Ball => self.burst(5, at, 1.2, 1.8, Bits::Dust),
                Hit::Stone => self.burst(5, at, 1.4, 1.8, Bits::Stone),
                Hit::Metal => {
                    self.burst(5, at, 1.8, 2.0, Bits::Spark);
                    self.sports.noises.push(Noise::Clang);
                }
                Hit::Mud | Hit::Cow => {
                    self.burst(9, at, 1.7, 2.2, Bits::Dirt);
                    self.sports.noises.push(if hit == Hit::Cow { Noise::Moo } else { Noise::Splat });
                }
                Hit::Splash => {
                    self.burst(34, at + Vec3::Y * 0.1, 3.2, 3.6, Bits::Drop);
                    self.sports.noises.push(Noise::Splat);
                }
                Hit::Egg => {
                    self.burst(5, at, 1.2, 1.6, Bits::Dust);
                    self.sports.noises.push(Noise::Splat);
                    self.things.hens.iter_mut().filter(|h| h.pos().distance(at) < 2.5).for_each(|h| h.flee(at));
                }
                Hit::Tin => {
                    self.burst(3, at, 1.6, 1.8, Bits::Spark);
                    self.sports.noises.push(Noise::Clang);
                }
                Hit::Paint => {
                    self.burst(4, at, 1.6, 2.0, Bits::Party);
                    self.sports.noises.push(Noise::Splat);
                }
            }
        }
        self.sports.carry(&self.player, &mut self.things);
        if let Some(at) = self.sports.score(&self.world, &mut self.things, self.player.pos, DT) {
            self.burst(40, at + Vec3::Y * 0.3, 2.6, 5.0, Bits::Party);
        }
        if let Some(at) = self.sports.chip.take() {
            self.burst(9, at, 2.0, 2.6, Bits::Wood);
            self.burst(5, at + Vec3::Y * 2.2, 1.6, 0.8, Bits::Leaf);
        }
        if let Some(at) = self.things.update_falling(&self.world, DT) {
            self.burst(45, at, 3.6, 3.4, Bits::Leaf);
            self.burst(14, at, 3.0, 1.6, Bits::Dust);
        }
        self.effects();
    }

    /// Fahrzeuge und Garagentor bewegen, dazu Staub, Gischt und Meldungen.
    fn drive(&mut self, input: Vec2) {
        self.things.update_garage(DT);
        let say = |s: &mut Sports, t: &str| s.message = Some((t.to_string(), 1.8));
        for b in self.things.update_vehicles(&self.world, &mut self.player, input, DT) {
            match b {
                Bump::Hit(at) if self.things.cows.iter().any(|c| (c.pos - at).length() < 2.6) => {
                    self.things.cows.iter_mut().filter(|c| (c.pos - at).length() < 2.6).for_each(|c| c.flee());
                    self.sports.noises.push(Noise::Moo);
                }
                Bump::Hit(at) => {
                    self.burst(9, at, 2.2, 2.4, Bits::Spark);
                    self.sports.noises.push(Noise::Clang);
                }
                Bump::Land(at) => self.burst(22, at, 3.4, 1.8, Bits::Dust),
                Bump::Ram(i) => self.sports.ram(i, self.player.face, &mut self.things),
                Bump::Shore => say(&mut self.sports, "NICHT INS WASSER!"),
                Bump::Reset => say(&mut self.sports, "ZURÜCK AUFS LAND!"),
            }
        }
        let Some(i) = self.player.ride else { return };
        let v = &self.things.vehicles[i];
        let (at, f, speed) = (v.pos, v.ahead(), v.vel.length());
        if v.kind == Ride::Boat && speed > 1.5 && self.tick % 6 == 0 {
            let (s, up) = (if self.tick % 12 == 0 { 0.7 } else { -0.7 }, 1.0 + speed * 0.16);
            let q = at - vec3(f.x, 0.0, f.y) * 1.9 + vec3(f.y, 0.0, -f.x) * s;
            self.burst(3, vec3(q.x, WATER + 0.05, q.z), 1.4, up, Bits::Drop);
        } else if v.kind == Ride::Buggy && v.grounded && speed > 4.0 && self.tick % 8 == 0 {
            let s = if self.tick % 16 == 0 { 0.7 } else { -0.7 };
            let q = at - vec3(f.x, 0.0, f.y) * 1.3 + vec3(f.y, 0.0, -f.x) * s;
            self.burst(2, q, 1.2, 1.3, Bits::Dust);
        }
    }

    /// Badesachen im Wasser und am Sprungturm, sonst die Reisekleidung.
    /// Baumhaus, Wipfelpfad und Hochseilgarten: Erreichtes, Stürze, Wasserbomben.
    fn canopy(&mut self, hung: bool) {
        use crate::canopy::Event;
        let Some(f) = &mut self.things.forest else { return };
        let sliding = self.player.line.is_some_and(|l| l.zip);
        let mut event = f.watch(&mut self.player);
        if hung && self.player.state == State::Air && f.landed() {
            event = Some(Event::Course);
        }
        let mut wet = Vec::new();
        for at in std::mem::take(&mut self.things.splashes) {
            wet.push((at, f.splash(&self.world, at)));
        }
        let s = &mut self.sports;
        if let Some(e) = event {
            let (text, points) = match e {
                Event::House => ("DAS BAUMHAUS! +20", 20),
                Event::Lookout => ("GANZ OBEN! WAS FÜR EINE AUSSICHT! +20", 20),
                Event::Slipped => ("ABGERUTSCHT! DAS SEIL HÄLT DICH.", 0),
                Event::Course => ("PARCOURS GESCHAFFT! +50", 50),
            };
            s.points += points;
            s.noises.push(if points > 0 { Noise::Found } else { Noise::Rustle });
            s.message = Some((text.to_string(), 2.8));
        }
        if sliding && self.tick % 30 == 0 {
            s.noises.push(Noise::Hiss);
        }
        for (_, n) in wet.iter().filter(|q| q.1 > 0) {
            s.points += n;
            s.noises.push(Noise::Found);
            s.message = Some((if *n == 10 { "VOLLTREFFER! +10" } else { "GETROFFEN! +5" }.to_string(), 2.0));
        }
        for (at, _) in wet {
            self.things.cows.iter_mut().filter(|c| (c.pos - at).length() < 2.4).for_each(|c| c.flee());
        }
    }

    /// Pilze: Die Wirkung läuft ab, der Drache speit Feuer.
    fn trip(&mut self) {
        self.things.update_fungi(DT);
        let Some(t) = &mut self.player.trip else { return };
        t.left -= DT;
        let (kind, over, fresh) = (t.kind, t.left <= 0.0, t.left > t.kind.time() - 1.5 * DT);
        let p = self.player.pos;
        if fresh || over {
            self.burst(26, p + Vec3::Y * 0.8, 2.2, 1.8, Bits::Smoke);
            self.sports.noises.push(Noise::Pop);
        }
        if over {
            self.player.trip = None;
            self.sports.message = Some(("ALLES WIEDER NORMAL".to_string(), 1.8));
            return;
        }
        if kind == crate::fungus::Magic::Eyes && self.tick % 22 == 0 {
            self.burst(2, p + Vec3::Y * 1.0, 1.8, 2.6, Bits::Party);
        }
        if !self.sports.flaming || !self.player.breathes() {
            return;
        }
        // Aus der Luft zielt er nach unten
        let d = vec3(self.player.face.x, if self.player.state == State::Fly { -0.42 } else { -0.10 }, self.player.face.y);
        let from = self.player.maw();
        for i in 0..2 {
            let h = hash(i, self.tick, 57);
            let r = vec3(unit(h) - 0.5, unit(h >> 5) - 0.5, unit(h >> 10) - 0.5);
            let drift = vec3(self.player.vel.x, 0.0, self.player.vel.z);
            self.bits.push(Bit { pos: from + r * 0.08, vel: d * (10.0 + 4.0 * unit(h >> 14)) + r * 3.2 + drift, life: FLAME_LIFE, kind: Bits::Flame });
        }
        if self.tick % 6 == 0 {
            self.things.scorch(&self.world, from, d);
        }
        if self.tick % 26 == 0 {
            self.sports.noises.push(Noise::Hiss);
        }
    }

    fn dress(&mut self) {
        let pilot = matches!(self.player.state, State::Fly | State::Chute) && !self.player.bird && !self.player.carpet && !self.player.magic(crate::fungus::Magic::Dragon);
        if pilot != self.player.pilot {
            self.player.pilot = pilot;
            self.burst(12, self.player.pos + Vec3::Y * 0.9, 1.8, 1.4, Bits::Dust);
        }
        // Im Schnee, im Lift und auf Ski warm eingepackt; am Rand nicht ständig hin und her
        let p = &self.player;
        let snow = self.world.snow(flat(p.pos));
        let coat = !pilot && p.ride.is_none() && (matches!(p.state, State::Slide | State::Lift) || snow > if p.coat { 0.2 } else { 0.6 });
        if coat != p.coat {
            let at = p.pos + Vec3::Y * 0.9;
            self.player.coat = coat;
            self.burst(14, at, 1.9, 1.5, Bits::Smoke);
        }
        let p = &self.player;
        let t = self.world.places().tower;
        let d = flat(p.pos - t.pos);
        let (x, z) = (d.dot(vec2(t.dir.y, -t.dir.x)).abs(), d.dot(t.dir));
        let tower = x < 5.0 && (-6.5..18.0).contains(&z);
        // Beim Waten und bei Sprüngen aus dem Wasser bleiben sie an
        let level = self.world.water(p.pos.x, p.pos.z);
        let wading = p.suit && self.world.height(p.pos.x, p.pos.z) < level - 0.05 && p.pos.y < level + 2.5;
        let suit = !pilot && !p.skates && p.ride.is_none() && (p.state == State::Swim || tower || wading || matches!(p.tour, Some(crate::park::Tour::Slide { .. } | crate::park::Tour::Surf(_))) || (p.suit && x < 13.0 && p.pos.y > WATER + 0.4 && (0.0..18.0).contains(&z)));
        if suit != p.suit {
            let at = p.pos + Vec3::Y * 0.9;
            self.player.suit = suit;
            self.burst(16, at, 2.0, 1.6, Bits::Dust);
        }
    }

    fn effects(&mut self) {
        let p = self.player.pos;
        if self.player.deep && self.tick % 40 < 12 && self.tick % 4 == 0 {
            let f = self.player.face;
            self.burst(1, p + vec3(f.x * 0.7, 1.1, f.y * 0.7), 0.3, 0.8, Bits::Bubble);
        }
        if self.tick % 14 == 0 {
            let fires: Vec<Vec3> = self.things.camps.iter().filter(|c| c.burn > 0.0 && c.pos.distance(p) < 40.0).map(|c| c.pos).collect();
            for at in fires {
                self.burst(1, at + Vec3::Y * 0.8, 0.3, 1.0, Bits::Smoke);
                if self.tick % 42 == 0 {
                    self.burst(2, at + Vec3::Y * 0.4, 0.9, 2.6, Bits::Spark);
                }
            }
        }
        if std::mem::take(&mut self.player.splash) {
            // Aus der Höhe spritzt es ordentlich
            let k = self.player.dived.map_or(0.0, |(h, _)| (h / 6.0).min(1.3));
            self.burst(26 + (50.0 * k) as i32, vec3(p.x, self.world.water(p.x, p.z), p.z), 2.4 + k, 4.2 + 3.5 * k, Bits::Drop);
            self.sports.noises.push(if k > 0.0 { Noise::Splash } else { Noise::Plosh });
        }
        if self.player.state == State::Slide && self.player.speed() > 3.0 && self.tick % if self.player.skid { 3 } else { 9 } == 0 && p.y < self.world.height(p.x, p.z) + 0.1 {
            // Schnee stäubt auf
            let f = self.player.face;
            self.burst(if self.player.skid { 5 } else { 2 }, p - vec3(f.x, 0.0, f.y) * 0.7, 1.3, 1.9, Bits::Dust);
        }
        if self.tick % 8 == 0 {
            let lit: Vec<Vec3> = self.things.pats.iter().filter(|q| q.fuse.is_some()).map(|q| q.pos).collect();
            lit.into_iter().for_each(|at| self.burst(3, at + Vec3::Y * 0.36, 0.8, 1.4, Bits::Spark));
        }
        if self.tick % 14 == 0 && self.player.speed() > 1.5 && self.player.state == State::Ground && crate::mess::wallow(&self.things, p).is_some() {
            self.burst(5, p + Vec3::Y * 0.05, 1.3, 2.0, Bits::Dirt);
            self.sports.noises.push(Noise::Splat);
        }
        if let Some(at) = self.things.bared.take() {
            self.burst(10, at + Vec3::Y * 0.2, 1.6, 2.4, Bits::Gold);
            self.sports.message = Some(("UNTER DER KISTE IST EIN LOCH!".to_string(), 2.0));
        }
        if std::mem::take(&mut self.player.bumped) {
            self.burst(16, p + Vec3::Y * 1.6, 1.8, 1.0, Bits::Leaf);
            self.sports.noises.push(Noise::Crack);
        }
        if std::mem::take(&mut self.player.landed) {
            self.burst(18, p, 2.8, 1.7, Bits::Dust);
        }
        if let Some(at) = self.sports.petals.take() {
            self.burst(12, at, 1.3, 2.2, Bits::Party);
        }
        if let Some((at, metal)) = self.sports.sparks.take() {
            if metal {
                self.burst(16, at, 3.0, 3.2, Bits::Spark);
            } else {
                self.burst(8, at, 1.6, 2.0, Bits::Dust);
            }
        }
        if let Some(at) = self.sports.leaves.take() {
            self.burst(7, at, 1.8, 2.6, Bits::Leaf);
        }
        if let Some(at) = self.sports.plop.take() {
            self.burst(12, at, 1.2, 2.4, Bits::Drop);
        }
        if let Some((at, out)) = self.sports.dirt.take() {
            let k = self.player.size().sqrt();
            self.burst(if out { 16 } else { 6 }, at + Vec3::Y * 0.1 * k * k, 1.5 * k, if out { 4.2 } else { 1.6 } * k, Bits::Dirt);
        }
        if let Some(at) = self.sports.treasure.take() {
            self.burst(40, at + Vec3::Y * 0.5, 1.8, 5.5, Bits::Gold);
        }
        // Leuchtspur hinter dem abgeschlagenen Golfball
        if let Some(b) = self.sports.shot.and_then(|(id, _)| self.things.ball(id))
            && self.tick % 3 == 0 && b.vel.length() > 6.0 {
                self.bits.push(Bit { pos: b.pos, vel: Vec3::Y * 1.5, life: 0.7, kind: Bits::Drop });
            }
        let speed = self.player.speed();
        if self.player.skid && self.player.state == State::Ground && self.tick % 5 == 0 {
            self.burst(3, p, 1.4, 1.5, Bits::Dust);
        }
        let level = self.world.water(p.x, p.z);
        let wet = p.y < level - 0.05;
        if self.player.state == State::Ground && speed > 2.0 && self.tick % if speed > 5.0 { 12 } else { 30 } == 0 {
            self.burst(if wet { 5 } else { 2 }, vec3(p.x, if wet { level } else { p.y }, p.z), 0.7, 1.6, if wet { Bits::Drop } else { Bits::Dust });
        }
        if self.player.state == State::Swim && speed > 0.8 && self.tick % 16 == 0 && p.y > level - 1.5 {
            let f = self.player.face;
            self.burst(3, vec3(p.x - f.x * 0.7, level, p.z - f.y * 0.7), 0.8, 1.4, Bits::Drop);
        }
        self.drift();
    }

    fn drift(&mut self) {
        for b in &mut self.bits {
            match b.kind {
                Bits::Flame => b.vel += (Vec3::Y * 0.8 - b.vel) * (2.0 * DT),
                Bits::Ink => b.vel += (Vec3::Y * 0.35 - b.vel) * (1.3 * DT),
                Bits::Glim => b.vel -= b.vel * (2.0 * DT),
                Bits::Bubble | Bits::Smoke => b.vel += (Vec3::Y * 1.3 - b.vel) * (3.0 * DT),
                _ => b.vel.y -= 11.0 * DT,
            }
            b.pos += b.vel * DT;
            b.life -= DT;
        }
        self.bits.retain(|b| b.life > 0.0 && !(b.kind == Bits::Bubble && b.pos.y > self.world.water(b.pos.x, b.pos.z) && b.pos.y < 30.0));
    }

    pub fn burst(&mut self, n: i32, at: Vec3, side: f32, up: f32, kind: Bits) {
        for i in 0..n {
            let h = hash(i, self.tick, 99);
            let a = unit(h) * std::f32::consts::TAU;
            let r = unit(h >> 6);
            let vel = vec3(a.cos() * side * r, up * (0.3 + 0.7 * unit(h >> 4)), a.sin() * side * r);
            self.bits.push(Bit { pos: at + vel * 0.05, vel, life: if matches!(kind, Bits::Party | Bits::Gold) { 0.9 } else if matches!(kind, Bits::Bubble | Bits::Smoke) { 1.8 } else { 0.25 + 0.4 * r }, kind });
        }
    }

    pub fn distance(&self) -> f32 {
        flat(self.player.pos).length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{GORGE_DEPTH, GORGE_LIMIT};
    use crate::paint::On;
    use crate::fishing::Job;
    use crate::inventory::Tool;
    use crate::sports::{Club, Offer};
    use crate::things::SIZE;
    use crate::world::PropKind;
    use std::collections::HashSet;

    fn check(g: &Game, note: &str) {
        let p = g.player.pos;
        assert!(p.is_finite(), "{note}");
        let (h, rim, _) = g.world.sample(p.x, p.z);
        assert!(p.y >= h - 0.001, "{note}: unter der Erde bei {p}, Boden {h}");
        if rim - h > GORGE_DEPTH {
            assert!(p.y >= rim - GORGE_LIMIT - 0.3, "{note}: abgestürzt bei {p}, Rand {rim}");
        }
    }

    /// Bots laufen in alle Richtungen geradeaus und dürfen nie stecken bleiben oder abstürzen.
    fn march(run: bool, jump: bool) -> (HashSet<State>, u32, f32) {
        let mut seen = HashSet::new();
        let (mut kicks, mut pushed) = (0, 0.0);
        for k in 0..16u32 {
            let mut g = Game::new(k);
            let dir = Vec2::from_angle(k as f32 * 0.7);
            let (mut last, mut side) = (g.player.pos, 0);
            for i in 0..120 * 60 {
                if i % 20 == 0 {
                    g.stream(0);
                }
                // Um Bäume und Kisten herum wie ein Mensch kurz seitlich ausweichen
                let d = if side > 0 { Vec2::from_angle(if side / 200 % 2 == 0 { 1.4 } else { -1.4 }).rotate(dir) } else { dir };
                side -= 1;
                let hop = jump && i % 90 == 0;
                g.step_world(&Input { dir: d, run, jump: hop, jump_held: jump, ..Default::default() });
                check(&g, &format!("seed {k}"));
                seen.insert(g.player.state);
                if i % 240 == 239 && (g.player.pos - last).length() < 0.8 {
                    side = 150 + (i / 240 % 2) * 200;
                }
                if i % 240 == 239 {
                    last = g.player.pos;
                }
            }
            let gone = flat(g.player.pos).dot(dir);
            assert!(gone > 60.0, "seed {k} run {run} jump {jump}: nur {gone} m, steckt bei {} ({:?})", g.player.pos, g.player.state);
            kicks += g.player.kicks;
            pushed += g.player.pushed;
        }
        (seen, kicks, pushed)
    }

    /// Nachts graben, bis Feuerwerk und Zündhölzer da sind, dann zünden. Tags gibt es nichts davon.
    #[test]
    fn night_digging_leads_to_fireworks() {
        for night in [0.0, 1.0] {
            for seed in 0..6 {
                let mut g = Game::new(seed);
                g.night = night;
                let mut holes = 0;
                // Reihe von Löchern nahe dem Start
                'dig: for k in 0..40 {
                    let (x, z) = (-6.0 + (k % 7) as f32 * 2.0, 2.0 + (k / 7) as f32 * 2.0);
                    for _ in 0..4 {
                        g.player.pos = vec3(x, g.world.height(x, z), z);
                        g.player.vel = Vec3::ZERO;
                        for _ in 0..105 {
                            g.step_world(&Input { dig: true, ..Default::default() });
                        }
                    }
                    holes = g.sports.holes;
                    if holes >= 14 || (g.sports.rockets > 0 && g.sports.matches > 0) {
                        break 'dig;
                    }
                }
                if night == 0.0 {
                    assert!(holes >= 14 && g.sports.rockets + g.sports.matches == 0, "Welt {seed}: am Tag nach {holes} Löchern gefunden");
                    continue;
                }
                assert!(g.sports.rockets > 0 && g.sports.matches > 0, "Welt {seed}: nichts nach {holes} Löchern");
                for _ in 0..200 {
                    g.step_world(&Input::default());
                }
                g.sports.tool = Tool::Rockets;
                assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Light(_))));
                let (r, m) = (g.sports.rockets, g.sports.matches);
                g.step_world(&Input { act: true, ..Default::default() });
                let (mut most, mut flash) = (0, 0.0f32);
                for _ in 0..120 * 9 {
                    g.step_world(&Input::default());
                    most = most.max(g.fireworks.stars.len());
                    flash = flash.max(g.fireworks.flash.max_element());
                    assert!(g.fireworks.stars.iter().all(|s| s.pos.is_finite()));
                }
                assert_eq!((g.sports.rockets, g.sports.matches), (r - 1, m - 1));
                assert_eq!(g.fireworks.bursts, crate::fireworks::SHELLS);
                assert!((150..1500).contains(&most) && flash > 0.5, "{most} Sterne, Schein {flash}");
                for _ in 0..120 * 4 {
                    g.step_world(&Input::default());
                }
                assert!(!g.fireworks.active(), "alles verglüht");
            }
        }
    }

    /// Der Walkman schaltet überall weiter, ohne Münze und auch im Gehen.
    #[test]
    fn walkman_changes_the_song() {
        let mut g = Game::new(1);
        g.stream(usize::MAX);
        let q = (0..400).map(|i| vec2((i % 20) as f32 * 3.0 - 30.0, (i / 20) as f32 * 3.0 - 30.0)).find(|q| {
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.player.pos.y > 0.5 && g.world.slope(q.x, q.y, 0.5).length() < 0.2 && g.sports.choices(&g.player, &g.things, &g.world).is_empty()
        });
        assert!(q.is_some());
        g.sports.tool = Tool::Walkman;
        g.step_world(&Input { act: true, ..Default::default() });
        (0..120).for_each(|_| g.step_world(&Input::default()));
        assert_eq!(g.sports.song, 0, "ohne Walkman");
        (g.sports.walkman, g.sports.tool) = (true, Tool::Walkman);
        for n in 1..=9 {
            g.step_world(&Input { act: true, ..Default::default() });
            (0..120).for_each(|_| g.step_world(&Input::default()));
            assert_eq!((g.sports.song, g.sports.coins), (n, 0));
        }
        let at = g.player.pos;
        for i in 0..80 {
            g.step_world(&Input { act: i == 0, dir: Vec2::X, ..Default::default() });
        }
        assert!(g.sports.song == 10 && flat(g.player.pos - at).length() > 0.8);
    }

    /// Eine Münze schaltet die Jukebox weiter, ohne Münze passiert nichts.
    #[test]
    fn coin_changes_the_song() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            for k in 0..2 {
                let (p, yaw) = g.things.jukes[k];
                g.things.garage.as_mut().unwrap().t = 1.0;
                g.things.garage.as_mut().unwrap().open = true;
                let q = flat(p) + vec2(yaw.sin(), yaw.cos()) * 0.95;
                g.player.pos = vec3(q.x, p.y, q.y);
                g.player.vel = Vec3::ZERO;
                g.player.face = flat(p - g.player.pos).normalize();
                g.stream(usize::MAX);
                g.step_world(&Input::default());
                assert!(g.player.pos.distance(p) < 1.4, "Welt {seed}: Jukebox {k} verstellt");
                g.sports.coins = 0;
                assert!(!g.sports.choices(&g.player, &g.things, &g.world).iter().any(|o| matches!(o, Offer::Juke(_))));
                g.sports.coins = 2;
                let song = g.sports.song;
                for tool in [Tool::Coin, Tool::Hands] {
                    g.sports.tool = tool;
                    if k == 0 {
                        assert_eq!(g.sports.offer(&g.player, &g.things, &g.world).map(|o| o == Offer::Juke(k)), Some(true), "Welt {seed}");
                    } else if g.sports.offer(&g.player, &g.things, &g.world) != Some(Offer::Juke(k)) {
                        // In der Garage kann der Buggy näher stehen, dann erst wegfahren
                        g.things.vehicles[0].pos += Vec3::Y * 50.0;
                    }
                    g.step_world(&Input { act: true, ..Default::default() });
                    for _ in 0..130 {
                        g.step_world(&Input::default());
                    }
                }
                assert_eq!((g.sports.song, g.sports.coins), (song + 2, 0), "Welt {seed}, Jukebox {k}");
            }
        }
    }

    /// Dose im Busch finden, trinken, fliegen, landen, wieder abheben; am Ende sicher herunterkommen.
    #[test]
    fn energy_drink_lets_you_fly() {
        for k in 0..12 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let mut bushes: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Bush).map(|p| p.pos).collect();
            bushes.sort_by(|a, b| a.length().total_cmp(&b.length()));
            for at in bushes {
                g.player.pos = at + vec3(0.0, 0.0, 1.1);
                g.player.pos.y = g.world.height(g.player.pos.x, g.player.pos.z);
                (g.player.vel, g.player.face, g.player.state) = (Vec3::ZERO, vec2(0.0, -1.0), State::Ground);
                g.step_world(&Input::default());
                if matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Search(..))) {
                    g.step_world(&Input { act: true, ..Default::default() });
                    (0..150).for_each(|_| g.step_world(&Input::default()));
                }
                if g.sports.drinks > 0 {
                    break;
                }
            }
            assert!(g.sports.drinks == 1 && g.sports.searched <= 8, "Welt {k}: keine Dose nach {} Büschen", g.sports.searched);
            // Ohne zu trinken fliegt niemand
            g.player.pos = vec3(0.5, g.world.height(0.5, 0.5), 0.5);
            (g.player.vel, g.player.state) = (Vec3::ZERO, State::Ground);
            for i in 0..90 {
                g.step_world(&Input { jump: i % 30 == 0, ..Default::default() });
                assert_ne!(g.player.state, State::Fly);
            }
            (0..60).for_each(|_| g.step_world(&Input::default()));
            g.sports.tool = Tool::Drink;
            g.step_world(&Input { act: true, ..Default::default() });
            (0..230).for_each(|_| g.step_world(&Input::default()));
            assert_eq!((g.player.state, g.sports.drinks), (State::Fly, 0), "Welt {k}");
            // Landen und wieder abheben
            let up = Input { jump_held: true, ..Default::default() };
            let down = Input { dive: true, ..Default::default() };
            (0..120).for_each(|_| g.step_world(&up));
            assert!(g.player.pos.y > g.world.height(g.player.pos.x, g.player.pos.z) + 5.0);
            (0..400).for_each(|_| g.step_world(&down));
            assert_eq!(g.player.state, State::Ground, "Welt {k}: nicht gelandet");
            let left = g.player.flight;
            (0..60).for_each(|_| g.step_world(&Input::default()));
            assert_eq!(left, g.player.flight, "Zeit läuft am Boden");
            for i in 0..60 {
                g.step_world(&Input { jump: i == 0 || i == 40, jump_held: true, ..Default::default() });
            }
            assert_eq!(g.player.state, State::Fly);
            // Quer durch die Welt, mal hoch, mal tief, bis die Kraft ausgeht
            let from = g.player.pos;
            let dir = Vec2::from_angle(k as f32 * 0.9);
            for i in 0..120 * 50 {
                if i % 20 == 0 {
                    g.stream(0);
                }
                g.step_world(&Input { dir, run: true, jump_held: i / 240 % 3 == 0, dive: i / 240 % 5 == 4, jump: i % 90 == 0, ..Default::default() });
                check(&g, &format!("Flug {k}"));
                let (_, rim, _) = g.world.sample(g.player.pos.x, g.player.pos.z);
                assert!(g.player.pos.y < rim.max(WATER) + 60.0, "Welt {k}: zu hoch");
            }
            let far = flat(g.player.pos - from).length();
            assert!(far > 250.0, "Welt {k}: nur {far} m weit");
            for i in 0..120 * 60 {
                if g.player.flight <= 0.0 {
                    break;
                }
                g.step_world(&Input { jump: i % 60 == 0, ..Default::default() });
            }
            (0..600).for_each(|_| g.step_world(&Input::default()));
            assert!(g.player.flight <= 0.0 && !matches!(g.player.state, State::Fly | State::Air), "Welt {k}: {:?}", g.player.state);
        }
    }

    /// Im Flug abspringen: Schirm auf, sanft landen und mit Schwung weiterrennen; auch wenn die Kraft ausgeht.
    #[test]
    fn parachute_and_running_landing() {
        let (mut ran, mut dry) = (0, 0);
        for k in 0..32 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let dir = Vec2::from_angle(k as f32 * 0.7);
            let go = Input { dir, run: true, ..Default::default() };
            let empty = k % 2 == 1;
            g.player.flight = if empty { 2.0 } else { 40.0 };
            g.player.take_off();
            for _ in 0..200 {
                g.step_world(&Input { jump_held: true, ..go });
            }
            assert!(empty || (g.player.state == State::Fly && g.player.pilot && !g.player.suit));
            if !empty {
                g.sports.tool = Tool::Stones;
                assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Bail));
                g.step_world(&Input { act: true, ..go });
            }
            for i in 0..120 * 6 {
                if g.player.state == State::Chute {
                    break;
                }
                assert!(empty, "Welt {k}: nach dem Absprung {:?}", g.player.state);
                assert!(i < 700, "Welt {k}: kein Schirm, {:?}", g.player.state);
                g.step_world(&Input { jump_held: true, ..go });
            }
            let mut fall = 0.0f32;
            for i in 0..120 * 40 {
                if i % 20 == 0 {
                    g.stream(0);
                }
                g.step_world(&go);
                check(&g, &format!("Schirm {k}"));
                if g.player.state != State::Chute {
                    break;
                }
                assert!(g.player.pilot);
                fall = fall.min(g.player.vel.y);
            }
            assert!(fall > -9.0 && g.player.state != State::Chute, "Welt {k}: Fall {fall}, {:?}", g.player.state);
            if g.player.state == State::Ground {
                dry += 1;
                assert!(!g.player.pilot);
                (0..30).for_each(|_| g.step_world(&go));
                ran += (g.player.speed() > 4.0) as i32;
            }
            // Direkte Landung aus dem Flug heraus, ebenfalls ohne anzuhalten
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            g.player.flight = 40.0;
            g.player.take_off();
            (0..60).for_each(|_| g.step_world(&go));
            for _ in 0..400 {
                g.step_world(&Input { dive: true, ..go });
                if g.player.state != State::Fly {
                    break;
                }
            }
            if g.player.state == State::Ground {
                assert!(g.player.speed() > 7.0, "Welt {k}: bleibt beim Landen stehen");
            }
        }
        println!("{dry} Landungen an Land, {ran} rennen weiter");
        assert!(dry >= 16 && ran * 10 >= dry * 7);
    }

    /// Ein Sprung beim Schwimmen kommt aus dem Wasser heraus und platscht zweimal: hoch und runter.
    #[test]
    fn swimmers_can_jump() {
        for k in 0..6 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let q = g.world.places().tower.place(0.0, 9.0);
            g.player.pos = vec3(q.x, WATER - 1.15, q.y);
            g.player.enter(State::Swim);
            (0..60).for_each(|_| g.step_world(&Input::default()));
            g.sports.noises.clear();
            let (mut top, mut wet) = (-9.0f32, Vec::new());
            for i in 0..240 {
                g.step_world(&Input { jump: i == 0, jump_held: i < 30, ..Default::default() });
                top = top.max(g.player.pos.y);
                wet.extend(g.sports.noises.drain(..).filter(|n| matches!(n, Noise::Plosh | Noise::Splash)).map(|n| (i, n)));
            }
            println!("Welt {k}: Sprung bis {top:.2}, {wet:?}");
            assert!((-0.5..1.5).contains(&top) && g.player.state == State::Swim, "Welt {k}: {top}");
            assert!(wet.len() == 2 && wet[1].0 > 30 && wet.iter().all(|q| q.1 == Noise::Plosh), "Welt {k}: {wet:?}");
        }
    }

    /// Tauchen, mit der Harpune fischen, vom Boot aus angeln.
    #[test]
    fn fish_can_be_caught() {
        for k in 0..8 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let act = Input { act: true, ..Default::default() };
            // Tauchen im tiefen Wasser am Sprungturm
            let q = g.world.places().tower.place(0.0, 9.0);
            g.player.pos = vec3(q.x, WATER - 1.15, q.y);
            g.player.enter(State::Swim);
            (0..70).for_each(|_| g.step_world(&Input { dive: true, ..Default::default() }));
            let y = g.player.pos.y;
            (0..240).for_each(|_| g.step_world(&Input::default()));
            assert!(g.player.deep && (g.player.pos.y - y).abs() < 0.6, "Welt {k}: schwebt nicht");
            let mut shot = false;
            for i in 0..120 * 40 {
                if matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Spear(_))) {
                    g.step_world(&act);
                    (0..130).for_each(|_| g.step_world(&Input::default()));
                    shot = true;
                    break;
                }
                g.step_world(&Input { dir: Vec2::from_angle(i as f32 * 0.004) * 0.3, ..Default::default() });
                assert!(g.things.shoal.fish.iter().all(|f| f.pos.y < WATER && f.pos.y >= g.world.height(f.pos.x, f.pos.z)), "Welt {k}: Fisch an Land");
            }
            assert!(shot && g.sports.fish == 1, "Welt {k}: kein Fisch harpuniert");
            (0..500).for_each(|_| g.step_world(&Input { jump_held: true, ..Default::default() }));
            assert!(!g.player.deep, "Welt {k}: taucht nicht auf");

            let boat = g.things.vehicles.iter().position(|v| v.kind == Ride::Boat).unwrap();
            g.things.board(&mut g.player, boat);
            g.step_world(&Input::default());
            g.sports.tool = Tool::Rod;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Cast(_))), "Welt {k}: kein Platz zum Angeln");
            g.step_world(&act);
            (0..120).for_each(|_| g.step_world(&Input::default()));
            // Zu früh gezogen bringt nichts
            g.step_world(&act);
            assert!(g.sports.angling().is_none() && g.sports.fish == 1);
            g.step_world(&Input::default());
            g.step_world(&act);
            for _ in 0..1000 {
                g.step_world(&Input::default());
                if g.sports.angling() == Some(true) {
                    break;
                }
            }
            g.step_world(&act);
            (0..120).for_each(|_| g.step_world(&Input::default()));
            assert_eq!((g.sports.fish, g.player.state), (2, State::Drive), "Welt {k}: nichts geangelt");
        }
    }

    /// Baum fällen, Holz sammeln, Steinkreis, Feuer, grillen, essen.
    #[test]
    fn fish_can_be_grilled() {
        for k in 0..6 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let act = Input { act: true, ..Default::default() };
            // Ein Pilz am Baum würde sonst zuerst vernascht
            g.things.fungi.clear();
            g.sports.fish = 1;
            let tree = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.solid() > 0.0 && p.kind != PropKind::Rock).map(|p| p.pos).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
            face(&mut g, tree, 0.3, 1.2);
            g.sports.tool = Tool::Axe;
            for _ in 0..1500 {
                g.step_world(&act);
                if !g.things.logs.is_empty() {
                    break;
                }
            }
            for q in g.things.logs.clone() {
                g.player.pos = q;
                g.step_world(&Input::default());
            }
            assert_eq!(g.sports.wood, 3, "Welt {k}");
            // Zurück an den Start, dort ist es eben
            g.things.crates.clear();
            let q = [vec2(-3.0, 3.0), vec2(0.5, 0.5), vec2(3.0, 3.0), vec2(-5.0, -4.0), vec2(2.0, -8.0)].into_iter().find(|q| {
                g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
                (g.player.vel, g.player.state, g.player.face) = (Vec3::ZERO, State::Ground, vec2(0.0, -1.0));
                g.sports.tool = Tool::Camp;
                (0..60).for_each(|_| g.step_world(&Input::default()));
                g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Use(Tool::Camp))
            });
            assert!(q.is_some(), "Welt {k}: kein Platz für ein Feuer");
            g.step_world(&act);
            (0..330).for_each(|_| g.step_world(&Input::default()));
            assert_eq!(g.things.camps[0].stones, crate::fishing::RING);
            g.sports.tool = Tool::Hands;
            // Ohne Rost und Stock wird nichts gegrillt
            g.sports.sticks = 0;
            assert!(g.things.camps[0].next(3, 1, false, 0) == Ok(Job::Stack));
            for job in [Job::Stack, Job::Kindle, Job::Grill, Job::Eat] {
                if job == Job::Grill {
                    assert!(g.sports.offer(&g.player, &g.things, &g.world) != Some(Offer::Camp(job, 0)));
                    (g.sports.grate, g.sports.sticks) = (k % 2 == 0, 1);
                }
                assert!(g.sports.offer(&g.player, &g.things, &g.world) == Some(Offer::Camp(job, 0)), "Welt {k}: {job:?} geht nicht");
                g.step_world(&act);
                (0..if job == Job::Grill { 1500 } else { 260 }).for_each(|_| g.step_world(&Input::default()));
            }
            assert_eq!((g.sports.wood, g.sports.fish, g.sports.meals), (0, 0, 1), "Welt {k}");
            assert_eq!((g.sports.grate, g.sports.sticks), if k % 2 == 0 { (true, 1) } else { (false, 0) }, "Stock verbrennt, Rost bleibt");
            (0..120 * 130).for_each(|_| g.step_world(&Input::default()));
            assert!(g.things.camps[0].burn <= 0.0 && !g.things.camps[0].wood, "Feuer geht nicht aus");
        }
    }

    /// Spaten, Steine und Pistole wirken mit der Aktionstaste, sobald sie in der Hand sind.
    #[test]
    fn chosen_tools_work_with_the_action_key() {
        let mut g = Game::new(3);
        g.player.pos = vec3(-4.0, g.world.height(-4.0, 2.0), 2.0);
        g.sports.gun = true;
        let act = Input { act: true, ..Default::default() };
        g.sports.tool = Tool::Stones;
        (0..60).for_each(|_| g.step_world(&act));
        assert!(!g.things.stones.is_empty(), "kein Stein");
        g.sports.tool = Tool::Gun;
        (0..80).for_each(|_| g.step_world(&act));
        assert!(g.sports.shots > 0, "kein Schuss");
        (0..60).for_each(|_| g.step_world(&Input::default()));
        g.sports.tool = Tool::Spade;
        (0..330).for_each(|_| g.step_world(&act));
        assert!(g.sports.holes > 0, "kein Loch");
        // Aufgebrauchtes verschwindet aus der Hand
        g.sports.tool = Tool::Matches;
        g.step_world(&Input::default());
        assert_eq!(g.sports.tool, Tool::Hands);
    }

    #[test]
    fn march_walking() {
        march(false, false);
    }
    #[test]
    fn march_running() {
        let (seen, kicks, pushed) = march(true, false);
        assert_eq!(seen.len(), 5, "{seen:?}");
        assert!(kicks > 10 && pushed > 1.0, "{kicks} Tritte, {pushed} m geschoben");
    }
    #[test]
    fn march_jumping() {
        march(true, true);
    }

    #[test]
    fn random_input_is_safe() {
        for k in 0..16u32 {
            let mut g = Game::new(100 + k);
            let mut input = Input::default();
            for i in 0..120 * 45 {
                input.jump = false;
                if i % 40 == 0 {
                    g.stream(0);
                    let h = hash(i, 3, k);
                    input.dir = Vec2::from_angle(unit(h) * 3.0 + k as f32) * if h >> 28 < 2 { 0.0 } else { 1.0 };
                    input.run = h >> 5 & 1 == 1;
                    input.jump = h >> 6 & 3 == 0;
                    input.jump_held = h >> 9 & 1 == 1;
                    input.act = h >> 12 & 3 == 0;
                    input.dive = h >> 10 & 3 == 0;
                }
                g.step_world(&input);
                check(&g, &format!("zufall {k}"));
            }
        }
    }

    /// Ohne Sprung geht es nie über die Kante, weder gerade noch schräg; aus dem Stand abspringen geht.
    #[test]
    fn nobody_walks_into_a_gorge() {
        let (mut tried, mut held, mut leapt) = (0, 0, 0);
        for k in 0..8u32 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let mut here = 0;
            for n in 0..3000 {
                let q = vec2(unit(hash(n, 1, k)), unit(hash(n, 2, k))) * 180.0 - 90.0;
                let deep = |q: Vec2| { let (h, rim, _) = g.world.sample(q.x, q.y); rim - h };
                if here >= 5 || deep(q) < 10.0 {
                    continue;
                }
                // Von der nächsten Kante drei Meter zurück, auf ebenem Boden
                let edge = |d: &Vec2| (1..40).find(|i| deep(q - *d * *i as f32 * 0.2) < 0.1).unwrap_or(99);
                let d = (0..32).map(|i| Vec2::from_angle(i as f32 * 0.196)).min_by_key(edge).unwrap();
                let start = q - d * (edge(&d) as f32 * 0.2 + 3.0);
                let y = g.world.height(start.x, start.y);
                if edge(&d) == 99 || y < 1.0 || !(0..=6).all(|i| { let r = start + d * i as f32 * 0.5; deep(r) < 0.3 && (g.world.height(r.x, r.y) - y).abs() < 0.3 + i as f32 * 0.12 }) {
                    continue;
                }
                here += 1;
                for (turn, run) in [(0.0, true), (0.0, false), (0.7, true), (-1.1, true), (1.4, false)] {
                    g.things = Things::default();
                    g.player = Player::new(&g.world);
                    g.player.pos = vec3(start.x, y, start.y);
                    let dir = Vec2::from_angle(turn).rotate(d);
                    let (mut brink, mut last) = (false, y);
                    for _ in 0..360 {
                        g.step_world(&Input { dir, run, ..Default::default() });
                        let p = g.player.pos;
                        let (h, rim, _) = g.world.sample(p.x, p.z);
                        if g.player.state == State::Climb {
                            // Eine Felswand hinaufklettern darf man, nur nicht vorher abstürzen
                            assert!(p.y > last - 0.5, "Welt {k}, {turn}: abgestürzt bei {p}");
                            break;
                        }
                        last = p.y;
                        assert!(p.y > rim - 1.0 || rim - h < 2.6, "Welt {k}, {turn}: über die Kante bei {p}, Rand {rim}, {:?}", g.player.state);
                        brink |= g.player.brink;
                    }
                    tried += 1;
                    held += brink as u32;
                    if turn == 0.0 && g.player.brink {
                        let from = flat(g.player.pos);
                        for i in 0..60 {
                            g.step_world(&Input { dir, run: true, jump: i == 0, jump_held: true, ..Default::default() });
                        }
                        assert!((flat(g.player.pos) - from).dot(dir) > 1.0, "Welt {k}: kein Absprung an der Kante");
                        leapt += 1;
                    }
                }
            }
        }
        println!("{tried} Anläufe, {held} an der Kante gehalten, {leapt} abgesprungen");
        assert!(held > 60 && leapt > 20, "{tried} {held} {leapt}");
    }

    /// Stellt die Figur vor jede gefundene Schlucht und springt mit Anlauf.
    #[test]
    fn gorges_can_be_jumped() {
        let (mut ok, mut tried) = (0, 0);
        for k in 0..8u32 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            for n in 0..3000 {
                let (x, z) = (unit(hash(n, 1, k)) * 180.0 - 90.0, unit(hash(n, 2, k)) * 180.0 - 90.0);
                let (h, rim, _) = g.world.sample(x, z);
                let q = vec2(x, z);
                // Richtung quer zur Schlucht: kürzester Weg auf beide Seiten
                let width = |d: Vec2| {
                    let side = |s: f32| (1..40).find(|i| { let r = q + d * s * *i as f32 * 0.2; let (h, rim, _) = g.world.sample(r.x, r.y); rim - h < 0.3 }).unwrap_or(99);
                    side(1.0) + side(-1.0)
                };
                if rim - h < 10.0 {
                    continue;
                }
                let d = (0..16).map(|i| Vec2::from_angle(i as f32 * 0.196)).min_by_key(|d| width(*d)).unwrap();
                let start = q - d * 5.0;
                let flat_run = (0..20).all(|i| { let r = start + d * i as f32 * 0.5; let (_, rim, _) = g.world.sample(r.x, r.y); let r0 = g.world.sample(start.x, start.y).0; rim > 1.0 && (rim - r0).abs() < 0.3 + i as f32 * 0.12 });
                if width(d) > 40 || !flat_run {
                    continue;
                }
                g.things = Things::default();
                g.player.pos = vec3(start.x, g.world.height(start.x, start.y), start.y);
                g.player.vel = Vec3::ZERO;
                g.player.state = State::Ground;
                let mut climbed = false;
                for i in 0..120 * 3 {
                    let r = flat(g.player.pos) + d * 0.45;
                    let (h, rim, _) = g.world.sample(r.x, r.y);
                    g.step_world(&Input { dir: d, run: true, jump: i % 2 == 0 && rim - h > 0.5, jump_held: true, ..Default::default() });
                    climbed |= matches!(g.player.state, State::Climb | State::Mantle);
                    if flat(g.player.pos).distance(start) > 9.5 {
                        break;
                    }
                }
                tried += 1;
                ok += (!climbed && flat(g.player.pos).distance(start) > 9.0) as i32;
            }
        }
        println!("{ok} von {tried} Schluchten direkt übersprungen");
        assert!(tried > 15 && ok * 100 >= tried * 85, "{ok} von {tried}");
    }

    #[test]
    fn crate_can_be_pushed_and_climbed_on() {
        let mut g = Game::new(5);
        g.things = Things::default();
        g.things.add(crate::world::Spawn::Crate(vec3(0.5, g.world.height(0.5, -2.0), -2.0)));
        let fwd = Input { dir: vec2(0.0, -1.0), ..Default::default() };
        for _ in 0..240 {
            g.step_world(&fwd);
        }
        let c = g.things.crates[0].pos;
        assert!(c.z < -3.5, "Kiste kaum bewegt: {c}");
        assert!((c.y - g.world.height(c.x, c.z)).abs() < 0.2);
        // Rücklauf, dann hinaufspringen
        for _ in 0..60 {
            g.step_world(&Input { dir: vec2(0.0, 1.0), ..Default::default() });
        }
        for i in 0..75 {
            g.step_world(&Input { jump: i == 20, jump_held: true, ..fwd });
        }
        for _ in 0..60 {
            g.step_world(&Input::default());
        }
        let c = g.things.crates[0].pos;
        assert!((g.player.pos.y - (c.y + SIZE)).abs() < 0.05, "nicht auf der Kiste: {} / {c}", g.player.pos);
    }

    #[test]
    fn trees_can_be_felled() {
        let mut g = Game::new(3);
        g.stream(0);
        let (key, i, t) = g.world.chunks.iter().flat_map(|(k, c)| c.props.iter().enumerate().map(move |(i, p)| (*k, i, *p)))
            .find(|(_, _, p)| p.solid() > 0.0).expect("Baum");
        g.player.pos = vec3(t.pos.x, g.world.height(t.pos.x, t.pos.z + 0.9), t.pos.z + 0.9);
        g.things = Things::default();
        g.player.face = vec2(0.0, -1.0);
        for _ in 0..30 { g.step_world(&Input::default()); }
        for _ in 0..120 * 3 { g.step_world(&Input { act: true, ..Default::default() }); }
        assert_eq!((g.sports.felled, g.things.falling.len()), (1, 1));
        for _ in 0..120 * 12 { g.step_world(&Input::default()); }
        assert!(g.things.falling.is_empty());
        // Auch nach Entladen und Neuladen bleibt der Stumpf
        g.world.ensure(5000.0, 0.0, 1, 9);
        g.world.ensure(0.0, 0.0, 2, 99);
        assert_eq!(g.world.chunks[&key].props[i].kind, crate::world::PropKind::Stump);
    }

    /// Volle Kraft in verschiedene Richtungen: Jeder Schlag endet mit einer klaren Meldung.
    #[test]
    fn golf_balls_can_be_driven_far() {
        let (mut land, mut water, mut lost) = (Vec::new(), 0, 0);
        for k in 0..8 {
            for a in 0..4 {
                let mut g = Game::new(k);
                g.things = Things::default();
                let tee = vec3(0.5, g.world.height(0.5, 0.0), 0.0);
                g.things.add(crate::world::Spawn::Ball(tee, Kind::Golf));
                let d = Vec2::from_angle(a as f32 * 1.57 + 0.3);
                g.player.face = d;
                g.player.pos = vec3(tee.x - d.x * 0.6, tee.y, tee.z - d.y * 0.6);
                for _ in 0..143 {
                    g.step_world(&Input { act: true, ..Default::default() });
                }
                assert!(g.sports.driving());
                g.step_world(&Input::default());
                let mut top = 0.0f32;
                let mut n = 0;
                while g.sports.shot.is_some() {
                    g.step_world(&Input::default());
                    if let Some(b) = g.things.ball(1) {
                        top = top.max(b.pos.y - tee.y);
                    }
                    n += 1;
                    assert!(n < 120 * 30, "Welt {k}/{a}: Ball kommt nicht zur Ruhe: {:?}", g.things.ball(1).map(|b| (b.pos, b.vel)));
                }
                assert!(top > 12.0, "Welt {k}/{a}: nur {top} m hoch");
                match g.things.ball(1) {
                    None => lost += 1,
                    Some(b) if g.sports.longest == 0.0 => {
                        assert!(b.pos.distance(tee) < 1.0, "nicht zurückgelegt");
                        water += 1;
                    }
                    Some(_) => land.push(g.sports.longest),
                }
            }
        }
        land.sort_by(f32::total_cmp);
        println!("Abschlag: {} an Land {:.0}..{:.0} m, Mitte {:.0}; {water} Wasser, {lost} verloren", land.len(), land[0], land[land.len() - 1], land[land.len() / 2]);
        assert!(land.len() >= 8);
        assert!((70.0..150.0).contains(&land[land.len() / 2]));
    }

    /// Mit der Marke dosiert landet der lange Schlag in Lochnähe.
    #[test]
    fn long_drives_reach_the_green() {
        let mut rest = Vec::new();
        for k in 0..12 {
            for far in [30.0, 50.0, 75.0] {
                let mut g = Game::new(k);
                g.things = Things::default();
                let hole = g.world.sites_near(Vec2::ZERO, 45.0).into_iter().find(|s| s.kind == Kind::Golf).unwrap().target();
                let at = hole + vec2(0.0, far);
                let tee = vec3(at.x, g.world.height(at.x, at.y), at.y);
                if tee.y < 0.3 || g.world.slope(at.x, at.y, 1.0).length() > 0.5 {
                    continue;
                }
                g.player.pos = vec3(at.x, g.world.height(at.x, at.y + 0.6), at.y + 0.6);
                g.player.face = vec2(0.0, -1.0);
                g.stream(usize::MAX);
                g.things = Things::default();
                g.things.add(crate::world::Spawn::Ball(tee, Kind::Golf));
                let id = g.things.balls[0].id;
                let mut fired = false;
                for i in 0..120 * 30 {
                    let ideal = g.sports.ideal(&g.world, &g.player, &g.things);
                    fired |= matches!((ideal, g.sports.charging()), (Some((i, _)), Some(k)) if (i - k).abs() < 0.012);
                    g.step_world(&Input { act: !fired, ..Default::default() });
                    if fired && i > 30 && g.sports.shot.is_none() {
                        break;
                    }
                }
                assert!(fired, "Welt {k}, {far} m: keine Marke");
                let d = if g.sports.hits[1] > 0 { 0.0 } else { g.things.ball(id).map_or(99.0, |b| flat(b.pos).distance(hole)) };
                rest.push(d);
            }
        }
        rest.sort_by(f32::total_cmp);
        println!("Restweite zum Loch: {:?}", rest.iter().map(|d| (d * 10.0).round() / 10.0).collect::<Vec<_>>());
        assert!(rest.len() >= 15 && rest[rest.len() * 7 / 10] < 12.0);
    }

    #[test]
    fn stones_can_be_thrown() {
        for k in 0..6 {
            let throw = |g: &mut Game, run: bool| {
                g.player.face = vec2(0.0, 1.0);
                let dir = if run { vec2(0.0, 1.0) } else { Vec2::ZERO };
                for i in 0..120 * 4 {
                    g.step_world(&Input { toss: i < 5, dir, run, ..Default::default() });
                }
            };
            // Freier Wurf: genau ein Stein, fliegt weit
            let mut g = Game::new(k);
            g.things = Things::default();
            let from = g.player.pos;
            throw(&mut g, false);
            assert_eq!(g.things.stones.len(), 1);
            let far = flat(g.things.stones[0].pos - from).length();
            println!("Welt {k}: Stein {far:.1} m");
            assert!((8.0..40.0).contains(&far), "{far}");
            // Im Rennen geht es auch, ohne langsamer zu werden
            let mut g = Game::new(k);
            g.things = Things::default();
            throw(&mut g, true);
            assert!(g.things.stones.len() == 1 && flat(g.player.pos).length() > 25.0);
            // Ein Ball in Wurfbahn wird weggestoßen
            let mut g = Game::new(k);
            g.things = Things::default();
            let (x, z) = (g.player.pos.x, g.player.pos.z);
            let at = vec3(x, g.world.height(x, z + 0.8) + 1.35, z + 0.9);
            g.things.add(crate::world::Spawn::Ball(at, Kind::Soccer));
            g.things.balls[0].held = true;
            g.player.face = vec2(0.0, 1.0);
            for i in 0..240 {
                g.things.balls[0].held = i < 20;
                g.things.balls[0].vel *= if i < 20 { 0.0 } else { 1.0 };
                g.step_world(&Input { toss: i < 5, ..Default::default() });
            }
            assert!(g.things.balls[0].pos.z > z + 4.0, "Ball nicht getroffen");
        }
    }

    /// Flache Würfe hüpfen übers Wasser, danach geht der Stein unter.
    #[test]
    fn stones_skip_on_water() {
        let mut best = 0;
        for k in 0..6 {
            let mut g = Game::new(k);
            g.things = Things::default();
            // Offenes Wasser in Wurfrichtung suchen
            let spot = (0..4000).map(|i| vec2((i % 63) as f32 * 8.0 - 250.0, (i / 63) as f32 * 8.0 - 250.0)).find(|q| (0..14).all(|d| g.world.height(q.x, q.y + d as f32 * 2.0) < -0.3));
            let Some(q) = spot else { continue };
            g.things.toss(vec3(q.x, 1.5, q.y), vec3(0.0, 5.0, 19.0), 1.0);
            let mut skips = 0;
            for _ in 0..120 * 6 {
                g.things.update_stones(&g.world, DT);
                skips = g.things.stones.iter().map(|s| s.skips).max().unwrap_or(skips);
            }
            assert!(g.things.stones.iter().all(|s| s.pos.y >= g.world.height(s.pos.x, s.pos.z)));
            best = best.max(skips);
        }
        println!("Hüpfer: {best}");
        assert!(best >= 2);
    }

    /// Enten einsammeln, aussetzen, treiben lassen und wieder holen.
    #[test]
    fn ducks_can_be_collected_and_swim() {
        let mut lakes = 0;
        for k in 0..8 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            assert!(g.things.ducks.len() >= 5, "Welt {k}: nur {} Enten", g.things.ducks.len());
            // Die erste liegt gleich am Start
            let at = g.things.ducks.iter().map(|d| d.pos).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
            assert!(flat(at).length() < 6.0);
            g.player.pos = at;
            g.step_world(&Input::default());
            assert_eq!((g.sports.ducks, g.sports.found), (1, 1));
            // Ans nächste tiefe Wasser
            let lake = (0..6000).map(|i| vec2((i % 77) as f32 * 4.0 - 152.0, (i / 77) as f32 * 4.0 - 152.0)).find(|q| {
                (0..8).all(|a| { let p = *q + Vec2::from_angle(a as f32 * 0.785) * 3.0; g.world.height(p.x, p.y) < -1.4 && g.world.sample(p.x, p.y).1 < 0.5 })
            });
            let Some(q) = lake else { continue };
            lakes += 1;
            g.player.pos = vec3(q.x, -1.15, q.y);
            g.player.state = State::Swim;
            for i in 0..20 {
                g.step_world(&Input { act: i == 5, ..Default::default() });
            }
            assert_eq!((g.sports.ducks, g.sports.floated, g.sports.points), (0, 1, 5), "Welt {k}");
            for _ in 0..120 * 60 {
                g.step_world(&Input::default());
                for d in g.things.ducks.iter().filter(|d| d.afloat) {
                    assert!(g.world.height(d.pos.x, d.pos.z) < 0.0 && d.pos.y.abs() < 0.1, "Welt {k}: Ente gestrandet bei {}", d.pos);
                }
            }
            // Wieder holen und noch einmal aussetzen: keine Punkte doppelt
            let d = g.things.ducks.iter().find(|d| d.afloat).unwrap().pos;
            g.player.pos = vec3(d.x, -1.15, d.z);
            g.player.state = State::Swim;
            for i in 0..40 {
                g.step_world(&Input { act: i == 1 || i == 20, ..Default::default() });
            }
            assert_eq!(g.sports.points, 5);
            assert_eq!(g.sports.ducks as usize + g.things.ducks.iter().filter(|d| d.afloat).count(), 1);
        }
        println!("In {lakes} Welten Enten schwimmen lassen");
        assert!(lakes >= 5);
    }

    /// Stellt die Figur im Abstand `off` vor `p` und schaut es an.
    fn face(g: &mut Game, p: Vec3, yaw: f32, off: f32) {
        let d = vec2(yaw.sin(), yaw.cos());
        let q = flat(p) + d * off;
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y).max(p.y - 0.4), q.y);
        g.player.face = -d;
        g.player.vel = Vec3::ZERO;
        g.player.state = State::Ground;
        g.stream(usize::MAX);
        g.step_world(&Input::default());
    }

    fn hold(g: &mut Game, steps: i32, input: Input) {
        for _ in 0..steps {
            g.step_world(&input);
        }
    }

    /// Mauern halten auf, brüchige stürzen nach vier Schlägen ein, feste nie.
    #[test]
    fn walls_can_be_smashed() {
        let act = Input { act: true, ..Default::default() };
        let (mut weak, mut firm) = (0, 0);
        for k in 0..6 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            assert!(g.things.walls.len() > 12, "Welt {k}: keine Ruine");
            for i in 0..18.min(g.things.walls.len()) {
                let (p, yaw, soft) = { let q = &g.things.walls[i]; (q.pos, q.yaw, q.weak) };
                face(&mut g, p, yaw, 1.0);
                if g.player.pos.y > p.y + 0.5 || !matches!(g.sports.surface(&g.player, &g.things, &g.world).map(|c| c.on), Some(On::Wall(n)) if n == i) {
                    continue; // andere Mauer im Weg
                }
                // Dagegen rennen hilft nicht
                let into = Input { dir: g.player.face, run: true, ..Default::default() };
                hold(&mut g, 60, into);
                assert!((flat(g.player.pos) - flat(p)).dot(-into.dir) > 0.3, "Welt {k}: durch Mauer {i} gelaufen: Figur {} Mauer {p} Drehung {yaw} hoch {}", g.player.pos, g.things.walls[i].high);
                let before = g.sports.walls;
                hold(&mut g, 340, act);
                hold(&mut g, 10, Input::default());
                if soft {
                    assert_eq!(g.sports.walls, before + 1, "Welt {k}: Mauer {i} steht noch");
                    hold(&mut g, 90, into);
                    assert!((flat(g.player.pos) - flat(p)).dot(-into.dir) < 0.2, "Welt {k}: Schutt {i} hält auf");
                    weak += 1;
                } else {
                    assert_eq!(g.things.walls[i].hits, 0);
                    firm += 1;
                }
                check(&g, "Ruine");
            }
        }
        println!("{weak} Mauern eingerissen, {firm} feste gehalten");
        assert!(weak >= 10 && firm >= 10);
    }

    /// Hammer und Schläger verbeulen Wracks unterschiedlich; aufs Dach kann man springen.
    #[test]
    fn wrecks_get_dents() {
        for k in 0..6 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            assert!(!g.things.wrecks.is_empty());
            let (p, yaw) = { let q = &g.things.wrecks[0]; (q.pos, q.yaw) };
            let smooth = g.things.wrecks[0].model.clone();
            face(&mut g, p, yaw + 1.57, 1.35);
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Smash(On::Wreck(0), Club::Hammer))));
            hold(&mut g, 200, Input { act: true, ..Default::default() });
            hold(&mut g, 80, Input::default());
            let first = g.things.wrecks[0].hits;
            assert!(first >= 2, "Hammer trifft nicht");
            g.step_world(&Input { cycle: 1, ..Default::default() });
            g.sports.tool = Tool::Bat;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Smash(On::Wreck(0), Club::Bat))));
            hold(&mut g, 900, Input { act: true, ..Default::default() });
            assert!(g.things.wrecks[0].hits > first + 5 && g.sports.scrap == 1);
            let bent = g.things.wrecks[0].model.v.iter().zip(&smooth.v).filter(|(a, b)| a.pos.distance(b.pos) > 0.03).count();
            assert!(bent > 60, "nur {bent} Punkte verbeult");
            assert!(g.things.wrecks[0].model.v.iter().all(|v| v.pos.is_finite() && v.pos.length() < 3.5));
            // Von oben landet man auf dem Dach
            hold(&mut g, 80, Input::default());
            g.player.pos = p + Vec3::Y * 3.0;
            g.player.state = State::Air;
            hold(&mut g, 120, Input::default());
            assert!(g.player.pos.y > p.y + 0.8, "Welt {k}: durchs Dach gefallen");
        }
    }

    /// Beide Spielmodule sind vergraben, einzeln und jedes nur einmal.
    #[test]
    fn game_modules_are_buried() {
        for k in 0..4 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let (mut holes, mut first) = (0, None);
            while g.sports.games.contains(&false) && holes < 60 {
                // Jedes Loch an einer frischen Stelle am Start
                let at = Vec2::from_angle(holes as f32 * 2.4) * (1.5 + holes as f32 * 0.12);
                g.player.pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
                g.player.vel = Vec3::ZERO;
                let before = g.sports.holes;
                for _ in 0..120 * 8 {
                    g.step_world(&Input { dig: true, ..Default::default() });
                    if g.sports.holes > before {
                        break;
                    }
                }
                holes += 1;
                if first.is_none() && g.sports.games.contains(&true) {
                    first = Some(holes);
                    assert!(g.sports.games.contains(&false), "Welt {k}: beide auf einmal");
                }
            }
            assert_eq!(g.sports.games, [true; 2], "Welt {k}: nach {holes} Löchern");
            println!("Welt {k}: erstes Modul nach {first:?}, beide nach {holes} Löchern");
            // Punkte fürs Durchspielen gibt es je Spiel einmal
            let points = g.sports.points;
            g.sports.played([300, 0], Some(0));
            g.sports.played([400, 0], Some(0));
            assert_eq!((g.sports.points, g.sports.records), (points + 50, [400, 0]));
        }
    }

    /// Farbkugeln hinterlassen Kleckse auf jeder Art von Gegenstand.
    #[test]
    fn paint_sticks_to_everything() {
        use crate::things::Kind;
        let mut g = Game::new(4);
        g.stream(usize::MAX);
        // Pistole liegt in der Ruine am Start
        let at = g.things.guns[0];
        assert!(!g.sports.gun);
        g.player.pos = at;
        g.step_world(&Input::default());
        assert!(g.sports.gun);
        let shoot = |g: &mut Game, to: Vec3, side: Vec2| {
            let q = flat(to) + side * 3.0;
            let from = vec3(q.x, g.world.height(q.x, q.y) + 1.1, q.y);
            g.things.shoot(from, (to - from).normalize(), 2, 1.0);
            hold(g, 30, Input::default());
        };
        g.player.pos = Vec3::Y * g.world.height(0.0, 0.0);
        let side = vec2(0.6, 0.8);
        let p = g.things.crates[0].pos + Vec3::Y * 0.6;
        shoot(&mut g, p, side);
        assert_eq!(g.things.crates[0].paint.len(), 1, "Kiste");
        for kind in [Kind::Soccer, Kind::Basket] {
            let i = g.things.balls.iter().position(|b| b.kind == kind && flat(b.pos).length() < 30.0).unwrap();
            let p = g.things.balls[i].pos;
            shoot(&mut g, p, side);
            assert_eq!(g.things.balls[i].paint.len(), 1, "{kind:?}");
        }
        let i = g.things.ducks.iter().position(|d| flat(d.pos).length() < 6.0).unwrap();
        let p = g.things.ducks[i].pos + Vec3::Y * 0.2;
        shoot(&mut g, p, side);
        assert_eq!(g.things.ducks[i].paint.len(), 1, "Ente");
        let (p, yaw) = { let q = &g.things.wrecks[0]; (q.pos + Vec3::Y * 0.6, q.yaw) };
        shoot(&mut g, p, vec2(yaw.cos(), -yaw.sin()));
        assert_eq!(g.things.wrecks[0].paint.len(), 1, "Wrack");
        let i = g.things.walls.iter().position(|q| q.high > 1.6 && q.weak).unwrap();
        let (p, yaw) = { let q = &g.things.walls[i]; (q.pos + Vec3::Y * 0.7, q.yaw) };
        shoot(&mut g, p, vec2(yaw.sin(), yaw.cos()));
        shoot(&mut g, p, -vec2(yaw.sin(), yaw.cos()));
        assert!(g.things.walls.iter().map(|q| q.paint.len()).sum::<usize>() >= 1, "Mauer");
        let mut n = g.things.paint.len();
        for kind in [PropKind::Rock, PropKind::Pine, PropKind::Tree] {
            let p = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == kind).map(|p| p.pos).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
            shoot(&mut g, p + Vec3::Y * 0.3, side);
            assert!(g.things.paint.len() > n, "{kind:?}");
            n = g.things.paint.len();
        }
        // Dauerfeuer im Rennen bleibt stabil
        hold(&mut g, 1200, Input { dir: vec2(0.0, -1.0), run: true, shoot: true, ..Default::default() });
        assert!(g.sports.shots > 30 && g.things.pellets.len() < 30);
        check(&g, "Farbe");
    }

    /// Sprühmodus an, fertiges Motiv auf die Wand.
    fn motif(g: &mut Game) {
        hold(g, 3, Input { act: true, ..Default::default() });
        hold(g, 60, Input::default());
        hold(g, 3, Input { toss: true, ..Default::default() });
        hold(g, 60, Input::default());
    }

    /// Freihändig sprühen: Der Strich folgt dem Stick, die Farbe wechselt, die Dose wird leerer.
    #[test]
    fn tags_are_drawn_freehand() {
        let mut done = 0;
        for k in 0..4 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            for i in 0..g.things.walls.len().min(18) {
                let (p, yaw, high) = { let q = &g.things.walls[i]; (q.pos, q.yaw, q.high) };
                face(&mut g, p, yaw, 1.0);
                (g.sports.spray, g.sports.tool, g.sports.color) = (2, Tool::Can, 0);
                if high < 1.5 || !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Spray(_, On::Wall(n))) if n == i) {
                    continue;
                }
                let before = g.sports.tags;
                hold(&mut g, 3, Input { act: true, ..Default::default() });
                hold(&mut g, 30, Input::default());
                assert!(g.sports.canvas().is_some());
                let n = g.player.face;
                // Hin und her und hoch, dann andere Farbe
                for (turn, color) in [(1.57, 0), (3.14, 0), (-1.57, 1)] {
                    g.step_world(&Input { cycle: color, ..Default::default() });
                    hold(&mut g, 90, Input { act: true, dir: Vec2::from_angle(turn).rotate(n), ..Default::default() });
                    hold(&mut g, 5, Input::default());
                }
                let arts: Vec<usize> = g.things.walls[i].paint.iter().map(|d| d.art).collect();
                let cells: usize = g.things.walls[i].paint.iter().map(|d| d.cells.len()).sum();
                assert!(arts.contains(&crate::paint::TINT) && arts.contains(&(crate::paint::TINT + 1)) && cells > 20, "Welt {k}, Mauer {i}: {arts:?}, {cells} Felder");
                hold(&mut g, 1, Input { jump: true, ..Default::default() });
                assert!(g.sports.canvas().is_none() && g.player.state == State::Ground && (cells < 60 || g.sports.tags == before + 1), "Welt {k}, Mauer {i}: {:?} {:?} {}, Dose {}", g.sports.canvas(), g.player.state, g.sports.tags - before, g.sports.spray);
                done += 1;
            }
        }
        assert!(done >= 8, "nur {done} Mauern");
    }

    /// Ein mit dem Stick gesprühtes X führt ins Kinderzimmer, ein einzelner Strich nicht.
    #[test]
    fn a_sprayed_cross_leads_home() {
        let mut done = 0;
        for k in 0..4 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            for i in 0..g.things.walls.len().min(18) {
                let (p, yaw, high) = { let q = &g.things.walls[i]; (q.pos, q.yaw, q.high) };
                face(&mut g, p, yaw, 1.0);
                (g.sports.spray, g.sports.tool) = (10, Tool::Can);
                if high < 1.5 || !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Spray(_, On::Wall(n))) if n == i) {
                    continue;
                }
                hold(&mut g, 3, Input { act: true, ..Default::default() });
                hold(&mut g, 30, Input::default());
                let (o, d) = g.sports.canvas().unwrap();
                let d = d.normalize();
                let right = vec2(-d.y, d.x);
                let go = |g: &mut Game, x: f32, y: f32, act: bool| for _ in 0..400 {
                    let Some((q, _)) = g.sports.canvas() else { return };
                    let off = vec2(x - flat(q - o).dot(right), o.y + y - q.y);
                    if off.length() < 0.03 {
                        break;
                    }
                    let v = off.clamp_length_max(0.1) * 10.0;
                    g.step_world(&Input { act, dir: right * v.x + d * v.y, ..Default::default() });
                };
                go(&mut g, 0.0, -0.3, false);
                go(&mut g, 0.6, 0.3, true);
                go(&mut g, 0.6, -0.3, false);
                assert!(!g.sports.portal, "Welt {k}, Mauer {i}: Ein Strich ist kein X");
                go(&mut g, 0.0, 0.3, true);
                hold(&mut g, 5, Input::default());
                if g.sports.portal {
                    (0..200).for_each(|_| g.step(&Pad::default()));
                    assert!(g.home);
                    done += 1;
                    break;
                }
            }
        }
        assert!(done >= 3, "nur {done} Mauern");
    }

    /// Sprühdosen kommen aus dem Boden; Graffiti haften an Mauern und Felsen und fallen mit den Steinen.
    #[test]
    fn walls_and_rocks_can_be_tagged() {
        let mut cans = 0;
        for k in 0..6 {
            let mut g = Game::new(k);
            for i in 0..7 {
                g.player.pos = vec3(i as f32 * 1.6 - 6.0, 0.0, 2.0);
                g.player.pos.y = g.world.height(g.player.pos.x, 2.0);
                hold(&mut g, 320, Input { dig: true, ..Default::default() });
                hold(&mut g, 110, Input::default());
            }
            cans += (g.sports.spray > 0) as i32;
        }
        assert!(cans >= 5, "nur in {cans} von 6 Welten eine Dose");

        let (mut walls, mut rocks) = (0, 0);
        for k in 0..4 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            g.sports.spray = 99;
            for i in 0..18.min(g.things.walls.len()) {
                let (p, yaw, soft, high) = { let q = &g.things.walls[i]; (q.pos, q.yaw, q.weak, q.high) };
                face(&mut g, p, yaw, 1.0);
                g.sports.tool = Tool::Can;
                if high < 1.5 || !matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Spray(_, On::Wall(n))) if n == i) {
                    continue;
                }
                motif(&mut g);
                let tag = g.things.walls[i].paint.last().unwrap_or_else(|| panic!("Welt {k}: Mauer {i} ohne Bild"));
                assert!(tag.cells.len() > 40, "Bild hat nur {} Felder", tag.cells.len());
                walls += 1;
                if soft {
                    let n: usize = g.things.walls[i].paint.iter().map(|d| d.cells.len()).sum();
                    g.sports.tool = Tool::Hammer;
                    hold(&mut g, 340, Input { act: true, ..Default::default() });
                    hold(&mut g, 80, Input::default());
                    let left: usize = g.things.walls[i].paint.iter().map(|d| d.cells.len()).sum();
                    assert!(left * 4 < n, "Farbe schwebt: {left} von {n}");
                }
            }
            let mut near: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Rock).map(|p| p.pos).collect();
            // Feste Reihenfolge, damit jeder Lauf gleich ist
            near.sort_by(|a, b| a.length().total_cmp(&b.length()));
            for p in near.into_iter().take(40) {
                face(&mut g, p, 0.4, 1.2);
                let n = g.sports.tags;
                if matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Spray(_, On::Plant(_)))) {
                    motif(&mut g);
                    assert_eq!(g.sports.tags, n + 1, "Welt {k}: Fels bei {p}");
                    rocks += 1;
                }
            }
        }
        println!("{walls} Mauern und {rocks} Felsen besprüht");
        assert!(walls >= 12 && rocks >= 20);
    }

    /// Büsche geben die Säge her, Brücken tragen, bis sie zersägt sind; danach fällt niemand in den Tod.
    #[test]
    fn bridges_can_be_sawn() {
        let (mut crossed, mut sawn) = (0, 0);
        for k in 0..8 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let mut bushes: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Bush).map(|p| p.pos).collect();
            // Feste Reihenfolge, damit jeder Lauf gleich ist
            bushes.sort_by(|a, b| a.length().total_cmp(&b.length()));
            for p in bushes.into_iter().take(60) {
                if g.sports.saw {
                    break;
                }
                face(&mut g, p, 0.0, 1.0);
                if matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Search(..))) {
                    hold(&mut g, 20, Input { act: true, ..Default::default() });
                    hold(&mut g, 130, Input::default());
                }
            }
            assert!(g.sports.saw && g.sports.searched <= 6, "Welt {k}: Säge erst nach {} Büschen", g.sports.searched);
            for i in 0..g.things.bridges.len().min(4) {
                let (a, b) = (g.things.bridges[i].a, g.things.bridges[i].b);
                let d = flat(b - a).normalize();
                let mid = (a + b) / 2.0;
                assert!(g.world.height(mid.x, mid.z) < mid.y - 6.0, "Brücke ohne Schlucht");
                // Langsam hinüber
                g.player = Player::new(&g.world);
                g.player.pos = a - vec3(d.x, 0.0, d.y) * 0.2;
                g.stream(usize::MAX);
                let mut low = f32::MAX;
                for _ in 0..120 * 5 {
                    let q = flat(g.player.pos);
                    if (q - flat(a)).dot(d) > flat(b - a).length() + 0.3 {
                        break;
                    }
                    let aim = flat(b) + d - q;
                    g.step_world(&Input { dir: aim.normalize(), ..Default::default() });
                    low = low.min(g.player.pos.y - a.y.min(b.y));
                }
                assert!(low > -0.5, "Welt {k}: auf Brücke {i} um {low} m eingesunken");
                crossed += 1;
                // Auf der Brücke stehend durchsägen
                // Eine Ente im Rucksack darf die Säge nicht verdrängen; gesprungen wird ein andermal
                g.sports.cord = false;
                g.sports.ducks = 1;
                g.player.pos = a.lerp(b, 0.5) + Vec3::Y * 0.1;
                g.player.vel = Vec3::ZERO;
                g.player.face = d;
                hold(&mut g, 40, Input::default());
                assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Saw(n)) if n == i), "Welt {k}: keine Säge an Brücke {i}: {:?}", g.player.state);
                hold(&mut g, 300, Input { act: true, ..Default::default() });
                assert!(g.things.bridges[i].broken());
                for _ in 0..400 {
                    g.step_world(&Input { dir: d, ..Default::default() });
                    check(&g, &format!("Welt {k}, Brücke {i}"));
                }
                sawn += 1;
            }
        }
        println!("{crossed} Brücken überquert, {sawn} zersägt");
        assert!(sawn >= 8);
    }

    /// Graben geht überall an Land, und regelmäßig kommt eine Goldmünze zum Vorschein.
    #[test]
    fn digging_finds_gold() {
        let (mut holes, mut coins) = (0, 0);
        for k in 0..8 {
            let mut g = Game::new(k);
            g.things = Things::default();
            for i in 0..14 {
                // Jedes Mal ein Stück weiter, dann drei Stiche
                g.player.pos = vec3(i as f32 * 1.5 - 9.0 + k as f32 * 0.137, 0.0, 2.0);
                g.player.pos.y = g.world.height(g.player.pos.x, 2.0);
                g.player.vel = Vec3::ZERO;
                g.player.face = vec2(0.0, -1.0);
                for _ in 0..(120.0 * 2.5) as i32 {
                    g.step_world(&Input { dig: true, ..Default::default() });
                }
                for _ in 0..100 {
                    g.step_world(&Input::default());
                }
            }
            assert_eq!(g.sports.holes, 14, "Welt {k}");
            assert_eq!(g.sports.coins, g.sports.found_coins);
            // Ein fertiges Loch gibt nichts mehr her
            let before = g.sports.holes;
            for _ in 0..600 {
                g.step_world(&Input { dig: true, ..Default::default() });
            }
            assert_eq!(g.sports.holes, before);
            holes += g.sports.holes;
            assert!(g.sports.grate, "Welt {k}: kein Grillrost");
            coins += g.sports.found_coins;
        }
        println!("{coins} Goldmünzen in {holes} Löchern");
        assert!((holes / 8..holes / 2).contains(&coins));
    }

    #[test]
    fn flowers_can_be_picked() {
        let mut g = Game::new(3);
        g.things = Things::default();
        let find = |g: &Game| g.world.chunks.values().flat_map(|c| &c.props).find(|p| {
            p.kind == crate::world::PropKind::Flower && g.world.tree_near(p.pos, vec2(0.0, 1.0)).is_none()
        }).unwrap().pos;
        let at = find(&g);
        g.player.pos = at + vec3(0.0, 0.0, 0.4);
        for i in 0..130 { g.step_world(&Input { act: i < 5, ..Default::default() }); }
        assert_eq!(g.sports.flowers, 1);
        assert!(g.world.flower_near(at).is_none_or(|(_, p)| p != at));
    }

    /// Vom Start aus sind alle drei Ziele nah und nicht verdeckt.
    #[test]
    fn first_goals_are_in_sight() {
        for k in 0..12 {
            let mut g = Game::new(k);
            g.stream(usize::MAX);
            let eye = vec3(0.0, g.world.height(0.0, 6.0) + 3.0, 6.0);
            for kind in [Kind::Soccer, Kind::Golf, Kind::Basket] {
                let s = g.world.sites_near(Vec2::ZERO, 45.0).into_iter().find(|s| s.kind == kind).expect("Platz fehlt");
                let to = vec3(s.target().x, s.h + 1.6, s.target().y);
                for i in 1..40 {
                    let q = eye.lerp(to, i as f32 / 40.0);
                    assert!(q.y > g.world.height(q.x, q.z), "{kind:?} bei Welt {k} von Gelände verdeckt");
                    let tree = g.world.chunks.values().flat_map(|c| &c.props).any(|p| p.solid() > 0.0 && flat(p.pos - q).length() < 1.5);
                    assert!(!tree, "{kind:?} bei Welt {k} von Baum verdeckt");
                }
            }
        }
    }

    /// Alle Plätze einer Sportart in der Umgebung, jeweils mit frischem Spiel davor.
    fn sites(kind: Kind) -> Vec<(Game, crate::world::Site)> {
        let mut out = Vec::new();
        for k in 0..6u32 {
            let probe = World::new(k);
            for s in probe.sites_near(Vec2::ZERO, 200.0).into_iter().filter(|s| s.kind == kind).take(6) {
                let mut g = Game::new(k);
                let p = s.spot() - s.dir * 2.5;
                g.player.pos = vec3(p.x, g.world.height(p.x, p.y), p.y);
                g.player.face = s.dir;
                g.stream(0);
                g.stream(0);
                assert!((g.world.height(s.target().x, s.target().y) - s.h).abs() < 0.01, "Platz nicht eben");
                out.push((g, s));
            }
        }
        assert!(out.len() > 15, "nur {} Plätze", out.len());
        out
    }

    /// Nimmt die Aktionstaste, hält bis zum idealen Druck und lässt los.
    fn play(g: &mut Game, s: &crate::world::Site) {
        for _ in 0..240 {
            let near = g.things.balls.iter().any(|b| b.kind == s.kind && b.pos.distance(g.player.pos) < 1.3);
            if near { break; }
            g.step_world(&Input { dir: s.dir, ..Default::default() });
        }
        if s.kind == Kind::Basket {
            for i in 0..20 { g.step_world(&Input { act: i < 5, ..Default::default() }); }
        }
        for _ in 0..400 {
            g.step_world(&Input { act: true, ..Default::default() });
            let ideal = g.sports.ideal(&g.world, &g.player, &g.things);
            if let (Some((i, _)), Some(k)) = (ideal, g.sports.charging())
                && (i - k).abs() < 0.03 {
                    break;
                }
        }
        for _ in 0..600 { g.step_world(&Input::default()); }
    }

    #[test]
    fn balls_can_be_scored() {
        for (kind, index) in [(Kind::Basket, 2)] {
            let (mut ok, mut n) = (0, 0);
            for (mut g, s) in sites(kind) {
                play(&mut g, &s);
                n += 1;
                ok += (g.sports.hits[index] == 1 && g.sports.points >= 10) as i32;
            }
            println!("{kind:?}: {ok} von {n} verwandelt");
            assert!(ok * 100 >= n * 90, "{kind:?}: {ok} von {n}");
        }
    }

    #[test]
    fn nobody_runs_through_a_goal() {
        use crate::sports::{GOAL_DEEP, GOAL_HALF};
        for (mut g, s) in sites(Kind::Soccer) {
            g.things.balls.clear();
            g.things.crates.clear();
            let u = vec2(-s.dir.y, s.dir.x);
            let mid = s.target() + s.dir * GOAL_DEEP / 2.0;
            // Von hinten und von beiden Seiten hält das Netz, auch im vollen Lauf
            for (from, d) in [(mid + s.dir * 3.0, -s.dir), (mid + u * 4.5, -u), (mid - u * 4.5, u)] {
                g.player.enter(State::Ground);
                (g.player.pos, g.player.vel) = (vec3(from.x, g.world.height(from.x, from.y), from.y), Vec3::ZERO);
                for _ in 0..240 {
                    g.step_world(&Input { dir: d, run: true, ..Default::default() });
                    let r = flat(g.player.pos) - s.target();
                    assert!(!(r.dot(u).abs() < GOAL_HALF && (0.0..GOAL_DEEP).contains(&r.dot(s.dir))), "durchs Netz");
                }
            }
            // Von vorn geht es hinein, aber hinten nicht hinaus, und wieder zurück
            let from = s.target() - s.dir * 3.0;
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (vec3(from.x, g.world.height(from.x, from.y), from.y), Vec3::ZERO);
            let depth = |g: &Game| (flat(g.player.pos) - s.target()).dot(s.dir);
            (0..240).for_each(|_| g.step_world(&Input { dir: s.dir, run: true, ..Default::default() }));
            assert!((0.5..GOAL_DEEP).contains(&depth(&g)), "{}", depth(&g));
            (0..120).for_each(|_| g.step_world(&Input { dir: -s.dir, run: true, ..Default::default() }));
            assert!(depth(&g) < -1.0);
            // Von oben trägt das Dachnetz, von innen springt niemand hindurch
            g.player.enter(State::Air);
            (g.player.pos, g.player.vel) = (vec3(mid.x, s.h + 6.0, mid.y), Vec3::ZERO);
            (0..240).for_each(|_| g.step_world(&Input::default()));
            assert!((g.player.pos.y - s.h - 2.2).abs() < 0.1, "durchs Dachnetz: {}", g.player.pos.y - s.h);
            g.player.enter(State::Ground);
            (g.player.pos, g.player.vel) = (vec3(mid.x, s.h, mid.y), Vec3::ZERO);
            for k in 0..360 {
                g.step_world(&Input { jump: k % 60 == 0, jump_held: true, ..Default::default() });
                assert!(g.player.pos.y < s.h + 1.0, "von innen durchs Dach");
            }
        }
    }

    /// Durch einen Fußball geht es nie: weder langsam noch rennend, auch nicht, wenn er festklemmt.
    #[test]
    fn balls_are_solid() {
        for seed in 0..3 {
            let s = World::new(seed).sites_near(Vec2::ZERO, 200.0).into_iter().find(|s| s.kind == Kind::Soccer).unwrap();
            for (run, pace, wedged) in [(false, 0.3, false), (false, 1.0, false), (true, 1.0, false), (false, 1.0, true), (true, 1.0, true)] {
                let mut g = Game::new(seed);
                let q = s.spot();
                g.player.pos = vec3(q.x, s.h, q.y) - vec3(s.dir.x, 0.0, s.dir.y) * 2.0;
                (0..3).for_each(|_| g.stream(usize::MAX));
                g.things.balls.retain(|b| b.kind == Kind::Soccer && flat(b.pos).distance(q) < 1.0);
                assert_eq!(g.things.balls.len(), 1);
                g.things.crates.clear();
                let mut near = f32::MAX;
                for _ in 0..360 {
                    if wedged {
                        // Unverrückbar wie in einer Ecke
                        let b = &mut g.things.balls[0];
                        b.pos = vec3(q.x, s.h + b.r, q.y);
                        b.vel = Vec3::ZERO;
                        b.cooldown = 1.0;
                    }
                    g.step_world(&Input { dir: s.dir * pace, run, ..Default::default() });
                    let b = &g.things.balls[0];
                    if b.pos.y - b.r < g.player.pos.y + 1.5 {
                        near = near.min(flat(b.pos).distance(flat(g.player.pos)));
                    }
                }
                println!("{run} {pace} {wedged}: {near:.3}");
                // Halbmesser von Figur und Ball: 0,59 m
                assert!(near > 0.55, "Tempo {pace}, rennt {run}, klemmt {wedged}: {near} m an der Ballmitte");
            }
        }
    }

    /// Wo eine Wasserfläche endet, ist Ufer: Nirgends steht sie als Stufe über einem trockenen Abgrund.
    #[test]
    fn water_never_ends_in_the_air() {
        std::thread::scope(|sc| (0..4).for_each(|t| { sc.spawn(move || {
            for seed in (0..12).skip(t).step_by(4) {
                let w = World::new(seed);
                const R: i32 = 170;
                let n = (2 * R + 2) as usize;
                let pts: Vec<(f32, f32)> = (-R..=R + 1).flat_map(|z| (-R..=R + 1).map(move |x| (x, z))).map(|(x, z)| { let p = w.point(x, z); (p.h - w.water(x as f32, z as f32), p.rim - p.h) }).collect();
                let at = |x: i32, z: i32| pts[z as usize * n + x as usize];
                // Dieselbe Regel wie beim Zeichnen
                let wet = |x: i32, z: i32| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(a, b)| { let q = at(x + a, z + b); q.0 < 0.0 && q.1 < 1.0 });
                let m = n as i32 - 1;
                let (mut bad, mut first) = (0, None);
                for (x, z) in (1..m).flat_map(|z| (1..m).map(move |x| (x, z))) {
                    for (a, b) in [((x - 1, z), (0, 1)), ((x, z - 1), (1, 0))] {
                        // Gemeinsame Kante zweier Felder, beide Enden unter dem Wasserspiegel
                        if wet(x, z) != wet(a.0, a.1) && at(x, z).0 < -0.05 && at(x + b.0, z + b.1).0 < -0.05 {
                            bad += 1;
                            first.get_or_insert((x - R, z - R));
                        }
                    }
                }
                println!("Welt {seed}: {bad} Wasserkanten in der Luft {first:?}");
                assert!(bad == 0, "Welt {seed}: {bad} Wasserkanten in der Luft, zuerst bei {first:?}");
            }
        }); }));
    }

    /// Seen haben Seerosen und Pflanzen am Grund, alles im Wasser und nichts ragt heraus.
    #[test]
    fn lakes_have_plants() {
        for seed in 0..5 {
            let mut g = Game::new(seed);
            let t = g.world.places().tower.pos;
            g.player.pos = t;
            (0..6).for_each(|_| g.stream(usize::MAX));
            let all: Vec<_> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.wet() && p.kind != PropKind::Shells).copied().collect();
            let count = |k: PropKind| all.iter().filter(|p| p.kind == k).count();
            println!("Welt {seed}: {} Seerosen, {} Büschel, {} Ranken", count(PropKind::Lily), count(PropKind::Weed), count(PropKind::Kelp));
            println!("Welt {seed}: {} Felsen, {} Steinhaufen", count(PropKind::Boulder), count(PropKind::Pebbles));
            assert!(count(PropKind::Boulder) > 8 && count(PropKind::Pebbles) > 12, "Welt {seed}: Grund ohne Steine");
            assert!(count(PropKind::Lily) > 5 && count(PropKind::Weed) > 10, "Welt {seed} zu kahl");
            for p in &all {
                let h = g.world.height(p.pos.x, p.pos.z);
                assert!(h < WATER - 0.4);
                if p.kind != PropKind::Lily {
                    let tall = match p.kind { PropKind::Kelp => 2.1, PropKind::Pebbles => 0.3, _ => 1.0 };
                    assert!(p.pos.y + tall * crate::models::scale(p) < WATER, "ragt heraus");
                }
            }
        }
    }

    #[test]
    fn soccer_goals_count_once() {
        let (mut ok, mut n) = (0, 0);
        for (mut g, s) in sites(Kind::Soccer) {
            // Anlauf, nach dem Schuss stehen bleiben
            for _ in 0..600 {
                let dir = if g.player.kicks == 0 { s.dir } else { Vec2::ZERO };
                g.step_world(&Input { dir, run: true, ..Default::default() });
            }
            n += 1;
            ok += (g.sports.hits[0] == 1) as i32;
            assert!(g.sports.hits[0] <= 1, "Tor doppelt gezählt");
        }
        println!("Fußball: {ok} von {n} verwandelt");
        assert!(ok * 100 >= n * 85, "{ok} von {n}");
    }

    #[test]
    fn landscape_has_everything() {
        for k in 0..8u32 {
            let w = World::new(k);
            let (mut lake, mut island, mut gorge, mut cliff, mut n) = (0, 0, 0, 0, 0);
            for (x, z) in (-60..60).flat_map(|x| (-60..60).map(move |z| (x * 4, z * 4))) {
                let p = w.point(x, z);
                let q = w.point(x + 1, z);
                n += 1;
                lake += (p.h < 0.0) as i32;
                gorge += (p.rim - p.h > 5.0) as i32;
                cliff += ((p.rim - q.rim).abs() > 1.5) as i32;
                let around = |r: i32| (0..8).filter(|a| { let v = Vec2::from_angle(*a as f32 * 0.785) * r as f32; w.point(x + v.x as i32, z + v.y as i32).h < 0.0 }).count();
                island += (p.h > 0.9 && around(12) >= 7) as i32;
            }
            println!("seed {k}: See {}% Insel {island} Schlucht {gorge} Klippe {cliff}", lake * 100 / n);
            assert!((3..45).contains(&(lake * 100 / n)) && island > 0 && gorge > 20 && cliff > 40);
        }
    }
}
