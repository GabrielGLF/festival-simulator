//! Crowd Engine — Fase 2.
//!
//! Multidão estilizada na pista entre a câmera e o palco, reagindo ao
//! estado musical (src/music.rs): balanço idle, dança, pulo no beat,
//! mãos pra cima em buildup/energia alta, reação coletiva sincronizada
//! no drop e lanterninhas de celular em breakdown/energia baixa.
//!
//! Técnica (escolha documentada): entidades Bevy com meshes e
//! materiais compartilhados (paleta fechada de roupas/pele/calças).
//! O Bevy agrupa automaticamente entidades com o mesmo mesh+material
//! em draws instanciados, então ~700 pessoas × 6 partes viram poucas
//! dezenas de draw calls. A animação é procedural no CPU (transforms),
//! barata o bastante para o wasm single-thread e muito mais simples de
//! variar por pessoa do que um shader de instância. Se um dia a
//! contagem precisar passar de alguns milhares, o caminho é migrar a
//! animação para shader (WebGPU) mantendo esta mesma lógica de estados.
//!
//! Níveis da spec, simplificados para web: perto (z > 8, mais
//! lanterninhas e detalhe), meio e longe (z < -10, sem lanterninha).
//! Todos compartilham o mesmo rig simples: pernas, tronco, cabeça e
//! dois braços com pivô no ombro.
//!
//! Chegada do público: um nível de multidão (0..1) acumula com a
//! energia do set — sobe quando a energia passa de ~45, desce bem
//! devagar se ela ficar baixa. Cada pessoa tem um limiar de chegada;
//! quem entra caminha das laterais/fundo até seu lugar (sem pop-in),
//! quem sai faz o caminho inverso.

use crate::music::Music;
use bevy::prelude::*;
use std::f32::consts::PI;

/// Pessoas na pista (teto). Ajustável: baixar se um PC fraco sofrer.
pub const CROWD_COUNT: usize = 700;

// ---------- RNG determinístico (sem crate extra) ----------
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f32(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.f32() * (b - a)
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

// ---------- componentes / recursos ----------
#[derive(Component)]
struct Person {
    home: Vec3,
    entry: Vec3,
    /// 0 = fora da pista, 1 = no lugar. Anima a entrada/saída.
    presence: f32,
    /// Limiar de chegada: entra quando a fração visível passa dele.
    arrival_rank: f32,
    phase: f32,
    /// Semente individual de empolgação (nem todo mundo anima igual).
    seed: f32,
    /// Estilo de braço: 0 os dois, 1 um só, 2 palmas, 3 contido.
    style: u8,
    height: f32,
    excitement: f32,
    arm_l: f32,
    arm_r: f32,
    phone: bool,
    phone_glow: f32,
}

#[derive(Component)]
struct Arm {
    person: Entity,
    left: bool,
}

#[derive(Component)]
struct PhoneLight {
    person: Entity,
}

#[derive(Resource)]
struct CrowdState {
    /// Energia acumulada do set -> quanta gente está na pista (0..1).
    level: f32,
    drop_timer: f32,
}

impl Default for CrowdState {
    fn default() -> Self {
        Self {
            level: 0.38,
            drop_timer: 0.0,
        }
    }
}

pub struct CrowdPlugin;

impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CrowdState>()
            .add_systems(Startup, spawn_crowd)
            .add_systems(Update, (update_crowd, apply_arms, apply_phones).chain());
    }
}

// ---------- paletas ----------
fn shirt_palette() -> Vec<Color> {
    [
        (0.92, 0.25, 0.35),
        (0.98, 0.55, 0.15),
        (0.98, 0.80, 0.20),
        (0.25, 0.80, 0.45),
        (0.10, 0.75, 0.85),
        (0.20, 0.40, 0.95),
        (0.55, 0.30, 0.95),
        (0.95, 0.30, 0.75),
        (0.92, 0.92, 0.95),
        (0.12, 0.12, 0.16),
        (0.85, 0.15, 0.55),
        (0.15, 0.85, 0.65),
        (0.98, 0.40, 0.60),
        (0.35, 0.65, 0.98),
        (0.65, 0.90, 0.25),
        (0.98, 0.65, 0.35),
        (0.45, 0.25, 0.75),
        (0.75, 0.75, 0.80),
    ]
    .iter()
    .map(|(r, g, b)| Color::srgb(*r, *g, *b))
    .collect()
}

