//! Browser rendering profiles. Full quality remains available; the 60 FPS
//! profile changes only pixel cost/anti-aliasing, never show or music logic.
use bevy::anti_alias::fxaa::Fxaa;
use bevy::prelude::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, Default)]
pub struct Settings {
    pub fxaa: bool,
    pub msaa_off: bool,
    pub skip_blackhole: bool,
    pub freeze_particles: bool,
    pub skip_volumes: bool,
    pub skip_new_lighting: bool,
}

impl Settings {
    fn parse(value: &str) -> Self {
        let mut options = Self::default();
        for token in value.split(',') {
            match token {
                "fxaa" => {
                    options.fxaa = true;
                    options.msaa_off = true;
                }
                "aaoff" => options.msaa_off = true,
                "no-bh" => options.skip_blackhole = true,
                "freeze-bh" => options.freeze_particles = true,
                "no-vol" => options.skip_volumes = true,
                "no-cue-rig" => options.skip_new_lighting = true,
                _ => {}
            }
        }
        options
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_options() -> String {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalRenderFlags)]
        fn render_flags() -> String;
    }
    render_flags()
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_options() -> String {
    String::new()
}

pub fn settings() -> &'static Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    SETTINGS.get_or_init(|| Settings::parse(&browser_options()))
}

pub fn msaa() -> Msaa {
    if crate::qa_light() || settings().msaa_off {
        Msaa::Off
    } else {
        Msaa::Sample4
    }
}

pub fn attach_fxaa(mut commands: Commands, cameras: Query<Entity, Added<Camera3d>>) {
    if settings().fxaa {
        for entity in &cameras {
            commands.entity(entity).insert(Fxaa::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_preserve_quality() {
        let o = Settings::parse("");
        assert!(
            !o.fxaa && !o.msaa_off && !o.freeze_particles && !o.skip_blackhole && !o.skip_volumes
        );
    }
    #[test]
    fn independent_switches() {
        let o = Settings::parse("fxaa,freeze-bh,no-vol,unknown");
        assert!(o.fxaa && o.msaa_off && o.freeze_particles && o.skip_volumes && !o.skip_blackhole);
        assert!(!Settings::parse("aaoff").fxaa);
        assert!(Settings::parse("no-cue-rig").skip_new_lighting);
        assert!(!Settings::parse("no-vol").skip_new_lighting);
    }
}
