//! Alternating low/snare spotlight banks in ordinary musical phrases.
//! Symmetric pair's linear gain sum remains 2; no additional fixtures,
//! sweeps, laser changes, strobe, blackout or cue trigger.
#[derive(Clone, Copy, Default)]
pub(super) struct Dialogue { balance: f32 }
fn unit(v:f32)->f32{if v.is_finite(){v.clamp(0.,1.)}else{0.}}
fn smooth(v:f32)->f32{let v=unit(v);v*v*(3.-2.*v)}
impl Dialogue {
    /// Only the second 16-beat passage of each 32-beat pair is sculpted;
    /// fade across its first/last beat and alternate leading side every
    /// second passage. Strongly overlapping hits cancel instead of flashing.
    pub fn at(enabled:bool,beat:f32,kick:f32,bass:f32,snare:f32,mid:f32)->Self{
        if !enabled||!beat.is_finite()||beat<0. {return Self::default();}
        let phase=beat.rem_euclid(32.)-16.;
        if !(0.0..16.0).contains(&phase){return Self::default();}
        let edge=smooth(phase.min(16.-phase));
        let lead=if beat.rem_euclid(64.)<32.{1.}else{-1.};
        let call=unit(kick).max(unit(bass)*0.52);
        let answer=unit(snare).max(unit(mid)*0.52);
        let difference=call-answer;
        // A small dead-zone is intentional: when both instruments agree or
        // the track is ambiguous, preserve the authored symmetric wash.
        let strength=smooth((difference.abs()-0.12)/0.75);
        Self{balance:0.30*edge*lead*difference.signum()*strength}
    }
    pub fn signed(self)->f32{self.balance}
    /// A gentle common pan sends the alternating beam banks into the same
    /// half of the audience. High aerial heads stay almost fixed.
    pub fn pan(self,u:f32,row:u8)->f32{
        if !u.is_finite(){return 0.;}
        let row_scale=match row{0=>1.,1=>0.72,_=>0.12};
        self.balance*18.*smooth(u.abs()*1.65)*row_scale
    }
    pub fn gain(self,u:f32,row:u8)->f32{
        if self.balance==0.||!u.is_finite(){return 1.;}
        let side=u.clamp(-1.,1.).signum()*smooth(u.abs()*1.65);
        let row_scale=match row{0=>1.,1=>0.7,_=>0.20};
        1.+self.balance*side*row_scale
    }
}
#[derive(Default)]
pub(super) struct Motion { balance:f32 }
impl Motion {
    pub fn update(&mut self,target:Dialogue,dt:f32,protected:bool)->Dialogue{
        if protected{self.balance=0.;return Dialogue::default();}
        let dt=if dt.is_finite(){dt.clamp(0.,0.05)}else{0.};
        let rate=if target.balance.abs()>self.balance.abs(){10.}else{8.};
        self.balance+=(target.balance-self.balance)*(1.-(-rate*dt).exp());
        Dialogue{balance:self.balance}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn baseline_unchanged_and_protected(){
        for beat in [0.,8.,15.99,16.,32.,40.,f32::NAN,-1.]{
            let d=Dialogue::at(true,beat,1.,0.6,0.,0.);
            assert_eq!(d.gain(1.,0),1.);
        }
        assert_eq!(Dialogue::at(false,20.,1.,1.,0.,0.).gain(1.,0),1.);
        assert_eq!(Dialogue::at(true,20.,0.9,0.5,0.85,0.4).gain(1.,0),1.);
    }
    #[test] fn call_and_answer_are_mirror_pairs_and_phrase_reverses(){
        let low=Dialogue::at(true,20.,1.,0.5,0.,0.);
        let snare=Dialogue::at(true,20.,0.,0.,1.,0.5);
        let next=Dialogue::at(true,52.,1.,0.5,0.,0.);
        assert!(low.gain(1.,0)>1.25&&snare.gain(1.,0)<0.75);
        assert_eq!(low.gain(-1.,0),snare.gain(1.,0));
        assert_eq!(low.gain(-1.,0),next.gain(1.,0));
        assert_eq!(low.gain(0.,0),1.);
        assert!(low.gain(1.,2)<low.gain(1.,1)&&low.gain(1.,1)<low.gain(1.,0));
        for row in 0..3{for x in 0..101{
            let u=x as f32*0.01;
            for d in [low,snare,next]{
                let l=d.gain(-u,row);let r=d.gain(u,row);
                assert!((l+r-2.).abs()<0.000001);
                assert!((0.69999..=1.30001).contains(&l)&&(0.69999..=1.30001).contains(&r));
            }
        }}
    }
    #[test] fn pan_and_motion_are_bounded_and_protected_is_instant(){
        let target=Dialogue::at(true,20.,1.,1.,0.,0.);
        let reverse=Dialogue::at(true,52.,1.,1.,0.,0.);
        assert!(target.pan(1.,0)>5.&&reverse.pan(-1.,0)< -5.);
        assert_eq!(target.pan(0.,0),0.);
        assert!(target.pan(1.,2)<target.pan(1.,1)&&target.pan(1.,1)<target.pan(1.,0));
        let mut motion=Motion::default();
        let first=motion.update(target,0.016,false);
        assert!(first.signed()>0.&&first.signed()<0.05);
        for _ in 0..20{motion.update(target,0.016,false);}
        let before=motion.update(target,0.016,false);
        let next=motion.update(reverse,0.016,false);
        assert!((next.signed()-before.signed()).abs()<0.1);
        let reset=motion.update(reverse,0.016,true);
        assert_eq!(reset.gain(1.,0),1.);assert_eq!(reset.pan(1.,0),0.);
        let quiet=motion.update(Dialogue::default(),0.016,false);
        assert_eq!(quiet.signed(),0.);
    }
    #[test] fn boundary_is_smooth_and_no_invalid_output(){
        let at=|t|Dialogue::at(true,t,1.,0.2,0.,0.).gain(1.,0);
        assert!((at(16.001)-1.).abs()<0.0001);
        assert!((at(31.999)-1.).abs()<0.0001);
        assert!(at(16.5)>1.&&at(17.)>=at(16.5));
        assert_eq!(Dialogue::at(true,20.,1.,0.,0.,0.).gain(f32::NAN,0),1.);
        assert!(Dialogue::at(true,20.,f32::NAN,f32::INFINITY,0.3,0.5).gain(1.,0).is_finite());
    }
}
