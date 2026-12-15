//! Fase 7 — Modo "Pirâmide": linguagem visual alternativa inspirada
//! na referência que o Gabriel mandou (show de pirâmide, Alive 2007),
//! traduzida com identidade própria — sem marca, logotipo, capacete
//! ou cue copiado. Minimalismo gráfico de alto contraste: pirâmide
//! truncada negra em silhueta com a cabine no topo, triângulo suspenso
//! no eixo, treliça em A com blocos de luz, parede retangular de LED
//! pontilhada com malha diagonal de losangos, cor como luz em campos
//! monocromáticos saturados que trocam por frase/estado, blackout
//! curto antes do drop armado e explosão de cor no impacto, feixes
//! diagonais em leque na névoa, multidão em silhueta com celulares.
//!
//! É um MODO, não uma substituição: tecla 5 ou P alterna com o
//! festival (que continua intacto, presets 1-4 e parque galáctico).
//! No modo pirâmide as entidades do festival somem (tag FestivalOnly
//! aplicada no PostStartup a todo Mesh3d que não é multidão nem
//! pirâmide), o ambiente escurece e o foco vira o monólito. A direção
//! de luz lê o Festival Music Engine (estados/energia/drop armado);
//! sincronia/calibração [ ] intactas. Estrutura rígida; sem grão,
//! Fase 9: silêncio = parede quase preta (só nós fantasma),
//! contornos em piloto mínimo, feixes apagados, chase dos blocos
//! congelado e explosão na saída; instrumentos (kick/snare/hat/
//! bass/vocal) e mão do DJ (filter/crossfader/eq_low/deck) com os
//! mesmos mapeamentos do modo Festival.
//! vinheta ou aberração (rejeitados pelo Gabriel na Fase 5).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

use crate::music::Music;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum VisualMode {
    Festival,
    Pyramid,
}

#[derive(Resource)]
pub(crate) struct ModeState {
    pub mode: VisualMode,
    applied: Option<VisualMode>,
    flash_until_beat: f32,
    flash_len: f32,
    wall_timer: f32,
    wall_beat: i64,
    color: [f32; 3],
    /// Master do silêncio (1 normal, ~0,03 no blackout).
    silence_k: f32,
    /// Avanço do chase dos blocos por snare (beats).
    chase_offset: f32,
    snare_env: f32,
}

impl Default for ModeState {
    fn default() -> Self {
        Self {
            mode: VisualMode::Festival,
            applied: None,
            flash_until_beat: -100.0,
            flash_len: 8.0,
            wall_timer: 0.0,
            wall_beat: i64::MIN,
            color: FIELD[0],
            silence_k: 1.0,
            chase_offset: 0.0,
            snare_env: 0.0,
        }
    }
}

/// Campos monocromáticos próprios (azul elétrico, âmbar, vermelho,
/// magenta, ciano, branco quente) — trocam por frase/estado.
const FIELD: [[f32; 3]; 6] = [
    [0.00, 0.10, 1.00], // azul profundo (verde baixo: nada de pastel)
    [1.00, 0.30, 0.00], // âmbar/laranja saturado
    [1.00, 0.00, 0.04], // vermelho
    [0.95, 0.00, 0.60], // magenta
    [0.00, 0.45, 1.00], // ciano elétrico
    [1.00, 0.93, 0.82], // branco quente (só mistura rara)
];

#[derive(Component)]
struct PyramidRoot;
#[derive(Component)]
struct PyramidEnt;
#[derive(Component)]
struct FestivalOnly;
#[derive(Component)]
struct WallMat {
    mat: Handle<StandardMaterial>,
    image: Handle<Image>,
}
#[derive(Component)]
struct SideMat {
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct EdgeMat {
    mat: Handle<StandardMaterial>,
    kind: u8, // 0 contorno pirâmide, 1 triângulo, 2 blocos A (idx em phase)
    phase: f32,
}
#[derive(Component)]
struct FanBeam {
    idx: usize,
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct PyrLight {
    idx: usize,
}
#[derive(Component)]
struct PyrDj;
#[derive(Component)]
struct PyrArm {
    side: f32,
}
#[derive(Component)]
struct HazePlane {
    mat: Handle<StandardMaterial>,
    phase: f32,
}
#[derive(Component)]
struct FloorGlow {
    mat: Handle<StandardMaterial>,
}

pub struct PyramidPlugin;

impl Plugin for PyramidPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModeState>()
            .add_systems(Startup, spawn_pyramid)
            .add_systems(PostStartup, tag_festival)
            .add_systems(
                Update,
                (toggle_mode, apply_mode, pyramid_director)
                    .chain()
                    .after(crate::music::update_music),
            );
    }
}

// ================= helpers =================
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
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
fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}
fn kick_env(music: &Music) -> f32 {
    if music.playing {
        (-music.beat_phase * 5.5).exp()
    } else {
        0.0
    }
}

/// Barra cilíndrica entre dois pontos (treliça, contornos, cabos).
fn bar(
    p: &mut ChildSpawnerCommands,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    a: Vec3,
    b: Vec3,
    r: f32,
) {
    let dir = b - a;
    let len = dir.length();
    if len < 0.001 {
        return;
    }
    p.spawn((
        PyramidEnt,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation((a + b) * 0.5)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
            .with_scale(Vec3::new(r, len, r)),
    ));
}
fn bx(
    p: &mut ChildSpawnerCommands,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
    rot: Quat,
) {
    p.spawn((
        PyramidEnt,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(pos).with_rotation(rot).with_scale(size),
    ));
}

