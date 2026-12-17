//! Show de drones virtuais — Fase 15.
//!
//! Ideia do Gabriel: drones luminosos longe, atrás/lado do palco,
//! formando desenhos e palavras no céu sincronizados com a música,
//! estilo Tomorrowland/Alok. Acontece sozinho de tempos em tempos
//! (evento especial: entrada no buildup/drop, formações calmas no
//! breakdown, dissolução no silêncio) e na tecla **G** (chama/encerra
//! na hora). Fogos discretos só como tempero raro na revelação.
//!
//! Desenho: 640 drones = 1 mesh esférico compartilhado + 4 materiais
//! aditivos (campo/acento/branco/misto) — batching do Bevy cuida do
//! resto; custo ~zero quando escondidos (sistema pula o enxame).
//! Formações são traços (polilinhas) reamostrados por comprimento de
//! arco p/ exatamente N pontos: palavras em fonte de traço própria
//! (FESTIVAL/GABRIEL/DROP) e desenhos cósmicos (planeta anelado,
//! estrela, lua, anel de buraco negro, onda sonora, coração, nota
//! musical, constelação). Morph = atribuição por ângulo/raio +
//! mola amortecida com atraso em onda e arco de voo: os drones
//! voam de uma imagem p/ outra, nunca teleportam.
//!
//! Posição: céu lateral (±54, 57, -96), acima das asas e longe —
//! nunca tampa o buraco negro (centro 0,106,-175) nem compete com
//! o palco; alterna o lado a cada show. Cor = campo saturado do
//! momento (FieldColors), brilho pulsa no kick, troca de formação
//! na virada de frase/downbeat.
//!
//! QA determinístico: ?qa=1,state=drop,cam=0,drones=festival
//! (festival|gabriel|drop|planet|star|moon|bh|wave|heart|note|
//! constellation|morph; dside=l p/ lado esquerdo).

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

use crate::light::FieldColors;
use crate::music::Music;

const N: usize = 640;
const SPARKS: usize = 240;
/// Centro do palco aéreo dos drones (x espelhado por lado).
const SKY: Vec3 = Vec3::new(58.0, 63.0, -96.0);

// ================= formações =================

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
    fn is_word(self) -> bool {
        matches!(self, Formation::Festival | Formation::Gabriel | Formation::Drop)
    }
    /// Largura da imagem no céu (m). Palavras largas p/ ler de
    /// longe; desenhos mais compactos e altos.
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

/// Arco de elipse (graus), opcionalmente rotacionado.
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

/// Fonte de traço: glifos em caixa x 0..0,62, y 0..1 (só as letras
/// das palavras do show). Traço único legível de longe, como os
/// desenhos de drone reais.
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

