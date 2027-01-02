#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arcade;
mod archery;
mod bird;
mod canopy;
mod cherry;
mod cans;
mod dragon;
mod drive;
mod fireworks;
mod game;
mod cow;
mod den;
mod goat;
mod help;
mod hen;
mod flitter;
mod tarn;
mod parkour;
mod pal;
mod geode;
mod grotto;
mod grove;
mod hero;
mod fishing;
mod folk;
mod fun;
mod fungus;
mod input;
mod ice;
mod inventory;
mod lang;
mod mess;
mod mine;
mod mummy;
mod office;
mod models;
mod milk;
mod minigolf;
mod mountain;
mod moon;
mod music;
mod paint;
mod park;
mod pick;
mod player;
mod plug;
mod relics;
mod river;
mod render;
mod rope;
mod bait;
mod booth;
mod chest;
mod range;
mod sub;
mod canal;
mod castle;
mod regatta;
mod rodeo;
mod surf;
mod setup;
mod shots;
mod spell;
mod sports;
mod tendril;
mod textures;
mod things;
mod title;
mod vine;
mod wild;
mod spine;
mod abyss;
mod sea;
mod village;
mod version;
mod ants;
mod fauna;
mod glow;
mod buzz;
mod tiny;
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

/// Größe des Fensters ohne Vollbild
const WINDOW: (i32, i32) = (1440, 810);

/// Schaltet das Vollbild um. Zurück im Fenster gilt wieder dessen alte Größe, sonst bliebe es bildschirmfüllend.
fn show_full(full: bool) {
    set_fullscreen(full);
    if !full {
        macroquad::miniquad::window::set_window_size(WINDOW.0 as u32, WINDOW.1 as u32);
        macroquad::miniquad::window::set_window_position(60, 60);
    }
}

