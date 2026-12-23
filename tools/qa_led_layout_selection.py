#!/usr/bin/env python3
"""Render the actual LED painter headlessly with a small Music test adapter.

Usage: python tools/qa_led_layout.py --out /tmp/led-layout
       python tools/qa_led_layout.py --revision BASELINE --out /tmp/led-baseline
The output is raw PPM, ordered by program ID. No GPU/browser benchmark is
implied: the timings below isolate only CPU composition and LED expansion.
"""
import argparse
import pathlib
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--revision")
parser.add_argument("--out", type=pathlib.Path, required=True)
parser.add_argument("--bench", type=int, default=40)
args = parser.parse_args()
out = args.out.resolve()
out.mkdir(parents=True, exist_ok=True)

def contents(name):
    if args.revision:
        return subprocess.check_output(["git", "-C", str(ROOT), "show", f"{args.revision}:{name}"], text=True)
    return (ROOT / name).read_text()

def extract(src, prefix):
    begin = src.index(prefix)
    pos = src.index("{", begin)
    depth = 0
    for ix in range(pos, len(src)):
        if src[ix] == "{":
            depth += 1
        if src[ix] == "}":
            depth -= 1
            if depth == 0:
                return src[begin:ix+1]
    raise ValueError(prefix)

s = contents("src/main.rs")
body = s[s.index("const SCREEN_PROGRAMS"):s.index("fn micro_led_allowed")]
support = extract(s, "fn hash2(") + "\n" + extract(s, "fn glyph(")
fitted = "fn render_screen_art(" in body
shim = """
#![allow(dead_code,unused_imports)]
use std::f32::consts::PI;
#[derive(Clone,Copy)]
struct Inst{kick:f32,bass:f32,snare:f32,hat:f32,vocal:f32}
struct Hand;
impl Hand {
    fn eq_mid_k(&self)->f32{1.0}
    fn gradient(&self,_:f32)->f32{0.0}
}
struct Detail{level:f32,silence:bool,phase:f32}
impl Detail {
    fn band(&self,i:usize)->f32{(0.50+0.34*(i as f32*0.77+self.phase*3.0).sin()).clamp(0.,1.)}
    fn envelope(&self,u:f32)->f32{(0.56+0.40*(u*12.0+self.phase*5.0).sin()).clamp(0.,1.)}
}
pub(crate)struct Music {
    playing:bool,drop:bool,musical_state:String,festival_energy:f32,beat_total:f32,
    beat_phase:f32,beats_to_drop:Option<f32>,low:f32,mid:f32,high:f32,instruments:Inst,
    hand:Hand,audio_detail:Option<Detail>,silence:bool,impact_edge:bool,resuming_view:bool,bpm:f32
}
impl Music { fn pulse(&self)->f32{(-self.beat_phase*5.5).exp()} }
fn qa_value(_: &str)->Option<String>{None}
mod eclipse{
    pub fn active()->bool{false}
    pub fn arches(_: &crate::Music,_:f32,_:usize,_:usize,_:&mut Vec<[f32;3]>){}
}
"""
main = """
fn example(n: usize, sample: usize) -> Music {
    let beat=12.0 + sample as f32*0.1717;
    let quiet=matches!(n,2|6|8|13|14|18|19);
    Music {
        playing:true,drop:!quiet && n%2==1,
        musical_state:if quiet{"BREAKDOWN"}else{"GROOVE"}.into(),
        festival_energy:if quiet{30.0}else{85.0},
        beat_total:beat,beat_phase:beat.fract(),
        beats_to_drop:Some(4.),low:0.82,mid:0.60,high:0.50,hand:Hand,
        instruments:Inst{kick:0.84,bass:0.74,snare:0.63,hat:0.52,vocal:0.58},
        audio_detail:Some(Detail{level:0.7,silence:false,phase:beat.fract()}),
        silence:false,impact_edge:false,resuming_view:false,bpm:128.0,
    }
}
fn main() {
    let args:Vec<_>=std::env::args().collect();
    let loops=args[2].parse::<usize>().unwrap();
    let primary=[0.21,0.32,0.92];let accent=[0.98,0.31,0.42];
    let mut out=Vec::new();
    let mut art=Vec::new();
    let mut mask=Vec::new();
    let mut pcol=Vec::new();
    let mut pixels=Vec::new();
    GATE_CHECK
    let mut scratch=ScreenScratch::default();
    for n in 0..SCREEN_PROGRAMS.len() {
        let m=example(n,4);
        let ctx=ScreenCtx::new(&m,2.0,screen_family(&m),2);
        DRAW
        assert_eq!(out.len(),128*40);
        assert!(out.iter().flatten().all(|v|v.is_finite()));
        panel::expand(&out,&mut pixels);
        let mut ppm=b"P6\\n768 240\\n255\\n".to_vec();
        for px in pixels.chunks_exact(4){ppm.extend_from_slice(&px[..3]);}
        std::fs::write(format!("{}/{:02}-{}.ppm",args[1],n,SCREEN_PROGRAMS[n]),ppm).unwrap();
    }
    let mut time=Vec::new();
    for n in 0..SCREEN_PROGRAMS.len() {
        let started=std::time::Instant::now();
        for j in 0..loops {
            let m=example(n,j);
            let ctx=ScreenCtx::new(&m,j as f32*0.08,screen_family(&m),2);
            DRAW
            panel::expand(&out,&mut pixels);
            std::hint::black_box(&pixels);
        }
        time.push(started.elapsed().as_secs_f64()*1000.0 / loops as f64);
        println!("{:02} {} {:.3} ms/frame",n,SCREEN_PROGRAMS[n],time[n]);
    }
    let mut total=0.0;
    for (mode, state, energy) in [
        (0,"BREAKDOWN",28.0),(1,"BUILDUP",65.0),(2,"GROOVE",54.0),
        (3,"HIGH_ENERGY",85.0),(4,"DROP",90.0),(5,"IDLE",50.0),
    ]{
        let mut m=example(0,4);
        m.playing=mode!=5;
        m.drop=mode==4;
        m.musical_state=state.into();m.festival_energy=energy;
        let mut seen=[false;SCREEN_PROGRAMS.len()];
        let started=std::time::Instant::now();
        for j in 0..360 {
            m.beat_total=j as f32*0.51;
            m.beat_phase=m.beat_total.fract();
            let fam=screen_family(&m);
            let slot=(m.beat_total/screen_family_table(fam).2).floor() as i64;
            let program=screen_program_at(fam,slot);
            seen[program]=true;
            screen_grid(&m,j as f32*0.13,primary,accent,128,40,&mut scratch);
            assert_eq!(scratch.grid.len(),128*40);
            assert!(scratch.grid.iter().flatten().all(|v|v.is_finite()));
            panel::expand(&scratch.grid,&mut pixels);
            std::hint::black_box(&pixels);
        }
        let ms=started.elapsed().as_secs_f64()*1000.0/360.0;
        total+=ms;
        println!("cycle {}: {} programs {:.3} ms/frame",state,seen.into_iter().filter(|b|*b).count(),ms);
    }
    println!("mean over musical cycles {:.3} ms/frame",total/6.0);
}
"""
gate_check = """
    {
        let mut m=example(0,0);
        m.drop=false;m.playing=true;m.musical_state="GROOVE".into();
        m.festival_energy=54.0;m.beat_total=16.0;m.beat_phase=0.0;
        let mut g=ScreenScratch::default();
        screen_grid_directed(&m,1.0,primary,accent,128,40,&mut g,Some((16.0,false,false)));
        let old=g.selection.unwrap();
        let pixels_before=g.grid.clone();
        for i in 1..20 {
            m.beat_total=16.0+i as f32*0.1;m.beat_phase=m.beat_total.fract();
            m.musical_state=if i%2==0{"GROOVE"}else{"HIGH_ENERGY"}.into();
            screen_grid_directed(&m,1.0+i as f32*0.05,primary,accent,128,40,&mut g,Some((m.beat_total,false,false)));
            assert!(g.selection==Some(old),"state chatter should not restart the selected program");
        }
        assert!(g.grid!=pixels_before,"holding the program must not freeze animation");
        m.musical_state="HIGH_ENERGY".into();m.beat_total=18.2;
        screen_grid_directed(&m,2.2,primary,accent,128,40,&mut g,Some((18.2,false,false)));
        assert!(g.selection==Some(old));
        m.beat_total=19.02;
        screen_grid_directed(&m,2.6,primary,accent,128,40,&mut g,Some((19.02,false,false)));
        assert!(g.selection.unwrap().family==ScreenFamily::High);
        m.beat_total=19.11;
        screen_grid_directed(&m,2.65,primary,accent,128,40,&mut g,Some((19.11,true,false)));
        assert!(g.selection.unwrap().family==ScreenFamily::Drop);
        assert!(g.dissolve.is_none(),"confirmed impact must be crisp");
        m.beat_total=19.2;
        let impact=g.selection;
        screen_grid_directed(&m,2.7,primary,accent,128,40,&mut g,Some((19.2,false,true)));
        assert!(g.selection==impact,"hold must preserve the actual displayed clip");
        m.resuming_view=true;m.beat_total=48.1;
        screen_grid_directed(&m,4.0,primary,accent,128,40,&mut g,Some((48.1,false,false)));
        assert!(g.selection.unwrap().family==ScreenFamily::High);
        assert!(g.dissolve.is_none());
        println!("PASS: actual screen painter holds during chatter, animates, quantizes stable transitions, cuts on confirmed drop and resets on resume");
    }
""" if "screen_cue_gate::" in body else ""