/// Pirâmide truncada (frustum retangular) com normais flat.
fn frustum_mesh(bx_: f32, bz: f32, tx: f32, tz: f32, h: f32) -> Mesh {
    // cantos: base y=0, topo y=h; frente = +z
    let b = [
        Vec3::new(-bx_, 0.0, bz),
        Vec3::new(bx_, 0.0, bz),
        Vec3::new(bx_, 0.0, -bz),
        Vec3::new(-bx_, 0.0, -bz),
    ];
    let t = [
        Vec3::new(-tx, h, tz),
        Vec3::new(tx, h, tz),
        Vec3::new(tx, h, -tz),
        Vec3::new(-tx, h, -tz),
    ];
    let faces: [[Vec3; 4]; 6] = [
        [b[0], b[1], t[1], t[0]], // frente
        [b[1], b[2], t[2], t[1]], // direita
        [b[2], b[3], t[3], t[2]], // fundo
        [b[3], b[0], t[0], t[3]], // esquerda
        [t[0], t[1], t[2], t[3]], // topo
        [b[3], b[2], b[1], b[0]], // base
    ];
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for f in faces {
        let n = (f[1] - f[0]).cross(f[3] - f[0]).normalize_or_zero();
        let base = pos.len() as u32;
        for (i, v) in f.iter().enumerate() {
            pos.push([v.x, v.y, v.z]);
            nor.push([n.x, n.y, n.z]);
            uv.push([(i % 2) as f32, (i / 2) as f32]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Cone de feixe: ápice na origem, abre para -Y (como light.rs).
fn beam_cone(radius: f32, len: f32) -> Mesh {
    let seg = 20usize;
    let mut pos = vec![[0.0, 0.0, 0.0]];
    let mut nor = vec![[0.0, -1.0, 0.0]];
    let mut uv = vec![[0.5, 0.0]];
    for i in 0..=seg {
        let a = i as f32 / seg as f32 * PI * 2.0;
        pos.push([a.cos() * radius, -len, a.sin() * radius]);
        nor.push([a.cos(), 0.0, a.sin()]);
        uv.push([i as f32 / seg as f32, 1.0]);
    }
    let mut idx = Vec::new();
    for i in 0..seg {
        idx.extend_from_slice(&[0, (i + 2) as u32, (i + 1) as u32]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

fn blank_image(w: u32, h: u32) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0u8; (w * h * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Textura estática dos telões laterais: malha diagonal pontilhada.
fn side_texture() -> Image {
    let (w, h) = (192u32, 384u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let cx = (x / 8) as i32;
            let cy = (y / 8) as i32;
            let dx = (x % 8) as f32 - 3.5;
            let dy = (y % 8) as f32 - 3.5;
            let dot = (dx * dx + dy * dy) < 6.5;
            let la = (cx + cy).rem_euclid(6) == 0;
            let lb = (cx - cy).rem_euclid(6) == 0;
            // contraste gráfico duro: nó branco quente, linha preta
            // cortando o campo, ponto do campo bem abaixo do nó
            // campo cheio: fundo 150 / ponto 235 (sRGB) x emissivo
            // 3.4 = cor saturada florescendo; linha preta desenha
            let v = if dot && la && lb {
                255
            } else if la || lb {
                0
            } else if dot {
                235
            } else {
                150
            };
            data.extend_from_slice(&[v, v, v, 255]);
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

/// Gradiente suave p/ planos de névoa (alfa radial/vertical).
fn haze_texture() -> Image {
    let (w, h) = (128u32, 64u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32 * 2.0 - 1.0;
            let v = y as f32 / h as f32;
            let a = (1.0 - u.abs()).powf(1.6) * (v * PI).sin().powf(1.3);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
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

// ================= cena =================
fn spawn_pyramid(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut mode: ResMut<ModeState>,
) {
    if start_in_pyramid() {
        mode.mode = VisualMode::Pyramid;
    }
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let cyl = meshes.add(Cylinder::new(0.5, 1.0));
    let ball = meshes.add(Sphere::new(0.5).mesh().uv(14, 10));

    let black = materials.add(StandardMaterial {
        base_color: Color::srgb(0.012, 0.014, 0.022),
        perceptual_roughness: 0.52,
        metallic: 0.38,
        ..default()
    });
    let black_unlit = materials.add(StandardMaterial {
        base_color: Color::srgb(0.0, 0.0, 0.003),
        unlit: true,
        ..default()
    });
    let steel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.055, 0.07),
        perceptual_roughness: 0.42,
        metallic: 0.85,
        ..default()
    });
    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.016, 0.018, 0.030),
        perceptual_roughness: 0.34,
        metallic: 0.22,
        ..default()
    });
    let edge_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: emissive(FIELD[0], 5.5),
        reflectance: 0.0,
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });
    let tri_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: emissive(FIELD[0], 7.5),
        reflectance: 0.0,
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });

    let wall_img = images.add(blank_image(WALL_W, WALL_H));
    let wall_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(3.4, 3.4, 3.4, 1.0),
        emissive_texture: Some(wall_img.clone()),
        reflectance: 0.0,
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });
    let side_img = images.add(side_texture());
    let haze_img = images.add(haze_texture());

    // luzes próprias (intensidade 0 fora do modo; diretor anima)
    commands.spawn((
        PyrLight { idx: 0 },
        PointLight {
            color: Color::srgb(0.05, 0.35, 1.0),
            intensity: 0.0,
            range: 130.0,
            ..default()
        },
        Transform::from_xyz(0.0, 21.0, -16.0),
    ));
    commands.spawn((
        PyrLight { idx: 1 },
        SpotLight {
            color: Color::srgb(0.9, 0.95, 1.0),
            intensity: 0.0,
            range: 120.0,
            outer_angle: 0.72,
            inner_angle: 0.40,
            ..default()
        },
        Transform::from_xyz(0.0, 27.0, -36.0).looking_at(Vec3::new(0.0, 1.5, 16.0), Vec3::Y),
    ));

    commands
        .spawn((PyramidRoot, Transform::default(), Visibility::Hidden))
        .with_children(|p| {
            // fundo preto total + cortinas laterais (apaga o parque)
            bx(p, &cube, &black_unlit, Vec3::new(0.0, 34.0, -54.0), Vec3::new(240.0, 96.0, 1.0), Quat::IDENTITY);
            for s in [-1.0f32, 1.0] {
                bx(p, &cube, &black_unlit, Vec3::new(s * 62.0, 26.0, -18.0), Vec3::new(1.0, 64.0, 96.0), Quat::from_rotation_y(-s * 0.22));
            }
            // chão escuro semi-reflexivo + brilho de cor no piso
            bx(p, &cube, &floor_mat, Vec3::new(0.0, -0.06, 2.0), Vec3::new(190.0, 0.12, 140.0), Quat::IDENTITY);
            let glow_mat = materials.add(StandardMaterial {
                base_color: Color::srgba(0.05, 0.35, 1.0, 0.10),
                emissive: emissive(FIELD[0], 0.4),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                ..default()
            });
            p.spawn((
                PyramidEnt,
                FloorGlow { mat: glow_mat.clone() },
                Mesh3d(cube.clone()),
                MeshMaterial3d(glow_mat),
                Transform::from_xyz(0.0, 0.04, -6.0).with_scale(Vec3::new(74.0, 0.03, 52.0)),
            ));

            // ---- parede de LED pontilhada ----
            p.spawn((
                PyramidEnt,
                WallMat { mat: wall_mat.clone(), image: wall_img.clone() },
                Mesh3d(cube.clone()),
                MeshMaterial3d(wall_mat.clone()),
                Transform::from_xyz(0.0, 17.5, -46.0).with_scale(Vec3::new(98.0, 35.0, 0.6)),
            ));
            // moldura da parede
            for (pos, size) in [
                (Vec3::new(0.0, 35.4, -45.8), Vec3::new(99.5, 0.8, 0.8)),
                (Vec3::new(0.0, -0.2, -45.8), Vec3::new(99.5, 0.8, 0.8)),
                (Vec3::new(-49.4, 17.5, -45.8), Vec3::new(0.8, 36.4, 0.8)),
                (Vec3::new(49.4, 17.5, -45.8), Vec3::new(0.8, 36.4, 0.8)),
            ] {
                bx(p, &cube, &edge_mat, pos, size, Quat::IDENTITY);
            }
            // telões laterais verticais (grafismo abstrato, sem artista)
            for s in [-1.0f32, 1.0] {
                let m = materials.add(StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: emissive(FIELD[0], 3.4),
                    emissive_texture: Some(side_img.clone()),
                    reflectance: 0.0,
                    perceptual_roughness: 1.0,
                    fog_enabled: false,
                    ..default()
                });
                p.spawn((
                    PyramidEnt,
                    SideMat { mat: m.clone() },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(m),
                    Transform::from_xyz(s * 45.0, 15.0, -38.0)
                        .with_rotation(Quat::from_rotation_y(-s * 0.30))
                        .with_scale(Vec3::new(11.0, 27.0, 0.5)),
                ));
            }

            // ---- pirâmide truncada monumental ----
            let (pbx, pbz, ptx, ptz, ph, pz) = (17.5f32, 11.0f32, 6.8f32, 4.6f32, 17.0f32, -28.0f32);
            p.spawn((
                PyramidEnt,
                Mesh3d(meshes.add(frustum_mesh(pbx, pbz, ptx, ptz, ph))),
                MeshMaterial3d(black_unlit.clone()),
                Transform::from_xyz(0.0, 0.0, pz),
            ));
            // contorno luminoso das arestas (lê a silhueta no preto)
            let corners_b = [
                Vec3::new(-pbx, 0.15, pz + pbz),
                Vec3::new(pbx, 0.15, pz + pbz),
                Vec3::new(pbx, 0.15, pz - pbz),
                Vec3::new(-pbx, 0.15, pz - pbz),
            ];
            let corners_t = [
                Vec3::new(-ptx, ph, pz + ptz),
                Vec3::new(ptx, ph, pz + ptz),
                Vec3::new(ptx, ph, pz - ptz),
                Vec3::new(-ptx, ph, pz - ptz),
            ];
            p.spawn((PyramidEnt, EdgeMat { mat: edge_mat.clone(), kind: 0, phase: 0.0 }, Transform::default(), Visibility::default()))
                .with_children(|q| {
                    for i in 0..4 {
                        bar(q, &cyl, &edge_mat, corners_b[i], corners_t[i], 0.40);
                        bar(q, &cyl, &edge_mat, corners_t[i], corners_t[(i + 1) % 4], 0.40);
                    }
                    bar(q, &cyl, &edge_mat, corners_b[0], corners_b[1], 0.46);
                    // estratos luminosos na face frontal (recorte gráfico)
                    for t in [0.34f32, 0.67] {
                        let hw = pbx + (ptx - pbx) * t;
                        let y = ph * t;
                        let z = pz + pbz + (ptz - pbz) * t + 0.06;
                        bar(q, &cyl, &edge_mat, Vec3::new(-hw, y, z), Vec3::new(hw, y, z), 0.11);
                    }
                });
            // fileira de blocos de luz na base frontal
            for i in 0..13 {
                let x = -16.8 + i as f32 * 2.8;
                let m = materials.add(StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: emissive(FIELD[0], 3.6),
                    reflectance: 0.0,
                    perceptual_roughness: 1.0,
                    fog_enabled: false,
                    ..default()
                });
                p.spawn((
                    PyramidEnt,
                    EdgeMat { mat: m.clone(), kind: 2, phase: i as f32 },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(m),
                    Transform::from_xyz(x, 0.95, pz + pbz + 0.55).with_scale(Vec3::new(2.1, 1.5, 0.6)),
                ));
            }

            // ---- cabine no topo + nosso DJ (sem capacete/marca) ----
            bx(p, &cube, &black, Vec3::new(0.0, ph + 0.55, pz + 1.2), Vec3::new(9.6, 1.1, 3.4), Quat::IDENTITY);
            p.spawn((
                PyramidEnt,
                EdgeMat { mat: tri_mat.clone(), kind: 1, phase: 0.0 },
                Mesh3d(cube.clone()),
                MeshMaterial3d(tri_mat.clone()),
                Transform::from_xyz(0.0, ph + 0.95, pz + 2.95).with_scale(Vec3::new(9.6, 0.34, 0.12)),
            ));
            // controladora + laptop na cabine
            bx(p, &cube, &steel, Vec3::new(0.0, ph + 1.22, pz + 1.7), Vec3::new(3.6, 0.22, 1.3), Quat::IDENTITY);
            for s in [-1.0f32, 1.0] {
                bx(p, &cyl, &steel, Vec3::new(s * 1.15, ph + 1.38, pz + 1.7), Vec3::new(0.95, 0.10, 0.95), Quat::IDENTITY);
            }
            p.spawn((PyramidEnt, PyrDj, Transform::from_xyz(0.0, ph + 1.1, pz - 0.4), Visibility::default()))
                .with_children(|q| {
                    let skin = materials.add(StandardMaterial {
                        base_color: Color::srgb(0.55, 0.38, 0.28),
                        perceptual_roughness: 0.75,
                        ..default()
                    });
                    let shirt = materials.add(StandardMaterial {
                        base_color: Color::srgb(0.03, 0.03, 0.05),
                        perceptual_roughness: 0.85,
                        ..default()
                    });
                    bx(q, &cube, &shirt, Vec3::new(0.0, 0.85, 0.0), Vec3::new(0.92, 1.5, 0.52), Quat::IDENTITY);
                    q.spawn((PyramidEnt, Mesh3d(ball.clone()), MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(0.0, 1.92, 0.0).with_scale(Vec3::splat(0.62))));
                    // cabelo + fones (conchas laterais, nada de capacete)
                    bx(q, &ball, &shirt, Vec3::new(0.0, 2.06, -0.05), Vec3::new(0.66, 0.5, 0.66), Quat::IDENTITY);
                    for s in [-1.0f32, 1.0] {
                        bx(q, &cyl, &steel, Vec3::new(s * 0.34, 1.92, 0.0), Vec3::new(0.30, 0.14, 0.30), Quat::from_rotation_z(PI / 2.0));
                    }
                    for s in [-1.0f32, 1.0] {
                        q.spawn((PyramidEnt, PyrArm { side: s }, Transform::from_xyz(s * 0.52, 1.42, 0.0), Visibility::default()))
                            .with_children(|a| {
                                bx(a, &cube, &shirt, Vec3::new(s * 0.10, -0.42, 0.06), Vec3::new(0.30, 0.95, 0.30), Quat::IDENTITY);
                                a.spawn((PyramidEnt, Mesh3d(ball.clone()), MeshMaterial3d(skin.clone()),
                                    Transform::from_xyz(s * 0.10, -0.95, 0.08).with_scale(Vec3::splat(0.26))));
                            });
                    }
                });

            // ---- triângulo suspenso no eixo ----
            let apex = Vec3::new(0.0, 34.0, -25.0);
            let bl = Vec3::new(-9.2, 25.0, -25.0);
            let br = Vec3::new(9.2, 25.0, -25.0);
            p.spawn((PyramidEnt, EdgeMat { mat: tri_mat.clone(), kind: 1, phase: 0.0 }, Transform::default(), Visibility::default()))
                .with_children(|q| {
                    bar(q, &cyl, &tri_mat, apex, bl, 0.58);
                    bar(q, &cyl, &tri_mat, apex, br, 0.58);
                    bar(q, &cyl, &tri_mat, bl, br, 0.58);
                    // triângulo interno menor
                    let c = Vec3::new(0.0, 28.0, -25.0);
                    let ia = c + (apex - c) * 0.55;
                    let il = c + (bl - c) * 0.55;
                    let ir = c + (br - c) * 0.55;
                    bar(q, &cyl, &tri_mat, ia, il, 0.24);
                    bar(q, &cyl, &tri_mat, ia, ir, 0.24);
                    bar(q, &cyl, &tri_mat, il, ir, 0.24);
                    // cabos de suspensão
                    bar(q, &cyl, &steel, apex, Vec3::new(0.0, 44.0, -34.0), 0.07);
                    bar(q, &cyl, &steel, bl, Vec3::new(-16.0, 40.0, -36.0), 0.07);
                    bar(q, &cyl, &steel, br, Vec3::new(16.0, 40.0, -36.0), 0.07);
                });

            // ---- treliça em A com blocos de luz ----
            for s in [-1.0f32, 1.0] {
                let top = Vec3::new(s * 12.5, 28.5, -30.0);
                let foot_f = Vec3::new(s * 35.0, 0.0, -19.0);
                let foot_b = Vec3::new(s * 35.0, 0.0, -41.0);
                bar(p, &cyl, &edge_mat, foot_f, top, 0.24);
                bar(p, &cyl, &edge_mat, foot_b, top, 0.24);
                bar(p, &cyl, &edge_mat, foot_f, foot_b, 0.18);
                bar(p, &cyl, &edge_mat, top, Vec3::new(s * 12.5, 28.5, -46.0), 0.18);
                // travessas + blocos ao longo da perna frontal
                for i in 1..=8 {
                    let t = i as f32 / 9.0;
                    let pf = foot_f.lerp(top, t);
                    let pb = foot_b.lerp(top, t);
                    bar(p, &cyl, &edge_mat, pf, pb, 0.10);
                    let m = materials.add(StandardMaterial {
                        base_color: Color::BLACK,
                        emissive: emissive(FIELD[0], 3.6),
                        reflectance: 0.0,
                        perceptual_roughness: 1.0,
                        fog_enabled: false,
                        ..default()
                    });
                    p.spawn((
                        PyramidEnt,
                        EdgeMat { mat: m.clone(), kind: 2, phase: (i as f32) + if s > 0.0 { 20.0 } else { 0.0 } },
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(m),
                        Transform::from_translation(pf + Vec3::new(0.0, 0.0, 0.75))
                            .with_rotation(Quat::from_rotation_z(s * 0.72))
                            .with_scale(Vec3::new(2.0, 2.8, 0.65)),
                    ));
                }
            }

            // ---- feixes em leque a partir do topo da pirâmide ----
            let cone = meshes.add(beam_cone(2.1, 44.0));
            let cone_core = meshes.add(beam_cone(0.75, 44.0));
            for i in 0..9 {
                let x = -16.0 + i as f32 * 4.0;
                let m = materials.add(StandardMaterial {
                    base_color: Color::srgba(0.05, 0.35, 1.0, 0.0),
                    emissive: emissive(FIELD[0], 3.4),
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    ..default()
                });
                p.spawn((
                    PyramidEnt,
                    FanBeam { idx: i, mat: m.clone() },
                    Transform::from_xyz(x, 18.6, -26.5),
                    Visibility::default(),
                ))
                .with_children(|q| {
                    q.spawn((PyramidEnt, Mesh3d(cone.clone()), MeshMaterial3d(m.clone()), Transform::default()));
                    // núcleo: mesmo material empilhado = centro HDR quente
                    q.spawn((PyramidEnt, Mesh3d(cone_core.clone()), MeshMaterial3d(m), Transform::default()));
                });
            }
            // névoa em camadas (o leque atravessa ela)
            for (i, (z, y, a)) in [(-16.0f32, 9.0f32, 0.05f32), (-4.0, 7.0, 0.035), (9.0, 6.0, 0.025)].into_iter().enumerate() {
                let m = materials.add(StandardMaterial {
                    base_color: Color::srgba(0.6, 0.7, 1.0, a),
                    emissive: emissive(FIELD[0], 0.14),
                    emissive_texture: Some(haze_img.clone()),
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    ..default()
                });
                p.spawn((
                    PyramidEnt,
                    HazePlane { mat: m.clone(), phase: i as f32 * 2.1 },
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(m),
                    Transform::from_xyz(0.0, y, z).with_scale(Vec3::new(96.0, 19.0, 0.05)),
                ));
            }
        });
}

