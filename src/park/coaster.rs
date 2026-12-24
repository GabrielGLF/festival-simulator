//! The foreground ride is a lit midway attraction, not part of the main stage.
//! Rails are one indexed mesh; all fixed props reuse the park material batches.
use super::*;

const STATION: Vec3 = Vec3::new(-56.0, 0.0, 30.0);
const RING_SIDES: usize = 8;

fn rails(track: &[(Vec3, Quat)]) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let n = track.len();
    let mut positions = Vec::with_capacity(3 * n * RING_SIDES);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut indices = Vec::with_capacity(3 * n * RING_SIDES * 6);
    for (origin, radius) in [
        (Vec3::X * 0.55, 0.105),
        (Vec3::NEG_X * 0.55, 0.105),
        (Vec3::NEG_Y * 0.40, 0.18),
    ] {
        let start = positions.len();
        let ring = std::array::from_fn::<_, RING_SIDES, _>(|j| {
            let (s, c) = (TAU * j as f32 / RING_SIDES as f32).sin_cos();
            Vec3::new(c, s, 0.0)
        });
        for &(p, q) in track {
            for v in ring {
                positions.push((p + q * (origin + v * radius)).to_array());
                normals.push((q * v).to_array());
            }
        }
        for i in 0..n {
            for j in 0..RING_SIDES {
                let k = (j + 1) % RING_SIDES;
                let a = start + i * RING_SIDES + j;
                let b = start + i * RING_SIDES + k;
                let c = start + ((i + 1) % n) * RING_SIDES + k;
                let d = start + ((i + 1) % n) * RING_SIDES + j;
                indices.extend([a, b, c, a, c, d].map(|x| x as u32));
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn sign_image() -> Image {
    let (w, h) = (256, 64);
    let title = crate::text_mask("ORBITAL", w, h, 4, 128, 21);
    let info = crate::text_mask("BOARDING 01", w, h, 1, 128, 49);
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let px = if title[i] {
                [224, 247, 239, 255]
            } else if info[i] || (y == 59 && (24..232).contains(&x)) {
                [255, 173, 76, 255]
            } else if y == 4 || x == 4 || x == 251 {
                [39, 119, 129, 255]
            } else {
                [8, 19, 28, 255]
            };
            bytes.extend(px);
        }
    }
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

struct Art {
    enamel: Handle<StandardMaterial>,
    teal: Handle<StandardMaterial>,
    sign: Handle<StandardMaterial>,
    sectors: [Handle<StandardMaterial>; coaster_chase::SECTORS],
}

fn art(materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Art {
    Art {
        enamel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.053, 0.25, 0.28),
            emissive: LinearRgba::new(0.012, 0.070, 0.085, 1.0),
            metallic: 0.58,
            perceptual_roughness: 0.32,
            ..default()
        }),
        teal: materials.add(unlit([0.06, 2.10, 2.42])),
        sectors: std::array::from_fn(|_| materials.add(unlit(coaster_chase::color(0)))),
        sign: materials.add(StandardMaterial {
            base_color_texture: Some(images.add(sign_image())),
            unlit: true,
            ..default()
        }),
    }
}

