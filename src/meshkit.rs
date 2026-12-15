//! Kit de modelagem procedural do Festival Simulator.
//!
//! Funções puras que constroem um [`Mesh`] (topologia `TriangleList`,
//! atributos `POSITION`/`NORMAL`/`UV_0`, índices `U32`) sem tocar em
//! `Assets`, entidades ou GPU. Quem chama decide o material e onde a
//! geometria entra na cena:
//!
//! ```ignore
//! mod meshkit; // em main.rs
//! use meshkit::{lathe, Normals};
//!
//! // Torre/vaso: perfil (raio, altura) girado em torno do eixo Y.
//! let perfil = [(2.2, 0.0), (2.2, 1.0), (1.2, 3.0), (1.6, 5.0), (0.0, 6.0)];
//! let mesh = meshes.add(lathe(&perfil, 24, Normals::Smooth));
//! commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()));
//! ```
//!
//! Convenções de todo o kit:
//!
//! - Sistema destro, **Y para cima** (padrão do Bevy); faces frontais são
//!   anti-horárias vistas de fora, como o pipeline espera.
//! - Entrada inválida (perfil curto demais, curva com menos de 2 pontos
//!   etc.) devolve um mesh **vazio**, nunca entra em pânico. Parâmetros de
//!   resolução abaixo do mínimo são elevados ao mínimo (documentado em
//!   cada função).
//! - UVs são simples e pensados para textura repetível/emissiva: `u` ao
//!   redor da forma (0..1, com vértice duplicado na costura para não
//!   interpolar "ao contrário"), `v` ao longo do perfil/curva normalizado
//!   por comprimento de arco (0..1), salvo onde indicado.
//! - Nada aqui anima ou escala com a música: é geometria estática, na
//!   linha da estrutura rígida do palco. Para pulsar, anime o material.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use std::f32::consts::TAU;

/// Como as normais de um mesh são calculadas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Normals {
    /// Normais suaves compartilhadas entre triângulos vizinhos
    /// (`Mesh::compute_smooth_normals`). Ideal para formas orgânicas e
    /// redondas: torres, tubos, arcos.
    #[default]
    Smooth,
    /// Uma normal por face (`duplicate_vertices` +
    /// `Mesh::compute_flat_normals` — o Bevy 0.20 entra em pânico se
    /// `compute_flat_normals` for chamado em mesh indexado, por isso a
    /// duplicação vem antes). O mesh resultante **não tem índices** e tem
    /// 3 vértices por triângulo. Ideal para formas facetadas: extrusões,
    /// cristais, estruturas low-poly.
    Flat,
}

// ---------------------------------------------------------------------
// Infraestrutura interna: acumulador de vértices/UVs/índices.
// ---------------------------------------------------------------------

enum FinishNormals {
    Smooth,
    Flat,
    /// Normais já fornecidas vértice a vértice (fitas).
    Explicit,
}

impl From<Normals> for FinishNormals {
    fn from(n: Normals) -> Self {
        match n {
            Normals::Smooth => FinishNormals::Smooth,
            Normals::Flat => FinishNormals::Flat,
        }
    }
}

#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    /// Só preenchido quando a função fornece normais explícitas; nesse
    /// caso tem exatamente um item por vértice.
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Builder {
    fn new() -> Self {
        Self::default()
    }

    fn vertex(&mut self, pos: Vec3, uv: Vec2) -> u32 {
        self.positions.push(pos.to_array());
        self.uvs.push(uv.to_array());
        (self.positions.len() - 1) as u32
    }

    fn vertex_with_normal(&mut self, pos: Vec3, uv: Vec2, normal: Vec3) -> u32 {
        let idx = self.vertex(pos, uv);
        self.normals.push(normal.to_array());
        idx
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Quad `a-b-c-d` anti-horário visto do lado frontal, dividido em
    /// `(a, b, c)` e `(a, c, d)`. Quem chama garante a ordem.
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    fn finish(self, normals: FinishNormals) -> Mesh {
        if self.positions.is_empty() || self.indices.is_empty() {
            return empty_mesh();
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_indices(Indices::U32(self.indices));
        match normals {
            FinishNormals::Smooth => mesh.compute_smooth_normals(),
            FinishNormals::Flat => {
                // compute_flat_normals exige mesh NÃO indexado no Bevy 0.20.
                mesh.duplicate_vertices();
                mesh.compute_flat_normals();
            }
            FinishNormals::Explicit => {
                debug_assert_eq!(self.normals.len(), mesh.count_vertices());
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
            }
        }
        mesh
    }
}

/// Mesh vazio mas bem-formado (todos os atributos presentes), para os
/// casos de entrada inválida não quebrarem material/pipeline.
fn empty_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new());
    mesh.insert_indices(Indices::U32(Vec::new()));
    mesh
}

/// Frações acumuladas de comprimento de arco de uma polilinha (0..1),
/// para UV `v` com densidade de textura uniforme. Se a polilinha tiver
/// comprimento zero, cai para fração por índice.
fn arc_length_fractions(points: &[Vec3]) -> Vec<f32> {
    let n = points.len();
    let mut cum = Vec::with_capacity(n);
    let mut acc = 0.0f32;
    for i in 0..n {
        if i > 0 {
            acc += points[i].distance(points[i - 1]);
        }
        cum.push(acc);
    }
    if acc > f32::EPSILON {
        for c in &mut cum {
            *c /= acc;
        }
    } else if n > 1 {
        for (i, c) in cum.iter_mut().enumerate() {
            *c = i as f32 / (n - 1) as f32;
        }
    }
    cum
}

