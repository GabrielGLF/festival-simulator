//! Opt-in timing markers for an isolated browser capture (?traceRender=1).
//! No probe systems are installed for real gameplay.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use bevy::core_pipeline::{
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        Core3d, Core3dSystems,
    };
    use bevy::prelude::*;
    use bevy::render::{
        renderer::{RenderGraph, RenderGraphSystems},
        Render, RenderApp, RenderSystems,
    };
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalTraceRender)]
        fn enabled() -> bool;
        #[wasm_bindgen(js_namespace = window, js_name = __festivalRenderMark)]
        fn mark(phase: u32);
    }

    macro_rules! marker {
        ($($name:ident, $id:expr);+ $(;)?) => {$(fn $name() { mark($id); })+};
    }
    marker! {
        frame_begin, 0;
        app_done, 1;
        render_begin, 2;
        assets_done, 3;
        views_done, 4;
        queue_done, 5;
        prepare_done, 6;
        graph_begin, 7;
        prepass_begin, 8;
        opaque_begin, 9;
        opaque_done, 10;
        transparent_done, 11;
        core_done, 12;
        graph_submit, 13;
        graph_end, 14;
        render_done, 15;
        cleanup_done, 16;
    }

    pub(super) fn setup(app: &mut App) {
        if !enabled() || app.get_sub_app(RenderApp).is_none() {
            return;
        }
        app.add_systems(First, frame_begin).add_systems(Last, app_done);
        app.sub_app_mut(RenderApp)
            .add_systems(
                Render,
                (
                    render_begin.before(RenderSystems::ExtractCommands),
                    assets_done
                        .after(RenderSystems::PrepareAssets)
                        .before(RenderSystems::PrepareMeshes),
                    views_done
                        .after(RenderSystems::PrepareViews)
                        .before(RenderSystems::Queue),
                    queue_done
                        .after(RenderSystems::PhaseSort)
                        .before(RenderSystems::Prepare),
                    prepare_done
                        .after(RenderSystems::Prepare)
                        .before(RenderSystems::Render),
                    render_done
                        .after(RenderSystems::Render)
                        .before(RenderSystems::Cleanup),
                    cleanup_done.after(RenderSystems::PostCleanup),
                ),
            )
            .add_systems(
                RenderGraph,
                (
                    graph_begin.before(RenderGraphSystems::Begin),
                    graph_submit
                        .after(RenderGraphSystems::Render)
                        .before(RenderGraphSystems::Submit),
                    graph_end.after(RenderGraphSystems::Finish),
                ),
            )
            .add_systems(
                Core3d,
                (
                    prepass_begin.before(Core3dSystems::Prepass),
                    opaque_begin
                        .after(Core3dSystems::Prepass)
                        .before(main_opaque_pass_3d),
                    opaque_done
                        .after(main_opaque_pass_3d)
                        .before(main_transparent_pass_3d),
                    transparent_done
                        .after(main_transparent_pass_3d)
                        .before(Core3dSystems::EarlyPostProcess),
                    core_done.after(Core3dSystems::PostProcess),
                ),
            );
    }
}

pub struct RenderProbePlugin;
impl bevy::prelude::Plugin for RenderProbePlugin {
    fn build(&self, _app: &mut bevy::prelude::App) {
        #[cfg(target_arch = "wasm32")]
        wasm::setup(_app);
    }
}
