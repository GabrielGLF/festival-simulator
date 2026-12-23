//! Dependency-free CPU microbenchmark; not a renderer/GPU FPS estimate.
//! rustc --edition 2021 -O tools/bench_projection_mapping.rs -o /tmp/bench-mapping
//! /tmp/bench-mapping
#[path = "../src/projection_mapping.rs"]
mod mapping;
use std::{hint::black_box,time::Instant};
fn main() {
    let mut frame = mapping::Frame::default();
    let mut grid = vec![[0.0;3];mapping::COLS*mapping::ROWS];
    let mut changed = Vec::with_capacity(1200);
    let mut repeated = Vec::with_capacity(1200);
    let mut uploads = 0usize;
    for k in 0..1260 {
        let beat=k as f32*0.09;
        for (i,c) in grid.iter_mut().enumerate() {
            let x=(i%mapping::COLS) as f32;
            let y=(i/mapping::COLS) as f32;
            let pulse=((x*0.17+y*0.23+beat).sin()*0.5+0.5).powi(4);
            *c=[pulse,(pulse*0.65+beat.sin()*0.12).clamp(0.,1.),pulse*0.34];
        }
        let t=Instant::now();
        let dirty=frame.paint(black_box(&grid),false,false);
        black_box(frame.trim(0.5,[0.25,0.55,0.9]));
        black_box(frame.pixels());
        let a=t.elapsed().as_secs_f64()*1e3;
        let t=Instant::now();
        assert!(!frame.paint(black_box(&grid),false,false));
        let b=t.elapsed().as_secs_f64()*1e3;
        if k>=60 { changed.push(a); repeated.push(b); uploads+=usize::from(dirty); }
    }
    for (name,times) in [("changing", &mut changed), ("repeated", &mut repeated)] {
        times.sort_by(f64::total_cmp);
        println!("{name}: CPU ms median {:.3} p95 {:.3} p99 {:.3}",times[600],times[1139],times[1187]);
    }
    println!("uploads {uploads}/1200, max {} bytes/texture update",mapping::BYTES);
}
