//! Kiste mit Patronen in der Edelsteinhöhle: Der angenagelte Zettel stellt ein Rätsel, das richtige Wort öffnet sie.

use crate::drive::yaw_of;
use crate::game::{Bit, Bits, DT};
use crate::lang::Lang;
use crate::mine::{Hollow, PIT, unit};
use crate::models::{Item, Model};
use crate::player::{Gesture, Player};
use crate::sports::{Noise, Sports};
use crate::spell::{QUIZ, Quill, Spell};
use crate::world::{hash, smooth};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

/// So viele Patronen liegen darin; wer weniger hat, füllt hier wieder auf.
pub const SHELLS: u32 = 30;
const PRIZE: u32 = 50;
pub struct Chest {
    /// Ohne Schießbude in der Welt fehlt auch die Kiste.
    pub here: bool,
    pub at: Vec2,
    /// Dorthin zeigt die Vorderseite
    pub dir: Vec2,
    /// Rätsel und Antwort
    pub spell: Spell,
    solved: bool,
    pub reading: bool,
    /// Deckel 0..1
    lid: f32,
    near: bool,
    full: bool,
    open: bool,
    fresh: bool,
}

impl Chest {
    /// Sucht in der Kammer um `mid` eine freie Stelle an der Wand.
    pub fn new(seed: u32, rock: &Hollow, (mid, r): (Vec2, f32), gems: &[Vec2], keep: Vec2) -> Self {
        let room = |k: i32| {
            let d = Vec2::from_angle(k as f32 / 48.0 * TAU);
            let (at, stand) = (mid + d * (r - 0.95), mid + d * (r - 2.0));
            // Wo ein Gang abzweigt, ist keine Wand
            let wall = [-0.35, 0.0, 0.35].iter().all(|a| rock.depth(mid + Vec2::from_angle(*a).rotate(d) * (r + 0.25)) < 0.0);
            let free = gems.iter().map(|g| (g.distance(at) - 0.3).min(g.distance(stand))).fold(9.0, f32::min);
            (if wall { free.min(keep.distance(at)) } else { free - 9.0 }, at, -d)
        };
        let (_, at, dir) = (0..48).map(room).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        let quiz = Some((hash(3, 43, seed) % QUIZ.len() as u32) as usize);
        Chest { here: true, at, dir, spell: Spell { quiz, ..Default::default() }, solved: false, reading: false, lid: 0.0, near: false, full: false, open: false, fresh: true }
    }

    /// Ein Bild lang an der Antwort schreiben; das richtige Wort öffnet das Schloss.
    pub fn write(&mut self, q: &Quill, l: Lang, s: &mut Sports) {
        match self.spell.write(q, l) {
            Some(true) => self.solved = true,
            Some(false) => s.noises.push(Noise::Clang),
            None => {}
        }
    }

    pub fn block(&self) -> (Vec2, f32) {
        (self.at, if self.here { 0.50 } else { -9.0 })
    }

