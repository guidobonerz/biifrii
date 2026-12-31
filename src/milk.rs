//! Kühe melken: Eimer und Schemel muss man einzeln finden, dann geht es an die Flanke.

use crate::cow::{Cow, Mood};
use crate::drive::yaw_of;
use crate::fun::Fun;
use crate::game::{DT, Game};
use crate::inventory::Tool;
use crate::models::{Item, Model, STEEL};
use crate::player::{Gesture, Player, State};
use crate::sports::{Act, Noise, Offer, Sports};
use crate::things::{Things, flat};
use crate::world::{World, smooth};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};

/// Hinsetzen, melken bis, aufstehen; ein Strahl dauert
const SIT: f32 = 0.8;
const FULL: f32 = 6.0;
const END: f32 = 6.8;
const BEAT: f32 = 0.5;
/// So lange dauert es, bis das Euter wieder voll ist.
const REST: f32 = 90.0;
/// Sitzplatz neben der Kuh und Lage des Euters längs
const SEAT: f32 = 0.58;
const UDDER: f32 = -0.46;
/// Eimer: Mitte zur Figur hin, Höhe, Halbmesser unten und oben
const PAIL: (f32, f32, f32, f32) = (0.06, 0.30, 0.13, 0.17);

/// Auf welcher Seite der Kuh steht `p`? Einheitsvektor nach außen.
fn out(c: &Cow, p: Vec3) -> Vec2 {
    c.side() * if c.local(p).x < 0.0 { -1.0 } else { 1.0 }
}

fn seat(c: &Cow, out: Vec2) -> Vec2 {
    flat(c.pos) + out * SEAT + c.face * UDDER
}

/// Ist neben ihr eben genug Platz für den Schemel?
fn room(c: &Cow, p: &Player, things: &Things, w: &World) -> bool {
    let o = out(c, p.pos);
    let q = seat(c, o) + o * 0.1;
    let at = vec3(q.x, w.height(q.x, q.y), q.y);
    (at.y - c.pos.y).abs() < 0.3
        && !w.keep_out(&mut at.clone(), 0.3)
        && things.crates.iter().all(|k| flat(k.pos).distance(q) > 0.95)
        && things.solids.iter().all(|s| s.mid.distance(flat(c.pos)) < 0.05 || !s.covers(q, 0.3))
}

/// Kuh, neben der die Figur steht und die still genug hält.
fn beside<'a>(p: &Player, things: &'a Things) -> Option<(usize, &'a Cow)> {
    things.cows.iter().enumerate().find(|(_, c)| c.flank(p) && c.tilt == 0.0 && c.speed < 0.15)
}

fn ready(t: Tool) -> bool {
    matches!(t, Tool::Pail | Tool::Stool)
}

pub fn offers(s: &Sports, p: &Player, things: &Things, w: &World, list: &mut Vec<Offer>) {
    if s.pail && s.stool && ready(s.tool) && let Some((i, c)) = beside(p, things) && c.milk <= 0.0 && room(c, p, things, w) {
        list.insert(0, Offer::Fun(Fun::Milk(i)));
    }
}

/// Was zum Melken noch fehlt.
pub fn hint(g: &Game) -> Option<&'static str> {
    let (s, p) = (&g.sports, &g.player);
    if !matches!(s.act, Act::None) || p.state != State::Ground {
        return None;
    }
    let (_, c) = beside(p, &g.things)?;
    match (s.pail, s.stool) {
        (false, false) => None,
        (true, false) => Some("ZUM MELKEN FEHLT DIR NOCH EIN SCHEMEL."),
        (false, true) => Some("ZUM MELKEN FEHLT DIR NOCH EIN EIMER."),
        _ if !ready(s.tool) => Some("NIMM DEN EIMER IN DIE HAND, DANN KANNST DU MELKEN."),
        _ if c.milk > 0.0 => Some("DIESE KUH IST SCHON GEMOLKEN. KOMM SPÄTER WIEDER."),
        _ => (!room(c, p, &g.things, &g.world)).then_some("HIER IST KEIN PLATZ FÜR DEN SCHEMEL."),
    }
}

