//! Fase 5 — Render / pos-processamento cinematografico.
//!
//! Linguagem visual (reconstrucao 15/12, referencia
//! alive2007.pedrofranceschi.com): PRETO DE VERDADE como base,
//! cor e luz saturada, contraste extremo, silhuetas recortadas,
//! halacao forte nos pontos/feixes, nevoa recebendo cor. A foto
//! real do Gabriel mostrou o oposto (cena lavada cinza-roxa de
//! "dia nublado", zero contraste): a correcao anterior passou do
//! ponto abrindo exposicao/ambient/luar/lift. Aqui a legibilidade
//! vem da LUZ DO SHOW (wash/beams/LED), nunca de ambient cinza:
//! material comum fica escuro, emissive alto floresce.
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
//!   deband dither DESLIGADO (suspeito junto do grao nas listras).
//! - Bloom PRESENTE (halacao de show): threshold abaixo do
//!   emissive de LED/laser/blinder, intensidade alta e halo largo
//!   levemente anamorfico. Ceu/chao/multidao ficam abaixo do
//!   threshold porque a base e preta — quem floresce e a luz.
//! - SEM vinheta/aberracao/distorcao/grao: o Gabriel viu listras
//!   verticais do passe de grao no Chrome real e odiou o filtro
//!   (feedback 15/12). Imagem limpa, sem textura por cima.
//! - Atmosfera: `DistanceFog` Atmospheric ESCURO (inscattering
//!   baixo, cor quase preta azulada: aprofunda a distancia sem
//!   lavar) + cartoes de haze aditivos saturados sobre palco/
//!   pista (fumaça pegando a cor do show, sem volumetria:
//!   `VolumetricFog`/`Atmosphere` exigem WebGPU no wasm, esta
//!   documentado no proprio Bevy; nao usar em WebGL2).
//! - Ceu noturno procedural (`sky_texture`): bem escuro, sem
//!   horizonte cinza/roxo lavado — so um fio de brilho atras do
//!   palco —, estrelas com distribuicao de magnitude e
//!   temperatura de cor variada, Via Lactea tenue, dither.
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

use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use std::f32::consts::PI;

// ================= parametros ajustaveis =================
// Um lugar so para calibrar no PC do Gabriel (RTX 5060).
// Mexer aqui, nao espalhado pelo arquivo.

/// Exposicao EV100 (maior = mais fechada/escura). 7.8 lavou a
/// cena (foto real 15/12: cinza-roxo de dia nublado). 8.9 fecha
/// ~1.1 stop (~2.1x menos luz): o comum afunda no preto e so
/// wash/LED/beams — emissive 1.25..3.2, reforcados nas outras
/// frentes — seguram a imagem. Faixa de ajuste fino: 8.6..9.2.
pub const EXPOSURE_EV100: f32 = 8.9;
/// Bloom aditivo pos-threshold. 0.35 = halacao de show de
/// verdade e o disco do BH incandescendo (0.32 antes dele);
/// verdade (0.08 era invisivel na foto). Nao lava porque a base
/// e preta e o threshold corta o comum; so a luz espalha.
/// Faixa util: 0.22 (contido) .. 0.45 (halacao total).
pub const BLOOM_INTENSITY: f32 = 0.35;
/// So o que passa disso (HDR linear) floresce. 0.85 fica abaixo
/// do emissive de LED/telao/blinder (1.25..3.2) e acima de ceu
/// (~0.15), haze (<=0.5) e material comum no escuro.
pub const BLOOM_THRESHOLD: f32 = 0.85;
/// Ambient da camera: 36 (era 185 = o cinza que lavava tudo).
/// Resto violeta-azul profundo = luz ambiente do buraco negro
/// atras do palco; +4 sobre os 32 p/ a sombra ganhar o tom
/// cosmico sem lavar (legibilidade de referencia: qa/fase10-*).
/// Quem revela palco/multidao continua sendo o wash colorido.
pub const AMBIENT_BRIGHTNESS: f32 = 36.0;
/// Luar: 700 (era 4200 = segundo sol cinza-azulado achatando a
/// cena). Agora e so recorte/rim frio nas bordas; a cena e do
/// show.
pub const MOONLIGHT_ILLUMINANCE: f32 = 700.0;
/// Tamanho do mapa de sombra direcional SE um dia ligar
/// (`moonlight`). 1024 = teto sensato p/ 1 cascata em WebGL2.
pub const SHADOW_MAP_SIZE: usize = 1024;

