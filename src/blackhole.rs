//! Buraco negro megalomaníaco — peça central do céu do festival.
//!
//! Composição: centro em (0, 84, -152), sombra r=19.5 coroando o
//! letreiro do palco na câmera frontal, disco até r=64 (véu até 74)
//! varrendo atrás das torres. Assinatura tipo Gargantua com
//! identidade própria (branco-âmbar incandescente + tinte do campo
//! do momento): sombra perfeita, anel de fótons HDR, arco de lente
//! do disco dobrado por cima E por baixo da sombra, disco com
//! turbulência procedural + assimetria Doppler (lado que vem —
//! esquerda — brilhante/azulado, lado que vai escuro/avermelhado),
//! ~2600 partículas em espiral com alongamento tangencial que
//! cresce perto do horizonte, poeira cósmica, jatos polares sutis.
//!
//! DISTORÇÃO DO ESPAÇO-TEMPO: backdrop de céu (1536x768) atrás do
//! BH com a lente gravitacional PRÉ-COMPUTADA na textura — um céu
//! fonte (nebulosa violeta/azul + ~2600 estrelas) é amostrado pela
//! equação da lente beta = p * (1 - (Re/|p|)^2): estrelas e
//! nebulosa entortam em arco ao redor da sombra, esticam
//! tangencialmente perto do anel de Einstein (Re = 1.14x o raio
//! aparente da sombra), o brilho é multiplicado pela magnificação
//! da lente e a franja cromática radial (amostragem R/B com Re
//! ligeiramente distinto) só aparece perto do anel. Alfa com fade
//! elíptico largo: sem retângulo visível, casa com o preto do céu.
//! O plano é posicionado sobre o raio câmera-frontal -> BH para o
//! anel abraçar a sombra no enquadramento herói.
//!
//! Reação musical: pulso no kick (beat_phase + instruments.kick),
//! flare no drop (drop_edge/impact_edge com decaimento), rotação e
//! sucção acelerando no buildup, majestade lenta no breakdown,
//! silêncio apaga quase tudo (stage 2 = só piloto do anel), cor
//! coerente com FieldColors sem perder o branco-âmbar do disco.
//! Festival apenas: entidades Mesh3d são marcadas FestivalOnly
//! pelo tag_festival da Pirâmide (PostStartup) e somem lá.
//!
//! Performance (RTX 5060 / WebGL2): sem shader customizado, meshes
//! e materiais compartilhados (partículas = 1 mesh, 5 materiais,
//! batching instanciado do Bevy), ~20 materiais animados por frame.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ================= escala / composição =================

const BH_POS: Vec3 = Vec3::new(0.0, 84.0, -152.0);
const SHADOW_R: f32 = 19.5;
const DISK_IN: f32 = 20.8;
const DISK_OUT: f32 = 64.0;
const VEIL_OUT: f32 = 76.0;
/// Inclinação do disco: quase de perfil, vendo a face de cima;
/// a borda da frente cruza ABAIXO do centro da sombra. Roll leve
/// p/ diagonal fotográfica.
const DISK_TILT: f32 = 0.41;
const DISK_ROLL: f32 = -0.055;
/// Backdrop lenteado: sobre o raio câmera frontal (0,7.5,43) -> BH,
/// estendido até z=-186 (y=97.3). Raio local da sombra aparente
/// nesse plano = 19.5 * (43+186)/(43+152) ~= 22.9.
const BACKDROP_POS: Vec3 = Vec3::new(0.0, 97.3, -186.0);
const BACKDROP_SIZE: Vec2 = Vec2::new(430.0, 220.0);
const BACKDROP_SHADOW_R: f32 = 22.9;

pub struct BlackHolePlugin;

impl Plugin for BlackHolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BhMats>()
            .init_resource::<BhState>()
            .add_systems(Startup, spawn_black_hole)
            .add_systems(Update, animate_black_hole.after(crate::music::update_music));
    }
}

// ================= componentes / recursos =================

#[derive(Component, Clone, Copy)]
struct BhSpin {
    speed: f32,
}

/// Pulso de escala sutil (anel de fótons / backdrop respirando no
/// kick — o espaço-tempo "treme" sem a estrutura virar gelatina).
#[derive(Component, Clone, Copy)]
struct BhPulse {
    base: Vec3,
    amp: f32,
}

#[derive(Component)]
struct BhParticle {
    kind: u8, // 0 disco, 1 poeira, 2 jato
    r: f32,
    ang: f32,
    y: f32,
    size: f32,
    seed: f32,
}

#[derive(Resource, Default)]
struct BhMats {
    backdrop: Handle<StandardMaterial>,
    flare: Handle<StandardMaterial>,
    streak: Handle<StandardMaterial>,
    ring_glow: Handle<StandardMaterial>,
    photon: Handle<StandardMaterial>,
    photon2: Handle<StandardMaterial>,
    halo: Handle<StandardMaterial>,
    arc_top: Handle<StandardMaterial>,
    arc_bot: Handle<StandardMaterial>,
    disk: Handle<StandardMaterial>,
    disk_upper: Handle<StandardMaterial>,
    disk_doppler: Handle<StandardMaterial>,
    disk_veil: Handle<StandardMaterial>,
    jet: Handle<StandardMaterial>,
    dust_sprite: Handle<StandardMaterial>,
    particles: [Handle<StandardMaterial>; 5],
}

#[derive(Resource)]
struct BhState {
    speed: f32,
    bright: f32,
    flare_env: f32,
    arc_scroll: f32,
}

impl Default for BhState {
    fn default() -> Self {
        Self { speed: 0.6, bright: 0.85, flare_env: 0.0, arc_scroll: 0.0 }
    }
}