/// Marca tudo que é do festival (palco, parque, rig de luz) para
/// esconder no modo pirâmide. Multidão e pirâmide ficam.
fn tag_festival(
    mut commands: Commands,
    q: Query<
        Entity,
        (
            With<Mesh3d>,
            Without<PyramidEnt>,
            Without<crate::crowd::Part>,
            Without<crate::crowd::PhoneLight>,
        ),
    >,
) {
    for e in &q {
        commands.entity(e).insert(FestivalOnly);
    }
}

// ================= modo / alternância =================
fn toggle_mode(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<ModeState>) {
    if keys.just_pressed(KeyCode::Digit5) || keys.just_pressed(KeyCode::KeyP) {
        mode.mode = match mode.mode {
            VisualMode::Festival => VisualMode::Pyramid,
            VisualMode::Pyramid => VisualMode::Festival,
        };
    }
}

fn apply_mode(
    mut mode: ResMut<ModeState>,
    mut clear: ResMut<ClearColor>,
    mut roots: Query<&mut Visibility, (With<PyramidRoot>, Without<FestivalOnly>)>,
    mut fest: Query<&mut Visibility, With<FestivalOnly>>,
    mut ambient: Query<&mut AmbientLight>,
    mut moon: Query<&mut DirectionalLight>,
) {
    if mode.applied == Some(mode.mode) {
        return;
    }
    mode.applied = Some(mode.mode);
    let pyr = mode.mode == VisualMode::Pyramid;
    for mut v in &mut roots {
        *v = if pyr { Visibility::Visible } else { Visibility::Hidden };
    }
    for mut v in &mut fest {
        *v = if pyr { Visibility::Hidden } else { Visibility::Inherited };
    }
    // contraste alto, mas legível: ambiente cai (silhueta), não some
    clear.0 = if pyr {
        Color::srgb(0.002, 0.003, 0.008)
    } else {
        crate::post::clear_color()
    };
    for mut a in &mut ambient {
        a.brightness = if pyr { 3.5 } else { crate::post::AMBIENT_BRIGHTNESS };
    }
    for mut m in &mut moon {
        m.illuminance = if pyr { 50.0 } else { crate::post::MOONLIGHT_ILLUMINANCE };
    }
}