// ---------------------------------------------------------------------
// Lathe / revolve
// ---------------------------------------------------------------------

/// Gira um perfil 2D em torno do eixo Y (torno/revolve).
///
/// `profile` é uma lista de pontos `(raio, altura)`, **de baixo para
/// cima**; inverter a ordem inverte as normais (forma vista "de dentro").
/// Raio negativo é limitado a 0. Pontos com raio 0 fecham a forma no eixo
/// (ponta de torre, topo de cúpula) ao custo de triângulos degenerados
/// naquele anel — inofensivo, mas evite vários pontos seguidos com raio 0.
///
/// A forma é aberta nas extremidades do perfil: para fechar embaixo,
/// comece com raio 0 (ex.: `(0.0, 0.0), (2.0, 0.0), ...` desenha o fundo
/// plano). `segments` é elevado a no mínimo 3.
///
/// UV: `u` ao redor (0..1), `v` ao longo do perfil por comprimento de
/// arco. Vértices: `profile.len() * (segments + 1)` (costura duplicada);
/// índices: `(profile.len() - 1) * segments * 6` no modo
/// [`Normals::Smooth`]. Perfil com menos de 2 pontos devolve mesh vazio.
///
/// ```ignore
/// // Cúpula de tenda / sino decorativo:
/// let perfil = [(3.0, 0.0), (3.0, 0.4), (2.4, 1.6), (1.2, 2.6), (0.0, 3.0)];
/// let cupula = lathe(&perfil, 32, Normals::Smooth);
/// ```
pub fn lathe(profile: &[(f32, f32)], segments: u32, normals: Normals) -> Mesh {
    lathe_partial(profile, segments.max(3), 0.0, TAU, normals)
}

/// Como [`lathe`], mas gira só um arco: de `angle_start` até
/// `angle_start + angle_sweep` (radianos, em torno de Y; ângulo 0 aponta
/// para +X e cresce em direção a +Z). `angle_sweep` é limitado a
/// `0..=TAU`. As laterais do corte ficam **abertas** (sem tampa) — bom
/// para conchas, meia-cúpula de palco, fundo de nicho. Para arco com
/// tampa, combine com [`extrude_profile`] ou feche no perfil.
///
/// `segments` (subdivisões do arco) é elevado a no mínimo 1.
///
/// ```ignore
/// // Meia-concha atrás do DJ, aberta para a plateia:
/// let concha = lathe_partial(&perfil, 24, 0.0, std::f32::consts::PI, Normals::Smooth);
/// ```
pub fn lathe_partial(
    profile: &[(f32, f32)],
    segments: u32,
    angle_start: f32,
    angle_sweep: f32,
    normals: Normals,
) -> Mesh {
    if profile.len() < 2 {
        return empty_mesh();
    }
    let segments = segments.max(1);
    let sweep = angle_sweep.clamp(0.0, TAU);
    let cols = segments + 1;

    // v por comprimento de arco do perfil.
    let mut v_of = Vec::with_capacity(profile.len());
    let mut acc = 0.0f32;
    for i in 0..profile.len() {
        if i > 0 {
            let (r0, y0) = profile[i - 1];
            let (r1, y1) = profile[i];
            acc += ((r1 - r0).powi(2) + (y1 - y0).powi(2)).sqrt();
        }
        v_of.push(acc);
    }
    if acc > f32::EPSILON {
        for v in &mut v_of {
            *v /= acc;
        }
    } else {
        let last = (profile.len() - 1) as f32;
        for (i, v) in v_of.iter_mut().enumerate() {
            *v = i as f32 / last;
        }
    }

    let mut b = Builder::new();
    for (i, &(radius, y)) in profile.iter().enumerate() {
        let r = radius.max(0.0);
        for j in 0..cols {
            let t = j as f32 / segments as f32;
            let theta = angle_start + sweep * t;
            let pos = Vec3::new(r * theta.cos(), y, r * theta.sin());
            b.vertex(pos, Vec2::new(t, v_of[i]));
        }
    }
    let at = |i: u32, j: u32| i * cols + j;
    for i in 0..(profile.len() as u32 - 1) {
        for j in 0..segments {
            // Ordem verificada para normal apontando para fora com o
            // perfil de baixo para cima.
            b.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
        }
    }
    b.finish(normals.into())
}

// ---------------------------------------------------------------------
// Extrusão de polígono 2D
// ---------------------------------------------------------------------

