//! Cenário "parque de diversões na galáxia" — entorno do mainstage.
//! MAPA CÓSMICO (Fase 10.1): o mundo inteiro re-paletado sob o
//! buraco negro atrás do palco (~(0,80,-155)): preto profundo,
//! violeta/azul-escuro como massa, ciano profundo nos filetes e
//! âmbar quente só pontual (eco do disco incandescente). Nada
//! pastel/cartoon; palco continua protagonista e o campo de cor
//! da música manda na pista — o cenário é silhueta + luz pontual.
//! Fase 5 + passada "preto de verdade" (ref. Alive 2007): o entorno
//! é silhueta quase preta; cor = luz saturada pontual (lâmpadas,
//! janelas, filetes), nunca albedo pastel. Albedos bem baixos para
//! o wash/luar desenhar só arestas e especular; emissivo HDR só em
//! fontes pequenas. Elemento medíocre visível é pior que ausência:
//! planeta recuado/alto/menor, flora baixa e afastada da pista.
//!
//! Direção de arte: noite profunda, cores dessaturadas e materiais
//! físicos (PBR) reagindo ao luar + wash do palco que já existem na
//! cena. O brilho HDR fica reservado para fontes de luz pontuais de
//! verdade (lâmpadas de parque, faróis, beacons, janelas), em vez de
//! superfícies inteiras emissivas chapadas. Todas as texturas são
//! procedurais (ruído fractal/value-noise gerado em código, sem
//! assets binários): bandas e tempestades do planeta, nebulosa com
//! faixas de poeira, aurora em fitas, rocha estratificada, grama/
//! terra pisada, pista desgastada, painéis metálicos e janelas.
//!
//! Regras do projeto respeitadas:
//! - NENHUMA luz dinâmica nova: só materiais (emissivo contido +
//!   PBR iluminado pelas luzes existentes).
//! - Estrutura rígida: nada escala nem pulsa com a música. Animações
//!   ambientes lentas em tempo de parede (deriva, flutuação, órbitas,
//!   carrinho da montanha-russa, scroll de UV da aurora/cachoeiras).
//! - Performance: meshes e materiais compartilhados (o Bevy agrupa
//!   em draws instanciados); ~10 materiais animados no total.
//! - Névoa de distância: materiais do entorno médio/distante têm
//!   `fog_enabled` (padrão) para fundir com a `DistanceFog` da câmera;
//!   só o céu profundo (planeta/nebulosa/aurora, além do fim da
//!   névoa) fica sem fog. Camadas de névoa baixa (billboards
//!   translúcidos com fbm) integram bases de torres/montanha-russa.
//! - Chão: overlays texturizados finos sobre o gramado/pista do
//!   main.rs (que continuam como base), com poças reflexivas
//!   (roughness ~0.05, especular das luzes existentes).
//!
//! Integração (main.rs): `mod scenery;` + `scenery::SceneryPlugin`.
//! Usa `crate::meshkit` (lathe/ribbon/arc_tube) — já declarado no
//! main.rs. Nada mais é necessário.

use bevy::math::Affine2;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};

use crate::meshkit::{self, Normals, RibbonOrientation, RibbonOptions};

// ================= plugin =================

pub struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_scenery)
            .add_systems(Update, (animate_scenery, animate_materials));
    }
}

// ================= componentes / recursos =================

/// Uma única componente de animação ambiente para tudo que se move no
/// cenário (evita conflitos de Query entre vários `&mut Transform`).
#[derive(Component, Clone, Copy)]
enum SceneryAnim {
    /// Planeta: rotação lenta em Y com inclinação fixa do eixo. O
    /// terminador vem da luz direcional existente (material PBR),
    /// então ele NÃO gira junto com a textura.
    Planet,
    /// Camada de nuvens do planeta: gira um pouco mais rápido.
    PlanetClouds,
    /// Anéis do planeta: precessão quase imperceptível (a textura
    /// radial também orbita devagar via scroll de UV).
    PlanetRing,
    /// Lua rochosa orbitando o planeta.
    Moon {
        radius: f32,
        speed: f32,
        phase: f32,
        tilt: f32,
    },
    /// Plano de nebulosa derivando lateralmente bem devagar.
    Nebula { base: Vec3, phase: f32 },
    /// Fita de aurora inteira balançando devagar (a ondulação fina
    /// vem do scroll de UV da textura de raios).
    Aurora { base: Vec3, phase: f32 },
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
    /// Camada de névoa baixa derivando lateralmente.
    Mist { base: Vec3, phase: f32 },
}

/// Material emissivo compartilhado que respira devagar (flora,
/// aurora, lanternas) ou pisca (beacon de antena, `sharp`).
struct PulseMat {
    mat: Handle<StandardMaterial>,
    base: [f32; 3],
    phase: f32,
    speed: f32,
    amp: f32,
    sharp: bool,
}

/// Materiais com scroll lento de UV (aurora, anéis, cachoeiras).
struct UvScroll {
    mat: Handle<StandardMaterial>,
    speed: Vec2,
}

#[derive(Resource, Default)]
struct AnimatedMats {
    pulses: Vec<PulseMat>,
    scrolls: Vec<UvScroll>,
}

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
// Emissivos HDR contidos e dessaturados (antes: 2.4+ saturado em
// superfícies inteiras = cartoon). O bloom agora nasce das lâmpadas
// pontuais (bulb_*, ~2.6) e dos orbes pequenos, não das paredes.
// Saturado e um pouco mais alto que antes: com o albedo quase
// preto (ver glow_material), isto é LUZ (filete/ponto), não tinta.
const GLOW: [[f32; 3]; 5] = [
    [1.00, 0.18, 0.66], // 0 magenta-violeta (borda do disco)
    [0.08, 0.72, 1.05], // 1 ciano profundo
    [0.48, 0.22, 1.10], // 2 violeta cósmico
    [1.35, 0.62, 0.15], // 3 âmbar quente (eco do disco)
    [0.10, 0.88, 0.60], // 4 teal profundo (sem menta pastel)
];
// Recuado, alto e à esquerda: presença de fundo fora do
// enquadramento principal do palco (antes (-80, 64, -150), r=26).
// Rebaixado p/ esquerda e menor: corpo de fundo, sem competir
// com o buraco negro no centro (~(0,80,-155)). z=-172 fica à
// frente do backdrop do céu (z=-178, main.rs) e atrás do BH.
const PLANET_POS: Vec3 = Vec3::new(-112.0, 70.0, -172.0);

// ================= ruído procedural =================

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

fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

