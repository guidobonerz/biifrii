//! Hintergrundmusik (Rocktitel, an Jukebox oder Walkman gewechselt) und berechnete Geräusche.

use crate::sports::Noise;
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};

/// Titel der Jukebox, in der Reihenfolge der Stücke
pub const TITLES: [&str; 7] = ["WELLENREITER", "VOLLGAS", "DONNERWETTER", "STAHLGEWITTER", "FRECHDACHS", "STAUBSTRASSE", "FINSTERWALD"];
const LENGTH: f64 = 60.0; // Sekunden je Titel
const VOLUME: f32 = 0.45;
/// Klavier im Kinderzimmer, Regen davor
const SAD: f32 = 0.60;
const RAIN: f32 = 0.30;

pub struct Music {
    effects: Vec<(Noise, Sound)>,
    /// Schleifen der Tiere mit ihrer jetzigen Lautstärke, 0: steht
    loops: Vec<(Sound, f32)>,
    motors: Vec<Sound>,
    running: bool,
    tracks: Vec<Sound>,
    now: usize,
    /// Beginn des laufenden Titels; `MIN`: keiner läuft
    started: f64,
    sad: Option<Sound>,
    rain: Option<Sound>,
    /// Klavier und Regen laufen, langsam eingeblendet (0..1)
    gloomy: bool,
    swell: f32,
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

const NOISES: [Noise; 23] = [Noise::Rush, Noise::Plosh, Noise::Squeak, Noise::Clang, Noise::Crack, Noise::Crash, Noise::Pop, Noise::Splat, Noise::Hiss, Noise::Saw, Noise::Rustle, Noise::Found, Noise::Door, Noise::Splash, Noise::Fizz, Noise::Whistle, Noise::Bang, Noise::Coin, Noise::Flute, Noise::Bleat, Noise::Cluck, Noise::Chirp, Noise::Croak];

/// Aufnahmen; von mehreren einer Art klingt jedes Mal eine andere.
const TAKES: [(Noise, &[u8]); 3] = [(Noise::Creak, include_bytes!("../assets/creak.wav")), (Noise::Moo, include_bytes!("../assets/moo1.wav")), (Noise::Moo, include_bytes!("../assets/moo2.wav"))];

/// Leise Schleifen: Biene, Hummel, Libelle, grasende Kuh
const LOOPS: [&[u8]; 4] = [include_bytes!("../assets/bee.wav"), include_bytes!("../assets/bumblebee.wav"), include_bytes!("../assets/dragonfly.wav"), include_bytes!("../assets/graze.wav")];
/// Lautstärke der Schleifen aus nächster Nähe
const NEAR: [f32; 4] = [0.26, 0.32, 0.30, 0.34];

/// Alle Geräusche als WAV samt Namen, für den Trailer.
pub fn sounds() -> Vec<(String, Vec<u8>)> {
    NOISES.iter().map(|n| (format!("{n:?}"), wav(&effect(*n)))).chain(TAKES.iter().enumerate().map(|(i, (n, b))| (format!("{n:?}{i}"), b.to_vec()))).collect()
}

/// Berechnet ein Geräusch aus Schwingungen und Rauschen.
fn effect(kind: Noise) -> Vec<f32> {
    use std::f32::consts::TAU;
    let long = match kind {
        Noise::Squeak => 0.26,
        Noise::Chirp => 0.45,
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
        Noise::Splash => 0.95,
        Noise::Plosh => 0.50,
        Noise::Rush => 2.40,
        Noise::Fizz => 1.50,
        Noise::Whistle => 1.20,
        Noise::Bang => 1.10,
        Noise::Coin => 0.70,
        Noise::Flute => 2.60,
        Noise::Bleat => 0.75,
        Noise::Cluck => 0.85,
        Noise::Croak => 0.62,
        // Kommen als Aufnahme, siehe `TAKES`
        Noise::Moo | Noise::FarMoo | Noise::Creak => 0.0,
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
                Noise::Moo | Noise::FarMoo | Noise::Creak => 0.0,
                Noise::Croak => {
                    // Zweimal knarren: schnelle Stöße auf einem tiefen Ton
                    let u = (t * 2.0).fract();
                    phase += (330.0 + 130.0 * u) / RATE as f32 * TAU;
                    let rasp = (0.5 + 0.5 * (s * 46.0 * TAU).sin()).powi(3);
                    (phase.sin() + 0.5 * (phase * 2.0).sin() + 0.3 * (phase * 3.0).sin()) * 0.34 * rasp * (u * 9.0).min(1.0) * ((1.0 - u) * 4.0).min(1.0)
                }
                Noise::Chirp => {
                    // Vier kurze, fallende Pfiffe
                    let u = (t * 4.0).fract();
                    phase += (6200.0 - 2600.0 * u) / RATE as f32 * TAU;
                    phase.sin() * 0.30 * (u * 12.0).min(1.0) * (1.0 - u).powi(3) * (1.0 - 0.6 * t)
                }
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
                Noise::Cluck => {
                    // Gok gok gok gaaak: drei kurze Laute, der letzte lang und hoch
                    let (u, f) = if t < 0.54 { ((t / 0.18).fract(), 390.0) } else { ((t - 0.54) / 0.46, 560.0) };
                    let last = t >= 0.54;
                    let env = (u * 14.0).min(1.0) * if last { (1.0 - u).powf(0.7) } else { (1.0 - u * 1.7).max(0.0) };
                    phase += f * (1.0 + 0.30 * (u * TAU * 0.5).sin()) / RATE as f32 * TAU;
                    let raw: f32 = (1..7).map(|n| (phase * n as f32).sin() / (1.0 + (n as f32 - 2.0).abs())).sum();
                    (raw * 0.26 + low(0.5) * 0.10) * env
                }
                Noise::Bang => {
                    // Tiefer Schlag, danach Knistern
                    let crackle = if crate::world::hash(k as i32 / 90, 4, 7).is_multiple_of(5) { white * 0.30 } else { 0.0 };
                    ((s * 58.0 * TAU).sin() * 0.8 * (-s * 9.0).exp() + low(0.20) * 2.2 * (-s * 8.0).exp() + crackle * (t * 5.0).min(1.0) * (1.0 - t)) * start
                }
                Noise::Rush => low(0.12) * 0.75 * (t * 2.6).min(1.0) * ((1.0 - t) * 2.6).min(1.0) * (0.85 + 0.15 * (s * 9.0).sin()),
                Noise::Splash | Noise::Plosh => {
                    // Schwillt weich an, sonst klingt es wie ein Schuss; dann perlen Tropfen und Blasen
                    let big = kind == Noise::Splash;
                    let rise = (s / if big { 0.07 } else { 0.05 }).min(1.0);
                    let rush = low(0.05 + 0.13 * (1.0 - t)) * if big { 2.0 } else { 0.9 } * rise * rise * (3.0 - 2.0 * rise) * (1.0 - t).powi(2);
                    let (slot, u) = ((s / 0.045) as i32, (s / 0.045).fract());
                    let f = 380.0 + 700.0 * crate::world::unit(crate::world::hash(slot, 3, 21));
                    // Eine Blase wird beim Aufsteigen höher
                    phase += f * (1.0 + 0.5 * u) / RATE as f32 * TAU;
                    rush + phase.sin() * (u * TAU * 0.5).sin().powi(2) * 0.16 * rise * (1.0 - t)
                }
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

/// Langsames Klavierstück in a-Moll, sechzehn Takte, nahtlos wiederholbar.
fn ballad() -> Vec<f32> {
    use std::f32::consts::TAU;
    /// Sekunden je Schlag
    const BEAT: f32 = 0.86;
    // Basston und Dreiklang je Takt
    const AM: [i32; 4] = [45, 52, 57, 60];
    const F: [i32; 4] = [41, 48, 53, 57];
    const C: [i32; 4] = [48, 55, 60, 64];
    const G: [i32; 4] = [43, 50, 55, 59];
    const DM: [i32; 4] = [38, 45, 53, 57];
    const E: [i32; 4] = [40, 47, 52, 56];
    const BARS: [[i32; 4]; 16] = [AM, F, C, G, AM, F, DM, E, F, C, DM, AM, F, DM, E, AM];
    // Melodie: Schlag im Stück, Ton
    const TUNE: [(f32, i32); 38] = [
        (0.0, 76), (3.0, 74), (4.0, 72), (7.0, 69), (8.0, 67), (10.0, 72), (11.0, 76), (12.0, 74),
        (16.0, 76), (18.0, 81), (20.0, 79), (21.0, 77), (22.0, 76), (23.0, 72), (24.0, 74), (26.0, 77), (27.0, 76), (28.0, 71),
        (32.0, 69), (33.0, 72), (34.0, 77), (36.0, 76), (39.0, 74), (40.0, 74), (41.0, 72), (42.0, 69), (44.0, 72),
        (48.0, 81), (50.0, 79), (51.0, 77), (52.0, 77), (53.0, 76), (54.0, 74), (56.0, 76), (58.0, 74), (59.0, 71), (60.0, 69), (62.0, 64),
    ];
    let n = (64.0 * BEAT * RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    // Ein Klavierton; was über das Ende hinausklingt, klingt am Anfang weiter
    let mut key = |beat: f32, note: i32, loud: f32, hold: f32| {
        let f = 440.0 * 2f32.powf((note - 69) as f32 / 12.0);
        let from = (beat * BEAT * RATE as f32) as usize;
        for k in 0..(hold * RATE as f32) as usize {
            let s = k as f32 / RATE as f32;
            let tone: f32 = (1..6).map(|p| {
                let p = p as f32;
                (s * f * p * (1.0 + 0.0004 * p * p) * TAU).sin() * (-s * (0.7 + 0.55 * p)).exp() / p.powf(1.7)
            }).sum();
            out[(from + k) % n] += tone * loud * (s * 180.0).min(1.0) * ((hold - s) * 5.0).min(1.0);
        }
    };
    for (i, bar) in BARS.iter().enumerate() {
        let b = i as f32 * 4.0;
        for (k, note) in [bar[0], bar[1], bar[2], bar[3], bar[2], bar[1], bar[2], bar[1]].into_iter().enumerate() {
            key(b + k as f32 * 0.5, note, if k == 0 { 0.20 } else { 0.085 }, if k == 0 { 3.4 } else { 2.0 });
        }
    }
    for (k, (beat, note)) in TUNE.into_iter().enumerate() {
        // Nicht ganz im Takt, wie jemand, der nachdenkt
        key(beat + 0.03 * (k % 3) as f32, note, 0.24, 3.2);
    }
    // Leerer Raum: ein paar leiser werdende Echos im Kreis
    let dry = out.clone();
    for (late, much) in [(0.043, 0.22), (0.097, 0.18), (0.171, 0.14), (0.263, 0.10), (0.389, 0.07)] {
        let d = (late * RATE as f32) as usize;
        for (k, s) in out.iter_mut().enumerate() {
            *s += dry[(k + n - d) % n] * much;
        }
    }
    out
}

/// Gleichmäßiger Regen mit einzelnen Tropfen am Blech, nahtlos wiederholbar.
fn drizzle() -> Vec<f32> {
    use std::f32::consts::TAU;
    let (n, blend) = (RATE as usize * 6, RATE as usize / 2);
    let mut soft = 0.0f32;
    let raw: Vec<f32> = (0..n + blend)
        .map(|k| {
            let white = (crate::world::hash(k as i32, 3, 7) & 0xffff) as f32 / 32768.0 - 1.0;
            soft += (white - soft) * 0.32;
            soft * 0.42
        })
        .collect();
    let mut out: Vec<f32> = (0..n)
        .map(|k| {
            // Der Überhang blendet in den Anfang über
            let t = (k as f32 / blend as f32).min(1.0);
            if k < blend { raw[k] * t.sqrt() + raw[n + k] * (1.0 - t).sqrt() } else { raw[k] }
        })
        .collect();
    for i in 0..34 {
        let h = crate::world::hash(i, 6, 7);
        let (from, f) = (crate::world::unit(h) * n as f32, 900.0 + 1500.0 * crate::world::unit(h >> 8));
        for k in 0..RATE as usize / 16 {
            let s = k as f32 / RATE as f32;
            out[(from as usize + k) % n] += (s * f * TAU).sin() * (-s * 90.0).exp() * 0.16 * (s * 900.0).min(1.0);
        }
    }
    out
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
        let (kind, loud) = match kind { Noise::FarMoo => (Noise::Moo, 0.18), Noise::Moo => (kind, 0.42), _ => (kind, 0.5) };
        let all: Vec<&Sound> = self.effects.iter().filter(|(k, _)| *k == kind).map(|(_, s)| s).collect();
        if !all.is_empty() {
            let k = (macroquad::time::get_time() * 10.0) as usize % all.len();
            play_sound(all[k], PlaySoundParams { looped: false, volume: loud * self.sound });
        }
    }

    /// Summen, Schwirren und Grasen ringsum; `near`: wie nah (0..1). Schwillt weich an und ab.
    pub fn nature(&mut self, near: [f32; 4], dt: f32) {
        for (k, (s, now)) in self.loops.iter_mut().enumerate() {
            let want = near[k] * NEAR[k] * self.sound;
            let was = *now;
            *now += (want - *now) * (5.0 * dt).min(1.0);
            if *now < 0.002 && want <= *now {
                *now = 0.0;
            }
            match (was > 0.0, *now > 0.0) {
                (false, true) => play_sound(s, PlaySoundParams { looped: true, volume: *now }),
                (true, true) => set_sound_volume(s, *now),
                (true, false) => stop_sound(s),
                _ => {}
            }
        }
    }

    pub async fn load(loud: f32, sound: f32) -> Self {
        let mut tracks = Vec::new();
        let songs: [&[u8]; TITLES.len()] = [
            include_bytes!("../assets/surf.ogg"),
            include_bytes!("../assets/rock1.ogg"),
            include_bytes!("../assets/rock2.ogg"),
            include_bytes!("../assets/metal.ogg"),
            include_bytes!("../assets/punk.ogg"),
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
        for (kind, bytes) in NOISES.into_iter().map(|n| (n, wav(&effect(n)))).chain(TAKES.map(|(n, b)| (n, b.to_vec()))) {
            match load_sound_from_bytes(&bytes).await {
                Ok(s) => effects.push((kind, s)),
                Err(e) => eprintln!("Geräusch {kind:?} nicht ladbar: {e}"),
            }
        }
        let mut loops = Vec::new();
        for bytes in LOOPS {
            match load_sound_from_bytes(bytes).await {
                Ok(s) => loops.push((s, 0.0)),
                Err(e) => eprintln!("Schleife nicht ladbar: {e}"),
            }
        }
        let mut motors = Vec::new();
        for (f, rough) in MOTORS {
            match load_sound_from_bytes(&wav(&motor(f, rough))).await {
                Ok(s) => motors.push(s),
                Err(e) => eprintln!("Motor nicht ladbar: {e}"),
            }
        }
        let mut extra = [None, None];
        for (slot, samples) in extra.iter_mut().zip([ballad(), drizzle()]) {
            match load_sound_from_bytes(&wav(&samples)).await {
                Ok(s) => *slot = Some(s),
                Err(e) => eprintln!("Klavier oder Regen nicht ladbar: {e}"),
            }
        }
        let [sad, rain] = extra;
        // Was zuerst spielt, entscheidet der erste Aufruf von `update`
        Music { effects, loops, motors, running: false, tracks, now: 0, started: f64::MIN, sad, rain, gloomy: false, swell: 0.0, on: true, loud, sound }
    }

    fn play(&self) {
        if let Some(s) = self.tracks.get(self.now) {
            play_sound(s, PlaySoundParams { looped: false, volume: if self.on { VOLUME * self.loud } else { 0.0 } });
        }
    }

    /// Trauriges Klavier und Regen, solange `gloomy` gilt; die Jukebox schweigt dann.
    fn mope(&mut self, dt: f32, paused: bool) {
        self.swell = (self.swell + dt * 0.6).min(1.0);
        let quiet = if paused { 0.35 } else { 1.0 };
        let music = if self.on { SAD * self.loud * self.swell * quiet } else { 0.0 };
        for (s, volume) in [(&self.sad, music), (&self.rain, RAIN * self.sound * self.swell * quiet)] {
            if let Some(s) = s {
                if self.gloomy { set_sound_volume(s, volume) } else { play_sound(s, PlaySoundParams { looped: true, volume }) }
            }
        }
        self.gloomy = true;
    }

    /// Einmal pro Bild: Titel (`song` zählt an der Jukebox hoch) und Lautstärke (in der Pause leiser).
    pub fn update(&mut self, time: f64, dt: f32, song: usize, toggle: bool, paused: bool, gloomy: bool) {
        self.on ^= toggle;
        if gloomy {
            if self.started != f64::MIN {
                stop_sound(&self.tracks[self.now]);
                self.started = f64::MIN;
            }
            self.mope(dt, paused);
            return;
        }
        if std::mem::take(&mut self.gloomy) {
            self.sad.iter().chain(&self.rain).for_each(stop_sound);
            self.swell = 0.0;
        }
        let want = song % self.tracks.len().max(1);
        // Wer ein neues Lied wählt, will es auch hören
        self.on |= want != self.now && self.started != f64::MIN;
        if !self.tracks.is_empty() && (want != self.now || time - self.started >= LENGTH) {
            // Der gewählte Titel läuft, bis jemand einen anderen wählt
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

    /// Klavier und Regen übersteuern nicht und laufen ohne Knacks von vorn los.
    #[test]
    fn piano_and_rain_loop() {
        for (name, s, long) in [("Klavier", ballad(), 50.0), ("Regen", drizzle(), 5.0)] {
            assert!(s.len() as f32 / RATE as f32 > long);
            let peak = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!((0.25..1.3).contains(&peak), "{name}: Spitze {peak}");
            let most = s.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f32::max);
            assert!((s[s.len() - 1] - s[0]).abs() <= most, "{name}: Knacks am Ende");
        }
    }

    /// Platschen darf nicht knallen: Es schwillt an, statt sofort voll da zu sein.
    #[test]
    fn splashes_are_soft() {
        for kind in [Noise::Splash, Noise::Plosh] {
            let s = effect(kind);
            let peak = |s: &[f32]| s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            let (first, all) = (peak(&s[..RATE as usize / 100]), peak(&s));
            println!("{kind:?}: erste 10 ms {first:.3}, Spitze {all:.3}");
            assert!(first < all * 0.2 && all < 0.95, "{kind:?} knallt: {first} von {all}");
        }
        assert!(peak_of(Noise::Plosh) < peak_of(Noise::Splash));
    }

    fn peak_of(kind: Noise) -> f32 {
        effect(kind).iter().fold(0.0f32, |a, v| a.max(v.abs()))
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

    /// Die Aufnahmen sind einkanalige WAV-Dateien mit unserer Abtastrate, die Schleifen ohne Knacken an der Naht.
    #[test]
    fn recordings_are_sound() {
        for b in TAKES.iter().map(|t| t.1).chain(LOOPS) {
            assert!(&b[..4] == b"RIFF" && b[22..24] == [1, 0] && b[24..28] == RATE.to_le_bytes());
        }
        for b in LOOPS {
            let v: Vec<f32> = b[44..].chunks_exact(2).map(|q| i16::from_le_bytes([q[0], q[1]]) as f32 / 32768.0).collect();
            let peak = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(peak > 0.05 && (v[0] - v[v.len() - 1]).abs() < 0.12, "Naht {} {}", v[0], v[v.len() - 1]);
        }
    }
}
