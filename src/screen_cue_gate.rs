//! Quantized VJ clip selection. This does not gate audio animation: it
//! only chooses which existing program should be painted at each update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection<F> {
    pub family: F,
    pub slot: i64,
}

pub(crate) struct Gate<F> {
    pending: Option<(F, f32)>,
    high_beat: Option<f32>,
    playing: Option<bool>,
}

impl<F> Default for Gate<F> {
    fn default() -> Self {
        Self { pending: None, high_beat: None, playing: None }
    }
}

impl<F: Copy + PartialEq> Gate<F> {
    pub(crate) fn clear(&mut self) { *self = Self::default(); }

    /// A new ordinary musical family must survive half a beat and actually
    /// cross an integer beat boundary. Confirmed impact/silence/pause/seek
    /// are independent of this gate. The current clip's animations continue
    /// at full fidelity while a possible new family is being considered.
    pub(crate) fn select(
        &mut self, prior: Option<Selection<F>>, desired: Selection<F>, beat: f32,
        playing: bool, hold: bool, confirmed: bool, reset: bool,
    ) -> Selection<F> {
        if !beat.is_finite() {
            self.clear();
            return prior.unwrap_or(desired);
        }
        let jumped = self.high_beat.is_some_and(|b| beat < b - 0.6 || beat > b + 2.0);
        let playback_change = self.playing != Some(playing);
        self.playing = Some(playing);
        if reset || jumped || playback_change || prior.is_none() {
            self.high_beat = Some(beat);
            self.pending = None;
            return desired;
        }
        self.high_beat = Some(self.high_beat.unwrap_or(beat).max(beat));
        let old = prior.expect("prior was checked");
        if confirmed && old.family != desired.family {
            self.pending = None;
            return desired;
        }
        if hold {
            self.pending = None;
            return old;
        }
        if !playing || old.family == desired.family {
            self.pending = None;
            // A small negative clock correction around the next 8/16-beat
            // boundary must not restart the previous clip.
            return if desired.slot >= old.slot { desired } else { old };
        }
        let ready = match self.pending {
            Some((family, ready)) if family == desired.family => ready,
            _ => {
                let ready = (beat + 0.5).ceil();
                self.pending = Some((desired.family, ready));
                ready
            }
        };
        if beat >= ready {
            self.pending = None;
            desired
        } else {
            old
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type S = Selection<u8>;
    fn s(family:u8,slot:i64)->S{Selection{family,slot}}
    fn run(g:&mut Gate<u8>,prior:Option<S>,next:S,beat:f32)->S{
        g.select(prior,next,beat,true,false,false,false)
    }
    #[test]
    fn rapid_state_chatter_keeps_current_clip(){
        let mut g=Gate::default();
        let old=run(&mut g,None,s(0,1),16.);
        let mut p=old;
        for i in 1..80 {
            let family=if i%2==0{0}else{1};
            p=run(&mut g,Some(p),s(family,1),16.+i as f32*0.025);
            assert_eq!(p,old);
        }
    }
    #[test]
    fn stable_family_switches_on_first_eligible_beat(){
        let mut g=Gate::default();
        let old=run(&mut g,None,s(0,1),16.);
        assert_eq!(run(&mut g,Some(old),s(1,2),16.18),old);
        assert_eq!(run(&mut g,Some(old),s(1,2),16.99),old);
        assert_eq!(run(&mut g,Some(old),s(1,2),17.01),s(1,2));
        let mut g=Gate::default();
        let old=run(&mut g,None,s(0,1),16.0);
        assert_eq!(run(&mut g,Some(old),s(1,2),16.8),old);
        assert_eq!(run(&mut g,Some(old),s(1,2),17.0),old);
        assert_eq!(run(&mut g,Some(old),s(1,2),18.0),s(1,2));
    }
    #[test]
    fn scheduled_slot_is_immediate_but_pll_correction_does_not_rewind(){
        let mut g=Gate::default();
        let a=run(&mut g,None,s(0,1),31.9);
        let b=run(&mut g,Some(a),s(0,2),32.01);assert_eq!(b,s(0,2));
        assert_eq!(run(&mut g,Some(b),s(0,1),31.98),b);
        assert_eq!(run(&mut g,Some(b),s(0,2),32.04),b);
    }
    #[test]
    fn confirmed_drop_bypasses_hold_and_pending_family(){
        let mut g=Gate::default();
        let a=run(&mut g,None,s(0,1),32.1);
        assert_eq!(run(&mut g,Some(a),s(1,2),32.2),a);
        assert_eq!(g.select(Some(a),s(2,4),32.31,true,true,true,false),s(2,4));
    }
    #[test]
    fn hold_discards_prediction_and_reset_never_replays_old_choice(){
        let mut g=Gate::default();
        let a=run(&mut g,None,s(0,1),32.);
        let _=run(&mut g,Some(a),s(1,4),32.3);
        assert_eq!(g.select(Some(a),s(1,4),32.9,true,true,false,false),a);
        assert_eq!(run(&mut g,Some(a),s(1,4),33.2),a);
        assert_eq!(g.select(Some(a),s(2,2),80.,true,false,false,true),s(2,2));
    }
    #[test]
    fn paused_idle_and_seek_do_not_wait_for_music_clock(){
        let mut g=Gate::default();
        let a=run(&mut g,None,s(0,5),80.);
        let idle=g.select(Some(a),s(3,6),80.,false,false,false,false);
        assert_eq!(idle,s(3,6));
        assert_eq!(g.select(Some(idle),s(3,7),80.,false,false,false,false),s(3,7));
        let playing=g.select(Some(s(3,7)),s(0,5),80.,true,false,false,false);
        assert_eq!(playing,s(0,5));
        assert_eq!(run(&mut g,Some(playing),s(0,1),16.),s(0,1));
    }
}
