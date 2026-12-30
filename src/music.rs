//! Hintergrundmusik (Rocktitel, an der Jukebox gewechselt) und berechnete Geräusche.

use crate::sports::Noise;
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};

/// Titel der Jukebox, in der Reihenfolge der Stücke
pub const TITLES: [&str; 7] = ["VOLLGAS", "DONNERWETTER", "STAHLGEWITTER", "FRECHDACHS", "WELLENREITER", "STAUBSTRASSE", "FINSTERWALD"];
const LENGTH: f64 = 60.0; // Sekunden je Titel
const VOLUME: f32 = 0.45;

pub struct Music {
    effects: Vec<(Noise, Sound)>,
    motors: Vec<Sound>,
    running: bool,
    tracks: Vec<Sound>,
    now: usize,
    started: f64,
    pub on: bool,
    /// Lautstärken aus dem Setup, 1 ist normal
    pub loud: f32,
    pub sound: f32,
}

const RATE: u32 = 22050;

/// Verpackt Abtastwerte (-1..1) als WAV.
fn wav(samples: &[f32]) -> Vec<u8> {
    let n = samples.len() as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + n * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 1].map(u16::to_le_bytes).concat());
    out.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
    out.extend([2u16, 16].map(u16::to_le_bytes).concat());
    out.extend(b"data");
    out.extend((n * 2).to_le_bytes());
    out.extend(samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 22000.0) as i16).to_le_bytes()));
    out
}

const NOISES: [Noise; 19] = [Noise::Squeak, Noise::Clang, Noise::Crack, Noise::Crash, Noise::Pop, Noise::Splat, Noise::Hiss, Noise::Saw, Noise::Rustle, Noise::Found, Noise::Door, Noise::Splash, Noise::Fizz, Noise::Whistle, Noise::Bang, Noise::Coin, Noise::Flute, Noise::Bleat, Noise::Moo];

/// Alle Geräusche als WAV samt Namen, für den Trailer.
pub fn sounds() -> Vec<(String, Vec<u8>)> {
    NOISES.iter().map(|n| (format!("{n:?}"), wav(&effect(*n)))).collect()
}

