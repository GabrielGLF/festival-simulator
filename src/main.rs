use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;
mod blackhole;
mod crowd;
mod drones;
mod light;
mod mainstage;
#[allow(dead_code)]
mod meshkit;
mod music;
mod post;
mod scenery;
use crowd::CrowdPlugin;
use light::LightPlugin;
use music::{Music, MusicPlugin};
#[cfg(target_arch = "wasm32")]
fn qa_raw() -> String {
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
#[wasm_bindgen(js_namespace = window, js_name = __festivalQa, getter)]
static QA: wasm_bindgen::JsValue;
}
QA.as_string().unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn qa_raw() -> String { String::new() }
fn qa_cached() -> &'static str {
static QA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
QA.get_or_init(qa_raw)
}
pub fn qa_light() -> bool {
qa_cached().split(',').next() == Some("1")
}
pub fn qa_value(key: &str) -> Option<String> {
if !qa_light() { return None; }
qa_cached().split(',').skip(1).find_map(|part| {
let (k, v) = part.split_once('=')?;
if k == key { Some(v.to_string()) } else { None }
})
}
fn main() {
App::new()
.add_plugins(
DefaultPlugins
.set(WindowPlugin {
primary_window: Some(Window {
title: "Show3D — Festival".into(),
canvas: Some("#bevy".into()),
fit_canvas_to_parent: true,
prevent_default_event_handling: false,
..default()
}),
..default()
})
.set(AssetPlugin {
meta_check: bevy::asset::AssetMetaCheck::Never,
..default()
}),
)
.insert_resource(ClearColor(post::clear_color()))
.add_plugins((MusicPlugin, CrowdPlugin, LightPlugin, scenery::SceneryPlugin, blackhole::BlackHolePlugin, post::PostPlugin, mainstage::MainstagePlugin, drones::DronesPlugin))
.add_systems(Startup, setup)
.add_systems(PostStartup, dedupe_pulse_mats)
.add_systems(Update, (rotate_ferris, sway_flags, twinkle_bulbs, bob_dj, rotate_gears))
.add_systems(
PostUpdate,
(sync_beam_heads.before(TransformSystems::Propagate), stage_glow),
)
.run();
}
#[derive(Component)]
pub(crate) struct BeamPivot {
pub idx: usize,
pub row: u8,
pub phase: f32,
pub base_tilt: f32,
pub mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct BeamHead {
idx: usize,
}
#[derive(Component)]
struct FerrisWheel;
#[derive(Component)]
struct Flag {
phase: f32,
}
#[derive(Component)]
pub(crate) struct ScreenMat {
pub mat: Handle<StandardMaterial>,
pub image: Handle<Image>,
}
#[derive(Component)]
pub(crate) struct LedPulseMat {
pub mat: Handle<StandardMaterial>,
pub base: LinearRgba,
pub order: f32,
pub kind: u8,
}
#[derive(Component)]
pub(crate) struct BlinderMat {
pub mat: Handle<StandardMaterial>,
pub idx: usize,
}
#[derive(Component)]
struct BulbMat {
mat: Handle<StandardMaterial>,
phase: f32,
}
#[derive(Component)]
struct DjFigure;
#[derive(Component)]
struct BoothSign {
mat: Handle<StandardMaterial>,
image: Handle<Image>,
}
#[derive(Component)]
struct GearDecor {
dir: f32,
}
#[derive(Component)]
struct StageGlowLight {
base_intensity: f32,
kind: u8,
}
#[derive(Component)]
pub(crate) struct WashLight {
pub base_intensity: f32,
pub idx: usize,
}
fn hash2(ix: i32, iy: i32, seed: u32) -> f32 {
let mut h = (ix as u32)
.wrapping_mul(374_761_393)
.wrapping_add((iy as u32).wrapping_mul(668_265_263))
.wrapping_add(seed.wrapping_mul(2_246_822_519));
h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}
fn vnoise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
let (x, y) = (u * period as f32, v * period as f32);
let (xi, yi) = (x.floor() as i32, y.floor() as i32);
let (xf, yf) = (x - xi as f32, y - yi as f32);
let (sx, sy) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
let w = |a: i32| a.rem_euclid(period);
let a = hash2(w(xi), w(yi), seed);
let b = hash2(w(xi + 1), w(yi), seed);
let c = hash2(w(xi), w(yi + 1), seed);
let d = hash2(w(xi + 1), w(yi + 1), seed);
a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}
fn fbm(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
let (mut sum, mut amp, mut norm) = (0.0f32, 0.55f32, 0.0f32);
let mut period = base_period.max(1);
for o in 0..octaves {
sum += amp * vnoise(u, v, period, seed + o * 131);
norm += amp;
amp *= 0.55;
period *= 2;
}
sum / norm
}
fn make_image(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
make_image_fmt(w, h, TextureFormat::Rgba8UnormSrgb, px)
}
fn make_image_linear(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
make_image_fmt(w, h, TextureFormat::Rgba8Unorm, px)
}
fn make_image_fmt(
w: u32,
h: u32,
format: TextureFormat,
px: impl Fn(u32, u32) -> [u8; 4],
) -> Image {
let mut data = Vec::with_capacity((w * h * 4) as usize);
for y in 0..h {
for x in 0..w {
data.extend_from_slice(&px(x, y));
}
}
Image::new(
Extent3d {
width: w,
height: h,
depth_or_array_layers: 1,
},
TextureDimension::D2,
data,
format,
RenderAssetUsages::default(),
)
}
fn repeat_sampler(mut img: Image, anisotropy: u16) -> Image {
let mut desc = ImageSamplerDescriptor::linear();
desc.set_address_mode(ImageAddressMode::Repeat);
if anisotropy > 1 {
desc.set_anisotropic_filter(anisotropy);
}
img.sampler = ImageSampler::Descriptor(desc);
img
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [u8; 4] {
let t = t.clamp(0.0, 1.0);
[
((a[0] + (b[0] - a[0]) * t) * 255.0) as u8,
((a[1] + (b[1] - a[1]) * t) * 255.0) as u8,
((a[2] + (b[2] - a[2]) * t) * 255.0) as u8,
255,
]
}
fn gray(v: f32) -> [u8; 4] {
let b = (v.clamp(0.0, 1.0) * 255.0) as u8;
[b, b, b, 255]
}
fn glyph(ch: char) -> [&'static str; 7] {
match ch {
'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
'C' => [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
'G' => [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
'N' => ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
'X' => ["#...#", ".#.#.", "..#..", "..#..", "..#..", ".#.#.", "#...#"],
'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
'0' => [".###.", "#..##", "#.#.#", "##..#", "#...#", "#...#", ".###."],
'1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", "#####"],
'2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
'3' => ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
'4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
'5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
'6' => [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."],
'7' => ["#####", "....#", "...#.", "..#..", "..#..", "..#..", "..#.."],
'8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
'9' => [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."],
'-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
'.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
'&' => [".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"],
'+' => [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
'!' => ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
'?' => [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
'/' => ["....#", "....#", "...#.", "..#..", ".#...", "#....", "#...."],
'(' => ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
')' => [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
_ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
}
}
fn text_mask(word: &str, w: u32, h: u32, scale: u32, cx: u32, cy: u32) -> Vec<bool> {
let mut mask = vec![false; (w * h) as usize];
let text_w = word.len() as u32 * 6 * scale - scale;
let text_h = 7 * scale;
let x0 = cx.saturating_sub(text_w / 2);
let y0 = cy.saturating_sub(text_h / 2);
for (i, ch) in word.chars().enumerate() {
let g = glyph(ch);
for gy in 0..7u32 {
for gx in 0..5u32 {
if g[gy as usize].as_bytes()[gx as usize] != b'#' {
continue;
}
for dy in 0..scale {
for dx in 0..scale {
let x = x0 + (i as u32 * 6 + gx) * scale + dx;
let y = y0 + gy * scale + dy;
if x < w && y < h {
mask[(y * w + x) as usize] = true;
}
}
}
}
}
}
mask
}
fn screen_texture() -> Image {
let (w, h) = (512u32, 256u32);
let mask = text_mask("FESTIVAL", w, h, 6, w / 2, 30);
make_image(w, h, |x, y| {
let u = x as f32 / w as f32;
let v = 1.0 - y as f32 / h as f32;
let mut c = lerp3([0.10, 0.0, 0.22], [0.02, 0.0, 0.08], v);
let a = ((u * 2.11 + v) * 4.0).fract();
let b = ((u * 2.11 - v) * 4.0).fract();
if a < 0.05 || b < 0.05 {
c = [92, 0, 58, 255]; // magenta profundo, não pastel
}
if x % 16 == 8 && y % 16 == 8 {
c = [0, 200, 255, 255];
}
let corner = (u / 0.16 + v / 0.30).min((1.0 - u) / 0.16 + v / 0.30);
if corner < 1.0 {
c = [0, 70, 255, 255];
}
let d = (u - 0.5).abs() * 2.11 + (v - 0.54).abs();
if d < 0.52 {
c = [255, 0, 110, 255];
}
if d < 0.36 {
c = [0, 70, 255, 255];
}
if d < 0.19 {
c = [255, 140, 0, 255];
}
if v > 0.82 {
let bars = 32.0;
let bi = (u * bars).floor();
let frac = (u * bars).fract();
let height = 0.04 + 0.13 * hash2(bi as i32, 7, 141);
if frac > 0.15 && frac < 0.85 && v > 1.0 - height {
c = if (bi as i32) % 2 == 0 {
[255, 140, 0, 255]
} else {
[255, 0, 110, 255]
};
}
}
if mask[((h - 1 - y) * w + x) as usize] {
c = [255, 179, 0, 255];
}
c
})
}
pub(crate) const SCREEN_PROGRAMS: [&str; 12] = [
"losango", "equalizador", "onda", "aneis", "xadrez", "listras",
"sol", "radial", "constelacao", "tipografia", "espectro", "moldura",
];
#[derive(Clone, Copy, PartialEq)]
enum ScreenFamily {
Idle,
Break,
Build,
Drop,
High,
Groove,
}
fn screen_family(music: &Music) -> ScreenFamily {
if !music.playing {
return ScreenFamily::Idle;
}
if music.drop || music.musical_state == "DROP" {
return ScreenFamily::Drop;
}
match music.musical_state.as_str() {
"BUILDUP" => ScreenFamily::Build,
"BREAKDOWN" | "LOW_ENERGY" | "INTRO" => ScreenFamily::Break,
"HIGH_ENERGY" => ScreenFamily::High,
"IDLE" | "OUTRO" => ScreenFamily::Break,
_ => {
if music.festival_energy > 78.0 {
ScreenFamily::High
} else if music.festival_energy < 32.0 {
ScreenFamily::Break
} else {
ScreenFamily::Groove
}
}
}
}
fn screen_family_table(fam: ScreenFamily) -> (&'static [usize], i64, f32) {
match fam {
ScreenFamily::Idle => (&[9, 0, 6, 8, 11], 0, 16.0),
ScreenFamily::Break => (&[8, 3, 2, 9, 6], 0, 16.0),
ScreenFamily::Build => (&[3, 5, 11, 10, 4], 0, 8.0),
ScreenFamily::Drop => (&[9, 7, 1, 4, 10], 2, 8.0),
ScreenFamily::High => (&[7, 10, 4, 1, 5], 0, 8.0),
ScreenFamily::Groove => (&[0, 2, 4, 1, 11, 6], 4, 16.0),
}
}
fn screen_program_at(fam: ScreenFamily, slot: i64) -> usize {
let (programs, offset, _) = screen_family_table(fam);
programs[(slot + offset).rem_euclid(programs.len() as i64) as usize]
}
fn qa_program() -> Option<usize> {
let v = crate::qa_value("program")?;
if let Ok(n) = v.parse::<usize>() {
return (n < SCREEN_PROGRAMS.len()).then_some(n);
}
let alias = match v.as_str() {
"eq" => "equalizador",
"tunel" => "aneis",
"tipo" => "tipografia",
other => other,
};
SCREEN_PROGRAMS.iter().position(|name| *name == alias)
}
fn mul3(c: [f32; 3], k: f32) -> [f32; 3] {
[c[0] * k, c[1] * k, c[2] * k]
}
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
let t = t.clamp(0.0, 1.0);
[
a[0] + (b[0] - a[0]) * t,
a[1] + (b[1] - a[1]) * t,
a[2] + (b[2] - a[2]) * t,
]
}
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
let (vx, vy) = (bx - ax, by - ay);
let t = (((px - ax) * vx + (py - ay) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
let (ex, ey) = (px - (ax + vx * t), py - (ay + vy * t));
(ex * ex + ey * ey).sqrt()
}
struct ScreenCtx<'a> {
music: &'a Music,
fam: ScreenFamily,
slot: i64,
beat: f32,
kick: f32,
low: f32,
mid: f32,
high: f32,
energy: f32,
vocal: f32,
speed: f32,
}
impl<'a> ScreenCtx<'a> {
fn new(music: &'a Music, t: f32, fam: ScreenFamily, slot: i64) -> Self {
let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
let beat = if music.playing { music.beat_total } else { t * 2.0 };
let kick = if music.playing {
music.pulse()
} else {
(t * 1.4).sin() * 0.5 + 0.5
};
let drop_prox = music
.beats_to_drop
.map(|b| (1.0 - b / 16.0).clamp(0.0, 1.0))
.unwrap_or(0.0);
let speed = match fam {
ScreenFamily::Break => 0.35,
ScreenFamily::Build => 0.7 + energy * 1.1 + drop_prox * 1.2,
ScreenFamily::Drop => 1.5,
ScreenFamily::High => 1.3,
ScreenFamily::Groove => 1.0,
ScreenFamily::Idle => 0.5,
};
Self {
music,
fam,
slot,
beat,
kick,
low: music.low.clamp(0.0, 1.0),
mid: music.mid.clamp(0.0, 1.0),
high: music.high.clamp(0.0, 1.0),
energy,
vocal: (music.instruments.vocal * music.hand.eq_mid_k()).clamp(0.0, 1.0),
speed,
}
}
}
#[derive(Default)]
pub(crate) struct ScreenScratch {
grid: Vec<[f32; 3]>,
prev: Vec<[f32; 3]>,
pcol: Vec<[f32; 3]>,
mask: Vec<bool>,
frame: Vec<u8>,
}
pub(crate) fn screen_grid(
music: &Music,
t: f32,
primary: [f32; 3],
accent: [f32; 3],
cols: usize,
rows: usize,
scratch: &mut ScreenScratch,
) {
let fam = screen_family(music);
let (_, _, period) = screen_family_table(fam);
let (slot, wipe) = if fam == ScreenFamily::Idle {
((t / 8.0).floor() as i64, ((t % 8.0) / 0.5).min(1.0))
} else {
let slot = (music.beat_total / period).floor() as i64;
let pos = music.beat_total.rem_euclid(period);
(slot, pos.min(1.0)) // wipe de 1 beat a partir da fronteira
};
let ctx = ScreenCtx::new(music, t, fam, slot);
let ScreenScratch { grid, prev, pcol, mask, .. } = scratch;
if music.silence {
render_screen_program(usize::MAX, &ctx, primary, accent, cols, rows, grid, pcol, mask);
return;
}
if let Some(program) = qa_program() {
render_screen_program(program, &ctx, primary, accent, cols, rows, grid, pcol, mask);
return;
}
render_screen_program(
screen_program_at(fam, slot), &ctx, primary, accent, cols, rows, grid, pcol, mask,
);
if wipe >= 1.0 || !music.playing && fam != ScreenFamily::Idle {
return;
}
render_screen_program(
screen_program_at(fam, slot - 1), &ctx, primary, accent, cols, rows, prev, pcol, mask,
);
let front = wipe * 1.15 - 0.075;
for cy in 0..rows {
for cx in 0..cols {
let diag = (cx as f32 / cols as f32) * 0.7 + (cy as f32 / rows as f32) * 0.3;
let i = cy * cols + cx;
if diag > front {
grid[i] = prev[i];
} else if (diag - front).abs() < 0.02 {
grid[i] = accent;
}
}
}
}
#[allow(clippy::too_many_arguments)]
fn render_screen_program(
program: usize,
ctx: &ScreenCtx,
primary: [f32; 3],
accent: [f32; 3],
cols: usize,
rows: usize,
out: &mut Vec<[f32; 3]>,
pcol: &mut Vec<[f32; 3]>,
mask: &mut Vec<bool>,
) {
let music = ctx.music;
let inst = &music.instruments;
let aspect = cols as f32 / rows as f32;
pcol.clear();
pcol.extend((0..cols).map(|cx| {
let g = music.hand.gradient(cx as f32 / cols as f32 * 2.0 - 1.0);
mix3(primary, accent, g)
}));
let mut bars = [0.0f32; 24];
for (i, bar) in bars.iter_mut().enumerate() {
let (band, ins) = match i {
0..=5 => (ctx.low, inst.kick.max(inst.bass)),
6..=11 => (ctx.low.max(ctx.mid * 0.8), inst.bass),
12..=17 => (ctx.mid, inst.vocal.max(inst.snare)),
_ => (ctx.high, inst.hat),
};
let wobble = 0.60 + 0.40 * (i as f32 * 2.7 + ctx.beat * 3.0).sin();
let idle = 0.32 + 0.24 * (ctx.beat * 2.2 + i as f32 * 0.55).sin().abs();
let level = if music.playing {
band * wobble + ins * 0.38
} else {
idle
};
*bar = level.clamp(0.04, 1.0);
}
let mut word_geom = (0usize, cols, rows);
if program == 9 {
let words: &[&str] = match ctx.fam {
ScreenFamily::Drop => &["DROP", "GABRIEL", "DROP", "FESTIVAL"],
ScreenFamily::High => &["ENERGY", "FESTIVAL", "GABRIEL", "NOITE"],
ScreenFamily::Build => &["VEM", "ENERGY", "FESTIVAL"],
ScreenFamily::Break => &["NOITE", "GABRIEL", "FESTIVAL"],
ScreenFamily::Idle => &["FESTIVAL", "GABRIEL", "NOITE"],
ScreenFamily::Groove => &["GABRIEL", "FESTIVAL", "GROOVE", "NOITE"],
};
let word = words[ctx.slot.rem_euclid(words.len() as i64) as usize];
let sx = cols as f32 * 0.985 / (word.len() * 6 - 1) as f32;
let sy = (sx * 1.45).min(rows as f32 / 7.35);
let text_w = ((word.len() * 6 - 1) as f32 * sx) as usize;
let text_h = (7.0 * sy) as usize;
let x0 = cols.saturating_sub(text_w) / 2;
let bounce = if ctx.kick > 0.72 { 1usize } else { 0 };
let y0 = (rows.saturating_sub(text_h) / 2).saturating_sub(bounce);
word_geom = (x0, text_w, y0 + text_h + 1);
mask.clear();
mask.resize(cols * rows, false);
for cy in 0..rows {
for cx in 0..cols {
if cx < x0 || cy < y0 {
continue;
}
let lx = (cx - x0) as f32 / sx;
let ly = (cy - y0) as f32 / sy;
if ly >= 7.0 {
continue;
}
let ch_idx = (lx / 6.0) as usize;
let gx = (lx % 6.0) as usize;
if ch_idx >= word.len() || gx > 4 {
continue;
}
let ch = word.chars().nth(ch_idx).unwrap_or(' ');
if glyph(ch)[ly as usize].as_bytes()[gx] == b'#' {
mask[cy * cols + cx] = true;
}
}
}
} else {
mask.clear();
}
const CONST_A: [(f32, f32); 7] = [
(-0.72, -0.26), (-0.46, -0.04), (-0.20, -0.31), (0.05, -0.10),
(0.30, -0.33), (0.56, -0.08), (0.80, -0.29),
];
const CONST_B: [(f32, f32); 5] = [
(-0.62, 0.30), (-0.30, 0.14), (0.02, 0.32), (0.36, 0.16), (0.68, 0.34),
];
out.clear();
out.resize(cols * rows, [0.0f32; 3]);
for cy in 0..rows {
let v = (cy as f32 + 0.5) / rows as f32;
let dy = v - 0.5;
for cx in 0..cols {
let u = (cx as f32 + 0.5) / cols as f32;
let dx = (u - 0.5) * aspect;
let p = pcol[cx];
let a = accent;
let lattice = ((dx * 1.35 + dy * 2.1) * 2.6 - ctx.beat * 0.12).fract();
let mut bg = mix3(mul3(p, 0.13), mul3(a, 0.10), v);
if lattice < 0.10 {
bg = mul3(a, 0.20 + 0.10 * ctx.kick);
}
if cx % 5 == 2 && cy % 5 == 2 {
bg = mul3(a, 0.24 + 0.22 * inst.hat);
}
if cx == 0 || cy == 0 || cx + 1 == cols || cy + 1 == rows {
bg = mul3(a, 0.34 + 0.30 * ctx.kick);
}
let r = (dx * dx + dy * dy).sqrt();
let c: [f32; 3] = match program {
usize::MAX => {
let d = dx.abs() * 0.58 + (dy + 0.02).abs();
if (d - 0.46).abs() < 0.018 {
mul3(p, 0.30)
} else if cx % 3 == 0 && cy % 3 == 0 {
mul3(a, 0.05)
} else {
[0.0, 0.0, 0.0]
}
}
0 => {
let state_k = match ctx.fam {
ScreenFamily::Break => -0.055,
ScreenFamily::Build => 0.03 * ctx.energy,
_ => 0.0,
};
let radius = (0.40 + 0.045 * ctx.kick + 0.04 * ctx.low
+ 0.03 * inst.bass + state_k
+ if ctx.fam == ScreenFamily::Drop { 0.05 } else { 0.0 })
.min(0.54);
let d = dx.abs() * 0.58 + (dy + 0.02).abs();
let mut c = bg;
if cx % 4 == 2 && cy % 4 == 2 {
c = mul3(a, 0.12 + 0.25 * ctx.high + 0.35 * inst.hat);
}
if d > radius + 0.04 && d < 1.08 {
let ring = (d * 7.0 - ctx.beat * 0.5).fract();
if ring < 0.10 {
c = mul3(a, 0.16 + 0.20 * ctx.kick);
}
}
if music.playing {
let pulse_d = radius + 0.03 + 0.20 * music.beat_phase;
if (d - pulse_d).abs() < 0.012 {
c = mul3(p, 1.0 - music.beat_phase * 0.75);
}
}
if d < radius {
c = if d > radius - 0.022 {
a
} else if d > radius * 0.78 {
p
} else if d > radius * 0.70 {
[0.0, 0.0, 0.0]
} else if d > radius * 0.46 {
a
} else if d > radius * 0.38 {
[0.0, 0.0, 0.0]
} else if d > radius * 0.16 {
p
} else {
a
};
}
if v > 0.86 {
let bi = ((u * 24.0).floor() as usize).min(23);
let frac = (u * 24.0).fract();
let top = 0.985 - bars[bi] * 0.11;
if frac > 0.16 && frac < 0.86 && v > top {
c = if bi % 2 == 0 { p } else { a };
}
}
c
}
1 => {
let bi = ((u * 24.0).floor() as usize).min(23);
let frac = (u * 24.0).fract();
let base = 0.985;
let top = base - bars[bi] * 0.955;
let mut c = bg;
if frac < 0.08 {
c = mul3(p, 0.14);
}
if frac > 0.20 && frac < 0.80 {
if v >= top && v <= base {
c = if cy % 3 == 2 {
[0.0, 0.0, 0.0] // segmento apagado
} else if v < top + 0.035 {
a // cap da barra
} else if v < base - 0.55 {
a
} else {
p
};
} else if v > base && v < base + bars[bi] * 0.05 {
c = mul3(p, 0.35); // reflexo curto
}
}
if (v - base).abs() < 0.012 {
c = mul3(a, 0.45 + 0.55 * ctx.kick);
}
c
}
2 => {
let amp = 0.24 + 0.20 * ctx.low + 0.10 * inst.kick
+ 0.08 * ctx.energy;
let wave = |uu: f32, ph: f32| {
0.5 + amp * (uu * 12.57 - ctx.beat * PI + ph).sin()
+ amp * 0.45 * ctx.mid
* (uu * 25.13 + ctx.beat * 2.0 + ph).sin()
+ amp * 0.25 * ctx.high
* (uu * 50.27 - ctx.beat * 4.0).sin()
};
let wy = wave(u, 0.0);
let ey = wave(u, 1.1);
let mut c = bg;
if cx % 6 == 3 && cy % 6 == 3 {
c = mul3(a, 0.10 + 0.20 * inst.hat);
}
if (v - 0.5).abs() < 0.008 {
c = mul3(p, 0.30); // eixo
}
if (wy < 0.5 && v > wy && v < 0.5)
|| (wy >= 0.5 && v < wy && v > 0.5)
{
c = mul3(p, 0.32); // véu entre onda e eixo
}
if (v - ey).abs() < 0.022 {
c = mul3(p, 0.85);
}
if (v - wy).abs() < 0.040 {
c = a;
} else if (v - wy).abs() < 0.065 {
c = p;
}
let top_wave = wy - 0.46;
let bot_wave = wy + 0.46;
if (v - top_wave).abs() < 0.026 || (v - bot_wave).abs() < 0.026 {
c = mul3(a, 0.72);
} else if (v - top_wave).abs() < 0.050
|| (v - bot_wave).abs() < 0.050
{
c = mul3(p, 0.72);
}
if v < 0.035 || v > 0.965 {
c = mul3(a, 0.55 + 0.35 * ctx.kick);
}
c
}
3 => {
let rect = ctx.slot.rem_euclid(2) == 1;
let m = if rect {
(dx.abs() * 0.34).max(dy.abs())
} else {
((dx * 0.58).powi(2) + dy.powi(2)).sqrt()
};
let dir = if ctx.fam == ScreenFamily::Build { 1.0 } else { -1.0 };
let phase = m * 6.5 + dir * ctx.beat * 0.55 * ctx.speed;
let band = phase.fract();
let idx = phase.floor() as i64;
let mut c = if band > 0.84 {
[0.0, 0.0, 0.0]
} else {
match idx.rem_euclid(3) {
0 => p,
1 => bg,
_ => mul3(a, 0.88),
}
};
if m > 0.78 {
c = mul3(c, 0.72);
}
if m < 0.065 + 0.035 * ctx.kick {
c = a;
}
c
}
4 => {
let beat_i = ctx.beat.floor() as i64;
let bx = (u * 12.0).floor() as i64;
let by = (v * 5.0).floor() as i64;
let snare_flip = if inst.snare > 0.6 { 1 } else { 0 };
let parity = (bx + by + beat_i + snare_flip).rem_euclid(2);
let mut c = if parity == 0 {
mul3(p, 0.82 + 0.18 * ctx.kick)
} else {
mul3(p, 0.10)
};
if (bx + 2 * by + beat_i / 2).rem_euclid(7) == 0 && parity == 0 {
c = a;
}
if (u * 12.0).fract() < 0.045 || (v * 5.0).fract() < 0.075 {
c = [0.0, 0.0, 0.0];
}
if r < 0.15 + 0.03 * ctx.kick {
c = [0.0, 0.0, 0.0];
} else if r < 0.185 + 0.03 * ctx.kick {
c = a;
}
c
}
5 => {
let dir = if ctx.slot.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
let s = (dx * 0.85 + dy * 1.35) * dir
+ ctx.beat * 0.20 * ctx.speed;
let band = (s * 2.3).fract();
if band < 0.40 {
p
} else if band < 0.50 {
[0.0, 0.0, 0.0]
} else if band < 0.76 {
mul3(a, 0.72 + 0.28 * ctx.kick)
} else {
bg
}
}
6 => {
let sun_r = 0.40 + 0.05 * ctx.low + 0.03 * ctx.kick;
let sd = ((dx * 0.58).powi(2) + (dy - 0.02).powi(2)).sqrt();
let mut c = bg;
if v < 0.72 && hash2(cx as i32, cy as i32, 91) > 0.955 {
c = mul3(a, 0.25 + 0.45 * inst.hat);
}
if v > 0.72 {
let gy = v - 0.72;
let hline = (gy.sqrt() * 7.0 - ctx.beat * 0.5)
.fract()
< 0.30;
let vline = ((u - 0.5) / (0.22 + gy * 2.4) * 1.6)
.fract()
.abs()
< 0.09;
if hline || vline {
c = mul3(a, 0.70 + 0.30 * ctx.mid);
}
}
if sd < sun_r {
let slit = v > 0.60 && cy % 4 == 3;
let slit2 = v > 0.72 && cy % 4 == 2;
c = if slit || slit2 {
[0.0, 0.0, 0.0]
} else if v < 0.52 {
p
} else {
a
};
}
if (v - 0.72).abs() < 0.010 {
c = a; // linha do horizonte
}
c
}
7 => {
let ang = dy.atan2(dx) / (2.0 * PI) + 0.5;
let idx = (ang * 16.0).floor() as i64 + ctx.beat.floor() as i64;
let reach = 0.72 + 0.28 * ctx.energy + 0.12 * ctx.kick;
let er = ((dx * 0.58).powi(2) + dy.powi(2)).sqrt();
let mut c = bg;
if er < reach {
c = if idx.rem_euclid(4) == 0 {
a
} else if idx.rem_euclid(2) == 0 {
p
} else {
mul3(p, 0.12)
};
}
if (er - reach).abs() < 0.018 {
c = a;
}
if r < 0.10 + 0.04 * ctx.kick {
c = a;
} else if r < 0.135 + 0.04 * ctx.kick {
c = [0.0, 0.0, 0.0];
}
c
}
8 => {
let mut c = bg;
for line in [CONST_A.as_slice(), CONST_B.as_slice()] {
for w in line.windows(2) {
if seg_dist(dx * 0.62, dy, w[0].0, w[0].1, w[1].0, w[1].1)
< 0.011
{
c = mul3(p, 0.50);
}
}
}
let h = hash2(cx as i32, cy as i32, 77);
if h > 0.925 {
let tw = 0.5
+ 0.5 * (ctx.beat * PI * ctx.speed + h * 40.0).sin();
let star = mix3(a, [1.0, 1.0, 1.0], 0.30);
c = mul3(star, (0.25 + 0.75 * tw) * (0.55 + 0.45 * inst.hat));
}
for (nx, ny) in CONST_A.iter().chain(CONST_B.iter()) {
if (dx * 0.62 - nx).abs() < 0.016 && (dy - ny).abs() < 0.055
|| (dy - ny).abs() < 0.016 && (dx * 0.62 - nx).abs() < 0.055
{
c = a;
}
}
let moon = ((dx * 0.62 - 0.82) * (dx * 0.62 - 0.82)
+ (dy + 0.33) * (dy + 0.33))
.sqrt();
if (moon - 0.085).abs() < 0.015 {
c = a;
}
c
}
9 => {
let mut c = if ((dx * 0.85 + dy * 1.35) * 2.3).fract() < 0.5 {
bg
} else {
mul3(p, 0.11)
};
let i = cy * cols + cx;
let at = |x: i64, y: i64| -> bool {
x >= 0 && y >= 0 && x < cols as i64 && y < rows as i64
&& mask[y as usize * cols + x as usize]
};
if at(cx as i64 - 1, cy as i64 - 1) {
c = p; // sombra deslocada
}
let thick = ctx.vocal > 0.55
&& (at(cx as i64 - 1, cy as i64)
|| at(cx as i64 + 1, cy as i64));
if mask[i] || thick {
c = a;
}
c
}
10 => {
let ang = dy.atan2(dx) / (2.0 * PI) + 0.5;
let sector = (ang * 32.0 + ctx.beat * 0.5).floor() as i64;
let frac = (ang * 32.0 + ctx.beat * 0.5).fract();
let f = sector.rem_euclid(32) as f32 / 32.0;
let (band, ins) = if f < 0.33 {
(ctx.low, inst.kick.max(inst.bass))
} else if f < 0.66 {
(ctx.mid, inst.snare.max(inst.vocal))
} else {
(ctx.high, inst.hat)
};
let wobble = 0.70
+ 0.30 * (sector as f32 * 1.93 + ctx.beat * 3.0).sin();
let level = if music.playing {
(band * wobble + ins * 0.40).clamp(0.05, 1.0)
} else {
0.35 + 0.25 * (sector as f32 * 0.7 + ctx.beat).sin().abs()
};
let inner = 0.13;
let outer = inner + level * 0.66;
let er = ((dx * 0.58).powi(2) + dy.powi(2)).sqrt();
let mut c = bg;
if cx % 6 == 3 && cy % 6 == 3 {
c = mul3(a, 0.10 + 0.20 * inst.hat);
}
if frac > 0.22 && er >= inner && er <= outer {
c = if er > outer - 0.05 { a } else { p };
}
if (er - inner).abs() < 0.014 {
c = mul3(a, 0.70);
}
if r < 0.105 + 0.04 * ctx.kick {
c = p;
}
c
}
_ => {
let e = cx.min(cy).min(cols - 1 - cx).min(rows - 1 - cy);
let mut c = bg;
if cx % 6 == 3 && cy % 6 == 3 {
c = mul3(a, 0.08 + 0.18 * inst.hat);
}
let d = dx.abs() * 0.58 + dy.abs();
if (d - (0.40 + 0.04 * ctx.kick)).abs() < 0.022 {
c = a;
} else if d < 0.40 {
c = mul3(p, 0.16 + 0.20 * ctx.kick);
}
if e == 0 || e == 3 || e == 6 || e == 10 {
let head = (ctx.beat * 0.25 * ctx.speed
+ if inst.snare > 0.6 { 0.125 } else { 0.0 })
.fract();
let pos = (dy.atan2(dx) / (2.0 * PI) + 0.5).fract();
let dist = (pos - head).abs().min(1.0 - (pos - head).abs());
let seg = 0.10 + 0.14 * ctx.energy;
c = if dist < seg {
a
} else if dist < seg + 0.10 {
p
} else {
mul3(p, 0.45)
};
}
if e < 3 && (cx < 3 || cx >= cols - 3) && (cy < 3 || cy >= rows - 3)
{
let corner = (cx >= cols - 3) as i64 + 2 * (cy >= rows - 3) as i64;
c = if (corner + ctx.beat.floor() as i64).rem_euclid(2) == 0 {
a
} else {
p
};
}
c
}
};
out[cy * cols + cx] = c;
}
}
if program == 9 {
let y = word_geom.2;
if y < rows {
for cx in word_geom.0..(word_geom.0 + word_geom.1).min(cols) {
let chase = ((cx as f32 / cols as f32) * 12.0 - ctx.beat * 2.0)
.fract();
if chase < 0.55 {
out[y * cols + cx] = if chase < 0.18 { accent } else { pcol[cx] };
}
}
}
}
}
fn draw_screen_graphic(
music: &Music,
t: f32,
primary: [f32; 3],
accent: [f32; 3],
scratch: &mut ScreenScratch,
) {
const MASKS: [u8; 6] = [0b001100, 0b011110, 0b111111, 0b111111, 0b011110, 0b001100];
const BLACK: [u8; 4] = [0, 0, 0, 255];
let (cols, rows) = (86usize, 43usize); // células de 6 px
screen_grid(music, t, primary, accent, cols, rows, scratch);
let grid = &scratch.grid;
let data = &mut scratch.frame;
data.clear();
data.reserve(512 * 256 * 4);
for y in 0..256usize {
let cy = ((255 - y) / 6).min(rows - 1);
let mask = MASKS[y % 6];
for cx in 0..cols {
let c = grid[cy * cols + cx];
let px = [
(c[0].clamp(0.0, 1.0) * 255.0) as u8,
(c[1].clamp(0.0, 1.0) * 255.0) as u8,
(c[2].clamp(0.0, 1.0) * 255.0) as u8,
255,
];
let seg: [[u8; 4]; 6] =
std::array::from_fn(|i| if mask >> i & 1 == 1 { px } else { BLACK });
let width = (512 - cx * 6).min(6);
data.extend_from_slice(&seg.as_flattened()[..width * 4]);
}
}
}
fn led_overlay_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let mut a = 0u8;
if x % 4 == 3 || y % 4 == 3 {
a = a.max(44); // vao entre pixels (grade grafica dura)
}
if y % 2 == 1 {
a = a.max(22); // scanline sutil
}
if x % 64 == 0 || y % 64 == 0 {
a = a.max(140); // emenda entre cabinets
}
[0, 0, 0, a]
}),
4,
)
}
fn sign_texture() -> Image {
let (w, h) = (1024u32, 128u32);
let mask = text_mask("FESTIVAL", w, h, 13, w / 2, h / 2 - 4);
let at = |x: i32, y: i32| -> bool {
x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && mask[(y as u32 * w + x as u32) as usize]
};
make_image(w, h, |x, y| {
let yy = h - 1 - y; // textura inverte na vertical
let (u, v) = (x as f32 / w as f32, yy as f32 / h as f32);
let wear = fbm(u, v, 8, 3, 55);
let mut c = [
(5.0 + wear * 5.0) as u8,
(3.0 + wear * 3.0) as u8,
(13.0 + wear * 9.0) as u8,
255,
];
if x < 5 || y < 5 || x >= w - 5 || yy >= h - 5 {
c = [110, 76, 26, 255];
}
for (rx, ry) in [(16u32, 16u32), (w - 16, 16), (16, h - 16), (w - 16, h - 16)] {
if (x as i32 - rx as i32).abs() <= 3 && (yy as i32 - ry as i32).abs() <= 3 {
c = [120, 125, 135, 255];
}
}
let (xi, yi) = (x as i32, yy as i32);
let near = at(xi - 4, yi) || at(xi + 4, yi) || at(xi, yi - 4) || at(xi, yi + 4)
|| at(xi - 3, yi - 3) || at(xi + 3, yi + 3) || at(xi - 3, yi + 3) || at(xi + 3, yi - 3);
if near {
c = [150, 70, 10, 255]; // halo quente ao redor da letra
}
if at(xi, yi) {
c = lerp3([1.0, 0.98, 0.92], [1.0, 0.58, 0.10], v);
if x % 4 == 3 || yy % 4 == 3 {
c = [(c[0] as f32 * 0.45) as u8, (c[1] as f32 * 0.45) as u8, (c[2] as f32 * 0.45) as u8, 255];
}
}
if (100..=104).contains(&yy) && (140..w - 140).contains(&x) {
c = [255, 205, 90, 255];
}
c
})
}
fn flag_texture(i: usize, base: [f32; 3]) -> Image {
let dark = [base[0] * 0.35, base[1] * 0.35, base[2] * 0.45];
let light = [
(base[0] + 0.30).min(1.0),
(base[1] + 0.30).min(1.0),
(base[2] + 0.30).min(1.0),
];
make_image(128, 80, |x, y| {
let u = x as f32 / 128.0;
let v = y as f32 / 80.0;
let mut c = lerp3(dark, base, v);
match i % 4 {
0 => {
if (v * 5.0).fract() < 0.28 {
c = lerp3(light, light, 0.0);
}
}
1 => {
let d = ((u - 0.5) * 1.6).powi(2) + (v - 0.5).powi(2);
if d < 0.055 {
c = [255, 225, 170, 255];
} else if d < 0.10 {
c = lerp3(light, light, 0.0);
}
}
2 => {
let ch = ((u * 3.0) + (v - 0.5).abs() * 2.2).fract();
if ch < 0.30 {
c = lerp3(light, light, 0.0);
}
}
_ => {
if (u - 0.5).abs() * 1.6 + (v - 0.5).abs() < 0.30 {
c = [240, 245, 255, 255];
}
}
}
let fold = 0.78 + 0.22 * (u * 28.0 + v * 3.0).sin();
let seam = if x < 3 || y < 3 || x > 124 || y > 76 { 0.55 } else { 1.0 };
[
(c[0] as f32 * fold * seam) as u8,
(c[1] as f32 * fold * seam) as u8,
(c[2] as f32 * fold * seam) as u8,
255,
]
})
}
fn floor_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
let broad = fbm(u, v, 5, 3, 20);
let grain = fbm(u, v, 48, 3, 21);
let mut b = 0.55 + broad * 0.55 + grain * 0.35;
if x % 128 == 0 || y % 128 == 0 {
b *= 0.55; // emenda entre placas, escura
}
if hash2(x as i32, y as i32, 22) > 0.997 {
b *= 1.9; // pedrisco ocasional pegando luz
}
[
(13.0 * b) as u8,
(13.0 * b) as u8,
(20.0 * b) as u8,
255,
]
}),
8,
)
}
fn grass_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
let n = fbm(u, v, 32, 4, 33);
let dry = fbm(u, v, 5, 3, 34);
[
(3.0 + dry * 7.0 + n * 3.0) as u8,
(8.0 + n * 12.0) as u8,
(5.0 + n * 5.0) as u8,
255,
]
}),
8,
)
}
fn wing_texture() -> Image {
repeat_sampler(
make_image(256, 512, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 512.0);
let mut lum = 0.58f32; // campo chapado
let a = ((u + v) * 3.0).fract();
let b = ((u - v) * 3.0).fract();
let cell = (((u + v) * 3.0).floor() + ((u - v) * 3.0).floor()) as i32;
if (0.30..0.70).contains(&a) && (0.30..0.70).contains(&b) {
lum = if cell % 2 == 0 { 0.88 } else { 0.30 };
}
let diag = (u + v * 2.0).fract();
if diag < 0.11 {
lum = 0.06;
} else if diag < 0.155 {
lum = 0.95;
}
if a < 0.055 || b < 0.055 {
lum = 0.05;
}
if y % 128 < 3 || x % 128 < 3 {
lum = 0.04;
}
let (dx, dy) = ((x % 16) as i32 - 8, (y % 16) as i32 - 8);
if dx * dx + dy * dy <= 5 && lum > 0.20 {
lum = 0.95;
}
gray(lum)
}),
4,
)
}
fn wear_texture() -> Image {
repeat_sampler(
make_image(512, 512, |x, y| {
let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
let blotch = fbm(u, v, 6, 4, 41);
let streak = fbm(u * 0.12, v, 3, 3, 42); // escorrido vertical
let grain = fbm(u, v, 64, 2, 43);
let mut val = 0.86 - blotch * 0.30 - streak * 0.14 + (grain - 0.5) * 0.10;
let scratch = vnoise(u, v, 180, 44);
if scratch > 0.965 {
val += 0.22;
}
gray(val)
}),
4,
)
}
fn mr_texture(rough_lo: f32, rough_hi: f32, metal_lo: f32, metal_hi: f32, seed: u32) -> Image {
repeat_sampler(
make_image_linear(256, 256, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
let dirt = fbm(u, v, 6, 4, seed);
let grain = fbm(u, v, 48, 2, seed + 1);
let rough = rough_lo + (rough_hi - rough_lo) * (dirt * 0.75 + grain * 0.25);
let metal = metal_hi - (metal_hi - metal_lo) * dirt;
[
255,
(rough.clamp(0.0, 1.0) * 255.0) as u8,
(metal.clamp(0.0, 1.0) * 255.0) as u8,
255,
]
}),
4,
)
}
fn deck_texture() -> Image {
repeat_sampler(
make_image(512, 512, |x, y| {
let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
let n = fbm(u, v, 18, 4, 51);
let mut c = [
(15.0 + n * 10.0) as u8,
(13.0 + n * 8.0) as u8,
(12.0 + n * 7.0) as u8,
255,
];
if x % 128 == 0 || y % 128 == 0 {
c = [8, 7, 7, 255]; // emenda entre chapas
}
let (lx, ly) = (x % 128, y % 128);
if (lx == 8 || lx == 119) && (ly == 8 || ly == 119) {
c = [80, 84, 92, 255];
}
if vnoise(u, v, 90, 52) > 0.972 {
c = [48, 44, 40, 255];
}
c
}),
8,
)
}
fn scenography_texture() -> Image {
repeat_sampler(
make_image(512, 512, |x, y| {
let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
let n = fbm(u, v, 10, 4, 61);
let diamond = ((u + v) * 14.0).fract().min(((u - v) * 14.0).fract());
let sheen = if diamond < 0.06 { 7.0 } else { 0.0 };
let mut c = [
(15.0 + n * 13.0 + sheen) as u8,
(8.0 + n * 8.0) as u8,
(34.0 + n * 24.0 + sheen) as u8,
255,
];
if x % 128 == 0 || y % 256 == 0 {
c = [7, 4, 16, 255]; // emenda de painel
}
if x % 128 == 3 {
c = [96, 66, 24, 255]; // filete dourado
}
let (lx, ly) = (x % 128, y % 256);
if (lx == 10 || lx == 117) && (ly % 32 == 10) {
c = [95, 100, 110, 255]; // rebite
}
c
}),
4,
)
}
fn drape_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
let fold = 0.55 + 0.45 * (u * 44.0 + fbm(u, v, 4, 2, 71) * 5.0).sin();
let n = fbm(u, v, 40, 3, 72);
let b = fold * (0.7 + n * 0.5);
[
(9.0 * b) as u8,
(8.0 * b) as u8,
(16.0 * b) as u8,
255,
]
}),
4,
)
}
fn roof_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
let n = fbm(u, v, 8, 4, 81);
let mut c = [
(16.0 + n * 10.0) as u8,
(17.0 + n * 10.0) as u8,
(25.0 + n * 14.0) as u8,
255,
];
if x % 64 == 0 {
c = [9, 10, 16, 255];
}
c
}),
4,
)
}
fn grille_texture() -> Image {
repeat_sampler(
make_image(256, 256, |x, y| {
let row = y / 8;
let ox = if row % 2 == 0 { 0 } else { 4 };
let (lx, ly) = ((x + ox) % 8, y % 8);
let d = ((lx as f32 - 3.5).powi(2) + (ly as f32 - 3.5).powi(2)).sqrt();
if d < 2.4 {
[4, 4, 6, 255] // furo
} else if ly > 5 && d < 3.4 {
[58, 62, 72, 255] // labio iluminado
} else {
let n = fbm(x as f32 / 256.0, y as f32 / 256.0, 20, 2, 91);
let b = 20.0 + n * 12.0;
[b as u8, b as u8, (b * 1.12) as u8, 255]
}
}),
8,
)
}
fn barricade_texture() -> Image {
repeat_sampler(
make_image(128, 128, |x, y| {
if x % 16 < 3 || y % 16 < 3 {
[72, 77, 88, 255] // arame galvanizado
} else {
[10, 11, 15, 255] // vao (escuro atras)
}
}),
8,
)
}
fn case_texture() -> Image {
let (w, h) = (256u32, 256u32);
let mask = text_mask("FESTIVAL", w, h, 3, w / 2, 84);
let mask2 = text_mask("AUDIO", w, h, 3, w / 2, 130);
make_image(w, h, |x, y| {
let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
let n = fbm(u, v, 22, 4, 101);
let mut c = [
(16.0 + n * 14.0) as u8,
(16.0 + n * 14.0) as u8,
(19.0 + n * 16.0) as u8,
255,
];
if vnoise(u, v, 120, 102) > 0.968 {
c = [48, 50, 56, 255]; // arranhao no laminado
}
let idx = (y * w + x) as usize;
if mask[idx] || mask2[idx] {
c = [128, 132, 140, 255]; // stencil branco gasto
}
if (150..156).contains(&y) && (40..216).contains(&x) {
c = [150, 108, 28, 255]; // faixa de identificacao
}
c
})
}
fn ramp_texture() -> Image {
repeat_sampler(
make_image(128, 128, |x, y| {
let (u, v) = (x as f32 / 128.0, y as f32 / 128.0);
let n = fbm(u, v, 16, 3, 111);
if ((x + y) / 16) % 2 == 0 {
[
(138.0 - n * 42.0) as u8,
(102.0 - n * 32.0) as u8,
20,
255,
]
} else {
[18, 18, 20, 255]
}
}),
4,
)
}
fn sign_text(music: &Music) -> String {
if let Some(t) = crate::qa_value("track") {
return normalize_sign(&t.replace('_', " "));
}
let raw = match (&music.track_artist, &music.track_title) {
(Some(a), Some(t)) if !a.trim().is_empty() => format!("{a} - {t}"),
(_, Some(t)) => t.clone(),
_ => String::new(),
};
let s = normalize_sign(&raw);
if s.trim().is_empty() { "FESTIVAL".into() } else { s }
}
fn normalize_sign(raw: &str) -> String {
raw.chars().map(|c| {
let u = c.to_uppercase().next().unwrap_or(' ');
match u {
'Á'|'À'|'Â'|'Ã'|'Ä' => 'A', 'É'|'È'|'Ê'|'Ë' => 'E',
'Í'|'Ì'|'Î' => 'I', 'Ó'|'Ò'|'Ô'|'Õ'|'Ö' => 'O',
'Ú'|'Ù'|'Û'|'Ü' => 'U', 'Ç' => 'C', 'Ñ' => 'N',
c if c.is_ascii_alphanumeric() || " -.&+!?/()'".contains(c) => c,
_ => ' ',
}
}).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn draw_booth_sign(
text: &str,
field: [f32; 3],
accent: [f32; 3],
t: f32,
hand: music::Hand,
data: &mut Vec<u8>,
) {
let (cols, rows) = (128i32, 16i32);
let scale = 2i32; // glifo 5x7 -> 10x14 pontos
let chars: Vec<char> = text.chars().collect();
let text_w = chars.len() as i32 * 6 * scale;
let scroll = if text_w > cols - 4 {
((t * 16.0) as i32).rem_euclid(text_w + 32)
} else { 0 };
let x_start = if text_w > cols - 4 { -scroll } else { (cols - text_w) / 2 };
let on = |cx: i32, cy: i32| -> bool {
let lx = if text_w > cols - 4 {
(cx - x_start).rem_euclid(text_w + 32)
} else { cx - x_start };
if lx < 0 || cy < 1 || cy >= 1 + 7 * scale { return false; }
let (ci, gx) = (lx / (6 * scale), (lx % (6 * scale)) / scale);
let gy = (cy - 1) / scale;
if gx >= 5 { return false; }
match chars.get(ci as usize) {
Some(ch) => glyph(*ch)[gy as usize].as_bytes()[gx as usize] == b'#',
None => false,
}
};
let to_u8 = |c: [f32; 3], k: f32| [(c[0]*k*255.0) as u8, (c[1]*k*255.0) as u8, (c[2]*k*255.0) as u8, 255];
let mut col_u8 = [[0u8; 4]; 128];
let mut ghost_u8 = [[0u8; 4]; 128];
for cx in 0..128usize {
let g = hand.gradient(cx as f32 / cols as f32 * 2.0 - 1.0);
let col = [
field[0] + (accent[0] - field[0]) * g,
field[1] + (accent[1] - field[1]) * g,
field[2] + (accent[2] - field[2]) * g,
];
col_u8[cx] = to_u8(col, 1.0);
ghost_u8[cx] = to_u8(col, 0.05); // ponto apagado, fantasma da matriz
}
let accent_u8 = to_u8(accent, 1.0);
let mut on_grid = [[false; 128]; 16];
for (cy, row) in on_grid.iter_mut().enumerate() {
for (cx, cell) in row.iter_mut().enumerate() {
*cell = on(cx as i32, cy as i32);
}
}
let mut zone = [[0u8; 8]; 8];
for (dy, row) in zone.iter_mut().enumerate() {
for (dx, z) in row.iter_mut().enumerate() {
let (fx, fy) = (dx as f32 - 3.5, dy as f32 - 3.5);
let d = fx * fx + fy * fy;
*z = if d > 11.0 { 0 } else if d < 3.0 { 1 } else { 2 };
}
}
const BLACK: [u8; 4] = [0, 0, 0, 255];
data.clear();
data.reserve(1024 * 128 * 4);
for y in 0..128usize {
let cy = rows as usize - 1 - y / 8;
let zrow = &zone[y % 8];
for cx in 0..128usize {
let lit = on_grid[cy][cx];
let seg: [[u8; 4]; 8] = std::array::from_fn(|dx| match zrow[dx] {
0 => BLACK,
1 if lit => accent_u8,
_ if lit => col_u8[cx],
_ => ghost_u8[cx],
});
data.extend_from_slice(seg.as_flattened());
}
}
}
fn display_texture(seed: u32, warm: bool) -> Image {
make_image(256, 128, |x, y| {
let (u, v) = (x as f32 / 256.0, y as f32 / 128.0);
let mut c = [8, 10, 20, 255];
let col = (u * 72.0) as i32;
let amp = 0.12 + 0.34 * hash2(col, seed as i32, 131);
if (v - 0.52).abs() < amp && (u * 72.0).fract() < 0.7 {
c = if warm { [255, 150, 50, 255] } else { [60, 200, 255, 255] };
}
if (u - 0.5).abs() < 0.004 {
c = [255, 70, 80, 255]; // playhead
}
if v < 0.14 || v > 0.88 {
c = [22, 30, 52, 255];
if (u * 24.0).fract() < 0.5 && (v * 40.0).fract() < 0.5 {
c = [150, 180, 220, 255];
}
}
c
})
}
fn petal_glow_texture() -> Image {
make_image(128, 128, |x, y| {
let (u, v) = (x as f32 / 128.0 - 0.5, y as f32 / 128.0 - 0.5);
let d = ((u * 1.7).powi(2) + v.powi(2)).sqrt();
gray((1.0 - d * 1.9).clamp(0.0, 1.0).powf(1.4))
})
}
fn blob_texture() -> Image {
make_image(128, 128, |x, y| {
let (u, v) = (x as f32 / 128.0 - 0.5, y as f32 / 128.0 - 0.5);
let d = (u * u + v * v).sqrt() * 2.0;
let a = (1.0 - d).clamp(0.0, 1.0).powf(1.8) * 165.0;
[0, 0, 0, a as u8]
})
}
struct Kit {
bx: Handle<Mesh>,
cyl: Handle<Mesh>,
sph: Handle<Mesh>,
cone: Handle<Mesh>,
alu: Handle<StandardMaterial>,       // truss de aluminio
alu_dark: Handle<StandardMaterial>,  // aluminio anodizado preto
galv: Handle<StandardMaterial>,      // aco galvanizado (andaime/grade)
black_paint: Handle<StandardMaterial>, // metal pintado preto
speaker: Handle<StandardMaterial>,   // gabinete de caixa de som
grille: Handle<StandardMaterial>,    // grade perfurada
case_mat: Handle<StandardMaterial>,  // flight case com stencil
scenography: Handle<StandardMaterial>, // cenografia violeta pintada
gold: Handle<StandardMaterial>,      // dourado cenografico
brass: Handle<StandardMaterial>,     // latao envelhecido (engrenagem)
fabric: Handle<StandardMaterial>,    // drape de mascaramento
roof: Handle<StandardMaterial>,      // lona de teto
rubber: Handle<StandardMaterial>,    // cabo/borracha
white_paint: Handle<StandardMaterial>,
red_paint: Handle<StandardMaterial>,
blob: Handle<StandardMaterial>, // sombra de contato
led: Vec<(f32, Handle<StandardMaterial>)>,
petal: Vec<(f32, Handle<StandardMaterial>)>,
blinder: [Handle<StandardMaterial>; 2], // paridade do idx
beam: [Handle<StandardMaterial>; 4],    // idx % 4 (cor da paleta)
}
impl Kit {
fn led_mat(&self, order: f32) -> Handle<StandardMaterial> {
self.led
.iter()
.min_by_key(|(o, _)| ((o - order).abs() * 100.0) as i32)
.map(|(_, m)| m.clone())
.unwrap_or_else(|| self.alu.clone())
}
fn petal_mat(&self, order: f32) -> Handle<StandardMaterial> {
self.petal
.iter()
.min_by_key(|(o, _)| ((o - order).abs() * 100.0) as i32)
.map(|(_, m)| m.clone())
.unwrap_or_else(|| self.alu.clone())
}
}
fn bx(c: &mut Commands, k: &Kit, pos: Vec3, size: Vec3, mat: &Handle<StandardMaterial>) {
bxr(c, k, pos, size, mat, Quat::IDENTITY);
}
fn bxr(
c: &mut Commands,
k: &Kit,
pos: Vec3,
size: Vec3,
mat: &Handle<StandardMaterial>,
rot: Quat,
) {
c.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(mat.clone()),
Transform::from_translation(pos).with_rotation(rot).with_scale(size),
));
}
fn bar(c: &mut Commands, k: &Kit, a: Vec3, b: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
let dir = b - a;
let len = dir.length();
if len < 0.01 {
return;
}
let n = dir / len;
let rot = if n.y < -0.999 {
Quat::from_rotation_x(PI)
} else {
Quat::from_rotation_arc(Vec3::Y, n)
};
c.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(mat.clone()),
Transform::from_translation((a + b) / 2.0)
.with_rotation(rot)
.with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
));
}
fn ball(c: &mut Commands, k: &Kit, pos: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
c.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(mat.clone()),
Transform::from_translation(pos).with_scale(Vec3::splat(r * 2.0)),
));
}
fn cyl_at(
c: &mut Commands,
k: &Kit,
pos: Vec3,
r: f32,
h: f32,
mat: &Handle<StandardMaterial>,
rot: Quat,
) {
c.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(mat.clone()),
Transform::from_translation(pos)
.with_rotation(rot)
.with_scale(Vec3::new(r * 2.0, h, r * 2.0)),
));
}
fn blob(c: &mut Commands, k: &Kit, pos: Vec3, size_x: f32, size_z: f32) {
bx(c, k, pos, Vec3::new(size_x, 0.02, size_z), &k.blob);
}
fn led_bx(c: &mut Commands, k: &Kit, pos: Vec3, size: Vec3, order: f32, rot: Quat) {
let mat = k.led_mat(order);
c.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(mat.clone()),
LedPulseMat {
mat,
base: LinearRgba::WHITE,
order,
kind: 0,
},
Transform::from_translation(pos).with_rotation(rot).with_scale(size),
));
}
#[allow(clippy::too_many_arguments)]
fn truss(
c: &mut Commands,
k: &Kit,
origin: Vec3,
axis: Vec3,
len: f32,
half_w: f32,
half_h: f32,
step: f32,
mat: &Handle<StandardMaterial>,
) {
let axis = axis.normalize();
let helper = if axis.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
let u = axis.cross(helper).normalize();
let v = axis.cross(u).normalize();
let corners = [
u * half_w + v * half_h,
-u * half_w + v * half_h,
-u * half_w - v * half_h,
u * half_w - v * half_h,
];
for corner in corners {
bar(c, k, origin + corner, origin + axis * len + corner, 0.085, mat);
}
let n = ((len / step).round() as i32).max(1);
let seg = len / n as f32;
for i in 0..=n {
let p = origin + axis * (i as f32 * seg);
for j in 0..4 {
bar(c, k, p + corners[j], p + corners[(j + 1) % 4], 0.045, mat);
}
if i < n {
let q = origin + axis * ((i + 1) as f32 * seg);
for j in 0..4 {
let (a, b) = if (i + j as i32) % 2 == 0 {
(p + corners[j], q + corners[(j + 1) % 4])
} else {
(p + corners[(j + 1) % 4], q + corners[j])
};
bar(c, k, a, b, 0.038, mat);
}
}
}
for end in [origin, origin + axis * len] {
let rot = if axis.y.abs() > 0.9 {
Quat::IDENTITY
} else {
Quat::from_rotation_arc(Vec3::Y, axis)
};
bxr(
c,
k,
end,
Vec3::new(half_w * 2.0 + 0.16, 0.10, half_h * 2.0 + 0.16),
&k.alu_dark,
rot,
);
}
}
fn cable(
c: &mut Commands,
meshes: &mut Assets<Mesh>,
k: &Kit,
points: &[Vec3],
r: f32,
) {
let mesh = meshes.add(meshkit::tube_along_curve(
points,
r,
meshkit::TubeOptions {
radial_segments: 7,
samples_per_segment: 10,
..meshkit::TubeOptions::default()
},
));
c.spawn((Mesh3d(mesh), MeshMaterial3d(k.rubber.clone()), Transform::default()));
}
fn overlay_mat(
materials: &mut Assets<StandardMaterial>,
tex: &Handle<Image>,
repeat: Vec2,
) -> Handle<StandardMaterial> {
materials.add(StandardMaterial {
base_color: Color::WHITE,
base_color_texture: Some(tex.clone()),
unlit: true,
alpha_mode: AlphaMode::Blend,
depth_bias: 2.0,
uv_transform: bevy::math::Affine2::from_scale(repeat),
..default()
})
}
fn torus_mesh(
cache: &mut Vec<((u32, u32), Handle<Mesh>)>,
meshes: &mut Assets<Mesh>,
minor: f32,
major: f32,
) -> Handle<Mesh> {
let key = (minor.to_bits(), major.to_bits());
if let Some((_, h)) = cache.iter().find(|(k, _)| *k == key) {
return h.clone();
}
let h = meshes.add(Torus { minor_radius: minor, major_radius: major });
cache.push((key, h.clone()));
h
}
fn setup(
mut commands: Commands,
mut meshes: ResMut<Assets<Mesh>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
) {
let stage_z = -30.0f32;
let mut torus_cache: Vec<((u32, u32), Handle<Mesh>)> = Vec::new();
commands.spawn((
Camera3d::default(),
Projection::Perspective(PerspectiveProjection {
fov: 56.0_f32.to_radians(),
..default()
}),
post::cinematic_camera(),
Transform::from_xyz(0.0, 8.0, 47.0).looking_at(Vec3::new(0.0, 17.0, -30.0), Vec3::Y),
));
commands.spawn((
post::moonlight(),
Transform::from_xyz(-40.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
));
for (idx, (x, color)) in [
(-30.0, Color::srgb(1.0, 0.06, 0.52)),
(0.0, Color::srgb(0.40, 0.10, 1.0)),
(30.0, Color::srgb(0.0, 0.62, 1.0)),
]
.into_iter()
.enumerate()
{
commands.spawn((
PointLight {
color,
intensity: 900_000.0,
range: 105.0,
..default()
},
WashLight {
base_intensity: 900_000.0,
idx,
},
Transform::from_xyz(x, 30.0, -18.0),
));
}
for sx in [-18.0f32, 18.0] {
commands.spawn((
SpotLight {
color: Color::srgb(1.0, 0.86, 0.70),
intensity: 480_000.0,
range: 70.0,
outer_angle: 0.46,
inner_angle: 0.24,
..default()
},
Transform::from_xyz(sx, 30.6, stage_z + 2.2)
.looking_at(Vec3::new(0.0, 3.6, stage_z + 5.0), Vec3::Y),
));
}
for (x, color) in [
(-38.0, Color::srgb(1.0, 0.30, 0.72)),
(38.0, Color::srgb(0.20, 0.58, 1.0)),
] {
commands.spawn((
PointLight { color, intensity: 500_000.0, range: 95.0, ..default() },
Transform::from_xyz(x, 16.0, stage_z + 16.0),
));
}
for sx in [-28.0f32, 28.0] {
commands.spawn((
SpotLight {
color: Color::srgb(0.52, 0.46, 1.0),
intensity: 500_000.0,
range: 95.0,
outer_angle: 0.62,
inner_angle: 0.34,
..default()
},
Transform::from_xyz(sx, 33.0, stage_z + 4.0)
.looking_at(Vec3::new(sx * 0.35, 1.6, 14.0), Vec3::Y),
));
}
commands.spawn((
PointLight {
color: Color::srgb(0.55, 0.18, 1.0),
intensity: 45_000.0,
range: 42.0,
..default()
},
StageGlowLight { base_intensity: 45_000.0, kind: 0 },
Transform::from_xyz(0.0, 16.0, stage_z + 1.0),
));
commands.spawn((
PointLight {
color: Color::srgb(1.0, 0.72, 0.46),
intensity: 16_000.0,
range: 20.0,
..default()
},
StageGlowLight { base_intensity: 16_000.0, kind: 1 },
Transform::from_xyz(0.0, 7.2, stage_z + 10.5),
));
let wear = images.add(wear_texture());
let mr_metal = images.add(mr_texture(0.30, 0.62, 0.72, 1.0, 41));
let mr_galv = images.add(mr_texture(0.38, 0.70, 0.60, 0.95, 45));
let mr_paint = images.add(mr_texture(0.42, 0.80, 0.04, 0.34, 49));
let mr_gold = images.add(mr_texture(0.24, 0.46, 0.90, 1.0, 53));
let overlay_tex = images.add(led_overlay_texture());
let scenography_tex = images.add(scenography_texture());
let drape_tex = images.add(drape_texture());
let petal_tex = images.add(petal_glow_texture());
macro_rules! pbr {
($r:expr, $g:expr, $b:expr, $mr:expr) => {
materials.add(StandardMaterial {
base_color: Color::srgb($r, $g, $b),
base_color_texture: Some(wear.clone()),
metallic_roughness_texture: Some($mr.clone()),
metallic: 1.0,
perceptual_roughness: 1.0,
..default()
})
};
}
let led_orders = [0.0f32, 0.25, 0.5, 1.0, 2.0, 3.0, 3.5, 3.75, 4.0];
let led: Vec<(f32, Handle<StandardMaterial>)> = led_orders
.iter()
.map(|&order| {
(
order,
materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.4, 0.18, 1.35, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
}),
)
})
.collect();
let petal: Vec<(f32, Handle<StandardMaterial>)> = (0..5)
.map(|i| {
(
i as f32,
materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.4, 0.35, 1.7, 1.0),
base_color_texture: Some(petal_tex.clone()),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
}),
)
})
.collect();
let blinder = [0, 1].map(|_| {
materials.add(StandardMaterial {
base_color: Color::linear_rgba(4.2, 4.0, 3.7, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
})
});
let beam_colors = [
(1.0, 0.2, 0.8),
(0.2, 0.8, 1.0),
(0.6, 0.3, 1.0),
(1.0, 0.6, 0.15),
];
let beam = beam_colors.map(|(r, g, b)| {
materials.add(StandardMaterial {
base_color: Color::srgba(r, g, b, 0.10),
emissive: LinearRgba::new(r * 2.6, g * 2.6, b * 2.6, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
alpha_mode: AlphaMode::Blend,
cull_mode: None,
fog_enabled: false,
..default()
})
});
let k = Kit {
bx: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
cyl: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(12)),
sph: meshes.add(Sphere::new(0.5).mesh().uv(14, 10)),
cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(12)),
alu: pbr!(0.38, 0.40, 0.45, mr_metal),
alu_dark: pbr!(0.07, 0.07, 0.09, mr_metal),
galv: pbr!(0.30, 0.32, 0.36, mr_galv),
black_paint: pbr!(0.032, 0.032, 0.042, mr_paint),
speaker: pbr!(0.020, 0.020, 0.028, mr_paint),
grille: materials.add(StandardMaterial {
base_color_texture: Some(images.add(grille_texture())),
metallic: 0.65,
perceptual_roughness: 0.55,
reflectance: 0.35,
..default()
}),
case_mat: materials.add(StandardMaterial {
base_color_texture: Some(images.add(case_texture())),
metallic: 0.05,
perceptual_roughness: 0.72,
..default()
}),
scenography: materials.add(StandardMaterial {
base_color: Color::srgb(0.16, 0.15, 0.22),
base_color_texture: Some(scenography_tex.clone()),
metallic_roughness_texture: Some(mr_paint.clone()),
metallic: 1.0,
perceptual_roughness: 1.0,
reflectance: 0.35,
..default()
}),
gold: pbr!(0.62, 0.44, 0.16, mr_gold),
brass: pbr!(0.45, 0.32, 0.14, mr_gold),
fabric: materials.add(StandardMaterial {
base_color_texture: Some(drape_tex.clone()),
metallic: 0.0,
perceptual_roughness: 0.96,
..default()
}),
roof: materials.add(StandardMaterial {
base_color_texture: Some(images.add(roof_texture())),
metallic: 0.05,
perceptual_roughness: 0.58,
reflectance: 0.4,
..default()
}),
rubber: materials.add(StandardMaterial {
base_color: Color::srgb(0.018, 0.018, 0.022),
metallic: 0.0,
perceptual_roughness: 0.92,
..default()
}),
white_paint: pbr!(0.46, 0.47, 0.50, mr_paint),
red_paint: pbr!(0.46, 0.05, 0.04, mr_paint),
blob: materials.add(StandardMaterial {
base_color: Color::WHITE,
base_color_texture: Some(images.add(blob_texture())),
unlit: true,
alpha_mode: AlphaMode::Blend,
depth_bias: 1.0,
..default()
}),
led,
petal,
blinder,
beam,
};
let deck_mat = materials.add(StandardMaterial {
base_color_texture: Some(images.add(deck_texture())),
metallic: 0.0,
perceptual_roughness: 0.52,
reflectance: 0.55,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(15.0, 4.2)),
..default()
});
let fascia_mat = materials.add(StandardMaterial {
base_color_texture: Some(drape_tex),
metallic: 0.0,
perceptual_roughness: 0.95,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(26.0, 1.0)),
..default()
});
let barricade_mat = materials.add(StandardMaterial {
base_color_texture: Some(images.add(barricade_texture())),
metallic: 0.7,
perceptual_roughness: 0.5,
reflectance: 0.35,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(6.0, 2.6)),
..default()
});
let ramp_mat = materials.add(StandardMaterial {
base_color_texture: Some(images.add(ramp_texture())),
metallic: 0.0,
perceptual_roughness: 0.8,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(3.0, 1.0)),
..default()
});
let warm_bulb = materials.add(StandardMaterial {
base_color: Color::linear_rgba(4.4, 2.8, 1.15, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
let window_warm = materials.add(StandardMaterial {
base_color: Color::linear_rgba(3.2, 1.9, 0.7, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
let lens_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(4.5, 4.7, 5.2, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
let sky_mat = materials.add(StandardMaterial {
base_color_texture: Some(images.add(post::sky_texture())),
unlit: true,
fog_enabled: false,
..default()
});
commands.spawn((
Mesh3d(meshes.add(Cuboid::new(700.0, 260.0, 1.0))),
MeshMaterial3d(sky_mat),
Transform::from_xyz(0.0, 82.0, -205.0),
));
let grass_mat = materials.add(StandardMaterial {
base_color_texture: Some(images.add(grass_texture())),
metallic: 0.0,
perceptual_roughness: 1.0,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(90.0, 90.0)),
..default()
});
commands.spawn((
Mesh3d(meshes.add(Cuboid::new(360.0, 0.1, 360.0))),
MeshMaterial3d(grass_mat),
Transform::from_xyz(0.0, -0.05, -20.0),
));
let floor_tex = images.add(floor_texture());
let dancefloor = materials.add(StandardMaterial {
base_color_texture: Some(floor_tex),
perceptual_roughness: 0.34,
metallic: 0.0,
reflectance: 0.65,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(9.0, 7.0)),
..default()
});
commands.spawn((
Mesh3d(meshes.add(Cuboid::new(96.0, 0.06, 58.0))),
MeshMaterial3d(dancefloor),
Transform::from_xyz(0.0, 0.03, 0.0),
));
bx(&mut commands, &k, Vec3::new(0.0, 1.2, stage_z), Vec3::new(94.0, 2.4, 17.0), &k.black_paint);
bx(&mut commands, &k, Vec3::new(0.0, 2.46, stage_z), Vec3::new(94.4, 0.12, 17.4), &deck_mat);
bx(&mut commands, &k, Vec3::new(0.0, 1.22, stage_z + 8.56), Vec3::new(94.2, 2.36, 0.10), &fascia_mat);
bx(&mut commands, &k, Vec3::new(0.0, 2.50, stage_z + 8.64), Vec3::new(94.4, 0.07, 0.07), &k.alu);
let edge_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(0.0, 3.4, 4.4, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(edge_mat.clone()),
LedPulseMat {
mat: edge_mat,
base: LinearRgba::new(0.0, 3.4, 4.4, 1.0),
order: 2.0,
kind: 2,
},
Transform::from_xyz(0.0, 2.34, stage_z + 8.66).with_scale(Vec3::new(94.0, 0.13, 0.06)),
));
for side in [-1.0f32, 1.0] {
for i in 0..6 {
let z = stage_z - 7.0 + i as f32 * 2.8;
bar(&mut commands, &k, Vec3::new(side * 46.7, 0.0, z), Vec3::new(side * 46.7, 2.4, z), 0.06, &k.galv);
bx(&mut commands, &k, Vec3::new(side * 46.7, 0.05, z), Vec3::new(0.5, 0.1, 0.5), &k.galv);
if i < 5 {
bar(
&mut commands, &k,
Vec3::new(side * 46.7, 0.15, z),
Vec3::new(side * 46.7, 2.3, z + 2.8),
0.035, &k.galv,
);
}
}
blob(&mut commands, &k, Vec3::new(side * 47.6, 0.03, stage_z), 3.2, 17.0);
}
bx(&mut commands, &k, Vec3::new(0.0, 16.0, stage_z - 9.2), Vec3::new(104.0, 32.0, 0.4), &k.fabric);
bar(&mut commands, &k, Vec3::new(-52.0, 32.2, stage_z - 8.9), Vec3::new(52.0, 32.2, stage_z - 8.9), 0.07, &k.alu_dark);
let screen_image = images.add(screen_texture());
let screen_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(1.7, 1.7, 1.7, 1.0),
base_color_texture: Some(screen_image.clone()),
reflectance: 0.0,
perceptual_roughness: 1.0,
fog_enabled: false,
unlit: true,
..default()
});
for sx in [-20.0f32, -10.0, 0.0, 10.0, 20.0] {
bar(&mut commands, &k, Vec3::new(sx, 2.5, stage_z - 3.1), Vec3::new(sx, 24.6, stage_z - 3.1), 0.07, &k.galv);
}
for y in [6.0f32, 12.0, 18.0, 24.4] {
bar(&mut commands, &k, Vec3::new(-21.2, y, stage_z - 3.1), Vec3::new(21.2, y, stage_z - 3.1), 0.055, &k.galv);
}
for sx in [-20.0f32, -10.0, 0.0, 10.0] {
bar(&mut commands, &k, Vec3::new(sx, 2.6, stage_z - 3.15), Vec3::new(sx + 10.0, 12.0, stage_z - 3.15), 0.04, &k.galv);
bar(&mut commands, &k, Vec3::new(sx, 12.0, stage_z - 3.15), Vec3::new(sx + 10.0, 21.4, stage_z - 3.15), 0.04, &k.galv);
}
bx(&mut commands, &k, Vec3::new(0.0, 15.2, stage_z - 2.05), Vec3::new(41.8, 18.8, 0.55), &k.alu_dark);
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(screen_mat.clone()),
ScreenMat {
mat: screen_mat,
image: screen_image,
},
Transform::from_xyz(0.0, 15.2, stage_z - 1.72).with_scale(Vec3::new(41.2, 18.2, 0.18)),
));
let screen_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(10.3, 4.55));
bx(&mut commands, &k, Vec3::new(0.0, 15.2, stage_z - 1.60), Vec3::new(41.2, 18.2, 0.03), &screen_overlay);
led_bx(&mut commands, &k, Vec3::new(0.0, 24.38, stage_z - 1.55), Vec3::new(41.5, 0.26, 0.08), 2.0, Quat::IDENTITY);
led_bx(&mut commands, &k, Vec3::new(0.0, 6.02, stage_z - 1.55), Vec3::new(41.5, 0.26, 0.08), 2.0, Quat::IDENTITY);
led_bx(&mut commands, &k, Vec3::new(-20.68, 15.2, stage_z - 1.55), Vec3::new(0.26, 18.6, 0.08), 2.0, Quat::IDENTITY);
led_bx(&mut commands, &k, Vec3::new(20.68, 15.2, stage_z - 1.55), Vec3::new(0.26, 18.6, 0.08), 2.0, Quat::IDENTITY);
for side in [-1.0f32, 1.0] {
bx(&mut commands, &k, Vec3::new(side * 21.6, 15.0, stage_z - 1.9), Vec3::new(1.8, 20.4, 0.35), &k.fabric);
}
bx(&mut commands, &k, Vec3::new(0.0, 25.15, stage_z - 1.9), Vec3::new(45.0, 1.2, 0.35), &k.fabric);
let pillar_profile = vec![
Vec2::new(-1.45, 0.0),
Vec2::new(1.45, 0.0),
Vec2::new(1.12, 24.6),
Vec2::new(-1.12, 24.6),
];
let pillar_mesh = meshes.add(meshkit::extrude_profile(&pillar_profile, 2.7, meshkit::Normals::Flat));
for side in [-1.0f32, 1.0] {
let px = side * 22.6;
let order = if side < 0.0 { 1.0 } else { 3.0 };
commands.spawn((
Mesh3d(pillar_mesh.clone()),
MeshMaterial3d(k.scenography.clone()),
Transform::from_xyz(px, 2.5, stage_z - 0.6).with_scale(Vec3::new(1.18, 1.20, 1.12)),
));
bx(&mut commands, &k, Vec3::new(px, 2.85, stage_z - 0.6), Vec3::new(3.5, 0.75, 3.4), &k.alu_dark);
bx(&mut commands, &k, Vec3::new(px, 32.35, stage_z - 0.6), Vec3::new(3.5, 0.7, 3.5), &k.alu_dark);
bx(&mut commands, &k, Vec3::new(px, 31.85, stage_z - 0.6), Vec3::new(3.1, 0.32, 3.2), &k.gold);
bx(&mut commands, &k, Vec3::new(px - side * 1.52, 17.2, stage_z + 0.95), Vec3::new(0.32, 28.6, 0.16), &k.alu_dark);
led_bx(&mut commands, &k, Vec3::new(px - side * 1.52, 17.2, stage_z + 1.06), Vec3::new(0.19, 28.2, 0.06), order, Quat::IDENTITY);
for y in [9.0f32, 17.0, 25.0] {
bx(&mut commands, &k, Vec3::new(px, y, stage_z + 0.85), Vec3::new(0.34, 0.5, 0.22), &k.alu_dark);
ball(&mut commands, &k, Vec3::new(px, y, stage_z + 1.02), 0.13, &warm_bulb);
}
blob(&mut commands, &k, Vec3::new(px, 2.56, stage_z - 0.4), 4.6, 4.6);
}
let spire_profile: [(f32, f32); 11] = [
(0.0, 0.0),
(2.6, 0.0),
(2.2, 2.5),
(1.5, 7.0),
(1.9, 11.0),
(1.2, 16.0),
(1.6, 20.5),
(0.9, 25.0),
(1.15, 28.5),
(0.45, 32.0),
(0.0, 35.0),
];
let spire_mesh = meshes.add(meshkit::lathe(&spire_profile, 28, meshkit::Normals::Smooth));
let spire_mat = materials.add(StandardMaterial {
base_color_texture: Some(scenography_tex),
metallic_roughness_texture: Some(mr_paint.clone()),
metallic: 1.0,
perceptual_roughness: 1.0,
reflectance: 0.3,
uv_transform: bevy::math::Affine2::from_scale(Vec2::new(4.0, 7.0)),
..default()
});
for side in [-1.0f32, 1.0] {
let (sx, sz) = (side * 27.5, stage_z - 4.8);
let order = if side < 0.0 { 1.0 } else { 3.0 };
commands.spawn((
Mesh3d(spire_mesh.clone()),
MeshMaterial3d(spire_mat.clone()),
Transform::from_xyz(sx, 0.0, sz).with_scale(Vec3::new(1.12, 1.10, 1.12)),
));
for (ry, rr) in [(11.0f32, 1.95f32), (20.5, 1.65), (28.5, 1.2)] {
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.09, rr)),
MeshMaterial3d(k.gold.clone()),
Transform::from_xyz(sx, ry, sz).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
}
cyl_at(&mut commands, &k, Vec3::new(sx, 16.1, sz), 2.05, 0.16, &k.alu_dark, Quat::IDENTITY);
for i in 0..12 {
let a = i as f32 / 12.0 * PI * 2.0;
let (gx, gz) = (sx + a.cos() * 1.95, sz + a.sin() * 1.95);
bar(&mut commands, &k, Vec3::new(gx, 16.18, gz), Vec3::new(gx, 17.15, gz), 0.03, &k.alu);
}
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.035, 1.95)),
MeshMaterial3d(k.alu.clone()),
Transform::from_xyz(sx, 17.15, sz).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for i in 0..7 {
let a = side * (0.7 + i as f32 * 0.85);
let wy = 5.5 + i as f32 * 3.1;
let wr = 1.55 - i as f32 * 0.09;
bxr(
&mut commands, &k,
Vec3::new(sx + a.sin() * wr, wy, sz + a.cos() * wr),
Vec3::new(0.42, 0.62, 0.08),
&window_warm,
Quat::from_rotation_y(a),
);
}
let orb_mat = k.led_mat(order);
commands.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(orb_mat.clone()),
LedPulseMat { mat: orb_mat, base: LinearRgba::WHITE, order, kind: 0 },
Transform::from_xyz(sx, 28.5, sz).with_scale(Vec3::splat(1.7)),
));
blob(&mut commands, &k, Vec3::new(sx, 0.04, sz), 7.5, 7.5);
}
let panel_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(0.55, 5.5));
let cab_profile = vec![
Vec2::new(0.42, -0.24),
Vec2::new(0.42, 0.24),
Vec2::new(-0.40, 0.15),
Vec2::new(-0.40, -0.15),
];
let cab_mesh = meshes.add(meshkit::extrude_profile(&cab_profile, 1.55, meshkit::Normals::Flat));
for side in [-1.0f32, 1.0] {
let tx = side * 34.0;
let order = if side < 0.0 { 1.0 } else { 3.0 };
truss(&mut commands, &k, Vec3::new(tx, 0.4, stage_z), Vec3::Y, 31.6, 1.25, 1.25, 2.5, &k.alu);
bx(&mut commands, &k, Vec3::new(tx, 0.2, stage_z), Vec3::new(3.4, 0.4, 3.4), &k.alu_dark);
for (ox, oz) in [(-1.9f32, -1.9f32), (1.9, -1.9), (-1.9, 1.9), (1.9, 1.9)] {
bx(&mut commands, &k, Vec3::new(tx + ox, 0.45, stage_z + oz), Vec3::new(1.15, 0.9, 1.15), &k.black_paint);
bar(
&mut commands, &k,
Vec3::new(tx + ox * 0.55, 5.2, stage_z + oz * 0.55),
Vec3::new(tx + ox, 0.9, stage_z + oz),
0.045, &k.galv,
);
}
for (ax, az) in [(side * 38.0, stage_z - 16.0), (side * 14.0, stage_z - 17.0)] {
bar(&mut commands, &k, Vec3::new(tx, 27.4, stage_z), Vec3::new(ax, 0.3, az), 0.028, &k.alu_dark);
bx(&mut commands, &k, Vec3::new(ax, 0.35, az), Vec3::new(1.3, 0.7, 1.3), &k.black_paint);
}
bx(&mut commands, &k, Vec3::new(tx, 15.5, stage_z + 1.72), Vec3::new(2.9, 27.0, 0.34), &k.alu_dark);
led_bx(&mut commands, &k, Vec3::new(tx, 15.5, stage_z + 1.94), Vec3::new(2.6, 26.6, 0.10), order, Quat::IDENTITY);
bx(&mut commands, &k, Vec3::new(tx, 15.5, stage_z + 2.03), Vec3::new(2.6, 26.6, 0.03), &panel_overlay);
for a in [0.6f32, 2.5, 4.4] {
bar(
&mut commands, &k,
Vec3::new(tx + a.cos() * 1.1, 32.0, stage_z + a.sin() * 1.1),
Vec3::new(tx + a.cos() * 2.55, 33.15, stage_z + a.sin() * 2.55),
0.05, &k.gold,
);
}
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.24, 2.6)),
MeshMaterial3d(k.gold.clone()),
Transform::from_xyz(tx, 33.2, stage_z).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
let crown_trim = k.led_mat(order);
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.09, 2.6)),
MeshMaterial3d(crown_trim.clone()),
LedPulseMat { mat: crown_trim, base: LinearRgba::WHITE, order, kind: 0 },
Transform::from_xyz(tx, 32.88, stage_z).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for i in 0..9 {
let a = i as f32 / 9.0 * PI * 2.0;
commands.spawn((
Mesh3d(k.cone.clone()),
MeshMaterial3d(k.gold.clone()),
Transform::from_xyz(tx + a.cos() * 2.6, 34.35, stage_z + a.sin() * 2.6)
.with_scale(Vec3::new(0.8, 2.5, 0.8)),
));
ball(&mut commands, &k, Vec3::new(tx + a.cos() * 2.6, 35.65, stage_z + a.sin() * 2.6), 0.17, &warm_bulb);
}
let orb_mat = k.led_mat(order);
commands.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(orb_mat.clone()),
LedPulseMat { mat: orb_mat, base: LinearRgba::WHITE, order, kind: 0 },
Transform::from_xyz(tx, 34.4, stage_z).with_scale(Vec3::splat(1.65)),
));
bar(&mut commands, &k, Vec3::new(tx, 27.5, stage_z + 1.2), Vec3::new(tx, 27.5, stage_z + 2.3), 0.16, &k.alu_dark);
commands
.spawn((
GearDecor { dir: side },
Transform::from_xyz(tx, 27.5, stage_z + 2.35),
Visibility::default(),
))
.with_children(|p| {
p.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.5, 2.25)),
MeshMaterial3d(k.brass.clone()),
Transform::default(),
));
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.brass.clone()),
Transform::from_rotation(Quat::from_rotation_x(PI / 2.0))
.with_scale(Vec3::new(1.15, 0.65, 1.15)),
));
for i in 0..6 {
let a = i as f32 / 6.0 * PI * 2.0;
p.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.brass.clone()),
Transform::from_xyz(a.cos() * 1.25, a.sin() * 1.25, 0.0)
.with_rotation(Quat::from_rotation_z(a))
.with_scale(Vec3::new(2.1, 0.34, 0.42)),
));
}
for i in 0..12 {
let a = i as f32 / 12.0 * PI * 2.0;
p.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.brass.clone()),
Transform::from_xyz(a.cos() * 2.82, a.sin() * 2.82, 0.0)
.with_rotation(Quat::from_rotation_z(a))
.with_scale(Vec3::new(0.95, 0.62, 0.66)),
));
}
});
let ax = side * 30.6;
truss(
&mut commands, &k,
Vec3::new(tx, 24.6, stage_z + 2.2),
Vec3::new(side, 0.0, 0.0),
5.6, 0.55, 0.55, 1.4, &k.alu,
);
bar(&mut commands, &k, Vec3::new(tx, 27.6, stage_z + 1.2), Vec3::new(ax, 25.3, stage_z + 2.2), 0.035, &k.alu_dark);
for dz in [-0.55f32, 0.55] {
bx(&mut commands, &k, Vec3::new(ax, 24.15, stage_z + 2.2 + dz), Vec3::new(0.55, 0.85, 0.5), &k.black_paint);
bar(&mut commands, &k, Vec3::new(ax, 23.75, stage_z + 2.2 + dz), Vec3::new(ax, 22.55, stage_z + 2.2 + dz), 0.03, &k.galv);
}
bx(&mut commands, &k, Vec3::new(ax, 22.45, stage_z + 2.2), Vec3::new(1.7, 0.22, 1.5), &k.alu_dark);
let (mut cy, mut cz) = (22.05f32, stage_z + 2.2);
for i in 0..10 {
let t = i as f32 / 9.0;
let tilt = 0.03 + t * t * 0.62; // banana do array
let rot = Quat::from_rotation_x(tilt) * Quat::from_rotation_y(-PI / 2.0);
commands.spawn((
Mesh3d(cab_mesh.clone()),
MeshMaterial3d(k.speaker.clone()),
Transform::from_xyz(ax, cy, cz).with_rotation(rot),
));
let front = Vec3::new(ax, cy, cz) + Quat::from_rotation_x(tilt) * Vec3::new(0.0, 0.0, 0.44);
bxr(&mut commands, &k, front, Vec3::new(1.42, 0.40, 0.05), &k.grille, Quat::from_rotation_x(tilt));
for dx in [-0.80f32, 0.80] {
bxr(
&mut commands, &k,
Vec3::new(ax + dx, cy, cz),
Vec3::new(0.06, 0.44, 0.78),
&k.alu_dark,
Quat::from_rotation_x(tilt),
);
}
cy -= 0.50 * tilt.cos();
cz += 0.50 * tilt.sin() + 0.015;
}
cable(
&mut commands, &mut meshes, &k,
&[
Vec3::new(ax - side * 0.7, 21.6, stage_z + 1.7),
Vec3::new(ax - side * 1.1, 16.0, stage_z + 1.2),
Vec3::new(ax - side * 1.3, 9.0, stage_z + 1.5),
Vec3::new(side * 28.6, 3.2, stage_z + 3.4),
],
0.045,
);
for row in 0..3 {
for col in 0..2 {
let (sx2, sy2) = (side * (30.4 + col as f32 * 1.75), 0.62 + row as f32 * 1.24);
bx(&mut commands, &k, Vec3::new(sx2, sy2, stage_z + 6.4), Vec3::new(1.65, 1.16, 1.5), &k.speaker);
bx(&mut commands, &k, Vec3::new(sx2, sy2 + 0.08, stage_z + 7.18), Vec3::new(1.5, 0.82, 0.06), &k.grille);
bx(&mut commands, &k, Vec3::new(sx2, sy2 - 0.44, stage_z + 7.18), Vec3::new(1.3, 0.16, 0.06), &k.rubber);
}
}
blob(&mut commands, &k, Vec3::new(side * 31.2, 0.09, stage_z + 6.6), 5.6, 3.4);
for fx in [17.5f32, 23.0] {
let rot = Quat::from_rotation_y(side * -0.18) * Quat::from_rotation_x(0.10);
bxr(&mut commands, &k, Vec3::new(side * fx, 2.95, stage_z + 7.3), Vec3::new(1.15, 0.72, 0.8), &k.speaker, rot);
let front = Vec3::new(side * fx, 2.95, stage_z + 7.3) + rot * Vec3::new(0.0, 0.0, 0.42);
bxr(&mut commands, &k, front, Vec3::new(1.02, 0.6, 0.05), &k.grille, rot);
}
}
truss(&mut commands, &k, Vec3::new(-39.0, 30.4, stage_z + 1.6), Vec3::X, 78.0, 0.85, 0.85, 2.6, &k.alu);
truss(&mut commands, &k, Vec3::new(-39.0, 31.2, stage_z - 5.6), Vec3::X, 78.0, 0.7, 0.7, 2.6, &k.alu);
for side in [-1.0f32, 1.0] {
truss(
&mut commands, &k,
Vec3::new(side * 25.0, 27.25, stage_z + 1.6),
Vec3::new(0.0, 0.1, -1.0),
7.3, 0.6, 0.6, 1.8, &k.alu,
);
}
bxr(
&mut commands, &k,
Vec3::new(0.0, 28.15, stage_z - 2.0),
Vec3::new(56.0, 0.14, 10.6),
&k.roof,
Quat::from_rotation_x(0.085),
);
for i in 0..13 {
let x = -36.0 + i as f32 * 6.0;
bar(&mut commands, &k, Vec3::new(x, 31.05, stage_z + 2.6), Vec3::new(x, 31.85, stage_z - 6.6), 0.06, &k.alu_dark);
}
bx(&mut commands, &k, Vec3::new(0.0, 30.85, stage_z + 3.05), Vec3::new(80.0, 1.25, 0.12), &k.fabric);
led_bx(&mut commands, &k, Vec3::new(0.0, 31.52, stage_z + 3.10), Vec3::new(80.0, 0.16, 0.08), 2.0, Quat::IDENTITY);
for sx in [-13.0f32, 13.0] {
bar(&mut commands, &k, Vec3::new(sx, 31.2, stage_z + 1.2), Vec3::new(sx, 34.4, stage_z + 1.7), 0.07, &k.alu);
bar(&mut commands, &k, Vec3::new(sx, 31.2, stage_z - 1.6), Vec3::new(sx, 34.9, stage_z + 1.55), 0.05, &k.alu);
}
let sign_tex = images.add(sign_texture());
let sign_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.1, 1.9, 1.5, 1.0),
base_color_texture: Some(sign_tex),
reflectance: 0.0,
perceptual_roughness: 1.0,
fog_enabled: false,
unlit: true,
..default()
});
bx(&mut commands, &k, Vec3::new(0.0, 35.9, stage_z + 1.62), Vec3::new(33.0, 4.0, 0.35), &k.alu_dark);
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(sign_mat),
Transform::from_xyz(0.0, 35.9, stage_z + 1.86).with_scale(Vec3::new(32.8, 3.86, 0.12)),
));
led_bx(&mut commands, &k, Vec3::new(0.0, 37.98, stage_z + 1.92), Vec3::new(33.0, 0.18, 0.08), 2.0, Quat::IDENTITY);
led_bx(&mut commands, &k, Vec3::new(0.0, 33.82, stage_z + 1.92), Vec3::new(33.0, 0.18, 0.08), 2.0, Quat::IDENTITY);
truss(&mut commands, &k, Vec3::new(-34.0, 25.65, stage_z + 1.2), Vec3::X, 68.0, 0.55, 0.55, 2.4, &k.alu);
for side in [-1.0f32, 1.0] {
bar(&mut commands, &k, Vec3::new(side * 33.6, 25.65, stage_z + 1.2), Vec3::new(side * 34.6, 30.2, stage_z + 1.4), 0.045, &k.galv);
bar(&mut commands, &k, Vec3::new(side * 22.6, 25.65, stage_z + 1.2), Vec3::new(side * 22.6, 30.4, stage_z + 1.6), 0.045, &k.galv);
}
for i in 0..11 {
let x = -30.0 + i as f32 * 6.0;
bx(&mut commands, &k, Vec3::new(x, 24.92, stage_z + 1.55), Vec3::new(1.5, 0.24, 0.3), &k.black_paint);
bx(&mut commands, &k, Vec3::new(x, 24.92, stage_z + 1.72), Vec3::new(1.34, 0.13, 0.05), &lens_mat);
}
for i in 0..11 {
let x = -30.0 + i as f32 * 6.0;
bar(&mut commands, &k, Vec3::new(x, 31.4, stage_z - 4.6), Vec3::new(x, 30.65, stage_z - 4.6), 0.025, &k.rubber);
ball(&mut commands, &k, Vec3::new(x, 30.5, stage_z - 4.6), 0.16, &warm_bulb);
}
let wing_tex = images.add(wing_texture());
let wing_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(2.4, 6.2));
for side in [-1.0f32, 1.0] {
let layers = [
(41.0f32, 9.5f32, 25.0f32, if side < 0.0 { 0.5 } else { 3.5 }),
(50.0, 8.5, 19.0, if side < 0.0 { 0.25 } else { 3.75 }),
];
for (dist, w, h, order) in layers {
let rot = Quat::from_rotation_y(side * -0.38);
let center = Vec3::new(side * dist, h / 2.0 + 1.2, stage_z + 1.0);
let wing_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.6, 0.22, 1.45, 1.0),
base_color_texture: Some(wing_tex.clone()),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
bxr(&mut commands, &k, center - rot * Vec3::new(0.0, 0.0, 0.16), Vec3::new(w + 0.35, h + 0.35, 0.4), &k.alu_dark, rot);
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(wing_mat.clone()),
LedPulseMat {
mat: wing_mat,
base: LinearRgba::new(2.6, 0.22, 1.45, 1.0),
order,
kind: 1,
},
Transform::from_translation(center).with_rotation(rot).with_scale(Vec3::new(w, h, 0.22)),
));
bxr(&mut commands, &k, center + rot * Vec3::new(0.0, 0.0, 0.15), Vec3::new(w, h, 0.03), &wing_overlay, rot);
led_bx(
&mut commands, &k,
center + rot * Vec3::new(0.0, h / 2.0 + 0.32, 0.05),
Vec3::new(w + 0.4, 0.24, 0.4),
order, rot,
);
let back = |lx: f32, ly: f32, lz: f32| center + rot * Vec3::new(lx, ly, lz);
for lx in [-w / 2.0 + 0.4, 0.0, w / 2.0 - 0.4] {
bar(&mut commands, &k, back(lx, -h / 2.0 - 1.1, -0.75), back(lx, h / 2.0, -0.75), 0.06, &k.galv);
}
for i in 0..4 {
let ly = -h / 2.0 + (i as f32 + 0.5) * h / 4.0;
bar(&mut commands, &k, back(-w / 2.0 + 0.4, ly, -0.75), back(w / 2.0 - 0.4, ly, -0.75), 0.045, &k.galv);
}
bar(&mut commands, &k, back(-w / 2.0 + 0.4, -h / 2.0, -0.8), back(w / 2.0 - 0.4, h / 2.0, -0.8), 0.04, &k.galv);
bar(&mut commands, &k, back(-w / 2.0 + 0.4, h / 2.0, -0.8), back(w / 2.0 - 0.4, -h / 2.0, -0.8), 0.04, &k.galv);
for lx in [-w / 2.0 + 0.6, w / 2.0 - 0.6] {
let foot = back(lx, -h / 2.0 - 1.15, -4.6);
bar(&mut commands, &k, back(lx, h * 0.18, -0.75), foot, 0.055, &k.galv);
bx(&mut commands, &k, foot + Vec3::new(0.0, 0.35, 0.0), Vec3::new(1.2, 0.7, 1.2), &k.black_paint);
}
blob(&mut commands, &k, Vec3::new(center.x, 0.04, center.z - 1.5), w + 2.0, 5.0);
}
}
for (radius, tube_r, order) in [(23.5f32, 0.72f32, 2.0f32), (21.2, 0.42, 2.0)] {
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube_r, radius)),
MeshMaterial3d(k.scenography.clone()),
Transform::from_xyz(0.0, 16.5, stage_z - 3.4),
));
let trim_mat = k.led_mat(order);
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube_r * 0.34, radius)),
MeshMaterial3d(trim_mat.clone()),
LedPulseMat { mat: trim_mat, base: LinearRgba::WHITE, order, kind: 0 },
Transform::from_xyz(0.0, 16.5, stage_z - 3.4 + tube_r * 0.95),
));
for i in 0..12 {
let a = i as f32 / 12.0 * PI * 2.0;
bxr(
&mut commands, &k,
Vec3::new(a.cos() * radius, 16.5 + a.sin() * radius, stage_z - 3.4),
Vec3::new(tube_r * 2.3, 0.34, tube_r * 2.3),
&k.alu_dark,
Quat::from_rotation_z(a + PI / 2.0),
);
}
}
for side in [-1.0f32, 1.0] {
bar(&mut commands, &k, Vec3::new(side * 16.6, 30.9, stage_z - 3.4), Vec3::new(side * 22.6, 31.2, stage_z - 1.2), 0.06, &k.galv);
bar(&mut commands, &k, Vec3::new(side * 23.3, 18.5, stage_z - 3.4), Vec3::new(side * 22.6, 17.0, stage_z - 1.4), 0.06, &k.galv);
}
let petal_profile: Vec<Vec2> = (0..=10)
.map(|i| {
let t = i as f32 / 10.0;
Vec2::new((t * PI).sin() * 1.05, t * 5.4)
})
.chain((0..=10).rev().map(|i| {
let t = i as f32 / 10.0;
Vec2::new(-(t * PI).sin() * 1.05, t * 5.4)
}))
.collect();
let petal_mesh = meshes.add(meshkit::extrude_profile(&petal_profile, 0.34, meshkit::Normals::Flat));
let petal_glow_mesh = meshes.add(meshkit::extrude_profile(&petal_profile, 0.10, meshkit::Normals::Flat));
for i in 0..12 {
let a = PI * (0.06 + 0.88 * i as f32 / 11.0);
let order = (i % 5) as f32;
let base = Vec3::new(a.cos() * 24.8, 16.5 + a.sin() * 24.8, stage_z - 2.9);
let rot = Quat::from_rotation_z(a - PI / 2.0);
bar(
&mut commands, &k,
Vec3::new(a.cos() * 23.5, 16.5 + a.sin() * 23.5, stage_z - 3.2),
base + rot * Vec3::new(0.0, 0.8, -0.2),
0.07, &k.alu_dark,
);
commands.spawn((
Mesh3d(petal_mesh.clone()),
MeshMaterial3d(k.scenography.clone()),
Transform::from_translation(base).with_rotation(rot),
));
let glow_mat = k.petal_mat(order);
commands.spawn((
Mesh3d(petal_glow_mesh.clone()),
MeshMaterial3d(glow_mat.clone()),
LedPulseMat { mat: glow_mat, base: LinearRgba::WHITE, order, kind: 0 },
Transform::from_translation(base + rot * Vec3::new(0.0, 0.55, 0.24))
.with_rotation(rot)
.with_scale(Vec3::new(0.72, 0.82, 1.0)),
));
bxr(
&mut commands, &k,
base + rot * Vec3::new(0.0, 2.7, 0.22),
Vec3::new(0.14, 4.9, 0.10),
&k.gold,
rot,
);
}
let crystal_profile: [(f32, f32); 6] = [
(0.0, 0.0),
(1.55, 0.0),
(1.30, 0.55),
(0.95, 0.72),
(0.62, 0.90),
(0.0, 1.0),
];
let crystal_mesh = meshes.add(meshkit::lathe(&crystal_profile, 6, meshkit::Normals::Flat));
let crystal_glows = [(0.06, 0.55, 0.85), (0.85, 0.14, 0.65), (0.14, 0.75, 0.42)];
let crystal_mats: Vec<Handle<StandardMaterial>> = crystal_glows
.iter()
.map(|&(gx, gy, gz)| {
materials.add(StandardMaterial {
base_color: Color::srgba(0.02, 0.04, 0.08, 0.62),
emissive: LinearRgba::new(gx, gy, gz, 1.0),
emissive_texture: Some(petal_tex.clone()),
alpha_mode: AlphaMode::Blend,
metallic: 0.1,
perceptual_roughness: 0.12,
reflectance: 0.9,
..default()
})
})
.collect();
for side in [-1.0f32, 1.0] {
for (j, (dx, h, tilt)) in [(44.0f32, 17.0f32, 0.16f32), (52.0, 12.0, -0.22), (60.0, 8.5, 0.30)]
.into_iter()
.enumerate()
{
let cry_mat = crystal_mats[j].clone();
let pos = Vec3::new(side * dx, -0.4, stage_z + 4.0);
commands.spawn((
Mesh3d(crystal_mesh.clone()),
MeshMaterial3d(cry_mat),
Transform::from_translation(pos)
.with_rotation(Quat::from_rotation_z(side * tilt))
.with_scale(Vec3::new(1.15, h, 1.15)),
));
cyl_at(&mut commands, &k, Vec3::new(side * dx, 0.35, stage_z + 4.0), 1.95, 0.7, &k.alu_dark, Quat::IDENTITY);
bx(&mut commands, &k, Vec3::new(side * dx - side * 2.4, 0.32, stage_z + 6.2), Vec3::new(0.7, 0.64, 0.7), &k.black_paint);
cyl_at(
&mut commands, &k,
Vec3::new(side * dx - side * 2.4, 0.72, stage_z + 6.2),
0.24, 0.14, &lens_mat,
Quat::from_rotation_x(0.5),
);
blob(&mut commands, &k, Vec3::new(side * dx, 0.09, stage_z + 4.2), 5.2, 5.2);
}
}
let roof_cone = meshes.add(Cone::new(9.5, 6.0).mesh().resolution(4));
for side in [-1.0f32, 1.0] {
let (px, pz) = (side * 68.0, stage_z - 16.0);
let order = if side < 0.0 { 0.0 } else { 4.0 };
bx(&mut commands, &k, Vec3::new(px, 3.5, pz), Vec3::new(13.0, 7.0, 10.0), &k.scenography);
commands.spawn((
Mesh3d(roof_cone.clone()),
MeshMaterial3d(k.roof.clone()),
Transform::from_xyz(px, 10.0, pz).with_rotation(Quat::from_rotation_y(PI / 4.0)),
));
led_bx(&mut commands, &k, Vec3::new(px, 7.15, pz), Vec3::new(13.4, 0.28, 10.4), order, Quat::IDENTITY);
bx(&mut commands, &k, Vec3::new(px, 5.6, pz + 5.06), Vec3::new(7.5, 1.7, 0.1), &k.fabric);
for wx in [-4.2f32, -1.4, 1.4, 4.2] {
bx(&mut commands, &k, Vec3::new(px + wx, 3.4, pz + 5.06), Vec3::new(1.15, 1.7, 0.08), &window_warm);
bx(&mut commands, &k, Vec3::new(px + wx, 3.4, pz + 5.12), Vec3::new(0.08, 1.7, 0.04), &k.alu_dark);
}
bx(&mut commands, &k, Vec3::new(px, 1.25, pz + 5.06), Vec3::new(1.7, 2.5, 0.1), &k.alu_dark);
ball(&mut commands, &k, Vec3::new(px, 13.4, pz), 0.42, &warm_bulb);
blob(&mut commands, &k, Vec3::new(px, 0.04, pz), 16.0, 13.0);
}
bx(&mut commands, &k, Vec3::new(0.0, 2.63, stage_z + 4.6), Vec3::new(9.8, 0.24, 4.1), &k.black_paint);
bx(&mut commands, &k, Vec3::new(0.0, 2.77, stage_z + 4.6), Vec3::new(9.8, 0.05, 4.1), &deck_mat);
blob(&mut commands, &k, Vec3::new(0.0, 2.56, stage_z + 4.6), 11.5, 5.6);
bx(&mut commands, &k, Vec3::new(0.0, 3.31, stage_z + 5.1), Vec3::new(7.6, 1.12, 1.6), &k.scenography);
bx(&mut commands, &k, Vec3::new(0.0, 3.90, stage_z + 5.1), Vec3::new(7.9, 0.09, 1.85), &k.alu_dark);
bx(&mut commands, &k, Vec3::new(0.0, 2.82, stage_z + 5.1), Vec3::new(7.8, 0.14, 1.75), &k.alu_dark);
bx(&mut commands, &k, Vec3::new(0.0, 3.31, stage_z + 5.94), Vec3::new(7.3, 1.02, 0.10), &k.alu_dark);
let booth_sign_image = images.add(make_image(1024, 128, |_, _| [0, 0, 0, 255]));
let booth_front_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(1.6, 1.6, 1.6, 1.0),
base_color_texture: Some(booth_sign_image.clone()),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(booth_front_mat.clone()),
BoothSign { mat: booth_front_mat, image: booth_sign_image },
Transform::from_xyz(0.0, 3.31, stage_z + 6.02).with_scale(Vec3::new(7.24, 0.96, 0.06)),
));
let pad_mats: Vec<Handle<StandardMaterial>> = [(0.15, 3.2, 4.0), (4.2, 0.7, 2.6), (4.2, 2.4, 0.4), (0.6, 3.8, 1.4)]
.iter()
.map(|&(r, g, b)| {
materials.add(StandardMaterial {
base_color: Color::linear_rgba(r, g, b, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
})
})
.collect();
let display_a = materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.6, 2.6, 2.6, 1.0),
base_color_texture: Some(images.add(display_texture(1, false))),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
let display_b = materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.6, 2.6, 2.6, 1.0),
base_color_texture: Some(images.add(display_texture(7, true))),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
let jog_profile: [(f32, f32); 7] = [
(0.0, 0.0),
(0.40, 0.0),
(0.44, 0.05),
(0.44, 0.11),
(0.36, 0.14),
(0.12, 0.15),
(0.0, 0.16),
];
let jog_mesh = meshes.add(meshkit::lathe(&jog_profile, 36, meshkit::Normals::Smooth));
for side in [-1.0f32, 1.0] {
let dx = side * 1.92;
bx(&mut commands, &k, Vec3::new(dx, 4.02, stage_z + 5.1), Vec3::new(2.05, 0.17, 1.35), &k.black_paint);
bx(&mut commands, &k, Vec3::new(dx, 4.12, stage_z + 5.1), Vec3::new(1.95, 0.03, 1.25), &k.alu_dark);
commands.spawn((
Mesh3d(jog_mesh.clone()),
MeshMaterial3d(k.alu_dark.clone()),
Transform::from_xyz(dx - side * 0.38, 4.13, stage_z + 5.28),
));
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.022, 0.45)),
MeshMaterial3d(pad_mats[if side < 0.0 { 0 } else { 1 }].clone()),
Transform::from_xyz(dx - side * 0.38, 4.16, stage_z + 5.28)
.with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for row in 0..2 {
for col in 0..4 {
bx(
&mut commands, &k,
Vec3::new(dx - side * 0.38 + (col as f32 - 1.5) * 0.24, 4.145, stage_z + 4.62 + row as f32 * 0.24),
Vec3::new(0.19, 0.035, 0.19),
&pad_mats[(col + row * 2) % 4],
);
}
}
for i in 0..4 {
cyl_at(
&mut commands, &k,
Vec3::new(dx + side * 0.72, 4.17, stage_z + 4.68 + i as f32 * 0.27),
0.055, 0.09, &k.alu, Quat::IDENTITY,
);
}
bxr(
&mut commands, &k,
Vec3::new(dx, 4.30, stage_z + 4.52),
Vec3::new(1.15, 0.62, 0.06),
if side < 0.0 { &display_a } else { &display_b },
Quat::from_rotation_x(-0.42),
);
bxr(
&mut commands, &k,
Vec3::new(dx, 4.28, stage_z + 4.49),
Vec3::new(1.25, 0.72, 0.05),
&k.black_paint,
Quat::from_rotation_x(-0.42),
);
}
bx(&mut commands, &k, Vec3::new(0.0, 4.02, stage_z + 5.1), Vec3::new(1.55, 0.17, 1.35), &k.black_paint);
for col in 0..4 {
let fx = -0.54 + col as f32 * 0.36;
bx(&mut commands, &k, Vec3::new(fx, 4.12, stage_z + 5.42), Vec3::new(0.045, 0.02, 0.55), &k.rubber);
bx(&mut commands, &k, Vec3::new(fx, 4.15, stage_z + 5.30 + (col as f32) * 0.07), Vec3::new(0.16, 0.05, 0.09), &k.white_paint);
for row in 0..3 {
cyl_at(
&mut commands, &k,
Vec3::new(fx, 4.16, stage_z + 4.78 + row as f32 * 0.22),
0.06, 0.09, &k.alu, Quat::IDENTITY,
);
}
}
for i in 0..7 {
let vu = if i < 5 { &pad_mats[3] } else { &pad_mats[2] };
bx(&mut commands, &k, Vec3::new(-0.18 + (i % 2) as f32 * 0.36, 4.13, stage_z + 4.66 + (i / 2) as f32 * 0.11), Vec3::new(0.26, 0.025, 0.07), vu);
}
bx(&mut commands, &k, Vec3::new(0.0, 4.12, stage_z + 5.72), Vec3::new(0.85, 0.02, 0.045), &k.rubber);
bx(&mut commands, &k, Vec3::new(0.12, 4.15, stage_z + 5.72), Vec3::new(0.09, 0.05, 0.16), &k.white_paint);
bar(&mut commands, &k, Vec3::new(-3.35, 3.95, stage_z + 4.75), Vec3::new(-3.35, 4.42, stage_z + 4.62), 0.035, &k.alu_dark);
bxr(&mut commands, &k, Vec3::new(-3.35, 4.52, stage_z + 4.78), Vec3::new(0.95, 0.62, 0.05), &display_a, Quat::from_rotation_x(-0.30) * Quat::from_rotation_y(0.35));
bxr(&mut commands, &k, Vec3::new(-3.35, 4.34, stage_z + 4.98), Vec3::new(0.95, 0.04, 0.62), &k.alu_dark, Quat::from_rotation_y(0.35));
bar(&mut commands, &k, Vec3::new(3.35, 3.95, stage_z + 4.9), Vec3::new(3.35, 4.48, stage_z + 4.9), 0.03, &k.alu_dark);
commands.spawn((
Mesh3d(meshes.add(meshkit::arc_tube(0.30, 0.035, PI, 20, 8))),
MeshMaterial3d(k.black_paint.clone()),
Transform::from_xyz(3.35, 4.48, stage_z + 4.9).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for dx in [-0.30f32, 0.30] {
cyl_at(&mut commands, &k, Vec3::new(3.35 + dx, 4.42, stage_z + 4.9), 0.13, 0.10, &k.black_paint, Quat::from_rotation_z(PI / 2.0));
}
bar(&mut commands, &k, Vec3::new(3.7, 3.95, stage_z + 4.6), Vec3::new(3.15, 4.85, stage_z + 4.75), 0.028, &k.alu_dark);
bar(&mut commands, &k, Vec3::new(3.15, 4.85, stage_z + 4.75), Vec3::new(2.55, 4.72, stage_z + 4.95), 0.028, &k.alu_dark);
cyl_at(&mut commands, &k, Vec3::new(2.48, 4.70, stage_z + 4.98), 0.07, 0.30, &k.black_paint, Quat::from_rotation_z(1.25));
ball(&mut commands, &k, Vec3::new(2.36, 4.66, stage_z + 5.0), 0.095, &k.alu_dark);
let woofer_profile: [(f32, f32); 5] = [(0.0, 0.0), (0.30, 0.02), (0.34, 0.10), (0.20, 0.16), (0.0, 0.18)];
let woofer_mesh = meshes.add(meshkit::lathe(&woofer_profile, 24, meshkit::Normals::Smooth));
for side in [-1.0f32, 1.0] {
let (mx, mz) = (side * 4.85, stage_z + 4.15);
bar(&mut commands, &k, Vec3::new(mx, 2.52, mz), Vec3::new(mx, 4.05, mz), 0.05, &k.alu_dark);
for a in [0.0f32, 2.1, 4.2] {
bar(&mut commands, &k, Vec3::new(mx, 2.95, mz), Vec3::new(mx + a.cos() * 0.55, 2.52, mz + a.sin() * 0.55), 0.03, &k.alu_dark);
}
let rot = Quat::from_rotation_y(side * 0.55);
bxr(&mut commands, &k, Vec3::new(mx, 4.55, mz), Vec3::new(0.95, 1.05, 0.85), &k.speaker, rot);
let front = Vec3::new(mx, 4.48, mz) + rot * Vec3::new(0.0, 0.0, 0.44);
commands.spawn((
Mesh3d(woofer_mesh.clone()),
MeshMaterial3d(k.rubber.clone()),
Transform::from_translation(front).with_rotation(rot * Quat::from_rotation_x(PI / 2.0)),
));
let tweet = Vec3::new(mx, 4.92, mz) + rot * Vec3::new(0.0, 0.0, 0.44);
cyl_at(&mut commands, &k, tweet, 0.11, 0.08, &k.alu_dark, rot * Quat::from_rotation_x(PI / 2.0));
blob(&mut commands, &k, Vec3::new(mx, 2.56, mz), 1.7, 1.7);
}
cable(
&mut commands, &mut meshes, &k,
&[
Vec3::new(2.6, 3.95, stage_z + 4.45),
Vec3::new(3.6, 3.1, stage_z + 4.1),
Vec3::new(4.6, 2.62, stage_z + 4.9),
Vec3::new(7.5, 2.60, stage_z + 5.6),
Vec3::new(11.0, 2.60, stage_z + 4.2),
],
0.04,
);
for i in 0..4 {
bx(&mut commands, &k, Vec3::new(5.6 + i as f32 * 1.7, 2.60, stage_z + 5.35 - i as f32 * 0.28), Vec3::new(1.65, 0.15, 0.55), &ramp_mat);
}
let skin = materials.add(StandardMaterial {
base_color: Color::srgb(0.62, 0.42, 0.30),
metallic: 0.0,
perceptual_roughness: 0.62,
..default()
});
let hoodie = materials.add(StandardMaterial {
base_color: Color::srgb(0.025, 0.09, 0.13),
metallic: 0.0,
perceptual_roughness: 0.92,
..default()
});
let denim = materials.add(StandardMaterial {
base_color: Color::srgb(0.04, 0.05, 0.10),
metallic: 0.0,
perceptual_roughness: 0.9,
..default()
});
let hair = materials.add(StandardMaterial {
base_color: Color::srgb(0.03, 0.025, 0.02),
metallic: 0.0,
perceptual_roughness: 0.85,
..default()
});
let torso_profile: [(f32, f32); 7] = [
(0.0, 0.0),
(0.30, 0.0),
(0.34, 0.28),
(0.30, 0.55),
(0.35, 0.78),
(0.24, 0.95),
(0.0, 1.0),
];
let torso_mesh = meshes.add(meshkit::lathe(&torso_profile, 20, meshkit::Normals::Smooth));
commands
.spawn((
DjFigure,
Transform::from_xyz(0.0, 2.80, stage_z + 3.55).with_scale(Vec3::splat(1.14)),
Visibility::default(),
))
.with_children(|p| {
for side in [-1.0f32, 1.0] {
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(denim.clone()),
Transform::from_xyz(side * 0.17, 0.48, 0.0)
.with_rotation(Quat::from_rotation_z(side * 0.06))
.with_scale(Vec3::new(0.30, 0.96, 0.30)),
));
p.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.white_paint.clone()),
Transform::from_xyz(side * 0.20, 0.05, 0.10).with_scale(Vec3::new(0.17, 0.10, 0.40)),
));
}
p.spawn((
Mesh3d(torso_mesh.clone()),
MeshMaterial3d(hoodie.clone()),
Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::new(1.18, 1.0, 0.82)),
));
p.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.alu_dark.clone()),
Transform::from_xyz(0.0, 1.38, 0.27).with_scale(Vec3::new(0.035, 0.72, 0.02)),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(pad_mats[0].clone()),
Transform::from_xyz(0.16, 1.62, 0.26).with_scale(Vec3::splat(0.09)),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(skin.clone()),
Transform::from_xyz(0.0, 2.12, 0.0).with_scale(Vec3::new(0.42, 0.50, 0.44)),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(hair.clone()),
Transform::from_xyz(0.0, 2.24, -0.045).with_scale(Vec3::new(0.45, 0.42, 0.46)),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(hair.clone()),
Transform::from_xyz(0.0, 1.97, 0.10).with_scale(Vec3::new(0.36, 0.30, 0.34)),
));
p.spawn((
Mesh3d(meshes.add(meshkit::arc_tube(0.27, 0.032, PI, 20, 8))),
MeshMaterial3d(k.black_paint.clone()),
Transform::from_xyz(0.0, 2.14, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for side in [-1.0f32, 1.0] {
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.black_paint.clone()),
Transform::from_xyz(side * 0.26, 2.12, 0.0)
.with_rotation(Quat::from_rotation_z(PI / 2.0))
.with_scale(Vec3::new(0.30, 0.11, 0.30)),
));
p.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.018, 0.13)),
MeshMaterial3d(pad_mats[0].clone()),
Transform::from_xyz(side * 0.325, 2.12, 0.0)
.with_rotation(Quat::from_rotation_y(PI / 2.0)),
));
}
for side in [-1.0f32, 1.0] {
let shoulder = Vec3::new(side * 0.40, 1.78, 0.0);
let elbow = Vec3::new(side * 0.78, 2.18, 0.10);
let hand = Vec3::new(side * 0.66, 2.72, 0.22);
for (a, b, r) in [(shoulder, elbow, 0.115), (elbow, hand, 0.095)] {
let dir = b - a;
let len = dir.length();
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(hoodie.clone()),
Transform::from_translation((a + b) / 2.0)
.with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
.with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
));
}
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(skin.clone()),
Transform::from_translation(hand).with_scale(Vec3::splat(0.17)),
));
}
});
for side in [-1.0f32, 1.0] {
let rx = side * 12.5;
bx(&mut commands, &k, Vec3::new(rx, 2.84, stage_z + 4.4), Vec3::new(5.2, 0.64, 3.6), &k.black_paint);
bx(&mut commands, &k, Vec3::new(rx, 3.18, stage_z + 4.4), Vec3::new(5.2, 0.05, 3.6), &deck_mat);
led_bx(&mut commands, &k, Vec3::new(rx, 3.02, stage_z + 6.24), Vec3::new(5.2, 0.10, 0.06), if side < 0.0 { 1.0 } else { 3.0 }, Quat::IDENTITY);
for i in 0..2 {
bx(
&mut commands, &k,
Vec3::new(rx - side * (2.95 + i as f32 * 0.42), 2.98 - i as f32 * 0.24, stage_z + 4.4),
Vec3::new(0.45, 0.10, 1.6),
&k.galv,
);
}
let (mx, mz) = (rx + side * 0.8, stage_z + 5.2);
cyl_at(&mut commands, &k, Vec3::new(mx, 3.24, mz), 0.34, 0.06, &k.alu_dark, Quat::IDENTITY);
bar(&mut commands, &k, Vec3::new(mx, 3.27, mz), Vec3::new(mx, 4.85, mz), 0.028, &k.alu_dark);
bar(&mut commands, &k, Vec3::new(mx, 4.85, mz), Vec3::new(mx - side * 0.55, 5.02, mz + 0.25), 0.024, &k.alu_dark);
cyl_at(&mut commands, &k, Vec3::new(mx - side * 0.62, 5.03, mz + 0.28), 0.065, 0.28, &k.black_paint, Quat::from_rotation_z(side * 1.15));
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.045, 0.42)),
MeshMaterial3d(k.rubber.clone()),
Transform::from_xyz(mx + side * 0.7, 3.24, mz - 0.8).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
blob(&mut commands, &k, Vec3::new(rx, 2.56, stage_z + 4.4), 6.4, 4.6);
}
let flight_case = |c: &mut Commands, pos: Vec3, size: Vec3, yaw: f32| {
let rot = Quat::from_rotation_y(yaw);
bxr(c, &k, pos, size, &k.case_mat, rot);
for dx in [-0.5f32, 0.5] {
for dz in [-0.5f32, 0.5] {
bxr(
c, &k,
pos + rot * Vec3::new(dx * size.x, 0.0, dz * size.z),
Vec3::new(0.09, size.y + 0.04, 0.09),
&k.alu, rot,
);
}
}
for dy in [-0.5f32, 0.5] {
bxr(c, &k, pos + rot * Vec3::new(0.0, dy * size.y, size.z / 2.0), Vec3::new(size.x + 0.04, 0.09, 0.09), &k.alu, rot);
bxr(c, &k, pos + rot * Vec3::new(0.0, dy * size.y, -size.z / 2.0), Vec3::new(size.x + 0.04, 0.09, 0.09), &k.alu, rot);
}
for dx in [-0.28f32, 0.28] {
bxr(
c, &k,
pos + rot * Vec3::new(dx * size.x, size.y * 0.18, size.z / 2.0 + 0.04),
Vec3::new(0.16, 0.24, 0.07),
&k.galv, rot,
);
}
};
for side in [-1.0f32, 1.0] {
flight_case(&mut commands, Vec3::new(side * 11.5, 3.15, stage_z - 4.6), Vec3::new(2.3, 1.25, 1.5), side * 0.06);
flight_case(&mut commands, Vec3::new(side * 11.4, 4.32, stage_z - 4.6), Vec3::new(1.9, 1.05, 1.3), side * -0.10);
flight_case(&mut commands, Vec3::new(side * 14.2, 3.02, stage_z - 4.2), Vec3::new(1.7, 1.0, 1.25), side * 0.22);
flight_case(&mut commands, Vec3::new(side * 8.9, 2.97, stage_z - 4.9), Vec3::new(1.5, 0.9, 1.1), side * -0.15);
blob(&mut commands, &k, Vec3::new(side * 11.6, 2.56, stage_z - 4.5), 7.5, 3.2);
let (rx, rz) = (side * 27.6, stage_z + 3.6);
bx(&mut commands, &k, Vec3::new(rx, 3.55, rz), Vec3::new(1.5, 2.05, 1.25), &k.black_paint);
for i in 0..5 {
let y = 2.85 + i as f32 * 0.38;
bx(&mut commands, &k, Vec3::new(rx, y, rz + 0.65), Vec3::new(1.34, 0.30, 0.05), &k.alu_dark);
bx(&mut commands, &k, Vec3::new(rx - 0.42, y, rz + 0.69), Vec3::new(0.55, 0.16, 0.03), &k.grille);
ball(&mut commands, &k, Vec3::new(rx + 0.48, y + 0.05, rz + 0.69), 0.035, &pad_mats[3]);
ball(&mut commands, &k, Vec3::new(rx + 0.60, y + 0.05, rz + 0.69), 0.035, &pad_mats[2]);
}
blob(&mut commands, &k, Vec3::new(rx, 2.56, rz), 2.4, 2.2);
cyl_at(&mut commands, &k, Vec3::new(side * 15.9, 2.95, stage_z + 6.9), 0.16, 0.85, &k.red_paint, Quat::IDENTITY);
cyl_at(&mut commands, &k, Vec3::new(side * 15.9, 3.45, stage_z + 6.9), 0.05, 0.18, &k.alu_dark, Quat::IDENTITY);
for dx in [-0.28f32, 0.28] {
bar(
&mut commands, &k,
Vec3::new(side * 18.6 + dx, 2.52, stage_z - 3.4),
Vec3::new(side * 18.6 + dx, 6.4, stage_z - 4.7),
0.04, &k.alu,
);
}
for i in 0..7 {
let t = i as f32 / 6.0;
bar(
&mut commands, &k,
Vec3::new(side * 18.6 - 0.28, 2.9 + t * 3.3, stage_z - 3.55 - t * 1.1),
Vec3::new(side * 18.6 + 0.28, 2.9 + t * 3.3, stage_z - 3.55 - t * 1.1),
0.03, &k.alu,
);
}
}
truss(&mut commands, &k, Vec3::new(-6.5, 3.15, stage_z - 5.2), Vec3::X, 5.2, 0.42, 0.42, 1.3, &k.alu);
commands.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.16, 0.85)),
MeshMaterial3d(k.rubber.clone()),
Transform::from_xyz(6.8, 2.72, stage_z - 5.0).with_rotation(Quat::from_rotation_x(PI / 2.0)),
));
for side in [-1.0f32, 1.0] {
let sx = side * 30.1;
let (top_z, bot_z) = (stage_z - 0.6, stage_z - 6.4);
for dx in [-0.62f32, 0.62] {
bar(&mut commands, &k, Vec3::new(sx + dx, 2.45, top_z), Vec3::new(sx + dx, 0.12, bot_z), 0.055, &k.galv);
bar(&mut commands, &k, Vec3::new(sx + dx, 3.45, top_z), Vec3::new(sx + dx, 1.12, bot_z), 0.04, &k.galv);
}
for i in 0..9 {
let t = i as f32 / 8.0;
let y = 2.32 - t * 2.05;
let z = top_z - 0.35 - t * (top_z - bot_z - 0.7);
bx(&mut commands, &k, Vec3::new(sx, y, z), Vec3::new(1.35, 0.07, 0.62), &k.galv);
if i % 2 == 0 {
bar(&mut commands, &k, Vec3::new(sx + 0.62, y, z), Vec3::new(sx + 0.62, y + 1.0, z), 0.035, &k.galv);
}
}
blob(&mut commands, &k, Vec3::new(sx, 0.04, (top_z + bot_z) / 2.0), 2.6, 7.5);
for i in 0..5 {
let z = stage_z - 7.6 + i as f32 * 1.9;
bar(&mut commands, &k, Vec3::new(side * 28.9, 2.52, z), Vec3::new(side * 28.9, 3.62, z), 0.04, &k.galv);
}
bar(&mut commands, &k, Vec3::new(side * 28.9, 3.62, stage_z - 7.6), Vec3::new(side * 28.9, 3.62, stage_z - 0.2), 0.04, &k.galv);
bar(&mut commands, &k, Vec3::new(side * 28.9, 3.08, stage_z - 7.6), Vec3::new(side * 28.9, 3.08, stage_z - 0.2), 0.032, &k.galv);
}
for i in 0..15 {
let x = -28.0 + i as f32 * 4.0;
bar(&mut commands, &k, Vec3::new(x, 2.52, stage_z - 7.85), Vec3::new(x, 3.62, stage_z - 7.85), 0.04, &k.galv);
}
bar(&mut commands, &k, Vec3::new(-28.9, 3.62, stage_z - 7.85), Vec3::new(28.9, 3.62, stage_z - 7.85), 0.04, &k.galv);
bar(&mut commands, &k, Vec3::new(-28.9, 3.08, stage_z - 7.85), Vec3::new(28.9, 3.08, stage_z - 7.85), 0.032, &k.galv);
let barrier_z = stage_z + 9.45; // -20.55
for i in 0..22 {
let x = -26.25 + i as f32 * 2.5;
bxr(&mut commands, &k, Vec3::new(x, 0.78, barrier_z), Vec3::new(2.44, 1.30, 0.08), &barricade_mat, Quat::from_rotation_x(0.10));
bx(&mut commands, &k, Vec3::new(x, 0.06, barrier_z - 0.42), Vec3::new(2.44, 0.12, 1.15), &k.galv);
bx(&mut commands, &k, Vec3::new(x, 0.42, barrier_z - 0.72), Vec3::new(2.44, 0.08, 0.5), &k.galv);
for dx in [-1.18f32, 1.18] {
bar(&mut commands, &k, Vec3::new(x + dx, 0.1, barrier_z - 0.85), Vec3::new(x + dx, 1.42, barrier_z - 0.06), 0.045, &k.galv);
}
}
bar(&mut commands, &k, Vec3::new(-27.5, 1.46, barrier_z - 0.02), Vec3::new(27.5, 1.46, barrier_z - 0.02), 0.055, &k.alu);
blob(&mut commands, &k, Vec3::new(0.0, 0.09, barrier_z - 0.3), 56.0, 2.2);
for side in [-1.0f32, 1.0] {
for i in 0..3 {
bx(
&mut commands, &k,
Vec3::new(side * 14.0, 0.55 + i as f32 * 0.62, stage_z + 8.55 - i as f32 * 0.42),
Vec3::new(1.5, 0.12, 0.55),
&k.galv,
);
}
bar(&mut commands, &k, Vec3::new(side * 14.85, 0.4, stage_z + 8.9), Vec3::new(side * 14.85, 2.6, stage_z + 8.0), 0.04, &k.galv);
}
for i in 0..7 {
bx(&mut commands, &k, Vec3::new(-18.0 + i as f32 * 6.0, 0.10, stage_z + 8.75), Vec3::new(2.4, 0.18, 0.6), &ramp_mat);
}
for x in [-20.0f32, -10.0, 10.0, 20.0] {
bx(&mut commands, &k, Vec3::new(x, 0.85, stage_z + 8.35), Vec3::new(0.85, 1.7, 0.85), &k.black_paint);
bx(&mut commands, &k, Vec3::new(x, 1.78, stage_z + 8.35), Vec3::new(0.95, 0.16, 0.95), &k.alu_dark);
cyl_at(&mut commands, &k, Vec3::new(x, 2.15, stage_z + 8.55), 0.17, 0.75, &k.alu_dark, Quat::from_rotation_x(0.45));
cyl_at(&mut commands, &k, Vec3::new(x + 0.55, 0.75, stage_z + 8.2), 0.21, 1.5, &k.galv, Quat::IDENTITY);
blob(&mut commands, &k, Vec3::new(x, 0.09, stage_z + 8.4), 2.0, 2.0);
}
for x in [-20.0f32, -8.0, 8.0, 20.0] {
bx(&mut commands, &k, Vec3::new(x, 1.05, stage_z + 8.75), Vec3::new(0.95, 2.1, 0.95), &k.black_paint);
let dir = Vec3::new(0.0, 0.86, 0.51).normalize();
let muzzle = Vec3::new(x, 2.35, stage_z + 8.85) + dir * 1.05;
bar(&mut commands, &k, Vec3::new(x, 2.35, stage_z + 8.85), muzzle, 0.21, &k.alu_dark);
cyl_at(&mut commands, &k, muzzle, 0.26, 0.22, &k.alu, Quat::from_rotation_arc(Vec3::Y, dir));
}
let beam_rows: [(u8, usize, f32, f32, f32, f32, f32, f32); 3] = [
(0, 16, -30.0, 4.0, 29.52, stage_z + 1.6, 2.5, 62.0),
(1, 8, -34.0, 10.0, 25.02, stage_z + 1.2, 2.1, 56.0),
(2, 12, -33.0, 6.0, 3.22, stage_z + 7.8, 1.9, 50.0),
];
let mut beam_idx = 0usize;
for (row, count, x0, step, by, bz, radius, len) in beam_rows {
let beam_cone = meshes.add(Cone::new(radius, len).mesh().resolution(16));
for i in 0..count {
let fx = if row == 1 {
[-34.0, -22.6, -11.0, -3.7, 3.7, 11.0, 22.6, 34.0][i]
} else {
x0 + i as f32 * step
};
if row == 2 {
bx(&mut commands, &k, Vec3::new(fx, 2.68, bz), Vec3::new(0.85, 0.32, 0.85), &k.black_paint);
for dx in [-0.48f32, 0.48] {
bar(&mut commands, &k, Vec3::new(fx + dx, 2.82, bz), Vec3::new(fx + dx, by, bz), 0.055, &k.alu_dark);
}
} else {
bx(&mut commands, &k, Vec3::new(fx, by + 0.62, bz), Vec3::new(0.8, 0.3, 0.8), &k.black_paint);
for dx in [-0.48f32, 0.48] {
bar(&mut commands, &k, Vec3::new(fx + dx, by + 0.55, bz), Vec3::new(fx + dx, by, bz), 0.055, &k.alu_dark);
}
}
let mat = k.beam[beam_idx % 4].clone();
commands
.spawn((
BeamPivot {
idx: beam_idx,
row,
phase: beam_idx as f32 * 0.7,
base_tilt: 0.55,
mat: mat.clone(),
},
Transform::from_xyz(fx, by, bz),
Visibility::default(),
))
.with_children(|p| {
p.spawn((
Mesh3d(beam_cone.clone()),
MeshMaterial3d(mat),
Transform::from_xyz(0.0, -len / 2.0 - 0.45, 0.0),
));
});
commands
.spawn((
BeamHead { idx: beam_idx },
Transform::from_xyz(fx, by, bz),
Visibility::default(),
))
.with_children(|p| {
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.black_paint.clone()),
Transform::from_xyz(0.0, -0.22, 0.0).with_scale(Vec3::new(0.68, 0.66, 0.68)),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(k.black_paint.clone()),
Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::splat(0.58)),
));
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(lens_mat.clone()),
Transform::from_xyz(0.0, -0.57, 0.0).with_scale(Vec3::new(0.54, 0.07, 0.54)),
));
for dx in [-0.40f32, 0.40] {
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.alu_dark.clone()),
Transform::from_xyz(dx, 0.0, 0.0)
.with_rotation(Quat::from_rotation_z(PI / 2.0))
.with_scale(Vec3::new(0.24, 0.14, 0.24)),
));
}
});
beam_idx += 1;
}
}
for i in 0..18 {
let x = -34.0 + i as f32 * 4.0;
bx(&mut commands, &k, Vec3::new(x, 30.12, stage_z + 1.8), Vec3::new(0.58, 0.42, 0.72), &k.black_paint);
cyl_at(&mut commands, &k, Vec3::new(x, 30.02, stage_z + 2.18), 0.10, 0.08, &lens_mat, Quat::from_rotation_x(PI / 2.0));
}
for sx in [-18.0f32, 18.0] {
let pos = Vec3::new(sx, 30.6, stage_z + 2.2);
let dir = (Vec3::new(0.0, 3.6, stage_z + 5.0) - pos).normalize();
bar(&mut commands, &k, pos - dir * 0.45, pos + dir * 0.45, 0.30, &k.black_paint);
cyl_at(&mut commands, &k, pos + dir * 0.48, 0.26, 0.07, &warm_bulb, Quat::from_rotation_arc(Vec3::Y, dir));
bar(&mut commands, &k, pos + Vec3::new(0.0, 0.3, 0.0), Vec3::new(sx, 31.35, stage_z + 1.9), 0.04, &k.alu_dark);
}
for i in 0..19 {
let lx = -36.0 + i as f32 * 4.0;
let mat = k.blinder[i % 2].clone();
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.black_paint.clone()),
BlinderMat { mat: mat.clone(), idx: i },
Transform::from_xyz(lx, 29.42, stage_z + 2.62).with_scale(Vec3::new(0.95, 0.60, 0.42)),
));
for (dx, dy) in [(-0.24f32, 0.15f32), (0.24, 0.15), (-0.24, -0.15), (0.24, -0.15)] {
cyl_at(
&mut commands, &k,
Vec3::new(lx + dx, 29.42 + dy, stage_z + 2.86),
0.13, 0.07, &mat,
Quat::from_rotation_x(PI / 2.0),
);
}
bar(&mut commands, &k, Vec3::new(lx, 29.72, stage_z + 2.5), Vec3::new(lx, 30.05, stage_z + 2.1), 0.04, &k.alu_dark);
}
for i in 0..19 {
let a = PI * i as f32 / 18.0;
let idx = 20 + i;
let mat = k.blinder[idx % 2].clone();
let pos = Vec3::new(a.cos() * 23.5, 16.5 + a.sin() * 23.5, stage_z - 2.55);
commands.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(k.alu_dark.clone()),
BlinderMat { mat: mat.clone(), idx },
Transform::from_translation(pos)
.with_rotation(Quat::from_rotation_z(a))
.with_scale(Vec3::new(0.52, 0.52, 0.4)),
));
ball(&mut commands, &k, pos + Vec3::new(0.0, 0.0, 0.28), 0.21, &mat);
}
let flag_colors: [[f32; 3]; 5] = [
[1.0, 0.35, 0.55],
[0.15, 0.8, 1.0],
[1.0, 0.75, 0.2],
[0.55, 0.3, 1.0],
[0.2, 1.0, 0.7],
];
for i in 0..5 {
let ftex = images.add(flag_texture(i, flag_colors[i]));
let fmat = materials.add(StandardMaterial {
base_color_texture: Some(ftex.clone()),
emissive_texture: Some(ftex),
emissive: LinearRgba::new(0.85, 0.85, 0.85, 1.0),
perceptual_roughness: 0.9,
cull_mode: None,
double_sided: true,
..default()
});
for side in [-1.0f32, 1.0] {
let px = side * (40.0 + i as f32 * 3.0);
let pz = 16.0 - i as f32 * 11.0;
bar(&mut commands, &k, Vec3::new(px, 0.0, pz), Vec3::new(px, 9.5, pz), 0.07, &k.alu);
ball(&mut commands, &k, Vec3::new(px, 9.62, pz), 0.14, &k.gold);
bx(&mut commands, &k, Vec3::new(px, 0.25, pz), Vec3::new(0.8, 0.5, 0.8), &k.black_paint);
commands.spawn((
Flag {
phase: i as f32 * 0.9 + if side > 0.0 { 2.0 } else { 0.0 },
},
Mesh3d(k.bx.clone()),
MeshMaterial3d(fmat.clone()),
Transform::from_xyz(px - side * 1.35, 8.6, pz).with_scale(Vec3::new(3.1, 1.9, 0.05)),
));
}
}
let bulb_mats: Vec<Handle<StandardMaterial>> = (0..8)
.map(|_| {
materials.add(StandardMaterial {
base_color: Color::linear_rgba(4.2, 2.9, 1.1, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
})
})
.collect();
for side in [-1.0f32, 1.0] {
for row in 0..3 {
let z0 = 20.0 - row as f32 * 16.0;
let x = side * 34.0;
for pz in [z0, z0 - 16.0] {
bar(&mut commands, &k, Vec3::new(x, 0.0, pz), Vec3::new(x, 6.5, pz), 0.06, &k.alu_dark);
bx(&mut commands, &k, Vec3::new(x, 0.22, pz), Vec3::new(0.7, 0.44, 0.7), &k.black_paint);
}
let pts: Vec<Vec3> = (0..=8)
.map(|i| {
let t = i as f32 / 8.0;
Vec3::new(x, 6.42 - (t * PI).sin() * 1.1, z0 - t * 16.0)
})
.collect();
cable(&mut commands, &mut meshes, &k, &pts, 0.022);
for i in 0..17 {
let t = i as f32 / 16.0;
let z = z0 - t * 16.0;
let y = 6.4 - (t * PI).sin() * 1.1;
let bucket = (i + row * 3 + if side > 0.0 { 4 } else { 0 }) % 8;
let warm = bulb_mats[bucket].clone();
cyl_at(&mut commands, &k, Vec3::new(x, y + 0.10, z), 0.045, 0.14, &k.rubber, Quat::IDENTITY);
commands.spawn((
BulbMat {
mat: warm.clone(),
phase: bucket as f32 * 0.79,
},
Mesh3d(k.sph.clone()),
MeshMaterial3d(warm),
Transform::from_xyz(x, y - 0.08, z).with_scale(Vec3::splat(0.27)),
));
}
}
}
let wheel_center = Vec3::new(58.0, 17.0, -78.0);
let rim_mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(2.6, 0.9, 3.8, 1.0),
reflectance: 0.0,
perceptual_roughness: 1.0,
unlit: true,
..default()
});
for side in [-1.0f32, 1.0] {
bar(
&mut commands, &k,
Vec3::new(wheel_center.x + side * 7.5, 0.0, wheel_center.z),
Vec3::new(wheel_center.x, wheel_center.y, wheel_center.z),
0.32, &k.alu,
);
bar(
&mut commands, &k,
Vec3::new(wheel_center.x + side * 7.5, 0.0, wheel_center.z - 4.0),
Vec3::new(wheel_center.x, wheel_center.y, wheel_center.z),
0.22, &k.galv,
);
bx(&mut commands, &k, Vec3::new(wheel_center.x + side * 7.5, 0.4, wheel_center.z), Vec3::new(1.6, 0.8, 1.6), &k.black_paint);
}
bx(&mut commands, &k, wheel_center + Vec3::new(0.0, 0.0, -1.2), Vec3::new(2.2, 2.2, 1.6), &k.black_paint);
commands
.spawn((
FerrisWheel,
Transform::from_translation(wheel_center),
Visibility::default(),
))
.with_children(|p| {
p.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.20, 15.0)),
MeshMaterial3d(rim_mat.clone()),
Transform::default(),
));
p.spawn((
Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.13, 9.5)),
MeshMaterial3d(rim_mat.clone()),
Transform::default(),
));
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(rim_mat.clone()),
Transform::default().with_scale(Vec3::splat(2.1)),
));
let cabin_colors = [
(3.6, 2.6, 0.8),
(3.9, 0.9, 2.6),
(0.8, 2.9, 3.9),
(1.1, 3.6, 1.8),
];
let cabin_mats: Vec<Handle<StandardMaterial>> = cabin_colors
.iter()
.map(|&(r, g, b)| {
materials.add(StandardMaterial {
base_color: Color::srgb(0.10, 0.10, 0.14),
emissive: LinearRgba::new(r, g, b, 1.0),
emissive_texture: Some(petal_tex.clone()),
reflectance: 0.0,
perceptual_roughness: 1.0,
..default()
})
})
.collect();
for i in 0..12 {
let a = i as f32 / 12.0 * PI * 2.0;
let (sx, sy) = (a.cos() * 15.0, a.sin() * 15.0);
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.alu.clone()),
Transform::from_xyz(sx / 2.0, sy / 2.0, 0.0)
.with_rotation(Quat::from_rotation_z(a - PI / 2.0))
.with_scale(Vec3::new(0.16, 15.0, 0.16)),
));
let cabin_mat = cabin_mats[i % 4].clone();
p.spawn((
Mesh3d(k.cyl.clone()),
MeshMaterial3d(k.alu_dark.clone()),
Transform::from_xyz(sx, sy - 0.55, 0.0).with_scale(Vec3::new(0.12, 1.1, 0.12)),
));
p.spawn((
Mesh3d(k.bx.clone()),
MeshMaterial3d(cabin_mat),
Transform::from_xyz(sx, sy - 1.75, 0.0).with_scale(Vec3::new(1.8, 1.7, 1.8)),
));
p.spawn((
Mesh3d(k.cone.clone()),
MeshMaterial3d(k.alu_dark.clone()),
Transform::from_xyz(sx, sy - 0.72, 0.0).with_scale(Vec3::new(2.6, 0.75, 2.6)),
));
let a2 = a + PI / 12.0;
p.spawn((
Mesh3d(k.sph.clone()),
MeshMaterial3d(rim_mat.clone()),
Transform::from_xyz(a2.cos() * 15.0, a2.sin() * 15.0, 0.0).with_scale(Vec3::splat(0.8)),
));
}
});
let tree_mat = materials.add(StandardMaterial {
base_color: Color::srgb(0.008, 0.034, 0.028),
metallic: 0.0,
perceptual_roughness: 1.0,
..default()
});
let trunk_mat = materials.add(StandardMaterial {
base_color: Color::srgb(0.035, 0.024, 0.018),
metallic: 0.0,
perceptual_roughness: 1.0,
..default()
});
for i in 0..26 {
let side = if i % 2 == 0 { -1.0 } else { 1.0 };
let x = side * (40.0 + (i as f32 * 7.3) % 48.0);
let z = 26.0 - (i as f32 * 5.1) % 100.0;
let h = 8.0 + (i as f32 * 1.7) % 7.0;
cyl_at(&mut commands, &k, Vec3::new(x, h * 0.16, z), 0.26, h * 0.32, &trunk_mat, Quat::IDENTITY);
for (j, (rr, yy)) in [(2.9f32, 0.52f32), (2.2, 0.72), (1.45, 0.90)].iter().enumerate() {
let wobble = ((i * 3 + j) as f32 * 0.37).sin() * 0.35;
commands.spawn((
Mesh3d(k.cone.clone()),
MeshMaterial3d(tree_mat.clone()),
Transform::from_xyz(x + wobble, h * yy, z)
.with_scale(Vec3::new(rr * (h / 10.0) * 2.0, h * 0.42, rr * (h / 10.0) * 2.0)),
));
}
blob(&mut commands, &k, Vec3::new(x, 0.04, z), 5.5, 5.5);
}
}
fn set_emissive(
materials: &mut Assets<StandardMaterial>,
mat: &Handle<StandardMaterial>,
e: LinearRgba,
) {
if let Some(m) = materials.get(mat) {
let c = m.base_color.to_linear();
if (c.red - e.red).abs() <= 0.002
&& (c.green - e.green).abs() <= 0.002
&& (c.blue - e.blue).abs() <= 0.002
&& (c.alpha - e.alpha).abs() <= 0.002
{
return;
}
}
if let Some(mut m) = materials.get_mut(mat) {
m.base_color = Color::linear_rgba(e.red, e.green, e.blue, e.alpha);
}
}
fn dedupe_pulse_mats(
mut commands: Commands,
leds: Query<(Entity, &LedPulseMat)>,
bulbs: Query<(Entity, &BulbMat)>,
) {
let mut seen: Vec<(AssetId<StandardMaterial>, u32, u8, [u32; 4])> = Vec::new();
for (e, led) in &leds {
let key = (
led.mat.id(),
led.order.to_bits(),
led.kind,
[
led.base.red.to_bits(),
led.base.green.to_bits(),
led.base.blue.to_bits(),
led.base.alpha.to_bits(),
],
);
if seen.contains(&key) {
commands.entity(e).remove::<LedPulseMat>();
} else {
seen.push(key);
}
}
let mut seen_bulbs: Vec<(AssetId<StandardMaterial>, u32)> = Vec::new();
for (e, b) in &bulbs {
let key = (b.mat.id(), b.phase.to_bits());
if seen_bulbs.contains(&key) {
commands.entity(e).remove::<BulbMat>();
} else {
seen_bulbs.push(key);
}
}
}
fn rotate_ferris(time: Res<Time>, mut q: Query<&mut Transform, With<FerrisWheel>>) {
let rot = Quat::from_rotation_z(time.elapsed_secs() * 0.045);
for mut tr in &mut q {
if tr.rotation != rot {
tr.rotation = rot;
}
}
}
fn sway_flags(time: Res<Time>, mut q: Query<(&Flag, &mut Transform)>) {
let t = time.elapsed_secs();
for (flag, mut tr) in &mut q {
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
(t * 1.4 + flag.phase).sin() * 0.10,
(t * 0.9 + flag.phase).sin() * 0.35,
0.0,
);
}
}
fn twinkle_bulbs(
time: Res<Time>,
q: Query<&BulbMat>,
mut materials: ResMut<Assets<StandardMaterial>>,
) {
let t = time.elapsed_secs();
let mut done = [None::<AssetId<StandardMaterial>>; 16];
let mut done_n = 0usize;
for b in &q {
if done[..done_n].contains(&Some(b.mat.id())) {
continue;
}
if done_n < done.len() {
done[done_n] = Some(b.mat.id());
done_n += 1;
}
let k = 0.75 + 0.45 * (t * 2.2 + b.phase).sin();
set_emissive(
&mut materials,
&b.mat,
LinearRgba::new(4.2 * k, 2.9 * k, 1.1 * k, 1.0),
);
}
}
fn bob_dj(time: Res<Time>, music: Res<Music>, mut q: Query<&mut Transform, With<DjFigure>>) {
let t = time.elapsed_secs();
for mut tr in &mut q {
let jump = (music.beat_phase * PI).sin() * (0.05 + 0.17 * music.overall);
tr.translation.y = 2.80 + if music.playing { jump } else { 0.0 };
tr.rotation = Quat::from_rotation_y((t * 0.8).sin() * 0.22);
}
}
fn rotate_gears(time: Res<Time>, mut q: Query<(&GearDecor, &mut Transform)>) {
let t = time.elapsed_secs();
for (gear, mut tr) in &mut q {
let rot = Quat::from_rotation_z(t * 0.12 * gear.dir);
if tr.rotation != rot {
tr.rotation = rot;
}
}
}
fn sync_beam_heads(
pivots: Query<(&BeamPivot, &Transform), Without<BeamHead>>,
mut heads: Query<(&BeamHead, &mut Transform), Without<BeamPivot>>,
) {
let mut rotations = [Quat::IDENTITY; 26];
for (pivot, tr) in &pivots {
if pivot.idx < rotations.len() {
rotations[pivot.idx] = tr.rotation;
}
}
for (head, mut tr) in &mut heads {
if head.idx < rotations.len() && tr.rotation != rotations[head.idx] {
tr.rotation = rotations[head.idx];
}
}
}
fn stage_glow(
time: Res<Time>,
music: Res<Music>,
field_colors: Res<light::FieldColors>,
screens: Query<&ScreenMat>,
signs: Query<&BoothSign>,
leds: Query<&LedPulseMat>,
mut lights: Query<(&StageGlowLight, &mut PointLight)>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
mut screen_timer: Local<f32>,
mut screen_beat: Local<i64>,
mut sign_timer: Local<f32>,
mut sign_cache: Local<Option<(Option<String>, Option<String>, String)>>,
mut screen_scratch: Local<ScreenScratch>,
mut sign_frame: Local<Vec<u8>>,
) {
let kick = if music.playing {
(-music.beat_phase * 5.5).exp()
} else {
0.0
};
let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
let drop = music.playing && (music.drop || music.musical_state == "DROP");
const WING_GUARD: (f32, f32, f32) = (2.0, 0.35, 0.36);
const TRIM_GUARD: (f32, f32, f32) = (1.3, 0.55, 0.38);
let mut seen = [None::<AssetId<StandardMaterial>>; 64];
let mut seen_n = 0usize;
for led in &leds {
if led.kind > 1 || seen[..seen_n].contains(&Some(led.mat.id())) {
continue;
}
if seen_n < seen.len() {
seen[seen_n] = Some(led.mat.id());
seen_n += 1;
}
let (power, floor, scale) = if led.kind == 1 { WING_GUARD } else { TRIM_GUARD };
let floor = floor
* match music.silence_stage { 2 => 0.06, 1 => 0.35, _ => 1.0 }
* (0.30 + 0.70 * music.hand.deck_k());
if let Some(m) = materials.get(&led.mat) {
let e = m.base_color.to_linear();
let peak = e.red.max(e.green).max(e.blue);
if peak > 0.001 {
let target = floor + peak * scale;
let sat = |c: f32| (c / peak).clamp(0.0, 1.0).powf(power) * target;
set_emissive(
&mut materials,
&led.mat,
LinearRgba::new(sat(e.red), sat(e.green), sat(e.blue), 1.0),
);
}
}
}
{
let k = if music.silence {
0.35 // quase preto: só o contorno mínimo do grafismo
} else if music.silence_stage == 1 {
0.60 // respiro: telão dimma, programa continua
} else if music.playing {
(1.45 + 0.35 * kick * (0.4 + music.low.clamp(0.0, 1.0))
+ 0.25 * music.instruments.kick
+ 0.25 * energy
+ if drop { 0.30 } else { 0.0 })
* (0.45 + 0.55 * music.hand.deck_k())
} else {
1.55 // idle: telão aceso como letreiro do festival
};
for scr in &screens {
set_emissive(&mut materials, &scr.mat, LinearRgba::new(k, k, k, 1.0));
}
*screen_timer -= time.delta_secs();
let beat_now = music.beat_total.floor() as i64;
if *screen_timer <= 0.0 || beat_now != *screen_beat {
*screen_timer = 0.05;
*screen_beat = beat_now;
draw_screen_graphic(
&music,
time.elapsed_secs(),
field_colors.accent,
field_colors.field,
&mut screen_scratch,
);
let multi = screens.iter().count() > 1;
for scr in &screens {
let same = images
.get(&scr.image)
.and_then(|img| img.data.as_deref())
== Some(screen_scratch.frame.as_slice());
if same {
continue;
}
if let Some(mut img) = images.get_mut(&scr.image) {
if multi {
img.data = Some(screen_scratch.frame.clone());
} else if let Some(old) =
img.data.replace(std::mem::take(&mut screen_scratch.frame))
{
screen_scratch.frame = old;
}
}
}
}
}
*sign_timer -= time.delta_secs();
let text_changed = match &*sign_cache {
Some((artist, title, _)) => {
artist != &music.track_artist || title != &music.track_title
}
None => true,
};
if text_changed {
*sign_cache = Some((
music.track_artist.clone(),
music.track_title.clone(),
sign_text(&music),
));
}
if *sign_timer <= 0.0 || text_changed {
*sign_timer = 0.08;
let text = &sign_cache.as_ref().unwrap().2;
draw_booth_sign(
text,
field_colors.field,
field_colors.accent,
time.elapsed_secs(),
music.hand,
&mut sign_frame,
);
let multi = signs.iter().count() > 1;
for s in &signs {
let same = images
.get(&s.image)
.and_then(|img| img.data.as_deref())
== Some(sign_frame.as_slice());
if same {
continue;
}
if let Some(mut img) = images.get_mut(&s.image) {
if multi {
img.data = Some(sign_frame.clone());
} else if let Some(old) = img.data.replace(std::mem::take(&mut sign_frame)) {
*sign_frame = old;
}
}
}
}
for s in &signs {
let k = if music.silence {
0.18
} else if music.silence_stage == 1 {
0.55
} else {
(1.55 + 0.35 * kick + 0.45 * music.instruments.vocal)
* (0.45 + 0.55 * music.hand.deck_k())
};
set_emissive(&mut materials, &s.mat, LinearRgba::new(k, k, k, 1.0));
}
for (glow, mut light) in &mut lights {
let intensity = if music.silence {
glow.base_intensity * 0.03 // blackout: só celulares
} else if music.silence_stage == 1 {
glow.base_intensity * 0.35 // respiro
} else if glow.kind == 0 {
glow.base_intensity
* (0.75 + 0.55 * kick + 0.45 * energy + if drop { 0.5 } else { 0.0 })
} else {
glow.base_intensity * (0.92 + 0.16 * kick)
};
if (light.intensity - intensity).abs() > glow.base_intensity * 0.0005 {
light.intensity = intensity;
}
}
}
