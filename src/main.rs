//! Show3D / Festival Simulator — mainstage open air (estilo
//! Tomorrowland) ao entardecer/noite, em Bevy -> WebAssembly.
//!
//! Marco FIRST BEAT: a cena reage a musica de verdade via Festival
//! Bridge (ver src/music.rs e docs/ARQUITETURA.md). Sem Bridge, roda
//! em demo interno rotulado no HUD.

use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

mod crowd;
mod music;
use crowd::CrowdPlugin;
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
        .insert_resource(ClearColor(Color::srgb(0.012, 0.014, 0.05)))
        .add_plugins((MusicPlugin, CrowdPlugin))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                camera_drift,
                animate_beams,
                rotate_ferris,
                sway_flags,
                pulse_screen,
                pulse_leds,
                twinkle_bulbs,
                bob_dj,
                wash_react,
            ),
        )
        .run();
}

// ---------- marcadores ----------
#[derive(Component)]
struct BeamPivot {
    phase: f32,
    base_tilt: f32,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct FerrisWheel;

#[derive(Component)]
struct Flag {
    phase: f32,
}

#[derive(Component)]
struct ScreenMat(Handle<StandardMaterial>);

/// Painel LED (torres, asas, faixa da plataforma): pulsa so o brilho
/// do conteudo no beat. A geometria do palco NUNCA escala/mexe com a
/// musica (feedback do Gabriel: estrutura rigida, nada gelatinoso).
#[derive(Component)]
struct LedPulseMat {
    mat: Handle<StandardMaterial>,
    base: LinearRgba,
}

#[derive(Component)]
struct BulbMat {
    mat: Handle<StandardMaterial>,
    phase: f32,
}

#[derive(Component)]
struct DjFigure;

#[derive(Component)]
struct WashLight {
    base_intensity: f32,
}

// ---------- texturas geradas em codigo ----------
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

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        ((a[0] + (b[0] - a[0]) * t) * 255.0) as u8,
        ((a[1] + (b[1] - a[1]) * t) * 255.0) as u8,
        ((a[2] + (b[2] - a[2]) * t) * 255.0) as u8,
        255,
    ]
}

/// Ceu de noite de festival: azul-marinho profundo no topo, roxo no
/// meio e so um brilho magenta/laranja colado no horizonte, com
/// estrelas. ATENCAO: a textura aparece invertida verticalmente no
/// backdrop (confirmado na foto real da Fase 1), entao geramos a
/// imagem ja de cabeca para baixo: a primeira linha e o horizonte.
fn sky_texture() -> Image {
    make_image(512, 256, |x, y| {
        // t: 0 = horizonte (primeira linha), 1 = topo do ceu
        let t = y as f32 / 255.0;
        let mut c = if t < 0.10 {
            lerp3([0.98, 0.42, 0.16], [0.72, 0.16, 0.42], t / 0.10)
        } else if t < 0.30 {
            lerp3([0.72, 0.16, 0.42], [0.26, 0.10, 0.46], (t - 0.10) / 0.20)
        } else if t < 0.62 {
            lerp3([0.26, 0.10, 0.46], [0.05, 0.05, 0.22], (t - 0.30) / 0.32)
        } else {
            lerp3([0.05, 0.05, 0.22], [0.012, 0.016, 0.07], (t - 0.62) / 0.38)
        };
        // estrelas na parte alta do ceu (hash deterministico)
        if t > 0.38 {
            let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) % 100_000;
            if h > 99_860 {
                let b = 140 + (h % 115) as u8;
                c = [b, b, 255, 255];
            } else if h > 99_700 {
                c = [70, 75, 120, 255];
            }
        }
        c
    })
}

