//! Dreidimensionale Körper für Pflanzen, Felsen und Steine, vollständig berechnet.
//! Maße in Metern, Fußpunkt im Ursprung. Die Pixelstruktur entsteht im Shader.

use crate::relics::{BRIDGE_HALF, Bridge, Wall, Wreck};
use crate::world::{Chunk, Prop, PropKind, hash, unit};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PropVert {
    pub pos: Vec3,
    pub normal: Vec3,
    pub color: Vec3,
    /// Unruhe der Oberfläche: 0 glatt, 1 Laub, ab 2 Rinde.
    /// Negativ: So weit schwingt die Stelle in der Strömung mit.
    pub rough: f32,
}

#[derive(Default, Clone)]
pub struct Model {
    pub v: Vec<PropVert>,
    pub i: Vec<u32>,
}

const GREEN: Vec3 = vec3(0.27, 0.56, 0.24);
const AUTUMN: Vec3 = vec3(0.82, 0.44, 0.17);
const PINE: Vec3 = vec3(0.16, 0.40, 0.29);
const BARK: Vec3 = vec3(0.43, 0.28, 0.19);
const STEM: Vec3 = vec3(0.24, 0.52, 0.22);
const ROCK: Vec3 = vec3(0.54, 0.55, 0.60);
/// Apfel, Birne, Pflaume
const FRUIT: [Vec3; 3] = [vec3(0.90, 0.16, 0.14), vec3(0.94, 0.84, 0.22), vec3(0.46, 0.20, 0.62)];
const MIRE: Vec3 = vec3(0.34, 0.21, 0.13);

fn rnd(a: i32, b: i32, s: u32) -> f32 {
    unit(hash(a, b, s))
}

impl Model {
    pub fn vert(&mut self, pos: Vec3, normal: Vec3, color: Vec3, rough: f32) -> u32 {
        self.v.push(PropVert { pos, normal: normal.normalize_or(Vec3::Y), color, rough });
        self.v.len() as u32 - 1
    }

    #[allow(clippy::too_many_arguments)]
    /// Unregelmäßige Kugel. `flat`: kantige Flächen wie bei Felsen.
    pub fn blob(&mut self, at: Vec3, r: Vec3, wild: f32, fine: u32, flat: bool, color: Vec3, rough: f32, seed: i32) {
        let (pts, tris) = sphere(fine);
        let lump = |p: Vec3| {
            let q = (p * 50.0).round();
            1.0 + wild * (rnd(q.x as i32 + 97 * q.y as i32, q.z as i32, seed as u32) * 2.0 - 1.0)
        };
        let ps: Vec<Vec3> = pts.iter().map(|p| at + *p * lump(*p) * r).collect();
        if flat {
            for t in &tris {
                let [a, b, c] = t.map(|k| ps[k as usize]);
                let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
                let n = if n.dot((a + b + c) / 3.0 - at) < 0.0 { -n } else { n };
                let k = [a, b, c].map(|p| self.vert(p, n, color, rough));
                self.i.extend(k);
            }
        } else {
            let base = self.v.len() as u32;
            for (p, q) in pts.iter().zip(&ps) {
                self.vert(*q, *p / r, color, rough);
            }
            self.i.extend(tris.iter().flatten().map(|k| base + k));
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Stab mit `n` Seiten von `a` nach `b`, Radien `ra` und `rb`, oben geschlossen.
    pub fn rod(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, n: u32, color: Vec3, rough: f32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let u = axis.any_orthonormal_vector();
        let w = axis.cross(u);
        let base = self.v.len() as u32;
        for k in 0..n {
            let d = Vec2::from_angle(k as f32 / n as f32 * TAU);
            let d = u * d.x + w * d.y;
            self.vert(a + d * ra, d, color, rough);
            self.vert(b + d * rb, d, color, rough);
        }
        for k in 0..n {
            let (p, q) = (base + k * 2, base + (k + 1) % n * 2);
            self.i.extend([p, p + 1, q, q, p + 1, q + 1]);
        }
        if rb > 0.02 {
            self.disc(b, axis, rb, n, color, rough);
        }
    }

    pub fn disc(&mut self, at: Vec3, n: Vec3, r: f32, sides: u32, color: Vec3, rough: f32) {
        let u = n.any_orthonormal_vector();
        let w = n.cross(u);
        let mid = self.vert(at, n, color, rough);
        for k in 0..sides {
            let d = Vec2::from_angle(k as f32 / sides as f32 * TAU) * r;
            self.vert(at + u * d.x + w * d.y, n, color, rough);
        }
        for k in 0..sides {
            self.i.extend([mid, mid + 1 + k, mid + 1 + (k + 1) % sides]);
        }
    }

    /// Doppelpyramide mit den Halbachsen x, y, z.
    pub fn gem(&mut self, at: Vec3, x: Vec3, y: Vec3, z: Vec3, color: Vec3) {
        let k = [x, z, -x, -z, y, -y].map(|d| self.vert(at + d, d.normalize_or(Vec3::Y) + y.normalize_or(Vec3::Y) * 0.6, color, 0.1));
        for s in 0..4 {
            self.i.extend([k[s], k[(s + 1) % 4], k[4], k[s], k[(s + 1) % 4], k[5]]);
        }
    }

    /// Quader mit den halben Kantenlängen `r`.
    pub fn cuboid(&mut self, at: Vec3, r: Vec3, color: Vec3) {
        self.block(at, Vec3::X * r.x, Vec3::Y * r.y, Vec3::Z * r.z, color);
    }

    /// Block mit beliebigen Halbachsen.
    pub fn block(&mut self, at: Vec3, x: Vec3, y: Vec3, z: Vec3, color: Vec3) {
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in [1.0, -1.0] {
                let out = u.cross(v).normalize_or(n) * u.cross(v).dot(n).signum() * s;
                let k = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| self.vert(at + n * s + u * a + v * b, out, color, 0.25));
                self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
            }
        }
    }

    fn trunk(&mut self, h: f32, r: f32) {
        self.rod(vec3(0.0, -0.3, 0.0), vec3(0.0, 0.25, 0.0), r * 1.9, r * 1.15, 8, BARK, 2.5);
        self.rod(vec3(0.0, 0.25, 0.0), vec3(0.0, h, 0.0), r * 1.15, r * 0.75, 8, BARK, 2.5);
    }

    pub fn append(&mut self, o: &Model, m: Mat4) {
        let base = self.v.len() as u32;
        self.v.extend(o.v.iter().map(|p| PropVert { pos: m.transform_point3(p.pos), normal: m.transform_vector3(p.normal).normalize_or(Vec3::Y), ..*p }));
        self.i.extend(o.i.iter().map(|k| base + k));
    }
}

/// Kugel aus einem mehrfach unterteilten Ikosaeder.
fn sphere(fine: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let g = (1.0 + 5.0f32.sqrt()) / 2.0;
    let mut p: Vec<Vec3> = [
        (-1.0, g, 0.0), (1.0, g, 0.0), (-1.0, -g, 0.0), (1.0, -g, 0.0), (0.0, -1.0, g), (0.0, 1.0, g),
        (0.0, -1.0, -g), (0.0, 1.0, -g), (g, 0.0, -1.0), (g, 0.0, 1.0), (-g, 0.0, -1.0), (-g, 0.0, 1.0),
    ]
    .map(|(x, y, z)| vec3(x, y, z).normalize())
    .to_vec();
    let mut t: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    for _ in 0..fine {
        let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
        let mut half = |a: u32, b: u32| {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                p.push(((p[a as usize] + p[b as usize]) / 2.0).normalize());
                p.len() as u32 - 1
            })
        };
        t = t
            .iter()
            .flat_map(|&[a, b, c]| {
                let (x, y, z) = (half(a, b), half(b, c), half(c, a));
                [[a, x, z], [x, b, y], [z, y, c], [x, y, z]]
            })
            .collect();
    }
    (p, t)
}

fn build(kind: PropKind, v: i32, fine: u32) -> Model {
    let mut m = Model::default();
    match kind {
        PropKind::Tree | PropKind::Fruit | PropKind::Autumn => {
            let col = if kind == PropKind::Autumn { AUTUMN } else { GREEN };
            let h = 1.9 + v as f32 * 0.25;
            let r = 1.1 + v as f32 * 0.07;
            m.trunk(h + 0.3, 0.17);
            for k in 0..3 {
                // Drei Laubballen rundum, einer obendrauf
                let d = Vec2::from_angle(k as f32 * TAU / 3.0 + v as f32) * r * 0.62;
                let y = h + 0.15 + k as f32 * 0.16;
                m.rod(vec3(0.0, h - 0.6, 0.0), vec3(d.x, y, d.y), 0.09, 0.05, 5, BARK, 2.5);
                m.blob(vec3(d.x, y, d.y), vec3(1.0, 0.86, 1.0) * r * 0.76, 0.10, fine, false, col, 1.0, v * 7 + k);
            }
            m.blob(vec3(0.0, h + r * 0.95, 0.0), vec3(1.0, 0.88, 1.0) * r * 0.88, 0.10, fine, false, col * 1.05, 1.0, v * 7 + 5);
            if kind == PropKind::Fruit {
                // Äpfel, Birnen oder Pflaumen rundum in der Krone
                for k in 0..21 {
                    let d = Vec2::from_angle(k as f32 * 2.4 + v as f32);
                    let up = rnd(k, v, 41);
                    let q = vec3(d.x, 0.0, d.y) * r * (1.38 - 0.62 * up) + Vec3::Y * (h - 0.35 + up * r * 1.5);
                    let s = Vec3::splat(0.125) * if v == 2 { vec3(0.85, 1.1, 0.85) } else if v == 1 { vec3(0.9, 1.25, 0.9) } else { Vec3::ONE };
                    m.blob(q, s, 0.0, 1, false, FRUIT[v as usize % 3], 0.1, k);
                }
            }
        }
        PropKind::Pine => {
            m.trunk(1.2, 0.15);
            for k in 0..4 + v % 2 {
                let (y, r) = (0.6 + k as f32 * 0.8, 1.4 - k as f32 * 0.24);
                const N: u32 = 16;
                let top = m.vert(vec3(0.0, y + 1.3, 0.0), Vec3::Y, PINE * 1.12, 0.8);
                let under = m.vert(vec3(0.0, y + 0.3, 0.0), -Vec3::Y, PINE * 0.6, 0.8);
                for s in 0..N {
                    // Zacken wie einzelne Äste
                    let out = s % 2 == 0;
                    let j = rnd(s as i32, k * 9 + v, 3);
                    let d = Vec2::from_angle((s as f32 + k as f32 * 0.7) / N as f32 * TAU) * r * if out { 0.94 + 0.12 * j } else { 0.72 };
                    m.vert(vec3(d.x, y + if out { -0.08 } else { 0.14 }, d.y), vec3(d.x, r * 0.75, d.y), PINE, 0.8);
                }
                for s in 0..N {
                    let (a, b) = (top + 2 + s, top + 2 + (s + 1) % N);
                    m.i.extend([top, a, b, under, a, b]);
                }
            }
        }
        PropKind::Bush => {
            for (k, (x, y, z, r)) in [(-0.42, 0.30, 0.10, 0.50), (0.42, 0.34, -0.12, 0.56), (0.02, 0.50, 0.22, 0.52), (0.05, 0.36, -0.36, 0.46)].into_iter().enumerate() {
                m.blob(vec3(x, y, z), vec3(r, r * 0.85, r), 0.12, fine.min(1), false, GREEN * 0.95, 1.0, v * 5 + k as i32);
                if v % 2 == 0 {
                    for q in 0..4 {
                        let a = rnd(q, k as i32, 21) * TAU;
                        let up = 0.15 + 0.7 * rnd(q, k as i32, 22);
                        let d = vec3(a.cos() * (1.0 - up * up).sqrt(), up, a.sin() * (1.0 - up * up).sqrt());
                        m.gem(vec3(x, y, z) + d * r * vec3(1.02, 0.87, 1.02), Vec3::X * 0.06, Vec3::Y * 0.06, Vec3::Z * 0.06, vec3(0.86, 0.22, 0.26));
                    }
                }
            }
        }
        PropKind::Flower => {
            const PETAL: [Vec3; 4] = [vec3(0.88, 0.28, 0.38), vec3(0.92, 0.70, 0.20), vec3(0.82, 0.83, 0.90), vec3(0.58, 0.40, 0.82)];
            for k in 0..3 {
                let a = k as f32 * 2.2 + v as f32;
                let foot = vec3(a.cos() * 0.34, 0.0, a.sin() * 0.34);
                let h = 0.42 + ((v + k * 3) % 5) as f32 * 0.07;
                let head = bloom(v as u32, k as i32);
                m.rod(foot - Vec3::Y * 0.2, head, 0.022, 0.018, 4, STEM, 0.2);
                // Blatt am Stiel
                let leaf = vec3(a.sin(), 0.5, a.cos()).normalize() * 0.09;
                m.gem(foot + Vec3::Y * h * 0.4 + leaf, leaf, Vec3::Y * 0.015, leaf.cross(Vec3::Y).normalize() * 0.035, STEM);
                let col = PETAL[((v + k / 2) % 4) as usize];
                // Blüte leicht geneigt, fünf Blütenblätter mit Dicke
                let tip = Quat::from_rotation_y(a) * Quat::from_rotation_x(0.45);
                for q in 0..5 {
                    let d = tip * (Quat::from_rotation_y(q as f32 / 5.0 * TAU) * vec3(0.0, 0.25, 1.0).normalize());
                    let side = d.cross(tip * Vec3::Y).normalize();
                    m.gem(head + d * 0.13, d * 0.115, side.cross(d) * 0.026, side * 0.078, col);
                }
                m.gem(head + tip * Vec3::Y * 0.03, tip * Vec3::X * 0.065, tip * Vec3::Y * 0.05, tip * Vec3::Z * 0.065, vec3(0.99, 0.80, 0.25));
            }
        }
        PropKind::Grass => {
            const TONES: [Vec3; 3] = [vec3(0.48, 0.74, 0.28), vec3(0.36, 0.64, 0.25), vec3(0.27, 0.52, 0.23)];
            for k in 0..13 {
                let a = rnd(k, v, 5) * TAU;
                let r = 0.52 * rnd(k, v, 6).sqrt();
                let foot = vec3(a.cos() * r, -0.12, a.sin() * r);
                let h = 0.28 + 0.40 * rnd(k, v, 2);
                let lean = Vec2::from_angle(rnd(k, v, 3) * TAU) * h * 0.38;
                m.rod(foot, foot + vec3(lean.x, h + 0.12, lean.y), 0.036, 0.004, 3, TONES[k as usize % 3], 0.1);
            }
        }
        PropKind::Rock => {
            let r = 0.52 + v as f32 * 0.11;
            m.blob(vec3(0.0, r * 0.22, 0.0), vec3(r * 1.15, r * 0.78, r * 0.95), 0.14, 1, true, ROCK, 0.35, v + 3);
            m.blob(vec3(r * 0.95, r * 0.05, r * 0.35), vec3(0.42, 0.34, 0.38) * r, 0.14, 0, true, ROCK * 0.94, 0.35, v + 9);
        }
        PropKind::Stump => {
            m.rod(vec3(0.0, -0.3, 0.0), vec3(0.0, 0.12, 0.0), 0.44, 0.31, 9, BARK, 2.5);
            m.rod(vec3(0.0, 0.12, 0.0), vec3(0.0, 0.46, 0.0), 0.31, 0.28, 9, BARK, 2.5);
            // Jahresringe auf der Schnittfläche
            for (k, c) in [vec3(0.84, 0.66, 0.43), vec3(0.68, 0.49, 0.30), vec3(0.86, 0.70, 0.47), vec3(0.66, 0.46, 0.28)].into_iter().enumerate() {
                m.disc(vec3(0.0, 0.465 + k as f32 * 0.004, 0.0), Vec3::Y, 0.25 - k as f32 * 0.065, 9, c, 0.1);
            }
        }
        PropKind::Reed => {
            for k in 0..6 {
                let a = k as f32 * 1.7 + v as f32;
                let foot = vec3(a.cos() * 0.34, -0.5, a.sin() * 0.34) * vec3(1.0 + rnd(k, v, 7) * 0.6, 1.0, 1.0);
                let h = 1.2 + rnd(k, v, 8) * 0.7;
                let top = foot + vec3(a.cos() * 0.16, h + 0.5, a.sin() * 0.16);
                m.rod(foot, top, 0.028, 0.02, 4, if k % 2 == 0 { STEM } else { vec3(0.41, 0.62, 0.30) }, 0.2);
                let d = (top - foot).normalize();
                m.rod(top - d * 0.04, top + d * 0.32, 0.062, 0.055, 6, vec3(0.46, 0.29, 0.18), 0.4);
                m.rod(top + d * 0.32, top + d * 0.44, 0.012, 0.004, 3, STEM, 0.1);
            }
        }
        PropKind::Lily => {
            const PADS: [Vec3; 3] = [vec3(0.26, 0.58, 0.28), vec3(0.34, 0.66, 0.30), vec3(0.22, 0.50, 0.30)];
            const PETAL: [Vec3; 3] = [vec3(0.98, 0.72, 0.84), vec3(0.98, 0.96, 0.94), vec3(0.99, 0.88, 0.45)];
            let root = vec3(0.0, -2.6, 0.0);
            for k in 0..6 {
                let a = k as f32 * 2.4 + v as f32;
                let r = 0.26 + 0.17 * rnd(k, v, 31);
                let at = vec3(a.cos(), 0.0, a.sin()) * (0.16 + 0.17 * k as f32) + Vec3::Y * (0.10 + 0.012 * (k % 3) as f32);
                pad(&mut m, at, r, rnd(k, v, 32) * TAU, PADS[k as usize % 3]);
                if k % 2 == 0 {
                    m.rod(root, at - Vec3::Y * 0.02, 0.012, 0.012, 3, STEM, 0.1);
                }
            }
            for k in 0..1 + v % 2 {
                let head = vec3(0.10 - 0.62 * k as f32, 0.15, 0.30 - 0.75 * k as f32);
                for (ring, (n, up, l)) in [(8, 0.35, 0.17), (6, 1.1, 0.13)].into_iter().enumerate() {
                    for q in 0..n {
                        let a = (q as f32 + 0.5 * ring as f32) / n as f32 * TAU;
                        let d = vec3(a.cos(), up, a.sin()).normalize();
                        let side = d.cross(Vec3::Y).normalize();
                        m.gem(head + d * l, d * l, side.cross(d) * 0.022, side * 0.055, PETAL[v as usize % 3] * if ring == 0 { 0.92 } else { 1.0 });
                    }
                }
                m.gem(head + Vec3::Y * 0.09, Vec3::X * 0.05, Vec3::Y * 0.05, Vec3::Z * 0.05, vec3(0.98, 0.76, 0.18));
            }
        }
        PropKind::Weed => {
            // Büschel aus langen Halmen
            const TONES: [Vec3; 3] = [vec3(0.30, 0.66, 0.34), vec3(0.42, 0.72, 0.30), vec3(0.66, 0.34, 0.36)];
            for k in 0..9 {
                let a = rnd(k, v, 33) * TAU;
                let foot = vec3(a.cos(), 0.0, a.sin()) * 0.34 * rnd(k, v, 34).sqrt() - Vec3::Y * 0.12;
                let h = 0.45 + 0.45 * rnd(k, v, 35);
                let lean = vec3(a.cos(), 0.0, a.sin()) * 0.16;
                let (mid, top) = (foot + lean * 0.4 + Vec3::Y * h * 0.6, foot + lean * 1.6 + Vec3::Y * (h + 0.12));
                let c = TONES[if v == 2 { 2 } else { k as usize % 2 }];
                m.rod(foot, mid, 0.030, 0.034, 3, c * 0.85, 0.1);
                m.rod(mid, top, 0.034, 0.004, 3, c, 0.1);
            }
            sway(&mut m);
        }
        PropKind::Pebbles => {
            // Rund geschliffene Kiesel in verschiedenen Farben
            const TONES: [Vec3; 5] = [vec3(0.60, 0.58, 0.56), vec3(0.44, 0.46, 0.50), vec3(0.72, 0.62, 0.48), vec3(0.56, 0.42, 0.36), vec3(0.80, 0.78, 0.74)];
            for k in 0..8 {
                let a = k as f32 * 2.4 + v as f32;
                let d = vec3(a.cos(), 0.0, a.sin()) * 0.17 * (k as f32).sqrt();
                let r = 0.09 + 0.11 * rnd(k, v, 37);
                m.blob(d + Vec3::Y * (r * 0.35 - 0.02), vec3(r * 1.2, r * 0.75, r), 0.08, 1, false, TONES[(k + v) as usize % 5], 0.3, k + v * 11);
            }
            // Ein größerer steckt halb im Sand
            m.blob(vec3(0.05, 0.04, 0.02), vec3(0.24, 0.20, 0.20), 0.12, 1, true, TONES[v as usize], 0.35, v + 40);
        }
        PropKind::Boulder => {
            // Grauer Fels, Sandstein und ein bemooster Brocken
            let c = [vec3(0.50, 0.50, 0.53), vec3(0.66, 0.54, 0.40), vec3(0.42, 0.43, 0.42)][v as usize];
            m.blob(vec3(0.0, 0.24, 0.0), vec3(0.72, 0.62, 0.62), 0.16, 1, true, c, 0.4, v + 50);
            m.blob(vec3(0.58, 0.08, 0.24), vec3(0.34, 0.30, 0.32), 0.14, 1, true, c * 0.92, 0.4, v + 60);
            m.blob(vec3(-0.44, 0.05, -0.42), vec3(0.28, 0.24, 0.30), 0.14, 1, true, c * 1.08, 0.4, v + 70);
            if v == 2 {
                m.blob(vec3(-0.04, 0.58, 0.02), vec3(0.50, 0.26, 0.44), 0.18, 1, true, vec3(0.24, 0.44, 0.24), 0.6, 80);
            }
        }
        PropKind::Kelp => {
            // Hohe Ranken mit Blättern nach beiden Seiten
            for k in 0..4 {
                let a = k as f32 * 1.9 + v as f32;
                let foot = vec3(a.cos(), 0.0, a.sin()) * 0.30 - Vec3::Y * 0.1;
                let h = 1.35 + 0.65 * rnd(k, v, 36);
                let at = |t: f32| foot + vec3((t * 5.0 + a).sin() * 0.10, h * t, (t * 4.0 + a).cos() * 0.10);
                let c = [vec3(0.22, 0.54, 0.30), vec3(0.36, 0.58, 0.24)][k as usize % 2];
                for s in 0..6 {
                    let (p, q) = (at(s as f32 / 6.0), at((s + 1) as f32 / 6.0));
                    m.rod(p, q, 0.022, 0.018, 3, c * 0.8, 0.1);
                    for side in [-1.0, 1.0] {
                        let b = a + s as f32 * 1.3;
                        let d = vec3(b.cos() * side, 0.55, b.sin() * side).normalize();
                        let l = 0.17 - 0.012 * s as f32;
                        let w = d.cross(Vec3::Y).normalize();
                        m.gem(q + d * l, d * l, w.cross(d) * 0.012, w * 0.05, c);
                    }
                }
            }
            sway(&mut m);
        }
        PropKind::Gone => {}
    }
    m
}

/// Seerosenblatt mit Kerbe, oben und unten geschlossen.
fn pad(m: &mut Model, at: Vec3, r: f32, turn: f32, color: Vec3) {
    const N: u32 = 11;
    for (up, tone) in [(Vec3::Y, 1.0), (-Vec3::Y, 0.6)] {
        let mid = m.vert(at + up * 0.004, up, color * tone * 1.1, 0.3);
        for s in 0..=N {
            let d = Vec2::from_angle(turn + 0.25 + (TAU - 0.5) * s as f32 / N as f32) * r;
            m.vert(at + vec3(d.x, 0.0, d.y) + up * 0.004, up, color * tone, 0.3);
            if s < N {
                m.i.extend([mid, mid + 1 + s, mid + 2 + s]);
            }
        }
    }
}

