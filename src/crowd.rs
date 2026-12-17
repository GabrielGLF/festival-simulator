//! Crowd Engine — Fase 19: multidão impostora (zero NPC 3D).
//!
//! O Gabriel pediu eliminar 100% dos modelos de pessoa sem esvaziar
//! a pista. A multidão agora é a ilusão do alive2007 levada ao
//! limite: ~2.600 silhuetas procedurais em atlas, desenhadas como
//! quads cruzados (frente + lado + tampo de ombros/cabeça p/ a
//! aérea não ler papelão) fundidos em poucas dezenas de meshes.
//! Nenhuma entidade por pessoa, nenhuma pose por pessoa na CPU:
//! os chunks são agrupados por fase de beat (8) × banda de chegada
//! (4) e animados por transform do chunk inteiro (pulo, balanço,
//! onda). Braços erguidos e celulares são camadas próprias com
//! alfa por estado musical. Primeiro plano = silhuetas grandes
//! quase pretas com rim do campo; névoa entre fileiras separa os
//! planos. Custo: ~63 entidades/draws e ~20 mil triângulos, contra
//! ~5.500 entidades e ~0,76 M de triângulos dos NPCs.

use crate::light::FieldColors;
use crate::music::Music;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};

/// Silhuetas na pista (impostoras; mais que os 1.400 NPCs porque
/// cada uma custa 6 triângulos).
pub const CROWD_COUNT: usize = 2600;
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
        Self { level: 0.72, hands: 0.0, phones: 0.0, energy_k: 0.5, drop_timer: 0.0 }
    }
}

#[derive(Component)]
struct Chunk {
    phase: usize,
    arrival: usize, // 0..ARRIVALS corpo; usize::MAX = sempre presente
    kind: u8,       // 0 corpo, 1 braços, 2 celulares, 3 primeiro plano
    band: usize,    // banda x dos celulares (onda)
}

#[derive(Resource)]
struct CrowdMats {
    body: Handle<StandardMaterial>,
    arms: Handle<StandardMaterial>,
    phones: Handle<StandardMaterial>,
    foreground: Handle<StandardMaterial>,
    haze: Handle<StandardMaterial>,
    last: [f32; 12],
}

pub struct CrowdPlugin;
impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CrowdState>()
            .add_systems(Startup, spawn_crowd)
            .add_systems(Update, update_crowd);
    }
}

// ---------- atlas procedural de silhuetas ----------
// 1024×512, células 128×256: linha 0 = 8 corpos, linha 1 =
// 4 braços erguidos + brilho de celular + tampo + vazios.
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

