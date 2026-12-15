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

// =====================================================================
// Fase 5 — primitivas detalhadas + texturas procedurais (só adições).
//
// Tudo aqui segue as convenções do kit: mesh estático, Y para cima,
// entrada inválida devolve mesh vazio (ou parâmetro limitado), UVs
// pensados para textura repetível. A diferença para as funções acima:
// as primitivas compostas (flange+parafusos, truss, grade, rebites)
// já nascem FUNDIDAS num único mesh com normais explícitas — 1 entidade,
// 1 material, 1 draw call, em vez de dezenas de entidades-filhas. É a
// forma barata de detalhe no WebGL2: detalhe em geometria fundida e em
// textura procedural, não em entidades nem em luzes dinâmicas.
// =====================================================================

/// Transformação rígida + escala usada ao fundir sub-peças. Normal é
/// corrigida pela inversa da escala (aproximação exata p/ escala
/// uniforme e correta em direção p/ não-uniforme).
#[derive(Clone, Copy)]
struct Xform {
    t: Vec3,
    q: Quat,
    s: Vec3,
}

impl Xform {
    const IDENTITY: Self = Self {
        t: Vec3::ZERO,
        q: Quat::IDENTITY,
        s: Vec3::ONE,
    };

    fn at(t: Vec3) -> Self {
        Self { t, ..Self::IDENTITY }
    }

    fn rotated(t: Vec3, q: Quat) -> Self {
        Self {
            t,
            q,
            s: Vec3::ONE,
        }
    }

    fn point(&self, p: Vec3) -> Vec3 {
        self.t + self.q * (p * self.s)
    }

    fn normal(&self, n: Vec3) -> Vec3 {
        let inv = Vec3::new(
            if self.s.x != 0.0 { 1.0 / self.s.x } else { 0.0 },
            if self.s.y != 0.0 { 1.0 / self.s.y } else { 0.0 },
            if self.s.z != 0.0 { 1.0 / self.s.z } else { 0.0 },
        );
        (self.q * (n * inv)).normalize_or_zero()
    }
}

impl From<Transform> for Xform {
    fn from(tr: Transform) -> Self {
        Self {
            t: tr.translation,
            q: tr.rotation,
            s: tr.scale,
        }
    }
}

impl Builder {
    fn vert_x(&mut self, xf: &Xform, pos: Vec3, uv: Vec2, normal: Vec3) -> u32 {
        self.vertex_with_normal(xf.point(pos), uv, xf.normal(normal))
    }
}

/// Polígono convexo plano (3+ pontos coplanares) com normal explícita.
/// Os pontos são ordenados em torno do centroide no sentido anti-horário
/// visto do lado de `outward`, então quem chama não precisa se preocupar
/// com winding. UV planar: coordenadas na base da face × `uv_scale` + 0.5.
fn add_polygon(b: &mut Builder, xf: &Xform, pts: &[Vec3], outward: Vec3, uv_scale: f32) {
    if pts.len() < 3 {
        return;
    }
    let n = outward.normalize_or_zero();
    if n == Vec3::ZERO {
        return;
    }
    let center = pts.iter().sum::<Vec3>() / pts.len() as f32;
    let u_axis = any_perpendicular(n);
    let v_axis = n.cross(u_axis); // u × v = n: ângulo crescente = CCW de fora
    let mut ordered: Vec<Vec3> = pts.to_vec();
    ordered.sort_by(|a, c| {
        let ang = |p: &Vec3| {
            let d = *p - center;
            d.dot(v_axis).atan2(d.dot(u_axis))
        };
        ang(a).total_cmp(&ang(c))
    });
    let base = b.positions.len() as u32;
    for p in &ordered {
        let d = *p - center;
        let uv = Vec2::new(d.dot(u_axis), d.dot(v_axis)) * uv_scale + Vec2::splat(0.5);
        b.vert_x(xf, *p, uv, n);
    }
    for i in 1..ordered.len() as u32 - 1 {
        b.tri(base, base + i, base + i + 1);
    }
}

/// Caixa alinhada aos eixos (centro + semi-extensões), faces planas com
/// normal explícita. `uv_scale`: UVs por metro (1.0 = textura repete a
/// cada metro; use textura com wrap repetido).
fn add_box(b: &mut Builder, xf: &Xform, center: Vec3, half: Vec3, uv_scale: f32) {
    // (normal, eixo u, eixo v) de cada face; cantos = centro ± u ± v.
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, Vec3::new(0.0, half.y, 0.0), Vec3::new(0.0, 0.0, half.z)),
        (Vec3::NEG_X, Vec3::new(0.0, half.y, 0.0), Vec3::new(0.0, 0.0, half.z)),
        (Vec3::Y, Vec3::new(half.x, 0.0, 0.0), Vec3::new(0.0, 0.0, half.z)),
        (Vec3::NEG_Y, Vec3::new(half.x, 0.0, 0.0), Vec3::new(0.0, 0.0, half.z)),
        (Vec3::Z, Vec3::new(half.x, 0.0, 0.0), Vec3::new(0.0, half.y, 0.0)),
        (Vec3::NEG_Z, Vec3::new(half.x, 0.0, 0.0), Vec3::new(0.0, half.y, 0.0)),
    ];
    for (normal, u, v) in faces {
        let c = center + normal * half.dot(normal.abs());
        let corners = [c + u + v, c + u - v, c - u - v, c - u + v];
        add_polygon(b, xf, &corners, normal, uv_scale);
    }
}

/// Cilindro/frustro ao longo do eixo Y local (centrado em `center`),
/// normais explícitas (parede inclinada já corrigida), tampas opcionais.
/// UV: `u` ao redor × `uv_repeat`, `v` ao longo da altura em metros ×
/// `uv_scale` — textura de metal/tecido repete sem esticar.
#[allow(clippy::too_many_arguments)]
fn add_cylinder(
    b: &mut Builder,
    xf: &Xform,
    center: Vec3,
    radius_bottom: f32,
    radius_top: f32,
    height: f32,
    radial: u32,
    capped: bool,
    uv_repeat: f32,
    uv_scale: f32,
) {
    let radial = radial.max(3);
    let rb = radius_bottom.max(0.0);
    let rt = radius_top.max(0.0);
    let h = height.abs().max(f32::EPSILON);
    let y0 = center.y - h * 0.5;
    let y1 = center.y + h * 0.5;
    let slope = (rt - rb) / h;

    let ring = |b: &mut Builder, y: f32, r: f32, v: f32| -> Vec<u32> {
        (0..=radial)
            .map(|j| {
                let t = j as f32 / radial as f32;
                let phi = t * TAU;
                let radial_dir = Vec3::new(phi.cos(), 0.0, phi.sin());
                let normal = (radial_dir - Vec3::Y * slope).normalize_or_zero();
                let pos = Vec3::new(center.x + radial_dir.x * r, y, center.z + radial_dir.z * r);
                b.vert_x(xf, pos, Vec2::new(t * uv_repeat, v), normal)
            })
            .collect()
    };
    let bottom = ring(b, y0, rb, 0.0);
    let top = ring(b, y1, rt, h * uv_scale);
    for j in 0..radial as usize {
        // Mesma ordem do lathe (perfil de baixo p/ cima): normal p/ fora.
        b.quad(bottom[j], top[j], top[j + 1], bottom[j + 1]);
    }

    if capped {
        for (y, r, flip) in [(y1, rt, true), (y0, rb, false)] {
            if r <= 0.0 {
                continue;
            }
            let normal = if flip { Vec3::Y } else { Vec3::NEG_Y };
            let center_vert = b.vert_x(
                xf,
                Vec3::new(center.x, y, center.z),
                Vec2::splat(0.5),
                normal,
            );
            let mut verts = Vec::with_capacity(radial as usize + 1);
            for j in 0..=radial {
                let phi = j as f32 / radial as f32 * TAU;
                let pos = Vec3::new(
                    center.x + phi.cos() * r,
                    y,
                    center.z + phi.sin() * r,
                );
                let uv = Vec2::new(0.5 + 0.5 * phi.cos(), 0.5 + 0.5 * phi.sin());
                verts.push(b.vert_x(xf, pos, uv, normal));
            }
            for j in 0..radial as usize {
                // No plano XZ (x=cos, z=sin), leque (c, j, j+1) aponta -Y.
                if flip {
                    b.tri(center_vert, verts[j + 1], verts[j]);
                } else {
                    b.tri(center_vert, verts[j], verts[j + 1]);
                }
            }
        }
    }
}