/// Berechnet ein Geräusch aus Schwingungen und Rauschen.
fn effect(kind: Noise) -> Vec<f32> {
    use std::f32::consts::TAU;
    let long = match kind {
        Noise::Squeak => 0.26,
        Noise::Clang => 0.55,
        Noise::Crack => 0.22,
        Noise::Crash => 0.90,
        Noise::Pop => 0.09,
        Noise::Splat => 0.14,
        Noise::Hiss => 0.62,
        Noise::Saw => 0.72,
        Noise::Rustle => 0.70,
        Noise::Found => 0.42,
        Noise::Door => 1.50,
        Noise::Splash => 0.65,
        Noise::Fizz => 1.50,
        Noise::Whistle => 1.20,
        Noise::Bang => 1.10,
        Noise::Coin => 0.70,
        Noise::Flute => 2.60,
        Noise::Bleat => 0.75,
        Noise::Moo => 1.40,
    };
    let n = (long * RATE as f32) as usize;
    let (mut phase, mut soft) = (0.0f32, 0.0f32);
    (0..n)
        .map(|k| {
            let s = k as f32 / RATE as f32;
            let t = k as f32 / n as f32;
            let white = (crate::world::hash(k as i32, 1, 7) & 0xffff) as f32 / 32768.0 - 1.0;
            let mut low = |a: f32| { soft += (white - soft) * a; soft };
            let start = (s * 700.0).min(1.0);
            match kind {
                Noise::Squeak => {
                    // Ton steigt schnell und fällt wieder ab
                    let bend = if t < 0.35 { t / 0.35 } else { 1.0 - (t - 0.35) / 0.65 * 0.75 };
                    phase += (850.0 + 950.0 * bend) / RATE as f32 * TAU;
                    (phase.sin() * 0.6 + (phase * 2.0).sin() * 0.28 + (phase * 3.0).sin() * 0.12) * (t * 18.0).min(1.0) * (1.0 - t).powf(0.8)
                }
                Noise::Clang => {
                    // Blech: unharmonische Obertöne, kurzer Schlag davor
                    let ring: f32 = [(410.0, 9.0), (673.0, 11.0), (1130.0, 14.0), (1870.0, 20.0)].iter().map(|(f, d)| (s * f * TAU).sin() * (-s * d).exp()).sum();
                    (ring * 0.27 + low(0.5) * (-s * 45.0).exp()) * start
                }
                Noise::Crack => (low(0.35) * 1.5 * (-s * 26.0).exp() + (s * 95.0 * TAU).sin() * 0.5 * (-s * 20.0).exp()) * start,
                Noise::Crash => {
                    let lumps = 0.45 + 0.55 * ((s * 31.0).sin() * (s * 17.0).sin()).abs();
                    low(0.16) * 2.4 * lumps * (-s * 4.2).exp() * start
                }
                Noise::Pop => {
                    phase += (520.0 - 380.0 * t) / RATE as f32 * TAU;
                    (phase.sin() * 0.8 + white * 0.25) * (1.0 - t).powi(2) * start
                }
                Noise::Splat => low(0.22) * 1.9 * (1.0 - t).powi(2) * start,
                Noise::Hiss => white * 0.30 * (t * 14.0).min(1.0) * ((1.0 - t) * 8.0).min(1.0),
                Noise::Saw => {
                    // Zwei Züge vor und zurück
                    let pull = (t * 4.0 * TAU / 2.0).sin().abs();
                    let teeth = ((s * (95.0 + 60.0 * pull)).fract() - 0.5) * 0.7;
                    (low(0.55) * 0.6 + teeth) * pull * 0.55
                }
                Noise::Rustle => low(0.7) * 0.35 * (0.3 + 0.7 * (s * 23.0).sin().abs()) * (t * 8.0).min(1.0) * (1.0 - t),
                Noise::Door => {
                    // Brummender Antrieb und klappernde Lamellen
                    let motor = ((s * 70.0).fract() - 0.5) * 0.28;
                    let clack = low(0.4) * (-((s * 11.0).fract()) * 9.0).exp() * 0.8;
                    (motor + clack) * (t * 20.0).min(1.0) * ((1.0 - t) * 12.0).min(1.0)
                }
                Noise::Fizz => white * 0.26 * (0.5 + 0.5 * low(0.05).abs().min(1.0)) * (t * 10.0).min(1.0) * ((1.0 - t) * 10.0).min(1.0),
                Noise::Whistle => {
                    // Pfeifen steigt an und wird leiser
                    phase += (900.0 + 1500.0 * t + 30.0 * (s * 40.0).sin()) / RATE as f32 * TAU;
                    (phase.sin() * 0.20 + white * 0.06) * (t * 25.0).min(1.0) * (1.0 - t)
                }
                Noise::Coin => {
                    // Münze klimpert, dann rastet die Platte ein
                    let ring = |at: f32, f: f32| if s > at { ((s - at) * f * TAU).sin() * (-(s - at) * 16.0).exp() } else { 0.0 };
                    let clunk = if s > 0.46 { (-(s - 0.46) * 40.0).exp() } else { 0.0 };
                    ring(0.0, 2350.0) * 0.4 + ring(0.09, 2900.0) * 0.35 + ring(0.20, 2100.0) * 0.25 + (s * 120.0 * TAU).sin() * clunk * 0.7
                }
                Noise::Flute => {
                    // Kleine Hirtenweise, gehaucht
                    const TUNE: [f32; 10] = [587.3, 698.5, 880.0, 784.0, 698.5, 880.0, 1046.5, 880.0, 784.0, 587.3];
                    let k = ((t * 10.0) as usize).min(9);
                    let u = (t * 10.0).fract();
                    phase += TUNE[k] * (1.0 + 0.006 * (s * 34.0).sin()) / RATE as f32 * TAU;
                    let blow = (u * 9.0).min(1.0) * ((1.0 - u) * 7.0).min(1.0);
                    (phase.sin() * 0.42 + (phase * 2.0).sin() * 0.09 + low(0.4) * 0.10) * blow
                }
                Noise::Bleat => {
                    // Mähähä: rauer Ton mit schnellem Zittern
                    let f = 430.0 - 90.0 * t;
                    phase += f / RATE as f32 * TAU;
                    let raw: f32 = (1..9).map(|n| (phase * n as f32).sin() / (1.0 + (n as f32 - 3.0).abs())).sum();
                    let shake = 0.45 + 0.55 * (s * 9.5 * TAU).sin().max(-0.6);
                    raw * 0.30 * shake.abs() * (t * 14.0).min(1.0) * (1.0 - t).sqrt()
                }
                Noise::Moo => {
                    // Mmmuuuh: tief, erst geschlossen, dann offen, am Ende abfallend
                    let f = 128.0 + 46.0 * (t * 4.0).min(1.0) - 52.0 * (t - 0.55).max(0.0);
                    phase += f / RATE as f32 * TAU;
                    let open = ((t - 0.12) * 5.0).clamp(0.12, 1.0);
                    let raw: f32 = (1..8).map(|n| (phase * n as f32).sin() * if n == 1 { 0.8 } else { open / (0.7 + (n as f32 - 3.0).abs()) }).sum();
                    raw * 0.24 * (1.0 + 0.10 * (s * 23.0).sin()) * (t * 9.0).min(1.0) * ((1.0 - t) * 4.0).min(1.0)
                }
                Noise::Bang => {
                    // Tiefer Schlag, danach Knistern
                    let crackle = if crate::world::hash(k as i32 / 90, 4, 7).is_multiple_of(5) { white * 0.30 } else { 0.0 };
                    ((s * 58.0 * TAU).sin() * 0.8 * (-s * 9.0).exp() + low(0.20) * 2.2 * (-s * 8.0).exp() + crackle * (t * 5.0).min(1.0) * (1.0 - t)) * start
                }
                Noise::Splash => low(0.30) * 1.7 * (0.35 + 0.65 * (-s * 9.0).exp()) * (1.0 - t).powi(2) * start,
                Noise::Found => {
                    // Drei aufsteigende Töne
                    let f = [523.0, 659.0, 1047.0][((t * 3.0) as usize).min(2)];
                    let u = (t * 3.0).fract();
                    phase += f / RATE as f32 * TAU;
                    phase.sin().signum() * 0.22 * (1.0 - u * 0.6) * (1.0 - t * 0.5)
                }
            }
        })
        .collect()
}

