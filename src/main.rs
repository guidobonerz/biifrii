#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arcade;
mod archery;
mod drive;
mod fireworks;
mod game;
mod cow;
mod goat;
mod help;
mod hero;
mod fishing;
mod input;
mod inventory;
mod models;
mod mountain;
mod music;
mod paint;
mod player;
mod relics;
mod render;
mod setup;
mod shots;
mod sports;
mod textures;
mod things;
mod world;

use drive::Ride;
use game::{DT, Game};
use macroquad::prelude::*;
use paint::On;
use sports::{Club, Offer};
use textures::Canvas;
use things::Kind;

/// Angestrebte Bildhöhe in groben Pixeln.
const LINES: f32 = 270.0;

fn window() -> Conf {
    Conf { window_title: "biifrii".into(), window_width: 1440, window_height: 810, ..Default::default() }
}

/// Wegweiser zum jeweils nächsten Tor, Loch und Korb, auch durch Bäume hindurch sichtbar.
fn guides(c: &mut Canvas, g: &Game) {
    let p = g.player.pos;
    let sites = g.world.sites_near(vec2(p.x, p.z), 150.0);
    for (i, kind) in [Kind::Soccer, Kind::Golf, Kind::Basket].into_iter().enumerate() {
        let far = |s: &world::Site| s.target().distance(vec2(p.x, p.z));
        let Some(s) = sites.iter().filter(|s| s.kind == kind).min_by(|a, b| far(a).total_cmp(&far(b))) else { continue };
        let d = far(s);
        if d < 7.0 {
            continue;
        }
        let top = match kind { Kind::Soccer => 3.0, Kind::Golf => 3.1, Kind::Basket => 4.6 };
        let (q, seen) = render::project(g, vec3(s.target().x, s.h + top, s.target().y), c.w as f32, c.h as f32);
        let (x, y) = (q.x as i32, q.y as i32 + if seen { 0 } else { (i as i32 - 1) * 26 });
        c.ball_icon(x, y, kind);
        let t = format!("{}M", d as i32);
        let wide = t.len() as i32 * 4 + 3;
        c.rect(x - wide / 2 - 1, y - 16, wide, 9, [24, 26, 44]);
        c.text(x - t.len() as i32 * 2, y - 14, 1, &t, [255, 252, 240]);
        if !seen {
            // Pfeil zum Bildrand
            let side = if x < c.w / 2 { -1 } else { 1 };
            for k in 0..4 {
                c.rect(x + side * (8 + k), y - 3 + k, 1, 7 - 2 * k, [255, 226, 96]);
            }
        }
    }
}

/// Schilder zu Garage, Buggy, Boot und Sprungturm, zur Höhle erst mit einem Spielmodul. Bekannte Orte nur noch in der Nähe.
fn signs(c: &mut Canvas, g: &Game) {
    let p = g.player.pos;
    let q = g.world.places();
    let s = &g.sports;
    let mut list = vec![("SPRUNGTURM", q.tower.pos + Vec3::Y * 8.5, s.dives > 0)];
    if s.cave || s.games.contains(&true) {
        list.push((if s.cave { "HÖHLE" } else { "???" }, q.cave.pos + Vec3::Y * 4.0, s.cave));
    }
    if let Some(l) = &g.things.lift {
        list.push(("SESSELLIFT", l.spot.pos + Vec3::Y * 6.0, s.lifted));
    }
    // Die Wiese verrät sich erst in der Nähe
    if s.angels == 0 && q.meadow.pos.distance(p) < 55.0 {
        list.push(("BLUMENWIESE", q.meadow.pos + Vec3::Y * 2.5, false));
    }
    if !s.drove_car {
        list.push(("GARAGE", q.garage.pos + Vec3::Y * 4.0, false));
    }
    for (_, v) in g.things.vehicles.iter().enumerate().filter(|(i, _)| g.player.ride != Some(*i)) {
        match v.kind {
            Ride::Buggy if s.drove_car => list.push(("BUGGY", v.pos + Vec3::Y * 2.9, false)),
            Ride::Buggy => {}
            Ride::Boat => list.push(("BOOT", v.pos + Vec3::Y * 1.8, s.drove_boat)),
        }
    }
    for (k, (name, at, known)) in list.into_iter().enumerate() {
        let d = vec2(at.x - p.x, at.z - p.z).length();
        if d < 9.0 || (known && d > 90.0) {
            continue;
        }
        let (q, seen) = render::project(g, at, c.w as f32, c.h as f32);
        let t = format!("{name} {}M", d as i32);
        let wide = t.chars().count() as i32 * 4 + 3;
        let x = (q.x as i32).clamp(wide / 2 + 4, c.w - wide / 2 - 4);
        let y = q.y as i32 + if seen { 0 } else { 48 + k as i32 * 12 };
        c.rect(x - wide / 2 - 1, y - 2, wide, 9, [24, 26, 44]);
        c.text(x - wide / 2 + 1, y, 1, &t, [134, 214, 236]);
    }
}