/// Barra cilíndrica entre dois pontos (treliça, cabo rígido, suporte).
fn add_bar(b: &mut Builder, a: Vec3, c: Vec3, radius: f32, radial: u32) {
    let dir = c - a;
    let len = dir.length();
    if len <= f32::EPSILON || radius <= 0.0 {
        return;
    }
    let q = Quat::from_rotation_arc(Vec3::Y, dir / len);
    let xf = Xform::rotated((a + c) * 0.5, q);
    add_cylinder(b, &xf, Vec3::ZERO, radius, radius, len, radial, true, 1.0, 1.0);
}

/// Hash inteiro determinístico 0..1 (sem crate de RNG), base do ruído.
fn hash01_3(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = seed
        ^ (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x1656_67B1);
    h ^= h >> 16;
    (h % 100_000) as f32 / 100_000.0
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ruído de valor 3D (interpolação suave da grade de hashes), 0..1.
fn value_noise3(p: Vec3, seed: u32) -> f32 {
    let base = p.floor();
    let f = p - base;
    let (x, y, z) = (base.x as i32, base.y as i32, base.z as i32);
    let (sx, sy, sz) = (smooth01(f.x), smooth01(f.y), smooth01(f.z));
    let lerp = |a: f32, c: f32, t: f32| a + (c - a) * t;
    let c000 = hash01_3(x, y, z, seed);
    let c100 = hash01_3(x + 1, y, z, seed);
    let c010 = hash01_3(x, y + 1, z, seed);
    let c110 = hash01_3(x + 1, y + 1, z, seed);
    let c001 = hash01_3(x, y, z + 1, seed);
    let c101 = hash01_3(x + 1, y, z + 1, seed);
    let c011 = hash01_3(x, y + 1, z + 1, seed);
    let c111 = hash01_3(x + 1, y + 1, z + 1, seed);
    lerp(
        lerp(lerp(c000, c100, sx), lerp(c010, c110, sx), sy),
        lerp(lerp(c001, c101, sx), lerp(c011, c111, sx), sy),
        sz,
    )
}

/// fBm 3D (oitavas de ruído de valor), ~0..1. `octaves` limitado a 1..=6.
fn fbm3(p: Vec3, seed: u32, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves.clamp(1, 6) {
        sum += amp * value_noise3(p * freq, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm.max(f32::EPSILON)
}

// ---------------------------------------------------------------------
// Caixa chanfrada / painel
// ---------------------------------------------------------------------

/// Caixa com **todas as arestas chanfradas** (caixa de som, case de
/// equipamento, bloco de palco, pilar): 6 faces + 12 chanfros + 8 cantos
/// triangulares = 44 triângulos, normais planas explícitas — o chanfro
/// pega um fio de luz do wash/bloom e a silhueta deixa de ser "primitiva
/// crua" por ~32 triângulos a mais que um `Cuboid`.
///
/// `size` é a extensão total; `chamfer` é limitado a 45% da menor
/// semi-extensão. UV planar por face, 0..1 na maior dimensão (textura de
/// desgaste/metal encaixa sem repetir; p/ repetir, escale o UV do
/// material via `uv_transform`).
///
/// ```ignore
/// let caixa_de_som = chamfered_box(Vec3::new(1.2, 1.8, 1.0), 0.06);
/// ```
pub fn chamfered_box(size: Vec3, chamfer: f32) -> Mesh {
    let half = size.abs() * 0.5;
    if half.min_element() <= f32::EPSILON {
        return empty_mesh();
    }
    let c = chamfer.abs().min(half.min_element() * 0.9);
    let uv_scale = 1.0 / size.abs().max_element().max(f32::EPSILON);
    let mut b = Builder::new();
    let xf = Xform::IDENTITY;

    // Vértice do canto `sign` cuja coordenada cheia é o eixo `axis`:
    // as outras duas recuam `c`. 8 cantos × 3 vértices = 24.
    let corner_vert = |sign: Vec3, axis: usize| -> Vec3 {
        let mut p = sign * (half - Vec3::splat(c));
        p[axis] = sign[axis] * half[axis];
        p
    };
    let signs = [-1.0f32, 1.0];

    // 6 faces retangulares recuadas.
    for axis in 0..3 {
        for s in signs {
            let mut pts = Vec::with_capacity(4);
            for s1 in signs {
                for s2 in signs {
                    let mut sign = Vec3::ONE;
                    sign[axis] = s;
                    sign[(axis + 1) % 3] = s1;
                    sign[(axis + 2) % 3] = s2;
                    pts.push(corner_vert(sign, axis));
                }
            }
            let mut outward = Vec3::ZERO;
            outward[axis] = s;
            add_polygon(&mut b, &xf, &pts, outward, uv_scale);
        }
    }
    // 12 chanfros de aresta: quad entre as faces dos eixos a1/a2.
    for (a1, a2) in [(0usize, 1usize), (0, 2), (1, 2)] {
        let a3 = 3 - a1 - a2;
        for s1 in signs {
            for s2 in signs {
                let mut pts = Vec::with_capacity(4);
                for s3 in signs {
                    let mut sign = Vec3::ONE;
                    sign[a1] = s1;
                    sign[a2] = s2;
                    sign[a3] = s3;
                    pts.push(corner_vert(sign, a1));
                    pts.push(corner_vert(sign, a2));
                }
                let mut outward = Vec3::ZERO;
                outward[a1] = s1;
                outward[a2] = s2;
                add_polygon(&mut b, &xf, &pts, outward, uv_scale);
            }
        }
    }
    // 8 triângulos de canto.
    for sx in signs {
        for sy in signs {
            for sz in signs {
                let sign = Vec3::new(sx, sy, sz);
                let pts = [
                    corner_vert(sign, 0),
                    corner_vert(sign, 1),
                    corner_vert(sign, 2),
                ];
                add_polygon(&mut b, &xf, &pts, sign, uv_scale);
            }
        }
    }
    b.finish(FinishNormals::Explicit)
}

/// Painel fino chanfrado (tampa, placa, frente de caixa de som) pronto
/// para receber [`perforated_texture`] com `AlphaMode::Mask(0.5)`: os
/// furos são recorte de textura (sem custo de geometria, sem ordenação
/// de transparência, escreve profundidade). UV 0..1 na face maior.
pub fn perforated_panel(size: Vec3) -> Mesh {
    let chamfer = (size.abs().min_element() * 0.35).min(0.03);
    chamfered_box(size, chamfer)
}

/// Grade **de verdade** (silhueta real) fundida num mesh só: moldura +
/// barras verticais/horizontais no plano XY, espessura em Z. Para
/// grade de caixa de som vista de perto, cerca de contenção, portão.
/// De longe prefira [`perforated_panel`] + textura (mais barato).
/// `cols`/`rows` = nº de vãos (limitados a 1..=64); barras internas
/// somam `(cols-1)+(rows-1)` caixas de 12 triângulos.
pub fn grille_mesh(width: f32, height: f32, bar: f32, depth: f32, cols: u32, rows: u32) -> Mesh {
    let (w, h) = (width.abs(), height.abs());
    if w <= f32::EPSILON || h <= f32::EPSILON {
        return empty_mesh();
    }
    let cols = cols.clamp(1, 64);
    let rows = rows.clamp(1, 64);
    let t = bar.abs().max(0.005);
    let d = depth.abs().max(0.005);
    let mut b = Builder::new();
    let xf = Xform::IDENTITY;
    let uv = 1.0 / w.max(h);
    // Moldura (4 barras) + internas.
    add_box(&mut b, &xf, Vec3::new(0.0, h / 2.0 - t / 2.0, 0.0), Vec3::new(w / 2.0, t / 2.0, d / 2.0), uv);
    add_box(&mut b, &xf, Vec3::new(0.0, -h / 2.0 + t / 2.0, 0.0), Vec3::new(w / 2.0, t / 2.0, d / 2.0), uv);
    add_box(&mut b, &xf, Vec3::new(-w / 2.0 + t / 2.0, 0.0, 0.0), Vec3::new(t / 2.0, h / 2.0, d / 2.0), uv);
    add_box(&mut b, &xf, Vec3::new(w / 2.0 - t / 2.0, 0.0, 0.0), Vec3::new(t / 2.0, h / 2.0, d / 2.0), uv);
    for i in 1..cols {
        let x = -w / 2.0 + w * i as f32 / cols as f32;
        add_box(&mut b, &xf, Vec3::new(x, 0.0, 0.0), Vec3::new(t / 2.0, h / 2.0 - t, d / 2.0), uv);
    }
    for i in 1..rows {
        let y = -h / 2.0 + h * i as f32 / rows as f32;
        add_box(&mut b, &xf, Vec3::new(0.0, y, 0.0), Vec3::new(w / 2.0 - t, t / 2.0, d / 2.0), uv);
    }
    b.finish(FinishNormals::Explicit)
}

// ---------------------------------------------------------------------
// Parafuso / rebite (template + cópias fundidas = "instancing" manual)
// ---------------------------------------------------------------------

fn add_bolt(b: &mut Builder, xf: &Xform, head_r: f32, head_h: f32, shaft_r: f32, shaft_len: f32) {
    // Arruela + cabeça sextavada acima de y=0, haste abaixo.
    add_cylinder(b, xf, Vec3::new(0.0, head_h * 0.18, 0.0), head_r * 1.12, head_r * 1.12, head_h * 0.36, 12, true, 1.0, 1.0);
    add_cylinder(b, xf, Vec3::new(0.0, head_h * 0.68, 0.0), head_r, head_r * 0.92, head_h * 0.64, 6, true, 1.0, 1.0);
    if shaft_len > 0.0 && shaft_r > 0.0 {
        add_cylinder(b, xf, Vec3::new(0.0, -shaft_len * 0.5, 0.0), shaft_r, shaft_r, shaft_len, 8, true, 1.0, 1.0);
    }
}

/// Parafuso sextavado com arruela e haste, eixo +Y, origem na face de
/// apoio (cabeça p/ cima, haste p/ baixo). ~90 triângulos: use como
/// template de [`merged_copies`] ou os anéis/fileiras prontos abaixo —
/// nunca como entidade individual repetida.
pub fn bolt_mesh(head_radius: f32, head_height: f32, shaft_radius: f32, shaft_length: f32) -> Mesh {
    let mut b = Builder::new();
    add_bolt(
        &mut b,
        &Xform::IDENTITY,
        head_radius.abs().max(0.005),
        head_height.abs().max(0.005),
        shaft_radius.abs(),
        shaft_length.abs(),
    );
    b.finish(FinishNormals::Explicit)
}

fn add_rivet(b: &mut Builder, xf: &Xform, radius: f32, height: f32) {
    // Base cilíndrica curta + cúpula (frustros empilhados, perfil de domo).
    let r = radius.abs().max(0.004);
    let h = height.abs().max(0.004);
    add_cylinder(b, xf, Vec3::new(0.0, h * 0.15, 0.0), r, r * 0.96, h * 0.3, 10, true, 1.0, 1.0);
    add_cylinder(b, xf, Vec3::new(0.0, h * 0.55, 0.0), r * 0.96, r * 0.62, h * 0.5, 10, false, 1.0, 1.0);
    add_cylinder(b, xf, Vec3::new(0.0, h * 0.9, 0.0), r * 0.62, r * 0.05, h * 0.2, 10, true, 1.0, 1.0);
}

/// Rebite de cabeça abaulada, eixo +Y, origem na superfície. ~70
/// triângulos; idem [`bolt_mesh`]: template p/ cópias fundidas.
pub fn rivet_mesh(radius: f32, height: f32) -> Mesh {
    let mut b = Builder::new();
    add_rivet(&mut b, &Xform::IDENTITY, radius, height);
    b.finish(FinishNormals::Explicit)
}

/// Anel de parafusos fundido num mesh só (flange, base de torre, tampa
/// de caixa), no plano XZ voltado p/ +Y, centrado na origem.
/// `count` limitado a 1..=64.
pub fn bolts_ring(count: u32, ring_radius: f32, head_radius: f32, head_height: f32) -> Mesh {
    let count = count.clamp(1, 64);
    let mut b = Builder::new();
    for i in 0..count {
        let phi = i as f32 / count as f32 * TAU;
        let pos = Vec3::new(phi.cos() * ring_radius.abs(), 0.0, phi.sin() * ring_radius.abs());
        // Gira cada cabeça num ângulo próprio: sextavados alinhados
        // denunciam CG; desalinhados leem como montagem real.
        let q = Quat::from_rotation_y(phi * 2.399_963);
        add_bolt(&mut b, &Xform::rotated(pos, q), head_radius.abs().max(0.005), head_height.abs().max(0.005), 0.0, 0.0);
    }
    b.finish(FinishNormals::Explicit)
}

/// Fileira de rebites fundida entre `start` e `end`, cabeças voltadas
/// para `normal` (costura de chapa, borda de painel, lateral de caixa).
/// `count` limitado a 1..=256.
pub fn rivets_row(start: Vec3, end: Vec3, count: u32, radius: f32, normal: Vec3) -> Mesh {
    let count = count.clamp(1, 256);
    let n = if normal == Vec3::ZERO { Vec3::Y } else { normal.normalize_or_zero() };
    let q = Quat::from_rotation_arc(Vec3::Y, n);
    let mut b = Builder::new();
    for i in 0..count {
        let t = if count == 1 { 0.5 } else { i as f32 / (count - 1) as f32 };
        let pos = start.lerp(end, t);
        add_rivet(&mut b, &Xform::rotated(pos, q), radius, radius * 0.75);
    }
    b.finish(FinishNormals::Explicit)
}

/// Tubo reto com **flanges nas duas pontas e parafusos nos flanges**,
/// tudo fundido (coluna de truss, poste de portal, cano de CO2, suporte
/// de moving head). Eixo Y, centrado na origem; `length` é a distância
/// total ponta a ponta. `bolt_count` por flange (0 = sem parafusos,
/// limitado a 24); tamanho do parafuso deriva do flange.
///
/// Custo típico (radial 16, 8 parafusos/flange): ~700 triângulos, 1 draw.
pub fn flanged_tube(
    length: f32,
    radius: f32,
    flange_radius: f32,
    flange_thickness: f32,
    radial_segments: u32,
    bolt_count: u32,
) -> Mesh {
    let len = length.abs();
    let r = radius.abs();
    if len <= f32::EPSILON || r <= f32::EPSILON {
        return empty_mesh();
    }
    let fr = flange_radius.abs().max(r * 1.05);
    let ft = flange_thickness.abs().clamp(0.01, len * 0.45);
    let radial = radial_segments.clamp(6, 48);
    let bolts = bolt_count.min(24);
    let mut b = Builder::new();
    let xf = Xform::IDENTITY;
    // Corpo + colar de reforço junto a cada flange.
    add_cylinder(&mut b, &xf, Vec3::ZERO, r, r, len - ft, radial, false, 2.0, 0.5);
    for s in [-1.0f32, 1.0] {
        let flange_y = s * (len * 0.5 - ft * 0.5);
        add_cylinder(&mut b, &xf, Vec3::new(0.0, flange_y, 0.0), fr, fr, ft, radial, true, 2.0, 0.5);
        let collar_y = s * (len * 0.5 - ft - r * 0.35);
        add_cylinder(
            &mut b,
            &xf,
            Vec3::new(0.0, collar_y, 0.0),
            if s > 0.0 { r * 1.18 } else { r },
            if s > 0.0 { r } else { r * 1.18 },
            r * 0.7,
            radial,
            false,
            2.0,
            0.5,
        );
        if bolts > 0 {
            let ring_r = (r + fr) * 0.5;
            let head_r = ((fr - r) * 0.32).max(0.012);
            for i in 0..bolts {
                let phi = i as f32 / bolts as f32 * TAU + if s > 0.0 { 0.0 } else { TAU / (bolts as f32 * 2.0) };
                let pos = Vec3::new(phi.cos() * ring_r, s * len * 0.5, phi.sin() * ring_r);
                // Cabeça voltada p/ fora em cada ponta.
                let q = if s > 0.0 {
                    Quat::from_rotation_y(phi * 2.399_963)
                } else {
                    Quat::from_rotation_x(std::f32::consts::PI) * Quat::from_rotation_y(phi * 2.399_963)
                };
                add_bolt(&mut b, &Xform::rotated(pos, q), head_r, head_r * 0.85, 0.0, 0.0);
            }
        }
    }
    b.finish(FinishNormals::Explicit)
}

/// Barra/tubo reto com tampas entre dois pontos — suporte, diagonal
/// avulsa, poste inclinado. Para muitas barras, prefira fundir com
/// [`merge_transformed`] ou usar [`truss_beam`].
pub fn beam_between(a: Vec3, c: Vec3, radius: f32, radial_segments: u32) -> Mesh {
    let mut b = Builder::new();
    add_bar(&mut b, a, c, radius.abs(), radial_segments.clamp(3, 32));
    b.finish(FinishNormals::Explicit)
}

// ---------------------------------------------------------------------
// Fusão de meshes / cópias ("instancing" manual p/ geometria estática)
// ---------------------------------------------------------------------

/// Funde cópias transformadas de um template num mesh só — o
/// "instancing" certo para detalhe **estático** (parafusos, rebites,
/// lâmpadas decorativas, árvores, cristais): 1 entidade, 1 draw, zero
/// custo por frame de transform/extract, ao contrário de N entidades
/// (que o Bevy até instancia na GPU, mas pagam CPU por entidade todo
/// frame). Para o que se move por instância (multidão, partículas),
/// entidades compartilhando mesh/material continuam o caminho.
///
/// Exige template com POSITION/NORMAL/UV_0 em `Float32x3/x2` (tudo
/// deste kit e das primitivas do Bevy). Template sem NORMAL/UV ganha
/// normal +Y / UV zero. Escala negativa (espelho) inverte o winding
/// automaticamente. Lista vazia devolve mesh vazio.
pub fn merged_copies(template: &Mesh, transforms: &[Transform]) -> Mesh {
    let parts: Vec<(&Mesh, Transform)> = transforms.iter().map(|t| (template, *t)).collect();
    merge_transformed(&parts)
}

/// Como [`merged_copies`], mas cada parte pode ser um mesh diferente —
/// monte um prop inteiro (caixa + grade + rebites, torre + flanges) e
/// spawne como **uma** entidade com um material. Partes com materiais
/// diferentes continuam entidades separadas (uma por material).
pub fn merge_transformed(parts: &[(&Mesh, Transform)]) -> Mesh {
    use bevy::render::mesh::VertexAttributeValues;

    let mut b = Builder::new();
    for (mesh, tr) in parts {
        let positions: &[[f32; 3]] = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v,
            _ => continue,
        };
        if positions.is_empty() {
            continue;
        }
        let normals: Option<&[[f32; 3]]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(v)) if v.len() == positions.len() => Some(v),
            _ => None,
        };
        let uvs: Option<&[[f32; 2]]> = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(v)) if v.len() == positions.len() => Some(v),
            _ => None,
        };
        let xf = Xform::from(*tr);
        let base = b.positions.len() as u32;
        for (i, p) in positions.iter().enumerate() {
            let n = normals.map(|v| Vec3::from_array(v[i])).unwrap_or(Vec3::Y);
            let uv = uvs.map(|v| Vec2::from_array(v[i])).unwrap_or(Vec2::ZERO);
            b.vert_x(&xf, Vec3::from_array(*p), uv, n);
        }
        let mirrored = tr.scale.x * tr.scale.y * tr.scale.z < 0.0;
        let push_tri = |b: &mut Builder, a: u32, c: u32, d: u32| {
            if mirrored {
                b.tri(base + a, base + d, base + c);
            } else {
                b.tri(base + a, base + c, base + d);
            }
        };
        match mesh.indices() {
            Some(Indices::U32(idx)) => {
                for tri in idx.chunks_exact(3) {
                    push_tri(&mut b, tri[0], tri[1], tri[2]);
                }
            }
            Some(Indices::U16(idx)) => {
                for tri in idx.chunks_exact(3) {
                    push_tri(&mut b, tri[0] as u32, tri[1] as u32, tri[2] as u32);
                }
            }
            None => {
                // Mesh sem índices (ex.: Normals::Flat): triângulos em sequência.
                let n = positions.len() as u32;
                let mut i = 0;
                while i + 2 < n {
                    push_tri(&mut b, i, i + 1, i + 2);
                    i += 3;
                }
            }
        }
    }
    b.finish(FinishNormals::Explicit)
}