/// Je höher über der Wurzel, desto weiter schwingt es mit.
fn sway(m: &mut Model) {
    for q in &mut m.v {
        q.rough = -0.09 * q.pos.y.max(0.0).powf(1.3);
    }
}

/// Einzelne Gegenstände. Werkzeuge: Griff im Ursprung, Stiel nach +Y, Schlagrichtung +Z.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Hole,
    Coin,
    Hand,
    Drink,
    WingArm,
    Goggles,
    Chute,
    Perch,
    Carp,
    Roast,
    Harpoon,
    Arrow,
    Rod,
    Float,
    Log,
    Stick,
    Grate,
    Ring,
    Jukebox,
    Spade,
    Axe,
    Putter,
    Driver,
    Pebble,
    Bloom,
    Duck,
    Hammer,
    Bat,
    Saw,
    Can,
    Gun,
    Brick,
    Plank,
    Buggy,
    Wheel,
    Boat,
    Gate,
    Remote,
    Rockets,
    Match,
    Ski,
    Pole,
    Sled,
    Chair,
    Bobble,
    Knife,
    Machete,
    Bow,
    BowDrawn,
    Shaft,
    Target,
    Flute,
    Salt,
    Goat,
    GoatHead,
    GoatLeg,
    Cow,
    CowBrown,
    CowHead,
    CowHeadBrown,
    CowLeg,
    Mudball,
    Picker,
    Apple,
    Fork,
    Band,
    Sling,
    SlingDrawn,
    Tin,
    TinBlue,
    Pat,
    Banger,
    Beam,
    Grip,
    CowHind,
    Balloon,
    ShroomGreen,
    ShroomBrown,
    ShroomFly,
    ShroomBit,
    Nose,
    Eyes,
    DragonBody,
    DragonHead,
    DragonTail,
    DragonWing,
    DragonLeg,
    /// Zopf mit Schleife, Rock
    Pigtail,
    Skirt,
    /// Aus `fun`
    Nut,
    Nuts,
    Icicle,
    Cord,
    Chisel,
    Mallet,
    Squirrel,
    Finch,
    FinchWing,
    StatueSquirrel,
    StatueDuck,
    StatueCow,
    StatueDragon,
    Block,
    /// Aus `park`
    Bed,
    Football,
    Rope,
    Chute2,
    IceHole,
    Skate,
    WingHand,
    Bird,
    BirdTail,
    BirdArm,
    BirdHand,
    Hoop,
    HoopNext,
    Raft,
    Paddle,
    RiverRock,
    Foam,
    /// Kuhbeine unter dem Gelenk
    CowShin,
    CowHindShin,
    Walkman,
    /// Wellenkamm der Stromschnellen
    Wave,
    /// Aus `mine`
    Fall,
    Dwarf,
    DwarfGreen,
    DwarfPick,
    DwarfHand,
    DwarfArm,
    DwarfFist,
    Olm,
    OlmTail,
    /// Aus `vine`
    Cone,
    ConePink,
    ConeBrown,
    Beans,
    Pot,
    Mound,
    VineStem,
    VineLeaf,
    VinePad,
    RugStrip,
    RugGold,
    RugEnd,
    RugFringe,
    /// Aus `mountain`
    GateRed,
    GateBlue,
    GateGreen,
    /// Aus `minigolf`
    Mill,
    /// Aus `milk`
    Pail,
    Stool,
    Milk,
    Squirt,
    /// Aus `cherry`
    Cherry,
    Pit,
    Bowl,
    /// Aus `plug`
    Plug,
    Drain,
    Swirl,
    /// Aus `rope` und `geode`
    Coil,
    Ruby,
    Sapphire,
    Emerald,
    Amethyst,
    /// Aus `mummy`
    MummyTrunk,
    MummyHead,
    MummyLimb,
    Bandage,
    Ribs,
    Skull,
    BoneLimb,
    Tomb,
    TombLid,
    /// Aus `regatta`, `surf` und `rodeo`
    BuoyRed,
    BuoyGreen,
    Bunting,
    BuntingNext,
    BuntingDone,
    GateArrow,
    SurfWave,
    Surfboard,
    SurfCrate,
    SurfRing,
    SurfLog,
    Bull,
    /// Aus `hen`
    Hen,
    HenBrown,
    HenHead,
    HenHeadBrown,
    HenWing,
    HenWingBrown,
    HenLeg,
    Chick,
    Nest,
    Egg,
    Kettle,
    /// Aus `office`
    ShirtWhite,
    ShirtBlue,
    Blazer,
    SleeveWhite,
    SleeveBlue,
    SleeveDark,
    Trouser,
    Shoe,
    Palm,
    HeadBald,
    HeadParted,
    HeadGrey,
    HeadBun,
    SwivelChair,
    Form,
    Forms,
    BinderBlue,
    BinderRed,
    BinderGreen,
    BinderPile,
    Cable,
    MainsPlug,
    Keyboard,
    DeskNeat,
    DeskMess,
    /// Aus `castle`
    SandBase,
    SandTower,
    SandWall,
    SandGate,
    SandTier,
    SandShell,
    SandHead,
    SandFoot,
    SandShells,
    SandFlag,
    SandHeap,
    /// Aus `wild`
    Rabbit,
    RabbitGrey,
    RabbitHead,
    RabbitHeadGrey,
    RabbitLeg,
    RabbitLegGrey,
    Deer,
    DeerHead,
    DeerBuck,
    DeerLeg,
    Hoof,
    Shark,
    SharkJaw,
    Croc,
    CrocHead,
    CrocJaw,
    /// Aus `bait`
    Flake,
    FeedTin,
    Net,
    NetFull,
    /// Aus `booth` und `sub`
    MuskHead,
    MuskBody,
    MuskHand,
    ChocoKiss,
    CreamPie,
    Splat,
    SplatDark,
    Sub,
    SubScrew,
    HatchLid,
    SwitchArm,
    LampRed,
    LampGreen,
    ZuckHead,
    ZuckBody,
    BezosHead,
    BezosBody,
    /// Aus `chest` und `range`
    Chest,
    ChestLid,
    NailedNote,
    Shell,
    TinHare,
    TinDuck,
    TinStag,
    TinBear,
    ClayDisc,
    Shotgun,
    SignElon,
    SignMark,
    SignJeff,
    PalEye,
    PalLid,
    PalBrow,
    PalBrowFair,
    PalLips,
    PalMouth,
    PalFore,
    PalSleeveBlack,
    PalSleeveGrey,
    PalSleeveWhite,
    Flitter,
    FlitterLeft,
    FlitterRight,
    Lantern,
    NeonFish,
    Angler,
    Viper,
    GlowEel,
    JellyBlue,
    JellyPink,
    JellyGreen,
    JellyTail,
    OctoHead,
    OctoArm,
    Motes,
    Vent,
    TubeWorm,
    GlowCoral,
    Clam,
    Pearl,
    Crab,
    CrabLegs,
    CrabClaw,
    Crayfish,
    SnailBody,
    PondBody,
    SnailShell,
    PondShell,
    Frog,
    FrogLeap,
    FrogThroat,
    Ant,
    AntStep,
    AntBody,
    AntLegs,
    AntQueen,
    Larva,
    AppleBit,
    LeafBit,
    Bee,
    Bumble,
    BeeWing,
    Dragonfly,
    DragonflyRed,
    DragonflyWing,
    Midge,
    ShroomViolet,
}

pub const ITEMS: [Item; 340] = [Item::Hole, Item::Coin, Item::Hand, Item::Drink, Item::WingArm, Item::Goggles, Item::Chute, Item::Perch, Item::Carp, Item::Roast, Item::Harpoon, Item::Arrow, Item::Rod, Item::Float, Item::Log, Item::Stick, Item::Grate, Item::Ring, Item::Jukebox, Item::Spade, Item::Axe, Item::Putter, Item::Driver, Item::Pebble, Item::Bloom, Item::Duck, Item::Hammer, Item::Bat, Item::Saw, Item::Can, Item::Gun, Item::Brick, Item::Plank, Item::Buggy, Item::Wheel, Item::Boat, Item::Gate, Item::Remote, Item::Rockets, Item::Match, Item::Ski, Item::Pole, Item::Sled, Item::Chair, Item::Bobble, Item::Knife, Item::Machete, Item::Bow, Item::BowDrawn, Item::Shaft, Item::Target, Item::Flute, Item::Salt, Item::Goat, Item::GoatHead, Item::GoatLeg, Item::Cow, Item::CowBrown, Item::CowHead, Item::CowHeadBrown, Item::CowLeg, Item::Mudball, Item::Picker, Item::Apple, Item::Fork, Item::Band, Item::Sling, Item::SlingDrawn, Item::Tin, Item::TinBlue, Item::Pat, Item::Banger, Item::Beam, Item::Grip, Item::CowHind, Item::Balloon, Item::ShroomGreen, Item::ShroomBrown, Item::ShroomFly, Item::ShroomBit, Item::Nose, Item::Eyes, Item::DragonBody, Item::DragonHead, Item::DragonTail, Item::DragonWing, Item::DragonLeg, Item::Pigtail, Item::Skirt, Item::Nut, Item::Nuts, Item::Icicle, Item::Cord, Item::Chisel, Item::Mallet, Item::Squirrel, Item::Finch, Item::FinchWing, Item::StatueSquirrel, Item::StatueDuck, Item::StatueCow, Item::StatueDragon, Item::Block, Item::Bed, Item::Football, Item::Rope, Item::Chute2, Item::IceHole, Item::Skate, Item::WingHand, Item::Bird, Item::BirdTail, Item::BirdArm, Item::BirdHand, Item::Hoop, Item::HoopNext, Item::Raft, Item::Paddle, Item::RiverRock, Item::Foam, Item::CowShin, Item::CowHindShin, Item::Walkman, Item::Wave, Item::Fall, Item::Dwarf, Item::DwarfGreen, Item::DwarfPick, Item::DwarfHand, Item::DwarfArm, Item::DwarfFist, Item::Olm, Item::OlmTail, Item::Cone, Item::ConePink, Item::ConeBrown, Item::Beans, Item::Pot, Item::Mound, Item::VineStem, Item::VineLeaf, Item::VinePad, Item::RugStrip, Item::RugGold, Item::RugEnd, Item::RugFringe, Item::GateRed, Item::GateBlue, Item::GateGreen, Item::Mill, Item::Pail, Item::Stool, Item::Milk, Item::Squirt, Item::Cherry, Item::Pit, Item::Bowl, Item::Plug, Item::Drain, Item::Swirl, Item::Coil, Item::Ruby, Item::Sapphire, Item::Emerald, Item::Amethyst, Item::MummyTrunk, Item::MummyHead, Item::MummyLimb, Item::Bandage, Item::Ribs, Item::Skull, Item::BoneLimb, Item::Tomb, Item::TombLid, Item::BuoyRed, Item::BuoyGreen, Item::Bunting, Item::BuntingNext, Item::BuntingDone, Item::GateArrow, Item::SurfWave, Item::Surfboard, Item::SurfCrate, Item::SurfRing, Item::SurfLog, Item::Bull, Item::Hen, Item::HenBrown, Item::HenHead, Item::HenHeadBrown, Item::HenWing, Item::HenWingBrown, Item::HenLeg, Item::Chick, Item::Nest, Item::Egg, Item::Kettle, Item::ShirtWhite, Item::ShirtBlue, Item::Blazer, Item::SleeveWhite, Item::SleeveBlue, Item::SleeveDark, Item::Trouser, Item::Shoe, Item::Palm, Item::HeadBald, Item::HeadParted, Item::HeadGrey, Item::HeadBun, Item::SwivelChair, Item::Form, Item::Forms, Item::BinderBlue, Item::BinderRed, Item::BinderGreen, Item::BinderPile, Item::Cable, Item::MainsPlug, Item::Keyboard, Item::DeskNeat, Item::DeskMess, Item::SandBase, Item::SandTower, Item::SandWall, Item::SandGate, Item::SandTier, Item::SandShell, Item::SandHead, Item::SandFoot, Item::SandShells, Item::SandFlag, Item::SandHeap, Item::Rabbit, Item::RabbitGrey, Item::RabbitHead, Item::RabbitHeadGrey, Item::RabbitLeg, Item::RabbitLegGrey, Item::Deer, Item::DeerHead, Item::DeerBuck, Item::DeerLeg, Item::Hoof, Item::Shark, Item::SharkJaw, Item::Croc, Item::CrocHead, Item::CrocJaw, Item::Flake, Item::FeedTin, Item::Net, Item::NetFull, Item::MuskHead, Item::MuskBody, Item::MuskHand, Item::ChocoKiss, Item::CreamPie, Item::Splat, Item::SplatDark, Item::Sub, Item::SubScrew, Item::HatchLid, Item::SwitchArm, Item::LampRed, Item::LampGreen, Item::ZuckHead, Item::ZuckBody, Item::BezosHead, Item::BezosBody, Item::Chest, Item::ChestLid, Item::NailedNote, Item::Shell, Item::TinHare, Item::TinDuck, Item::TinStag, Item::TinBear, Item::ClayDisc, Item::Shotgun, Item::SignElon, Item::SignMark, Item::SignJeff, Item::PalEye, Item::PalLid, Item::PalBrow, Item::PalBrowFair, Item::PalLips, Item::PalMouth, Item::PalFore, Item::PalSleeveBlack, Item::PalSleeveGrey, Item::PalSleeveWhite, Item::Flitter, Item::FlitterLeft, Item::FlitterRight, Item::Lantern, Item::NeonFish, Item::Angler, Item::Viper, Item::GlowEel, Item::JellyBlue, Item::JellyPink, Item::JellyGreen, Item::JellyTail, Item::OctoHead, Item::OctoArm, Item::Motes, Item::Vent, Item::TubeWorm, Item::GlowCoral, Item::Clam, Item::Pearl, Item::Crab, Item::CrabLegs, Item::CrabClaw, Item::Crayfish, Item::SnailBody, Item::PondBody, Item::SnailShell, Item::PondShell, Item::Frog, Item::FrogLeap, Item::FrogThroat, Item::Ant, Item::AntStep, Item::AntBody, Item::AntLegs, Item::AntQueen, Item::Larva, Item::AppleBit, Item::LeafBit, Item::Bee, Item::Bumble, Item::BeeWing, Item::Dragonfly, Item::DragonflyRed, Item::DragonflyWing, Item::Midge, Item::ShroomViolet];

const EARTH: Vec3 = vec3(0.42, 0.28, 0.18);
const WOOD: Vec3 = vec3(0.52, 0.32, 0.17);
const GOLD: Vec3 = vec3(0.98, 0.76, 0.22);
pub const STEEL: Vec3 = vec3(0.62, 0.66, 0.72);
const DARK: Vec3 = vec3(0.16, 0.17, 0.20);

