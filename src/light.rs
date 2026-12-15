//! Light Engine + Visual Engine + Camera Director — Fase 3
//! (Reactive Festival).
//!
//! Princípio central: TODA cue de luz é agendada no grid musical
//! (`Music::beat_total`, beats acumulados ressincronizados com o
//! VirtualDJ), nunca em tempo de parede solto. É isso que faz a luz
//! parecer sincronizada: cor troca no beat/compasso/frase, chase anda
//! em subdivisões do beat, blinders pousam no kick, strobe só em
//! subdivisão e com cooldown.
//!
//! A estrutura do palco continua RÍGIDA (feedback do Gabriel): só
//! brilho/cor de LED, feixes, lasers, telão, partículas e pessoas
//! reagem. Câmera corta entre ângulos com transição suave, sem zoom
//! pulsante no beat.
//!
//! Teclas: 1-4 presets de gênero, C câmera auto/manual, V próximo
//! ângulo (manual).
//!
//! Fase 5 — luz volumétrica SEM shader customizado (decisão de risco:
//! WESL/WebGL2 do Bevy 0.20 sem poder compilar aqui; o caminho abaixo
//! entrega o mesmo visual com primitivas do StandardMaterial):
//! - feixe = 3 cones aditivos concêntricos (halo/meio/núcleo), mesh
//!   própria sem cap (o Cone primitivo fecharia a base com um disco
//!   brilhante) e UV axial: gradiente procedural = queda de
//!   intensidade ao longo do comprimento + estrias longitudinais
//!   (breakup tipo gobo/haze). As camadas somadas (AlphaMode::Add)
//!   criam o falloff de borda/silhueta que um cone único translúcido
//!   não tem: centro quente, borda dissolvendo.
//! - haze dentro do cone: motes (poeirinhas aditivas) derivando ao
//!   longo do feixe + 3 camadas horizontais de névoa sobre a pista.
//! - hotspot onde o feixe bate (plano aditivo com textura de gobo
//!   projetado, elipse alongada pela incidência) + streak de reflexo
//!   no chão da pista (fake de piso brilhante/molhado).
//! - laser = núcleo fino + cone de glow/dispersão + ponto de impacto.
//! - blinder = lâmpada + halo aditivo, envelope com queda rápida;
//!   wash com pools de cor no chão e joelho suave de intensidade.
//! Os cones originais de main.rs são escondidos e substituídos pelos
//! volumétricos como filhos do mesmo BeamPivot (rotação/cues intactos).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

use crate::music::Music;
use crate::pyramid::{ModeState, VisualMode};
use crate::{BeamPivot, BlinderMat, LedPulseMat, ScreenMat, WashLight};

// ================= presets de gênero =================
struct Preset {
    name: &'static str,
    /// Paleta em sRGB; roda a cada frase (4 compassos).
    palette: [[f32; 3]; 4],
    /// Subdivisões do chase por beat.
    chase_subdiv: f32,
    laser_k: f32,
    strobe_k: f32,
    beam_rate: f32,
}