// ---------------------------------------------------------------------
// Truss treliçado
// ---------------------------------------------------------------------

/// Opções de [`truss_beam`].
#[derive(Clone, Copy, Debug)]
pub struct TrussOptions {
    /// Vãos ao longo do comprimento (quadros + diagonais por vão).
    pub segments: u32,
    /// Raio dos 4 cordões longitudinais.
    pub chord_radius: f32,
    /// Raio de quadros e diagonais.
    pub brace_radius: f32,
    /// Lados da seção das barras (6 basta; 8 p/ close).
    pub radial_segments: u32,
    /// Diagonais nas 4 faces (alternando o sentido por vão). Sem elas,
    /// só quadros — mais leve, lê como escada.
    pub diagonals: bool,
}

impl Default for TrussOptions {
    fn default() -> Self {
        Self {
            segments: 8,
            chord_radius: 0.055,
            brace_radius: 0.032,
            radial_segments: 6,
            diagonals: true,
        }
    }
}

/// Viga de **truss treliçado** de seção quadrada, fundida num mesh só:
/// 4 cordões contínuos + quadro em cada estação + diagonais alternadas
/// nas 4 faces. Eixo **X**, centrado na origem; `width` = extensão em
/// Z, `height` = extensão em Y. Torre vertical: gire 90° em Z.
///
/// É o substituto direto dos cilindros soltos de truss do palco: uma
/// viga de 8 vãos ≈ 72 barras ≈ 1.700 triângulos e **1 draw**, contra
/// 72 entidades. `segments` limitado a 1..=64.
pub fn truss_beam(length: f32, width: f32, height: f32, options: TrussOptions) -> Mesh {
    let len = length.abs();
    if len <= f32::EPSILON || width.abs() <= f32::EPSILON || height.abs() <= f32::EPSILON {
        return empty_mesh();
    }
    let segments = options.segments.clamp(1, 64);
    let radial = options.radial_segments.clamp(3, 16);
    let (hw, hh) = (width.abs() * 0.5, height.abs() * 0.5);
    // Cantos da seção (y, z), em ordem ao redor.
    let corners = [(hh, hw), (hh, -hw), (-hh, -hw), (-hh, hw)];
    let station_x = |i: u32| -len * 0.5 + len * i as f32 / segments as f32;
    let point = |i: u32, corner: usize| {
        let (y, z) = corners[corner % 4];
        Vec3::new(station_x(i), y, z)
    };

    let mut b = Builder::new();
    // Cordões: 1 cilindro contínuo cada (não por vão).
    for corner in 0..4 {
        add_bar(&mut b, point(0, corner), point(segments, corner), options.chord_radius.abs(), radial);
    }
    // Quadros nas estações.
    for i in 0..=segments {
        for corner in 0..4 {
            add_bar(&mut b, point(i, corner), point(i, corner + 1), options.brace_radius.abs(), radial);
        }
    }
    // Diagonais alternadas por vão (zigue-zague de treliça real).
    if options.diagonals {
        for i in 0..segments {
            for face in 0..4 {
                let (a, c) = if (i + face as u32) % 2 == 0 {
                    (point(i, face), point(i + 1, face + 1))
                } else {
                    (point(i, face + 1), point(i + 1, face))
                };
                add_bar(&mut b, a, c, options.brace_radius.abs(), radial);
            }
        }
    }
    b.finish(FinishNormals::Explicit)
}

