//! "O Sinal": one instrument seen through five musical states.
//! Paints the existing logical LED grid without allocating after the first frame.
use crate::signal_story::{Chapter, Frame};

type Rgb = [f32; 3];
const ICE: Rgb = [0.13, 0.61, 1.06];
const GOLD: Rgb = [1.03, 0.47, 0.14];
const IRIDESCENT: Rgb = [0.47, 0.18, 0.96];

fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn tint(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
fn add(rgb: &mut Rgb, color: Rgb, gain: f32) {
    rgb[0] += gain * color[0];
    rgb[1] += gain * color[1];
    rgb[2] += gain * color[2];
}
fn cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn stroke(distance: f32, half_width: f32, aa: f32) -> f32 {
    cubic((half_width + aa - distance.abs()) / aa)
}

/// Point opacity contiguous where projected on a physical screen, rather
/// than a frame-seeded random value which would read as sparkle/flicker.
fn hash(x: u32, y: u32) -> u32 {
    let mut a = x.wrapping_mul(0xd2bb_0c49) ^ y.wrapping_mul(0x9e37_79b1);
    a ^= a >> 16;
    a = a.wrapping_mul(0x21f0_aaad);
    a ^= a >> 15;
    a
}

pub(crate) fn paint(out: &mut Vec<Rgb>, cols: usize, rows: usize, frame: Frame) {
    let n = cols.saturating_mul(rows);
    out.resize(n, [0.; 3]);
    if cols < 2 || rows < 2 {
        out.fill([0.; 3]);
        return;
    }

    // All the timed oscillators below are hundredths of a radian per
    // second. Wrap at their common period to avoid a long-set visual jump.
    let t = frame.motion.rem_euclid(std::f32::consts::TAU * 100.);
    let palette = frame.palette.clamp(0., 1.);
    let energy = frame.energy.clamp(0., 1.);
    let lock = frame.lock.clamp(0., 1.);
    let aperture = frame.aperture.clamp(0., 1.);
    // The physical opening can contract to its resting size after the impact,
    // but the wave must keep travelling away from the source.
    let flight = if matches!(frame.chapter, Chapter::Reveal) {
        (frame.release * 2.45).clamp(0., 1.)
    } else {
        aperture
    };
    let trail = frame.trail.clamp(0., 1.);
    let kick = frame.kick.clamp(0., 1.);
    let voice = frame.voice.clamp(0., 1.);
    let spark = frame.spark.clamp(0., 1.);
    let direction = if frame.direction < 0. { -1. } else { 1. };
    let ink = tint(ICE, GOLD, palette * 0.72);
    let polished = tint(ink, [0.83, 0.92, 1.16], 0.47);
    let balance = tint(GOLD, IRIDESCENT, 0.22 + 0.53 * palette);
    let deep = tint([0.075, 0.145, 0.435], [0.26, 0.111, 0.251], palette);

    // Intensities of the SAME layers, not unrelated screen programs.
    let (carrier, echo, sky, width, near) = match frame.chapter {
        Chapter::Dormant => (0.20, 0.07, 0.28, 0.97, 0.),
        Chapter::Search => (0.42 + 0.19 * voice, 0.19, 0.57, 0.97, 0.13 * voice),
        Chapter::Lock => (0.62 + 0.18 * lock, 0.28, 0.66, 0.97 + 0.26 * cubic(lock * 1.36), 0.15),
        Chapter::Reveal => (0.82 + 0.08 * kick, 0.38, 0.93, 1.16 + 0.18 * aperture, 0.88 * aperture),
        Chapter::Echo => (0.45 + 0.17 * kick, 0.38 + 0.33 * trail, 0.74, 1.13, 0.36 * trail),
    };

    let inv = 2. / rows as f32;
    let aa = (1.0 / rows as f32).max(0.011);
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let radius = (0.70 + 0.009 * (t * 0.58).sin()) * width;
    let e1 = (t * 0.46 + 0.91).sin();
    let e2 = (t * 0.51 + 2.55).cos();
    let coord = t * 0.40 + 0.5
        + 0.045 * (frame.beat.rem_euclid(1.) * std::f32::consts::TAU).sin() * spark;
    let coss = coord.cos();
    let sins = coord.sin();
    let orbital_x = radius * coss;
    let orbital_y = radius * sins * 0.81;
    let echo_stretch = 0.58 + 0.20 * near;
    let carrier_front = 0.26 + 0.62 * lock;
    let wavefront = 0.82 + 2.1 * cubic(flight);
    let edge_event = spark * (0.26 + 0.74 * lock);
    let charged = match frame.chapter {
        Chapter::Lock => lock,
        Chapter::Reveal => 0.20 + 0.80 * aperture,
        _ => 0.,
    };
    let reveal = if matches!(frame.chapter, Chapter::Reveal) {
        cubic(aperture * 2.0) * (0.68 + 0.32 * kick)
    } else { 0. };

    for (j, row) in out.chunks_exact_mut(cols).enumerate() {
        let y = (j as f32 + 0.5 - cy) * inv;
        let yc = y * 1.13;
        let y2 = y * y;
        let row_spectrum = (y * 5.1 + e1 * 0.66).sin();
        for (i, px) in row.iter_mut().enumerate() {
            let x = (i as f32 + 0.5 - cx) * inv;
            let x2 = x * x;
            let black_vignette = 1. / (1. + 0.72 * x2 + 1.9 * y2);
            let stellar = 0.24 * (0.5 + 0.5 * (x * 2.95 + row_spectrum + e2 * 0.3).sin());
            let gas_y = y + 0.17 * x + 0.098 * (x * 1.7 + t * 0.12).sin();
            let gas = (1. - 1.43 * gas_y.abs()).max(0.).powi(3);
            let haze = sky * black_vignette * (0.041 + gas * (0.155 + stellar * 0.38));
            let mut rgb = [0.003, 0.004, 0.009];
            add(&mut rgb, deep, haze);
            add(&mut rgb, balance, haze * 0.10 * stellar);

            // A sparse, stable background. Near the hero it is obscured by glass.
            let h = hash(i as u32, j as u32);
            if h & 127 < 3 && x2 + y2 > 0.48 {
                let alpha = (0.021 + 0.070 * ((h >> 14) & 15) as f32 / 15.)
                    * sky * (0.65 + 0.35 * black_vignette);
                add(&mut rgb, tint(ink, [0.80, 0.88, 1.], 0.62), alpha);
            }

            // Fixed observation-plane horizon, and the echo ellipse foreshortened
            // behind the aperture. Neither is a UI overlay or floating text.
            let skew = y + 0.085 * x;
            let r_orbit = (x2 * 0.34 + skew * skew * 5.7).sqrt();
            let near_arc = cubic((skew + 0.04 + 0.14 * x) * 2.8);
            let orbit_distance = (r_orbit - 0.94 - 0.16 * trail - 0.13 * near).abs();
            add(&mut rgb, ink, echo * stroke(orbit_distance, 0.012, aa * 1.12)
                * (0.17 + 0.48 * near_arc));
            let ghost_orbit = r_orbit - 1.16 - echo_stretch * trail * 0.29;
            if near_arc > 0.01 {
                add(&mut rgb, balance, echo * trail * stroke(ghost_orbit, 0.005, aa)
                    * (0.11 + 0.55 * near_arc));
            }

            let radial2 = x2 + yc * yc;
            if radial2 < 1.42 {
                let r = radial2.sqrt();
                let d = r - radius;
                let behind = 1. - cubic((r - radius + 0.09) / 0.09);

                // Near-black centre is a physical occluder, not more graphics.
                let attenuation = 1. - behind * (0.92 - reveal * 0.23);
                rgb[0] *= attenuation;
                rgb[1] *= attenuation;
                rgb[2] *= attenuation;
                let glare = (1. - d.abs() / (0.22 + near * 0.04)).max(0.).powi(3);
                add(&mut rgb, ink, glare * carrier * (0.18 + 0.09 * energy + reveal * 0.18));
                let sy = yc - (x * 0.25 + 0.033 * e1).sin() * 0.42;
                let glass = stroke(sy + 0.11, 0.005, aa * 1.28)
                    * behind * cubic((x + 0.48) * 2.7);
                add(&mut rgb, balance, glass * carrier * (0.07 + 0.25 * near));
                let glass2 = stroke(sy - 0.20 - 0.03 * e2, 0.004, aa)
                    * behind * cubic((0.65 - x) * 3.1);
                add(&mut rgb, ink, glass2 * carrier * (0.05 + 0.16 * voice));
                // Materialised light seen THROUGH the aperture. Preserve black
                // regardless of exposure outside the narrow crossed caustics.
                if reveal > 0.01 && behind > 0.006 {
                    let fold = x * 0.325 + 0.071 * (x * 6.1 + e1).sin();
                    let emission = stroke(y - fold, 0.013, aa * 2.20)
                        * (1. - (x * 0.98).abs()).max(0.).powi(2);
                    let return_line = stroke(y + fold * 0.79 + 0.055, 0.010, aa * 1.52)
                        * cubic((0.49 - (x - 0.12).abs()) / 0.49);
                    let fin = (1. - (r - 0.218 - 0.045 * aperture).abs() / 0.121).max(0.).powi(3);
                    add(&mut rgb, polished, emission * behind * reveal * 0.70);
                    add(&mut rgb, balance, return_line * behind * reveal * 0.58);
                    add(&mut rgb, ink, fin * reveal * 0.18);
                    // Interior throat/cross section. Unlike a flat painted
                    // inner circle it has a lit foreground lip and a smaller,
                    // offset opening set back into darkness.
                    let throat_x = x + 0.095 * e2 - 0.045 * direction;
                    let throat_y = (y + 0.044 - 0.09 * throat_x) * 1.47;
                    let throat = (0.69 * throat_x * throat_x + throat_y * throat_y).sqrt();
                    let lip = stroke(throat - 0.386 - 0.095 * aperture, 0.021, aa * 1.52)
                        * (0.18 + 0.82 * cubic(0.54 - 2.65 * throat_y));
                    let far = stroke(throat - 0.238 - 0.05 * aperture, 0.010, aa * 1.20)
                        * (0.26 + 0.74 * cubic(0.53 + 3.0 * throat_y));
                    let bright = (1. - ((throat_y + 0.04) * 3.6).abs()).max(0.).powi(2)
                        * (1. - (throat_x * 3.5).abs()).max(0.);
                    add(&mut rgb, tint(polished, ink, 0.27), lip * behind * reveal * 0.69);
                    add(&mut rgb, balance, far * behind * reveal * 0.69);
                    add(&mut rgb, polished, bright * behind * reveal * 0.31);
                }
                let pin = (orbit_distance + 0.4 * r).clamp(0., 1.);
                if r < 0.20 {
                    let iris = if near > 0.01 { 0.10 + near * 0.11 } else { 0.078 };
                    add(&mut rgb, ink, stroke(r - iris, 0.006, aa * 0.80)
                        * near * (0.19 + 0.13 * kick) * (1. - pin * 0.45));
                }

                if d.abs() < 0.196 {
                    let nx = x / r.max(0.10);
                    let ny = yc / r.max(0.10);
                    let angle = yc.atan2(x);
                    // This large diagonal cut and small counter-cut never rotate:
                    // they are the logo-like identifying mark in every chapter.
                    let cut = cubic((0.942 - (nx * 0.861 - ny * 0.509)) * 24.);
                    let counter = cubic((0.983 - (-0.917 * nx + 0.399 * ny)) * 35.);
                    let solid = cut * counter;
                    let relief = (0.50 - 0.31 * ny + 0.19 * nx).clamp(0., 1.);
                    let ribs = 0.43 + 0.57 * (0.5 + 0.5 * (angle * 27.0).cos());
                    let rivet = (0.5 + 0.5 * (angle * 11.).cos()).powi(6);
                    let steel = stroke(d + 0.043, 0.049 + 0.017 * charged, aa)
                        * solid * (0.42 + 0.58 * relief);
                    let finish = tint(balance, deep, 0.27 - 0.10 * charged);
                    add(&mut rgb, finish, steel * carrier * (0.60 + 0.30 * charged));
                    let chamfer = stroke(d + 0.082, 0.011, aa)
                        * solid * (0.25 + 0.75 * relief);
                    add(&mut rgb, balance, chamfer * carrier * (0.26 + 0.61 * ribs));
                    let discipline = 0.18 + 0.82 * cubic((0.83 - direction * nx + ny * 0.31)
                        * carrier_front - 0.10);
                    let specular = 0.28 + 0.53 * relief + 0.19 * ((nx + ny) * e2 * 7.).cos();
                    let rim = stroke(d, 0.020 + 0.017 * charged + 0.006 * near, aa) * solid;
                    add(&mut rgb, polished, rim * carrier * discipline * specular * 1.27);
                    // The receiver genuinely assembles; it has 12 engraved
                    // sectors and the growing charged portion is continuous.
                    let phase = ((angle + 0.535) * direction / std::f32::consts::TAU)
                        .rem_euclid(1.);
                    let sector = (phase * 12.).fract();
                    let stave = cubic((sector - 0.09) * 21.) * cubic((0.91 - sector) * 21.);
                    let charged_band = stroke(d - 0.090, 0.012, aa)
                        * solid * stave * cubic((charged * 1.02 - phase) * 13.);
                    add(&mut rgb, ink, charged_band * (0.12 + 0.45 * charged + 0.15 * spark));
                    if matches!(frame.chapter, Chapter::Reveal) {
                        // Opening teeth articulate around the same fixed rim.
                        let tooth = stroke(d + 0.131, 0.022 + 0.012 * aperture, aa)
                            * solid * (0.50 + 0.50 * (angle * 9.0).cos()).powi(3);
                        add(&mut rgb, balance, tooth * reveal * (0.36 + 0.22 * kick));
                    }
                    let inscription = stroke(d - 0.053, 0.009, aa)
                        * cut * (0.13 + 0.58 * rivet);
                    add(&mut rgb, ink, inscription * carrier * (0.22 + 0.31 * lock));
                    let metal_gap_ends = stroke(0.944 - (nx * 0.861 - ny * 0.509), 0.009, 0.015)
                        * stroke(d + 0.03, 0.045, aa);
                    add(&mut rgb, balance, metal_gap_ends * (0.21 + 0.33 * carrier));
                }

                let tail = ((x - orbital_x) * (x - orbital_x)
                    + ((y - orbital_y) * 1.15).powi(2)).sqrt();
                add(&mut rgb, polished, (1. - tail / 0.18).max(0.).powi(3)
                    * (0.41 + 0.38 * voice + 0.23 * spark));
                add(&mut rgb, ink, stroke(tail, 0.020 + 0.005 * spark, aa)
                    * (0.26 + 0.35 * voice + 0.23 * spark));
            }

            // One outgoing rim on the reveal, then a dim trail. The blacks
            // do not lift, other accents never flash the entire panel.
            if near > 0.015 {
                let r_out = (x2 * 0.62 + 1.67 * y2).sqrt();
                let a = stroke(r_out - wavefront, 0.018, aa * 1.36)
                    * cubic((0.83 - y.abs()) * 3.7);
                add(&mut rgb, polished, a * near * (0.60 + 0.13 * kick));
                let following = stroke(r_out - wavefront + 0.17, 0.010, aa)
                    * cubic((0.64 - y.abs()) * 3.0);
                add(&mut rgb, ink, following * near * 0.33);
            }
            // Linked optical channels fire OUT of the same piece of glass.
            // Their branching and depth only become readable on the reveal.
            // Low contrast settles back to a slightly asymmetric scar in Echo.
            let wing = x.abs() - radius * 0.56;
            if wing > 0.0 && (reveal > 0.01 || trail > 0.18) {
                let side = x.signum();
                let travel = 0.36 + 2.75 * cubic(flight * 1.18);
                let passed = cubic((travel - wing) / 0.26);
                let afterimage = if matches!(frame.chapter, Chapter::Echo) {
                    trail * 0.26
                } else { 0.0 };
                let y0 = 0.225 * side - 0.12 * side * wing;
                let turn = (0.32 * wing + 0.067 * wing * wing).min(0.98);
                let split = 0.04 + 0.14 * wing;
                let main = y0 + side * turn + 0.016 * e1;
                let core = stroke(y - main, 0.013, aa * 1.16);
                let sheath = stroke(y - main - side * split, 0.010, aa * 1.84);
                let reflection = stroke(y + main * 0.67 - side * split * 0.54, 0.007, aa);
                let harmonic = 0.25 + 0.75 * (1. - wing * 0.36).max(0.);
                let front = (core * 0.55 + sheath * 0.15) * passed * reveal;
                add(&mut rgb, tint(polished, ink, 0.29), front * harmonic);
                add(&mut rgb, balance, reflection * harmonic
                    * (passed * reveal * 0.16 + afterimage * 0.51));
                if reveal > 0.04 {
                    let node_x = ((travel - wing) / 0.55).clamp(0., 1.);
                    let wave_glint = node_x * (1. - node_x) * 4.;
                    add(&mut rgb, polished, core * passed * reveal * wave_glint * 0.26);
                }
            }
            // Receive the small VDJ accents along the moving horizontal handoff,
            // with no extra texture upload or cut to a different shot.
            if edge_event > 0.04 && x.abs() > 0.70 {
                let w = 0.56 + edge_event * 0.38;
                let xh = (direction * x - 1.11).abs();
                let lateral = (1. - xh / w).max(0.).powi(2);
                add(&mut rgb, ink, lateral * edge_event * 0.25
                    * stroke(y + 0.40 - 0.18 * direction * x, 0.009, aa));
            }
            *px = [rgb[0].min(1.04), rgb[1].min(1.04), rgb[2].min(1.12)];
        }
    }
}
