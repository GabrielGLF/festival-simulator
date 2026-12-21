//! Claims existing on-field NPCs for the local LIVE bridge, without shipping names
//! or chat text into the renderer. One pooled accent mesh; no new lights or passes.
use super::Chunk;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::transform::TransformSystems;
use serde::{Deserialize, Serialize};

pub(super) const SLOT_COUNT: usize = 24;
const LABEL_COUNT: usize = 8;
const QUADS: usize = 4;
const POSITIONS: usize = SLOT_COUNT * QUADS * 4;
const MAX_JSON: usize = 4096;

#[derive(Clone, Copy)]
pub(super) struct Site {
    pub chunk: Entity,
    pub head: Vec3,
}
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind { Chat, Gift }
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
struct Slot {
    slot: usize,
    kind: Kind,
    strength: u8,
    #[serde(default)]
    rev: u32,
}
#[derive(Clone, Copy)]
struct Active { data: Slot, since: f32 }
#[derive(Clone, Copy, Serialize)]
struct Label { slot: usize, x: f32, y: f32, visible: bool }
#[derive(Component)]
struct AccentMesh;
#[derive(Resource)]
struct Audience {
    sites: [Option<Site>; SLOT_COUNT],
    live: [Option<Active>; SLOT_COUNT],
    mesh: Handle<Mesh>,
    next_poll: f32,
    next_effect: f32,
    next_labels: f32,
    ever_visible: bool,
    warming: bool,
    labels: Vec<u8>,
}

pub(super) fn register(app: &mut App) {
    // Pose needs the same propagated camera and crowd used by this render.
    app.add_systems(PostUpdate, update.after(TransformSystems::Propagate));
}

pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sites: [Option<Site>; SLOT_COUNT],
) {
    if sites.iter().all(Option::is_none) { return; }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList, RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; POSITIONS]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; POSITIONS]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; POSITIONS]);
    let indices = (0..(POSITIONS / 4) as u32).flat_map(|i| {
        let b = i * 4;
        [b, b + 1, b + 2, b, b + 2, b + 3]
    }).collect::<Vec<_>>();
    mesh.insert_indices(Indices::U32(indices));
    let mesh = meshes.add(mesh);
    crate::vertex_stream::register(&mesh);
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });
    // Queue this exact additive COLOR-vertex pipeline during scene startup.
    // All positions/colors are zero initially, so prewarm draws are invisible.
    let warming = crate::backend_name() == "webgpu";
    let visibility = if warming { Visibility::Visible } else { Visibility::Hidden };
    commands.spawn((
        AccentMesh, Mesh3d(mesh.clone()), MeshMaterial3d(material),
        Transform::IDENTITY, visibility, NoFrustumCulling,
    ));
    commands.insert_resource(Audience {
        sites,
        live: [None; SLOT_COUNT], mesh,
        next_poll: 0.0, next_effect: 0.0, next_labels: 0.0,
        ever_visible: false, warming, labels: Vec::with_capacity(1500),
    });
}

fn parse_snapshot(raw: &str) -> Option<[Option<Slot>; SLOT_COUNT]> {
    if raw.is_empty() || raw.len() > MAX_JSON { return None; }
    let mut slots = [None; SLOT_COUNT];
    // Only parse/allocate when the JavaScript bridge has a new snapshot.
    for item in serde_json::from_str::<Vec<Slot>>(raw).ok()? {
        if item.slot < SLOT_COUNT && (1..=3).contains(&item.strength) {
            slots[item.slot] = Some(item);
        }
    }
    Some(slots)
}

fn corners(c: Vec3, x: Vec3, y: Vec3) -> [Vec3; 4] {
    [c - x - y, c + x - y, c + x + y, c - x + y]
}

fn axes(camera: &GlobalTransform) -> (Vec3, Vec3, Vec3) {
    let rot = camera.rotation();
    (rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z)
}

