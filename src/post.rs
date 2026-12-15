//! Fase 5 — Render / pos-processamento cinematografico.
//!
//! Objetivo: realismo cinematografico no teto do Bevy 0.20.1 +
//! WebGL2, sem assets binarios e sem dependencias novas. Tudo aqui
//! usa o que as features atuais do Cargo.toml ja ligam
//! (`bevy_core_pipeline`, `bevy_post_process`, `bevy_pbr`,
//! `bevy_light`, `bevy_shader`, `tonemapping_luts`).
//!
//! O que entra:
//! - Camera: HDR + AgX + exposicao calibrada p/ show noturno +
//!   color grading filmico (sombras/midtones/highlights) +
//!   deband dither (o ceu noturno e onde o banding mais aparece).
//! - Bloom contido: prefilter com threshold alto, entao so LED /
//!   laser / blinder (emissive > ~1.5) florescem; ceu, multidao e
//!   chao nao viram nevoa brilhante. Leve esticada horizontal
//!   (anamorfico discreto, lente de cinema).
//! - Vinheta azul-marinho (nao preta pura), aberracao cromatica
//!   leve nas bordas e distorcao de lente minima — os tres sao o
//!   "effect stack" nativo do bevy_post_process, um unico passe
//!   fullscreen antes do tonemapping.
//! - Grao de filme sutil: nao ha grao nativo no Bevy 0.20, entao
//!   vai um passe fullscreen proprio via `FullscreenMaterial`
//!   (caminho oficial do bevy_core_pipeline), DEPOIS do
//!   tonemapping, como FXAA/SMAA fazem. Shader WGSL simples
//!   (hash por pixel, sem compute, sem storage buffer): compila
//!   em WebGL2. Se um dia der problema, remover `FilmGrain` do
//!   bundle da camera desliga o passe inteiro sem tocar no resto.
//! - Atmosfera: `DistanceFog` em modo Atmospheric (extincao e
//!   inscattering por canal — o azul atravessa mais, como no ar
//!   real) + cartoes de haze aditivos suaves sobre palco/pista
//!   (fumaça de show pegando luz, sem volumetria de verdade:
//!   `VolumetricFog`/`Atmosphere` exigem WebGPU no wasm, esta
//!   documentado no proprio Bevy; nao usar em WebGL2).
//! - Ceu noturno procedural novo (`sky_texture`): gradiente
//!   fisico com poluicao luminosa no horizonte, estrelas com
//!   distribuicao de magnitude e temperatura de cor variada,
//!   Via Lactea tenue e dither anti-banding.
//! - Chao "colado": blob shadows / AO falso (gradiente radial
//!   escuro) sob multidao, palco e estruturas. Sombra direcional
//!   de verdade fica PROPOSTA mas desligada (ver `moonlight`):
//!   no WebGL2 e 1 cascata so; mapa de 1024 cobrindo ~95 m da
//!   texel de ~10 cm, com acne/peter-panning provaveis, e o custo
//!   e redesenhar todos os casters (700 pessoas x partes) num
//!   passe extra de profundidade no wasm single-thread — para
//!   sombrear so o luar fraco (o wash colorido, que nao tem
//!   sombra, domina a cena). Custo/beneficio ruim; blob resolve
//!   o contato com o chao por ~15 quads transparentes.
//! - MSAA 4x explicito (ja e o default do Bevy; deixar explicito
//!   protege contra mudanca de default e documenta a escolha).
//!   8x em HDR WebGL2 custa banda demais pelo ganho; FXAA/SMAA/TAA
//!   moram em `bevy_anti_alias`, que NAO esta nas features —
//!   nao adicionar so por isso, MSAA 4x + grao ja escondem a
//!   maior parte do serrilhado.
//!
//! Integracao (main.rs): ver relatorio da Fase 5. Resumo:
//! `mod post;` + `post::PostPlugin` nos plugins (depois do
//! DefaultPlugins) + trocar Hdr/Tonemapping/Bloom/DistanceFog da
//! camera por `post::cinematic_camera()`.
//!
//! Nada aqui mexe em sincronia/calibracao [ ], presets 1-4,
//! cameras C/V ou na estrutura rigida do palco: pos e atmosfera
//! sao camadas por cima da cena, nao animam geometria do palco.

