//! Asas de Mercúrio: a paired, folded relief emblem on the existing LED grid.
//! No new material, GPU geometry, texture or render pass.
type Rgb = [f32;3];
#[derive(Clone,Copy)]
pub(crate) struct Inputs {
    pub beat:f32,pub kick:f32,pub mid:f32,pub high:f32,pub energy:f32,pub vocal:f32,pub hat:f32,
    pub primary:Rgb,pub accent:Rgb,
}
fn unit(v:f32)->f32{if v.is_finite(){v.clamp(0.,1.)}else{0.}}
fn smooth(v:f32)->f32{let t=unit(v);t*t*(3.-2.*t)}
fn mix(a:Rgb,b:Rgb,t:f32)->Rgb{let t=unit(t);std::array::from_fn(|i|a[i]+(b[i]-a[i])*t)}
fn add(c:&mut Rgb,p:Rgb,k:f32){for i in 0..3{c[i]=(c[i]+p[i]*k).clamp(0.,0.98);}}
fn bump(x:f32,w:f32)->f32{smooth(1.-x.abs()/w)}
#[derive(Clone,Copy,Default)]
struct Wing {center:[f32;2],width:[f32;2],glint:f32,edge:f32,fade:f32}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(out:&mut[Rgb],cols:usize,rows:usize,x0:usize,y0:usize,x1:usize,y1:usize,f:Inputs){
    if x0>=x1||y0>=y1||x1>cols||y1>rows||cols.checked_mul(rows).is_none_or(|n|n>out.len()){return;}
    let b=if f.beat.is_finite(){f.beat.rem_euclid(64.)}else{0.};
    let k=unit(f.kick);let mid=unit(f.mid);let high=unit(f.high);let e=unit(f.energy);
    let hat=unit(f.hat);let vocal=unit(f.vocal);
    let steel=mix([0.28,0.47,0.64],f.primary.map(unit),0.18);
    let cyan=mix([0.025,0.25,0.50],f.primary.map(unit),0.15);
    let warm=mix([0.73,0.38,0.115],f.accent.map(unit),0.18);
    let w=(x1-x0)as f32;let h=(y1-y0)as f32;
    let fold=(b*std::f32::consts::TAU/16.).sin();
    let breath=0.5+0.5*(b*std::f32::consts::TAU/8.).cos();
    // The two opposed wings unfold and contract on musical phrases. Precompute
    // column-local surface data once; the inner pixel loop has no trig.
    for x in x0..x1 {
        let ax=(2.*(x-x0)as f32+1.-w).abs()/w;
        let t=unit((ax-0.07)/0.86);
        let sweep=0.5+0.5*(b*std::f32::consts::TAU/8.-t*2.6).sin();
        let tips=smooth(t*7.)*smooth((1.-t)*9.);
        let arc=0.13+0.62*t-0.10*t*t+(fold*0.10+0.05*vocal)*t;
        let inner=0.06+0.27*t+(fold*0.035)*t;
        let wf=Wing{
            center:[arc,inner],
            width:[(0.12+0.05*mid+0.03*k)*tips,(0.075+0.035*mid+0.026*k)*tips],
            glint:-0.42+0.72*sweep,
            edge:0.12+0.19*high+0.12*hat,
            fade:tips,
        };
        for y in y0..y1 {
            let ay=(2.*(y-y0)as f32+1.-h).abs()/h;
            let vignette=smooth((1.-ax)*9.)*smooth((1.-ay)*8.);
            let mut c=[0.006,0.012,0.023].map(|v|v*vignette);
            for i in 0..2 {
                let width=wf.width[i];
                if width<0.001{continue;}
                let q=(ay-wf.center[i])/width;
                let body=smooth((1.12-q.abs())*5.);
                // Wide silver facets and moving specular ridge establish relief
                // even in a low-resolution distant shot. Negative space between
                // the two wings stays black; treble lights the edge, not all LEDs.
                // Broad recessed blue fold and silver bevel, not a solid white fill.
                let recess=1.-0.72*bump(q+0.29,0.43);
                let face=(0.12+0.45*bump(q-0.30,0.73)+0.045*breath+0.07*e)*body*recess;
                add(&mut c,steel,face*vignette*wf.fade);
                add(&mut c,cyan,bump(q+0.31,0.65)*body*0.18*vignette*wf.fade);
                add(&mut c,[0.94,0.98,1.0],bump(q-wf.glint,0.24)*body*(0.15+0.10*k)*vignette*wf.fade);
                add(&mut c,warm,bump(q.abs()-0.93,0.31)*body*wf.edge*vignette*wf.fade);
            }
            // A single faceted central gem joins the wings, rather than a
            // floating logo. No words or fine symbols lost on the LED matrix.
            let gem_radius=ax/0.14+ay/(0.35+0.06*k);
            if gem_radius<1.13 {
                let fill=smooth((1.07-gem_radius)*8.);
                let facet=smooth((ax/0.14-ay/0.38+0.12)*3.);
                let stone=mix([0.018,0.055,0.12],mix(cyan,steel,0.72),facet*(0.70+0.20*mid));
                c=mix(c,stone,fill*(0.77+0.18*k));
                add(&mut c,warm,bump(gem_radius-0.96,0.18)*(0.14+0.17*high));
            }
            // Lift the midtones for distant festival cameras while preserving dark
            // folds: no global change to the existing LED exposure or other programs.
            out[y*cols+x]=c.map(|v|(v*1.38).clamp(0.,0.98));
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn sample(b:f32,k:f32,high:f32)->Inputs{Inputs{beat:b,kick:k,mid:0.6,high,energy:0.8,vocal:0.5,hat:0.7,primary:[0.16,0.32,0.91],accent:[0.98,0.32,0.12]}}
    fn frame(b:f32,k:f32,high:f32)->Vec<Rgb>{let mut grid=vec![[0.;3];128*40];paint(&mut grid,128,40,10,5,118,35,sample(b,k,high));grid}
    #[test]fn centered_balanced_and_bounded(){
        for (w,h) in [(128,40),(127,39),(129,41)]{for b in [0.,2.3,4.,9.,15.8,32.,63.9]{
            let mut g=vec![[0.;3];w*h];paint(&mut g,w,h,10,5,w-10,h-5,sample(b,0.5,0.6));
            let mut lit=0;
            for y in 0..h{for x in 0..w{
                let p=g[y*w+x];assert!(p.iter().all(|v|v.is_finite()&&*v>=0.&&*v<=0.98));
                if x<10||y<5||x>=w-10||y>=h-5{assert_eq!(p,[0.;3]);}
                else{
                    if p.into_iter().fold(0.,f32::max)>0.15{lit+=1;}
                    for mirrored in [g[y*w+w-1-x],g[(h-1-y)*w+x]]{
                        assert!(p.iter().zip(mirrored).all(|(&a,b)|(a-b).abs()<0.015));
                    }
                }
            }}
            assert!(lit>160 && lit<(w-20)*(h-10)/2,"coverage {lit}");
        }}
    }
    #[test]fn reacts_to_phrase_and_transients(){assert_ne!(frame(0.,0.2,0.3),frame(4.,0.2,0.3));assert_ne!(frame(3.,0.1,0.3),frame(3.,0.9,0.3));assert_ne!(frame(3.,0.2,0.1),frame(3.,0.2,0.9));assert_eq!(frame(0.,0.2,0.3),frame(64.,0.2,0.3));}
    #[test]fn finite_and_safe_with_invalid_inputs(){
        let mut g=vec![[0.;3];128*40];let mut p=sample(f32::NAN,f32::NAN,2.);
        p.primary=[f32::NAN;3];paint(&mut g,128,40,10,5,118,35,p);
        assert!(g.iter().flatten().all(|v|v.is_finite()));
        let mut short=vec![[0.;3];8];paint(&mut short,128,40,10,5,118,35,p);assert_eq!(short,vec![[0.;3];8]);
    }
}
