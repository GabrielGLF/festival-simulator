//! Cenário "parque de diversões na galáxia" — entorno do mainstage.
//!
//! Identidade própria, low-poly, tudo procedural (sem assets externos):
//! planeta gigante com anéis, nebulosas translúcidas, aurora em fitas,
//! ilhas flutuantes, flora alienígena luminosa nas laterais da pista,
//! montanha-russa em silhueta com carrinho percorrendo a curva, torres
//! sci-fi ao fundo, lanternas/drones sobre a pista e portais luminosos
//! nas entradas laterais.
//!
//! Regras do projeto respeitadas:
//! - NENHUMA luz dinâmica nova: tudo é material emissivo/unlit.
//! - Estrutura rígida: nada escala nem pulsa com a música. As animações
//!   são ambientes, em tempo de parede lento (flutuação, deriva, rotação
//!   do planeta, carrinho da montanha-russa).
//! - Performance: meshes unitários e materiais compartilhados; a pulsação
//!   da flora/lanternas mexe em ~7 materiais no total, não por entidade.
//! - Sem dependência de `crate::meshkit`: só primitivas do Bevy
//!   (Cuboid/Cylinder/Cone/Sphere/Torus) + spline Catmull-Rom própria
//!   para a montanha-russa (com frames por transporte paralelo, para o
//!   carrinho ficar de cabeça para baixo no loop corretamente).
//!
//! Integração (main.rs): `mod scenery;` + `scenery::SceneryPlugin`
//! na lista de plugins. Nada mais é necessário.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

// ================= plugin =================

pub struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_scenery)
            .add_systems(Update, (animate_scenery, pulse_scenery_materials));
    }
}

// ================= componentes / recursos =================

/// Uma única componente de animação ambiente para tudo que se move no
/// cenário (evita conflitos de Query entre vários `&mut Transform`).
#[derive(Component, Clone, Copy)]
enum SceneryAnim {
    /// Planeta: rotação lenta em Y com inclinação fixa do eixo.
    Planet,
    /// Anel do planeta: precessão quase imperceptível.
    PlanetRing,
    /// Lua orbitando o planeta.
    Moon {
        radius: f32,
        speed: f32,
        phase: f32,
        tilt: f32,
    },
    /// Plano de nebulosa derivando lateralmente bem devagar.
    Nebula { base: Vec3, phase: f32 },
    /// Segmento de fita de aurora ondulando.
    AuroraSeg {
        base: Vec3,
        phase: f32,
        tilt: f32,
    },
    /// Ilha flutuante: sobe/desce em seno + balanço leve.
    Island {
        base: Vec3,
        phase: f32,
        amp: f32,
    },
    /// Lanterna/drone derivando sobre a pista em trajetória senoidal.
    Lantern {
        center: Vec3,
        radius: f32,
        speed: f32,
        phase: f32,
    },
    /// Carrinho da montanha-russa (`offset` = posição no trem).
    Cart { offset: f32 },
}

/// Material emissivo compartilhado que pulsa devagar (flora, lanternas,
/// aurora, anéis de torres...). Poucos materiais, muitas entidades.
struct PulseMat {
    mat: Handle<StandardMaterial>,
    base: [f32; 3],
    phase: f32,
    speed: f32,
    amp: f32,
}

#[derive(Resource, Default)]
struct PulseMats(Vec<PulseMat>);

/// Frame da curva da montanha-russa (posição + orientação transportada).
#[derive(Clone, Copy)]
struct TrackFrame {
    pos: Vec3,
    quat: Quat,
}

#[derive(Resource)]
struct CoasterTrack {
    frames: Vec<TrackFrame>,
}

impl CoasterTrack {
    /// Amostra a curva em `t` ∈ [0,1): posição, orientação e "cima"
    /// local (direção do trilho para o corpo do carrinho).
    fn sample(&self, t: f32) -> (Vec3, Quat, Vec3) {
        let n = self.frames.len();
        let f = t.rem_euclid(1.0) * n as f32;
        let i = (f.floor() as usize) % n;
        let j = (i + 1) % n;
        let u = f.fract();
        let pos = self.frames[i].pos.lerp(self.frames[j].pos, u);
        let quat = self.frames[i].quat.slerp(self.frames[j].quat, u);
        (pos, quat, quat * Vec3::Y)
    }
}

// ================= paleta =================
// magenta / roxo / ciano / dourado / menta (emissivos HDR p/ bloom)
const GLOW: [[f32; 3]; 5] = [
    [2.4, 0.35, 1.7], // 0 magenta
    [0.20, 1.9, 2.6], // 1 ciano
    [1.2, 0.50, 2.6], // 2 violeta
    [2.6, 1.6, 0.40], // 3 dourado
    [0.40, 2.4, 1.3], // 4 menta
];
const PLANET_POS: Vec3 = Vec3::new(-80.0, 64.0, -150.0);

// ================= texturas procedurais =================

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

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn to_rgba(c: [f32; 3], a: f32) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// Hash determinístico 0..1 (sem depender de crate de RNG).
fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(2_654_435_761);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    (x % 10_000) as f32 / 10_000.0
}

/// Planeta gasoso: faixas horizontais onduladas na paleta do festival
/// (turquesa → violeta → magenta → creme/dourado) + tempestade oval.
fn planet_texture() -> Image {
    // paradas de cor das faixas, do polo ao equador (espelhado depois)
    let stops: [[f32; 3]; 7] = [
        [0.75, 0.85, 0.95], // polo gelado
        [0.20, 0.65, 0.85], // turquesa
        [0.35, 0.25, 0.80], // violeta
        [0.95, 0.80, 0.55], // creme dourado
        [0.90, 0.35, 0.65], // magenta suave
        [0.25, 0.45, 0.90], // azul
        [0.98, 0.88, 0.65], // faixa clara do equador
    ];
    make_image(512, 256, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 256.0;
        // ondulação das faixas + turbulência fina horizontal
        let warp = (u * PI * 6.0 + v * 9.0).sin() * 0.012
            + (u * PI * 22.0 - v * 30.0).sin() * 0.004;
        let band = ((v + warp) * 2.0 - 1.0).abs(); // 0 equador, 1 polo
        let f = band * (stops.len() - 1) as f32;
        let i = (f.floor() as usize).min(stops.len() - 2);
        let mut c = mix3(stops[i], stops[i + 1], f.fract());
        // estrias finas dentro das faixas
        let streak = 0.92 + 0.08 * (v * 220.0 + (u * PI * 10.0).sin() * 2.0).sin();
        c = [c[0] * streak, c[1] * streak, c[2] * streak];
        // tempestade oval (Grande Mancha rosa/dourada)
        let d = ((u - 0.68) * 2.6).powi(2) + ((v - 0.62) * 5.2).powi(2);
        if d < 1.0 {
            let k = (1.0 - d).powf(0.6);
            c = mix3(c, [1.0, 0.45, 0.55], k * 0.85);
            if d < 0.25 {
                c = mix3(c, [1.0, 0.85, 0.55], 0.6);
            }
        }
        to_rgba(c, 1.0)
    })
}

