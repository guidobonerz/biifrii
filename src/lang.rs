//! Sprachen: Der Quelltext ist deutsch, übersetzt wird erst beim Zeichnen.
//!
//! Die Tabellen in `assets/lang` enthalten je Zeile `DEUTSCH = ÜBERSETZUNG`; `{}` steht für Zahlen und Namen.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    German,
    English,
    French,
    Spanish,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::German, Lang::English, Lang::French, Lang::Spanish];

    /// Name in der eigenen Sprache
    pub fn name(self) -> &'static str {
        match self { Lang::German => "DEUTSCH", Lang::English => "ENGLISH", Lang::French => "FRANÇAIS", Lang::Spanish => "ESPAÑOL" }
    }

    pub fn code(self) -> &'static str {
        match self { Lang::German => "de", Lang::English => "en", Lang::French => "fr", Lang::Spanish => "es" }
    }

    pub fn from_code(c: &str) -> Lang {
        Lang::ALL.into_iter().find(|l| l.code() == c).unwrap_or(Lang::German)
    }
}

#[derive(Default)]
struct Table {
    whole: HashMap<&'static str, &'static str>,
    /// Texte mit Platzhaltern, die längsten zuerst
    parts: Vec<(Vec<&'static str>, Vec<&'static str>)>,
}

impl Table {
    fn read(text: &'static str) -> Table {
        let mut t = Table::default();
        for (de, to) in text.lines().filter_map(|l| l.split_once(" = ")) {
            if de.contains("{}") {
                t.parts.push((de.split("{}").collect(), to.split("{}").collect()));
            } else {
                t.whole.insert(de, to);
            }
        }
        t.parts.sort_by_key(|(de, _)| std::cmp::Reverse(de.iter().map(|p| p.len()).sum::<usize>()));
        t
    }

    fn get(&self, t: &str) -> Option<String> {
        if let Some(to) = self.whole.get(t.trim()) {
            // Leerzeichen am Rand bleiben erhalten
            return Some(t.replacen(t.trim(), to, 1));
        }
        for (de, to) in &self.parts {
            if let Some(found) = fit(t, de) {
                let mut out = to[0].to_string();
                for (f, p) in found.iter().zip(&to[1..]) {
                    out += self.get(f).as_deref().unwrap_or(f);
                    out += p;
                }
                return Some(out);
            }
        }
        // „TOR! +10 WEIT!“, „BUGGY 25M“, „< JA >“
        if let Some(inner) = t.strip_prefix("< ").and_then(|t| t.strip_suffix(" >")) {
            return Some(format!("< {} >", self.get(inner)?));
        }
        if let Some((head, tail)) = t.rsplit_once(" +") {
            let n = tail.find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len());
            let (n, rest) = tail.split_at(n);
            return Some(format!("{} +{n}{}", self.get(head)?, self.get(rest).as_deref().unwrap_or(rest)));
        }
        let (head, tail) = t.rsplit_once(' ')?;
        let far = tail.strip_suffix('M').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        Some(format!("{} {tail}", self.get(head).filter(|_| far)?))
    }
}

/// Zerlegt `t` nach dem Muster `parts`; liefert den Inhalt der Lücken.
fn fit<'a>(t: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    let mut rest = t.strip_prefix(parts[0])?;
    let mut out = Vec::with_capacity(parts.len() - 1);
    for (k, p) in parts.iter().enumerate().skip(1) {
        let at = if k + 1 == parts.len() { rest.len().checked_sub(p.len()).filter(|_| rest.ends_with(p))? } else { rest.find(p)? };
        out.push(&rest[..at]);
        rest = &rest[at + p.len()..];
    }
    Some(out)
}

static TABLES: LazyLock<[Table; 3]> = LazyLock::new(|| {
    [include_str!("../assets/lang/en.txt"), include_str!("../assets/lang/fr.txt"), include_str!("../assets/lang/es.txt")].map(Table::read)
});

thread_local! {
    static NOW: Cell<Lang> = const { Cell::new(Lang::German) };
}

pub fn set(l: Lang) {
    NOW.set(l);
}

pub fn now() -> Lang {
    NOW.get()
}

