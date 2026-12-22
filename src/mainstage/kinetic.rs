//! Hinged scenery on the existing LED wings and their mounted armillary dials.
//! The wide central LED, practical lighting, and audience circulation stay put.

use super::{Batch, Kit, bar, bxr};
use crate::LedPulseMat;
use crate::music::Music;
use bevy::prelude::*;
use std::f32::consts::TAU;

const VANE_OFFSETS: [f32; 4] = [-0.35, -0.117, 0.117, 0.35];
const VANE_WIDTH: f32 = 0.171;
const HINGE_Z: f32 = 1.02;
const MAX_SWING: f32 = 1.43;

#[derive(Clone, Copy)]
pub(super) struct Wing {
    pub(super) center: Vec3,
    pub(super) rotation: Quat,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) order: f32,
    pub(super) side: f32,
    pub(super) outer: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Park,
    Breakdown,
    Groove,
    Build,
    Drop,
    High,
}

#[derive(Clone, Copy, Debug)]
struct Cue {
    act: Act,
    energy: f32,
    progress: f32,
    phrase: f32,
}

impl Cue {
    fn from_music(music: &Music, confirmed_drop: bool, holding: bool, anticipation: f32) -> Self {
        let energy = (music.festival_energy * 0.01).clamp(0.0, 1.0);
        let countdown = music
            .drop_beats_remaining()
            .filter(|beats| beats.is_finite() && (0.0..=8.0).contains(beats));
        // A countdown can pre-position the wings, but only an actual drop
        // opens them fully. A false drop leaves them at their halfway mark.
        let act = if !music.playing || music.silence || music.silence_stage >= 2 {
            Act::Park
        } else if confirmed_drop {
            Act::Drop
        } else if holding {
            Act::Build
        } else {
            match music.musical_state.as_str() {
                "BUILDUP" => Act::Build,
                "BREAKDOWN" | "INTRO" | "OUTRO" | "LOW_ENERGY" => {
                    if countdown.is_some() && music.drop_armed { Act::Build } else { Act::Breakdown }
                }
                "HIGH_ENERGY" => Act::High,
                _ if countdown.is_some() && music.drop_armed => Act::Build,
                _ if energy >= 0.79 => Act::High,
                _ if energy < 0.18 => Act::Breakdown,
                _ => Act::Groove,
            }
        };
        Self {
            act,
            energy,
            progress: if holding { 0.82 } else { countdown.map_or(0.16 + 0.42 * energy, |beats| 1.0 - beats / 8.0).max(anticipation) },
            phrase: music.beat_total.rem_euclid(16.0) / 16.0,
        }
    }

    fn opening(self, bank: f32, lane: f32) -> f32 {
        let wave = (TAU * (self.phrase - lane * 0.32 - bank * 0.23)).sin();
        match self.act {
            Act::Park => 0.04,
            Act::Breakdown => 0.10 + 0.06 * lane,
            Act::Groove => 0.28 + 0.20 * self.energy + 0.11 * wave,
            Act::Build => {
                // The inner wing opens first. Each bank hands a visual wave
                // to the next instead of all 16 blades turning together.
                let stagger = lane * 0.28 + bank * 0.22;
                let sweep = ((self.progress - stagger) / 0.50).clamp(0.0, 1.0);
                0.18 + 0.44 * sweep * sweep * (3.0 - 2.0 * sweep)
            }
            Act::Drop => 1.0,
            Act::High => 0.65 + 0.11 * wave + 0.14 * self.energy,
        }
    }

    fn ring_speed(self) -> f32 {
        match self.act {
            Act::Park => 0.035,
            Act::Breakdown => 0.080,
            Act::Groove => 0.15 + 0.08 * self.energy,
            Act::Build => 0.17 + 0.18 * self.progress,
            Act::Drop => 0.46,
            Act::High => 0.29,
        }
    }
}

/// Ease motion without overshoot, sudden cuts or time jumps after a hidden tab.
/// Fully opening takes most of a bar, like real hinged scenery.
fn follow(value: f32, target: f32, dt: f32, speed: f32) -> f32 {
    let diff = target - value;
    let step = (diff * (1.0 - (-4.0 * dt).exp())).clamp(-dt * speed, dt * speed);
    if diff.abs() < 0.0005 { target } else { value + step }
}

