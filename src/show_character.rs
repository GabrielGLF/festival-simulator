//! A musical-character editor, not a genre recognition engine. Four authored
//! looks are selected conservatively from audible characteristics, never from BPM
//! or an artist/title alone. No allocation, new effects, fixture or texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Style {
    #[default] Neutral,
    Hypnotic, Industrial, Melodic, Monumental,
}
impl Style {
    pub(crate) fn parse_qa(s:&str)->Option<Self>{
        match s {
            "neutral"=>Some(Self::Neutral),
            "psytrance"|"hypnotic"=>Some(Self::Hypnotic),
            "techno"|"industrial"=>Some(Self::Industrial),
            "progressive"|"melodic"=>Some(Self::Melodic),
            "bigroom"|"monumental"=>Some(Self::Monumental),
            _=>None,
        }
    }
    /// Artistic look only: intentionally no claim that the audio classifier
    /// identified the true music genre or its tags.
    pub(crate) fn hud_suffix(self)->&'static str{match self{
        Self::Neutral=>"",
        Self::Hypnotic=>" · estética hipnótica",
        Self::Industrial=>" · estética industrial",
        Self::Melodic=>" · estética melódica",
        Self::Monumental=>" · estética monumental",
    }}
    fn index(self)->Option<usize>{match self {
        Self::Neutral=>None,Self::Hypnotic=>Some(0),Self::Industrial=>Some(1),
        Self::Melodic=>Some(2),Self::Monumental=>Some(3),
    }}
}
const STYLES:[Style;4]=[Style::Hypnotic,Style::Industrial,Style::Melodic,Style::Monumental];
// Bass drive, mid/vocal body, rolling subdivision, transient impact. These
// overlapping musical signatures intentionally leave ambiguous mixes neutral.
const PROFILES:[[f32;4];4]=[
    [0.83,0.27,0.69,0.43],
    [0.78,0.24,0.26,0.65],
    [0.48,0.73,0.23,0.34],
    [0.63,0.45,0.20,0.84],
];
#[derive(Clone,Copy,Debug)]
pub(crate) struct Evidence{
    pub(crate) bpm:f32,
    pub(crate) drive:f32,
    pub(crate) tone:f32,
    pub(crate) roll:Option<f32>,
    pub(crate) strike:f32,
}
fn unit(v:f32)->f32{if v.is_finite(){v.clamp(0.0,1.0)}else{0.0}}
fn classify(e:Evidence)->Style{
    if ![e.bpm,e.drive,e.tone,e.strike].iter().all(|v|v.is_finite())
        || e.bpm<98.0||e.bpm>180.0{return Style::Neutral;}
    let x=[unit(e.drive),unit(e.tone),unit(e.roll.unwrap_or(0.0)),unit(e.strike)];
    // No roll feature means greater uncertainty, not a hypothetical zero roll.
    let w=[1.0,1.25,if e.roll.is_some(){1.1}else{0.0},1.0];
    let total=w.iter().sum::<f32>();
    let mut distances=[0.0;4];
    for i in 0..4 {
        distances[i]=x.iter().zip(PROFILES[i]).zip(w).map(|((&v,p),w)|w*(v-p).abs()).sum::<f32>()/total;
    }
    let mut first=0;let mut second=f32::INFINITY;
    for i in 1..4{
        if distances[i]<distances[first]{second=second.min(distances[first]);first=i;}
        else{second=second.min(distances[i]);}
    }
    let gap=second-distances[first];
    // Absolute fit AND unique acoustic match are required before tempo can
    // veto an outlier. A BPM difference cannot convert ambiguous audio.
    if distances[first]>0.205 || gap < if e.roll.is_some(){0.075}else{0.10}{
        return Style::Neutral
    }
    let compatible=match STYLES[first]{
        Style::Hypnotic=>(130.0..=172.0).contains(&e.bpm)&&e.roll.is_some(),
        Style::Industrial=>(115.0..=162.0).contains(&e.bpm),
        Style::Melodic=>(105.0..=146.0).contains(&e.bpm),
        Style::Monumental=>(115.0..=156.0).contains(&e.bpm),
        Style::Neutral=>false,
    };
    if compatible{STYLES[first]}else{Style::Neutral}
}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Input {
    pub(crate) beat:f32,
    pub(crate) audible:bool,
    pub(crate) live:bool,
    pub(crate) protect:bool,
    pub(crate) reset:bool,
    pub(crate) evidence:Evidence,
}
#[derive(Default)]
pub(crate) struct Editor {
    style:Style,
    pending:Option<Style>,
    pending_phrases:u8,
    high_beat:Option<f32>,
    phrase:Option<i64>,
    samples:[f32;5],
    weight:f32,
    roll_weight:f32,
    weights:[f32;4],
    missing_beats:f32,
}
impl Editor {
    pub(crate) fn style(&self)->Style {self.style}
    fn clear_sample(&mut self){
        self.samples=[0.0;5];self.weight=0.0;self.roll_weight=0.0;
    }
    pub(crate) fn force(&mut self,style:Style){
        self.style=style;
        self.pending=None;self.pending_phrases=0;
        self.weights=std::array::from_fn(|i|if style.index()==Some(i){1.0}else{0.0});
    }
    pub(crate) fn update(&mut self,input:Input){
        let beat=input.beat;
        if !beat.is_finite()||!input.live||input.reset {
            *self=Self::default();
            return;
        }
        let phrase=(beat/16.0).floor() as i64;
        let Some(high)=self.high_beat else{
            self.high_beat=Some(beat);self.phrase=Some(phrase);return;
        };
        let delta=beat-high;
        if delta < -0.65 || delta > 3.0 {
            *self=Self::default();
            self.high_beat=Some(beat);self.phrase=Some(phrase);
            return;
        }
        if delta<=0.0{return;}
        // Duplicated/negative PLL corrections cannot add observations twice.
        // Ignore timeline gaps rather than simulating their lost samples.
        self.high_beat=Some(beat);
        let advance=delta.min(0.5);
        if Some(phrase)!=self.phrase {
            self.phrase=Some(phrase);
            // Pick a look at a normal phrase boundary only; never displace an
            // active suspense/drop reveal, nor learn from its blackout.
            if self.weight>=10.0 && !input.protect && input.audible{
                let q=classify(Evidence{bpm:self.samples[0]/self.weight,drive:self.samples[1]/self.weight,
                    tone:self.samples[2]/self.weight,roll:(self.roll_weight>=self.weight*0.7)
                    .then(||self.samples[3]/self.roll_weight),strike:self.samples[4]/self.weight});
                self.observe_phrase(q);
            }else if !input.protect && self.missing_beats>=16.0{
                self.observe_phrase(Style::Neutral);
            }else{
                self.pending=None;self.pending_phrases=0;
            }
            self.clear_sample();
        }
        if input.audible&&!input.protect&&[input.evidence.bpm,input.evidence.drive,input.evidence.tone,input.evidence.strike].iter().all(|v|v.is_finite()){
            let e=input.evidence;
            self.samples[0]+=e.bpm*advance;
            self.samples[1]+=unit(e.drive)*advance;
            self.samples[2]+=unit(e.tone)*advance;
            if let Some(roll)=e.roll.filter(|v|v.is_finite()){
                self.samples[3]+=unit(roll)*advance;self.roll_weight+=advance;
            }
            self.samples[4]+=unit(e.strike)*advance;
            self.weight+=advance;
            self.missing_beats=0.0;
        }else if !input.protect{
            self.missing_beats+=advance;
            self.missing_beats=self.missing_beats.min(64.0);
        }
        // Smooth palette/speed continuously without ramping on held cues.
        if !input.protect{
            let k=1.0-(-advance/0.7).exp();
            for (i,w) in self.weights.iter_mut().enumerate(){
                *w+=(if self.style.index()==Some(i){1.0}else{0.0}-*w)*k;
            }
        }
    }
    fn observe_phrase(&mut self,style:Style){
        if self.style==style {self.pending=None;self.pending_phrases=0;return;}
        if self.pending==Some(style){self.pending_phrases+=1;}
        else{self.pending=Some(style);self.pending_phrases=1;}
        // Two phrase votes make both entry and exit resistant to noisy audio.
        if self.pending_phrases>=2{self.style=style;self.pending=None;self.pending_phrases=0;}
    }
    /// Every style has a recognisable two-colour lighting identity, with
    /// four authored chapters. Keep some of the automatic base rotation
    /// and the exact peak of each incoming colour: style is not intensity.
    /// The caller still bypasses this entirely for manual preset choices.
    pub(crate) fn palette(&self,pair:([f32;3],[f32;3]),chapter:i64)->([f32;3],[f32;3]){
        // Order: hypnotic acid/UV; industrial steel/red; melodic twilight/
        // peach; monumental ember/gold. Avoid the same greens across
        // non-hypnotic styles, but vary each pair across four phrases.
        const COLORS:[[[[f32;3];2];4];4]=[
            [
                [[0.06,0.93,0.22],[0.65,0.04,1.0]],
                [[0.00,0.78,1.00],[0.82,0.10,0.95]],
                [[0.13,0.96,0.18],[0.68,0.06,1.00]],
                [[0.02,0.82,0.64],[0.92,0.08,0.55]],
            ],
            [
                [[0.07,0.28,0.90],[0.94,0.06,0.09]],
                [[0.12,0.45,0.94],[0.81,0.14,0.08]],
                [[0.08,0.27,0.95],[0.96,0.10,0.08]],
                [[0.20,0.50,0.98],[0.75,0.28,0.14]],
            ],
            [
                [[0.55,0.12,0.96],[0.98,0.55,0.35]],
                [[0.45,0.23,0.98],[0.98,0.40,0.58]],
                [[0.55,0.10,0.92],[0.98,0.53,0.25]],
                [[0.65,0.24,0.94],[0.95,0.42,0.69]],
            ],
            [
                [[0.99,0.27,0.04],[0.99,0.79,0.29]],
                [[0.94,0.48,0.08],[0.97,0.86,0.60]],
                [[0.99,0.31,0.05],[0.99,0.78,0.30]],
                [[0.93,0.62,0.08],[0.98,0.80,0.50]],
            ],
        ];
        if self.weights.iter().sum::<f32>() <= 1e-6 {return pair;}
        let at=chapter.rem_euclid(4)as usize;
        let peak=|c:[f32;3]|c[0].max(c[1]).max(c[2]);
        let base=[pair.0,pair.1];
        let mut out=base;
        for side in 0..2 {
            let p=peak(base[side]);
            if p <= 0.0001 {continue;}
            // Authoring weight leaves 22–28% of the automatic preset at
            // a settled style; weights remain convex through transitions.
            let bias=if side==0{0.78}else{0.72};
            for (j,w) in self.weights.iter().enumerate() {
                let authored=COLORS[j][at][side];
                let scale=p/peak(authored).max(0.001);
                for i in 0..3 {
                    out[side][i]+=(authored[i]*scale-base[side][i])*w*bias;
                }
            }
            let k=p/peak(out[side]).max(0.0001);
            out[side]=out[side].map(|v|(v*k).clamp(0.0,p));
        }
        (out[0],out[1])
    }
    pub(crate) fn sweep_rate(&self)->f32{
        1.0+self.weights.iter().zip([1.14,1.07,0.83,0.98]).map(|(w,k)|w*(k-1.0)).sum::<f32>()
    }
}
fn preferred(style:Style,program:usize)->bool{
    match style{
        Style::Hypnotic=>matches!(program,3|7|12|16|20|24|26|28|30),
        Style::Industrial=>matches!(program,1|4|5|10|11|17|21|22|23|25|30),
        Style::Melodic=>matches!(program,2|6|8|13|14|15|18|19|26|27|28|29),
        Style::Monumental=>matches!(program,0|7|9|10|11|12|20|22|23|27|28|30),
        Style::Neutral=>false,
    }
}
/// Preserve every authored family and its base rotation every third slot.
/// Two character slots use only the programs legal for the actual section.
/// Selection does not create or remove an impact cue or alter the painter.
pub(crate) fn program(style:Style,pool:&[usize],slot:i64,offset:i64)->usize{
    let original=pool[(slot+offset).rem_euclid(pool.len() as i64) as usize];
    if style==Style::Neutral{return original;}
    // Independent chapter counter ensures even families divisible by three
    // eventually visit every original design as well as their favored clips.
    if slot.rem_euclid(3)==2{
        return pool[(slot.div_euclid(3)+offset).rem_euclid(pool.len()as i64)as usize];
    }
    let count=pool.iter().filter(|&&p|preferred(style,p)).count();
    if count==0{return original;}
    let phase=(slot.div_euclid(3)*2+slot.rem_euclid(3)+offset).rem_euclid(count as i64)as usize;
    pool.iter().filter(|&&p|preferred(style,p)).nth(phase).copied().unwrap_or(original)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ep(i:usize)->Evidence{let p=PROFILES[i];Evidence{bpm:if i==0{145.0}else{128.0},drive:p[0],tone:p[1],roll:Some(p[2]),strike:p[3]}}
    fn sample(e:Evidence,beat:f32)->Input{Input{beat,audible:true,live:true,protect:false,reset:false,evidence:e}}
    fn span(ed:&mut Editor,e:Evidence,from:u32,to:u32){for i in from..=to{ed.update(sample(e,i as f32*0.25));}}
    #[test] fn prototype_audio_matches_at_shared_tempo(){for i in 0..4{assert_eq!(classify(ep(i)),STYLES[i]);}
        assert_eq!(classify(Evidence{bpm:140.0,..ep(1)}),Style::Industrial);}
    #[test] fn bpm_alone_and_ambiguous_audio_are_neutral(){
        for bpm in [120.,128.,145.,154.]{
            let e=Evidence{bpm,drive:0.0,tone:0.0,roll:None,strike:0.0};
            assert_eq!(classify(e),Style::Neutral);
            let mid=Evidence{bpm,drive:0.805,tone:0.255,roll:Some(0.475),strike:0.54};
            assert_eq!(classify(mid),Style::Neutral);
        }
    }
    #[test] fn stable_audio_commits_only_at_second_phrase(){
        let mut d=Editor::default();span(&mut d,ep(0),0,127);assert_eq!(d.style(),Style::Neutral);
        d.update(sample(ep(0),32.0));assert_eq!(d.style(),Style::Hypnotic);
        span(&mut d,ep(1),129,191);assert_eq!(d.style(),Style::Hypnotic);
        span(&mut d,ep(1),192,256);assert_eq!(d.style(),Style::Industrial);
    }
    #[test] fn alternating_uncertain_phrases_do_not_flicker(){
        let mut d=Editor::default();
        for i in 0..400{d.update(sample(ep((i/64%2)as usize),i as f32*0.25));}
        assert_eq!(d.style(),Style::Neutral);
    }
    #[test] fn drops_holds_visibility_and_seek_are_protected(){
        let mut d=Editor::default();span(&mut d,ep(0),0,127);
        let e=ep(0);d.update(Input{protect:true,..sample(e,32.0)});assert_eq!(d.style(),Style::Neutral);
        for i in 129..=192{d.update(Input{protect:true,..sample(e,i as f32*0.25)});}
        assert_eq!(d.style(),Style::Neutral);
        d.force(Style::Industrial);d.update(Input{reset:true,..sample(e,49.0)});assert_eq!(d.style(),Style::Neutral);
        d.force(Style::Melodic);d.update(sample(e,50.));d.update(sample(e,82.));assert_eq!(d.style(),Style::Neutral);
    }
    #[test] fn jitter_and_missing_fresh_signal_do_not_retain_old_style(){
        let mut d=Editor::default();d.force(Style::Monumental);d.update(sample(ep(3),1.0));
        for b in [1.1,1.09,1.12,1.10,1.2]{d.update(sample(ep(3),b));}
        assert!((d.weight-0.2).abs()<0.001);
        d.update(Input{live:false,..sample(ep(3),1.25)});assert_eq!(d.style(),Style::Neutral);
    }

    #[test] fn style_weights_are_convex_and_sweep_never_teleports(){
        let mut d=Editor::default();
        span(&mut d,ep(0),0,140);
        assert_eq!(d.style(),Style::Hypnotic);
        assert!(d.weights[0]>0.9 && d.weights[0]<=1.0);
        let before=d.sweep_rate();
        for n in 141..=256{d.update(sample(ep(1),n as f32*0.25));}
        assert!(d.weights.iter().all(|v|(0.0..=1.0).contains(v)));
        assert!(d.weights.iter().sum::<f32>()<=1.00001);
        assert!(d.sweep_rate()<=before+0.005);
    }
    #[test] fn missing_audio_requires_phrase_boundary_to_leave_old_style(){
        let mut d=Editor::default();d.force(Style::Monumental);
        d.update(sample(ep(3),0.0));
        for i in 1..128{
            d.update(Input{audible:false,..sample(ep(3),i as f32*0.25)});
            assert_eq!(d.style(),Style::Monumental);
        }
        // The two qualifying missing-evidence boundaries are 32 and 48;
        // no mid-phrase timeout jumps out of an established style.
        for i in 128..192{
            d.update(Input{audible:false,..sample(ep(3),i as f32*0.25)});
            assert_eq!(d.style(),Style::Monumental);
        }
        d.update(Input{audible:false,..sample(ep(3),48.0)});
        assert_eq!(d.style(),Style::Neutral);
    }
    #[test] fn ordinary_rotation_visits_every_authored_program_for_each_style(){
        let pool=[0,1,2,3,7,16,28,29,30];
        for style in STYLES {
            let seen:std::collections::BTreeSet<_>=(0..pool.len()as i64).map(|n|program(style,&pool,n*3+2,0)).collect();
            assert_eq!(seen,pool.into_iter().collect());
        }
    }
    #[test] fn no_detailed_roll_never_invents_hypnotic_and_qa_is_explicit(){
        let mut e=ep(0);e.roll=None;
        assert_ne!(classify(e),Style::Hypnotic);
        assert_eq!(Style::parse_qa("psytrance"),Some(Style::Hypnotic));
        assert_eq!(Style::parse_qa("surprise"),None);
        assert_eq!(Style::Melodic.hud_suffix()," · estética melódica");
    }
    #[test] fn authored_styles_are_distinct_even_in_the_same_green_chapter(){
        let base=([0.0,1.0,0.08],[1.0,0.08,0.0]);
        let distance=|a:([f32;3],[f32;3]),b:([f32;3],[f32;3])|
            a.0.into_iter().zip(b.0).chain(a.1.into_iter().zip(b.1))
                .map(|(x,y)|(x-y).abs()).sum::<f32>();
        for chapter in -4..8 {
            let looks=STYLES.map(|style|{
                let mut ed=Editor::default();ed.force(style);ed.palette(base,chapter)
            });
            for a in 0..4 {for b in a+1..4{
                assert!(distance(looks[a],looks[b])>0.78,"chapter {chapter}, styles {a}/{b}");
            }}
        }
        let mut ed=Editor::default();ed.force(Style::Industrial);
        let (f,a)=ed.palette(base,6);
        assert!(f[2]>f[1] && f[2]>f[0] && a[0]>a[1]);
        ed.force(Style::Melodic);
        let (f,_)=ed.palette(base,6);
        assert!(f[2]>f[1] && f[0]>f[1]);
        ed.force(Style::Monumental);
        let (f,_)=ed.palette(base,6);
        assert!(f[0]>f[1] && f[1]>f[2]);
    }
    #[test] fn identity_never_changes_colour_peak_or_neutral_pair(){
        let base=([0.17,0.62,0.3],[0.42,0.08,0.11]);
        let peak=|p:[f32;3]|p[0].max(p[1]).max(p[2]);
        let mut ed=Editor::default();
        assert_eq!(ed.palette(base,6),base);
        for q in STYLES{
            ed.force(q);
            for chapter in 0..8{
                let (a,b)=ed.palette(base,chapter);
                assert!((peak(a)-peak(base.0)).abs()<1e-5);
                assert!((peak(b)-peak(base.1)).abs()<1e-5);
                assert_eq!(ed.palette(([0.0;3],[0.0;3]),chapter),([0.0;3],[0.0;3]));
            }
        }
    }
    #[test] fn held_cue_does_not_move_style_weights_or_palette(){
        let mut ed=Editor::default();ed.force(Style::Industrial);
        let base=([0.0,1.0,0.0],[1.0,0.0,0.0]);
        let previous=ed.palette(base,6);
        for i in 0..160{ed.update(Input{protect:true,..sample(ep(2),i as f32*0.25)});}
        assert_eq!(ed.style(),Style::Industrial);
        assert_eq!(ed.palette(base,6),previous);
    }
    #[test] fn genre_bias_is_bounded_keeps_pool_and_base_rotation(){
        let p=[0,1,3,13,28,29,30];
        for q in STYLES{
            for n in -18..18{
                let picked=program(q,&p,n,0);
                assert!(p.contains(&picked));
                if n.rem_euclid(3)==2{assert_eq!(picked,program(Style::Neutral,&p,n.div_euclid(3),0));}
                else{assert!(preferred(q,picked));}
            }
            let mut d=Editor::default();d.force(q);
            let pair=([0.0,0.3,1.0],[1.0,0.7,0.0]);
            let a=d.palette(pair,-1);
            assert!(a.0.into_iter().chain(a.1).all(|x|(0.0..=1.0).contains(&x)));
            assert!((0.8..1.2).contains(&d.sweep_rate()));
        }
    }
}