fn smoothstep(a: f32, b: f32, t: f32) -> f32 {
    let t = clamp01((t - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * clamp01(t)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = clamp01(t);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale3(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn to_rgba(c: [f32; 3], a: f32) -> [u8; 4] {
    [
        (clamp01(c[0]) * 255.0) as u8,
        (clamp01(c[1]) * 255.0) as u8,
        (clamp01(c[2]) * 255.0) as u8,
        (clamp01(a) * 255.0) as u8,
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

fn lattice(ix: i32, iy: i32, seed: u32) -> f32 {
    hash01(
        (ix as u32).wrapping_mul(374_761_393)
            ^ (iy as u32).wrapping_mul(668_265_263)
            ^ seed.wrapping_mul(974_634_211),
    )
}

/// Value noise suave. `period > 0` torna o ruído tileável nesse eixo
/// de grade (texturas que repetem/rolam sem costura).
fn vnoise(x: f32, y: f32, seed: u32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let wrap = |i: i32| {
        if period > 0 {
            i.rem_euclid(period)
        } else {
            i
        }
    };
    let a = lattice(wrap(xi), wrap(yi), seed);
    let b = lattice(wrap(xi + 1), wrap(yi), seed);
    let c = lattice(wrap(xi), wrap(yi + 1), seed);
    let d = lattice(wrap(xi + 1), wrap(yi + 1), seed);
    mix(mix(a, b, u), mix(c, d, u), v)
}

/// FBM (fractal browniano) 0..~1. Coordenadas em "ciclos": com
/// `period` = ciclos-base, o resultado repete a cada `period` em x.
fn fbm(x: f32, y: f32, seed: u32, octaves: u32, period: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0f32;
    let mut norm = 0.0;
    for o in 0..octaves {
        let p = if period > 0 {
            (period as f32 * freq) as i32
        } else {
            0
        };
        sum += amp * vnoise(x * freq, y * freq, seed + o * 101, p);
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

// ================= texturas procedurais: céu =================

/// Planeta gasoso cinematográfico: bandas dessaturadas deformadas
/// por FBM (domain warp), turbulência fina, tempestades ovais com
/// anéis espirais e colar claro, polos gelados com capuz escuro.
/// O terminador NÃO é pintado: vem da luz direcional no material
/// PBR (emissivo baixo só levanta o lado noturno do preto absoluto).
fn planet_texture() -> Image {
    // paradas das bandas, polo → equador (espelhado depois)
    // Bandas profundas e dessaturadas (~0.25x do pastel anterior):
    // o planeta lê como massa escura com faixas, não como desenho.
    // Corpo frio violeta/azul-profundo com duas faixas âmbar
    // gastas (luz do disco batendo na atmosfera), nunca pastel.
    let stops: [[f32; 3]; 8] = [
        [0.13, 0.16, 0.24], // polo gelado violeta-azulado
        [0.025, 0.07, 0.15], // azul profundo
        [0.075, 0.05, 0.16], // violeta
        [0.17, 0.12, 0.075], // âmbar gasto escuro
        [0.13, 0.05, 0.13], // magenta-violeta profundo
        [0.035, 0.075, 0.16], // ciano-azul profundo
        [0.10, 0.085, 0.17], // lavanda violeta escura
        [0.185, 0.135, 0.085], // equador âmbar tênue (a mais clara)
    ];
    make_image(1024, 512, |x, y| {
        let u = x as f32 / 1024.0;
        let v = y as f32 / 512.0;
        // warp fractal das bandas + cisalhamento zonal
        let warp = (fbm(u * 6.0, v * 3.0, 7, 4, 6) - 0.5) * 0.055
            + (u * TAU * 3.0 + v * 7.0).sin() * 0.006;
        let band = ((v + warp) * 2.0 - 1.0).abs(); // 0 equador, 1 polo
        let f = band * (stops.len() - 1) as f32;
        let i = (f.floor() as usize).min(stops.len() - 2);
        let mut c = mix3(stops[i], stops[i + 1], smoothstep(0.15, 0.85, f.fract()));
        // turbulência: detalhe fractal esticado na horizontal
        let turb = fbm(u * 28.0, v * 90.0, 21, 4, 28);
        let detail = fbm(u * 90.0, v * 160.0, 33, 3, 90);
        c = scale3(c, 0.70 + turb * 0.38 + (detail - 0.5) * 0.12);
        // estrias finas dentro das faixas
        let streak = 0.96 + 0.04 * (v * 420.0 + (u * TAU * 5.0).sin() * 3.0).sin();
        c = scale3(c, streak);
        // tempestades ovais com espiral (grande + uma menor)
        for (cu, cv, ru, rv, strength) in [
            (0.68f32, 0.60f32, 0.085f32, 0.075f32, 1.0f32),
            (0.24, 0.36, 0.045, 0.040, 0.7),
        ] {
            let du = (u - cu) / ru;
            let dv = (v - cv) / rv;
            let d = (du * du + dv * dv).sqrt();
            if d < 1.6 {
                let ang = dv.atan2(du);
                let spiral = 0.5 + 0.5 * (d * 14.0 - ang * 2.0).sin();
                let body = smoothstep(1.0, 0.55, d) * strength;
                let storm = mix3([0.22, 0.10, 0.10], [0.34, 0.20, 0.10], spiral);
                c = mix3(c, storm, body * 0.85);
                // colar claro ao redor da tempestade
                let collar = smoothstep(1.45, 1.05, d) * smoothstep(0.75, 1.05, d);
                c = mix3(c, [0.22, 0.18, 0.24], collar * 0.18 * strength);
            }
        }
        // capuz polar escuro + véu auroral sutil no polo norte
        let polar = smoothstep(0.86, 1.0, band);
        c = mix3(c, [0.04, 0.05, 0.13], polar * 0.65);
        let aurora_veil = smoothstep(0.80, 0.93, band) * smoothstep(1.0, 0.95, band);
        c = mix3(c, [0.10, 0.06, 0.24], aurora_veil * 0.12);
        to_rgba(c, 1.0)
    })
}

/// Nuvens altas do planeta: véus esticados com alfa fractal, numa
/// esfera um fio maior girando em velocidade própria (parallax).
fn planet_clouds_texture() -> Image {
    make_image(512, 256, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 256.0;
        let n = fbm(u * 10.0, v * 42.0, 55, 4, 10);
        let band_mask = smoothstep(0.0, 0.18, v) * smoothstep(1.0, 0.82, v);
        let alpha = smoothstep(0.55, 0.85, n) * 0.26 * band_mask;
        to_rgba([0.24, 0.26, 0.44], alpha)
    })
}

/// Anéis: textura radial (v = raio interno→externo no lathe) com
/// dezenas de bandas finas, divisão escura tipo Cassini, bordas que
/// somem em gradiente, grumos azimutais e o setor de sombra do
/// planeta sobre o anel. RGB pré-multiplicado pelo alfa.
fn ring_texture() -> Image {
    make_image(1024, 128, |x, y| {
        let u = x as f32 / 1024.0;
        let v = y as f32 / 128.0; // 0 = borda interna, 1 = externa
        // perfil radial: sobe, platô com bandas, divisão, cai
        let envelope = smoothstep(0.0, 0.16, v) * smoothstep(1.0, 0.72, v);
        let cassini = 1.0 - 0.85 * (-((v - 0.62) / 0.035).powi(2)).exp();
        let inner_faint = 0.35 + 0.65 * smoothstep(0.05, 0.30, v);
        let bands = 0.72
            + 0.28 * (v * 190.0 + fbm(u * 8.0, v * 6.0, 71, 3, 8) * 9.0).sin();
        let clumps = 0.80 + 0.40 * fbm(u * 72.0, v * 5.0, 73, 3, 72);
        let mut alpha = envelope * cassini * inner_faint * bands * clumps;
        alpha = clamp01(alpha) * 0.48;
        // cor: poeira âmbar por dentro (perto do planeta/disco),
        // gelo violeta-azulado por fora
        let mut c = mix3([0.34, 0.24, 0.14], [0.16, 0.20, 0.44], smoothstep(0.3, 1.0, v));
        c = scale3(c, 0.75 + bands * 0.35);
        // sombra do planeta projetada no anel (setor azimutal suave)
        let du = (u - 0.70).abs().min(1.0 - (u - 0.70).abs());
        let shadow = smoothstep(0.16, 0.05, du) * smoothstep(0.1, 0.45, v);
        c = scale3(c, 1.0 - shadow * 0.75);
        alpha *= 1.0 - shadow * 0.45;
        to_rgba(scale3(c, alpha), alpha)
    })
}

/// Lua rochosa: regolito fractal + crateras com borda clara.
fn moon_texture() -> Image {
    make_image(256, 128, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 128.0;
        let n = fbm(u * 14.0, v * 7.0, 91, 5, 14);
        let maria = smoothstep(0.55, 0.75, fbm(u * 5.0, v * 3.0, 93, 3, 5));
        let mut c = mix3([0.14, 0.14, 0.20], [0.055, 0.06, 0.11], maria);
        c = scale3(c, 0.78 + n * 0.45);
        // crateras determinísticas
        for i in 0..26u32 {
            let cu = hash01(500 + i * 3);
            let cv = 0.15 + 0.7 * hash01(501 + i * 3);
            let r = 0.012 + 0.035 * hash01(502 + i * 3);
            let du = (u - cu).abs().min(1.0 - (u - cu).abs()) * 2.0;
            let dv = v - cv;
            let d = (du * du + dv * dv).sqrt() / r;
            if d < 1.4 {
                let bowl = smoothstep(1.0, 0.4, d);
                let rim = smoothstep(1.35, 1.0, d) * smoothstep(0.7, 1.0, d);
                c = scale3(c, 1.0 - bowl * 0.35 + rim * 0.30);
            }
        }
        to_rgba(c, 1.0)
    })
}

/// Nebulosa profunda: FBM com domain warp, faixas de poeira escura
/// recortando o brilho, rampa de cor índigo→violeta→destaque só nos
/// picos de densidade, estrelas embutidas. RGB pré-multiplicado.
fn nebula_texture(seed: u32, hue_a: [f32; 3], hue_b: [f32; 3], hue_hot: [f32; 3]) -> Image {
    make_image(512, 256, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 256.0;
        // domain warp: distorce o campo antes de amostrar a densidade
        let wx = fbm(u * 3.0, v * 2.0, seed, 4, 0) - 0.5;
        let wy = fbm(u * 3.0 + 5.2, v * 2.0 + 1.3, seed + 17, 4, 0) - 0.5;
        let density = fbm(u * 5.0 + wx * 1.6, v * 3.2 + wy * 1.2, seed + 31, 5, 0);
        let detail = fbm(u * 14.0 + wx * 2.0, v * 9.0, seed + 47, 4, 0);
        // poeira escura: segundo campo subtrai do brilho
        let dust = smoothstep(0.46, 0.72, fbm(u * 4.0 + 9.1, v * 2.6, seed + 61, 4, 0));
        let mut glow = smoothstep(0.54, 0.98, density * 0.75 + detail * 0.35);
        glow *= 1.0 - dust * 0.93;
        // fade elíptico nas bordas do plano
        let edge = (1.0 - ((u - 0.5) * 2.0).powi(2)).max(0.0)
            * (1.0 - ((v - 0.5) * 2.0).powi(2)).max(0.0);
        let alpha = clamp01(glow * 1.15) * edge.powf(0.65);
        // cor: base profunda, meio violeta, pico quente só no núcleo
        let t = fbm(u * 2.5, v * 1.8, seed + 77, 3, 0);
        let mut c = mix3(hue_a, hue_b, t);
        c = mix3(c, hue_hot, smoothstep(0.72, 0.98, glow) * 0.7);
        c = scale3(c, 0.10 + glow * 0.50);
        // estrelinhas dentro da nebulosa (tamanhos variados)
        let star = hash01(x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed);
        let boost = if star > 0.9993 {
            0.55
        } else if star > 0.9982 {
            0.24
        } else {
            0.0
        };
        to_rgba(
            [
                c[0] * alpha + boost,
                c[1] * alpha + boost,
                c[2] * alpha + boost * 1.05,
            ],
            alpha.max(boost),
        )
    })
}

/// Cortina de aurora (tileável em u p/ scroll): borda inferior
/// brilhante e definida, raios verticais fractais, gradiente de cor
/// menta → petróleo → violeta no topo que some. Linha 0 = base da
/// cortina (v=0 da fita), última linha = topo.
fn aurora_texture() -> Image {
    make_image(512, 256, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 256.0; // 0 base, 1 topo
        // raios: ruído muito esticado na vertical, tileável em u
        let rays = fbm(u * 64.0, v * 1.5, 131, 4, 64);
        let rays_fine = fbm(u * 160.0, v * 3.0, 137, 3, 160);
        let ray_k = 0.45 + rays * 0.75 + (rays_fine - 0.5) * 0.35;
        // perfil vertical: pico na base, cauda longa para cima
        let base_edge = (-v * 9.0).exp();
        let body = (-v * 2.6).exp() * smoothstep(0.0, 0.06, v);
        let alpha = clamp01((base_edge * 0.55 + body * 0.28) * ray_k);
        // Aurora casando com o BH: base ciano profundo com um
        // beijo âmbar na borda inferior, corpo azul-violeta e
        // topo violeta que some no preto (sem verde-menta).
        let mut c = mix3([0.02, 0.42, 0.42], [0.05, 0.16, 0.44], smoothstep(0.05, 0.45, v));
        c = mix3(c, [0.20, 0.05, 0.42], smoothstep(0.45, 0.95, v));
        c = mix3(c, [0.45, 0.22, 0.05], base_edge * 0.22);
        c = scale3(c, 0.46 + base_edge * 0.55);
        to_rgba(scale3(c, alpha), alpha)
    })
}

/// Névoa baixa: baforadas fractais com alfa que some em todas as
/// bordas (billboard de integração na base das estruturas).
fn mist_texture() -> Image {
    make_image(256, 128, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 128.0;
        let n = fbm(u * 6.0, v * 2.5, 151, 4, 0);
        let edge = smoothstep(0.0, 0.25, u)
            * smoothstep(1.0, 0.75, u)
            * smoothstep(0.0, 0.35, v)
            * smoothstep(1.0, 0.55, v);
        let alpha = clamp01((n - 0.38) * 1.5) * edge * 0.30;
        to_rgba(scale3([0.16, 0.12, 0.34], alpha), alpha)
    })
}

// ================= texturas procedurais: chão e materiais =================

/// Rocha estratificada (tileável): camadas sedimentares deformadas,
/// fraturas escuras (ridged noise), variação mineral ardósia/violeta/
/// marrom-acinzentado e grão fino. Serve ilhas, portais e bases.
fn rock_texture() -> Image {
    make_image(512, 512, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 512.0;
        let warp = (fbm(u * 4.0, v * 4.0, 201, 4, 4) - 0.5) * 0.10;
        let strata = 0.5 + 0.5 * ((v + warp) * 20.0).sin();
        let mineral = fbm(u * 7.0, v * 7.0, 203, 5, 7);
        let mut c = mix3([0.036, 0.032, 0.068], [0.080, 0.070, 0.118], mineral);
        c = mix3(c, [0.10, 0.072, 0.048], smoothstep(0.6, 0.85, fbm(u * 5.0, v * 5.0, 207, 3, 5)) * 0.55);
        c = scale3(c, 0.82 + strata * 0.30);
        // fraturas: linhas onde o ruído cruza 0.5
        let ridge = fbm(u * 9.0, v * 9.0, 211, 4, 9);
        let crack = smoothstep(0.035, 0.0, (ridge - 0.5).abs());
        c = scale3(c, 1.0 - crack * 0.55);
        // grão + musgo luminoso sutil nas reentrâncias
        let grain = hash01(x.wrapping_mul(19_873) ^ y.wrapping_mul(7_919));
        c = scale3(c, 0.92 + grain * 0.16);
        let moss = smoothstep(0.68, 0.9, fbm(u * 11.0, v * 11.0, 213, 3, 11));
        c = mix3(c, [0.02, 0.07, 0.10], moss * 0.30);
        to_rgba(c, 1.0)
    })
}

/// Topo das ilhas: grama alienígena escura com pontos bioluminescentes
/// contidos (o emissivo do material usa a mesma textura em ~0.35,
/// então só os pontos acendem de verdade).
fn island_grass_texture() -> Image {
    make_image(256, 256, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 256.0;
        let n = fbm(u * 12.0, v * 12.0, 231, 5, 12);
        let mut c = mix3([0.006, 0.022, 0.030], [0.014, 0.048, 0.058], n);
        // lâminas: ruído fino vertical
        let blade = fbm(u * 90.0, v * 24.0, 233, 2, 90);
        c = scale3(c, 0.85 + blade * 0.4);
        // pontos de luz (células raras)
        let cell = hash01((x / 3).wrapping_mul(31_337) ^ (y / 3).wrapping_mul(17_171));
        if cell > 0.992 {
            c = mix3(c, [0.35, 0.95, 1.0], 0.9); // ciano
        } else if cell > 0.988 {
            c = mix3(c, [1.0, 0.68, 0.30], 0.85); // âmbar
        } else if cell > 0.984 {
            c = mix3(c, [0.62, 0.35, 1.0], 0.85); // violeta
        }
        to_rgba(c, 1.0)
    })
}

/// Entorno (overlay 340×340 centrado em (0,-20)): gramado noturno
/// com manchas de terra, área pisada em volta da pista, cascalho
/// atrás do palco, faixas de caminho nas entradas laterais e
/// escurecimento com a distância (ajuda a névoa a fechar o quadro).
/// Pintura genérica de propósito: os caminhos exatos são geometria.
fn ground_texture() -> Image {
    make_image(768, 768, |x, y| {
        let u = x as f32 / 768.0;
        let v = y as f32 / 768.0;
        let n = fbm(u * 16.0, v * 16.0, 251, 5, 0);
        let patch = fbm(u * 5.0, v * 5.0, 253, 4, 0);
        // Gramado noturno tingido de violeta-azul (reflexo tênue
        // do céu cósmico), não verde de parque diurno.
        let mut c = mix3([0.006, 0.010, 0.016], [0.011, 0.017, 0.027], n);
        // manchas de terra seca âmbar-acinzentada
        let dirt = smoothstep(0.58, 0.80, patch);
        c = mix3(c, [0.021, 0.015, 0.012], dirt * 0.75);
        // faixas de corte do gramado (bem sutis, diagonais)
        let mow = 0.5 + 0.5 * ((u + v * 0.35) * 90.0).sin();
        c = scale3(c, 0.96 + mow * 0.07);
        // área pisada/desgastada em volta da pista (elipse central)
        let du = (u - 0.5) / 0.20;
        let dv = (v - 0.56) / 0.16;
        let worn = smoothstep(1.25, 0.75, (du * du + dv * dv).sqrt());
        c = mix3(c, [0.016, 0.014, 0.020], worn * 0.65);
        // cascalho atrás do palco + caminhos das entradas
        let backstage = smoothstep(0.40, 0.44, v) * smoothstep(0.50, 0.46, v)
            * smoothstep(0.36, 0.42, u) * smoothstep(0.64, 0.58, u);
        c = mix3(c, [0.013, 0.012, 0.019], backstage * 0.8);
        for path_v in [0.506f32, 0.594] {
            let path = smoothstep(0.016, 0.008, (v - path_v).abs())
                * smoothstep(0.30, 0.38, (u - 0.5).abs());
            c = mix3(c, [0.020, 0.016, 0.014], path * 0.7);
        }
        // grão/cascalho fino + escurecimento radial
        let grain = hash01(x.wrapping_mul(27_383) ^ y.wrapping_mul(11_557));
        c = scale3(c, 0.88 + grain * 0.24);
        let r = ((u - 0.5).powi(2) + (v - 0.52).powi(2)).sqrt();
        c = scale3(c, 1.0 - smoothstep(0.28, 0.68, r) * 0.78);
        to_rgba(c, 1.0)
    })
}

/// Pista (overlay 72×56 sobre o dancefloor do main.rs): terra
/// compactada e placas com juntas, manchas de umidade, rachaduras,
/// confete gasto e desgaste de passagem. Sem grade neon: o reflexo
/// vem das poças (geometria) e do especular do wash.
fn pista_texture() -> Image {
    make_image(768, 576, |x, y| {
        let u = x as f32 / 768.0;
        let v = y as f32 / 576.0;
        let n = fbm(u * 14.0, v * 11.0, 271, 5, 0);
        let mut c = mix3([0.014, 0.011, 0.023], [0.027, 0.022, 0.038], n);
        // manchas de terra/umidade
        let stain = smoothstep(0.55, 0.82, fbm(u * 6.0, v * 5.0, 273, 4, 0));
        c = mix3(c, [0.011, 0.010, 0.009], stain * 0.7);
        let damp = smoothstep(0.60, 0.85, fbm(u * 4.0 + 7.0, v * 3.0, 277, 3, 0));
        c = mix3(c, [0.009, 0.008, 0.020], damp * 0.65);
        // placas: juntas escuras a cada ~4,5 m com variação por placa
        let px = (u * 16.0).fract();
        let py = (v * 12.0).fract();
        let seam = smoothstep(0.035, 0.012, px.min(1.0 - px).min(py.min(1.0 - py)));
        let slab_id = hash01(((u * 16.0) as u32).wrapping_mul(9_973) ^ ((v * 12.0) as u32).wrapping_mul(6_157));
        c = scale3(c, (0.92 + slab_id * 0.16) * (1.0 - seam * 0.55));
        // rachaduras finas
        let ridge = fbm(u * 18.0, v * 14.0, 281, 4, 0);
        let crack = smoothstep(0.02, 0.0, (ridge - 0.5).abs());
        c = scale3(c, 1.0 - crack * 0.4);
        // desgaste central (fluxo da multidão) mais claro e liso
        let du = (u - 0.5) / 0.42;
        let dv = (v - 0.5) / 0.40;
        let traffic = smoothstep(1.1, 0.5, (du * du + dv * dv).sqrt());
        c = mix3(c, [0.034, 0.028, 0.043], traffic * 0.35);
        // confete gasto: pontinhos de cor dessaturada
        let conf = hash01(x.wrapping_mul(41_771) ^ y.wrapping_mul(29_357));
        if conf > 0.9986 {
            let palette = [[0.15, 0.05, 0.18], [0.04, 0.12, 0.19], [0.18, 0.11, 0.03]];
            c = palette[(conf * 997.0) as usize % 3];
        }
        let grain = hash01(x.wrapping_mul(13_103) ^ y.wrapping_mul(5_269));
        c = scale3(c, 0.90 + grain * 0.20);
        to_rgba(c, 1.0)
    })
}

/// Painel metálico (tileável): escovado vertical, juntas de chapa,
/// rebites, escorrimento de ferrugem/poeira e arranhões. Base
/// neutra: a cor vem do `base_color` de cada material.
fn metal_panel_texture() -> Image {
    make_image(256, 256, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 256.0;
        let brushed = fbm(u * 120.0, v * 6.0, 301, 3, 120);
        let mut c = scale3([0.27, 0.28, 0.40], 0.75 + brushed * 0.40);
        // juntas de chapa (grade 2×2)
        let px = (u * 2.0).fract();
        let py = (v * 2.0).fract();
        let seam = smoothstep(0.02, 0.006, px.min(1.0 - px).min(py.min(1.0 - py)));
        c = scale3(c, 1.0 - seam * 0.45);
        // rebites nos cantos das chapas
        let rx = (u * 2.0).fract();
        let ry = (v * 2.0).fract();
        for (cx, cy) in [(0.06, 0.06), (0.94, 0.06), (0.06, 0.94), (0.94, 0.94)] {
            let d = ((rx - cx).powi(2) + (ry - cy).powi(2)).sqrt();
            c = scale3(c, 1.0 + smoothstep(0.035, 0.015, d) * 0.35);
        }
        // escorrimento vertical de sujeira/ferrugem
        let streak = smoothstep(0.62, 0.9, fbm(u * 26.0, v * 2.0, 307, 3, 26));
        c = mix3(c, [0.16, 0.10, 0.06], streak * 0.35 * v);
        // arranhões claros raros
        let scratch = hash01(x.wrapping_mul(7_919) ^ (y / 7).wrapping_mul(104_729));
        if scratch > 0.997 {
            c = scale3(c, 1.35);
        }
        to_rgba(c, 1.0)
    })
}