/// Extruda um polígono 2D (plano XY) ao longo de Z, centrado na origem:
/// tampas em `z = ±depth/2`, frente voltada para +Z. Use `Transform` para
/// posicionar/girar (ex.: deitar no chão girando -90° em X).
///
/// O polígono pode vir horário ou anti-horário: a orientação é detectada
/// pela área assinada e corrigida. `depth` usa o valor absoluto.
///
/// **Limitação das tampas:** triangulação em leque a partir do vértice 0,
/// correta para polígonos convexos e para polígonos "estrelados" em
/// relação ao vértice 0 (todo o interior visível a partir dele). Polígono
/// côncavo de verdade (letra, estrela de 5 pontas com vales profundos)
/// pode gerar triângulos vazando para fora nas tampas — nesses casos,
/// monte a forma com várias extrusões convexas ou escolha o vértice 0 num
/// ponto que enxergue o polígono inteiro.
///
/// UV: tampas mapeadas pela caixa envolvente do polígono (0..1); laterais
/// com `u` por perímetro acumulado e `v` 0 (trás) .. 1 (frente).
/// [`Normals::Flat`] é o recomendado (arestas vivas); com `Smooth` só os
/// cantos laterais suavizam, as tampas continuam planas (anéis de
/// vértices separados). Polígono com menos de 3 pontos ou área zero
/// devolve mesh vazio.
///
/// ```ignore
/// // Placa hexagonal de LED / símbolo do festival:
/// let hex: Vec<Vec2> = (0..6)
///     .map(|i| { let a = i as f32 * std::f32::consts::TAU / 6.0; Vec2::new(a.cos(), a.sin()) * 2.0 })
///     .collect();
/// let placa = extrude_profile(&hex, 0.35, Normals::Flat);
/// ```
pub fn extrude_profile(profile: &[Vec2], depth: f32, normals: Normals) -> Mesh {
    let n = profile.len();
    if n < 3 {
        return empty_mesh();
    }
    // Área assinada: positiva = anti-horário no plano XY.
    let mut area2 = 0.0f32;
    for i in 0..n {
        let p = profile[i];
        let q = profile[(i + 1) % n];
        area2 += p.x * q.y - q.x * p.y;
    }
    if area2 == 0.0 {
        return empty_mesh();
    }
    let pts: Vec<Vec2> = if area2 < 0.0 {
        profile.iter().rev().copied().collect()
    } else {
        profile.to_vec()
    };
    let half = depth.abs() * 0.5;

    // Caixa envolvente para UV das tampas.
    let mut min = pts[0];
    let mut max = pts[0];
    for p in &pts {
        min = min.min(*p);
        max = max.max(*p);
    }
    let span = (max - min).max(Vec2::splat(f32::EPSILON));
    let cap_uv = |p: Vec2| (p - min) / span;

    // u lateral por perímetro acumulado (com costura: n+1 colunas).
    let mut perim = vec![0.0f32; n + 1];
    for i in 0..n {
        perim[i + 1] = perim[i] + pts[i].distance(pts[(i + 1) % n]);
    }
    let total_perim = perim[n].max(f32::EPSILON);

    let mut b = Builder::new();
    // Anéis: tampa da frente, tampa de trás, lateral frente, lateral trás.
    let front_cap: Vec<u32> = pts
        .iter()
        .map(|p| b.vertex(Vec3::new(p.x, p.y, half), cap_uv(*p)))
        .collect();
    let back_cap: Vec<u32> = pts
        .iter()
        .map(|p| b.vertex(Vec3::new(p.x, p.y, -half), cap_uv(*p)))
        .collect();
    let mut side_front = Vec::with_capacity(n + 1);
    let mut side_back = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let p = pts[i % n];
        let u = perim[i] / total_perim;
        side_front.push(b.vertex(Vec3::new(p.x, p.y, half), Vec2::new(u, 1.0)));
        side_back.push(b.vertex(Vec3::new(p.x, p.y, -half), Vec2::new(u, 0.0)));
    }

    // Tampas em leque a partir do vértice 0 (ver limitação no doc).
    for i in 1..n - 1 {
        b.tri(front_cap[0], front_cap[i], front_cap[i + 1]); // normal +Z
        b.tri(back_cap[0], back_cap[i + 1], back_cap[i]); // normal -Z
    }
    // Laterais: normal para fora com polígono anti-horário.
    for i in 0..n {
        b.quad(side_front[i], side_back[i], side_back[i + 1], side_front[i + 1]);
    }
    b.finish(normals.into())
}

// ---------------------------------------------------------------------
// Curva Catmull-Rom e frames com transporte paralelo
// ---------------------------------------------------------------------