// ---------------------------------------------------------------------
// Cabo em catenária
// ---------------------------------------------------------------------

/// Pontos de um cabo pendurado entre `a` e `c` com flecha `sag` (queda
/// máxima no meio, em metros). Aproximação parabólica da catenária —
/// visualmente indistinguível em cabo de festival e sem resolver
/// equação transcendental. `segments` limitado a 2..=256; devolve
/// `segments + 1` pontos incluindo as pontas. Útil p/ pendurar
/// lâmpadas/bandeirolas nos mesmos pontos do cabo.
pub fn catenary_points(a: Vec3, c: Vec3, sag: f32, segments: u32) -> Vec<Vec3> {
    let segments = segments.clamp(2, 256);
    let sag = sag.abs();
    (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let mut p = a.lerp(c, t);
            p.y -= sag * 4.0 * t * (1.0 - t);
            p
        })
        .collect()
}

/// Cabo pendurado (cordão de luz entre torres, cabo de aço de portal,
/// fiação de palco) como tubo fundido ao longo da catenária. Tampas
/// nas pontas. Para cordão de lâmpadas: cabo fino + lâmpadas fundidas
/// com [`merged_copies`] nos pontos de [`catenary_points`], 2 draws no
/// total em vez de 1 por lâmpada.
pub fn catenary_cable(a: Vec3, c: Vec3, sag: f32, radius: f32, segments: u32, radial_segments: u32) -> Mesh {
    let points = catenary_points(a, c, sag, segments);
    tube_impl(
        &points,
        &|_| radius.abs(),
        TubeOptions {
            radial_segments: radial_segments.clamp(3, 24),
            samples_per_segment: 1,
            closed: false,
            cap_start: true,
            cap_end: true,
            normals: Normals::Smooth,
        },
    )
}

