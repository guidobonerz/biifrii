//! 3D-Darstellung in niedriger Auflösung, dadurch grobe Pixel.
//! Alle Punkte werden relativ zur Kamera gerechnet, damit auch weit weg nichts zittert.

use crate::drive::Ride;
use crate::fishing::{FORCES, PHASES};
use crate::game::{Bits, Game, VIEW};
use crate::sports::{BOARD, GOAL_DEEP, GOAL_HALF, GOAL_HIGH, RING_H, RING_R};
use crate::hero::{Held, Hero};
use crate::paint::{self, Decal};
use crate::sports::Act;
use crate::models::{self, Item, Library, Model, PropVert};
use crate::textures::{self as tex, ATLAS, Area};
use crate::things::{DIGS, HALF, Kind};
use crate::world::{CHUNK, PropKind, Site, WATER, World};
use macroquad::math::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use macroquad::miniquad::*;
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy)]
struct GroundVert {
    pos: Vec3,
    normal: Vec3,
    /// Tiefe unter dem Schluchtrand bzw. Wassertiefe.
    depth: f32,
    /// Golfgrün, Basketballfeld
    turf: Vec2,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vert {
    pos: Vec3,
    uv: Vec2,
    /// Helligkeit, Deckkraft
    tint: Vec2,
}

#[repr(C)]
struct Uniforms {
    mvp: Mat4,
    offset: Vec4, // xyz: Lage relativ zur Kamera, w: Zeit
    night: Vec4,
    shade: Vec4,
}

#[repr(C)]
struct PropUniforms {
    mvp: Mat4,
    /// Lage relativ zur Kamera
    model: Mat4,
    /// Figur relativ zur Kamera, w: Abstand
    hero: Vec4,
    /// Deckkraft, Sichtweite
    info: Vec4,
    /// Dunkelheit, dann Lichtschein (rot, grün, blau)
    night: Vec4,
    /// Dämmerlicht unter den Kronen des Urwalds (x: 0..1)
    shade: Vec4,
    /// Uhr für die Strömung
    tide: Vec4,
    /// Welle durch den Körper, siehe `spine.rs`
    wave: Vec4,
}

#[repr(C)]
struct SkyUniforms {
    forward: Vec4, // w: Zeit
    right: Vec4,   // mit Bildbreite skaliert
    up: Vec4,
    eye: Vec4,
    night: Vec4,
    shade: Vec4,
}

struct Mesh {
    bind: Bindings,
    n: i32,
}

struct Batch {
    v: Vec<Vert>,
    i: Vec<u32>,
    bind: Bindings,
    cap: (usize, usize),
}

/// Gewächse eines Landschaftsstücks: Bäume nah und fern, Kleines.
struct Plants {
    rev: u32,
    trees: Mesh,
    far_trees: Mesh,
    small: Mesh,
}

const SMALL_FAR: f32 = 50.0;

pub struct Renderer {
    props: Pipeline,
    lib: Library,
    /// Einzelne Vorlagen für Steine und fallende Bäume
    single: Vec<Mesh>,
    items: Vec<Mesh>,
    /// Der Drache wird in jedem Bild neu gebogen
    dragon: crate::dragon::Dragon,
    drake: Mesh,
    /// Barsch und Karpfen in allen Phasen des Schwanzschlags
    fish: Vec<Mesh>,
    /// Mauern, Wracks und Brücken: Zustand und Körper, nach Ort
    built: HashMap<(u8, u32, u32), (u32, Mesh)>,
    plants: HashMap<(i32, i32), Plants>,
    ground: Pipeline,
    water: Pipeline,
    things: Pipeline,
    sky: Pipeline,
    sky_bind: Bindings,
    tiles: TextureId,
    body: Hero,
    /// Zweite Figur bei der Auswahl
    twin: Hero,
    held: Vec<Held>,
    chunks: HashMap<(i32, i32), (Mesh, Option<Mesh>, u32)>,
    batch: Batch,
    hero: Batch,
    /// Dieselbe Figur in Badesachen
    suit: Batch,
    pilot: Batch,
    winter: Batch,
    /// Durchscheinendes Licht, das nichts verdeckt
    beams: Batch,
    glare: Pipeline,
    /// Alltag, Badesachen, Flieger, Winter: Junge und Mädchen, je sauber und voller Schlamm
    skins: [[TextureId; 4]; 4],
    /// Form der Zöpfe und Haarstellen in den Texturen für Alltag und Badesachen
    braid: Model,
    strands: [Vec<Vec2>; 2],
    /// Teile des Kinderzimmers
    den: Vec<Mesh>,
    cave: Vec<Mesh>,
    /// Labyrinth und Stollen, gebaut für diese Welt
    mine: (u32, Vec<Mesh>),
    /// Edelsteinhöhle: Welt und Nummer
    geode: ((u32, usize), Vec<Mesh>),
    office: Vec<Mesh>,
    garage: Vec<Mesh>,
    glow: Vec<Mesh>,
    nest: Vec<Mesh>,
    moon: Vec<Mesh>,
    target: Option<(RenderPass, TextureId, TextureId)>,
    pub size: (u32, u32),
    /// Zu dieser Welt gehören die gespeicherten Körper.
    seed: u32,
}

const COMMON: &str = r#"#version 100
precision highp float;
float b2(vec2 a) { a = floor(a); return fract(a.x / 2.0 + a.y * a.y * 0.75); }
float bayer(vec2 a) { return b2(0.5 * a) * 0.25 + b2(a) + 0.03; }
const vec3 HAZE = vec3(0.80, 0.90, 0.93);
uniform vec4 night;
uniform vec4 shade;
// night.x über 1.5: Kamera unter Wasser; je 2 mehr ist es ein Vierundsechzigstel näher an der Tiefsee
#define DARK mod(night.x, 2.0)
#define ABYSS (clamp(floor(night.x * 0.5) - 1.0, 0.0, 64.0) / 64.0)
float away = 60.0;
// Mondlicht: blasser und blau, in der Dämmerung warm; Feuerwerk hellt auf
vec3 lit(vec3 c) {
    float g = dot(c, vec3(0.3, 0.6, 0.1));
    vec3 moon = mix(vec3(g), c, 0.62) * vec3(0.29, 0.38, 0.62);
    vec3 q = mix(c, moon, DARK) * mix(vec3(1.0), vec3(1.30, 0.98, 0.80), 4.0 * DARK * (1.0 - DARK));
    vec3 glow = c * night.yzw * 0.55;
    if (shade.x > 0.0 && night.x < 1.5) {
        // Im Urwald: grünliches Dämmerlicht, zwischen den Stämmen hängt Dunst
        q *= mix(vec3(1.0), vec3(0.50, 0.60, 0.52), shade.x);
        q = mix(q, vec3(0.34, 0.45, 0.38) * (1.0 - 0.72 * DARK), smoothstep(7.0, 75.0, away) * 0.72 * shade.x);
    }
    if (night.x < 1.5) return q + glow;
    // Unten bleibt nur das eigene Licht, und das reicht nicht weit
    float deep = ABYSS;
    q = q * (1.0 - 0.97 * deep) + glow * mix(1.0, exp(-away * 0.125), deep);
    q = mix(q * vec3(0.62, 0.92, 1.0), vec3(0.10, 0.40, 0.54) * (1.0 - 0.65 * DARK) * (1.0 - 0.98 * deep), smoothstep(1.0, 26.0 + 8.0 * deep, away));
    return q;
}
"#;

const GROUND_VS: &str = r#"#version 100
attribute vec3 pos; attribute vec3 normal; attribute float depth; attribute vec2 turf;
uniform mat4 mvp; uniform vec4 offset;
varying highp vec3 p; varying highp vec3 n; varying highp float d; varying highp float dist; varying highp vec2 tf;
void main() {
    tf = turf; p = pos; n = normal; d = depth;
    vec3 v = pos + offset.xyz;
    dist = length(v);
    gl_Position = mvp * vec4(v, 1.0);
}"#;

const GROUND_FS: &str = r#"
varying vec3 p; varying vec3 n; varying float d; varying float dist; varying vec2 tf;
uniform vec4 offset; uniform sampler2D tiles;
void main() {
    away = dist;
    vec3 m = normalize(n);
    vec2 uv = p.xz;
    if (m.y < 0.62) uv = abs(m.x) > abs(m.z) ? vec2(p.z, -p.y) : vec2(p.x, -p.y);
    vec2 t = (floor(fract(uv * 0.5) * 32.0) + 0.5) / 32.0;
    float r = texture2D(tiles, vec2(t.x * 0.25, t.y)).a;
    // Welche Kachel: Sand am Ufer, Gras, Erde an Hängen, Fels an Wänden
    float e = m.y + (r - 0.5) * 0.16;
    float kind = e > 0.80 ? 0.0 : (e > 0.68 ? 1.0 : 2.0);
    if (d > 0.7 + r) kind = 2.0;
    if (p.y < 0.35 + r * 0.6 && kind < 2.0) kind = 3.0;
    vec3 c = texture2D(tiles, vec2((t.x + kind) * 0.25, t.y)).rgb;
    vec3 avg = kind < 0.5 ? vec3(0.35, 0.63, 0.26) : (kind < 1.5 ? vec3(0.50, 0.33, 0.22) : (kind < 2.5 ? vec3(0.47, 0.44, 0.48) : vec3(0.87, 0.77, 0.54)));
    c = mix(c, avg, smoothstep(14.0, 45.0, dist) * 0.85);
    // Große, sanfte Farbflecken im Gras
    if (kind < 0.5) c *= 0.95 + 0.10 * step(0.5, fract(sin(floor(p.x / 2.0) * 1.7 + floor(p.z / 2.0) * 2.9) * 7.3) + (r - 0.5) * 0.6);
    if (kind < 0.5 && tf.x > 0.5) c = mix(vec3(0.50, 0.80, 0.36), vec3(0.45, 0.75, 0.33), step(0.5, fract((p.x + p.z) * 0.5))) * (0.97 + 0.06 * r);
    else if (kind < 0.5 && tf.x > 0.25) c = vec3(0.36, 0.64, 0.28);
    if (kind < 0.5 && tf.y > 0.5) c = vec3(0.80, 0.46, 0.30) * (0.90 + 0.16 * r);
    // Waldboden: Moospolster, dazwischen Laub und Erde
    if (kind < 1.5 && tf.y < -0.02) {
        float spot = sin(p.x * 0.55 + sin(p.z * 0.40) * 2.0) + sin(p.z * 0.63 + sin(p.x * 0.35) * 2.0) + (r - 0.5) * 1.6;
        vec3 wood = spot > 0.15 ? vec3(0.24, 0.37, 0.13) : (r > 0.62 ? vec3(0.46, 0.29, 0.14) : vec3(0.30, 0.22, 0.14));
        c = mix(c, wood * (0.84 + 0.32 * r), step(r * 0.9, -tf.y));
    }
    // Schnee, am Rand ausgefranst
    if (m.y > 0.62 && -tf.x > 0.5 + (r - 0.5) * 0.7) c = mix(vec3(0.84, 0.90, 0.98), vec3(0.94, 0.96, 0.99), step(0.35, r));
    float l = clamp(dot(m, normalize(vec3(0.55, 0.75, 0.35))), 0.0, 1.0);
    l = floor(l * 6.0 + bayer(gl_FragCoord.xy)) / 6.0;
    c *= mix(vec3(0.66, 0.62, 0.78), vec3(1.12, 1.08, 0.98), l);
    c = mix(c, c * vec3(0.16, 0.14, 0.26), smoothstep(0.5, 9.0, d));
    // Unter dem Wasserspiegel blau; d < 0: so weit ist der See abgelaufen. Schluchten bleiben trocken
    float below = min(d, 0.0) - p.y;
    if (below > 0.0 && d < 1.0) c = mix(c, vec3(0.16, 0.42, 0.56), smoothstep(0.0, 4.5, below) * 0.8);
    c = mix(c, HAZE, smoothstep(50.0, FOG, dist + bayer(gl_FragCoord.xy) * 6.0));
    gl_FragColor = vec4(lit(c), 1.0);
}"#;

const WATER_FS: &str = r#"
varying vec3 p; varying vec3 n; varying float d; varying float dist; varying vec2 tf;
uniform vec4 offset; uniform sampler2D tiles;
float rnd(vec2 t) { vec2 k = floor(fract(t) * 32.0) + 0.5; return texture2D(tiles, vec2(k.x / 128.0, k.y / 32.0)).a; }
void main() {
    away = dist * 0.5;
    float time = offset.w;
    vec2 q = floor(p.xz * 10.0) / 10.0;
    const float W = 0.19634954; // Welle passt genau in einen Chunk
    float wave = sin(q.x * W * 4.0 + time * 1.3) + sin(q.y * W * 5.0 - time * 1.1) + sin((q.x + q.y) * W * 7.0 + time * 1.9);
    float dep = d + wave * 0.03;
    if (d < 0.0) discard;
    vec3 c = mix(vec3(0.36, 0.76, 0.84), vec3(0.13, 0.42, 0.68), smoothstep(0.2, 3.5, dep + (bayer(gl_FragCoord.xy) - 0.5) * 0.5));
    // Über der Tiefsee wird es dunkelblau
    c = mix(c, vec3(0.04, 0.19, 0.40), smoothstep(4.6, 17.0, dep));
    c = mix(c, mix(vec3(0.42, 0.72, 0.62), vec3(0.12, 0.38, 0.42), smoothstep(0.2, 3.5, dep)), 0.75 * tf.x);
    float a = mix(0.45, 0.80, smoothstep(0.0, 2.5, dep)) + 0.16 * smoothstep(4.6, 12.0, dep);
    float s = rnd(q / 8.0 + vec2(floor(time * 3.0) / 80.0, 0.0));
    if (s > 0.90 && wave > 0.9 && dist < 60.0) { c = vec3(0.82, 0.95, 0.98); a = 0.9; }
    else if (wave > 1.5) c *= 1.10;
    float foam = 0.16 + 0.09 * sin(time * 1.4 + wave);
    if (d < foam) { c = vec3(0.92, 0.98, 1.0); a = 0.92; }
    c = mix(c, HAZE, smoothstep(50.0, FOG, dist));
    gl_FragColor = vec4(lit(c), max(a, smoothstep(40.0, FOG, dist)));
}"#;

const THING_VS: &str = r#"#version 100
attribute vec3 pos; attribute vec2 uv; attribute vec2 tint;
uniform mat4 mvp; uniform vec4 offset;
varying highp vec2 t; varying highp vec2 s; varying highp float dist;
void main() { t = uv; s = tint; dist = length(pos); gl_Position = mvp * vec4(pos, 1.0); }"#;

const THING_FS: &str = r#"
varying vec2 t; varying vec2 s; varying float dist;
uniform vec4 offset; uniform sampler2D tiles;
void main() {
    away = dist;
    // Negative Deckkraft: durchscheinendes Licht
    if (s.y < 0.0) { gl_FragColor = s.x > 1.5 ? vec4(1.0, 0.93, 0.62, -s.y) : vec4(mix(vec3(1.0, 0.94, 0.68), vec3(0.55, 0.68, 1.0), DARK), -s.y * smoothstep(1.5, 5.0, dist)); return; }
    vec4 c = texture2D(tiles, t);
    if (c.a < 0.1 || s.y < bayer(gl_FragCoord.xy)) discard;
    // Was selbst leuchtet, kennt weder Nacht noch Dunst
    if (s.x > 1.5) { gl_FragColor = vec4(c.rgb * 1.15 + 0.08, c.a); return; }
    c.rgb *= mix(vec3(0.50, 0.50, 0.70), vec3(1.06, 1.04, 1.0), s.x);
    c.rgb = lit(mix(c.rgb, HAZE, smoothstep(50.0, FOG, dist)));
    gl_FragColor = c;
}"#;

const PROP_VS: &str = r#"#version 100
attribute vec3 pos; attribute vec3 normal; attribute vec3 color; attribute float rough;
uniform mat4 mvp; uniform mat4 model; uniform vec4 hero; uniform vec4 info; uniform vec4 tide; uniform vec4 wave;
varying highp vec3 p; varying highp vec3 n; varying highp vec3 c; varying highp float k; varying highp vec3 v;
// Dieselbe Formel wie `spine::side`
float bend(float z) {
    float t = z / wave.w, u = clamp((1.0 - t) * 0.5, 0.0, 1.0);
    return wave.x * (0.10 + 0.90 * u * u) * sin(wave.y - 5.0 * u) + wave.z * wave.w * t * t;
}
void main() {
    p = pos; c = color; k = max(rough, 0.0);
    vec3 at = pos, dir = normal;
    if (wave.w > 0.0) {
        // Jeder Querschnitt steht senkrecht auf der gebogenen Mittellinie
        float a = atan((bend(pos.z + 0.01) - bend(pos.z - 0.01)) / 0.02), s = sin(a), o = cos(a);
        at = vec3(bend(pos.z) + pos.x * o, pos.y, pos.z - pos.x * s);
        dir = vec3(normal.x * o + normal.z * s, normal.y, normal.z * o - normal.x * s);
    }
    n = (model * vec4(dir, 0.0)).xyz;
    // Wasserpflanzen wiegen sich in der Strömung
    float flex = max(-rough, 0.0), beat = tide.x * 1.1 + pos.x * 0.5 + pos.z * 0.35 - pos.y * 0.7;
    v = (model * vec4(at + vec3(sin(beat), 0.0, cos(beat * 0.8)) * flex, 1.0)).xyz;
    gl_Position = mvp * vec4(v, 1.0);
}"#;

const PROP_FS: &str = r#"
varying vec3 p; varying vec3 n; varying vec3 c; varying float k; varying vec3 v;
uniform mat4 mvp; uniform mat4 model; uniform vec4 hero; uniform vec4 info;
float h3(vec3 q) { return fract(sin(dot(floor(q), vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
void main() {
    float b = bayer(gl_FragCoord.xy);
    float dist = length(v);
    away = dist;
    float seen = min(info.x, (info.y - dist) / 6.0) * 1.1;
    // Was zwischen Kamera und Figur steht, wird durchscheinend
    vec3 to = hero.xyz / hero.w;
    float t = dot(v, to);
    if (t < hero.w - 0.6 && length(v - to * t) < 0.95 * max(t, 0.5) / hero.w + 0.1) seen = min(seen, 0.25);
    if (seen < b) discard;
    // Pixelstruktur haftet am Körper: Laubbüschel bzw. senkrechte Rinde
    float bark = step(1.5, k);
    float r = mix(h3(p * 9.0 + 0.01), h3(p * vec3(14.0, 3.0, 14.0) + 0.01), bark);
    float wild = mix(k, k - 2.0, bark) * (1.0 - smoothstep(18.0, 60.0, dist));
    float l = dot(normalize(n), normalize(vec3(0.55, 0.75, 0.35))) * 0.5 + 0.5;
    l += (r - 0.5) * wild * 0.55 + (b - 0.5) * 0.10;
    l = clamp(floor(l * 5.0) / 4.0, 0.0, 1.0);
    vec3 q = c * mix(vec3(0.42, 0.48, 0.72), vec3(1.50, 1.36, 1.10), l);
    // In Räumen und Höhlen verliert sich die Ferne im Dunkeln
    if (info.z < 1.5) q = mix(mix(q, HAZE, smoothstep(50.0, FOG, dist)), mix(q, vec3(0.10, 0.08, 0.16), 0.75 * smoothstep(12.0, 75.0, dist)), info.z);
    // Das Kinderzimmer verliert seine Farben
    vec3 e = lit(q);
    // In der Finsternis leuchtet, was überhelle Farben hat, von selbst
    float hot = max(c.r, max(c.g, c.b));
    if (hot > 1.5) e = mix(e, c * 0.42 * (1.0 - 0.9 * smoothstep(10.0, 46.0, dist)), ABYSS);
    gl_FragColor = vec4(mix(e, dot(e, vec3(0.30, 0.59, 0.11)) * vec3(0.96, 1.0, 1.05), info.w), 1.0);
}"#;

const SKY_VS: &str = r#"#version 100
attribute vec2 pos;
uniform vec4 forward; uniform vec4 right; uniform vec4 up; uniform vec4 eye;
varying highp vec3 dir;
void main() { dir = forward.xyz + right.xyz * pos.x + up.xyz * pos.y; gl_Position = vec4(pos, 0.0, 1.0); }"#;

const SKY_FS: &str = r#"
varying vec3 dir;
uniform vec4 forward; uniform vec4 right; uniform vec4 up; uniform vec4 eye;
float h2(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float vn(vec2 p) {
    vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}
float ridge(float a, float k, float s) {
    a = floor(a * 160.0) / 160.0;
    return abs(sin(a * k + s)) * 0.5 + abs(sin(a * k * 2.0 + s * 2.3)) * 0.3 + abs(sin(a * k * 5.0 + s)) * 0.12;
}
void main() {
    vec3 v = normalize(dir);
    float b = bayer(gl_FragCoord.xy);
    float g = floor(clamp(v.y * 1.7, 0.0, 1.0) * 9.0 + b) / 9.0;
    vec3 c = mix(HAZE, vec3(0.25, 0.54, 0.80), pow(g, 0.7));
    float sun = dot(v, normalize(vec3(0.55, 0.42, 0.35)));
    if (sun > 0.9962) c = vec3(1.0, 0.98, 0.87); else if (sun > 0.9945) c = vec3(1.0, 0.93, 0.70);
    float clear = 1.0;
    if (v.y > 0.03) {
        vec2 q = v.xz / (v.y + 0.16) * 2.2 + eye.xz * 0.004 + vec2(forward.w * 0.012, 0.0);
        q = floor(q * 14.0) / 14.0;
        float n = vn(q) * 0.62 + vn(q * 2.7 + 5.0) * 0.38;
        float shade = vn(q + vec2(0.12, 0.10)) * 0.62 + vn((q + vec2(0.12, 0.10)) * 2.7 + 5.0) * 0.38;
        if (n > 0.60 && v.y > 0.05 + b * 0.05) clear = 0.0;
        if (clear < 0.5) c = shade < n - 0.015 || n > 0.70 ? vec3(0.99) : vec3(0.84, 0.90, 0.96);
    }
    float a = atan(v.x, -v.z);
    float far = 0.03 + 0.15 * ridge(a, 3.0, 1.0);
    float near = 0.01 + 0.07 * ridge(a, 5.0, 4.0);
    if (v.y < near) c = mix(vec3(0.48, 0.66, 0.66), HAZE, clamp(1.0 - v.y / 0.06, 0.0, 1.0) * 0.7);
    else if (v.y < far) {
        c = v.y > far - 0.022 - 0.02 * h2(vec2(floor(a * 90.0), 1.0)) && far > 0.10 ? vec3(0.93, 0.96, 0.98) : vec3(0.56, 0.69, 0.82);
        c = mix(c, HAZE, clamp(1.0 - v.y / 0.12, 0.0, 1.0) * 0.6);
    }
    c = lit(c);
    if (night.x < 1.5 && night.x > 0.3 && clear > 0.5 && v.y > max(far, near)) {
        // Der Himmel ist nachts dunkler als das Land, darauf Sterne und Mondsichel
        float deep = smoothstep(0.3, 1.0, night.x);
        c *= 1.0 - 0.45 * deep * smoothstep(0.0, 0.5, v.y);
        vec2 q = floor(v.xz / (1.0 + v.y) * 95.0);
        float s = h2(q);
        if (s > 0.988) c += vec3(0.75, 0.80, 0.95) * deep * (0.45 + 0.55 * fract(s * 977.0)) * (0.75 + 0.25 * sin(forward.w * 2.5 + s * 5000.0));
        if (sun > 0.9945) c = dot(v, normalize(vec3(0.62, 0.45, 0.30))) > 0.9950 ? c : mix(c, vec3(0.98, 0.96, 0.84), deep);
    }
    gl_FragColor = vec4(c, 1.0);
}"#;

fn pipeline(ctx: &mut dyn RenderingBackend, vs: &str, fs: &str, attrs: &[VertexAttribute], uniforms: Vec<UniformDesc>, images: Vec<String>, params: PipelineParams) -> Pipeline {
    let fog = VIEW as f32 * CHUNK as f32 - 14.0;
    let fs = format!("{COMMON}{}", fs.replace("FOG", &format!("{fog:.1}")));
    let shader = ctx
        .new_shader(ShaderSource::Glsl { vertex: vs, fragment: &fs }, ShaderMeta { images, uniforms: UniformBlockLayout { uniforms } })
        .unwrap_or_else(|e| panic!("Shader: {e}"));
    ctx.new_pipeline(&[BufferLayout::default()], attrs, shader, params)
}

fn texture(ctx: &mut dyn RenderingBackend, w: u32, h: u32, px: &[u8]) -> TextureId {
    let params = TextureParams { width: w, height: h, min_filter: FilterMode::Nearest, mag_filter: FilterMode::Nearest, ..Default::default() };
    ctx.new_texture_from_data_and_format(px, params)
}

fn model_mesh(ctx: &mut dyn RenderingBackend, m: &Model) -> Mesh {
    // Leere Puffer sind nicht erlaubt
    let blank = [PropVert { pos: Vec3::ZERO, normal: Vec3::Y, color: Vec3::ZERO, rough: 0.0 }];
    let v = if m.v.is_empty() { &blank[..] } else { &m.v[..] };
    let i = if m.i.is_empty() { &[0u32, 0, 0][..] } else { &m.i[..] };
    let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(v));
    let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(i));
    Mesh { bind: Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] }, n: m.i.len() as i32 }
}

fn mesh<T>(ctx: &mut dyn RenderingBackend, v: &[T], i: &[u16], image: TextureId) -> Mesh {
    let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(v));
    let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(i));
    Mesh { bind: Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![image] }, n: i.len() as i32 }
}