/// Amostra uma curva Catmull-Rom uniforme que **passa por todos os
/// pontos de controle**, `samples_per_segment` amostras por trecho entre
/// pontos vizinhos (mínimo 1; com 1, devolve a polilinha dos controles).
///
/// - Aberta (`closed = false`): `(n - 1) * samples_per_segment + 1`
///   pontos, incluindo as duas extremidades. As pontas usam o ponto
///   extremo duplicado como vizinho fantasma, então a curva pode
///   "achatar" um pouco no primeiro/último trecho.
/// - Fechada (`closed = true`, exige 3+ pontos): `n * samples_per_segment`
///   pontos, sem repetir o primeiro no fim — quem fecha o anel é a
///   função que consome (tubo/fita adicionam a costura).
///
/// Útil também fora de mesh: posicionar lâmpadas, bandeirolas ou fumaça
/// ao longo do mesmo caminho de um tubo/fita. Menos de 2 pontos devolve
/// a entrada como está. Evite pontos de controle duplicados seguidos:
/// geram tangente nula e torção imprevisível nos frames.
pub fn catmull_rom_points(
    control_points: &[Vec3],
    samples_per_segment: u32,
    closed: bool,
) -> Vec<Vec3> {
    let n = control_points.len();
    if n < 2 {
        return control_points.to_vec();
    }
    let sps = samples_per_segment.max(1);
    let eval = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32| {
        let t2 = t * t;
        let t3 = t2 * t;
        0.5 * ((2.0 * p1)
            + (-p0 + p2) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
    };

    let mut out = Vec::new();
    if closed && n >= 3 {
        for i in 0..n {
            let p0 = control_points[(i + n - 1) % n];
            let p1 = control_points[i];
            let p2 = control_points[(i + 1) % n];
            let p3 = control_points[(i + 2) % n];
            for s in 0..sps {
                out.push(eval(p0, p1, p2, p3, s as f32 / sps as f32));
            }
        }
    } else {
        for i in 0..n - 1 {
            let p0 = if i == 0 {
                control_points[0]
            } else {
                control_points[i - 1]
            };
            let p1 = control_points[i];
            let p2 = control_points[i + 1];
            let p3 = if i + 2 < n {
                control_points[i + 2]
            } else {
                control_points[n - 1]
            };
            for s in 0..sps {
                out.push(eval(p0, p1, p2, p3, s as f32 / sps as f32));
            }
        }
        out.push(control_points[n - 1]);
    }
    out
}

/// Frame ortonormal ao longo da curva: `binormal = tangent × normal`.
#[derive(Clone, Copy)]
struct Frame {
    tangent: Vec3,
    normal: Vec3,
    binormal: Vec3,
}

/// Qualquer vetor unitário perpendicular a `t` (unitário), preferindo
/// partir do eixo Y para o frame inicial nascer "em pé" em curvas
/// predominantemente horizontais.
fn any_perpendicular(t: Vec3) -> Vec3 {
    let axis = if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    (axis - t * t.dot(axis)).normalize_or_zero()
}

fn curve_tangents(points: &[Vec3], closed: bool) -> Vec<Vec3> {
    let n = points.len();
    let mut tangents = Vec::with_capacity(n);
    let mut last_valid = Vec3::X;
    for i in 0..n {
        let prev = if i == 0 {
            if closed {
                points[n - 1]
            } else {
                points[0]
            }
        } else {
            points[i - 1]
        };
        let next = if i + 1 == n {
            if closed {
                points[0]
            } else {
                points[n - 1]
            }
        } else {
            points[i + 1]
        };
        let mut t = (next - prev).normalize_or_zero();
        if t == Vec3::ZERO {
            t = last_valid;
        } else {
            last_valid = t;
        }
        tangents.push(t);
    }
    tangents
}

/// Frames por **transporte paralelo**: a normal é girada pela rotação
/// mínima entre tangentes vizinhas, o que evita a torção/brusquidão do
/// frame de Frenet em trechos retos ou com inflexão (trilho de luz não
/// "capota" no meio). Em curva fechada, o desencontro de torção ao dar a
/// volta completa é medido e distribuído ao longo do anel, para a costura
/// não ter degrau.
fn parallel_transport_frames(points: &[Vec3], closed: bool) -> Vec<Frame> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    let tangents = curve_tangents(points, closed);
    let mut normals = Vec::with_capacity(n);
    normals.push(any_perpendicular(tangents[0]));
    for i in 1..n {
        let rot = Quat::from_rotation_arc(tangents[i - 1], tangents[i]);
        let mut normal = rot * normals[i - 1];
        normal = (normal - tangents[i] * normal.dot(tangents[i])).normalize_or_zero();
        if normal == Vec3::ZERO {
            normal = any_perpendicular(tangents[i]);
        }
        normals.push(normal);
    }

    if closed && n > 2 {
        // Transporta a última normal de volta à primeira tangente e mede
        // o ângulo de desencontro em torno dela.
        let rot = Quat::from_rotation_arc(tangents[n - 1], tangents[0]);
        let mut end = rot * normals[n - 1];
        end = (end - tangents[0] * end.dot(tangents[0])).normalize_or_zero();
        if end != Vec3::ZERO {
            let start = normals[0];
            let phi = start
                .cross(end)
                .dot(tangents[0])
                .atan2(start.dot(end).clamp(-1.0, 1.0));
            if phi.abs() > f32::EPSILON {
                for i in 0..n {
                    let correction = -phi * (i as f32 / n as f32);
                    normals[i] =
                        Quat::from_axis_angle(tangents[i], correction) * normals[i];
                }
            }
        }
    }

    tangents
        .into_iter()
        .zip(normals)
        .map(|(tangent, normal)| Frame {
            tangent,
            normal,
            binormal: tangent.cross(normal),
        })
        .collect()
}

/// Amostras + frames prontos para tubo/fita, já com o ponto de costura
/// repetido no fim quando a curva é fechada.
fn sampled_curve(
    control_points: &[Vec3],
    samples_per_segment: u32,
    closed: bool,
) -> Option<(Vec<Vec3>, Vec<Frame>)> {
    if control_points.len() < 2 || (closed && control_points.len() < 3) {
        return None;
    }
    let mut points = catmull_rom_points(control_points, samples_per_segment, closed);
    let mut frames = parallel_transport_frames(&points, closed);
    if closed {
        points.push(points[0]);
        frames.push(frames[0]);
    }
    Some((points, frames))
}

// ---------------------------------------------------------------------
// Tubo ao longo de curva
// ---------------------------------------------------------------------

/// Opções de [`tube_along_curve`] / [`tube_along_curve_tapered`].
#[derive(Clone, Copy, Debug)]
pub struct TubeOptions {
    /// Lados da seção circular (mínimo 3; 8–16 bastam para truss/cabo).
    pub radial_segments: u32,
    /// Amostras da curva por trecho entre pontos de controle (mínimo 1).
    pub samples_per_segment: u32,
    /// Fecha a curva em anel (exige 3+ pontos de controle; tampas são
    /// ignoradas).
    pub closed: bool,
    /// Tampa plana na extremidade inicial (curva aberta).
    pub cap_start: bool,
    /// Tampa plana na extremidade final (curva aberta).
    pub cap_end: bool,
    /// Normais da parede do tubo. As tampas são sempre planas, mesmo em
    /// [`Normals::Smooth`] (anéis de vértices próprios).
    pub normals: Normals,
}

impl Default for TubeOptions {
    fn default() -> Self {
        Self {
            radial_segments: 12,
            samples_per_segment: 8,
            closed: false,
            cap_start: true,
            cap_end: true,
            normals: Normals::Smooth,
        }
    }
}

