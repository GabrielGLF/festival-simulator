//! Camera-facing optical accent for the existing stage-light flare.
//! A source behind the camera cannot produce this frontal streak; preserve
//! its current artistic strength when the viewer faces the incoming ray.
#[inline]
pub(super) fn facing_gain(facing: f32) -> f32 {
    if !facing.is_finite() || facing <= 0.0 {
        return 0.0;
    }
    // Smooth shoulder beyond the central view; no abrupt edge as FPV turns.
    let t = (facing / 0.65).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rear_and_side_sources_do_not_draw_a_frontal_streak() {
        for dot in [-1.0, -0.6, -0.01, 0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(facing_gain(dot), 0.0);
        }
    }
    #[test]
    fn direct_source_preserves_original_artistic_intensity() {
        for dot in [0.65, 0.8, 1.0] {
            assert_eq!(facing_gain(dot), 1.0);
        }
    }
    #[test]
    fn smooth_monotonic_turn_of_camera_no_brightness_jump() {
        let mut prev = 0.0;
        for i in 0..=1000 {
            let g = facing_gain(i as f32 / 1000.0);
            assert!(g >= prev && g <= 1.0);
            assert!(g - prev < 0.003);
            prev = g;
        }
    }
    #[test]
    fn direct_beam_wins_over_brighter_rear_candidate() {
        let rear = 0.75 * facing_gain(-0.9);
        let front = 0.24 * facing_gain(0.95);
        assert!(front > rear);
    }
}
