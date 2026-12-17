use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;
use crate::drones::DroneShow;
use crate::music::{CueKind, Music};
use crate::{BeamPivot, BlinderMat, LedPulseMat, ScreenMat, WashLight};
struct Preset {
name: &'static str,
palette: [[f32; 3]; 4],
chase_subdiv: f32,
laser_k: f32,
strobe_k: f32,
beam_rate: f32,
}
const PRESETS: [Preset; 4] = [
Preset {
name: "Big Room",
palette: [
[0.08, 0.32, 1.0],
[1.0, 0.08, 0.10],
[1.0, 0.62, 0.10],
[0.05, 0.85, 1.0],
],
chase_subdiv: 2.0,
laser_k: 1.0,
strobe_k: 1.0,
beam_rate: 1.0,
},
Preset {
name: "Tech House",
palette: [
[1.0, 0.48, 0.12],
[0.05, 0.85, 0.70],
[0.62, 0.25, 0.95],
[0.98, 0.85, 0.30],
],
chase_subdiv: 1.0,
laser_k: 0.45,
strobe_k: 0.5,
beam_rate: 0.7,
},
Preset {
name: "Trance",
palette: [
[0.10, 0.45, 1.0],
[0.10, 0.90, 1.0],
[0.62, 0.30, 1.0],
[0.92, 0.96, 1.0],
],
chase_subdiv: 4.0,
laser_k: 1.25,
strobe_k: 0.7,
beam_rate: 1.2,
},
Preset {
name: "Techno",
palette: [
[1.0, 0.10, 0.16],
[0.95, 0.95, 0.98],
[0.10, 0.22, 0.85],
[0.85, 0.30, 0.05],
],
chase_subdiv: 2.0,
laser_k: 0.8,
strobe_k: 1.3,
beam_rate: 0.85,
},
];
#[derive(Clone, Copy, PartialEq)]
enum Show {
Idle,
Low,
Groove,
Buildup,
Breakdown,
High,
Drop,
}
#[derive(Resource)]
struct LightShow {
preset: usize,
palette: [[f32; 3]; 4],
smooth_energy: f32,
drop_until_beat: f32,
strobe_until_beat: f32,
strobe_cooldown_until: f32,
fx_cooldown_until: f32,
firework_cooldown_until: f32,
co2_until_beat: f32,
co2_cooldown_until_beat: f32,
blackout: f32,
pre_drop: f32,
master: f32,
impact: f32,
impact_beat: f32,
silence_k: f32,
locked_drop_beat: Option<f32>,
snare_env: f32,
chase_offset: f32,
pending_confetti: bool,
pending_fireworks: bool,
rng: u64,
cam_auto: bool,
cam_shot: usize,
cam_prev_shot: usize,
cam_from_pos: Vec3,
cam_from_look: Vec3,
cam_trans: f32,
cam_trans_dur_beats: f32,
cam_capture_from: bool,
cam_since_beat: f32,
cam_plan_dur_beats: f32,
cam_prev_beat: f32,
cam_last_state: Show,
cam_hold_until_beat: f32,
cam_pending: Option<(usize, f32, f32, f32)>,
cam_track_artist: String,
cam_track_title: String,
cam_track_until_beat: f32,
cam_drones_was_active: bool,
cam_drop_count: u32,
cam_crane_target_beat: f32,
cam_silence_planned: bool,
cam_frozen_pose: Option<(Vec3, Vec3)>,
hud_extra_key: (usize, &'static str, usize),
}
impl Default for LightShow {
fn default() -> Self {
let qa_cam = crate::qa_value("cam").and_then(|v| v.parse::<usize>().ok());
let qa_preset = crate::qa_value("preset")
.and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(3);
Self {
preset: qa_preset,
palette: PRESETS[qa_preset].palette,
smooth_energy: 0.0,
drop_until_beat: -100.0,
strobe_until_beat: -100.0,
strobe_cooldown_until: 0.0,
fx_cooldown_until: 0.0,
firework_cooldown_until: 0.0,
co2_until_beat: -100.0,
co2_cooldown_until_beat: -100.0,
blackout: 0.0,
pre_drop: 0.0,
master: 1.0,
impact: 0.0,
impact_beat: -100.0,
silence_k: 1.0,
locked_drop_beat: None,
snare_env: 0.0,
chase_offset: 0.0,
pending_confetti: false,
pending_fireworks: false,
rng: 0x1EAF_2026_1214,
cam_auto: qa_cam.is_none(),
cam_shot: qa_cam.unwrap_or(0).min(SHOTS.len() - 1),
cam_prev_shot: usize::MAX,
cam_from_pos: SHOTS[0].from_pos,
cam_from_look: SHOTS[0].from_look,
cam_trans: 1.0,
cam_trans_dur_beats: 0.0,
cam_capture_from: false,
cam_since_beat: 0.0,
cam_plan_dur_beats: 16.0,
cam_prev_beat: 0.0,
cam_last_state: Show::Idle,
cam_hold_until_beat: -1000.0,
cam_pending: None,
cam_track_artist: String::new(),
cam_track_title: String::new(),
cam_track_until_beat: -1000.0,
cam_drones_was_active: false,
cam_drop_count: 0,
cam_crane_target_beat: -1000.0,
cam_silence_planned: false,
cam_frozen_pose: None,
hud_extra_key: (usize::MAX, "", usize::MAX),
}
}
}
impl LightShow {
fn rand(&mut self) -> f32 {
let mut x = self.rng;
x ^= x >> 12;
x ^= x << 25;
x ^= x >> 27;
self.rng = x;
((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
}
fn range(&mut self, a: f32, b: f32) -> f32 {
a + self.rand() * (b - a)
}
}
fn show_state(music: &Music, show: &LightShow) -> Show {
if !music.playing {
return Show::Idle;
}
if music.musical_state == "DROP" || music.beat_total < show.drop_until_beat {
return Show::Drop;
}
match music.musical_state.as_str() {
"BUILDUP" => Show::Buildup,
"BREAKDOWN" => Show::Breakdown,
"HIGH_ENERGY" => Show::High,
"LOW_ENERGY" | "INTRO" => Show::Low,
"IDLE" | "OUTRO" => Show::Idle,
_ => {
if music.festival_energy > 78.0 {
Show::High
} else if music.festival_energy < 32.0 {
Show::Low
} else {
Show::Groove
}
}
}
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
[
a[0] + (b[0] - a[0]) * t,
a[1] + (b[1] - a[1]) * t,
a[2] + (b[2] - a[2]) * t,
]
}
fn emissive(c: [f32; 3], k: f32) -> LinearRgba {
let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
LinearRgba::new(lin.red * k, lin.green * k, lin.blue * k, 1.0)
}
fn saturate(c: [f32; 3], amt: f32) -> [f32; 3] {
let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
[
(l + (c[0] - l) * amt).clamp(0.0, 1.0),
(l + (c[1] - l) * amt).clamp(0.0, 1.0),
(l + (c[2] - l) * amt).clamp(0.0, 1.0),
]
}
fn deep_field(c: [f32; 3]) -> [f32; 3] {
let s = saturate(c, 2.2);
[
s[0].powf(1.35),
s[1].powf(1.35),
s[2].powf(1.35),
]
}
fn field_colors(show: &LightShow, music: &Music, st: Show) -> ([f32; 3], [f32; 3]) {
let period_beats = match st {
Show::Drop => 8.0,
Show::High | Show::Groove | Show::Buildup => 16.0,
Show::Idle | Show::Low | Show::Breakdown => 32.0,
};
let pos = music.beat_total.rem_euclid(period_beats);
let (f0, a0) = field_colors_seq(show, music, st, 0);
let (f, a) = if music.playing && pos > period_beats - 0.5 {
let (f1, a1) = field_colors_seq(show, music, st, 1);
let x = (pos - (period_beats - 0.5)) / 0.5;
let k = x * x * (3.0 - 2.0 * x);
(mix(f0, f1, k), mix(a0, a1, k))
} else {
(f0, a0)
};
(music.hand.tint(f, 1.0), music.hand.tint(a, 0.6))
}
fn field_colors_seq(show: &LightShow, music: &Music, st: Show, ahead: i64) -> ([f32; 3], [f32; 3]) {
let bar = music.bar();
let seq = ahead + match st {
Show::Drop => bar / 2,
Show::High | Show::Groove | Show::Buildup => bar / 4,
Show::Idle | Show::Low | Show::Breakdown => bar / 8,
};
if show.preset == 0 && seq.rem_euclid(8) == 7 {
return (
deep_field([1.0, 0.16, 0.62]),
deep_field(show.palette[3]),
);
}
let fi = seq.rem_euclid(4) as usize;
(
deep_field(show.palette[fi]),
deep_field(show.palette[(fi + 1) % 4]),
)
}
fn rotating_gate(slot: f32, mt: f32, period_beats: f32, density: f32) -> f32 {
if density <= 0.0 {
return 0.0;
}
if density >= 1.0 {
return 1.0;
}
let x = (mt / period_beats + slot).rem_euclid(1.0);
let tri = 1.0 - (2.0 * x - 1.0).abs();
smooth01(1.0 - density - 0.09, 1.0 - density + 0.09, tri)
}
fn soft_k(k: f32) -> f32 {
2.2 * (k / 2.2).tanh()
}
fn lerp_emissive(cur: LinearRgba, target: LinearRgba, t: f32) -> LinearRgba {
LinearRgba::new(
cur.red + (target.red - cur.red) * t,
cur.green + (target.green - cur.green) * t,
cur.blue + (target.blue - cur.blue) * t,
1.0,
)
}
fn kick_env(music: &Music) -> f32 {
if music.playing {
(-music.beat_phase * 5.5).exp()
} else {
0.0
}
}
const BEAM_GEOM: [(f32, f32); 3] = [(1.55, 40.0), (1.40, 44.0), (1.25, 34.0)];
const BEAM_LAYER_ALPHA: [f32; 3] = [0.030, 0.062, 0.105];
const BEAM_LAYER_RADIUS: [f32; 3] = [0.36, 0.23, 0.13];
const BEAM_LAYER_HDR: [f32; 3] = [0.38, 0.72, 1.25];
const HAZE_MOTES_PER_BEAM: usize = 8; // rodada 5: metade (quantidade)
const SPOT_ALPHA: f32 = 0.09;
const STREAK_ALPHA: f32 = 0.045;
const LASER_CORE_RADIUS: f32 = 0.040;
const LASER_GLOW_RADIUS: f32 = 0.15;
#[derive(Component)]
struct LaserPivot {
idx: usize,
mat: Handle<StandardMaterial>,
glow_mat: Handle<StandardMaterial>,
lens_mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct VolBeam {
idx: usize,
layer_mats: [Handle<StandardMaterial>; 3],
haze_mat: Handle<StandardMaterial>,
lens_mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct VolAttached;
#[derive(Component)]
struct HaloAttached;
#[derive(Component)]
struct BlinderHalo {
idx: usize,
mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct BeamSpot {
idx: usize,
kind: u8,
mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct LaserSpot {
idx: usize,
mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct HazeMote {
beam: usize,
dist: f32,
len: f32,
radius: f32,
ang: f32,
rad_frac: f32,
phase: f32,
speed: f32,
}
#[derive(Component)]
struct HazeLayer {
idx: usize,
mat: Handle<StandardMaterial>,
base_x: f32,
}
#[derive(Component)]
struct WashPool {
idx: usize,
mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct Co2Jet {
idx: usize,
mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct Particle {
vel: Vec3,
life: f32,
max_life: f32,
spin: Vec3,
phase: f32,
kind: u8,
}
#[derive(Resource, Clone, Copy)]
pub struct FieldColors {
pub field: [f32; 3],
pub accent: [f32; 3],
}
impl Default for FieldColors {
fn default() -> Self {
Self { field: [0.08, 0.32, 1.0], accent: [1.0, 0.08, 0.10] }
}
}
#[derive(Resource)]
struct BeamLit([bool; 36]);
impl Default for BeamLit {
fn default() -> Self {
Self([true; 36])
}
}
struct BeamCache([Option<(f32, u8, f32, f32, f32, f32, f32)>; 36]);
impl Default for BeamCache {
fn default() -> Self {
Self([None; 36])
}
}
pub struct LightPlugin;
impl Plugin for LightPlugin {
fn build(&self, app: &mut App) {
app.init_resource::<LightShow>()
.init_resource::<FieldColors>()
.init_resource::<BeamLit>()
.add_systems(Startup, spawn_light_rig)
.add_systems(
Update,
(
attach_volumetric,
light_director,
beams_and_lasers,
led_chase_and_blinders,
screen_procedural,
fx_particles,
haze_motes,
camera_director,
)
.chain()
.after(crate::music::update_music),
);
}
}
fn hash01(n: f32) -> f32 {
let x = (n * 127.1).sin() * 43758.547;
x - x.floor()
}
fn smooth01(a: f32, b: f32, x: f32) -> f32 {
let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
t * t * (3.0 - 2.0 * t)
}
fn value_noise(x: f32, y: f32, seed: f32) -> f32 {
let (xi, yi) = (x.floor(), y.floor());
let (xf, yf) = (x - xi, y - yi);
let u = xf * xf * (3.0 - 2.0 * xf);
let v = yf * yf * (3.0 - 2.0 * yf);
let h = |i: f32, j: f32| hash01(i * 17.0 + j * 131.0 + seed * 57.0);
let a = h(xi, yi) + (h(xi + 1.0, yi) - h(xi, yi)) * u;
let b = h(xi, yi + 1.0) + (h(xi + 1.0, yi + 1.0) - h(xi, yi + 1.0)) * u;
a + (b - a) * v
}
fn radial_image(size: u32, profile: impl Fn(f32, f32) -> f32) -> Image {
let mut data = Vec::with_capacity((size * size * 4) as usize);
for y in 0..size {
for x in 0..size {
let u = x as f32 / (size - 1) as f32 * 2.0 - 1.0;
let v = y as f32 / (size - 1) as f32 * 2.0 - 1.0;
let r = (u * u + v * v).sqrt(); // 0 centro, 1 borda
let theta = v.atan2(u);
let a = profile(r, theta).clamp(0.0, 1.0);
data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
}
}
Image::new(
Extent3d {
width: size,
height: size,
depth_or_array_layers: 1,
},
TextureDimension::D2,
data,
TextureFormat::Rgba8UnormSrgb,
RenderAssetUsages::default(),
)
}
fn beam_texture(variant: usize) -> Image {
let v = variant as f32;
axial_image(move |u, t| {
let axial = (-2.35 * t).exp() + 0.35 * (-9.0 * t).exp();
let end = 1.0 - smooth01(0.86, 1.0, t);
let streak = 1.0
+ smooth01(0.03, 0.20, t)
* 0.13
* (u * PI * 2.0 * (9.0 + v * 2.0) + t * 14.0 + v * 2.1).sin();
axial * end * streak
})
}
fn laser_texture() -> Image {
axial_image(|u, t| {
(-0.55 * t).exp() // rodada 5: ponta do laser dissolve (era -0.28)
* (1.0 - smooth01(0.88, 1.0, t))
* (0.94 + 0.06 * (u * PI * 6.0 + t * 20.0).sin())
})
}
fn axial_image(profile: impl Fn(f32, f32) -> f32) -> Image {
let size = 256u32;
let mut data = Vec::with_capacity((size * size * 4) as usize);
for y in 0..size {
let t = y as f32 / (size - 1) as f32; // 0 fonte, 1 ponta
for x in 0..size {
let u = x as f32 / size as f32;
let a = profile(u, t).clamp(0.0, 1.0);
data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
}
}
Image::new(
Extent3d {
width: size,
height: size,
depth_or_array_layers: 1,
},
TextureDimension::D2,
data,
TextureFormat::Rgba8UnormSrgb,
RenderAssetUsages::default(),
)
}
fn beam_cone_mesh(radius: f32, len: f32) -> Mesh {
const SEGMENTS: usize = 20;
const RINGS: [f32; 8] = [0.0, 0.06, 0.14, 0.25, 0.40, 0.58, 0.78, 1.0];
let mut positions = Vec::new();
let mut normals = Vec::new();
let mut uvs = Vec::new();
let mut indices = Vec::new();
for (ring, t) in RINGS.iter().enumerate() {
let r = 0.05 + (radius - 0.05) * t;
for seg in 0..=SEGMENTS {
let u = seg as f32 / SEGMENTS as f32;
let ang = u * PI * 2.0;
positions.push([ang.cos() * r, -len * t, ang.sin() * r]);
let n = Vec3::new(ang.cos(), radius / len, ang.sin()).normalize();
normals.push(n.to_array());
uvs.push([u, *t]);
if ring > 0 && seg < SEGMENTS {
let a = ((ring - 1) * (SEGMENTS + 1) + seg) as u32;
let b = a + (SEGMENTS + 1) as u32;
indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
}
}
}
let mut mesh = Mesh::new(
PrimitiveTopology::TriangleList,
RenderAssetUsages::default(),
);
mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
mesh.insert_indices(Indices::U32(indices));
mesh
}
fn gobo_texture() -> Image {
radial_image(256, |r, theta| {
if r >= 1.0 {
return 0.0;
}
let base = (1.0 - r * r).powf(1.6);
let pattern = 0.62 + 0.38 * (theta * 7.0 + r * 10.0).sin();
let rings = 0.78 + 0.22 * (r * 22.0).sin();
base * pattern * rings + 0.55 * (-r * r * 7.0).exp()
})
}
fn glow_texture() -> Image {
radial_image(128, |r, _| (-r * r * 3.2).exp())
}
fn pool_texture() -> Image {
radial_image(128, |r, _| {
if r >= 1.0 {
0.0
} else {
(1.0 - r * r).powi(2)
}
})
}
fn haze_texture(seed: f32) -> Image {
let size = 256u32;
let mut data = Vec::with_capacity((size * size * 4) as usize);
for y in 0..size {
for x in 0..size {
let u = x as f32 / size as f32;
let v = y as f32 / size as f32;
let n = 0.55 * value_noise(u * 5.0, v * 5.0, seed)
+ 0.30 * value_noise(u * 11.0, v * 11.0, seed + 3.0)
+ 0.15 * value_noise(u * 23.0, v * 23.0, seed + 7.0);
let dx = u * 2.0 - 1.0;
let dy = v * 2.0 - 1.0;
let edge = (1.0 - (dx * dx + dy * dy)).clamp(0.0, 1.0);
let a = ((n - 0.44) * 1.6).clamp(0.0, 1.0) * edge * edge; // rodada 5: cobertura menor
data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
}
}
Image::new(
Extent3d {
width: size,
height: size,
depth_or_array_layers: 1,
},
TextureDimension::D2,
data,
TextureFormat::Rgba8UnormSrgb,
RenderAssetUsages::default(),
)
}
fn additive_mat(tex: Handle<Image>, alpha: f32) -> StandardMaterial {
StandardMaterial {
base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha),
base_color_texture: Some(tex),
unlit: true,
alpha_mode: AlphaMode::Add,
cull_mode: None,
fog_enabled: false,
..default()
}
}
fn additive_plain(alpha: f32) -> StandardMaterial {
StandardMaterial {
base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha),
unlit: true,
alpha_mode: AlphaMode::Add,
cull_mode: None,
fog_enabled: false,
..default()
}
}
const ADDITIVE_HIDE_EPS: f32 = 0.0004;
fn set_additive(
materials: &mut Assets<StandardMaterial>,
handle: &Handle<StandardMaterial>,
c: [f32; 3],
hdr_k: f32,
alpha: f32,
lerp_k: f32,
) -> f32 {
let Some(m) = materials.get(handle) else {
return 0.0;
};
let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
let cur = m.base_color.to_linear();
let target_e = (lin.red * hdr_k).max(lin.green * hdr_k).max(lin.blue * hdr_k);
let cur_e = cur.red.max(cur.green).max(cur.blue);
let k = if target_e >= cur_e { 1.0 } else { lerp_k };
let l = |a: f32, b: f32| a + (b - a) * k;
let next = [
l(cur.red, lin.red * hdr_k),
l(cur.green, lin.green * hdr_k),
l(cur.blue, lin.blue * hdr_k),
l(cur.alpha, alpha),
];
let delta = (next[0] - cur.red)
.abs()
.max((next[1] - cur.green).abs())
.max((next[2] - cur.blue).abs())
.max((next[3] - cur.alpha).abs());
if delta > 0.0004 {
if let Some(mut m) = materials.get_mut(handle) {
m.base_color = Color::linear_rgba(next[0], next[1], next[2], next[3]);
}
next[0].max(next[1]).max(next[2]) * next[3]
} else {
cur_e * cur.alpha
}
}
fn set_emissive(
materials: &mut Assets<StandardMaterial>,
handle: &Handle<StandardMaterial>,
target: LinearRgba,
) {
let Some(m) = materials.get(handle) else {
return;
};
let cur = m.base_color.to_linear();
let delta = (target.red - cur.red)
.abs()
.max((target.green - cur.green).abs())
.max((target.blue - cur.blue).abs());
if delta > 0.0015 {
if let Some(mut m) = materials.get_mut(handle) {
m.base_color = Color::linear_rgba(target.red, target.green, target.blue, target.alpha);
}
}
}
fn set_vis(vis: &mut Visibility, want: Visibility) {
if *vis != want {
*vis = want;
}
}
fn spawn_light_rig(
mut commands: Commands,
mut meshes: ResMut<Assets<Mesh>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
) {
let stage_z = -30.0;
let laser_tex = images.add(laser_texture());
let gobo_tex = images.add(gobo_texture());
let pool_tex = images.add(pool_texture());
let unit_plane = meshes.add(Cuboid::new(1.0, 0.02, 1.0));
let laser_glow_mesh = meshes.add(beam_cone_mesh(LASER_GLOW_RADIUS, 66.0));
let laser_core_mesh = meshes.add(beam_cone_mesh(LASER_CORE_RADIUS, 66.0));
let laser_lens_mesh = meshes.add(Sphere::new(0.22).mesh().uv(10, 8));
for i in 0..18 {
let x = -34.0 + i as f32 * 4.0;
let mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
let glow_mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
let lens_mat = materials.add(additive_plain(0.0));
commands
.spawn((
LaserPivot {
idx: i,
mat: mat.clone(),
glow_mat: glow_mat.clone(),
lens_mat: lens_mat.clone(),
},
Transform::from_xyz(x, 30.1, stage_z + 1.8),
Visibility::default(),
))
.with_children(|p| {
p.spawn((
Mesh3d(laser_glow_mesh.clone()),
MeshMaterial3d(glow_mat),
Transform::default(),
));
p.spawn((
Mesh3d(laser_core_mesh.clone()),
MeshMaterial3d(mat),
Transform::default(),
));
p.spawn((
Mesh3d(laser_lens_mesh.clone()),
MeshMaterial3d(lens_mat),
Transform::default(),
));
});
let spot_mat = materials.add(additive_mat(gobo_tex.clone(), 0.0));
commands.spawn((
LaserSpot {
idx: i,
mat: spot_mat.clone(),
},
Mesh3d(unit_plane.clone()),
MeshMaterial3d(spot_mat),
Transform::from_xyz(x, 1.7, 0.0).with_scale(Vec3::new(1.6, 1.0, 1.6)),
Visibility::Hidden,
));
}
for i in 0..36 {
for kind in 0..2u8 {
let tex = if kind == 0 {
gobo_tex.clone()
} else {
pool_tex.clone()
};
let mat = materials.add(additive_mat(tex, 0.0));
commands.spawn((
BeamSpot {
idx: i,
kind,
mat: mat.clone(),
},
Mesh3d(unit_plane.clone()),
MeshMaterial3d(mat),
Transform::from_xyz(0.0, if kind == 0 { 0.95 } else { 0.075 }, 0.0),
Visibility::Hidden,
));
}
}
for (i, (x, y, z, base, range)) in [
(-14.0f32, 12.0f32, -8.0f32, 650_000.0f32, 55.0f32),
(14.0, 12.0, -8.0, 650_000.0, 55.0),
(-22.0, 7.0, 36.0, 150_000.0, 42.0),
(22.0, 7.0, 36.0, 150_000.0, 42.0),
]
.into_iter()
.enumerate()
{
commands.spawn((
PointLight {
color: Color::srgb(0.08, 0.32, 1.0), // rodada 5: nasce azul, não magenta
intensity: base,
range,
..default()
},
WashLight {
base_intensity: base,
idx: 3 + i,
},
Transform::from_xyz(x, y, z),
));
}
for (i, (y, w, d)) in [(3.4f32, 42.0f32, 27.0f32), (6.5, 50.0, 32.0), (10.0, 58.0, 36.0)]
.into_iter()
.enumerate()
{
let tex = images.add(haze_texture(i as f32 * 11.0 + 1.0));
let mat = materials.add(additive_mat(tex, 0.0));
commands.spawn((
HazeLayer {
idx: i,
mat: mat.clone(),
base_x: 0.0,
},
Mesh3d(unit_plane.clone()),
MeshMaterial3d(mat),
Transform::from_xyz(0.0, y, -2.0).with_scale(Vec3::new(w, 1.0, d)),
Visibility::default(),
));
}
for (i, x) in [-14.0f32, 14.0].into_iter().enumerate() {
let mat = materials.add(additive_mat(pool_tex.clone(), 0.0));
commands.spawn((
WashPool {
idx: i,
mat: mat.clone(),
},
Mesh3d(unit_plane.clone()),
MeshMaterial3d(mat),
Transform::from_xyz(x, 0.085, -4.0).with_scale(Vec3::new(32.0, 1.0, 19.0)),
Visibility::default(),
));
}
for (i, x) in [-28.0f32, -14.0, 14.0, 28.0].into_iter().enumerate() {
let mat = materials.add(StandardMaterial {
base_color: Color::linear_rgba(1.05, 1.12, 1.30, 0.0),
unlit: true,
alpha_mode: AlphaMode::Blend,
cull_mode: None,
fog_enabled: false,
..default()
});
commands.spawn((
Co2Jet {
idx: i,
mat: mat.clone(),
},
Mesh3d(meshes.add(Cone::new(1.15, 7.5).mesh().resolution(14))),
MeshMaterial3d(mat),
Transform::from_xyz(x, 2.6, stage_z + 9.0)
.with_rotation(Quat::from_rotation_x(PI))
.with_scale(Vec3::new(1.0, 0.01, 1.0)),
Visibility::Hidden,
));
}
let confetti_mesh = meshes.add(Cuboid::new(0.15, 0.02, 0.10));
let confetti_colors: [[f32; 3]; 8] = [
[1.0, 0.25, 0.55],
[0.15, 0.85, 1.0],
[1.0, 0.80, 0.20],
[0.45, 0.30, 1.0],
[0.25, 1.0, 0.60],
[1.0, 0.55, 0.15],
[0.95, 0.95, 1.0],
[0.95, 0.30, 0.85],
];
let confetti_mats: Vec<_> = confetti_colors
.iter()
.map(|c| {
materials.add(StandardMaterial {
base_color: Color::srgb(c[0], c[1], c[2]),
emissive: emissive(*c, 1.15),
cull_mode: None,
..default()
})
})
.collect();
for i in 0..600 {
commands.spawn((
Particle {
vel: Vec3::ZERO,
life: 0.0,
max_life: 1.0,
spin: Vec3::ZERO,
phase: i as f32 * 0.37,
kind: 0,
},
Mesh3d(confetti_mesh.clone()),
MeshMaterial3d(confetti_mats[i % 8].clone()),
Transform::from_xyz(0.0, -10.0, 0.0),
Visibility::Hidden,
));
}
let spark_mesh = meshes.add(Sphere::new(0.14).mesh().uv(8, 6));
let spark_mats: Vec<_> = confetti_colors[..4]
.iter()
.map(|c| {
materials.add(StandardMaterial {
base_color: {
let e = emissive(*c, 3.5);
Color::linear_rgba(e.red, e.green, e.blue, 1.0)
},
unlit: true,
fog_enabled: false,
..default()
})
})
.collect();
for i in 0..300 {
commands.spawn((
Particle {
vel: Vec3::ZERO,
life: 0.0,
max_life: 1.0,
spin: Vec3::ZERO,
phase: i as f32 * 0.53,
kind: 1,
},
Mesh3d(spark_mesh.clone()),
MeshMaterial3d(spark_mats[i % 4].clone()),
Transform::from_xyz(0.0, -10.0, 0.0),
Visibility::Hidden,
));
}
}
fn attach_volumetric(
mut commands: Commands,
mut meshes: ResMut<Assets<Mesh>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
beams: Query<(Entity, &BeamPivot, Option<&Children>), Without<VolAttached>>,
blinders: Query<(Entity, &BlinderMat), Without<HaloAttached>>,
) {
if beams.is_empty() && blinders.is_empty() {
return;
}
let beam_texes: Vec<Handle<Image>> =
(0..4).map(|v| images.add(beam_texture(v))).collect();
let glow_tex = images.add(glow_texture());
let mote_mesh = meshes.add(Sphere::new(0.13).mesh().uv(6, 4));
let lens_mesh = meshes.add(Sphere::new(0.40).mesh().uv(12, 9));
let layer_meshes_by_row: [[Handle<Mesh>; 3]; 3] = std::array::from_fn(|row| {
let (radius, len) = BEAM_GEOM[row];
std::array::from_fn(|layer| {
meshes.add(beam_cone_mesh(radius * BEAM_LAYER_RADIUS[layer], len))
})
});
let halo_plane = meshes.add(Cuboid::new(4.2, 4.2, 0.02));
for (entity, beam, children) in &beams {
if let Some(children) = children {
for child in children.iter() {
commands.entity(child).despawn();
}
}
let (radius, len) = BEAM_GEOM[(beam.row as usize).min(2)];
let tex = beam_texes[beam.idx % 4].clone();
let layer_mats: [Handle<StandardMaterial>; 3] = [
materials.add(additive_mat(tex.clone(), 0.0)),
materials.add(additive_mat(tex.clone(), 0.0)),
materials.add(additive_mat(tex.clone(), 0.0)),
];
let haze_mat = materials.add(additive_plain(0.0));
let lens_mat = materials.add(additive_plain(0.0));
let layer_meshes = layer_meshes_by_row[(beam.row as usize).min(2)].clone();
let idx = beam.idx;
commands.entity(entity).insert(VolAttached).with_children(|p| {
p.spawn((
VolBeam {
idx,
layer_mats: layer_mats.clone(),
haze_mat: haze_mat.clone(),
lens_mat: lens_mat.clone(),
},
Transform::default(),
Visibility::default(),
))
.with_children(|v| {
for (layer, mesh) in layer_meshes.into_iter().enumerate() {
v.spawn((
Mesh3d(mesh),
MeshMaterial3d(layer_mats[layer].clone()),
Transform::default(),
));
}
v.spawn((
Mesh3d(lens_mesh.clone()),
MeshMaterial3d(lens_mat.clone()),
Transform::default(),
));
for m in 0..HAZE_MOTES_PER_BEAM {
let seed = idx as f32 * 31.7 + m as f32 * 7.13;
let dist = 3.0 + hash01(seed) * (len * 0.82);
v.spawn((
HazeMote {
beam: idx,
dist,
len,
radius,
ang: hash01(seed + 1.0) * PI * 2.0,
rad_frac: hash01(seed + 2.0).sqrt() * 0.85,
phase: hash01(seed + 3.0) * PI * 2.0,
speed: 0.5 + hash01(seed + 4.0),
},
Mesh3d(mote_mesh.clone()),
MeshMaterial3d(haze_mat.clone()),
Transform::from_xyz(0.0, -dist, 0.0),
));
}
});
});
}
for (entity, blinder) in &blinders {
let mat = materials.add(additive_mat(glow_tex.clone(), 0.0));
let idx = blinder.idx;
commands
.entity(entity)
.insert(HaloAttached)
.with_children(|p| {
for rot in [0.0f32, PI / 2.0] {
p.spawn((
BlinderHalo {
idx,
mat: mat.clone(),
},
Mesh3d(halo_plane.clone()),
MeshMaterial3d(mat.clone()),
Transform::default()
.with_rotation(Quat::from_rotation_y(rot)),
));
}
});
}
}
fn haze_motes(
time: Res<Time>,
lit: Res<BeamLit>,
mut motes: Query<(&HazeMote, &mut Transform)>,
) {
let t = time.elapsed_secs();
for (mote, mut tr) in &mut motes {
if !lit.0[mote.beam.min(35)] {
continue;
}
let travel = (mote.dist + t * mote.speed * 1.4) % (mote.len * 0.88);
let dist = 2.0 + travel;
let cone_r = mote.radius * (dist / mote.len);
let ang = mote.ang + t * 0.05 * mote.speed;
let sway = (t * 0.6 + mote.phase).sin() * 0.18;
let (sin_ang, cos_ang) = ang.sin_cos();
tr.translation = Vec3::new(
cos_ang * cone_r * mote.rad_frac + sway,
-dist,
sin_ang * cone_r * mote.rad_frac,
);
let fade = smooth01(2.0, 7.0, dist)
* (1.0 - smooth01(mote.len * 0.62, mote.len * 0.90, dist));
let s = (0.7 + mote.rad_frac) * fade.max(0.001);
tr.scale = Vec3::splat(s);
}
}
fn light_director(
time: Res<Time>,
keys: Res<ButtonInput<KeyCode>>,
mut music: ResMut<Music>,
mut show: ResMut<LightShow>,
mut field_colors_res: ResMut<FieldColors>,
) {
let dt = time.delta_secs().min(0.05);
let now = time.elapsed_secs();
let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
let ek = if energy > show.smooth_energy { dt * 14.0 } else { dt * 2.0 }; // 8.2 ataque rapido
show.smooth_energy += (energy - show.smooth_energy) * ek.min(1.0);
for (key, idx) in [
(KeyCode::Digit1, 0usize),
(KeyCode::Digit2, 1),
(KeyCode::Digit3, 2),
(KeyCode::Digit4, 3),
] {
if keys.just_pressed(key) {
show.preset = idx;
}
}
if keys.just_pressed(KeyCode::KeyC) {
show.cam_auto = !show.cam_auto;
show.cam_since_beat = music.beat_total;
if show.cam_auto {
show.cam_hold_until_beat = -1000.0;
show.cam_plan_dur_beats = 0.0;
}
}
if keys.just_pressed(KeyCode::KeyV) {
show.cam_prev_shot = show.cam_shot;
show.cam_shot = (show.cam_shot + 1) % SHOTS.len();
show.cam_trans = 0.0;
show.cam_trans_dur_beats = 2.0;
show.cam_capture_from = true;
show.cam_since_beat = music.beat_total;
show.cam_plan_dur_beats = 32.0;
show.cam_pending = None;
show.cam_frozen_pose = None;
if show.cam_auto {
show.cam_hold_until_beat = music.beat_total + 32.0;
}
}
let preset = &PRESETS[show.preset];
let k = (dt * 9.0).min(1.0); // 8.2 preset assenta no beat
for i in 0..4 {
show.palette[i] = mix(show.palette[i], preset.palette[i], k);
}
if music.fired(CueKind::BlackoutStart) {
show.locked_drop_beat = music.next_drop_target.or(Some(music.beat_total + 2.0));
}
if music.fired(CueKind::BarBoundary) {
show.chase_offset *= 0.5; // chase realinha ao grid
}
if music.snare_edge {
show.chase_offset = (show.chase_offset + 0.125).min(0.5);
}
show.snare_env = (show.snare_env * (-dt * 7.0).exp()).max(music.instruments.snare);
if music.impact_edge && !music.drop_edge {
show.impact_beat = music.beat_total;
show.silence_k = 1.0;
if now > show.strobe_cooldown_until {
show.strobe_until_beat = music.beat_total + 2.0;
show.strobe_cooldown_until = now + 12.0;
}
}
if music.drop_edge {
show.locked_drop_beat = None;
show.silence_k = 1.0; // drop saindo do silêncio explode já
show.drop_until_beat = music.beat_total + 16.0;
show.impact_beat = music.beat_total;
if now > show.fx_cooldown_until {
show.pending_confetti = true;
show.fx_cooldown_until = now + 6.0;
}
show.co2_until_beat = music.beat_total + 2.0;
show.co2_cooldown_until_beat = music.beat_total + 16.0;
if energy > 0.68 && now > show.firework_cooldown_until {
show.pending_fireworks = true;
show.firework_cooldown_until = now + 10.0;
}
if now > show.strobe_cooldown_until {
show.strobe_until_beat = music.beat_total + 4.0;
show.strobe_cooldown_until = now + 12.0;
}
}
let st_now = show_state(&music, &show);
let (fc, ac) = field_colors(&show, &music, st_now);
field_colors_res.field = fc;
field_colors_res.accent = ac;
if show.locked_drop_beat
.map(|t| music.beat_total - t > 0.5 || t - music.beat_total > 8.5)
.unwrap_or(false)
{
show.locked_drop_beat = None; // passou ou seek p/ longe
}
let remaining = show.locked_drop_beat
.map(|t| t - music.beat_total)
.or_else(|| music.drop_beats_remaining());
show.blackout = match remaining {
Some(b) if music.playing && st_now != Show::Drop && b > 0.0 && b <= 2.0 => {
let x = 1.0 - b / 2.0;
x * x * (3.0 - 2.0 * x)
}
_ => 0.0,
};
show.pre_drop = match remaining {
Some(b) if music.playing && st_now != Show::Drop && b > 2.0 && b <= 8.0 => {
1.0 - (b - 2.0) / 6.0
}
_ => 0.0,
};
{
let target = match music.silence_stage { 2 => 0.03, 1 => 0.35, _ => 1.0 };
let rate = if target < show.silence_k {
if music.silence_stage >= 2 { 25.0 } else { 5.0 }
} else { 14.0 };
show.silence_k += (target - show.silence_k) * (1.0 - (-dt * rate).exp());
}
show.master = (1.0 - 0.97 * show.blackout)
* show.silence_k
* music.hand.deck_k()
* music.hand.filter_k();
let since_impact = music.beat_total - show.impact_beat;
show.impact = if music.playing && since_impact >= 0.0 {
(-since_impact * 1.7).exp()
} else {
0.0
};
if music.fired(CueKind::PhraseBoundary)
&& !music.silence
&& energy > 0.82
&& music.beat_total > show.co2_cooldown_until_beat
&& music.playing
{
show.co2_until_beat = music.beat_total + 1.5;
show.co2_cooldown_until_beat = music.beat_total + 32.0;
}
let cam_mode = if !show.cam_auto {
"manual"
} else if music.beat_total < show.cam_hold_until_beat {
"diretor pausado"
} else {
"diretor"
};
let hud_key = (show.preset, cam_mode, show.cam_shot);
if show.hud_extra_key != hud_key {
show.hud_extra_key = hud_key;
music.hud_extra = format!(
"{} · câmera {}: {}",
PRESETS[show.preset].name,
cam_mode,
SHOTS[show.cam_shot].name
);
}
}
#[derive(Clone, Copy, PartialEq)]
enum LaserPattern {
Fan,
Sweep,
Tunnel,
CrossX,
Parallel,
Wave,
Scan,
}
struct LaserFigure {
target: Vec3,
gate: f32,
pulse: f32,
}
fn laser_segment(st: Show) -> (f32, f32, &'static [LaserPattern]) {
use LaserPattern::*;
match st {
Show::Idle => (32.0, 2.0, &[Scan, Fan]),
Show::Low => (16.0, 1.0, &[Scan, Fan, Sweep, Fan]),
Show::Breakdown => (16.0, 1.0, &[Scan, Fan, Scan, Tunnel]),
Show::Groove => (16.0, 0.5, &[Fan, CrossX, Sweep, Parallel]),
Show::Buildup => (
4.0,
0.35,
&[Fan, CrossX, Sweep, Tunnel, Fan, Wave, CrossX, Parallel],
),
Show::High => (8.0, 0.5, &[CrossX, Fan, Wave, Sweep, Tunnel, Parallel]),
Show::Drop => (
4.0,
0.35,
&[Parallel, CrossX, Fan, Sweep, Tunnel, Wave, CrossX, Fan],
),
}
}
fn laser_pairs(st: Show, seg: i64, pat: LaserPattern) -> usize {
if pat == LaserPattern::Tunnel {
return 9;
}
match st {
Show::Idle | Show::Low => 3,
Show::Breakdown => 4,
Show::Groove => {
if pat == LaserPattern::Wave {
4
} else {
3
}
}
Show::Buildup => {
if seg.rem_euclid(4) >= 2 {
5
} else {
4
}
}
Show::High => 4,
Show::Drop => 6,
}
}
fn laser_pair_active(pairs: usize, pair: usize) -> bool {
match pairs {
3 => matches!(pair, 0 | 4 | 8),
4 => matches!(pair, 0 | 3 | 5 | 8),
5 => pair % 2 == 0, // 0, 2, 4, 6, 8
6 => matches!(pair, 0 | 2 | 3 | 5 | 6 | 8),
_ => true,
}
}
fn laser_period(pat: LaserPattern, st: Show) -> f32 {
use LaserPattern::*;
match (pat, st) {
(Fan, Show::Drop | Show::Buildup) => 4.0,
(Fan, Show::High) => 8.0,
(Fan, Show::Groove) => 8.0, // abre em 1 compasso, fecha em 1
(Fan, _) => 32.0,           // frase inteira abrindo/fechando
(Sweep, Show::Drop | Show::Buildup) => 4.0,
(Sweep, Show::High) => 8.0,
(Sweep, Show::Groove) => 16.0,
(Sweep, _) => 32.0,
(CrossX, Show::Drop | Show::Buildup) => 4.0,
(CrossX, Show::High) => 8.0,
(CrossX, _) => 16.0,
(Wave, Show::Drop | Show::Buildup) => 2.0,
(Wave, _) => 4.0,
(Tunnel, Show::Drop | Show::Buildup) => 16.0, // 1/4 de volta/compasso
(Tunnel, Show::High) => 32.0,
(Tunnel, _) => 64.0,
(Scan, _) => 32.0,
(Parallel, _) => 32.0,
}
}
#[allow(clippy::too_many_arguments)]
fn laser_pattern_figure(
pat: LaserPattern,
st: Show,
energy: f32,
seg: i64,
local: f32,
idx: usize,
u: f32,
pair: usize,
pre: (f32, f32, f32),
) -> LaserFigure {
use LaserPattern::*;
let amp = match st {
Show::Idle => 0.50,
Show::Low => 0.60,
Show::Breakdown => 0.70,
Show::Groove => 0.85,
Show::Buildup => 0.80 + energy * 0.45,
Show::High => 1.00,
Show::Drop => 1.10,
};
let dir = if seg.rem_euclid(4) >= 2 { -1.0 } else { 1.0 };
let (width_var, zbase, beat_env) = pre;
let period = laser_period(pat, st);
let pairs = laser_pairs(st, seg, pat);
let mut gate = if laser_pair_active(pairs, pair) { 1.0 } else { 0.0 };
let mut pulse = 1.0;
let target = match pat {
Fan => {
let open = 0.5 + 0.5 * (local / period * PI * 2.0).cos();
let w = (3.0 + (38.0 * amp * width_var - 3.0) * open) * u;
Vec3::new(
w,
9.0 + (1.7 - 9.0) * open, // fechado: estrela alta; aberto: na pista
2.0 + (zbase + u.abs() * 4.0 - 2.0) * open,
)
}
Sweep => {
let off = dir * 13.0 * amp * (local / period * PI * 2.0).cos();
Vec3::new(
u * 24.0 * amp * width_var + off,
2.2 + (1.0 - u.abs()) * 2.0,
zbase + u.abs() * 3.0,
)
}
Tunnel => {
gate *= 0.72; // 18 linhas: cada uma um pouco mais dim
let punch = match st {
Show::Drop | Show::Buildup => 0.16,
Show::High => 0.12,
_ => 0.05,
};
let r = 10.5 * amp * width_var * (1.0 - punch + punch * beat_env);
let th = idx as f32 / 18.0 * PI * 2.0
+ dir * (local / period) * PI * 2.0
+ seg as f32 * 0.7;
let (sin_th, cos_th) = th.sin_cos();
Vec3::new(cos_th * r * 1.35, 8.5 + sin_th * r * 0.62, zbase + 8.0)
}
CrossX => {
let w = 32.0 * amp * width_var
* (0.72 + 0.28 * (local / period * PI * 2.0).cos());
Vec3::new(
-u * w,
1.7 + (1.0 - u.abs()) * 3.5,
zbase + (1.0 - u.abs()) * 6.0 - u.abs() * 2.0,
)
}
Parallel => {
let floor_p = match st {
Show::Drop => 0.38,
Show::High | Show::Buildup => 0.50,
_ => 0.65,
};
pulse = floor_p + (1.0 - floor_p) * beat_env.powf(1.4);
if matches!(st, Show::Drop | Show::High) {
let beat = local.floor() as i64;
if (pair as i64 + beat).rem_euclid(2) == 1 {
pulse *= 0.55;
}
}
Vec3::new(
u * 28.0 * amp * width_var
+ dir * 2.0 * (local / period * PI * 2.0).sin(),
2.0,
zbase + 4.0,
)
}
Wave => {
let w = (local / period * PI * 2.0) - pair as f32 * 1.05;
let (sin_w, cos_w) = w.sin_cos(); // sin(w+PI/2) = cos(w)
pulse = 0.80 + 0.30 * sin_w.max(0.0);
Vec3::new(
u * 27.0 * amp * width_var + dir * 7.0 * amp * sin_w,
2.5 + 1.8 * cos_w,
zbase + 2.0,
)
}
Scan => {
let off = dir * 16.0 * (local / period * PI * 2.0).cos();
Vec3::new(u * 9.0 * width_var + off, 2.4, zbase + 6.0)
}
};
LaserFigure { target, gate, pulse }
}
fn laser_figure_at(
st: Show,
energy: f32,
mt: f32,
idx: usize,
u: f32,
pair: usize,
pre: [(f32, f32, f32); 2],
) -> LaserFigure {
let (len, morph, seq) = laser_segment(st);
let seg = (mt / len).floor() as i64;
let local = mt - seg as f32 * len;
let pat = seq[seg.rem_euclid(seq.len() as i64) as usize];
let cur = laser_pattern_figure(pat, st, energy, seg, local, idx, u, pair, pre[0]);
if local <= len - morph {
return cur;
}
let next_pat = seq[(seg + 1).rem_euclid(seq.len() as i64) as usize];
let next = laser_pattern_figure(
next_pat,
st,
energy,
seg + 1,
local - len,
idx,
u,
pair,
pre[1],
);
let k = smooth01(len - morph, len, local);
LaserFigure {
target: cur.target.lerp(next.target, k),
gate: cur.gate + (next.gate - cur.gate) * k,
pulse: cur.pulse + (next.pulse - cur.pulse) * k,
}
}
fn beams_and_lasers(
time: Res<Time>,
music: Res<Music>,
show: Res<LightShow>,
mut beams: Query<
(&BeamPivot, &mut Transform),
(Without<LaserPivot>, Without<BeamSpot>, Without<LaserSpot>),
>,
mut lasers: Query<
(&LaserPivot, &mut Transform, &mut Visibility),
(Without<BeamPivot>, Without<BeamSpot>, Without<LaserSpot>),
>,
mut vol_beams: Query<
(&VolBeam, &mut Visibility),
(Without<LaserPivot>, Without<BeamSpot>, Without<LaserSpot>),
>,
mut spots: Query<(&BeamSpot, &mut Transform, &mut Visibility), Without<LaserSpot>>,
mut laser_spots: Query<(&LaserSpot, &mut Transform, &mut Visibility), Without<BeamSpot>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut beam_lit: ResMut<BeamLit>,
mut beam_cache: Local<BeamCache>,
) {
let dt = time.delta_secs().min(0.05);
let t = time.elapsed_secs();
let mt = music.beat_total; // tempo musical (beats)
let st = show_state(&music, &show);
let energy = show.smooth_energy;
let preset = &PRESETS[show.preset];
let kick = kick_env(&music);
let rig_k = if music.silence { 0.0 } else { 1.0 };
let kick_i = music.instruments.kick;
let hat_i = music.instruments.hat;
let (rate, spread, depth, sweep_amp, beam_k) = match st {
Show::Idle => (0.06, 9.0, -4.0, 2.0, 0.42),
Show::Low | Show::Breakdown => (0.125, 14.0, -1.0, 3.0, 0.60),
Show::Groove => (0.25, 18.0, 2.0, 5.0, 1.00),
Show::Buildup => (
0.25 + energy * 0.55,
17.0 + energy * 7.0,
1.0 + energy * 5.0,
4.0 + energy * 3.0,
0.88 + energy * 0.62,
),
Show::High => (0.50, 22.0, 6.0, 7.0, 1.32),
Show::Drop => (0.50, 24.0, 8.0, 8.0, 1.58),
};
let master = show.master;
let impact = show.impact;
let beam_k = beam_k * master * (1.0 + 1.0 * impact); // rodada 4: impacto 1.5 -> 1.0 (soft_k já satura)
let (field, accent) = field_colors(&show, &music, st);
let rate = rate * preset.beam_rate;
let flip = if st == Show::Drop {
let cur = if music.bar().rem_euclid(2) == 1 { -1.0 } else { 1.0 };
let bar_phase = mt.rem_euclid(4.0);
-cur + 2.0 * cur * smooth01(0.0, 0.6, bar_phase)
} else {
1.0
};
let color_k = (dt * 11.0).min(1.0); // cor assenta rápido após o beat
let (beam_density, beam_period) = match st {
Show::Idle => (0.16, 16.0),
Show::Low | Show::Breakdown => (0.22, 16.0),
Show::Groove => (0.30, 8.0),
Show::Buildup => (0.38, 4.0),
Show::High => (0.42, 8.0),
Show::Drop => (0.50, 4.0),
};
let mut beam_state: [([f32; 3], f32, Vec3, Vec3, u8); 36] =
[([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y, 0); 36];
for (beam, mut tr) in &mut beams {
let pos = tr.translation;
let (u, pair, stagger, phase, slot) = match beam_cache
.0
.get(beam.idx)
.copied()
.flatten()
{
Some((px, row, u, pair, stagger, phase, slot))
if px == pos.x && row == beam.row =>
{
(u, pair, stagger, phase, slot)
}
_ => {
let u = match beam.row {
0 => pos.x / 30.0,
1 => pos.x / 34.0,
_ => pos.x / 33.0,
}
.clamp(-1.0, 1.0);
let pair = (pos.x.abs() * 0.25).round();
let stagger = hash01(pair * 13.7 + beam.row as f32 * 7.3) - 0.5;
let phase = pair * 0.55 + beam.row as f32 * 1.7;
let slot = (pair * 0.381_966 + beam.row as f32 * 0.618_034).fract();
if beam.idx < 36 {
beam_cache.0[beam.idx] =
Some((pos.x, beam.row, u, pair, stagger, phase, slot));
}
(u, pair, stagger, phase, slot)
}
};
let _ = pair;
let (sin_sweep, cos_sweep) = (mt * PI * rate * 2.0 + phase).sin_cos();
let sweep = sin_sweep * sweep_amp + (t * 0.30 + beam.phase).sin() * 1.2;
let breathe = cos_sweep * 2.5;
let mut target = match beam.row {
0 => Vec3::new(
flip * (-u * spread + sweep),
1.2 + (stagger + 0.5) * 2.0,
depth + stagger * 14.0 - u.abs() * 7.0 + breathe,
),
1 => Vec3::new(
flip * (-u * spread * 1.12 + sweep),
2.2 + (stagger + 0.5) * 2.0,
depth + 5.0 + stagger * 12.0 - u.abs() * 6.0 + breathe,
),
_ => Vec3::new(
u * spread * 0.95 + sweep * 0.6,
30.0 + (stagger + 0.5) * 10.0,
-4.0 + depth * 0.35 + stagger * 6.0,
),
};
if show.pre_drop > 0.0 {
let center = Vec3::new(u * 6.0, 8.0 + stagger * 4.0, 4.0);
target = target.lerp(center, show.pre_drop * 0.30);
}
let dir = (target - pos).normalize();
tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, dir);
let grad = (u.abs() * 0.03 + music.hand.gradient(u)).clamp(0.0, 0.9);
let mut c = mix(field, accent, grad);
if st == Show::Drop && beam.idx % 3 == 0 {
c = mix(c, [1.0, 0.98, 0.95], kick * kick * kick * 0.05);
}
let gate = rotating_gate(slot, mt, beam_period, beam_density);
let row_k = if beam.row == 2 && !matches!(st, Show::High | Show::Drop) {
0.35
} else {
1.0
};
let k = beam_k * rig_k * gate * row_k * (0.78 + 0.30 * kick + 0.35 * kick_i);
if beam.idx < 36 {
beam_state[beam.idx] = (c, k, pos, dir, beam.row);
}
}
for (vol, mut vis) in &mut vol_beams {
let (c, k, _, _, _) = beam_state[vol.idx.min(35)];
let ks = soft_k(k); // joelho: drop/impacto sem clip pastel
let kn = (ks / 2.2).clamp(0.0, 1.0);
let layer_colors = [c, mix(c, [1.0, 0.98, 0.95], 0.04), mix(c, [1.0, 0.98, 0.95], 0.10)];
let mut contrib = 0.0f32;
for layer in 0..3 {
contrib = contrib.max(set_additive(
&mut materials,
&vol.layer_mats[layer],
layer_colors[layer],
BEAM_LAYER_HDR[layer] * ks,
BEAM_LAYER_ALPHA[layer] * (0.45 + 0.55 * kn), // rodada 5: piso menor ainda
color_k,
));
}
contrib = contrib.max(set_additive(
&mut materials,
&vol.lens_mat,
mix(c, [1.0, 0.97, 0.92], 0.10),
0.85 * ks,
0.38,
color_k,
));
contrib = contrib.max(set_additive(
&mut materials,
&vol.haze_mat,
c,
0.30 * ks,
0.07 * (0.50 + 0.50 * kn),
color_k,
));
let lit = contrib > ADDITIVE_HIDE_EPS;
set_vis(
&mut vis,
if lit {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
beam_lit.0[vol.idx.min(35)] = lit;
}
for (spot, mut tr, mut vis) in &mut spots {
let (c, k, pos, dir, row) = beam_state[spot.idx.min(25)];
let ks = soft_k(k);
let kn = (ks / 2.2).clamp(0.0, 1.0);
if spot.kind == 1 && row == 2 {
set_vis(&mut vis, Visibility::Hidden); // feixe de chão: sem streak
continue;
}
let target_y = if spot.kind == 0 { 1.45 } else { 0.075 };
let (hit, dist, elong) = if dir.y < -0.08 {
let d = (target_y - pos.y) / dir.y;
(
pos + dir * d,
d,
(1.0 / (-dir.y)).clamp(1.0, 2.6),
)
} else {
(Vec3::new(pos.x, target_y, pos.z), 14.0, 1.0)
};
let edge = smooth01(46.0, 38.0, hit.x.abs())
* smooth01(40.0, 32.0, hit.z.abs());
let dist_f = (26.0 / dist.max(1.0)).clamp(0.45, 1.25);
let (radius, _) = BEAM_GEOM[(row as usize).min(2)];
let spot_r = radius * (0.32 + dist * 0.016);
if spot.kind == 0 {
let azimuth = dir.x.atan2(dir.z);
let spin = (t * 0.35 + spot.idx as f32 * 1.7).sin() * 0.6;
tr.translation = Vec3::new(hit.x, target_y, hit.z);
tr.rotation = Quat::from_rotation_y(azimuth + spin);
tr.scale = Vec3::new(spot_r * 2.0, 1.0, spot_r * 2.0 * elong);
set_additive(
&mut materials,
&spot.mat,
c,
0.55 * ks * dist_f,
SPOT_ALPHA * (0.50 + 0.50 * kn) * edge,
color_k,
);
} else {
let len = spot_r * 2.6; // rodada 4: era 3.4
tr.translation = Vec3::new(hit.x, target_y, hit.z + len * 0.32);
tr.rotation = Quat::IDENTITY;
tr.scale = Vec3::new(spot_r * 1.1, 1.0, len);
set_additive(
&mut materials,
&spot.mat,
c,
0.35 * ks * dist_f,
STREAK_ALPHA * (0.50 + 0.50 * kn) * edge,
color_k,
);
}
set_vis(
&mut vis,
if edge > 0.01 && k > 0.02 {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
}
let (laser_k, env_floor) = match st {
Show::Idle => (0.10, 0.85),
Show::Low => (0.16, 0.80),
Show::Breakdown => (0.26, 0.78),
Show::Groove => (0.48, 0.55),
Show::Buildup => (0.36 + energy * 0.40, 0.62 - energy * 0.25),
Show::High => (0.72, 0.45),
Show::Drop => (0.90, 0.34),
};
let laser_mt = if music.playing { mt } else { t * 0.30 };
let (seg_len, _, _) = laser_segment(st);
let laser_seg = (laser_mt / seg_len).floor() as i64;
let phrase_k = match st {
Show::Buildup => 0.90 + 0.10 * laser_seg.rem_euclid(4) as f32,
Show::Drop => match laser_seg.rem_euclid(4) {
0 => 1.05,
3 => 1.12,
_ => 1.0,
},
_ => 1.0,
};
let env = env_floor + (1.0 - env_floor) * kick.powf(1.3);
let hat_k = 1.0 + 0.14 * (hat_i - 0.30);
let laser_k = laser_k * preset.laser_k * master * (1.0 + 0.7 * impact)
* phrase_k * env * (0.90 + 0.25 * kick_i) * hat_k
* music.hand.eq_high_k();
let mut laser_state: [([f32; 3], f32, Vec3, Vec3); 18] =
[([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y); 18];
let laser_local = laser_mt - laser_seg as f32 * seg_len;
let laser_pre: [(f32, f32, f32); 2] = std::array::from_fn(|j| {
let seg = laser_seg + j as i64;
let local = laser_local - j as f32 * seg_len;
(
0.92 + 0.16 * hash01(seg as f32 * 3.71 + 1.3),
depth + 10.0 + (hash01(seg as f32 * 7.13 + 4.1) - 0.5) * 4.0,
(-local.rem_euclid(1.0) * 5.5).exp(),
)
});
for (laser, mut tr, mut vis) in &mut lasers {
let pos = tr.translation;
let u = (pos.x / 34.0).clamp(-1.0, 1.0);
let pair = laser.idx.min(17 - laser.idx);
let fig = laser_figure_at(st, energy, laser_mt, laser.idx, u, pair, laser_pre);
let mut target = fig.target;
if show.pre_drop > 0.0 {
target = target.lerp(
Vec3::new(u * 3.0, 7.0, 4.0),
show.pre_drop * 0.85,
);
}
let dir = (target - pos).normalize();
tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, dir);
let accent_k = match st {
Show::Drop if laser_seg.rem_euclid(4) == 3 => match pair {
0 => 1.0,
1 => 0.35,
_ => 0.0,
},
Show::Buildup if laser_seg.rem_euclid(4) == 3 && pair == 0 => 0.55,
Show::High if laser_seg.rem_euclid(2) == 1 && pair == 0 => 0.60,
_ => 0.0,
};
let c = mix(
field,
accent,
(music.hand.gradient(u) * 0.8 + accent_k).clamp(0.0, 1.0),
);
let k = laser_k * rig_k * fig.gate * fig.pulse;
let ks = soft_k(k);
let kn = ks.clamp(0.0, 1.4);
let contrib = set_additive(&mut materials, &laser.mat, c, 1.05 * ks, 0.32 * kn, color_k)
.max(set_additive(
&mut materials,
&laser.glow_mat,
c,
0.22 * ks,
0.035 * kn,
color_k,
))
.max(set_additive(
&mut materials,
&laser.lens_mat,
mix(c, [1.0, 1.0, 1.0], 0.10),
0.65 * ks,
0.38,
color_k,
));
set_vis(
&mut vis,
if contrib > ADDITIVE_HIDE_EPS {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
if laser.idx < 18 {
laser_state[laser.idx] = (c, k, pos, dir);
}
}
for (spot, mut tr, mut vis) in &mut laser_spots {
let (c, k, pos, dir) = laser_state[spot.idx.min(17)];
if dir.y >= -0.08 || k < 0.03 {
set_vis(&mut vis, Visibility::Hidden);
continue;
}
let d = (1.7 - pos.y) / dir.y;
let hit = pos + dir * d;
let edge = smooth01(46.0, 38.0, hit.x.abs())
* smooth01(40.0, 32.0, hit.z.abs());
tr.translation = Vec3::new(hit.x, 1.7, hit.z);
set_additive(
&mut materials,
&spot.mat,
c,
0.50 * soft_k(k), // rodada 6: era 0.65
0.12 * soft_k(k).clamp(0.0, 1.4) * edge, // era 0.16
color_k,
);
set_vis(
&mut vis,
if edge > 0.01 {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
}
}
fn led_chase_and_blinders(
time: Res<Time>,
music: Res<Music>,
show: Res<LightShow>,
leds: Query<&LedPulseMat>,
blinders: Query<&BlinderMat>,
mut halos: Query<
(&BlinderHalo, &mut Visibility),
(Without<WashPool>, Without<HazeLayer>),
>,
mut pools: Query<
(&WashPool, &mut Visibility),
(Without<BlinderHalo>, Without<HazeLayer>),
>,
mut haze_layers: Query<
(&HazeLayer, &mut Transform, &mut Visibility),
(Without<BlinderHalo>, Without<WashPool>),
>,
mut wash: Query<(&WashLight, &mut PointLight)>,
mut materials: ResMut<Assets<StandardMaterial>>,
) {
let dt = time.delta_secs().min(0.05);
let st = show_state(&music, &show);
let energy = show.smooth_energy;
let preset = &PRESETS[show.preset];
let kick = kick_env(&music);
let mt = music.beat_total;
let subdiv = match st {
Show::Breakdown | Show::Low | Show::Idle => preset.chase_subdiv * 0.5,
Show::Drop => preset.chase_subdiv * 2.0,
_ => preset.chase_subdiv,
};
let chase_k = match st {
Show::Idle => 0.30,
Show::Low | Show::Breakdown => 0.45,
Show::Groove => 0.75,
Show::Buildup => 0.70 + energy * 0.40,
Show::High => 1.00,
Show::Drop => 1.25,
};
let master = show.master;
let impact = show.impact;
let chase_k = chase_k * master * (1.0 + 0.6 * impact);
let (field, accent) = field_colors(&show, &music, st);
let chase_mt = music.chase_beat + show.chase_offset;
let bass_i = music.instruments.bass;
let eq_low_k = music.hand.eq_low_k();
for led in &leds {
let pos = (chase_mt * subdiv - led.order * 0.25).fract();
let wave = (1.0 - pos).powi(3);
let (target, uv_y): (LinearRgba, Option<f32>) = match led.kind {
0 => {
let c = if (led.order as usize) % 7 == 6 {
accent
} else {
field
};
let k = (0.35 + 1.4 * wave) * chase_k + 0.25 * kick * master
+ 0.80 * show.snare_env * master;
(emissive(c, k), None) // 8.2: ataque no beat, sem lerp
}
1 => {
let uv_y = (chase_mt * subdiv * 0.25 + led.order * 0.13).fract();
let c = mix([1.0, 1.0, 1.0], field, 0.82); // rodada 3: asa na cor do campo, não pastel
let k = (0.50 + 0.55 * wave) * chase_k
* (0.65 + 0.75 * bass_i) * eq_low_k.clamp(0.15, 1.20);
(emissive(c, 0.28 * k), Some(uv_y)) // asa contida: fundo, nao protagonista
}
_ => {
let c = if music.beat_in_bar() == 3 { accent } else { field };
let k = 0.55 * master + 1.7 * kick * chase_k; // rodada 5: era 0.9 + 3.0
(emissive(c, k), None)
}
};
if let Some(m) = materials.get(&led.mat) {
let cur = m.base_color.to_linear();
let delta = (target.red - cur.red)
.abs()
.max((target.green - cur.green).abs())
.max((target.blue - cur.blue).abs());
let uv_delta = uv_y
.map(|y| {
let d = (y - m.uv_transform.translation.y).abs();
d.min(1.0 - d)
})
.unwrap_or(0.0);
if delta > 0.0015 || uv_delta > 0.0005 {
if let Some(mut m) = materials.get_mut(&led.mat) {
m.base_color = Color::linear_rgba(target.red, target.green, target.blue, target.alpha);
if let Some(y) = uv_y {
m.uv_transform.translation.y = y;
}
}
}
}
}
let strobe_on = mt < show.strobe_until_beat && music.playing && !music.silence;
let strobe_wave = if strobe_on && (mt * 2.0).fract() < 0.5 {
1.0
} else {
0.0
};
let blinder_base = match st {
Show::Idle => 0.18,
Show::Low | Show::Breakdown => 0.33,
Show::Groove => 0.70,
Show::Buildup => 0.65 + energy * 0.60,
Show::High => 1.00,
Show::Drop => 1.35,
};
let mut blinder_state: [(f32, [f32; 3]); 40] = [(0.0, [1.0, 0.96, 0.90]); 40];
for b in &blinders {
let alt = if matches!(st, Show::Groove | Show::Buildup | Show::High | Show::Drop)
&& (b.idx + music.beat_in_bar() as usize) % 2 == 1
{
0.15
} else {
1.0
};
let mut k = blinder_base * alt
* (0.08 + 0.85 * kick.powf(1.8) + 0.65 * music.instruments.kick.powf(1.5))
* master * eq_low_k.clamp(0.20, 1.15);
if strobe_on {
k = if strobe_wave > 0.0 {
2.4 * preset.strobe_k * master // rodada 5: era 4.2
} else {
0.05
};
}
k += 1.6 * impact * show.silence_k;
let c = if st == Show::Breakdown || st == Show::Low {
mix([1.0, 0.92, 0.80], field, 0.45)
} else {
[1.0, 0.96, 0.90]
};
set_emissive(&mut materials, &b.mat, emissive(c, k));
if b.idx < 40 {
blinder_state[b.idx] = (k, c);
}
}
let mut halo_count = [0u32; 40];
for (halo, _) in &halos {
halo_count[halo.idx.min(39)] += 1;
}
let mut halo_contrib = [0.0f32; 40];
let mut halo_done = [false; 40];
for (halo, mut vis) in &mut halos {
let idx = halo.idx.min(39);
if !halo_done[idx] {
halo_done[idx] = true;
let (k, c) = blinder_state[idx];
let lerp_k = (dt * 18.0).min(1.0);
let combined = 1.0 - (1.0 - lerp_k).powi(halo_count[idx] as i32);
halo_contrib[idx] = set_additive(
&mut materials,
&halo.mat,
c,
0.30 * k, // rodada 5: produto do halo ~-72% no mesmo k
(0.045 * k).min(0.11),
combined,
);
}
set_vis(
&mut vis,
if halo_contrib[idx] > ADDITIVE_HIDE_EPS {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
}
let wash_base = match st {
Show::Idle => 0.11,
Show::Low | Show::Breakdown => 0.18,
Show::Groove => 0.38,
Show::Buildup => 0.36 + energy * 0.26,
Show::High => 0.54,
Show::Drop => 0.72,
};
for (w, mut light) in &mut wash {
let base_mix: f32 = match w.idx {
1 => 0.18,
5 | 6 => 0.35,
_ => 0.0,
};
let wash_u = match w.idx { 0 | 3 | 5 => -0.7, 2 | 4 | 6 => 0.7, _ => 0.0 };
let c = mix(field, accent, (base_mix + music.hand.gradient(wash_u)).clamp(0.0, 0.9));
let target = Color::srgb(c[0], c[1], c[2]);
light.color = target; // 8.2: sem fade pos-beat (~200 ms); campo pre-transiciona
let blinder_boost = match st {
Show::Drop | Show::High => kick * 0.18 + music.instruments.kick * 0.12,
Show::Buildup => kick * 0.10 + music.instruments.kick * 0.07,
_ => kick * 0.05 + music.instruments.kick * 0.03,
};
let strobe_boost = if strobe_on { strobe_wave * 0.18 } else { 0.0 }; // era 0.5
let crowd_gain = match w.idx {
3 | 4 => 0.42, // key contido: silhueta tingida
5 | 6 => 0.30, // rim preservado: só a borda das cabeças
_ => 0.28,     // palco: não lavar LED/estrutura
};
let wash_k = crowd_gain;
light.intensity = w.base_intensity
* wash_k
* master
* (wash_base
+ 0.07 * energy.powf(1.3) // rodada 5: era 0.22
+ blinder_boost
+ strobe_boost
+ 0.4 * impact); // era 1.1
}
for (pool, mut vis) in &mut pools {
let c = if pool.idx == 0 {
field
} else {
mix(field, accent, 0.45)
};
let contrib = set_additive(
&mut materials,
&pool.mat,
c,
(0.18 + 0.16 * energy + 0.06 * kick + 0.08 * bass_i + 0.25 * impact) * master,
(0.016 + 0.016 * energy + 0.008 * kick) * master,
(dt * 7.0).min(1.0),
);
set_vis(
&mut vis,
if contrib > ADDITIVE_HIDE_EPS {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
}
let t = time.elapsed_secs();
let haze_k = match st {
Show::Breakdown | Show::Low => 1.15, // rodada 4: era 1.50
Show::Drop | Show::High => 0.85,     // era 1.20
Show::Groove | Show::Buildup => 0.80, // era 1.05
Show::Idle => 0.70,                  // era 0.90
};
for (layer, mut tr, mut vis) in &mut haze_layers {
tr.translation.x =
layer.base_x + (t * 0.021 + layer.idx as f32 * 2.4).sin() * 5.0;
let c = mix(field, [0.55, 0.62, 0.80], 0.55);
let contrib = set_additive(
&mut materials,
&layer.mat,
c,
(0.10 + 0.10 * energy + 0.15 * impact) * master,
0.006 * haze_k * (0.60 + 0.40 * energy) * master,
(dt * 5.0).min(1.0),
);
set_vis(
&mut vis,
if contrib > ADDITIVE_HIDE_EPS {
Visibility::Inherited
} else {
Visibility::Hidden
},
);
}
}
fn screen_procedural(
music: Res<Music>,
show: Res<LightShow>,
q: Query<&ScreenMat>,
mut materials: ResMut<Assets<StandardMaterial>>,
) {
let st = show_state(&music, &show);
let k = if music.silence {
0.30 // telão quase preto: só o contorno do grafismo
} else if music.playing {
(1.35 + kick_env(&music) * (0.25 + 0.45 * music.low)
+ 0.30 * music.instruments.kick
+ if st == Show::Drop { 0.40 } else { 0.0 }
+ 0.9 * show.impact)
* show.master
} else {
1.10
};
for s in &q {
set_emissive(&mut materials, &s.mat, LinearRgba::new(k, k, k, 1.0));
}
}
fn fx_particles(
time: Res<Time>,
music: Res<Music>,
mut show: ResMut<LightShow>,
mut particles: Query<(&mut Particle, &mut Transform, &mut Visibility)>,
mut jets: Query<(&Co2Jet, &mut Transform, &mut Visibility), Without<Particle>>,
mut materials: ResMut<Assets<StandardMaterial>>,
) {
let dt = time.delta_secs().min(0.05);
let t = time.elapsed_secs();
if show.pending_confetti {
show.pending_confetti = false;
let cannons = [-20.0f32, -8.0, 8.0, 20.0];
let mut ci = 0usize;
for (mut p, mut tr, mut vis) in &mut particles {
if p.kind != 0 || p.life > 0.0 {
continue;
}
let cx = cannons[ci % 4];
ci += 1;
tr.translation = Vec3::new(cx + show.range(-0.6, 0.6), 3.4, -20.5);
p.vel = Vec3::new(
show.range(-2.6, 2.6),
show.range(9.5, 14.5),
show.range(3.5, 8.5),
);
p.max_life = show.range(2.8, 4.2);
p.life = p.max_life;
p.spin = Vec3::new(
show.range(-7.0, 7.0),
show.range(-7.0, 7.0),
show.range(-7.0, 7.0),
);
set_vis(&mut vis, Visibility::Inherited);
}
}
if show.pending_fireworks {
show.pending_fireworks = false;
let centers = [
Vec3::new(-30.0, 42.0, -66.0),
Vec3::new(0.0, 50.0, -72.0),
Vec3::new(30.0, 42.0, -66.0),
];
let mut ci = 0usize;
for (mut p, mut tr, mut vis) in &mut particles {
if p.kind != 1 || p.life > 0.0 {
continue;
}
let center = centers[ci % 3];
ci += 1;
let th = show.range(0.0, PI * 2.0);
let ph = show.range(-1.0, 1.0).acos();
let speed = show.range(5.5, 11.5);
p.vel = Vec3::new(
ph.sin() * th.cos() * speed,
ph.cos() * speed,
ph.sin() * th.sin() * speed * 0.5,
);
tr.translation = center;
p.max_life = show.range(1.6, 2.6);
p.life = p.max_life;
set_vis(&mut vis, Visibility::Inherited);
}
}
for (mut p, mut tr, mut vis) in &mut particles {
if p.life <= 0.0 {
continue;
}
p.life -= dt;
if p.life <= 0.0 {
set_vis(&mut vis, Visibility::Hidden);
tr.translation.y = -10.0;
continue;
}
if p.kind == 0 {
p.vel.y -= 4.2 * dt;
p.vel.x += (t * 5.0 + p.phase).sin() * dt * 2.4;
p.vel *= 1.0 - dt * 0.55;
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
t * p.spin.x + p.phase,
t * p.spin.y,
t * p.spin.z,
);
} else {
p.vel.y -= 6.5 * dt;
p.vel *= 1.0 - dt * 0.9;
let s = (p.life / p.max_life).clamp(0.0, 1.0);
tr.scale = Vec3::splat(0.35 + 0.65 * s);
}
tr.translation += p.vel * dt;
if tr.translation.y < 0.05 && p.kind == 0 {
p.life = p.life.min(0.25);
tr.translation.y = 0.05;
}
}
let co2_left = show.co2_until_beat - music.beat_total;
let co2_env = if co2_left > 0.0 && music.playing && !music.silence {
let total = 2.0;
let age = total - co2_left;
(age / 0.3).min(1.0) * (co2_left / total).clamp(0.0, 1.0).powf(0.6)
} else {
0.0
};
for (jet, mut tr, mut vis) in &mut jets {
let stagger = (jet.idx as f32 * 0.06).min(0.18);
let env = (co2_env * 1.2 - stagger).clamp(0.0, 1.0);
if env <= 0.01 {
set_vis(&mut vis, Visibility::Hidden);
continue;
}
set_vis(&mut vis, Visibility::Inherited);
tr.scale = Vec3::new(0.6 + env * 0.9, env.max(0.01), 0.6 + env * 0.9);
tr.translation.y = 2.6 + env * 4.2;
let alpha = env * 0.30;
let stale = materials
.get(&jet.mat)
.map(|m| (m.base_color.alpha() - alpha).abs() > 0.001)
.unwrap_or(false);
if stale {
if let Some(mut m) = materials.get_mut(&jet.mat) {
m.base_color = Color::linear_rgba(1.05, 1.12, 1.30, alpha);
}
}
}
}
struct Shot {
name: &'static str,
from_pos: Vec3,
to_pos: Vec3,
from_look: Vec3,
to_look: Vec3,
move_beats: f32,
drift: f32,
}
const fn shot(
name: &'static str,
from_pos: Vec3,
to_pos: Vec3,
from_look: Vec3,
to_look: Vec3,
move_beats: f32,
drift: f32,
) -> Shot {
Shot { name, from_pos, to_pos, from_look, to_look, move_beats, drift }
}
const SHOT_FRONTAL: usize = 0;
const SHOT_CABINE: usize = 3;
const SHOT_AEREA: usize = 5;
const SHOT_PISTA_BAIXA: usize = 6;
const SHOT_CRANE: usize = 8;
const SHOT_CABINE_OMBRO: usize = 10;
const SHOT_AEREO_CALMO: usize = 11;
const SHOT_DRONE_WIDE: usize = 12;
const SHOT_DRONE_LATERAL: usize = 13;
const SHOT_CELULARES: usize = 14;
const SHOTS: &[Shot] = &[
shot("frontal monumental",
Vec3::new(0.0, 8.0, 47.0), Vec3::new(0.0, 9.0, 44.0),
Vec3::new(0.0, 17.0, -30.0), Vec3::new(0.0, 18.0, -30.0), 32.0, 0.1),
shot("lateral esq",
Vec3::new(-42.0, 13.0, 18.0), Vec3::new(-34.0, 11.0, 8.0),
Vec3::new(2.0, 16.0, -30.0), Vec3::new(2.0, 16.0, -30.0), 24.0, 0.4),
shot("sobre a multidão",
Vec3::new(0.0, 25.0, 34.0), Vec3::new(6.0, 22.0, 28.0),
Vec3::new(0.0, 11.0, -30.0), Vec3::new(0.0, 12.0, -30.0), 24.0, 0.4),
shot("close da cabine",
Vec3::new(7.0, 5.2, -13.0), Vec3::new(5.5, 4.8, -16.0),
Vec3::new(0.0, 4.0, -26.0), Vec3::new(0.0, 4.0, -26.0), 16.0, 0.15),
shot("lateral dir",
Vec3::new(42.0, 13.0, 18.0), Vec3::new(34.0, 11.0, 8.0),
Vec3::new(-2.0, 16.0, -30.0), Vec3::new(-2.0, 16.0, -30.0), 24.0, 0.4),
shot("aérea ampla",
Vec3::new(0.0, 30.0, 64.0), Vec3::new(0.0, 26.0, 56.0),
Vec3::new(0.0, 15.0, -30.0), Vec3::new(0.0, 16.0, -30.0), 32.0, 0.1),
shot("pista baixa",
Vec3::new(0.0, 2.4, 36.0), Vec3::new(0.0, 3.2, 27.0),
Vec3::new(0.0, 15.0, -30.0), Vec3::new(0.0, 16.0, -30.0), 16.0, 0.25),
shot("pista lateral",
Vec3::new(-20.0, 3.0, 30.0), Vec3::new(-14.0, 4.0, 22.0),
Vec3::new(3.0, 15.0, -30.0), Vec3::new(3.0, 16.0, -30.0), 16.0, 0.3),
shot("crane de revelação",
Vec3::new(0.0, 3.5, 54.0), Vec3::new(0.0, 17.0, 58.0),
Vec3::new(0.0, 13.0, -30.0), Vec3::new(0.0, 20.0, -35.0), 8.0, 0.0),
shot("órbita esq",
Vec3::new(-48.0, 19.0, 36.0), Vec3::new(-30.0, 15.0, 50.0),
Vec3::new(0.0, 16.0, -30.0), Vec3::new(0.0, 16.0, -30.0), 32.0, 0.3),
shot("cabine ombro",
Vec3::new(-6.5, 6.0, -10.0), Vec3::new(-4.5, 5.4, -14.0),
Vec3::new(1.0, 4.2, -27.0), Vec3::new(1.0, 4.2, -27.0), 16.0, 0.15),
shot("aéreo contemplativo",
Vec3::new(26.0, 40.0, 72.0), Vec3::new(14.0, 36.0, 66.0),
Vec3::new(0.0, 12.0, -30.0), Vec3::new(0.0, 13.0, -30.0), 48.0, 0.2),
shot("frontal aberto",
Vec3::new(0.0, 13.0, 74.0), Vec3::new(0.0, 15.0, 68.0),
Vec3::new(0.0, 25.0, -45.0), Vec3::new(0.0, 25.0, -45.0), 32.0, 0.1),
shot("lateral dos drones",
Vec3::new(-24.0, 13.0, 58.0), Vec3::new(-18.0, 15.0, 52.0),
Vec3::new(34.0, 38.0, -80.0), Vec3::new(30.0, 36.0, -80.0), 32.0, 0.2),
shot("pista de celulares",
Vec3::new(0.0, 4.5, 50.0), Vec3::new(0.0, 6.0, 44.0),
Vec3::new(0.0, 18.0, -35.0), Vec3::new(0.0, 18.0, -35.0), 32.0, 0.15),
shot("hero do palco",
Vec3::new(0.0, 2.8, 16.0), Vec3::new(0.0, 4.0, 10.0),
Vec3::new(0.0, 19.0, -32.0), Vec3::new(0.0, 20.0, -32.0), 16.0, 0.2),
shot("órbita dir",
Vec3::new(48.0, 19.0, 36.0), Vec3::new(30.0, 15.0, 50.0),
Vec3::new(0.0, 16.0, -30.0), Vec3::new(0.0, 16.0, -30.0), 32.0, 0.3),
];
fn smootherstep01(x: f32) -> f32 {
let t = x.clamp(0.0, 1.0);
t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
fn shot_pose(idx: usize, age_beats: f32, t: f32, drone_side: f32) -> (Vec3, Vec3) {
let s = &SHOTS[idx.min(SHOTS.len() - 1)];
let k = smootherstep01(age_beats / s.move_beats.max(1.0));
let mut pos = s.from_pos.lerp(s.to_pos, k);
let mut look = s.from_look.lerp(s.to_look, k);
if idx == SHOT_DRONE_LATERAL && drone_side < 0.0 {
pos.x = -pos.x;
look.x = -look.x;
}
if s.drift > 0.0 {
pos.x += (t * 0.055).sin() * s.drift;
pos.y += (t * 0.037).sin() * s.drift * 0.3;
}
(pos, look)
}
fn start_plan(show: &mut LightShow, idx: usize, beat: f32, trans_beats: f32, dur_beats: f32) {
if idx == show.cam_shot && trans_beats > 0.05 {
show.cam_plan_dur_beats = dur_beats.max(show.cam_plan_dur_beats);
return;
}
show.cam_prev_shot = show.cam_shot;
show.cam_shot = idx;
show.cam_trans = 0.0;
show.cam_trans_dur_beats = trans_beats;
show.cam_capture_from = true;
show.cam_since_beat = beat;
show.cam_plan_dur_beats = dur_beats;
show.cam_frozen_pose = None;
}
fn pick_plan(show: &mut LightShow, pool: &[usize]) -> usize {
for _ in 0..8 {
let idx = pool[(show.rand() * pool.len() as f32) as usize % pool.len()];
if idx != show.cam_shot && idx != show.cam_prev_shot {
return idx;
}
}
pool.iter().copied()
.find(|&i| i != show.cam_shot)
.unwrap_or(pool[0])
}
fn plan_pool(st: Show, drones_active: bool) -> &'static [usize] {
match st {
Show::Drop => {
if drones_active { &[0, 12, 13, 5, 1, 4] } else { &[0, 5, 1, 4, 9, 16, 15] }
}
Show::High => &[1, 4, 9, 16, 0, 2, 12, 15],
Show::Groove => {
if drones_active { &[12, 13, 0, 1, 4, 2, 10] } else { &[0, 1, 4, 2, 10, 9, 16, 7] }
}
Show::Buildup => &[6, 7, 15, 3, 10],
Show::Breakdown => {
if drones_active { &[11, 12, 13, 14, 5] } else { &[11, 14, 5, 2, 12] }
}
Show::Low | Show::Idle => &[11, 5, 0, 14, 2],
}
}
fn plan_duration(show: &mut LightShow, st: Show) -> f32 {
match st {
Show::Drop => 8.0,
Show::High => if show.rand() < 0.5 { 8.0 } else { 12.0 },
Show::Buildup => if show.rand() < 0.5 { 8.0 } else { 16.0 },
Show::Groove => 16.0,
Show::Breakdown => if show.rand() < 0.5 { 24.0 } else { 32.0 },
Show::Low | Show::Idle => 32.0,
}
}
fn camera_director(
time: Res<Time>,
music: Res<Music>,
drones: Res<DroneShow>,
mut show: ResMut<LightShow>,
mut q: Query<&mut Transform, With<Camera3d>>,
) {
let dt = time.delta_secs().min(0.05);
let t = time.elapsed_secs();
let beat = music.beat_total;
let st = show_state(&music, &show);
let (drones_active, drone_side, _drone_center) = drones.camera_status();
let bar_crossed = (show.cam_prev_beat / 4.0).floor() != (beat / 4.0).floor()
&& beat > show.cam_prev_beat;
let state_changed = st != show.cam_last_state;
let age = beat - show.cam_since_beat;
let manual_hold = !show.cam_auto || beat < show.cam_hold_until_beat;
let remaining_drop = music.drop_beats_remaining()
.filter(|b| b.is_finite() && *b > 0.0);
let anticipating = remaining_drop.map(|b| b <= 16.0).unwrap_or(false)
&& st != Show::Drop;
let artist = music.track_artist.as_deref().unwrap_or("");
let title = music.track_title.as_deref().unwrap_or("");
if !(artist.is_empty() && title.is_empty()) {
let had = !(show.cam_track_artist.is_empty() && show.cam_track_title.is_empty());
if had && (artist != show.cam_track_artist || title != show.cam_track_title) {
show.cam_track_until_beat = beat + 16.0;
}
if artist != show.cam_track_artist {
show.cam_track_artist = artist.to_string();
}
if title != show.cam_track_title {
show.cam_track_title = title.to_string();
}
}
if !manual_hold {
if music.drop_edge {
show.cam_drop_count += 1;
show.cam_crane_target_beat = -1000.0;
show.cam_pending = None;
if show.cam_shot == SHOT_CRANE {
show.cam_since_beat = beat;
show.cam_plan_dur_beats = 12.0;
} else {
let pool: &[usize] = if drones_active {
&[SHOT_DRONE_WIDE, SHOT_DRONE_LATERAL, SHOT_FRONTAL]
} else {
&[SHOT_FRONTAL, SHOT_AEREA, SHOT_DRONE_WIDE]
};
let idx = pick_plan(&mut show, pool);
start_plan(&mut show, idx, beat, 0.0, 12.0);
}
} else if music.impact_edge && music.silence_stage == 0 {
let pool: &[usize] = if drones_active {
&[SHOT_DRONE_WIDE, SHOT_FRONTAL, SHOT_AEREA]
} else {
&[SHOT_FRONTAL, SHOT_AEREA, SHOT_DRONE_WIDE]
};
let idx = pick_plan(&mut show, pool);
start_plan(&mut show, idx, beat, 0.75, 12.0);
show.cam_silence_planned = false;
} else if music.silence_stage >= 2 {
if !show.cam_silence_planned {
show.cam_silence_planned = true;
if ![SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]
.contains(&show.cam_shot)
{
let idx = pick_plan(&mut show,
&[SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]);
start_plan(&mut show, idx, beat, 2.0, 32.0);
}
}
} else if anticipating {
let rem = remaining_drop.unwrap();
let crane_next = show.cam_drop_count % 2 == 0;
if rem <= 4.0 && crane_next {
let target = beat + rem;
if (show.cam_crane_target_beat - target).abs() > 1.0 {
show.cam_crane_target_beat = target;
start_plan(&mut show, SHOT_CRANE, beat, rem.max(0.5), 16.0);
}
} else if rem <= 8.0 {
if ![SHOT_PISTA_BAIXA, 7, 15].contains(&show.cam_shot)
&& (bar_crossed || rem <= 6.0)
{
let idx = pick_plan(&mut show, &[SHOT_PISTA_BAIXA, 7, 15]);
start_plan(&mut show, idx, beat, 2.0, 12.0);
}
} else if bar_crossed
&& ![SHOT_PISTA_BAIXA, 7, SHOT_CABINE, SHOT_CABINE_OMBRO]
.contains(&show.cam_shot)
{
let idx = pick_plan(&mut show, &[SHOT_PISTA_BAIXA, 7]);
start_plan(&mut show, idx, beat, 4.0, 16.0);
}
} else {
if music.silence_stage == 0 {
show.cam_silence_planned = false;
}
let mut acted = false;
if let Some((idx, at, trans, dur)) = show.cam_pending {
if beat >= at {
show.cam_pending = None;
start_plan(&mut show, idx, beat, trans, dur);
acted = true;
}
}
if !acted && drones_active && !show.cam_drones_was_active
&& st != Show::Drop
{
let next_bar = (beat / 4.0).floor() * 4.0 + 4.0;
let idx = pick_plan(&mut show, &[SHOT_DRONE_WIDE, SHOT_DRONE_LATERAL]);
show.cam_pending = Some((idx, next_bar, 2.0, 16.0));
acted = true;
}
if !acted && beat < show.cam_track_until_beat
&& ![SHOT_CABINE, SHOT_CABINE_OMBRO].contains(&show.cam_shot)
&& (bar_crossed || age > show.cam_plan_dur_beats)
{
let idx = pick_plan(&mut show, &[SHOT_CABINE, SHOT_CABINE_OMBRO]);
start_plan(&mut show, idx, beat, 2.0, 16.0);
acted = true;
}
if !acted
&& music.beats_to_silence
.map(|b| b.is_finite() && b > 0.0 && b <= 8.0)
.unwrap_or(false)
&& bar_crossed
&& ![SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]
.contains(&show.cam_shot)
{
let idx = pick_plan(&mut show,
&[SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]);
start_plan(&mut show, idx, beat, 4.0, 24.0);
acted = true;
}
if !acted && bar_crossed
&& (age >= show.cam_plan_dur_beats
|| (state_changed && age >= 8.0))
{
let pool = plan_pool(st, drones_active);
let idx = pick_plan(&mut show, pool);
let dur = plan_duration(&mut show, st);
let trans = match st {
Show::Breakdown | Show::Low | Show::Idle => 4.0,
Show::Buildup => 2.0,
_ => if show.rand() < 0.65 { 0.0 } else { 2.0 },
};
start_plan(&mut show, idx, beat, trans, dur);
}
}
}
let age_now = (beat - show.cam_since_beat).max(0.0);
let (to_pos, to_look) = shot_pose(show.cam_shot, age_now, t, drone_side);
let dt_beats = dt * music.bpm.clamp(60.0, 180.0) / 60.0;
for mut tr in &mut q {
if show.cam_capture_from {
show.cam_from_pos = tr.translation;
let fwd = tr.forward().as_vec3();
show.cam_from_look = tr.translation + fwd * 40.0;
show.cam_capture_from = false;
}
if show.cam_trans < 1.0 {
if show.cam_trans_dur_beats <= 0.05 {
show.cam_trans = 1.0;
} else {
show.cam_trans =
(show.cam_trans + dt_beats / show.cam_trans_dur_beats).min(1.0);
}
let k = smootherstep01(show.cam_trans);
tr.translation = show.cam_from_pos.lerp(to_pos, k);
let look = show.cam_from_look.lerp(to_look, k);
tr.look_at(look, Vec3::Y);
} else if music.silence_stage >= 2 {
let (pos, look) = *show.cam_frozen_pose.get_or_insert((to_pos, to_look));
tr.translation = pos;
tr.look_at(look, Vec3::Y);
} else {
show.cam_frozen_pose = None;
tr.translation = to_pos;
tr.look_at(to_look, Vec3::Y);
}
}
show.cam_prev_beat = beat;
show.cam_last_state = st;
show.cam_drones_was_active = drones_active;
}
