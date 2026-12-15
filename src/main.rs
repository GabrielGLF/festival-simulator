//! Show3D / Festival Simulator — mainstage open air (estilo
//! Tomorrowland) ao entardecer/noite, em Bevy -> WebAssembly.
//!
//! Marco FIRST BEAT: a cena reage a musica de verdade via Festival
//! Bridge (ver src/music.rs e docs/ARQUITETURA.md). Sem Bridge, roda
//! em demo interno rotulado no HUD.
//!
//! Fase 5 — PALCO REALISTA: a silhueta fantasia da Fase 4 (portal,
//! petalas, espirais, coroas, asas escalonadas, letreiro) continua,
//! mas agora e CONSTRUIDA como producao real de festival: truss de
//! aluminio com cordas e travamentos modelados, andaimes com
//! contraventamento e lastro, line arrays curvos com gabinetes e
//! grades, telao de cabinets LED com grade de pixels, cabine de DJ
//! detalhada, cases, escadas, grades de seguranca (mojo barrier),
//! cabos e rampas. Materiais PBR com desgaste/sujeira procedural
//! (texturas geradas em codigo, sem assets binarios). Estrutura
//! 100% RIGIDA: so brilho/cor de LED, feixes e pessoas reagem.
//!
//! Performance: quase tudo sai de um kit compartilhado (mesh unitaria
//! escalada + poucos materiais), entao o Bevy agrupa em draws
//! instanciados. Materiais de LED/blinder/feixe sao "bucketizados"
//! por posicao no chase/paridade/cor — o Light Engine escreve o
//! mesmo valor em todas as entidades do bucket, entao compartilhar o
//! handle e seguro e corta dezenas de draw calls.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

mod crowd;
mod light;
#[allow(dead_code)]
mod meshkit;
mod music;
mod post;
mod scenery;
use crowd::CrowdPlugin;
use light::LightPlugin;
use music::{Music, MusicPlugin};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Show3D — Festival".into(),
                        canvas: Some("#bevy".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: false,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .insert_resource(ClearColor(post::clear_color()))
        .add_plugins((MusicPlugin, CrowdPlugin, LightPlugin, scenery::SceneryPlugin, post::PostPlugin))
        .add_systems(Startup, setup)
        // Luz, telao, efeitos e camera: Light Engine (src/light.rs).
        .add_systems(Update, (rotate_ferris, sway_flags, twinkle_bulbs, bob_dj, rotate_gears))
        .add_systems(PostUpdate, sync_beam_heads.before(TransformSystems::Propagate))
        .run();
}

// ---------- marcadores (interface com src/light.rs — nao mudar) ----------
#[derive(Component)]
pub(crate) struct BeamPivot {
    pub idx: usize,
    pub row: u8,
    pub phase: f32,
    pub base_tilt: f32,
    pub mat: Handle<StandardMaterial>,
}

/// Cabeca fisica do moving head: entidade separada do BeamPivot
/// (o Light Engine esconde os filhos do pivo ao anexar a volumetria
/// dele) que copia a rotacao do pivo a cada frame.
#[derive(Component)]
struct BeamHead {
    idx: usize,
}

#[derive(Component)]
struct FerrisWheel;

#[derive(Component)]
struct Flag {
    phase: f32,
}

#[derive(Component)]
pub(crate) struct ScreenMat {
    pub mat: Handle<StandardMaterial>,
    pub image: Handle<Image>,
}

/// Painel LED (torres, asas, faixa da plataforma): pulsa so o brilho
/// do conteudo no beat. A geometria do palco NUNCA escala/mexe com a
/// musica (feedback do Gabriel: estrutura rigida, nada gelatinoso).
#[derive(Component)]
pub(crate) struct LedPulseMat {
    pub mat: Handle<StandardMaterial>,
    pub base: LinearRgba,
    /// Posicao na sequencia do chase (0=asa esq ... 4=asa dir).
    pub order: f32,
    /// 0 = painel da torre (cor solida), 1 = asa (textura), 2 = faixa.
    pub kind: u8,
}

/// Lampada do truss que vira blinder (flash branco no kick/drop).
#[derive(Component)]
pub(crate) struct BlinderMat {
    pub mat: Handle<StandardMaterial>,
    pub idx: usize,
}

#[derive(Component)]
struct BulbMat {
    mat: Handle<StandardMaterial>,
    phase: f32,
}

#[derive(Component)]
struct DjFigure;

#[derive(Component)]
struct GearDecor {
    dir: f32,
}

#[derive(Component)]
pub(crate) struct WashLight {
    pub base_intensity: f32,
    pub idx: usize,
}

// ---------- ruido procedural tileavel (base de todas as texturas) ----------
fn hash2(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut h = (ix as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((iy as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

/// Value noise com lattice que envolve (periodo inteiro = tileavel).
fn vnoise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let (x, y) = (u * period as f32, v * period as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - xi as f32, y - yi as f32);
    let (sx, sy) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let w = |a: i32| a.rem_euclid(period);
    let a = hash2(w(xi), w(yi), seed);
    let b = hash2(w(xi + 1), w(yi), seed);
    let c = hash2(w(xi), w(yi + 1), seed);
    let d = hash2(w(xi + 1), w(yi + 1), seed);
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

/// fBm tileavel em u,v 0..1.
fn fbm(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0f32, 0.55f32, 0.0f32);
    let mut period = base_period.max(1);
    for o in 0..octaves {
        sum += amp * vnoise(u, v, period, seed + o * 131);
        norm += amp;
        amp *= 0.55;
        period *= 2;
    }
    sum / norm
}

fn make_image(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    make_image_fmt(w, h, TextureFormat::Rgba8UnormSrgb, px)
}

/// Textura linear (mapas de rugosidade/metalicidade nao sao cor).
fn make_image_linear(w: u32, h: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    make_image_fmt(w, h, TextureFormat::Rgba8Unorm, px)
}

fn make_image_fmt(
    w: u32,
    h: u32,
    format: TextureFormat,
    px: impl Fn(u32, u32) -> [u8; 4],
) -> Image {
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
        format,
        RenderAssetUsages::default(),
    )
}

/// Sampler com repeticao: o padrao do Bevy e ClampToEdge, que borra a
/// borda quando o UV passa de 1 (era o que acontecia no scroll das
/// asas e em qualquer textura tileada com uv_transform > 1).
fn repeat_sampler(mut img: Image, anisotropy: u16) -> Image {
    let mut desc = ImageSamplerDescriptor::linear();
    desc.set_address_mode(ImageAddressMode::Repeat);
    if anisotropy > 1 {
        desc.set_anisotropic_filter(anisotropy);
    }
    img.sampler = ImageSampler::Descriptor(desc);
    img
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        ((a[0] + (b[0] - a[0]) * t) * 255.0) as u8,
        ((a[1] + (b[1] - a[1]) * t) * 255.0) as u8,
        ((a[2] + (b[2] - a[2]) * t) * 255.0) as u8,
        255,
    ]
}

fn gray(v: f32) -> [u8; 4] {
    let b = (v.clamp(0.0, 1.0) * 255.0) as u8;
    [b, b, b, 255]
}

/// Fonte bitmap 5x7 desenhada em codigo (letreiro, stencil de case).
fn glyph(ch: char) -> [&'static str; 7] {
    match ch {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'N' => ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    }
}

/// Mascara de texto (true = pixel aceso), origem no canto superior
/// esquerdo, escala inteira por pixel da fonte.
fn text_mask(word: &str, w: u32, h: u32, scale: u32, cx: u32, cy: u32) -> Vec<bool> {
    let mut mask = vec![false; (w * h) as usize];
    let text_w = word.len() as u32 * 6 * scale - scale;
    let text_h = 7 * scale;
    let x0 = cx.saturating_sub(text_w / 2);
    let y0 = cy.saturating_sub(text_h / 2);
    for (i, ch) in word.chars().enumerate() {
        let g = glyph(ch);
        for gy in 0..7u32 {
            for gx in 0..5u32 {
                if g[gy as usize].as_bytes()[gx as usize] != b'#' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let x = x0 + (i as u32 * 6 + gx) * scale + dx;
                        let y = y0 + gy * scale + dy;
                        if x < w && y < h {
                            mask[(y * w + x) as usize] = true;
                        }
                    }
                }
            }
        }
    }
    mask
}

// ---------- texturas: ceu, telao, letreiro, bandeiras, pista ----------
/// Ceu de noite de festival + lua. ATENCAO: a textura aparece
/// invertida verticalmente no backdrop (confirmado na foto real da
/// Fase 1), entao geramos a imagem ja de cabeca para baixo: a
/// primeira linha e o horizonte.
fn sky_texture() -> Image {
    make_image(1024, 512, |x, y| {
        let (u, t) = (x as f32 / 1023.0, y as f32 / 511.0);
        let mut c = if t < 0.10 {
            lerp3([0.98, 0.42, 0.16], [0.72, 0.16, 0.42], t / 0.10)
        } else if t < 0.30 {
            lerp3([0.72, 0.16, 0.42], [0.26, 0.10, 0.46], (t - 0.10) / 0.20)
        } else if t < 0.62 {
            lerp3([0.26, 0.10, 0.46], [0.05, 0.05, 0.22], (t - 0.30) / 0.32)
        } else {
            lerp3([0.05, 0.05, 0.22], [0.012, 0.016, 0.07], (t - 0.62) / 0.38)
        };
        // nebulosidade sutil quebrando o gradiente chapado
        let neb = fbm(u, t, 6, 4, 77);
        c[0] = (c[0] as f32 + neb * 14.0) as u8;
        c[2] = (c[2] as f32 + neb * 22.0) as u8;
        // estrelas na parte alta (hash deterministico, 2 tamanhos)
        if t > 0.36 {
            let h = hash2(x as i32, y as i32, 9);
            if h > 0.9993 {
                c = [235, 240, 255, 255];
            } else if h > 0.9982 {
                c = [120, 130, 180, 255];
            }
        }
        // lua com halo, alto a esquerda (longe do letreiro)
        let d = ((u - 0.16) * 2.26).powi(2) + (t - 0.84).powi(2);
        if d < 0.0016 {
            let crater = fbm(u * 40.0, t * 40.0, 8, 3, 31);
            let v = 0.82 + crater * 0.18;
            c = [(v * 240.0) as u8, (v * 244.0) as u8, 255, 255];
        } else if d < 0.02 {
            let halo = (1.0 - d / 0.02) * 0.35;
            c = [
                (c[0] as f32 + halo * 120.0) as u8,
                (c[1] as f32 + halo * 130.0) as u8,
                (c[2] as f32 + halo * 170.0) as u8,
                255,
            ];
        }
        c
    })
}

/// Telao LED: conteudo inicial (o Light Engine redesenha a 20 Hz por
/// cima, mesmo tamanho 512x256 — nao mudar as dimensoes).
fn screen_texture() -> Image {
    let (w, h) = (512u32, 256u32);
    make_image(w, h, |x, y| {
        let u = x as f32 / w as f32;
        let v = 1.0 - y as f32 / h as f32;
        let mut c = if v < 0.62 {
            lerp3([0.10, 0.0, 0.30], [0.85, 0.10, 0.55], v / 0.62)
        } else {
            lerp3([0.05, 0.0, 0.18], [0.02, 0.0, 0.10], (v - 0.62) / 0.38)
        };
        let (cx, cy, r) = (0.5f32, 0.60f32, 0.30f32);
        let d = ((u - cx) * 2.0).powi(2) + (v - cy).powi(2);
        if d < r * r {
            let slit = v > 0.62 && ((v * 40.0) as i32 % 4 == 0);
            if !slit {
                c = lerp3([1.0, 0.85, 0.25], [1.0, 0.30, 0.45], (v / 0.9).clamp(0.0, 1.0));
            }
        }
        if v >= 0.62 {
            let gy = ((v - 0.62) / 0.38).powf(1.6);
            let hline = (gy * 14.0).fract() < 0.14;
            let vline = (((u - 0.5) * (2.0 + gy * 10.0)).fract().abs()) < 0.05;
            if hline || vline {
                c = [40, 230, 255, 255];
            }
        }
        c
    })
}

/// Grade de pixels LED (overlay transparente sobre telao/asas/
/// paineis): dots + scanlines + emenda de cabinet a cada 64 px.
/// Preto com alfa = escurece o conteudo como um painel de verdade,
/// sem depender do conteudo (que o Light Engine redesenha).
fn led_overlay_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let mut a = 0u8;
            if x % 4 == 3 || y % 4 == 3 {
                a = a.max(46); // vao entre pixels
            }
            if y % 2 == 1 {
                a = a.max(26); // scanline sutil
            }
            if x % 64 == 0 || y % 64 == 0 {
                a = a.max(150); // emenda entre cabinets
            }
            [0, 0, 0, a]
        }),
        4,
    )
}

/// Letreiro do topo: canaleta luminosa FESTIVAL com halo, painel
/// escuro com rebites. Gerado invertido, como o ceu.
fn sign_texture() -> Image {
    let (w, h) = (1024u32, 128u32);
    let mask = text_mask("FESTIVAL", w, h, 13, w / 2, h / 2 - 4);
    let at = |x: i32, y: i32| -> bool {
        x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && mask[(y as u32 * w + x as u32) as usize]
    };
    make_image(w, h, |x, y| {
        let yy = h - 1 - y; // textura inverte na vertical
        let (u, v) = (x as f32 / w as f32, yy as f32 / h as f32);
        // painel: violeta profundo com vinheta e desgaste
        let wear = fbm(u, v, 8, 3, 55);
        let mut c = [
            (18.0 + wear * 14.0) as u8,
            (8.0 + wear * 8.0) as u8,
            (38.0 + wear * 22.0) as u8,
            255,
        ];
        // moldura dourada fina
        if x < 5 || y < 5 || x >= w - 5 || yy >= h - 5 {
            c = [150, 108, 42, 255];
        }
        // rebites nos cantos
        for (rx, ry) in [(16u32, 16u32), (w - 16, 16), (16, h - 16), (w - 16, h - 16)] {
            if (x as i32 - rx as i32).abs() <= 3 && (yy as i32 - ry as i32).abs() <= 3 {
                c = [190, 195, 205, 255];
            }
        }
        // halo: vizinhanca dilatada da mascara
        let (xi, yi) = (x as i32, yy as i32);
        let near = at(xi - 4, yi) || at(xi + 4, yi) || at(xi, yi - 4) || at(xi, yi + 4)
            || at(xi - 3, yi - 3) || at(xi + 3, yi + 3) || at(xi - 3, yi + 3) || at(xi + 3, yi - 3);
        if near {
            c = [120, 62, 18, 255];
        }
        if at(xi, yi) {
            // letra: gradiente dourado quente, topo mais claro
            c = lerp3([1.0, 0.88, 0.45], [1.0, 0.55, 0.16], v);
        }
        // filete luminoso sob o texto
        if (100..=104).contains(&yy) && (140..w - 140).contains(&x) {
            c = [255, 176, 64, 255];
        }
        c
    })
}

/// Bandeira com desenho + sombreado de dobra de tecido.
fn flag_texture(i: usize, base: [f32; 3]) -> Image {
    let dark = [base[0] * 0.35, base[1] * 0.35, base[2] * 0.45];
    let light = [
        (base[0] + 0.55).min(1.0),
        (base[1] + 0.55).min(1.0),
        (base[2] + 0.55).min(1.0),
    ];
    make_image(128, 80, |x, y| {
        let u = x as f32 / 128.0;
        let v = y as f32 / 80.0;
        let mut c = lerp3(dark, base, v);
        match i % 4 {
            0 => {
                if (v * 5.0).fract() < 0.28 {
                    c = lerp3(light, light, 0.0);
                }
            }
            1 => {
                let d = ((u - 0.5) * 1.6).powi(2) + (v - 0.5).powi(2);
                if d < 0.055 {
                    c = [255, 240, 200, 255];
                } else if d < 0.10 {
                    c = lerp3(light, light, 0.0);
                }
            }
            2 => {
                let ch = ((u * 3.0) + (v - 0.5).abs() * 2.2).fract();
                if ch < 0.30 {
                    c = lerp3(light, light, 0.0);
                }
            }
            _ => {
                if (u - 0.5).abs() * 1.6 + (v - 0.5).abs() < 0.30 {
                    c = [255, 255, 255, 255];
                }
            }
        }
        // dobras verticais do tecido + costura da borda
        let fold = 0.78 + 0.22 * (u * 28.0 + v * 3.0).sin();
        let seam = if x < 3 || y < 3 || x > 124 || y > 76 { 0.55 } else { 1.0 };
        [
            (c[0] as f32 * fold * seam) as u8,
            (c[1] as f32 * fold * seam) as u8,
            (c[2] as f32 * fold * seam) as u8,
            255,
        ]
    })
}