/// Palavra -> traços normalizados (x -1..1, y centrado, aspecto
/// preservado: altura local = 2/largura_total).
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
                // anel inclinado
                arc(0.0, 0.02, 0.98, 0.30, 0.0, 360.0, -0.32),
                // lua pequena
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
            // crescente abrindo p/ direita: arco externo + interno
            let mut crescent = arc(-0.05, 0.0, 0.55, 0.60, 58.0, 302.0, 0.0);
            // interno: da ponta de baixo de volta à de cima,
            // curvando p/ dentro (fecha o crescente)
            crescent.extend(arc(0.20, 0.0, 0.44, 0.52, 302.0, 58.0, 0.0));
            let mut s = vec![crescent];
            s.extend(sparkle(0.55, 0.38, 0.09));
            s.extend(sparkle(0.72, -0.28, 0.065));
            s.extend(sparkle(0.38, -0.52, 0.05));
            s
        }
        Formation::BlackHole => vec![
            // sombra + anel de fótons
            arc(0.0, 0.0, 0.30, 0.30, 0.0, 360.0, 0.0),
            arc(0.0, 0.0, 0.40, 0.40, 0.0, 360.0, 0.0),
            // disco de acreção inclinado
            arc(0.0, 0.0, 0.98, 0.27, 0.0, 360.0, -0.20),
            // arco lenteado por cima e por baixo (Interstellar)
            arc(0.0, 0.02, 0.52, 0.56, 18.0, 162.0, 0.0),
            arc(0.0, -0.02, 0.52, 0.56, 198.0, 342.0, 0.0),
        ],
        Formation::Wave => {
            // barras de equalizador; altura anima com os instrumentos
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
            // duas colcheias ligadas por barra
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
            // nós fixos pseudo-aleatórios + linhas ligando; círculos
            // pequenos nos nós p/ densidade/brilho extra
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

/// Reamostra traços p/ exatamente N pontos, espaçamento uniforme por
/// comprimento de arco (densidade constante = imagem limpa).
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

/// Enxame dissolvido (silêncio/transição): nuvem elíptica esparsa.
fn swarm_points(seed: u64) -> Vec<Vec2> {
    (0..N)
        .map(|i| {
            let h1 = hash01(i as f32 * 3.7 + (seed % 997) as f32);
            let h2 = hash01(i as f32 * 9.1 + (seed % 389) as f32);
            let a = h1 * TAU;
            let r = h2.sqrt();
            Vec2::new(a.cos() * r * 1.05, a.sin() * r * 0.52)
        })
        .collect()
}

// ================= estado =================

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

#[derive(Component)]
struct Drone {
    vel: Vec3,
    local: Vec2,
    pad: Vec3,
    seed: f32,
    size: f32,
    delay_until: f32,
    morph_from: Vec3,
    morph_dist: f32,
}

#[derive(Component)]
struct Spark {
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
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
    /// Estado p/ o diretor de câmera enquadrar o enxame sem
    /// acoplar light.rs aos internos do show: (ativo, lado, centro).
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

/// Aditivo: base preta + emissivo HDR (mesmo padrão do buraco
/// negro; `unlit` ignoraria o emissivo no Bevy 0.20).
fn additive_mat() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, 1.0),
        emissive: LinearRgba::new(0.0, 0.0, 0.0, 1.0),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        double_sided: true,
        fog_enabled: false,
        ..default()
    }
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
    let sparks = [
        materials.add(additive_mat()),
        materials.add(additive_mat()),
        materials.add(additive_mat()),
    ];
    commands.insert_resource(DroneMats {
        buckets: buckets.clone(),
        sparks: sparks.clone(),
        last: [[-1.0; 3]; 7],
    });

    let mesh = meshes.add(Sphere::new(1.0).mesh().uv(6, 4));
    // pads de decolagem: grades atrás das laterais do palco, longe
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
            0..=10 => 0,  // campo
            11..=14 => 1, // acento
            15..=17 => 2, // branco quente
            _ => 3,        // misto
        };
        commands.spawn((
            Drone {
                vel: Vec3::ZERO,
                local: Vec2::ZERO,
                pad,
                seed: hash01(i as f32 * 7.9 + 3.0),
                size: 0.28 + hash01(i as f32 * 3.1) * 0.14,
                delay_until: 0.0,
                morph_from: pad,
                morph_dist: 0.0,
            },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(buckets[bucket].clone()),
            Transform::from_translation(pad),
            Visibility::Hidden,
        ));
    }
    let spark_mesh = meshes.add(Sphere::new(1.0).mesh().uv(5, 4));
    for i in 0..SPARKS {
        commands.spawn((
            Spark {
                vel: Vec3::ZERO,
                life: 0.0,
                max_life: 1.0,
                size: 0.13 + hash01(i as f32 * 5.3) * 0.08,
            },
            Mesh3d(spark_mesh.clone()),
            MeshMaterial3d(sparks[i % 3].clone()),
            Transform::from_xyz(0.0, -20.0, 0.0),
            Visibility::Hidden,
        ));
    }
}

// ================= diretor + movimento =================

