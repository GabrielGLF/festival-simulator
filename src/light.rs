//! Light Engine + Visual Engine + Camera Director — Fase 3
//! (Reactive Festival).
//!
//! Princípio central: TODA cue de luz é agendada no grid musical
//! (`Music::beat_total`, beats acumulados ressincronizados com o
//! VirtualDJ), nunca em tempo de parede solto. É isso que faz a luz
//! parecer sincronizada: cor troca no beat/compasso/frase, chase anda
//! em subdivisões do beat, blinders pousam no kick, strobe só em
//! subdivisão e com cooldown.
//!
//! A estrutura do palco continua RÍGIDA (feedback do Gabriel): só
//! brilho/cor de LED, feixes, lasers, telão, partículas e pessoas
//! reagem. Câmera corta entre ângulos com transição suave, sem zoom
//! pulsante no beat.
//!
//! Teclas: 1-4 presets de gênero, C câmera auto/manual, V próximo
//! ângulo (manual).
//!
//! Fase 9 — o diretor consome o scheduler lookahead do music.rs
//! (cues executados no cruzamento do beat calibrado): BlackoutStart
//! trava o alvo do drop (a rampa de blackout não oscila com jitter
//! de payload), DropImpact/SilenceEnd explodem, PhraseBoundary
//! dispara o CO2 de frase, BarBoundary realinha o chase. Silêncio
//! = master ~0,03 com corte rápido, feixes/lasers zerados, chase
//! congelado (music.chase_beat) e explosão na saída. Instrumentos
//! reforçam fixtures sem quebrar o campo único: kick→blinders/
//! wash/feixes, snare→avanço+pulso do chase/painéis, hat→lasers,
//! bass→asas, vocal→telão (main.rs). Mão do DJ: filter tinge o
//! campo em field_colors (lowpass avermelha/escurece, highpass
//! clareia), crossfader desloca o gradiente campo→acento
//! lateralmente, eq_low manda em asas/blinders, deck_volume no
//! master. Ganhos calibrados p/ neutro = visual da Fase 8.2.
//!
//! Fase 10 (frente B) — lasers musicais: figuras geométricas por
//! segmento de compasso/frase no grid (leque/varredura/túnel/X/
//! paralelos/onda/scan), morph que pousa a figura no downbeat,
//! envelope com respiro entre beats e chimbal só ± brilho. Ver
//! laser_figure_at. O leque da Pirâmide segue a mesma coreografia
//! em pyramid.rs.
//!
//! Fase 5 — luz volumétrica SEM shader customizado (decisão de risco:
//! WESL/WebGL2 do Bevy 0.20 sem poder compilar aqui; o caminho abaixo
//! entrega o mesmo visual com primitivas do StandardMaterial):
//! - feixe = 3 cones aditivos concêntricos (halo/meio/núcleo), mesh
//!   própria sem cap (o Cone primitivo fecharia a base com um disco
//!   brilhante) e UV axial: gradiente procedural = queda de
//!   intensidade ao longo do comprimento + estrias longitudinais
//!   (breakup tipo gobo/haze). As camadas somadas (AlphaMode::Add)
//!   criam o falloff de borda/silhueta que um cone único translúcido
//!   não tem: centro quente, borda dissolvendo.
//! - haze dentro do cone: motes (poeirinhas aditivas) derivando ao
//!   longo do feixe + 3 camadas horizontais de névoa sobre a pista.
//! - hotspot onde o feixe bate (plano aditivo com textura de gobo
//!   projetado, elipse alongada pela incidência) + streak de reflexo
//!   no chão da pista (fake de piso brilhante/molhado).
//! - laser = núcleo fino + cone de glow/dispersão + ponto de impacto.
//! - blinder = lâmpada + halo aditivo, envelope com queda rápida;
//!   wash com pools de cor no chão e joelho suave de intensidade.
//! Os cones originais de main.rs são escondidos e substituídos pelos
//! volumétricos como filhos do mesmo BeamPivot (rotação/cues intactos).
//!
//! RODADA 2 (foto iter1: feixes invisíveis) — causa raiz achada no
//! shader do Bevy 0.20: material `unlit` sai SÓ com `base_color`
//! (pbr.wesl: `out.color = base_color`); o `emissive` é ignorado.
//! Como o base era preto, TODO aditivo daqui (cones, lasers, halos,
//! spots, pools, névoa, motes) renderizava ZERO, não importa o
//! emissive. Correção: cor HDR (>1) direto no `base_color` unlit —
//! caminho barato (sem PBR por fragmento nos cones grandes) e sem o
//! quadrado de alfa que o caminho lit teria (emissive*alfa e depois
//! premultiply por alfa de novo). Contribuição final de um aditivo:
//! base_rgb(HDR) x alfa_base x alfa_textura, somada por superfície
//! (cone sem cull = frente+verso). É nessa escala que os valores
//! abaixo estão calibrados: corpo do feixe ~2-3 HDR (saturado,
//! acima do threshold 0.85 do bloom), núcleo ~5-6 (branco quente).
//!
//! RODADA 3 (foto iter2: cortina vertical branca/pastel, multidão
//! cinza-azul uniforme) — três causas, três correções:
//! 1. ÂNGULO: o Euler antigo tinha o sinal trocado (sway_x positivo
//!    gira o eixo -Y para -Z, ou seja, feixe apontando para DENTRO
//!    do palco, contra o telão; hotspot caía atrás do palco) e o
//!    sweep oscilava em torno de zero para fora (side*sweep), então
//!    os feixes viviam paralelos/verticais. Agora cada moving head
//!    MIRA num alvo do lado oposto da pista (tx = -u*spread): leque
//!    diagonal simétrico com cruzamentos X permanentes sobre a
//!    multidão, profundidade/altura variadas por par espelhado,
//!    sweep translada o leque sem desfazer o cruzamento, e no drop
//!    o leque espelha com whip de 0.6 beat a cada compasso.
//! 2. COR: o núcleo somava ~7-12 HDR (3 camadas x frente+verso x
//!    alfa) com mistura de branco 0.38 — AgX clipava pra pastel.
//!    Agora campo bem mais saturado/profundo (saturate 2.2 + gama
//!    1.35 nos canais menores), branco quase zero nas camadas
//!    (0/0.04/0.10), HDR/alfa das camadas cortados e joelho suave
//!    (soft_k) na intensidade: centro do feixe ~2.2 HDR no groove,
//!    ~3.0 no drop, canal menor ~0 = cor elétrica, não pastel.
//!    Campo estritamente monocromático: sem feixe em acento puro.
//! 3. WASH: as luzes da multidão ficavam em z=+10 (fundo mais
//!    perto = fundo mais claro, tudo igual). Agora o key fica em
//!    z=-8/y=12 (frente tingida, fundo afunda ~6:1) e um par rim
//!    fraco atrás da pista (z=36) só desenha a borda das cabeças
//!    do fundo: silhueta com rim, não massa cinza uniforme.
//!
//! RODADA 4 (foto iter3: BUILDUP lateral virou explosão magenta —
//! placas rosa, palco invisível, pista rosa) — meio-termo entre
//! iter2 e iter3, exposição: cor é LUZ sobre preto, não banho de
//! tinta. Quatro causas somadas na vista lateral, quatro cortes:
//! 1. CONES: produto HDR x alfa por camada -39..-54% e largura
//!    efetiva do halo -46% (raio da fileira -29% x fração da
//!    camada 1.15->0.88); núcleo estreito (0.40->0.30 do raio já
//!    menor) continua definido e saturado. Um feixe sozinho no
//!    buildup soma ~1.7 HDR perto da fonte e ~0.9 no meio do
//!    comprimento (bloom 0.85, cor pura); 2-3 sobrepostos na
//!    lateral = ~2-2.7 no meio, não 8-12 clipando.
//! 2. CONVERGÊNCIA pré-drop mirava os 26 feixes num PONTO único
//!    (lerp 0.8 p/ (0,8,4)): o blob branco-rosa no centro da foto.
//!    Agora converge p/ um leque estreito espalhado (u*6) com
//!    lerp 0.45 — fecha sem empilhar.
//! 3. CHÃO: hotspot tinha raio ~14m (diâmetro 28m!) x26 + pools
//!    de 60x36m a ~0.8 HDR = pista rosa. Hotspot agora ~2.6m de
//!    raio a 40m, alfa/HDR ~-45%; pools 44x26m com produto
//!    HDR x alfa -80% (só um brilho de piso). Wash da multidão
//!    -45% e névoa ambiente produto -75%: névoa pega cor onde o
//!    feixe passa (cones/motes), não no ar inteiro. Bordas pretas.
//! 4. BLINDER/STROBE/LED: pico do blinder no buildup 7.9 -> 3.9
//!    HDR, halo (produto) -83%, strobe 7.0 -> 4.2, impacto
//!    +6.5 -> +3.2; LED/telão idem ~-40%: lâmpada floresce no
//!    bloom sem apagar a estrutura do palco atrás.
//!
//! RODADA 5 (foto iter4: sopa de laser magenta, palco invisível) —
//! o problema era QUANTIDADE + paleta presa, não só intensidade:
//! 1. QUANTIDADE: nem todo feixe/laser aceso ao mesmo tempo.
//!    `rotating_gate` acende um subconjunto simétrico (pares
//!    espelhados juntos) que rotaciona no grid com fade de ~0.6
//!    beat: feixes ~5/26 idle, ~10 groove, ~12 buildup, ~14 high,
//!    ~16 drop; lasers ~3/12 groove, ~5 high, ~6 drop. O resto é
//!    ZERO (não piloto): some a linha, o hotspot e a lente junto.
//! 2. LASER ~1/3: núcleo 0.10->0.055 de raio, glow 0.42->0.22,
//!    produto HDR x alfa do núcleo -67% e laser_k por estado
//!    -35..-43%: linha fina saturada, bloom só no drop.
//! 3. FEIXE outro corte de ~50% no produto HDR x alfa por camada
//!    + cones ~1/3 mais estreitos (halo efetivo 2.24->1.48m):
//!    diagonal definida e translúcida, palco legível através.
//! 4. PALETA: havia rotação DUPLA (diretor girava a paleta E
//!    field_colors girava o índice) — no High só alternava
//!    magenta/violeta, nunca ciano/âmbar. Agora quem gira é só
//!    field_colors, por frase em TODO estado (2 compassos no
//!    drop), e o Big Room é azul elétrico -> vermelho -> âmbar ->
//!    ciano, com magenta 1 frase em 8. Começa no azul, não rosa.
//! 5. WASH/HAZE fora dos feixes quase zero: wash_base -60%,
//!    pools produto -90%, névoa ambiente produto ~-85% e
//!    dessaturada, LED/blinder/telão -35..-55%. Preto nas bordas,
//!    multidão em silhueta com frente tingida (alvo: iter2 +
//!    diagonais saturadas definidas por cima).
//!
//! RODADA 6 (foto iter5: palco legível, telão DROP gráfico, feixes
//! diagonais — direção certa; restavam placas translúcidas no
//! centro e multidão lavada de azul) — corte final de calibração,
//! sem tocar paleta/ângulos/cues/densidades:
//! 1. CONES: largura -30% (raio relativo das 3 camadas x0.70;
//!    halo efetivo da fileira 0: 1.48 -> 1.03m) e alfa -25%
//!    ([0.07,0.13,0.21] -> [0.053,0.098,0.158]). Menos área de
//!    sobreposição no centro + menos soma por pixel: diagonal
//!    gráfica, não placa. HDR intacto (cor continua saturada).
//! 2. LASERS mais finos/discretos: núcleo 0.055 -> 0.040 de raio
//!    (-27%), glow 0.22 -> 0.15 (-32%); produto HDR x alfa do
//!    núcleo -36%, do glow -45%, lente e impacto idem ~-30%.
//! 3. WASH da multidão -30%: ganho do key frontal (idx 3/4)
//!    1.00 -> 0.70 em todos os estados/termos; rim traseiro
//!    (idx 5/6) PRESERVADO em 0.30 — silhueta com rim desenhado,
//!    não banho azul. Wash do palco intacto.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;

use crate::music::{CueKind, Music};
use crate::pyramid::{ModeState, VisualMode};
use crate::{BeamPivot, BlinderMat, LedPulseMat, ScreenMat, WashLight};

// ================= presets de gênero =================
struct Preset {
    name: &'static str,
    /// Paleta em sRGB; o CAMPO gira por frase em field_colors
    /// (rodada 5: o diretor NÃO gira mais a paleta — rotação dupla
    /// prendia o High em magenta/violeta).
    palette: [[f32; 3]; 4],
    /// Subdivisões do chase por beat.
    chase_subdiv: f32,
    laser_k: f32,
    strobe_k: f32,
    beam_rate: f32,
}

const PRESETS: [Preset; 4] = [
    Preset {
        name: "Big Room",
        // rodada 5: azul elétrico -> vermelho -> âmbar -> ciano.
        // Magenta saiu da paleta: entra 1 frase em 8 via
        // field_colors. Nada de rosa permanente (foto iter4).
        palette: [
            [0.08, 0.32, 1.0],
            [1.0, 0.08, 0.10],
            [1.0, 0.62, 0.10],
            [0.05, 0.85, 1.0],
        ],
        chase_subdiv: 2.0,
        laser_k: 1.0,
        strobe_k: 1.0,
        beam_rate: 1.0,
    },
    Preset {
        name: "Tech House",
        palette: [
            [1.0, 0.48, 0.12],
            [0.05, 0.85, 0.70],
            [0.62, 0.25, 0.95],
            [0.98, 0.85, 0.30],
        ],
        chase_subdiv: 1.0,
        laser_k: 0.45,
        strobe_k: 0.5,
        beam_rate: 0.7,
    },
    Preset {
        name: "Trance",
        palette: [
            [0.10, 0.45, 1.0],
            [0.10, 0.90, 1.0],
            [0.62, 0.30, 1.0],
            [0.92, 0.96, 1.0],
        ],
        chase_subdiv: 4.0,
        laser_k: 1.25,
        strobe_k: 0.7,
        beam_rate: 1.2,
    },
    Preset {
        name: "Techno",
        palette: [
            [1.0, 0.10, 0.16],
            [0.95, 0.95, 0.98],
            [0.10, 0.22, 0.85],
            [0.85, 0.30, 0.05],
        ],
        chase_subdiv: 2.0,
        laser_k: 0.8,
        strobe_k: 1.3,
        beam_rate: 0.85,
    },
];

// ================= estado do show =================
#[derive(Clone, Copy, PartialEq)]
enum Show {
    Idle,
    Low,
    Groove,
    Buildup,
    Breakdown,
    High,
    Drop,
}