fn track_dressing(batch: &mut Batch, kit: &Kit, mats: &ParkMats, art: &Art, track: &[(Vec3, Quat)]) {
    for (i, &(p, q)) in track.iter().enumerate() {
        let side = q * Vec3::X;
        let up = q * Vec3::Y;
        if i % 3 == 0 {
            put(batch, &kit.cube, &mats.hull, p - up * 0.16, Vec3::new(1.53, 0.12, 0.29), q);
        }
        if i % 4 == 0 {
            let bank = i / 4;
            let sector = i * coaster_chase::SECTORS / track.len();
            let led = if bank % 9 < 2 { &mats.warm } else { &art.sectors[sector] };
            // Track-mounted lamps are a continuous-looking architectural trim,
            // not tiny floating dots. Follow the transported track frame on
            // both ends, including the loop and the wrap at the station.
            let n = track.len();
            let (pa, qa) = track[(i + n - 2) % n];
            let (pb, qb) = track[(i + 2) % n];
            for x in [-0.89, 0.89] {
                let local = Vec3::new(x, -0.34, 0.0);
                let a = pa + qa * local;
                let b = pb + qb * local;
                let chord = b - a;
                if let Some(dir) = chord.try_normalize() {
                    let rot = Quat::from_rotation_arc(q * Vec3::Z, dir) * q;
                    put(batch, &kit.cube, led, (a + b) * 0.5,
                        Vec3::new(0.23, 0.20, chord.length() * 0.82), rot);
                }
            }
        }
        if i % 18 != 0 || p.y <= 3.0 || (p.x + 66.0).abs() < 3.0 && (-46.0..-34.0).contains(&p.z) {
            continue;
        }
        // Two diagonally braced columns; no extra geometry in the loop's path.
        let flat = (side * Vec3::new(1.0, 0.0, 1.0)).try_normalize().unwrap_or(Vec3::X);
        let top = p - up * 0.58;
        let foot = p * Vec3::new(1.0, 0.0, 1.0);
        let spread = if p.y > 17.0 { 3.1 } else { 1.95 };
        let left = foot - flat * spread;
        let right = foot + flat * spread;
        let l_end = top - flat * 0.72;
        let r_end = top + flat * 0.72;
        for (base, end) in [(left, l_end), (right, r_end)] {
            put(batch, &kit.cube, &mats.hull, base + Vec3::Y * 0.24, Vec3::new(1.32, 0.48, 1.32), Quat::IDENTITY);
            seg(batch, kit, &mats.steel, base + Vec3::Y * 0.36, end, 0.23);
        }
        let l_mid = left.lerp(l_end, 0.58);
        let r_mid = right.lerp(r_end, 0.58);
        seg(batch, kit, &mats.hull, l_mid, r_mid, 0.11);
        seg(batch, kit, &mats.steel, left + Vec3::Y * 0.9, r_mid, 0.085);
        seg(batch, kit, &mats.steel, right + Vec3::Y * 0.9, l_mid, 0.085);
        seg(batch, kit, &mats.hull, l_end, r_end, 0.15);
        put(batch, &kit.cube, &mats.warm, right + Vec3::Y * 0.66, Vec3::new(0.29, 0.12, 0.28), Quat::IDENTITY);
    }
    // Feet are outside the visible vertical loop; braces kiss its lower saddle.
    for (foot, saddle) in [
        (Vec3::new(-73.0, 0.45, -40.0), Vec3::new(-66.0, 4.1, -43.5)),
        (Vec3::new(-60.0, 0.45, -43.0), Vec3::new(-65.0, 4.3, -43.0)),
    ] {
        seg(batch, kit, &mats.steel, foot, saddle, 0.24);
        put(batch, &kit.cube, &mats.hull, foot - Vec3::Y * 0.2, Vec3::new(1.45, 0.50, 1.45), Quat::IDENTITY);
    }
}