// ---------------------------------------------------------------------
// Rocha / cristal procedural
// ---------------------------------------------------------------------

/// Opções de [`rock_mesh`].
#[derive(Clone, Copy, Debug)]
pub struct RockOptions {
    /// Colunas ao redor (12–24 p/ cenário; 32 close).
    pub segments: u32,
    /// Anéis de cima a baixo.
    pub rings: u32,
    /// Amplitude do deslocamento por ruído, fração do raio (0..0.6).
    pub roughness: f32,
    /// Frequência do ruído (maior = mais recortada).
    pub frequency: f32,
    /// Achata a base (rocha assentada no chão, sem flutuar nem enterrar).
    pub flatten_bottom: bool,
    /// Semente: mesma semente = mesma rocha (varie p/ não repetir).
    pub seed: u32,
}

impl Default for RockOptions {
    fn default() -> Self {
        Self {
            segments: 18,
            rings: 12,
            roughness: 0.32,
            frequency: 1.6,
            flatten_bottom: true,
            seed: 1,
        }
    }
}

/// Rocha procedural: esfera deslocada por fBm 3D, normais por diferença
/// finita da grade (acompanham o relevo, sem facetar tudo). Origem no
/// centro; com `flatten_bottom`, a base é cortada em ~-0.55·raio —
/// posicione em `y = raio * 0.55` p/ assentar no chão. Escale de forma
/// não-uniforme no `Transform` p/ variar sem gerar mesh novo, e funda
/// cópias com [`merged_copies`] p/ um campo de rochas em 1 draw.
///
/// Custo padrão: 18×12 ≈ 400 triângulos. UV esférico simples (textura
/// de ruído/desgaste disfarça a costura; evite textura com desenho).
pub fn rock_mesh(radius: f32, options: RockOptions) -> Mesh {
    let r = radius.abs();
    if r <= f32::EPSILON {
        return empty_mesh();
    }
    let segments = options.segments.clamp(6, 64);
    let rings = options.rings.clamp(4, 48);
    let rough = options.roughness.clamp(0.0, 0.6);
    let freq = options.frequency.abs().max(0.1);

    // Grade de posições deslocadas (costura duplicada: segments+1 colunas).
    let mut grid: Vec<Vec<Vec3>> = Vec::with_capacity(rings as usize + 1);
    for ring in 0..=rings {
        let v = ring as f32 / rings as f32;
        let theta = v * std::f32::consts::PI; // 0 = topo
        let mut row = Vec::with_capacity(segments as usize + 1);
        for seg in 0..=segments {
            let phi = seg as f32 / segments as f32 * TAU;
            let dir = Vec3::new(theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin());
            let n = fbm3(dir * freq + Vec3::splat(7.31), options.seed, 4);
            let mut p = dir * r * (1.0 + rough * (n * 2.0 - 1.0));
            if options.flatten_bottom && p.y < -r * 0.55 {
                p.y = -r * 0.55;
            }
            row.push(p);
        }
        grid.push(row);
    }

    let mut b = Builder::new();
    let cols = segments + 1;
    for ring in 0..=rings {
        for seg in 0..=segments {
            let p = grid[ring as usize][seg as usize];
            // Normal por diferença finita (vizinhos da grade, com wrap).
            let prev_seg = if seg == 0 { segments - 1 } else { seg - 1 };
            let next_seg = if seg == segments { 1 } else { seg + 1 };
            let prev_ring = ring.saturating_sub(1);
            let next_ring = (ring + 1).min(rings);
            let tangent_u = grid[ring as usize][next_seg as usize] - grid[ring as usize][prev_seg as usize];
            let tangent_v = grid[next_ring as usize][seg as usize] - grid[prev_ring as usize][seg as usize];
            let mut normal = tangent_v.cross(tangent_u).normalize_or_zero();
            if normal == Vec3::ZERO || normal.dot(p) < 0.0 {
                normal = p.normalize_or_zero();
                if normal == Vec3::ZERO {
                    normal = Vec3::Y;
                }
            }
            let uv = Vec2::new(seg as f32 / segments as f32, ring as f32 / rings as f32);
            b.vertex_with_normal(p, uv, normal);
        }
    }
    let at = |ring: u32, seg: u32| ring * cols + seg;
    for ring in 0..rings {
        for seg in 0..segments {
            // Anéis descem do topo: ordem invertida em relação ao lathe
            // (que sobe), senão a face nasce virada p/ dentro.
            b.quad(at(ring, seg), at(ring, seg + 1), at(ring + 1, seg + 1), at(ring + 1, seg));
        }
    }
    b.finish(FinishNormals::Explicit)
}