// ================= ruído / helpers =================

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
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale3(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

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

/// Value noise; `period > 0` = tileável em x nesse período de grade.
fn vnoise(x: f32, y: f32, seed: u32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let wrap = |i: i32| if period > 0 { i.rem_euclid(period) } else { i };
    let a = lattice(wrap(xi), wrap(yi), seed);
    let b = lattice(wrap(xi + 1), wrap(yi), seed);
    let c = lattice(wrap(xi), wrap(yi + 1), seed);
    let d = lattice(wrap(xi + 1), wrap(yi + 1), seed);
    mix(mix(a, b, u), mix(c, d, u), v)
}

fn fbm(x: f32, y: f32, seed: u32, octaves: u32, period: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0f32;
    let mut norm = 0.0;
    for o in 0..octaves {
        let p = if period > 0 { (period as f32 * freq) as i32 } else { 0 };
        sum += amp * vnoise(x * freq, y * freq, seed + o * 101, p);
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Texturas do BH em LINEAR (Rgba8Unorm), não sRGB: o valor autoral
/// é o multiplicador do emissivo HDR direto. Em sRGB, a decodificação
/// esmaga os tons escuros (0.26 -> 0.055) e as asas do disco somem.
fn make_image(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&px(x, y));
        }
    }
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    )
}

fn to_rgba(c: [f32; 3], a: f32) -> [u8; 4] {
    [
        (clamp01(c[0]) * 255.0) as u8,
        (clamp01(c[1]) * 255.0) as u8,
        (clamp01(c[2]) * 255.0) as u8,
        (clamp01(a) * 255.0) as u8,
    ]
}

/// Sampler com repeat em U (scroll/fluxo sem costura) e clamp em V.
fn repeat_u(mut img: Image) -> Image {
    let mut desc = ImageSamplerDescriptor::linear();
    desc.address_mode_u = ImageAddressMode::Repeat;
    desc.address_mode_v = ImageAddressMode::ClampToEdge;
    img.sampler = ImageSampler::Descriptor(desc);
    img
}

// ================= texturas procedurais =================

/// Disco: u = ângulo (tileável), v = raio (0 = borda interna
/// incandescente). Turbulência cisalhada em espiral, bandas
/// radiais, gaps escuros; cor branco -> âmbar -> laranja profundo.
/// RGB NÃO pré-multiplicado (o alfa escala o emissivo no shader).
fn disk_texture() -> Image {
    repeat_u(make_image(1024, 256, |x, y| {
        let u = x as f32 / 1024.0;
        let v = y as f32 / 256.0;
        // cisalhamento espiral: o padrão torce conforme o raio
        let su = u + v * 0.38;
        let turb = fbm(su * 56.0, v * 7.0, 7, 4, 56);
        let turb2 = fbm(su * 150.0 + 31.0, v * 16.0, 13, 3, 150);
        let clump = fbm(su * 18.0 + 7.0, v * 3.0, 29, 3, 18);
        // perfil radial de brilho: pico interno + decaimento
        let inner = (-v * 7.5).exp();
        let body = (1.0 - v).powf(0.80);
        let bands = 0.82 + 0.18 * (v * 90.0 + turb * 7.0).sin();
        let mut b = (inner * 0.55 + body * 1.25) * bands;
        b *= 0.62 + 0.58 * turb + 0.35 * (turb2 - 0.5).max(0.0) + 0.28 * clump;
        // gaps escuros tipo Cassini no meio do disco
        b *= 1.0 - 0.55 * (-((v - 0.46) / 0.045).powi(2)).exp();
        b *= 1.0 - 0.40 * (-((v - 0.70) / 0.035).powi(2)).exp();
        // rampa de cor por temperatura (raio)
        let mut c = mix3([1.0, 0.66, 0.28], [1.0, 0.38, 0.06], smoothstep(0.02, 0.34, v));
        c = mix3(c, [0.82, 0.20, 0.03], smoothstep(0.34, 0.72, v));
        c = mix3(c, [0.40, 0.09, 0.02], smoothstep(0.72, 1.0, v));
        c = scale3(c, b.clamp(0.0, 1.12));
        // alfa: sólido dentro, some na borda externa com buracos
        let mut a = smoothstep(1.0, 0.50, v) * (0.95 + 0.05 * turb);
        a = a.max(inner * 0.95);
        a *= smoothstep(0.0, 0.015, v) * 0.25 + 0.75;
        to_rgba(c, a.clamp(0.0, 1.0))
    }))
}

/// Camada Doppler ESTÁTICA (não gira com a turbulência): u = ângulo
/// no espaço do disco. Rotação com ang decrescente => lado que vem
/// é o esquerdo (theta = PI, u = 0.5): brilhante e azulado; lado
/// que vai (u = 0) escuro e avermelhado.
fn doppler_texture() -> Image {
    repeat_u(make_image(512, 128, |x, y| {
        let u = x as f32 / 512.0;
        let v = y as f32 / 128.0;
        let dop = -(u * TAU).cos(); // +1 vindo (esquerda), -1 indo
        let radial = (-v * 5.5).exp() * 0.9 + (1.0 - v).powf(1.6) * 0.55;
        let turb = fbm((u + v * 0.38) * 40.0, v * 6.0, 41, 3, 40);
        let streak = 0.65 + 0.55 * turb;
        let approaching = dop.max(0.0).powf(1.4);
        let receding = (-dop).max(0.0).powf(1.4);
        let mut c = scale3([0.50, 0.70, 1.20], approaching * radial * streak);
        c[0] += 0.55 * receding * radial * streak;
        c[1] += 0.10 * receding * radial * streak;
        c[2] += 0.02 * receding * radial * streak;
        let a = (radial * (0.18 + 0.82 * approaching) * smoothstep(1.0, 0.55, v))
            .clamp(0.0, 1.0);
        to_rgba(c, a)
    }))
}

/// Arco de lente (disco dobrado): u = ao longo do arco (fluxo),
/// v = através (0 = borda interna quente). Some nas pontas.
fn arc_texture() -> Image {
    repeat_u(make_image(1024, 128, |x, y| {
        let u = x as f32 / 1024.0;
        let v = y as f32 / 128.0;
        let flow = fbm(u * 64.0, v * 3.5, 53, 4, 64);
        let flow2 = fbm(u * 170.0 + 19.0, v * 7.0, 59, 3, 170);
        let inner = (-v * 4.2).exp();
        let mut b = inner * 1.15 + (1.0 - v).powf(1.8) * 0.55;
        b *= 0.40 + 0.90 * flow + 0.40 * (flow2 - 0.5).max(0.0);
        let mut c = mix3([1.0, 0.68, 0.30], [1.0, 0.40, 0.08], smoothstep(0.05, 0.55, v));
        c = mix3(c, [0.50, 0.13, 0.03], smoothstep(0.55, 1.0, v));
        c = scale3(c, b.clamp(0.0, 1.3));
        let ends = smoothstep(0.0, 0.16, u) * smoothstep(1.0, 0.84, u);
        let a = (smoothstep(1.0, 0.45, v) * (0.55 + 0.45 * flow) * ends).clamp(0.0, 1.0);
        to_rgba(c, a)
    }))
}

