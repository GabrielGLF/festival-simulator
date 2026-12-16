//! Crowd Engine — Fase 5 (multidão realista procedural).
//!
//! Objetivo: pessoas críveis à noite, vistas majoritariamente de costas
//! contra o wash do palco — silhueta humana, roupa com sombreamento,
//! cabelo/boné com volume, movimento com peso e defasagem — sem nenhum
//! asset binário e mantendo todos os comportamentos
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
//! Massa (rodada 2, pós-foto iter1): na frontal a multidão lia como
//! vazio preto com pontinhos — albedo esmagado (costas sem wash
//! direto não devolviam nada), gente demais junto à grade (56 m,
//! sub-pixel) e trapézio estreito atrás deixando os lados do quadro
//! vazios. Correções sem subir contagem: albedo de roupa/pele/cabelo
//! de volta perto do real (silhueta vem da luz, não de cor preta),
//! lift de bounce assado nas costas/topo, roughness 0,65 +
//! reflectance 0,85 p/ rim especular do wash, respiro emissivo
//! azulado mínimo, celulares maiores/HDR e filmando também no
//! high/drop, trapézio mais largo (22/16,5 m) com pico de densidade
//! no miolo z≈9 (onde a pessoa tem tamanho na frontal), escala um
//! fio maior/larga, pista nascendo ~85% cheia e piso de mãos no ar
//! no high. Limiares de LOD recuados (perto z>20, meio z>1) p/ o
//! miolo mais populoso não inflar o total de entidades.
//!
//! Custo estimado (1.600 pessoas, ~11% perto / 48% meio / 41% longe,
//! simulado na rodada 2): ~9.000 entidades (celulares a mais
//! incluídos), ~1,5 milhão de triângulos (antes
//! ~0,75 M — folgado para a RTX 5060 em WebGL2; o gargalo é CPU) e
//! draws instanciados ~280 grupos mesh+material (LOOKS caiu de 20
//! para 14 e o LOD meio fundiu tronco+cabeça, compensando a contagem).
//! CPU por frame: 1.600 avaliações de pose + transforms de ~6.500
//! partes; os springs usam fator pré-computado por frame (sem 17
//! `exp` por pessoa) e a sombra de contato ficou só no LOD perto.
//! Se um PC fraco sofrer, as alavancas são `CROWD_COUNT`, `LOOKS` e
//! os limiares de LOD em `spawn_crowd` (nesta ordem de impacto).
//!
//! Chegada do público (inalterado): um nível de multidão (0..1)
//! acumula com a energia do set; cada pessoa tem um limiar de chegada
//! e entra caminhando das laterais/fundo até seu lugar (sem pop-in),
//! saindo devagar se a energia cair. A velocidade de caminhada agora é
//! em m/s reais (antes a fração de presença era linear e quem vinha de
//! longe "corria").

use crate::light::FieldColors;
use crate::music::Music;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Pessoas na pista (teto). Ajustável: baixar se um PC fraco sofrer.
pub const CROWD_COUNT: usize = 1400;
/// Looks fechados (combinações roupa/pele/cabelo). Mais looks =
/// mais grupos de draw instanciado; em silhueta escura 14 × 2
/// arquétipos já lê variado, e o corte compensa a contagem maior.
const LOOKS: usize = 10;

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
    lod: u8,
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

/// Nível inicial do set: a pista já nasce cheia (~85% visível, ver
/// `visible_fraction`); a chegada caminhando vale para o restante e
/// para o crescimento até lotar — ninguém espera a pista encher do
/// zero a cada load.
const INITIAL_LEVEL: f32 = 0.72;

fn visible_fraction(level: f32) -> f32 {
    0.45 + 0.55 * level
}

impl Default for CrowdState {
    fn default() -> Self {
        Self {
            level: INITIAL_LEVEL,
            drop_timer: 0.0,
        }
    }
}

pub struct CrowdPlugin;

impl Plugin for CrowdPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CrowdState>()
            .add_systems(Startup, spawn_crowd)
            .add_systems(Update, (update_crowd, apply_pose, apply_phones, update_foreground).chain());
    }
}

// ---------- paletas e looks ----------
// Paleta-base de roupa real; toda cor passa por `silhouette`, mas
// só com um leve escurecimento/dessaturação (rodada 2: o corte
// anterior — lum_k 0,40/0,58 — afundava a massa em preto absoluto
// na frontal, porque as costas não recebem wash direto, só luar/
// ambient fracos, e o topo da cabeça/ombro não tinha albedo para
// devolver o rim colorido). Quem faz a silhueta é a geometria da
// luz (wash de frente, costas em sombra), não albedo esmagado:
// roupa escura continua escura, mas pega a cor do palco no rim e
// as costas leem como massa azulada contra o preto, como no
// alive2007. O lift assimétrico assado no vertex color (costas/
// topo mais claros, frente mais escura — ver Builder) simula o
// bounce do chão/público sem emissivo chapado.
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
    [0.10, 0.085, 0.07], // preto (piso p/ o rim desenhar a cabeça)
    [0.18, 0.12, 0.08],  // castanho escuro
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

