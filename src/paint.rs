//! Farbkleckse und Graffiti: findet Oberflächen und legt Bilder passgenau darauf.

use crate::models::{self, Item, Library, Model};
use crate::relics::{THICK, Wall};
use crate::sports::{BOARD, RING_H};
use crate::things::{Ball, Crate, Duck, HALF, Things, flat};
use crate::world::{Prop, PropKind, World, chunk_of};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::sync::LazyLock;

/// Bilder im Atlas: erst Kleckse (Farben x Formen), dann Graffiti.
pub const COLORS: usize = 6;
pub const SPLATS: usize = COLORS * 2;
pub const TAGS: usize = 8;
/// Zwei Schlammspritzer dahinter
pub const MUD: usize = SPLATS + TAGS;
/// Farben der Sprühdose, als runde Tupfer
pub const TINT: usize = MUD + 2;
pub const TINTS: usize = 10;
/// So viele Felder hat ein gesprühter Strich höchstens.
const STROKE: usize = 200;

type Cell = ([Vec3; 4], [Vec2; 4]);

/// Ein Bild aus kleinen Feldern, die der Oberfläche folgen.
#[derive(Clone)]
pub struct Decal {
    pub cells: Vec<Cell>,
    pub art: usize,
}

/// Was getroffen wurde. Die Nummern gelten nur bis zum nächsten Schritt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum On {
    Ground,
    Plant(PropKind),
    Board,
    /// Garage oder Sprungturm
    Build,
    Vehicle(usize),
    Wall(usize),
    Wreck(usize),
    Crate(usize),
    Ball(usize),
    Duck(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub at: Vec3,
    pub n: Vec3,
    pub on: On,
}

static PLANTS: LazyLock<Library> = LazyLock::new(Library::new);
static DUCK: LazyLock<Model> = LazyLock::new(|| models::item(Item::Duck));

/// Lage eines Gewächses, genau wie gezeichnet.
fn plant_frame(p: &Prop) -> Mat4 {
    Mat4::from_scale_rotation_translation(Vec3::splat(models::scale(p)), models::turn(p), p.pos - Vec3::Y * 0.05)
}

pub fn crate_frame(c: &Crate) -> Mat4 {
    let x = (Vec3::X - c.up * c.up.x).normalize();
    let z = x.cross(c.up);
    Mat4::from_cols(x.extend(0.0), c.up.extend(0.0), z.extend(0.0), (c.pos + Vec3::Y * HALF).extend(1.0))
}

pub fn ball_frame(b: &Ball) -> Mat4 {
    Mat4::from_rotation_translation(b.rot, b.pos)
}

pub fn duck_frame(d: &Duck) -> Mat4 {
    // Auf dem Wasser schaukeln, an Land liegen
    let rock = if d.afloat { vec2((d.t * 2.1).sin(), (d.t * 2.9).cos()) * 0.09 } else { Vec2::ZERO };
    let rot = Quat::from_rotation_y(d.yaw) * Quat::from_rotation_x(rock.x) * Quat::from_rotation_z(rock.y);
    let up = if d.afloat { 0.0 } else { 0.05 };
    Mat4::from_scale_rotation_translation(Vec3::splat(1.35), rot, d.pos + Vec3::Y * up)
}

/// Strecke gegen Quader: Anteil 0..1 und Normale.
fn hit_box(a: Vec3, b: Vec3, mid: Vec3, half: Vec3) -> Option<(f32, Vec3)> {
    let (o, d) = (a - mid, b - a);
    let (mut t0, mut t1, mut n) = (0.0f32, 1.0f32, Vec3::ZERO);
    for (k, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        if d[k].abs() < 1e-7 {
            if o[k].abs() > half[k] {
                return None;
            }
            continue;
        }
        let s = d[k].signum();
        let (near, far) = ((-s * half[k] - o[k]) / d[k], (s * half[k] - o[k]) / d[k]);
        if near > t0 {
            t0 = near;
            n = -axis * s;
        }
        t1 = t1.min(far);
    }
    (t0 <= t1 && n != Vec3::ZERO).then_some((t0, n))
}

