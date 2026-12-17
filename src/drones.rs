
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use std::f32::consts::{PI, TAU};
use crate::light::FieldColors;
use crate::music::Music;
const N: usize = 640;
const SPARKS: usize = 240;
const SKY: Vec3 = Vec3::new(58.0, 63.0, -96.0);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Formation {
    Festival,
    Gabriel,
    Drop,
    Planet,
    Star,
    Moon,
    BlackHole,
    Wave,
    Heart,
    Note,
    Constellation,
}
impl Formation {
    const ALL: [Formation; 11] = [
        Formation::Festival, Formation::Gabriel, Formation::Drop,
        Formation::Planet, Formation::Star, Formation::Moon,
        Formation::BlackHole, Formation::Wave, Formation::Heart,
        Formation::Note, Formation::Constellation,
    ];
    fn idx(self) -> usize {
        Formation::ALL.iter().position(|f| *f == self).unwrap_or(0)
    }
    fn is_word(self) -> bool {
        matches!(self, Formation::Festival | Formation::Gabriel | Formation::Drop)
    }
    
    fn width(self) -> f32 {
        match self {
            Formation::Festival | Formation::Gabriel => 74.0,
            Formation::Drop => 54.0,
            Formation::Wave => 68.0,
            Formation::Constellation => 72.0,
            _ => 50.0,
        }
    }
    fn from_qa(s: &str) -> Option<Self> {
        Some(match s {
            "festival" => Formation::Festival,
            "gabriel" => Formation::Gabriel,
            "drop" => Formation::Drop,
            "planet" => Formation::Planet,
            "star" => Formation::Star,
            "moon" => Formation::Moon,
            "bh" => Formation::BlackHole,
            "wave" => Formation::Wave,
            "heart" => Formation::Heart,
            "note" => Formation::Note,
            "constellation" => Formation::Constellation,
            _ => return None,
        })
    }
}
fn hash01(n: f32) -> f32 {
    let x = (n * 127.1).sin() * 43758.547;
    x - x.floor()
}
fn arc(cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32, rot: f32) -> Vec<Vec2> {
    let steps = 48;
    let (s, c) = rot.sin_cos();
    (0..=steps)
        .map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / steps as f32).to_radians();
            let p = Vec2::new(a.cos() * rx, a.sin() * ry);
            Vec2::new(cx + p.x * c - p.y * s, cy + p.x * s + p.y * c)
        })
        .collect()
}
fn line(a: Vec2, b: Vec2) -> Vec<Vec2> {
    vec![a, b]
}
fn glyph(ch: char) -> Vec<Vec<Vec2>> {
    let v = |x: f32, y: f32| Vec2::new(x, y);
    match ch {
        'F' => vec![
            vec![v(0.0, 0.0), v(0.0, 1.0), v(0.58, 1.0)],
            line(v(0.0, 0.52), v(0.46, 0.52)),
        ],
        'E' => vec![
            vec![v(0.56, 1.0), v(0.0, 1.0), v(0.0, 0.0), v(0.56, 0.0)],
            line(v(0.0, 0.52), v(0.44, 0.52)),
        ],
        'S' => vec![vec![
            v(0.55, 0.86), v(0.40, 0.99), v(0.17, 0.96), v(0.05, 0.80),
            v(0.12, 0.64), v(0.42, 0.50), v(0.55, 0.36), v(0.50, 0.16),
            v(0.32, 0.03), v(0.10, 0.05), v(0.02, 0.15),
        ]],
        'T' => vec![
            line(v(0.0, 1.0), v(0.62, 1.0)),
            line(v(0.31, 1.0), v(0.31, 0.0)),
        ],
        'I' => vec![
            line(v(0.31, 0.0), v(0.31, 1.0)),
            line(v(0.12, 1.0), v(0.50, 1.0)),
            line(v(0.12, 0.0), v(0.50, 0.0)),
        ],
        'V' => vec![vec![v(0.0, 1.0), v(0.31, 0.0), v(0.62, 1.0)]],
        'A' => vec![
            vec![v(0.0, 0.0), v(0.31, 1.0), v(0.62, 0.0)],
            line(v(0.145, 0.38), v(0.475, 0.38)),
        ],
        'L' => vec![vec![v(0.0, 1.0), v(0.0, 0.0), v(0.56, 0.0)]],
        'G' => {
            let mut outer = arc(0.31, 0.5, 0.30, 0.5, 52.0, 332.0, 0.0);
            outer.push(v(0.60, 0.42));
            vec![outer, vec![v(0.33, 0.42), v(0.60, 0.42), v(0.60, 0.16)]]
        }
        'B' => vec![
            line(v(0.0, 0.0), v(0.0, 1.0)),
            {
                let mut s = vec![v(0.0, 1.0), v(0.30, 1.0)];
                s.extend(arc(0.30, 0.76, 0.24, 0.24, 90.0, -90.0, 0.0));
                s.push(v(0.0, 0.52));
                s
            },
            {
                let mut s = vec![v(0.0, 0.52), v(0.34, 0.52)];
                s.extend(arc(0.34, 0.26, 0.26, 0.26, 90.0, -90.0, 0.0));
                s.push(v(0.0, 0.0));
                s
            },
        ],
        'R' => vec![
            line(v(0.0, 0.0), v(0.0, 1.0)),
            {
                let mut s = vec![v(0.0, 1.0), v(0.30, 1.0)];
                s.extend(arc(0.30, 0.75, 0.25, 0.25, 90.0, -90.0, 0.0));
                s.push(v(0.0, 0.5));
                s
            },
            line(v(0.28, 0.5), v(0.58, 0.0)),
        ],
        'D' => vec![
            line(v(0.0, 0.0), v(0.0, 1.0)),
            {
                let mut s = vec![v(0.0, 1.0)];
                s.extend(arc(0.0, 0.5, 0.58, 0.5, 90.0, -90.0, 0.0));
                s
            },
        ],
        'O' => vec![arc(0.31, 0.5, 0.31, 0.5, 0.0, 360.0, 0.0)],
        'P' => vec![
            line(v(0.0, 0.0), v(0.0, 1.0)),
            {
                let mut s = vec![v(0.0, 1.0), v(0.30, 1.0)];
                s.extend(arc(0.30, 0.74, 0.26, 0.26, 90.0, -90.0, 0.0));
                s.push(v(0.0, 0.48));
                s
            },
        ],
        _ => vec![],
    }
}
fn word_strokes(word: &str) -> Vec<Vec<Vec2>> {
    let advance = 0.80;
    let total = word.chars().count() as f32 * advance - 0.18;
    let scale = 2.0 / total;
    let mut out = Vec::new();
    for (i, ch) in word.chars().enumerate() {
        let ox = i as f32 * advance;
        for stroke in glyph(ch) {
            out.push(
                stroke
                    .iter()
                    .map(|p| Vec2::new((p.x + ox) * scale - 1.0, (p.y - 0.5) * scale))
                    .collect(),
            );
        }
    }
    out
}
fn sparkle(cx: f32, cy: f32, r: f32) -> Vec<Vec<Vec2>> {
    vec![
        line(Vec2::new(cx - r, cy), Vec2::new(cx + r, cy)),
        line(Vec2::new(cx, cy - r), Vec2::new(cx, cy + r)),
    ]
}
fn shape_strokes(f: Formation) -> Vec<Vec<Vec2>> {
    match f {
        Formation::Festival => word_strokes("FESTIVAL"),
        Formation::Gabriel => word_strokes("GABRIEL"),
        Formation::Drop => word_strokes("DROP"),
        Formation::Planet => {
            let mut s = vec![
                arc(0.0, 0.02, 0.50, 0.50, 0.0, 360.0, 0.0),
                arc(0.0, 0.02, 0.98, 0.30, 0.0, 360.0, -0.32),
                arc(0.80, 0.46, 0.10, 0.10, 0.0, 360.0, 0.0),
            ];
            s.extend(sparkle(-0.82, 0.48, 0.07));
            s.extend(sparkle(0.62, -0.50, 0.055));
            s
        }
        Formation::Star => {
            let mut outer = Vec::new();
            for i in 0..=10 {
                let a = PI / 2.0 + i as f32 * PI / 5.0;
                let r = if i % 2 == 0 { 0.62 } else { 0.26 };
                outer.push(Vec2::new(a.cos() * r, a.sin() * r));
            }
            let mut s = vec![outer, arc(0.0, 0.0, 0.13, 0.13, 0.0, 360.0, 0.0)];
            s.extend(sparkle(-0.85, 0.42, 0.06));
            s.extend(sparkle(0.85, -0.40, 0.06));
            s
        }
        Formation::Moon => {
            let mut crescent = arc(-0.05, 0.0, 0.55, 0.60, 58.0, 302.0, 0.0);
            
            crescent.extend(arc(0.20, 0.0, 0.44, 0.52, 302.0, 58.0, 0.0));
            let mut s = vec![crescent];
            s.extend(sparkle(0.55, 0.38, 0.09));
            s.extend(sparkle(0.72, -0.28, 0.065));
            s.extend(sparkle(0.38, -0.52, 0.05));
            s
        }
        Formation::BlackHole => vec![
            arc(0.0, 0.0, 0.30, 0.30, 0.0, 360.0, 0.0),
            arc(0.0, 0.0, 0.40, 0.40, 0.0, 360.0, 0.0),
            arc(0.0, 0.0, 0.98, 0.27, 0.0, 360.0, -0.20),
            arc(0.0, 0.02, 0.52, 0.56, 18.0, 162.0, 0.0),
            arc(0.0, -0.02, 0.52, 0.56, 198.0, 342.0, 0.0),
        ],
        Formation::Wave => {
            let heights = [
                0.30, 0.48, 0.72, 0.55, 0.92, 0.66, 1.10, 0.78, 0.58, 0.96, 0.64, 0.44, 0.28,
            ];
            heights
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    let x = -0.92 + i as f32 * (1.84 / 12.0);
                    line(Vec2::new(x, -h * 0.5), Vec2::new(x, h * 0.5))
                })
                .collect()
        }
        Formation::Heart => {
            let heart = |scale: f32, dy: f32| -> Vec<Vec2> {
                (0..=72)
                    .map(|i| {
                        let t = i as f32 / 72.0 * TAU;
                        let x = 16.0 * t.sin().powi(3);
                        let y = 13.0 * t.cos()
                            - 5.0 * (2.0 * t).cos()
                            - 2.0 * (3.0 * t).cos()
                            - (4.0 * t).cos();
                        Vec2::new(x / 17.0 * scale, (y / 17.0 - 0.06) * scale + dy)
                    })
                    .collect()
            };
            vec![heart(0.95, 0.0), heart(0.58, -0.02)]
        }
        Formation::Note => {
            let head = |cx: f32, cy: f32| arc(cx, cy, 0.17, 0.12, 0.0, 360.0, -0.35);
            vec![
                head(-0.42, -0.38),
                head(0.38, -0.24),
                line(Vec2::new(-0.27, -0.34), Vec2::new(-0.27, 0.52)),
                line(Vec2::new(0.53, -0.20), Vec2::new(0.53, 0.66)),
                vec![
                    Vec2::new(-0.27, 0.52),
                    Vec2::new(0.53, 0.66),
                    Vec2::new(0.53, 0.50),
                    Vec2::new(-0.27, 0.36),
                    Vec2::new(-0.27, 0.52),
                ],
            ]
        }
        Formation::Constellation => {
            
            let nodes: [(f32, f32); 9] = [
                (-0.88, -0.28), (-0.62, 0.18), (-0.38, -0.06), (-0.14, 0.34),
                (0.08, 0.02), (0.30, -0.30), (0.52, 0.22), (0.74, -0.02),
                (0.92, 0.36),
            ];
            let mut s = Vec::new();
            for w in nodes.windows(2) {
                s.push(line(Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1)));
            }
            s.push(line(Vec2::new(-0.38, -0.06), Vec2::new(0.08, 0.02)));
            s.push(line(Vec2::new(0.08, 0.02), Vec2::new(0.52, 0.22)));
            for (x, y) in nodes {
                s.push(arc(x, y, 0.045, 0.045, 0.0, 360.0, 0.0));
            }
            s
        }
    }
}
fn resample(strokes: &[Vec<Vec2>], n: usize) -> Vec<Vec2> {
    let mut segs: Vec<(Vec2, Vec2, f32)> = Vec::new();
    let mut total = 0.0f32;
    for stroke in strokes {
        for w in stroke.windows(2) {
            let len = w[0].distance(w[1]);
            if len > 1e-5 {
                segs.push((w[0], w[1], len));
                total += len;
            }
        }
    }
    if total <= 0.0 || segs.is_empty() {
        return (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * TAU;
                Vec2::new(a.cos() * 0.5, a.sin() * 0.5)
            })
            .collect();
    }
    let step = total / n as f32;
    let mut out = Vec::with_capacity(n);
    let mut acc = 0.0f32;
    let mut next = 0.0f32;
    for (a, b, len) in &segs {
        while next <= acc + len && out.len() < n {
            let t = ((next - acc) / len).clamp(0.0, 1.0);
            out.push(a.lerp(*b, t));
            next += step;
        }
        acc += len;
    }
    while out.len() < n {
        out.push(*out.last().unwrap_or(&Vec2::ZERO));
    }
    out
}
fn formation_points(f: Formation) -> Vec<Vec2> {
    resample(&shape_strokes(f), N)
}
fn swarm_points_into(seed: u64, out: &mut [Vec2]) {
    for (i, p) in out.iter_mut().enumerate() {
        let h1 = hash01(i as f32 * 3.7 + (seed % 997) as f32);
        let h2 = hash01(i as f32 * 9.1 + (seed % 389) as f32);
        let a = h1 * TAU;
        let r = h2.sqrt();
        *p = Vec2::new(a.cos() * r * 1.05, a.sin() * r * 0.52);
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Hidden,
    Rising,
    Hold,
    Leaving,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mood {
    Energetic,
    Groove,
    Calm,
}
struct Drone {
    vel: Vec3,
    local: Vec2,
    pad: Vec3,
    seed: f32,
    size: f32,
    delay_until: f32,
    morph_dist: f32,
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
}
struct Spark {
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    pos: Vec3,
    scale: f32,
}
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum FusedLayer {
    Drones,
    Sparks,
}
#[derive(Resource)]
struct DroneSwarm {
    drones: Vec<Drone>,
    sparks: Vec<Spark>,
    drone_meshes: [Handle<Mesh>; 4],
    spark_meshes: [Handle<Mesh>; 3],
    drone_members: [Vec<usize>; 4],
    spark_members: [Vec<usize>; 3],
    base_drone: Vec<[f32; 3]>,
    base_spark: Vec<[f32; 3]>,
    formations: [Vec<Vec2>; 11],
    scratch_pts: Vec<Vec2>,
    scratch_order: Vec<(f32, f32, usize)>,
    scratch_target: Vec<Vec2>,
    qa_from: Vec<Vec2>,
    sparks_were_alive: bool,
}
impl DroneSwarm {
    fn load_formation(&mut self, f: Formation) {
        let idx = f.idx();
        for i in 0..N {
            self.scratch_pts[i] = self.formations[idx][i];
        }
    }
    fn load_swarm(&mut self, seed: u64) {
        swarm_points_into(seed, &mut self.scratch_pts);
    }
}
#[derive(Resource)]
struct DroneMats {
    buckets: [Handle<StandardMaterial>; 4],
    sparks: [Handle<StandardMaterial>; 3],
    last: [[f32; 3]; 7],
}
#[derive(Resource)]
pub(crate) struct DroneShow {
    phase: Phase,
    manual: bool,
    side: f32,
    center: Vec3,
    width: f32,
    formation: Formation,
    form_since_beat: f32,
    formations_left: i32,
    phase_since: f32,
    leaving_stage: u8,
    swarm: bool,
    brightness: f32,
    flash: f32,
    last_end_beat: f32,
    next_auto_beat: f32,
    first_beat: Option<f32>,
    last_bar_checked: i64,
    fw_cooldown_beat: f32,
    pending_volley: bool,
    word_cycle: usize,
    rng: u64,
    qa: bool,
    qa_last: String,
}
impl Default for DroneShow {
    fn default() -> Self {
        Self {
            phase: Phase::Hidden,
            manual: false,
            side: 1.0,
            center: SKY,
            width: 60.0,
            formation: Formation::Planet,
            form_since_beat: 0.0,
            formations_left: 0,
            phase_since: 0.0,
            leaving_stage: 0,
            swarm: false,
            brightness: 0.0,
            flash: 1.0,
            last_end_beat: -1000.0,
            next_auto_beat: -1000.0,
            first_beat: None,
            last_bar_checked: i64::MIN,
            fw_cooldown_beat: -1000.0,
            pending_volley: false,
            word_cycle: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            qa: false,
            qa_last: String::new(),
        }
    }
}
impl DroneShow {
    
    pub(crate) fn camera_status(&self) -> (bool, f32, Vec3) {
        (
            matches!(self.phase, Phase::Rising | Phase::Hold) && self.brightness > 0.03,
            self.side,
            self.center,
        )
    }
    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
    fn mood(music: &Music) -> Mood {
        match music.musical_state.as_str() {
            "DROP" | "HIGH_ENERGY" | "BUILDUP" => Mood::Energetic,
            "BREAKDOWN" | "LOW_ENERGY" | "INTRO" | "IDLE" | "OUTRO" => Mood::Calm,
            _ => {
                if music.festival_energy > 78.0 {
                    Mood::Energetic
                } else if music.festival_energy < 32.0 {
                    Mood::Calm
                } else {
                    Mood::Groove
                }
            }
        }
    }
    fn pick(&mut self, mood: Mood) -> Formation {
        let pool: &[Formation] = match mood {
            Mood::Energetic => &[
                Formation::Festival, Formation::Wave, Formation::Star,
                Formation::Gabriel, Formation::Planet, Formation::Note,
                Formation::Drop,
            ],
            Mood::Groove => &[
                Formation::Planet, Formation::Festival, Formation::Heart,
                Formation::Wave, Formation::Constellation, Formation::Star,
                Formation::Gabriel, Formation::BlackHole, Formation::Note,
            ],
            Mood::Calm => &[
                Formation::Moon, Formation::Constellation, Formation::Heart,
                Formation::Planet, Formation::BlackHole, Formation::Gabriel,
            ],
        };
        for _ in 0..6 {
            let f = pool[(self.rand() * pool.len() as f32) as usize % pool.len()];
            if f != self.formation {
                return f;
            }
        }
        pool[0]
    }
    fn next_word(&mut self) -> Formation {
        let words = [Formation::Festival, Formation::Gabriel, Formation::Drop];
        let w = words[self.word_cycle % words.len()];
        self.word_cycle += 1;
        w
    }
}
pub struct DronesPlugin;
impl Plugin for DronesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DroneShow>()
            .add_systems(Startup, spawn_drones)
            .add_systems(
                Update,
                (drones_update, sparks_update)
                    .chain()
                    .after(crate::music::update_music),
            );
    }
}
fn additive_mat() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.0, 0.0, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    }
}
fn template_parts(mesh: &Mesh) -> (Vec<[f32; 3]>, Vec<u32>) {
    let pos = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => Vec::new(),
    };
    let idx = match mesh.indices() {
        Some(Indices::U32(v)) => v.clone(),
        Some(Indices::U16(v)) => v.iter().map(|i| *i as u32).collect(),
        None => Vec::new(),
    };
    (pos, idx)
}
fn fused_mesh(
    base: &[[f32; 3]],
    base_idx: &[u32],
    count: usize,
    place: impl Fn(usize) -> (Vec3, f32),
) -> Mesh {
    let v = base.len();
    debug_assert!(count * v < u16::MAX as usize);
    let mut pos = Vec::with_capacity(count * v);
    let mut norm = Vec::with_capacity(count * v);
    let mut idx = Vec::with_capacity(count * base_idx.len());
    for i in 0..count {
        let (c, sc) = place(i);
        for b in base {
            pos.push([
                c.x + b[0] * sc,
                c.y + b[1] * sc,
                c.z + b[2] * sc,
            ]);
            norm.push(*b);
        }
        let off = (i * v) as u16;
        idx.extend(base_idx.iter().map(|j| off + *j as u16));
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, norm);
    m.insert_indices(Indices::U16(idx));
    m
}
fn spawn_drones(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let buckets = [
        materials.add(additive_mat()),
        materials.add(additive_mat()),
        materials.add(additive_mat()),
        materials.add(additive_mat()),
    ];
    let spark_mats = [
        materials.add(additive_mat()),
        materials.add(additive_mat()),
        materials.add(additive_mat()),
    ];
    commands.insert_resource(DroneMats {
        buckets: buckets.clone(),
        sparks: spark_mats.clone(),
        last: [[-1.0; 3]; 7],
    });
    
    let mut drones: Vec<Drone> = Vec::with_capacity(N);
    let mut drone_members: [Vec<usize>; 4] = Default::default();
    for i in 0..N {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let k = (i / 2) as f32;
        let col = k % 32.0;
        let row = (k / 32.0).floor();
        let pad = Vec3::new(
            side * (30.0 + col * 0.85),
            1.2 + hash01(i as f32 * 1.3) * 0.8,
            -68.0 - row * 0.85,
        );
        let bucket = match i % 20 {
            0..=10 => 0,  
            11..=14 => 1, 
            15..=17 => 2, 
            _ => 3,        
        };
        drone_members[bucket].push(i);
        let size = 0.28 + hash01(i as f32 * 3.1) * 0.14;
        drones.push(Drone {
            vel: Vec3::ZERO,
            local: Vec2::ZERO,
            pad,
            seed: hash01(i as f32 * 7.9 + 3.0),
            size,
            delay_until: 0.0,
            morph_dist: 0.0,
            pos: pad,
            rot: Quat::IDENTITY,
            scale: Vec3::splat(size),
        });
    }
    let mut sparks: Vec<Spark> = Vec::with_capacity(SPARKS);
    let mut spark_members: [Vec<usize>; 3] = Default::default();
    for i in 0..SPARKS {
        spark_members[i % 3].push(i);
        sparks.push(Spark {
            vel: Vec3::ZERO,
            life: 0.0,
            max_life: 1.0,
            size: 0.13 + hash01(i as f32 * 5.3) * 0.08,
            pos: Vec3::new(0.0, -20.0, 0.0),
            scale: 0.0,
        });
    }
    
    let (base_drone, drone_idx) = template_parts(&Sphere::new(1.0).mesh().uv(6, 4));
    let (base_spark, spark_idx) = template_parts(&Sphere::new(1.0).mesh().uv(5, 4));
    let drone_meshes: [Handle<Mesh>; 4] = std::array::from_fn(|b| {
        let members = &drone_members[b];
        meshes.add(fused_mesh(&base_drone, &drone_idx, members.len(), |slot| {
            let d = &drones[members[slot]];
            (d.pos, d.size)
        }))
    });
    let spark_meshes: [Handle<Mesh>; 3] = std::array::from_fn(|b| {
        meshes.add(fused_mesh(
            &base_spark,
            &spark_idx,
            spark_members[b].len(),
            |_| (Vec3::new(0.0, -20.0, 0.0), 0.0),
        ))
    });
    
    
    for b in 0..4 {
        commands.spawn((
            FusedLayer::Drones,
            Mesh3d(drone_meshes[b].clone()),
            MeshMaterial3d(buckets[b].clone()),
            Transform::default(),
            Visibility::Hidden,
            NoFrustumCulling,
        ));
    }
    for b in 0..3 {
        commands.spawn((
            FusedLayer::Sparks,
            Mesh3d(spark_meshes[b].clone()),
            MeshMaterial3d(spark_mats[b].clone()),
            Transform::default(),
            Visibility::Hidden,
            NoFrustumCulling,
        ));
    }
    commands.insert_resource(DroneSwarm {
        drones,
        sparks,
        drone_meshes,
        spark_meshes,
        drone_members,
        spark_members,
        base_drone,
        base_spark,
        formations: std::array::from_fn(|i| formation_points(Formation::ALL[i])),
        scratch_pts: vec![Vec2::ZERO; N],
        scratch_order: Vec::with_capacity(N),
        scratch_target: vec![Vec2::ZERO; N],
        qa_from: vec![Vec2::ZERO; N],
        sparks_were_alive: false,
    });
}
fn write_drone_meshes(swarm: &DroneSwarm, meshes: &mut Assets<Mesh>) {
    let v = swarm.base_drone.len();
    for b in 0..4 {
        let Some(mut mesh) = meshes.get_mut(&swarm.drone_meshes[b]) else {
            continue;
        };
        if let Some(VertexAttributeValues::Float32x3(out)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (slot, &di) in swarm.drone_members[b].iter().enumerate() {
                let d = &swarm.drones[di];
                let m = Mat3::from_quat(d.rot);
                let dst = &mut out[slot * v..(slot + 1) * v];
                for (j, base) in swarm.base_drone.iter().enumerate() {
                    dst[j] = (d.pos + m * (Vec3::from(*base) * d.scale)).into();
                }
            }
        }
        if let Some(VertexAttributeValues::Float32x3(out)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            for (slot, &di) in swarm.drone_members[b].iter().enumerate() {
                let m = Mat3::from_quat(swarm.drones[di].rot);
                let dst = &mut out[slot * v..(slot + 1) * v];
                for (j, base) in swarm.base_drone.iter().enumerate() {
                    dst[j] = (m * Vec3::from(*base)).into();
                }
            }
        }
    }
}
fn write_spark_meshes(swarm: &DroneSwarm, meshes: &mut Assets<Mesh>) {
    let v = swarm.base_spark.len();
    for b in 0..3 {
        let Some(mut mesh) = meshes.get_mut(&swarm.spark_meshes[b]) else {
            continue;
        };
        if let Some(VertexAttributeValues::Float32x3(out)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (slot, &si) in swarm.spark_members[b].iter().enumerate() {
                let sp = &swarm.sparks[si];
                let dst = &mut out[slot * v..(slot + 1) * v];
                for (j, base) in swarm.base_spark.iter().enumerate() {
                    dst[j] = (sp.pos + Vec3::from(*base) * sp.scale).into();
                }
            }
        }
    }
}
fn set_layer_visibility(
    fused: &mut Query<(&FusedLayer, &mut Visibility)>,
    layer: FusedLayer,
    visible: bool,
) {
    let want = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (l, mut vis) in fused.iter_mut() {
        if *l == layer && *vis != want {
            *vis = want;
        }
    }
}
fn assign_targets(show: &DroneShow, swarm: &mut DroneSwarm, now: f32) {
    swarm.scratch_pts.sort_by(|a, b| {
        let ka = (a.y.atan2(a.x), a.length());
        let kb = (b.y.atan2(b.x), b.length());
        ka.0.partial_cmp(&kb.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    swarm.scratch_order.clear();
    for (i, d) in swarm.drones.iter().enumerate() {
        swarm
            .scratch_order
            .push((d.local.y.atan2(d.local.x), d.local.length(), i));
    }
    swarm.scratch_order.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    for (rank, &(_, _, di)) in swarm.scratch_order.iter().enumerate() {
        swarm.scratch_target[di] = swarm.scratch_pts[rank.min(N - 1)];
    }
    for i in 0..N {
        let target = swarm.scratch_target[i];
        let d = &mut swarm.drones[i];
        d.local = target;
        let world = show.center + Vec3::new(d.local.x, d.local.y, 0.0) * (show.width * 0.5);
        d.morph_dist = d.pos.distance(world);
        d.delay_until = now + d.local.length() * 0.55 + d.seed * 0.35;
    }
}
fn start_show(
    show: &mut DroneShow,
    swarm: &mut DroneSwarm,
    music: &Music,
    manual: bool,
    now: f32,
) {
    show.manual = manual;
    show.side = -show.side;
    show.center = Vec3::new(SKY.x * show.side, SKY.y, SKY.z);
    show.swarm = false;
    show.leaving_stage = 0;
    let mood = DroneShow::mood(music);
    show.formation = match music.musical_state.as_str() {
        "DROP" => show.next_word(),
        "BUILDUP" => Formation::Planet,
        _ => show.pick(mood),
    };
    show.width = show.formation.width();
    show.center.x = show.side * (SKY.x + if show.formation.is_word() { 9.0 } else { 0.0 });
    show.center.y = SKY.y + if show.formation.is_word() { 2.0 } else { 0.0 };
    show.formations_left = if manual {
        i32::MAX / 2
    } else {
        3 + (show.rand() * 3.0) as i32
    };
    show.form_since_beat = music.beat_total;
    show.phase = Phase::Rising;
    show.phase_since = now;
    swarm.load_formation(show.formation);
    assign_targets(show, swarm, now);
}
fn end_show(show: &mut DroneShow, swarm: &mut DroneSwarm, now: f32) {
    show.phase = Phase::Leaving;
    show.leaving_stage = 0;
    show.phase_since = now;
    show.manual = false;
    show.swarm = true;
    swarm.load_swarm(show.rng);
    assign_targets(show, swarm, now);
}
fn morph_to(
    show: &mut DroneShow,
    swarm: &mut DroneSwarm,
    f: Formation,
    music: &Music,
    now: f32,
) {
    show.formation = f;
    show.width = f.width();
    show.center.x = show.side * (SKY.x + if f.is_word() { 9.0 } else { 0.0 });
    show.center.y = SKY.y + if f.is_word() { 2.0 } else { 0.0 };
    show.form_since_beat = music.beat_total;
    show.swarm = false;
    swarm.load_formation(f);
    assign_targets(show, swarm, now);
}
fn drones_update(
    time: Res<Time>,
    music: Res<Music>,
    field: Res<FieldColors>,
    keys: Res<ButtonInput<KeyCode>>,
    mut show: ResMut<DroneShow>,
    mut swarm: ResMut<DroneSwarm>,
    mut mats: ResMut<DroneMats>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fused: Query<(&FusedLayer, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let beat = music.beat_total;
    
    let qa_now = crate::qa_value("drones").unwrap_or_default();
    if qa_now != show.qa_last {
        show.qa_last = qa_now.clone();
        if !qa_now.is_empty() {
            let q = qa_now.as_str();
            show.qa = true;
            show.side = if crate::qa_value("dside").as_deref() == Some("l") {
                -1.0
            } else {
                1.0
            };
            show.center = Vec3::new(SKY.x * show.side, SKY.y, SKY.z);
            show.phase = Phase::Hold;
            show.brightness = 1.0;
            if let Some(f) = Formation::from_qa(q) {
                if f.is_word() {
                    show.center.x = show.side * (SKY.x + 9.0);
                    show.center.y = SKY.y + 2.0;
                }
            }
            if q == "morph" {
                show.formation = Formation::Heart;
                show.width = Formation::Heart.width();
                swarm.load_formation(Formation::Planet);
                assign_targets(&show, &mut swarm, now - 10.0);
                for i in 0..N {
                    swarm.qa_from[i] = swarm.drones[i].local;
                }
                swarm.load_formation(Formation::Heart);
                assign_targets(&show, &mut swarm, now - 10.0);
                let center = show.center;
                let half = show.width * 0.5;
                for i in 0..N {
                    let from = swarm.qa_from[i];
                    let d = &mut swarm.drones[i];
                    let a = center + Vec3::new(from.x, from.y, 0.0) * half;
                    let b = center + Vec3::new(d.local.x, d.local.y, 0.0) * half;
                    let lift = a.distance(b) * 0.10;
                    d.pos = a.lerp(b, 0.5) + Vec3::Y * lift.min(4.0);
                    d.delay_until = now + 60.0; 
                    d.vel = Vec3::ZERO;
                }
            } else if let Some(f) = Formation::from_qa(q) {
                show.formation = f;
                show.width = f.width();
                swarm.load_formation(f);
                assign_targets(&show, &mut swarm, now - 10.0);
                let center = show.center;
                let half = show.width * 0.5;
                for d in swarm.drones.iter_mut() {
                    d.pos = center
                        + Vec3::new(d.local.x * half, d.local.y * half, (d.seed - 0.5) * 3.0);
                    d.delay_until = 0.0;
                    d.vel = Vec3::ZERO;
                    d.morph_dist = 0.0;
                }
            }
        }
    }
    
    match show.first_beat {
        None => show.first_beat = Some(beat),
        Some(fb) if beat < fb - 8.0 => {
            show.first_beat = Some(beat);
            show.next_auto_beat = beat + 32.0;
        }
        _ => {}
    }
    let beats_since_start = beat - show.first_beat.unwrap_or(beat);
    
    if keys.just_pressed(KeyCode::KeyG) && !show.qa {
        match show.phase {
            Phase::Hidden | Phase::Leaving => {
                start_show(&mut show, &mut swarm, &music, true, now)
            }
            Phase::Rising | Phase::Hold => end_show(&mut show, &mut swarm, now),
        }
    }
    
    if !show.qa {
        let mood = DroneShow::mood(&music);
        match show.phase {
            Phase::Hidden => {
                let bar = music.bar();
                if music.playing
                    && music.silence_stage == 0
                    && beats_since_start > 12.0
                    && beat >= show.next_auto_beat
                    && bar != show.last_bar_checked
                {
                    show.last_bar_checked = bar;
                    let start = match music.musical_state.as_str() {
                        "DROP" | "HIGH_ENERGY" => show.rand() < 0.85,
                        "BUILDUP" => music
                            .beats_to_drop
                            .map(|b| (6.0..=18.0).contains(&b))
                            .unwrap_or(show.rand() < 0.25),
                        "BREAKDOWN" => bar % 4 == 0 && show.rand() < 0.35,
                        _ => {
                            mood == Mood::Energetic
                                || beat - show.last_end_beat > 224.0
                        }
                    };
                    if start {
                        start_show(&mut show, &mut swarm, &music, false, now);
                    }
                }
            }
            Phase::Rising => {
                if now - show.phase_since > 6.5 {
                    show.phase = Phase::Hold;
                    show.form_since_beat = beat;
                    if (mood == Mood::Energetic || show.manual)
                        && beat > show.fw_cooldown_beat
                    {
                        show.pending_volley = true;
                        show.fw_cooldown_beat = beat + 64.0;
                    }
                }
            }
            Phase::Hold => {
                let age = beat - show.form_since_beat;
                if music.silence_stage == 2 && !show.swarm {
                    show.swarm = true;
                    swarm.load_swarm(show.rng);
                    assign_targets(&show, &mut swarm, now);
                } else if music.impact_edge && show.swarm {
                    show.flash = 1.7;
                    show.pending_volley = true;
                    show.fw_cooldown_beat = beat + 64.0;
                    let w = show.next_word();
                    morph_to(&mut show, &mut swarm, w, &music, now);
                } else if music.drop_edge && !show.swarm && age > 6.0 && !show.formation.is_word()
                {
                    if show.rand() < 0.55 {
                        let w = show.next_word();
                        morph_to(&mut show, &mut swarm, w, &music, now);
                    }
                    if show.rand() < 0.35 && beat > show.fw_cooldown_beat {
                        show.pending_volley = true;
                        show.fw_cooldown_beat = beat + 64.0;
                    }
                } else if !show.swarm {
                    let hold_beats = if mood == Mood::Calm { 24.0 } else { 16.0 };
                    if age >= hold_beats && music.beat_in_bar() == 0 {
                        if show.formations_left <= 1 {
                            end_show(&mut show, &mut swarm, now);
                        } else {
                            show.formations_left -= 1;
                            let f = show.pick(mood);
                            morph_to(&mut show, &mut swarm, f, &music, now);
                        }
                    }
                }
            }
            Phase::Leaving => {
                if show.leaving_stage == 0 && now - show.phase_since > 2.2 {
                    show.leaving_stage = 1;
                    show.phase_since = now;
                    for d in swarm.drones.iter_mut() {
                        d.morph_dist = d.pos.distance(d.pad);
                        d.delay_until = now + d.seed * 0.8;
                    }
                } else if show.leaving_stage == 1 && now - show.phase_since > 7.0 {
                    show.phase = Phase::Hidden;
                    show.swarm = false;
                    show.last_end_beat = beat;
                    show.next_auto_beat = beat + 96.0 + show.rand() * 96.0;
                    set_layer_visibility(&mut fused, FusedLayer::Drones, false);
                }
            }
        }
    }
    
    let bright_target = if show.qa {
        1.0
    } else {
        match show.phase {
            Phase::Hidden => 0.0,
            Phase::Rising => 1.0,
            Phase::Hold => {
                if music.silence_stage == 2 {
                    0.05
                } else if music.silence_stage == 1 {
                    0.45
                } else if DroneShow::mood(&music) == Mood::Calm {
                    0.78
                } else {
                    1.0
                }
            }
            Phase::Leaving => {
                if show.leaving_stage == 0 {
                    0.55
                } else {
                    0.18
                }
            }
        }
    };
    show.brightness += (bright_target - show.brightness) * (dt * 2.0).min(1.0);
    show.flash += (1.0 - show.flash) * (dt * 2.6).min(1.0);
    if show.phase == Phase::Hidden && !show.qa {
        set_layer_visibility(&mut fused, FusedLayer::Drones, false);
        return; 
    }
    set_layer_visibility(&mut fused, FusedLayer::Drones, true);
    
    let pulse = 0.82 + 0.40 * music.instruments.kick.max(music.pulse() * 0.7);
    let k = 3.0 * show.brightness * pulse * show.flash;
    let mixc = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let bucket_colors = [
        field.field,
        field.accent,
        [1.0, 0.93, 0.82],
        mixc(field.field, [1.0, 1.0, 1.0], 0.45),
    ];
    for (i, c) in bucket_colors.iter().enumerate() {
        let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
        let e = [lin.red * k, lin.green * k, lin.blue * k];
        let last = mats.last[i];
        if (e[0] - last[0]).abs() > 0.004
            || (e[1] - last[1]).abs() > 0.004
            || (e[2] - last[2]).abs() > 0.004
        {
            mats.last[i] = e;
            if let Some(mut m) = materials.get_mut(&mats.buckets[i]) {
                m.base_color = Color::linear_rgba(e[0], e[1], e[2], 1.0);
            }
        }
    }
    let spark_colors = [[1.0, 0.78, 0.35], field.field, [1.0, 0.96, 0.90]];
    for (i, c) in spark_colors.iter().enumerate() {
        let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
        let e = [lin.red * 2.4, lin.green * 2.4, lin.blue * 2.4];
        let last = mats.last[4 + i];
        if (e[0] - last[0]).abs() > 0.004
            || (e[1] - last[1]).abs() > 0.004
            || (e[2] - last[2]).abs() > 0.004
        {
            mats.last[4 + i] = e;
            if let Some(mut m) = materials.get_mut(&mats.sparks[i]) {
                m.base_color = Color::linear_rgba(e[0], e[1], e[2], 1.0);
            }
        }
    }
    
    let sway = (now * 0.22).sin() * 0.02;
    let (sway_s, sway_c) = sway.sin_cos();
    let breath = 1.0 + 0.018 * (beat * PI).sin() + 0.012 * music.instruments.kick;
    let half = show.width * 0.5 * breath;
    let center = show.center
        + Vec3::new(
            if show.swarm { (now * 0.05).sin() * 4.0 } else { 0.0 },
            (now * 0.30).sin() * 0.7,
            0.0,
        );
    let traveling = matches!(show.phase, Phase::Rising | Phase::Leaving);
    let stiff: f32 = if traveling { 2.6 } else { 6.5 };
    let damp_c = 2.0 * stiff.sqrt() * 0.92;
    let max_speed = if traveling { 30.0 } else { 22.0 };
    let wave = show.formation == Formation::Wave && !show.swarm;
    for d in swarm.drones.iter_mut() {
        let mut target = if show.phase == Phase::Leaving && show.leaving_stage == 1 {
            d.pad
        } else {
            let mut local = d.local;
            if wave {
                let u = local.x.abs();
                let lvl = if u < 0.35 {
                    0.45 + music.instruments.bass * 0.85
                } else if u < 0.7 {
                    0.45 + music.instruments.vocal.max(music.mid) * 0.8
                } else {
                    0.45 + music.instruments.hat.max(music.high) * 0.8
                };
                local.y *= lvl.clamp(0.35, 1.3);
            }
            let rx = local.x * sway_c - local.y * sway_s;
            let ry = local.x * sway_s + local.y * sway_c;
            center
                + Vec3::new(rx * half, ry * half, (d.seed - 0.5) * 3.0)
        };
        if d.morph_dist > 6.0 {
            let dist = d.pos.distance(target);
            let progress = (1.0 - dist / d.morph_dist).clamp(0.0, 1.0);
            target.y += (progress * PI).sin() * (d.morph_dist * 0.09).min(4.5);
        }
        if now < d.delay_until {
            target = d.pos;
            d.vel *= 1.0 - (dt * 3.0).min(1.0);
        } else {
            let accel = (target - d.pos) * stiff - d.vel * damp_c;
            d.vel += accel * dt;
            let sp = d.vel.length();
            if sp > max_speed {
                d.vel *= max_speed / sp;
            }
        }
        let hover_amp = if traveling { 0.05 } else { 0.16 };
        let hover = Vec3::new(
            (now * 1.7 + d.seed * 39.0).sin(),
            (now * 2.3 + d.seed * 57.0).sin(),
            (now * 1.3 + d.seed * 23.0).cos(),
        ) * hover_amp;
        d.pos += d.vel * dt + hover * dt;
        
        let sp = d.vel.length();
        if sp > 6.0 {
            let dir = d.vel / sp;
            let mut t = Transform::default();
            t.look_to(dir, Vec3::Y);
            d.rot = t.rotation;
            let stretch = 1.0 + (sp * 0.045).min(1.1);
            d.scale = Vec3::new(d.size, d.size, d.size * stretch);
        } else {
            d.scale = Vec3::splat(d.size);
        }
    }
    write_drone_meshes(&swarm, &mut meshes);
}
fn sparks_update(
    time: Res<Time>,
    mut show: ResMut<DroneShow>,
    mut swarm: ResMut<DroneSwarm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fused: Query<(&FusedLayer, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    if show.pending_volley {
        show.pending_volley = false;
        let centers = [
            Vec3::new(
                show.center.x - show.side * 38.0,
                show.center.y + 16.0,
                show.center.z + 8.0,
            ),
            Vec3::new(
                show.center.x + show.side * 18.0,
                show.center.y + 19.0,
                show.center.z + 8.0,
            ),
        ];
        let mut ci = 0usize;
        for s in swarm.sparks.iter_mut() {
            if s.life > 0.0 {
                continue;
            }
            let center = centers[ci % 2];
            ci += 1;
            let th = show.rand() * TAU;
            let ph = (show.rand() * 2.0 - 1.0).acos();
            let speed = 5.5 + show.rand() * 6.0;
            s.vel = Vec3::new(
                ph.sin() * th.cos() * speed,
                ph.cos() * speed,
                ph.sin() * th.sin() * speed * 0.45,
            );
            s.pos = center;
            s.max_life = 1.5 + show.rand() * 0.9;
            s.life = s.max_life;
            s.scale = s.size;
        }
    }
    let mut any_alive = false;
    for s in swarm.sparks.iter_mut() {
        if s.life <= 0.0 {
            continue;
        }
        s.life -= dt;
        if s.life <= 0.0 {
            s.pos.y = -20.0;
            s.scale = 0.0; 
            continue;
        }
        any_alive = true;
        s.vel.y -= 5.2 * dt;
        s.vel *= 1.0 - dt * 0.75;
        s.pos += s.vel * dt;
        let f = (s.life / s.max_life).clamp(0.0, 1.0);
        s.scale = s.size * (0.3 + 0.7 * f);
    }
    
    if any_alive || swarm.sparks_were_alive {
        write_spark_meshes(&swarm, &mut meshes);
    }
    swarm.sparks_were_alive = any_alive;
    set_layer_visibility(&mut fused, FusedLayer::Sparks, any_alive);
}