pub fn item(i: Item) -> Model {
    let mut m = Model::default();
    match i {
        Item::Hole => {
            // Erdwall rundum, der Aushub liegt als Haufen daneben
            for k in 0..11 {
                let d = Vec2::from_angle(k as f32 / 11.0 * TAU);
                let r = 0.09 + 0.05 * rnd(k, 1, 31);
                m.blob(vec3(d.x * 0.42, 0.01, d.y * 0.42), vec3(r * 1.5, r, r * 1.5), 0.2, 1, true, EARTH, 0.8, k);
            }
            m.blob(vec3(0.68, 0.03, 0.12), vec3(0.34, 0.24, 0.30), 0.12, 1, true, EARTH * 1.08, 0.8, 40);
            m.disc(vec3(0.0, 0.035, 0.0), Vec3::Y, 0.42, 14, vec3(0.13, 0.08, 0.06), 0.3);
        }
        Item::Coin => {
            // Steht aufrecht, Prägung vorn und hinten
            m.rod(vec3(0.0, 0.0, -0.018), vec3(0.0, 0.0, 0.018), 0.13, 0.13, 16, GOLD * 0.86, 0.0);
            m.disc(vec3(0.0, 0.0, -0.018), -Vec3::Z, 0.13, 16, GOLD * 0.86, 0.0);
            for s in [-1.0, 1.0] {
                m.disc(vec3(0.0, 0.0, s * 0.020), Vec3::Z * s, 0.102, 16, GOLD * 1.04, 0.0);
                // Ein kleines b wie biifrii
                m.cuboid(vec3(-0.032, 0.012, s * 0.022), vec3(0.012, 0.062, 0.005), GOLD * 0.62);
                m.cuboid(vec3(0.030, -0.014, s * 0.022), vec3(0.012, 0.036, 0.005), GOLD * 0.62);
                for y in [0.012, -0.040] {
                    m.cuboid(vec3(0.0, y, s * 0.022), vec3(0.032, 0.010, 0.005), GOLD * 0.62);
                }
            }
        }
        Item::Hand => {
            let skin = vec3(0.96, 0.72, 0.54);
            m.cuboid(vec3(0.0, 0.0, 0.0), vec3(0.085, 0.085, 0.03), skin);
            for (k, l) in [0.10, 0.125, 0.115, 0.085].into_iter().enumerate() {
                let x = -0.066 + k as f32 * 0.044;
                m.rod(vec3(x, 0.08, 0.0), vec3(x * 1.25, 0.08 + l, 0.0), 0.021, 0.018, 6, skin * 1.02, 0.0);
            }
            m.rod(vec3(0.07, -0.03, 0.0), vec3(0.155, 0.055, 0.02), 0.025, 0.020, 6, skin * 0.98, 0.0);
            m.cuboid(vec3(0.0, -0.115, 0.0), vec3(0.075, 0.035, 0.04), vec3(0.16, 0.42, 0.46));
        }
        Item::Drink => {
            // Schlanke Dose mit Blitz
            let blue = vec3(0.16, 0.36, 0.86);
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.10, 0.0), 0.046, 0.046, 12, blue, 0.1);
            m.rod(vec3(0.0, -0.115, 0.0), vec3(0.0, -0.10, 0.0), 0.036, 0.046, 12, STEEL * 1.3, 0.1);
            m.rod(vec3(0.0, 0.10, 0.0), vec3(0.0, 0.118, 0.0), 0.046, 0.036, 12, STEEL * 1.3, 0.1);
            m.disc(vec3(0.0, 0.119, 0.0), Vec3::Y, 0.034, 12, STEEL, 0.0);
            for s in [-1.0, 1.0] {
                let z = s * 0.046;
                let bolt = vec3(1.0, 0.86, 0.20);
                m.block(vec3(0.010, 0.030, z), vec3(0.012, 0.0, 0.0), vec3(0.014, 0.038, 0.0), Vec3::Z * 0.006, bolt);
                m.block(vec3(0.0, -0.004, z), vec3(0.026, 0.0, 0.0), vec3(0.0, 0.010, 0.0), Vec3::Z * 0.006, bolt);
                m.block(vec3(-0.010, -0.040, z), vec3(0.012, 0.0, 0.0), vec3(0.014, 0.038, 0.0), Vec3::Z * 0.006, bolt);
            }
        }
        Item::Goggles => {
            // Ursprung im Kopfgelenk, zwei runde Gläser vor den Augen
            for s in [-1.0, 1.0] {
                let at = vec3(s * 0.082, 0.170, 0.225);
                let n = vec3(s * 0.22, 0.0, 1.0).normalize();
                m.rod(at - n * 0.03, at + n * 0.02, 0.080, 0.074, 12, vec3(0.86, 0.66, 0.26), 0.1);
                m.disc(at + n * 0.024, n, 0.057, 12, vec3(0.50, 0.84, 0.96), 0.0);
                m.block(at + n * 0.028 + vec3(-0.015, 0.018, 0.0), vec3(0.012, 0.012, 0.0), vec3(-0.006, 0.006, 0.0), n * 0.003, vec3(1.0, 1.0, 1.0));
                m.block(vec3(s * 0.185, 0.170, 0.150), vec3(s * 0.035, 0.0, -0.075), Vec3::Y * 0.026, vec3(0.010, 0.0, s * 0.005), DARK);
            }
            m.cuboid(vec3(0.0, 0.175, 0.245), vec3(0.022, 0.016, 0.014), vec3(0.86, 0.66, 0.26));
        }
        Item::Chute => {
            // Gestreifte Kuppel, Leinen laufen zu den Schultern
            const N: usize = 12;
            let mid = vec3(0.0, 2.2, 0.0);
            let p = |k: usize, r: usize| {
                let (a, e) = (k as f32 / N as f32 * TAU, 0.22 + r as f32 / 5.0 * (TAU / 4.0 - 0.22));
                // Zwischen den Leinen bauscht sich der Rand
                mid + vec3(a.cos() * e.cos() * 1.9, e.sin() * 1.45, a.sin() * e.cos() * 1.9)
            };
            for k in 0..N {
                let color = [vec3(0.96, 0.44, 0.14), vec3(0.98, 0.95, 0.86), vec3(0.90, 0.24, 0.22)][k % 3];
                for r in 0..5 {
                    m.plate([p(k, r), p(k + 1, r), p(k + 1, r + 1), p(k, r + 1)], mid, color);
                }
                let rim = p(k, 0);
                m.rod(vec3(rim.x.signum() * 0.16, 0.0, 0.0), rim, 0.012, 0.012, 4, vec3(0.94, 0.92, 0.84), 0.0);
            }
        }
        Item::Perch => {
            // Schwimmt nach +z
            m.blob(vec3(0.0, 0.0, 0.02), vec3(0.055, 0.105, 0.21), 0.0, 2, false, vec3(0.36, 0.62, 0.72), 0.2, 3);
            m.blob(vec3(0.0, -0.035, 0.03), vec3(0.046, 0.070, 0.17), 0.0, 2, false, vec3(0.88, 0.92, 0.90), 0.1, 3);
            m.block(vec3(0.0, 0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, -0.035), vec3(0.0, 0.012, 0.030), vec3(0.92, 0.42, 0.24));
            m.block(vec3(0.0, -0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, 0.035), vec3(0.0, -0.012, 0.030), vec3(0.92, 0.42, 0.24));
            m.block(vec3(0.0, 0.115, -0.01), vec3(0.008, 0.0, 0.0), vec3(0.0, 0.035, -0.02), Vec3::Z * 0.07, vec3(0.92, 0.42, 0.24));
            for s in [-1.0, 1.0] {
                m.block(vec3(s * 0.065, -0.02, 0.04), vec3(s * 0.025, -0.02, -0.01), Vec3::Y * 0.02, Vec3::Z * 0.03, vec3(0.92, 0.42, 0.24));
                m.cuboid(vec3(s * 0.040, 0.025, 0.150), vec3(0.010, 0.017, 0.017), vec3(1.0, 1.0, 0.95));
                m.cuboid(vec3(s * 0.048, 0.025, 0.155), vec3(0.006, 0.009, 0.009), DARK * 0.5);
            }
        }
        Item::Carp => {
            // Schwimmt nach +z
            m.blob(vec3(0.0, 0.0, 0.02), vec3(0.055, 0.105, 0.21), 0.0, 2, false, vec3(0.96, 0.60, 0.20), 0.2, 3);
            m.blob(vec3(0.0, -0.035, 0.03), vec3(0.046, 0.070, 0.17), 0.0, 2, false, vec3(1.0, 0.88, 0.62), 0.1, 3);
            m.block(vec3(0.0, 0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, -0.035), vec3(0.0, 0.012, 0.030), vec3(0.86, 0.34, 0.16));
            m.block(vec3(0.0, -0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, 0.035), vec3(0.0, -0.012, 0.030), vec3(0.86, 0.34, 0.16));
            m.block(vec3(0.0, 0.115, -0.01), vec3(0.008, 0.0, 0.0), vec3(0.0, 0.035, -0.02), Vec3::Z * 0.07, vec3(0.86, 0.34, 0.16));
            for s in [-1.0, 1.0] {
                m.block(vec3(s * 0.065, -0.02, 0.04), vec3(s * 0.025, -0.02, -0.01), Vec3::Y * 0.02, Vec3::Z * 0.03, vec3(0.86, 0.34, 0.16));
                m.cuboid(vec3(s * 0.040, 0.025, 0.150), vec3(0.010, 0.017, 0.017), vec3(1.0, 1.0, 0.95));
                m.cuboid(vec3(s * 0.048, 0.025, 0.155), vec3(0.006, 0.009, 0.009), DARK * 0.5);
            }
        }
        Item::Roast => {
            // Schwimmt nach +z
            m.blob(vec3(0.0, 0.0, 0.02), vec3(0.055, 0.105, 0.21), 0.0, 2, false, vec3(0.56, 0.32, 0.14), 0.2, 3);
            m.blob(vec3(0.0, -0.035, 0.03), vec3(0.046, 0.070, 0.17), 0.0, 2, false, vec3(0.74, 0.48, 0.22), 0.1, 3);
            m.block(vec3(0.0, 0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, -0.035), vec3(0.0, 0.012, 0.030), vec3(0.34, 0.18, 0.10));
            m.block(vec3(0.0, -0.055, -0.225), vec3(0.010, 0.0, 0.0), vec3(0.0, 0.055, 0.035), vec3(0.0, -0.012, 0.030), vec3(0.34, 0.18, 0.10));
            m.block(vec3(0.0, 0.115, -0.01), vec3(0.008, 0.0, 0.0), vec3(0.0, 0.035, -0.02), Vec3::Z * 0.07, vec3(0.34, 0.18, 0.10));
            for s in [-1.0, 1.0] {
                m.block(vec3(s * 0.065, -0.02, 0.04), vec3(s * 0.025, -0.02, -0.01), Vec3::Y * 0.02, Vec3::Z * 0.03, vec3(0.34, 0.18, 0.10));
                m.cuboid(vec3(s * 0.040, 0.025, 0.150), vec3(0.010, 0.017, 0.017), vec3(1.0, 1.0, 0.95));
                m.cuboid(vec3(s * 0.048, 0.025, 0.155), vec3(0.006, 0.009, 0.009), DARK * 0.5);
            }
        }
        Item::Harpoon => {
            // Lauf entlang +y, Griff nach -z
            m.rod(vec3(0.0, -0.25, 0.0), vec3(0.0, 0.62, 0.0), 0.028, 0.024, 8, vec3(0.94, 0.72, 0.16), 0.1);
            m.block(vec3(0.0, -0.02, -0.07), Vec3::X * 0.020, Vec3::Y * 0.028, Vec3::Z * 0.07, DARK);
            m.rod(vec3(-0.07, 0.58, 0.0), vec3(0.07, 0.58, 0.0), 0.016, 0.016, 6, DARK, 0.0);
        }
        Item::Arrow => {
            m.rod(vec3(0.0, 0.0, -0.55), vec3(0.0, 0.0, 0.10), 0.014, 0.014, 6, STEEL * 1.2, 0.0);
            m.gem(vec3(0.0, 0.0, 0.14), Vec3::X * 0.045, Vec3::Y * 0.018, Vec3::Z * 0.10, STEEL * 1.4);
        }
        Item::Rod => {
            m.rod(vec3(0.0, -0.18, 0.0), vec3(0.0, 0.22, 0.0), 0.026, 0.022, 6, vec3(0.80, 0.58, 0.34), 0.1);
            m.rod(vec3(0.0, 0.22, 0.0), vec3(0.0, 1.75, 0.0), 0.018, 0.008, 6, vec3(0.62, 0.22, 0.14), 0.1);
            m.rod(vec3(-0.03, 0.12, -0.05), vec3(0.03, 0.12, -0.05), 0.045, 0.045, 8, STEEL, 0.0);
        }
        Item::Float => {
            m.blob(Vec3::ZERO, vec3(0.075, 0.075, 0.075), 0.0, 2, false, vec3(0.94, 0.20, 0.16), 0.0, 1);
            m.rod(vec3(0.0, 0.02, 0.0), vec3(0.0, 0.19, 0.0), 0.030, 0.014, 6, vec3(1.0, 0.98, 0.92), 0.0);
        }
        Item::Log => {
            m.rod(vec3(-0.30, 0.0, 0.0), vec3(0.30, 0.0, 0.0), 0.085, 0.080, 8, WOOD * 0.85, 2.4);
            for s in [-1.0, 1.0] {
                m.disc(vec3(s * 0.302, 0.0, 0.0), Vec3::X * s, 0.078, 8, vec3(0.90, 0.72, 0.46), 0.1);
            }
        }
        Item::Stick => {
            // Zugespitzter Stock, Spitze oben, mit kleinem Seitenzweig
            m.rod(vec3(0.0, -0.45, 0.0), vec3(0.03, 0.10, 0.0), 0.030, 0.025, 6, WOOD * 1.1, 0.4);
            m.rod(vec3(0.03, 0.10, 0.0), vec3(0.0, 0.62, 0.0), 0.025, 0.018, 6, WOOD * 1.1, 0.4);
            m.rod(vec3(0.0, 0.62, 0.0), vec3(0.0, 0.76, 0.0), 0.018, 0.003, 6, vec3(0.92, 0.78, 0.54), 0.1);
            m.rod(vec3(0.02, 0.0, 0.0), vec3(0.13, 0.14, 0.0), 0.014, 0.009, 5, WOOD, 0.3);
        }
        Item::Grate => {
            // Rost mit zwei Griffen, liegt in der Ebene
            for s in [-1.0, 1.0] {
                m.rod(vec3(-0.44, 0.0, s * 0.36), vec3(0.44, 0.0, s * 0.36), 0.022, 0.022, 6, STEEL * 0.8, 0.0);
                m.rod(vec3(s * 0.44, 0.0, -0.36), vec3(s * 0.44, 0.0, 0.36), 0.022, 0.022, 6, STEEL * 0.8, 0.0);
                m.rod(vec3(s * 0.60, 0.0, -0.12), vec3(s * 0.60, 0.0, 0.12), 0.022, 0.022, 6, DARK, 0.0);
                for z in [-0.12, 0.12] {
                    m.rod(vec3(s * 0.44, 0.0, z), vec3(s * 0.60, 0.0, z), 0.016, 0.016, 6, STEEL * 0.8, 0.0);
                }
            }
            for k in 0..7 {
                let x = -0.33 + k as f32 * 0.11;
                m.rod(vec3(x, 0.0, -0.36), vec3(x, 0.0, 0.36), 0.012, 0.012, 5, STEEL, 0.0);
            }
        }
        Item::Ring => {
            // Für das Inventar: Steine im Kreis mit Holz darin
            for k in 0..9 {
                let a = k as f32 / 9.0 * TAU;
                m.blob(vec3(a.cos() * 0.5, 0.08, a.sin() * 0.5), vec3(0.17, 0.13, 0.15), 0.2, 1, true, vec3(0.62, 0.62, 0.66), 0.3, k);
            }
            for k in 0..3 {
                let d = Vec2::from_angle(k as f32 / 3.0 * TAU / 2.0) * 0.30;
                m.rod(vec3(-d.x, 0.08, -d.y), vec3(d.x, 0.22, d.y), 0.07, 0.07, 6, WOOD, 0.2);
            }
        }
        Item::Jukebox => {
            // Front nach +z, runder Bogen mit Leuchtröhren
            let wood = vec3(0.50, 0.22, 0.14);
            m.cuboid(vec3(0.0, 0.05, 0.0), vec3(0.46, 0.05, 0.31), DARK);
            m.cuboid(vec3(0.0, 0.55, -0.02), vec3(0.42, 0.46, 0.27), wood);
            m.rod(vec3(0.0, 1.0, -0.29), vec3(0.0, 1.0, 0.25), 0.42, 0.42, 20, wood * 1.05, 0.1);
            let tube = |k: usize| [vec3(1.0, 0.42, 0.22), vec3(1.0, 0.82, 0.28), vec3(0.42, 0.95, 0.58), vec3(0.36, 0.70, 1.0)][k % 4];
            for (r, off) in [(0.40, 0), (0.33, 1)] {
                for k in 0..10 {
                    let p = |k: usize| { let a = k as f32 / 10.0 * TAU / 2.0; vec3(a.cos() * r, 1.0 + a.sin() * r, 0.27) };
                    m.rod(p(k), p(k + 1), 0.032, 0.032, 6, tube(k / 3 + off), 0.0);
                }
                for s in [-1.0, 1.0] {
                    m.rod(vec3(s * r, 0.16, 0.27), vec3(s * r, 1.0, 0.27), 0.032, 0.032, 6, tube(off + if s > 0.0 { 0 } else { 3 }), 0.0);
                }
            }
            // Schallplatte hinter Glas, Titelschilder, Lautsprecher, Münzschlitz
            m.disc(vec3(0.0, 1.05, 0.262), Vec3::Z, 0.23, 18, vec3(0.70, 0.88, 0.94), 0.0);
            m.disc(vec3(0.0, 1.05, 0.268), Vec3::Z, 0.18, 18, DARK * 0.8, 0.0);
            m.disc(vec3(0.0, 1.05, 0.274), Vec3::Z, 0.07, 12, vec3(0.92, 0.24, 0.26), 0.0);
            for k in 0..6 {
                m.cuboid(vec3(-0.14 + (k % 2) as f32 * 0.28, 0.80 - (k / 2) as f32 * 0.055, 0.262), vec3(0.12, 0.020, 0.010), vec3(0.98, 0.95, 0.84));
            }
            for k in 0..7 {
                m.cuboid(vec3(-0.21 + k as f32 * 0.07, 0.38, 0.262), vec3(0.018, 0.20, 0.014), GOLD * 0.95);
            }
            m.cuboid(vec3(0.0, 0.625, 0.27), vec3(0.24, 0.022, 0.020), STEEL * 1.2);
            m.cuboid(vec3(0.17, 0.625, 0.292), vec3(0.012, 0.016, 0.004), DARK * 0.5);
        }
        Item::Spade => {
            m.rod(vec3(0.0, -0.28, 0.0), vec3(0.0, 0.62, 0.0), 0.024, 0.024, 6, WOOD * 1.2, 0.2);
            m.rod(vec3(-0.09, -0.28, 0.0), vec3(0.09, -0.28, 0.0), 0.024, 0.024, 6, WOOD, 0.2);
            m.cuboid(vec3(0.0, 0.74, 0.012), vec3(0.115, 0.14, 0.014), STEEL);
            m.block(vec3(0.0, 0.92, 0.012), vec3(0.08, -0.05, 0.0), vec3(0.08, 0.05, 0.0), Vec3::Z * 0.013, STEEL * 1.1);
        }
        Item::Axe => {
            m.rod(vec3(0.0, -0.16, 0.0), vec3(0.0, 0.58, 0.0), 0.026, 0.022, 6, WOOD * 1.2, 0.2);
            m.cuboid(vec3(0.0, 0.50, -0.01), vec3(0.032, 0.055, 0.06), STEEL * 0.8);
            // Schneide wird nach vorn breiter und dünner
            for k in 0..3 {
                let f = k as f32;
                m.cuboid(vec3(0.0, 0.50 - f * 0.012, 0.075 + f * 0.045), vec3(0.024 - f * 0.007, 0.06 + f * 0.024, 0.024), STEEL * (0.9 + f * 0.15));
            }
        }
        Item::Hammer => {
            m.rod(vec3(0.0, -0.20, 0.0), vec3(0.0, 0.62, 0.0), 0.026, 0.024, 6, WOOD * 1.2, 0.2);
            m.cuboid(vec3(0.0, 0.62, 0.0), vec3(0.065, 0.065, 0.13), STEEL * 0.85);
            for s in [-1.0, 1.0] {
                m.cuboid(vec3(0.0, 0.62, s * 0.14), vec3(0.075, 0.075, 0.022), STEEL * 1.15);
            }
        }
        Item::Bat => {
            m.rod(vec3(0.0, -0.13, 0.0), vec3(0.0, -0.10, 0.0), 0.038, 0.038, 8, DARK, 0.1);
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.18, 0.0), 0.022, 0.026, 8, DARK, 0.1);
            m.rod(vec3(0.0, 0.18, 0.0), vec3(0.0, 0.50, 0.0), 0.026, 0.052, 8, WOOD * 1.55, 0.2);
            m.rod(vec3(0.0, 0.50, 0.0), vec3(0.0, 0.80, 0.0), 0.052, 0.050, 8, WOOD * 1.55, 0.2);
        }
        Item::Saw => {
            // Zähne zeigen nach +Z
            m.block(vec3(0.0, 0.0, 0.0), Vec3::X * 0.022, vec3(0.0, 0.03, 0.02), vec3(0.0, -0.06, 0.09), vec3(0.80, 0.24, 0.16));
            m.block(vec3(0.0, 0.38, 0.03), Vec3::X * 0.008, Vec3::Y * 0.32, Vec3::Z * 0.055, STEEL * 1.2);
            for k in 0..12 {
                m.block(vec3(0.0, 0.09 + k as f32 * 0.053, 0.09), Vec3::X * 0.007, vec3(0.0, 0.016, 0.016), vec3(0.0, -0.016, 0.016), STEEL * 1.4);
            }
        }
        Item::Can => {
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.09, 0.0), 0.048, 0.048, 10, vec3(0.93, 0.30, 0.56), 0.1);
            m.rod(vec3(0.0, -0.03, 0.0), vec3(0.0, 0.04, 0.0), 0.050, 0.050, 10, vec3(0.95, 0.95, 0.92), 0.1);
            m.rod(vec3(0.0, 0.09, 0.0), vec3(0.0, 0.115, 0.0), 0.046, 0.022, 10, STEEL, 0.1);
            m.rod(vec3(0.0, 0.115, 0.0), vec3(0.0, 0.145, 0.0), 0.018, 0.018, 6, DARK, 0.1);
        }
        Item::Gun => {
            // Lauf zeigt nach +Z, Griff nach unten
            let body = vec3(0.20, 0.62, 0.86);
            m.block(vec3(0.0, -0.03, 0.0), Vec3::X * 0.024, vec3(0.0, 0.08, 0.02), vec3(0.0, -0.008, 0.032), DARK);
            m.cuboid(vec3(0.0, 0.08, 0.09), vec3(0.034, 0.042, 0.15), body);
            m.rod(vec3(0.0, 0.09, 0.22), vec3(0.0, 0.09, 0.46), 0.022, 0.022, 8, DARK, 0.1);
            m.rod(vec3(0.0, 0.09, 0.45), vec3(0.0, 0.09, 0.49), 0.030, 0.030, 8, vec3(0.96, 0.50, 0.14), 0.1);
            // Vorratsbehälter mit bunten Kugeln
            m.blob(vec3(0.0, 0.20, 0.07), vec3(0.065, 0.075, 0.085), 0.0, 2, false, vec3(0.96, 0.86, 0.26), 0.1, 1);
            m.rod(vec3(0.0, 0.09, -0.06), vec3(0.0, 0.05, -0.20), 0.032, 0.032, 8, STEEL, 0.1);
        }
        Item::Brick => m.cuboid(Vec3::ZERO, Vec3::ONE, WEAK),
        Item::Plank => m.cuboid(Vec3::ZERO, Vec3::ONE, WOOD * 1.2),
        Item::Buggy => m = buggy(),
        Item::Boat => m = boat(),
        Item::Wheel => {
            // Achse entlang x, Halbmesser 1
            m.rod(vec3(-0.42, 0.0, 0.0), vec3(0.42, 0.0, 0.0), 0.92, 0.92, 14, DARK, 0.1);
            m.disc(vec3(-0.42, 0.0, 0.0), -Vec3::X, 0.92, 14, DARK, 0.1);
            for k in 0..14 {
                let a = Vec2::from_angle(k as f32 / 14.0 * TAU);
                let (o, t) = (vec3(0.0, a.x, a.y), vec3(0.0, -a.y, a.x));
                m.block(o * 0.94, Vec3::X * 0.40, o * 0.07, t * 0.10, DARK * 1.35);
            }
            for s in [-1.0, 1.0] {
                m.rod(vec3(s * 0.40, 0.0, 0.0), vec3(s * 0.46, 0.0, 0.0), 0.52, 0.48, 10, vec3(0.92, 0.88, 0.78), 0.1);
                for k in 0..5 {
                    let a = Vec2::from_angle(k as f32 / 5.0 * TAU) * 0.32;
                    m.rod(vec3(s * 0.45, a.x, a.y), vec3(s * 0.48, a.x, a.y), 0.10, 0.10, 6, DARK, 0.1);
                }
            }
        }
        Item::Gate => {
            // Oberkante im Ursprung, hängt nach unten
            let (w, h) = (crate::drive::GATE_HALF, crate::drive::GATE_HIGH);
            for k in 0..9 {
                let c = if k == 4 || k == 5 { vec3(0.96, 0.92, 0.82) } else { vec3(0.86, 0.34, 0.20) };
                m.cuboid(vec3(0.0, -h * (k as f32 + 0.5) / 9.0, 0.0), vec3(w, h / 18.0 - 0.012, 0.05), c);
                m.cuboid(vec3(0.0, -h * (k as f32 + 0.5) / 9.0, 0.0), vec3(w, h / 18.0, 0.035), c * 0.55);
            }
            m.cuboid(vec3(0.0, -h + 0.25, -0.07), vec3(0.22, 0.03, 0.03), STEEL);
        }
        Item::Rockets => {
            // Kasten mit Rohren und Lunte
            m.cuboid(vec3(0.0, 0.14, 0.0), vec3(0.24, 0.14, 0.17), vec3(0.84, 0.18, 0.24));
            m.cuboid(vec3(0.0, 0.15, 0.0), vec3(0.245, 0.045, 0.175), vec3(0.98, 0.82, 0.30));
            for (x, z) in [(-0.15, -0.08), (0.0, -0.08), (0.15, -0.08), (-0.15, 0.08), (0.0, 0.08), (0.15, 0.08)] {
                m.rod(vec3(x, 0.26, z), vec3(x, 0.36, z), 0.055, 0.055, 8, vec3(0.24, 0.42, 0.80), 0.1);
                m.disc(vec3(x, 0.362, z), Vec3::Y, 0.038, 8, DARK, 0.0);
            }
            m_rod(&mut m, vec3(0.24, 0.20, 0.0), vec3(0.36, 0.30, 0.0), 0.012, vec3(0.90, 0.88, 0.80));
        }
        Item::Ski => {
            // Lauffläche im Ursprung, Spitze nach +Z
            let red = vec3(0.92, 0.26, 0.22);
            m.cuboid(vec3(0.0, 0.0, 0.0), vec3(0.045, 0.012, 0.72), red);
            m.cuboid(vec3(0.0, 0.013, 0.30), vec3(0.020, 0.004, 0.34), vec3(0.98, 0.92, 0.70));
            m.block(vec3(0.0, 0.045, 0.80), Vec3::X * 0.042, vec3(0.0, 0.010, -0.005), vec3(0.0, 0.050, 0.095), red);
            m.cuboid(vec3(0.0, 0.030, -0.04), vec3(0.048, 0.022, 0.15), DARK);
        }
        Item::Pole => {
            m_rod(&mut m, vec3(0.0, 0.06, 0.0), vec3(0.0, -0.78, 0.0), 0.012, vec3(0.88, 0.90, 0.94));
            m_rod(&mut m, vec3(0.0, 0.08, 0.0), vec3(0.0, -0.06, 0.0), 0.020, DARK);
            m.disc(vec3(0.0, -0.70, 0.0), Vec3::Y, 0.055, 8, vec3(0.92, 0.26, 0.22), 0.0);
        }
        Item::Sled => {
            // Holzschlitten: Kufen, Sitzlatten, Zugseil
            for s in [-1.0, 1.0] {
                m.cuboid(vec3(s * 0.21, 0.02, 0.0), vec3(0.018, 0.020, 0.52), STEEL);
                m.block(vec3(s * 0.21, 0.13, 0.60), Vec3::X * 0.018, vec3(0.0, 0.014, -0.012), vec3(0.0, 0.115, 0.095), WOOD * 1.1);
                for z in [-0.34, 0.0, 0.34] {
                    m.cuboid(vec3(s * 0.21, 0.11, z), vec3(0.018, 0.09, 0.022), WOOD);
                }
                m.cuboid(vec3(s * 0.21, 0.205, 0.05), vec3(0.020, 0.018, 0.56), WOOD * 1.1);
                m_rod(&mut m, vec3(s * 0.21, 0.23, 0.66), vec3(s * 0.08, 0.40, 0.34), 0.010, vec3(0.90, 0.30, 0.24));
            }
            for k in 0..5 {
                m.cuboid(vec3(-0.18 + 0.09 * k as f32, 0.235, 0.0), vec3(0.036, 0.013, 0.50), WOOD * (1.25 + 0.12 * (k % 2) as f32));
            }
            m.cuboid(vec3(0.0, 0.215, 0.58), vec3(0.23, 0.02, 0.025), WOOD);
        }
        Item::Chair => {
            // Hängt mit der Klemme im Ursprung am Seil, Blick nach +Z
            let red = vec3(0.86, 0.24, 0.20);
            m.cuboid(vec3(0.0, 0.0, 0.0), vec3(0.05, 0.07, 0.14), DARK);
            m_rod(&mut m, vec3(0.0, 0.0, 0.0), vec3(0.0, -1.75, -0.30), 0.032, STEEL);
            m_rod(&mut m, vec3(-0.62, -1.75, -0.30), vec3(0.62, -1.75, -0.30), 0.030, STEEL);
            for s in [-1.0, 1.0] {
                m_rod(&mut m, vec3(s * 0.62, -1.75, -0.30), vec3(s * 0.62, -2.98, -0.28), 0.026, STEEL);
                m_rod(&mut m, vec3(s * 0.62, -2.98, -0.28), vec3(s * 0.62, -2.98, 0.22), 0.026, STEEL);
                m_rod(&mut m, vec3(s * 0.62, -2.68, -0.28), vec3(s * 0.62, -2.68, 0.16), 0.024, DARK);
            }
            for k in 0..4 {
                m.cuboid(vec3(0.0, -2.96, -0.20 + 0.13 * k as f32), vec3(0.60, 0.020, 0.052), WOOD * 1.5);
                m.cuboid(vec3(0.0, -2.80 + 0.14 * k as f32, -0.30), vec3(0.60, 0.052, 0.018), red);
            }
        }
        Item::Mudball => {
            m.blob(Vec3::ZERO, vec3(0.10, 0.09, 0.10), 0.16, 1, false, MIRE * 1.1, 0.5, 7);
            m.blob(vec3(0.05, 0.06, 0.03), vec3(0.045, 0.035, 0.04), 0.1, 1, false, MIRE * 1.35, 0.3, 8);
        }
        Item::Picker => {
            // Lange Stange, oben ein Ring mit Zinken und Fangbeutel
            m.rod(vec3(0.0, -0.45, 0.0), vec3(0.0, 1.30, 0.0), 0.022, 0.018, 6, WOOD * 1.3, 0.2);
            for k in 0..10 {
                let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 10.0 * TAU) * 0.12; vec3(a.x, 1.36, 0.10 + a.y) };
                m.rod(p(k), p(k + 1), 0.013, 0.013, 5, STEEL, 0.0);
                if k % 2 == 0 {
                    m.rod(p(k), p(k) + vec3(0.0, 0.10, 0.0), 0.012, 0.006, 4, STEEL * 1.2, 0.0);
                }
            }
            m.rod(vec3(0.0, 1.16, 0.10), vec3(0.0, 1.35, 0.10), 0.05, 0.112, 10, vec3(0.86, 0.26, 0.20), 0.3);
        }
        Item::Apple => {
            m.blob(Vec3::ZERO, vec3(0.075, 0.070, 0.075), 0.0, 2, false, FRUIT[0], 0.1, 1);
            m.rod(vec3(0.0, 0.06, 0.0), vec3(0.012, 0.11, 0.0), 0.008, 0.007, 4, BARK, 0.1);
            m.gem(vec3(0.045, 0.10, 0.0), Vec3::X * 0.038, Vec3::Y * 0.008, Vec3::Z * 0.018, STEM);
        }
        Item::Fork | Item::Sling | Item::SlingDrawn => {
            // Astgabel in Form eines Y; geschossen wird nach +Z
            let wood = WOOD * 1.25;
            m.rod(vec3(0.0, -0.13, 0.0), vec3(0.0, 0.05, 0.0), 0.026, 0.024, 7, wood, 0.4);
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.0, 0.03, 0.0), vec3(s * 0.085, 0.13, 0.0), 0.023, 0.019, 7, wood, 0.4);
                m.rod(vec3(s * 0.085, 0.13, 0.0), vec3(s * 0.095, 0.22, 0.0), 0.019, 0.016, 7, wood, 0.4);
                m.disc(vec3(s * 0.095, 0.221, 0.0), Vec3::Y, 0.015, 7, vec3(0.92, 0.78, 0.54), 0.1);
                if i != Item::Fork {
                    let back = if i == Item::SlingDrawn { vec3(s * 0.02, 0.16, -0.36) } else { vec3(s * 0.025, 0.08, -0.07) };
                    m.rod(vec3(s * 0.094, 0.18, 0.0), vec3(s * 0.094, 0.205, 0.0), 0.022, 0.022, 7, vec3(0.86, 0.22, 0.20), 0.0);
                    m.rod(vec3(s * 0.094, 0.195, 0.0), back, 0.009, 0.009, 4, vec3(0.86, 0.22, 0.20), 0.0);
                }
            }
            if i != Item::Fork {
                let at = if i == Item::SlingDrawn { vec3(0.0, 0.16, -0.36) } else { vec3(0.0, 0.08, -0.07) };
                m.cuboid(at, vec3(0.032, 0.022, 0.010), DARK * 1.4);
            }
        }
        Item::Band => {
            // Offener Gummiring
            let p = |k: i32| { let a = k as f32 / 16.0 * TAU; vec3(a.cos() * 0.13, a.sin() * 0.09 + 0.012 * (a * 3.0).sin(), 0.012 * (a * 2.0).cos()) };
            (0..16).for_each(|k| m.rod(p(k), p(k + 1), 0.014, 0.014, 5, vec3(0.88, 0.24, 0.20), 0.0));
        }
        Item::Tin | Item::TinBlue => {
            // Ursprung in der Mitte
            let (r, h) = (crate::cans::TIN.0, crate::cans::TIN.1 / 2.0);
            let label = if i == Item::Tin { vec3(0.88, 0.22, 0.18) } else { vec3(0.18, 0.46, 0.82) };
            m.rod(vec3(0.0, -h, 0.0), vec3(0.0, h, 0.0), r * 0.96, r * 0.96, 12, STEEL * 1.25, 0.1);
            m.disc(vec3(0.0, -h, 0.0), -Vec3::Y, r * 0.96, 12, STEEL, 0.0);
            m.rod(vec3(0.0, -h * 0.72, 0.0), vec3(0.0, h * 0.72, 0.0), r, r, 12, label, 0.0);
            m.rod(vec3(0.0, -h * 0.16, 0.0), vec3(0.0, h * 0.16, 0.0), r * 1.02, r * 1.02, 12, vec3(0.98, 0.94, 0.82), 0.0);
            m.disc(vec3(0.0, h + 0.001, 0.0), Vec3::Y, r * 0.78, 12, STEEL * 1.5, 0.0);
        }
        Item::Pat => {
            // Drei Wülste übereinander
            for (k, (q, y)) in [(0.27, 0.02), (0.20, 0.065), (0.12, 0.105)].into_iter().enumerate() {
                let n = k as f32;
                m.blob(vec3(0.02 * n, y, -0.015 * n), vec3(q, 0.045, q * 0.92), 0.08, 2, false, vec3(0.36, 0.25, 0.12) * (1.0 + 0.10 * n), 0.4, 31 + k as i32);
            }
        }
        Item::Banger => {
            m.rod(vec3(0.0, -0.11, 0.0), vec3(0.0, 0.09, 0.0), 0.040, 0.040, 10, vec3(0.88, 0.18, 0.16), 0.0);
            m.rod(vec3(0.0, -0.05, 0.0), vec3(0.0, 0.03, 0.0), 0.042, 0.042, 10, vec3(0.98, 0.84, 0.30), 0.0);
            m.disc(vec3(0.0, 0.091, 0.0), Vec3::Y, 0.036, 10, DARK, 0.0);
            m.rod(vec3(0.0, 0.09, 0.0), vec3(0.02, 0.15, 0.0), 0.008, 0.007, 4, vec3(0.92, 0.90, 0.80), 0.0);
            m.rod(vec3(0.02, 0.15, 0.0), vec3(0.05, 0.18, 0.01), 0.007, 0.006, 4, vec3(0.92, 0.90, 0.80), 0.0);
        }
        Item::Knife => {
            m.cuboid(vec3(0.0, 0.0, 0.0), vec3(0.018, 0.062, 0.022), vec3(0.72, 0.24, 0.18));
            m.cuboid(vec3(0.0, 0.066, 0.0), vec3(0.020, 0.008, 0.026), DARK);
            m.block(vec3(0.0, 0.150, 0.0), Vec3::X * 0.005, vec3(0.0, 0.080, 0.0), vec3(0.0, 0.0, 0.020), STEEL * 1.2);
            m.block(vec3(0.0, 0.245, -0.008), Vec3::X * 0.004, vec3(0.0, 0.020, -0.004), vec3(0.0, 0.0, 0.011), STEEL * 1.2);
        }
        Item::Bow | Item::BowDrawn => {
            // Griff im Ursprung, geschossen wird nach +Z
            let drawn = matches!(i, Item::BowDrawn);
            let (tip, belly) = if drawn { (vec3(0.0, 0.52, -0.20), 0.05) } else { (vec3(0.0, 0.58, -0.12), 0.07) };
            m.rod(vec3(0.0, -0.09, 0.0), vec3(0.0, 0.09, 0.0), 0.027, 0.027, 7, vec3(0.34, 0.20, 0.14), 0.1);
            for s in [-1.0, 1.0] {
                let flip = vec3(1.0, s, 1.0);
                let mid = vec3(0.0, 0.32, belly - 0.04);
                m.rod(vec3(0.0, 0.08, 0.0) * flip, mid * flip, 0.024, 0.021, 7, vec3(0.70, 0.42, 0.20), 0.2);
                m.rod(mid * flip, tip * flip, 0.021, 0.010, 7, vec3(0.70, 0.42, 0.20), 0.2);
                let hand = if drawn { vec3(0.0, 0.0, -0.42) } else { vec3(0.0, 0.0, tip.z) };
                m_rod(&mut m, tip * flip, hand, 0.006, vec3(0.95, 0.94, 0.88));
            }
            if drawn {
                shaft(&mut m, 0.32);
            }
        }
        Item::Shaft => shaft(&mut m, 0.0),
        Item::Target => {
            // Strohscheibe mit Ringen, Rückseite im Ursprung, Vorderseite nach +Z
            let r = crate::archery::RADIUS;
            m.rod(vec3(0.0, 0.0, -0.05), vec3(0.0, 0.0, 0.05), r + 0.05, r + 0.05, 22, vec3(0.80, 0.64, 0.34), 0.5);
            for (k, (q, c)) in [(r, vec3(0.95, 0.94, 0.90)), (0.42, vec3(0.20, 0.46, 0.80)), (0.31, vec3(0.86, 0.22, 0.20)), (0.13, vec3(0.98, 0.80, 0.22))].into_iter().enumerate() {
                m.disc(vec3(0.0, 0.0, 0.056 + 0.006 * k as f32), Vec3::Z, q, 22, c, 0.0);
            }
        }
        Item::Machete => {
            m.block(vec3(0.0, -0.06, 0.0), Vec3::X * 0.020, Vec3::Y * 0.125, Vec3::Z * 0.026, vec3(0.34, 0.22, 0.16));
            m.cuboid(vec3(0.0, 0.07, 0.0), vec3(0.024, 0.010, 0.034), vec3(0.86, 0.68, 0.24));
            // Klinge wird nach vorn breiter
            m.block(vec3(0.0, 0.24, 0.006), Vec3::X * 0.006, vec3(0.0, 0.165, 0.008), Vec3::Z * 0.034, STEEL * 1.15);
            m.block(vec3(0.0, 0.47, 0.020), Vec3::X * 0.006, vec3(0.0, 0.085, 0.004), Vec3::Z * 0.046, STEEL * 1.15);
            m.block(vec3(0.0, 0.57, 0.004), Vec3::X * 0.005, vec3(0.0, 0.030, 0.0), Vec3::Z * 0.026, STEEL * 1.15);
        }
        Item::Flute => {
            // Mundstück oben, Löcher nach vorn
            let reed = vec3(0.80, 0.70, 0.38);
            m.rod(vec3(0.0, -0.26, 0.0), vec3(0.0, 0.14, 0.0), 0.022, 0.019, 8, reed, 0.2);
            for y in [-0.18, 0.06] {
                m.rod(vec3(0.0, y - 0.01, 0.0), vec3(0.0, y + 0.01, 0.0), 0.027, 0.027, 8, vec3(0.78, 0.26, 0.20), 0.0);
            }
            for k in 0..5 {
                m.cuboid(vec3(0.0, -0.13 + 0.035 * k as f32, 0.021), vec3(0.007, 0.008, 0.004), DARK);
            }
        }
        Item::Salt => {
            // Säckchen, oben offen, voller Salz
            m.blob(vec3(0.0, 0.05, 0.0), vec3(0.075, 0.070, 0.065), 0.08, 2, false, vec3(0.72, 0.58, 0.40), 0.4, 3);
            m.rod(vec3(0.0, 0.095, 0.0), vec3(0.0, 0.135, 0.0), 0.045, 0.062, 10, vec3(0.66, 0.52, 0.35), 0.3);
            m.blob(vec3(0.0, 0.14, 0.0), vec3(0.052, 0.030, 0.052), 0.15, 1, true, vec3(0.98, 0.98, 1.0), 0.2, 6);
            m.rod(vec3(0.0, 0.092, 0.0), vec3(0.0, 0.104, 0.0), 0.052, 0.052, 10, vec3(0.80, 0.24, 0.20), 0.0);
        }
        Item::Goat => {
            // Rumpf, Hals und Schwänzchen; Hufe im Ursprung, Blick nach +Z
            m.blob(vec3(0.0, 0.62, 0.0), vec3(0.22, 0.22, 0.44), 0.05, 2, false, GOAT, 0.6, 11);
            m.blob(vec3(0.0, 0.60, -0.20), vec3(0.23, 0.22, 0.25), 0.05, 2, false, vec3(0.56, 0.36, 0.24), 0.6, 12);
            m.rod(vec3(0.0, 0.62, 0.28), vec3(0.0, 0.84, 0.43), 0.15, 0.10, 9, GOAT, 0.5);
            m.rod(vec3(0.0, 0.72, -0.40), vec3(0.0, 0.88, -0.50), 0.055, 0.025, 6, GOAT, 0.4);
            // Halsband mit Glocke
            m.rod(vec3(0.0, 0.735, 0.355), vec3(0.0, 0.765, 0.375), 0.132, 0.128, 10, vec3(0.82, 0.22, 0.20), 0.0);
            m.rod(vec3(0.0, 0.66, 0.485), vec3(0.0, 0.59, 0.485), 0.022, 0.042, 8, vec3(0.94, 0.74, 0.22), 0.0);
        }
        Item::GoatHead => {
            // Ursprung am Genick
            m.blob(vec3(0.0, 0.10, 0.10), vec3(0.105, 0.115, 0.14), 0.03, 2, false, GOAT, 0.4, 13);
            m.rod(vec3(0.0, 0.09, 0.16), vec3(0.0, 0.02, 0.33), 0.085, 0.060, 8, GOAT, 0.3);
            m.blob(vec3(0.0, 0.02, 0.33), vec3(0.058, 0.050, 0.035), 0.0, 1, false, vec3(0.86, 0.60, 0.54), 0.0, 14);
            m.rod(vec3(0.0, -0.02, 0.28), vec3(0.0, -0.17, 0.25), 0.036, 0.008, 6, vec3(0.62, 0.52, 0.42), 0.4);
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.165, 0.10, 0.04), vec3(0.085, 0.028, 0.045), 0.0, 1, false, vec3(0.56, 0.36, 0.24), 0.2, 15);
                m.blob(vec3(s * 0.088, 0.135, 0.17), vec3(0.026, 0.028, 0.030), 0.0, 1, false, vec3(0.96, 0.80, 0.34), 0.0, 16);
                m.cuboid(vec3(s * 0.112, 0.135, 0.175), vec3(0.006, 0.007, 0.018), DARK * 0.5);
                m.rod(vec3(s * 0.05, 0.19, 0.08), vec3(s * 0.075, 0.33, -0.01), 0.030, 0.022, 6, vec3(0.42, 0.36, 0.32), 0.3);
                m.rod(vec3(s * 0.075, 0.33, -0.01), vec3(s * 0.10, 0.37, -0.14), 0.022, 0.008, 6, vec3(0.42, 0.36, 0.32), 0.3);
            }
        }
        Item::GoatLeg => {
            // Ursprung an der Hüfte
            m.rod(vec3(0.0, 0.06, 0.0), vec3(0.0, -0.22, 0.01), 0.070, 0.042, 7, GOAT, 0.4);
            m.rod(vec3(0.0, -0.22, 0.01), vec3(0.0, -0.44, 0.0), 0.040, 0.034, 6, GOAT * 0.92, 0.3);
            m.cuboid(vec3(0.0, -0.465, 0.012), vec3(0.042, 0.035, 0.052), DARK);
        }
        Item::ShroomGreen | Item::ShroomBrown | Item::ShroomFly | Item::ShroomViolet => {
            let (cap, dots, stem) = match i {
                Item::ShroomGreen => (vec3(0.76, 0.88, 0.20), vec3(0.96, 0.98, 0.62), vec3(0.90, 0.92, 0.70)),
                Item::ShroomViolet => (vec3(0.56, 0.22, 0.80), vec3(0.88, 0.72, 0.98), vec3(0.86, 0.80, 0.94)),
                Item::ShroomBrown => (vec3(0.44, 0.42, 0.17), vec3(0.62, 0.60, 0.30), vec3(0.78, 0.72, 0.54)),
                _ => (vec3(0.90, 0.13, 0.11), vec3(0.99, 0.98, 0.95), vec3(0.97, 0.95, 0.89)),
            };
            // Ein großer und zwei kleine
            for (x, z, s) in [(0.0, 0.0, 1.0), (0.17, 0.10, 0.55), (-0.13, 0.15, 0.42)] {
                let at = |v: Vec3| vec3(x, 0.0, z) + v * s;
                m.rod(at(vec3(0.0, -0.05, 0.0)), at(vec3(0.02, 0.26, 0.0)), 0.062 * s, 0.042 * s, 9, stem, 0.1);
                m.rod(at(vec3(0.0, 0.17, 0.0)), at(vec3(0.0, 0.20, 0.0)), 0.075 * s, 0.045 * s, 9, stem * 1.03, 0.0);
                let ribs = [(0.215, 0.030), (0.225, 0.150), (0.250, 0.178), (0.300, 0.158), (0.350, 0.105), (0.378, 0.045), (0.384, 0.004)].map(|(y, r)| (at(vec3(0.0, y, 0.0)), r * s, r * s, r * s));
                m.loft(&ribs, 2, 16, &|p| if p.y < 0.226 * s { stem * 0.86 } else { cap }, 0.1);
                for k in 0..9 {
                    // Tupfen auf dem Hut
                    let a = Vec2::from_angle(k as f32 * 2.4) * if k < 3 { 0.055 } else { 0.125 };
                    let y = if k < 3 { 0.362 } else { 0.322 };
                    m.blob(at(vec3(a.x, y, a.y)), vec3(0.024, 0.013, 0.024) * s, 0.0, 1, false, dots, 0.0, k);
                }
            }
        }
        Item::ShroomBit => {
            m.rod(vec3(0.0, -0.08, 0.0), vec3(0.0, 0.03, 0.0), 0.022, 0.018, 7, vec3(0.94, 0.92, 0.82), 0.1);
            m.blob(vec3(0.0, 0.045, 0.0), vec3(0.062, 0.042, 0.062), 0.0, 2, false, vec3(0.78, 0.46, 0.24), 0.1, 2);
        }
        Item::Nose => {
            // Leicht gebogen, vorn eine rote Knolle
            let skin = vec3(0.98, 0.76, 0.60);
            m.loft(&[
                (vec3(0.0, 0.0, -0.04), 0.030, 0.032, 0.030),
                (vec3(0.0, 0.0, 0.04), 0.036, 0.036, 0.036),
                (vec3(0.0, 0.012, 0.24), 0.030, 0.030, 0.030),
                (vec3(0.0, 0.035, 0.46), 0.029, 0.029, 0.029),
                (vec3(0.0, 0.050, 0.60), 0.042, 0.040, 0.044),
                (vec3(0.0, 0.055, 0.67), 0.034, 0.032, 0.034),
                (vec3(0.0, 0.056, 0.70), 0.006, 0.006, 0.006),
            ], 4, 12, &|p| skin.lerp(vec3(0.94, 0.36, 0.30), ((p.z - 0.44) * 6.0).clamp(0.0, 1.0)), 0.0);
        }
        Item::Eyes => {
            for s in [-1.0, 1.0] {
                let at = vec3(s * 0.082, 0.0, 0.0);
                m.blob(at, vec3(0.094, 0.104, 0.080), 0.0, 3, false, vec3(0.99, 0.99, 0.97), 0.0, 1);
                // Kreise in den Augen, dahinter nur noch Staunen
                for (k, (r, c)) in [(0.070, vec3(0.30, 0.72, 0.86)), (0.056, vec3(0.98, 0.84, 0.30)), (0.043, vec3(0.92, 0.30, 0.52)), (0.030, vec3(0.06, 0.06, 0.10))].into_iter().enumerate() {
                    m.rod(at + Vec3::Z * 0.050, at + Vec3::Z * (0.074 + 0.004 * k as f32), r, r * 0.92, 18, c, 0.0);
                }
                m.blob(at + vec3(0.022, 0.030, 0.088), Vec3::splat(0.011), 0.0, 1, false, Vec3::ONE, 0.0, 2);
            }
        }
        Item::DragonBody | Item::DragonHead | Item::DragonTail | Item::DragonWing | Item::DragonLeg => dragon(&mut m, i),
        Item::Balloon => {
            m.blob(Vec3::ZERO, vec3(0.105, 0.125, 0.105), 0.0, 2, false, vec3(0.26, 0.56, 0.94), 0.0, 5);
            m.blob(vec3(0.05, 0.05, 0.06), Vec3::splat(0.022), 0.0, 1, false, vec3(0.90, 0.96, 1.0), 0.0, 6);
            m.rod(vec3(0.0, 0.11, 0.0), vec3(0.0, 0.155, 0.0), 0.014, 0.028, 7, vec3(0.20, 0.46, 0.84), 0.0);
        }
        Item::Beam => m = crate::canopy::beam(),
        Item::Grip => m = crate::canopy::grip(),
        Item::Cow | Item::CowBrown => cow_body(&mut m, matches!(i, Item::Cow)),
        Item::CowHead | Item::CowHeadBrown => cow_head(&mut m, matches!(i, Item::CowHead)),
        Item::CowLeg | Item::CowHind => cow_leg(&mut m, matches!(i, Item::CowHind), false),
        Item::CowShin | Item::CowHindShin => cow_leg(&mut m, matches!(i, Item::CowHindShin), true),
        Item::Nut | Item::Nuts | Item::Icicle | Item::Cord | Item::Chisel | Item::Mallet | Item::Squirrel | Item::Finch | Item::FinchWing | Item::StatueSquirrel | Item::StatueDuck | Item::StatueCow | Item::StatueDragon | Item::Block => return crate::fun::model(i),
        Item::Bed | Item::Football | Item::Rope | Item::Chute2 => return crate::park::model(i),
        Item::WingArm | Item::WingHand | Item::Bird | Item::BirdTail | Item::BirdArm | Item::BirdHand | Item::Hoop | Item::HoopNext => return crate::bird::model(i),
        Item::Raft | Item::Paddle | Item::RiverRock | Item::Foam | Item::Wave => return crate::river::model(i),
        Item::Fall | Item::Dwarf | Item::DwarfGreen | Item::DwarfPick | Item::DwarfHand | Item::DwarfArm | Item::DwarfFist | Item::Olm | Item::OlmTail => return crate::mine::model(i),
        Item::Cone | Item::ConePink | Item::ConeBrown | Item::Beans | Item::Pot | Item::Mound | Item::VineStem | Item::VineLeaf | Item::VinePad | Item::RugStrip | Item::RugGold | Item::RugEnd | Item::RugFringe => return crate::vine::model(i),
        Item::GateRed | Item::GateBlue | Item::GateGreen => return crate::mountain::flag(i),
        Item::Pail | Item::Stool | Item::Milk | Item::Squirt => return crate::milk::model(i),
        Item::Cherry | Item::Pit | Item::Bowl => return crate::cherry::model(i),
        Item::Plug | Item::Drain | Item::Swirl => return crate::plug::model(i),
        Item::Coil => return crate::rope::coil_model(),
        Item::Ruby | Item::Sapphire | Item::Emerald | Item::Amethyst => return crate::geode::gem_model(i),
        Item::MummyTrunk | Item::MummyHead | Item::MummyLimb | Item::Bandage | Item::Ribs | Item::Skull | Item::BoneLimb | Item::Tomb | Item::TombLid => return crate::mummy::model(i),
        Item::BuoyRed | Item::BuoyGreen | Item::Bunting | Item::BuntingNext | Item::BuntingDone | Item::GateArrow => return crate::regatta::model(i),
        Item::SurfWave | Item::Surfboard | Item::SurfCrate | Item::SurfRing | Item::SurfLog => return crate::surf::model(i),
        Item::Hen | Item::HenBrown | Item::HenHead | Item::HenHeadBrown | Item::HenWing | Item::HenWingBrown | Item::HenLeg | Item::Chick | Item::Nest | Item::Egg | Item::Kettle => return crate::hen::model(i),
        Item::ShirtWhite | Item::ShirtBlue | Item::Blazer | Item::SleeveWhite | Item::SleeveBlue | Item::SleeveDark | Item::Trouser | Item::Shoe | Item::Palm | Item::HeadBald | Item::HeadParted | Item::HeadGrey | Item::HeadBun | Item::SwivelChair | Item::Form | Item::Forms | Item::BinderBlue | Item::BinderRed | Item::BinderGreen | Item::BinderPile | Item::Cable | Item::MainsPlug | Item::Keyboard | Item::DeskNeat | Item::DeskMess => return crate::office::model(i),
        Item::SandBase | Item::SandTower | Item::SandWall | Item::SandGate | Item::SandTier | Item::SandShell | Item::SandHead | Item::SandFoot | Item::SandShells | Item::SandFlag | Item::SandHeap => return crate::castle::model(i),
        Item::Rabbit | Item::RabbitGrey | Item::RabbitHead | Item::RabbitHeadGrey | Item::RabbitLeg | Item::RabbitLegGrey | Item::Deer | Item::DeerHead | Item::DeerBuck | Item::DeerLeg | Item::Hoof | Item::Shark | Item::SharkJaw | Item::Croc | Item::CrocHead | Item::CrocJaw => return crate::wild::model(i),
        Item::MuskHead | Item::ZuckHead | Item::BezosHead | Item::PalEye | Item::PalLid | Item::PalBrow | Item::PalBrowFair | Item::PalLips | Item::PalMouth | Item::PalFore | Item::PalSleeveBlack | Item::PalSleeveGrey | Item::PalSleeveWhite => return crate::pal::model(i),
        Item::MuskBody | Item::MuskHand | Item::ChocoKiss | Item::CreamPie | Item::Splat | Item::SplatDark | Item::ZuckBody | Item::BezosBody | Item::SignElon | Item::SignMark | Item::SignJeff => return crate::booth::model(i),
        Item::Sub | Item::SubScrew | Item::HatchLid | Item::SwitchArm | Item::LampRed | Item::LampGreen => return crate::sub::model(i),
        Item::Chest | Item::ChestLid | Item::NailedNote | Item::Shell => return crate::chest::model(i),
        Item::Lantern | Item::NeonFish | Item::Angler | Item::Viper | Item::GlowEel | Item::JellyBlue | Item::JellyPink | Item::JellyGreen | Item::JellyTail | Item::OctoHead | Item::OctoArm | Item::Motes | Item::Vent | Item::TubeWorm | Item::GlowCoral | Item::Clam | Item::Pearl => return crate::fauna::model(i),
        Item::Crab | Item::CrabLegs | Item::CrabClaw | Item::Crayfish | Item::SnailBody | Item::PondBody | Item::SnailShell | Item::PondShell | Item::Frog | Item::FrogLeap | Item::FrogThroat => return crate::tiny::model(i),
        Item::Ant | Item::AntStep | Item::AntBody | Item::AntLegs | Item::AntQueen | Item::Larva | Item::AppleBit | Item::LeafBit => return crate::ants::model(i),
        Item::Bee | Item::Bumble | Item::BeeWing | Item::Dragonfly | Item::DragonflyRed | Item::DragonflyWing | Item::Midge => return crate::buzz::model(i),
        Item::Flitter | Item::FlitterLeft | Item::FlitterRight => return crate::flitter::model(i),
        Item::TinHare | Item::TinDuck | Item::TinStag | Item::TinBear | Item::ClayDisc | Item::Shotgun => return crate::range::model(i),
        Item::Flake | Item::FeedTin | Item::Net | Item::NetFull => return crate::bait::model(i),
        Item::Bull => return crate::rodeo::bull_model(),
        Item::Mill => return crate::minigolf::wing_model(),
        Item::IceHole => return crate::ice::hole_model(),
        Item::Skate => return crate::ice::skate_model(),
        Item::Pigtail => {
            // Nur das Haargummi; den Zopf selbst malt der Renderer mit dem Haar der Figurentextur
            m.blob(vec3(0.045, 0.006, 0.0), vec3(0.020, 0.058, 0.064), 0.0, 2, false, vec3(0.66, 0.54, 0.16), 0.0, 1);
        }
        Item::Skirt => {
            // Ursprung an der Hüfte
            let (n, top, low) = (14, 0.165, 0.275);
            for k in 0..n {
                let d = |k: u32, r: f32, y: f32| { let a = Vec2::from_angle(k as f32 / n as f32 * TAU); vec3(a.x * r, y, a.y * r * 0.92) };
                let c = if k % 2 == 0 { vec3(0.30, 0.36, 0.62) } else { vec3(0.24, 0.29, 0.52) };
                m.plate([d(k, top, 0.06), d(k + 1, top, 0.06), d(k + 1, low, -0.24), d(k, low, -0.24)], Vec3::ZERO, c);
            }
        }
        Item::Bobble => m.blob(Vec3::ZERO, Vec3::splat(0.075), 0.16, 1, true, vec3(0.98, 0.96, 0.90), 0.6, 5),
        Item::Match => {
            m.cuboid(vec3(0.0, 0.10, 0.0), vec3(0.008, 0.11, 0.008), vec3(0.90, 0.76, 0.50));
            m.blob(vec3(0.0, 0.25, 0.0), vec3(0.03, 0.055, 0.03), 0.1, 1, false, vec3(1.0, 0.66, 0.16), 0.0, 1);
        }
        Item::Remote => {
            m.cuboid(vec3(0.0, 0.05, 0.0), vec3(0.032, 0.075, 0.018), DARK * 1.4);
            m.cuboid(vec3(0.0, 0.08, -0.02), vec3(0.016, 0.016, 0.008), vec3(0.90, 0.20, 0.16));
            m.cuboid(vec3(0.0, 0.035, -0.02), vec3(0.016, 0.016, 0.008), vec3(0.30, 0.80, 0.35));
            m.rod(vec3(0.02, 0.12, 0.0), vec3(0.02, 0.22, 0.0), 0.007, 0.007, 5, STEEL, 0.0);
        }
        Item::Walkman => {
            // Blaues Gehäuse, vorn das Fenster mit der Kassette, dazu Kopfhörer mit Schaumstoff
            let (blue, foam, tape) = (vec3(0.16, 0.36, 0.78), vec3(1.0, 0.46, 0.12), vec3(0.94, 0.90, 0.78));
            m.cuboid(vec3(0.0, 0.05, 0.0), vec3(0.062, 0.085, 0.022), blue);
            m.cuboid(vec3(0.0, 0.118, 0.0), vec3(0.063, 0.018, 0.024), vec3(0.78, 0.80, 0.84));
            m.cuboid(vec3(0.0, 0.040, 0.022), vec3(0.046, 0.052, 0.004), DARK);
            m.cuboid(vec3(0.0, 0.040, 0.027), vec3(0.036, 0.034, 0.003), tape);
            for s in [-1.0, 1.0] {
                m.rod(vec3(0.017 * s, 0.040, 0.029), vec3(0.017 * s, 0.040, 0.034), 0.011, 0.011, 8, DARK, 0.0);
                m.blob(vec3(0.088 * s, 0.075, 0.0), vec3(0.022, 0.036, 0.036), 0.05, 1, false, foam, 0.1, 3);
            }
            (0..3).for_each(|k| m.cuboid(vec3(-0.036 + 0.026 * k as f32, 0.143, 0.0), vec3(0.010, 0.008, 0.012), if k == 0 { foam } else { DARK * 1.4 }));
            let band = |j: i32| { let a = j as f32 / 20.0 * TAU; vec3(a.cos() * 0.092, 0.09 + a.sin() * 0.115, 0.0) };
            (0..10).for_each(|j| m.rod(band(j), band(j + 1), 0.007, 0.007, 5, STEEL, 0.0));
        }
        Item::Duck => {
            // Schwimmlinie im Ursprung, Schnabel nach +Z
            const YELLOW: Vec3 = vec3(0.98, 0.80, 0.16);
            const BEAK: Vec3 = vec3(0.95, 0.45, 0.12);
            m.blob(vec3(0.0, 0.07, 0.0), vec3(0.17, 0.13, 0.22), 0.0, 2, false, YELLOW, 0.1, 1);
            m.blob(vec3(0.0, 0.13, -0.20), vec3(0.07, 0.07, 0.09), 0.0, 1, false, YELLOW, 0.1, 1);
            m.blob(vec3(0.0, 0.28, 0.10), vec3(0.115, 0.115, 0.115), 0.0, 2, false, YELLOW * 1.03, 0.1, 1);
            m.gem(vec3(0.0, 0.265, 0.22), Vec3::X * 0.065, Vec3::Y * 0.028, Vec3::Z * 0.07, BEAK);
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.16, 0.10, -0.03), vec3(0.04, 0.07, 0.12), 0.0, 1, false, YELLOW * 0.92, 0.1, 1);
                m.blob(vec3(s * 0.062, 0.315, 0.185), vec3(0.024, 0.03, 0.02), 0.0, 1, false, vec3(0.10, 0.10, 0.14), 0.0, 1);
            }
        }
        Item::Pebble => m.blob(Vec3::ZERO, vec3(0.085, 0.07, 0.075), 0.14, 1, true, ROCK, 0.3, 5),
        Item::Bloom => {
            m.rod(vec3(0.0, -0.10, 0.0), vec3(0.0, 0.20, 0.0), 0.014, 0.012, 4, STEM, 0.1);
            for q in 0..5 {
                let d = Quat::from_rotation_y(q as f32 / 5.0 * TAU) * vec3(0.0, 0.3, 1.0).normalize();
                let side = d.cross(Vec3::Y).normalize();
                m.gem(vec3(0.0, 0.21, 0.0) + d * 0.10, d * 0.09, side.cross(d) * 0.02, side * 0.06, vec3(0.92, 0.28, 0.36));
            }
            m.gem(vec3(0.0, 0.24, 0.0), Vec3::X * 0.05, Vec3::Y * 0.04, Vec3::Z * 0.05, vec3(0.99, 0.80, 0.25));
        }
        Item::Putter | Item::Driver => {
            let l = if i == Item::Putter { 0.62 } else { 0.78 };
            m.rod(vec3(0.0, -0.12, 0.0), vec3(0.0, 0.12, 0.0), 0.022, 0.018, 6, DARK, 0.1);
            m.rod(vec3(0.0, 0.12, 0.0), vec3(0.0, l, 0.0), 0.021, 0.019, 5, STEEL * 1.25, 0.1);
            if i == Item::Putter {
                m.cuboid(vec3(0.0, l, 0.05), vec3(0.04, 0.045, 0.10), STEEL * 0.9);
            } else {
                m.blob(vec3(0.0, l, 0.06), vec3(0.075, 0.07, 0.12), 0.0, 1, false, DARK, 0.1, 1);
            }
        }
    }
    m
}

