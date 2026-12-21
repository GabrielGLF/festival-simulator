//! Pure in-game camera rail. Separate from show-drone entities and rendering.
pub(crate) const APPROACH_BEATS: f32 = 16.0;
const LIFT_BEATS: f32 = 10.0;
const REVEAL_BEATS: f32 = 16.0;
pub(crate) const TOTAL_BEATS: f32 = APPROACH_BEATS + LIFT_BEATS + REVEAL_BEATS;
pub(crate) const REVEAL_HOLD_BEATS: f32 = 4.0;

type Point = [f32; 3];

const BACK: Point = [-14.0, 6.3, 54.0];
const AT_STAGE: Point = [2.0, 7.0, -12.0];
const CREST: Point = [11.0, 25.0, -2.0];
const WIDE: Point = [1.0, 43.0, 77.0];

// Each shared tangent is scaled by each segment's musical duration. The
// endpoints ease from and to zero; the joins never stop or change direction
// abruptly. Bézier weights also bound the route's minimum audience clearance.
const SWEEP: [Point; 4] = [BACK, BACK, [-7.0, 4.4, 3.0], AT_STAGE];
const LIFT: [Point; 4] = [AT_STAGE, [7.625, 8.625, -21.375], [12.0, 20.0, -14.0], CREST];
const REVEAL: [Point; 4] = [CREST, [9.4, 33.0, 17.2], WIDE, WIDE];

// Aim through the aisle, then toward the face of the stage. At the elevated
// end look slightly lower to include the whole crowd and its surrounding fair.
const AIM_SWEEP: [Point; 4] = [
    [0.0, 13.5, -31.0],
    [0.0, 13.5, -31.0],
    [0.0, 14.0, -31.0],
    [0.0, 16.5, -33.0],
];
const AIM_LIFT: [Point; 4] = [
    [0.0, 16.5, -33.0],
    [0.0, 18.0625, -34.25],
    [0.0, 16.2, -33.0],
    [0.0, 15.0, -29.5],
];
const AIM_REVEAL: [Point; 4] = [
    [0.0, 15.0, -29.5],
    [0.0, 13.08, -23.9],
    [0.0, 10.0, -20.0],
    [0.0, 10.0, -20.0],
];

fn cubic(points: &[Point; 4], t: f32) -> Point {
    let a = 1.0 - t;
    let weights = [a * a * a, 3.0 * a * a * t, 3.0 * a * t * t, t * t * t];
    std::array::from_fn(|axis| {
        points[0][axis] * weights[0] + points[1][axis] * weights[1]
            + points[2][axis] * weights[2] + points[3][axis] * weights[3]
    })
}

pub(crate) fn pose(age: f32) -> (Point, Point) {
    let age = age.clamp(0.0, TOTAL_BEATS);
    if age < APPROACH_BEATS {
        let u = age / APPROACH_BEATS;
        (cubic(&SWEEP, u), cubic(&AIM_SWEEP, u))
    } else if age < APPROACH_BEATS + LIFT_BEATS {
        let u = (age - APPROACH_BEATS) / LIFT_BEATS;
        (cubic(&LIFT, u), cubic(&AIM_LIFT, u))
    } else {
        let u = (age - APPROACH_BEATS - LIFT_BEATS) / REVEAL_BEATS;
        (cubic(&REVEAL, u), cubic(&AIM_REVEAL, u))
    }
}

pub(crate) fn auto_window(remaining: Option<f32>) -> bool {
    remaining.is_some_and(|b| (11.0..=20.0).contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance_sq(a: Point, b: Point) -> f32 {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    }

    #[test]
    fn completes_full_reveal_without_leaving_stage_framing() {
        assert_eq!(pose(0.0).0, BACK);
        assert_eq!(pose(APPROACH_BEATS).0, AT_STAGE);
        assert_eq!(pose(APPROACH_BEATS + LIFT_BEATS).0, CREST);
        assert_eq!(pose(TOTAL_BEATS).0, WIDE);
        assert_eq!(pose(TOTAL_BEATS + 8.0), pose(TOTAL_BEATS));
        let mut p = pose(0.0).0;
        for i in 1..=7200 {
            let age = TOTAL_BEATS * (i as f32 / 7200.0);
            let (q, look) = pose(age);
            // Crowd bodies top out at 1.92 m, raised phones remain below 3 m.
            // Side towers are at ±26.5; the stage barricade starts at z=-21.
            assert!(q[1] >= 4.5 && q[0].abs() < 15.0 && q[2] > -18.0, "{q:?}");
            assert!(look[2] <= -20.0 && look[2] < q[2] - 10.0);
            let dx = look[0] - q[0];
            let dy = look[1] - q[1];
            let dz = look[2] - q[2];
            assert!(dx.abs().atan2(-dz) < 0.56 && dy.abs().atan2(-dz) < 0.53, "age={age} q={q:?} look={look:?} angles=({}, {})", dx.abs().atan2(-dz), dy.abs().atan2(-dz));
            assert!(distance_sq(p, q) < 0.004, "camera advanced too far in one sample");
            p = q;
        }
    }

    #[test]
    fn joins_match_tangents_for_position_and_aim() {
        let rise = [APPROACH_BEATS, APPROACH_BEATS + LIFT_BEATS];
        for beat in rise {
            let d = 0.01;
            let (a, fa) = pose(beat - d);
            let (b, fb) = pose(beat);
            let (c, fc) = pose(beat + d);
            for (p, q, r) in [(a, b, c), (fa, fb, fc)] {
                for axis in 0..3 {
                    let v1 = (q[axis] - p[axis]) / d;
                    let v2 = (r[axis] - q[axis]) / d;
                    assert!((v1 - v2).abs() < 0.020, "{beat}: {v1} vs {v2}");
                }
            }
        }
    }

    #[test]
    fn auto_only_uses_useful_countdowns() {
        assert!(auto_window(Some(16.0)));
        assert!(!auto_window(Some(8.0)));
        assert!(!auto_window(Some(26.0)));
        assert!(!auto_window(Some(f32::NAN)));
        assert!(!auto_window(None));
    }
}