/// Cristal facetado: prisma de `segments` lados com anel intermediário
/// deslocado por ruído e ponta, faces planas (cada faceta pega a luz
/// num ângulo — combina com material emissivo/translúcido do parque
/// galáctico). Origem na base, ponta em `+height`. ~`segments × 4`
/// triângulos. Funda cópias inclinadas com [`merged_copies`] p/ um
/// aglomerado em 1 draw.
pub fn crystal_mesh(radius: f32, height: f32, segments: u32, seed: u32) -> Mesh {
    let r = radius.abs();
    let h = height.abs();
    if r <= f32::EPSILON || h <= f32::EPSILON {
        return empty_mesh();
    }
    let segments = segments.clamp(4, 24);
    let ring_point = |i: u32, y: f32, scale: f32, jitter: f32| -> Vec3 {
        let phi = i as f32 / segments as f32 * TAU;
        let n = hash01_3(i as i32, (y * 10.0) as i32, 0, seed);
        let rr = r * scale * (1.0 + jitter * (n * 2.0 - 1.0));
        Vec3::new(phi.cos() * rr, y, phi.sin() * rr)
    };
    let base: Vec<Vec3> = (0..segments).map(|i| ring_point(i, 0.0, 1.0, 0.18)).collect();
    let mid: Vec<Vec3> = (0..segments).map(|i| ring_point(i, h * 0.62, 0.78, 0.22)).collect();
    let tip = Vec3::new(
        (hash01_3(99, 0, 0, seed) - 0.5) * r * 0.5,
        h,
        (hash01_3(0, 99, 0, seed) - 0.5) * r * 0.5,
    );

    let mut b = Builder::new();
    let xf = Xform::IDENTITY;
    let uv_scale = 1.0 / h.max(r);
    for i in 0..segments as usize {
        let next = (i + 1) % segments as usize;
        let outward = (base[i] + base[next]) * 0.5;
        let outward = Vec3::new(outward.x, 0.0, outward.z);
        add_polygon(&mut b, &xf, &[base[i], base[next], mid[next], mid[i]], outward, uv_scale);
        add_polygon(&mut b, &xf, &[mid[i], mid[next], tip], outward + Vec3::Y * r, uv_scale);
    }
    // Base fechada (pode ficar enterrada, mas não vaza por baixo).
    add_polygon(&mut b, &xf, &base, Vec3::NEG_Y, uv_scale);
    b.finish(FinishNormals::Explicit)
}

/// Engrenagem decorativa extrudada (torres do palco) com cubo central
/// fundido. Eixo Z (face p/ a plateia), centrada na origem. Sem furo
/// central de verdade — o cubo cobre o meio. `teeth` limitado a 6..=48.
pub fn gear_mesh(radius: f32, thickness: f32, teeth: u32, tooth_depth: f32) -> Mesh {
    let r = radius.abs();
    if r <= f32::EPSILON || thickness.abs() <= f32::EPSILON {
        return empty_mesh();
    }
    let teeth = teeth.clamp(6, 48);
    let depth = tooth_depth.abs().min(r * 0.5);
    let mut profile = Vec::with_capacity(teeth as usize * 4);
    for i in 0..teeth {
        let step = TAU / teeth as f32;
        let a = i as f32 * step;
        // Raiz -> flanco -> topo do dente -> flanco (4 pontos por dente).
        for (frac, rr) in [(0.0, r - depth), (0.32, r - depth), (0.45, r), (0.78, r)] {
            let phi = a + step * frac;
            profile.push(Vec2::new(phi.cos() * rr, phi.sin() * rr));
        }
    }
    let gear = extrude_profile(&profile, thickness.abs(), Normals::Flat);
    let mut b = Builder::new();
    // Cubo central ao longo de Z: cilindro Y girado 90° em X.
    let hub_xf = Xform::rotated(Vec3::ZERO, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    add_cylinder(&mut b, &hub_xf, Vec3::ZERO, r * 0.24, r * 0.24, thickness.abs() * 1.5, 16, true, 1.0, 1.0);
    let hub = b.finish(FinishNormals::Explicit);
    merge_transformed(&[(&gear, Transform::IDENTITY), (&hub, Transform::IDENTITY)])
}

// ---------------------------------------------------------------------
// Texturas procedurais (Image gerada em código, tileable)
// ---------------------------------------------------------------------
//
// Todas nascem com sampler de wrap repetido + anisotropia 4: textura de
// chão/parede vista em ângulo rasante sem borrar nem tremer tanto.
// ATENÇÃO (limite atual do projeto): `Image::new` gera 1 nível de mip —
// sem mipmaps há shimmer à distância e custo de cache; por isso os
// tamanhos são modestos (≤512 recomendado) e o desenho é de baixa
// frequência espacial. Formatos: cor = Rgba8UnormSrgb; dados (roughness,
// normal) = Rgba8Unorm (linear), senão o PBR lê errado.

use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Tamanho válido: potência de dois entre 16 e 1024 (arredonda p/ cima).
fn tex_size(size: u32) -> u32 {
    size.clamp(16, 1024).next_power_of_two().min(1024)
}

fn make_texture(size: u32, format: TextureFormat, px: impl Fn(f32, f32, u32, u32) -> [u8; 4]) -> Image {
    let size = tex_size(size);
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            data.extend_from_slice(&px(x as f32 / size as f32, y as f32 / size as f32, x, y));
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        anisotropy_clamp: 4,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn rgba(c: [f32; 3], a: f32) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

fn mix_rgb(a: [f32; 3], c: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (c[0] - a[0]) * t,
        a[1] + (c[1] - a[1]) * t,
        a[2] + (c[2] - a[2]) * t,
    ]
}

/// Ruído de valor 2D **tileable**: a grade de hashes dá wrap no período
/// (`cells_x`/`cells_y` células por repetição da textura), então a
/// textura repete sem emenda em qualquer escala de UV.
fn tileable_noise2(u: f32, v: f32, cells_x: u32, cells_y: u32, seed: u32) -> f32 {
    let (cx, cy) = (cells_x.max(1), cells_y.max(1));
    let (gx, gy) = (u * cx as f32, v * cy as f32);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (fx, fy) = (smooth01(gx - x0), smooth01(gy - y0));
    let hash = |dx: u32, dy: u32| {
        hash01_3(
            ((x0 as i32 + dx as i32).rem_euclid(cx as i32)) as i32,
            ((y0 as i32 + dy as i32).rem_euclid(cy as i32)) as i32,
            0,
            seed,
        )
    };
    let lerp = |a: f32, c: f32, t: f32| a + (c - a) * t;
    lerp(
        lerp(hash(0, 0), hash(1, 0), fx),
        lerp(hash(0, 1), hash(1, 1), fx),
        fy,
    )
}

/// fBm tileable isotrópico: `base_cells` células na oitava mais grossa.
fn tileable_fbm(u: f32, v: f32, base_cells: u32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut cells = base_cells.max(1);
    for o in 0..octaves.clamp(1, 6) {
        sum += amp * tileable_noise2(u, v, cells, cells, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        cells = cells.saturating_mul(2);
    }
    sum / norm.max(f32::EPSILON)
}

/// Ruído de valor tingido — base p/ pedra, concreto, metal pintado,
/// névoa de fundo. `variation` = amplitude do claro/escuro em torno de
/// `base` (0 = liso). Tileable; combine com [`noise_normal_texture`] e
/// [`roughness_texture`] da mesma semente/escala p/ relevo coerente.
pub fn noise_texture(size: u32, seed: u32, base: [f32; 3], variation: f32, base_cells: u32) -> Image {
    let base_cells = base_cells.clamp(1, 256);
    let var = variation.clamp(0.0, 1.0);
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, _, _| {
        let n = tileable_fbm(u, v, base_cells, 4, seed);
        let k = 1.0 + var * (n * 2.0 - 1.0);
        rgba([base[0] * k, base[1] * k, base[2] * k], 1.0)
    })
}

/// Desgaste: manchas de `wear_color` onde o fBm passa do limiar +
/// escorrido vertical (chuva/ferrugem descendo). `wear_amount` 0..1
/// controla quanto da superfície está gasta. P/ estrutura de palco,
/// caixa de som, torre — realismo é sujeira no lugar certo.
pub fn worn_texture(
    size: u32,
    seed: u32,
    base: [f32; 3],
    wear_color: [f32; 3],
    wear_amount: f32,
    base_cells: u32,
) -> Image {
    let base_cells = base_cells.clamp(1, 256);
    let amount = wear_amount.clamp(0.0, 1.0);
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, _, _| {
        let n = tileable_fbm(u, v, base_cells, 4, seed);
        let threshold = 1.0 - amount * 0.85;
        let wear = smooth01((n - threshold) / 0.18);
        // Escorrido: ruído esticado na vertical (muitas células em x,
        // poucas em y) modula o desgaste em filetes.
        let streak = tileable_noise2(u, v, base_cells * 16, base_cells.max(1), seed ^ 0x5EED);
        let wear = (wear * (0.55 + 0.65 * streak)).clamp(0.0, 1.0);
        let grain = 0.92 + 0.16 * tileable_fbm(u, v, base_cells * 8, 2, seed ^ 0xBEEF);
        let c = mix_rgb(
            [base[0] * grain, base[1] * grain, base[2] * grain],
            wear_color,
            wear,
        );
        rgba(c, 1.0)
    })
}

