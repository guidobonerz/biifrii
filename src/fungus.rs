//! Pilze: Wer einen isst, wird für kurze Zeit zum Drachen, bekommt eine lange Nase oder große Augen.

use crate::models::Item;
use crate::player::{Player, State};
use crate::things::Things;
use crate::world::{World, smooth};
use macroquad::math::{Mat4, Quat, Vec3, vec3};

/// So lange wirkt ein Pilz.
pub const TRIP: f32 = 15.0;
/// Danach steht an derselben Stelle ein neuer.
const REGROW: f32 = 90.0;
/// Reichweite des Feuers
pub const FLAME: f32 = 5.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Magic {
    /// Gelbgrün: Drache
    Dragon,
    /// Braungrün: lange Nase
    Nose,
    /// Fliegenpilz: große Augen, Schneidersitz
    Eyes,
    /// Violett: winzig klein
    Tiny,
}

impl Magic {
    pub const ALL: [Magic; 4] = [Magic::Dragon, Magic::Nose, Magic::Eyes, Magic::Tiny];

    pub fn item(self) -> Item {
        match self { Magic::Dragon => Item::ShroomGreen, Magic::Nose => Item::ShroomBrown, Magic::Eyes => Item::ShroomFly, Magic::Tiny => Item::ShroomViolet }
    }

    pub fn name(self) -> &'static str {
        match self { Magic::Dragon => "DRACHE", Magic::Nose => "LANGE NASE", Magic::Eyes => "GROSSE AUGEN", Magic::Tiny => "WINZIG KLEIN" }
    }

    /// So lange wirkt er; winzig braucht man für jeden Weg länger.
    pub fn time(self) -> f32 {
        if self == Magic::Tiny { 60.0 } else { TRIP }
    }

    pub fn news(self) -> &'static str {
        match self { Magic::Dragon => "DU BIST EIN DRACHE! SPEI FEUER! +5", Magic::Nose => "WAS FÜR EINE NASE! +5", Magic::Eyes => "SO SCHÖNE FARBEN! +5", Magic::Tiny => "HUCH! DU BIST KLEIN WIE EIN KÄFER! +5" }
    }
}

pub struct Fungus {
    pub pos: Vec3,
    pub kind: Magic,
    /// So lange ist er noch weg.
    pub gone: f32,
}

/// Wirkung mit verbleibender Zeit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trip {
    pub kind: Magic,
    pub left: f32,
}

impl Trip {
    /// Wächst am Anfang und schrumpft am Ende (0..1).
    pub fn size(&self) -> f32 {
        smooth(0.0, 0.7, self.kind.time() - self.left) * smooth(0.0, 0.6, self.left)
    }
}

impl Player {
    pub fn magic(&self, kind: Magic) -> bool {
        self.trip.is_some_and(|t| t.kind == kind)
    }

    /// Größe der Figur, 1 ist normal
    pub fn size(&self) -> f32 {
        self.trip.filter(|t| t.kind == Magic::Tiny).map_or(1.0, |t| 1.0 - (1.0 - crate::ants::SMALL) * t.size())
    }

    /// Kann gerade Feuer speien?
    pub fn breathes(&self) -> bool {
        self.magic(Magic::Dragon) && !self.deep && matches!(self.state, State::Ground | State::Air | State::Fly | State::Chute | State::Swim)
    }

    /// Maul des Drachen
    pub fn maw(&self) -> Vec3 {
        self.pos + vec3(self.face.x * 1.25, 1.16, self.face.y * 1.25)
    }
}

impl Things {
    pub fn fungus_near(&self, p: Vec3) -> Option<usize> {
        let near = |f: &Fungus| f.pos.distance(p);
        self.fungi.iter().enumerate().filter(|(_, f)| f.gone <= 0.0 && near(f) < 1.25).min_by(|a, b| near(a.1).total_cmp(&near(b.1))).map(|(i, _)| i)
    }

