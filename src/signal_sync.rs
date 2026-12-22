//! Shared story frame, live timing, and QA introspection for the LED and rig.
use crate::music::Music;
use crate::signal_story::{Chapter, Input, Story};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct Director {
    pub story: Story,
    connected: bool,
    was_drop: bool,
}

pub(crate) fn advance(time: Res<Time>, music: Res<Music>, mut director: ResMut<Director>) {
    let now = time.elapsed_secs();
    let hot = music.micro_hits(now).max_by(|a,b| a.pulse().total_cmp(&b.pulse()));
    // Per-packet audio evidence drives accents, not the structural clock.
    let spark = hot.map_or(0.0, |h| h.pulse());
    let direction = hot.map_or(1.0, |h| if h.slot() % 2 == 0 { -1.0 } else { 1.0 });
    let changed_source = music.connected != director.connected;
    director.connected = music.connected;
    // A direct snapshot target is advisory. The existing rig scheduler can
    // lock a prediction; the story does not carry that lock after cancellation.
    let approach = music.beats_to_drop.filter(|n| n.is_finite())
        .filter(|n| (0.0..=9.0).contains(n))
        .map_or(0.0, |n| 1.0 - n / 9.0);

    let state = music.musical_state.as_str();
    let drop_active = music.drop || state == "DROP";
    let demo_edge = drop_active && !director.was_drop && !changed_source;
    director.was_drop = drop_active;
    let frame = director.story.step(Input {
        dt: time.delta_secs(),
        beat: music.beat_total,
        playing: music.playing,
        blackout: music.silence || music.silence_stage >= 2,
        breath: music.silence_stage == 1,
        reset: music.resuming_view || changed_source || music.signal_reset,
        buildup: state == "BUILDUP",
        breakdown: matches!(state, "BREAKDOWN" | "LOW_ENERGY"),
        drop_active,
        confirmed: if music.connected {
            music.signal_drop
        } else {
            // The internal demo has a real local timeline; fixed QA states
            // never masquerade as a drop inside the live acceptance path.
            demo_edge
        },
        approach, spark, direction,
        energy: (music.festival_energy * 0.01).clamp(0.0, 1.0),
        kick: music.instruments.kick.max(music.pulse()*0.46).clamp(0.0, 1.0),
        voice: music.instruments.vocal.clamp(0.0, 1.0),
    });
    debug_assert!(frame.aperture.is_finite());
}

pub(crate) fn report(director: &Director, gift: bool) {
    let f = director.story.frame;
    report_inner(f.chapter.label(), f.serial, f.aperture, f.lock, f.release, gift);
}

#[cfg(target_arch = "wasm32")]
fn report_inner(chapter: &str, serial: u32, aperture: f32, lock: f32, release: f32, gift: bool) {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalTestSignal)]
        fn test_signal(chapter: &str, serial: u32, aperture: f32, lock: f32, release: f32, gift: bool);
    }
    test_signal(chapter, serial, aperture, lock, release, gift);
}

#[cfg(not(target_arch = "wasm32"))]
fn report_inner(_: &str, _: u32, _: f32, _: f32, _: f32, _: bool) {}

pub(crate) fn protects_screen(director: &Director) -> bool {
    director.story.frame.chapter == Chapter::Reveal
}
