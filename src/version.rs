//! Versionsnummer, Nachfrage nach einer neueren Version und die Seite „Info“.

use crate::textures::{Canvas, Rgb};
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// Kommt aus Cargo.toml; beim Release trägt GitHub dort die Nummer des Tags ein.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Leitet auf das neueste Release um, in der Adresse steht dessen Nummer.
const LATEST: &str = "https://github.com/guidobonerz/biifrii/releases/latest";
const SITE: &str = "github.com/guidobonerz/biifrii";

#[derive(Clone, PartialEq, Debug)]
pub enum News {
    Asking,
    Current,
    Newer(String),
    /// Kein Netz, kein curl oder eine unerwartete Antwort
    Failed,
}

static NEWS: Mutex<Option<News>> = Mutex::new(None);

pub fn news() -> Option<News> {
    NEWS.lock().ok().and_then(|n| n.clone())
}

/// Fragt im Hintergrund nach, das Spiel wartet nicht darauf. Nach einem Fehlschlag geht es noch einmal.
pub fn ask() {
    let Ok(mut n) = NEWS.lock() else { return };
    if !matches!(*n, None | Some(News::Failed)) {
        return;
    }
    *n = Some(News::Asking);
    drop(n);
    std::thread::spawn(|| {
        let found = fetch().map_or(News::Failed, |head| judge(&head, VERSION));
        if let Ok(mut n) = NEWS.lock() {
            *n = Some(found);
        }
    });
}

/// Programm aus dem Windows-Ordner, nicht irgendeines, das zufällig genauso heißt
#[cfg(windows)]
fn system(path: &str) -> Command {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()); // unübersetzt
    Command::new(std::path::Path::new(&root).join(path))
}

/// Nur die Kopfzeilen der Antwort; mitgeschickt wird nichts über den Spieler.
fn fetch() -> Option<String> {
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = system("System32\\curl.exe");
        // Ohne aufblitzendes Konsolenfenster
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(windows))]
    let mut c = Command::new("curl");
    // -q zuerst: eigene curl-Einstellungen des Rechners bleiben außen vor
    let out = c.args(["-q", "-sI", "--proto", "=https", "--max-time", "10", LATEST]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let all: Vec<u32> = v.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// Liest die Nummer aus der Umleitung und vergleicht sie mit `mine`.
fn judge(head: &str, mine: &str) -> News {
    let tag = head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("location")).and_then(|(_, v)| v.trim().rsplit_once("/tag/v")).map(|(_, v)| v);
    match (tag.and_then(numbers), numbers(mine)) {
        (Some(new), Some(old)) if new > old => News::Newer(new.map(|n| n.to_string()).join(".")),
        (Some(_), Some(_)) => News::Current,
        _ => News::Failed,
    }
}

/// Öffnet die Downloadseite im Browser.
pub fn visit() {
    #[cfg(windows)]
    let mut c = system("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut c = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut c = Command::new("xdg-open");
    if let Err(e) = c.arg(LATEST).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        eprintln!("Browser nicht geöffnet: {e}");
    }
}

pub fn draw(c: &mut Canvas, news: Option<News>, pad: bool) {
    const WHITE: Rgb = [255, 252, 240];
    const GOLD: Rgb = [255, 226, 96];
    const BLUE: Rgb = [134, 214, 236];
    c.clear();
    c.shade(226);
    let s = if c.w >= 460 && c.h >= 250 { 2 } else { 1 };
    c.text_center(8 * s, s + 1, "INFO", GOLD);
    c.text_center(34 * s, s + 1, &format!("VERSION {VERSION}"), WHITE);
    let (text, color) = match news {
        Some(News::Newer(v)) => (format!("ES GIBT EINE NEUE VERSION: {v}"), GOLD),
        Some(News::Current) => ("DU HAST DIE NEUESTE VERSION.".to_string(), BLUE),
        Some(News::Failed) => ("PRÜFUNG NICHT MÖGLICH. FEHLT DAS INTERNET?".to_string(), WHITE),
        _ => ("PRÜFE, OB ES EINE NEUE VERSION GIBT".to_string(), WHITE),
    };
    c.text_center(52 * s, s, &text, color);
    c.text_center(74 * s, s, "NEUE VERSIONEN GIBT ES HIER:", WHITE);
    c.text_center(83 * s, s, &SITE.to_uppercase(), BLUE);
    c.text_center(c.h - 12 * s, s, if pad { "A: DOWNLOADSEITE ÖFFNEN   B: ZURÜCK" } else { "ENTER: DOWNLOADSEITE ÖFFNEN   ESC: ZURÜCK" }, GOLD);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fragt wirklich bei GitHub nach: cargo test -- --ignored asks_github
    #[test]
    #[ignore = "braucht Internet"]
    fn asks_github() {
        let head = fetch().expect("Antwort");
        assert!(matches!(judge(&head, "0.0.1"), News::Newer(_)), "{head}");
        assert_eq!(judge(&head, "999.0.0"), News::Current);
        ask();
        let done = (0..120).any(|_| { std::thread::sleep(std::time::Duration::from_millis(100)); news().is_some_and(|n| n != News::Asking) });
        assert!(done && news() != Some(News::Failed));
    }

    #[test]
    fn newer_versions_are_recognised() {
        let head = |v: &str| format!("HTTP/1.1 302 Found\r\nServer: x\r\nLocation: https://github.com/a/b/releases/tag/v{v}\r\n\r\n");
        assert_eq!(judge(&head("0.1.6"), "0.1.5"), News::Newer("0.1.6".into()));
        // Zahlen vergleichen, nicht Buchstaben
        assert_eq!(judge(&head("0.10.0"), "0.9.9"), News::Newer("0.10.0".into()));
        assert_eq!(judge(&head("0.1.5"), "0.1.5"), News::Current);
        assert_eq!(judge(&head("0.1.5"), "0.2.0"), News::Current);
        for bad in ["", "HTTP/2 200\r\n\r\n", &head("1.2"), &head("abc"), &head("1.2.3-beta")] {
            assert_eq!(judge(bad, "0.1.5"), News::Failed, "{bad}");
        }
        assert!(numbers(VERSION).is_some());
    }
}