/// Tubo de raio constante ao longo de uma curva Catmull-Rom pelos pontos
/// de controle — cabo de luz, arco de truss, mangueira de LED, cauda de
/// cometa. Frames por transporte paralelo (sem torção brusca).
///
/// UV: `u` ao redor da seção (0..1), `v` ao longo da curva por
/// comprimento de arco (0..1) — textura listrada/emissiva anda ao longo
/// do tubo animando o offset de `v` no material. Tampas têm UV planar
/// circular 0..1. Menos de 2 pontos (ou menos de 3 se fechado) devolve
/// mesh vazio; raio negativo é limitado a 0.
///
/// ```ignore
/// // Arco de luz sobre o palco:
/// let pontos = [vec3(-14.0, 0.0, 0.0), vec3(-7.0, 9.0, 0.0),
///               vec3(7.0, 9.0, 0.0), vec3(14.0, 0.0, 0.0)];
/// let arco = tube_along_curve(&pontos, 0.18, TubeOptions::default());
/// ```
pub fn tube_along_curve(
    control_points: &[Vec3],
    radius: f32,
    options: TubeOptions,
) -> Mesh {
    tube_impl(control_points, &|_| radius, options)
}

/// Como [`tube_along_curve`], mas o raio varia: `radius_fn(t)` recebe
/// `t` em 0..1 **por amostra ao longo da curva** (não por comprimento de
/// arco — em trechos com pontos de controle espaçados de forma desigual,
/// o afunilamento acompanha os controles, o que costuma ser o desejado).
/// Raio 0 numa ponta faz ponta fechada em cone (dispensa a tampa).
/// Em curva fechada, o raio da costura é forçado igual ao de `t = 0`.
///
/// ```ignore
/// // Feixe/cauda que afina até sumir:
/// let cauda = tube_along_curve_tapered(&pontos, |t| 0.35 * (1.0 - t), TubeOptions {
///     cap_end: false,
///     ..TubeOptions::default()
/// });
/// ```
pub fn tube_along_curve_tapered(
    control_points: &[Vec3],
    radius_fn: impl Fn(f32) -> f32,
    options: TubeOptions,
) -> Mesh {
    tube_impl(control_points, &radius_fn, options)
}

fn tube_impl(
    control_points: &[Vec3],
    radius_fn: &dyn Fn(f32) -> f32,
    options: TubeOptions,
) -> Mesh {
    let Some((points, frames)) =
        sampled_curve(control_points, options.samples_per_segment, options.closed)
    else {
        return empty_mesh();
    };
    let radial = options.radial_segments.max(3);
    let cols = radial + 1;
    let rings = points.len();
    let v_of = arc_length_fractions(&points);

    let radius_at = |i: usize| -> f32 {
        if options.closed && i + 1 == rings {
            radius_fn(0.0).max(0.0)
        } else if rings > 1 {
            radius_fn(i as f32 / (rings - 1) as f32).max(0.0)
        } else {
            radius_fn(0.0).max(0.0)
        }
    };

    let mut b = Builder::new();
    for i in 0..rings {
        let r = radius_at(i);
        let frame = frames[i];
        for j in 0..cols {
            let t = j as f32 / radial as f32;
            let phi = t * TAU;
            let offset = frame.normal * phi.cos() + frame.binormal * phi.sin();
            b.vertex(points[i] + offset * r, Vec2::new(t, v_of[i]));
        }
    }
    let at = |i: u32, j: u32| i * cols + j;
    for i in 0..(rings as u32 - 1) {
        for j in 0..radial {
            b.quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
        }
    }

    if !options.closed {
        // Tampas com anel próprio: planas mesmo com normais suaves.
        let mut add_cap = |b: &mut Builder, ring: usize, flip: bool| {
            let frame = frames[ring];
            let r = radius_at(ring);
            let center = b.vertex(points[ring], Vec2::splat(0.5));
            let mut ring_verts = Vec::with_capacity(cols as usize);
            for j in 0..cols {
                let t = j as f32 / radial as f32;
                let phi = t * TAU;
                let offset = frame.normal * phi.cos() + frame.binormal * phi.sin();
                let uv = Vec2::new(0.5 + 0.5 * phi.cos(), 0.5 + 0.5 * phi.sin());
                ring_verts.push(b.vertex(points[ring] + offset * r, uv));
            }
            for j in 0..radial as usize {
                if flip {
                    // Tampa inicial: normal contra a tangente.
                    b.tri(center, ring_verts[j + 1], ring_verts[j]);
                } else {
                    b.tri(center, ring_verts[j], ring_verts[j + 1]);
                }
            }
        };
        if options.cap_start {
            add_cap(&mut b, 0, true);
        }
        if options.cap_end {
            add_cap(&mut b, rings - 1, false);
        }
    }
    b.finish(options.normals.into())
}

// ---------------------------------------------------------------------
// Fita ao longo de curva
// ---------------------------------------------------------------------

/// Para onde a largura da fita se espalha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RibbonOrientation {
    /// Fita deitada (normal ≈ +Y): trilho de luz no chão, caminho
    /// brilhante, faixa sobre a multidão vista de cima.
    Horizontal,
    /// Fita em pé (largura ≈ vertical, normal horizontal): parede de
    /// aurora, cortina de luz, banner ondulado.
    Vertical,
    /// Normal desejada fixa: a largura se espalha perpendicular à curva e
    /// a essa direção (ex.: `Facing(Vec3::Z)` para fita sempre voltada
    /// para a plateia/câmera inicial). Direção nula cai para +Y.
    Facing(Vec3),
}

