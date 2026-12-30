//! Prüfbilder: PIXEL_SHOTS=<ordner> spielt feste Szenen ab und speichert sie als Rohbilder.
//! Film: PIXEL_FILM=szene:von:bis,... nimmt dazu Schritte fortlaufend auf (60 Bilder je Sekunde), siehe tools/trailer.py.

use crate::game::{Game, Pad};
use crate::inventory::Tool;
use crate::render::Renderer;
use crate::things::Kind;
use crate::world::{PropKind, Spawn};
use macroquad::math::{Vec2, Vec3, vec2, vec3};
use macroquad::prelude::get_internal_gl;

const W: u32 = 480;
const H: u32 = 270;

/// Sucht den nächstgelegenen Ort, an dem `ok(x, z, Richtung)` gilt.
fn find(ok: impl Fn(f32, f32, Vec2) -> bool) -> (Vec2, Vec2) {
    for r in 4..260 {
        for a in 0..24 {
            let q = Vec2::from_angle(a as f32 * 0.262) * r as f32;
            for k in 0..8 {
                let d = Vec2::from_angle(k as f32 * 0.785);
                if ok(q.x, q.y, d) {
                    return (q, d);
                }
            }
        }
    }
    (Vec2::ZERO, vec2(0.0, -1.0))
}

/// Aufnahmen aus PIXEL_FILM: Szene, erster und letzter Schritt.
fn takes() -> Vec<(String, i32, i32)> {
    let list = std::env::var("PIXEL_FILM").unwrap_or_default();
    let take = |t: &str| { let mut p = t.split(':'); Some((p.next()?.to_string(), p.next()?.parse().ok()?, p.next()?.parse().ok()?)) };
    list.split(',').filter_map(take).collect()
}

fn film(dir: &str, name: &str, from: i32, px: &[u8]) {
    use std::io::Write;
    let path = format!("{dir}/{name}_{from}.raw");
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("Film öffnen");
    f.write_all(px).expect("Film schreiben");
}

