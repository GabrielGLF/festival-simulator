//! Visual-only curves of the two ornamental park fountains.
pub(super) const OUTER_COUNT: usize = 8;
pub(super) const INNER_COUNT: usize = 6;
pub(super) const SEGMENTS: usize = 8;
pub(super) const BOWL_Y: f32 = 5.13;
pub(super) const BASIN_Y: f32 = 1.58;
pub(super) const MIN_GAIN: f32 = 0.42;
pub(super) const MAX_GAIN: f32 = 1.26;

pub(super) fn outer(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (0.48 + 3.46 * t, BOWL_Y + (BASIN_Y - BOWL_Y) * t + 13.6 * t * (1.0 - t))
}
pub(super) fn inner(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (0.20 + 1.65 * t, 12.8 * t * (1.0 - t))
}
pub(super) fn advance_gain(current: f32, energy: f32, silence: bool, dt: f32) -> f32 {
    let current = if current.is_finite() { current.clamp(MIN_GAIN, MAX_GAIN) } else { MIN_GAIN };
    let energy = if energy.is_finite() { energy.clamp(0.0, 1.0) } else { 0.0 };
    let target = if silence { MIN_GAIN } else { 0.62 + 0.64 * energy };
    let dt = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 0.0 };
    (current + (target - current) * (1.0 - (-dt * 2.8).exp())).clamp(MIN_GAIN, MAX_GAIN)
}

// Quiet teal pool, small ripples disturbed near the landing radius.
// CPU-baked and reused across both bowls. Opaque pixels avoid sorting a
// large translucent plane over the water jets and existing festival lights.
pub(super) const WATER_RES: u32 = 128;
pub(super) fn water_pixel(x: u32, y: u32) -> [u8;4] {
    let u = (x as f32 + 0.5) / WATER_RES as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / WATER_RES as f32 * 2.0 - 1.0;
    let r = (u*u+v*v).sqrt();
    let a = v.atan2(u);
    let radial = (1.0-r).clamp(0.0,1.0);
    let ripple = (0.5+0.5*(r*52.0+(a*5.0).sin()*0.65+(a*9.0+1.7).sin()*0.35).sin()).powi(7);
    let land = (1.0-((r-0.92)/0.17).abs()).clamp(0.0,1.0);
    let glint = ((0.5+0.5*(u*36.0+v*2.0+(v*17.0).sin()).sin()) *
                 (0.5+0.5*(v*21.0-u*9.0).sin())).powi(4);
    let edge = (1.0-((r-0.99)/0.04).abs()).clamp(0.0,1.0);
    let glow = 0.045*radial + 0.095*ripple*(0.25+0.75*land) + 0.045*glint;
    let rgb = [0.085+glow*0.64+edge*0.025, 0.175+glow*1.25+edge*0.018,
               0.245+glow*1.36+edge*0.01];
    [(rgb[0]*255.0).round() as u8, (rgb[1]*255.0).round() as u8,
     (rgb[2]*255.0).round() as u8,255]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn streams_join_water_surfaces() {
        assert_eq!(outer(0.0), (0.48, BOWL_Y));
        assert!((outer(1.0).0 - 3.94).abs() < 1e-5);
        assert!((outer(1.0).1 - BASIN_Y).abs() < 1e-5);
        for t in [0.0,1.0] { assert_eq!(inner(t).1,0.0); }
    }
    #[test] fn bounded_smooth_arcs_fit_ornamental_basins() {
        let mut last = 0.0;
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let (r, y) = outer(t);
            assert!(r >= last && r <= 4.0);
            assert!(y >= BASIN_Y - 1e-5 && y < 8.0);
            last = r;
            let (inner_r, inner_y) = inner(t);
            assert!((0.19..=1.86).contains(&inner_r));
            assert!((0.0..=3.21).contains(&inner_y));
            assert!(inner_y * MAX_GAIN + BOWL_Y < 9.2);
        }
        assert!(outer(0.35).1 > BOWL_Y + 1.0);
    }
    #[test] fn high_energy_lifts_then_silence_retracts_without_a_jump() {
        let mut v = MIN_GAIN;
        for _ in 0..90 {
            let next = advance_gain(v,1.0,false,1.0/60.0);
            assert!(next >= v && next-v < 0.05); v=next;
        }
        assert!(v > 1.20);
        for _ in 0..90 {
            let next=advance_gain(v,0.0,true,1.0/60.0);
            assert!(next <= v && v-next < 0.05); v=next;
        }
        assert!(v < 0.46);
    }
    #[test] fn ignores_bad_time_and_bounds_bad_inputs() {
        assert_eq!(advance_gain(0.9,1.0,false,f32::NAN),0.9);
        assert_eq!(advance_gain(0.9,1.0,false,-1.0),0.9);
        assert!(advance_gain(f32::NAN, f32::NAN,false,1.0).is_finite());
        assert_eq!(advance_gain(0.9,1.0,false,9.0),advance_gain(0.9,1.0,false,0.05));
    }
    #[test] fn water_atlas_remains_dark_opaque_and_varied() {
        let mut low = 255;
        let mut high = 0;
        for y in 0..WATER_RES { for x in 0..WATER_RES {
            let p=water_pixel(x,y);
            assert_eq!(p[3],255);
            assert!(p[0]<p[1] && p[1]<p[2] && p[2]<135);
            low=low.min(p[2]); high=high.max(p[2]);
        }}
        assert!(low>=62 && high-low>18);
        assert_eq!(water_pixel(33,64),water_pixel(33,64));
    }
    #[test] fn fixed_topology_budget() {
        assert_eq!((OUTER_COUNT,INNER_COUNT,SEGMENTS),(8,6,8));
        assert_eq!((OUTER_COUNT+INNER_COUNT)*(SEGMENTS+1)*7,882);
    }
}
