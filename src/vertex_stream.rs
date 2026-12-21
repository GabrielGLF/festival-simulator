//! A/B candidate: reuse vertex/index allocations for fixed-topology additive
//! effects. No geometry, materials or animation are dropped. Opt-in only.
use bevy::prelude::*;

pub(crate) fn mesh_mut<'a>(
    meshes: &'a mut Assets<Mesh>,
    handle: &Handle<Mesh>,
) -> Option<&'a mut Mesh> {
    #[cfg(target_arch = "wasm32")]
    if wasm::mark_if_streamed(handle.id()) {
        return meshes.get_mut_untracked(handle.id());
    }
    meshes.get_mut(handle).map(|m| m.into_inner())
}

pub(crate) fn register(_handle: &Handle<Mesh>) {
    #[cfg(target_arch = "wasm32")]
    wasm::register(_handle.id());
}

pub struct VertexStreamPlugin;
impl Plugin for VertexStreamPlugin {
    fn build(&self, _app: &mut App) {
        #[cfg(target_arch = "wasm32")]
        wasm::setup(_app);
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use bevy::asset::AssetId;
    use bevy::prelude::*;
    use bevy::render::{
        mesh::{allocator::MeshAllocator, RenderMesh},
        render_asset::RenderAssets,
        renderer::RenderQueue,
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
    };
    use std::{cell::RefCell, collections::{HashMap, HashSet}};
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalReuseMeshBuffers)]
        fn enabled() -> bool;
    }
    #[derive(Default)]
    struct Streams {
        enabled: bool,
        registered: HashSet<AssetId<Mesh>>,
        dirty: HashSet<AssetId<Mesh>>,
    }
    thread_local! {
        // Interactive browser build is single-threaded; both worlds run on
        // this same thread. Native builds keep the engine's normal asset path.
        static STREAMS: RefCell<Streams> = RefCell::new(Streams::default());
    }

    pub(super) fn register(id: AssetId<Mesh>) {
        STREAMS.with_borrow_mut(|s| {
            if s.enabled { s.registered.insert(id); }
        });
    }
    pub(super) fn mark_if_streamed(id: AssetId<Mesh>) -> bool {
        STREAMS.with_borrow_mut(|s| {
            if s.enabled && s.registered.contains(&id) {
                s.dirty.insert(id);
                true
            } else {
                false
            }
        })
    }

    #[derive(Resource, Default)]
    struct Pending(HashMap<AssetId<Mesh>, (usize, Vec<u8>)>);

    pub(super) fn setup(app: &mut App) {
        if !enabled() { return; }
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return; };
        STREAMS.with_borrow_mut(|s| s.enabled = true);
        render.init_resource::<Pending>()
            .add_systems(ExtractSchedule, extract_vertices)
            .add_systems(
                Render,
                upload_vertices
                    .after(RenderSystems::PrepareAssets)
                    .before(RenderSystems::Render),
            );
    }

    fn extract_vertices(meshes: Extract<Res<Assets<Mesh>>>, mut pending: ResMut<Pending>) {
        STREAMS.with_borrow_mut(|s| {
            for id in s.dirty.drain() {
                if let Some(mesh) = meshes.get(id) {
                    pending.0.insert(id, (mesh.count_vertices(), mesh.create_packed_vertex_buffer_data()));
                } else {
                    pending.0.remove(&id);
                }
            }
        });
        // Normally empty until a stream is uploaded. Recover safely if a
        // mesh was removed while the render device was being restarted.
        pending.0.retain(|id, _| meshes.get(*id).is_some());
    }

    fn upload_vertices(
        mut pending: ResMut<Pending>,
        allocator: Res<MeshAllocator>,
        meshes: Res<RenderAssets<RenderMesh>>,
        queue: Res<RenderQueue>,
    ) {
        pending.0.retain(|id, (count, bytes)| {
            let (Some(mesh), Some(slice)) = (meshes.get(*id), allocator.mesh_vertex_slice(id)) else {
                // Initial allocation still pending.
                return true;
            };
            let stride = mesh.layout.0.layout().array_stride;
            let offset = slice.range.start as u64 * stride;
            let length = bytes.len() as u64;
            if mesh.vertex_count as usize != *count
                || length != *count as u64 * stride
                || length > slice.range.len() as u64 * stride
                || offset + length > slice.buffer.size()
                || length % 4 != 0
                || offset % 4 != 0
            {
                error!("Fixed-vertex stream layout changed unexpectedly: {:?}", id);
                return false;
            }
            if length != 0 {
                queue.write_buffer(slice.buffer, offset, bytes);
            }
            false
        });
    }
}