const PRESETS: [Preset; 4] = [
    Preset {
        name: "Big Room",
        palette: [
            [1.0, 0.16, 0.62],
            [0.05, 0.80, 1.0],
            [0.55, 0.25, 1.0],
            [1.0, 0.72, 0.18],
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

// ================= estado do show =================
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
    /// Paleta atual suavizada (transição de ~1 beat ao trocar).
    palette: [[f32; 3]; 4],
    smooth_energy: f32,
    drop_until_beat: f32,
    strobe_until_beat: f32,
    strobe_cooldown_until: f32,
    fx_cooldown_until: f32,
    firework_cooldown_until: f32,
    co2_until_beat: f32,
    co2_cooldown_until_beat: f32,
    last_bar: i64,
    pending_confetti: bool,
    pending_fireworks: bool,
    rng: u64,
    // câmera
    cam_auto: bool,
    cam_shot: usize,
    cam_from_pos: Vec3,
    cam_from_look: Vec3,
    cam_trans: f32,
    cam_since_beat: f32,
    screen_timer: f32,
}

impl Default for LightShow {
    fn default() -> Self {
        Self {
            preset: 0,
            palette: PRESETS[0].palette,
            smooth_energy: 0.0,
            drop_until_beat: -100.0,
            strobe_until_beat: -100.0,
            strobe_cooldown_until: 0.0,
            fx_cooldown_until: 0.0,
            firework_cooldown_until: 0.0,
            co2_until_beat: -100.0,
            co2_cooldown_until_beat: -100.0,
            last_bar: -1,
            pending_confetti: false,
            pending_fireworks: false,
            rng: 0x1EAF_2026_1214,
            cam_auto: true,
            cam_shot: 0,
            cam_from_pos: SHOTS[0].0,
            cam_from_look: SHOTS[0].1,
            cam_trans: 1.0,
            cam_since_beat: 0.0,
            screen_timer: 0.0,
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

// ================= helpers de cor =================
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

fn lerp_emissive(cur: LinearRgba, target: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::new(
        cur.red + (target.red - cur.red) * t,
        cur.green + (target.green - cur.green) * t,
        cur.blue + (target.blue - cur.blue) * t,
        1.0,
    )
}

/// Envelope do kick: 1.0 pousando no beat, decai dentro do beat.
fn kick_env(music: &Music) -> f32 {
    if music.playing {
        // ataque instantaneo no beat projetado, decaimento rapido
        (-music.beat_phase * 5.5).exp()
    } else {
        0.0
    }
}

// ================= componentes novos =================
// ================= Fase 5: parâmetros ajustáveis =================
/// Geometria dos feixes por fileira (raio, comprimento) — espelha a
/// tabela de main.rs (beam_rows). INTEGRAÇÃO: ideal exportar de lá.
const BEAM_GEOM: [(f32, f32); 3] = [(2.5, 58.0), (2.1, 52.0), (1.9, 46.0)];
/// Alfa base das 3 camadas do cone (halo, meio, núcleo).
const BEAM_LAYER_ALPHA: [f32; 3] = [0.085, 0.15, 0.30];
/// Raio relativo das camadas (fração do raio do feixe).
const BEAM_LAYER_RADIUS: [f32; 3] = [1.0, 0.62, 0.34];
/// Brilho emissivo das camadas por unidade de intensidade do feixe.
const BEAM_EMISSIVE_K: f32 = 2.0;
/// Poeirinhas de haze por feixe.
const HAZE_MOTES_PER_BEAM: usize = 12;
/// Alfa do hotspot projetado / do streak de reflexo no chão.
const SPOT_ALPHA: f32 = 0.30;
const STREAK_ALPHA: f32 = 0.13;
/// Laser: raio do núcleo / do glow de dispersão.
const LASER_CORE_RADIUS: f32 = 0.08;
const LASER_GLOW_RADIUS: f32 = 0.34;

#[derive(Component)]
struct LaserPivot {
    idx: usize,
    mat: Handle<StandardMaterial>,
    glow_mat: Handle<StandardMaterial>,
    lens_mat: Handle<StandardMaterial>,
}

/// Feixe volumétrico (filho do BeamPivot de main.rs): materiais das
/// 3 camadas do cone, do haze e da lente, atualizados por frame.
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
/// Hotspot (kind 0) e streak de reflexo (kind 1) de um feixe.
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
/// Poeirinha de haze dentro do cone (coords locais do feixe:
/// y negativo = ao longo do feixe, a partir da fonte).
#[derive(Component)]
struct HazeMote {
    dist: f32,
    len: f32,
    radius: f32,
    ang: f32,
    rad_frac: f32,
    phase: f32,
    speed: f32,
}
/// Camada horizontal de névoa sobre a pista.
#[derive(Component)]
struct HazeLayer {
    idx: usize,
    mat: Handle<StandardMaterial>,
    base_x: f32,
}
/// Pool de wash colorido refletido no chão.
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
    /// 0 = confete, 1 = faísca de fogos
    kind: u8,
}

pub struct LightPlugin;

impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightShow>()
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


// ================= Fase 5: texturas procedurais =================
fn hash01(n: f32) -> f32 {
    let x = (n * 127.1).sin() * 43758.547;
    x - x.floor()
}
fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Ruído de valor 2D determinístico (para a névoa).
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

/// Textura radial branca: RGB=255, alfa = perfil. No UV polar do Cone
/// (centro=ponta/fonte, borda=base) o raio da textura é a posição ao
/// longo do feixe; num plano, é o raio do hotspot/halo.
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

/// Textura axial do feixe: u = volta no cone, v = posição ao longo
/// (linha 0 = fonte). Quente na fonte, queda exponencial, some antes
/// da base (sem fim duro) + estrias longitudinais suaves (breakup de
/// gobo / lanes de haze). `variant` muda as estrias.
fn beam_texture(variant: usize) -> Image {
    let v = variant as f32;
    axial_image(move |u, t| {
        let axial = (-1.85 * t).exp() + 0.35 * (-9.0 * t).exp();
        let end = 1.0 - smooth01(0.68, 1.0, t);
        let streak = 1.0
            + smooth01(0.03, 0.20, t)
                * 0.20
                * (u * PI * 2.0 * (9.0 + v * 2.0) + t * 14.0 + v * 2.1).sin();
        axial * end * streak
    })
}
/// Laser: quase sem queda axial (feixe colimado), corte suave no fim.
fn laser_texture() -> Image {
    axial_image(|u, t| {
        (-0.50 * t).exp()
            * (1.0 - smooth01(0.82, 1.0, t))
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

/// Cone de feixe sem cap: fonte na origem, abre até `radius` em
/// y=-len. Anéis mais densos perto da fonte (onde o gradiente é
/// mais íngreme); uv.y = posição ao longo do feixe.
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

/// Gobo projetado no chão/multidão: núcleo quente + anéis/setores.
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
/// Halo suave (lente/blinder) e pool de wash.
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
/// Névoa: fbm de ruído de valor com borda dissolvendo.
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
            let a = ((n - 0.28) * 1.7).clamp(0.0, 1.0) * edge;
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

/// Material aditivo com textura de perfil: a contribuição final é
/// emissive × alfa_textura × alfa_base (Add pré-multiplica no shader
/// do Bevy), então intensidade se controla nos dois.
fn additive_mat(tex: Handle<Image>, alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, alpha),
        base_color_texture: Some(tex.clone()),
        emissive: LinearRgba::new(0.0, 0.0, 0.0, 1.0),
        emissive_texture: Some(tex),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Aditivo sem textura (lente/motes: UV de esfera distorceria).
fn additive_plain(alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, alpha),
        emissive: LinearRgba::new(0.0, 0.0, 0.0, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Aplica cor/intensidade a um material aditivo com suavização.
fn set_additive(
    materials: &mut Assets<StandardMaterial>,
    handle: &Handle<StandardMaterial>,
    c: [f32; 3],
    emissive_k: f32,
    alpha: f32,
    lerp_k: f32,
) {
    if let Some(mut m) = materials.get_mut(handle) {
        m.emissive = lerp_emissive(m.emissive, emissive(c, emissive_k), lerp_k);
        let cur_a = m.base_color.alpha();
        m.base_color = Color::srgba(0.0, 0.0, 0.0, cur_a + (alpha - cur_a) * lerp_k);
    }
}

// ================= rig: lasers, CO2, partículas =================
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

    // lasers: 12 no truss — núcleo fino colimado + cone de glow/
    // dispersão + lente brilhante na fonte (bloom faz o halo)
    for i in 0..12 {
        let x = -22.0 + i as f32 * (44.0 / 11.0);
        let mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
        let glow_mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
        let lens_mat = materials.add(additive_plain(0.0));
        let len = 66.0;
        commands
            .spawn((
                LaserPivot {
                    idx: i,
                    mat: mat.clone(),
                    glow_mat: glow_mat.clone(),
                    lens_mat: lens_mat.clone(),
                },
                Transform::from_xyz(x, 26.6, stage_z + 1.8),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(beam_cone_mesh(LASER_GLOW_RADIUS, len))),
                    MeshMaterial3d(glow_mat),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(meshes.add(beam_cone_mesh(LASER_CORE_RADIUS, len))),
                    MeshMaterial3d(mat),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.22).mesh().uv(10, 8))),
                    MeshMaterial3d(lens_mat),
                    Transform::default(),
                ));
            });
        // ponto de impacto do laser na multidão/chão
        let spot_mat = materials.add(additive_mat(gobo_tex.clone(), 0.0));
        commands.spawn((
            LaserSpot {
                idx: i,
                mat: spot_mat.clone(),
            },
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(spot_mat),
            Transform::from_xyz(x, 1.7, 0.0).with_scale(Vec3::new(1.7, 1.0, 1.7)),
            Visibility::Hidden,
        ));
    }

    // hotspot + streak de reflexo de cada moving head (26)
    for i in 0..26 {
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

    // névoa ambiente: 3 camadas horizontais sobre a pista, derivando
    // devagar — é o "ar" que os feixes atravessam
    for (i, (y, w, d)) in [(5.5f32, 84.0f32, 58.0f32), (9.5, 96.0, 66.0), (14.0, 110.0, 76.0)]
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

    // pools de wash refletidos no chão da pista (fake de piso
    // brilhante): 2 elipses suaves tingidas pela paleta
    for (i, x) in [-15.0f32, 15.0].into_iter().enumerate() {
        let mat = materials.add(additive_mat(pool_tex.clone(), 0.0));
        commands.spawn((
            WashPool {
                idx: i,
                mat: mat.clone(),
            },
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(x, 0.085, -4.0).with_scale(Vec3::new(48.0, 1.0, 34.0)),
            Visibility::default(),
        ));
    }

    // jatos de CO2 na frente do palco
    for (i, x) in [-20.0f32, -10.0, 10.0, 20.0].into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.96, 1.0, 0.0),
            emissive: LinearRgba::new(0.55, 0.62, 0.75, 1.0),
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
            // cone invertido: base larga pra cima, como nuvem do jato
            Transform::from_xyz(x, 2.6, stage_z + 9.0)
                .with_rotation(Quat::from_rotation_x(PI))
                .with_scale(Vec3::new(1.0, 0.01, 1.0)),
            Visibility::Hidden,
        ));
    }

    // pool de partículas: confete + faíscas de fogos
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
                emissive: emissive(*c, 0.55),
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
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: emissive(*c, 3.2),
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