/// Atribui novos alvos locais aos drones (morph): ordena drones e
/// pontos por ângulo+raio p/ trajetórias curtas e em redemoinho,
/// atraso em onda a partir do centro.
fn assign_targets(
    show: &mut DroneShow,
    points: Vec<Vec2>,
    now: f32,
    drones: &mut Query<(&mut Drone, &mut Transform, &mut Visibility)>,
) {
    let mut pts = points;
    pts.sort_by(|a, b| {
        let ka = (a.y.atan2(a.x), a.length());
        let kb = (b.y.atan2(b.x), b.length());
        ka.0.partial_cmp(&kb.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut order: Vec<(f32, f32, usize)> = Vec::with_capacity(N);
    for (i, (d, _, _)) in drones.iter().enumerate() {
        order.push((d.local.y.atan2(d.local.x), d.local.length(), i));
    }
    order.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    });
    // mapa drone -> ponto
    let mut target_of = vec![Vec2::ZERO; N];
    for (rank, (_, _, di)) in order.iter().enumerate() {
        target_of[*di] = pts[rank.min(pts.len() - 1)];
    }
    for (i, (mut d, tr, mut vis)) in drones.iter_mut().enumerate() {
        d.local = target_of[i];
        d.morph_from = tr.translation;
        let world = show.center + Vec3::new(d.local.x, d.local.y, 0.0) * (show.width * 0.5);
        d.morph_dist = tr.translation.distance(world);
        // onda: centro primeiro, bordas depois + jitter
        d.delay_until = now + d.local.length() * 0.55 + d.seed * 0.35;
        if *vis == Visibility::Hidden {
            *vis = Visibility::Inherited;
        }
    }
}

fn start_show(
    show: &mut DroneShow,
    music: &Music,
    manual: bool,
    now: f32,
    drones: &mut Query<(&mut Drone, &mut Transform, &mut Visibility)>,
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
    let pts = formation_points(show.formation);
    assign_targets(show, pts, now, drones);
}

fn end_show(
    show: &mut DroneShow,
    now: f32,
    drones: &mut Query<(&mut Drone, &mut Transform, &mut Visibility)>,
) {
    show.phase = Phase::Leaving;
    show.leaving_stage = 0;
    show.phase_since = now;
    show.manual = false;
    show.swarm = true;
    let pts = swarm_points(show.rng);
    assign_targets(show, pts, now, drones);
}

fn morph_to(
    show: &mut DroneShow,
    f: Formation,
    music: &Music,
    now: f32,
    drones: &mut Query<(&mut Drone, &mut Transform, &mut Visibility)>,
) {
    show.formation = f;
    show.width = f.width();
    show.center.x = show.side * (SKY.x + if f.is_word() { 9.0 } else { 0.0 });
    show.center.y = SKY.y + if f.is_word() { 2.0 } else { 0.0 };
    show.form_since_beat = music.beat_total;
    show.swarm = false;
    let pts = formation_points(f);
    assign_targets(show, pts, now, drones);
}

fn drones_update(
    time: Res<Time>,
    music: Res<Music>,
    field: Res<FieldColors>,
    keys: Res<ButtonInput<KeyCode>>,
    mut show: ResMut<DroneShow>,
    mut mats: ResMut<DroneMats>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut drones: Query<(&mut Drone, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let beat = music.beat_total;

    // ---- QA determinístico: força formação p/ screenshot ----
    // Reaplica quando o parâmetro muda (troca sem reload no QA).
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
                let from = formation_points(Formation::Planet);
                let to = formation_points(Formation::Heart);
                assign_targets(&mut show, from, now - 10.0, &mut drones);
                // posição = meio do caminho planeta->coração, com arco
                let mut targets: Vec<Vec2> = Vec::with_capacity(N);
                for (d, _, _) in drones.iter() {
                    targets.push(d.local);
                }
                assign_targets(&mut show, to, now - 10.0, &mut drones);
                let center = show.center;
                let half = show.width * 0.5;
                for (i, (mut d, mut tr, _)) in drones.iter_mut().enumerate() {
                    let a = center + Vec3::new(targets[i].x, targets[i].y, 0.0) * half;
                    let b = center + Vec3::new(d.local.x, d.local.y, 0.0) * half;
                    let lift = a.distance(b) * 0.10;
                    tr.translation = a.lerp(b, 0.5) + Vec3::Y * lift.min(4.0);
                    d.delay_until = now + 60.0; // congela p/ foto
                    d.vel = Vec3::ZERO;
                }
            } else if let Some(f) = Formation::from_qa(&q) {
                show.formation = f;
                show.width = f.width();
                let pts = formation_points(f);
                assign_targets(&mut show, pts, now - 10.0, &mut drones);
                let center = show.center;
                let half = show.width * 0.5;
                for (mut d, mut tr, _) in drones.iter_mut() {
                    tr.translation = center
                        + Vec3::new(d.local.x * half, d.local.y * half, (d.seed - 0.5) * 3.0);
                    d.delay_until = 0.0;
                    d.vel = Vec3::ZERO;
                    d.morph_dist = 0.0;
                }
            }
        }
    }

    // ---- relógio relativo (seek/troca de faixa não quebra) ----
    match show.first_beat {
        None => show.first_beat = Some(beat),
        Some(fb) if beat < fb - 8.0 => {
            show.first_beat = Some(beat);
            show.next_auto_beat = beat + 32.0;
        }
        _ => {}
    }
    let beats_since_start = beat - show.first_beat.unwrap_or(beat);

    // ---- tecla G: chama / encerra o show ----
    if keys.just_pressed(KeyCode::KeyG) && !show.qa {
        match show.phase {
            Phase::Hidden | Phase::Leaving => {
                start_show(&mut show, &music, true, now, &mut drones)
            }
            Phase::Rising | Phase::Hold => end_show(&mut show, now, &mut drones),
        }
    }

    // ---- diretor automático ----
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
                        start_show(&mut show, &music, false, now, &mut drones);
                    }
                }
            }
            Phase::Rising => {
                // revelação: enxame chegou (ou tempo estourou)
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
                    // silêncio estrutural: dissolve em enxame apagado
                    show.swarm = true;
                    let pts = swarm_points(show.rng);
                    assign_targets(&mut show, pts, now, &mut drones);
                } else if music.impact_edge && show.swarm {
                    // retorno do silêncio: explosão re-formando palavra
                    show.flash = 1.7;
                    show.pending_volley = true;
                    show.fw_cooldown_beat = beat + 64.0;
                    let w = show.next_word();
                    morph_to(&mut show, w, &music, now, &mut drones);
                } else if music.drop_edge && !show.swarm && age > 6.0 && !show.formation.is_word()
                {
                    // drop: revela palavra (metade das vezes) + fogos raros
                    if show.rand() < 0.55 {
                        let w = show.next_word();
                        morph_to(&mut show, w, &music, now, &mut drones);
                    }
                    if show.rand() < 0.35 && beat > show.fw_cooldown_beat {
                        show.pending_volley = true;
                        show.fw_cooldown_beat = beat + 64.0;
                    }
                } else if !show.swarm {
                    let hold_beats = if mood == Mood::Calm { 24.0 } else { 16.0 };
                    if age >= hold_beats && music.beat_in_bar() == 0 {
                        if show.formations_left <= 1 {
                            end_show(&mut show, now, &mut drones);
                        } else {
                            show.formations_left -= 1;
                            let f = show.pick(mood);
                            morph_to(&mut show, f, &music, now, &mut drones);
                        }
                    }
                }
            }
            Phase::Leaving => {
                if show.leaving_stage == 0 && now - show.phase_since > 2.2 {
                    show.leaving_stage = 1;
                    show.phase_since = now;
                    // volta p/ os pads (alvo tratado no movimento)
                    for (mut d, tr, _) in drones.iter_mut() {
                        d.morph_from = tr.translation;
                        d.morph_dist = tr.translation.distance(d.pad);
                        d.delay_until = now + d.seed * 0.8;
                    }
                } else if show.leaving_stage == 1 && now - show.phase_since > 7.0 {
                    show.phase = Phase::Hidden;
                    show.swarm = false;
                    show.last_end_beat = beat;
                    show.next_auto_beat = beat + 96.0 + show.rand() * 96.0;
                    for (_, _, mut vis) in drones.iter_mut() {
                        *vis = Visibility::Hidden;
                    }
                }
            }
        }
    }

    // ---- brilho ----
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
        return; // enxame escondido: custo zero
    }

    // ---- materiais: campo do momento, pulso no kick ----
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
                m.emissive = LinearRgba::new(e[0], e[1], e[2], 1.0);
            }
        }
    }
    // fogos: dourado / campo / branco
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
                m.emissive = LinearRgba::new(e[0], e[1], e[2], 1.0);
            }
        }
    }

    // ---- movimento: mola amortecida rumo ao alvo ----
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
    // onda sonora: nível por barra a partir dos instrumentos
    let wave = show.formation == Formation::Wave && !show.swarm;

    for (mut d, mut tr, _) in drones.iter_mut() {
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
        // arco de voo durante o morph
        if d.morph_dist > 6.0 {
            let dist = tr.translation.distance(target);
            let progress = (1.0 - dist / d.morph_dist).clamp(0.0, 1.0);
            target.y += (progress * PI).sin() * (d.morph_dist * 0.09).min(4.5);
        }
        if now < d.delay_until {
            // esperando a onda: paira onde está
            target = tr.translation;
            d.vel *= 1.0 - (dt * 3.0).min(1.0);
        } else {
            let accel = (target - tr.translation) * stiff - d.vel * damp_c;
            d.vel += accel * dt;
            let sp = d.vel.length();
            if sp > max_speed {
                d.vel *= max_speed / sp;
            }
        }
        // hover orgânico (some em voo rápido)
        let hover_amp = if traveling { 0.05 } else { 0.16 };
        let hover = Vec3::new(
            (now * 1.7 + d.seed * 39.0).sin(),
            (now * 2.3 + d.seed * 57.0).sin(),
            (now * 1.3 + d.seed * 23.0).cos(),
        ) * hover_amp;
        tr.translation += d.vel * dt + hover * dt;
        // rastro sutil: alonga na direção do voo
        let sp = d.vel.length();
        if sp > 6.0 {
            let dir = d.vel / sp;
            tr.look_to(dir, Vec3::Y);
            let stretch = 1.0 + (sp * 0.045).min(1.1);
            tr.scale = Vec3::new(d.size, d.size, d.size * stretch);
        } else {
            tr.scale = Vec3::splat(d.size);
        }
    }
}

fn sparks_update(
    time: Res<Time>,
    mut show: ResMut<DroneShow>,
    mut sparks: Query<(&mut Spark, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs().min(0.05);
    if show.pending_volley {
        show.pending_volley = false;
        // dois estouros elegantes flanqueando a formação, longe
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
        for (mut s, mut tr, mut vis) in sparks.iter_mut() {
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
            tr.translation = center;
            s.max_life = 1.5 + show.rand() * 0.9;
            s.life = s.max_life;
            *vis = Visibility::Inherited;
        }
    }
    for (mut s, mut tr, mut vis) in sparks.iter_mut() {
        if s.life <= 0.0 {
            continue;
        }
        s.life -= dt;
        if s.life <= 0.0 {
            *vis = Visibility::Hidden;
            tr.translation.y = -20.0;
            continue;
        }
        s.vel.y -= 5.2 * dt;
        s.vel *= 1.0 - dt * 0.75;
        tr.translation += s.vel * dt;
        let f = (s.life / s.max_life).clamp(0.0, 1.0);
        tr.scale = Vec3::splat(s.size * (0.3 + 0.7 * f));
    }
}