/// Wie weit die Figur sitzt (0..1) und wie die Hände ziehen (-1..1).
pub fn posture(t: f32) -> (f32, f32) {
    let down = smooth(0.1, SIT, t) * (1.0 - smooth(FULL, END, t));
    let pull = if (SIT..FULL).contains(&t) { ((t - SIT) / BEAT * std::f32::consts::PI).sin() } else { 0.0 };
    (down, pull)
}

pub fn gesture(t: f32) -> Gesture {
    Gesture::Milk(t)
}

impl Sports {
    pub fn milking(&mut self, i: usize, t: f32, p: &mut Player, things: &mut Things, w: &World) -> Option<Fun> {
        let c = things.cows.get_mut(i)?;
        if c.mood != Mood::Graze || c.tilt != 0.0 || p.state != State::Ground {
            // Erschreckt oder geschubst: Der Eimer fällt um
            c.held = 0.0;
            self.message = Some(("DIE KUH IST WEG, DIE MILCH VERSCHÜTTET!".to_string(), 2.6));
            return None;
        }
        c.held = 0.1;
        let o = out(c, p.pos);
        let next = t + DT;
        let hit = |s: f32| t < s && next >= s;
        // Hinrutschen und am Ende wieder zurück, wo man stehen kann
        let to = seat(c, o) + o * 0.3 * smooth(FULL, END, t);
        let q = flat(p.pos).lerp(to, (9.0 * DT).min(1.0));
        p.pos = vec3(q.x, w.height(q.x, q.y).max(p.pos.y - 0.02), q.y);
        p.vel = Vec3::ZERO;
        p.face = -o;
        if (SIT..FULL).contains(&t) && ((t - SIT) / BEAT) as i32 != ((next - SIT) / BEAT) as i32 {
            self.noises.push(Noise::Hiss);
        }
        if hit(FULL) {
            c.milk = REST;
            self.points += 15;
            self.milked += 1;
            self.petals = Some(p.pos + Vec3::Y * 1.2);
            self.noises.extend([Noise::Found, Noise::Moo]);
            self.message = Some(("EIN EIMER VOLL FRISCHER MILCH! +15".to_string(), 3.0));
        }
        (next < END).then_some(Fun::Milk(i))
    }
}

/// Schemel, Eimer, Milch und Strahl, solange gemolken wird.
pub fn props(g: &Game, list: &mut Vec<(Item, Mat4)>) {
    let Act::Fun { fun: Fun::Milk(i), t } = g.sports.act else { return };
    let Some(c) = g.things.cows.get(i) else { return };
    let o = out(c, g.player.pos);
    let turn = Quat::from_rotation_y(yaw_of(-o));
    let ground = |q: Vec2| vec3(q.x, g.world.height(q.x, q.y), q.y);
    // Der Schemel steht unter dem Gesäß, etwas hinter den Füßen
    list.push((Item::Stool, Mat4::from_rotation_translation(turn, ground(seat(c, o) + o * 0.20))));
    let at = ground(flat(c.pos) + c.face * UDDER + o * PAIL.0);
    list.push((Item::Pail, Mat4::from_rotation_translation(turn, at)));
    let k = smooth(SIT, FULL, t);
    if k > 0.01 {
        let (y, r) = (0.03 + 0.21 * k, PAIL.2 + (PAIL.3 - PAIL.2) * (0.03 + 0.21 * k) / PAIL.1 - 0.012);
        list.push((Item::Milk, Mat4::from_scale_rotation_translation(vec3(r, 1.0, r), turn, at + Vec3::Y * y)));
        let (_, pull) = posture(t);
        if pull.abs() > 0.35 {
            // Abwechselnd aus der linken und der rechten Zitze
            let q = flat(c.pos) + c.face * (UDDER + 0.085 * pull.signum()) + o * 0.085;
            let from = vec3(q.x, c.pos.y + 0.57, q.y);
            let to = at + Vec3::Y * y + vec3(c.face.x, 0.0, c.face.y) * 0.03 * pull.signum();
            let d = to - from;
            list.push((Item::Squirt, Mat4::from_scale_rotation_translation(vec3(1.0, d.length(), 1.0), Quat::from_rotation_arc(Vec3::Y, d.normalize_or(-Vec3::Y)), from)));
        }
    }
}