if "show_character::" in body:
    gate_check += """
    {
        let mut m=example(0,0);
        m.drop=false;m.playing=true;m.musical_state="GROOVE".into();m.festival_energy=54.0;
        m.beat_total=16.0;
        let mut sc=ScreenScratch::default();
        screen_grid_directed(&m,1.0,primary,accent,128,40,&mut sc,Some((16.0,false,false)));
        let prior=sc.active_program;
        sc.character=show_character::Style::Industrial;
        screen_grid_directed(&m,1.1,primary,accent,128,40,&mut sc,Some((16.2,false,false)));
        assert_eq!(sc.active_program,prior,"style must not interrupt current clip");
        for j in 17..32 {m.beat_total=j as f32;screen_grid_directed(&m,1.2,primary,accent,128,40,&mut sc,Some((m.beat_total,false,false)));}
        m.beat_total=32.1;
        screen_grid_directed(&m,2.0,primary,accent,128,40,&mut sc,Some((32.1,false,true)));
        assert_eq!(sc.active_program,prior,"style must not interrupt hold");
        screen_grid_directed(&m,2.1,primary,accent,128,40,&mut sc,Some((32.1,false,false)));
        let (pool,offset,_)=screen_family_table(ScreenFamily::Groove);
        assert_eq!(sc.active_program,Some(show_character::program(sc.character,pool,2,offset)));
        println!("PASS: adaptive character retains the displayed clip, respects a hold, uses a legal authored program");
    }
    {
        let mut m=example(0,0);
        m.drop=false;m.playing=true;m.musical_state="GROOVE".into();
        m.festival_energy=65.0;m.beat_total=4.0;m.beat_phase=0.0;
        let folder=format!("{}/characters",args[1]);
        std::fs::create_dir_all(&folder).unwrap();
        let mut selected=std::collections::BTreeSet::new();
        for (label,style) in [
            ("psytrance",show_character::Style::Hypnotic),
            ("techno",show_character::Style::Industrial),
            ("progressive",show_character::Style::Melodic),
            ("bigroom",show_character::Style::Monumental)
        ]{
            let mut e=show_character::Editor::default();e.force(style);
            let (pc,ac)=e.palette((primary,accent),0);
            let mut sc=ScreenScratch::default();sc.character=style;
            screen_grid_directed(&m,2.0,pc,ac,128,40,&mut sc,Some((4.0,false,false)));
            let program=sc.active_program.unwrap();selected.insert(program);
            assert!(sc.grid.iter().flatten().all(|v|v.is_finite()));
            panel::expand(&sc.grid,&mut pixels);
            let mut ppm=b"P6\\n768 240\\n255\\n".to_vec();
            for px in pixels.chunks_exact(4){ppm.extend_from_slice(&px[..3]);}
            std::fs::write(format!("{}/{}-{}.ppm",folder,label,SCREEN_PROGRAMS[program]),ppm).unwrap();
            println!("character {}: {}",label,SCREEN_PROGRAMS[program]);
        }
        assert_eq!(selected.len(),4,"four visually distinct groove treatments");
    }
"""


