//! Physical projection mapping for the four existing LED wings. The input
//! is the finished main-screen grid, not a second independent visualizer.
//! A compact atlas carries only side crops and four lighting summaries.
/// Kind 1 belongs to the original animated celestial textures. Keep the
/// four physical atlas panels separate so fixed UVs never affect them.
pub(crate) const MAPPED_WING_KIND: u8 = 3;
#[inline]
pub(crate) fn micro_bank_kind(kind: u8) -> u8 {
    if kind == MAPPED_WING_KIND { 1 } else { kind }
}
pub(crate) const COLS: usize = 128;
pub(crate) const ROWS: usize = 40;
const TILE_COLS: usize = 16;
const PX: usize = 2;
const TILE_WIDTH: usize = TILE_COLS * PX;
pub(crate) const WIDTH: usize = 4 * TILE_WIDTH;
pub(crate) const HEIGHT: usize = ROWS * PX;
pub(crate) const BYTES: usize = WIDTH * HEIGHT * 4;
const _: () = assert!(BYTES == 40_960);

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Zone {
    chroma: [f32; 3],
    strength: f32,
}

/// Keep words on the primary plate, including the frozen outgoing art
/// during a dissolve. A new artistic frame can use the full wings as soon
/// as the existing dissolve is finished.
#[derive(Default)]
pub(crate) struct TextGuard(bool);
impl TextGuard {
    pub(crate) fn update(&mut self, typography: bool, dissolving: bool, gift: bool) -> bool {
        self.0 = !gift && (typography || (self.0 && dissolving));
        self.0
    }
}

pub(crate) struct Frame {
    pixels: Box<[u8]>,
    zones: [Zone; 4],
    gift: bool,
}

impl Default for Frame {
    fn default() -> Self {
        let mut pixels = vec![0u8; BYTES].into_boxed_slice();
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self { pixels, zones: [Zone::default(); 4], gift: false }
    }
}

/// Screen order labels belong to installed physical wings, not render order.
/// Atlas tiles run from the extreme left to the extreme right.
pub(crate) fn wing_slot(order: f32) -> usize {
    if order < 0.375 { 0 }
    else if order < 2.0 { 1 }
    else if order < 3.625 { 2 }
    else { 3 }
}

/// Center and the full-width booth/base strip remain primary references.
fn trim_slot(order: f32) -> Option<usize> {
    (order.is_finite() && (order < 1.75 || order > 2.25)).then(|| wing_slot(order))
}

/// Scale/offset in normalized atlas space with half-texel guard bands.
/// No repeat/scroll: two adjacent wings must stay mapped to their own crop.
pub(crate) fn wing_uv(order: f32) -> ([f32; 2], [f32; 2]) {
    let tile = wing_slot(order);
    (
        [(TILE_WIDTH - 1) as f32 / WIDTH as f32, (HEIGHT - 1) as f32 / HEIGHT as f32],
        [(tile as f32 * TILE_WIDTH as f32 + 0.5) / WIDTH as f32, 0.5 / HEIGHT as f32],
    )
}

#[inline]
fn clamp01(v: f32) -> f32 { if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 } }
#[inline]
fn peak(rgb: [f32; 3]) -> f32 { rgb[0].max(rgb[1]).max(rgb[2]) }

/// Use a *section* of the main art to resemble an outward reflected
/// extension. The two tiles on each side share an endpoint. We do not
/// squeeze a full logo or duplicate an entire symbol onto a narrow wing.
fn source_x(tile: usize, u: f32) -> f32 {
    let (a, b) = match tile {
        0 => (54.0, 30.0),
        1 => (30.0, 6.0),
        2 => (121.0, 97.0),
        _ => (97.0, 73.0),
    };
    a + (b - a) * u
}

/// In the real set the wings begin at y=1.2 and have heights 19 or 25m.
/// All use the same y projection as the 21.4m main screen (base y=3.6).
/// The upright outer panels therefore line up vertically with the inner
/// ones at a given physical height, despite the different panel heights.
fn source_y(tile: usize, v: f32) -> (f32, f32) {
    let height = if tile == 0 || tile == 3 { 19.0 } else { 25.0 };
    let y = (1.2 + height * (1.0 - v) - 3.6) * (ROWS - 1) as f32 / 21.4;
    let extent = (y + 1.0).min(ROWS as f32 - y).clamp(0.0, 1.0);
    (y.clamp(0.0, (ROWS - 1) as f32), 0.20 + 0.80 * extent)
}