/// Opções de [`ribbon_along_curve`] / [`ribbon_along_curve_tapered`].
#[derive(Clone, Copy, Debug)]
pub struct RibbonOptions {
    /// Amostras da curva por trecho entre pontos de controle (mínimo 1).
    pub samples_per_segment: u32,
    /// Fecha a curva em anel (exige 3+ pontos de controle).
    pub closed: bool,
    /// Orientação da largura; ver [`RibbonOrientation`].
    pub orientation: RibbonOrientation,
    /// Quantas vezes a textura se repete ao longo da fita (`u` vai de 0
    /// a `uv_repeat`). Combine com textura de wrap repetido e anime o
    /// offset para o fluxo de luz andar.
    pub uv_repeat: f32,
}

impl Default for RibbonOptions {
    fn default() -> Self {
        Self {
            samples_per_segment: 8,
            closed: false,
            orientation: RibbonOrientation::Vertical,
            uv_repeat: 1.0,
        }
    }
}

/// Fita (tira plana) de largura constante ao longo de uma curva
/// Catmull-Rom — trilho de luz, aurora, feixe achatado, faixa decorativa.
///
/// As normais são explícitas e acompanham a orientação escolhida. A fita
/// é **de um lado só**: para aurora/cortina vista dos dois lados, use
/// material com `double_sided: true` e `cull_mode: None` (no
/// `StandardMaterial` do Bevy), senão o verso some.
///
/// UV: `u` ao longo da curva por comprimento de arco, de 0 a
/// [`RibbonOptions::uv_repeat`]; `v` é 1 na borda do lado positivo da
/// largura (topo, na orientação vertical) e 0 na outra — gradiente
/// vertical de aurora é só pintar `v` na textura/shader. Menos de 2
/// pontos (ou menos de 3 se fechado) devolve mesh vazio; largura
/// negativa é limitada a 0.
///
/// ```ignore
/// // Aurora sobre o palco, textura fluindo via offset de u:
/// let pontos = [vec3(-30.0, 18.0, -10.0), vec3(-10.0, 24.0, -14.0),
///               vec3(12.0, 21.0, -12.0), vec3(30.0, 17.0, -8.0)];
/// let aurora = ribbon_along_curve(&pontos, 6.0, RibbonOptions {
///     uv_repeat: 4.0,
///     ..RibbonOptions::default() // Vertical
/// });
/// ```
pub fn ribbon_along_curve(
    control_points: &[Vec3],
    width: f32,
    options: RibbonOptions,
) -> Mesh {
    ribbon_impl(control_points, &|_| width, options)
}

/// Como [`ribbon_along_curve`], mas a largura varia com `width_fn(t)`,
/// `t` em 0..1 por amostra ao longo da curva (mesma convenção de
/// [`tube_along_curve_tapered`]). Largura 0 numa ponta fecha a fita em
/// bico. Em curva fechada, a largura da costura é forçada igual à de
/// `t = 0`.
pub fn ribbon_along_curve_tapered(
    control_points: &[Vec3],
    width_fn: impl Fn(f32) -> f32,
    options: RibbonOptions,
) -> Mesh {
    ribbon_impl(control_points, &width_fn, options)
}

fn ribbon_impl(
    control_points: &[Vec3],
    width_fn: &dyn Fn(f32) -> f32,
    options: RibbonOptions,
) -> Mesh {
    let Some((points, frames)) =
        sampled_curve(control_points, options.samples_per_segment, options.closed)
    else {
        return empty_mesh();
    };
    let samples = points.len();
    let u_of = arc_length_fractions(&points);

    let width_at = |i: usize| -> f32 {
        if options.closed && i + 1 == samples {
            width_fn(0.0).max(0.0)
        } else if samples > 1 {
            width_fn(i as f32 / (samples - 1) as f32).max(0.0)
        } else {
            width_fn(0.0).max(0.0)
        }
    };

    let mut b = Builder::new();
    let mut prev_side: Option<Vec3> = None;
    for i in 0..samples {
        let tangent = frames[i].tangent;
        let mut side = match options.orientation {
            RibbonOrientation::Horizontal => Vec3::Y.cross(tangent).normalize_or_zero(),
            RibbonOrientation::Vertical => {
                (Vec3::Y - tangent * tangent.y).normalize_or_zero()
            }
            RibbonOrientation::Facing(dir) => {
                let dir = if dir == Vec3::ZERO {
                    Vec3::Y
                } else {
                    dir.normalize_or_zero()
                };
                dir.cross(tangent).normalize_or_zero()
            }
        };
        if side == Vec3::ZERO {
            // Tangente paralela à referência (ex.: fita vertical subindo
            // reto): mantém a direção lateral anterior, reprojetada.
            side = match prev_side {
                Some(prev) => (prev - tangent * prev.dot(tangent)).normalize_or_zero(),
                None => Vec3::ZERO,
            };
            if side == Vec3::ZERO {
                side = any_perpendicular(tangent);
            }
        } else if let Some(prev) = prev_side {
            // Continuidade: sem isso a fita pode virar do avesso de uma
            // amostra para outra ao cruzar a singularidade da referência.
            if side.dot(prev) < 0.0 {
                side = -side;
            }
        }
        prev_side = Some(side);

        let normal = tangent.cross(side).normalize_or_zero();
        let half = width_at(i) * 0.5;
        let u = u_of[i] * options.uv_repeat;
        // a = borda +side (v=1), b = borda -side (v=0).
        b.vertex_with_normal(points[i] + side * half, Vec2::new(u, 1.0), normal);
        b.vertex_with_normal(points[i] - side * half, Vec2::new(u, 0.0), normal);
    }
    for i in 0..(samples as u32 - 1) {
        let (a0, b0) = (2 * i, 2 * i + 1);
        let (a1, b1) = (2 * i + 2, 2 * i + 3);
        b.quad(a0, b0, b1, a1);
    }
    b.finish(FinishNormals::Explicit)
}

