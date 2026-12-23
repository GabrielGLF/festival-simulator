//! Camera travel and shot age follow completed musical time, not an
//! absolute deck position that can seek or resynchronize. Musical cuts
//! still use the original beat/phrase clock; holds and movement do not
//! rewind or teleport when the Bridge corrects the beat.
#[derive(Default)]
pub(super) struct Clock {
    anchor:Option<f32>,
    now:f32,
    jumped:bool,
}
impl Clock {
    pub fn update(&mut self,beat:f32,playing:bool,resuming:bool){
        self.jumped=false;
        if !beat.is_finite(){self.jumped=true;return}
        let Some(old)=self.anchor else{
            // Preserve the original starting pose, including fixed-beat QA.
            self.now=beat;
            self.anchor=Some(beat);
            self.jumped=true;
            return;
        };
        let step=beat-old;
        if resuming||!(-0.6..=2.0).contains(&step){
            // Acknowledge the new deck clock without traversing missing
            // beats. The next valid positive sample resumes motion.
            self.anchor=Some(beat);self.jumped=true;
        }else if !playing {
            // A normal pause freezes age without falsely suppressing the
            // existing director's quiet/silence camera composition.
            self.anchor=Some(beat);
        }else if step>0.0{
            // A correction within the tolerance may still exceed the usual
            // visual step. Never traverse more than half a beat in one frame.
            self.now+=step.min(0.5);
            self.anchor=Some(beat);
        }
        // Small backward PLL corrections retain the high-water anchor.
    }
    pub fn now(&self)->f32{self.now}
    pub fn jumped(&self)->bool{self.jumped}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn normal_motion_tracks_musical_beats_and_fixed_qa(){
        let mut c=Clock::default();c.update(107.1,true,false);
        assert_eq!(c.now(),107.1);assert!(c.jumped());
        for i in 1..600{let b=107.1+i as f32*0.02;c.update(b,true,false);
            assert!((c.now()-b).abs()<0.0002);assert!(!c.jumped());}
    }
    #[test] fn forward_backward_seek_resume_and_pause_do_not_jump(){
        let mut c=Clock::default();c.update(100.0,true,false);c.update(100.2,true,false);
        let age=c.now();
        for (beat,playing,resume) in [(2000.0,true,false),(12.0,true,false),(120.0,true,true),(130.0,true,true)]{
            c.update(beat,playing,resume);assert_eq!(c.now(),age);assert!(c.jumped());
        }
        c.update(130.3,false,false);assert_eq!(c.now(),age);assert!(!c.jumped());
        c.update(130.4,true,false);assert!((c.now()-age-0.1).abs()<0.0001);
    }
    #[test] fn pll_backwards_correction_is_neither_rewind_nor_double_count(){
        let mut c=Clock::default();c.update(100.4,true,false);let a=c.now();
        c.update(100.2,true,false);assert_eq!(a,c.now());
        c.update(100.4,true,false);assert_eq!(a,c.now());
        c.update(100.5,true,false);assert!((c.now()-a-0.1).abs()<0.0001);
    }
    #[test] fn manual_hold_and_fpv_cooldown_do_not_expire_on_seek(){
        let mut c=Clock::default();c.update(50.0,true,false);
        let hold_until=c.now()+32.0;let fpv_start=c.now();
        c.update(250.0,true,false);
        assert_eq!(hold_until-c.now(),32.0);assert_eq!(c.now()-fpv_start,0.0);
        c.update(250.1,true,false);assert!((hold_until-c.now()-31.9).abs()<0.0001);
    }
    #[test] fn invalid_sample_and_large_single_frame_correction_are_bounded(){
        let mut c=Clock::default();c.update(50.0,true,false);
        c.update(f32::NAN,true,false);assert_eq!(c.now(),50.0);assert!(c.jumped());
        c.update(51.9,true,false);assert_eq!(c.now(),50.5);
        c.update(52.0,true,false);assert!((c.now()-50.6).abs()<0.0001);
    }
}