/// Der deutsche Text `t` in der eingestellten Sprache; Unbekanntes bleibt, wie es ist.
pub fn tr(t: &str) -> Cow<'_, str> {
    let k = match NOW.get() { Lang::German => return Cow::Borrowed(t), Lang::English => 0, Lang::French => 1, Lang::Spanish => 2 };
    TABLES[k].get(t).map_or(Cow::Borrowed(t), Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::glyph;

    /// Großgeschriebene Texte aus dem Quelltext, Platzhalter als `{}`.
    fn literals() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for f in std::fs::read_dir("src").unwrap() {
            let path = f.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            // Liedtitel, Graffiti und Prüfbilder bleiben unübersetzt
            if ["music.rs", "textures.rs", "render.rs", "shots.rs", "lang.rs"].contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.split("#[cfg(test)]").next().unwrap().lines().filter(|l| !l.trim_start().starts_with("//") && !l.contains("// unübersetzt")) {
                for t in line.split('"').skip(1).step_by(2) {
                    let (mut plain, mut deep) = (String::new(), false);
                    for c in t.chars() {
                        match c {
                            '{' => { deep = true; plain.push('{') }
                            '}' => { deep = false; plain.push('}') }
                            c if !deep => plain.push(c),
                            _ => {}
                        }
                    }
                    let caps = plain.chars().filter(|c| c.is_uppercase()).count();
                    // Spielkarten und Tastennamen sind keine Texte
                    let map = plain.contains("..") || plain.split(", ").all(|w| w.chars().count() <= 2);
                    if caps >= 2 && !map && !plain.chars().any(|c| c.is_lowercase() || "\\_%#".contains(c)) {
                        out.push((name.clone(), plain));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_text_is_translated() {
        let all = literals();
        assert!(all.len() > 550, "nur {} Texte gefunden", all.len());
        for (t, l) in TABLES.iter().zip(&Lang::ALL[1..]) {
            let parts: Vec<String> = t.parts.iter().map(|(de, _)| de.join("{}")).collect();
            let missing: Vec<_> = all.iter().filter(|(_, s)| {
                let s = s.trim();
                !t.whole.contains_key(s) && !parts.iter().any(|p| p == s) && !["APPDATA", "HOME", "SPRACHE / LANGUAGE"].contains(&s)
            }).collect();
            assert!(missing.is_empty(), "{l:?} fehlt: {missing:?}");
            for (de, to) in &t.parts {
                assert_eq!(de.len(), to.len(), "Platzhalter in {de:?}");
            }
            // Jedes Zeichen gibt es in der Schrift, nichts wird viel länger als das Original
            for (de, to) in t.whole.iter().map(|(a, b)| (a.to_string(), b.to_string())).chain(t.parts.iter().map(|(a, b)| (a.join(""), b.join("")))) {
                assert!(to.chars().all(|c| c == ' ' || glyph(c) != 0), "{l:?}: {to}");
                assert!(to.chars().count() <= (de.chars().count() * 3 / 2).max(55), "{l:?}: {to}");
            }
        }
        assert!(Lang::ALL.iter().all(|l| l.name().chars().all(|c| glyph(c) != 0) && Lang::from_code(l.code()) == *l));
    }

    #[test]
    fn numbers_and_names_survive() {
        let say = |l, t: &str| { set(l); tr(t).into_owned() };
        assert_eq!(say(Lang::German, "PUNKTE 7"), "PUNKTE 7");
        assert_eq!(say(Lang::English, "PUNKTE 7"), "POINTS 7");
        assert_eq!(say(Lang::English, "TOR! +15 WEIT!"), "GOAL! +15 LONG SHOT!");
        assert_eq!(say(Lang::English, "PLATSCH! +7"), "SPLASH! +7");
        assert_eq!(say(Lang::English, "3-FACHER SALTO! +21"), "3 SOMERSAULTS! +21");
        assert_eq!(say(Lang::English, "WEITE 41 M REKORD!"), "DISTANCE 41 M RECORD!");
        assert_eq!(say(Lang::English, "INS SCHWARZE AUS 20 M! +15"), "BULLSEYE FROM 20 M! +15");
        assert_eq!(say(Lang::French, "3 BIRNEN GEPFLÜCKT! +5"), "3 POIRES EN POCHE! +5");
        assert_eq!(say(Lang::Spanish, "HÖHLE 25M"), "CUEVA 25M");
        assert_eq!(say(Lang::Spanish, "< JA >"), "< SÍ >");
        assert_eq!(say(Lang::French, "ES LÄUFT: DONNERWETTER"), "EN COURS: DONNERWETTER");
        assert_eq!(say(Lang::French, "??? 12M"), "??? 12M");
        assert_eq!(say(Lang::English, "TORE 1  PUTTS 2  KÖRBE 3"), "GOALS 1  PUTTS 2  BASKETS 3");
    }
}