/// Nahtlose Motorschleife: `f` Zündungen je Sekunde (ganzzahlig bei einer Sekunde Länge).
fn motor(f: f32, rough: f32) -> Vec<f32> {
    use std::f32::consts::TAU;
    (0..RATE)
        .map(|k| {
            let s = k as f32 / RATE as f32;
            let puff = (-(s * f).fract() * 5.0).exp() - 0.2;
            let hum = (s * f * TAU).sin() * 0.35 + (s * f * 2.0 * TAU).sin() * 0.22 + (s * f * 0.5 * TAU).sin() * 0.25;
            let hiss = (crate::world::hash(k as i32, 2, 7) & 0xffff) as f32 / 32768.0 - 1.0;
            hum + puff * (0.35 + hiss * rough)
        })
        .collect()
}

/// Leerlauf und volle Fahrt für Buggy und Boot.
const MOTORS: [(f32, f32); 4] = [(28.0, 0.22), (76.0, 0.30), (22.0, 0.12), (54.0, 0.18)];

impl Music {
    /// Motorgeräusch; `kind` 0 Buggy, 1 Boot, dazu Drehzahl 0..1. `None`: Motor aus.
    pub fn engine(&mut self, now: Option<(usize, f32)>) {
        for (k, s) in self.motors.iter().enumerate() {
            let v = match now {
                Some((kind, r)) if k / 2 == kind => if k % 2 == 0 { 0.22 * (1.0 - r) } else { 0.26 * r },
                _ => 0.0,
            } * self.sound;
            // Schleifen laufen nur, solange jemand fährt
            match (now.is_some(), self.running) {
                (true, false) => play_sound(s, PlaySoundParams { looped: true, volume: v }),
                (true, true) => set_sound_volume(s, v),
                (false, true) => stop_sound(s),
                _ => {}
            }
        }
        self.running = now.is_some();
    }