/// The texture is the projected image. A bounded, hue-preserving
/// midtone lift replaces the former blanket darkening; true black stays
/// black and source highlights cannot saturate into a white wall.
#[inline]
fn grade(rgb: [f32; 3], edge: f32) -> [f32; 3] {
    let p = peak(rgb);
    let k = 0.95 * (1.0 + 0.55 * (1.0 - p)) * edge;
    rgb.map(|v| (v * k).clamp(0.0, 0.95))
}

/// Unlit wing materials use a neutral linear multiplier, not a second
/// colour wash. Use the existing master/chase (including silence, deck,
/// filter and blackout), so more readable art never invents a drop.
#[inline]
pub(crate) fn wing_gain(wave: f32, chase: f32, bass: f32, eq: f32) -> f32 {
    let chase = if chase.is_finite() { chase.clamp(0.0, 2.0) } else { 0.0 };
    let eq = if eq.is_finite() { eq.clamp(0.15, 1.20) } else { 0.15 };
    ((0.64 + 0.36 * clamp01(wave)) * chase
        * (0.74 + 0.42 * clamp01(bass)) * eq).clamp(0.0, 1.12)
}

/// Keep the instant micro accents, but the screen artwork owns its hue:
/// reduce the coloured gain to a small bias around the hit's peak.
#[inline]
pub(crate) fn wing_micro(rgb: [f32; 3]) -> [f32; 3] {
    let p = peak(rgb);
    rgb.map(|v| (p + 0.18 * (v - p)).clamp(0.0, 1.25))
}

#[inline]
fn sample(grid: &[[f32;3]], x: f32, y: f32) -> [f32; 3] {
    let x0 = (x.floor() as usize).min(COLS - 1);
    let y0 = (y.floor() as usize).min(ROWS - 1);
    let x1 = (x0 + 1).min(COLS - 1);
    let y1 = (y0 + 1).min(ROWS - 1);
    let a = grid[y0 * COLS + x0].map(clamp01);
    let b = grid[y0 * COLS + x1].map(clamp01);
    let c = grid[y1 * COLS + x0].map(clamp01);
    let d = grid[y1 * COLS + x1].map(clamp01);
    let tx = x.fract();
    let ty = y.fract();
    let p: [f32;3] = core::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * tx;
        let bottom = c[i] + (d[i] - c[i]) * tx;
        top + (bottom - top) * ty
    });
    // A weak nearest-cell retention preserves one-cell fine geometry when
    // downsizing. It never amplifies brightness above the actual source.
    let nearest = if tx < 0.5 { if ty < 0.5 { a } else { c } }
                  else if ty < 0.5 { b } else { d };
    core::array::from_fn(|i| p[i] * 0.70 + nearest[i] * 0.30)
}

impl Frame {
    pub(crate) fn pixels(&self) -> &[u8] { &self.pixels }

    /// Called only after the original screen changes; quantized art that
    /// maps to the same atlas is not uploaded again. A gift's text does
    /// not enter the projection; the wings revert to a quiet neutral grid.
    pub(crate) fn paint(&mut self, grid: &[[f32;3]], gift: bool, typography: bool) -> bool {
        if gift && self.gift { return false; }
        self.gift = gift;
        let valid = grid.len() == COLS * ROWS && !gift;
        let mut changed = false;
        let mut zones = [Zone::default(); 4];
        for (tile, zone) in zones.iter_mut().enumerate() {
            let mut sum = [0.0f32; 3];
            let mut weight = 0.0;
            for row in 0..ROWS {
                let (y, edge) = source_y(tile, (row as f32 + 0.5) / ROWS as f32);
                // Typography reserves the main plate for readable words.
                // Reflect only the top/bottom decorative background around
                // the 68%-height optical word box; no mirrored letter crop.
                let y = if typography {
                    if y < 19.5 { 2.0 + y / 19.5 * 5.0 }
                    else { 32.0 + (y - 19.5) / 19.5 * 5.0 }
                } else { y };
                for cell in 0..TILE_COLS {
                    let x = source_x(tile, (cell as f32 + 0.5) / TILE_COLS as f32);
                    let rgb = if valid {
                        // The art, frame and cue stay exactly sourced
                        // from the main painter. Grade the local display
                        // response instead of tinting the entire panel.
                        grade(sample(grid, x, y), edge)
                    } else if gift {
                        // Neutral dim checker of the actual panels, no words
                        // or recognisable content carried off the main screen.
                        [if (row + cell) % 6 == 0 {0.056} else {0.028}; 3]
                    } else { [0.0; 3] };
                    let lum = peak(rgb);
                    // Bright content drives trim tint, background does not
                    // wash out a narrow vivid accent in the active art.
                    let w = lum * lum;
                    for i in 0..3 { sum[i] += rgb[i] * lum; }
                    weight += w;
                    let px = [ (rgb[0]*255.0).round() as u8, (rgb[1]*255.0).round() as u8,
                               (rgb[2]*255.0).round() as u8, 255 ];
                    for dy in 0..PX {
                        let offset = ((row*PX + dy)*WIDTH + tile*TILE_WIDTH + cell*PX)*4;
                        for old in self.pixels[offset..offset+PX*4].chunks_exact_mut(4) {
                            if old != px { changed = true; old.copy_from_slice(&px); }
                        }
                    }
                }
            }
            if valid {
                let p = peak(sum);
                if p > 1e-5 {
                    zone.chroma = sum.map(|v| (v / p * 64.0).round() / 64.0);
                    zone.strength = ((((weight / (ROWS*TILE_COLS) as f32).sqrt() * 2.25)
                        .clamp(0.0, 0.64)) * 64.0).round() / 64.0;
                }
            }
        }
        if changed { self.zones = zones; }
        changed
    }

