//! Editorial choices, not a beat detector. Uses the Bridge's observed audio,
//! clock and cue predictions; predictions can prepare a shot but not fire FX.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sample {
    pub beat: f32,
    pub bpm: f32,
    pub energy: f32,
    pub low: f32,
    pub high: f32,
    pub kick: f32,
    pub bass: f32,
    pub trend: f32,
    pub phase: Option<f32>,
    pub remaining: Option<f32>,
    pub buildup: bool,
    pub armed: bool,
    pub playing: bool,
    pub quiet: bool,
    pub reset: bool,
    pub reported_drop: bool,
    pub authoritative: bool,
    pub predicted: bool,
    pub snare: bool,
    pub phrase: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Rhythm {
    #[default]
    Steady,
    Sparse,
    Rolling,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CueFrame {
    pub anticipation: f32,
    pub suspense: f32,
    pub holding: bool,
    pub impact: f32,
    pub drop_edge: bool,
    pub drop_active: bool,
    pub drop_id: u32,
    pub drop_beat: Option<f32>,
    pub phrase_edge: bool,
    pub phrase_id: i64,
    pub editorial_beat: f32,
    pub rhythm: Rhythm,
}

#[derive(Default)]
pub(crate) struct Director {
    prev_beat: Option<f32>,
    drop_at: Option<f32>,
    drop_id: u32,
    last_confirmed_beat: Option<f32>,
    held_until: Option<f32>,
    awaiting: Option<f32>,
    last_prediction: Option<f32>,
    anchor: f32,
    phrase_id: i64,
    prev_phrase: Option<f32>,
    confirmed_phrase_at: f32,
    have_phrase: bool,
    energy: f32,
    low: f32,
    suspense: f32,
    roll_rate: f32,
    kick_count: u8,
    inspected_beat: i64,
    last_kick_beat: i64,
    rhythm: Rhythm,
}

fn ease(n: f32) -> f32 {
    let n = n.clamp(0.0, 1.0);
    n * n * (3.0 - 2.0 * n)
}

impl Director {
    pub(crate) fn update(&mut self, s: Sample, dt: f32) -> CueFrame {
        if !s.beat.is_finite() {
            *self = Self::default();
            return CueFrame::default();
        }
        let beat = s.beat;
        let beat_index = beat.floor() as i64;
        let phrase = s.phrase.filter(|p| p.is_finite() && (0.0..16.0).contains(p));
        let step = self.prev_beat.map_or(0.0, |old| beat - old);
        let resync = s.reset || !s.playing || !(-0.6..=2.0).contains(&step);
        if resync || self.prev_beat.is_none() {
            *self = Self {
                prev_beat: Some(beat),
                drop_id: self.drop_id,
                last_confirmed_beat: self.last_confirmed_beat,
                anchor: beat.floor() - phrase.unwrap_or(beat.rem_euclid(16.0).floor()).floor(),
                phrase_id: beat_index.div_euclid(16),
                prev_phrase: phrase,
                energy: s.energy,
                low: s.low,
                inspected_beat: beat_index.div_euclid(4),
                last_kick_beat: i64::MIN,
                ..Self::default()
            };
        }
        self.prev_beat = Some(beat);

        // Live deck phrase position is authoritative when it advances normally.
        // Otherwise keep an anchored beat clock; it never re-fires a missed cue.
        let mut phrase_edge = false;
        let announced = self.prev_phrase.zip(phrase)
            .is_some_and(|(old, new)| old >= 13.0 && new <= 1.0);
        let local = (beat - self.anchor).max(0.0);
        let on_clock = local >= 16.0;
        let away_from_last = !self.have_phrase || beat - self.confirmed_phrase_at >= 13.0;
        if !resync && step > 0.0 && away_from_last && (announced || on_clock) {
            self.anchor = if announced { beat.floor() } else { self.anchor + 16.0 };
            self.phrase_id += 1;
            self.confirmed_phrase_at = beat;
            self.have_phrase = true;
            phrase_edge = true;
        }
        self.prev_phrase = phrase;
        let editorial_beat = self.phrase_id as f32 * 16.0
            + (beat - self.anchor).clamp(0.0, 15.999);

        if resync {
            return CueFrame { editorial_beat, phrase_id: self.phrase_id,
                drop_id: self.drop_id, drop_beat: self.last_confirmed_beat, ..CueFrame::default() };
        }
        let dt = dt.clamp(0.0, 0.05);
        let remaining = s.remaining.filter(|r| r.is_finite() && (-0.3..=16.0).contains(r));
        let target = remaining.map(|r| beat + r);
        let unexpired_target = target.filter(|b| self.last_prediction.is_none_or(|old| (b - old).abs() > 1.0));
        let recovering = self.drop_at.is_some_and(|b| beat - b < 4.0);
        if self.awaiting.is_none() && !recovering {
            self.awaiting = unexpired_target.filter(|b| *b - beat <= 2.25 && (s.armed || s.buildup));
        }
        if s.predicted && !recovering && self.awaiting.is_none() &&
            self.last_prediction.is_none_or(|old| beat - old >= 2.0)
        {
            self.awaiting = Some(beat);
        }

        // A timed marker alone (including a scheduled "drop" from track analysis)
        // never earns the hero cue. Keep a short evidence window for the true,
        // possibly late, kick. An explicit Bridge cue can confirm bassless drops.
        let soon = self.awaiting.is_some_and(|b| (-0.13..=1.35).contains(&(beat - b)));
        let rhythmic_onset = s.phase.is_some_and(|p| p <= 0.20 || p >= 0.95);
        let audible_impact = soon && !s.quiet && rhythmic_onset
            && s.kick >= 0.56 && s.bass >= 0.25
            && ((s.low - self.low >= 0.095 && s.energy >= 0.41)
                || (s.energy - self.energy >= 0.15 && s.low >= 0.20));
        let ready = self.drop_at.is_none_or(|b| beat - b >= 4.0);
        let drop_edge = ready && !s.quiet && (s.authoritative || audible_impact);
        if drop_edge {
            self.drop_at = Some(beat);
            self.drop_id = self.drop_id.saturating_add(1);
            self.last_confirmed_beat = Some(beat);
            self.held_until = None;
            self.last_prediction = self.awaiting.or(target).or(Some(beat));
            self.awaiting = None;
            self.suspense = 0.0;
        }
        if let Some(b) = self.awaiting {
            if beat - b > 1.35 {
                self.last_prediction = Some(b);
                self.awaiting = None;
                self.held_until = Some(beat + if s.quiet { 1.35 } else { 0.70 });
            }
        }
        if self.drop_at.is_some_and(|b| beat - b >= 16.0) {
            self.drop_at = None;
        }
        let impact = self.drop_at.map_or(0.0, |b| (-(beat - b).max(0.0) * 1.7).exp());
        let past_expected = self.awaiting.is_some_and(|b| beat >= b - 0.30);
        let holding = !drop_edge && !s.reported_drop
            && (past_expected || self.held_until.is_some_and(|b| beat < b));
        let tension_goal = if holding {
            1.0
        } else if !s.reported_drop && !recovering {
            remaining.filter(|r| *r > 0.0 && unexpired_target.is_some())
                .map_or(0.0, |r| ease(1.0 - r / 1.55))
        } else {
            0.0
        };
        self.suspense += (tension_goal - self.suspense) * (dt * if tension_goal > self.suspense { 19.0 } else { 6.0 }).min(1.0);
        let mut anticipation = if (s.buildup || s.armed) && !s.reported_drop {
            remaining.filter(|r| *r > 0.0 && unexpired_target.is_some())
                .map_or(0.0, |r| ease(1.0 - r / 8.0))
                .max(if s.buildup { 0.20 + 0.45 * s.trend.max(0.0) } else { 0.0 })
        } else { 0.0 };
        if holding { anticipation *= 0.15; }
        if drop_edge { anticipation = 0.0; }

        // Estimate the arrangement's density over a bar. High/snare rolls
        // can lift the beams independently of the bass, never launch pyro.
        let bar = beat_index.div_euclid(4);
        if bar != self.inspected_beat {
            self.rhythm = if self.roll_rate > 1.45 && (s.buildup || self.kick_count < 3) {
                Rhythm::Rolling
            } else if self.kick_count <= 1 && s.energy < 0.62 {
                Rhythm::Sparse
            } else {
                Rhythm::Steady
            };
            self.inspected_beat = bar;
            self.kick_count = 0;
        }
        if s.kick > 0.57 && s.low > 0.19 && rhythmic_onset && self.last_kick_beat != beat_index {
            self.kick_count = self.kick_count.saturating_add(1);
            self.last_kick_beat = beat_index;
        }
        self.roll_rate = (self.roll_rate - dt * 0.70).max(0.0);
        if s.snare && s.high > 0.20 {
            self.roll_rate = (self.roll_rate + 0.45).min(3.0);
        }
        let baseline_rate = (dt * (s.bpm.clamp(60.0, 180.0) / 60.0) * 0.4).min(1.0);
        self.energy += (s.energy - self.energy) * baseline_rate;
        self.low += (s.low - self.low) * baseline_rate;
        CueFrame {
            anticipation, suspense: self.suspense, holding, impact, drop_edge,
            drop_active: self.drop_at.is_some_and(|b| beat - b < 8.0 && !s.quiet),
            drop_id: self.drop_id, drop_beat: self.last_confirmed_beat,
            phrase_edge, phrase_id: self.phrase_id, editorial_beat, rhythm: self.rhythm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base(beat: f32) -> Sample {
        Sample { beat, bpm: 128.0, phase: Some(beat.rem_euclid(1.0)),
            playing: true, energy: 0.23, low: 0.08, ..Sample::default() }
    }
    fn frame(d: &mut Director, s: Sample) -> CueFrame { d.update(s, 1.0 / 60.0) }

    #[test]
    fn prediction_builds_then_fake_drop_holds_without_hero_fx() {
        let mut d = Director::default();
        let mut out = CueFrame::default();
        for i in 0..=64 {
            let beat = 14.0 + i as f32 / 32.0;
            out = frame(&mut d, Sample { remaining: Some(16.0-beat), buildup: true,
                armed: true, predicted: i == 64, quiet: i == 64, ..base(beat) });
            assert!(!out.drop_edge);
        }
        assert!(out.holding && out.suspense > 0.80);
        let vocal = frame(&mut d, Sample { high: 0.95, energy: 0.80,
            kick: 0.25, bass: 0.10, ..base(16.2) });
        assert!(vocal.holding && !vocal.drop_edge && vocal.impact == 0.0);
        for i in 0..=120 {
            out = frame(&mut d, base(16.25 + i as f32 / 32.0));
        }
        assert!(!out.holding && out.suspense < 0.04 && !out.drop_active);
    }

    #[test]
    fn late_low_return_releases_once_on_its_actual_onset() {
        let mut d = Director::default();
        frame(&mut d, Sample { remaining: Some(1.0), buildup: true, ..base(15.0) });
        assert!(!frame(&mut d, Sample { predicted: true, ..base(16.0) }).drop_edge);
        let hit = Sample { low: 0.61, energy: 0.83, kick: 0.92, bass: 0.72, ..base(17.0) };
        let out = frame(&mut d, hit);
        assert!(out.drop_active && out.drop_edge && out.impact == 1.0 && out.suspense == 0.0);
        assert!(!frame(&mut d, Sample { beat: 17.02, authoritative: true, ..hit }).drop_edge);
    }

    #[test]
    fn confirmed_bassless_drop_and_resume_have_distinct_semantics() {
        let mut d = Director::default();
        frame(&mut d, base(30.5));
        assert!(frame(&mut d, Sample { authoritative: true, ..base(31.0) }).drop_edge);
        let resumed = frame(&mut d, Sample { authoritative: true, reset: true, ..base(128.0) });
        assert!(!resumed.drop_edge && !resumed.phrase_edge && resumed.impact == 0.0);
        assert_eq!(resumed.drop_id, 1);
        assert_eq!(resumed.drop_beat, Some(31.0));
        assert!(!frame(&mut d, base(128.05)).drop_edge);
    }

    #[test]
    fn phrase_follows_deck_not_unrelated_absolute_grid() {
        let mut d = Director::default();
        let a = frame(&mut d, Sample { phrase: Some(14.0), ..base(45.6) });
        assert!(!a.phrase_edge);
        let b = frame(&mut d, Sample { phrase: Some(15.0), ..base(46.53) });
        assert!(!b.phrase_edge);
        let c = frame(&mut d, Sample { phrase: Some(0.0), ..base(47.04) });
        assert!(c.phrase_edge && c.phrase_id == a.phrase_id + 1);
        assert!(!frame(&mut d, Sample { phrase: Some(0.0), ..base(48.0) }).phrase_edge);
    }

    #[test]
    fn rising_snare_roll_changes_density_without_firing_a_drop() {
        let mut d = Director::default();
        for i in 0..=128 {
            let b = 12.0 + i as f32 / 32.0;
            let out = frame(&mut d, Sample { snare: i % 12 == 0, high: 0.52,
                buildup: true, ..base(b) });
            if i == 128 { assert_eq!(out.rhythm, Rhythm::Rolling); }
            assert!(!out.drop_edge);
        }
    }
}