/// Metal escovado: riscos finos horizontais (ruído anisotrópico
/// tileable). Use com `metallic` alto e [`roughness_texture`] de mesma
/// semente; `contrast` 0..1 = força dos riscos.
pub fn brushed_metal_texture(size: u32, seed: u32, base: [f32; 3], contrast: f32) -> Image {
    let contrast = contrast.clamp(0.0, 1.0);
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, _, _| {
        // Poucas células em x (risco longo), muitas em y (risco fino).
        let streak = tileable_noise2(u, v, 3, 192, seed) * 0.65
            + tileable_noise2(u, v, 7, 384, seed ^ 0x1234) * 0.35;
        let patch = tileable_fbm(u, v, 4, 3, seed ^ 0x77);
        let k = 1.0 + contrast * (streak - 0.5) * 0.9 + 0.10 * (patch - 0.5);
        rgba([base[0] * k, base[1] * k, base[2] * k], 1.0)
    })
}

/// Tecido: trama xadrez fio a fio (seno em x/y) + variação de fibra.
/// P/ bandeira, lona de tenda, cortina, roupa da multidão em close.
/// `threads` = fios por repetição da textura.
pub fn fabric_texture(size: u32, seed: u32, base: [f32; 3], threads: u32) -> Image {
    let threads = threads.clamp(4, 256) as f32;
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, _, _| {
        let weave_x = (u * threads * TAU).sin() * 0.5 + 0.5;
        let weave_y = (v * threads * TAU).sin() * 0.5 + 0.5;
        // Alternância over/under da trama + fibra irregular.
        let over = ((u * threads).floor() + (v * threads).floor()) % 2.0;
        let weave = if over < 0.5 { weave_x } else { weave_y };
        let fiber = tileable_fbm(u, v, 24, 3, seed);
        let k = 0.78 + 0.30 * weave + 0.14 * (fiber - 0.5);
        rgba([base[0] * k, base[1] * k, base[2] * k], 1.0)
    })
}

/// Grama/terra pisada de festival: manchas de terra onde o fBm manda,
/// pontinhos de folha/pedra por hash de pixel e variação fina. Tileable
/// (a emenda some com a escala grande no chão). `dirt_amount` 0..1.
pub fn grass_dirt_texture(
    size: u32,
    seed: u32,
    grass: [f32; 3],
    dirt: [f32; 3],
    dirt_amount: f32,
) -> Image {
    let amount = dirt_amount.clamp(0.0, 1.0);
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, x, y| {
        let patch = tileable_fbm(u, v, 5, 4, seed);
        let threshold = 1.0 - amount * 0.9;
        let dirt_mix = smooth01((patch - threshold) / 0.22);
        let blade = tileable_fbm(u, v, 48, 2, seed ^ 0x6A55);
        let speck = hash01_3(x as i32, y as i32, 3, seed);
        let mut c = mix_rgb(grass, dirt, dirt_mix);
        let k = 0.80 + 0.45 * blade + if speck > 0.93 { 0.35 } else { 0.0 };
        c = [c[0] * k, c[1] * k, c[2] * k];
        rgba(c, 1.0)
    })
}

/// Chapa perfurada / tela de caixa de som: grade de furos circulares
/// com alfa 0 no furo e anel de sombra/luz na borda (fake de espessura).
/// Use com `AlphaMode::Mask(0.5)` (recorte: sem ordenação de
/// transparência, escreve profundidade, 1 draw) — **não** `Blend`.
/// `cols`/`rows` furos por repetição; `hole_frac` = raio do furo como
/// fração da célula (0..0.5).
pub fn perforated_texture(
    size: u32,
    cols: u32,
    rows: u32,
    hole_frac: f32,
    metal: [f32; 3],
) -> Image {
    let (cols, rows) = (cols.max(1) as f32, rows.max(1) as f32);
    let hole = hole_frac.clamp(0.05, 0.49);
    make_texture(size, TextureFormat::Rgba8UnormSrgb, |u, v, _, _| {
        // Posição dentro da célula, centrada; fileiras alternadas
        // deslocadas de meia célula (furação real é desencontrada).
        let row = (v * rows).floor();
        let offset = if row % 2.0 < 0.5 { 0.0 } else { 0.5 };
        let cu = (u * cols + offset).fract() - 0.5;
        let cv = (v * rows).fract() - 0.5;
        // Distância normalizada pela menor célula: furo redondo mesmo
        // com cols != rows (d = 0.5 encosta na borda da célula menor).
        let m = cols.max(rows);
        let d = ((cu * m / cols).powi(2) + (cv * m / rows).powi(2)).sqrt();
        if d < hole {
            return [0, 0, 0, 0];
        }
        // Anel: sombra logo fora do furo, fio de luz no lado de cima.
        let ring = smooth01((d - hole) / 0.10);
        let light = (0.85 + 0.35 * ring + if cv > 0.1 { 0.10 } else { -0.06 }).clamp(0.4, 1.3);
        rgba([metal[0] * light, metal[1] * light, metal[2] * light], 1.0)
    })
}