fn skin_palette() -> Vec<Color> {
    [
        (0.98, 0.80, 0.65),
        (0.92, 0.68, 0.50),
        (0.80, 0.55, 0.38),
        (0.62, 0.42, 0.28),
        (0.45, 0.30, 0.20),
        (0.32, 0.21, 0.15),
    ]
    .iter()
    .map(|(r, g, b)| Color::srgb(*r, *g, *b))
    .collect()
}

fn hair_palette() -> Vec<Color> {
    [
        (0.05, 0.04, 0.04),
        (0.16, 0.10, 0.06),
        (0.35, 0.22, 0.12),
        (0.75, 0.60, 0.35),
        (0.55, 0.20, 0.45),
        (0.15, 0.35, 0.65),
    ]
    .iter()
    .map(|(r, g, b)| Color::srgb(*r, *g, *b))
    .collect()
}

fn pants_palette() -> Vec<Color> {
    [
        (0.08, 0.09, 0.16),
        (0.05, 0.05, 0.07),
        (0.16, 0.20, 0.38),
        (0.30, 0.30, 0.34),
        (0.42, 0.32, 0.22),
    ]
    .iter()
    .map(|(r, g, b)| Color::srgb(*r, *g, *b))
    .collect()
}

fn mat(materials: &mut Assets<StandardMaterial>, color: Color, glow: f32) -> Handle<StandardMaterial> {
    let lin = color.to_linear();
    materials.add(StandardMaterial {
        base_color: color,
        // leve emissivo da própria cor: legível à noite sem virar neon
        emissive: LinearRgba::new(lin.red * glow, lin.green * glow, lin.blue * glow, 1.0),
        perceptual_roughness: 0.9,
        ..default()
    })
}