fn free(ctx: &mut dyn RenderingBackend, b: &Bindings) {
    ctx.delete_buffer(b.vertex_buffers[0]);
    ctx.delete_buffer(b.index_buffer);
}

impl Batch {
    fn new(ctx: &mut dyn RenderingBackend, image: TextureId) -> Self {
        let cap = (4096, 6144);
        Batch { v: Vec::new(), i: Vec::new(), bind: Self::buffers(ctx, cap, image), cap }
    }
    fn buffers(ctx: &mut dyn RenderingBackend, cap: (usize, usize), image: TextureId) -> Bindings {
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Vert>(cap.0));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u32>(cap.1));
        Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![image] }
    }
    fn quad(&mut self, p: [Vec3; 4], a: Area, size: Vec2, tint: Vec2) {
        let b = self.v.len() as u32;
        // Minimal nach innen, damit keine Nachbarpixel einbluten
        let (x0, y0, x1, y1) = ((a[0] + 0.02) / size.x, (a[1] + 0.02) / size.y, (a[0] + a[2] - 0.02) / size.x, (a[1] + a[3] - 0.02) / size.y);
        for (pos, uv) in p.into_iter().zip([vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1)]) {
            self.v.push(Vert { pos, uv, tint });
        }
        self.i.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    fn draw(&mut self, ctx: &mut dyn RenderingBackend) {
        if self.i.is_empty() {
            return;
        }
        if self.v.len() > self.cap.0 || self.i.len() > self.cap.1 {
            self.cap = (self.v.len() * 3 / 2, self.i.len() * 3 / 2);
            free(ctx, &self.bind);
            self.bind = Self::buffers(ctx, self.cap, self.bind.images[0]);
        }
        ctx.buffer_update(self.bind.vertex_buffers[0], BufferSource::slice(&self.v));
        ctx.buffer_update(self.bind.index_buffer, BufferSource::slice(&self.i));
        ctx.apply_bindings(&self.bind);
        ctx.draw(0, self.i.len() as i32, 1);
        self.v.clear();
        self.i.clear();
    }
}

