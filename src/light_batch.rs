// Additive ribbons: one texture, material and mesh for the whole animated rig.
// A baked core and penumbra replace stacked geometry and point particles.
use super::*;

pub(super) const BEAT_RAY_COUNT: usize = 12;
pub(super) const WASH_COUNT: usize = 8;
pub(super) const EXTRA_COUNT: usize = BEAT_RAY_COUNT + WASH_COUNT;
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
    // For a visual figure only: matched cross sections at neighboring
    // vertices keep the rendered ribbon continuous between its segments.
    curve_tangents: Option<[Vec3; 2]>,
}
impl CueRay {
    pub const OFF: Self = Self {
        origin: Vec3::ZERO,
        end: Vec3::ZERO,
        tint: [0.0; 3],
        strength: 0.0,
        width: 0.0,
        profile: Profile::Beam,
        curve_tangents: None,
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
    Arch,
    Hold,
}

fn requested_signature() -> Option<Signature> {
    static OVERRIDE: std::sync::OnceLock<Option<Signature>> = std::sync::OnceLock::new();
    *OVERRIDE.get_or_init(|| match crate::qa_value("laser").as_deref() {
        Some("fan") => Some(Signature::Fan),
        Some("canopy") => Some(Signature::Canopy),
        Some("grid") => Some(Signature::Grid),
        Some("arch") => Some(Signature::Arch),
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
        Some(Signature::Arch)
    } else {
        None
    }
}

fn pre_drop_hold(music: &Music, show: &LightShow) -> bool {
    show.locked_drop_beat.map(|beat| beat - music.beat_total)
        .or_else(|| music.drop_beats_remaining())
        .is_some_and(|remaining| (0.0..0.92).contains(&remaining))
}

pub(super) fn signature(stage: Show, music: &Music, show: &LightShow) -> Option<Signature> {
    if !music.playing || music.silence || music.silence_stage >= 2 || music.resuming_view
        || show.master < 0.01 || matches!(stage, Show::Idle | Show::Low | Show::Breakdown)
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
        Some(Signature::Arch) => 0.56,
        Some(Signature::Hold) => 0.30,
        None => 1.0,
    }
}

pub(super) fn moving_wash_density(motif: Option<Signature>, full: f32) -> f32 {
    if matches!(motif, Some(Signature::Fan | Signature::Grid)) {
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
        Some(Signature::Arch) => 0.64,
        Some(Signature::Hold) => 0.52,
        None => 1.0,
    }
}

fn floor_wash_gain(motif: Option<Signature>, pair: usize) -> f32 {
    match motif {
        Some(Signature::Fan) if matches!(pair, 1 | 3) => 0.73,
        Some(Signature::Fan) => 0.0,
        Some(Signature::Canopy | Signature::Grid | Signature::Arch) if pair == 3 => 0.49,
        Some(Signature::Canopy | Signature::Grid | Signature::Arch | Signature::Hold) => 0.0,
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
        let tile = if i < LASER_COUNT + BEAT_RAY_COUNT {
            0.0
        } else {
            TILE as f32
        };
        let sync_slot = (LASER_COUNT..LASER_COUNT + BEAT_RAY_COUNT).contains(&i);
        // Sync slots can become adjoining quads. Sample a constant atlas
        // row to prevent the texture's end taper from repeating at every join.
        // Straight sync hits get their fade in vertex alpha instead.
        let (v0, v1) = if sync_slot { (0.18, 0.18) } else { (v, 1.0 - v) };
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
) -> [CueRay; EXTRA_COUNT] {
    let mut rays = [CueRay::OFF; EXTRA_COUNT];
    if !music.playing || music.silence || music.silence_stage >= 2 || show.master < 0.01 {
        return rays;
    }
    let beat = music.beat_in_bar() as usize;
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
    let bass = music.instruments.bass.clamp(0.0, 1.0);
    let hi = music.hand.eq_high_k().clamp(0.0, 1.25);
    let is_drop = stage == Show::Drop;
    let local = music.beat_total.rem_euclid(4.0) - 2.0;
    if let Some(motif) = signature_motif {
        // The richest local beats articulate geometry, not stronger strobes.
        let audio = music.audio_detail.as_ref();
        let texture_gain = audio.map_or(1.0, |detail| {
            if detail.silence { 0.88 } else {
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
        let gain = master * hi * texture_gain;
        draw_signature(
            &mut rays[..BEAT_RAY_COUNT], motif, motion, stage, gain, kick, impact, showcase, field, accent,
        );
    } else if !music.resuming_view {
        let figure = if is_drop && (0.0..2.0).contains(&local) {
            match bar {
                2 => Some(Figure::Iris),
                6 => Some(Figure::Wave),
                _ => None,
            }
        } else {
            None
        };
        if let Some(figure) = figure {
            draw_figure(&mut rays[..BEAT_RAY_COUNT], figure, local, field, accent, master * hi, kick);
        } else {
        for (i, ray) in rays[..BEAT_RAY_COUNT].iter_mut().enumerate() {
            let pair = i / 2;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let strength = match stage {
                Show::Drop if beat == 0 => (0.95 * kick + 0.23 * impact) * (1.0 - pair as f32 * 0.045),
                Show::Drop if pair % 2 == beat % 2 => 0.82 * kick,
                Show::Drop if pair == (beat + bar) % 6 => 0.47 * offbeat,
                Show::High if pair % 3 == (beat + bar) % 3 => 0.73 * kick,
                Show::Buildup if pair % 3 == (beat + bar) % 3 => 0.57 * kick,
                Show::Buildup if show.smooth_energy > 0.62 && pair == (beat + bar + 1) % 6 => {
                    0.35 * offbeat
                }
                Show::Groove if pair == (beat + bar) % 6 => 0.46 * kick,
                _ => 0.0,
            } * master
                * hi;
            if strength < 0.017 {
                continue;
            }
            let f = pair as f32 / 5.0;
            // Wide sky fan on the drop; crossed, tighter fills while building.
            let cross = if is_drop && (bar % 2 == 0 || beat == 0) {
                side
            } else {
                -side
            };
            let origin = Vec3::new(side * (22.0 + 26.0 * f), 22.0 + 9.0 * (1.0 - f), -27.5);
            let target = Vec3::new(
                cross * (8.0 + 35.0 * f),
                9.0 + 27.0 * f + if is_drop { 12.0 } else { 0.0 },
                27.0,
            );
            let tint = emissive(
                mix(field, accent, if pair % 3 == 0 { 0.82 } else { 0.20 }),
                2.35,
            );
            *ray = CueRay {
                origin,
                end: origin + (target - origin).normalize() * 67.0,
                tint: [tint.red + 0.12, tint.green + 0.12, tint.blue + 0.12],
                strength,
                width: if is_drop { 0.30 } else { 0.25 },
                profile: Profile::Beam,
            curve_tangents: None,
            };
        }
        }
    }
    if skip_washes {
        return rays;
    }
    let sweep = (music.beat_total.rem_euclid(16.0) * PI / 8.0).sin();
    for (i, ray) in rays[BEAT_RAY_COUNT..].iter_mut().enumerate() {
        let pair = i / 2;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let strength = match stage {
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
        } * master
            * floor_wash_gain(signature_motif, pair);
        if strength < 0.017 {
            continue;
        }
        let f = pair as f32 / 3.0;
        let front = if is_drop { 5.0 } else { 0.0 };
        let origin = Vec3::new(side * (8.5 + 14.0 * f), 27.0 + 5.0 * f, -24.0);
        let end = Vec3::new(
            side * (5.0 + 23.0 * f) + sweep * (2.0 + 3.0 * f),
            0.093,
            -14.0 + 22.0 * f + front,
        );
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
            width: if matches!(stage, Show::Breakdown | Show::Low) {
                3.2
            } else {
                2.0 + 0.5 * f
            },
            profile: Profile::Beam,
        curve_tangents: None,
        };
    }
    rays
}

fn draw_signature(
    rays: &mut [CueRay], motif: Signature, motion: f32, stage: Show,
    gain: f32, kick: f32, impact: f32, showcase: bool, field: [f32; 3], accent: [f32; 3],
) {
    // Palette stays recognizable through deck EQ changes: core color is
    // architectural cold light, with warm cross-rails only in the grid.
    const CYAN: [f32; 3] = [0.21, 1.52, 2.65];
    const ICE: [f32; 3] = [0.76, 1.56, 2.48];
    const GOLD: [f32; 3] = [2.08, 1.30, 0.38];
    let palette = mix(field, accent, 0.47);
    let violet = (palette[0] * 0.75 + palette[2] - palette[1]).clamp(0.0, 1.0);
    let cool = mix(CYAN, [0.95, 0.88, 2.65], violet * 0.35);
    let stable = if showcase { 1.0 } else { 0.86 + 0.14 * kick };
    let shape = |origin, end, tint, strength, width, profile| CueRay {
        origin, end, tint, strength, width, profile, curve_tangents: None,
    };
    match motif {
        Signature::Hold => {}
        Signature::Fan => {
            let energetic = stage == Show::Drop || showcase;
            let per_side = if energetic { 6 } else { 3 };
            let rise = smooth01(0.0, if energetic { 3.25 } else { 1.8 }, motion);
            let shade = if energetic { 0.61 + 0.17 * impact } else { 0.39 };
            for (i, ray) in rays.iter_mut().take(per_side * 2).enumerate() {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let spoke = (i / 2) as f32 / (per_side - 1) as f32;
                // Real wing positions, never centered in front of the LED wall.
                let origin = if side < 0.0 { LASER_POSITIONS[18] } else { LASER_POSITIONS[19] };
                let open = if energetic { 0.80 + 0.20 * rise } else { 0.43 + 0.27 * rise };
                let x = side * (31.0 + (spoke * 2.0 - 1.0) * 43.0 * open);
                let y = 17.0 + (PI * (0.14 + spoke * 0.72)).sin() * (11.0 + 11.0 * rise);
                *ray = shape(origin, Vec3::new(x, y, 47.0), cool,
                    gain * stable * shade * (1.0 - spoke * 0.16), 0.29, Profile::Rail);
            }
        }
        Signature::Canopy => {
            let spread = if showcase { 1.0 } else { smooth01(4.0, 5.25, motion) };
            for (i, ray) in rays.iter_mut().take(10).enumerate() {
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let origin = if side < 0.0 { LASER_POSITIONS[18] } else { LASER_POSITIONS[19] };
                let height = 24.0 + spread * 4.5;
                if i < 2 {
                    // One quiet X-oriented plane per wing, entirely above
                    // crowd heads; its width and haze taper cost one quad.
                    *ray = shape(origin, Vec3::new(side * 23.5, height, 47.0), cool,
                        gain * (0.098 + 0.035 * spread) * stable, 11.0 + 5.5 * spread,
                        Profile::Sheet);
                } else {
                    let spoke = (i / 2 - 1) as f32 / 3.0;
                    let x = side * (14.0 + 36.0 * spoke);
                    *ray = shape(origin, Vec3::new(x, height + 1.1 + 3.2 * spoke, 52.0), ICE,
                        gain * stable * (0.32 - 0.055 * spoke), 0.22, Profile::Rail);
                }
            }
        }
        Signature::Grid => {
            let fade = if showcase { 1.0 } else {
                smooth01(8.0, 8.24, motion) * (1.0 - smooth01(10.0, 10.4, motion))
            };
            // Six longitudinal rails from roof fixtures cross six transverse
            // rails near roof height; no horizontal band through the DJ.
            const LONGITUDINAL: [usize; 6] = [1, 3, 6, 11, 14, 16];
            for (i, ray) in rays.iter_mut().enumerate() {
                if i < 6 {
                    let origin = LASER_POSITIONS[LONGITUDINAL[i]];
                    *ray = shape(origin, Vec3::new(origin.x, origin.y, 54.0), ICE,
                        gain * fade * stable * 0.36, 0.235, Profile::Rail);
                } else {
                    let z = -15.5 + (i - 6) as f32 * 13.0;
                    let s = if i % 2 == 0 { -1.0 } else { 1.0 };
                    *ray = shape(Vec3::new(s * 40.0, 30.46, z), Vec3::new(-s * 40.0, 30.46, z),
                        GOLD, gain * fade * stable * 0.30, 0.215, Profile::Rail);
                }
            }
        }
        Signature::Arch => {
            // A virtual light sculpture, not a claim that the real laser
            // changed direction in mid-air. Two coherent raised trails.
            let u = if showcase { 0.85 } else { motion - 12.0 };
            // The curve helper converts its inputs from sRGB; avoid feeding
            // it HDR-linear values from the straight-ray palette.
            draw_figure(
                rays, Figure::Iris, u, [0.22, 0.68, 0.88], [0.68, 0.83, 0.95],
                gain * 0.81, kick,
            );
        }
    }
}

#[derive(Clone, Copy)]
enum Figure {
    Iris,
    Wave,
}

// A screen-style light graphic in the virtual scene, not rays from a
// physical emitter. Two strokes share the twelve straight-sync slots.
fn draw_figure(
    rays: &mut [CueRay], figure: Figure, local: f32, field: [f32; 3], accent: [f32; 3],
    master: f32, kick: f32,
) {
    const SEGMENTS: usize = BEAT_RAY_COUNT / 2;
    let envelope = smooth01(0.04, 0.25, local) * (1.0 - smooth01(1.62, 1.98, local));
    let strength = (0.61 + 0.30 * kick) * envelope * master;
    if strength <= 0.017 {
        return;
    }
    let span = 23.0 + 3.0 * envelope;
    let drift = (local * PI).sin() * 0.20;
    for (rail, pair) in rays.chunks_exact_mut(SEGMENTS).enumerate() {
        let sign = if rail == 0 { 1.0 } else { -1.0 };
        let tint = emissive(mix(field, accent, if rail == 0 { 0.76 } else { 0.25 }), 2.7);
        let nodes: [(Vec3, Vec3); SEGMENTS + 1] = std::array::from_fn(|i| {
            let part = i as f32 / SEGMENTS as f32;
            let x = (part * 2.0 - 1.0) * span;
            let (height, dydt) = match figure {
                Figure::Iris => {
                    let (s, c) = (PI * part).sin_cos();
                    let amplitude = if rail == 0 { 9.4 } else { -6.2 };
                    (amplitude * s, amplitude * PI * c)
                }
                Figure::Wave => {
                    let (s, c) = (2.0 * PI * part - local * PI * 0.92).sin_cos();
                    (4.8 * s + sign * 2.2, 9.6 * PI * c)
                }
            };
            (
                Vec3::new(x, 24.0 + height + envelope * 1.2, -9.0 + x * drift + rail as f32 * 0.14),
                Vec3::new(2.0 * span, dydt, 2.0 * span * drift),
            )
        });
        for (i, ray) in pair.iter_mut().enumerate() {
            let (origin, from) = nodes[i];
            let (end, to) = nodes[i + 1];
            *ray = CueRay {
                origin, end,
                tint: [tint.red + 0.24, tint.green + 0.24, tint.blue + 0.24],
                strength,
                width: 0.36,
                profile: Profile::Beam,
                curve_tangents: Some([from, to]),
            };
        }
    }
}
fn view_side(tangent: Vec3, position: Vec3, view: Vec3) -> Vec3 {
    let side = tangent.cross(view - position);
    if side.length_squared() < 1e-6 {
        tangent.cross(if tangent.y.abs() > tangent.x.abs() { Vec3::X } else { Vec3::Y })
            .normalize_or_zero()
    } else {
        side.normalize_or_zero()
    }
}
fn corners(ray: CueRay, view: Vec3, wide: bool) -> [Vec3; 4] {
    if matches!(ray.profile, Profile::Sheet) {
        let root = Vec3::X * 0.28;
        let edge = Vec3::X * ray.width;
        return [ray.origin - root, ray.origin + root, ray.end + edge, ray.end - edge];
    }
    if let Some([from, to]) = ray.curve_tangents {
        let start = view_side(from, ray.origin, view) * ray.width;
        let end = view_side(to, ray.end, view) * ray.width;
        return [ray.origin - start, ray.origin + start, ray.end + end, ray.end - end];
    }
    let dir = (ray.end - ray.origin).normalize_or_zero();
    let mut side = dir.cross(view - ray.origin);
    // When viewed almost down the beam axis choose a non-degenerate basis.
    if side.length_squared() < 1e-6 {
        side = dir.cross(if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y });
    }
    let axis = side.normalize_or_zero();
    let start = axis * if wide { 0.15 } else if matches!(ray.profile, Profile::Rail) {
        ray.width
    } else { ray.width * 0.42 };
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
        curve_tangents: None,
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
        let mut counts = [0; 5];
        for (i, ray) in rays.clone().enumerate() {
            if ray.strength > 0.0 {
                counts[if i < LASER_COUNT {
                    0
                } else if i < LASER_COUNT + BEAT_RAY_COUNT {
                    1
                } else {
                    2
                }] += 1;
                if i < 18 && rig.vertical_lasers {
                    counts[3] += 1;
                }
                if ray.curve_tangents.is_some() {
                    counts[4] += 1;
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
        let wide = slot >= LASER_COUNT + BEAT_RAY_COUNT;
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
        if (LASER_COUNT..LASER_COUNT + BEAT_RAY_COUNT).contains(&slot)
            && ray.curve_tangents.is_none()
        {
            // Profiles tune optical falloff in the same vertices; curved
            // strips keep matching alpha at joins.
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
fn report(counts: [u32; 5]) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalTestLighting)]
        fn test_lighting(base: u32, sync: u32, washes: u32, vertical: u32, curve: u32);
    }
    test_lighting(counts[0], counts[1], counts[2], counts[3], counts[4]);
}

#[cfg(not(target_arch = "wasm32"))]
fn report(_: [u32; 5]) {}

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
        assert_eq!(drop_signature(13.0, 0.9), Some(Signature::Arch));
        assert_eq!(drop_signature(20.0, 0.9), None);
    }

    #[test]
    fn foreground_washes_leave_space_for_each_motif() {
        let count = |motif| (0..4).filter(|&pair| floor_wash_gain(motif, pair) > 0.0).count();
        assert_eq!(count(None), 4);
        assert_eq!(count(Some(Signature::Fan)), 2);
        for motif in [Signature::Grid, Signature::Canopy, Signature::Arch] {
            assert_eq!(count(Some(motif)), 1);
            assert!(moving_wash_gain(Some(motif)) < 0.7);
        }
        assert_eq!(count(Some(Signature::Hold)), 0);
    }

    #[test]
    fn dense_signatures_replace_instead_of_stacking_foreground_layers() {
        for pair in 0..9 {
            assert_eq!(base_signature_gain(Some(Signature::Fan), pair, true) > 0.0, pair == 0);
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
            draw_signature(&mut rays, sig, 1.0, Show::Drop, 1.0, 0.8, 0.3, true,
                [0.1, 0.3, 0.8], [0.9, 0.2, 0.4]);
            rays
        };
        let fan = draw(Signature::Fan);
        for pair in fan.chunks_exact(2) {
            assert!((pair[0].origin.x + pair[1].origin.x).abs() < 1e-5);
            assert!((pair[0].end.x + pair[1].end.x).abs() < 1e-5);
            assert!(pair[0].strength > 0.0);
        }
        let canopy = draw(Signature::Canopy);
        assert_eq!(canopy.iter().filter(|r|matches!(r.profile, Profile::Sheet)).count(), 2);
        assert!(canopy[..2].iter().all(|r|r.origin.y > 22.0 && r.end.y > 22.0));
        let grid = draw(Signature::Grid);
        assert!(grid.iter().all(|r|r.strength > 0.0 && r.origin.y >= 30.0 && r.end.y >= 30.0));
        assert!(draw(Signature::Arch).iter().all(|r|r.curve_tangents.is_some()));
        assert!(draw(Signature::Hold).iter().all(|r|r.strength == 0.0));
    }
}
