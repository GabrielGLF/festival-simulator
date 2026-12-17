use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use std::f32::consts::PI;
pub const EXPOSURE_EV100: f32 = 8.9;
pub const BLOOM_INTENSITY: f32 = 0.35;
pub const BLOOM_THRESHOLD: f32 = 0.85;
pub const AMBIENT_BRIGHTNESS: f32 = 36.0;
pub const MOONLIGHT_ILLUMINANCE: f32 = 700.0;
pub const SHADOW_MAP_SIZE: usize = 1024;
pub struct PostPlugin;
impl Plugin for PostPlugin {
fn build(&self, app: &mut App) {
app
.insert_resource(DirectionalLightShadowMap {
size: SHADOW_MAP_SIZE,
})
.add_systems(Startup, spawn_atmosphere)
.add_systems(Update, animate_haze);
}
}
pub fn cinematic_camera() -> impl Bundle {
(
Hdr,
Tonemapping::AgX,
Exposure {
ev100: EXPOSURE_EV100,
},
ColorGrading {
global: ColorGradingGlobal {
exposure: 0.0,
temperature: -0.015,
tint: 0.012,
hue: 0.0,
post_saturation: 1.22,
midtones_range: 0.12..0.65,
},
shadows: ColorGradingSection {
saturation: 1.10,
contrast: 1.15,
gamma: 0.96,
gain: 0.95,
lift: -0.025,
},
midtones: ColorGradingSection {
saturation: 1.12,
contrast: 1.08,
gamma: 0.95,
gain: 1.0,
lift: -0.01,
},
highlights: ColorGradingSection {
saturation: 1.10,
contrast: 1.05,
gamma: 1.0,
gain: 1.05,
lift: 0.0,
},
},
Bloom {
intensity: BLOOM_INTENSITY,
low_frequency_boost: 0.85,
low_frequency_boost_curvature: 0.85,
high_pass_frequency: 0.65,
prefilter: BloomPrefilter {
threshold: BLOOM_THRESHOLD,
threshold_softness: 0.35,
},
composite_mode: BloomCompositeMode::Additive,
max_mip_dimension: if crate::qa_light() { 256 } else { 1024 },
scale: Vec2::new(1.15, 0.9),
},
DistanceFog {
color: Color::srgb(0.014, 0.010, 0.042),
falloff: FogFalloff::Atmospheric {
extinction: Vec3::new(0.00080, 0.00075, 0.00060),
inscattering: Vec3::new(0.00026, 0.00016, 0.00048),
},
directional_light_color: Color::srgb(0.16, 0.07, 0.12),
directional_light_exponent: 8.0,
},
if crate::qa_light() { Msaa::Off } else { Msaa::Sample4 },
AmbientLight {
color: Color::srgb(0.24, 0.20, 0.72),
brightness: AMBIENT_BRIGHTNESS,
affects_lightmapped_meshes: true,
},
DebandDither::Disabled,
)
}
pub fn clear_color() -> Color {
Color::srgb(0.003, 0.002, 0.012)
}
pub fn moonlight() -> DirectionalLight {
DirectionalLight {
color: Color::srgb(0.55, 0.50, 1.0),
illuminance: MOONLIGHT_ILLUMINANCE,
shadow_maps_enabled: false,
shadow_depth_bias: 0.03,
shadow_normal_bias: 2.2,
..default()
}
}
pub fn moon_shadow_config() -> CascadeShadowConfig {
CascadeShadowConfigBuilder {
num_cascades: 1,
minimum_distance: 4.0,
maximum_distance: 95.0,
first_cascade_far_bound: 95.0,
overlap_proportion: 0.1,
}
.build()
}
fn hash01(x: u32, y: u32, seed: u32) -> f32 {
let mut h = x
.wrapping_mul(374_761_393)
^ y.wrapping_mul(668_265_263)
^ seed.wrapping_mul(2_246_822_519);
h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
((h ^ (h >> 16)) % 100_000) as f32 / 100_000.0
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
t * t * (3.0 - 2.0 * t)
}
fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
let (xi, yi) = (x.floor(), y.floor());
let (xf, yf) = (x - xi, y - yi);
let (u, v) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
let h = |dx: f32, dy: f32| hash01((xi + dx) as u32, (yi + dy) as u32, seed);
let a = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * u;
let b = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * u;
a + (b - a) * v
}
fn fbm(x: f32, y: f32, seed: u32) -> f32 {
0.55 * vnoise(x, y, seed)
+ 0.28 * vnoise(x * 2.1 + 7.3, y * 2.1 + 3.1, seed + 5)
+ 0.17 * vnoise(x * 4.3 + 13.7, y * 4.3 + 9.2, seed + 11)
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
pub fn sky_texture() -> Image {
const STOPS: [(f32, [f32; 3]); 6] = [
(0.00, [0.085, 0.028, 0.105]),
(0.05, [0.062, 0.022, 0.120]),
(0.14, [0.034, 0.024, 0.108]),
(0.30, [0.013, 0.013, 0.060]),
(0.56, [0.006, 0.006, 0.032]),
(1.00, [0.003, 0.002, 0.012]),
];
make_image(1024, 512, |x, y| {
let u = x as f32 / 1023.0;
let t = y as f32 / 511.0; // 0 = horizonte, 1 = zenite
let mut c = STOPS[STOPS.len() - 1].1;
for pair in STOPS.windows(2) {
let (t0, c0) = pair[0];
let (t1, c1) = pair[1];
if t >= t0 && t <= t1 {
let k = smoothstep(t0, t1, t);
c = [
c0[0] + (c1[0] - c0[0]) * k,
c0[1] + (c1[1] - c0[1]) * k,
c0[2] + (c1[2] - c0[2]) * k,
];
break;
}
}
let center_glow = (-((u - 0.5) / 0.42).powi(2)).exp();
let horizon = (1.0 - smoothstep(0.0, 0.14, t)) * (0.25 + 0.75 * center_glow);
c[0] += 0.045 * horizon;
c[1] += 0.016 * horizon;
c[2] += 0.038 * horizon;
let neb = fbm(u * 7.0, t * 4.0, 21);
let neb_k = smoothstep(0.52, 0.92, neb) * smoothstep(0.08, 0.42, t);
c[0] += 0.030 * neb_k;
c[1] += 0.010 * neb_k;
c[2] += 0.055 * neb_k;
let bh_d = (((u - 0.5) / 0.30).powi(2) + ((t - 0.57) / 0.20).powi(2)).sqrt();
let bh_halo = (-bh_d * bh_d * 2.2).exp();
c[0] += 0.016 * bh_halo;
c[1] += 0.006 * bh_halo;
c[2] += 0.030 * bh_halo;
let vein_n = fbm(u * 9.0 + 31.0, t * 16.0, 33);
let vein = smoothstep(0.035, 0.0, (vein_n - 0.58).abs()) * bh_halo;
c[0] += 0.055 * vein;
c[1] += 0.028 * vein;
c[2] += 0.006 * vein;
let band_d = ((t - 0.66) - (u - 0.5) * 0.55).abs();
let band = (-(band_d / 0.11).powi(2)).exp() * smoothstep(0.30, 0.55, t);
let clump = 0.55
+ 0.45 * hash01(x / 24, y / 24, 7)
+ 0.25 * hash01(x / 6, y / 6, 8);
let mw = band * clump * 0.045;
c[0] += mw * 0.82;
c[1] += mw * 0.86;
c[2] += mw * 1.15;
let density = 0.0034 * smoothstep(0.08, 0.55, t) * (1.0 + 1.6 * band);
let h = hash01(x, y, 1);
if h > 1.0 - density {
let mag = hash01(x, y, 2);
let bright = 0.34 + 0.66 * mag.powi(4);
let temp = hash01(x, y, 3);
let star = [
0.72 + 0.28 * temp,
0.82 + 0.02 * temp,
1.0 - 0.42 * temp,
];
let k = bright * (0.35 + 0.65 * t);
c[0] += star[0] * k;
c[1] += star[1] * k;
c[2] += star[2] * k;
}
let dither = (hash01(x, y, 4) - 0.5) / 255.0;
[
((c[0] + dither).clamp(0.0, 1.0) * 255.0) as u8,
((c[1] + dither).clamp(0.0, 1.0) * 255.0) as u8,
((c[2] + dither).clamp(0.0, 1.0) * 255.0) as u8,
255,
]
})
}
fn radial_texture() -> Image {
make_image(256, 256, |x, y| {
let dx = x as f32 / 255.0 - 0.5;
let dy = y as f32 / 255.0 - 0.5;
let r = (dx * dx + dy * dy).sqrt() * 2.0; // 0 centro, 1 borda
let a = (1.0 - smoothstep(0.15, 1.0, r)).powf(1.7);
[255, 255, 255, (a * 255.0) as u8]
})
}
#[derive(Component)]
struct HazeCard {
base_x: f32,
phase: f32,
mat: Handle<StandardMaterial>,
tint: [f32; 3],
base_alpha: f32,
}
pub fn spawn_blob_shadow(
commands: &mut Commands,
meshes: &mut Assets<Mesh>,
materials: &mut Assets<StandardMaterial>,
images: &mut Assets<Image>,
pos: Vec3,
size: Vec2,
alpha: f32,
) {
let tex = images.add(radial_texture());
let mat = materials.add(StandardMaterial {
base_color: Color::srgba(0.0, 0.0, 0.02, alpha),
base_color_texture: Some(tex),
unlit: true,
alpha_mode: AlphaMode::Blend,
depth_bias: 1.0,
fog_enabled: false,
..default()
});
commands.spawn((
Mesh3d(meshes.add(Circle::new(1.0))),
MeshMaterial3d(mat),
Transform::from_translation(pos)
.with_rotation(Quat::from_rotation_x(-PI / 2.0))
.with_scale(Vec3::new(size.x, size.y, 1.0)),
));
}
fn spawn_atmosphere(
mut commands: Commands,
mut meshes: ResMut<Assets<Mesh>>,
mut materials: ResMut<Assets<StandardMaterial>>,
mut images: ResMut<Assets<Image>>,
) {
let radial = images.add(radial_texture());
let unit_plane = meshes.add(Plane3d::new(Vec3::Z, Vec2::ONE));
let unit_circle = meshes.add(Circle::new(1.0));
let haze: [(Vec3, Vec2, [f32; 3], f32); 7] = [
(Vec3::new(0.0, 11.0, -24.0), Vec2::new(95.0, 24.0), [0.62, 0.12, 0.95], 0.060),
(Vec3::new(-30.0, 8.0, -16.0), Vec2::new(55.0, 16.0), [0.04, 0.28, 0.95], 0.050),
(Vec3::new(30.0, 8.0, -16.0), Vec2::new(55.0, 16.0), [0.90, 0.16, 0.62], 0.050),
(Vec3::new(0.0, 18.0, -52.0), Vec2::new(150.0, 38.0), [0.28, 0.08, 0.78], 0.050),
(Vec3::new(0.0, 3.2, 6.0), Vec2::new(80.0, 9.0), [0.22, 0.14, 0.85], 0.030),
(Vec3::new(0.0, 5.0, -8.0), Vec2::new(70.0, 12.0), [0.48, 0.12, 0.95], 0.035),
(Vec3::new(0.0, 27.0, -62.0), Vec2::new(135.0, 32.0), [1.00, 0.52, 0.16], 0.026),
];
for (i, (pos, size, tint, alpha)) in haze.into_iter().enumerate() {
let mat = materials.add(StandardMaterial {
base_color: Color::srgba(tint[0], tint[1], tint[2], alpha),
base_color_texture: Some(radial.clone()),
emissive: LinearRgba::new(tint[0] * 0.5, tint[1] * 0.5, tint[2] * 0.5, 1.0),
emissive_texture: Some(radial.clone()),
unlit: true,
alpha_mode: AlphaMode::Add,
cull_mode: None,
fog_enabled: false,
..default()
});
commands.spawn((
HazeCard {
base_x: pos.x,
phase: i as f32 * 1.37,
mat: mat.clone(),
tint,
base_alpha: alpha,
},
Mesh3d(unit_plane.clone()),
MeshMaterial3d(mat),
Transform::from_translation(pos)
.with_scale(Vec3::new(size.x / 2.0, size.y / 2.0, 1.0)),
));
}
let crowd_blob_mat = materials.add(StandardMaterial {
base_color: Color::srgba(0.0, 0.0, 0.01, 0.20),
base_color_texture: Some(radial.clone()),
unlit: true,
alpha_mode: AlphaMode::Blend,
depth_bias: 1.0,
fog_enabled: false,
..default()
});
let blob_mat = materials.add(StandardMaterial {
base_color: Color::srgba(0.0, 0.0, 0.01, 0.38),
base_color_texture: Some(radial),
unlit: true,
alpha_mode: AlphaMode::Blend,
depth_bias: 1.0,
fog_enabled: false,
..default()
});
let blobs: [(Vec3, Vec2); 14] = [
(Vec3::new(0.0, 0.09, 0.0), Vec2::new(37.0, 29.0)),
(Vec3::new(0.0, 0.08, -19.0), Vec2::new(34.0, 6.0)),
(Vec3::new(-25.0, 0.07, -30.0), Vec2::new(5.5, 5.5)),
(Vec3::new(25.0, 0.07, -30.0), Vec2::new(5.5, 5.5)),
(Vec3::new(-16.8, 0.07, -30.5), Vec2::new(4.0, 4.0)),
(Vec3::new(16.8, 0.07, -30.5), Vec2::new(4.0, 4.0)),
(Vec3::new(-20.5, 0.07, -34.5), Vec2::new(4.5, 4.5)),
(Vec3::new(20.5, 0.07, -34.5), Vec2::new(4.5, 4.5)),
(Vec3::new(-37.0, 0.07, -26.0), Vec2::new(9.0, 5.0)),
(Vec3::new(37.0, 0.07, -26.0), Vec2::new(9.0, 5.0)),
(Vec3::new(-52.0, 0.07, -44.0), Vec2::new(10.0, 8.0)),
(Vec3::new(52.0, 0.07, -44.0), Vec2::new(10.0, 8.0)),
(Vec3::new(58.0, 0.07, -78.0), Vec2::new(13.0, 7.0)),
(Vec3::new(0.0, 2.44, -24.8), Vec2::new(5.5, 2.6)),
];
for (i, (pos, size)) in blobs.into_iter().enumerate() {
let mat = if i == 0 {
crowd_blob_mat.clone()
} else {
blob_mat.clone()
};
commands.spawn((
Mesh3d(unit_circle.clone()),
MeshMaterial3d(mat),
Transform::from_translation(pos)
.with_rotation(Quat::from_rotation_x(-PI / 2.0))
.with_scale(Vec3::new(size.x, size.y, 1.0)),
));
}
}
fn animate_haze(
time: Res<Time>,
mut q: Query<(&HazeCard, &mut Transform)>,
mut materials: ResMut<Assets<StandardMaterial>>,
) {
let t = time.elapsed_secs();
for (card, mut tr) in &mut q {
let x = card.base_x + (t * 0.07 + card.phase).sin() * 2.2;
if (x - tr.translation.x).abs() > 0.005 {
tr.translation.x = x;
}
let k = 0.82 + 0.18 * (t * 0.11 + card.phase * 1.7).sin();
let alpha = card.base_alpha * k;
let stale = materials
.get(&card.mat)
.map(|m| (m.base_color.alpha() - alpha).abs() > 0.0002)
.unwrap_or(false);
if stale {
if let Some(mut m) = materials.get_mut(&card.mat) {
m.base_color =
Color::srgba(card.tint[0], card.tint[1], card.tint[2], alpha);
}
}
}
}