/// Telao LED: por-do-sol synthwave com grade neon.
fn screen_texture() -> Image {
    let (w, h) = (512u32, 256u32);
    make_image(w, h, |x, y| {
        let u = x as f32 / w as f32;
        let v = 1.0 - y as f32 / h as f32; // textura inverte: 0 = topo da tela
        // fundo: roxo escuro -> magenta
        let mut c = if v < 0.62 {
            lerp3([0.10, 0.0, 0.30], [0.85, 0.10, 0.55], v / 0.62)
        } else {
            lerp3([0.05, 0.0, 0.18], [0.02, 0.0, 0.10], (v - 0.62) / 0.38)
        };
        // sol
        let (cx, cy, r) = (0.5f32, 0.60f32, 0.30f32);
        let d = ((u - cx) * 2.0).powi(2) + (v - cy).powi(2);
        if d < r * r {
            let slit = v > 0.62 && ((v * 40.0) as i32 % 4 == 0);
            if !slit {
                c = lerp3([1.0, 0.85, 0.25], [1.0, 0.30, 0.45], (v / 0.9).clamp(0.0, 1.0));
            }
        }
        // grade neon no terco inferior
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

/// Bandeira de festival com desenho (listras / sol / chevron / estrela),
/// gerada por indice de cor. Desenhos simetricos: a inversao vertical
/// da textura nao importa aqui.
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
                // listras horizontais claras
                if (v * 5.0).fract() < 0.28 {
                    c = lerp3(light, light, 0.0);
                }
            }
            1 => {
                // sol central
                let d = ((u - 0.5) * 1.6).powi(2) + (v - 0.5).powi(2);
                if d < 0.055 {
                    c = [255, 240, 200, 255];
                } else if d < 0.10 {
                    c = lerp3(light, light, 0.0);
                }
            }
            2 => {
                // chevrons
                let ch = ((u * 3.0) + (v - 0.5).abs() * 2.2).fract();
                if ch < 0.30 {
                    c = lerp3(light, light, 0.0);
                }
            }
            _ => {
                // losango central
                if (u - 0.5).abs() * 1.6 + (v - 0.5).abs() < 0.30 {
                    c = [255, 255, 255, 255];
                }
            }
        }
        c
    })
}

/// Letreiro do topo: texto FESTIVAL em fonte bitmap 5x7 desenhada em
/// codigo (sem asset externo). Gerado invertido, como o ceu.
fn sign_texture() -> Image {
    // glifos 5x7, linhas de cima para baixo, '#' = aceso
    fn glyph(ch: char) -> [&'static str; 7] {
        match ch {
            'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
            'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
            'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
            'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
            'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
            'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
            'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
            'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
            _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
        }
    }
    let word = "FESTIVAL";
    let (w, h) = (512u32, 64u32);
    let scale = 7u32;
    let text_w = word.len() as u32 * 6 * scale;
    let x0 = (w - text_w) / 2;
    let y0 = (h - 7 * scale) / 2;
    make_image(w, h, |x, y| {
        // inverte na vertical (textura aparece de cabeca para baixo)
        let yy = h - 1 - y;
        let mut c = [26, 8, 44, 255];
        if x >= x0 && yy >= y0 {
            let gx = (x - x0) / scale;
            let gy = (yy - y0) / scale;
            let idx = (gx / 6) as usize;
            if idx < word.len() && gy < 7 {
                let ch = word.as_bytes()[idx] as char;
                let col = (gx % 6) as usize;
                if col < 5 && glyph(ch)[gy as usize].as_bytes()[col] == b'#' {
                    c = [255, 214, 90, 255];
                }
            }
        }
        c
    })
}

/// Pista: indigo quase preto com grade neon bem discreta (o reflexo
/// claro da Fase 1 vinha do material espelhado, nao da textura).
fn floor_texture() -> Image {
    make_image(256, 256, |x, y| {
        let cell = 16u32;
        let line = x % cell == 0 || y % cell == 0;
        // ruido leve de terra/grama pisada
        let n = ((x.wrapping_mul(2_654_435_761) ^ y.wrapping_mul(40_503)) % 14) as u8;
        if line {
            [38, 60, 110, 255]
        } else {
            [16 + n / 2, 15 + n / 3, 34 + n, 255]
        }
    })
}

