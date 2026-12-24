#[path = "color_editor.rs"]
mod color_editor;
#[path = "led_chase_phase.rs"]
mod led_chase_phase;
#[path = "architectural_accents.rs"]
mod architectural_accents;
#[path = "sky_light_balance.rs"]
mod sky_light_balance;
#[path = "camera_sky.rs"]
mod camera_sky;
#[path = "camera_editor.rs"]
mod camera_editor;
#[path = "camera_panorama.rs"]
mod camera_panorama;
#[path = "camera_clock.rs"]
mod camera_clock;
#[path = "camera_flare.rs"]
mod camera_flare;
#[path = "beam_sweep_clock.rs"]
mod beam_sweep_clock;
#[path = "beam_spectral.rs"]
mod beam_spectral;
#[path = "beam_dialogue.rs"]
mod beam_dialogue;
#[path = "firework_canvas.rs"]
mod firework_canvas;
#[path = "fireworks_render.rs"]
mod fireworks_render;
#[path = "show_director.rs"]
mod show_director;
use show_director::{CueFrame, Director, Rhythm, Sample};
#[path = "light_batch.rs"]
mod light_batch;
#[path = "laser_towers.rs"]
mod laser_towers;
#[path = "fpv_path.rs"]
mod fpv_path;
use crate::drones::DroneShow;
use crate::music::{CueKind, Music};
use crate::{BeamPivot, BlinderMat, LedPulseMat, WashLight};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{primitives::Aabb, visibility::NoAutoAabb};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::PI;
struct Preset {
    name: &'static str,
    palette: [[f32; 3]; 8],
    chase_subdiv: f32,
    laser_k: f32,
    strobe_k: f32,
    beam_rate: f32,
}
const PRESETS: [Preset; 4] = [
    Preset {
        name: "Big Room",
        palette: [
            [1.0, 0.055, 0.075],
            [1.0, 0.38, 0.045],
            [1.0, 0.08, 0.55],
            [0.55, 0.15, 1.0],
            [0.08, 0.30, 1.0],
            [0.05, 0.78, 1.0],
            [0.10, 0.95, 0.35],
            [1.0, 0.72, 0.10],
        ],
        chase_subdiv: 2.0,
        laser_k: 1.0,
        strobe_k: 1.0,
        beam_rate: 1.0,
    },
    Preset {
        name: "Tech House",
        palette: [
            [1.0, 0.48, 0.12],
            [0.05, 0.85, 0.70],
            [0.62, 0.25, 0.95],
            [0.98, 0.85, 0.30],
            [1.0, 0.15, 0.45],
            [0.55, 0.95, 0.20],
            [0.10, 0.70, 1.0],
            [1.0, 0.25, 0.10],
        ],
        chase_subdiv: 1.0,
        laser_k: 0.45,
        strobe_k: 0.5,
        beam_rate: 0.7,
    },
    Preset {
        name: "Trance",
        palette: [
            [0.10, 0.45, 1.0],
            [0.10, 0.90, 1.0],
            [0.62, 0.30, 1.0],
            [0.92, 0.96, 1.0],
            [1.0, 0.20, 0.75],
            [0.10, 0.95, 0.75],
            [0.45, 0.20, 1.0],
            [0.65, 0.90, 1.0],
        ],
        chase_subdiv: 4.0,
        laser_k: 1.25,
        strobe_k: 0.7,
        beam_rate: 1.2,
    },
    Preset {
        name: "Techno",
        palette: [
            [1.0, 0.10, 0.16],
            [0.95, 0.95, 0.98],
            [0.10, 0.22, 0.85],
            [0.85, 0.30, 0.05],
            [0.65, 1.0, 0.10],
            [1.0, 0.10, 0.65],
            [0.05, 0.85, 0.95],
            [1.0, 0.65, 0.05],
        ],
        chase_subdiv: 2.0,
        laser_k: 0.8,
        strobe_k: 1.3,
        beam_rate: 0.85,
    },
];
#[derive(Clone, Copy, PartialEq)]
enum Show {
    Idle,
    Low,
    Groove,
    Buildup,
    Breakdown,
    High,
    Drop,
}
#[derive(Resource)]
struct LightShow {
    preset: usize,
    palette: [[f32; 3]; 8],
    color_editor:color_editor::Editor,
    character:crate::show_character::Editor,
    character_qa:Option<crate::show_character::Style>,
    character_manual:bool,
    smooth_energy: f32,
    direction: CueFrame,
    strobe_until_beat: f32,
    strobe_cooldown_until: f32,
    fx_cooldown_until: f32,
    firework_cooldown_until: f32,
    co2_until_beat: f32,
    co2_cooldown_until_beat: f32,
    flame_until_beat: f32,
    flame_cooldown_until_beat: f32,
    blackout: f32,
    pre_drop: f32,
    master: f32,
    impact: f32,
    impact_beat: f32,
    silence_k: f32,
    locked_drop_beat: Option<f32>,
    snare_env: f32,
    chase_offset: f32,
    pending_confetti: bool,
    pending_fireworks: bool,
    rng: u64,
    cam_auto: bool,
    cam_shot: usize,
    cam_history: camera_editor::History,
    cam_clock: camera_clock::Clock,
    cam_from_pos: Vec3,
    cam_from_look: Vec3,
    cam_trans: f32,
    cam_trans_dur_beats: f32,
    cam_capture_from: bool,
    cam_since_beat: f32,
    cam_plan_dur_beats: f32,
    cam_fpv_age: f32,
    cam_last_fpv_beat: f32,
    cam_prev_beat: f32,
    cam_last_state: Show,
    cam_hold_until_beat: f32,
    cam_pending: Option<(usize, f32, f32, f32)>,
    cam_track_artist: String,
    cam_track_title: String,
    cam_track_until_beat: f32,
    cam_drones_was_active: bool,
    cam_sky_editor: camera_sky::Editor,
    cam_drop_count: u32,
    cam_crane_target_beat: f32,
    cam_silence_planned: bool,
    cam_frozen_pose: Option<(Vec3, Vec3)>,
    cam_pos: Vec3,
    cam_fwd: Vec3,
    hud_extra_key: (usize, &'static str, usize, crate::show_character::Style),
}
impl Default for LightShow {
    fn default() -> Self {
        let qa_cam = crate::qa_value("cam")
            .and_then(|v| v.parse::<usize>().ok())
            .or_else(|| crate::eclipse::active().then_some(crate::eclipse::HERO));
        let qa_preset = crate::qa_value("preset")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(3);
        Self {
            preset: qa_preset,
            palette: PRESETS[qa_preset].palette,
            color_editor:color_editor::Editor::default(),
            character:crate::show_character::Editor::default(),
            character_qa:crate::qa_value("character").as_deref().and_then(crate::show_character::Style::parse_qa),
            character_manual:crate::qa_value("preset").is_some(),
            smooth_energy: 0.0,
            direction: CueFrame::default(),
            strobe_until_beat: -100.0,
            strobe_cooldown_until: 0.0,
            fx_cooldown_until: 0.0,
            firework_cooldown_until: 0.0,
            co2_until_beat: -100.0,
            co2_cooldown_until_beat: -100.0,
            flame_until_beat: -100.0,
            flame_cooldown_until_beat: -100.0,
            blackout: 0.0,
            pre_drop: 0.0,
            master: 1.0,
            impact: 0.0,
            impact_beat: -100.0,
            silence_k: 1.0,
            locked_drop_beat: None,
            snare_env: 0.0,
            chase_offset: 0.0,
            pending_confetti: false,
            pending_fireworks: false,
            rng: 0x1EAF_2026_1214,
            cam_auto: qa_cam.is_none(),
            cam_shot: qa_cam.unwrap_or(0).min(SHOTS.len() - 1),
            cam_history: camera_editor::History::new(qa_cam.unwrap_or(0).min(SHOTS.len() - 1)),
            cam_clock: camera_clock::Clock::default(),
            cam_from_pos: SHOTS[0].from_pos,
            cam_from_look: SHOTS[0].from_look,
            cam_trans: 1.0,
            cam_trans_dur_beats: 0.0,
            cam_capture_from: false,
            cam_since_beat: 0.0,
            cam_plan_dur_beats: 16.0,
            cam_fpv_age: 0.0,
            cam_last_fpv_beat: -1000.0,
            cam_prev_beat: 0.0,
            cam_last_state: Show::Idle,
            cam_hold_until_beat: -1000.0,
            cam_pending: None,
            cam_track_artist: String::new(),
            cam_track_title: String::new(),
            cam_track_until_beat: -1000.0,
            cam_drones_was_active: false,
            cam_sky_editor: camera_sky::Editor::default(),
            cam_drop_count: 0,
            cam_crane_target_beat: -1000.0,
            cam_silence_planned: false,
            cam_frozen_pose: None,
            cam_pos: SHOTS[0].from_pos,
            cam_fwd: Vec3::NEG_Z,
            hud_extra_key: (usize::MAX, "", usize::MAX, crate::show_character::Style::Neutral),
        }
    }
}
impl LightShow {
    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.rand() * (b - a)
    }
}
fn show_state(music: &Music, show: &LightShow) -> Show {
    if !music.playing {
        return Show::Idle;
    }
    if music.musical_state == "DROP" || music.drop || show.direction.drop_active {
        return Show::Drop;
    }
    if show.direction.holding { return Show::Breakdown; }
    match music.musical_state.as_str() {
        "BUILDUP" => Show::Buildup,
        "BREAKDOWN" => Show::Breakdown,
        "HIGH_ENERGY" => Show::High,
        "LOW_ENERGY" | "INTRO" => Show::Low,
        "IDLE" | "OUTRO" => Show::Idle,
        _ => {
            if music.festival_energy > 78.0 {
                Show::High
            } else if music.festival_energy < 32.0 {
                Show::Low
            } else {
                Show::Groove
            }
        }
    }
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn emissive(c: [f32; 3], k: f32) -> LinearRgba {
    let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
    LinearRgba::new(lin.red * k, lin.green * k, lin.blue * k, 1.0)
}
fn saturate(c: [f32; 3], amt: f32) -> [f32; 3] {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    [
        (l + (c[0] - l) * amt).clamp(0.0, 1.0),
        (l + (c[1] - l) * amt).clamp(0.0, 1.0),
        (l + (c[2] - l) * amt).clamp(0.0, 1.0),
    ]
}
fn deep_field(c: [f32; 3]) -> [f32; 3] {
    let s = saturate(c, 2.2);
    [s[0].powf(1.35), s[1].powf(1.35), s[2].powf(1.35)]
}
fn field_colors(show: &LightShow, music: &Music, st: Show) -> ([f32; 3], [f32; 3]) {
    // One editorial raw palette is shared by every fixture. The DJ
    // filter still tints immediately, not through the dissolve.
    let (f,a)=show.color_editor.current().unwrap_or_else(||field_colors_target(show,music,st));
    (music.hand.tint(f,1.0),music.hand.tint(a,0.6))
}
fn field_colors_target(show:&LightShow,music:&Music,st:Show)->color_editor::Pair {
    let period_beats = match st {
        Show::Drop | Show::High | Show::Groove | Show::Buildup => 16.0,
        Show::Idle | Show::Low | Show::Breakdown => 32.0,
    };
    let pos = show.direction.editorial_beat.rem_euclid(period_beats);
    let (f0, a0) = field_colors_seq(show, music, st, 0);
    let (f, a) = if music.playing && pos > period_beats - 0.5 {
        let (f1, a1) = field_colors_seq(show, music, st, 1);
        let x = (pos - (period_beats - 0.5)) / 0.5;
        let k = x * x * (3.0 - 2.0 * x);
        (mix(f0, f1, k), mix(a0, a1, k))
    } else {
        (f0, a0)
    };
    (f,a)
}
fn field_colors_seq(show: &LightShow, music: &Music, st: Show, ahead: i64) -> ([f32; 3], [f32; 3]) {
    if crate::eclipse::active() {
        return crate::eclipse::colors(music);
    }
    let bar = (show.direction.editorial_beat / 4.0).floor() as i64;
    let seq = ahead
        + match st {
            Show::Drop | Show::High | Show::Groove | Show::Buildup => bar / 4,
            Show::Idle | Show::Low | Show::Breakdown => bar / 8,
        };
    let fi = seq.rem_euclid(8) as usize;
    let pair=(
        deep_field(show.palette[fi]),
        deep_field(show.palette[(fi + 3) % 8]),
    );
    // Tint each authored chapter before its existing half-beat dissolve,
    // retaining both that transition and immediate DJ filter response.
    if show.character_manual {pair}else{show.character.palette(pair,seq)}
}
fn rotating_gate(slot: f32, mt: f32, period_beats: f32, density: f32) -> f32 {
    if density <= 0.0 {
        return 0.0;
    }
    if density >= 1.0 {
        return 1.0;
    }
    let x = (mt / period_beats + slot).rem_euclid(1.0);
    let tri = 1.0 - (2.0 * x - 1.0).abs();
    smooth01(1.0 - density - 0.09, 1.0 - density + 0.09, tri)
}
fn soft_k(k: f32) -> f32 {
    2.2 * (k / 2.2).tanh()
}
fn lerp_emissive(cur: LinearRgba, target: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::new(
        cur.red + (target.red - cur.red) * t,
        cur.green + (target.green - cur.green) * t,
        cur.blue + (target.blue - cur.blue) * t,
        1.0,
    )
}
fn kick_env(music: &Music) -> f32 {
    if music.playing {
        (-music.beat_phase * 5.5).exp()
    } else {
        0.0
    }
}
const BEAM_GEOM: [(f32, f32); 3] = [(1.85, 40.0), (1.65, 44.0), (1.45, 34.0)];
const BEAM_LAYER_ALPHA: [f32; 3] = [0.022, 0.050, 0.105];
const BEAM_LAYER_RADIUS: [f32; 3] = [1.0, 0.62, 0.30];
const BEAM_LAYER_HDR: [f32; 3] = [0.42, 0.85, 1.45];
const SPOT_ALPHA: f32 = 0.09;
const STREAK_ALPHA: f32 = 0.045;
const LASER_COUNT: usize = 30;
const LASER_POSITIONS: [Vec3; LASER_COUNT] = [
    Vec3::new(-34.0, 30.1, -28.2),
    Vec3::new(-30.0, 30.1, -28.2),
    Vec3::new(-26.0, 30.1, -28.2),
    Vec3::new(-22.0, 30.1, -28.2),
    Vec3::new(-18.0, 30.1, -28.2),
    Vec3::new(-14.0, 30.1, -28.2),
    Vec3::new(-10.0, 30.1, -28.2),
    Vec3::new(-6.0, 30.1, -28.2),
    Vec3::new(-2.0, 30.1, -28.2),
    Vec3::new(2.0, 30.1, -28.2),
    Vec3::new(6.0, 30.1, -28.2),
    Vec3::new(10.0, 30.1, -28.2),
    Vec3::new(14.0, 30.1, -28.2),
    Vec3::new(18.0, 30.1, -28.2),
    Vec3::new(22.0, 30.1, -28.2),
    Vec3::new(26.0, 30.1, -28.2),
    Vec3::new(30.0, 30.1, -28.2),
    Vec3::new(34.0, 30.1, -28.2),
    Vec3::new(-41.0, 26.4, -28.2),
    Vec3::new(41.0, 26.4, -28.2),
    Vec3::new(-50.0, 20.4, -28.2),
    Vec3::new(50.0, 20.4, -28.2),
    Vec3::new(-56.0, 25.8, -28.4),
    Vec3::new(56.0, 25.8, -28.4),
    Vec3::new(-34.0, 35.2, -29.0),
    Vec3::new(34.0, 35.2, -29.0),
    Vec3::new(-27.5, 36.8, -34.6),
    Vec3::new(27.5, 36.8, -34.6),
    Vec3::new(-31.0, 2.8, -19.0),
    Vec3::new(31.0, 2.8, -19.0),
];
#[derive(Component)]
struct SkyFan {
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct VolBeam {
    idx: usize,
    mat: Handle<StandardMaterial>,
}
#[derive(Component)]
struct VolAttached;
#[derive(Component)]
struct HaloAttached;
#[derive(Component)]
struct FixtureLens {
    idx: usize,
    mesh: Handle<Mesh>,
}
#[derive(Component)]
#[allow(dead_code)]
struct DynMesh {
    mesh: Handle<Mesh>,
}
#[derive(Clone, Copy, Default)]
struct ParticleSim {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    spin: Vec3,
    phase: f32,
}
#[derive(Resource)]
struct RigState {
    beam_cone: [[f32; 4]; 36],
    beam_lens: [[f32; 4]; 36],
    beam_spectrum: beam_spectral::Rows,

    beat_lights: [light_batch::CueRay; light_batch::EXTRA_COUNT],
    laser_ref: [[f32; 4]; LASER_COUNT],

    beam_spot: [[f32; 4]; 72],

    pool: [[f32; 4]; 2],
    haze: [[f32; 4]; 3],
    haze_card: [[f32; 4]; 6],
    halo: [[f32; 4]; 40],
    halo_corners: [[[f32; 3]; 4]; 80],
    halo_center: [[f32; 3]; 80],
    halo_ready: [bool; 40],
    halo_dirty: bool,
    spot_corners: [[Vec3; 4]; SPOT_QUADS],
    spot_rgba: [[f32; 4]; SPOT_QUADS],
    spot_beams_any: bool,
    spot_ambient_any: bool,
    spot_collapsed: bool,

    halo_collapsed: bool,

    confetti: Vec<ParticleSim>,
    fireworks: fireworks_render::State,
    sky_balance: sky_light_balance::Balance,
    confetti_was_active: bool,
    co2_was_active: bool,

    flare_collapsed: bool,
    laser_state: [([f32; 3], f32, Vec3, Vec3); LASER_COUNT],
    vertical_lasers: bool,
    fixture_mat: Option<Handle<StandardMaterial>>,
    beam_texes: Option<[Handle<Image>; 4]>,
    cone_meshes: Option<[Handle<Mesh>; 3]>,
    spot_mesh: Option<Handle<Mesh>>,
    halo_mesh: Option<Handle<Mesh>>,

    co2_mesh: Option<Handle<Mesh>>,
    co2_glow_mesh: Option<Handle<Mesh>>,

    flare_mesh: Option<Handle<Mesh>>,
    flame_mesh: Option<Handle<Mesh>>,
    flame_was_active: bool,
    sky_fan: [f32; 4],
    confetti_mesh: Option<Handle<Mesh>>,
    spark_mesh: Option<Handle<Mesh>>,
}
impl Default for RigState {
    fn default() -> Self {
        Self {
            beam_cone: [[0.0; 4]; 36],
            beam_lens: [[0.0; 4]; 36],
            beam_spectrum: beam_spectral::Rows::default(),

            beat_lights: [light_batch::CueRay::OFF; light_batch::EXTRA_COUNT],
            laser_ref: [[0.0; 4]; LASER_COUNT],

            beam_spot: [[0.0; 4]; 72],

            pool: [[0.0; 4]; 2],
            haze: [[0.0; 4]; 3],
            haze_card: [[0.0; 4]; 6],
            halo: [[0.0; 4]; 40],
            halo_corners: [[[0.0; 3]; 4]; 80],
            halo_center: [[0.0; 3]; 80],
            halo_ready: [false; 40],
            halo_dirty: false,
            spot_corners: [[Vec3::ZERO; 4]; SPOT_QUADS],
            spot_rgba: [[0.0; 4]; SPOT_QUADS],
            spot_beams_any: false,
            spot_ambient_any: false,
            spot_collapsed: true,

            halo_collapsed: true,

            confetti: (0..600)
                .map(|i| ParticleSim {
                    phase: i as f32 * 0.37,
                    max_life: 1.0,
                    ..default()
                })
                .collect(),
            fireworks: fireworks_render::State::default(),
            sky_balance: sky_light_balance::Balance::default(),
            confetti_was_active: false,
            co2_was_active: false,

            flare_collapsed: true,
            laser_state: [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y); LASER_COUNT],
            vertical_lasers: false,
            fixture_mat: None,
            beam_texes: None,
            cone_meshes: None,
            spot_mesh: None,
            halo_mesh: None,

            co2_mesh: None,
            co2_glow_mesh: None,

            flare_mesh: None,
            flame_mesh: None,
            flame_was_active: false,
            sky_fan: [0.0; 4],
            confetti_mesh: None,
            spark_mesh: None,
        }
    }
}
#[derive(Resource, Clone, Copy)]
pub struct FieldColors {
    pub field: [f32; 3],
    pub accent: [f32; 3],
    pub(crate) character:crate::show_character::Style,
}
impl Default for FieldColors {
    fn default() -> Self {
        Self {
            field: [1.0, 0.055, 0.075],
            accent: [1.0, 0.38, 0.045],
            character:crate::show_character::Style::Neutral,
        }
    }
}
#[derive(Resource, Default)]
pub(crate) struct ShowDirection(CueFrame);
impl std::ops::Deref for ShowDirection {
    type Target = CueFrame;
    fn deref(&self) -> &CueFrame { &self.0 }
}

pub(crate) fn update_show_direction(
    time: Res<Time>,
    music: Res<Music>,
    mut director: Local<Director>,
    mut direction: ResMut<ShowDirection>,
    mut qa_enabled: Local<Option<bool>>,
) {
    let remaining = music.drop_beats_remaining().filter(|_| {
        music.drop_confidence == 0.0 || music.drop_confidence >= 0.65
    });
    let beat = music.beat_total;
    direction.0 = director.update(Sample {
        beat,
        bpm: music.bpm,
        energy: (music.festival_energy / 100.0).clamp(0.0, 1.0),
        low: music.low,
        high: music.high,
        kick: music.instruments.kick,
        bass: music.instruments.bass,
        trend: music.energy_trend.unwrap_or(0.0),
        phase: Some(music.beat_phase),
        remaining,
        buildup: music.musical_state == "BUILDUP",
        armed: music.drop_armed,
        playing: music.playing,
        quiet: music.silence_stage >= 2,
        reset: music.resuming_view,
        reported_drop: music.drop || (music.musical_state == "DROP" && !music.drop_armed),
        authoritative: music.confirmed_drop_edge,
        predicted: music.fired(CueKind::DropImpact) && !music.confirmed_drop_edge,
        snare: music.snare_edge,
        phrase: music.phrase_beat.map(|phase| phase.rem_euclid(16.0)),
    }, time.delta_secs());
    if *qa_enabled.get_or_insert_with(|| crate::qa_value("director").as_deref() == Some("1")) {
        report_show_direction(beat, &direction);
    }
}

fn report_show_direction(beat: f32, d: &CueFrame) {
    #[cfg(target_arch = "wasm32")]
    {
        #[wasm_bindgen::prelude::wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(js_namespace = window, js_name = __festivalTestShowDirection)]
            fn report(beat: f32, anticipation: f32, suspense: f32, holding: bool, impact: f32,
                      drop_edge: bool, phrase_edge: bool, rhythm: u8);
        }
        report(beat, d.anticipation, d.suspense, d.holding, d.impact, d.drop_edge, d.phrase_edge, d.rhythm as u8);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (beat, d);
}

#[derive(Resource)]
struct BeamLit([bool; 36]);
impl Default for BeamLit {
    fn default() -> Self {
        Self([true; 36])
    }
}
struct BeamCache([Option<(f32, u8, f32, f32, f32, f32, f32)>; 36]);
impl Default for BeamCache {
    fn default() -> Self {
        Self([None; 36])
    }
}
pub struct LightPlugin;
impl Plugin for LightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightShow>()
            .init_resource::<RigState>()
            .init_resource::<FieldColors>()
            .init_resource::<BeamLit>()
            .init_resource::<ShowDirection>()
            .add_systems(Startup, spawn_light_rig)
            .add_systems(
                Update,
                (
                    attach_volumetric,
                    update_show_direction,
                    light_director,
                    beams_and_lasers,
                    led_chase_and_blinders,
                    fx_particles,
                    fixture_lens_update,
                    camera_director,
                    light_batch::draw_ribbons,
                )
                    .chain()
                    .after(crate::music::update_music),
            );
    }
}
fn hash01(n: f32) -> f32 {
    let x = (n * 127.1).sin() * 43758.547;
    x - x.floor()
}
fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn value_noise(x: f32, y: f32, seed: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let h = |i: f32, j: f32| hash01(i * 17.0 + j * 131.0 + seed * 57.0);
    let a = h(xi, yi) + (h(xi + 1.0, yi) - h(xi, yi)) * u;
    let b = h(xi, yi + 1.0) + (h(xi + 1.0, yi + 1.0) - h(xi, yi + 1.0)) * u;
    a + (b - a) * v
}
fn radial_image(size: u32, profile: impl Fn(f32, f32) -> f32) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / (size - 1) as f32 * 2.0 - 1.0;
            let v = y as f32 / (size - 1) as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            let theta = v.atan2(u);
            let a = profile(r, theta).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
