// Additive ribbons: one texture, material and mesh for the whole animated rig.
// A baked core and penumbra replace stacked geometry and point particles.
use super::*;

pub(super) const BEAT_RAY_COUNT: usize = 16;
pub(super) const WASH_COUNT: usize = 10;
pub(super) const MICRO_START: usize = BEAT_RAY_COUNT + WASH_COUNT;
pub(super) const EXTRA_COUNT: usize = MICRO_START + 4;
const RIBBON_COUNT: usize = LASER_COUNT + EXTRA_COUNT;
const TILE: u32 = 96;
const HEIGHT: u32 = 192;

#[derive(Clone, Copy)]
pub(super) struct CueRay {
    pub origin: Vec3,
    pub end: Vec3,
    pub tint: [f32; 3],
    pub strength: f32,
    pub width: f32,
    profile: Profile,
}
impl CueRay {
    pub const OFF: Self = Self {
        origin: Vec3::ZERO,
        end: Vec3::ZERO,
        tint: [0.0; 3],
        strength: 0.0,
        width: 0.0,
        profile: Profile::Beam,
    };
}

// Layout is fixed in the same ribbon mesh. Sheets are anchored in world
// space; regular beams still billboard towards the camera.
#[derive(Clone, Copy)]
enum Profile {
    Beam,
    Rail,
    Sheet,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Signature {
    Fan,
    Canopy,
    Grid,
    TowerCross,
    Hold,
}

fn requested_signature() -> Option<Signature> {
    static OVERRIDE: std::sync::OnceLock<Option<Signature>> = std::sync::OnceLock::new();
    *OVERRIDE.get_or_init(|| match crate::qa_value("laser").as_deref() {
        Some("fan") => Some(Signature::Fan),
        Some("canopy") => Some(Signature::Canopy),
        Some("grid") => Some(Signature::Grid),
        Some("tower-cross") => Some(Signature::TowerCross),
        _ => None,
    })
}

fn drop_signature(local: f32, energy: f32) -> Option<Signature> {
    if (0.0..4.0).contains(&local) {
        Some(Signature::Fan)
    } else if (4.0..8.0).contains(&local) {
        Some(Signature::Canopy)
    } else if (8.0..10.4).contains(&local) && energy >= 0.70 {
        Some(Signature::Grid)
    } else if (12.0..14.0).contains(&local) {
        Some(Signature::TowerCross)
    } else {
        None
    }
}

fn pre_drop_hold(music: &Music, show: &LightShow) -> bool {
    show.locked_drop_beat
        .map(|beat| beat - music.beat_total)
        .or_else(|| music.drop_beats_remaining())
        .is_some_and(|remaining| (0.0..0.92).contains(&remaining))
}

pub(super) fn signature(stage: Show, music: &Music, show: &LightShow) -> Option<Signature> {
    if !music.playing
        || music.silence
        || music.silence_stage >= 2
        || music.resuming_view
        || show.master < 0.01
        || matches!(stage, Show::Idle | Show::Low | Show::Breakdown)
    {
        return None;
    }
    if let Some(qa) = requested_signature() {
        return Some(qa);
    }
    match stage {
        Show::Drop => drop_signature(music.beat_total - show.impact_beat, show.smooth_energy),
        Show::Buildup if pre_drop_hold(music, show) => Some(Signature::Hold),
        Show::Buildup | Show::High if music.beat_in_bar() < 2 => Some(Signature::Fan),
        _ => None,
    }
}

pub(super) fn base_signature_gain(motif: Option<Signature>, pair: usize, front_bank: bool) -> f32 {
    match motif {
        // The separate signature fan already draws twelve high spokes. Keep
        // just one symmetrical support pair instead of rendering a second
        // full fan over the maximum-overdraw opening crane shot.
        Some(Signature::Fan) if front_bank && pair == 0 => 0.64,
        Some(Signature::Fan | Signature::Grid) => 0.0,
        Some(Signature::Canopy) => 0.38,
        Some(Signature::TowerCross) => 0.26,
        Some(Signature::Hold) => 0.30,
        None => 1.0,
    }
}

pub(super) fn moving_wash_density(motif: Option<Signature>, full: f32) -> f32 {
    if matches!(
        motif,
        Some(Signature::Fan | Signature::Grid | Signature::TowerCross)
    ) {
        // Gate actual broad translucent geometry: lowering alpha alone does
        // not lower the number of covered pixels.
        full * 0.60
    } else {
        full
    }
}

pub(super) fn moving_wash_gain(motif: Option<Signature>) -> f32 {
    match motif {
        Some(Signature::Fan) => 0.82,
        Some(Signature::Canopy) => 0.54,
        Some(Signature::Grid) => 0.50,
        Some(Signature::TowerCross) => 0.53,
        Some(Signature::Hold) => 0.52,
        None => 1.0,
    }
}

fn floor_wash_gain(motif: Option<Signature>, pair: usize) -> f32 {
    if pair == 4 {
        return match motif {
            None => 1.0,
            Some(Signature::Canopy) => 0.44,
            _ => 0.0,
        };
    }
    match motif {
        Some(Signature::Fan) if matches!(pair, 1 | 3) => 0.73,
        Some(Signature::Fan) => 0.0,
        Some(Signature::Canopy | Signature::Grid | Signature::TowerCross) if pair == 3 => 0.49,
        Some(Signature::Canopy | Signature::Grid | Signature::TowerCross | Signature::Hold) => 0.0,
        None => 1.0,
    }
}

#[derive(Component)]
pub(super) struct RibbonRig(Handle<Mesh>);

fn ribbon_atlas() -> Image {
    let w = TILE * 2;
    let mut data = Vec::with_capacity((w * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        let t = y as f32 / (HEIGHT - 1) as f32;
        for x in 0..w {
            let d = ((x % TILE) as f32 / (TILE - 1) as f32 * 2.0 - 1.0).abs();
            let edge = 1.0 - smooth01(0.77, 1.0, d);
            let alpha = if x < TILE {
                let core = (-45.0 * d * d).exp();
                let halo = (-5.5 * d * d).exp();
                (core * 0.85 + halo * 0.15)
                    * edge
                    * (0.82 + 0.18 * (1.0 - t))
                    * (1.0 - smooth01(0.82, 1.0, t))
            } else {
                // A soft edge with one unobtrusive optical streak, not dots.
                let cross = (1.0 - d * d).powi(2) * edge * (0.94 + 0.06 * (d * 27.0).cos());
                cross
                    * (0.88 - 0.52 * t)
                    * smooth01(0.0, 0.07, t)
                    * (1.0 - 0.45 * smooth01(0.88, 1.0, t))
            };
            data.extend_from_slice(&[255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: w,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let w = (TILE * 2) as f32;
    let v = 0.5 / HEIGHT as f32;
    let rects = std::array::from_fn::<_, RIBBON_COUNT, _>(|i| {
        let tile = if i < LASER_COUNT + BEAT_RAY_COUNT || i >= LASER_COUNT + MICRO_START {
            0.0
        } else {
            TILE as f32
        };
        let sync_slot = (LASER_COUNT..LASER_COUNT + BEAT_RAY_COUNT).contains(&i) || i >= LASER_COUNT + MICRO_START;
        // Straight sync hits set their fade with per-vertex alpha.
        let (v0, v1) = if sync_slot {
            (0.18, 0.18)
        } else {
            (v, 1.0 - v)
        };
        [(tile + 0.5) / w, v0, (tile + TILE as f32 - 0.5) / w, v1]
    });
    let mesh = meshes.add(quad_mesh(&rects));
    crate::vertex_stream::register(&mesh);
    commands.spawn((
        RibbonRig(mesh.clone()),
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(additive_vertex_mat(Some(images.add(ribbon_atlas()))))),
        Transform::default(),
        Visibility::Hidden,
        NoAutoAabb,
        Aabb::from_min_max(
            Vec3::new(-151.0, -65.0, -105.0),
            Vec3::new(151.0, 125.0, 110.0),
        ),
    ));
}

// Only song time drives the chase. Pausing, a silence cue, or blackout stop
// accents; camera movement and renderer performance cannot drift its beat grid.
pub(super) fn choreograph(
    stage: Show,
    music: &Music,
    show: &LightShow,
    field: [f32; 3],
    accent: [f32; 3],
    skip_washes: bool,
    signature_motif: Option<Signature>,
    now: f32,
    story: crate::signal_story::Frame,
) -> [CueRay; EXTRA_COUNT] {
    let mut rays = [CueRay::OFF; EXTRA_COUNT];
    if !music.playing || music.silence || music.silence_stage >= 2 || show.master < 0.01 {
        return rays;
    }
    let beat = music.beat_in_bar() as usize;
    let pulses = BEAT_RAY_COUNT / 2;
    let bar = music.bar().rem_euclid(8) as usize;
    let phase = music.beat_phase.clamp(0.0, 1.0);
    let kick = (-phase * 8.2).exp();
    let offbeat = if phase >= 0.50 {
        (-(phase - 0.50) * 15.0).exp()
    } else {
        0.0
    };
    let impact = show.impact.clamp(0.0, 1.0);
    let master = show.master * (1.0 - 0.85 * show.pre_drop);
    let focus = story.focus();
    let bass = music.instruments.bass.clamp(0.0, 1.0);
    let hi = music.hand.eq_high_k().clamp(0.0, 1.25);
    let is_drop = stage == Show::Drop;
    if let Some(motif) = signature_motif {
        // The richest local beats articulate geometry, not stronger strobes.
        let audio = music.audio_detail.as_ref();
        let texture_gain = audio.map_or(1.0, |detail| {
            if detail.silence {
                0.88
            } else {
                0.95 + (0.08 * detail.band(6) + 0.09 * detail.transient(1))
            }
        });
        let drop_time = music.beat_total - show.impact_beat;
        let showcase = requested_signature().is_some();
        let motion = if is_drop && (0.0..16.0).contains(&drop_time) {
            drop_time
        } else {
            music.beat_total.rem_euclid(4.0)
        };
        let gain = master * hi * texture_gain * (1.0 - 0.44 * focus);
        draw_signature(
            &mut rays[..BEAT_RAY_COUNT],
            motif,
            motion,
            stage,
            gain,
            kick,
            impact,
            showcase,
            field,
            accent,
        );
    } else if !music.resuming_view {
        for (i, ray) in rays[..BEAT_RAY_COUNT].iter_mut().enumerate() {
            let pair = i / 2;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let strength = match stage {
                Show::Drop if beat == 0 => {
                    (0.95 * kick + 0.23 * impact) * (1.0 - pair as f32 * 0.045)
                }
                Show::Drop if pair % 2 == beat % 2 => 0.82 * kick,
                Show::Drop if pair == (beat + bar) % pulses => 0.47 * offbeat,
                Show::High if pair % 3 == (beat + bar) % 3 => 0.73 * kick,
                Show::Buildup if pair % 3 == (beat + bar) % 3 => 0.57 * kick,
                Show::Buildup if show.smooth_energy > 0.62 && pair == (beat + bar + 1) % pulses => {
                    0.35 * offbeat
                }
                Show::Groove if pair == (beat + bar) % pulses => 0.46 * kick,
                _ => 0.0,
            } * master
                * hi;
            if strength < 0.017 {
                continue;
            }
            let f = (pair % 4) as f32 / 3.0;
            // Wide sky fan on the drop; crossed, tighter fills while building.
            let cross = if is_drop && (bar % 2 == 0 || beat == 0) {
                side
            } else {
                -side
            };
            let origin = if pair < 4 {
                LASER_POSITIONS[if i % 2 == 0 { pair * 2 } else { 17 - pair * 2 }]
            } else {
                laser_towers::laser_port(side, (pair - 4) / 2, pair % 2 * 2)
            };
            let target = if pair < 4 {
                Vec3::new(cross * (13.0 + 29.0 * f), 23.4 + 16.0 * f, 34.0)
            } else {
                Vec3::new(-side * (14.0 + 9.0 * f), 25.8 + 8.0 * f, origin.z + 22.0)
            };
            let tint = emissive(
                mix(field, accent, if pair % 3 == 0 { 0.82 } else { 0.20 }),
                2.35,
            );
            *ray = CueRay {
                origin,
                end: target,
                tint: [tint.red + 0.12, tint.green + 0.12, tint.blue + 0.12],
                strength,
                width: if is_drop { 0.30 } else { 0.25 },
                profile: Profile::Beam,
            };
        }
    }
    // Distribute fast accents between the four physical towers rather than
    // flashing the whole rig. Always reserve the main downbeat and blackout.
    if show.blackout < 0.72 && impact < 0.78 {
        for hit in music.micro_hits(now) {
            let pulse = hit.pulse();
            let slot = hit.slot();
            if pulse < 0.035 || rays[MICRO_START + slot].strength > 0.0 {
                continue;
            }
            let side = if slot % 2 == 0 { -1.0 } else { 1.0 };
            let station = slot / 2;
            let roll = hit.roll();
            let origin = if hit.band == 0 {
                laser_towers::ground_port(side, station)
            } else {
                laser_towers::laser_port(side, station, 1)
            };
            // Up and out of the screen plane; no curves or free-floating origin.
            let end = match hit.band {
                0 => Vec3::new(side * (15.0 + 6.0 * roll), 8.0, origin.z + 18.0),
                1 => Vec3::new(side * (12.0 - 18.0 * roll), 31.0, origin.z + 27.0),
                _ => Vec3::new(-side * (12.0 + 12.0 * roll), 37.0 + 7.0 * roll, origin.z + 24.0),
            };
            let tint = emissive(mix(hit.color(), accent, 0.16), 2.45);
            rays[MICRO_START + slot] = CueRay {
                origin, end, tint: [tint.red, tint.green, tint.blue],
                strength: pulse * (0.71 + 0.26 * roll) * (0.30 + 0.70 * master),
                width: if hit.band == 0 { 0.24 } else { 0.19 },
                profile: Profile::Beam,
            };
        }
    }
    // Visual causality: iris expands at the center, then the same signal
    // reaches inboard and outboard projectors. Override at most four existing
    // accent ribbons: no new LEDs, light entities or transparent passes.
    if story.chapter == crate::signal_story::Chapter::Reveal {
        for slot in 0..4 {
            let station = slot / 2;
            let side = if slot % 2 == 0 { -1.0 } else { 1.0 };
            let delay = 0.098 + 0.125 * station as f32 + if side * story.direction < 0.0 { 0.028 } else { 0.0 };
            let age = story.release - delay;
            if !(0.0..0.49).contains(&age) {
                continue;
            }
            let gate = (age / 0.064).min(1.0) * (1.0 - age/0.49).powi(2);
            let origin = laser_towers::laser_port(side, station, 1);
            let hue = mix([0.12, 0.71, 1.0], [1.0, 0.49, 0.14], story.palette * 0.79);
            let tint = emissive(hue, 3.0);
            rays[MICRO_START + slot] = CueRay {
                origin,
                end: Vec3::new(side * (7.0 + age * 92.0), 31.0 + 24.0 * age, origin.z + 29.0),
                tint: [tint.red, tint.green, tint.blue],
                strength: (0.54 + story.energy * 0.31) * gate * master.max(0.42),
                width: 0.26,
                profile: Profile::Beam,
            };
        }
    }
    if skip_washes {
        return rays;
    }
    let sweep = (music.beat_total.rem_euclid(16.0) * PI / 8.0).sin();
    for (i, ray) in rays[BEAT_RAY_COUNT..MICRO_START].iter_mut().enumerate() {
        let pair = i / 2;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let strength = if pair == 4 {
            // Slim extra floor blade. Use spare space after the opening,
            // not another full-width cone on top of the dense fan.
            match stage {
                Show::Groove if (beat + bar) % 4 == 2 => 0.22 + 0.26 * kick,
                Show::Buildup if beat >= 2 => 0.24 + 0.30 * kick,
                Show::High if beat % 2 == 1 => 0.36 + 0.32 * kick,
                Show::Drop if beat % 2 == 1 => 0.28 + 0.43 * kick,
                _ => 0.0,
            }
        } else {
            match stage {
                Show::Idle => 0.0,
                Show::Breakdown if pair == (bar % 2) => 0.39 + bass * 0.10,
                Show::Low if pair == 0 => 0.31 + kick * 0.06,
                Show::Groove if pair == (bar + beat / 2) % 4 => 0.36 + kick * 0.32,
                Show::Buildup if pair <= 1 + (beat / 2) => 0.25 + kick * 0.49 + bass * 0.11,
                Show::High if pair % 2 == beat % 2 => 0.36 + kick * 0.55,
                Show::Drop if beat == 0 => 0.36 + kick * 0.86 + impact * 0.20,
                Show::Drop if pair % 2 == beat % 2 => 0.30 + kick * 0.58,
                Show::Drop => 0.19,
                _ => 0.0,
            }
        } * master
            * floor_wash_gain(signature_motif, pair)
            * (1.0 - 0.64 * focus);
        if strength < 0.017 {
            continue;
        }
        let f = pair as f32 / 3.0;
        let front = if is_drop { 5.0 } else { 0.0 };
        let (origin, end) = if pair == 4 {
            let origin = laser_towers::blade_port(side);
            (
                origin,
                Vec3::new(side * (17.0 + sweep * 2.8), 0.093, origin.z + 13.5 + front),
            )
        } else if pair >= 2 {
            let station = pair - 2;
            let origin = laser_towers::wash_port(side, station);
            (
                origin,
                Vec3::new(
                    side * (23.5 + 3.0 * station as f32) + sweep * 2.4,
                    0.093,
                    origin.z + 8.0 + front,
                ),
            )
        } else {
            (
                Vec3::new(side * (8.5 + 14.0 * f), 27.0 + 5.0 * f, -24.0),
                Vec3::new(
                    side * (5.0 + 23.0 * f) + sweep * (2.0 + 3.0 * f),
                    0.093,
                    -14.0 + 22.0 * f + front,
                ),
            )
        };
        // Wide soft shafts remain a distinct warm/cool white layer,
        // not another bank of colored laser ribbons.
        let warm = [1.0, 0.92, 0.80];
        let ice = [0.82, 0.94, 1.0];
        let tint = emissive(
            mix(
                if pair % 2 == 0 { ice } else { warm },
                mix(field, accent, 0.28),
                if is_drop { 0.08 } else { 0.14 },
            ),
            1.30,
        );
        *ray = CueRay {
            origin,
            end,
            tint: [tint.red, tint.green, tint.blue],
            strength,
            width: if pair == 4 {
                1.16
            } else if matches!(stage, Show::Breakdown | Show::Low) {
                3.2
            } else {
                2.0 + 0.5 * f
            },
            profile: Profile::Beam,
        };
    }
    rays
}

fn draw_signature(
    rays: &mut [CueRay],
    motif: Signature,
    motion: f32,
    stage: Show,
    gain: f32,
    kick: f32,
    impact: f32,
    showcase: bool,
    field: [f32; 3],
    accent: [f32; 3],
) {
    // One center color per motif. Keep the screen as an independent layer
    // and reserve the biggest changes for musical phrase transitions.
    const CYAN: [f32; 3] = [0.21, 1.52, 2.65];
    const ICE: [f32; 3] = [0.76, 1.56, 2.48];
    const GOLD: [f32; 3] = [2.08, 1.30, 0.38];
    const GREEN: [f32; 3] = [0.10, 2.55, 0.44];
    const MINT: [f32; 3] = [0.30, 2.26, 1.06];
    const VIOLET: [f32; 3] = [1.21, 0.42, 2.32];
    const UV: [f32; 3] = [0.81, 0.39, 2.34];
    let palette = mix(field, accent, 0.47);
    let violet = (palette[0] * 0.75 + palette[2] - palette[1]).clamp(0.0, 1.0);
    let cool = mix(CYAN, [0.95, 0.88, 2.65], violet * 0.35);
    let stable = if showcase { 1.0 } else { 0.86 + 0.14 * kick };
    let shape = |origin, end, tint, strength, width, profile| CueRay {
        origin,
        end,
        tint,
        strength,
        width,
        profile,
    };
    match motif {
        Signature::Hold => {}
        Signature::Fan => {
            let energetic = stage == Show::Drop || showcase;
            let per_side = if energetic { 8 } else { 4 };
            let rise = smooth01(0.0, if energetic { 3.25 } else { 1.8 }, motion);
            let shade = if energetic {
                0.61 + 0.17 * impact
            } else {
                0.39
            };
            for (i, ray) in rays.iter_mut().take(per_side * 2).enumerate() {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let spoke = (i / 2) as f32 / (per_side - 1) as f32;
                // LSR/CITY: sparse violet comes before a tightly unified green
                // hit. The outer banks arrive first; the inner spokes catch up.
                let onset = (1.0 - spoke) * 0.34;
                let entry = if showcase {
                    1.0
                } else {
                    0.32 + 0.68 * smooth01(0.0, 0.28, motion - onset)
                };
                let hit = if showcase {
                    GREEN
                } else if energetic {
                    mix(GREEN, cool, smooth01(1.35, 3.70, motion))
                } else {
                    mix(UV, cool, rise * 0.42)
                };
                if i / 2 < per_side / 2 {
                    let origin = LASER_POSITIONS[18 + i % 2];
                    let open = if energetic {
                        0.80 + 0.20 * rise
                    } else {
                        0.55 + 0.25 * rise
                    };
                    let x = side * (24.0 + (spoke * 3.6 - 1.0) * 40.0 * open);
                    let y = 25.0 + (PI * (0.16 + spoke * 1.3)).sin() * (8.0 + 11.0 * rise);
                    *ray = shape(
                        origin,
                        Vec3::new(x, y, 44.0),
                        hit,
                        gain * stable * shade * entry * (1.0 - spoke * 0.16),
                        0.27,
                        Profile::Rail,
                    );
                } else {
                    let k = i / 2 - per_side / 2;
                    let station = k % 2;
                    let origin = laser_towers::laser_port(side, station, (k / 2) * 2);
                    let x = -side * (13.0 + 7.0 * k as f32);
                    let y = 28.0 + 2.8 * k as f32 + 6.0 * rise;
                    *ray = shape(
                        origin,
                        Vec3::new(x, y, origin.z + 24.0 + 7.5 * k as f32),
                        hit,
                        gain * stable * shade * entry * 0.77,
                        0.23,
                        Profile::Rail,
                    );
                }
            }
        }
        Signature::Canopy => {
            let spread = if showcase {
                1.0
            } else {
                smooth01(4.0, 5.25, motion)
            };
            for (i, ray) in rays.iter_mut().take(12).enumerate() {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let origin = if side < 0.0 {
                    LASER_POSITIONS[18]
                } else {
                    LASER_POSITIONS[19]
                };
                let height = 24.0 + spread * 4.5;
                if i < 2 {
                    // One quiet X-oriented plane per wing, entirely above
                    // crowd heads; its width and haze taper cost one quad.
                    *ray = shape(
                        origin,
                        Vec3::new(side * 23.5, height, 47.0),
                        cool,
                        gain * (0.098 + 0.035 * spread) * stable,
                        11.0 + 5.5 * spread,
                        Profile::Sheet,
                    );
                } else if i < 8 {
                    let spoke = (i / 2 - 1) as f32 / 2.0;
                    let x = side * (14.0 + 36.0 * spoke);
                    *ray = shape(
                        origin,
                        Vec3::new(x, height + 1.1 + 3.2 * spoke, 52.0),
                        ICE,
                        gain * stable * (0.32 - 0.055 * spoke),
                        0.22,
                        Profile::Rail,
                    );
                } else {
                    let station = (i - 8) / 2;
                    let origin = laser_towers::laser_port(side, station, 1);
                    *ray = shape(
                        origin,
                        Vec3::new(-side * 25.0, 29.0 + spread * 2.8, origin.z + 29.0),
                        ICE,
                        gain * stable * 0.34,
                        0.205,
                        Profile::Rail,
                    );
                }
            }
        }
        Signature::Grid => {
            let fade = if showcase {
                1.0
            } else {
                smooth01(8.0, 8.24, motion) * (1.0 - smooth01(10.0, 10.4, motion))
            };
            // Thunderdome: dual-layer crosshatch at the peak. The straight
            // forward rails flank the center; the cross layer sits higher
            // than the screen and starts at four actual projector towers.
            const LONGITUDINAL: [usize; 6] = [0, 2, 4, 13, 15, 17];
            for (i, ray) in rays.iter_mut().take(12).enumerate() {
                if i < 6 {
                    let origin = LASER_POSITIONS[LONGITUDINAL[i]];
                    *ray = shape(
                        origin,
                        Vec3::new(origin.x, origin.y, 54.0),
                        ICE,
                        gain * fade * stable * 0.36,
                        0.235,
                        Profile::Rail,
                    );
                } else {
                    let j = i - 6;
                    let side = if j % 2 == 0 { -1.0 } else { 1.0 };
                    let station = (j / 2) % 2;
                    let origin = laser_towers::laser_port(side, station, j / 2);
                    *ray = shape(
                        origin,
                        Vec3::new(
                            -side * 37.0,
                            30.5 + 2.2 * (j / 2) as f32,
                            origin.z
                                + 7.0
                                    * (1.0 + (j / 2) as f32)
                                    * if station == 0 { 1.0 } else { -1.0 },
                        ),
                        MINT,
                        gain * fade * stable * 0.37,
                        0.23,
                        Profile::Rail,
                    );
                }
            }
        }
        Signature::TowerCross => {
            let age = if showcase { 0.67 } else { motion - 12.0 };
            let envelope = smooth01(0.02, 0.26, age) * (1.0 - smooth01(1.60, 1.98, age));
            // LASERSHIP: independently gated low ports answer the high gimbal
            // banks on the opposite diagonal. No sweeping beam detaches.
            let half = (age * 2.0).floor() as usize;
            let color = [CYAN, VIOLET, MINT, GOLD];
            for (i, ray) in rays.iter_mut().take(12).enumerate() {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let pair = i / 2;
                let station = pair % 2;
                let lens = pair / 2;
                let low = lens == 2;
                let f = lens as f32;
                let origin = if low {
                    laser_towers::ground_port(side, station)
                } else {
                    laser_towers::laser_port(side, station, lens)
                };
                let lead = (station + i % 2 + usize::from(low)) % 2 == half % 2;
                let rhythm = if showcase || lead { 1.0 } else { 0.26 };
                let traverse = (-0.62 + 1.24 * smooth01(0.0, 2.0, age)) * 5.2;
                let end = Vec3::new(
                    -side * (23.0 + 4.1 * f),
                    if low {
                        31.5 + 2.0 * station as f32
                    } else {
                        26.0 + 4.8 * f
                    },
                    origin.z + 13.0 + 7.0 * f + traverse,
                );
                *ray = shape(
                    origin,
                    end,
                    color[(station + lens + half) % color.len()],
                    gain * envelope * stable * rhythm * (0.46 + 0.13 * kick),
                    if low { 0.205 } else { 0.255 },
                    Profile::Rail,
                );
            }
        }
    }
}

fn corners(ray: CueRay, view: Vec3, wide: bool) -> [Vec3; 4] {
    if matches!(ray.profile, Profile::Sheet) {
        let root = Vec3::X * 0.28;
        let edge = Vec3::X * ray.width;
        return [
            ray.origin - root,
            ray.origin + root,
            ray.end + edge,
            ray.end - edge,
        ];
    }
    let dir = (ray.end - ray.origin).normalize_or_zero();
    let mut side = dir.cross(view - ray.origin);
    // When viewed almost down the beam axis choose a non-degenerate basis.
    if side.length_squared() < 1e-6 {
        side = dir.cross(if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y });
    }
    let axis = side.normalize_or_zero();
    let start = axis
        * if wide {
            0.15
        } else if matches!(ray.profile, Profile::Rail) {
            ray.width
        } else {
            ray.width * 0.42
        };
    let end = axis * ray.width;
    [
        ray.origin - start,
        ray.origin + start,
        ray.end + end,
        ray.end - end,
    ]
}

pub(super) fn draw_ribbons(
    time: Res<Time>,
    mut qa: Local<Option<(bool, f32)>>,
    show: Res<LightShow>,
    rig: Res<RigState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut batch: Query<(&RibbonRig, &mut Visibility)>,
) {
    let Ok((batch, mut vis)) = batch.single_mut() else {
        return;
    };
    let lasers = rig
        .laser_state
        .iter()
        .zip(rig.laser_ref)
        .map(|(&(_, _, origin, dir), rgba)| CueRay {
            origin,
            end: origin + dir * 58.0,
            tint: [rgba[0], rgba[1], rgba[2]],
            strength: rgba[3],
            width: 0.28,
            profile: Profile::Beam,
        });
    let rays = lasers.chain(rig.beat_lights).map(|ray| {
        if ray.tint.into_iter().fold(0.0, f32::max) * ray.strength > 0.002 {
            ray
        } else {
            CueRay::OFF
        }
    });
    let (qa_on, next) =
        qa.get_or_insert_with(|| (crate::qa_value("lights").as_deref() == Some("1"), 0.0));
    let now = time.elapsed_secs();
    if *qa_on && now >= *next {
        *next = now + 0.12;
        let mut counts = [0; 6];
        for (i, ray) in rays.clone().enumerate() {
            if ray.strength > 0.0 {
                counts[if i < LASER_COUNT {
                    0
                } else if i < LASER_COUNT + BEAT_RAY_COUNT {
                    1
                } else if i < LASER_COUNT + MICRO_START {
                    2
                } else {
                    5
                }] += 1;
                if i < 18 && rig.vertical_lasers {
                    counts[3] += 1;
                }
            }
        }
        report(counts);
    }
    if !rays.clone().any(|ray| ray.strength > 0.0) {
        set_vis(&mut vis, Visibility::Hidden);
        return;
    }
    let Some((pos, color)) = dyn_pos_color(&mut meshes, &batch.0) else {
        return;
    };
    for (slot, ray) in rays.enumerate() {
        let wide = (LASER_COUNT + BEAT_RAY_COUNT..LASER_COUNT + MICRO_START).contains(&slot);
        let points = if ray.strength > 0.0 {
            corners(ray, show.cam_pos, wide)
        } else {
            [Vec3::ZERO; 4]
        };
        // Add blend uses straight alpha, so fold values > 1 into HDR RGB.
        let gain = ray.strength.max(1.0);
        write_quad(
            pos,
            color,
            slot,
            points,
            [
                ray.tint[0] * gain,
                ray.tint[1] * gain,
                ray.tint[2] * gain,
                ray.strength.clamp(0.0, 1.0),
            ],
        );
        if (LASER_COUNT..LASER_COUNT + BEAT_RAY_COUNT).contains(&slot) || slot >= LASER_COUNT + MICRO_START {
            // Profiles tune optical falloff in the same vertices.
            let tail = match ray.profile {
                Profile::Beam => 0.12,
                Profile::Rail => 0.57,
                Profile::Sheet => 0.36,
            };
            color[slot * 4 + 2][3] *= tail;
            color[slot * 4 + 3][3] *= tail;
        }
    }
    set_vis(&mut vis, Visibility::Inherited);
}

#[cfg(target_arch = "wasm32")]
fn report(counts: [u32; 6]) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalTestLighting)]
        fn test_lighting(base: u32, sync: u32, washes: u32, vertical: u32, curve: u32, micro: u32);
    }
    test_lighting(counts[0], counts[1], counts[2], counts[3], counts[4], counts[5]);
}

