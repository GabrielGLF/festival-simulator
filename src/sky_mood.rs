//! The three existing auroras provide slow musical atmosphere, not another
//! beat effect. No additional lights, geometry, textures or material writes.
#[derive(Clone,Copy,Debug)]
pub(super) struct Cue<'a> {
    pub state:&'a str,
    pub playing:bool,
    pub silence:bool,
    pub holding:bool,
    pub drop_active:bool,
    pub energy:f32,
    pub accent:[f32;3],
}
pub(super) struct Mood { gain:f32, tint:[f32;3], color_mix:f32 }
impl Default for Mood{
    fn default()->Self{Self{gain:1.0,tint:[0.35,0.60,1.0],color_mix:0.0}}
}
impl Mood {
    pub fn update(&mut self,c:Cue<'_>,dt:f32){
        let (gain,mix,tint)=if !c.playing||c.silence||c.holding {
            (0.70,0.10,[0.32,0.56,1.0])
        } else {
            let peak=c.accent[0].max(c.accent[1]).max(c.accent[2]).max(0.1);
            let hue=c.accent.map(|v|(v/peak).clamp(0.0,1.0));
            let e=c.energy.clamp(0.0,1.0);
            if c.drop_active||c.state=="DROP" {
                // Leave the visual foreground for beams and the sparks,
                // rather than turning the stage backdrop into a strobe.
                (0.90,0.08,hue)
            } else {
                match c.state {
                    "BREAKDOWN"=>(1.06,0.12,[0.30,0.54,1.0]),
                    "BUILDUP"=>(0.96+0.14*e,0.16,hue),
                    "HIGH_ENERGY"=>(1.04,0.10,hue),
                    _=>(0.96,0.10,hue)
                }
            }
        };
        // Intentionally measured in seconds, not a pulse on each kick.
        let k=(dt.clamp(0.0,0.10)*0.86).min(1.0);
        self.gain+=(gain-self.gain)*k;
        self.color_mix+=(mix-self.color_mix)*k;
        for i in 0..3{self.tint[i]+=(tint[i]-self.tint[i])*k;}
    }
    pub fn apply(&self,base:[f32;3])->[f32;3]{
        let peak=base[0].max(base[1]).max(base[2]);
        std::array::from_fn(|i|(base[i]+(peak*self.tint[i]-base[i])*self.color_mix)*self.gain)
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 fn cue(state:&str)->Cue<'_>{Cue{state,playing:true,silence:false,holding:false,drop_active:false,energy:0.9,accent:[1.0,0.2,0.1]}}
 fn settle(c:Cue<'_>)->Mood {let mut m=Mood::default();for _ in 0..600{m.update(c,1.0/60.0);}m}
 #[test] fn distinct_musical_chapters_keep_the_sky_secondary(){
   let b=settle(cue("BREAKDOWN"));let d=settle(cue("DROP"));let u=settle(cue("BUILDUP"));
   assert!(b.gain>d.gain&&u.gain>d.gain);assert!(u.gain<1.11);
   assert!(d.gain>0.89);
 }
 #[test] fn false_drop_or_silence_does_not_flash(){
   for c in [Cue{holding:true,..cue("DROP")},Cue{silence:true,..cue("DROP")},Cue{playing:false,..cue("DROP")}]{
     let m=settle(c);assert!(m.gain<0.71);assert!(m.tint[2]>m.tint[0]);
   }
 }
 #[test] fn initial_aurora_is_exact_original(){
   let base=[0.02,0.26,0.30];assert_eq!(Mood::default().apply(base),base);
 }
 #[test] fn smooth_changes_on_resume_without_overshooting(){
   let mut m=settle(Cue{holding:true,..cue("DROP")});let prev=m.gain;
   m.update(cue("BUILDUP"),30.0);
   assert!(m.gain>prev&&m.gain-prev<0.04);
 }
 #[test] fn existing_aurora_spectra_retain_distinct_colors(){
   let m=settle(cue("BUILDUP"));
   let teal=m.apply([0.02,0.26,0.30]);
   let violet=m.apply([0.14,0.05,0.32]);
   assert!(teal[1]>teal[0]&&violet[0]>violet[1]);
   assert!(teal.iter().all(|&x|x<0.334));assert!(violet.iter().all(|&x|x<0.356));
 }
}