/// Janelas das torres (só emissivo; fundo preto): grade de janelas
/// acesas quentes/frias em ~1/3 das células, andares escuros e
/// variação de intensidade — cidade/parque real, não parede neon.
fn windows_texture(seed: u32) -> Image {
    make_image(256, 512, |x, y| {
        let col = x / 32;
        let row = y / 32;
        let lx = (x % 32) as f32 / 32.0;
        let ly = (y % 32) as f32 / 32.0;
        let in_window = lx > 0.22 && lx < 0.78 && ly > 0.28 && ly < 0.72;
        if !in_window {
            return [0, 0, 0, 255];
        }
        let h = hash01(seed ^ col.wrapping_mul(9_973) ^ row.wrapping_mul(6_157));
        let floor_dark = hash01(seed + 5 ^ row.wrapping_mul(3_307)) > 0.68;
        if h > 0.20 || floor_dark {
            // janela apagada: vidro quase preto azulado
            return to_rgba([0.014, 0.018, 0.048], 1.0);
        }
        let warm = hash01(seed + 9 ^ col.wrapping_mul(1_297) ^ row.wrapping_mul(7_919)) > 0.38;
        let k = 0.70 + 0.60 * hash01(seed + 13 ^ col.wrapping_mul(2_711) ^ row.wrapping_mul(4_099));
        // persiana: metade inferior mais escura em algumas janelas
        let blind = if h < 0.12 && ly > 0.5 { 0.45 } else { 1.0 };
        let c = if warm {
            [1.0, 0.66, 0.34] // âmbar de parque
        } else {
            [0.55, 0.72, 1.0] // ciano-violeta frio
        };
        to_rgba(scale3(c, k * blind), 1.0)
    })
}

/// Papel de lanterna: nervuras verticais, gradiente quente com
/// núcleo claro e bordas sombreadas (a cor final vem do tinte).
fn lantern_paper_texture() -> Image {
    make_image(128, 128, |x, y| {
        let u = x as f32 / 128.0;
        let v = y as f32 / 128.0;
        let ribs = 0.82 + 0.18 * (u * TAU * 14.0).sin().abs();
        let core = (-((v - 0.5) / 0.34).powi(2)).exp();
        let shade = (0.30 + core * 0.62) * ribs;
        // Quase neutro quente: o tinte do material manda (âmbar/
        // violeta/ciano) sem o papel empurrar tudo p/ laranja.
        let c = mix3([0.92, 0.72, 0.52], [1.0, 0.92, 0.80], core);
        to_rgba(scale3(c, shade), 1.0)
    })
}

/// Capuz de cogumelo (lathe; v = arco do perfil): guelras radiais
/// embaixo, aro luminoso na borda, topo profundo com manchas claras.
/// Neutro de propósito: tinte + emissivo vêm do material.
fn mushroom_cap_texture() -> Image {
    make_image(256, 256, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 256.0; // 0 = centro das guelras, 1 = topo
        if v < 0.40 {
            // guelras: lâminas radiais claras/escuras
            let gill = 0.55 + 0.45 * (u * TAU * 48.0).sin().abs();
            let c = scale3([0.30, 0.24, 0.18], gill * (0.5 + v));
            return to_rgba(c, 1.0);
        }
        if v < 0.52 {
            // aro da borda: faixa mais clara (translucidez fake)
            let k = smoothstep(0.40, 0.46, v) * smoothstep(0.52, 0.46, v);
            return to_rgba(scale3([0.38, 0.32, 0.38], 0.45 + k * 0.45), 1.0);
        }
        // topo: base média com manchas e grão
        let spots = smoothstep(0.62, 0.8, fbm(u * 10.0, v * 5.0, 401, 4, 10));
        let mut c = mix3([0.07, 0.06, 0.12], [0.30, 0.26, 0.34], spots * 0.8);
        let grain = fbm(u * 40.0, v * 20.0, 403, 3, 40);
        c = scale3(c, 0.88 + grain * 0.24);
        to_rgba(c, 1.0)
    })
}

/// Cachoeira das ilhas: filetes verticais que somem para baixo
/// (tileável em u; scroll de v faz a água cair). Linha 0 = topo.
fn waterfall_texture() -> Image {
    make_image(128, 256, |x, y| {
        let u = x as f32 / 128.0;
        let v = y as f32 / 256.0; // 0 topo, 1 base
        let threads = fbm(u * 36.0, v * 3.0, 421, 4, 36);
        let fall = fbm(u * 12.0, v * 14.0, 423, 3, 12);
        let mut alpha = smoothstep(0.42, 0.85, threads * 0.7 + fall * 0.45);
        alpha *= smoothstep(0.0, 0.10, v) * smoothstep(1.0, 0.55, v);
        alpha *= smoothstep(0.0, 0.18, u) * smoothstep(1.0, 0.82, u);
        let c = mix3([0.14, 0.26, 0.48], [0.28, 0.42, 0.66], fall);
        to_rgba(scale3(c, alpha), alpha * 0.45)
    })
}

// ================= meshes customizados =================

fn mesh_from(
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    flat: bool,
) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    if flat {
        mesh.duplicate_vertices();
        mesh.compute_flat_normals();
    } else {
        mesh.compute_smooth_normals();
    }
    mesh
}

/// Plano horizontal com UV conhecido (u: -x→+x, v: -z→+z) para os
/// overlays de chão. Normal +Y.
fn ground_plane(w: f32, d: f32) -> Mesh {
    let (hw, hd) = (w * 0.5, d * 0.5);
    mesh_from(
        vec![
            [-hw, 0.0, -hd],
            [hw, 0.0, -hd],
            [hw, 0.0, hd],
            [-hw, 0.0, hd],
        ],
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        vec![0, 2, 1, 0, 3, 2],
        false,
    )
}

/// Disco horizontal irregular (poças, topo das ilhas): borda com
/// raio modulado por ruído angular, UV planar repetido `uv_scale`×.
fn irregular_disc(seed: u32, uv_scale: f32) -> Mesh {
    let seg = 22usize;
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut uvs = vec![[0.5 * uv_scale, 0.5 * uv_scale]];
    for i in 0..seg {
        let a = i as f32 / seg as f32 * TAU;
        let r = 0.82 + 0.30 * vnoise(a.cos() * 1.6 + seed as f32, a.sin() * 1.6, seed, 0);
        let (x, z) = (a.cos() * r, a.sin() * r);
        positions.push([x, 0.0, z]);
        uvs.push([(x * 0.5 + 0.5) * uv_scale, (z * 0.5 + 0.5) * uv_scale]);
    }
    let mut indices = Vec::new();
    for i in 0..seg {
        let a = 1 + i as u32;
        let b = 1 + ((i + 1) % seg) as u32;
        indices.extend_from_slice(&[0, b, a]); // normal +Y
    }
    mesh_from(positions, uvs, indices, false)
}

