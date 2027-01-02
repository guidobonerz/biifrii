//! U-Boot: Ein Schalter am Seegrund öffnet eine Luke, darunter liegt eine kleine Garage mit Tauchboot.

use crate::den::Glow;
use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{Bit, Bits, Camera, DT, Game, Pad};
use crate::grotto::{Exit, Under};
use crate::mine::PIT;
use crate::models::{Item, Model};
use crate::park::Tour;
use crate::player::{Gesture, Player, State};
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{World, hash, smooth, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Halbmesser der Luke, Zeit zum Öffnen
const RING: f32 = 1.35;
const OPEN: f32 = 1.8;
/// Halbe Höhe des Rumpfs, so weit bleibt er unter dem Spiegel, Bug und Heck
const HULL: f32 = 0.72;
const AWASH: f32 = 0.22;
const BOW: f32 = 1.35;
const STERN: f32 = -1.25;
/// Tempo voraus, hinauf und hinab
const TOP: f32 = 5.4;
const RISE: f32 = 2.6;
/// Garage: halbe Breite, Höhe, halbe Tiefe; Becken des U-Boots und Einstiegsschacht
const ROOM: Vec3 = vec3(6.2, 3.8, 4.4);
const POOL: (Vec2, Vec2) = (vec2(2.0, 0.0), vec2(2.7, 1.45));
const SHAFT: (Vec2, Vec2) = (vec2(-4.9, 0.0), vec2(0.75, 0.75));
const BODY: f32 = 0.27;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

// ---------- Im See ----------

/// Luke und Schalter am Seegrund.
pub struct Dock {
    pub hatch: Vec3,
    /// Hier geht es am weitesten ins offene Wasser.
    pub dir: Vec2,
    pub switch: Vec3,
    pub open: bool,
    /// 0 zu, 1 offen
    lid: f32,
    /// Liegt das Boot in der Garage? Sonst treibt es hier im See.
    pub home: bool,
    pub sub: Option<(Vec3, f32)>,
}

/// Seegrund: offenes Wasser, keine Schlucht, kein See, der leerlaufen kann.
fn bed(w: &World, p: Vec2) -> f32 {
    let q = w.point(p.x.round() as i32, p.y.round() as i32);
    if q.rim - q.h > 1.0 || w.plugs.iter().any(|k| k.covers(p.x, p.y)) { 9.0 } else { q.h }
}

pub fn find(w: &World) -> Option<Dock> {
    let places = w.places();
    let (mouth, _) = crate::grotto::mouth(w);
    let (boat, tower) = (flat(places.boat.pos), places.tower.place(0.0, 6.0));
    let clear = |p: Vec2| w.salty(p) && w.deep.is_none_or(|d| d.off(p) > 4.0) && boat.distance(p) > 9.0 && tower.distance(p) > 17.0 && flat(mouth).distance(p) > 14.0 && w.river.as_ref().is_none_or(|r| r.off(p) > 9.0) && w.canal.as_ref().is_none_or(|c| c.off(p) > 9.0) && w.surf.is_none_or(|s| flat(s.pos).distance(p) > 24.0);
    let ring = |p: Vec2, r: f32, n: i32| (0..n).map(move |k| p + Vec2::from_angle(k as f32 * TAU / n as f32) * r);
    let fit = |p: Vec2, deep: f32| {
        let h = bed(w, p);
        if h > deep || !clear(p) || !ring(p, 1.8, 8).all(|q| (bed(w, q) - h).abs() < 0.55) || !ring(p, 4.5, 8).all(|q| bed(w, q) < -1.9) || ring(p, 9.0, 12).filter(|q| bed(w, *q) < -1.7).count() < 8 {
            return None;
        }
        // Am längsten freie Strecke voraus
        let run = |d: Vec2| (1..16).take_while(|k| bed(w, p + d * 2.0 * *k as f32) < -1.7).count();
        let dir = (0..16).map(|k| Vec2::from_angle(k as f32 * TAU / 16.0)).max_by_key(|d| run(*d))?;
        let switch = (3..14).map(|k| dir.rotate(Vec2::from_angle(k as f32 * TAU / 16.0))).map(|d| p + d * 4.2).find(|q| { let y = bed(w, *q); y < -1.9 && (y - h).abs() < 1.5 })?;
        let on = |q: Vec2| up3(q, w.height(q.x, q.y));
        Some(Dock { hatch: on(p), dir, switch: on(switch), open: false, lid: 0.0, home: true, sub: None })
    };
    // Am liebsten am Rand des tiefen Beckens, mit freier Fahrt dorthin; sonst im See des Motorboots, dann überall
    let near = w.deep.and_then(|b| {
        let free = |p: Vec2| (1..40).all(|k| bed(w, p.lerp(b.mid, k as f32 / 40.0)) < -1.7);
        [-3.3, -2.8, -2.5].into_iter().find_map(|deep| (5..34).step_by(3).flat_map(|r| ring(b.mid, b.r + r as f32, 40)).filter(|p| free(*p)).find_map(|p| fit(p, deep)))
            .map(|d| Dock { dir: (b.mid - flat(d.hatch)).normalize(), ..d })
    });
    if near.is_some() {
        return near;
    }
    let around = |mid: Vec2, from: i32, to: i32| (from..to).step_by(3).flat_map(move |r| ring(mid, r as f32, (r as f32 * TAU / 4.0) as i32 + 1));
    [-3.3, -2.8].into_iter().find_map(|deep| around(boat, 12, 75).find_map(|p| fit(p, deep)))
        .or_else(|| [-3.3, -2.8, -2.5].into_iter().find_map(|deep| around(Vec2::ZERO, 30, 260).find_map(|p| fit(p, deep))))
}

impl Dock {
    /// Über der offenen Luke und tief genug, um hineinzutauchen.
    fn sucks(&self, p: Vec3, wide: f32, high: f32) -> bool {
        self.lid > 0.9 && flat(p - self.hatch).length() < wide && p.y - self.hatch.y < high
    }

    pub fn builds(&self) -> Vec<(Model, Mat4, f32)> {
        let turn = Mat4::from_rotation_y(yaw_of(self.dir));
        vec![(collar(), Mat4::from_translation(self.hatch) * turn, 3.0), (post(), Mat4::from_translation(self.switch) * Mat4::from_rotation_y(yaw_of(flat(self.switch - self.hatch))), 2.0)]
    }

    /// Lage des U-Boots im See, wenn gerade niemand darin sitzt.
    fn near(&self, p: Vec3) -> bool {
        self.sub.is_some_and(|(q, _)| flat(q - p).length() < 2.3 && (p.y + 0.9 - q.y).abs() < 2.0)
    }
}

pub fn offers(p: &Player, things: &Things, out: &mut Vec<Offer>) {
    let Some(d) = &things.dock else { return };
    if !matches!(p.state, State::Swim | State::Ground) {
        return;
    }
    if !d.open && flat(d.switch - p.pos).length() < 1.6 && p.pos.y - d.switch.y < 1.4 {
        out.insert(0, Offer::Fun(Fun::Lever));
    }
    if d.near(p.pos) {
        out.insert(0, Offer::Fun(Fun::Sub));
    }
}

pub fn hint(g: &Game) -> Option<&'static str> {
    let (p, d) = (&g.player, g.things.dock.as_ref()?);
    if let Some(Tour::Sub(q)) = p.tour {
        return if d.sucks(q.pos, 2.6, 2.3) { Some("AKTION: ZURÜCK IN DIE GARAGE") } else if q.t < 9.0 { Some("SPRINGEN: AUFTAUCHEN. TAUCHEN: SINKEN. AKTION: RAUS") } else if g.world.deep.is_some_and(|b| b.off(flat(q.pos)) < 0.0) && q.pos.y > -5.0 && q.t < 90.0 { Some("UNTER DIR GEHT ES TIEF HINAB. TAUCHEN: SINKEN") } else { None };
    }
    if p.state != State::Swim || !matches!(g.sports.act, Act::None) {
        return None;
    }
    let above = |q: Vec3| flat(q - p.pos).length() < 6.0;
    if !d.open && !p.deep && (above(d.switch) || above(d.hatch)) {
        Some("DA UNTEN BLINKT EIN SCHALTER! TAUCH HINUNTER.")
    } else if d.open && !p.deep && above(d.hatch) {
        Some("DIE LUKE IST OFFEN. TAUCH HINEIN!")
    } else {
        None
    }
}

