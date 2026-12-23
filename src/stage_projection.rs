//! Bevy glue for the physical four-wing projection. Reuses the former
//! static wing image; no added mesh, material, light or render pass.
#[path = "projection_mapping.rs"]
mod model;
pub(crate) use model::{wing_gain, wing_micro, MAPPED_WING_KIND, micro_bank_kind};

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Resource)]
pub(crate) struct StageProjection {
    image: Handle<Image>,
    model: model::Frame,
    text_guard: model::TextGuard,
}

impl StageProjection {
    pub fn new(images: &mut Assets<Image>) -> Self {
        let model = model::Frame::default();
        let mut image = Image::new(
            Extent3d { width: model::WIDTH as u32, height: model::HEIGHT as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            model.pixels().to_vec(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = bevy::image::ImageSampler::linear();
        Self { image: images.add(image), model, text_guard: model::TextGuard::default() }
    }
    pub fn texture(&self) -> Handle<Image> { self.image.clone() }

    /// Only called from the existing screen output commit, after its grid
    /// has changed. paint() suppresses unchanged quantized atlas uploads.
    pub fn refresh(&mut self, grid: &[[f32; 3]], gift: bool, typography: bool, dissolving: bool, images: &mut Assets<Image>) {
        let border_only = self.text_guard.update(typography, dissolving, gift);
        if !self.model.paint(grid, gift, border_only) { return; }
        if let Some(mut image) = images.get_mut(&self.image) {
            if let Some(pixels) = image.data.as_mut() {
                pixels.copy_from_slice(self.model.pixels());
            }
        }
    }

    #[inline]
    pub fn trim(&self, order: f32, rgb: [f32; 3]) -> [f32; 3] {
        self.model.trim(order, rgb)
    }
}

pub(crate) fn wing_transform(order: f32) -> Affine2 {
    let (scale, offset) = model::wing_uv(order);
    let mut uv = Affine2::from_scale(Vec2::new(scale[0], scale[1]));
    uv.translation = Vec2::new(offset[0], offset[1]);
    uv
}