/// Rocha de ilha flutuante: anéis empilhados com raio modulado por
/// ruído (silhueta irregular, nada de cone perfeito), normais
/// facetadas. Topo em y≈0.6 (r≈5.8), ponta em y≈-8.2.
fn island_rock(seed: u32) -> Mesh {
    // (y, raio-base) do topo para a ponta
    let rings: [(f32, f32); 8] = [
        (0.6, 5.8),
        (-0.6, 5.5),
        (-2.0, 4.7),
        (-3.4, 3.8),
        (-4.8, 2.9),
        (-6.0, 2.0),
        (-7.1, 1.15),
        (-8.2, 0.12),
    ];
    let seg = 20usize;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for (ri, (y, r_base)) in rings.iter().enumerate() {
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * TAU;
            // ruído angular contínuo (amostrado num círculo) + por anel
            let n = vnoise(
                a.cos() * 1.8 + seed as f32 * 0.37,
                a.sin() * 1.8 + ri as f32 * 0.85,
                seed,
                0,
            );
            let n2 = vnoise(a.cos() * 4.5, a.sin() * 4.5 + ri as f32 * 1.7, seed + 3, 0);
            let r = r_base * (0.78 + n * 0.42 + (n2 - 0.5) * 0.18);
            let yy = y + (n2 - 0.5) * 0.55 * (1.0 - ri as f32 / rings.len() as f32);
            positions.push([a.cos() * r, yy, a.sin() * r]);
            uvs.push([i as f32 / seg as f32 * 3.0, ri as f32 * 0.55]);
        }
    }
    let cols = (seg + 1) as u32;
    let mut indices = Vec::new();
    for ri in 0..(rings.len() - 1) as u32 {
        for i in 0..seg as u32 {
            let a = ri * cols + i;
            let b = a + 1;
            let c = a + cols;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    mesh_from(positions, uvs, indices, true)
}

/// Cristal facetado: octaedro alongado de 6 lados (ponta em cima e
/// embaixo, cintura no meio), normais flat. Altura total 2, raio 1.
fn crystal_mesh() -> Mesh {
    let seg = 6usize;
    let mut positions = vec![[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    let mut uvs = vec![[0.5, 1.0], [0.5, 0.0]];
    for i in 0..seg {
        let a = i as f32 / seg as f32 * TAU;
        let r = if i % 2 == 0 { 1.0 } else { 0.78 };
        positions.push([a.cos() * r, 0.12, a.sin() * r]);
        uvs.push([i as f32 / seg as f32, 0.55]);
    }
    let mut indices = Vec::new();
    for i in 0..seg {
        let a = 2 + i as u32;
        let b = 2 + ((i + 1) % seg) as u32;
        indices.extend_from_slice(&[0, b, a, 1, a, b]);
    }
    mesh_from(positions, uvs, indices, true)
}

// ================= kit de meshes/materiais compartilhados =================

struct Kit {
    // meshes unitários (escala via Transform)
    sphere: Handle<Mesh>,
    bulb: Handle<Mesh>, // esfera low-poly p/ lâmpadas pontuais
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    cuboid: Handle<Mesh>,
    torus: Handle<Mesh>,      // major 1, tubo 0.07
    torus_thin: Handle<Mesh>, // major 1, tubo 0.035
    cap: Handle<Mesh>,        // capuz de cogumelo (lathe, r≈1)
    crystal: Handle<Mesh>,
    island_rocks: [Handle<Mesh>; 3],
    island_top: Handle<Mesh>,
    puddle: Handle<Mesh>,
    // materiais
    glow: [Handle<StandardMaterial>; 5], // paleta contida, respirando
    bulb_warm: Handle<StandardMaterial>, // lâmpada de parque âmbar (HDR)
    bulb_cool: Handle<StandardMaterial>, // lâmpada fria
    beacon: Handle<StandardMaterial>,    // beacon vermelho de antena
    rock: Handle<StandardMaterial>,
    island_grass: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,      // aço galvanizado (trilhos/suportes)
    steel_dark: Handle<StandardMaterial>, // aço pintado escuro
    silhouette: Handle<StandardMaterial>, // estruturas distantes (com fog)
    tower: [Handle<StandardMaterial>; 2], // torres c/ janelas (2 seeds)
    stem: Handle<StandardMaterial>,       // caule da flora
    leaf: Handle<StandardMaterial>,       // folhagem alienígena profunda
    cap_mats: [Handle<StandardMaterial>; 5], // capuzes por cor da paleta
    lantern_paper: [Handle<StandardMaterial>; 3],
    runway: Handle<StandardMaterial>, // caminho de cascalho dos portais
    cart_body: [Handle<StandardMaterial>; 3],
    seat: Handle<StandardMaterial>,
    waterfall: Handle<StandardMaterial>,
}

/// Emissivo contido SEM `unlit`: a superfície ainda recebe luar/wash
/// e fog, então assenta na cena em vez de flutuar como adesivo neon.
fn glow_material(
    materials: &mut Assets<StandardMaterial>,
    rgb: [f32; 3],
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        // albedo ~8% do emissivo: corpo preto, cor só como luz
        base_color: Color::srgb(
            (rgb[0] * 0.08).min(1.0),
            (rgb[1] * 0.08).min(1.0),
            (rgb[2] * 0.08).min(1.0),
        ),
        emissive: LinearRgba::new(rgb[0], rgb[1], rgb[2], 1.0),
        perceptual_roughness: 0.40,
        ..default()
    })
}

/// Lâmpada pontual de parque: pequena, quente, HDR p/ bloom — é ela
/// (não a parede) que deve brilhar.
fn bulb_material(
    materials: &mut Assets<StandardMaterial>,
    rgb: [f32; 3],
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::new(rgb[0], rgb[1], rgb[2], 1.0),
        unlit: true,
        ..default()
    })
}

fn build_kit(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    anim: &mut AnimatedMats,
) -> Kit {
    let glow: [Handle<StandardMaterial>; 5] = std::array::from_fn(|i| {
        let mat = glow_material(materials, GLOW[i]);
        anim.pulses.push(PulseMat {
            mat: mat.clone(),
            base: GLOW[i],
            phase: i as f32 * 1.26,
            speed: 0.45,
            amp: 0.13,
            sharp: false,
        });
        mat
    });

    let rock_tex = images.add(rock_texture());
    let grass_tex = images.add(island_grass_texture());
    let panel_tex = images.add(metal_panel_texture());
    let cap_tex = images.add(mushroom_cap_texture());
    let paper_tex = images.add(lantern_paper_texture());
    let fall_tex = images.add(waterfall_texture());

    let beacon = bulb_material(materials, [3.4, 0.20, 0.14]);
    anim.pulses.push(PulseMat {
        mat: beacon.clone(),
        base: [3.4, 0.20, 0.14],
        phase: 0.0,
        speed: 1.15,
        amp: 1.0,
        sharp: true,
    });

    let waterfall = materials.add(StandardMaterial {
        base_color: Color::srgba(0.30, 0.42, 0.68, 0.55),
        base_color_texture: Some(fall_tex.clone()),
        emissive_texture: Some(fall_tex),
        emissive: LinearRgba::new(0.06, 0.14, 0.36, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    anim.scrolls.push(UvScroll {
        mat: waterfall.clone(),
        speed: Vec2::new(0.0, 0.55),
    });

    // capuz de cogumelo: perfil do centro das guelras ao topo
    let cap_profile: [(f32, f32); 8] = [
        (0.02, -0.16),
        (0.45, -0.20),
        (0.82, -0.14),
        (1.00, 0.02),
        (0.96, 0.20),
        (0.74, 0.44),
        (0.42, 0.62),
        (0.02, 0.72),
    ];

    // violeta / ciano profundo / âmbar (paleta do disco)
    let cart_colors = [[0.10, 0.03, 0.20], [0.02, 0.10, 0.20], [0.24, 0.12, 0.02]];

    Kit {
        sphere: meshes.add(Sphere::new(1.0).mesh().uv(20, 14)),
        bulb: meshes.add(Sphere::new(1.0).mesh().uv(10, 8)),
        cylinder: meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(14)),
        cone: meshes.add(Cone::new(1.0, 1.0).mesh().resolution(12)),
        cuboid: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        torus: meshes.add(Torus {
            minor_radius: 0.07,
            major_radius: 1.0,
        }),
        torus_thin: meshes.add(Torus {
            minor_radius: 0.035,
            major_radius: 1.0,
        }),
        cap: meshes.add(meshkit::lathe(&cap_profile, 22, Normals::Smooth)),
        crystal: meshes.add(crystal_mesh()),
        island_rocks: std::array::from_fn(|i| meshes.add(island_rock(601 + i as u32 * 37))),
        island_top: meshes.add(irregular_disc(701, 3.0)),
        puddle: meshes.add(irregular_disc(733, 1.0)),
        glow,
        bulb_warm: bulb_material(materials, [3.6, 1.80, 0.55]),
        bulb_cool: bulb_material(materials, [0.30, 1.70, 3.1]),
        beacon,
        rock: materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.24, 0.38),
            base_color_texture: Some(rock_tex.clone()),
            perceptual_roughness: 0.96,
            metallic: 0.0,
            cull_mode: None,
            double_sided: true,
            ..default()
        }),
        island_grass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.38, 0.42),
            base_color_texture: Some(grass_tex.clone()),
            emissive_texture: Some(grass_tex),
            emissive: LinearRgba::new(0.06, 0.14, 0.20, 1.0),
            perceptual_roughness: 1.0,
            cull_mode: None,
            double_sided: true,
            ..default()
        }),
        steel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.09, 0.10, 0.17),
            base_color_texture: Some(panel_tex.clone()),
            perceptual_roughness: 0.26,
            metallic: 0.88,
            ..default()
        }),
        steel_dark: materials.add(StandardMaterial {
            base_color: Color::srgb(0.030, 0.032, 0.055),
            base_color_texture: Some(panel_tex.clone()),
            perceptual_roughness: 0.52,
            metallic: 0.78,
            ..default()
        }),
        silhouette: materials.add(StandardMaterial {
            base_color: Color::srgb(0.014, 0.014, 0.032),
            base_color_texture: Some(panel_tex.clone()),
            emissive: LinearRgba::new(0.002, 0.002, 0.009, 1.0),
            perceptual_roughness: 0.72,
            metallic: 0.45,
            ..default()
        }),
        tower: std::array::from_fn(|i| {
            let win_tex = images.add(windows_texture(801 + i as u32 * 131));
            materials.add(StandardMaterial {
                base_color: Color::srgb(0.026, 0.028, 0.052),
                base_color_texture: Some(panel_tex.clone()),
                emissive_texture: Some(win_tex),
                emissive: LinearRgba::new(1.75, 1.45, 1.30, 1.0),
                uv_transform: Affine2::from_scale(Vec2::new(4.0, 2.0)),
                perceptual_roughness: 0.58,
                metallic: 0.55,
                ..default()
            })
        }),
        stem: materials.add(StandardMaterial {
            base_color: Color::srgb(0.040, 0.032, 0.058),
            emissive: LinearRgba::new(0.004, 0.002, 0.011, 1.0),
            perceptual_roughness: 0.92,
            ..default()
        }),
        leaf: materials.add(StandardMaterial {
            base_color: Color::srgb(0.006, 0.030, 0.034),
            emissive: LinearRgba::new(0.001, 0.024, 0.026, 1.0),
            perceptual_roughness: 0.85,
            ..default()
        }),
        cap_mats: std::array::from_fn(|i| {
            let c = GLOW[i];
            materials.add(StandardMaterial {
                base_color: Color::srgb(
                    (c[0] * 0.10).min(1.0),
                    (c[1] * 0.10).min(1.0),
                    (c[2] * 0.10).min(1.0),
                ),
                base_color_texture: Some(cap_tex.clone()),
                emissive_texture: Some(cap_tex.clone()),
                emissive: LinearRgba::new(c[0] * 0.18, c[1] * 0.18, c[2] * 0.18, 1.0),
                perceptual_roughness: 0.62,
                cull_mode: None,
                double_sided: true,
                ..default()
            })
        }),
        lantern_paper: std::array::from_fn(|i| {
            // âmbar / violeta-magenta / ciano profundo (luz, não papel pastel)
            let tint = [[1.0, 0.58, 0.22], [0.85, 0.30, 0.75], [0.22, 0.65, 0.95]][i];
            materials.add(StandardMaterial {
                base_color: Color::srgb(tint[0] * 0.30, tint[1] * 0.30, tint[2] * 0.30),
                base_color_texture: Some(paper_tex.clone()),
                emissive_texture: Some(paper_tex.clone()),
                emissive: LinearRgba::new(tint[0] * 1.15, tint[1] * 1.15, tint[2] * 1.15, 1.0),
                perceptual_roughness: 0.9,
                ..default()
            })
        }),
        runway: materials.add(StandardMaterial {
            base_color: Color::srgb(0.055, 0.05, 0.075),
            base_color_texture: Some(rock_tex),
            perceptual_roughness: 1.0,
            ..default()
        }),
        cart_body: std::array::from_fn(|i| {
            let c = cart_colors[i];
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                base_color_texture: Some(panel_tex.clone()),
                emissive: LinearRgba::new(c[0] * 0.05, c[1] * 0.05, c[2] * 0.05, 1.0),
                perceptual_roughness: 0.32,
                metallic: 0.55,
                ..default()
            })
        }),
        seat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.022, 0.020, 0.038),
            perceptual_roughness: 0.85,
            ..default()
        }),
        waterfall,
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

/// Segmento cilíndrico entre dois pontos (trilhos, suportes, cabos).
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

/// Lâmpada pontual pequena (esfera low-poly compartilhada).
fn put_bulb(commands: &mut Commands, kit: &Kit, mat: &Handle<StandardMaterial>, pos: Vec3, r: f32) {
    put(commands, &kit.bulb, mat, pos, Vec3::splat(r), Quat::IDENTITY);
}

// ================= spawn principal =================

fn spawn_scenery(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut anim = AnimatedMats::default();
    let kit = build_kit(&mut meshes, &mut materials, &mut images, &mut anim);

    spawn_sky(
        &mut commands,
        &kit,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut anim,
    );
    spawn_ground(&mut commands, &kit, &mut meshes, &mut materials, &mut images);
    spawn_islands(&mut commands, &kit);
    spawn_flora(&mut commands, &kit);
    let track = spawn_coaster(&mut commands, &kit);
    spawn_towers(&mut commands, &kit, &mut meshes);
    spawn_lanterns(&mut commands, &kit);
    spawn_portals(&mut commands, &kit, &mut meshes);

    commands.insert_resource(track);
    commands.insert_resource(anim);
}

// ---------- 1. céu profundo: nebulosa, aurora, planeta ----------