    /// A ring or pillar follows the actual colour of its connected wing.
    /// Preserve the original chase amplitude and micro accents. Peak is
    /// exactly preserved, so architecture cannot suddenly flare brighter.
    #[inline]
    pub(crate) fn trim(&self, order: f32, rgb: [f32;3]) -> [f32;3] {
        let Some(slot) = trim_slot(order) else { return rgb; };
        let zone = self.zones[slot];
        let p = peak(rgb);
        if zone.strength <= 0.0 || p <= 0.001 { return rgb; }
        let mapped = core::array::from_fn(|i| rgb[i] + (p * zone.chroma[i]-rgb[i])*zone.strength);
        let q = peak(mapped);
        if q <= 0.001 { return rgb; }
        mapped.map(|v| v*p/q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pixel(frame: &Frame,tile:usize,row:usize,col:usize)->[u8;3]{
        let i=(row*PX*WIDTH+(tile*TILE_WIDTH+col*PX))*4;
        frame.pixels()[i..i+3].try_into().unwrap()
    }
    #[test] fn mapped_wings_share_micro_lanes_without_reclassifying_legacy_fixtures() {
        assert_ne!(MAPPED_WING_KIND, 0);
        assert_ne!(MAPPED_WING_KIND, 1);
        assert_ne!(MAPPED_WING_KIND, 2);
        assert_eq!(micro_bank_kind(MAPPED_WING_KIND), 1);
        assert_eq!([micro_bank_kind(0),micro_bank_kind(1),micro_bank_kind(2)], [0,1,2]);
    }
    #[test] fn wing_grade_lifts_midtones_but_retains_black_hue_and_headroom() {
        let src = [0.30, 0.12, 0.06];
        let out = grade(src, 1.0);
        assert!(out[0] > 0.38 && out[0] < 0.45);
        assert!((out[1]/out[0] - 0.4).abs() < 1e-5);
        assert_eq!(grade([0.0;3], 1.0), [0.0;3]);
        assert!(grade([1.0;3], 1.0).iter().all(|v| *v <= 0.95));
        assert!(grade(src, 0.2)[0] < out[0] * 0.21);
    }
    #[test] fn wing_gain_retains_blackout_and_eq_and_caps_confirmed_peak() {
        let high = wing_gain(0.6, 1.0, 0.8, 1.0);
        assert!(high > 0.80 && high < 1.0);
        assert_eq!(wing_gain(1.0, 0.0, 1.0, 1.2), 0.0);
        assert!(wing_gain(0.6, 0.03, 0.8, 1.0) < 0.04);
        assert!(wing_gain(0.6, 1.0, 0.8, 0.15) < high * 0.16);
        assert!(wing_gain(1.0, 2.0, 1.0, 1.2) <= 1.12);
        assert!(wing_gain(f32::NAN, f32::NAN, f32::NAN, f32::NAN).is_finite());
        let micro = wing_micro([0.70, 1.0, 0.82]);
        assert!((micro[1] - 1.0).abs() < 1e-6 && micro[0] > 0.94);
        assert_eq!(wing_micro([0.;3]), [0.;3]);
        assert!(wing_micro([1.5;3]).iter().all(|v| *v <= 1.25));
    }
    #[test] fn fixed_uvs_never_cross_atlas_tiles() {
        for (tile, order) in [0.25,0.5,3.5,3.75].into_iter().enumerate() {
            assert_eq!(wing_slot(order),tile);
            let (s,o)=wing_uv(order);
            assert!(o[0] > tile as f32/4.0);
            assert!(o[0]+s[0] < (tile+1) as f32/4.0);
            assert!(o[1]>0.0&&o[1]+s[1]<1.0);
        }
        assert_eq!(source_x(0,1.),source_x(1,0.));
        assert_eq!(source_x(2,1.),source_x(3,0.));
        // y=11m of the two wings maps to the same screen row.
        let (a,_)=source_y(0,1.0-(11.-1.2)/19.);
        let (b,_)=source_y(1,1.0-(11.-1.2)/25.);
        assert!((a-b).abs()<0.0001);
    }
    #[test] fn actual_art_is_split_not_four_duplicate_logos() {
        let grid: Vec<_> = (0..ROWS*COLS).map(|i| {
            let x=i%COLS;
            if (25..=35).contains(&x) { [1.,0.10,0.] }
            else if (95..=106).contains(&x) { [0.,0.2,1.] }
            else { [0.0;3] }
        }).collect();
        let mut f=Frame::default();
        assert!(f.paint(&grid,false,false));
        assert!(!f.paint(&grid,false,false));
        assert!(pixel(&f,0,16,14)[0]>100); // inner seam
        assert!(pixel(&f,1,16,0)[0]>100);
        assert!(pixel(&f,2,16,12)[2]>100);
        assert!(pixel(&f,3,16,0)[2]>100);
        assert_ne!(pixel(&f,0,16,14),pixel(&f,2,16,12));
        assert_eq!(pixel(&f,1,16,15),[0;3]);
        assert_eq!(f.pixels().len(),BYTES);
    }
    #[test] fn gift_does_not_replicate_user_text_and_clears_zones() {
        let mut f=Frame::default();
        let red=vec![[1.0,0.0,0.0];COLS*ROWS];
        assert!(f.paint(&red,false,false));
        assert!(f.paint(&red,true,false));
        assert!(!f.paint(&vec![[0.0,1.0,1.0];COLS*ROWS],true,false));
        assert!(f.pixels().chunks_exact(4).all(|p|p[0]==p[1]&&p[1]==p[2]&&p[0]<=15));
        assert_eq!(f.zones,[Zone::default();4]);
        assert!(f.paint(&red,false,false));
    }
    #[test] fn inherited_palette_bounded_and_black_stays_exact() {
        let data: Vec<_> = (0..ROWS*COLS).map(|i|
            if i%COLS<64{[0.0,1.0,0.0]}else{[1.0,0.10,0.0]}
        ).collect();
        let mut f=Frame::default();f.paint(&data,false,false);
        let start=[0.3,0.3,0.3];
        let left=f.trim(0.5,start);let right=f.trim(3.5,start);
        assert!(left[1]>left[0]&&right[0]>right[1]);
        assert!((peak(left)-0.3).abs()<1e-6 && (peak(right)-0.3).abs()<1e-6);
        assert_eq!(f.trim(2.0,start),start);
        assert_eq!(f.trim(0.25,[0.;3]),[0.;3]);
        f.paint(&vec![[0.0;3];COLS*ROWS],false,false);
        assert_eq!(f.trim(0.5,start),start);
    }
    #[test] fn typography_reserves_central_words_and_maps_decorative_borders() {
        let grid: Vec<_>=(0..ROWS*COLS).map(|i|
            if (10..=29).contains(&(i/COLS)){[1.,0.,0.]}else{[0.,0.4,1.]}
        ).collect();
        let mut f=Frame::default();
        assert!(f.paint(&grid,false,false));
        assert!(f.paint(&grid,false,true));
        assert!(f.pixels().chunks_exact(4).all(|rgb|rgb[0]==0&&rgb[2]>0));
    }
    #[test] fn typography_guard_covers_the_outgoing_dissolve() {
        let mut g=TextGuard::default();
        assert!(g.update(true,false,false));
        assert!(g.update(false,true,false));
        assert!(g.update(false,true,false));
        assert!(!g.update(false,false,false));
        assert!(!g.update(false,true,false));
        assert!(g.update(true,true,false));
        assert!(!g.update(false,true,true));
    }
    #[test] fn rejects_invalid_and_nonfinite_grid_without_adding_light() {
        let mut f=Frame::default();
        assert!(!f.paint(&[],false,false));
        assert!(!f.paint(&vec![[f32::NAN,f32::INFINITY,-1.0];COLS*ROWS],false,false));
        assert!(f.pixels().chunks_exact(4).all(|p|p==[0,0,0,255]));
    }
}