#[derive(Resource)]
struct LightShow {
    preset: usize,
    /// Paleta atual suavizada (transição de ~1 beat ao trocar).
    palette: [[f32; 3]; 4],
    smooth_energy: f32,
    drop_until_beat: f32,
    strobe_until_beat: f32,
    strobe_cooldown_until: f32,
    fx_cooldown_until: f32,
    firework_cooldown_until: f32,
    co2_until_beat: f32,
    co2_cooldown_until_beat: f32,
    /// Blackout pré-drop 0..1 (rampa nos últimos 2 beats armados).
    blackout: f32,
    /// Convergência do leque 0..1 entre 8 e 2 beats do drop.
    pre_drop: f32,
    /// Master de intensidade = 1 - 0.97*blackout (piloto de 3%).
    master: f32,
    /// Explosão do impacto 1→0 em ~2 beats após o drop_edge.
    impact: f32,
    impact_beat: f32,
    /// Master do silêncio: 1 normal, ~0,03 no blackout dramático
    /// (corte ~40 ms; volta instantâneo na explosão de saída).
    silence_k: f32,
    /// Alvo do drop travado no BlackoutStart do scheduler.
    locked_drop_beat: Option<f32>,
    /// Envelope do snare p/ pulso dos painéis.
    snare_env: f32,
    /// Avanço acumulado do chase por snare (beats; realinha 50%
    /// a cada compasso via BarBoundary).
    chase_offset: f32,
    pending_confetti: bool,
    pending_fireworks: bool,
    rng: u64,
    // câmera
    cam_auto: bool,
    cam_shot: usize,
    cam_from_pos: Vec3,
    cam_from_look: Vec3,
    cam_trans: f32,
    cam_since_beat: f32,
}

impl Default for LightShow {
    fn default() -> Self {
        // QA determinístico: câmera/preset fixos por URL (screenshots)
        let qa_cam = crate::qa_value("cam").and_then(|v| v.parse::<usize>().ok());
        let qa_preset = crate::qa_value("preset")
            .and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(3);
        Self {
            preset: qa_preset,
            palette: PRESETS[qa_preset].palette,
            smooth_energy: 0.0,
            drop_until_beat: -100.0,
            strobe_until_beat: -100.0,
            strobe_cooldown_until: 0.0,
            fx_cooldown_until: 0.0,
            firework_cooldown_until: 0.0,
            co2_until_beat: -100.0,
            co2_cooldown_until_beat: -100.0,
            blackout: 0.0,
            pre_drop: 0.0,
            master: 1.0,
            impact: 0.0,
            impact_beat: -100.0,
            silence_k: 1.0,
            locked_drop_beat: None,
            snare_env: 0.0,
            chase_offset: 0.0,
            pending_confetti: false,
            pending_fireworks: false,
            rng: 0x1EAF_2026_1214,
            cam_auto: qa_cam.is_none(),
            cam_shot: qa_cam.unwrap_or(0).min(5),
            cam_from_pos: SHOTS[0].0,
            cam_from_look: SHOTS[0].1,
            cam_trans: 1.0,
            cam_since_beat: 0.0,
        }
    }
}

impl LightShow {
    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.rand() * (b - a)
    }
}

fn show_state(music: &Music, show: &LightShow) -> Show {
    if !music.playing {
        return Show::Idle;
    }
    if music.musical_state == "DROP" || music.beat_total < show.drop_until_beat {
        return Show::Drop;
    }
    match music.musical_state.as_str() {
        "BUILDUP" => Show::Buildup,
        "BREAKDOWN" => Show::Breakdown,
        "HIGH_ENERGY" => Show::High,
        "LOW_ENERGY" | "INTRO" => Show::Low,
        "IDLE" | "OUTRO" => Show::Idle,
        _ => {
            if music.festival_energy > 78.0 {
                Show::High
            } else if music.festival_energy < 32.0 {
                Show::Low
            } else {
                Show::Groove
            }
        }
    }
}

// ================= helpers de cor =================
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn emissive(c: [f32; 3], k: f32) -> LinearRgba {
    let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
    LinearRgba::new(lin.red * k, lin.green * k, lin.blue * k, 1.0)
}

/// Empurra a cor pra longe do cinza (o AgX dessatura highlight;
/// campo de show tem que ser cor pura, não pastel).
fn saturate(c: [f32; 3], amt: f32) -> [f32; 3] {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    [
        (l + (c[0] - l) * amt).clamp(0.0, 1.0),
        (l + (c[1] - l) * amt).clamp(0.0, 1.0),
        (l + (c[2] - l) * amt).clamp(0.0, 1.0),
    ]
}

/// Campo monocromático do momento (referência Alive 2007): UMA cor
/// domina feixes/wash/névoa/LED; a segunda é acento esparso. O campo
/// gira no grid: a cada 2 compassos no drop, a cada frase no high/
/// groove (a paleta já roda por frase no diretor), fundo profundo
/// no breakdown. Nada de 4 cores simultâneas em arco-íris.
/// Cor de campo profunda (rodada 3): saturação forte + gama nos
/// canais — o canal menor vai a ~0 e o dominante fica em 1, então
/// mesmo com HDR 2-3 o AgX entrega azul elétrico/vermelho/magenta/
/// âmbar saturados em vez de pastel. Ex.: magenta da paleta
/// [1,0.16,0.62] -> [1,0,0.88]; ciano [0.05,0.8,1] -> [0,0.95,1];
/// âmbar [1,0.72,0.18] -> [1,0.58,0]. Entradas quase-brancas da
/// paleta (Techno/Trance) continuam brancas de propósito: é o
/// momento branco do preset, agora sem clipar (ver soft_k).
fn deep_field(c: [f32; 3]) -> [f32; 3] {
    let s = saturate(c, 2.2);
    [
        s[0].powf(1.35),
        s[1].powf(1.35),
        s[2].powf(1.35),
    ]
}

fn field_colors(show: &LightShow, music: &Music, st: Show) -> ([f32; 3], [f32; 3]) {
    // SINCRONIA (Fase 8.2): a troca de campo TERMINA no downbeat.
    // Antes a cor cortava na fronteira e cada consumidor suavizava
    // DEPOIS (wash dt*5 = ~200 ms, feixe dt*11, LED dt*14): o olho
    // lia a troca no meio do fade, atrasada vs. o telão (que corta
    // seco). Agora o blend acontece nos últimos 0,5 beat ANTES da
    // fronteira e no downbeat o campo já é o novo, inteiro.
    let period_beats = match st {
        Show::Drop => 8.0,
        Show::High | Show::Groove | Show::Buildup => 16.0,
        Show::Idle | Show::Low | Show::Breakdown => 32.0,
    };
    let pos = music.beat_total.rem_euclid(period_beats);
    let (f0, a0) = field_colors_seq(show, music, st, 0);
    let (f, a) = if music.playing && pos > period_beats - 0.5 {
        let (f1, a1) = field_colors_seq(show, music, st, 1);
        let x = (pos - (period_beats - 0.5)) / 0.5;
        let k = x * x * (3.0 - 2.0 * x);
        (mix(f0, f1, k), mix(a0, a1, k))
    } else {
        (f0, a0)
    };
    // Fase 9: filter na cor do campo (todos os consumidores e o
    // FieldColors publicado herdam; acento tinge menos)
    (music.hand.tint(f, 1.0), music.hand.tint(a, 0.6))
}

fn field_colors_seq(show: &LightShow, music: &Music, st: Show, ahead: i64) -> ([f32; 3], [f32; 3]) {
    // RODADA 5 — rotação ÚNICA e em todo estado. Antes o diretor
    // girava show.palette por frase E daqui girava o índice: no
    // High os dois giros somavam 2*frase (só magenta/violeta,
    // nunca ciano/âmbar), no Breakdown/Low o campo era fixo no
    // violeta e Groove/Buildup dependiam só do giro do diretor.
    // Agora: frase = 4 compassos (drop: 2, low/idle: 8), campo
    // monocromático percorre a paleta inteira e o acento é o
    // próximo campo (esparso: LED/rim/telão, não feixe/laser).
    let bar = music.bar();
    let seq = ahead + match st {
        Show::Drop => bar / 2,
        Show::High | Show::Groove | Show::Buildup => bar / 4,
        Show::Idle | Show::Low | Show::Breakdown => bar / 8,
    };
    // Big Room: magenta é visita, não residência — 1 frase em 8
    // (no lugar do ciano daquele ciclo), acento ciano.
    if show.preset == 0 && seq.rem_euclid(8) == 7 {
        return (
            deep_field([1.0, 0.16, 0.62]),
            deep_field(show.palette[3]),
        );
    }
    let fi = seq.rem_euclid(4) as usize;
    (
        deep_field(show.palette[fi]),
        deep_field(show.palette[(fi + 1) % 4]),
    )
}

/// Gate de subconjunto rotativo (rodada 5): só uma fração
/// `density` das fixtures acesa por vez, o subconjunto anda no
/// grid musical. Onda triangular (distribuição uniforme: a média
/// acesa é density x total) com limiar suavizado = fade de
/// entrada/saída de ~0.6 beat, sem pop nem chase estroboscópico.
/// `slot` igual p/ pares espelhados = leque simétrico sempre.
/// Fora do subconjunto o gate é 0 de verdade: sem linha piloto
/// somando no bloom (era a sopa da foto iter4: 26 feixes + 12
/// lasers acesos juntos, todos magenta).
fn rotating_gate(slot: f32, mt: f32, period_beats: f32, density: f32) -> f32 {
    if density <= 0.0 {
        return 0.0;
    }
    if density >= 1.0 {
        return 1.0;
    }
    let x = (mt / period_beats + slot).rem_euclid(1.0);
    let tri = 1.0 - (2.0 * x - 1.0).abs();
    smooth01(1.0 - density - 0.09, 1.0 - density + 0.09, tri)
}

/// Joelho suave de intensidade (rodada 3): kick/impacto continuam
/// empurrando brilho, mas com teto — é o que impede o núcleo do
/// feixe de clipar pra branco no drop. groove k~1.6 -> 1.37,
/// drop k~2.6 -> 1.82, impacto k~6.5 -> 2.18.
fn soft_k(k: f32) -> f32 {
    2.2 * (k / 2.2).tanh()
}

fn lerp_emissive(cur: LinearRgba, target: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::new(
        cur.red + (target.red - cur.red) * t,
        cur.green + (target.green - cur.green) * t,
        cur.blue + (target.blue - cur.blue) * t,
        1.0,
    )
}

/// Envelope do kick: 1.0 pousando no beat, decai dentro do beat.
fn kick_env(music: &Music) -> f32 {
    if music.playing {
        // ataque instantaneo no beat projetado, decaimento rapido
        (-music.beat_phase * 5.5).exp()
    } else {
        0.0
    }
}

// ================= componentes novos =================
// ================= Fase 5: parâmetros ajustáveis =================
/// Geometria dos feixes por fileira (raio, comprimento) — espelha a
/// tabela de main.rs (beam_rows). INTEGRAÇÃO: ideal exportar de lá.
/// Rodada 5: raio outro -18..-20% vs rodada 4 (2.55/2.2/1.95).
/// Comprimento intacto: o feixe ainda chega fundo na pista, só
/// mais fino/gráfico — diagonal definida, palco visível entre
/// os feixes (e através deles: ver produto HDR x alfa abaixo).
const BEAM_GEOM: [(f32, f32); 3] = [(1.55, 40.0), (1.40, 44.0), (1.25, 34.0)];
/// Alfa base das 3 camadas do cone (halo, meio, núcleo).
/// Rodada 6: -25% vs rodada 5 [0.07, 0.13, 0.21] (x0.75).
const BEAM_LAYER_ALPHA: [f32; 3] = [0.030, 0.062, 0.105];
/// Raio relativo das camadas (fração do raio do feixe). Rodada 6:
/// largura -30% vs rodada 5 [0.72, 0.46, 0.26] (x0.70); largura
/// efetiva do halo na fileira 0: 1.48m -> 1.03m de raio, meio
/// 0.94 -> 0.66m, núcleo 0.53 -> 0.37m: fio definido no meio,
/// borda dissolvendo sem placa sobreposta no centro.
const BEAM_LAYER_RADIUS: [f32; 3] = [0.36, 0.23, 0.13];
/// Cor HDR (base_color unlit) por camada e unidade de soft_k.
/// Rodada 5: -21/-19/-20% vs rodada 4 [0.34, 0.62, 1.20]; com o
/// alfa acima o produto HDR x alfa (a contribuição real) cai
/// ~-48% por camada — o outro corte de ~50% pedido. Rodada 6:
/// HDR intacto, alfa -25% derruba o centro de UM feixe no pico
/// do kick (3 camadas x frente+verso) p/ perto da fonte ~0.49
/// HDR no groove, ~0.72 no drop; no meio do comprimento
/// (textura ~0.43) ~0.21/~0.31. Translúcido de
/// verdade (palco legível através), cor pura saturada contra o
/// preto, e bloom só onde 2+ feixes do subconjunto cruzam.
const BEAM_LAYER_HDR: [f32; 3] = [0.38, 0.72, 1.25];
/// Poeirinhas de haze por feixe.
const HAZE_MOTES_PER_BEAM: usize = 8; // rodada 5: metade (quantidade)
/// Alfa do hotspot projetado / do streak de reflexo no chão.
/// Rodada 5: -47/-50% vs rodada 4 (0.30/0.16), e só os feixes
/// do subconjunto aceso projetam hotspot.
const SPOT_ALPHA: f32 = 0.09;
const STREAK_ALPHA: f32 = 0.045;
/// Laser: raio do núcleo / do glow de dispersão. Rodada 6:
/// núcleo 0.055 -> 0.040 (-27%), glow 0.22 -> 0.15 (-32%) vs
/// rodada 5 — linha fina e discreta, não fita.
const LASER_CORE_RADIUS: f32 = 0.040;
const LASER_GLOW_RADIUS: f32 = 0.15;

#[derive(Component)]
struct LaserPivot {
    idx: usize,
    mat: Handle<StandardMaterial>,
    glow_mat: Handle<StandardMaterial>,
    lens_mat: Handle<StandardMaterial>,
}