impl Sports {
    pub fn boarding(&mut self, fun: Fun, p: &mut Player, things: &mut Things) -> Option<Fun> {
        let d = things.dock.as_mut()?;
        match fun {
            Fun::Lever => {
                d.open = true;
                self.noises.extend([Noise::Clang, Noise::Door]);
                self.points += 10;
                self.message = Some(("KLACK! IM SEEGRUND ÖFFNET SICH EINE LUKE! +10".to_string(), 3.4));
            }
            _ => if let Some((pos, yaw)) = d.sub.take() {
                launch(p, pos, yaw);
                self.noises.push(Noise::Clang);
            },
        }
        None
    }
}

/// Eine Fahrt im U-Boot.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dive {
    pub pos: Vec3,
    yaw: f32,
    spin: f32,
    v: f32,
    vy: f32,
    pub t: f32,
    bump: f32,
    pub quit: bool,
}

/// Setzt die Figur ans Steuer.
pub fn launch(p: &mut Player, pos: Vec3, yaw: f32) {
    p.enter(State::Tour);
    (p.vel, p.roll, p.pos, p.face) = (Vec3::ZERO, 0.0, pos, vec2(yaw.sin(), yaw.cos()));
    p.tour = Some(Tour::Sub(Dive { pos, yaw, spin: 0.0, v: 0.0, vy: 0.0, t: 0.0, bump: 0.0, quit: false }));
}

/// Etwas stößt das Boot an.
pub fn shove(p: &mut Player, v: Vec3) {
    if let Some(Tour::Sub(q)) = &mut p.tour {
        q.vy += v.y;
        q.v += flat(v).dot(vec2(q.yaw.sin(), q.yaw.cos()));
        q.spin += 0.9;
    }
}

fn turn_of(q: &Dive) -> Quat {
    Quat::from_rotation_y(q.yaw) * Quat::from_rotation_x((-q.vy * 0.14).clamp(-0.3, 0.3)) * Quat::from_rotation_z((-q.spin * q.v * 0.05).clamp(-0.25, 0.25))
}

/// Höchster Grund unter dem Rumpf; über dem Spiegel, wo er nicht hinkann.
fn keel(w: &World, things: &Things, pos: Vec3, yaw: f32) -> f32 {
    let f = vec2(yaw.sin(), yaw.cos());
    [BOW, 0.0, STERN].into_iter().map(|l| {
        let q = flat(pos) + f * l;
        let (h, rim, _) = w.sample(q.x, q.y);
        let shut = rim - h > 1.0 || w.canal.as_ref().is_some_and(|c| c.rock(up3(q, pos.y + HULL))) || things.frozen(up3(q, pos.y)).is_some();
        if shut { 9.0 } else { h }
    }).fold(f32::MIN, f32::max)
}