/// Nebulosa suave: soma de blobs gaussianos com alfa que some nas
/// bordas. RGB pré-multiplicado pelo alfa para o emissivo não vazar
/// retângulo visível.
fn nebula_texture(seed: u32, hue_a: [f32; 3], hue_b: [f32; 3]) -> Image {
    // centros/raios dos blobs derivados da seed
    let blobs: Vec<(f32, f32, f32)> = (0..9)
        .map(|i| {
            (
                0.15 + 0.70 * hash01(seed + i * 3),
                0.20 + 0.60 * hash01(seed + i * 3 + 1),
                0.10 + 0.20 * hash01(seed + i * 3 + 2),
            )
        })
        .collect();
    make_image(256, 128, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 128.0;
        let mut density = 0.0f32;
        for (bx, by, br) in &blobs {
            let d2 = ((u - bx) * 1.6).powi(2) + (v - by).powi(2);
            density += (-d2 / (br * br)).exp();
        }
        // fade elíptico nas bordas do plano
        let edge = (1.0 - ((u - 0.5) * 2.0).powi(2)).max(0.0)
            * (1.0 - ((v - 0.5) * 2.0).powi(2)).max(0.0);
        let alpha = (density * 0.55).clamp(0.0, 1.0) * edge.powf(0.7);
        // cor mistura os dois tons por um ruído senoidal suave
        let t = 0.5 + 0.5 * (u * 7.0 + v * 5.0 + seed as f32).sin();
        let c = mix3(hue_a, hue_b, t);
        // estrelinhas dentro da nebulosa
        let star = hash01(x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263));
        let boost = if star > 0.9985 { 0.9 } else { 0.0 };
        to_rgba(
            [
                c[0] * alpha + boost,
                c[1] * alpha + boost,
                c[2] * alpha + boost,
            ],
            alpha,
        )
    })
}

/// Cortina de aurora: gradiente vertical de alfa (some em cima e em
/// baixo) com estrias verticais. Quase branca: a cor vem do tinte do
/// material, então a mesma textura serve para as duas fitas.
fn aurora_texture() -> Image {
    make_image(128, 128, |x, y| {
        let u = x as f32 / 128.0;
        let v = y as f32 / 128.0;
        let curtain = (v * PI).sin().powf(1.6);
        let streaks = 0.65
            + 0.35 * (u * PI * 36.0 + (v * 4.0).sin() * 1.5).sin().abs();
        let alpha = curtain * streaks;
        to_rgba([0.85, 1.0, 0.95], alpha)
    })
}

// ================= kit de meshes/materiais compartilhados =================

struct Kit {
    // meshes unitários (escala via Transform)
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    cuboid: Handle<Mesh>,
    torus: Handle<Mesh>,      // major 1, tubo 0.07
    torus_thin: Handle<Mesh>, // major 1, tubo 0.035
    // materiais
    glow: [Handle<StandardMaterial>; 5], // paleta, pulsando devagar
    rock: Handle<StandardMaterial>,      // rocha das ilhas
    silhouette: Handle<StandardMaterial>, // torres/suportes (com fog)
    dark: Handle<StandardMaterial>,      // metal escuro
    grass_top: Handle<StandardMaterial>, // topo luminoso das ilhas
    stem: Handle<StandardMaterial>,      // caule da flora
    rail_a: Handle<StandardMaterial>,    // trilho ciano
    rail_b: Handle<StandardMaterial>,    // trilho magenta
    runway: Handle<StandardMaterial>,    // faixa de entrada dos portais
    cart_body: [Handle<StandardMaterial>; 3],
}

fn glow_material(
    materials: &mut Assets<StandardMaterial>,
    rgb: [f32; 3],
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::srgb(rgb[0].min(1.0), rgb[1].min(1.0), rgb[2].min(1.0)),
        emissive: LinearRgba::new(rgb[0], rgb[1], rgb[2], 1.0),
        unlit: true,
        // sem fog: anéis das torres/ilhas distantes continuam acesos
        fog_enabled: false,
        ..default()
    })
}

fn build_kit(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pulses: &mut Vec<PulseMat>,
) -> Kit {
    let glow: [Handle<StandardMaterial>; 5] = std::array::from_fn(|i| {
        let mat = glow_material(materials, GLOW[i]);
        pulses.push(PulseMat {
            mat: mat.clone(),
            base: GLOW[i],
            phase: i as f32 * 1.26,
            speed: 0.55,
            amp: 0.22,
        });
        mat
    });
    let cart_colors = [[0.90, 0.20, 0.55], [0.10, 0.65, 0.90], [0.95, 0.65, 0.15]];
    Kit {
        sphere: meshes.add(Sphere::new(1.0).mesh().uv(18, 12)),
        cylinder: meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(12)),
        cone: meshes.add(Cone::new(1.0, 1.0).mesh().resolution(10)),
        cuboid: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        torus: meshes.add(Torus {
            minor_radius: 0.07,
            major_radius: 1.0,
        }),
        torus_thin: meshes.add(Torus {
            minor_radius: 0.035,
            major_radius: 1.0,
        }),
        glow,
        rock: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.08, 0.18),
            emissive: LinearRgba::new(0.05, 0.03, 0.10, 1.0),
            perceptual_roughness: 1.0,
            ..default()
        }),
        silhouette: materials.add(StandardMaterial {
            base_color: Color::srgb(0.045, 0.05, 0.13),
            emissive: LinearRgba::new(0.03, 0.04, 0.10, 1.0),
            perceptual_roughness: 0.9,
            ..default()
        }),
        dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.06, 0.06, 0.11),
            perceptual_roughness: 0.6,
            metallic: 0.5,
            ..default()
        }),
        grass_top: materials.add(StandardMaterial {
            base_color: Color::srgb(0.05, 0.45, 0.35),
            emissive: LinearRgba::new(0.10, 0.85, 0.60, 1.0),
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        stem: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.36, 0.55),
            emissive: LinearRgba::new(0.16, 0.10, 0.28, 1.0),
            perceptual_roughness: 0.9,
            ..default()
        }),
        rail_a: glow_material(materials, [0.15, 1.35, 1.8]),
        rail_b: glow_material(materials, [1.7, 0.30, 1.25]),
        runway: materials.add(StandardMaterial {
            base_color: Color::srgb(0.0, 0.55, 0.75),
            emissive: LinearRgba::new(0.05, 0.75, 1.05, 1.0),
            unlit: true,
            ..default()
        }),
        cart_body: std::array::from_fn(|i| {
            let c = cart_colors[i];
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: LinearRgba::new(c[0] * 0.45, c[1] * 0.45, c[2] * 0.45, 1.0),
                perceptual_roughness: 0.45,
                fog_enabled: false,
                ..default()
            })
        }),
    }
}

