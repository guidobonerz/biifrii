//! Ranken, die vom Rand der Schluchten an der Wand herunterwachsen. Reiner Schmuck.

use crate::mine::unit;
use crate::models::Model;
use crate::world::{CHUNK, WATER, World, hash, smooth};
use macroquad::math::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Ab dieser Tiefe gilt ein Abgrund als Schlucht.
const DEEP: f32 = 4.5;
/// Abstand der Stützpunkte
const STEP: f32 = 0.38;

fn up3(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, y, p.y)
}

/// Eine Ranke: Punkte vom Boden über die Kante die Wand hinab, und die Richtung aus der Wand.
struct Strand {
    pts: Vec<Vec3>,
    out: Vec2,
    top: f32,
    seed: u32,
}

/// Alle Ranken, die in diesem Landschaftsstück wurzeln.
fn strands(w: &World, key: (i32, i32)) -> Vec<Strand> {
    let mut all = Vec::new();
    for (i, j) in (0..CHUNK).flat_map(|i| (0..CHUNK).map(move |j| (i, j))) {
        let (x, z) = (key.0 * CHUNK + i, key.1 * CHUNK + j);
        let edge = w.point(x, z);
        if edge.h < 1.0 || edge.rim - edge.h > 0.15 {
            continue;
        }
        let near = [(2, 0), (-2, 0), (0, 2), (0, -2)];
        if !near.iter().any(|(a, b)| edge.h - w.point(x + a, z + b).h > DEEP) {
            continue;
        }
        let k = hash(x, z, w.seed ^ 0x7e1d);
        // Mal dicht an dicht, mal kahle Wand
        let lush = unit(hash(x.div_euclid(7), z.div_euclid(7), w.seed ^ 0x7e1e));
        if unit(k) > 0.20 + 0.80 * lush {
            continue;
        }
        let root = vec2(x as f32, z as f32) + (vec2(unit(k >> 5), unit(k >> 9)) - 0.5) * 0.7;
        let low = |d: Vec2, l: f32| { let q = root + d * l; w.height(q.x, q.y) };
        let out = (0..16).map(|a| Vec2::from_angle(a as f32 / 16.0 * TAU)).min_by(|a, b| (low(*a, 1.2) + low(*a, 2.0)).total_cmp(&(low(*b, 1.2) + low(*b, 2.0)))).unwrap();
        let floor = low(out, 2.0);
        let foot = low(out, 2.6);
        // Nur echte Schluchten und die Ufer des Wildwassers, keine Tafelberge
        let gorge = { let q = root + out * 2.0; let (h, rim, _) = w.sample(q.x, q.y); rim - h > DEEP };
        let river = w.river.as_ref().is_some_and(|r| r.off(root) < 9.0);
        let y = w.height(root.x, root.y);
        // Gewurzelt wird oben auf der Kante, nicht mitten in der Wand
        let level = [0.7, 1.4].iter().all(|l| (low(-out, *l) - y).abs() < 0.7);
        if y - floor < DEEP || !(gorge || river) || !level {
            continue;
        }
        let long = (2.0 + 8.0 * unit(k >> 13) * (0.5 + 0.5 * lush)).min(y - floor.min(foot).max(WATER) - 0.4);
        let phase = unit(k >> 17) * TAU;
        let mut pts = vec![up3(root - out * 0.55, low(-out, 0.55) + 0.03), up3(root - out * 0.2, low(-out, 0.2) + 0.05)];
        for n in 0..=(long / STEP) as i32 {
            let down = n as f32 * STEP;
            let side = out.perp() * (0.16 * (down * 1.3 + phase).sin() - 0.16 * phase.sin());
            let mut s = 0.0;
            // So weit vor, bis die Wand unter dieser Höhe liegt
            while s < 3.0 && { let q = root + side + out * (s + 0.06); w.height(q.x, q.y) > y - down + 0.02 } {
                s += 0.04;
            }
            // Wo die Wand zurückweicht, hört die Ranke auf
            let p = root + side + out * (s + 0.06);
            let back = p - out * 0.40;
            if s >= 3.0 || w.height(back.x, back.y) < y - down - 0.2 {
                break;
            }
            pts.push(up3(p, y - down + 0.03));
        }
        // Baumstumpf, Seil und Höhleneingang bleiben frei
        let clear = |p: &Vec3| w.bald.iter().all(|(q, r)| q.distance(vec2(p.x, p.z)) > *r);
        if pts.len() > 5 && pts.iter().all(clear) {
            all.push(Strand { pts, out, top: y, seed: k });
        }
    }
    all
}