/// Brilho radial suave (flare / poeira / streak anamórfico).
fn glow_texture(streak: bool) -> Image {
    make_image(256, 256, |x, y| {
        let dx = x as f32 / 256.0 - 0.5;
        let dy = y as f32 / 256.0 - 0.5;
        let (sx, sy) = if streak { (dx * 1.15, dy * 9.0) } else { (dx, dy) };
        let d = (sx * sx + sy * sy).sqrt() * 2.0;
        let core = (-d * d * 6.0).exp();
        let halo = (-d * 2.4).exp() * 0.38;
        let b = (core + halo).clamp(0.0, 1.0);
        to_rgba([b, b, b], b)
    })
}

/// Anel de brilho (halo do anel de fótons, centro transparente p/
/// não lavar a sombra).
fn ring_glow_texture() -> Image {
    make_image(512, 512, |x, y| {
        let dx = x as f32 / 512.0 - 0.5;
        let dy = y as f32 / 512.0 - 0.5;
        let d = (dx * dx + dy * dy).sqrt() * 2.0; // 1 = borda do sprite
        // pico em d=0.62 (onde o anel de fótons fica no sprite)
        let ring = (-((d - 0.62) / 0.10).powi(2)).exp();
        let skirt = (-((d - 0.62) / 0.30).powi(2)).exp() * 0.30;
        let b = (ring * 0.85 + skirt).clamp(0.0, 1.0) * smoothstep(0.30, 0.52, d);
        to_rgba([b, b, b], b)
    })
}

/// Jato polar: u = ao longo do eixo (0 base -> 1 ponta), v = volta.
fn jet_texture() -> Image {
    repeat_u(make_image(256, 64, |x, y| {
        let u = x as f32 / 256.0;
        let v = y as f32 / 64.0;
        let knots = fbm(u * 22.0, v * 4.0, 67, 3, 0);
        let body = (1.0 - u).powf(1.7) * smoothstep(0.0, 0.10, u);
        let b = body * (0.35 + 0.85 * knots);
        to_rgba(scale3([0.55, 0.80, 1.15], b.clamp(0.0, 1.0)), b.clamp(0.0, 1.0))
    }))
}

/// Céu fonte (antes da lente): nebulosa violeta/azul profunda com
/// faixa galáctica diagonal, faixas de poeira e estrelas splatadas
/// (gaussianas de tamanhos/temperaturas variadas, poucas com
/// spikes). Buffer f32 p/ a passagem da lente amostrar bilinear.
fn sky_source(w: usize, h: usize) -> Vec<[f32; 3]> {
    let mut buf = vec![[0.0f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            // domain warp + densidade da nebulosa
            let wx = fbm(u * 3.0, v * 2.0, 11, 4, 0) - 0.5;
            let wy = fbm(u * 3.0 + 5.2, v * 2.0 + 1.3, 28, 4, 0) - 0.5;
            let density = fbm(u * 5.0 + wx * 1.7, v * 3.4 + wy * 1.3, 42, 5, 0);
            let detail = fbm(u * 15.0 + wx * 2.0, v * 10.0, 58, 4, 0);
            let dust = smoothstep(0.44, 0.72, fbm(u * 4.0 + 9.1, v * 2.8, 72, 4, 0));
            let mut glow = smoothstep(0.50, 0.98, density * 0.78 + detail * 0.34);
            glow *= 1.0 - dust * 0.94;
            // faixa galáctica diagonal (a lente vai entortá-la)
            let band_d = (v - (0.72 - u * 0.44)).abs();
            let band = (-(band_d / 0.16).powi(2)).exp()
                * (0.35 + 0.65 * fbm(u * 9.0, v * 6.0, 88, 4, 0))
                * (1.0 - dust * 0.75);
            let t = fbm(u * 2.5, v * 1.8, 97, 3, 0);
            let mut c = mix3([0.008, 0.016, 0.085], [0.075, 0.018, 0.150], t);
            c = mix3(c, [0.22, 0.05, 0.20], smoothstep(0.70, 0.98, glow) * 0.65);
            c = scale3(c, 0.06 + glow * 0.55);
            // brilho da faixa: azul-prateado com núcleo quente raro
            let band_c = mix3([0.05, 0.09, 0.22], [0.16, 0.08, 0.16], smoothstep(0.5, 0.95, band));
            c[0] += band_c[0] * band * 0.65;
            c[1] += band_c[1] * band * 0.65;
            c[2] += band_c[2] * band * 0.65;
            // preto profundo de base (casa com o céu existente)
            c[0] += 0.004;
            c[1] += 0.005;
            c[2] += 0.016;
            buf[y * w + x] = c;
        }
    }
    // estrelas: splat gaussiano, temperatura variada
    let star_colors: [[f32; 3]; 4] = [
        [1.0, 1.0, 1.0],
        [0.72, 0.84, 1.15],
        [1.15, 0.92, 0.70],
        [0.85, 0.78, 1.10],
    ];
    for i in 0..2800u32 {
        let sx = hash01(i * 7 + 101) * w as f32;
        let sy = hash01(i * 13 + 207) * h as f32;
        let mag = hash01(i * 29 + 311);
        let bright = 0.10 + mag.powi(6) * 1.5;
        let radius = 0.55 + mag.powi(3) * 1.9;
        let col = star_colors[(i % 4) as usize];
        let r_i = (radius * 3.0).ceil() as i32;
        for dy in -r_i..=r_i {
            for dx in -r_i..=r_i {
                let px = sx as i32 + dx;
                let py = sy as i32 + dy;
                if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 {
                    continue;
                }
                let d2 = (dx as f32).powi(2) + (dy as f32).powi(2);
                let g = (-d2 / (radius * radius)).exp() * bright;
                let cell = &mut buf[py as usize * w + px as usize];
                cell[0] += col[0] * g;
                cell[1] += col[1] * g;
                cell[2] += col[2] * g;
            }
        }
        // spikes de difração nas ~30 mais brilhantes
        if mag > 0.985 {
            let len = 7 + (mag * 14.0) as i32;
            for k in -len..=len {
                if k == 0 {
                    continue;
                }
                let fall = (1.0 - k.abs() as f32 / len as f32) * bright * 0.16;
                for (px, py) in [(sx as i32 + k, sy as i32), (sx as i32, sy as i32 + k)] {
                    if px >= 0 && py >= 0 && px < w as i32 && py < h as i32 {
                        let cell = &mut buf[py as usize * w + px as usize];
                        cell[0] += col[0] * fall;
                        cell[1] += col[1] * fall;
                        cell[2] += col[2] * fall;
                    }
                }
            }
        }
    }
    buf
}

