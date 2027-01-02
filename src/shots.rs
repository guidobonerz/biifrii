//! Prüfbilder: PIXEL_SHOTS=<ordner> spielt feste Szenen ab und speichert sie als Rohbilder.
//! Film: PIXEL_FILM=szene:von:bis,... nimmt dazu Schritte fortlaufend auf (60 Bilder je Sekunde), siehe tools/trailer.py.

use crate::things::flat;
use crate::player::Input;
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
        ("flip", start, Pad { run: true, jump_held: true, ..side }, 90, &[100, 118, 130, 142, 154, 166, 190, 215]),
        ("backflip", start, Pad { run: true, jump_held: true, ..side }, 90, &[118, 130, 142, 154]),
        ("sideflip", start, Pad { run: true, jump_held: true, ..side }, 90, &[118, 130, 142, 154]),
        ("straddle", start, Pad { run: true, jump_held: true, ..back }, 90, &[100, 125, 145, 190]),
        ("vault", start, Pad { run: true, jump_held: true, ..side }, 90, &[176, 184, 192, 200]),
        ("rollout", start, Pad { run: true, jump_held: true, ..side }, 90, &[250, 258, 266, 274, 282, 290, 298, 306]),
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
        ("tread", lake, Pad::default(), -1, &[10, 40]),
        ("crawl", lake, run, -1, &[60, 72, 84, 96, 108, 120]),
        ("breast", lake, fwd, -1, &[100, 116, 132, 148, 164, 180]),
        ("frog", lake, Pad { jump_held: false, ..fwd }, -1, &[100, 116, 132, 148, 164, 180]),
        ("dolphin", lake, Pad { jump_held: false, ..run }, -1, &[100, 108, 116, 124, 132, 140]),
        ("lilies", start, Pad::default(), -1, &[20]),
        ("weeds", start, Pad::default(), -1, &[20, 60]),
        ("shoal", lake, Pad::default(), -1, &[300, 330, 700]),
        ("gorge", gorge, run, 100, &[125]),
        ("rescue", gorge, fwd, -1, &[250, 330, 400, 440]),
        ("cliff", cliff, run, -1, &[110, 130, 150, 170, 190, 210, 230, 250, 270, 290]),
        ("lake", lake, fwd, -1, &[40, 380]),
        ("soccer", site(Kind::Soccer), run, -1, &[30, 100]),
        ("golf", site(Kind::Golf), act, -3, &[60, 150]),
        ("basket", site(Kind::Basket), act, -4, &[25, 90, 140, 175]),
        ("chop", tree, act, -1, &[20, 40, 55, 330, 380, 480]),
        ("forest", start, Pad::default(), -1, &[30]),
        ("house", start, Pad::default(), -1, &[30]),
        ("hut", start, Pad::default(), -1, &[60]),
        ("lookout", start, Pad::default(), -1, &[30]),
        ("rope", start, fwd, -1, &[60]),
        ("logs", start, Pad::default(), -1, &[30]),
        ("zip", start, act, -1, &[90, 200]),
        ("bomb", start, act, -1, &[60, 140]),
        ("draw", wall, act, -1, &[60, 400]),
        ("cans", start, act, -1, &[80, 130]),
        ("mud", start, Pad::default(), -1, &[30]),
        ("wallow", start, act, -1, &[120, 240, 600]),
        ("fruit", start, act, -1, &[10, 100]),
        ("pat", start, act, -1, &[5, 90, 285]),
        ("cherry", start, Pad::default(), -1, &[2, 30, 60]),
        ("spit", start, Pad::default(), -1, &[100, 400, 470, 500]),
        ("hens", start, Pad::default(), -1, &[2, 60, 150, 200, 290]),
        ("castle0", start, Pad::default(), -1, &[2, 200, 420, 830]),
        ("castle1", start, Pad::default(), -1, &[420, 830]),
        ("castle2", start, Pad::default(), -1, &[420, 830, 960]),
        ("rabbits", start, Pad::default(), -1, &[2, 40, 160, 190, 215]),
        ("deer", start, Pad::default(), -1, &[2, 40, 160, 190, 215]),
        ("croc", start, Pad::default(), -1, &[100, 260, 330]),
        ("shark", start, Pad::default(), -1, &[100, 260, 330]),
        ("crocswim", start, Pad::default(), -1, &[330, 370, 410, 450]),
        ("sharkswim", start, Pad::default(), -1, &[330, 360, 390, 420]),
        ("abyss", start, Pad { dive: true, ..Pad::default() }, -1, &[60, 420, 1000, 1500]),
        ("crabs", start, Pad::default(), -1, &[40, 90]),
        ("toad", start, Pad::default(), -1, &[60]),
        ("snails", start, Pad::default(), -1, &[60]),
        ("anthill", start, Pad::default(), -1, &[30]),
        ("trail", start, Pad::default(), -1, &[30]),
        ("tinyhill", start, Pad::default(), -1, &[60]),
        ("nest", start, Pad::default(), -1, &[60]),
        ("store", start, Pad::default(), -1, &[60]),
        ("nursery", start, Pad::default(), -1, &[60]),
        ("queen", start, Pad::default(), -1, &[60]),
        ("bees", start, Pad::default(), -1, &[150]),
        ("dragonfly", start, Pad::default(), -1, &[600]),
        ("krakenzoom", start, Pad::default(), -1, &[20, 60]),
        ("tinydig", start, Pad::default(), -1, &[30, 60, 330]),
        ("tinygun", start, Pad::default(), -1, &[8]),
        ("crabzoom", start, Pad::default(), -1, &[2]),
        ("frogzoom", start, Pad::default(), -1, &[2]),
        ("snailzoom", start, Pad::default(), -1, &[2]),
        ("woodrim", start, Pad::default(), -1, &[30]),
        ("woodbrook", start, Pad::default(), -1, &[30]),
        ("woodlog", start, Pad::default(), -1, &[30]),
        ("woodhut", start, Pad::default(), -1, &[30]),
        ("wooddoor", start, Pad::default(), -1, &[30]),
        ("woodgloom", start, Pad::default(), -1, &[30]),
        ("woodnight", start, Pad::default(), -30, &[30]),
        ("woodeyes", start, Pad::default(), -1, &[30, 150]),
        ("woodfox", start, Pad::default(), -1, &[30, 150, 210, 250]),
        ("woodbadger", start, Pad::default(), -1, &[30]),
        ("woodhog", start, Pad::default(), -1, &[30]),
        ("woodowl", start, Pad::default(), -1, &[30]),
        ("woodcrawl", start, Pad::default(), -1, &[30]),
        ("beezoom", start, Pad::default(), -1, &[2, 40]),
        ("dragonzoom", start, Pad::default(), -1, &[2, 300]),
        ("moonin", start, Pad::default(), -1, &[60]),
        ("moonhall", start, Pad::default(), -1, &[60]),
        ("moonland", start, Pad::default(), -1, &[30, 200]),
        ("moonrun", start, Pad { run: true, jump_held: false, ..fwd }, -1, &[150, 330]),
        ("moonflag", start, Pad { act: true, ..Pad::default() }, -1, &[60, 150, 330]),
        ("moondoor", start, Pad::default(), -1, &[60]),
        ("mooncave", start, Pad::default(), -1, &[60]),
        ("moongate", start, Pad::default(), -1, &[60]),
        ("moonhut", start, Pad::default(), -1, &[40, 400]),
        ("moonbed", start, Pad::default(), -1, &[400]),
        ("moonfire", start, Pad::default(), -1, &[400]),
        ("reef", start, Pad::default(), -1, &[300]),
        ("seabed", start, Pad::default(), -1, &[700]),
        ("beach", start, Pad::default(), -1, &[30]),
        ("freshshore", start, Pad::default(), -1, &[30]),
        ("steeple", start, Pad::default(), -1, &[30]),
        ("sunken", start, Pad::default(), -1, &[200]),
        ("sunktop", start, Pad::default(), -1, &[30]),
        ("sunkchurch", start, Pad::default(), -1, &[30]),
        ("sunknave", start, Pad::default(), -1, &[60]),
        ("sunkhouse", start, Pad::default(), -1, &[30]),
        ("sunkroom", start, Pad::default(), -1, &[60]),
        ("sunkbell", start, Pad::default(), -1, &[60]),
        ("fishes", start, Pad::default(), -1, &[2]),
        ("crag", start, Pad::default(), -1, &[30]),
        ("flagroll", start, Pad::default(), -1, &[30]),
        ("glowlake", start, Pad::default(), -1, &[60]),
        ("glowin", start, Pad::default(), -1, &[30]),
        ("glowa", start, Pad::default(), -1, &[90, 300]),
        ("glowb", start, Pad::default(), -1, &[90, 300]),
        ("glowc", start, Pad::default(), -1, &[90, 300]),
        ("kraken", start, Pad::default(), -1, &[60, 200, 330]),
        ("deepdive", start, Pad { jump_held: false, ..fwd }, -1, &[60, 240, 420, 600]),
        ("stones", start, Pad::default(), -1, &[20, 60]),
        ("net", start, Pad::default(), -1, &[90, 560, 660, 700, 720, 740]),
        ("hatch", start, Pad::default(), -1, &[30]),
        ("office", start, Pad::default(), -1, &[30]),
        ("prank", start, Pad::default(), -1, &[30, 110, 190, 270, 330, 420]),
        ("cubicle", start, Pad::default(), -1, &[30]),
        ("boil", start, Pad::default(), -1, &[2, 200, 1180, 1290]),
        ("plug", start, Pad::default(), -1, &[2, 230, 2400, 9800]),
        ("abseil", start, Pad::default(), -1, &[16, 24, 32, 45, 60, 100, 200, 345, 700]),
        ("booth", start, Pad::default(), -1, &[20, 190, 250, 420, 480, 560]),
        ("clay", start, Pad::default(), -1, &[20, 330, 420, 760]),
        ("tins", start, Pad::default(), -1, &[20, 480, 700, 900]),
        ("chest", start, Pad::default(), -1, &[20, 120, 420]),
        ("musk", start, Pad::default(), -1, &[28, 75, 90, 196, 250, 310, 330, 345]),
        ("zuck", start, Pad::default(), -1, &[28, 75, 90, 196, 250, 310, 330, 345]),
        ("bezos", start, Pad::default(), -1, &[28, 75, 90, 196, 250, 310, 330, 345]),
        ("dock", start, Pad::default(), -1, &[30, 110, 300]),
        ("moor", start, Pad::default(), -1, &[20, 260]),
        ("dive", start, Pad::default(), -1, &[30, 200, 420, 800]),
        ("geode", start, Pad::default(), -1, &[60, 130]),
        ("bats", start, Pad::default(), -1, &[40, 200, 300, 340, 380, 430]),
        ("mummy", start, Pad::default(), -1, &[30, 190, 300, 560, 640, 760, 860, 1000, 1160]),
        ("milk", start, Pad::default(), -1, &[2, 60, 300, 330, 600]),
        ("cowfront", start, Pad::default(), -1, &[30]),
        ("cowside", start, Pad::default(), -1, &[30]),
        ("cowwalk", start, Pad::default(), -1, &[30, 38, 46, 54]),
        ("cowtrot", start, Pad::default(), -1, &[30, 38, 46, 54]),
        ("cowedge", start, Pad::default(), -1, &[30, 150]),
        ("cowslope", start, Pad::default(), -1, &[30, 150]),
        ("cowgraze", start, Pad::default(), -1, &[400]),
        ("shrooms", start, Pad::default(), -1, &[5]),
        ("dragon", start, act, -1, &[60, 100]),
        ("drakestand", start, Pad::default(), -1, &[60, 200]),
        ("drakeback", start, Pad::default(), -1, &[200]),
        ("drakewalk", start, Pad { mv: vec2(1.0, 0.0), ..Pad::default() }, -1, &[100, 112, 124, 136]),
        ("drakerun", start, Pad { mv: vec2(1.0, 0.0), run: true, ..Pad::default() }, -1, &[140, 150, 160, 170]),
        ("drakefly", start, Pad { mv: vec2(1.0, 0.0), jump_held: true, ..Pad::default() }, 10, &[20, 40, 120, 135, 150, 165, 180, 195]),
        ("drakeaway", start, Pad { jump_held: true, run: true, ..fwd }, 10, &[100, 200, 300]),
        ("drakeflame", start, Pad { act: true, mv: vec2(0.7, -0.7), run: true, ..Pad::default() }, -1, &[200, 260]),
        ("nose", start, Pad::default(), -1, &[100]),
        ("eyes", start, Pad::default(), -1, &[200]),
        ("mouth", start, Pad::default(), -1, &[8]),
        ("grotto", start, Pad::default(), -1, &[40, 300, 1800, 1900]),
        ("coaster", start, Pad::default(), -1, &[1400, 1540, 1580, 1620, 1660, 1720]),
        ("icecream", start, Pad { act: true, ..Pad::default() }, -1, &[5, 90, 150, 220, 300, 400]),
        ("beans", start, Pad::default(), -1, &[30, 110, 140, 170, 420, 1200]),
        ("vinetop", start, Pad::default(), -1, &[20]),
        ("carpet", start, Pad { mv: vec2(0.0, -1.0), run: true, ..Pad::default() }, -1, &[40, 180, 260]),
        ("falls", start, Pad::default(), -1, &[60]),
        ("tarn", start, Pad::default(), -1, &[60]),
        ("tarnside", start, Pad::default(), -1, &[60]),
        ("behind", start, Pad::default(), -1, &[60]),
        ("minegate", start, Pad::default(), -1, &[30]),
        ("maze", start, Pad::default(), -1, &[20, 300, 560]),
        ("mazepond", start, Pad::default(), -1, &[60]),
        ("mazecart", start, Pad::default(), -1, &[60]),
        ("mazedwarf", start, Pad::default(), -1, &[100]),
        ("mazechest", start, Pad::default(), -1, &[60]),
        ("shaft", start, Pad::default(), -1, &[60, 300, 420, 520, 640, 760, 900, 1050, 1200, 1400, 1600, 1800, 4500, 4650, 4720, 4800, 4850, 4900]),
        ("berth", start, Pad::default(), -1, &[5]),
        ("raft", start, Pad::default(), -1, &[330, 370, 410, 450, 520, 700, 760, 1000]),
        ("spire", start, Pad::default(), -1, &[5]),
        ("bird", start, Pad { jump_held: true, ..Pad::default() }, -1, &[60, 72, 84, 96, 160, 260]),
        ("wings", start, Pad { mv: vec2(0.0, -1.0), run: true, ..Pad::default() }, -1, &[150, 160, 170, 180, 190, 330]),
        ("skate", start, Pad::default(), -1, &[300, 560, 760]),
        ("tramp", start, Pad { jump: true, jump_held: true, ..Pad::default() }, -1, &[5, 640]),
        ("stunt", start, Pad::default(), -1, &[45, 60, 75]),
        ("split", start, Pad::default(), -1, &[70]),
        ("board", start, Pad { act: true, ..Pad::default() }, -1, &[5, 200]),
        ("flume", start, Pad::default(), -1, &[230, 420]),
        ("bungee", start, Pad::default(), -1, &[70, 110, 300]),
        ("nuts", start, Pad::default(), -1, &[330, 420, 1300]),
        ("sculpt", start, Pad { act: true, ..Pad::default() }, -1, &[60, 560, 1010]),
        ("smash", start, Pad { act: true, ..Pad::default() }, -1, &[125]),
        ("statues", start, Pad::default(), -1, &[5]),
        ("title", start, Pad::default(), -1, &[130]),
        ("pickboy", start, Pad::default(), -1, &[130]),
        ("pickgirl", start, Pad::default(), -1, &[130]),
        ("dena", start, Pad::default(), -1, &[10]),
        ("denb", start, Pad::default(), -1, &[10]),
        ("denc", start, Pad::default(), -1, &[90]),
        ("dend", start, Pad::default(), -1, &[100, 180, 300, 420, 560, 660, 820, 960]),
        ("denn", start, Pad::default(), -1, &[10]),
        ("dene", start, Pad::default(), -1, &[60]),
        ("denf", start, Pad::default(), -1, &[60]),
        ("girl", start, Pad { run: true, ..back }, -1, &[10, 60]),
        ("boy", start, Pad { run: true, ..back }, -1, &[10, 60]),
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
        ("gates", (vec2(q.boat.pos.x, q.boat.pos.z), q.boat.dir), Pad::default(), -25, &[2, 200]),
        ("tunnel", start, Pad::default(), -1, &[2, 150, 330, 480]),
        ("hilltop", start, Pad::default(), -1, &[2]),
        ("surf", start, Pad::default(), -1, &[2, 120, 250, 330, 420, 560]),
        ("bull", start, Pad::default(), -1, &[2, 60, 200, 330]),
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
        ("lift", off(&hill, 26.0, 3.5, hill.dir), rest, -51, &[30, 700, 1800]),
        ("ski", off(&hill, 0.0, 205.0, -hill.dir), fwd, -52, &[60, 160, 260, 360, 460]),
        ("golf0", start, Pad::default(), -1, &[20]),
        ("golf1", start, Pad::default(), -1, &[20]),
        ("golf2", start, Pad::default(), -1, &[20]),
        ("golf3", start, Pad { act: true, ..Pad::default() }, -1, &[20, 90]),
        ("golf4", start, Pad::default(), -1, &[20]),
        ("slalom", off(&hill, -3.0, 196.0, -hill.dir), rest, -1, &[20]),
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
    if only.split(',').any(|o| o == "hud") {
        // Anzeige, Inventar, Hilfe und Setup in jeder Sprache
        for l in crate::lang::Lang::ALL {
            crate::lang::set(l);
            let mut g = Game::new(seed);
            g.stream(usize::MAX);
            (g.sports.points, g.sports.spray, g.sports.tool) = (120, 7, Tool::Can);
            g.player.trip = Some(crate::fungus::Trip { kind: crate::fungus::Magic::Eyes, left: 9.0 });
            for page in 0..6 {
                let mut c = crate::textures::Canvas::new(W as i32, H as i32);
                match page {
                    0 => {
                        g.sports.message = Some(("SCHLAMM! WIRF IHN MIT AKTION.".to_string(), 2.0));
                        crate::hud(&mut c, &g, true, false, false, true);
                    }
                    1 => crate::palette(&mut c, &g, true),
                    2 => crate::hud(&mut c, &g, true, true, false, false),
                    3 => crate::inventory::draw(&mut c, &g.sports, 26, false),
                    4 => crate::help::draw(&mut c, crate::help::COUNT - 2, false),
                    _ => crate::setup::draw(&mut c, &crate::setup::Settings { lang: l, ..Default::default() }, (5, false), false, (20, 51)),
                }
                let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
                std::fs::write(format!("{dir}/hud_{}{page}.rgba", l.code()), &px).expect("Bild schreiben");
            }
        }
        crate::lang::set(crate::lang::Lang::German);
    }
    if only.split(',').any(|o| o == "note") {
        for n in 0..crate::spell::QUIZ.len() {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            let q = crate::spell::Spell { quiz: Some(n), text: "QUARK".into(), wrong: n > 1, tries: n, ..Default::default() };
            q.draw(&mut c, 0.1, crate::lang::Lang::ALL[n % 4], n % 2 == 1);
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/note_{n}.rgba"), &px).expect("Bild schreiben");
        }
    }
    if only.split(',').any(|o| o == "bag") {
        let mut some = Game::new(1).sports;
        (some.gun, some.coins, some.ducks, some.spray, some.rockets, some.tool) = (true, 3, 2, 7, 1, Tool::Walkman);
        some.walkman = true;
        for n in [11, 12] {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            crate::inventory::draw(&mut c, &some, n, n == 11);
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/bag_{n}.rgba"), &px).expect("Bild schreiben");
        }
    }
    if only.split(',').any(|o| o == "info") {
        use crate::version::News;
        for (n, news) in [News::Current, News::Newer("0.1.7".into()), News::Failed, News::Newer("0.1.7".into())].into_iter().enumerate() {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            if n == 3 { c.clear(); c.shade(200); crate::title::draw(&mut c, crate::title::INFO, Some(news), false) } else { crate::version::draw(&mut c, Some(news), n == 1) }
            let px: Vec<u8> = c.px.chunks(W as usize * 4).rev().flatten().copied().collect();
            std::fs::write(format!("{dir}/info_{n}.rgba"), &px).expect("Bild schreiben");
        }
    }
    if only.split(',').any(|o| o == "setup") {
        for (n, sky) in [crate::setup::Sky::Auto, crate::setup::Sky::Night, crate::setup::Sky::Day].into_iter().enumerate() {
            let mut c = crate::textures::Canvas::new(W as i32, H as i32);
            crate::setup::draw(&mut c, &crate::setup::Settings { sky, ..Default::default() }, ([0, 9, 5][n], n == 1), n == 0, (20, 51));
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
        stage(name, &mut g);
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
                g.things.camps.push(Camp { pos: at, stones: 8, wood: true, burn: 100.0, fish: Some(if *jump == -41 { 20.0 } else { 1.0 }), rack, pot: None });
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
            direct(name, &mut g, &mut p, i);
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
            if g.player.magic(crate::fungus::Magic::Dragon) {
                r.pose(&g);
            }
            close(name, &mut g);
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
                if name.starts_with("den") || *name == "split" || g.title.is_some() {
                    // Mit den Anzeigen darüber
                    let mut c = crate::textures::Canvas::new(W as i32, H as i32);
                    g.fade = 0.0;
                    crate::hud(&mut c, &g, false, false, false, *name == "denn");
                    for (p, q) in px.chunks_mut(W as usize * 4).rev().zip(c.px.chunks(W as usize * 4)) {
                        for (p, q) in p.chunks_mut(4).zip(q.chunks(4)) {
                            let a = q[3] as f32 / 255.0;
                            (0..3).for_each(|k| p[k] = (p[k] as f32 * (1.0 - a) + q[k] as f32 * a) as u8);
                        }
                    }
                }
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

/// Stellt die Figur `off` vor `at` (seitlich, davor) und schaut dorthin.
fn before(g: &mut Game, at: Vec3, n: Vec2, off: Vec2) {
    let q = vec2(at.x, at.z) + n * off.y + vec2(-n.y, n.x) * off.x;
    g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
    g.player.face = (vec2(at.x, at.z) - q).normalize_or(-n);
    g.stream(usize::MAX);
    look(g, 0.0, 0.3);
}

/// Kamera hinter die Figur, um `turn` gedreht.
fn look(g: &mut Game, turn: f32, pitch: f32) {
    let f = g.player.face;
    g.cam.yaw = f.x.atan2(-f.y) + turn;
    g.cam.pitch = pitch;
    g.cam.focus = g.player.pos + Vec3::Y * 1.35;
}

/// Aufbau der Szenen, die sich nach Bauten in der Welt richten.
fn stage(name: &str, g: &mut Game) {
    let f = g.things.forest.as_ref().unwrap();
    let (spot, floors) = (f.spot, f.floors.iter().map(|q| q.0).collect::<Vec<_>>());
    let ends: Vec<(Vec3, Vec3)> = f.spans.iter().map(|s| (s.a, s.b)).collect();
    let toward = |a: Vec3, b: Vec3| vec2(b.x - a.x, b.z - a.z).normalize();
    let mut put = |p: Vec3, face: Vec2, turn: f32, pitch: f32| {
        g.player.pos = p;
        g.player.face = face;
        g.stream(usize::MAX);
        look(g, turn, pitch);
    };
    let side = |d: Vec2| vec3(d.x, 0.0, d.y);
    match name {
        "forest" => {
            let q = spot.place(0.0, -24.0);
            let h = floors[0].y - 4.0;
            put(vec3(q.x, h, q.y), spot.dir, 0.0, 0.05);
        }
        "house" => {
            let q = spot.place(2.5, -6.0);
            put(vec3(q.x, floors[0].y - 2.0, q.y), (vec2(floors[0].x, floors[0].z) - q).normalize(), 0.0, 0.0);
        }
        "hut" => put(floors[0] + side(spot.dir) * 1.4, -spot.dir, 2.8, 0.2),
        "bomb" => put(floors[0] - side(spot.dir) * 1.9, -spot.dir, 0.0, 0.3),
        "lookout" => put(ends[2].1 - side(toward(ends[2].0, ends[2].1)) * 3.0, toward(ends[2].0, ends[2].1), 0.3, 0.3),
        "rope" => put(ends[4].0 + side(toward(ends[4].0, ends[4].1)) * 0.8, toward(ends[4].0, ends[4].1), 0.0, 0.25),
        "logs" => put(ends[5].0 - side(toward(ends[5].0, ends[5].1)) * 0.5, toward(ends[5].0, ends[5].1), 0.4, 0.35),
        "zip" => put(floors[6] - side(spot.dir) * 1.1, -spot.dir, 0.9, 0.2),
        "draw" => (g.sports.spray, g.sports.tool) = (9, Tool::Can),
        "cans" => {
            let s = g.things.stall.as_ref().unwrap();
            let (at, n) = (s.spot, s.n);
            (g.sports.sling, g.sports.tool) = (true, Tool::Sling);
            before(g, at, n, vec2(0.0, 5.0));
            look(g, 0.25, 0.2);
        }
        "mud" | "wallow" => {
            let at = g.things.puddles[0];
            before(g, at, vec2(0.0, 1.0), vec2(0.0, if name == "mud" { 3.4 } else { 0.3 }));
        }
        "fruit" => {
            let near = |p: &Vec3| p.length();
            let at = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Fruit).map(|p| p.pos).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
            (g.sports.picker, g.sports.tool) = (true, Tool::Picker);
            before(g, at, vec2(0.0, 1.0), vec2(0.0, 1.0));
            look(g, 0.7, 0.0);
        }
        "pat" => {
            g.things.cows.clear();
            g.things.drop_pat(&g.world, vec2(0.5, -0.4));
            (g.sports.bangers, g.sports.matches, g.sports.tool) = (1, 1, Tool::Banger);
            look(g, 0.8, 0.4);
        }
        "shrooms" => {
            g.things.fungi.clear();
            for (i, kind) in crate::fungus::Magic::ALL.into_iter().enumerate() {
                let q = vec2(-0.7 + i as f32 * 1.1, -0.9);
                g.things.add(Spawn::Fungus(vec3(q.x, g.world.height(q.x, q.y), q.y), kind));
            }
            look(g, 0.0, 0.5);
        }
        n if n.starts_with("drake") => {
            let kind = crate::fungus::Magic::Dragon;
            g.player.trip = Some(crate::fungus::Trip { kind, left: kind.time() });
            look(g, if n == "drakestand" { 2.5 } else if n == "drakeback" { 0.3 } else { 0.0 }, 0.12);
        }
        "dragon" | "nose" | "eyes" | "tiny" => {
            let kind = crate::fungus::Magic::ALL[["dragon", "nose", "eyes", "tiny"].iter().position(|n| *n == name).unwrap()];
            g.player.trip = Some(crate::fungus::Trip { kind, left: kind.time() });
            look(g, if kind == crate::fungus::Magic::Dragon { 1.1 } else { 2.4 }, 0.15);
        }
        "mouth" => {
            let (at, d) = crate::grotto::mouth(&g.world);
            before(g, at, d, vec2(0.6, 4.0));
            g.player.enter(crate::player::State::Swim);
            g.player.deep = true;
            g.player.pos.y = at.y + 1.0;
            look(g, 0.0, 0.05);
        }
        "grotto" | "coaster" => {
            g.enter_cave();
            g.fade = 0.0;
        }
        "lilies" | "weeds" => {
            use crate::world::WATER;
            g.player.pos = g.world.places().tower.pos;
            (0..6).for_each(|_| g.stream(usize::MAX));
            let all: Vec<_> = g.world.chunks.values().flat_map(|c| &c.props).copied().collect();
            let want = if name == "lilies" { PropKind::Lily } else { PropKind::Kelp };
            let crowd = |p: &crate::world::Prop| all.iter().filter(|q| q.kind == want && q.pos.distance(p.pos) < 6.0).count();
            let at = all.iter().filter(|p| p.kind == want).max_by_key(|p| crowd(p)).unwrap().pos;
            g.player.pos = vec3(at.x + 1.5, WATER - 1.15, at.z + 3.5);
            g.player.enter(crate::player::State::Swim);
            g.player.face = vec2(-0.4, -1.0).normalize();
            if name == "weeds" {
                g.player.pos.y = WATER - 2.0;
                g.player.deep = true;
            }
            g.stream(usize::MAX);
            look(g, 0.6, if name == "weeds" { 0.05 } else { 0.35 });
        }
        "tread" | "crawl" | "breast" | "frog" | "dolphin" | "shoal" => {
            let t = g.world.places().tower;
            let q = t.place(0.0, 9.0);
            g.player.pos = vec3(q.x, crate::world::WATER - 1.15, q.y);
            g.player.enter(crate::player::State::Swim);
            g.player.face = t.dir;
            if matches!(name, "frog" | "dolphin" | "shoal") {
                g.player.pos.y = crate::world::WATER - 2.6;
                g.player.deep = true;
            }
            g.stream(usize::MAX);
            look(g, if name == "shoal" { 0.4 } else { 1.4 }, 0.0);
        }
        "golf0" | "golf1" | "golf2" | "golf3" | "golf4" => {
            let s = *g.world.golf().find(|s| name.ends_with(&s.course.to_string())).unwrap();
            before(g, vec3(s.spot().x, s.h, s.spot().y), -s.dir, vec2(0.0, 0.7));
            look(g, 0.5, 0.42);
        }
        "slalom" => {
            look(g, 0.0, 0.55);
            g.cam.dist = 9.0;
        }
        "icecream" => {
            let q = g.things.gelato.as_ref().unwrap();
            let (at, d) = (q.pos, vec2(q.yaw.sin(), q.yaw.cos()));
            g.sports.coins = 1;
            before(g, at, d, vec2(0.3, 1.3));
            look(g, -2.3, 0.05);
        }
        "beans" | "vinetop" | "carpet" => {
            let q = crate::world::JUKEBOX;
            let at = g.world.free_spot(21, 9.0, 1.4, &[vec3(q.x, 0.0, q.y)]).unwrap();
            let mut v = crate::vine::Vine::new(at, Vec2::X);
            g.sports.pot = true;
            if name != "beans" {
                v.wet = Some(6.99);
            }
            g.things.vine = Some(v);
            before(g, at, -Vec2::X, vec2(0.0, 1.2));
            look(g, if name == "beans" { 2.2 } else { 0.6 }, 0.0);
            if name != "beans" {
                g.step(&Pad::default());
                g.step(&Pad::default());
                let home = g.things.vine.as_ref().unwrap().home();
                g.player.pos = home - vec3(1.3, 0.05, 0.0);
                look(g, 0.5, 0.35);
            }
        }
        "tarn" | "tarnside" => {
            let s = g.world.places().falls;
            let q = if name == "tarn" { s.place(1.5, 24.5) } else { s.place(8.5, 12.0) };
            (g.player.pos, g.player.face) = (vec3(q.x, g.world.height(q.x, q.y), q.y), if name == "tarn" { -s.dir } else { vec2(s.dir.y, -s.dir.x) * -1.0 });
            g.stream(usize::MAX);
            g.things.cows.clear();
            look(g, 0.0, 0.42);
        }
        "falls" | "minegate" | "behind" => {
            let q = *g.world.places();
            let s = if name == "minegate" { q.mine } else { q.falls };
            before(g, s.pos, -s.dir, vec2(if name == "falls" { 2.5 } else { 0.0 }, 8.0));
            if name == "behind" {
                let p = s.place(0.0, 2.6);
                g.player.pos = vec3(p.x, s.pos.y, p.y);
                look(g, 0.0, 0.2);
            }
        }
        "maze" | "shaft" | "mazepond" | "mazecart" | "mazedwarf" | "mazechest" => {
            g.enter_mine(name == "shaft");
            g.fade = 0.0;
            let q = g.mine.take().unwrap();
            q.visit(name, &mut g.player, &mut g.cam);
            g.mine = Some(q);
        }
        "berth" | "raft" => {
            let q = crate::river::berth(&g.world).expect("Fluss");
            let (_, d) = g.world.river.as_ref().unwrap().at(6.0);
            before(g, q, d, vec2(0.0, 5.4));
            g.stream(usize::MAX);
            look(g, 0.0, 0.30);
        }
        "spire" => {
            let s = g.things.spire.as_ref().expect("Turm");
            let at = s.pos;
            before(g, at, Vec2::from_angle(s.start), vec2(1.5, 14.0));
            look(g, 0.0, -0.10);
        }
        "bird" => {
            let s = g.things.spire.as_ref().expect("Turm");
            let at = s.pos + Vec3::Y * crate::bird::HIGH;
            let d = s.hoops[0].pos - at;
            before(g, at, Vec2::Y, Vec2::ZERO);
            g.player.pos = at;
            g.player.face = vec2(d.x, d.z).normalize();
            look(g, 0.5, 0.20);
        }
        "wings" => {
            g.player.flight = 45.0;
            g.player.pos.y += 9.0;
            g.player.take_off();
            look(g, 0.9, 0.15);
        }
        "skate" => {
            let q = *g.world.places();
            let d = q.tower.dir;
            let at = vec2(q.tower.pos.x, q.tower.pos.z) + vec2(d.y, -d.x) * 3.2 + d;
            before(g, vec3(at.x, 0.0, at.y), -d, Vec2::ZERO);
            g.player.face = d;
            g.sports.icicles = 1;
            g.sports.tool = Tool::Icicle;
            look(g, 0.3, 0.35);
        }
        "tramp" | "stunt" | "split" => {
            let q = g.things.park.tramp.expect("Trampolin");
            before(g, q, Vec2::Y, vec2(0.0, 0.1));
            g.player.pos.y = q.y + 0.9;
            look(g, if name == "tramp" { 0.6 } else { 2.4 }, 0.15);
        }
        "board" => {
            let (at, d) = g.things.park.board.as_ref().map(|b| (b.spot, b.dir)).expect("Torwand");
            before(g, at, -d, vec2(0.3, 0.9));
            look(g, -0.35, 0.12);
        }
        "flume" => {
            let q = g.things.park.slide[0];
            before(g, q, Vec2::Y, vec2(0.0, 0.0));
            g.player.pos.y = q.y;
            g.player.face = g.world.places().tower.dir;
            look(g, 2.6, 0.35);
        }
        "bungee" => {
            g.sports.cord = true;
            let mut mid = Vec3::ZERO;
            for k in 0..16 {
                let c = Vec2::from_angle(k as f32 * 0.8) * (50.0 + 10.0 * k as f32);
                before(g, vec3(c.x, 0.0, c.y), Vec2::Y, Vec2::ZERO);
                let all: Vec<(Vec3, Vec3)> = g.things.bridges.iter().map(|b| (b.a, b.b)).collect();
                let fit = all.into_iter().any(|(a, b)| {
                    mid = a.lerp(b, 0.5);
                    let d = vec2(b.x - a.x, b.z - a.z).normalize();
                    g.player.enter(crate::player::State::Ground);
                    g.player.pos = mid + Vec3::Y * 0.02;
                    g.player.face = vec2(-d.y, d.x);
                    matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(crate::sports::Offer::Fun(crate::fun::Fun::Leap(_))))
                });
                if fit {
                    break;
                }
            }
            g.stream(usize::MAX);
            g.player.pos.y = mid.y + 0.1;
            look(g, 0.9, 0.35);
        }
        "nuts" => {
            g.sports.nuts = 1;
            g.sports.tool = Tool::Nuts;
            let mut trees: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Tree).map(|p| p.pos).collect();
            trees.sort_by(|a, b| a.length().total_cmp(&b.length()));
            before(g, trees[2], Vec2::Y, vec2(0.0, 1.2));
            look(g, 0.4, 0.30);
        }
        "sculpt" => {
            g.sports.chisel = true;
            let mut rocks: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Rock).map(|p| p.pos).collect();
            rocks.sort_by(|a, b| a.length().total_cmp(&b.length()));
            before(g, rocks[1], Vec2::Y, vec2(0.0, 1.5));
            look(g, 1.0, 0.25);
        }
        "smash" => {
            let c = g.things.crates[0].pos;
            before(g, c, Vec2::Y, vec2(0.0, 1.35));
            look(g, 0.8, 0.30);
        }
        "statues" => {
            for k in 0..4 {
                let (x, z) = (-2.4 + 1.6 * k as f32, -2.6);
                g.things.statues.push(crate::fun::Statue { pos: vec3(x, g.world.height(x, z), z), yaw: 0.0, motif: k, blows: 99 });
            }
        }
        "pickboy" | "pickgirl" => {
            g.player.girl = name == "pickgirl";
            g.open_title();
            g.choose();
        }
        "title" => g.open_title(),
        "girl" | "boy" => g.player.girl = name == "girl",
        "dena" | "denb" | "denc" | "dend" | "dene" | "denf" | "denn" => {
            g.enter_den(true);
            let o = crate::den::FLOOR;
            let mut at = |x: f32, z: f32, turn: f32, pitch: f32| {
                g.player.pos = o + vec3(x, 0.0, z);
                g.player.face = vec2(turn.sin(), -turn.cos());
                g.cam.yaw = turn;
                g.cam.pitch = pitch;
                g.cam.focus = g.player.pos + Vec3::Y * 1.12;
            };
            match name {
                "dena" => {}
                "denb" => at(0.35, 0.9, 0.0, 0.25),
                "denc" => {
                    at(0.45, -1.4, 0.25, 0.45);
                    g.den.lamp = true;
                }
                "dend" => {
                    at(-1.7, -0.45, -1.57, 0.2);
                    g.den.unlock(&mut g.sports);
                }
                "denn" => {
                    at(0.35, -1.45, 0.0, 0.3);
                    g.den.reading = true;
                    g.sports.message = None;
                    g.den.spell.text = "SESAM ÖFF".into();
                }
                "dene" => {
                    at(0.7, 1.0, 1.9, 0.35);
                    g.den.light = true;
                    g.player.girl = true;
                }
                _ => {
                    at(0.2, 0.6, 3.0, 0.25);
                    g.den.light = true;
                }
            }
        }
        "tunnel" => {
            // Welt 4 hat vielleicht keinen; dann eine suchen, die einen hat
            let c = g.world.canal.clone().unwrap_or_else(|| {
                *g = (5..30).map(Game::new).find(|g| g.world.canal.is_some()).expect("Flusstunnel");
                g.world.canal.clone().unwrap()
            });
            let (q, d) = c.at(c.tunnel.0 - 14.0);
            g.things.board(&mut g.player, 1);
            let v = &mut g.things.vehicles[1];
            (v.pos, v.yaw) = (vec3(q.x, crate::world::WATER, q.y), crate::drive::yaw_of(d));
            (g.player.pos, g.player.face) = (v.pos, d);
            g.stream(usize::MAX);
            look(g, 0.0, 0.2);
        }
        "hilltop" => {
            stage("tunnel", g);
            let c = g.world.canal.clone().unwrap();
            g.things.leave(&g.world, &mut g.player);
            let q = c.spot(c.tunnel.0 + 5.0, 1.0);
            g.player.enter(crate::player::State::Ground);
            g.player.pos = vec3(q.x, c.cover(q).unwrap().0, q.y);
            g.player.face = c.at(c.tunnel.0).1;
            g.stream(usize::MAX);
            look(g, 2.2, 0.5);
        }
        "surf" | "bull" => {
            let s = if name == "surf" { g.world.surf } else { g.world.rodeo }.expect("Platz");
            let q = if name == "surf" { s.place(-8.3, -4.0) } else { s.place(1.4, -1.0) };
            g.player.pos = vec3(q.x, s.pos.y + 0.3, q.y);
            g.player.face = s.dir;
            g.stream(usize::MAX);
            g.things.cows.clear();
            look(g, 0.5, 0.45);
        }
        "plug" => {
            let at = g.world.plugs.first().expect("Stöpsel").pos;
            g.player.pos = at + vec3(0.0, 0.8, 1.2);
            g.stream(usize::MAX);
            g.player.enter(crate::player::State::Swim);
            g.player.deep = true;
            g.player.face = vec2(0.0, -1.0);
            look(g, 0.5, 0.5);
        }
        "abseil" => {
            let l = g.things.ledges[0];
            let d = l.dir;
            let q = vec2(l.stump.x, l.stump.z) - d * 1.1;
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.stream(usize::MAX);
            g.player.pos.y = g.world.height(q.x, q.y);
            g.player.face = d;
            g.sports.rope = true;
            look(g, 0.6, 0.45);
        }
        "clay" | "tins" => {
            let b = g.things.range.as_ref().expect("Schießbude").spot;
            let q = b.place(if name == "tins" { -1.0 } else { 1.0 }, -3.1);
            (g.player.pos, g.player.face, g.sports.shells) = (vec3(q.x, b.pos.y, q.y), b.dir, 30);
            g.stream(usize::MAX);
            g.things.cows.clear();
            look(g, 0.35, 0.28);
        }
        "chest" => {
            g.enter_geode(0);
            (g.fade, g.sports.message) = (0.0, None);
            let c = &g.geode.as_ref().unwrap().chest;
            let q = c.at + c.dir * 1.25;
            (g.player.pos, g.player.face) = (crate::mine::PIT + vec3(q.x, 0.0, q.y), -c.dir);
            look(g, 0.5, 0.3);
        }
        "booth" | "musk" | "zuck" | "bezos" => {
            let b = g.things.booth.as_ref().expect("Wurfbude").spot;
            let q = b.place(0.3, -2.5);
            if let Some(k) = ["musk", "zuck", "bezos"].iter().position(|n| *n == name) {
                g.things.booth.as_mut().expect("Wurfbude").who = k;
            }
            (g.player.pos, g.player.face) = (vec3(q.x, b.pos.y, q.y), b.dir);
            g.stream(usize::MAX);
            g.things.cows.clear();
            look(g, 0.35, 0.28);
        }
        "dock" | "dive" => {
            let (at, sw, d) = g.things.dock.as_ref().map(|d| (d.hatch, d.switch, d.dir)).expect("Luke");
            g.player.enter(crate::player::State::Swim);
            let out = vec2(sw.x - at.x, sw.z - at.z).normalize();
            g.player.pos = sw + vec3(out.x, 0.0, out.y) * 0.9 + Vec3::Y * 0.5;
            (g.player.deep, g.player.face) = (true, -out);
            g.stream(usize::MAX);
            look(g, 0.5, 0.3);
            if name == "dive" {
                crate::sub::launch(&mut g.player, at + Vec3::Y * 1.2, crate::drive::yaw_of(d));
                g.player.face = d;
                look(g, 0.5, 0.2);
            }
        }
        "moor" => {
            g.enter_garage(false);
            (g.fade, g.sports.message) = (0.0, None);
        }
        "bats" => {
            g.enter_geode(0);
            (g.fade, g.sports.message) = (0.0, None);
        }
        "geode" | "mummy" => {
            g.enter_geode(0);
            g.fade = 0.0;
            let mut q = g.geode.take().unwrap();
            if name == "mummy" {
                q.bury(false);
            }
            q.visit(name == "mummy", &mut g.player, &mut g.cam);
            g.geode = Some(q);
        }
        "cherry" => {
            let (at, q) = { let t = g.things.cherry.as_ref().expect("Kirschbaum"); (t.pos, t.pairs[0].0) };
            before(g, q, Vec2::Y, Vec2::ZERO);
            g.player.face = (vec2(q.x, q.z) - vec2(at.x, at.z)).normalize();
            look(g, 2.4, -0.05);
        }
        "hens" => {
            let (a, b) = (g.things.hens[0].nest, g.things.hens[1].nest);
            let d = (vec2(a.x, a.z) - vec2(b.x, b.z)).normalize();
            before(g, a, d, vec2(0.0, 0.9));
            look(g, 0.9, 0.42);
        }
        "castle0" | "castle1" | "castle2" => {
            let (q, at) = crate::castle::beach(g).expect("Strand");
            g.sports.castles = name.as_bytes()[6] as u32 - 48;
            let n = q - vec2(at.x, at.z);
            before(g, at, n.normalize(), vec2(0.0, n.length()));
            look(g, 0.9, 0.5);
        }
        "rabbits" | "deer" => {
            let at = g.world.free_spot(40, 10.0, 2.0, &[]).expect("Platz");
            before(g, at, Vec2::Y, vec2(0.0, 4.6));
            look(g, 0.5, 0.25);
            crate::wild::show(g, at, name == "deer");
        }
        "croc" | "shark" => {
            use crate::wild::{Beast, Jaws};
            let kind = if name == "croc" { Jaws::Croc } else { Jaws::Shark };
            let q = crate::wild::haunt(&g.world, kind).expect("See");
            g.things.wild.beast = Some(Beast::new(kind, q, Vec2::X));
            g.player.pos = vec3(q.x, crate::world::WATER - 1.15, q.y + 4.5);
            g.player.enter(crate::player::State::Swim);
            g.player.face = -Vec2::Y;
            g.stream(usize::MAX);
            look(g, 0.8, 0.3);
        }
        "crocswim" | "sharkswim" => {
            // Von oben, in Ruhe
            use crate::wild::{Beast, Jaws};
            let kind = if name == "crocswim" { Jaws::Croc } else { Jaws::Shark };
            let q = crate::wild::haunt(&g.world, kind).expect("See");
            g.things.wild.beast = Some(Beast::new(kind, q, Vec2::X));
            g.player.pos = vec3(q.x + 1.5, crate::world::WATER - 1.15, q.y + 3.0);
            g.player.enter(crate::player::State::Swim);
            g.player.face = -Vec2::Y;
            g.stream(usize::MAX);
            look(g, 0.0, 0.95);
        }
        "crabs" | "toad" | "dragonfly" => {
            let w = &g.world;
            let b = w.places().boat;
            let side = vec2(-b.dir.y, b.dir.x);
            // Flaches Wasser neben dem Boot
            let at = if name == "crabs" {
                (1..60).flat_map(|k| [1.0, -1.0].map(|s| flat(b.pos) + b.dir * 7.0 + side * s * k as f32 * 0.5)).find(|q| (-1.1..-0.5).contains(&w.height(q.x, q.y))).unwrap_or(flat(b.pos))
            } else if name == "toad" {
                flat(w.places().tower.pos)
            } else { flat(b.pos) };
            g.player.pos = vec3(at.x, w.height(at.x, at.y), at.y);
            g.stream(usize::MAX);
            if name == "crabs" {
                let d = Vec2::from_angle(1.0);
                crate::tiny::show(g, vec3(at.x + d.x * 1.6, 0.0, at.y + d.y * 1.6), false);
            }
            look(g, if name == "toad" { 2.4 } else { 0.6 }, if name == "crabs" { 0.9 } else { 0.25 });
            if name == "toad" {
                (0..90).for_each(|_| g.step_world(&Input::default()));
                let f = g.things.tiny.frogs.first().map_or(g.player.pos, |f| f.pos);
                g.player.enter(crate::player::State::Swim);
                g.player.pos = f + vec3(0.0, -1.25, 3.0);
                (g.cam.yaw, g.cam.pitch) = (0.0, 0.35);
            }
        }
        "woodrim" | "woodbrook" | "woodlog" | "woodhut" | "wooddoor" | "woodgloom" | "woodeyes" | "woodnight" | "woodfox" | "woodbadger" | "woodhog" | "woodowl" | "woodcrawl" => {
            let q = g.world.grove.as_ref().expect("Urwald");
            let hut = q.hut();
            let log = q.logs[0];
            let mid = q.line[q.line.len() / 2 + 10];
            let (at, to) = match name {
                "woodrim" => (q.at(vec2(6.0, -72.0)), q.at(Vec2::ZERO)),
                "woodbrook" => (q.at(mid + vec2(3.0, 9.0)), q.at(mid - vec2(0.0, 6.0))),
                "woodlog" => (flat(log.pos) + flat(log.dir).perp() * 6.5, flat(log.pos)),
                "woodhut" | "woodnight" => (q.at(vec2(11.5, 25.0)), flat(hut.pos)),
                "woodeyes" => {
                    // Vor einem Augenpaar, das gerade offen ist
                    let p = (0..400).map(|k| q.at(Vec2::from_angle(k as f32 * 2.4) * 2.0 * (k as f32).sqrt())).filter(|p| q.open(*p, 1.5));
                    p.flat_map(|p| q.eyes(&g.world, p, g.time + 0.5).into_iter().map(move |e| (p, flat(e.0)))).min_by(|a, b| (a.0.distance(a.1) - 9.0).abs().total_cmp(&(b.0.distance(b.1) - 9.0).abs())).expect("Augen")
                }
                "wooddoor" => (hut.place(3.0, 7.5), flat(hut.pos)),
                _ => {
                    let dark = (0..400).map(|k| q.at(Vec2::from_angle(k as f32 * 2.4) * 2.0 * (k as f32).sqrt())).filter(|p| q.open(*p, 2.5)).max_by(|a, b| q.gloom(*a).total_cmp(&q.gloom(*b))).expect("dunkle Stelle");
                    (dark, flat(q.spot.pos))
                }
            };
            g.player.enter(crate::player::State::Ground);
            (g.player.pos, g.player.face) = (vec3(at.x, g.world.height(at.x, at.y), at.y), (to - at).normalize());
            g.stream(usize::MAX);
            g.sports.wooded = true;
            look(g, if name == "woodrim" { 0.0 } else { 0.15 }, if name == "woodrim" { 0.05 } else { 0.12 });
            if name == "woodcrawl" {
                let p = g.player.pos + vec3(0.0, 0.0, -1.7);
                crate::tiny::show(g, p, true);
            }
        }
        "snails" => {
            crate::tiny::show(g, g.player.pos + vec3(0.0, 0.0, -1.7), true);
            look(g, 0.0, 0.7);
        }
        "anthill" | "trail" | "tinyhill" => {
            let h = g.things.hill.as_ref().expect("Ameisenhaufen");
            let (pos, hole, d, tree) = (h.pos, h.hole(), h.dir, h.tree);
            let q = match name { "anthill" => flat(pos) + Vec2::from_angle(0.9).rotate(d) * 2.6, "trail" => flat(pos.lerp(tree, 0.55)) + d.perp() * 1.5, _ => flat(hole) + d * 0.9 + d.perp() * 0.25 };
            if name == "tinyhill" {
                let kind = crate::fungus::Magic::Tiny;
                g.player.trip = Some(crate::fungus::Trip { kind, left: kind.time() - 5.0 });
            }
            let to = if name == "trail" { flat(tree) } else { flat(pos) };
            before(g, vec3(q.x, g.world.height(q.x, q.y), q.y), (q - to).normalize(), vec2(0.0, 0.0));
            let v = (to - q).normalize();
            (g.cam.yaw, g.cam.pitch) = (v.x.atan2(-v.y), if name == "tinyhill" { 0.12 } else { 0.45 });
        }
        "tinydig" | "tinygun" => {
            stage("tinyhill", g);
            g.sports.gun = true;
            look(g, 0.9, 0.25);
        }
        "nest" | "store" | "nursery" | "queen" => {
            g.enter_nest();
            (g.fade, g.sports.message) = (0.0, None);
            let k = match name { "nest" => 1, "store" => 2, "nursery" => 3, _ => 4 };
            let n = g.nest.take().unwrap();
            let d = (crate::ants::Nest::hall(k) - crate::ants::Nest::hall((k > 1) as usize)).normalize();
            n.put(&mut g.player, &mut g.cam, crate::ants::Nest::hall(k) - d * 1.8, d);
            g.nest = Some(n);
        }
        "bees" => {
            let at = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == PropKind::Flower).map(|p| p.pos).min_by(|a, b| a.length().total_cmp(&b.length())).expect("Blume");
            before(g, at, vec2(0.0, 1.0), vec2(0.0, 0.9));
            look(g, 0.3, 0.45);
        }
        "crabzoom" | "frogzoom" | "beezoom" | "dragonzoom" | "snailzoom" => {
            let base = match name { "crabzoom" => "crabs", "frogzoom" => "toad", "beezoom" => "bees", "dragonzoom" => "dragonfly", _ => "snails" };
            stage(base, g);
            (0..150).for_each(|_| g.step_world(&Input::default()));
        }
        "steeple" | "sunken" | "sunktop" | "sunkchurch" | "sunknave" | "sunkhouse" | "sunkroom" | "sunkbell" => {
            use crate::world::WATER;
            let v = g.world.village.clone().expect("Dorf");
            let (at, d) = crate::village::porch(g, if name == "sunkhouse" || name == "sunkroom" { 1 } else { 0 });
            let go = |l: f32, y: f32| vec3(at.x + d.x * l, y, at.z + d.y * l);
            let (pos, turn, pitch) = match name {
                "steeple" => (go(-v.r, WATER - 1.15), 0.0, 0.10),
                "sunken" => (go(-3.0, -3.6), 0.35, 0.25),
                "sunktop" => (go(-4.0, WATER - 1.15), 0.5, 0.7),
                "sunkchurch" => (go(-1.0, at.y), 0.1, 0.0),
                "sunknave" => (go(7.0, at.y + 0.3), 0.0, 0.12),
                "sunkhouse" => (at, 0.25, 0.1),
                "sunkroom" => (go(4.2, at.y), 0.5, 0.15),
                _ => (go(3.4, WATER - 1.15), 0.7, -0.45),
            };
            (g.player.pos, g.player.face) = (pos, d);
            g.player.enter(crate::player::State::Swim);
            g.player.deep = pos.y < WATER - 1.5;
            g.stream(usize::MAX);
            look(g, turn, pitch);
        }
        "fishes" => {
            // Die drei Süßwasserarten nebeneinander
            let q = g.world.places().tower.place(0.0, 9.0);
            g.player.pos = vec3(q.x, -2.4, q.y);
            g.player.enter(crate::player::State::Swim);
            (g.player.face, g.player.deep) = (-Vec2::Y, true);
            g.stream(usize::MAX);
            look(g, 0.0, 0.1);
            g.things.shoal.show(&g.world, g.player.pos + vec3(0.0, 1.95, 2.6));
        }
        "reef" | "seabed" => {
            use crate::world::WATER;
            let boat = g.world.places().boat.pos;
            g.player.pos = boat;
            g.stream(usize::MAX);
            let all: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| matches!(p.kind, PropKind::Coral | PropKind::Anemone) && p.pos.y < WATER - 2.6).map(|p| p.pos).collect();
            let crowd = |p: &Vec3| all.iter().filter(|q| q.distance(*p) < 5.0).count();
            let at = *all.iter().max_by_key(|p| crowd(p)).expect("Riff");
            let back = if name == "reef" { 2.6 } else { 5.0 };
            g.player.pos = vec3(at.x, WATER - 2.2, at.z + back);
            g.player.enter(crate::player::State::Swim);
            (g.player.face, g.player.deep) = (-Vec2::Y, true);
            g.stream(usize::MAX);
            look(g, 0.3, 0.25);
        }
        "beach" | "freshshore" => {
            let q = *g.world.places();
            let at = if name == "beach" { q.boat.pos } else { q.tower.pos };
            g.player.pos = at;
            g.stream(usize::MAX);
            let want = if name == "beach" { PropKind::Shells } else { PropKind::Reed };
            let all: Vec<Vec3> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| p.kind == want && p.pos.y > -0.1).map(|p| p.pos).collect();
            let crowd = |p: &Vec3| all.iter().filter(|q| q.distance(*p) < 5.0).count();
            let at = *all.iter().max_by_key(|p| crowd(p)).expect("Ufer");
            let d = (0..16).map(|k| Vec2::from_angle(k as f32 * 0.3927)).min_by(|a, b| { let h = |d: &Vec2| g.world.height(at.x + d.x * 7.0, at.z + d.y * 7.0); h(a).total_cmp(&h(b)) }).unwrap();
            let p = flat(at) - d * 2.0;
            (g.player.pos, g.player.face) = (vec3(p.x, g.world.height(p.x, p.y), p.y), d);
            g.stream(usize::MAX);
            look(g, 0.35, 0.35);
        }
        "crag" => {
            let c = g.things.crag.expect("Felsspalt");
            let q = flat(c.pos) + c.dir * 5.0;
            (g.player.pos, g.player.face) = (vec3(q.x, g.world.height(q.x, q.y), q.y), -c.dir);
            g.stream(usize::MAX);
            look(g, 0.25, 0.1);
        }
        "flagroll" => {
            let f = g.things.flag.expect("Flagge");
            (g.player.pos, g.player.face) = (vec3(f.x, g.world.height(f.x, f.z + 2.4), f.z + 2.4), vec2(0.0, -1.0));
            g.stream(usize::MAX);
            look(g, 0.5, 0.15);
        }
        n if n.starts_with("moon") => {
            g.enter_moon();
            g.fade = 0.0;
            g.sports.message = None;
            g.moon.as_mut().expect("Mond").pose(n, &mut g.player, &mut g.cam, &mut g.sports);
        }
        "glowlake" => {
            let m = g.things.glow.as_ref().expect("Leuchthöhle");
            let (at, d) = (m.out(), m.dir);
            g.player.enter(crate::player::State::Swim);
            (g.player.pos, g.player.deep, g.player.face) = (at, true, -d);
            g.stream(usize::MAX);
            look(g, 0.5, 0.15);
        }
        "glowin" | "glowa" | "glowb" | "glowc" => {
            g.enter_glow();
            (g.fade, g.sports.message) = (0.0, None);
            let s = match name { "glowin" => 8.0, "glowa" => 26.0, "glowb" => 66.0, _ => 108.0 };
            let mut q = g.glow.take().unwrap();
            q.put(&mut g.player, &mut g.cam, s);
            g.glow = Some(q);
        }
        "kraken" | "krakenzoom" | "deepdive" => {
            let at = crate::abyss::lair(g).expect("Becken");
            let b = g.world.deep.expect("Becken");
            g.player.enter(crate::player::State::Swim);
            g.player.deep = true;
            g.player.face = Vec2::X;
            if name == "kraken" {
                let d = (vec2(at.x, at.z) - b.mid).normalize();
                g.player.face = d;
                crate::sub::launch(&mut g.player, at - vec3(d.x, 0.0, d.y) * 3.6 + Vec3::Y * 2.2, crate::drive::yaw_of(d));
            } else {
                g.player.pos = vec3(b.mid.x - b.r * 0.45, b.bed * 0.62, b.mid.y);
            }
            g.stream(usize::MAX);
            look(g, 0.3, 0.15);
        }
        "abyss" => {
            let b = g.world.deep.expect("Becken");
            let d = vec2(0.6, 0.8);
            let q = b.mid - d * b.r * 0.3;
            crate::sub::launch(&mut g.player, vec3(q.x, crate::world::WATER - 1.5, q.y), crate::drive::yaw_of(d));
            g.player.face = d;
            g.stream(usize::MAX);
            look(g, 0.5, 0.25);
        }
        "stones" => {
            g.player.pos = g.world.places().tower.pos;
            (0..6).for_each(|_| g.stream(usize::MAX));
            let all: Vec<_> = g.world.chunks.values().flat_map(|c| &c.props).filter(|p| matches!(p.kind, PropKind::Boulder | PropKind::Pebbles)).map(|p| p.pos).collect();
            let at = *all.iter().filter(|p| p.y < -2.6).max_by_key(|p| all.iter().filter(|q| q.distance(**p) < 6.0).count()).expect("Steine");
            g.player.pos = vec3(at.x + 1.5, at.y + 1.0, at.z + 4.0);
            g.player.enter(crate::player::State::Swim);
            g.player.deep = true;
            g.player.face = vec2(-0.4, -1.0).normalize();
            g.stream(usize::MAX);
            look(g, 0.5, 0.25);
        }
        "net" => {
            let (q, d) = crate::bait::bank(g).expect("Ufer");
            g.player.pos = vec3(q.x, g.world.height(q.x, q.y), q.y);
            g.player.face = d;
            (0..4).for_each(|_| g.stream(usize::MAX));
            (g.sports.feed, g.sports.net, g.sports.tool) = (3, true, Tool::Feed);
            look(g, 0.9, 0.35);
        }
        "hatch" => {
            let at = g.things.hatch.expect("Gullydeckel");
            before(g, at, Vec2::Y, vec2(1.2, 2.6));
            look(g, 0.3, 0.5);
        }
        "office" | "prank" | "cubicle" => {
            g.sports.eggs = 3;
            g.enter_office();
            (g.fade, g.sports.message) = (0.0, None);
            if name != "office" {
                crate::office::Office::visit(&mut g.player, &mut g.cam, name == "cubicle");
            }
        }
        "boil" => {
            use crate::fishing::{Camp, Rack};
            let at = g.player.pos + vec3(0.0, 0.0, -1.3);
            let at = vec3(at.x, g.world.height(at.x, at.z), at.z);
            g.things.camps.push(Camp { pos: at, stones: 8, wood: true, burn: 100.0, fish: None, rack: Rack::Grate, pot: None });
            (g.sports.eggs, g.sports.salt, g.sports.tool) = (3, 1, crate::inventory::Tool::Egg);
            g.player.face = vec2(0.0, -1.0);
            look(g, 0.8, 0.35);
        }
        "spit" => {
            use crate::inventory::Tool;
            let c = g.world.places().tower.pos;
            let c = vec2(c.x, c.z);
            g.player.pos = vec3(c.x, 2.0, c.y);
            g.stream(usize::MAX);
            (g.sports.bowl, g.sports.pits, g.sports.tool) = (true, 9, Tool::Bowl);
            'find: for (a, l) in (0..48).flat_map(|a| (8..60).map(move |l| (a, l))) {
                let d = Vec2::from_angle(a as f32 * 0.131);
                let q = c + d * l as f32 * 0.5;
                let h = g.world.height(q.x, q.y);
                for f in [d, -d] {
                    (g.player.pos, g.player.face) = (vec3(q.x, h, q.y), f);
                    if h > 0.1 && h < 0.5 && g.sports.offer(&g.player, &g.things, &g.world) == Some(crate::sports::Offer::Fun(crate::fun::Fun::Dish)) {
                        break 'find;
                    }
                }
            }
            look(g, 0.5, 0.25);
        }
        "milk" => {
            g.things.cows.clear();
            g.things.crates.clear();
            let mut c = crate::cow::Cow::new(vec3(-0.5, g.world.height(-0.5, -3.0), -3.0));
            c.face = Vec2::X;
            g.things.cows.push(c);
            before(g, vec3(-0.9, 0.0, -3.0), Vec2::Y, vec2(0.0, 0.95));
            (g.sports.pail, g.sports.stool, g.sports.tool) = (true, true, crate::inventory::Tool::Pail);
            look(g, 1.75, 0.10);
            g.cam.dist = 2.6;
        }
        "cowedge" | "cowslope" => {
            // Drei Kühe an Kanten oder am Hang, die Kamera neben der ersten
            g.things.cows.clear();
            let spots = crate::cow::brinks(g, name == "cowedge", 3);
            for (k, at) in spots.iter().enumerate() {
                let mut c = crate::cow::Cow::new(*at);
                let s = g.world.slope(at.x, at.z, 0.7).normalize_or(Vec2::X);
                c.face = if k % 2 == 0 { -s } else { s.perp() };
                g.things.cows.push(c);
            }
        }
        "cowfront" | "cowside" | "cowgraze" | "cowwalk" | "cowtrot" => {
            g.things.cows.clear();
            g.things.crates.clear();
            for (x, z, turn) in [(-1.3, -3.6, 0.5), (1.9, -4.6, -1.2)] {
                let mut c = crate::cow::Cow::new(vec3(x, g.world.height(x, z), z));
                c.face = Vec2::from_angle(turn + if name == "cowfront" { 1.57 } else { 0.0 });
                g.things.cows.push(c);
            }
            look(g, 0.0, 0.12);
        }
        _ => {}
    }
}