pub fn run(g: &mut Game, mut q: Dive) {
    let Some(d) = &mut g.things.dock else { return g.player.enter(State::Air) };
    let docks = d.sucks(q.pos, 2.6, 2.3);
    q.t += DT;
    // Der Tastendruck vom Einsteigen zählt nicht als Aussteigen
    q.quit &= q.t > 0.4;
    q.bump = (q.bump - DT).max(0.0);
    let (up, down) = (g.player.held, g.player.sink);
    let want = g.player.helm.clamp_length_max(1.0);
    let off = if want.length() > 0.1 { (yaw_of(want) - q.yaw + PI).rem_euclid(TAU) - PI } else { 0.0 };
    q.spin += ((off * 2.4).clamp(-1.6, 1.6) - q.spin) * 3.5 * DT;
    let level = g.world.water(q.pos.x, q.pos.z);
    let roof = level - AWASH;
    // Flache Hänge gleitet es hinauf, an einer Felswand ist Schluss
    let (low, step) = (q.pos.y - HULL, q.v.abs() * DT);
    let fits = |k: f32, was: f32| (k + HULL < roof && (k <= low || k - was < 1.6 * step + 0.02)) || k <= was;
    let was = keel(&g.world, &g.things, q.pos, q.yaw);
    // Drehen geht nur, wenn Bug und Heck dabei nicht aufs Ufer geraten
    let yaw = q.yaw + q.spin * DT;
    if fits(keel(&g.world, &g.things, q.pos, yaw), was) { q.yaw = yaw } else { q.spin *= -0.3 }
    let f = vec2(q.yaw.sin(), q.yaw.cos());
    q.v += (TOP * want.length() * off.cos().max(0.12) - q.v) * 1.3 * DT;
    let lift = (up as i32 - down as i32) as f32;
    q.vy += (lift * RISE - q.vy) * 2.6 * DT;
    let next = q.pos + up3(f * q.v * DT, 0.0);
    let was = keel(&g.world, &g.things, q.pos, q.yaw);
    if fits(keel(&g.world, &g.things, next, q.yaw), was) {
        q.pos = next;
    } else {
        if q.v > 1.6 && q.bump <= 0.0 {
            q.bump = 1.5;
            g.sports.noises.push(Noise::Clang);
            g.sports.message = Some(("RUMMS! HIER IST ES ZU FLACH.".to_string(), 1.5));
        }
        q.v *= -0.35;
    }
    q.pos.y += q.vy * DT;
    let floor = keel(&g.world, &g.things, q.pos, q.yaw).min(roof - HULL) + HULL;
    if q.pos.y < floor {
        (q.pos.y, q.vy) = (floor, q.vy.max(0.0));
    }
    if q.pos.y > roof {
        if q.vy > 0.8 {
            g.sports.noises.push(Noise::Plosh);
        }
        (q.pos.y, q.vy) = (roof, q.vy.min(0.0));
    }
    let turn = turn_of(&q);
    let p = &mut g.player;
    p.face = f;
    p.tilt = turn * Quat::from_rotation_y(q.yaw).inverse();
    p.pos = q.pos + turn * SEAT;
    p.vel = up3(f * q.v, 0.0);
    p.steer = (-q.spin * 0.6).clamp(-1.0, 1.0);
    p.deep = q.pos.y < level - 1.1;
    let tail = q.pos + turn * vec3(0.0, 0.0, STERN - 0.3);
    if g.tick % 9 == 0 && (q.v > 0.6 || lift != 0.0) && tail.y < level - 0.3 {
        g.bits.push(Bit { pos: tail, vel: vec3(-f.x * 0.6, 0.9, -f.y * 0.6), life: 1.6, kind: Bits::Bubble });
    }
    if g.tick % 6 == 0 && q.pos.y > roof - 0.1 && q.v > 2.0 {
        g.burst(3, up3(flat(q.pos) + f * BOW, level), 1.2, 1.4, Bits::Drop);
    }
    if !q.quit {
        g.player.tour = Some(Tour::Sub(q));
        return;
    }
    let p = &mut g.player;
    (p.tour, p.tilt, p.steer) = (None, Quat::IDENTITY, 0.0);
    if docks {
        g.sports.garage = Some(true);
        p.enter(State::Swim);
        return;
    }
    // Aussteigen: daneben, wo am meisten Wasser ist
    let side = vec2(f.y, -f.x);
    let to = [side, -side].into_iter().map(|d| flat(q.pos) + d * 1.5).min_by(|a, b| g.world.height(a.x, a.y).total_cmp(&g.world.height(b.x, b.y))).unwrap();
    p.enter(State::Swim);
    p.deep = q.pos.y < level - 1.1;
    p.pos = up3(to, (q.pos.y - 0.9).max(g.world.height(to.x, to.y)));
    p.vel = Vec3::ZERO;
    if let Some(d) = &mut g.things.dock {
        d.sub = Some((q.pos, q.yaw));
    }
    g.sports.noises.push(Noise::Plosh);
}

/// Die Luke schwenkt auf; wer hineintaucht, landet in der Garage.
pub fn update(g: &mut Game) {
    let Some(d) = &mut g.things.dock else { return };
    let was = d.lid;
    if d.open {
        d.lid = (d.lid + DT / OPEN).min(1.0);
    }
    let (at, lid, near) = (d.hatch, d.lid, d.hatch.distance(g.player.pos) < 45.0);
    let inside = d.sucks(g.player.pos, 1.15, 0.95) && g.player.state == State::Swim && matches!(g.sports.act, Act::None);
    if near && lid > 0.0 && g.tick % if lid < 1.0 { 3 } else { 24 } == 0 {
        let h = hash(g.tick, 4, 616);
        let d = Vec2::from_angle(unit(h) * TAU) * RING * unit(h >> 8);
        g.bits.push(Bit { pos: at + up3(d, 0.3), vel: Vec3::Y, life: 3.0, kind: Bits::Bubble });
    }
    if was < 1.0 && lid >= 1.0 {
        g.sports.noises.push(Noise::Clang);
    }
    if inside && g.sports.garage.is_none() {
        g.sports.garage = Some(false);
    }
}

pub fn props(g: &Game, out: &mut Vec<(Item, Mat4)>) {
    let Some(d) = &g.things.dock else { return };
    if d.hatch.distance(g.cam.eye) < 70.0 {
        let base = Mat4::from_translation(d.hatch) * Mat4::from_rotation_y(yaw_of(d.dir));
        let k = smooth(0.0, 1.0, d.lid);
        for s in [0.0, PI] {
            // Zwei Flügel klappen nach außen
            out.push((Item::HatchLid, base * Mat4::from_rotation_y(s) * Mat4::from_translation(vec3(RING, 0.34, 0.0)) * Mat4::from_rotation_z(-2.0 * k)));
        }
        let yaw = yaw_of(flat(d.switch - d.hatch));
        let arm = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(if d.open { 0.8 } else { -0.8 });
        out.push((Item::SwitchArm, Mat4::from_rotation_translation(arm, d.switch + Vec3::Y * 0.86)));
        // Rot blinkt, solange die Luke zu ist, danach leuchtet Grün
        if d.open || g.time.fract() < 0.6 {
            out.push((if d.open { Item::LampGreen } else { Item::LampRed }, Mat4::from_translation(d.switch + Vec3::Y * 1.16)));
        }
    }
    let boat = match g.player.tour {
        Some(Tour::Sub(q)) => Some((Mat4::from_rotation_translation(turn_of(&q), q.pos), q.t * (3.0 + 4.0 * q.v.abs()))),
        _ => d.sub.map(|(at, yaw)| (Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at + Vec3::Y * 0.04 * (g.time * 1.3).sin()), 0.0)),
    };
    if let Some((m, spin)) = boat {
        vessel(m, spin, out);
    }
}

/// Füße der Figur im Boot
const SEAT: Vec3 = vec3(0.0, -0.20, 0.12);

fn vessel(m: Mat4, spin: f32, out: &mut Vec<(Item, Mat4)>) {
    out.push((Item::Sub, m));
    out.push((Item::SubScrew, m * Mat4::from_translation(vec3(0.0, 0.0, STERN - 0.22)) * Mat4::from_rotation_z(spin)));
}

// ---------- Garage ----------

pub struct Garage {
    /// Liegt das Boot im Becken?
    pub home: bool,
    held: bool,
    board: bool,
    out: bool,
    t: f32,
}

/// Werkbank, Regal, Kisten, Fässer: Mitte und halbe Maße
const STUFF: [(Vec2, Vec2); 4] = [(vec2(-1.9, -3.85), vec2(1.3, 0.45)), (vec2(-3.2, 4.0), vec2(1.2, 0.30)), (vec2(5.45, 3.6), vec2(0.60, 0.60)), (vec2(5.5, -3.6), vec2(0.55, 0.55))];