fn spawn_sky(
    commands: &mut Commands,
    kit: &Kit,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    anim: &mut AnimatedMats,
) {
    // ---- nebulosas em camadas (profundidade: 2 planos próximos
    // menores e mais densos sobre 3 véus distantes) ----
    // Nebulosa profunda e rica: violeta/azul-escuro como massa,
    // núcleo quente âmbar-violeta só nos picos (veios do disco).
    let nebula_tex = [
        images.add(nebula_texture(
            11,
            [0.035, 0.020, 0.12],
            [0.16, 0.05, 0.24],
            [0.42, 0.20, 0.16],
        )),
        images.add(nebula_texture(
            47,
            [0.010, 0.050, 0.13],
            [0.05, 0.10, 0.24],
            [0.12, 0.34, 0.42],
        )),
        images.add(nebula_texture(
            83,
            [0.08, 0.04, 0.11],
            [0.20, 0.09, 0.12],
            [0.48, 0.26, 0.10],
        )),
    ];
    // (centro, tamanho, textura, alfa). z entre o backdrop do céu
    // (z=-178) e o BH (z~-155): antes parte dos planos ficava
    // ATRÁS do backdrop e sumia. O plano central é o fundo
    // imediato do BH — véu violeta/âmbar atrás do disco, alfa
    // baixo p/ o preto do horizonte de eventos recortar nele.
    let nebulas: [(Vec3, Vec2, usize, f32); 6] = [
        (Vec3::new(0.0, 86.0, -174.0), Vec2::new(270.0, 125.0), 0, 0.15),
        (Vec3::new(-78.0, 92.0, -172.0), Vec2::new(220.0, 92.0), 0, 0.23),
        (Vec3::new(82.0, 98.0, -172.0), Vec2::new(210.0, 88.0), 1, 0.21),
        (Vec3::new(0.0, 128.0, -173.0), Vec2::new(300.0, 78.0), 0, 0.15),
        (Vec3::new(-132.0, 42.0, -170.0), Vec2::new(150.0, 68.0), 1, 0.17),
        (Vec3::new(134.0, 46.0, -171.0), Vec2::new(160.0, 70.0), 2, 0.16),
    ];
    for (i, (pos, size, tex, alpha)) in nebulas.into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, alpha),
            base_color_texture: Some(nebula_tex[tex].clone()),
            emissive_texture: Some(nebula_tex[tex].clone()),
            emissive: LinearRgba::new(0.13, 0.10, 0.18, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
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

    // ---- aurora: fitas contínuas (ribbon do meshkit) com textura
    // de raios rolando; 2 cortinas principais + 1 véu alto violeta ----
    let aurora_tex = images.add(aurora_texture());
    // (pontos de controle, largura, tinte emissivo, fase, scroll)
    let ribbons: [(Vec<Vec3>, f32, [f32; 3], f32, f32); 3] = [
        (
            vec![
                Vec3::new(-150.0, 104.0, -150.0),
                Vec3::new(-80.0, 114.0, -158.0),
                Vec3::new(-10.0, 108.0, -152.0),
                Vec3::new(60.0, 116.0, -160.0),
                Vec3::new(140.0, 106.0, -150.0),
            ],
            16.0,
            [0.02, 0.26, 0.30],
            0.0,
            0.016,
        ),
        (
            vec![
                Vec3::new(-140.0, 122.0, -162.0),
                Vec3::new(-60.0, 132.0, -168.0),
                Vec3::new(20.0, 126.0, -164.0),
                Vec3::new(95.0, 134.0, -170.0),
                Vec3::new(150.0, 124.0, -162.0),
            ],
            18.0,
            [0.14, 0.05, 0.32],
            2.4,
            -0.011,
        ),
        (
            vec![
                Vec3::new(-120.0, 90.0, -142.0),
                Vec3::new(-40.0, 96.0, -148.0),
                Vec3::new(40.0, 92.0, -144.0),
                Vec3::new(120.0, 98.0, -150.0),
            ],
            10.0,
            [0.06, 0.14, 0.34],
            4.1,
            0.022,
        ),
    ];
    for (points, width, emis, phase, scroll) in ribbons {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 1.0, 1.0, 0.24),
            base_color_texture: Some(aurora_tex.clone()),
            emissive_texture: Some(aurora_tex.clone()),
            emissive: LinearRgba::new(emis[0], emis[1], emis[2], 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            fog_enabled: false,
            ..default()
        });
        anim.pulses.push(PulseMat {
            mat: mat.clone(),
            base: emis,
            phase,
            speed: 0.22,
            amp: 0.30,
            sharp: false,
        });
        anim.scrolls.push(UvScroll {
            mat: mat.clone(),
            speed: Vec2::new(scroll, 0.0),
        });
        let mesh = meshkit::ribbon_along_curve_tapered(
            &points,
            |t| width * (0.25 + 0.75 * (t * PI).sin().powf(0.7)),
            RibbonOptions {
                samples_per_segment: 14,
                closed: false,
                orientation: RibbonOrientation::Vertical,
                uv_repeat: 3.0,
            },
        );
        commands.spawn((
            SceneryAnim::Aurora {
                base: Vec3::ZERO,
                phase,
            },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat),
            Transform::default(),
        ));
    }

    // ---- planeta gigante: PBR iluminado pelo luar (terminador
    // suave de verdade), emissivo baixo só p/ o lado noturno não
    // virar buraco preto; nuvens em camada própria; halo atmosférico
    // por esfera backside aditiva (rim no limbo) ----
    let planet_tex = images.add(planet_texture());
    let planet_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.50, 0.52, 0.66),
        base_color_texture: Some(planet_tex.clone()),
        emissive_texture: Some(planet_tex),
        emissive: LinearRgba::new(0.016, 0.014, 0.040, 1.0),
        perceptual_roughness: 0.92,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SceneryAnim::Planet,
        Mesh3d(meshes.add(Sphere::new(15.5).mesh().uv(56, 36))),
        MeshMaterial3d(planet_mat),
        Transform::from_translation(PLANET_POS),
    ));
    let cloud_tex = images.add(planet_clouds_texture());
    let cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.42, 0.44, 0.64, 0.50),
        base_color_texture: Some(cloud_tex.clone()),
        emissive_texture: Some(cloud_tex),
        emissive: LinearRgba::new(0.007, 0.008, 0.020, 1.0),
        perceptual_roughness: 1.0,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SceneryAnim::PlanetClouds,
        Mesh3d(meshes.add(Sphere::new(15.8).mesh().uv(48, 30))),
        MeshMaterial3d(cloud_mat),
        Transform::from_translation(PLANET_POS),
    ));
    // halo atmosférico: só o verso da esfera maior (anel no limbo)
    let halo_mat = materials.add(StandardMaterial {
        // rim violeta no limbo (o âmbar vem das faixas/anéis)
        base_color: Color::srgba(0.34, 0.30, 0.85, 0.06),
        emissive: LinearRgba::new(0.030, 0.020, 0.090, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: Some(Face::Front),
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(16.8).mesh().uv(40, 26))),
        MeshMaterial3d(halo_mat),
        Transform::from_translation(PLANET_POS),
    ));

    // ---- anéis em camadas: disco plano (lathe radial) com textura
    // de bandas/gaps/sombra + véu externo fino; textura orbita via
    // scroll de u, precessão lenta no transform ----
    let ring_tex = images.add(ring_texture());
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.96),
        base_color_texture: Some(ring_tex.clone()),
        emissive_texture: Some(ring_tex.clone()),
        emissive: LinearRgba::new(0.42, 0.36, 0.50, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    });
    anim.scrolls.push(UvScroll {
        mat: ring_mat.clone(),
        speed: Vec2::new(0.0035, 0.0),
    });
    let ring_profile: [(f32, f32); 3] = [(17.2, 0.0), (21.5, 0.0), (26.8, 0.0)];
    commands.spawn((
        SceneryAnim::PlanetRing,
        Mesh3d(meshes.add(meshkit::lathe(&ring_profile, 128, Normals::Smooth))),
        MeshMaterial3d(ring_mat),
        Transform::from_translation(PLANET_POS)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.30, 0.0, 0.34)),
    ));
    // véu externo (anel C/F tênue) reutilizando a textura com alfa baixo
    let veil_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.55, 0.60, 1.0, 0.08),
        base_color_texture: Some(ring_tex.clone()),
        emissive_texture: Some(ring_tex),
        emissive: LinearRgba::new(0.14, 0.16, 0.34, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    });
    let veil_profile: [(f32, f32); 2] = [(26.8, 0.0), (30.5, 0.0)];
    commands.spawn((
        SceneryAnim::PlanetRing,
        Mesh3d(meshes.add(meshkit::lathe(&veil_profile, 96, Normals::Smooth))),
        MeshMaterial3d(veil_mat),
        Transform::from_translation(PLANET_POS)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.30, 0.0, 0.34)),
    ));

    // ---- luas rochosas iluminadas (não orbes neon) ----
    let moon_tex = images.add(moon_texture());
    let moon_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.56, 0.56, 0.68),
        base_color_texture: Some(moon_tex.clone()),
        emissive_texture: Some(moon_tex),
        emissive: LinearRgba::new(0.010, 0.010, 0.022, 1.0),
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });
    for (radius, speed, phase, tilt, size) in [
        (29.0f32, 0.026f32, 0.8f32, 0.35f32, 1.8f32),
        (37.0, -0.018, 3.6, -0.20, 1.2),
    ] {
        commands.spawn((
            SceneryAnim::Moon {
                radius,
                speed,
                phase,
                tilt,
            },
            Mesh3d(kit.sphere.clone()),
            MeshMaterial3d(moon_mat.clone()),
            Transform::from_translation(PLANET_POS).with_scale(Vec3::splat(size)),
        ));
    }
}

// ---------- 2. chão do entorno/pista, poças e névoa baixa ----------

fn spawn_ground(
    commands: &mut Commands,
    kit: &Kit,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    // overlay do entorno sobre o gramado do main.rs (topo em y=0)
    let ground_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.50, 0.66),
        base_color_texture: Some(images.add(ground_texture())),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(ground_plane(340.0, 340.0))),
        MeshMaterial3d(ground_mat),
        Transform::from_xyz(0.0, 0.035, -20.0),
    ));
    // overlay da pista sobre o dancefloor do main.rs (topo em y=0.06)
    let pista_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.58, 0.55, 0.72),
        base_color_texture: Some(images.add(pista_texture())),
        perceptual_roughness: 0.94,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(ground_plane(72.0, 56.0))),
        MeshMaterial3d(pista_mat),
        Transform::from_xyz(0.0, 0.085, 0.0),
    ));

    // Poças: discos quase-espelho refletindo o céu cósmico —
    // maioria violeta, algumas âmbar (reflexo do disco do BH).
    // Emissivo tênue bem abaixo do threshold do bloom: é brilho
    // de água parada, não fonte de luz.
    let puddle_violet = materials.add(StandardMaterial {
        base_color: Color::srgb(0.010, 0.008, 0.028),
        emissive: LinearRgba::new(0.030, 0.016, 0.070, 1.0),
        perceptual_roughness: 0.05,
        metallic: 0.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let puddle_amber = materials.add(StandardMaterial {
        base_color: Color::srgb(0.024, 0.014, 0.006),
        emissive: LinearRgba::new(0.070, 0.036, 0.010, 1.0),
        perceptual_roughness: 0.05,
        metallic: 0.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    // (x, z, raio, y) — bordas da pista e caminhos, fora do miolo
    let puddles: [(f32, f32, f32, f32); 10] = [
        (-31.5, 18.0, 2.6, 0.095),
        (32.0, 9.0, 2.2, 0.095),
        (-33.0, -9.0, 3.0, 0.095),
        (30.5, -20.0, 2.4, 0.095),
        (-26.0, 25.5, 1.8, 0.095),
        (27.5, 24.0, 2.0, 0.095),
        (-40.5, 12.0, 2.4, 0.045),
        (41.0, -18.0, 2.7, 0.045),
        (-44.0, -26.0, 3.2, 0.045),
        (45.0, 20.0, 2.9, 0.045),
    ];
    for (i, (x, z, r, y)) in puddles.into_iter().enumerate() {
        put(
            commands,
            &kit.puddle,
            if i % 3 == 0 { &puddle_amber } else { &puddle_violet },
            Vec3::new(x, y, z),
            Vec3::new(r, 1.0, r * (0.62 + hash01(i as u32 * 7) * 0.3)),
            Quat::from_rotation_y(i as f32 * 1.13),
        );
    }

    // névoa baixa: billboards translúcidos atrás/laterais integrando
    // bases de torres, montanha-russa e fundo do parque com a fog
    let mist_tex = images.add(mist_texture());
    // Névoa baixa tingida: violeta nas laterais/fundo, âmbar
    // tênue no cartão central atrás do palco (spill do disco).
    let mist_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.30),
        base_color_texture: Some(mist_tex.clone()),
        emissive_texture: Some(mist_tex.clone()),
        emissive: LinearRgba::new(0.050, 0.035, 0.13, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    let mist_amber = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.85, 0.70, 0.24),
        base_color_texture: Some(mist_tex.clone()),
        emissive_texture: Some(mist_tex),
        emissive: LinearRgba::new(0.090, 0.045, 0.012, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    // (centro, tamanho, rotação Y)
    let mists: [(Vec3, Vec2, f32); 6] = [
        (Vec3::new(0.0, 5.0, -78.0), Vec2::new(190.0, 13.0), 0.0),
        (Vec3::new(-70.0, 4.0, -55.0), Vec2::new(110.0, 10.0), 0.5),
        (Vec3::new(72.0, 4.0, -52.0), Vec2::new(110.0, 10.0), -0.5),
        (Vec3::new(-58.0, 3.0, -6.0), Vec2::new(80.0, 8.0), PI / 2.0),
        (Vec3::new(58.0, 3.0, -6.0), Vec2::new(80.0, 8.0), PI / 2.0),
        (Vec3::new(0.0, 7.0, -118.0), Vec2::new(240.0, 18.0), 0.0),
    ];
    for (i, (pos, size, rot_y)) in mists.into_iter().enumerate() {
        commands.spawn((
            SceneryAnim::Mist {
                base: pos,
                phase: i as f32 * 2.1,
            },
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, 0.4))),
            MeshMaterial3d(if i == 0 || i == 5 {
                mist_amber.clone()
            } else {
                mist_mat.clone()
            }),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(rot_y)),
        ));
    }
}

