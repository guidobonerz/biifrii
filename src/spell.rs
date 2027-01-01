//! Das Rätsel auf dem Zettel: Erst das richtige Zauberwort öffnet den Kleiderschrank.

use crate::lang::{Lang, tr};
use crate::textures::{Canvas, Rgb};

const LONG: usize = 22;
/// Buchstabenfeld für den Controller: Tasten je Zeile
const WIDE: i32 = 10;
const DELETE: char = '<';
const DONE: char = '>';

#[derive(Default)]
pub struct Spell {
    pub text: String,
    /// Zuletzt falsch geraten
    pub wrong: bool,
    /// Markierte Taste im Buchstabenfeld
    pub key: usize,
    /// Die Taste, die den Zettel geöffnet hat, ist losgelassen
    pub ready: bool,
    /// Rätsel an einer Kiste statt des Zauberworts, und wie oft falsch geraten wurde
    pub quiz: Option<usize>,
    pub tries: usize,
}

/// Rätsel auf den Zetteln in den Höhlen.
pub const QUIZ: [[&str; 2]; 5] = [
    ["ZWEI SCHWESTERN ERZEUGEN SICH GEGENSEITIG,", "IMMER WIEDER. WIE HEISSEN DIE BEIDEN?"],
    ["JE MEHR ICH ESSE, DESTO GRÖSSER WERDE ICH.", "WENN ICH TRINKE, STERBE ICH."],
    ["ICH VERSCHLINGE ALLE DINGE, NAGE AN EISEN,", "MAHLE STEINE UND TRAGE BERGE AB."],
    ["ICH WACHSE NIE, MEINE WURZELN SIEHT NIEMAND,", "UND ICH ÜBERRAGE JEDEN BAUM."],
    ["WAS VERDOPPELT SICH,", "WENN MAN ES TEILT?"],
];

/// Was als Lösung gilt; das erste Wort ist auch der Tipp.
pub fn answers(k: usize, l: Lang) -> &'static [&'static str] {
    match (k, l) {
        (0, Lang::German) => &["TAG UND NACHT", "NACHT UND TAG", "TAG NACHT", "DER TAG UND DIE NACHT"], // unübersetzt
        (0, Lang::English) => &["DAY AND NIGHT", "NIGHT AND DAY", "DAY NIGHT"], // unübersetzt
        (0, Lang::French) => &["JOUR ET NUIT", "NUIT ET JOUR", "LE JOUR ET LA NUIT", "LA NUIT ET LE JOUR"], // unübersetzt
        (0, Lang::Spanish) => &["DÍA Y NOCHE", "NOCHE Y DÍA", "EL DÍA Y LA NOCHE", "LA NOCHE Y EL DÍA"], // unübersetzt
        (1, Lang::German) => &["FEUER", "FLAMME", "FLAMMEN"], // unübersetzt
        (1, Lang::English) => &["FIRE", "FLAME", "FLAMES"], // unübersetzt
        (1, Lang::French) => &["FEU", "FLAMME"], // unübersetzt
        (1, Lang::Spanish) => &["FUEGO", "LLAMA"], // unübersetzt
        (2, Lang::German) => &["ZEIT"], // unübersetzt
        (2, Lang::English) => &["TIME"], // unübersetzt
        (2, Lang::French) => &["TEMPS"], // unübersetzt
        (2, Lang::Spanish) => &["TIEMPO"], // unübersetzt
        (3, Lang::German) => &["BERG", "BERGE", "GEBIRGE"], // unübersetzt
        (3, Lang::English) => &["MOUNTAIN", "MOUNTAINS"], // unübersetzt
        (3, Lang::French) => &["MONTAGNE", "MONTAGNES"], // unübersetzt
        (3, Lang::Spanish) => &["MONTAÑA", "MONTAÑAS", "MONTE"], // unübersetzt
        (_, Lang::German) => &["GLÜCK", "GLUECK", "FREUDE", "LIEBE"], // unübersetzt
        (_, Lang::English) => &["HAPPINESS", "JOY", "LUCK", "LOVE"], // unübersetzt
        (_, Lang::French) => &["BONHEUR", "JOIE", "AMOUR"], // unübersetzt
        (_, Lang::Spanish) => &["FELICIDAD", "ALEGRÍA", "AMOR", "DICHA"], // unübersetzt
    }
}