use bevy::asset::{AssetApp as _, RenderAssetUsages};
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::core_pipeline::Core3dSystems;
use bevy::ecs::schedule::{IntoScheduleConfigs as _, ScheduleConfigs};
use bevy::ecs::system::BoxedSystem;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::post_process::effect_stack::{ChromaticAberration, LensDistortion, Vignette};
use bevy::prelude::*;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::render::RenderApp;
use bevy::shader::{Shader, ShaderRef};
use std::f32::consts::PI;
use std::sync::OnceLock;

// ================= parametros ajustaveis =================
// Um lugar so para calibrar no PC do Gabriel (RTX 5060).
// Mexer aqui, nao espalhado pelo arquivo.

/// Exposicao EV100. Default do Bevy (Blender) = 9.7. Show noturno
/// com ambient rebaixado pede ~+0.4 stop: 9.3. Menor = mais claro.
/// Faixa util aqui: 8.8 (claro, LED estoura) .. 9.8 (fechado).
pub const EXPOSURE_EV100: f32 = 9.3;
/// Bloom aditivo pos-threshold. 0.12 = halo presente sem lavar.
/// Faixa util: 0.06 (discreto) .. 0.20 (showzao, comeca a lavar).
pub const BLOOM_INTENSITY: f32 = 0.12;
/// So o que passa disso (HDR linear) floresce. LED/laser/blinder
/// tem emissive 1.5..2.8; ceu/multidao ficam abaixo de 1.
pub const BLOOM_THRESHOLD: f32 = 0.9;
/// Vinheta: 0 = nada, 1 = cantos na cor da vinheta.
pub const VIGNETTE_INTENSITY: f32 = 0.38;
/// Aberracao cromatica (fracao da tela). Default do Bevy 0.02 e
/// efeito de terror; 0.0035 da ~3 px de franja no canto em 1080p.
pub const CHROMATIC_ABERRATION: f32 = 0.0035;
/// Grao de filme (display-referred, pos-tonemapping).
/// 0.018 = textura de filme sutil; acima de 0.03 vira ruido de TV.
pub const FILM_GRAIN_INTENSITY: f32 = 0.018;
/// Ambient da camera (substitui o GlobalAmbientLight default de
/// 80 branco, que lava a noite). Azul-violeta fraco = ceu noturno
/// rebatendo; quem ilumina de verdade e wash + luar.
pub const AMBIENT_BRIGHTNESS: f32 = 22.0;
/// Tamanho do mapa de sombra direcional SE um dia ligar
/// (`moonlight`). 1024 = teto sensato p/ 1 cascata em WebGL2.
pub const SHADOW_MAP_SIZE: usize = 1024;

// ================= plugin =================

pub struct PostPlugin;

impl Plugin for PostPlugin {
    fn build(&self, app: &mut App) {
        // Shader do grao: criado em codigo (sem asset externo) e
        // guardado num OnceLock porque `FullscreenMaterial::
        // fragment_shader()` e uma fn estatica, sem acesso ao App.
        // O handle forte no OnceLock mantem o asset vivo.
        // NAO chamar init_asset::<Shader>(): o DefaultPlugins ja
        // inicializa Assets<Shader> com os shaders internos; reinicializar
        // apaga os internos e o render panica (index out of bounds).
        let handle = app
            .world_mut()
            .resource_mut::<Assets<Shader>>()
            .add(Shader::from_wgsl(FILM_GRAIN_WGSL, "post/film_grain.wgsl"));
        let _ = FILM_GRAIN_SHADER.set(handle);

        app.add_plugins(FullscreenMaterialPlugin::<FilmGrain>::default())
            // Pronto para o dia em que ligarem a sombra do luar;
            // sem `shadow_maps_enabled` nao custa nada.
            .insert_resource(DirectionalLightShadowMap {
                size: SHADOW_MAP_SIZE,
            })
            .add_systems(Startup, spawn_atmosphere)
            .add_systems(Update, (animate_haze, update_film_grain));
    }
}