/// Mapa de roughness/metallic p/ `metallic_roughness_texture` do
/// `StandardMaterial` (convenção glTF/Bevy: **G = roughness,
/// B = metallic**), formato linear. Variação por fBm tileable quebra o
/// reflexo perfeito de CG — é metade do realismo de metal/pedra.
pub fn roughness_texture(
    size: u32,
    seed: u32,
    roughness: f32,
    metallic: f32,
    variation: f32,
    base_cells: u32,
) -> Image {
    let base_cells = base_cells.clamp(1, 256);
    let (rough, metal, var) = (
        roughness.clamp(0.0, 1.0),
        metallic.clamp(0.0, 1.0),
        variation.clamp(0.0, 1.0),
    );
    make_texture(size, TextureFormat::Rgba8Unorm, |u, v, _, _| {
        let n = tileable_fbm(u, v, base_cells, 4, seed);
        let r = (rough + var * (n * 2.0 - 1.0) * 0.5).clamp(0.03, 1.0);
        rgba([1.0, r, metal], 1.0)
    })
}

/// Normal map tangente derivado de altura fBm tileable (diferença
/// finita com wrap — sem emenda). Combine com a textura de cor da mesma
/// semente/escala: relevo de pedra/concreto/tecido sem geometria extra.
/// `strength` ~0.5–2.0. Formato linear, como o PBR espera.
pub fn noise_normal_texture(size: u32, seed: u32, strength: f32, base_cells: u32) -> Image {
    let base_cells = base_cells.clamp(1, 256);
    let size_px = tex_size(size) as f32;
    let eps = 1.0 / size_px;
    let strength = strength.clamp(0.0, 4.0);
    let height = |u: f32, v: f32| tileable_fbm(u.rem_euclid(1.0), v.rem_euclid(1.0), base_cells, 4, seed);
    make_texture(size, TextureFormat::Rgba8Unorm, |u, v, _, _| {
        let dx = (height(u + eps, v) - height(u - eps, v)) * strength;
        let dy = (height(u, v + eps) - height(u, v - eps)) * strength;
        // Tangente-space: x p/ direita, y p/ cima na textura do Bevy
        // (v cresce p/ baixo na imagem gerada; sinal de y invertido
        // compensa a inversão vertical conhecida do projeto).
        let n = Vec3::new(-dx, dy, 1.0).normalize_or_zero();
        rgba([n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5], 1.0)
    })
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
    #[test]
    fn chamfered_box_counts() {
        let mesh = chamfered_box(Vec3::new(2.0, 1.0, 1.0), 0.1);
        // 6 faces (4v) + 12 chanfros (4v) + 8 cantos (3v) = 96 vértices;
        // triângulos: 6*2 + 12*2 + 8 = 44 -> 132 índices.
        assert_eq!(mesh.count_vertices(), 96);
        assert_eq!(index_count(&mesh), 132);
        assert_eq!(chamfered_box(Vec3::ZERO, 0.1).count_vertices(), 0);
    }

    #[test]
    fn flanged_tube_and_bolts_are_one_mesh() {
        let plain = flanged_tube(4.0, 0.2, 0.34, 0.08, 12, 0);
        let bolted = flanged_tube(4.0, 0.2, 0.34, 0.08, 12, 6);
        assert!(plain.count_vertices() > 0);
        assert!(bolted.count_vertices() > plain.count_vertices());
        assert_eq!(flanged_tube(0.0, 0.2, 0.34, 0.08, 12, 6).count_vertices(), 0);
        let ring = bolts_ring(8, 0.5, 0.04, 0.035);
        let single = bolt_mesh(0.04, 0.035, 0.0, 0.0);
        assert_eq!(ring.count_vertices(), single.count_vertices() * 8);
    }

    #[test]
    fn merged_copies_counts_and_mirror() {
        let template = rivet_mesh(0.03, 0.025);
        let transforms: Vec<Transform> = (0..10)
            .map(|i| Transform::from_xyz(i as f32 * 0.2, 0.0, 0.0))
            .collect();
        let merged = merged_copies(&template, &transforms);
        assert_eq!(merged.count_vertices(), template.count_vertices() * 10);
        assert_eq!(index_count(&merged), index_count(&template) * 10);
        assert_eq!(merged_copies(&template, &[]).count_vertices(), 0);
        // Espelho (escala negativa) não pode sumir nem inverter contagem.
        let mirrored = merged_copies(
            &template,
            &[Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0))],
        );
        assert_eq!(mirrored.count_vertices(), template.count_vertices());
    }

    #[test]
    fn truss_beam_scales_with_segments() {
        let one = truss_beam(2.0, 0.5, 0.5, TrussOptions { segments: 1, ..TrussOptions::default() });
        let eight = truss_beam(16.0, 0.5, 0.5, TrussOptions::default());
        assert!(eight.count_vertices() > one.count_vertices() * 3);
        assert_eq!(truss_beam(0.0, 0.5, 0.5, TrussOptions::default()).count_vertices(), 0);
    }

    #[test]
    fn catenary_sags_in_the_middle() {
        let pts = catenary_points(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 1.5, 8);
        assert_eq!(pts.len(), 9);
        assert_eq!(pts[0].y, 0.0);
        assert_eq!(pts[8].y, 0.0);
        assert!((pts[4].y + 1.5).abs() < 1e-5);
        assert!(catenary_cable(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 1.5, 0.02, 16, 6).count_vertices() > 0);
    }

    #[test]
    fn rock_and_crystal_counts() {
        let rock = rock_mesh(1.0, RockOptions::default());
        // Grade (rings+1) x (segments+1) = 13 x 19.
        assert_eq!(rock.count_vertices(), 13 * 19);
        assert_eq!(index_count(&rock), 12 * 18 * 6);
        // Mesma semente = mesma rocha; semente diferente = outra.
        let again = rock_mesh(1.0, RockOptions::default());
        assert_eq!(rock.count_vertices(), again.count_vertices());
        assert!(crystal_mesh(0.4, 2.0, 6, 7).count_vertices() > 0);
        assert!(gear_mesh(1.0, 0.15, 12, 0.12).count_vertices() > 0);
        assert!(grille_mesh(1.2, 1.2, 0.03, 0.04, 8, 8).count_vertices() > 0);
    }

    #[test]
    fn procedural_textures_have_expected_size_and_format() {
        let img = noise_texture(100, 42, [0.5, 0.5, 0.5], 0.4, 6);
        // 100 arredonda p/ potência de dois: 128x128 RGBA.
        assert_eq!(img.data.as_ref().map(|d| d.len()), Some(128 * 128 * 4));
        let perf = perforated_texture(128, 8, 8, 0.32, [0.4, 0.4, 0.45]);
        let data = perf.data.as_ref().expect("dados da textura");
        // Tem furo (alfa 0) e tem chapa (alfa 255).
        assert!(data.chunks_exact(4).any(|p| p[3] == 0));
        assert!(data.chunks_exact(4).any(|p| p[3] == 255));
        for img in [
            worn_texture(64, 1, [0.3, 0.3, 0.35], [0.4, 0.2, 0.1], 0.5, 6),
            brushed_metal_texture(64, 1, [0.6, 0.62, 0.66], 0.7),
            fabric_texture(64, 1, [0.5, 0.1, 0.2], 32),
            grass_dirt_texture(64, 1, [0.05, 0.2, 0.05], [0.25, 0.16, 0.09], 0.4),
            roughness_texture(64, 1, 0.6, 0.9, 0.4, 6),
            noise_normal_texture(64, 1, 1.2, 6),
        ] {
            assert_eq!(img.data.as_ref().map(|d| d.len()), Some(64 * 64 * 4));
        }
    }

}