/// Spawn simples de um mesh compartilhado com escala/rotação.
fn put(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    pos: Vec3,
    scale: Vec3,
    rot: Quat,
) {
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(pos)
            .with_rotation(rot)
            .with_scale(scale),
    ));
}

/// Segmento cilíndrico entre dois pontos (trilhos, suportes).
fn put_segment(
    commands: &mut Commands,
    kit: &Kit,
    mat: &Handle<StandardMaterial>,
    a: Vec3,
    b: Vec3,
    radius: f32,
) {
    let dir = b - a;
    let len = dir.length();
    if len < 0.001 {
        return;
    }
    put(
        commands,
        &kit.cylinder,
        mat,
        (a + b) * 0.5,
        Vec3::new(radius, len, radius),
        Quat::from_rotation_arc(Vec3::Y, dir / len),
    );
}

// ================= spawn principal =================

fn spawn_scenery(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut pulses: Vec<PulseMat> = Vec::new();
    let kit = build_kit(&mut meshes, &mut materials, &mut pulses);

    spawn_sky(
        &mut commands,
        &kit,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut pulses,
    );
    spawn_islands(&mut commands, &kit);
    spawn_flora(&mut commands, &kit);
    let track = spawn_coaster(&mut commands, &kit);
    spawn_towers(&mut commands, &kit);
    spawn_lanterns(&mut commands, &kit);
    spawn_portals(&mut commands, &kit);

    commands.insert_resource(track);
    commands.insert_resource(PulseMats(pulses));
}

// ---------- 1+2. planeta, nebulosa, aurora ----------

fn spawn_sky(
    commands: &mut Commands,
    kit: &Kit,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    pulses: &mut Vec<PulseMat>,
) {
    // ---- nebulosas (atrás de tudo, na frente do backdrop z=-178) ----
    let nebula_tex = [
        images.add(nebula_texture(11, [0.85, 0.20, 0.65], [0.35, 0.20, 0.90])),
        images.add(nebula_texture(47, [0.10, 0.55, 0.95], [0.45, 0.20, 0.95])),
        images.add(nebula_texture(83, [0.95, 0.55, 0.20], [0.85, 0.20, 0.60])),
    ];
    // (centro, tamanho, textura, alfa)
    let nebulas: [(Vec3, Vec2, usize, f32); 5] = [
        (Vec3::new(-72.0, 80.0, -166.0), Vec2::new(210.0, 88.0), 0, 0.50),
        (Vec3::new(78.0, 90.0, -170.0), Vec2::new(200.0, 84.0), 1, 0.48),
        (Vec3::new(0.0, 112.0, -172.0), Vec2::new(280.0, 74.0), 0, 0.34),
        (Vec3::new(-118.0, 34.0, -164.0), Vec2::new(140.0, 64.0), 1, 0.40),
        (Vec3::new(120.0, 38.0, -168.0), Vec2::new(150.0, 66.0), 2, 0.36),
    ];
    for (i, (pos, size, tex, alpha)) in nebulas.into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, alpha),
            base_color_texture: Some(nebula_tex[tex].clone()),
            emissive_texture: Some(nebula_tex[tex].clone()),
            emissive: LinearRgba::new(0.85, 0.85, 0.9, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        });
        commands.spawn((
            SceneryAnim::Nebula {
                base: pos,
                phase: i as f32 * 1.7,
            },
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, 0.5))),
            MeshMaterial3d(mat),
            Transform::from_translation(pos),
        ));
    }

    // ---- aurora: duas fitas de segmentos translúcidos no topo ----
    let aurora_tex = images.add(aurora_texture());
    // (y, z, tinte, emissivo, fase, altura do segmento)
    let ribbons: [(f32, f32, [f32; 3], [f32; 3], f32, f32); 2] = [
        (94.0, -156.0, [0.25, 1.0, 0.75], [0.15, 1.15, 0.80], 0.0, 20.0),
        (108.0, -164.0, [0.85, 0.35, 1.0], [0.85, 0.30, 1.25], 2.4, 24.0),
    ];
    let seg_mesh = meshes.add(Cuboid::new(8.5, 1.0, 0.2));
    for (ry, rz, tint, emis, phase0, seg_h) in ribbons {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(tint[0], tint[1], tint[2], 0.30),
            base_color_texture: Some(aurora_tex.clone()),
            emissive_texture: Some(aurora_tex.clone()),
            emissive: LinearRgba::new(emis[0], emis[1], emis[2], 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        });
        pulses.push(PulseMat {
            mat: mat.clone(),
            base: emis,
            phase: phase0,
            speed: 0.30,
            amp: 0.35,
        });
        for i in 0..30 {
            let x = -128.0 + i as f32 * 8.8;
            // a fita faz um arco suave e ondula em profundidade
            let arc = (1.0 - (x / 140.0).powi(2)).max(0.0) * 7.0;
            let base = Vec3::new(
                x,
                ry + arc + (x * 0.045 + phase0).sin() * 2.2,
                rz + (x * 0.03 + phase0).cos() * 4.0,
            );
            commands.spawn((
                SceneryAnim::AuroraSeg {
                    base,
                    phase: phase0 + i as f32 * 0.42,
                    tilt: (x * 0.02 + phase0).sin() * 0.16,
                },
                Mesh3d(seg_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(base).with_scale(Vec3::new(1.0, seg_h, 1.0)),
            ));
        }
    }

    // ---- planeta gigante com anéis (alto à esquerda, fora do palco) ----
    let planet_tex = images.add(planet_texture());
    let planet_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(planet_tex.clone()),
        emissive_texture: Some(planet_tex),
        emissive: LinearRgba::new(0.80, 0.80, 0.88, 1.0),
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SceneryAnim::Planet,
        Mesh3d(meshes.add(Sphere::new(26.0).mesh().uv(48, 32))),
        MeshMaterial3d(planet_mat),
        Transform::from_translation(PLANET_POS),
    ));
    // anel principal achatado e inclinado + anel interno fino ciano
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.75, 0.55, 0.55),
        emissive: LinearRgba::new(0.95, 0.62, 0.38, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let ring2_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.85, 1.0, 0.35),
        emissive: LinearRgba::new(0.25, 0.85, 1.15, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SceneryAnim::PlanetRing,
        Mesh3d(meshes.add(Torus {
            minor_radius: 6.5,
            major_radius: 39.0,
        })),
        MeshMaterial3d(ring_mat),
        Transform::from_translation(PLANET_POS)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 1.14, 0.0, 0.34))
            .with_scale(Vec3::new(1.0, 1.0, 0.16)),
    ));
    commands.spawn((
        SceneryAnim::PlanetRing,
        Mesh3d(meshes.add(Torus {
            minor_radius: 2.2,
            major_radius: 31.5,
        })),
        MeshMaterial3d(ring2_mat),
        Transform::from_translation(PLANET_POS)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 1.14, 0.0, 0.34))
            .with_scale(Vec3::new(1.0, 1.0, 0.16)),
    ));
    // duas luas pequenas em órbita lenta
    for (radius, speed, phase, tilt, size, glow_idx) in [
        (46.0f32, 0.030f32, 0.8f32, 0.35f32, 3.2f32, 3usize),
        (58.0, -0.021, 3.6, -0.20, 2.2, 1),
    ] {
        commands.spawn((
            SceneryAnim::Moon {
                radius,
                speed,
                phase,
                tilt,
            },
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(kit.glow[glow_idx].clone()),
            Transform::from_translation(PLANET_POS).with_scale(Vec3::splat(size)),
        ));
    }
}