/// Escurece (`lum_k`) e dessatura (`sat_keep` = fração do desvio em
/// relação à luminância que sobrevive) uma cor sRGB.
fn silhouette(c: Rgb, lum_k: f32, sat_keep: f32) -> Rgb {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    [
        (l + (c[0] - l) * sat_keep) * lum_k,
        (l + (c[1] - l) * sat_keep) * lum_k,
        (l + (c[2] - l) * sat_keep) * lum_k,
    ]
}

fn make_looks(rng: &mut Rng) -> Vec<Look> {
    (0..LOOKS)
        .map(|i| {
            // cicla a paleta de camisetas com deslocamento p/ garantir
            // cobertura (branco/preto/claros presentes), resto sorteado
            let shirt_raw = SHIRTS[(i * 5 + rng.pick(3)) % SHIRTS.len()];
            let shirt_lum =
                0.2126 * shirt_raw[0] + 0.7152 * shirt_raw[1] + 0.0722 * shirt_raw[2];
            // claras (branco/creme/menta/céu) seguram mais luz p/ o wash;
            // escuras sobem o bastante p/ o rim colorido aparecer
            let shirt = silhouette(
                shirt_raw,
                if shirt_lum > 0.65 { 0.88 } else { 0.72 },
                0.58,
            );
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
                bottom_color: silhouette(bottom_color, 0.66, 0.55),
                shoe: silhouette(
                    SHOES[rng.weighted(&[0.42, 0.28, 0.14, 0.08, 0.08])],
                    0.72,
                    0.60,
                ),
                skin: silhouette(
                    SKINS[rng.weighted(&[0.16, 0.20, 0.20, 0.17, 0.13, 0.09, 0.05])],
                    0.80,
                    0.60,
                ),
                hair_style: rng.weighted(&[
                    0.26, 0.20, 0.10, 0.10, 0.07, 0.08, 0.09, 0.05, 0.05,
                ]) as u8,
                hair: silhouette(
                    HAIRS[rng.weighted(&[0.30, 0.26, 0.18, 0.10, 0.08, 0.03, 0.03, 0.02])],
                    0.85,
                    0.55,
                ),
                cap: silhouette(CAPS[rng.pick(CAPS.len())], 0.70, 0.55),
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
                // bounce assado: costas (+Z) claras, frente escura
                // (a frente já recebe o wash direto do palco)
                let ang_shade = 0.82 + 0.38 * (0.5 + 0.5 * s);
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
                let ang_shade = 0.85 + 0.30 * (0.5 + 0.5 * dir.z);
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
                // topo claro (pega o rim do wash), parte de baixo em
                // AO (sob queixo/capuz/tênis); costas com bounce
                let under = 0.72 + 0.50 * (0.5 + 0.5 * sp);
                let ang_shade = 0.88 + 0.24 * (0.5 + 0.5 * s * cp);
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
    // sola escura: a branca virava fileira de pontinhos na massa
    let sole = [0.38, 0.38, 0.37];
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
        Vec3::new(0.038, 0.064, 0.022),
        look.skin,
        0.97,
        (seg - 2).max(4),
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
    /// LOD longe: corpo+braços numa geometria só, 3 poses assadas
    /// (0 os dois pra cima, 1 um pra cima, 2 contido/clap).
    sil: [Handle<Mesh>; 3],
}


/// Silhueta fundida do LOD longe: corpo inteiro + braços assados
/// numa geometria só (1 entidade, 1 draw instanciado por pessoa).
/// De longe ninguém lê cotovelo: lê massa, cabeça e braço no ar.
fn build_silhouette(b: &mut Builder, arch: &Arch, arch_i: usize, look: &Look, pose: u8) {
    build_pelvis(b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 5);
    build_leg(b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 4);
    build_leg(b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 4);
    build_torso(b, Vec3::new(0.0, TORSO_Y, 0.0), arch, look, 6);
    build_head(b, Vec3::new(0.0, NECK_Y, 0.0), look, 6);
    // braços como membros simples ombro->mão, pose assada
    let arm = |b: &mut Builder, side: f32, up: f32, fwd: f32| {
        let sh = Vec3::new(side * arch.shoulder_x, SHOULDER_Y, 0.0);
        // up: 0 = ao lado do corpo, 1 = bem acima da cabeça (V)
        let ang = 0.18 + up * 2.55;
        let dir = Vec3::new(side * ang.sin(), -ang.cos(), -fwd);
        let elbow = sh + dir * 0.30;
        let hand = sh + dir * 0.58 + Vec3::new(0.0, up * 0.05, -0.03);
        let sleeve_c = if look.sleeve == 1 { look.skin } else { look.shirt };
        b.limb(sh, elbow, &[(0.0, 0.062), (1.0, 0.046)], sleeve_c, 0.97, 5, false, false);
        let fore_c = if look.sleeve >= 2 { look.shirt } else { look.skin };
        b.limb(elbow, hand, &[(0.0, 0.044), (1.0, 0.030)], fore_c, 0.97, 5, false, false);
        b.ellipsoid(hand, Vec3::new(0.040, 0.062, 0.024), look.skin, 0.97, 5, 3, 0.0);
    };
    match pose {
        0 => { arm(b, -1.0, 1.0, 0.05); arm(b, 1.0, 1.0, 0.05); }
        1 => { arm(b, -1.0, 0.12, 0.10); arm(b, 1.0, 1.0, 0.02); }
        _ => { arm(b, -1.0, 0.55, 0.38); arm(b, 1.0, 0.55, 0.38); }
    }
}

/// Silhueta de primeiro plano (cabeça/ombros/braços grandes e
/// escuros, estilo plateia do alive2007): geometria única e barata,
/// cor quase preta — quem desenha é o contorno de luz do campo.
fn build_foreground(variant: u8) -> Mesh {
    let mut b = Builder::new();
    let dark: Rgb = [0.030, 0.032, 0.045];
    let dark2: Rgb = [0.045, 0.045, 0.060];
    // tronco/ombros largos (só a parte de cima aparece no quadro)
    b.tube_y(
        &[
            (0.55, 0.34, 0.20, 0.0, dark, 0.9),
            (0.95, 0.36, 0.21, 0.0, dark, 1.0),
            (1.30, 0.33, 0.19, 0.0, dark2, 1.0),
            (1.48, 0.20, 0.14, 0.0, dark2, 1.0),
        ],
        8, true, true,
    );
    // cabeça com cabelo (volume varia por variante)
    let (hr, hy) = match variant % 3 {
        0 => (Vec3::new(0.125, 0.155, 0.135), 1.68),
        1 => (Vec3::new(0.145, 0.175, 0.150), 1.70),
        _ => (Vec3::new(0.115, 0.145, 0.125), 1.66),
    };
    b.ellipsoid(Vec3::new(0.0, hy, 0.01), hr, dark2, 1.05, 9, 7, 0.0);
    if variant % 3 == 1 {
        // cabelo longo caindo nas costas
        b.ellipsoid(Vec3::new(0.0, 1.42, 0.10), Vec3::new(0.14, 0.30, 0.09), dark, 0.95, 8, 6, 0.0);
    }
    // braços: variantes com mão no ar / celular / contido
    let arm = |b: &mut Builder, side: f32, up: f32| {
        let sh = Vec3::new(side * 0.30, 1.40, 0.0);
        let ang = 0.25 + up * 2.45;
        let dir = Vec3::new(side * ang.sin(), -ang.cos(), -0.06);
        let elbow = sh + dir * 0.34;
        let hand = sh + dir * 0.66;
        b.limb(sh, elbow, &[(0.0, 0.085), (1.0, 0.060)], dark, 1.0, 6, false, false);
        b.limb(elbow, hand, &[(0.0, 0.058), (1.0, 0.040)], dark2, 1.0, 6, false, false);
        b.ellipsoid(hand, Vec3::new(0.055, 0.085, 0.035), dark2, 1.0, 6, 4, 0.0);
    };
    match variant {
        0 => { arm(&mut b, -1.0, 1.0); arm(&mut b, 1.0, 0.9); }
        1 => { arm(&mut b, -1.0, 0.15); arm(&mut b, 1.0, 1.0); }
        2 => { arm(&mut b, -1.0, 0.85); arm(&mut b, 1.0, 0.15); }
        3 => { arm(&mut b, -1.0, 0.45); arm(&mut b, 1.0, 0.45); }
        _ => { arm(&mut b, -1.0, 0.10); arm(&mut b, 1.0, 0.10); }
    }
    b.finish()
}

#[derive(Component)]
struct Foreground {
    phase: f32,
    base: Vec3,
    amp: f32,
}

#[derive(Resource)]
struct CrowdMats {
    foreground: Handle<StandardMaterial>,
    haze: Handle<StandardMaterial>,
}

fn build_mesh_set(
    meshes: &mut Assets<Mesh>,
    arch_i: usize,
    look: &Look,
    lod: u8,
    torso_head: &(Handle<Mesh>, Handle<Mesh>),
) -> MeshSet {
    let arch = &ARCHS[arch_i];
    // Só constrói o que o LOD realmente spawna (antes: os 9 meshes
    // de todo LOD iam pra GPU mesmo sem uso). Segmentos menores em
    // todo nível: a silhueta manda, não o detalhe.
    let dummy = torso_head.0.clone();
    let mut set = MeshSet {
        pelvis: dummy.clone(),
        leg: dummy.clone(),
        lower: dummy.clone(),
        body: dummy.clone(),
        torso: torso_head.0.clone(),
        head: torso_head.1.clone(),
        upper: dummy.clone(),
        fore: dummy.clone(),
        arm: dummy.clone(),
        sil: [dummy.clone(), dummy.clone(), dummy],
    };
    let build_arm = |meshes: &mut Assets<Mesh>, seg_limb: u32| {
        let mut b = Builder::new();
        build_upper_arm(&mut b, Vec3::ZERO, look, seg_limb);
        let elbow = Vec3::new(0.0, -0.29, 0.010);
        let wrist = elbow + Vec3::new(0.0, -0.245, -0.098);
        if look.sleeve == 2 || look.sleeve == 3 {
            b.limb(elbow, wrist, &[(0.0, 0.047), (0.5, 0.042), (1.0, 0.038)],
                   look.shirt, 0.96, seg_limb, false, false);
        } else {
            b.limb(elbow, wrist, &[(0.0, 0.042), (0.35, 0.045), (1.0, 0.029)],
                   look.skin, 0.98, seg_limb, false, false);
        }
        b.ellipsoid(wrist + Vec3::new(0.0, -0.042, -0.014), Vec3::new(0.038, 0.064, 0.022),
                    look.skin, 0.97, (seg_limb - 2).max(4), 4, 0.0);
        meshes.add(b.finish())
    };
    match lod {
        0 => {
            // perto: pernas+quadril fundidos, tronco+cabeça, 2 braços
            let mut b = Builder::new();
            build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 8);
            build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
            build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 6);
            set.lower = meshes.add(b.finish());
            set.arm = build_arm(meshes, 6);
        }
        1 => {
            // meio: corpo fundido + 2 braços articulados
            let mut b = Builder::new();
            build_pelvis(&mut b, Vec3::new(0.0, HIP_Y, 0.0), arch, arch_i, look, 6);
            build_leg(&mut b, Vec3::new(-arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 5);
            build_leg(&mut b, Vec3::new(arch.hip_x, HIP_Y, 0.0), arch, arch_i, look, 5);
            build_torso(&mut b, Vec3::new(0.0, TORSO_Y, 0.0), arch, look, 7);
            build_head(&mut b, Vec3::new(0.0, NECK_Y, 0.0), look, 7);
            set.body = meshes.add(b.finish());
            set.arm = build_arm(meshes, 5);
        }
        _ => {
            // longe: silhueta única com pose assada (3 variantes)
            for pose in 0..3u8 {
                let mut b = Builder::new();
                build_silhouette(&mut b, arch, arch_i, look, pose);
                set.sil[pose as usize] = meshes.add(b.finish());
            }
        }
    }
    set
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
        let fold = 0.965 + 0.035 * (u * TAU * 9.0).sin().abs();
        let fold2 = 0.985 + 0.015 * (u * TAU * 23.0 + 1.7).sin();
        let grain = (((x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) % 1000)
            as f32
            / 1000.0
            - 0.5)
            * 0.05;
        let v = ((fold * fold2 + grain).clamp(0.90, 1.0) * 255.0) as u8;
        [v, v, v, 255]
    })
}

