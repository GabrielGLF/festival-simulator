//! Host-side integration of the exact production packet parser, timestamp
//! rules and architectural LED palette. No Bevy or GPU required.
#[cfg(test)]
#[path = "../../../src/audio_detail.rs"]
mod audio_detail;
#[cfg(test)]
#[path = "../../../src/architectural_accents.rs"]
mod architectural_accents;
#[cfg(test)]
#[path = "../../../src/dj_control.rs"]
mod dj_control;
#[cfg(test)]
mod contract {
    use super::{architectural_accents::Banks,audio_detail::{self,AudioDetail}};
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Packet {
        #[serde(default,deserialize_with="audio_detail::deserialize")]
        audio_detail:Option<AudioDetail>,
    }
    fn packet(silence:bool)->Packet {
        serde_json::from_value(serde_json::json!({"audio_detail":{
            "bands": [0.17,0.19,0.24,0.44,0.46,0.63,0.58,0.51],
            "wave": vec![0.22;16],"transients":vec![0.0;8],
            "level":0.25,"silence":silence,"sample_age_ms":4,
            "micro":[
                {"seq":12,"band":0,"strength":1.0,"age_ms":48.0,"gap_ms":55.0},
                {"seq":13,"band":1,"strength":1.0,"age_ms":34.0,"gap_ms":48.0},
                {"seq":14,"band":2,"strength":1.0,"age_ms":17.0,"gap_ms":43.0},
                {"seq":15,"band":2,"strength":1.0,"age_ms":0.0,"gap_ms":40.0}
            ]
        }})).unwrap()
    }
    fn banks(detail:&AudioDetail,elapsed:f32)->Banks{
        let mut b=Banks::default();
        for hit in detail.hits(elapsed){b.push(hit.slot(),hit.pulse(),hit.color(),hit.roll());}
        b
    }
    #[test]fn parser_to_architecture_preserves_frequency_and_lane(){
        let(detail,_)=packet(false).audio_detail.unwrap().fresh(Some(100.0),100.008).unwrap();
        let b=banks(&detail,0.0);let c=[0.5;3];
        let low=b.apply(1,0.5,c);let mid=b.apply(1,3.5,c);
        let upper_l=b.apply(1,0.25,c);let upper_r=b.apply(1,3.75,c);
        assert!(low[0]>low[2]);assert!(mid[2]>mid[1]);
        assert!(upper_l[2]>upper_l[0]&&upper_r[2]>upper_r[0]);
        assert_eq!(b.apply(0,2.0,c),c);
        assert_eq!(b.apply(2,2.0,c),c);
    }
    #[test]fn stale_capture_does_not_replay_when_a_tab_resumes(){
        let detail=packet(false).audio_detail.unwrap();
        assert!(detail.fresh(Some(100.0),100.25).is_none());
        let(detail,_)=packet(false).audio_detail.unwrap().fresh(Some(100.0),100.005).unwrap();
        assert!(banks(&detail,0.0).any());
        assert!(!banks(&detail,200.0).any());
    }
    #[test]fn silence_and_legacy_packets_do_not_invent_accents(){
        let(detail,_)=packet(true).audio_detail.unwrap().fresh(Some(100.0),100.005).unwrap();
        assert!(!banks(&detail,0.0).any());
        let old:Packet=serde_json::from_str("{}").unwrap();
        assert!(old.audio_detail.is_none());
    }
    /// Optional additional check fed by the existing PCM/Bridge fixture
    /// generator, so the synthetic accelerated melody exercises the full
    /// packet parser -> LED bank chain as well as the ray detector.
    #[test]fn pcm_fixture_if_available(){
        let Ok(path)=std::env::var("FESTIVAL_PCM_FIXTURE") else{return;};
        let source=std::fs::read_to_string(path).unwrap();
        let phrases:Vec<Vec<serde_json::Value>>=serde_json::from_str(&source).unwrap();
        assert_eq!(phrases.len(),2);
        for (idx,phrase) in phrases.iter().enumerate() {
            let mut seen=std::collections::BTreeSet::new();
            let mut lit=0;
            for frame in phrase {
                let p:Packet=serde_json::from_value(serde_json::json!({"audio_detail":frame})).unwrap();
                let Some((detail,_))=p.audio_detail.unwrap().fresh(Some(100.0),100.010) else{continue};
                for hit in detail.hits(6.0){
                    if hit.band as usize==idx+1 && hit.pulse()>0.035{seen.insert(hit.seq);}
                }
                if banks(&detail,6.0).any(){lit+=1;}
            }
            assert!(seen.len()>=9,"band {} seen {} hits",idx+1,seen.len());
            assert!(lit>=9,"band {} lit {} frames",idx+1,lit);
            println!("PCM band {}: {} distinct hits, {} accent frames",idx+1,seen.len(),lit);
        }
    }
}

