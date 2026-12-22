//! Four fixed, instanced side trusses. The same mount coordinates drive the
//! opaque projector housings and the live ribbon origins.
use super::*;

const TOWER_X: [f32; 2] = [43.5, 47.0];
const TOWER_Z: [f32; 2] = [1.0, 31.0];
const TOWER_HEIGHT: [f32; 2] = [24.0, 22.0];
const PORT_X: f32 = 0.96;
const PORT_Z: [f32; 3] = [-0.58, 0.0, 0.58];
const LASER_Y: f32 = 0.68;
const WASH_Y: f32 = -1.12;
const BLADE_Y: f32 = -2.35;
const GROUND_Y: f32 = 1.72;

pub(super) fn laser_port(side: f32, station: usize, lens: usize) -> Vec3 {
    port(side, station, LASER_Y, PORT_Z[lens])
}

pub(super) fn wash_port(side: f32, station: usize) -> Vec3 {
    port(side, station, WASH_Y, 0.0)
}

pub(super) fn blade_port(side: f32) -> Vec3 {
    port(side, 0, BLADE_Y, 0.0)
}

pub(super) fn ground_port(side: f32, station: usize) -> Vec3 {
    port(side, station, GROUND_Y - TOWER_HEIGHT[station], 0.0)
}

fn port(side: f32, station: usize, dy: f32, dz: f32) -> Vec3 {
    Vec3::new(
        side * (TOWER_X[station] - PORT_X),
        TOWER_HEIGHT[station] + dy,
        TOWER_Z[station] + dz,
    )
}

#[derive(Default)]
struct TowerMesh {
    pos: Vec<[f32; 3]>,
    norm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl TowerMesh {
    fn box_at(&mut self, center: Vec3, size: Vec3, rotation: Quat, color: [f32; 3]) {
        for (normal, u, v, shade) in [
            (Vec3::X, Vec3::Y, Vec3::Z, 0.80),
            (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z, 0.87),
            (Vec3::Y, Vec3::Z, Vec3::X, 1.0),
            (Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X, 0.64),
            (Vec3::Z, Vec3::X, Vec3::Y, 0.97),
            (Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y, 0.73),
        ] {
            let i = self.pos.len() as u32;
            for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                self.pos
                    .push((center + rotation * ((normal + s * u + t * v) * size * 0.5)).to_array());
                self.norm.push((rotation * normal).to_array());
                self.col
                    .push([color[0] * shade, color[1] * shade, color[2] * shade, 1.0]);
            }
            self.idx
                .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
        }
    }
    fn beam(&mut self, a: Vec3, b: Vec3, width: f32, color: [f32; 3]) {
        let dir = b - a;
        self.box_at(
            (a + b) * 0.5,
            Vec3::new(width, dir.length(), width),
            Quat::from_rotation_arc(Vec3::Y, dir.normalize()),
            color,
        );
    }
    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.norm);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_indices(Indices::U32(self.idx));
        mesh
    }
}