// ================= camera cinematografica =================

/// Bundle de pos/atmosfera da camera. Usar no spawn da camera no
/// lugar de Hdr + Tonemapping + Bloom + DistanceFog soltos.
/// Nao inclui Camera3d/Projection/Transform: quem manda neles e
/// o Camera Director (light.rs), intacto.
pub fn cinematic_camera() -> impl Bundle {
    (
        Hdr,
        // AgX: o mais neutro p/ LED saturado (nao gira matiz como
        // ACES, nao estoura primario como Reinhard). Requer a
        // feature tonemapping_luts, ja ligada. O preco e leve
        // dessaturacao, compensada no ColorGrading abaixo.
        Tonemapping::AgX,
        Exposure {
            ev100: EXPOSURE_EV100,
        },
        ColorGrading {
            global: ColorGradingGlobal {
                // Exposicao fina fica no Exposure (EV100); aqui 0
                // para nao ter dois botoes fazendo a mesma coisa.
                exposure: 0.0,
                // Negativo = mais azul (noite), positivo = mais
                // vermelho. Valores sao ajuste de cromaticidade:
                // centesimos ja aparecem.
                temperature: -0.012,
                // Positivo = magenta (clima de show), negativo = verde.
                tint: 0.004,
                hue: 0.0,
                // Pos-tonemapping: devolve a saturacao que o AgX tira.
                post_saturation: 1.12,
                midtones_range: 0.15..0.75,
            },
            shadows: ColorGradingSection {
                saturation: 1.05,
                contrast: 1.06,
                gamma: 1.0,
                gain: 1.0,
                // Lift levemente negativo: preto de verdade no
                // fundo, sem esmagar a multidao em silhueta total.
                lift: -0.002,
            },
            midtones: ColorGradingSection {
                saturation: 1.08,
                contrast: 1.04,
                gamma: 1.0,
                gain: 1.0,
                lift: 0.0,
            },
            highlights: ColorGradingSection {
                // Highlights um pouco menos saturados: LED branco
                // de blinder continua branco, nao vira rosa/ciano.
                saturation: 0.96,
                contrast: 1.02,
                gamma: 1.0,
                gain: 1.0,
                lift: 0.0,
            },
        },
        Bloom {
            intensity: BLOOM_INTENSITY,
            low_frequency_boost: 0.55,
            low_frequency_boost_curvature: 0.9,
            high_pass_frequency: 0.85,
            prefilter: BloomPrefilter {
                threshold: BLOOM_THRESHOLD,
                threshold_softness: 0.5,
            },
            // Prefilter fora do padrao pede Additive (doc do Bevy);
            // EnergyConserving + threshold escurece a cena.
            composite_mode: BloomCompositeMode::Additive,
            max_mip_dimension: 512,
            // Anamorfico discreto: halo espalha mais na horizontal,
            // como lente de cinema/TV de show. Nao exagerar: acima
            // de ~1.4 vira o preset ANAMORPHIC (4.0) e borra tudo.
            scale: Vec2::new(1.15, 0.9),
        },
        Vignette {
            intensity: VIGNETTE_INTENSITY,
            radius: 1.05,
            smoothness: 1.6,
            roundness: 1.15,
            center: Vec2::new(0.5, 0.48),
            edge_compensation: 0.85,
            // Azul-marinho quase preto: vinheta preta pura em cena
            // azulada aparece como mancha; esta some no ceu.
            color: Color::srgb(0.004, 0.005, 0.02),
        },
        ChromaticAberration {
            color_lut: None,
            intensity: CHROMATIC_ABERRATION,
            max_samples: 6,
        },
        LensDistortion {
            // Barril minimo de lente real. Zerar se incomodar nas
            // torres retas das bordas.
            intensity: 0.06,
            scale: 1.005,
            multiplier: Vec2::ONE,
            center: Vec2::splat(0.5),
            edge_curvature: 0.0,
        },
        // Fog atmosferico: extincao/inscattering por canal.
        // Densidades pensadas p/ escala da cena: palco a ~66 m da
        // camera pega ~7% de haze (profundidade sem lavar o LED),
        // fundo/parque a 150-200 m pega 20-30% e afunda no azul.
        // Azul extingue menos e espalha mais = distancia azulada,
        // como no ar real (e o oposto do fog cinza de jogo velho).
        DistanceFog {
            color: Color::srgb(0.055, 0.045, 0.16),
            falloff: FogFalloff::Atmospheric {
                extinction: Vec3::new(0.00135, 0.00125, 0.00105),
                inscattering: Vec3::new(0.00075, 0.00085, 0.00130),
            },
            // Brilho direcional sutil (halo quando a camera olha
            // na direcao do luar). Magenta contido, clima de show.
            directional_light_color: Color::srgb(0.30, 0.07, 0.26),
            directional_light_exponent: 6.0,
        },
        Msaa::Sample4,
        AmbientLight {
            color: Color::srgb(0.35, 0.42, 0.85),
            brightness: AMBIENT_BRIGHTNESS,
            affects_lightmapped_meshes: true,
        },
        // Ja e o default registrado p/ Camera3d; explicito porque
        // ceu noturno sem dither = faixas de cor visiveis.
        DebandDither::Enabled,
        FilmGrain::default(),
    )
}

