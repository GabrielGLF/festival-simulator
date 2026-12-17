use crate::light::FieldColors;
use crate::music::Music;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
pub const CROWD_COUNT: usize = 1400;
const LOOKS: usize = 10;
struct Rng(u64);
impl Rng {
fn next(&mut self) -> u64 {
let mut x = self.0;
x ^= x >> 12;
x ^= x << 25;
x ^= x >> 27;
self.0 = x;
x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}
fn f32(&mut self) -> f32 {
(self.next() >> 40) as f32 / (1u64 << 24) as f32
}
fn range(&mut self, a: f32, b: f32) -> f32 {
a + self.f32() * (b - a)
}
fn pick(&mut self, n: usize) -> usize {
(self.next() % n as u64) as usize
}
fn weighted(&mut self, weights: &[f32]) -> usize {
let total: f32 = weights.iter().sum();
let mut r = self.f32() * total;
for (i, w) in weights.iter().enumerate() {
r -= w;
if r <= 0.0 {
return i;
}
}
weights.len() - 1
}
}
#[derive(Clone, Copy, Default)]
struct Pose {
crouch: f32,     // compressão vertical (kick/pouso/antecipação)
hip_x: f32,      // transferência de peso lateral (m)
hip_roll: f32,   // rolagem do quadril
torso_pitch: f32,
torso_roll: f32,
torso_yaw: f32,
head_pitch: f32,
head_yaw: f32,
head_roll: f32,
arm_l: f32,      // elevação lateral do braço (rad, 0 = ao lado do corpo)
arm_r: f32,
arm_fwd_l: f32,  // balanço sagital do braço
arm_fwd_r: f32,
elbow_l: f32,    // flexão do cotovelo (só LOD perto articula)
elbow_r: f32,
leg_swing: f32,  // balanço de perna (caminhada/passo de dança)
shadow_k: f32,   // escala da sombra de contato (encolhe no pulo)
}
#[derive(Component)]
struct Person {
home: Vec3,
entry: Vec3,
curve: Vec3,
walk_dist: f32,
presence: f32,
arrival_rank: f32,
phase: f32,
seed: f32,
style: u8,
groove: u8,
height: f32, // escala vertical (0.90..1.08)
width: f32,  // escala horizontal (build)
home_yaw: f32,
excitement: f32,
phone: bool,
phone_glow: f32,
pose: Pose,
world_pos: Vec3,
visible: bool,
lod: u8,
trig: [f32; 8], // sin/cos de phase, 1.7p, 2.3p, 3p
parity: bool,
}
const PART_PELVIS: u8 = 0;
const PART_LOWER: u8 = 1; // pernas+quadril fundidos (LOD meio)
const PART_BODY: u8 = 2; // corpo inteiro fundido (LOD longe)
const PART_LEG_L: u8 = 3;
const PART_LEG_R: u8 = 4;
const PART_TORSO: u8 = 5;
const PART_HEAD: u8 = 6;
const PART_UPPER_L: u8 = 7;
const PART_UPPER_R: u8 = 8;
const PART_FORE_L: u8 = 9;
const PART_FORE_R: u8 = 10;
const PART_ARM_L: u8 = 11; // braço+antebraço fundidos (LOD meio/longe)
const PART_ARM_R: u8 = 12;
const PART_SHADOW: u8 = 13;
#[derive(Component)]
pub(crate) struct Part {
person: Entity,
kind: u8,
base: Vec3,
}
#[derive(Component)]
pub(crate) struct PhoneLight {
person: Entity,
}
#[derive(Resource)]
struct CrowdState {
level: f32,
drop_timer: f32,
frame: u64,
}
const INITIAL_LEVEL: f32 = 0.72;
fn visible_fraction(level: f32) -> f32 {
0.45 + 0.55 * level
}
impl Default for CrowdState {
fn default() -> Self {
Self {
level: INITIAL_LEVEL,
drop_timer: 0.0,
frame: 0,
}
}
}
pub struct CrowdPlugin;
impl Plugin for CrowdPlugin {
fn build(&self, app: &mut App) {
app.init_resource::<CrowdState>()
.add_systems(Startup, spawn_crowd)
.add_systems(Update, (update_crowd, apply_pose, apply_phones, update_foreground).chain());
}
}
type Rgb = [f32; 3];
const SHIRTS: &[Rgb] = &[
[0.88, 0.87, 0.84], // branco (pega wash)
[0.07, 0.07, 0.08], // preto
[0.16, 0.16, 0.18], // grafite
[0.42, 0.43, 0.45], // cinza
[0.10, 0.14, 0.28], // marinho
[0.38, 0.10, 0.16], // vinho
[0.30, 0.34, 0.20], // oliva
[0.62, 0.28, 0.16], // ferrugem
[0.78, 0.58, 0.18], // mostarda
[0.10, 0.42, 0.44], // petróleo
[0.22, 0.36, 0.58], // azul jeans
[0.36, 0.18, 0.42], // ameixa
[0.78, 0.48, 0.55], // rosa queimado
[0.55, 0.75, 0.62], // menta
[0.62, 0.14, 0.16], // vermelho
[0.82, 0.74, 0.60], // creme
[0.45, 0.62, 0.78], // azul céu
[0.58, 0.52, 0.78], // lavanda
];
const BOTTOMS: &[Rgb] = &[
[0.13, 0.18, 0.32], // jeans escuro
[0.06, 0.06, 0.07], // jeans preto
[0.28, 0.28, 0.30], // cinza
[0.48, 0.40, 0.28], // cáqui
[0.35, 0.48, 0.66], // jeans claro (shorts)
[0.85, 0.84, 0.80], // branco (shorts/saia)
[0.30, 0.34, 0.20], // oliva
[0.38, 0.10, 0.16], // vinho
[0.16, 0.16, 0.20], // legging grafite
[0.30, 0.16, 0.36], // legging ameixa
];
const SKINS: &[Rgb] = &[
[0.96, 0.76, 0.60],
[0.90, 0.66, 0.48],
[0.80, 0.56, 0.39],
[0.68, 0.45, 0.30],
[0.54, 0.35, 0.23],
[0.42, 0.27, 0.18],
[0.32, 0.20, 0.14],
];
const HAIRS: &[Rgb] = &[
[0.10, 0.085, 0.07], // preto (piso p/ o rim desenhar a cabeça)
[0.18, 0.12, 0.08],  // castanho escuro
[0.30, 0.18, 0.10],  // castanho
[0.48, 0.32, 0.18],  // castanho claro
[0.72, 0.56, 0.34],  // loiro
[0.55, 0.55, 0.57],  // grisalho
[0.38, 0.16, 0.38],  // tingido ameixa
[0.10, 0.38, 0.42],  // tingido petróleo
];
const SHOES: &[Rgb] = &[
[0.88, 0.88, 0.86], // tênis branco (o clássico de festival)
[0.10, 0.10, 0.11], // preto
[0.45, 0.45, 0.48], // cinza
[0.62, 0.16, 0.18], // vermelho
[0.20, 0.30, 0.55], // azul
];
const CAPS: &[Rgb] = &[
[0.07, 0.07, 0.08],
[0.10, 0.14, 0.28],
[0.88, 0.87, 0.84],
[0.62, 0.14, 0.16],
[0.30, 0.34, 0.20],
];
#[derive(Clone, Copy)]
struct Look {
shirt: Rgb,
sleeve: u8,
bottom: u8,
bottom_color: Rgb,
shoe: Rgb,
skin: Rgb,
hair_style: u8,
hair: Rgb,
cap: Rgb,
}
fn silhouette(c: Rgb, lum_k: f32, sat_keep: f32) -> Rgb {
let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
[
(l + (c[0] - l) * sat_keep) * lum_k,
(l + (c[1] - l) * sat_keep) * lum_k,
(l + (c[2] - l) * sat_keep) * lum_k,
]
}
fn make_looks(rng: &mut Rng) -> Vec<Look> {
(0..LOOKS)
.map(|i| {
let shirt_raw = SHIRTS[(i * 5 + rng.pick(3)) % SHIRTS.len()];
let shirt_lum =
0.2126 * shirt_raw[0] + 0.7152 * shirt_raw[1] + 0.0722 * shirt_raw[2];
let shirt = silhouette(
shirt_raw,
if shirt_lum > 0.65 { 0.88 } else { 0.72 },
0.58,
);
let sleeve = rng.weighted(&[0.52, 0.20, 0.18, 0.10]) as u8;
let bottom = rng.weighted(&[0.46, 0.30, 0.14, 0.10]) as u8;
let bottom_color = match bottom {
2 => BOTTOMS[8 + rng.pick(2)],      // legging escura
1 | 3 => BOTTOMS[rng.pick(BOTTOMS.len())],
_ => BOTTOMS[rng.pick(4)],          // calça: jeans/cinza/cáqui
};
Look {
shirt,
sleeve,
bottom,
bottom_color: silhouette(bottom_color, 0.66, 0.55),
shoe: silhouette(
SHOES[rng.weighted(&[0.42, 0.28, 0.14, 0.08, 0.08])],
0.72,
0.60,
),
skin: silhouette(
SKINS[rng.weighted(&[0.16, 0.20, 0.20, 0.17, 0.13, 0.09, 0.05])],
0.80,
0.60,
),
hair_style: rng.weighted(&[
0.26, 0.20, 0.10, 0.10, 0.07, 0.08, 0.09, 0.05, 0.05,
]) as u8,
hair: silhouette(
HAIRS[rng.weighted(&[0.30, 0.26, 0.18, 0.10, 0.08, 0.03, 0.03, 0.02])],
0.85,
0.55,
),
cap: silhouette(CAPS[rng.pick(CAPS.len())], 0.70, 0.55),
}
})
.collect()
}
struct Arch {
shoulder_x: f32,
chest_rx: f32,
chest_rz: f32,
waist_rx: f32,
hip_rx: f32,
hip_x: f32, // distância do eixo da perna ao centro
thigh_r: f32,
}
const ARCHS: [Arch; 2] = [
Arch {
shoulder_x: 0.205,
chest_rx: 0.200,
chest_rz: 0.118,
waist_rx: 0.168,
hip_rx: 0.172,
hip_x: 0.095,
thigh_r: 0.088,
},
Arch {
shoulder_x: 0.172,
chest_rx: 0.175,
chest_rz: 0.112,
waist_rx: 0.142,
hip_rx: 0.188,
hip_x: 0.088,
thigh_r: 0.082,
},
];
const HIP_Y: f32 = 0.92;
const TORSO_Y: f32 = 0.98; // pivô do tronco (inclina a partir do quadril)
const NECK_Y: f32 = 1.47;
const SHOULDER_Y: f32 = 1.44;
struct Builder {
pos: Vec<[f32; 3]>,
uv: Vec<[f32; 2]>,
col: Vec<[f32; 4]>,
idx: Vec<u32>,
}
fn vcol(c: Rgb, shade: f32) -> [f32; 4] {
let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
[
lin.red * shade,
lin.green * shade,
lin.blue * shade,
1.0,
]
}
fn darker(c: Rgb, k: f32) -> Rgb {
[c[0] * k, c[1] * k, c[2] * k]
}
impl Builder {
fn new() -> Self {
Self {
pos: Vec::new(),
uv: Vec::new(),
col: Vec::new(),
idx: Vec::new(),
}
}
fn vert(&mut self, p: Vec3, uv: Vec2, c: [f32; 4]) -> u32 {
self.pos.push(p.to_array());
self.uv.push(uv.to_array());
self.col.push(c);
(self.pos.len() - 1) as u32
}
fn tri(&mut self, a: u32, b: u32, c: u32) {
self.idx.extend_from_slice(&[a, b, c]);
}
fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
self.tri(a, b, c);
self.tri(a, c, d);
}
fn finish(self) -> Mesh {
let mut mesh = Mesh::new(
PrimitiveTopology::TriangleList,
RenderAssetUsages::default(),
);
mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
mesh.insert_indices(Indices::U32(self.idx));
mesh.compute_smooth_normals();
mesh
}
fn tube_y(
&mut self,
rings: &[(f32, f32, f32, f32, Rgb, f32)],
seg: u32,
cap_bottom: bool,
cap_top: bool,
) {
let cols = seg + 1;
let base = self.pos.len() as u32;
let n = rings.len();
for (i, &(y, rx, rz, cz, color, shade)) in rings.iter().enumerate() {
for j in 0..cols {
let a = j as f32 / seg as f32 * TAU;
let (s, c) = a.sin_cos();
let p = Vec3::new(rx * c, y, cz + rz * s);
let ang_shade = 0.82 + 0.38 * (0.5 + 0.5 * s);
let uv = Vec2::new(j as f32 / seg as f32, i as f32 / (n - 1).max(1) as f32);
self.vert(p, uv, vcol(color, shade * ang_shade));
}
}
let at = |i: u32, j: u32| base + i * cols + j;
for i in 0..(n as u32 - 1) {
for j in 0..seg {
self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
}
}
if cap_bottom {
let (y, _, _, cz, color, shade) = rings[0];
let center = self.vert(Vec3::new(0.0, y, cz), Vec2::new(0.5, 0.0), vcol(color, shade * 0.7));
for j in 0..seg {
self.tri(center, at(0, j), at(0, j + 1));
}
}
if cap_top {
let (y, _, _, cz, color, shade) = rings[n - 1];
let center = self.vert(Vec3::new(0.0, y, cz), Vec2::new(0.5, 1.0), vcol(color, shade));
let top = n as u32 - 1;
for j in 0..seg {
self.tri(center, at(top, j + 1), at(top, j));
}
}
}
#[allow(clippy::too_many_arguments)]
fn limb(
&mut self,
a: Vec3,
b: Vec3,
profile: &[(f32, f32)],
color: Rgb,
shade: f32,
seg: u32,
cap_start: bool,
cap_end: bool,
) {
let axis = (b - a).normalize_or_zero();
let helper = if axis.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
let u = axis.cross(helper).normalize_or_zero();
let v = u.cross(axis);
let cols = seg + 1;
let base = self.pos.len() as u32;
let n = profile.len();
for &(t, r) in profile {
let center = a.lerp(b, t);
for j in 0..cols {
let ang = j as f32 / seg as f32 * TAU;
let (s, c) = ang.sin_cos();
let dir = u * c + v * s;
let ang_shade = 0.85 + 0.30 * (0.5 + 0.5 * dir.z);
let uv = Vec2::new(j as f32 / seg as f32, t);
self.vert(center + dir * r, uv, vcol(color, shade * ang_shade));
}
}
let at = |i: u32, j: u32| base + i * cols + j;
for i in 0..(n as u32 - 1) {
for j in 0..seg {
self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
}
}
if cap_start {
let center = self.vert(a, Vec2::new(0.5, 0.0), vcol(color, shade * 0.75));
for j in 0..seg {
self.tri(center, at(0, j), at(0, j + 1));
}
}
if cap_end {
let center = self.vert(b, Vec2::new(0.5, 1.0), vcol(color, shade));
let top = n as u32 - 1;
for j in 0..seg {
self.tri(center, at(top, j + 1), at(top, j));
}
}
}
#[allow(clippy::too_many_arguments)]
fn ellipsoid(
&mut self,
center: Vec3,
radii: Vec3,
color: Rgb,
shade: f32,
seg: u32,
rings: u32,
noise: f32,
) {
let cols = seg + 1;
let base = self.pos.len() as u32;
for i in 0..=rings {
let phi = -PI / 2.0 + PI * (i as f32 / rings as f32);
let (sp, cp) = phi.sin_cos();
for j in 0..cols {
let a = j as f32 / seg as f32 * TAU;
let (s, c) = a.sin_cos();
let mut p = center
+ Vec3::new(radii.x * cp * c, radii.y * sp, radii.z * cp * s);
if noise > 0.0 {
let h = ((p.x * 913.7 + p.y * 517.3 + p.z * 731.9).sin() * 43758.5)
.fract()
.abs();
let dir = (p - center).normalize_or_zero();
p += dir * (h - 0.5) * 2.0 * noise;
}
let under = 0.72 + 0.50 * (0.5 + 0.5 * sp);
let ang_shade = 0.88 + 0.24 * (0.5 + 0.5 * s * cp);
let uv = Vec2::new(j as f32 / seg as f32, i as f32 / rings as f32);
self.vert(p, uv, vcol(color, shade * under * ang_shade));
}
}
let at = |i: u32, j: u32| base + i * cols + j;
for i in 0..rings {
for j in 0..seg {
self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
}
}
}
}
fn bottom_kind(arch: usize, look: &Look) -> u8 {
match (arch, look.bottom) {
(0, 3) => 1,
(0, 2) => 0,
(_, b) => b,
}
}
fn build_shoe(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
let seg = seg.saturating_sub(2).max(4);
let sole = [0.38, 0.38, 0.37];
b.ellipsoid(
off + Vec3::new(0.0, -0.905, -0.038),
Vec3::new(0.056, 0.020, 0.135),
sole,
0.85,
seg,
3,
0.0,
);
b.ellipsoid(
off + Vec3::new(0.0, -0.878, -0.030),
Vec3::new(0.052, 0.042, 0.125),
look.shoe,
0.95,
seg,
4,
0.0,
);
if seg >= 6 {
b.ellipsoid(
off + Vec3::new(0.0, -0.862, 0.055),
Vec3::new(0.050, 0.052, 0.055),
darker(look.shoe, 0.85),
0.9,
seg,
4,
0.0,
);
}
}
fn build_leg(b: &mut Builder, off: Vec3, arch: &Arch, arch_i: usize, look: &Look, seg: u32) {
let kind = bottom_kind(arch_i, look);
let knee = off + Vec3::new(0.0, -0.44, -0.012);
let ankle = off + Vec3::new(0.0, -0.825, 0.008);
let hip = off + Vec3::new(0.0, 0.02, 0.0);
let tr = arch.thigh_r;
match kind {
0 => {
b.limb(hip, knee, &[(0.0, tr + 0.020), (0.55, tr * 0.82), (1.0, 0.066)],
look.bottom_color, 0.92, seg, false, false);
b.limb(knee, ankle, &[(0.0, 0.066), (0.35, 0.062), (0.8, 0.050), (1.0, 0.056)],
look.bottom_color, 0.88, seg, false, false);
}
2 => {
b.limb(hip, knee, &[(0.0, tr + 0.004), (0.6, tr * 0.78), (1.0, 0.058)],
look.bottom_color, 0.95, seg, false, false);
b.limb(knee, ankle, &[(0.0, 0.058), (0.30, 0.060), (0.75, 0.042), (1.0, 0.034)],
look.bottom_color, 0.92, seg, false, false);
}
_ => {
b.limb(hip, knee, &[(0.0, tr), (0.5, tr * 0.84), (1.0, 0.058)],
look.skin, 0.97, seg, false, false);
b.limb(knee, ankle, &[(0.0, 0.058), (0.28, 0.061), (0.72, 0.041), (1.0, 0.033)],
look.skin, 0.95, seg, false, false);
}
}
build_shoe(b, off, look, seg);
}
fn build_pelvis(b: &mut Builder, off: Vec3, arch: &Arch, arch_i: usize, look: &Look, seg: u32) {
let kind = bottom_kind(arch_i, look);
let c = look.bottom_color;
let hip = arch.hip_rx;
let y = |dy: f32| off.y + dy;
match kind {
1 => {
b.tube_y(
&[
(y(-0.205), hip * 0.92, 0.112, off.z, darker(c, 0.82), 0.9),
(y(-0.16), hip * 1.04, 0.122, off.z, c, 0.95),
(y(-0.04), hip * 1.05, 0.126, off.z, c, 1.0),
(y(0.06), hip * 0.99, 0.120, off.z, c, 1.0),
(y(0.14), arch.waist_rx * 1.04, 0.108, off.z, darker(c, 0.9), 0.95),
],
seg, false, true,
);
}
3 => {
b.tube_y(
&[
(y(-0.30), hip * 1.38, 0.175, off.z, darker(c, 0.85), 0.9),
(y(-0.16), hip * 1.16, 0.145, off.z, c, 0.96),
(y(-0.02), hip * 1.00, 0.122, off.z, c, 1.0),
(y(0.10), arch.waist_rx * 1.02, 0.104, off.z, c, 1.0),
(y(0.16), arch.waist_rx * 0.98, 0.100, off.z, darker(c, 0.9), 0.95),
],
seg, false, true,
);
}
_ => {
b.tube_y(
&[
(y(-0.15), hip * 0.84, 0.104, off.z, darker(c, 0.8), 0.9),
(y(-0.05), hip * 0.99, 0.120, off.z, c, 0.97),
(y(0.05), hip, 0.122, off.z, c, 1.0),
(y(0.13), arch.waist_rx * 1.05, 0.108, off.z, c, 1.0),
(y(0.17), arch.waist_rx * 1.02, 0.104, off.z, darker(c, 0.88), 0.95),
],
seg, false, true,
);
}
}
}
fn build_torso(b: &mut Builder, off: Vec3, arch: &Arch, look: &Look, seg: u32) {
let tank = look.sleeve == 1;
let hoodie = look.sleeve == 3;
let bulk = if hoodie { 1.07 } else if tank { 0.94 } else { 1.0 };
let c = look.shirt;
let y = |dy: f32| off.y + dy;
let chest = arch.chest_rx * bulk;
let waist = arch.waist_rx * bulk;
let rz = arch.chest_rz * bulk;
let top_rx = if tank { chest * 0.72 } else { chest * 0.88 };
b.tube_y(
&[
(y(-0.10), arch.hip_rx * bulk * 1.02, rz * 1.02, off.z, darker(c, 0.78), 0.9),
(y(-0.03), arch.hip_rx * bulk, rz, off.z, c, 0.96),
(y(0.10), waist, rz * 0.94, off.z - 0.004, c, 1.0),
(y(0.24), chest * 0.97, rz, off.z - 0.002, c, 1.0),
(y(0.36), chest, rz * 1.02, off.z, c, 1.0),
(y(0.44), top_rx, rz * 0.92, off.z + 0.004, c, 0.99),
(y(0.50), 0.088, 0.078, off.z + 0.006, darker(c, 0.82), 0.95),
(y(0.525), 0.070, 0.064, off.z + 0.006, darker(c, 0.72), 0.92),
],
seg, true, true,
);
if tank {
for side in [-1.0, 1.0] {
b.ellipsoid(
off + Vec3::new(side * arch.shoulder_x * 0.82, 0.455, 0.0),
Vec3::new(0.075, 0.055, 0.070),
look.skin,
0.98,
seg - 3,
5,
0.0,
);
}
}
if hoodie {
b.ellipsoid(
off + Vec3::new(0.0, 0.42, 0.115),
Vec3::new(0.115, 0.095, 0.062),
darker(c, 0.85),
0.95,
seg - 2,
6,
0.0,
);
}
}
fn build_head(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
b.limb(
off + Vec3::new(0.0, -0.05, 0.004),
off + Vec3::new(0.0, 0.075, 0.0),
&[(0.0, 0.056), (1.0, 0.050)],
look.skin,
0.88,
seg - 4,
false,
false,
);
let y = |dy: f32| off.y + dy;
b.tube_y(
&[
(y(0.045), 0.052, 0.062, off.z - 0.006, look.skin, 0.9),
(y(0.085), 0.074, 0.084, off.z - 0.004, look.skin, 0.97),
(y(0.145), 0.087, 0.099, off.z, look.skin, 1.0),
(y(0.200), 0.089, 0.101, off.z + 0.002, look.skin, 1.0),
(y(0.245), 0.076, 0.090, off.z + 0.004, look.skin, 0.99),
(y(0.278), 0.038, 0.052, off.z + 0.005, look.skin, 0.97),
],
seg, true, true,
);
let hair = look.hair;
let cap_top = |b: &mut Builder, long: bool| {
b.ellipsoid(off + Vec3::new(0.0, 0.212, 0.012), Vec3::new(0.099, 0.076, 0.109),
look.cap, 1.0, seg - 1, 6, 0.0);
b.ellipsoid(off + Vec3::new(0.0, 0.188, -0.132), Vec3::new(0.086, 0.013, 0.092),
darker(look.cap, 0.9), 0.95, seg - 2, 4, 0.0);
if long {
b.ellipsoid(off + Vec3::new(0.0, 0.045, 0.062), Vec3::new(0.096, 0.175, 0.070),
hair, 0.96, seg - 2, 7, 0.0);
} else {
b.ellipsoid(off + Vec3::new(0.0, 0.165, 0.030), Vec3::new(0.093, 0.062, 0.100),
hair, 0.95, seg - 2, 5, 0.0);
}
};
match look.hair_style {
1 => {
b.ellipsoid(off + Vec3::new(0.0, 0.205, 0.020), Vec3::new(0.096, 0.082, 0.105),
hair, 1.0, seg - 1, 6, 0.0);
b.ellipsoid(off + Vec3::new(0.0, 0.055, 0.064), Vec3::new(0.100, 0.205, 0.072),
hair, 0.97, seg - 2, 8, 0.0);
}
2 => {
b.ellipsoid(off + Vec3::new(0.0, 0.202, 0.020), Vec3::new(0.094, 0.080, 0.104),
hair, 1.0, seg - 1, 6, 0.0);
b.ellipsoid(off + Vec3::new(0.0, 0.272, 0.068), Vec3::new(0.050, 0.048, 0.050),
darker(hair, 0.92), 0.97, seg - 3, 5, 0.0);
}
3 => {
b.ellipsoid(off + Vec3::new(0.0, 0.190, 0.016), Vec3::new(0.106, 0.104, 0.111),
hair, 1.0, seg, 8, 0.011);
}
4 => {
b.ellipsoid(off + Vec3::new(0.0, 0.198, 0.014), Vec3::new(0.091, 0.078, 0.102),
darker(hair, 1.15), 0.96, seg - 1, 6, 0.0);
}
5 => {
b.ellipsoid(off + Vec3::new(0.0, 0.204, 0.020), Vec3::new(0.095, 0.081, 0.104),
hair, 1.0, seg - 1, 6, 0.0);
b.limb(off + Vec3::new(0.0, 0.245, 0.088), off + Vec3::new(0.0, -0.03, 0.138),
&[(0.0, 0.044), (0.5, 0.036), (1.0, 0.020)], hair, 0.96, seg - 4, false, true);
}
6 => cap_top(b, false),
7 => cap_top(b, true),
8 => {} // careca: só o crânio (pega rim do wash bonito)
_ => {
b.ellipsoid(off + Vec3::new(0.0, 0.202, 0.018), Vec3::new(0.094, 0.082, 0.104),
hair, 1.0, seg - 1, 6, 0.0);
}
}
}
fn build_upper_arm(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
let elbow = off + Vec3::new(0.0, -0.29, 0.010);
let shoulder = off + Vec3::new(0.0, -0.02, 0.0);
let skin_arm = look.sleeve == 1;
b.ellipsoid(
off + Vec3::new(0.0, -0.035, 0.0),
Vec3::new(0.064, 0.078, 0.064),
if skin_arm { look.skin } else { look.shirt },
1.0,
seg - 1,
5,
0.0,
);
match look.sleeve {
1 => {
b.limb(shoulder, elbow, &[(0.0, 0.056), (0.5, 0.050), (1.0, 0.041)],
look.skin, 0.98, seg, false, false);
}
2 | 3 => {
b.limb(shoulder, elbow, &[(0.0, 0.064), (0.5, 0.056), (1.0, 0.048)],
look.shirt, 0.98, seg, false, false);
}
_ => {
let sleeve_end = shoulder.lerp(elbow, 0.46);
b.limb(shoulder, sleeve_end, &[(0.0, 0.070), (0.8, 0.066), (1.0, 0.070)],
look.shirt, 0.98, seg, false, false);
b.limb(shoulder.lerp(elbow, 0.38), elbow, &[(0.0, 0.052), (1.0, 0.041)],
look.skin, 0.98, seg, false, false);
}
}
}
fn build_forearm(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
let wrist = off + Vec3::new(0.0, -0.265, 0.0);
if look.sleeve == 2 || look.sleeve == 3 {
b.limb(off, wrist, &[(0.0, 0.047), (0.4, 0.044), (0.92, 0.036), (1.0, 0.040)],
look.shirt, 0.96, seg, false, false);
} else {
b.limb(off, wrist, &[(0.0, 0.042), (0.35, 0.045), (1.0, 0.029)],
look.skin, 0.98, seg, false, false);
}
b.ellipsoid(
off + Vec3::new(0.0, -0.312, -0.004),
Vec3::new(0.038, 0.064, 0.022),
look.skin,
0.97,
(seg - 2).max(4),
4,
0.0,
);
}
#[derive(Clone)]
struct MeshSet {
pelvis: Handle<Mesh>,
leg: Handle<Mesh>,
lower: Handle<Mesh>, // quadril+pernas fundidos (meio)
body: Handle<Mesh>,  // corpo inteiro fundido (longe)
torso: Handle<Mesh>,
head: Handle<Mesh>,
upper: Handle<Mesh>,
fore: Handle<Mesh>,
arm: Handle<Mesh>, // braço+antebraço fundidos, cotovelo dobrado
sil: [Handle<Mesh>; 3],
}
fn build_silhouette(b: &mut Builder, arch: &Arch, arch_i: usize, look: &Look, pose: u8) {
build_pelvis(b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 5);
build_leg(b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 4);
build_leg(b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 4);
build_torso(b, Vec3::new(0.0, TORSO_Y, 0.0), arch, look, 6);
build_head(b, Vec3::new(0.0, NECK_Y, 0.0), look, 6);
let arm = |b: &mut Builder, side: f32, up: f32, fwd: f32| {
let sh = Vec3::new(side * arch.shoulder_x, SHOULDER_Y, 0.0);
let ang = 0.18 + up * 2.55;
let dir = Vec3::new(side * ang.sin(), -ang.cos(), -fwd);
let elbow = sh + dir * 0.30;
let hand = sh + dir * 0.58 + Vec3::new(0.0, up * 0.05, -0.03);
let sleeve_c = if look.sleeve == 1 { look.skin } else { look.shirt };
b.limb(sh, elbow, &[(0.0, 0.062), (1.0, 0.046)], sleeve_c, 0.97, 5, false, false);
let fore_c = if look.sleeve >= 2 { look.shirt } else { look.skin };
b.limb(elbow, hand, &[(0.0, 0.044), (1.0, 0.030)], fore_c, 0.97, 5, false, false);
b.ellipsoid(hand, Vec3::new(0.040, 0.062, 0.024), look.skin, 0.97, 5, 3, 0.0);
};
match pose {
0 => { arm(b, -1.0, 1.0, 0.05); arm(b, 1.0, 1.0, 0.05); }
1 => { arm(b, -1.0, 0.12, 0.10); arm(b, 1.0, 1.0, 0.02); }
_ => { arm(b, -1.0, 0.55, 0.38); arm(b, 1.0, 0.55, 0.38); }
}
}
fn build_foreground(variant: u8) -> Mesh {
let mut b = Builder::new();
let dark: Rgb = [0.030, 0.032, 0.045];
let dark2: Rgb = [0.045, 0.045, 0.060];
b.tube_y(
&[
(0.55, 0.34, 0.20, 0.0, dark, 0.9),
(0.95, 0.36, 0.21, 0.0, dark, 1.0),
(1.30, 0.33, 0.19, 0.0, dark2, 1.0),
(1.48, 0.20, 0.14, 0.0, dark2, 1.0),
],
8, true, true,
);
let (hr, hy) = match variant % 3 {
0 => (Vec3::new(0.125, 0.155, 0.135), 1.68),
1 => (Vec3::new(0.145, 0.175, 0.150), 1.70),
_ => (Vec3::new(0.115, 0.145, 0.125), 1.66),
};
b.ellipsoid(Vec3::new(0.0, hy, 0.01), hr, dark2, 1.05, 9, 7, 0.0);
if variant % 3 == 1 {
b.ellipsoid(Vec3::new(0.0, 1.42, 0.10), Vec3::new(0.14, 0.30, 0.09), dark, 0.95, 8, 6, 0.0);
}
let arm = |b: &mut Builder, side: f32, up: f32| {
let sh = Vec3::new(side * 0.30, 1.40, 0.0);
let ang = 0.25 + up * 2.45;
let dir = Vec3::new(side * ang.sin(), -ang.cos(), -0.06);
let elbow = sh + dir * 0.34;
let hand = sh + dir * 0.66;
b.limb(sh, elbow, &[(0.0, 0.085), (1.0, 0.060)], dark, 1.0, 6, false, false);
b.limb(elbow, hand, &[(0.0, 0.058), (1.0, 0.040)], dark2, 1.0, 6, false, false);
b.ellipsoid(hand, Vec3::new(0.055, 0.085, 0.035), dark2, 1.0, 6, 4, 0.0);
};
match variant {
0 => { arm(&mut b, -1.0, 1.0); arm(&mut b, 1.0, 0.9); }
1 => { arm(&mut b, -1.0, 0.15); arm(&mut b, 1.0, 1.0); }
2 => { arm(&mut b, -1.0, 0.85); arm(&mut b, 1.0, 0.15); }
3 => { arm(&mut b, -1.0, 0.45); arm(&mut b, 1.0, 0.45); }
_ => { arm(&mut b, -1.0, 0.10); arm(&mut b, 1.0, 0.10); }
}
b.finish()
}
#[derive(Component)]
struct Foreground {
phase: f32,
base: Vec3,
amp: f32,
sin_p: f32,
cos_p: f32,
}
#[derive(Resource)]
struct CrowdMats {
foreground: Handle<StandardMaterial>,
haze: Handle<StandardMaterial>,
last_fg: [f32; 3],
last_haze: [f32; 4],
}
fn build_mesh_set(
meshes: &mut Assets<Mesh>,
arch_i: usize,
look: &Look,
lod: u8,
torso_head: &(Handle<Mesh>, Handle<Mesh>),
) -> MeshSet {
let arch = &ARCHS[arch_i];
let dummy = torso_head.0.clone();
let mut set = MeshSet {
pelvis: dummy.clone(),
leg: dummy.clone(),
lower: dummy.clone(),
body: dummy.clone(),
torso: torso_head.0.clone(),
head: torso_head.1.clone(),
upper: dummy.clone(),
fore: dummy.clone(),
arm: dummy.clone(),
sil: [dummy.clone(), dummy.clone(), dummy],
};
let build_arm = |meshes: &mut Assets<Mesh>, seg_limb: u32| {
let mut b = Builder::new();
build_upper_arm(&mut b, Vec3::ZERO, look, seg_limb);
let elbow = Vec3::new(0.0, -0.29, 0.010);
let wrist = elbow + Vec3::new(0.0, -0.245, -0.098);
if look.sleeve == 2 || look.sleeve == 3 {
b.limb(elbow, wrist, &[(0.0, 0.047), (0.5, 0.042), (1.0, 0.038)],
look.shirt, 0.96, seg_limb, false, false);
} else {
b.limb(elbow, wrist, &[(0.0, 0.042), (0.35, 0.045), (1.0, 0.029)],
look.skin, 0.98, seg_limb, false, false);
}
b.ellipsoid(wrist + Vec3::new(0.0, -0.042, -0.014), Vec3::new(0.038, 0.064, 0.022),
look.skin, 0.97, (seg_limb - 2).max(4), 4, 0.0);
meshes.add(b.finish())
};
match lod {
0 => {
let mut b = Builder::new();
build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 8);
build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
set.lower = meshes.add(b.finish());
set.arm = build_arm(meshes, 6);
}
1 => {
let mut b = Builder::new();
build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 6);
build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 5);
build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 5);
build_torso(&mut b, Vec3::new(0.0, TORSO_Y, 0.0), arch, look, 7);
build_head(&mut b, Vec3::new(0.0, NECK_Y, 0.0), look, 7);
set.body = meshes.add(b.finish());
set.arm = build_arm(meshes, 5);
}
_ => {
for pose in 0..3u8 {
let mut b = Builder::new();
build_silhouette(&mut b, arch, arch_i, look, pose);
set.sil[pose as usize] = meshes.add(b.finish());
}
}
}
set
}
fn make_image(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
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
TextureFormat::Rgba8UnormSrgb,
RenderAssetUsages::default(),
)
}
fn fabric_texture() -> Image {
make_image(128, 128, |x, y| {
let u = x as f32 / 128.0;
let fold = 0.965 + 0.035 * (u * TAU * 9.0).sin().abs();
let fold2 = 0.985 + 0.015 * (u * TAU * 23.0 + 1.7).sin();
let grain = (((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) % 1000)
as f32
/ 1000.0
- 0.5)
* 0.05;
let v = ((fold * fold2 + grain).clamp(0.90, 1.0) * 255.0) as u8;
[v, v, v, 255]
})
}
#[allow(dead_code)]
fn shadow_texture() -> Image {
make_image(64, 64, |x, y| {
let dx = x as f32 / 63.0 - 0.5;
let dy = y as f32 / 63.0 - 0.5;
let d = (dx * dx + dy * dy).sqrt() * 2.0;
let a = (1.0 - d).clamp(0.0, 1.0);
let a = a * a * (3.0 - 2.0 * a);
[0, 0, 0, (a * 165.0) as u8]
})
}
fn spawn_crowd(
mut commands: Commands,
mut meshes: ResMut<Assets<Mesh>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
) {
let mut rng = Rng(0x5EED_2026_1214);
let looks = make_looks(&mut rng);
let body_mat = materials.add(StandardMaterial {
base_color: Color::WHITE,
base_color_texture: Some(images.add(fabric_texture())),
emissive: LinearRgba::new(0.012, 0.016, 0.032, 1.0),
perceptual_roughness: 0.65,
reflectance: 0.85,
metallic: 0.0,
..default()
});
let phone_mesh = meshes.add(Cuboid::new(0.085, 0.16, 0.012));
let phone_mat = materials.add(StandardMaterial {
base_color: Color::srgb(0.90, 0.95, 1.0),
emissive: LinearRgba::new(4.5, 5.2, 6.5, 1.0),
unlit: true,
..default()
});
const Z_FRONT: f32 = -20.0;
const Z_BACK: f32 = 25.0;
let half_width = |z: f32| {
let front = (Z_BACK - z) / (Z_BACK - Z_FRONT); // 1 na grade, 0 atrás
16.5 + 5.5 * front
};
let crowd_count = if crate::qa_light() { 550 } else { CROWD_COUNT };
let mut homes: Vec<Vec3> = Vec::with_capacity(crowd_count);
let mut grid: HashMap<(i32, i32), Vec<Vec3>> = Default::default();
let mut attempts = 0;
while homes.len() < crowd_count && attempts < 300_000 {
attempts += 1;
let (x, z) = if !homes.is_empty() && rng.f32() < 0.12 {
let base = homes[rng.pick(homes.len())];
let a = rng.range(0.0, TAU);
let d = rng.range(0.55, 0.78);
(base.x + a.cos() * d, base.z + a.sin() * d * 0.85)
} else {
let z = Z_FRONT + (Z_BACK - Z_FRONT) * rng.f32().powf(0.85);
let hw = half_width(z);
let x = if rng.f32() < 0.82 {
(rng.f32() + rng.f32() - 1.0) * hw * 1.12
} else {
rng.range(-hw, hw)
};
(x, z)
};
if x.abs() > half_width(z) + 0.5 || !(Z_FRONT - 0.3..=Z_BACK + 0.3).contains(&z) {
continue;
}
let center = (-(x / 15.0).powi(2)).exp();
let depth_k = 0.35 + 0.65 * (-((z - 9.0) / 17.0).powi(2)).exp();
if rng.f32() > 0.22 + 0.78 * depth_k * (0.30 + 0.70 * center) {
continue;
}
let min_d = 0.72 - 0.22 * center * (0.4 + 0.6 * depth_k);
let cell = ((x / 0.9) as i32, (z / 0.9) as i32);
let mut ok = true;
for dx in -1..=1 {
for dz in -1..=1 {
if let Some(v) = grid.get(&(cell.0 + dx, cell.1 + dz)) {
if v.iter()
.any(|p: &Vec3| (p.x - x).powi(2) + (p.z - z).powi(2) < min_d * min_d)
{
ok = false;
}
}
}
}
if !ok {
continue;
}
let pos = Vec3::new(x, 0.0, z);
grid.entry(cell).or_default().push(pos);
homes.push(pos);
}
let mut set_cache: HashMap<(usize, usize, u8), MeshSet> = HashMap::new();
let mut torso_head_cache: HashMap<(usize, usize, u8), (Handle<Mesh>, Handle<Mesh>)> =
HashMap::new();
for (person_i, home) in homes.into_iter().enumerate() {
let dist_norm = ((home.x / 21.0).powi(2) + ((home.z - 4.0) / 24.0).powi(2)).sqrt();
let arrival_rank = (0.03 + 0.60 * dist_norm + rng.f32() * 0.22).clamp(0.0, 0.995);
let present_at_start = arrival_rank < visible_fraction(INITIAL_LEVEL);
let entry = if rng.f32() < 0.72 {
Vec3::new(
if home.x >= 0.0 { 35.0 } else { -35.0 },
0.0,
home.z + rng.range(-4.0, 6.0),
)
} else {
Vec3::new(home.x + rng.range(-6.0, 6.0), 0.0, 31.0)
};
let mid = entry.lerp(home, 0.5);
let dir = (home - entry).normalize_or_zero();
let perp = Vec3::new(-dir.z, 0.0, dir.x);
let curve = mid + perp * rng.range(-5.0, 5.0);
let walk_dist = entry.distance(curve) + curve.distance(home);
let arch_i = if rng.f32() < 0.52 { 0 } else { 1 };
let look_i = rng.pick(LOOKS);
let look = &looks[look_i];
let lod: u8 = if home.z > 19.0 {
0
} else if home.z > 0.0 {
1
} else {
2
};
let has_phone = rng.f32()
< match lod {
0 => 0.40,
1 => 0.30,
_ => 0.14,
};
let height = if arch_i == 0 {
rng.range(0.98, 1.11)
} else {
rng.range(0.93, 1.06)
};
let width = rng.range(1.00, 1.20) + if rng.f32() < 0.08 { 0.07 } else { 0.0 };
let home_yaw = if rng.f32() < 0.07 {
rng.range(-0.55, 0.55)
} else {
rng.range(-0.16, 0.16)
};
let torso_head = if lod == 0 {
torso_head_cache
.entry((arch_i, look_i, lod))
.or_insert_with(|| {
let mut b = Builder::new();
build_torso(&mut b, Vec3::ZERO, &ARCHS[arch_i], look, 8);
build_head(&mut b, Vec3::new(0.0, NECK_Y - TORSO_Y, 0.0), look, 8);
let torso = meshes.add(b.finish());
(torso.clone(), torso)
})
.clone()
} else {
(phone_mesh.clone(), phone_mesh.clone())
};
let set = set_cache
.entry((arch_i, look_i, lod))
.or_insert_with(|| build_mesh_set(&mut meshes, arch_i, look, lod, &torso_head))
.clone();
let phase = rng.range(0.0, TAU);
let (sp, cp) = phase.sin_cos();
let (s17, c17) = (phase * 1.7).sin_cos();
let (s23, c23) = (phase * 2.3).sin_cos();
let (s3, c3) = (phase * 3.0).sin_cos();
let mut pose = Pose::default();
pose.arm_l = 0.18;
pose.arm_r = 0.18;
let person = Person {
home,
entry,
curve,
walk_dist,
presence: if present_at_start { 1.0 } else { 0.0 },
arrival_rank,
phase,
seed: rng.f32(),
style: rng.weighted(&[0.46, 0.24, 0.20, 0.10]) as u8,
groove: rng.weighted(&[0.58, 0.32, 0.10]) as u8,
height,
width,
home_yaw,
excitement: 0.0,
phone: has_phone,
phone_glow: 0.0,
pose,
world_pos: if present_at_start { home } else { entry },
visible: present_at_start,
lod,
trig: [sp, cp, s17, c17, s23, c23, s3, c3],
parity: person_i % 2 == 0,
};
let root = commands
.spawn((
person,
Transform::from_translation(if present_at_start { home } else { entry })
.with_scale(Vec3::new(width, height, width)),
if present_at_start {
Visibility::Inherited
} else {
Visibility::Hidden
},
))
.id();
let arch = &ARCHS[arch_i];
let mut spawn_part = |commands: &mut Commands,
kind: u8,
mesh: &Handle<Mesh>,
base: Vec3|
-> Entity {
commands
.spawn((
Part {
person: root,
kind,
base,
},
Mesh3d(mesh.clone()),
MeshMaterial3d(body_mat.clone()),
Transform::from_translation(base),
))
.id()
};
let mut hand_r: Option<Entity> = None;
let mut children: Vec<Entity> = Vec::with_capacity(6);
match lod {
0 => {
children.push(spawn_part(&mut commands, PART_LOWER, &set.lower, Vec3::ZERO));
let torso = spawn_part(&mut commands, PART_TORSO, &set.torso,
Vec3::new(0.0, TORSO_Y, 0.0));
for (kind, side) in [(PART_ARM_L, -1.0), (PART_ARM_R, 1.0)] {
let arm = spawn_part(
&mut commands, kind, &set.arm,
Vec3::new(side * arch.shoulder_x, SHOULDER_Y - TORSO_Y, 0.0),
);
commands.entity(torso).add_child(arm);
if side > 0.0 {
hand_r = Some(arm);
}
}
children.push(torso);
}
1 => {
children.push(spawn_part(&mut commands, PART_BODY, &set.body, Vec3::ZERO));
for (kind, side) in [(PART_ARM_L, -1.0), (PART_ARM_R, 1.0)] {
let arm = spawn_part(
&mut commands, kind, &set.arm,
Vec3::new(side * arch.shoulder_x, SHOULDER_Y, 0.0),
);
children.push(arm);
if side > 0.0 {
hand_r = Some(arm);
}
}
}
_ => {
let pose = rng.weighted(&[0.52, 0.28, 0.20]);
children.push(spawn_part(&mut commands, PART_BODY, &set.sil[pose], Vec3::ZERO));
}
}
commands.entity(root).add_children(&children);
if has_phone {
if lod == 2 {
let phone = commands
.spawn((
PhoneLight { person: root },
Mesh3d(phone_mesh.clone()),
MeshMaterial3d(phone_mat.clone()),
Transform::from_translation(Vec3::new(0.62, 2.02, -0.10))
.with_rotation(Quat::from_rotation_x(0.45))
.with_scale(Vec3::ZERO),
))
.id();
commands.entity(root).add_child(phone);
} else if let Some(hand) = hand_r {
let attach = Vec3::new(0.0, -0.585, -0.125);
let phone = commands
.spawn((
PhoneLight { person: root },
Mesh3d(phone_mesh.clone()),
MeshMaterial3d(phone_mat.clone()),
Transform::from_translation(attach)
.with_rotation(Quat::from_rotation_x(0.45))
.with_scale(Vec3::ZERO),
))
.id();
commands.entity(hand).add_child(phone);
}
}
}
let fg_mat = materials.add(StandardMaterial {
base_color: Color::srgb(0.012, 0.014, 0.030),
unlit: true,
..default()
});
let fg_meshes: Vec<Handle<Mesh>> = (0..5u8).map(|v| meshes.add(build_foreground(v))).collect();
fn fg_comp(rng: &mut Rng, base: Vec3, amp: f32) -> Foreground {
let phase = rng.range(0.0, TAU);
let (sin_p, cos_p) = phase.sin_cos();
Foreground { phase, base, amp, sin_p, cos_p }
}
let mut spawn_fg = |commands: &mut Commands, rng: &mut Rng, pos: Vec3, yaw: f32, scale: f32| {
let variant = rng.pick(5);
let amp = rng.range(0.7, 1.3);
commands.spawn((
fg_comp(rng, pos, amp),
Mesh3d(fg_meshes[variant].clone()),
MeshMaterial3d(fg_mat.clone()),
Transform::from_translation(pos)
.with_rotation(Quat::from_rotation_y(yaw))
.with_scale(Vec3::splat(scale)),
));
if variant <= 2 && rng.f32() < 0.35 {
commands.spawn((
fg_comp(rng, pos + Vec3::new(0.55 * scale, 2.05 * scale, -0.15), 1.0),
Mesh3d(phone_mesh.clone()),
MeshMaterial3d(phone_mat.clone()),
Transform::from_translation(pos + Vec3::new(0.55 * scale, 2.05 * scale, -0.15))
.with_rotation(Quat::from_rotation_x(0.45))
.with_scale(Vec3::splat(scale * 1.15)),
));
}
};
for _ in 0..140 {
let z = rng.range(25.5, 31.5);
let x = (rng.f32() + rng.f32() - 1.0) * 19.0;
let scale = rng.range(0.95, 1.30) * (1.0 + (z - 25.5) * 0.055) + if rng.f32() < 0.12 { 0.35 } else { 0.0 };
let yaw = rng.range(-0.18, 0.18);
spawn_fg(&mut commands, &mut rng, Vec3::new(x, 0.0, z), yaw, scale);
}
for side in [-1.0f32, 1.0] {
for _ in 0..22 {
let pos = Vec3::new(side * rng.range(22.5, 28.5), 0.0, rng.range(-4.0, 20.0));
let yaw = -side * rng.range(0.15, 0.55);
let scale = rng.range(1.05, 1.4);
spawn_fg(&mut commands, &mut rng, pos, yaw, scale);
}
}
let haze_tex = images.add(make_image(128, 64, |x, y| {
let u = x as f32 / 127.0;
let v = y as f32 / 63.0;
let edge = (u * PI).sin().powf(1.5);
let vert = ((1.0 - v) * PI * 0.72).sin().clamp(0.0, 1.0);
[255, 255, 255, (edge * vert * 46.0) as u8]
}));
let haze_mat = materials.add(StandardMaterial {
base_color: Color::srgba(0.25, 0.35, 0.9, 0.16),
base_color_texture: Some(haze_tex),
emissive: LinearRgba::new(0.02, 0.03, 0.08, 1.0),
alpha_mode: AlphaMode::Blend,
cull_mode: None,
unlit: true,
..default()
});
for (z, w, h) in [(19.0f32, 46.0f32, 4.2f32), (7.0, 50.0, 4.6), (-7.0, 54.0, 5.0)] {
commands.spawn((
Mesh3d(meshes.add(Plane3d::new(Vec3::Z, Vec2::new(w / 2.0, h / 2.0)))),
MeshMaterial3d(haze_mat.clone()),
Transform::from_translation(Vec3::new(0.0, h / 2.0 - 0.2, z)),
));
}
commands.insert_resource(CrowdMats { foreground: fg_mat, haze: haze_mat, last_fg: [-1.0; 3], last_haze: [-1.0; 4] });
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
t * t * (3.0 - 2.0 * t)
}
fn spring(cur: f32, target: f32, k: f32) -> f32 {
cur + (target - cur) * k
}
fn update_crowd(
time: Res<Time>,
music: Res<Music>,
mut state: ResMut<CrowdState>,
mut q: Query<(&mut Person, &mut Transform, &mut Visibility)>,
) {
let t = time.elapsed_secs();
let dt = time.delta_secs().min(0.05);
let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
let st = music.musical_state.as_str();
let bp = music.beat_phase;
let pulse = music.pulse();
if music.playing && energy > 0.45 {
state.level += dt * (energy - 0.45) * 0.045;
} else if !music.playing || energy < 0.28 {
state.level -= dt * 0.0045;
}
state.level = state.level.clamp(0.10, 1.0);
let vis_frac = visible_fraction(state.level);
if music.drop {
state.drop_timer = 1.4;
}
state.drop_timer = (state.drop_timer - dt).max(0.0);
let drop_k = (state.drop_timer / 1.4).clamp(0.0, 1.0);
let phones_time = st == "BREAKDOWN" || energy < 0.55 || !music.playing;
let buildup = st == "BUILDUP";
let kf = |rate: f32| 1.0 - (-rate * dt).exp();
let (k_crouch, k_hip, k_torso_pitch, k_torso_roll, k_torso_yaw) =
(kf(16.0), kf(7.0), kf(5.5), kf(4.5), kf(4.0));
let (k_head_pitch, k_head_yaw, k_head_roll) = (kf(3.6), kf(2.6), kf(3.2));
let (k_arm, k_arm_fwd, k_elbow, k_leg, k_shadow) =
(kf(6.5), kf(5.5), kf(4.2), kf(9.0), kf(10.0));
state.frame = state.frame.wrapping_add(1);
let bt = music.beat_total;
let (s_bt05, c_bt05) = (bt * PI * 0.5).sin_cos();
let (s_bt1, c_bt1) = (bt * PI).sin_cos();
let (s_t09, c_t09) = (t * 0.9).sin_cos();
let (s_t17, c_t17) = (t * 1.7).sin_cos();
let (s_t055, c_t055) = (t * 0.55).sin_cos();
let (s_t08, c_t08) = (t * 0.8).sin_cos();
let (s_t023, c_t023) = (t * 0.23).sin_cos();
let (s_t31, c_t31) = (t * 3.1).sin_cos();
let (s_t31b, c_t31b) = (t * 3.1 - 1.1).sin_cos();
let (s_t31c, c_t31c) = (t * 3.1 - 0.7).sin_cos();
let (s_t64, c_t64) = (t * 6.4).sin_cos();
let (s_step, c_step) = (t * 5.6).sin_cos();
let groove_cos = (bp * TAU).cos();
macro_rules! sinp { ($sa:expr, $ca:expr, $p:expr) => { $sa * $p.trig[1] + $ca * $p.trig[0] } }
macro_rules! sin17 { ($sa:expr, $ca:expr, $p:expr) => { $sa * $p.trig[3] + $ca * $p.trig[2] } }
macro_rules! sin23 { ($sa:expr, $ca:expr, $p:expr) => { $sa * $p.trig[5] + $ca * $p.trig[4] } }
for (mut p, mut tr, mut vis) in &mut q {
let target = if p.arrival_rank < vis_frac { 1.0 } else { 0.0 };
let walk_speed = if target > p.presence { 1.45 } else { 1.10 };
let rate = walk_speed / p.walk_dist.max(1.0);
p.presence =
(p.presence + (target - p.presence).clamp(-rate * dt, rate * dt)).clamp(0.0, 1.0);
if p.presence <= 0.002 {
if p.visible {
*vis = Visibility::Hidden;
p.visible = false;
}
continue;
}
if !p.visible {
*vis = Visibility::Inherited;
p.visible = true;
}
let walk = smoothstep(0.0, 1.0, p.presence);
let walking = if p.presence < 0.995 { 1.0 - walk * 0.55 } else { 0.0 };
let mut pos = if walk >= 1.0 {
p.home
} else {
let a = p.entry.lerp(p.curve, walk);
let bpos = p.curve.lerp(p.home, walk);
a.lerp(bpos, walk)
};
let yaw = if walking > 0.01 {
let deriv = (p.curve - p.entry) * (2.0 * (1.0 - walk))
+ (p.home - p.curve) * (2.0 * walk);
let walk_yaw = (-deriv.x).atan2(-deriv.z);
let mut wy = walk_yaw;
while wy - p.home_yaw > PI {
wy -= TAU;
}
while wy - p.home_yaw < -PI {
wy += TAU;
}
wy + (p.home_yaw - wy) * smoothstep(0.72, 1.0, walk)
} else {
p.home_yaw
};
let mut exc_target = (energy * 1.38 - p.seed * 0.30).clamp(0.0, 1.0);
if buildup {
exc_target = exc_target.max(0.62);
}
if drop_k > 0.0 {
exc_target = 1.0;
}
if !music.playing {
exc_target = exc_target.min(0.15);
}
p.excitement += (exc_target - p.excitement) * (dt * 2.2).min(1.0);
let exc = p.excitement * walk;
let jump_amp = if music.playing {
smoothstep(0.48, 0.92, energy) * 0.30 * (0.55 + 0.45 * exc) + drop_k * 0.26
} else {
0.0
};
let phase_off = p.phase * 0.012 * (1.0 - drop_k);
let air = ((bp + phase_off) * PI).sin().abs();
let jump = air.powf(0.75) * jump_amp;
let anticipate = smoothstep(0.80, 0.98, bp) * jump_amp * 0.55;
let land = pulse * jump_amp * 0.45;
let groove_amp = if music.playing {
(0.012 + 0.045 * exc) * (1.0 - smoothstep(0.10, 0.30, jump_amp))
} else {
0.0
};
let groove_crouch = (0.5 + 0.5 * groove_cos) * groove_amp;
let idle_bob = sinp!(s_t17, c_t17, p) * 0.012 * (1.0 - exc);
let step_sin = sinp!(s_step, c_step, p);
let walk_bob = step_sin.abs() * 0.035 * walking;
pos.y = 0.06 + (jump + idle_bob) * walk + walk_bob;
tr.translation = pos;
p.world_pos = pos;
if p.lod == 2 {
let dance = if music.playing {
sinp!(s_bt05, c_bt05, p)
} else {
sinp!(s_t09, c_t09, p)
};
let phones_time_far = st == "BREAKDOWN" || energy < 0.55 || !music.playing;
let phone_on = p.phone && (phones_time_far || (p.seed * 7.31).fract() < 0.45);
p.phone_glow += ((if phone_on { 1.0 } else { 0.0 }) - p.phone_glow)
* (dt * 3.0).min(1.0);
p.pose.crouch = ((anticipate + land + groove_crouch) * walk).clamp(0.0, 0.16);
p.pose.hip_x = dance * 0.03 * walk;
p.pose.hip_roll = dance * 0.05 * walk;
p.pose.torso_pitch = (-0.04 - exc * 0.07) * walk;
p.pose.torso_roll = -dance * 0.04 * walk;
p.pose.torso_yaw = dance * 0.05 * exc * walk;
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
p.pose.torso_pitch * 0.25,
yaw,
p.pose.hip_roll * 0.6,
);
continue;
}
let sway_freq = match p.groove {
1 => 1.0,
2 => 0.5,
_ => 0.5,
};
let sway_amp = match p.groove {
2 => 0.45,
_ => 1.0,
};
let dance = if music.playing {
if sway_freq > 0.75 { sinp!(s_bt1, c_bt1, p) } else { sinp!(s_bt05, c_bt05, p) }
} else {
sinp!(s_t09, c_t09, p)
};
let idle_sway = sin17!(s_t055, c_t055, p);
let sway = (dance * (0.35 + 0.65 * exc) + idle_sway * 0.25 * (1.0 - exc))
* sway_amp
* walk;
let crouch_t = ((anticipate + land + groove_crouch) * walk)
.clamp(0.0, 0.16);
let lean_t = (-0.035 - exc * 0.085 - crouch_t * 0.55
+ pulse * 0.022 * exc
- walking * 0.075)
* walk;
let head_pitch_t = (-pulse * 0.10 * exc - crouch_t * 0.35 + drop_k * 0.16
+ sinp!(s_t08, c_t08, p) * 0.03 * (1.0 - exc))
* walk;
let head_yaw_t = (sin23!(s_t023, c_t023, p) * 0.20 * (1.0 - exc * 0.7)
+ dance * 0.05 * exc)
* walk;
let mut up = smoothstep(0.15, 0.60, exc);
if buildup {
up = up.max(0.90);
}
if music.playing && energy > 0.72 {
up = up.max(0.78 + 0.22 * p.seed);
}
if music.playing && (st == "BREAKDOWN" || energy < 0.42) {
up = up.max(0.60 + 0.25 * p.seed);
}
if drop_k > 0.0 {
up = 1.0;
}
let phone_on = p.phone && (phones_time || (p.seed * 7.31).fract() < 0.45);
p.phone_glow += ((if phone_on { 1.0 } else { 0.0 }) - p.phone_glow)
* (dt * 3.0).min(1.0);
if p.phone_glow > 0.4 {
up = up.max(0.85);
}
let wave = sinp!(s_t31, c_t31, p) * 0.26 * up + pulse * 0.18 * up;
let wave_fwd = sinp!(s_t31b, c_t31b, p) * 0.30 * up;
let sway_arm = dance * 0.14 * (1.0 - up) + idle_sway * 0.05;
let walk_swing = step_sin * 0.42 * walking;
let (mut up_l, mut up_r) = (up, up);
match p.style {
1 => up_l *= 0.40,
3 => {
up_l *= 0.62;
up_r *= 0.62;
}
_ => {}
}
if p.phone_glow > 0.4 {
up_r = up_r.max(0.95);
}
let mut arm_l_t = 0.16 + up_l * 2.78 + wave * up_l.max(0.15) + sway_arm * 0.4;
let mut arm_r_t = 0.16 + up_r * 2.78 - wave * up_r.max(0.15) - sway_arm * 0.4;
let mut fwd_l_t = wave_fwd * up_l + sway_arm + walk_swing;
let mut fwd_r_t = -wave_fwd * up_r - sway_arm - walk_swing;
let elbow_sin = sinp!(s_t31c, c_t31c, p);
let mut elbow_l_t = 0.30 - up_l * 0.18 + elbow_sin * 0.22 * up_l;
let mut elbow_r_t = 0.30 - up_r * 0.18 - elbow_sin * 0.22 * up_r;
if p.style == 2 && up > 0.35 && drop_k == 0.0 {
let clap = sinp!(s_t64, c_t64, p).abs() * up;
arm_l_t -= clap * 0.34;
arm_r_t -= clap * 0.34;
elbow_l_t += clap * 0.35;
elbow_r_t += clap * 0.35;
fwd_l_t += 0.25 * up;
fwd_r_t += 0.25 * up;
}
if p.phone_glow > 0.4 {
elbow_r_t = elbow_r_t.min(0.14);
fwd_r_t *= 0.35;
}
let leg_t = if walking > 0.01 {
step_sin * 0.48 * walking
} else {
dance * 0.07 * exc * walk
};
let person_visible = p.visible;
let pose = &mut p.pose;
pose.crouch = spring(pose.crouch, crouch_t, k_crouch);
pose.hip_x = spring(pose.hip_x, sway * 0.034, k_hip);
pose.hip_roll = spring(pose.hip_roll, sway * 0.055, k_hip);
pose.torso_pitch = spring(pose.torso_pitch, lean_t, k_torso_pitch);
pose.torso_roll = spring(pose.torso_roll, -sway * 0.045, k_torso_roll);
pose.torso_yaw = spring(pose.torso_yaw, dance * 0.07 * exc * walk, k_torso_yaw);
pose.head_pitch = spring(pose.head_pitch, head_pitch_t, k_head_pitch);
pose.head_yaw = spring(pose.head_yaw, head_yaw_t, k_head_yaw);
pose.head_roll = spring(pose.head_roll, sway * 0.035, k_head_roll);
pose.arm_l = spring(pose.arm_l, arm_l_t, k_arm);
pose.arm_r = spring(pose.arm_r, arm_r_t, k_arm);
pose.arm_fwd_l = spring(pose.arm_fwd_l, fwd_l_t, k_arm_fwd);
pose.arm_fwd_r = spring(pose.arm_fwd_r, fwd_r_t, k_arm_fwd);
pose.elbow_l = spring(pose.elbow_l, elbow_l_t, k_elbow);
pose.elbow_r = spring(pose.elbow_r, elbow_r_t, k_elbow);
pose.leg_swing = spring(pose.leg_swing, leg_t, k_leg);
let shadow_t = if person_visible {
(1.0 - (jump * 1.15).clamp(0.0, 0.42)) * walk.max(0.25)
} else {
0.0
};
pose.shadow_k = spring(pose.shadow_k, shadow_t, k_shadow);
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
pose.torso_pitch * 0.25,
yaw,
pose.hip_roll * 0.6,
);
}
}
fn apply_pose(
state: Res<CrowdState>,
persons: Query<&Person>,
mut parts: Query<(&Part, &mut Transform)>,
) {
let frame_even = state.frame % 2 == 0;
for (part, mut tr) in &mut parts {
let Ok(p) = persons.get(part.person) else {
continue;
};
if !p.visible || (p.lod == 2 && p.parity != frame_even) {
continue;
}
let pose = &p.pose;
match part.kind {
PART_PELVIS => {
tr.translation = part.base + Vec3::new(pose.hip_x, -pose.crouch, 0.0);
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
pose.torso_pitch * 0.45,
0.0,
pose.hip_roll,
);
}
PART_LOWER | PART_BODY => {
let squash = 1.0 - pose.crouch * 0.55;
tr.translation = part.base + Vec3::new(pose.hip_x * 0.7, 0.0, 0.0);
tr.scale = Vec3::new(1.0 + pose.crouch * 0.18, squash, 1.0);
tr.rotation = if part.kind == PART_BODY {
Quat::from_euler(
EulerRot::XYZ,
pose.torso_pitch * 0.8,
pose.torso_yaw * 0.6,
pose.hip_roll + pose.torso_roll * 0.5,
)
} else {
Quat::from_rotation_z(pose.hip_roll)
};
}
PART_LEG_L | PART_LEG_R => {
let side = if part.kind == PART_LEG_L { 1.0 } else { -1.0 };
tr.translation =
part.base + Vec3::new(pose.hip_x, -pose.crouch * 0.55, 0.0);
tr.rotation = Quat::from_rotation_z(side * -0.035 + pose.hip_roll * 0.7)
* Quat::from_rotation_x(side * pose.leg_swing - pose.crouch * 0.5);
}
PART_TORSO => {
tr.translation =
part.base + Vec3::new(pose.hip_x * 0.55, -pose.crouch, 0.0);
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
pose.torso_pitch,
pose.torso_yaw,
pose.torso_roll,
);
}
PART_HEAD => {
tr.translation = part.base;
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
pose.head_pitch,
pose.head_yaw,
pose.head_roll,
);
}
PART_UPPER_L | PART_ARM_L => {
tr.translation = part.base;
tr.rotation = Quat::from_rotation_z(-pose.arm_l)
* Quat::from_rotation_x(pose.arm_fwd_l);
}
PART_UPPER_R | PART_ARM_R => {
tr.translation = part.base;
tr.rotation = Quat::from_rotation_z(pose.arm_r)
* Quat::from_rotation_x(pose.arm_fwd_r);
}
PART_FORE_L => {
tr.translation = part.base;
tr.rotation = Quat::from_rotation_x(pose.elbow_l)
* Quat::from_rotation_z(-pose.elbow_l * 0.18);
}
PART_FORE_R => {
tr.translation = part.base;
tr.rotation = Quat::from_rotation_x(pose.elbow_r)
* Quat::from_rotation_z(pose.elbow_r * 0.18);
}
PART_SHADOW => {
if !p.visible || pose.shadow_k <= 0.01 {
tr.scale = Vec3::ZERO;
} else {
tr.translation =
Vec3::new(p.world_pos.x, 0.072, p.world_pos.z + 0.07);
tr.rotation = Quat::IDENTITY;
let s = pose.shadow_k * p.width;
tr.scale = Vec3::new(0.40 * s, 1.0, 0.36 * s);
}
}
_ => {}
}
}
}
fn apply_phones(
time: Res<Time>,
persons: Query<&Person>,
mut phones: Query<(&PhoneLight, &mut Transform)>,
) {
let t = time.elapsed_secs();
let (s_t63, c_t63) = (t * 6.3).sin_cos();
for (phone, mut tr) in &mut phones {
if let Ok(p) = persons.get(phone.person) {
if p.phone_glow < 0.001 && tr.scale.x == 0.0 {
continue;
}
let flick = s_t63 * p.trig[7] + c_t63 * p.trig[6];
let s = p.phone_glow * (0.92 + 0.08 * flick);
tr.scale = Vec3::new(s, s, s);
}
}
}
fn update_foreground(
time: Res<Time>,
music: Res<Music>,
field: Res<FieldColors>,
mats: Option<ResMut<CrowdMats>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut q: Query<(&Foreground, &mut Transform)>,
) {
let t = time.elapsed_secs();
let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
let silence_k: f32 = match music.silence_stage { 2 => 0.04, 1 => 0.35, _ => 1.0 };
let pulse = music.pulse();
let (s_t14, c_t14) = (t * 1.4).sin_cos();
let (s_t06, c_t06) = (t * 0.6).sin_cos();
let (s_bt, c_bt) = (music.beat_total * PI * 0.5).sin_cos();
for (fg, mut tr) in &mut q {
let jump = if music.playing {
((music.beat_phase + fg.phase * 0.01) * PI).sin().abs().powf(0.8)
* (0.05 + 0.16 * energy) * fg.amp
} else {
(s_t14 * fg.cos_p + c_t14 * fg.sin_p) * 0.015
};
tr.translation = fg.base + Vec3::new(
(s_t06 * fg.cos_p + c_t06 * fg.sin_p) * 0.05 * fg.amp,
jump * silence_k.max(0.25),
0.0,
);
tr.rotation = Quat::from_euler(
EulerRot::XYZ,
-pulse * 0.03 * energy,
0.0,
(s_bt * fg.cos_p + c_bt * fg.sin_p) * 0.045 * (0.4 + energy),
);
}
if let Some(mut mats) = mats {
let k = (0.020 + 0.045 * pulse + 0.030 * energy) * silence_k;
let fg_rgb = [
0.008 + field.field[0] * k,
0.009 + field.field[1] * k,
0.016 + field.field[2] * k,
];
if fg_rgb.iter().zip(mats.last_fg).any(|(a, b)| (a - b).abs() > 0.0004) {
mats.last_fg = fg_rgb;
if let Some(mut m) = materials.get_mut(&mats.foreground) {
m.base_color = Color::srgb(fg_rgb[0], fg_rgb[1], fg_rgb[2]);
}
}
let hk = (0.05 + 0.10 * energy) * silence_k;
let haze_v = [field.field[0] * hk, field.field[1] * hk, field.field[2] * hk, 0.13 * silence_k + 0.02];
if haze_v.iter().zip(mats.last_haze).any(|(a, b)| (a - b).abs() > 0.0004) {
mats.last_haze = haze_v;
if let Some(mut m) = materials.get_mut(&mats.haze) {
m.emissive = LinearRgba::new(haze_v[0], haze_v[1], haze_v[2], 1.0);
m.base_color = Color::srgba(field.field[0], field.field[1], field.field[2], haze_v[3]);
}
}
}
}