/// Kamera dicht an eines der kleinen Tiere
fn close(name: &str, g: &mut Game) {
    let me = g.player.pos;
    let near = |a: &Vec3, b: &Vec3| a.distance(me).total_cmp(&b.distance(me));
    let t = &g.things;
    let (at, back) = match name {
        "krakenzoom" => (crate::abyss::lair(g), { let d = (g.world.deep.map_or(Vec2::Y, |b| b.mid) - crate::abyss::lair(g).map_or(Vec2::ZERO, flat)).normalize_or(Vec2::Y) * 4.5; vec3(d.x, 4.5, d.y) }),
        "split" if g.player.pos.y > g.world.height(me.x, me.z) + 2.0 => (Some(me + Vec3::Y * 0.75), vec3(g.player.face.x, 0.15, g.player.face.y) * 2.3),
        "crabzoom" => (t.tiny.crawlers.iter().map(|c| c.pos).min_by(near), vec3(0.5, 0.45, 1.0)),
        "snailzoom" => (t.tiny.crawlers.iter().filter(|c| c.kind == crate::tiny::Kind::Snail).map(|c| c.pos).min_by(near), vec3(0.3, 0.30, 0.6)),
        "woodcrawl" => (t.tiny.crawlers.iter().filter(|c| c.kind == crate::tiny::Kind::Millipede).map(|c| c.pos).min_by(near), vec3(0.4, 0.65, 0.8)),
        "woodfox" | "woodbadger" | "woodhog" => {
            let kind = match name { "woodfox" => crate::folk::Kind::Fox, "woodbadger" => crate::folk::Kind::Badger, _ => crate::folk::Kind::Hedgehog };
            (t.band.folk.iter().filter(|c| c.kind == kind).map(|c| c.pos() + Vec3::Y * 0.25).min_by(near), vec3(1.0, 0.5, 1.3))
        }
        "woodowl" => (g.world.grove.as_ref().and_then(|q| q.perches().into_iter().nth(1)).map(|q| q.0 + Vec3::Y * 0.25), vec3(0.9, 0.3, 1.1)),
        "frogzoom" => (t.tiny.frogs.iter().filter(|f| f.mood == crate::tiny::Mood::Sit).map(|c| c.pos).min_by(near), vec3(0.4, 0.35, 0.7)),
        "beezoom" => (t.buzz.bees.iter().filter(|b| b.fat).map(|c| c.pos).min_by(near), vec3(0.3, 0.25, 0.5)),
        "dragonzoom" => (t.buzz.dragons.iter().map(|c| c.pos).min_by(near), vec3(0.5, 0.35, 0.8)),
        _ => return,
    };
    if let Some(at) = at {
        let d = -back.normalize();
        (g.cam.eye, g.cam.focus, g.cam.fov) = (at + back, at, 0.9);
        (g.cam.yaw, g.cam.pitch) = (d.x.atan2(-d.z), -d.y.asin());
    }
}