/// Pista: asfalto/terra compactada escura com grade neon discreta.
fn floor_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
            let n = fbm(u, v, 24, 4, 21);
            let cell = 16u32;
            if x % cell == 0 || y % cell == 0 {
                [34, 54, 100, 255]
            } else {
                let b = 0.75 + n * 0.6;
                [
                    (17.0 * b) as u8,
                    (16.0 * b) as u8,
                    (36.0 * b) as u8,
                    255,
                ]
            }
        }),
        8,
    )
}

/// Grama/terra do entorno: ruido escuro tileavel.
fn grass_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
            let n = fbm(u, v, 32, 4, 33);
            let dry = fbm(u, v, 5, 3, 34);
            [
                (6.0 + dry * 14.0 + n * 5.0) as u8,
                (16.0 + n * 22.0) as u8,
                (10.0 + n * 8.0) as u8,
                255,
            ]
        }),
        8,
    )
}

/// Conteudo das asas LED: barras diagonais/chevrons que rolam no
/// grid (kind 1 desloca o V). Tileavel nos dois eixos.
fn wing_texture() -> Image {
    repeat_sampler(
        make_image(256, 512, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 512.0);
            let mut c = if v < 0.5 {
                lerp3([0.95, 0.15, 0.65], [0.45, 0.15, 0.95], v / 0.5)
            } else {
                lerp3([0.45, 0.15, 0.95], [0.05, 0.65, 0.95], (v - 0.5) / 0.5)
            };
            // chevrons apontando pra cima, rolando com o scroll
            let ch = (v * 6.0 + (u - 0.5).abs() * 1.4).fract();
            if ch < 0.20 {
                c = [235, 245, 255, 255];
            } else if ch < 0.30 {
                c = [16, 8, 40, 255];
            }
            // faixas horizontais de cabinet
            if (v * 24.0).fract() < 0.05 {
                c = [10, 5, 26, 255];
            }
            c
        }),
        4,
    )
}

// ---------- texturas de material (desgaste/sujeira procedural) ----------
/// Desgaste generico em tons de cinza (multiplica a cor base):
/// manchas, escorridos verticais, arranhoes finos. Tileavel.
fn wear_texture() -> Image {
    repeat_sampler(
        make_image(512, 512, |x, y| {
            let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
            let blotch = fbm(u, v, 6, 4, 41);
            let streak = fbm(u * 0.12, v, 3, 3, 42); // escorrido vertical
            let grain = fbm(u, v, 64, 2, 43);
            let mut val = 0.86 - blotch * 0.30 - streak * 0.14 + (grain - 0.5) * 0.10;
            // arranhoes: linhas finas onde o ruido de alta freq cruza
            let scratch = vnoise(u, v, 180, 44);
            if scratch > 0.965 {
                val += 0.22;
            }
            gray(val)
        }),
        4,
    )
}

/// Mapa metalicidade/rugosidade (linear): G = rugosidade, B =
/// metalicidade (convencao glTF/Bevy). Sujeira = mais rugosa e
/// menos metalica que a superficie limpa.
fn mr_texture(rough_lo: f32, rough_hi: f32, metal_lo: f32, metal_hi: f32, seed: u32) -> Image {
    repeat_sampler(
        make_image_linear(256, 256, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
            let dirt = fbm(u, v, 6, 4, seed);
            let grain = fbm(u, v, 48, 2, seed + 1);
            let rough = rough_lo + (rough_hi - rough_lo) * (dirt * 0.75 + grain * 0.25);
            let metal = metal_hi - (metal_hi - metal_lo) * dirt;
            [
                255,
                (rough.clamp(0.0, 1.0) * 255.0) as u8,
                (metal.clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]
        }),
        4,
    )
}

/// Piso do palco: compensado cenografico escuro, emendas de chapa,
/// parafusos e marcas de arrasto de case.
fn deck_texture() -> Image {
    repeat_sampler(
        make_image(512, 512, |x, y| {
            let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
            let n = fbm(u, v, 18, 4, 51);
            let mut c = [
                (26.0 + n * 16.0) as u8,
                (22.0 + n * 13.0) as u8,
                (20.0 + n * 11.0) as u8,
                255,
            ];
            if x % 128 == 0 || y % 128 == 0 {
                c = [8, 7, 7, 255]; // emenda entre chapas
            }
            // parafusos nos cantos de cada chapa
            let (lx, ly) = (x % 128, y % 128);
            if (lx == 8 || lx == 119) && (ly == 8 || ly == 119) {
                c = [120, 125, 135, 255];
            }
            // arrasto claro de rodinha de case
            if vnoise(u, v, 90, 52) > 0.972 {
                c = [70, 64, 58, 255];
            }
            c
        }),
        8,
    )
}

/// Cenografia pintada: paineis violeta com emendas, rebites, filete
/// dourado e desgaste — a "fantasia" com cara de peca construida.
fn scenography_texture() -> Image {
    repeat_sampler(
        make_image(512, 512, |x, y| {
            let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
            let n = fbm(u, v, 10, 4, 61);
            let diamond = ((u + v) * 14.0).fract().min(((u - v) * 14.0).fract());
            let sheen = if diamond < 0.06 { 16.0 } else { 0.0 };
            let mut c = [
                (44.0 + n * 30.0 + sheen) as u8,
                (26.0 + n * 18.0) as u8,
                (86.0 + n * 44.0 + sheen) as u8,
                255,
            ];
            if x % 128 == 0 || y % 256 == 0 {
                c = [16, 10, 34, 255]; // emenda de painel
            }
            if x % 128 == 3 {
                c = [148, 106, 44, 255]; // filete dourado
            }
            let (lx, ly) = (x % 128, y % 256);
            if (lx == 10 || lx == 117) && (ly % 32 == 10) {
                c = [175, 180, 190, 255]; // rebite
            }
            c
        }),
        4,
    )
}

/// Tecido de mascaramento (drape preto com dobras verticais).
fn drape_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
            let fold = 0.55 + 0.45 * (u * 44.0 + fbm(u, v, 4, 2, 71) * 5.0).sin();
            let n = fbm(u, v, 40, 3, 72);
            let b = fold * (0.7 + n * 0.5);
            [
                (16.0 * b) as u8,
                (15.0 * b) as u8,
                (26.0 * b) as u8,
                255,
            ]
        }),
        4,
    )
}

/// Lona de teto (PVC escuro com emendas soldadas e sujeira).
fn roof_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
            let n = fbm(u, v, 8, 4, 81);
            let mut c = [
                (30.0 + n * 18.0) as u8,
                (32.0 + n * 18.0) as u8,
                (44.0 + n * 24.0) as u8,
                255,
            ];
            if x % 64 == 0 {
                c = [18, 19, 28, 255];
            }
            c
        }),
        4,
    )
}

/// Grade perfurada de caixa de som (furos escuros, labio inferior
/// pegando luz — le como metal furado de verdade de longe).
fn grille_texture() -> Image {
    repeat_sampler(
        make_image(256, 256, |x, y| {
            let row = y / 8;
            let ox = if row % 2 == 0 { 0 } else { 4 };
            let (lx, ly) = ((x + ox) % 8, y % 8);
            let d = ((lx as f32 - 3.5).powi(2) + (ly as f32 - 3.5).powi(2)).sqrt();
            if d < 2.4 {
                [4, 4, 6, 255] // furo
            } else if ly > 5 && d < 3.4 {
                [92, 96, 108, 255] // labio iluminado
            } else {
                let n = fbm(x as f32 / 256.0, y as f32 / 256.0, 20, 2, 91);
                let b = 34.0 + n * 18.0;
                [b as u8, b as u8, (b * 1.12) as u8, 255]
            }
        }),
        8,
    )
}

/// Tela de aco da grade de seguranca (malha soldada).
fn barricade_texture() -> Image {
    repeat_sampler(
        make_image(128, 128, |x, y| {
            if x % 16 < 3 || y % 16 < 3 {
                [128, 134, 146, 255] // arame galvanizado
            } else {
                [10, 11, 15, 255] // vao (escuro atras)
            }
        }),
        8,
    )
}

/// Lateral de flight case: laminado preto arranhado + stencil.
fn case_texture() -> Image {
    let (w, h) = (256u32, 256u32);
    let mask = text_mask("FESTIVAL", w, h, 3, w / 2, 84);
    let mask2 = text_mask("AUDIO", w, h, 3, w / 2, 130);
    make_image(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let n = fbm(u, v, 22, 4, 101);
        let mut c = [
            (16.0 + n * 14.0) as u8,
            (16.0 + n * 14.0) as u8,
            (19.0 + n * 16.0) as u8,
            255,
        ];
        if vnoise(u, v, 120, 102) > 0.968 {
            c = [74, 76, 82, 255]; // arranhao no laminado
        }
        let idx = (y * w + x) as usize;
        if mask[idx] || mask2[idx] {
            c = [196, 200, 208, 255]; // stencil branco gasto
        }
        if (150..156).contains(&y) && (40..216).contains(&x) {
            c = [214, 160, 40, 255]; // faixa de identificacao
        }
        c
    })
}

/// Rampa de cabo (yellow jacket): listras de advertencia gastas.
fn ramp_texture() -> Image {
    repeat_sampler(
        make_image(128, 128, |x, y| {
            let (u, v) = (x as f32 / 128.0, y as f32 / 128.0);
            let n = fbm(u, v, 16, 3, 111);
            if ((x + y) / 16) % 2 == 0 {
                [
                    (196.0 - n * 60.0) as u8,
                    (150.0 - n * 46.0) as u8,
                    26,
                    255,
                ]
            } else {
                [18, 18, 20, 255]
            }
        }),
        4,
    )
}

/// Frente da cabine do DJ: painel LED com logo de aneis e barras
/// (forma do brilho; a cor/pulso vem do Light Engine, kind 2).
fn booth_front_texture() -> Image {
    make_image(512, 128, |x, y| {
        let (u, v) = (x as f32 / 512.0, y as f32 / 128.0);
        let d = ((u - 0.5) * 4.0).powi(2) + (v - 0.5).powi(2);
        let r = d.sqrt();
        let mut c = [6, 4, 16, 255];
        if (0.30..0.36).contains(&r) || (0.17..0.21).contains(&r) || r < 0.07 {
            c = [235, 240, 255, 255];
        }
        // barras de equalizador nas laterais
        let side = (u - 0.5).abs();
        if side > 0.22 {
            let bar = ((side - 0.22) * 40.0) as i32;
            let hgt = 0.25 + 0.55 * hash2(bar, 3, 121);
            if (u * 160.0).fract() < 0.62 && (v - 0.5).abs() < hgt / 2.0 {
                c = [200, 215, 255, 255];
            }
        }
        c
    })
}

/// Tela de deck/laptop: waveform + blocos de UI (close da cabine).
fn display_texture(seed: u32, warm: bool) -> Image {
    make_image(256, 128, |x, y| {
        let (u, v) = (x as f32 / 256.0, y as f32 / 128.0);
        let mut c = [8, 10, 20, 255];
        // waveform central
        let col = (u * 72.0) as i32;
        let amp = 0.12 + 0.34 * hash2(col, seed as i32, 131);
        if (v - 0.52).abs() < amp && (u * 72.0).fract() < 0.7 {
            c = if warm { [255, 150, 50, 255] } else { [60, 200, 255, 255] };
        }
        if (u - 0.5).abs() < 0.004 {
            c = [255, 70, 80, 255]; // playhead
        }
        // blocos de UI em cima/embaixo
        if v < 0.14 || v > 0.88 {
            c = [22, 30, 52, 255];
            if (u * 24.0).fract() < 0.5 && (v * 40.0).fract() < 0.5 {
                c = [150, 180, 220, 255];
            }
        }
        c
    })
}

/// Gradiente radial branco->preto (forma do brilho das petalas).
fn petal_glow_texture() -> Image {
    make_image(128, 128, |x, y| {
        let (u, v) = (x as f32 / 128.0 - 0.5, y as f32 / 128.0 - 0.5);
        let d = ((u * 1.7).powi(2) + v.powi(2)).sqrt();
        gray((1.0 - d * 1.9).clamp(0.0, 1.0).powf(1.4))
    })
}

/// Sombra de contato falsa (blob): ancora objetos no piso sem
/// shadow map (WebGL2 + custo). Preto com alfa radial.
fn blob_texture() -> Image {
    make_image(128, 128, |x, y| {
        let (u, v) = (x as f32 / 128.0 - 0.5, y as f32 / 128.0 - 0.5);
        let d = (u * u + v * v).sqrt() * 2.0;
        let a = (1.0 - d).clamp(0.0, 1.0).powf(1.8) * 165.0;
        [0, 0, 0, a as u8]
    })
}

// ---------- kit compartilhado (meshes unitarias + materiais) ----------
struct Kit {
    // meshes unitarias: caixa 1x1x1, cilindro r=0.5 h=1, esfera r=0.5
    bx: Handle<Mesh>,
    cyl: Handle<Mesh>,
    sph: Handle<Mesh>,
    cone: Handle<Mesh>,
    // materiais PBR da producao
    alu: Handle<StandardMaterial>,       // truss de aluminio
    alu_dark: Handle<StandardMaterial>,  // aluminio anodizado preto
    galv: Handle<StandardMaterial>,      // aco galvanizado (andaime/grade)
    black_paint: Handle<StandardMaterial>, // metal pintado preto
    speaker: Handle<StandardMaterial>,   // gabinete de caixa de som
    grille: Handle<StandardMaterial>,    // grade perfurada
    case_mat: Handle<StandardMaterial>,  // flight case com stencil
    scenography: Handle<StandardMaterial>, // cenografia violeta pintada
    gold: Handle<StandardMaterial>,      // dourado cenografico
    brass: Handle<StandardMaterial>,     // latao envelhecido (engrenagem)
    fabric: Handle<StandardMaterial>,    // drape de mascaramento
    roof: Handle<StandardMaterial>,      // lona de teto
    rubber: Handle<StandardMaterial>,    // cabo/borracha
    white_paint: Handle<StandardMaterial>,
    red_paint: Handle<StandardMaterial>,
    blob: Handle<StandardMaterial>, // sombra de contato
    // LED bucketizado por posicao no chase (kind 0)
    led: Vec<(f32, Handle<StandardMaterial>)>,
    petal: Vec<(f32, Handle<StandardMaterial>)>,
    blinder: [Handle<StandardMaterial>; 2], // paridade do idx
    beam: [Handle<StandardMaterial>; 4],    // idx % 4 (cor da paleta)
}

impl Kit {
    fn led_mat(&self, order: f32) -> Handle<StandardMaterial> {
        self.led
            .iter()
            .min_by_key(|(o, _)| ((o - order).abs() * 100.0) as i32)
            .map(|(_, m)| m.clone())
            .unwrap_or_else(|| self.alu.clone())
    }
    fn petal_mat(&self, order: f32) -> Handle<StandardMaterial> {
        self.petal
            .iter()
            .min_by_key(|(o, _)| ((o - order).abs() * 100.0) as i32)
            .map(|(_, m)| m.clone())
            .unwrap_or_else(|| self.alu.clone())
    }
}

/// Caixa escalada (mesh unitaria compartilhada = instancing).
fn bx(c: &mut Commands, k: &Kit, pos: Vec3, size: Vec3, mat: &Handle<StandardMaterial>) {
    bxr(c, k, pos, size, mat, Quat::IDENTITY);
}

fn bxr(
    c: &mut Commands,
    k: &Kit,
    pos: Vec3,
    size: Vec3,
    mat: &Handle<StandardMaterial>,
    rot: Quat,
) {
    c.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(pos).with_rotation(rot).with_scale(size),
    ));
}

/// Tubo entre dois pontos (corda de truss, travamento, corrimão...).
fn bar(c: &mut Commands, k: &Kit, a: Vec3, b: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
    let dir = b - a;
    let len = dir.length();
    if len < 0.01 {
        return;
    }
    let n = dir / len;
    let rot = if n.y < -0.999 {
        Quat::from_rotation_x(PI)
    } else {
        Quat::from_rotation_arc(Vec3::Y, n)
    };
    c.spawn((
        Mesh3d(k.cyl.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation((a + b) / 2.0)
            .with_rotation(rot)
            .with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
    ));
}

fn ball(c: &mut Commands, k: &Kit, pos: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
    c.spawn((
        Mesh3d(k.sph.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(r * 2.0)),
    ));
}

/// Cilindro orientado (eixo Y local girado por `rot`).
fn cyl_at(
    c: &mut Commands,
    k: &Kit,
    pos: Vec3,
    r: f32,
    h: f32,
    mat: &Handle<StandardMaterial>,
    rot: Quat,
) {
    c.spawn((
        Mesh3d(k.cyl.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(pos)
            .with_rotation(rot)
            .with_scale(Vec3::new(r * 2.0, h, r * 2.0)),
    ));
}

/// Sombra de contato sob um objeto (plano fino transparente).
fn blob(c: &mut Commands, k: &Kit, pos: Vec3, size_x: f32, size_z: f32) {
    bx(c, k, pos, Vec3::new(size_x, 0.02, size_z), &k.blob);
}

/// Peca LED kind 0 (cor da paleta no chase) em forma de caixa.
fn led_bx(c: &mut Commands, k: &Kit, pos: Vec3, size: Vec3, order: f32, rot: Quat) {
    let mat = k.led_mat(order);
    c.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(mat.clone()),
        LedPulseMat {
            mat,
            base: LinearRgba::WHITE,
            order,
            kind: 0,
        },
        Transform::from_translation(pos).with_rotation(rot).with_scale(size),
    ));
}