/// Ziegel der brüchigen Mauern
const WEAK: Vec3 = vec3(0.66, 0.42, 0.32);
const STONE: Vec3 = vec3(0.56, 0.52, 0.50);

/// Mauerstück aus einzelnen Steinen; brüchige Mauern sind rötlich und rissig.
pub fn wall(w: &Wall) -> Model {
    let mut m = Model::default();
    for (k, b) in w.blocks.iter().enumerate().filter(|(_, b)| !b.gone) {
        let r = rnd(k as i32, 1, w.seed);
        let base = if w.weak { WEAK } else { STONE };
        let moss = !w.weak && rnd(k as i32, 2, w.seed) > 0.80;
        let color = if moss { vec3(0.40, 0.52, 0.30) } else { base * (0.82 + 0.34 * r) };
        m.cuboid(b.at, b.half, color);
        if w.weak && rnd(k as i32, 3, w.seed) > 0.62 {
            // Riss quer über beide Seiten
            let a = rnd(k as i32, 4, w.seed) * 2.4 - 1.2;
            let l = b.half.y * 0.95;
            for s in [-1.0, 1.0] {
                let at = b.at + Vec3::Z * s * b.half.z;
                m.block(at, vec3(a.sin(), a.cos(), 0.0) * l, vec3(a.cos(), -a.sin(), 0.0) * 0.014, Vec3::Z * 0.006, vec3(0.20, 0.13, 0.12));
            }
        }
    }
    // Mörtelkern, damit die Fugen dunkel statt durchsichtig sind
    for b in w.blocks.iter().filter(|b| !b.gone) {
        m.cuboid(b.at, vec3(b.half.x + 0.012, b.half.y + 0.012, b.half.z - 0.03), vec3(0.30, 0.27, 0.27));
    }
    m
}