fn window() -> Conf {
    Conf { window_title: "biifrii".into(), window_width: WINDOW.0, window_height: WINDOW.1, ..Default::default() }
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
/// Nächstes Tor im Boot, Zeit auf der Welle, Zeit und Gleichgewicht auf dem Bullen.
fn rides(c: &mut Canvas, g: &Game, pad: bool) {
    const GOLD: [u8; 3] = [255, 226, 96];
    const WHITE: [u8; 3] = [255, 252, 240];
    if regatta::sailing(g) && let Some(r) = &g.things.regatta {
        let k = r.next();
        let at = r.gates[k].pos;
        let d = vec2(at.x - g.player.pos.x, at.y - g.player.pos.z).length() as i32;
        let (q, seen) = render::project(g, vec3(at.x, world::WATER + 4.6, at.y), c.w as f32, c.h as f32);
        let t = lang::tr(&format!("TOR {} VON {}", k + 1, r.gates.len())).to_string() + &format!(" {d}M");
        let wide = t.chars().count() as i32 * 4 + 3;
        let (x, y) = ((q.x as i32).clamp(wide / 2 + 10, c.w - wide / 2 - 10), if seen { (q.y as i32).clamp(24, c.h - 60) } else { c.h / 2 });
        c.rect(x - wide / 2 - 1, y - 2, wide, 9, [24, 26, 44]);
        c.raw(x - wide / 2 + 1, y, 1, &t, GOLD);
        if !seen {
            let side = if x < c.w / 2 { -1 } else { 1 };
            for k in 0..4 {
                c.rect(x + side * (wide / 2 + 2 + k), y - 1 + k, 1, 7 - 2 * k, GOLD);
            }
        }
        if k > 0 {
            c.text_center(14, 2, &format!("{} SEKUNDEN", r.t as i32), WHITE);
        }
    }
    let (t, best) = match g.player.tour {
        Some(park::Tour::Surf(q)) => (q.t, g.sports.wave_best),
        Some(park::Tour::Bull(q)) => (q.t, g.sports.bull_best),
        _ => return,
    };
    c.text_center(14, 3, &format!("{} SEKUNDEN", t as i32), if best > 0.0 && t > best { GOLD } else { WHITE });
    if best > 0.0 {
        c.text_center(34, 1, &format!("REKORD: {} SEKUNDEN", best as i32), WHITE);
    }
    if let Some(park::Tour::Bull(q)) = g.player.tour {
        // Übergewicht aus Sicht der Kamera: Der Punkt muss in der Mitte bleiben
        let (x, y) = (c.w / 2, c.h - 62);
        for (r, col) in [(25, [24, 26, 44]), (23, [230, 84, 64]), (16, [240, 190, 70]), (8, [110, 200, 90])] {
            for dy in -r..=r {
                let w = ((r * r - dy * dy) as f32).sqrt() as i32;
                c.rect(x - w, y + dy, 2 * w + 1, 1, col);
            }
        }
        let (a, b) = (q.off.dot(g.cam.right()), q.off.dot(g.cam.forward()));
        let (a, b) = (x + (a * 22.0) as i32, y - (b * 22.0) as i32);
        c.rect(a - 3, b - 3, 7, 7, [24, 26, 44]);
        c.rect(a - 2, b - 2, 5, 5, WHITE);
        // Kraft zum Festklammern
        c.rect(x + 30, y - 21, 7, 43, [24, 26, 44]);
        let k = (41.0 * (q.grip / rodeo::GRIP).clamp(0.0, 1.0)) as i32;
        c.rect(x + 31, y + 21 - k, 5, k, [134, 214, 236]);
    }
    if t < 7.0 {
        let text = match (g.player.tour, pad) {
            (Some(park::Tour::Surf(_)), true) => "STICK: LENKEN   A: SPRINGEN   X: ENDE",
            (Some(park::Tour::Surf(_)), false) => "WASD: LENKEN   LEERTASTE: SPRINGEN   F: ENDE",
            (_, true) => "STICK: GEGENSTEUERN   A HALTEN: FESTKLAMMERN",
            (_, false) => "WASD: GEGENSTEUERN   LEERTASTE HALTEN: KLAMMERN",
        };
        c.text_center(c.h - 26, 1, text, WHITE);
    }
}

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
    list.push(("ZWERGENMINE", q.mine.pos + Vec3::Y * 4.4, s.mined > 0));
    if q.falls.pos.distance(p) < 150.0 {
        list.push(("WASSERFALL", vec3(q.falls.pos.x, q.falls.top + 1.0, q.falls.pos.z), s.strayed));
    }
    if let Some(q) = g.things.park.tramp.filter(|q| q.distance(p) < 60.0) {
        list.push(("TRAMPOLIN", q + Vec3::Y * 2.4, false));
    }
    if let Some(q) = g.things.spire.as_ref().filter(|q| q.pos.distance(p) < 90.0 && !g.player.bird) {
        list.push(("VOGELTURM", q.pos + Vec3::Y * if p.y - q.pos.y > 4.0 { bird::HIGH + 2.0 } else { 3.6 }, false));
    }
    let (deep, _) = grotto::mouth(&g.world);
    if deep.distance(p) < 32.0 {
        list.push(("TAUCHHÖHLE", vec3(deep.x, world::WATER + 0.9, deep.z), false));
    }
    if let Some(q) = river::berth(&g.world).filter(|q| q.distance(p) < 110.0 && g.player.tour.is_none()) {
        list.push(("RAFTING", q + Vec3::Y * 2.2, false));
    }
    for q in g.world.golf().filter(|q| q.center.distance(vec2(p.x, p.z)) < 60.0) {
        list.push((q.plan().sign, vec3(q.center.x, q.h + 3.4, q.center.y), g.sports.courses >> q.course & 1 == 1));
    }
    if let Some(q) = g.things.gelato.as_ref().filter(|q| q.pos.distance(p) < 60.0) {
        list.push(("EISAUTOMAT", q.pos + Vec3::Y * 3.0, false));
    }
    for (k, q) in g.things.ledges.iter().enumerate().filter(|(_, q)| q.stump.distance(p) < 60.0) {
        list.push(("SCHLUCHT ZUM ABSEILEN", q.stump + Vec3::Y * 2.2, s.gems.iter().any(|t| t.0 == k)));
    }
    if let Some(q) = g.things.surf.as_ref().filter(|q| !matches!(g.player.tour, Some(park::Tour::Surf(_))) && q.spot.pos.distance(p) > 14.0) {
        list.push(("SURFBECKEN", q.spot.pos + Vec3::Y * 4.0, s.surfed > 0));
    }
    if let Some(q) = g.things.rodeo.as_ref().filter(|_| g.player.tour.is_none()) {
        list.push(("BULLENREITEN", q.spot.pos + Vec3::Y * 4.0, s.tossed > 0));
    }
    if let Some(q) = g.things.range.as_ref().filter(|q| g.player.tour.is_none() && q.spot.pos.distance(p) < 130.0) {
        list.push(("SCHIESSBUDE", q.spot.pos + Vec3::Y * 4.4, s.shot_down > 0));
    }
    if let Some(q) = g.things.booth.as_ref().filter(|q| q.spot.pos.distance(p) < 130.0) {
        list.push(("TORTENWERFEN", q.spot.pos + Vec3::Y * 5.0, s.pied > 0));
    }
    if let Some(d) = g.things.dock.as_ref().filter(|_| !matches!(g.player.tour, Some(park::Tour::Sub(_)))) {
        if let Some((q, _)) = d.sub.filter(|q| q.0.distance(p) < 120.0) {
            list.push(("U-BOOT", vec3(q.x, world::WATER + 1.4, q.z), false));
        } else if s.moored && d.hatch.distance(p) < 120.0 {
            list.push(("U-BOOT-GARAGE", vec3(d.hatch.x, world::WATER + 0.9, d.hatch.z), true));
        } else if d.switch.distance(p) < 40.0 {
            list.push(("UNTERWASSERSCHALTER", vec3(d.switch.x, world::WATER + 0.9, d.switch.z), d.open));
        }
    }
    if let Some(c) = &g.things.canal && let Some((q, _)) = c.portals().into_iter().min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p))).filter(|q| q.0.distance(p) < 90.0) {
        list.push(("FLUSSTUNNEL", q + Vec3::Y * 4.6, false));
    }
    if let Some(q) = g.world.grove.as_ref().filter(|q| q.off(vec2(p.x, p.z)) > 0.0) {
        list.push(("URWALD", q.spot.pos + Vec3::Y * 9.0, s.wooded));
    } else if let Some(q) = g.world.grove.as_ref().map(|q| q.hut()).filter(|q| q.pos.distance(p) > 9.0) {
        list.push(("WALDHÜTTE", q.pos + Vec3::Y * 6.2, s.returned));
    }
    if let Some(q) = g.world.village.as_ref().filter(|q| q.off(vec2(p.x, p.z)) < if s.sunken { 120.0 } else { 45.0 } && p.y > world::WATER - 2.0) {
        list.push((if s.sunken { "VERSUNKENES DORF" } else { "KIRCHTURM IM SEE" }, vec3(q.church.pos.x, world::WATER + 9.0, q.church.pos.z), s.sunken));
    }
    if let Some(q) = g.things.flag.filter(|q| q.distance(p) < 45.0) {
        list.push(("FLAGGE", q + Vec3::Y * 2.9, false));
    }
    if let Some(q) = g.things.crag.filter(|q| q.pos.distance(p) < if s.mooned { 130.0 } else { 40.0 }) {
        list.push((if s.mooned { "WEG ZUM MOND" } else { "FELSSPALT" }, q.pos + Vec3::Y * 4.2, s.mooned));
    }
    if let Some(q) = g.things.cherry.as_ref().filter(|q| q.pos.distance(p) < 60.0) {
        list.push(("KIRSCHBAUM", q.pos + Vec3::Y * 6.0, s.cherries > 0));
    }
    if let Some(q) = g.things.hatch.filter(|q| s.clocked && q.distance(p) < 90.0) {
        list.push(("GROSSRAUMBÜRO", q + Vec3::Y * 1.8, true));
    }
    if let Some(q) = g.things.hens.iter().min_by(|a, b| a.nest.distance(p).total_cmp(&b.nest.distance(p))).filter(|q| q.nest.distance(p) < 100.0) {
        list.push(("HÜHNER", q.nest + Vec3::Y * 1.8, s.stolen > 0));
    }
    if let Some(v) = g.things.vine.as_ref().filter(|_| !g.player.carpet) {
        list.push(("BOHNENRANKE", v.pos + Vec3::Y * if p.y - v.pos.y > 9.0 { vine::HIGH + 2.0 } else { 3.2 }, false));
        if v.grown() && v.at.distance(v.home()) > 1.0 {
            list.push(("TEPPICH", v.at + Vec3::Y * 1.6, false));
        }
    }
    if let Some(b) = g.things.park.board.as_ref().filter(|b| b.pos.distance(p) < 60.0) {
        list.push(("TORWAND", b.pos + Vec3::Y * 3.2, false));
    }
    // Ohne Zwille verrät sich auch der Dosenturm erst in der Nähe
    if let Some(q) = g.things.stall.as_ref().filter(|q| s.sling || q.spot.distance(p) < 40.0) {
        list.push(("DOSENTURM", q.spot + Vec3::Y * 2.6, false));
    }
    if let Some(f) = &g.things.forest {
        let near = canopy::distance(&f.spot, vec2(p.x, p.z)) < 60.0;
        for ((k, name), at) in ["BAUMHAUS", "BAUMWIPFELPFAD", "HOCHSEILGARTEN"].into_iter().enumerate().zip(f.feet()) {
            if (k == 0 || near) && (p.y - at.y).abs() < 4.0 {
                list.push((name, at + Vec3::Y * 3.0, false));
            }
        }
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
    // Schilder für Orte außerhalb des Bildes stehen links und rechts untereinander
    let mut rows = [0; 2];
    for (name, at, known) in list {
        let d = vec2(at.x - p.x, at.z - p.z).length();
        if d < 9.0 || (known && d > 90.0) {
            continue;
        }
        let (q, seen) = render::project(g, at, c.w as f32, c.h as f32);
        let t = format!("{} {}M", lang::tr(name), d as i32);
        let wide = t.chars().count() as i32 * 4 + 3;
        let x = (q.x as i32).clamp(wide / 2 + 4, c.w - wide / 2 - 4);
        let y = if seen {
            q.y as i32
        } else {
            let row = &mut rows[(x > c.w / 2) as usize];
            *row += 1;
            q.y as i32 + 36 + *row * 12
        };
        c.rect(x - wide / 2 - 1, y - 2, wide, 9, [24, 26, 44]);
        c.raw(x - wide / 2 + 1, y, 1, &t, [134, 214, 236]);
    }
}