    pub fn update_fungi(&mut self, dt: f32) {
        self.fungi.iter_mut().for_each(|f| f.gone = (f.gone - dt).max(0.0));
    }

    pub fn eat_fungus(&mut self, at: Vec3) -> Option<Magic> {
        let f = self.fungi.iter_mut().find(|f| f.pos == at && f.gone <= 0.0)?;
        f.gone = REGROW;
        Some(f.kind)
    }

    /// Feuerstoß aus `from`: Kühe fliehen, Dosen fallen, Fladen gehen hoch, Feuerstellen brennen.
    pub fn scorch(&mut self, w: &World, from: Vec3, d: Vec3) {
        let to = from + vec3(d.x, 0.0, d.z) * FLAME - Vec3::Y * 0.3;
        // Mauern und Felsen halten das Feuer auf
        let to = self.trace(w, from, to, None).map_or(to, |c| c.at);
        let line = to - from;
        let hot = |p: Vec3, r: f32| {
            let k = ((p - from).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(from + line * k) < r + 0.5 * k
        };
        self.cows.iter_mut().filter(|c| hot(c.pos + Vec3::Y * 0.9, 1.0)).for_each(|c| c.flee());
        self.pats.iter_mut().filter(|q| q.fuse.is_none() && hot(q.pos, 0.95)).for_each(|q| q.fuse = Some(0.15));
        for c in self.camps.iter_mut().filter(|c| c.wood && c.burn <= 0.0 && hot(c.pos, 1.0)) {
            c.light();
        }
        if let Some(at) = self.stall.as_mut().and_then(|s| s.knock(from, to, d * 14.0, 0.25, false)) {
            self.hits.push((at, crate::things::Hit::Tin));
        }
    }
}

/// Teile des Drachen an der Stelle der Figur.
pub fn dragon(p: &Player, time: f32) -> Vec<(Item, Mat4)> {
    let k = p.trip.map_or(0.0, |t| t.size()).max(0.05);
    let run = (p.speed() / 5.0).min(1.0);
    let ground = p.state == State::Ground;
    let step = p.anim * 2.6;
    let bob = if ground { 0.05 * run * (step * 2.0).sin().abs() } else { 0.0 };
    let pitch = if ground { 0.0 } else { (-p.vel.y * 0.04).clamp(-0.35, 0.35) };
    let turn = Quat::from_rotation_y(crate::drive::yaw_of(p.face)) * Quat::from_rotation_x(pitch);
    let base = Mat4::from_scale_rotation_translation(Vec3::splat(k), turn, p.pos + Vec3::Y * bob);
    let put = |at: Vec3, rot: Quat| base * Mat4::from_rotation_translation(rot, at);
    // Am Boden ruhen die Flügel halb gefaltet, in der Luft schlagen sie
    let flap = if ground { 0.75 + 0.06 * (time * 2.2).sin() } else { 0.15 + 0.65 * (time * 13.0).sin() };
    let mirror = Mat4::from_scale(vec3(-1.0, 1.0, 1.0));
    let wing = put(vec3(0.20, 0.90, 0.10), Quat::from_rotation_z(flap));
    let leg = |x: f32, z: f32, phase: f32| {
        let a = if ground { (step + phase).sin() * 0.65 * run } else { 0.7 };
        (Item::DragonLeg, put(vec3(x, 0.52, z), Quat::from_rotation_x(a)))
    };
    let nod = 0.04 * (time * 2.0).sin() - 0.10 * run - pitch * 0.6;
    let half = std::f32::consts::PI;
    vec![
        (Item::DragonBody, base),
        (Item::DragonHead, put(vec3(0.0, 0.84, 0.42), Quat::from_rotation_x(nod))),
        (Item::DragonTail, put(vec3(0.0, 0.66, -0.50), Quat::from_rotation_y(0.28 * (time * 2.6).sin()))),
        (Item::DragonWing, wing),
        (Item::DragonWing, base * mirror * Mat4::from_rotation_translation(Quat::from_rotation_z(flap), vec3(0.20, 0.90, 0.10))),
        leg(0.20, 0.30, 0.0),
        leg(-0.20, 0.30, half),
        leg(0.22, -0.34, half),
        leg(-0.22, -0.34, 0.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::player::{Gesture, Input};
    use crate::sports::Offer;
    use crate::things::flat;
    use macroquad::math::vec2;

    fn hold(g: &mut Game, steps: i32, input: Input) {
        (0..steps).for_each(|_| g.step_world(&input));
    }

    fn eat(g: &mut Game, kind: Magic) {
        let at = g.things.fungi.iter().filter(|f| f.kind == kind).map(|f| f.pos).min_by(|a, b| a.length().total_cmp(&b.length())).expect("Pilz");
        assert!(flat(at).length() < 60.0);
        let q = flat(at) + vec2(0.0, 0.7);
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        g.player.face = vec2(0.0, -1.0);
        g.player.enter(State::Ground);
        g.stream(usize::MAX);
        hold(g, 5, Input::default());
        assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Nibble(_))), "{kind:?}: {:?}", g.sports.offer(&g.player, &g.things, &g.world));
        hold(g, 3, Input { act: true, ..Default::default() });
        hold(g, 230, Input::default());
        assert!(g.player.magic(kind), "{kind:?}");
    }

