//! Observation wheel and the Orbit midway. Static parts share the park batches;
//! each moving cabin still uses the same two instanced meshes as the old wheel.
use super::{
    bulb, merged, put, seg, tr, Batch, FerrisCabin, FerrisWheel, Kit, ParkMats,
    FERRIS_C, FERRIS_CABINS, FERRIS_R, FERRIS_YAW,
};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{PI, TAU};
#[path = "ferris_trim.rs"]
mod ferris_trim;

fn marquee() -> Image {
    const W: u32 = 384;
    const H: u32 = 96;
    let title = crate::text_mask("ORBIT", W, H, 7, W / 2, 31);
    let subtitle = crate::text_mask("SKY DECK", W, H, 3, W / 2, 74);
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let edge = !(3..W - 3).contains(&x) || !(3..H - 3).contains(&y);
            let ring = |cx: f32| {
                let dx = x as f32 - cx;
                let dy = (y as f32 - 42.0) * 1.85;
                ((dx * dx + dy * dy).sqrt() - 19.0).abs() < 1.65
            };
            let rgb = if title[i] {
                [255, 222, 162]
            } else if subtitle[i] {
                [134, 226, 240]
            } else if edge || ring(33.0) || ring((W - 33) as f32) {
                [115, 77, 43]
            } else {
                [9 + ((x ^ y) & 3) as u8, 16, 28]
            };
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    Image::new(
        Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub(super) fn spawn(
    commands: &mut Commands,
    batch: &mut Batch,
    kit: &Kit,
    mats: &ParkMats,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let yaw = Quat::from_rotation_y(FERRIS_YAW);
    let local = |x, y, z| Vec3::new(FERRIS_C.x, 0.0, FERRIS_C.z) + yaw * Vec3::new(x, y, z);
    let paint = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.23, 0.30),
        emissive: LinearRgba::rgb(0.035, 0.052, 0.073),
        metallic: 0.40,
        perceptual_roughness: 0.46,
        ..default()
    });
    let glass = materials.add(StandardMaterial {
        // Opaque baked glazing: soft interior light without transparent overdraw.
        base_color: Color::srgb(0.23, 0.32, 0.35),
        emissive: LinearRgba::rgb(0.46, 0.33, 0.20),
        metallic: 0.31,
        perceptual_roughness: 0.25,
        ..default()
    });
    // Give the ride a readable safety-light outline even in dark phrases.
    // Low-output opaque emissive strips, not additional real lights.
    let rim_cyan = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.30, 1.02, 1.28),
        unlit: true,
        ..default()
    });
    let brass = materials.add(StandardMaterial {
        base_color: Color::srgb(0.68, 0.45, 0.22),
        emissive: LinearRgba::rgb(0.28, 0.13, 0.040),
        metallic: 0.5,
        perceptual_roughness: 0.40,
        ..default()
    });
    let sign = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(marquee())),
        unlit: true,
        ..default()
    });

    // Deep A-frame and believable crossover braces, behind the moving cabins.
    for z in [-3.6, 3.6] {
        for x in [-13.5, 13.5] {
            put(batch, &kit.cube, &mats.structure, local(x, 0.3, z),
                Vec3::new(3.5, 0.6, 3.2), yaw);
            seg(batch, kit, &paint, local(x, 0.5, z), local(0.0, FERRIS_C.y, 0.43*z), 0.61);
            seg(batch, kit, &mats.steel, local(x * 0.83, 0.65, z + 0.46),
                local(x * 0.24, 22.0, z*0.52 + 0.46), 0.13);
            for t in [0.15, 0.32, 0.51, 0.70] {
                let y = 1.0 + t * 25.0;
                let xx = x * (1.0 - t);
                let zz = z * (1.0 - 0.57*t);
                seg(batch, kit, &brass, local(xx-0.54, y, zz+0.42), local(xx+0.54, y, zz+0.42), 0.045);
            }
        }
        seg(batch, kit, &mats.steel, local(-9.0, 8.0, z), local(5.7, 18.0, z * 0.7), 0.23);
        seg(batch, kit, &mats.steel, local(9.0, 8.0, z), local(-5.7, 18.0, z * 0.7), 0.23);
    }
    seg(batch, kit, &paint, local(0.0, FERRIS_C.y, -4.05), local(0.0, FERRIS_C.y, 4.05), 1.15);

    // Boarding canopy, practical lighting, stairs and visibly separate queue.
    put(batch, &kit.cube, &mats.structure, local(0.0, 0.58, 3.7), Vec3::new(19.5, 1.16, 7.5), yaw);
    put(batch, &kit.cube, &paint, local(0.0, 1.18, 3.7), Vec3::new(19.4, 0.10, 7.4), yaw);
    put(batch, &kit.cube, &paint, local(0.0, 5.6, 5.9), Vec3::new(13.5, 0.24, 3.5), yaw);
    put(batch, &kit.cube, &brass, local(0.0, 5.54, 7.67), Vec3::new(13.5, 0.18, 0.12), yaw);
    put(batch, &kit.cube, &mats.structure, local(0.0, 4.71, 7.7), Vec3::new(11.9, 1.72, 0.26), yaw);
    let face = meshes.add(Rectangle::new(10.9, 1.55));
    put(batch, &face, &sign, local(0.0, 4.72, 7.86), Vec3::ONE, yaw);
    for x in [-6.2, 6.2] {
        seg(batch, kit, &paint, local(x, 1.15, 7.1), local(x, 5.55, 7.1), 0.15);
    }
    for n in 0..25 {
        let x = -6.0 + n as f32 * 0.5;
        put(batch, &kit.cube, &mats.warm, local(x, 5.47, 7.73), Vec3::new(0.10, 0.06, 0.07), yaw);
    }
    for n in 0..4 {
        let y = 0.14 + n as f32 * 0.30;
        let z = 9.3 - n as f32 * 0.50;
        put(batch, &kit.cube, &paint, local(-4.0, y, z), Vec3::new(3.8, 0.29, 0.54), yaw);
        put(batch, &kit.cube, &mats.warm, local(-4.0, y + 0.15, z+0.20), Vec3::new(3.5, 0.018, 0.03), yaw);
    }
    for r in 0..4 {
        let z = 10.8 + r as f32 * 1.7;
        let gap_left = r % 2 == 0;
        let x0 = if gap_left { -1.5 } else { -3.2 };
        let x1 = if gap_left { 6.8 } else { 5.0 };
        for x in [x0, 1.7, x1] {
            seg(batch, kit, &paint, local(x, 0.04, z), local(x, 1.08, z), 0.052);
        }
        seg(batch, kit, &brass, local(x0, 0.86, z), local(x1, 0.86, z), 0.026);
    }
    // Small occupied group reads as an active midway. Five simple silhouettes
    // are merged into already-existing park material buckets (no NPC systems).
    let visitors = [(0.2, 12.0), (2.0, 13.95), (0.9, 12.1), (4.5, 15.1), (3.7, 13.9)];
    for (i, (x,z)) in visitors.into_iter().enumerate() {
        let height = 1.57 + i as f32 * 0.044;
        for dx in [-0.10, 0.10] {
            put(batch, &kit.cube, &mats.structure, local(x+dx, 0.37, z),
                Vec3::new(0.13, 0.68, 0.14), yaw);
        }
        let coat = if i % 2 == 0 { &mats.red } else { &paint };
        put(batch, &kit.cube, coat, local(x, 1.04, z), Vec3::new(0.46, 0.64, 0.30), yaw);
        bulb(batch, kit, &mats.hull, local(x, height - 0.10, z), 0.115);
        put(batch, &kit.cube, &mats.warm, local(x-0.21, 0.87, z+0.04),
            Vec3::new(0.07, 0.03, 0.04), yaw);
    }
    for n in 0..8 {
        for x in [-6.5, 7.5] {
            let z = 11.0 + n as f32 * 1.72;
            put(batch, &kit.cube, &paint, local(x, 0.24, z), Vec3::new(0.18, 0.48, 0.18), yaw);
            put(batch, &kit.cube, &mats.warm, local(x, 0.48, z), Vec3::new(0.15, 0.06, 0.15), yaw);
        }
    }

    let mut rim = Batch::default();
    let flat = Quat::from_rotation_x(PI * 0.5);
    let tube = meshes.add(Torus { major_radius: FERRIS_R, minor_radius: 0.24 }
        .mesh().major_resolution(64).minor_resolution(6));
    let inner = meshes.add(Torus { major_radius: FERRIS_R - 1.65, minor_radius: 0.22 }
        .mesh().major_resolution(64).minor_resolution(5));
    let hub_ring = meshes.add(Torus { major_radius: 2.15, minor_radius: 0.10 }
        .mesh().major_resolution(32).minor_resolution(5));
    for z in [-1.10, 1.10] {
        rim.push(&tube, &paint, tr(Vec3::new(0.0, 0.0, z), Vec3::ONE, flat));
        // A continuous inner race traces the circular silhouette. Reuse
        // the same torus and existing champagne material bucket.
        rim.push(&inner, &mats.warm, tr(Vec3::new(0.0, 0.0, z), Vec3::ONE, flat));
        rim.push(&hub_ring, &mats.warm, tr(Vec3::new(0.0, 0.0, 2.25*z), Vec3::ONE, flat));
        for i in 0..FERRIS_CABINS {
            let a = TAU * i as f32 / FERRIS_CABINS as f32;
            let b = a + PI / FERRIS_CABINS as f32;
            let p = |a: f32, r: f32, height: f32| Vec3::new(a.cos()*r, a.sin()*r, height);
            let axle = p(a, FERRIS_R, z);
            seg(&mut rim, kit, &paint, p(a, 2.1, z*0.78), axle, 0.115);
            seg(&mut rim, kit, &mats.steel, p(a, 7.0, z), p(b, FERRIS_R-1.65, z), 0.075);
            put(&mut rim, &kit.cube, &brass, axle, Vec3::new(0.62, 0.35, 0.22),
                Quat::from_rotation_z(a));
            for j in 0..ferris_trim::SEGMENTS {
                let (angle,length,finish)=ferris_trim::strip(i,j,FERRIS_CABINS,FERRIS_R);
                let mat=match finish{
                    ferris_trim::Finish::Ice=>&rim_cyan,
                    ferris_trim::Finish::Champagne=>&mats.warm,
                    ferris_trim::Finish::Accent=>&mats.accent_led,
                    ferris_trim::Finish::Field=>&mats.field_led,
                };
                put(&mut rim, &kit.cube, mat, p(angle, FERRIS_R+0.12, z*1.48),
                    Vec3::new(ferris_trim::WIDTH, length, 0.09), Quat::from_rotation_z(angle));
            }
            put(&mut rim, &kit.cube, &mats.field_led, p(a, 12.3, z*1.48),
                Vec3::new(8.5, ferris_trim::SPOKE_WIDTH, 0.055), Quat::from_rotation_z(a));
        }
    }
    rim.push(&kit.cyl, &paint, tr(Vec3::ZERO, Vec3::new(2.05, 4.7, 2.05), flat));

    let wheel = commands.spawn((FerrisWheel, Transform::from_translation(FERRIS_C).with_rotation(yaw), Visibility::default())).id();
    for (mat, parts) in rim.groups {
        let mesh = merged(meshes, &parts.iter().map(|(h, trans)| (h, *trans)).collect::<Vec<_>>());
        let child = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::IDENTITY)).id();
        commands.entity(wheel).add_child(child);
    }

    let beveled = meshes.add(crate::meshkit::chamfered_box(Vec3::ONE, 0.11));
    let mut shell = vec![
        (&beveled, tr(Vec3::new(0.0,-2.53,0.0), Vec3::new(2.55,0.59,2.22), Quat::IDENTITY)),
        (&beveled, tr(Vec3::new(0.0,-0.87,0.0), Vec3::new(2.62,0.38,2.26), Quat::IDENTITY)),
        (&kit.cyl, tr(Vec3::new(0.0,-0.32,0.0), Vec3::new(0.12,0.80,0.12), Quat::IDENTITY)),
    ];
    let mut panes = Vec::with_capacity(8);
    for z in [-1.02, 1.02] {
        for x in [-1.13, 0.0, 1.13] {
            shell.push((&kit.cube, tr(Vec3::new(x,-1.74,z), Vec3::new(0.15,1.45,0.14), Quat::IDENTITY)));
        }
        for x in [-0.57, 0.57] {
            panes.push((&beveled, tr(Vec3::new(x,-1.73,z*0.985), Vec3::new(1.07,1.26,0.09), Quat::IDENTITY)));
        }
    }
    for x in [-1.19, 1.19] {
        shell.push((&kit.cube, tr(Vec3::new(x,-1.73,0.0), Vec3::new(0.14,1.37,0.14), Quat::IDENTITY)));
        for z in [-0.51, 0.51] {
            panes.push((&beveled, tr(Vec3::new(x,-1.73,z), Vec3::new(0.08,1.23,0.93), Quat::IDENTITY)));
        }
    }
    let cabin_body = merged(meshes, &shell);
    let cabin_glazing = merged(meshes, &panes);
    for i in 0..FERRIS_CABINS {
        commands.spawn((FerrisCabin(i), Mesh3d(cabin_body.clone()), MeshMaterial3d(paint.clone()),
            Transform::from_translation(FERRIS_C)));
        commands.spawn((FerrisCabin(i), Mesh3d(cabin_glazing.clone()), MeshMaterial3d(glass.clone()),
            Transform::from_translation(FERRIS_C)));
    }
}
