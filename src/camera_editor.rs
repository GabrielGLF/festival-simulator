//! Small editorial history for the existing single camera. The director
//! selects only from its musical state's existing shot pool; no extra
//! render or camera movement. Recency avoids visual loops.
const NONE:usize=usize::MAX;
pub(super) const BOOTH_MAX_BEATS:f32=8.0;
const BOOTH_COOLDOWN_BEATS:f32=48.0;
pub(super) fn is_booth(shot:usize)->bool{matches!(shot,3|10)}
pub(super) fn is_overview(shot:usize)->bool{matches!(shot,0|2|5|8|11|12|18)}
pub(super) fn booth_exit_due(shot:usize,age:f32,bar_crossed:bool)->bool{
    is_booth(shot) && age.is_finite() && age>=BOOTH_MAX_BEATS
        && (bar_crossed || age>=BOOTH_MAX_BEATS+2.0)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Family{Front,Aerial,Side,Crowd,Booth,Drone,Hero,Fpv,Unknown}
fn family(i:usize)->Family{
    match i {
        0|12=>Family::Front,
        2|5|8|11=>Family::Aerial,
        1|4|9|16=>Family::Side,
        6|7|14=>Family::Crowd,
        3|10=>Family::Booth,
        13=>Family::Drone,
        15|17=>Family::Hero,
        18=>Family::Fpv,
        _=>Family::Unknown,
    }
}
fn side(i:usize)->i8{
    match i{1|7|9|10=>-1,4|16=>1,_=>0}
}

#[derive(Clone,Copy,Debug)]
pub(super) struct History{recent:[usize;4],last_booth_beat:f32}
impl History{
    pub fn new(current:usize)->Self{Self{recent:[current,NONE,NONE,NONE],last_booth_beat:f32::NEG_INFINITY}}
    pub fn record_at(&mut self,shot:usize,beat:f32){
        if self.recent[0]==shot{return}
        self.recent.rotate_right(1);self.recent[0]=shot;
        if is_booth(shot) && beat.is_finite(){self.last_booth_beat=beat;}
    }
    pub fn overview_due(&self)->bool{
        self.recent[0]!=NONE && !is_overview(self.recent[0])
    }
    pub fn booth_allowed(&self,beat:f32)->bool{
        beat.is_finite() && beat-self.last_booth_beat>=BOOTH_COOLDOWN_BEATS
            && !self.recent[..3].iter().copied().any(is_booth)
            && !self.overview_due()
    }
    #[cfg(test)] fn record(&mut self,shot:usize){self.record_at(shot,0.0);}
    #[cfg(test)] fn choose(&self,pool:&[usize],current:usize,random:f32)->usize{self.choose_at(pool,current,random,64.0)}
    fn cost(&self,shot:usize)->u16{
        let mut cost=0;
        for (rank,old) in self.recent.iter().copied().enumerate(){
            if old==NONE{continue}
            if shot==old{cost+=[150,80,30,12][rank];}
            if family(shot)==family(old){cost+=[15,6,3,1][rank];}
            if rank==0 && side(shot)!=0 && side(shot)==side(old){cost+=4;}
        }
        cost
    }
    /// Select within the existing cue's allowed pool. Choose a different
    /// shot whenever possible, then discourage the last few subjects.
    /// Random tie breaking remains bounded and does not add a render cost.
    pub fn choose_at(&self,pool:&[usize],current:usize,random:f32,beat:f32)->usize{
        let alternative=pool.iter().any(|&i|i!=current);
        let non_booth=pool.iter().any(|&i|(!alternative||i!=current)&&!is_booth(i));
        let block_booth=!self.booth_allowed(beat)&&non_booth;
        let broad_available=pool.iter().any(|&i|(!alternative||i!=current)&&is_overview(i));
        let require_broad=self.overview_due()&&broad_available;
        let allowed=|i:usize|(!alternative||i!=current)
            && (!block_booth||!is_booth(i)) && (!require_broad||is_overview(i));
        let best=pool.iter().copied().filter(|&i|allowed(i))
            .map(|i|self.cost(i)).min();
        let Some(best)=best else{return current};
        let candidates=pool.iter().copied().filter(|&i|allowed(i)&&self.cost(i)==best);
        let count=candidates.clone().count();
        let r=if random.is_finite(){random.clamp(0.0,0.999999)}else{0.0};
        candidates.into_iter().nth((r*count as f32) as usize).unwrap_or(current)
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Pending{Wait,Fire,Cancel}
/// A drone cut scheduled on the next bar must be relevant *then*.
pub(super) fn pending_drone(at:f32,beat:f32,live:bool,interrupted:bool)->Pending{
    if !live||interrupted||!at.is_finite()||!beat.is_finite()||beat<at-4.5||beat>at+0.75{
        return Pending::Cancel;
    }
    if beat>=at{Pending::Fire}else{Pending::Wait}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn avoids_recent_repeats_and_prefers_new_framing(){
        let mut h=History::new(1);
        h.record(9);h.record(4);
        // An all-detail priority pool may choose a lateral, but it must
        // not use a forbidden DJ insert simply to vary the subject.
        assert_ne!(h.choose(&[1,4,9,16,10],4,0.5),10);
        h.record(10);assert_eq!(h.choose(&[3,5,9],10,0.1),5);
    }
    #[test] fn small_priority_pools_never_escape_allowed_shots(){
        let mut h=History::new(0);h.record(5);h.record(12);
        assert_eq!(h.choose(&[0,5,12],12,0.4),0);
        assert_eq!(h.choose(&[12],12,0.4),12);
        assert_eq!(h.choose(&[],12,0.4),12);
        assert_eq!(h.choose(&[3,10],3,f32::NAN),10);
    }
    #[test] fn history_records_only_real_cuts_not_extended_holds(){
        let mut h=History::new(0);
        h.record(1);h.record(1);h.record(1);
        assert_eq!(h.recent,[1,0,NONE,NONE]);
    }
    #[test] fn sustained_groove_has_varied_subjects_even_at_fixed_random(){
        let pool=[17,0,1,4,2,10,9,16,7,5,12];
        let mut current=0;let mut h=History::new(current);
        let mut seen=std::collections::BTreeSet::new();
        for _ in 0..16{
            let next=h.choose(&pool,current,0.0);
            assert_ne!(next,current);
            assert!(pool.contains(&next));
            seen.insert(next);h.record(next);current=next;
        }
        assert!(seen.len()>=5,"{seen:?}");
    }
    #[test] fn booth_is_short_and_returns_even_if_a_bar_is_missed(){
        assert!(!booth_exit_due(3,7.99,true));
        assert!(booth_exit_due(3,8.0,true));
        assert!(!booth_exit_due(10,8.0,false));
        assert!(booth_exit_due(10,10.0,false));
        assert!(!booth_exit_due(5,100.0,true));
    }
    #[test] fn repeated_track_changes_cannot_chain_booth_views(){
        let mut h=History::new(0);
        assert!(h.booth_allowed(0.0));
        h.record_at(3,4.0);
        h.record_at(5,12.0);
        h.record_at(1,20.0);
        assert!(!h.booth_allowed(51.9));
        h.record_at(12,28.0);
        assert!(h.booth_allowed(52.0));
        h.record_at(10,52.0);
        assert!(!h.booth_allowed(56.0));
    }
    #[test] fn detail_shots_return_to_overview_and_long_sessions_keep_the_dj_rare(){
        let pool=[0,1,2,3,4,5,6,7,8,9,10,11,12,14,15,16,17];
        for seed in 0..32u32{
            let mut h=History::new(12);let mut current=12;let mut beat=0.0;
            let mut booth=0;let mut broad=0;let mut prior_booth=-1000.0;
            for i in 0..256{
                let random=((i as u32).wrapping_mul(1664525).wrapping_add(seed.wrapping_mul(1013904223))%1000)as f32/1000.0;
                let due=h.overview_due();
                let next=h.choose_at(&pool,current,random,beat);
                if due{assert!(is_overview(next),"{seed} {i}: {next}");}
                if is_booth(next){assert!(beat-prior_booth>=48.0);prior_booth=beat;booth+=1;}
                if is_overview(next){broad+=1;}
                h.record_at(next,beat);current=next;beat+=8.0;
            }
            assert!(booth<=256/6+1 && broad>=256/2,"{seed}: booth={booth}, broad={broad}");
        }
    }
    #[test] fn drone_cuts_expire_on_end_hold_seek_or_missed_bar(){
        assert_eq!(pending_drone(8.0,7.5,true,false),Pending::Wait);
        assert_eq!(pending_drone(8.0,8.1,true,false),Pending::Fire);
        assert_eq!(pending_drone(8.0,8.1,false,false),Pending::Cancel);
        assert_eq!(pending_drone(8.0,8.1,true,true),Pending::Cancel);
        assert_eq!(pending_drone(8.0,12.0,true,false),Pending::Cancel);
        assert_eq!(pending_drone(8.0,0.5,true,false),Pending::Cancel);
        assert_eq!(pending_drone(8.0,f32::NAN,true,false),Pending::Cancel);
    }
}