pub fn bridge(b: &Bridge) -> Model {
    let mut m = Model::default();
    let l = b.length();
    for (k, (s, stays)) in b.planks().enumerate() {
        if stays {
            let r = rnd(k as i32, 5, 3);
            m.block(vec3(0.03 * (r - 0.5), 0.045, s), vec3(BRIDGE_HALF, 0.0, 0.03 * (r - 0.5)), Vec3::Y * 0.03, Vec3::Z * 0.135, WOOD * (1.0 + 0.4 * r));
        }
    }
    // Zwei Balken darunter, je nach Bruch gekürzt
    let (from, to) = match (b.broken(), b.cut < l / 2.0) { (false, _) => (0.0, l), (true, true) => (0.0, b.cut), (true, false) => (b.cut, l) };
    for x in [-0.55, 0.55] {
        m.cuboid(vec3(x, -0.06, (from + to) / 2.0), vec3(0.07, 0.075, (to - from) / 2.0), WOOD * 0.8);
        for z in [0.1, l - 0.1] {
            m.rod(vec3(x * 1.4, -0.5, z), vec3(x * 1.4, 0.95, z), 0.055, 0.05, 6, WOOD * 0.9, 0.3);
        }
        // Durchhängendes Seil
        if !b.broken() {
            for k in 0..8 {
                let p = |k: i32| { let t = k as f32 / 8.0; vec3(x * 1.4, 0.85 - 1.2 * t * (1.0 - t), 0.1 + (l - 0.2) * t) };
                m.rod(p(k), p(k + 1), 0.022, 0.022, 5, vec3(0.78, 0.66, 0.44), 0.2);
            }
        }
    }
    if b.cuts > 0 && !b.broken() {
        // Sägeschnitt wird mit jedem Zug länger
        let w = BRIDGE_HALF * b.cuts as f32 / crate::relics::CUTS as f32;
        m.cuboid(vec3(w - BRIDGE_HALF, 0.05, b.cut), vec3(w, 0.032, 0.022), vec3(0.10, 0.06, 0.04));
    }
    m
}

impl Model {
    /// Ebenes Viereck; die Vorderseite zeigt weg von `from`.
    pub fn plate(&mut self, c: [Vec3; 4], from: Vec3, color: Vec3) {
        let mid = (c[0] + c[1] + c[2] + c[3]) / 4.0;
        for t in [[0, 1, 2], [0, 2, 3]] {
            let n = (c[t[1]] - c[t[0]]).cross(c[t[2]] - c[t[0]]).normalize_or(Vec3::Y);
            let n = if n.dot(mid - from) < 0.0 { -n } else { n };
            let k = t.map(|q| self.vert(c[q], n, color, 0.2));
            self.i.extend(k);
        }
    }

    /// Lenkrad: Ring um `at`, quer zu `axis`.
    fn helm(&mut self, at: Vec3, axis: Vec3, r: f32) {
        let u = Vec3::X;
        let v = axis.cross(u).normalize();
        let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 10.0 * TAU) * r; at + u * a.x + v * a.y };
        for k in 0..10 {
            m_rod(self, p(k), p(k + 1), 0.018, DARK);
        }
        m_rod(self, p(0), p(5), 0.014, STEEL);
        m_rod(self, at, at + axis * 0.4, 0.022, STEEL);
    }
}

fn m_rod(m: &mut Model, a: Vec3, b: Vec3, r: f32, color: Vec3) {
    m.rod(a, b, r, r, 6, color, 0.1);
}

/// Strandbuggy ohne Räder. Boden im Ursprung, Front nach +z.
fn buggy() -> Model {
    const BODY: Vec3 = vec3(0.98, 0.52, 0.12);
    const LIGHT: Vec3 = vec3(1.0, 0.96, 0.78);
    let mut m = Model::default();
    let core = vec3(0.0, 0.4, 0.0);
    m.cuboid(vec3(0.0, 0.32, 0.0), vec3(0.46, 0.05, 1.25), DARK * 1.3);
    for s in [-1.0, 1.0] {
        let side = |y: f32, z: f32, x: f32| vec3(s * x, y, z);
        // Geschwungene Seiten, Haube und Heck
        m.plate([side(0.30, 0.85, 0.50), side(0.30, -0.75, 0.52), side(0.66, -0.75, 0.60), side(0.58, 0.60, 0.58)], core, BODY);
        m.plate([side(0.30, 0.85, 0.50), side(0.58, 0.60, 0.58), side(0.74, 0.75, 0.50), side(0.46, 1.42, 0.34)], core, BODY);
        m.plate([side(0.66, -0.75, 0.60), side(0.58, 0.60, 0.58), side(0.58, 0.60, 0.48), side(0.62, -0.75, 0.48)], core, BODY * 0.85);
        m.plate([side(0.36, -0.75, 0.47), side(0.36, 0.60, 0.47), side(0.58, 0.60, 0.47), side(0.62, -0.75, 0.47)], vec3(s * 2.0, 0.5, 0.0), DARK * 1.5);
        // Weißer Streifen
        m.cuboid(side(0.47, -0.05, 0.575), vec3(0.015, 0.04, 0.58), vec3(0.98, 0.95, 0.88));
        // Kotflügel über den Rädern
        for (z, r, w) in [(1.05, 0.44, 0.17), (-1.05, 0.49, 0.20)] {
            for k in 0..5 {
                let a = |k: i32| { let q = 0.25 + k as f32 * 0.53; vec3(0.0, r * q.sin() + 0.36, z + r * q.cos()) };
                let (p, q) = (a(k), a(k + 1));
                let x = Vec3::X;
                m.plate([p + x * s * (0.74 - w), p + x * s * (0.74 + w), q + x * s * (0.74 + w), q + x * s * (0.74 - w)], vec3(s * 0.74, 0.3, z), BODY * 1.02);
                m.plate([p + x * s * (0.74 - w), p + x * s * (0.74 + w), q + x * s * (0.74 + w), q + x * s * (0.74 - w)].map(|v| v - (v - vec3(v.x, 0.3, z)) * 0.03), vec3(s * 0.74, 3.0, z), DARK);
            }
            m_rod(&mut m, vec3(s * 0.35, 0.36, z), vec3(s * 0.72, 0.38, z), 0.04, STEEL);
        }
        // Lampen, Auspuff
        m.rod(vec3(s * 0.30, 0.74, 1.18), vec3(s * 0.30, 0.74, 1.30), 0.10, 0.115, 10, STEEL, 0.1);
        m.disc(vec3(s * 0.30, 0.74, 1.305), Vec3::Z, 0.095, 10, LIGHT, 0.0);
        m.rod(vec3(s * 0.20, 0.52, -1.20), vec3(s * 0.34, 0.86, -1.52), 0.045, 0.055, 7, STEEL * 1.1, 0.1);
        m.cuboid(vec3(s * 0.44, 0.60, -1.30), vec3(0.07, 0.05, 0.03), vec3(0.85, 0.12, 0.10));
        // Überrollkäfig
        let bar = vec3(0.94, 0.93, 0.88);
        let (a, b, c, d) = (vec3(s * 0.54, 0.62, -0.72), vec3(s * 0.46, 1.98, -0.55), vec3(s * 0.42, 1.94, 0.30), vec3(s * 0.52, 0.62, 0.72));
        for (p, q) in [(a, b), (b, c), (c, d), (b, vec3(s * 0.40, 0.70, -1.22))] {
            m_rod(&mut m, p, q, 0.036, bar);
        }
    }
    m.plate([vec3(-0.50, 0.74, 0.75), vec3(0.50, 0.74, 0.75), vec3(0.34, 0.46, 1.42), vec3(-0.34, 0.46, 1.42)], core, BODY);
    m.plate([vec3(-0.34, 0.46, 1.42), vec3(0.34, 0.46, 1.42), vec3(0.30, 0.28, 1.36), vec3(-0.30, 0.28, 1.36)], core, BODY * 0.9);
    m.plate([vec3(-0.16, 0.745, 0.77), vec3(0.16, 0.745, 0.77), vec3(0.11, 0.468, 1.425), vec3(-0.11, 0.468, 1.425)], core, vec3(0.98, 0.95, 0.88));
    m.plate([vec3(-0.50, 0.74, 0.75), vec3(0.50, 0.74, 0.75), vec3(0.58, 0.58, 0.60), vec3(-0.58, 0.58, 0.60)], core, DARK * 1.4);
    m.plate([vec3(-0.60, 0.66, -0.75), vec3(0.60, 0.66, -0.75), vec3(0.52, 0.30, -0.75), vec3(-0.52, 0.30, -0.75)], core, BODY * 0.8);
    for (y, z) in [(1.98, -0.55), (1.94, 0.30)] {
        m_rod(&mut m, vec3(-0.45, y, z), vec3(0.45, y, z), 0.036, vec3(0.94, 0.93, 0.88));
    }
    for x in [-0.27, 0.0, 0.27] {
        m.rod(vec3(x, 2.03, 0.28), vec3(x, 2.03, 0.38), 0.075, 0.085, 8, DARK * 1.6, 0.1);
        m.disc(vec3(x, 2.03, 0.385), Vec3::Z, 0.07, 8, LIGHT, 0.0);
    }
    // Sitz, Motor, Stoßstange, Lenkrad
    let seat = vec3(0.24, 0.42, 0.62);
    m.cuboid(vec3(0.0, 0.52, -0.28), vec3(0.30, 0.09, 0.26), seat);
    m.block(vec3(0.0, 0.85, -0.60), Vec3::X * 0.28, vec3(0.0, 0.32, -0.08), vec3(0.0, 0.015, 0.06), seat * 1.1);
    m.cuboid(vec3(0.0, 0.52, -1.05), vec3(0.26, 0.17, 0.24), STEEL * 0.8);
    m.cuboid(vec3(0.0, 0.74, -1.05), vec3(0.20, 0.06, 0.18), DARK * 1.4);
    for x in [-0.12, 0.12] {
        m.rod(vec3(x, 0.78, -1.05), vec3(x, 0.92, -1.05), 0.055, 0.075, 8, STEEL * 1.2, 0.1);
    }
    m_rod(&mut m, vec3(-0.42, 0.40, 1.52), vec3(0.42, 0.40, 1.52), 0.045, STEEL * 1.2);
    m_rod(&mut m, vec3(-0.42, 0.40, -1.50), vec3(0.42, 0.40, -1.50), 0.045, STEEL * 1.2);
    m.helm(vec3(0.0, 0.98, 0.28), vec3(0.0, -0.45, 0.89), 0.17);
    // Antenne mit Wimpel
    m_rod(&mut m, vec3(0.46, 0.66, -1.1), vec3(0.50, 2.55, -1.25), 0.012, DARK);
    m.block(vec3(0.50, 2.43, -1.42), Vec3::X * 0.008, Vec3::Y * 0.10, Vec3::Z * 0.16, vec3(0.94, 0.26, 0.30));
    m
}

