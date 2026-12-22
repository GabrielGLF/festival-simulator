//! Lit-looking asphalt baked into the park's entry slabs, not a light pass.
use super::{put, Batch};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[path = "../promenade_surface.rs"]
mod promenade_surface;
fn asphalt() -> Image {
    let (w,h)=(promenade_surface::W,promenade_surface::H);
    let mut data=Vec::with_capacity((w*h*4) as usize);
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&promenade_surface::pixel(x,y));
        }
    }
    Image::new(
        Extent3d{width:w,height:h,depth_or_array_layers:1},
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