/// Feixe volumétrico (filho do BeamPivot de main.rs): materiais das
/// 3 camadas do cone, do haze e da lente, atualizados por frame.
#[derive(Component)]
struct VolBeam {
    idx: usize,
    layer_mats: [Handle<StandardMaterial>; 3],
    haze_mat: Handle<StandardMaterial>,
    lens_mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct VolAttached;
#[derive(Component)]
struct HaloAttached;
#[derive(Component)]
struct BlinderHalo {
    idx: usize,
    mat: Handle<StandardMaterial>,
}
/// Hotspot (kind 0) e streak de reflexo (kind 1) de um feixe.
#[derive(Component)]
struct BeamSpot {
    idx: usize,
    kind: u8,
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct LaserSpot {
    idx: usize,
    mat: Handle<StandardMaterial>,
}
/// Poeirinha de haze dentro do cone (coords locais do feixe:
/// y negativo = ao longo do feixe, a partir da fonte).
#[derive(Component)]
struct HazeMote {
    dist: f32,
    len: f32,
    radius: f32,
    ang: f32,
    rad_frac: f32,
    phase: f32,
    speed: f32,
}
/// Camada horizontal de névoa sobre a pista.
#[derive(Component)]
struct HazeLayer {
    idx: usize,
    mat: Handle<StandardMaterial>,
    base_x: f32,
}
/// Pool de wash colorido refletido no chão.
#[derive(Component)]
struct WashPool {
    idx: usize,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Co2Jet {
    idx: usize,
    mat: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Particle {
    vel: Vec3,
    life: f32,
    max_life: f32,
    spin: Vec3,
    phase: f32,
    /// 0 = confete, 1 = faísca de fogos
    kind: u8,
}

/// Cor de campo do momento, publicada p/ o telao (main.rs) usar a
/// MESMA cor dos feixes/wash: um campo monocromatico por frase em
/// todo o sistema, nao telao ambar com feixe azul.
#[derive(Resource, Clone, Copy)]
pub struct FieldColors {
    pub field: [f32; 3],
    pub accent: [f32; 3],
}
impl Default for FieldColors {
    fn default() -> Self {
        Self { field: [0.08, 0.32, 1.0], accent: [1.0, 0.08, 0.10] }
    }
}

pub struct LightPlugin;

impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightShow>()
            .init_resource::<FieldColors>()
            .add_systems(Startup, spawn_light_rig)
            .add_systems(
                Update,
                (
                    attach_volumetric,
                    light_director,
                    beams_and_lasers,
                    led_chase_and_blinders,
                    screen_procedural,
                    fx_particles,
                    haze_motes,
                    camera_director,
                )
                    .chain()
                    .after(crate::music::update_music),
            );
    }
}


// ================= Fase 5: texturas procedurais =================
fn hash01(n: f32) -> f32 {
    let x = (n * 127.1).sin() * 43758.547;
    x - x.floor()
}
fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Ruído de valor 2D determinístico (para a névoa).
fn value_noise(x: f32, y: f32, seed: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let h = |i: f32, j: f32| hash01(i * 17.0 + j * 131.0 + seed * 57.0);
    let a = h(xi, yi) + (h(xi + 1.0, yi) - h(xi, yi)) * u;
    let b = h(xi, yi + 1.0) + (h(xi + 1.0, yi + 1.0) - h(xi, yi + 1.0)) * u;
    a + (b - a) * v
}

/// Textura radial branca: RGB=255, alfa = perfil. No UV polar do Cone
/// (centro=ponta/fonte, borda=base) o raio da textura é a posição ao
/// longo do feixe; num plano, é o raio do hotspot/halo.
fn radial_image(size: u32, profile: impl Fn(f32, f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / (size - 1) as f32 * 2.0 - 1.0;
            let v = y as f32 / (size - 1) as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt(); // 0 centro, 1 borda
            let theta = v.atan2(u);
            let a = profile(r, theta).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Textura axial do feixe: u = volta no cone, v = posição ao longo
/// (linha 0 = fonte). Quente na fonte, queda exponencial, some antes
/// da base (sem fim duro) + estrias longitudinais suaves (breakup de
/// gobo / lanes de haze). `variant` muda as estrias.
fn beam_texture(variant: usize) -> Image {
    let v = variant as f32;
    axial_image(move |u, t| {
        // queda moderada (rodada 4: -0.72 -> -1.15): o feixe chega
        // na multidão (t~0.55, alfa ~0.54) ainda protagonista, mas
        // a ponta larga perto do chão não soma mais como placa;
        // fonte quente e definida é o que lê como feixe de verdade
        // rodada 5: queda -1.15 -> -1.55: a ponta larga sobre a
        // multidão/câmera não enche mais o quadro; o feixe lê
        // perto do palco e dissolve sobre a pista
        let axial = (-2.35 * t).exp() + 0.35 * (-9.0 * t).exp();
        let end = 1.0 - smooth01(0.86, 1.0, t);
        let streak = 1.0
            + smooth01(0.03, 0.20, t)
                * 0.13
                * (u * PI * 2.0 * (9.0 + v * 2.0) + t * 14.0 + v * 2.1).sin();
        axial * end * streak
    })
}
/// Laser: quase sem queda axial (feixe colimado), corte suave no fim.
fn laser_texture() -> Image {
    axial_image(|u, t| {
        (-0.55 * t).exp() // rodada 5: ponta do laser dissolve (era -0.28)
            * (1.0 - smooth01(0.88, 1.0, t))
            * (0.94 + 0.06 * (u * PI * 6.0 + t * 20.0).sin())
    })
}
fn axial_image(profile: impl Fn(f32, f32) -> f32) -> Image {
    let size = 256u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let t = y as f32 / (size - 1) as f32; // 0 fonte, 1 ponta
        for x in 0..size {
            let u = x as f32 / size as f32;
            let a = profile(u, t).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Cone de feixe sem cap: fonte na origem, abre até `radius` em
/// y=-len. Anéis mais densos perto da fonte (onde o gradiente é
/// mais íngreme); uv.y = posição ao longo do feixe.
fn beam_cone_mesh(radius: f32, len: f32) -> Mesh {
    const SEGMENTS: usize = 20;
    const RINGS: [f32; 8] = [0.0, 0.06, 0.14, 0.25, 0.40, 0.58, 0.78, 1.0];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for (ring, t) in RINGS.iter().enumerate() {
        let r = 0.05 + (radius - 0.05) * t;
        for seg in 0..=SEGMENTS {
            let u = seg as f32 / SEGMENTS as f32;
            let ang = u * PI * 2.0;
            positions.push([ang.cos() * r, -len * t, ang.sin() * r]);
            let n = Vec3::new(ang.cos(), radius / len, ang.sin()).normalize();
            normals.push(n.to_array());
            uvs.push([u, *t]);
            if ring > 0 && seg < SEGMENTS {
                let a = ((ring - 1) * (SEGMENTS + 1) + seg) as u32;
                let b = a + (SEGMENTS + 1) as u32;
                indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Gobo projetado no chão/multidão: núcleo quente + anéis/setores.
fn gobo_texture() -> Image {
    radial_image(256, |r, theta| {
        if r >= 1.0 {
            return 0.0;
        }
        let base = (1.0 - r * r).powf(1.6);
        let pattern = 0.62 + 0.38 * (theta * 7.0 + r * 10.0).sin();
        let rings = 0.78 + 0.22 * (r * 22.0).sin();
        base * pattern * rings + 0.55 * (-r * r * 7.0).exp()
    })
}
/// Halo suave (lente/blinder) e pool de wash.
fn glow_texture() -> Image {
    radial_image(128, |r, _| (-r * r * 3.2).exp())
}
fn pool_texture() -> Image {
    radial_image(128, |r, _| {
        if r >= 1.0 {
            0.0
        } else {
            (1.0 - r * r).powi(2)
        }
    })
}
/// Névoa: fbm de ruído de valor com borda dissolvendo.
fn haze_texture(seed: f32) -> Image {
    let size = 256u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = 0.55 * value_noise(u * 5.0, v * 5.0, seed)
                + 0.30 * value_noise(u * 11.0, v * 11.0, seed + 3.0)
                + 0.15 * value_noise(u * 23.0, v * 23.0, seed + 7.0);
            let dx = u * 2.0 - 1.0;
            let dy = v * 2.0 - 1.0;
            let edge = (1.0 - (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let a = ((n - 0.44) * 1.6).clamp(0.0, 1.0) * edge * edge; // rodada 5: cobertura menor
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Material aditivo com textura de perfil. ATENÇÃO (rodada 2):
/// `unlit` ignora `emissive` no Bevy — a cor HDR vai no base_color
/// (set_additive) e a textura branca só modula alfa. Contribuição:
/// base_rgb × alfa_base × alfa_textura (Add pré-multiplica 1x).
fn additive_mat(tex: Handle<Image>, alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha),
        base_color_texture: Some(tex),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Aditivo sem textura (lente/motes: UV de esfera distorceria).
fn additive_plain(alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Aplica cor/intensidade a um material aditivo com suavização.
/// `hdr_k` multiplica a cor linear no base_color (pode passar de 1:
/// é o que alimenta o bloom); `alpha` é o alfa base. Os dois são
/// suavizados juntos p/ não pulsar em ritmos diferentes.
fn set_additive(
    materials: &mut Assets<StandardMaterial>,
    handle: &Handle<StandardMaterial>,
    c: [f32; 3],
    hdr_k: f32,
    alpha: f32,
    lerp_k: f32,
) {
    if let Some(mut m) = materials.get_mut(handle) {
        let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
        let cur = m.base_color.to_linear();
        // SINCRONIA (8.2): ataque instantâneo (pico no beat, 1
        // frame), release suave no lerp_k dado. Antes o lerp
        // simétrico deslocava o pico percebido p/ depois do beat.
        let target_e = (lin.red * hdr_k).max(lin.green * hdr_k).max(lin.blue * hdr_k);
        let cur_e = cur.red.max(cur.green).max(cur.blue);
        let k = if target_e >= cur_e { 1.0 } else { lerp_k };
        let l = |a: f32, b: f32| a + (b - a) * k;
        m.base_color = Color::linear_rgba(
            l(cur.red, lin.red * hdr_k),
            l(cur.green, lin.green * hdr_k),
            l(cur.blue, lin.blue * hdr_k),
            l(cur.alpha, alpha),
        );
    }
}

// ================= rig: lasers, CO2, partículas =================
fn spawn_light_rig(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let stage_z = -30.0;
    let laser_tex = images.add(laser_texture());
    let gobo_tex = images.add(gobo_texture());
    let pool_tex = images.add(pool_texture());
    let unit_plane = meshes.add(Cuboid::new(1.0, 0.02, 1.0));

    // lasers: 12 no truss — núcleo fino colimado + cone de glow/
    // dispersão + lente brilhante na fonte (bloom faz o halo)
    for i in 0..12 {
        let x = -22.0 + i as f32 * (44.0 / 11.0);
        let mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
        let glow_mat = materials.add(additive_mat(laser_tex.clone(), 0.0));
        let lens_mat = materials.add(additive_plain(0.0));
        let len = 66.0;
        commands
            .spawn((
                LaserPivot {
                    idx: i,
                    mat: mat.clone(),
                    glow_mat: glow_mat.clone(),
                    lens_mat: lens_mat.clone(),
                },
                Transform::from_xyz(x, 26.6, stage_z + 1.8),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(beam_cone_mesh(LASER_GLOW_RADIUS, len))),
                    MeshMaterial3d(glow_mat),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(meshes.add(beam_cone_mesh(LASER_CORE_RADIUS, len))),
                    MeshMaterial3d(mat),
                    Transform::default(),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.22).mesh().uv(10, 8))),
                    MeshMaterial3d(lens_mat),
                    Transform::default(),
                ));
            });
        // ponto de impacto do laser na multidão/chão
        let spot_mat = materials.add(additive_mat(gobo_tex.clone(), 0.0));
        commands.spawn((
            LaserSpot {
                idx: i,
                mat: spot_mat.clone(),
            },
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(spot_mat),
            Transform::from_xyz(x, 1.7, 0.0).with_scale(Vec3::new(1.6, 1.0, 1.6)),
            Visibility::Hidden,
        ));
    }

    // hotspot + streak de reflexo de cada moving head (26)
    for i in 0..26 {
        for kind in 0..2u8 {
            let tex = if kind == 0 {
                gobo_tex.clone()
            } else {
                pool_tex.clone()
            };
            let mat = materials.add(additive_mat(tex, 0.0));
            commands.spawn((
                BeamSpot {
                    idx: i,
                    kind,
                    mat: mat.clone(),
                },
                Mesh3d(unit_plane.clone()),
                MeshMaterial3d(mat),
                Transform::from_xyz(0.0, if kind == 0 { 0.95 } else { 0.075 }, 0.0),
                Visibility::Hidden,
            ));
        }
    }

    // wash da multidão (rodada 3, gradiente seletivo): key idx 3/4
    // NA FRENTE da pista (z=-8, y=12, entre palco e multidão):
    // fileiras da frente a ~19m recebem a cor do campo cheia, o
    // fundo (z~25, ~37m + janela de range 55) cai ~6:1 e afunda
    // em silhueta. Antes z=+10/y=15 deixava o fundo MAIS perto que
    // a frente — wash uniforme cinza-azul da foto iter2.
    // Rim idx 5/6 ATRÁS da pista (z=36, y=7, range 42: não alcança
    // a frente) desenha só a borda das cabeças do fundo na cor do
    // campo/acento. Sem sombra, custo fixo (não é luz por feixe).
    for (i, (x, y, z, base, range)) in [
        (-14.0f32, 12.0f32, -8.0f32, 650_000.0f32, 55.0f32),
        (14.0, 12.0, -8.0, 650_000.0, 55.0),
        (-22.0, 7.0, 36.0, 150_000.0, 42.0),
        (22.0, 7.0, 36.0, 150_000.0, 42.0),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            PointLight {
                color: Color::srgb(0.08, 0.32, 1.0), // rodada 5: nasce azul, não magenta
                intensity: base,
                range,
                ..default()
            },
            WashLight {
                base_intensity: base,
                idx: 3 + i,
            },
            Transform::from_xyz(x, y, z),
        ));
    }

    // névoa ambiente: 3 camadas horizontais BAIXAS sobre a pista.
    // Rodada 2: bem menores e mais fracas — névoa é o volume onde o
    // feixe passa, não um halo oval em volta do palco (a bolha da
    // foto iter1 vinha dos cartões radiais do post.rs; aqui não
    // somamos outra). Quem desenha a névoa são os cones/motes.
    // rodada 4: planos -19/-18/-21% de largura — névoa contida
    // sobre a pista, bordas do quadro continuam pretas
    for (i, (y, w, d)) in [(3.4f32, 42.0f32, 27.0f32), (6.5, 50.0, 32.0), (10.0, 58.0, 36.0)]
        .into_iter()
        .enumerate()
    {
        let tex = images.add(haze_texture(i as f32 * 11.0 + 1.0));
        let mat = materials.add(additive_mat(tex, 0.0));
        commands.spawn((
            HazeLayer {
                idx: i,
                mat: mat.clone(),
                base_x: 0.0,
            },
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, y, -2.0).with_scale(Vec3::new(w, 1.0, d)),
            Visibility::default(),
        ));
    }

    // pools de wash refletidos no chão da pista (fake de piso
    // brilhante): 2 elipses suaves tingidas pela paleta
    for (i, x) in [-14.0f32, 14.0].into_iter().enumerate() {
        let mat = materials.add(additive_mat(pool_tex.clone(), 0.0));
        commands.spawn((
            WashPool {
                idx: i,
                mat: mat.clone(),
            },
            Mesh3d(unit_plane.clone()),
            MeshMaterial3d(mat),
            // rodada 5: 44x26 -> 32x19 (brilho de piso localizado,
            // bordas da pista pretas)
            Transform::from_xyz(x, 0.085, -4.0).with_scale(Vec3::new(32.0, 1.0, 19.0)),
            Visibility::default(),
        ));
    }

    // jatos de CO2 na frente do palco
    for (i, x) in [-20.0f32, -10.0, 10.0, 20.0].into_iter().enumerate() {
        let mat = materials.add(StandardMaterial {
            // unlit: HDR no base (emissive seria ignorado); o alfa
            // é animado no fx_particles, que preserva este RGB
            base_color: Color::linear_rgba(1.05, 1.12, 1.30, 0.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        });
        commands.spawn((
            Co2Jet {
                idx: i,
                mat: mat.clone(),
            },
            Mesh3d(meshes.add(Cone::new(1.15, 7.5).mesh().resolution(14))),
            MeshMaterial3d(mat),
            // cone invertido: base larga pra cima, como nuvem do jato
            Transform::from_xyz(x, 2.6, stage_z + 9.0)
                .with_rotation(Quat::from_rotation_x(PI))
                .with_scale(Vec3::new(1.0, 0.01, 1.0)),
            Visibility::Hidden,
        ));
    }

    // pool de partículas: confete + faíscas de fogos
    let confetti_mesh = meshes.add(Cuboid::new(0.15, 0.02, 0.10));
    let confetti_colors: [[f32; 3]; 8] = [
        [1.0, 0.25, 0.55],
        [0.15, 0.85, 1.0],
        [1.0, 0.80, 0.20],
        [0.45, 0.30, 1.0],
        [0.25, 1.0, 0.60],
        [1.0, 0.55, 0.15],
        [0.95, 0.95, 1.0],
        [0.95, 0.30, 0.85],
    ];
    let confetti_mats: Vec<_> = confetti_colors
        .iter()
        .map(|c| {
            materials.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: emissive(*c, 1.15),
                cull_mode: None,
                ..default()
            })
        })
        .collect();
    for i in 0..600 {
        commands.spawn((
            Particle {
                vel: Vec3::ZERO,
                life: 0.0,
                max_life: 1.0,
                spin: Vec3::ZERO,
                phase: i as f32 * 0.37,
                kind: 0,
            },
            Mesh3d(confetti_mesh.clone()),
            MeshMaterial3d(confetti_mats[i % 8].clone()),
            Transform::from_xyz(0.0, -10.0, 0.0),
            Visibility::Hidden,
        ));
    }
    let spark_mesh = meshes.add(Sphere::new(0.14).mesh().uv(8, 6));
    let spark_mats: Vec<_> = confetti_colors[..4]
        .iter()
        .map(|c| {
            materials.add(StandardMaterial {
                // unlit: HDR no base p/ a faísca florescer no bloom
                base_color: {
                    let e = emissive(*c, 3.5);
                    Color::linear_rgba(e.red, e.green, e.blue, 1.0)
                },
                unlit: true,
                fog_enabled: false,
                ..default()
            })
        })
        .collect();
    for i in 0..300 {
        commands.spawn((
            Particle {
                vel: Vec3::ZERO,
                life: 0.0,
                max_life: 1.0,
                spin: Vec3::ZERO,
                phase: i as f32 * 0.53,
                kind: 1,
            },
            Mesh3d(spark_mesh.clone()),
            MeshMaterial3d(spark_mats[i % 4].clone()),
            Transform::from_xyz(0.0, -10.0, 0.0),
            Visibility::Hidden,
        ));
    }
}


// ================= Fase 5: anexa volumetria aos pivôs =================
/// Roda no Update até encontrar os BeamPivot/BlinderMat de main.rs
/// (ordem de Startup não é garantida): esconde o cone translúcido
/// original e anexa, como filhos do mesmo pivô, os 3 cones aditivos
/// em camadas + lente + motes de haze. Rotação/cues não mudam.
fn attach_volumetric(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    beams: Query<(Entity, &BeamPivot, Option<&Children>), Without<VolAttached>>,
    blinders: Query<(Entity, &BlinderMat), Without<HaloAttached>>,
) {
    if beams.is_empty() && blinders.is_empty() {
        return;
    }
    let beam_texes: Vec<Handle<Image>> =
        (0..4).map(|v| images.add(beam_texture(v))).collect();
    let glow_tex = images.add(glow_texture());
    let mote_mesh = meshes.add(Sphere::new(0.13).mesh().uv(6, 4));
    let lens_mesh = meshes.add(Sphere::new(0.40).mesh().uv(12, 9));
    let halo_plane = meshes.add(Cuboid::new(4.2, 4.2, 0.02));

    for (entity, beam, children) in &beams {
        if let Some(children) = children {
            // DESPAWN, nao esconder: apply_mode (pyramid.rs) devolve
            // Inherited a tudo que e FestivalOnly e ressuscitava os
            // cones originais coloridos (26 cones gigantes sempre
            // acesos = as placas multicoloridas das fotos qa).
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        let (radius, len) = BEAM_GEOM[(beam.row as usize).min(2)];
        let tex = beam_texes[beam.idx % 4].clone();
        let layer_mats: [Handle<StandardMaterial>; 3] = [
            materials.add(additive_mat(tex.clone(), 0.0)),
            materials.add(additive_mat(tex.clone(), 0.0)),
            materials.add(additive_mat(tex.clone(), 0.0)),
        ];
        let haze_mat = materials.add(additive_plain(0.0));
        let lens_mat = materials.add(additive_plain(0.0));
        let layer_meshes: Vec<Handle<Mesh>> = BEAM_LAYER_RADIUS
            .iter()
            .map(|f| meshes.add(beam_cone_mesh(radius * f, len)))
            .collect();
        let idx = beam.idx;
        commands.entity(entity).insert(VolAttached).with_children(|p| {
            p.spawn((
                VolBeam {
                    idx,
                    layer_mats: layer_mats.clone(),
                    haze_mat: haze_mat.clone(),
                    lens_mat: lens_mat.clone(),
                },
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|v| {
                for (layer, mesh) in layer_meshes.into_iter().enumerate() {
                    v.spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(layer_mats[layer].clone()),
                        Transform::default(),
                    ));
                }
                // lente quente na fonte
                v.spawn((
                    Mesh3d(lens_mesh.clone()),
                    MeshMaterial3d(lens_mat.clone()),
                    Transform::default(),
                ));
                // poeirinhas de haze dentro do cone
                for m in 0..HAZE_MOTES_PER_BEAM {
                    let seed = idx as f32 * 31.7 + m as f32 * 7.13;
                    let dist = 3.0 + hash01(seed) * (len * 0.82);
                    v.spawn((
                        HazeMote {
                            dist,
                            len,
                            radius,
                            ang: hash01(seed + 1.0) * PI * 2.0,
                            rad_frac: hash01(seed + 2.0).sqrt() * 0.85,
                            phase: hash01(seed + 3.0) * PI * 2.0,
                            speed: 0.5 + hash01(seed + 4.0),
                        },
                        Mesh3d(mote_mesh.clone()),
                        MeshMaterial3d(haze_mat.clone()),
                        Transform::from_xyz(0.0, -dist, 0.0),
                    ));
                }
            });
        });
    }

    // halo aditivo cruzado em cada lâmpada blinder
    for (entity, blinder) in &blinders {
        let mat = materials.add(additive_mat(glow_tex.clone(), 0.0));
        let idx = blinder.idx;
        commands
            .entity(entity)
            .insert(HaloAttached)
            .with_children(|p| {
                for rot in [0.0f32, PI / 2.0] {
                    p.spawn((
                        BlinderHalo {
                            idx,
                            mat: mat.clone(),
                        },
                        Mesh3d(halo_plane.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::default()
                            .with_rotation(Quat::from_rotation_y(rot)),
                    ));
                }
            });
    }
}

/// Motes derivam devagar ao longo do feixe (fluxo da névoa) com
/// balanço lateral; somem perto da fonte e da ponta via escala.
fn haze_motes(time: Res<Time>, mut motes: Query<(&HazeMote, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (mote, mut tr) in &mut motes {
        let travel = (mote.dist + t * mote.speed * 1.4) % (mote.len * 0.88);
        let dist = 2.0 + travel;
        let cone_r = mote.radius * (dist / mote.len);
        let ang = mote.ang + t * 0.05 * mote.speed;
        let sway = (t * 0.6 + mote.phase).sin() * 0.18;
        tr.translation = Vec3::new(
            ang.cos() * cone_r * mote.rad_frac + sway,
            -dist,
            ang.sin() * cone_r * mote.rad_frac,
        );
        let fade = smooth01(2.0, 7.0, dist)
            * (1.0 - smooth01(mote.len * 0.62, mote.len * 0.90, dist));
        let s = (0.7 + mote.rad_frac) * fade.max(0.001);
        tr.scale = Vec3::splat(s);
    }
}

// ================= diretor: teclas, paleta, gatilhos =================
fn light_director(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut music: ResMut<Music>,
    mut show: ResMut<LightShow>,
    mut field_colors_res: ResMut<FieldColors>,
    mode: Res<ModeState>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let ek = if energy > show.smooth_energy { dt * 14.0 } else { dt * 2.0 }; // 8.2 ataque rapido
    show.smooth_energy += (energy - show.smooth_energy) * ek.min(1.0);

    // presets por tecla
    for (key, idx) in [
        (KeyCode::Digit1, 0usize),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
        (KeyCode::Digit4, 3),
    ] {
        if keys.just_pressed(key) {
            show.preset = idx;
        }
    }
    if keys.just_pressed(KeyCode::KeyC) {
        show.cam_auto = !show.cam_auto;
        show.cam_since_beat = music.beat_total;
    }
    if keys.just_pressed(KeyCode::KeyV) && !show.cam_auto {
        show.cam_shot = (show.cam_shot + 1) % SHOTS.len();
        show.cam_trans = 0.0;
        show.cam_since_beat = music.beat_total;
    }

    // RODADA 5: a paleta NÃO gira aqui. Quem gira o campo por
    // frase é só field_colors; girar nos dois lugares prendia o
    // High em magenta/violeta (2*frase). Aqui só suaviza a troca
    // de preset (teclas 1-4).
    let phrase = (music.bar() / 4).rem_euclid(4) as usize;
    let preset = &PRESETS[show.preset];
    let k = (dt * 9.0).min(1.0); // 8.2 preset assenta no beat
    for i in 0..4 {
        show.palette[i] = mix(show.palette[i], preset.palette[i], k);
    }

    // ---- gatilhos de drop / frase (scheduler lookahead) ----
    if music.fired(CueKind::BlackoutStart) {
        // trava o alvo: a rampa de blackout segue o beat agendado,
        // não a contagem oscilante dos próximos payloads
        show.locked_drop_beat = music.next_drop_target.or(Some(music.beat_total + 2.0));
    }
    if music.fired(CueKind::BarBoundary) {
        show.chase_offset *= 0.5; // chase realinha ao grid
    }
    if music.snare_edge {
        show.chase_offset = (show.chase_offset + 0.125).min(0.5);
    }
    show.snare_env = (show.snare_env * (-dt * 7.0).exp()).max(music.instruments.snare);
    if music.impact_edge && !music.drop_edge {
        // saída do silêncio: explosão sem confete/câmera de drop
        show.impact_beat = music.beat_total;
        show.silence_k = 1.0;
        if now > show.strobe_cooldown_until {
            show.strobe_until_beat = music.beat_total + 2.0;
            show.strobe_cooldown_until = now + 12.0;
        }
    }
    if music.drop_edge {
        show.locked_drop_beat = None;
        show.silence_k = 1.0; // drop saindo do silêncio explode já
        // show de drop dura 4 compassos a partir do impacto
        show.drop_until_beat = music.beat_total + 16.0;
        show.impact_beat = music.beat_total;
        if now > show.fx_cooldown_until {
            show.pending_confetti = true;
            show.fx_cooldown_until = now + 6.0;
        }
        show.co2_until_beat = music.beat_total + 2.0;
        show.co2_cooldown_until_beat = music.beat_total + 16.0;
        if energy > 0.68 && now > show.firework_cooldown_until {
            show.pending_fireworks = true;
            show.firework_cooldown_until = now + 10.0;
        }
        // strobe curto no impacto, com cooldown longo (controlado)
        if now > show.strobe_cooldown_until {
            show.strobe_until_beat = music.beat_total + 4.0;
            show.strobe_cooldown_until = now + 12.0;
        }
        // corte de câmera pro drop
        if show.cam_auto {
            show.cam_shot = if phrase % 2 == 0 { 0 } else { 5 };
            show.cam_trans = 0.0;
            show.cam_since_beat = music.beat_total;
        }
    }
    // ---- dramaturgia: convergência → blackout → explosão ----
    // Com o drop armado (beats_to_drop), o leque fecha entre 8 e 2
    // beats e tudo apaga em rampa suave nos últimos 2 beats; o
    // impacto volta com envelope de explosão de ~2 beats. Sem
    // contagem (Bridge sem cue), nada disso dispara.
    let st_now = show_state(&music, &show);
    let (fc, ac) = field_colors(&show, &music, st_now);
    field_colors_res.field = fc;
    field_colors_res.accent = ac;
    // beats restantes pelo alvo do scheduler (travado a <=2 beats;
    // cue nomeado ou analysis — quem alimentou foi o music.rs)
    if show.locked_drop_beat
        .map(|t| music.beat_total - t > 0.5 || t - music.beat_total > 8.5)
        .unwrap_or(false)
    {
        show.locked_drop_beat = None; // passou ou seek p/ longe
    }
    let remaining = show.locked_drop_beat
        .map(|t| t - music.beat_total)
        .or_else(|| music.drop_beats_remaining());
    show.blackout = match remaining {
        Some(b) if music.playing && st_now != Show::Drop && b > 0.0 && b <= 2.0 => {
            let x = 1.0 - b / 2.0;
            x * x * (3.0 - 2.0 * x)
        }
        _ => 0.0,
    };
    show.pre_drop = match remaining {
        Some(b) if music.playing && st_now != Show::Drop && b > 2.0 && b <= 8.0 => {
            1.0 - (b - 2.0) / 6.0
        }
        _ => 0.0,
    };
    // silêncio em dois estágios (Fase 10): respiro dimma p/ 35%
    // suave (~200 ms), blackout estrutural corta p/ piloto de 3%
    {
        let target = match music.silence_stage { 2 => 0.03, 1 => 0.35, _ => 1.0 };
        let rate = if target < show.silence_k {
            if music.silence_stage >= 2 { 25.0 } else { 5.0 }
        } else { 14.0 };
        show.silence_k += (target - show.silence_k) * (1.0 - (-dt * rate).exp());
    }
    // master: blackout pré-drop x silêncio x mão do DJ
    // (deck_volume modula, filter abafa/abre)
    show.master = (1.0 - 0.97 * show.blackout)
        * show.silence_k
        * music.hand.deck_k()
        * music.hand.filter_k();
    let since_impact = music.beat_total - show.impact_beat;
    show.impact = if music.playing && since_impact >= 0.0 {
        (-since_impact * 1.7).exp()
    } else {
        0.0
    };

    // CO2 também no downbeat de frase (cue do scheduler) com
    // energia alta, sem abusar — e nunca no silêncio
    if music.fired(CueKind::PhraseBoundary)
        && !music.silence
        && energy > 0.82
        && music.beat_total > show.co2_cooldown_until_beat
        && music.playing
    {
        show.co2_until_beat = music.beat_total + 1.5;
        show.co2_cooldown_until_beat = music.beat_total + 32.0;
    }

    // HUD: modo visual + preset + câmera (Fase 7: tecla 5/P alterna)
    let pyr = mode.mode == VisualMode::Pyramid;
    let extra = format!(
        "{} · {} · câmera {}: {}",
        if pyr { "modo Pirâmide (5/P volta)" } else { "modo Festival (5/P pirâmide)" },
        PRESETS[show.preset].name,
        if show.cam_auto { "auto" } else { "manual" },
        if pyr { PYR_SHOT_NAMES[show.cam_shot] } else { SHOT_NAMES[show.cam_shot] }
    );
    if music.hud_extra != extra {
        music.hud_extra = extra;
    }
}

// ================= Fase 10: coreografia de lasers =================
// O laser antigo era um seno contínuo com fase por par (no drop,
// 1 ciclo/beat) + gate rotativo desligando linhas no meio da
// figura + chimbal cintilando tudo: lia como cintilação aleatória,
// não como sincronia (feedback do Gabriel). Agora o laser é
// COREOGRAFIA no grid: figuras geométricas (leque, varredura,
// túnel, X, paralelos, onda, scan) que vivem por segmento de
// compasso/frase travado no beat_total calibrado, trocam em
// fronteira de compasso/frase com morph nos últimos ~0,35-1 beat
// (a figura nova CHEGA formada no downbeat, como o campo de cor),
// e variam por frase (sequência curada + direção/largura por
// segmento: nada igual por 32 beats). Densidade é a figura
// (pares espelhados fixos por padrão/estado), não gate rotativo.
// Intensidade tem envelope musical (ataque no beat, respiro entre
// beats); chimbal só modula brilho ±, nunca move nem cintila.

#[derive(Clone, Copy, PartialEq)]
enum LaserPattern {
    Fan,
    Sweep,
    Tunnel,
    CrossX,
    Parallel,
    Wave,
    Scan,
}

struct LaserFigure {
    target: Vec3,
    /// 0 = fora da figura (apagado de verdade), 1 = na figura.
    gate: f32,
    /// Multiplicador de intensidade próprio do padrão (pulso dos
    /// paralelos, brilho viajante da onda); 1 nos demais.
    pulse: f32,
}

/// (duração do segmento em beats, morph antes da fronteira,
/// sequência de padrões). Groove/breakdown trocam por frase
/// (16 beats), high a cada 2 compassos, buildup/drop a cada
/// compasso — a troca acelera com a energia, sempre no grid.
fn laser_segment(st: Show) -> (f32, f32, &'static [LaserPattern]) {
    use LaserPattern::*;
    match st {
        Show::Idle => (32.0, 2.0, &[Scan, Fan]),
        Show::Low => (16.0, 1.0, &[Scan, Fan, Sweep, Fan]),
        Show::Breakdown => (16.0, 1.0, &[Scan, Fan, Scan, Tunnel]),
        Show::Groove => (16.0, 0.5, &[Fan, CrossX, Sweep, Parallel]),
        Show::Buildup => (
            4.0,
            0.35,
            &[Fan, CrossX, Sweep, Tunnel, Fan, Wave, CrossX, Parallel],
        ),
        Show::High => (8.0, 0.5, &[CrossX, Fan, Wave, Sweep, Tunnel, Parallel]),
        Show::Drop => (
            4.0,
            0.35,
            &[Parallel, CrossX, Fan, Sweep, Tunnel, Wave, CrossX, Fan],
        ),
    }
}

/// Pares espelhados ativos na figura (pair 0 = externo, 5 =
/// interno). Groove contido (2 pares = 4 linhas elegantes),
/// breakdown com scan mais presente mas dim, drop explosivo mas
/// legível (4 pares = 8 linhas numa figura só, sem sopa). O túnel
/// usa os 6 pares (anel) com gate reduzido por linha. Buildup
/// ganha o 4º par na segunda metade da frase, no grid.
fn laser_pairs(st: Show, seg: i64, pat: LaserPattern) -> usize {
    if pat == LaserPattern::Tunnel {
        return 6;
    }
    match st {
        Show::Idle | Show::Low => 2,
        Show::Breakdown => 3,
        Show::Groove => {
            if pat == LaserPattern::Wave {
                3
            } else {
                2
            }
        }
        Show::Buildup => {
            if seg.rem_euclid(4) >= 2 {
                4
            } else {
                3
            }
        }
        Show::High => 3,
        Show::Drop => 4,
    }
}

fn laser_pair_active(pairs: usize, pair: usize) -> bool {
    match pairs {
        2 => pair == 0 || pair == 3,
        3 => pair % 2 == 0, // 0, 2, 4: espaçamento uniforme
        4 => matches!(pair, 0 | 2 | 3 | 5),
        _ => true,
    }
}

/// Período do movimento interno do padrão, em beats: lento e
/// preciso no groove/breakdown, 1-2 compassos no drop/buildup.
fn laser_period(pat: LaserPattern, st: Show) -> f32 {
    use LaserPattern::*;
    match (pat, st) {
        (Fan, Show::Drop | Show::Buildup) => 4.0,
        (Fan, Show::High) => 8.0,
        (Fan, Show::Groove) => 8.0, // abre em 1 compasso, fecha em 1
        (Fan, _) => 32.0,           // frase inteira abrindo/fechando
        (Sweep, Show::Drop | Show::Buildup) => 4.0,
        (Sweep, Show::High) => 8.0,
        (Sweep, Show::Groove) => 16.0,
        (Sweep, _) => 32.0,
        (CrossX, Show::Drop | Show::Buildup) => 4.0,
        (CrossX, Show::High) => 8.0,
        (CrossX, _) => 16.0,
        (Wave, Show::Drop | Show::Buildup) => 2.0,
        (Wave, _) => 4.0,
        (Tunnel, Show::Drop | Show::Buildup) => 16.0, // 1/4 de volta/compasso
        (Tunnel, Show::High) => 32.0,
        (Tunnel, _) => 64.0,
        (Scan, _) => 32.0,
        (Parallel, _) => 32.0,
    }
}

/// Uma figura num instante do segmento. `local` é beats desde o
/// início do segmento (pode ser levemente negativo no morph de
/// entrada, p/ a figura já vir se formando). Toda variação é
/// função determinística do segmento: direção espelha a cada 2
/// segmentos e largura/profundidade variam por hash do segmento,
/// então a mesma figura nunca volta igual dentro de 32 beats.
#[allow(clippy::too_many_arguments)]
fn laser_pattern_figure(
    pat: LaserPattern,
    st: Show,
    energy: f32,
    depth: f32,
    seg: i64,
    local: f32,
    idx: usize,
    u: f32,
    pair: usize,
) -> LaserFigure {
    use LaserPattern::*;
    let amp = match st {
        Show::Idle => 0.50,
        Show::Low => 0.60,
        Show::Breakdown => 0.70,
        Show::Groove => 0.85,
        Show::Buildup => 0.80 + energy * 0.45,
        Show::High => 1.00,
        Show::Drop => 1.10,
    };
    let dir = if seg.rem_euclid(4) >= 2 { -1.0 } else { 1.0 };
    let width_var = 0.92 + 0.16 * hash01(seg as f32 * 3.71 + 1.3);
    let zbase = depth + 10.0 + (hash01(seg as f32 * 7.13 + 4.1) - 0.5) * 4.0;
    let period = laser_period(pat, st);
    let phase = local.rem_euclid(1.0);
    let beat_env = (-phase * 5.5).exp(); // ataque no beat calibrado
    let pairs = laser_pairs(st, seg, pat);
    let mut gate = if laser_pair_active(pairs, pair) { 1.0 } else { 0.0 };
    let mut pulse = 1.0;
    let target = match pat {
        Fan => {
            // leque: aberto no downbeat do ciclo, fecha no meio,
            // reabre no próximo — largura é o gesto, simétrico
            let open = 0.5 + 0.5 * (local / period * PI * 2.0).cos();
            let w = (3.0 + (30.0 * amp * width_var - 3.0) * open) * u;
            Vec3::new(
                w,
                9.0 + (1.7 - 9.0) * open, // fechado: estrela alta; aberto: na pista
                2.0 + (zbase + u.abs() * 4.0 - 2.0) * open,
            )
        }
        Sweep => {
            // varredura lateral: o leque inteiro translada junto,
            // extremo num lado no downbeat, no outro meio ciclo
            let off = dir * 13.0 * amp * (local / period * PI * 2.0).cos();
            Vec3::new(
                u * 19.0 * amp * width_var + off,
                2.2 + (1.0 - u.abs()) * 2.0,
                zbase + u.abs() * 3.0,
            )
        }
        Tunnel => {
            // anel sobre a pista girando devagar no grid; o raio
            // respira no kick (expande no beat, recolhe entre)
            gate *= 0.80; // 12 linhas: cada uma um pouco mais dim
            let punch = match st {
                Show::Drop | Show::Buildup => 0.16,
                Show::High => 0.12,
                _ => 0.05,
            };
            let r = 10.5 * amp * width_var * (1.0 - punch + punch * beat_env);
            let th = idx as f32 / 12.0 * PI * 2.0
                + dir * (local / period) * PI * 2.0
                + seg as f32 * 0.7;
            Vec3::new(
                th.cos() * r * 1.35,
                8.5 + th.sin() * r * 0.62,
                zbase + 8.0,
            )
        }
        CrossX => {
            // tesoura: X simétrico abrindo/fechando devagar; o
            // cruzamento fica alto e fundo (inner mais alto/fundo)
            let w = 25.0 * amp * width_var
                * (0.72 + 0.28 * (local / period * PI * 2.0).cos());
            Vec3::new(
                -u * w,
                1.7 + (1.0 - u.abs()) * 3.5,
                zbase + (1.0 - u.abs()) * 6.0 - u.abs() * 2.0,
            )
        }
        Parallel => {
            // paralelos quase parados (deriva lentíssima); quem
            // fala é o pulso: ataque no kick, respiro fundo entre
            // beats, pares alternando ênfase a cada beat no
            // high/drop — tudo travado no grid, nada cintila
            let floor_p = match st {
                Show::Drop => 0.38,
                Show::High | Show::Buildup => 0.50,
                _ => 0.65,
            };
            pulse = floor_p + (1.0 - floor_p) * beat_env.powf(1.4);
            if matches!(st, Show::Drop | Show::High) {
                let beat = local.floor() as i64;
                if (pair as i64 + beat).rem_euclid(2) == 1 {
                    pulse *= 0.55;
                }
            }
            Vec3::new(
                u * 22.0 * amp * width_var
                    + dir * 2.0 * (local / period * PI * 2.0).sin(),
                2.0,
                zbase + 4.0,
            )
        }
        Wave => {
            // onda viajante pelos pares, velocidade travada em
            // subdivisão do beat (período 2-4 beats): fase por par
            // é coreografia porque o relógio é o grid
            let w = (local / period * PI * 2.0) - pair as f32 * 1.05;
            pulse = 0.80 + 0.30 * w.sin().max(0.0);
            Vec3::new(
                u * 21.0 * amp * width_var + dir * 7.0 * amp * w.sin(),
                2.5 + 1.8 * (w + PI / 2.0).sin(),
                zbase + 2.0,
            )
        }
        Scan => {
            // scan lento do breakdown: feixe estreito e baixo
            // varrendo a pista de um lado ao outro por frase
            let off = dir * 16.0 * (local / period * PI * 2.0).cos();
            Vec3::new(u * 9.0 * width_var + off, 2.4, zbase + 6.0)
        }
    };
    LaserFigure { target, gate, pulse }
}

/// Figura no tempo musical `mt`, com morph p/ a figura do próximo
/// segmento nos últimos beats antes da fronteira: alvo, gate e
/// pulso interpolam e a figura nova pousa formada no downbeat.
fn laser_figure_at(
    st: Show,
    energy: f32,
    depth: f32,
    mt: f32,
    idx: usize,
    u: f32,
    pair: usize,
) -> LaserFigure {
    let (len, morph, seq) = laser_segment(st);
    let seg = (mt / len).floor() as i64;
    let local = mt - seg as f32 * len;
    let pat = seq[seg.rem_euclid(seq.len() as i64) as usize];
    let cur = laser_pattern_figure(pat, st, energy, depth, seg, local, idx, u, pair);
    if local <= len - morph {
        return cur;
    }
    let next_pat = seq[(seg + 1).rem_euclid(seq.len() as i64) as usize];
    let next = laser_pattern_figure(
        next_pat,
        st,
        energy,
        depth,
        seg + 1,
        local - len,
        idx,
        u,
        pair,
    );
    let k = smooth01(len - morph, len, local);
    LaserFigure {
        target: cur.target.lerp(next.target, k),
        gate: cur.gate + (next.gate - cur.gate) * k,
        pulse: cur.pulse + (next.pulse - cur.pulse) * k,
    }
}

// ================= feixes + lasers =================
fn beams_and_lasers(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    mode: Res<ModeState>,
    mut beams: Query<
        (&BeamPivot, &mut Transform),
        (Without<LaserPivot>, Without<BeamSpot>, Without<LaserSpot>),
    >,
    mut lasers: Query<
        (&LaserPivot, &mut Transform),
        (Without<BeamPivot>, Without<BeamSpot>, Without<LaserSpot>),
    >,
    vol_beams: Query<&VolBeam>,
    mut spots: Query<(&BeamSpot, &mut Transform, &mut Visibility), Without<LaserSpot>>,
    mut laser_spots: Query<(&LaserSpot, &mut Transform, &mut Visibility), Without<BeamSpot>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let mt = music.beat_total; // tempo musical (beats)
    let st = show_state(&music, &show);
    let energy = show.smooth_energy;
    let preset = &PRESETS[show.preset];
    let kick = kick_env(&music);
    // silêncio: feixes/lasers APAGADOS (não piloto) nos dois modos
    let rig_k = if mode.mode == VisualMode::Pyramid || music.silence { 0.0 } else { 1.0 };
    let kick_i = music.instruments.kick;
    let hat_i = music.instruments.hat;

    // parâmetros por estado (rodada 3, mira em alvo):
    // (taxa do sweep em ciclos/beat, spread = |tx| do feixe externo
    // no lado oposto, depth = z médio do alvo na pista, sweep_amp =
    // translação lateral do leque, intensidade). Spread/depth
    // grandes = diagonais longas cruzando a cena (Alive 2007);
    // idle/low recolhem o leque sem voltar a vertical paralelo.
    let (rate, spread, depth, sweep_amp, beam_k) = match st {
        Show::Idle => (0.06, 9.0, -4.0, 2.0, 0.42),
        Show::Low | Show::Breakdown => (0.125, 14.0, -1.0, 3.0, 0.60),
        Show::Groove => (0.25, 18.0, 2.0, 5.0, 1.00),
        Show::Buildup => (
            0.25 + energy * 0.55,
            17.0 + energy * 7.0,
            1.0 + energy * 5.0,
            4.0 + energy * 3.0,
            // rodada 4: teto do buildup -12% (era 1.10 + 1.00e);
            // ângulos/spread intactos — quem corta a placa é a
            // largura/alfa dos cones, não recolher o leque
            0.88 + energy * 0.62,
        ),
        Show::High => (0.50, 22.0, 6.0, 7.0, 1.32),
        Show::Drop => (0.50, 24.0, 8.0, 8.0, 1.58),
    };
    // blackout apaga, impacto explode (pré-drop fecha o leque na mira)
    let master = show.master;
    let impact = show.impact;
    let beam_k = beam_k * master * (1.0 + 1.0 * impact); // rodada 4: impacto 1.5 -> 1.0 (soft_k já satura)
    let (field, accent) = field_colors(&show, &music, st);
    let rate = rate * preset.beam_rate;
    // no drop o leque espelha a cada compasso com whip rápido nos
    // primeiros 0.6 beats (cue de frase, sem teleporte): flip vai
    // de -cur a cur em smoothstep a partir do downbeat.
    let flip = if st == Show::Drop {
        let cur = if music.bar().rem_euclid(2) == 1 { -1.0 } else { 1.0 };
        let bar_phase = mt.rem_euclid(4.0);
        -cur + 2.0 * cur * smooth01(0.0, 0.6, bar_phase)
    } else {
        1.0
    };
    let color_k = (dt * 11.0).min(1.0); // cor assenta rápido após o beat
    // RODADA 5 — quantidade de feixes: subconjunto rotativo
    // simétrico (density = fração média acesa dos 26; o resto é
    // zero, sem hotspot/lente). Período em beats: o subconjunto
    // anda a cada compasso no buildup/drop, a cada 2 no groove/
    // high, devagar no idle/low. É isto, mais que intensidade,
    // que desfaz a sopa: menos cones somando no bloom.
    let (beam_density, beam_period) = match st {
        Show::Idle => (0.16, 16.0),
        Show::Low | Show::Breakdown => (0.22, 16.0),
        Show::Groove => (0.30, 8.0),
        Show::Buildup => (0.38, 4.0),
        Show::High => (0.42, 8.0),
        Show::Drop => (0.50, 4.0),
    };
    // estado por feixe p/ aplicar na volumetria/hotspots:
    // (cor, intensidade, posição da fonte, direção, fileira)
    let mut beam_state: [([f32; 3], f32, Vec3, Vec3, u8); 26] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y, 0); 26];

    for (beam, mut tr) in &mut beams {
        // MIRA EM ALVO (rodada 3): u = posição normalizada da
        // fixture na fileira (-1..1, simétrica por construção);
        // o alvo fica do lado OPOSTO (tx = -u*spread) e fundo na
        // pista (tz = depth), então todo feixe nasce diagonal e os
        // pares espelhados cruzam em X sobre a multidão — nunca
        // vertical paralelo. Variação (profundidade/altura/fase) é
        // por PAR espelhado (pair = |x| quantizado): leque simétrico
        // mas não metronômico. O sweep translada o leque inteiro
        // (mesmo sinal nos dois lados = ponto de cruzamento anda),
        // sem desfazer o X: spread >> sweep_amp em high/drop.
        let pos = tr.translation;
        let u = match beam.row {
            0 => pos.x / 22.0,
            1 => pos.x / 25.0,
            _ => pos.x / 21.0,
        }
        .clamp(-1.0, 1.0);
        let pair = (pos.x.abs() * 0.25).round();
        let stagger = hash01(pair * 13.7 + beam.row as f32 * 7.3) - 0.5; // -0.5..0.5
        let phase = pair * 0.55 + beam.row as f32 * 1.7;
        let sweep = (mt * PI * rate * 2.0 + phase).sin() * sweep_amp
            + (t * 0.30 + beam.phase).sin() * 1.2; // deriva idle
        let breathe = (mt * PI * rate * 2.0 + phase).cos() * 2.5;
        let mut target = match beam.row {
            // truss: cruzamento principal sobre a pista
            0 => Vec3::new(
                flip * (-u * spread + sweep),
                1.2 + (stagger + 0.5) * 2.0,
                depth + stagger * 14.0 - u.abs() * 7.0 + breathe,
            ),
            // torres: X mais largo e mais fundo, por cima do truss
            1 => Vec3::new(
                flip * (-u * spread * 1.12 + sweep),
                2.2 + (stagger + 0.5) * 2.0,
                depth + 5.0 + stagger * 12.0 - u.abs() * 6.0 + breathe,
            ),
            // chão: leque pra cima e pra fora, inclinado sobre a
            // multidão (silhueta contra os feixes), nunca vertical
            _ => Vec3::new(
                u * spread * 0.95 + sweep * 0.6,
                30.0 + (stagger + 0.5) * 10.0,
                -4.0 + depth * 0.35 + stagger * 6.0,
            ),
        };
        // pré-drop: o leque converge antes do blackout — rodada 4:
        // p/ um leque ESTREITO espalhado (u*6, alturas por par), não
        // p/ um ponto único: 26 cones no mesmo alvo somavam o blob
        // branco-rosa que apagava o palco na foto iter3. Lerp
        // 0.8 -> 0.45: fecha visivelmente sem empilhar aditivo.
        if show.pre_drop > 0.0 {
            let center = Vec3::new(u * 6.0, 8.0 + stagger * 4.0, 4.0);
            // rodada 5: 0.45 -> 0.30 (convergência sem estrela
            // central somando tudo no meio do quadro)
            target = target.lerp(center, show.pre_drop * 0.30);
        }
        let dir = (target - pos).normalize();
        tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, dir);

        // campo monocromático estrito (rodada 3): todos na cor do
        // momento, só um gradiente mínimo pro acento nas pontas do
        // leque (sem feixe em acento puro) e um toque de branco no
        // pico do kick do drop — 0.10, não 0.38 (era o pastel).
        // rodada 5: campo estrito; Fase 9: crossfader desloca o
        // gradiente campo->acento p/ o lado do deck audível
        let grad = (u.abs() * 0.03 + music.hand.gradient(u)).clamp(0.0, 0.9);
        let mut c = mix(field, accent, grad);
        if st == Show::Drop && beam.idx % 3 == 0 {
            c = mix(c, [1.0, 0.98, 0.95], kick * kick * kick * 0.05);
        }
        // slot por par espelhado + fileira (golden ratio espalha
        // os slots): os dois lados do leque acendem juntos
        let slot = (pair * 0.381_966 + beam.row as f32 * 0.618_034).fract();
        let gate = rotating_gate(slot, mt, beam_period, beam_density);
        let row_k = if beam.row == 2 && !matches!(st, Show::High | Show::Drop) {
            0.35
        } else {
            1.0
        };
        // kick do instrumento reforça o envelope do grid
        let k = beam_k * rig_k * gate * row_k * (0.78 + 0.30 * kick + 0.35 * kick_i);
        if beam.idx < 26 {
            beam_state[beam.idx] = (c, k, pos, dir, beam.row);
        }
    }

    // ---- volumetria: 3 camadas aditivas + lente + haze ----
    for vol in &vol_beams {
        let (c, k, _, _, _) = beam_state[vol.idx.min(25)];
        let ks = soft_k(k); // joelho: drop/impacto sem clip pastel
        let kn = (ks / 2.2).clamp(0.0, 1.0);
        // cor pura do campo nas 3 camadas; só o núcleo esquenta um
        // fio (0.10) — o centro quente vem do HDR, não de branco
        let layer_colors = [c, mix(c, [1.0, 0.98, 0.95], 0.04), mix(c, [1.0, 0.98, 0.95], 0.10)];
        for layer in 0..3 {
            set_additive(
                &mut materials,
                &vol.layer_mats[layer],
                layer_colors[layer],
                BEAM_LAYER_HDR[layer] * ks,
                BEAM_LAYER_ALPHA[layer] * (0.45 + 0.55 * kn), // rodada 5: piso menor ainda
                color_k,
            );
        }
        // lente HDR na cor do campo (halação colorida no bloom, não
        // bola branca); proporcional a ks, apaga junto no blackout
        set_additive(
            &mut materials,
            &vol.lens_mat,
            mix(c, [1.0, 0.97, 0.92], 0.10),
            0.85 * ks,
            0.38,
            color_k,
        );
        // motes: é AQUI que a névoa pega cor (dentro do cone);
        // corte moderado p/ não somar com o cone já recalibrado
        set_additive(
            &mut materials,
            &vol.haze_mat,
            c,
            0.30 * ks,
            0.07 * (0.50 + 0.50 * kn),
            color_k,
        );
    }

    // ---- hotspot projetado + streak de reflexo no chão ----
    for (spot, mut tr, mut vis) in &mut spots {
        let (c, k, pos, dir, row) = beam_state[spot.idx.min(25)];
        let ks = soft_k(k);
        let kn = (ks / 2.2).clamp(0.0, 1.0);
        if spot.kind == 1 && row == 2 {
            *vis = Visibility::Hidden; // feixe de chão: sem streak
            continue;
        }
        // interseção do eixo do feixe com o plano do alvo
        // gobo na altura das cabeças: pool legível sobre a multidão
        let target_y = if spot.kind == 0 { 1.45 } else { 0.075 };
        let (hit, dist, elong) = if dir.y < -0.08 {
            let d = (target_y - pos.y) / dir.y;
            (
                pos + dir * d,
                d,
                (1.0 / (-dir.y)).clamp(1.0, 2.6),
            )
        } else {
            // feixe pra cima (fileira do chão): pool na base da fixture
            (Vec3::new(pos.x, target_y, pos.z), 14.0, 1.0)
        };
        // some suave fora da pista em vez de pop
        let edge = smooth01(46.0, 38.0, hit.x.abs())
            * smooth01(40.0, 32.0, hit.z.abs());
        let dist_f = (26.0 / dist.max(1.0)).clamp(0.45, 1.25);
        let (radius, _) = BEAM_GEOM[(row as usize).min(2)];
        // rodada 4: era radius*(0.85 + dist*0.075) = raio ~14m a
        // 40m de distância (diâmetro 28m x26 feixes = pista rosa).
        // Agora ~2.6m a 40m: pool do tamanho da pegada do feixe,
        // gobo legível sobre as cabeças sem lavar o chão inteiro.
        let spot_r = radius * (0.32 + dist * 0.016);
        if spot.kind == 0 {
            // gobo projetado: elipse alongada na direção do feixe,
            // com oscilação lenta de rotação (gobo girando)
            let azimuth = dir.x.atan2(dir.z);
            let spin = (t * 0.35 + spot.idx as f32 * 1.7).sin() * 0.6;
            tr.translation = Vec3::new(hit.x, target_y, hit.z);
            tr.rotation = Quat::from_rotation_y(azimuth + spin);
            tr.scale = Vec3::new(spot_r * 2.0, 1.0, spot_r * 2.0 * elong);
            set_additive(
                &mut materials,
                &spot.mat,
                c,
                0.55 * ks * dist_f,
                SPOT_ALPHA * (0.50 + 0.50 * kn) * edge,
                color_k,
            );
        } else {
            // reflexo no piso: mancha alongada do hotspot em direção
            // ao público (+z), como piso brilhante/molhado
            let len = spot_r * 2.6; // rodada 4: era 3.4
            tr.translation = Vec3::new(hit.x, target_y, hit.z + len * 0.32);
            tr.rotation = Quat::IDENTITY;
            tr.scale = Vec3::new(spot_r * 1.1, 1.0, len);
            set_additive(
                &mut materials,
                &spot.mat,
                c,
                0.35 * ks * dist_f,
                STREAK_ALPHA * (0.50 + 0.50 * kn) * edge,
                color_k,
            );
        }
        *vis = if edge > 0.01 && k > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    // ---- lasers: coreografia no grid (Fase 10) ----
    // Figuras por segmento de compasso/frase (laser_figure_at),
    // envelope musical com respiro entre beats e chimbal só como
    // modulação ± de brilho. Densidade/intensidade por estado:
    // groove contido (4 linhas), breakdown scan dim e presente,
    // buildup trocando de figura a cada compasso e abrindo com a
    // energia, drop 8 linhas numa figura legível por compasso.
    // (laser_k base, piso do envelope entre beats)
    let (laser_k, env_floor) = match st {
        Show::Idle => (0.10, 0.85),
        Show::Low => (0.16, 0.80),
        Show::Breakdown => (0.26, 0.78),
        Show::Groove => (0.48, 0.55),
        Show::Buildup => (0.36 + energy * 0.40, 0.62 - energy * 0.25),
        Show::High => (0.72, 0.45),
        Show::Drop => (0.90, 0.34),
    };
    // sem música o beat_total congela: deriva ambiente lenta só
    // p/ o idle não virar foto; tocando, o relógio é o grid
    let laser_mt = if music.playing { mt } else { t * 0.30 };
    let (seg_len, _, _) = laser_segment(st);
    let laser_seg = (laser_mt / seg_len).floor() as i64;
    // dramaturgia de frase: buildup cresce dentro da frase, drop
    // pousa mais forte no 1º compasso e no último (do acento)
    let phrase_k = match st {
        Show::Buildup => 0.90 + 0.10 * laser_seg.rem_euclid(4) as f32,
        Show::Drop => match laser_seg.rem_euclid(4) {
            0 => 1.05,
            3 => 1.12,
            _ => 1.0,
        },
        _ => 1.0,
    };
    // envelope: ataque instantâneo no beat calibrado, respiro até
    // o piso do estado; kick do instrumento reforça, chimbal só
    // tinge o brilho ±10% (nunca cintila nem move a figura)
    let env = env_floor + (1.0 - env_floor) * kick.powf(1.3);
    let hat_k = 1.0 + 0.14 * (hat_i - 0.30);
    let laser_k = laser_k * preset.laser_k * master * (1.0 + 0.7 * impact)
        * phrase_k * env * (0.90 + 0.25 * kick_i) * hat_k
        * music.hand.eq_high_k();
    // (cor, intensidade, posição, direção) por laser p/ o impacto
    let mut laser_state: [([f32; 3], f32, Vec3, Vec3); 12] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y); 12];
    for (laser, mut tr) in &mut lasers {
        let pos = tr.translation;
        let u = (pos.x / 22.0).clamp(-1.0, 1.0);
        let pair = laser.idx.min(11 - laser.idx);
        let fig = laser_figure_at(st, energy, depth, laser_mt, laser.idx, u, pair);
        let mut target = fig.target;
        // pré-drop: a figura converge p/ uma estrela estreita
        // sobre a pista antes do blackout (master apaga no fim)
        if show.pre_drop > 0.0 {
            target = target.lerp(
                Vec3::new(u * 3.0, 7.0, 4.0),
                show.pre_drop * 0.85,
            );
        }
        let dir = (target - pos).normalize();
        tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, dir);
        // cor do campo do momento; gradiente do crossfader tinge
        // o lado audível e o par externo ganha o acento só no
        // compasso de acento (último da frase no drop/buildup,
        // segunda metade da frase no high) — pousa no downbeat
        let accent_k = match st {
            Show::Drop if laser_seg.rem_euclid(4) == 3 => match pair {
                0 => 1.0,
                1 => 0.35,
                _ => 0.0,
            },
            Show::Buildup if laser_seg.rem_euclid(4) == 3 && pair == 0 => 0.55,
            Show::High if laser_seg.rem_euclid(2) == 1 && pair == 0 => 0.60,
            _ => 0.0,
        };
        let c = mix(
            field,
            accent,
            (music.hand.gradient(u) * 0.8 + accent_k).clamp(0.0, 1.0),
        );
        // silêncio: rig_k = 0 apaga de verdade (sem piloto)
        let k = laser_k * rig_k * fig.gate * fig.pulse;
        let ks = soft_k(k);
        let kn = ks.clamp(0.0, 1.4);
        // núcleo fino saturado + glow de dispersão. RODADA 6:
        // produto HDR x alfa do núcleo 0.525 -> 0.336 (-36%:
        // HDR 1.25 -> 1.05, alfa 0.42 -> 0.32), do glow
        // 0.014 -> 0.0077 (-45%: 0.28/0.05 -> 0.22/0.035) e da
        // lente ~-31% (0.80/0.45 -> 0.65/0.38) — discreto, a
        // linha lê pela saturação; bloom só no pico do drop
        set_additive(&mut materials, &laser.mat, c, 1.05 * ks, 0.32 * kn, color_k);
        set_additive(
            &mut materials,
            &laser.glow_mat,
            c,
            0.22 * ks,
            0.035 * kn,
            color_k,
        );
        set_additive(
            &mut materials,
            &laser.lens_mat,
            mix(c, [1.0, 1.0, 1.0], 0.10),
            0.65 * ks,
            0.38,
            color_k,
        );
        if laser.idx < 12 {
            laser_state[laser.idx] = (c, k, pos, dir);
        }
    }
    // ponto de impacto do laser (na altura da multidão)
    for (spot, mut tr, mut vis) in &mut laser_spots {
        let (c, k, pos, dir) = laser_state[spot.idx.min(11)];
        if dir.y >= -0.08 || k < 0.03 {
            *vis = Visibility::Hidden;
            continue;
        }
        let d = (1.7 - pos.y) / dir.y;
        let hit = pos + dir * d;
        let edge = smooth01(46.0, 38.0, hit.x.abs())
            * smooth01(40.0, 32.0, hit.z.abs());
        tr.translation = Vec3::new(hit.x, 1.7, hit.z);
        set_additive(
            &mut materials,
            &spot.mat,
            c,
            0.50 * soft_k(k), // rodada 6: era 0.65
            0.12 * soft_k(k).clamp(0.0, 1.4) * edge, // era 0.16
            color_k,
        );
        *vis = if edge > 0.01 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

// ================= chase LED + blinders + wash =================
fn led_chase_and_blinders(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    mode: Res<ModeState>,
    leds: Query<&LedPulseMat>,
    blinders: Query<&BlinderMat>,
    halos: Query<&BlinderHalo>,
    pools: Query<&WashPool>,
    mut haze_layers: Query<(&HazeLayer, &mut Transform)>,
    mut wash: Query<(&WashLight, &mut PointLight)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let st = show_state(&music, &show);
    let energy = show.smooth_energy;
    let preset = &PRESETS[show.preset];
    let kick = kick_env(&music);
    let mt = music.beat_total;

    let subdiv = match st {
        Show::Breakdown | Show::Low | Show::Idle => preset.chase_subdiv * 0.5,
        Show::Drop => preset.chase_subdiv * 2.0,
        _ => preset.chase_subdiv,
    };
    // rodada 4: chase ~-15/-20% — LED protagonista sem clipar a
    // estrutura do palco pra placa magenta (foto iter3)
    // rodada 5: chase outro -35% — estrutura do palco legível
    // atrás do LED, não placa da cor do campo
    let chase_k = match st {
        Show::Idle => 0.30,
        Show::Low | Show::Breakdown => 0.45,
        Show::Groove => 0.75,
        Show::Buildup => 0.70 + energy * 0.40,
        Show::High => 1.00,
        Show::Drop => 1.25,
    };
    let master = show.master;
    let impact = show.impact;
    let chase_k = chase_k * master * (1.0 + 0.6 * impact);
    let (field, accent) = field_colors(&show, &music, st);
    // fase do chase: congela no silêncio (music.chase_beat) e
    // avança a cada snare (show.chase_offset)
    let chase_mt = music.chase_beat + show.chase_offset;
    let bass_i = music.instruments.bass;
    let eq_low_k = music.hand.eq_low_k();

    for led in &leds {
        // onda do chase: pico quando a subdivisão passa pela posição
        let pos = (chase_mt * subdiv - led.order * 0.25).fract();
        let wave = (1.0 - pos).powi(3);
        if let Some(mut m) = materials.get_mut(&led.mat) {
            match led.kind {
                0 => {
                    // painel da torre: campo monocromático, acento
                    // esparso, onda do chase em brilho (não em cor)
                    let c = if (led.order as usize) % 7 == 6 {
                        accent
                    } else {
                        field
                    };
                    // snare pulsa os painéis junto da onda do chase
                    let k = (0.35 + 1.4 * wave) * chase_k + 0.25 * kick * master
                        + 0.80 * show.snare_env * master;
                    m.emissive = emissive(c, k); // 8.2: ataque no beat, sem lerp (~70 ms de atraso)
                }
                1 => {
                    // asa: textura rola em subdivisões + tinte do campo
                    m.uv_transform.translation.y =
                        (chase_mt * subdiv * 0.25 + led.order * 0.13).fract();
                    let c = mix([1.0, 1.0, 1.0], field, 0.82); // rodada 3: asa na cor do campo, não pastel
                    // bass sustentado pulsa as asas; eq_low baixo
                    // (kill de grave na mão) recolhe asas junto
                    let k = (0.50 + 0.55 * wave) * chase_k
                        * (0.65 + 0.75 * bass_i) * eq_low_k.clamp(0.15, 1.20);
                    m.emissive = emissive(c, 0.28 * k); // asa contida: fundo, nao protagonista
                }
                _ => {
                    // faixa da plataforma: cue de kick no campo,
                    // acento só no último beat do compasso
                    let c = if music.beat_in_bar() == 3 { accent } else { field };
                    let k = 0.55 * master + 1.7 * kick * chase_k; // rodada 5: era 0.9 + 3.0
                    m.emissive = emissive(c, k);
                }
            }
        }
    }

    // blinders + strobe controlado
    let strobe_on = mt < show.strobe_until_beat && music.playing && !music.silence;
    let strobe_wave = if strobe_on && (mt * 2.0).fract() < 0.5 {
        1.0
    } else {
        0.0
    };
    // rodada 4: base do buildup -28% no teto (era 1.25 + 1.7e);
    // blinder acende a cena, não apaga o palco atrás dele
    // rodada 5: base outro -40% (quantidade também: ver alt)
    let blinder_base = match st {
        Show::Idle => 0.18,
        Show::Low | Show::Breakdown => 0.33,
        Show::Groove => 0.70,
        Show::Buildup => 0.65 + energy * 0.60,
        Show::High => 1.00,
        Show::Drop => 1.35,
    };
    // (intensidade, cor) por blinder p/ o halo acompanhar
    let mut blinder_state: [(f32, [f32; 3]); 40] = [(0.0, [1.0, 0.96, 0.90]); 40];
    for b in &blinders {
        // rodada 5: metade das lâmpadas alterna a cada beat em
        // groove/buildup/high/drop (antes só no drop) — menos
        // lâmpadas acesas juntas somando no bloom
        let alt = if matches!(st, Show::Groove | Show::Buildup | Show::High | Show::Drop)
            && (b.idx + music.beat_in_bar() as usize) % 2 == 1
        {
            0.15
        } else {
            1.0
        };
        // pico HDR no kick (halação), vale quase apagado: contraste
        // é o que faz o blinder parecer lâmpada de verdade
        // rodada 4: envelope (0.16 + 2.7) -> (0.10 + 1.85): pico
        // no buildup ~7.9 -> ~3.9 HDR, ainda bem acima do bloom
        // kick do instrumento reforça o envelope; eq_low baixo
        // recolhe os blinders (a mão matou o grave, a luz obedece)
        let mut k = blinder_base * alt
            * (0.08 + 0.85 * kick.powf(1.8) + 0.65 * music.instruments.kick.powf(1.5))
            * master * eq_low_k.clamp(0.20, 1.15);
        if strobe_on {
            k = if strobe_wave > 0.0 {
                2.4 * preset.strobe_k * master // rodada 5: era 4.2
            } else {
                0.05
            };
        }
        // explosão do impacto: todas as lâmpadas juntas, sem
        // alternar (silence_k segura o piloto no blackout)
        k += 1.6 * impact * show.silence_k;
        // branco quente; no breakdown puxa pra cor do campo
        let c = if st == Show::Breakdown || st == Show::Low {
            mix([1.0, 0.92, 0.80], field, 0.45)
        } else {
            [1.0, 0.96, 0.90]
        };
        if let Some(mut m) = materials.get_mut(&b.mat) {
            m.emissive = emissive(c, k);
        }
        if b.idx < 40 {
            blinder_state[b.idx] = (k, c);
        }
    }
    // halo aditivo: cresce com o pico, some no vale (sem cartoon:
    // alfa baixo, textura radial suave, bloom completa)
    for halo in &halos {
        let (k, c) = blinder_state[halo.idx.min(39)];
        // rodada 4: produto HDR x alfa do halo -83% no pico do
        // buildup (2.72 -> 0.47) + plano 5.6 -> 4.2m: o bloom da
        // lâmpada (emissive ~3.9) já faz a halação; o halo cruzado
        // era o véu branco-rosa sobre o palco inteiro
        set_additive(
            &mut materials,
            &halo.mat,
            c,
            0.30 * k, // rodada 5: produto do halo ~-72% no mesmo k
            (0.045 * k).min(0.11),
            (dt * 18.0).min(1.0),
        );
    }

    // wash monocromático seletivo (rodada 3): base ~35% menor que
    // a rodada 2 — quem cria o gradiente é a POSIÇÃO (key na frente
    // z=-8, rim atrás z=36), não intensidade bruta clareando todo
    // mundo igual. Frente tingida saturada, fundo em silhueta+rim.
    // rodada 4: wash_base -44% no buildup (era 1.60 + 1.20e),
    // -45% no groove/drop. Referência: multidão em silhueta com a
    // frente tingida; quem pinta a cena são os feixes, não o wash.
    // RODADA 5: wash_base -60% — wash/haze da cor do campo quase
    // zero fora dos feixes. Multidão em silhueta com a frente
    // tingida; quem pinta a cena são os feixes do subconjunto.
    let wash_base = match st {
        Show::Idle => 0.11,
        Show::Low | Show::Breakdown => 0.18,
        Show::Groove => 0.38,
        Show::Buildup => 0.36 + energy * 0.26,
        Show::High => 0.54,
        Show::Drop => 0.72,
    };
    for (w, mut light) in &mut wash {
        // key (3/4) e palco na cor pura do campo; rim (5/6) puxa
        // pro acento p/ separar a borda do fundo da frente
        let base_mix: f32 = match w.idx {
            1 => 0.18,
            5 | 6 => 0.35,
            _ => 0.0,
        };
        // crossfader: wash do lado audível puxa p/ o acento
        let wash_u = match w.idx { 0 | 3 | 5 => -0.7, 2 | 4 | 6 => 0.7, _ => 0.0 };
        let c = mix(field, accent, (base_mix + music.hand.gradient(wash_u)).clamp(0.0, 0.9));
        let target = Color::srgb(c[0], c[1], c[2]);
        light.color = target; // 8.2: sem fade pos-beat (~200 ms); campo pre-transiciona
        let blinder_boost = match st {
            Show::Drop | Show::High => kick * 0.18 + music.instruments.kick * 0.12,
            Show::Buildup => kick * 0.10 + music.instruments.kick * 0.07,
            _ => kick * 0.05 + music.instruments.kick * 0.03,
        };
        let strobe_boost = if strobe_on { strobe_wave * 0.18 } else { 0.0 }; // era 0.5
        // ganhos por papel. RODADA 6: wash da multidão -30% —
        // key da frente 1.00 -> 0.70 (vale p/ wash_base e p/ os
        // boosts de kick/strobe/impacto: corte de 30% no total
        // que chega na pista, em todo estado). Rim PRESERVADO
        // em 0.30: a borda das cabeças continua desenhada e a
        // multidão vira silhueta com rim, não banho azul (foto
        // iter5). Palco intacto p/ não lavar LED/estrutura.
        let crowd_gain = match w.idx {
            3 | 4 => 0.42, // key contido: silhueta tingida
            5 | 6 => 0.30, // rim preservado: só a borda das cabeças
            _ => 0.28,     // palco: não lavar LED/estrutura
        };
        let wash_k = if mode.mode == VisualMode::Pyramid {
            0.16
        } else {
            crowd_gain
        };
        light.intensity = w.base_intensity
            * wash_k
            * master
            * (wash_base
                + 0.07 * energy.powf(1.3) // rodada 5: era 0.22
                + blinder_boost
                + strobe_boost
                + 0.4 * impact); // era 1.1
    }

    // pools de wash no chão: reflexo colorido do piso brilhante,
    // respirando com energia + kick (sem mover geometria do palco)
    for pool in &pools {
        let c = if pool.idx == 0 {
            field
        } else {
            mix(field, accent, 0.45)
        };
        // rodada 4: produto HDR x alfa -80% no buildup
        // (~0.80 -> ~0.16 HDR no centro): brilho de piso molhado,
        // não a pista rosa uniforme da foto iter3
        // rodada 5: produto HDR x alfa ~-90% vs rodada 4
        set_additive(
            &mut materials,
            &pool.mat,
            c,
            (0.18 + 0.16 * energy + 0.06 * kick + 0.08 * bass_i + 0.25 * impact) * master,
            (0.016 + 0.016 * energy + 0.008 * kick) * master,
            (dt * 7.0).min(1.0),
        );
    }

    // névoa ambiente: deriva lateral lenta, tingida pela paleta;
    // mais densa no breakdown (haze aparece), fina no drop
    let t = time.elapsed_secs();
    let haze_k = match st {
        Show::Breakdown | Show::Low => 1.15, // rodada 4: era 1.50
        Show::Drop | Show::High => 0.85,     // era 1.20
        Show::Groove | Show::Buildup => 0.80, // era 1.05
        Show::Idle => 0.70,                  // era 0.90
    };
    for (layer, mut tr) in &mut haze_layers {
        tr.translation.x =
            layer.base_x + (t * 0.021 + layer.idx as f32 * 2.4).sin() * 5.0;
        // rodada 4: névoa ambiente dessaturada p/ um véu frio e
        // produto HDR x alfa -75% — o ar inteiro NÃO é magenta;
        // cor forte só onde o feixe passa (cones + motes). Preto
        // das bordas continua preto.
        // rodada 5: dessaturada de verdade (0.30 -> 0.55 p/ véu
        // frio) e produto HDR x alfa ~-85%: o ar NÃO é da cor do
        // campo; cor só dentro dos cones (motes) e nos feixes
        let c = mix(field, [0.55, 0.62, 0.80], 0.55);
        set_additive(
            &mut materials,
            &layer.mat,
            c,
            (0.10 + 0.10 * energy + 0.15 * impact) * master,
            0.006 * haze_k * (0.60 + 0.40 * energy) * master,
            (dt * 5.0).min(1.0),
        );
    }
}

// ================= telão: só o emissivo =================
// Fase 10 (frente C): o conteúdo do telão tem um escritor único —
// o repertório de programas em main.rs (screen_grid/
// draw_screen_graphic, PostUpdate). O antigo draw_screen daqui
// (sol synthwave) foi removido; aqui fica só o emissivo HDR que
// pulsa com grave/kick (o stage_glow do main.rs reaplica o piso
// dele depois, então este valor é só o de partida do frame).
fn screen_procedural(
    music: Res<Music>,
    show: Res<LightShow>,
    mode: Res<ModeState>,
    q: Query<&ScreenMat>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if mode.mode == VisualMode::Pyramid {
        return; // telão do festival escondido atrás da parede LED
    }
    let st = show_state(&music, &show);
    let k = if music.silence {
        0.30 // telão quase preto: só o contorno do grafismo
    } else if music.playing {
        (1.35 + kick_env(&music) * (0.25 + 0.45 * music.low)
            + 0.30 * music.instruments.kick
            + if st == Show::Drop { 0.40 } else { 0.0 }
            + 0.9 * show.impact)
            * show.master
    } else {
        1.10
    };
    for s in &q {
        if let Some(mut m) = materials.get_mut(&s.mat) {
            m.emissive = LinearRgba::new(k, k, k, 1.0);
        }
    }
}

// ================= efeitos: confete, fogos, CO2 =================
fn fx_particles(
    time: Res<Time>,
    music: Res<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
    mut particles: Query<(&mut Particle, &mut Transform, &mut Visibility)>,
    mut jets: Query<(&Co2Jet, &mut Transform, &mut Visibility), Without<Particle>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    if mode.mode == VisualMode::Pyramid {
        show.pending_confetti = false;
        show.pending_fireworks = false;
        for (mut p, _, mut vis) in &mut particles {
            p.life = 0.0;
            *vis = Visibility::Hidden;
        }
        for (_, _, mut vis) in &mut jets {
            *vis = Visibility::Hidden;
        }
        return;
    }

    // --- spawn confete (canhões na frente do palco) ---
    if show.pending_confetti {
        show.pending_confetti = false;
        let cannons = [-20.0f32, -8.0, 8.0, 20.0];
        let mut ci = 0usize;
        for (mut p, mut tr, mut vis) in &mut particles {
            if p.kind != 0 || p.life > 0.0 {
                continue;
            }
            let cx = cannons[ci % 4];
            ci += 1;
            tr.translation = Vec3::new(cx + show.range(-0.6, 0.6), 3.4, -20.5);
            p.vel = Vec3::new(
                show.range(-2.6, 2.6),
                show.range(9.5, 14.5),
                show.range(3.5, 8.5),
            );
            p.max_life = show.range(2.8, 4.2);
            p.life = p.max_life;
            p.spin = Vec3::new(
                show.range(-7.0, 7.0),
                show.range(-7.0, 7.0),
                show.range(-7.0, 7.0),
            );
            *vis = Visibility::Inherited;
        }
    }
    // --- spawn fogos (explosões atrás do palco) ---
    if show.pending_fireworks {
        show.pending_fireworks = false;
        let centers = [
            Vec3::new(-30.0, 42.0, -66.0),
            Vec3::new(0.0, 50.0, -72.0),
            Vec3::new(30.0, 42.0, -66.0),
        ];
        let mut ci = 0usize;
        for (mut p, mut tr, mut vis) in &mut particles {
            if p.kind != 1 || p.life > 0.0 {
                continue;
            }
            let center = centers[ci % 3];
            ci += 1;
            // direção esférica aleatória
            let th = show.range(0.0, PI * 2.0);
            let ph = show.range(-1.0, 1.0).acos();
            let speed = show.range(5.5, 11.5);
            p.vel = Vec3::new(
                ph.sin() * th.cos() * speed,
                ph.cos() * speed,
                ph.sin() * th.sin() * speed * 0.5,
            );
            tr.translation = center;
            p.max_life = show.range(1.6, 2.6);
            p.life = p.max_life;
            *vis = Visibility::Inherited;
        }
    }

    // --- update partículas ---
    for (mut p, mut tr, mut vis) in &mut particles {
        if p.life <= 0.0 {
            continue;
        }
        p.life -= dt;
        if p.life <= 0.0 {
            *vis = Visibility::Hidden;
            tr.translation.y = -10.0;
            continue;
        }
        if p.kind == 0 {
            // confete: gravidade leve + flutter + arrasto
            p.vel.y -= 4.2 * dt;
            p.vel.x += (t * 5.0 + p.phase).sin() * dt * 2.4;
            p.vel *= 1.0 - dt * 0.55;
            tr.rotation = Quat::from_euler(
                EulerRot::XYZ,
                t * p.spin.x + p.phase,
                t * p.spin.y,
                t * p.spin.z,
            );
        } else {
            // faísca: gravidade + arrasto, encolhe no fim
            p.vel.y -= 6.5 * dt;
            p.vel *= 1.0 - dt * 0.9;
            let s = (p.life / p.max_life).clamp(0.0, 1.0);
            tr.scale = Vec3::splat(0.35 + 0.65 * s);
        }
        tr.translation += p.vel * dt;
        if tr.translation.y < 0.05 && p.kind == 0 {
            p.life = p.life.min(0.25);
            tr.translation.y = 0.05;
        }
    }

    // --- CO2: envelope de escala/alfa por beat ---
    let co2_left = show.co2_until_beat - music.beat_total;
    let co2_env = if co2_left > 0.0 && music.playing && !music.silence {
        // sobe rápido (primeiros 0.3 beats) e desce até o fim
        let total = 2.0;
        let age = total - co2_left;
        (age / 0.3).min(1.0) * (co2_left / total).clamp(0.0, 1.0).powf(0.6)
    } else {
        0.0
    };
    for (jet, mut tr, mut vis) in &mut jets {
        let stagger = (jet.idx as f32 * 0.06).min(0.18);
        let env = (co2_env * 1.2 - stagger).clamp(0.0, 1.0);
        if env <= 0.01 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        tr.scale = Vec3::new(0.6 + env * 0.9, env.max(0.01), 0.6 + env * 0.9);
        tr.translation.y = 2.6 + env * 4.2;
        if let Some(mut m) = materials.get_mut(&jet.mat) {
            m.base_color = Color::linear_rgba(1.05, 1.12, 1.30, env * 0.30);
        }
    }
}

// ================= Camera Director =================
const SHOTS: [(Vec3, Vec3); 6] = [
    // frontal ampla (publico): recuada, palco ~70% da largura
    (Vec3::new(0.0, 7.5, 43.0), Vec3::new(0.0, 12.0, -30.0)),
    // lateral esquerda
    (Vec3::new(-30.0, 10.0, 10.0), Vec3::new(2.0, 12.0, -30.0)),
    // sobre a multidao
    (Vec3::new(0.0, 22.0, 26.0), Vec3::new(0.0, 8.0, -30.0)),
    // close da cabine
    (Vec3::new(7.0, 5.2, -14.0), Vec3::new(0.0, 4.0, -26.0)),
    // lateral direita
    (Vec3::new(30.0, 10.0, 10.0), Vec3::new(-2.0, 12.0, -30.0)),
    // aerea ampla
    (Vec3::new(0.0, 26.0, 55.0), Vec3::new(0.0, 11.0, -30.0)),
];
/// Fase 7: ângulos nomeados por posição de plateia (modo Pirâmide),
/// mesmos índices do Camera Director (0 frontal ... 5 ampla).
const PYR_SHOTS: [(Vec3, Vec3); 6] = [
    // pista (frontal ampla, multidão em silhueta na base)
    (Vec3::new(0.0, 6.0, 40.0), Vec3::new(0.0, 15.0, -30.0)),
    // grade lateral esquerda
    (Vec3::new(-26.0, 4.5, 2.0), Vec3::new(0.0, 14.0, -30.0)),
    // balcão (alto, sobre a multidão)
    (Vec3::new(0.0, 24.0, 30.0), Vec3::new(0.0, 11.0, -30.0)),
    // cabine (close no topo da pirâmide)
    (Vec3::new(11.0, 19.5, -8.0), Vec3::new(0.0, 18.2, -28.0)),
    // grade lateral direita
    (Vec3::new(26.0, 4.5, 2.0), Vec3::new(0.0, 14.0, -30.0)),
    // arena (ampla, parede inteira)
    (Vec3::new(0.0, 20.0, 58.0), Vec3::new(0.0, 14.0, -32.0)),
];
const PYR_SHOT_NAMES: [&str; 6] = [
    "pista",
    "grade esq",
    "balcão",
    "cabine",
    "grade dir",
    "arena",
];
const SHOT_NAMES: [&str; 6] = [
    "frontal",
    "lateral esq",
    "sobre a multidão",
    "close da cabine",
    "lateral dir",
    "aérea",
];

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn camera_director(
    time: Res<Time>,
    music: Res<Music>,
    mut show: ResMut<LightShow>,
    mode: Res<ModeState>,
    mut q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let st = show_state(&music, &show);
    let phrase = (music.bar() / 4).rem_euclid(4) as usize;

    // escolha automática por estado, com tempo mínimo por câmera
    if show.cam_auto && show.cam_trans >= 1.0 {
        let age_beats = music.beat_total - show.cam_since_beat;
        let desired = match st {
            Show::Drop => show.cam_shot, // drop já cortou no gatilho
            Show::Buildup => 3,
            Show::Breakdown | Show::Low | Show::Idle => {
                if phrase % 2 == 0 {
                    2
                } else {
                    1
                }
            }
            Show::Groove | Show::High => [0usize, 1, 2, 4, 5, 0][phrase % 6],
        };
        let urgent = matches!(st, Show::Buildup | Show::Breakdown) && age_beats > 8.0;
        if desired != show.cam_shot && (age_beats > 32.0 || urgent) {
            show.cam_shot = desired;
            show.cam_trans = 0.0;
            show.cam_since_beat = music.beat_total;
        }
    }

    let (mut to_pos, to_look) = if mode.mode == VisualMode::Pyramid {
        PYR_SHOTS[show.cam_shot]
    } else {
        SHOTS[show.cam_shot]
    };
    // deriva lenta dentro do plano (sem respirar no beat); nos
    // planos frontais simetricos ela quase some: simetria rigorosa
    let drift = if show.cam_shot == 0 || show.cam_shot == 5 { 0.25 } else { 1.6 };
    to_pos.x += (t * 0.055).sin() * drift;
    to_pos.y += (t * 0.037).sin() * 0.5;

    for mut tr in &mut q {
        if show.cam_trans < 1.0 {
            if show.cam_trans == 0.0 {
                show.cam_from_pos = tr.translation;
                // reconstrói o alvo atual a partir da direção
                let fwd = tr.forward().as_vec3();
                show.cam_from_look = tr.translation + fwd * 40.0;
            }
            show.cam_trans = (show.cam_trans + dt / 1.8).min(1.0);
            let k = smoothstep01(show.cam_trans);
            tr.translation = show.cam_from_pos.lerp(to_pos, k);
            let look = show.cam_from_look.lerp(to_look, k);
            tr.look_at(look, Vec3::Y);
        } else {
            tr.translation = to_pos;
            tr.look_at(to_look, Vec3::Y);
        }
    }
}