/// Motorboot. Wasserlinie im Ursprung, Bug nach +z.
fn boat() -> Model {
    const HULL: Vec3 = vec3(0.97, 0.96, 0.92);
    const STRIPE: Vec3 = vec3(0.86, 0.20, 0.20);
    const DECK: Vec3 = vec3(0.74, 0.50, 0.28);
    let mut m = Model::default();
    // Spanten: z, halbe Breite, Bordkante, Kimm, Kiel
    let ribs = [(-1.9, 0.76, 0.46, -0.06, -0.26), (-0.8, 0.82, 0.46, -0.08, -0.30), (0.4, 0.80, 0.48, -0.06, -0.30), (1.15, 0.64, 0.54, 0.0, -0.24), (1.7, 0.38, 0.60, 0.12, -0.08), (2.1, 0.03, 0.66, 0.36, 0.22)];
    let core = vec3(0.0, 0.3, 0.0);
    for q in ribs.windows(2) {
        let (a, b) = (q[0], q[1]);
        for s in [-1.0, 1.0] {
            let at = |r: (f32, f32, f32, f32, f32), y: f32, k: f32| vec3(s * r.1 * k, y, r.0);
            let mid = |r: (f32, f32, f32, f32, f32)| r.2 - 0.17;
            m.plate([at(a, a.2, 1.0), at(b, b.2, 1.0), at(b, mid(b), 0.96), at(a, mid(a), 0.96)], core, STRIPE);
            m.plate([at(a, mid(a), 0.96), at(b, mid(b), 0.96), at(b, b.3, 0.80), at(a, a.3, 0.80)], core, HULL);
            m.plate([at(a, a.3, 0.80), at(b, b.3, 0.80), at(b, b.4, 0.0), at(a, a.4, 0.0)], core, HULL * 0.8);
            m_rod(&mut m, at(a, a.2 + 0.01, 1.0), at(b, b.2 + 0.01, 1.0), 0.035, HULL);
            if b.0 < 1.0 {
                m.plate([at(a, a.2, 0.93), at(b, b.2, 0.93), at(b, 0.14, 0.84), at(a, 0.14, 0.84)], vec3(s * 3.0, 0.3, a.0), HULL * 0.88);
            }
        }
    }
    m.cuboid(vec3(0.0, 0.13, -0.6), vec3(0.66, 0.03, 1.28), DECK);
    for k in -4..=4 {
        m.cuboid(vec3(k as f32 * 0.145, 0.162, -0.6), vec3(0.008, 0.004, 1.27), DECK * 0.6);
    }
    // Vordeck mit Scheibe, Spiegel am Heck
    let above = |z: f32, x: f32, y: f32| vec3(x, y, z);
    m.plate([above(0.62, -0.75, 0.50), above(0.62, 0.75, 0.50), above(1.15, 0.63, 0.57), above(1.15, -0.63, 0.57)], Vec3::ZERO, DECK * 1.15);
    m.plate([above(1.15, -0.63, 0.57), above(1.15, 0.63, 0.57), above(1.7, 0.37, 0.63), above(1.7, -0.37, 0.63)], Vec3::ZERO, DECK * 1.05);
    m.plate([above(1.7, -0.37, 0.63), above(1.7, 0.37, 0.63), above(2.1, 0.03, 0.67), above(2.1, -0.03, 0.67)], Vec3::ZERO, DECK * 1.15);
    m.plate([above(0.62, -0.75, 0.50), above(0.62, 0.75, 0.50), above(0.62, 0.68, 0.14), above(0.62, -0.68, 0.14)], vec3(0.0, 0.3, 2.0), HULL * 0.82);
    m.block(vec3(0.0, 0.72, 0.70), Vec3::X * 0.60, vec3(0.0, 0.18, -0.10), vec3(0.0, 0.008, 0.015), vec3(0.62, 0.82, 0.90));
    m_rod(&mut m, vec3(-0.60, 0.905, 0.60), vec3(0.60, 0.905, 0.60), 0.022, STEEL);
    m.cuboid(vec3(0.0, 0.20, -1.88), vec3(0.72, 0.26, 0.04), HULL * 0.92);
    // Sitz, Lenkrad, Außenborder
    let seat = vec3(0.20, 0.50, 0.66);
    m.cuboid(vec3(0.0, 0.34, -0.42), vec3(0.34, 0.09, 0.24), seat);
    m.block(vec3(0.0, 0.62, -0.68), Vec3::X * 0.34, vec3(0.0, 0.24, -0.05), vec3(0.0, 0.01, 0.05), seat * 1.1);
    m.cuboid(vec3(0.0, 0.32, -1.35), vec3(0.62, 0.05, 0.18), seat);
    m.helm(vec3(0.0, 0.82, 0.16), vec3(0.0, -0.40, 0.92), 0.16);
    m.cuboid(vec3(0.0, 0.62, -2.08), vec3(0.17, 0.20, 0.20), DARK * 1.3);
    m.cuboid(vec3(0.0, 0.74, -2.08), vec3(0.175, 0.03, 0.205), STRIPE);
    m.cuboid(vec3(0.0, 0.08, -2.06), vec3(0.05, 0.40, 0.08), STEEL * 0.7);
    // Rettungsring auf dem Vordeck
    for k in 0..12 {
        let p = |k: i32| { let a = Vec2::from_angle(k as f32 / 12.0 * TAU) * 0.20; vec3(a.x, 0.63 + a.y * 0.10, 1.15 + a.y) };
        m.rod(p(k), p(k + 1), 0.055, 0.055, 6, if k / 2 % 2 == 0 { STRIPE } else { HULL }, 0.0);
    }
    m
}

/// Felswand mit Garage. Ursprung am Boden in Tormitte, z zeigt in den Berg; `top`: Höhe des Felsens.
pub fn garage(top: f32) -> Model {
    use crate::drive::{GATE_HALF as W, GATE_HIGH as H, ROCK_DEEP as D, ROCK_HALF as R, ROOM_DEEP};
    let mut m = Model::default();
    let stone = vec3(0.45, 0.43, 0.50);
    let wall = vec3(0.78, 0.76, 0.70);
    // Gestein: Seiten, Rückwand, Decke
    let mut rock = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
        m.cuboid(vec3((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0), vec3((x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0), stone);
    };
    rock(W, R, -1.0, top, 0.0, D);
    rock(-R, -W, -1.0, top, 0.0, D);
    rock(-W, W, -1.0, top, ROOM_DEEP, D);
    rock(-W, W, H, top, 0.0, D);
    // Zerklüftete Vorderseite
    let seed = 71;
    for k in 0..46 {
        let (a, b) = (rnd(k, 1, seed), rnd(k, 2, seed));
        let at = vec3((a * 2.0 - 1.0) * (R + 0.2), b * (top - 0.1), 0.10);
        let r = 0.45 + 0.55 * rnd(k, 3, seed);
        if at.x.abs() - r * 0.9 < W + 0.25 && at.y - r * 0.8 < H + 0.45 {
            continue;
        }
        m.blob(at, vec3(r, r * 0.8, 0.35 + 0.25 * rnd(k, 4, seed)), 0.16, 1, true, stone * (0.84 + 0.30 * rnd(k, 5, seed)), 0.5, k);
    }
    for k in 0..16 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let z = 0.6 + (k / 2) as f32;
        m.blob(vec3(s * R, rnd(k, 6, seed) * top, z), vec3(0.4, 0.9, 0.9), 0.16, 1, true, stone * (0.84 + 0.3 * rnd(k, 7, seed)), 0.5, k);
    }
    // Rahmen, Schild, Lampen
    let frame = vec3(0.34, 0.36, 0.42);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * (W + 0.10), H / 2.0, -0.06), vec3(0.13, H / 2.0, 0.16), frame);
        m.rod(vec3(s * (W + 0.10), H + 0.30, -0.35), vec3(s * (W + 0.10), H + 0.12, -0.35), 0.06, 0.15, 8, vec3(0.98, 0.86, 0.46), 0.0);
        // Wandverkleidung innen
        m.cuboid(vec3(s * (W - 0.02), H / 2.0, 0.4 + ROOM_DEEP / 2.0), vec3(0.03, H / 2.0, ROOM_DEEP / 2.0 - 0.4), wall);
        m.cuboid(vec3(s * (W - 0.06), 0.45, 0.4 + ROOM_DEEP / 2.0), vec3(0.03, 0.08, ROOM_DEEP / 2.0 - 0.4), vec3(0.86, 0.34, 0.20));
    }
    m.cuboid(vec3(0.0, H + 0.14, -0.06), vec3(W + 0.23, 0.14, 0.18), frame);
    m.cuboid(vec3(0.0, H / 2.0, ROOM_DEEP - 0.04), vec3(W, H / 2.0, 0.05), wall * 0.92);
    m.cuboid(vec3(0.0, H - 0.03, 0.4 + ROOM_DEEP / 2.0), vec3(W, 0.03, ROOM_DEEP / 2.0 - 0.4), wall * 0.85);
    m.cuboid(vec3(0.0, 0.0, ROOM_DEEP / 2.0 - 0.1), vec3(W, 0.02, ROOM_DEEP / 2.0 + 0.1), vec3(0.50, 0.50, 0.53));
    // Lichtröhre, Regal mit Kanistern, Reifenstapel
    m.cuboid(vec3(0.0, H - 0.10, 3.4), vec3(0.07, 0.04, 1.1), vec3(1.0, 0.98, 0.86));
    for y in [0.9, 1.5] {
        m.cuboid(vec3(0.0, y, ROOM_DEEP - 0.28), vec3(1.5, 0.03, 0.20), WOOD);
        for k in 0..6 {
            let c = [vec3(0.86, 0.22, 0.18), vec3(0.24, 0.46, 0.78), vec3(0.96, 0.76, 0.20)][(k + y as i32) as usize % 3];
            m.cuboid(vec3(-1.25 + k as f32 * 0.5, y + 0.16, ROOM_DEEP - 0.28), vec3(0.12, 0.10 + 0.05 * rnd(k, 8, seed), 0.10), c);
        }
    }
    for k in 0..3 {
        m.rod(vec3(1.55, 0.02 + k as f32 * 0.2, 5.6), vec3(1.55, 0.2 + k as f32 * 0.2, 5.6), 0.32, 0.32, 12, DARK, 0.1);
    }
    m
}

/// Höhle in einer Felswand, Maße wie die Garage: roher Stein, hinten Tisch mit Fernseher und Konsole.
pub fn cave(top: f32, table: bool) -> Model {
    use crate::drive::{GATE_HALF as W, GATE_HIGH as H, ROCK_DEEP as D, ROCK_HALF as R, ROOM_DEEP, TABLE};
    let mut m = Model::default();
    let stone = vec3(0.45, 0.43, 0.50);
    let deep = vec3(0.30, 0.27, 0.35);
    for (x0, x1, y0, y1, z0, z1) in [(W, R, -1.0, top, 0.0, D), (-R, -W, -1.0, top, 0.0, D), (-W, W, -1.0, top, ROOM_DEEP, D), (-W, W, H, top, 0.0, D)] {
        m.cuboid(vec3((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0), vec3((x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0), stone);
    }
    // Zerklüftete Vorderseite, die Brocken lassen nur ein unregelmäßiges Loch frei
    let seed = 83;
    for k in 0..60 {
        let (a, b) = (rnd(k, 1, seed), rnd(k, 2, seed));
        let at = vec3((a * 2.0 - 1.0) * (R + 0.2), b * (top - 0.1), 0.10);
        let r = 0.45 + 0.55 * rnd(k, 3, seed);
        if at.x.abs() - r * 0.6 < W - 0.15 && at.y - r * 0.6 < H - 0.15 {
            continue;
        }
        m.blob(at, vec3(r, r * 0.8, 0.35 + 0.25 * rnd(k, 4, seed)), 0.18, 1, true, stone * (0.80 + 0.30 * rnd(k, 5, seed)), 0.5, k);
    }
    for k in 0..16 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let z = 0.6 + (k / 2) as f32;
        m.blob(vec3(s * R, rnd(k, 6, seed) * top, z), vec3(0.4, 0.9, 0.9), 0.16, 1, true, stone * (0.84 + 0.3 * rnd(k, 7, seed)), 0.5, k);
    }
    // Innen: dunkler, buckliger Fels und Tropfsteine
    m.cuboid(vec3(0.0, 0.0, ROOM_DEEP / 2.0), vec3(W, 0.02, ROOM_DEEP / 2.0), vec3(0.36, 0.31, 0.30));
    m.cuboid(vec3(0.0, H / 2.0, ROOM_DEEP - 0.02), vec3(W, H / 2.0, 0.04), deep);
    for s in [-1.0, 1.0] {
        m.cuboid(vec3(s * (W - 0.01), H / 2.0, 0.3 + ROOM_DEEP / 2.0), vec3(0.03, H / 2.0, ROOM_DEEP / 2.0 - 0.3), deep);
        for k in 0..14 {
            let q = vec3(s * (W + 0.05), 0.2 + 2.4 * rnd(k, 8, seed), 0.7 + k as f32 * 0.42);
            m.blob(q, vec3(0.22, 0.5, 0.5), 0.2, 1, true, deep * (0.85 + 0.35 * rnd(k, 9, seed)), 0.4, k);
        }
    }
    m.cuboid(vec3(0.0, H - 0.01, 0.3 + ROOM_DEEP / 2.0), vec3(W, 0.03, ROOM_DEEP / 2.0 - 0.3), deep * 0.9);
    for k in 0..16 {
        let q = vec3((rnd(k, 10, seed) * 2.0 - 1.0) * (W - 0.2), H, 0.8 + 5.4 * rnd(k, 11, seed));
        let long = 0.18 + 0.35 * rnd(k, 12, seed);
        m.rod(q, q - Vec3::Y * long, 0.09, 0.01, 6, stone * 0.8, 0.4);
    }
    // Leuchtende Kristalle in den Ecken
    for (x, z, c) in [(-1.65, 6.0, vec3(0.36, 0.95, 0.92)), (1.65, 5.9, vec3(0.92, 0.50, 1.0)), (-1.7, 2.6, vec3(0.92, 0.50, 1.0)), (1.7, 3.2, vec3(0.36, 0.95, 0.92))] {
        for k in 0..4 {
            let lean = vec3(0.10 * (k as f32 - 1.5), 0.0, -0.05 * k as f32);
            let high = 0.22 + 0.10 * (k % 3) as f32;
            m.gem(vec3(x, high * 0.7, z) + lean, Vec3::X * 0.07, Vec3::Y * high + lean, Vec3::Z * 0.07, c);
        }
    }
    if !table {
        return m;
    }
    // Tisch
    let (z, wide, half, high) = TABLE;
    m.cuboid(vec3(0.0, high - 0.03, z), vec3(wide, 0.035, half), WOOD);
    for (x, s) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.cuboid(vec3(x * (wide - 0.08), high / 2.0 - 0.03, z + s * (half - 0.08)), vec3(0.045, high / 2.0 - 0.03, 0.045), WOOD * 0.8);
    }
    // Röhrenfernseher, Bild nach vorn
    let tv = vec3(-0.22, high + 0.33, z + 0.08);
    m.cuboid(tv, vec3(0.42, 0.31, 0.27), vec3(0.45, 0.25, 0.14));
    m.cuboid(tv + vec3(-0.07, 0.0, -0.275), vec3(0.31, 0.255, 0.012), DARK);
    m.cuboid(tv + vec3(-0.07, 0.0, -0.290), vec3(0.27, 0.215, 0.008), vec3(0.16, 0.30, 0.52));
    for (x, y, w, c) in [(-0.20, 0.10, 0.09, vec3(1.0, 0.86, 0.34)), (0.02, 0.10, 0.06, vec3(1.0, 0.86, 0.34)), (-0.07, 0.0, 0.17, vec3(0.42, 0.95, 0.84)), (-0.07, -0.11, 0.24, vec3(0.96, 0.44, 0.60))] {
        m.cuboid(tv + vec3(x, y, -0.300), vec3(w, 0.022, 0.004), c);
    }
    for y in [0.14, 0.02] {
        m.rod(tv + vec3(0.33, y, -0.26), tv + vec3(0.33, y, -0.31), 0.04, 0.035, 8, STEEL, 0.0);
    }
    for s in [-1.0, 1.0] {
        m.rod(tv + Vec3::Y * 0.31, tv + vec3(s * 0.26, 0.72, 0.0), 0.012, 0.008, 5, STEEL, 0.0);
    }
    // Konsole mit Modulschacht, daneben der Knüppel mit rotem Knopf, dazwischen das Kabel
    let box_ = vec3(0.50, high + 0.07, z - 0.02);
    m.cuboid(box_, vec3(0.24, 0.06, 0.17), DARK * 1.3);
    m.cuboid(box_ + vec3(0.0, 0.0, -0.172), vec3(0.24, 0.035, 0.006), WOOD * 1.3);
    m.cuboid(box_ + vec3(0.0, 0.11, 0.05), vec3(0.11, 0.07, 0.03), vec3(0.88, 0.80, 0.62));
    m.cuboid(box_ + vec3(0.0, 0.12, 0.018), vec3(0.08, 0.035, 0.004), vec3(0.24, 0.66, 0.62));
    for k in 0..4 {
        m.cuboid(box_ + vec3(-0.15 + 0.10 * k as f32, 0.065, -0.10), vec3(0.025, 0.012, 0.02), STEEL);
    }
    let stick = vec3(0.30, high + 0.04, z - 0.30);
    m.cuboid(stick, vec3(0.09, 0.035, 0.08), DARK);
    m.rod(stick, stick + Vec3::Y * 0.17, 0.016, 0.022, 6, DARK * 0.7, 0.0);
    m.cuboid(stick + vec3(-0.055, 0.04, -0.045), vec3(0.018, 0.01, 0.018), vec3(0.94, 0.20, 0.16));
    m.rod(stick + vec3(0.09, 0.0, 0.0), box_ + vec3(-0.05, -0.04, -0.17), 0.010, 0.010, 5, DARK * 0.6, 0.0);
    // Sitzkissen
    m.cuboid(vec3(1.35, 0.09, 4.6), vec3(0.28, 0.09, 0.28), vec3(0.80, 0.34, 0.30));
    m
}

/// Sprungturm über dem Wasser. Ursprung auf Höhe der Wasserlinie, z aufs Wasser hinaus.
pub fn tower() -> Model {
    use crate::drive::{DECKS, FLOORS, LADDERS};
    let mut m = Model::default();
    let steel = vec3(0.93, 0.94, 0.95);
    let blue = vec3(0.20, 0.52, 0.80);
    for (n, (x, z, hx, hz, k)) in FLOORS.into_iter().enumerate() {
        let y = DECKS[k];
        if n % 2 == 1 {
            // Sprungbrett mit griffiger Spitze
            m.cuboid(vec3(x, y - 0.05, z), vec3(hx * 0.75, 0.05, hz), steel);
            m.cuboid(vec3(x, y + 0.001, z + 0.1), vec3(hx * 0.62, 0.006, hz - 0.15), blue);
            m.cuboid(vec3(x, y + 0.004, z + hz - 0.35), vec3(hx * 0.62, 0.008, 0.28), vec3(0.95, 0.30, 0.24));
            continue;
        }
        m.cuboid(vec3(x, y - 0.08, z), vec3(hx, 0.08, hz), blue * 1.1);
        for i in 0..(hx * 5.0) as i32 {
            m.cuboid(vec3(x - hx + 0.1 + i as f32 * 0.4, y + 0.003, z), vec3(0.012, 0.006, hz), blue * 0.65);
        }
        // Geländer, hinten mit Lücke für die Leiter, vorn für das Brett
        let ladder = LADDERS[k];
        let board = FLOORS[n + 1];
        let mut rail = |a: Vec3, b: Vec3| {
            for h in [0.5, 0.95] {
                m_rod(&mut m, a + Vec3::Y * h, b + Vec3::Y * h, 0.028, steel);
            }
            for p in [a, b] {
                m_rod(&mut m, p, p + Vec3::Y * 0.95, 0.032, steel);
            }
        };
        let q = |x: f32, z: f32| vec3(x, y, z);
        for s in [-1.0, 1.0] {
            if k == 1 && s < 0.0 {
                // Hier geht es auf die Wasserrutsche
                rail(q(x - hx, z - hz), q(x - hx, -0.30));
                rail(q(x - hx, 0.90), q(x - hx, z + hz));
                continue;
            }
            rail(q(x + s * hx, z - hz), q(x + s * hx, z + hz));
        }
        for (z, gap) in [(z - hz, ladder.0), (z + hz, board.0)] {
            rail(q(x - hx, z), q(gap - 0.5, z));
            rail(q(gap + 0.5, z), q(x + hx, z));
        }
    }
    for (x, z) in [(-1.8, -2.4), (1.8, -2.4), (-1.8, 1.2), (1.8, 1.2)] {
        m.rod(vec3(x, -5.0, z), vec3(x, DECKS[if z > 0.0 { 1 } else { 0 }] - 0.1, z), 0.11, 0.10, 8, steel, 0.1);
    }
    for x in [-1.8, 1.8] {
        m_rod(&mut m, vec3(x, DECKS[0], -1.2), vec3(x, DECKS[1] - 0.1, -1.2), 0.08, steel);
        m_rod(&mut m, vec3(x, 0.3, -2.4), vec3(x, DECKS[0] - 0.2, 1.2), 0.045, steel * 0.9);
    }
    for (k, (x, z)) in LADDERS.into_iter().enumerate() {
        let (lo, hi) = (if k == 0 { -0.6 } else { DECKS[0] }, DECKS[k]);
        for s in [-0.24, 0.24] {
            m_rod(&mut m, vec3(x + s, lo, z + 0.32), vec3(x + s, hi + 0.95, z + 0.32), 0.032, steel);
        }
        let n = ((hi + 0.1 - lo) / 0.30) as i32;
        for i in 1..=n {
            let y = lo + i as f32 * 0.30;
            m_rod(&mut m, vec3(x - 0.24, y, z + 0.32), vec3(x + 0.24, y, z + 0.32), 0.026, blue);
        }
    }
    m
}

impl Model {
    /// Plattgedrücktes Gras im Abdruck des Engels.
    pub fn trampled(&mut self, at: Vec3) {
        self.disc(at + Vec3::Y * 0.045, Vec3::Y, 0.17, 7, vec3(0.13, 0.30, 0.15), 0.0);
    }

    /// Ein Gänseblümchen; `flat`: plattgedrückt.
    pub fn daisy(&mut self, at: Vec3, seed: u32, flat: bool) {
        let a = unit(seed >> 2) * TAU;
        let d = vec3(a.cos(), 0.0, a.sin());
        let h = if flat { 0.03 } else { 0.20 + 0.14 * unit(seed >> 5) };
        let head = at + Vec3::Y * h + d * if flat { 0.12 } else { 0.03 };
        self.rod(at - Vec3::Y * 0.05, head, 0.010, 0.008, 3, STEM, 0.1);
        let n = (Vec3::Y + d * if flat { 0.1 } else { 0.40 }).normalize();
        let r = 0.075 + 0.030 * unit(seed >> 9);
        // Blütenkranz als Stern, darüber die gelbe Mitte
        let (u, w) = (n.any_orthonormal_vector(), n.cross(n.any_orthonormal_vector()));
        let white = vec3(0.80, 0.80, 0.84) * if seed.is_multiple_of(7) { vec3(1.0, 0.86, 0.92) } else { Vec3::ONE };
        let mid = self.vert(head, n, white, 0.0);
        for k in 0..12 {
            let q = Vec2::from_angle(k as f32 / 12.0 * TAU) * r * if k % 2 == 0 { 1.0 } else { 0.62 };
            self.vert(head + u * q.x + w * q.y, n, white, 0.0);
        }
        for k in 0..12 {
            self.i.extend([mid, mid + 1 + k, mid + 1 + (k + 1) % 12]);
        }
        self.disc(head + n * 0.012, n, r * 0.40, 6, vec3(0.94, 0.70, 0.16), 0.0);
    }
}

/// Pfeil mit der Spitze bei `z`, Befiederung hinten.
fn shaft(m: &mut Model, z: f32) {
    m.rod(vec3(0.0, 0.0, z - 0.74), vec3(0.0, 0.0, z - 0.06), 0.011, 0.011, 5, vec3(0.78, 0.62, 0.38), 0.1);
    m.gem(vec3(0.0, 0.0, z - 0.05), Vec3::X * 0.026, Vec3::Y * 0.012, Vec3::Z * 0.055, STEEL * 1.2);
    for a in [0.0f32, 2.1, 4.2] {
        let d = vec3(a.sin(), a.cos(), 0.0);
        m.block(vec3(0.0, 0.0, z - 0.66) + d * 0.030, d * 0.026, d.cross(Vec3::Z) * 0.004, Vec3::Z * 0.065, if a == 0.0 { vec3(0.95, 0.92, 0.86) } else { vec3(0.88, 0.24, 0.22) });
    }
}

