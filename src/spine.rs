//! Schlängeln: Eine Welle läuft vom Kopf zum Schwanz durch den ganzen Körper.
//!
//! Der Vertex-Shader biegt die Modelle selbst (`bend` in `render.rs`), hier steht dieselbe Formel
//! für alles, was starr am gebogenen Körper sitzt: Kiefer, Köpfe, Ansätze von Fangarmen.

use crate::models::Item;
use macroquad::math::{Mat4, Vec4, vec3, vec4};

/// Körperteil mit Lage und Welle: Ausschlag am Schwanz, Phase, Krümmung in der Kurve, halbe Länge.
/// Die Modelle reichen entlang Z von `+halb` (Kopf) bis `-halb` (Schwanz). Halbe Länge 0: starr.
pub type Wavy = (Item, Mat4, Vec4);

pub fn wave(amp: f32, phase: f32, turn: f32, half: f32) -> Vec4 {
    vec4(amp, phase.rem_euclid(std::f32::consts::TAU), turn, half)
}

/// Seitlicher Ausschlag der Mittellinie bei `z`.
pub fn side(w: Vec4, z: f32) -> f32 {
    if w.w == 0.0 {
        return 0.0;
    }
    let t = z / w.w;
    let u = ((1.0 - t) * 0.5).clamp(0.0, 1.0);
    w.x * (0.10 + 0.90 * u * u) * (w.y - 5.0 * u).sin() + w.z * w.w * t * t
}

/// Hängt ein starres Teil bei `z` an den gebogenen Körper mit der Lage `m`.
pub fn joint(m: Mat4, w: Vec4, z: f32) -> Mat4 {
    let slope = (side(w, z + 0.01) - side(w, z - 0.01)) / 0.02;
    m * Mat4::from_translation(vec3(side(w, z), 0.0, z)) * Mat4::from_rotation_y(slope.atan())
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::Vec3;

    /// Die Welle läuft nach hinten und wird dort größer; der Kopf bleibt fast ruhig.
    #[test]
    fn the_wave_runs_backwards() {
        let most = |z: f32| (0..64).map(|k| side(wave(0.3, k as f32 * 0.1, 0.0, 1.0), z).abs()).fold(0.0, f32::max);
        assert!(most(1.0) < 0.04 && most(0.0) > most(0.9) && most(-1.0) > 0.28);
        // Wo der Ausschlag gerade am größten ist, wandert mit der Zeit zum Schwanz
        let crest = |p: f32| (0..100).map(|k| 0.4 - k as f32 * 0.01).max_by(|a, b| side(wave(0.3, p, 0.0, 1.0), *a).total_cmp(&side(wave(0.3, p, 0.0, 1.0), *b))).unwrap();
        assert!(crest(3.6) < crest(3.0) - 0.05, "{} {}", crest(3.0), crest(3.6));
        let w = wave(0.3, 1.0, 0.2, 1.4);
        assert!((joint(Mat4::IDENTITY, w, -0.7).transform_point3(Vec3::ZERO).x - side(w, -0.7)).abs() < 1e-4);
    }
}