/// Painel LED lateral: gradiente magenta -> roxo -> ciano com faixas.
fn wing_texture() -> Image {
    make_image(128, 256, |x, y| {
        let v = y as f32 / 255.0;
        let mut c = if v < 0.5 {
            lerp3([0.95, 0.15, 0.65], [0.45, 0.15, 0.95], v / 0.5)
        } else {
            lerp3([0.45, 0.15, 0.95], [0.05, 0.65, 0.95], (v - 0.5) / 0.5)
        };
        if (v * 18.0).fract() < 0.16 || x % 32 == 0 {
            c = [12, 6, 30, 255];
        }
        c
    })
}

// ---------- cena ----------
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    // ---- camera (publico olhando o palco) ----
    commands.spawn((
        Camera3d::default(),
        bevy::camera::Hdr,
        Projection::Perspective(PerspectiveProjection {
            fov: 55.0_f32.to_radians(),
            ..default()
        }),
        Tonemapping::AgX,
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.045, 0.035, 0.13),
            falloff: FogFalloff::Linear {
                start: 60.0,
                end: 210.0,
            },
            ..default()
        },
        Transform::from_xyz(0.0, 5.4, 25.0).looking_at(Vec3::new(0.0, 9.2, -30.0), Vec3::Y),
    ));

    // ---- luzes base ----
    // luar azulado fraco (unica direcional: WebGL2 so aceita 1)
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.40, 0.52, 1.0),
            illuminance: 620.0,
            ..default()
        },
        Transform::from_xyz(-40.0, 60.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // wash colorido do palco sobre a pista e a multidao (intensidade
    // moderada: na Fase 1 ele transformava o chao numa laje espelhada)
    for (x, color) in [
        (-14.0, Color::srgb(1.0, 0.15, 0.65)),
        (0.0, Color::srgb(0.55, 0.25, 1.0)),
        (14.0, Color::srgb(0.10, 0.75, 1.0)),
    ] {
        commands.spawn((
            PointLight {
                color,
                intensity: 320_000.0,
                range: 78.0,
                ..default()
            },
            WashLight {
                base_intensity: 320_000.0,
            },
            Transform::from_xyz(x, 16.0, -23.0),
        ));
    }

    // ---- materiais reutilizaveis ----
    let dark_metal = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.05, 0.09),
        perceptual_roughness: 0.6,
        metallic: 0.6,
        ..default()
    });
    let truss_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.16, 0.22),
        perceptual_roughness: 0.45,
        metallic: 0.8,
        ..default()
    });
    let grass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.008, 0.032, 0.020),
        perceptual_roughness: 1.0,
        ..default()
    });
    let floor_tex = images.add(floor_texture());
    let dancefloor = materials.add(StandardMaterial {
        base_color_texture: Some(floor_tex.clone()),
        emissive_texture: Some(floor_tex),
        emissive: LinearRgba::new(0.30, 0.30, 0.42, 1.0),
        perceptual_roughness: 0.92,
        metallic: 0.0,
        ..default()
    });

    // ---- ceu (backdrop gigante com gradiente) ----
    let sky_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(sky_texture())),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(580.0, 210.0, 1.0))),
        MeshMaterial3d(sky_mat),
        Transform::from_xyz(0.0, 66.0, -178.0),
    ));

    // ---- chao ----
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(360.0, 0.1, 360.0))),
        MeshMaterial3d(grass),
        Transform::from_xyz(0.0, -0.05, -20.0),
    ));
    // pista em frente ao palco (sob a multidao)
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(54.0, 0.06, 48.0))),
        MeshMaterial3d(dancefloor),
        Transform::from_xyz(0.0, 0.03, 0.0),
    ));

    // ================= MAINSTAGE (z = -30) =================
    let stage_z = -30.0;
    // plataforma
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(38.0, 2.0, 13.0))),
        MeshMaterial3d(dark_metal.clone()),
        Transform::from_xyz(0.0, 1.0, stage_z),
    ));
    // faixa de LED na borda da plataforma
    let edge_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.0, 0.9, 1.0),
        emissive: LinearRgba::new(0.0, 2.2, 2.8, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(38.0, 0.18, 0.18))),
        MeshMaterial3d(edge_mat.clone()),
        LedPulseMat {
            mat: edge_mat,
            base: LinearRgba::new(0.0, 2.2, 2.8, 1.0),
        },
        Transform::from_xyz(0.0, 2.05, stage_z + 6.5),
    ));

    // torres laterais (truss) + paineis LED verticais
    for side in [-1.0f32, 1.0] {
        let tx = side * 17.5;
        for dx in [-0.9, 0.9] {
            for dz in [-0.9, 0.9] {
                commands.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.14, 19.0).mesh().resolution(12))),
                    MeshMaterial3d(truss_mat.clone()),
                    Transform::from_xyz(tx + dx, 9.5, stage_z + dz),
                ));
            }
        }
        for i in 0..6 {
            let y = 1.6 + i as f32 * 3.1;
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(2.1, 0.16, 2.1))),
                MeshMaterial3d(truss_mat.clone()),
                Transform::from_xyz(tx, y, stage_z),
            ));
        }
        // painel LED vertical na torre
        let panel_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.15, 0.75),
            emissive: LinearRgba::new(2.4, 0.25, 1.9, 1.0),
            unlit: true,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.5, 15.0, 0.25))),
            MeshMaterial3d(panel_mat.clone()),
            LedPulseMat {
                mat: panel_mat,
                base: LinearRgba::new(2.4, 0.25, 1.9, 1.0),
            },
            Transform::from_xyz(tx, 9.0, stage_z + 1.15),
        ));
        // caixa de som (line array) pendurada
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.6, 6.5, 1.8))),
            MeshMaterial3d(dark_metal.clone()),
            Transform::from_xyz(side * 21.5, 11.0, stage_z + 2.0),
        ));
    }

    // viga superior (truss do teto) + telhado leve
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(38.0, 1.1, 2.2))),
        MeshMaterial3d(truss_mat.clone()),
        Transform::from_xyz(0.0, 18.6, stage_z),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(40.0, 0.35, 9.0))),
        MeshMaterial3d(dark_metal.clone()),
        Transform::from_xyz(0.0, 19.6, stage_z - 1.0)
            .with_rotation(Quat::from_rotation_x(0.10)),
    ));
    // letreiro luminoso no topo, com texto desenhado em codigo
    let sign_tex = images.add(sign_texture());
    let sign_mat = materials.add(StandardMaterial {
        base_color_texture: Some(sign_tex.clone()),
        emissive_texture: Some(sign_tex),
        emissive: LinearRgba::new(2.6, 2.2, 1.4, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(15.0, 1.9, 0.3))),
        MeshMaterial3d(sign_mat),
        Transform::from_xyz(0.0, 20.9, stage_z + 1.2),
    ));
    // fileira de luzes brancas/rosa no truss superior
    for i in 0..11 {
        let lx = -16.0 + i as f32 * 3.2;
        let (r, g, b) = if i % 2 == 0 {
            (2.6, 2.4, 2.2)
        } else {
            (2.8, 0.7, 1.8)
        };
        let lamp = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 1.0, 1.0),
            emissive: LinearRgba::new(r, g, b, 1.0),
            unlit: true,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.30).mesh().uv(14, 10))),
            MeshMaterial3d(lamp),
            Transform::from_xyz(lx, 17.75, stage_z + 1.35),
        ));
    }
    // asas LED laterais anguladas (palco mais largo e monumental)
    let wing_tex = images.add(wing_texture());
    for side in [-1.0f32, 1.0] {
        let wing_mat = materials.add(StandardMaterial {
            base_color_texture: Some(wing_tex.clone()),
            emissive_texture: Some(wing_tex.clone()),
            emissive: LinearRgba::new(1.5, 1.5, 1.5, 1.0),
            unlit: true,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(7.5, 14.5, 0.35))),
            MeshMaterial3d(wing_mat.clone()),
            LedPulseMat {
                mat: wing_mat,
                base: LinearRgba::new(1.5, 1.5, 1.5, 1.0),
            },
            Transform::from_xyz(side * 23.5, 9.2, stage_z + 1.6)
                .with_rotation(Quat::from_rotation_y(side * -0.42)),
        ));
    }

    // ---- telao LED central ----
    let screen_mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(screen_texture())),
        emissive_texture: None,
        emissive: LinearRgba::new(1.6, 1.6, 1.6, 1.0),
        unlit: true,
        ..default()
    });
    // moldura
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(21.6, 10.6, 0.5))),
        MeshMaterial3d(dark_metal.clone()),
        Transform::from_xyz(0.0, 9.6, stage_z - 1.6),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(20.8, 9.8, 0.3))),
        MeshMaterial3d(screen_mat.clone()),
        ScreenMat(screen_mat),
        Transform::from_xyz(0.0, 9.6, stage_z - 1.25),
    ));

    // ---- cabine do DJ + figura do DJ ----
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(5.2, 1.25, 1.6))),
        MeshMaterial3d(dark_metal.clone()),
        Transform::from_xyz(0.0, 2.65, stage_z + 4.6),
    ));
    let booth_front = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.1, 0.9),
        emissive: LinearRgba::new(0.9, 0.2, 2.6, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(5.2, 1.05, 0.12))),
        MeshMaterial3d(booth_front),
        Transform::from_xyz(0.0, 2.65, stage_z + 5.45),
    ));
    // decks sobre a cabine
    for dx in [-1.35, 1.35] {
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.55, 0.12).mesh().resolution(12))),
            MeshMaterial3d(truss_mat.clone()),
            Transform::from_xyz(dx, 3.36, stage_z + 4.6),
        ));
    }
    // DJ (silhueta estilizada, balanca no ritmo depois)
    let dj_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.14),
        perceptual_roughness: 0.8,
        ..default()
    });
    let dj_glow = materials.add(StandardMaterial {
        base_color: Color::srgb(0.0, 0.9, 1.0),
        emissive: LinearRgba::new(0.0, 1.8, 2.4, 1.0),
        unlit: true,
        ..default()
    });
    commands
        .spawn((
            DjFigure,
            Transform::from_xyz(0.0, 2.0, stage_z + 3.4),
            Visibility::default(),
        ))
        .with_children(|p| {
            // tronco
            p.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.42, 1.15).mesh().resolution(12))),
                MeshMaterial3d(dj_mat.clone()),
                Transform::from_xyz(0.0, 1.15, 0.0),
            ));
            // cabeca
            p.spawn((
                Mesh3d(meshes.add(Sphere::new(0.34).mesh().uv(14, 10))),
                MeshMaterial3d(dj_mat.clone()),
                Transform::from_xyz(0.0, 2.05, 0.0),
            ));
            // fone luminoso (arco)
            p.spawn((
                Mesh3d(meshes.add(Torus {
                    minor_radius: 0.05,
                    major_radius: 0.38,
                })),
                MeshMaterial3d(dj_glow.clone()),
                Transform::from_xyz(0.0, 2.12, 0.0),
            ));
            // bracos erguidos
            for side in [-1.0f32, 1.0] {
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.13, 1.05).mesh().resolution(12))),
                    MeshMaterial3d(dj_mat.clone()),
                    Transform::from_xyz(side * 0.62, 1.95, 0.0)
                        .with_rotation(Quat::from_rotation_z(side * -0.65)),
                ));
            }
        });

    // ---- feixes de luz (moving heads) ----
    let beam_colors = [
        (1.0, 0.2, 0.8),
        (0.2, 0.8, 1.0),
        (0.6, 0.3, 1.0),
        (1.0, 0.6, 0.15),
        (0.2, 1.0, 0.75),
        (1.0, 0.25, 0.45),
    ];
    for (i, (r, g, b)) in beam_colors.iter().enumerate() {
        let fx = -15.0 + i as f32 * 6.0;
        // fixture
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.42).mesh().uv(14, 10))),
            MeshMaterial3d(dark_metal.clone()),
            Transform::from_xyz(fx, 17.9, stage_z + 1.2),
        ));
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(*r, *g, *b, 0.16),
            emissive: LinearRgba::new(r * 1.6, g * 1.6, b * 1.6, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        });
        let len = 46.0;
        commands
            .spawn((
                BeamPivot {
                    phase: i as f32 * 1.05,
                    base_tilt: 0.55,
                    mat: mat.clone(),
                },
                Transform::from_xyz(fx, 17.9, stage_z + 1.2),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cone::new(3.4, len).mesh().resolution(20))),
                    MeshMaterial3d(mat),
                    // ponta do cone no pivot (fixture), abrindo para baixo
                    Transform::from_xyz(0.0, -len / 2.0, 0.0),
                ));
            });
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
            let px = side * (26.0 + i as f32 * 2.5);
            let pz = 16.0 - i as f32 * 11.0;
            commands.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.09, 9.5).mesh().resolution(12))),
                MeshMaterial3d(truss_mat.clone()),
                Transform::from_xyz(px, 4.75, pz),
            ));
            let ftex = images.add(flag_texture(i, flag_colors[i]));
            let fmat = materials.add(StandardMaterial {
                base_color_texture: Some(ftex.clone()),
                emissive_texture: Some(ftex),
                emissive: LinearRgba::new(0.42, 0.42, 0.42, 1.0),
                cull_mode: None,
                ..default()
            });
            commands.spawn((
                Flag {
                    phase: i as f32 * 0.9 + if side > 0.0 { 2.0 } else { 0.0 },
                },
                Mesh3d(meshes.add(Cuboid::new(3.1, 1.9, 0.05))),
                MeshMaterial3d(fmat),
                Transform::from_xyz(px - side * 1.35, 8.6, pz),
            ));
        }
    }

    // ---- cordoes de luz (festoon) nas laterais da pista ----
    // 8 materiais compartilhados (baldes de fase), nao um por lampada:
    // atualizar 102 materiais/frame custava upload de uniform a toa.
    let bulb_mesh = meshes.add(Sphere::new(0.14).mesh().uv(10, 8));
    let bulb_mats: Vec<Handle<StandardMaterial>> = (0..8)
        .map(|_| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.8, 0.45),
                emissive: LinearRgba::new(2.6, 1.8, 0.7, 1.0),
                unlit: true,
                ..default()
            })
        })
        .collect();
    for side in [-1.0f32, 1.0] {
        for row in 0..3 {
            let z0 = 20.0 - row as f32 * 16.0;
            let x = side * 24.0;
            // postes
            for pz in [z0, z0 - 16.0] {
                commands.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.08, 6.5).mesh().resolution(12))),
                    MeshMaterial3d(truss_mat.clone()),
                    Transform::from_xyz(x, 3.25, pz),
                ));
            }
            // lampadas em catenaria simples
            for i in 0..17 {
                let t = i as f32 / 16.0;
                let z = z0 - t * 16.0;
                let y = 6.4 - (t * PI).sin() * 1.1;
                let bucket = (i + row * 3 + if side > 0.0 { 4 } else { 0 }) % 8;
                let warm = bulb_mats[bucket].clone();
                commands.spawn((
                    BulbMat {
                        mat: warm.clone(),
                        phase: bucket as f32 * 0.79,
                    },
                    Mesh3d(bulb_mesh.clone()),
                    MeshMaterial3d(warm),
                    Transform::from_xyz(x, y, z),
                ));
            }
        }
    }

    // ---- roda-gigante ao fundo (landmark de festival) ----
    let wheel_center = Vec3::new(58.0, 17.0, -78.0);
    let rim_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.9, 0.5, 1.0),
        emissive: LinearRgba::new(1.5, 0.6, 2.2, 1.0),
        unlit: true,
        ..default()
    });
    // pernas de apoio
    for side in [-1.0f32, 1.0] {
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.35, 19.0).mesh().resolution(12))),
            MeshMaterial3d(truss_mat.clone()),
            Transform::from_xyz(wheel_center.x + side * 5.5, 8.5, wheel_center.z)
                .with_rotation(Quat::from_rotation_z(side * 0.30)),
        ));
    }
    commands
        .spawn((
            FerrisWheel,
            Transform::from_translation(wheel_center),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(meshes.add(Torus {
                    minor_radius: 0.22,
                    major_radius: 15.0,
                })),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default(),
            ));
            // anel interno + cubo
            p.spawn((
                Mesh3d(meshes.add(Torus {
                    minor_radius: 0.14,
                    major_radius: 9.5,
                })),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default(),
            ));
            p.spawn((
                Mesh3d(meshes.add(Sphere::new(1.1).mesh().uv(14, 10))),
                MeshMaterial3d(rim_mat.clone()),
                Transform::default(),
            ));
            // raios + cabines coloridas alternadas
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
                    Mesh3d(meshes.add(Cylinder::new(0.09, 15.0).mesh().resolution(12))),
                    MeshMaterial3d(truss_mat.clone()),
                    Transform::from_xyz(sx / 2.0, sy / 2.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(a - PI / 2.0)),
                ));
                let (r, g, b) = cabin_colors[i % 4];
                let cabin_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.9, 0.7),
                    emissive: LinearRgba::new(r, g, b, 1.0),
                    unlit: true,
                    ..default()
                });
                p.spawn((
                    Mesh3d(meshes.add(Cuboid::new(1.8, 1.8, 1.8))),
                    MeshMaterial3d(cabin_mat),
                    Transform::from_xyz(sx, sy - 1.3, 0.0),
                ));
                // lampada no aro entre cabines
                let a2 = a + PI / 12.0;
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.42).mesh().uv(14, 10))),
                    MeshMaterial3d(rim_mat.clone()),
                    Transform::from_xyz(a2.cos() * 15.0, a2.sin() * 15.0, 0.0),
                ));
            }
        });

    // ---- arvores em silhueta nas bordas (tronco + copas empilhadas) ----
    let tree_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.006, 0.028, 0.024),
        perceptual_roughness: 1.0,
        ..default()
    });
    let trunk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.02, 0.015),
        perceptual_roughness: 1.0,
        ..default()
    });
    for i in 0..26 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = side * (40.0 + (i as f32 * 7.3) % 48.0);
        let z = 26.0 - (i as f32 * 5.1) % 100.0;
        let h = 8.0 + (i as f32 * 1.7) % 7.0;
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.28, h * 0.32).mesh().resolution(8))),
            MeshMaterial3d(trunk_mat.clone()),
            Transform::from_xyz(x, h * 0.16, z),
        ));
        for (k, (rr, yy)) in [(2.9, 0.52), (2.2, 0.72), (1.45, 0.90)].iter().enumerate() {
            let wobble = ((i * 3 + k) as f32 * 0.37).sin() * 0.35;
            commands.spawn((
                Mesh3d(meshes.add(Cone::new(rr * (h / 10.0), h * 0.42).mesh().resolution(10))),
                MeshMaterial3d(tree_mat.clone()),
                Transform::from_xyz(x + wobble, h * yy, z),
            ));
        }
    }
}

