//! Localized accents over the screen program, not a full-screen strobe.
use crate::audio_detail::MicroHit;

pub(crate) fn paint(grid: &mut [[f32; 3]], cols: usize, rows: usize, hit: MicroHit) {
    let strength = hit.strength * (1.0 - hit.age_ms / 155.0).clamp(0.0, 1.0);
    if strength < 0.035 || rows < 12 || cols < 24 || grid.len() < cols * rows {
        return;
    }
    let slot = hit.slot();
    let right = slot % 2 == 1;
    let second = slot >= 2;
    let roll = hit.roll();
    let color = hit.color();
    let low = hit.band == 0;
    // Rapid mid/high accents read as a narrow luminous rail at the edge,
    // not a whole-screen flash. Bass and ordinary isolated hits stay exact.
    let rail = if low { 0.0 } else { ((roll - 0.35) / 0.65).clamp(0.0, 1.0) };
    let travel = ((hit.age_ms * (0.075 + 0.09 * roll)) as usize).min(cols / 5);
    let lane = if low { rows - 6 } else if hit.band == 1 { (rows - 3).min(10) } else { 5 };
    let span = 9 + (roll * 9.0) as usize + if low { 4 } else { (rail * 5.0) as usize };
    for offset in 0..span {
        let edge_x = 3 + travel + offset + if second { 5 } else { 0 };
        if edge_x >= cols || rail > 0.0 && edge_x >= cols / 3 { break; }
        let x = if right { cols - 1 - edge_x } else { edge_x };
        let slope = if low { offset / 6 } else { offset / 4 };
        let center = if low { lane - slope } else { lane + slope };
        let fade = 1.0 - offset as f32 / span as f32;
        let gain_core = 0.85 + 0.24 * rail;
        // Five samples only for a rolling transient; its softer outer rails
        // fade with the same hit. Out-of-bounds rows never get painted.
        for (delta, gain) in [(-2i32, 0.18 * rail), (-1, 0.29+0.13*rail),
            (0, gain_core), (1, 0.36+0.12*rail), (2, 0.22*rail)] {
            if gain <= 0.0 { continue; }
            let row = center as i32 + delta;
            if row < 0 || row >= rows as i32 { continue; }
            let row = row as usize;
            let c = &mut grid[row * cols + x];
            let a = (gain * fade * strength).min(0.72);
            for i in 0..3 {
                c[i] += a * (0.72 * color[i] - 0.20 * c[i]);
                c[i] = c[i].min(1.32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accents_have_matching_side_and_leave_center_readable() {
        let mut pixels = [[0.1; 3]; 128 * 40];
        paint(&mut pixels, 128, 40, MicroHit {
            seq: 1, band: 2, strength: 1.0, age_ms: 30.0, gap_ms: 68.0,
        });
        let changed: Vec<_> = pixels.iter().enumerate()
            .filter(|(_, c)| **c != [0.1; 3]).map(|(i, _)| i).collect();
        assert!(changed.len() >= 30 && changed.len() <= 120);
        assert!(changed.iter().all(|i| i % 128 > 80));
        assert!(changed.iter().all(|&i| pixels[i][2] > pixels[i][0]));
    }

    #[test]
    fn rapid_upper_rails_are_bounded_and_do_not_cover_center() {
        let base = [0.1; 3];
        for seq in 1..=4 {
            for band in [1,2] {
                let mut slow = [base; 128*40];
                let mut fast = slow;
                let mut hit = MicroHit{seq,band,strength:0.9,age_ms:25.0,gap_ms:190.0};
                paint(&mut slow,128,40,hit);
                hit.gap_ms=43.0;paint(&mut fast,128,40,hit);
                let where_fast:Vec<_>=fast.iter().enumerate().filter(|(_,v)| **v!=base).map(|(i,_)|i).collect();
                let nslow=slow.iter().filter(|v| **v!=base).count();
                assert!(where_fast.len()>nslow && where_fast.len()<=125);
                assert!(where_fast.iter().all(|i| if seq%2==0 {i%128<42} else {i%128>=86}));
                assert!(fast.iter().flatten().all(|v| v.is_finite()&&*v<=1.32));
            }
        }
    }

    #[test]
    fn stale_accents_draw_nothing() {
        let mut pixels = [[0.1; 3]; 128 * 40];
        paint(&mut pixels, 128, 40, MicroHit {
            seq: 1, band: 2, strength: 1.0, age_ms: 155.0, gap_ms: 68.0,
        });
        assert!(pixels.iter().all(|c| *c == [0.1; 3]));
    }
}
