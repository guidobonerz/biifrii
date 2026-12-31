//! Das Rätsel auf dem Zettel: Erst das richtige Zauberwort öffnet den Kleiderschrank.

use crate::lang::{Lang, tr};
use crate::textures::{Canvas, Rgb};

const LONG: usize = 20;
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
    key: usize,
    /// Die Taste, die den Zettel geöffnet hat, ist losgelassen
    ready: bool,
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
        self.wrong = !fits(&self.text, l);
        Some(!self.wrong)
    }

    /// Zettel mit Frage, Schreibzeile und, mit Controller, dem Buchstabenfeld.
    pub fn draw(&self, c: &mut Canvas, time: f32, l: Lang, pad: bool) {
        const INK: Rgb = [52, 58, 104];
        const RED: Rgb = [176, 58, 50];
        let (w, h) = (196, if pad { 146 } else { 92 });
        let (x, y) = ((c.w - w) / 2, (c.h - h) / 2 - 10);
        c.rect(x + 3, y + 3, w, h, [30, 28, 34]);
        c.rect(x, y, w, h, [232, 228, 208]);
        for k in 0..(h - 12) / 10 {
            c.rect(x, y + 12 + k * 10, w, 1, [196, 206, 214]);
        }
        c.rect(x + 12, y, 1, h, [220, 150, 146]);
        let left = x + 18;
        c.ink(left, y + 16, 1, &tr("WIE KOMMT MAN IN ALADIN'S HÖHLE?"), INK);
        c.ink(left, y + 26, 1, &tr("SCHREIBE ES AUF!"), INK);
        // Schreibzeile mit blinkendem Strich
        c.rect(left, y + 57, LONG as i32 * 8 + 6, 1, INK);
        c.ink(left, y + 44, 2, &self.text, if self.wrong { RED } else { INK });
        if (time * 2.0).fract() < 0.6 {
            c.rect(left + self.text.chars().count() as i32 * 8, y + 43, 1, 12, INK);
        }
        if self.wrong {
            c.ink(left, y + 64, 1, &tr("NICHTS PASSIERT. DAS IST ES NICHT."), RED);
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