/// Ranken eines Stücks, relativ zu `origin`; aus der Ferne mit weniger, größeren Blättern.
pub fn model(w: &World, key: (i32, i32), near: bool) -> Model {
    let mut m = Model::default();
    let origin = vec3((key.0 * CHUNK) as f32, 0.0, (key.1 * CHUNK) as f32);
    for t in strands(w, key) {
        let green = [vec3(0.22, 0.48, 0.17), vec3(0.30, 0.54, 0.18), vec3(0.17, 0.42, 0.22), vec3(0.50, 0.30, 0.14)][[0, 1, 2, 0, 1, 2, 1, 3][(t.seed >> 21) as usize % 8]];
        let bloom = (t.seed >> 24).is_multiple_of(3).then(|| if t.seed >> 27 & 1 == 0 { vec3(0.84, 0.80, 0.86) } else { vec3(0.58, 0.28, 0.72) });
        let (out, side) = (up3(t.out, 0.0), up3(t.out.perp(), 0.0));
        let n = t.pts.len() - 1;
        // In der Tiefe wird es dunkel wie an der Wand
        let shade = |y: f32| Vec3::ONE.lerp(vec3(0.20, 0.20, 0.32), 0.85 * smooth(0.5, 9.0, t.top - y));
        let jump = if near { 1 } else { 3 };
        // Ein Polster an der Kante, aus dem die Ranke quillt
        let lip = t.pts[2] - origin;
        m.blob(lip - out * 0.05, vec3(0.30, 0.17, 0.30) * (0.8 + 0.5 * unit(t.seed >> 3)), 0.25, if near { 2 } else { 1 }, true, green * 0.95, 1.0, t.seed as i32 & 63);
        for i in (0..n).step_by(jump) {
            let (a, b) = (t.pts[i] - origin, t.pts[(i + jump).min(n)] - origin);
            let thin = |i: usize| 0.034 * (1.0 - 0.75 * i as f32 / n as f32);
            m.rod(a, b, thin(i), thin((i + jump).min(n)), if near { 4 } else { 3 }, vec3(0.30, 0.30, 0.14) * shade(a.y), 0.0);
            for l in 0..if near { 8 } else { 5 } {
                let h = hash(i as i32, l, t.seed);
                let size = (0.15 + 0.11 * unit(h)) * if near { 1.0 } else { 1.5 } * (1.0 - 0.45 * i as f32 / n as f32);
                let at = a.lerp(b, unit(h >> 6)) + out * 0.03;
                // Spitzes Blatt, das seitlich absteht und nach unten hängt
                let s = if l % 2 == 0 { 1.0 } else { -1.0 };
                let tip = (side * s * (0.5 + 0.6 * unit(h >> 10)) + out * (0.25 + 0.5 * unit(h >> 14)) - Vec3::Y * (0.2 + 0.7 * unit(h >> 18))).normalize() * size;
                let wide = tip.cross(out).normalize_or(Vec3::Y) * size * 0.48;
                let c = green * (0.78 + 0.40 * unit(h >> 12)) * shade(at.y);
                m.plate([at, at + tip * 0.45 + wide, at + tip * 1.25, at + tip * 0.45 - wide], at - out - Vec3::Y * 0.6, c);
                if let Some(c) = bloom.filter(|_| near && l == 0 && i > 1 && h >> 22 & 3 == 0) {
                    m.blob(at + out * 0.07 - Vec3::Y * 0.02, Vec3::splat(0.055), 0.2, 1, false, c * shade(at.y), 0.0, i as i32);
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::world::chunk_of;

    /// An den Schluchten hängen Ranken dicht vor der Wand; Seil und Höhleneingang bleiben frei.
    #[test]
    fn tendrils_hang_on_the_walls() {
        let mut most = 0;
        for seed in 0..5 {
            let g = Game::new(seed);
            let (mut n, mut long) = (0, 0.0f32);
            for l in &g.things.ledges {
                let (cx, cz) = chunk_of(l.stump.x, l.stump.z);
                for t in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (cx + i, cz + j))).flat_map(|k| strands(&g.world, k)) {
                    n += 1;
                    for p in &t.pts {
                        assert!(p.distance(l.mouth) > 1.2 && p.distance(l.stump) > 1.5, "Welt {seed}: Ranke im Weg bei {p}");
                        let gap = p.y - g.world.height(p.x, p.z);
                        assert!(gap > -0.1, "Welt {seed}: Ranke {gap} m im Fels bei {p}");
                        let back = vec2(p.x, p.z) - t.out * 0.40;
                        assert!(gap < 0.3 || g.world.height(back.x, back.y) > p.y - 0.3, "Welt {seed}: Ranke hängt frei bei {p}");
                    }
                    long = long.max(t.top - t.pts.last().unwrap().y);
                }
            }
            println!("Welt {seed}: {n} Ranken, bis {long:.1} m, von 8");
            assert!(g.things.ledges.is_empty() || (n >= 15 && long > 4.0), "Welt {seed}: {n} Ranken bis {long} m");
            let (cx, cz) = chunk_of(g.things.ledges[0].stump.x, g.things.ledges[0].stump.z);
            let t = std::time::Instant::now();
            let (a, b) = (model(&g.world, (cx, cz), true), model(&g.world, (cx, cz), false));
            println!("{} und {} Dreiecke in {:?}, von 8", a.i.len() / 3, b.i.len() / 3, t.elapsed());
            most = most.max(a.i.len() / 3);
            assert!(a.v.iter().all(|v| v.pos.is_finite()) && b.i.len() <= a.i.len());
        }
        assert!(most > 500 && most < 60_000, "{most} Dreiecke");
    }
}