// ================= plugin =================

pub struct PostPlugin;

impl Plugin for PostPlugin {
    fn build(&self, app: &mut App) {
        app
            // Pronto para o dia em que ligarem a sombra do luar;
            // sem `shadow_maps_enabled` nao custa nada.
            .insert_resource(DirectionalLightShadowMap {
                size: SHADOW_MAP_SIZE,
            })
            .add_systems(Startup, spawn_atmosphere)
            .add_systems(Update, animate_haze);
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
                // -0.015 (era -0.02): menos empurrao azul p/ o
                // ambar do disco/lanternas ler quente de verdade.
                temperature: -0.015,
                // Positivo = magenta (clima de show), negativo = verde.
                tint: 0.012,
                hue: 0.0,
                // Saturacao de show: devolve o que o AgX tira e
                // empurra a cor da luz (referencia: cor saturada
                // sobre preto, nunca pastel lavado).
                post_saturation: 1.22,
                // Faixa de midtones mais baixa: o grading de
                // sombra (preto profundo) cobre mais da cena.
                midtones_range: 0.12..0.65,
            },
            shadows: ColorGradingSection {
                // Sombra violeta contida (nao colorida demais) e
                // contraste alto: silhueta recortada no preto.
                saturation: 1.10,
                contrast: 1.15,
                gamma: 0.96,
                gain: 0.95,
                // Lift NEGATIVO: esmaga o residuo cinza-roxo da
                // foto real; preto e preto. (Era +0.035, que
                // levantava o fundo inteiro p/ cinza.)
                lift: -0.025,
            },
            midtones: ColorGradingSection {
                saturation: 1.12,
                contrast: 1.08,
                // Gamma/gain abaixo do neutro: midtone comum
                // escurece; so onde o wash bate e que aparece.
                gamma: 0.95,
                gain: 1.0,
                lift: -0.01,
            },
            highlights: ColorGradingSection {
                // Highlight SATURADO: nucleo do LED/disco mantem
                // a cor (ambar/violeta, nao branco pastel lavado)
                // e alimenta o bloom.
                saturation: 1.10,
                contrast: 1.05,
                gamma: 1.0,
                gain: 1.05,
                lift: 0.0,
            },
        },
        Bloom {
            intensity: BLOOM_INTENSITY,
            // Halo largo e presente: boost de baixa frequencia
            // alto = a luz "respira" ao redor do ponto/feixe.
            low_frequency_boost: 0.85,
            low_frequency_boost_curvature: 0.85,
            // Mais baixa frequencia no mix = halacao espalhada,
            // nao so um contorno fino no emissive.
            high_pass_frequency: 0.65,
            prefilter: BloomPrefilter {
                threshold: BLOOM_THRESHOLD,
                // Knee mais definido: abaixo do threshold nao
                // floresce nada (base preta limpa), acima floresce
                // com vontade.
                threshold_softness: 0.35,
            },
            // Prefilter fora do padrao pede Additive (doc do Bevy);
            // EnergyConserving + threshold escurece a cena.
            composite_mode: BloomCompositeMode::Additive,
            // 1024: mips maiores = halo mais largo (halacao).
            // Custo ok na RTX 5060; voltar p/ 512 se o fps cair.
            max_mip_dimension: if crate::qa_light() { 256 } else { 512 }, // Fase 19: 1024 custava fill sem halo visivel a mais
            // Anamorfico leve: halo estica na horizontal, como
            // lente de transmissao de show. Discreto de proposito
            // (preset ANAMORPHIC do Bevy e 4.0 e borra tudo).
            scale: Vec2::new(1.15, 0.9),
        },
        // Fog ESCURO: aprofunda sem lavar. Cor quase preta
        // azulada e inscattering baixo (era ~5x maior, com cor
        // roxa clara = o veu cinza-roxo da foto). Extincao um
        // pouco maior: o fundo/parque afunda no preto azul, o
        // palco a ~66 m quase nao pega fog. Azul extingue menos
        // e espalha (pouco) mais = distancia azul profunda.
        DistanceFog {
            // Violeta profundo: a distancia afunda no tom do BH,
            // nao num azul generico. Inscattering puxa p/ violeta
            // (R sobe um fio, G cai) sem clarear o fundo.
            color: Color::srgb(0.014, 0.010, 0.042),
            falloff: FogFalloff::Atmospheric {
                extinction: Vec3::new(0.00080, 0.00075, 0.00060),
                inscattering: Vec3::new(0.00026, 0.00016, 0.00048),
            },
            // Brilho direcional fechado e fraco, ambar-violeta
            // (halo do disco/luar), sem veu sobre a cena.
            directional_light_color: Color::srgb(0.16, 0.07, 0.12),
            directional_light_exponent: 8.0,
        },
        if crate::qa_light() { Msaa::Off } else { Msaa::Sample4 },
        AmbientLight {
            // Violeta-azul profundo saturado (era lavanda clara
            // 0.55/0.62/0.95, que pintava tudo de cinza-roxo):
            // sombra de noite sob o BH, nao cinza.
            color: Color::srgb(0.24, 0.20, 0.72),
            brightness: AMBIENT_BRIGHTNESS,
            affects_lightmapped_meshes: true,
        },
        // Ja e o default registrado p/ Camera3d; explicito porque
        // ceu noturno sem dither = faixas de cor visiveis.
        DebandDither::Disabled,
    )
}