// ---------- animacao ----------
fn camera_drift(time: Res<Time>, mut q: Query<&mut Transform, With<Camera3d>>) {
    // Deriva cinematografica lenta e continua. NADA de aproximar no
    // beat/energia: camera respirando = efeito gelatinoso (feedback
    // do Gabriel). A reacao a musica fica no conteudo LED e na pista.
    let t = time.elapsed_secs();
    for mut tr in &mut q {
        let x = (t * 0.055).sin() * 5.5;
        let y = 5.4 + (t * 0.037).sin() * 1.1;
        let z = 25.0 + (t * 0.021).sin() * 2.2;
        tr.translation = Vec3::new(x, y, z);
        tr.look_at(Vec3::new(x * 0.25, 9.2, -30.0), Vec3::Y);
    }
}

fn animate_beams(
    time: Res<Time>,
    music: Res<Music>,
    mut q: Query<(&BeamPivot, &mut Transform)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut smooth_overall: Local<f32>,
) {
    let t = time.elapsed_secs();
    *smooth_overall += (music.overall - *smooth_overall) * (time.delta_secs() * 2.5).min(1.0);
    let overall = *smooth_overall;
    for (beam, mut tr) in &mut q {
        let sway_z = (t * 0.45 + beam.phase).sin() * 0.38;
        let sway_x = beam.base_tilt + (t * 0.32 + beam.phase * 1.7).sin() * 0.16;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, sway_x, 0.0, sway_z);
        // ciclo de cor lento (hue rotation manual)
        let hue = (t * 0.03 + beam.phase * 0.16).fract();
        let c = Color::hsl(hue * 360.0, 0.95, 0.60);
        if let Some(mut m) = materials.get_mut(&beam.mat) {
            let lin = c.to_linear();
            // intensidade dos feixes segue a energia + pulso do beat
            let k = 0.45 + 1.75 * overall + 0.35 * music.pulse();
            let alpha = 0.06 + 0.15 * overall + 0.025 * music.pulse();
            m.base_color = Color::srgba(lin.red, lin.green, lin.blue, alpha);
            m.emissive = LinearRgba::new(lin.red * k, lin.green * k, lin.blue * k, 1.0);
        }
    }
}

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