/// Cor de fundo combinando com o zenite do ceu novo (para o
/// ClearColor do main.rs; a atual ja e quase igual).
pub fn clear_color() -> Color {
    Color::srgb(0.010, 0.014, 0.052)
}

// ================= luar + sombra (proposta) =================

/// Luar azulado (unica direcional: WebGL2 aceita 1).
///
/// `shadow_maps_enabled: false` de proposito — ver o cabecalho do
/// arquivo. Para testar sombra de verdade no PC do Gabriel:
/// trocar para `true` e adicionar `post::moon_shadow_config()`
/// no mesmo spawn. Se o fps segurar e nao der acne na multidao,
/// fica; o mapa ja esta dimensionado (1024) pelo PostPlugin.
/// Bias um pouco acima do default (0.02/1.8): cena grande com
/// mapa pequeno pede mais bias, ao custo de sombra descolar um
/// pouco do pe (peter-panning) — blob shadow embaixo disfarca.
pub fn moonlight() -> DirectionalLight {
    DirectionalLight {
        color: Color::srgb(0.45, 0.58, 1.0),
        illuminance: 700.0,
        shadow_maps_enabled: false,
        shadow_depth_bias: 0.03,
        shadow_normal_bias: 2.2,
        ..default()
    }
}

/// Cascata unica cobrindo pista + palco (camera z~36 ate palco
/// z~-30 e um pouco alem). Maximo maior = texel maior = sombra
/// mais borrada/blocada; nao passar de ~100 m aqui.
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

// ================= grao de filme =================

static FILM_GRAIN_SHADER: OnceLock<Handle<Shader>> = OnceLock::new();

/// Grao de filme sutil, pos-tonemapping (display-referred, como
/// grao de verdade aparece na copia final). Componente = uniform
/// do shader; `time` e atualizado pelo PostPlugin a 24 quadros/s
/// (grao de cinema troca por frame de filme, nao a 144 Hz).
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub struct FilmGrain {
    /// Forca do grao. Ver FILM_GRAIN_INTENSITY.
    pub intensity: f32,
    /// Quadro do grao (0..1023, ciclico). Nao mexer na mao.
    pub time: f32,
    /// Quanto o grao reforca nas sombras (filme granula mais no
    /// escuro). 0 = uniforme; 0.6 = padrao daqui.
    pub shadow_boost: f32,
    pub _pad: f32,
}

impl Default for FilmGrain {
    fn default() -> Self {
        Self {
            intensity: FILM_GRAIN_INTENSITY,
            time: 0.0,
            shadow_boost: 0.6,
            _pad: 0.0,
        }
    }
}

impl FullscreenMaterial for FilmGrain {
    fn fragment_shader() -> ShaderRef {
        FILM_GRAIN_SHADER
            .get()
            .expect("FilmGrain exige post::PostPlugin adicionado ao App")
            .clone()
            .into()
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        // Depois do tonemapping (como FXAA/SMAA): grao em cima da
        // imagem final, nao amplificado pela curva do AgX.
        system
            .in_set(Core3dSystems::PostProcess)
            .after(bevy::core_pipeline::tonemapping::tonemapping)
    }
}

