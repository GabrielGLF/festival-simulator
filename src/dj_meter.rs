//! Decorative mixer indicators follow master-output dynamics; not calibrated
//! dB or individual-deck telemetry.
#[derive(Clone,Copy)]
pub(super) struct Detail{pub level:f32,pub attack:f32,pub silence:bool}
pub(super) fn target(active:bool,overall:f32,pulse:f32,side:f32,focus:f32,detail:Option<Detail>)->f32{
    if !active{return 0.04;}
    if let Some(d)=detail{
        if d.silence{return 0.04;}
        let signal=overall.clamp(0.,1.).max(d.level.clamp(0.,1.));
        let level=0.06+0.72*signal+0.22*d.attack.clamp(0.,1.);
        return (level*focus).clamp(0.04,1.0);
    }
    ((0.13+0.57*overall+(0.28+0.08*side)*pulse)*focus).clamp(0.05,1.0)
}
#[cfg(test)]
mod tests{
 use super::*;
 fn d(level:f32,attack:f32)->Detail{Detail{level,attack,silence:false}}
 #[test]fn real_audio_does_not_pulse_to_an_unheard_kick(){
    let no_pulse=target(true,0.36,0.,-1.,0.9,Some(d(0.35,0.02)));
    assert_eq!(target(true,0.36,1.,-1.,0.9,Some(d(0.35,0.02))),no_pulse);
 }
 #[test]fn spectral_attack_is_visible_without_bass_or_beat(){
    let a=target(true,0.12,0.,1.,1.,Some(d(0.15,0.0)));
    let b=target(true,0.12,0.,1.,1.,Some(d(0.15,0.8)));
    assert!(b>a+0.15);
 }
 #[test]fn real_silence_and_stopped_transport_are_quiet(){
    assert_eq!(target(true,1.,1.,1.,1.,Some(Detail{level:1.,attack:1.,silence:true})),0.04);
    assert_eq!(target(false,1.,1.,1.,1.,Some(d(1.,1.))),0.04);
 }
 #[test]fn old_bridge_fallback_and_limits_are_preserved(){
    let c=target(true,0.4,0.85,1.,0.94,None);
    assert_eq!(c,((0.13f32+0.57*0.4+(0.28+0.08)*0.85)*0.94).clamp(0.05,1.0));
    assert_eq!(target(true,1.,1.,1.,1.,Some(d(1.,1.))),1.0);
 }
}