    /// Nahe am Start wächst jede Sorte; jede Wirkung hält rund 15 Sekunden.
    #[test]
    fn mushrooms_work_for_a_while() {
        for seed in 0..10 {
            for kind in Magic::ALL {
                let mut g = Game::new(seed);
                eat(&mut g, kind);
                let sits = matches!(g.player.gesture, Gesture::Lotus(_));
                assert_eq!(sits, kind == Magic::Eyes);
                let before = g.player.pos;
                hold(&mut g, 120, Input { dir: vec2(1.0, 0.0), ..Default::default() });
                assert_eq!(flat(g.player.pos - before).length() < 0.1, sits, "{kind:?}");
                hold(&mut g, 120 * (kind.time() as i32 - 4), Input::default());
                assert!(g.player.trip.is_some());
                hold(&mut g, 120 * 4, Input::default());
                assert!(g.player.trip.is_none() && !matches!(g.player.gesture, Gesture::Lotus(_)));
            }
        }
    }

    /// Der Drache speit nur auf Tastendruck; Feuer verjagt Kühe, zündet Fladen und wirft Dosen um.
    #[test]
    fn dragons_breathe_fire() {
        let mut g = Game::new(3);
        eat(&mut g, Magic::Dragon);
        g.things.cows.clear();
        let s = g.things.stall.as_ref().unwrap();
        let q = flat(s.spot) + s.n * 4.0;
        g.player.face = -s.n;
        g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
        let n = g.player.face;
        g.stream(usize::MAX);
        let pat = q + n * 2.6 + vec2(-n.y, n.x) * 0.3;
        g.things.drop_pat(&g.world, pat);
        let c = q + n * 5.0;
        g.things.cows.push(crate::cow::Cow::new(vec3(c.x, g.world.height(c.x, c.y), c.y)));
        let pats = g.things.pats.len();
        hold(&mut g, 30, Input::default());
        let flames = |g: &Game| g.bits.iter().filter(|b| b.kind == crate::game::Bits::Flame).count();
        assert!(flames(&g) == 0 && g.things.stall.as_ref().unwrap().standing() == 10);
        hold(&mut g, 60, Input { act: true, ..Default::default() });
        assert!(flames(&g) > 20);
        assert!(g.things.stall.as_ref().unwrap().standing() < 10, "Dosen stehen noch");
        assert!(g.things.pats.len() < pats, "Fladen liegt noch");
        assert!(matches!(g.things.cows[0].mood, crate::cow::Mood::Off(_)));
        hold(&mut g, 120, Input::default());
        assert_eq!(flames(&g), 0);
    }
}
