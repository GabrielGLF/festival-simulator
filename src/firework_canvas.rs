//! Art-directed virtual sky effects. Coordinates and time are animation units,
//! NOT physical pyrotechnic parameters. Pure model; no devices or live controls.
pub(super) const SHELLS: usize = 3;
pub(super) const STARS: usize = 92;
pub(super) const SLOTS: usize = SHELLS * (STARS + 3);
pub(super) type V3 = [f32; 3];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Style { #[default] Peony, Chrysanthemum, Willow, Palm, Comet, Cascade }
pub(super) const STYLES: [Style; 6] = [Style::Chrysanthemum,Style::Willow,Style::Comet,Style::Palm,Style::Peony,Style::Cascade];

impl Style {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s { "peony"=>Self::Peony, "chrysanthemum"=>Self::Chrysanthemum,
            "willow"=>Self::Willow, "palm"=>Self::Palm, "comet"=>Self::Comet,
            "cascade"=>Self::Cascade, _=>return None })
    }
}
fn mix(a: V3,b: V3,t:f32)->V3 { core::array::from_fn(|i|a[i]+(b[i]-a[i])*t) }
fn add(a: V3,b: V3)->V3 { core::array::from_fn(|i|a[i]+b[i]) }
fn mul(a: V3,k:f32)->V3 { a.map(|v| v*k) }
fn ease(t:f32)->f32 { let x=t.clamp(0.0,1.0); x*x*(3.0-2.0*x) }
fn hash(seed:u32,i:u32)->f32 {
    let mut x=seed.wrapping_add(i.wrapping_mul(0x9e37_79b9));
    x^=x>>16; x=x.wrapping_mul(0x7feb_352d); x^=x>>15; x=x.wrapping_mul(0x846c_a68b); x^=x>>16;
    (x>>8) as f32 / 16_777_216.0
}
fn sphere(i:usize,n:usize,seed:u32)->V3 {
    let y=1.0-2.0*(i as f32+0.5)/n as f32;
    let th=(i as f32*2.399_963_1 + hash(seed,99)*6.283_185_3)+(hash(seed, i as u32)-0.5)*0.12;
    let r=(1.0-y*y).sqrt(); [th.cos()*r,y,th.sin()*r]
}
const WHITE:V3=[1.0,0.90,0.70];
const GOLD:V3=[1.0,0.49,0.10];
const EMBER:V3=[1.0,0.16,0.018];
const BLUE:V3=[0.10,0.52,1.0];
const RED:V3=[1.0,0.075,0.14];
const VIOLET:V3=[0.44,0.15,1.0];
const AQUA:V3=[0.10,1.0,0.73];

#[derive(Clone, Copy, Default)]
struct Star {
    velocity: V3, tint: V3, life:f32, drag:f32, fall:f32, trail:f32, width:f32,
    size:f32, phase:f32, glitter:f32,
}
impl Star {
    fn position(&self, center:V3, t:f32)->V3 {
        // A smooth, artistic deceleration and cascading Y curve.
        let path=t/(1.0+self.drag*t);
        let mut p=add(center,mul(self.velocity,path));
        p[1]-=self.fall*t*t/(1.0+0.22*t);
        p[0]+=0.15*t*t; p
    }
}

