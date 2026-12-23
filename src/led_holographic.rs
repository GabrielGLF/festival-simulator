//! Three perspective LED illusions authored for the existing 128×40 stage matrix.
//! All geometry is virtual, and every sample remains on the physical LED plane.
//! Perspective + depth-tested opaque surfaces provide silhouette occlusion;
//! the actual scene uses the same texture upload, screen mesh and render passes.
//! No per-frame heap allocation, ray marching or additional scene lights.
use std::f32::consts::TAU;

type Rgb = [f32; 3];
#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    pub beat: f32,
    pub kick: f32,
    pub mid: f32,
    pub high: f32,
    pub energy: f32,
    pub vocal: f32,
    pub hat: f32,
    pub primary: Rgb,
    pub accent: Rgb,
}

const MAX_CELLS: usize = 4096; // exact stage safe rect = 108×30, also accommodates odd QA sizes
const DIST: f32 = 4.2;
const ICE: Rgb = [0.20, 0.75, 1.0];
const GOLD: Rgb = [1.0, 0.60, 0.23];
const INDIGO: Rgb = [0.39, 0.23, 0.88];
const SILVER: Rgb = [0.77, 0.90, 1.0];
const BLACK: Rgb = [0.003, 0.005, 0.010];
const LIGHT: V3 = V3(-0.515, 0.618, 0.594);
const HALF: V3 = V3(-0.289, 0.347, 0.893);

