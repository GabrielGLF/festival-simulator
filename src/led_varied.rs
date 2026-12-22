//! Ten original digital LED programs, authored for one wide stage panel.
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
    if program >= 10 || cols.checked_mul(rows).is_none_or(|n| grid.len() < n)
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
        5 => (mix(GOLD, input.primary, 0.29), mix(INDIGO, input.accent, 0.30)),
        6 => (mix(ICE, input.primary, 0.20), mix(GOLD, input.accent, 0.30)),
        7 => (mix(JADE, input.accent, 0.24), mix(GOLD, input.primary, 0.28)),
        8 => (mix(ICE, input.primary, 0.14), mix(INDIGO, input.accent, 0.18)),
        _ => (mix(GOLD, input.accent, 0.10), mix(CORAL, input.primary, 0.20)),
    };
    // Camera-safe: edge attenuation is multiplied into already-shaped light.
    // Geometry nevertheless spans the whole rectangle in both dimensions.
    for j in y0..y1 {
        let y = (height - 2.0 * (j - y0) as f32 - 1.0) / height;
        let ay = y.abs();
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
                5 => {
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
                // 6. SIGILO — a bold geometric crest with interrupted
                // apertures and optical inlays. One center, two horizontal
                // wings; never a moving camera or a shifting crop.
                6 => {
                    let x = ax * (2.6 - k * 0.15);
                    let y = ay;
                    let diamond = x * 0.80 + y * 0.96;
                    let window = smooth((0.95 - diamond) * 15.);
                    let core = smooth((0.28 - diamond) * 18.);
                    let spine = line(x - 0.045, 0.032, aa) * smooth((0.53-y)*8.);
                    // Split rune: two angular blades meeting around a
                    // negative-space notch rather than another outline diamond.
                    let cut = smooth((x-0.11)*16.)*smooth((0.67-x)*12.)*smooth((0.76-y)*12.);
                    let rim = line(y - (0.13+x*1.04),0.095,aa)
                        *smooth((0.69-x)*10.);
                    let split = line(y - (0.77-x*1.04),0.062,aa)
                        *smooth((x-0.25)*14.)*smooth((0.69-x)*10.);
                    let wing = line(y - (0.76-ax*0.83), 0.043, aa)
                        * smooth((ax-0.29)*12.) * smooth((0.94-ax)*18.);
                    let inner_wing = line(y - (0.61-ax*0.64), 0.022, aa)
                        * smooth((ax-0.40)*14.) * smooth((0.90-ax)*18.);
                    let edge = line(y - 0.37, 0.014, aa)
                        * smooth((ax-0.52)*11.) * smooth((0.87-ax)*16.);
                    let ripple = 0.38 + 0.62 * dome((ax-b.rem_euclid(4.)/4.)*5.8);
                    add(&mut rgb,d,window*vignette*(0.05+0.13*vocal));
                    add(&mut rgb,d,core*vignette*(0.16+0.28*mid));
                    add(&mut rgb,a,rim*cut*vignette*(0.66+0.24*k));
                    add(&mut rgb,mix(CHALK,d,0.38),split*cut*vignette*(0.43+0.35*high));
                    add(&mut rgb,a,spine*core*vignette*(0.26+0.36*k));
                    add(&mut rgb,d,wing*vignette*(0.33+0.26*e+0.21*ripple));
                    add(&mut rgb,a,inner_wing*vignette*(0.34+0.37*ripple));
                    add(&mut rgb,mix(a,CHALK,0.35),edge*vignette*(0.11+0.26*hat));
                }
                // 7. ALFABETO ORBITAL — five oversized graphic emblems,
                // never literal words. A different design at each pair,
                // articulated in discrete spectral groups and beat lanes.
                7 => {
                    let lane=(ax * 2.65).round().min(2.0);
                    let lx=(ax * 2.65-lane).abs();
                    let y=ay;
                    let edge_guard=smooth((0.47-lx)*11.)*smooth((0.89-y)*8.);
                    let motif = match lane as i32 {
                        0 => {
                            let arm=line(y-lx*1.7,0.045,aa*1.6)
                                *smooth((0.36-lx)*14.);
                            let top=line(y-0.62,0.035,aa)*smooth((0.28-lx)*11.);
                            let stem=line(lx-0.10,0.025,aa*1.6)*smooth((0.43-y)*9.);
                            arm.max(top).max(stem)
                        }
                        1 => {
                            let bend=line(y-(0.74-1.55*lx),0.047,aa)
                                *smooth((0.43-lx)*15.);
                            let inner=line(y-(0.42-0.87*lx),0.025,aa)
                                *smooth((0.33-lx)*12.);
                            bend.max(inner)
                        }
                        _ => {
                            let bracket=line(lx-0.31,0.030,aa*1.2)
                                *smooth((0.68-y)*12.);
                            let cap=line(y-0.68,0.035,aa)
                                *smooth((0.31-lx)*10.);
                            let dash=line(y-0.21,0.031,aa)*smooth((0.17-lx)*14.);
                            bracket.max(cap).max(dash)
                        }
                    };
                    let lane_pulse=dome((lane-(b.rem_euclid(4.)/4.)*3.0)*1.35);
                    let bands=match lane as i32{0=>k,1=>mid,_=>0.60*high+0.40*hat};
                    let back=line(y-0.82,0.013,aa)*edge_guard;
                    let track=line(lx-0.40,0.012,aa*1.5)*smooth((0.68-y)*6.);
                    let chrome=mix(a,d,(0.12+lane*0.25).clamp(0.,0.82));
                    add(&mut rgb,d,edge_guard*vignette*0.08);
                    add(&mut rgb,chrome,motif*edge_guard*vignette*(0.47+0.31*bands+0.12*lane_pulse));
                    add(&mut rgb,mix(CHALK,a,0.25),motif*edge_guard*vignette*lane_pulse*(0.07+0.17*high));
                    add(&mut rgb,d,back*vignette*(0.20+0.18*vocal));
                    add(&mut rgb,a,track*vignette*(0.11+0.22*lane_pulse));
                }
                // 8. MÁSCARA ASTRAL — a single faceted helmet/face,
                // center-locked while its visor, ribs and pulse respond.
                8 => {
                    let x = ax * 2.10;
                    let edge = 0.88 - 0.95 * (y + 0.24).max(0.0)
                        - 0.55 * (-y - 0.28).max(0.0);
                    let body = smooth((edge-x)*18.) * smooth((0.78-y)*12.)
                        * smooth((y+0.78)*14.);
                    let rim = line(x-edge,0.043,aa*1.25) * smooth((0.77-y)*10.)
                        * smooth((y+0.75)*10.);
                    let crown = line(y+0.72+x*0.32,0.058,aa)
                        * smooth((0.82-x)*12.);
                    let cheek = line(y-0.15-x*0.52,0.033,aa)
                        * smooth((x-0.16)*13.)*smooth((0.85-x)*10.);
                    let brow = line(y+0.30-x*0.23,0.061,aa)
                        * smooth((x-0.12)*15.)*smooth((0.78-x)*13.);
                    let eye = line(y+0.17-x*0.19,0.067+0.028*k,aa)
                        * smooth((x-0.17)*20.)*smooth((0.68-x)*18.);
                    let nose = line(x-0.055-(y+0.02).max(0.)*0.17,0.026,aa)
                        *smooth((y+0.13)*10.)*smooth((0.40-y)*10.);
                    let chin = line(y-0.59,0.045,aa)*smooth((0.25-x)*12.);
                    let bevel = smooth((edge-x)*5.) * (0.50+0.50*bar);
                    let side = line(ay-(0.60-ax*0.27),0.020,aa)
                        *smooth((ax-0.40)*13.)*smooth((0.91-ax)*13.);
                    let scanner = dome((ax-b.rem_euclid(4.)/4.)*6.);
                    add(&mut rgb,d,body*vignette*(0.07+0.08*mid+0.10*bevel));
                    add(&mut rgb,a,body*rim*vignette*(0.72+0.25*e));
                    add(&mut rgb,mix(a,CHALK,0.25),crown*vignette*(0.45+0.25*mid));
                    add(&mut rgb,d,body*cheek*vignette*(0.63+0.32*mid));
                    add(&mut rgb,a,body*brow*vignette*(0.48+0.28*e));
                    add(&mut rgb,mix(a,CHALK,0.48),body*eye*vignette*(0.75+0.25*k));
                    add(&mut rgb,a,body*nose.max(chin)*vignette*(0.38+0.22*high));
                    add(&mut rgb,d,side*vignette*(0.28+0.35*scanner+0.24*hat));
                }
                // 9. FÊNIX — paired rising wings, segmented copper feathers
                // and a central crest. Wings open on kicks without drifting
                // off the centered panel; high notes illuminate feather edges.
                _ => {
                    let x = ax;
                    let lift = 0.05 + 0.12*k + 0.05*bar;
                    let leading = 0.21 - (0.85+lift)*x;
                    let trailing = 0.62 - (0.40+lift)*x;
                    let wing = smooth((y-leading)*12.) * smooth((trailing-y)*12.)
                        * smooth((0.94-x)*16.) * smooth((x-0.07)*15.);
                    let span = (y-leading) / (trailing-leading).max(0.1);
                    let feather = span*3.4 + x*2.0;
                    let feather_f = feather.fract();
                    let fill = smooth((feather_f-0.12)*14.)*smooth((0.76-feather_f)*14.);
                    let vein = line(feather_f-0.16,0.035,0.11);
                    let front = line(y-leading,0.037,aa);
                    let tip = line(y-trailing,0.022,aa);
                    let chest = smooth((0.14-ax-0.15*y.abs())*24.)
                        *smooth((0.55-y)*15.)*smooth((y+0.53)*14.);
                    let crest = line(y-(-0.61+ax*2.2),0.055,aa)
                        *smooth((0.16-ax)*18.);
                    let head = smooth((0.10-ax)*22.)*smooth((y+0.62)*16.)*smooth((-0.28-y)*14.);
                    let tail = line(ax-(0.045+0.08*(y-0.32).max(0.)),0.023,aa)
                        *smooth((y-0.32)*10.)*smooth((0.86-y)*11.);
                    let wave=dome((x-b.rem_euclid(2.)/2.)*4.8);
                    add(&mut rgb,d,wing*vignette*(0.08+0.17*fill+0.08*mid));
                    add(&mut rgb,a,wing*fill*vignette*(0.46+0.24*k+0.21*wave));
                    add(&mut rgb,mix(a,CHALK,0.35),wing*vein*vignette*(0.35+0.36*high+0.14*hat));
                    add(&mut rgb,a,front*vignette*smooth((0.94-x)*20.)*smooth((x-0.10)*15.)*(0.56+0.30*k));
                    add(&mut rgb,d,tip*vignette*smooth((0.92-x)*15.)*smooth((x-0.13)*12.)*(0.23+0.18*e));
                    add(&mut rgb,a,chest.max(head)*vignette*(0.36+0.36*k));
                    add(&mut rgb,mix(a,CHALK,0.26),crest*vignette*(0.48+0.26*mid));
                    add(&mut rgb,d,tail*vignette*(0.40+0.25*e));
                }
            }
            *pixel = [rgb[0].min(0.98), rgb[1].min(0.98), rgb[2].min(0.98)];
        }
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 fn input(beat:f32)->Inputs{Inputs{beat,kick:0.4,mid:0.6,high:0.5,energy:0.8,vocal:0.4,hat:0.5,primary:[0.1,0.4,1.],accent:[1.,0.3,0.1]}}
 #[test]fn new_symbols_stay_centered_and_inside_safe_rect(){
    let (w,h)=(128,40);
    for program in [6,7]{
        let mut grid=vec![[0.0;3];w*h];
        paint(program,&mut grid,w,h,4,3,124,37,input(8.0));
        for y in 0..h{for x in 0..w{
            let c=grid[y*w+x];assert!(c.iter().all(|v|v.is_finite()&&*v>=0.0&&*v<=0.98));
            assert_eq!(c,grid[(h-1-y)*w+w-1-x]);
            if !(4..124).contains(&x)||!(3..37).contains(&y){assert_eq!(c,[0.0;3]);}
        }}
        assert!(grid.iter().filter(|c|c[0].max(c[1]).max(c[2])>0.15).count()>250);
    }
 }
 #[test]fn asymmetric_crests_are_horizontal_mirrors_and_fit_all_rects(){
    for (w,h) in [(128,40),(127,39),(129,41)]{
        let (x0,y0,x1,y1)=(10,5,w-10,h-5);
        for program in [8,9] {
            for beat in [0.0,0.45,3.1,63.95] {
                let mut grid=vec![[0.;3];w*h];
                paint(program,&mut grid,w,h,x0,y0,x1,y1,input(beat));
                let mut lit=0;let mut sum=0.;let mut centroid=0.;
                for y in 0..h{for x in 0..w{
                    let rgb=grid[y*w+x];
                    assert!(rgb.iter().all(|v| v.is_finite()&&(0.0..=0.98).contains(v)));
                    assert_eq!(rgb,grid[y*w+w-1-x]);
                    if !(x0..x1).contains(&x)||!(y0..y1).contains(&y){assert_eq!(rgb,[0.;3]);}
                    let v=rgb[0].max(rgb[1]).max(rgb[2]);
                    if v>0.15 {lit+=1;sum+=v;centroid+=v*y as f32;}
                }}
                assert!(lit>200, "crest too sparse: {program} {lit}");
                assert!((centroid/sum-(h as f32-1.0)*0.5).abs()<h as f32*0.13);
            }
        }
    }
 }
 #[test]fn both_crests_react_to_audio_at_fixed_beat(){
    let (w,h)=(128,40);
    for program in [8,9] {
        let mut a=vec![[0.;3];w*h];let mut b=a.clone();let mut c=a.clone();
        let mut low=input(2.0);low.kick=0.;low.hat=0.;low.high=0.;
        let mut kick=low;kick.kick=1.;
        let mut hat=low;hat.high=1.;hat.hat=1.;
        paint(program,&mut a,w,h,10,5,w-10,h-5,low);
        paint(program,&mut b,w,h,10,5,w-10,h-5,kick);
        paint(program,&mut c,w,h,10,5,w-10,h-5,hat);
        assert_ne!(a,b);assert_ne!(a,c);assert_ne!(b,c);
    }
 }
 #[test]fn new_programs_have_distinct_and_animated_identites(){
    let mut a=vec![[0.;3];128*40];let mut b=a.clone();let mut c=a.clone();
    paint(6,&mut a,128,40,4,3,124,37,input(1.0));
    paint(7,&mut b,128,40,4,3,124,37,input(1.0));
    paint(7,&mut c,128,40,4,3,124,37,input(2.0));
    assert_ne!(a,b);assert_ne!(b,c);
 }
}
