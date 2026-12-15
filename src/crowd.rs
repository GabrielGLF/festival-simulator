//! Crowd Engine — Fase 5 (multidão realista procedural).
//!
//! Objetivo: pessoas críveis à noite, vistas majoritariamente de costas
//! contra o wash do palco — silhueta humana, roupa com sombreamento,
//! cabelo/boné com volume, movimento com peso e defasagem — sem nenhum
//! asset binário e mantendo as 700 pessoas e todos os comportamentos
//! das fases anteriores (chegada caminhando com energia acumulada,
//! pulo no beat, mãos no buildup, reação coletiva no drop,
//! lanterninhas no breakdown, variação individual).
//!
//! Técnica:
//! - Geometria orgânica própria (builder abaixo): tubos de seção
//!   elíptica afunilada (tronco mais largo que profundo, cintura,
//!   ombros inclinados, cabeça com queixo/mandíbula), membros afunilados
//!   com articulações (ombro/cotovelo/quadril), elipsoides para
//!   deltoides, cabelo, boné, tênis e mãos. Partes da mesma região são
//!   fundidas num mesh só com **vertex colors** (cor da roupa/pele/
//!   cabelo + AO assado por vértice: barra da camiseta, gola, parte
//!   interna das pernas, sob o cabelo) e uma textura procedural sutil
//!   de tecido (dobras verticais + grão) compartilhada.
//! - Paleta fechada de 20 "looks" × 2 arquétipos de corpo; meshes em
//!   cache por (arquétipo, look, LOD) e um único material PBR fosco
//!   para todo o corpo. Emissivo quase zero: quem tinge a multidão é o
//!   wash colorido real (3 PointLights do palco) + luar — costas em
//!   sombra com rim colorido nos ombros/cabeça, como numa foto real,
//!   em vez do emissivo chapado que deixava todo mundo "neon cartoon".
//! - LOD por distância do lugar na pista: perto (z > 8) articula
//!   quadril/pernas/tronco/cabeça/braço/antebraço; meio funde pernas e
//!   braço+antebraço; longe funde o corpo todo (braços separados, para
//!   a silhueta de mãos pra cima continuar legível). Sombra de contato
//!   falsa (disco radial) só perto/meio, encolhendo no pulo.
//! - Animação procedural com canais suavizados em taxas diferentes
//!   (quadril rápido, tronco médio, cabeça/antebraço lentos) = a
//!   defasagem que tira o aspecto robótico: transferência de peso em
//!   meio-tempo, compressão no kick, antecipação de agachamento antes
//!   do pulo, pouso com squash, aceno com cotovelo atrasado, caminhada
//!   com balanço de perna/braço e corpo virado para a direção do passo.
//!
//! Custo estimado (700 pessoas, distribuição típica ~20% perto /
//! 35% meio / 45% longe): ~4.600 entidades no total (parecido com as
//! ~4.300 da Fase 2), ~700–800 mil triângulos (~3,5× a Fase 2 —
//! folgado para a RTX 5060, é o preço da silhueta orgânica), e draws
//! instanciados limitados pelos variants em cache (teto ~360 grupos
//! mesh+material, típico ~300; nem todo look aparece em todo LOD).
//! CPU por frame: ~700 avaliações de pose (dezenas de senos cada) +
//! escrita de transforms das partes — barato para o wasm. Se um PC
//! fraco sofrer, as alavancas são `CROWD_COUNT`, `LOOKS` e os limiares
//! de LOD em `spawn_crowd` (nesta ordem de impacto visual).
//!
//! Chegada do público (inalterado): um nível de multidão (0..1)
//! acumula com a energia do set; cada pessoa tem um limiar de chegada
//! e entra caminhando das laterais/fundo até seu lugar (sem pop-in),
//! saindo devagar se a energia cair. A velocidade de caminhada agora é
//! em m/s reais (antes a fração de presença era linear e quem vinha de
//! longe "corria").

use crate::music::Music;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Pessoas na pista (teto). Ajustável: baixar se um PC fraco sofrer.
pub const CROWD_COUNT: usize = 700;
/// Looks fechados (combinações roupa/pele/cabelo). Mais looks =
/// mais grupos de draw instanciado; 20 × 2 arquétipos já lê variado
/// à noite com escala/pose individuais por cima.
const LOOKS: usize = 20;

// ---------- RNG determinístico (sem crate extra) ----------
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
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
    /// Índice ponderado: `weights` não precisa somar 1.
    fn weighted(&mut self, weights: &[f32]) -> usize {
        let total: f32 = weights.iter().sum();
        let mut r = self.f32() * total;
        for (i, w) in weights.iter().enumerate() {
            r -= w;
            if r <= 0.0 {
                return i;
            }
        }
        weights.len() - 1
    }
}

// ---------- componentes / recursos ----------
/// Pose suavizada (canais com taxas de spring diferentes = defasagem).
#[derive(Clone, Copy, Default)]
struct Pose {
    crouch: f32,     // compressão vertical (kick/pouso/antecipação)
    hip_x: f32,      // transferência de peso lateral (m)
    hip_roll: f32,   // rolagem do quadril
    torso_pitch: f32,
    torso_roll: f32,
    torso_yaw: f32,
    head_pitch: f32,
    head_yaw: f32,
    head_roll: f32,
    arm_l: f32,      // elevação lateral do braço (rad, 0 = ao lado do corpo)
    arm_r: f32,
    arm_fwd_l: f32,  // balanço sagital do braço
    arm_fwd_r: f32,
    elbow_l: f32,    // flexão do cotovelo (só LOD perto articula)
    elbow_r: f32,
    leg_swing: f32,  // balanço de perna (caminhada/passo de dança)
    shadow_k: f32,   // escala da sombra de contato (encolhe no pulo)
}

#[derive(Component)]
struct Person {
    home: Vec3,
    entry: Vec3,
    /// Ponto de controle da curva de entrada (evita fileiras retas).
    curve: Vec3,
    walk_dist: f32,
    /// 0 = fora da pista, 1 = no lugar. Anima a entrada/saída.
    presence: f32,
    /// Limiar de chegada: entra quando a fração visível passa dele.
    arrival_rank: f32,
    phase: f32,
    /// Semente individual de empolgação (nem todo mundo anima igual).
    seed: f32,
    /// Estilo de braço: 0 os dois, 1 um só, 2 palmas, 3 contido.
    style: u8,
    /// Ritmo do balanço: 0 meio-tempo, 1 no beat, 2 contido.
    groove: u8,
    height: f32, // escala vertical (0.90..1.08)
    width: f32,  // escala horizontal (build)
    home_yaw: f32,
    excitement: f32,
    phone: bool,
    phone_glow: f32,
    pose: Pose,
    /// Posição mundial atual (para a sombra, que não é filha do root).
    world_pos: Vec3,
    visible: bool,
}

// Tipos de parte (o apply_pose sabe o que fazer com cada um).
const PART_PELVIS: u8 = 0;
const PART_LOWER: u8 = 1; // pernas+quadril fundidos (LOD meio)
const PART_BODY: u8 = 2; // corpo inteiro fundido (LOD longe)
const PART_LEG_L: u8 = 3;
const PART_LEG_R: u8 = 4;
const PART_TORSO: u8 = 5;
const PART_HEAD: u8 = 6;
const PART_UPPER_L: u8 = 7;
const PART_UPPER_R: u8 = 8;
const PART_FORE_L: u8 = 9;
const PART_FORE_R: u8 = 10;
const PART_ARM_L: u8 = 11; // braço+antebraço fundidos (LOD meio/longe)
const PART_ARM_R: u8 = 12;
const PART_SHADOW: u8 = 13;

#[derive(Component)]
pub(crate) struct Part {
    person: Entity,
    kind: u8,
    base: Vec3,
}

#[derive(Component)]
pub(crate) struct PhoneLight {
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
            .add_systems(Update, (update_crowd, apply_pose, apply_phones).chain());
    }
}

// ---------- paletas e looks ----------
// Cores sRGB dessaturadas de roupa real à noite: maioria escura/neutra
// (silhueta), uma minoria clara (pega o wash e vira ponto de luz na
// massa) e poucas saturadas. A paleta neon da Fase 2 lia "cartoon"
// porque tudo tinha a mesma saturação e emissivo chapado.
type Rgb = [f32; 3];