fn update_film_grain(time: Res<Time>, mut q: Query<&mut FilmGrain, With<Camera3d>>) {
    // 24 fps de grao, ciclico em 1024 quadros p/ o hash nao
    // degradar com numeros grandes em f32.
    let frame = (time.elapsed_secs() * 24.0).floor() % 1024.0;
    for mut grain in &mut q {
        grain.time = frame;
    }
}

// Bindings conforme o layout do FullscreenMaterialPlugin:
// 0 = textura fonte, 1 = sampler, 2 = uniform do componente.
// WGSL puro (sem imports wesl), sem compute/storage: WebGL2 ok.
const FILM_GRAIN_WGSL: &str = r#"
struct FilmGrainSettings {
    intensity: f32,
    time: f32,
    shadow_boost: f32,
    _pad: f32,
}

@group(0) @binding(0) var source_texture: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> settings: FilmGrainSettings;

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(source_texture, source_sampler, in.uv);
    if (settings.intensity <= 0.0) {
        return color;
    }
    let dims = vec2<f32>(textureDimensions(source_texture));
    let pixel = floor(in.uv * dims);
    let seed = pixel + vec2<f32>(settings.time * 17.0, settings.time * 29.0);

    // Grao majoritariamente monocromatico, com um fio de cor
    // (filme colorido granula por camada). Hashes deslocados
    // por canal, misturados com o hash comum.
    let mono = hash(seed) - 0.5;
    let grain = vec3<f32>(
        mix(mono, hash(seed + vec2<f32>(11.0, 7.0)) - 0.5, 0.35),
        mix(mono, hash(seed + vec2<f32>(23.0, 3.0)) - 0.5, 0.35),
        mix(mono, hash(seed + vec2<f32>(5.0, 19.0)) - 0.5, 0.35),
    );

    // Mais grao nas sombras/meios, menos nos highlights
    // (blinder branco nao deve virar chuvisco).
    let luma = dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let weight = mix(
        1.0 + settings.shadow_boost,
        0.35,
        smoothstep(0.0, 0.85, luma),
    );

    let rgb = color.rgb + grain * (2.0 * settings.intensity * weight);
    return vec4<f32>(rgb, color.a);
}
"#;

// ================= ceu noturno procedural =================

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