/// Truss de caixa (box truss) generico: 4 cordas + aneis + diagonais
/// nas 4 faces, de `origin` ao longo de `axis` por `len`. Serve para
/// torres (eixo Y), vigas de teto (X/Z) e bracos de rigging.
#[allow(clippy::too_many_arguments)]
fn truss(
    c: &mut Commands,
    k: &Kit,
    origin: Vec3,
    axis: Vec3,
    len: f32,
    half_w: f32,
    half_h: f32,
    step: f32,
    mat: &Handle<StandardMaterial>,
) {
    let axis = axis.normalize();
    let helper = if axis.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    let u = axis.cross(helper).normalize();
    let v = axis.cross(u).normalize();
    // cantos da secao: (±u, ±v)
    let corners = [
        u * half_w + v * half_h,
        -u * half_w + v * half_h,
        -u * half_w - v * half_h,
        u * half_w - v * half_h,
    ];
    // cordas longitudinais
    for corner in corners {
        bar(c, k, origin + corner, origin + axis * len + corner, 0.085, mat);
    }
    let n = ((len / step).round() as i32).max(1);
    let seg = len / n as f32;
    for i in 0..=n {
        let p = origin + axis * (i as f32 * seg);
        // anel de travamento
        for j in 0..4 {
            bar(c, k, p + corners[j], p + corners[(j + 1) % 4], 0.045, mat);
        }
        if i < n {
            let q = origin + axis * ((i + 1) as f32 * seg);
            // diagonais alternadas nas 4 faces
            for j in 0..4 {
                let (a, b) = if (i + j as i32) % 2 == 0 {
                    (p + corners[j], q + corners[(j + 1) % 4])
                } else {
                    (p + corners[(j + 1) % 4], q + corners[j])
                };
                bar(c, k, a, b, 0.038, mat);
            }
        }
    }
    // placas de extremidade (conexao aparafusada)
    for end in [origin, origin + axis * len] {
        let rot = if axis.y.abs() > 0.9 {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_arc(Vec3::Y, axis)
        };
        bxr(
            c,
            k,
            end,
            Vec3::new(half_w * 2.0 + 0.16, 0.10, half_h * 2.0 + 0.16),
            &k.alu_dark,
            rot,
        );
    }
}

/// Cabo pendurado (catenaria aproximada por Catmull-Rom do meshkit).
fn cable(
    c: &mut Commands,
    meshes: &mut Assets<Mesh>,
    k: &Kit,
    points: &[Vec3],
    r: f32,
) {
    let mesh = meshes.add(meshkit::tube_along_curve(
        points,
        r,
        meshkit::TubeOptions {
            radial_segments: 7,
            samples_per_segment: 10,
            ..meshkit::TubeOptions::default()
        },
    ));
    c.spawn((Mesh3d(mesh), MeshMaterial3d(k.rubber.clone()), Transform::default()));
}

/// Material de overlay de grade LED com escala de UV propria.
fn overlay_mat(
    materials: &mut Assets<StandardMaterial>,
    tex: &Handle<Image>,
    repeat: Vec2,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(tex.clone()),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 2.0,
        uv_transform: bevy::math::Affine2::from_scale(repeat),
        ..default()
    })
}