const SHIRTS: &[Rgb] = &[
    [0.88, 0.87, 0.84], // branco (pega wash)
    [0.07, 0.07, 0.08], // preto
    [0.16, 0.16, 0.18], // grafite
    [0.42, 0.43, 0.45], // cinza
    [0.10, 0.14, 0.28], // marinho
    [0.38, 0.10, 0.16], // vinho
    [0.30, 0.34, 0.20], // oliva
    [0.62, 0.28, 0.16], // ferrugem
    [0.78, 0.58, 0.18], // mostarda
    [0.10, 0.42, 0.44], // petróleo
    [0.22, 0.36, 0.58], // azul jeans
    [0.36, 0.18, 0.42], // ameixa
    [0.78, 0.48, 0.55], // rosa queimado
    [0.55, 0.75, 0.62], // menta
    [0.62, 0.14, 0.16], // vermelho
    [0.82, 0.74, 0.60], // creme
    [0.45, 0.62, 0.78], // azul céu
    [0.58, 0.52, 0.78], // lavanda
];

const BOTTOMS: &[Rgb] = &[
    [0.13, 0.18, 0.32], // jeans escuro
    [0.06, 0.06, 0.07], // jeans preto
    [0.28, 0.28, 0.30], // cinza
    [0.48, 0.40, 0.28], // cáqui
    [0.35, 0.48, 0.66], // jeans claro (shorts)
    [0.85, 0.84, 0.80], // branco (shorts/saia)
    [0.30, 0.34, 0.20], // oliva
    [0.38, 0.10, 0.16], // vinho
    [0.16, 0.16, 0.20], // legging grafite
    [0.30, 0.16, 0.36], // legging ameixa
];

const SKINS: &[Rgb] = &[
    [0.96, 0.76, 0.60],
    [0.90, 0.66, 0.48],
    [0.80, 0.56, 0.39],
    [0.68, 0.45, 0.30],
    [0.54, 0.35, 0.23],
    [0.42, 0.27, 0.18],
    [0.32, 0.20, 0.14],
];

const HAIRS: &[Rgb] = &[
    [0.04, 0.035, 0.03], // preto
    [0.13, 0.08, 0.05],  // castanho escuro
    [0.30, 0.18, 0.10],  // castanho
    [0.48, 0.32, 0.18],  // castanho claro
    [0.72, 0.56, 0.34],  // loiro
    [0.55, 0.55, 0.57],  // grisalho
    [0.38, 0.16, 0.38],  // tingido ameixa
    [0.10, 0.38, 0.42],  // tingido petróleo
];

const SHOES: &[Rgb] = &[
    [0.88, 0.88, 0.86], // tênis branco (o clássico de festival)
    [0.10, 0.10, 0.11], // preto
    [0.45, 0.45, 0.48], // cinza
    [0.62, 0.16, 0.18], // vermelho
    [0.20, 0.30, 0.55], // azul
];

const CAPS: &[Rgb] = &[
    [0.07, 0.07, 0.08],
    [0.10, 0.14, 0.28],
    [0.88, 0.87, 0.84],
    [0.62, 0.14, 0.16],
    [0.30, 0.34, 0.20],
];

// manga: 0 camiseta, 1 regata, 2 manga longa, 3 moletom c/ capuz
// parte de baixo: 0 calça, 1 shorts, 2 legging, 3 saia
// cabelo: 0 curto, 1 longo, 2 coque, 3 cacheado volumoso, 4 raspado,
//         5 rabo de cavalo, 6 boné+curto, 7 boné+longo, 8 careca
#[derive(Clone, Copy)]
struct Look {
    shirt: Rgb,
    sleeve: u8,
    bottom: u8,
    bottom_color: Rgb,
    shoe: Rgb,
    skin: Rgb,
    hair_style: u8,
    hair: Rgb,
    cap: Rgb,
}

fn make_looks(rng: &mut Rng) -> Vec<Look> {
    (0..LOOKS)
        .map(|i| {
            // cicla a paleta de camisetas com deslocamento p/ garantir
            // cobertura (branco/preto/claros presentes), resto sorteado
            let shirt = SHIRTS[(i * 5 + rng.pick(3)) % SHIRTS.len()];
            let sleeve = rng.weighted(&[0.52, 0.20, 0.18, 0.10]) as u8;
            let bottom = rng.weighted(&[0.46, 0.30, 0.14, 0.10]) as u8;
            let bottom_color = match bottom {
                2 => BOTTOMS[8 + rng.pick(2)],      // legging escura
                1 | 3 => BOTTOMS[rng.pick(BOTTOMS.len())],
                _ => BOTTOMS[rng.pick(4)],          // calça: jeans/cinza/cáqui
            };
            Look {
                shirt,
                sleeve,
                bottom,
                bottom_color,
                shoe: SHOES[rng.weighted(&[0.42, 0.28, 0.14, 0.08, 0.08])],
                skin: SKINS[rng.weighted(&[0.16, 0.20, 0.20, 0.17, 0.13, 0.09, 0.05])],
                hair_style: rng.weighted(&[
                    0.26, 0.20, 0.10, 0.10, 0.07, 0.08, 0.09, 0.05, 0.05,
                ]) as u8,
                hair: HAIRS[rng.weighted(&[0.30, 0.26, 0.18, 0.10, 0.08, 0.03, 0.03, 0.02])],
                cap: CAPS[rng.pick(CAPS.len())],
            }
        })
        .collect()
}

/// Dimensões do arquétipo (metros, pessoa de ~1,74 m antes da escala
/// individual). 0 = ombros largos/quadril estreito, 1 = ombros
/// estreitos/quadril largo/cintura marcada. A escala de largura por
/// pessoa (0.90..1.12) faz o resto da variação de build.
struct Arch {
    shoulder_x: f32,
    chest_rx: f32,
    chest_rz: f32,
    waist_rx: f32,
    hip_rx: f32,
    hip_x: f32, // distância do eixo da perna ao centro
    thigh_r: f32,
}

const ARCHS: [Arch; 2] = [
    Arch {
        shoulder_x: 0.205,
        chest_rx: 0.200,
        chest_rz: 0.118,
        waist_rx: 0.168,
        hip_rx: 0.172,
        hip_x: 0.095,
        thigh_r: 0.088,
    },
    Arch {
        shoulder_x: 0.172,
        chest_rx: 0.175,
        chest_rz: 0.112,
        waist_rx: 0.142,
        hip_rx: 0.188,
        hip_x: 0.088,
        thigh_r: 0.082,
    },
];

// Alturas-pivô (pessoa local, pés em y=0, frente para -Z/o palco):
// quadril 0.92, cintura ~1.08, ombro 1.44, base do pescoço 1.47,
// centro da cabeça ~1.62, topo ~1.74 (≈7,3 cabeças de altura).
const HIP_Y: f32 = 0.92;
const TORSO_Y: f32 = 0.98; // pivô do tronco (inclina a partir do quadril)
const NECK_Y: f32 = 1.47;
const SHOULDER_Y: f32 = 1.44;