/// SDF aproximada da silhueta (coords 0..1, y p/ cima).
fn body_sdf(p: Vec2, variant: usize) -> f32 {
    let wide = [0.185, 0.165, 0.20, 0.175, 0.19, 0.16, 0.205, 0.18][variant];
    let head_r = [0.105, 0.095, 0.11, 0.10, 0.115, 0.092, 0.108, 0.098][variant];
    let mut d = ellipse(p, Vec2::new(0.5, 0.60), Vec2::new(wide, 0.27)); // tronco
    d = d.min(ellipse(p, Vec2::new(0.5, 0.79), Vec2::new(wide * 1.08, 0.10))); // ombros
    d = d.min(ellipse(p, Vec2::new(0.5, 0.915), Vec2::new(head_r, head_r * 1.12))); // cabeça
    // pernas
    d = d.min(seg_dist(p, Vec2::new(0.43, 0.46), Vec2::new(0.415, 0.02)) - 0.062);
    d = d.min(seg_dist(p, Vec2::new(0.57, 0.46), Vec2::new(0.585, 0.02)) - 0.062);
    // braços em repouso / meio erguidos (variante)
    let (al, ar) = match variant % 4 {
        0 => (Vec2::new(0.24, 0.38), Vec2::new(0.76, 0.38)),
        1 => (Vec2::new(0.22, 0.52), Vec2::new(0.78, 0.40)),
        2 => (Vec2::new(0.25, 0.40), Vec2::new(0.77, 0.55)),
        _ => (Vec2::new(0.27, 0.46), Vec2::new(0.73, 0.46)),
    };
    d = d.min(seg_dist(p, Vec2::new(0.5 - wide * 0.92, 0.78), al) - 0.045);
    d = d.min(seg_dist(p, Vec2::new(0.5 + wide * 0.92, 0.78), ar) - 0.045);
    // cabelo longo / boné em algumas variantes
    if variant == 1 || variant == 5 {
        d = d.min(ellipse(p, Vec2::new(0.5, 0.86), Vec2::new(head_r * 1.25, 0.16)));
    }
    if variant == 3 || variant == 6 {
        d = d.min(ellipse(p, Vec2::new(0.5, 0.965), Vec2::new(head_r * 1.35, 0.045)));
    }
    d
}
fn arms_sdf(p: Vec2, variant: usize) -> f32 {
    // só braços erguidos + mãos (camada por estado)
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
    let (w, h) = (1024u32, 512u32);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for py in 0..h {
        for px in 0..w {
            let col = (px / 128) as usize;
            let row = (py / 256) as usize;
            let u = (px % 128) as f32 / 127.0;
            let v = 1.0 - (py % 256) as f32 / 255.0; // y p/ cima
            let p = Vec2::new(u, v);
            let (mut shade, mut alpha) = (0.0f32, 0.0f32);
            if row == 0 {
                let d = body_sdf(p, col);
                alpha = ((0.012 - d) / 0.024).clamp(0.0, 1.0);
                // sombreamento: topo/ombros pegam o wash, base afunda;
                // borda ganha rim (d perto de 0)
                let rim = (1.0 - (d.abs() / 0.035)).clamp(0.0, 1.0);
                shade = 0.075 + 0.30 * v.powf(1.6) + 0.58 * rim * (0.30 + 0.70 * v);
                // cabeça um fio mais clara que o tronco
                if v > 0.83 {
                    shade += 0.07;
                }
            } else if col < 4 {
                let d = arms_sdf(p, col);
                alpha = ((0.010 - d) / 0.020).clamp(0.0, 1.0);
                let rim = (1.0 - (d.abs() / 0.03)).clamp(0.0, 1.0);
                shade = 0.14 + 0.34 * v + 0.55 * rim;
            } else if col == 4 {
                // brilho do celular: retângulo arredondado + halo
                let q = (p - Vec2::new(0.5, 0.5)).abs();
                let rect = (q.x - 0.16).max(q.y - 0.30);
                alpha = ((0.02 - rect) / 0.05).clamp(0.0, 1.0);
                let halo = (1.0 - (p - Vec2::new(0.5, 0.5)).length() / 0.5).clamp(0.0, 1.0);
                alpha = alpha.max(halo * halo * 0.35);
                shade = 1.0;
            } else if col == 5 {
                // tampo (ombros/cabeça vistos de cima): elipse escura
                let d = ellipse(p, Vec2::new(0.5, 0.5), Vec2::new(0.46, 0.34));
                alpha = ((0.02 - d) / 0.05).clamp(0.0, 1.0);
                shade = 0.16 + 0.24 * (1.0 - (p - Vec2::new(0.5, 0.5)).length());
            }
            let i = ((py * w + px) * 4) as usize;
            let s = (shade.clamp(0.0, 1.6) * 255.0) as u8;
            data[i] = s;
            data[i + 1] = s;
            data[i + 2] = s;
            data[i + 3] = (alpha * 255.0) as u8;
        }
    }
    let mut img = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::linear();
    img
}
fn cell_uv(col: usize, row: usize) -> (Vec2, Vec2) {
    // (min, max) em UV; v cresce p/ baixo na imagem
    let x0 = col as f32 / 8.0;
    let y0 = row as f32 / 2.0;
    (Vec2::new(x0, y0), Vec2::new(x0 + 1.0 / 8.0, y0 + 0.5))
}