fn station(batch: &mut Batch, kit: &Kit, mats: &ParkMats, art: &Art, meshes: &mut Assets<Mesh>) {
    let ip = Quat::IDENTITY;
    let box_at = |b: &mut Batch, mat: &Handle<StandardMaterial>, off, size| {
        put(b, &kit.cube, mat, STATION + off, size, ip)
    };
    // Open concourse under a suspended, angular canopy. The animated train
    // still uses its exact existing route under the roof.
    box_at(batch, &mats.structure, Vec3::new(0., 0.20, 2.2), Vec3::new(12.4, 0.40, 15.8));
    box_at(batch, &mats.steel, Vec3::new(0., 4.10, 0.), Vec3::new(12.2, 0.38, 12.4));
    box_at(batch, &mats.hull, Vec3::new(0., 4.27, 5.65), Vec3::new(11.9, 0.08, 1.24));
    for sx in [-1.0, 1.0] {
        for z in [-5.8, 5.8] {
            let x = sx * 5.68;
            box_at(batch, &mats.structure, Vec3::new(x, 2.2, z), Vec3::new(1.15, 4.4, 1.15));
            seg(batch, kit, &mats.hull, STATION + Vec3::new(x, 4.4, z), STATION + Vec3::new(x * 0.82, 9.78, z), 0.31);
            seg(batch, kit, &art.teal, STATION + Vec3::new(x + 0.24, 5.18, z + 0.28), STATION + Vec3::new(x * 0.82 + 0.24, 9.52, z + 0.28), 0.075);
        }
        for z in [-3.15, 3.15] {
            put(batch, &kit.cube, &art.enamel, STATION + Vec3::new(sx * 3.24, 10.46, z),
                Vec3::new(6.9, 0.30, 6.55), Quat::from_rotation_z(-sx * 0.155));
        }
        box_at(batch, &mats.steel, Vec3::new(sx * 6.31, 9.92, 0.), Vec3::new(0.37, 0.86, 13.0));
    }
    box_at(batch, &mats.hull, Vec3::new(0., 11.06, 0.), Vec3::new(0.54, 0.30, 13.0));
    box_at(batch, &mats.structure, Vec3::new(0., 9.79, 6.25), Vec3::new(11.8, 1.54, 0.55));
    box_at(batch, &mats.hull, Vec3::new(0., 10.50, 6.58), Vec3::new(12.4, 0.13, 0.44));
    box_at(batch, &art.teal, Vec3::new(0., 9.01, 6.59), Vec3::new(12.3, 0.20, 0.20));
    for i in 0..18 {
        let x = -5.57 + i as f32 * 0.66;
        box_at(batch, &mats.warm, Vec3::new(x, 9.12, 6.60), Vec3::new(0.46, 0.17, 0.20));
    }
    let panel = meshes.add(Rectangle::new(1.0, 1.0));
    put(batch, &panel, &art.sign, STATION + Vec3::new(0.0, 9.78, 6.56), Vec3::new(7.6, 1.37, 1.0), ip);
    put(batch, &panel, &art.sign, STATION + Vec3::new(6.59, 9.93, -2.1), Vec3::new(7.2, 1.23, 1.0), Quat::from_rotation_y(PI * 0.5));
    box_at(batch, &mats.structure, Vec3::new(6.50, 9.94, -2.1), Vec3::new(0.16, 1.35, 7.54));

    // Steps, stair guards and lane dividers give the platform a believable
    // entrance instead of a glowing box floating over the grass.
    for i in 0..11 {
        let y = 0.38 + i as f32 * 0.385;
        let z = 10.35 - i as f32 * 0.428;
        box_at(batch, &mats.steel, Vec3::new(3.5, y - 0.16, z), Vec3::new(3.4, 0.35, 0.54));
        box_at(batch, &mats.warm, Vec3::new(3.5, y, z + 0.26), Vec3::new(3.22, 0.025, 0.045));
    }
    for x in [1.62, 5.40] {
        seg(batch, kit, &mats.hull, STATION + Vec3::new(x, 1.08, 10.58), STATION + Vec3::new(x, 5.17, 5.91), 0.065);
        for (z, y) in [(10.48, 0.22), (8.4, 1.92), (6.1, 4.10)] {
            seg(batch, kit, &mats.hull, STATION + Vec3::new(x, y, z), STATION + Vec3::new(x, y + 0.94, z), 0.06);
        }
    }
    for x in [-5.05, -2.6, -0.15] {
        for z in [7.05, 9.45, 11.75] {
            box_at(batch, &mats.steel, Vec3::new(x, 0.63, z), Vec3::new(0.11, 1.14, 0.11));
            box_at(batch, &art.teal, Vec3::new(x, 1.23, z), Vec3::new(0.16, 0.05, 0.16));
        }
        seg(batch, kit, &mats.hull, STATION + Vec3::new(x, 1.10, 7.04), STATION + Vec3::new(x, 1.10, 11.75), 0.055);
    }
    for i in 0..6 {
        let x = if i < 3 { -3.83 } else { -1.41 };
        let z = 7.8 + (i % 3) as f32 * 1.38;
        let h = 1.0 + (i % 4) as f32 * 0.065;
        let mat = if i % 2 == 0 { &mats.cabin } else { &mats.structure };
        put(batch, &kit.cube, mat, STATION + Vec3::new(x, 0.78, z),
            Vec3::new(0.35, h, 0.24), Quat::from_rotation_y((i as f32 - 2.0) * 0.37));
        bulb(batch, kit, &mats.hull, STATION + Vec3::new(x, 0.91 + h * 0.5, z), 0.14);
    }
}