// ---------------------------------------------------------------------
// Arco de toro / tubo em arco
// ---------------------------------------------------------------------

/// Segmento de toro: anel de raio `major_radius` no plano XZ (eixo Y,
/// como o `Torus` do Bevy), seção circular de raio `minor_radius`,
/// varrendo `arc_angle` radianos a partir de +X em direção a -Z (sentido
/// anti-horário visto de cima). Arco parcial ganha tampas planas nas
/// pontas; `arc_angle >= TAU` fecha o anel inteiro, sem tampas.
///
/// `major_segments`/`minor_segments` são elevados a no mínimo 3. UV: `u`
/// ao longo do arco (0..1 sobre o arco varrido, não sobre a volta
/// inteira), `v` ao redor da seção. Para arco em outro plano (portal
/// vertical sobre o palco), gire com `Transform` — ex.: rotação de 90°
/// em X põe o anel no plano XY, em pé.
///
/// ```ignore
/// // Meio-anel decorativo em pé atrás do telão:
/// let meio_anel = torus_segment(9.0, 0.35, std::f32::consts::PI, 40, 12, Normals::Smooth);
/// ```
pub fn torus_segment(
    major_radius: f32,
    minor_radius: f32,
    arc_angle: f32,
    major_segments: u32,
    minor_segments: u32,
    normals: Normals,
) -> Mesh {
    let major_segments = major_segments.max(3);
    let minor_segments = minor_segments.max(3);
    let arc = arc_angle.clamp(0.0, TAU);
    if arc == 0.0 {
        return empty_mesh();
    }
    let big_r = major_radius.max(0.0);
    let small_r = minor_radius.max(0.0);
    let cols = minor_segments + 1;
    let rings = major_segments + 1;

    // Centro do anel e direção radial em cada passo do arco.
    let center_at = |theta: f32| Vec3::new(big_r * theta.cos(), 0.0, -big_r * theta.sin());
    let radial_at = |theta: f32| Vec3::new(theta.cos(), 0.0, -theta.sin());

    let mut b = Builder::new();
    for i in 0..rings {
        let t = i as f32 / major_segments as f32;
        let theta = arc * t;
        let center = center_at(theta);
        let radial = radial_at(theta);
        for j in 0..cols {
            let s = j as f32 / minor_segments as f32;
            let phi = s * TAU;
            let offset = radial * phi.cos() + Vec3::Y * phi.sin();
            b.vertex(center + offset * small_r, Vec2::new(t, s));
        }
    }
    let at = |i: u32, j: u32| i * cols + j;
    for i in 0..major_segments {
        for j in 0..minor_segments {
            // Ordem verificada para normal para fora do tubo do anel.
            b.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
        }
    }

    if arc < TAU - f32::EPSILON {
        // Tampas planas com anel próprio (mesma ideia do tubo).
        let mut add_cap = |b: &mut Builder, theta: f32, flip: bool| {
            let center = center_at(theta);
            let radial = radial_at(theta);
            let center_vert = b.vertex(center, Vec2::splat(0.5));
            let mut ring_verts = Vec::with_capacity(cols as usize);
            for j in 0..cols {
                let s = j as f32 / minor_segments as f32;
                let phi = s * TAU;
                let offset = radial * phi.cos() + Vec3::Y * phi.sin();
                let uv = Vec2::new(0.5 + 0.5 * phi.cos(), 0.5 + 0.5 * phi.sin());
                ring_verts.push(b.vertex(center + offset * small_r, uv));
            }
            for j in 0..minor_segments as usize {
                if flip {
                    b.tri(center_vert, ring_verts[j + 1], ring_verts[j]);
                } else {
                    b.tri(center_vert, ring_verts[j], ring_verts[j + 1]);
                }
            }
        };
        // Na base (radial, Y), o leque (centro, j, j+1) aponta contra o
        // sentido do arco: é a tampa inicial; a final vai invertida.
        add_cap(&mut b, 0.0, false);
        add_cap(&mut b, arc, true);
    }
    b.finish(normals.into())
}

/// Atalho para o caso comum de arco de tubo com normais suaves: anel de
/// raio `radius` no plano XZ, tubo de raio `tube_radius`, varrendo
/// `arc_angle` radianos a partir de +X (ver [`torus_segment`] para
/// orientação, tampas e como pôr o arco em pé com `Transform`).
/// `segments`/`radial_segments` são elevados a no mínimo 3.
///
/// ```ignore
/// // Portal semicircular de truss sobre a entrada (girar 90° em X p/ ficar em pé):
/// let portal = arc_tube(6.0, 0.22, std::f32::consts::PI, 36, 10);
/// ```
pub fn arc_tube(
    radius: f32,
    tube_radius: f32,
    arc_angle: f32,
    segments: u32,
    radial_segments: u32,
) -> Mesh {
    torus_segment(
        radius,
        tube_radius,
        arc_angle,
        segments,
        radial_segments,
        Normals::Smooth,
    )
}

