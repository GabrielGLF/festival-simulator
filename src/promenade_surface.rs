//! One startup-only atlas for the existing three festival walkways.
//! Unlit surface with painted/inlaid wayfinding and baked pools of light.
pub(super) const W:u32=256;
pub(super) const H:u32=384;
fn smooth(t:f32)->f32{let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
fn hash(x:u32,y:u32)->f32 {
    let mut v=x.wrapping_mul(0x7fb5_d329)^y.wrapping_mul(0x81da_b2e1);
    v^=v>>16;v=v.wrapping_mul(0x7feb352d);v^=v>>15;
    (v&255)as f32/255.0
}
fn mix(a:[f32;3],b:[f32;3],t:f32)->[f32;3]{
    std::array::from_fn(|i|a[i]+(b[i]-a[i])*t)
}
fn stroke(d:f32,w:f32)->f32{1.-smooth((d.abs()-w+0.4)/1.0)}
pub(super) fn pixel(x:u32,y:u32)->[u8;4] {
    let u=(x as f32+0.5)/W as f32;
    let v=(y as f32+0.5)/H as f32;
    let dx=(u-0.5).abs()*2.;
    // Match the very dark terrain at the rectangular perimeter.
    let edge=smooth((1.-dx)*15.)*smooth(v*24.)*smooth((1.-v)*24.);
    // Long staggered stone panels: bevel, irregular variation and fine grain.
    let row=y/32;
    let tile_x=x.wrapping_add((row%2)*32);
    let joint_x=tile_x%64;
    let joint_y=y%32;
    let seam=joint_x<1||joint_y<1;
    let bevel=joint_x==1||joint_y==1;
    let grain=hash(x,y)*0.027+hash(x/3,y/3)*0.013;
    let base=0.090+hash(tile_x/64,row)*0.030+grain
        -if seam{0.040}else{0.0}+if bevel{0.022}else{0.0};
    // Amber low-level fixtures on both margins, cast into the footpath.
    // Small luminous cores are set into a darker continuous channel.
    let d=(v*6.0).fract()-0.5;
    let pool=0.14/(1.+35.*d*d+64.*(dx-0.75).powi(2));
    let cool_fill=0.040*(1.-dx*dx)*(0.62+0.38*(1.-v));
    let mut rgb=[base+pool*1.35+cool_fill*0.44,base*1.06+pool*0.87+cool_fill*0.80,base*1.15+pool*0.39+cool_fill];
    let channel=stroke((dx-0.86)*W as f32*0.5,2.4);
    rgb=mix(rgb,[0.065,0.083,0.093],channel*0.82);
    let core=stroke((dx-0.86)*W as f32*0.5,1.1)
        * (1.-smooth((d.abs()-0.027)/0.020));
    rgb=mix(rgb,[0.68,0.47,0.25],core*0.88);
    // Recessed mint path strips, segmented instead of a continuous tube.
    let strip=stroke((dx-0.78)*W as f32*0.5,0.55)
        * (1.-smooth(((v*24.).fract()-0.42).abs()*3.1-0.75));
    rgb=mix(rgb,[0.36,0.55,0.59],strip*0.54);
    // A quiet space-themed navigation emblem, flush in the existing stone.
    // Two orbits, cross-axis markers and a central point (no text/brand).
    let cx=x as f32-(W as f32-1.)*0.5;
    let cy=y as f32-(H as f32-1.)*0.5;
    let r=(cx*cx+cy*cy).sqrt();
    let ring=stroke(r-24.,1.35)*0.72;
    // Pixel-scale outline for the elliptical orbit.
    let orbit_radius=((cx*0.77+cy*0.64).powi(2)+( (-cx*0.64+cy*0.77)*2.22).powi(2)).sqrt();
    let orbit=stroke(orbit_radius-30.,1.05)*0.72;
    let dot=(1.-smooth((r-2.1)/1.5))*0.8;
    let emblem=ring.max(orbit).max(dot);
    rgb=mix(rgb,[0.42,0.58,0.62],emblem);
    // Mirrored chevrons subtly mark both ends of the promenade.
    let end_y=if y<H/2{y as f32-79.0}else{(H-1-y) as f32-79.0};
    let arrow=stroke(end_y-(cx.abs()*0.53-6.),1.15)
        *(1.-smooth((cx.abs()-9.0)/2.0));
    rgb=mix(rgb,[0.31,0.46,0.49],arrow*0.76);
    rgb=mix([0.006,0.008,0.012],rgb,edge);
    [(rgb[0].clamp(0.,1.)*255.).round()as u8,
     (rgb[1].clamp(0.,1.)*255.).round()as u8,
     (rgb[2].clamp(0.,1.)*255.).round()as u8,255]
}
#[cfg(test)]
mod tests {
 use super::*;
 fn luminance(p:[u8;4])->u32{p[0]as u32*21+p[1]as u32*72+p[2]as u32*7}
 #[test]fn unchanged_atlas_budget_and_opaque_pixels(){
   assert_eq!((W,H),(256,384));
   for y in 0..H { for x in 0..W {let p=pixel(x,y);assert_eq!(p[3],255);assert!(p[..3].iter().all(|v|*v<200));}}
 }
 #[test]fn dark_outer_edge_blends_into_terrain(){
   for y in 0..H {assert!(luminance(pixel(0,y))<1000);assert!(luminance(pixel(W-1,y))<1000);}
 }
 #[test]fn lamps_and_path_markers_are_readable_but_not_white(){
   let lamp=pixel(238,32);let asphalt=pixel(160,32);
   assert!(luminance(lamp)>luminance(asphalt)*2, "{lamp:?} {asphalt:?}");
   assert!(lamp[0]>lamp[2]);let emblem=pixel(151,191);
   assert!(luminance(emblem)>luminance(pixel(172,191))*3/2);
 }
 #[test]fn deterministic_texture(){assert_eq!(pixel(102,80),pixel(102,80));}
}
