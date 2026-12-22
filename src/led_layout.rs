//! Composition space for the physical main LED. Visuals never write on trim.
//! The bezel and ambience are drawn at native matrix coordinates afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SafeRect {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl SafeRect {
    pub fn stage(cols: usize, rows: usize) -> Self {
        // The real plate is ~68 × 21 m at 128 × 40 cells. Ten cells per
        // side and five per end leave room for its scalloped border.
        let x = ((cols * 8 + 50) / 100).min(cols.saturating_sub(1) / 2);
        let y = ((rows * 12 + 50) / 100).min(rows.saturating_sub(1) / 2);
        Self {x0:x, y0:y, x1:cols-x, y1:rows-y}
    }

    pub fn width(self) -> usize { self.x1 - self.x0 }
    pub fn height(self) -> usize { self.y1 - self.y0 }

    /// Copy only the composition slice. Empty cells stay available to ambience.
    pub fn composite(self, art: &[[f32;3]], out: &mut [[f32;3]], stride: usize) {
        debug_assert_eq!(art.len(), self.width() * self.height());
        out.fill([0.0;3]);
        for (row, source) in art.chunks_exact(self.width()).enumerate() {
            let i = (self.y0 + row) * stride + self.x0;
            out[i..i + self.width()].copy_from_slice(source);
        }
    }
}

pub(crate) struct WordRect {
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub width: f32,
    pub bottom_accent: usize,
}

impl WordRect {
    pub fn centered(cols: usize, rows: usize, letters: usize, kick: f32) -> Self {
        let units = letters.max(1) * 6 - 1;
        let max_w = cols as f32 * 0.91;
        let max_glyph_h = rows as f32 * 0.68;
        // One LED cell is near square over the installed plate. A slightly
        // tall pixel font stays readable; short words are not stretched.
        let sx = (max_w / units as f32).min(max_glyph_h / 7.0 * 1.08);
        let sy = sx / 1.08;
        let width = units as f32 * sx;
        let height = sy * 7.0;
        let x = (cols as f32 - width) * 0.5;
        let y = (rows as f32 - height) * 0.5 - kick.clamp(0.0, 1.0) * 0.42;
        Self { x, y, sx, sy, width, bottom_accent: (y + height + 1.5) as usize }
    }
}

pub(crate) fn blend_weight(t: f32) -> f32 {
    let t=t.clamp(0.,1.);
    t*t*(3.0-2.0*t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn even_and_odd_viewports_keep_the_same_optical_center() {
        for (w,h) in [(128,40),(127,39),(129,41)] {
            let r=SafeRect::stage(w,h);
            assert_eq!(r.x0+r.x1,w);
            assert_eq!(r.y0+r.y1,h);
            assert!(r.x0>0 && r.y0>0);
            let a=vec![[1.0;3];r.width()*r.height()];
            let mut out=vec![[2.0;3];w*h];
            r.composite(&a,&mut out,w);
            for y in 0..h {
                for x in 0..w {
                    let on=(r.x0..r.x1).contains(&x)&&(r.y0..r.y1).contains(&y);
                    assert_eq!(out[y*w+x],[on as i32 as f32;3]);
                }
            }
        }
    }
    #[test]
    fn words_of_varying_lengths_stay_centered_including_the_underline() {
        let safe=SafeRect::stage(128,40);
        for n in 1..=11 {
            for kick in [0.0,0.5,1.0] {
                let f=WordRect::centered(safe.width(),safe.height(),n,kick);
                assert!((f.x*2.0+f.width-safe.width() as f32).abs()<0.001);
                assert!(f.x>0.5 && f.y>0.5 && f.bottom_accent < safe.height()-1);
                assert!(f.sy>0.0 && (f.sx/f.sy - 1.08).abs()<0.001);
            }
        }
    }
    #[test]
    fn transitions_dissolve_each_pixel_instead_of_travelling_or_cropping() {
        assert_eq!(blend_weight(-1.),0.);
        assert_eq!(blend_weight(0.5),0.5);
        assert_eq!(blend_weight(1.2),1.);
    }
}