// ---------- 3. ilhas flutuantes ----------

fn spawn_islands(commands: &mut Commands, kit: &Kit) {
    // (posição, escala, fase) — emolduram o palco sem tapá-lo
    let islands: [(Vec3, f32, f32); 5] = [
        (Vec3::new(-52.0, 26.0, -95.0), 1.25, 0.0),
        (Vec3::new(78.0, 38.0, -115.0), 1.10, 1.6),
        (Vec3::new(-88.0, 42.0, -122.0), 0.95, 3.1),
        (Vec3::new(44.0, 52.0, -142.0), 0.80, 4.4),
        (Vec3::new(-30.0, 58.0, -150.0), 0.68, 5.5),
    ];
    for (idx, (pos, s, phase)) in islands.into_iter().enumerate() {
        let glow = &kit.glow[idx % 5];
        commands
            .spawn((
                SceneryAnim::Island {
                    base: pos,
                    phase,
                    amp: 0.9 + s * 0.5,
                },
                Transform::from_translation(pos).with_scale(Vec3::splat(s)),
                Visibility::default(),
            ))
            .with_children(|p| {
                // cone rochoso invertido (ponta para baixo)
                p.spawn((
                    Mesh3d(kit.cone.clone()),
                    MeshMaterial3d(kit.rock.clone()),
                    Transform::from_xyz(0.0, -3.4, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(6.2, 7.6, 6.2)),
                ));
                // lasca de rocha lateral, para silhueta irregular
                p.spawn((
                    Mesh3d(kit.cone.clone()),
                    MeshMaterial3d(kit.rock.clone()),
                    Transform::from_xyz(3.4, -4.6, 1.2)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, PI, 0.0, 0.35))
                        .with_scale(Vec3::new(2.0, 4.2, 2.0)),
                ));
                // topo gramado luminoso + aro de luz na borda
                p.spawn((
                    Mesh3d(kit.cylinder.clone()),
                    MeshMaterial3d(kit.grass_top.clone()),
                    Transform::from_xyz(0.0, 0.55, 0.0)
                        .with_scale(Vec3::new(6.0, 0.9, 6.0)),
                ));
                p.spawn((
                    Mesh3d(kit.torus_thin.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(0.0, 0.95, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI / 2.0))
                        .with_scale(Vec3::splat(6.0)),
                ));
                if idx % 2 == 0 {
                    // árvore alienígena: tronco + copas emissivas
                    p.spawn((
                        Mesh3d(kit.cylinder.clone()),
                        MeshMaterial3d(kit.stem.clone()),
                        Transform::from_xyz(-1.2, 2.6, 0.4)
                            .with_rotation(Quat::from_rotation_z(0.14))
                            .with_scale(Vec3::new(0.32, 3.4, 0.32)),
                    ));
                    for (off, r, gi) in [
                        (Vec3::new(-1.7, 5.2, 0.4), 1.9, idx % 5),
                        (Vec3::new(-0.2, 4.3, 1.1), 1.25, (idx + 2) % 5),
                        (Vec3::new(-2.9, 4.1, -0.5), 1.05, (idx + 4) % 5),
                    ] {
                        p.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.glow[gi].clone()),
                            Transform::from_translation(off)
                                .with_scale(Vec3::new(r, r * 0.82, r)),
                        ));
                    }
                } else {
                    // cristal grande brotando do topo + cristais menores
                    for (off, h, tilt, gi) in [
                        (Vec3::new(0.4, 3.4, 0.0), 5.6, 0.10, idx % 5),
                        (Vec3::new(-2.2, 2.0, 1.4), 3.0, -0.28, (idx + 1) % 5),
                        (Vec3::new(2.6, 1.7, -1.2), 2.4, 0.34, (idx + 3) % 5),
                    ] {
                        p.spawn((
                            Mesh3d(kit.cone.clone()),
                            MeshMaterial3d(kit.glow[gi].clone()),
                            Transform::from_translation(off)
                                .with_rotation(Quat::from_rotation_z(tilt))
                                .with_scale(Vec3::new(0.95, h, 0.95)),
                        ));
                    }
                }
                // luzinhas penduradas sob a borda + cristal na ponta
                for k in 0..5 {
                    let a = k as f32 / 5.0 * PI * 2.0 + phase;
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(kit.glow[(idx + k) % 5].clone()),
                        Transform::from_xyz(a.cos() * 4.6, -1.5, a.sin() * 4.6)
                            .with_scale(Vec3::splat(0.34)),
                    ));
                }
                p.spawn((
                    Mesh3d(kit.cone.clone()),
                    MeshMaterial3d(kit.glow[3].clone()),
                    Transform::from_xyz(0.0, -8.3, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(0.55, 1.8, 0.55)),
                ));
            });
    }
}