pub fn model(i: Item) -> Model {
    let mut m = Model::default();
    let (wood, dark, milk) = (vec3(0.72, 0.50, 0.29), vec3(0.50, 0.33, 0.19), vec3(0.99, 0.98, 0.94));
    match i {
        Item::Pail => {
            let (h, a, b) = (PAIL.1, PAIL.2, PAIL.3);
            const N: usize = 14;
            // Wand innen und außen, damit man hineinsehen kann
            let at = |k: usize, r: f32, y: f32| { let d = Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU) * r; vec3(d.x, y, d.y) };
            for k in 0..N {
                let tint = STEEL * if k % 2 == 0 { 1.0 } else { 0.94 };
                m.plate([at(k, a, 0.0), at(k + 1, a, 0.0), at(k + 1, b, h), at(k, b, h)], Vec3::Y * h / 2.0, tint);
                let inside = [at(k, a - 0.01, 0.012), at(k + 1, a - 0.01, 0.012), at(k + 1, b - 0.01, h), at(k, b - 0.01, h)];
                let mid = (inside[0] + inside[2]) / 2.0;
                m.plate(inside, vec3(mid.x, 0.0, mid.z) * 3.0 + Vec3::Y * mid.y, STEEL * 0.72);
                m.rod(at(k, b, h), at(k + 1, b, h), 0.011, 0.011, 4, STEEL * 0.9, 0.0);
            }
            m.disc(Vec3::Y * 0.012, Vec3::Y, a, N as u32, STEEL * 0.6, 0.0);
            // Henkel liegt zur Seite
            let bow = |s: f32| { let d = vec2(-(s * std::f32::consts::PI).cos(), (s * std::f32::consts::PI).sin()) * (b + 0.01); vec3(d.x, h - 0.01 + d.y * 0.45, d.y * 0.95) };
            for k in 0..8 {
                m.rod(bow(k as f32 / 8.0), bow((k + 1) as f32 / 8.0), 0.007, 0.007, 4, STEEL * 0.7, 0.0);
            }
        }
        Item::Stool => {
            m.rod(vec3(0.0, 0.29, 0.0), vec3(0.0, 0.34, 0.0), 0.17, 0.18, 14, wood, 0.3);
            for k in 0..3 {
                let d = Vec2::from_angle(k as f32 * 2.094 + 0.5);
                m.rod(vec3(d.x * 0.17, -0.03, d.y * 0.17), vec3(d.x * 0.09, 0.30, d.y * 0.09), 0.022, 0.028, 7, dark, 0.3);
            }
        }
        Item::Milk => m.rod(vec3(0.0, -0.008, 0.0), Vec3::ZERO, 1.0, 1.0, 14, milk, 0.0),
        _ => m.rod(Vec3::ZERO, Vec3::Y, 0.007, 0.009, 5, milk, 0.0),
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Input;
    use crate::world::hash;

    fn hold(g: &mut Game, n: i32, act: bool) {
        (0..n).for_each(|_| g.step_world(&Input { act, ..Default::default() }));
    }

    /// Kuh auf freiem Boden, die Figur steht an ihrer Seite.
    fn herd(seed: u32, sign: f32) -> Game {
        let mut g = Game::new(seed);
        g.stream(usize::MAX);
        g.things.crates.clear();
        g.things.cows.clear();
        let at = (0..400).map(|i| vec2((i % 20) as f32 * 1.5 - 15.0, (i / 20) as f32 * 1.5 - 15.0)).find_map(|q| {
            let free = g.things.solids.iter().all(|s| !s.covers(q, 2.0));
            g.world.level(q, 2.0).filter(|_| free)
        }).unwrap();
        let c = Cow::new(at);
        let q = flat(at) + c.side() * sign * 0.95;
        g.player.enter(State::Ground);
        (g.player.pos, g.player.vel, g.player.face) = (vec3(q.x, g.world.height(q.x, q.y), q.y), Vec3::ZERO, -c.side() * sign);
        g.things.cows.push(c);
        hold(&mut g, 90, false);
        g
    }

    fn offered(g: &Game) -> bool {
        matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Fun(Fun::Milk(0))))
    }

    /// Nur mit beidem lässt sich melken, von beiden Seiten; danach braucht die Kuh eine Pause.
    #[test]
    fn milking_needs_pail_and_stool() {
        for (seed, sign) in [(1, 1.0), (2, -1.0), (3, 1.0)] {
            let mut g = herd(seed, sign);
            assert!(!offered(&g) && hint(&g).is_none());
            for (pail, stool) in [(true, false), (false, true)] {
                (g.sports.pail, g.sports.stool) = (pail, stool);
                g.sports.tool = if pail { Tool::Pail } else { Tool::Stool };
                assert!(!offered(&g) && hint(&g).is_some());
            }
            (g.sports.pail, g.sports.stool) = (true, true);
            // Mit leeren Händen wird weiter geschubst
            g.sports.tool = Tool::Hands;
            assert!(matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(Offer::Tip(0))) && hint(&g).is_some());
            g.sports.tool = Tool::Pail;
            assert!(offered(&g) && hint(&g).is_none(), "Welt {seed}: {:?}", hint(&g));
            let (had, at) = (g.sports.points, g.things.cows[0].pos);
            hold(&mut g, 1, true);
            hold(&mut g, 400, false);
            let mut list = Vec::new();
            props(&g, &mut list);
            assert_eq!(list.len(), 4 - posture(400.0 * DT).1.abs().le(&0.35) as usize);
            let l = g.things.cows[0].local(g.player.pos);
            assert!((l.x.abs() - SEAT).abs() < 0.05 && (l.y - UDDER).abs() < 0.05, "sitzt bei {l}");
            hold(&mut g, 500, false);
            assert_eq!((g.sports.points - had, g.sports.milked), (15, 1));
            assert!(matches!(g.sports.act, Act::None) && g.things.cows[0].pos.distance(at) < 0.01);
            assert!(!offered(&g) && g.things.cows[0].milk > 0.0);
            // Nach dem Aufstehen steckt niemand in der Kuh, und später gibt sie wieder Milch
            assert!(g.things.cows[0].local(g.player.pos).x.abs() > 0.74);
            g.things.cows[0].milk = 0.0;
            assert!(offered(&g));
        }
    }

    /// Wird die Kuh erschreckt, ist es vorbei, ohne Punkte.
    #[test]
    fn scared_cows_spill_the_milk() {
        let mut g = herd(1, 1.0);
        (g.sports.pail, g.sports.stool, g.sports.tool) = (true, true, Tool::Stool);
        hold(&mut g, 1, true);
        hold(&mut g, 200, false);
        assert!(matches!(g.sports.act, Act::Fun { fun: Fun::Milk(0), .. }));
        let had = g.sports.points;
        g.things.cows[0].flee();
        hold(&mut g, 200, false);
        assert!(matches!(g.sports.act, Act::None) && g.sports.points == had && g.sports.milked == 0);
    }

    /// Eimer und Schemel kommen einzeln und beide recht bald.
    #[test]
    fn pail_and_stool_turn_up_one_by_one() {
        for seed in 0..20 {
            let mut s = Sports::default();
            let mut when = [None; 2];
            for k in 0..60 {
                s.crate_loot(hash(k, seed, 3), Vec3::ZERO);
                for (q, have) in when.iter_mut().zip([s.pail, s.stool]) {
                    *q = q.or(have.then_some(k));
                }
            }
            println!("{when:?}");
            assert!(when[0] != when[1] && when.iter().all(|q| q.is_some_and(|k| k < 40)), "{when:?}");
        }
    }
}