fn hit_ball(a: Vec3, b: Vec3, mid: Vec3, r: f32) -> Option<(f32, Vec3)> {
    let (o, d) = (a - mid, b - a);
    let (p, q) = (o.dot(d) / d.length_squared(), (o.length_squared() - r * r) / d.length_squared());
    let t = -p - (p * p - q).max(-1.0).sqrt();
    (t.is_finite() && (0.0..=1.0).contains(&t)).then(|| (t, (o + d * t) / r))
}

/// Strecke gegen einen Körper in seiner eigenen Lage.
fn hit_model(m: &Model, frame: Mat4, a: Vec3, b: Vec3) -> Option<(f32, Vec3)> {
    let back = frame.inverse();
    let (a, b) = (back.transform_point3(a), back.transform_point3(b));
    let d = b - a;
    let mut best: Option<(f32, Vec3)> = None;
    for t in m.i.as_chunks::<3>().0 {
        let [p, q, r] = [t[0], t[1], t[2]].map(|k| m.v[k as usize].pos);
        let (e, f) = (q - p, r - p);
        let h = d.cross(f);
        let det = e.dot(h);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = a - p;
        let u = s.dot(h) / det;
        let c = s.cross(e);
        let v = d.dot(c) / det;
        let l = f.dot(c) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&l) && best.is_none_or(|(x, _)| l < x) {
            best = Some((l, e.cross(f)));
        }
    }
    best.map(|(l, n)| (l, frame.transform_vector3(if n.dot(d) > 0.0 { -n } else { n }).normalize_or(Vec3::Y)))
}

fn hit_wall(w: &Wall, a: Vec3, b: Vec3) -> Option<(f32, Vec3)> {
    let frame = w.frame();
    let back = frame.inverse();
    let (a, b) = (back.transform_point3(a), back.transform_point3(b));
    w.blocks
        .iter()
        .filter(|q| !q.gone)
        // Fugen schließen und Vorderseiten auf eine Ebene legen, damit Bilder heil bleiben
        .filter_map(|q| hit_box(a, b, q.at, vec3(q.half.x + 0.014, q.half.y + 0.014, THICK)))
        .min_by(|p, q| p.0.total_cmp(&q.0))
        .map(|(t, n)| (t, frame.transform_vector3(n)))
}

fn hit_ground(w: &World, a: Vec3, b: Vec3) -> Option<(f32, Vec3)> {
    let above = |t: f32| { let p = a.lerp(b, t); p.y - w.height(p.x, p.z) };
    if above(0.0) < 0.0 {
        return None;
    }
    let n = ((b - a).length() / 0.25).ceil().max(1.0) as i32;
    let k = (1..=n).find(|k| above(*k as f32 / n as f32) < 0.0)?;
    let (mut lo, mut hi) = ((k - 1) as f32 / n as f32, k as f32 / n as f32);
    for _ in 0..10 {
        let m = (lo + hi) / 2.0;
        if above(m) < 0.0 { hi = m } else { lo = m }
    }
    let p = a.lerp(b, lo);
    let g = w.sample(p.x, p.z).2;
    Some((lo, vec3(-g.x, 1.0, -g.y).normalize()))
}