impl Garage {
    pub fn new(home: bool, aboard: bool, p: &mut Player, cam: &mut Camera) -> Self {
        (p.trip, p.roll, p.deep, p.coat, p.pilot, p.vel) = (None, 0.0, false, false, false, Vec3::ZERO);
        p.enter(State::Ground);
        p.tour = None;
        let at = if aboard { vec2(POOL.0.x, -POOL.1.y - 0.55) } else { vec2(SHAFT.0.x + 1.35, 0.0) };
        (p.pos, p.face) = (PIT + up3(at, 0.0), if aboard { -Vec2::Y } else { Vec2::X });
        (cam.yaw, cam.pitch) = (PI / 2.0, 0.34);
        cam.focus = p.pos + Vec3::Y * 1.2;
        cam.eye = cam.focus + vec3(-1.5, 0.8, 0.0);
        Garage { home, held: true, board: false, out: false, t: 0.0 }
    }
}

fn apart(q: Vec2, (mid, half): (Vec2, Vec2)) -> f32 {
    ((q - mid).abs() - half).max(Vec2::ZERO).length()
}

impl Under for Garage {
    fn step(&mut self, p: &mut Player, s: &mut Sports, cam: &mut Camera, _: &mut Vec<Bit>, pad: &Pad) -> Option<Exit> {
        self.t += DT;
        p.gesture = Gesture::None;
        p.lean = Vec2::ZERO;
        if let Some((_, t)) = &mut s.message {
            *t -= DT;
            if *t <= 0.0 {
                s.message = None;
            }
        }
        let press = pad.act && !self.held;
        self.held = pad.act;
        let dir = (cam.right() * pad.mv.x - cam.forward() * pad.mv.y).clamp_length_max(1.0);
        let v = flat(p.vel);
        let v = v + (dir * if pad.run { 4.6 } else { 2.6 } - v) * (1.0 - (-12.0 * DT).exp());
        if dir.length() > 0.1 {
            let turn = p.face.angle_between(dir);
            p.face = Vec2::from_angle(turn * (1.0 - (-14.0 * DT).exp())).rotate(p.face).normalize();
        }
        let old = flat(p.pos - PIT);
        let mut q = old + v * DT;
        for _ in 0..2 {
            for (mid, half) in STUFF.into_iter().chain([POOL, SHAFT]) {
                let near = q.clamp(mid - half, mid + half);
                let d = q - near;
                if d == Vec2::ZERO {
                    let l = q - mid;
                    let gap = half - l.abs();
                    if gap.x < gap.y { q.x = mid.x + (half.x + BODY) * l.x.signum() } else { q.y = mid.y + (half.y + BODY) * l.y.signum() }
                } else if d.length() < BODY {
                    q = near + d.normalize() * BODY;
                }
            }
        }
        let far = vec2(ROOM.x, ROOM.z) - BODY - 0.1;
        q = q.clamp(-far, far);
        p.pos = PIT + up3(q, 0.0);
        p.vel = up3(q - old, 0.0) / DT;
        p.anim += (q - old).length();
        self.board = self.home && apart(q, POOL) < 0.95;
        self.out = !self.board && apart(q, SHAFT) < 1.0;
        cam.yaw += pad.look.x * 2.6 * DT;
        cam.pitch = (cam.pitch + pad.look.y * 1.8 * DT).clamp(-0.2, 1.1);
        cam.fov = 1.05;
        cam.focus += (p.pos + Vec3::Y * 1.2 - cam.focus) * (1.0 - (-10.0 * DT).exp());
        let f = cam.forward();
        let back = -vec3(f.x * cam.pitch.cos(), -cam.pitch.sin(), f.y * cam.pitch.cos());
        let r = vec3(0.3, 0.3, 0.3);
        let (lo, hi) = (PIT + vec3(-ROOM.x, 0.0, -ROOM.z) + r, PIT + ROOM - r);
        let free = (1..=18).map(|k| 0.2 * k as f32).take_while(|l| { let e = cam.focus + back * *l; e.cmpge(lo).all() && e.cmple(hi).all() }).last().unwrap_or(0.3);
        let dist = cam.eye.distance(cam.focus);
        let dist = dist + (free - dist) * (1.0 - (-(if free < dist { 24.0 } else { 3.0 }) * DT).exp());
        cam.eye = (cam.focus + back * dist.min(free + 0.1)).clamp(lo, hi);
        if press && self.board {
            s.noises.push(Noise::Clang);
            return Some(Exit::Sub);
        }
        (press && self.out).then_some(Exit::Dock)
    }

    fn up(&self) -> Vec3 {
        Vec3::Y
    }

    fn offer(&self) -> &'static str {
        if self.board { "INS U-BOOT STEIGEN" } else if self.out { "ZURÜCK IN DEN SEE TAUCHEN" } else { "" }
    }

    fn wet(&self) -> bool {
        false
    }

    fn gloom(&self) -> (f32, Vec3) {
        (0.16, vec3(0.05, 0.10, 0.14))
    }

    fn mark(&self) -> Option<Vec3> {
        if self.board { Some(PIT + up3(POOL.0, 1.9)) } else { self.out.then_some(PIT + up3(SHAFT.0, 0.9)) }
    }

    fn shadow(&self) -> Option<f32> {
        Some(PIT.y + 0.02)
    }

    fn frames(&self, _: f32) -> Vec<(usize, Mat4)> {
        vec![(0, Mat4::from_translation(PIT))]
    }

    fn extras(&self, time: f32) -> Vec<(Item, Mat4)> {
        let mut out = Vec::new();
        if self.home {
            let bob = Quat::from_rotation_y(PI / 2.0) * Quat::from_rotation_z(0.03 * (time * 1.1).sin());
            vessel(Mat4::from_rotation_translation(bob, PIT + up3(POOL.0, 0.02 + 0.04 * (time * 1.4).sin())), 0.0, &mut out);
        }
        out
    }

    fn glows(&self) -> Vec<([Vec3; 4], Glow, f32)> {
        // Zwei Leuchten unter der Decke
        [-2.6, 2.0].into_iter().map(|x| { let c = PIT + vec3(x, ROOM.y - 0.12, 0.0); let (u, v) = (Vec3::X * 0.9, Vec3::Z * 0.16); ([c - u + v, c + u + v, c + u - v, c - u - v], Glow::Pale, 1.1) }).collect()
    }
}