// ---------- spawn ----------
fn spawn_crowd(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut rng = Rng(0x5EED_2026_1214);

    // meshes compartilhados (pivô do braço no ombro: geometria deslocada)
    let legs_mesh = meshes.add(Cylinder::new(0.165, 0.78).mesh().resolution(9));
    let torso_mesh = meshes.add(Cylinder::new(0.215, 0.74).mesh().resolution(10));
    let head_mesh = meshes.add(Sphere::new(0.165).mesh().uv(11, 8));
    let arm_mesh = meshes.add(
        Mesh::from(Cylinder::new(0.058, 0.64).mesh().resolution(7))
            .transformed_by(Transform::from_xyz(0.0, -0.30, 0.0)),
    );
    let phone_mesh = meshes.add(Cuboid::new(0.11, 0.19, 0.025));

    let shirts: Vec<_> = shirt_palette()
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.10))
        .collect();
    let skins: Vec<_> = skin_palette()
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.05))
        .collect();
    let hairs: Vec<_> = hair_palette()
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.03))
        .collect();
    let pants: Vec<_> = pants_palette()
        .into_iter()
        .map(|c| mat(&mut materials, c, 0.04))
        .collect();
    let phone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.92, 1.0),
        emissive: LinearRgba::new(1.8, 2.1, 2.6, 1.0),
        unlit: true,
        ..default()
    });

    // posições: amostragem com densidade (centro e frente do palco mais
    // cheios) + espaçamento mínimo por grade
    let mut homes: Vec<Vec3> = Vec::with_capacity(CROWD_COUNT);
    let mut grid: std::collections::HashMap<(i32, i32), Vec<Vec3>> = Default::default();
    let mut attempts = 0;
    while homes.len() < CROWD_COUNT && attempts < 60_000 {
        attempts += 1;
        let x = rng.range(-25.0, 25.0);
        let z = rng.range(-19.5, 21.0);
        let center = (-(x / 16.5).powi(2)).exp();
        let front = 0.55 + 0.45 * ((21.0 - z) / 40.5);
        if rng.f32() > 0.22 + 0.78 * center * front {
            continue;
        }
        let cell = ((x / 0.9) as i32, (z / 0.9) as i32);
        let mut ok = true;
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(v) = grid.get(&(cell.0 + dx, cell.1 + dz)) {
                    if v.iter().any(|p: &Vec3| (p.x - x).hypot(p.z - z) < 0.74) {
                        ok = false;
                    }
                }
            }
        }
        if !ok {
            continue;
        }
        let pos = Vec3::new(x, 0.0, z);
        grid.entry(cell).or_default().push(pos);
        homes.push(pos);
    }

    for home in homes {
        // quem chega primeiro fica mais no centro/frente
        let dist_norm = ((home.x / 25.0).powi(2) + ((home.z + 4.0) / 26.0).powi(2)).sqrt();
        let arrival_rank = (0.06 + 0.72 * dist_norm + rng.f32() * 0.28).clamp(0.0, 0.995);
        // entrada pelas laterais (maioria) ou pelo fundo
        let entry = if rng.f32() < 0.72 {
            Vec3::new(
                if home.x >= 0.0 { 35.0 } else { -35.0 },
                0.0,
                home.z + rng.range(-4.0, 6.0),
            )
        } else {
            Vec3::new(home.x + rng.range(-6.0, 6.0), 0.0, 31.0)
        };
        let height = rng.range(0.92, 1.09);
        let near = home.z > 8.0;
        let far = home.z < -10.0;
        let has_phone = !far && rng.f32() < if near { 0.30 } else { 0.18 };

        let shirt = shirts[rng.pick(shirts.len())].clone();
        let pants_m = pants[rng.pick(pants.len())].clone();
        // câmera vê as costas: cabeça majoritariamente cabelo
        let head_m = if rng.f32() < 0.74 {
            hairs[rng.pick(hairs.len())].clone()
        } else {
            skins[rng.pick(skins.len())].clone()
        };

        let person = Person {
            home,
            entry,
            presence: 0.0,
            arrival_rank,
            phase: rng.range(0.0, PI * 2.0),
            seed: rng.f32(),
            style: rng.pick(4) as u8,
            height,
            excitement: 0.0,
            arm_l: 0.2,
            arm_r: 0.2,
            phone: has_phone,
            phone_glow: 0.0,
        };

        let root = commands
            .spawn((
                person,
                Transform::from_translation(entry)
                    .with_scale(Vec3::new(1.0, height, 1.0)),
                Visibility::Hidden,
            ))
            .id();

        let mut parts: Vec<Entity> = Vec::with_capacity(7);
        parts.push(
            commands
                .spawn((
                    Mesh3d(legs_mesh.clone()),
                    MeshMaterial3d(pants_m),
                    Transform::from_xyz(0.0, 0.39, 0.0),
                ))
                .id(),
        );
        parts.push(
            commands
                .spawn((
                    Mesh3d(torso_mesh.clone()),
                    MeshMaterial3d(shirt.clone()),
                    Transform::from_xyz(0.0, 1.12, 0.0),
                ))
                .id(),
        );
        parts.push(
            commands
                .spawn((
                    Mesh3d(head_mesh.clone()),
                    MeshMaterial3d(head_m),
                    Transform::from_xyz(0.0, 1.68, 0.0),
                ))
                .id(),
        );
        for left in [true, false] {
            let sx = if left { -0.27 } else { 0.27 };
            let arm = commands
                .spawn((
                    Arm {
                        person: root,
                        left,
                    },
                    Mesh3d(arm_mesh.clone()),
                    MeshMaterial3d(shirt.clone()),
                    Transform::from_xyz(sx, 1.42, 0.0),
                ))
                .id();
            parts.push(arm);
            if has_phone && !left {
                // lanterninha na mão direita, acompanha o braço
                let phone = commands
                    .spawn((
                        PhoneLight { person: root },
                        Mesh3d(phone_mesh.clone()),
                        MeshMaterial3d(phone_mat.clone()),
                        Transform::from_xyz(0.0, -0.66, -0.04)
                            .with_scale(Vec3::ZERO),
                    ))
                    .id();
                commands.entity(arm).add_child(phone);
            }
        }
        commands.entity(root).add_children(&parts);
    }
}