fn hud(c: &mut Canvas, g: &Game, show_signs: bool, paused: bool, title: bool, pad: bool) {
    const WHITE: [u8; 3] = [255, 252, 240];
    c.clear();
    if paused {
        c.shade(130);
    }
    c.text(8, 8, 2, &format!("{} M", g.distance() as i32), WHITE);
    let t = format!("PUNKTE {}", g.sports.points);
    c.text(c.w - 8 - t.chars().count() as i32 * 8, 8, 2, &t, WHITE);
    let [goals, putts, baskets] = g.sports.hits;
    let rows = [
        format!("TORE {goals}  PUTTS {putts}  KÖRBE {baskets}"),
        format!("HOLZ {}  BLUMEN {}  MÜNZEN {}  ENTEN {}  FISCHE {}", g.sports.wood, g.sports.flowers, g.sports.coins, g.sports.ducks, g.sports.fish),
    ];
    for (k, t) in rows.iter().enumerate() {
        c.text(c.w - 8 - t.chars().count() as i32 * 4, 23 + k as i32 * 8, 1, t, WHITE);
    }
    if !paused {
        guides(c, g);
        if show_signs {
            signs(c, g);
        }
        if !g.sports.remote && g.world.places().garage.pos.distance(g.player.pos) < 9.0 {
            c.text_center(c.h - 90, 1, "VERSCHLOSSEN. WIRF EINE QUIETSCHEENTE GEGEN EINE MAUER!", WHITE);
        }
        if g.sports.coins == 0 && g.things.jukes.iter().any(|(p, _)| p.distance(g.player.pos) < 1.9) {
            c.text_center(c.h - 90, 1, "DIE JUKEBOX NIMMT GOLDMÜNZEN. GRABE NACH EINER!", WHITE);
        }
        if g.sports.games == [false; 2] && sports::Sports::at_console(&g.player, &g.things) {
            c.text_center(c.h - 90, 1, "DER KONSOLE FEHLT EIN SPIELMODUL. SUCH IM BODEN UND IM GEBÜSCH!", WHITE);
        }
        if !g.sports.machete && g.things.thicket.as_ref().is_some_and(|q| q.reach(g.player.pos, g.player.face)) {
            c.text_center(c.h - 90, 1, "ZU DICHT! HIER BRAUCHST DU EINE MACHETE.", WHITE);
        }
        inventory::badge(c, &g.sports);
        let camp = sports::Sports::camp_near(&g.player, &g.things).map(|i| &g.things.camps[i]).filter(|q| q.stones == fishing::RING && !matches!(g.sports.act, sports::Act::Camp { .. }));
        if let Some(Err(t)) = camp.map(|q| q.next(g.sports.wood, g.sports.fish, g.sports.grate || g.sports.sticks > 0)) {
            c.text_center(c.h - 42, 1, t, WHITE);
        }
        match g.sports.angling() {
            Some(true) => c.text_center(c.h - 34, 3, "JETZT!", [255, 226, 96]),
            Some(false) => c.text_center(c.h - 30, 1, "WARTE, BIS EINER ANBEISST", WHITE),
            None => {}
        }
        if g.player.flight > 0.0 {
            // Restliche Flugzeit
            let (x, k) = (c.w / 2 - 50, g.player.flight / sports::FLIGHT);
            c.text_center(8, 1, "FLUGZEIT", WHITE);
            c.rect(x - 1, 16, 102, 6, [24, 26, 44]);
            c.rect(x, 17, (100.0 * k).ceil() as i32, 4, if g.player.flight < 8.0 { [230, 84, 64] } else { [110, 190, 250] });
        }
        let offer = match g.sports.offer(&g.player, &g.things, &g.world) {
            Some(Offer::Putt(id)) => {
                let near = g.things.ball(id).is_some_and(|b| g.sports.on_green(&g.world, vec2(b.pos.x, b.pos.z)));
                if near { "PUTTEN" } else { "ABSCHLAG" }
            }
            Some(Offer::Grab(_)) => "BALL AUFNEHMEN",
            Some(Offer::Throw) => "WERFEN",
            Some(Offer::Pick(..)) => "BLUME PFLÜCKEN",
            Some(Offer::Chop(_)) => "BAUM FÄLLEN",
            Some(Offer::Float(_)) => "ENTE SCHWIMMEN LASSEN",
            Some(Offer::Fetch(_)) => "ENTE MITNEHMEN",
            Some(Offer::Smash(On::Wreck(_), Club::Hammer)) => "MIT DEM HAMMER",
            Some(Offer::Smash(On::Wreck(_), Club::Bat)) => "MIT DEM SCHLÄGER",
            Some(Offer::Smash(..)) => "MAUER EINSCHLAGEN",
            Some(Offer::Saw(_)) => "BRÜCKE ZERSÄGEN",
            Some(Offer::Spray(..)) => "BESPRÜHEN",
            Some(Offer::Fling(_)) => "ENTE GEGEN DIE WAND WERFEN",
            Some(Offer::Door(true)) => "GARAGE ÖFFNEN",
            Some(Offer::Door(false)) => "GARAGE SCHLIESSEN",
            Some(Offer::Board(i)) if g.things.vehicles[i].kind == Ride::Buggy => "BUGGY FAHREN",
            Some(Offer::Board(_)) => "BOOT FAHREN",
            Some(Offer::Light(_)) => "FEUERWERK ANZÜNDEN",
            Some(Offer::Play) => "SPIELEN",
            Some(Offer::Hack) => "GESTRÜPP WEGHACKEN",
            Some(Offer::Cache(_)) => "INS LOCH GREIFEN",
            Some(Offer::Carve(..)) => "FLÖTE SCHNITZEN",
            Some(Offer::Tip(_)) => "KUH SCHUBSEN",
            Some(Offer::Mount(_)) => "AUF DIE KUH STEIGEN",
            Some(Offer::Dismount) => "ABSTEIGEN",
            Some(Offer::Feed) => "DER ZIEGE SALZ GEBEN",
            Some(Offer::Use(inventory::Tool::Bow)) => "BOGEN SPANNEN",
            Some(Offer::Use(inventory::Tool::Flute)) => "FLÖTE SPIELEN",
            Some(Offer::Flop) => "IN DIE BLUMEN WERFEN",
            Some(Offer::Lift) if g.sports.queue => "GLEICH KOMMT EIN SESSEL",
            Some(Offer::Lift) => "SESSELLIFT FAHREN",
            Some(Offer::Unstrap) if g.player.board == Some(player::Board::Ski) => "ABSCHNALLEN",
            Some(Offer::Unstrap) => "ABSTEIGEN",
            Some(Offer::Use(inventory::Tool::Ski)) => "SKI ANSCHNALLEN",
            Some(Offer::Use(inventory::Tool::Sled)) => "SCHLITTEN FAHREN",
            Some(Offer::Juke(_)) => "MÜNZE EINWERFEN",
            Some(Offer::Spear(_)) => "FISCH HARPUNIEREN",
            Some(Offer::Cast(_)) => "ANGEL AUSWERFEN",
            Some(Offer::Use(inventory::Tool::Camp)) => "STEINKREIS LEGEN",
            Some(Offer::Camp(job, _)) => match job {
                fishing::Job::Ring => "",
                fishing::Job::Stack => "HOLZ AUFLEGEN",
                fishing::Job::Kindle => "FEUER MACHEN",
                fishing::Job::Grill => "FISCH GRILLEN",
                fishing::Job::Eat => "FISCH ESSEN",
            },
            Some(Offer::Bail) => "ABSPRINGEN",
            Some(Offer::Use(inventory::Tool::Drink)) => "ENERGYDRINK TRINKEN",
            // Steht schon im Feld mit dem Gegenstand
            Some(Offer::Use(_)) => "",
            Some(Offer::Leave) => "AUSSTEIGEN",
            Some(Offer::Search(..)) => "BUSCH DURCHSUCHEN",
            None => "",
        };
        if g.sports.putting() {
            let club = if g.sports.driving() { "LANGER SCHLÄGER" } else { "PUTTER" };
            c.text_center(c.h - 80, 1, club, [255, 226, 96]);
        }
        // Wo ist der geschlagene Golfball?
        if let Some(b) = g.sports.shot.and_then(|(id, _)| g.things.ball(id)) {
            let (q, _) = render::project(g, b.pos + vec3(0.0, 0.8, 0.0), c.w as f32, c.h as f32);
            let t = format!("BALL {}M", b.pos.distance(g.player.pos) as i32);
            c.text(q.x as i32 - t.len() as i32 * 2, q.y as i32 - 8, 1, &t, [255, 226, 96]);
        }
        if !offer.is_empty() {
            c.text_center(c.h - 30, 2, offer, [255, 226, 96]);
        }
    }
    if let Some((m, t)) = &g.sports.message {
        let up = ((2.2 - t) * 60.0).min(14.0) as i32;
        c.text_center(c.h / 3 - up, 4, m, [255, 226, 96]);
    }
    if let Some(at) = g.sports.sight {
        // Fadenkreuz des Bogens
        let (q, seen) = render::project(g, at, c.w as f32, c.h as f32);
        if seen {
            let (x, y) = (q.x as i32, q.y as i32);
            for (dx, dy, w, h) in [(-7, 0, 4, 1), (4, 0, 4, 1), (0, -7, 1, 4), (0, 4, 1, 4), (0, 0, 1, 1)] {
                c.rect(x + dx - 1, y + dy - 1, w + 2, h + 2, [24, 26, 44]);
                c.rect(x + dx, y + dy, w, h, [255, 226, 96]);
            }
        }
        c.text_center(c.h - 30, 1, "LOSLASSEN, WENN DAS KREUZ AUF DER MITTE STEHT", WHITE);
    }
    if let Some(k) = g.sports.charging() {
        // Druckanzeige; die gelbe Marke zeigt den idealen Druck
        let (x, y, w) = (c.w / 2 - 60, c.h - 66, 120);
        c.rect(x - 2, y - 2, w + 4, 11, [24, 26, 44]);
        c.rect(x, y, w, 7, [70, 78, 104]);
        c.rect(x, y, (w as f32 * k) as i32, 7, if k < 0.5 { [110, 200, 90] } else if k < 0.8 { [240, 190, 70] } else { [230, 84, 64] });
        if let Some((i, _)) = g.sports.ideal(&g.world, &g.player, &g.things) {
            let m = x + (w as f32 * i) as i32;
            c.rect(m - 4, y - 3, 1, 13, [255, 240, 150]);
            c.rect(m + 4, y - 3, 1, 13, [255, 240, 150]);
            c.rect(m, y - 5, 1, 17, [255, 252, 240]);
        }
    }
    if paused {
        c.logo(c.h / 2 - 62, 5);
        c.text_center(c.h / 2 - 8, 3, "PAUSE", [255, 240, 186]);
        c.text_center(c.h / 2 + 18, 2, if pad { "X: SETUP   R3: HILFE" } else { "O: SETUP   H: HILFE" }, [255, 226, 96]);
    }
    if title && !paused {
        c.logo(c.h / 4, 6);
    }
    if paused {
        let lines = if g.player.state == player::State::Fly && pad {
            ["L-STICK: FLIEGEN   R-STICK: KAMERA", "A HALTEN: STEIGEN   B HALTEN: SINKEN UND LANDEN", "X: ABSPRINGEN"]
        } else if g.player.state == player::State::Fly {
            ["WASD: FLIEGEN   MAUS: KAMERA", "LEERTASTE HALTEN: STEIGEN   C HALTEN: LANDEN", "F: ABSPRINGEN"]
        } else if g.player.ride.is_some() && pad {
            ["L-STICK: LENKEN, GAS, BREMSE", "RT: GAS   LT: BREMSE, RÜCKWÄRTS", "X: AUSSTEIGEN   R-STICK: KAMERA   R3: HILFE"]
        } else if g.player.ride.is_some() {
            ["W: GAS   S: BREMSE, RÜCKWÄRTS", "A, D: LENKEN   MAUS: KAMERA", "F: AUSSTEIGEN   H: HILFE"]
        } else if pad {
            ["L-STICK: RENNEN   R-STICK: KAMERA   A: SPRINGEN", "X: AKTION   Y: GRABEN   RT: STEIN   LB: INVENTAR", "B: TAUCHEN   SELECT: MUSIK   START: PAUSE   R3: HILFE"]
        } else {
            ["WASD: RENNEN   MAUS: KAMERA   LEERTASTE: SPRINGEN", "F: AKTION   G: GRABEN   R: STEIN   I: INVENTAR", "C: TAUCHEN   M: MUSIK   P: PAUSE   H: HILFE   O: SETUP"]
        };
        if g.sports.gun {
            c.text_center(c.h - 86, 1, if pad { "LT: FARBKUGELN SCHIESSEN" } else { "V: FARBKUGELN SCHIESSEN" }, WHITE);
        }
        for (k, l) in lines.iter().enumerate() {
            c.text_center(c.h - 44 + k as i32 * 14, 2, l, WHITE);
        }
    }
}