#[cfg(test)]
#[path = "../../../src/micro_led.rs"]
mod micro_led;
#[cfg(test)]
mod r80_visual_contract {
    use super::{audio_detail::MicroHit,micro_led};
    mod previous {
//! Localized accents over the screen program, not a full-screen strobe.
use crate::audio_detail::MicroHit;

pub(super) fn paint(grid: &mut [[f32; 3]], cols: usize, rows: usize, hit: MicroHit) {
    let strength = hit.strength * (1.0 - hit.age_ms / 155.0).clamp(0.0, 1.0);
    if strength < 0.035 || rows < 12 || cols < 24 || grid.len() < cols * rows {
        return;
    }
    let slot = hit.slot();
    let right = slot % 2 == 1;
    let second = slot >= 2;
    let roll = hit.roll();
    let color = hit.color();
    let low = hit.band == 0;
    let travel = ((hit.age_ms * (0.075 + 0.09 * roll)) as usize).min(cols / 5);
    let lane = if low { rows - 6 } else if hit.band == 1 { (rows - 3).min(10) } else { 5 };
    let span = 9 + (roll * 9.0) as usize + if low { 4 } else { 0 };
    for offset in 0..span {
        let edge_x = 3 + travel + offset + if second { 5 } else { 0 };
        if edge_x >= cols { break; }
        let x = if right { cols - 1 - edge_x } else { edge_x };
        let slope = if low { offset / 6 } else { offset / 4 };
        let center = if low { lane - slope } else { lane + slope };
        let fade = 1.0 - offset as f32 / span as f32;
        for (row, gain) in [(center - 1, 0.29), (center, 0.85), (center + 1, 0.36)] {
            if row >= rows { continue; }
            let c = &mut grid[row * cols + x];
            let a = (gain * fade * strength).min(0.72);
            for i in 0..3 {
                c[i] += a * (0.72 * color[i] - 0.20 * c[i]);
                c[i] = c[i].min(1.32);
            }
        }
    }
}


    }
    #[test]
    fn bass_and_slow_accents_are_exact_and_rapid_upper_bands_are_local() {
        for seq in 1..=4 {
            for band in 0..3 {
                for age in [0.,25.,65.,110.,155.] {
                    for gap in [43.,68.,160.,190.,215.] {
                        let mut prior=[[0.2,0.1,0.25];128*40];let mut candidate=prior;
                        let hit=MicroHit{seq,band,strength:0.85,age_ms:age,gap_ms:gap};
                        previous::paint(&mut prior,128,40,hit);micro_led::paint(&mut candidate,128,40,hit);
                        if band==0||gap>=160.||age>=155. {assert_eq!(prior,candidate);}
                        else {assert!(candidate.iter().enumerate().all(|(i,c)| *c==[0.2,0.1,0.25]||if seq%2==0 {i%128<42}else{i%128>=86}));}
                    }
                }
            }
        }
    }
    #[test]
    fn optional_screen_grid_fixtures() {
        let Some(dir)=std::env::var_os("LED_MICRO_FIXTURES_DIR") else{return;};
        let dir=std::path::PathBuf::from(dir);std::fs::create_dir_all(&dir).unwrap();
        for (bandname,band) in [("mid",1),("treble",2),("bass",0)] {
            for gap in [43,68,190] {
                let grid=std::array::from_fn::<_,{128*40},_>(|i|{
                    let x=(i%128) as f32/128.0;let y=(i/128)as f32/40.0;
                    let line=if ((x*7.0+y*3.0).fract()-0.5).abs()<0.06{0.30}else{0.03};
                    [line*0.5,line*0.34,line]
                });
                for (variant,paint) in [("prior",previous::paint as fn(&mut [[f32;3]],usize,usize,MicroHit)),("new",micro_led::paint)] {
                    let mut out=grid;
                    for (seq,age,strength) in [(1,73.0,0.8),(2,25.0,0.9)] {
                        paint(&mut out,128,40,MicroHit{seq,band,strength,age_ms:age,gap_ms:gap as f32});
                    }
                    let mut ppm=b"P6\n128 40\n255\n".to_vec();
                    for pixel in out {for c in pixel {ppm.push((c.clamp(0.,1.)*255.).round() as u8);}}
                    std::fs::write(dir.join(format!("{bandname}-{gap}-{variant}.ppm")),ppm).unwrap();
                }
            }
        }
    }
}