// ---------- comportamento ----------
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn update_crowd(
    time: Res<Time>,
    music: Res<Music>,
    mut state: ResMut<CrowdState>,
    mut q: Query<(&mut Person, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let st = music.musical_state.as_str();

    // nível da multidão acumula com o set; esvazia bem devagar
    if music.playing && energy > 0.45 {
        state.level += dt * (energy - 0.45) * 0.045;
    } else if !music.playing || energy < 0.28 {
        state.level -= dt * 0.0045;
    }
    state.level = state.level.clamp(0.10, 1.0);
    let visible_fraction = 0.30 + 0.70 * state.level;

    if music.drop {
        state.drop_timer = 1.4;
    }
    state.drop_timer = (state.drop_timer - dt).max(0.0);
    let drop_k = (state.drop_timer / 1.4).clamp(0.0, 1.0);

    let phones_time = st == "BREAKDOWN" || energy < 0.42 || !music.playing;

    for (mut p, mut tr, mut vis) in &mut q {
        // --- entrada / saída caminhando ---
        let target = if p.arrival_rank < visible_fraction {
            1.0
        } else {
            0.0
        };
        let speed = if target > p.presence { 0.14 } else { 0.07 };
        p.presence = (p.presence + (target - p.presence).clamp(-speed * dt, speed * dt))
            .clamp(0.0, 1.0);
        if p.presence <= 0.002 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let walk = smoothstep(0.0, 1.0, p.presence);
        let walking = if p.presence < 0.995 { 1.0 } else { 0.0 };
        let mut pos = p.entry.lerp(p.home, walk);
        pos.y += (t * 7.0 + p.phase).sin().abs() * 0.045 * walking;

        // --- empolgação individual ---
        let mut exc_target = ((energy * 1.30 - p.seed * 0.38) as f32).clamp(0.0, 1.0);
        if st == "BUILDUP" {
            exc_target = exc_target.max(0.62);
        }
        if drop_k > 0.0 {
            exc_target = 1.0;
        }
        if !music.playing {
            exc_target = exc_target.min(0.15);
        }
        p.excitement += (exc_target - p.excitement) * (dt * 2.2).min(1.0);
        let exc = p.excitement * walk;

        // --- pulo no beat (pousa no beat; no drop, todo mundo junto) ---
        let jump_amp = if music.playing {
            smoothstep(0.48, 0.92, energy) * 0.30 * (0.55 + 0.45 * exc)
                + drop_k * 0.26
        } else {
            0.0
        };
        let phase_off = p.phase * 0.012 * (1.0 - drop_k);
        let jump = ((music.beat_phase + phase_off) * PI).sin().abs() * jump_amp;
        let idle_bob = (t * 1.9 + p.phase).sin() * 0.022 * (1.0 - exc);
        pos.y += (jump + idle_bob) * walk;
        tr.translation = pos;
        tr.scale = Vec3::new(1.0, p.height, 1.0);
        // balanço lateral + inclinação pra frente com a energia
        let sway = (t * (1.15 + exc * 1.1) + p.phase).sin() * (0.075 - exc * 0.035);
        let lean = -0.03 - exc * 0.10 + music.pulse() * 0.03 * exc;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, lean * walk, 0.0, sway * walk);

        // --- braços ---
        let mut up = smoothstep(0.30, 0.85, exc);
        if st == "BUILDUP" {
            up = up.max(0.72);
        }
        if drop_k > 0.0 {
            up = 1.0;
        }
        p.phone_glow += ((if p.phone && phones_time { 1.0 } else { 0.0 }) - p.phone_glow)
            * (dt * 3.0).min(1.0);
        if p.phone_glow > 0.4 {
            up = up.max(0.85); // mão da lanterninha pra cima
        }
        let wave = (t * 3.2 + p.phase).sin() * 0.20 * up
            + music.pulse() * 0.14 * up;
        let sway_arm = (t * 1.9 + p.phase).sin() * 0.16 * (1.0 - up);
        let (mut up_l, mut up_r) = (up, up);
        match p.style {
            1 => up_l *= 0.25,              // um braço só
            3 => {
                up_l *= 0.45; // contido
                up_r *= 0.45;
            }
            _ => {}
        }
        if p.phone_glow > 0.4 {
            up_r = up_r.max(0.9);
        }
        let mut target_l = 0.20 + up_l * 2.45 + wave + sway_arm;
        let mut target_r = 0.20 + up_r * 2.45 - wave - sway_arm;
        if p.style == 2 && up > 0.35 && drop_k == 0.0 {
            // palmas acima da cabeça
            let clap = (t * 6.4 + p.phase).sin().abs() * 0.38 * up;
            target_l -= clap;
            target_r -= clap;
        }
        let k = (dt * 7.0).min(1.0);
        p.arm_l += (target_l - p.arm_l) * k;
        p.arm_r += (target_r - p.arm_r) * k;
    }
}

fn apply_arms(persons: Query<&Person>, mut arms: Query<(&Arm, &mut Transform)>) {
    for (arm, mut tr) in &mut arms {
        if let Ok(p) = persons.get(arm.person) {
            // braço esquerdo gira negativo (pra fora/cima), direito positivo
            let angle = if arm.left { -p.arm_l } else { p.arm_r };
            tr.rotation = Quat::from_rotation_z(angle);
        }
    }
}

fn apply_phones(persons: Query<&Person>, mut phones: Query<(&PhoneLight, &mut Transform)>) {
    for (phone, mut tr) in &mut phones {
        if let Ok(p) = persons.get(phone.person) {
            let s = p.phone_glow;
            tr.scale = Vec3::new(s, s, s);
        }
    }
}