#[derive(Clone, Copy)]
struct Shell {
    style:Style, origin:V3, target:V3, launch_at:f32, rise:f32, stars:[Star;STARS],
    canceled:bool,
}
impl Default for Shell {
    fn default()->Self{Self{style:Style::Peony,origin:[0.0;3],target:[0.0;3],launch_at:0.0,rise:0.0,stars:[Star::default();STARS],canceled:true}}
}
fn star(style:Style,i:usize,seed:u32,scale:f32,accent:V3)->Star {
    let rnd=|j:u32|hash(seed,(i as u32)*17+j);
    let d=sphere(i,STARS,seed);
    let mut v=d;
    let (speed,life,drag,fall,trail,width,size,glitter,tint)=match style {
        // A luminous jewel-like bead with a tinted edge, not another golden trail.
        // Keep the same geometry budget and radial path; only the visual
        // fade, saturation and sprite footprint are adjusted.
        Style::Peony => (20.5,2.05,0.72,1.3,0.10,0.052,0.145,0.13,if i%5==0{WHITE}else{mix(accent,WHITE,0.27)}),
        Style::Chrysanthemum => (23.0,2.45,0.53,1.6,0.65,0.057,0.105,0.28,if i%5==0{WHITE}else{mix(GOLD,accent,0.20)}),
        Style::Willow => {v[1]=d[1]*0.63+0.12; (17.8,3.60,0.43,2.1,1.08,0.050,0.084,0.44,GOLD)},
        Style::Palm => {
            // Discrete asymmetric fronds with tiny secondary deviations.
            let p=sphere(i%18,18,seed);v=add(mul(p,0.92),mul(d,0.16));v[1]=v[1]*0.69+0.23;
            (24.0,2.75,0.56,1.65,0.82,0.063,0.102,0.32,if i%7==0{WHITE}else{GOLD})
        },
        Style::Comet => {let a=(i%9)as f32/8.0*2.0-1.0;v=[a*0.53+(rnd(6)-0.5)*0.05,0.98+(rnd(7)-0.5)*0.10,d[2]*0.13];(35.0,2.10,0.16,1.0,0.82,0.045,0.091,0.64,if i%3==0{WHITE}else{mix(GOLD,WHITE,0.50)})},
        Style::Cascade => {v=[d[0]*1.20,0.10+d[1]*0.28,d[2]*0.55];(19.0,3.20,0.70,2.5,0.52,0.046,0.076,0.88,if i%4==0{WHITE}else{GOLD})},
    };
    let variation=if style==Style::Peony{0.91+0.18*rnd(1)}else{0.78+0.42*rnd(1)};
    Star{velocity:mul(v,speed*scale*variation),tint,life:life*(0.86+0.28*rnd(2)),drag,fall,
        trail:trail*(0.78+0.44*rnd(3)),width:width*2.70*(0.8+0.4*rnd(4)),size:size*2.25*(0.78+0.38*rnd(5)),
        phase:rnd(9)*6.283_185_3,glitter}
}

#[derive(Clone, Copy)]
pub(super) struct Stroke {
    pub path:[V3;4], pub colors:[V3;4], pub alpha:[f32;4], pub width:f32,
    pub head_color:V3, pub head_alpha:f32, pub head_size:f32,
}

impl Stroke {
    fn halo(p:V3,color:V3,size:f32,alpha:f32)->Self { Self{
        path:[p;4],colors:[[0.0;3];4],alpha:[0.0;4],width:0.0,
        head_color:color,head_alpha:alpha,head_size:size
    }}
}