// ================= Fase 5: anexa volumetria aos pivôs =================
/// Roda no Update até encontrar os BeamPivot/BlinderMat de main.rs
/// (ordem de Startup não é garantida): esconde o cone translúcido
/// original e anexa, como filhos do mesmo pivô, os 3 cones aditivos
/// em camadas + lente + motes de haze. Rotação/cues não mudam.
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
    let mote_mesh = meshes.add(Sphere::new(0.09).mesh().uv(6, 4));
    let lens_mesh = meshes.add(Sphere::new(0.34).mesh().uv(12, 9));
    let halo_plane = meshes.add(Cuboid::new(3.4, 3.4, 0.02));

    for (entity, beam, children) in &beams {
        if let Some(children) = children {
            for child in children.iter() {
                commands.entity(child).insert(Visibility::Hidden);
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
        let layer_meshes: Vec<Handle<Mesh>> = BEAM_LAYER_RADIUS
            .iter()
            .map(|f| meshes.add(beam_cone_mesh(radius * f, len)))
            .collect();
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
                // lente quente na fonte
                v.spawn((
                    Mesh3d(lens_mesh.clone()),
                    MeshMaterial3d(lens_mat.clone()),
                    Transform::default(),
                ));
                // poeirinhas de haze dentro do cone
                for m in 0..HAZE_MOTES_PER_BEAM {
                    let seed = idx as f32 * 31.7 + m as f32 * 7.13;
                    let dist = 3.0 + hash01(seed) * (len * 0.82);
                    v.spawn((
                        HazeMote {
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

    // halo aditivo cruzado em cada lâmpada blinder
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

/// Motes derivam devagar ao longo do feixe (fluxo da névoa) com
/// balanço lateral; somem perto da fonte e da ponta via escala.
fn haze_motes(time: Res<Time>, mut motes: Query<(&HazeMote, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (mote, mut tr) in &mut motes {
        let travel = (mote.dist + t * mote.speed * 1.4) % (mote.len * 0.88);
        let dist = 2.0 + travel;
        let cone_r = mote.radius * (dist / mote.len);
        let ang = mote.ang + t * 0.05 * mote.speed;
        let sway = (t * 0.6 + mote.phase).sin() * 0.18;
        tr.translation = Vec3::new(
            ang.cos() * cone_r * mote.rad_frac + sway,
            -dist,
            ang.sin() * cone_r * mote.rad_frac,
        );
        let fade = smooth01(2.0, 7.0, dist)
            * (1.0 - smooth01(mote.len * 0.62, mote.len * 0.90, dist));
        let s = (0.7 + mote.rad_frac) * fade.max(0.001);
        tr.scale = Vec3::splat(s);
    }
}

// ================= diretor: teclas, paleta, gatilhos =================
fn light_director(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut music: ResMut<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    show.smooth_energy += (energy - show.smooth_energy) * (dt * 2.0).min(1.0);

    // presets por tecla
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
    }
    if keys.just_pressed(KeyCode::KeyV) && !show.cam_auto {
        show.cam_shot = (show.cam_shot + 1) % SHOTS.len();
        show.cam_trans = 0.0;
        show.cam_since_beat = music.beat_total;
    }

    // paleta roda a cada frase (4 compassos), transição suave ~1 beat
    let phrase = (music.bar() / 4).rem_euclid(4) as usize;
    let preset = &PRESETS[show.preset];
    let k = (dt * 2.2).min(1.0);
    for i in 0..4 {
        let target = preset.palette[(i + phrase) % 4];
        show.palette[i] = mix(show.palette[i], target, k);
    }

    // ---- gatilhos de drop / frase ----
    let bar = music.bar();
    let new_bar = bar != show.last_bar;
    if music.drop_edge {
        // show de drop dura 4 compassos a partir do impacto
        show.drop_until_beat = music.beat_total + 16.0;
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
        // strobe curto no impacto, com cooldown longo (controlado)
        if now > show.strobe_cooldown_until {
            show.strobe_until_beat = music.beat_total + 4.0;
            show.strobe_cooldown_until = now + 12.0;
        }
        // corte de câmera pro drop
        if show.cam_auto {
            show.cam_shot = if phrase % 2 == 0 { 0 } else { 5 };
            show.cam_trans = 0.0;
            show.cam_since_beat = music.beat_total;
        }
    }
    // CO2 também em downbeat de frase com energia alta (sem abusar)
    if new_bar
        && bar.rem_euclid(4) == 0
        && energy > 0.82
        && music.beat_total > show.co2_cooldown_until_beat
        && music.playing
    {
        show.co2_until_beat = music.beat_total + 1.5;
        show.co2_cooldown_until_beat = music.beat_total + 32.0;
    }
    show.last_bar = bar;

    // HUD: modo visual + preset + câmera (Fase 7: tecla 5/P alterna)
    let pyr = mode.mode == VisualMode::Pyramid;
    let extra = format!(
        "{} · {} · câmera {}: {}",
        if pyr { "modo Pirâmide (5/P volta)" } else { "modo Festival (5/P pirâmide)" },
        PRESETS[show.preset].name,
        if show.cam_auto { "auto" } else { "manual" },
        if pyr { PYR_SHOT_NAMES[show.cam_shot] } else { SHOT_NAMES[show.cam_shot] }
    );
    if music.hud_extra != extra {
        music.hud_extra = extra;
    }
}

// ================= feixes + lasers =================
fn beams_and_lasers(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    mode: Res<ModeState>,
    mut beams: Query<
        (&BeamPivot, &mut Transform),
        (Without<LaserPivot>, Without<BeamSpot>, Without<LaserSpot>),
    >,
    mut lasers: Query<
        (&LaserPivot, &mut Transform),
        (Without<BeamPivot>, Without<BeamSpot>, Without<LaserSpot>),
    >,
    vol_beams: Query<&VolBeam>,
    mut spots: Query<(&BeamSpot, &mut Transform, &mut Visibility), Without<LaserSpot>>,
    mut laser_spots: Query<(&LaserSpot, &mut Transform, &mut Visibility), Without<BeamSpot>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let mt = music.beat_total; // tempo musical (beats)
    let st = show_state(&music, &show);
    let energy = show.smooth_energy;
    let preset = &PRESETS[show.preset];
    let kick = kick_env(&music);
    let rig_k = if mode.mode == VisualMode::Pyramid { 0.0 } else { 1.0 };

    // parâmetros por estado: (taxa do balanço em ciclos/beat, amplitude,
    // inclinação, intensidade)
    let (rate, amp, tilt, beam_k) = match st {
        Show::Idle => (0.06, 0.22, 0.38, 0.30),
        Show::Low | Show::Breakdown => (0.125, 0.30, 0.34, 0.42),
        Show::Groove => (0.25, 0.46, 0.55, 0.85),
        Show::Buildup => (
            0.25 + energy * 0.55,
            0.34 + energy * 0.30,
            0.48 + energy * 0.34,
            0.75 + energy * 0.75,
        ),
        Show::High => (0.50, 0.56, 0.62, 1.20),
        Show::Drop => (0.50, 0.68, 0.66, 1.45),
    };
    let rate = rate * preset.beam_rate;
    // no drop o padrão espelha a cada compasso (cue de frase)
    let flip = if st == Show::Drop && music.bar().rem_euclid(2) == 1 {
        -1.0
    } else {
        1.0
    };
    let color_k = (dt * 11.0).min(1.0); // cor assenta rápido após o beat
    // estado por feixe p/ aplicar na volumetria/hotspots:
    // (cor, intensidade, posição da fonte, direção, fileira)
    let mut beam_state: [([f32; 3], f32, Vec3, Vec3, u8); 26] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y, 0); 26];

    for (beam, mut tr) in &mut beams {
        // pares espelhados cruzando (X), fase por posicao; cada
        // fileira tem papel: truss varre a pista, torres cruzam alto,
        // chao aponta pra cima como leque atras da multidao.
        let (side, local) = match beam.row {
            0 => (
                if beam.idx < 6 { -1.0 } else { 1.0 },
                (beam.idx % 6) as f32,
            ),
            1 => (
                if beam.idx < 15 { -1.0 } else { 1.0 },
                (beam.idx % 3) as f32,
            ),
            _ => (
                if beam.idx < 22 { -1.0 } else { 1.0 },
                (beam.idx % 4) as f32,
            ),
        };
        let row_phase = beam.row as f32 * 1.7;
        let sweep =
            (mt * PI * rate * 2.0 + local * 0.62 + row_phase).sin() * amp * flip;
        let sway_x = match beam.row {
            // chao: cone invertido pra cima (tilt negativo), leque
            2 => -0.42 - energy * 0.35 + (mt * PI * rate + local * 1.1).sin() * 0.10,
            1 => tilt * 0.72 + (mt * PI * rate + local * 1.3).sin() * 0.10,
            _ => tilt + (mt * PI * rate + local * 1.3).sin() * 0.13,
        };
        let idle = (t * 0.30 + beam.phase).sin() * 0.03;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, sway_x, 0.0, side * sweep + idle);

        // cor troca no grid: beat (drop/high), compasso (groove),
        // frase (breakdown) — nunca ciclo livre dessincronizado
        let ci = match st {
            Show::Drop | Show::High => (music.beat_in_bar() as usize + beam.idx) % 4,
            Show::Groove | Show::Buildup => (music.bar().rem_euclid(4) as usize + beam.idx) % 4,
            _ => ((music.bar() / 4).rem_euclid(4) as usize + beam.idx) % 4,
        };
        let c = show.palette[ci];
        let k = beam_k * rig_k * (0.75 + 0.55 * kick);
        if beam.idx < 26 {
            beam_state[beam.idx] = (
                c,
                k,
                tr.translation,
                tr.rotation * Vec3::NEG_Y,
                beam.row,
            );
        }
    }

    // ---- volumetria: 3 camadas aditivas + lente + haze ----
    for vol in &vol_beams {
        let (c, k, _, _, _) = beam_state[vol.idx.min(25)];
        let kn = (k / 1.6).clamp(0.0, 1.0);
        for layer in 0..3 {
            set_additive(
                &mut materials,
                &vol.layer_mats[layer],
                c,
                BEAM_EMISSIVE_K * k,
                BEAM_LAYER_ALPHA[layer] * (0.40 + 0.60 * kn),
                color_k,
            );
        }
        // lente: mistura com branco quente, bloom faz o halo
        set_additive(
            &mut materials,
            &vol.lens_mat,
            mix(c, [1.0, 0.97, 0.92], 0.55),
            1.2 + 2.6 * k,
            0.90,
            color_k,
        );
        set_additive(
            &mut materials,
            &vol.haze_mat,
            c,
            0.9 * k,
            0.16 * (0.40 + 0.60 * kn),
            color_k,
        );
    }

    // ---- hotspot projetado + streak de reflexo no chão ----
    for (spot, mut tr, mut vis) in &mut spots {
        let (c, k, pos, dir, row) = beam_state[spot.idx.min(25)];
        let kn = (k / 1.6).clamp(0.0, 1.0);
        if spot.kind == 1 && row == 2 {
            *vis = Visibility::Hidden; // feixe de chão: sem streak
            continue;
        }
        // interseção do eixo do feixe com o plano do alvo
        let target_y = if spot.kind == 0 { 0.95 } else { 0.075 };
        let (hit, dist, elong) = if dir.y < -0.08 {
            let d = (target_y - pos.y) / dir.y;
            (
                pos + dir * d,
                d,
                (1.0 / (-dir.y)).clamp(1.0, 2.6),
            )
        } else {
            // feixe pra cima (fileira do chão): pool na base da fixture
            (Vec3::new(pos.x, target_y, pos.z), 14.0, 1.0)
        };
        // some suave fora da pista em vez de pop
        let edge = smooth01(40.0, 33.0, hit.x.abs())
            * smooth01(34.0, 27.0, hit.z.abs());
        let dist_f = (26.0 / dist.max(1.0)).clamp(0.35, 1.15);
        let (radius, _) = BEAM_GEOM[(row as usize).min(2)];
        let spot_r = radius * (0.55 + dist * 0.045);
        if spot.kind == 0 {
            // gobo projetado: elipse alongada na direção do feixe,
            // com oscilação lenta de rotação (gobo girando)
            let azimuth = dir.x.atan2(dir.z);
            let spin = (t * 0.35 + spot.idx as f32 * 1.7).sin() * 0.6;
            tr.translation = Vec3::new(hit.x, target_y, hit.z);
            tr.rotation = Quat::from_rotation_y(azimuth + spin);
            tr.scale = Vec3::new(spot_r * 2.0, 1.0, spot_r * 2.0 * elong);
            set_additive(
                &mut materials,
                &spot.mat,
                c,
                1.6 * k * dist_f,
                SPOT_ALPHA * (0.35 + 0.65 * kn) * edge,
                color_k,
            );
        } else {
            // reflexo no piso: mancha alongada do hotspot em direção
            // ao público (+z), como piso brilhante/molhado
            let len = spot_r * 3.4;
            tr.translation = Vec3::new(hit.x, target_y, hit.z + len * 0.32);
            tr.rotation = Quat::IDENTITY;
            tr.scale = Vec3::new(spot_r * 1.5, 1.0, len);
            set_additive(
                &mut materials,
                &spot.mat,
                c,
                1.1 * k * dist_f,
                STREAK_ALPHA * (0.35 + 0.65 * kn) * edge,
                color_k,
            );
        }
        *vis = if edge > 0.01 && k > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    // lasers: leque varrendo a pista, intensidade por estado
    let (laser_rate, laser_amp, laser_k) = match st {
        Show::Idle => (0.06, 0.35, 0.10),
        Show::Low | Show::Breakdown => (0.125, 0.45, 0.16),
        Show::Groove => (0.25, 0.60, 0.55),
        Show::Buildup => (0.25 + energy * 0.5, 0.55, 0.45 + energy * 0.75),
        Show::High => (0.50, 0.70, 1.0),
        Show::Drop => (1.0, 0.78, 1.35),
    };
    let laser_k = laser_k * preset.laser_k;
    // (cor, intensidade, posição, direção) por laser p/ o impacto
    let mut laser_state: [([f32; 3], f32, Vec3, Vec3); 12] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y); 12];
    for (laser, mut tr) in &mut lasers {
        let i = laser.idx as f32;
        let yaw = (mt * PI * laser_rate * 2.0 + i * 0.55).sin() * laser_amp * flip;
        let tilt = 0.88 + (mt * PI * 0.25 + i * 0.8).sin() * 0.16;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, tilt, 0.0, yaw);
        let c = show.palette[(laser.idx + music.bar().rem_euclid(4) as usize) % 4];
        let k = laser_k * rig_k * (0.80 + 0.45 * kick);
        let kn = k.clamp(0.0, 1.2);
        // núcleo fino bem quente + glow de dispersão em volta
        set_additive(&mut materials, &laser.mat, c, 3.4 * k, 0.55 * kn, color_k);
        set_additive(
            &mut materials,
            &laser.glow_mat,
            c,
            2.0 * k,
            0.10 * kn,
            color_k,
        );
        set_additive(
            &mut materials,
            &laser.lens_mat,
            mix(c, [1.0, 1.0, 1.0], 0.4),
            1.0 + 2.2 * k,
            0.90,
            color_k,
        );
        if laser.idx < 12 {
            laser_state[laser.idx] = (c, k, tr.translation, tr.rotation * Vec3::NEG_Y);
        }
    }
    // ponto de impacto do laser (na altura da multidão)
    for (spot, mut tr, mut vis) in &mut laser_spots {
        let (c, k, pos, dir) = laser_state[spot.idx.min(11)];
        if dir.y >= -0.08 || k < 0.03 {
            *vis = Visibility::Hidden;
            continue;
        }
        let d = (1.7 - pos.y) / dir.y;
        let hit = pos + dir * d;
        let edge = smooth01(40.0, 33.0, hit.x.abs())
            * smooth01(34.0, 27.0, hit.z.abs());
        tr.translation = Vec3::new(hit.x, 1.7, hit.z);
        set_additive(
            &mut materials,
            &spot.mat,
            c,
            2.4 * k,
            0.40 * k.clamp(0.0, 1.2) * edge,
            color_k,
        );
        *vis = if edge > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

// ================= chase LED + blinders + wash =================
fn led_chase_and_blinders(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    mode: Res<ModeState>,
    leds: Query<&LedPulseMat>,
    blinders: Query<&BlinderMat>,
    halos: Query<&BlinderHalo>,
    pools: Query<&WashPool>,
    mut haze_layers: Query<(&HazeLayer, &mut Transform)>,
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
        Show::Idle => 0.35,
        Show::Low | Show::Breakdown => 0.55,
        Show::Groove => 0.95,
        Show::Buildup => 0.9 + energy * 0.7,
        Show::High => 1.25,
        Show::Drop => 1.55,
    };

    for led in &leds {
        // onda do chase: pico quando a subdivisão passa pela posição
        let pos = (mt * subdiv - led.order * 0.25).fract();
        let wave = (1.0 - pos).powi(3);
        if let Some(mut m) = materials.get_mut(&led.mat) {
            match led.kind {
                0 => {
                    // painel da torre: cor da paleta andando por compasso
                    let ci = (led.order as usize + music.bar().rem_euclid(4) as usize) % 4;
                    let c = show.palette[ci];
                    let k = (0.55 + 1.9 * wave) * chase_k + 0.5 * kick;
                    m.emissive = lerp_emissive(m.emissive, emissive(c, k), (dt * 14.0).min(1.0));
                }
                1 => {
                    // asa: textura rola em subdivisões + tinte da frase
                    m.uv_transform.translation.y =
                        (mt * subdiv * 0.25 + led.order * 0.13).fract();
                    let c = mix([1.0, 1.0, 1.0], show.palette[0], 0.35);
                    let k = (0.80 + 0.85 * wave) * chase_k;
                    m.emissive = emissive(c, 1.5 * k);
                }
                _ => {
                    // faixa da plataforma: cue de kick na cor do beat
                    let c = show.palette[music.beat_in_bar() as usize % 4];
                    let k = 0.9 + 2.6 * kick * chase_k;
                    m.emissive = emissive(c, k);
                }
            }
        }
    }

    // blinders + strobe controlado
    let strobe_on = mt < show.strobe_until_beat && music.playing;
    let strobe_wave = if strobe_on && (mt * 2.0).fract() < 0.5 {
        1.0
    } else {
        0.0
    };
    let blinder_base = match st {
        Show::Idle => 0.25,
        Show::Low | Show::Breakdown => 0.45,
        Show::Groove => 0.80,
        Show::Buildup => 0.8 + energy * 1.1,
        Show::High => 1.15,
        Show::Drop => 1.50,
    };
    // (intensidade, cor) por blinder p/ o halo acompanhar
    let mut blinder_state: [(f32, [f32; 3]); 40] = [(0.0, [1.0, 0.96, 0.90]); 40];
    for b in &blinders {
        // no drop, metade das lâmpadas alterna a cada beat
        let alt = if st == Show::Drop && (b.idx + music.beat_in_bar() as usize) % 2 == 1 {
            0.35
        } else {
            1.0
        };
        // falloff realista: ataque no kick, queda rápida (lâmpada de
        // verdade não fica acesa no nível do pico o beat inteiro)
        let mut k = blinder_base * alt * (0.32 + 1.55 * kick.powf(1.6));
        if strobe_on {
            k = if strobe_wave > 0.0 {
                3.4 * preset.strobe_k
            } else {
                0.12
            };
        }
        // branco quente; no breakdown puxa pra cor da paleta
        let c = if st == Show::Breakdown || st == Show::Low {
            mix([1.0, 0.92, 0.80], show.palette[1], 0.45)
        } else {
            [1.0, 0.96, 0.90]
        };
        if let Some(mut m) = materials.get_mut(&b.mat) {
            m.emissive = emissive(c, k);
        }
        if b.idx < 40 {
            blinder_state[b.idx] = (k, c);
        }
    }
    // halo aditivo: cresce com o pico, some no vale (sem cartoon:
    // alfa baixo, textura radial suave, bloom completa)
    for halo in &halos {
        let (k, c) = blinder_state[halo.idx.min(39)];
        set_additive(
            &mut materials,
            &halo.mat,
            c,
            0.85 * k,
            (0.16 * k).min(0.42),
            (dt * 18.0).min(1.0),
        );
    }

    // wash: cor da frase, intensidade com energia + impacto do kick
    for (w, mut light) in &mut wash {
        let c = show.palette[(w.idx + (music.bar() / 4).rem_euclid(4) as usize) % 4];
        let target = Color::srgb(c[0], c[1], c[2]);
        light.color = light.color.mix(&target, (dt * 3.0).min(1.0));
        let blinder_boost = match st {
            Show::Drop | Show::High => kick * 0.85,
            Show::Buildup => kick * 0.45,
            _ => kick * 0.20,
        };
        let strobe_boost = if strobe_on { strobe_wave * 0.9 } else { 0.0 };
        // joelho suave: energia entra com curva, sem estourar o chão
        // (o PointLight já tem falloff físico com a distância)
        let wash_k = if mode.mode == VisualMode::Pyramid { 0.16 } else { 1.0 };
        light.intensity = w.base_intensity
            * wash_k
            * (0.62 + 0.75 * energy.powf(1.3) + blinder_boost + strobe_boost);
    }

    // pools de wash no chão: reflexo colorido do piso brilhante,
    // respirando com energia + kick (sem mover geometria do palco)
    for pool in &pools {
        let c = show.palette[(pool.idx * 2 + (music.bar() / 4).rem_euclid(4) as usize) % 4];
        set_additive(
            &mut materials,
            &pool.mat,
            c,
            0.55 + 0.65 * energy + 0.35 * kick,
            0.05 + 0.07 * energy + 0.03 * kick,
            (dt * 4.0).min(1.0),
        );
    }

    // névoa ambiente: deriva lateral lenta, tingida pela paleta;
    // mais densa no breakdown (haze aparece), fina no drop
    let t = time.elapsed_secs();
    let haze_k = match st {
        Show::Breakdown | Show::Low => 1.25,
        Show::Drop | Show::High => 0.70,
        _ => 1.0,
    };
    for (layer, mut tr) in &mut haze_layers {
        tr.translation.x =
            layer.base_x + (t * 0.021 + layer.idx as f32 * 2.4).sin() * 5.0;
        let c = mix(show.palette[layer.idx % 4], [0.75, 0.82, 1.0], 0.35);
        set_additive(
            &mut materials,
            &layer.mat,
            c,
            0.35 + 0.45 * energy,
            0.045 * haze_k * (0.55 + 0.45 * energy),
            (dt * 2.5).min(1.0),
        );
    }
}

// ================= telão procedural =================
fn screen_procedural(
    time: Res<Time>,
    music: Res<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
    q: Query<&ScreenMat>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if mode.mode == VisualMode::Pyramid {
        return; // telão do festival escondido atrás da parede LED
    }
    let st = show_state(&music, &show);
    // brilho do conteúdo pulsa com o grave/kick (geometria parada)
    let k = if music.playing {
        1.30 + kick_env(&music) * (0.25 + 0.55 * music.low)
            + if st == Show::Drop { 0.30 } else { 0.0 }
    } else {
        1.02
    };
    show.screen_timer -= time.delta_secs();
    let redraw = show.screen_timer <= 0.0;
    if redraw {
        show.screen_timer = 0.05; // 20 Hz basta e poupa CPU
    }
    for s in &q {
        if let Some(mut m) = materials.get_mut(&s.mat) {
            m.emissive = LinearRgba::new(k, k, k, 1.0);
        }
        if redraw {
            if let Some(mut img) = images.get_mut(&s.image) {
                img.data = Some(draw_screen(&music, &show, st));
            }
        }
    }
}

/// Desenha o conteúdo do telão (512x256, mesmo tamanho da textura
/// original): sol synthwave que respira com o grave, grade rolando no
/// grid do beat, raios no drop, brilhos com o agudo, equalizador com
/// as bandas. Cena muda por estado; paleta segue o preset/frase.
fn draw_screen(music: &Music, show: &LightShow, st: Show) -> Vec<u8> {
    let (w, h) = (512u32, 256u32);
    let pal = show.palette;
    let mt = music.beat_total;
    let kick = kick_env(music);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    let dark = [pal[2][0] * 0.16, pal[2][1] * 0.10, pal[2][2] * 0.30];
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = 1.0 - y as f32 / h as f32; // textura inverte: 0 = topo
            // fundo em gradiente da paleta
            let mut c = if v < 0.62 {
                mix(dark, pal[0], (v / 0.62) * 0.85)
            } else {
                mix([0.03, 0.0, 0.12], [0.01, 0.0, 0.05], (v - 0.62) / 0.38)
            };
            // raios radiais no drop/high, girando no grid
            if st == Show::Drop || st == Show::High {
                let dx = (u - 0.5) * 2.0;
                let dy = v - 0.60;
                let ang = dy.atan2(dx) / PI; // -1..1
                let ray = ((ang * 9.0 + mt * 0.5).fract()).abs();
                if ray < 0.16 {
                    let a = if st == Show::Drop { 0.50 } else { 0.28 } * (0.5 + 0.5 * kick);
                    c = mix(c, pal[1], a);
                }
            }
            // sol que respira com o grave
            let sun_r = 0.27 + 0.05 * music.low + 0.035 * kick;
            let (cx, cy) = (0.5f32, 0.60f32);
            let d = ((u - cx) * 2.0).powi(2) + (v - cy).powi(2);
            if d < sun_r * sun_r {
                let slit = v > 0.62 && ((v * 44.0 + mt * 2.0) as i32 % 4 == 0);
                if !slit {
                    c = mix(pal[3], pal[0], (v / 0.92).clamp(0.0, 1.0));
                }
            }
            // grade neon rolando sincronizada ao beat
            if v >= 0.62 {
                let gy = ((v - 0.62) / 0.38).powf(1.6);
                let scroll = mt.fract();
                let hline = (gy * 14.0 - scroll).fract() < 0.14;
                let vline = ((u - 0.5) * (2.0 + gy * 10.0)).fract().abs() < 0.05;
                if hline || vline {
                    let g = 0.45 + 0.55 * music.mid;
                    c = mix(c, pal[1], g);
                }
            }
            // equalizador nas laterais inferiores (bandas low/mid/high)
            if v > 0.80 {
                let bars = 28.0;
                let bi = (u * bars).floor();
                let frac = (u * bars).fract();
                if frac > 0.18 && frac < 0.82 {
                    let band = if bi < bars * 0.36 {
                        music.low
                    } else if bi < bars * 0.72 {
                        music.mid
                    } else {
                        music.high
                    };
                    let wobble = 0.75 + 0.25 * (bi * 2.7 + mt * 3.0).sin();
                    let height = band * wobble * 0.17;
                    if v < 0.80 + height {
                        c = mix(c, pal[3], 0.85);
                    }
                }
            }
            // brilhos/estrelas com o agudo, piscando em subdivisão
            if v < 0.45 && music.high > 0.25 {
                let hash = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) % 100_000;
                let twinkle = ((mt * 2.0).floor() as u32).wrapping_mul(97);
                if hash > 99_900 - (music.high * 500.0) as u32
                    && (hash + twinkle) % 3 == 0
                {
                    c = [0.95, 0.97, 1.0];
                }
            }
            data.extend_from_slice(&[
                (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    data
}

// ================= efeitos: confete, fogos, CO2 =================
fn fx_particles(
    time: Res<Time>,
    music: Res<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
    mut particles: Query<(&mut Particle, &mut Transform, &mut Visibility)>,
    mut jets: Query<(&Co2Jet, &mut Transform, &mut Visibility), Without<Particle>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    if mode.mode == VisualMode::Pyramid {
        show.pending_confetti = false;
        show.pending_fireworks = false;
        for (mut p, _, mut vis) in &mut particles {
            p.life = 0.0;
            *vis = Visibility::Hidden;
        }
        for (_, _, mut vis) in &mut jets {
            *vis = Visibility::Hidden;
        }
        return;
    }

    // --- spawn confete (canhões na frente do palco) ---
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
            *vis = Visibility::Inherited;
        }
    }
    // --- spawn fogos (explosões atrás do palco) ---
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
            // direção esférica aleatória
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
            *vis = Visibility::Inherited;
        }
    }

    // --- update partículas ---
    for (mut p, mut tr, mut vis) in &mut particles {
        if p.life <= 0.0 {
            continue;
        }
        p.life -= dt;
        if p.life <= 0.0 {
            *vis = Visibility::Hidden;
            tr.translation.y = -10.0;
            continue;
        }
        if p.kind == 0 {
            // confete: gravidade leve + flutter + arrasto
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
            // faísca: gravidade + arrasto, encolhe no fim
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

    // --- CO2: envelope de escala/alfa por beat ---
    let co2_left = show.co2_until_beat - music.beat_total;
    let co2_env = if co2_left > 0.0 && music.playing {
        // sobe rápido (primeiros 0.3 beats) e desce até o fim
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
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        tr.scale = Vec3::new(0.6 + env * 0.9, env.max(0.01), 0.6 + env * 0.9);
        tr.translation.y = 2.6 + env * 4.2;
        if let Some(mut m) = materials.get_mut(&jet.mat) {
            m.base_color = Color::srgba(0.92, 0.96, 1.0, env * 0.34);
        }
    }
}

// ================= Camera Director =================
const SHOTS: [(Vec3, Vec3); 6] = [
    // frontal ampla (publico)
    (Vec3::new(0.0, 7.0, 36.0), Vec3::new(0.0, 12.5, -30.0)),
    // lateral esquerda
    (Vec3::new(-30.0, 10.0, 10.0), Vec3::new(2.0, 12.0, -30.0)),
    // sobre a multidao
    (Vec3::new(0.0, 22.0, 26.0), Vec3::new(0.0, 8.0, -30.0)),
    // close da cabine
    (Vec3::new(10.0, 6.5, -10.0), Vec3::new(0.0, 4.5, -26.0)),
    // lateral direita
    (Vec3::new(30.0, 10.0, 10.0), Vec3::new(-2.0, 12.0, -30.0)),
    // aerea ampla
    (Vec3::new(0.0, 27.0, 50.0), Vec3::new(0.0, 11.0, -30.0)),
];
/// Fase 7: ângulos nomeados por posição de plateia (modo Pirâmide),
/// mesmos índices do Camera Director (0 frontal ... 5 ampla).
const PYR_SHOTS: [(Vec3, Vec3); 6] = [
    // pista (frontal ampla, multidão em silhueta na base)
    (Vec3::new(0.0, 6.0, 40.0), Vec3::new(0.0, 15.0, -30.0)),
    // grade lateral esquerda
    (Vec3::new(-26.0, 4.5, 2.0), Vec3::new(0.0, 14.0, -30.0)),
    // balcão (alto, sobre a multidão)
    (Vec3::new(0.0, 24.0, 30.0), Vec3::new(0.0, 11.0, -30.0)),
    // cabine (close no topo da pirâmide)
    (Vec3::new(11.0, 19.5, -8.0), Vec3::new(0.0, 18.2, -28.0)),
    // grade lateral direita
    (Vec3::new(26.0, 4.5, 2.0), Vec3::new(0.0, 14.0, -30.0)),
    // arena (ampla, parede inteira)
    (Vec3::new(0.0, 20.0, 58.0), Vec3::new(0.0, 14.0, -32.0)),
];
const PYR_SHOT_NAMES: [&str; 6] = [
    "pista",
    "grade esq",
    "balcão",
    "cabine",
    "grade dir",
    "arena",
];
const SHOT_NAMES: [&str; 6] = [
    "frontal",
    "lateral esq",
    "sobre a multidão",
    "close da cabine",
    "lateral dir",
    "aérea",
];

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn camera_director(
    time: Res<Time>,
    music: Res<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
    mut q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let st = show_state(&music, &show);
    let phrase = (music.bar() / 4).rem_euclid(4) as usize;

    // escolha automática por estado, com tempo mínimo por câmera
    if show.cam_auto && show.cam_trans >= 1.0 {
        let age_beats = music.beat_total - show.cam_since_beat;
        let desired = match st {
            Show::Drop => show.cam_shot, // drop já cortou no gatilho
            Show::Buildup => 3,
            Show::Breakdown | Show::Low | Show::Idle => {
                if phrase % 2 == 0 {
                    2
                } else {
                    1
                }
            }
            Show::Groove | Show::High => [0usize, 1, 2, 4, 5, 0][phrase % 6],
        };
        let urgent = matches!(st, Show::Buildup | Show::Breakdown) && age_beats > 8.0;
        if desired != show.cam_shot && (age_beats > 32.0 || urgent) {
            show.cam_shot = desired;
            show.cam_trans = 0.0;
            show.cam_since_beat = music.beat_total;
        }
    }

    let (mut to_pos, to_look) = if mode.mode == VisualMode::Pyramid {
        PYR_SHOTS[show.cam_shot]
    } else {
        SHOTS[show.cam_shot]
    };
    // deriva lenta dentro do plano (sem respirar no beat)
    to_pos.x += (t * 0.055).sin() * 1.6;
    to_pos.y += (t * 0.037).sin() * 0.5;

    for mut tr in &mut q {
        if show.cam_trans < 1.0 {
            if show.cam_trans == 0.0 {
                show.cam_from_pos = tr.translation;
                // reconstrói o alvo atual a partir da direção
                let fwd = tr.forward().as_vec3();
                show.cam_from_look = tr.translation + fwd * 40.0;
            }
            show.cam_trans = (show.cam_trans + dt / 1.8).min(1.0);
            let k = smoothstep01(show.cam_trans);
            tr.translation = show.cam_from_pos.lerp(to_pos, k);
            let look = show.cam_from_look.lerp(to_look, k);
            tr.look_at(look, Vec3::Y);
        } else {
            tr.translation = to_pos;
            tr.look_at(to_look, Vec3::Y);
        }
    }
}