/// Eingaben dieser Szenen Schritt für Schritt.
fn direct(name: &str, g: &mut Game, p: &mut Pad, i: i32) {
    match name {
        "zip" | "wallow" | "fruit" | "nuts" => p.act = i < 5,
        "pat" => {
            p.act = i < 5;
            p.mv = if i > 120 && i < 230 { vec2(0.0, 1.0) } else { Vec2::ZERO };
        }
        "denc" => {
            p.act = [20, 24, 28].contains(&i) || (i > 60 && i < 64);
            p.cycle = [15, 22, 26].contains(&i) as i32;
        }
        "dend" => {}
        "tinydig" => p.dig = i < 300,
        "tinygun" => p.shoot = i > 2,
        "bungee" | "flume" => p.act = (40..44).contains(&i),
        "tramp" => p.jump = i == 6,
        "flip" => p.jump |= i == 112,
        "backflip" => p.act = (112..116).contains(&i),
        "sideflip" => p.dig = (112..116).contains(&i),
        "straddle" => p.dive = (108..150).contains(&i),
        "vault" => {
            if i == 150 {
                // Eine Kiste genau dort, wo der Sprung wieder tief ist
                let q = g.player.pos + vec3(g.player.vel.x, 0.0, g.player.vel.z) * 0.30;
                let q = vec3(q.x, g.world.height(q.x, q.z), q.z);
                g.things.crates.push(crate::things::Crate { pos: q, vy: 0.0, up: Vec3::Y, phase: 0.0, paint: Vec::new(), hits: 0 });
            }
        }
        "rollout" => {
            if i == 95 {
                g.player.pos.y += 4.0;
            }
        }
        "stunt" | "split" => {
            if i == 6 {
                g.player.launch(13.0);
            }
            p.act = name == "stunt" && i == 25;
            p.dive = name == "split" && i > 25;
        }
        "grotto" => {
            if g.grotto.as_ref().is_some_and(|q| q.wet()) {
                p.mv = vec2(0.0, -1.0);
                if let Some(f) = g.grotto.as_ref().map(|q| q.ahead(g.player.pos)) {
                    g.cam.yaw = f.x.atan2(-f.y);
                }
            } else {
                p.mv = Vec2::ZERO;
            }
        }
        "beans" => p.act = i == 80,
        "milk" => p.act = i == 10,
        "plug" => p.act = i == 10,
        "tunnel" | "gates" => p.mv = vec2(0.0, if name == "tunnel" { -0.8 } else { 0.0 }),
        "surf" => {
            p.act = i == 40;
            (p.jump, p.jump_held) = (i == 235 || i == 540, (235..250).contains(&i) || (540..555).contains(&i));
            if let Some(crate::park::Tour::Surf(q)) = g.player.tour {
                // Welle halten, damit etwas zu sehen ist
                p.mv = vec2((i as f32 * 0.015).sin(), (q.at.y - 0.9) * 1.5);
            }
        }
        "bull" => {
            p.act = i == 10;
            if let Some(crate::park::Tour::Bull(q)) = g.player.tour {
                p.mv = -vec2(q.off.dot(g.cam.right()), -q.off.dot(g.cam.forward())) * 2.0;
            }
        }
        "clay" | "tins" => {
            p.act = i == 40;
            if let Some(crate::park::Tour::Range(_)) = g.player.tour && let Some((d, near)) = crate::range::lead(g) {
                p.mv = (vec2(d.x, -d.y) * 14.0).clamp_length_max(1.0);
                p.act = near && i % 2 == 0;
            }
        }
        "chest" => {
            p.act = i == 40;
            if i == 130 {
                let l = crate::lang::Lang::German;
                let spell = &mut g.geode.as_mut().unwrap().chest.spell;
                spell.text = crate::spell::answers(spell.quiz.unwrap(), l)[0].into();
                g.write(&crate::spell::Quill { enter: true, ..Default::default() }, l);
            }
        }
        "booth" | "musk" | "zuck" | "bezos" => {
            // Ausholen und im richtigen Augenblick loslassen
            let ready = crate::booth::ideal(&g.player, &g.things).zip(g.sports.charging()).is_some_and(|((a, _), k)| (a - k).abs() < 0.05);
            p.act = (i > 40 && (name == "booth" || g.sports.pied == 0) && g.sports.fling.is_none() && !ready) && g.things.booth.is_some();
            let d = g.things.booth.as_ref().map(|b| b.head() - g.player.pos).unwrap_or_default();
            let d = vec2(d.x, d.z).normalize_or_zero();
            p.mv = if g.sports.charging().is_some() { vec2(d.dot(g.cam.right()), -d.dot(g.cam.forward())) } else { Vec2::ZERO };
        }
        "dock" => p.act = i == 40,
        "moor" => p.mv = if i > 30 { vec2(0.0, -1.0) } else { Vec2::ZERO },
        "dive" => {
            (p.mv, p.jump_held) = (if i > 40 { vec2(0.15, -1.0) } else { Vec2::ZERO }, i > 430);
        }
        "abseil" => {
            p.act = i == 10;
            p.jump_held = (300..310).contains(&i);
            let mouth = g.player.pos.y <= g.things.ledges[0].mouth.y + 0.1;
            p.mv = if i > 14 && !mouth { vec2(0.0, 1.0) } else { Vec2::ZERO };
        }
        "mummy" => {
            // Öffnen, weglaufen, umdrehen, ziehen
            p.act = i == 10 || i == 540;
            p.mv = if (400..450).contains(&i) { vec2(0.0, 1.0) } else { Vec2::ZERO };
        }
        "cherry" => (p.jump, p.jump_held, p.act) = (i == 8, (8..40).contains(&i), (20..50).contains(&i)),
        "spit" => {
            let ready = g.sports.ideal(&g.world, &g.player, &g.things).zip(g.sports.charging()).is_some_and(|((i, _), k)| (i - k).abs() < 0.03);
            p.act = i == 10 || (i > 380 && !ready && g.things.pits.is_empty() && g.sports.spat == 0);
        }
        "castle0" | "castle1" | "castle2" => {
            p.act = (10..790).contains(&i);
            if i == 880 {
                let at = g.things.castles[0].pos;
                g.player.enter(crate::player::State::Air);
                g.player.pos = at + vec3(0.0, 1.2, 0.0);
            }
        }
        "net" => p.act = i == 5 || (i >= 570 && matches!(g.sports.offer(&g.player, &g.things, &g.world), Some(crate::sports::Offer::Fun(crate::fun::Fun::Scoop(_))))),
        "hens" => p.act = i == 10 || i == 185,
        "prank" => {
            p.act = i == 40 || i == 300;
            p.mv = if (112..150).contains(&i) { vec2(0.0, 1.0) } else { Vec2::ZERO };
        }
        "boil" => p.act = i == 10 || i == 1200,
        "carpet" => p.act = i == 2,
        "maze" => p.mv = vec2(0.0, -1.0),
        "coaster" if i == 1 => {
            g.grotto.as_mut().unwrap().sit(&mut g.player);
        }
        "raft" => {
            p.act = (20..23).contains(&i);
            if let Some(crate::park::Tour::Raft(run)) = g.player.tour {
                let to = g.things.raft.as_ref().unwrap().coins.iter().find(|c| c.0 > run.s - 0.3).map_or(0.0, |c| c.1);
                p.mv = vec2(((to - run.x) * 0.9).clamp(-1.0, 1.0), 0.0);
            }
        }
        "bird" if i > 110 => {
            p.jump_held = false;
            p.run = true;
            p.mv = vec2(0.5, -0.8);
        }
        "skate" => {
            p.act = (20..24).contains(&i);
            p.run = true;
            p.mv = if (480..620).contains(&i) { vec2(0.25, -1.0) } else { Vec2::ZERO };
            if i == 640 {
                g.player.vel = Vec3::ZERO;
                let f = g.player.face;
                let at = g.player.pos + vec3(f.x, 0.0, f.y) * 1.1;
                g.things.ice_holes.push(crate::ice::Hole { pos: vec3(at.x, crate::world::WATER + 0.03, at.z), blows: 3 });
                g.sports.tool = Tool::Rod;
                look(g, 1.2, 0.3);
            }
            p.act |= (650..653).contains(&i);
        }
        "cans" => p.act = i < 100,
        "bomb" => p.act = (15..110).contains(&i),
        "draw" => {
            // Wellenlinien in drei Farben
            p.act = i < 5 || (i > 20 && i % 120 > 8);
            p.cycle = (i > 20 && i % 120 == 2) as i32 * 2;
            let t = i as f32 * 0.10;
            p.mv = if i > 20 { vec2(t.cos() * 0.9 + 0.25, t.sin()) } else { Vec2::ZERO };
        }
        "cowwalk" | "cowtrot" => {
            // Auf der Stelle, damit die Kamera die Beine zeigt
            let v = if name == "cowwalk" { 0.7 } else { 4.2 };
            for c in &mut g.things.cows {
                (c.speed, c.walk, c.face) = (v, i as f32 * if v < 1.0 { 0.10 } else { 0.12 }, vec2(1.0, 0.0));
            }
            let c = g.things.cows[0].pos;
            g.player.pos = c + vec3(0.0, 0.0, 2.2);
            g.player.pos.y = g.world.height(g.player.pos.x, g.player.pos.z);
            look(g, 0.0, 0.05);
        }
        "cowedge" | "cowslope" => {
            let c = &g.things.cows[if i < 90 { 0 } else { 1 }];
            let (at, s) = (c.pos, c.side());
            g.player.pos = at + vec3(s.x, 0.0, s.y) * 2.2;
            g.player.pos.y = g.world.height(g.player.pos.x, g.player.pos.z).max(at.y - 0.3);
            g.player.face = -s;
            look(g, 0.6, 0.12);
        }
        "cowfront" | "cowside" | "cowgraze" => {
            // Nah heran, die Figur steht hinter der Kamera
            let c = g.things.cows[(name == "cowfront") as usize].pos;
            g.player.pos = c + vec3(1.7, 0.0, 1.9);
            g.player.pos.y = g.world.height(g.player.pos.x, g.player.pos.z);
            g.player.face = vec2(-1.0, -1.0).normalize();
            look(g, 0.75, 0.10);
        }
        _ => {}
    }
}