// ---------- 4. flora alienígena nas laterais da pista ----------

fn spawn_flora(commands: &mut Commands, kit: &Kit) {
    for side in [-1.0f32, 1.0] {
        // fileira externa (x=±44), entre as bandeiras: cogumelos e
        // plantas alternados, alturas variadas deterministicamente
        for i in 0..11 {
            let z = 24.0 - i as f32 * 5.0;
            let x = side * (44.0 + (hash01(i as u32 * 7 + if side > 0.0 { 3 } else { 0 }) - 0.5) * 2.4);
            let h = 2.2 + hash01(i as u32 * 13 + 5) * 2.4;
            let glow_idx = (i + if side > 0.0 { 2 } else { 0 }) % 5;
            if i % 2 == 0 {
                spawn_mushroom(commands, kit, Vec3::new(x, 0.0, z), h, glow_idx);
            } else {
                spawn_alien_plant(commands, kit, Vec3::new(x, 0.0, z), h, glow_idx);
            }
        }
        // cogumelos baixinhos na beira da pista (x=±37.2), fugindo dos
        // vãos dos portais (z≈12 e z≈-18)
        for (i, z) in [22.0f32, 3.0, -5.0, -26.0].into_iter().enumerate() {
            let glow_idx = (i * 2 + if side > 0.0 { 1 } else { 0 }) % 5;
            spawn_mushroom(
                commands,
                kit,
                Vec3::new(side * 37.2, 0.0, z),
                1.1 + hash01(i as u32 * 17) * 0.7,
                glow_idx,
            );
        }
    }
}

fn spawn_mushroom(commands: &mut Commands, kit: &Kit, pos: Vec3, h: f32, glow_idx: usize) {
    // caule levemente inclinado
    put(
        commands,
        &kit.cylinder,
        &kit.stem,
        pos + Vec3::new(0.0, h * 0.5, 0.0),
        Vec3::new(0.30, h, 0.30),
        Quat::from_rotation_z((hash01((pos.z * 10.0) as u32) - 0.5) * 0.22),
    );
    // capuz brilhante achatado + orbe no topo
    let cap_r = 0.85 + h * 0.28;
    put(
        commands,
        &kit.sphere,
        &kit.glow[glow_idx],
        pos + Vec3::new(0.0, h + cap_r * 0.28, 0.0),
        Vec3::new(cap_r, cap_r * 0.55, cap_r),
        Quat::IDENTITY,
    );
    put(
        commands,
        &kit.sphere,
        &kit.glow[3],
        pos + Vec3::new(0.0, h + cap_r * 0.85, 0.0),
        Vec3::splat(0.20),
        Quat::IDENTITY,
    );
    // cogumelinhos satélites na base
    for k in 0..2 {
        let a = hash01((pos.x * 7.0 + pos.z * 3.0) as u32 + k * 31) * PI * 2.0;
        let off = Vec3::new(a.cos() * cap_r * 0.9, 0.0, a.sin() * cap_r * 0.9);
        put(
            commands,
            &kit.cylinder,
            &kit.stem,
            pos + off + Vec3::new(0.0, 0.30, 0.0),
            Vec3::new(0.13, 0.6, 0.13),
            Quat::IDENTITY,
        );
        put(
            commands,
            &kit.sphere,
            &kit.glow[(glow_idx + 2) % 5],
            pos + off + Vec3::new(0.0, 0.68, 0.0),
            Vec3::new(0.42, 0.24, 0.42),
            Quat::IDENTITY,
        );
    }
}

fn spawn_alien_plant(commands: &mut Commands, kit: &Kit, pos: Vec3, h: f32, glow_idx: usize) {
    put(
        commands,
        &kit.cylinder,
        &kit.stem,
        pos + Vec3::new(0.0, h * 0.5, 0.0),
        Vec3::new(0.20, h, 0.20),
        Quat::IDENTITY,
    );
    // pétalas-cone abrindo em volta de um orbe dourado
    let top = pos + Vec3::new(0.0, h, 0.0);
    for k in 0..5 {
        let a = k as f32 / 5.0 * PI * 2.0 + pos.z;
        let dir = Vec3::new(a.cos() * 0.75, 0.85, a.sin() * 0.75).normalize();
        put(
            commands,
            &kit.cone,
            &kit.glow[glow_idx],
            top + dir * h * 0.30,
            Vec3::new(0.34, h * 0.62, 0.34),
            Quat::from_rotation_arc(Vec3::Y, dir),
        );
    }
    put(
        commands,
        &kit.sphere,
        &kit.glow[3],
        top + Vec3::new(0.0, h * 0.18, 0.0),
        Vec3::splat(0.34),
        Quat::IDENTITY,
    );
    // folhas luminosas na base
    for k in 0..3 {
        let a = k as f32 / 3.0 * PI * 2.0 + pos.x;
        let dir = Vec3::new(a.cos(), 0.45, a.sin()).normalize();
        put(
            commands,
            &kit.cone,
            &kit.glow[4],
            pos + dir * 0.55 + Vec3::new(0.0, 0.25, 0.0),
            Vec3::new(0.26, 1.3, 0.26),
            Quat::from_rotation_arc(Vec3::Y, dir),
        );
    }
}

// ---------- 5. montanha-russa em silhueta (fundo esquerdo) ----------