/// Schlammfläche mit unregelmäßigem Rand, die dem Boden folgt.
pub fn puddle(r: f32, seed: i32, ground: &dyn Fn(f32, f32) -> f32) -> Model {
    const N: u32 = 32;
    const RINGS: u32 = 7;
    let mut m = Model::default();
    let edge = |k: u32| { let a = k as f32 / N as f32 * TAU; r * (0.90 + 0.09 * (a * 3.0 + seed as f32).sin() + 0.06 * (a * 5.0 + seed as f32 * 2.0).cos()) };
    let mid = m.vert(vec3(0.0, ground(0.0, 0.0) + 0.05, 0.0), Vec3::Y, MIRE, 0.35);
    for q in 1..=RINGS {
        for k in 0..N {
            let l = edge(k) * q as f32 / RINGS as f32;
            let d = Vec2::from_angle(k as f32 / N as f32 * TAU) * l;
            // Der Rand taucht in den Boden ein, dahinter trocknet es heller
            let up = if q == RINGS { -0.03 } else { 0.05 + 0.012 * (rnd(k as i32, q as i32, seed as u32) - 0.5) };
            let color = MIRE * if q >= RINGS - 1 { 1.45 } else { 0.92 + 0.25 * rnd(k as i32 / 3, q as i32, 5) };
            m.vert(vec3(d.x, ground(d.x, d.y) + up, d.y), Vec3::Y, color, 0.35);
        }
    }
    for k in 0..N {
        let n = (k + 1) % N;
        m.i.extend([mid, mid + 1 + k, mid + 1 + n]);
        for q in 0..RINGS - 1 {
            let (a, b) = (mid + 1 + q * N, mid + 1 + (q + 1) * N);
            m.i.extend([a + k, b + k, a + n, a + n, b + k, b + n]);
        }
    }
    // Klumpen am Rand, Blasen und glänzende Pfützen darauf
    for k in 0..9 {
        let d = Vec2::from_angle(k as f32 * 0.7 + rnd(k, seed, 6)) * r * (0.80 + 0.12 * rnd(k, seed, 7));
        let s = 0.09 + 0.09 * rnd(k, seed, 8);
        m.blob(vec3(d.x, ground(d.x, d.y) + 0.03, d.y), vec3(s * 1.4, s * 0.7, s), 0.15, 1, false, MIRE * 1.2, 0.5, k);
    }
    for k in 0..6 {
        let d = Vec2::from_angle(k as f32 * 1.9 + seed as f32) * r * (0.15 + 0.5 * rnd(k, seed, 9));
        let y = ground(d.x, d.y) + 0.062;
        if k % 2 == 0 {
            m.disc(vec3(d.x, y, d.y), Vec3::Y, 0.16 + 0.10 * rnd(k, seed, 10), 9, vec3(0.50, 0.42, 0.38), 0.0);
        } else {
            m.blob(vec3(d.x, y - 0.02, d.y), Vec3::splat(0.07), 0.0, 1, false, MIRE * 1.5, 0.0, k);
        }
    }
    m
}

/// Bank für den Dosenturm: Brett auf zwei Böcken.
pub fn bench() -> Model {
    let s = crate::cans::BENCH;
    let mut m = Model::default();
    for z in [-0.5, 0.5] {
        m.cuboid(vec3(0.0, s.y - 0.03, z * s.z), vec3(s.x, 0.03, s.z * 0.48), WOOD * 1.45);
    }
    for x in [-0.8, 0.8] {
        for z in [-1.0, 1.0] {
            m.rod(vec3(x * s.x, -0.35, z * s.z), vec3(x * s.x, s.y - 0.06, z * s.z * 0.5), 0.035, 0.035, 6, WOOD, 0.3);
        }
        m.cuboid(vec3(x * s.x, 0.34, 0.0), vec3(0.025, 0.035, s.z * 0.8), WOOD * 1.1);
    }
    m.cuboid(vec3(0.0, s.y - 0.11, 0.0), vec3(s.x * 0.8, 0.045, 0.02), WOOD * 1.2);
    m
}

/// Seilrutsche von oben nach unten; oben ein Galgen auf der Plattform, unten ein Pfosten.
pub fn zipline(d: Vec3, high: f32, low: f32) -> Model {
    let mut m = Model::default();
    let sag = |k: f32| d * k - Vec3::Y * 1.1 * k * (1.0 - k);
    for i in 0..24 {
        m.rod(sag(i as f32 / 24.0), sag((i + 1) as f32 / 24.0), 0.024, 0.024, 5, STEEL * 0.9, 0.0);
    }
    for x in [-0.95, 0.95] {
        m.rod(vec3(x, -high, 0.0), vec3(x, 0.10, 0.0), 0.07, 0.06, 8, WOOD * 1.3, 0.4);
    }
    m.rod(vec3(-1.05, 0.05, 0.0), vec3(1.05, 0.05, 0.0), 0.065, 0.065, 8, WOOD * 1.4, 0.4);
    // Pfosten hinter dem Ziel, mit rotem Polster
    let post = d + vec3(0.0, 0.0, -0.9);
    m.rod(d, post + Vec3::Y * 0.1, 0.024, 0.024, 5, STEEL * 0.9, 0.0);
    m.rod(post - Vec3::Y * (low + 1.6), post + Vec3::Y * 0.35, 0.13, 0.11, 9, WOOD * 1.2, 0.5);
    m.rod(post - Vec3::Y * (low - 0.3), post - Vec3::Y * (low - 1.5), 0.21, 0.21, 10, vec3(0.86, 0.26, 0.22), 0.1);
    m
}

/// Geflochtener Zopf, steht frech zur Seite (+x) ab. Farbe spielt keine Rolle.
pub fn braid() -> Model {
    let mut m = Model::default();
    let line = [(0.065, 0.010, 0.046), (0.100, 0.006, 0.050), (0.135, -0.010, 0.050), (0.166, -0.036, 0.046), (0.190, -0.068, 0.040), (0.207, -0.102, 0.032)];
    for (k, (x, y, r)) in line.into_iter().enumerate() {
        // Die Strähnen liegen abwechselnd vorn und hinten
        let z = if k % 2 == 0 { 0.016 } else { -0.016 };
        m.blob(vec3(x, y, z), vec3(r, r, r), 0.10, 2, false, Vec3::ONE, 0.0, k as i32);
    }
    m.rod(vec3(0.207, -0.100, 0.0), vec3(0.222, -0.175, 0.0), 0.030, 0.006, 7, Vec3::ONE, 0.0);
    m
}

/// Querschnitt eines Körpers: Mitte, halbe Breite, Höhe nach oben und nach unten.
pub type Rib = (Vec3, f32, f32, f32);

impl Model {
    /// Glatte Haut über Querschnitte entlang einer Linie in der Ebene x = konstant.
    pub fn loft(&mut self, ribs: &[Rib], steps: usize, sides: u32, color: &dyn Fn(Vec3) -> Vec3, rough: f32) {
        let at = |i: i32| ribs[i.clamp(0, ribs.len() as i32 - 1) as usize];
        let curve = |a: f32, b: f32, c: f32, d: f32, t: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
        let mut fine: Vec<Rib> = Vec::new();
        for i in 0..ribs.len() as i32 - 1 {
            let q = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                let f = |g: &dyn Fn(&Rib) -> f32| curve(g(&q[0]), g(&q[1]), g(&q[2]), g(&q[3]), t);
                fine.push((vec3(f(&|r| r.0.x), f(&|r| r.0.y), f(&|r| r.0.z)), f(&|r| r.1).max(0.004), f(&|r| r.2).max(0.004), f(&|r| r.3).max(0.004)));
            }
        }
        fine.push(at(ribs.len() as i32 - 1));
        let n = fine.len();
        let point = |k: usize, j: u32| {
            let r = fine[k];
            let t = (fine[(k + 1).min(n - 1)].0 - fine[k.saturating_sub(1)].0).normalize_or(Vec3::Z);
            let up = t.cross(Vec3::X);
            let a = Vec2::from_angle(j as f32 / sides as f32 * TAU);
            // Etwas kantiger als eine Ellipse
            let box_ = |v: f32| v.signum() * v.abs().powf(0.86);
            r.0 + Vec3::X * box_(a.x) * r.1 + up * box_(a.y) * if a.y > 0.0 { r.2 } else { r.3 }
        };
        let base = self.v.len() as u32;
        for k in 0..n {
            for j in 0..sides {
                let p = point(k, j);
                let along = point((k + 1).min(n - 1), j) - point(k.saturating_sub(1), j);
                let round = point(k, (j + 1) % sides) - point(k, (j + sides - 1) % sides);
                self.vert(p, round.cross(along), color(p), rough);
            }
        }
        for k in 0..n as u32 - 1 {
            for j in 0..sides {
                let (a, b) = (base + k * sides, base + (k + 1) * sides);
                let l = (j + 1) % sides;
                self.i.extend([a + j, a + l, b + j, a + l, b + l, b + j]);
            }
        }
        // Enden schließen
        for (k, s) in [(0, -1.0), (n - 1, 1.0)] {
            let t = (fine[(k + 1).min(n - 1)].0 - fine[k.saturating_sub(1)].0).normalize_or(Vec3::Z) * s;
            let mid = self.vert(fine[k].0, t, color(fine[k].0), rough);
            let ring = base + k as u32 * sides;
            for j in 0..sides {
                let (a, b) = (ring + j, ring + (j + 1) % sides);
                self.i.extend(if s > 0.0 { [mid, a, b] } else { [mid, b, a] });
            }
        }
    }
}

const PINK: Vec3 = vec3(0.96, 0.70, 0.67);

fn hide(dark: bool) -> Vec3 {
    if dark { vec3(0.17, 0.16, 0.19) } else { vec3(0.62, 0.34, 0.18) }
}

/// Kleiner runder Comicdrache in Teilen; der Rumpf hat die Füße im Ursprung, alles andere sein Gelenk.
fn dragon(m: &mut Model, i: Item) {
    let green = vec3(0.60, 0.80, 0.22);
    let belly = vec3(0.98, 0.92, 0.56);
    let horn = vec3(0.98, 0.62, 0.22);
    let skin = |p: Vec3, low: f32| if p.y < low { belly } else if ((p.x * 31.0).sin() * (p.z * 23.0 + p.y * 17.0).sin()) > 0.72 { green * 0.80 } else { green };
    let spike = |m: &mut Model, at: Vec3, s: f32| m.gem(at, Vec3::X * 0.028 * s, Vec3::Y * 0.125 * s, Vec3::Z * 0.080 * s, horn);
    match i {
        Item::DragonBody => {
            m.loft(&[
                (vec3(0.0, 0.66, -0.60), 0.07, 0.07, 0.08),
                (vec3(0.0, 0.64, -0.50), 0.20, 0.20, 0.22),
                (vec3(0.0, 0.62, -0.26), 0.31, 0.29, 0.32),
                (vec3(0.0, 0.62, 0.02), 0.33, 0.31, 0.35),
                (vec3(0.0, 0.66, 0.28), 0.27, 0.29, 0.32),
                (vec3(0.0, 0.74, 0.46), 0.17, 0.19, 0.22),
                (vec3(0.0, 0.80, 0.54), 0.05, 0.06, 0.08),
            ], 4, 22, &|p| skin(p, if p.x.abs() < 0.17 { 0.50 + 0.25 * (p.z - 0.1).max(0.0) } else { 0.30 }), 0.1);
            for (z, y) in [(0.26, 0.96), (0.08, 0.955), (-0.10, 0.94), (-0.28, 0.92), (-0.44, 0.86)] {
                spike(m, vec3(0.0, y, z), 1.0);
            }
        }
        Item::DragonHead => {
            // Hals
            m.loft(&[
                (vec3(0.0, -0.08, -0.06), 0.15, 0.16, 0.19),
                (vec3(0.0, 0.06, 0.06), 0.135, 0.13, 0.16),
                (vec3(0.0, 0.22, 0.14), 0.12, 0.11, 0.13),
                (vec3(0.0, 0.34, 0.22), 0.11, 0.09, 0.10),
            ], 4, 16, &|p| if p.z > 0.13 + p.y * 0.35 && p.x.abs() < 0.09 { belly } else { skin(p, -9.0) }, 0.1);
            // Oberkopf mit Schnauze, darunter der offene Unterkiefer
            m.loft(&[
                (vec3(0.0, 0.42, 0.04), 0.06, 0.06, 0.06),
                (vec3(0.0, 0.43, 0.12), 0.19, 0.17, 0.15),
                (vec3(0.0, 0.43, 0.28), 0.215, 0.19, 0.13),
                (vec3(0.0, 0.40, 0.46), 0.165, 0.12, 0.075),
                (vec3(0.0, 0.385, 0.62), 0.150, 0.095, 0.050),
                (vec3(0.0, 0.385, 0.74), 0.125, 0.080, 0.045),
                (vec3(0.0, 0.385, 0.79), 0.040, 0.030, 0.020),
            ], 4, 20, &|p| skin(p, -9.0), 0.1);
            m.loft(&[
                (vec3(0.0, 0.31, 0.16), 0.10, 0.05, 0.05),
                (vec3(0.0, 0.265, 0.34), 0.135, 0.030, 0.050),
                (vec3(0.0, 0.225, 0.54), 0.115, 0.022, 0.045),
                (vec3(0.0, 0.205, 0.67), 0.070, 0.018, 0.035),
                (vec3(0.0, 0.200, 0.71), 0.015, 0.010, 0.012),
            ], 3, 14, &|p| if p.y > 0.30 - (p.z - 0.16) * 0.18 && p.z > 0.24 { vec3(0.86, 0.26, 0.30) } else { belly }, 0.0);
            m.blob(vec3(0.0, 0.265, 0.50), vec3(0.05, 0.016, 0.14), 0.0, 1, false, vec3(0.96, 0.44, 0.48), 0.0, 4);
            for s in [-1.0, 1.0] {
                m.blob(vec3(s * 0.135, 0.545, 0.30), vec3(0.075, 0.090, 0.075), 0.0, 2, false, vec3(0.99, 0.99, 0.95), 0.0, 5);
                m.blob(vec3(s * 0.155, 0.548, 0.350), vec3(0.036, 0.060, 0.034), 0.0, 2, false, vec3(0.08, 0.07, 0.10), 0.0, 6);
                m.blob(vec3(s * 0.168, 0.575, 0.380), Vec3::splat(0.012), 0.0, 1, false, Vec3::ONE, 0.0, 7);
                m.blob(vec3(s * 0.135, 0.590, 0.285), vec3(0.084, 0.055, 0.080), 0.0, 2, false, green * 0.9, 0.0, 8);
                m.blob(vec3(s * 0.062, 0.465, 0.735), vec3(0.030, 0.026, 0.030), 0.0, 1, false, green * 0.92, 0.0, 9);
                m.blob(vec3(s * 0.062, 0.475, 0.758), Vec3::splat(0.014), 0.0, 1, false, DARK * 0.6, 0.0, 10);
                m.rod(vec3(s * 0.10, 0.57, 0.12), vec3(s * 0.155, 0.70, 0.02), 0.038, 0.026, 8, horn, 0.0);
                m.rod(vec3(s * 0.155, 0.70, 0.02), vec3(s * 0.165, 0.80, -0.08), 0.026, 0.005, 8, horn * 1.05, 0.0);
                // Zackige Ohren und Zähne
                m.gem(vec3(s * 0.235, 0.44, 0.10), vec3(s * 0.10, 0.05, -0.05), Vec3::Y * 0.055, Vec3::Z * 0.03, horn * 0.95);
                for z in [0.56, 0.68] {
                    m.gem(vec3(s * 0.105, 0.325, z), Vec3::X * 0.016, Vec3::Y * 0.045, Vec3::Z * 0.016, Vec3::ONE);
                }
            }
            for (y, z) in [(0.62, 0.10), (0.50, 0.0), (0.30, 0.0), (0.12, -0.08)] {
                spike(m, vec3(0.0, y, z), 0.8);
            }
        }
        Item::DragonTail => {
            m.loft(&[
                (vec3(0.0, 0.0, 0.10), 0.18, 0.18, 0.19),
                (vec3(0.0, -0.05, -0.12), 0.145, 0.14, 0.15),
                (vec3(0.0, -0.20, -0.42), 0.095, 0.09, 0.10),
                (vec3(0.0, -0.28, -0.72), 0.060, 0.06, 0.06),
                (vec3(0.0, -0.20, -1.00), 0.035, 0.035, 0.035),
                (vec3(0.0, -0.10, -1.12), 0.012, 0.012, 0.012),
            ], 4, 14, &|p| skin(p, -9.0), 0.1);
            for (y, z, s) in [(0.10, -0.16, 0.9), (-0.06, -0.40, 0.75), (-0.18, -0.62, 0.6)] {
                spike(m, vec3(0.0, y, z), s);
            }
            m.gem(vec3(0.0, -0.02, -1.20), Vec3::X * 0.13, Vec3::Y * 0.10, Vec3::Z * 0.13, horn);
        }
        Item::DragonWing => {
            // Drei Finger, dazwischen Haut; zeigt nach +X
            let (elbow, tips) = (vec3(0.46, 0.20, 0.06), [vec3(1.12, 0.20, 0.06), vec3(0.98, 0.06, -0.38), vec3(0.62, -0.02, -0.62)]);
            let root = vec3(0.0, 0.0, -0.36);
            m.rod(Vec3::ZERO, elbow, 0.045, 0.036, 8, green * 0.92, 0.0);
            for t in tips {
                m.rod(elbow, t, 0.030, 0.010, 7, green * 0.92, 0.0);
            }
            m.gem(elbow + vec3(0.0, 0.05, 0.03), Vec3::X * 0.02, Vec3::Y * 0.06, Vec3::Z * 0.02, horn);
            let edge = |a: Vec3, b: Vec3| (a + b) / 2.0 + (elbow - (a + b) / 2.0) * 0.16;
            let web = vec3(0.99, 0.74, 0.34);
            for (a, b) in [(tips[0], tips[1]), (tips[1], tips[2]), (tips[2], root)] {
                let e = edge(a, b);
                for q in [[elbow, a, e, e], [elbow, e, b, b]] {
                    m.plate(q, q[0] + Vec3::Y, web);
                    m.plate(q, q[0] - Vec3::Y, web * 0.94);
                }
            }
            for side in [1.0, -1.0] {
                m.plate([Vec3::ZERO, elbow, root, root], Vec3::Y * side, web);
            }
        }
        _ => {
            m.loft(&[
                (vec3(0.0, 0.16, 0.0), 0.05, 0.08, 0.08),
                (vec3(0.0, 0.05, 0.0), 0.115, 0.15, 0.13),
                (vec3(0.0, -0.12, 0.01), 0.100, 0.115, 0.105),
                (vec3(0.0, -0.32, 0.01), 0.078, 0.085, 0.080),
                (vec3(0.0, -0.45, 0.04), 0.098, 0.135, 0.090),
                (vec3(0.0, -0.52, 0.05), 0.092, 0.130, 0.085),
            ], 3, 14, &|p| skin(p, -9.0), 0.1);
            for x in [-0.055, 0.0, 0.055] {
                m.gem(vec3(x, -0.485, 0.18), Vec3::X * 0.022, Vec3::Y * 0.030, Vec3::Z * 0.045, belly);
            }
        }
    }
}

/// Rumpf mit Widerrist, Hüfthöckern, rundem Bauch, Euter und Schwanz; Hufe im Ursprung, Blick nach +Z.
fn cow_body(m: &mut Model, dark: bool) {
    let spot = hide(dark);
    let fur = |p: Vec3| {
        // Unregelmäßige Flecken mit welligem Rand
        let wave = 0.045 * ((p.z * 13.0).sin() + (p.y * 15.0 + p.x * 9.0).cos());
        let patch = |at: Vec3, r: f32| ((p - at) * vec3(1.0, 1.15, 0.85)).length() < r + wave;
        let on = patch(vec3(0.38, 1.38, 0.50), 0.36) || patch(vec3(-0.36, 1.20, 0.18), 0.35) || patch(vec3(0.36, 1.26, -0.34), 0.34)
            || patch(vec3(-0.28, 1.46, -0.56), 0.33) || patch(vec3(0.20, 1.30, -0.92), 0.22) || patch(vec3(-0.30, 1.10, 0.72), 0.17);
        if on { spot } else if p.y < 0.82 { COW.lerp(PINK, 0.25) } else { COW }
    };
    m.loft(&[
        (vec3(0.0, 1.26, -0.985), 0.07, 0.08, 0.10),
        (vec3(0.0, 1.22, -0.95), 0.20, 0.23, 0.25),
        (vec3(0.0, 1.19, -0.80), 0.32, 0.36, 0.38),
        (vec3(0.0, 1.17, -0.60), 0.385, 0.405, 0.41),
        (vec3(0.0, 1.15, -0.32), 0.385, 0.385, 0.46),
        (vec3(0.0, 1.13, 0.0), 0.425, 0.39, 0.51),
        (vec3(0.0, 1.13, 0.28), 0.415, 0.41, 0.49),
        (vec3(0.0, 1.15, 0.52), 0.355, 0.44, 0.45),
        (vec3(0.0, 1.17, 0.72), 0.29, 0.40, 0.42),
        (vec3(0.0, 1.17, 0.88), 0.20, 0.27, 0.32),
        (vec3(0.0, 1.15, 0.97), 0.07, 0.10, 0.12),
    ], 4, 28, &fur, 0.12);
    for s in [-1.0, 1.0] {
        // Hüfthöcker und Schulterblatt
        m.blob(vec3(s * 0.27, 1.43, -0.60), vec3(0.105, 0.085, 0.13), 0.0, 2, false, fur(vec3(s * 0.33, 1.46, -0.60)), 0.1, 31);
        m.blob(vec3(s * 0.27, 1.18, 0.56), vec3(0.11, 0.26, 0.17), 0.0, 2, false, fur(vec3(s * 0.36, 1.25, 0.56)), 0.1, 32);
    }
    // Euter mit Zitzen
    m.blob(vec3(0.0, 0.76, -0.46), vec3(0.18, 0.15, 0.21), 0.0, 2, false, PINK, 0.0, 23);
    for (x, z) in [(0.085, -0.38), (-0.085, -0.38), (0.085, -0.55), (-0.085, -0.55)] {
        m.rod(vec3(x, 0.66, z), vec3(x * 1.1, 0.57, z), 0.030, 0.020, 7, PINK * 0.92, 0.0);
    }
    // Schwanz mit Quaste
    m.loft(&[
        (vec3(0.0, 1.50, -0.90), 0.05, 0.05, 0.05),
        (vec3(0.0, 1.46, -1.02), 0.042, 0.042, 0.042),
        (vec3(0.0, 1.20, -1.10), 0.030, 0.030, 0.030),
        (vec3(0.0, 0.88, -1.09), 0.024, 0.024, 0.024),
        (vec3(0.0, 0.80, -1.08), 0.045, 0.045, 0.045),
        (vec3(0.0, 0.66, -1.08), 0.075, 0.070, 0.070),
        (vec3(0.0, 0.52, -1.10), 0.012, 0.012, 0.012),
    ], 3, 10, &|p| if p.y < 0.84 { spot } else { COW * 0.96 }, 0.1);
}

