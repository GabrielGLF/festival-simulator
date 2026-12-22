//! Authored virtual performer gesture; mixer actions always take priority.
#[derive(Clone,Copy)]
pub(super) struct Cue {
    pub beat:f32, pub active:bool, pub reset:bool, pub holding:bool,
    pub drop_edge:bool, pub breakdown:bool, pub vocal:f32,
    pub trusted_countdown:Option<f32>, pub controls:f32,
}
#[derive(Default)]
pub(super) struct Hype { at:Option<f32>, last:Option<f32> }
fn smooth(a:f32,b:f32,x:f32)->f32{let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)}
impl Hype {
    pub fn update(&mut self,c:Cue)->f32 {
        let jumped=self.last.is_some_and(|last|c.beat-last>4.0||c.beat-last< -0.5);
        self.last=Some(c.beat);
        if !c.active||c.reset||c.holding||jumped {self.at=None;return 0.0;}
        if c.drop_edge {self.at=Some(c.beat);}
        let after=self.at.map_or(0.0,|at|{
            let age=c.beat-at;
            if age>=1.8{0.0}else{smooth(-0.04,0.25,age)*(1.0-smooth(0.8,1.8,age))}
        });
        if self.at.is_some_and(|at|c.beat-at>=1.8){self.at=None;}
        let anticipate=c.trusted_countdown.filter(|&b|(0.0..=2.8).contains(&b))
            .map_or(0.0,|b|(1.0-smooth(0.1,2.8,b))*0.82);
        let phase=c.beat.rem_euclid(16.);
        let vocal=if c.breakdown {
            smooth(0.62,0.88,c.vocal)*smooth(8.8,10.0,phase)
                *(1.0-smooth(12.5,14.0,phase))*0.65
        }else{0.0};
        let reserve=1.0-smooth(0.10,0.55,c.controls);
        after.max(anticipate).max(vocal)*reserve
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 fn cue(beat:f32)->Cue{Cue{beat,active:true,reset:false,holding:false,drop_edge:false,breakdown:false,vocal:0.,trusted_countdown:None,controls:0.}}
 #[test]fn raises_only_on_trusted_countdown_or_real_impact(){
    let mut h=Hype::default();
    assert_eq!(h.update(cue(8.)),0.);
    assert!(h.update(Cue{trusted_countdown:Some(0.3),..cue(8.1)})>0.7);
    assert_eq!(h.update(Cue{drop_edge:true,..cue(8.2)}),smooth(-0.04,0.25,0.));
    assert!(h.update(cue(8.6))>0.95);
    assert_eq!(h.update(cue(10.1)),0.);
 }
 #[test]fn live_controls_have_priority_even_during_a_drop(){
    let mut h=Hype::default();h.update(Cue{drop_edge:true,..cue(3.)});
    assert_eq!(h.update(Cue{controls:0.9,..cue(3.4)}),0.);
 }
 #[test]fn vocal_gesture_is_bounded_and_optional(){
    let mut h=Hype::default();
    assert_eq!(h.update(cue(11.)),0.);
    assert!(h.update(Cue{breakdown:true,vocal:0.95,..cue(11.1)})>0.6);
    assert_eq!(h.update(Cue{breakdown:true,vocal:0.95,..cue(15.)}),0.);
 }
 #[test]fn silence_holding_resume_and_seek_clear_gesture(){
    for mode in 0..4 {
      let mut h=Hype::default();h.update(Cue{drop_edge:true,..cue(3.)});
      let mut c=cue(3.4);
      match mode{0=>c.active=false,1=>c.holding=true,2=>c.reset=true,_=>c.beat=100.}
      assert_eq!(h.update(c),0.);assert_eq!(h.update(cue(c.beat+0.2)),0.);
    }
 }
}