    pub fn offer(&self) -> &'static str {
        if !self.near || self.reading { "" } else if !self.open { "ZETTEL AN DER KISTE LESEN" } else if !self.full { "PATRONEN EINSTECKEN" } else { "" }
    }

    pub fn mark(&self) -> Option<Vec3> {
        (!self.offer().is_empty()).then(|| PIT + vec3(self.at.x, 1.25, self.at.y))
    }

    fn take(&mut self, s: &mut Sports) {
        s.shells = s.shells.max(SHELLS);
        s.noises.push(Noise::Found);
    }

    /// Ein Schritt; `press`: Aktionstaste frisch gedrückt. `id`: Nummer der Höhle.
    pub fn step(&mut self, id: usize, q: Vec2, press: bool, p: &mut Player, s: &mut Sports, bits: &mut Vec<Bit>) {
        self.open = s.unlocked.contains(&id);
        if std::mem::take(&mut self.fresh) {
            self.lid = self.open as i32 as f32;
        }
        self.lid = (self.lid + self.open as i32 as f32 * 1.4 * DT).min(1.0);
        self.near = self.here && q.distance(self.at) < 1.55;
        self.full = s.shells >= SHELLS;
        if !self.reading {
            if press && self.near && !self.open {
                self.reading = true;
                self.spell.open();
                s.message = None;
                s.noises.push(Noise::Rustle);
            } else if press && self.near && !self.full {
                self.take(s);
                s.message = Some((format!("PATRONEN AUFGEFÜLLT: {SHELLS}"), 2.4));
            }
            return;
        }
        p.face = (self.at - q).normalize_or(p.face);
        p.gesture = Gesture::Work(0.5);
        if !std::mem::take(&mut self.solved) {
            return;
        }
        (self.reading, self.open) = (false, true);
        s.unlocked.push(id);
        s.points += PRIZE;
        self.take(s);
        s.noises.extend([Noise::Door, Noise::Clang]);
        s.message = Some((format!("DIE KISTE IST OFFEN! {SHELLS} PATRONEN! +{PRIZE}"), 3.4));
        for i in 0..26 {
            let h = hash(i, 7, 47);
            let v = vec3(unit(h) - 0.5, 1.2 + unit(h >> 8), unit(h >> 16) - 0.5) * 2.4;
            bits.push(Bit { pos: PIT + vec3(self.at.x, 0.7, self.at.y), vel: v, life: 0.9, kind: if i % 3 == 0 { Bits::Gold } else { Bits::Party } });
        }
    }

    pub fn draw(&self, out: &mut Vec<(Item, Mat4)>) {
        if !self.here {
            return;
        }
        let f = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(self.dir)), PIT + vec3(self.at.x, 0.05, self.at.y));
        out.push((Item::Chest, f));
        let swing = -1.9 * smooth(0.0, 1.0, self.lid);
        out.push((Item::ChestLid, f * Mat4::from_translation(vec3(0.0, 0.52, -0.30)) * Mat4::from_rotation_x(swing)));
        // Der Zettel hängt am Nagel, auch wenn die Kiste offen ist
        out.push((Item::NailedNote, f * Mat4::from_translation(vec3(-0.27, 0.43, 0.325)) * Mat4::from_rotation_z(0.10)));
        if self.lid > 0.2 && !self.full {
            for k in 0..10 {
                let at = vec3(-0.34 + 0.075 * k as f32, 0.40, if k % 2 == 0 { 0.06 } else { -0.10 });
                out.push((Item::Shell, f * Mat4::from_translation(at)));
            }
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let wood = |k: i32| vec3(0.46, 0.29, 0.16) * (0.86 + 0.26 * unit(hash(k, 4, 49)));
    let (iron, brass) = (vec3(0.30, 0.32, 0.37), vec3(0.88, 0.66, 0.26));
    match i {
        Item::Chest => {
            // Vorderseite nach +Z, oben offen
            m.cuboid(vec3(0.0, 0.03, 0.0), vec3(0.48, 0.03, 0.30), wood(0) * 0.7);
            for k in 0..4 {
                let y = 0.07 + 0.125 * k as f32;
                for s in [-1.0, 1.0] {
                    m.cuboid(vec3(0.0, y, s * 0.28), vec3(0.48, 0.059, 0.025), wood(k + s as i32 * 7));
                    m.cuboid(vec3(s * 0.465, y, 0.0), vec3(0.022, 0.059, 0.27), wood(k + 20 + s as i32 * 5));
                }
            }
            for s in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    m.cuboid(vec3(s * 0.45, 0.26, z * 0.29), vec3(0.05, 0.262, 0.03), iron);
                    for y in [0.10, 0.42] {
                        m.blob(vec3(s * 0.45, y, z * 0.325), Vec3::splat(0.016), 0.0, 1, false, iron * 1.8, 0.0, 1);
                    }
                }
            }
            // Messingschloss mit Schlüsselloch
            m.cuboid(vec3(0.14, 0.36, 0.325), vec3(0.10, 0.10, 0.025), brass);
            m.disc(vec3(0.14, 0.385, 0.352), Vec3::Z, 0.030, 12, vec3(0.10, 0.09, 0.10), 0.0);
            m.cuboid(vec3(0.14, 0.345, 0.350), vec3(0.012, 0.035, 0.003), vec3(0.10, 0.09, 0.10));
        }
        Item::ChestLid => {
            // Scharnier im Ursprung hinten, gewölbter Deckel
            for k in 0..6 {
                let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                let p = |t: f32, r: f32| vec3(0.0, 0.03 + r * (t * std::f32::consts::PI).sin(), 0.30 - 0.31 * (t * std::f32::consts::PI).cos());
                let (u, v) = (p(a, 0.20), p(b, 0.20));
                let (mid, half) = ((u + v) / 2.0, (v - u) / 2.0);
                m.block(mid, Vec3::X * 0.49, vec3(0.0, half.z, -half.y).normalize() * 0.018, half * 1.04, wood(k + 40));
                for s in [-1.0, 1.0] {
                    m.block(mid + Vec3::X * s * 0.43, Vec3::X * 0.04, vec3(0.0, half.z, -half.y).normalize() * 0.030, half * 1.06, iron);
                    m.plate([vec3(s * 0.47, 0.0, 0.30), vec3(s * 0.47, u.y, u.z), vec3(s * 0.47, v.y, v.z), vec3(s * 0.47, 0.0, 0.30)], vec3(0.0, 0.1, 0.30), wood(50) * 0.9);
                }
            }
            m.cuboid(vec3(0.14, 0.0, 0.615), vec3(0.045, 0.07, 0.014), brass);
        }
        Item::NailedNote => {
            // Hängt am Nagel, der Ursprung ist oben
            let paper = vec3(0.95, 0.86, 0.66);
            m.cuboid(vec3(0.0, -0.13, 0.0), vec3(0.125, 0.155, 0.004), paper);
            m.cuboid(vec3(0.105, -0.27, 0.006), vec3(0.024, 0.020, 0.006), paper * 0.8);
            for k in 0..6 {
                let l = 0.085 - 0.03 * unit(hash(k, 2, 50));
                m.cuboid(vec3(l - 0.09, -0.06 - 0.030 * k as f32, 0.006), vec3(l, 0.006, 0.002), if k == 0 { vec3(0.70, 0.18, 0.14) } else { vec3(0.28, 0.18, 0.12) });
            }
            m.rod(vec3(0.0, 0.0, -0.01), vec3(0.0, 0.006, 0.035), 0.007, 0.007, 6, iron, 0.0);
            m.rod(vec3(0.0, 0.006, 0.035), vec3(0.0, 0.007, 0.042), 0.022, 0.022, 9, iron * 1.6, 0.0);
        }
        _ => {
            // Schrotpatrone: rote Hülse, Messingboden
            m.rod(Vec3::ZERO, Vec3::Y * 0.040, 0.034, 0.034, 12, brass, 0.0);
            m.rod(Vec3::Y * 0.040, Vec3::Y * 0.135, 0.030, 0.030, 12, vec3(0.86, 0.16, 0.14), 0.0);
            m.rod(Vec3::Y * 0.135, Vec3::Y * 0.143, 0.030, 0.020, 12, vec3(0.66, 0.10, 0.10), 0.0);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Pad};
    use crate::geode::Geode;
    use crate::grotto::Under;

    /// Jede Höhle hat eine erreichbare Kiste; nur die richtige Zahl öffnet sie, auf- und nachfüllen geht.
    #[test]
    fn the_riddle_opens_the_chest() {
        let mut seen = [0; QUIZ.len()];
        for seed in 0..8 {
            let mut g = Game::new(seed);
            for id in 0..3 {
                (g.sports.shells, g.sports.unlocked) = (0, Vec::new());
                let mut q = Geode::new(seed, id, &[], &mut g.player, &mut g.cam);
                let (at, dir) = (q.chest.at, q.chest.dir);
                let name = format!("Welt {seed}, Höhle {id}");
                assert!(q.rock.depth(at) > 0.6 && q.rock.high(at) > 0.75, "{name}: Kiste in der Wand, {}", q.rock.high(at));
                let front = at + dir * 1.0;
                g.player.pos = PIT + vec3(front.x, 0.0, front.y);
                let go = |q: &mut Geode, g: &mut Game, n: i32, pad: Pad| (0..n).for_each(|_| assert!(q.step(&mut g.player, &mut g.sports, &mut g.cam, &mut g.bits, &pad).is_none()));
                let act = Pad { act: true, ..Default::default() };
                go(&mut q, &mut g, 3, Pad::default());
                assert_eq!(q.offer(), "ZETTEL AN DER KISTE LESEN", "{name}");
                go(&mut q, &mut g, 2, act);
                go(&mut q, &mut g, 2, Pad::default());
                assert!(q.chest.reading, "{name}");
                let k = q.chest.spell.quiz.unwrap();
                seen[k] += 1;
                // Erst falsch, dann richtig getippt
                let had = g.sports.points;
                for (word, good) in [("QUARK", false), (crate::spell::answers(k, Lang::German)[0], true)] {
                    q.chest.spell.text.clear();
                    q.chest.write(&Quill { typed: word.chars().collect(), ..Default::default() }, Lang::German, &mut g.sports);
                    q.chest.write(&Quill { enter: true, ..Default::default() }, Lang::German, &mut g.sports);
                    go(&mut q, &mut g, 2, Pad::default());
                    assert!(q.chest.reading != good && (g.sports.shells == SHELLS) == good, "{name}: {word}");
                }
                go(&mut q, &mut g, 120, Pad::default());
                assert!(!q.chest.reading && q.chest.lid >= 1.0 && g.sports.shells == SHELLS && g.sports.points == had + PRIZE, "{name}");
                assert_eq!(q.offer(), "", "{name}");
                // Später wieder da: offen, auffüllen ohne Rätsel
                g.sports.shells = 4;
                let mut q = Geode::new(seed, id, &[], &mut g.player, &mut g.cam);
                g.player.pos = PIT + vec3(front.x, 0.0, front.y);
                go(&mut q, &mut g, 3, Pad::default());
                assert_eq!(q.offer(), "PATRONEN EINSTECKEN", "{name}");
                go(&mut q, &mut g, 2, act);
                assert!(g.sports.shells == SHELLS && g.sports.points == had + PRIZE);
            }
        }
        assert!(seen.iter().all(|n| *n > 0), "nicht jedes Rätsel kommt vor: {seen:?}");
    }

    /// Wo eine Schießbude steht, kommt man auch an Patronen. Beides gibt es fast überall.
    #[test]
    fn a_range_needs_a_cave() {
        let found = std::sync::atomic::AtomicU32::new(0);
        let found = &found;
        std::thread::scope(|sc| (0..3).for_each(|t| { sc.spawn(move || {
            for seed in (0..30).skip(t).step_by(3) {
                let g = Game::new(seed);
                assert!(g.things.range.is_none() || !g.things.ledges.is_empty(), "Welt {seed}: Schießbude ohne Höhle");
                found.fetch_add(g.things.range.is_some() as u32, std::sync::atomic::Ordering::Relaxed);
            }
        }); }));
        let n = found.load(std::sync::atomic::Ordering::Relaxed);
        assert!(n >= 24, "nur {n} Schießbuden in 30 Welten");
    }
}