#[derive(Clone, Copy, Default, Debug)]
struct V3(f32, f32, f32);
impl V3 {
    fn add(self, v: Self) -> Self { Self(self.0+v.0,self.1+v.1,self.2+v.2) }
    fn sub(self, v: Self) -> Self { Self(self.0-v.0,self.1-v.1,self.2-v.2) }
    fn mul(self, v: f32) -> Self { Self(self.0*v,self.1*v,self.2*v) }
    fn dot(self, v: Self) -> f32 { self.0*v.0+self.1*v.1+self.2*v.2 }
    fn cross(self, v: Self) -> Self { Self(self.1*v.2-self.2*v.1,self.2*v.0-self.0*v.2,self.0*v.1-self.1*v.0) }
    fn unit(self) -> Self { self.mul(1.0/self.dot(self).sqrt().max(1e-9)) }
    fn rot_y(self, (s,c):(f32,f32)) -> Self { Self(c*self.0+s*self.2,self.1,-s*self.0+c*self.2) }
    fn rot_x(self, (s,c):(f32,f32)) -> Self { Self(self.0,c*self.1-s*self.2,s*self.1+c*self.2) }
    fn rot_z(self, (s,c):(f32,f32)) -> Self { Self(c*self.0-s*self.1,s*self.0+c*self.1,self.2) }
}
fn mix(a:Rgb,b:Rgb,k:f32)->Rgb {std::array::from_fn(|i|a[i]+(b[i]-a[i])*k)}
fn add(a:Rgb,b:Rgb,k:f32)->Rgb {std::array::from_fn(|i|(a[i]+b[i]*k).min(0.98))}
fn mul(a:Rgb,k:f32)->Rgb {a.map(|v|v*k)}
fn smooth(t:f32)->f32 {let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
fn cap(c:Rgb)->Rgb {c.map(|v|v.clamp(0.,0.98))}
fn unit(v:f32)->f32 {if v.is_finite(){v.clamp(0.,1.)}else{0.}}
fn sane(c:Rgb)->Rgb{c.map(unit)}
fn shade(n:V3, p:Rgb, rim:Rgb, detail:f32, kick:f32)->Rgb {
    // Shared broad key and restrained chrome highlights, not flat per-face colours.
    let diffuse=n.dot(LIGHT).max(0.);
    let h=n.dot(HALF).max(0.);
    let spec=h*h*h*h;let spec=spec*spec*spec;
    let edge=(1.-n.2.abs().clamp(0.,1.)).powi(3);
    let sky=(0.5+0.5*n.1).clamp(0.,1.);
    let ambient=0.085+0.15*sky;
    let c=mul(p,(ambient+diffuse*0.68)*(0.93+0.12*kick));
    let c=add(c,rim,edge*(0.20+detail*0.23));
    add(c,SILVER,spec*(0.50+detail*0.19))
}

#[derive(Clone,Copy,Default)]
struct Vertex { x:f32,y:f32, iz:f32, c:Rgb }

struct Canvas<'a> {
    grid: &'a mut [Rgb], stride:usize, x0:usize, y0:usize, w:usize, h:usize,
    scale:f32, depth:[f32;MAX_CELLS],
}
impl<'a> Canvas<'a> {
    fn new(grid:&'a mut [Rgb],stride:usize,x0:usize,y0:usize,w:usize,h:usize)->Self {
        Self{grid,stride,x0,y0,w,h,scale:h as f32*0.59,depth:[0.;MAX_CELLS]}
    }
    fn idx(&self,x:usize,y:usize)->usize { (self.y0+y)*self.stride+self.x0+x }
    fn put(&mut self,x:usize,y:usize,iz:f32,c:Rgb) {
        let d=y*self.w+x;
        if iz>self.depth[d] {
            self.depth[d]=iz;
            let i=self.idx(x,y);
            self.grid[i]=cap(c);
        }
    }
    fn project(&self,p:V3,c:Rgb)->Vertex {
        let iz=1./(DIST-p.2);
        let k=self.scale*DIST*iz;
        Vertex{x:self.w as f32*0.5+p.0*k,y:self.h as f32*0.5+p.1*k, iz,c}
    }
    fn triangle(&mut self,a:Vertex,b:Vertex,c:Vertex) {
        self.triangle_bevel(a,b,c,None);
    }
    fn triangle_bevel(&mut self,a:Vertex,b:Vertex,c:Vertex,bevel:Option<(Rgb,f32)>) {
        let det=(b.x-a.x)*(c.y-a.y)-(b.y-a.y)*(c.x-a.x);
        if det.abs()<0.0001 {return;}
        let inv=1./det;
        // A thin specular cut on the *inside* of the actual facet. Barycentric
        // coordinates multiplied by projected altitudes give distance in
        // LED cells, so changing perspective never stretches the bevel.
        let alt=bevel.map(|_|{
            let alt=|a:Vertex,b:Vertex|det.abs()/((a.x-b.x).powi(2)+(a.y-b.y).powi(2)).sqrt().max(0.01);
            [alt(b,c),alt(c,a),alt(a,b)]
        });
        let min_x=a.x.min(b.x).min(c.x).floor().max(0.) as usize;
        let min_y=a.y.min(b.y).min(c.y).floor().max(0.) as usize;
        let max_x=(a.x.max(b.x).max(c.x).ceil() as usize).min(self.w);
        let max_y=(a.y.max(b.y).max(c.y).ceil() as usize).min(self.h);
        // Only the projected bounding rectangle is evaluated.
        for y in min_y..max_y {for x in min_x..max_x {
            let dx=x as f32+0.5-a.x;let dy=y as f32+0.5-a.y;
            let wb=(dx*(c.y-a.y)-dy*(c.x-a.x))*inv;
            let wc=((b.x-a.x)*dy-(b.y-a.y)*dx)*inv;
            let wa=1.-wb-wc;
            if wa < -1e-5 || wb < -1e-5 || wc < -1e-5 {continue;}
            let iz=wa*a.iz+wb*b.iz+wc*c.iz;
            if iz>self.depth[y*self.w+x]{
                let ca=wa*a.iz/iz;let cb=wb*b.iz/iz;let cc=wc*c.iz/iz;
                let mut color=std::array::from_fn(|i|ca*a.c[i]+cb*b.c[i]+cc*c.c[i]);
                if let (Some((edge,power)),Some(alt))=(bevel,alt){
                    let d=(wa*alt[0]).min(wb*alt[1]).min(wc*alt[2]);
                    color=add(color,edge,power*smooth((0.68-d)*1.8));
                }
                self.put(x,y,iz,color);
            }
        }}
    }
    fn facet(&mut self,a:V3,b:V3,c:V3, color:Rgb, rim:Rgb, detail:f32,kick:f32,exposure:f32) {
        let n=b.sub(a).cross(c.sub(a)).unit();
        // Front-facing normal (camera at +Z); perspective-facing triangles
        // are retained by the depth buffer even when a crystal facet turns.
        let n=if n.dot(V3(0.,0.,DIST).sub(a))<0. {n.mul(-1.)}else{n};
        let reflected=n.dot(LIGHT).max(0.);
        let light=add(shade(n,color,rim,detail,kick),color,0.09+0.19*reflected);
        let bright=cap(mul(light,exposure));
        let dark=mul(bright,0.65+0.17*reflected);
        let spec=mix(SILVER,rim,0.24);
        let edge=(0.08+0.19*reflected+0.12*detail)*exposure;
        // Polished cuts light from one key source, with dark faces left
        // distinctly occluded. The bevel exists only on the surface itself.
        self.triangle_bevel(self.project(a,bright),self.project(b,mix(bright,dark,0.45)),self.project(c,dark),Some((spec,edge)))
    }
    fn backdrop(&mut self,beat:f32,primary:Rgb,accent:Rgb,intensity:f32) {
        // Receding rib lights establish a real vanishing point. They are deliberately
        // darker than the solid object and wide enough to survive the LED pitch.
        for y in 0..self.h {for x in 0..self.w {
            let u=(x as f32+0.5-self.w as f32*0.5)/self.scale;
            let v=(y as f32+0.5-self.h as f32*0.5)/self.scale;
            let edge=(1.-(u.abs()/(self.w as f32*0.5/self.scale))).max(0.);
            let rec=(u.abs()*0.52).max(v.abs()*1.72);
            let shadow=smooth((rec-0.27)*3.0);
            let frame=(1.-((rec-0.88).abs()*13.)).max(0.);
            let deep=(1.-((rec-0.55).abs()*16.)).max(0.);
            let side=smooth((u.abs()-0.60)*1.9);
            let rail=(1.-((v.abs()-u.abs()*0.23-0.035).abs()*17.)).max(0.);
            let breath=0.73+0.27*(beat*TAU/16.-rec*2.2).cos();
            let rgb=add(BLACK,primary,edge*shadow*(0.033+intensity*0.038));
            let rgb=add(rgb,accent,edge*(frame*0.075+deep*0.045+rail*side*0.10)*breath);
            let i=self.idx(x,y);self.grid[i]=rgb;
        }}
    }
    fn silhouette(&mut self,glow:Rgb,k:f32) {
        // A one-cell reflected rim is added *only* outside the true depth mask;
        // no expensive convolution and no blur on the actual metallic surface.
        for y in 1..self.h.saturating_sub(1){for x in 1..self.w.saturating_sub(1){
            let d=y*self.w+x;
            if self.depth[d]>0. {continue;}
            let n=[d-1,d+1,d-self.w,d+self.w].into_iter()
                .filter(|&p|self.depth[p]>0.).count();
            if n==0 {continue;}
            let i=self.idx(x,y);
            self.grid[i]=add(self.grid[i],glow,k*n as f32*0.046);
        }}
    }
}

