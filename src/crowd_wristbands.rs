//! One capped batch per existing dance-floor sector; LED bracelets are
//! attached to the same raised-arm impostors, not free-floating emitters.
//! The musical envelope is sampled only 12.5 Hz and never drives a new drop.
use std::f32::consts::TAU;

pub(super) const SECTORS:usize=8;
pub(super) const CAP_PER_SECTOR:usize=64;
pub(super) const ATTACH_FRACTION:f32=0.79;
const UPDATE_INTERVAL:f32=0.08;

pub(super) type P=[f32;2];
pub(super) fn arm_segments(variant:usize)->[(P,P);2] {
    let (l,r)=match variant%4{
        0=>([0.16,0.99],[0.84,0.99]),
        1=>([0.20,0.96],[0.74,0.72]),
        2=>([0.30,1.0],[0.70,1.0]),
        _=>([0.14,0.88],[0.86,0.94]),
    };
    [([0.33,0.76],l),([0.67,0.76],r)]
}

/// Four UV coordinates on the selected band's actual raised arm. The
/// rectangle stays inside the silhouette's 0.042 radius, below the hand,
/// and inside the original visible arm card's trimmed UV rectangle.
pub(super) fn wrist_quad(variant:usize, right:bool)->[P;4] {
    let segments=arm_segments(variant);
    let mut side=usize::from(right);
    if segments[side].1[1]<0.84 { side=1-side; }
    let (s,h)=segments[side];
    let dx=h[0]-s[0];let dy=h[1]-s[1];
    let len=dx.hypot(dy).max(1e-6);
    let t=[dx/len,dy/len];
    let cx=s[0]+dx*ATTACH_FRACTION;
    let cy=s[1]+dy*ATTACH_FRACTION;
    // Recover subpixel coverage without enlarging the silhouette:
    // a wide diffuser and a longer strip along the wrist, still below
    // the hand even on the shortest permitted arm.
    let half_length=0.024_f32.min(len*0.105);
    let tangent=[t[0]*half_length,t[1]*half_length];
    let across=[-t[1]*0.040,t[0]*0.040];
    let p=|u:f32,v:f32|[cx+u*across[0]+v*tangent[0],cy+u*across[1]+v*tangent[1]];
    [p(-1.,-1.),p(1.,-1.),p(1.,1.),p(-1.,1.)]
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Moment{Quiet,Breakdown,Groove,Build,Hold,High,Drop}

#[derive(Clone,Copy)]
pub(super) struct Cue{
    pub moment:Moment,pub energy:f32,pub beat:f32,
    pub field:[f32;3],pub accent:[f32;3],
    /// Existing confirmed-impact envelope per sector.
    pub response:[f32;SECTORS],pub reach:[f32;SECTORS],pub reset:bool,
}

fn unit(v:f32)->f32{if v.is_finite(){v.clamp(0.,1.)}else{0.}}
fn phase(v:f32)->f32{if v.is_finite(){v.rem_euclid(1.)}else{0.}}
fn lerp(a:f32,b:f32,k:f32)->f32{a+(b-a)*k}
fn quant(v:f32)->f32{(v*48.).round()/48.}

/// RGB is a linear luminous color; alpha is bounded independently.
/// Only the inherited confirmed impact response creates the brief white
/// crest. Other moments are slow color accents, never fictitious fireworks.
fn wave_offset(moment:Moment,i:usize)->f32 {
    let row=(i/2) as f32;let side=(i%2) as f32;
    match moment {
        // Broad left/right cross-floor sweep during ordinary grooves.
        Moment::Groove=>row*0.060+side*0.43,
        // Orbit round the existing 4x2 floor zones, like the moving
        // perimeter wave of a venue-wide wearable LED show.
        Moment::High=>[0.,7.,1.,6.,2.,5.,3.,4.][i]/8.,
        _=>row*0.16+side*0.105,
    }
}
pub(super) fn target(c:Cue,i:usize)->[f32;4] {
    if c.moment==Moment::Quiet || c.reset {return [0.;4]}
    let energy=unit(c.energy);
    let (pace,base,wave)=match c.moment{
        Moment::Quiet=>(0.,0.,0.),
        Moment::Breakdown=>(16.,0.16,0.24),
        Moment::Groove=>(12.,0.19+energy*0.15,0.40),
        Moment::Build=>(8.,0.20+energy*0.16,0.49),
        // Hold remains restrained even if the previous drop envelope is hot.
        Moment::Hold=>(16.,0.10,0.10),
        Moment::High=>(8.,0.24+energy*0.18,0.47),
        Moment::Drop=>(8.,0.26+energy*0.18,0.39),
    };
    // Musical sections change the traveling pattern: depth, lateral and
    // a circular perimeter wave. Neighboring sectors overlap smoothly.
    let pos=phase(c.beat/pace-wave_offset(c.moment,i));
    let hill=(0.5+0.5*(pos*TAU).cos()).powf(1.7);
    let impact=if c.moment==Moment::Drop{unit(c.response[i])}else{0.};
    let raised=unit((c.reach[i]-0.12)/0.22);
    let a=(base+wave*hill+0.30*impact).clamp(0.,0.96)*raised;
    let chroma=0.20+0.60*hill;
    let rgb=std::array::from_fn::<_,3,_>(|j|{
        let from=unit(c.field[j]);let to=unit(c.accent[j]);
        // Low floor keeps deeply saturated colors visible on small wrists.
        let mixed=0.12+0.88*lerp(from,to,chroma);
        // A stronger local highlight survives wide-shot mip filtering.
        // Quiet and subdued passages retain their original luminance.
        let gain=match c.moment {
            Moment::Groove|Moment::Build|Moment::High|Moment::Drop=>1.65+0.45*hill,
            _=>1.55,
        };
        lerp(mixed*gain,2.10,0.72*impact)
    });
    [rgb[0],rgb[1],rgb[2],a]
}

#[derive(Default)]
pub(super) struct Bands{
    smooth:[[f32;4];SECTORS], published:[[f32;4];SECTORS],
    elapsed:f32,last:Option<Moment>,
}
impl Bands{
    pub fn update(&mut self,c:Cue,dt:f32)->[[f32;4];SECTORS]{
        let dt=if dt.is_finite(){dt.clamp(0.,0.05)}else{0.};
        let changed=self.last!=Some(c.moment); self.last=Some(c.moment);
        if c.moment==Moment::Quiet || c.reset {
            self.smooth=[[0.;4];SECTORS];self.published=self.smooth;self.elapsed=0.;
            return self.published
        }
        self.elapsed+=dt;
        if changed||self.elapsed>=UPDATE_INTERVAL {
            // Sample only at the published material cadence. No wave
            // trigonometry or per-person work on intervening frames.
            let k=1.-(-self.elapsed*11.).exp();
            for i in 0..SECTORS {
                let want=target(c,i);
                for j in 0..4 { self.smooth[i][j]=lerp(self.smooth[i][j],want[j],k) }
            }
            self.elapsed=0.;
            self.published=self.smooth.map(|x|x.map(quant));
        }
        self.published
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cue(moment:Moment)->Cue{Cue{moment,energy:0.8,beat:0.,field:[0.08,0.22,1.],accent:[1.,0.25,0.03],response:[0.;SECTORS],reach:[1.;SECTORS],reset:false}}
    #[test] fn wrist_stays_in_trimmed_arm_card_and_inside_segment(){
        for variant in 0..4{
            let segments=arm_segments(variant);
            for right in [false,true]{
                let points=wrist_quad(variant,right);
                let mut side=usize::from(right);
                if segments[side].1[1]<0.84{side=1-side}
                let (s,h)=segments[side];
                let dx=h[0]-s[0];let dy=h[1]-s[1];let len=dx.hypot(dy);
                for [x,y] in points {
                    assert!((0.08..=0.92).contains(&x)&& (0.70..=1.0).contains(&y));
                    let along=((x-s[0])*dx+(y-s[1])*dy)/(len*len);
                    let distance=((x-s[0])*dy-(y-s[1])*dx).abs()/len;
                    assert!((0.65..0.90).contains(&along));
                    assert!(distance<0.042);
                }
            }
        }
    }
    #[test] fn diffuser_has_larger_coverage_but_stays_inside_original_arm(){
        for variant in 0..4 {
            for right in [false,true] {
                let [a,b,c,_]=wrist_quad(variant,right);
                let w=(b[0]-a[0]).hypot(b[1]-a[1]);
                let l=(c[0]-b[0]).hypot(c[1]-b[1]);
                assert!(w>0.079 && w<0.082);
                assert!(l>0.039 && l<=0.049);
                assert!(w*l>0.0031); // previous card: 0.0021
            }
        }
    }
    #[test] fn high_crest_has_contrast_without_brightening_hold_or_quiet(){
        let mut c=cue(Moment::High);
        c.beat=0.;
        let crest=target(c,0);
        let valley=target(c,7);
        assert!(crest[3]>0.80 && crest[3]>valley[3]*1.65);
        c.moment=Moment::Hold;
        let hold=target(c,0);
        assert!(hold[3]<=0.20 && hold[..3].iter().all(|v|*v<=1.55));
        c.moment=Moment::Quiet;
        assert_eq!(target(c,0),[0.;4]);
    }
    #[test] fn strict_geometry_budget(){
        assert_eq!(CAP_PER_SECTOR*SECTORS,512);
        assert!(CAP_PER_SECTOR*SECTORS*8<=4096);
        assert!(CAP_PER_SECTOR*SECTORS*4<=2048); // triangles
    }
    #[test] fn spatial_wave_moves_stage_to_rear_and_offsets_sides(){
        let mut c=cue(Moment::Build);
        assert!(target(c,0)[3]>target(c,2)[3] && target(c,0)[3]>target(c,1)[3]);
        c.beat=3.84;
        assert!(target(c,6)[3]>target(c,0)[3]);
    }
    #[test] fn groove_crossfades_sides_and_high_orbits_around_floor(){
        let mut c=cue(Moment::Groove);
        assert!(target(c,0)[3]>target(c,1)[3]);
        c.beat=5.16; assert!(target(c,1)[3]>target(c,0)[3]);
        c.moment=Moment::High;
        for (beat,sector) in [0,2,4,6,7,5,3,1].into_iter().enumerate(){
            c.beat=beat as f32;
            let max=(0..SECTORS).max_by(|a,b|target(c,*a)[3].total_cmp(&target(c,*b)[3])).unwrap();
            assert_eq!(max,sector);
        }
    }
    #[test] fn only_confirmed_drop_response_brightens_crest(){
        let mut c=cue(Moment::Hold); let hold=target(c,0);c.response[0]=1.;
        assert_eq!(hold,target(c,0));
        c.moment=Moment::Build;let bright=target(c,0);c.response=[0.;SECTORS];
        assert_eq!(bright,target(c,0));
        c.moment=Moment::Drop;let base=target(c,0);c.response[0]=1.;
        assert!(target(c,0)[3]>base[3]);assert_eq!(target(c,1),target(Cue{response:[0.;SECTORS],..c},1));
        assert!(target(c,0)[3]<=0.96);
    }
    #[test] fn quiet_resume_reset_and_publish_cadence(){
        let mut bands=Bands::default();let c=cue(Moment::High);
        let first=bands.update(c,0.016);
        assert_eq!(first,bands.update(c,0.016));
        for _ in 0..8{bands.update(c,0.016);}
        assert_ne!(first,bands.published);
        let reset=bands.update(Cue{reset:true,..c},0.016);
        assert_eq!(reset,[[0.;4];SECTORS]);
        assert_eq!(bands.update(cue(Moment::Quiet),0.016),[[0.;4];SECTORS]);
    }
    #[test] fn band_is_dark_when_the_actual_arm_is_lowered(){
        let mut c=cue(Moment::Drop); c.response[3]=1.; c.reach[3]=0.1;
        assert_eq!(target(c,3)[3],0.);
        c.reach[3]=0.24;
        let dim=target(c,3)[3];
        c.reach[3]=0.8;
        assert!(target(c,3)[3]>dim && dim>0.);
    }
    #[test] fn finite_even_on_untrusted_values(){
        let bad=Cue{beat:f32::NAN,energy:f32::NEG_INFINITY,field:[f32::NAN,99.,-99.],accent:[f32::NAN;3],response:[f32::INFINITY;SECTORS],..cue(Moment::Drop)};
        assert!(target(bad,0).into_iter().all(|v| v.is_finite()&&v>=0.&&v<=2.1));
    }
}