/// Farben der Sprühdose mit der gewählten und den Tasten dazu.
fn palette(c: &mut Canvas, g: &Game, pad: bool) {
    let n = textures::SPRAY.len() as i32;
    let (x, y) = (c.w / 2 - n * 8, c.h - 52);
    c.rect(x - 4, y - 4, n * 16 + 6, 22, [24, 26, 44]);
    for (k, col) in textures::SPRAY.into_iter().enumerate() {
        let (q, on) = (x + k as i32 * 16, k == g.sports.color);
        if on {
            c.rect(q - 2, y - 6, 18, 24, [255, 252, 240]);
        }
        c.rect(q, y - 2 * on as i32, 14, 14 + 4 * on as i32, col);
    }
    let lines = if pad {
        ["L-STICK: ZIELEN   X HALTEN: SPRÜHEN   STEUERKREUZ: FARBE", "RT: FERTIGES MOTIV   A: FERTIG"]
    } else {
        ["WASD: ZIELEN   F HALTEN: SPRÜHEN   MAUSRAD: FARBE", "R: FERTIGES MOTIV   LEERTASTE: FERTIG"]
    };
    for (k, l) in lines.iter().enumerate() {
        c.text_center(c.h - 26 + k as i32 * 9, 1, l, [255, 252, 240]);
    }
}

/// Der Zettel, auf den gerade geschrieben wird.
fn paper(c: &mut Canvas, g: &Game, q: &spell::Spell, pad: bool) {
    q.draw(c, g.time, lang::now(), pad);
    c.text_center(c.h - 26, 1, if pad { "STICK: BUCHSTABE   A: SCHREIBEN   X: LÖSCHEN" } else { "TIPP DIE ANTWORT EIN" }, [255, 252, 240]);
    c.text_center(c.h - 14, 1, if pad { "START: FERTIG   B: WEGLEGEN" } else { "ENTER: FERTIG   ESC: WEGLEGEN" }, [255, 226, 96]);
}