// ================= direção de luz do modo =================
#[derive(Clone, Copy, PartialEq)]
enum PState {
    Idle,
    Low,
    Groove,
    Buildup,
    Breakdown,
    High,
    Drop,
}

fn pstate(music: &Music, flash: bool) -> PState {
    if !music.playing {
        return PState::Idle;
    }
    if flash || music.musical_state == "DROP" {
        return PState::Drop;
    }
    match music.musical_state.as_str() {
        "BUILDUP" => PState::Buildup,
        "BREAKDOWN" => PState::Breakdown,
        "HIGH_ENERGY" => PState::High,
        "LOW_ENERGY" | "INTRO" => PState::Low,
        "IDLE" | "OUTRO" => PState::Idle,
        _ => {
            if music.festival_energy > 78.0 {
                PState::High
            } else if music.festival_energy < 32.0 {
                PState::Low
            } else {
                PState::Groove
            }
        }
    }
}

fn pyramid_director(
    time: Res<Time>,
    music: Res<Music>,
    mut mode: ResMut<ModeState>,
    wall: Query<&WallMat>,
    sides: Query<&SideMat>,
    edges: Query<&EdgeMat>,
    mut beams: Query<(&FanBeam, &mut Transform), (Without<PyrDj>, Without<PyrArm>)>,
    mut lights: Query<(&PyrLight, Option<&mut PointLight>, Option<&mut SpotLight>)>,
    mut dj: Query<&mut Transform, (With<PyrDj>, Without<FanBeam>, Without<PyrArm>)>,
    mut arms: Query<(&PyrArm, &mut Transform), (Without<FanBeam>, Without<PyrDj>)>,
    haze: Query<&HazePlane>,
    glow: Query<&FloorGlow>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let dt = time.delta_secs().min(0.05);
    let pyr = mode.mode == VisualMode::Pyramid;
    if music.drop_edge {
        mode.flash_until_beat = music.beat_total + 8.0;
        mode.flash_len = 8.0;
        mode.silence_k = 1.0;
    } else if music.impact_edge {
        // saída do silêncio: explosão de cor mais curta que o drop
        mode.flash_until_beat = music.beat_total + 4.0;
        mode.flash_len = 4.0;
        mode.silence_k = 1.0;
    }
    if music.snare_edge {
        mode.chase_offset = (mode.chase_offset + 0.125).min(0.5);
    }
    if music.fired(crate::music::CueKind::BarBoundary) {
        mode.chase_offset *= 0.5;
    }
    mode.snare_env = (mode.snare_env * (-dt * 7.0).exp()).max(music.instruments.snare);
    {
        let target = if music.silence { 0.03 } else { 1.0 };
        let rate = if target < mode.silence_k { 25.0 } else { 14.0 };
        mode.silence_k += (target - mode.silence_k) * (1.0 - (-dt * rate).exp());
    }
    // luzes próprias desligadas fora do modo
    if !pyr {
        for (_, pl, sl) in &mut lights {
            if let Some(mut l) = pl {
                l.intensity = 0.0;
            }
            if let Some(mut l) = sl {
                l.intensity = 0.0;
            }
        }
        return;
    }
    let flash = music.beat_total < mode.flash_until_beat;
    let st = pstate(&music, flash);
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let kick = kick_env(&music);
    let phrase = (music.bar() / 4).rem_euclid(6) as usize;
    // campo monocromático: frase manda; breakdown esfria p/ branco-azul,
    // drop puxa vermelho/branco em frases alternadas.
    // SINCRONIA (8.2): sem lerp pos-beat (era dt*9, ~110 ms de
    // atraso percebido); o blend acontece nos ultimos 0,5 beat
    // ANTES da fronteira de frase e no downbeat a cor ja e a nova.
    let target_for = |ph: usize| match st {
        PState::Breakdown | PState::Low => mix(FIELD[0], FIELD[5], 0.16),
        PState::Idle => FIELD[0],
        PState::Drop if ph % 2 == 0 => FIELD[2],
        _ => FIELD[ph % 5],
    };
    let pos16 = music.beat_total.rem_euclid(16.0);
    mode.color = if music.playing && pos16 > 15.5 {
        let x = (pos16 - 15.5) / 0.5;
        mix(target_for(phrase), target_for(phrase + 1), x * x * (3.0 - 2.0 * x))
    } else {
        target_for(phrase)
    };
    // filter tinge o campo (lowpass avermelha/escurece, highpass
    // clareia); acento = próximo campo, p/ o gradiente do xf
    let col = music.hand.tint(mode.color, 1.0);
    let accent = music.hand.tint(FIELD[(phrase + 1) % 5], 0.6);
    // blackout curto: último beat antes do drop (cue ou analysis,
    // pelo alvo do scheduler) apaga quase tudo; silêncio idem
    let blackout = music.silence
        || music.drop_beats_remaining().map(|b| b > 0.0 && b <= 1.0).unwrap_or(false);
    let master = (if blackout && !music.silence {
        0.05
    } else {
        match st {
            PState::Idle => 0.62,
            PState::Low | PState::Breakdown => 0.78,
            PState::Groove => 0.95,
            PState::Buildup => 0.85 + energy * 0.55,
            PState::High => 1.18,
            PState::Drop => 1.35,
        }
    }) * mode.silence_k * music.hand.deck_k() * music.hand.filter_k();
    let flash_k = if flash {
        (1.0 - (music.beat_total - (mode.flash_until_beat - mode.flash_len)) / mode.flash_len)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };

    // parede LED (redesenha a 20 Hz)
    mode.wall_timer -= dt;
    let beat_now = music.beat_total.floor() as i64;
    if mode.wall_timer <= 0.0 || beat_now != mode.wall_beat {
        mode.wall_timer = 0.05;
        mode.wall_beat = beat_now;
        let data = draw_wall(&music, st, col, accent, master, flash_k, blackout);
        for w in &wall {
            if let Some(mut img) = images.get_mut(&w.image) {
                img.data = Some(data.clone());
            }
            if let Some(mut m) = materials.get_mut(&w.mat) {
                // HDR de verdade: groove ~3.2, high ~4.0, drop ~4.6+
                // (antes 1.9 x textura 0.46 sRGB = 0.32 linear, abaixo
                // do threshold de bloom 0.85: parede azul-marinho morta)
                // silêncio: sem o piso de 0,75 — parede quase preta
                let k = if music.silence {
                    0.35
                } else {
                    1.15 * master.max(0.75) + 0.25 * kick * master
                        + 0.20 * music.instruments.kick * master + flash_k * 0.55
                };
                m.emissive = LinearRgba::new(k, k, k, 1.0);
            }
        }
    }
    for s in &sides {
        if let Some(mut m) = materials.get_mut(&s.mat) {
            // laterais respiram com o bass sustentado
            m.emissive = emissive(
                mix(col, [1.0, 1.0, 1.0], 0.10),
                (1.05 + 0.35 * kick) * master * (0.70 + 0.60 * music.instruments.bass),
            );
        }
    }
    // contornos / triângulo / blocos (dedupe por material)
    let mut seen: Vec<bevy::asset::AssetId<StandardMaterial>> = Vec::new();
    for e in &edges {
        if seen.contains(&e.mat.id()) {
            continue;
        }
        seen.push(e.mat.id());
        // silêncio: pisos de contorno caem p/ piloto mínimo
        let floor0 = if music.silence { 0.03 } else { 0.15 };
        let floor1 = if music.silence { 0.04 } else { 0.18 };
        let k = match e.kind {
            0 => (2.1 + 0.9 * kick) * master.max(floor0),
            1 => (2.9 + 1.1 * kick + flash_k * 1.3) * master.max(floor1),
            _ => {
                // chase geométrico nos blocos: congela no silêncio
                // (chase_beat), avança no snare; eq_low baixo recolhe
                let subdiv = if st == PState::Drop || st == PState::High { 2.0 } else { 1.0 };
                let pos = ((music.chase_beat + mode.chase_offset) * subdiv - e.phase * 0.35).fract();
                let wave = (1.0 - pos).powi(3);
                (1.05 + 1.9 * wave + 0.7 * mode.snare_env) * master
                    * music.hand.eq_low_k().clamp(0.20, 1.15)
            }
        };
        if let Some(mut m) = materials.get_mut(&e.mat) {
            let white = match e.kind { 1 => 0.42, 0 => 0.24, _ => 0.10 };
            m.emissive = emissive(mix(col, [1.0, 1.0, 1.0], white), k);
        }
    }
    // feixes em leque: abertura e varredura no grid por estado
    let (spread, sweep_rate, beam_k) = match st {
        PState::Idle => (0.34, 0.06, 0.35),
        PState::Low | PState::Breakdown => (0.42, 0.125, 0.50),
        PState::Groove => (0.72, 0.25, 1.0),
        PState::Buildup => (0.62 + energy * 0.38, 0.25 + energy * 0.5, 0.95 + energy * 0.75),
        PState::High => (0.95, 0.5, 1.35),
        PState::Drop => (1.08, 0.5, 1.65),
    };
    for (beam, mut tr) in &mut beams {
        let f = beam.idx as f32 / 8.0 * 2.0 - 1.0; // -1..1
        let sweep = (music.beat_total * PI * sweep_rate * 2.0).sin() * 0.16;
        let tilt = -0.52 - energy * 0.16 + (music.beat_total * PI * sweep_rate + beam.idx as f32 * 0.5).sin() * 0.05;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, tilt, 0.0, f * spread + sweep);
        if let Some(mut m) = materials.get_mut(&beam.mat) {
            // silêncio apaga o leque; hat cintila, kick reforça,
            // crossfader tinge o lado audível de acento
            let gate = if music.silence { 0.0 } else { 1.0 };
            let k = beam_k * master * gate
                * (0.72 + 0.35 * kick + 0.35 * music.instruments.kick)
                * (0.88 + 0.35 * music.instruments.hat);
            let bc = mix(col, accent, music.hand.gradient(f) * 0.8);
            m.emissive = emissive(mix(bc, [1.0, 1.0, 1.0], 0.18), 2.1 * k);
            m.base_color = Color::srgba(bc[0], bc[1], bc[2], (0.16 * k).min(0.34));
        }
    }
    // luz real: campo de cor + rim branco sobre a multidão (silhueta)
    for (l, pl, sl) in &mut lights {
        if l.idx == 0 {
            if let Some(mut light) = pl {
                light.color = Color::srgb(col[0], col[1], col[2]);
                light.intensity = 170_000.0 * master
                    * (0.55 + 0.65 * energy + 0.30 * kick + 0.30 * music.instruments.kick);
            }
        } else if let Some(mut light) = sl {
            light.color = Color::srgb(col[0] * 0.4 + 0.6, col[1] * 0.4 + 0.6, col[2] * 0.4 + 0.6);
            light.intensity = 240_000.0 * master * (0.45 + 0.55 * energy);
        }
    }
    for h in &haze {
        if let Some(mut m) = materials.get_mut(&h.mat) {
            m.emissive = emissive(col, 0.14 * master);
            let a = 0.006 + 0.010 * energy * master;
            m.base_color = Color::srgba(col[0], col[1], col[2], a);
        }
    }
    for g in &glow {
        if let Some(mut m) = materials.get_mut(&g.mat) {
            m.emissive = emissive(col, 0.42 * master * (0.6 + 0.4 * kick + 0.5 * music.instruments.bass));
            m.base_color = Color::srgba(col[0], col[1], col[2], 0.05 * master);
        }
    }
    // DJ no topo: quica no beat, braços sobem no buildup/drop
    let t = time.elapsed_secs();
    for mut tr in &mut dj {
        tr.translation.y = 18.1 + if music.playing { kick * 0.14 } else { (t * 1.4).sin() * 0.03 };
    }
    let arm_up = match st {
        PState::Buildup | PState::Drop | PState::High => 2.45,
        PState::Groove => 0.85 + kick * 0.5,
        _ => 0.35,
    };
    for (arm, mut tr) in &mut arms {
        let target = Quat::from_rotation_z(arm.side * arm_up);
        tr.rotation = tr.rotation.slerp(target, (dt * 5.0).min(1.0));
    }
}