impl Renderer {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Self {
        let depth = PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..Default::default() };
        let blend = Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha)));
        let keep = Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One));
        let uni = || vec![UniformDesc::new("mvp", UniformType::Mat4), UniformDesc::new("offset", UniformType::Float4), UniformDesc::new("night", UniformType::Float4), UniformDesc::new("shade", UniformType::Float4)];
        let img = || vec!["tiles".to_string()];
        let ga = [
            VertexAttribute::new("pos", VertexFormat::Float3),
            VertexAttribute::new("normal", VertexFormat::Float3),
            VertexAttribute::new("depth", VertexFormat::Float1),
            VertexAttribute::new("turf", VertexFormat::Float2),
        ];
        let ta = [
            VertexAttribute::new("pos", VertexFormat::Float3),
            VertexAttribute::new("uv", VertexFormat::Float2),
            VertexAttribute::new("tint", VertexFormat::Float2),
        ];
        let ground = pipeline(ctx, GROUND_VS, GROUND_FS, &ga, uni(), img(), depth);
        let water = pipeline(ctx, GROUND_VS, WATER_FS, &ga, uni(), img(), PipelineParams { color_blend: blend, alpha_blend: keep, ..depth });
        let things = pipeline(ctx, THING_VS, THING_FS, &ta, uni(), img(), PipelineParams { color_blend: blend, alpha_blend: keep, ..depth });
        let glare = pipeline(ctx, THING_VS, THING_FS, &ta, uni(), img(), PipelineParams { color_blend: blend, alpha_blend: keep, depth_write: false, ..depth });
        let pa = [
            VertexAttribute::new("pos", VertexFormat::Float3),
            VertexAttribute::new("normal", VertexFormat::Float3),
            VertexAttribute::new("color", VertexFormat::Float3),
            VertexAttribute::new("rough", VertexFormat::Float1),
        ];
        let pu = vec![
            UniformDesc::new("mvp", UniformType::Mat4),
            UniformDesc::new("model", UniformType::Mat4),
            UniformDesc::new("hero", UniformType::Float4),
            UniformDesc::new("info", UniformType::Float4),
            UniformDesc::new("night", UniformType::Float4),
            UniformDesc::new("shade", UniformType::Float4),
            UniformDesc::new("tide", UniformType::Float4),
            UniformDesc::new("wave", UniformType::Float4),
        ];
        let props = pipeline(ctx, PROP_VS, PROP_FS, &pa, pu, vec![], depth);
        let lib = Library::new();
        let single = (0..lib.len()).map(|k| model_mesh(ctx, lib.get(k, true))).collect();
        let fish = crate::fishing::Sort::ITEMS.iter().flat_map(|i| {
            let m = models::item(*i);
            (0..FORCES * PHASES).map(move |k| crate::fishing::bent(&m, k % PHASES, k / PHASES))
        }).map(|m| model_mesh(ctx, &m)).collect();
        let items = models::ITEMS.iter().map(|k| model_mesh(ctx, &models::item(*k))).collect();
        let drake = {
            let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<PropVert>(crate::dragon::points()));
            let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(crate::dragon::index()));
            Mesh { bind: Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] }, n: crate::dragon::index().len() as i32 }
        };
        let sky_uni = ["forward", "right", "up", "eye", "night", "shade"].map(|n| UniformDesc::new(n, UniformType::Float4)).to_vec();
        let sky = pipeline(ctx, SKY_VS, SKY_FS, &[VertexAttribute::new("pos", VertexFormat::Float2)], sky_uni, vec![], PipelineParams::default());
        let tiles = tex::tiles();
        let tiles = texture(ctx, 128, 32, &tiles.px);
        let mut sky_bind = mesh(ctx, &[vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)], &[0, 1, 2, 0, 2, 3], tiles).bind;
        sky_bind.images.clear();
        let atlas = texture(ctx, ATLAS as u32, ATLAS as u32, &tex::atlas().px);
        let image = |bytes: &[u8]| macroquad::prelude::Image::from_file_with_format(bytes, Some(macroquad::prelude::ImageFormat::Png)).expect("Figurentextur ist ungültig");
        let strands = [&include_bytes!("../assets/hero_tex.png")[..], include_bytes!("../assets/swim_tex.png")].map(|b| { let i = image(b); tex::strands(&i.bytes, i.width as usize) });
        let mut skin = |bytes: &[u8]| {
            let i = image(bytes);
            let her = tex::girl(&i.bytes);
            [&i.bytes, &tex::muddy(&i.bytes, i.width as usize), &her, &tex::muddy(&her, i.width as usize)].map(|px| texture(ctx, i.width as u32, i.height as u32, px))
        };
        let hero = skin(include_bytes!("../assets/hero_tex.png"));
        let suit = skin(include_bytes!("../assets/swim_tex.png"));
        let pilot = skin(include_bytes!("../assets/pilot_tex.png"));
        let winter = skin(include_bytes!("../assets/winter_tex.png"));
        Renderer {
            props,
            lib,
            single,
            items,
            dragon: Default::default(),
            drake,
            fish,
            plants: HashMap::new(),
            ground,
            water,
            things,
            sky,
            sky_bind,
            tiles,
            body: Hero::load(),
            twin: Hero::load(),
            built: HashMap::new(),
            seed: 0,
            held: Vec::new(),
            chunks: HashMap::new(),
            batch: Batch::new(ctx, atlas),
            hero: Batch::new(ctx, hero[0]),
            suit: Batch::new(ctx, suit[0]),
            pilot: Batch::new(ctx, pilot[0]),
            winter: Batch::new(ctx, winter[0]),
            beams: Batch::new(ctx, atlas),
            glare,
            skins: [hero, suit, pilot, winter],
            braid: models::braid(),
            strands,
            den: Vec::new(),
            cave: Vec::new(),
            mine: (0, Vec::new()), geode: ((0, 0), Vec::new()), office: Vec::new(), garage: Vec::new(), glow: Vec::new(), nest: Vec::new(), moon: Vec::new(),
            target: None,
            size: (0, 0),
        }
    }

    /// Stellt die Bildgröße ein und liefert die Zieltextur.
    pub fn resize(&mut self, ctx: &mut dyn RenderingBackend, w: u32, h: u32) -> TextureId {
        if self.size != (w, h) {
            if let Some((pass, color, depth)) = self.target.take() {
                ctx.delete_render_pass(pass);
                ctx.delete_texture(color);
                ctx.delete_texture(depth);
            }
            let p = TextureParams { width: w, height: h, min_filter: FilterMode::Nearest, mag_filter: FilterMode::Nearest, ..Default::default() };
            let color = ctx.new_render_texture(p);
            let depth = ctx.new_render_texture(TextureParams { format: TextureFormat::Depth, ..p });
            self.target = Some((ctx.new_render_pass(color, Some(depth)), color, depth));
            self.size = (w, h);
        }
        self.target.as_ref().unwrap().1
    }

    fn build(&self, ctx: &mut dyn RenderingBackend, w: &World, key: (i32, i32)) -> (Mesh, Option<Mesh>) {
        let (ox, oz) = (key.0 * CHUNK, key.1 * CHUNK);
        let n = CHUNK + 1;
        let mut v = Vec::with_capacity((n * n) as usize);
        let mut levels = Vec::new();
        let sites = w.sites_near(vec2(ox as f32 + 16.0, oz as f32 + 16.0), 40.0);
        for z in 0..n {
            for x in 0..n {
                let h = |dx: i32, dz: i32| w.point(ox + x + dx, oz + z + dz).h;
                let p = w.point(ox + x, oz + z);
                let level = w.water((ox + x) as f32, (oz + z) as f32);
                levels.push(level);
                v.push(GroundVert {
                    pos: vec3(x as f32, p.h, z as f32),
                    normal: vec3(h(-1, 0) - h(1, 0), 2.0, h(0, -1) - h(0, 1)).normalize(),
                    // Negativ: So weit ist der See hier schon abgelaufen
                    depth: if level < WATER { level - WATER } else { p.rim - p.h },
                    // Schnee steckt als negativer Wert im ersten Feld, Waldboden im zweiten
                    turf: turf(&sites, vec2((ox + x) as f32, (oz + z) as f32)) - vec2(w.snow(vec2((ox + x) as f32, (oz + z) as f32)), w.grove.as_ref().map_or(0.0, |q| q.soil(vec2((ox + x) as f32, (oz + z) as f32)))),
                });
            }
        }
        let (mut land, mut lake) = (Vec::new(), Vec::new());
        for z in 0..CHUNK {
            for x in 0..CHUNK {
                let a = (z * n + x) as u16;
                let q = [a, a + 1, a + n as u16, a + n as u16 + 1];
                // Gleiche Diagonale wie World::sample
                let tri = [q[0], q[2], q[1], q[1], q[2], q[3]];
                land.extend(tri);
                if q.iter().any(|i| v[*i as usize].pos.y < levels[*i as usize] && v[*i as usize].depth < 1.0) {
                    lake.extend(tri);
                }
            }
        }
        // Über dem Flusstunnel liegt eine zweite Lage Gras
        if let Some(c) = &w.canal {
            let corner = vec2(ox as f32, oz as f32);
            for q in c.turf(|p| (p - corner).cmpge(Vec2::ZERO).all() && (p - corner).cmplt(Vec2::splat(CHUNK as f32)).all()) {
                let a = v.len() as u16;
                v.extend(q.map(|(p, normal)| GroundVert { pos: p - vec3(ox as f32, 0.0, oz as f32), normal, depth: 0.0, turf: Vec2::ZERO }));
                land.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
        let ground = mesh(ctx, &v, &land, self.tiles);
        let water = (!lake.is_empty()).then(|| {
            for (p, level) in v.iter_mut().zip(&levels) {
                p.depth = level - p.pos.y;
                // Süßwasser ist grüner als das Meer
                p.turf = vec2(!w.salty(vec2(p.pos.x + ox as f32, p.pos.z + oz as f32)) as i32 as f32, 0.0);
                p.pos.y = *level;
            }
            mesh(ctx, &v, &lake, self.tiles)
        });
        (ground, water)
    }

    /// Das Kinderzimmer: nur Zimmer, Figur und Licht, die Welt ruht.
    fn draw_den(&mut self, ctx: &mut dyn RenderingBackend, g: &Game) {
        if g.grotto.is_some() && self.cave.is_empty() {
            self.cave = crate::grotto::parts().iter().map(|m| model_mesh(ctx, m)).collect();
        }
        if let Some(q) = g.mine.as_ref().filter(|_| self.mine.1.is_empty() || self.mine.0 != g.world.seed) {
            self.mine.1.drain(..).for_each(|m| free(ctx, &m.bind));
            self.mine = (g.world.seed, crate::mine::parts(q).iter().map(|m| model_mesh(ctx, m)).collect());
        }
        if let Some(q) = g.geode.as_ref().filter(|q| self.geode.1.is_empty() || self.geode.0 != (g.world.seed, q.id)) {
            self.geode.1.drain(..).for_each(|m| free(ctx, &m.bind));
            self.geode = ((g.world.seed, q.id), crate::geode::parts(q).iter().map(|m| model_mesh(ctx, m)).collect());
        }
        if g.office.is_some() && self.office.is_empty() {
            self.office = vec![model_mesh(ctx, &crate::office::hall())];
        }
        if g.nest.is_some() && self.nest.is_empty() {
            self.nest = crate::ants::parts().iter().map(|m| model_mesh(ctx, m)).collect();
        }
        if g.glow.is_some() && self.glow.is_empty() {
            self.glow = crate::glow::parts().iter().map(|m| model_mesh(ctx, m)).collect();
        }
        if g.moon.is_some() && self.moon.is_empty() {
            self.moon = crate::moon::parts().iter().map(|m| model_mesh(ctx, m)).collect();
        }
        if g.garage.is_some() && self.garage.is_empty() {
            self.garage = vec![model_mesh(ctx, &crate::sub::hall())];
        }
        if g.under().is_none() && self.den.is_empty() {
            self.den = crate::den::parts().iter().map(|m| model_mesh(ctx, m)).collect();
        }
        let cave = g.under();
        let above = cave.map_or(Vec3::Y, |q| q.up());
        let eye = g.cam.eye;
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let look = (g.cam.focus - eye).normalize_or(vec3(0.0, 0.0, -1.0));
        let right = look.cross(above).normalize_or(Vec3::X);
        let mvp = Mat4::perspective_rh_gl(g.cam.fov, aspect, 0.05, 140.0) * Mat4::look_to_rh(Vec3::ZERO, look, above);
        let (dark, f) = if g.pick.is_some() { (0.10, Vec3::ZERO) } else { cave.map_or_else(|| g.den.gloom(), |q| q.gloom()) };
        let night = vec4(dark + if cave.is_some_and(|q| q.wet()) { 2.0 } else { 0.0 } + 2.0 * (64.0 * cave.map_or(0.0, |q| q.abyss())).round(), f.x, f.y, f.z);
        let size = Vec2::splat(ATLAS as f32);
        let b = &mut self.batch;
        let ground = match cave {
            _ if g.pick.is_some() => None,
            Some(q) => q.shadow(),
            None => (!g.den.asleep).then_some(crate::den::FLOOR.y + 0.03),
        };
        if let Some(y) = ground {
            let c = (vec3(g.player.pos.x, y, g.player.pos.z) - eye) * 0.99;
            let (u, v) = (Vec3::X * 0.36, Vec3::Z * 0.36);
            b.quad([c - u - v, c + u - v, c + u + v, c - u + v], tex::SHADOW, size, vec2(1.0, 1.1));
        }
        for (q, color, seen) in match (&g.pick, cave) { (Some(q), _) => q.glows(g.time), (_, Some(q)) => q.glows(), _ => g.den.glows(g.time) } {
            use crate::den::Glow;
            if color == Glow::Beam {
                // Kommt zuletzt, in eigenem Durchgang
                let m = &mut self.beams;
                m.quad(q.map(|p| p - eye), tex::WHITE, size, vec2(2.0, -seen.min(1.0)));
                let n = m.v.len();
                (m.v[n - 3].tint.y, m.v[n - 2].tint.y) = (-0.001, -0.001);
                continue;
            }
            let area = match color { Glow::Sky => tex::BLUE, Glow::Grass => tex::LEAF, Glow::Leaf => tex::LEAF, Glow::Sun => tex::YELLOW, Glow::Pale => tex::WHITE, Glow::Rain => tex::DROP, Glow::Petal => tex::PETAL, Glow::Bark => tex::WOOD, Glow::Beam => tex::WHITE };
            // Regen leuchtet nicht selbst
            b.quad(q.map(|p| p - eye), area, size, vec2(if color == Glow::Rain { if g.pick.is_some() { 0.75 } else { 1.2 } } else { 2.0 }, seen));
        }
        if let Some(at) = cave.map_or_else(|| g.den.mark(), |q| q.mark()).filter(|_| g.pick.is_none() && g.title.is_none()) {
            // Kleiner Pfeil über dem, was die Aktionstaste nimmt
            let at = at - eye + Vec3::Y * (0.16 + 0.025 * (g.time * 5.0).sin());
            let at = at - at.normalize() * 0.10;
            let r = right * 0.040;
            b.quad([at - r + Vec3::Y * 0.055, at + r + Vec3::Y * 0.055, at, at], tex::YELLOW, size, vec2(2.0, 1.1));
        }
        draw_bits(b, g, eye, right, size);
        match &g.pick {
            Some(q) => self.pair(q, g.time, eye),
            None => self.figure(g, eye),
        }
        let pass = self.target.as_ref().expect("resize vor draw").0;
        ctx.begin_pass(Some(pass), PassAction::clear_color(0.35, 0.37, 0.40, 1.0));
        ctx.apply_pipeline(&self.props);
        let to = g.player.pos + Vec3::Y * 0.9 - eye;
        // Im Zimmer verdeckt nichts die Figur; Durchsicht bleibt aus
        let hero = to.extend(0.5);
        let air = if cave.is_some_and(|q| q.vacuum()) { 2.0 } else { 1.0 };
        let mut put = |m: &Mesh, model: Mat4, grey: f32, wave: Vec4| {
            ctx.apply_bindings(&m.bind);
            ctx.apply_uniforms(UniformsSource::table(&PropUniforms { mvp, model, hero, info: vec4(1.0, 200.0, air, grey), night, shade: Vec4::ZERO, tide: Vec4::ZERO, wave }));
            ctx.draw(0, m.n, 1);
        };
        let (set, frames) = match cave {
            Some(q) => (if g.mine.is_some() { &self.mine.1 } else if g.geode.is_some() { &self.geode.1 } else if g.office.is_some() { &self.office } else if g.garage.is_some() { &self.garage } else if g.glow.is_some() { &self.glow } else if g.nest.is_some() { &self.nest } else if g.moon.is_some() { &self.moon } else { &self.cave }, q.frames(g.time)),
            None if g.pick.is_some() => (&self.den, vec![(5, crate::pick::Pick::frame())]),
            None => (&self.den, g.den.frames()),
        };
        let grey = if cave.is_some() { 0.0 } else if g.pick.is_some() { 1.0 } else { g.den.grey() };
        for (k, mut f) in frames {
            f.w_axis -= eye.extend(0.0);
            put(&set[k], f, grey, Vec4::ZERO);
        }
        for (item, mut m) in cave.map(|q| q.extras(g.time)).unwrap_or_default() {
            m.w_axis -= eye.extend(0.0);
            put(&self.items[item as usize], m, 0.0, Vec4::ZERO);
        }
        for (item, mut m, wave) in cave.map(|q| q.wavy(g.time)).unwrap_or_default() {
            m.w_axis -= eye.extend(0.0);
            put(&self.items[item as usize], m, 0.0, wave);
        }
        for h in &self.held {
            put(&self.items[h.item as usize], h.at, 0.0, Vec4::ZERO);
        }
        ctx.apply_pipeline(&self.things);
        for b in [&mut self.batch, &mut self.hero, &mut self.suit, &mut self.pilot, &mut self.winter].into_iter().filter(|b| !b.i.is_empty()) {
            ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: vec4(0.0, 0.0, 0.0, g.time), night, shade: Vec4::ZERO }));
            b.draw(ctx);
        }
        if !self.beams.i.is_empty() {
            ctx.apply_pipeline(&self.glare);
            ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: vec4(0.0, 0.0, 0.0, g.time), night, shade: Vec4::ZERO }));
            self.beams.draw(ctx);
        }
        ctx.end_render_pass();
    }

    /// Führt die Haltung des Drachen nach.
    pub fn pose(&mut self, g: &Game) {
        self.dragon.update(&g.player, &g.world, g.sports.flaming, g.time);
    }

    pub fn draw(&mut self, ctx: &mut dyn RenderingBackend, g: &Game, budget: usize) {
        if g.home {
            return self.draw_den(ctx, g);
        }
        let w = &g.world;
        // Andere Welt: alles Alte wegwerfen und gleich vollständig aufbauen
        let fresh = std::mem::replace(&mut self.seed, w.seed) != w.seed;
        let budget = if fresh { usize::MAX } else { budget };
        if fresh {
            for (_, (a, b, _)) in self.chunks.drain() {
                free(ctx, &a.bind);
                if let Some(b) = b {
                    free(ctx, &b.bind);
                }
            }
            for (_, m) in self.plants.drain() {
                [&m.trees, &m.far_trees, &m.small].into_iter().for_each(|q| free(ctx, &q.bind));
            }
            self.built.drain().for_each(|(_, (_, m))| free(ctx, &m.bind));
        }
        let chunks = &mut self.chunks;
        chunks.retain(|k, m| {
            // Sinkt der See, wird sein Spiegel neu gebaut
            let keep = w.chunks.contains_key(k) && m.2 == crate::plug::stage(&w.plugs, *k);
            if !keep {
                free(ctx, &m.0.bind);
                if let Some(l) = &m.1 {
                    free(ctx, &l.bind);
                }
            }
            keep
        });
        let sinking = |k: &(i32, i32)| crate::plug::stage(&w.plugs, *k) > 0;
        let (now, later): (Vec<_>, Vec<_>) = w.chunks.keys().filter(|k| !self.chunks.contains_key(k)).copied().partition(sinking);
        for k in now.into_iter().chain(later.into_iter().take(budget)) {
            let (a, b) = self.build(ctx, w, k);
            self.chunks.insert(k, (a, b, crate::plug::stage(&w.plugs, k)));
        }

        // Gewächse nachziehen: neue Stücke nach und nach, geänderte sofort
        self.plants.retain(|k, m| {
            let keep = w.chunks.get(k).is_some_and(|c| c.rev == m.rev);
            if !keep {
                for q in [&m.trees, &m.far_trees, &m.small] {
                    free(ctx, &q.bind);
                }
            }
            keep
        });
        let mut left = budget;
        for (k, c) in &w.chunks {
            if self.plants.contains_key(k) || (left == 0 && c.rev == 0) {
                continue;
            }
            left = left.saturating_sub(1);
            let o = vec2((k.0 * CHUNK) as f32, (k.1 * CHUNK) as f32);
            let mut make = |small, near| {
                let mut m = self.lib.chunk(c, o, small, near);
                if !small {
                    m.append(&crate::tendril::model(w, *k, near), Mat4::IDENTITY);
                }
                model_mesh(ctx, &m)
            };
            let m = Plants { rev: c.rev, trees: make(false, true), far_trees: make(false, false), small: make(true, true) };
            self.plants.insert(*k, m);
        }

        let mut keep = std::collections::HashSet::new();
        let mut relics: Vec<((u8, u32, u32), Mat4)> = Vec::new();
        {
            let built = &mut self.built;
            let mut need = |kind: u8, pos: Vec3, rev: u32, frame: Mat4, make: &dyn Fn() -> Model| {
                if (pos - g.cam.eye).length() > 118.0 {
                    return;
                }
                let key = (kind, pos.x.to_bits(), pos.z.to_bits());
                keep.insert(key);
                if built.get(&key).is_none_or(|(r, _)| *r != rev) {
                    let fresh = model_mesh(ctx, &make());
                    if let Some((_, old)) = built.insert(key, (rev, fresh)) {
                        free(ctx, &old.bind);
                    }
                }
                let mut f = frame;
                f.w_axis -= g.cam.eye.extend(0.0);
                relics.push((key, f));
            };
            for q in &g.things.walls {
                need(0, q.pos, q.hits, q.frame(), &|| models::wall(q));
            }
            for q in &g.things.wrecks {
                need(1, q.pos, q.hits, q.frame(), &|| q.model.clone());
            }
            for q in &g.things.bridges {
                need(2, q.a, q.cuts, q.frame(), &|| models::bridge(q));
            }
            for (m, frame, _) in &g.things.builds {
                need(3, frame.w_axis.truncate(), 0, *frame, &|| m.clone());
            }
            if let Some(q) = &g.things.thicket {
                need(5, q.spot.pos, q.hits, q.spot.frame(), &|| crate::models::thicket(q.hits));
            }
            if let Some(q) = &g.things.meadow {
                need(4, q.spot.pos, q.rev, Mat4::from_translation(q.spot.pos), &|| q.model());
            }
            for q in &g.things.ice {
                need(7, q.pos, q.step(), Mat4::from_translation(q.pos), &|| q.model(w));
            }
            for q in &g.things.puddles {
                need(6, *q, 0, Mat4::from_translation(*q), &|| crate::mess::puddle(w, *q));
            }
        }
        self.built.retain(|k, (_, m)| {
            let stay = keep.contains(k);
            if !stay {
                free(ctx, &m.bind);
            }
            stay
        });

        let eye = g.cam.eye;
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let look = (g.cam.focus - eye).normalize_or(vec3(0.0, 0.0, -1.0));
        let right = look.cross(Vec3::Y).normalize_or(vec3(1.0, 0.0, 0.0));
        let up = right.cross(look);
        let mvp = Mat4::perspective_rh_gl(g.cam.fov, aspect, 0.1, 400.0) * Mat4::look_to_rh(Vec3::ZERO, look, Vec3::Y);
        let tan = (g.cam.fov / 2.0).tan();

        // Lagerfeuer erhellt nachts die Umgebung
        let near = g.things.camps.iter().filter(|c| c.burn > 0.0).map(|c| 1.0 - c.pos.distance(g.player.pos) / 16.0).fold(0.0, f32::max);
        let glow = vec3(0.42, 0.22, 0.08) * near * g.night * (0.85 + 0.15 * (g.time * 11.0).sin() * (g.time * 7.3).cos());
        let f = (g.fireworks.flash + glow).min(Vec3::splat(1.6));
        // In einer Schlucht ist man tief unten, aber nicht unter Wasser
        let under = if eye.y < w.water(eye.x, eye.z) && { let (h, rim, _) = w.sample(eye.x, eye.z); rim - h < 2.0 } { 2.0 } else { 0.0 };
        // Ab fünf Metern Tiefe wird es dunkel, unten hilft nur noch das eigene Licht
        let deep: f32 = if under > 0.0 { crate::world::smooth(4.5, 15.0, w.water(eye.x, eye.z) - eye.y) } else { 0.0 };
        let lamp = if matches!(g.player.tour, Some(crate::park::Tour::Sub(_))) { vec3(2.3, 2.2, 1.9) } else { vec3(0.9, 1.25, 1.35) };
        let f = f + lamp * deep;
        let night = vec4(g.night.min(0.99) + under + 2.0 * (64.0 * deep).round(), f.x, f.y, f.z);
        let gloom = w.grove.as_ref().map_or(0.0, |q| q.gloom(vec2(g.player.pos.x, g.player.pos.z)));
        let shade = vec4(gloom, 0.0, 0.0, 0.0);
        self.collect(g, eye, look, right);

        let pass = self.target.as_ref().expect("resize vor draw").0;
        ctx.begin_pass(Some(pass), PassAction::clear_color(0.8, 0.9, 0.93, 1.0));
        ctx.apply_pipeline(&self.sky);
        ctx.apply_bindings(&self.sky_bind);
        ctx.apply_uniforms(UniformsSource::table(&SkyUniforms {
            forward: look.extend(g.time),
            right: (right * tan * aspect).extend(0.0),
            up: (up * tan).extend(0.0),
            eye: eye.extend(0.0),
            night,
            shade,
        }));
        ctx.draw(0, 6, 1);

        let at = |k: &(i32, i32)| vec3((k.0 * CHUNK) as f32 - eye.x, -eye.y, (k.1 * CHUNK) as f32 - eye.z);
        let visible: Vec<_> = self
            .chunks
            .iter()
            .filter(|(k, _)| {
                let c = at(k) + vec3(16.0, 0.0, 16.0);
                c.x * look.x + c.z * look.z > -26.0
            })
            .collect();
        ctx.apply_pipeline(&self.ground);
        for (k, m) in &visible {
            ctx.apply_bindings(&m.0.bind);
            ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: at(k).extend(g.time), night, shade }));
            ctx.draw(0, m.0.n, 1);
        }
        let drake = g.player.magic(crate::fungus::Magic::Dragon) && !g.player.bird;
        if drake {
            self.dragon.update(&g.player, w, g.sports.flaming, g.time);
            ctx.buffer_update(self.drake.bind.vertex_buffers[0], BufferSource::slice(&self.dragon.skin(&g.player, g.time)));
        }
        ctx.apply_pipeline(&self.props);
        if drake {
            // Ohne Durchsicht, sonst verschwände der Schwanz vor der Kamera
            let model = Mat4::from_translation(g.player.pos - eye);
            ctx.apply_bindings(&self.drake.bind);
            ctx.apply_uniforms(UniformsSource::table(&PropUniforms { mvp, model, hero: vec4(0.0, 1.0, 0.0, 0.1), info: vec4(1.0, 90.0, 0.0, 0.0), night, shade, tide: Vec4::ZERO, wave: Vec4::ZERO }));
            ctx.draw(0, self.drake.n, 1);
        }
        let to = g.player.pos + Vec3::Y * 0.9 - eye;
        // Im U-Boot sitzt die Figur absichtlich im Rumpf, da bleibt die Durchsicht aus
        let inside = matches!(g.player.tour, Some(crate::park::Tour::Sub(_)));
        let hero = to.extend(if inside { 0.5 } else { to.length().max(0.1) });
        let tide = vec4(g.time, 0.0, 0.0, 0.0);
        let mut wavy = |m: &Mesh, model: Mat4, fade: f32, far: f32, wave: Vec4| {
            if m.n > 0 {
                ctx.apply_bindings(&m.bind);
                ctx.apply_uniforms(UniformsSource::table(&PropUniforms { mvp, model, hero, info: vec4(fade, far, 0.0, 0.0), night, shade, tide, wave }));
                ctx.draw(0, m.n, 1);
            }
        };
        for (item, mut m, wave) in crate::fun::waves(g) {
            m.w_axis -= eye.extend(0.0);
            wavy(&self.items[item as usize], m, 1.0, 80.0, wave);
        }
        let mut put = |m: &Mesh, model: Mat4, fade: f32, far: f32| wavy(m, model, fade, far, Vec4::ZERO);
        for (k, _) in &visible {
            let Some(m) = self.plants.get(k) else { continue };
            let o = at(k);
            let d = vec2(o.x + 16.0, o.z + 16.0).length();
            let model = Mat4::from_translation(o);
            put(if d < 56.0 { &m.trees } else { &m.far_trees }, model, 1.0, 124.0);
            if d < SMALL_FAR + 23.0 {
                put(&m.small, model, 1.0, SMALL_FAR);
            }
        }
        for f in &g.things.falling {
            let axis = Vec3::Y.cross(vec3(f.dir.x, 0.0, f.dir.y)).normalize_or(Vec3::X);
            let rot = Quat::from_axis_angle(axis, f.angle) * models::turn(&f.tree);
            let at = f.tree.pos - eye + Vec3::Y * (0.35 * f.angle.sin());
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(models::scale(&f.tree)), rot, at);
            put(&self.single[Library::index(f.tree.kind, f.tree.seed)], model, f.rest.min(1.0), 124.0);
        }
        for (i, o) in g.things.stones.iter().enumerate() {
            // Im Flug trudeln, kurz vor dem Verschwinden ausblenden
            let spin = if o.vel == Vec3::ZERO { i as f32 } else { g.time * 13.0 + i as f32 };
            let rot = Quat::from_axis_angle(vec3(0.7, 0.3, 0.65).normalize(), spin);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(0.19 * o.size), rot, o.pos - eye);
            put(&self.single[Library::index(PropKind::Rock, i as u32)], model, o.life.min(1.0), 124.0);
        }
        for f in &g.things.shoal.fish {
            let size = f.t.min(1.0) * (1.1 + 0.5 * (f.id % 5) as f32 / 5.0);
            let phase = (f.phase / std::f32::consts::TAU * PHASES as f32) as usize % PHASES;
            let force = (f.beat * (FORCES - 1) as f32).round() as usize;
            let mesh = &self.fish[(f.sort as usize * FORCES + force.min(FORCES - 1)) * PHASES + phase];
            put(mesh, Mat4::from_scale_rotation_translation(Vec3::splat(size), f.turned(), f.pos - eye), 1.0, 60.0);
        }
        if let Some((from, tip)) = g.sports.spear(&g.player) {
            let rot = Quat::from_rotation_arc(Vec3::Z, (tip - from).normalize_or(Vec3::Z));
            put(&self.items[Item::Arrow as usize], Mat4::from_rotation_translation(rot, tip - eye), 1.0, 60.0);
        }
        if let Some(at) = g.sports.bobber() {
            let fish = matches!(g.sports.act, Act::Reel { .. });
            let (item, rot) = if fish { (Item::Perch, Quat::from_rotation_x(-1.3) * Quat::from_rotation_y(0.6 * (g.time * 22.0).sin())) } else { (Item::Float, Quat::IDENTITY) };
            put(&self.items[item as usize], Mat4::from_rotation_translation(rot, at - eye), 1.0, 60.0);
        }
        for (k, q) in g.things.logs.iter().enumerate() {
            put(&self.items[Item::Log as usize], Mat4::from_rotation_translation(Quat::from_rotation_y(k as f32 * 1.9), *q + Vec3::Y * 0.08 - eye), 1.0, 70.0);
        }
        for q in &g.things.sticks {
            put(&self.items[Item::Stick as usize], Mat4::from_rotation_translation(Quat::from_rotation_z(1.5), *q + Vec3::Y * 0.05 - eye), 1.0, 70.0);
        }
        for c in &g.things.camps {
            let at = c.pos - eye;
            for k in 0..c.stones {
                let a = k as f32 / crate::fishing::RING as f32 * std::f32::consts::TAU;
                let q = c.pos + vec3(a.cos(), 0.0, a.sin()) * 0.52;
                let up = w.height(q.x, q.z) - c.pos.y + 0.06;
                put(&self.single[Library::index(PropKind::Rock, k)], Mat4::from_scale_rotation_translation(Vec3::splat(0.20), Quat::from_rotation_y(a * 2.0), at + vec3(a.cos() * 0.52, up, a.sin() * 0.52)), 1.0, 90.0);
            }
            if c.wood {
                for k in 0..3 {
                    let rot = Quat::from_rotation_y(k as f32 * 1.05) * Quat::from_rotation_z(0.22);
                    put(&self.items[Item::Log as usize], Mat4::from_scale_rotation_translation(vec3(1.0, 0.8, 0.8), rot, at + Vec3::Y * (0.10 + 0.05 * k as f32)), 1.0, 90.0);
                }
            }
            if let Some(t) = c.fish {
                let item = if t > crate::fishing::COOK { Item::Roast } else { Item::Perch };
                if c.rack == crate::fishing::Rack::Grate {
                    // Liegt flach auf dem Rost, der auf den Steinen aufliegt
                    put(&self.items[Item::Grate as usize], Mat4::from_translation(at + Vec3::Y * 0.36), 1.0, 90.0);
                    let rot = Quat::from_rotation_y(0.6) * Quat::from_rotation_z(1.45);
                    put(&self.items[item as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.3), rot, at + Vec3::Y * 0.44), 1.0, 90.0);
                } else {
                    // Schräg in den Boden gesteckt, der Fisch sitzt über der Glut auf der Spitze
                    let rot = Quat::from_rotation_arc(Vec3::Y, vec3(-0.62, 0.72, 0.0).normalize());
                    let foot = at + vec3(0.78, 0.0, 0.0);
                    put(&self.items[Item::Stick as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.0), rot, foot + rot * Vec3::Y * 0.40), 1.0, 90.0);
                    put(&self.items[item as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.25), rot * Quat::from_rotation_x(-1.571), foot + rot * Vec3::Y * 0.95), 1.0, 90.0);
                }
            }
        }
        for (at, dir) in g.things.lift.iter().flat_map(|l| l.chairs()).filter(|(p, _)| p.distance(eye) < 120.0) {
            put(&self.items[Item::Chair as usize], crate::mountain::chair_frame(at - eye, dir), 1.0, 124.0);
        }
        for h in &self.held {
            put(&self.items[h.item as usize], h.at, 1.0, 124.0);
        }
        let discs = g.things.targets.iter().map(|q| (Item::Target, q.frame()));
        for (item, mut f) in discs.chain(g.things.shafts.iter().map(|q| (Item::Shaft, q.frame()))) {
            f.w_axis -= eye.extend(0.0);
            put(&self.items[item as usize], f, 1.0, 100.0);
        }
        for (item, mut f) in g.things.goat.iter().flat_map(|q| q.parts()).chain(g.things.cows.iter().filter(|c| (c.pos - eye).length() < 100.0).flat_map(|c| c.parts())) {
            f.w_axis -= eye.extend(0.0);
            put(&self.items[item as usize], f, 1.0, 100.0);
        }
        for d in &g.things.ducks {
            let mut f = paint::duck_frame(d);
            f.w_axis -= eye.extend(0.0);
            put(&self.items[Item::Duck as usize], f, 1.0, 80.0);
        }
        for q in g.things.pats.iter().filter(|q| q.pos.distance(eye) < 70.0) {
            let rot = Quat::from_rotation_arc(Vec3::Y, w.normal(q.pos.x, q.pos.z)) * Quat::from_rotation_y(q.pos.x * 5.0);
            put(&self.items[Item::Pat as usize], Mat4::from_rotation_translation(rot, q.pos - eye), 1.0, 70.0);
            if q.fuse.is_some() {
                put(&self.items[Item::Banger as usize], Mat4::from_rotation_translation(rot * Quat::from_rotation_z(0.25), q.pos + Vec3::Y * 0.20 - eye), 1.0, 70.0);
            }
        }
        if let Some(f) = g.things.forest.as_ref().filter(|f| crate::canopy::distance(&f.spot, vec2(eye.x, eye.z)) < 100.0) {
            for mut q in f.beams() {
                q.w_axis -= eye.extend(0.0);
                put(&self.items[Item::Beam as usize], q, 1.0, 100.0);
            }
            let at = f.target(w);
            let up = w.normal(at.x, at.z);
            put(&self.items[Item::Target as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.35), Quat::from_rotation_arc(Vec3::Z, up), at + up * 0.04 - eye), 1.0, 90.0);
        }
        if g.player.line.is_some_and(|l| l.zip) {
            let turn = Quat::from_rotation_y(crate::drive::yaw_of(g.player.face));
            put(&self.items[Item::Grip as usize], Mat4::from_rotation_translation(turn, g.player.pos + Vec3::Y * 1.93 - eye), 1.0, 90.0);
        }
        if let Some(at) = g.things.flag {
            put(&self.items[Item::FlagRoll as usize], Mat4::from_translation(at - eye) * Mat4::from_rotation_z(0.14), 1.0, 90.0);
        }
        for (item, mut m) in crate::fun::props(g) {
            m.w_axis -= eye.extend(0.0);
            put(&self.items[item as usize], m, 1.0, 90.0);
        }
        for q in g.things.fungi.iter().filter(|q| q.pos.distance(eye) < 60.0) {
            // Nachwachsende schieben sich aus dem Boden
            let k = 1.0 - (q.gone / 3.0).min(1.0);
            if k > 0.0 {
                let turn = Quat::from_rotation_y(q.pos.x * 3.0 + q.pos.z);
                put(&self.items[q.kind.item() as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.25 * k), turn, q.pos - eye), 1.0, 60.0);
            }
        }
        if g.player.bird {
            for (item, mut m) in crate::bird::body(&g.player) {
                m.w_axis -= eye.extend(0.0);
                put(&self.items[item as usize], m, 1.0, 90.0);
            }
        }
        for (i, q) in g.things.stall.iter().flat_map(|s| &s.tins).enumerate() {
            let item = if i % 3 == 1 { Item::TinBlue } else { Item::Tin };
            put(&self.items[item as usize], Mat4::from_rotation_translation(q.rot, q.pos - eye), 1.0, 90.0);
        }
        for (key, frame) in &relics {
            put(&self.built[key].1, *frame, 1.0, 124.0);
        }
        if let Some(q) = &g.things.garage {
            // Das Tor rollt nach oben auf
            let mut f = q.spot.frame() * Mat4::from_translation(vec3(0.0, crate::drive::GATE_HIGH, 0.25)) * Mat4::from_scale(vec3(1.0, 1.0 - 0.95 * q.t, 1.0));
            f.w_axis -= eye.extend(0.0);
            put(&self.items[Item::Gate as usize], f, 1.0, 124.0);
        }
        for v in &g.things.vehicles {
            let mut f = v.frame();
            f.w_axis -= eye.extend(0.0);
            if v.kind == Ride::Boat {
                put(&self.items[Item::Boat as usize], f, 1.0, 124.0);
                continue;
            }
            put(&self.items[Item::Buggy as usize], f, 1.0, 124.0);
            for (x, z, r) in [(0.76, 1.05, 0.36), (-0.76, 1.05, 0.36), (0.76, -1.05, 0.42), (-0.76, -1.05, 0.42)] {
                let turn = if z > 0.0 { Quat::from_rotation_y(-0.5 * v.steer) } else { Quat::IDENTITY };
                let wide = if z > 0.0 { 0.30 } else { 0.40 };
                let m = Mat4::from_scale_rotation_translation(vec3(wide, r, r), turn * Quat::from_rotation_x(v.spin), vec3(x, r, z));
                put(&self.items[Item::Wheel as usize], f * m, 1.0, 124.0);
            }
        }
        for q in &g.fireworks.batteries {
            put(&self.items[Item::Rockets as usize], Mat4::from_rotation_translation(Quat::from_rotation_y(q.dir.x.atan2(q.dir.y)), q.pos - eye), 1.0, 90.0);
        }
        for d in &g.things.debris {
            let item = if d.wood { Item::Plank } else { Item::Brick };
            put(&self.items[item as usize], Mat4::from_scale_rotation_translation(d.half, d.rot, d.pos - eye), d.life.min(1.0), 90.0);
        }
        if !g.sports.gun {
            // Schwebt und dreht sich, damit man sie findet
            for p in &g.things.guns {
                let up = 0.75 + 0.08 * (g.time * 2.0).sin();
                put(&self.items[Item::Gun as usize], Mat4::from_scale_rotation_translation(Vec3::splat(1.7), Quat::from_rotation_y(g.time * 1.4), *p + Vec3::Y * up - eye), 1.0, 90.0);
            }
        }
        for h in &g.things.holes {
            let n = w.normal(h.pos.x, h.pos.z);
            let grow = h.depth.min(DIGS) as f32 / DIGS as f32;
            let size = vec3(0.45 + 0.55 * grow, 0.35 + 0.65 * grow, 0.45 + 0.55 * grow);
            let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(h.pos.x * 3.0);
            put(&self.items[Item::Hole as usize], Mat4::from_scale_rotation_translation(size * h.size, rot, h.pos - eye), 1.0, 70.0);
        }
        for c in &g.things.coins {
            // Springt drehend aus dem Loch und wandert zur Figur
            let up = 1.3 * (1.0 - (1.0 - (c.t / 0.55).min(1.0)).powi(2));
            let go = ((c.t - 0.95) / 0.45).clamp(0.0, 1.0);
            let at = (c.pos + Vec3::Y * up).lerp(g.player.pos + Vec3::Y * 1.0, go * go);
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(1.7 - 1.3 * go), Quat::from_rotation_y(c.t * 9.0), at - eye);
            put(&self.items[Item::Coin as usize], model, 1.0, 70.0);
        }
        for (pos, yaw) in &g.things.jukes {
            // Wippt ein wenig im Takt
            let beat = 1.0 + 0.018 * (g.time * 13.8).sin().abs();
            put(&self.items[Item::Jukebox as usize], Mat4::from_scale_rotation_translation(vec3(1.0, beat, 1.0), Quat::from_rotation_y(*yaw), *pos - eye), 1.0, 90.0);
        }
        ctx.apply_pipeline(&self.things);
        for b in [&mut self.batch, &mut self.hero, &mut self.suit, &mut self.pilot, &mut self.winter].into_iter().filter(|b| !b.i.is_empty()) {
            // Uniforms gelten erst nach den Bindings
            ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: vec4(0.0, 0.0, 0.0, g.time), night, shade }));
            b.draw(ctx);
        }
        ctx.apply_pipeline(&self.water);
        for (k, m) in &visible {
            if let Some(l) = &m.1 {
                ctx.apply_bindings(&l.bind);
                ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: at(k).extend(g.time), night, shade }));
                ctx.draw(0, l.n, 1);
            }
        }
        if let Some(q) = w.grove.as_ref().filter(|q| q.off(vec2(eye.x, eye.z)) < 40.0) {
            let b = &mut self.beams;
            let size = Vec2::splat(ATLAS as f32);
            for (at, r) in q.shafts().filter(|(p, _)| p.distance(vec2(eye.x, eye.z)) < 55.0) {
                // Schräg von der Sonne her, oben schmaler und blasser
                let foot = vec3(at.x, w.height(at.x, at.y), at.y) - eye;
                let top = foot + vec3(0.55, 1.5, 0.35) * 11.0;
                let side = (top - foot).cross(foot).normalize_or(right);
                let light = (0.065 + 0.02 * (g.time * 0.5 + at.x).sin()) * (1.0 - 0.6 * g.night);
                for k in [1.0, 0.55] {
                    let (a, c) = (side * r * k, side * r * k * 0.6);
                    b.quad([top - c, top + c, foot + a, foot - a], tex::WHITE, size, vec2(1.0, -light));
                    let n = b.v.len();
                    b.v[n - 4].tint.y = -0.001;
                    b.v[n - 3].tint.y = -0.001;
                }
            }
            let up = Vec3::Y;
            for (at, k) in q.sparks(w, vec2(eye.x, eye.z), g.time) {
                let at = at - eye;
                let (r, u) = (right * 0.026, up * 0.026);
                b.quad([at - r + u, at + r + u, at + r - u, at - r - u], tex::YELLOW, size, vec2(2.0, k * 1.2));
            }
            for (at, open, k) in q.eyes(w, vec2(g.player.pos.x, g.player.pos.z), g.time) {
                let at = at - eye;
                let side = at.cross(Vec3::Y).normalize_or(right);
                // Auch von Weitem noch ein Bildpunkt groß
                let r = (0.050 + 0.018 * (k >> 7 & 3) as f32 / 3.0).max(at.length() * 0.0045);
                let front = -at.normalize_or(Vec3::Z) * 0.02;
                for s in [-1.0, 1.0] {
                    let m = at + side * s * r * 2.1;
                    let (a, u) = (side * r, up * r * 1.05 * open);
                    b.quad([m - a + u, m + a + u, m + a - u, m - a - u], tex::YELLOW, size, vec2(2.0, 1.15));
                    // Schlitzpupille
                    let (a, u, m) = (a * 0.26, u * 0.85, m + front);
                    b.quad([m - a + u, m + a + u, m + a - u, m - a - u], tex::YELLOW, size, vec2(2.0, 0.05));
                }
            }
            if !b.i.is_empty() {
                ctx.apply_pipeline(&self.glare);
                ctx.apply_uniforms(UniformsSource::table(&Uniforms { mvp, offset: vec4(0.0, 0.0, 0.0, g.time), night, shade }));
                b.draw(ctx);
            }
        }
        ctx.end_render_pass();
    }

    /// Sammelt alle Pflanzen, Gegenstände und die Figur als Flächen ein.
    fn collect(&mut self, g: &Game, eye: Vec3, look: Vec3, right: Vec3) {
        let w = &g.world;
        let size = Vec2::splat(ATLAS as f32);
        let b = &mut self.batch;

        // Schatten zuerst, sie liegen auf dem Boden
        let mut shadow = |p: Vec3, r: f32| {
            let mut floor = w.height(p.x, p.z);
            let mut n = w.normal(p.x, p.z);
            if let Some(y) = g.things.support(p).filter(|y| *y > floor) {
                floor = y;
                n = Vec3::Y;
            }
            if floor < w.water(p.x, p.z) - 0.6 || p.y - floor > 6.0 || (p - eye).length() > 45.0 || n.y < 0.5 {
                return;
            }
            let r = r * (1.0 - (p.y - floor).max(0.0) * 0.08);
            let u = vec3(n.y, -n.x, 0.0).normalize() * r;
            let v = n.cross(u).normalize() * r;
            let c = (vec3(p.x, floor, p.z) + n * 0.05 - eye) * 0.985;
            b.quad([c - u - v, c + u - v, c + u + v, c - u + v], tex::SHADOW, size, vec2(1.0, 1.1));
        };
        if g.player.ride.is_none() {
            shadow(g.player.pos, if g.player.magic(crate::fungus::Magic::Dragon) { 1.15 } else { 0.42 } * g.player.size());
        }
        for o in &g.things.balls {
            shadow(o.pos, o.r * 1.15);
        }
        for o in g.things.ducks.iter().filter(|d| !d.afloat) {
            shadow(o.pos, 0.34);
        }
        if let Some(q) = &g.things.goat {
            shadow(q.pos, 0.62);
        }
        for q in &g.things.hens {
            shadow(q.pos(), 0.30);
        }
        for q in &g.things.wild.critters {
            shadow(q.pos(), if q.kind == crate::wild::Kind::Deer { 0.62 } else { 0.30 });
        }
        for q in &g.things.band.folk {
            shadow(q.pos(), q.width());
        }
        for q in &g.things.cows {
            for z in [0.45, -0.45] {
                shadow(q.pos + vec3(q.face.x, 0.0, q.face.y) * z, 0.85);
            }
        }
        for v in g.things.vehicles.iter().filter(|v| v.kind == Ride::Buggy) {
            for z in [0.7, -0.7] {
                let q = v.ahead() * z;
                shadow(v.pos + vec3(q.x, 0.0, q.y), 1.25);
            }
        }
        for o in &g.things.stones {
            shadow(o.pos, 0.14 * o.size);
        }
        for c in &g.things.crates {
            shadow(c.pos, 0.95);
        }
        for c in w.chunks.values() {
            for p in c.props.iter().filter(|p| p.solid() > 0.0) {
                shadow(p.pos, 1.25_f32.max(p.solid() * 1.7));
            }
            for p in &c.props {
                let r = match p.kind { PropKind::Bush => 0.95, PropKind::Rock => 0.85, PropKind::Stump => 0.5, _ => continue };
                if (p.pos - eye).length_squared() < 700.0 {
                    shadow(p.pos, r * models::scale(p));
                }
            }
        }

        for s in w.sites_near(vec2(eye.x, eye.z), 95.0) {
            draw_site(b, &s, eye, g.time, size);
        }
        for q in g.sports.aim(w, &g.player, &g.things) {
            let at = (q - eye) * 0.98;
            let (r, u) = (right * 0.045, Vec3::Y * 0.045);
            b.quad([at - r + u, at + r + u, at + r - u, at - r - u], tex::WHITE, size, vec2(1.0, 1.1));
        }
        for c in &g.things.crates {
            draw_crate(b, c.pos - eye, c.up, size);
        }
        for o in &g.things.balls {
            let at = o.pos - eye;
            if at.dot(look) > -1.0 && at.length() < 60.0 {
                draw_ball(b, at, o.r, o.rot, tex::ball_area(o.kind as usize), size);
            }
        }
        // Farbkleckse und Graffiti folgen ihrem Gegenstand
        let mut decals = |list: &[Decal], frame: Mat4| {
            for d in list {
                let a = tex::art_area(d.art);
                let first = frame.transform_point3(d.cells[0].0[0]) - eye;
                if first.length() > 65.0 {
                    continue;
                }
                for (p, uv) in &d.cells {
                    let p = p.map(|p| frame.transform_point3(p) - eye);
                    let n = (p[3] - p[0]).cross(p[1] - p[0]).normalize_or(Vec3::Y);
                    let n = if n.dot(p[0]) > 0.0 { -n } else { n };
                    let base = b.v.len() as u32;
                    for (p, t) in p.into_iter().zip(uv) {
                        // Etwas zur Kamera gerückt, damit nichts flimmert
                        let uv = vec2(a[0] + a[2] * t.x.clamp(0.002, 0.998), a[1] + a[3] * t.y.clamp(0.002, 0.998)) / size;
                        b.v.push(Vert { pos: p * 0.997, uv, tint: vec2(0.35 + 0.65 * light(n), 1.1) });
                    }
                    b.i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
        };
        decals(&g.things.paint, Mat4::IDENTITY);
        g.things.walls.iter().for_each(|q| decals(&q.paint, q.frame()));
        g.things.wrecks.iter().for_each(|q| decals(&q.paint, q.frame()));
        g.things.vehicles.iter().for_each(|q| decals(&q.paint, q.frame()));
        g.things.crates.iter().for_each(|q| decals(&q.paint, paint::crate_frame(q)));
        g.things.balls.iter().for_each(|q| decals(&q.paint, paint::ball_frame(q)));
        g.things.ducks.iter().for_each(|q| decals(&q.paint, paint::duck_frame(q)));
        for q in g.things.pellets.iter().filter(|q| q.fill != crate::things::Fill::Egg) {
            let a = tex::art_area(if q.fill == crate::things::Fill::Mud { paint::MUD } else { q.color });
            let r = match q.fill { crate::things::Fill::Paint => 0.05, crate::things::Fill::Mud => 0.075, _ => 0.11 } * q.size;
            let spot = [a[0] + 8.0, a[1] + 11.0, 1.0, 1.0];
            cuboid(b, q.pos - eye, Vec3::X * r, Vec3::Y * r, Vec3::Z * r, [spot; 6], size);
        }
        // Feuerwerkssterne leuchten: Helligkeit über 1.5
        let up = right.cross(look);
        for s in &g.fireworks.stars {
            let at = s.pos - eye;
            let area = if s.color == crate::fireworks::WHITE { tex::WHITE } else { let a = tex::art_area(s.color); [a[0] + 8.0, a[1] + 11.0, 1.0, 1.0] };
            let (r, u) = (right * s.glow(), up * s.glow());
            b.quad([at - r + u, at + r + u, at + r - u, at - r - u], area, size, vec2(2.0, 1.1));
        }
        for c in g.things.camps.iter().filter(|c| c.burn > 0.0) {
            // Flammen: flackernde, selbst leuchtende Zungen
            let size_now = (c.burn / 12.0).clamp(0.35, 1.0);
            for k in 0..9 {
                let s = k as f32;
                let beat = (g.time * (7.0 + s) + s * 2.1).sin() * 0.5 + 0.5;
                let (area, wide, high) = [(tex::RED, 0.16, 0.42), (tex::ORANGE, 0.13, 0.56), (tex::YELLOW, 0.08, 0.36)][k / 3];
                let a = s * 2.4;
                let off = vec3(a.cos(), 0.0, a.sin()) * 0.15 * size_now + right * 0.03 * (g.time * 9.0 + s).sin();
                let foot = c.pos - eye + off + Vec3::Y * 0.12 - look * (0.02 * (k / 3) as f32);
                let (r, u) = (right * wide * size_now, Vec3::Y * high * size_now * (0.55 + 0.6 * beat));
                b.quad([foot - r * 0.25 + u, foot + r * 0.25 + u, foot + r, foot - r], area, size, vec2(2.0, 1.1));
            }
        }
        let mut string = |a: Vec3, c: Vec3| {
            let side = (c - a).cross(a - eye).normalize_or(Vec3::Y) * 0.010;
            let (a, c) = (a - eye, c - eye);
            b.quad([a + side, c + side, c - side, a - side], tex::WHITE, size, vec2(0.9, 1.1));
        };
        if let Some((from, tip)) = g.sports.spear(&g.player) {
            string(from, tip);
        }
        if let Some(at) = g.sports.bobber() {
            let f = g.player.face;
            string(g.player.pos + vec3(f.x * 1.38 - f.y * 0.10, 2.20, f.y * 1.38 + f.x * 0.10), at + Vec3::Y * 0.1);
        }
        draw_bits(b, g, eye, right, size);
        self.figure(g, eye);
    }

    /// Beide Figuren der Auswahl; wer nicht gewählt ist, steht im Schatten.
    fn pair(&mut self, q: &crate::pick::Pick, time: f32, eye: Vec3) {
        self.held.clear();
        for (k, p) in q.kids.iter().enumerate() {
            let (body, batch) = if k == 0 { (&mut self.body, &mut self.hero) } else { (&mut self.twin, &mut self.winter) };
            body.update(p, false, time);
            let (skin, held) = body.build(p, eye);
            let glow = 0.45 + 0.55 * q.front[k];
            batch.bind.images[0] = self.skins[0][2 * k];
            batch.v.extend(skin.into_iter().map(|(pos, n, uv)| Vert { pos, uv, tint: vec2((0.36 + light(n) * 0.68) * glow, 1.1) }));
            batch.i.extend(&body.index);
            braids(batch, &self.braid, &self.strands[0], &held, glow, 1.1);
            self.held.extend(held);
        }
    }

    /// Die Figur und was sie hält.
    fn figure(&mut self, g: &Game, eye: Vec3) {
        let hero_dist = (g.player.pos - eye).length();
        let carry = matches!(g.sports.act, Act::Carry { .. });
        self.body.update(&g.player, carry, g.time);
        let (skin, held) = self.body.build(&g.player, eye);
        self.held = held;
        if g.player.bird || g.player.magic(crate::fungus::Magic::Dragon) {
            // Statt der Figur steht dort ein Drache
            self.held.clear();
            return;
        }
        let fade = ((hero_dist / g.player.size() - 0.8) * 1.2).clamp(0.25, 1.1);
        let body = if g.player.pilot { &mut self.pilot } else if g.player.coat { &mut self.winter } else if g.player.suit { &mut self.suit } else { &mut self.hero };
        let kind = if g.player.pilot { 2 } else if g.player.coat { 3 } else { g.player.suit as usize };
        body.bind.images[0] = self.skins[kind][g.player.muddy as usize + 2 * g.player.girl as usize];
        body.v.extend(skin.into_iter().map(|(pos, n, uv)| Vert { pos, uv, tint: vec2(0.36 + light(n) * 0.68, fade) }));
        body.i.extend(&self.body.index);
        braids(body, &self.braid, &self.strands[g.player.suit as usize], &self.held, 1.0, fade);
    }
}

/// Die Zöpfe, mit Textur und Licht der Figur: So haben sie genau die Farbe der übrigen Haare.
fn braids(b: &mut Batch, braid: &Model, strands: &[Vec2], held: &[Held], glow: f32, fade: f32) {
    if strands.is_empty() {
        return;
    }
    for h in held.iter().filter(|h| h.item == Item::Pigtail) {
        for (k, t) in braid.i.chunks_exact(3).enumerate() {
            let uv = strands[crate::world::hash(k as i32 / 2, 0, 5) as usize % strands.len()];
            for i in t {
                let p = &braid.v[*i as usize];
                let n = h.at.transform_vector3(p.normal).normalize_or(Vec3::Y);
                b.i.push(b.v.len() as u32);
                b.v.push(Vert { pos: h.at.transform_point3(p.pos), uv, tint: vec2((0.36 + light(n) * 0.68) * glow, fade) });
            }
        }
    }
}

/// Staub, Tropfen, Funken und Laub.
fn draw_bits(b: &mut Batch, g: &Game, eye: Vec3, right: Vec3, size: Vec2) {
    for d in &g.bits {
        let at = d.pos - eye;
        let area = match d.kind {
            Bits::Dust | Bits::Smoke => tex::DUST,
            Bits::Bubble => tex::WHITE,
            Bits::Drop => tex::DROP,
            Bits::Leaf => tex::LEAF,
            Bits::Wood => tex::WOOD,
            Bits::Dirt => tex::EARTH,
            Bits::Gold | Bits::Spark => tex::YELLOW,
            Bits::Stone => tex::STEEL,
            Bits::Party => [tex::RED, tex::YELLOW, tex::BLUE, tex::WHITE, tex::ORANGE][(d.vel.x.to_bits() >> 8) as usize % 5],
            Bits::Ink => {
                let s = 0.05 + 0.06 * (3.0 - d.life).clamp(0.0, 3.0);
                let (r, u) = (right * s, Vec3::Y * s);
                b.quad([at - r + u, at + r + u, at + r - u, at - r - u], tex::EARTH, size, vec2(0.0, (d.life * 0.6).min(0.75)));
                continue;
            }
            Bits::Glim => {
                let s = 0.014 * d.life.min(1.0);
                let (r, u) = (right * s, Vec3::Y * s);
                b.quad([at - r + u, at + r + u, at + r - u, at - r - u], if d.life.to_bits() >> 9 & 1 == 0 { tex::DROP } else { tex::BLUE }, size, vec2(2.0, 1.1));
                continue;
            }
            Bits::Flame => {
                // Wächst beim Fliegen und verglüht von Gelb nach Rot
                let age = 1.0 - d.life / crate::game::FLAME_LIFE;
                let (r, u) = (right * (0.04 + 0.14 * age), Vec3::Y * (0.04 + 0.15 * age));
                let area = if age < 0.35 { tex::YELLOW } else if age < 0.75 { tex::ORANGE } else { tex::RED };
                b.quad([at - r + u, at + r + u, at + r - u, at - r - u], area, size, vec2(2.0, 1.1));
                continue;
            }
        };
        // Kleine Würfel, die sich beim Fliegen drehen
        let rot = Quat::from_rotation_y(d.life * 9.0) * Quat::from_rotation_x(d.life * 7.0);
        // Was ein Winzling aufwirbelt, ist winzig
        let r = 0.032 * if d.pos.distance(g.player.pos) < 1.5 { g.player.size() } else { 1.0 };
        cuboid(b, at, rot * Vec3::X * r, rot * Vec3::Y * r, rot * Vec3::Z * r, [area; 6], size);
    }
}

/// Bildposition eines Weltpunkts; bei Punkten außerhalb der Rand und `false`.
pub fn project(g: &Game, p: Vec3, w: f32, h: f32) -> (Vec2, bool) {
    let look = (g.cam.focus - g.cam.eye).normalize_or(vec3(0.0, 0.0, -1.0));
    let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(look);
    let v = p - g.cam.eye;
    let (x, y, z) = (v.dot(right), v.dot(up), v.dot(look));
    let f = h / 2.0 / (g.cam.fov / 2.0).tan();
    let pad = vec2(16.0, 56.0);
    if z > 0.5 {
        let q = vec2(w / 2.0 + x / z * f, h / 2.0 - y / z * f);
        if q.x > pad.x && q.x < w - pad.x {
            return (vec2(q.x, q.y.clamp(pad.y, h - 60.0)), true);
        }
    }
    (vec2(if x < 0.0 { pad.x } else { w - pad.x }, h * 0.42), false)
}

/// Bodenbelag eines Sportplatzes an der Stelle `p`.
fn turf(sites: &[Site], p: Vec2) -> Vec2 {
    let mut t = Vec2::ZERO;
    for s in sites {
        let d = p - s.target();
        match s.kind {
            // Kurz gemähter Rasen rings um die Bahn
            Kind::Golf => t.x = t.x.max(((8.6 - p.distance(s.center)) / 2.0).clamp(0.0, 1.0)),
            Kind::Basket => {
                let (along, side) = (d.dot(s.dir), d.dot(vec2(-s.dir.y, s.dir.x)).abs());
                let inside = (1.8 - along).min(along + 7.5).min(5.2 - side);
                t.y = t.y.max(inside.clamp(0.0, 1.0));
            }
            Kind::Soccer => {}
        }
    }
    t
}

/// Runder Stab mit acht Seiten.
fn stick(b: &mut Batch, p: Vec3, q: Vec3, wide: f32, area: Area, size: Vec2) {
    const N: usize = 8;
    let axis = (q - p).normalize_or(Vec3::Y);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let d = |k: usize| {
        let a = Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU);
        u * a.x + v * a.y
    };
    for k in 0..N {
        let (m, n) = (d(k) * wide, d(k + 1) * wide);
        b.quad([p + m, q + m, q + n, p + n], area, size, vec2(light((m + n).normalize()), 1.1));
    }
}

