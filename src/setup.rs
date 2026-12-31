//! Einstellungen: Seite im Spiel, Speichern und Tag/Nacht nach der Uhr.

use crate::input::Faces;
use crate::lang::Lang;
use crate::textures::{Canvas, Rgb};
use crate::world::smooth;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sky {
    Day,
    Night,
    /// Folgt der Uhrzeit des Rechners
    Auto,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub sky: Sky,
    /// Lautstärken und Kameratempo 0..=10
    pub music: i32,
    pub sound: i32,
    pub camera: i32,
    pub invert: bool,
    /// Schilder und Ballsymbole mit Entfernung zu allen Orten
    pub signs: bool,
    pub full: bool,
    pub lang: Lang,
    /// Spielfigur: Mädchen statt Junge
    pub girl: bool,
    /// Lage von A/B und X/Y am Controller
    pub faces: Faces,
}

pub const ROWS: usize = 11;
/// Zeile „Neue Welt“
pub const NEW: usize = 10;

impl Default for Settings {
    fn default() -> Self {
        Settings { sky: Sky::Day, music: 6, sound: 6, camera: 5, invert: false, signs: false, full: false, lang: Lang::German, girl: false, faces: Faces::Auto }
    }
}

/// Dunkelheit 0..1 zur Stunde `h`: Dämmerung 6 bis 8 und 20 bis 22 Uhr.
pub fn dark(h: f32) -> f32 {
    1.0 - smooth(6.0, 8.0, h) + smooth(20.0, 22.0, h)
}

/// Ortszeit als Stunde und Minute.
pub fn clock() -> (u32, u32) {
    use chrono::Timelike;
    let t = chrono::Local::now();
    (t.hour(), t.minute())
}

fn file() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME")).map(PathBuf::from);
    Some(base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?.join("biifrii").join("setup.txt"))
}

impl Settings {
    pub fn load() -> Self {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Self::default, |t| Self::parse(&t))
    }

    pub fn save(&self) {
        let Some(f) = file() else { return };
        let done = f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&f, self.write()));
        if let Err(e) = done {
            eprintln!("Einstellungen nicht gespeichert: {e}");
        }
    }

    fn write(&self) -> String {
        let sky = match self.sky { Sky::Day => "tag", Sky::Night => "nacht", Sky::Auto => "auto" };
        let faces = match self.faces { Faces::Auto => "auto", Faces::Xbox => "xbox", Faces::Swapped => "vertauscht" };
        let (i, s, f, g) = (self.invert as i32, self.signs as i32, self.full as i32, self.girl as i32);
        format!("himmel={sky}\nmusik={}\ngeraeusche={}\nkamera={}\numkehren={i}\nwegweiser={s}\nvollbild={f}\nsprache={}\nmaedchen={g}\ntasten={faces}\n", self.music, self.sound, self.camera, self.lang.code())
    }

    /// Unbekanntes und Kaputtes wird übergangen.
    fn parse(t: &str) -> Self {
        let mut s = Self::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            if k == "himmel" {
                s.sky = match v { "nacht" => Sky::Night, "auto" => Sky::Auto, _ => Sky::Day };
            }
            if k == "tasten" {
                s.faces = match v { "xbox" => Faces::Xbox, "vertauscht" => Faces::Swapped, _ => Faces::Auto };
            }
            if k == "sprache" {
                s.lang = Lang::from_code(v);
            }
            let Ok(n) = v.parse::<i32>() else { continue };
            match k {
                "musik" => s.music = n.clamp(0, 10),
                "geraeusche" => s.sound = n.clamp(0, 10),
                "kamera" => s.camera = n.clamp(1, 10),
                "umkehren" => s.invert = n != 0,
                // Früher „schilder“ und anfangs an; der neue Name lässt sie überall erst einmal aus
                "wegweiser" => s.signs = n != 0,
                "vollbild" => s.full = n != 0,
                "maedchen" => s.girl = n != 0,
                _ => {}
            }
        }
        s
    }

    /// Ändert Zeile `row` um einen Schritt nach links (-1) oder rechts (1).
    pub fn change(&mut self, row: usize, d: i32) {
        match row {
            0 => {
                let all = [Sky::Day, Sky::Night, Sky::Auto];
                let now = all.iter().position(|s| *s == self.sky).unwrap_or(0) as i32;
                self.sky = all[(now + d).rem_euclid(3) as usize];
            }
            1 => self.music = (self.music + d).clamp(0, 10),
            2 => self.sound = (self.sound + d).clamp(0, 10),
            3 => self.camera = (self.camera + d).clamp(1, 10),
            4 => self.invert = !self.invert,
            5 => self.signs = !self.signs,
            6 => self.full = !self.full,
            7 => {
                let now = Lang::ALL.iter().position(|l| *l == self.lang).unwrap_or(0) as i32;
                self.lang = Lang::ALL[(now + d).rem_euclid(4) as usize];
            }
            8 => self.girl = !self.girl,
            9 => {
                let all = [Faces::Auto, Faces::Xbox, Faces::Swapped];
                let now = all.iter().position(|s| *s == self.faces).unwrap_or(0) as i32;
                self.faces = all[(now + d).rem_euclid(3) as usize];
            }
            _ => {}
        }
    }

    /// Dunkelheit 0..1, die jetzt gelten soll.
    pub fn night(&self) -> f32 {
        match self.sky {
            Sky::Day => 0.0,
            Sky::Night => 1.0,
            Sky::Auto => { let (h, m) = clock(); dark(h as f32 + m as f32 / 60.0) }
        }
    }
}