/// Ceu de noite de festival, versao Fase 5 (1024x512).
///
/// Fisica simplificada mas honesta: zenite azul-marinho quase
/// preto, brilho de poluicao luminosa quente/magenta so colado
/// no horizonte (mais forte no centro, atras do palco), estrelas
/// que somem perto do horizonte (luz da cidade apaga as fracas),
/// distribuicao de magnitude realista (muitas fracas, poucas
/// brilhantes), temperatura de cor variada (azul-branca a
/// amarelada), Via Lactea tenue em diagonal e dither de +-1
/// nivel contra banding no gradiente.
///
/// ATENCAO (igual ao ceu atual): a textura aparece invertida
/// verticalmente no backdrop, entao a primeira linha gerada e o
/// HORIZONTE e a ultima e o zenite.
pub fn sky_texture() -> Image {
    // Paradas do gradiente: (t, cor sRGB) com t 0=horizonte,
    // 1=zenite. Interpolacao smoothstep entre paradas.
    const STOPS: [(f32, [f32; 3]); 6] = [
        (0.00, [0.50, 0.19, 0.27]),
        (0.05, [0.40, 0.14, 0.37]),
        (0.14, [0.19, 0.10, 0.37]),
        (0.30, [0.075, 0.070, 0.255]),
        (0.56, [0.030, 0.045, 0.145]),
        (1.00, [0.008, 0.014, 0.055]),
    ];
    make_image(1024, 512, |x, y| {
        let u = x as f32 / 1023.0;
        let t = y as f32 / 511.0; // 0 = horizonte, 1 = zenite

        // Gradiente base.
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

        // Poluicao luminosa mais forte atras do palco (centro) e
        // mais fraca nas pontas: horizonte nao e uma faixa reta
        // de neon de ponta a ponta.
        let center_glow = (-((u - 0.5) / 0.42).powi(2)).exp();
        let horizon = (1.0 - smoothstep(0.0, 0.22, t)) * (0.35 + 0.65 * center_glow);
        c[0] += 0.16 * horizon;
        c[1] += 0.045 * horizon;
        c[2] += 0.06 * horizon;

        // Via Lactea: faixa diagonal tenue com textura de ruido
        // em duas escalas (nuvens de estrela, nao um borrao liso).
        let band_d = ((t - 0.66) - (u - 0.5) * 0.55).abs();
        let band = (-(band_d / 0.11).powi(2)).exp() * smoothstep(0.30, 0.55, t);
        let clump = 0.55
            + 0.45 * hash01(x / 24, y / 24, 7)
            + 0.25 * hash01(x / 6, y / 6, 8);
        let mw = band * clump * 0.055;
        c[0] += mw * 0.85;
        c[1] += mw * 0.92;
        c[2] += mw * 1.10;

        // Estrelas: densidade cresce com a altura (perto do
        // horizonte a luz do show/cidade apaga quase tudo).
        let density = 0.0016 * smoothstep(0.16, 0.72, t) * (1.0 + 1.6 * band);
        let h = hash01(x, y, 1);
        if h > 1.0 - density {
            // Magnitude: maioria fraca, poucas brilhantes.
            let mag = hash01(x, y, 2);
            let bright = 0.22 + 0.78 * mag.powi(4);
            // Temperatura de cor: azul-branca <-> amarelada.
            let temp = hash01(x, y, 3);
            let star = [
                0.78 + 0.22 * temp,
                0.85 + 0.05 * temp,
                1.0 - 0.32 * temp,
            ];
            let k = bright * (0.35 + 0.65 * t);
            c[0] += star[0] * k;
            c[1] += star[1] * k;
            c[2] += star[2] * k;
        }

        // Dither anti-banding (+-1 nivel) no gradiente escuro.
        let dither = (hash01(x, y, 4) - 0.5) / 255.0;
        [
            ((c[0] + dither).clamp(0.0, 1.0) * 255.0) as u8,
            ((c[1] + dither).clamp(0.0, 1.0) * 255.0) as u8,
            ((c[2] + dither).clamp(0.0, 1.0) * 255.0) as u8,
            255,
        ]
    })
}

// ================= atmosfera: haze + blob shadow =================

/// Gradiente radial suave (branco, alpha 1 no centro -> 0 na
/// borda). Serve p/ haze (tint aditivo) e blob shadow (preto).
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