if "led_mosaic::" in body:
    gate_check += """
    {
        use show_character::Style;
        let styles=[Style::Neutral,Style::Hypnotic,Style::Industrial,Style::Melodic,Style::Monumental];
        let families=[("IDLE",16.,false,false),("BREAKDOWN",16.,true,false),("BUILDUP",8.,true,false),
            ("DROP",8.,true,true),("HIGH_ENERGY",8.,true,false),("GROOVE",16.,true,false)];
        let mut selected=0;let mut cases=0;
        for style in styles {for (state,period,playing,drop) in families {for slot in 0..10 {
            let mut m=example(0,0);
            m.playing=playing;m.drop=drop;m.festival_energy=54.;
            m.musical_state=state.into();m.beat_total=period*slot as f32+0.2;
            let mut sc=ScreenScratch::default();sc.character=style;
            let t=if playing{1.0}else{slot as f32*8.+0.1};
            screen_grid_directed(&m,t,primary,accent,128,40,&mut sc,Some((m.beat_total,false,false)));
            let expected=style==Style::Industrial && matches!(state,"BUILDUP"|"HIGH_ENERGY"|"GROOVE") && slot%5==4;
            assert_eq!(sc.active_program==Some(31),expected,"style {:?}, state {}, slot {}",style,state,slot);
            selected+=usize::from(sc.active_program==Some(31));cases+=1;
        }}}
        assert_eq!(selected,6);assert_eq!(cases,300);
        let mut m=example(0,0);m.playing=true;m.drop=false;m.musical_state="HIGH_ENERGY".into();
        m.festival_energy=67.;m.beat_total=31.9;m.beat_phase=0.9;
        let mut sc=ScreenScratch::default();sc.character=Style::Industrial;
        screen_grid_directed(&m,1.,primary,accent,128,40,&mut sc,Some((31.9,false,false)));
        let prior=sc.active_program;assert_ne!(prior,Some(31));
        m.beat_total=32.1;m.beat_phase=0.1;
        screen_grid_directed(&m,1.1,primary,accent,128,40,&mut sc,Some((32.1,false,true)));
        assert_eq!(sc.active_program,prior,"hold before new slot");
        screen_grid_directed(&m,1.2,primary,accent,128,40,&mut sc,Some((32.1,false,false)));
        assert_eq!(sc.active_program,Some(31));
        // Exercise actual painter at a fixed beat, changing the musical signal
        // only, to distinguish amplitude response from a timed animation.
        sc.dissolve=None;
        screen_grid_directed(&m,2.,primary,accent,128,40,&mut sc,Some((32.1,false,false)));
        let original=sc.grid.clone();
        m.beat_phase=0.85;m.mid=0.95;m.high=0.95;m.instruments.hat=0.95;
        screen_grid_directed(&m,2.1,primary,accent,128,40,&mut sc,Some((32.1,false,false)));
        assert_eq!(sc.active_program,Some(31));assert_ne!(sc.grid,original);
        m.drop=true;m.musical_state="DROP".into();m.beat_total=32.2;
        screen_grid_directed(&m,2.2,primary,accent,128,40,&mut sc,Some((32.2,true,true)));
        assert_ne!(sc.active_program,Some(31));assert!(sc.dissolve.is_none());
        println!("PASS: mosaic director 300 style/family/slot cases; 6 intended picks; hold, signal response, confirmed drop.");
    }
"""

