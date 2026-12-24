//! Visual-only optical profile for the four existing virtual micro-accent slots.
//! No devices, emitted power, laser hardware or physical control.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Optics {pub rail:bool,pub width:f32,pub gain:f32}

pub(crate) fn profile(band:u8, roll:f32, protected:bool)->Optics {
    let neutral=Optics{rail:false,width:if band==0{0.24}else{0.19},gain:1.0};
    if protected||band==0||!roll.is_finite()||roll<=0.48{return neutral;}
    let weight=((roll-0.48)/0.52).clamp(0.0,1.0);
    Optics{rail:true,width:0.19+0.035*weight,gain:1.0+0.10*weight}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_rapid_mid_and_upper_accents_get_a_readable_rail(){
        for band in 0..3 {
            for i in 0..=100 {
                let roll=i as f32/100.0;
                let a=profile(band,roll,false);
                let b=profile(band,roll,true);
                assert_eq!(b,profile(band,0.0,false));
                assert!(a.width.is_finite()&&a.gain.is_finite());
                assert!(a.width<=0.24&&a.gain<=1.11);
                assert_eq!(a.rail,band>0&&roll>0.48);
                if !a.rail{assert_eq!(a,b);}
            }
        }
        assert!(!profile(2,f32::NAN,false).rail);
    }
}
