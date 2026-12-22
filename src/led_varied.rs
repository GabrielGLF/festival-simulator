//! Six original digital LED programs, authored for one wide stage panel.
#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    pub beat: f32,
    pub kick: f32,
    pub mid: f32,
    pub high: f32,
    pub energy: f32,
    pub vocal: f32,
    pub hat: f32,
    pub primary: [f32; 3],
    pub accent: [f32; 3],
}
type Rgb = [f32; 3];

const BLACK: Rgb = [0.004, 0.006, 0.013];
const ICE: Rgb = [0.16, 0.72, 1.0];
const GOLD: Rgb = [1.0, 0.56, 0.21];
const JADE: Rgb = [0.08, 1.0, 0.74];
const INDIGO: Rgb = [0.37, 0.20, 1.0];
const CORAL: Rgb = [1.0, 0.18, 0.30];
const CHALK: Rgb = [0.77, 0.91, 1.0];

#[inline]
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
#[inline]
fn add(c: &mut Rgb, p: Rgb, k: f32) {
    c[0] += p[0] * k;
    c[1] += p[1] * k;
    c[2] += p[2] * k;
}
#[inline]
fn line(d: f32, width: f32, aa: f32) -> f32 {
    smooth((width + aa - d.abs()) / aa)
}
#[inline]
fn dome(d: f32) -> f32 {
    (1.0 - d.abs()).max(0.0)
}
#[inline]
fn cell_hash(x: i32, y: i32) -> f32 {
    // Stable craftsmanship grain: it does not advance with the clock.
    let x = x as u32;
    let y = y as u32;
    let k = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0xd2bb_0c49);
    let k = (k ^ (k >> 14)).wrapping_mul(0x21f0_aaad);
    ((k ^ (k >> 17)) & 255) as f32 / 255.0
}

