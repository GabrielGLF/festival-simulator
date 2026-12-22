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
    let travel = ((hit.age_ms * (0.075 + 0.09 * roll)) as usize).min(cols / 5);
    let lane = if low { rows - 6 } else if hit.band == 1 { (rows - 3).min(10) } else { 5 };
    let span = 9 + (roll * 9.0) as usize + if low { 4 } else { 0 };
    for offset in 0..span {
        let edge_x = 3 + travel + offset + if second { 5 } else { 0 };
        if edge_x >= cols { break; }
        let x = if right { cols - 1 - edge_x } else { edge_x };
        let slope = if low { offset / 6 } else { offset / 4 };
        let center = if low { lane - slope } else { lane + slope };
        let fade = 1.0 - offset as f32 / span as f32;
        for (row, gain) in [(center - 1, 0.29), (center, 0.85), (center + 1, 0.36)] {
            if row >= rows { continue; }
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
        assert!(changed.len() >= 30 && changed.len() < 90);
        assert!(changed.iter().all(|i| i % 128 > 80));
        assert!(changed.iter().all(|&i| pixels[i][2] > pixels[i][0]));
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
