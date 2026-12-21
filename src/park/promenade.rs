//! Lit-looking asphalt baked into the park's entry slabs, not a light pass.
use super::{put, Batch};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

fn asphalt() -> Image {
    const W:u32=256;
    const H:u32=384;
    let mut data=Vec::with_capacity((W*H*4) as usize);
    for y in 0..H {
        for x in 0..W {
            let u=x as f32/W as f32;
            let v=y as f32/H as f32;
            let dx=(u-0.5).abs()*2.0;
            let edge=((1.0-dx)*13.0).clamp(0.0,1.0)
                * (v*22.0).clamp(0.0,1.0) * ((1.0-v)*22.0).clamp(0.0,1.0);
            let slab=(x.wrapping_add((y/30%2)*41)%82<2 || y%30<2) as u32 as f32;
            let grain=((x.wrapping_mul(0x7fb5_d329) ^ y.wrapping_mul(0x81da_b2e1))
                .rotate_left(5) & 255) as f32/255.0;
            let lamp=(v*5.0).fract()-0.5;
            let warm=0.095 / (1.0+20.0*lamp*lamp+90.0*(dx-0.80).powi(2));
            let cool=0.076*(1.0-dx*dx)*(0.36+0.64*(1.0-v));
            let dash=if (0.83..0.847).contains(&dx) && (v*26.0).fract()<0.62 {0.17} else {0.0};
            let base=(0.09+grain*0.038-slab*0.045)*edge;
            let px=[
                base+edge*(warm*1.6+cool*0.48+dash*1.1),
                base*1.06+edge*(warm*0.95+cool*0.85+dash*0.90),
                base*1.18+edge*(warm*0.50+cool+dash*0.58),
            ];
            data.extend_from_slice(&[ (px[0]*255.0) as u8,(px[1]*255.0) as u8,(px[2]*255.0) as u8,255 ]);
        }
    }
    Image::new(
        Extent3d{width:W,height:H,depth_or_array_layers:1},
        TextureDimension::D2,data,TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default())
}

pub(super) fn spawn(batch: &mut Batch, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) {
    let mat=materials.add(StandardMaterial {
        base_color_texture: Some(images.add(asphalt())),
        unlit: true,
        ..default()
    });
    let quad=meshes.add(Rectangle::new(1.0,1.0));
    let flat=Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    for (center, size, yaw) in [
        (Vec3::new(79.5,0.066,-39.4), Vec2::new(16.4,23.0), -0.32),
        (Vec3::new(-54.0,0.065,46.5), Vec2::new(13.0,19.0), 0.02),
        (Vec3::new(-95.0,0.062,-69.0), Vec2::new(23.0,22.0), 0.08),
    ] {
        put(batch,&quad,&mat,center,Vec3::new(size.x,size.y,1.0),Quat::from_rotation_y(yaw)*flat);
    }
}
