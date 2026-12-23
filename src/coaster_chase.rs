//! A bounded light trail follows the existing train's normalized track pose.
//! Independent of beat detection, it cannot trigger drops or modify motion.
pub const SECTORS: usize = 6;
pub const STEPS: u8 = 12;
pub fn levels(s: f32, length: f32, energy: f32) -> [u8; SECTORS] {
    if !s.is_finite() || !length.is_finite() || length <= 0.0 || !energy.is_finite() {
        return [0; SECTORS];
    }
    let phase = s.rem_euclid(length) / length;
    let strength = 0.65 + 0.35 * energy.clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        let center = (i as f32 + 0.5) / SECTORS as f32;
        let d = (center - phase + 0.5).rem_euclid(1.0) - 0.5;
        let width = if d < 0.0 { 0.31 } else { 0.20 };
        let u = (1.0 - d.abs() / width).clamp(0.0, 1.0);
        (u * u * (3.0 - 2.0 * u) * strength * STEPS as f32).round() as u8
    })
}
pub fn color(level: u8) -> [f32; 3] {
    let k = level.min(STEPS) as f32 / STEPS as f32;
    // Keep the approved R63 ice-blue base. The train creates a
    // distinct warm champagne trail, not a dimmer track outside its wake.
    let k = (k * 1.22).clamp(0.0, 1.0);
    [0.06 + 3.44 * k, 2.10 + 0.55 * k, 2.42 - 1.75 * k]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn peak_follows_every_sector() {
        for i in 0..SECTORS {
            let s = (i as f32 + 0.5) / SECTORS as f32 * 360.0;
            let x = levels(s, 360.0, 1.0);
            assert_eq!(x[i], STEPS);
            assert_eq!(x.iter().filter(|&&v| v == STEPS).count(), 1);
        }
    }
    #[test] fn wrap_is_continuous_and_negative_seek_is_valid() {
        assert_eq!(levels(-1.0,360.0,1.0),levels(359.0,360.0,1.0));
        assert_eq!(levels(0.0,360.0,1.0),levels(360.0,360.0,1.0));
        for i in 0..360 {
            let a=levels(i as f32,360.0,1.0);
            let b=levels((i+1) as f32,360.0,1.0);
            for k in 0..SECTORS { assert!(a[k].abs_diff(b[k])<=1); }
        }
    }
    #[test] fn invalid_inputs_dim_and_strength_is_bounded() {
        assert_eq!(levels(f32::NAN,360.0,1.0),[0;SECTORS]);
        assert_eq!(levels(10.0,0.0,1.0),[0;SECTORS]);
        assert_eq!(levels(10.0,360.0,f32::INFINITY),[0;SECTORS]);
        let quiet=levels(30.0,360.0,0.0);
        let loud=levels(30.0,360.0,20.0);
        assert!(quiet[0]<loud[0]); assert_eq!(loud[0],STEPS);
        assert_eq!(color(255),color(STEPS));
        assert_eq!(color(0),[0.06,2.10,2.42]);
        let hot=color(STEPS); assert!(hot[0]>hot[1] && hot[1]>hot[2]);
    }
    #[test] fn trailing_zone_is_longer_than_leading_zone() {
        let x=levels(90.0,360.0,1.0);
        assert!(x[0]>x[2]);
        assert_eq!(x[4],0);
    }
}
