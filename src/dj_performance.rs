//! Low-cost procedural performance for the existing booth.
#[path = "dj_gesture.rs"]
mod dj_gesture;
#[path = "dj_meter.rs"]
mod dj_meter;
use crate::{meshkit, music::Music, Kit};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const DEG90: f32 = PI * 0.5;
const UPPER: f32 = 0.60;
const LOWER: f32 = 0.54;

#[derive(Component, Clone, Copy)]
pub(crate) enum DjPart {
    Torso,
    Head,
    Upper(usize),
    Lower(usize),
    Palm(usize),
    Crossfader,
    DeckMeter(usize),
}

#[derive(Resource, Default)]
pub(crate) struct DjMotion {
    hands: [Vec3; 2],
    lean: f32,
    nod: f32,
    meters: [f32; 2],
    prev_controls: [f32; 2],
    fader_activity: f32,
    filter_activity: f32,
    hype:dj_gesture::Hype,
    initialized: bool,
    stage_z: f32,
}

/// Fader throw follows the existing deck channel, not inferred hand tracking.
fn crossfader_x(music: &Music) -> f32 {
    (music.hand.crossfader.clamp(0.0, 1.0) - 0.5) * 0.64
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let k = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn segment(a: Vec3, b: Vec3, radius: f32) -> Transform {
    let ab = b - a;
    let length = ab.length().max(0.001);
    Transform::from_translation((a + b) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, ab.normalize_or(Vec3::Y)))
        .with_scale(Vec3::new(radius * 2.0, length + 0.06, radius * 2.0))
}

/// Two fixed bone lengths and an outward elbow pole; never stretch the arm.
fn solve_arm(shoulder: Vec3, hand: Vec3, side: f32) -> (Vec3, Vec3) {
    let r = hand - shoulder;
    let axis = r.normalize_or(Vec3::Z);
    let d = r.length().clamp(0.16, UPPER + LOWER - 0.015);
    let along = (UPPER * UPPER - LOWER * LOWER + d * d) / (2.0 * d);
    let pole = Vec3::new(side, -0.48, -0.16);
    let outward = (pole - axis * pole.dot(axis)).normalize_or(Vec3::Y);
    let bend = (UPPER * UPPER - along * along).max(0.0).sqrt();
    (shoulder + axis * along + outward * bend, shoulder + axis * d)
}