// ---------------------------------------------------------------------
// Testes: só construção de Mesh (sem GPU), contagens de vértices/índices.
// Rodam com `cargo test` nativo; não exigem janela nem render.
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn index_count(mesh: &Mesh) -> usize {
        match mesh.indices() {
            Some(Indices::U32(v)) => v.len(),
            Some(Indices::U16(v)) => v.len(),
            None => 0,
        }
    }

    #[test]
    fn lathe_counts_smooth_and_flat() {
        let profile = [(1.0, 0.0), (1.5, 1.0), (0.0, 2.0)];
        let smooth = lathe(&profile, 8, Normals::Smooth);
        // 3 anéis × (8+1) colunas; 2 faixas × 8 quads × 6 índices.
        assert_eq!(smooth.count_vertices(), 27);
        assert_eq!(index_count(&smooth), 96);

        let flat = lathe(&profile, 8, Normals::Flat);
        // Flat duplica vértices e remove os índices: 32 triângulos × 3.
        assert_eq!(flat.count_vertices(), 96);
        assert_eq!(index_count(&flat), 0);
    }

    #[test]
    fn lathe_invalid_profile_is_empty_not_panic() {
        assert_eq!(lathe(&[(1.0, 0.0)], 8, Normals::Smooth).count_vertices(), 0);
        assert_eq!(lathe(&[], 8, Normals::Smooth).count_vertices(), 0);
    }

    #[test]
    fn extrude_square_counts() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let smooth = extrude_profile(&square, 1.0, Normals::Smooth);
        // Tampas 2×4 + laterais 2×(4+1) = 18 vértices;
        // triângulos: tampas 4 + laterais 8 = 12 → 36 índices.
        assert_eq!(smooth.count_vertices(), 18);
        assert_eq!(index_count(&smooth), 36);

        // Polígono horário é corrigido e dá a mesma contagem.
        let mut cw = square;
        cw.reverse();
        let flat = extrude_profile(&cw, 1.0, Normals::Flat);
        assert_eq!(flat.count_vertices(), 36);
        assert_eq!(index_count(&flat), 0);
    }

    #[test]
    fn tube_counts_with_caps() {
        let points = [Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0), Vec3::new(2.0, 3.0, 0.0)];
        let mesh = tube_along_curve(
            &points,
            0.25,
            TubeOptions {
                radial_segments: 8,
                samples_per_segment: 4,
                ..TubeOptions::default()
            },
        );
        // Amostras: (3-1)×4+1 = 9 anéis × 9 colunas = 81;
        // tampas: 2 × (9 do anel + 1 centro) = 20. Total 101.
        assert_eq!(mesh.count_vertices(), 101);
        // Parede: 8×8 quads ×6 = 384; tampas: 2×8 triângulos ×3 = 48.
        assert_eq!(index_count(&mesh), 432);
    }

    #[test]
    fn tube_closed_has_no_caps() {
        let points = [
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -2.0),
        ];
        let mesh = tube_along_curve(
            &points,
            0.2,
            TubeOptions {
                radial_segments: 6,
                samples_per_segment: 2,
                closed: true,
                cap_start: true, // deve ser ignorado em anel fechado
                cap_end: true,
                ..TubeOptions::default()
            },
        );
        // Amostras: 4×2 = 8 + costura = 9 anéis × 7 colunas = 63.
        assert_eq!(mesh.count_vertices(), 63);
        assert_eq!(index_count(&mesh), 8 * 6 * 6);
    }

    #[test]
    fn ribbon_counts() {
        let points = [Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0), Vec3::new(2.0, 3.0, 0.0)];
        let mesh = ribbon_along_curve(
            &points,
            1.0,
            RibbonOptions {
                samples_per_segment: 4,
                ..RibbonOptions::default()
            },
        );
        // 9 amostras × 2 bordas; 8 quads × 6 índices.
        assert_eq!(mesh.count_vertices(), 18);
        assert_eq!(index_count(&mesh), 48);
    }

    #[test]
    fn torus_segment_counts_partial_and_full() {
        let partial = torus_segment(3.0, 0.5, std::f32::consts::PI, 8, 6, Normals::Smooth);
        // Anéis: 9 × 7 = 63; tampas: 2 × (7+1) = 16. Total 79.
        assert_eq!(partial.count_vertices(), 79);
        // Parede: 8×6×6 = 288; tampas: 2×6×3 = 36.
        assert_eq!(index_count(&partial), 324);

        let full = arc_tube(3.0, 0.5, TAU, 8, 6);
        assert_eq!(full.count_vertices(), 63);
        assert_eq!(index_count(&full), 288);
    }

    #[test]
    fn catmull_rom_passes_through_control_points() {
        let points = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0)];
        let sampled = catmull_rom_points(&points, 4, false);
        assert_eq!(sampled.len(), 9);
        assert_eq!(sampled[0], points[0]);
        assert_eq!(sampled[4], points[1]);
        assert_eq!(sampled[8], points[2]);

        let closed = catmull_rom_points(&points, 4, true);
        assert_eq!(closed.len(), 12);
        assert_eq!(closed[0], points[0]);
    }

    #[test]
    fn invalid_inputs_are_empty_not_panic() {
        assert_eq!(
            tube_along_curve(&[Vec3::ZERO], 0.2, TubeOptions::default()).count_vertices(),
            0
        );
        assert_eq!(
            ribbon_along_curve(&[], 1.0, RibbonOptions::default()).count_vertices(),
            0
        );
        assert_eq!(
            extrude_profile(&[Vec2::ZERO, Vec2::X], 1.0, Normals::Flat).count_vertices(),
            0
        );
    }
}