// ---------- 3. ilhas flutuantes ----------

fn spawn_islands(commands: &mut Commands, kit: &Kit) {
    // (posição, escala, fase) — emolduram o palco sem tapá-lo
    let islands: [(Vec3, f32, f32); 5] = [
        (Vec3::new(-58.0, 32.0, -108.0), 0.95, 0.0),
        (Vec3::new(84.0, 44.0, -126.0), 0.85, 1.6),
        (Vec3::new(-94.0, 48.0, -132.0), 0.75, 3.1),
        // as duas altas emolduram o BH sem tapar o disco
        (Vec3::new(58.0, 60.0, -152.0), 0.60, 4.4),
        (Vec3::new(-58.0, 62.0, -152.0), 0.50, 5.5),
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
                // rocha irregular facetada (3 variantes) + lasca lateral
                p.spawn((
                    Mesh3d(kit.island_rocks[idx % 3].clone()),
                    MeshMaterial3d(kit.rock.clone()),
                    Transform::from_rotation(Quat::from_rotation_y(phase * 1.7)),
                ));
                p.spawn((
                    Mesh3d(kit.island_rocks[(idx + 1) % 3].clone()),
                    MeshMaterial3d(kit.rock.clone()),
                    Transform::from_xyz(3.6, -3.4, 1.4)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.12, phase, 0.38))
                        .with_scale(Vec3::splat(0.42)),
                ));
                // topo de grama alienígena + borda de terra/rocha
                p.spawn((
                    Mesh3d(kit.island_top.clone()),
                    MeshMaterial3d(kit.island_grass.clone()),
                    Transform::from_xyz(0.0, 0.72, 0.0).with_scale(Vec3::splat(5.9)),
                ));
                p.spawn((
                    Mesh3d(kit.torus_thin.clone()),
                    MeshMaterial3d(kit.rock.clone()),
                    Transform::from_xyz(0.0, 0.55, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI / 2.0))
                        .with_scale(Vec3::splat(5.85)),
                ));
                // pedrinhas e tufos de grama no topo
                for k in 0..7u32 {
                    let a = hash01(idx as u32 * 91 + k * 13) * TAU;
                    let rr = 2.2 + hash01(idx as u32 * 57 + k * 7) * 3.0;
                    let (x, z) = (a.cos() * rr, a.sin() * rr);
                    if k % 2 == 0 {
                        p.spawn((
                            Mesh3d(kit.crystal.clone()),
                            MeshMaterial3d(kit.rock.clone()),
                            Transform::from_xyz(x, 0.95, z)
                                .with_rotation(Quat::from_euler(
                                    EulerRot::XYZ,
                                    0.4,
                                    a,
                                    0.3,
                                ))
                                .with_scale(Vec3::new(0.42, 0.30, 0.42)),
                        ));
                    } else {
                        p.spawn((
                            Mesh3d(kit.cone.clone()),
                            MeshMaterial3d(kit.leaf.clone()),
                            Transform::from_xyz(x, 1.05, z)
                                .with_scale(Vec3::new(0.24, 0.58, 0.24)),
                        ));
                    }
                }
                if idx % 2 == 0 {
                    // árvore alienígena: tronco torto, galhos e copas
                    // profundas com pontinhos de luz (não esferas neon)
                    p.spawn((
                        Mesh3d(kit.cylinder.clone()),
                        MeshMaterial3d(kit.stem.clone()),
                        Transform::from_xyz(-1.2, 2.5, 0.4)
                            .with_rotation(Quat::from_rotation_z(0.16))
                            .with_scale(Vec3::new(0.34, 3.6, 0.34)),
                    ));
                    for (off, r) in [
                        (Vec3::new(-1.9, 5.3, 0.4), 1.95),
                        (Vec3::new(-0.1, 4.4, 1.2), 1.30),
                        (Vec3::new(-3.1, 4.2, -0.6), 1.10),
                    ] {
                        // copa = silhueta quase preta; a cor vem só
                        // das frutinhas-lâmpada abaixo (sem esfera
                        // glow interna tingindo a copa de pastel)
                        p.spawn((
                            Mesh3d(kit.sphere.clone()),
                            MeshMaterial3d(kit.leaf.clone()),
                            Transform::from_translation(off)
                                .with_scale(Vec3::new(r, r * 0.80, r)),
                        ));
                    }
                    // frutinhas luminosas penduradas
                    for k in 0..6u32 {
                        let a = k as f32 / 6.0 * TAU + phase;
                        p.spawn((
                            Mesh3d(kit.bulb.clone()),
                            MeshMaterial3d(kit.bulb_warm.clone()),
                            Transform::from_xyz(
                                -1.9 + a.cos() * 1.7,
                                4.35 + hash01(k * 17 + idx as u32) * 0.5,
                                0.4 + a.sin() * 1.7,
                            )
                            .with_scale(Vec3::splat(0.13)),
                        ));
                    }
                } else {
                    // cristais facetados com núcleo emissivo contido:
                    // casca de vidro escuro + coração glow menor
                    for (off, h, tilt, gi) in [
                        (Vec3::new(0.4, 3.2, 0.0), 5.8, 0.10, idx % 5),
                        (Vec3::new(-2.3, 2.0, 1.4), 3.2, -0.30, (idx + 1) % 5),
                        (Vec3::new(2.7, 1.7, -1.2), 2.5, 0.36, (idx + 3) % 5),
                    ] {
                        p.spawn((
                            Mesh3d(kit.crystal.clone()),
                            MeshMaterial3d(kit.glow[gi].clone()),
                            Transform::from_translation(off)
                                .with_rotation(Quat::from_rotation_z(tilt))
                                .with_scale(Vec3::new(0.52, h * 0.5, 0.52)),
                        ));
                        p.spawn((
                            Mesh3d(kit.crystal.clone()),
                            MeshMaterial3d(kit.bulb_cool.clone()),
                            Transform::from_translation(off)
                                .with_rotation(Quat::from_rotation_z(tilt))
                                .with_scale(Vec3::new(0.20, h * 0.30, 0.20)),
                        ));
                    }
                }
                // cachoeira caindo da borda (3 ilhas) + névoa na base
                if idx % 2 == 0 {
                    let a = phase + 0.9;
                    let (x, z) = (a.cos() * 5.2, a.sin() * 5.2);
                    p.spawn((
                        Mesh3d(kit.cuboid.clone()),
                        MeshMaterial3d(kit.waterfall.clone()),
                        Transform::from_xyz(x, -3.6, z)
                            .with_rotation(Quat::from_rotation_y(-a + PI / 2.0))
                            .with_scale(Vec3::new(1.7, 8.6, 0.06)),
                    ));
                }
                // luzinhas penduradas sob a borda (cordão de parque)
                for k in 0..7 {
                    let a = k as f32 / 7.0 * TAU + phase;
                    p.spawn((
                        Mesh3d(kit.bulb.clone()),
                        MeshMaterial3d(if k % 2 == 0 {
                            kit.bulb_warm.clone()
                        } else {
                            glow.clone()
                        }),
                        Transform::from_xyz(a.cos() * 4.9, -1.35, a.sin() * 4.9)
                            .with_scale(Vec3::splat(0.14)),
                    ));
                }
                // cristal na ponta inferior
                p.spawn((
                    Mesh3d(kit.crystal.clone()),
                    MeshMaterial3d(kit.glow[3].clone()),
                    Transform::from_xyz(0.0, -8.6, 0.0)
                        .with_scale(Vec3::new(0.30, 0.85, 0.30)),
                ));
            });
    }
}

// ---------- 4. flora alienígena nas laterais da pista ----------

fn spawn_flora(commands: &mut Commands, kit: &Kit) {
    for side in [-1.0f32, 1.0] {
        // fileira externa afastada (x=±47) e baixa: silhueta com
        // pontinho de luz, não cogumelo pastel gigante na lateral
        for i in 0..8 {
            let z = 24.0 - i as f32 * 6.5;
            let x = side * (47.0 + (hash01(i as u32 * 7 + if side > 0.0 { 3 } else { 0 }) - 0.5) * 2.4);
            let h = 1.3 + hash01(i as u32 * 13 + 5) * 1.5;
            let glow_idx = (i + if side > 0.0 { 2 } else { 0 }) % 5;
            if i % 2 == 0 {
                spawn_mushroom(commands, kit, Vec3::new(x, 0.0, z), h, glow_idx);
            } else {
                spawn_alien_plant(commands, kit, Vec3::new(x, 0.0, z), h, glow_idx);
            }
        }
        // (sem cogumelos na beira da pista: removidos — competiam
        // com o palco; sobram tufos escuros baixos + pontinho glow)
        for i in 0..12u32 {
            let z = 27.0 - i as f32 * 3.6 + hash01(i * 23 + if side > 0.0 { 5 } else { 0 }) * 1.6;
            let x = side * (38.6 + hash01(i * 29) * 4.5);
            let s = 0.5 + hash01(i * 31) * 0.7;
            put(
                commands,
                &kit.cone,
                &kit.leaf,
                Vec3::new(x, s * 0.5, z),
                Vec3::new(s * 0.36, s, s * 0.36),
                Quat::from_rotation_z(side * (hash01(i * 37) - 0.5) * 0.5),
            );
            if i % 3 == 0 {
                put_bulb(
                    commands,
                    kit,
                    &kit.glow[(i as usize) % 5],
                    Vec3::new(x - side * 0.5, 0.16, z + 0.6),
                    0.09,
                );
            }
        }
    }
}

fn spawn_mushroom(commands: &mut Commands, kit: &Kit, pos: Vec3, h: f32, glow_idx: usize) {
    let lean = (hash01((pos.z * 10.0).abs() as u32 + 3) - 0.5) * 0.20;
    // caule afunilado (cone invertido suave) levemente inclinado
    put(
        commands,
        &kit.cylinder,
        &kit.stem,
        pos + Vec3::new(0.0, h * 0.5, 0.0),
        Vec3::new(0.30, h, 0.30),
        Quat::from_rotation_z(lean),
    );
    // anel do caule (annulus) — detalhe de cogumelo real
    put(
        commands,
        &kit.torus_thin,
        &kit.stem,
        pos + Vec3::new(-lean * h * 0.4, h * 0.72, 0.0),
        Vec3::splat(0.42),
        Quat::from_rotation_x(PI / 2.0),
    );
    // capuz lathe com guelras/aro/manchas + orbe discreto no topo
    let cap_r = 0.55 + h * 0.20;
    let cap_pos = pos + Vec3::new(-lean * h, h + cap_r * 0.10, 0.0);
    put(
        commands,
        &kit.cap,
        &kit.cap_mats[glow_idx],
        cap_pos,
        Vec3::new(cap_r, cap_r, cap_r),
        Quat::from_rotation_z(lean * 0.7),
    );
    put_bulb(
        commands,
        kit,
        &kit.bulb_warm,
        cap_pos + Vec3::new(0.0, cap_r * 0.78, 0.0),
        0.13,
    );
    // cogumelinhos satélites + pedrinhas na base
    for k in 0..3u32 {
        let a = hash01(((pos.x * 7.0 + pos.z * 3.0).abs() as u32) + k * 31) * TAU;
        let off = Vec3::new(a.cos() * cap_r * 0.95, 0.0, a.sin() * cap_r * 0.95);
        if k < 2 {
            put(
                commands,
                &kit.cylinder,
                &kit.stem,
                pos + off + Vec3::new(0.0, 0.28, 0.0),
                Vec3::new(0.12, 0.56, 0.12),
                Quat::IDENTITY,
            );
            put(
                commands,
                &kit.cap,
                &kit.cap_mats[(glow_idx + 2) % 5],
                pos + off + Vec3::new(0.0, 0.58, 0.0),
                Vec3::splat(0.34),
                Quat::IDENTITY,
            );
        } else {
            put(
                commands,
                &kit.crystal,
                &kit.rock,
                pos + off + Vec3::new(0.0, 0.14, 0.0),
                Vec3::new(0.34, 0.22, 0.34),
                Quat::from_rotation_y(a),
            );
        }
    }
}

fn spawn_alien_plant(commands: &mut Commands, kit: &Kit, pos: Vec3, h: f32, glow_idx: usize) {
    put(
        commands,
        &kit.cylinder,
        &kit.stem,
        pos + Vec3::new(0.0, h * 0.5, 0.0),
        Vec3::new(0.19, h, 0.19),
        Quat::IDENTITY,
    );
    // pétalas achatadas e profundas abrindo em volta do centro;
    // só as pontas ganham bulb (translucidez contida, sem plástico)
    let top = pos + Vec3::new(0.0, h, 0.0);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU + pos.z;
        let dir = Vec3::new(a.cos() * 0.78, 0.80, a.sin() * 0.78).normalize();
        put(
            commands,
            &kit.cone,
            &kit.leaf,
            top + dir * h * 0.30,
            Vec3::new(0.30, h * 0.64, 0.13),
            Quat::from_rotation_arc(Vec3::Y, dir),
        );
        put_bulb(
            commands,
            kit,
            &kit.glow[glow_idx],
            top + dir * h * 0.62,
            0.09,
        );
    }
    // centro: orbe âmbar + estames finos
    put_bulb(commands, kit, &kit.bulb_warm, top + Vec3::new(0.0, h * 0.16, 0.0), 0.20);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + pos.x;
        let tip = top + Vec3::new(a.cos() * 0.34, h * 0.34, a.sin() * 0.34);
        put_segment(commands, kit, &kit.stem, top, tip, 0.035);
        put_bulb(commands, kit, &kit.glow[(glow_idx + 1) % 5], tip, 0.09);
    }
    // folhas basais profundas
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + pos.x;
        let dir = Vec3::new(a.cos(), 0.42, a.sin()).normalize();
        put(
            commands,
            &kit.cone,
            &kit.leaf,
            pos + dir * 0.55 + Vec3::new(0.0, 0.22, 0.0),
            Vec3::new(0.30, 1.35, 0.13),
            Quat::from_rotation_arc(Vec3::Y, dir),
        );
    }
}