/// Anzeigen im Kinderzimmer: Aktion, und der Zettel, wenn er gelesen wird.
fn room(c: &mut Canvas, g: &Game, pad: bool) {
    if let Some(q) = g.under() {
        let t = q.offer();
        if !t.is_empty() {
            c.text_center(c.h - 30, 2, t, [255, 226, 96]);
        }
        if let Some(q) = g.geode.as_ref().filter(|q| q.chest.reading) {
            paper(c, g, &q.chest.spell, pad);
            return;
        }
        if q.wet() {
            c.text_center(c.h - 13, 1, if pad { "DEM GANG FOLGEN. A: HOCH   B: TIEFER" } else { "DEM GANG FOLGEN. LEERTASTE: HOCH   C: TIEFER" }, [255, 252, 240]);
        }
        return;
    }
    if g.den.writing() {
        paper(c, g, &g.den.spell, pad);
        return;
    }
    if g.den.reading {
        const INK: [u8; 3] = [52, 58, 104];
        let (w, h) = (190, 132);
        let (x, y) = ((c.w - w) / 2, (c.h - h) / 2 - 12);
        c.rect(x + 3, y + 3, w, h, [30, 28, 34]);
        c.rect(x, y, w, h, [232, 228, 208]);
        for k in 0..12 {
            c.rect(x, y + 12 + k * 10, w, 1, [196, 206, 214]);
        }
        c.rect(x + 16, y, 1, h, [220, 150, 146]);
        let lines = ["DER SCHRANK IST KEIN SCHRANK!", "GEH EINFACH HINDURCH.", "", "WILLST DU ZURÜCK, SPRÜH EIN", "GROSSES X AN EINE WAND.", "", if g.player.girl { "SO SEHE ICH AUS, MÄDCHEN:" } else { "SO SEHE ICH AUS, JUNGE:" }];
        for (k, l) in lines.iter().enumerate() {
            c.raw(x + 24, y + 6 + k as i32 * 10, 1, &lang::tr(l), INK);
        }
        // Selbstbildnis als Strichfigur
        let (a, b) = (x + 95, y + 80);
        for (dx, dy, w, h) in [(-7, 0, 14, 1), (-7, 13, 14, 1), (-8, 1, 1, 12), (7, 1, 1, 12), (-4, 4, 2, 2), (3, 4, 2, 2), (-3, 9, 6, 1), (3, 8, 1, 1), (0, 14, 1, 16), (-9, 19, 19, 1), (-5, 30, 5, 1), (1, 30, 5, 1), (-5, 31, 1, 10), (5, 31, 1, 10)] {
            c.rect(a + dx, b + dy, w, h, INK);
        }
        if g.player.girl {
            for s in [-1, 1] {
                c.rect(a + s * 11 - 2, b + 2, 5, 3, [170, 78, 52]);
                c.rect(a + s * 14 - 1, b + 4, 3, 6, [170, 78, 52]);
            }
            for k in 0..8 {
                c.rect(a - 2 - k, b + 23 + k, 5 + 2 * k, 1, [104, 112, 190]);
            }
        } else {
            for k in 0..5 {
                c.rect(a - 7 + k * 3, b - 4 + k % 2, 2, 4, [220, 116, 50]);
            }
        }
    }
    let t = g.den.offer();
    if !t.is_empty() {
        c.text_center(c.h - 30, 2, t, [255, 226, 96]);
        if g.den.more && !g.den.reading && !g.den.asleep {
            c.text_center(c.h - 13, 1, if pad { "STEUERKREUZ: ETWAS ANDERES DANEBEN" } else { "MAUSRAD: ETWAS ANDERES DANEBEN" }, [255, 252, 240]);
        }
    }
}

/// Auswahl der Figur: Namen unter den beiden, die Wahl leuchtet.
fn choice(c: &mut Canvas, g: &Game, pad: bool) {
    const GREY: [u8; 3] = [168, 172, 182];
    const GOLD: [u8; 3] = [255, 226, 96];
    c.logo(12, 3);
    c.text_center(47, 2, "WER BIST DU?", [232, 234, 240]);
    for (k, name) in ["JUNGE", "MÄDCHEN"].into_iter().enumerate() {
        let on = (k == 1) == g.player.girl;
        let name = lang::tr(name);
        let t = if on { format!("< {name} >") } else { name.to_string() };
        let x = c.w / 2 + if k == 0 { -1 } else { 1 } * c.h * 27 / 100;
        c.raw(x - t.chars().count() as i32 * 4, c.h - 46, 2, &t, if on { GOLD } else { GREY });
    }
    c.text_center(c.h - 18, 1, if pad { "STICK: WÄHLEN   A: FERTIG   B: ZURÜCK" } else { "A, D ODER MAUS: WÄHLEN   ENTER: FERTIG   ESC: ZURÜCK" }, [232, 234, 240]);
}