pub fn run(r: &mut Renderer, dir: &str) {
    std::fs::create_dir_all(dir).expect("Zielordner");
    let seed = 4;
    let probe = Game::new(seed);
    let w = &probe.world;
    let depth = |x: f32, z: f32| { let s = w.sample(x, z); s.1 - s.0 };
    let gorge = find(|x, z, d| {
        w.height(x, z) > 1.5 && (0..6).all(|i| depth(x + d.x * i as f32, z + d.y * i as f32) < 0.3 && (w.height(x + d.x * i as f32, z + d.y * i as f32) - w.height(x, z)).abs() < 0.8)
            && depth(x + d.x * 8.0, z + d.y * 8.0) > 12.0 && depth(x + d.x * 11.0, z + d.y * 11.0) < 0.3
    });
    let cliff = find(|x, z, d| (0..5).all(|i| (w.height(x + d.x * i as f32, z + d.y * i as f32) - w.height(x, z)).abs() < 0.7) && depth(x, z) < 0.1 && w.height(x, z) > 1.0 && w.height(x + d.x * 7.0, z + d.y * 7.0) > w.height(x, z) + 4.0);
    let lake = find(|x, z, d| w.height(x, z) > 0.8 && w.height(x, z) < 1.6 && (3..14).all(|i| w.height(x + d.x * i as f32 * 1.5, z + d.y * i as f32 * 1.5) < -0.6 || i < 5) && w.height(x + d.x * 27.0, z + d.y * 27.0) > 0.8);
    let fwd = Pad { mv: vec2(0.0, -1.0), jump_held: true, ..Default::default() };
    let run = Pad { run: true, ..fwd };
    let side = Pad { mv: vec2(1.0, 0.0), ..Default::default() };
    let back = Pad { mv: vec2(0.0, 1.0), ..Default::default() };
    let start = (vec2(0.5, 0.5), vec2(0.0, -1.0));
    let act = Pad { act: true, ..Default::default() };
    let site = |k: Kind| {
        let s = w.sites_near(Vec2::ZERO, 60.0).into_iter().find(|s| s.kind == k).unwrap();
        (s.spot() - s.dir * if k == Kind::Basket { 1.0 } else { 1.2 }, s.dir)
    };
    let tree = w.chunks.values().flat_map(|c| &c.props).filter(|p| p.solid() > 0.0).min_by(|a, b| a.pos.length().total_cmp(&b.pos.length())).unwrap().pos;
    let flower = w.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Flower && w.tree_near(p.pos, vec2(0.0, -1.0)).is_none()).min_by(|a, b| a.pos.length().total_cmp(&b.pos.length())).unwrap().pos;
    let tree = (vec2(tree.x, tree.z + 0.95), vec2(0.0, -1.0));
    let mut full = Game::new(seed);
    full.stream(usize::MAX);
    let near = |k: Vec<(Vec3, f32)>| k.into_iter().min_by(|a, b| a.0.length().total_cmp(&b.0.length())).unwrap();
    // Vor eine Mauer, ein Wrack, einen Felsen, eine Brücke stellen
    let facing = |p: Vec3, yaw: f32, off: f32| { let d = vec2(yaw.sin(), yaw.cos()); (vec2(p.x, p.z) + d * off, -d) };
    let (p, yaw) = near(full.things.walls.iter().filter(|q| q.weak && q.high > 1.5).map(|q| (q.pos, q.yaw)).collect());
    let wall = facing(p, yaw, 1.05);
    let ruin = facing(p, yaw, 9.0);
    let (p, yaw) = near(full.things.wrecks.iter().map(|q| (q.pos, q.yaw)).collect());
    let car = facing(p, yaw + 1.57, 1.55);
    let front = facing(p, yaw + 0.8, 6.0);
    let rock = full.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Rock).max_by_key(|p| (p.seed >> 9 & 7, -(p.pos.length() as i32))).unwrap().pos;
    let rock = facing(rock, 0.3, 1.25);
    let bridge = full.things.bridges.iter().min_by(|a, b| a.a.length().total_cmp(&b.a.length())).map(|b| {
        let d = vec2(b.b.x - b.a.x, b.b.z - b.a.z).normalize();
        (vec2(b.a.x, b.a.z) - d * 0.5, d)
    }).unwrap();
    let bush = full.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Bush && full.world.tree_near(p.pos, vec2(0.0, -1.0)).is_none()).min_by(|a, b| a.pos.length().total_cmp(&b.pos.length())).unwrap().pos;
    let bush = facing(bush, 0.0, 1.1);
    let bow = near(full.things.targets.iter().map(|q| (q.pos, crate::drive::yaw_of(q.n))).collect());
    let bow = facing(bow.0, bow.1, 7.0);
    let shoot = Pad { shoot: true, ..Default::default() };
    // Name, Ort, Eingabe, Sprung bei Schritt, Bilder bei Schritten
    type Scene<'a> = (&'a str, (Vec2, Vec2), Pad, i32, &'a [i32]);
    let scenes: &[Scene] = &[
        ("start", start, Pad::default(), -1, &[30]),
        ("side", start, side, -1, &[60]),
        ("front", start, Pad { run: true, ..back }, -1, &[60]),
        ("run", start, run, -1, &[60, 68, 76, 84]),
        ("runside", start, Pad { run: true, ..side }, 90, &[70, 80, 97, 110, 125, 140, 150, 175]),
        ("stone", start, Pad { toss: true, ..Default::default() }, -1, &[12, 24, 34, 48]),
        ("stonerun", start, Pad { run: true, toss: true, ..side }, -1, &[66, 80, 92]),
        ("dig", (vec2(-6.0, 3.0), vec2(0.0, -1.0)), Pad { dig: true, ..Default::default() }, -6, &[30, 60, 230, 275, 330, 420]),
        ("pick", (vec2(flower.x, flower.z + 0.5), vec2(0.0, -1.0)), act, -1, &[20, 45, 95]),
        ("drive", (vec2(0.5, 0.6), vec2(0.0, -1.0)), act, -5, &[60, 135, 160, 200]),
        ("ruin", ruin, Pad::default(), -1, &[10]),
        ("wall", wall, act, -8, &[18, 36, 110, 215, 262]),
        ("wreck", front, Pad::default(), -1, &[10]),
        ("hammer", car, act, -8, &[20, 36, 300, 660]),
        ("bat", car, act, -9, &[20, 36, 300, 660]),
        ("tag", wall, act, -10, &[40, 130, 260]),
        ("tagrock", rock, act, -10, &[40, 130, 260]),
        ("shoot", front, shoot, -11, &[20, 260]),
        ("paint", start, Pad { mv: vec2(0.5, 0.0), ..shoot }, -11, &[60, 500]),
        ("saw", bridge, act, -12, &[60, 150, 300, 420]),
        ("search", bush, act, -13, &[60, 100]),
        ("push", (vec2(-3.0, -5.5), vec2(0.0, -1.0)), run, -1, &[40, 60, 80]),
        ("duck", (vec2(-3.5, -1.2), vec2(0.0, -1.0)), Pad::default(), -1, &[20]),
        ("ducks", lake, run, -7, &[230, 300, 420]),
        ("swim", lake, run, -1, &[220, 235, 250, 265]),
        ("gorge", gorge, run, 100, &[125]),
        ("rescue", gorge, fwd, -1, &[250, 330, 400, 440]),
        ("cliff", cliff, run, -1, &[110, 130, 150, 170, 190, 210, 230, 250, 270, 290]),
        ("lake", lake, fwd, -1, &[40, 380]),
        ("soccer", site(Kind::Soccer), run, -1, &[30, 100]),
        ("golf", site(Kind::Golf), act, -3, &[60, 150]),
        ("basket", site(Kind::Basket), act, -4, &[25, 90, 140, 175]),
        ("chop", tree, act, -1, &[20, 40, 55, 330, 380, 480]),
    ];
    let q = *w.places();
    let hill = q.hill.unwrap_or(q.garage);
    let off = |s: &crate::world::Spot, x: f32, z: f32, d: Vec2| (s.place(x, z), d);
    let rest = Pad::default();
    let left = Pad { mv: vec2(-0.6, -0.8), ..run };
    let places: &[Scene] = &[
        ("garage", off(&q.garage, 0.0, -8.5, q.garage.dir), rest, -20, &[20]),
        ("fling", (wall.0 - wall.1 * 3.5, wall.1), act, -21, &[24, 40, 55, 75, 130]),
        ("door", off(&q.garage, 1.2, -8.0, q.garage.dir), act, -22, &[30, 110, 260]),
        ("buggy", off(&q.garage, 0.0, 2.0, -q.garage.dir), run, -23, &[60, 130, 200, 280]),
        ("curve", off(&q.garage, 0.0, 2.0, -q.garage.dir), left, -23, &[200, 330]),
        ("boat", (vec2(q.boat.pos.x, q.boat.pos.z), q.boat.dir), rest, -24, &[20]),
        ("sail", (vec2(q.boat.pos.x, q.boat.pos.z), q.boat.dir), left, -25, &[90, 200, 320]),
        ("tower", off(&q.tower, -3.0, -13.0, (q.tower.dir + vec2(q.tower.dir.y, -q.tower.dir.x) * 0.2).normalize()), rest, -26, &[20]),
        ("ladder", off(&q.tower, -1.1, -3.6, q.tower.dir), run, -27, &[60, 100, 150, 175, 200]),
        ("dive", off(&q.tower, 1.15, 2.4, q.tower.dir), run, -28, &[20, 60, 75, 90, 105, 120, 135, 150, 200]),
        ("bath", lake, run, -29, &[260, 380]),
        ("drink", start, act, -34, &[60, 110]),
        ("fly", start, rest, -35, &[60, 330]),
        ("under", start, rest, -38, &[300, 420]),
        ("spear", start, rest, -39, &[325, 345, 385]),
        ("angle", start, rest, -40, &[150, 420]),
        ("grate", start, rest, -41, &[60]),
        ("stick", start, rest, -42, &[60]),
        ("firenight", start, rest, -43, &[60]),
        ("pilot", start, rest, -37, &[60]),
        ("chute", start, rest, -36, &[200, 330]),
        ("cave", off(&q.cave, 0.8, -8.0, q.cave.dir), rest, -44, &[30]),
        ("hack", off(&q.cave, 0.0, -0.95, q.cave.dir), rest, -59, &[40, 160]),
        ("cache", off(&q.garage, 5.0, -9.0, q.garage.dir), rest, -60, &[30, 80]),
        ("bow", bow, rest, -61, &[40, 230, 330]),
        ("console", off(&q.cave, 0.35, 3.7, q.cave.dir), rest, -45, &[30]),
        ("hill", off(&hill, 2.0, -14.0, hill.dir), rest, -50, &[30]),
        ("lift", off(&hill, 16.0, 3.5, hill.dir), rest, -51, &[30, 700, 1800]),
        ("ski", off(&hill, 0.0, 112.0, -hill.dir), fwd, -52, &[120, 420, 700, 760, 800]),
        ("sled", off(&hill, 0.0, 100.0, -hill.dir), fwd, -53, &[60, 420]),
        ("winter", off(&hill, 5.0, 100.0, hill.dir), rest, -54, &[30]),
        ("daisies", off(&q.meadow, 0.0, -13.0, q.meadow.dir), rest, -55, &[20]),
        ("angel", off(&q.meadow, 0.0, -1.0, q.meadow.dir), rest, -56, &[45, 160, 230, 360, 640]),
        ("flute", off(&q.garage, 5.0, 9.0, q.garage.dir), rest, -57, &[60, 200]),
        ("goat", off(&q.garage, 5.0, 9.0, q.garage.dir), rest, -58, &[420, 700, 900]),
        ("cow", off(&q.garage, 0.0, -9.0, q.garage.dir), rest, -62, &[30, 500, 660, 760, 1500]),
        ("cowride", off(&q.garage, 0.0, -9.0, q.garage.dir), rest, -63, &[20, 200, 320]),
        ("juke", (vec2(3.6, 0.6), vec2(0.6, -0.8).normalize()), act, -33, &[20, 45, 90]),
        ("dusk", start, rest, -32, &[30]),
        ("night", start, rest, -30, &[30]),
        ("nightlake", lake, fwd, -30, &[40, 200]),
        ("firework", start, act, -31, &[40, 200, 400, 430, 490, 560, 640, 720, 800]),
    ];
    // PIXEL_ONLY=a,b beschränkt auf einzelne Szenen
    let only = std::env::var("PIXEL_ONLY").unwrap_or_default();
    if only.split(',').any(|o| o == "help") {
        for (n, pad) in (0..crate::help::COUNT).flat_map(|n| [(n, true), (n, false)]) {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            crate::help::draw(&mut c, n, pad);
            // Bildzeilen wie bei den Szenen von unten nach oben
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/help_{n}{}.rgba", if pad { "p" } else { "t" }), &px).expect("Bild schreiben");
        }
    }
    let takes = takes();
    if takes.iter().any(|t| t.0 == "sounds") {
        for (name, bytes) in crate::music::sounds() {
            std::fs::write(format!("{dir}/{name}.wav"), bytes).expect("Geräusch schreiben");
        }
    }
    for (name, from, to) in takes.iter().filter(|t| t.0.starts_with("play")) {
        let mut q = crate::arcade::Console::new([name == "playmine", true], [0; 2]);
        for i in 0..*to {
            q.demo(crate::game::DT);
            if i >= *from && (i - from) % 2 == 0 {
                let mut c = crate::textures::Canvas::new(W as i32, H as i32);
                q.draw(&mut c, true);
                let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
                film(dir, name, *from, &px);
            }
        }
    }
    if only.split(',').any(|o| o == "arcade") {
        for game in 0..2 {
            let mut q = crate::arcade::Console::new([true; 2], [120, 0]);
            for i in 0..=700 {
                let fire = i == 40 || (i > 60 && i % 110 < 5);
                q.step(vec2((i > 60) as i32 as f32, (game == 1 && (10..20).contains(&i)) as i32 as f32), fire, crate::game::DT);
                if [30, 100, 420, 700].contains(&i) {
                    let mut c = crate::textures::Canvas::new(W as i32, H as i32);
                    q.draw(&mut c, game == 0);
                    let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
                    std::fs::write(format!("{dir}/arcade{game}_{i:03}.rgba"), &px).expect("Bild schreiben");
                }
            }
        }
    }
    if only.split(',').any(|o| o == "bag") {
        let mut some = Game::new(1).sports;
        (some.gun, some.coins, some.ducks, some.spray, some.rockets, some.tool) = (true, 3, 2, 7, 1, Tool::Coin);
        for n in [11, 12] {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            crate::inventory::draw(&mut c, &some, n, n == 11);
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/bag_{n}.rgba"), &px).expect("Bild schreiben");
        }
    }
    if only.split(',').any(|o| o == "setup") {
        for (n, sky) in [crate::setup::Sky::Auto, crate::setup::Sky::Night, crate::setup::Sky::Day].into_iter().enumerate() {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            crate::setup::draw(&mut c, &crate::setup::Settings { sky, ..Default::default() }, ([0, 7, 7][n], n == 2), n == 0, (20, 51));
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/setup_{n}.rgba"), &px).expect("Bild schreiben");
        }
    }
    for (name, (at, d), pad, jump, when) in scenes.iter().chain(places) {
        if !only.is_empty() && !only.split(',').any(|o| o == *name) {
            continue;
        }
        let mut g = Game::new(seed);
        g.player.pos = vec3(at.x, g.world.height(at.x, at.y), at.y);
        g.stream(usize::MAX);
        g.player.face = *d;
        g.cam.yaw = d.x.atan2(-d.y);
        g.cam.focus = g.player.pos;
        let mut fired = false;
        match *jump {
            -21 => g.sports.ducks = 2,
            -22 => g.sports.remote = true,
            -23 => {
                let v = &mut g.things;
                let gate = v.garage.as_mut().unwrap();
                (gate.open, gate.t) = (true, 1.0);
                v.board(&mut g.player, 0);
            }
            -25 => g.things.board(&mut g.player, 1),
            -24 => g.player.pos = vec3(at.x, 0.0, at.y) - vec3(d.y, 0.0, -d.x) * 7.0,
            -28 => g.player.pos.y = 6.25,
            -30 => g.night = 1.0,
            -34 => (g.sports.drinks, g.sports.tool) = (1, Tool::Drink),
            -39..=-38 => {
                let q = g.world.places().tower.place(0.0, 10.0);
                g.player.pos = vec3(q.x, -1.15, q.y);
                g.player.enter(crate::player::State::Swim);
                g.cam.focus = g.player.pos;
                g.sports.tool = Tool::Harpoon;
            }
            -40 => {
                let i = g.things.vehicles.iter().position(|v| v.kind == crate::drive::Ride::Boat).unwrap();
                g.things.board(&mut g.player, i);
                g.cam.focus = g.player.pos;
                g.cam.yaw = g.player.face.x.atan2(-g.player.face.y) + 0.9;
                g.sports.tool = Tool::Rod;
            }
            -43..=-41 => {
                use crate::fishing::{Camp, Rack};
                g.night = (*jump == -43) as i32 as f32;
                let at = g.player.pos + vec3(0.0, 0.0, -1.4);
                let at = vec3(at.x, g.world.height(at.x, at.z), at.z);
                let rack = if *jump == -42 { Rack::Stick } else { Rack::Grate };
                g.things.camps.push(Camp { pos: at, stones: 8, wood: true, burn: 100.0, fish: Some(if *jump == -41 { 20.0 } else { 1.0 }), rack });
                g.things.logs.push(at + vec3(1.8, 0.0, -0.4));
                g.things.sticks.push(at + vec3(1.9, 0.0, 0.9));
                g.cam.yaw = 0.8;
                g.cam.pitch = 0.35;
            }
            -37..=-35 => {
                g.player.flight = 45.0;
                g.player.take_off();
            }
            -33 => {
                let (p, yaw) = g.things.jukes[0];
                let f = vec2(yaw.sin(), yaw.cos());
                g.player.pos = p + vec3(f.x, 0.0, f.y) * 1.0;
                g.player.face = -f;
                g.cam.yaw = (-f.x).atan2(f.y) + 0.6;
                g.cam.focus = g.player.pos;
                g.sports.coins = 1;
            }
            -59 => {
                g.sports.machete = true;
                g.things.crates.clear();
            }
            -60 => {
                let q = g.player.pos + vec3(d.x, 0.0, d.y);
                g.things.caches = vec![crate::things::Cache { pos: q, open: false }];
            }
            -61 => (g.sports.bow, g.sports.tool) = (true, crate::inventory::Tool::Bow),
            -57 => (g.sports.flute, g.sports.tool) = (true, crate::inventory::Tool::Flute),
            -58 => {
                g.things.goat = crate::goat::Goat::called(&g.world, g.player.pos, g.player.face);
                g.sports.salt = 1;
            }
            -62 | -63 => {
                let side = vec3(d.y, 0.0, -d.x);
                let mut at = g.player.pos;
                g.things.crates.clear();
                g.things.cows.clear();
                for k in 0..3 {
                    let q = at + side * (k as f32 * 3.4) + vec3(d.x, 0.0, d.y) * k as f32;
                    let mut c = crate::cow::Cow::new(vec3(q.x, g.world.height(q.x, q.z), q.z));
                    c.face = *d;
                    g.things.cows.push(c);
                }
                at -= side * if *jump == -62 { 0.95 } else { 1.1 };
                if *jump == -63 {
                    g.things.add(Spawn::Crate(vec3(at.x, g.world.height(at.x, at.z), at.z)));
                }
                g.player.pos = vec3(at.x, g.world.height(at.x, at.z) + if *jump == -63 { 1.2 } else { 0.0 }, at.z);
                g.player.face = vec2(side.x, side.z);
            }
            -52 => g.player.strap(crate::player::Board::Ski),
            -53 => g.player.strap(crate::player::Board::Sled),
            -45 => g.sports.games = [true; 2],
            -32 => g.night = 0.5,
            -31 => {
                g.night = 1.0;
                (g.sports.rockets, g.sports.matches) = (1, 1);
                g.sports.tool = Tool::Rockets;
            }
            _ => {}
        }
        if *jump == -5 {
            g.things.balls.clear();
            g.things.add(Spawn::Ball(vec3(0.5, g.world.height(0.5, 0.0), 0.0), Kind::Golf));
        }
        let last = takes.iter().filter(|t| t.0 == *name).map(|t| t.2).max().unwrap_or(*when.last().unwrap());
        for i in 0..=last {
            let mut p = *pad;
            p.jump = i == *jump;
            // Putten bzw. werfen: beim idealen Druck loslassen
            if *jump == -3 || *jump == -4 {
                let ideal = g.sports.ideal(&g.world, &g.player, &g.things);
                fired |= matches!((ideal, g.sports.charging()), (Some((i, _)), Some(k)) if (i - k).abs() < 0.03);
                p.act = !fired && !(*jump == -4 && (6..30).contains(&i));
            }
            // Von schräg vorn auf die Hände schauen
            if (-13..=-8).contains(jump) && *jump != -11 && *jump != -10 {
                g.cam.yaw = d.x.atan2(-d.y) + if *jump == -12 { -0.7 } else { 0.85 };
                g.cam.pitch = 0.45;
            }
            if *jump == -8 {
                p.act = !(230..=280).contains(&i) || *name == "hammer";
            }
            match *jump {
                -21 => {
                    g.cam.yaw = d.x.atan2(-d.y) + 0.7;
                    p.act = i < 5;
                }
                -22 | -31 | -33 => p.act = i < 5,
                -34 => {
                    p.act = i < 5;
                    g.cam.yaw = 2.2;
                }
                -24 => g.cam.yaw = d.y.atan2(d.x) + 0.25,
                -25 if i < 210 => p.mv.x = 0.0,
                -26 => g.cam.pitch = 0.12,
                -27 => g.cam.yaw = d.x.atan2(-d.y) + 0.9,
                -28 => {
                    g.cam.yaw = d.x.atan2(-d.y) + 1.35;
                    p.mv = Vec2::from_angle(-1.35).rotate(vec2(0.0, -1.0)) * 0.5;
                    p.jump = i == 66 || i == 80;
                }
                -29 => g.cam.yaw = d.x.atan2(-d.y) + if i > 300 { 2.2 } else { 1.0 },
                _ => {}
            }
            if *jump == -35 {
                p.jump_held = i < 90;
                p.run = true;
                g.cam.yaw = 1.2;
                p.mv = if i > 100 { vec2(-1.0, 0.0) } else { Vec2::ZERO };
            }
            if (-39..=-38).contains(jump) {
                p.dive = i < 100;
                p.act = *jump == -39 && i == 310;
                if *jump == -38 { p.mv = vec2(0.0, -0.6); }
            }
            if *jump == -39 {
                g.cam.yaw = g.player.face.x.atan2(-g.player.face.y) + 1.2;
                if i == 300 {
                    let f = g.player.face;
                    let at = g.player.pos + vec3(f.x * 4.0, 1.0, f.y * 4.0);
                    if let Some(q) = g.things.shoal.fish.first_mut() {
                        q.pos = at;
                    }
                }
            }
            if *jump == -40 {
                p.act = i == 20;
            }
            match *jump {
                -50 => g.cam.pitch = 0.05,
                -51 => {
                    p.act = i == 5;
                    g.cam.yaw = d.x.atan2(-d.y) + 0.9;
                }
                -54 => {
                    g.cam.yaw = d.x.atan2(-d.y) + 2.7;
                    g.cam.pitch = 0.1;
                }
                -57 | -58 => {
                    g.cam.yaw = d.x.atan2(-d.y) + 2.4;
                    p.act = i == if *jump == -57 { 5 } else { 600 };
                }
                -62 => {
                    g.cam.yaw = d.x.atan2(-d.y) + 2.5;
                    p.act = g.things.cows[0].ready(g.player.pos) && i > 40 && i % 2 == 0;
                }
                -63 => {
                    g.cam.yaw = d.x.atan2(-d.y) + if i < 60 { 2.6 } else { 0.9 };
                    p.act = i == 40;
                    p.run = true;
                    p.mv = if i > 90 { Vec2::from_angle(2.0).rotate(vec2(0.0, -1.0)) } else { Vec2::ZERO };
                }
                -59 => p.act = i < 150 && i % 7 < 4,
                -60 => p.act = i == 40,
                -61 => {
                    p.act = (20..250).contains(&i);
                    if i < 300 {
                        g.cam.yaw = d.x.atan2(-d.y) + 1.9;
                    }
                }
                -56 => {
                    p.act = i == 5;
                    p.mv = vec2(if (520..640).contains(&i) { 1.0 } else { 0.0 }, 0.0);
                }
                _ => {}
            }
            if *jump == -37 {
                g.cam.yaw = 3.5;
                g.cam.pitch = 0.1;
            }
            if *jump == -36 {
                p.jump_held = i < 130;
                p.act = i == 140;
                g.cam.yaw = 1.2;
                p.run = true;
                p.mv = if i > 60 { vec2(-1.0, 0.0) } else { Vec2::ZERO };
            }
            if *jump == -9 {
                g.sports.tool = Tool::Bat;
            }
            if *jump == -10 && i == 0 {
                g.sports.spray = 9;
                g.sports.tool = Tool::Can;
            }
            if *jump == -10 {
                // Sprühen, dann zurücktreten und schräg darauf schauen
                p.act = i < 20;
                p.mv = if (120..190).contains(&i) { vec2(0.75, 0.6) } else { Vec2::ZERO };
                g.cam.yaw = d.x.atan2(-d.y);
            }
            if *jump == -11 {
                g.sports.gun = true;
            }
            if *jump == -12 {
                g.sports.saw = true;
                p.act = i < 290;
            }
            if *jump == -13 && i == 0 {
                g.sports.searched = 9;
            }
            if *jump == -7 {
                // Drei Enten aussetzen, dann zusehen
                if i == 0 {
                    g.sports.ducks = 3;
                }
                p.act = i > 150 && i < 225 && i % 25 == 0;
                if i > 225 {
                    p.mv = Vec2::ZERO;
                }
            }
            if *jump == -6 {
                // Für das Prüfbild die Kiste sicher finden
                g.sports.dry = 9;
                p.dig = i < 250;
                // Schräg von der Seite zeigen
                g.cam.yaw = -1.0;
            }
            if *jump == -5 {
                p.act = i < 138;
            }
            g.step(&p);
            if i % 20 == 0 {
                g.stream(usize::MAX);
            }
            let live: Vec<i32> = takes.iter().filter(|t| t.0 == *name && (t.1..t.2).contains(&i) && (i - t.1) % 2 == 0).map(|t| t.1).collect();
            if !live.is_empty() || (takes.is_empty() && when.contains(&i)) {
                let gl = unsafe { get_internal_gl() };
                let ctx = gl.quad_context;
                let t = r.resize(ctx, W, H);
                r.draw(ctx, &g, usize::MAX);
                let mut px = vec![0u8; (W * H * 4) as usize];
                ctx.texture_read_pixels(t, &mut px);
                if takes.is_empty() {
                    std::fs::write(format!("{dir}/{name}_{i:03}.rgba"), &px).expect("Bild schreiben");
                }
                live.iter().for_each(|from| film(dir, name, *from, &px));
            }
        }
        println!("{name}: {:?} bei {}", g.player.state, g.player.pos);
        // Reste der Chunks gehören zur selben Welt und bleiben gültig.
    }
}