/// Pontos de controle do traçado fechado: estação → subida → queda →
/// curvas/hills → loop vertical → retorno. O loop é amostrado em volta
/// do centro (-57, 11, -79), no plano vertical da direção (1,0,1)/√2.
fn coaster_control_points() -> Vec<Vec3> {
    vec![
        Vec3::new(-46.0, 6.0, -58.0),  // estação
        Vec3::new(-56.0, 7.0, -54.0),
        Vec3::new(-70.0, 12.0, -56.0), // lift hill
        Vec3::new(-82.0, 25.0, -62.0), // topo
        Vec3::new(-90.0, 23.0, -70.0),
        Vec3::new(-95.0, 7.0, -80.0),  // queda
        Vec3::new(-90.0, 12.0, -90.0), // curva/hill
        Vec3::new(-78.0, 16.0, -94.0),
        Vec3::new(-68.0, 7.0, -90.0),  // descida p/ o loop
        Vec3::new(-64.0, 5.0, -86.0),  // entrada do loop
        Vec3::new(-53.3, 8.0, -75.3),  // loop subindo
        Vec3::new(-53.3, 14.0, -75.3),
        Vec3::new(-57.0, 17.0, -79.0), // topo do loop
        Vec3::new(-60.7, 14.0, -82.7),
        Vec3::new(-60.7, 8.0, -82.7),  // loop descendo
        Vec3::new(-50.0, 5.0, -72.0),  // saída do loop
        Vec3::new(-42.0, 8.0, -64.0),  // bunny hop de retorno
    ]
}

fn spline_point(pts: &[Vec3], t: f32) -> Vec3 {
    let n = pts.len();
    let f = t.rem_euclid(1.0) * n as f32;
    let i = f.floor() as usize % n;
    let u = f.fract();
    let p0 = pts[(i + n - 1) % n];
    let p1 = pts[i];
    let p2 = pts[(i + 1) % n];
    let p3 = pts[(i + 2) % n];
    // Catmull-Rom uniforme
    (p1 * 2.0
        + (p2 - p0) * u
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * u * u
        + (p3 - p0 + (p1 - p2) * 3.0) * u * u * u)
        * 0.5
}

/// Frames ao longo da curva por transporte paralelo: o "cima" do trilho
/// gira junto no loop (carrinho de cabeça para baixo no topo) sem
/// torções bruscas. A torção residual do circuito fechado é distribuída
/// ao longo do traçado para não haver tranco na emenda.
fn build_track_frames(pts: &[Vec3], samples: usize) -> Vec<TrackFrame> {
    let eps = 0.5 / samples as f32;
    let mut pos = Vec::with_capacity(samples);
    let mut dir = Vec::with_capacity(samples);
    for i in 0..samples {
        let t = i as f32 / samples as f32;
        pos.push(spline_point(pts, t));
        dir.push((spline_point(pts, t + eps) - spline_point(pts, t - eps)).normalize());
    }
    // transporte paralelo do eixo lateral
    let mut sides = Vec::with_capacity(samples);
    let mut side = Vec3::Y.cross(dir[0]).normalize();
    sides.push(side);
    for i in 1..samples {
        let rot = Quat::from_rotation_arc(dir[i - 1], dir[i]);
        side = (rot * side).normalize();
        sides.push(side);
    }
    // torção residual ao fechar o circuito
    let rot_close = Quat::from_rotation_arc(dir[samples - 1], dir[0]);
    let side_end = (rot_close * side).normalize();
    let twist = sides[0]
        .cross(side_end)
        .dot(dir[0])
        .atan2(sides[0].dot(side_end));
    (0..samples)
        .map(|i| {
            let fix = Quat::from_axis_angle(dir[i], -twist * i as f32 / samples as f32);
            let s = (fix * sides[i]).normalize();
            let up = dir[i].cross(s).normalize();
            // re-ortogonaliza: lateral = cima × direção
            let s = up.cross(dir[i]).normalize();
            TrackFrame {
                pos: pos[i],
                quat: Quat::from_mat3(&Mat3::from_cols(s, up, dir[i])).normalize(),
            }
        })
        .collect()
}

fn spawn_coaster(commands: &mut Commands, kit: &Kit) -> CoasterTrack {
    let pts = coaster_control_points();
    let frames = build_track_frames(&pts, 144);
    let n = frames.len();
    let loop_center = Vec3::new(-57.0, 11.0, -79.0);

    for i in 0..n {
        let a = frames[i];
        let b = frames[(i + 1) % n];
        let side_a = a.quat * Vec3::X;
        let side_b = b.quat * Vec3::X;
        // dois trilhos luminosos (ciano/magenta) offsetados do eixo
        put_segment(
            commands,
            kit,
            &kit.rail_a,
            a.pos + side_a * 0.48,
            b.pos + side_b * 0.48,
            0.13,
        );
        put_segment(
            commands,
            kit,
            &kit.rail_b,
            a.pos - side_a * 0.48,
            b.pos - side_b * 0.48,
            0.13,
        );
        // dormentes escuros a cada 3 amostras
        if i % 3 == 0 {
            let up = a.quat * Vec3::Y;
            put(
                commands,
                &kit.cuboid,
                &kit.dark,
                a.pos - up * 0.10,
                Vec3::new(1.35, 0.12, 0.34),
                a.quat,
            );
        }
        // suportes verticais (fora do loop, onde a estrutura é outra)
        if i % 9 == 0 && a.pos.y > 6.5 && a.pos.distance(loop_center) > 9.5 {
            put_segment(
                commands,
                kit,
                &kit.silhouette,
                Vec3::new(a.pos.x, 0.0, a.pos.z),
                Vec3::new(a.pos.x, a.pos.y - 0.25, a.pos.z),
                0.24,
            );
            put(
                commands,
                &kit.cuboid,
                &kit.silhouette,
                Vec3::new(a.pos.x, a.pos.y - 0.45, a.pos.z),
                Vec3::new(2.3, 0.18, 0.18),
                a.quat,
            );
        }
    }

    // estação: plataforma, pilares, telhado e faixa luminosa
    let station = Vec3::new(-48.0, 0.0, -57.0);
    put(
        commands,
        &kit.cuboid,
        &kit.silhouette,
        station + Vec3::new(0.0, 2.4, 0.0),
        Vec3::new(11.0, 4.8, 7.5),
        Quat::IDENTITY,
    );
    for (dx, dz) in [(-4.8, -3.2), (4.8, -3.2), (-4.8, 3.2), (4.8, 3.2)] {
        put(
            commands,
            &kit.cylinder,
            &kit.dark,
            station + Vec3::new(dx, 7.6, dz),
            Vec3::new(0.22, 5.6, 0.22),
            Quat::IDENTITY,
        );
    }
    put(
        commands,
        &kit.cuboid,
        &kit.silhouette,
        station + Vec3::new(0.0, 10.6, 0.0),
        Vec3::new(12.0, 0.5, 8.6),
        Quat::IDENTITY,
    );
    put(
        commands,
        &kit.cuboid,
        &kit.glow[3],
        station + Vec3::new(0.0, 10.25, 4.35),
        Vec3::new(12.0, 0.28, 0.15),
        Quat::IDENTITY,
    );

    // trem de 3 carrinhos com luz percorrendo a curva sem parar
    let track = CoasterTrack { frames };
    for cart in 0..3 {
        let offset = -(cart as f32) * 0.011;
        let (pos, quat, up) = track.sample(offset);
        commands
            .spawn((
                SceneryAnim::Cart { offset },
                Transform::from_translation(pos + up * 0.52).with_rotation(quat),
                Visibility::default(),
            ))
            .with_children(|p| {
                // corpo + focinho + faixa de luz lateral
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.cart_body[cart].clone()),
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .with_scale(Vec3::new(1.5, 0.55, 2.3)),
                ));
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.cart_body[cart].clone()),
                    Transform::from_xyz(0.0, -0.06, 1.32)
                        .with_scale(Vec3::new(1.15, 0.38, 0.55)),
                ));
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.glow[1].clone()),
                    Transform::from_xyz(0.0, -0.20, 0.0)
                        .with_scale(Vec3::new(1.58, 0.15, 2.05)),
                ));
                // bancos + capacetes luminosos dos passageiros
                for dz in [-0.48, 0.42] {
                    p.spawn((
                        Mesh3d(kit.cuboid.clone()),
                        MeshMaterial3d(kit.dark.clone()),
                        Transform::from_xyz(0.0, 0.42, dz)
                            .with_scale(Vec3::new(1.25, 0.5, 0.45)),
                    ));
                    for dx in [-0.34, 0.34] {
                        p.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.glow[(cart + 2) % 5].clone()),
                            Transform::from_xyz(dx, 0.86, dz)
                                .with_scale(Vec3::splat(0.25)),
                        ));
                    }
                }
                // farol dourado
                p.spawn((
                    Mesh3d(kit.sphere.clone()),
                    MeshMaterial3d(kit.glow[3].clone()),
                    Transform::from_xyz(0.0, 0.02, 1.66)
                        .with_scale(Vec3::splat(0.22)),
                ));
            });
    }
    track
}