fn crystal(canvas:&mut Canvas<'_>,center:V3,height:f32,width:f32,angle:f32,tilt:f32,p:Rgb,rim:Rgb,detail:f32,kick:f32,exposure:f32){
    const N:usize=6;
    let (sy,cy)=angle.sin_cos();
    let (sz,cz)=tilt.sin_cos();
    let turn=|v:V3|v.rot_y((sy,cy)).rot_z((sz,cz)).add(center);
    let top=turn(V3(0.,height,0.));
    let bottom=turn(V3(0.,-height,0.));
    let mut upper=[V3::default();N];
    let mut lower=upper;
    for i in 0..N{
        let(s,c)=(i as f32*TAU/N as f32).sin_cos();
        upper[i]=turn(V3(c*width,height*0.36,s*width));
        lower[i]=turn(V3(c*width*0.89,-height*0.27,s*width*0.89));
    }
    for i in 0..N{
        let j=(i+1)%N;
        let prism=mix(p,rim,if i%2==0{0.12}else{0.30});
        let upper_polish=mix(prism,SILVER,0.22);
        canvas.facet(top,upper[i],upper[j],upper_polish,rim,detail,kick,exposure);
        canvas.facet(upper[i],lower[i],upper[j],prism,rim,detail,kick,exposure);
        canvas.facet(upper[j],lower[i],lower[j],mix(prism,p,0.2),rim,detail,kick,exposure);
        canvas.facet(bottom,lower[j],lower[i],mix(prism,rim,0.26),rim,detail,kick,exposure);
    }
}