fn beam_texture(variant: usize) -> Image {
    let v = variant as f32;
    axial_image(move |u, t| {
        let axial = (-1.35 * t).exp() + 0.35 * (-9.0 * t).exp();
        let end = 1.0 - smooth01(0.86, 1.0, t);
        let streak = 1.0
            + smooth01(0.03, 0.20, t)
                * 0.13
                * (u * PI * 2.0 * (9.0 + v * 2.0) + t * 14.0 + v * 2.1).sin();
        axial * end * streak
    })
}
fn sky_beam_texture() -> Image {
    axial_image(|u, t| {
        (0.10 + 0.90 * (-1.9 * t).exp())
            * (1.0 - smooth01(0.55, 1.0, t))
            * (0.86 + 0.14 * (u * PI * 14.0 + t * 11.0).sin())
            * (0.92 + 0.08 * (u * PI * 46.0 - t * 23.0).sin())
    })
}
fn axial_image(profile: impl Fn(f32, f32) -> f32) -> Image {
    let size = 256u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let t = y as f32 / (size - 1) as f32;
        for x in 0..size {
            let u = x as f32 / size as f32;
            let a = profile(u, t).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
fn gobo_profile(r: f32) -> f32 {
    if r >= 1.0 {
        return 0.0;
    }
    let base = (1.0 - r * r).powf(1.6);
    let rings = 0.78 + 0.22 * (r * 22.0).sin();
    base * 0.62 * rings + 0.55 * (-r * r * 7.0).exp()
}
fn glow_texture() -> Image {
    radial_image(128, |r, _| (-r * r * 3.2).exp())
}
fn pool_profile(r: f32) -> f32 {
    if r >= 1.0 {
        0.0
    } else {
        (1.0 - r * r).powi(2)
    }
}
fn haze_alpha(u: f32, v: f32, seed: f32) -> f32 {
    let n = 0.55 * value_noise(u * 5.0, v * 5.0, seed)
        + 0.30 * value_noise(u * 11.0, v * 11.0, seed + 3.0)
        + 0.15 * value_noise(u * 23.0, v * 23.0, seed + 7.0);
    let dx = u * 2.0 - 1.0;
    let dy = v * 2.0 - 1.0;
    let edge = (1.0 - (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((n - 0.44) * 1.6).clamp(0.0, 1.0) * edge * edge
}
const SPOT_TILE_GOBO: usize = 0;
const SPOT_TILE_POOL: usize = 1;
const SPOT_TILE_HAZE: usize = 2;
fn spot_atlas() -> Image {
    let tile = 256u32;
    let (w, h) = (tile * 5, tile);
    let mut data = vec![0u8; (w * h * 4) as usize];
    for t in 0..5usize {
        for y in 0..tile {
            for x in 0..tile {
                let u = x as f32 / (tile - 1) as f32;
                let v = y as f32 / (tile - 1) as f32;
                let a = match t {
                    SPOT_TILE_GOBO => {
                        let (dx, dy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
                        gobo_profile((dx * dx + dy * dy).sqrt())
                    }
                    SPOT_TILE_POOL => {
                        let (dx, dy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
                        pool_profile((dx * dx + dy * dy).sqrt())
                    }
                    _ => haze_alpha(
                        x as f32 / tile as f32,
                        y as f32 / tile as f32,
                        (t - SPOT_TILE_HAZE) as f32 * 11.0 + 1.0,
                    ),
                }
                .clamp(0.0, 1.0);
                let i = ((y * w + t as u32 * tile + x) * 4) as usize;
                data[i] = 255;
                data[i + 1] = 255;
                data[i + 2] = 255;
                data[i + 3] = (a * 255.0) as u8;
            }
        }
    }
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
fn tile_uv(tile: usize, u: f32, v: f32) -> [f32; 2] {
    let inset = 0.5 / 256.0;
    [
        (tile as f32 + inset + u * (1.0 - 2.0 * inset)) / 5.0,
        inset + v * (1.0 - 2.0 * inset),
    ]
}
fn additive_mat(tex: Handle<Image>, alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.0, 0.0, alpha),
        base_color_texture: Some(tex),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        fog_enabled: false,
        ..default()
    }
}
fn additive_vertex_mat_culled() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        fog_enabled: false,
        ..default()
    }
}
fn additive_vertex_mat(tex: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
        base_color_texture: tex,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}
const ADDITIVE_HIDE_EPS: f32 = 0.0004;
fn smooth_state(state: &mut [f32; 4], c: [f32; 3], hdr_k: f32, alpha: f32, lerp_k: f32) -> f32 {
    let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
    let target = [lin.red * hdr_k, lin.green * hdr_k, lin.blue * hdr_k, alpha];
    let target_e = target[0].max(target[1]).max(target[2]);
    let cur_e = state[0].max(state[1]).max(state[2]);
    let k = if target_e >= cur_e { 1.0 } else { lerp_k };
    for i in 0..4 {
        state[i] += (target[i] - state[i]) * k;
    }
    state[0].max(state[1]).max(state[2]) * state[3]
}
fn write_mat(
    materials: &mut Assets<StandardMaterial>,
    handle: &Handle<StandardMaterial>,
    state: [f32; 4],
) {
    let Some(m) = materials.get(handle) else {
        return;
    };
    let cur = m.base_color.to_linear();
    let delta = (state[0] - cur.red)
        .abs()
        .max((state[1] - cur.green).abs())
        .max((state[2] - cur.blue).abs())
        .max((state[3] - cur.alpha).abs());
    if delta > 0.0004 {
        if let Some(mut m) = crate::material_stream::animated_uniform_mut(materials, handle) {
            m.base_color = Color::linear_rgba(state[0], state[1], state[2], state[3]);
        }
    }
}
#[derive(Default)]
struct Soup {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    idx: Vec<u32>,
}
impl Soup {
    fn cone(&mut self, radius: f32, len: f32, color: [f32; 4]) {
        const SEGMENTS: usize = 12;
        const RINGS: [f32; 2] = [0.0, 1.0];
        let base = self.pos.len() as u32;
        for (ring, t) in RINGS.iter().enumerate() {
            let r = 0.05 + (radius - 0.05) * t;
            for seg in 0..=SEGMENTS {
                let u = seg as f32 / SEGMENTS as f32;
                let ang = u * PI * 2.0;
                self.pos.push([ang.cos() * r, -len * t, ang.sin() * r]);
                let n = Vec3::new(ang.cos(), radius / len, ang.sin()).normalize();
                self.normal.push(n.to_array());
                self.uv.push([u, *t]);
                self.color.push(color);
                if ring > 0 && seg < SEGMENTS {
                    let a = base + ((ring - 1) * (SEGMENTS + 1) + seg) as u32;
                    let b = a + (SEGMENTS + 1) as u32;
                    self.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
    }
    fn finish(self, normals: bool, uvs: bool, colors: bool) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        if normals {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal);
        }
        if uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        }
        if colors {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.color);
        }
        debug_assert!(self.idx.iter().all(|&i| i < 65_536));
        mesh.insert_indices(Indices::U16(self.idx.iter().map(|&i| i as u16).collect()));
        mesh
    }
}
fn lens_geometry(radius: f32) -> ([[f32; 3]; 10], [u32; 48]) {
    let mut pos = [[0.0; 3]; 10];
    pos[0] = [0.0, radius, 0.0];
    pos[1] = [0.0, -radius, 0.0];
    for i in 0..8 {
        let a = i as f32 / 8.0 * PI * 2.0;
        pos[2 + i] = [a.cos() * radius, 0.0, a.sin() * radius];
    }
    let mut idx = [0u32; 48];
    for i in 0..8u32 {
        let (a, b) = (2 + i, 2 + (i + 1) % 8);
        idx[(i * 6) as usize..(i * 6 + 6) as usize].copy_from_slice(&[0, b, a, 1, a, b]);
    }
    (pos, idx)
}
fn quad_mesh(uv_rects: &[[f32; 4]]) -> Mesh {
    let mut soup = Soup::default();
    for (q, r) in uv_rects.iter().enumerate() {
        let base = (q * 4) as u32;
        for (u, v) in [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])] {
            soup.pos.push([0.0; 3]);
            soup.uv.push([u, v]);
            soup.color.push([0.0; 4]);
        }
        soup.idx
            .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
    }
    soup.finish(false, true, true)
}
fn tile_rect(tile: usize) -> [f32; 4] {
    let a = tile_uv(tile, 0.0, 0.0);
    let b = tile_uv(tile, 1.0, 1.0);
    [a[0], a[1], b[0], b[1]]
}
fn write_quad(
    pos: &mut [[f32; 3]],
    color: &mut [[f32; 4]],
    quad: usize,
    corners: [Vec3; 4],
    rgba: [f32; 4],
) {
    let base = quad * 4;
    for i in 0..4 {
        pos[base + i] = corners[i].to_array();
        color[base + i] = rgba;
    }
}
fn dyn_pos_color<'a>(
    meshes: &'a mut Assets<Mesh>,
    handle: &Handle<Mesh>,
) -> Option<(&'a mut Vec<[f32; 3]>, &'a mut Vec<[f32; 4]>)> {
    let mesh = crate::vertex_stream::mesh_mut(meshes, handle)?;
    let (mut pos, mut color) = (None, None);
    for (attr, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(v) if attr.name == Mesh::ATTRIBUTE_POSITION.name => {
                pos = Some(v)
            }
            VertexAttributeValues::Float32x4(v) if attr.name == Mesh::ATTRIBUTE_COLOR.name => {
                color = Some(v)
            }
            _ => {}
        }
    }
    Some((pos?, color?))
}
fn set_emissive(
    materials: &mut Assets<StandardMaterial>,
    handle: &Handle<StandardMaterial>,
    target: LinearRgba,
) {
    let Some(m) = materials.get(handle) else {
        return;
    };
    let cur = m.base_color.to_linear();
    let delta = (target.red - cur.red)
        .abs()
        .max((target.green - cur.green).abs())
        .max((target.blue - cur.blue).abs());
    if delta > 0.0015 {
        if let Some(mut m) = crate::material_stream::animated_uniform_mut(materials, handle) {
            m.base_color = Color::linear_rgba(target.red, target.green, target.blue, target.alpha);
        }
    }
}
fn set_vis(vis: &mut Visibility, want: Visibility) {
    if *vis != want {
        *vis = want;
    }
}
const SPOT_QUAD_WASH: usize = 72;
const SPOT_QUAD_POOL: usize = SPOT_QUAD_WASH + light_batch::WASH_COUNT;
const SPOT_QUAD_HAZE_CARD: usize = SPOT_QUAD_POOL + 2 + 3;
const SPOT_QUADS: usize = SPOT_QUAD_HAZE_CARD + 6;
const SKY_FAN_ORIGIN: Vec3 = Vec3::new(0.0, 116.0, -190.0);
const SKY_FAN_BEAMS: [(f32, [f32; 3], f32, f32); 5] = [
    (14.0, [0.60, 0.67, 0.84], 190.0, 5.6),
    (34.0, [0.88, 0.045, 0.055], 215.0, 6.4),
    (54.0, [0.63, 0.70, 0.88], 240.0, 7.6),
    (50.0, [0.85, 0.05, 0.06], 260.0, 7.2),
    (82.0, [0.56, 0.63, 0.80], 275.0, 7.6),
];
fn sky_fan_mesh() -> Mesh {
    const SEGMENTS: usize = 12;
    const RINGS: [f32; 6] = [0.0, 0.10, 0.28, 0.52, 0.78, 1.0];
    let mut soup = Soup::default();
    let fan = if crate::eclipse::active() {
        crate::eclipse::FAN
    } else {
        SKY_FAN_BEAMS
    };
    for (deg, color, len, halo_r) in fan {
        for side in [-1.0f32, 1.0] {
            let a = deg.to_radians() * side;
            let dir = Vec3::new(a.sin(), a.cos(), 0.05 + deg / 82.0 * 0.16).normalize();
            let side_v = dir.cross(Vec3::Z).normalize_or_zero();
            let side_v = if side_v.length_squared() < 0.01 {
                Vec3::X
            } else {
                side_v
            };
            let up_v = side_v.cross(dir);
            for (end_r, rgb_k, alpha) in [
                (halo_r, 0.55, 0.040),
                (halo_r * 0.62, 0.85, 0.055),
                (halo_r * 0.32, 1.10, 0.085),
            ] {
                let base = soup.pos.len() as u32;
                for (ring, t) in RINGS.iter().enumerate() {
                    let r = 0.55 + (end_r - 0.55) * t.powf(1.12);
                    for seg in 0..=SEGMENTS {
                        let u = seg as f32 / SEGMENTS as f32;
                        let ang = u * PI * 2.0;
                        let origin = if crate::eclipse::active() {
                            Vec3::new(side * (24.0 + deg * 0.62), 0.0, 0.0)
                        } else {
                            Vec3::ZERO
                        };
                        let p =
                            origin + dir * (len * t) + (side_v * ang.cos() + up_v * ang.sin()) * r;
                        soup.pos.push(p.to_array());
                        soup.normal.push([0.0, 1.0, 0.0]);
                        soup.uv.push([u, *t]);
                        let edge_k = 0.18 + 0.82 * ang.sin().abs().powf(1.6);
                        soup.color.push([
                            color[0] * rgb_k,
                            color[1] * rgb_k,
                            color[2] * rgb_k,
                            alpha * edge_k,
                        ]);
                        if ring > 0 && seg < SEGMENTS {
                            let i0 = base + ((ring - 1) * (SEGMENTS + 1) + seg) as u32;
                            let i1 = i0 + (SEGMENTS + 1) as u32;
                            soup.idx
                                .extend_from_slice(&[i0, i1, i0 + 1, i0 + 1, i1, i1 + 1]);
                        }
                    }
                }
            }
        }
    }
    soup.finish(true, true, true)
}
fn spawn_light_rig(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut rig: ResMut<RigState>,
) {
    let stage_z = -30.0;
    let plain_mat = materials.add(additive_vertex_mat_culled());
    rig.fixture_mat = Some(plain_mat.clone());
    light_batch::spawn(&mut commands, &mut meshes, &mut materials, &mut images);
    laser_towers::spawn(&mut commands, &mut meshes, &mut materials);
    let sky_mat = materials.add(additive_mat(images.add(sky_beam_texture()), 0.0));
    commands.spawn((
        SkyFan {
            mat: sky_mat.clone(),
        },
        Mesh3d(meshes.add(sky_fan_mesh())),
        MeshMaterial3d(sky_mat),
        Transform::from_translation(if crate::eclipse::active() {
            Vec3::new(0.0, 39.0, -106.0)
        } else {
            SKY_FAN_ORIGIN
        }),
        Visibility::Hidden,
    ));
    let spot_mesh = {
        let mut rects = Vec::with_capacity(SPOT_QUADS);
        for _ in 0..36 {
            rects.push(tile_rect(SPOT_TILE_GOBO));
            rects.push(tile_rect(SPOT_TILE_POOL));
        }
        for _ in 0..light_batch::WASH_COUNT {
            rects.push(tile_rect(SPOT_TILE_POOL));
        }
        for _ in 0..2 {
            rects.push(tile_rect(SPOT_TILE_POOL));
        }
        for i in 0..3 {
            rects.push(tile_rect(SPOT_TILE_HAZE + i));
        }
        for i in 0..6 {
            rects.push(tile_rect(SPOT_TILE_HAZE + i % 3));
        }
        meshes.add(quad_mesh(&rects))
    };
    crate::vertex_stream::register(&spot_mesh);
    rig.spot_mesh = Some(spot_mesh.clone());
    let spot_mat = materials.add(additive_vertex_mat(Some(images.add(spot_atlas()))));
    commands.spawn((
        DynMesh {
            mesh: spot_mesh.clone(),
        },
        Mesh3d(spot_mesh),
        MeshMaterial3d(spot_mat),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    let halo_mesh = meshes.add(quad_mesh(&[[0.0, 0.0, 1.0, 1.0]; 80]));
    crate::vertex_stream::register(&halo_mesh);
    rig.halo_mesh = Some(halo_mesh.clone());
    let halo_mat = materials.add(additive_vertex_mat(Some(images.add(glow_texture()))));
    commands.spawn((
        DynMesh {
            mesh: halo_mesh.clone(),
        },
        Mesh3d(halo_mesh),
        MeshMaterial3d(halo_mat),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    for (i, (x, y, z, base, range)) in [
        (-14.0f32, 12.0f32, -8.0f32, 690_000.0f32, 42.0f32),
        (14.0, 12.0, -8.0, 690_000.0, 42.0),
    ]
    .into_iter()
    .enumerate()
    {
        commands.spawn((
            PointLight {
                color: Color::srgb(0.08, 0.32, 1.0),
                intensity: base,
                range,
                ..default()
            },
            WashLight {
                base_intensity: base,
                idx: 3 + i,
            },
            Transform::from_xyz(x, y, z),
        ));
    }
    let make_co2 = |meshes: &mut Assets<Mesh>| {
        let mut soup = Soup::default();
        for _j in 0..8 {
            for _puff in 0..6 {
                let base = soup.pos.len() as u32;
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    soup.pos.push([0.0, -10.0, 0.0]);
                    soup.uv.push([u, v]);
                    soup.color.push([0.0; 4]);
                }
                soup.idx
                    .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        meshes.add(soup.finish(false, true, true))
    };
    let co2_mesh = make_co2(&mut meshes);
    rig.co2_mesh = Some(co2_mesh.clone());
    let co2_tex = images.add(glow_texture());
    let co2_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(1.0, 1.0, 1.0, 1.0),
        base_color_texture: Some(co2_tex.clone()),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        DynMesh {
            mesh: co2_mesh.clone(),
        },
        Mesh3d(co2_mesh),
        MeshMaterial3d(co2_mat),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    let co2_glow_mesh = make_co2(&mut meshes);
    rig.co2_glow_mesh = Some(co2_glow_mesh.clone());
    commands.spawn((
        DynMesh {
            mesh: co2_glow_mesh.clone(),
        },
        Mesh3d(co2_glow_mesh),
        MeshMaterial3d(materials.add(additive_vertex_mat(Some(co2_tex)))),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    let flare_mesh = meshes.add(quad_mesh(&[[0.0, 0.0, 1.0, 1.0]; 1]));
    crate::vertex_stream::register(&flare_mesh);
    rig.flare_mesh = Some(flare_mesh.clone());
    let flare_mat = materials.add(additive_vertex_mat(Some(images.add(glow_texture()))));
    commands.spawn((
        DynMesh {
            mesh: flare_mesh.clone(),
        },
        Mesh3d(flare_mesh),
        MeshMaterial3d(flare_mat),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    let flame_mesh = {
        let mut soup = Soup::default();
        for jet in 0..FLAME_JETS.len() {
            for _layer in 0..3 {
                let base = soup.pos.len() as u32;
                for _ in 0..FLAME_VERTS {
                    soup.pos.push([0.0, -10.0, 0.0]);
                    soup.color.push([0.0; 4]);
                }
                for ring in 0..FLAME_RINGS - 1 {
                    for seg in 0..FLAME_SEG as u32 {
                        let a = base + (ring * (FLAME_SEG + 1)) as u32 + seg;
                        let b = a + (FLAME_SEG + 1) as u32;
                        soup.idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
                    }
                }
                let tip = base + (FLAME_VERTS - 1) as u32;
                let last = base + ((FLAME_RINGS - 1) * (FLAME_SEG + 1)) as u32;
                for seg in 0..FLAME_SEG as u32 {
                    soup.idx
                        .extend_from_slice(&[last + seg, tip, last + seg + 1]);
                }
                let _ = jet;
            }
        }
        meshes.add(soup.finish(false, false, true))
    };
    rig.flame_mesh = Some(flame_mesh.clone());
    commands.spawn((
        DynMesh {
            mesh: flame_mesh.clone(),
        },
        Mesh3d(flame_mesh),
        MeshMaterial3d(plain_mat.clone()),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    // These are warm bounced-light proxies, not the flames' emissive cores.
    // The fixtures are only a few metres from the deck. An identical
    // 600k-lumen point source at all three positions clipped the deck and DJ.
    for (pos, peak_lumens) in [
        (Vec3::new(-9.0, 6.0, -23.0), 85_000.0),
        (Vec3::new(9.0, 6.0, -23.0), 85_000.0),
        (Vec3::new(0.0, 7.0, -23.0), 36_000.0),
    ] {
        commands.spawn((
            FlameLight { peak_lumens },
            PointLight {
                color: Color::srgb(1.0, 0.52, 0.18),
                intensity: 0.0,
                range: 52.0,
                ..default()
            },
            Transform::from_translation(pos),
        ));
    }
    let confetti_colors: [[f32; 3]; 8] = [
        [1.0, 0.25, 0.55],
        [0.15, 0.85, 1.0],
        [1.0, 0.80, 0.20],
        [0.45, 0.30, 1.0],
        [0.25, 1.0, 0.60],
        [1.0, 0.55, 0.15],
        [0.95, 0.95, 1.0],
        [0.95, 0.30, 0.85],
    ];
    let confetti_tex = {
        let (tile, w, h) = (32u32, 256u32, 32u32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        for (t, c) in confetti_colors.iter().enumerate() {
            for y in 0..h {
                for x in 0..tile {
                    let i = ((y * w + t as u32 * tile + x) * 4) as usize;
                    data[i] = (c[0] * 255.0) as u8;
                    data[i + 1] = (c[1] * 255.0) as u8;
                    data[i + 2] = (c[2] * 255.0) as u8;
                    data[i + 3] = 255;
                }
            }
        }
        images.add(Image::new(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ))
    };
    let confetti_mesh = {
        let mut soup = Soup::default();
        for i in 0..600 {
            let base = (i * 4) as u32;
            let u = (i % 8) as f32 / 8.0 + 0.5 / 256.0;
            for _ in 0..4 {
                soup.pos.push([0.0, -10.0, 0.0]);
                soup.normal.push([0.0, 1.0, 0.0]);
                soup.uv.push([u, 0.5]);
            }
            soup.idx
                .extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
        }
        meshes.add(soup.finish(true, true, false))
    };
    rig.confetti_mesh = Some(confetti_mesh.clone());
    let confetti_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(confetti_tex.clone()),
        emissive: LinearRgba::new(1.15, 1.15, 1.15, 1.0),
        emissive_texture: Some(confetti_tex),
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        DynMesh {
            mesh: confetti_mesh.clone(),
        },
        Mesh3d(confetti_mesh),
        MeshMaterial3d(confetti_mat),
        Transform::default(),
        Visibility::default(),
        NoFrustumCulling,
    ));
    rig.spark_mesh = Some(fireworks_render::spawn(&mut commands, &mut meshes, &mut materials, &mut images));
}
const CO2_X: [f32; 8] = [-28.0, -21.0, -14.0, -7.0, 7.0, 14.0, 21.0, 28.0];
const FLAME_JETS: [(Vec3, Vec3, f32); 6] = [
    (
        Vec3::new(-11.5, 2.52, -25.2),
        Vec3::new(-0.06, 1.0, 0.03),
        6.2,
    ),
    (
        Vec3::new(-9.0, 2.52, -25.2),
        Vec3::new(-0.04, 1.0, 0.03),
        7.0,
    ),
    (
        Vec3::new(-6.5, 2.52, -25.2),
        Vec3::new(-0.02, 1.0, 0.03),
        5.6,
    ),
    (Vec3::new(6.5, 2.52, -25.2), Vec3::new(0.02, 1.0, 0.03), 5.6),
    (Vec3::new(9.0, 2.52, -25.2), Vec3::new(0.04, 1.0, 0.03), 7.0),
    (
        Vec3::new(11.5, 2.52, -25.2),
        Vec3::new(0.06, 1.0, 0.03),
        6.2,
    ),
];
const FLAME_RINGS: usize = 7;
const FLAME_SEG: usize = 10;
const FLAME_VERTS: usize = FLAME_RINGS * (FLAME_SEG + 1) + 1;
#[derive(Component)]
struct FlameLight {
    peak_lumens: f32,
}
fn co2_cone_write(
    pos: &mut [[f32; 3]],
    color: &mut [[f32; 4]],
    center: Vec3,
    env: f32,
    alpha: f32,
    tint: [f32; 3],
    right: Vec3,
    up: Vec3,
    t: f32,
    seed: f32,
) {
    for puff in 0..6 {
        let h = puff as f32 / 5.0;
        let c = Vec3::new(
            center.x + (t * 0.9 + seed + h * 2.4).sin() * 0.9 * h,
            center.y + (h - 0.40) * 12.5 * env,
            center.z + (t * 0.7 + seed * 1.7 + h * 1.9).cos() * 0.6 * h,
        );
        let r = (1.15 + h * 3.1) * env;
        let a = alpha * (1.0 - h * 0.68);
        let rot = t * 0.35 + seed + puff as f32 * 1.13;
        let (sr, cr) = rot.sin_cos();
        let ax = right * cr + up * sr;
        let ay = up * cr - right * sr;
        for (j, (lx, ly)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            let p = c + ax * (lx * r) + ay * (ly * r * 1.18);
            pos[puff * 4 + j] = if env > 0.01 {
                p.to_array()
            } else {
                [center.x, 2.6, center.z]
            };
            color[puff * 4 + j] = [tint[0], tint[1], tint[2], a];
        }
    }
}
fn attach_volumetric(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut rig: ResMut<RigState>,
    beams: Query<(Entity, &BeamPivot, Option<&Children>), Without<VolAttached>>,
    blinders: Query<(Entity, &BlinderMat, &Transform), Without<HaloAttached>>,
) {
    if beams.is_empty() && blinders.is_empty() {
        return;
    }
    if rig.beam_texes.is_none() {
        rig.beam_texes = Some(std::array::from_fn(|v| images.add(beam_texture(v))));
        rig.cone_meshes = Some(std::array::from_fn(|row| {
            let (radius, len) = BEAM_GEOM[row];
            let mut soup = Soup::default();
            for layer in 0..3 {
                let hdr = BEAM_LAYER_HDR[layer];
                soup.cone(
                    radius * BEAM_LAYER_RADIUS[layer],
                    len,
                    [hdr, hdr, hdr, BEAM_LAYER_ALPHA[layer]],
                );
            }
            meshes.add(soup.finish(true, true, true))
        }));
    }
    let beam_texes = rig.beam_texes.clone().unwrap();
    let cone_meshes = rig.cone_meshes.clone().unwrap();
    let fixture_mat = match &rig.fixture_mat {
        Some(m) => m.clone(),
        None => {
            let m = materials.add(additive_vertex_mat_culled());
            rig.fixture_mat = Some(m.clone());
            m
        }
    };
    let (lens_verts_pos, lens_idx) = lens_geometry(0.40);
    for (entity, beam, children) in &beams {
        if let Some(children) = children {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }
        let mat = materials.add(additive_mat(beam_texes[beam.idx % 4].clone(), 0.0));
        let idx = beam.idx;
        let lens_mesh = {
            let mut soup = Soup::default();
            soup.pos.extend(lens_verts_pos);
            soup.color.resize(lens_verts_pos.len(), [0.0; 4]);
            soup.idx.extend(lens_idx);
            meshes.add(soup.finish(false, false, true))
        };
        commands
            .entity(entity)
            .insert(VolAttached)
            .with_children(|p| {
                p.spawn((
                    VolBeam {
                        idx,
                        mat: mat.clone(),
                    },
                    Mesh3d(cone_meshes[(beam.row as usize).min(2)].clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|v| {
                    v.spawn((
                        FixtureLens {
                            idx,
                            mesh: lens_mesh.clone(),
                        },
                        Mesh3d(lens_mesh),
                        MeshMaterial3d(fixture_mat.clone()),
                        Transform::default(),
                    ));
                });
            });
    }
    for (entity, blinder, tr) in &blinders {
        commands.entity(entity).insert(HaloAttached);
        if blinder.idx >= 40 {
            continue;
        }
        for (q, rot) in [0.0f32, PI / 2.0].into_iter().enumerate() {
            let slot = blinder.idx * 2 + q;
            let r = Quat::from_rotation_y(rot);
            let corners = [
                Vec3::new(-2.1, -2.1, 0.0),
                Vec3::new(2.1, -2.1, 0.0),
                Vec3::new(2.1, 2.1, 0.0),
                Vec3::new(-2.1, 2.1, 0.0),
            ];
            for (i, c) in corners.iter().enumerate() {
                rig.halo_corners[slot][i] = tr.transform_point(r * *c).to_array();
            }
            rig.halo_center[slot] = tr.translation.to_array();
        }
        rig.halo_ready[blinder.idx] = true;
        rig.halo_dirty = true;
    }
}
fn fixture_lens_update(
    lit: Res<BeamLit>,
    rig: Res<RigState>,
    lenses: Query<&FixtureLens>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for lens in &lenses {
        let idx = lens.idx.min(35);
        if !lit.0[idx] {
            continue;
        }
        let rgba = rig.beam_spectrum.apply(crate::fixture_slots::row(idx).unwrap_or(3), rig.beam_lens[idx]);
        let Some(mesh) = meshes.get(&lens.mesh) else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            continue;
        };
        if colors
            .first()
            .is_some_and(|old| old.iter().zip(rgba).all(|(a, b)| (a - b).abs() < 0.002))
        {
            continue;
        }
        if let Some((_, colors)) = dyn_pos_color(&mut meshes, &lens.mesh) {
            colors.fill(rgba);
        }
    }
}
fn light_director(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut music: ResMut<Music>,
    mut show: ResMut<LightShow>,
    mut field_colors_res: ResMut<FieldColors>,
    direction: Res<ShowDirection>,
) {
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    show.direction = direction.0;
    show.cam_clock.update(music.beat_total, music.playing, music.resuming_view);
    let cam_now = show.cam_clock.now();
    if music.resuming_view {
        // A tab that missed the original cue should not catch up by showing
        // a delayed strobe, fire or impact, especially in a tight booth shot.
        show.strobe_until_beat = -1000.0;
        show.flame_until_beat = -1000.0;
        show.co2_until_beat = -1000.0;
        show.impact_beat = -1000.0;
        show.locked_drop_beat = None;
        show.pending_confetti = false;
        show.pending_fireworks = false;
    }
    let energy = (music.festival_energy / 100.0).clamp(0.0, 1.0);
    let ek = if energy > show.smooth_energy {
        dt * 14.0
    } else {
        dt * 2.0
    };
    show.smooth_energy += (energy - show.smooth_energy) * ek.min(1.0);
    let previous_preset=show.preset;
    for (key, idx) in [
        (KeyCode::Digit1, 0usize),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
        (KeyCode::Digit4, 3),
    ] {
        if keys.just_pressed(key) {
            show.preset = idx;
            // An explicit 1–4 press retains the chosen show palette and
            // fixture speed. Auto character still adapts screen clips.
            show.character_manual = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyC) {
        show.cam_auto = !show.cam_auto;
        show.cam_pending = None;
        show.cam_since_beat = cam_now;
        if show.cam_auto {
            show.cam_hold_until_beat = -1000.0;
            show.cam_plan_dur_beats = 0.0;
        }
    }
    if keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::KeyV) {
        let idx = if keys.just_pressed(KeyCode::KeyF) {
            SHOT_FPV
        } else {
            (show.cam_shot + 1) % SHOTS.len()
        };
        let fpv = idx == SHOT_FPV;
        let duration = if fpv { fpv_path::TOTAL_BEATS + fpv_path::REVEAL_HOLD_BEATS }
                       else { 32.0 };
        // Start FPV with an editorial cut to the back of the venue, rather
        // than speeding a free camera backwards from the previous shot.
        start_plan(&mut show, idx, cam_now, if fpv { 0.0 } else { 2.0 }, duration);
        show.cam_pending = None;
        if fpv {
            show.cam_last_fpv_beat = cam_now;
        }
        if show.cam_auto {
            show.cam_hold_until_beat = if fpv { -1000.0 } else { cam_now + duration };
        }
    }
    let preset = &PRESETS[show.preset];
    let k = (dt * 9.0).min(1.0);
    for i in 0..8 {
        show.palette[i] = mix(show.palette[i], preset.palette[i], k);
    }
    if music.fired(CueKind::BlackoutStart) {
        show.locked_drop_beat = music.next_drop_target.or(Some(music.beat_total + 2.0));
    }
    if music.fired(CueKind::BarBoundary) {
        show.chase_offset *= 0.5;
    }
    if music.snare_edge {
        show.chase_offset = (show.chase_offset + 0.125).min(0.5);
    }
    show.snare_env = (show.snare_env * (-dt * 7.0).exp()).max(music.instruments.snare);
    if music.impact_edge && !music.drop_edge && !direction.drop_edge && !direction.holding {
        show.flame_until_beat = music.beat_total + 1.5;
        show.co2_until_beat = music.beat_total + 2.0;
        show.co2_cooldown_until_beat = music.beat_total + 16.0;
        show.impact_beat = music.beat_total;
        show.silence_k = 1.0;
        if now > show.strobe_cooldown_until {
            show.strobe_until_beat = music.beat_total + 2.0;
            show.strobe_cooldown_until = now + 12.0;
        }
    }
    if direction.drop_edge {
        show.locked_drop_beat = None;
        show.silence_k = 1.0;
        show.impact_beat = music.beat_total;
        if now > show.fx_cooldown_until {
            show.pending_confetti = true;
            show.fx_cooldown_until = now + 6.0;
        }
        show.co2_until_beat = music.beat_total + 2.0;
        show.co2_cooldown_until_beat = music.beat_total + 16.0;
        show.flame_until_beat = music.beat_total + 1.5;
        show.flame_cooldown_until_beat = music.beat_total + 16.0;
        if energy > 0.68 && now > show.firework_cooldown_until {
            show.pending_fireworks = true;
            show.firework_cooldown_until = now + 24.0 + (direction.drop_id % 3) as f32 * 4.0;
        }
        if now > show.strobe_cooldown_until {
            show.strobe_until_beat = music.beat_total + 4.0;
            show.strobe_cooldown_until = now + 12.0;
        }
    }
    let st_now = show_state(&music, &show);
    if let Some(style)=show.character_qa {
        show.character.force(style);
    }else{
        // Fresh real audio/spectrum only. Nothing here infers a genre from
        // deck title, BPM, demo energy or a DJ's filter alone.
        let live=music.connected && matches!(music.signal_quality.as_str(),
            "vdj+audio"|"vdj+spectrum"|"audio");
        // Filters, EQ cuts and deck fades are intentional DJ gestures,
        // not evidence that the record changed musical character.
        let controls_neutral=music.hand.filter_dev().abs()<0.40
            && music.hand.eq_low>0.28 && music.hand.eq_mid>0.28
            && music.hand.eq_high>0.28 && music.hand.deck_volume>0.35;
        let audible=music.playing && music.instruments_live && !music.silence
            && music.overall>0.14 && controls_neutral;
        let roll=music.audio_detail.as_ref().map(|_| {
            music.micro_hits(now).map(|h|h.roll()*(0.5+0.5*h.strength)).fold(0.0,f32::max)
        });
        let evidence=crate::show_character::Evidence{
            bpm:music.bpm,
            drive:(0.52*music.low+0.48*music.instruments.bass).clamp(0.0,1.0),
            tone:(0.70*music.mid+0.30*music.instruments.vocal).clamp(0.0,1.0),
            roll,
            strike:(1.45*music.instruments.kick.max(music.instruments.snare)).clamp(0.0,1.0),
        };
        show.character.update(crate::show_character::Input{
            beat:direction.editorial_beat,audible,live,
            protect:direction.holding||direction.drop_edge||direction.suspense>0.25||music.silence_stage>0,
            reset:music.resuming_view||!music.playing,evidence,
        });
    }
    field_colors_res.character=show.character.style();
    let target=field_colors_target(&show,&music,st_now);
    let fast=matches!(st_now,Show::Drop|Show::High|Show::Groove|Show::Buildup);
    let reset_color=music.resuming_view||!music.playing||show.preset!=previous_preset;
    show.color_editor.update(target,fast,direction.editorial_beat,direction.drop_edge,
        direction.holding,reset_color);
    let (fc, ac) = field_colors(&show, &music, st_now);
    field_colors_res.field = fc;
    field_colors_res.accent = ac;
    if show
        .locked_drop_beat
        .map(|t| music.beat_total - t > 0.5 || t - music.beat_total > 8.5)
        .unwrap_or(false)
    {
        show.locked_drop_beat = None;
    }
    // Neither a missed forecast nor a bright high-register accent gets
    // a sudden full blast. Leave a legible center; release on observed audio.
    show.blackout = direction.suspense * 0.86;
    show.pre_drop = direction.anticipation;
    {
        let target = match music.silence_stage {
            2 => 0.03,
            1 => 0.35,
            _ => 1.0,
        };
        let rate = if target < show.silence_k {
            if music.silence_stage >= 2 {
                25.0
            } else {
                5.0
            }
        } else {
            14.0
        };
        show.silence_k += (target - show.silence_k) * (1.0 - (-dt * rate).exp());
    }
    show.master =
        (1.0 - 0.97 * show.blackout) * show.silence_k * music.hand.deck_k() * music.hand.filter_k();
    let since_impact = music.beat_total - show.impact_beat;
    show.impact = if music.playing && since_impact >= 0.0 {
        (-since_impact * 1.7).exp()
    } else {
        0.0
    };
    if direction.phrase_edge
        && !direction.holding
        && direction.anticipation < 0.35
        && !music.resuming_view
        && !music.silence
        && energy > 0.72
        && music.beat_total > show.co2_cooldown_until_beat
        && music.playing
    {
        show.co2_until_beat = music.beat_total + 2.0;
        show.co2_cooldown_until_beat = music.beat_total + 24.0;
        // A sustained euphoric phrase can receive a sky accent, but never a
        // false/missed drop or a routine four-beat repetition.
        if energy >= 0.88 && show.smooth_energy >= 0.82
            && direction.phrase_id.rem_euclid(4) == 2
            && now > show.firework_cooldown_until
        {
            show.pending_fireworks = true;
            show.firework_cooldown_until = now + 32.0;
        }

        if energy > 0.90 && music.beat_total > show.flame_cooldown_until_beat {
            show.flame_until_beat = music.beat_total + 1.25;
            show.flame_cooldown_until_beat = music.beat_total + 32.0;
        }
    }
    let cam_mode = if !show.cam_auto {
        "manual"
    } else if cam_now < show.cam_hold_until_beat {
        "diretor pausado"
    } else {
        "diretor"
    };
    let character=show.character.style();
    let hud_key = (show.preset, cam_mode, show.cam_shot, character);
    if show.hud_extra_key != hud_key {
        show.hud_extra_key = hud_key;
        music.hud_extra = format!(
            "{}{} · câmera {}: {}",
            PRESETS[show.preset].name,character.hud_suffix(),cam_mode,SHOTS[show.cam_shot].name
        );
    }
}
#[derive(Clone, Copy, PartialEq)]
enum LaserPattern {
    Fan,
    Sweep,
    Vertical,
    Tunnel,
    CrossX,
    Parallel,
    Wave,
    Scan,
}
struct LaserFigure {
    target: Vec3,
    gate: f32,
    pulse: f32,
}
fn laser_segment(st: Show) -> (f32, f32, &'static [LaserPattern]) {
    use LaserPattern::*;
    match st {
        Show::Idle => (32.0, 2.0, &[Scan, Fan]),
        Show::Low => (16.0, 1.0, &[Scan, Parallel]),
        Show::Breakdown => (16.0, 1.0, &[Parallel, Fan, Scan, Fan]),
        Show::Groove => (8.0, 0.72, &[Parallel, Fan, CrossX, Sweep]),
        Show::Buildup => (
            4.0, 0.50,
            &[Fan, Parallel, Vertical, CrossX, Fan, Vertical, CrossX, Vertical],
        ),
        Show::High => (8.0, 0.60, &[Fan, Parallel, CrossX, Tunnel, Wave, Sweep]),
        Show::Drop => (4.0, 0.50, &[Fan, CrossX, Parallel, Wave, Fan, CrossX, Parallel, Fan]),
    }
}
fn laser_pairs(st: Show, pat: LaserPattern) -> usize {
    match st {
        Show::Idle | Show::Low => 1,
        Show::Breakdown => 2,
        Show::Groove => if pat == LaserPattern::Fan { 3 } else { 2 },
        Show::Buildup => if pat == LaserPattern::Vertical { 4 } else { 3 },
        Show::High => 4,
        Show::Drop => 4,
    }
}
fn laser_pair_active(pairs: usize, pair: usize, seg: i64) -> bool {
    // Each index is a mirrored pair. Leave a readable gap above the booth.
    match pairs {
        1 => pair == if seg.rem_euclid(2) == 0 { 2 } else { 6 },
        2 => matches!(pair, 1 | 5),
        3 => matches!(pair, 0 | 3 | 6),
        _ => matches!(pair, 0 | 2 | 4 | 6),
    }
}
#[cfg(test)]
mod laser_base_tests {
    use super::*;
    #[test]
    fn base_pair_budget_is_exact_for_each_segment() {
        for pairs in 1..=4 {
            for segment in -4..=6 {
                assert_eq!(
                    (0..9).filter(|&p| laser_pair_active(pairs, p, segment)).count(),
                    pairs,
                );
            }
        }
    }

    #[test]
    fn front_lasers_are_anchored_in_mirrored_pairs() {
        for i in 0..9 {
            let a = LASER_POSITIONS[i];
            let b = LASER_POSITIONS[17 - i];
            assert_eq!(a, Vec3::new(-b.x, b.y, b.z));
        }
        for pair in LASER_POSITIONS[18..].chunks_exact(2) {
            assert_eq!(pair[0], Vec3::new(-pair[1].x, pair[1].y, pair[1].z));
        }
    }
}
fn laser_period(pat: LaserPattern, st: Show) -> f32 {
    use LaserPattern::*;
    match (pat, st) {
        (Fan, Show::Drop | Show::Buildup) => 4.0,
        (Fan, Show::High) => 8.0,
        (Fan, Show::Groove) => 8.0,
        (Fan, _) => 32.0,
        (Sweep, Show::Drop | Show::Buildup) => 4.0,
        (Sweep, Show::High) => 8.0,
        (Sweep, Show::Groove) => 16.0,
        (Sweep, _) => 32.0,
        (CrossX, Show::Drop | Show::Buildup) => 4.0,
        (CrossX, Show::High) => 8.0,
        (CrossX, _) => 16.0,
        (Vertical, Show::Buildup) => 4.0,
        (Vertical, _) => 8.0,
        (Wave, Show::Drop | Show::Buildup) => 2.0,
        (Wave, _) => 4.0,
        (Tunnel, Show::Drop | Show::Buildup) => 16.0,
        (Tunnel, Show::High) => 32.0,
        (Tunnel, _) => 64.0,
        (Scan, _) => 32.0,
        (Parallel, _) => 32.0,
    }
}
#[allow(clippy::too_many_arguments)]
fn laser_pattern_figure(
    pat: LaserPattern,
    st: Show,
    energy: f32,
    seg: i64,
    local: f32,
    idx: usize,
    u: f32,
    pair: usize,
    pre: (f32, f32, f32),
) -> LaserFigure {
    use LaserPattern::*;
    let amp = match st {
        Show::Idle => 0.50,
        Show::Low => 0.60,
        Show::Breakdown => 0.70,
        Show::Groove => 0.85,
        Show::Buildup => 0.80 + energy * 0.45,
        Show::High => 1.00,
        Show::Drop => 1.10,
    };
    let dir = if seg.rem_euclid(4) >= 2 { -1.0 } else { 1.0 };
    let (width_var, zbase, beat_env) = pre;
    let period = laser_period(pat, st);
    let pairs = laser_pairs(st, pat);
    let mut gate = if laser_pair_active(pairs, pair, seg) {
        1.0
    } else {
        0.0
    };
    let mut pulse = 1.0;
    let target = match pat {
        Fan => {
            let open = smooth01(0.0, period.max(1.0), local.max(0.0));
            let shoulder = 18.0 + 12.0 * open;
            let spread = (16.0 + 18.0 * open) * amp * width_var;
            Vec3::new(
                u.signum() * shoulder + u * spread,
                26.5 + 9.0 * open + 7.0 * u.abs(),
                zbase + 22.0,
            )
        }
        Sweep => {
            let off = dir * 13.0 * amp * (local / period * PI * 2.0).cos();
            Vec3::new(
                u.signum() * 11.5 + u * 29.0 * amp * width_var + off,
                18.5 + (1.0 - u.abs()) * 5.0,
                zbase + 24.0 + u.abs() * 4.0,
            )
        }
        Vertical => {
            // Paired ribbons travel together, lifting the fan above the roof
            // and bringing it back down instead of only panning sideways.
            let lift = smooth01(0.0, period.max(1.0), local - pair as f32 * 0.065);
            let stagger = (1.0 - u.abs()) * 4.0;
            gate *= 0.88;
            pulse = 0.82 + 0.18 * beat_env;
            Vec3::new(
                u.signum() * 10.0 + u * (21.0 + 8.0 * lift) * width_var,
                15.5 + (32.0 + 6.0 * energy) * lift + stagger,
                zbase + 29.0 - lift * 3.0,
            )
        }
        Tunnel => {
            gate *= 0.72;
            let punch = match st {
                Show::Drop | Show::Buildup => 0.16,
                Show::High => 0.12,
                _ => 0.05,
            };
            let r = 8.5 * amp * width_var * (1.0 - punch + punch * beat_env);
            let th =
                idx as f32 / 18.0 * PI * 2.0 + dir * (local / period) * PI * 2.0 + seg as f32 * 0.7;
            let (sin_th, cos_th) = th.sin_cos();
            Vec3::new(cos_th * r * 1.75, 29.0 + sin_th * r * 0.55, zbase + 25.0)
        }
        CrossX => {
            let w = 24.0 * amp * width_var * (0.72 + 0.28 * (local / period * PI * 2.0).cos());
            Vec3::new(
                -u * (w + 30.0),
                34.0 + (1.0 - u.abs()) * 8.0,
                zbase + 23.0 + (1.0 - u.abs()) * 6.0,
            )
        }
        Parallel => {
            let floor_p = if st == Show::Drop { 0.69 } else { 0.78 };
            pulse = floor_p + (1.0 - floor_p) * beat_env;
            Vec3::new(
                u * 36.0 + dir * 0.8 * (local / period * PI * 2.0).sin(),
                20.5 + 4.5 * u.abs(),
                zbase + 33.0,
            )
        }
        Wave => {
            let w = (local / period * PI * 2.0) - pair as f32 * 1.05;
            let (sin_w, cos_w) = w.sin_cos();
            pulse = 0.80 + 0.30 * sin_w.max(0.0);
            Vec3::new(
                u.signum() * 10.0 + u * 29.0 * amp * width_var + dir * 4.0 * amp * sin_w,
                28.0 + 6.0 * cos_w,
                zbase + 24.0,
            )
        }
        Scan => {
            let off = dir * 16.0 * (local / period * PI * 2.0).cos();
            Vec3::new(u.signum() * 17.0 + u * 15.0 * width_var + 0.45 * off, 17.0, zbase + 24.0)
        }
    };
    LaserFigure {
        target,
        gate,
        pulse,
    }
}
fn laser_figure_at(
    st: Show,
    energy: f32,
    mt: f32,
    idx: usize,
    u: f32,
    pair: usize,
    pre: [(f32, f32, f32); 2],
) -> LaserFigure {
    let (len, morph, seq) = laser_segment(st);
    let seg = (mt / len).floor() as i64;
    let local = mt - seg as f32 * len;
    let pat = seq[seg.rem_euclid(seq.len() as i64) as usize];
    let cur = laser_pattern_figure(pat, st, energy, seg, local, idx, u, pair, pre[0]);
    if local <= len - morph {
        return cur;
    }
    let next_pat = seq[(seg + 1).rem_euclid(seq.len() as i64) as usize];
    let next = laser_pattern_figure(
        next_pat,
        st,
        energy,
        seg + 1,
        local - len,
        idx,
        u,
        pair,
        pre[1],
    );
    let k = smooth01(len - morph, len, local);
    LaserFigure {
        target: cur.target.lerp(next.target, k),
        gate: cur.gate + (next.gate - cur.gate) * k,
        pulse: cur.pulse + (next.pulse - cur.pulse) * k,
    }
}
fn extra_laser_figure(st: Show, energy: f32, mt: f32, idx: usize, seg: i64) -> LaserFigure {
    let pair = (idx - 18) / 2;
    let side = if LASER_POSITIONS[idx].x < 0.0 {
        -1.0
    } else {
        1.0
    };
    let active_pairs: &[usize] = match st {
        Show::Idle | Show::Low => &[0],
        Show::Breakdown => &[3],
        Show::Groove => &[0],
        Show::Buildup => &[0, 5],
        Show::High => &[0, 5],
        Show::Drop => &[5],
    };
    let rot = if matches!(st, Show::Groove | Show::High) {
        seg.rem_euclid(2) as usize
    } else {
        0
    };
    let gate = if active_pairs.iter().any(|&a| (a + rot) % 6 == pair) {
        1.0
    } else {
        0.0
    };
    let period = match st {
        Show::Drop | Show::Buildup => 4.0,
        Show::High => 8.0,
        Show::Groove => 16.0,
        _ => 32.0,
    };
    let ph = mt / period * PI * 2.0 + pair as f32 * 1.13;
    let (sin_ph, cos_ph) = ph.sin_cos();
    let amp = match st {
        Show::Drop => 1.0,
        Show::Buildup => 0.75 + energy * 0.35,
        Show::High => 0.9,
        Show::Groove => 0.75,
        _ => 0.55,
    };
    let target = match pair {
        5 => Vec3::new(
            side * (20.0 + 13.0 * amp * (0.5 + 0.5 * sin_ph)),
            34.0 + 14.0 * amp * (0.5 + 0.5 * cos_ph),
            -6.0 + 12.0 * sin_ph,
        ),
        3 | 4 => Vec3::new(
            -side * (6.0 + 16.0 * amp * (0.5 + 0.5 * cos_ph)),
            2.0 + 3.0 * (0.5 + 0.5 * sin_ph),
            6.0 + 14.0 * amp * (0.5 + 0.5 * sin_ph),
        ),
        _ => Vec3::new(
            -side * (10.0 + 18.0 * amp * (0.5 + 0.5 * sin_ph)),
            7.0 + 6.0 * amp * (0.5 + 0.5 * cos_ph),
            2.0 + 16.0 * amp * (0.5 + 0.5 * cos_ph),
        ),
    };
    LaserFigure {
        target,
        gate,
        pulse: 0.85,
    }
}
fn beams_and_lasers(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    mut beams: Query<(&BeamPivot, &mut Transform), Without<SkyFan>>,
    mut vol_beams: Query<(&VolBeam, &mut Visibility), Without<SkyFan>>,
    mut sky_fan: Query<
        (&SkyFan, &mut Transform, &mut Visibility),
        (Without<BeamPivot>, Without<VolBeam>),
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rig: ResMut<RigState>,
    mut beam_lit: ResMut<BeamLit>,
    mut beam_cache: Local<BeamCache>,
    mut sweep_clock: Local<beam_sweep_clock::Clock>,
    mut dj_motion: Local<crate::dj_control::Motion>,
    mut dialogue_motion: Local<beam_dialogue::Motion>,
    mut qa_flare: Local<Option<bool>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let mt = music.beat_total;
    let st = show_state(&music, &show);
    let energy = show.smooth_energy;
    let preset = &PRESETS[show.preset];
    let kick = kick_env(&music);
    let rig_k = if music.silence || music.silence_stage >= 2 {
        0.0
    } else if music.audio_detail.as_ref().is_some_and(|audio| audio.silence) {
        0.62
    } else {
        1.0
    };
    let kick_i = music.instruments.kick;
    let hat_i = music.instruments.hat;
    let (rate, spread, depth, sweep_amp, beam_k) = match st {
        Show::Idle => (0.06, 9.0, -4.0, 2.0, 0.42),
        Show::Low | Show::Breakdown => (0.125, 14.0, -1.0, 3.0, 0.60),
        Show::Groove => (0.25, 15.0, 2.0, 5.0, 0.84),
        Show::Buildup => (
            0.25 + energy * 0.55,
            17.0 + energy * 7.0,
            1.0 + energy * 5.0,
            4.0 + energy * 3.0,
            0.88 + energy * 0.62,
        ),
        Show::High => (0.50, 18.0, 6.0, 7.0, 1.32),
        Show::Drop => (0.50, 19.0, 8.0, 8.0, 1.58),
    };
    let master = show.master;
    let impact = show.impact;
    let tuning = crate::render_tuning::settings();
    let signature_motif = if tuning.skip_new_lighting {
        None
    } else {
        light_batch::signature(st, &music, &show)
    };
    // The chapter owns the sky, not the whole stage. Keep ground
    // beams and kick/snare/hats in time while allowing its sparks to read.
    let sky_active = rig.fireworks.display.active() || show.pending_fireworks;
    let sky_focus = rig.sky_balance.update(
        sky_active,
        music.resuming_view || music.silence_stage >= 2 || !music.playing,
        dt,
    );
    // Only support the ordinary visible moving heads; hero laser motifs,
    // sudden blackouts, actual impacts and sky chapters retain their exact look.
    let mut beam_spectrum = beam_spectral::Rows::default();
    if !tuning.skip_new_lighting && signature_motif.is_none() && !sky_active
        && architectural_accents::allowed(show.direction.holding, show.blackout, impact,
            music.drop_beats_remaining(), music.impact_edge)
    {
        for hit in music.micro_hits(t) {
            let c = hit.color();
            let linear = Color::srgb(c[0], c[1], c[2]).to_linear();
            beam_spectrum.push(hit.band, hit.pulse(), [linear.red, linear.green, linear.blue]);
        }
    }
    rig.beam_spectrum = beam_spectrum;
    // The DJ's real ColorFX/loop/FX/mix observations decorate the existing
    // moving heads only. They cannot fire a cue, add geometry or change audio.
    let dj_pose = dj_motion.update(music.control_detail, dt, mt,
        tuning.skip_new_lighting || signature_motif.is_some() || sky_active
            || show.direction.holding || impact > 0.15 || show.pre_drop > 0.70
            || show.direction.drop_active || show.blackout > 0.05
            || music.silence_stage > 0 || !music.playing,
        music.resuming_view);
    let spread = spread * dj_pose.spread;
    let sweep_amp = sweep_amp * dj_pose.spread;
    // Phrase-scale call and answer: preserved mirror-pair intensity budget;
    // hero motifs/pyro, drops, controls during transitions and paused audio
    // have precedence over this ordinary moving-head treatment.
    let dialogue_allowed = !tuning.skip_new_lighting && matches!(st, Show::Groove | Show::High)
            && signature_motif.is_none() && !sky_active && !show.character_manual
            && !show.direction.holding && !show.direction.drop_active && !show.direction.drop_edge
            && !music.resuming_view && !music.impact_edge && music.playing && !music.silence
            && music.silence_stage == 0 && impact < 0.10 && show.pre_drop < 0.20
            && show.blackout < 0.05 && (dj_pose.spread-1.0).abs()<0.04
            && dj_pose.accent<0.03 && dj_pose.loop_pulse<0.03 && dj_pose.mix<0.03;
    let dialogue = dialogue_motion.update(beam_dialogue::Dialogue::at(
        dialogue_allowed, show.direction.editorial_beat, kick_i, music.instruments.bass, show.snare_env, music.mid,
    ), dt, !dialogue_allowed);
    // QA only. No per-frame browser telemetry is produced in normal play.
    static TRACE_DIALOGUE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *TRACE_DIALOGUE.get_or_init(||crate::qa_value("dialogue").as_deref()==Some("trace")){
        info!("Beam dialogue trace allowed={} beat={:.3} balance={:.4} left={:.4} right={:.4} pan={:.4}",
            dialogue_allowed, show.direction.editorial_beat, dialogue.signed(),
            dialogue.gain(-1.,0), dialogue.gain(1.,0), dialogue.pan(1.,0));
    }
    let moving_wash_k = light_batch::moving_wash_gain(signature_motif);
    let beam_k = beam_k * master * (1.0 + impact) * moving_wash_k;
    let (field, accent) = field_colors(&show, &music, st);
    let rate = rate * preset.beam_rate;
    // Retain the same emitter budgets and anchored straight beam paths. Only
    // the existing continuous sweep clock gets a subtle character cadence.
    let rate=rate*if show.character_manual||signature_motif.is_some()||sky_active||show.direction.holding||show.direction.drop_edge{1.0}else{show.character.sweep_rate()};
    let sweep_angle = sweep_clock.update(mt, rate, music.playing, music.resuming_view);
    // Change the sweep cadence within the bar without multiplying the
    // absolute set clock by a new rate and teleporting the fixture heads.
    let beat_lilt = (show.direction.editorial_beat.rem_euclid(4.0) * PI / 4.0).sin();
    let phase_lilt = beat_lilt * match show.direction.rhythm {
        Rhythm::Steady => 0.0,
        Rhythm::Sparse => -0.55,
        Rhythm::Rolling => 0.65,
    };
    let flip = if st == Show::Drop {
        let cur = if music.bar().rem_euclid(2) == 1 {
            -1.0
        } else {
            1.0
        };
        let bar_phase = mt.rem_euclid(4.0);
        -cur + 2.0 * cur * smooth01(0.0, 0.6, bar_phase)
    } else {
        1.0
    };
    let color_k = (dt * 11.0).min(1.0);
    let (beam_density, beam_period) = match st {
        Show::Idle => (0.16, 16.0),
        Show::Low | Show::Breakdown => (0.22, 16.0),
        Show::Groove => (0.18, 8.0),
        Show::Buildup => (0.24, 4.0),
        Show::High => (0.20, 8.0),
        Show::Drop => (0.22, 4.0),
    };
    let rhythm_density: f32 = match show.direction.rhythm {
        Rhythm::Sparse => 0.78,
        Rhythm::Rolling if st == Show::Buildup => 1.12,
        _ => 1.0,
    };
    let beam_density = light_batch::moving_wash_density(signature_motif, (beam_density * rhythm_density).min(1.0));
    let mut beam_state: [([f32; 3], f32, Vec3, Vec3, u8); 36] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y, 0); 36];
    for (beam, mut tr) in &mut beams {
        let pos = tr.translation;
        let (u, pair, stagger, phase, slot) = match beam_cache.0.get(beam.idx).copied().flatten() {
            Some((px, row, u, pair, stagger, phase, slot)) if px == pos.x && row == beam.row => {
                (u, pair, stagger, phase, slot)
            }
            _ => {
                let u = match beam.row {
                    0 => pos.x / 30.0,
                    1 => pos.x / 34.0,
                    _ => pos.x / 33.0,
                }
                .clamp(-1.0, 1.0);
                let pair = (pos.x.abs() * 0.25).round();
                let stagger = hash01(pair * 13.7 + beam.row as f32 * 7.3) - 0.5;
                let phase = pair * 0.55 + beam.row as f32 * 1.7;
                let slot = (pair * 0.381_966 + beam.row as f32 * 0.618_034).fract();
                if beam.idx < 36 {
                    beam_cache.0[beam.idx] = Some((pos.x, beam.row, u, pair, stagger, phase, slot));
                }
                (u, pair, stagger, phase, slot)
            }
        };
        let _ = pair;
        let (sin_sweep, cos_sweep) = (sweep_angle + phase_lilt + phase).sin_cos();
        let sweep = sin_sweep * sweep_amp + (t * 0.30 + beam.phase).sin() * 1.2;
        let breathe = cos_sweep * 2.5;
        let mut target = match beam.row {
            0 => Vec3::new(
                flip * (u * spread * 1.12 + sweep * 0.5),
                1.2 + (stagger + 0.5) * 2.0,
                depth + stagger * 14.0 - u.abs() * 7.0 + breathe,
            ),
            1 => Vec3::new(
                flip * (u * spread * 1.0 + sweep * 0.7),
                2.2 + (stagger + 0.5) * 2.0,
                depth + 5.0 + stagger * 12.0 - u.abs() * 6.0 + breathe,
            ),
            _ => Vec3::new(
                u * spread * 0.95 + sweep * 0.6,
                30.0 + (stagger + 0.5) * 10.0,
                -4.0 + depth * 0.35 + stagger * 6.0,
            ),
        };
        if show.pre_drop > 0.0 {
            let center = Vec3::new(u * 6.0, 8.0 + stagger * 4.0, 4.0);
            target = target.lerp(center, show.pre_drop * 0.30);
        }
        target.x += dialogue.pan(u,beam.row);
        let dir = (target - pos).normalize();
        tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, dir);
        let grad = (u.abs() * 0.03 + music.hand.gradient(u)).clamp(0.0, 0.9);
        let mut c = mix(field, accent,
            (grad + dj_pose.accent + dj_pose.loop_pulse + dj_pose.mix * u.abs()).clamp(0.0,0.9));
        if crate::eclipse::active() && beam.row == 2 && pair as usize % 2 == 0 {
            c = mix([0.72, 0.82, 1.0], accent, grad);
        }
        if st == Show::Drop && beam.idx % 3 == 0 {
            c = mix(c, [1.0, 0.98, 0.95], kick * kick * kick * 0.05);
        }
        let gate = rotating_gate(slot, mt, beam_period, beam_density);
        let row_k = if beam.row == 2 && !matches!(st, Show::High | Show::Drop) {
            0.35
        } else {
            1.0
        };
        let k = beam_k * rig_k * gate * row_k * (0.78 + 0.30 * kick + 0.35 * kick_i)
            * sky_light_balance::ray_gain(sky_focus, dir.y) * dialogue.gain(u,beam.row);
        if beam.idx < 36 {
            beam_state[beam.idx] = (c, k, pos, dir, beam.row);
        }
    }
    for (vol, mut vis) in &mut vol_beams {
        let idx = vol.idx.min(35);
        let (c, k, _, _, row) = beam_state[idx];
        let ks = soft_k(k);
        let kn = (ks / 2.2).clamp(0.0, 1.0);
        let unit = smooth_state(
            &mut rig.beam_cone[idx],
            mix(c, [1.0, 0.98, 0.95], 0.04),
            ks * 2.0,
            0.45 + 0.55 * kn,
            color_k,
        );
        write_mat(&mut materials, &vol.mat, beam_spectrum.apply(row,rig.beam_cone[idx]));
        let mut contrib = BEAM_LAYER_HDR[2] * BEAM_LAYER_ALPHA[2] * unit;
        contrib = contrib.max(smooth_state(
            &mut rig.beam_lens[idx],
            mix(c, [1.0, 0.97, 0.92], 0.10),
            1.70 * ks,
            0.38,
            color_k,
        ));
        let lit = contrib > ADDITIVE_HIDE_EPS && !crate::render_tuning::settings().skip_volumes;
        set_vis(
            &mut vis,
            if lit {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
        beam_lit.0[idx] = lit;
    }
    {
        let sky_k = match st {
            Show::Idle => 0.24,
            Show::Low | Show::Breakdown => 0.34,
            Show::Groove => 0.62,
            Show::Buildup => 0.42 + energy * 0.24,
            Show::High => 0.82,
            Show::Drop => 0.95,
        } * master
            * rig_k
            * (0.94 + 0.08 * kick)
            * (1.0 + 0.25 * impact);
        let sky_k = if crate::eclipse::active() {
            sky_k * 3.25
        } else {
            sky_k
        };
        let contrib = smooth_state(&mut rig.sky_fan, [1.0, 1.0, 1.0],
            sky_k * sky_light_balance::sky_fan_gain(sky_focus), 1.0, color_k);
        for (fan, mut tr, mut vis) in &mut sky_fan {
            write_mat(&mut materials, &fan.mat, rig.sky_fan);
            let lit = contrib * 0.17 > ADDITIVE_HIDE_EPS;
            set_vis(
                &mut vis,
                if lit {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            );
            if lit {
                let sway = (mt * PI * 2.0 / 32.0).sin() * 0.019;
                let rot = Quat::from_rotation_z(sway);
                if (tr.rotation - rot).length_squared() > 1e-8 {
                    tr.rotation = rot;
                }
            }
        }
    }
    let mut spot_any = false;
    for idx in 0..36 {
        let (c, k, pos, dir, row) = beam_state[idx];
        let ks = soft_k(k);
        let kn = (ks / 2.2).clamp(0.0, 1.0);
        for kind in 0..2usize {
            let quad = idx * 2 + kind;
            if kind == 1 && row == 2 {
                rig.spot_corners[quad] = [Vec3::ZERO; 4];
                rig.spot_rgba[quad] = [0.0; 4];
                continue;
            }
            let target_y = if kind == 0 { 1.45 } else { 0.075 };
            let (hit, dist, elong) = if dir.y < -0.08 {
                let d = (target_y - pos.y) / dir.y;
                (pos + dir * d, d, (1.0 / (-dir.y)).clamp(1.0, 2.6))
            } else {
                (Vec3::new(pos.x, target_y, pos.z), 14.0, 1.0)
            };
            let edge = smooth01(46.0, 38.0, hit.x.abs()) * smooth01(40.0, 32.0, hit.z.abs());
            let dist_f = (26.0 / dist.max(1.0)).clamp(0.45, 1.25);
            let (radius, _) = BEAM_GEOM[(row as usize).min(2)];
            let spot_r = radius * (0.32 + dist * 0.016);
            let (center, rot_y, sx, sz) = if kind == 0 {
                let azimuth = dir.x.atan2(dir.z);
                let spin = (t * 0.35 + idx as f32 * 1.7).sin() * 0.6;
                smooth_state(
                    &mut rig.beam_spot[quad],
                    c,
                    0.55 * ks * dist_f,
                    SPOT_ALPHA * (0.50 + 0.50 * kn) * edge,
                    color_k,
                );
                (
                    Vec3::new(hit.x, target_y + 0.01, hit.z),
                    azimuth + spin,
                    spot_r * 2.0,
                    spot_r * 2.0 * elong,
                )
            } else {
                let len = spot_r * 2.6;
                smooth_state(
                    &mut rig.beam_spot[quad],
                    c,
                    0.35 * ks * dist_f,
                    STREAK_ALPHA * (0.50 + 0.50 * kn) * edge,
                    color_k,
                );
                (
                    Vec3::new(hit.x, target_y + 0.01, hit.z + len * 0.32),
                    0.0,
                    spot_r * 1.1,
                    len,
                )
            };
            if edge > 0.01 && k > 0.02 {
                spot_any = true;
                let rot = Quat::from_rotation_y(rot_y);
                for (i, (lx, lz)) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    .into_iter()
                    .enumerate()
                {
                    rig.spot_corners[quad][i] = center + rot * Vec3::new(lx * sx, 0.0, lz * sz);
                }
                let st_rgba = beam_spectrum.apply(row,rig.beam_spot[quad]);
                rig.spot_rgba[quad] = [
                    st_rgba[0] * 2.0,
                    st_rgba[1] * 2.0,
                    st_rgba[2] * 2.0,
                    st_rgba[3],
                ];
            } else {
                rig.spot_corners[quad] = [center; 4];
            }
        }
    }
    let (laser_k, env_floor) = match st {
        Show::Idle => (0.16, 0.88),
        Show::Low => (0.26, 0.85),
        Show::Breakdown => (0.38, 0.86),
        Show::Groove => (0.73, 0.79),
        Show::Buildup => (0.60 + energy * 0.38, 0.82 - energy * 0.14),
        Show::High => (0.88, 0.70),
        Show::Drop => (0.98, 0.66),
    };
    let since_impact = mt - show.impact_beat;
    let laser_mt = if !music.playing {
        t * 0.30
    } else if st == Show::Drop && (0.0..32.0).contains(&since_impact) {
        since_impact
    } else {
        mt
    };
    let (seg_len, _, patterns) = laser_segment(st);
    let laser_seg = (laser_mt / seg_len).floor() as i64;
    rig.vertical_lasers = music.playing
        && !music.silence
        && patterns[laser_seg.rem_euclid(patterns.len() as i64) as usize] == LaserPattern::Vertical;
    let phrase_k = match st {
        Show::Buildup => 0.90 + 0.10 * laser_seg.rem_euclid(4) as f32,
        Show::Drop => match laser_seg.rem_euclid(4) {
            0 => 1.05,
            3 => 1.12,
            _ => 1.0,
        },
        _ => 1.0,
    };
    let env = env_floor + (1.0 - env_floor) * kick.powf(1.3);
    let hat_k = 1.0 + 0.14 * (hat_i - 0.30);
    let laser_k = laser_k
        * preset.laser_k
        * master
        * (1.0 + 0.7 * impact)
        * phrase_k
        * env
        * (0.90 + 0.25 * kick_i)
        * hat_k
        * music.hand.eq_high_k();
    // Keep the existing color story; cool near-white highlights make thin
    // lines readable without turning the entire wash white.
    let laser_field = mix(field, [0.22, 0.59, 0.84], 0.15);
    let laser_edge = mix(accent, [0.74, 0.88, 1.0], 0.28);
    let mut laser_state: [([f32; 3], f32, Vec3, Vec3); LASER_COUNT] =
        [([0.0; 3], 0.0, Vec3::ZERO, Vec3::NEG_Y); LASER_COUNT];
    let laser_local = laser_mt - laser_seg as f32 * seg_len;
    let laser_pre: [(f32, f32, f32); 2] = std::array::from_fn(|j| {
        let seg = laser_seg + j as i64;
        let local = laser_local - j as f32 * seg_len;
        (
            0.92 + 0.16 * hash01(seg as f32 * 3.71 + 1.3),
            depth - 5.0 + (hash01(seg as f32 * 7.13 + 4.1) - 0.5) * 4.0,
            (-local.rem_euclid(1.0) * 5.5).exp(),
        )
    });
    let qa_flare =
        *qa_flare.get_or_insert_with(|| crate::qa_value("laser").as_deref() == Some("flare"));
    for (idx, &pos) in LASER_POSITIONS.iter().enumerate() {
        let u = (pos.x / 34.0).clamp(-1.0, 1.0);
        let pair = if idx < 18 {
            idx.min(17 - idx)
        } else {
            (idx - 18) / 2
        };
        let fig = if idx < 18 {
            laser_figure_at(st, energy, laser_mt, idx, u, pair, laser_pre)
        } else {
            extra_laser_figure(st, energy, laser_mt, idx, laser_seg)
        };
        let mut target = fig.target;
        if show.pre_drop > 0.0 {
            target = target.lerp(
                Vec3::new(u * 8.5, 36.0, 26.0),
                show.pre_drop * 0.58,
            );
        }
        let mut target = target;
        let mut fig_gate = fig.gate;
        if qa_flare && idx == 8 {
            target = show.cam_pos + Vec3::new(0.4, 0.2, 0.0);
            fig_gate = 1.0;
        }
        let dir = (target - pos).normalize();
        let accent_k = match st {
            Show::Drop if laser_seg.rem_euclid(4) == 3 => match pair {
                0 => 1.0,
                1 => 0.35,
                _ => 0.0,
            },
            Show::Buildup if laser_seg.rem_euclid(4) == 3 && pair == 0 => 0.55,
            Show::High if laser_seg.rem_euclid(2) == 1 && pair == 0 => 0.60,
            _ => 0.0,
        };
        let c = mix(
            laser_field,
            laser_edge,
            (0.20 + music.hand.gradient(u) * 0.34 + accent_k * 0.40).clamp(0.0, 1.0),
        );
        let bank_k = if idx < 18 { 1.0 } else { 0.25 };
        let motif_gain = light_batch::base_signature_gain(signature_motif, pair, idx < 18);
        let k = laser_k * motif_gain * rig_k * fig_gate * fig.pulse * bank_k
            * sky_light_balance::ray_gain(sky_focus, dir.y);
        let ks = soft_k(k);
        let kn = ks.clamp(0.0, 1.4);
        smooth_state(
            &mut rig.laser_ref[idx],
            mix(c, [1.0, 1.0, 1.0], 0.18),
            ks * 2.4,
            kn,
            color_k,
        );
        laser_state[idx] = (c, k, pos, dir);
    }
    rig.laser_state = laser_state;
    rig.beat_lights = if tuning.skip_new_lighting {
        [light_batch::CueRay::OFF; light_batch::EXTRA_COUNT]
    } else {
        light_batch::choreograph(
            st,
            &music,
            &show,
            field,
            accent,
            tuning.skip_volumes,
            signature_motif,
            sky_active||sky_focus>0.0,
            t,
        )
    };
    // Ordinary upward accent rays follow the same contrast curve.
    // The four micro slots (fast transients in all bands) and audience
    // washes remain exactly unmodified, including on the drop.
    if sky_focus > 0.0 {
        for ray in &mut rig.beat_lights[..light_batch::BEAT_RAY_COUNT] {
            if ray.strength > 0.0 {
                let dy=(ray.end-ray.origin).normalize_or_zero().y;
                ray.strength *= sky_light_balance::ray_gain(sky_focus, dy);
            }
        }
    }
    for idx in 0..light_batch::WASH_COUNT {
        let ray = rig.beat_lights[light_batch::BEAT_RAY_COUNT + idx];
        let slot = SPOT_QUAD_WASH + idx;
        if ray.strength > 0.005 {
            let x = Vec3::X * ray.width * 1.75;
            let z = Vec3::Z * ray.width * 1.20;
            let hit = ray.end + Vec3::Y * 0.025;
            rig.spot_corners[slot] = [hit - x - z, hit + x - z, hit + x + z, hit - x + z];
            rig.spot_rgba[slot] = [
                ray.tint[0],
                ray.tint[1],
                ray.tint[2],
                (ray.strength * 0.10).min(0.23),
            ];
            spot_any = true;
        } else {
            rig.spot_corners[slot] = [Vec3::ZERO; 4];
            rig.spot_rgba[slot] = [0.0; 4];
        }
    }
    rig.spot_beams_any = spot_any;
}
fn led_chase_and_blinders(
    time: Res<Time>,
    music: Res<Music>,
    show: Res<LightShow>,
    leds: Query<&LedPulseMat>,
    projection: Res<crate::stage_projection::StageProjection>,
    blinders: Query<&BlinderMat>,
    mut wash: Query<(&WashLight, &mut PointLight)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut rig: ResMut<RigState>,
) {
    let dt = time.delta_secs().min(0.05);
    let st = show_state(&music, &show);
    let energy = show.smooth_energy;
    let preset = &PRESETS[show.preset];
    let kick = kick_env(&music);
    let mt = music.beat_total;
    let subdiv = match st {
        Show::Breakdown | Show::Low | Show::Idle => preset.chase_subdiv * 0.5,
        Show::Drop => preset.chase_subdiv * 2.0,
        _ => preset.chase_subdiv,
    };
    let chase_k = match st {
        Show::Idle => 0.30,
        Show::Low | Show::Breakdown => 0.45,
        Show::Groove => 0.75,
        Show::Buildup => 0.70 + energy * 0.40,
        Show::High => 1.00,
        Show::Drop => 1.25,
    };
    let master = show.master;
    let impact = show.impact;
    let chase_k = chase_k * master * (1.0 + 0.6 * impact);
    let (field, accent) = field_colors(&show, &music, st);
    let chase_mt = music.chase_beat + show.chase_offset;
    let bass_i = music.instruments.bass;
    let eq_low_k = music.hand.eq_low_k();
    let mut micro_banks=architectural_accents::Banks::default();
    if architectural_accents::allowed(show.direction.holding,show.blackout,impact,
        music.drop_beats_remaining(),music.impact_edge) {
        for hit in music.micro_hits(time.elapsed_secs()) {
            micro_banks.push(hit.slot(),hit.pulse(),hit.color(),hit.roll());
        }
    }
    let micro_active=micro_banks.any();
    for led in &leds {
        let wave = led_chase_phase::wave(chase_mt * subdiv - led.order * 0.25);
        let (target, uv_y): (LinearRgba, Option<f32>) = match led.kind {
            0 => {
                let c = if (led.order as usize) % 7 == 6 {
                    accent
                } else {
                    field
                };
                let k = (0.35 + 1.4 * wave) * chase_k
                    + 0.25 * kick * master
                    + 0.80 * show.snare_env * master;
                let original = emissive(c, k);
                let mapped = projection.trim(led.order, [original.red,original.green,original.blue]);
                (LinearRgba::new(mapped[0],mapped[1],mapped[2],original.alpha), None)
            }
            1 => {
                let uv_y = led_chase_phase::cycle(chase_mt * subdiv * 0.25 + led.order * 0.13);
                let c = mix([1.0, 1.0, 1.0], field, 0.82);
                let k = (0.50 + 0.55 * wave)
                    * chase_k
                    * (0.65 + 0.75 * bass_i)
                    * eq_low_k.clamp(0.15, 1.20);
                (emissive(c, 0.28 * k), Some(uv_y))
            }
            crate::stage_projection::MAPPED_WING_KIND => {
                // Actual atlas panel: neutral gain and fixed tile UV.
                let k = crate::stage_projection::wing_gain(wave, chase_k, bass_i, eq_low_k);
                (emissive([1.0;3], k), None)
            }
            _ => {
                let c = if music.beat_in_bar() == 3 {
                    accent
                } else {
                    field
                };
                let k = 0.55 * master + 1.7 * kick * chase_k;
                (emissive(c, k), None)
            }
        };
        // One color change in the same material update that already
        // drives the chase. Keep the static booth strip and central bank
        // untouched, and preserve the existing emissive guard.
        let target=if micro_active {
            let c=micro_banks.apply(crate::stage_projection::micro_bank_kind(led.kind),led.order,[target.red,target.green,target.blue]);
            let c=if led.kind==crate::stage_projection::MAPPED_WING_KIND{crate::stage_projection::wing_micro(c)}else{c};
            LinearRgba::new(c[0],c[1],c[2],target.alpha)
        }else{target};
        if let Some(m) = materials.get(&led.mat) {
            let cur = m.base_color.to_linear();
            let delta = (target.red - cur.red)
                .abs()
                .max((target.green - cur.green).abs())
                .max((target.blue - cur.blue).abs());
            let uv_delta = uv_y
                .map(|y| led_chase_phase::distance(y,m.uv_transform.translation.y))
                .unwrap_or(0.0);
            if delta > 0.0015 || uv_delta > 0.0005 {
                if let Some(mut m) = crate::material_stream::animated_uniform_mut(&mut materials, &led.mat) {
                    m.base_color =
                        Color::linear_rgba(target.red, target.green, target.blue, target.alpha);
                    if let Some(y) = uv_y {
                        m.uv_transform.translation.y = y;
                    }
                }
            }
        }
    }
    let strobe_on = mt < show.strobe_until_beat && music.playing && !music.silence;
    let strobe_wave = if strobe_on && (mt * 2.0).fract() < 0.5 {
        1.0
    } else {
        0.0
    };
    let blinder_base = match st {
        Show::Idle => 0.18,
        Show::Low | Show::Breakdown => 0.33,
        Show::Groove => 0.70,
        Show::Buildup => 0.65 + energy * 0.60,
        Show::High => 1.00,
        Show::Drop => 1.35,
    };
    let mut blinder_state: [(f32, [f32; 3]); 40] = [(0.0, [1.0, 0.96, 0.90]); 40];
    for b in &blinders {
        let alt = if matches!(st, Show::Groove | Show::Buildup | Show::High | Show::Drop)
            && (b.idx + music.beat_in_bar() as usize) % 2 == 1
        {
            0.15
        } else {
            1.0
        };
        let mut k = blinder_base
            * alt
            * (0.08 + 0.85 * kick.powf(1.8) + 0.65 * music.instruments.kick.powf(1.5))
            * master
            * eq_low_k.clamp(0.20, 1.15);
        if strobe_on {
            k = if strobe_wave > 0.0 {
                2.4 * preset.strobe_k * master
            } else {
                0.05
            };
        }
        k += 1.6 * impact * show.silence_k;
        let c = if st == Show::Breakdown || st == Show::Low {
            mix([1.0, 0.92, 0.80], field, 0.45)
        } else {
            [1.0, 0.96, 0.90]
        };
        set_emissive(&mut materials, &b.mat, emissive(c, k));
        if b.idx < 40 {
            blinder_state[b.idx] = (k, c);
        }
    }
    {
        let lerp_k = (dt * 18.0).min(1.0);
        let combined = 1.0 - (1.0 - lerp_k).powi(2);
        let mut halo_any = false;
        let mut halo_contrib = [0.0f32; 40];
        for idx in 0..40 {
            let (k, c) = blinder_state[idx];
            halo_contrib[idx] = smooth_state(
                &mut rig.halo[idx],
                c,
                0.30 * k,
                (0.045 * k).min(0.11),
                combined,
            );
            if rig.halo_ready[idx] && halo_contrib[idx] > ADDITIVE_HIDE_EPS {
                halo_any = true;
            }
        }
        if halo_any || rig.halo_dirty || !rig.halo_collapsed {
            if let Some(handle) = rig.halo_mesh.clone() {
                if let Some((pos, color)) = dyn_pos_color(&mut meshes, &handle) {
                    for idx in 0..40 {
                        let lit = rig.halo_ready[idx] && halo_contrib[idx] > ADDITIVE_HIDE_EPS;
                        let st_rgba = rig.halo[idx];
                        let rgba = [
                            st_rgba[0] * 2.0,
                            st_rgba[1] * 2.0,
                            st_rgba[2] * 2.0,
                            st_rgba[3],
                        ];
                        for q in 0..2 {
                            let slot = idx * 2 + q;
                            let corners = if lit {
                                [
                                    Vec3::from_array(rig.halo_corners[slot][0]),
                                    Vec3::from_array(rig.halo_corners[slot][1]),
                                    Vec3::from_array(rig.halo_corners[slot][2]),
                                    Vec3::from_array(rig.halo_corners[slot][3]),
                                ]
                            } else {
                                [Vec3::from_array(rig.halo_center[slot]); 4]
                            };
                            write_quad(pos, color, slot, corners, rgba);
                        }
                    }
                }
            }
            rig.halo_dirty = false;
            rig.halo_collapsed = !halo_any;
        }
    }
    let wash_base = match st {
        Show::Idle => 0.11,
        Show::Low | Show::Breakdown => 0.18,
        Show::Groove => 0.38,
        Show::Buildup => 0.36 + energy * 0.26,
        Show::High => 0.54,
        Show::Drop => 0.72,
    };
    let washes = &rig.beat_lights[light_batch::BEAT_RAY_COUNT..light_batch::MICRO_START];
    let wash_punch = std::array::from_fn::<_, 2, _>(|side| {
        washes
            .iter()
            .skip(side)
            .step_by(2)
            .map(|r| r.strength)
            .fold(0.0, f32::max)
    });
    for (w, mut light) in &mut wash {
        let base_mix: f32 = match w.idx {
            1 => 0.18,
            5 | 6 => 0.35,
            _ => 0.0,
        };
        let wash_u = match w.idx {
            0 | 3 | 5 => -0.7,
            2 | 4 | 6 => 0.7,
            _ => 0.0,
        };
        let c = mix(
            field,
            accent,
            (base_mix + music.hand.gradient(wash_u)).clamp(0.0, 0.9),
        );
        let beam_punch = if wash_u < 0.0 {
            wash_punch[0]
        } else if wash_u > 0.0 {
            wash_punch[1]
        } else {
            0.5 * (wash_punch[0] + wash_punch[1])
        };
        let c = mix(c, [1.0, 0.90, 0.78], (beam_punch * 0.26).min(0.37));
        let target = Color::srgb(c[0], c[1], c[2]);
        light.color = target;
        let blinder_boost = match st {
            Show::Drop | Show::High => kick * 0.18 + music.instruments.kick * 0.12,
            Show::Buildup => kick * 0.10 + music.instruments.kick * 0.07,
            _ => kick * 0.05 + music.instruments.kick * 0.03,
        };
        let strobe_boost = if strobe_on { strobe_wave * 0.18 } else { 0.0 };
        let crowd_gain = match w.idx {
            3 | 4 => 0.42,
            5 | 6 => 0.30,
            _ => 0.28,
        };
        let wash_k = crowd_gain;
        light.intensity = w.base_intensity
            * wash_k
            * master
            * (wash_base + 0.07 * energy.powf(1.3) + blinder_boost + strobe_boost + 0.4 * impact)
            + w.base_intensity * crowd_gain * beam_punch * 0.16;
    }
    let t = time.elapsed_secs();
    let haze_k = match st {
        Show::Breakdown | Show::Low => 1.15,
        Show::Drop | Show::High => 0.85,
        Show::Groove | Show::Buildup => 0.80,
        Show::Idle => 0.70,
    };
    let mut ambient_any = false;
    for idx in 0..2 {
        let c = if idx == 0 {
            field
        } else {
            mix(field, accent, 0.45)
        };
        let contrib = smooth_state(
            &mut rig.pool[idx],
            c,
            (0.18 + 0.16 * energy + 0.06 * kick + 0.08 * bass_i + 0.25 * impact) * master,
            (0.016 + 0.016 * energy + 0.008 * kick) * master,
            (dt * 7.0).min(1.0),
        );
        let center = Vec3::new(if idx == 0 { -14.0 } else { 14.0 }, 0.095, -4.0);
        if contrib > ADDITIVE_HIDE_EPS {
            ambient_any = true;
            for (i, (lx, lz)) in [(-16.0, -9.5), (16.0, -9.5), (16.0, 9.5), (-16.0, 9.5)]
                .into_iter()
                .enumerate()
            {
                rig.spot_corners[SPOT_QUAD_POOL + idx][i] = center + Vec3::new(lx, 0.0, lz);
            }
            let st_rgba = rig.pool[idx];
            rig.spot_rgba[SPOT_QUAD_POOL + idx] = [
                st_rgba[0] * 2.0,
                st_rgba[1] * 2.0,
                st_rgba[2] * 2.0,
                st_rgba[3],
            ];
        } else {
            rig.spot_corners[SPOT_QUAD_POOL + idx] = [center; 4];
        }
    }
    for (idx, (y, w, d)) in [
        (3.4f32, 42.0f32, 27.0f32),
        (6.5, 50.0, 32.0),
        (10.0, 58.0, 36.0),
    ]
    .into_iter()
    .enumerate()
    {
        let cx = (t * 0.021 + idx as f32 * 2.4).sin() * 5.0;
        let c = mix(field, [0.55, 0.62, 0.80], 0.38);
        let contrib = smooth_state(
            &mut rig.haze[idx],
            c,
            (0.16 + 0.16 * energy + 0.22 * impact) * master,
            0.013 * haze_k * (0.60 + 0.40 * energy) * master,
            (dt * 5.0).min(1.0),
        );
        let center = Vec3::new(cx, y + 0.01, -2.0);
        if contrib > ADDITIVE_HIDE_EPS {
            ambient_any = true;
            for (i, (lx, lz)) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                .into_iter()
                .enumerate()
            {
                rig.spot_corners[SPOT_QUAD_POOL + 2 + idx][i] =
                    center + Vec3::new(lx * w, 0.0, lz * d);
            }
            let st_rgba = rig.haze[idx];
            rig.spot_rgba[SPOT_QUAD_POOL + 2 + idx] = [
                st_rgba[0] * 2.0,
                st_rgba[1] * 2.0,
                st_rgba[2] * 2.0,
                st_rgba[3],
            ];
        } else {
            rig.spot_corners[SPOT_QUAD_POOL + 2 + idx] = [center; 4];
        }
    }
    let co2_boost = if music.beat_total < show.co2_until_beat && music.playing {
        1.8
    } else {
        1.0
    };
    let card_alpha = match st {
        Show::Breakdown | Show::Low => 0.030,
        Show::Drop => 0.024,
        Show::High | Show::Buildup => 0.022,
        Show::Groove => 0.032,
        Show::Idle => 0.014,
    } * haze_k
        * master;
    let cards: [(Vec3, Vec3, f32, f32); 6] = [
        (Vec3::new(0.0, 8.0, -16.0), Vec3::X, 78.0, 17.0),
        (Vec3::new(0.0, 7.5, -6.0), Vec3::X, 74.0, 16.0),
        (Vec3::new(0.0, 7.0, 4.0), Vec3::X, 70.0, 15.0),
        (Vec3::new(0.0, 6.5, 14.0), Vec3::X, 66.0, 14.0),
        (Vec3::new(-34.0, 7.5, 0.0), Vec3::Z, 58.0, 16.0),
        (Vec3::new(34.0, 7.5, 0.0), Vec3::Z, 58.0, 16.0),
    ];
    for (idx, (center, axis, w, h)) in cards.into_iter().enumerate() {
        let drift = (t * 0.03 + idx as f32 * 1.7).sin() * 2.5;
        let center = center + axis * drift;
        let c = mix(field, [0.60, 0.68, 0.85], 0.30);
        let boost = if idx == 0 { co2_boost } else { 1.0 };
        let contrib = smooth_state(
            &mut rig.haze_card[idx],
            c,
            (0.45 + 0.25 * energy + 0.35 * impact) * master * boost,
            card_alpha * boost,
            (dt * 5.0).min(1.0),
        );
        let quad = SPOT_QUAD_HAZE_CARD + idx;
        if contrib > ADDITIVE_HIDE_EPS {
            ambient_any = true;
            for (i, (lx, ly)) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                .into_iter()
                .enumerate()
            {
                rig.spot_corners[quad][i] = center + axis * (lx * w) + Vec3::Y * (ly * h);
            }
            let st_rgba = rig.haze_card[idx];
            rig.spot_rgba[quad] = [
                st_rgba[0] * 2.0,
                st_rgba[1] * 2.0,
                st_rgba[2] * 2.0,
                st_rgba[3],
            ];
        } else {
            rig.spot_corners[quad] = [center; 4];
        }
    }
    rig.spot_ambient_any = ambient_any;
    let spot_any = rig.spot_beams_any || rig.spot_ambient_any;
    if spot_any || !rig.spot_collapsed {
        if let Some(handle) = rig.spot_mesh.clone() {
            if let Some((pos, color)) = dyn_pos_color(&mut meshes, &handle) {
                for quad in 0..SPOT_QUADS {
                    write_quad(
                        pos,
                        color,
                        quad,
                        rig.spot_corners[quad],
                        rig.spot_rgba[quad],
                    );
                }
            }
        }
        rig.spot_collapsed = !spot_any;
    }
    rig.spot_beams_any = false;
    rig.spot_ambient_any = false;
} // stage_glow is the sole writer of the screen material after Update.
fn fx_particles(
    time: Res<Time>,
    music: Res<Music>,
    field_colors: Res<FieldColors>,
    mut show: ResMut<LightShow>,
    mut rig: ResMut<RigState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut flame_lights: Query<(&FlameLight, &mut PointLight)>,
    mut sky_fx: Query<&mut Visibility, With<fireworks_render::FireworksVisual>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let qa_flame = crate::qa_value("flame").as_deref() == Some("1");
    let flame_left = show.flame_until_beat - music.beat_total;
    let flame_env = if qa_flame {
        0.92
    } else if flame_left > 0.0 && music.playing && !music.silence {
        let age = 1.5 - flame_left;
        (age / 0.12).min(1.0) * (flame_left / 1.5).clamp(0.0, 1.0).powf(0.55)
    } else {
        0.0
    };
    let flame_active = flame_env > 0.01;
    if flame_active || rig.flame_was_active {
        if let Some(handle) = rig.flame_mesh.clone() {
            if let Some((pos, color)) = dyn_pos_color(&mut meshes, &handle) {
                for (jet, (origin, dir, height)) in FLAME_JETS.into_iter().enumerate() {
                    let dir = dir.normalize();
                    let side = Vec3::Y.cross(dir).normalize_or_zero();
                    let side = if side.length_squared() < 0.01 {
                        Vec3::X
                    } else {
                        side
                    };
                    let fwd = dir.cross(side).normalize();
                    let stagger = ((jet as f32 - 2.5).abs() * 0.025).min(0.14);
                    let env = (flame_env * 1.18 - stagger).clamp(0.0, 1.0);
                    for layer in 0..3 {
                        let base = (jet * 3 + layer) * FLAME_VERTS;
                        let (rscale, ascale) = [(1.0, 0.34), (0.62, 0.52), (0.34, 0.78)][layer];
                        for ring in 0..FLAME_RINGS {
                            let h = ring as f32 / (FLAME_RINGS - 1) as f32;
                            let sway = (t * 13.0 + jet as f32 * 2.7 + h * 7.0).sin() * 0.55 * h * h
                                + (t * 23.0 + jet as f32 * 1.3 + h * 11.0).sin() * 0.28 * h;
                            let center = origin
                                + dir * (height * env * h)
                                + side * sway
                                + fwd * ((t * 17.0 + jet as f32 + h * 9.0).cos() * 0.35 * h * h);
                            let radius = (0.92
                                * (1.0 - h * 0.72)
                                * (0.35 + 0.65 * (h * PI).sin().max(0.15)))
                                * rscale
                                * env;
                            let c = if layer == 2 && h < 0.35 {
                                [3.0, 1.9, 0.65]
                            } else if h < 0.30 {
                                [3.0, 1.85, 0.55]
                            } else if h < 0.65 {
                                [2.7, 1.05, 0.18]
                            } else {
                                [2.1, 0.42, 0.06]
                            };
                            let alpha = ascale * env * (1.0 - h * 0.82);
                            for seg in 0..=FLAME_SEG {
                                let a = seg as f32 / FLAME_SEG as f32 * PI * 2.0;
                                let wob = 1.0
                                    + (t * 19.0 + a * 3.0 + jet as f32 + h * 8.0).sin() * 0.16 * h;
                                let p = center + (side * a.cos() + fwd * a.sin()) * radius * wob;
                                let idx = base + ring * (FLAME_SEG + 1) + seg;
                                pos[idx] = if env > 0.01 {
                                    p.to_array()
                                } else {
                                    [0.0, -10.0, 0.0]
                                };
                                color[idx] = [c[0], c[1], c[2], alpha];
                            }
                        }
                        let tip = origin
                            + dir * (height * env * 1.08)
                            + side * ((t * 15.0 + jet as f32 * 2.0).sin() * 0.8);
                        pos[base + FLAME_VERTS - 1] = if env > 0.01 {
                            tip.to_array()
                        } else {
                            [0.0, -10.0, 0.0]
                        };
                        color[base + FLAME_VERTS - 1] = [1.9, 0.36, 0.05, 0.10 * env];
                    }
                }
            }
        }
        rig.flame_was_active = flame_active;
    }
    let flame_bounce = flame_env * (1.0 + (t * 17.0).sin() * 0.08);
    for (source, mut light) in &mut flame_lights {
        let intensity = source.peak_lumens * flame_bounce;
        if (light.intensity - intensity).abs() > 0.01 {
            light.intensity = intensity;
        }
    }
    if show.pending_confetti {
        show.pending_confetti = false;
        let cannons = [-20.0f32, -8.0, 8.0, 20.0];
        let mut ci = 0usize;
        for p in rig.confetti.iter_mut() {
            if p.life > 0.0 {
                continue;
            }
            let cx = cannons[ci % 4];
            ci += 1;
            p.pos = Vec3::new(cx + show.range(-0.6, 0.6), 3.4, -20.5);
            p.vel = Vec3::new(
                show.range(-2.6, 2.6),
                show.range(9.5, 14.5),
                show.range(3.5, 8.5),
            );
            p.max_life = show.range(2.8, 4.2);
            p.life = p.max_life;
            p.spin = Vec3::new(
                show.range(-7.0, 7.0),
                show.range(-7.0, 7.0),
                show.range(-7.0, 7.0),
            );
        }
    }
    // Real, uninterrupted high-energy cues can start a sky chapter.
    // The rendered flight and burst evolve independently of subsequent beats.
    let cue = std::mem::take(&mut show.pending_fireworks);
    if let Some(handle) = rig.spark_mesh.clone() {
        let active = rig.fireworks.render(&mut meshes, &handle, show.cam_pos, &music, cue, dt);
        let desired = if active { Visibility::Visible } else { Visibility::Hidden };
        for mut v in &mut sky_fx { if *v != desired { *v = desired; } }
    }
    let mut confetti_active = false;
    for p in rig.confetti.iter_mut() {
        if p.life <= 0.0 {
            continue;
        }
        p.life -= dt;
        if p.life <= 0.0 {
            p.pos.y = -10.0;
            continue;
        }
        confetti_active = true;
        p.vel.y -= 4.2 * dt;
        p.vel.x += (t * 5.0 + p.phase).sin() * dt * 2.4;
        p.vel *= 1.0 - dt * 0.55;
        p.pos += p.vel * dt;
        if p.pos.y < 0.05 {
            p.life = p.life.min(0.25);
            p.pos.y = 0.05;
        }
    }
    if confetti_active || rig.confetti_was_active {
        if let Some(handle) = rig.confetti_mesh.clone() {
            if let Some(mut mesh) = meshes.get_mut(&handle) {
                let (mut pos, mut normal) = (None, None);
                for (attr, values) in mesh.attributes_mut() {
                    if let VertexAttributeValues::Float32x3(v) = values {
                        if attr.name == Mesh::ATTRIBUTE_POSITION.name {
                            pos = Some(v);
                        } else if attr.name == Mesh::ATTRIBUTE_NORMAL.name {
                            normal = Some(v);
                        }
                    }
                }
                if let (Some(pos), Some(normal)) = (pos, normal) {
                    for (i, p) in rig.confetti.iter().enumerate() {
                        let base = i * 4;
                        if p.life <= 0.0 {
                            for j in 0..4 {
                                pos[base + j] = [0.0, -10.0, 0.0];
                            }
                            continue;
                        }
                        let rot = Quat::from_euler(
                            EulerRot::XYZ,
                            t * p.spin.x + p.phase,
                            t * p.spin.y,
                            t * p.spin.z,
                        );
                        let n = (rot * Vec3::Y).to_array();
                        for (j, (lx, lz)) in [
                            (-0.075, -0.05),
                            (0.075, -0.05),
                            (0.075, 0.05),
                            (-0.075, 0.05),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            pos[base + j] = (p.pos + rot * Vec3::new(lx, 0.0, lz)).to_array();
                            normal[base + j] = n;
                        }
                    }
                }
            }
        }
        rig.confetti_was_active = confetti_active;
    }
    let qa_co2 = crate::qa_value("co2").as_deref() == Some("1");
    let co2_left = show.co2_until_beat - music.beat_total;
    let co2_env = if qa_co2 {
        0.88
    } else if co2_left > 0.0 && music.playing && !music.silence {
        let total = 2.0;
        let age = total - co2_left;
        (age / 0.3).min(1.0) * (co2_left / total).clamp(0.0, 1.0).powf(0.6)
    } else {
        0.0
    };
    let co2_active = co2_env > 0.01;
    if co2_active || rig.co2_was_active {
        let field = field_colors.field;
        let cloud = mix([0.92, 0.97, 1.10], field, 0.28);
        let lin = Color::srgb(field[0], field[1], field[2]).to_linear();
        let glow = [lin.red * 1.9, lin.green * 1.9, lin.blue * 1.9];
        let cam_right = show.cam_fwd.cross(Vec3::Y).normalize_or_zero();
        let cam_right = if cam_right.length_squared() < 0.01 {
            Vec3::X
        } else {
            cam_right
        };
        let cam_up = cam_right.cross(show.cam_fwd).normalize_or_zero();
        for (handle, inner) in [
            (rig.co2_mesh.clone(), false),
            (rig.co2_glow_mesh.clone(), true),
        ] {
            let Some(handle) = handle else { continue };
            if let Some((pos, color)) = dyn_pos_color(&mut meshes, &handle) {
                for (idx, x) in CO2_X.into_iter().enumerate() {
                    let stagger = ((idx as f32 - 3.5).abs() * 0.05).min(0.20);
                    let env = (co2_env * 1.25 - stagger).clamp(0.0, 1.0);
                    let base = idx * 24;
                    if env <= 0.01 {
                        for j in 0..24 {
                            pos[base + j] = [x, 2.6, -20.0];
                            color[base + j] = [1.0, 1.0, 1.0, 0.0];
                        }
                    } else if inner {
                        let center = Vec3::new(x, 2.6 + env * 3.4, -20.0);
                        co2_cone_write(
                            &mut pos[base..base + 24],
                            &mut color[base..base + 24],
                            center,
                            env * 0.62,
                            env * 0.15,
                            glow,
                            cam_right,
                            cam_up,
                            t,
                            idx as f32 * 1.71,
                        );
                    } else {
                        let center = Vec3::new(x, 2.6 + env * 5.0, -20.0);
                        co2_cone_write(
                            &mut pos[base..base + 24],
                            &mut color[base..base + 24],
                            center,
                            env,
                            env * 0.20,
                            cloud,
                            cam_right,
                            cam_up,
                            t,
                            idx as f32 * 1.71,
                        );
                    }
                }
            }
        }
        rig.co2_was_active = co2_active;
    }
}
struct Shot {
    name: &'static str,
    from_pos: Vec3,
    to_pos: Vec3,
    from_look: Vec3,
    to_look: Vec3,
    move_beats: f32,
    drift: f32,
}
const fn shot(
    name: &'static str,
    from_pos: Vec3,
    to_pos: Vec3,
    from_look: Vec3,
    to_look: Vec3,
    move_beats: f32,
    drift: f32,
) -> Shot {
    Shot {
        name,
        from_pos,
        to_pos,
        from_look,
        to_look,
        move_beats,
        drift,
    }
}
const SHOT_FRONTAL: usize = 0;
const SHOT_CABINE: usize = 3;
const SHOT_AEREA: usize = 5;
const SHOT_PISTA_BAIXA: usize = 6;
const SHOT_CRANE: usize = 8;
const SHOT_CABINE_OMBRO: usize = 10;
const SHOT_AEREO_CALMO: usize = 11;
const SHOT_DRONE_WIDE: usize = 12;
const SHOT_DRONE_LATERAL: usize = 13;
const SHOT_CELULARES: usize = 14;
const SHOT_FPV: usize = 18;
const SHOTS: &[Shot] = &[
    shot(
        "frontal monumental",
        Vec3::new(0.0, 8.0, 47.0),
        Vec3::new(0.0, 9.0, 44.0),
        Vec3::new(0.0, 17.0, -30.0),
        Vec3::new(0.0, 18.0, -30.0),
        32.0,
        0.1,
    ),
    shot(
        "lateral esq",
        Vec3::new(-42.0, 13.0, 18.0),
        Vec3::new(-34.0, 11.0, 8.0),
        Vec3::new(2.0, 16.0, -30.0),
        Vec3::new(2.0, 16.0, -30.0),
        24.0,
        0.4,
    ),
    shot(
        "sobre a multidão",
        Vec3::new(0.0, 25.0, 34.0),
        Vec3::new(6.0, 22.0, 28.0),
        Vec3::new(0.0, 11.0, -30.0),
        Vec3::new(0.0, 12.0, -30.0),
        24.0,
        0.4,
    ),
    shot(
        "close da cabine",
        Vec3::new(7.0, 5.2, -13.0),
        Vec3::new(5.5, 4.8, -16.0),
        Vec3::new(0.0, 4.0, -26.0),
        Vec3::new(0.0, 4.0, -26.0),
        16.0,
        0.15,
    ),
    shot(
        "lateral dir",
        Vec3::new(42.0, 13.0, 18.0),
        Vec3::new(34.0, 11.0, 8.0),
        Vec3::new(-2.0, 16.0, -30.0),
        Vec3::new(-2.0, 16.0, -30.0),
        24.0,
        0.4,
    ),
    shot(
        "aérea ampla",
        Vec3::new(0.0, 30.0, 64.0),
        Vec3::new(0.0, 26.0, 56.0),
        Vec3::new(0.0, 15.0, -30.0),
        Vec3::new(0.0, 16.0, -30.0),
        32.0,
        0.1,
    ),
    shot(
        "pista baixa",
        Vec3::new(0.0, 2.4, 36.0),
        Vec3::new(0.0, 3.2, 27.0),
        Vec3::new(0.0, 15.0, -30.0),
        Vec3::new(0.0, 16.0, -30.0),
        16.0,
        0.25,
    ),
    shot(
        "pista lateral",
        Vec3::new(-20.0, 3.0, 30.0),
        Vec3::new(-14.0, 4.0, 22.0),
        Vec3::new(3.0, 15.0, -30.0),
        Vec3::new(3.0, 16.0, -30.0),
        16.0,
        0.3,
    ),
    shot(
        "crane de revelação",
        Vec3::new(0.0, 3.5, 54.0),
        Vec3::new(0.0, 17.0, 58.0),
        Vec3::new(0.0, 13.0, -30.0),
        Vec3::new(0.0, 20.0, -35.0),
        8.0,
        0.0,
    ),
    shot(
        "órbita esq",
        Vec3::new(-48.0, 19.0, 36.0),
        Vec3::new(-30.0, 15.0, 50.0),
        Vec3::new(0.0, 16.0, -30.0),
        Vec3::new(0.0, 16.0, -30.0),
        32.0,
        0.3,
    ),
    shot(
        "cabine ombro",
        Vec3::new(-6.5, 6.0, -10.0),
        Vec3::new(-4.5, 5.4, -14.0),
        Vec3::new(1.0, 4.2, -27.0),
        Vec3::new(1.0, 4.2, -27.0),
        16.0,
        0.15,
    ),
    shot(
        "aéreo contemplativo",
        Vec3::from_array(camera_panorama::FROM_POS),
        Vec3::from_array(camera_panorama::TO_POS),
        Vec3::from_array(camera_panorama::FROM_LOOK),
        Vec3::from_array(camera_panorama::TO_LOOK),
        48.0,
        0.2,
    ),
    shot(
        "frontal aberto",
        Vec3::new(0.0, 13.0, 74.0),
        Vec3::new(0.0, 15.0, 68.0),
        Vec3::new(0.0, 25.0, -45.0),
        Vec3::new(0.0, 25.0, -45.0),
        32.0,
        0.1,
    ),
    shot(
        "lateral dos drones",
        Vec3::new(-24.0, 13.0, 58.0),
        Vec3::new(-18.0, 15.0, 52.0),
        Vec3::new(34.0, 38.0, -80.0),
        Vec3::new(30.0, 36.0, -80.0),
        32.0,
        0.2,
    ),
    shot(
        "pista de celulares",
        Vec3::new(0.0, 4.5, 50.0),
        Vec3::new(0.0, 6.0, 44.0),
        Vec3::new(0.0, 18.0, -35.0),
        Vec3::new(0.0, 18.0, -35.0),
        32.0,
        0.15,
    ),
    shot(
        "hero do palco",
        Vec3::new(0.0, 2.8, 16.0),
        Vec3::new(0.0, 4.0, 10.0),
        Vec3::new(0.0, 19.0, -32.0),
        Vec3::new(0.0, 20.0, -32.0),
        16.0,
        0.2,
    ),
    shot(
        "órbita dir",
        Vec3::new(48.0, 19.0, 36.0),
        Vec3::new(30.0, 15.0, 50.0),
        Vec3::new(0.0, 16.0, -30.0),
        Vec3::new(0.0, 16.0, -30.0),
        32.0,
        0.3,
    ),
    shot(
        "hero referencia",
        Vec3::new(0.0, 3.35, 43.0),
        Vec3::new(0.0, 3.65, 40.0),
        Vec3::new(0.0, 15.6, -34.0),
        Vec3::new(0.0, 16.0, -34.0),
        32.0,
        0.0,
    ),
    // Actual position and aim are sampled from the continuous FPV rail.
    shot("voo FPV pela plateia", Vec3::ZERO, Vec3::ZERO,
         Vec3::ZERO, Vec3::ZERO, fpv_path::TOTAL_BEATS, 0.0),
];
fn smootherstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
fn shot_pose(idx: usize, age_beats: f32, t: f32, drone_side: f32) -> (Vec3, Vec3) {
    // Hidden visual QA for the same scene; never offered as a show mode.
    static PARK_VIEW: std::sync::OnceLock<Option<(Vec3, Vec3)>> = std::sync::OnceLock::new();
    if let Some(pose) = *PARK_VIEW.get_or_init(|| {
        Some(match crate::qa_value("parkview").as_deref()? {
            "wheel" => (Vec3::new(86.0, 12.5, 8.0), Vec3::new(84.0, 22.0, -53.0)),
            "midway" => (Vec3::new(81.0, 8.5, -32.0), Vec3::new(85.0, 5.4, -49.0)),
            "coaster" => (Vec3::new(-35.0, 18.0, 66.0), Vec3::new(-65.0, 10.0, 7.0)),
            "fountain" => (Vec3::new(60.0, 7.0, 51.0), Vec3::new(46.0, 4.8, 34.0)),
            "fountain-wide" => (Vec3::new(37.0, 15.0, 58.0), Vec3::new(40.0, 5.0, 17.0)),
            "rocket" => (Vec3::new(-118.0, 9.5, -52.0), Vec3::new(-92.0, 12.5, -74.0)),
            "flight" => (Vec3::new(-60.0, 19.0, -29.0), Vec3::new(-98.0, 46.0, -82.0)),
            _ => return None,
        })
    }) {
        return pose;
    }
    if idx == SHOT_FPV {
        static PINNED_PHASE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        let phase = *PINNED_PHASE.get_or_init(|| {
            let x = crate::qa_value("fpv")?.parse::<f32>().ok()?;
            x.is_finite().then_some(x.clamp(0.0, 1.0))
        });
        let (pos, look) = fpv_path::pose(phase.map_or(age_beats, |p| p * fpv_path::TOTAL_BEATS));
        return (Vec3::from_array(pos), Vec3::from_array(look));
    }
    let s = &SHOTS[idx.min(SHOTS.len() - 1)];
    let k = smootherstep01(age_beats / s.move_beats.max(1.0));
    if idx == crate::eclipse::HERO && crate::eclipse::active() {
        return (
            Vec3::new(0.0, 2.35, 43.0 - 2.0 * k),
            Vec3::new(0.0, 17.8, -34.0),
        );
    }
    let mut pos = s.from_pos.lerp(s.to_pos, k);
    let mut look = s.from_look.lerp(s.to_look, k);
    if idx == SHOT_DRONE_LATERAL && drone_side < 0.0 {
        pos.x = -pos.x;
        look.x = -look.x;
    }
    if s.drift > 0.0 {
        pos.x += (t * 0.055).sin() * s.drift;
        pos.y += (t * 0.037).sin() * s.drift * 0.3;
    }
    (pos, look)
}
fn start_plan(show: &mut LightShow, idx: usize, beat: f32, trans_beats: f32, dur_beats: f32) {
    if idx == show.cam_shot && trans_beats > 0.05 {
        show.cam_plan_dur_beats = dur_beats.max(show.cam_plan_dur_beats);
        return;
    }
    show.cam_history.record_at(idx, beat);
    show.cam_shot = idx;
    show.cam_trans = 0.0;
    show.cam_trans_dur_beats = trans_beats;
    show.cam_capture_from = true;
    show.cam_since_beat = beat;
    show.cam_plan_dur_beats = dur_beats;
    show.cam_fpv_age = 0.0;
    show.cam_frozen_pose = None;
    if crate::qa_value("camtrace").as_deref() == Some("1") {
        info!("Camera edit shot={} at={:.3} duration={:.3} overview={} booth={}",
            idx, beat, dur_beats, camera_editor::is_overview(idx), camera_editor::is_booth(idx));
    }
}
fn pick_plan(show: &mut LightShow, pool: &[usize]) -> usize {
    let random = show.rand();
    show.cam_history.choose_at(pool, show.cam_shot, random, show.cam_clock.now())
}
fn plan_pool(st: Show, drones_active: bool) -> &'static [usize] {
    match st {
        Show::Drop => {
            if drones_active {
                &[17, 0, 12, 13, 5, 1, 4]
            } else {
                &[17, 0, 5, 1, 4, 9, 16, 15]
            }
        }
        Show::High => &[17, 1, 4, 9, 16, 0, 2, 12, 15],
        Show::Groove => {
            if drones_active {
                &[17, 12, 13, 0, 1, 4, 2, 10]
            } else {
                &[17, 0, 1, 4, 2, 10, 9, 16, 7]
            }
        }
        Show::Buildup => &[6, 7, 15, 3, 10, 5, 12],
        Show::Breakdown => {
            if drones_active {
                &[11, 12, 13, 14, 5]
            } else {
                &[11, 14, 5, 2, 12]
            }
        }
        Show::Low | Show::Idle => &[11, 5, 0, 14, 2],
    }
}
fn plan_duration(show: &mut LightShow, st: Show) -> f32 {
    match st {
        Show::Drop => 8.0,
        Show::High => {
            if show.rand() < 0.5 {
                8.0
            } else {
                12.0
            }
        }
        Show::Buildup => {
            if show.rand() < 0.5 {
                8.0
            } else {
                16.0
            }
        }
        Show::Groove => 16.0,
        Show::Breakdown => {
            if show.rand() < 0.5 {
                24.0
            } else {
                32.0
            }
        }
        Show::Low | Show::Idle => 32.0,
    }
}
fn camera_director(
    time: Res<Time>,
    music: Res<Music>,
    drones: Res<DroneShow>,
    mut show: ResMut<LightShow>,
    mut rig: ResMut<RigState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let beat = music.beat_total;
    let cam_now = show.cam_clock.now();
    let cam_resync = show.cam_clock.jumped();
    if cam_resync {
        show.cam_pending = None;
        show.cam_crane_target_beat = -1000.0;
    }
    let direction = show.direction;
    let edit_beat = direction.editorial_beat;
    let st = show_state(&music, &show);
    let (drones_active, drone_side, _drone_center) = drones.camera_status();
    let bar_crossed =
        (show.cam_prev_beat / 4.0).floor() != (edit_beat / 4.0).floor()
        && edit_beat > show.cam_prev_beat && !music.resuming_view && !cam_resync;
    let state_changed = st != show.cam_last_state;
    let age = cam_now - show.cam_since_beat;
    let manual_hold = !show.cam_auto || cam_now < show.cam_hold_until_beat;
    let remaining_drop = music
        .drop_beats_remaining()
        .filter(|b| b.is_finite() && *b > 0.0);
    let anticipating = remaining_drop.map(|b| b <= 16.0).unwrap_or(false) && st != Show::Drop;
    let artist = music.track_artist.as_deref().unwrap_or("");
    let title = music.track_title.as_deref().unwrap_or("");
    if !(artist.is_empty() && title.is_empty()) {
        let had = !(show.cam_track_artist.is_empty() && show.cam_track_title.is_empty());
        if had && (artist != show.cam_track_artist || title != show.cam_track_title) {
            show.cam_track_until_beat = cam_now + 8.0;
        }
        if artist != show.cam_track_artist {
            show.cam_track_artist = artist.to_string();
        }
        if title != show.cam_track_title {
            show.cam_track_title = title.to_string();
        }
    }
    let fpv_locked = show.cam_shot == SHOT_FPV
        && show.cam_fpv_age < fpv_path::TOTAL_BEATS + fpv_path::REVEAL_HOLD_BEATS;
    // Pending drone cuts are requests for a specific musical bar, not
    // promises to reframe later after another cue takes precedence.
    if let Some((_, at, _, _)) = show.cam_pending {
        let interrupted = cam_resync || manual_hold || fpv_locked || music.resuming_view
            || direction.holding || !music.playing || music.silence_stage >= 2
            || anticipating || st == Show::Drop || music.impact_edge;
        if camera_editor::pending_drone(at, beat, drones_active, interrupted)
            == camera_editor::Pending::Cancel {
            show.cam_pending = None;
        }
    }
    // Shot 12 (frontal aberto) covers both firework banks, the stage and
    // the audience. A close-up or a random aerial cut can lose the apex.
    let sky_cue = camera_sky::Cue {
        active:rig.fireworks.display.active(),
        automatic:!manual_hold,
        protected_view:fpv_locked || (show.cam_shot==SHOT_CRANE && age<8.0),
        suspended:cam_resync || music.resuming_view || direction.holding || music.silence_stage>=2 || !music.playing,
        drone_feature:drones_active && show.cam_shot==SHOT_DRONE_LATERAL,
        already_wide:show.cam_shot==SHOT_DRONE_WIDE,
    };
    let sky_action = show.cam_sky_editor.update(sky_cue);
    if !manual_hold && fpv_locked {
        // Let the drop happen inside the same shot. Preserve director
        // bookkeeping, but never break the close climb or wide pullback.
        if direction.drop_edge {
            show.cam_drop_count += 1;
            show.cam_crane_target_beat = -1000.0;
            show.cam_pending = None;
        }
    } else if !manual_hold {
        if sky_action != camera_sky::Action::Normal {
            // Preserve the edit bookkeeping for drops that occur while the
            // sky owns the wide, without cutting during a firework's tail.
            if direction.drop_edge {
                show.cam_drop_count += 1;
                show.cam_crane_target_beat = -1000.0;
            }
            show.cam_pending = None;
            if sky_action == camera_sky::Action::RevealWide {
                start_plan(&mut show, SHOT_DRONE_WIDE, cam_now, 0.75, 16.0);
            }
        } else if direction.drop_edge {
            show.cam_drop_count += 1;
            show.cam_crane_target_beat = -1000.0;
            show.cam_pending = None;
            if show.cam_shot == SHOT_CRANE {
                show.cam_since_beat = cam_now;
                show.cam_plan_dur_beats = 12.0;
            } else {
                let pool: &[usize] = if drones_active {
                    &[SHOT_DRONE_WIDE, SHOT_DRONE_LATERAL, SHOT_FRONTAL]
                } else {
                    &[SHOT_FRONTAL, SHOT_AEREA, SHOT_DRONE_WIDE]
                };
                let idx = pick_plan(&mut show, pool);
                start_plan(&mut show, idx, cam_now, 0.0, 12.0);
            }
        } else if cam_resync || music.resuming_view || direction.holding {
            // Hold the same angle through a fake drop; clear any pending plan.
            show.cam_pending = None;
        } else if music.impact_edge && !music.drop_edge && music.silence_stage == 0 {
            let pool: &[usize] = if drones_active {
                &[SHOT_DRONE_WIDE, SHOT_FRONTAL, SHOT_AEREA]
            } else {
                &[SHOT_FRONTAL, SHOT_AEREA, SHOT_DRONE_WIDE]
            };
            let idx = pick_plan(&mut show, pool);
            start_plan(&mut show, idx, cam_now, 0.75, 12.0);
            show.cam_silence_planned = false;
        } else if music.silence_stage >= 2 {
            if !show.cam_silence_planned {
                show.cam_silence_planned = true;
                if ![SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES].contains(&show.cam_shot) {
                    let idx =
                        pick_plan(&mut show, &[SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]);
                    start_plan(&mut show, idx, cam_now, 2.0, 32.0);
                }
            }
        } else if music.playing && st == Show::Buildup && bar_crossed && !drones_active
            && cam_now - show.cam_last_fpv_beat >= 128.0
            && fpv_path::auto_window(remaining_drop)
        {
            start_plan(&mut show, SHOT_FPV, cam_now, 0.0,
                       fpv_path::TOTAL_BEATS + fpv_path::REVEAL_HOLD_BEATS);
            show.cam_pending = None;
            show.cam_last_fpv_beat = cam_now;
        } else if camera_editor::booth_exit_due(show.cam_shot, age, bar_crossed) {
            // An automatic DJ insert is deliberately short. Give the
            // audience and complete stage the next shot, not another booth.
            show.cam_track_until_beat = -1000.0;
            show.cam_pending = None;
            let idx = pick_plan(&mut show, &[SHOT_AEREA, SHOT_DRONE_WIDE, SHOT_FRONTAL, 2]);
            start_plan(&mut show, idx, cam_now, 2.0, 16.0);
        } else if st == Show::Buildup && !anticipating && bar_crossed
            && (direction.phrase_edge || state_changed || age >= 12.0)
            && ![SHOT_PISTA_BAIXA, SHOT_CABINE, SHOT_CABINE_OMBRO].contains(&show.cam_shot)
        {
            let idx = pick_plan(&mut show, &[SHOT_PISTA_BAIXA, SHOT_CABINE, SHOT_CABINE_OMBRO, SHOT_AEREA, SHOT_DRONE_WIDE]);
            start_plan(&mut show, idx, cam_now, 3.0, 12.0);
        } else if anticipating {
            let rem = remaining_drop.unwrap();
            let crane_next = show.cam_drop_count % 2 == 0;
            if rem <= 4.0 && crane_next {
                let target = beat + rem;
                if (show.cam_crane_target_beat - target).abs() > 1.0 {
                    show.cam_crane_target_beat = target;
                    start_plan(&mut show, SHOT_CRANE, cam_now, rem.max(0.5), 16.0);
                }
            } else if rem <= 8.0 {
                if ![SHOT_PISTA_BAIXA, 7, 15].contains(&show.cam_shot)
                    && (bar_crossed || rem <= 6.0)
                {
                    let idx = pick_plan(&mut show, &[SHOT_PISTA_BAIXA, 7, 15]);
                    start_plan(&mut show, idx, cam_now, 2.0, 12.0);
                }
            } else if bar_crossed
                && ![SHOT_PISTA_BAIXA, 7, SHOT_CABINE, SHOT_CABINE_OMBRO].contains(&show.cam_shot)
            {
                let idx = pick_plan(&mut show, &[SHOT_PISTA_BAIXA, 7]);
                start_plan(&mut show, idx, cam_now, 4.0, 16.0);
            }
        } else {
            if music.silence_stage == 0 {
                show.cam_silence_planned = false;
            }
            let mut acted = false;
            if let Some((idx, at, trans, dur)) = show.cam_pending {
                if camera_editor::pending_drone(at, beat, drones_active, false)
                    == camera_editor::Pending::Fire {
                    show.cam_pending = None;
                    start_plan(&mut show, idx, cam_now, trans, dur);
                    acted = true;
                }
            }
            if !acted && music.playing && drones_active && !show.cam_drones_was_active && st != Show::Drop {
                let next_bar = (beat / 4.0).floor() * 4.0 + 4.0;
                let idx = pick_plan(&mut show, &[SHOT_DRONE_WIDE, SHOT_DRONE_LATERAL]);
                show.cam_pending = Some((idx, next_bar, 2.0, 16.0));
                acted = true;
            }
            if !acted
                && cam_now < show.cam_track_until_beat
                && ![SHOT_CABINE, SHOT_CABINE_OMBRO].contains(&show.cam_shot)
                && (bar_crossed || age > show.cam_plan_dur_beats)
            {
                // Consume a deck-change insert once, even when a recently
                // shown DJ or a big stage moment makes it inappropriate.
                show.cam_track_until_beat = -1000.0;
                if matches!(st, Show::Groove | Show::Buildup)
                    && show.cam_history.booth_allowed(cam_now) {
                    let idx = pick_plan(&mut show, &[SHOT_CABINE, SHOT_CABINE_OMBRO]);
                    start_plan(&mut show, idx, cam_now, 1.0, camera_editor::BOOTH_MAX_BEATS);
                    acted = true;
                }
            }
            if !acted
                && music
                    .beats_to_silence
                    .map(|b| b.is_finite() && b > 0.0 && b <= 8.0)
                    .unwrap_or(false)
                && bar_crossed
                && ![SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES].contains(&show.cam_shot)
            {
                let idx = pick_plan(&mut show, &[SHOT_FRONTAL, SHOT_AEREO_CALMO, SHOT_CELULARES]);
                start_plan(&mut show, idx, cam_now, 4.0, 24.0);
                acted = true;
            }
            if !acted
                && (bar_crossed || direction.phrase_edge)
                && (age >= show.cam_plan_dur_beats || (state_changed && age >= 8.0)
                    || (direction.phrase_edge && age >= 12.0 && matches!(st, Show::High | Show::Groove)))
            {
                let pool = plan_pool(st, drones_active);
                let idx = pick_plan(&mut show, pool);
                let dur = plan_duration(&mut show, st);
                let trans = match st {
                    Show::Breakdown | Show::Low | Show::Idle => 4.0,
                    Show::Buildup => 2.0,
                    _ => {
                        if show.rand() < 0.65 {
                            0.0
                        } else {
                            2.0
                        }
                    }
                };
                start_plan(&mut show, idx, cam_now, trans, dur);
            }
        }
    }
    let dt_beats = dt * music.bpm.clamp(60.0, 180.0) / 60.0;
    let age_now = if show.cam_shot == SHOT_FPV {
        // A deck change or timing resync cannot jump backwards along the rail.
        let age_now = show.cam_fpv_age;
        if show.cam_trans >= 1.0 {
            show.cam_fpv_age = (age_now + dt_beats)
                .min(fpv_path::TOTAL_BEATS + fpv_path::REVEAL_HOLD_BEATS);
        }
        age_now
    } else {
        (cam_now - show.cam_since_beat).max(0.0)
    };
    let (to_pos, to_look) = shot_pose(show.cam_shot, age_now, t, drone_side);
    for mut tr in &mut q {
        if show.cam_capture_from {
            show.cam_from_pos = tr.translation;
            let fwd = tr.forward().as_vec3();
            show.cam_from_look = tr.translation + fwd * 40.0;
            show.cam_capture_from = false;
        }
        if show.cam_trans < 1.0 {
            if show.cam_trans_dur_beats <= 0.05 {
                show.cam_trans = 1.0;
            } else {
                show.cam_trans = (show.cam_trans + dt_beats / show.cam_trans_dur_beats).min(1.0);
            }
            let k = smootherstep01(show.cam_trans);
            tr.translation = show.cam_from_pos.lerp(to_pos, k);
            let look = show.cam_from_look.lerp(to_look, k);
            tr.look_at(look, Vec3::Y);
        } else if music.silence_stage >= 2 && show.cam_shot != SHOT_FPV {
            let (pos, look) = *show.cam_frozen_pose.get_or_insert((to_pos, to_look));
            tr.translation = pos;
            tr.look_at(look, Vec3::Y);
        } else {
            show.cam_frozen_pose = None;
            tr.translation = to_pos;
            tr.look_at(to_look, Vec3::Y);
        }
    }
    let (cam_pos, cam_fwd, cam_right, cam_up) = {
        let mut pose = (show.cam_pos, show.cam_fwd, Vec3::X, Vec3::Y);
        for tr in &q {
            pose = (
                tr.translation,
                tr.forward().as_vec3(),
                tr.right().as_vec3(),
                tr.up().as_vec3(),
            );
        }
        pose
    };
    show.cam_pos = cam_pos;
    show.cam_fwd = cam_fwd;
    let mut best: Option<(f32, [f32; 3], Vec3, Vec3)> = None;
    if !music.silence && !music.resuming_view {
        for &(c, k, origin, dir) in rig.laser_state.iter() {
            if k < 0.08 {
                continue;
            }
            // The incoming ray must face the lens; a rear source must not
            // win the existing single-quad optical accent.
            let facing = camera_flare::facing_gain(-dir.dot(cam_fwd));
            if facing <= 0.0 {
                continue;
            }
            let to_cam = cam_pos - origin;
            let along = to_cam.dot(dir);
            if along < 6.0 || along > 82.0 {
                continue;
            }
            let closest = origin + dir * along;
            let miss = (cam_pos - closest).length();
            let ang = (miss / along).atan();
            let align = (1.0 - smooth01(0.012, 0.105, ang)).powf(1.6);
            if align <= 0.01 {
                continue;
            }
            let strength = (align * soft_k(k)).clamp(0.0, 0.75) * facing;
            if best.map(|(b, _, _, _)| strength > b).unwrap_or(true) {
                best = Some((strength, c, closest, dir));
            }
        }
    }
    let flare_any = best.map(|(v, _, _, _)| v > 0.02).unwrap_or(false);
    if flare_any || !rig.flare_collapsed {
        if let Some(handle) = rig.flare_mesh.clone() {
            if let Some((pos, color)) = dyn_pos_color(&mut meshes, &handle) {
                if let Some((strength, c, closest, dir)) = best.filter(|_| flare_any) {
                    let rel = closest - cam_pos;
                    let depth = 2.5;
                    let off = Vec2::new(rel.dot(cam_right), rel.dot(cam_up))
                        / rel.dot(cam_fwd).abs().max(1.0)
                        * depth;
                    let off = off.clamp_length_max(1.1);
                    let center = cam_pos + cam_fwd * depth + cam_right * off.x + cam_up * off.y;
                    let proj = Vec2::new(dir.dot(cam_right), dir.dot(cam_up));
                    let axis2 = if proj.length() > 0.05 {
                        proj.normalize()
                    } else {
                        Vec2::X
                    };
                    let axis = cam_right * axis2.x + cam_up * axis2.y;
                    let perp = cam_right * -axis2.y + cam_up * axis2.x;
                    let lin = Color::srgb(c[0], c[1], c[2]).to_linear();
                    let white = 0.45 * strength.clamp(0.0, 1.0);
                    let rgb = [
                        lin.red * 2.2 + white,
                        lin.green * 2.2 + white,
                        lin.blue * 2.2 + white,
                    ];
                    let quads = [(axis, perp, 1.50, 0.09, 0.26 * strength)];
                    for (qi, (ax, pp, sx, sy, alpha)) in quads.into_iter().enumerate() {
                        let corners = [
                            center - ax * sx - pp * sy,
                            center + ax * sx - pp * sy,
                            center + ax * sx + pp * sy,
                            center - ax * sx + pp * sy,
                        ];
                        write_quad(
                            pos,
                            color,
                            qi,
                            corners,
                            [rgb[0], rgb[1], rgb[2], alpha.clamp(0.0, 0.72)],
                        );
                    }
                } else {
                    for qi in 0..1 {
                        write_quad(pos, color, qi, [cam_pos; 4], [0.0; 4]);
                    }
                }
            }
        }
        rig.flare_collapsed = !flare_any;
    }
    show.cam_prev_beat = edit_beat;
    show.cam_last_state = st;
    show.cam_drones_was_active = drones_active;
}