/// Cor de fundo = zenite do ceu: quase preta azulada (era
/// 0.010/0.014/0.052, roxo visivel). Preto de verdade e a base;
/// qualquer vao entre geometria e ceu some no escuro.
pub fn clear_color() -> Color {
    Color::srgb(0.003, 0.002, 0.012)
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
        // Violeta-azul profundo e fraco: so recorte cosmico nas
        // bordas (silhueta), nunca iluminacao geral da cena.
        color: Color::srgb(0.55, 0.50, 1.0),
        illuminance: MOONLIGHT_ILLUMINANCE,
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

/// Value noise suave sobre o hash (p/ nebulosa/veios do ceu).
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

/// Ceu de noite de festival, versao Fase 5 (1024x512).
///
/// Ceu bem escuro: zenite quase preto, so um fio de brilho
/// magenta profundo colado no horizonte atras do palco (nada de
/// faixa cinza/roxa lavada), estrelas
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
    // Paradas ~5x mais escuras que a versao lavada (horizonte
    // era 0.50/0.19/0.27 = faixa rosa-cinza). Zenite = clear_color.
    // Violeta/azul-profundo mais rico (MAPA COSMICO): massa
    // escura saturada, zenite = clear_color, preto manda.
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
        // Fio de brilho estreito e fraco atras do palco (era
        // faixa larga 0.22 com +0.16 de vermelho = horizonte
        // lavado competindo com o LED).
        let horizon = (1.0 - smoothstep(0.0, 0.14, t)) * (0.25 + 0.75 * center_glow);
        c[0] += 0.045 * horizon;
        c[1] += 0.016 * horizon;
        c[2] += 0.038 * horizon;

        // Nebulosa profunda no proprio backdrop: nuvens violeta/
        // azul-escuro em fbm (mais ricas no alto, sumindo no
        // horizonte) + veios ambar tenues e um halo violeta bem
        // fraco centrados onde o BH fica. Backdrop 580x210 em
        // y=66 (main.rs): BH (0,80) -> u=0.5, t~0.57. Tudo bem
        // abaixo do threshold do bloom: e fundo, nao fonte.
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
        // Veios: filamentos onde o fbm cruza uma faixa estreita,
        // so perto do centro e esticados na horizontal (poeira
        // iluminada pelo disco), ambar tenue.
        let vein_n = fbm(u * 9.0 + 31.0, t * 16.0, 33);
        let vein = smoothstep(0.035, 0.0, (vein_n - 0.58).abs()) * bh_halo;
        c[0] += 0.055 * vein;
        c[1] += 0.028 * vein;
        c[2] += 0.006 * vein;

        // Via Lactea: faixa diagonal tenue com textura de ruido
        // em duas escalas (nuvens de estrela, nao um borrao liso).
        let band_d = ((t - 0.66) - (u - 0.5) * 0.55).abs();
        let band = (-(band_d / 0.11).powi(2)).exp() * smoothstep(0.30, 0.55, t);
        let clump = 0.55
            + 0.45 * hash01(x / 24, y / 24, 7)
            + 0.25 * hash01(x / 6, y / 6, 8);
        // Via Lactea bem tenue: textura no preto, nao veu.
        let mw = band * clump * 0.045;
        c[0] += mw * 0.82;
        c[1] += mw * 0.86;
        c[2] += mw * 1.15;

        // Estrelas: densidade cresce com a altura (perto do
        // horizonte a luz do show/cidade apaga quase tudo).
        // Ceu escuro pede estrela visivel: densidade maior e
        // comecando mais baixo (o horizonte nao apaga mais tudo).
        // Estrelas mais presentes (ceu cosmico): +~55% de
        // densidade, comecando um fio mais baixo.
        let density = 0.0034 * smoothstep(0.08, 0.55, t) * (1.0 + 1.6 * band);
        let h = hash01(x, y, 1);
        if h > 1.0 - density {
            // Magnitude: maioria fraca, poucas brilhantes.
            let mag = hash01(x, y, 2);
            let bright = 0.34 + 0.66 * mag.powi(4);
            // Temperatura de cor: azul-branca <-> amarelada.
            let temp = hash01(x, y, 3);
            // azul-branca <-> ambar (algumas estrelas quentes
            // ecoando o disco, nao so amarelo generico)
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

    // ---- haze de show: cartoes aditivos saturados ----
    // Fumaca RECEBENDO COR atras/acima do palco e camada baixa
    // sobre a pista. Tints puros/saturados e alpha ~40% menor
    // que a versao lavada (tint pastel + alpha alto = veu
    // cinza-roxo sobre tudo). Aditivo soma luz colorida sem
    // virar parede; deriva lenta p/ nao parecer textura parada.
    // (pos, tamanho (largura, altura), tint sRGB, alpha)
    // Tintes cosmicos: violeta/ciano profundo do show + um
    // cartao ambar alto e tenue atras do palco (spill do disco
    // do BH sobre a linha do telhado, alpha baixo p/ nao lavar
    // nem competir com o disco em si).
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
            // Emissive 0.5 (era 0.35): cor viva mesmo com a
            // exposicao fechada; teto 0.5 < threshold do bloom
            // (0.85), entao o haze nao floresce — quem floresce
            // e LED/feixe por tras dele.
            emissive: LinearRgba::new(tint[0] * 0.5, tint[1] * 0.5, tint[2] * 0.5, 1.0),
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
        // Alpha maior (era 0.14): preto profundo cola a
        // multidao no chao e reforca o contraste da base.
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
        // PERF: deriva de 0,15 u/s num cartao de 55-150m: so
        // escreve o Transform quando andou >0,005u (subpixel),
        // sem marcar a entidade alterada todo frame.
        let x = card.base_x + (t * 0.07 + card.phase).sin() * 2.2;
        if (x - tr.translation.x).abs() > 0.005 {
            tr.translation.x = x;
        }
        let k = 0.82 + 0.18 * (t * 0.11 + card.phase * 1.7).sin();
        // PERF: alfa respira a <=0,0012/s; epsilon de 0,0002
        // (~0,05/255) faz o get_mut() rodar a cada ~10 frames em
        // vez de todo frame, sem degrau visivel.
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