// ---------- 5. montanha-russa (fundo esquerdo) ----------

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
        let up_a = a.quat * Vec3::Y;
        let up_b = b.quat * Vec3::Y;
        // dois trilhos de aço galvanizado (metal de verdade, o brilho
        // vem do especular do luar/wash, não de emissivo chapado)
        put_segment(
            commands,
            kit,
            &kit.steel,
            a.pos + side_a * 0.48,
            b.pos + side_b * 0.48,
            0.09,
        );
        put_segment(
            commands,
            kit,
            &kit.steel,
            a.pos - side_a * 0.48,
            b.pos - side_b * 0.48,
            0.09,
        );
        // espinha central sob os dormentes + filete de luz embaixo
        // (a cada 2 amostras, cobrindo o trecho inteiro)
        if i % 2 == 0 {
            let c = frames[(i + 2) % n];
            let up_c = c.quat * Vec3::Y;
            put_segment(
                commands,
                kit,
                &kit.steel_dark,
                a.pos - up_a * 0.34,
                c.pos - up_c * 0.34,
                0.17,
            );
            put_segment(
                commands,
                kit,
                &kit.glow[2],
                a.pos - up_a * 0.55,
                c.pos - up_c * 0.55,
                0.035,
            );
        }
        // dormentes de aço escuro a cada 3 amostras
        if i % 3 == 0 {
            put(
                commands,
                &kit.cuboid,
                &kit.steel_dark,
                a.pos - up_a * 0.13,
                Vec3::new(1.35, 0.11, 0.32),
                a.quat,
            );
        }
        // lâmpadas de parque ao longo do trilho (alternando quente/
        // fria, dos dois lados) — pontos de luz, não fita neon
        if i % 6 == 0 {
            let mat = if (i / 6) % 2 == 0 {
                &kit.bulb_warm
            } else {
                &kit.bulb_cool
            };
            put_bulb(commands, kit, mat, a.pos + side_a * 0.78 + up_a * 0.18, 0.11);
            put_bulb(commands, kit, mat, a.pos - side_a * 0.78 + up_a * 0.18, 0.11);
        }
        // suportes em A com contraventamento e sapatas de concreto
        // (fora do loop, onde a estrutura é outra)
        if i % 9 == 0 && a.pos.y > 6.5 && a.pos.distance(loop_center) > 9.5 {
            let flat_side = Vec3::new(side_a.x, 0.0, side_a.z).normalize_or_zero();
            let flat_side = if flat_side == Vec3::ZERO {
                Vec3::X
            } else {
                flat_side
            };
            let top = Vec3::new(a.pos.x, a.pos.y - 0.55, a.pos.z);
            let foot_l = Vec3::new(a.pos.x, 0.0, a.pos.z) + flat_side * 1.9;
            let foot_r = Vec3::new(a.pos.x, 0.0, a.pos.z) - flat_side * 1.9;
            put_segment(commands, kit, &kit.steel_dark, foot_l, top, 0.20);
            put_segment(commands, kit, &kit.steel_dark, foot_r, top, 0.20);
            // travessa horizontal + diagonal de contraventamento
            let mid_l = foot_l.lerp(top, 0.45);
            let mid_r = foot_r.lerp(top, 0.45);
            put_segment(commands, kit, &kit.steel_dark, mid_l, mid_r, 0.09);
            put_segment(commands, kit, &kit.steel_dark, mid_l, foot_r + Vec3::Y * 0.4, 0.07);
            put_segment(commands, kit, &kit.steel_dark, mid_r, foot_l + Vec3::Y * 0.4, 0.07);
            for foot in [foot_l, foot_r] {
                put(
                    commands,
                    &kit.cylinder,
                    &kit.runway,
                    foot + Vec3::Y * 0.22,
                    Vec3::new(0.85, 0.45, 0.85),
                    Quat::IDENTITY,
                );
            }
            // viga transversal sob o trilho
            put(
                commands,
                &kit.cuboid,
                &kit.steel_dark,
                Vec3::new(a.pos.x, a.pos.y - 0.62, a.pos.z),
                Vec3::new(2.4, 0.18, 0.20),
                a.quat,
            );
        }
    }
    // estrutura do loop: dois pilares inclinados até o anel
    for (foot, attach) in [
        (Vec3::new(-66.0, 0.0, -88.0), Vec3::new(-60.7, 11.0, -82.7)),
        (Vec3::new(-48.0, 0.0, -70.0), Vec3::new(-53.3, 11.0, -75.3)),
        (Vec3::new(-57.0, 0.0, -88.0), Vec3::new(-57.0, 5.6, -79.0)),
    ] {
        put_segment(commands, kit, &kit.steel_dark, foot, attach, 0.24);
        put(
            commands,
            &kit.cylinder,
            &kit.runway,
            foot + Vec3::Y * 0.22,
            Vec3::new(0.95, 0.45, 0.95),
            Quat::IDENTITY,
        );
    }

    // estação: prédio com janelas acesas, telhado metálico com
    // beiral, fileira de lâmpadas na fachada e plataforma
    let station = Vec3::new(-48.0, 0.0, -57.0);
    put(
        commands,
        &kit.cuboid,
        &kit.silhouette,
        station + Vec3::new(0.0, 2.4, 0.0),
        Vec3::new(11.0, 4.8, 7.5),
        Quat::IDENTITY,
    );
    // janelas quentes da estação (algumas apagadas)
    for k in 0..6 {
        if k == 2 {
            continue;
        }
        put(
            commands,
            &kit.cuboid,
            &kit.glow[3],
            station + Vec3::new(-4.2 + k as f32 * 1.7, 3.1, 3.82),
            Vec3::new(0.80, 1.10, 0.10),
            Quat::IDENTITY,
        );
    }
    put(
        commands,
        &kit.cuboid,
        &kit.runway,
        station + Vec3::new(0.0, 0.25, 4.6),
        Vec3::new(12.5, 0.5, 2.2),
        Quat::IDENTITY,
    );
    for (dx, dz) in [(-5.2, -3.6), (5.2, -3.6), (-5.2, 3.6), (5.2, 3.6)] {
        put(
            commands,
            &kit.cylinder,
            &kit.steel,
            station + Vec3::new(dx, 7.6, dz),
            Vec3::new(0.20, 5.6, 0.20),
            Quat::IDENTITY,
        );
    }
    // telhado levemente inclinado + cumeeira
    put(
        commands,
        &kit.cuboid,
        &kit.steel_dark,
        station + Vec3::new(0.0, 10.7, 0.0),
        Vec3::new(12.6, 0.42, 9.2),
        Quat::from_rotation_x(0.06),
    );
    put(
        commands,
        &kit.cuboid,
        &kit.steel,
        station + Vec3::new(0.0, 11.05, -0.4),
        Vec3::new(12.6, 0.22, 0.5),
        Quat::IDENTITY,
    );
    // letreiro fino + lâmpadas da fachada (fileira de parque)
    put(
        commands,
        &kit.cuboid,
        &kit.glow[3],
        station + Vec3::new(0.0, 9.9, 4.05),
        Vec3::new(7.5, 0.32, 0.14),
        Quat::IDENTITY,
    );
    for k in 0..13 {
        let x = -6.0 + k as f32;
        put_bulb(
            commands,
            kit,
            if k % 2 == 0 {
                &kit.bulb_warm
            } else {
                &kit.bulb_cool
            },
            station + Vec3::new(x, 10.35, 4.55),
            0.14,
        );
    }

    // trem de 3 carrinhos metálicos com luz percorrendo a curva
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
                // carroceria pintada metálica + focinho + faixa lateral
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.cart_body[cart].clone()),
                    Transform::from_xyz(0.0, 0.0, 0.0)
                        .with_scale(Vec3::new(1.5, 0.55, 2.3)),
                ));
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.cart_body[cart].clone()),
                    Transform::from_xyz(0.0, -0.08, 1.34)
                        .with_scale(Vec3::new(1.12, 0.36, 0.58)),
                ));
                p.spawn((
                    Mesh3d(kit.cuboid.clone()),
                    MeshMaterial3d(kit.bulb_cool.clone()),
                    Transform::from_xyz(0.0, -0.22, 0.0)
                        .with_scale(Vec3::new(1.56, 0.10, 2.0)),
                ));
                // rodas/bogies sob a carroceria
                for dz in [-0.78, 0.78] {
                    for dx in [-0.48, 0.48] {
                        p.spawn((
                            Mesh3d(kit.cylinder.clone()),
                            MeshMaterial3d(kit.seat.clone()),
                            Transform::from_xyz(dx, -0.42, dz)
                                .with_rotation(Quat::from_rotation_z(PI / 2.0))
                                .with_scale(Vec3::new(0.17, 0.14, 0.17)),
                        ));
                    }
                }
                // bancos, encostos, barra de segurança e passageiros
                for dz in [-0.48, 0.42] {
                    p.spawn((
                        Mesh3d(kit.cuboid.clone()),
                        MeshMaterial3d(kit.seat.clone()),
                        Transform::from_xyz(0.0, 0.40, dz)
                            .with_scale(Vec3::new(1.25, 0.48, 0.45)),
                    ));
                    p.spawn((
                        Mesh3d(kit.torus_thin.clone()),
                        MeshMaterial3d(kit.steel.clone()),
                        Transform::from_xyz(0.0, 0.62, dz + 0.38)
                            .with_rotation(Quat::from_rotation_x(PI / 2.0))
                            .with_scale(Vec3::new(0.62, 0.30, 1.0)),
                    ));
                    for dx in [-0.34, 0.34] {
                        // torso + capacete luminoso contido
                        p.spawn((
                            Mesh3d(kit.cuboid.clone()),
                            MeshMaterial3d(kit.seat.clone()),
                            Transform::from_xyz(dx, 0.62, dz - 0.05)
                                .with_scale(Vec3::new(0.42, 0.55, 0.34)),
                        ));
                        p.spawn((
                            Mesh3d(kit.bulb.clone()),
                            MeshMaterial3d(kit.glow[(cart + 2) % 5].clone()),
                            Transform::from_xyz(dx, 1.02, dz - 0.05)
                                .with_scale(Vec3::splat(0.21)),
                        ));
                    }
                }
                // farol dianteiro + lanterna traseira
                p.spawn((
                    Mesh3d(kit.bulb.clone()),
                    MeshMaterial3d(kit.bulb_warm.clone()),
                    Transform::from_xyz(0.0, 0.0, 1.68).with_scale(Vec3::splat(0.20)),
                ));
                p.spawn((
                    Mesh3d(kit.bulb.clone()),
                    MeshMaterial3d(kit.beacon.clone()),
                    Transform::from_xyz(0.0, 0.05, -1.18).with_scale(Vec3::splat(0.13)),
                ));
            });
    }
    track
}

// ---------- 6. torres sci-fi ao fundo ----------

fn spawn_towers(commands: &mut Commands, kit: &Kit, meshes: &mut Assets<Mesh>) {
    // (x, z, altura, raio da base) — silhuetas atrás do parque, com
    // fog ligado: a distância funde as torres com o céu
    let towers: [(f32, f32, f32, f32); 5] = [
        (-106.0, -106.0, 52.0, 5.2),
        (-88.0, -128.0, 40.0, 4.2),
        (96.0, -112.0, 48.0, 5.0),
        (114.0, -88.0, 36.0, 4.0),
        (68.0, -138.0, 58.0, 5.6),
    ];
    // perfil torneado: base larga, cinturas, bulbo de observação,
    // pescoço e ponta — uma peça só, UV p/ painéis+janelas
    let profile: [(f32, f32); 12] = [
        (1.00, 0.00),
        (0.96, 0.06),
        (0.74, 0.30),
        (0.80, 0.38), // anel/cintura
        (0.62, 0.58),
        (0.86, 0.70), // bulbo de observação
        (0.88, 0.76),
        (0.52, 0.84),
        (0.34, 0.92),
        (0.40, 0.96),
        (0.14, 1.00),
        (0.02, 1.04),
    ];
    let tower_mesh = meshes.add(meshkit::lathe(&profile, 26, Normals::Smooth));
    for (idx, (x, z, h, r)) in towers.into_iter().enumerate() {
        let glow = &kit.glow[idx % 5];
        put(
            commands,
            &tower_mesh,
            &kit.tower[idx % 2],
            Vec3::new(x, 0.0, z),
            Vec3::new(r, h, r),
            Quat::from_rotation_y(idx as f32 * 0.7),
        );
        // base de concreto + anéis metálicos nas cinturas
        put(
            commands,
            &kit.cylinder,
            &kit.runway,
            Vec3::new(x, 0.5, z),
            Vec3::new(r * 1.25, 1.0, r * 1.25),
            Quat::IDENTITY,
        );
        for (fy, fr) in [(0.38f32, 0.82f32), (0.76, 0.90)] {
            put(
                commands,
                &kit.torus_thin,
                &kit.steel,
                Vec3::new(x, h * fy, z),
                Vec3::splat(r * fr),
                Quat::from_rotation_x(PI / 2.0),
            );
        }
        // coroa de lâmpadas no bulbo de observação
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU;
            put_bulb(
                commands,
                kit,
                if k % 3 == 0 {
                    &kit.bulb_cool
                } else {
                    &kit.bulb_warm
                },
                Vec3::new(x + a.cos() * r * 0.90, h * 0.73, z + a.sin() * r * 0.90),
                0.17,
            );
        }
        // faixa LED vertical fina na face voltada para a pista
        put(
            commands,
            &kit.cuboid,
            glow,
            Vec3::new(x, h * 0.42, z + r * 0.78),
            Vec3::new(0.14, h * 0.76, 0.12),
            Quat::IDENTITY,
        );
        // antena + beacon vermelho piscando (aviação de verdade)
        put(
            commands,
            &kit.cylinder,
            &kit.steel_dark,
            Vec3::new(x, h * 1.04 + 2.4, z),
            Vec3::new(0.11, 4.8, 0.11),
            Quat::IDENTITY,
        );
        put_bulb(commands, kit, &kit.beacon, Vec3::new(x, h * 1.04 + 4.9, z), 0.34);
        put_bulb(commands, kit, glow, Vec3::new(x, h * 0.99, z), 0.34);
    }
}