// ================= parede LED pontilhada =================
const WALL_W: u32 = 768;
const WALL_H: u32 = 320;
const CELL: u32 = 8; // grade de 96 x 40 pontos

fn glyph(ch: char) -> [&'static str; 7] {
    match ch {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
        'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    }
}

/// Palavra gigante na grade de pontos (grafismo tipográfico ocasional).
fn word_on(word: &str, cx: i32, cy: i32, cols: i32, rows: i32) -> bool {
    let scale = 2i32;
    let text_w = (word.len() as i32 * 6 - 1) * scale;
    let text_h = 7 * scale;
    let x0 = (cols - text_w) / 2;
    let y0 = (rows - text_h) / 2;
    let (lx, ly) = (cx - x0, cy - y0);
    if lx < 0 || ly < 0 || lx >= text_w || ly >= text_h {
        return false;
    }
    let ch_idx = (lx / scale) / 6;
    let gx = (lx / scale) % 6;
    let gy = ly / scale;
    if gx > 4 {
        return false;
    }
    let ch = word.chars().nth(ch_idx as usize).unwrap_or(' ');
    glyph(ch)[gy as usize].as_bytes()[gx as usize] == b'#'
}

fn draw_wall(
    music: &Music,
    st: PState,
    col: [f32; 3],
    accent: [f32; 3],
    master: f32,
    flash_k: f32,
    blackout: bool,
) -> Vec<u8> {
    let cols = (WALL_W / CELL) as i32;
    let rows = (WALL_H / CELL) as i32;
    let mt = music.beat_total;
    let kick = kick_env(music);
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let phrase = music.bar() / 4;
    // palavra ocasional: primeiros 4 beats de frases alternadas no
    // groove/high/drop; vocal forte traz a palavra em qualquer
    // frase (presença) — nunca no silêncio/blackout
    let vocal = (music.instruments.vocal * music.hand.eq_mid_k()).clamp(0.0, 1.0);
    let word = if !blackout
        && matches!(st, PState::Groove | PState::High | PState::Drop | PState::Breakdown)
        && music.beat_in_bar() < 4
        && (phrase.rem_euclid(2) == 1 || vocal > 0.50)
    {
        Some(["FESTIVAL", "DROP", "GABRIEL"][(phrase.rem_euclid(6) / 2) as usize % 3])
    } else {
        None
    };
    let mut data = Vec::with_capacity((WALL_W * WALL_H * 4) as usize);
    for y in 0..WALL_H {
        // textura inverte na vertical (confirmado nas fases anteriores)
        let cy = rows - 1 - (y / CELL) as i32;
        let dy = (y % CELL) as f32 - 3.5;
        for x in 0..WALL_W {
            let cx = (x / CELL) as i32;
            let dx = (x % CELL) as f32 - 3.5;
            // ponto menor = grade de LED legível sob bloom forte
            let dot = (dx * dx + dy * dy) < 6.5;
            // malha esparsa (período 6): losangos grandes o somem no bloom
            let la = (cx + cy).rem_euclid(6) == 0;
            let lb = (cx - cy).rem_euclid(6) == 0;
            let lattice = la || lb;
            let node = la && lb; // cruzamento das diagonais
            // crossfader: gradiente lateral campo->acento na parede
            let u = cx as f32 / cols as f32 * 2.0 - 1.0;
            let col = mix(col, accent, music.hand.gradient(u));
            let (mut c, mut k) = (col, 0.0f32);
            if blackout {
                // só os nós fantasma, quase nada
                if dot && node {
                    c = [1.0, 1.0, 1.0];
                    k = 0.07;
                }
            } else {
                match st {
                    PState::Breakdown | PState::Low => {
                        // campo quase preto, nós tênues, constelação branca
                        k = (if dot { 0.15 } else { 0.07 }) * master;
                        if dot && node {
                            c = mix(col, [1.0, 1.0, 1.0], 0.60);
                            k = 0.38 * master;
                        }
                        let h = hash2(cx, cy, 77);
                        if dot && h > 0.93 {
                            // hat cintila a constelação
                            let tw = 0.55 + 0.45 * (mt * PI + h * 40.0).sin();
                            c = [0.90, 0.94, 1.0];
                            k = (0.9 + 1.1 * tw + 0.8 * music.instruments.hat) * master;
                        }
                    }
                    PState::Idle => {
                        // parado = letreiro: campo saturado medio, a
                        // piramide ja recorta contra ele sem musica
                        k = (if dot { 0.92 } else { 0.55 }) * master.max(0.8);
                        if dot && node {
                            c = mix(col, [1.0, 1.0, 1.0], 0.85);
                            k = 1.1;
                        }
                    }
                    PState::Buildup => {
                        // campo profundo subindo, varredura branca quente
                        let sweep = ((cy as f32 / rows as f32) - (mt * 0.5).fract()).abs();
                        k = (if dot {
                            0.72 + 0.28 * energy + 0.12 * kick
                        } else {
                            0.42 + 0.22 * energy
                        }) * master;
                        if dot && node {
                            c = mix(col, [1.0, 1.0, 1.0], 0.75);
                            k = (1.0 + 0.6 * energy) * master;
                        }
                        if sweep < 0.045 {
                            c = mix(col, [1.0, 1.0, 1.0], 0.85);
                            k = (if dot { 1.3 } else { 1.0 }) * master;
                        }
                    }
                    _ => {
                        // CAMPO CHEIO: ponto em 1.0 sRGB (cor pura 255)
                        // x emissivo HDR 3.4*master = azul eletrico/
                        // laranja/vermelho incandescente florescendo no
                        // bloom, sem pastel (canal menor segue ~0).
                        // Entre-pontos 0.62 mantem a grade de LED legivel;
                        // anel clareia p/ branco quente; no = celula
                        // branca cheia (nao so o ponto).
                        let d = ((cx - cols / 2).abs() + (cy - rows / 2).abs()) as f32;
                        let ring = (d * 0.55 - mt * 2.0).rem_euclid(8.0);
                        k = (if dot { 1.0 } else { 0.62 + 0.10 * kick }) * master;
                        if ring < 1.1 {
                            c = mix(col, [1.0, 1.0, 1.0], 0.38);
                            k = (if dot { 1.15 } else { 0.95 }) * master;
                            if st == PState::Drop {
                                k *= 1.2;
                            }
                        }
                        if node {
                            c = mix(col, [1.0, 1.0, 1.0], 0.88);
                            k = (if dot { 1.3 } else { 1.05 }) * master;
                        }
                    }
                }
                // a linha da malha é PRETA e corta o campo em todo estado:
                // é ela que desenha os losangos sob bloom (claro sobre
                // claro lavava tudo num campo uniforme)
                if lattice && !node {
                    k = 0.0;
                }
                if let Some(w) = word {
                    // vocal engrossa a palavra (dilatação 1 célula)
                    let thick = vocal > 0.55
                        && (word_on(w, cx + 1, cy, cols, rows)
                            || word_on(w, cx - 1, cy, cols, rows)
                            || word_on(w, cx, cy + 1, cols, rows)
                            || word_on(w, cx, cy - 1, cols, rows));
                    if dot && (word_on(w, cx, cy, cols, rows) || thick) {
                        c = [1.0, 1.0, 1.0];
                        k = (1.8 + 0.9 * vocal) * master;
                    } else if word_on(w, cx + 1, cy, cols, rows)
                        || word_on(w, cx - 1, cy, cols, rows)
                        || word_on(w, cx, cy + 1, cols, rows)
                        || word_on(w, cx, cy - 1, cols, rows)
                    {
                        k = 0.0; // halo preto: tipografia com recorte duro
                    }
                }
                if flash_k > 0.0 {
                    // explosão de cor no impacto; malha preta segura o
                    // grafismo e os nós estouram em branco
                    if dot && node {
                        c = [1.0, 1.0, 1.0];
                        k = k.max(2.2 * flash_k * master);
                    } else if !lattice {
                        c = mix(c, mix(col, [1.0, 1.0, 1.0], 0.30), flash_k * 0.85);
                        k = k.max(flash_k * 1.3 * master * if dot { 1.0 } else { 0.85 });
                    }
                }
            }
            let r = (c[0] * k).clamp(0.0, 1.0);
            let g = (c[1] * k).clamp(0.0, 1.0);
            let b = (c[2] * k).clamp(0.0, 1.0);
            data.extend_from_slice(&[
                (r * 255.0) as u8,
                (g * 255.0) as u8,
                (b * 255.0) as u8,
                255,
            ]);
        }
    }
    data
}

// ================= entrada direta (?mode=piramide) =================
#[cfg(target_arch = "wasm32")]
fn start_in_pyramid() -> bool {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalStartMode, getter)]
        static START_MODE: wasm_bindgen::JsValue;
    }
    START_MODE.as_string().map(|s| s == "piramide").unwrap_or(false)
}
#[cfg(not(target_arch = "wasm32"))]
fn start_in_pyramid() -> bool {
    false
}
