//! Direção artística alternativa. Os plugins existentes continuam donos da
//! câmera, da iluminação e dos materiais. Nenhum sistema extra por quadro.
use crate::music::Music;
use std::f32::consts::PI;

pub fn active() -> bool {
    crate::qa_cached() == "eclipse"
}

pub const HERO: usize = 17;

// Cinco pares no mesmo mesh do leque original.
pub const FAN: [(f32, [f32; 3], f32, f32); 5] = [
    (17., [0.75, 0.83, 1.0], 190., 4.8),
    (29., [1.0, 0.012, 0.018], 215., 5.1),
    (42., [0.80, 0.87, 1.0], 240., 6.4),
    (55., [1.0, 0.018, 0.01], 260., 6.0),
    (68., [0.70, 0.79, 1.0], 275., 7.2),
];

pub fn colors(m: &Music) -> ([f32; 3], [f32; 3]) {
    let heat = m.instruments.bass.clamp(0., 1.);
    ([1., 0.009 + 0.024 * heat, 0.018], [1., 0.34 + 0.14 * heat, 0.065])
}

// Arcos espelhados em coordenadas da grade. Uma senoide por coluna,
// independentemente da altura. Linha zero corresponde ao topo do painel.
pub fn arches(m: &Music, t: f32, cols: usize, rows: usize, grid: &mut Vec<[f32; 3]>) {
    grid.resize(cols * rows, [0.; 3]);
    let kick = m.instruments.kick.clamp(0., 1.);
    let bass = m.instruments.bass.clamp(0., 1.);
    let phase = if m.playing { m.beat_total } else { t * 0.5 };
    let wave = (phase * PI * 0.5).sin();
    for x in 0..cols {
        let u = (x as f32 + 0.5) / cols as f32;
        let r = (2. * u - 1.).abs();
        let arc = (PI * r).sin();
        let crest = 0.055 + arc * (0.69 + 0.04 * wave + 0.1 * kick);
        let inner = 0.035 + arc * (0.36 + 0.1 * bass);
        let sweep = 1. - ((r - phase * 0.25).rem_euclid(1.) - 0.5).abs() * 2.;
        let gain = 0.72 + 0.23 * sweep + 0.22 * kick;
        for y in 0..rows {
            let v = 1.0 - (y as f32 + 0.5) / rows as f32;
            let d = (v - crest).abs();
            let core = (1. - d * 22.).max(0.);
            let gold = (1. - (v - inner).abs() * 18.).max(0.);
            let halo = 1. / (1. + 180. * d * d);
            let bars = if x % 4 == 0 && v < crest { 0.10 + 0.18 * bass } else { 0. };
            grid[y * cols + x] = [
                (0.115 + bars + gain * (0.62 * halo + core + 0.94 * gold)).min(1.),
                0.012 + 0.08 * halo + 0.32 * core + 0.43 * gold,
                0.021 + 0.075 * core + 0.044 * gold,
            ];
        }
    }
}