#[cfg(not(target_arch = "wasm32"))]
fn report(_: [u32; 6]) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_windows_hold_distinct_motifs_without_filling_every_phrase() {
        assert_eq!(drop_signature(-0.01, 1.0), None);
        assert_eq!(drop_signature(0.02, 0.5), Some(Signature::Fan));
        assert_eq!(drop_signature(4.01, 0.5), Some(Signature::Canopy));
        assert_eq!(drop_signature(8.2, 0.6), None);
        assert_eq!(drop_signature(8.2, 0.9), Some(Signature::Grid));
        assert_eq!(drop_signature(11.0, 0.9), None);
        assert_eq!(drop_signature(13.0, 0.9), Some(Signature::TowerCross));
        assert_eq!(drop_signature(20.0, 0.9), None);
    }

    #[test]
    fn foreground_washes_leave_space_for_each_motif() {
        let count = |motif| {
            (0..4)
                .filter(|&pair| floor_wash_gain(motif, pair) > 0.0)
                .count()
        };
        assert_eq!(count(None), 4);
        assert_eq!(count(Some(Signature::Fan)), 2);
        for motif in [Signature::Grid, Signature::Canopy, Signature::TowerCross] {
            assert_eq!(count(Some(motif)), 1);
            assert!(moving_wash_gain(Some(motif)) < 0.7);
        }
        assert_eq!(count(Some(Signature::Hold)), 0);
        assert_eq!(floor_wash_gain(Some(Signature::Fan), 4), 0.0);
        assert!(floor_wash_gain(Some(Signature::Canopy), 4) > 0.0);
    }

    #[test]
    fn dense_signatures_replace_instead_of_stacking_foreground_layers() {
        for pair in 0..9 {
            assert_eq!(
                base_signature_gain(Some(Signature::Fan), pair, true) > 0.0,
                pair == 0
            );
            assert_eq!(base_signature_gain(Some(Signature::Fan), pair, false), 0.0);
            assert_eq!(base_signature_gain(Some(Signature::Grid), pair, true), 0.0);
            assert_eq!(base_signature_gain(None, pair, true), 1.0);
        }
        let full = 0.22;
        assert!(moving_wash_density(Some(Signature::Fan), full) <= full * 0.61);
        assert!(moving_wash_density(Some(Signature::Grid), full) <= full * 0.61);
        assert_eq!(moving_wash_density(None, full), full);
    }

    #[test]
    fn showcase_fixed_budget_and_high_sheets() {
        let draw = |sig| {
            let mut rays = [CueRay::OFF; BEAT_RAY_COUNT];
            draw_signature(
                &mut rays,
                sig,
                1.0,
                Show::Drop,
                1.0,
                0.8,
                0.3,
                true,
                [0.1, 0.3, 0.8],
                [0.9, 0.2, 0.4],
            );
            rays
        };
        let fan = draw(Signature::Fan);
        for pair in fan.chunks_exact(2) {
            assert!((pair[0].origin.x + pair[1].origin.x).abs() < 1e-5);
            assert!((pair[0].end.x + pair[1].end.x).abs() < 1e-5);
            assert!(pair[0].strength > 0.0);
        }
        let canopy = draw(Signature::Canopy);
        assert_eq!(
            canopy
                .iter()
                .filter(|r| matches!(r.profile, Profile::Sheet))
                .count(),
            2
        );
        assert!(
            canopy[..2]
                .iter()
                .all(|r| r.origin.y > 22.0 && r.end.y > 22.0)
        );
        let grid = draw(Signature::Grid);
        assert_eq!(
            grid.iter()
                .filter(|r| r.strength > 0.0 && r.end.y >= 30.0)
                .count(),
            12
        );
        let crossed = draw(Signature::TowerCross);
        assert_eq!(crossed.iter().filter(|r| r.strength > 0.0).count(), 12);
        for (i, ray) in crossed.iter().take(12).enumerate() {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let lens = i / 4;
            let station = i / 2 % 2;
            let expected = if lens == 2 {
                laser_towers::ground_port(side, station)
            } else {
                laser_towers::laser_port(side, station, lens)
            };
            assert_eq!(ray.origin, expected);
            assert!(ray.origin.x * ray.end.x < 0.0 && ray.end.y >= 26.0);
        }
        assert!(draw(Signature::Hold).iter().all(|r| r.strength == 0.0));
    }
}