/// Quader um `c` mit den Halbachsen x, y, z; Flächen: oben, unten, +x, -x, +z, -z.
fn cuboid(b: &mut Batch, c: Vec3, x: Vec3, y: Vec3, z: Vec3, areas: [Area; 6], size: Vec2) {
    for ((n, u, v), area) in [(y, x, -z), (-y, x, z), (x, -z, y), (-x, z, y), (z, x, y), (-z, -x, y)].into_iter().zip(areas) {
        let o = c + n;
        b.quad([o - u + v, o + u + v, o + u - v, o - u - v], area, size, vec2(light(n.normalize_or(Vec3::Y)), 1.1));
    }
}

fn draw_site(b: &mut Batch, s: &Site, eye: Vec3, time: f32, size: Vec2) {
    let side = vec2(-s.dir.y, s.dir.x);
    let t = s.target();
    let base = if s.kind == Kind::Golf { s.cup() } else { s.h };
    // Punkt im Platz: seitlich, Höhe, in Zielrichtung
    let at = |x: f32, y: f32, z: f32| {
        let q = t + side * x + s.dir * z;
        vec3(q.x, base + y, q.y) - eye
    };
    let full = vec2(1.0, 1.1);
    let line = |b: &mut Batch, x0: f32, z0: f32, x1: f32, z1: f32| {
        let q = [at(x0, 0.04, z0), at(x1, 0.04, z0), at(x1, 0.04, z1), at(x0, 0.04, z1)].map(|p| p * 0.995);
        b.quad(q, tex::WHITE, size, full);
    };
    match s.kind {
        Kind::Soccer => {
            let (w, h, d) = (GOAL_HALF, GOAL_HIGH, GOAL_DEEP);
            line(b, -6.0, -0.07, 6.0, 0.07);
            for x in [-4.6, 4.6] {
                line(b, x - 0.07, -5.0, x + 0.07, 0.0);
            }
            line(b, -4.6, -5.07, 4.6, -4.93);
            line(b, -0.13, -9.13, 0.13, -8.87);
            let net = |f: f32| [tex::NET[0], tex::NET[1], tex::NET[2] * f, tex::NET[3]];
            b.quad([at(-w, h, d), at(w, h, d), at(w, 0.0, d), at(-w, 0.0, d)], net(1.0), size, full);
            for x in [-w, w] {
                b.quad([at(x, h, 0.0), at(x, h, d), at(x, 0.0, d), at(x, 0.0, 0.0)], net(0.32), size, full);
            }
            b.quad([at(-w, h, 0.0), at(w, h, 0.0), at(w, h, d), at(-w, h, d)], net(1.0), size, full);
            for x in [-w, w] {
                stick(b, at(x, 0.0, d), at(x, h, d), 0.025, tex::STEEL, size);
                stick(b, at(x, 0.0, 0.0), at(x, h, 0.0), 0.07, tex::WHITE, size);
            }
            stick(b, at(-w - 0.07, h, 0.0), at(w + 0.07, h, 0.0), 0.07, tex::WHITE, size);
        }
        Kind::Golf => {
            let r = 0.2;
            let q = [at(-r, 0.02, r), at(r, 0.02, r), at(r, 0.02, -r), at(-r, 0.02, -r)].map(|p| p * 0.995);
            b.quad(q, tex::HOLE, size, full);
            stick(b, at(0.0, 0.0, 0.0), at(0.0, 2.3, 0.0), 0.025, tex::WHITE, size);
            // Fahne flattert in drei Stücken
            let top = at(0.0, 2.3, 0.0);
            let wind = vec3(0.90, 0.0, 0.43);
            let thick = vec3(-0.43, 0.0, 0.90) * 0.02;
            let wave = |k: f32| Vec3::Y * ((time * 5.0 - k * 2.0).sin() * 0.06 * k);
            for k in 0..3 {
                let (a, c) = (k as f32, k as f32 + 1.0);
                let (p, q) = (top + wind * a * 0.24 + wave(a), top + wind * c * 0.24 + wave(c));
                let (ha, hc) = (0.5 - a * 0.13, 0.5 - c * 0.13);
                let drop = |h: f32| Vec3::Y * (0.25 - h / 2.0);
                let f = [p - drop(ha), q - drop(hc), q - drop(hc) - Vec3::Y * hc, p - drop(ha) - Vec3::Y * ha];
                b.quad(f.map(|p| p + thick), tex::RED, size, full);
                b.quad(f.map(|p| p - thick), tex::RED, size, vec2(0.7, 1.1));
                b.quad([f[0] - thick, f[1] - thick, f[1] + thick, f[0] + thick], tex::RED, size, full);
                b.quad([f[3] - thick, f[2] - thick, f[2] + thick, f[3] + thick], tex::RED, size, vec2(0.5, 1.1));
            }
        }
        Kind::Basket => {
            line(b, -1.8, -4.6, -1.68, 1.4);
            line(b, 1.68, -4.6, 1.8, 1.4);
            line(b, -1.8, -4.66, 1.8, -4.54);
            stick(b, at(0.0, 0.0, 0.95), at(0.0, RING_H + 0.5, 0.95), 0.08, tex::STEEL, size);
            stick(b, at(0.0, RING_H + 0.35, 0.95), at(0.0, RING_H + 0.35, BOARD.z), 0.05, tex::STEEL, size);
            let (x, y0, y1) = (BOARD.x, RING_H + 0.35 - BOARD.y, RING_H + 0.35 + BOARD.y);
// Brett mit Dicke; die bemalte Seite zeigt zum Spielfeld
            let half = 0.05;
            let mid = at(0.0, (y0 + y1) / 2.0, BOARD.z + half);
            let (sx, sz) = (vec3(side.x, 0.0, side.y), vec3(s.dir.x, 0.0, s.dir.y));
            let start = b.v.len();
            cuboid(b, mid, sx * x, Vec3::Y * ((y1 - y0) / 2.0), sz * half, [tex::WHITE, tex::WHITE, tex::WHITE, tex::WHITE, tex::WHITE, tex::BOARD], size);
            for v in &mut b.v[start..] {
                v.tint.x = v.tint.x.max(0.85);
            }
            let ring = |k: i32, r: f32, y: f32| {
                let v = Vec2::from_angle(k as f32 / 12.0 * std::f32::consts::TAU) * r;
                at(v.x, y, v.y)
            };
            for k in 0..12 {
                let low = RING_H - 0.5;
                let u = tex::NET[2] / 12.0;
                let area = [tex::NET[0] + (k % 2) as f32 * u, tex::NET[1], u, 13.0];
                b.quad([ring(k, RING_R, RING_H), ring(k + 1, RING_R, RING_H), ring(k + 1, RING_R * 0.6, low), ring(k, RING_R * 0.6, low)], area, size, full);
                stick(b, ring(k, RING_R, RING_H), ring(k + 1, RING_R, RING_H), 0.03, tex::ORANGE, size);
            }
        }
    }
}

