//! Opt-in A/B test. Changes to color, emissive and UV transform can use the
//! existing StandardMaterial uniform. No flags, textures or layouts change.
use bevy::prelude::*;

pub fn animated_uniform_mut<'a>(
    materials: &'a mut Assets<StandardMaterial>, handle: &Handle<StandardMaterial>,
) -> Option<&'a mut StandardMaterial> {
    #[cfg(all(target_arch = "wasm32", feature = "fast_material_data"))]
    if browser::dirty(handle.id()) {
        return materials.get_mut_untracked(handle.id());
    }
    materials.get_mut(handle).map(|m| m.into_inner())
}

// Experimental extension for other writers, separately gated for A/B.
pub fn animated_uniform_extra_mut<'a>(
    materials: &'a mut Assets<StandardMaterial>, handle: &Handle<StandardMaterial>,
) -> Option<&'a mut StandardMaterial> {
    #[cfg(all(target_arch = "wasm32", feature = "fast_material_data"))]
    if browser::extra_enabled() {
        return animated_uniform_mut(materials, handle);
    }
    materials.get_mut(handle).map(|m| m.into_inner())
}

pub struct MaterialStreamPlugin;
impl Plugin for MaterialStreamPlugin {
    fn build(&self, _app: &mut App) {
        #[cfg(all(target_arch = "wasm32", feature = "fast_material_data"))]
        browser::setup(_app);
    }
}

#[cfg(all(target_arch = "wasm32", feature = "fast_material_data"))]
mod browser {
    use bevy::{asset::AssetId, pbr::StandardMaterialUniform, prelude::*};
    use bevy::render::{
        material_bind_groups::{
            write_material_bind_group_buffers, MaterialBindGroupAllocator,
            MaterialBindGroupAllocators, RenderMaterialBindings,
        },
        render_asset::RenderAssets,
        render_resource::{encase::UniformBuffer, AsBindGroupShaderType},
        texture::GpuImage,
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
    };
    use std::{any::TypeId, cell::RefCell, collections::{HashMap, HashSet}};
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalStreamMaterials)]
        fn enabled() -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = __festivalExtraMaterialStreams)]
        fn extra_requested() -> bool;
    }

    #[derive(Default)]
    struct State {
        supported: bool,
        dirty: HashSet<AssetId<StandardMaterial>>,
    }
    thread_local! { static STATE: RefCell<State> = RefCell::new(State::default()); }

    pub(super) fn extra_enabled() -> bool {
        static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *CACHE.get_or_init(extra_requested)
    }

    pub(super) fn dirty(handle: AssetId<StandardMaterial>) -> bool {
        STATE.with_borrow_mut(|s| {
            if s.supported { s.dirty.insert(handle); }
            s.supported
        })
    }

    fn reset() {
        STATE.with_borrow_mut(|state| state.supported = false);
    }

    #[derive(Resource, Default)]
    struct Pending(HashMap<AssetId<StandardMaterial>, StandardMaterial>);

    pub(super) fn setup(app: &mut App) {
        if !enabled() { return; }
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return; };
        render.init_resource::<Pending>()
            .add_systems(RenderStartup, reset)
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, upload.after(RenderSystems::PrepareAssets)
                .before(write_material_bind_group_buffers));
    }

    fn extract(
        materials: Extract<Res<Assets<StandardMaterial>>>, mut pending: ResMut<Pending>,
    ) {
        STATE.with_borrow_mut(|state| {
            for id in state.dirty.drain() {
                if let Some(m) = materials.get(id) { pending.0.insert(id, m.clone()); }
            }
        });
        pending.0.retain(|id, _| materials.get(*id).is_some());
    }

    fn upload(
        mut pending: ResMut<Pending>,
        bindings: Res<RenderMaterialBindings>,
        mut allocators: ResMut<MaterialBindGroupAllocators>,
        images: Res<RenderAssets<GpuImage>>,
        mut scratch: Local<Option<UniformBuffer<Vec<u8>>>>,
    ) {
        let Some(allocator) = allocators.get_mut(&TypeId::of::<StandardMaterial>()) else {
            return;
        };
        let supported = matches!(allocator, MaterialBindGroupAllocator::NonBindless(_));
        STATE.with_borrow_mut(|s| s.supported = supported);
        if !supported { return; }
        let scratch = scratch.get_or_insert_with(|| UniformBuffer::new(Vec::new()));
        pending.0.retain(|id, material| {
            let Some(binding) = bindings.get(&id.untyped()) else { return true; };
            let uniform = <StandardMaterial as AsBindGroupShaderType<StandardMaterialUniform>>::as_bind_group_shader_type(&*material, &images);
            if scratch.write(&uniform).is_err() {
                error!("Could not serialize an animated StandardMaterial uniform.");
                return false;
            }
            !allocator.queue_existing_uniform_data(*binding, 0, scratch.as_ref())
        });
    }
}
