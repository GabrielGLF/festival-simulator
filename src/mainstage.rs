
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;
use crate::meshkit;
use crate::music::Music;
use crate::{BlinderMat, LedPulseMat};
pub struct MainstagePlugin;
impl Plugin for MainstagePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_mainstage)
            .add_systems(Update, animate_celestial);
    }
}
#[derive(Component)]
struct OrbitalSpin {
    speed: f32,
    axis: Vec3,
    base_scale: Vec3,
    pulse: f32,
    phase: f32,
}
impl OrbitalSpin {
    fn new(speed: f32, axis: Vec3) -> Self {
        Self { speed, axis, base_scale: Vec3::ONE, pulse: 0.0, phase: 0.0 }
    }
    fn pulsing(speed: f32, axis: Vec3, pulse: f32, phase: f32) -> Self {
        Self { speed, axis, base_scale: Vec3::ONE, pulse, phase }
    }
}
#[derive(Component)]
struct ArcComet {
    radius: f32,
    z: f32,
    phase: f32,
    speed: f32,
}
#[derive(Component)]
struct CometSculpture {
    base: Vec3,
    side: f32,
    phase: f32,
}
fn hash(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn nebula_texture(seed: u32) -> Image {
    let (w, h) = (256u32, 256u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut n = 0.0f32;
            for (freq, amp) in [(4.0f32, 0.55f32), (9.0, 0.30), (19.0, 0.15)] {
                let gx = (u * freq + seed as f32 * 0.37).fract();
                let gy = (v * freq).fract();
                let ix = (u * freq) as u32 + seed * 17;
                let iy = (v * freq) as u32;
                let a = hash(ix, iy);
                let b = hash(ix + 1, iy);
                let c = hash(ix, iy + 1);
                let d = hash(ix + 1, iy + 1);
                let sx = gx * gx * (3.0 - 2.0 * gx);
                let sy = gy * gy * (3.0 - 2.0 * gy);
                n += amp * (a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy);
            }
            let band = (-((v - 0.28 - 0.45 * u).abs()) * 5.5).exp();
            let core = (-(((u - 0.62).powi(2) + (v - 0.42).powi(2)) * 14.0)).exp();
            let star = if hash(x + seed * 131, y) > 0.9975 { 1.0 } else { 0.0 };
            let k = (n * 0.75 + band * 0.55 + core * 0.8).clamp(0.0, 1.25);
            let r = (0.18 + 0.85 * k + star) * 255.0;
            let g = (0.08 + 0.42 * k * k + star) * 255.0;
            let b = (0.34 + 1.05 * k + star) * 255.0;
            data.extend_from_slice(&[
                r.min(255.0) as u8,
                g.min(255.0) as u8,
                b.min(255.0) as u8,
                255,
            ]);
        }
    }
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
struct Kit {
    bx: Handle<Mesh>,
    cyl: Handle<Mesh>,
    sph: Handle<Mesh>,
    cone: Handle<Mesh>,
    dark: Handle<StandardMaterial>,
    scenography: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
    brass: Handle<StandardMaterial>,
    alu: Handle<StandardMaterial>,
    warm: Handle<StandardMaterial>,
    led: Vec<(f32, Handle<StandardMaterial>)>,
}
impl Kit {
    fn led_mat(&self, order: f32) -> Handle<StandardMaterial> {
        self.led
            .iter()
            .min_by(|a, b| (a.0 - order).abs().partial_cmp(&(b.0 - order).abs()).unwrap())
            .unwrap()
            .1
            .clone()
    }
}
#[derive(Default)]
struct Batch {
    groups: Vec<(Handle<StandardMaterial>, Vec<(Handle<Mesh>, Transform)>)>,
    parts: usize,
}
impl Batch {
    fn push(&mut self, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, tr: Transform) {
        self.parts += 1;
        match self.groups.iter_mut().find(|(m, _)| m.id() == mat.id()) {
            Some((_, parts)) => parts.push((mesh.clone(), tr)),
            None => self.groups.push((mat.clone(), vec![(mesh.clone(), tr)])),
        }
    }
    fn flush(self, commands: &mut Commands, meshes: &mut Assets<Mesh>) {
        info!(
            "Fase 20 mainstage: {} primitivas estáticas -> {} entidades fundidas",
            self.parts,
            self.groups.len()
        );
        for (mat, parts) in self.groups {
            let merged = {
                let refs: Vec<(&Mesh, Transform)> = parts
                    .iter()
                    .filter_map(|(h, tr)| meshes.get(h).map(|m| (m, *tr)))
                    .collect();
                meshkit::merge_transformed(&refs)
            };
            commands.spawn((
                Mesh3d(meshes.add(merged)),
                MeshMaterial3d(mat),
                Transform::IDENTITY,
            ));
        }
    }
}
fn bx(b: &mut Batch, k: &Kit, pos: Vec3, size: Vec3, mat: &Handle<StandardMaterial>) {
    b.push(
        &k.bx,
        mat,
        Transform::from_translation(pos).with_scale(size),
    );
}
fn bxr(b: &mut Batch, k: &Kit, pos: Vec3, size: Vec3, mat: &Handle<StandardMaterial>, rot: Quat) {
    b.push(
        &k.bx,
        mat,
        Transform::from_translation(pos).with_rotation(rot).with_scale(size),
    );
}
fn bar(b: &mut Batch, k: &Kit, a: Vec3, b_pos: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
    let dir = b_pos - a;
    let len = dir.length();
    b.push(
        &k.cyl,
        mat,
        Transform::from_translation((a + b_pos) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
            .with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
    );
}
fn ball(b: &mut Batch, k: &Kit, pos: Vec3, r: f32, mat: &Handle<StandardMaterial>) {
    b.push(
        &k.sph,
        mat,
        Transform::from_translation(pos).with_scale(Vec3::splat(r * 2.0)),
    );
}
fn led_bar(c: &mut Commands, k: &Kit, a: Vec3, b: Vec3, r: f32, order: f32) {
    let dir = b - a;
    let len = dir.length();
    let mat = k.led_mat(order);
    c.spawn((
        Mesh3d(k.cyl.clone()),
        MeshMaterial3d(mat.clone()),
        LedPulseMat { mat, base: LinearRgba::WHITE, order, kind: 0 },
        Transform::from_translation((a + b) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
            .with_scale(Vec3::new(r * 2.0, len, r * 2.0)),
    ));
}
fn led_bx(c: &mut Commands, k: &Kit, pos: Vec3, size: Vec3, order: f32, rot: Quat) {
    let mat = k.led_mat(order);
    c.spawn((
        Mesh3d(k.bx.clone()),
        MeshMaterial3d(mat.clone()),
        LedPulseMat { mat, base: LinearRgba::WHITE, order, kind: 0 },
        Transform::from_translation(pos).with_rotation(rot).with_scale(size),
    ));
}
fn torus_mesh(
    cache: &mut Vec<((u32, u32), Handle<Mesh>)>,
    meshes: &mut Assets<Mesh>,
    minor: f32,
    major: f32,
) -> Handle<Mesh> {
    let key = (minor.to_bits(), major.to_bits());
    if let Some((_, h)) = cache.iter().find(|(k, _)| *k == key) {
        return h.clone();
    }
    let h = meshes.add(Torus { minor_radius: minor, major_radius: major });
    cache.push((key, h.clone()));
    h
}
fn led_torus(
    c: &mut Commands,
    cache: &mut Vec<((u32, u32), Handle<Mesh>)>,
    meshes: &mut Assets<Mesh>,
    k: &Kit,
    pos: Vec3,
    radius: f32,
    tube: f32,
    order: f32,
    rot: Quat,
    scale: Vec3,
) {
    let mat = k.led_mat(order);
    c.spawn((
        Mesh3d(torus_mesh(cache, meshes, tube, radius)),
        MeshMaterial3d(mat.clone()),
        LedPulseMat { mat, base: LinearRgba::WHITE, order, kind: 0 },
        Transform::from_translation(pos).with_rotation(rot).with_scale(scale),
    ));
}
fn torus(
    b: &mut Batch,
    cache: &mut Vec<((u32, u32), Handle<Mesh>)>,
    meshes: &mut Assets<Mesh>,
    pos: Vec3,
    radius: f32,
    tube: f32,
    mat: &Handle<StandardMaterial>,
    rot: Quat,
    scale: Vec3,
) {
    let mesh = torus_mesh(cache, meshes, tube, radius);
    b.push(
        &mesh,
        mat,
        Transform::from_translation(pos).with_rotation(rot).with_scale(scale),
    );
}
fn medallion_spokes(
    cache: &mut Vec<(u32, Handle<Mesh>)>,
    meshes: &mut Assets<Mesh>,
    cyl: &Handle<Mesh>,
    radius: f32,
) -> Handle<Mesh> {
    let key = radius.to_bits();
    if let Some((_, h)) = cache.iter().find(|(k, _)| *k == key) {
        return h.clone();
    }
    let mut parts: Vec<(&Mesh, Transform)> = Vec::new();
    let template = meshes.get(cyl).expect("cilindro do kit existe");
    for i in 0..8 {
        let a = i as f32 / 8.0 * PI * 2.0;
        let inner = Vec3::new(a.cos() * radius * 0.28, a.sin() * radius * 0.28, 0.0);
        let outer = Vec3::new(a.cos() * radius * 0.96, a.sin() * radius * 0.96, 0.0);
        let dir = outer - inner;
        let len = dir.length();
        parts.push((
            template,
            Transform::from_translation((inner + outer) / 2.0)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
                .with_scale(Vec3::new(0.11, len, 0.11)),
        ));
    }
    let h = meshes.add(meshkit::merge_transformed(&parts));
    cache.push((key, h.clone()));
    h
}
fn spawn_mainstage(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let stage_z = -30.0f32;
    let mut torus_cache: Vec<((u32, u32), Handle<Mesh>)> = Vec::new();
    let mut spoke_cache: Vec<(u32, Handle<Mesh>)> = Vec::new();
    let mut batch = Batch::default();
    let pbr = |materials: &mut Assets<StandardMaterial>, r: f32, g: f32, b: f32, metal: f32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            
            emissive: LinearRgba::new(r * 0.16, g * 0.13, b * 0.20, 1.0),
            metallic: metal,
            perceptual_roughness: rough,
            reflectance: 0.4,
            ..default()
        })
    };
    let led_orders = [0.0f32, 0.25, 0.5, 1.0, 2.0, 3.0, 3.5, 3.75, 4.0];
    let k = Kit {
        bx: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(10)),
        sph: meshes.add(Sphere::new(0.5).mesh().uv(16, 12)),
        cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(10)),
        dark: pbr(&mut materials, 0.035, 0.035, 0.05, 0.55, 0.62),
        scenography: pbr(&mut materials, 0.20, 0.18, 0.32, 0.35, 0.72),
        gold: pbr(&mut materials, 0.85, 0.60, 0.22, 0.95, 0.34),
        brass: pbr(&mut materials, 0.62, 0.45, 0.20, 0.9, 0.42),
        alu: pbr(&mut materials, 0.36, 0.38, 0.44, 0.9, 0.42),
        warm: materials.add(StandardMaterial {
            base_color: Color::linear_rgba(4.2, 2.7, 1.1, 1.0),
            reflectance: 0.0,
            perceptual_roughness: 1.0,
            unlit: true,
        ..default()
        }),
        led: led_orders
            .iter()
            .map(|&order| {
                (
                    order,
                    materials.add(StandardMaterial {
                        base_color: Color::linear_rgba(2.4, 0.18, 1.35, 1.0),
                        reflectance: 0.0,
                        perceptual_roughness: 1.0,
                        unlit: true,
        ..default()
                    }),
                )
            })
            .collect(),
    };
    let nebula_a = images.add(nebula_texture(3));
    let nebula_b = images.add(nebula_texture(11));
    
    let celestial_mat = |materials: &mut Assets<StandardMaterial>, tex: Handle<Image>| {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgba(2.3, 0.65, 2.0, 1.0),
            base_color_texture: Some(tex),
            reflectance: 0.0,
            perceptual_roughness: 1.0,
            unlit: true,
            ..default()
        })
    };
    let crown_mat = celestial_mat(&mut materials, nebula_a.clone());
    let planet_mats = [
        celestial_mat(&mut materials, nebula_a.clone()),
        celestial_mat(&mut materials, nebula_b.clone()),
    ];
    let armillary_mats = [
        celestial_mat(&mut materials, nebula_b.clone()),
        celestial_mat(&mut materials, nebula_a.clone()),
    ];
    let crystal_core_mats = [
        celestial_mat(&mut materials, nebula_a.clone()),
        celestial_mat(&mut materials, nebula_b.clone()),
    ];
    
    for (arc_idx, (radius, tube, order, z)) in [
        (40.0f32, 0.30f32, 2.0f32, stage_z - 6.4),
        (44.5, 0.22, 1.0, stage_z - 7.6),
        (49.0, 0.16, 3.0, stage_z - 8.8),
    ]
    .into_iter()
    .enumerate()
    {
        let mut prev: Option<Vec3> = None;
        for i in 0..=28 {
            let a = PI * (0.04 + 0.92 * i as f32 / 28.0);
            let pos = Vec3::new(a.cos() * radius, 12.5 + a.sin() * radius * 0.62, z);
            if let Some(p0) = prev {
                bar(&mut batch, &k, p0, pos, tube, &k.scenography);
                
                let o = order + i as f32 * 0.16;
                let mat = k.led_mat(o);
                commands.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(mat.clone()),
                    LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                    Transform::from_translation(pos + Vec3::new(0.0, 0.0, tube + 0.12))
                        .with_scale(Vec3::splat(if i % 4 == 0 { 0.62 } else { 0.44 })),
                ));
            }
            prev = Some(pos);
        }
        for trail in 0..6 {
            let o = order + trail as f32 * 0.35;
            let mat = k.led_mat(o);
            commands.spawn((
                ArcComet {
                    radius,
                    z: z + tube + 0.45,
                    phase: arc_idx as f32 * 0.37 - trail as f32 * 0.014,
                    speed: 0.016 + arc_idx as f32 * 0.004,
                },
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(mat.clone()),
                LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                Transform::from_xyz(0.0, 40.0, z)
                    .with_scale(Vec3::splat(0.95 - trail as f32 * 0.13)),
            ));
        }
    }
    
    let crown = Vec3::new(0.0, 41.4, stage_z - 0.5);
    for side in [-1.0f32, 1.0] {
        bar(&mut batch, &k, Vec3::new(side * 7.5, 37.6, stage_z - 0.5), crown + Vec3::new(side * 2.6, -2.4, 0.0), 0.14, &k.gold);
        bar(&mut batch, &k, Vec3::new(side * 13.0, 37.6, stage_z - 1.6), crown + Vec3::new(side * 3.8, -1.2, -0.4), 0.09, &k.alu);
    }
    commands
        .spawn((
            OrbitalSpin::pulsing(0.16, Vec3::new(0.25, 1.0, 0.12).normalize(), 0.018, 0.0),
            Transform::from_translation(crown),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(k.sph.clone()),
                MeshMaterial3d(crown_mat.clone()),
                LedPulseMat {
                    mat: crown_mat.clone(),
                    base: LinearRgba::new(2.3, 0.65, 2.0, 1.0),
                    order: 2.0,
                    kind: 1,
                },
                Transform::default().with_scale(Vec3::splat(1.35)),
            ));
            
            for (j, (radius, tube, rot)) in [
                (3.05f32, 0.15f32, Quat::from_rotation_x(PI / 2.0)),
                (3.38, 0.11, Quat::from_rotation_x(1.08) * Quat::from_rotation_z(0.42)),
                (3.72, 0.09, Quat::from_rotation_x(0.62) * Quat::from_rotation_z(-0.58)),
                (4.10, 0.08, Quat::from_rotation_x(PI / 2.0 - 0.24)),
            ]
            .into_iter()
            .enumerate()
            {
                let axis = [Vec3::Y, Vec3::X, Vec3::new(0.4, 1.0, 0.2).normalize(), Vec3::Z][j];
                let speed = [0.42f32, -0.30, 0.24, -0.18][j];
                if j % 2 == 0 {
                    let o = 1.0 + j as f32;
                    let mat = k.led_mat(o);
                    p.spawn((
                        OrbitalSpin::new(speed, axis),
                        Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube, radius)),
                        MeshMaterial3d(mat.clone()),
                        LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                        Transform::default().with_rotation(rot),
                    ));
                } else {
                    p.spawn((
                        OrbitalSpin::new(speed, axis),
                        Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube, radius)),
                        MeshMaterial3d(k.gold.clone()),
                        Transform::default().with_rotation(rot),
                    ));
                }
            }
            for i in 0..10 {
                let a = i as f32 / 10.0 * PI * 2.0;
                let o = i as f32 * 0.45;
                let mat = k.led_mat(o);
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(mat.clone()),
                    LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                    Transform::from_xyz(a.cos() * 4.10, a.sin() * 0.42, a.sin() * 4.10)
                        .with_scale(Vec3::splat(0.50)),
                ));
            }
        });
    led_torus(&mut commands, &mut torus_cache, &mut meshes, &k, crown + Vec3::new(0.0, 0.0, 0.35), 2.62, 0.09, 2.0, Quat::IDENTITY, Vec3::ONE);
    
    
    for (side_idx, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let center = Vec3::new(side * 27.5, 39.6, stage_z - 4.8);
        let order = if side < 0.0 { 1.0 } else { 3.0 };
        bar(&mut batch, &k, Vec3::new(side * 27.5, 37.8, stage_z - 4.8), center - Vec3::new(0.0, 2.0, 0.0), 0.12, &k.gold);
        let planet_mat = planet_mats[side_idx].clone();
        commands
            .spawn((
                OrbitalSpin::pulsing(
                    side * 0.14,
                    Vec3::new(side * 0.30, 1.0, 0.18).normalize(),
                    0.016,
                    side * 1.7,
                ),
                Transform::from_translation(center),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(planet_mat.clone()),
                    LedPulseMat {
                        mat: planet_mat.clone(),
                        base: LinearRgba::new(2.3, 0.65, 2.0, 1.0),
                        order,
                        kind: 1,
                    },
                    Transform::default().with_scale(Vec3::splat(3.35)),
                ));
                for (j, (radius, tube, rot, speed)) in [
                    (2.85f32, 0.14f32, Quat::from_rotation_x(PI / 2.0 - 0.34) * Quat::from_rotation_z(side * 0.18), 0.38f32),
                    (3.30, 0.09, Quat::from_rotation_x(PI / 2.0 - 0.10) * Quat::from_rotation_z(-side * 0.30), -0.27),
                    (3.72, 0.06, Quat::from_rotation_x(0.72) * Quat::from_rotation_z(side * 0.55), 0.20),
                ]
                .into_iter()
                .enumerate()
                {
                    if j == 1 {
                        p.spawn((
                            OrbitalSpin::new(side * speed, Vec3::Y),
                            Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube, radius)),
                            MeshMaterial3d(k.gold.clone()),
                            Transform::default().with_rotation(rot),
                        ));
                    } else {
                        let o = order + j as f32 * 0.8;
                        let mat = k.led_mat(o);
                        p.spawn((
                            OrbitalSpin::new(side * speed, Vec3::Y),
                            Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, tube, radius)),
                            MeshMaterial3d(mat.clone()),
                            LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                            Transform::default().with_rotation(rot),
                        ));
                    }
                }
                p.spawn((
                    OrbitalSpin::new(side * 0.55, Vec3::new(0.18, 1.0, -0.12).normalize()),
                    Transform::default(),
                    Visibility::default(),
                ))
                .with_children(|moon| {
                    for trail in 0..5 {
                        let a = -trail as f32 * 0.16;
                        let o = order + 1.6 + trail as f32 * 0.3;
                        let mat = k.led_mat(o);
                        moon.spawn((
                            Mesh3d(k.sph.clone()),
                            MeshMaterial3d(mat.clone()),
                            LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                            Transform::from_xyz(a.cos() * 4.35, 0.85 + a.sin() * 0.35, a.sin() * 4.35)
                                .with_scale(Vec3::splat(0.78 - trail as f32 * 0.13)),
                        ));
                    }
                });
            });
    }
    
    for side in [-1.0f32, 1.0] {
        let order = if side < 0.0 { 0.25 } else { 3.75 };
        let tx = side * 56.0;
        bx(&mut batch, &k, Vec3::new(tx, 1.1, stage_z - 1.0), Vec3::new(7.6, 2.2, 7.6), &k.dark);
        bx(&mut batch, &k, Vec3::new(tx, 2.55, stage_z - 1.0), Vec3::new(6.2, 0.7, 6.2), &k.gold);
        bx(&mut batch, &k, Vec3::new(tx, 13.5, stage_z - 1.0), Vec3::new(4.7, 21.4, 4.7), &k.scenography);
        for dx in [-2.55f32, 2.55] {
            bar(&mut batch, &k, Vec3::new(tx + dx, 2.8, stage_z + 1.55), Vec3::new(tx + dx, 24.4, stage_z + 1.55), 0.11, &k.gold);
            led_bx(&mut commands, &k, Vec3::new(tx + dx * 0.82, 13.5, stage_z + 1.48), Vec3::new(0.20, 20.8, 0.08), order, Quat::IDENTITY);
        }
        for y in [7.0f32, 12.0, 17.0, 22.0] {
            bx(&mut batch, &k, Vec3::new(tx, y, stage_z + 1.42), Vec3::new(4.9, 0.34, 0.18), &k.brass);
            ball(&mut batch, &k, Vec3::new(tx, y, stage_z + 1.62), 0.20, &k.warm);
        }
        let neb_mat = materials.add(StandardMaterial {
            base_color: Color::linear_rgba(2.2, 0.55, 1.9, 1.0),
            base_color_texture: Some(if side < 0.0 { nebula_a.clone() } else { nebula_b.clone() }),
            reflectance: 0.0,
            perceptual_roughness: 1.0,
            unlit: true,
        ..default()
        });
        commands.spawn((
            Mesh3d(k.bx.clone()),
            MeshMaterial3d(neb_mat.clone()),
            LedPulseMat { mat: neb_mat, base: LinearRgba::new(2.2, 0.55, 1.9, 1.0), order, kind: 1 },
            Transform::from_xyz(tx, 14.2, stage_z + 1.42).with_scale(Vec3::new(3.7, 18.6, 0.16)),
        ));
        bx(&mut batch, &k, Vec3::new(tx, 24.85, stage_z - 1.0), Vec3::new(6.4, 0.75, 6.4), &k.dark);
        led_bx(&mut commands, &k, Vec3::new(tx, 25.32, stage_z - 1.0), Vec3::new(6.55, 0.22, 6.55), order, Quat::IDENTITY);
        batch.push(
            &k.sph,
            &k.scenography,
            Transform::from_xyz(tx, 25.2, stage_z - 1.0).with_scale(Vec3::new(6.4, 4.6, 6.4)),
        );
        torus(&mut batch, &mut torus_cache, &mut meshes, Vec3::new(tx, 27.1, stage_z - 1.0), 3.05, 0.14, &k.gold, Quat::from_rotation_x(PI / 2.0), Vec3::ONE);
        let scope_dir = Vec3::new(-side * 0.38, 0.82, 0.42).normalize();
        let scope_base = Vec3::new(tx, 27.4, stage_z - 0.6);
        bar(&mut batch, &k, scope_base, scope_base + scope_dir * 6.4, 0.42, &k.brass);
        bar(&mut batch, &k, scope_base + scope_dir * 5.7, scope_base + scope_dir * 6.7, 0.58, &k.dark);
        ball(&mut batch, &k, scope_base + scope_dir * 6.75, 0.34, &k.warm);
        let arm_center = Vec3::new(tx, 33.2, stage_z - 1.0);
        bar(&mut batch, &k, Vec3::new(tx, 28.7, stage_z - 1.0), arm_center - Vec3::new(0.0, 2.1, 0.0), 0.11, &k.gold);
        let arm_mat = armillary_mats[if side < 0.0 { 0 } else { 1 }].clone();
        commands
            .spawn((
                OrbitalSpin::pulsing(side * 0.20, Vec3::Y, 0.015, side * 2.6),
                Transform::from_translation(arm_center),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(arm_mat.clone()),
                    LedPulseMat {
                        mat: arm_mat.clone(),
                        base: LinearRgba::new(2.3, 0.65, 2.0, 1.0),
                        order,
                        kind: 1,
                    },
                    Transform::default().with_scale(Vec3::splat(2.05)),
                ));
                for (j, (radius, rot)) in [
                    (2.55f32, Quat::from_rotation_x(PI / 2.0)),
                    (2.9, Quat::from_rotation_x(1.02) * Quat::from_rotation_z(side * 0.5)),
                    (3.25, Quat::from_rotation_x(0.55) * Quat::from_rotation_z(-side * 0.42)),
                ]
                .into_iter()
                .enumerate()
                {
                    let axis = [Vec3::Y, Vec3::X, Vec3::Z][j];
                    let speed = side * [0.46f32, -0.34, 0.26][j];
                    if j == 1 {
                        p.spawn((
                            OrbitalSpin::new(speed, axis),
                            Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.10, radius)),
                            MeshMaterial3d(k.gold.clone()),
                            Transform::default().with_rotation(rot),
                        ));
                    } else {
                        let o = order + j as f32 * 0.7;
                        let mat = k.led_mat(o);
                        p.spawn((
                            OrbitalSpin::new(speed, axis),
                            Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.10, radius)),
                            MeshMaterial3d(mat.clone()),
                            LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                            Transform::default().with_rotation(rot),
                        ));
                    }
                }
            });
        let bidx = if side < 0.0 { 38 } else { 39 };
        let bmat = k.led_mat(order);
        commands.spawn((
            Mesh3d(k.bx.clone()),
            MeshMaterial3d(k.dark.clone()),
            BlinderMat { mat: bmat.clone(), idx: bidx },
            Transform::from_xyz(tx, 23.2, stage_z + 2.15).with_scale(Vec3::new(1.25, 0.75, 0.45)),
        ));
        for dx in [-0.32f32, 0.32] {
            ball(&mut batch, &k, Vec3::new(tx + dx, 23.2, stage_z + 2.45), 0.22, &bmat);
        }
        
        for (wx, wy, ww, wh, word) in [
            (side * 41.0, 13.7, 9.5f32, 25.0f32, if side < 0.0 { 0.5 } else { 3.5 }),
            (side * 50.0, 10.7, 8.5, 19.0, order),
        ] {
            let rot = Quat::from_rotation_y(side * -0.38);
            let center = Vec3::new(wx, wy, stage_z + 1.35);
            for dy in [-wh / 2.0, wh / 2.0] {
                led_bx(&mut commands, &k, center + rot * Vec3::new(0.0, dy, 0.25), Vec3::new(ww + 0.35, 0.24, 0.10), word, rot);
            }
            for dx in [-ww / 2.0, ww / 2.0] {
                led_bx(&mut commands, &k, center + rot * Vec3::new(dx, 0.0, 0.25), Vec3::new(0.24, wh, 0.10), word, rot);
            }
            led_bx(&mut commands, &k, center + rot * Vec3::new(0.0, 0.0, 0.28), Vec3::new(0.16, wh * 0.92, 0.08), word, rot);
        }
        for (mx, my, radius, mord) in [
            (side * 41.0, 29.0, 3.15f32, if side < 0.0 { 0.5 } else { 3.5 }),
            (side * 50.0, 22.6, 2.45, order),
        ] {
            bar(&mut batch, &k, Vec3::new(mx, my - radius, stage_z + 1.2), Vec3::new(mx, my - radius - 1.7, stage_z + 0.8), 0.09, &k.alu);
            let center = Vec3::new(mx, my, stage_z + 1.78);
            commands
                .spawn((
                    OrbitalSpin::pulsing(side * 0.13, Vec3::Z, 0.012, mx * 0.1),
                    Transform::from_translation(center),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    p.spawn((
                        Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.17, radius)),
                        MeshMaterial3d(k.gold.clone()),
                        Transform::default(),
                    ));
                    let mat = k.led_mat(mord);
                    p.spawn((
                        Mesh3d(torus_mesh(&mut torus_cache, &mut meshes, 0.09, radius * 0.82)),
                        MeshMaterial3d(mat.clone()),
                        LedPulseMat { mat, base: LinearRgba::WHITE, order: mord, kind: 0 },
                        Transform::from_xyz(0.0, 0.0, 0.14),
                    ));
                    
                    p.spawn((
                        Mesh3d(medallion_spokes(&mut spoke_cache, &mut meshes, &k.cyl, radius)),
                        MeshMaterial3d(k.brass.clone()),
                        Transform::IDENTITY,
                    ));
                    for i in 0..8 {
                        let a = i as f32 / 8.0 * PI * 2.0;
                        let outer = Vec3::new(a.cos() * radius * 0.96, a.sin() * radius * 0.96, 0.0);
                        let o = mord + i as f32 * 0.45;
                        let mat = k.led_mat(o);
                        p.spawn((
                            Mesh3d(k.sph.clone()),
                            MeshMaterial3d(mat.clone()),
                            LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                            Transform::from_translation(outer + Vec3::new(0.0, 0.0, 0.10))
                                .with_scale(Vec3::splat(0.34)),
                        ));
                    }
                    let mat = k.led_mat(mord + 2.0);
                    p.spawn((
                        Mesh3d(k.sph.clone()),
                        MeshMaterial3d(mat.clone()),
                        LedPulseMat { mat, base: LinearRgba::WHITE, order: mord + 2.0, kind: 0 },
                        Transform::from_xyz(0.0, 0.0, 0.17).with_scale(Vec3::splat(0.86)),
                    ));
                });
        }
        
        let head = Vec3::new(side * 46.5, 33.5, stage_z - 2.5);
        bar(&mut batch, &k, head + Vec3::new(0.0, -0.6, 0.0), Vec3::new(side * 44.0, 27.2, stage_z - 1.4), 0.08, &k.alu);
        commands
            .spawn((
                CometSculpture { base: head, side, phase: side * 1.3 },
                Transform::from_translation(head),
                Visibility::default(),
            ))
            .with_children(|p| {
                let mat = k.led_mat(order + 1.0);
                p.spawn((
                    Mesh3d(k.sph.clone()),
                    MeshMaterial3d(mat.clone()),
                    LedPulseMat { mat, base: LinearRgba::WHITE, order: order + 1.0, kind: 0 },
                    Transform::default().with_scale(Vec3::splat(1.55)),
                ));
                for i in 0..6 {
                    let t = i as f32;
                    let a = Vec3::new(side * (1.2 + t * 1.55), 0.55 + t * 0.62, -0.25 * t);
                    let b = a + Vec3::new(side * 2.5, 0.95, -0.3);
                    let dir = b - a;
                    let len = dir.length();
                    let o = order + 1.4 + t * 0.45;
                    let mat = k.led_mat(o);
                    p.spawn((
                        Mesh3d(k.cyl.clone()),
                        MeshMaterial3d(mat.clone()),
                        LedPulseMat { mat: mat.clone(), base: LinearRgba::WHITE, order: o, kind: 0 },
                        Transform::from_translation((a + b) / 2.0)
                            .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir / len))
                            .with_scale(Vec3::new((0.17 - t * 0.020) * 2.0, len, (0.17 - t * 0.020) * 2.0)),
                    ));
                    p.spawn((
                        Mesh3d(k.sph.clone()),
                        MeshMaterial3d(mat.clone()),
                        LedPulseMat { mat, base: LinearRgba::WHITE, order: o, kind: 0 },
                        Transform::from_translation(b)
                            .with_scale(Vec3::splat(0.46 - t * 0.045)),
                    ));
                }
            });
    }
    
    let stars: [(f32, f32); 18] = [
        (-55.0, 38.0), (-47.0, 43.0), (-38.0, 39.5), (-30.0, 45.0),
        (-20.0, 42.0), (-11.0, 46.5), (11.0, 46.5), (20.0, 42.0),
        (30.0, 45.0), (38.0, 39.5), (47.0, 43.0), (55.0, 38.0),
        (-62.0, 31.0), (-52.0, 34.5), (52.0, 34.5), (62.0, 31.0),
        (-16.0, 39.0), (16.0, 39.0),
    ];
    for (i, (x, y)) in stars.into_iter().enumerate() {
        let order = i as f32 * 0.38;
        let mat = k.led_mat(order);
        commands.spawn((
            Mesh3d(k.sph.clone()),
            MeshMaterial3d(mat.clone()),
            LedPulseMat { mat, base: LinearRgba::WHITE, order, kind: 0 },
            Transform::from_xyz(x, y, stage_z - 8.2)
                .with_scale(Vec3::splat(0.55 + hash(i as u32 * 7, 3) * 0.35)),
        ));
        if i + 1 < stars.len() && i % 3 != 2 {
            let (nx, ny) = stars[i + 1];
            if (nx - x).abs() < 14.0 {
                led_bar(
                    &mut commands, &k,
                    Vec3::new(x, y, stage_z - 8.35),
                    Vec3::new(nx, ny, stage_z - 8.35),
                    0.045, order + 0.19,
                );
            }
        }
    }
    for i in 0..12 {
        let x = -33.0 + i as f32 * 6.0;
        led_bx(&mut commands, &k, Vec3::new(x, 26.45, stage_z + 1.05), Vec3::new(5.3, 0.30, 0.08), (i % 5) as f32, Quat::IDENTITY);
    }
    for i in 0..16 {
        let x = -45.0 + i as f32 * 6.0;
        led_bx(
            &mut commands, &k,
            Vec3::new(x, 1.55, stage_z + 8.68),
            Vec3::new(5.25, 0.34, 0.07),
            (i % 5) as f32,
            Quat::IDENTITY,
        );
    }
    for side in [-1.0f32, 1.0] {
        for (dx, h, tilt) in [(13.5f32, 7.5f32, 0.14f32), (16.5, 5.4, -0.20)] {
            let pos = Vec3::new(side * dx, 2.45, stage_z + 6.9);
            batch.push(
                &k.cone,
                &k.scenography,
                Transform::from_translation(pos + Vec3::new(0.0, h / 2.0, 0.0))
                    .with_rotation(Quat::from_rotation_z(side * tilt))
                    .with_scale(Vec3::new(1.55, h, 1.55)),
            );
            let core_mat = crystal_core_mats[if side < 0.0 { 0 } else { 1 }].clone();
            let core_order = if side < 0.0 { 1.0 } else { 3.0 };
            commands.spawn((
                Mesh3d(k.cone.clone()),
                MeshMaterial3d(core_mat.clone()),
                LedPulseMat {
                    mat: core_mat,
                    base: LinearRgba::new(2.3, 0.65, 2.0, 1.0),
                    order: core_order,
                    kind: 1,
                },
                Transform::from_translation(pos + Vec3::new(0.0, h * 0.46, 0.38))
                    .with_rotation(Quat::from_rotation_z(side * tilt))
                    .with_scale(Vec3::new(0.92, h * 0.88, 0.92)),
            ));
            led_bx(
                &mut commands, &k,
                pos + Vec3::new(-side * tilt * h * 0.45, h * 0.52, 0.72),
                Vec3::new(0.14, h * 0.82, 0.06),
                if side < 0.0 { 1.0 } else { 3.0 },
                Quat::from_rotation_z(side * tilt),
            );
            bx(&mut batch, &k, pos + Vec3::new(0.0, 0.18, 0.0), Vec3::new(1.9, 0.36, 1.9), &k.dark);
        }
    }
    batch.flush(&mut commands, &mut meshes);
    let _ = bxr;
}
fn animate_celestial(
    time: Res<Time>,
    music: Res<Music>,
    mut spins: Query<(&OrbitalSpin, &mut Transform), Without<ArcComet>>,
    mut comets: Query<(&ArcComet, &mut Transform), Without<OrbitalSpin>>,
    mut sculptures: Query<(&CometSculpture, &mut Transform), (Without<OrbitalSpin>, Without<ArcComet>)>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let speed_k = if music.silence {
        0.30
    } else if music.drop {
        1.35
    } else {
        0.70 + 0.55 * energy
    };
    let kick = if music.playing { music.pulse() } else { 0.35 + 0.30 * (t * 1.4).sin() };
    let phrase = (music.beat_total / 16.0 * PI * 2.0).sin();
    for (spin, mut tr) in &mut spins {
        tr.rotate(Quat::from_axis_angle(spin.axis, spin.speed * speed_k * dt));
        if spin.pulse > 0.0 {
            let k = 1.0 + spin.pulse * kick + spin.pulse * 0.55 * (phrase + spin.phase).sin();
            let want = spin.base_scale * k;
            if (tr.scale - want).length_squared() > 1e-8 {
                tr.scale = want;
            }
        }
    }
    for (comet, mut tr) in &mut comets {
        let u = (t * comet.speed * speed_k + comet.phase).rem_euclid(1.0);
        let a = PI * (0.04 + 0.92 * u);
        tr.translation = Vec3::new(
            a.cos() * comet.radius,
            12.5 + a.sin() * comet.radius * 0.62,
            comet.z,
        );
    }
    for (sculpture, mut tr) in &mut sculptures {
        let bob = (t * 0.55 + sculpture.phase).sin();
        tr.translation = sculpture.base
            + Vec3::new(sculpture.side * bob * 0.35, bob * 0.55 + kick * 0.12, 0.0);
        tr.rotation = Quat::from_rotation_z(sculpture.side * (t * 0.22 + sculpture.phase).sin() * 0.06);
    }
}