pub fn draw(c: &mut Canvas, set: &Settings, (row, sure): (usize, bool), pad: bool, (h, m): (u32, u32)) {
    const WHITE: Rgb = [255, 252, 240];
    const GOLD: Rgb = [255, 226, 96];
    const BLUE: Rgb = [134, 214, 236];
    c.clear();
    c.shade(226);
    let s = if c.w >= 460 && c.h >= 250 { 2 } else { 1 };
    let left = ((c.w - 220 * s) / 2).max(4);
    let mid = left + 112 * s;
    c.text_center(8 * s, s + 1, "SETUP", GOLD);
    let yes = |b: bool| if b { "JA" } else { "NEIN" };
    let sky = match set.sky { Sky::Day => "TAG", Sky::Night => "NACHT", Sky::Auto => "AUTOMATISCH" };
    let rows: [(&str, Result<&str, i32>); ROWS] = [
        ("TAG UND NACHT", Ok(sky)),
        ("MUSIK", Err(set.music)),
        ("GERÄUSCHE", Err(set.sound)),
        ("KAMERATEMPO", Err(set.camera)),
        ("KAMERA HOCH/RUNTER TAUSCHEN", Ok(yes(set.invert))),
        ("SCHILDER MIT ENTFERNUNG", Ok(yes(set.signs))),
        ("VOLLBILD", Ok(yes(set.full))),
        ("SPRACHE / LANGUAGE", Ok(set.lang.name())),
        ("SPIELFIGUR", Ok(if set.girl { "MÄDCHEN" } else { "JUNGE" })),
        ("TASTEN A/B UND X/Y", Ok(match set.faces { Faces::Auto => "AUTOMATISCH", Faces::Xbox => "WIE XBOX", Faces::Swapped => "VERTAUSCHT" })),
        ("NEUE WELT", Ok(if sure { "WIRKLICH?" } else { "ERSCHAFFEN" })),
    ];
    for (k, (name, value)) in rows.into_iter().enumerate() {
        let y = (20 + k as i32 * 8) * s;
        let on = k == row;
        if on {
            c.rect(left - 4 * s, y - 2 * s, 228 * s, 9 * s, [52, 60, 104]);
        }
        let col = if on { GOLD } else { WHITE };
        c.text(left, y, s, name, col);
        match value {
            Ok(t) => c.text(mid, y, s, &format!("< {t} >"), col),
            Err(n) => {
                c.text(mid, y, s, "<", col);
                for i in 0..10 {
                    c.rect(mid + (8 + i * 5) * s, y, 4 * s, 5 * s, if i < n { BLUE } else { [70, 78, 104] });
                }
                c.text(mid + 60 * s, y, s, ">", col);
            }
        }
    }
    let go = if pad { "A" } else { "ENTER" };
    let info = match set.sky {
        _ if row == NEW && sure => format!("NOCHMAL {go}: PUNKTE UND FUNDE BEGINNEN VON VORN."),
        _ if row == NEW => format!("{go}: EINE ANDERE, ZUFÄLLIGE WELT."),
        _ if row == 5 => "ZEIGEN DEN WEG ZU DEN ORTEN UND PLÄTZEN.".to_string(),
        _ if row == 6 => "F11 SCHALTET AUCH MITTEN IM SPIEL UM.".to_string(),
        _ if row == 9 => "AUTOMATISCH ERKENNT 8BITDO UND NINTENDO.".to_string(),
        Sky::Auto => format!("ES IST {h:02}:{m:02} UHR. DUNKEL VON 21 BIS 7 UHR."),
        Sky::Night => "NACHTS FINDEST DU BEIM GRABEN FEUERWERK.".to_string(),
        Sky::Day => "AUTOMATISCH RICHTET SICH NACH DER ECHTEN UHRZEIT.".to_string(),
    };
    c.text_center(111 * s, s, &info, BLUE);
    c.text_center(c.h - 9 * s, s, if pad { "STICK: WÄHLEN UND ÄNDERN   B: ZURÜCK" } else { "PFEILE: WÄHLEN UND ÄNDERN   O: ZURÜCK" }, GOLD);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving() {
        let mut s = Settings::default();
        for (row, d) in [(0, -1), (1, 1), (2, -1), (3, 1), (4, 1), (5, 1), (6, 1), (7, -1), (8, 1), (9, -1)] {
            s.change(row, d);
        }
        assert_eq!(s, Settings { sky: Sky::Auto, music: 7, sound: 5, camera: 6, invert: true, signs: true, full: true, lang: Lang::Spanish, girl: true, faces: Faces::Swapped });
        assert_eq!(Settings::parse(&s.write()), s);
        assert_eq!(Settings::parse("musik=99\nquatsch\nkamera=x\nhimmel=?"), Settings { music: 10, ..Default::default() });
        for _ in 0..30 {
            s.change(1, -1);
            s.change(3, -1);
        }
        assert_eq!((s.music, s.camera), (0, 1));
    }

    #[test]
    fn night_follows_the_clock() {
        for (h, want) in [(0.0, 1.0), (5.9, 1.0), (7.0, 0.5), (8.0, 0.0), (13.0, 0.0), (20.0, 0.0), (21.0, 0.5), (22.0, 1.0), (23.9, 1.0)] {
            assert!((dark(h) - want).abs() < 0.01, "{h} Uhr: {}", dark(h));
        }
        for (w, h) in [(480, 270), (270, 203)] {
            (0..ROWS).for_each(|r| draw(&mut Canvas::new(w, h), &Settings::default(), (r, r % 3 == 1), r % 2 == 0, (20, 15)));
        }
    }
}