/// Utilitario p/ palco/multidao/cenario: sombra de contato falsa
/// (AO/blob) no chao. `pos.y` deve ficar ~2-4 cm acima do piso
/// para nao brigar com o depth (z-fighting). `size` = raios
/// (x, z) da elipse. Cria textura/material proprios: usar com
/// parcimonia (dezenas, nao centenas — para a multidao, um blob
/// grande sob a pista inteira le melhor que 700 blobs).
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

    // ---- haze de show: cartoes aditivos suaves ----
    // Fumaca pegando luz atras/acima do palco e uma camada baixa
    // sobre a pista. Aditivo + alpha baixo = soma luz sem virar
    // parede; deriva lenta p/ nao parecer textura parada.
    // (pos, tamanho (largura, altura), tint sRGB, alpha)
    let haze: [(Vec3, Vec2, [f32; 3], f32); 6] = [
        (Vec3::new(0.0, 11.0, -24.0), Vec2::new(95.0, 24.0), [0.55, 0.20, 0.75], 0.10),
        (Vec3::new(-30.0, 8.0, -16.0), Vec2::new(55.0, 16.0), [0.15, 0.45, 0.85], 0.08),
        (Vec3::new(30.0, 8.0, -16.0), Vec2::new(55.0, 16.0), [0.85, 0.25, 0.55], 0.08),
        (Vec3::new(0.0, 18.0, -52.0), Vec2::new(150.0, 38.0), [0.30, 0.18, 0.65], 0.09),
        (Vec3::new(0.0, 3.2, 6.0), Vec2::new(80.0, 9.0), [0.35, 0.30, 0.70], 0.055),
        (Vec3::new(0.0, 5.0, -8.0), Vec2::new(70.0, 12.0), [0.60, 0.30, 0.80], 0.06),
    ];
    for (i, (pos, size, tint, alpha)) in haze.into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(tint[0], tint[1], tint[2], alpha),
            base_color_texture: Some(radial.clone()),
            emissive: LinearRgba::new(tint[0] * 0.35, tint[1] * 0.35, tint[2] * 0.35, 1.0),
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

    // ---- blob shadows / AO de contato ----
    // Materiais compartilhados; alpha final = textura * alpha.
    // O da multidao e mais leve: e uma elipse enorme, alpha alto
    // viraria mancha escura no meio da pista.
    let crowd_blob_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.02, 0.34),
        base_color_texture: Some(radial.clone()),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 1.0,
        fog_enabled: false,
        ..default()
    });
    let blob_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.02, 0.55),
        base_color_texture: Some(radial),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 1.0,
        fog_enabled: false,
        ..default()
    });
    // (pos, raios (x, z)) — posicoes conforme main.rs (palco
    // z=-30, pista centrada na origem, torres x=+-25, pilares
    // x=+-16.8, espirais x=+-20.5, pavilhoes x=+-52 z=-44,
    // roda-gigante x=58 z=-78). y ~3 cm acima do piso local.
    let blobs: [(Vec3, Vec2); 14] = [
        // sob a multidao/pista inteira: escurece o centro da
        // pista e cola as pessoas no chao (le como AO coletivo)
        (Vec3::new(0.0, 0.09, 0.0), Vec2::new(37.0, 29.0)),
        // frente da plataforma do palco
        (Vec3::new(0.0, 0.08, -19.0), Vec2::new(34.0, 6.0)),
        // torres, pilares e espirais
        (Vec3::new(-25.0, 0.07, -30.0), Vec2::new(5.5, 5.5)),
        (Vec3::new(25.0, 0.07, -30.0), Vec2::new(5.5, 5.5)),
        (Vec3::new(-16.8, 0.07, -30.5), Vec2::new(4.0, 4.0)),
        (Vec3::new(16.8, 0.07, -30.5), Vec2::new(4.0, 4.0)),
        (Vec3::new(-20.5, 0.07, -34.5), Vec2::new(4.5, 4.5)),
        (Vec3::new(20.5, 0.07, -34.5), Vec2::new(4.5, 4.5)),
        // cristais laterais
        (Vec3::new(-37.0, 0.07, -26.0), Vec2::new(9.0, 5.0)),
        (Vec3::new(37.0, 0.07, -26.0), Vec2::new(9.0, 5.0)),
        // pavilhoes secundarios
        (Vec3::new(-52.0, 0.07, -44.0), Vec2::new(10.0, 8.0)),
        (Vec3::new(52.0, 0.07, -44.0), Vec2::new(10.0, 8.0)),
        // roda-gigante
        (Vec3::new(58.0, 0.07, -78.0), Vec2::new(13.0, 7.0)),
        // cabine do DJ sobre a plataforma (topo y=2.4)
        (Vec3::new(0.0, 2.44, -24.8), Vec2::new(5.5, 2.6)),
    ];
    for (i, (pos, size)) in blobs.into_iter().enumerate() {
        // blobs[0] e o da multidao (material mais leve).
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
        // Deriva lateral lenta + respiracao de densidade. Nada
        // disso segue o beat: fumaca de verdade nao pulsa no kick,
        // e o palco continua rigido (so o ar se mexe).
        tr.translation.x = card.base_x + (t * 0.07 + card.phase).sin() * 2.2;
        let k = 0.82 + 0.18 * (t * 0.11 + card.phase * 1.7).sin();
        if let Some(mut m) = materials.get_mut(&card.mat) {
            m.base_color = Color::srgba(
                card.tint[0],
                card.tint[1],
                card.tint[2],
                card.base_alpha * k,
            );
        }
    }
}