fn sample_bilinear(buf: &[[f32; 3]], w: usize, h: usize, u: f32, v: f32) -> [f32; 3] {
    let x = (u.clamp(0.0, 1.0) * (w - 1) as f32).clamp(0.0, (w - 1) as f32);
    let y = (v.clamp(0.0, 1.0) * (h - 1) as f32).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let top = mix(buf[y0 * w + x0][c], buf[y0 * w + x1][c], fx);
        let bot = mix(buf[y1 * w + x0][c], buf[y1 * w + x1][c], fx);
        out[c] = mix(top, bot, fy);
    }
    out
}

/// Backdrop com lente gravitacional pré-computada.
/// p = posição em raios da sombra aparente; fonte beta =
/// p * (1 - (Re/|p|)^2), Re = 1.14. Magnificação multiplica o
/// brilho perto do anel; franja cromática radial só perto da
/// lente (R/B amostrados com Re +-1.6%); anel de Einstein com
/// brilho modulado por ângulo (nunca círculo chapado); alfa com
/// fade elíptico largo p/ fundir com o céu sem retângulo.
fn backdrop_texture() -> Image {
    const SW: usize = 1024;
    const SH: usize = 512;
    let src = sky_source(SW, SH);
    const W: u32 = 1536;
    const H: u32 = 768;
    const RE: f32 = 1.14;
    make_image(W, H, |x, y| {
        let u = x as f32 / W as f32;
        let v = y as f32 / H as f32;
        // posição local no plano (unidades de mundo), centro = BH
        let lx = (u - 0.5) * BACKDROP_SIZE.x;
        let ly = (0.5 - v) * BACKDROP_SIZE.y;
        let p = Vec2::new(lx, ly) / BACKDROP_SHADOW_R;
        let dist = p.length().max(0.02);
        // equação da lente (com franja cromática perto do anel)
        let chroma = 0.016 * (-((dist - RE) / 0.55).powi(2)).exp();
        let beta = |re: f32| p * (1.0 - (re / dist).powi(2));
        let to_uv = |b: Vec2| {
            (
                0.5 + b.x * BACKDROP_SHADOW_R / BACKDROP_SIZE.x,
                0.5 - b.y * BACKDROP_SHADOW_R / BACKDROP_SIZE.y,
            )
        };
        let (ru, rv) = to_uv(beta(RE * (1.0 + chroma)));
        let (gu, gv) = to_uv(beta(RE));
        let (bu, bv) = to_uv(beta(RE * (1.0 - chroma)));
        let sr = sample_bilinear(&src, SW, SH, ru, rv);
        let sg = sample_bilinear(&src, SW, SH, gu, gv);
        let sb = sample_bilinear(&src, SW, SH, bu, bv);
        let mut c = [sr[0], sg[1], sb[2]];
        // magnificação da lente: brilho explode perto do anel
        let mu = (1.0 / (1.0 - (RE / dist).powi(4)).abs().max(0.06)).min(4.2);
        let mu_k = 1.0 + (mu - 1.0) * 0.55 * smoothstep(3.2, 1.5, dist);
        c = scale3(c, mu_k);
        // anel de Einstein: fio brilhante modulado por ângulo
        let ang = p.y.atan2(p.x);
        let ang_mod = 0.45
            + 0.75 * fbm((ang / TAU + 0.5) * 24.0, 3.7, 113, 3, 24)
            + 0.35 * fbm((ang / TAU + 0.5) * 64.0, 9.1, 127, 2, 64);
        let ring = (-((dist - RE) / 0.060).powi(2)).exp() * ang_mod;
        let ring_warm = mix3([1.0, 0.90, 0.74], [0.80, 0.86, 1.10], 0.5 + 0.5 * ang.cos());
        c[0] += ring_warm[0] * ring * 1.30;
        c[1] += ring_warm[1] * ring * 1.30;
        c[2] += ring_warm[2] * ring * 1.30;
        // halo tênue da lente (poeira iluminada ao redor)
        let halo = (-((dist - RE) / 0.85).powi(2)).exp() * 0.05;
        c[0] += 0.85 * halo;
        c[1] += 0.72 * halo;
        c[2] += 0.95 * halo;
        // fade elíptico largo nas bordas (sem retângulo)
        let e = ((u - 0.5) * 2.0).powi(2) + ((v - 0.5) * 2.0).powi(2);
        let alpha = smoothstep(1.0, 0.30, e).powf(1.4);
        to_rgba(c, alpha)
    })
}

// ================= meshes customizadas =================