/// x1/y1 are exclusive. The pixel-center origin belongs to the given fitting
/// rectangle, not to its bottom-right sample or to the whole LED texture.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(program: usize, grid: &mut [Rgb], cols: usize, rows: usize,
                    x0: usize, y0: usize, x1: usize, y1: usize, input: Inputs) {
    if program >= 6 || cols.checked_mul(rows).is_none_or(|n| grid.len() < n)
       || x0 >= x1 || y0 >= y1 || x1 > cols || y1 > rows {
        return;
    }
    use std::f32::consts::TAU;
    let width = (x1 - x0) as f32;
    let height = (y1 - y0) as f32;
    let sy = 2.0 / height;
    let aa = (sy * 0.57).clamp(0.020, 0.12);
    // All beat rates are exact subdivisions, therefore a 64-beat wrap
    // does not jump any oscillator or panel geometry.
    let b = input.beat.rem_euclid(64.0);
    let k = input.kick.clamp(0.0, 1.0);
    let e = input.energy.clamp(0.0, 1.0);
    let mid = input.mid.clamp(0.0, 1.0);
    let high = input.high.clamp(0.0, 1.0);
    let vocal = input.vocal.clamp(0.0, 1.0);
    let hat = input.hat.clamp(0.0, 1.0);
    let bar = (b * TAU / 8.0).sin();
    let drift = (b * TAU / 16.0).cos();
    let (a, d) = match program {
        0 => (mix(ICE, input.primary, 0.24), mix(INDIGO, input.accent, 0.28)),
        1 => (mix(GOLD, input.accent, 0.18), mix(INDIGO, input.primary, 0.35)),
        2 => (mix(JADE, input.primary, 0.24), mix(ICE, input.accent, 0.34)),
        3 => (mix(CORAL, input.primary, 0.36), mix(GOLD, input.accent, 0.30)),
        4 => (mix(ICE, input.accent, 0.30), mix(CORAL, input.primary, 0.22)),
        _ => (mix(GOLD, input.primary, 0.29), mix(INDIGO, input.accent, 0.30)),
    };
    // Camera-safe: edge attenuation is multiplied into already-shaped light.
    // Geometry nevertheless spans the whole rectangle in both dimensions.
    for j in y0..y1 {
        let ay = (2.0 * (j - y0) as f32 + 1.0 - height).abs() / height;
        let row = &mut grid[j * cols + x0 .. j * cols + x1];
        for (i, pixel) in row.iter_mut().enumerate() {
            let ax = (2.0 * i as f32 + 1.0 - width).abs() / width;
            let vignette = smooth((1.0 - ax) * 7.0) * smooth((1.0 - ay) * 7.0);
            let h = 1.0 - 0.19 * ax - 0.21 * ay;
            let mut rgb = BLACK;
            match program {
                // 0. CORTINA BOREAL — enormous, symmetrical silk bands.
                // A vocal raises the folds; the kick only colours the hems.
                0 => {
                    let spread = 0.17 + 0.11 * vocal;
                    let arc = (1.0 - ax * ax) * (0.29 + 0.10 * bar)
                        + 0.080 * (ax * 12.0 + b * TAU / 8.0).cos();
                    let f = ay - arc;
                    let body = dome(f / (0.22 + spread)).powi(2);
                    let fold = (0.42 + 0.58 * (-2.0 * ay + 11.4 * ax + drift).cos().powi(2)) * h;
                    add(&mut rgb, d, vignette * (0.063 + body * 0.16));
                    add(&mut rgb, a, body * fold * (0.48 + 0.26 * vocal) * vignette);
                    let hem = line(f + 0.048, 0.018, aa);
                    let sheen = line(f - spread * 0.63, 0.008, aa);
                    add(&mut rgb, mix(CHALK, a, 0.41), hem * (0.30 + vocal * 0.26) * vignette);
                    add(&mut rgb, a, sheen * (0.11 + k * 0.08) * vignette);
                    let tip = line(ay - 0.095 - 0.035 * bar, 0.005, aa)
                        * smooth((ax - 0.38) * 2.8);
                    add(&mut rgb, d, tip * (0.15 + high * 0.21) * vignette);
                }
                // 1. VITRAL DA MEIA-NOITE — a foil-leaded triptych; no flipping
                // tile texture. Voice refills the central light from inside.
                1 => {
                    let slab = (ax * 3.25 + 0.5).floor();
                    let cx = ax * 3.25 - slab;
                    let tall = (1.0 - 0.105 * slab).max(0.72);
                    let diamond = cx.abs() * 1.27 + ay / tall;
                    let large = smooth((0.88 - diamond) * 15.);
                    let inner = smooth((0.58 - diamond) * 17.);
                    let lace = line(diamond - 0.79, 0.018, aa);
                    let join = line(diamond - 0.51, 0.017, aa);
                    let facets = mix(a, d, (0.24 + 0.34 * (cx * 6.0 - ay * 3.1 + slab * 1.23).cos()).clamp(0.0, 1.0));
                    let foil = 0.43 + 0.57 * (0.5 + 0.5 * (slab * 2.22 + b * TAU / 16.).cos());
                    add(&mut rgb, d, large * vignette * 0.096);
                    add(&mut rgb, facets, large * vignette * (0.15 + 0.18 * vocal) * foil);
                    add(&mut rgb, d, inner * vignette * (0.075 + 0.24 * vocal));
                    add(&mut rgb, a, lace * vignette * (0.34 + 0.15 * high));
                    add(&mut rgb, mix(CHALK, a, 0.53), join * vignette * foil * (0.29 + 0.13 * vocal));
                    let bridge = line(ay - 0.11 * (1. - ax), 0.006, aa) * smooth((0.33 - cx.abs()) * 5.);
                    add(&mut rgb, mix(a, d, 0.25), bridge * (0.17 + 0.24 * mid) * vignette);
                }
                // 2. PRISMA HEX — interlocking crystalline tiles with sharp
                // bevels. Hands/hi-hats energize only one facet edge.
                2 => {
                    let qx = ax * 4.68;
                    let qy = ay * 2.36;
                    let q0x = qx.round();
                    let q0y = qy.round();
                    let q1x = (qx - 0.5).round() + 0.5;
                    let q1y = (qy - 0.5).round() + 0.5;
                    let (rx, ry, cxi, cyi) = if (qx-q0x).powi(2) + ((qy-q0y)*1.55).powi(2)
                        < (qx-q1x).powi(2) + ((qy-q1y)*1.55).powi(2) {
                        (qx-q0x, qy-q0y, (q0x*2.) as i32, (q0y*2.) as i32)
                    } else {
                        (qx-q1x, qy-q1y, (q1x*2.) as i32, (q1y*2.) as i32)
                    };
                    let hex = rx.abs().max(0.5 * rx.abs() + 1.53 * ry.abs());
                    let face = smooth((0.46 - hex) * 15.);
                    let polish = line(hex - 0.40, 0.014, aa * 2.55);
                    let ridge = line(ry + rx * 0.36, 0.010, aa * 2.4) * face;
                    let grain = cell_hash(cxi, cyi);
                    let excitation = 0.46 + 0.54 * (0.26 * cxi as f32 + 0.64 * cyi as f32 - b * TAU / 4.).sin().powi(2);
                    let focal = smooth((0.64 - ax * 0.55 - ay * 0.58) * 3.4);
                    let shard = if rx * 0.41 + ry > 0.0 {0.57} else {0.92};
                    let material = mix(a, d, 0.17 + 0.70 * grain);
                    add(&mut rgb, material, face * (0.09 + (0.27 + 0.08 * e) * excitation)
                        * h * vignette * (0.87 + 0.34 * focal) * shard);
                    let lit_face = smooth(0.57 + ry * 2.8 - rx.abs() * 0.9);
                    add(&mut rgb, a, polish * lit_face * (0.22 + mid * 0.24 + hat * 0.15 + 0.13 * focal) * vignette);
                    add(&mut rgb, mix(CHALK, d, 0.39), ridge * (0.08 + 0.16 * high) * excitation * vignette);
                    let crystal = ry.abs() * 1.07 + rx.abs() * 0.71;
                    add(&mut rgb, a, smooth((0.16 - crystal) * 12.)
                        * (0.10 + 0.21 * e) * excitation * vignette);
                }
                // 3. TECIDO SOLAR — a rhythmic copper textile with a broad
                // anchored diamond lattice; mid drives the over-under braid.
                3 => {
                    let scale = 0.94 + 0.06 * k;
                    let diagonal = (ax * 5.4 + ay * 2.67) * scale;
                    let counter = (ax * 5.4 - ay * 2.67) * scale;
                    let u = diagonal.fract();
                    let v = counter.rem_euclid(1.0);
                    let chamfer = dome((u - 0.5) * 2.9);
                    let return_chamfer = dome((v - 0.5) * 3.25);
                    let mask = smooth(0.26 + 0.51 * (diagonal * 2.5 - b * TAU / 4.).cos() + 0.29 * mid);
                    let over = (diagonal.floor() as i32 ^ counter.floor() as i32) & 1 == 0;
                    let cells = if over {(chamfer + 0.34 * return_chamfer).min(1.)} else {(return_chamfer + 0.34 * chamfer).min(1.)};
                    let textile = cells * (0.46 + 0.54 * mask) * vignette * h;
                    add(&mut rgb, a, textile * (0.30 + 0.15 * e));
                    add(&mut rgb, d, return_chamfer * chamfer * (0.19 + mid * 0.20) * vignette);
                    let edge = line(v - 0.20, 0.011, aa * 2.1) * chamfer;
                    add(&mut rgb, mix(GOLD, a, 0.40), edge * (0.23 + high * 0.16) * vignette);
                    let spine = line(counter - 0.052, 0.036, aa * 2.10);
                    add(&mut rgb, mix(CHALK, d, 0.65), spine * (0.13 + 0.18 * k) * vignette);
                    // The broad outline makes the tapestry recognizable even
                    // when the diagonal micro weave resolves only to texture.
                    let crest = ax * 0.78 + ay * 0.48;
                    let brass = line(crest - 0.57, 0.018, aa);
                    let tail = line(crest - 0.73, 0.012, aa) * (0.40 + 0.60 * smooth(ax * 2.0));
                    add(&mut rgb, d, brass * (0.28 + mid * 0.21) * vignette);
                    add(&mut rgb, d, tail * (0.14 + high * 0.13) * vignette);
                    let inlay = dome((crest - 0.35) * 13.0) * (0.55 + 0.45 * mask);
                    add(&mut rgb, a, inlay * (0.19 + e * 0.12) * vignette);
                }
                // 4. CORREDOR DE LUZ — a true fixed vanishing point and
                // projected traversing rails; the drop moves pins, not camera.
                4 => {
                    let ratio = ax.max(ay * 0.93).max(0.025);
                    let depth = 1. / (0.24 + ratio);
                    let phase = depth * 4.18 + b * 0.5;
                    let f = phase.fract();
                    let r = ratio * ratio;
                    let slab = line(f - 0.5, 0.062, 0.055 + 0.21 * r);
                    let after = line(f - 0.30, 0.021, 0.05 + 0.18 * r);
                    let gate = smooth((ratio - 0.11) * 6.5);
                    let corners = line(ax - ay * 0.93, 0.028, aa);
                    let rail = line(ax - ay * 0.52, 0.018, aa) * (1.0 - 0.33 * ax);
                    let flow = (0.56 + 0.44 * (b * TAU / 8. + depth * 1.4).sin().powi(2)) * h;
                    add(&mut rgb, d, gate * vignette * (0.044 + after * 0.20));
                    add(&mut rgb, a, slab * gate * flow * (0.42 + 0.26 * k) * vignette);
                    add(&mut rgb, d, corners * gate * (0.22 + 0.30 * e) * vignette);
                    add(&mut rgb, mix(a, CHALK, 0.37), rail * gate * flow * (0.18 + 0.23 * high) * vignette);
                    let horizon = line(ay - 0.037, 0.008, aa) * dome(ax / 0.34);
                    add(&mut rgb, a, horizon * (0.17 + k * 0.22) * vignette);
                }
                // 5. CATEDRAL DE IMPULSO — broad mirrored crowns with a
                // local copper impulse moving out along each blade.
                _ => {
                    let ramp = ax * (0.74 + 0.06 * bar);
                    let keel = ay + ramp;
                    let groove = keel * 2.85;
                    let f = groove.fract();
                    let blade = smooth((f - 0.10) * 19.) * smooth((0.70 - f) * 18.);
                    let polish = line(f - 0.22, 0.040, aa * 1.15);
                    let relief = (0.24 + 0.76 * dome((f - 0.38) * 2.31)) * (0.74 + 0.26 * h);
                    let gate = 0.37 + 0.63 * smooth((0.80 - ((ay + 0.12) - ax * 0.98).abs()) * 2.2);
                    let sweep = dome((ax - b.fract() * 1.26 + 0.08) * 3.5);
                    let hot = sweep * (0.12 + 0.49 * k) * gate;
                    add(&mut rgb, d, blade * relief * gate * (0.15 + 0.15 * e) * vignette);
                    add(&mut rgb, a, blade * relief * gate * (0.28 + 0.24 * mid + hot * 0.49) * vignette);
                    add(&mut rgb, mix(CHALK, a, 0.46), polish * gate * (0.25 + 0.16 * high + hot * 0.46) * vignette);
                    let crossing = line(ay - 0.27 - 0.44 * ax, 0.012, aa);
                    add(&mut rgb, d, crossing * (0.14 + 0.36 * hat) * vignette);
                }
            }
            *pixel = [rgb[0].min(0.98), rgb[1].min(0.98), rgb[2].min(0.98)];
        }
    }
}
