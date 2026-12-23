//! Read-only mixer control observations. Deliberately decorative: never feed
//! the beat clock, cue scheduler, drop detector, fireworks, strobe or transport.
use serde::{Deserialize, Deserializer};
const MAX_AGE_MS: f64 = 1250.0;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub(crate) struct ControlDetail {
    deck: u8,
    sample_age_ms: f64,
    #[serde(default)]
    pub filter_active: Option<bool>,
    #[serde(default)]
    pub filter_position: Option<f32>,
    #[serde(default)]
    pub loop_active: Option<bool>,
    #[serde(default)]
    pub loop_beats: Option<f32>,
    #[serde(default)]
    pub effects_active: Option<bool>,
    #[serde(default)]
    pub mix_overlap: Option<f32>,
}

// A corrupt optional extension can never break existing music packet parsing.
pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ControlDetail>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(ControlDetail::deserialize(value).ok())
}

impl ControlDetail {
    pub(crate) fn fresh(
        mut self, packet: Option<f64>, wall_now: f64,
        source: Option<&str>, playing: bool, deck: Option<u8>,
    ) -> Option<(Self, f32)> {
        if !playing || !matches!(source, Some("virtualdj" | "virtualdj+audio"))
            || !matches!(self.deck, 1 | 2) || deck != Some(self.deck)
        {
            return None;
        }
        let wire_age = if wall_now > 0.0 {
            let stamp = packet.filter(|v| v.is_finite() && *v > 0.0)?;
            let age = (wall_now - stamp) * 1000.0;
            if age < -50.0 { return None; }
            age.max(0.0)
        } else { 0.0 };
        let age = self.sample_age_ms + wire_age;
        if !self.sample_age_ms.is_finite() || self.sample_age_ms < 0.0
            || !(0.0..MAX_AGE_MS).contains(&age) {
            return None;
        }
        self.filter_position = self.filter_position.filter(|v| (0.0..=1.0).contains(v));
        self.mix_overlap = self.mix_overlap.filter(|v| (0.0..=1.0).contains(v));
        self.loop_beats = self.loop_beats.filter(|v| (0.0625..=64.0).contains(v));
        if self.filter_active != Some(true) { self.filter_position = None; }
        if self.loop_active != Some(true) { self.loop_beats = None; }
        // Null/unsupported telemetry has no decorative authority.
        if self.filter_position.is_none() && self.loop_active.is_none()
            && self.effects_active.is_none() && self.mix_overlap.is_none() {
            return None;
        }
        Some((self, ((MAX_AGE_MS - age) / 1000.0) as f32))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub spread: f32,
    pub accent: f32,
    pub loop_pulse: f32,
    pub mix: f32,
}
impl Default for Pose {
    fn default() -> Self { Self { spread: 1.0, accent: 0.0, loop_pulse: 0.0, mix: 0.0 } }
}
#[derive(Default)]
pub(crate) struct Motion {
    pinch: f32, fx: f32, loop_strength: f32, overlap: f32, deck: Option<u8>,
}
fn follow(x: f32, target: f32, dt: f32, attack: f32, release: f32) -> f32 {
    let rate = if target > x { attack } else { release };
    x + (target - x) * (1.0 - (-dt * rate).exp())
}
impl Motion {
    pub(crate) fn update(&mut self, detail: Option<ControlDetail>, dt: f32, beat: f32,
        inhibited: bool, reset: bool) -> Pose {
        // Hero cues have exclusive ownership; no ancient knob action after
        // hidden-tab return, silence, confirmed impact or a deck switch.
        if reset || inhibited {
            *self=Self::default();
            return Pose::default();
        }
        if detail.is_none() && self.pinch < 0.0001 && self.fx < 0.0001
            && self.loop_strength < 0.0001 && self.overlap < 0.0001 {
            *self=Self::default();
            return Pose::default();
        }
        let dt = if dt.is_finite() {dt.clamp(0.0, 0.05)} else {0.0};
        let mut pinch = 0.0;
        let mut fx = 0.0;
        let mut loop_strength = 0.0;
        let mut overlap = 0.0;
        let mut loop_period = 1.0;
        if let Some(d)=detail {
            if self.deck != Some(d.deck) {
                *self=Self::default();
                self.deck = Some(d.deck);
            }
            // ColorFX assignment is configurable in VirtualDJ. The sign is
            // not declared bass/treble; only the genuine distance from unity.
            if d.filter_active == Some(true) {
                pinch = d.filter_position.map(|v| (((v - 0.5).abs() * 2.0 - 0.06)/0.94).clamp(0.0, 1.0)).unwrap_or(0.0);
            }
            fx = if d.effects_active == Some(true) {1.0} else {0.0};
            if d.loop_active == Some(true) {
                if let Some(beats)=d.loop_beats {
                    // Short rolls look concentrated, not a strobe. Never
                    // multiply absolute beat time by arbitrary subdivisions.
                    loop_period=beats.clamp(1.0,4.0);
                    loop_strength=(1.0/(beats+0.2)).clamp(0.12,1.0);
                } else {
                    loop_strength=0.20; // active but unknown length, no guessed timing
                }
            }
            overlap=d.mix_overlap.unwrap_or(0.0);
        }
        self.pinch=follow(self.pinch,pinch,dt,15.0,9.0);
        self.fx=follow(self.fx,fx,dt,6.0,7.0);
        self.loop_strength=follow(self.loop_strength,loop_strength,dt,9.0,7.0);
        self.overlap=follow(self.overlap,overlap,dt,4.0,4.0);
        let beat = if beat.is_finite() {beat} else {0.0};
        let pulse = if detail.is_some_and(|d| d.loop_active==Some(true) && d.loop_beats.is_some()) {
            (0.5+0.5*(beat.rem_euclid(loop_period)*std::f32::consts::TAU/loop_period).cos()).powi(2)
        } else {0.0};
        Pose {
            spread:(1.0 - 0.30*self.pinch - 0.12*self.loop_strength + 0.12*self.overlap).clamp(0.58,1.12),
            accent: 0.13*self.fx,
            loop_pulse:0.12*pulse*self.loop_strength,
            mix:0.14*self.overlap,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet() -> ControlDetail {
        ControlDetail{deck:1,sample_age_ms:20.0,filter_active:Some(true),
            filter_position:Some(1.0),loop_active:Some(true),loop_beats:Some(0.25),
            effects_active:Some(true),mix_overlap:Some(0.0)}
    }
    #[test] fn freshness_source_deck_and_transport() {
        let p=packet();
        assert!(p.fresh(Some(100.0),100.01,Some("virtualdj"),true,Some(1)).is_some());
        assert!(p.fresh(Some(100.0),102.0,Some("virtualdj"),true,Some(1)).is_none());
        assert!(p.fresh(Some(100.0),99.8,Some("virtualdj"),true,Some(1)).is_none());
        assert!(p.fresh(Some(100.0),100.0,Some("demo"),true,Some(1)).is_none());
        assert!(p.fresh(Some(100.0),100.0,Some("virtualdj"),false,Some(1)).is_none());
        assert!(p.fresh(Some(100.0),100.0,Some("virtualdj"),true,Some(2)).is_none());
    }
    #[test] fn unknown_or_invalid_extension_does_not_break_legacy() {
        #[derive(Deserialize)]
        struct Packet{bpm:f32,#[serde(default,deserialize_with="deserialize")]control_detail:Option<ControlDetail>}
        for json in [r#"{"bpm":128}"#,r#"{"bpm":128,"control_detail":null}"#,r#"{"bpm":128,"control_detail":"broken"}"#,r#"{"bpm":128,"control_detail":{"deck":1,"sample_age_ms":3,"loop_active":"false"}}"#] {
            let p:Packet=serde_json::from_str(json).unwrap();assert_eq!(p.bpm,128.0);assert!(p.control_detail.is_none());
        }
        let mut p=packet();p.loop_active=Some(false);p.filter_active=Some(false);
        p.mix_overlap=Some(99.0);
        let (clean,_)=p.fresh(Some(100.0),100.0,Some("virtualdj"),true,Some(1)).unwrap();
        assert_eq!(clean.filter_position,None);assert_eq!(clean.loop_beats,None);assert_eq!(clean.mix_overlap,None);
    }
    #[test] fn filter_and_loop_concentrate_but_never_create_flash_or_drop() {
        let mut motion=Motion::default();
        let mut p=Pose::default();
        for _ in 0..60{p=motion.update(Some(packet()),1.0/60.0,4.0,false,false);}
        assert!(p.spread>=0.58 && p.spread<0.65);
        assert!(p.accent<=0.13 && p.loop_pulse<=0.12);
        let half=motion.update(Some(packet()),0.016,4.5,false,false);
        assert!(half.loop_pulse<0.001); // the quarter-beat roll is not a quarter-beat strobe.
        for _ in 0..120 {p=motion.update(None,1.0/60.0,5.0,false,false);}
        assert!(p.spread>0.999 && p.accent<0.001);
        let hold=motion.update(Some(packet()),0.016,5.0,true,false);
        assert_eq!(hold.spread,1.0);assert_eq!(hold.accent,0.0);assert_eq!(hold.loop_pulse,0.0);
    }
    #[test] fn transition_uses_measured_overlap_and_reset_removes_old_deck() {
        let mut x=Motion::default();
        let mut p=packet();p.mix_overlap=Some(1.0);p.filter_active=Some(false);p.loop_active=Some(false);
        for _ in 0..60{x.update(Some(p),0.016,0.0,false,false);}
        let pose=x.update(Some(p),0.016,0.0,false,false);
        assert!(pose.spread>1.10 && pose.mix>0.12);
        p.deck=2;p.mix_overlap=None;p.effects_active=None;
        let switched=x.update(Some(p),0.016,0.0,false,false);
        assert_eq!(switched.spread,1.0);assert_eq!(switched.mix,0.0);
        assert_eq!(x.update(Some(packet()),0.016,0.0,false,true).spread,1.0);
    }
}