fn sphere_hit(o:V3,d:V3,center:V3,r:f32)->Option<f32>{
    let p=o.sub(center);let b=p.dot(d);let c=p.dot(p)-r*r;
    let disc=b*b-c;
    if disc<0. {None}else{
        let q=-b-disc.sqrt();
        if q>0. {Some(q)}else{None}
    }
}
fn sphere(canvas:&mut Canvas<'_>, center:V3, r:f32, base:Rgb, rim:Rgb,phase:f32, energy:f32, detail:f32, ring:Option<V3>) {
    let o=V3(0.,0.,DIST);
    let ring_inner=r*1.28;
    let ring_outer=r*1.95;
    let scale=canvas.scale;
    // Restrict the expensive analytic lighting to a conservative projected
    // square around the actual body or tilted ring. A moon is much cheaper still.
    let extent=if ring.is_some(){ring_outer}else{r};
    let p=canvas.project(center,[0.;3]);
    let px=scale*DIST*extent/(DIST-center.2-extent).max(1.0);
    let min_x=(p.x-px).floor().max(0.) as usize;
    let max_x=((p.x+px).ceil() as usize).min(canvas.w);
    let min_y=(p.y-px).floor().max(0.) as usize;
    let max_y=((p.y+px).ceil() as usize).min(canvas.h);
    let lat=(phase*0.25).sin_cos(); // only a gentle tilt; lighting remains fixed in world.
    for y in min_y..max_y {for x in min_x..max_x {
        let dx=(x as f32+0.5-canvas.w as f32*0.5)/scale;
        let dy=(y as f32+0.5-canvas.h as f32*0.5)/scale;
        let d=V3(dx,dy,-DIST).unit();
        let hit=sphere_hit(o,d,center,r);
        let ring_hit=ring.and_then(|normal|{
            let den=d.dot(normal);
            if den.abs()<1e-4{return None;}
            let t=center.sub(o).dot(normal)/den;
            if t<=0.{return None;}
            let wp=o.add(d.mul(t));
            let q=wp.sub(center);
            let rad=q.dot(q).sqrt();
            ((ring_inner..=ring_outer).contains(&rad)).then_some((t,wp,rad))
        });
        if let Some((_t,pos,rad))=ring_hit.filter(|&(t,_,_)|hit.is_none_or(|s|t<s)){
            let s=(rad-ring_inner)/(ring_outer-ring_inner);
            // Three distinct mineral bands with one very dark gap.
            let cassini=1.-0.82*(1.-((s-0.60).abs()*9.)).max(0.);
            let stripe=0.50+0.50*(1.-((s*2.65).fract()-0.45).abs()*1.75).max(0.);
            let shadow=if sphere_hit(pos.add(LIGHT.mul(0.004)),LIGHT,center,r).is_some(){0.23}else{1.};
            let mat=mix(rim,GOLD,0.34+0.24*(s*TAU).sin());
            let ring_dir=pos.sub(center).mul(1.0/rad);
            let side_light=(0.50+0.50*ring_dir.dot(LIGHT)).clamp(0.,1.);
            let bevel=(1.-(s.min(1.-s)*12.)).max(0.);
            let brightness=(0.23+0.34*stripe+0.24*side_light+0.09*detail+0.08*bevel)*cassini*shadow;
            canvas.put(x,y,1./(DIST-pos.2),mul(mat,brightness));
        } else if let Some(t)=hit {
            let pos=o.add(d.mul(t));
            let n=pos.sub(center).mul(1./r);
            let lat_n=n.rot_z(lat);
            // Atmospheric strata curl round a real sphere; these are printed
            // material stripes, not outlines of concentric circles.
            let cloud=(lat_n.1*14.+lat_n.0*1.75+lat_n.2*0.70+phase).sin();
            let cloud=mix(base,rim,0.17+0.25*cloud);
            let gas=shade(n,cloud,rim,detail,energy);
            let atmospheric=(1.-n.dot(d.mul(-1.)).max(0.)).powi(3)*(0.32+0.11*energy);
            canvas.put(x,y,1./(DIST-pos.2),add(gas,rim,atmospheric));
        }
    }}
}

