//! Browser diagnostics; gameplay always uses its native-resolution scene.
use bevy::prelude::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, Default)]
pub struct Settings {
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
    if crate::qa_light() {
        Msaa::Off
    } else {
        Msaa::Sample4
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_keep_all_effects() {
        let o = Settings::parse("fxaa,aaoff");
        assert!(!o.skip_blackhole && !o.freeze_particles && !o.skip_volumes && !o.skip_new_lighting);
    }
    #[test]
    fn diagnostic_switches_remain_independent() {
        let o = Settings::parse("freeze-bh,no-vol,unknown");
        assert!(o.freeze_particles && o.skip_volumes && !o.skip_blackhole && !o.skip_new_lighting);
    }
}
