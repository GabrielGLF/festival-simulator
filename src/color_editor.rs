//! Musical palette continuity. The existing authored color order remains the
//! source of truth; only a change of tempo-group gets a single short dissolve.
pub(super) type Pair=([f32;3],[f32;3]);
#[derive(Default)]
pub(super) struct Editor {
    current:Option<Pair>,
    fast:bool,
    last_beat:f32,
    held:bool,
    blend:Option<(Pair,f32)>,
}
fn mix(a:Pair,b:Pair,k:f32)->Pair{
    let v=|x:[f32;3],y:[f32;3]|std::array::from_fn(|i|x[i]+(y[i]-x[i])*k);
    (v(a.0,b.0),v(a.1,b.1))
}
impl Editor{
    pub fn current(&self)->Option<Pair>{self.current}
    pub fn update(&mut self,target:Pair,fast:bool,beat:f32,drop_edge:bool,holding:bool,reset:bool)->Pair{
        let jump=beat-self.last_beat;
        self.last_beat=beat;
        if self.current.is_none()||reset||jump>4.0||jump< -0.5||drop_edge{
            self.current=Some(target);
            self.fast=fast;self.blend=None;self.held=false;
            return target;
        }
        let current=self.current.unwrap();
        if holding {
            self.held=true;self.blend=None;
            return current;
        }
        if fast!=self.fast||self.held {
            self.blend=Some((current,beat));
            self.fast=fast;self.held=false;
        }
        let value=if let Some((from,at))=self.blend {
            let f=(beat-at).clamp(0.0,1.0);
            if f>=1.0{self.blend=None;target}
            else{mix(from,target,f*f*(3.0-2.0*f))}
        }else{target};
        self.current=Some(value);value
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 const A:Pair=([1.0,0.0,0.1],[0.0,0.9,1.0]);
 const B:Pair=([0.1,0.1,1.0],[1.0,0.6,0.1]);
 #[test]fn authored_chapters_unchanged_within_same_group(){
   let mut e=Editor::default();assert_eq!(e.update(A,false,10.,false,false,false),A);
   assert_eq!(e.update(B,false,10.25,false,false,false),B);
 }
 #[test]fn breakdown_to_buildup_dissolves_in_exactly_one_beat(){
   let mut e=Editor::default();e.update(A,false,10.,false,false,false);
   assert_eq!(e.update(B,true,10.25,false,false,false),A);
   let half=e.update(B,true,10.75,false,false,false);
   assert_eq!(half,mix(A,B,0.5));
   assert_eq!(e.update(B,true,11.25,false,false,false),B);
 }
 #[test]fn confirmed_drop_can_change_color_on_impact(){
   let mut e=Editor::default();e.update(A,false,2.,false,false,false);
   assert_eq!(e.update(B,true,2.5,true,false,false),B);
 }
 #[test]fn fake_drop_holds_color_and_releases_without_flash(){
   let mut e=Editor::default();e.update(A,false,2.,false,false,false);
   for beat in [2.25,2.6,2.9]{assert_eq!(e.update(B,true,beat,false,true,false),A);}
   assert_eq!(e.update(B,true,3.,false,false,false),A);
   assert_eq!(e.update(B,true,4.,false,false,false),B);
 }
 #[test]fn seek_and_visibility_reset_never_replay_old_color(){
   let mut e=Editor::default();e.update(A,false,2.,false,false,false);
   assert_eq!(e.update(B,true,100.,false,false,false),B);
   e.update(A,false,100.5,false,false,false);
   assert_eq!(e.update(A,false,100.6,false,false,true),A);
 }
}
