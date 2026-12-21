use crate::light::FieldColors;
use crate::music::Music;
use bevy::asset::embedded_asset;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use std::f32::consts::{PI, TAU};
pub const CROWD_COUNT: usize = 5000;
const PHASES: usize = 8;
const ARRIVALS: usize = 4;
const PHONE_BANDS: usize = 12;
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
}
#[derive(Resource)]
struct CrowdState {
    level: f32,
    hands: f32,
    phones: f32,
    energy_k: f32,
    drop_timer: f32,
}
impl Default for CrowdState {
    fn default() -> Self {
        Self {
            level: 0.72,
            hands: 0.0,
            phones: 0.0,
            energy_k: 0.5,
            drop_timer: 0.0,
        }
    }
}
#[derive(Component)]
struct Chunk {
    phase: usize,
    arrival: usize,
    kind: u8,
    band: usize,
}
#[derive(Resource)]
struct CrowdMats {
    body: CutoutHandle,
    arms: Handle<StandardMaterial>,
    phones: Vec<Handle<StandardMaterial>>,
    foreground: CutoutHandle,
    haze: Handle<StandardMaterial>,
    last: [f32; 12],
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct CrowdCutout {
    #[uniform(0)]
    tint: LinearRgba,
    #[texture(1)]
    #[sampler(2)]
    atlas: Handle<Image>,
}
impl Material for CrowdCutout {
    fn fragment_shader() -> ShaderRef {
        "embedded://show3d/crowd_cutout.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.42)
    }
    fn enable_shadows() -> bool {
        false
    }
    fn enable_prepass() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

enum CutoutHandle {
    Optimized(Handle<CrowdCutout>),
    Baseline(Handle<StandardMaterial>),
}
impl CutoutHandle {
    fn new(
        atlas: &Handle<Image>,
        color: Color,
        baseline: bool,
        cutouts: &mut Assets<CrowdCutout>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        if baseline {
            Self::Baseline(materials.add(StandardMaterial {
                base_color: color,
                base_color_texture: Some(atlas.clone()),
                alpha_mode: AlphaMode::Mask(0.42),
                cull_mode: None,
                unlit: true,
                ..default()
            }))
        } else {
            Self::Optimized(cutouts.add(CrowdCutout {
                tint: color.to_linear(),
                atlas: atlas.clone(),
            }))
        }
    }
    fn attach(&self, entity: &mut EntityCommands) {
        match self {
            Self::Optimized(handle) => {
                entity.insert(MeshMaterial3d(handle.clone()));
            }
            Self::Baseline(handle) => {
                entity.insert(MeshMaterial3d(handle.clone()));
            }
        }
    }
    fn set_tint(
        &self,
        color: Color,
        cutouts: &mut Assets<CrowdCutout>,
        materials: &mut Assets<StandardMaterial>,
    ) {
        match self {
            Self::Optimized(handle) => {
                if let Some(mut mat) = cutouts.get_mut(handle) {
                    mat.tint = color.to_linear();
                }
            }
            Self::Baseline(handle) => {
                if let Some(mut mat) = materials.get_mut(handle) {
                    mat.base_color = color;
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn crowd_mode() -> String {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalCrowdMode, getter)]
        static MODE: wasm_bindgen::JsValue;
    }
    MODE.as_string().unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn crowd_mode() -> String {
    String::new()
}

pub struct CrowdPlugin;
impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "crowd_cutout.wesl");
        app.add_plugins(MaterialPlugin::<CrowdCutout>::default())
            .init_resource::<CrowdState>()
            .add_systems(Startup, spawn_crowd)
            .add_systems(Update, update_crowd);
    }
}
fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (pa - ba * h).length()
}
fn ellipse(p: Vec2, c: Vec2, r: Vec2) -> f32 {
    let q = (p - c) / r;
    (q.length() - 1.0) * r.x.min(r.y)
}
fn body_sdf(p: Vec2, variant: usize) -> f32 {
    let wide = [0.185, 0.165, 0.20, 0.175, 0.19, 0.16, 0.205, 0.18][variant];
    let head_r = [0.105, 0.095, 0.11, 0.10, 0.115, 0.092, 0.108, 0.098][variant];
    let mut d = ellipse(p, Vec2::new(0.5, 0.60), Vec2::new(wide, 0.27));
    d = d.min(ellipse(
        p,
        Vec2::new(0.5, 0.79),
        Vec2::new(wide * 1.08, 0.10),
    ));
    d = d.min(ellipse(
        p,
        Vec2::new(0.5, 0.915),
        Vec2::new(head_r, head_r * 1.12),
    ));
    d = d.min(seg_dist(p, Vec2::new(0.43, 0.46), Vec2::new(0.415, 0.02)) - 0.062);
    d = d.min(seg_dist(p, Vec2::new(0.57, 0.46), Vec2::new(0.585, 0.02)) - 0.062);
    let (al, ar) = match variant % 4 {
        0 => (Vec2::new(0.24, 0.38), Vec2::new(0.76, 0.38)),
        1 => (Vec2::new(0.22, 0.52), Vec2::new(0.78, 0.40)),
        2 => (Vec2::new(0.25, 0.40), Vec2::new(0.77, 0.55)),
        _ => (Vec2::new(0.27, 0.46), Vec2::new(0.73, 0.46)),
    };
    d = d.min(seg_dist(p, Vec2::new(0.5 - wide * 0.92, 0.78), al) - 0.045);
    d = d.min(seg_dist(p, Vec2::new(0.5 + wide * 0.92, 0.78), ar) - 0.045);
    if variant == 1 || variant == 5 {
        d = d.min(ellipse(
            p,
            Vec2::new(0.5, 0.86),
            Vec2::new(head_r * 1.25, 0.16),
        ));
    }
    if variant == 3 || variant == 6 {
        d = d.min(ellipse(
            p,
            Vec2::new(0.5, 0.965),
            Vec2::new(head_r * 1.35, 0.045),
        ));
    }
    d
}
fn arms_sdf(p: Vec2, variant: usize) -> f32 {
    let (hl, hr) = match variant {
        0 => (Vec2::new(0.16, 0.99), Vec2::new(0.84, 0.99)),
        1 => (Vec2::new(0.20, 0.96), Vec2::new(0.74, 0.72)),
        2 => (Vec2::new(0.30, 1.0), Vec2::new(0.70, 1.0)),
        _ => (Vec2::new(0.14, 0.88), Vec2::new(0.86, 0.94)),
    };
    let mut d = seg_dist(p, Vec2::new(0.33, 0.76), hl) - 0.042;
    d = d.min(seg_dist(p, Vec2::new(0.67, 0.76), hr) - 0.042);
    d = d.min(ellipse(p, hl, Vec2::new(0.05, 0.06)));
    d = d.min(ellipse(p, hr, Vec2::new(0.05, 0.06)));
    d
}
fn atlas_image() -> Image {
    let eclipse = crate::eclipse::active();
    let (w, h) = (1024u32, 512u32);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for py in 0..h {
        for px in 0..w {
            let col = (px / 128) as usize;
            let row = (py / 256) as usize;
            let u = (px % 128) as f32 / 127.0;
            let v = 1.0 - (py % 256) as f32 / 255.0;
            let p = Vec2::new(u, v);
            let (mut shade, mut alpha) = (0.0f32, 0.0f32);
            if row == 0 {
                let d = body_sdf(p, col);
                alpha = ((0.008 - d) / 0.016).clamp(0.0, 1.0);
                let rim = (1.0 - (d.abs() / 0.020)).clamp(0.0, 1.0).powf(1.5);
                let top_w = 0.18 + 0.82 * ((v - 0.52) / 0.48).clamp(0.0, 1.0).powf(1.4);
                shade = 0.045 + 0.055 * v * v + 0.95 * rim * top_w;
            } else if col < 4 {
                let d = arms_sdf(p, col);
                alpha = ((0.007 - d) / 0.014).clamp(0.0, 1.0);
                let rim = (1.0 - (d.abs() / 0.014)).clamp(0.0, 1.0).powf(1.5);
                let top_w = 0.25 + 0.75 * ((v - 0.70) / 0.30).clamp(0.0, 1.0);
                shade = 0.04 + 0.04 * v + 0.80 * rim * top_w;
            } else if col == 4 {
                let q = (p - Vec2::new(0.5, 0.5)).abs();
                let rect = (q.x - 0.09).max(q.y - 0.18);
                alpha = ((0.015 - rect) / 0.04).clamp(0.0, 1.0);
                let halo = (1.0 - (p - Vec2::new(0.5, 0.5)).length() / 0.5).clamp(0.0, 1.0);
                alpha = alpha.max(halo * halo * 0.02);
                shade = 1.0;
            } else if col == 5 {
                let d = ellipse(p, Vec2::new(0.5, 0.5), Vec2::new(0.46, 0.34));
                alpha = ((0.014 - d) / 0.028).clamp(0.0, 1.0);
                let rim = (1.0 - (d.abs() / 0.030)).clamp(0.0, 1.0).powf(1.5);
                shade = 0.03 + 0.035 * (1.0 - (p - Vec2::new(0.5, 0.5)).length()) + 0.30 * rim;
            }
            if eclipse && (row == 0 || col < 4 || col == 5) {
                shade = (shade * 1.65 + 0.14).min(1.);
            }
            shade *= (alpha * 1.15).min(1.0);
            let i = ((py * w + px) * 4) as usize;
            let s = (shade.clamp(0.0, 1.0) * 255.0) as u8;
            data[i] = s;
            data[i + 1] = s;
            data[i + 2] = s;
            data[i + 3] = (alpha * 255.0) as u8;
        }
    }
    const MIPS: u32 = 6;
    let mut full = data;
    let (mut sw, mut sh) = (w, h);
    let mut src_off = 0usize;
    for level in 1..MIPS {
        let (dw, dh) = (sw / 2, sh / 2);
        let cell_w = (128u32 >> level).max(1);
        let cell_h = (256u32 >> level).max(1);
        let dst_off = full.len();
        full.resize(dst_off + (dw * dh * 4) as usize, 0);
        for py in 0..dh {
            for px in 0..dw {
                let (mut acc, mut a_acc) = (0.0f32, 0.0f32);
                for dy in 0..2u32 {
                    for dx in 0..2u32 {
                        let si = src_off + (((py * 2 + dy) * sw + px * 2 + dx) * 4) as usize;
                        let a = full[si + 3] as f32 / 255.0;
                        acc += (full[si] as f32 / 255.0).powf(2.2) * a;
                        a_acc += a;
                    }
                }
                let a_avg = a_acc / 4.0;
                let shade_lin = if a_avg > 1e-4 { acc / a_acc } else { 0.0 };
                let (col, row) = (px / cell_w, py / cell_h);
                let a_out = if row == 0 || col == 5 {
                    a_avg.powf(0.72)
                } else {
                    a_avg
                };
                let s = (shade_lin.powf(1.0 / 2.2).clamp(0.0, 1.0) * 255.0) as u8;
                let di = dst_off + ((py * dw + px) * 4) as usize;
                full[di] = s;
                full[di + 1] = s;
                full[di + 2] = s;
                full[di + 3] = (a_out.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        src_off = dst_off;
        sw = dw;
        sh = dh;
    }
    let mut img = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        full,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.texture_descriptor.mip_level_count = MIPS;
    img.sampler = bevy::image::ImageSampler::linear();
    img
}
fn cell_uv(col: usize, row: usize) -> (Vec2, Vec2) {
    let x0 = col as f32 / 8.0;
    let y0 = row as f32 / 2.0;
    (Vec2::new(x0, y0), Vec2::new(x0 + 1.0 / 8.0, y0 + 0.5))
}
#[derive(Clone, Copy)]
struct BodyCard {
    center: Vec3,
    width: f32,
    height: f32,
    variant: usize,
    tint: [f32; 4],
}

#[derive(Default)]
struct Builder {
    pos: Vec<[f32; 3]>,
    norm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Builder {
    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, cell: (usize, usize), tint: [f32; 4]) {
        self.quad_sub(corners, normal, cell, tint, [0.0, 0.0, 1.0, 1.0]);
    }
    fn quad_sub(
        &mut self,
        corners: [Vec3; 4],
        normal: Vec3,
        cell: (usize, usize),
        tint: [f32; 4],
        sub: [f32; 4],
    ) {
        let (mn, mx) = cell_uv(cell.0, cell.1);
        let (cw, ch) = (mx.x - mn.x, mx.y - mn.y);
        let uvs = [
            Vec2::new(mn.x + sub[0] * cw, mn.y + (1.0 - sub[1]) * ch),
            Vec2::new(mn.x + sub[2] * cw, mn.y + (1.0 - sub[1]) * ch),
            Vec2::new(mn.x + sub[2] * cw, mn.y + (1.0 - sub[3]) * ch),
            Vec2::new(mn.x + sub[0] * cw, mn.y + (1.0 - sub[3]) * ch),
        ];
        let base = self.pos.len() as u32;
        for i in 0..4 {
            self.pos.push(corners[i].into());
            self.norm.push(normal.into());
            self.uv.push(uvs[i].into());
            self.col.push(tint);
        }
        self.idx
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    fn impostor(&mut self, c: Vec3, w: f32, h: f32, variant: usize, tint: [f32; 4], cap: bool) {
        let (hw, hd) = (w / 2.0, w * 0.30);
        let (x0, x1) = (-hw + 0.165 * w, -hw + 0.835 * w);
        self.quad_sub(
            [
                c + Vec3::new(x0, 0.0, 0.0),
                c + Vec3::new(x1, 0.0, 0.0),
                c + Vec3::new(x1, h, 0.0),
                c + Vec3::new(x0, h, 0.0),
            ],
            Vec3::Z,
            (variant, 0),
            tint,
            [0.165, 0.0, 0.835, 1.0],
        );
        let (z0, z1) = (hd - 0.165 * 2.0 * hd, hd - 0.835 * 2.0 * hd);
        self.quad_sub(
            [
                c + Vec3::new(0.0, 0.0, z0),
                c + Vec3::new(0.0, 0.0, z1),
                c + Vec3::new(0.0, h, z1),
                c + Vec3::new(0.0, h, z0),
            ],
            Vec3::X,
            (variant, 0),
            tint,
            [0.165, 0.0, 0.835, 1.0],
        );
        if cap {
            let y = h * 0.86;
            let (cx0, cx1) = (-hw + 0.04 * w, -hw + 0.96 * w);
            let (cz0, cz1) = (hd - 0.16 * 2.0 * hd, hd - 0.84 * 2.0 * hd);
            self.quad_sub(
                [
                    c + Vec3::new(cx0, y, cz0),
                    c + Vec3::new(cx1, y, cz0),
                    c + Vec3::new(cx1, y, cz1),
                    c + Vec3::new(cx0, y, cz1),
                ],
                Vec3::Y,
                (5, 1),
                tint,
                [0.04, 0.16, 0.96, 0.84],
            );
        }
    }
    fn finish(self) -> Mesh {
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.norm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        m.insert_indices(Indices::U32(self.idx));
        m
    }
}
const TINTS: &[[f32; 3]] = &[
    [0.17, 0.165, 0.175],
    [0.145, 0.145, 0.155],
    [0.185, 0.175, 0.18],
    [0.16, 0.16, 0.17],
    [0.15, 0.155, 0.16],
    [0.19, 0.18, 0.175],
    [0.14, 0.145, 0.155],
    [0.17, 0.16, 0.17],
    [0.20, 0.19, 0.185],
    [0.155, 0.16, 0.165],
    [0.175, 0.165, 0.165],
    [0.16, 0.165, 0.17],
];
fn spawn_crowd(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut cutouts: ResMut<Assets<CrowdCutout>>,
) {
    let mode = crowd_mode();
    let baseline = mode == "baseline";
    if mode == "off" {
        return;
    }
    let mut rng = Rng(0xC20D_2026_1217);
    let atlas = images.add(atlas_image());
    let body_mat = CutoutHandle::new(
        &atlas,
        Color::srgb(0.72, 0.04, 0.05),
        baseline,
        &mut cutouts,
        &mut materials,
    );
    let arms_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.72, 0.04, 0.05, 0.0),
        base_color_texture: Some(atlas.clone()),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let phones_mats: Vec<Handle<StandardMaterial>> = (0..PHONE_BANDS)
        .map(|_| {
            materials.add(StandardMaterial {
                base_color: Color::srgba(0.88, 0.86, 0.82, 0.0),
                base_color_texture: Some(atlas.clone()),
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                unlit: true,
                ..default()
            })
        })
        .collect();
    let fg_mat = CutoutHandle::new(
        &atlas,
        Color::srgb(0.39, 0.03, 0.04),
        baseline,
        &mut cutouts,
        &mut materials,
    );
    let count = if crate::qa_light() { 3500 } else { CROWD_COUNT };
    let mut body: [[Vec<BodyCard>; ARRIVALS]; PHASES] =
        std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
    let mut arms: Vec<Builder> = (0..PHASES).map(|_| Builder::default()).collect();
    let mut phones: Vec<Builder> = (0..PHONE_BANDS).map(|_| Builder::default()).collect();
    let mut placed = 0usize;
    let mut guard = 0usize;
    while placed < count && guard < count * 30 {
        guard += 1;
        let z = -19.0 + 62.0 * rng.f32().powf(0.82);
        let front = (43.0 - z) / 62.0;
        let hw = 27.0 + 10.0 * front;
        let x = if rng.f32() < 0.82 {
            (rng.f32() + rng.f32() - 1.0) * hw * 1.14
        } else {
            rng.range(-hw, hw)
        };
        if x.abs() > hw + 0.6 || x.abs() < 7.4 {
            continue;
        }
        let center = (-((x.abs() - 14.0) / 16.0).powi(2)).exp();
        let depth_k = 0.35 + 0.65 * (-((z - 9.0) / 17.0).powi(2)).exp();
        if rng.f32() > 0.45 + 0.55 * depth_k * (0.35 + 0.65 * center) {
            continue;
        }
        let h = rng.range(1.58, 1.92);
        let w = h * rng.range(0.55, 0.67);
        let variant = rng.pick(8);
        let tint3 = TINTS[rng.pick(TINTS.len())];
        let stage_k = 1.12 - 0.38 * ((z + 19.0) / 62.0).clamp(0.0, 1.0);
        let lum = stage_k * (0.92 + 0.13 * center) * rng.range(0.90, 1.08);
        let tint = [tint3[0] * lum, tint3[1] * lum, tint3[2] * lum, 1.0];
        let phase = rng.pick(PHASES);
        let dist_norm =
            (((x.abs() - 8.0).max(0.0) / 26.0).powi(2) + ((z - 4.0) / 27.0).powi(2)).sqrt();
        let rank = (0.03 + 0.60 * dist_norm + rng.f32() * 0.22).clamp(0.0, 0.995);
        let arrival = ((rank * ARRIVALS as f32) as usize).min(ARRIVALS - 1);
        let c = Vec3::new(x, 0.0, z);
        body[phase][arrival].push(BodyCard {
            center: c,
            width: w,
            height: h,
            variant,
            tint,
        });
        if rng.f32() < 0.42 {
            let av = rng.pick(4);
            let at = [tint[0] * 0.90, tint[1] * 0.90, tint[2] * 0.90, 1.0];
            let (hw2, hd) = (w / 2.0, w * 0.30);
            let (ax0, ax1) = (-hw2 + 0.08 * w, -hw2 + 0.92 * w);
            arms[phase].quad_sub(
                [
                    c + Vec3::new(ax0, h * 0.70, 0.02),
                    c + Vec3::new(ax1, h * 0.70, 0.02),
                    c + Vec3::new(ax1, h, 0.02),
                    c + Vec3::new(ax0, h, 0.02),
                ],
                Vec3::Z,
                (av, 1),
                at,
                [0.08, 0.70, 0.92, 1.0],
            );
            let (az0, az1) = (hd - 0.08 * 2.0 * hd, hd - 0.92 * 2.0 * hd);
            arms[phase].quad_sub(
                [
                    c + Vec3::new(0.02, h * 0.70, az0),
                    c + Vec3::new(0.02, h * 0.70, az1),
                    c + Vec3::new(0.02, h, az1),
                    c + Vec3::new(0.02, h, az0),
                ],
                Vec3::X,
                (av, 1),
                at,
                [0.08, 0.70, 0.92, 1.0],
            );
        }
        if rng.f32() < 0.09 {
            let band = (((x + 22.0) / 44.0) * PHONE_BANDS as f32) as usize;
            let band = band.min(PHONE_BANDS - 1);
            let pc = c + Vec3::new(rng.range(0.25, 0.45), h * rng.range(1.02, 1.16), -0.05);
            let s = rng.range(0.020, 0.032);
            let pa = rng.range(0.30, 0.85);
            phones[band].quad(
                [
                    pc + Vec3::new(-s, -s, 0.0),
                    pc + Vec3::new(s, -s, 0.0),
                    pc + Vec3::new(s, s, 0.0),
                    pc + Vec3::new(-s, s, 0.0),
                ],
                Vec3::Z,
                (4, 1),
                [1.0, 1.0, 1.0, pa],
            );
            phones[band].quad(
                [
                    pc + Vec3::new(0.0, -s, s),
                    pc + Vec3::new(0.0, -s, -s),
                    pc + Vec3::new(0.0, s, -s),
                    pc + Vec3::new(0.0, s, s),
                ],
                Vec3::X,
                (4, 1),
                [1.0, 1.0, 1.0, pa],
            );
        }
        placed += 1;
    }
    for (phase, by_arrival) in body.into_iter().enumerate() {
        for (arrival, mut cards) in by_arrival.into_iter().enumerate() {
            if cards.is_empty() {
                continue;
            }
            if !baseline {
                // A câmera principal olha do +Z para o palco. Prioriza a profundidade
                // dos corpos na frente, sem reordenar braços, celulares ou névoa.
                cards.sort_by(|a, b| b.center.z.total_cmp(&a.center.z));
            }
            let mut b = Builder::default();
            b.pos.reserve(cards.len() * 12);
            b.norm.reserve(cards.len() * 12);
            b.uv.reserve(cards.len() * 12);
            b.col.reserve(cards.len() * 12);
            b.idx.reserve(cards.len() * 18);
            for card in cards {
                b.impostor(
                    card.center,
                    card.width,
                    card.height,
                    card.variant,
                    card.tint,
                    true,
                );
            }
            body_mat.attach(&mut commands.spawn((
                Chunk {
                    phase,
                    arrival,
                    kind: 0,
                    band: 0,
                },
                Mesh3d(meshes.add(b.finish())),
                Transform::default(),
            )));
        }
    }
    for (phase, b) in arms.into_iter().enumerate() {
        if b.pos.is_empty() {
            continue;
        }
        commands.spawn((
            Chunk {
                phase,
                arrival: usize::MAX,
                kind: 1,
                band: 0,
            },
            Mesh3d(meshes.add(b.finish())),
            MeshMaterial3d(arms_mat.clone()),
            Transform::default(),
        ));
    }
    for (band, b) in phones.into_iter().enumerate() {
        if b.pos.is_empty() {
            continue;
        }
        commands.spawn((
            Chunk {
                phase: band % PHASES,
                arrival: usize::MAX,
                kind: 2,
                band,
            },
            Mesh3d(meshes.add(b.finish())),
            MeshMaterial3d(phones_mats[band].clone()),
            Transform::default(),
        ));
    }
    let mut fg: Vec<Builder> = (0..PHASES).map(|_| Builder::default()).collect();
    for _ in 0..220 {
        let z = rng.range(30.0, 44.0);
        let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        let x = side * rng.range(7.2, 22.0);
        let scale = rng.range(0.92, 1.05);
        let h = 1.85 * scale;
        let g = rng.range(0.13, 0.19);
        let tint = [g, g * 0.97, g * 1.02, 1.0];
        fg[rng.pick(PHASES)].impostor(Vec3::new(x, -0.15, z), h * 0.62, h, rng.pick(8), tint, true);
    }
    for side in [-1.0f32, 1.0] {
        for _ in 0..24 {
            let pos = Vec3::new(side * rng.range(25.0, 34.0), -0.1, rng.range(-6.0, 27.0));
            let h = rng.range(1.70, 1.95);
            let g = rng.range(0.13, 0.19);
            let tint = [g, g * 0.97, g * 1.02, 1.0];
            fg[rng.pick(PHASES)].impostor(pos, h * 0.62, h, rng.pick(8), tint, true);
        }
    }
    for (phase, b) in fg.into_iter().enumerate() {
        if b.pos.is_empty() {
            continue;
        }
        fg_mat.attach(&mut commands.spawn((
            Chunk {
                phase,
                arrival: usize::MAX,
                kind: 3,
                band: 0,
            },
            Mesh3d(meshes.add(b.finish())),
            Transform::default(),
        )));
    }
    let haze_tex = images.add({
        let (w, h) = (128u32, 64u32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        for py in 0..h {
            for px in 0..w {
                let u = px as f32 / 127.0;
                let v = py as f32 / 63.0;
                let edge = (u * PI).sin().powf(1.5);
                let vert = ((1.0 - v) * PI * 0.72).sin().clamp(0.0, 1.0);
                let i = ((py * w + px) * 4) as usize;
                data[i] = 255;
                data[i + 1] = 255;
                data[i + 2] = 255;
                data[i + 3] = (edge * vert * 46.0) as u8;
            }
        }
        let mut img = Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        img.sampler = bevy::image::ImageSampler::linear();
        img
    });
    let haze_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.42, 0.03, 0.04, 0.05),
        base_color_texture: Some(haze_tex),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    for (z, w, h) in [
        (19.0f32, 46.0f32, 4.2f32),
        (7.0, 50.0, 4.6),
        (-7.0, 54.0, 5.0),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::new(Vec3::Z, Vec2::new(w / 2.0, h / 2.0)))),
            MeshMaterial3d(haze_mat.clone()),
            Transform::from_translation(Vec3::new(0.0, h / 2.0 - 0.2, z)),
        ));
    }
    commands.insert_resource(CrowdMats {
        body: body_mat,
        arms: arms_mat,
        phones: phones_mats,
        foreground: fg_mat,
        haze: haze_mat,
        last: [-1.0; 12],
    });
}
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn update_crowd(
    time: Res<Time>,
    music: Res<Music>,
    field: Res<FieldColors>,
    mut state: ResMut<CrowdState>,
    mut mats: Option<ResMut<CrowdMats>>,
    mut cutouts: ResMut<Assets<CrowdCutout>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&Chunk, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let st = music.musical_state.as_str();
    if music.playing && energy > 0.45 {
        state.level += dt * (energy - 0.45) * 0.045;
    } else if !music.playing || energy < 0.28 {
        state.level -= dt * 0.0045;
    }
    state.level = state.level.clamp(0.10, 1.0);
    let vis_frac = 0.45 + 0.55 * state.level;
    if music.drop_edge || music.impact_edge {
        state.drop_timer = 1.4;
    }
    state.drop_timer = (state.drop_timer - dt).max(0.0);
    let drop_k = (state.drop_timer / 1.4).clamp(0.0, 1.0);
    let silence = music.silence_stage == 2;
    let hands_target = if silence {
        0.05
    } else {
        match st {
            "DROP" => 1.0,
            "BUILDUP" => 0.85,
            "HIGH_ENERGY" => 0.65,
            "GROOVE" => 0.30 + 0.30 * energy,
            "BREAKDOWN" => 0.18,
            _ => 0.10,
        }
    };
    let phones_target = if silence {
        0.45
    } else if st == "BREAKDOWN" || energy < 0.55 || !music.playing {
        0.38
    } else if st == "DROP" || st == "HIGH_ENERGY" {
        0.10
    } else {
        0.16
    };
    let k = (dt * 2.4).min(1.0);
    state.hands += (hands_target - state.hands) * k;
    state.phones += (phones_target - state.phones) * k;
    state.energy_k += (energy - state.energy_k) * k;
    let exc = state.energy_k;
    if let Some(m) = mats.as_mut() {
        let f = field.field;
        let dim = if silence {
            0.35
        } else if music.silence_stage == 1 {
            0.65
        } else {
            1.0
        };
        let mut want = [
            (0.10 + 0.62 * f[0]) * dim,
            (0.018 + 0.34 * f[1]) * dim,
            (0.022 + 0.36 * f[2]) * dim,
            state.hands,
            state.phones,
            (0.05 + 0.34 * f[0]) * dim,
            (0.012 + 0.18 * f[1]) * dim,
            (0.015 + 0.20 * f[2]) * dim,
            f[0] * 0.42,
            f[1] * 0.42,
            f[2] * 0.42,
            0.05 * dim,
        ];
        if crate::eclipse::active() {
            want[0] = 0.94 * dim;
            want[1] = 0.39 * dim;
            want[2] = 0.45 * dim;
            want[5] = 0.71 * dim;
            want[6] = 0.33 * dim;
            want[7] = 0.39 * dim;
        }
        let changed = |indices: &[usize], last: &[f32; 12]| {
            indices.iter().any(|&i| (want[i] - last[i]).abs() > 0.004)
        };
        let remember = |indices: &[usize], last: &mut [f32; 12]| {
            for &i in indices {
                last[i] = want[i];
            }
        };
        const BODY_RGB: &[usize] = &[0, 1, 2];
        const FG_RGB: &[usize] = &[5, 6, 7];
        const HAZE_RGBA: &[usize] = &[8, 9, 10, 11];
        if changed(BODY_RGB, &m.last) {
            m.body.set_tint(
                Color::srgb(want[0], want[1], want[2]),
                &mut cutouts,
                &mut materials,
            );
            remember(BODY_RGB, &mut m.last);
        }
        let arms = Color::srgba(want[0], want[1], want[2], want[3].clamp(0.0, 1.0));
        if materials
            .get(&m.arms)
            .is_some_and(|old| rgba_changed(old.base_color, arms))
        {
            if let Some(mut mat) = materials.get_mut(&m.arms) {
                mat.base_color = arms;
            }
        }
        let wave_pos = (music.beat_total / 8.0).fract() * (PHONE_BANDS as f32 + 4.0) - 2.0;
        for (band, handle) in m.phones.iter().enumerate() {
            let d = (band as f32 - wave_pos).abs();
            let wave = (1.0 - d / 3.0).clamp(0.0, 1.0);
            let a = (want[4] * (0.72 + 0.28 * wave * wave)).clamp(0.0, 1.0);
            if materials
                .get(handle)
                .is_some_and(|mat| (a - mat.base_color.alpha()).abs() > 0.004)
            {
                if let Some(mut mat) = materials.get_mut(handle) {
                    mat.base_color = Color::srgba(0.88, 0.86, 0.82, a);
                }
            }
        }
        if changed(FG_RGB, &m.last) {
            m.foreground.set_tint(
                Color::srgb(want[5], want[6], want[7]),
                &mut cutouts,
                &mut materials,
            );
            remember(FG_RGB, &mut m.last);
        }
        if changed(HAZE_RGBA, &m.last) {
            if let Some(mut mat) = materials.get_mut(&m.haze) {
                mat.base_color = Color::srgba(want[8], want[9], want[10], want[11]);
            }
            remember(HAZE_RGBA, &mut m.last);
        }
    }
    let bt = music.beat_total;
    let jump_amp = if music.playing && !silence {
        smoothstep(0.48, 0.92, exc) * 0.30 + drop_k * 0.26
    } else {
        0.0
    };
    let sway_amp = if silence { 0.015 } else { 0.03 + 0.10 * exc };
    // Os grupos de corpo, braços e celulares compartilham oito fases.
    let movement: [(f32, f32, f32); PHASES] = std::array::from_fn(|phase| {
        let ph = phase as f32 / PHASES as f32;
        let air = ((bt + ph * 0.35) * PI).sin().abs();
        let jump = air.powf(0.8) * jump_amp * (0.75 + 0.25 * (ph * TAU).sin().abs());
        let sway = ((bt * 0.5 + ph) * TAU).sin() * sway_amp;
        let bob = (t * 1.7 + ph * TAU).sin() * 0.012 * (1.0 - exc);
        (jump, sway, bob)
    });
    for (chunk, mut tr, mut vis) in &mut q {
        let (jump, sway, bob) = movement[chunk.phase];
        match chunk.kind {
            0 => {
                let band_lo = chunk.arrival as f32 / ARRIVALS as f32;
                let grow = smoothstep(band_lo, band_lo + 0.30, vis_frac);
                let next = if grow <= 0.01 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *vis != next {
                    *vis = next;
                }
                tr.translation = Vec3::new(sway * 0.35, jump + bob, 0.0);
                tr.scale = Vec3::new(1.0, grow.max(0.01), 1.0);
                tr.rotation = Quat::from_rotation_z(sway * 0.012);
            }
            1 => {
                let next = if state.hands <= 0.02 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *vis != next {
                    *vis = next;
                }
                tr.translation = Vec3::new(sway * 0.35, jump * 1.06 + bob, 0.0);
                tr.scale = Vec3::new(1.0, 0.92 + 0.08 * state.hands, 1.0);
                tr.rotation = Quat::from_rotation_z(sway * 0.016);
            }
            2 => {
                let next = if state.phones <= 0.02 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                if *vis != next {
                    *vis = next;
                }
                tr.translation = Vec3::new(sway * 0.35, jump + bob, 0.0);
                tr.scale = Vec3::ONE;
                tr.rotation = Quat::IDENTITY;
            }
            _ => {
                tr.translation = Vec3::new(sway * 0.55, jump * 0.55 + bob * 1.6, 0.0);
                tr.scale = Vec3::ONE;
                tr.rotation = Quat::from_rotation_z(sway * 0.010);
                if *vis != Visibility::Inherited {
                    *vis = Visibility::Inherited;
                }
            }
        }
    }
}

fn rgba_changed(previous: Color, next: Color) -> bool {
    let old = previous.to_srgba();
    let new = next.to_srgba();
    (old.red - new.red).abs() > 0.004
        || (old.green - new.green).abs() > 0.004
        || (old.blue - new.blue).abs() > 0.004
        || (old.alpha - new.alpha).abs() > 0.004
}