/// Leere Garage: Stahlwände mit Bullaugen, Becken, Werkbank, Regal.
pub fn hall() -> Model {
    let mut m = Model::default();
    let (x, y, z) = (ROOM.x, ROOM.y, ROOM.z);
    let (steel, rib, floor) = (vec3(0.46, 0.56, 0.62), vec3(0.30, 0.38, 0.44), vec3(0.42, 0.44, 0.48));
    let (yellow, dark) = (vec3(0.96, 0.78, 0.20), vec3(0.14, 0.15, 0.18));
    let wet = vec3(0.16, 0.52, 0.70);
    // Boden aus Riffelblech, mit Öffnungen für Becken und Schacht
    const N: i32 = 31;
    const M: i32 = 22;
    for (i, j) in (0..N).flat_map(|i| (0..M).map(move |j| (i, j))) {
        let (a, b) = (vec2(-x + 2.0 * x * i as f32 / N as f32, -z + 2.0 * z * j as f32 / M as f32), vec2(2.0 * x / N as f32, 2.0 * z / M as f32));
        let mid = a + b / 2.0;
        let hole = [POOL, SHAFT].into_iter().any(|q| apart(mid, q) <= 0.0);
        let c = if hole { wet * (0.92 + 0.12 * unit(hash(i, j, 617))) } else { floor * if (i + j) % 2 == 0 { 1.0 } else { 0.93 } };
        let h = if hole { -0.16 } else { 0.0 };
        m.plate([vec3(a.x, h, a.y), vec3(a.x + b.x, h, a.y), vec3(a.x + b.x, h, a.y + b.y), vec3(a.x, h, a.y + b.y)], -Vec3::Y * 9.0, c);
    }
    m.plate([vec3(-x, y, -z), vec3(x, y, -z), vec3(x, y, z), vec3(-x, y, z)], Vec3::Y * 99.0, steel * 0.7);
    // Beckenrand, gelb-schwarz gestreift
    for (mid, half) in [POOL, SHAFT] {
        for s in [-1.0, 1.0] {
            let n = (half.x * 4.0).round() as i32;
            for k in 0..n {
                let w = half.x / n as f32;
                m.cuboid(vec3(mid.x - half.x + w * (2 * k + 1) as f32, -0.04, mid.y + s * half.y), vec3(w, 0.10, 0.08), if k % 2 == 0 { yellow } else { dark });
            }
            let n = (half.y * 4.0).round() as i32;
            for k in 0..n {
                let w = half.y / n as f32;
                m.cuboid(vec3(mid.x + s * half.x, -0.04, mid.y - half.y + w * (2 * k + 1) as f32), vec3(0.08, 0.10, w), if k % 2 == 0 { dark } else { yellow });
            }
        }
    }
    // Wände mit Spanten, Nieten und Bullaugen zum See
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * (x + 0.1), y / 2.0, 0.0), vec3(0.1, y / 2.0, z + 0.2), steel);
        m.cuboid(vec3(0.0, y / 2.0, s * (z + 0.1)), vec3(x, y / 2.0, 0.1), steel);
        for k in 0..7 {
            let p = -x + 0.1 + (2.0 * x - 0.2) * k as f32 / 6.0;
            m.cuboid(vec3(p, y / 2.0, s * (z - 0.05)), vec3(0.09, y / 2.0, 0.08), rib);
            for i in 0..6 {
                m.blob(vec3(p, 0.35 + 0.6 * i as f32, s * (z - 0.14)), Vec3::splat(0.028), 0.0, 1, false, rib * 1.5, 0.0, i);
            }
        }
        m.cuboid(vec3(0.0, 0.10, s * (z - 0.03)), vec3(x, 0.10, 0.04), yellow * 0.9);
        for p in [-3.05, 1.0, 3.0] {
            porthole(&mut m, vec3(p, 2.35, s * (z - 0.02)), vec3(0.0, 0.0, -s));
        }
        porthole(&mut m, vec3(s * (x - 0.02), 2.35, 0.0), vec3(-s, 0.0, 0.0));
    }
    for k in 0..4 {
        m.cuboid(vec3(-4.5 + 3.0 * k as f32, y - 0.10, 0.0), vec3(0.09, 0.10, z), rib);
    }
    // Leiter am Einstiegsschacht
    for s in [-0.24, 0.24] {
        m.rod(vec3(SHAFT.0.x - 0.62, -0.6, s), vec3(SHAFT.0.x - 0.62, 1.05, s), 0.03, 0.03, 7, yellow, 0.0);
        m.rod(vec3(SHAFT.0.x - 0.62, 1.05, s), vec3(SHAFT.0.x - 0.95, 1.05, s), 0.03, 0.03, 7, yellow, 0.0);
    }
    for k in 0..4 {
        m.rod(vec3(SHAFT.0.x - 0.62, -0.1 + 0.28 * k as f32, -0.24), vec3(SHAFT.0.x - 0.62, -0.1 + 0.28 * k as f32, 0.24), 0.022, 0.022, 6, yellow, 0.0);
    }
    // Kran über dem Becken
    m.cuboid(vec3(POOL.0.x, y - 0.32, 0.0), vec3(0.14, 0.12, z), yellow);
    m.rod(vec3(POOL.0.x, y - 0.4, 0.9), vec3(POOL.0.x, 2.75, 0.9), 0.014, 0.014, 5, dark, 0.0);
    m.blob(vec3(POOL.0.x, 2.66, 0.9), vec3(0.09, 0.12, 0.06), 0.0, 2, false, vec3(0.84, 0.24, 0.20), 0.0, 1);
    // Werkbank mit Werkzeug an der Wand
    let (at, half) = STUFF[0];
    let wood = vec3(0.66, 0.47, 0.29);
    m.cuboid(up3(at, 0.86), vec3(half.x, 0.05, half.y), wood);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.cuboid(up3(at + half * vec2(a, b) * 0.9, 0.42), vec3(0.05, 0.42, 0.05), rib);
    }
    m.cuboid(vec3(at.x, 1.62, -z + 0.04), vec3(1.0, 0.42, 0.03), wood * 0.8);
    for k in 0..5 {
        let p = at.x - 0.8 + 0.4 * k as f32;
        m.rod(vec3(p, 1.36, -z + 0.10), vec3(p, 1.70, -z + 0.10), 0.022, 0.022, 6, [vec3(0.84, 0.24, 0.20), vec3(0.22, 0.42, 0.78)][k % 2], 0.0);
        m.cuboid(vec3(p, 1.78, -z + 0.10), vec3(0.05 + 0.02 * (k % 3) as f32, 0.05, 0.025), crate::models::STEEL);
    }
    m.cuboid(up3(at + vec2(-0.7, 0.0), 1.00), vec3(0.24, 0.10, 0.15), vec3(0.84, 0.24, 0.20));
    m.rod(up3(at + vec2(0.5, 0.05), 0.92), up3(at + vec2(0.5, 0.05), 1.02), 0.13, 0.13, 12, crate::models::STEEL, 0.0);
    // Regal mit Taucherhelmen
    let (at, half) = STUFF[1];
    for h in [0.35, 0.95, 1.55] {
        m.cuboid(up3(at, h), vec3(half.x, 0.03, half.y), rib * 1.2);
    }
    for s in [-1.0, 1.0] {
        m.cuboid(up3(at + vec2(s * half.x, 0.0), 0.85), vec3(0.03, 0.85, half.y), rib);
    }
    for (k, h) in [(-0.75, 0.98), (0.0, 0.98), (0.75, 1.58)] {
        let c = up3(at + vec2(k, -0.02), h + 0.20);
        m.blob(c, Vec3::splat(0.20), 0.0, 3, false, vec3(0.86, 0.62, 0.26), 0.0, 3);
        m.disc(c + vec3(0.0, 0.02, -0.19), -Vec3::Z, 0.115, 14, vec3(0.30, 0.62, 0.78), 0.0);
        m.rod(c - Vec3::Y * 0.20, c - Vec3::Y * 0.13, 0.19, 0.17, 14, vec3(0.70, 0.48, 0.20), 0.0);
    }
    for k in 0..4 {
        m.rod(up3(at + vec2(-0.8 + 0.5 * k as f32, 0.0), 0.38), up3(at + vec2(-0.8 + 0.5 * k as f32, 0.0), 0.82), 0.10, 0.10, 11, [vec3(0.95, 0.78, 0.2), vec3(0.25, 0.55, 0.85)][k % 2], 0.0);
    }
    // Kisten und Fass in den Ecken
    let (at, _) = STUFF[2];
    m.cuboid(up3(at, 0.45), vec3(0.50, 0.45, 0.50), wood * 0.9);
    m.cuboid(up3(at + vec2(0.06, 0.04), 1.20), vec3(0.34, 0.30, 0.34), wood * 1.05);
    let (at, _) = STUFF[3];
    m.rod(up3(at, 0.0), up3(at, 1.05), 0.42, 0.42, 16, vec3(0.24, 0.46, 0.76), 0.1);
    for h in [0.06, 0.52, 0.99] {
        m.rod(up3(at, h - 0.03), up3(at, h + 0.03), 0.445, 0.445, 16, vec3(0.20, 0.38, 0.64), 0.0);
    }
    m
}

