//! The virtual fairground runs on its ride clock, not on the DJ's volume.
//! Music affects decorative light only; retain the existing ride paths.
pub(super) fn wheel(angle:f32,dt:f32)->f32 {
    (angle+dt.clamp(0.,0.05)*0.055).rem_euclid(std::f32::consts::TAU)
}
pub(super) fn train(distance:f32,speed:f32,dt:f32,length:f32)->f32 {
    (distance+speed*dt.clamp(0.,0.05)).rem_euclid(length.max(0.01))
}
pub(super) fn light_gain(life:f32,silence_stage:u8)->f32 {
    let level=0.78+0.22*life.clamp(0.45,1.30);
    level*if silence_stage>=2{0.25}else{1.0}
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn fixed_mechanical_speed_is_frame_rate_independent(){
    let mut a=0.;let mut b=0.;
    for _ in 0..60{a=wheel(a,1./60.);}
    for _ in 0..30{b=wheel(b,1./30.);}
    assert!((a-b).abs()<1e-6);
    assert!((a-0.055).abs()<1e-6);
 }
 #[test]fn train_follows_integrated_velocity_without_audio_multiplier(){
    let p=train(20.,16.,0.05,100.);
    assert!((p-20.8).abs()<1e-5);
    assert!((train(99.5,16.,0.05,100.)-0.3).abs()<1e-5);
    assert_eq!(train(15.,0.,0.05,100.),15.);
 }
 #[test]fn light_not_ride_speed_tracks_music(){
    assert!(light_gain(1.3,0)>light_gain(1.,0));
    assert!(light_gain(0.45,2)<0.25);
    assert!(light_gain(1.3,0)<1.07);
    assert_eq!(wheel(1.,0.),1.);
 }
}
