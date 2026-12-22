//! Fast notes echo in existing architectural LED banks. This deliberately
//! reuses the four physical laser micro lanes instead of introducing
//! new cues, fixture entities, material assets or a global strobe.
#[derive(Clone, Copy, Default)]
struct Accent { pulse: f32, tint: [f32;3] }
#[derive(Default)]
pub(super) struct Banks { slots:[Accent;4] }
impl Banks {
    /// In delivery order (newest first), just like the micro laser lanes.
    pub fn push(&mut self, slot:usize, pulse:f32, tint:[f32;3], roll:f32) {
        let Some(a)=self.slots.get_mut(slot) else{return};
        if a.pulse>0.0||pulse<0.035{return;}
        *a=Accent{pulse:pulse.clamp(0.0,1.0)*(0.77+0.23*roll.clamp(0.0,1.0)),tint};
    }
    pub fn any(&self)->bool {self.slots.iter().any(|a|a.pulse>0.0)}
    pub fn apply(&self, kind:u8, order:f32, rgb:[f32;3])->[f32;3]{
        let Some(slot)=bank(kind,order) else{return rgb};
        let accent=self.slots[slot];
        if accent.pulse<=0.0{return rgb;}
        let peak=rgb[0].max(rgb[1]).max(rgb[2]);
        // No floor, so there is no light invented during a dark cue.
        let tint_mix=accent.pulse*if kind==1{0.40}else{0.33};
        let gain=1.0+accent.pulse*if kind==1{0.18}else{0.14};
        std::array::from_fn(|i| (rgb[i]+(peak*accent.tint[i]-rgb[i])*tint_mix)*gain)
    }
}
/// Wing orders are distinct across the two physical panels on each side.
/// Shared trim materials retain the existing order grouping; center and
/// full-width booth strip never take part in these fast color accents.
pub(super) fn bank(kind:u8,order:f32)->Option<usize>{
    match kind {
        0 if order<0.75=>Some(2),
        0 if order<1.75=>Some(0),
        0 if order>3.25=>Some(3),
        0 if order>2.25=>Some(1),
        1 if order<0.375=>Some(2),
        1 if order<1.75=>Some(0),
        1 if order>3.625=>Some(3),
        1 if order>2.25=>Some(1),
        _=>None,
    }
}
pub(super) fn allowed(holding:bool,blackout:f32,impact:f32,pre_drop:Option<f32>,impact_edge:bool)->bool{
    !holding&&blackout<0.72&&impact<0.78&&!impact_edge
        &&!pre_drop.is_some_and(|b|(0.0..0.65).contains(&b))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn wing_panels_follow_distinct_physical_lanes(){
        assert_eq!([bank(1,0.5),bank(1,3.5),bank(1,0.25),bank(1,3.75)],
            [Some(0),Some(1),Some(2),Some(3)]);
        assert_eq!(bank(0,2.0),None);assert_eq!(bank(2,2.0),None);
    }
    #[test] fn no_hits_is_exact_original_and_dark_stays_dark(){
        let c=[0.15,0.6,1.3];let mut b=Banks::default();
        assert_eq!(b.apply(1,0.5,c),c);assert!(!b.any());
        b.push(0,1.0,[0.12,0.89,1.0],1.0);
        assert_eq!(b.apply(1,0.5,[0.0;3]),[0.0;3]);
        assert_eq!(b.apply(1,3.5,c),c);
    }
    #[test] fn high_notes_are_cool_bass_is_warm_and_bounded(){
        let c=[0.6;3];let mut b=Banks::default();
        b.push(0,1.0,[0.12,0.89,1.0],1.0);
        b.push(1,1.0,[1.0,0.30,0.055],1.0);
        let hi=b.apply(1,0.5,c);let low=b.apply(1,3.5,c);
        assert!(hi[2]>hi[0] && low[0]>low[2]);
        assert!(hi.iter().chain(low.iter()).all(|x|*x<=0.6*1.181));
        assert_eq!(b.apply(2,2.0,c),c);
    }
    #[test] fn newest_hit_wins_and_rolls_distribute(){
        let mut b=Banks::default();
        b.push(0,0.8,[0.1,0.9,1.0],1.0);
        let before=b.apply(1,0.5,[0.5;3]);
        b.push(0,1.0,[1.0,0.2,0.1],1.0);
        assert_eq!(b.apply(1,0.5,[0.5;3]),before);
        for i in 1..4{b.push(i,0.85,[0.8,0.25,1.0],1.0);}
        for order in [0.25,0.5,3.5,3.75]{assert_ne!(b.apply(1,order,[0.5;3]),[0.5;3]);}
    }
    #[test] fn protect_structural_cues_and_reject_expired_pulse(){
        assert!(allowed(false,0.1,0.1,None,false));
        assert!(!allowed(true,0.0,0.0,None,false));
        assert!(!allowed(false,0.8,0.0,None,false));
        assert!(!allowed(false,0.0,0.8,None,false));
        assert!(!allowed(false,0.0,0.0,Some(0.20),false));
        assert!(!allowed(false,0.0,0.0,None,true));
        let mut b=Banks::default();b.push(1,0.02,[1.0;3],1.0);assert!(!b.any());
    }
}
