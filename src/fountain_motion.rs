//! Visual-only curves of the two ornamental park fountains.
pub(super) const OUTER_COUNT: usize = 8;
pub(super) const INNER_COUNT: usize = 6;
pub(super) const SEGMENTS: usize = 8;
pub(super) const BOWL_Y: f32 = 5.13;
pub(super) const BASIN_Y: f32 = 1.58;
pub(super) const MIN_GAIN: f32 = 0.42;
pub(super) const MAX_GAIN: f32 = 1.26;

pub(super) fn outer(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (0.48 + 3.46 * t, BOWL_Y + (BASIN_Y - BOWL_Y) * t + 13.6 * t * (1.0 - t))
}
pub(super) fn inner(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (0.20 + 1.65 * t, 12.8 * t * (1.0 - t))
}
pub(super) fn advance_gain(current: f32, energy: f32, silence: bool, dt: f32) -> f32 {
    let current = if current.is_finite() { current.clamp(MIN_GAIN, MAX_GAIN) } else { MIN_GAIN };
    let energy = if energy.is_finite() { energy.clamp(0.0, 1.0) } else { 0.0 };
    let target = if silence { MIN_GAIN } else { 0.62 + 0.64 * energy };
    let dt = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 };
    (current + (target - current) * (1.0 - (-dt * 2.8).exp())).clamp(MIN_GAIN, MAX_GAIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn streams_join_water_surfaces() {
        assert_eq!(outer(0.0), (0.48, BOWL_Y));
        assert!((outer(1.0).0 - 3.94).abs() < 1e-5);
        assert!((outer(1.0).1 - BASIN_Y).abs() < 1e-5);
        for t in [0.0,1.0] { assert_eq!(inner(t).1,0.0); }
    }
    #[test] fn bounded_smooth_arcs_fit_ornamental_basins() {
        let mut last = 0.0;
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let (r, y) = outer(t);
            assert!(r >= last && r <= 4.0);
            assert!(y >= BASIN_Y - 1e-5 && y < 8.0);
            last = r;
            let (inner_r, inner_y) = inner(t);
            assert!((0.19..=1.86).contains(&inner_r));
            assert!((0.0..=3.21).contains(&inner_y));
            assert!(inner_y * MAX_GAIN + BOWL_Y < 9.2);
        }
        assert!(outer(0.35).1 > BOWL_Y + 1.0);
    }
    #[test] fn high_energy_lifts_then_silence_retracts_without_a_jump() {
        let mut v = MIN_GAIN;
        for _ in 0..90 {
            let next = advance_gain(v,1.0,false,1.0/60.0);
            assert!(next >= v && next-v < 0.05); v=next;
        }
        assert!(v > 1.20);
        for _ in 0..90 {
            let next=advance_gain(v,0.0,true,1.0/60.0);
            assert!(next <= v && v-next < 0.05); v=next;
        }
        assert!(v < 0.46);
    }
    #[test] fn ignores_bad_time_and_bounds_bad_inputs() {
        assert_eq!(advance_gain(0.9,1.0,false,f32::NAN),0.9);
        assert_eq!(advance_gain(0.9,1.0,false,-1.0),0.9);
        assert!(advance_gain(f32::NAN, f32::NAN,false,1.0).is_finite());
        assert_eq!(advance_gain(0.9,1.0,false,9.0),advance_gain(0.9,1.0,false,0.05));
    }
    #[test] fn fixed_topology_budget() {
        assert_eq!((OUTER_COUNT,INNER_COUNT,SEGMENTS),(8,6,8));
        assert_eq!((OUTER_COUNT+INNER_COUNT)*(SEGMENTS+1)*7,882);
    }
}