fn mesh_from(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Anel do disco no plano XZ: grade angular x radial (mais densa
/// dentro), leve flare vertical na borda externa (disco espesso).
fn disk_mesh(r_in: f32, r_out: f32, flare: f32) -> Mesh {
    const SEG: usize = 220;
    const RINGS: usize = 22;
    let mut positions = Vec::with_capacity((SEG + 1) * (RINGS + 1));
    let mut uvs = Vec::with_capacity((SEG + 1) * (RINGS + 1));
    let mut indices = Vec::with_capacity(SEG * RINGS * 6);
    for j in 0..=RINGS {
        let v = j as f32 / RINGS as f32;
        let r = r_in + (r_out - r_in) * v.powf(1.25);
        let y = flare * v.powi(3);
        for i in 0..=SEG {
            let u = i as f32 / SEG as f32;
            let a = u * TAU;
            positions.push([a.cos() * r, y, a.sin() * r]);
            uvs.push([u, v]);
        }
    }
    for j in 0..RINGS {
        for i in 0..SEG {
            let a = (j * (SEG + 1) + i) as u32;
            let b = a + 1;
            let c = a + (SEG + 1) as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    mesh_from(positions, uvs, indices)
}

/// Arco de lente: faixa em volta da sombra (plano XY, de frente
/// p/ a câmera), raio interno colado no anel de fótons, bojo
/// suave em direção à câmera no meio do arco.
fn arc_mesh(top: bool, width: f32, half_angle: f32) -> Mesh {
    const SEG: usize = 140;
    const ROWS: usize = 8;
    let mut positions = Vec::with_capacity((SEG + 1) * (ROWS + 1));
    let mut uvs = Vec::with_capacity((SEG + 1) * (ROWS + 1));
    let mut indices = Vec::with_capacity(SEG * ROWS * 6);
    let sign = if top { 1.0 } else { -1.0 };
    for j in 0..=ROWS {
        let v = j as f32 / ROWS as f32;
        let r = SHADOW_R + 0.85 + v * width;
        for i in 0..=SEG {
            let u = i as f32 / SEG as f32;
            let phi = (u * 2.0 - 1.0) * half_angle;
            let bulge = (1.0 - (phi / half_angle).powi(2)).max(0.0);
            positions.push([
                phi.sin() * r,
                sign * phi.cos() * r * 0.985,
                1.2 + bulge * 2.4 - v * 1.2,
            ]);
            uvs.push([u, v]);
        }
    }
    for j in 0..ROWS {
        for i in 0..SEG {
            let a = (j * (SEG + 1) + i) as u32;
            let b = a + 1;
            let c = a + (SEG + 1) as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    mesh_from(positions, uvs, indices)
}

/// Cone aberto do jato (eixo +Y a partir da origem), u ao longo.
fn jet_mesh(len: f32, r_base: f32, r_tip: f32) -> Mesh {
    const SEG: usize = 40;
    const ROWS: usize = 10;
    let mut positions = Vec::with_capacity((SEG + 1) * (ROWS + 1));
    let mut uvs = Vec::with_capacity((SEG + 1) * (ROWS + 1));
    let mut indices = Vec::with_capacity(SEG * ROWS * 6);
    for j in 0..=ROWS {
        let u = j as f32 / ROWS as f32;
        let r = mix(r_base, r_tip, u.powf(1.3));
        for i in 0..=SEG {
            let a = i as f32 / SEG as f32 * TAU;
            positions.push([a.cos() * r, u * len, a.sin() * r]);
            uvs.push([u, i as f32 / SEG as f32]);
        }
    }
    for j in 0..ROWS {
        for i in 0..SEG {
            let a = (j * (SEG + 1) + i) as u32;
            let b = a + 1;
            let c = a + (SEG + 1) as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    mesh_from(positions, uvs, indices)
}

// ================= materiais =================

/// Aditivo: base preta + emissivo HDR. ATENÇÃO: `unlit: true` no
/// Bevy 0.20 ignora o emissivo por completo (out = base_color) —
/// era isso que apagava o BH v1. Lit com base preta e reflectance
/// 0 = só o emissivo aparece (escalado pelo alfa da textura).
fn additive(tex: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, 1.0),
        base_color_texture: tex.clone(),
        emissive_texture: tex,
        emissive: LinearRgba::new(1.0, 1.0, 1.0, 1.0),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    }
}

// ================= spawn =================

fn spawn_black_hole(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let disk_tex = images.add(disk_texture());
    let doppler_tex = images.add(doppler_texture());
    let arc_tex = images.add(arc_texture());
    let glow_tex = images.add(glow_texture(false));
    let streak_tex = images.add(glow_texture(true));
    let ring_glow_tex = images.add(ring_glow_texture());
    let jet_tex = images.add(jet_texture());
    let backdrop_tex = images.add(backdrop_texture());

    let mats = BhMats {
        backdrop: materials.add(StandardMaterial {
            base_color: Color::srgba(0.0, 0.0, 0.0, 1.0),
            base_color_texture: Some(backdrop_tex.clone()),
            emissive_texture: Some(backdrop_tex),
            emissive: LinearRgba::new(0.85, 0.85, 0.9, 1.0),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            fog_enabled: false,
            ..default()
        }),
        flare: materials.add(additive(Some(glow_tex.clone()))),
        streak: materials.add(additive(Some(streak_tex))),
        ring_glow: materials.add(additive(Some(ring_glow_tex))),
        photon: materials.add(additive(None)),
        photon2: materials.add(additive(None)),
        halo: materials.add(additive(None)),
        arc_top: materials.add(additive(Some(arc_tex.clone()))),
        arc_bot: materials.add(additive(Some(arc_tex))),
        disk: materials.add(additive(Some(disk_tex.clone()))),
        disk_upper: materials.add(additive(Some(disk_tex.clone()))),
        disk_doppler: materials.add(additive(Some(doppler_tex))),
        disk_veil: materials.add(additive(Some(disk_tex))),
        jet: materials.add(additive(Some(jet_tex))),
        dust_sprite: materials.add(additive(Some(glow_tex))),
        particles: [
            materials.add(additive(None)),
            materials.add(additive(None)),
            materials.add(additive(None)),
            materials.add(additive(None)),
            materials.add(additive(None)),
        ],
    };
    commands.insert_resource(BhMats {
        backdrop: mats.backdrop.clone(),
        flare: mats.flare.clone(),
        streak: mats.streak.clone(),
        ring_glow: mats.ring_glow.clone(),
        photon: mats.photon.clone(),
        photon2: mats.photon2.clone(),
        halo: mats.halo.clone(),
        arc_top: mats.arc_top.clone(),
        arc_bot: mats.arc_bot.clone(),
        disk: mats.disk.clone(),
        disk_upper: mats.disk_upper.clone(),
        disk_doppler: mats.disk_doppler.clone(),
        disk_veil: mats.disk_veil.clone(),
        jet: mats.jet.clone(),
        dust_sprite: mats.dust_sprite.clone(),
        particles: mats.particles.clone(),
    });

    // ---- backdrop do espaço-tempo distorcido ----
    commands.spawn((
        BhPulse { base: Vec3::ONE, amp: 0.0035 },
        Mesh3d(meshes.add(Rectangle::new(BACKDROP_SIZE.x, BACKDROP_SIZE.y))),
        MeshMaterial3d(mats.backdrop.clone()),
        Transform::from_translation(BACKDROP_POS),
    ));

    // ---- pai frontal: flare, sombra, anéis, arcos de lente ----
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.0, 0.0, 0.0),
        emissive: LinearRgba::new(0.0, 0.0, 0.0, 1.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands
        .spawn((Transform::from_translation(BH_POS), Visibility::default()))
        .with_children(|p| {
            // flare quente atrás de tudo
            p.spawn((
                Mesh3d(meshes.add(Rectangle::new(215.0, 215.0))),
                MeshMaterial3d(mats.flare.clone()),
                Transform::from_xyz(0.0, 0.0, -14.0),
            ));
            // streak anamórfico horizontal pelo centro
            p.spawn((
                Mesh3d(meshes.add(Rectangle::new(250.0, 26.0))),
                MeshMaterial3d(mats.streak.clone()),
                Transform::from_xyz(0.0, 0.0, -9.0)
                    .with_rotation(Quat::from_rotation_z(DISK_ROLL)),
            ));
            // sombra perfeita
            p.spawn((
                Mesh3d(meshes.add(Sphere::new(SHADOW_R).mesh().uv(56, 40))),
                MeshMaterial3d(shadow_mat),
                Transform::default(),
            ));
            // anel de fótons HDR (toro deitado no XZ: girar p/ XY)
            p.spawn((
                BhPulse { base: Vec3::ONE, amp: 0.008 },
                Mesh3d(meshes.add(
                    Torus::new(SHADOW_R + 0.75, 0.42)
                        .mesh()
                        .minor_resolution(12)
                        .major_resolution(160),
                )),
                MeshMaterial3d(mats.photon.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            ));
            // segundo fio, mais fino e externo
            p.spawn((
                Mesh3d(meshes.add(
                    Torus::new(SHADOW_R + 1.85, 0.17)
                        .mesh()
                        .minor_resolution(8)
                        .major_resolution(160),
                )),
                MeshMaterial3d(mats.photon2.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            ));
            // halo lenteado grosso e tênue
            p.spawn((
                Mesh3d(meshes.add(
                    Torus::new(SHADOW_R + 2.4, 1.9)
                        .mesh()
                        .minor_resolution(14)
                        .major_resolution(110),
                )),
                MeshMaterial3d(mats.halo.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(1.0, 1.10, 1.0)),
            ));
            // brilho do anel (sprite com centro transparente)
            p.spawn((
                Mesh3d(meshes.add(Rectangle::new(66.0, 66.0))),
                MeshMaterial3d(mats.ring_glow.clone()),
                Transform::from_xyz(0.0, 0.0, 6.0),
            ));
            // arcos de lente: disco dobrado por cima (grosso) e por
            // baixo (fino) — assinatura Gargantua
            p.spawn((
                Mesh3d(meshes.add(arc_mesh(true, 8.6, 1.28))),
                MeshMaterial3d(mats.arc_top.clone()),
                Transform::from_rotation(Quat::from_rotation_z(DISK_ROLL)),
            ));
            p.spawn((
                Mesh3d(meshes.add(arc_mesh(false, 4.6, 1.18))),
                MeshMaterial3d(mats.arc_bot.clone()),
                Transform::from_rotation(Quat::from_rotation_z(DISK_ROLL)),
            ));
        });

    // ---- pai inclinado: disco, véu, jatos, partículas ----
    let tilt = Quat::from_euler(EulerRot::XYZ, DISK_TILT, 0.0, DISK_ROLL);
    commands
        .spawn((
            Transform::from_translation(BH_POS).with_rotation(tilt),
            Visibility::default(),
        ))
        .with_children(|p| {
            // véu externo tênue (disco estendido, poeira quente)
            p.spawn((
                BhSpin { speed: 0.55 },
                Mesh3d(meshes.add(disk_mesh(DISK_OUT - 6.0, VEIL_OUT, 2.6))),
                MeshMaterial3d(mats.disk_veil.clone()),
                Transform::from_xyz(0.0, -0.7, 0.0),
            ));
            // disco principal (turbulência gira)
            p.spawn((
                BhSpin { speed: 1.0 },
                Mesh3d(meshes.add(disk_mesh(DISK_IN, DISK_OUT, 1.6))),
                MeshMaterial3d(mats.disk.clone()),
                Transform::default(),
            ));
            // camada superior fina, gira mais rápido (parallax)
            p.spawn((
                BhSpin { speed: 1.45 },
                Mesh3d(meshes.add(disk_mesh(DISK_IN + 1.2, 46.0, 0.8))),
                MeshMaterial3d(mats.disk_upper.clone()),
                Transform::from_xyz(0.0, 1.05, 0.0),
            ));
            // Doppler estático por cima (não gira)
            p.spawn((
                Mesh3d(meshes.add(disk_mesh(DISK_IN, DISK_OUT, 1.6))),
                MeshMaterial3d(mats.disk_doppler.clone()),
                Transform::from_xyz(0.0, 0.35, 0.0),
            ));
            // jatos polares sutis (cones aditivos nos dois polos)
            let jet_mesh_h = meshes.add(jet_mesh(62.0, 3.4, 10.5));
            for sign in [1.0f32, -1.0] {
                p.spawn((
                    Mesh3d(jet_mesh_h.clone()),
                    MeshMaterial3d(mats.jet.clone()),
                    Transform::from_xyz(0.0, sign * (SHADOW_R * 0.55), 0.0)
                        .with_rotation(if sign > 0.0 {
                            Quat::IDENTITY
                        } else {
                            Quat::from_rotation_x(PI)
                        }),
                ));
            }
            // poeira cósmica: sprites grandes e tênues no plano
            let dust_mesh = meshes.add(Rectangle::new(1.0, 1.0));
            for i in 0..22u32 {
                let a = hash01(i * 17 + 3) * TAU;
                let r = 34.0 + hash01(i * 23 + 5) * 58.0;
                let s = 26.0 + hash01(i * 31 + 7) * 44.0;
                p.spawn((
                    Mesh3d(dust_mesh.clone()),
                    MeshMaterial3d(mats.dust_sprite.clone()),
                    Transform::from_xyz(
                        a.cos() * r,
                        (hash01(i * 37 + 11) - 0.5) * 13.0,
                        a.sin() * r,
                    )
                    // deita no plano do disco (billboard aproximado
                    // p/ a câmera frontal, que vê o disco inclinado)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2 + DISK_TILT))
                    .with_scale(Vec3::new(s, s * 0.55, 1.0)),
                ));
            }
            // partículas: 1 mesh alongado compartilhado, 5 materiais
            let pmesh = meshes.add(Sphere::new(1.0).mesh().uv(7, 5));
            // disco: espiral até o horizonte
            for i in 0..2000u32 {
                let h1 = hash01(i * 7 + 1);
                let h2 = hash01(i * 13 + 5);
                let h3 = hash01(i * 29 + 11);
                let r = DISK_IN + 0.7 + (DISK_OUT - DISK_IN) * h1.powf(1.55);
                let ang = h2 * TAU;
                let thick = 0.35 + (r - DISK_IN) * 0.045;
                let y = (h3 - 0.5) * 2.0 * thick;
                let size = 0.10 + hash01(i * 41 + 3).powf(2.0) * 0.34;
                p.spawn((
                    BhParticle { kind: 0, r, ang, y, size, seed: h3 },
                    Mesh3d(pmesh.clone()),
                    MeshMaterial3d(mats.particles[(i % 3) as usize].clone()),
                    Transform::from_xyz(ang.cos() * r, y, ang.sin() * r),
                ));
            }
            // poeira orbital distante (violeta/azul, lenta)
            for i in 0..420u32 {
                let h1 = hash01(i * 43 + 101);
                let h2 = hash01(i * 47 + 103);
                let h3 = hash01(i * 53 + 107);
                let r = 30.0 + h1.powf(1.3) * 62.0;
                let ang = h2 * TAU;
                let y = (h3 - 0.5) * (4.0 + r * 0.16);
                let size = 0.16 + hash01(i * 59 + 109) * 0.5;
                p.spawn((
                    BhParticle { kind: 1, r, ang, y, size, seed: h3 },
                    Mesh3d(pmesh.clone()),
                    MeshMaterial3d(mats.particles[3].clone()),
                    Transform::from_xyz(ang.cos() * r, y, ang.sin() * r),
                ));
            }
            // jato: sobe pelos polos e some
            for i in 0..180u32 {
                let h1 = hash01(i * 61 + 201);
                let h2 = hash01(i * 67 + 203);
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                p.spawn((
                    BhParticle {
                        kind: 2,
                        r: 12.0 + h1 * 62.0,
                        ang: h2 * TAU,
                        y: sign,
                        size: 0.14 + hash01(i * 71 + 207) * 0.3,
                        seed: h1,
                    },
                    Mesh3d(pmesh.clone()),
                    MeshMaterial3d(mats.particles[4].clone()),
                    Transform::from_xyz(0.0, sign * 20.0, 0.0),
                ));
            }
        });
}

// ================= animação / reação musical =================

fn animate_black_hole(
    time: Res<Time>,
    music: Res<crate::music::Music>,
    field: Res<crate::light::FieldColors>,
    mats: Res<BhMats>,
    mut state: ResMut<BhState>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut particles: Query<(&mut BhParticle, &mut Transform), Without<BhSpin>>,
    mut spins: Query<(&BhSpin, &mut Transform), Without<BhParticle>>,
    mut pulses: Query<(&BhPulse, &mut Transform), (Without<BhParticle>, Without<BhSpin>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    // velocidade/brilho alvo por estado musical
    let (speed_t, bright_t, ring_extra) = match music.musical_state.as_str() {
        "DROP" => (2.35, 1.62, 1.10),
        "HIGH_ENERGY" => (1.65, 1.32, 1.0),
        "BUILDUP" => (1.0 + energy * 1.05, 1.0 + energy * 0.5, 1.0),
        "GROOVE" => (1.0, 1.06, 1.0),
        "BREAKDOWN" | "LOW_ENERGY" => (0.42, 0.92, 1.22),
        _ => (0.58, 0.82, 1.05),
    };
    let silence_k = match music.silence_stage {
        2 => 0.045,
        1 => 0.38,
        _ => 1.0,
    };
    // suaviza transições (silêncio corta rápido, volta majestoso)
    let k_speed = 1.0 - (-dt * 2.2).exp();
    let k_bright = 1.0 - (-dt * if music.silence_stage >= 2 { 9.0 } else { 3.2 }).exp();
    state.speed += (speed_t - state.speed) * k_speed;
    state.bright += (bright_t * silence_k - state.bright) * k_bright;
    let speed_k = state.speed;
    let bright_k = state.bright;
    // flare de drop com decaimento
    if music.drop_edge || music.impact_edge {
        state.flare_env = 1.0;
    }
    state.flare_env *= (-dt * 1.7).exp();
    let flare_env = state.flare_env;

    let kick_env = if music.playing { (-music.beat_phase * 5.5).exp() } else { 0.0 };
    let kick_inst = music.instruments.kick.clamp(0.0, 1.0);
    let pulse = (1.0 + 0.26 * kick_env + 0.34 * kick_inst + 0.55 * flare_env) * bright_k;

    // cores: campo normalizado tinge sem roubar o branco-âmbar
    let norm = |c: [f32; 3]| {
        let m = c[0].max(c[1]).max(c[2]).max(0.001);
        [c[0] / m, c[1] / m, c[2] / m]
    };
    let f = norm(field.field);
    let a = norm(field.accent);
    let disk_tint = mix3([1.0, 0.99, 0.96], f, 0.16);
    let ring_tint = mix3([1.0, 0.97, 0.92], a, 0.28);
    let flare_tint = mix3([1.0, 0.88, 0.72], f, 0.38);

    let set = |materials: &mut Assets<StandardMaterial>,
               h: &Handle<StandardMaterial>,
               c: [f32; 3],
               k: f32| {
        if let Some(mut m) = materials.get_mut(h) {
            m.emissive = LinearRgba::new(c[0] * k, c[1] * k, c[2] * k, 1.0);
        }
    };
    // backdrop: céu lenteado respira no kick, apaga no silêncio
    set(
        &mut materials,
        &mats.backdrop,
        mix3([0.92, 0.94, 1.05], f, 0.10),
        (0.40 + 0.14 * kick_env + 0.26 * flare_env) * bright_k.max(0.06),
    );
    set(&mut materials, &mats.disk, disk_tint, 1.60 * pulse);
    set(&mut materials, &mats.disk_upper, disk_tint, 0.35 * pulse);
    set(&mut materials, &mats.disk_doppler, [1.0, 1.0, 1.0], 0.75 * pulse);
    set(&mut materials, &mats.disk_veil, mix3(disk_tint, f, 0.25), 0.22 * pulse);
    set(&mut materials, &mats.arc_top, disk_tint, 1.05 * pulse);
    set(&mut materials, &mats.arc_bot, disk_tint, 0.60 * pulse);
    set(&mut materials, &mats.photon, ring_tint, 2.0 * pulse * ring_extra);
    set(&mut materials, &mats.photon2, ring_tint, 1.3 * pulse * ring_extra);
    set(&mut materials, &mats.halo, mix3(f, [1.0, 0.9, 0.8], 0.4), 0.15 * pulse);
    set(&mut materials, &mats.ring_glow, ring_tint, 0.22 * pulse * ring_extra);
    let flare_k = (0.04 + 0.07 * kick_env + 0.26 * flare_env) * bright_k;
    set(&mut materials, &mats.flare, flare_tint, flare_k);
    set(&mut materials, &mats.streak, flare_tint, flare_k * 0.9);
    set(
        &mut materials,
        &mats.jet,
        mix3([0.55, 0.80, 1.15], a, 0.30),
        (0.18 + 0.40 * flare_env + 0.12 * kick_inst) * bright_k,
    );
    set(&mut materials, &mats.dust_sprite, mix3([0.45, 0.38, 0.75], f, 0.35), 0.07 * bright_k);
    set(&mut materials, &mats.particles[0], [1.0, 0.74, 0.44], 0.85 * pulse);
    set(&mut materials, &mats.particles[1], [1.0, 0.44, 0.10], 0.80 * pulse);
    set(&mut materials, &mats.particles[2], mix3(f, [1.0, 1.0, 1.0], 0.45), 0.75 * pulse);
    set(&mut materials, &mats.particles[3], mix3([0.55, 0.62, 1.05], f, 0.4), 0.90 * bright_k);
    set(
        &mut materials,
        &mats.particles[4],
        mix3([0.62, 0.85, 1.15], a, 0.25),
        (1.0 + 1.2 * flare_env) * bright_k,
    );

    // fluxo dos arcos: scroll de UV ao longo do arco
    state.arc_scroll = (state.arc_scroll + dt * 0.045 * speed_k).fract();
    for h in [&mats.arc_top, &mats.arc_bot] {
        if let Some(mut m) = materials.get_mut(h) {
            m.uv_transform.translation = Vec2::new(state.arc_scroll, 0.0);
        }
    }
    // disco gira (ang decrescente = lado que vem à esquerda)
    for (spin, mut tr) in &mut spins {
        tr.rotate_y(-dt * 0.115 * speed_k * spin.speed);
    }
    // pulso de escala no kick (anel/backdrop)
    let pulse_s = 1.0 + kick_env * 0.9 + flare_env * 1.6;
    for (bp, mut tr) in &mut pulses {
        tr.scale = bp.base * (1.0 + bp.amp * pulse_s * bright_k.min(1.4));
    }
    // partículas
    for (mut pt, mut tr) in &mut particles {
        match pt.kind {
            0 => {
                // órbita kepleriana + espiral p/ dentro (sucção)
                let om = 52.0 / pt.r.powf(1.5) * speed_k;
                pt.ang -= om * dt;
                pt.r -= dt * speed_k * (0.16 + 8.5 / pt.r);
                if pt.r < DISK_IN + 0.35 {
                    pt.r = DISK_OUT - 1.5 - pt.seed * 9.0;
                    pt.ang = pt.seed * TAU + t * 0.11;
                }
                let heat = 1.0 + (DISK_OUT - pt.r) / DISK_OUT * 0.85;
                // alongamento tangencial: cresce perto do horizonte
                let stretch = 1.6 + 110.0 / pt.r;
                let bob = (t * (0.6 + pt.seed) + pt.seed * 40.0).sin() * 0.12;
                tr.translation =
                    Vec3::new(pt.ang.cos() * pt.r, pt.y + bob, pt.ang.sin() * pt.r);
                tr.rotation = Quat::from_rotation_y(FRAC_PI_2 - pt.ang);
                tr.scale = Vec3::new(
                    pt.size * stretch * heat * (1.0 + 0.22 * kick_env),
                    pt.size * 0.52 * heat,
                    pt.size * 0.52 * heat,
                );
            }
            1 => {
                let om = 13.0 / pt.r.powf(1.5) * (0.35 + 0.65 * speed_k);
                pt.ang -= om * dt;
                let bob = (t * 0.35 + pt.seed * 31.0).sin() * 0.5;
                tr.translation =
                    Vec3::new(pt.ang.cos() * pt.r, pt.y + bob, pt.ang.sin() * pt.r);
                tr.rotation = Quat::from_rotation_y(FRAC_PI_2 - pt.ang);
                tr.scale = Vec3::new(pt.size * 2.6, pt.size * 0.6, pt.size * 0.6);
            }
            _ => {
                // jato: acelera p/ fora, abre em cone, renasce no polo
                pt.r += dt * (13.0 + pt.r * 0.22) * (0.55 + 0.45 * speed_k);
                if pt.r > 80.0 {
                    pt.r = 13.0 + pt.seed * 6.0;
                    pt.ang = pt.seed * TAU + t * 0.7;
                }
                let spread = 1.2 + pt.r * 0.10;
                let fade = (1.0 - (pt.r - 13.0) / 67.0).clamp(0.15, 1.0);
                tr.translation = Vec3::new(
                    pt.ang.cos() * spread * pt.seed,
                    pt.y * pt.r,
                    pt.ang.sin() * spread * pt.seed,
                );
                tr.rotation = Quat::from_rotation_z(FRAC_PI_2);
                tr.scale = Vec3::new(
                    pt.size * 7.0 * fade,
                    pt.size * 0.7 * fade,
                    pt.size * 0.7 * fade,
                );
            }
        }
    }
}