fn trains(commands: &mut Commands, kit: &Kit, mats: &ParkMats, art: &Art, meshes: &mut Assets<Mesh>) {
    let id = Quat::IDENTITY;
    let rounded = meshes.add(meshkit::chamfered_box(Vec3::ONE, 0.14));
    let hull = merged(meshes, &[
        (&rounded, tr(Vec3::new(0., 0.38, -0.06), Vec3::new(1.58, 0.62, 2.53), id)),
        (&rounded, tr(Vec3::new(0., 0.30, 1.35), Vec3::new(1.29, 0.43, 0.91), Quat::from_rotation_x(0.22))),
        (&rounded, tr(Vec3::new(0., 0.29, 1.83), Vec3::new(0.92, 0.34, 0.39), id)),
        (&rounded, tr(Vec3::new(0., 0.14, -1.33), Vec3::new(1.15, 0.33, 0.48), id)),
    ]);
    let mut interior = Vec::new();
    for z in [-0.74, 0.40] {
        for x in [-0.36, 0.36] {
            interior.push((&rounded, tr(Vec3::new(x, 0.87, z), Vec3::new(0.57, 0.58, 0.36), Quat::from_rotation_x(0.17))));
            interior.push((&kit.cyl, tr(Vec3::new(x * 1.64, -0.03, z), Vec3::new(0.22, 0.15, 0.22), Quat::from_rotation_z(PI * 0.5))));
        }
        interior.push((&kit.cyl, tr(Vec3::new(0., 1.03, z + 0.52), Vec3::new(0.043, 1.28, 0.043), Quat::from_rotation_z(PI * 0.5))));
        interior.push((&rounded, tr(Vec3::new(0., 0.15, z), Vec3::new(1.29, 0.27, 0.61), id)));
    }
    let interior = merged(meshes, &interior);
    let strips = merged(meshes, &[
        (&kit.cube, tr(Vec3::new(-0.84, 0.34, -0.04), Vec3::new(0.10, 0.17, 2.08), id)),
        (&kit.cube, tr(Vec3::new(0.84, 0.34, -0.04), Vec3::new(0.10, 0.17, 2.08), id)),
        (&kit.cube, tr(Vec3::new(0.0, 0.34, -1.43), Vec3::new(0.82, 0.14, 0.08), id)),
    ]);
    let lamps = merged(meshes, &[
        (&kit.cube, tr(Vec3::new(-0.33, 0.31, 2.02), Vec3::new(0.21, 0.082, 0.046), id)),
        (&kit.cube, tr(Vec3::new(0.33, 0.31, 2.02), Vec3::new(0.21, 0.082, 0.046), id)),
    ]);
    // One animated parent per car, not one sync system pass per material.
    for i in 0..4 {
        commands.spawn((CoasterCar(-(i as f32) * 2.9), Transform::default(), Visibility::default()))
            .with_children(|p| {
                p.spawn((Mesh3d(hull.clone()), MeshMaterial3d(art.enamel.clone()), Transform::IDENTITY));
                p.spawn((Mesh3d(interior.clone()), MeshMaterial3d(mats.structure.clone()), Transform::IDENTITY));
                p.spawn((Mesh3d(strips.clone()), MeshMaterial3d(art.teal.clone()), Transform::IDENTITY));
                p.spawn((Mesh3d(lamps.clone()), MeshMaterial3d(mats.warm.clone()), Transform::IDENTITY));
            });
    }
}

#[derive(Resource)]
pub(super) struct Chase {
    handles: [Handle<StandardMaterial>; coaster_chase::SECTORS],
    last: [u8; coaster_chase::SECTORS],
    next: f32,
}
pub(super) fn animate_chase(
    time: Res<Time>, music: Res<Music>, park: Res<ParkState>,
    mut chase: ResMut<Chase>, mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let now = time.elapsed_secs();
    if now < chase.next { return; }
    // Six static batches, at most ten sampled uniform updates per second.
    // Quantization elides unchanged material writes between samples.
    chase.next = now + 0.10;
    let levels = coaster_chase::levels(park.train_s, park.track_len,
        if music.silence {0.0} else {(music.festival_energy/100.0).clamp(0.0,1.0)});
    for (i, &level) in levels.iter().enumerate() {
        if chase.last[i] == level { continue; }
        let c = coaster_chase::color(level);
        if let Some(m) = crate::material_stream::animated_uniform_extra_mut(&mut materials, &chase.handles[i]) {
            m.base_color = Color::linear_rgb(c[0],c[1],c[2]);
            chase.last[i] = level;
        }
    }
    if crate::qa_value("coastertrace").as_deref() == Some("1") {
        info!("Coaster chase pose={:.4} length={:.4} levels={:?}",
            park.train_s, park.track_len, chase.last);
    }
}
pub(super) fn spawn(
    commands: &mut Commands,
    batch: &mut Batch,
    kit: &Kit,
    mats: &ParkMats,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    track: &[(Vec3, Quat)],
) {
    let art = art(materials, images);
    commands.spawn((Mesh3d(meshes.add(rails(track))), MeshMaterial3d(mats.hull.clone()), Transform::IDENTITY));
    track_dressing(batch, kit, mats, &art, track);
    station(batch, kit, mats, &art, meshes);
    trains(commands, kit, mats, &art, meshes);
    commands.insert_resource(Chase { handles: art.sectors, last: [0; coaster_chase::SECTORS], next: 0.0 });
}