const TORUS_M:usize=24;
const TORUS_N:usize=10;
type Torus=[[Vertex;TORUS_N];TORUS_M];

fn torus(canvas:&Canvas<'_>, center:V3, pose:((f32,f32),(f32,f32),(f32,f32)), tilted:bool, radius:f32,tube:f32,p:Rgb,rim:Rgb,detail:f32,kick:f32) -> Torus {
    const M:usize=TORUS_M;const N:usize=TORUS_N;
    let mut v=[[Vertex::default();N];M];
    // The two rings really interlock in 3D; one is in XY, the other XZ.
    // A single camera/pose transforms the complete sculpture.
    let rot=|p:V3| if tilted { V3(p.0,-p.2,p.1) } else {p};
    let scene=|p:V3|p.rot_y(pose.0).rot_x(pose.1).rot_z(pose.2);
    let cross_section:[(f32,f32);N]=std::array::from_fn(|j|(j as f32*TAU/N as f32).sin_cos());
    for (i,row) in v.iter_mut().enumerate(){
        let (su,cu)=(i as f32*TAU/M as f32).sin_cos();
        for (j,vertex) in row.iter_mut().enumerate(){
            let(sv,cv)=cross_section[j];
            let q=radius+tube*cv;
            let pos=scene(rot(V3(q*cu,q*su,tube*sv)).add(center));
            let n=scene(rot(V3(cv*cu,cv*su,sv)));
            let rim_polish=mix(p,SILVER,0.10+0.13*cv.max(0.));
            *vertex=canvas.project(pos,shade(n,rim_polish,rim,detail,kick));
        }
    }
    v
}

fn draw_torus(canvas:&mut Canvas<'_>,v:&Torus,fit:f32){
    const M:usize=TORUS_M;const N:usize=TORUS_N;
    let cx=canvas.w as f32*0.5;let cy=canvas.h as f32*0.5;
    let fit_vertex=|mut v:Vertex|{v.x=cx+(v.x-cx)*fit;v.y=cy+(v.y-cy)*fit;v};
    for i in 0..M {for j in 0..N{
        let a=fit_vertex(v[i][j]);let b=fit_vertex(v[(i+1)%M][j]);let c=fit_vertex(v[(i+1)%M][(j+1)%N]);let d=fit_vertex(v[i][(j+1)%N]);
        canvas.triangle(a,b,c);canvas.triangle(a,c,d);
    }}
}