/// (legado) disco de sombra — não usado desde a passagem de profundidade.
#[allow(dead_code)]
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
    // tecido da textura, e a luz é a da cena (wash + luar).
    // Roughness 0,65 + reflectance alta = rim especular do wash
    // atrás desenhando ombros/cabeça/braços erguidos (a 0,92 o
    // fresnel espalhava e a silhueta não tinha contorno); continua
    // difuso-dominante, sem cara de couro molhado no close.
    // Emissivo: só um respiro azulado de céu/bounce (<< threshold
    // do bloom) p/ a massa não virar buraco preto onde nem luar
    // chega — quem tinge de verdade é o wash no albedo/rim.
    let body_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(images.add(fabric_texture())),
        emissive: LinearRgba::new(0.012, 0.016, 0.032, 1.0),
        perceptual_roughness: 0.65,
        reflectance: 0.85,
        metallic: 0.0,
        ..default()
    });
    // celular = pontinho HDR: um fio maior que o real (a 30-50 m o
    // tamanho real some sub-pixel) e emissivo bem acima do
    // threshold do bloom p/ florescer como lanterninha legível
    let phone_mesh = meshes.add(Cuboid::new(0.085, 0.16, 0.012));
    let phone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.90, 0.95, 1.0),
        emissive: LinearRgba::new(4.5, 5.2, 6.5, 1.0),
        unlit: true,
        ..default()
    });
    // Posições (rodada 2, pós-foto iter1): a frontal (0,7,36) olha
    // para cima, então a faixa de cabeças cai no terço inferior e
    // quem está junto à grade (z=-20, ~56 m) lê como pontinho,
    // enquanto o miolo/fundo da pista (z=0..20, 16-36 m) é quem
    // tem tamanho p/ virar massa — e a meia-largura antiga atrás
    // (11,5 m) deixava os lados do quadro vazios. Trapézio mais
    // largo (22 m na grade, 16,5 m atrás), amostragem e aceitação
    // com pico de densidade no miolo z≈9 e queda suave p/ a grade
    // e p/ trás de z=20 (cabeças grandes na borda inferior, sem
    // tampar o palco), espaçamento mínimo 0,50 m no núcleo.
    const Z_FRONT: f32 = -20.0;
    const Z_BACK: f32 = 25.0;
    let half_width = |z: f32| {
        let front = (Z_BACK - z) / (Z_BACK - Z_FRONT); // 1 na grade, 0 atrás
        16.5 + 5.5 * front
    };
    let crowd_count = if crate::qa_light() { 550 } else { CROWD_COUNT };
    let mut homes: Vec<Vec3> = Vec::with_capacity(crowd_count);
    let mut grid: HashMap<(i32, i32), Vec<Vec3>> = Default::default();
    let mut attempts = 0;
    while homes.len() < crowd_count && attempts < 300_000 {
        attempts += 1;
        let (x, z) = if !homes.is_empty() && rng.f32() < 0.12 {
            // amigo do lado de alguém já posicionado
            let base = homes[rng.pick(homes.len())];
            let a = rng.range(0.0, TAU);
            let d = rng.range(0.55, 0.78);
            (base.x + a.cos() * d, base.z + a.sin() * d * 0.85)
        } else {
            // z com viés para o miolo/fundo (perto da frontal, onde
            // a pessoa tem tamanho); x triangular (pico no centro)
            // na maioria, uniforme no resto p/ preencher as bordas
            let z = Z_FRONT + (Z_BACK - Z_FRONT) * rng.f32().powf(0.85);
            let hw = half_width(z);
            let x = if rng.f32() < 0.82 {
                (rng.f32() + rng.f32() - 1.0) * hw * 1.12
            } else {
                rng.range(-hw, hw)
            };
            (x, z)
        };
        if x.abs() > half_width(z) + 0.5 || !(Z_FRONT - 0.3..=Z_BACK + 0.3).contains(&z) {
            continue;
        }
        let center = (-(x / 15.0).powi(2)).exp();
        // pico de densidade no miolo (z≈9, tamanho legível na
        // frontal), sem esvaziar a grade nem o fundo
        let depth_k = 0.35 + 0.65 * (-((z - 9.0) / 17.0).powi(2)).exp();
        if rng.f32() > 0.22 + 0.78 * depth_k * (0.30 + 0.70 * center) {
            continue;
        }
        // espaçamento mínimo: 0,50 m no núcleo, 0,72 nas bordas
        let min_d = 0.72 - 0.22 * center * (0.4 + 0.6 * depth_k);
        let cell = ((x / 0.9) as i32, (z / 0.9) as i32);
        let mut ok = true;
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(v) = grid.get(&(cell.0 + dx, cell.1 + dz)) {
                    if v.iter()
                        .any(|p: &Vec3| (p.x - x).powi(2) + (p.z - z).powi(2) < min_d * min_d)
                    {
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
    // (arquétipo, look, LOD): perto = tronco e cabeça separados;
    // meio = tronco+cabeça fundidos num mesh só (head vira clone
    // nunca spawnado); longe nem constrói (dummy, o corpo já inclui)
    let mut torso_head_cache: HashMap<(usize, usize, u8), (Handle<Mesh>, Handle<Mesh>)> =
        HashMap::new();

    for home in homes {
        // quem chega primeiro fica no centro/miolo (a massa que a
        // frontal lê); bordas e grade completam com o set
        let dist_norm = ((home.x / 21.0).powi(2) + ((home.z - 4.0) / 24.0).powi(2)).sqrt();
        let arrival_rank = (0.03 + 0.60 * dist_norm + rng.f32() * 0.22).clamp(0.0, 0.995);
        // pista já nasce ~85% cheia; o resto entra caminhando
        let present_at_start = arrival_rank < visible_fraction(INITIAL_LEVEL);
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
        // LOD pelo lugar na pista (perto da câmera = mais articulação);
        // limiares recuados na rodada 2 p/ o miolo mais populoso não
        // inflar entidades: só as fileiras de trás articulam tudo
        let lod: u8 = if home.z > 19.0 {
            0
        } else if home.z > 0.0 {
            1
        } else {
            2
        };
        // lanterninha em todo LOD (pontinho na massa, inclusive longe)
        let has_phone = rng.f32()
            < match lod {
                0 => 0.40,
                1 => 0.30,
                _ => 0.14,
            };
        // escala humana real (~1,58–1,90 m), só um fio mais larga:
        // ombro mais presente fecha os vãos da massa sem virar gigante
        let height = if arch_i == 0 {
            rng.range(0.98, 1.11)
        } else {
            rng.range(0.93, 1.06)
        };
        let width = rng.range(1.00, 1.20) + if rng.f32() < 0.08 { 0.07 } else { 0.0 };
        // quase todos de frente pro palco; alguns virados pro amigo
        let home_yaw = if rng.f32() < 0.07 {
            rng.range(-0.55, 0.55)
        } else {
            rng.range(-0.16, 0.16)
        };

        let torso_head = if lod == 0 {
            torso_head_cache
                .entry((arch_i, look_i, lod))
                .or_insert_with(|| {
                    let mut b = Builder::new();
                    build_torso(&mut b, Vec3::ZERO, &ARCHS[arch_i], look, 8);
                    build_head(&mut b, Vec3::new(0.0, NECK_Y - TORSO_Y, 0.0), look, 8);
                    let torso = meshes.add(b.finish());
                    (torso.clone(), torso)
                })
                .clone()
        } else {
            (phone_mesh.clone(), phone_mesh.clone())
        };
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
            presence: if present_at_start { 1.0 } else { 0.0 },
            arrival_rank,
            phase: rng.range(0.0, TAU),
            seed: rng.f32(),
            // menos "contido": mais mãos no ar na silhueta
            style: rng.weighted(&[0.46, 0.24, 0.20, 0.10]) as u8,
            groove: rng.weighted(&[0.58, 0.32, 0.10]) as u8,
            height,
            width,
            home_yaw,
            excitement: 0.0,
            phone: has_phone,
            phone_glow: 0.0,
            pose,
            world_pos: if present_at_start { home } else { entry },
            visible: present_at_start,
            lod,
        };
        let root = commands
            .spawn((
                person,
                Transform::from_translation(if present_at_start { home } else { entry })
                    .with_scale(Vec3::new(width, height, width)),
                if present_at_start {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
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
                // perto: 4 partes (pernas, tronco+cabeça, 2 braços)
                children.push(spawn_part(&mut commands, PART_LOWER, &set.lower, Vec3::ZERO));
                let torso = spawn_part(&mut commands, PART_TORSO, &set.torso,
                                       Vec3::new(0.0, TORSO_Y, 0.0));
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
            1 => {
                // meio: 3 partes (corpo fundido + 2 braços)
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
            _ => {
                // longe: 1 parte, silhueta com pose assada pela seed
                let pose = rng.weighted(&[0.52, 0.28, 0.20]);
                children.push(spawn_part(&mut commands, PART_BODY, &set.sil[pose], Vec3::ZERO));
            }
        }
        commands.entity(root).add_children(&children);

        if has_phone {
            if lod == 2 {
                // silhueta: celular preso ao root na altura da mão erguida
                let phone = commands
                    .spawn((
                        PhoneLight { person: root },
                        Mesh3d(phone_mesh.clone()),
                        MeshMaterial3d(phone_mat.clone()),
                        Transform::from_translation(Vec3::new(0.62, 2.02, -0.10))
                            .with_rotation(Quat::from_rotation_x(0.45))
                            .with_scale(Vec3::ZERO),
                    ))
                    .id();
                commands.entity(root).add_child(phone);
            } else if let Some(hand) = hand_r {
                let attach = Vec3::new(0.0, -0.585, -0.125);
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

    }

    // ---------- primeiro plano em silhueta + névoa entre fileiras ----------
    // A sensação de plateia do alive2007: cabeças/ombros/mãos grandes
    // e escuros perto da câmera, massa no meio, fundo na névoa.
    // ~150 entidades de 1 mesh barato substituem detalhe longe.
    // unlit de propósito: silhueta quase preta, imune ao wash que
    // lavava o primeiro plano de laranja/azul; o rim é o base_color
    // tingido pelo campo em update_foreground (sutil, nunca massa)
    let fg_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.012, 0.014, 0.030),
        unlit: true,
        ..default()
    });
    let fg_meshes: Vec<Handle<Mesh>> = (0..5u8).map(|v| meshes.add(build_foreground(v))).collect();
    let mut spawn_fg = |commands: &mut Commands, rng: &mut Rng, pos: Vec3, yaw: f32, scale: f32| {
        let variant = rng.pick(5);
        commands.spawn((
            Foreground { phase: rng.range(0.0, TAU), base: pos, amp: rng.range(0.7, 1.3) },
            Mesh3d(fg_meshes[variant].clone()),
            MeshMaterial3d(fg_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
        ));
        // celular em ~1/4 do primeiro plano, na mão erguida
        if variant <= 2 && rng.f32() < 0.35 {
            commands.spawn((
                Foreground { phase: rng.range(0.0, TAU), base: pos + Vec3::new(0.55 * scale, 2.05 * scale, -0.15), amp: 1.0 },
                Mesh3d(phone_mesh.clone()),
                MeshMaterial3d(phone_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.55 * scale, 2.05 * scale, -0.15))
                    .with_rotation(Quat::from_rotation_x(0.45))
                    .with_scale(Vec3::splat(scale * 1.15)),
            ));
        }
    };
    // fileiras atrás da pista (primeiro plano das câmeras frontal/pista)
    for _ in 0..140 {
        let z = rng.range(25.5, 31.5);
        let x = (rng.f32() + rng.f32() - 1.0) * 19.0;
        let scale = rng.range(0.95, 1.30) * (1.0 + (z - 25.5) * 0.055) + if rng.f32() < 0.12 { 0.35 } else { 0.0 };
        let yaw = rng.range(-0.18, 0.18);
        spawn_fg(&mut commands, &mut rng, Vec3::new(x, 0.0, z), yaw, scale);
    }
    // clusters laterais (primeiro plano das câmeras de grade/lateral)
    for side in [-1.0f32, 1.0] {
        for _ in 0..22 {
            let pos = Vec3::new(side * rng.range(22.5, 28.5), 0.0, rng.range(-4.0, 20.0));
            let yaw = -side * rng.range(0.15, 0.55);
            let scale = rng.range(1.05, 1.4);
            spawn_fg(&mut commands, &mut rng, pos, yaw, scale);
        }
    }
    // véus de névoa entre planos (3 draws): separam fileiras e
    // tingem com o campo; alfa com queda nas bordas p/ não ler retângulo
    let haze_tex = images.add(make_image(128, 64, |x, y| {
        let u = x as f32 / 127.0;
        let v = y as f32 / 63.0;
        let edge = (u * PI).sin().powf(1.5);
        let vert = ((1.0 - v) * PI * 0.72).sin().clamp(0.0, 1.0);
        [255, 255, 255, (edge * vert * 46.0) as u8]
    }));
    let haze_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.25, 0.35, 0.9, 0.16),
        base_color_texture: Some(haze_tex),
        emissive: LinearRgba::new(0.02, 0.03, 0.08, 1.0),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    for (z, w, h) in [(19.0f32, 46.0f32, 4.2f32), (7.0, 50.0, 4.6), (-7.0, 54.0, 5.0)] {
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::new(Vec3::Z, Vec2::new(w / 2.0, h / 2.0)))),
            MeshMaterial3d(haze_mat.clone()),
            Transform::from_translation(Vec3::new(0.0, h / 2.0 - 0.2, z)),
        ));
    }
    commands.insert_resource(CrowdMats { foreground: fg_mat, haze: haze_mat });
}

