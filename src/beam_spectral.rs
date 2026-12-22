//! Live spectral attacks colour existing physical moving-head rows.
//! Overlay after the ordinary smoothing: fast attacks do not leave a
//! long colour tail. No new beam, alpha, gate, intensity or geometry.
#[derive(Clone, Copy, Default)]
struct Accent {
    pulse: f32,
    tint: [f32; 3],
}

#[derive(Clone, Copy, Default)]
pub(super) struct Rows {
    accent: [Accent; 3],
}

impl Rows {
    /// Bass/lower attacks illuminate the top truss pointing towards the
    /// audience; mid instruments the lower truss; highs the floor-to-sky
    /// row. Most recent audible event wins per family, independent of
    /// the unrelated four rotating laser lane IDs.
    pub fn push(&mut self, band: u8, pulse: f32, tint: [f32; 3]) {
        let Some(a) = self.accent.get_mut(band as usize) else { return };
        if a.pulse > 0.0 || !pulse.is_finite() || pulse < 0.04 ||
            tint.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return;
        }
        let peak = tint[0].max(tint[1]).max(tint[2]);
        if peak <= 0.0 { return; }
        *a = Accent {
            pulse: pulse.clamp(0.0, 1.0),
            tint: tint.map(|v| v / peak),
        };
    }

    pub fn apply(&self, row: u8, rgba: [f32; 4]) -> [f32; 4] {
        let Some(a) = self.accent.get(row as usize) else { return rgba };
        if a.pulse == 0.0 { return rgba; }
        let peak = rgba[0].max(rgba[1]).max(rgba[2]);
        if peak <= 0.0 || !peak.is_finite() { return rgba; }
        // Preserve the actual peak, not just the requested gain. This keeps
        // existing emissive/visibility budget while changing the hue.
        let w = 0.53 * a.pulse;
        let mut out = std::array::from_fn::<_, 3, _>(|i| rgba[i] + (peak * a.tint[i] - rgba[i]) * w);
        let new_peak = out[0].max(out[1]).max(out[2]);
        if new_peak <= 0.0 { return rgba; }
        for v in &mut out { *v = (*v * (peak / new_peak)).min(peak); }
        [out[0], out[1], out[2], rgba[3]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE:[f32;4]=[1.25,0.62,0.48,0.54];
    #[test]
    fn inactive_rows_and_dark_beam_are_exactly_unchanged() {
        let mut r=Rows::default();
        assert_eq!(r.apply(0,BASE),BASE);
        r.push(1,1.,[0.12,0.8,1.]);
        assert_eq!(r.apply(0,BASE),BASE);
        assert_eq!(r.apply(2,BASE),BASE);
        assert_eq!(r.apply(1,[0.,0.,0.,0.6]),[0.,0.,0.,0.6]);
        assert_eq!(r.apply(99,BASE),BASE);
    }
    #[test]
    fn three_physical_layers_follow_distinct_frequency_attacks() {
        let mut r=Rows::default();
        r.push(0,1.,[1.,0.1,0.03]);r.push(1,1.,[0.6,0.08,1.]);r.push(2,1.,[0.02,0.6,1.]);
        let a=r.apply(0,[0.6,0.6,0.6,0.3]);
        let b=r.apply(1,[0.6,0.6,0.6,0.3]);
        let c=r.apply(2,[0.6,0.6,0.6,0.3]);
        assert!(a[0]>a[2]&&b[2]>b[1]&&c[2]>c[0]);assert_ne!(b,c);
    }
    #[test]
    fn peak_and_alpha_are_bounded_for_every_pulse_and_palette() {
        for band in 0..3 {
            for strength in [0.,0.03,0.1,0.5,1.,4.] {
                let mut r=Rows::default();r.push(band,strength,[0.03,0.9,1.]);
                for color in [BASE,[0.,3.5,0.02,0.8],[0.04,0.06,0.1,1.]] {
                    let out=r.apply(band,color);
                    let old=color[0].max(color[1]).max(color[2]);
                    assert!(out[0..3].iter().all(|v|v.is_finite()&&*v>=0.&&*v<=old));
                    assert!((out[0].max(out[1]).max(out[2])-old).abs()<1e-6);
                    assert_eq!(out[3],color[3]);
                }
            }
        }
    }
    #[test]
    fn newest_hit_wins_and_no_hit_next_frame_leaves_no_tail() {
        let mut r=Rows::default();
        r.push(2,0.8,[0.05,0.6,1.]);let first=r.apply(2,BASE);
        r.push(2,1.,[1.,0.2,0.1]);assert_eq!(r.apply(2,BASE),first);
        assert_eq!(Rows::default().apply(2,BASE),BASE);
        r.push(0,f32::NAN,[1.;3]);r.push(1,1.,[f32::NAN,1.,1.]);
        assert_eq!(r.apply(0,BASE),BASE);assert_eq!(r.apply(1,BASE),BASE);
    }
}
