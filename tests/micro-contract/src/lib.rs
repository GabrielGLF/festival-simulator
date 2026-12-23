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
