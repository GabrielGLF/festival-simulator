//! Cyclic LED phase. A signed fract() can be negative during a cue seek
//! or when the fixture offset precedes the musical downbeat, creating
//! a gain well above the intended range and invalid UV wrap distances.
pub(super) fn cycle(x:f32)->f32 {
    if !x.is_finite(){return 0.0;}
    let v=x.rem_euclid(1.0);
    if v>=1.0{0.0}else{v}
}
pub(super) fn wave(phase:f32)->f32 {(1.0-cycle(phase)).powi(3)}
pub(super) fn distance(a:f32,b:f32)->f32 {
    if !a.is_finite()||!b.is_finite(){return 1.0;}
    let d=cycle(a-b);
    d.min(1.0-d)
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn positive_phases_preserve_previous_show(){
   for i in 0..10000 {
      let x=i as f32/17.3;
      assert_eq!(cycle(x),x.fract());
      assert_eq!(wave(x),(1.0-x.fract()).powi(3));
   }
 }
 #[test] fn negative_seek_has_same_phase_as_previous_measure(){
   for x in [-1.8,-0.75,-0.25,-0.01] {
      assert!((cycle(x)-cycle(x+2.0)).abs()<1e-6);
      assert!((wave(x)-wave(x+2.0)).abs()<1e-6);
      assert!((0.0..=1.0).contains(&wave(x)));
   }
 }
 #[test] fn no_brightness_explosion_before_the_downbeat(){
   // Legacy per-fixture phase=-0.75 yielded a cubic brightness >5.
   let p=-0.75f32;assert!((1.0-p.fract()).powi(3)>5.0);
   assert_eq!(wave(p),0.75f32.powi(3));
 }
 #[test] fn shortest_distance_survives_wrap_seek_and_legacy_negative_uv(){
   assert!((distance(0.99,0.01)-0.02).abs()<1e-6);
   assert!((distance(-0.9,0.1)).abs()<1e-6);
   assert!((distance(-0.75,2.25)).abs()<1e-6);
   assert!((distance(0.2,0.8)-0.4).abs()<1e-6);
 }
 #[test] fn invalid_numbers_never_propagate_to_materials(){
   assert_eq!(cycle(f32::NAN),0.0);
   assert_eq!(distance(f32::NAN,0.5),1.0);
 }
}