// ---------- cena ----------
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let stage_z = -30.0f32;
    // ---- camera (publico olhando o palco) ----
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 55.0_f32.to_radians(),
            ..default()
        }),
        post::cinematic_camera(),
        Transform::from_xyz(0.0, 7.0, 36.0).looking_at(Vec3::new(0.0, 12.5, -30.0), Vec3::Y),
    ));

    // ---- luzes base ----
    // luar azulado fraco (unica direcional: WebGL2 so aceita 1)
    commands.spawn((
        post::moonlight(),
        Transform::from_xyz(-40.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // wash colorido do palco sobre a pista e a multidao
    for (idx, (x, color)) in [
        (-20.0, Color::srgb(1.0, 0.15, 0.65)),
        (0.0, Color::srgb(0.55, 0.25, 1.0)),
        (20.0, Color::srgb(0.10, 0.75, 1.0)),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            PointLight {
                color,
                intensity: 520_000.0,
                range: 105.0,
                ..default()
            },
            WashLight {
                base_intensity: 520_000.0,
                idx,
            },
            Transform::from_xyz(x, 24.0, -20.0),
        ));
    }
    // spots quentes de frente (key light de producao) na cabine/DJ:
    // dao volume ao metal/tecido que o wash colorido nao da. Sem
    // shadow map (custo WebGL2); sombra de contato e blob procedural.
    for sx in [-13.0f32, 13.0] {
        commands.spawn((
            SpotLight {
                color: Color::srgb(1.0, 0.86, 0.70),
                intensity: 260_000.0,
                range: 70.0,
                outer_angle: 0.46,
                inner_angle: 0.24,
                ..default()
            },
            Transform::from_xyz(sx, 25.6, stage_z + 2.2)
                .looking_at(Vec3::new(0.0, 3.6, stage_z + 5.0), Vec3::Y),
        ));
    }

    // ---- texturas e materiais do kit ----
    let wear = images.add(wear_texture());
    let mr_metal = images.add(mr_texture(0.30, 0.62, 0.72, 1.0, 41));
    let mr_galv = images.add(mr_texture(0.38, 0.70, 0.60, 0.95, 45));
    let mr_paint = images.add(mr_texture(0.42, 0.80, 0.04, 0.34, 49));
    let mr_gold = images.add(mr_texture(0.24, 0.46, 0.90, 1.0, 53));
    let overlay_tex = images.add(led_overlay_texture());
    let petal_tex = images.add(petal_glow_texture());

    // helper local: PBR com desgaste (albedo cinza multiplica a cor;
    // rugosidade/metalicidade vem do mapa, escalares em 1.0)
    macro_rules! pbr {
        ($r:expr, $g:expr, $b:expr, $mr:expr) => {
            materials.add(StandardMaterial {
                base_color: Color::srgb($r, $g, $b),
                base_color_texture: Some(wear.clone()),
                metallic_roughness_texture: Some($mr.clone()),
                metallic: 1.0,
                perceptual_roughness: 1.0,
                ..default()
            })
        };
    }

    let led_orders = [0.0f32, 0.25, 0.5, 1.0, 2.0, 3.0, 3.5, 3.75, 4.0];
    let led: Vec<(f32, Handle<StandardMaterial>)> = led_orders
        .iter()
        .map(|&order| {
            (
                order,
                materials.add(StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: LinearRgba::new(1.4, 1.4, 1.4, 1.0),
                    unlit: true,
                    ..default()
                }),
            )
        })
        .collect();
    let petal: Vec<(f32, Handle<StandardMaterial>)> = (0..5)
        .map(|i| {
            (
                i as f32,
                materials.add(StandardMaterial {
                    base_color: Color::BLACK,
                    emissive: LinearRgba::new(1.6, 1.6, 1.6, 1.0),
                    emissive_texture: Some(petal_tex.clone()),
                    unlit: true,
                    ..default()
                }),
            )
        })
        .collect();
    let blinder = [0, 1].map(|_| {
        materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::new(2.4, 2.3, 2.1, 1.0),
            unlit: true,
            ..default()
        })
    });
    let beam_colors = [
        (1.0, 0.2, 0.8),
        (0.2, 0.8, 1.0),
        (0.6, 0.3, 1.0),
        (1.0, 0.6, 0.15),
    ];
    let beam = beam_colors.map(|(r, g, b)| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(r, g, b, 0.10),
            emissive: LinearRgba::new(r * 1.4, g * 1.4, b * 1.4, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })
    });

    let k = Kit {
        bx: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(12)),
        sph: meshes.add(Sphere::new(0.5).mesh().uv(14, 10)),
        cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(12)),
        alu: pbr!(0.66, 0.69, 0.74, mr_metal),
        alu_dark: pbr!(0.13, 0.13, 0.16, mr_metal),
        galv: pbr!(0.50, 0.53, 0.58, mr_galv),
        black_paint: pbr!(0.055, 0.055, 0.07, mr_paint),
        speaker: pbr!(0.035, 0.035, 0.045, mr_paint),
        grille: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(grille_texture())),
            metallic: 0.65,
            perceptual_roughness: 0.55,
            ..default()
        }),
        case_mat: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(case_texture())),
            metallic: 0.05,
            perceptual_roughness: 0.72,
            ..default()
        }),
        scenography: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(scenography_texture())),
            metallic_roughness_texture: Some(mr_paint.clone()),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            reflectance: 0.65,
            ..default()
        }),
        gold: pbr!(0.85, 0.63, 0.26, mr_gold),
        brass: pbr!(0.62, 0.45, 0.20, mr_gold),
        fabric: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(drape_texture())),
            metallic: 0.0,
            perceptual_roughness: 0.96,
            ..default()
        }),
        roof: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(roof_texture())),
            metallic: 0.05,
            perceptual_roughness: 0.58,
            reflectance: 0.4,
            ..default()
        }),
        rubber: materials.add(StandardMaterial {
            base_color: Color::srgb(0.018, 0.018, 0.022),
            metallic: 0.0,
            perceptual_roughness: 0.92,
            ..default()
        }),
        white_paint: pbr!(0.82, 0.84, 0.88, mr_paint),
        red_paint: pbr!(0.62, 0.06, 0.05, mr_paint),
        blob: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(images.add(blob_texture())),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            depth_bias: 1.0,
            ..default()
        }),
        led,
        petal,
        blinder,
        beam,
    };

    // materiais avulsos da cena
    let deck_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(deck_texture())),
        metallic: 0.0,
        perceptual_roughness: 0.82,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(15.0, 4.2)),
        ..default()
    });
    let fascia_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(drape_texture())),
        metallic: 0.0,
        perceptual_roughness: 0.95,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(26.0, 1.0)),
        ..default()
    });
    let barricade_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(barricade_texture())),
        metallic: 0.7,
        perceptual_roughness: 0.5,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(6.0, 2.6)),
        ..default()
    });
    let ramp_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(ramp_texture())),
        metallic: 0.0,
        perceptual_roughness: 0.8,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(3.0, 1.0)),
        ..default()
    });
    let warm_bulb = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(2.6, 1.7, 0.75, 1.0),
        unlit: true,
        ..default()
    });
    let window_warm = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(1.9, 1.15, 0.45, 1.0),
        unlit: true,
        ..default()
    });
    let lens_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(2.2, 2.3, 2.6, 1.0),
        unlit: true,
        ..default()
    });

    // ---- ceu (backdrop gigante) + chao ----
    let sky_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(post::sky_texture())),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(580.0, 210.0, 1.0))),
        MeshMaterial3d(sky_mat),
        Transform::from_xyz(0.0, 66.0, -178.0),
    ));
    let grass_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(grass_texture())),
        metallic: 0.0,
        perceptual_roughness: 1.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(90.0, 90.0)),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(360.0, 0.1, 360.0))),
        MeshMaterial3d(grass_mat),
        Transform::from_xyz(0.0, -0.05, -20.0),
    ));
    let floor_tex = images.add(floor_texture());
    let dancefloor = materials.add(StandardMaterial {
        base_color_texture: Some(floor_tex.clone()),
        emissive_texture: Some(floor_tex),
        emissive: LinearRgba::new(0.30, 0.30, 0.42, 1.0),
        perceptual_roughness: 0.92,
        metallic: 0.0,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(9.0, 7.0)),
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(72.0, 0.06, 56.0))),
        MeshMaterial3d(dancefloor),
        Transform::from_xyz(0.0, 0.03, 0.0),
    ));

    // ================= PLATAFORMA =================
    // estrutura sob o deck: vigas e pes de andaime visiveis nas
    // laterais, saia (fascia) de tecido na frente
    bx(&mut commands, &k, Vec3::new(0.0, 1.2, stage_z), Vec3::new(58.0, 2.4, 16.0), &k.black_paint);
    bx(&mut commands, &k, Vec3::new(0.0, 2.46, stage_z), Vec3::new(58.4, 0.12, 16.4), &deck_mat);
    // saia frontal + filete de aluminio na borda do deck
    bx(&mut commands, &k, Vec3::new(0.0, 1.22, stage_z + 8.06), Vec3::new(58.2, 2.36, 0.10), &fascia_mat);
    bx(&mut commands, &k, Vec3::new(0.0, 2.50, stage_z + 8.14), Vec3::new(58.4, 0.07, 0.07), &k.alu);
    // faixa de LED na borda (kind 2: cue de kick) em canaleta
    let edge_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(0.0, 2.2, 2.8, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(edge_mat.clone()),
        LedPulseMat {
            mat: edge_mat,
            base: LinearRgba::new(0.0, 2.2, 2.8, 1.0),
            order: 2.0,
            kind: 2,
        },
        Transform::from_xyz(0.0, 2.34, stage_z + 8.16).with_scale(Vec3::new(58.0, 0.13, 0.06)),
    ));
    // pes/andaime sob as laterais do deck + contraventamento
    for side in [-1.0f32, 1.0] {
        for i in 0..6 {
            let z = stage_z - 7.0 + i as f32 * 2.8;
            bar(&mut commands, &k, Vec3::new(side * 28.7, 0.0, z), Vec3::new(side * 28.7, 2.4, z), 0.06, &k.galv);
            bx(&mut commands, &k, Vec3::new(side * 28.7, 0.05, z), Vec3::new(0.5, 0.1, 0.5), &k.galv);
            if i < 5 {
                bar(
                    &mut commands, &k,
                    Vec3::new(side * 28.7, 0.15, z),
                    Vec3::new(side * 28.7, 2.3, z + 2.8),
                    0.035, &k.galv,
                );
            }
        }
        blob(&mut commands, &k, Vec3::new(side * 29.6, 0.03, stage_z), 3.2, 17.0);
    }
    // fundo de palco: cortina de mascaramento atras de tudo
    bx(&mut commands, &k, Vec3::new(0.0, 13.0, stage_z - 8.8), Vec3::new(62.0, 26.0, 0.4), &k.fabric);
    // trilho da cortina
    bar(&mut commands, &k, Vec3::new(-31.0, 26.2, stage_z - 8.5), Vec3::new(31.0, 26.2, stage_z - 8.5), 0.07, &k.alu_dark);

    // ================= TELAO LED CENTRAL =================
    // parede de cabinets com moldura de truss, mascaramento lateral
    // de tecido e grade de pixels por cima do conteudo
    let screen_image = images.add(screen_texture());
    let screen_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive_texture: Some(screen_image.clone()),
        emissive: LinearRgba::new(1.6, 1.6, 1.6, 1.0),
        unlit: true,
        ..default()
    });
    // estrutura atras do telao (andaime com X)
    for sx in [-14.0f32, -7.0, 0.0, 7.0, 14.0] {
        bar(&mut commands, &k, Vec3::new(sx, 2.5, stage_z - 3.1), Vec3::new(sx, 20.6, stage_z - 3.1), 0.07, &k.galv);
    }
    for y in [5.0f32, 10.0, 15.0, 20.4] {
        bar(&mut commands, &k, Vec3::new(-15.2, y, stage_z - 3.1), Vec3::new(15.2, y, stage_z - 3.1), 0.055, &k.galv);
    }
    for sx in [-14.0f32, -7.0, 0.0, 7.0] {
        bar(&mut commands, &k, Vec3::new(sx, 2.6, stage_z - 3.15), Vec3::new(sx + 7.0, 10.0, stage_z - 3.15), 0.04, &k.galv);
        bar(&mut commands, &k, Vec3::new(sx, 10.0, stage_z - 3.15), Vec3::new(sx + 7.0, 17.4, stage_z - 3.15), 0.04, &k.galv);
    }
    // moldura/bezel de aluminio preto + tela + overlay de pixels
    bx(&mut commands, &k, Vec3::new(0.0, 13.2, stage_z - 2.05), Vec3::new(30.6, 15.1, 0.55), &k.alu_dark);
    commands.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(screen_mat.clone()),
        ScreenMat {
            mat: screen_mat,
            image: screen_image,
        },
        Transform::from_xyz(0.0, 13.2, stage_z - 1.72).with_scale(Vec3::new(29.4, 13.9, 0.18)),
    ));
    let screen_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(7.35, 3.48));
    bx(&mut commands, &k, Vec3::new(0.0, 13.2, stage_z - 1.60), Vec3::new(29.4, 13.9, 0.03), &screen_overlay);
    // mascaramento de tecido nas laterais do telao + sanefa superior
    for side in [-1.0f32, 1.0] {
        bx(&mut commands, &k, Vec3::new(side * 15.9, 12.6, stage_z - 1.9), Vec3::new(1.6, 16.4, 0.35), &k.fabric);
    }
    bx(&mut commands, &k, Vec3::new(0.0, 21.15, stage_z - 1.9), Vec3::new(33.4, 1.1, 0.35), &k.fabric);

    // ================= PILARES DO PORTAL =================
    // colunas cenograficas afuniladas (extrusao) com base/capital,
    // faixa LED em canaleta e arandela — a fantasia como peca de
    // cenografia aparafusada, nao bloco solido
    let pillar_profile = vec![
        Vec2::new(-1.45, 0.0),
        Vec2::new(1.45, 0.0),
        Vec2::new(1.12, 24.6),
        Vec2::new(-1.12, 24.6),
    ];
    let pillar_mesh = meshes.add(meshkit::extrude_profile(&pillar_profile, 2.7, meshkit::Normals::Flat));
    for side in [-1.0f32, 1.0] {
        let px = side * 16.8;
        let order = if side < 0.0 { 1.0 } else { 3.0 };
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(k.scenography.clone()),
            Transform::from_xyz(px, 2.5, stage_z - 0.6),
        ));
        bx(&mut commands, &k, Vec3::new(px, 2.85, stage_z - 0.6), Vec3::new(3.5, 0.75, 3.4), &k.alu_dark);
        bx(&mut commands, &k, Vec3::new(px, 27.45, stage_z - 0.6), Vec3::new(3.1, 0.7, 3.2), &k.alu_dark);
        bx(&mut commands, &k, Vec3::new(px, 26.95, stage_z - 0.6), Vec3::new(2.7, 0.32, 2.9), &k.gold);
        // canaleta + faixa LED vertical na face interna
        bx(&mut commands, &k, Vec3::new(px - side * 1.28, 14.6, stage_z + 0.85), Vec3::new(0.30, 23.6, 0.16), &k.alu_dark);
        led_bx(&mut commands, &k, Vec3::new(px - side * 1.28, 14.6, stage_z + 0.96), Vec3::new(0.17, 23.2, 0.06), order, Quat::IDENTITY);
        // arandelas quentes (praticas) na face frontal
        for y in [8.0f32, 15.0, 22.0] {
            bx(&mut commands, &k, Vec3::new(px, y, stage_z + 0.85), Vec3::new(0.34, 0.5, 0.22), &k.alu_dark);
            ball(&mut commands, &k, Vec3::new(px, y, stage_z + 1.02), 0.13, &warm_bulb);
        }
        blob(&mut commands, &k, Vec3::new(px, 2.56, stage_z - 0.4), 4.6, 4.6);
    }

    // ================= TORRES-ESPIrais (fantasia) =================
    // perfil torneado (lathe) com textura cenografica, varanda com
    // guarda-corpo, janelinhas quentes e orbe no bulbo superior
    let spire_profile: [(f32, f32); 11] = [
        (0.0, 0.0),
        (2.6, 0.0),
        (2.2, 2.5),
        (1.5, 7.0),
        (1.9, 11.0),
        (1.2, 16.0),
        (1.6, 20.5),
        (0.9, 25.0),
        (1.15, 28.5),
        (0.45, 32.0),
        (0.0, 35.0),
    ];
    let spire_mesh = meshes.add(meshkit::lathe(&spire_profile, 28, meshkit::Normals::Smooth));
    let spire_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(scenography_texture())),
        metallic_roughness_texture: Some(mr_paint.clone()),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        reflectance: 0.6,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(4.0, 7.0)),
        ..default()
    });
    for side in [-1.0f32, 1.0] {
        let (sx, sz) = (side * 20.5, stage_z - 4.5);
        let order = if side < 0.0 { 1.0 } else { 3.0 };
        commands.spawn((
            Mesh3d(spire_mesh.clone()),
            MeshMaterial3d(spire_mat.clone()),
            Transform::from_xyz(sx, 0.0, sz),
        ));
        // aneis de reforco nos bulbos (cintas de metal)
        for (ry, rr) in [(11.0f32, 1.95f32), (20.5, 1.65), (28.5, 1.2)] {
            commands.spawn((
                Mesh3d(meshes.add(Torus { minor_radius: 0.09, major_radius: rr })),
                MeshMaterial3d(k.gold.clone()),
                Transform::from_xyz(sx, ry, sz).with_rotation(Quat::from_rotation_x(PI / 2.0)),
            ));
        }
        // varanda no bulbo medio: piso anelar + guarda-corpo
        cyl_at(&mut commands, &k, Vec3::new(sx, 16.1, sz), 2.05, 0.16, &k.alu_dark, Quat::IDENTITY);
        for i in 0..12 {
            let a = i as f32 / 12.0 * PI * 2.0;
            let (gx, gz) = (sx + a.cos() * 1.95, sz + a.sin() * 1.95);
            bar(&mut commands, &k, Vec3::new(gx, 16.18, gz), Vec3::new(gx, 17.15, gz), 0.03, &k.alu);
        }
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: 0.035, major_radius: 1.95 })),
            MeshMaterial3d(k.alu.clone()),
            Transform::from_xyz(sx, 17.15, sz).with_rotation(Quat::from_rotation_x(PI / 2.0)),
        ));
        // janelinhas quentes subindo em espiral
        for i in 0..7 {
            let a = side * (0.7 + i as f32 * 0.85);
            let wy = 5.5 + i as f32 * 3.1;
            let wr = 1.55 - i as f32 * 0.09;
            bxr(
                &mut commands, &k,
                Vec3::new(sx + a.sin() * wr, wy, sz + a.cos() * wr),
                Vec3::new(0.42, 0.62, 0.08),
                &window_warm,
                Quat::from_rotation_y(a),
            );
        }
        // orbe luminoso no bulbo superior (kind 0)
        let orb_mat = k.led_mat(order);
        commands.spawn((
            Mesh3d(k.sph.clone()),
            MeshMaterial3d(orb_mat.clone()),
            LedPulseMat { mat: orb_mat, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_xyz(sx, 28.5, sz).with_scale(Vec3::splat(1.7)),
        ));
        blob(&mut commands, &k, Vec3::new(sx, 0.04, sz), 7.5, 7.5);
    }

    // ================= TORRES DE TRUSS + PAINEL + COROA + ENGRENAGEM =================
    let panel_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(0.55, 5.5));
    // gabinete do line array: perfil trapezoidal extrudado (frente
    // alta, tras curta = cunha de array de verdade)
    let cab_profile = vec![
        Vec2::new(0.42, -0.24),
        Vec2::new(0.42, 0.24),
        Vec2::new(-0.40, 0.15),
        Vec2::new(-0.40, -0.15),
    ];
    let cab_mesh = meshes.add(meshkit::extrude_profile(&cab_profile, 1.55, meshkit::Normals::Flat));
    for side in [-1.0f32, 1.0] {
        let tx = side * 25.0;
        let order = if side < 0.0 { 1.0 } else { 3.0 };
        // torre box-truss 28 m sobre base com lastro e estais
        truss(&mut commands, &k, Vec3::new(tx, 0.4, stage_z), Vec3::Y, 27.6, 1.15, 1.15, 2.3, &k.alu);
        bx(&mut commands, &k, Vec3::new(tx, 0.2, stage_z), Vec3::new(3.4, 0.4, 3.4), &k.alu_dark);
        for (ox, oz) in [(-1.9f32, -1.9f32), (1.9, -1.9), (-1.9, 1.9), (1.9, 1.9)] {
            bx(&mut commands, &k, Vec3::new(tx + ox, 0.45, stage_z + oz), Vec3::new(1.15, 0.9, 1.15), &k.black_paint);
            bar(
                &mut commands, &k,
                Vec3::new(tx + ox * 0.55, 5.2, stage_z + oz * 0.55),
                Vec3::new(tx + ox, 0.9, stage_z + oz),
                0.045, &k.galv,
            );
        }
        // estais de cabo do topo ate ancoras no chao (tras/lateral)
        for (ax, az) in [(side * 38.0, stage_z - 16.0), (side * 14.0, stage_z - 17.0)] {
            bar(&mut commands, &k, Vec3::new(tx, 27.4, stage_z), Vec3::new(ax, 0.3, az), 0.028, &k.alu_dark);
            bx(&mut commands, &k, Vec3::new(ax, 0.35, az), Vec3::new(1.3, 0.7, 1.3), &k.black_paint);
        }
        // painel LED vertical na frente da torre (cabinets + grade)
        bx(&mut commands, &k, Vec3::new(tx, 13.0, stage_z + 1.62), Vec3::new(2.5, 22.4, 0.34), &k.alu_dark);
        led_bx(&mut commands, &k, Vec3::new(tx, 13.0, stage_z + 1.84), Vec3::new(2.2, 22.0, 0.10), order, Quat::IDENTITY);
        bx(&mut commands, &k, Vec3::new(tx, 13.0, stage_z + 1.93), Vec3::new(2.2, 22.0, 0.03), &panel_overlay);
        // coroa luminosa: anel dourado + espinhos + orbe, com apoios
        for a in [0.6f32, 2.5, 4.4] {
            bar(
                &mut commands, &k,
                Vec3::new(tx + a.cos() * 1.1, 28.0, stage_z + a.sin() * 1.1),
                Vec3::new(tx + a.cos() * 2.55, 29.15, stage_z + a.sin() * 2.55),
                0.05, &k.gold,
            );
        }
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: 0.24, major_radius: 2.6 })),
            MeshMaterial3d(k.gold.clone()),
            Transform::from_xyz(tx, 29.2, stage_z).with_rotation(Quat::from_rotation_x(PI / 2.0)),
        ));
        let crown_trim = k.led_mat(order);
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: 0.09, major_radius: 2.6 })),
            MeshMaterial3d(crown_trim.clone()),
            LedPulseMat { mat: crown_trim, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_xyz(tx, 28.88, stage_z).with_rotation(Quat::from_rotation_x(PI / 2.0)),
        ));
        for i in 0..9 {
            let a = i as f32 / 9.0 * PI * 2.0;
            commands.spawn((
                Mesh3d(k.cone.clone()),
                MeshMaterial3d(k.gold.clone()),
                Transform::from_xyz(tx + a.cos() * 2.6, 30.35, stage_z + a.sin() * 2.6)
                    .with_scale(Vec3::new(0.8, 2.5, 0.8)),
            ));
            ball(&mut commands, &k, Vec3::new(tx + a.cos() * 2.6, 31.65, stage_z + a.sin() * 2.6), 0.17, &warm_bulb);
        }
        let orb_mat = k.led_mat(order);
        commands.spawn((
            Mesh3d(k.sph.clone()),
            MeshMaterial3d(orb_mat.clone()),
            LedPulseMat { mat: orb_mat, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_xyz(tx, 30.4, stage_z).with_scale(Vec3::splat(1.65)),
        ));
        // engrenagem decorativa de latao girando (eixo + raios + dentes)
        bar(&mut commands, &k, Vec3::new(tx, 23.5, stage_z + 1.2), Vec3::new(tx, 23.5, stage_z + 2.3), 0.16, &k.alu_dark);
        commands
            .spawn((
                GearDecor { dir: side },
                Transform::from_xyz(tx, 23.5, stage_z + 2.35),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Torus { minor_radius: 0.5, major_radius: 2.25 })),
                    MeshMaterial3d(k.brass.clone()),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(k.cyl.clone()),
                    MeshMaterial3d(k.brass.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(PI / 2.0))
                        .with_scale(Vec3::new(1.15, 0.65, 1.15)),
                ));
                for i in 0..6 {
                    let a = i as f32 / 6.0 * PI * 2.0;
                    p.spawn((
                        Mesh3d(k.bx.clone()),
                        MeshMaterial3d(k.brass.clone()),
                        Transform::from_xyz(a.cos() * 1.25, a.sin() * 1.25, 0.0)
                            .with_rotation(Quat::from_rotation_z(a))
                            .with_scale(Vec3::new(2.1, 0.34, 0.42)),
                    ));
                }
                for i in 0..12 {
                    let a = i as f32 / 12.0 * PI * 2.0;
                    p.spawn((
                        Mesh3d(k.bx.clone()),
                        MeshMaterial3d(k.brass.clone()),
                        Transform::from_xyz(a.cos() * 2.82, a.sin() * 2.82, 0.0)
                            .with_rotation(Quat::from_rotation_z(a))
                            .with_scale(Vec3::new(0.95, 0.62, 0.66)),
                    ));
                }
            });

        // ---------- LINE ARRAY pendurado ----------
        // braco de rigging saindo da torre + 2 motores de corrente
        let ax = side * 30.6;
        truss(
            &mut commands, &k,
            Vec3::new(tx, 24.6, stage_z + 2.2),
            Vec3::new(side, 0.0, 0.0),
            5.6, 0.55, 0.55, 1.4, &k.alu,
        );
        bar(&mut commands, &k, Vec3::new(tx, 27.6, stage_z + 1.2), Vec3::new(ax, 25.3, stage_z + 2.2), 0.035, &k.alu_dark);
        for dz in [-0.55f32, 0.55] {
            bx(&mut commands, &k, Vec3::new(ax, 24.15, stage_z + 2.2 + dz), Vec3::new(0.55, 0.85, 0.5), &k.black_paint);
            bar(&mut commands, &k, Vec3::new(ax, 23.75, stage_z + 2.2 + dz), Vec3::new(ax, 22.55, stage_z + 2.2 + dz), 0.03, &k.galv);
        }
        // bumper + 10 gabinetes em curva (splay crescente p/ baixo)
        bx(&mut commands, &k, Vec3::new(ax, 22.45, stage_z + 2.2), Vec3::new(1.7, 0.22, 1.5), &k.alu_dark);
        let (mut cy, mut cz) = (22.05f32, stage_z + 2.2);
        for i in 0..10 {
            let t = i as f32 / 9.0;
            let tilt = 0.03 + t * t * 0.62; // banana do array
            let rot = Quat::from_rotation_x(tilt) * Quat::from_rotation_y(-PI / 2.0);
            commands.spawn((
                Mesh3d(cab_mesh.clone()),
                MeshMaterial3d(k.speaker.clone()),
                Transform::from_xyz(ax, cy, cz).with_rotation(rot),
            ));
            // grade frontal + bochechas laterais de rigging
            let front = Vec3::new(ax, cy, cz) + Quat::from_rotation_x(tilt) * Vec3::new(0.0, 0.0, 0.44);
            bxr(&mut commands, &k, front, Vec3::new(1.42, 0.40, 0.05), &k.grille, Quat::from_rotation_x(tilt));
            for dx in [-0.80f32, 0.80] {
                bxr(
                    &mut commands, &k,
                    Vec3::new(ax + dx, cy, cz),
                    Vec3::new(0.06, 0.44, 0.78),
                    &k.alu_dark,
                    Quat::from_rotation_x(tilt),
                );
            }
            cy -= 0.50 * tilt.cos();
            cz += 0.50 * tilt.sin() + 0.015;
        }
        // cabo de sinal descendo do array ate o rack
        cable(
            &mut commands, &mut meshes, &k,
            &[
                Vec3::new(ax - side * 0.7, 21.6, stage_z + 1.7),
                Vec3::new(ax - side * 1.1, 16.0, stage_z + 1.2),
                Vec3::new(ax - side * 1.3, 9.0, stage_z + 1.5),
                Vec3::new(side * 28.6, 3.2, stage_z + 3.4),
            ],
            0.045,
        );
        // stack de subwoofers no chao (2x3) com grades e portas
        for row in 0..3 {
            for col in 0..2 {
                let (sx2, sy2) = (side * (30.4 + col as f32 * 1.75), 0.62 + row as f32 * 1.24);
                bx(&mut commands, &k, Vec3::new(sx2, sy2, stage_z + 6.4), Vec3::new(1.65, 1.16, 1.5), &k.speaker);
                bx(&mut commands, &k, Vec3::new(sx2, sy2 + 0.08, stage_z + 7.18), Vec3::new(1.5, 0.82, 0.06), &k.grille);
                bx(&mut commands, &k, Vec3::new(sx2, sy2 - 0.44, stage_z + 7.18), Vec3::new(1.3, 0.16, 0.06), &k.rubber);
            }
        }
        blob(&mut commands, &k, Vec3::new(side * 31.2, 0.09, stage_z + 6.6), 5.6, 3.4);
        // front fills na borda do deck
        for fx in [17.5f32, 23.0] {
            let rot = Quat::from_rotation_y(side * -0.18) * Quat::from_rotation_x(0.10);
            bxr(&mut commands, &k, Vec3::new(side * fx, 2.95, stage_z + 7.3), Vec3::new(1.15, 0.72, 0.8), &k.speaker, rot);
            let front = Vec3::new(side * fx, 2.95, stage_z + 7.3) + rot * Vec3::new(0.0, 0.0, 0.42);
            bxr(&mut commands, &k, front, Vec3::new(1.02, 0.6, 0.05), &k.grille, rot);
        }
    }

    // ================= TETO: vigas de truss + lona + letreiro =================
    // viga frontal (fileira 0 dos feixes + blinders + lasers moram nela)
    truss(&mut commands, &k, Vec3::new(-26.0, 26.9, stage_z + 1.6), Vec3::X, 52.0, 0.85, 0.85, 2.6, &k.alu);
    // viga traseira e laterais
    truss(&mut commands, &k, Vec3::new(-26.0, 27.6, stage_z - 5.6), Vec3::X, 52.0, 0.7, 0.7, 2.6, &k.alu);
    for side in [-1.0f32, 1.0] {
        truss(
            &mut commands, &k,
            Vec3::new(side * 25.0, 27.25, stage_z + 1.6),
            Vec3::new(0.0, 0.1, -1.0),
            7.3, 0.6, 0.6, 1.8, &k.alu,
        );
    }
    // lona inclinada entre as vigas, com terças visiveis por baixo
    bxr(
        &mut commands, &k,
        Vec3::new(0.0, 28.15, stage_z - 2.0),
        Vec3::new(56.0, 0.14, 10.6),
        &k.roof,
        Quat::from_rotation_x(0.085),
    );
    for i in 0..9 {
        let x = -24.0 + i as f32 * 6.0;
        bar(&mut commands, &k, Vec3::new(x, 27.55, stage_z + 2.6), Vec3::new(x, 28.35, stage_z - 6.6), 0.06, &k.alu_dark);
    }
    // sanefa frontal da lona + filete LED do beiral (kind 0, ordem 2)
    bx(&mut commands, &k, Vec3::new(0.0, 27.35, stage_z + 3.05), Vec3::new(56.0, 1.15, 0.12), &k.fabric);
    led_bx(&mut commands, &k, Vec3::new(0.0, 27.98, stage_z + 3.10), Vec3::new(56.0, 0.14, 0.08), 2.0, Quat::IDENTITY);
    // letreiro FESTIVAL sobre suportes de truss
    for sx in [-9.0f32, 9.0] {
        bar(&mut commands, &k, Vec3::new(sx, 27.7, stage_z + 1.2), Vec3::new(sx, 30.1, stage_z + 1.7), 0.07, &k.alu);
        bar(&mut commands, &k, Vec3::new(sx, 27.7, stage_z - 1.6), Vec3::new(sx, 30.6, stage_z + 1.55), 0.05, &k.alu);
    }
    let sign_tex = images.add(sign_texture());
    let sign_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive_texture: Some(sign_tex),
        emissive: LinearRgba::new(1.9, 1.7, 1.35, 1.0),
        unlit: true,
        ..default()
    });
    bx(&mut commands, &k, Vec3::new(0.0, 31.55, stage_z + 1.62), Vec3::new(24.6, 3.3, 0.35), &k.alu_dark);
    commands.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(sign_mat),
        Transform::from_xyz(0.0, 31.55, stage_z + 1.86).with_scale(Vec3::new(24.0, 3.0, 0.12)),
    ));
    // viga intermediaria de luz (fileira 1 dos feixes) acima do telao
    truss(&mut commands, &k, Vec3::new(-24.0, 22.15, stage_z + 1.2), Vec3::X, 48.0, 0.55, 0.55, 2.4, &k.alu);
    for side in [-1.0f32, 1.0] {
        bar(&mut commands, &k, Vec3::new(side * 23.6, 22.15, stage_z + 1.2), Vec3::new(side * 24.6, 26.4, stage_z + 1.4), 0.045, &k.galv);
        bar(&mut commands, &k, Vec3::new(side * 16.8, 22.15, stage_z + 1.2), Vec3::new(side * 16.8, 26.9, stage_z + 1.6), 0.045, &k.galv);
    }
    // strobe bars + battens LED pendurados nas vigas (detalhe de rig)
    for i in 0..8 {
        let x = -21.0 + i as f32 * 6.0;
        bx(&mut commands, &k, Vec3::new(x, 21.42, stage_z + 1.55), Vec3::new(1.5, 0.24, 0.3), &k.black_paint);
        bx(&mut commands, &k, Vec3::new(x, 21.42, stage_z + 1.72), Vec3::new(1.34, 0.13, 0.05), &lens_mat);
    }
    // luzes de trabalho quentes sob o teto (praticas, so emissivo)
    for i in 0..7 {
        let x = -18.0 + i as f32 * 6.0;
        bar(&mut commands, &k, Vec3::new(x, 27.9, stage_z - 4.6), Vec3::new(x, 27.15, stage_z - 4.6), 0.025, &k.rubber);
        ball(&mut commands, &k, Vec3::new(x, 27.0, stage_z - 4.6), 0.16, &warm_bulb);
    }

    // ================= ASAS LED ESCALONADAS + ANDAIME =================
    let wing_tex = images.add(wing_texture());
    let wing_overlay = overlay_mat(&mut materials, &overlay_tex, Vec2::new(2.0, 4.0));
    for side in [-1.0f32, 1.0] {
        // (distancia do centro, largura, altura, ordem no chase)
        let layers = [
            (31.0f32, 8.0f32, 21.0f32, if side < 0.0 { 0.5 } else { 3.5 }),
            (37.5, 7.0, 16.0, if side < 0.0 { 0.25 } else { 3.75 }),
            (43.0, 6.0, 11.0, if side < 0.0 { 0.0 } else { 4.0 }),
        ];
        for (dist, w, h, order) in layers {
            let rot = Quat::from_rotation_y(side * -0.38);
            let center = Vec3::new(side * dist, h / 2.0 + 1.2, stage_z + 1.0);
            let wing_mat = materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive_texture: Some(wing_tex.clone()),
                emissive: LinearRgba::new(1.5, 1.5, 1.5, 1.0),
                unlit: true,
                ..default()
            });
            // moldura de cabinets + conteudo + grade de pixels
            bxr(&mut commands, &k, center - rot * Vec3::new(0.0, 0.0, 0.16), Vec3::new(w + 0.35, h + 0.35, 0.4), &k.alu_dark, rot);
            commands.spawn((
                Mesh3d(k.bx.clone()),
                MeshMaterial3d(wing_mat.clone()),
                LedPulseMat {
                    mat: wing_mat,
                    base: LinearRgba::new(1.5, 1.5, 1.5, 1.0),
                    order,
                    kind: 1,
                },
                Transform::from_translation(center).with_rotation(rot).with_scale(Vec3::new(w, h, 0.22)),
            ));
            bxr(&mut commands, &k, center + rot * Vec3::new(0.0, 0.0, 0.15), Vec3::new(w, h, 0.03), &wing_overlay, rot);
            // contorno luminoso no topo (kind 0)
            led_bx(
                &mut commands, &k,
                center + rot * Vec3::new(0.0, h / 2.0 + 0.32, 0.05),
                Vec3::new(w + 0.4, 0.24, 0.4),
                order, rot,
            );
            // andaime atras: montantes, travessas, X e escoras ao chao
            let back = |lx: f32, ly: f32, lz: f32| center + rot * Vec3::new(lx, ly, lz);
            for lx in [-w / 2.0 + 0.4, 0.0, w / 2.0 - 0.4] {
                bar(&mut commands, &k, back(lx, -h / 2.0 - 1.1, -0.75), back(lx, h / 2.0, -0.75), 0.06, &k.galv);
            }
            for i in 0..4 {
                let ly = -h / 2.0 + (i as f32 + 0.5) * h / 4.0;
                bar(&mut commands, &k, back(-w / 2.0 + 0.4, ly, -0.75), back(w / 2.0 - 0.4, ly, -0.75), 0.045, &k.galv);
            }
            bar(&mut commands, &k, back(-w / 2.0 + 0.4, -h / 2.0, -0.8), back(w / 2.0 - 0.4, h / 2.0, -0.8), 0.04, &k.galv);
            bar(&mut commands, &k, back(-w / 2.0 + 0.4, h / 2.0, -0.8), back(w / 2.0 - 0.4, -h / 2.0, -0.8), 0.04, &k.galv);
            for lx in [-w / 2.0 + 0.6, w / 2.0 - 0.6] {
                let foot = back(lx, -h / 2.0 - 1.15, -4.6);
                bar(&mut commands, &k, back(lx, h * 0.18, -0.75), foot, 0.055, &k.galv);
                bx(&mut commands, &k, foot + Vec3::new(0.0, 0.35, 0.0), Vec3::new(1.2, 0.7, 1.2), &k.black_paint);
            }
            blob(&mut commands, &k, Vec3::new(center.x, 0.04, center.z - 1.5), w + 2.0, 5.0);
        }
    }

    // ================= PORTAL: aneis, petalas, cristais, pavilhoes =================
    // aneis/halo atras do telao: tubo cenografico + filete LED +
    // juntas de painel e escoras ate os pilares/teto
    for (radius, tube_r, order) in [(17.5f32, 0.62f32, 2.0f32), (15.6, 0.36, 2.0)] {
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: tube_r, major_radius: radius })),
            MeshMaterial3d(k.scenography.clone()),
            Transform::from_xyz(0.0, 14.5, stage_z - 3.4),
        ));
        let trim_mat = k.led_mat(order);
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: tube_r * 0.34, major_radius: radius })),
            MeshMaterial3d(trim_mat.clone()),
            LedPulseMat { mat: trim_mat, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_xyz(0.0, 14.5, stage_z - 3.4 + tube_r * 0.95),
        ));
        // juntas aparafusadas a cada 30 graus
        for i in 0..12 {
            let a = i as f32 / 12.0 * PI * 2.0;
            bxr(
                &mut commands, &k,
                Vec3::new(a.cos() * radius, 14.5 + a.sin() * radius, stage_z - 3.4),
                Vec3::new(tube_r * 2.3, 0.34, tube_r * 2.3),
                &k.alu_dark,
                Quat::from_rotation_z(a + PI / 2.0),
            );
        }
    }
    for side in [-1.0f32, 1.0] {
        bar(&mut commands, &k, Vec3::new(side * 12.4, 26.9, stage_z - 3.4), Vec3::new(side * 16.8, 27.2, stage_z - 1.2), 0.06, &k.galv);
        bar(&mut commands, &k, Vec3::new(side * 17.3, 16.5, stage_z - 3.4), Vec3::new(side * 16.8, 15.0, stage_z - 1.4), 0.06, &k.galv);
    }
    // petalas: placa cenografica extrudada (folha pontuda) + placa
    // de brilho inset com gradiente, presas ao anel por bracos
    let petal_profile: Vec<Vec2> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Vec2::new((t * PI).sin() * 1.05, t * 5.4)
        })
        .chain((0..=10).rev().map(|i| {
            let t = i as f32 / 10.0;
            Vec2::new(-(t * PI).sin() * 1.05, t * 5.4)
        }))
        .collect();
    let petal_mesh = meshes.add(meshkit::extrude_profile(&petal_profile, 0.34, meshkit::Normals::Flat));
    let petal_glow_mesh = meshes.add(meshkit::extrude_profile(&petal_profile, 0.10, meshkit::Normals::Flat));
    for i in 0..12 {
        let a = PI * (0.06 + 0.88 * i as f32 / 11.0);
        let order = (i % 5) as f32;
        let base = Vec3::new(a.cos() * 18.6, 14.5 + a.sin() * 18.6, stage_z - 2.9);
        let rot = Quat::from_rotation_z(a - PI / 2.0);
        bar(
            &mut commands, &k,
            Vec3::new(a.cos() * 17.5, 14.5 + a.sin() * 17.5, stage_z - 3.2),
            base + rot * Vec3::new(0.0, 0.8, -0.2),
            0.07, &k.alu_dark,
        );
        commands.spawn((
            Mesh3d(petal_mesh.clone()),
            MeshMaterial3d(k.scenography.clone()),
            Transform::from_translation(base).with_rotation(rot),
        ));
        let glow_mat = k.petal_mat(order);
        commands.spawn((
            Mesh3d(petal_glow_mesh.clone()),
            MeshMaterial3d(glow_mat.clone()),
            LedPulseMat { mat: glow_mat, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_translation(base + rot * Vec3::new(0.0, 0.55, 0.24))
                .with_rotation(rot)
                .with_scale(Vec3::new(0.72, 0.82, 1.0)),
        ));
        // nervura central dourada
        bxr(
            &mut commands, &k,
            base + rot * Vec3::new(0.0, 2.7, 0.22),
            Vec3::new(0.14, 4.9, 0.10),
            &k.gold,
            rot,
        );
    }
    // cristais facetados (lathe hexagonal flat) em base de metal com
    // uplight de chao — fantasia, mas montada como peca de cena
    let crystal_profile: [(f32, f32); 6] = [
        (0.0, 0.0),
        (1.55, 0.0),
        (1.30, 0.55),
        (0.95, 0.72),
        (0.62, 0.90),
        (0.0, 1.0),
    ];
    let crystal_mesh = meshes.add(meshkit::lathe(&crystal_profile, 6, meshkit::Normals::Flat));
    let crystal_glows = [(0.15, 1.7, 2.4), (2.4, 0.4, 1.9), (0.4, 2.2, 1.2)];
    for side in [-1.0f32, 1.0] {
        for (j, (dx, h, tilt)) in [(34.0f32, 15.0f32, 0.16f32), (39.5, 10.5, -0.22), (46.0, 7.5, 0.30)]
            .into_iter()
            .enumerate()
        {
            let (gx, gy, gz) = crystal_glows[j];
            let cry_mat = materials.add(StandardMaterial {
                base_color: Color::srgba(0.45, 0.65, 0.85, 0.78),
                emissive: LinearRgba::new(gx, gy, gz, 1.0),
                emissive_texture: Some(petal_tex.clone()),
                alpha_mode: AlphaMode::Blend,
                metallic: 0.1,
                perceptual_roughness: 0.18,
                reflectance: 0.9,
                ..default()
            });
            let pos = Vec3::new(side * dx, -0.4, stage_z + 4.0);
            commands.spawn((
                Mesh3d(crystal_mesh.clone()),
                MeshMaterial3d(cry_mat),
                Transform::from_translation(pos)
                    .with_rotation(Quat::from_rotation_z(side * tilt))
                    .with_scale(Vec3::new(1.15, h, 1.15)),
            ));
            // colar de montagem + caixa de uplight + cabo
            cyl_at(&mut commands, &k, Vec3::new(side * dx, 0.35, stage_z + 4.0), 1.95, 0.7, &k.alu_dark, Quat::IDENTITY);
            bx(&mut commands, &k, Vec3::new(side * dx - side * 2.4, 0.32, stage_z + 6.2), Vec3::new(0.7, 0.64, 0.7), &k.black_paint);
            cyl_at(
                &mut commands, &k,
                Vec3::new(side * dx - side * 2.4, 0.72, stage_z + 6.2),
                0.24, 0.14, &lens_mat,
                Quat::from_rotation_x(0.5),
            );
            blob(&mut commands, &k, Vec3::new(side * dx, 0.09, stage_z + 4.2), 5.2, 5.2);
        }
    }
    // pavilhoes secundarios ao fundo: predio cenografico com telhado,
    // banner, janelas e filete LED (profundidade)
    for side in [-1.0f32, 1.0] {
        let (px, pz) = (side * 52.0, stage_z - 14.0);
        let order = if side < 0.0 { 0.0 } else { 4.0 };
        bx(&mut commands, &k, Vec3::new(px, 3.5, pz), Vec3::new(13.0, 7.0, 10.0), &k.scenography);
        commands.spawn((
            Mesh3d(meshes.add(Cone::new(9.5, 6.0).mesh().resolution(4))),
            MeshMaterial3d(k.roof.clone()),
            Transform::from_xyz(px, 10.0, pz).with_rotation(Quat::from_rotation_y(PI / 4.0)),
        ));
        led_bx(&mut commands, &k, Vec3::new(px, 7.15, pz), Vec3::new(13.4, 0.28, 10.4), order, Quat::IDENTITY);
        // banner frontal + janelas quentes + porta
        bx(&mut commands, &k, Vec3::new(px, 5.6, pz + 5.06), Vec3::new(7.5, 1.7, 0.1), &k.fabric);
        for wx in [-4.2f32, -1.4, 1.4, 4.2] {
            bx(&mut commands, &k, Vec3::new(px + wx, 3.4, pz + 5.06), Vec3::new(1.15, 1.7, 0.08), &window_warm);
            bx(&mut commands, &k, Vec3::new(px + wx, 3.4, pz + 5.12), Vec3::new(0.08, 1.7, 0.04), &k.alu_dark);
        }
        bx(&mut commands, &k, Vec3::new(px, 1.25, pz + 5.06), Vec3::new(1.7, 2.5, 0.1), &k.alu_dark);
        ball(&mut commands, &k, Vec3::new(px, 13.4, pz), 0.42, &warm_bulb);
        blob(&mut commands, &k, Vec3::new(px, 0.04, pz), 16.0, 13.0);
    }

    // ================= CABINE DO DJ =================
    // riser + corpo cenografico + frente LED (kind 2) + controladora
    // detalhada (jogs, pads, knobs, displays) + monitores + laptop
    bx(&mut commands, &k, Vec3::new(0.0, 2.63, stage_z + 4.6), Vec3::new(9.8, 0.24, 4.1), &k.black_paint);
    bx(&mut commands, &k, Vec3::new(0.0, 2.77, stage_z + 4.6), Vec3::new(9.8, 0.05, 4.1), &deck_mat);
    blob(&mut commands, &k, Vec3::new(0.0, 2.56, stage_z + 4.6), 11.5, 5.6);
    // corpo da cabine com laterais cenograficas e tampo de aluminio
    bx(&mut commands, &k, Vec3::new(0.0, 3.31, stage_z + 5.1), Vec3::new(7.6, 1.12, 1.6), &k.scenography);
    bx(&mut commands, &k, Vec3::new(0.0, 3.90, stage_z + 5.1), Vec3::new(7.9, 0.09, 1.85), &k.alu_dark);
    bx(&mut commands, &k, Vec3::new(0.0, 2.82, stage_z + 5.1), Vec3::new(7.8, 0.14, 1.75), &k.alu_dark);
    // frente LED em moldura (forma do logo, pulso do Light Engine)
    bx(&mut commands, &k, Vec3::new(0.0, 3.31, stage_z + 5.94), Vec3::new(7.3, 1.02, 0.10), &k.alu_dark);
    let booth_front_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive_texture: Some(images.add(booth_front_texture())),
        emissive: LinearRgba::new(0.9, 0.2, 2.6, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(booth_front_mat.clone()),
        LedPulseMat {
            mat: booth_front_mat,
            base: LinearRgba::new(0.9, 0.2, 2.6, 1.0),
            order: 2.0,
            kind: 2,
        },
        Transform::from_xyz(0.0, 3.31, stage_z + 6.02).with_scale(Vec3::new(7.05, 0.88, 0.06)),
    ));
    // controladora: 2 decks + mixer central sobre o tampo
    let pad_mats: Vec<Handle<StandardMaterial>> = [(0.1, 1.9, 2.4), (2.6, 0.5, 1.6), (2.6, 1.5, 0.3), (0.4, 2.4, 0.9)]
        .iter()
        .map(|&(r, g, b)| {
            materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::new(r, g, b, 1.0),
                unlit: true,
                ..default()
            })
        })
        .collect();
    let display_a = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive_texture: Some(images.add(display_texture(1, false))),
        emissive: LinearRgba::new(1.25, 1.25, 1.25, 1.0),
        unlit: true,
        ..default()
    });
    let display_b = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive_texture: Some(images.add(display_texture(7, true))),
        emissive: LinearRgba::new(1.25, 1.25, 1.25, 1.0),
        unlit: true,
        ..default()
    });
    // perfil do jog wheel (lathe: prato com borda e cubo)
    let jog_profile: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.40, 0.0),
        (0.44, 0.05),
        (0.44, 0.11),
        (0.36, 0.14),
        (0.12, 0.15),
        (0.0, 0.16),
    ];
    let jog_mesh = meshes.add(meshkit::lathe(&jog_profile, 36, meshkit::Normals::Smooth));
    for side in [-1.0f32, 1.0] {
        let dx = side * 1.92;
        bx(&mut commands, &k, Vec3::new(dx, 4.02, stage_z + 5.1), Vec3::new(2.05, 0.17, 1.35), &k.black_paint);
        bx(&mut commands, &k, Vec3::new(dx, 4.12, stage_z + 5.1), Vec3::new(1.95, 0.03, 1.25), &k.alu_dark);
        // jog + anel luminoso + marcador
        commands.spawn((
            Mesh3d(jog_mesh.clone()),
            MeshMaterial3d(k.alu_dark.clone()),
            Transform::from_xyz(dx - side * 0.38, 4.13, stage_z + 5.28),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: 0.022, major_radius: 0.45 })),
            MeshMaterial3d(pad_mats[if side < 0.0 { 0 } else { 1 }].clone()),
            Transform::from_xyz(dx - side * 0.38, 4.16, stage_z + 5.28)
                .with_rotation(Quat::from_rotation_x(PI / 2.0)),
        ));
        // pads de performance 4x2
        for row in 0..2 {
            for col in 0..4 {
                bx(
                    &mut commands, &k,
                    Vec3::new(dx - side * 0.38 + (col as f32 - 1.5) * 0.24, 4.145, stage_z + 4.62 + row as f32 * 0.24),
                    Vec3::new(0.19, 0.035, 0.19),
                    &pad_mats[(col + row * 2) % 4],
                );
            }
        }
        // knobs e botoes do deck
        for i in 0..4 {
            cyl_at(
                &mut commands, &k,
                Vec3::new(dx + side * 0.72, 4.17, stage_z + 4.68 + i as f32 * 0.27),
                0.055, 0.09, &k.alu, Quat::IDENTITY,
            );
        }
        // display inclinado do deck
        bxr(
            &mut commands, &k,
            Vec3::new(dx, 4.30, stage_z + 4.52),
            Vec3::new(1.15, 0.62, 0.06),
            if side < 0.0 { &display_a } else { &display_b },
            Quat::from_rotation_x(-0.42),
        );
        bxr(
            &mut commands, &k,
            Vec3::new(dx, 4.28, stage_z + 4.49),
            Vec3::new(1.25, 0.72, 0.05),
            &k.black_paint,
            Quat::from_rotation_x(-0.42),
        );
    }
    // mixer central: faders, knobs, VU meters
    bx(&mut commands, &k, Vec3::new(0.0, 4.02, stage_z + 5.1), Vec3::new(1.55, 0.17, 1.35), &k.black_paint);
    for col in 0..4 {
        let fx = -0.54 + col as f32 * 0.36;
        bx(&mut commands, &k, Vec3::new(fx, 4.12, stage_z + 5.42), Vec3::new(0.045, 0.02, 0.55), &k.rubber);
        bx(&mut commands, &k, Vec3::new(fx, 4.15, stage_z + 5.30 + (col as f32) * 0.07), Vec3::new(0.16, 0.05, 0.09), &k.white_paint);
        for row in 0..3 {
            cyl_at(
                &mut commands, &k,
                Vec3::new(fx, 4.16, stage_z + 4.78 + row as f32 * 0.22),
                0.06, 0.09, &k.alu, Quat::IDENTITY,
            );
        }
    }
    for i in 0..7 {
        let vu = if i < 5 { &pad_mats[3] } else { &pad_mats[2] };
        bx(&mut commands, &k, Vec3::new(-0.18 + (i % 2) as f32 * 0.36, 4.13, stage_z + 4.66 + (i / 2) as f32 * 0.11), Vec3::new(0.26, 0.025, 0.07), vu);
    }
    // crossfader
    bx(&mut commands, &k, Vec3::new(0.0, 4.12, stage_z + 5.72), Vec3::new(0.85, 0.02, 0.045), &k.rubber);
    bx(&mut commands, &k, Vec3::new(0.12, 4.15, stage_z + 5.72), Vec3::new(0.09, 0.05, 0.16), &k.white_paint);
    // laptop em suporte (esquerda) + fone em suporte (direita)
    bar(&mut commands, &k, Vec3::new(-3.35, 3.95, stage_z + 4.75), Vec3::new(-3.35, 4.42, stage_z + 4.62), 0.035, &k.alu_dark);
    bxr(&mut commands, &k, Vec3::new(-3.35, 4.52, stage_z + 4.78), Vec3::new(0.95, 0.62, 0.05), &display_a, Quat::from_rotation_x(-0.30) * Quat::from_rotation_y(0.35));
    bxr(&mut commands, &k, Vec3::new(-3.35, 4.34, stage_z + 4.98), Vec3::new(0.95, 0.04, 0.62), &k.alu_dark, Quat::from_rotation_y(0.35));
    bar(&mut commands, &k, Vec3::new(3.35, 3.95, stage_z + 4.9), Vec3::new(3.35, 4.48, stage_z + 4.9), 0.03, &k.alu_dark);
    commands.spawn((
        Mesh3d(meshes.add(meshkit::arc_tube(0.30, 0.035, PI, 20, 8))),
        MeshMaterial3d(k.black_paint.clone()),
        Transform::from_xyz(3.35, 4.48, stage_z + 4.9).with_rotation(Quat::from_rotation_x(PI / 2.0)),
    ));
    for dx in [-0.30f32, 0.30] {
        cyl_at(&mut commands, &k, Vec3::new(3.35 + dx, 4.42, stage_z + 4.9), 0.13, 0.10, &k.black_paint, Quat::from_rotation_z(PI / 2.0));
    }
    // microfone em boom articulado
    bar(&mut commands, &k, Vec3::new(3.7, 3.95, stage_z + 4.6), Vec3::new(3.15, 4.85, stage_z + 4.75), 0.028, &k.alu_dark);
    bar(&mut commands, &k, Vec3::new(3.15, 4.85, stage_z + 4.75), Vec3::new(2.55, 4.72, stage_z + 4.95), 0.028, &k.alu_dark);
    cyl_at(&mut commands, &k, Vec3::new(2.48, 4.70, stage_z + 4.98), 0.07, 0.30, &k.black_paint, Quat::from_rotation_z(1.25));
    ball(&mut commands, &k, Vec3::new(2.36, 4.66, stage_z + 5.0), 0.095, &k.alu_dark);
    // monitores de palco em pedestais, virados pro DJ
    let woofer_profile: [(f32, f32); 5] = [(0.0, 0.0), (0.30, 0.02), (0.34, 0.10), (0.20, 0.16), (0.0, 0.18)];
    let woofer_mesh = meshes.add(meshkit::lathe(&woofer_profile, 24, meshkit::Normals::Smooth));
    for side in [-1.0f32, 1.0] {
        let (mx, mz) = (side * 4.85, stage_z + 4.15);
        bar(&mut commands, &k, Vec3::new(mx, 2.52, mz), Vec3::new(mx, 4.05, mz), 0.05, &k.alu_dark);
        for a in [0.0f32, 2.1, 4.2] {
            bar(&mut commands, &k, Vec3::new(mx, 2.95, mz), Vec3::new(mx + a.cos() * 0.55, 2.52, mz + a.sin() * 0.55), 0.03, &k.alu_dark);
        }
        let rot = Quat::from_rotation_y(side * 0.55);
        bxr(&mut commands, &k, Vec3::new(mx, 4.55, mz), Vec3::new(0.95, 1.05, 0.85), &k.speaker, rot);
        let front = Vec3::new(mx, 4.48, mz) + rot * Vec3::new(0.0, 0.0, 0.44);
        commands.spawn((
            Mesh3d(woofer_mesh.clone()),
            MeshMaterial3d(k.rubber.clone()),
            Transform::from_translation(front).with_rotation(rot * Quat::from_rotation_x(PI / 2.0)),
        ));
        let tweet = Vec3::new(mx, 4.92, mz) + rot * Vec3::new(0.0, 0.0, 0.44);
        cyl_at(&mut commands, &k, tweet, 0.11, 0.08, &k.alu_dark, rot * Quat::from_rotation_x(PI / 2.0));
        blob(&mut commands, &k, Vec3::new(mx, 2.56, mz), 1.7, 1.7);
    }
    // cabos da cabine descendo pro deck + rampa de cabo
    cable(
        &mut commands, &mut meshes, &k,
        &[
            Vec3::new(2.6, 3.95, stage_z + 4.45),
            Vec3::new(3.6, 3.1, stage_z + 4.1),
            Vec3::new(4.6, 2.62, stage_z + 4.9),
            Vec3::new(7.5, 2.60, stage_z + 5.6),
            Vec3::new(11.0, 2.60, stage_z + 4.2),
        ],
        0.04,
    );
    for i in 0..4 {
        bx(&mut commands, &k, Vec3::new(5.6 + i as f32 * 1.7, 2.60, stage_z + 5.35 - i as f32 * 0.28), Vec3::new(1.65, 0.15, 0.55), &ramp_mat);
    }

    // ---- figura do DJ (proporcoes humanas, roupa, fone) ----
    let skin = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.42, 0.30),
        metallic: 0.0,
        perceptual_roughness: 0.62,
        ..default()
    });
    let hoodie = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.16, 0.20),
        metallic: 0.0,
        perceptual_roughness: 0.92,
        ..default()
    });
    let denim = materials.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.09, 0.16),
        metallic: 0.0,
        perceptual_roughness: 0.9,
        ..default()
    });
    let hair = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.025, 0.02),
        metallic: 0.0,
        perceptual_roughness: 0.85,
        ..default()
    });
    let torso_profile: [(f32, f32); 7] = [
        (0.0, 0.0),
        (0.30, 0.0),
        (0.34, 0.28),
        (0.30, 0.55),
        (0.35, 0.78),
        (0.24, 0.95),
        (0.0, 1.0),
    ];
    let torso_mesh = meshes.add(meshkit::lathe(&torso_profile, 20, meshkit::Normals::Smooth));
    commands
        .spawn((
            DjFigure,
            Transform::from_xyz(0.0, 2.80, stage_z + 3.55).with_scale(Vec3::splat(1.14)),
            Visibility::default(),
        ))
        .with_children(|p| {
            // pernas + tenis
            for side in [-1.0f32, 1.0] {
                p.spawn((
                    Mesh3d(k.cyl.clone()),
                    MeshMaterial3d(denim.clone()),
                    Transform::from_xyz(side * 0.17, 0.48, 0.0)
                        .with_rotation(Quat::from_rotation_z(side * 0.06))
                        .with_scale(Vec3::new(0.30, 0.96, 0.30)),
                ));
                p.spawn((
                    Mesh3d(k.bx.clone()),
                    MeshMaterial3d(k.white_paint.clone()),
                    Transform::from_xyz(side * 0.20, 0.05, 0.10).with_scale(Vec3::new(0.17, 0.10, 0.40)),
                ));
            }
            // tronco (hoodie) + ziper + logo emissivo discreto
            p.spawn((
                Mesh3d(torso_mesh.clone()),
                MeshMaterial3d(hoodie.clone()),
                Transform::from_xyz(0.0, 0.92, 0.0).with_scale(Vec3::new(1.18, 1.0, 0.82)),
            ));
            p.spawn((
                Mesh3d(k.bx.clone()),
                MeshMaterial3d(k.alu_dark.clone()),
                Transform::from_xyz(0.0, 1.38, 0.27).with_scale(Vec3::new(0.035, 0.72, 0.02)),
            ));
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(pad_mats[0].clone()),
                Transform::from_xyz(0.16, 1.62, 0.26).with_scale(Vec3::splat(0.09)),
            ));
            // cabeca + cabelo + barba curta
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(skin.clone()),
                Transform::from_xyz(0.0, 2.12, 0.0).with_scale(Vec3::new(0.42, 0.50, 0.44)),
            ));
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(hair.clone()),
                Transform::from_xyz(0.0, 2.24, -0.045).with_scale(Vec3::new(0.45, 0.42, 0.46)),
            ));
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(hair.clone()),
                Transform::from_xyz(0.0, 1.97, 0.10).with_scale(Vec3::new(0.36, 0.30, 0.34)),
            ));
            // fone: arco + conchas com anel luminoso
            p.spawn((
                Mesh3d(meshes.add(meshkit::arc_tube(0.27, 0.032, PI, 20, 8))),
                MeshMaterial3d(k.black_paint.clone()),
                Transform::from_xyz(0.0, 2.14, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0)),
            ));
            for side in [-1.0f32, 1.0] {
                p.spawn((
                    Mesh3d(k.cyl.clone()),
                    MeshMaterial3d(k.black_paint.clone()),
                    Transform::from_xyz(side * 0.26, 2.12, 0.0)
                        .with_rotation(Quat::from_rotation_z(PI / 2.0))
                        .with_scale(Vec3::new(0.30, 0.11, 0.30)),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Torus { minor_radius: 0.018, major_radius: 0.13 })),
                    MeshMaterial3d(pad_mats[0].clone()),
                    Transform::from_xyz(side * 0.325, 2.12, 0.0)
                        .with_rotation(Quat::from_rotation_y(PI / 2.0)),
                ));
            }
            // bracos erguidos (ombro -> cotovelo -> mao), pose de drop
            for side in [-1.0f32, 1.0] {
                let shoulder = Vec3::new(side * 0.40, 1.78, 0.0);
                let elbow = Vec3::new(side * 0.78, 2.18, 0.10);
                let hand = Vec3::new(side * 0.66, 2.72, 0.22);
                for (a, b, r) in [(shoulder, elbow, 0.115), (elbow, hand, 0.095)] {
                    let dir = b - a;
                    let len = dir.length();
                    p.spawn((
                        Mesh3d(k.cyl.clone()),
                        MeshMaterial3d(hoodie.clone()),
                        Transform::from_translation((a + b) / 2.0)
                            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
                            .with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
                    ));
                }
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(skin.clone()),
                    Transform::from_translation(hand).with_scale(Vec3::splat(0.17)),
                ));
            }
        });

    // ================= RISERS LATERAIS + MICROFONES =================
    for side in [-1.0f32, 1.0] {
        let rx = side * 12.5;
        bx(&mut commands, &k, Vec3::new(rx, 2.84, stage_z + 4.4), Vec3::new(5.2, 0.64, 3.6), &k.black_paint);
        bx(&mut commands, &k, Vec3::new(rx, 3.18, stage_z + 4.4), Vec3::new(5.2, 0.05, 3.6), &deck_mat);
        led_bx(&mut commands, &k, Vec3::new(rx, 3.02, stage_z + 6.24), Vec3::new(5.2, 0.10, 0.06), if side < 0.0 { 1.0 } else { 3.0 }, Quat::IDENTITY);
        // degraus de acesso na lateral interna
        for i in 0..2 {
            bx(
                &mut commands, &k,
                Vec3::new(rx - side * (2.95 + i as f32 * 0.42), 2.98 - i as f32 * 0.24, stage_z + 4.4),
                Vec3::new(0.45, 0.10, 1.6),
                &k.galv,
            );
        }
        // pedestal de microfone + mic + cabo enrolado no piso
        let (mx, mz) = (rx + side * 0.8, stage_z + 5.2);
        cyl_at(&mut commands, &k, Vec3::new(mx, 3.24, mz), 0.34, 0.06, &k.alu_dark, Quat::IDENTITY);
        bar(&mut commands, &k, Vec3::new(mx, 3.27, mz), Vec3::new(mx, 4.85, mz), 0.028, &k.alu_dark);
        bar(&mut commands, &k, Vec3::new(mx, 4.85, mz), Vec3::new(mx - side * 0.55, 5.02, mz + 0.25), 0.024, &k.alu_dark);
        cyl_at(&mut commands, &k, Vec3::new(mx - side * 0.62, 5.03, mz + 0.28), 0.065, 0.28, &k.black_paint, Quat::from_rotation_z(side * 1.15));
        commands.spawn((
            Mesh3d(meshes.add(Torus { minor_radius: 0.045, major_radius: 0.42 })),
            MeshMaterial3d(k.rubber.clone()),
            Transform::from_xyz(mx + side * 0.7, 3.24, mz - 0.8).with_rotation(Quat::from_rotation_x(PI / 2.0)),
        ));
        blob(&mut commands, &k, Vec3::new(rx, 2.56, stage_z + 4.4), 6.4, 4.6);
    }

    // ================= BACKSTAGE: cases, racks, equipamentos =================
    // flight case com perfis de aluminio, cantoneiras e fechos
    let flight_case = |c: &mut Commands, pos: Vec3, size: Vec3, yaw: f32| {
        let rot = Quat::from_rotation_y(yaw);
        bxr(c, &k, pos, size, &k.case_mat, rot);
        // perfis verticais e horizontais de aluminio
        for dx in [-0.5f32, 0.5] {
            for dz in [-0.5f32, 0.5] {
                bxr(
                    c, &k,
                    pos + rot * Vec3::new(dx * size.x, 0.0, dz * size.z),
                    Vec3::new(0.09, size.y + 0.04, 0.09),
                    &k.alu, rot,
                );
            }
        }
        for dy in [-0.5f32, 0.5] {
            bxr(c, &k, pos + rot * Vec3::new(0.0, dy * size.y, size.z / 2.0), Vec3::new(size.x + 0.04, 0.09, 0.09), &k.alu, rot);
            bxr(c, &k, pos + rot * Vec3::new(0.0, dy * size.y, -size.z / 2.0), Vec3::new(size.x + 0.04, 0.09, 0.09), &k.alu, rot);
        }
        // fechos frontais
        for dx in [-0.28f32, 0.28] {
            bxr(
                c, &k,
                pos + rot * Vec3::new(dx * size.x, size.y * 0.18, size.z / 2.0 + 0.04),
                Vec3::new(0.16, 0.24, 0.07),
                &k.galv, rot,
            );
        }
    };
    for side in [-1.0f32, 1.0] {
        // pilha de cases no fundo do palco
        flight_case(&mut commands, Vec3::new(side * 11.5, 3.15, stage_z - 4.6), Vec3::new(2.3, 1.25, 1.5), side * 0.06);
        flight_case(&mut commands, Vec3::new(side * 11.4, 4.32, stage_z - 4.6), Vec3::new(1.9, 1.05, 1.3), side * -0.10);
        flight_case(&mut commands, Vec3::new(side * 14.2, 3.02, stage_z - 4.2), Vec3::new(1.7, 1.0, 1.25), side * 0.22);
        flight_case(&mut commands, Vec3::new(side * 8.9, 2.97, stage_z - 4.9), Vec3::new(1.5, 0.9, 1.1), side * -0.15);
        blob(&mut commands, &k, Vec3::new(side * 11.6, 2.56, stage_z - 4.5), 7.5, 3.2);
        // rack de amplificadores com ventilacao e LEDs de status
        let (rx, rz) = (side * 27.6, stage_z + 3.6);
        bx(&mut commands, &k, Vec3::new(rx, 3.55, rz), Vec3::new(1.5, 2.05, 1.25), &k.black_paint);
        for i in 0..5 {
            let y = 2.85 + i as f32 * 0.38;
            bx(&mut commands, &k, Vec3::new(rx, y, rz + 0.65), Vec3::new(1.34, 0.30, 0.05), &k.alu_dark);
            bx(&mut commands, &k, Vec3::new(rx - 0.42, y, rz + 0.69), Vec3::new(0.55, 0.16, 0.03), &k.grille);
            ball(&mut commands, &k, Vec3::new(rx + 0.48, y + 0.05, rz + 0.69), 0.035, &pad_mats[3]);
            ball(&mut commands, &k, Vec3::new(rx + 0.60, y + 0.05, rz + 0.69), 0.035, &pad_mats[2]);
        }
        blob(&mut commands, &k, Vec3::new(rx, 2.56, rz), 2.4, 2.2);
        // extintor + escada de mao encostada + trecho de truss reserva
        cyl_at(&mut commands, &k, Vec3::new(side * 15.9, 2.95, stage_z + 6.9), 0.16, 0.85, &k.red_paint, Quat::IDENTITY);
        cyl_at(&mut commands, &k, Vec3::new(side * 15.9, 3.45, stage_z + 6.9), 0.05, 0.18, &k.alu_dark, Quat::IDENTITY);
        for dx in [-0.28f32, 0.28] {
            bar(
                &mut commands, &k,
                Vec3::new(side * 18.6 + dx, 2.52, stage_z - 3.4),
                Vec3::new(side * 18.6 + dx, 6.4, stage_z - 4.7),
                0.04, &k.alu,
            );
        }
        for i in 0..7 {
            let t = i as f32 / 6.0;
            bar(
                &mut commands, &k,
                Vec3::new(side * 18.6 - 0.28, 2.9 + t * 3.3, stage_z - 3.55 - t * 1.1),
                Vec3::new(side * 18.6 + 0.28, 2.9 + t * 3.3, stage_z - 3.55 - t * 1.1),
                0.03, &k.alu,
            );
        }
    }
    // trecho de truss reserva deitado no fundo + rolo de cabo grosso
    truss(&mut commands, &k, Vec3::new(-6.5, 3.15, stage_z - 5.2), Vec3::X, 5.2, 0.42, 0.42, 1.3, &k.alu);
    commands.spawn((
        Mesh3d(meshes.add(Torus { minor_radius: 0.16, major_radius: 0.85 })),
        MeshMaterial3d(k.rubber.clone()),
        Transform::from_xyz(6.8, 2.72, stage_z - 5.0).with_rotation(Quat::from_rotation_x(PI / 2.0)),
    ));

    // ================= ESCADAS LATERAIS + GUARDA-CORPOS =================
    for side in [-1.0f32, 1.0] {
        // escada de andaime descendo pela lateral do deck
        let sx = side * 30.1;
        let (top_z, bot_z) = (stage_z - 0.6, stage_z - 6.4);
        for dx in [-0.62f32, 0.62] {
            bar(&mut commands, &k, Vec3::new(sx + dx, 2.45, top_z), Vec3::new(sx + dx, 0.12, bot_z), 0.055, &k.galv);
            // corrimao externo
            bar(&mut commands, &k, Vec3::new(sx + dx, 3.45, top_z), Vec3::new(sx + dx, 1.12, bot_z), 0.04, &k.galv);
        }
        for i in 0..9 {
            let t = i as f32 / 8.0;
            let y = 2.32 - t * 2.05;
            let z = top_z - 0.35 - t * (top_z - bot_z - 0.7);
            bx(&mut commands, &k, Vec3::new(sx, y, z), Vec3::new(1.35, 0.07, 0.62), &k.galv);
            if i % 2 == 0 {
                bar(&mut commands, &k, Vec3::new(sx + 0.62, y, z), Vec3::new(sx + 0.62, y + 1.0, z), 0.035, &k.galv);
            }
        }
        blob(&mut commands, &k, Vec3::new(sx, 0.04, (top_z + bot_z) / 2.0), 2.6, 7.5);
        // guarda-corpo da lateral traseira do deck
        for i in 0..5 {
            let z = stage_z - 7.6 + i as f32 * 1.9;
            bar(&mut commands, &k, Vec3::new(side * 28.9, 2.52, z), Vec3::new(side * 28.9, 3.62, z), 0.04, &k.galv);
        }
        bar(&mut commands, &k, Vec3::new(side * 28.9, 3.62, stage_z - 7.6), Vec3::new(side * 28.9, 3.62, stage_z - 0.2), 0.04, &k.galv);
        bar(&mut commands, &k, Vec3::new(side * 28.9, 3.08, stage_z - 7.6), Vec3::new(side * 28.9, 3.08, stage_z - 0.2), 0.032, &k.galv);
    }
    // guarda-corpo traseiro completo
    for i in 0..15 {
        let x = -28.0 + i as f32 * 4.0;
        bar(&mut commands, &k, Vec3::new(x, 2.52, stage_z - 7.85), Vec3::new(x, 3.62, stage_z - 7.85), 0.04, &k.galv);
    }
    bar(&mut commands, &k, Vec3::new(-28.9, 3.62, stage_z - 7.85), Vec3::new(28.9, 3.62, stage_z - 7.85), 0.04, &k.galv);
    bar(&mut commands, &k, Vec3::new(-28.9, 3.08, stage_z - 7.85), Vec3::new(28.9, 3.08, stage_z - 7.85), 0.032, &k.galv);

    // ================= FRENTE: mojo barrier, pit, canhoes =================
    // grade de seguranca continua (a multidao comeca em z=-19.5)
    let barrier_z = stage_z + 9.45; // -20.55
    for i in 0..22 {
        let x = -26.25 + i as f32 * 2.5;
        // painel frontal de malha levemente inclinado + base + degrau
        bxr(&mut commands, &k, Vec3::new(x, 0.78, barrier_z), Vec3::new(2.44, 1.30, 0.08), &barricade_mat, Quat::from_rotation_x(0.10));
        bx(&mut commands, &k, Vec3::new(x, 0.06, barrier_z - 0.42), Vec3::new(2.44, 0.12, 1.15), &k.galv);
        bx(&mut commands, &k, Vec3::new(x, 0.42, barrier_z - 0.72), Vec3::new(2.44, 0.08, 0.5), &k.galv);
        for dx in [-1.18f32, 1.18] {
            bar(&mut commands, &k, Vec3::new(x + dx, 0.1, barrier_z - 0.85), Vec3::new(x + dx, 1.42, barrier_z - 0.06), 0.045, &k.galv);
        }
    }
    bar(&mut commands, &k, Vec3::new(-27.5, 1.46, barrier_z - 0.02), Vec3::new(27.5, 1.46, barrier_z - 0.02), 0.055, &k.alu);
    blob(&mut commands, &k, Vec3::new(0.0, 0.09, barrier_z - 0.3), 56.0, 2.2);
    // escadinhas do pit ate o deck + rampas de cabo no pit
    for side in [-1.0f32, 1.0] {
        for i in 0..3 {
            bx(
                &mut commands, &k,
                Vec3::new(side * 14.0, 0.55 + i as f32 * 0.62, stage_z + 8.55 - i as f32 * 0.42),
                Vec3::new(1.5, 0.12, 0.55),
                &k.galv,
            );
        }
        bar(&mut commands, &k, Vec3::new(side * 14.85, 0.4, stage_z + 8.9), Vec3::new(side * 14.85, 2.6, stage_z + 8.0), 0.04, &k.galv);
    }
    for i in 0..7 {
        bx(&mut commands, &k, Vec3::new(-18.0 + i as f32 * 6.0, 0.10, stage_z + 8.75), Vec3::new(2.4, 0.18, 0.6), &ramp_mat);
    }
    // canhoes de CO2 (jatos do Light Engine saem em x=±10,±20, z=-21)
    for x in [-20.0f32, -10.0, 10.0, 20.0] {
        bx(&mut commands, &k, Vec3::new(x, 0.85, stage_z + 8.35), Vec3::new(0.85, 1.7, 0.85), &k.black_paint);
        bx(&mut commands, &k, Vec3::new(x, 1.78, stage_z + 8.35), Vec3::new(0.95, 0.16, 0.95), &k.alu_dark);
        cyl_at(&mut commands, &k, Vec3::new(x, 2.15, stage_z + 8.55), 0.17, 0.75, &k.alu_dark, Quat::from_rotation_x(0.45));
        cyl_at(&mut commands, &k, Vec3::new(x + 0.55, 0.75, stage_z + 8.2), 0.21, 1.5, &k.galv, Quat::IDENTITY);
        blob(&mut commands, &k, Vec3::new(x, 0.09, stage_z + 8.4), 2.0, 2.0);
    }
    // canhoes de confete (spawn do Light Engine em x=±8,±20, y=3.4)
    for x in [-20.0f32, -8.0, 8.0, 20.0] {
        bx(&mut commands, &k, Vec3::new(x, 1.05, stage_z + 8.75), Vec3::new(0.95, 2.1, 0.95), &k.black_paint);
        let dir = Vec3::new(0.0, 0.86, 0.51).normalize();
        let muzzle = Vec3::new(x, 2.35, stage_z + 8.85) + dir * 1.05;
        bar(&mut commands, &k, Vec3::new(x, 2.35, stage_z + 8.85), muzzle, 0.21, &k.alu_dark);
        cyl_at(&mut commands, &k, muzzle, 0.26, 0.22, &k.alu, Quat::from_rotation_arc(Vec3::Y, dir));
    }

    // ================= MOVING HEADS (26 feixes, 3 fileiras) =================
    // Ordem/idx IDENTICOS aos da Fase 4 (o Light Engine espelha por
    // idx): fileira 0 = viga frontal, 1 = viga intermediaria,
    // 2 = chao do palco. A cabeca do fixture e filha do pivo e gira
    // com o feixe; garra/garfo ficam fixos na estrutura.
    let beam_rows: [(u8, usize, f32, f32, f32, f32, f32, f32); 3] = [
        (0, 12, -22.0, 4.0, 26.02, stage_z + 1.6, 2.5, 58.0),
        (1, 6, -25.0, 10.0, 21.52, stage_z + 1.2, 2.1, 52.0),
        (2, 8, -21.0, 6.0, 3.22, stage_z + 7.4, 1.9, 46.0),
    ];
    let mut beam_idx = 0usize;
    for (row, count, x0, step, by, bz, radius, len) in beam_rows {
        for i in 0..count {
            let fx = if row == 1 {
                [-25.0, -16.8, -8.0, 8.0, 16.8, 25.0][i]
            } else {
                x0 + i as f32 * step
            };
            // garra/garfo fixos
            if row == 2 {
                bx(&mut commands, &k, Vec3::new(fx, 2.68, bz), Vec3::new(0.85, 0.32, 0.85), &k.black_paint);
                for dx in [-0.48f32, 0.48] {
                    bar(&mut commands, &k, Vec3::new(fx + dx, 2.82, bz), Vec3::new(fx + dx, by, bz), 0.055, &k.alu_dark);
                }
            } else {
                bx(&mut commands, &k, Vec3::new(fx, by + 0.62, bz), Vec3::new(0.8, 0.3, 0.8), &k.black_paint);
                for dx in [-0.48f32, 0.48] {
                    bar(&mut commands, &k, Vec3::new(fx + dx, by + 0.55, bz), Vec3::new(fx + dx, by, bz), 0.055, &k.alu_dark);
                }
            }
            let mat = k.beam[beam_idx % 4].clone();
            commands
                .spawn((
                    BeamPivot {
                        idx: beam_idx,
                        row,
                        phase: beam_idx as f32 * 0.7,
                        base_tilt: 0.55,
                        mat: mat.clone(),
                    },
                    Transform::from_xyz(fx, by, bz),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    // cone do feixe (o Light Engine pode esconder/
                    // substituir por volumetria propria)
                    p.spawn((
                        Mesh3d(meshes.add(Cone::new(radius, len).mesh().resolution(16))),
                        MeshMaterial3d(mat),
                        Transform::from_xyz(0.0, -len / 2.0 - 0.45, 0.0),
                    ));
                });
            // cabeca do moving head (entidade propria, ver BeamHead)
            commands
                .spawn((
                    BeamHead { idx: beam_idx },
                    Transform::from_xyz(fx, by, bz),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(k.cyl.clone()),
                        MeshMaterial3d(k.black_paint.clone()),
                        Transform::from_xyz(0.0, -0.22, 0.0).with_scale(Vec3::new(0.68, 0.66, 0.68)),
                    ));
                    p.spawn((
                        Mesh3d(k.sph.clone()),
                        MeshMaterial3d(k.black_paint.clone()),
                        Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::splat(0.58)),
                    ));
                    p.spawn((
                        Mesh3d(k.cyl.clone()),
                        MeshMaterial3d(lens_mat.clone()),
                        Transform::from_xyz(0.0, -0.57, 0.0).with_scale(Vec3::new(0.54, 0.07, 0.54)),
                    ));
                    for dx in [-0.40f32, 0.40] {
                        p.spawn((
                            Mesh3d(k.cyl.clone()),
                            MeshMaterial3d(k.alu_dark.clone()),
                            Transform::from_xyz(dx, 0.0, 0.0)
                                .with_rotation(Quat::from_rotation_z(PI / 2.0))
                                .with_scale(Vec3::new(0.24, 0.14, 0.24)),
                        ));
                    }
                });
            beam_idx += 1;
        }
    }
    // fixtures dos lasers do Light Engine (12, na viga frontal)
    for i in 0..12 {
        let x = -22.0 + i as f32 * (44.0 / 11.0);
        bx(&mut commands, &k, Vec3::new(x, 26.62, stage_z + 1.8), Vec3::new(0.58, 0.42, 0.72), &k.black_paint);
        cyl_at(&mut commands, &k, Vec3::new(x, 26.52, stage_z + 2.18), 0.10, 0.08, &lens_mat, Quat::from_rotation_x(PI / 2.0));
    }
    // fixtures dos spots quentes da cabine
    for sx in [-13.0f32, 13.0] {
        let pos = Vec3::new(sx, 25.6, stage_z + 2.2);
        let dir = (Vec3::new(0.0, 3.6, stage_z + 5.0) - pos).normalize();
        bar(&mut commands, &k, pos - dir * 0.45, pos + dir * 0.45, 0.30, &k.black_paint);
        cyl_at(&mut commands, &k, pos + dir * 0.48, 0.26, 0.07, &warm_bulb, Quat::from_rotation_arc(Vec3::Y, dir));
        bar(&mut commands, &k, pos + Vec3::new(0.0, 0.3, 0.0), Vec3::new(sx, 26.35, stage_z + 1.9), 0.04, &k.alu_dark);
    }

    // ================= BLINDERS =================
    // fileira na viga frontal: caixa com 4 lentes (bucket por
    // paridade do idx, que e como o Light Engine alterna no drop)
    for i in 0..15 {
        let lx = -24.5 + i as f32 * 3.5;
        let mat = k.blinder[i % 2].clone();
        commands.spawn((
            Mesh3d(k.bx.clone()),
            MeshMaterial3d(k.black_paint.clone()),
            BlinderMat { mat: mat.clone(), idx: i },
            Transform::from_xyz(lx, 25.92, stage_z + 2.62).with_scale(Vec3::new(0.95, 0.60, 0.42)),
        ));
        for (dx, dy) in [(-0.24f32, 0.15f32), (0.24, 0.15), (-0.24, -0.15), (0.24, -0.15)] {
            cyl_at(
                &mut commands, &k,
                Vec3::new(lx + dx, 25.92 + dy, stage_z + 2.86),
                0.13, 0.07, &mat,
                Quat::from_rotation_x(PI / 2.0),
            );
        }
        bar(&mut commands, &k, Vec3::new(lx, 26.22, stage_z + 2.5), Vec3::new(lx, 26.55, stage_z + 2.1), 0.04, &k.alu_dark);
    }
    // lampadas do arco do portal (entram no chase/blinder)
    for i in 0..17 {
        let a = PI * i as f32 / 16.0;
        let idx = 20 + i;
        let mat = k.blinder[idx % 2].clone();
        let pos = Vec3::new(a.cos() * 17.5, 14.5 + a.sin() * 17.5, stage_z - 2.55);
        commands.spawn((
            Mesh3d(k.bx.clone()),
            MeshMaterial3d(k.alu_dark.clone()),
            BlinderMat { mat: mat.clone(), idx },
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_z(a))
                .with_scale(Vec3::new(0.52, 0.52, 0.4)),
        ));
        ball(&mut commands, &k, pos + Vec3::new(0.0, 0.0, 0.28), 0.21, &mat);
    }

    // ---- bandeiras de festival nas laterais ----
    let flag_colors: [[f32; 3]; 5] = [
        [1.0, 0.35, 0.55],
        [0.15, 0.8, 1.0],
        [1.0, 0.75, 0.2],
        [0.55, 0.3, 1.0],
        [0.2, 1.0, 0.7],
    ];
    for i in 0..5 {
        for side in [-1.0f32, 1.0] {
            let px = side * (40.0 + i as f32 * 3.0);
            let pz = 16.0 - i as f32 * 11.0;
            bar(&mut commands, &k, Vec3::new(px, 0.0, pz), Vec3::new(px, 9.5, pz), 0.07, &k.alu);
            ball(&mut commands, &k, Vec3::new(px, 9.62, pz), 0.14, &k.gold);
            bx(&mut commands, &k, Vec3::new(px, 0.25, pz), Vec3::new(0.8, 0.5, 0.8), &k.black_paint);
            let ftex = images.add(flag_texture(i, flag_colors[i]));
            let fmat = materials.add(StandardMaterial {
                base_color_texture: Some(ftex.clone()),
                emissive_texture: Some(ftex),
                emissive: LinearRgba::new(0.42, 0.42, 0.42, 1.0),
                perceptual_roughness: 0.9,
                cull_mode: None,
                double_sided: true,
                ..default()
            });
            commands.spawn((
                Flag {
                    phase: i as f32 * 0.9 + if side > 0.0 { 2.0 } else { 0.0 },
                },
                Mesh3d(k.bx.clone()),
                MeshMaterial3d(fmat),
                Transform::from_xyz(px - side * 1.35, 8.6, pz).with_scale(Vec3::new(3.1, 1.9, 0.05)),
            ));
        }
    }

    // ---- cordoes de luz (festoon) com cabo em catenaria ----
    let bulb_mats: Vec<Handle<StandardMaterial>> = (0..8)
        .map(|_| {
            materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::new(2.6, 1.8, 0.7, 1.0),
                unlit: true,
                ..default()
            })
        })
        .collect();
    for side in [-1.0f32, 1.0] {
        for row in 0..3 {
            let z0 = 20.0 - row as f32 * 16.0;
            let x = side * 34.0;
            for pz in [z0, z0 - 16.0] {
                bar(&mut commands, &k, Vec3::new(x, 0.0, pz), Vec3::new(x, 6.5, pz), 0.06, &k.alu_dark);
                bx(&mut commands, &k, Vec3::new(x, 0.22, pz), Vec3::new(0.7, 0.44, 0.7), &k.black_paint);
            }
            // cabo do cordao
            let pts: Vec<Vec3> = (0..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    Vec3::new(x, 6.42 - (t * PI).sin() * 1.1, z0 - t * 16.0)
                })
                .collect();
            cable(&mut commands, &mut meshes, &k, &pts, 0.022);
            for i in 0..17 {
                let t = i as f32 / 16.0;
                let z = z0 - t * 16.0;
                let y = 6.4 - (t * PI).sin() * 1.1;
                let bucket = (i + row * 3 + if side > 0.0 { 4 } else { 0 }) % 8;
                let warm = bulb_mats[bucket].clone();
                cyl_at(&mut commands, &k, Vec3::new(x, y + 0.10, z), 0.045, 0.14, &k.rubber, Quat::IDENTITY);
                commands.spawn((
                    BulbMat {
                        mat: warm.clone(),
                        phase: bucket as f32 * 0.79,
                    },
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(warm),
                    Transform::from_xyz(x, y - 0.08, z).with_scale(Vec3::splat(0.27)),
                ));
            }
        }
    }

    // ---- roda-gigante ao fundo (landmark de festival) ----
    let wheel_center = Vec3::new(58.0, 17.0, -78.0);
    let rim_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(1.5, 0.6, 2.2, 1.0),
        unlit: true,
        ..default()
    });
    for side in [-1.0f32, 1.0] {
        bar(
            &mut commands, &k,
            Vec3::new(wheel_center.x + side * 7.5, 0.0, wheel_center.z),
            Vec3::new(wheel_center.x, wheel_center.y, wheel_center.z),
            0.32, &k.alu,
        );
        bar(
            &mut commands, &k,
            Vec3::new(wheel_center.x + side * 7.5, 0.0, wheel_center.z - 4.0),
            Vec3::new(wheel_center.x, wheel_center.y, wheel_center.z),
            0.22, &k.galv,
        );
        bx(&mut commands, &k, Vec3::new(wheel_center.x + side * 7.5, 0.4, wheel_center.z), Vec3::new(1.6, 0.8, 1.6), &k.black_paint);
    }
    bx(&mut commands, &k, wheel_center + Vec3::new(0.0, 0.0, -1.2), Vec3::new(2.2, 2.2, 1.6), &k.black_paint);
    commands
        .spawn((
            FerrisWheel,
            Transform::from_translation(wheel_center),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(meshes.add(Torus { minor_radius: 0.20, major_radius: 15.0 })),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh3d(meshes.add(Torus { minor_radius: 0.13, major_radius: 9.5 })),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default().with_scale(Vec3::splat(2.1)),
            ));
            let cabin_colors = [
                (2.2, 1.6, 0.5),
                (2.4, 0.6, 1.6),
                (0.5, 1.8, 2.4),
                (0.7, 2.2, 1.1),
            ];
            for i in 0..12 {
                let a = i as f32 / 12.0 * PI * 2.0;
                let (sx, sy) = (a.cos() * 15.0, a.sin() * 15.0);
                p.spawn((
                    Mesh3d(k.cyl.clone()),
                    MeshMaterial3d(k.alu.clone()),
                    Transform::from_xyz(sx / 2.0, sy / 2.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(a - PI / 2.0))
                        .with_scale(Vec3::new(0.16, 15.0, 0.16)),
                ));
                let (r, g, b) = cabin_colors[i % 4];
                let cabin_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.10, 0.10, 0.14),
                    emissive: LinearRgba::new(r, g, b, 1.0),
                    emissive_texture: Some(petal_tex.clone()),
                    unlit: true,
                    ..default()
                });
                // cabine com teto, janelas e pendural
                p.spawn((
                    Mesh3d(k.cyl.clone()),
                    MeshMaterial3d(k.alu_dark.clone()),
                    Transform::from_xyz(sx, sy - 0.55, 0.0).with_scale(Vec3::new(0.12, 1.1, 0.12)),
                ));
                p.spawn((
                    Mesh3d(k.bx.clone()),
                    MeshMaterial3d(cabin_mat),
                    Transform::from_xyz(sx, sy - 1.75, 0.0).with_scale(Vec3::new(1.8, 1.7, 1.8)),
                ));
                p.spawn((
                    Mesh3d(k.cone.clone()),
                    MeshMaterial3d(k.alu_dark.clone()),
                    Transform::from_xyz(sx, sy - 0.72, 0.0).with_scale(Vec3::new(2.6, 0.75, 2.6)),
                ));
                let a2 = a + PI / 12.0;
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(rim_mat.clone()),
                    Transform::from_xyz(a2.cos() * 15.0, a2.sin() * 15.0, 0.0).with_scale(Vec3::splat(0.8)),
                ));
            }
        });

    // ---- arvores em silhueta nas bordas ----
    let tree_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.008, 0.034, 0.028),
        metallic: 0.0,
        perceptual_roughness: 1.0,
        ..default()
    });
    let trunk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.035, 0.024, 0.018),
        metallic: 0.0,
        perceptual_roughness: 1.0,
        ..default()
    });
    for i in 0..26 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = side * (40.0 + (i as f32 * 7.3) % 48.0);
        let z = 26.0 - (i as f32 * 5.1) % 100.0;
        let h = 8.0 + (i as f32 * 1.7) % 7.0;
        cyl_at(&mut commands, &k, Vec3::new(x, h * 0.16, z), 0.26, h * 0.32, &trunk_mat, Quat::IDENTITY);
        for (j, (rr, yy)) in [(2.9f32, 0.52f32), (2.2, 0.72), (1.45, 0.90)].iter().enumerate() {
            let wobble = ((i * 3 + j) as f32 * 0.37).sin() * 0.35;
            commands.spawn((
                Mesh3d(k.cone.clone()),
                MeshMaterial3d(tree_mat.clone()),
                Transform::from_xyz(x + wobble, h * yy, z)
                    .with_scale(Vec3::new(rr * (h / 10.0) * 2.0, h * 0.42, rr * (h / 10.0) * 2.0)),
            ));
        }
        blob(&mut commands, &k, Vec3::new(x, 0.04, z), 5.5, 5.5);
    }
}