// ---------- builder de mesh fundida ----------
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
        let (mn, mx) = cell_uv(cell.0, cell.1);
        // corners: baixo-esq, baixo-dir, cima-dir, cima-esq (v: base=1)
        let uvs = [
            Vec2::new(mn.x, mx.y),
            Vec2::new(mx.x, mx.y),
            Vec2::new(mx.x, mn.y),
            Vec2::new(mn.x, mn.y),
        ];
        let base = self.pos.len() as u32;
        for i in 0..4 {
            self.pos.push(corners[i].into());
            self.norm.push(normal.into());
            self.uv.push(uvs[i].into());
            self.col.push(tint);
        }
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    /// Impostora cruzada: frente (XY), lado (ZY) e tampo horizontal.
    fn impostor(&mut self, c: Vec3, w: f32, h: f32, variant: usize, tint: [f32; 4], cap: bool) {
        let (hw, hd) = (w / 2.0, w * 0.30);
        self.quad(
            [
                c + Vec3::new(-hw, 0.0, 0.0),
                c + Vec3::new(hw, 0.0, 0.0),
                c + Vec3::new(hw, h, 0.0),
                c + Vec3::new(-hw, h, 0.0),
            ],
            Vec3::Z,
            (variant, 0),
            tint,
        );
        self.quad(
            [
                c + Vec3::new(0.0, 0.0, hd),
                c + Vec3::new(0.0, 0.0, -hd),
                c + Vec3::new(0.0, h, -hd),
                c + Vec3::new(0.0, h, hd),
            ],
            Vec3::X,
            (variant, 0),
            tint,
        );
        if cap {
            let y = h * 0.86;
            self.quad(
                [
                    c + Vec3::new(-hw, y, hd),
                    c + Vec3::new(hw, y, hd),
                    c + Vec3::new(hw, y, -hd),
                    c + Vec3::new(-hw, y, -hd),
                ],
                Vec3::Y,
                (5, 1),
                tint,
            );
        }
    }
    fn finish(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.norm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        m.insert_indices(Indices::U32(self.idx));
        m
    }
}

const TINTS: &[[f32; 3]] = &[
    [0.55, 0.56, 0.62], [0.16, 0.16, 0.20], [0.30, 0.32, 0.42], [0.42, 0.22, 0.28],
    [0.24, 0.34, 0.30], [0.48, 0.34, 0.20], [0.20, 0.30, 0.52], [0.38, 0.26, 0.44],
    [0.52, 0.44, 0.34], [0.18, 0.42, 0.44], [0.46, 0.20, 0.20], [0.34, 0.40, 0.24],
];