/// Hals und Kopf mit großen Comicaugen; Ursprung am Halsansatz, um den er sich senkt.
fn cow_head(m: &mut Model, dark: bool) {
    let spot = hide(dark);
    let neck = |p: Vec3| if ((p - vec3(0.17, 0.16, 0.12)) * vec3(1.0, 1.0, 1.1)).length() < 0.20 + 0.02 * (p.z * 30.0).sin() { spot } else { COW };
    m.loft(&[
        (vec3(0.0, -0.06, -0.22), 0.20, 0.26, 0.30),
        (vec3(0.0, 0.02, -0.02), 0.205, 0.25, 0.32),
        (vec3(0.0, 0.13, 0.14), 0.165, 0.20, 0.25),
        (vec3(0.0, 0.26, 0.29), 0.135, 0.155, 0.18),
        (vec3(0.0, 0.36, 0.40), 0.115, 0.10, 0.13),
    ], 4, 18, &neck, 0.12);
    // Schädel, Nasenrücken, breites Maul: seitlich gefleckt, vorn die Blesse
    let face = |p: Vec3| if p.z > 0.86 { PINK } else if p.z < 0.76 + 0.02 * (p.y * 40.0).sin() && p.x.abs() > 0.045 + 0.02 * (p.z * 25.0).sin() { spot } else { COW };
    m.loft(&[
        (vec3(0.0, 0.395, 0.29), 0.05, 0.05, 0.06),
        (vec3(0.0, 0.40, 0.34), 0.125, 0.105, 0.13),
        (vec3(0.0, 0.375, 0.45), 0.165, 0.140, 0.165),
        (vec3(0.0, 0.325, 0.57), 0.155, 0.130, 0.160),
        (vec3(0.0, 0.265, 0.70), 0.118, 0.100, 0.125),
        (vec3(0.0, 0.215, 0.81), 0.115, 0.088, 0.105),
        (vec3(0.0, 0.185, 0.89), 0.150, 0.098, 0.110),
        (vec3(0.0, 0.170, 0.96), 0.140, 0.085, 0.095),
        (vec3(0.0, 0.165, 1.00), 0.060, 0.035, 0.040),
    ], 4, 24, &face, 0.10);
    let black = vec3(0.07, 0.06, 0.09);
    for s in [-1.0, 1.0] {
        let x = |v: Vec3| vec3(v.x * s, v.y, v.z);
        // Auge: Augapfel, große Pupille, Glanzlicht, schweres Lid
        m.blob(x(vec3(0.128, 0.415, 0.565)), vec3(0.052, 0.066, 0.058), 0.0, 2, false, vec3(0.99, 0.99, 0.97), 0.0, 29);
        m.blob(x(vec3(0.150, 0.410, 0.592)), vec3(0.036, 0.047, 0.040), 0.0, 2, false, black, 0.0, 30);
        m.blob(x(vec3(0.172, 0.432, 0.616)), Vec3::splat(0.013), 0.0, 1, false, Vec3::ONE, 0.0, 31);
        m.blob(x(vec3(0.130, 0.452, 0.560)), vec3(0.060, 0.040, 0.066), 0.0, 2, false, spot * 1.25, 0.0, 32);
        // Hängeohr, innen rosa
        m.loft(&[
            (x(vec3(0.13, 0.44, 0.37)), 0.030, 0.030, 0.030),
            (x(vec3(0.20, 0.435, 0.36)), 0.055, 0.025, 0.025),
            (x(vec3(0.29, 0.405, 0.355)), 0.055, 0.022, 0.022),
            (x(vec3(0.37, 0.355, 0.35)), 0.012, 0.010, 0.010),
        ].map(|r| (r.0, r.1, r.2, r.3)), 1, 6, &|_| spot, 0.1);
        m.blob(x(vec3(0.255, 0.425, 0.36)), vec3(0.125, 0.030, 0.070), 0.0, 2, false, spot, 0.1, 28);
        m.blob(x(vec3(0.262, 0.418, 0.378)), vec3(0.092, 0.022, 0.056), 0.0, 1, false, PINK * 0.95, 0.0, 28);
        // Geschwungenes Horn
        let horn = [vec3(0.085, 0.49, 0.36), vec3(0.165, 0.545, 0.36), vec3(0.205, 0.620, 0.37), vec3(0.185, 0.700, 0.39)];
        for (k, w) in horn.windows(2).enumerate() {
            let c = vec3(0.93, 0.87, 0.72).lerp(vec3(0.40, 0.34, 0.30), k as f32 * 0.4);
            m.rod(x(w[0]), x(w[1]), 0.036 - 0.010 * k as f32, 0.026 - 0.011 * k as f32, 8, c, 0.0);
        }
        m.blob(x(vec3(0.062, 0.205, 0.985)), vec3(0.026, 0.020, 0.016), 0.0, 1, false, vec3(0.50, 0.26, 0.27), 0.0, 33);
        // Mundwinkel
        m.rod(x(vec3(0.0, 0.112, 0.985)), x(vec3(0.085, 0.108, 0.955)), 0.008, 0.008, 5, vec3(0.55, 0.28, 0.29), 0.0);
        m.rod(x(vec3(0.085, 0.108, 0.955)), x(vec3(0.140, 0.140, 0.890)), 0.008, 0.007, 5, vec3(0.55, 0.28, 0.29), 0.0);
    }
    // Haarschopf zwischen den Hörnern
    for (dx, dy, dz, r) in [(0.0, 0.0, 0.0, 0.058), (0.045, -0.012, 0.03, 0.045), (-0.045, -0.012, 0.03, 0.045), (0.0, -0.02, 0.065, 0.040)] {
        m.blob(vec3(dx, 0.505 + dy, 0.40 + dz), vec3(r, r * 0.85, r), 0.12, 2, false, COW * 0.97, 0.3, (r * 1000.0) as i32);
    }
    // Halsband mit Glocke
    let along = vec3(0.0, 0.62, 0.78);
    let ring = vec3(0.0, 0.12, 0.13);
    m.loft(&[(ring - along * 0.035, 0.180, 0.215, 0.268), (ring + along * 0.035, 0.172, 0.205, 0.255)], 1, 20, &|_| vec3(0.84, 0.22, 0.20), 0.0);
    let bell = ring + along.cross(Vec3::X) * -0.285;
    m.rod(bell + Vec3::Y * 0.02, bell - Vec3::Y * 0.10, 0.045, 0.078, 10, vec3(0.96, 0.76, 0.22), 0.0);
    m.blob(bell - Vec3::Y * 0.115, Vec3::splat(0.026), 0.0, 1, false, DARK, 0.0, 3);
}

/// Bein mit Muskel, Gelenk, Fessel und gespaltenem Huf. Oben mit Ursprung an der Hüfte,
/// `shin`: der Teil unter dem Gelenk mit Ursprung dort.
fn cow_leg(m: &mut Model, hind: bool, shin: bool) {
    let ribs: &[Rib] = if hind {
        &[
            (vec3(0.0, 0.36, 0.0), 0.09, 0.15, 0.13),
            (vec3(0.0, 0.18, -0.01), 0.135, 0.20, 0.17),
            (vec3(0.0, -0.02, -0.01), 0.120, 0.165, 0.150),
            (vec3(0.0, -0.18, -0.04), 0.080, 0.100, 0.100),
            (vec3(0.0, -0.33, -0.09), 0.058, 0.062, 0.075),
            (vec3(0.0, -0.42, -0.085), 0.050, 0.052, 0.058),
            (vec3(0.0, -0.58, -0.045), 0.044, 0.046, 0.046),
            (vec3(0.0, -0.67, -0.02), 0.056, 0.056, 0.060),
            (vec3(0.0, -0.73, 0.005), 0.062, 0.070, 0.060),
        ]
    } else {
        &[
            (vec3(0.0, 0.30, 0.0), 0.08, 0.11, 0.10),
            (vec3(0.0, 0.12, 0.0), 0.110, 0.135, 0.120),
            (vec3(0.0, -0.08, 0.0), 0.088, 0.098, 0.095),
            (vec3(0.0, -0.27, 0.0), 0.062, 0.066, 0.064),
            (vec3(0.0, -0.37, 0.005), 0.069, 0.076, 0.062),
            (vec3(0.0, -0.45, 0.0), 0.051, 0.052, 0.050),
            (vec3(0.0, -0.60, 0.0), 0.044, 0.046, 0.046),
            (vec3(0.0, -0.68, 0.0), 0.056, 0.056, 0.060),
            (vec3(0.0, -0.73, 0.012), 0.062, 0.070, 0.060),
        ]
    };
    // Beide Teile enden rund im Gelenk, damit beim Beugen keine Lücke bleibt
    let knee = crate::cow::knee(hind);
    let k = ribs.iter().position(|r| r.0.y <= knee.y + 0.001).unwrap_or(4);
    let part: Vec<Rib> = if shin { ribs[k..].iter().map(|r| (r.0 - knee, r.1, r.2, r.3)).collect() } else { ribs[..=k].to_vec() };
    m.loft(&part, 3, 14, &|_| COW, 0.1);
    let (r, at) = (ribs[k], if shin { Vec3::ZERO } else { knee });
    m.blob(at, vec3(r.1, r.1, (r.2 + r.3) / 2.0) * 0.99, 0.0, 2, false, COW, 0.1, 5);
    if !shin {
        return;
    }
    let z = if hind { 0.005 } else { 0.012 };
    for s in [-1.0, 1.0] {
        m.block(vec3(s * 0.036, -0.760, z + 0.018) - knee, Vec3::X * 0.032, vec3(0.0, 0.042, -0.012), Vec3::Z * 0.074, vec3(0.24, 0.20, 0.20));
    }
}

/// Gestrüpp im Höhleneingang; jeder Hieb lichtet es, am Ende bleiben Reste am Rand.
pub fn thicket(hits: u32) -> Model {
    use crate::drive::{GATE_HALF as W, GATE_HIGH as H};
    let mut m = Model::default();
    const LEAF: [Vec3; 3] = [vec3(0.20, 0.44, 0.20), vec3(0.28, 0.54, 0.22), vec3(0.16, 0.36, 0.20)];
    let seed = 131;
    for k in 0..46 {
        let at = vec3((rnd(k, 1, seed) * 2.0 - 1.0) * (W + 0.35), rnd(k, 2, seed) * (H + 0.1), -0.25 + 0.55 * rnd(k, 3, seed));
        // Von der Mitte her weggehackt
        let left = at.x.abs() + 0.5 * rnd(k, 4, seed);
        if left < hits as f32 / crate::things::HACKS as f32 * (W + 0.25) {
            continue;
        }
        let r = 0.36 + 0.26 * rnd(k, 5, seed);
        m.blob(at, vec3(r, r * 0.85, r * 0.8), 0.22, 1, true, LEAF[k as usize % 3], 0.6, k);
        if k % 5 == 0 {
            m.blob(at - Vec3::Z * r * 0.8, Vec3::splat(0.07), 0.1, 1, false, vec3(0.92, 0.36, 0.52), 0.0, k);
        }
    }
    // Ranken hängen vom Fels
    for k in 0..12 {
        let x = -W + (k as f32 + 0.5) / 12.0 * 2.0 * W;
        if x.abs() < hits as f32 / crate::things::HACKS as f32 * W {
            continue;
        }
        let long = 0.7 + 1.3 * rnd(k, 6, seed);
        m.rod(vec3(x, H + 0.2, -0.30), vec3(x + 0.15 * rnd(k, 7, seed), H - long, -0.45), 0.030, 0.012, 5, vec3(0.30, 0.46, 0.18), 0.4);
    }
    m
}

/// Liftstütze mit Seilen zur nächsten. Ursprung am Boden, z bergauf; `end` -1 Talstation, 1 Bergstation.
pub fn pylon(high: f32, next: Option<Vec3>, side: f32, end: f32) -> Model {
    let mut m = Model::default();
    let (iron, dark) = (vec3(0.30, 0.46, 0.40), vec3(0.20, 0.22, 0.26));
    let z = end * 1.6;
    m.cuboid(vec3(0.0, 0.0, z), vec3(0.45, 0.35, 0.45), vec3(0.60, 0.60, 0.62));
    m.rod(vec3(0.0, 0.0, z), vec3(0.0, high + 0.1, z), 0.22, 0.15, 10, iron, 0.2);
    if end == 0.0 {
        m.cuboid(vec3(0.0, high + 0.16, 0.0), vec3(side + 0.25, 0.07, 0.09), iron);
        for s in [-1.0, 1.0] {
            for k in [-0.35, 0.0, 0.35] {
                m.rod(vec3(s * side - 0.05, high - 0.02, k), vec3(s * side + 0.05, high - 0.02, k), 0.09, 0.09, 8, dark, 0.0);
            }
            m.cuboid(vec3(s * side, high + 0.08, 0.0), vec3(0.03, 0.03, 0.45), dark);
        }
    } else {
        // Umlenkrad, Arm zum Mast und ein Dach darüber
        m.rod(vec3(0.0, high - 0.05, 0.0), vec3(0.0, high + 0.05, 0.0), side, side, 24, dark, 0.1);
        m.rod(vec3(0.0, high + 0.05, 0.0), vec3(0.0, high + 0.10, 0.0), side * 0.86, side * 0.86, 24, vec3(0.86, 0.24, 0.20), 0.1);
        m.cuboid(vec3(0.0, high + 0.20, z / 2.0), vec3(0.12, 0.08, 1.0), iron);
        m.block(vec3(0.0, high + 0.95, z * 0.4), vec3(2.3, 0.0, 0.0), vec3(0.0, 0.06, 0.0), vec3(0.0, -0.18 * end, 2.0), vec3(0.62, 0.30, 0.22));
        for s in [-1.0, 1.0] {
            m.rod(vec3(0.0, high - 0.6, z), vec3(s * 1.7, high + 0.90, z * 0.7), 0.06, 0.06, 6, WOOD, 0.4);
        }
    }
    if let Some(to) = next {
        for s in [-1.0, 1.0] {
            let x = vec3(s * side, 0.0, 0.0);
            m.rod(x + Vec3::Y * (high + 0.07), x + to + Vec3::Y * 0.07, 0.022, 0.022, 4, dark, 0.0);
        }
    }
    m
}

/// Autowrack mit Rost und allen Beulen. Front nach +z.
pub fn wreck(w: &Wreck) -> Model {
    let mut m = Model::default();
    let paint = [vec3(0.24, 0.56, 0.62), vec3(0.80, 0.62, 0.22), vec3(0.70, 0.24, 0.20), vec3(0.30, 0.52, 0.72), vec3(0.34, 0.46, 0.30)][w.seed as usize % 5];
    let rust = vec3(0.46, 0.25, 0.14);
    // Rost sitzt in Flecken, nach unten hin mehr
    let coat = |at: Vec3, k: i32| {
        let blot = |f: f32, s: u32| { let q = (at * f + 40.0).floor(); rnd(q.x as i32 + q.y as i32 * 31, q.z as i32, w.seed ^ s) };
        let much = blot(1.9, 1) * 0.6 + blot(3.7, 2) * 0.4 + (0.6 - at.y) * 0.25;
        if much > 0.66 { rust * (0.85 + 0.3 * rnd(k, 2, w.seed)) } else { paint * (0.94 + 0.10 * rnd(k, 1, w.seed)) }
    };
    let glass = vec3(0.50, 0.66, 0.74);
    // Halbe Breite unten und Dach; Höhen von Schweller, Gürtel, Haube, Dach
    let (x, u) = (0.80, 0.60);
    let (low, belt, nose, roof) = (0.26, 0.86, 0.76, 1.36);
    let mut k = 0;
    let mut panel = |m: &mut Model, c: [Vec3; 4], nu: i32, nv: i32, color: &dyn Fn(Vec3, i32) -> Vec3| {
        for (i, j) in (0..nu).flat_map(|i| (0..nv).map(move |j| (i, j))) {
            let p = |i: i32, j: i32| {
                let (a, b) = (i as f32 / nu as f32, j as f32 / nv as f32);
                c[0].lerp(c[1], a).lerp(c[3].lerp(c[2], a), b)
            };
            let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            k += 1;
            let tint = color((q[0] + q[2]) / 2.0, k);
            for t in [[0, 1, 2], [0, 2, 3]] {
                let v = t.map(|n| m.vert(q[n], Vec3::Y, tint, 0.35));
                m.i.extend(v);
            }
        }
    };
    let fine = 7;
    // Haube, Kofferraum, Dach
    panel(&mut m, [vec3(-x, belt, 0.75), vec3(x, belt, 0.75), vec3(x, nose, 1.85), vec3(-x, nose, 1.85)], fine, 5, &coat);
    panel(&mut m, [vec3(-x, belt, -1.85), vec3(x, belt, -1.85), vec3(x, belt, -1.25), vec3(-x, belt, -1.25)], fine, 3, &coat);
    panel(&mut m, [vec3(-u, roof, -0.95), vec3(u, roof, -0.95), vec3(u, roof, 0.35), vec3(-u, roof, 0.35)], 6, 6, &coat);
    // Front, Heck, Boden
    panel(&mut m, [vec3(-x, low, 1.85), vec3(x, low, 1.85), vec3(x, nose, 1.85), vec3(-x, nose, 1.85)], fine, 3, &coat);
    panel(&mut m, [vec3(-x, low, -1.85), vec3(x, low, -1.85), vec3(x, belt, -1.85), vec3(-x, belt, -1.85)], fine, 3, &coat);
    panel(&mut m, [vec3(-x, low, -1.85), vec3(x, low, -1.85), vec3(x, low, 1.85), vec3(-x, low, 1.85)], 2, 4, &|_, _| DARK);
    // Nach ein paar Schlägen sind die Scheiben raus
    let pane = |_: Vec3, k: i32| if w.hits >= 3 { DARK * 0.8 } else { glass * (0.8 + 0.4 * rnd(k, 3, w.seed)) };
    panel(&mut m, [vec3(-x + 0.08, belt, 0.75), vec3(x - 0.08, belt, 0.75), vec3(u, roof, 0.35), vec3(-u, roof, 0.35)], 6, 4, &pane);
    panel(&mut m, [vec3(-x + 0.08, belt, -1.25), vec3(x - 0.08, belt, -1.25), vec3(u, roof, -0.95), vec3(-u, roof, -0.95)], 6, 4, &pane);
    for s in [-1.0, 1.0] {
        panel(&mut m, [vec3(s * x, low, -1.85), vec3(s * x, low, 0.75), vec3(s * x, belt, 0.75), vec3(s * x, belt, -1.85)], 11, 4, &coat);
        panel(&mut m, [vec3(s * x, low, 0.75), vec3(s * x, low, 1.85), vec3(s * x, nose, 1.85), vec3(s * x, belt, 0.75)], 5, 4, &coat);
        // Seitenscheiben mit Holmen
        let side = |z0: f32, z1: f32, r0: f32, r1: f32| [vec3(s * (x - 0.04), belt, z0), vec3(s * (x - 0.04), belt, z1), vec3(s * u, roof, r1), vec3(s * u, roof, r0)];
        panel(&mut m, side(-1.25, -1.05, -0.95, -0.85), 1, 4, &coat);
        panel(&mut m, side(-1.05, -0.30, -0.85, -0.30), 4, 4, &pane);
        panel(&mut m, side(-0.30, -0.18, -0.30, -0.18), 1, 4, &coat);
        panel(&mut m, side(-0.18, 0.58, -0.18, 0.25), 4, 4, &pane);
        panel(&mut m, side(0.58, 0.75, 0.25, 0.35), 1, 4, &coat);
    }
    for d in &w.dents {
        for v in &mut m.v {
            v.pos = d.bend(v.pos);
        }
    }
    for t in m.i.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|k| m.v[k as usize].pos);
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        // Nach außen, von der Wagenmitte weg
        let n = if n.dot((a + b + c) / 3.0 - vec3(0.0, 0.6, (a.z * 0.6).clamp(-1.1, 1.1))) < 0.0 { -n } else { n };
        for k in t {
            m.v[*k as usize].normal = n;
        }
    }
    // Stoßstangen, Lampen, Räder; eines fehlt
    let mut rest = Model::default();
    for s in [-1.0, 1.0] {
        rest.block(vec3(0.0, 0.40, s * 1.92), vec3(x + 0.03, 0.03 * s, 0.0), Vec3::Y * 0.065, Vec3::Z * 0.05, STEEL * 0.8);
        rest.rod(vec3(s * 0.56, 0.60, 1.80), vec3(s * 0.56, 0.60, 1.88), 0.10, 0.10, 8, vec3(0.95, 0.90, 0.68), 0.1);
        rest.cuboid(vec3(s * 0.62, 0.66, -1.86), vec3(0.11, 0.06, 0.02), vec3(0.66, 0.12, 0.10));
        for (i, z) in [-1.15, 1.18].into_iter().enumerate() {
            if w.seed as usize / 5 % 4 == i + if s > 0.0 { 2 } else { 0 } {
                continue;
            }
            rest.rod(vec3(s * 0.62, 0.27, z), vec3(s * 0.86, 0.27, z), 0.29, 0.29, 12, DARK, 0.1);
            rest.rod(vec3(s * 0.84, 0.27, z), vec3(s * 0.875, 0.27, z), 0.15, 0.13, 8, STEEL * 0.7, 0.4);
        }
    }
    for d in &w.dents {
        for v in &mut rest.v {
            v.pos = d.bend(v.pos);
        }
    }
    m.append(&rest, Mat4::IDENTITY);
    m
}

/// Fell der Ziege
const COW: Vec3 = vec3(0.96, 0.95, 0.91);
const GOAT: Vec3 = vec3(0.93, 0.90, 0.83);

const KINDS: [PropKind; 15] = [
    PropKind::Tree, PropKind::Fruit, PropKind::Autumn, PropKind::Pine, PropKind::Bush, PropKind::Flower, PropKind::Grass, PropKind::Rock, PropKind::Reed, PropKind::Stump, PropKind::Lily, PropKind::Weed, PropKind::Kelp, PropKind::Pebbles, PropKind::Boulder,
];

pub fn small(kind: PropKind) -> bool {
    !matches!(kind, PropKind::Tree | PropKind::Fruit | PropKind::Autumn | PropKind::Pine)
}

/// Größe eines einzelnen Exemplars.
pub fn scale(p: &Prop) -> f32 {
    let k = (p.seed >> 9 & 7) as f32 * 0.05;
    if p.kind == PropKind::Boulder { 0.7 + 3.0 * k } else if small(p.kind) { 0.75 + k } else { 1.0 + k }
}

/// Blüte `k` einer Blume, ohne Größe und Drehung
pub fn bloom(seed: u32, k: i32) -> Vec3 {
    let v = (seed % 3) as i32;
    let a = k as f32 * 2.2 + v as f32;
    vec3(a.cos() * 0.34 + (a * 3.0).cos() * 0.07, 0.42 + ((v + k * 3) % 5) as f32 * 0.07, a.sin() * 0.34 + (a * 3.0).sin() * 0.07)
}

pub fn turn(p: &Prop) -> Quat {
    Quat::from_rotation_y((p.seed >> 13 & 63) as f32 / 64.0 * TAU)
}

/// Alle Vorlagen: Art, Variante 0..3, Genauigkeit 0 (fern) oder 1 (nah).
pub struct Library(Vec<Model>);

impl Library {
    pub fn new() -> Self {
        Library(KINDS.into_iter().flat_map(|k| (0..3).flat_map(move |v| (0..2).map(move |f| build(k, v, 1 + f)))).collect())
    }

    pub fn index(kind: PropKind, seed: u32) -> usize {
        KINDS.iter().position(|k| *k == kind).unwrap_or(0) * 3 + seed as usize % 3
    }

    pub fn get(&self, index: usize, near: bool) -> &Model {
        &self.0[index * 2 + near as usize]
    }

    pub fn len(&self) -> usize {
        self.0.len() / 2
    }

    /// Fasst die großen oder kleinen Gewächse eines Landschaftsstücks zusammen.
    pub fn chunk(&self, c: &Chunk, origin: Vec2, want_small: bool, near: bool) -> Model {
        let mut m = Model::default();
        for p in c.props.iter().filter(|p| p.kind != PropKind::Gone && small(p.kind) == want_small) {
            let at = p.pos - vec3(origin.x, 0.05, origin.y);
            m.append(self.get(Self::index(p.kind, p.seed), near), Mat4::from_scale_rotation_translation(Vec3::splat(scale(p)), turn(p), at));
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jede Vorlage ist ein echter Körper mit Ausdehnung in allen drei Richtungen.
    /// Die Liste steht in der Reihenfolge der Aufzählung, sonst werden Modelle vertauscht gezeichnet.
    #[test]
    fn items_are_in_order() {
        ITEMS.iter().enumerate().for_each(|(k, i)| assert_eq!(*i as usize, k));
    }

    #[test]
    fn every_model_is_solid() {
        let lib = Library::new();
        for k in 0..lib.len() {
            for near in [false, true] {
                let m = lib.get(k, near);
                assert!(m.i.iter().all(|i| (*i as usize) < m.v.len()) && m.i.len().is_multiple_of(3));
                let lo = m.v.iter().fold(Vec3::splat(9.0), |a, p| a.min(p.pos));
                let hi = m.v.iter().fold(Vec3::splat(-9.0), |a, p| a.max(p.pos));
                let d = hi - lo;
                assert!(d.min_element() > 0.35, "{:?} ist flach: {d}", KINDS[k / 3]);
                assert!(m.v.iter().all(|p| p.pos.is_finite() && (p.normal.length() - 1.0).abs() < 0.01));
                if near {
                    println!("{:?} {}: {d:.1} m, {} Dreiecke", KINDS[k / 3], k % 3, m.i.len() / 3);
                }
            }
        }
    }
}
