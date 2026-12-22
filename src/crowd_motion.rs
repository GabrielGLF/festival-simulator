//! Batched dance-floor choreography. One envelope per floor sector, never per NPC.
use std::f32::consts::TAU;

pub(super) const SECTORS: usize = 8;
pub(super) const SHOULDER_Y: f32 = 1.40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Passage { Quiet, Breakdown, Groove, Build, High, Drop }

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pub passage: Passage,
    pub energy: f32,
    pub vocal: f32,
    pub beat: f32,
    pub beats_to_drop: Option<f32>,
    pub drop_edge: bool,
    pub reset: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pub jump: f32,
    pub sway: f32,
    pub arms: f32,
    pub response: f32,
    pub chorus: f32,
}

pub(super) struct Floor {
    heat: f32,
    vocal_heat: f32,
    anticipation: f32,
    wave_age: f32,
    lead_side: usize,
    gesture: [f32; SECTORS],
}

impl Default for Floor {
    fn default() -> Self {
        Self { heat: 0.0, vocal_heat:0.0, anticipation: 0.0, wave_age: 9.0, lead_side: 0, gesture: [0.0; SECTORS] }
    }
}

fn ramp(lo: f32, hi: f32, v: f32) -> f32 {
    let f = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

fn follow(value: &mut f32, target: f32, dt: f32, attack: f32, release: f32) {
    let rate = if *value < target { attack } else { release };
    *value += (target - *value) * (1.0 - (-dt * rate).exp());
}

// Eight existing mesh buckets: four depths across each side. Jitter is a
// stable construction-time sample, feathering the borders between lanes.
pub(super) fn sector(x: f32, z: f32, jitter: usize) -> usize {
    let bias = ((jitter & 3) as f32 - 1.5) * 2.8;
    let row = (((z + 19.0 + bias) / 15.5).floor() as i32).clamp(0, 3) as usize;
    row * 2 + usize::from(x > 0.0)
}

fn arrival(sector: usize, lead_side: usize) -> f32 {
    (sector / 2) as f32 * 0.19 + usize::from((sector & 1) != lead_side) as f32 * 0.12
}

impl Floor {
    pub fn update(&mut self, dt: f32, now: f32, cue: Cue) -> [Pose; SECTORS] {
        let quiet = cue.passage == Passage::Quiet;
        if cue.reset || quiet {
            // Hidden-tab return, stopped transport and a false-drop pause
            // must not replay an impact that has already passed.
            self.wave_age = 9.0;
            self.anticipation = 0.0;
        } else if cue.drop_edge && self.wave_age > 1.2 {
            self.wave_age = 0.0;
            self.lead_side = (self.lead_side + 1) & 1;
        } else {
            self.wave_age = (self.wave_age + dt).min(9.0);
        }

        let intensity = match cue.passage {
            Passage::Quiet => 0.0,
            Passage::Breakdown => 0.06 + 0.23 * cue.energy,
            Passage::Build => 0.22 + 0.64 * cue.energy,
            Passage::Groove => 0.10 + 0.85 * cue.energy,
            Passage::High => 0.22 + 0.78 * cue.energy,
            Passage::Drop => 0.48 + 0.52 * cue.energy,
        };
        follow(&mut self.heat, intensity, dt, 3.6, if quiet { 3.8 } else { 1.55 });

        // A sung breakdown can lift hands without a kick or drop.
        // Use a slow envelope on the existing approximate vocal signal;
        // this is a gesture, not recognition of lyrics or a new cue.
        let vocal_passage=matches!(cue.passage,Passage::Breakdown|Passage::Groove) && !cue.reset;
        if quiet||cue.reset{self.vocal_heat=0.0;}
        else {
            let target=if vocal_passage{ramp(0.48,0.84,cue.vocal.clamp(0.0,1.0))}else{0.0};
            follow(&mut self.vocal_heat,target,dt,2.6,2.2);
        }
        let vocal=if vocal_passage{self.vocal_heat}else{0.0};

        let anticipation = if matches!(cue.passage, Passage::Build | Passage::Groove | Passage::High) && !cue.reset {
            let progress = cue.beats_to_drop
                .filter(|&beats| (0.0..=8.0).contains(&beats))
                .map(|beats| 1.0 - ramp(0.35, 8.0, beats))
                .unwrap_or(0.0);
            // Without a trusted count-down a rising section still gets
            // gradual gestures, never an impact predicted out of nothing.
            let baseline = if cue.passage == Passage::Build { 0.24 + 0.24 * self.heat } else { 0.0 };
            (baseline + progress * 0.70).min(1.0)
        } else {
            0.0
        };
        follow(&mut self.anticipation, anticipation, dt, 4.0, 2.5);

        std::array::from_fn(|i| {
            let row = (i / 2) as f32;
            let side = (i & 1) as f32;
            let phase = i as f32 * 0.381966;
            let age = self.wave_age - arrival(i, self.lead_side);
            let wave = ramp(0.0, 0.15, age) * (1.0 - ramp(0.18, 0.82, age));
            let row_delay = 0.04 + row * 0.095 + side * 0.071;
            // Front rails hop in place; half of the deeper sectors only
            // accent alternative beats, the rest mainly rock side to side.
            let beat_rate = if i == 3 || i == 6 { 0.5 } else { 1.0 };
            let stride = (cue.beat * beat_rate - row_delay + 0.012 * (now * 1.7 + phase).sin()).rem_euclid(1.0);
            let hop = ramp(0.0, 0.25, stride) * (1.0 - ramp(0.31, 0.71, stride));
            let style = [1.00, 0.79, 0.90, 0.52, 0.63, 0.80, 0.49, 0.66][i];
            let hop_gain = if quiet { 0.0 } else { ramp(0.32, 0.90, self.heat) * 0.29 * style };
            let anticipation = ramp(0.10 + 0.11 * row + 0.065 * side, 0.88 + 0.02 * row, self.anticipation);
            let groove = if quiet { 0.0 } else { 0.08 + 0.57 * self.heat * style };
            // Wider depth response and gentle alternate-side motion,
            // rather than every person lifting an arm at exactly one beat.
            let chorus=(0.26+0.20*style)*vocal
                *(0.78+0.22*(cue.beat*TAU*0.125-phase*TAU).sin().abs());
            let hands = (groove + anticipation * 0.74 + wave * 0.66 + chorus).min(1.0);
            follow(&mut self.gesture[i], hands, dt, 11.0, if quiet { 5.0 } else { 3.1 });
            let lateral = (cue.beat * (0.235 + side * 0.019) * TAU + phase * TAU).sin();
            let idle = (now * (1.2 + row * 0.13) + phase * TAU).sin();
            Pose {
                jump: hop * hop_gain + wave * (0.19 + 0.045 * style) + idle * 0.014,
                sway: lateral * if quiet { 0.0 } else { 0.022 + self.heat * 0.104 + 0.033*vocal*style } + idle * 0.014,
                arms: self.gesture[i],
                response: wave,
                chorus,
            }
        })
    }
}

// The screen of a phone stays neutral and does not strobe. An audible
// vocal gesture raises its existing alpha slightly in the same sector.
pub(super) fn phone_gain(base:f32,held:f32,drift:f32,response:f32,chorus:f32)->f32 {
    (base*(0.82+0.12*held+0.055*drift+0.08*response
        +0.28*chorus.clamp(0.0,0.46))).clamp(0.0,1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const STEP: f32 = 1.0 / 60.0;
    fn cue(passage: Passage) -> Cue {
        Cue { passage, energy: 0.75, vocal:0.0, beat: 0.0, beats_to_drop: None, drop_edge: false, reset: false }
    }
    #[test]
    fn spatial_bands_keep_same_side_and_feather_boundaries() {
        assert_eq!(sector(-12.0, -19.0, 3), 0);
        assert_eq!(sector(12.0, -19.0, 3), 1);
        assert_eq!(sector(-12.0, 44.0, 0), 6);
        assert_ne!(sector(12.0, -3.5, 0), sector(12.0, -3.5, 3));
    }
    #[test]
    fn wave_reaches_rear_after_front_and_alternates_lead() {
        let mut f = Floor::default();
        let mut c = cue(Passage::Drop);
        c.drop_edge = true;
        f.update(STEP, 0.0, c);
        c.drop_edge = false;
        let mut peaks: [f32; SECTORS] = [0.0; SECTORS];
        let mut when = [0; SECTORS];
        for n in 1..90 {
            for (i, p) in f.update(STEP, n as f32 * STEP, c).iter().enumerate() {
                if p.response > peaks[i] { peaks[i] = p.response; when[i] = n; }
            }
        }
        assert!(peaks.iter().all(|&p| p > 0.98));
        assert!(when[1] < when[0] && when[0] < when[7] && when[7] < when[6]);
        c.drop_edge = true;
        f.update(STEP, 1.5, c);
        assert_eq!(f.lead_side, 0);
    }
    #[test]
    fn arms_rise_before_drop_only_in_the_active_build() {
        let mut f = Floor::default();
        let c = cue(Passage::Build);
        let mut p = f.update(STEP, 0.0, c);
        for n in 0..180 { p = f.update(STEP, n as f32 * STEP, c); }
        let base = p[0].arms;
        for n in 180..270 {
            p = f.update(STEP, n as f32 * STEP, Cue { beats_to_drop: Some(0.6), ..c });
        }
        assert!(p[0].arms > base + 0.25 && p[0].arms >= p[7].arms);
        assert_eq!(p[0].response, 0.0);
        for n in 270..390 {
            p = f.update(STEP, n as f32 * STEP, Cue { passage: Passage::Quiet, ..c });
        }
        assert!(p.iter().all(|p| p.arms < 0.05 && p.jump.abs() <= 0.015));
    }
    #[test]
    fn duplicate_notifications_do_not_restart_the_wave() {
        let mut f = Floor::default();
        let hit = Cue { drop_edge: true, ..cue(Passage::Drop) };
        f.update(STEP, 0.0, hit);
        for n in 1..21 { f.update(STEP, n as f32 * STEP, cue(Passage::Drop)); }
        f.update(STEP, 21.0 * STEP, hit);
        assert_eq!(f.lead_side, 1);
        assert!(f.wave_age > 0.34);
    }
    #[test]
    fn sustained_high_energy_has_different_dance_styles() {
        let mut f = Floor::default();
        let mut best = [0.0_f32; SECTORS];
        let mut c = cue(Passage::High);
        c.energy = 1.0;
        for n in 0..360 {
            let now = n as f32 * STEP;
            c.beat = now * 2.1;
            for (i, p) in f.update(STEP, now, c).iter().enumerate() {
                best[i] = best[i].max(p.jump);
            }
        }
        assert!(best[0] > best[6] + 0.10);
        assert!(best[6] > 0.10);
    }
    #[test]
    fn reset_ignores_same_frame_stale_drop() {
        let mut f = Floor::default();
        let p = f.update(STEP, 0.0, Cue { reset: true, drop_edge: true, ..cue(Passage::Drop) });
        assert!(p.iter().all(|p| p.response == 0.0));
        assert_eq!(f.wave_age, 9.0);
    }

    #[test] fn vocal_breakdown_lifts_hands_without_a_fake_drop() {
        let mut quiet_vocal=Floor::default();let mut chorus=Floor::default();
        let base=cue(Passage::Breakdown);
        let mut p=[Pose::default();SECTORS];let mut q=p;
        for n in 0..240{
            let b=Cue{beat:n as f32*STEP*2.0,..base};
            p=quiet_vocal.update(STEP,n as f32*STEP,b);
            q=chorus.update(STEP,n as f32*STEP,Cue{vocal:0.95,..b});
        }
        assert!(q[0].arms>p[0].arms+0.22);
        for i in 0..SECTORS {
            assert_eq!(q[i].jump,p[i].jump);
            assert_eq!(q[i].response,0.0);
        }
        for n in 0..180 {
            q=chorus.update(STEP,n as f32*STEP+4.0,Cue{passage:Passage::Quiet,vocal:1.0,..base});
        }
        assert!(q.iter().all(|p|p.arms<0.02&&p.response==0.0));
        assert_eq!(chorus.vocal_heat,0.0);
    }
    #[test] fn vocals_do_not_override_drop_or_buildup(){
        for passage in [Passage::Build,Passage::Drop,Passage::High] {
            let mut a=Floor::default();let mut b=Floor::default();
            for n in 0..180{
                let c=Cue{beat:n as f32*STEP*2.0,..cue(passage)};
                let x=a.update(STEP,n as f32*STEP,c);
                let y=b.update(STEP,n as f32*STEP,Cue{vocal:1.0,..c});
                for i in 0..SECTORS{assert_eq!(x[i].arms,y[i].arms);assert_eq!(x[i].sway,y[i].sway);}
            }
        }
    }

    #[test] fn phones_keep_original_gain_outside_chorus() {
        for held in [-1.,0.,1.] {
            for drift in [-1.,0.,1.] {
                let before=(0.68f32*(0.82+0.12*held+0.055*drift+0.08*0.35)).clamp(0.,1.);
                assert_eq!(phone_gain(0.68,held,drift,0.35,0.),before);
            }
        }
        assert_eq!(phone_gain(0.0,0.2,0.3,0.8,0.46),0.0);
        let normal=phone_gain(0.68,0.0,0.0,0.0,0.0);
        let peak=phone_gain(0.68,0.0,0.0,0.0,0.46);
        assert!(peak>normal&&peak-normal<0.09);
        assert_eq!(phone_gain(1.0,1.0,1.0,1.0,1.0),1.0);
    }
}