fn spawn_crowd(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut rng = Rng(0xC20D_2026_1217);
    let atlas = images.add(atlas_image());
    let body_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(atlas.clone()),
        alpha_mode: AlphaMode::Mask(0.32),
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let arms_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.0),
        base_color_texture: Some(atlas.clone()),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let phones_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.15, 1.35, 1.8, 0.0),
        base_color_texture: Some(atlas.clone()),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let fg_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.030, 0.034, 0.070),
        base_color_texture: Some(atlas.clone()),
        alpha_mode: AlphaMode::Mask(0.32),
        cull_mode: None,
        unlit: true,
        ..default()
    });

    // posições: trapézio da pista, densidade no miolo
    let count = if crate::qa_light() { 2200 } else { CROWD_COUNT };
    let mut body: Vec<Vec<Vec<Builder>>> =
        (0..PHASES).map(|_| (0..ARRIVALS).map(|_| vec![Builder::default()]).collect()).collect();
    let mut arms: Vec<Builder> = (0..PHASES).map(|_| Builder::default()).collect();
    let mut phones: Vec<Builder> = (0..PHONE_BANDS).map(|_| Builder::default()).collect();
    let mut placed = 0usize;
    let mut guard = 0usize;
    while placed < count && guard < count * 30 {
        guard += 1;
        let z = -20.0 + 47.0 * rng.f32().powf(0.82);
        let front = (27.0 - z) / 47.0;
        let hw = 16.5 + 5.5 * front;
        let x = if rng.f32() < 0.82 {
            (rng.f32() + rng.f32() - 1.0) * hw * 1.14
        } else {
            rng.range(-hw, hw)
        };
        if x.abs() > hw + 0.6 {
            continue;
        }
        let center = (-(x / 15.0).powi(2)).exp();
        let depth_k = 0.35 + 0.65 * (-((z - 9.0) / 17.0).powi(2)).exp();
        if rng.f32() > 0.30 + 0.70 * depth_k * (0.35 + 0.65 * center) {
            continue;
        }
        let h = rng.range(1.58, 1.92);
        let w = h * rng.range(0.52, 0.64);
        let variant = rng.pick(8);
        let tint3 = TINTS[rng.pick(TINTS.len())];
        // longe afunda no escuro, miolo lê; leve variação individual
        let lum = (0.46 + 0.42 * depth_k) * rng.range(0.75, 1.20);
        let tint = [tint3[0] * lum, tint3[1] * lum, tint3[2] * lum, 1.0];
        let phase = rng.pick(PHASES);
        let dist_norm = ((x / 21.0).powi(2) + ((z - 4.0) / 24.0).powi(2)).sqrt();
        let rank = (0.03 + 0.60 * dist_norm + rng.f32() * 0.22).clamp(0.0, 0.995);
        let arrival = ((rank * ARRIVALS as f32) as usize).min(ARRIVALS - 1);
        let c = Vec3::new(x, 0.0, z);
        body[phase][arrival][0].impostor(c, w, h, variant, tint, true);
        // braços erguidos p/ ~55% (camada por estado)
        if rng.f32() < 0.55 {
            let av = rng.pick(4);
            let at = [tint[0] * 1.15, tint[1] * 1.15, tint[2] * 1.15, 1.0];
            // quad de braços alinhado ao corpo (frente + lado)
            let (hw2, hd) = (w / 2.0, w * 0.30);
            arms[phase].quad(
                [c + Vec3::new(-hw2, 0.0, 0.02), c + Vec3::new(hw2, 0.0, 0.02),
                 c + Vec3::new(hw2, h, 0.02), c + Vec3::new(-hw2, h, 0.02)],
                Vec3::Z, (av, 1), at,
            );
            arms[phase].quad(
                [c + Vec3::new(0.02, 0.0, hd), c + Vec3::new(0.02, 0.0, -hd),
                 c + Vec3::new(0.02, h, -hd), c + Vec3::new(0.02, h, hd)],
                Vec3::X, (av, 1), at,
            );
        }
        // celular p/ ~22%, em banda x (onda varre a pista)
        if rng.f32() < 0.13 {
            let band = (((x + 22.0) / 44.0) * PHONE_BANDS as f32) as usize;
            let band = band.min(PHONE_BANDS - 1);
            let pc = c + Vec3::new(rng.range(0.25, 0.45), h * rng.range(1.02, 1.16), -0.05);
            let s = rng.range(0.065, 0.105);
            phones[band].quad(
                [pc + Vec3::new(-s, -s, 0.0), pc + Vec3::new(s, -s, 0.0),
                 pc + Vec3::new(s, s, 0.0), pc + Vec3::new(-s, s, 0.0)],
                Vec3::Z, (4, 1), [1.0, 1.0, 1.0, 1.0],
            );
            phones[band].quad(
                [pc + Vec3::new(0.0, -s, s), pc + Vec3::new(0.0, -s, -s),
                 pc + Vec3::new(0.0, s, -s), pc + Vec3::new(0.0, s, s)],
                Vec3::X, (4, 1), [1.0, 1.0, 1.0, 1.0],
            );
        }
        placed += 1;
    }

    for (phase, by_arrival) in body.into_iter().enumerate() {
        for (arrival, mut builders) in by_arrival.into_iter().enumerate() {
            let b = builders.remove(0);
            if b.pos.is_empty() {
                continue;
            }
            commands.spawn((
                Chunk { phase, arrival, kind: 0, band: 0 },
                Mesh3d(meshes.add(b.finish())),
                MeshMaterial3d(body_mat.clone()),
                Transform::default(),
            ));
        }
    }
    for (phase, b) in arms.into_iter().enumerate() {
        if b.pos.is_empty() {
            continue;
        }
        commands.spawn((
            Chunk { phase, arrival: usize::MAX, kind: 1, band: 0 },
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
            Chunk { phase: band % PHASES, arrival: usize::MAX, kind: 2, band },
            Mesh3d(meshes.add(b.finish())),
            MeshMaterial3d(phones_mat.clone()),
            Transform::default(),
        ));
    }

    // primeiro plano: cabeças/ombros grandes atrás e nas laterais
    let mut fg: Vec<Builder> = (0..PHASES).map(|_| Builder::default()).collect();
    for _ in 0..190 {
        let z = rng.range(25.5, 32.0);
        let x = (rng.f32() + rng.f32() - 1.0) * 20.0;
        let scale = rng.range(1.0, 1.45) * (1.0 + (z - 25.5) * 0.05);
        let h = 1.85 * scale;
        let tint = [rng.range(0.5, 0.9), rng.range(0.5, 0.9), rng.range(0.7, 1.1), 1.0];
        fg[rng.pick(PHASES)].impostor(Vec3::new(x, -0.15, z), h * 0.62, h, rng.pick(8), tint, true);
    }
    for side in [-1.0f32, 1.0] {
        for _ in 0..36 {
            let pos = Vec3::new(side * rng.range(22.5, 29.0), -0.1, rng.range(-4.0, 21.0));
            let h = rng.range(1.9, 2.6);
            let tint = [rng.range(0.5, 0.9), rng.range(0.5, 0.9), rng.range(0.7, 1.1), 1.0];
            fg[rng.pick(PHASES)].impostor(pos, h * 0.62, h, rng.pick(8), tint, true);
        }
    }
    for (phase, b) in fg.into_iter().enumerate() {
        if b.pos.is_empty() {
            continue;
        }
        commands.spawn((
            Chunk { phase, arrival: usize::MAX, kind: 3, band: 0 },
            Mesh3d(meshes.add(b.finish())),
            MeshMaterial3d(fg_mat.clone()),
            Transform::default(),
        ));
    }

    // véus de névoa entre fileiras (3 draws, como antes)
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
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        img.sampler = bevy::image::ImageSampler::linear();
        img
    });
    let haze_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.25, 0.35, 0.9, 0.16),
        base_color_texture: Some(haze_tex),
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
    commands.insert_resource(CrowdMats {
        body: body_mat,
        arms: arms_mat,
        phones: phones_mat,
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

    // alvos por estado (suavizados: nada estala)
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
        1.0
    } else if st == "BREAKDOWN" || energy < 0.55 || !music.playing {
        0.9
    } else if st == "DROP" || st == "HIGH_ENERGY" {
        0.22
    } else {
        0.30
    };
    let k = (dt * 2.4).min(1.0);
    state.hands += (hands_target - state.hands) * k;
    state.phones += (phones_target - state.phones) * k;
    state.energy_k += (energy - state.energy_k) * k;
    let exc = state.energy_k;

    // materiais: rim do campo no corpo/primeiro plano, alfa das
    // camadas; só escreve com mudança real (epsilon)
    if let Some(m) = mats.as_mut() {
        let f = field.field;
        let dim = if silence { 0.35 } else if music.silence_stage == 1 { 0.65 } else { 1.0 };
        let want = [
            // corpo: base neutra levemente tingida pelo campo
            (0.62 + 0.40 * f[0]) * dim,
            (0.62 + 0.40 * f[1]) * dim,
            (0.66 + 0.40 * f[2]) * dim,
            // braços alfa
            state.hands,
            // celulares alfa
            state.phones,
            // primeiro plano: quase preto, rim sutil do campo
            (0.020 + 0.10 * f[0]) * dim,
            (0.022 + 0.10 * f[1]) * dim,
            (0.045 + 0.12 * f[2]) * dim,
            // névoa
            f[0] * 0.55,
            f[1] * 0.55,
            f[2] * 0.55,
            0.16 * dim,
        ];
        let changed = |a: f32, b: f32| (a - b).abs() > 0.004;
        if changed(want[0], m.last[0]) || changed(want[1], m.last[1]) || changed(want[2], m.last[2]) {
            if let Some(mut mat) = materials.get_mut(&m.body) {
                mat.base_color = Color::srgb(want[0], want[1], want[2]);
            }
        }
        if changed(want[3], m.last[3]) {
            if let Some(mut mat) = materials.get_mut(&m.arms) {
                mat.base_color = Color::srgba(1.0, 1.0, 1.0, want[3].clamp(0.0, 1.0));
            }
        }
        if changed(want[4], m.last[4]) {
            if let Some(mut mat) = materials.get_mut(&m.phones) {
                mat.base_color = Color::srgba(1.15, 1.35, 1.8, want[4].clamp(0.0, 1.0));
            }
        }
        if changed(want[5], m.last[5]) || changed(want[6], m.last[6]) || changed(want[7], m.last[7]) {
            if let Some(mut mat) = materials.get_mut(&m.foreground) {
                mat.base_color = Color::srgb(want[5], want[6], want[7]);
            }
        }
        if changed(want[8], m.last[8]) || changed(want[11], m.last[11]) {
            if let Some(mut mat) = materials.get_mut(&m.haze) {
                mat.base_color = Color::srgba(want[8], want[9], want[10], want[11]);
            }
        }
        m.last = want;
    }

    // animação por chunk (~63 transforms, CPU ~zero)
    let bt = music.beat_total;
    let jump_amp = if music.playing && !silence {
        smoothstep(0.48, 0.92, exc) * 0.30 + drop_k * 0.26
    } else {
        0.0
    };
    let sway_amp = if silence { 0.015 } else { 0.03 + 0.10 * exc };
    // onda de celulares: varre as bandas a cada 8 beats no breakdown
    let wave_pos = (bt / 8.0).fract() * (PHONE_BANDS as f32 + 4.0) - 2.0;
    for (chunk, mut tr, mut vis) in &mut q {
        let ph = chunk.phase as f32 / PHASES as f32;
        // pulo pousa no beat; fase do chunk defasa o conjunto
        let air = ((bt + ph * 0.35) * PI).sin().abs();
        let jump = air.powf(0.8) * jump_amp * (0.75 + 0.25 * (ph * TAU).sin().abs());
        let sway = ((bt * 0.5 + ph) * TAU).sin() * sway_amp;
        let bob = (t * 1.7 + ph * TAU).sin() * 0.012 * (1.0 - exc);
        match chunk.kind {
            0 => {
                // chegada: banda cresce do chão conforme o nível sobe
                let band_lo = chunk.arrival as f32 / ARRIVALS as f32;
                let grow = smoothstep(band_lo, band_lo + 0.30, vis_frac);
                *vis = if grow <= 0.01 { Visibility::Hidden } else { Visibility::Inherited };
                tr.translation = Vec3::new(sway * 0.35, jump + bob, 0.0);
                tr.scale = Vec3::new(1.0, grow.max(0.01), 1.0);
                tr.rotation = Quat::from_rotation_z(sway * 0.012);
            }
            1 => {
                *vis = if state.hands <= 0.02 { Visibility::Hidden } else { Visibility::Inherited };
                tr.translation = Vec3::new(sway * 0.35, jump * 1.06 + bob, 0.0);
                tr.scale = Vec3::new(1.0, 0.92 + 0.08 * state.hands, 1.0);
                tr.rotation = Quat::from_rotation_z(sway * 0.016);
            }
            2 => {
                // onda: banda perto da frente da onda sobe e acende
                let d = (chunk.band as f32 - wave_pos).abs();
                let wave = (1.0 - d / 2.5).clamp(0.0, 1.0);
                let lift = wave * wave * 0.22 * state.phones;
                *vis = if state.phones <= 0.02 { Visibility::Hidden } else { Visibility::Inherited };
                tr.translation = Vec3::new(sway * 0.3, jump + lift + bob, 0.0);
                let s = 0.85 + 0.45 * wave * state.phones;
                tr.scale = Vec3::splat(s);
                tr.rotation = Quat::IDENTITY;
            }
            _ => {
                // primeiro plano: balanço maior, pulo contido
                tr.translation = Vec3::new(sway * 0.55, jump * 0.55 + bob * 1.6, 0.0);
                tr.scale = Vec3::ONE;
                tr.rotation = Quat::from_rotation_z(sway * 0.010);
                *vis = Visibility::Inherited;
            }
        }
    }
}