/// program 0 = crystal triptych, 1 = ringed gas giant, 2 = interlocking sculpture.
/// Centered composition; fit and all trim remain owned by the existing stage painter.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(program:usize,grid:&mut [Rgb],cols:usize,rows:usize,x0:usize,y0:usize,x1:usize,y1:usize,input:Inputs){
    if program>2 || x0>=x1 || y0>=y1 || x1>cols || y1>rows
        || cols.checked_mul(rows).is_none_or(|n|n>grid.len())
        || (x1-x0).checked_mul(y1-y0).is_none_or(|n|n>MAX_CELLS) {return;}
    let beat=if input.beat.is_finite(){input.beat.rem_euclid(64.)}else{0.};
    let kick=unit(input.kick);let mid=unit(input.mid);let high=unit(input.high);
    let energy=unit(input.energy);let vocal=unit(input.vocal);let hat=unit(input.hat);
    let primary=sane(input.primary);let accent=sane(input.accent);
    let mut canvas=Canvas::new(grid,cols,x0,y0,x1-x0,y1-y0);
    let detail=0.65*high+0.35*hat;
    let a=mix(ICE,primary,0.21);
    let b=mix(GOLD,accent,0.24);
    canvas.backdrop(beat,primary,accent,energy);
    let spin=beat*TAU/16.;
    match program{
        0=>{
            let z=0.04+0.38*kick;
            let opening=0.11*mid;
            // Twin smaller crystals sit farther back and turn in opposing
            // directions; the central prism grows in perspective on kick.
            for side in [-1.,1.]{
                crystal(&mut canvas,V3(side*(1.88+opening),-0.03,-1.08),0.59,0.34,side*spin*0.5+0.84,side*0.24,mix(INDIGO,a,0.36),b,detail,kick,0.68);
            }
            crystal(&mut canvas,V3(0.,0.,z),0.68,0.69,spin,0.10*(spin*0.5).sin(),a,b,detail,kick,1.22);
        },
        1=>{
            let rot=beat*TAU/32.;
            let tilt=0.34+0.08*rot.cos();
            let normal=V3(0.,1.,0.).rot_x((-tilt).sin_cos()).rot_z((0.18+0.06*rot.sin()).sin_cos());
            // The two small moons are actual spheres, at separate depths.
            // They balance the centered gas giant without crossing its rings.
            sphere(&mut canvas,V3(-1.73,0.24,-0.68),0.225,mix(INDIGO,a,0.52),a,spin,energy,detail,None);
            sphere(&mut canvas,V3(1.80,-0.18,-0.42),0.27,mix(b,INDIGO,0.22),b,-spin,energy,detail,None);
            sphere(&mut canvas,V3(0.,0.,0.08+0.13*kick),0.57,mix(INDIGO,a,0.34),b,spin+vocal*0.6,energy,detail,Some(normal));
        },
        _=>{
            let angle=0.58+0.43*(beat*TAU/32.).sin();
            let pose=(angle.sin_cos(),(0.64+0.12*(beat*TAU/32.).cos()).sin_cos(),(0.20+0.18*(beat*TAU/16.).cos()).sin_cos());
            let tube=0.145+0.018*mid;
            // Both members share one depth buffer. The left rim hides the
            // right precisely at the crossing, then vice versa as it rotates.
            let spacing=0.37+0.025*kick;
            let one=torus(&canvas,V3(-spacing,0.,0.),pose,false,0.63,tube,a,mix(INDIGO,a,0.3),detail,kick);
            let two=torus(&canvas,V3(spacing,0.,0.),pose,true,0.63,tube,b,a,detail,kick);
            // One common perspective scale for the sculpture (not an
            // independent fit which would break the links). At each pose
            // projected vertices stay within a two-cell trim-safe margin.
            let cx=canvas.w as f32*0.5;let cy=canvas.h as f32*0.5;
            let (mut mx,mut my)=(1_f32,1_f32);
            for v in one.iter().flatten().chain(two.iter().flatten()){
                mx=mx.max((v.x-cx).abs());my=my.max((v.y-cy).abs());
            }
            let fit=((cx-2.0)/mx).min((cy-2.0)/my).clamp(0.,1.);
            draw_torus(&mut canvas,&one,fit);
            draw_torus(&mut canvas,&two,fit);
        }
    }
    canvas.silhouette(a,0.4+0.3*energy+0.3*detail);
}