#[macroquad::main(window)]
async fn main() {
    let mut controls = input::Controls::new();
    let mut renderer = {
        let gl = unsafe { get_internal_gl() };
        render::Renderer::new(gl.quad_context)
    };
    if let Ok(dir) = std::env::var("PIXEL_SHOTS") {
        shots::run(&mut renderer, &dir);
        return;
    }
    let mut game = Game::new(macroquad::miniquad::date::now() as u32);
    let mut overlay = Canvas::new(1, 1);
    let mut overlay_tex: Option<Texture2D> = None;
    let (mut acc, mut paused, mut hint) = (0.0, false, 14.0f32);
    let mut set = setup::Settings::load();
    game.night = set.night();
    if set.full {
        set_fullscreen(true);
    }
    // Gewählte Zeile im Setup, wenn es offen ist
    let mut row: Option<usize> = None;
    // „Neue Welt“ einmal gedrückt: Beim zweiten Mal gilt es
    let mut sure = false;
    // Markiertes Feld im Inventar, wenn es offen ist
    let mut bag: Option<usize> = None;
    // Aufgeschlagene Hilfeseite; solange sie offen ist, ruht das Spiel
    let mut page: Option<usize> = None;
    let mut last_page = 0;
    // Eingeschaltete Spielekonsole; die Welt ruht derweil
    let mut console: Option<arcade::Console> = None;
    game.stream(usize::MAX);
    let mut music = music::Music::load(get_time(), set.music as f32 / 6.0, set.sound as f32 / 6.0).await;

    let mut work = 0.0;
    let mut bench = std::env::var("PIXEL_BENCH").is_ok().then(Vec::new);
    loop {
        let begun = std::time::Instant::now();
        let (mut pad, mut turn) = controls.poll();
        let speed = set.camera as f32 / 5.0 * vec2(1.0, if set.invert { -1.0 } else { 1.0 });
        pad.look *= speed;
        turn *= speed;
        let was_open = page.is_some() || row.is_some() || bag.is_some() || console.is_some();
        let leave = controls.back || controls.pause || is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Left);
        if let Some(q) = &mut console {
            if controls.back || controls.pause || is_key_pressed(KeyCode::Escape) {
                game.sports.played(q.records, q.won);
                console = None;
            } else {
                acc = (acc + get_frame_time()).min(0.1);
                let fire = pad.jump || pad.jump_held || pad.act;
                while acc >= DT {
                    q.step(controls.lever, fire, DT);
                    acc -= DT;
                }
                q.noises.dedup();
                q.noises.drain(..).for_each(|n| music.effect(n));
            }
        } else if let Some(k) = bag {
            let k = inventory::step(k, if controls.bag { 0 } else { controls.leaf }, controls.line);
            let tool = inventory::TOOLS[k];
            bag = Some(k);
            if (controls.confirm || controls.west) && game.sports.owns(tool) {
                game.sports.tool = tool;
                bag = None;
            } else if leave || controls.bag {
                bag = None;
            }
        } else if let Some(r) = row {
            let r = (r as i32 + controls.line).rem_euclid(setup::ROWS as i32) as usize;
            let step = if controls.leaf != 0 { controls.leaf } else { (controls.confirm || controls.west) as i32 };
            sure &= Some(r) == row;
            if r == setup::NEW {
                if controls.confirm || controls.west {
                    if sure {
                        let (song, night) = (game.sports.song, game.night);
                        game = Game::new(macroquad::miniquad::date::now() as u32);
                        (game.sports.song, game.night) = (song, night);
                        game.stream(usize::MAX);
                        let hill = game.world.places().hill.is_some();
                        game.sports.message = Some((if hill { "NEUE WELT, MIT SCHNEEBERG!" } else { "NEUE WELT!" }.to_string(), 4.0));
                        (acc, paused, hint, bag) = (0.0, false, 14.0, None);
                    }
                    sure = !sure;
                }
            } else if step != 0 {
                let was = set.full;
                set.change(r, step);
                if set.full != was {
                    set_fullscreen(set.full);
                }
                (music.loud, music.sound) = (set.music as f32 / 6.0, set.sound as f32 / 6.0);
                if r == 2 {
                    music.effect(sports::Noise::Pop);
                }
            }
            let done = r == setup::NEW && !sure && (controls.confirm || controls.west);
            row = Some(r);
            if leave || controls.setup || done {
                sure = false;
                row = None;
                set.save();
            }
        } else if page.is_none() && (controls.setup || (paused && controls.west)) {
            row = Some(0);
        } else if let Some(n) = page {
            let n = (n as i32 + controls.leaf).rem_euclid(help::COUNT as i32) as usize;
            last_page = n;
            let shut = controls.help || leave;
            page = (!shut).then_some(n);
        } else if controls.help {
            page = Some(last_page);
        } else if controls.bag && !paused {
            bag = inventory::TOOLS.iter().position(|t| *t == game.sports.tool);
        }
        let open = page.is_some() || row.is_some() || bag.is_some() || console.is_some();
        if was_open && !open {
            controls.hush();
        }
        if !was_open && is_key_pressed(KeyCode::Escape) {
            if paused {
                break;
            }
            paused = true;
        }
        if is_key_pressed(KeyCode::F11) {
            set.full = !set.full;
            set_fullscreen(set.full);
            set.save();
        }
        paused ^= controls.pause && !was_open;
        music.update(get_time(), game.sports.song, controls.music, paused || open);
        if !was_open && is_mouse_button_pressed(MouseButton::Left) {
            paused = false;
            controls.grab(true);
        }
        // Tag und Nacht gehen weich ineinander über
        let gap = set.night() - game.night;
        game.night += gap.clamp(-get_frame_time() * 0.7, get_frame_time() * 0.7);
        if was_open || open {
            // Auch der Tastendruck zum Schließen wirkt nicht mehr im Spiel
            controls.consume_presses();
        } else if paused {
            controls.grab(false);
            controls.consume_presses();
        } else {
            game.cam.yaw += turn.x;
            game.cam.pitch += turn.y;
            acc = (acc + get_frame_time()).min(0.1);
            hint -= get_frame_time();
            let mut step = pad;
            if bench.is_some() {
                step.mv = vec2(0.0, -1.0);
            }
            while acc >= DT {
                game.step(&step);
                step.jump = false;
                step.cycle = 0;
                controls.consume_presses();
                acc -= DT;
            }
        }
        if std::mem::take(&mut game.sports.play) {
            console = Some(arcade::Console::new(game.sports.games, game.sports.records));
        }
        // Gleiche Geräusche eines Bilds nur einmal abspielen
        let mut noises = std::mem::take(&mut game.sports.noises);
        noises.dedup();
        noises.into_iter().for_each(|n| music.effect(n));
        let ride = game.player.ride.filter(|_| !paused && !open).map(|i| &game.things.vehicles[i]);
        music.engine(ride.map(|v| match v.kind {
            Ride::Buggy => (0, (v.vel.length() / 17.0).min(1.0)),
            Ride::Boat => (1, (v.vel.length() / 12.0).min(1.0)),
        }));
        game.stream(1);

        // Ganzzahlige Pixelgröße, das Bild füllt immer das ganze Fenster.
        let (sw, sh) = (screen_width() * screen_dpi_scale(), screen_height() * screen_dpi_scale());
        let scale = (sh / LINES).round().max(1.0);
        let (w, h) = ((sw / scale).ceil().max(160.0) as u32, (sh / scale).ceil().max(120.0) as u32);
        let target = {
            let mut gl = unsafe { get_internal_gl() };
            gl.flush();
            let t = renderer.resize(gl.quad_context, w, h);
            renderer.draw(gl.quad_context, &game, 3);
            t
        };
        if (overlay.w, overlay.h) != (w as i32, h as i32) {
            overlay = Canvas::new(w as i32, h as i32);
            overlay_tex = None;
        }
        match page {
            _ if let Some(q) = &mut console => q.draw(&mut overlay, controls.has_pad()),
            _ if bag.is_some() => inventory::draw(&mut overlay, &game.sports, bag.unwrap_or(0), controls.has_pad()),
            _ if row.is_some() => setup::draw(&mut overlay, &set, (row.unwrap_or(0), sure), controls.has_pad(), setup::clock()),
            Some(n) => help::draw(&mut overlay, n, controls.has_pad()),
            None => hud(&mut overlay, &game, set.signs, paused, hint > 9.5, controls.has_pad()),
        }
        let img = Image { bytes: overlay.px.clone(), width: w as u16, height: h as u16 };
        let tex = overlay_tex.get_or_insert_with(|| {
            let t = Texture2D::from_image(&img);
            t.set_filter(FilterMode::Nearest);
            t
        });
        tex.update(&img);

        clear_background(BLACK);
        let size = vec2(w as f32, h as f32) * scale / screen_dpi_scale();
        let full_size = |flip_y| DrawTextureParams { dest_size: Some(size), flip_y, ..Default::default() };
        draw_texture_ex(&Texture2D::from_miniquad_texture(target), 0.0, 0.0, WHITE, full_size(true));
        draw_texture_ex(tex, 0.0, 0.0, WHITE, full_size(false));
        if let Some(n) = bench.as_mut() {
            // Leistungsmessung: schnell durch die Welt laufen und Bildzeiten ausgeben
            n.push(get_frame_time() * 1000.0);
            work += begun.elapsed().as_secs_f32() * 1000.0;
            if n.len() == 600 {
                n.drain(..60);
                n.sort_by(f32::total_cmp);
                eprintln!("Bildzeit ms: Mitte {:.1}, 95 % {:.1}, max {:.1}; eigene Rechenzeit {:.1}", n[270], n[513], n[539], work / 600.0);
                break;
            }
        }
        next_frame().await;
    }
}
