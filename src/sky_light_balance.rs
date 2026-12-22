//! Contrast for the *virtual* sky chapter. Only existing ray gains change;
//! beam shapes, motion, gates, audio micro accents and geometry stay intact.
#[derive(Default)]
pub(super) struct Balance { focus: f32 }
impl Balance {
    pub fn update(&mut self, active: bool, suspended: bool, dt: f32) -> f32 {
        if suspended { self.focus = 0.0; return 0.0; }
        // Quick, soft entrance before the burst; slightly slower release.
        let target = if active { 1.0 } else { 0.0 };
        let speed = if active { 8.0 } else { 3.5 };
        self.focus += (target - self.focus) * (dt.clamp(0.0, 0.05) * speed).min(1.0);
        if (target-self.focus).abs() < 0.001 { self.focus=target; }
        self.focus
    }
}
/// Keep the lower laser canopy exactly on the original music. Only
/// upward rays have a softer intensity, with a nonzero floor.
pub(super) fn ray_gain(focus: f32, direction_y: f32) -> f32 {
    let v = ((direction_y - 0.08) / 0.52).clamp(0.0,1.0);
    let sky = v*v*(3.0-2.0*v);
    1.0 - 0.52 * focus.clamp(0.0,1.0) * sky
}
pub(super) fn sky_fan_gain(focus: f32) -> f32 { 1.0 - 0.48 * focus.clamp(0.0,1.0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn neutral_is_bit_exact() {
        for i in -100..=100 { assert_eq!(ray_gain(0.0, i as f32/100.0), 1.0); }
        assert_eq!(sky_fan_gain(0.0),1.0);
    }
    #[test] fn floor_canopy_preserves_full_beat_modulation() {
        for y in [-1.0,-0.4,0.0,0.08] { assert_eq!(ray_gain(1.0,y),1.0); }
        assert!((ray_gain(1.0,1.0)-0.48).abs()<1e-6);
        assert!((sky_fan_gain(1.0)-0.52).abs()<1e-6);
    }
    #[test] fn gain_is_continuous_bounded_and_monotone() {
        let mut prev=1.0;
        for i in -100..=100 {
            let g=ray_gain(1.0,i as f32/100.0);
            assert!(g>=0.479&&g<=prev&&prev-g<0.02);
            prev=g;
        }
    }
    #[test] fn entrance_and_release_do_not_snap_or_linger() {
        let mut b=Balance::default();
        let initial=b.update(true,false,1.0/60.0);assert!(initial>0.0&&initial<0.15);
        for _ in 0..59 { b.update(true,false,1.0/60.0); }
        assert!(b.focus>0.99);
        let prev=b.focus;
        assert!(b.update(false,false,1.0/60.0)>prev-0.1);
        for _ in 0..179 { b.update(false,false,1.0/60.0); }
        assert_eq!(b.focus,0.0);
    }
    #[test] fn pause_resume_and_silence_cannot_keep_stale_focus() {
        let mut b=Balance::default();
        for _ in 0..60 { b.update(true,false,1.0/60.0); }
        assert_eq!(b.update(true,true,1.0),0.0);
        assert_eq!(b.update(false,false,1.0/60.0),0.0);
    }
}