// ---------- 6. torres/espirais sci-fi ao fundo ----------

fn spawn_towers(commands: &mut Commands, kit: &Kit) {
    // (x, z, altura, raio da base) — silhuetas atrás do parque
    let towers: [(f32, f32, f32, f32); 5] = [
        (-106.0, -106.0, 52.0, 5.2),
        (-88.0, -128.0, 40.0, 4.2),
        (96.0, -112.0, 48.0, 5.0),
        (114.0, -88.0, 36.0, 4.0),
        (68.0, -138.0, 58.0, 5.6),
    ];
    for (idx, (x, z, h, r)) in towers.into_iter().enumerate() {
        let glow = &kit.glow[idx % 5];
        // 3 andares afunilando
        let tiers = [(1.00f32, 0.42f32), (0.72, 0.34), (0.46, 0.24)];
        let mut y = 0.0;
        for (tier, (r_frac, h_frac)) in tiers.into_iter().enumerate() {
            let th = h * h_frac;
            put(
                commands,
                &kit.cylinder,
                &kit.silhouette,
                Vec3::new(x, y + th * 0.5, z),
                Vec3::new(r * r_frac, th, r * r_frac),
                Quat::IDENTITY,
            );
            y += th;
            // anel luminoso em cada junta
            put(
                commands,
                &kit.torus_thin,
                if tier % 2 == 0 { glow } else { &kit.glow[3] },
                Vec3::new(x, y, z),
                Vec3::splat(r * r_frac * 1.06),
                Quat::from_rotation_x(PI / 2.0),
            );
        }
        // faixa LED vertical na face voltada para a pista
        put(
            commands,
            &kit.cuboid,
            glow,
            Vec3::new(x, h * 0.42, z + r * 0.86),
            Vec3::new(0.35, h * 0.80, 0.18),
            Quat::IDENTITY,
        );
        // antena + orbe no topo
        put(
            commands,
            &kit.cylinder,
            &kit.dark,
            Vec3::new(x, h + 2.6, z),
            Vec3::new(0.14, 5.2, 0.14),
            Quat::IDENTITY,
        );
        put(
            commands,
            &kit.sphere,
            glow,
            Vec3::new(x, h + 1.3, z),
            Vec3::splat(1.15),
            Quat::IDENTITY,
        );
        put(
            commands,
            &kit.sphere,
            &kit.glow[3],
            Vec3::new(x, h + 5.4, z),
            Vec3::splat(0.42),
            Quat::IDENTITY,
        );
    }
}

// ---------- 7. lanternas/drones sobre a pista ----------

fn spawn_lanterns(commands: &mut Commands, kit: &Kit) {
    for i in 0..40u32 {
        let center = Vec3::new(
            -30.0 + 60.0 * hash01(i * 3 + 101),
            10.5 + 6.0 * hash01(i * 3 + 102),
            -18.0 + 42.0 * hash01(i * 3 + 103),
        );
        let anim = SceneryAnim::Lantern {
            center,
            radius: 1.6 + 2.6 * hash01(i * 5 + 7),
            speed: 0.05 + 0.09 * hash01(i * 5 + 8),
            phase: i as f32 * 2.399, // ângulo áureo: distribui as fases
        };
        let glow = &kit.glow[(i as usize) % 5];
        commands
            .spawn((
                anim,
                Transform::from_translation(center),
                Visibility::default(),
            ))
            .with_children(|p| {
                if i % 4 == 3 {
                    // drone: núcleo ciano + aro escuro inclinado
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(kit.glow[1].clone()),
                        Transform::default().with_scale(Vec3::splat(0.30)),
                    ));
                    p.spawn((
                        Mesh3d(kit.torus_thin.clone()),
                        MeshMaterial3d(kit.dark.clone()),
                        Transform::default()
                            .with_rotation(Quat::from_rotation_x(PI / 2.0 - 0.35))
                            .with_scale(Vec3::splat(0.62)),
                    ));
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(kit.glow[3].clone()),
                        Transform::from_xyz(0.0, -0.34, 0.0)
                            .with_scale(Vec3::splat(0.13)),
                    ));
                } else {
                    // lanterna: esfera alongada + tampinha escura
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(glow.clone()),
                        Transform::default().with_scale(Vec3::new(0.30, 0.40, 0.30)),
                    ));
                    p.spawn((
                        Mesh3d(kit.cylinder.clone()),
                        MeshMaterial3d(kit.dark.clone()),
                        Transform::from_xyz(0.0, 0.42, 0.0)
                            .with_scale(Vec3::new(0.16, 0.14, 0.16)),
                    ));
                }
            });
    }
}