#[derive(Component)]
pub(super) struct WingVane {
    base: Quat,
    side: f32,
    lane: f32,
    bank: f32,
    opening: f32,
}

#[derive(Component)]
pub(super) struct DrivenRing {
    side: f32,
    bank: f32,
    angle: f32,
    speed: f32,
    opening: f32,
}

impl DrivenRing {
    pub(super) fn new(side: f32, bank: f32) -> Self {
        Self { side, bank, angle: side * bank * 0.17, speed: 0.035, opening: 0.04 }
    }
}

pub(super) fn wing_shutters(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    batch: &mut Batch,
    kit: &Kit,
    w: Wing,
) {
    let world = |x: f32, y: f32, z: f32| w.center + w.rotation * Vec3::new(x, y, z);
    // Rebatch the old four LED outline bars, retaining their original palette.
    // Four moving mesh entities plus one outline equal the original five draws.
    let outline: [Transform; 4] = [
        Transform::from_translation(Vec3::new(0.0, w.height * 0.5, 0.25))
            .with_scale(Vec3::new(w.width + 0.35, 0.24, 0.10)),
        Transform::from_translation(Vec3::new(0.0, -w.height * 0.5, 0.25))
            .with_scale(Vec3::new(w.width + 0.35, 0.24, 0.10)),
        Transform::from_translation(Vec3::new(w.width * 0.5, 0.0, 0.25))
            .with_scale(Vec3::new(0.24, w.height, 0.10)),
        Transform::from_translation(Vec3::new(-w.width * 0.5, 0.0, 0.25))
            .with_scale(Vec3::new(0.24, w.height, 0.10)),
    ];
    let outline_mesh = {
        let template = meshes.get(&kit.bx).expect("unit cube created above");
        super::meshkit::merge_transformed(&outline.map(|tr| (template, tr)))
    };
    let mat = kit.led_mat(w.order);
    commands.spawn((
        Mesh3d(meshes.add(outline_mesh)),
        MeshMaterial3d(mat.clone()),
        LedPulseMat { mat, base: LinearRgba::WHITE, order: w.order, kind: 0 },
        Transform::from_translation(w.center).with_rotation(w.rotation),
    ));

    // The wing LED's front face and overlay are behind the hinges. Each vane
    // is a solid beveled aluminum blade, turning around a visible shaft.
    let template = super::meshkit::chamfered_box(
        Vec3::new(w.width * VANE_WIDTH, w.height - 1.35, 0.18), 0.073,
    );
    let axle = meshes.get(&kit.cyl).expect("unit cylinder created above");
    let vane_mesh = super::meshkit::merge_transformed(&[
        (&template, Transform::IDENTITY),
        (axle, Transform::from_scale(Vec3::new(0.33, w.height - 0.55, 0.33))),
    ]);
    let vane_mesh = meshes.add(vane_mesh);

    for y in [-w.height * 0.5 + 0.49, w.height * 0.5 - 0.49] {
        // Bearing rails are behind the blades' axes, with four bolted shoes.
        bxr(batch, kit, world(0.0, y, 0.36), Vec3::new(w.width - 0.22, 0.28, 0.36), &kit.dark, w.rotation);
        for offset in VANE_OFFSETS {
            let x = offset * w.width;
            bxr(batch, kit, world(x, y, 0.68), Vec3::new(0.66, 0.32, 0.70), &kit.brass, w.rotation);
            bar(batch, kit, world(x, y - 0.24, HINGE_Z), world(x, y + 0.24, HINGE_Z), 0.22, &kit.alu);
        }
    }
    let park_opening = 0.04;
    for (idx, offset) in VANE_OFFSETS.into_iter().enumerate() {
        // Map lanes from inner to outer on both sides, so sequencing mirrors.
        let lane = (if w.side < 0.0 { 3 - idx } else { idx }) as f32 / 3.0;
        commands.spawn((
            WingVane {
                base: w.rotation, side: w.side, lane,
                bank: if w.outer {1.0} else {0.0}, opening: park_opening,
            },
            Mesh3d(vane_mesh.clone()),
            MeshMaterial3d(kit.alu.clone()),
            Transform::from_translation(world(offset * w.width, 0.0, HINGE_Z))
                .with_rotation(w.rotation * Quat::from_rotation_y(w.side * MAX_SWING * park_opening)),
        ));
    }
}