fn avatar_quads(
    origin: Vec3, arm_side: f32, cam_axes: (Vec3, Vec3, Vec3), active: Active, now: f32,
) -> [([Vec3; 4], [f32; 4]); QUADS] {
    let (right, up, toward) = cam_axes;
    let age = (now - active.since).max(0.0);
    let gift = active.data.kind == Kind::Gift;
    let amp = if gift { 0.22 } else { 0.09 };
    let pulse = 0.78 + 0.22 * (age * if gift { 4.0 } else { 3.0 }).sin();
    let strength = (active.data.strength as f32 - 1.0) * 0.13 + 1.0;
    let intro = (age * 10.0).clamp(0.0, 1.0);
    let height = (0.23 + amp * pulse) * intro;
    let hand = origin + Vec3::new(arm_side * 0.26, height - 0.11, 0.04) + toward * 0.055;
    let band_start = origin + Vec3::new(arm_side * 0.22, -0.32, 0.0) + toward * 0.06;
    let band_mid = band_start.lerp(hand, 0.72);
    let arm = (hand - band_start) * 0.15;
    let tint = if gift { [1.85, 0.66, 0.09] } else { [0.06, 0.95, 1.38] };
    let rgba = |a: f32| [tint[0], tint[1], tint[2], a * intro * pulse * strength];
    let lift = up * 0.15 * pulse;
    let empty = ([Vec3::ZERO; 4], [0.0; 4]);
    [
        // Small screen and bracelet immediately above the same NPC, not a
        // duplicated body plane or glow unconstrained by depth.
        (corners(hand, right * 0.066, up * 0.092), rgba(0.84)),
        (corners(band_mid, right * 0.038, arm), rgba(0.49)),
        if gift { (corners(hand + right * 0.13 + lift, right * 0.026, up * 0.026), rgba(0.58)) } else { empty },
        if gift { (corners(hand - right * 0.12 + lift * 0.65, right * 0.018, up * 0.018), rgba(0.38)) } else { empty },
    ]
}

fn label_candidate(
    camera: &Camera, tr: &GlobalTransform, clip: Rect, head: Vec3, slot: usize,
) -> Option<(f32, Label)> {
    let eye = tr.translation();
    let distance_sq = eye.distance_squared(head);
    // The visible audience is in front of the stage. Avoid drawing HTML text
    // through the booth/scenery or where the person is too distant to resolve.
    if !(5.0f32.powi(2)..=96.0f32.powi(2)).contains(&distance_sq)
        || eye.y < 2.6 || eye.x.abs() > 60.0 || eye.z < -17.0
    { return None; }
    let pixel = camera.world_to_viewport(tr, head + Vec3::Y * 0.58).ok()?;
    let size = clip.size();
    if size.min_element() <= 1.0 { return None; }
    let uv = (pixel - clip.min) / size;
    if !uv.is_finite() || !(0.045..=0.955).contains(&uv.x) || !(0.07..=0.91).contains(&uv.y) {
        return None;
    }
    Some((distance_sq, Label { slot, x: uv.x, y: uv.y, visible: true }))
}