fn light(n: Vec3) -> f32 {
    0.25 + 0.75 * n.dot(vec3(0.55, 0.75, 0.35).normalize()).max(0.0)
}

fn draw_crate(b: &mut Batch, at: Vec3, up: Vec3, size: Vec2) {
    let x = (Vec3::X - up * up.x).normalize();
    let z = x.cross(up);
    let c = at + Vec3::Y * HALF;
    cuboid(b, c, x * HALF, up * HALF, z * HALF, [tex::CRATE; 6], size);
}

fn draw_ball(b: &mut Batch, at: Vec3, r: f32, rot: Quat, a: Area, size: Vec2) {
    const LON: u32 = 12;
    const LAT: u32 = 8;
    let start = b.v.len() as u32;
    for i in 0..=LAT {
        let t = i as f32 / LAT as f32;
        let (sy, cy) = (t * std::f32::consts::PI).sin_cos();
        for j in 0..=LON {
            let s = j as f32 / LON as f32;
            let (sx, cx) = (s * std::f32::consts::TAU).sin_cos();
            let n = rot * vec3(cx * sy, cy, sx * sy);
            let uv = vec2(a[0] + 0.05 + s * (a[2] - 0.1), a[1] + 0.05 + t * (a[3] - 0.1)) / size;
            b.v.push(Vert { pos: at + n * r, uv, tint: vec2((light(n) * 4.0).round() / 4.0, 1.1) });
        }
    }
    for i in 0..LAT {
        for j in 0..LON {
            let k = start + i * (LON + 1) + j;
            b.i.extend([k, k + 1, k + LON + 1, k + 1, k + LON + 2, k + LON + 1]);
        }
    }
}