// ---------- comportamento ----------
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Spring exponencial: taxas diferentes por canal criam a defasagem
/// natural entre quadril, tronco, cabeça e antebraço. O fator
/// `1 - exp(-rate*dt)` é pré-computado uma vez por frame (dt é o
/// mesmo para todo mundo) — sem isso seriam 17 `exp` por pessoa.
fn spring(cur: f32, target: f32, k: f32) -> f32 {
    cur + (target - cur) * k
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
    let vis_frac = visible_fraction(state.level);

    if music.drop {
        state.drop_timer = 1.4;
    }
    state.drop_timer = (state.drop_timer - dt).max(0.0);
    let drop_k = (state.drop_timer / 1.4).clamp(0.0, 1.0);

    let phones_time = st == "BREAKDOWN" || energy < 0.55 || !music.playing;
    let buildup = st == "BUILDUP";

    // fatores de spring do frame (taxa -> k), um exp por taxa
    let kf = |rate: f32| 1.0 - (-rate * dt).exp();
    let (k_crouch, k_hip, k_torso_pitch, k_torso_roll, k_torso_yaw) =
        (kf(16.0), kf(7.0), kf(5.5), kf(4.5), kf(4.0));
    let (k_head_pitch, k_head_yaw, k_head_roll) = (kf(3.6), kf(2.6), kf(3.2));
    let (k_arm, k_arm_fwd, k_elbow, k_leg, k_shadow) =
        (kf(6.5), kf(5.5), kf(4.2), kf(9.0), kf(10.0));

    for (mut p, mut tr, mut vis) in &mut q {
        // --- entrada / saída caminhando (velocidade em m/s reais) ---
        let target = if p.arrival_rank < vis_frac { 1.0 } else { 0.0 };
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
        let mut exc_target = (energy * 1.38 - p.seed * 0.30).clamp(0.0, 1.0);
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

        if p.lod == 2 {
            // longe (silhueta fundida): pose mínima direta, sem os
            // 17 canais de spring/trig das fileiras de perto
            let dance = if music.playing {
                (music.beat_total * PI * 0.5 + p.phase).sin()
            } else {
                (t * 0.9 + p.phase).sin()
            };
            let phones_time_far = st == "BREAKDOWN" || energy < 0.55 || !music.playing;
            let phone_on = p.phone && (phones_time_far || (p.seed * 7.31).fract() < 0.45);
            p.phone_glow += ((if phone_on { 1.0 } else { 0.0 }) - p.phone_glow)
                * (dt * 3.0).min(1.0);
            p.pose.crouch = ((anticipate + land + groove_crouch) * walk).clamp(0.0, 0.16);
            p.pose.hip_x = dance * 0.03 * walk;
            p.pose.hip_roll = dance * 0.05 * walk;
            p.pose.torso_pitch = (-0.04 - exc * 0.07) * walk;
            p.pose.torso_roll = -dance * 0.04 * walk;
            p.pose.torso_yaw = dance * 0.05 * exc * walk;
            tr.rotation = Quat::from_euler(
                EulerRot::XYZ,
                p.pose.torso_pitch * 0.25,
                yaw,
                p.pose.hip_roll * 0.6,
            );
            continue;
        }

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
        let mut up = smoothstep(0.15, 0.60, exc);
        if buildup {
            up = up.max(0.90);
        }
        // high: piso de mãos no ar p/ quase todo mundo (a floresta
        // de braços do alive2007), com variação individual
        if music.playing && energy > 0.72 {
            up = up.max(0.78 + 0.22 * p.seed);
        }
        // breakdown/energia baixa: mãos erguidas balançando devagar
        // (a silhueta clássica), mesmo sem empolgação de pulo
        if music.playing && (st == "BREAKDOWN" || energy < 0.42) {
            up = up.max(0.60 + 0.25 * p.seed);
        }
        if drop_k > 0.0 {
            up = 1.0;
        }
        // lanterninha no breakdown/energia baixa; ~45% dos donos de
        // celular filmam o tempo todo (pontinhos legíveis também
        // no high/drop, não só no breakdown)
        let phone_on = p.phone && (phones_time || (p.seed * 7.31).fract() < 0.45);
        p.phone_glow += ((if phone_on { 1.0 } else { 0.0 }) - p.phone_glow)
            * (dt * 3.0).min(1.0);
        if p.phone_glow > 0.4 {
            up = up.max(0.85);
        }
        // aceno: lateral + sagital defasados, pulso empurra pra cima
        let wave = (t * 3.1 + p.phase).sin() * 0.26 * up + pulse * 0.18 * up;
        let wave_fwd = (t * 3.1 + p.phase - 1.1).sin() * 0.30 * up;
        let sway_arm = dance * 0.14 * (1.0 - up) + idle_sway * 0.05;
        let walk_swing = step_phase.sin() * 0.42 * walking;
        let (mut up_l, mut up_r) = (up, up);
        match p.style {
            1 => up_l *= 0.40,
            3 => {
                up_l *= 0.62;
                up_r *= 0.62;
            }
            _ => {}
        }
        if p.phone_glow > 0.4 {
            up_r = up_r.max(0.95);
        }
        // ângulo a partir do corpo: ~0,16 repouso (braço não cola no
        // tronco), ~2,94 mãos bem acima da cabeça, V estreito
        let mut arm_l_t = 0.16 + up_l * 2.78 + wave * up_l.max(0.15) + sway_arm * 0.4;
        let mut arm_r_t = 0.16 + up_r * 2.78 - wave * up_r.max(0.15) - sway_arm * 0.4;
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
        pose.crouch = spring(pose.crouch, crouch_t, k_crouch);
        // balanço lateral menor: a 0,65 m do vizinho, quadril não viaja
        pose.hip_x = spring(pose.hip_x, sway * 0.034, k_hip);
        pose.hip_roll = spring(pose.hip_roll, sway * 0.055, k_hip);
        pose.torso_pitch = spring(pose.torso_pitch, lean_t, k_torso_pitch);
        pose.torso_roll = spring(pose.torso_roll, -sway * 0.045, k_torso_roll);
        pose.torso_yaw = spring(pose.torso_yaw, dance * 0.07 * exc * walk, k_torso_yaw);
        pose.head_pitch = spring(pose.head_pitch, head_pitch_t, k_head_pitch);
        pose.head_yaw = spring(pose.head_yaw, head_yaw_t, k_head_yaw);
        pose.head_roll = spring(pose.head_roll, sway * 0.035, k_head_roll);
        pose.arm_l = spring(pose.arm_l, arm_l_t, k_arm);
        pose.arm_r = spring(pose.arm_r, arm_r_t, k_arm);
        pose.arm_fwd_l = spring(pose.arm_fwd_l, fwd_l_t, k_arm_fwd);
        pose.arm_fwd_r = spring(pose.arm_fwd_r, fwd_r_t, k_arm_fwd);
        pose.elbow_l = spring(pose.elbow_l, elbow_l_t, k_elbow);
        pose.elbow_r = spring(pose.elbow_r, elbow_r_t, k_elbow);
        pose.leg_swing = spring(pose.leg_swing, leg_t, k_leg);
        // sombra encolhe e some um pouco conforme a pessoa sobe no pulo
        let shadow_t = if person_visible {
            (1.0 - (jump * 1.15).clamp(0.0, 0.42)) * walk.max(0.25)
        } else {
            0.0
        };
        pose.shadow_k = spring(pose.shadow_k, shadow_t, k_shadow);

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

fn apply_phones(
    time: Res<Time>,
    persons: Query<&Person>,
    mut phones: Query<(&PhoneLight, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for (phone, mut tr) in &mut phones {
        if let Ok(p) = persons.get(phone.person) {
            // cintilação leve e defasada: pontinhos vivos, não LED fixo
            let s = p.phone_glow * (0.92 + 0.08 * (t * 6.3 + p.phase * 3.0).sin());
            tr.scale = Vec3::new(s, s, s);
        }
    }
}


/// Primeiro plano + véus: balanço no beat, rim tingido pelo campo.
/// No silêncio/blackout o rim apaga junto (só celulares restam).
fn update_foreground(
    time: Res<Time>,
    music: Res<Music>,
    field: Res<FieldColors>,
    mats: Option<Res<CrowdMats>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&Foreground, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let silence_k: f32 = match music.silence_stage { 2 => 0.04, 1 => 0.35, _ => 1.0 };
    let pulse = music.pulse();
    for (fg, mut tr) in &mut q {
        let jump = if music.playing {
            ((music.beat_phase + fg.phase * 0.01) * PI).sin().abs().powf(0.8)
                * (0.05 + 0.16 * energy) * fg.amp
        } else {
            (t * 1.4 + fg.phase).sin() * 0.015
        };
        tr.translation = fg.base + Vec3::new(
            (t * 0.6 + fg.phase).sin() * 0.05 * fg.amp,
            jump * silence_k.max(0.25),
            0.0,
        );
        tr.rotation = Quat::from_euler(
            EulerRot::XYZ,
            -pulse * 0.03 * energy,
            0.0,
            (music.beat_total * PI * 0.5 + fg.phase).sin() * 0.045 * (0.4 + energy),
        );
    }
    if let Some(mats) = mats {
        let k = (0.020 + 0.045 * pulse + 0.030 * energy) * silence_k;
        if let Some(mut m) = materials.get_mut(&mats.foreground) {
            m.base_color = Color::srgb(
                0.008 + field.field[0] * k,
                0.009 + field.field[1] * k,
                0.016 + field.field[2] * k,
            );
        }
        if let Some(mut m) = materials.get_mut(&mats.haze) {
            let hk = (0.05 + 0.10 * energy) * silence_k;
            m.emissive = LinearRgba::new(field.field[0] * hk, field.field[1] * hk, field.field[2] * hk, 1.0);
            m.base_color = Color::srgba(field.field[0], field.field[1], field.field[2], 0.13 * silence_k + 0.02);
        }
    }
}