/// Passt die Antwort, auch mit Artikel davor?
pub fn solves(t: &str, k: usize, l: Lang) -> bool {
    let first: &[&str] = match l {
        Lang::German => &["", "DER", "DIE", "DAS", "EIN", "EINE"], // unübersetzt
        Lang::English => &["", "THE", "A"], // unübersetzt
        Lang::French => &["", "LE", "LA", "L", "UN", "UNE"], // unübersetzt
        Lang::Spanish => &["", "EL", "LA", "UN", "UNA"], // unübersetzt
    };
    let t = core(t);
    answers(k, l).iter().any(|a| first.iter().any(|f| t == format!("{f}{}", core(a))))
}

/// Eingaben eines Bilds beim Schreiben.
#[derive(Default)]
pub struct Quill {
    pub typed: Vec<char>,
    /// Aktionstaste liegt noch
    pub holding: bool,
    pub delete: bool,
    pub enter: bool,
    /// Buchstabenfeld: Markierung bewegen, Taste drücken
    pub leaf: i32,
    pub line: i32,
    pub tap: bool,
}

fn phrase(l: Lang) -> &'static str {
    match l {
        Lang::German => "SESAM ÖFFNE DICH", // unübersetzt
        Lang::English => "OPEN SESAME", // unübersetzt
        Lang::French => "SÉSAME OUVRE TOI", // unübersetzt
        Lang::Spanish => "ÁBRETE SÉSAMO", // unübersetzt
    }
}

fn keys(l: Lang) -> Vec<char> {
    let more = match l { Lang::German => "ÄÖÜ", Lang::English => "", Lang::French => "ÉÈÀÇ", Lang::Spanish => "ÁÉÍÓÚÑ" }; // unübersetzt
    ('A'..='Z').chain(more.chars()).chain([' ', DELETE, DONE]).collect()
}

/// Grundbuchstabe ohne Punkte und Akzente.
fn plain(c: char) -> char {
    match c {
        'Ä' | 'Á' | 'À' | 'Â' => 'A',
        'Ö' | 'Ó' | 'Ô' => 'O',
        'Ü' | 'Ú' | 'Ù' | 'Û' => 'U',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Î' | 'Ï' => 'I',
        'Ç' => 'C',
        'Ñ' => 'N',
        _ => c,
    }
}

/// Nur Buchstaben zählen, auch OEFFNE gilt.
fn core(t: &str) -> String {
    let t: String = t.chars().flat_map(char::to_uppercase).map(plain).filter(char::is_ascii_uppercase).collect();
    t.replace("OE", "O")
}

pub fn fits(t: &str, l: Lang) -> bool {
    core(t) == core(phrase(l))
}

impl Spell {
    pub fn open(&mut self) {
        (self.wrong, self.ready) = (false, false);
    }

    fn push(&mut self, c: char) {
        for c in c.to_uppercase() {
            // Zeichen, die der Schrift fehlen, verlieren ihren Akzent
            let known = Lang::ALL.iter().any(|l| keys(*l).contains(&c));
            let c = if known { c } else { plain(c) };
            if (c.is_alphabetic() && crate::textures::glyph(c) != 0 || (c == ' ' && !self.text.is_empty())) && self.text.chars().count() < LONG {
                self.text.push(c);
                self.wrong = false;
            }
        }
    }

    /// Verarbeitet ein Bild; `Some`: Das Wort ist fertig, richtig oder falsch.
    pub fn write(&mut self, q: &Quill, l: Lang) -> Option<bool> {
        self.ready |= !q.holding;
        if self.ready {
            q.typed.iter().for_each(|c| self.push(*c));
        }
        let all = keys(l);
        let n = all.len() as i32;
        let mut k = (self.key as i32).min(n - 1);
        k = (k + q.leaf).rem_euclid(n);
        if (0..n).contains(&(k + q.line * WIDE)) {
            k += q.line * WIDE;
        } else if q.line > 0 && k / WIDE < (n - 1) / WIDE {
            k = n - 1;
        }
        self.key = k as usize;
        let (mut delete, mut enter) = (q.delete, q.enter);
        if q.tap {
            match all[self.key] {
                DELETE => delete = true,
                DONE => enter = true,
                c => self.push(c),
            }
        }
        if delete {
            self.text.pop();
            self.wrong = false;
        }
        if !enter || self.text.is_empty() {
            return None;
        }
        self.wrong = !self.quiz.map_or_else(|| fits(&self.text, l), |k| solves(&self.text, k, l));
        self.tries += self.wrong as usize;
        Some(!self.wrong)
    }