fn pulse_screen(
    music: Res<Music>,
    q: Query<&ScreenMat>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // pulso no beat real (Bridge) ou no demo interno
    let k = if music.playing {
        1.38 + music.pulse() * (0.22 + 0.38 * music.overall)
            + if music.drop { 0.35 } else { 0.0 }
    } else {
        1.05
    };
    for s in &q {
        if let Some(mut m) = materials.get_mut(&s.0) {
            m.emissive = LinearRgba::new(k, k, k, 1.0);
        }
    }
}

fn pulse_leds(
    music: Res<Music>,
    q: Query<&LedPulseMat>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let k = if music.playing {
        0.82 + music.pulse() * (0.30 + 0.45 * music.overall)
            + if music.drop { 0.30 } else { 0.0 }
    } else {
        0.72
    };
    for led in &q {
        if let Some(mut m) = materials.get_mut(&led.mat) {
            m.emissive = LinearRgba::new(
                led.base.red * k,
                led.base.green * k,
                led.base.blue * k,
                1.0,
            );
        }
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
        let jump = (music.beat_phase * PI).sin() * (0.05 + 0.17 * music.overall);
        tr.translation.y = 2.0 + if music.playing { jump } else { 0.0 };
        tr.rotation = Quat::from_rotation_y((t * 0.8).sin() * 0.22);
    }
}

fn wash_react(
    time: Res<Time>,
    music: Res<Music>,
    mut q: Query<(&WashLight, &mut PointLight)>,
    mut smooth_overall: Local<f32>,
) {
    *smooth_overall += (music.overall - *smooth_overall) * (time.delta_secs() * 2.5).min(1.0);
    for (wash, mut light) in &mut q {
        light.intensity = wash.base_intensity * (0.30 + 1.15 * *smooth_overall);
    }
}