impl Things {
    /// Erste Oberfläche auf der Strecke von `a` nach `b`; `only` schränkt auf ein Ziel ein.
    pub fn trace(&self, w: &World, a: Vec3, b: Vec3, only: Option<On>) -> Option<Contact> {
        let mut best: Option<(f32, Vec3, On)> = None;
        let mut take = |h: Option<(f32, Vec3)>, on: On| {
            if let Some((t, n)) = h
                && best.is_none_or(|(x, _, _)| t < x) {
                    best = Some((t, n, on));
                }
        };
        let want = |on: On| only.is_none_or(|o| o == on);
        let d = b - a;
        // Abstand eines Punkts von der Strecke
        let off = |p: Vec3| (p - a - d * ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)).length();
        if want(On::Ground) {
            take(hit_ground(w, a, b), On::Ground);
        }
        if only.is_none() || matches!(only, Some(On::Plant(_))) {
            let (cx, cz) = chunk_of(a.x, a.z);
            for c in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))).filter_map(|k| w.chunks.get(&k)) {
                for p in &c.props {
                    let reach = match p.kind {
                        PropKind::Tree | PropKind::Fruit | PropKind::Autumn | PropKind::Pine => 7.5,
                        PropKind::Rock | PropKind::Bush | PropKind::Stump => 1.8,
                        _ => continue,
                    };
                    if want(On::Plant(p.kind)) && off(p.pos) < reach {
                        take(hit_model(PLANTS.get(Library::index(p.kind, p.seed), true), plant_frame(p), a, b), On::Plant(p.kind));
                    }
                }
            }
        }
        if want(On::Board) {
            for s in w.sites_near(flat(a), 16.0 + d.length()).iter().filter(|s| s.kind == crate::things::Kind::Basket) {
                let q = s.target() + s.dir * (BOARD.z + 0.05);
                let yaw = s.dir.x.atan2(s.dir.y);
                let frame = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), vec3(q.x, s.h + RING_H + 0.35, q.y));
                let back = frame.inverse();
                let h = hit_box(back.transform_point3(a), back.transform_point3(b), Vec3::ZERO, vec3(BOARD.x, BOARD.y, 0.05));
                take(h.map(|(t, n)| (t, frame.transform_vector3(n))), On::Board);
            }
        }
        if want(On::Build) {
            for (m, frame, r) in &self.builds {
                if off(frame.w_axis.truncate()) < *r {
                    take(hit_model(m, *frame, a, b), On::Build);
                }
            }
            // Geschlossenes Tor
            if let Some(g) = self.garage.as_ref().filter(|g| g.t < 0.5 && off(g.spot.pos) < 5.0) {
                let frame = g.spot.frame();
                let back = frame.inverse();
                let h = hit_box(back.transform_point3(a), back.transform_point3(b), vec3(0.0, 1.35, 0.25), vec3(2.0, 1.35, 0.06));
                take(h.map(|(t, n)| (t, frame.transform_vector3(n))), On::Build);
            }
        }
        for (i, q) in self.vehicles.iter().enumerate().filter(|(i, q)| want(On::Vehicle(*i)) && off(q.pos) < 3.0) {
            take(hit_model(q.model(), q.frame(), a, b), On::Vehicle(i));
        }
        for (i, q) in self.walls.iter().enumerate().filter(|(i, q)| want(On::Wall(*i)) && off(q.pos) < 4.0) {
            take(hit_wall(q, a, b), On::Wall(i));
        }
        for (i, q) in self.wrecks.iter().enumerate().filter(|(i, q)| want(On::Wreck(*i)) && off(q.pos) < 2.8) {
            take(hit_model(&q.model, q.frame(), a, b), On::Wreck(i));
        }
        for (i, q) in self.crates.iter().enumerate().filter(|(i, q)| want(On::Crate(*i)) && off(q.pos) < 2.0) {
            let frame = crate_frame(q);
            let back = frame.inverse();
            let h = hit_box(back.transform_point3(a), back.transform_point3(b), Vec3::ZERO, Vec3::splat(HALF));
            take(h.map(|(t, n)| (t, frame.transform_vector3(n))), On::Crate(i));
        }
        for (i, q) in self.balls.iter().enumerate().filter(|(i, q)| want(On::Ball(*i)) && !q.held) {
            take(hit_ball(a, b, q.pos, q.r), On::Ball(i));
        }
        for (i, q) in self.ducks.iter().enumerate().filter(|(i, q)| want(On::Duck(*i)) && off(q.pos) < 0.9) {
            take(hit_model(&DUCK, duck_frame(q), a, b), On::Duck(i));
        }
        best.map(|(t, n, on)| Contact { at: a + d * t, n, on })
    }

    /// Legt ein Bild auf die getroffene Oberfläche. `dir` zeigt ins Material, `half` ist die halbe Größe.
    pub fn stamp(&mut self, w: &World, c: &Contact, dir: Vec3, half: Vec2, art: usize, grid: usize) -> bool {
        let z = -dir.normalize_or(-Vec3::Y);
        // Rechts und oben aus Sicht des Betrachters
        let up = if z.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let x = up.cross(z).normalize();
        let y = z.cross(x);
        let reach = 0.18 + half.max_element() * 0.7;
        let node = |i: usize, j: usize| {
            let uv = vec2(i as f32, j as f32) / grid as f32;
            let q = c.at + x * (uv.x * 2.0 - 1.0) * half.x + y * (1.0 - uv.y * 2.0) * half.y;
            self.trace(w, q + z * reach, q - z * reach, Some(c.on)).map(|h| (h.at + h.n * 0.012, uv))
        };
        let nodes: Vec<_> = (0..=grid).flat_map(|j| (0..=grid).map(move |i| (i, j))).map(|(i, j)| node(i, j)).collect();
        let back = self.frame(c.on).inverse();
        // Über Kanten hinweg wird nicht gespannt
        let limit = (half * 2.0 / grid as f32).length() * 2.2 + 0.03;
        let mut cells = Vec::new();
        for (i, j) in (0..grid).flat_map(|j| (0..grid).map(move |i| (i, j))) {
            let k = j * (grid + 1) + i;
            if let [Some(a), Some(b), Some(c), Some(d)] = [nodes[k], nodes[k + 1], nodes[k + grid + 2], nodes[k + grid + 1]]
                && a.0.distance(c.0).max(b.0.distance(d.0)) < limit {
                    cells.push(([a.0, b.0, c.0, d.0].map(|p| back.transform_point3(p)), [a.1, b.1, c.1, d.1]));
                }
        }
        if cells.is_empty() {
            return false;
        }
        self.lay(c.on, Decal { cells, art });
        true
    }

    fn coat(&mut self, on: On) -> &mut Vec<Decal> {
        match on {
            On::Ground | On::Plant(_) | On::Board | On::Build => &mut self.paint,
            On::Wall(i) => &mut self.walls[i].paint,
            On::Wreck(i) => &mut self.wrecks[i].paint,
            On::Vehicle(i) => &mut self.vehicles[i].paint,
            On::Crate(i) => &mut self.crates[i].paint,
            On::Ball(i) => &mut self.balls[i].paint,
            On::Duck(i) => &mut self.ducks[i].paint,
        }
    }

    fn lay(&mut self, on: On, d: Decal) {
        let most = if matches!(on, On::Ground | On::Plant(_) | On::Board | On::Build) { 400 } else { 60 };
        let list = self.coat(on);
        if list.len() >= most {
            list.remove(0);
        }
        list.push(d);
    }

    /// Sprüht freihändig einen Tupfer und verbindet ihn mit dem vorigen Punkt desselben Strichs.
    pub fn spray(&mut self, c: &Contact, last: Option<Vec3>, color: usize, r: f32) {
        let back = self.frame(c.on).inverse();
        let up = if c.n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let x = up.cross(c.n).normalize();
        let y = c.n.cross(x);
        // Neuere Striche liegen eine Spur höher
        let p = c.at + c.n * (0.013 + 0.0009 * (self.coat(c.on).len() % 12) as f32);
        let mut cells: Vec<Cell> = Vec::new();
        if let Some(q) = last {
            let q = q + (p - c.at);
            let s = c.n.cross(p - q).normalize_or_zero() * r;
            let (a, b) = (vec2(0.5, 0.0), vec2(0.5, 1.0));
            cells.push(([q + s, p + s, p - s, q - s], [a, a, b, b]));
        }
        cells.push(([p - x * r + y * r, p + x * r + y * r, p + x * r - y * r, p - x * r - y * r], [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)]));
        let cells = cells.into_iter().map(|(p, uv)| (p.map(|p| back.transform_point3(p)), uv));
        let art = TINT + color % TINTS;
        match self.coat(c.on).last_mut() {
            Some(d) if last.is_some() && d.art == art && d.cells.len() < STROKE => d.cells.extend(cells),
            _ => {
                let cells = cells.collect();
                self.lay(c.on, Decal { cells, art });
            }
        }
    }

    /// Lage, relativ zu der die Farbe eines Ziels gespeichert ist.
    fn frame(&self, on: On) -> Mat4 {
        match on {
            On::Ground | On::Plant(_) | On::Board | On::Build => Mat4::IDENTITY,
            On::Wall(i) => self.walls[i].frame(),
            On::Wreck(i) => self.wrecks[i].frame(),
            On::Vehicle(i) => self.vehicles[i].frame(),
            On::Crate(i) => crate_frame(&self.crates[i]),
            On::Ball(i) => ball_frame(&self.balls[i]),
            On::Duck(i) => duck_frame(&self.ducks[i]),
        }
    }

    /// Farbe an einem gefällten Baum verschwindet mit ihm.
    pub fn strip(&mut self, tree: Vec3) {
        self.paint.retain(|d| {
            let p = d.cells[0].0[0];
            flat(p).distance(flat(tree)) > 2.6 || p.y < tree.y + 0.2
        });
    }
}
