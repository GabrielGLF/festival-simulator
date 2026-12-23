//! Ornament-only wheel trim. Existing six strips per cabin are reused;
//! no change to cabin positions, geometry count, physics, or draw buckets.
use std::f32::consts::TAU;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Finish{Ice,Field,Accent,Champagne}
pub const SEGMENTS:usize=6;
pub const WIDTH:f32=0.44;
pub const SPOKE_WIDTH:f32=0.28;
pub fn strip(cabin:usize,index:usize,cabins:usize,radius:f32)->(f32,f32,Finish){
    let n=(cabins.max(1)*SEGMENTS) as f32;
    let step=TAU/n;
    let angle=(cabin*SEGMENTS+index)as f32*step+0.35*step;
    // Length below chord pitch leaves a believable joint without losing
    // the silhouette at festival camera scale.
    let length=2.*radius.max(0.01)*(step*0.5).sin()*0.84;
    let finish=match index%SEGMENTS{
        0|1|4=>Finish::Ice,
        2=>Finish::Field,
        3=>if cabin%3==0{Finish::Accent}else{Finish::Field},
        _=>Finish::Champagne,
    };
    (angle,length,finish)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn same_piece_count_and_coherent_rim(){
        let n=12*SEGMENTS;let pitch=TAU/n as f32;
        let mut first=None;let mut last=0.;let mut accent=0;let mut warm=0;
        for c in 0..12 {for i in 0..SEGMENTS {
            let (a,l,f)=strip(c,i,12,23.);
            if first.is_none(){first=Some(a);}else{assert!((a-last-pitch).abs()<0.00001);}
            assert!((1.55..1.75).contains(&l));last=a;
            if f==Finish::Champagne{warm+=1;}if f==Finish::Accent{accent+=1;}
        }}
        assert!((first.unwrap()+TAU-last-pitch).abs()<0.00001);
        assert_eq!(warm,12);assert_eq!(accent,4);
        assert_eq!(n,72);
    }
    #[test]fn legible_trim_width_without_overlapping_pitch(){
        let (_,l,_)=strip(0,0,12,23.);
        let chord=46.*(TAU/144.).sin();
        assert!(l/chord>0.80&&l/chord<0.9);
        assert!(WIDTH>0.2&&WIDTH<0.5&&SPOKE_WIDTH<WIDTH);
    }
}