// ---------- animacao ----------
fn rotate_ferris(time: Res<Time>, mut q: Query<&mut Transform, With<FerrisWheel>>) {
    for mut tr in &mut q {
        tr.rotation = Quat::from_rotation_z(time.elapsed_secs() * 0.045);
    }
}

fn sway_flags(time: Res<Time>, mut q: Query<(&Flag, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (flag, mut tr) in &mut q {
        tr.rotation = Quat::from_euler(
            EulerRot::XYZ,
            (t * 1.4 + flag.phase).sin() * 0.10,
            (t * 0.9 + flag.phase).sin() * 0.35,
            0.0,
        );
    }
}

fn twinkle_bulbs(
    time: Res<Time>,
    q: Query<&BulbMat>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    let mut done: Vec<AssetId<StandardMaterial>> = Vec::with_capacity(8);
    for b in &q {
        if done.contains(&b.mat.id()) {
            continue;
        }
        done.push(b.mat.id());
        let k = 0.75 + 0.45 * (t * 2.2 + b.phase).sin();
        if let Some(mut m) = materials.get_mut(&b.mat) {
            m.emissive = LinearRgba::new(2.6 * k, 1.8 * k, 0.7 * k, 1.0);
        }
    }
}

fn bob_dj(time: Res<Time>, music: Res<Music>, mut q: Query<&mut Transform, With<DjFigure>>) {
    let t = time.elapsed_secs();
    for mut tr in &mut q {
        // pulo sincronizado com o beat; amplitude cresce com a energia
        // (base = topo do riser da cabine)
        let jump = (music.beat_phase * PI).sin() * (0.05 + 0.17 * music.overall);
        tr.translation.y = 2.80 + if music.playing { jump } else { 0.0 };
        tr.rotation = Quat::from_rotation_y((t * 0.8).sin() * 0.22);
    }
}

fn rotate_gears(time: Res<Time>, mut q: Query<(&GearDecor, &mut Transform)>) {
    for (gear, mut tr) in &mut q {
        tr.rotation = Quat::from_rotation_z(time.elapsed_secs() * 0.12 * gear.dir);
    }
}

/// Copia a rotacao de cada BeamPivot para a cabeca fisica do
/// fixture correspondente (mesmo idx), antes da propagacao de
/// transforms — sem atraso de frame visivel.
fn sync_beam_heads(
    pivots: Query<(&BeamPivot, &Transform), Without<BeamHead>>,
    mut heads: Query<(&BeamHead, &mut Transform), Without<BeamPivot>>,
) {
    let mut rotations = [Quat::IDENTITY; 26];
    for (pivot, tr) in &pivots {
        if pivot.idx < rotations.len() {
            rotations[pivot.idx] = tr.rotation;
        }
    }
    for (head, mut tr) in &mut heads {
        if head.idx < rotations.len() {
            tr.rotation = rotations[head.idx];
        }
    }
}
