//! Curved, anchored water streams instead of the former floating cone.
use super::{Batch, ParkMats, meshkit};
use bevy::prelude::*;
use crate::music::Music;
use std::f32::consts::TAU;

#[path = "../fountain_motion.rs"]
mod fountain_motion;
use fountain_motion as motion;

#[derive(Component)]
pub(super) struct FountainCrown;

fn streams(count: usize, inner: bool) -> Mesh {
    let mut parts = Vec::with_capacity(count);
    for i in 0..count {
        let angle = (i as f32 / count as f32 + if inner { 0.036 } else { 0.0 }) * TAU;
        let (sin, cos) = angle.sin_cos();
        let line: Vec<Vec3> = (0..=motion::SEGMENTS).map(|step| {
            let t = step as f32 / motion::SEGMENTS as f32;
            let (r, y) = if inner { motion::inner(t) } else { motion::outer(t) };
            Vec3::new(r*cos, y, r*sin)
        }).collect();
        parts.push(meshkit::tube_along_curve_tapered(
            &line,
            |t| if inner { 0.10 - 0.045*t } else { 0.125 - 0.055*t },
            meshkit::TubeOptions {
                radial_segments: 6,
                samples_per_segment: 1,
                cap_start: false,
                cap_end: false,
                ..default()
            },
        ));
    }
    let refs: Vec<_> = parts.iter().map(|m| (m, Transform::IDENTITY)).collect();
    meshkit::merge_transformed(&refs)
}

pub(super) fn spawn_water(
    commands: &mut Commands, batch: &mut Batch, meshes: &mut Assets<Mesh>,
    mats: &ParkMats, center: Vec3,
) {
    let outer = meshes.add(streams(motion::OUTER_COUNT, false));
    batch.push(&outer, &mats.fountain, Transform::from_translation(center));
    let crown = meshes.add(streams(motion::INNER_COUNT, true));
    // Pivot at bowl waterline: even as the crown rises, both ends stay in water.
    commands.spawn((
        FountainCrown, Mesh3d(crown), MeshMaterial3d(mats.fountain.clone()),
        Transform::from_translation(center + Vec3::Y * motion::BOWL_Y)
            .with_scale(Vec3::new(1.0, 0.62, 1.0)),
    ));
}

pub(super) fn animate(time: Res<Time>, music: Res<Music>, mut crowns: Query<&mut Transform, With<FountainCrown>>, mut gain: Local<Option<f32>>) {
    let previous = gain.unwrap_or(0.62);
    let next = motion::advance_gain(previous, music.festival_energy/100.0, music.silence || !music.playing, time.delta_secs());
    *gain = Some(next);
    for mut tr in &mut crowns {
        if (tr.scale.y - next).abs() > 0.001 { tr.scale.y = next; }
    }
}
