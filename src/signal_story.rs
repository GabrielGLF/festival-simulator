//! Musical dramaturgy for the original stage. Prediction may charge the
//! aperture, but only a fresh confirmed drop may release the stored signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Chapter {
    #[default]
    Dormant,
    Search,
    Lock,
    Reveal,
    Echo,
}

impl Chapter {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Dormant => "dormant",
            Self::Search => "search",
            Self::Lock => "lock",
            Self::Reveal => "reveal",
            Self::Echo => "echo",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Frame {
    pub chapter: Chapter,
    pub energy: f32,
    pub lock: f32,
    pub aperture: f32,
    pub trail: f32,
    pub motion: f32,
    pub kick: f32,
    pub voice: f32,
    pub beat: f32,
    pub palette: f32,
    pub spark: f32,
    pub direction: f32,
    pub release: f32,
    pub serial: u32,
}

impl Frame {
    /// The first beat belongs to the aperture, not to foreground wash.
    /// Return the normal rig continuously as the relay reaches the towers.
    pub(crate) fn focus(self) -> f32 {
        if self.chapter == Chapter::Reveal {
            1.0 - ease((self.release - 0.30) / 0.48)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Input {
    pub dt: f32,
    pub beat: f32,
    pub playing: bool,
    pub blackout: bool,
    pub breath: bool,
    pub reset: bool,
    pub buildup: bool,
    pub breakdown: bool,
    pub drop_active: bool,
    pub confirmed: bool,
    pub approach: f32,
    pub energy: f32,
    pub kick: f32,
    pub voice: f32,
    pub spark: f32,
    pub direction: f32,
}

#[derive(Default)]
pub(crate) struct Story {
    pub frame: Frame,
    last_beat: Option<f32>,
    was_playing: bool,
    past_drop: f32,
    release_age: Option<f32>,
    rearm: f32,
    pending: f32,
}

fn response(current: f32, target: f32, dt: f32, tau: f32) -> f32 {
    current + (target - current) * (1.0 - (-dt / tau).exp())
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Story {
    pub fn step(&mut self, input: Input) -> Frame {
        let dt = input.dt.clamp(0.0, 0.065);
        // Jump/seek/reconnect is not a fresh chapter. Discard release memory
        // but allow the ongoing visual to settle in the new passage.
        let jump = self.last_beat.is_some_and(|b| {
            let delta = input.beat - b;
            !delta.is_finite() || !(-0.45..=1.25).contains(&delta)
        });
        let reset = jump || input.reset || !input.playing || !self.was_playing;
        self.last_beat = Some(input.beat);
        self.was_playing = input.playing;
        if reset {
            self.rearm = 0.0;
            self.pending = 0.0;
            self.release_age = None;
        }
        if input.playing && !input.drop_active && !input.blackout && !reset {
            self.rearm = (self.rearm + dt).min(3.0);
        }

        // Solid-state breath: keep the powered-down silhouette a little
        // visible; never loop or jump through the opening on a silence edge.
        if input.blackout {
            self.release_age = None;
        }
        if !reset && self.release_age.is_none() && input.confirmed && self.rearm >= 0.56 {
            // A genuine hit can lead the bridge's silence exit by a buffer.
            // Hold it only long enough for that exit, never across a pause.
            self.pending = 0.18;
        }
        let open = !reset && !input.blackout && self.pending > 0.0;
        self.pending = (self.pending - dt).max(0.0);
        if open {
            self.pending = 0.0;
            self.rearm = 0.0;
            self.release_age = Some(0.0);
            self.past_drop = 1.0;
            self.frame.serial = self.frame.serial.wrapping_add(1);
        } else if let Some(age) = self.release_age.as_mut() {
            *age += dt;
            if *age >= 1.42 {
                self.release_age = None;
            }
        }

        let f = &mut self.frame;
        if input.playing && !input.blackout {
            f.motion += dt;
        }
        f.beat = input.beat;
        self.past_drop = (self.past_drop - dt * if input.breakdown { 0.19 } else { 0.071 }).max(0.0);
        if reset && input.drop_active {
            self.past_drop = self.past_drop.max(0.28);
        }
        let chapter = if !input.playing || input.blackout {
            Chapter::Dormant
        } else if self.release_age.is_some() {
            Chapter::Reveal
        } else if input.buildup || (input.approach > 0.15 && !input.drop_active && !input.breakdown) {
            Chapter::Lock
        } else if input.drop_active || (!input.breakdown && self.past_drop > 0.08) {
            Chapter::Echo
        } else {
            Chapter::Search
        };
        f.chapter = chapter;

        let energy = if chapter == Chapter::Dormant { 0.0 } else { input.energy };
        f.energy = response(f.energy, energy, dt, if energy > f.energy { 0.19 } else { 0.42 });
        f.kick = if chapter == Chapter::Dormant { 0.0 } else { input.kick };
        f.voice = response(f.voice, if chapter == Chapter::Dormant { 0.0 } else { input.voice }, dt, 0.15);
        f.spark = if chapter == Chapter::Dormant || reset { 0.0 } else { input.spark };
        if f.spark > 0.05 {
            f.direction = input.direction;
        }
        // Material palette evolves over the set/phrases, not over frames.
        let palette = (0.46 + 0.23 * (f.motion * 0.070).sin()
            + 0.18 * self.past_drop - 0.30 * input.approach).clamp(0.0, 1.0);
        f.palette = response(f.palette, palette, dt, 1.4);
        f.lock = response(f.lock, match chapter {
            Chapter::Lock => (0.24 + 0.47 * f.energy + 0.30 * input.approach + 0.11 * f.spark).min(0.98),
            Chapter::Reveal => 0.29,
            Chapter::Search => 0.14 + 0.15 * f.voice,
            Chapter::Echo => 0.20,
            Chapter::Dormant => 0.0,
        }, dt, if chapter == Chapter::Lock { 0.24 } else { 0.47 });
        f.release = self.release_age.map_or(0.0, |a| (a / 1.42).clamp(0.0, 1.0));

        f.aperture = if let Some(a) = self.release_age {
            // Change the movement vector here: fast advance through the screen
            // plane, then settle. Do not gate the aperture on subsequent kicks.
            0.10 + 0.90 * ease(a / 0.34) - 0.34 * ease((a - 0.55) / 0.87)
        } else {
            let target = match chapter {
                Chapter::Dormant => 0.026,
                Chapter::Search => 0.13 + 0.10 * f.voice,
                Chapter::Lock => if input.breath { 0.046 } else { 0.16 - 0.105 * f.lock },
                Chapter::Echo => 0.40 + 0.16 * self.past_drop,
                Chapter::Reveal => unreachable!(),
            };
            response(f.aperture, target, dt, if target < f.aperture { 0.19 } else { 0.40 })
        };
        f.trail = response(f.trail, if chapter == Chapter::Reveal {
            1.0
        } else if chapter == Chapter::Dormant {
            0.0
        } else {
            self.past_drop
        }, dt, if chapter == Chapter::Reveal { 0.14 } else { 0.60 });
        *f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Input {
        Input {dt: 0.016, playing: true, beat: 31.0,
                energy: 0.70, buildup: true, approach: 1.0, ..Input::default()}
    }

    #[test]
    fn delayed_or_cancelled_forecast_never_opens_even_with_rapid_accents() {
        let mut story = Story::default();
        for i in 0..360 {
            let f = story.step(Input {beat: 31.0+i as f32*0.030, spark: if i % 3 == 0 {1.0} else {0.0},
                approach: if i > 100 && i < 240 {0.0} else {1.0}, ..sample()});
            assert_eq!(f.chapter, Chapter::Lock);
            assert_eq!(f.serial, 0);
            assert!(f.aperture < 0.20);
        }
        let f = story.step(Input {beat: 41.9, drop_active: true, confirmed: true, buildup:false, ..sample()});
        assert_eq!(f.chapter, Chapter::Reveal);
        assert_eq!(f.serial, 1);
        for i in 1..140 {
            story.step(Input {beat: 41.9+i as f32*0.03, drop_active: true, confirmed: true,
                kick: 1.0, buildup: false, ..sample()});
        }
        assert_eq!(story.frame.serial, 1);
        assert_eq!(story.frame.chapter, Chapter::Echo);
    }

    #[test]
    fn pause_seek_resume_or_hard_silence_do_not_replay() {
        let mut story = Story::default();
        for _ in 0..60 { story.step(sample()); }
        for bad in [
            Input {playing:false, confirmed:true, ..sample()},
            Input {playing:true, confirmed:true, ..sample()},
            Input {beat:110.0, confirmed:true, ..sample()},
            Input {reset:true, confirmed:true, ..sample()},
            Input {blackout:true, confirmed:true, ..sample()},
        ] {
            assert_ne!(story.step(bad).chapter, Chapter::Reveal);
            assert_eq!(story.frame.serial, 0);
        }
    }

    #[test]
    fn confirmed_peak_can_precede_silence_exit_by_one_buffer_not_a_pause() {
        let mut story = Story::default();
        for _ in 0..60 { story.step(sample()); }
        let dark = story.step(Input {confirmed:true, blackout:true, drop_active:true, ..sample()});
        assert_eq!(dark.chapter, Chapter::Dormant);
        assert_eq!(dark.serial, 0);
        let open = story.step(Input {drop_active:true, buildup:false, ..sample()});
        assert_eq!(open.chapter, Chapter::Reveal);
        assert_eq!(open.serial, 1);
    }

    #[test]
    fn second_real_release_after_rearm() {
        let mut story = Story::default();
        for _ in 0..65 { story.step(sample()); }
        for expected in 1..=2 {
            assert_eq!(story.step(Input {confirmed:true, drop_active:true, ..sample()}).serial, expected);
            for _ in 0..100 { story.step(Input {drop_active:true, buildup:false, ..sample()}); }
            for _ in 0..60 { story.step(Input {buildup:false, breakdown:true, ..sample()}); }
        }
    }
}

// Packet timestamps are on the same machine as the browser; neither a future
// forecast nor a stale reconnect packet is proof. Legacy Bridge clocks can
// still use their live drop flag when it changes in a fresh packet.
pub(crate) fn confirm_drop(
    packet_age: Option<f64>,
    event_age: Option<f64>,
    pulse_edge: bool,
    reason: Option<&str>,
    kick: f32,
    hard_low_rise: bool,
) -> bool {
    let packet_fresh = packet_age.is_some_and(|a| (-0.08..=0.38).contains(&a));
    let event_now = event_age.is_some_and(|a| (-0.045..=0.78).contains(&a));
    if !packet_fresh || !(event_now || pulse_edge) {
        return false;
    }
    // The bridge can infer a named countdown's end from its disappearance.
    // Don't treat a removed or delayed cue as the same thing as audio impact.
    let soft_reason = reason.is_some_and(|r| r.starts_with("countdown") || r.starts_with("análise da faixa"));
    !soft_reason || kick >= 0.54 || hard_low_rise
}

#[cfg(test)]
mod confirmation_tests {
    use super::confirm_drop;

    #[test]
    fn forecast_is_not_a_timestamped_impact() {
        assert!(!confirm_drop(Some(0.01), Some(-0.50), false, None, 0.91, true));
        assert!(!confirm_drop(Some(0.98), Some(0.02), true, None, 0.91, true));
        assert!(!confirm_drop(Some(0.01), Some(0.03), true, Some("countdown de cue de drop"), 0.13, false));
        assert!(confirm_drop(Some(0.01), Some(0.03), true, Some("countdown de cue de drop"), 0.65, false));
        assert!(confirm_drop(Some(0.01), Some(0.215), false, Some("impacto multi-sinal"), 0.28, false));
        assert!(confirm_drop(Some(0.01), None, true, None, 0.22, false));
    }
}