// ---------- 8. portais luminosos nas entradas laterais ----------

fn spawn_portals(commands: &mut Commands, kit: &Kit) {
    for side in [-1.0f32, 1.0] {
        for (pi, cz) in [12.0f32, -18.0].into_iter().enumerate() {
            let x = side * 38.5;
            let glow = &kit.glow[(pi * 2 + if side > 0.0 { 1 } else { 0 }) % 5];
            // pilares
            for dz in [-5.0f32, 5.0] {
                put(
                    commands,
                    &kit.cylinder,
                    &kit.silhouette,
                    Vec3::new(x, 4.5, cz + dz),
                    Vec3::new(0.55, 9.0, 0.55),
                    Quat::IDENTITY,
                );
                // faixa LED vertical voltada para a pista
                put(
                    commands,
                    &kit.cuboid,
                    glow,
                    Vec3::new(x - side * 0.58, 4.5, cz + dz),
                    Vec3::new(0.14, 8.4, 0.30),
                    Quat::IDENTITY,
                );
                // orbe no topo do pilar
                put(
                    commands,
                    &kit.sphere,
                    &kit.glow[3],
                    Vec3::new(x, 9.45, cz + dz),
                    Vec3::splat(0.52),
                    Quat::IDENTITY,
                );
            }
            // verga sobre o vão
            put(
                commands,
                &kit.cuboid,
                &kit.silhouette,
                Vec3::new(x, 9.3, cz),
                Vec3::new(0.9, 0.9, 11.4),
                Quat::IDENTITY,
            );
            put(
                commands,
                &kit.cuboid,
                glow,
                Vec3::new(x - side * 0.48, 9.3, cz),
                Vec3::new(0.14, 0.30, 11.4),
                Quat::IDENTITY,
            );
            // arco de LED (torus no plano YZ; a metade de baixo fica
            // enterrada sob o chão, sobrando o arco sobre a entrada)
            put(
                commands,
                &kit.torus,
                glow,
                Vec3::new(x, 4.6, cz),
                Vec3::splat(5.0),
                Quat::from_rotation_y(PI / 2.0),
            );
            // cristal decorativo no centro da verga
            put(
                commands,
                &kit.cone,
                glow,
                Vec3::new(x, 10.9, cz),
                Vec3::new(0.55, 2.3, 0.55),
                Quat::IDENTITY,
            );
            // faixa de luz no chão guiando para dentro da pista
            put(
                commands,
                &kit.cuboid,
                &kit.runway,
                Vec3::new(side * 33.0, 0.10, cz),
                Vec3::new(7.5, 0.05, 2.6),
                Quat::IDENTITY,
            );
        }
    }
}

// ================= animação ambiente (tempo de parede) =================

fn animate_scenery(
    time: Res<Time>,
    track: Res<CoasterTrack>,
    mut q: Query<(&SceneryAnim, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for (anim, mut tr) in &mut q {
        match *anim {
            SceneryAnim::Planet => {
                tr.rotation = Quat::from_rotation_z(0.18) * Quat::from_rotation_y(t * 0.010);
            }
            SceneryAnim::PlanetRing => {
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    1.14 + (t * 0.05).sin() * 0.018,
                    0.0,
                    0.34 + (t * 0.04).cos() * 0.014,
                );
            }
            SceneryAnim::Moon {
                radius,
                speed,
                phase,
                tilt,
            } => {
                let a = phase + t * speed;
                tr.translation = PLANET_POS
                    + Vec3::new(
                        a.cos() * radius,
                        a.sin() * radius * tilt * 0.45,
                        a.sin() * radius * 0.38,
                    );
            }
            SceneryAnim::Nebula { base, phase } => {
                tr.translation.x = base.x + (t * 0.030 + phase).sin() * 4.0;
                tr.translation.y = base.y + (t * 0.021 + phase * 1.3).cos() * 1.6;
            }
            SceneryAnim::AuroraSeg { base, phase, tilt } => {
                tr.translation = base
                    + Vec3::new(
                        (t * 0.12 + phase).sin() * 1.6,
                        (t * 0.35 + phase).sin() * 1.3,
                        (t * 0.09 + phase).cos() * 1.2,
                    );
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    0.0,
                    (t * 0.10 + phase).sin() * 0.10,
                    tilt + (t * 0.30 + phase).sin() * 0.07,
                );
            }
            SceneryAnim::Island { base, phase, amp } => {
                tr.translation.y = base.y + (t * 0.28 + phase).sin() * amp;
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    (t * 0.17 + phase).sin() * 0.020,
                    (t * 0.11 + phase).sin() * 0.18,
                    (t * 0.19 + phase * 1.4).cos() * 0.020,
                );
            }
            SceneryAnim::Lantern {
                center,
                radius,
                speed,
                phase,
            } => {
                let a = phase + t * speed;
                tr.translation = center
                    + Vec3::new(
                        a.cos() * radius,
                        (t * 0.65 + phase * 2.0).sin() * 0.65,
                        a.sin() * radius * 0.72,
                    );
                tr.rotation = Quat::from_rotation_y(t * 0.7 + phase);
            }
            SceneryAnim::Cart { offset } => {
                // volta completa em ~26 s, contínua e sem relação com
                // o beat: é atração de parque, não cue de luz
                let (pos, quat, up) = track.sample(t / 26.0 + offset);
                tr.translation = pos + up * 0.52;
                tr.rotation = quat;
            }
        }
    }
}

/// Pulsação suave e lenta dos materiais emissivos compartilhados
/// (respiração da flora/lanternas/aurora — ambiente, não beat).
fn pulse_scenery_materials(
    time: Res<Time>,
    pulses: Res<PulseMats>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    for p in &pulses.0 {
        let k = 1.0 + p.amp * (t * p.speed + p.phase).sin();
        if let Some(mut m) = materials.get_mut(&p.mat) {
            m.emissive = LinearRgba::new(p.base[0] * k, p.base[1] * k, p.base[2] * k, 1.0);
        }
    }
}