    pub fn effect(&self, kind: Noise) {
        if let Some((_, s)) = self.effects.iter().find(|(k, _)| *k == kind) {
            play_sound(s, PlaySoundParams { looped: false, volume: 0.5 * self.sound });
        }
    }

    pub async fn load(time: f64, loud: f32, sound: f32) -> Self {
        let mut tracks = Vec::new();
        let songs: [&[u8]; TITLES.len()] = [
            include_bytes!("../assets/rock1.ogg"),
            include_bytes!("../assets/rock2.ogg"),
            include_bytes!("../assets/metal.ogg"),
            include_bytes!("../assets/punk.ogg"),
            include_bytes!("../assets/surf.ogg"),
            include_bytes!("../assets/blues.ogg"),
            include_bytes!("../assets/doom.ogg"),
        ];
        for bytes in songs {
            match load_sound_from_bytes(bytes).await {
                Ok(s) => tracks.push(s),
                Err(e) => eprintln!("Musik nicht ladbar: {e}"),
            }
        }
        let mut effects = Vec::new();
        for kind in NOISES {
            match load_sound_from_bytes(&wav(&effect(kind))).await {
                Ok(s) => effects.push((kind, s)),
                Err(e) => eprintln!("Geräusch {kind:?} nicht ladbar: {e}"),
            }
        }
        let mut motors = Vec::new();
        for (f, rough) in MOTORS {
            match load_sound_from_bytes(&wav(&motor(f, rough))).await {
                Ok(s) => motors.push(s),
                Err(e) => eprintln!("Motor nicht ladbar: {e}"),
            }
        }
        let m = Music { effects, motors, running: false, tracks, now: 0, started: time, on: true, loud, sound };
        m.play();
        m
    }

    fn play(&self) {
        if let Some(s) = self.tracks.get(self.now) {
            play_sound(s, PlaySoundParams { looped: false, volume: if self.on { VOLUME * self.loud } else { 0.0 } });
        }
    }

    /// Einmal pro Bild: Titel (`song` zählt an der Jukebox hoch) und Lautstärke (in der Pause leiser).
    pub fn update(&mut self, time: f64, song: usize, toggle: bool, paused: bool) {
        self.on ^= toggle;
        let want = song % self.tracks.len().max(1);
        if !self.tracks.is_empty() && (want != self.now || time - self.started >= LENGTH) {
            // Der gewählte Titel läuft, bis jemand eine Münze einwirft
            stop_sound(&self.tracks[self.now]);
            self.now = want;
            self.started = time;
            self.play();
        }
        if let Some(s) = self.tracks.get(self.now) {
            set_sound_volume(s, if !self.on { 0.0 } else if paused { VOLUME * self.loud * 0.35 } else { VOLUME * self.loud });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motors_loop_without_a_click() {
        for (f, rough) in MOTORS {
            let s = motor(f, 0.0);
            assert!(s.iter().chain(&motor(f, rough)).all(|v| v.abs() < 1.6));
            // Der Übergang vom Ende zum Anfang springt nicht stärker als jede andere Zündung
            let jump = |a: f32, b: f32| (a - b).abs();
            let most = s.windows(2).map(|w| jump(w[0], w[1])).fold(0.0, f32::max);
            assert!(jump(s[s.len() - 1], s[0]) <= most + 0.01);
        }
    }

    #[test]
    fn effects_are_audible() {
        for kind in NOISES {
            let s = effect(kind);
            let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!((0.12..1.6).contains(&peak) && s.iter().all(|v| v.is_finite()), "{kind:?}: Spitze {peak}");
            assert_eq!(wav(&s).len(), 44 + s.len() * 2);
        }
    }
}