#[cfg(test)]
mod tests{
    use super::*;
    fn input(beat:f32)->Inputs{Inputs{beat,kick:0.4,mid:0.55,high:0.5,energy:0.76,vocal:0.45,hat:0.5,primary:[0.18,0.32,0.92],accent:[1.,0.38,0.2]}}
    fn sample(n:usize,b:f32)->Vec<Rgb>{let mut o=vec![[0.;3];128*40];paint(n,&mut o,128,40,10,5,118,35,input(b));o}
    #[test]fn fit_keeps_trim_untouched_and_bright_centered_objects(){
        for (w,h) in [(128,40),(127,39),(129,41)]{
            for n in 0..3{for b in [0.,3.2,8.,16.,32.,63.7]{
                let mut o=vec![[0.;3];w*h];
                let (x0,y0,x1,y1)=(10,5,w-10,h-5);
                paint(n,&mut o,w,h,x0,y0,x1,y1,input(b));
                let mut count=0;let mut weight=0.;let mut sx=0.;let mut sy=0.;
                for y in 0..h{for x in 0..w{
                    let c=o[y*w+x];
                    assert!(c.iter().all(|v|v.is_finite()&&(0.0..=0.98).contains(v)));
                    if !(x0..x1).contains(&x)||!(y0..y1).contains(&y){assert_eq!(c,[0.;3]);}
                    let v=c.into_iter().fold(0.,f32::max);
                    if v>0.20{count+=1;weight+=v;sx+=v*x as f32;sy+=v*y as f32}
                }}
                assert!(count>70,"too sparse n={n} count={count}");
                assert!((sx/weight-(w-1) as f32*0.5).abs()<w as f32*0.13,"off-axis x n={n}");
                assert!((sy/weight-(h-1) as f32*0.5).abs()<h as f32*0.12,"off-axis y n={n}");
            }}
        }
    }
    #[test]fn all_three_motifs_are_distinct_animate_and_wrap(){
        for n in 0..3{
            assert_ne!(sample(n,1.),sample(n,3.2));assert_eq!(sample(n,0.),sample(n,64.));
            assert_ne!(sample(n,1.),sample((n+1)%3,1.));
        }
    }
    #[test]fn full_kick_poses_do_not_hit_the_safe_rect_edge(){
        for n in 0..3{for i in 0..64 {
            let mut o=vec![[0.;3];128*40];let mut v=input(i as f32);
            v.kick=1.;v.mid=1.;v.high=1.;v.hat=1.;
            paint(n,&mut o,128,40,10,5,118,35,v);
            for y in 5..35{for x in 10..118{
                if x==10||x==117||y==5||y==34{
                    let v=o[y*128+x].into_iter().fold(0.,f32::max);
                    assert!(v<0.19,"object hits trim-safe edge n={n} beat={i} x={x} y={y}: {v}");
                }
            }}
        }}
    }
    #[test]fn audio_changes_geometry_or_polish(){
        for n in 0..3{
            let mut a=vec![[0.;3];128*40];let mut b=a.clone();let mut c=a.clone();
            let mut v=input(4.0);v.kick=0.;v.mid=0.;v.high=0.;v.hat=0.;
            paint(n,&mut a,128,40,10,5,118,35,v);
            v.kick=1.;v.mid=1.;paint(n,&mut b,128,40,10,5,118,35,v);
            v.kick=0.;v.mid=0.;v.high=1.;v.hat=1.;paint(n,&mut c,128,40,10,5,118,35,v);
            assert_ne!(a,b);assert_ne!(a,c);assert_ne!(b,c);
        }
    }
    #[test]fn solid_surfaces_occlude_far_geometry_independent_of_submission_order(){
        let mut g=vec![[0.;3];32*20];let mut cv=Canvas::new(&mut g,32,0,0,32,20);
        let red=[0.8,0.,0.];let blue=[0.,0.,0.8];
        let tri=|cv:&mut Canvas<'_>,z,color|{
            cv.triangle(cv.project(V3(-0.60,-0.60,z),color),cv.project(V3(0.60,-0.60,z),color),cv.project(V3(0.,0.60,z),color));
        };
        tri(&mut cv,1.,red);tri(&mut cv,-1.,blue);
        assert!((cv.grid[10*32+16][0]-0.8).abs()<1e-5 && cv.grid[10*32+16][2]<1e-5);
        tri(&mut cv,2.,blue);assert!((cv.grid[10*32+16][2]-0.8).abs()<1e-5 && cv.grid[10*32+16][0]<1e-5);
        assert!(sphere_hit(V3(0.,0.,4.),V3(0.,0.,-1.),V3(0.,0.,0.),0.5).is_some());
        assert!(sphere_hit(V3(2.,0.,4.),V3(0.,0.,-1.),V3(0.,0.,0.),0.5).is_none());
    }
}