// ---------- 7. lanternas/drones sobre a pista ----------

fn spawn_lanterns(commands: &mut Commands, kit: &Kit) {
    // pares espelhados fora do cone central frontal: lanterna
    // aleatoria entre camera e palco quebrava a simetria (balao
    // vermelho assimetrico na foto qa/final-festival.png)
    for i in 0..16u32 {
        let pair = i / 2;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let center = Vec3::new(
            side * (19.0 + 15.0 * hash01(pair * 3 + 101)),
            13.0 + 6.0 * hash01(pair * 3 + 102),
            -8.0 + 26.0 * hash01(pair * 3 + 103),
        );
        let anim = SceneryAnim::Lantern {
            center,
            radius: 1.6 + 2.6 * hash01(i * 5 + 7),
            speed: 0.05 + 0.09 * hash01(i * 5 + 8),
            phase: i as f32 * 2.399, // ângulo áureo: distribui as fases
        };
        commands
            .spawn((
                anim,
                Transform::from_translation(center),
                Visibility::default(),
            ))
            .with_children(|p| {
                if i % 4 == 3 {
                    // drone: corpo escuro, 4 rotores translúcidos,
                    // luzes de navegação vermelha/verde e farol
                    p.spawn((
                        Mesh3d(kit.cuboid.clone()),
                        MeshMaterial3d(kit.steel_dark.clone()),
                        Transform::default().with_scale(Vec3::new(0.55, 0.20, 0.55)),
                    ));
                    for (dx, dz) in [(-0.48, -0.48), (0.48, -0.48), (-0.48, 0.48), (0.48, 0.48)] {
                        p.spawn((
                            Mesh3d(kit.cylinder.clone()),
                            MeshMaterial3d(kit.seat.clone()),
                            Transform::from_xyz(dx, 0.10, dz)
                                .with_scale(Vec3::new(0.30, 0.03, 0.30)),
                        ));
                        p.spawn((
                            Mesh3d(kit.cylinder.clone()),
                            MeshMaterial3d(kit.steel_dark.clone()),
                            Transform::from_xyz(dx * 0.55, 0.04, dz * 0.55)
                                .with_rotation(Quat::from_rotation_arc(
                                    Vec3::Y,
                                    Vec3::new(dx, 0.15, dz).normalize(),
                                ))
                                .with_scale(Vec3::new(0.05, 0.55, 0.05)),
                        ));
                    }
                    p.spawn((
                        Mesh3d(kit.bulb.clone()),
                        MeshMaterial3d(kit.beacon.clone()),
                        Transform::from_xyz(-0.34, 0.0, 0.0).with_scale(Vec3::splat(0.09)),
                    ));
                    p.spawn((
                        Mesh3d(kit.bulb.clone()),
                        MeshMaterial3d(kit.glow[4].clone()),
                        Transform::from_xyz(0.34, 0.0, 0.0).with_scale(Vec3::splat(0.09)),
                    ));
                    p.spawn((
                        Mesh3d(kit.bulb.clone()),
                        MeshMaterial3d(kit.bulb_warm.clone()),
                        Transform::from_xyz(0.0, -0.18, 0.0).with_scale(Vec3::splat(0.13)),
                    ));
                } else {
                    // lanterna de papel: textura nervurada, tampa e
                    // borla; tamanhos variados
                    let s = 0.62 + hash01(i * 11 + 3) * 0.38;
                    p.spawn((
                        Mesh3d(kit.sphere.clone()),
                        MeshMaterial3d(kit.lantern_paper[(i as usize) % 3].clone()),
                        Transform::default().with_scale(Vec3::new(0.32 * s, 0.42 * s, 0.32 * s)),
                    ));
                    p.spawn((
                        Mesh3d(kit.cylinder.clone()),
                        MeshMaterial3d(kit.steel_dark.clone()),
                        Transform::from_xyz(0.0, 0.44 * s, 0.0)
                            .with_scale(Vec3::new(0.15 * s, 0.13, 0.15 * s)),
                    ));
                    p.spawn((
                        Mesh3d(kit.cone.clone()),
                        MeshMaterial3d(kit.glow[0].clone()),
                        Transform::from_xyz(0.0, -0.58 * s, 0.0)
                            .with_rotation(Quat::from_rotation_x(PI))
                            .with_scale(Vec3::new(0.10 * s, 0.34 * s, 0.10 * s)),
                    ));
                    // fiozinho acima (some na noite, mas ancora o objeto)
                    p.spawn((
                        Mesh3d(kit.cylinder.clone()),
                        MeshMaterial3d(kit.seat.clone()),
                        Transform::from_xyz(0.0, 0.85 * s, 0.0)
                            .with_scale(Vec3::new(0.018, 0.7, 0.018)),
                    ));
                }
            });
    }
}

// ---------- 8. portais luminosos nas entradas laterais ----------

fn spawn_portals(commands: &mut Commands, kit: &Kit, meshes: &mut Assets<Mesh>) {
    // arco de tubo duplo (meshkit) reutilizado nos 4 portais
    let arch_mesh = meshes.add(meshkit::arc_tube(5.0, 0.16, PI, 36, 10));
    // perfil dos pilares: base, fuste, capitel
    let pillar_profile: [(f32, f32); 7] = [
        (0.85, 0.0),
        (0.80, 0.5),
        (0.55, 1.2),
        (0.52, 7.6),
        (0.72, 8.4),
        (0.78, 9.0),
        (0.30, 9.5),
    ];
    let pillar_mesh = meshes.add(meshkit::lathe(&pillar_profile, 18, Normals::Smooth));

    for side in [-1.0f32, 1.0] {
        for (pi, cz) in [12.0f32, -18.0].into_iter().enumerate() {
            let x = side * 38.5;
            let glow = &kit.glow[(pi * 2 + if side > 0.0 { 1 } else { 0 }) % 5];
            for dz in [-5.0f32, 5.0] {
                // pilar de pedra/metal + faixa LED voltada p/ a pista
                put(
                    commands,
                    &pillar_mesh,
                    &kit.rock,
                    Vec3::new(x, 0.0, cz + dz),
                    Vec3::splat(1.0),
                    Quat::IDENTITY,
                );
                put(
                    commands,
                    &kit.cuboid,
                    glow,
                    Vec3::new(x - side * 0.56, 4.5, cz + dz),
                    Vec3::new(0.09, 7.6, 0.16),
                    Quat::IDENTITY,
                );
                // luminária esférica no topo (globo de parque)
                put_bulb(commands, kit, &kit.bulb_warm, Vec3::new(x, 9.95, cz + dz), 0.34);
                put(
                    commands,
                    &kit.cylinder,
                    &kit.steel_dark,
                    Vec3::new(x, 9.55, cz + dz),
                    Vec3::new(0.16, 0.35, 0.16),
                    Quat::IDENTITY,
                );
            }
            // verga metálica + letreiro fino
            put(
                commands,
                &kit.cuboid,
                &kit.steel_dark,
                Vec3::new(x, 9.35, cz),
                Vec3::new(0.85, 0.85, 11.6),
                Quat::IDENTITY,
            );
            put(
                commands,
                &kit.cuboid,
                glow,
                Vec3::new(x - side * 0.46, 9.35, cz),
                Vec3::new(0.09, 0.18, 11.6),
                Quat::IDENTITY,
            );
            // arco duplo de aço com lâmpadas ao longo da curva
            for dx in [-0.42f32, 0.42] {
                put(
                    commands,
                    &arch_mesh,
                    &kit.steel,
                    Vec3::new(x + dx, 4.6, cz),
                    Vec3::splat(1.0),
                    // anel XZ → plano YZ (em pé, vão sobre a entrada):
                    // X local → -Z, Y local → +X, Z local → -Y
                    Quat::from_mat3(&Mat3::from_cols(
                        Vec3::new(0.0, 0.0, -1.0),
                        Vec3::X,
                        Vec3::new(0.0, -1.0, 0.0),
                    )),
                );
            }
            for k in 0..11 {
                let a = k as f32 / 10.0 * PI;
                put_bulb(
                    commands,
                    kit,
                    if k % 2 == 0 {
                        &kit.bulb_warm
                    } else {
                        glow
                    },
                    Vec3::new(x - side * 0.42, 4.6 + a.sin() * 5.0, cz + a.cos() * 5.0),
                    0.12,
                );
            }
            // cristal facetado no centro da verga
            put(
                commands,
                &kit.crystal,
                glow,
                Vec3::new(x, 10.75, cz),
                Vec3::new(0.34, 0.78, 0.34),
                Quat::IDENTITY,
            );
            // caminho de cascalho guiando para dentro + balizas baixas
            put(
                commands,
                &kit.cuboid,
                &kit.runway,
                Vec3::new(side * 33.5, 0.06, cz),
                Vec3::new(8.5, 0.07, 3.4),
                Quat::IDENTITY,
            );
            for k in 0..4 {
                let bx = side * (36.5 - k as f32 * 2.2);
                for dz in [-1.85f32, 1.85] {
                    put(
                        commands,
                        &kit.cylinder,
                        &kit.steel_dark,
                        Vec3::new(bx, 0.28, cz + dz),
                        Vec3::new(0.09, 0.56, 0.09),
                        Quat::IDENTITY,
                    );
                    put_bulb(commands, kit, &kit.bulb_warm, Vec3::new(bx, 0.64, cz + dz), 0.11);
                }
            }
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
                tr.rotation = Quat::from_rotation_z(0.18) * Quat::from_rotation_y(t * 0.008);
            }
            SceneryAnim::PlanetClouds => {
                tr.rotation = Quat::from_rotation_z(0.18) * Quat::from_rotation_y(t * 0.011 + 1.3);
            }
            SceneryAnim::PlanetRing => {
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    0.30 + (t * 0.05).sin() * 0.012,
                    0.0,
                    0.34 + (t * 0.04).cos() * 0.010,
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
                tr.rotation = Quat::from_rotation_y(t * 0.02 + phase);
            }
            SceneryAnim::Nebula { base, phase } => {
                tr.translation.x = base.x + (t * 0.030 + phase).sin() * 4.0;
                tr.translation.y = base.y + (t * 0.021 + phase * 1.3).cos() * 1.6;
            }
            SceneryAnim::Aurora { base, phase } => {
                // balanço do véu inteiro; os raios ondulam via UV
                tr.translation = base
                    + Vec3::new(
                        (t * 0.05 + phase).sin() * 2.2,
                        (t * 0.09 + phase).sin() * 1.1,
                        0.0,
                    );
                tr.rotation = Quat::from_rotation_z((t * 0.04 + phase).sin() * 0.008);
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
            SceneryAnim::Mist { base, phase } => {
                tr.translation.x = base.x + (t * 0.045 + phase).sin() * 5.0;
                tr.translation.y = base.y + (t * 0.07 + phase * 1.4).cos() * 0.5;
            }
        }
    }
}

/// Respiração lenta dos emissivos compartilhados, piscada dos
/// beacons e scroll de UV (aurora/anéis/cachoeiras). Ambiente,
/// nunca no beat.
fn animate_materials(
    time: Res<Time>,
    anim: Res<AnimatedMats>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    for p in &anim.pulses {
        let k = if p.sharp {
            // beacon de aviação: pulso curto e intenso
            let s = 0.5 + 0.5 * (t * p.speed * TAU + p.phase).sin();
            0.12 + 1.6 * s.powi(14)
        } else {
            1.0 + p.amp * (t * p.speed + p.phase).sin()
        };
        if let Some(mut m) = materials.get_mut(&p.mat) {
            m.emissive = LinearRgba::new(p.base[0] * k, p.base[1] * k, p.base[2] * k, 1.0);
        }
    }
    for s in &anim.scrolls {
        if let Some(mut m) = materials.get_mut(&s.mat) {
            m.uv_transform.translation = (s.speed * t).fract();
        }
    }
}
