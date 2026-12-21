//! Rasterização da matriz LED 128×40 em RGBA 768×240.
const STRIDE: usize = 768 * 4;

pub fn expand(grid: &[[f32; 3]], frame: &mut Vec<u8>) {
    debug_assert_eq!(grid.len(), 128 * 40);
    frame.resize(STRIDE * 240, 0);
    const OFF: [u8; 4] = [0, 0, 0, 255];
    for (cells, band) in grid.rchunks_exact(128).zip(frame.chunks_exact_mut(6 * STRIDE)) {
        // Converta cada cor uma única vez e espelhe as linhas do LED.
        for (x, c) in cells.iter().enumerate() {
            let [r, g, b] = c.map(|v| (v.clamp(0., 1.) * 255.) as u8);
            let p = [r, g, b, 255];
            let i = x * 24;
            band[i..i+24].copy_from_slice(&[OFF, OFF, p, p, OFF, OFF].as_flattened()[..]);
            band[STRIDE+i..STRIDE+i+24].copy_from_slice(&[OFF, p, p, p, p, OFF].as_flattened()[..]);
            band[2*STRIDE+i..2*STRIDE+i+24].copy_from_slice(&[p; 6].as_flattened()[..]);
        }
        for row in 0..3 {
            band.copy_within(row*STRIDE..(row+1)*STRIDE, (5-row)*STRIDE);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matches_original_every_pixel() {
        let grid: Vec<_> = (0..5120).map(|i| [i as f32 / 5120., (i%31) as f32 / 25., -0.1]).collect();
        let mut frame = vec![99; 768 * 240 * 4];
        super::expand(&grid, &mut frame);
        for (i, rgba) in frame.chunks_exact(4).enumerate() {
            let (x,y) = (i%768, i/768);
            let mask = [12,30,63,63,30,12][y%6];
            let c = grid[(239-y)/6*128 + x/6];
            let rgb = if mask >> (x%6) & 1 == 1 {
                c.map(|v| (v.clamp(0.,1.) * 255.) as u8)
            } else { [0; 3] };
            assert_eq!(rgba, &[rgb[0],rgb[1],rgb[2],255]);
        }
    }
}