// ---------- builder de geometria orgânica ----------
// Acumula partes fundidas com vertex color. Convenções iguais às do
// meshkit: Y para cima, frente -Z, faces anti-horárias vistas de fora,
// normais suaves via compute_smooth_normals (vértices não são
// compartilhados entre sub-partes, então cada uma mantém sua silhueta).
struct Builder {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

/// Cor sRGB × sombreamento assado, convertida p/ linear (vertex color
/// do Bevy é multiplicada em espaço linear).
fn vcol(c: Rgb, shade: f32) -> [f32; 4] {
    let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
    [
        lin.red * shade,
        lin.green * shade,
        lin.blue * shade,
        1.0,
    ]
}

fn darker(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

impl Builder {
    fn new() -> Self {
        Self {
            pos: Vec::new(),
            uv: Vec::new(),
            col: Vec::new(),
            idx: Vec::new(),
        }
    }

    fn vert(&mut self, p: Vec3, uv: Vec2, c: [f32; 4]) -> u32 {
        self.pos.push(p.to_array());
        self.uv.push(uv.to_array());
        self.col.push(c);
        (self.pos.len() - 1) as u32
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        mesh.insert_indices(Indices::U32(self.idx));
        mesh.compute_smooth_normals();
        mesh
    }

    /// Tubo vertical de seção elíptica: anéis `(y, rx, rz, cz, cor,
    /// shade)` de baixo para cima. O sombreamento angular clareia as
    /// costas (+Z, lado da câmera/luar) e escurece a frente — reforça
    /// o volume mesmo quando o wash está fraco.
    fn tube_y(
        &mut self,
        rings: &[(f32, f32, f32, f32, Rgb, f32)],
        seg: u32,
        cap_bottom: bool,
        cap_top: bool,
    ) {
        let cols = seg + 1;
        let base = self.pos.len() as u32;
        let n = rings.len();
        for (i, &(y, rx, rz, cz, color, shade)) in rings.iter().enumerate() {
            for j in 0..cols {
                let a = j as f32 / seg as f32 * TAU;
                let (s, c) = a.sin_cos();
                let p = Vec3::new(rx * c, y, cz + rz * s);
                let ang_shade = 0.90 + 0.10 * (0.5 + 0.5 * s);
                let uv = Vec2::new(j as f32 / seg as f32, i as f32 / (n - 1).max(1) as f32);
                self.vert(p, uv, vcol(color, shade * ang_shade));
            }
        }
        let at = |i: u32, j: u32| base + i * cols + j;
        for i in 0..(n as u32 - 1) {
            for j in 0..seg {
                self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
        if cap_bottom {
            let (y, _, _, cz, color, shade) = rings[0];
            let center = self.vert(Vec3::new(0.0, y, cz), Vec2::new(0.5, 0.0), vcol(color, shade * 0.7));
            for j in 0..seg {
                self.tri(center, at(0, j), at(0, j + 1));
            }
        }
        if cap_top {
            let (y, _, _, cz, color, shade) = rings[n - 1];
            let center = self.vert(Vec3::new(0.0, y, cz), Vec2::new(0.5, 1.0), vcol(color, shade));
            let top = n as u32 - 1;
            for j in 0..seg {
                self.tri(center, at(top, j + 1), at(top, j));
            }
        }
    }

    /// Membro afunilado de `a` até `b`: perfil `(t, raio)` ao longo do
    /// eixo. `inner` escurece o lado voltado para `inner_dir` (AO entre
    /// as pernas / sob o braço).
    #[allow(clippy::too_many_arguments)]
    fn limb(
        &mut self,
        a: Vec3,
        b: Vec3,
        profile: &[(f32, f32)],
        color: Rgb,
        shade: f32,
        seg: u32,
        cap_start: bool,
        cap_end: bool,
    ) {
        let axis = (b - a).normalize_or_zero();
        let helper = if axis.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let u = axis.cross(helper).normalize_or_zero();
        let v = u.cross(axis);
        let cols = seg + 1;
        let base = self.pos.len() as u32;
        let n = profile.len();
        for &(t, r) in profile {
            let center = a.lerp(b, t);
            for j in 0..cols {
                let ang = j as f32 / seg as f32 * TAU;
                let (s, c) = ang.sin_cos();
                let dir = u * c + v * s;
                // costas (+Z) um pouco mais claras, como no tube_y
                let ang_shade = 0.92 + 0.08 * (0.5 + 0.5 * dir.z);
                let uv = Vec2::new(j as f32 / seg as f32, t);
                self.vert(center + dir * r, uv, vcol(color, shade * ang_shade));
            }
        }
        let at = |i: u32, j: u32| base + i * cols + j;
        for i in 0..(n as u32 - 1) {
            for j in 0..seg {
                self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
        if cap_start {
            let center = self.vert(a, Vec2::new(0.5, 0.0), vcol(color, shade * 0.75));
            for j in 0..seg {
                self.tri(center, at(0, j), at(0, j + 1));
            }
        }
        if cap_end {
            let center = self.vert(b, Vec2::new(0.5, 1.0), vcol(color, shade));
            let top = n as u32 - 1;
            for j in 0..seg {
                self.tri(center, at(top, j + 1), at(top, j));
            }
        }
    }

    /// Elipsoide (deltoide, cabelo, tênis, mão, capuz...). `noise`
    /// desloca vértices deterministicamente (volume de cabelo cacheado).
    #[allow(clippy::too_many_arguments)]
    fn ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        color: Rgb,
        shade: f32,
        seg: u32,
        rings: u32,
        noise: f32,
    ) {
        let cols = seg + 1;
        let base = self.pos.len() as u32;
        for i in 0..=rings {
            let phi = -PI / 2.0 + PI * (i as f32 / rings as f32);
            let (sp, cp) = phi.sin_cos();
            for j in 0..cols {
                let a = j as f32 / seg as f32 * TAU;
                let (s, c) = a.sin_cos();
                let mut p = center
                    + Vec3::new(radii.x * cp * c, radii.y * sp, radii.z * cp * s);
                if noise > 0.0 {
                    let h = ((p.x * 913.7 + p.y * 517.3 + p.z * 731.9).sin() * 43758.5)
                        .fract()
                        .abs();
                    let dir = (p - center).normalize_or_zero();
                    p += dir * (h - 0.5) * 2.0 * noise;
                }
                // parte de baixo mais escura (AO sob queixo/capuz/tênis)
                let under = 0.78 + 0.22 * (0.5 + 0.5 * sp);
                let ang_shade = 0.92 + 0.08 * (0.5 + 0.5 * s * cp);
                let uv = Vec2::new(j as f32 / seg as f32, i as f32 / rings as f32);
                self.vert(p, uv, vcol(color, shade * under * ang_shade));
            }
        }
        let at = |i: u32, j: u32| base + i * cols + j;
        for i in 0..rings {
            for j in 0..seg {
                self.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            }
        }
    }
}

// ---------- construção do corpo (por região, fundida) ----------
// Todas as funções escrevem num Builder com `off` = posição do pivô da
// região, para o mesmo código servir à parte articulada (off=0) e aos
// meshes fundidos de LOD (off = altura do pivô).

/// Parte de baixo efetiva: saia só no arquétipo 1, legging só nele
/// também (no 0 viram shorts/calça — o look é compartilhado).
fn bottom_kind(arch: usize, look: &Look) -> u8 {
    match (arch, look.bottom) {
        (0, 3) => 1,
        (0, 2) => 0,
        (_, b) => b,
    }
}

fn build_shoe(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
    // tênis: sola clara achatada + cabedal com biqueira para -Z
    let seg = seg.saturating_sub(2).max(4);
    let sole = [0.82, 0.82, 0.80];
    b.ellipsoid(
        off + Vec3::new(0.0, -0.905, -0.038),
        Vec3::new(0.056, 0.020, 0.135),
        sole,
        0.85,
        seg,
        3,
        0.0,
    );
    b.ellipsoid(
        off + Vec3::new(0.0, -0.878, -0.030),
        Vec3::new(0.052, 0.042, 0.125),
        look.shoe,
        0.95,
        seg,
        4,
        0.0,
    );
    // calcanhar um pouco mais alto atrás (só onde há detalhe)
    if seg >= 6 {
        b.ellipsoid(
        off + Vec3::new(0.0, -0.862, 0.055),
        Vec3::new(0.050, 0.052, 0.055),
            darker(look.shoe, 0.85),
            0.9,
            seg,
            4,
            0.0,
        );
    }
}

/// Perna com pivô no quadril (geometria desce até o tênis em y≈-0.92).
fn build_leg(b: &mut Builder, off: Vec3, arch: &Arch, arch_i: usize, look: &Look, seg: u32) {
    let kind = bottom_kind(arch_i, look);
    let knee = off + Vec3::new(0.0, -0.44, -0.012);
    let ankle = off + Vec3::new(0.0, -0.825, 0.008);
    let hip = off + Vec3::new(0.0, 0.02, 0.0);
    let tr = arch.thigh_r;
    match kind {
        0 => {
            // calça: coxa e canela com folga de tecido, barra no tornozelo
            b.limb(hip, knee, &[(0.0, tr + 0.020), (0.55, tr * 0.82), (1.0, 0.066)],
                   look.bottom_color, 0.92, seg, false, false);
            b.limb(knee, ankle, &[(0.0, 0.066), (0.35, 0.062), (0.8, 0.050), (1.0, 0.056)],
                   look.bottom_color, 0.88, seg, false, false);
        }
        2 => {
            // legging: justa, segue a panturrilha
            b.limb(hip, knee, &[(0.0, tr + 0.004), (0.6, tr * 0.78), (1.0, 0.058)],
                   look.bottom_color, 0.95, seg, false, false);
            b.limb(knee, ankle, &[(0.0, 0.058), (0.30, 0.060), (0.75, 0.042), (1.0, 0.034)],
                   look.bottom_color, 0.92, seg, false, false);
        }
        _ => {
            // shorts/saia: coxa de pele (o shorts/saia mora no quadril)
            b.limb(hip, knee, &[(0.0, tr), (0.5, tr * 0.84), (1.0, 0.058)],
                   look.skin, 0.97, seg, false, false);
            b.limb(knee, ankle, &[(0.0, 0.058), (0.28, 0.061), (0.72, 0.041), (1.0, 0.033)],
                   look.skin, 0.95, seg, false, false);
        }
    }
    build_shoe(b, off, look, seg);
}

/// Quadril/pélvis com pivô em HIP_Y (shorts e saia incluídos aqui).
fn build_pelvis(b: &mut Builder, off: Vec3, arch: &Arch, arch_i: usize, look: &Look, seg: u32) {
    let kind = bottom_kind(arch_i, look);
    let c = look.bottom_color;
    let hip = arch.hip_rx;
    // tube_y não tem offset: desloca os anéis em y e usa cz para z;
    // o offset x do quadril é sempre 0 nas partes fundidas/articuladas.
    let y = |dy: f32| off.y + dy;
    match kind {
        1 => {
            // shorts: volume solto, barra acima do meio da coxa
            b.tube_y(
                &[
                    (y(-0.205), hip * 0.92, 0.112, off.z, darker(c, 0.82), 0.9),
                    (y(-0.16), hip * 1.04, 0.122, off.z, c, 0.95),
                    (y(-0.04), hip * 1.05, 0.126, off.z, c, 1.0),
                    (y(0.06), hip * 0.99, 0.120, off.z, c, 1.0),
                    (y(0.14), arch.waist_rx * 1.04, 0.108, off.z, darker(c, 0.9), 0.95),
                ],
                seg, false, true,
            );
        }
        3 => {
            // saia: cintura marcada abrindo até acima do joelho
            b.tube_y(
                &[
                    (y(-0.30), hip * 1.38, 0.175, off.z, darker(c, 0.85), 0.9),
                    (y(-0.16), hip * 1.16, 0.145, off.z, c, 0.96),
                    (y(-0.02), hip * 1.00, 0.122, off.z, c, 1.0),
                    (y(0.10), arch.waist_rx * 1.02, 0.104, off.z, c, 1.0),
                    (y(0.16), arch.waist_rx * 0.98, 0.100, off.z, darker(c, 0.9), 0.95),
                ],
                seg, false, true,
            );
        }
        _ => {
            // calça/legging: quadril e cintura da calça
            b.tube_y(
                &[
                    (y(-0.15), hip * 0.84, 0.104, off.z, darker(c, 0.8), 0.9),
                    (y(-0.05), hip * 0.99, 0.120, off.z, c, 0.97),
                    (y(0.05), hip, 0.122, off.z, c, 1.0),
                    (y(0.13), arch.waist_rx * 1.05, 0.108, off.z, c, 1.0),
                    (y(0.17), arch.waist_rx * 1.02, 0.104, off.z, darker(c, 0.88), 0.95),
                ],
                seg, false, true,
            );
        }
    }
}

/// Tronco com pivô em TORSO_Y: barra, cintura, peito, ombros, gola.
/// Regata estreita e mostra ombro de pele; moletom engrossa e ganha
/// capuz caído nas costas (muito legível de trás).
fn build_torso(b: &mut Builder, off: Vec3, arch: &Arch, look: &Look, seg: u32) {
    let tank = look.sleeve == 1;
    let hoodie = look.sleeve == 3;
    let bulk = if hoodie { 1.07 } else if tank { 0.94 } else { 1.0 };
    let c = look.shirt;
    let y = |dy: f32| off.y + dy;
    let chest = arch.chest_rx * bulk;
    let waist = arch.waist_rx * bulk;
    let rz = arch.chest_rz * bulk;
    let top_rx = if tank { chest * 0.72 } else { chest * 0.88 };
    b.tube_y(
        &[
            (y(-0.10), arch.hip_rx * bulk * 1.02, rz * 1.02, off.z, darker(c, 0.78), 0.9),
            (y(-0.03), arch.hip_rx * bulk, rz, off.z, c, 0.96),
            (y(0.10), waist, rz * 0.94, off.z - 0.004, c, 1.0),
            (y(0.24), chest * 0.97, rz, off.z - 0.002, c, 1.0),
            (y(0.36), chest, rz * 1.02, off.z, c, 1.0),
            (y(0.44), top_rx, rz * 0.92, off.z + 0.004, c, 0.99),
            (y(0.50), 0.088, 0.078, off.z + 0.006, darker(c, 0.82), 0.95),
            (y(0.525), 0.070, 0.064, off.z + 0.006, darker(c, 0.72), 0.92),
        ],
        seg, true, true,
    );
    if tank {
        // ombros/trapézio de pele saindo da regata
        for side in [-1.0, 1.0] {
            b.ellipsoid(
                off + Vec3::new(side * arch.shoulder_x * 0.82, 0.455, 0.0),
                Vec3::new(0.075, 0.055, 0.070),
                look.skin,
                0.98,
                seg - 3,
                5,
                0.0,
            );
        }
    }
    if hoodie {
        // capuz caído entre as escápulas + cordão... (só o volume)
        b.ellipsoid(
            off + Vec3::new(0.0, 0.42, 0.115),
            Vec3::new(0.115, 0.095, 0.062),
            darker(c, 0.85),
            0.95,
            seg - 2,
            6,
            0.0,
        );
    }
}

/// Cabeça com pivô em NECK_Y: pescoço, crânio com mandíbula, cabelo
/// com volume/estilo ou boné com aba para o palco (-Z).
fn build_head(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
    // pescoço (some dentro da gola; aparece no perfil)
    b.limb(
        off + Vec3::new(0.0, -0.05, 0.004),
        off + Vec3::new(0.0, 0.075, 0.0),
        &[(0.0, 0.056), (1.0, 0.050)],
        look.skin,
        0.88,
        seg - 4,
        false,
        false,
    );
    // crânio: queixo -> mandíbula -> maçã -> têmpora -> coroa
    let y = |dy: f32| off.y + dy;
    b.tube_y(
        &[
            (y(0.045), 0.052, 0.062, off.z - 0.006, look.skin, 0.9),
            (y(0.085), 0.074, 0.084, off.z - 0.004, look.skin, 0.97),
            (y(0.145), 0.087, 0.099, off.z, look.skin, 1.0),
            (y(0.200), 0.089, 0.101, off.z + 0.002, look.skin, 1.0),
            (y(0.245), 0.076, 0.090, off.z + 0.004, look.skin, 0.99),
            (y(0.278), 0.038, 0.052, off.z + 0.005, look.skin, 0.97),
        ],
        seg, true, true,
    );
    let hair = look.hair;
    let cap_top = |b: &mut Builder, long: bool| {
        // copa do boné + aba para o palco
        b.ellipsoid(off + Vec3::new(0.0, 0.212, 0.012), Vec3::new(0.099, 0.076, 0.109),
                    look.cap, 1.0, seg - 1, 6, 0.0);
        b.ellipsoid(off + Vec3::new(0.0, 0.188, -0.132), Vec3::new(0.086, 0.013, 0.092),
                    darker(look.cap, 0.9), 0.95, seg - 2, 4, 0.0);
        if long {
            b.ellipsoid(off + Vec3::new(0.0, 0.045, 0.062), Vec3::new(0.096, 0.175, 0.070),
                        hair, 0.96, seg - 2, 7, 0.0);
        } else {
            b.ellipsoid(off + Vec3::new(0.0, 0.165, 0.030), Vec3::new(0.093, 0.062, 0.100),
                        hair, 0.95, seg - 2, 5, 0.0);
        }
    };
    match look.hair_style {
        1 => {
            // longo: topo + painel nas costas até o meio das escápulas
            b.ellipsoid(off + Vec3::new(0.0, 0.205, 0.020), Vec3::new(0.096, 0.082, 0.105),
                        hair, 1.0, seg - 1, 6, 0.0);
            b.ellipsoid(off + Vec3::new(0.0, 0.055, 0.064), Vec3::new(0.100, 0.205, 0.072),
                        hair, 0.97, seg - 2, 8, 0.0);
        }
        2 => {
            // coque
            b.ellipsoid(off + Vec3::new(0.0, 0.202, 0.020), Vec3::new(0.094, 0.080, 0.104),
                        hair, 1.0, seg - 1, 6, 0.0);
            b.ellipsoid(off + Vec3::new(0.0, 0.272, 0.068), Vec3::new(0.050, 0.048, 0.050),
                        darker(hair, 0.92), 0.97, seg - 3, 5, 0.0);
        }
        3 => {
            // cacheado volumoso (ruído determinístico na superfície)
            b.ellipsoid(off + Vec3::new(0.0, 0.190, 0.016), Vec3::new(0.106, 0.104, 0.111),
                        hair, 1.0, seg, 8, 0.011);
        }
        4 => {
            // raspado: camada fina colada no crânio
            b.ellipsoid(off + Vec3::new(0.0, 0.198, 0.014), Vec3::new(0.091, 0.078, 0.102),
                        darker(hair, 1.15), 0.96, seg - 1, 6, 0.0);
        }
        5 => {
            // rabo de cavalo
            b.ellipsoid(off + Vec3::new(0.0, 0.204, 0.020), Vec3::new(0.095, 0.081, 0.104),
                        hair, 1.0, seg - 1, 6, 0.0);
            b.limb(off + Vec3::new(0.0, 0.245, 0.088), off + Vec3::new(0.0, -0.03, 0.138),
                   &[(0.0, 0.044), (0.5, 0.036), (1.0, 0.020)], hair, 0.96, seg - 4, false, true);
        }
        6 => cap_top(b, false),
        7 => cap_top(b, true),
        8 => {} // careca: só o crânio (pega rim do wash bonito)
        _ => {
            // curto
            b.ellipsoid(off + Vec3::new(0.0, 0.202, 0.018), Vec3::new(0.094, 0.082, 0.104),
                        hair, 1.0, seg - 1, 6, 0.0);
        }
    }
}

/// Braço superior com pivô no ombro (desce até o cotovelo em y≈-0.29).
fn build_upper_arm(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
    let elbow = off + Vec3::new(0.0, -0.29, 0.010);
    let shoulder = off + Vec3::new(0.0, -0.02, 0.0);
    let skin_arm = look.sleeve == 1;
    // deltoide
    b.ellipsoid(
        off + Vec3::new(0.0, -0.035, 0.0),
        Vec3::new(0.064, 0.078, 0.064),
        if skin_arm { look.skin } else { look.shirt },
        1.0,
        seg - 1,
        5,
        0.0,
    );
    match look.sleeve {
        1 => {
            b.limb(shoulder, elbow, &[(0.0, 0.056), (0.5, 0.050), (1.0, 0.041)],
                   look.skin, 0.98, seg, false, false);
        }
        2 | 3 => {
            // manga longa/moletom até o cotovelo (continua no antebraço)
            b.limb(shoulder, elbow, &[(0.0, 0.064), (0.5, 0.056), (1.0, 0.048)],
                   look.shirt, 0.98, seg, false, false);
        }
        _ => {
            // camiseta: manga larga cobrindo ~45% + braço de pele
            let sleeve_end = shoulder.lerp(elbow, 0.46);
            b.limb(shoulder, sleeve_end, &[(0.0, 0.070), (0.8, 0.066), (1.0, 0.070)],
                   look.shirt, 0.98, seg, false, false);
            b.limb(shoulder.lerp(elbow, 0.38), elbow, &[(0.0, 0.052), (1.0, 0.041)],
                   look.skin, 0.98, seg, false, false);
        }
    }
}

/// Antebraço+mão com pivô no cotovelo (desce até y≈-0.32).
fn build_forearm(b: &mut Builder, off: Vec3, look: &Look, seg: u32) {
    let wrist = off + Vec3::new(0.0, -0.265, 0.0);
    if look.sleeve == 2 || look.sleeve == 3 {
        b.limb(off, wrist, &[(0.0, 0.047), (0.4, 0.044), (0.92, 0.036), (1.0, 0.040)],
               look.shirt, 0.96, seg, false, false);
    } else {
        b.limb(off, wrist, &[(0.0, 0.042), (0.35, 0.045), (1.0, 0.029)],
               look.skin, 0.98, seg, false, false);
    }
    // mão achatada, dedos para baixo
    b.ellipsoid(
        off + Vec3::new(0.0, -0.312, -0.004),
        Vec3::new(0.033, 0.056, 0.019),
        look.skin,
        0.97,
        seg - 2,
        4,
        0.0,
    );
}

// ---------- meshes por LOD (cache por arquétipo × look) ----------
#[derive(Clone)]
struct MeshSet {
    pelvis: Handle<Mesh>,
    leg: Handle<Mesh>,
    lower: Handle<Mesh>, // quadril+pernas fundidos (meio)
    body: Handle<Mesh>,  // corpo inteiro fundido (longe)
    torso: Handle<Mesh>,
    head: Handle<Mesh>,
    upper: Handle<Mesh>,
    fore: Handle<Mesh>,
    arm: Handle<Mesh>, // braço+antebraço fundidos, cotovelo dobrado
}

fn build_mesh_set(
    meshes: &mut Assets<Mesh>,
    arch_i: usize,
    look: &Look,
    lod: u8,
    torso_head: &(Handle<Mesh>, Handle<Mesh>),
) -> MeshSet {
    let arch = &ARCHS[arch_i];
    // segmentos por LOD: perto 10/8, meio 10/7, longe 7/6 (tronco/membro)
    let (seg_body, seg_limb) = match lod {
        0 => (10, 8),
        1 => (10, 7),
        _ => (7, 6),
    };
    let mut b = Builder::new();
    build_pelvis(&mut b, Vec3::ZERO, arch, arch_i, look, seg_body);
    let pelvis = meshes.add(b.finish());

    let mut b = Builder::new();
    build_leg(&mut b, Vec3::ZERO, arch, arch_i, look, seg_limb);
    let leg = meshes.add(b.finish());

    let mut b = Builder::new();
    build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, seg_body);
    build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, seg_limb);
    build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, seg_limb);
    let lower = meshes.add(b.finish());

    // corpo fundido (longe): tudo numa geometria só, segmentos menores
    let mut b = Builder::new();
    build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 7);
    build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
    build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
    build_torso(&mut b, Vec3::new(0.0, TORSO_Y, 0.0), arch, look, 7);
    build_head(&mut b, Vec3::new(0.0, NECK_Y, 0.0), look, 7);
    let body = meshes.add(b.finish());

    let mut b = Builder::new();
    build_upper_arm(&mut b, Vec3::ZERO, look, seg_limb);
    let upper = meshes.add(b.finish());

    let mut b = Builder::new();
    build_forearm(&mut b, Vec3::ZERO, look, seg_limb);
    let fore = meshes.add(b.finish());

    // braço fundido: antebraço já dobrado para a frente (pose natural
    // mesmo sem articulação de cotovelo)
    let mut b = Builder::new();
    build_upper_arm(&mut b, Vec3::ZERO, look, seg_limb);
    let elbow = Vec3::new(0.0, -0.29, 0.010);
    // gira o antebraço ~0,38 rad para a frente em torno do cotovelo:
    // constrói deslocado e inclinado via dois trechos de limb
    let wrist = elbow + Vec3::new(0.0, -0.245, -0.098);
    if look.sleeve == 2 || look.sleeve == 3 {
        b.limb(elbow, wrist, &[(0.0, 0.047), (0.5, 0.042), (1.0, 0.038)],
               look.shirt, 0.96, seg_limb, false, false);
    } else {
        b.limb(elbow, wrist, &[(0.0, 0.042), (0.35, 0.045), (1.0, 0.029)],
               look.skin, 0.98, seg_limb, false, false);
    }
    b.ellipsoid(wrist + Vec3::new(0.0, -0.042, -0.014), Vec3::new(0.033, 0.056, 0.019),
                look.skin, 0.97, seg_limb - 2, 4, 0.0);
    let arm = meshes.add(b.finish());

    MeshSet {
        pelvis,
        leg,
        lower,
        body,
        torso: torso_head.0.clone(),
        head: torso_head.1.clone(),
        upper,
        fore,
        arm,
    }
}

// ---------- texturas procedurais ----------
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

/// Tecido quase branco (multiplica a vertex color): dobras verticais
/// suaves + grão fino. Sutil de propósito — é sombreamento, não estampa.
fn fabric_texture() -> Image {
    make_image(128, 128, |x, y| {
        let u = x as f32 / 128.0;
        let fold = 0.93 + 0.07 * (u * TAU * 9.0).sin().abs();
        let fold2 = 0.97 + 0.03 * (u * TAU * 23.0 + 1.7).sin();
        let grain = (((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) % 1000)
            as f32
            / 1000.0
            - 0.5)
            * 0.05;
        let v = ((fold * fold2 + grain).clamp(0.80, 1.0) * 255.0) as u8;
        [v, v, v, 255]
    })
}

/// Disco radial para a sombra de contato falsa.
fn shadow_texture() -> Image {
    make_image(64, 64, |x, y| {
        let dx = x as f32 / 63.0 - 0.5;
        let dy = y as f32 / 63.0 - 0.5;
        let d = (dx * dx + dy * dy).sqrt() * 2.0;
        let a = (1.0 - d).clamp(0.0, 1.0);
        let a = a * a * (3.0 - 2.0 * a);
        [0, 0, 0, (a * 165.0) as u8]
    })
}

// ---------- spawn ----------
fn spawn_crowd(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut rng = Rng(0x5EED_2026_1214);
    let looks = make_looks(&mut rng);

    // Um material para todo o corpo: a cor vem da vertex color, o
    // tecido da textura, e a luz é a da cena (wash + luar). Emissivo
    // só um respiro azulado de céu para o preto não virar buraco.
    let body_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(fabric_texture())),
        emissive: LinearRgba::new(0.0025, 0.0035, 0.0075, 1.0),
        perceptual_roughness: 0.88,
        metallic: 0.0,
        ..default()
    });
    let phone_mesh = meshes.add(Cuboid::new(0.075, 0.15, 0.012));
    let phone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.92, 1.0),
        emissive: LinearRgba::new(1.8, 2.1, 2.6, 1.0),
        unlit: true,
        ..default()
    });
    // sombra de contato: disco radial transparente sob os pés
    let shadow_mesh = {
        let mut b = Builder::new();
        let seg = 20u32;
        let center = b.vert(Vec3::ZERO, Vec2::new(0.5, 0.5), [1.0, 1.0, 1.0, 1.0]);
        let mut ring = Vec::new();
        for j in 0..=seg {
            let a = j as f32 / seg as f32 * TAU;
            let (s, c) = a.sin_cos();
            ring.push(b.vert(
                Vec3::new(c, 0.0, s),
                Vec2::new(0.5 + 0.5 * c, 0.5 + 0.5 * s),
                [1.0, 1.0, 1.0, 1.0],
            ));
        }
        for j in 0..seg as usize {
            b.tri(center, ring[j + 1], ring[j]);
        }
        meshes.add(b.finish())
    };
    let shadow_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(shadow_texture())),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });

    // Posições: densidade maior no centro/frente do palco, espaçamento
    // mínimo menor no núcleo (ombros quase encostando = massa humana,
    // oclusão entre pessoas vende a multidão) e pares de amigos.
    let mut homes: Vec<Vec3> = Vec::with_capacity(CROWD_COUNT);
    let mut grid: HashMap<(i32, i32), Vec<Vec3>> = Default::default();
    let mut attempts = 0;
    while homes.len() < CROWD_COUNT && attempts < 120_000 {
        attempts += 1;
        let (x, z) = if !homes.is_empty() && rng.f32() < 0.16 {
            // amigo do lado de alguém já posicionado
            let base = homes[rng.pick(homes.len())];
            let a = rng.range(0.0, TAU);
            let d = rng.range(0.58, 0.85);
            (base.x + a.cos() * d, base.z + a.sin() * d * 0.8)
        } else {
            (rng.range(-25.0, 25.0), rng.range(-19.5, 21.0))
        };
        if !(-25.5..=25.5).contains(&x) || !(-20.0..=21.5).contains(&z) {
            continue;
        }
        let center = (-(x / 16.5).powi(2)).exp();
        let front = 0.55 + 0.45 * ((21.0 - z) / 40.5);
        if rng.f32() > 0.20 + 0.80 * center * front {
            continue;
        }
        let min_d = 0.80 - 0.20 * center * front;
        let cell = ((x / 0.9) as i32, (z / 0.9) as i32);
        let mut ok = true;
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(v) = grid.get(&(cell.0 + dx, cell.1 + dz)) {
                    if v.iter().any(|p: &Vec3| (p.x - x).hypot(p.z - z) < min_d) {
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

    let mut set_cache: HashMap<(usize, usize, u8), MeshSet> = HashMap::new();
    let mut torso_head_cache: HashMap<(usize, usize), (Handle<Mesh>, Handle<Mesh>)> =
        HashMap::new();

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
        // curva de entrada com desvio lateral (não anda em linha reta)
        let mid = entry.lerp(home, 0.5);
        let dir = (home - entry).normalize_or_zero();
        let perp = Vec3::new(-dir.z, 0.0, dir.x);
        let curve = mid + perp * rng.range(-5.0, 5.0);
        let walk_dist = entry.distance(curve) + curve.distance(home);

        let arch_i = if rng.f32() < 0.52 { 0 } else { 1 };
        let look_i = rng.pick(LOOKS);
        let look = &looks[look_i];
        // LOD pelo lugar na pista (perto da câmera = mais articulação)
        let lod: u8 = if home.z > 8.0 {
            0
        } else if home.z > -6.0 {
            1
        } else {
            2
        };
        let near = home.z > 8.0;
        let far = home.z < -10.0;
        let has_phone = !far && rng.f32() < if near { 0.30 } else { 0.18 };
        let height = if arch_i == 0 {
            rng.range(0.94, 1.08)
        } else {
            rng.range(0.90, 1.03)
        };
        let width = rng.range(0.90, 1.10) + if rng.f32() < 0.08 { 0.08 } else { 0.0 };
        // quase todos de frente pro palco; alguns virados pro amigo
        let home_yaw = if rng.f32() < 0.07 {
            rng.range(-0.55, 0.55)
        } else {
            rng.range(-0.16, 0.16)
        };

        let torso_head = torso_head_cache
            .entry((arch_i, look_i))
            .or_insert_with(|| {
                let mut b = Builder::new();
                build_torso(&mut b, Vec3::ZERO, &ARCHS[arch_i], look, 10);
                let torso = meshes.add(b.finish());
                let mut b = Builder::new();
                build_head(&mut b, Vec3::ZERO, look, 10);
                let head = meshes.add(b.finish());
                (torso, head)
            })
            .clone();
        let set = set_cache
            .entry((arch_i, look_i, lod))
            .or_insert_with(|| build_mesh_set(&mut meshes, arch_i, look, lod, &torso_head))
            .clone();

        let mut pose = Pose::default();
        pose.arm_l = 0.18;
        pose.arm_r = 0.18;
        let person = Person {
            home,
            entry,
            curve,
            walk_dist,
            presence: 0.0,
            arrival_rank,
            phase: rng.range(0.0, TAU),
            seed: rng.f32(),
            style: rng.pick(4) as u8,
            groove: rng.weighted(&[0.55, 0.30, 0.15]) as u8,
            height,
            width,
            home_yaw,
            excitement: 0.0,
            phone: has_phone,
            phone_glow: 0.0,
            pose,
            world_pos: entry,
            visible: false,
        };
        let root = commands
            .spawn((
                person,
                Transform::from_translation(entry)
                    .with_scale(Vec3::new(width, height, width)),
                Visibility::Hidden,
            ))
            .id();

        let arch = &ARCHS[arch_i];
        let mut spawn_part = |commands: &mut Commands,
                              kind: u8,
                              mesh: &Handle<Mesh>,
                              base: Vec3|
         -> Entity {
            commands
                .spawn((
                    Part {
                        person: root,
                        kind,
                        base,
                    },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(body_mat.clone()),
                    Transform::from_translation(base),
                ))
                .id()
        };

        // braço direito recebe a lanterninha; devolve a entidade-mão
        let mut hand_r: Option<Entity> = None;
        let mut children: Vec<Entity> = Vec::with_capacity(6);
        match lod {
            0 => {
                children.push(spawn_part(&mut commands, PART_PELVIS, &set.pelvis,
                                         Vec3::new(0.0, HIP_Y, 0.0)));
                children.push(spawn_part(&mut commands, PART_LEG_L, &set.leg,
                                         Vec3::new(-arch.hip_x, HIP_Y, 0.0)));
                children.push(spawn_part(&mut commands, PART_LEG_R, &set.leg,
                                         Vec3::new(arch.hip_x, HIP_Y, 0.0)));
                let torso = spawn_part(&mut commands, PART_TORSO, &set.torso,
                                       Vec3::new(0.0, TORSO_Y, 0.0));
                let head = spawn_part(&mut commands, PART_HEAD, &set.head,
                                      Vec3::new(0.0, NECK_Y - TORSO_Y, 0.0));
                commands.entity(torso).add_child(head);
                for (upper_kind, fore_kind, side) in [
                    (PART_UPPER_L, PART_FORE_L, -1.0),
                    (PART_UPPER_R, PART_FORE_R, 1.0),
                ] {
                    let upper = spawn_part(
                        &mut commands, upper_kind, &set.upper,
                        Vec3::new(side * arch.shoulder_x, SHOULDER_Y - TORSO_Y, 0.0),
                    );
                    let fore = spawn_part(&mut commands, fore_kind, &set.fore,
                                          Vec3::new(0.0, -0.29, 0.010));
                    commands.entity(upper).add_child(fore);
                    commands.entity(torso).add_child(upper);
                    if side > 0.0 {
                        hand_r = Some(fore);
                    }
                }
                children.push(torso);
            }
            1 => {
                children.push(spawn_part(&mut commands, PART_LOWER, &set.lower, Vec3::ZERO));
                let torso = spawn_part(&mut commands, PART_TORSO, &set.torso,
                                       Vec3::new(0.0, TORSO_Y, 0.0));
                let head = spawn_part(&mut commands, PART_HEAD, &set.head,
                                      Vec3::new(0.0, NECK_Y - TORSO_Y, 0.0));
                commands.entity(torso).add_child(head);
                for (kind, side) in [(PART_ARM_L, -1.0), (PART_ARM_R, 1.0)] {
                    let arm = spawn_part(
                        &mut commands, kind, &set.arm,
                        Vec3::new(side * arch.shoulder_x, SHOULDER_Y - TORSO_Y, 0.0),
                    );
                    commands.entity(torso).add_child(arm);
                    if side > 0.0 {
                        hand_r = Some(arm);
                    }
                }
                children.push(torso);
            }
            _ => {
                children.push(spawn_part(&mut commands, PART_BODY, &set.body, Vec3::ZERO));
                for (kind, side) in [(PART_ARM_L, -1.0), (PART_ARM_R, 1.0)] {
                    let arm = spawn_part(
                        &mut commands, kind, &set.arm,
                        Vec3::new(side * arch.shoulder_x, SHOULDER_Y, 0.0),
                    );
                    children.push(arm);
                    if side > 0.0 {
                        hand_r = Some(arm);
                    }
                }
            }
        }
        commands.entity(root).add_children(&children);

        if has_phone {
            if let Some(hand) = hand_r {
                let attach = if lod == 0 {
                    Vec3::new(0.0, -0.345, -0.030)
                } else {
                    Vec3::new(0.0, -0.585, -0.125)
                };
                let phone = commands
                    .spawn((
                        PhoneLight { person: root },
                        Mesh3d(phone_mesh.clone()),
                        MeshMaterial3d(phone_mat.clone()),
                        Transform::from_translation(attach)
                            .with_rotation(Quat::from_rotation_x(0.45))
                            .with_scale(Vec3::ZERO),
                    ))
                    .id();
                commands.entity(hand).add_child(phone);
            }
        }

        // sombra de contato (perto/meio): entidade solta no mundo,
        // posicionada pelo apply_pose (não pula junto com a pessoa)
        if lod < 2 {
            commands.spawn((
                Part {
                    person: root,
                    kind: PART_SHADOW,
                    base: Vec3::ZERO,
                },
                Mesh3d(shadow_mesh.clone()),
                MeshMaterial3d(shadow_mat.clone()),
                Transform::from_scale(Vec3::ZERO),
            ));
        }
    }
}

// ---------- comportamento ----------
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Spring exponencial: taxas diferentes por canal criam a defasagem
/// natural entre quadril, tronco, cabeça e antebraço.
fn spring(cur: f32, target: f32, rate: f32, dt: f32) -> f32 {
    cur + (target - cur) * (1.0 - (-rate * dt).exp())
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
    let bp = music.beat_phase;
    let pulse = music.pulse();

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
    let buildup = st == "BUILDUP";

    for (mut p, mut tr, mut vis) in &mut q {
        // --- entrada / saída caminhando (velocidade em m/s reais) ---
        let target = if p.arrival_rank < visible_fraction { 1.0 } else { 0.0 };
        let walk_speed = if target > p.presence { 1.45 } else { 1.10 };
        let rate = walk_speed / p.walk_dist.max(1.0);
        p.presence =
            (p.presence + (target - p.presence).clamp(-rate * dt, rate * dt)).clamp(0.0, 1.0);
        if p.presence <= 0.002 {
            *vis = Visibility::Hidden;
            p.visible = false;
            continue;
        }
        *vis = Visibility::Inherited;
        p.visible = true;
        let walk = smoothstep(0.0, 1.0, p.presence);
        let walking = if p.presence < 0.995 { 1.0 - walk * 0.55 } else { 0.0 };
        // curva quadrática entry -> curve -> home
        let a = p.entry.lerp(p.curve, walk);
        let bpos = p.curve.lerp(p.home, walk);
        let mut pos = a.lerp(bpos, walk);
        // direção do passo (derivada da curva) para virar o corpo
        let deriv = (p.curve - p.entry) * (2.0 * (1.0 - walk))
            + (p.home - p.curve) * (2.0 * walk);
        let walk_yaw = (-deriv.x).atan2(-deriv.z);
        let yaw = if walking > 0.01 {
            // mistura direção do passo -> frente do palco ao chegar;
            // ângulos desembrulhados perto de home_yaw p/ não girar 360°
            let mut wy = walk_yaw;
            while wy - p.home_yaw > PI {
                wy -= TAU;
            }
            while wy - p.home_yaw < -PI {
                wy += TAU;
            }
            wy + (p.home_yaw - wy) * smoothstep(0.72, 1.0, walk)
        } else {
            p.home_yaw
        };

        // --- empolgação individual (inalterada) ---
        let mut exc_target = (energy * 1.30 - p.seed * 0.38).clamp(0.0, 1.0);
        if buildup {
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

        // --- pulo no beat com antecipação e pouso ---
        // pousa no beat; curva com "hang time" (topo achatado)
        let jump_amp = if music.playing {
            smoothstep(0.48, 0.92, energy) * 0.30 * (0.55 + 0.45 * exc) + drop_k * 0.26
        } else {
            0.0
        };
        let phase_off = p.phase * 0.012 * (1.0 - drop_k);
        let air = ((bp + phase_off) * PI).sin().abs();
        let jump = air.powf(0.75) * jump_amp;
        // agachamento de antecipação logo antes do beat + squash no pouso
        let anticipate = smoothstep(0.80, 0.98, bp) * jump_amp * 0.55;
        let land = pulse * jump_amp * 0.45;
        // groove: compressão no kick mesmo sem pular (joelho dobra)
        let groove_amp = if music.playing {
            (0.012 + 0.045 * exc) * (1.0 - smoothstep(0.10, 0.30, jump_amp))
        } else {
            0.0
        };
        let groove_crouch = (0.5 + 0.5 * (bp * TAU).cos()) * groove_amp;
        let idle_bob = (t * 1.7 + p.phase).sin() * 0.012 * (1.0 - exc);
        // passo de caminhada: sobe e desce 2x por ciclo de perna
        let step_phase = t * 5.6 + p.phase;
        let walk_bob = step_phase.sin().abs() * 0.035 * walking;
        pos.y = 0.06 + (jump + idle_bob) * walk + walk_bob;
        // transferência de peso entra como deslocamento lateral pequeno
        // (o canal hip_x da pose cuida do resto nas partes)
        tr.translation = pos;
        tr.scale = Vec3::new(p.width, p.height, p.width);
        p.world_pos = pos;

        // --- canais de pose (alvos) ---
        // balanço: meio-tempo (2 beats) ou no beat, conforme o groove
        let sway_freq = match p.groove {
            1 => 1.0,
            2 => 0.5,
            _ => 0.5,
        };
        let sway_amp = match p.groove {
            2 => 0.45,
            _ => 1.0,
        };
        let dance = if music.playing {
            (music.beat_total * PI * sway_freq + p.phase).sin()
        } else {
            (t * 0.9 + p.phase).sin()
        };
        let idle_sway = (t * 0.55 + p.phase * 1.7).sin();
        let sway = (dance * (0.35 + 0.65 * exc) + idle_sway * 0.25 * (1.0 - exc))
            * sway_amp
            * walk;
        let crouch_t = ((anticipate + land + groove_crouch) * walk)
            .clamp(0.0, 0.16);
        let lean_t = (-0.035 - exc * 0.085 - crouch_t * 0.55
            + pulse * 0.022 * exc
            - walking * 0.075)
            * walk;
        // cabeça: acena no beat, olha em volta devagar, joga pra trás no drop
        let head_pitch_t = (-pulse * 0.10 * exc - crouch_t * 0.35 + drop_k * 0.16
            + (t * 0.8 + p.phase).sin() * 0.03 * (1.0 - exc))
            * walk;
        let head_yaw_t = ((t * 0.23 + p.phase * 2.3).sin() * 0.20 * (1.0 - exc * 0.7)
            + dance * 0.05 * exc)
            * walk;

        // --- braços ---
        let mut up = smoothstep(0.30, 0.85, exc);
        if buildup {
            up = up.max(0.72);
        }
        if drop_k > 0.0 {
            up = 1.0;
        }
        p.phone_glow += ((if p.phone && phones_time { 1.0 } else { 0.0 }) - p.phone_glow)
            * (dt * 3.0).min(1.0);
        if p.phone_glow > 0.4 {
            up = up.max(0.85);
        }
        // aceno: lateral + sagital defasados, pulso empurra pra cima
        let wave = (t * 3.1 + p.phase).sin() * 0.20 * up + pulse * 0.13 * up;
        let wave_fwd = (t * 3.1 + p.phase - 1.1).sin() * 0.30 * up;
        let sway_arm = dance * 0.14 * (1.0 - up) + idle_sway * 0.05;
        let walk_swing = step_phase.sin() * 0.42 * walking;
        let (mut up_l, mut up_r) = (up, up);
        match p.style {
            1 => up_l *= 0.25,
            3 => {
                up_l *= 0.45;
                up_r *= 0.45;
            }
            _ => {}
        }
        if p.phone_glow > 0.4 {
            up_r = up_r.max(0.9);
        }
        // ângulo a partir do corpo: ~0,16 repouso (braço não cola no
        // tronco), ~2,65 mãos acima da cabeça levemente abertas
        let mut arm_l_t = 0.16 + up_l * 2.48 + wave * up_l.max(0.15) + sway_arm * 0.4;
        let mut arm_r_t = 0.16 + up_r * 2.48 - wave * up_r.max(0.15) - sway_arm * 0.4;
        let mut fwd_l_t = wave_fwd * up_l + sway_arm + walk_swing;
        let mut fwd_r_t = -wave_fwd * up_r - sway_arm - walk_swing;
        // cotovelo: relaxado embaixo, quase esticado em cima, dobra no aceno
        let mut elbow_l_t = 0.30 - up_l * 0.18 + (t * 3.1 + p.phase - 0.7).sin() * 0.22 * up_l;
        let mut elbow_r_t = 0.30 - up_r * 0.18 - (t * 3.1 + p.phase - 0.7).sin() * 0.22 * up_r;
        if p.style == 2 && up > 0.35 && drop_k == 0.0 {
            // palmas acima da cabeça: braços fecham e cotovelos dobram
            let clap = (t * 6.4 + p.phase).sin().abs() * up;
            arm_l_t -= clap * 0.34;
            arm_r_t -= clap * 0.34;
            elbow_l_t += clap * 0.35;
            elbow_r_t += clap * 0.35;
            fwd_l_t += 0.25 * up;
            fwd_r_t += 0.25 * up;
        }
        if p.phone_glow > 0.4 {
            // mão da lanterninha firme e alta, cotovelo quase reto
            elbow_r_t = elbow_r_t.min(0.14);
            fwd_r_t *= 0.35;
        }
        // passo de dança ocasional: perna marca o meio-tempo
        let leg_t = if walking > 0.01 {
            step_phase.sin() * 0.48 * walking
        } else {
            dance * 0.07 * exc * walk
        };

        // --- springs com taxas diferentes (a defasagem) ---
        let person_visible = p.visible;
        let pose = &mut p.pose;
        pose.crouch = spring(pose.crouch, crouch_t, 16.0, dt);
        pose.hip_x = spring(pose.hip_x, sway * 0.045, 7.0, dt);
        pose.hip_roll = spring(pose.hip_roll, sway * 0.055, 7.0, dt);
        pose.torso_pitch = spring(pose.torso_pitch, lean_t, 5.5, dt);
        pose.torso_roll = spring(pose.torso_roll, -sway * 0.045, 4.5, dt);
        pose.torso_yaw = spring(pose.torso_yaw, dance * 0.07 * exc * walk, 4.0, dt);
        pose.head_pitch = spring(pose.head_pitch, head_pitch_t, 3.6, dt);
        pose.head_yaw = spring(pose.head_yaw, head_yaw_t, 2.6, dt);
        pose.head_roll = spring(pose.head_roll, sway * 0.035, 3.2, dt);
        pose.arm_l = spring(pose.arm_l, arm_l_t, 6.5, dt);
        pose.arm_r = spring(pose.arm_r, arm_r_t, 6.5, dt);
        pose.arm_fwd_l = spring(pose.arm_fwd_l, fwd_l_t, 5.5, dt);
        pose.arm_fwd_r = spring(pose.arm_fwd_r, fwd_r_t, 5.5, dt);
        pose.elbow_l = spring(pose.elbow_l, elbow_l_t, 4.2, dt);
        pose.elbow_r = spring(pose.elbow_r, elbow_r_t, 4.2, dt);
        pose.leg_swing = spring(pose.leg_swing, leg_t, 9.0, dt);
        // sombra encolhe e some um pouco conforme a pessoa sobe no pulo
        let shadow_t = if person_visible {
            (1.0 - (jump * 1.15).clamp(0.0, 0.42)) * walk.max(0.25)
        } else {
            0.0
        };
        pose.shadow_k = spring(pose.shadow_k, shadow_t, 10.0, dt);

        // root: só yaw + um respiro de rolagem do quadril; o resto da
        // pose vive nas partes (tronco compensa, cabeça atrasa)
        tr.rotation = Quat::from_euler(
            EulerRot::XYZ,
            pose.torso_pitch * 0.25,
            yaw,
            pose.hip_roll * 0.6,
        );
    }
}

// ---------- aplicação da pose nas partes ----------
fn apply_pose(persons: Query<&Person>, mut parts: Query<(&Part, &mut Transform)>) {
    for (part, mut tr) in &mut parts {
        let Ok(p) = persons.get(part.person) else {
            continue;
        };
        let pose = &p.pose;
        match part.kind {
            PART_PELVIS => {
                tr.translation = part.base + Vec3::new(pose.hip_x, -pose.crouch, 0.0);
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    pose.torso_pitch * 0.45,
                    0.0,
                    pose.hip_roll,
                );
            }
            PART_LOWER | PART_BODY => {
                // fundidos: squash vertical vende o joelho dobrando;
                // o corpo longe também inclina a partir dos pés
                let squash = 1.0 - pose.crouch * 0.55;
                tr.translation = part.base + Vec3::new(pose.hip_x * 0.7, 0.0, 0.0);
                tr.scale = Vec3::new(1.0 + pose.crouch * 0.18, squash, 1.0);
                tr.rotation = if part.kind == PART_BODY {
                    Quat::from_euler(
                        EulerRot::XYZ,
                        pose.torso_pitch * 0.8,
                        pose.torso_yaw * 0.6,
                        pose.hip_roll + pose.torso_roll * 0.5,
                    )
                } else {
                    Quat::from_rotation_z(pose.hip_roll)
                };
            }
            PART_LEG_L | PART_LEG_R => {
                let side = if part.kind == PART_LEG_L { 1.0 } else { -1.0 };
                tr.translation =
                    part.base + Vec3::new(pose.hip_x, -pose.crouch * 0.55, 0.0);
                // pernas em oposição na caminhada; leve abertura lateral
                tr.rotation = Quat::from_rotation_z(side * -0.035 + pose.hip_roll * 0.7)
                    * Quat::from_rotation_x(side * pose.leg_swing - pose.crouch * 0.5);
            }
            PART_TORSO => {
                tr.translation =
                    part.base + Vec3::new(pose.hip_x * 0.55, -pose.crouch, 0.0);
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    pose.torso_pitch,
                    pose.torso_yaw,
                    pose.torso_roll,
                );
            }
            PART_HEAD => {
                tr.translation = part.base;
                tr.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    pose.head_pitch,
                    pose.head_yaw,
                    pose.head_roll,
                );
            }
            PART_UPPER_L | PART_ARM_L => {
                tr.translation = part.base;
                tr.rotation = Quat::from_rotation_z(-pose.arm_l)
                    * Quat::from_rotation_x(pose.arm_fwd_l);
            }
            PART_UPPER_R | PART_ARM_R => {
                tr.translation = part.base;
                tr.rotation = Quat::from_rotation_z(pose.arm_r)
                    * Quat::from_rotation_x(pose.arm_fwd_r);
            }
            PART_FORE_L => {
                tr.translation = part.base;
                // cotovelo dobra para a frente (+X com braço para baixo)
                tr.rotation = Quat::from_rotation_x(pose.elbow_l)
                    * Quat::from_rotation_z(-pose.elbow_l * 0.18);
            }
            PART_FORE_R => {
                tr.translation = part.base;
                tr.rotation = Quat::from_rotation_x(pose.elbow_r)
                    * Quat::from_rotation_z(pose.elbow_r * 0.18);
            }
            PART_SHADOW => {
                if !p.visible || pose.shadow_k <= 0.01 {
                    tr.scale = Vec3::ZERO;
                } else {
                    // logo acima da pista (topo em y=0,06), sob os pés;
                    // alonga um pouco para trás (luz vem do palco)
                    tr.translation =
                        Vec3::new(p.world_pos.x, 0.072, p.world_pos.z + 0.07);
                    tr.rotation = Quat::IDENTITY;
                    let s = pose.shadow_k * p.width;
                    tr.scale = Vec3::new(0.40 * s, 1.0, 0.36 * s);
                }
            }
            _ => {}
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