pub(crate) fn update_dj(
    time: Res<Time>,
    music: Res<Music>,
    direction:Res<crate::light::ShowDirection>,
    mut motion: ResMut<DjMotion>,
    mut parts: Query<(&DjPart, &mut Transform)>,
) {
    let dt = time.delta_secs().clamp(0.0, 0.05);
    let t = time.elapsed_secs();
    let beat = music.beat_total;
    let energy = (music.festival_energy * 0.01).clamp(0.0, 1.0);
    let active = music.playing && !music.silence;
    let pulse = if active { music.pulse().clamp(0.0, 1.0) } else { 0.0 };
    let controls = [music.hand.crossfader, music.hand.filter];
    let changes = if motion.initialized {
        std::array::from_fn(|i| (controls[i] - motion.prev_controls[i]).abs())
    } else { [0.0; 2] };
    motion.prev_controls = controls;
    let decay = (-dt * 3.8).exp();
    motion.fader_activity = (motion.fader_activity * decay)
        .max((changes[0] * 39.0).clamp(0.0, 1.0));
    motion.filter_activity = (motion.filter_activity * decay)
        .max((changes[1] * 39.0).clamp(0.0, 1.0));

    // Framed in eight-beat gestures: jog a deck, settle the mix, check a cup.
    // Adapt visible focus to the crossfader without interpreting it as telemetry
    // about the human player's hands.
    let phrase = beat.div_euclid(8.0) as i64;
    let phase = beat.rem_euclid(8.0);
    let split = music.hand.xf_signed();
    let deck = if split.abs() > 0.35 { usize::from(split < 0.0) }
               else { phrase.rem_euclid(2) as usize };
    let side = if deck == 0 { -1.0 } else { 1.0 };
    let jog_time = (1.0 - smooth(4.5, 5.5, phase)) * smooth(0.10, 0.65, phase);
    let trusted_countdown=if music.drop_armed||(music.analysis_ready&&music.drop_confidence>=0.65){
        music.drop_beats_remaining()
    }else{None};
    let controls_active=motion.fader_activity.max(motion.filter_activity);
    let hype=motion.hype.update(dj_gesture::Cue{
        beat,active,reset:music.resuming_view,holding:direction.holding,
        drop_edge:direction.drop_edge,breakdown:music.musical_state=="BREAKDOWN",
        vocal:music.instruments.vocal,trusted_countdown,controls:controls_active,
    });
    let pitch = if active { 0.13 + 0.11 * jog_time + pulse * 0.025 -0.07*hype } else { 0.09 };
    let lean_goal = if active { side * (0.22 + 0.10 * jog_time) + (t * 1.22).sin() * 0.045 }
                    else { (t * 0.93).sin() * 0.035 };
    let alpha = 1.0 - (-dt * 12.0).exp();
    motion.lean += (lean_goal - motion.lean) * alpha;
    let z = motion.stage_z;
    let torso_pos = Vec3::new(motion.lean, 3.64 + 0.045 * pulse, z + 3.96);
    let torso_rot = Quat::from_euler(EulerRot::YXZ, side * 0.075, pitch, -motion.lean * 0.16);
    let nod = if active { (music.beat_phase * TAU).sin() * 0.075 * (0.50 + energy) } else { 0.0 };
    motion.nod += (nod - motion.nod) * alpha;
    let head_pos = torso_pos + torso_rot * Vec3::new(0.0, 1.40, 0.015);
    let head_rot = torso_rot * Quat::from_euler(EulerRot::YXZ, side * 0.18,
        0.11 + motion.nod-0.12*hype, -side * 0.065);
    let fader = Vec3::new(crossfader_x(&music), 4.17, z + 4.56);
    let fader_motion = smooth(0.06, 0.66, motion.fader_activity);
    let filter_motion = smooth(0.06, 0.66, motion.filter_activity);
    let meter_detail=music.audio_detail.as_ref().map(|detail|dj_meter::Detail{
        level:detail.level,
        attack:(0..8).map(|i|detail.transient(i)).fold(0.0f32,f32::max),
        silence:detail.silence,
    });
    let mut arms = [(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY); 2];
    for i in 0..2 {
        let s = if i == 0 { -1.0 } else { 1.0 };
        let shoulder = torso_pos + torso_rot * Vec3::new(s * 0.355, 0.91, 0.015);
        let rest = Vec3::new(s * 0.47, 4.23, z + 4.57);
        let turn = (phase * TAU * 0.52 + s * 0.32).sin();
        // Near-inner quadrant of the real jog (centres ±1.54, z + 5.28).
        let jog = Vec3::new(s * (1.20 + 0.055 * turn), 4.31, z + 5.04 + 0.066 * turn);
        // Use the rear row of real mixer knobs; keep both hands separated.
        let knob_twist = turn * (1.0 - filter_motion)
            + (music.hand.filter.clamp(0.0, 1.0) - 0.5) * 2.0 * filter_motion;
        let knob = Vec3::new(s * 0.18 + 0.040 * knob_twist, 4.24,
            z + 4.80 + 0.045 * knob_twist);
        let fader_grip = fader + Vec3::new(s * 0.025, 0.076, -0.10);
        let reach = if !active {
            rest
        } else if i == deck {
            knob.lerp(jog, jog_time)
        } else {
            let cue = if phrase.rem_euclid(4) == 2 {
                smooth(5.70, 6.26, phase) * (1.0 - smooth(6.90, 7.65, phase))
                    * (1.0 - fader_motion.max(filter_motion))
            } else { 0.0 };
            let cup = head_pos + head_rot * Vec3::new(s * 0.27, -0.015, 0.005);
            let crowd_gesture=shoulder+Vec3::new(s*0.38,0.82,0.24);
            knob.lerp(fader_grip, fader_motion).lerp(cup, cue).lerp(crowd_gesture,hype)
        };
        if !motion.initialized {
            motion.hands[i] = rest;
        }
        motion.hands[i] = motion.hands[i].lerp(reach, alpha);
        let (elbow, wrist) = solve_arm(shoulder, motion.hands[i], s);
        let palm_rot = Quat::from_rotation_arc(Vec3::Z, (wrist - elbow).normalize_or(Vec3::Z));
        arms[i] = (shoulder, elbow, wrist, palm_rot);
        let channel_focus = 0.86 + 0.14 * music.hand.gradient(s);
        let desired=dj_meter::target(active,music.overall,pulse,s,channel_focus,meter_detail);
        let rate = if desired > motion.meters[i] { 24.0 } else { 10.0 };
        motion.meters[i] += (desired - motion.meters[i]) * (1.0 - (-dt * rate).exp());
    }
    motion.initialized = true;
    for (part, mut xf) in &mut parts {
        let model = match *part {
            DjPart::Torso => Transform::from_translation(torso_pos).with_rotation(torso_rot),
            DjPart::Head => Transform::from_translation(head_pos).with_rotation(head_rot),
            DjPart::Upper(i) => segment(arms[i].0, arms[i].1, 0.114),
            DjPart::Lower(i) => segment(arms[i].1, arms[i].2, 0.088),
            DjPart::Palm(i) => Transform::from_translation(arms[i].2 + arms[i].3 * (Vec3::Z * 0.037))
                .with_rotation(arms[i].3).with_scale(Vec3::new(0.148, 0.111, 0.215)),
            DjPart::Crossfader => Transform::from_translation(fader.with_y(4.15))
                .with_scale(Vec3::new(0.09, 0.048, 0.155)),
            DjPart::DeckMeter(i) => {
                let span = (motion.meters[i] * 7.0 + 0.5).floor().clamp(0.25, 7.0) * 0.039;
                Transform::from_xyz(-0.18 + i as f32 * 0.36, 4.122, z + 4.67 + span * 0.5)
                    .with_scale(Vec3::new(0.105, 0.022, span))
            }
        };
        if *xf != model {
            *xf = model;
        }
    }
}