/// One bounded sky chapter. No per-frame allocation or random resampling.
pub(super) struct Display {
    shells:[Shell;SHELLS], age:f32, chapter:u32, alive:bool,
}
impl Default for Display{fn default()->Self{Self{shells:[Shell::default();SHELLS],age:0.0,chapter:0,alive:false}}}
impl Display {
    pub fn active(&self)->bool{self.alive}
    pub fn clear(&mut self){self.alive=false}
    pub fn cancel_unstarted(&mut self){
        for s in &mut self.shells {if self.age<s.launch_at+if s.style==Style::Comet{0.0}else{s.rise}{s.canceled=true;}}
    }
    pub fn start(&mut self, beat_seconds:f32, forced:Option<Style>) {
        let variant=forced.unwrap_or(STYLES[self.chapter as usize%STYLES.len()]);
        let serial=self.chapter; self.chapter=self.chapter.wrapping_add(1);
        let accent=[RED,BLUE,VIOLET,AQUA][serial as usize%4];
        let beat=beat_seconds.clamp(0.33,0.73);
        for i in 0..SHELLS {
            let side=if i==0{-1.0}else if i==1{1.0}else if serial%2==0{-1.0}else{1.0};
            let x=side*if i==2{83.0}else{58.0-4.0*i as f32};
            let y=if i==2{63.0}else{73.0-3.0*i as f32};
            let z=-74.0-5.0*i as f32;
            let seed=0x0ea2_2026u32.wrapping_add(serial.wrapping_mul(1337).wrapping_add(i as u32*941));
            // The third shell is a contrasting accent; QA shows each style alone.
            let style=forced.unwrap_or(if i==2{STYLES[(serial as usize+2)%6]}else{variant});
            let origin=if style==Style::Comet {[side*if i==2{60.0}else{34.0},2.5,-45.0-3.0*i as f32]}else{[x*0.91,2.5,z-2.5]};
            let mut shell=Shell {style,origin,target:[x,y,z],
                launch_at:if i==0{0.0}else if i==1{beat*0.5}else{beat*1.5},
                rise:beat*2.0, stars:[Star::default();STARS],canceled:false};
            for j in 0..STARS{shell.stars[j]=star(style,j,seed,if style==Style::Comet{1.82}else if i==2{1.18}else{1.58},accent);}
            self.shells[i]=shell;
        }
        self.age=0.0;self.alive=true;
    }
    pub fn advance(&mut self, dt:f32){
        if !self.alive{return;}
        self.age+=dt.clamp(0.0,0.05);
        self.alive=self.shells.iter().any(|s|!s.canceled&&self.age<s.launch_at+s.rise+4.4);
    }
    pub fn seek(&mut self, age:f32){self.age=age.max(0.0);self.alive=true;}
    fn rising(s:&Shell,t:f32)->V3 {
        let u=(t/s.rise.max(0.1)).clamp(0.0,1.0);
        // A cinematic upward reveal from behind the stage, easing near its apex.
        let mut p=mix(s.origin,s.target,1.0-(1.0-u)*(1.0-u));p[0]+=1.3*(u*3.14159).sin();p
    }
    pub fn visit(&self,mut emit:impl FnMut(usize,Stroke)){
        if !self.alive{return;}
        for (i,s) in self.shells.iter().enumerate(){
            if s.canceled || self.age<s.launch_at{continue;}
            let slot=i*(STARS+3);
            let local=self.age-s.launch_at;
            // Stage fan chapter: nine upward ribbons emerge sequentially
            // from each bank, rather than a sphere magically appearing above it.
            if s.style==Style::Comet {
                for (j,p) in s.stars.iter().enumerate(){
                    let arm=j%9;
                    let age=local-(j/9)as f32*0.052;
                    if age<=0.0 || age>=p.life {continue;}
                    let origin=add(s.origin,[(arm as f32-4.0)*1.15,0.0,0.0]);
                    let f=age/p.life;
                    let fade=(1.0-ease((f-0.46)/0.54))*ease(age/0.10);
                    let flicker=1.0-p.glitter*(0.5-0.5*(age*(22.0+p.phase)+p.phase).sin());
                    let path=core::array::from_fn(|k|p.position(origin,(age-p.trail*(3-k)as f32/3.0).max(0.0)));
                    let head=mul(WHITE,10.0);let tail=mul(GOLD,7.2);let a=fade*flicker;
                    emit(slot+3+j,Stroke{path,colors:[EMBER,mul(GOLD,3.2),tail,head],
                        alpha:[0.0,a*0.35,a*0.72,a*0.95],width:p.width,head_color:head,head_alpha:a,head_size:p.size});
                }
                continue;
            }
            if local<s.rise {
                let path=core::array::from_fn(|j|Self::rising(s,(local-(3-j)as f32*0.035).max(0.0)));
                emit(slot,Stroke{path,colors:[EMBER,mul(GOLD,3.0),mul(GOLD,6.0),mul(WHITE,8.0)],alpha:[0.0,0.42,0.80,0.98],width:0.17,
                    head_color:mul(WHITE,9.0),head_alpha:0.95,head_size:0.27});
                continue;
            }
            let age=local-s.rise;
            if age<0.18 {
                let a=(1.0-age/0.18).powi(2);
                emit(slot,Stroke::halo(s.target,mul(WHITE,6.5),2.3+age*5.0,a*0.72));
            }
            // Subtle illuminated residual smoke; not opaque billboards.
            if age<3.7 {
                for j in 0..2 {
                    let f=j as f32-0.5;
                    let p=add(s.target,[age*(0.23+f*0.20)+f*2.0,age*0.53,age*0.25+f]);
                    let a=0.10*(1.0-age/3.7)*ease(age/0.28);
                    // A tiny hint of the burst color in the fresh wisp,
                    // fading to cool neutral smoke rather than a fixed glow.
                    let tint=mix([0.49,0.45,0.43],s.stars[1].tint,0.24*(1.0-age/1.2).max(0.0));
                    emit(slot+1+j,Stroke::halo(p,tint,2.1+age*1.50,a));
                }
            }
            for (j,p) in s.stars.iter().enumerate(){
                if age>=p.life{continue;}
                let f=(age/p.life).clamp(0.0,1.0);
                let fade=if s.style==Style::Peony{
                    (1.0-ease((f-0.27)/0.73)).max(0.0)
                }else{(1.0-ease((f-0.15)/0.85)).max(0.0)};
                let flicker=(age*(19.0+p.phase*1.3)+p.phase).sin();
                let twinkle=1.0-p.glitter*(0.5-0.5*flicker);
                let head=if s.style==Style::Peony{
                    // Retain the colored shell while it is readable, then
                    // gently warm the fading beads into small embers.
                    mul(mix(p.tint,EMBER,ease((f-0.73)/0.27)),10.1*(0.78+0.22*(1.0-f)))
                }else{
                    mul(mix(p.tint,EMBER,ease((f-0.62)/0.38)),8.8*(0.72+0.28*(1.0-f)))
                };
                let tail=mul(mix(GOLD,p.tint,if s.style==Style::Peony{0.76}else{0.36}),7.0);
                let path=core::array::from_fn(|k| p.position(s.target,(age-p.trail*(3-k)as f32/3.0).max(0.0)));
                let al=fade*twinkle;
                emit(slot+3+j,Stroke{path,colors:[mul(EMBER,2.6),tail,tail,head],
                    alpha:[0.0,al*0.40,al*0.74,al*0.95],width:p.width*(0.65+0.35*fade),
                    head_color:head,head_alpha:al,head_size:p.size*(0.72+0.28*fade)});
            }
        }
    }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn staged_lifetimes_and_cleanup(){let mut d=Display::default();d.start(0.5,Some(Style::Willow));
   let mut count=0;d.seek(0.25);d.visit(|_,_|count+=1);assert_eq!(count,2);d.seek(1.5);count=0;d.visit(|_,_|count+=1);assert!(count>90);
   for _ in 0..180{d.advance(0.05);}assert!(!d.active());}
 #[test] fn fake_or_cancelled_rise_cannot_burst(){let mut d=Display::default();d.start(0.5,None);d.seek(0.3);d.cancel_unstarted();d.seek(2.0);let mut n=0;d.visit(|_,_|n+=1);assert_eq!(n,0);}
 #[test] fn all_six_styles_are_visually_distinct_and_finite(){let mut paths=vec![];for s in STYLES{let mut d=Display::default();d.start(0.5,Some(s));d.seek(2.3);let mut pts=vec![]; d.visit(|id,p|{assert!(id<SLOTS);assert!(p.path.iter().flatten().all(|v|v.is_finite()));pts.push((p.path,p.width));});assert!(pts.len()>0);paths.push(pts);}for i in 0..paths.len(){for j in i+1..paths.len(){assert_ne!(paths[i],paths[j]);}}}
 #[test] fn comet_fan_starts_at_stage_instead_of_materializing_in_sky(){let mut d=Display::default();d.start(0.5,Some(Style::Comet));d.seek(0.1);let mut n=0;d.visit(|_,s|{n+=1;assert!(s.path[3][1]<13.0);});assert!(n>0);}
 #[test] fn peony_beads_remain_readable_then_extinguish_without_new_slots(){
   let mut d=Display::default();d.start(0.49,Some(Style::Peony));
   for age in [1.7,2.2]{
    d.seek(age);let mut bright=0;let mut slots=std::collections::HashSet::new();
    d.visit(|id,s|{assert!(id<SLOTS);assert!(slots.insert(id));if id%(STARS+3)>=3 && s.head_alpha>0.22 && s.head_size>0.15{bright+=1}});
    assert!(bright>=STARS,"too few readable beads at {age}: {bright}");
   }
   d.seek(4.3);let mut stars=0;d.visit(|id,_|if id%(STARS+3)>=3{stars+=1});assert_eq!(stars,0);
 }
 #[test] fn successive_chapters_cycle_styles(){let mut d=Display::default();for s in STYLES{d.start(0.5,None);assert_eq!(d.shells[0].style,s);}}
 #[test] fn golden_strokes_keep_a_tail_as_the_head_falls(){let p=star(Style::Willow,0,42,1.0,GOLD);assert!(p.trail>0.5);assert!(p.position([0.;3],3.0)[1]<p.position([0.;3],2.0)[1]);}
}