fn update(
    time: Res<Time>,
    audience: Option<ResMut<Audience>>,
    chunks: Query<(&GlobalTransform, &Visibility), With<Chunk>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut entity: Query<&mut Visibility, (With<AccentMesh>, Without<Chunk>)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut scene) = audience else { return; };
    let now = time.elapsed_secs();
    if now >= scene.next_poll {
        scene.next_poll = now + 0.095;
        if let Some(snapshot) = parse_snapshot(&read_scene()) {
            for (current, next) in scene.live.iter_mut().zip(snapshot) {
                *current = next.map(|data| {
                    current.filter(|a| a.data == data).unwrap_or(Active { data, since: now })
                });
            }
            scene.next_effect = now;
            scene.next_labels = now;
        }
    }
    let active = scene.live.iter().any(Option::is_some);
    let warmup_done = scene.warming && now >= 1.75;
    if warmup_done { scene.warming = false; }
    if !active {
        if scene.ever_visible || warmup_done {
            if let Ok(mut vis) = entity.single_mut() { *vis = Visibility::Hidden; }
        }
        if scene.ever_visible {
            write_labels("[]");
            scene.ever_visible = false;
        }
        return;
    }

    let update_effects = now >= scene.next_effect;
    let update_labels = now >= scene.next_labels;
    if !update_effects && !update_labels { return; }
    let camera = camera.single().ok().filter(|(c, _)| c.is_active);
    let Some((camera, tr)) = camera else {
        if scene.ever_visible {
            if let Ok(mut vis) = entity.single_mut() { *vis = Visibility::Hidden; }
            write_labels("[]");
            scene.ever_visible = false;
        }
        return;
    };
    let cam_axes = axes(tr);
    let clip = camera.logical_viewport_rect();
    let mut heads = [None; SLOT_COUNT];
    for (i, head) in heads.iter_mut().enumerate() {
        if scene.live[i].is_none() { continue; }
        if let Some(site) = scene.sites[i] {
            if let Ok((global, vis)) = chunks.get(site.chunk) {
                if *vis != Visibility::Hidden && global.scale().y > 0.5 {
                    *head = Some(global.transform_point(site.head));
                }
            }
        }
    }

    if update_effects {
        scene.next_effect = now + 0.035;
        if let Some(mesh) = crate::vertex_stream::mesh_mut(&mut meshes, &scene.mesh) {
            let mut any = false;
            for (i, head) in heads.iter().copied().enumerate() {
                let start = i * QUADS * 4;
                let end = start + QUADS * 4;
                let Some((head, active)) = head.zip(scene.live[i]) else {
                    if let Some(VertexAttributeValues::Float32x3(p)) =
                        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
                    { p[start..end].fill([0.0; 3]); }
                    if let Some(VertexAttributeValues::Float32x4(c)) =
                        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
                    { c[start..end].fill([0.0; 4]); }
                    continue;
                };
                any = true;
                let quads = avatar_quads(head, if i % 2 == 0 { -1.0 } else { 1.0 },
                                        cam_axes, active, now);
                if let Some(VertexAttributeValues::Float32x3(p)) =
                    mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
                {
                    for (dst, (quad, _)) in p[start..end].chunks_exact_mut(4).zip(quads) {
                        for (out, v) in dst.iter_mut().zip(quad) { *out = v.to_array(); }
                    }
                }
                if let Some(VertexAttributeValues::Float32x4(c)) =
                    mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
                {
                    for (dst, (_, color)) in c[start..end].chunks_exact_mut(4).zip(quads) {
                        dst.fill(color);
                    }
                }
            }
            if let Ok(mut vis) = entity.single_mut() {
                let next = if any { Visibility::Visible } else { Visibility::Hidden };
                if *vis != next { *vis = next; }
            }
        }
    }

    if update_labels {
        scene.next_labels = now + 0.090;
        let mut ranked: [(f32, Option<Label>); SLOT_COUNT] = [(f32::INFINITY, None); SLOT_COUNT];
        let mut labels: [Label; SLOT_COUNT] =
            std::array::from_fn(|slot| Label { slot, x: 0.0, y: 0.0, visible: false });
        if let Some(clip) = clip {
            for (i, head) in heads.iter().copied().enumerate() {
                if let Some((d, label)) = head.and_then(|h| label_candidate(camera, tr, clip, h, i)) {
                    // Short gift priority, without hiding the entire audience UI.
                    let gift = scene.live[i].is_some_and(|a| a.data.kind == Kind::Gift);
                    ranked[i] = (d * if gift { 0.66 } else { 1.0 }, Some(label));
                }
            }
            ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut placed = 0;
            for (_, label) in ranked {
                let Some(l) = label else { break; };
                if labels.iter().any(|o| o.visible
                    && (o.x - l.x).abs() < 0.079 && (o.y - l.y).abs() < 0.043)
                { continue; }
                labels[l.slot] = l;
                placed += 1;
                if placed == LABEL_COUNT { break; }
            }
        }
        scene.labels.clear();
        if serde_json::to_writer(&mut scene.labels, &labels).is_ok() {
            if let Ok(s) = std::str::from_utf8(&scene.labels) { write_labels(s); }
        }
    }
    scene.ever_visible = true;
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = window, js_name = __festivalTikTokSceneNext)]
        pub(super) fn read() -> Result<String, JsValue>;
        #[wasm_bindgen(catch, js_namespace = window, js_name = __festivalTikTokSceneLabels)]
        pub(super) fn write(json: &str) -> Result<(), JsValue>;
    }
}
#[cfg(target_arch = "wasm32")]
fn read_scene() -> String { browser::read().unwrap_or_default() }
#[cfg(not(target_arch = "wasm32"))]
fn read_scene() -> String { String::new() }
fn write_labels(json: &str) {
    #[cfg(target_arch = "wasm32")]
    let _ = browser::write(json);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_valid_slots_and_preserves_full_snapshot_semantics() {
        let slots = parse_snapshot(r#"[
            {"slot":1,"kind":"chat","strength":1},
            {"slot":1,"kind":"gift","strength":3,"rev":12},
            {"slot":23,"kind":"chat","strength":2},
            {"slot":24,"kind":"gift","strength":3},
            {"slot":3,"kind":"gift","strength":0}
        ]"#).unwrap();
        assert_eq!(slots.iter().flatten().count(), 2);
        let gift = slots[1].unwrap();
        assert!(gift.kind == Kind::Gift && gift.rev == 12);
        assert!(parse_snapshot("[]").unwrap().iter().all(Option::is_none));
        assert!(parse_snapshot("").is_none());
        assert!(parse_snapshot("{\"foo\":2}").is_none());
        assert!(parse_snapshot(&" ".repeat(MAX_JSON + 1)).is_none());
    }
}