fn porthole(m: &mut Model, at: Vec3, n: Vec3) {
    let u = n.cross(Vec3::Y);
    let p = |k: i32, r: f32| at + n * 0.05 + (u * (k as f32 / 16.0 * TAU).cos() + Vec3::Y * (k as f32 / 16.0 * TAU).sin()) * r;
    m.disc(at + n * 0.03, n, 0.40, 16, vec3(0.30, 0.95, 1.35), 0.0);
    for k in 0..16 {
        m.rod(p(k, 0.43), p(k + 1, 0.43), 0.055, 0.055, 7, vec3(0.80, 0.60, 0.28), 0.0);
    }
}

// ---------- Körper ----------

/// Betonkragen der Luke mit leuchtendem Schacht.
fn collar() -> Model {
    let mut m = Model::default();
    const N: i32 = 24;
    let p = |k: i32, r: f32, y: f32| up3(Vec2::from_angle(k as f32 / N as f32 * TAU) * r, y);
    for k in 0..N {
        let c = if k / 2 % 2 == 0 { vec3(0.98, 0.80, 0.20) } else { vec3(0.16, 0.16, 0.19) };
        m.plate([p(k, RING + 0.30, -0.5), p(k + 1, RING + 0.30, -0.5), p(k + 1, RING + 0.26, 0.32), p(k, RING + 0.26, 0.32)], Vec3::ZERO, vec3(0.62, 0.62, 0.60));
        m.plate([p(k, RING, 0.32), p(k + 1, RING, 0.32), p(k + 1, RING + 0.26, 0.32), p(k, RING + 0.26, 0.32)], -Vec3::Y * 9.0, c);
        m.plate([p(k, RING, -0.05), p(k + 1, RING, -0.05), p(k + 1, RING, 0.32), p(k, RING, 0.32)], p(k, 9.0, 0.0), vec3(0.30, 0.62, 0.78));
    }
    // Licht aus der Garage
    m.disc(Vec3::Y * 0.12, Vec3::Y, RING, N as u32, vec3(0.9, 2.2, 2.6), 0.0);
    for k in 0..4 {
        m.blob(up3(Vec2::from_angle(k as f32 * PI / 2.0 + 0.78) * (RING + 0.55), 0.10), Vec3::splat(0.10), 0.0, 2, false, vec3(2.6, 1.9, 0.6), 0.0, k);
    }
    m
}