    /// Zettel mit Frage, Schreibzeile und, mit Controller, dem Buchstabenfeld.
    pub fn draw(&self, c: &mut Canvas, time: f32, l: Lang, pad: bool) {
        const INK: Rgb = [52, 58, 104];
        const RED: Rgb = [176, 58, 50];
        let (w, h) = (if self.quiz.is_some() { 226 } else { 196 }, if pad { 146 } else { 92 });
        let (x, y) = ((c.w - w) / 2, (c.h - h) / 2 - 10);
        c.rect(x + 3, y + 3, w, h, [30, 28, 34]);
        c.rect(x, y, w, h, if self.quiz.is_some() { [226, 204, 158] } else { [232, 228, 208] });
        for k in 0..if self.quiz.is_some() { 0 } else { (h - 12) / 10 } {
            c.rect(x, y + 12 + k * 10, w, 1, [196, 206, 214]);
        }
        let left = x + 18;
        if let Some(k) = self.quiz {
            // Altes Papier, oben steckt der Nagel
            for k in 0..30 {
                let v = crate::world::hash(k, 3, 48);
                let (a, b) = ((v % (w - 8) as u32) as i32, ((v >> 9) % (h - 8) as u32) as i32);
                c.rect(x + 3 + a, y + 3 + b, 2, 1, [208, 184, 136]);
                let at = if k % 2 == 0 { (x + a, if k % 4 == 0 { y } else { y + h - 2 }) } else { (if k % 4 == 1 { x } else { x + w - 2 }, y + b) };
                c.rect(at.0, at.1, 2, 2, [30, 28, 34]);
            }
            c.rect(c.w / 2 - 3, y + 2, 6, 6, [92, 94, 104]);
            c.rect(c.w / 2 - 2, y + 3, 2, 2, [186, 190, 200]);
            c.ink(left, y + 11, 1, &tr("NUR WER KLUG IST, BEKOMMT DIE PATRONEN!"), RED);
            for (i, t) in QUIZ[k].iter().enumerate() {
                c.ink(left, y + 22 + 9 * i as i32, 1, &tr(t), INK);
            }
            if self.tries >= 2 {
                // Mit jedem Fehlversuch ein Buchstabe mehr
                let t: String = answers(k, l)[0].chars().take(self.tries - 1).collect();
                c.ink(left, y + 71, 1, &tr(&format!("TIPP: ES BEGINNT MIT {t}")), INK);
            }
        } else {
            c.rect(x + 12, y, 1, h, [220, 150, 146]);
            c.ink(left, y + 16, 1, &tr("WIE KOMMT MAN IN ALADIN'S HÖHLE?"), INK);
            c.ink(left, y + 26, 1, &tr("SCHREIBE ES AUF!"), INK);
        }
        // Schreibzeile mit blinkendem Strich
        c.rect(left, y + 57, (w - 32).min(LONG as i32 * 8 + 6), 1, INK);
        c.ink(left, y + 44, 2, &self.text, if self.wrong { RED } else { INK });
        if (time * 2.0).fract() < 0.6 {
            c.rect(left + self.text.chars().count() as i32 * 8, y + 43, 1, 12, INK);
        }
        if self.wrong {
            c.ink(left, y + 64, 1, &tr(if self.quiz.is_some() { "DAS SCHLOSS KLEMMT. DAS WAR ES NOCH NICHT." } else { "NICHTS PASSIERT. DAS IST ES NICHT." }), RED);
        }
        if !pad {
            return;
        }
        for (k, key) in keys(l).into_iter().enumerate() {
            let (kx, ky) = (left + k as i32 % WIDE * 17, y + 78 + k as i32 / WIDE * 16);
            let on = k == self.key;
            c.rect(kx, ky, 15, 14, if on { [255, 214, 84] } else { [206, 202, 184] });
            match key {
                ' ' => c.rect(kx + 3, ky + 9, 9, 2, INK),
                DELETE => c.ink(kx + 4, ky + 2, 2, "<", RED),
                DONE => c.ink(kx + 4, ky + 4, 1, "OK", INK),
                _ => c.ink(kx + 4, ky + 2, 2, &key.to_string(), INK),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_words_count() {
        for (l, good) in [(Lang::German, "sesam, oeffne dich!"), (Lang::German, "Sesam öffne dich"), (Lang::English, "open sesame"), (Lang::French, "sesame ouvre-toi"), (Lang::Spanish, "abrete sesamo")] {
            assert!(fits(good, l), "{good}");
            assert!(Lang::ALL.iter().filter(|o| **o != l).all(|o| !fits(good, *o)), "{good}");
        }
        assert!(!fits("", Lang::German) && !fits("SESAM", Lang::German));
        assert!(Lang::ALL.iter().all(|l| phrase(*l).chars().count() <= LONG && phrase(*l).chars().all(|c| keys(*l).contains(&c))));
    }

    /// Jedes Rätsel ist in jeder Sprache lösbar, mit und ohne Artikel; die Lösung passt nicht zu den anderen.
    #[test]
    fn riddles_can_be_solved() {
        for l in Lang::ALL {
            for k in 0..QUIZ.len() {
                for a in answers(k, l) {
                    assert!(a.chars().count() <= LONG + 1 && solves(&a.to_lowercase(), k, l) && a.chars().all(|c| keys(l).contains(&c)), "{a}");
                    assert!((0..QUIZ.len()).all(|o| o == k || !solves(a, o, l)), "{a} löst mehrere");
                }
                assert!(!solves("", k, l) && !solves("QUARK", k, l));
            }
        }
        for (t, k) in [("das Feuer", 1), ("Die Zeit", 2), ("ein Berg", 3), ("das Glück", 4), ("Tag und Nacht", 0)] {
            assert!(solves(t, k, Lang::German), "{t}");
        }
        crate::lang::set(Lang::German);
        let mut s = Spell { quiz: Some(1), text: "WASSER".into(), ..Default::default() };
        assert_eq!(s.write(&Quill { enter: true, ..Default::default() }, Lang::German), Some(false));
        s.text = "FEUER".into();
        assert_eq!(s.write(&Quill { enter: true, ..Default::default() }, Lang::German), Some(true));
    }

    #[test]
    fn both_ways_of_writing_work() {
        for l in Lang::ALL {
            // Tastatur; das noch gehaltene F schreibt nicht mit
            let mut s = Spell::default();
            s.open();
            s.write(&Quill { typed: vec!['f'], holding: true, ..Default::default() }, l);
            s.write(&Quill { typed: phrase(l).to_lowercase().chars().collect(), ..Default::default() }, l);
            assert_eq!(s.write(&Quill { enter: true, ..Default::default() }, l), Some(true), "{}", s.text);
            // Controller: jede Taste ist mit dem Stick erreichbar
            let mut s = Spell::default();
            for c in phrase(l).chars().chain([DONE]) {
                let k = keys(l).iter().position(|q| *q == c).unwrap();
                while s.key / 10 != k / 10 {
                    let was = s.key;
                    s.write(&Quill { line: if k > s.key { 1 } else { -1 }, ..Default::default() }, l);
                    assert_ne!(s.key, was);
                }
                while s.key != k {
                    s.write(&Quill { leaf: if k > s.key { 1 } else { -1 }, ..Default::default() }, l);
                }
                let done = s.write(&Quill { tap: true, ..Default::default() }, l);
                assert_eq!(done, (c == DONE).then_some(true));
            }
        }
        let mut s = Spell { text: "SIMSALABIM".into(), ..Default::default() };
        assert_eq!(s.write(&Quill { enter: true, ..Default::default() }, Lang::German), Some(false));
        s.write(&Quill { delete: true, ..Default::default() }, Lang::German);
        assert!(s.text == "SIMSALABI" && !s.wrong);
    }
}