fn hud(c: &mut Canvas, g: &Game, show_signs: bool, paused: bool, title: bool, pad: bool) {
    const WHITE: [u8; 3] = [255, 252, 240];
    c.clear();
    if paused {
        c.shade(130);
    }
    if g.fade > 0.0 {
        c.flood((g.fade * 255.0) as u8);
    }
    if g.pick.is_some() && !paused {
        choice(c, g, pad);
        return;
    }
    if let Some(q) = &g.title {
        title::draw(c, q.row, version::news(), pad);
        return;
    }
    if g.home && g.under().is_none() && !paused && let Some(t) = g.den.show {
        // Zwischenszene im Kinoformat
        let bar = c.h / 9;
        c.rect(0, 0, c.w, bar, [8, 8, 12]);
        c.rect(0, c.h - bar, c.w, bar, [8, 8, 12]);
        if t > 1.5 {
            c.text_center(c.h - bar / 2 - 3, 1, if pad { "A: ÜBERSPRINGEN" } else { "LEERTASTE: ÜBERSPRINGEN" }, [168, 172, 182]);
        }
        return;
    }
    if !g.home {
        c.text(8, 8, 2, &format!("{} M", g.distance() as i32), WHITE);
    }
    let t = format!("PUNKTE {}", g.sports.points);
    let t = lang::tr(&t);
    c.raw(c.w - 8 - t.chars().count() as i32 * 8, 8, 2, &t, WHITE);
    let [goals, putts, baskets] = g.sports.hits;
    let rows = [
        format!("TORE {goals}  PUTTS {putts}  KÖRBE {baskets}"),
        format!("HOLZ {}  BLUMEN {}  MÜNZEN {}  ENTEN {}  FISCHE {}", g.sports.wood, g.sports.flowers, g.sports.coins, g.sports.ducks, g.sports.fish),
    ];
    for (k, t) in rows.iter().enumerate() {
        let t = lang::tr(t);
        c.raw(c.w - 8 - t.chars().count() as i32 * 4, 23 + k as i32 * 8, 1, &t, WHITE);
    }
    if !paused && g.home {
        room(c, g, pad);
    } else if !paused {
        if show_signs {
            guides(c, g);
            signs(c, g);
        }
        if !g.sports.remote && g.world.places().garage.pos.distance(g.player.pos) < 9.0 {
            c.text_center(c.h - 90, 1, "VERSCHLOSSEN. WIRF EINE QUIETSCHEENTE GEGEN EINE MAUER!", WHITE);
        }
        if g.things.park.on_tramp(g.player.pos) {
            let lines = if pad { ["A HALTEN: HÖHER   A TIPPEN: SALTO   X: RÜCKWÄRTSSALTO", "Y: SCHRAUBE   B HALTEN: GRÄTSCHE"] } else { ["LEERTASTE HALTEN: HÖHER, TIPPEN: SALTO   F: RÜCKWÄRTSSALTO", "G: SCHRAUBE   C HALTEN: GRÄTSCHE"] };
            c.text_center(c.h - 28, 1, lines[0], [255, 226, 96]);
            c.text_center(c.h - 18, 1, lines[1], [255, 226, 96]);
        }
        if !g.sports.ski && !g.sports.sled && g.things.lift.as_ref().is_some_and(|l| l.spot.pos.distance(g.player.pos) < 14.0) {
            c.text_center(c.h - 90, 1, "FÜR DIE PISTE FEHLEN SKI ODER SCHLITTEN. SUCH IM GEBÜSCH UND IM BODEN!", WHITE);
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
        let (p, face) = (g.player.pos, g.player.face);
        if !g.sports.sling && g.things.stall.as_ref().is_some_and(|s| s.spot.distance(p) < 7.0) {
            c.text_center(c.h - 90, 1, match (g.sports.fork, g.sports.band) {
                (true, true) => "BAU DIR AUS ASTGABEL UND GUMMIBAND EINE ZWILLE!",
                (true, false) => "FÜR EINE ZWILLE FEHLT DIR NOCH EIN GUMMIBAND.",
                (false, true) => "FÜR EINE ZWILLE FEHLT DIR NOCH EINE ASTGABEL.",
                _ => "HIER BRÄUCHTE MAN EINE ZWILLE.",
            }, WHITE);
        } else if !g.sports.picker && g.world.fruit_near(p, face).is_some() {
            c.text_center(c.h - 90, 1, "DAS OBST HÄNGT ZU HOCH. DU BRAUCHST EINEN OBSTPFLÜCKER.", WHITE);
        } else if g.sports.bangers > 0 && g.sports.matches == 0 && g.things.pat_near(p, face).is_some() {
            c.text_center(c.h - 90, 1, "FÜR DEN BÖLLER FEHLEN DIR ZÜNDHÖLZER.", WHITE);
        }
        if let Some(t) = vine::hint(g).or_else(|| milk::hint(g)).or_else(|| cherry::hint(g)).or_else(|| plug::hint(g)).or_else(|| rope::hint(g)).or_else(|| sub::hint(g)).or_else(|| glow::hint(g)).or_else(|| ants::hint(g)).or_else(|| range::hint(g)).or_else(|| grove::hint(g)).or_else(|| moon::hint(g)) {
            c.text_center(c.h - 90, 1, t, WHITE);
        }
        if let Some(f) = g.things.forest.as_ref().filter(|f| f.floor(p) == Some(0) && f.sill(p, face).is_none() && !matches!(g.sports.act, sports::Act::Bomb { .. })) {
            let _ = f;
            c.text_center(c.h - 90, 1, "STELL DICH ANS GELÄNDER, UM WASSERBOMBEN ZU WERFEN.", WHITE);
        }
        inventory::badge(c, &g.sports);
        let camp = sports::Sports::camp_near(&g.player, &g.things).map(|i| &g.things.camps[i]).filter(|q| q.stones == fishing::RING && !matches!(g.sports.act, sports::Act::Camp { .. }));
        if let Some(Err(t)) = camp.map(|q| q.next(g.sports.wood, g.sports.fish, g.sports.grate || g.sports.sticks > 0, g.sports.eggs)) {
            c.text_center(c.h - 42, 1, t, WHITE);
        }
        match g.sports.angling() {
            Some(true) => c.text_center(c.h - 34, 3, "JETZT!", [255, 226, 96]),
            Some(false) => c.text_center(c.h - 30, 1, "WARTE, BIS EINER ANBEISST", WHITE),
            None => {}
        }
        if g.player.carpet || (g.player.magic(fungus::Magic::Dragon) && g.player.state == player::State::Fly) {
            c.text_center(c.h - 13, 1, if pad { "A HALTEN: STEIGEN   B HALTEN: SINKEN UND LANDEN" } else { "LEERTASTE HALTEN: STEIGEN   C HALTEN: LANDEN" }, WHITE);
        } else if g.player.magic(fungus::Magic::Dragon) {
            c.text_center(c.h - 13, 1, if pad { "A HALTEN: ABHEBEN   X HALTEN: FEUER" } else { "LEERTASTE HALTEN: ABHEBEN   F HALTEN: FEUER" }, WHITE);
        } else if g.player.flight > 0.0 {
            // Restliche Flugzeit
            let (x, k) = (c.w / 2 - 50, (g.player.flight / if g.player.bird { bird::TIME } else { sports::FLIGHT }).min(1.0));
            c.text_center(8, 1, "FLUGZEIT", WHITE);
            c.rect(x - 1, 16, 102, 6, [24, 26, 44]);
            c.rect(x, 17, (100.0 * k).ceil() as i32, 4, if g.player.flight < 8.0 { [230, 84, 64] } else { [110, 190, 250] });
        }
        if let Some(t) = g.player.trip {
            // Restliche Wirkung des Pilzes
            let (x, k) = (c.w / 2 - 50, t.left / t.kind.time());
            let y = if g.player.flight > 0.0 && t.kind != fungus::Magic::Dragon { 26 } else { 8 };
            c.text_center(y, 1, t.kind.name(), WHITE);
            c.rect(x - 1, y + 8, 102, 6, [24, 26, 44]);
            c.rect(x, y + 9, (100.0 * k).ceil() as i32, 4, [250, 120, 200]);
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
            Some(Offer::Smash(On::Crate(_), _)) => "KISTE ZERSCHLAGEN",
            Some(Offer::Smash(..)) => "MAUER EINSCHLAGEN",
            Some(Offer::Fun(f)) => f.label(),
            Some(Offer::Saw(_)) => "BRÜCKE ZERSÄGEN",
            Some(Offer::Spray(..)) => "TAG SPRÜHEN",
            Some(Offer::Zip) => "SEILRUTSCHE FAHREN",
            Some(Offer::Nibble(_)) => "PILZ ESSEN",
            Some(Offer::Fire) => "FEUER SPEIEN",
            Some(Offer::Bomb) => "WASSERBOMBE WERFEN",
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
            Some(Offer::Use(inventory::Tool::Sling)) => "ZWILLE SPANNEN",
            Some(Offer::Use(inventory::Tool::Mud)) => "SCHLAMM WERFEN",
            Some(Offer::Use(inventory::Tool::Egg)) => "EI WERFEN",
            Some(Offer::Use(inventory::Tool::Fruit)) => "OBST ESSEN",
            Some(Offer::Use(inventory::Tool::Pits)) => "KIRSCHKERN SPUCKEN",
            Some(Offer::Scoop(_)) => "SCHLAMM AUFNEHMEN",
            Some(Offer::Wallow(_)) => "IM SCHLAMM WÄLZEN",
            Some(Offer::Harvest(..)) => "OBST PFLÜCKEN",
            Some(Offer::Comb(_)) => "BAUM DURCHSUCHEN",
            Some(Offer::Craft) => "ZWILLE BAUEN",
            Some(Offer::Bang(_)) => "KUHFLADEN SPRENGEN",
            Some(Offer::Use(inventory::Tool::Flute)) => "FLÖTE SPIELEN",
            Some(Offer::Use(inventory::Tool::Walkman)) => "NÄCHSTES LIED",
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
                fishing::Job::Boil => "EIER KOCHEN",
                fishing::Job::Peel => if g.sports.salt > 0 { "EI MIT SALZ ESSEN" } else { "EI OHNE SALZ ESSEN" },
            },
            Some(Offer::Bail) => "ABSPRINGEN",
            Some(Offer::Use(inventory::Tool::Drink)) => "ENERGYDRINK TRINKEN",
            // Steht schon im Feld mit dem Gegenstand
            Some(Offer::Use(_)) => "",
            Some(Offer::Leave) => "AUSSTEIGEN",
            Some(Offer::Search(..)) => "BUSCH DURCHSUCHEN",
            None => "",
        };
        if let Some(t) = g.sports.motif(&g.things) {
            c.text_center(c.h - 30, 2, t, [255, 226, 96]);
            c.text_center(c.h - 13, 1, if pad { "STEUERKREUZ: ANDERES MOTIV" } else { "MAUSRAD: ANDERES MOTIV" }, WHITE);
        }
        if g.sports.putting() {
            let club = if g.sports.driving() { "LANGER SCHLÄGER" } else { "PUTTER" };
            c.text_center(c.h - 80, 1, club, [255, 226, 96]);
        }
        // Wo ist der geschlagene Golfball?
        if let Some(b) = g.sports.shot.and_then(|(id, _)| g.things.ball(id)) {
            let (q, _) = render::project(g, b.pos + vec3(0.0, 0.8, 0.0), c.w as f32, c.h as f32);
            let t = format!("BALL {}M", b.pos.distance(g.player.pos) as i32);
            let t = lang::tr(&t);
            c.raw(q.x as i32 - t.chars().count() as i32 * 2, q.y as i32 - 8, 1, &t, [255, 226, 96]);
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
        // Fadenkreuz von Bogen und Zwille
        let (q, seen) = render::project(g, at, c.w as f32, c.h as f32);
        if seen {
            let (x, y) = (q.x as i32, q.y as i32);
            for (dx, dy, w, h) in [(-7, 0, 4, 1), (4, 0, 4, 1), (0, -7, 1, 4), (0, 4, 1, 4), (0, 0, 1, 1)] {
                c.rect(x + dx - 1, y + dy - 1, w + 2, h + 2, [24, 26, 44]);
                c.rect(x + dx, y + dy, w, h, [255, 226, 96]);
            }
        }
        match g.sports.act {
            sports::Act::Spray { .. } => palette(c, g, pad),
            sports::Act::Fun { .. } => c.text_center(c.h - 30, 1, "STICK ZIELT. LOSLASSEN, WENN DAS KREUZ IM LOCH STEHT", WHITE),
            sports::Act::Sling { .. } => c.text_center(c.h - 30, 1, "LOSLASSEN, WENN DAS KREUZ AUF EINER DOSE STEHT", WHITE),
            sports::Act::Bomb { .. } => c.text_center(c.h - 30, 1, "LÄNGER HALTEN WIRFT WEITER, LOSLASSEN WIRFT", WHITE),
            _ => c.text_center(c.h - 30, 1, "LOSLASSEN, WENN DAS KREUZ AUF DER MITTE STEHT", WHITE),
        }
    }
    rides(c, g, pad);
    range::draw(c, g, pad);
    if let Some(k) = g.things.forest.as_ref().and_then(|f| f.balance()) {
        // Balance auf dem Drahtseil, aus Sicht der Kamera
        let s = &g.things.forest.as_ref().unwrap().spans[4];
        let d = vec2(s.b.x - s.a.x, s.b.z - s.a.z).normalize();
        let k = k * vec2(-d.y, d.x).dot(g.cam.right()).signum();
        let (x, y) = (c.w / 2, c.h - 60);
        c.rect(x - 52, y - 2, 105, 9, [24, 26, 44]);
        c.rect(x - 50, y, 101, 5, [230, 84, 64]);
        c.rect(x - 30, y, 61, 5, [240, 190, 70]);
        c.rect(x - 14, y, 29, 5, [110, 200, 90]);
        c.rect(x + (k.clamp(-1.0, 1.0) * 50.0) as i32 - 1, y - 5, 3, 15, WHITE);
        c.text_center(y + 14, 1, "HALTE DAS GLEICHGEWICHT! STEUERE SEITLICH DAGEGEN.", WHITE);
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

/// Fensterpunkte je Bildpunkt, ganzzahlig.
fn pixel() -> f32 {
    (screen_height() * screen_dpi_scale() / LINES).round().max(1.0)
}

#[macroquad::main(window)]
async fn main() {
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
    let mut controls = input::Controls::new(set.faces);
    game.night = set.night();
    lang::set(set.lang);
    game.player.girl = set.girl;
    if std::env::var("PIXEL_BENCH").is_err() {
        game.open_title();
        version::ask();
    }
    // PIXEL_BENCH=wald misst im Urwald statt am Start
    if std::env::var("PIXEL_BENCH").is_ok_and(|v| v == "wald") && let Some(q) = &game.world.grove {
        let p = q.at(vec2(3.0, -38.0));
        game.player.pos = vec3(p.x, game.world.height(p.x, p.y) + 0.2, p.y);
        let d = q.spot.dir;
        game.cam.yaw = d.x.atan2(-d.y);
        game.stream(usize::MAX);
    }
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
    // Seite mit der Versionsnummer, nur von der Hauptseite aus
    let mut info = false;
    // Eingeschaltete Spielekonsole; die Welt ruht derweil
    let mut console: Option<arcade::Console> = None;
    game.stream(usize::MAX);
    let mut music = music::Music::load(set.music as f32 / 6.0, set.sound as f32 / 6.0).await;

    // Bestätigung in der Auswahl, bis ein Spielschritt sie verarbeitet
    let mut click = false;
    let mut mouse = Vec2::ZERO;
    let mut work = 0.0;
    let mut bench = std::env::var("PIXEL_BENCH").is_ok().then(Vec::new);
    loop {
        let begun = std::time::Instant::now();
        let (mut pad, mut turn) = controls.poll();
        let speed = set.camera as f32 / 5.0 * vec2(1.0, if set.invert { -1.0 } else { 1.0 });
        pad.look *= speed;
        turn *= speed;
        let typing = game.writing();
        let typed: Vec<char> = std::iter::from_fn(get_char_pressed).collect();
        let was_open = typing || info || page.is_some() || row.is_some() || bag.is_some() || console.is_some();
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
        } else if typing {
            // Auf den Zettel schreiben: Tastatur und Buchstabenfeld auseinanderhalten
            let key = |all: &[KeyCode]| all.iter().any(|k| is_key_pressed(*k));
            let letters = key(&[KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D]);
            let enter = key(&[KeyCode::Enter, KeyCode::KpEnter]);
            let q = spell::Quill {
                typed,
                holding: is_key_down(KeyCode::F),
                delete: key(&[KeyCode::Backspace]) || controls.west,
                enter: enter || (controls.pause && !key(&[KeyCode::P])),
                leaf: if letters { 0 } else { controls.leaf },
                line: if letters { 0 } else { controls.line },
                tap: controls.confirm && !enter,
            };
            game.write(&q, set.lang);
            if controls.back || key(&[KeyCode::Escape]) {
                game.fold();
            }
        } else if info {
            if controls.confirm || controls.west {
                version::visit();
            }
            info = !leave;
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
                        game = game.renew(macroquad::miniquad::date::now() as u32);
                        game.player.girl = set.girl;
                        (acc, paused, hint, bag) = (0.0, false, 14.0, None);
                    }
                    sure = !sure;
                }
            } else if step != 0 {
                let was = set.full;
                set.change(r, step);
                lang::set(set.lang);
                game.player.girl = set.girl;
                controls.faces = set.faces;
                if set.full != was {
                    show_full(set.full);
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
        } else if controls.bag && !paused && game.title.is_none() {
            bag = inventory::TOOLS.iter().position(|t| *t == game.sports.tool);
        }
        let open = (typing && game.writing()) || info || page.is_some() || row.is_some() || bag.is_some() || console.is_some();
        if was_open && !open {
            controls.hush();
        }
        let picking = game.pick.is_some();
        let front = game.title.is_some() && !was_open && !open;
        let escape = !was_open && is_key_pressed(KeyCode::Escape);
        if front && game.pick.is_some() {
            if escape || controls.back {
                game.unpick();
                controls.hush();
            }
        } else if front && let Some(q) = &mut game.title {
            // Hauptseite: Zeile wählen und öffnen
            let was = q.row;
            q.row = (q.row as i32 + controls.line).rem_euclid(title::ROWS.len() as i32) as usize;
            let now = Vec2::from(mouse_position());
            let at = now * screen_dpi_scale() / pixel();
            let over = title::hit(at.x as i32, at.y as i32);
            if now != mouse && let Some(k) = over {
                q.row = k;
            }
            mouse = now;
            if escape {
                q.row = title::QUIT;
            }
            let tap = is_mouse_button_pressed(MouseButton::Left) && over.is_some();
            if tap {
                q.row = over.unwrap_or(q.row);
            }
            let row_now = q.row;
            if row_now != was {
                game.sports.noises.push(sports::Noise::Pop);
            }
            controls.grab(false);
            if tap || controls.confirm || controls.west || is_key_pressed(KeyCode::Space) {
                match row_now {
                    title::PLAY => {
                        game.start();
                        controls.grab(true);
                    }
                    title::CHOOSE => game.choose(),
                    title::SETUP => row = Some(0),
                    title::HELP => page = Some(last_page),
                    title::INFO => {
                        info = true;
                        version::ask();
                    }
                    _ => break,
                }
                // Derselbe Tastendruck soll dort nichts auslösen
                controls.hush();
                controls.consume_presses();
                (pad.jump, pad.act, controls.confirm) = (false, false, false);
            }
        } else if escape {
            if paused {
                break;
            }
            paused = true;
        }
        if is_key_pressed(KeyCode::F11) {
            set.full = !set.full;
            show_full(set.full);
            set.save();
        }
        paused ^= controls.pause && !was_open && game.title.is_none();
        music.update(get_time(), get_frame_time(), game.sports.song, controls.music && !typing, paused || (open && !typing), game.gloomy());
        let chosen = front && picking && game.pick.is_some();
        if !was_open && is_mouse_button_pressed(MouseButton::Left) {
            if game.title.is_none() {
                paused = false;
                controls.grab(true);
            } else if chosen {
                // Klick auf eine Figur wählt sie, ein zweiter Klick bestätigt
                let girl = mouse_position().0 > screen_width() / 2.0;
                click = game.player.girl == girl;
                game.player.girl = girl;
            }
        }
        if chosen {
            controls.grab(false);
            click |= controls.confirm;
        }
        // Tag und Nacht gehen weich ineinander über
        let gap = set.night() - game.night;
        game.night += gap.clamp(-get_frame_time() * 0.7, get_frame_time() * 0.7);
        if typing {
            // Regen und Lampe gehen beim Schreiben weiter
            acc = (acc + get_frame_time()).min(0.1);
            while acc >= DT {
                game.step(&game::Pad::default());
                acc -= DT;
            }
            controls.consume_presses();
        } else if was_open || open {
            // Auch der Tastendruck zum Schließen wirkt nicht mehr im Spiel
            controls.consume_presses();
        } else if paused {
            controls.grab(false);
            controls.consume_presses();
        } else {
            game.cam.yaw += turn.x;
            game.cam.pitch += turn.y;
            acc = (acc + get_frame_time()).min(0.1);
            if game.title.is_none() {
                hint -= get_frame_time();
            }
            let mut step = pad;
            step.jump |= click;
            click &= acc < DT && game.pick.is_some();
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
        if set.girl != game.player.girl {
            // Mit dem Stift neu gemalt
            set.girl = game.player.girl;
            set.save();
        }
        if std::mem::take(&mut game.sports.play) {
            console = Some(arcade::Console::new(game.sports.games, game.sports.records));
        }
        // Gleiche Geräusche eines Bilds nur einmal abspielen
        let mut noises = std::mem::take(&mut game.sports.noises);
        noises.dedup();
        noises.into_iter().for_each(|n| music.effect(n));
        let ride = game.player.ride.filter(|_| !paused && !open).map(|i| &game.things.vehicles[i]);
        let hush = paused || open || console.is_some();
        music.nature(if hush { [0.0; 4] } else { buzz::nearby(&game) }, get_frame_time());
        music.engine(ride.map(|v| match v.kind {
            Ride::Buggy => (0, (v.vel.length() / 17.0).min(1.0)),
            Ride::Boat => (1, (v.vel.length() / 12.0).min(1.0)),
        }));
        game.stream(1);

        // Ganzzahlige Pixelgröße, das Bild füllt immer das ganze Fenster.
        let (sw, sh) = (screen_width() * screen_dpi_scale(), screen_height() * screen_dpi_scale());
        let scale = pixel();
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
            _ if info => version::draw(&mut overlay, version::news(), controls.has_pad()),
            Some(n) => help::draw(&mut overlay, n, controls.has_pad()),
            None => hud(&mut overlay, &game, set.signs, paused, hint > 9.5 && !game.home, controls.has_pad()),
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