fn tower_mesh(h: f32) -> Mesh {
    const DARK: [f32; 3] = [0.027, 0.040, 0.060];
    const STEEL: [f32; 3] = [0.11, 0.15, 0.20];
    const BRACE: [f32; 3] = [0.066, 0.088, 0.12];
    const BRASS: [f32; 3] = [0.45, 0.235, 0.055];
    const AMBER: [f32; 3] = [1.1, 0.46, 0.095];
    const COLD: [f32; 3] = [0.22, 0.74, 1.25];
    const WHITE: [f32; 3] = [0.88, 0.82, 0.66];
    let mut m = TowerMesh::default();
    let cube = Quat::IDENTITY;
    m.box_at(
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(3.3, 0.44, 3.0),
        cube,
        DARK,
    );
    m.box_at(
        Vec3::new(0.0, 0.60, 0.0),
        Vec3::new(2.4, 0.34, 2.2),
        cube,
        BRASS,
    );
    let ring = |y: f32| {
        let r = 1.13 - 0.35 * (y / h).clamp(0.0, 1.0);
        [
            Vec3::new(-r, y, -r),
            Vec3::new(r, y, -r),
            Vec3::new(r, y, r),
            Vec3::new(-r, y, r),
        ]
    };
    let base = ring(0.69);
    let top = ring(h);
    for k in 0..4 {
        m.beam(base[k], top[k], 0.17, STEEL);
    }
    for level in 0..6 {
        let low = ring(0.71 + (h - 0.71) * level as f32 / 6.0);
        let high = ring(0.71 + (h - 0.71) * (level + 1) as f32 / 6.0);
        for corner in 0..4 {
            let next = (corner + 1) % 4;
            m.beam(high[corner], high[next], 0.12, BRASS);
            m.beam(low[corner], high[next], 0.11, BRACE);
            m.beam(low[next], high[corner], 0.085, STEEL);
        }
    }
    m.box_at(Vec3::Y * (h + 0.06), Vec3::new(2.5, 0.34, 2.50), cube, DARK);
    m.box_at(
        Vec3::Y * (h + 0.27),
        Vec3::new(2.22, 0.09, 2.20),
        cube,
        BRASS,
    );
    for side in [-1.0, 1.0] {
        for z in PORT_Z {
            m.box_at(
                Vec3::new(side * 0.63, h + LASER_Y, z),
                Vec3::new(0.58, 0.46, 0.44),
                cube,
                DARK,
            );
            m.box_at(
                Vec3::new(side * 0.93, h + LASER_Y, z),
                Vec3::new(0.08, 0.27, 0.26),
                cube,
                COLD,
            );
        }
        m.box_at(
            Vec3::new(side * 0.63, h + WASH_Y, 0.0),
            Vec3::new(0.60, 0.68, 0.88),
            cube,
            DARK,
        );
        m.box_at(
            Vec3::new(side * 0.93, h + WASH_Y, 0.0),
            Vec3::new(0.08, 0.38, 0.56),
            cube,
            WHITE,
        );
        // Individual floor aperture; the surrounding truss is still a single mesh.
        m.box_at(
            Vec3::new(side * 0.67, GROUND_Y, 0.0),
            Vec3::new(0.61, 0.52, 0.66),
            cube,
            DARK,
        );
        m.box_at(
            Vec3::new(side * 0.93, GROUND_Y, 0.0),
            Vec3::new(0.08, 0.28, 0.44),
            cube,
            COLD,
        );
        if h == TOWER_HEIGHT[0] {
            m.box_at(
                Vec3::new(side * 0.63, h + BLADE_Y, 0.0),
                Vec3::new(0.60, 0.56, 0.74),
                cube,
                DARK,
            );
            m.box_at(
                Vec3::new(side * 0.93, h + BLADE_Y, 0.0),
                Vec3::new(0.08, 0.26, 0.48),
                cube,
                COLD,
            );
        }
        for z in [-0.81, 0.81] {
            m.box_at(
                Vec3::new(side * 0.77, h + 0.38, z),
                Vec3::new(0.13, 0.11, 0.17),
                cube,
                AMBER,
            );
        }
        for k in 0..4 {
            let y = 2.2 + k as f32 * 1.23;
            m.box_at(
                Vec3::new(0.0, y, side * 1.075),
                Vec3::new(0.64, 0.12, 0.11),
                cube,
                AMBER,
            );
        }
    }
    m.box_at(
        Vec3::new(0.0, h + 1.0, 0.0),
        Vec3::new(1.65, 0.15, 1.85),
        cube,
        BRASS,
    );
    m.finish()
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mat = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    for station in 0..2 {
        let mesh = meshes.add(tower_mesh(TOWER_HEIGHT[station]));
        for side in [-1.0, 1.0] {
            commands.spawn((
                Name::new("Laser tower / side rig"),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                bevy::light::NotShadowCaster,
                Transform::from_xyz(side * TOWER_X[station], 0.0, TOWER_Z[station]),
            ));
        }
    }
}
