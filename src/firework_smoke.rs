//! Baked alpha art for virtual firework wisps. Existing additive mesh
//! samples this third atlas tile; sparks and trail tiles remain unchanged.
pub(super) const TILE:u32=64;
pub(super) const WIDTH:u32=TILE*3;
pub(super) fn tile_uv(tile:u32)->(f32,f32){
    ((tile*TILE)as f32/WIDTH as f32+0.5/WIDTH as f32,
     ((tile+1)*TILE)as f32/WIDTH as f32-0.5/WIDTH as f32)
}
fn ease(x:f32)->f32{let x=x.clamp(0.0,1.0);x*x*(3.0-2.0*x)}
fn hash(x:i32,y:i32)->f32{
    let mut n=(x as u32).wrapping_mul(0x7feb_352d)^(y as u32).wrapping_mul(0x846c_a68b)^0x20261222;
    n^=n>>16;n=n.wrapping_mul(0x7feb_352d);n^=n>>15;n=n.wrapping_mul(0x846c_a68b);n^=n>>16;
    (n>>8)as f32/16_777_216.0
}
fn noise(x:f32,y:f32)->f32{
    let i=x.floor()as i32;let j=y.floor()as i32;
    let u=ease(x-i as f32);let v=ease(y-j as f32);
    let a=hash(i,j)+(hash(i+1,j)-hash(i,j))*u;
    let b=hash(i,j+1)+(hash(i+1,j+1)-hash(i,j+1))*u;
    a+(b-a)*v
}
pub(super) fn alpha(u:f32,v:f32)->f32{
    // Multiple overlapping uneven wisps and a feathered silhouette,
    // deliberately not a solid disc or repeated circular particle.
    let warp_x=(noise(u*3.4+4.0,v*2.9+8.0)-0.5)*0.31;
    let warp_y=(noise(u*3.2+10.0,v*3.6+3.0)-0.5)*0.32;
    let x=u+warp_x;let y=v+warp_y;
    let mut density=0.0f32;
    for (cx,cy,rx,ry,strength) in [
        (-0.20,-0.09,0.42,0.36,0.82), (0.05,-0.08,0.33,0.41,0.70),
        (0.35,0.13,0.38,0.28,0.60), (-0.22,0.27,0.43,0.26,0.66),
        (0.24,-0.37,0.29,0.31,0.48), (-0.43,-0.29,0.24,0.22,0.38),
        (0.03,0.38,0.25,0.31,0.42),
    ]{
        let p=((x-cx)/rx).powi(2)+((y-cy)/ry).powi(2);
        let puff=(-1.32*p).exp()*strength;
        density=1.0-(1.0-density)*(1.0-puff);
    }
    let cloud=0.35+0.43*noise(u*6.2+7.3,v*6.8+4.1)+0.22*noise(u*14.0+3.2,v*13.5+9.1);
    let feather=(1.0-ease((u*u+v*v-0.47)/0.50))
        *ease((1.0-u.abs())*8.0)*ease((1.0-v.abs())*8.0);
    (density*cloud*feather).clamp(0.0,1.0)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn atlas_has_three_separate_full_resolution_tiles(){
   assert_eq!((WIDTH,TILE),(192,64));
   for i in 0..3 {let(l,r)=tile_uv(i);assert!(l<r);if i<2{assert!(r<tile_uv(i+1).0)};}
 }
 #[test]fn smoke_is_translucent_and_edges_are_zero(){
   for i in 0..64{let v=i as f32/31.5-1.0;
     for p in [(1.0,v),(-1.0,v),(v,1.0),(v,-1.0)]{assert_eq!(alpha(p.0,p.1),0.0);}
   }
   let mut max=0.0f32;let mut cover=0;
   for y in 0..64{for x in 0..64{let p=alpha(x as f32/31.5-1.0,y as f32/31.5-1.0);assert!((0.0..=1.0).contains(&p));max=max.max(p);if p>0.18{cover+=1;}}}
   assert!(max>0.35&&max<0.95);assert!((300..2500).contains(&cover));
 }
 #[test]fn not_a_symmetric_gaussian_disc(){
   let a=alpha(-0.3,0.2);let b=alpha(0.3,-0.2);
   assert!((a-b).abs()>0.04);assert_eq!(a,alpha(-0.3,0.2));
 }
}
