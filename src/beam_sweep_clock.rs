//! Continuous beat-domain oscillator for the existing moving heads.
//! Changing tempo or show family changes velocity, not position. The
//! intensity/strobe/micro-transient cues still use their original clocks.
#[derive(Default)]
pub(super) struct Clock {
    anchor: Option<f32>,
    cycles: f64,
    prev_rate: f32,
}
impl Clock {
    pub fn update(&mut self, beat: f32, rate: f32, playing: bool, resuming: bool) -> f32 {
        let rate = if rate.is_finite() { rate.max(0.0) } else { 0.0 };
        if !beat.is_finite() {
            return self.radians();
        }
        let Some(old) = self.anchor else {
            // Preserve the initial look, including fixed-beat QA fixtures.
            self.cycles = (f64::from(beat) * f64::from(rate)).rem_euclid(1.0);
            self.anchor = Some(beat);
            self.prev_rate = rate;
            return self.radians();
        };
        let step = beat - old;
        if resuming || !playing || !(-0.5..=2.0).contains(&step) {
            // Track any clock resynchronization without traversing the
            // missing beats in a single rendered frame.
            self.anchor = Some(beat);
        } else if step > 0.0 {
            let speed = (f64::from(rate) + f64::from(self.prev_rate)) * 0.5;
            self.cycles = (self.cycles + f64::from(step) * speed).rem_euclid(1.0);
            self.anchor = Some(beat);
        }
        // A small backwards PLL correction doesn't rewind or count twice.
        self.prev_rate = rate;
        self.radians()
    }
    fn radians(&self) -> f32 {
        (self.cycles * std::f64::consts::TAU) as f32
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn dist(a:f32,b:f32)->f32{
        ((a-b+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)-std::f32::consts::PI).abs()
    }
    #[test]
    fn fixed_rate_preserves_old_pattern_and_fixed_qa_pose(){
        let mut c=Clock::default();
        for i in 0..1000 {
            let b=107.10+i as f32*0.03;
            let x=c.update(b,0.25,true,false);
            assert!(dist(x,b*0.25*std::f32::consts::TAU)<0.0001);
        }
        let a=c.update(165.0,0.25,true,true);
        assert_eq!(a,c.update(165.0,0.25,true,false));
    }
    #[test]
    fn late_set_rate_change_moves_without_teleport(){
        let mut c=Clock::default();
        let a=c.update(12345.31,0.125,true,false);
        let b=c.update(12345.34,0.66,true,false);
        assert!(dist(a,b)<0.10);
        let legacy=dist((12345.31f32*0.125*std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU),
                        (12345.34f32*0.66*std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU));
        assert!(legacy>0.5,"fixture must expose old phase jump: {legacy}");
    }
    #[test]
    fn pause_resume_and_seek_reanchor_without_replaying_motion(){
        let mut c=Clock::default();
        let a=c.update(86.1,0.5,true,false);
        assert_eq!(a,c.update(86.5,0.5,false,false));
        assert_eq!(a,c.update(512.0,0.7,true,true));
        assert_eq!(a,c.update(64.0,0.7,true,false));
        assert!(dist(a,c.update(64.03,0.7,true,false))<0.15);
    }
    #[test]
    fn clock_jitter_never_rewinds_or_double_counts(){
        let mut c=Clock::default();
        let a=c.update(30.5,0.5,true,false);
        assert_eq!(a,c.update(30.4,0.5,true,false));
        assert_eq!(a,c.update(30.5,0.5,true,false));
        let b=c.update(30.6,0.5,true,false);
        assert!(dist(b,a+0.1*0.5*std::f32::consts::TAU)<0.00001);
    }
    #[test]
    fn invalid_sample_holds_phase_and_valid_samples_recover(){
        let mut c=Clock::default();
        let a=c.update(50.5,0.25,true,false);
        assert_eq!(a,c.update(f32::NAN,0.25,true,false));
        assert_eq!(a,c.update(150.0,0.3,true,false));
        assert!(dist(a,c.update(150.03,0.3,true,false))<0.1);
    }
    #[test]
    fn frame_rate_independent_and_phase_is_bounded(){
        fn run(rate:u32)->f32{
            let mut c=Clock::default();
            for i in 0..=rate*20 {
                c.update(200.0+i as f32/rate as f32,0.31,true,false);
            }
            c.radians()
        }
        assert!(dist(run(30),run(120))<0.00001);
        assert!((0.0..=std::f32::consts::TAU).contains(&run(60)));
    }
}