pub(super) fn drive(
    time: Res<Time>,
    music: Res<Music>,
    direction: Res<crate::light::ShowDirection>,
    mut vanes: Query<(&mut WingVane, &mut Transform), Without<DrivenRing>>,
    mut rings: Query<(&mut DrivenRing, &mut Transform), Without<WingVane>>,
    mut fixture: Local<Option<Option<f32>>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 || music.resuming_view { return; }
    let cue = Cue::from_music(&music, direction.drop_active, direction.holding, direction.anticipation);
    // Existing opt-in QA route freezes the mechanism without changing music
    // or adding a user-facing mode. The string is parsed only on first use.
    let fixture = *fixture.get_or_insert_with(|| match crate::qa_value("kinetic").as_deref() {
        Some("park") => Some(0.04),
        Some("half") => Some(0.50),
        Some("open") => Some(1.00),
        _ => None,
    });

    for (mut vane, mut tr) in &mut vanes {
        let target = cue.opening(vane.bank, vane.lane);
        let max_speed = if target > vane.opening { 0.91 } else { 0.58 };
        let opening = fixture.unwrap_or_else(|| follow(vane.opening, target, dt, max_speed));
        if opening != vane.opening {
            vane.opening = opening;
            tr.rotation = vane.base * Quat::from_rotation_y(vane.side * MAX_SWING * opening);
        }
    }

    for (mut ring, mut tr) in &mut rings {
        let target = cue.opening(ring.bank, 0.44);
        ring.opening = fixture.unwrap_or_else(|| follow(ring.opening, target, dt, 0.67));
        ring.speed = follow(ring.speed, cue.ring_speed(), dt, 0.72);
        ring.angle = if fixture.is_some() { ring.side * ring.bank * 0.17 }
            else { (ring.angle + ring.speed * ring.side * dt).rem_euclid(TAU) };
        // The hub stays fixed to the wing. Only the mounted ring inclines.
        tr.rotation = Quat::from_rotation_y(ring.side * (0.11 + 0.65 * ring.opening))
            * Quat::from_rotation_z(ring.angle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_drop_fully_opens_but_countdown_only_prepositions() {
        let mut m = Music::default();
        m.playing = true;
        m.musical_state = "BUILDUP".into();
        m.beats_to_drop = Some(0.0);
        assert_eq!(Cue::from_music(&m, m.drop, false, 0.0).act, Act::Build);
        for bank in [0.0, 1.0] {
            for lane in [0.0, 1.0] {
                assert!(Cue::from_music(&m, m.drop, false, 0.0).opening(bank, lane) <= 0.63);
                m.drop = true;
                assert_eq!(Cue::from_music(&m, m.drop, false, 0.0).opening(bank, lane), 1.0);
                m.drop = false;
            }
        }
        m.silence_stage = 2;
        assert_eq!(Cue::from_music(&m, m.drop, false, 0.0).act, Act::Park);
    }

    #[test]
    fn buildup_runs_outward_and_motor_is_bounded() {
        let cue = Cue { act: Act::Build, energy: 0.4, progress: 0.43, phrase: 0.0 };
        assert!(cue.opening(0.0, 0.0) > cue.opening(0.0, 1.0));
        assert!(cue.opening(0.0, 1.0) > cue.opening(1.0, 1.0));

        let mut p = 0.04;
        for _ in 0..180 {
            let next = follow(p, 1.0, 1.0 / 60.0, 0.91);
            assert!(next >= p && next <= 1.0 && next - p <= 0.016);
            p = next;
        }
        assert!(p > 0.999);
    }

    #[test]
    fn shutters_clear_adjacent_shutters_and_backing_at_max_swing() {
        for w in [8.5_f32, 9.5] {
            let half_w = w * VANE_WIDTH / 2.0;
            let half_depth = 0.09_f32;
            let radius = half_w.hypot(half_depth);
            assert!(radius * 2.0 < w * (VANE_OFFSETS[1] - VANE_OFFSETS[0]));
            assert!(HINGE_Z - radius > 0.15);
            assert!(w * 0.35 + radius < w * 0.5);
            // Conservative stage-front projection, independent of swing.
            // The inner wing's center is x=41; the main screen ends at x=34.
            assert!(41.0 - w * 0.35 - radius - HINGE_Z * 0.38_f32.sin() > 36.0);
        }
    }
}