pub(crate) fn spawn_dj(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    k: &Kit,
    field_pad: &Handle<StandardMaterial>,
    stage_z: f32,
) {
    commands.insert_resource(DjMotion { stage_z, ..default() });
    let cloth = materials.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.16, 0.20),
        emissive: LinearRgba::new(0.009, 0.025, 0.033, 1.0),
        perceptual_roughness: 0.92, ..default()
    });
    let skin = materials.add(StandardMaterial {
        base_color: Color::srgb(0.60, 0.40, 0.30),
        emissive: LinearRgba::new(0.049, 0.023, 0.014, 1.0),
        perceptual_roughness: 0.7, ..default()
    });
    let hair = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.027, 0.025),
        emissive: LinearRgba::new(0.008, 0.006, 0.006, 1.0),
        perceptual_roughness: 0.88, ..default()
    });
    let scale = |x, y, z| Transform::from_xyz(x,y,z);
    let torso = meshes.add(meshkit::lathe(&[
        (0.0,0.0), (0.29,0.0), (0.31,0.16), (0.28,0.41), (0.34,0.72),
        (0.34,0.91), (0.22,1.04), (0.13,1.11), (0.0,1.12),
    ], 18, meshkit::Normals::Smooth));
    commands.spawn((DjPart::Torso, Transform::from_xyz(0.0,3.64,stage_z+3.96),
                    Visibility::default())).with_children(|p| {
        p.spawn((Mesh3d(torso), MeshMaterial3d(cloth.clone()), Transform::IDENTITY));
        p.spawn((Mesh3d(k.cyl.clone()), MeshMaterial3d(skin.clone()),
                 scale(0.0,1.15,0.0).with_scale(Vec3::new(0.16,0.22,0.16))));
        p.spawn((Mesh3d(k.bx.clone()), MeshMaterial3d(k.alu_dark.clone()),
                 scale(0.0,0.48,0.295).with_scale(Vec3::new(0.026,0.75,0.027))));
        p.spawn((Mesh3d(k.bx.clone()), MeshMaterial3d(field_pad.clone()),
                 scale(0.165,0.79,0.29).with_scale(Vec3::new(0.082,0.036,0.018))));
    });

    let band = meshes.add(meshkit::arc_tube(0.218, 0.025, PI, 14, 6));
    commands.spawn((DjPart::Head, Transform::from_xyz(0.0,5.02,stage_z+4.12),
                    Visibility::default())).with_children(|p| {
        p.spawn((Mesh3d(k.sph.clone()), MeshMaterial3d(skin.clone()),
                 Transform::IDENTITY.with_scale(Vec3::new(0.425,0.49,0.422))));
        p.spawn((Mesh3d(k.sph.clone()), MeshMaterial3d(skin.clone()),
                 scale(0.0,-0.034,0.201).with_scale(Vec3::new(0.090,0.095,0.097))));
        p.spawn((Mesh3d(k.sph.clone()), MeshMaterial3d(hair.clone()),
                 scale(0.0,0.105,-0.047).with_scale(Vec3::new(0.438,0.30,0.427))));
        p.spawn((Mesh3d(k.sph.clone()), MeshMaterial3d(hair),
                 scale(0.0,-0.123,0.10).with_scale(Vec3::new(0.322,0.213,0.260))));
        p.spawn((Mesh3d(band), MeshMaterial3d(k.alu_dark.clone()),
                 scale(0.0,0.035,0.0).with_rotation(Quat::from_rotation_x(DEG90))));
        for s in [-1.0,1.0] {
            p.spawn((Mesh3d(k.cyl.clone()), MeshMaterial3d(k.black_paint.clone()),
                     scale(s*0.218,-0.008,0.0).with_rotation(Quat::from_rotation_z(DEG90))
                     .with_scale(Vec3::new(0.24,0.096,0.24))));
            p.spawn((Mesh3d(k.cyl.clone()), MeshMaterial3d(k.alu.clone()),
                     scale(s*0.274,-0.008,0.0).with_rotation(Quat::from_rotation_z(DEG90))
                     .with_scale(Vec3::new(0.175,0.020,0.175))));
        }
    });
    for i in 0..2 {
        let s = if i == 0 { -1.0 } else { 1.0 };
        let foot = Vec3::new(s * 0.24, 2.86, stage_z + 3.80);
        let hip = Vec3::new(s * 0.17, 3.67, stage_z + 3.94);
        commands.spawn((Mesh3d(k.cyl.clone()), MeshMaterial3d(k.black_paint.clone()),
                        segment(foot, hip, 0.122)));
        commands.spawn((Mesh3d(k.bx.clone()), MeshMaterial3d(k.alu_dark.clone()),
                        Transform::from_translation(foot.with_y(2.82) + Vec3::Z * 0.08)
                            .with_scale(Vec3::new(0.205,0.095,0.35))));
        let shoulder = Vec3::new(s * 0.355,4.55,stage_z + 4.06);
        let (elbow, wrist) = solve_arm(shoulder, Vec3::new(s * 0.48,4.24,stage_z + 4.60), s);
        for (part, a, b, radius) in [
            (DjPart::Upper(i),shoulder,elbow,0.114), (DjPart::Lower(i),elbow,wrist,0.088),
        ] {
            commands.spawn((part, Mesh3d(k.cyl.clone()), MeshMaterial3d(cloth.clone()),
                            segment(a,b,radius)));
        }
        commands.spawn((DjPart::Palm(i), Mesh3d(k.sph.clone()), MeshMaterial3d(skin.clone()),
                        Transform::from_translation(wrist).with_scale(Vec3::new(0.148,0.111,0.215))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arm_keeps_measured_lengths_at_reach_and_rest() {
        for side in [-1.0, 1.0] {
            let shoulder = Vec3::new(side*0.35,4.55,4.10);
            for hand in [Vec3::new(side*1.23,4.31,5.06),
                         Vec3::new(side*0.24,4.27,4.46),
                         shoulder,
                         Vec3::new(side*8.0,4.00,10.0)] {
                let (elbow, wrist) = solve_arm(shoulder, hand, side);
                assert!((elbow.distance(shoulder)-UPPER).abs() < 0.001);
                assert!((elbow.distance(wrist)-LOWER).abs() < 0.001);
                assert!(elbow.is_finite() && wrist.is_finite());
            }
        }
    }
}
