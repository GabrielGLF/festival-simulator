//! Industrial kinetic mosaic for the existing LED plane, not extra stage geometry.
//! Original mirrored, relief-like shutter glyph; accents travel in bounded sectors.
type Rgb=[f32;3];
const COLS:usize=12;
const ROWS:usize=5;
const HALF:[[u8;6];5]=[
    [0,1,1,1,0,1],
    [1,1,0,1,1,1],
    [1,0,1,1,0,0],
    [1,1,0,1,1,1],
    [0,1,1,1,0,1],
];
#[derive(Clone,Copy)]
pub(crate) struct Inputs {
    pub beat:f32,pub kick:f32,pub mid:f32,pub high:f32,pub energy:f32,pub hat:f32,
    pub primary:Rgb,pub accent:Rgb,
}
fn unit(v:f32)->f32{if v.is_finite(){v.clamp(0.,1.)}else{0.}}
fn mix(a:Rgb,b:Rgb,t:f32)->Rgb{let t=unit(t);std::array::from_fn(|i|a[i]+(b[i]-a[i])*t)}
fn scale(a:Rgb,t:f32)->Rgb{a.map(|v|unit(v*t))}
fn add(a:Rgb,b:Rgb,t:f32)->Rgb{std::array::from_fn(|i|(a[i]+b[i]*t).clamp(0.,0.98))}
fn smooth(x:f32)->f32{let x=unit(x);x*x*(3.-2.*x)}
fn bump(x:f32,w:f32)->f32{smooth(1.-x.abs()/w)}
#[derive(Clone,Copy,Default)]
struct Slat { active:bool, center:f32, width:f32, pulse:f32, level:f32 }

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(grid:&mut[Rgb],cols:usize,rows:usize,x0:usize,y0:usize,x1:usize,y1:usize,input:Inputs){
    if x0>=x1||y0>=y1||x1>cols||y1>rows||cols.checked_mul(rows).is_none_or(|n|n>grid.len()){return;}
    let b=if input.beat.is_finite(){input.beat.rem_euclid(64.)}else{0.};
    let k=unit(input.kick);let mid=unit(input.mid);let high=unit(input.high);
    let e=unit(input.energy);let hat=unit(input.hat);
    let steel=mix([0.58,0.67,0.78],input.primary.map(unit),0.32);
    let copper=mix([0.95,0.26,0.12],input.accent.map(unit),0.36);
    let mut slats=[Slat::default();COLS*ROWS];
    // Pair ranks are mirrored. The visible sculpture breathes in an
    // eight-beat cycle; kick opens the aperture rather than filling the screen.
    for row in 0..ROWS{for c in 0..COLS{
        let rank=c.min(COLS-1-c);let pair=(5-rank) as f32;
        let y=(row as i32-2).unsigned_abs() as f32;
        let wave=0.5+0.5*(b*std::f32::consts::TAU/8.-pair*0.56-y*0.35).cos();
        let chase=bump(pair-(b.rem_euclid(4.)/4.)*6.,1.3);
        let active=HALF[row][rank]!=0;
        // The steel body stays readable; the moving lighting is in the slot.
        // Shutter width and edge light react independently.
        let center=0.5+(wave-0.5)*0.20;
        let width=0.12+0.10*mid+0.095*k+0.04*wave;
        slats[row*COLS+c]=Slat{active,center,width,pulse:chase*(0.23+0.47*high+0.25*hat),
            level:0.23+0.15*e+0.13*wave+0.14*k};
    }}
    let w=(x1-x0)as f32;let h=(y1-y0)as f32;
    for y in y0..y1{for x in x0..x1{
        let u=(x-x0)as f32+0.5;let v=(y-y0)as f32+0.5;
        let nx=u/w;let ny=v/h;
        let border=smooth((nx.min(1.-nx)-0.032)*18.)*smooth((ny.min(1.-ny)-0.055)*12.);
        let gx=nx*COLS as f32;let gy=ny*ROWS as f32;
        let c=(gx as usize).min(COLS-1);let r=(gy as usize).min(ROWS-1);
        let px=gx.fract();let py=gy.fract();
        // Local mirrored coordinates keep the two halves an intentional crest.
        let sx=if c<COLS/2{px}else{1.-px};
        let sy=if r<=ROWS/2{py}else{1.-py};
        let s=slats[r*COLS+c];
        let join=smooth((px.min(1.-px)-0.065)*15.)*smooth((py.min(1.-py)-0.095)*12.);
        let groove=(sy-s.center).abs();
        let opening=smooth((s.width-groove)*14.);
        let bevel=bump(sx-0.13,0.11)*smooth((py.min(1.-py)-0.13)*8.);
        let lip=bump(groove-s.width,0.12);
        let edge=bump(py.min(1.-py)-0.15,0.13);
        let mut rgb=scale([0.018,0.024,0.036],border);
        if s.active{
            let body=join*(1.-opening);
            let brushed=0.86+0.14*bump(sx-0.43,0.40);
            rgb=add(rgb,steel,body*border*s.level*brushed);
            rgb=add(rgb,[0.87,0.92,0.99],body*border*bevel*(0.07+0.09*high));
            rgb=add(rgb,copper,join*border*lip*(0.10+0.34*s.pulse+0.13*k));
            rgb=add(rgb,steel,body*border*edge*0.09);
        }else{
            // Recessed panels are a deliberate negative-space glyph, not noise.
            rgb=add(rgb,steel,join*border*0.037);
            rgb=add(rgb,copper,join*border*bump(sy-0.5,0.11)*s.pulse*0.13);
        }
        grid[y*cols+x]=rgb;
    }}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn input(b:f32)->Inputs{Inputs{beat:b,kick:0.65,mid:0.48,high:0.82,energy:0.76,hat:0.6,primary:[0.18,0.32,0.9],accent:[0.9,0.2,0.08]}}
    fn sample(b:f32)->Vec<Rgb>{let mut v=vec![[0.;3];128*40];paint(&mut v,128,40,10,5,118,35,input(b));v}
    #[test]fn fit_symmetric_finite_and_animated(){
        for (w,h) in [(128,40),(129,41),(127,39)]{for b in [0.,0.37,1.,4.5,8.,36.,63.95]{
            let mut v=vec![[0.;3];w*h];paint(&mut v,w,h,10,5,w-10,h-5,input(b));
            let mut lit=0;
            for y in 0..h{for x in 0..w{
                let a=v[y*w+x];assert!(a.iter().all(|p|p.is_finite()&&*p>=0.&&*p<=0.98));
                if x<10||x>=w-10||y<5||y>=h-5{assert_eq!(a,[0.;3]);}
                else{
                    if a.into_iter().fold(0.,f32::max)>0.14{lit+=1;}
                    let b=v[y*w+(w-1-x)];
                    // Mirrored artwork, with tolerance for floating-point cell boundaries.
                    assert!(a.iter().zip(b).all(|(&l,r)|(l-r).abs()<0.04),"{w} {h} {x} {y}");
                }
            }}
            assert!(lit>180&&lit<(w-20)*(h-10)*3/4,"contrast {lit}");
        }}
        assert_eq!(sample(0.),sample(64.));
        assert_ne!(sample(0.),sample(1.25));
    }
    #[test]fn invalid_input_is_safe(){
        let mut v=vec![[0.;3];8];paint(&mut v,128,40,10,5,118,35,input(f32::NAN));assert_eq!(v,vec![[0.;3];8]);
        let mut o=vec![[0.;3];128*40];paint(&mut o,128,40,10,5,118,35,input(f32::NAN));
        assert!(o.iter().flatten().all(|v|v.is_finite()));
    }
}