/// Kasten am Schaltermast, Ursprung am Grund, +Z zeigt von der Luke weg.
fn post() -> Model {
    let mut m = Model::default();
    let (iron, yellow) = (vec3(0.34, 0.37, 0.42), vec3(0.98, 0.80, 0.20));
    m.rod(vec3(0.0, -0.4, 0.0), vec3(0.0, 0.12, 0.0), 0.34, 0.28, 12, vec3(0.60, 0.60, 0.58), 0.5);
    m.rod(vec3(0.0, 0.1, 0.0), vec3(0.0, 0.66, 0.0), 0.08, 0.08, 9, iron, 0.2);
    m.cuboid(vec3(0.0, 0.84, 0.0), vec3(0.20, 0.24, 0.13), yellow);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(0.0, 0.84, s * 0.135), vec3(0.05, 0.19, 0.006), vec3(0.12, 0.12, 0.14));
    }
    m.rod(vec3(0.0, 1.08, 0.0), vec3(0.0, 1.12, 0.0), 0.09, 0.09, 10, iron, 0.0);
    m
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (yellow, dark, steel) = (vec3(0.99, 0.78, 0.14), vec3(0.16, 0.18, 0.22), crate::models::STEEL);
    let red = vec3(0.86, 0.24, 0.20);
    match i {
        Item::HatchLid => {
            // Halbkreis, Scharnier im Ursprung, schließt nach -X
            const N: i32 = 12;
            let p = |k: i32, r: f32, y: f32| { let a = -PI / 2.0 + k as f32 / N as f32 * PI; vec3(a.cos() * r - RING, y, a.sin() * r) };
            for k in 0..N {
                let (a, b) = (p(k, RING, 0.0), p(k + 1, RING, 0.0));
                let c = vec3(-RING, 0.0, 0.0);
                let up = Vec3::Y * 0.10;
                m.plate([c + up, a + up, b + up, c + up], -Vec3::Y * 9.0, steel * 0.85);
                m.plate([c, a, b, c], Vec3::Y * 9.0, steel * 0.55);
                m.plate([a, b, b + up, a + up], c, steel * 0.7);
            }
            m.cuboid(vec3(-RING, 0.05, 0.0), vec3(0.04, 0.06, RING), vec3(0.98, 0.80, 0.20));
            m.rod(vec3(-0.45, 0.16, -0.35), vec3(-0.45, 0.16, 0.35), 0.04, 0.04, 7, red, 0.0);
            for s in [-0.35, 0.35] {
                m.rod(vec3(-0.45, 0.08, s), vec3(-0.45, 0.16, s), 0.035, 0.035, 6, red, 0.0);
                m.rod(vec3(0.0, 0.0, s - 0.14), vec3(0.0, 0.0, s + 0.14), 0.07, 0.07, 9, dark, 0.0);
            }
        }
        Item::SwitchArm => {
            m.rod(vec3(-0.26, 0.0, 0.0), vec3(0.26, 0.0, 0.0), 0.035, 0.035, 8, dark, 0.0);
            m.rod(vec3(0.25, 0.0, 0.0), vec3(0.25, 0.40, 0.0), 0.028, 0.028, 7, steel, 0.0);
            m.blob(vec3(0.25, 0.44, 0.0), Vec3::splat(0.075), 0.0, 2, false, red, 0.0, 1);
        }
        Item::LampRed => m.blob(Vec3::ZERO, vec3(0.075, 0.090, 0.075), 0.0, 2, false, vec3(3.0, 0.5, 0.4), 0.0, 1),
        Item::LampGreen => m.blob(Vec3::ZERO, vec3(0.075, 0.090, 0.075), 0.0, 2, false, vec3(0.5, 2.8, 0.8), 0.0, 1),
        Item::SubScrew => {
            m.rod(vec3(0.0, 0.0, -0.10), vec3(0.0, 0.0, 0.10), 0.05, 0.07, 9, steel, 0.0);
            for k in 0..3 {
                let a = k as f32 * TAU / 3.0;
                let (d, e) = (vec3(a.cos(), a.sin(), 0.0), vec3(-a.sin(), a.cos(), 0.0));
                m.block(d * 0.20, d * 0.15, e * 0.065 + Vec3::Z * 0.03, Vec3::Z * 0.012 - e * 0.004, vec3(0.86, 0.66, 0.28));
            }
        }
        _ => {
            // Rumpf mit +Z als Bug, rote Bauchbinde
            let skin = |p: Vec3| if p.y < -0.34 { red } else { yellow };
            m.loft(&[
                (vec3(0.0, 0.02, -1.42), 0.08, 0.08, 0.08),
                (vec3(0.0, 0.02, -1.25), 0.22, 0.22, 0.22),
                (vec3(0.0, 0.0, -0.80), 0.50, 0.48, 0.50),
                (vec3(0.0, 0.0, -0.30), 0.66, 0.60, 0.68),
                (vec3(0.0, 0.0, 0.35), 0.68, 0.60, 0.70),
                (vec3(0.0, 0.0, 0.85), 0.60, 0.55, 0.62),
                (vec3(0.0, 0.0, 1.20), 0.42, 0.40, 0.44),
                (vec3(0.0, 0.0, 1.38), 0.22, 0.20, 0.22),
                (vec3(0.0, 0.0, 1.42), 0.06, 0.06, 0.06),
            ], 4, 26, &skin, 0.05);
            // Kragen des Cockpits, darüber Bügel der Glaskuppel
            let (mid, r) = (vec3(0.0, 0.60, 0.16), 0.50);
            let ring = |k: i32, r: f32, y: f32| mid + up3(Vec2::from_angle(k as f32 / 18.0 * TAU) * r, y);
            for k in 0..18 {
                m.rod(ring(k, r, 0.0), ring(k + 1, r, 0.0), 0.065, 0.065, 8, steel, 0.0);
            }
            for k in 0..4 {
                let d = Vec2::from_angle(k as f32 * PI / 4.0 + PI / 8.0);
                let arc = |i: i32| { let a = i as f32 / 12.0 * PI; mid + up3(d * a.cos() * r, a.sin() * 0.80) };
                (0..12).for_each(|i| m.rod(arc(i), arc(i + 1), 0.018, 0.018, 5, vec3(0.78, 0.92, 0.98), 0.0));
            }
            for k in 0..18 {
                m.rod(ring(k, r * 0.80, 0.48), ring(k + 1, r * 0.80, 0.48), 0.016, 0.016, 5, vec3(0.78, 0.92, 0.98), 0.0);
            }
            // Sehrohr
            m.rod(vec3(0.0, 0.50, -0.52), vec3(0.0, 1.30, -0.52), 0.055, 0.045, 9, steel, 0.0);
            m.rod(vec3(0.0, 1.28, -0.56), vec3(0.0, 1.28, -0.34), 0.060, 0.066, 9, steel, 0.0);
            m.disc(vec3(0.0, 1.28, -0.335), Vec3::Z, 0.050, 10, vec3(0.30, 0.95, 1.35), 0.0);
            // Bullaugen, Scheinwerfer, Flossen, Schraubenring
            for s in [-1.0, 1.0] {
                for (z, x) in [(-0.38, 0.655), (0.24, 0.680), (0.80, 0.600)] {
                    let at = vec3(s * x, 0.06, z);
                    m.rod(at, at + vec3(s * 0.05, 0.0, 0.0), 0.155, 0.145, 14, steel, 0.0);
                    m.disc(at + vec3(s * 0.055, 0.0, 0.0), Vec3::X * s, 0.105, 14, vec3(0.34, 0.90, 1.20), 0.0);
                }
                let at = vec3(s * 0.34, -0.26, 1.12);
                m.rod(at - Vec3::Z * 0.10, at + Vec3::Z * 0.16, 0.09, 0.12, 11, dark, 0.0);
                m.disc(at + Vec3::Z * 0.165, Vec3::Z, 0.105, 12, vec3(2.8, 2.5, 1.5), 0.0);
                m.block(vec3(s * 0.62, 0.0, -0.98), vec3(0.28 * s, 0.0, -0.08), Vec3::Y * 0.025, vec3(0.0, 0.0, 0.17), red);
                m.block(vec3(0.0, s * 0.44, -1.10), vec3(0.025, 0.0, 0.0), vec3(0.0, 0.20 * s, -0.06), vec3(0.0, 0.0, 0.16), red);
                m.rod(vec3(s * 0.56, -0.60, -0.70), vec3(s * 0.56, -0.60, 0.75), 0.05, 0.05, 8, dark, 0.0);
                for z in [-0.5, 0.5] {
                    m.rod(vec3(s * 0.56, -0.60, z), vec3(s * 0.42, -0.42, z), 0.035, 0.035, 6, dark, 0.0);
                }
            }
            for k in 0..18 {
                let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 18.0 * TAU) * 0.42; vec3(a.x, a.y, STERN - 0.22) };
                m.rod(p(k), p(k + 1), 0.045, 0.045, 7, yellow * 0.9, 0.0);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(g: &mut Game, n: i32, pad: Pad) {
        (0..n).for_each(|_| g.step(&pad));
    }

    /// In jeder Welt gibt es Luke und Schalter, beide tief genug und mit Platz zum Losfahren.
    #[test]
    fn every_world_has_a_hatch() {
        std::thread::scope(|sc| (0..3).for_each(|t| { sc.spawn(move || {
            for seed in (0..36).skip(t).step_by(3) {
                let w = World::new(seed);
                let d = find(&w).unwrap_or_else(|| panic!("Welt {seed}: keine Luke"));
                let far = flat(d.hatch).length();
                println!("Welt {seed}: Luke {far:.0} m vom Start, {:.1} m tief", -d.hatch.y);
                assert!(d.hatch.y < -2.4 && d.switch.y < -1.8 && (3.0..5.5).contains(&flat(d.hatch - d.switch).length()), "Welt {seed}: {} {}", d.hatch, d.switch);
            }
        }); }));
    }

    /// Schalter, Luke, Garage, Fahrt, Aussteigen, wieder Einsteigen und Einparken.
    #[test]
    fn the_sub_can_be_driven() {
        for seed in 0..6 {
            let mut g = Game::new(seed);
            let (hatch, switch, dir) = g.things.dock.as_ref().map(|d| (d.hatch, d.switch, d.dir)).unwrap();
            let offer = |g: &Game| g.sports.offer(&g.player, &g.things, &g.world);
            g.home = false;
            let place = |g: &mut Game, at: Vec3| {
                g.player.enter(State::Swim);
                (g.player.pos, g.player.vel, g.player.deep) = (at, Vec3::ZERO, true);
            };
            // Solange die Luke zu ist, passiert darüber nichts
            place(&mut g, hatch + Vec3::Y * 0.4);
            g.stream(usize::MAX);
            go(&mut g, 60, Pad::default());
            assert!(g.garage.is_none(), "Welt {seed}: Luke war zu");
            place(&mut g, switch + up3(flat(switch - hatch).normalize() * 0.6, 0.4));
            go(&mut g, 5, Pad::default());
            assert_eq!(offer(&g), Some(Offer::Fun(Fun::Lever)), "Welt {seed}");
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 260, Pad::default());
            assert!(g.things.dock.as_ref().is_some_and(|d| d.open && d.lid >= 1.0));
            place(&mut g, hatch + Vec3::Y * 1.3);
            go(&mut g, 60, Pad { dive: true, ..Default::default() });
            assert!(g.garage.is_some() && g.home, "Welt {seed}: nicht in der Garage, {:?} {}", g.player.state, g.player.pos - hatch);
            // Geradeaus zum Becken
            go(&mut g, 260, Pad { mv: vec2(0.0, -1.0), ..Default::default() });
            assert_eq!(g.under().unwrap().offer(), "INS U-BOOT STEIGEN", "Welt {seed}: {}", g.player.pos - PIT);
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 2, Pad::default());
            assert!(matches!(g.player.tour, Some(Tour::Sub(_))) && !g.home && g.garage.is_none(), "Welt {seed}");
            let check = |g: &Game| {
                let Some(Tour::Sub(q)) = g.player.tour else { panic!("Welt {seed}: nicht im Boot, {:?}", g.player.state) };
                let (h, level) = (g.world.height(q.pos.x, q.pos.z), g.world.water(q.pos.x, q.pos.z));
                assert!(q.pos.y >= h + HULL - 0.05 && q.pos.y <= level - AWASH + 0.01, "Welt {seed}: Boot bei {} über {h}", q.pos);
                assert!(g.world.height(g.cam.eye.x, g.cam.eye.z) < g.cam.eye.y, "Welt {seed}: Kamera im Grund");
                q
            };
            let first = check(&g).pos;
            let mut far = 0.0f32;
            for i in 0..120 * 25 {
                // Kreuz und quer, auf und ab
                let d = Vec2::from_angle((i / 500) as f32 * 1.1).rotate(dir);
                let mv = vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward()));
                go(&mut g, 1, Pad { mv, jump_held: i / 300 % 3 == 1, dive: i / 300 % 3 == 2, ..Default::default() });
                far = far.max(flat(check(&g).pos - first).length());
            }
            println!("Welt {seed}: {far:.0} m weit gefahren");
            assert!(far > 12.0, "Welt {seed}: nur {far} m");
            // Auftauchen, aussteigen, wieder einsteigen
            go(&mut g, 400, Pad { jump_held: true, ..Default::default() });
            let q = check(&g);
            assert!((q.pos.y - g.world.water(q.pos.x, q.pos.z) + AWASH).abs() < 0.05, "Welt {seed}: taucht nicht auf");
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 30, Pad::default());
            assert!(g.player.tour.is_none() && g.things.dock.as_ref().unwrap().sub.is_some() && matches!(g.player.state, State::Swim | State::Ground), "Welt {seed}: {:?}", g.player.state);
            assert_eq!(offer(&g), Some(Offer::Fun(Fun::Sub)), "Welt {seed}");
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 60, Pad::default());
            // Über der Luke einparken
            let Some(Tour::Sub(mut q)) = g.player.tour else { panic!("Welt {seed}") };
            q.pos = hatch + Vec3::Y * 1.2;
            g.player.tour = Some(Tour::Sub(q));
            go(&mut g, 2, Pad::default());
            assert_eq!(hint(&g), Some("AKTION: ZURÜCK IN DIE GARAGE"));
            go(&mut g, 2, Pad { act: true, ..Default::default() });
            go(&mut g, 3, Pad::default());
            assert!(g.garage.as_ref().is_some_and(|q| q.home), "Welt {seed}: nicht eingeparkt");
            // Durch den Schacht zurück in den See, ohne gleich wieder hineinzufallen
            g.leave_cave(Exit::Dock);
            go(&mut g, 120, Pad::default());
            assert!(g.garage.is_none() && g.player.state == State::Swim, "Welt {seed}");
        }
    }
}