drawing = "render_screen_program(n,&ctx,primary,accent,128,40,&mut out,ART&mut pcol,&mut mask);"
drawing = drawing.replace("ART", "&mut art," if fitted else "")
with tempfile.TemporaryDirectory() as d:
    tmp = pathlib.Path(d)
    for f in ("panel.rs", "led_layout.rs", "led_varied.rs") + (("screen_cue_gate.rs",) if "screen_cue_gate::" in body else ()):
        if f == "panel.rs" or fitted:
            (tmp / f).write_text(contents("src/"+f))
    if "led_holographic::" in body:
        (tmp / "led_holographic.rs").write_text(contents("src/led_holographic.rs"))
    modules = "mod panel;\n" + ("mod led_layout;mod led_varied;\n" if fitted else "") + ("mod screen_cue_gate;\n" if "screen_cue_gate::" in body else "")
    if "show_character::" in body:
        (tmp / "show_character.rs").write_text(contents("src/show_character.rs"))
        modules += "mod show_character;\n"
    if "led_holographic::" in body:
        modules += "mod led_holographic;\n"
    if "led_mosaic::" in body:
        (tmp / "led_mosaic.rs").write_text(contents("src/led_mosaic.rs"))
        modules += "mod led_mosaic;\n"
    shim = shim.replace('let mut art=Vec::new();','') if not fitted else shim
    main = main.replace('let mut art=Vec::new();', '') if not fitted else main
    (tmp / "screen.rs").write_text(shim + modules + support + body + main.replace("DRAW", drawing).replace("GATE_CHECK",gate_check))
    subprocess.run(["rustc","--edition","2021","-O",str(tmp/"screen.rs"),"-o", str(tmp/"render")],check=True)
    subprocess.run([str(tmp/"render"),str(out),str(args.bench)],check=True)
