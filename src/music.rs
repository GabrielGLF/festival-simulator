
use bevy::prelude::*;
use serde::{Deserialize, Deserializer};
use std::sync::{Arc, Mutex};
pub const BRIDGE_URL: &str = "http://127.0.0.1:5001/music";
const POLL_INTERVAL: f32 = 0.04; 
const SSE_STALE_SECS: f32 = 1.0; 
const DEMO_AFTER_SECS: f32 = 2.5;
const DEMO_BPM: f32 = 126.0;
const DROP_EDGE_COOLDOWN_BEATS: f32 = 4.0;
#[derive(Clone, Copy, Default)]
pub struct Instruments {
    pub kick: f32,
    pub snare: f32,
    pub hat: f32,
    pub bass: f32,
    pub vocal: f32,
}
#[derive(Clone, Copy)]
pub struct Hand {
    pub filter: f32,
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
    pub crossfader: f32,
    pub deck_volume: f32,
}
impl Default for Hand {
    fn default() -> Self {
        Self { filter: 0.5, eq_low: 0.5, eq_mid: 0.5, eq_high: 0.5, crossfader: 0.5, deck_volume: 1.0 }
    }
}
impl Hand {
    pub fn filter_dev(&self) -> f32 {
        ((self.filter - 0.5) * 2.0).clamp(-1.0, 1.0)
    }
    pub fn xf_signed(&self) -> f32 {
        ((self.crossfader - 0.5) * 2.0).clamp(-1.0, 1.0)
    }
    pub fn deck_k(&self) -> f32 {
        0.25 + 0.75 * self.deck_volume.clamp(0.0, 1.0)
    }
    
    pub fn eq_low_k(&self) -> f32 {
        (0.15 + 1.7 * self.eq_low).clamp(0.15, 1.35)
    }
    pub fn eq_mid_k(&self) -> f32 {
        (0.30 + 1.4 * self.eq_mid).clamp(0.30, 1.25)
    }
    pub fn eq_high_k(&self) -> f32 {
        (0.30 + 1.4 * self.eq_high).clamp(0.30, 1.25)
    }
    
    
    pub fn gradient(&self, u: f32) -> f32 {
        let xf = self.xf_signed();
        (0.5 * (1.0 + u.clamp(-1.0, 1.0) * xf) * xf.abs() * 0.85).clamp(0.0, 0.9)
    }
    
    pub fn tint(&self, c: [f32; 3], amt: f32) -> [f32; 3] {
        let dev = self.filter_dev() * amt.clamp(0.0, 1.0);
        if dev < 0.0 {
            let x = -dev;
            let m = [
                c[0] + (0.80 - c[0]) * x * 0.60,
                c[1] + (0.06 - c[1]) * x * 0.60,
                c[2] + (0.02 - c[2]) * x * 0.60,
            ];
            let k = 1.0 - 0.40 * x;
            [m[0] * k, m[1] * k, m[2] * k]
        } else if dev > 0.0 {
            let k = 1.0 + 0.10 * dev;
            [
                ((c[0] + (0.80 - c[0]) * dev * 0.38) * k).min(1.0),
                ((c[1] + (0.95 - c[1]) * dev * 0.38) * k).min(1.0),
                ((c[2] + (1.00 - c[2]) * dev * 0.38) * k).min(1.0),
            ]
        } else {
            c
        }
    }
    
    pub fn filter_k(&self) -> f32 {
        1.0 + 0.28 * self.filter_dev().max(0.0) + 0.35 * self.filter_dev().min(0.0)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CueKind {
    DropImpact,
    BlackoutStart,
    SilenceStart,
    SilenceEnd,
    SilenceBreath,
    BarBoundary,
    PhraseBoundary,
}
#[derive(Clone, Copy)]
struct ScheduledCue {
    beat: f32,
    kind: CueKind,
    locked: bool,
}
#[derive(Clone, Default)]
pub struct CueScheduler {
    queue: Vec<ScheduledCue>,
}
impl CueScheduler {
    
    const LOCK_WINDOW: f32 = 2.0;
    pub fn peek(&self, kind: CueKind) -> Option<f32> {
        self.queue.iter().filter(|c| c.kind == kind).map(|c| c.beat)
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }
    pub fn has_locked(&self, kind: CueKind) -> bool {
        self.queue.iter().any(|c| c.kind == kind && c.locked)
    }
    
    pub fn schedule_locked(&mut self, kind: CueKind, beat: f32) {
        if let Some(cur) = self.queue.iter().filter(|c| c.kind == kind && c.locked)
            .map(|c| c.beat).min_by(|a, b| a.partial_cmp(b).unwrap())
        {
            if cur <= beat {
                return;
            }
        }
        self.queue.retain(|c| c.kind != kind);
        self.queue.push(ScheduledCue { beat, kind, locked: true });
    }
    pub fn schedule_provisional(&mut self, kind: CueKind, beat: f32, now: f32) {
        if self.has_locked(kind) {
            return; 
        }
        if let Some(cur) = self.peek(kind) {
            let locked_window = cur - now <= Self::LOCK_WINDOW && cur >= now - 0.5;
            
            if locked_window && beat > cur - 1.0 && beat < cur + 2.0 {
                return;
            }
            if (cur - beat).abs() < 0.02 {
                return;
            }
        }
        self.queue.retain(|c| c.kind != kind);
        self.queue.push(ScheduledCue { beat, kind, locked: false });
    }
    pub fn schedule_boundary(&mut self, kind: CueKind, beat: f32) {
        if self.queue.iter().any(|c| c.kind == kind && (c.beat - beat).abs() < 0.01) {
            return;
        }
        self.queue.push(ScheduledCue { beat, kind, locked: false });
    }
    pub fn cancel_provisional(&mut self, kind: CueKind, after: f32) {
        self.queue.retain(|c| !(c.kind == kind && !c.locked && c.beat > after));
    }
    
    pub fn poll(&mut self, now: f32) -> Vec<CueKind> {
        let mut fired = Vec::new();
        self.queue.retain(|c| {
            if c.beat > now {
                return true;
            }
            let late = now - c.beat;
            let max_late = match c.kind {
                CueKind::DropImpact => 0.5,
                CueKind::BarBoundary | CueKind::PhraseBoundary => 1.0,
                _ => 2.0,
            };
            if late <= max_late {
                fired.push(c.kind);
            }
            false
        });
        fired
    }
    pub fn prune(&mut self, now: f32) {
        self.queue.retain(|c| c.beat >= now - 2.0);
        if self.queue.len() > 32 {
            self.queue.drain(..self.queue.len() - 32);
        }
    }
}
#[derive(Resource, Clone)]
pub struct Music {
    pub connected: bool,
    pub source: String,
    
    pub signal_quality: String,
    pub protocol_version: i64,
    pub playing: bool,
    pub bpm: f32,
    pub beat_phase: f32,
    
    pub beat_total: f32,
    pub drop_edge: bool,
    pub hud_extra: String,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub overall: f32,
    pub festival_energy: f32,
    pub musical_state: String,
    pub drop: bool,
    pub sync_offset_ms: f32,
    
    pub beats_to_drop: Option<f32>,
    
    pub silence: bool,
    
    
    pub silence_stage: u8,
    pub instruments: Instruments,
    pub instruments_live: bool,
    pub hand: Hand,
    pub next_drop_target: Option<f32>,
    pub beats_to_silence: Option<f32>,
    
    pub silence_duration_beats: Option<f32>,
    pub analysis_ready: bool,
    pub diag_on: bool,
    pub bridge_version: String,
    pub state_reason: String,
    pub drop_score: f32,
    pub drop_source: String,
    pub drop_confidence: f32,
    pub analysis_reason: String,
    pub analysis_path: String,
    pub disabled_verbs: Vec<String>,
    pub audio_device: String,
    pub audio_reason: String,
    pub last_transition_text: String,
    pub auto_offset_ms: Option<f32>,
    pub auto_offset_confidence: f32,
    pub fired_cues: Vec<CueKind>,
    pub impact_edge: bool,
    pub snare_edge: bool,
    
    pub chase_beat: f32,
    pub beats_to_next_cue: Option<f32>,
    pub next_cue_name: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub drop_armed: bool,
    pub energy_trend: Option<f32>,
    pub phrase_beat: Option<f32>,
    offset_loaded: bool,
    inbox: Arc<Mutex<Option<String>>>,
    inflight: Arc<Mutex<bool>>,
    poll_timer: f32,
    hud_timer: f32,
    last_ok_at: f32,
    started_at: f32,
    last_sse_seq: u64,
    last_sse_at: f32,
    last_event_seq: i64,
    events_initialized: bool,
    pending_drop_now: bool,
    last_drop_edge_beat: f32,
    scheduler: CueScheduler,
    silence_source_stage: u8,
    
    silence_suppressed_stage: u8,
    silence_since_beat: f32,
    
    predicted_breath_until_beat: f32,
    predicted_breath_duration: f32,
    hand_target: Hand,
    last_instruments_at: f32,
    prev_snare: f32,
    prev_beat_total: f32,
    
    applied_auto_ms: f32,
    
    last_drop_for: f32,
    last_blackout_for: f32,
    last_silence_for: f32,
    analysis_beats_to_drop: Option<f32>,
    analysis_next_drop_beat: Option<f32>,
    
    frame_ms: [f32; 600],
    frame_ms_len: usize,
    frame_ms_pos: usize,
    
    perf_begin_ms: f64,
    perf_cpu_ms: f32,
    perf_entities: usize,
    perf_draws: usize,
    perf_transparent: usize,
}
impl Default for Music {
    fn default() -> Self {
        Self {
            connected: false,
            source: "conectando…".into(),
            signal_quality: String::new(),
            protocol_version: 1,
            playing: true,
            bpm: DEMO_BPM,
            beat_phase: 0.0,
            beat_total: 0.0,
            drop_edge: false,
            hud_extra: String::new(),
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            overall: 0.0,
            festival_energy: 0.0,
            musical_state: "IDLE".into(),
            drop: false,
            sync_offset_ms: 0.0,
            beats_to_drop: None,
            silence: false,
            silence_stage: 0,
            instruments: Instruments::default(),
            instruments_live: false,
            hand: Hand::default(),
            next_drop_target: None,
            beats_to_silence: None,
            silence_duration_beats: None,
            analysis_ready: false,
            diag_on: false,
            bridge_version: String::new(),
            state_reason: String::new(),
            drop_score: 0.0,
            drop_source: String::new(),
            drop_confidence: 0.0,
            analysis_reason: String::new(),
            analysis_path: String::new(),
            disabled_verbs: Vec::new(),
            audio_device: String::new(),
            audio_reason: String::new(),
            last_transition_text: String::new(),
            auto_offset_ms: None,
            auto_offset_confidence: 0.0,
            fired_cues: Vec::new(),
            impact_edge: false,
            snare_edge: false,
            chase_beat: 0.0,
            beats_to_next_cue: None,
            next_cue_name: None,
            track_title: None,
            track_artist: None,
            drop_armed: false,
            energy_trend: None,
            phrase_beat: None,
            offset_loaded: false,
            inbox: Arc::new(Mutex::new(None)),
            inflight: Arc::new(Mutex::new(false)),
            poll_timer: 0.0,
            hud_timer: 0.0,
            last_ok_at: -100.0,
            started_at: 0.0,
            last_sse_seq: 0,
            last_sse_at: -100.0,
            last_event_seq: i64::MIN,
            events_initialized: false,
            pending_drop_now: false,
            last_drop_edge_beat: -1000.0,
            scheduler: CueScheduler::default(),
            silence_source_stage: 0,
            silence_suppressed_stage: 0,
            silence_since_beat: -1000.0,
            predicted_breath_until_beat: -1000.0,
            predicted_breath_duration: 0.0,
            hand_target: Hand::default(),
            last_instruments_at: -100.0,
            prev_snare: 0.0,
            prev_beat_total: 0.0,
            applied_auto_ms: 0.0,
            last_drop_for: -1000.0,
            last_blackout_for: -1000.0,
            last_silence_for: -1000.0,
            analysis_beats_to_drop: None,
            analysis_next_drop_beat: None,
            frame_ms: [0.0; 600],
            frame_ms_len: 0,
            frame_ms_pos: 0,
            perf_begin_ms: 0.0,
            perf_cpu_ms: 0.0,
            perf_entities: 0,
            perf_draws: 0,
            perf_transparent: 0,
        }
    }
}
impl Music {
    pub fn beat_in_bar(&self) -> u32 {
        (self.beat_total.floor() as i64).rem_euclid(4) as u32
    }
    pub fn bar(&self) -> i64 {
        (self.beat_total / 4.0).floor() as i64
    }
    
    #[allow(dead_code)]
    pub fn silence_breath(&self) -> bool {
        self.silence_stage == 1
    }
    pub fn fired(&self, kind: CueKind) -> bool {
        self.fired_cues.contains(&kind)
    }
    
    pub fn drop_beats_remaining(&self) -> Option<f32> {
        match self.next_drop_target {
            Some(t) => Some(t - self.beat_total),
            None => self.beats_to_drop,
        }
    }
    
    pub fn auto_suggestion(&self) -> Option<f32> {
        let auto = self.auto_offset_ms?;
        let residual = auto - self.applied_auto_ms;
        if self.auto_offset_confidence >= 0.6 && residual.abs() >= 15.0 {
            Some(residual)
        } else {
            None
        }
    }
    pub fn pulse(&self) -> f32 {
        if self.playing {
            (-self.beat_phase * 5.5).exp()
        } else {
            0.0
        }
    }
}
#[derive(Deserialize, Default)]
struct MusicEvent {
    #[serde(default)]
    seq: Option<i64>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    beat: Option<f32>,
    #[serde(default)]
    timestamp: Option<f64>,
}
fn de_double<'de, D>(d: D) -> Result<Option<Option<f32>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<f32>::deserialize(d).map(Some)
}
#[derive(Deserialize, Default)]
struct InstrumentsIn {
    #[serde(default)]
    kick: Option<f32>,
    #[serde(default)]
    snare: Option<f32>,
    #[serde(default)]
    hat: Option<f32>,
    #[serde(default)]
    bass: Option<f32>,
    #[serde(default)]
    vocal: Option<f32>,
}
#[derive(Deserialize, Default)]
struct HandIn {
    #[serde(default, deserialize_with = "de_double")]
    filter: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_low: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_mid: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_high: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    crossfader: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    deck_volume: Option<Option<f32>>,
}
#[derive(Deserialize, Default)]
struct TransitionIn {
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    beat: Option<f32>,
    #[serde(default)]
    reason: Option<String>,
}
#[derive(Deserialize, Default)]
struct DiagnosticsIn {
    #[serde(default)]
    analysis_reason: Option<String>,
    #[serde(default)]
    analysis_path: Option<String>,
    #[serde(default)]
    disabled_verbs: Option<Vec<String>>,
    #[serde(default)]
    audio_device: Option<String>,
    #[serde(default)]
    audio_reason: Option<String>,
}
#[derive(Deserialize, Default)]
struct AnalysisIn {
    #[serde(default)]
    ready: Option<bool>,
    #[serde(default)]
    beats_to_drop: Option<f32>,
    #[serde(default)]
    beats_to_silence: Option<f32>,
    #[serde(default)]
    next_drop_beat: Option<f32>,
    #[serde(default)]
    next_silence_duration_beats: Option<f32>,
}
#[derive(Deserialize, Default)]
struct MusicUpdate {
    #[serde(default)]
    protocol_version: Option<i64>,
    #[serde(default)]
    timestamp: Option<f64>,
    #[serde(default)]
    beat_number: Option<f64>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    signal_quality: Option<String>,
    #[serde(default)]
    playing: Option<bool>,
    #[serde(default)]
    bpm: Option<f32>,
    #[serde(default)]
    beat_phase: Option<f32>,
    #[serde(default)]
    low_energy: Option<f32>,
    #[serde(default)]
    mid_energy: Option<f32>,
    #[serde(default)]
    high_energy: Option<f32>,
    #[serde(default)]
    overall_energy: Option<f32>,
    #[serde(default)]
    festival_energy: Option<f32>,
    #[serde(default)]
    musical_state: Option<String>,
    #[serde(default)]
    drop_detected: Option<bool>,
    #[serde(default)]
    track_title: Option<String>,
    #[serde(default)]
    track_artist: Option<String>,
    #[serde(default)]
    next_cue_name: Option<String>,
    #[serde(default)]
    beats_to_next_cue: Option<f32>,
    #[serde(default)]
    beats_to_drop: Option<f32>,
    #[serde(default)]
    drop_armed: Option<bool>,
    #[serde(default)]
    energy_trend: Option<f32>,
    #[serde(default)]
    phrase_beat: Option<f32>,
    #[serde(default)]
    events: Option<Vec<MusicEvent>>,
    #[serde(default)]
    event_seq: Option<i64>,
    #[serde(default)]
    silence: Option<bool>,
    #[serde(default)]
    silence_stage: Option<i64>,
    #[serde(default)]
    instruments: Option<InstrumentsIn>,
    #[serde(default, deserialize_with = "de_double")]
    filter: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_low: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_mid: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    eq_high: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    crossfader: Option<Option<f32>>,
    #[serde(default, deserialize_with = "de_double")]
    deck_volume: Option<Option<f32>>,
    #[serde(default)]
    hand: Option<HandIn>,
    #[serde(default, deserialize_with = "de_double")]
    auto_offset_ms: Option<Option<f32>>,
    #[serde(default)]
    auto_offset_confidence: Option<f32>,
    #[serde(default)]
    analysis: Option<AnalysisIn>,
    #[serde(default)]
    beats_to_silence: Option<f32>,
    #[serde(default)]
    bridge_version: Option<String>,
    #[serde(default)]
    state_reason: Option<String>,
    #[serde(default)]
    last_transition: Option<TransitionIn>,
    #[serde(default)]
    drop_score: Option<f32>,
    #[serde(default)]
    drop_source: Option<String>,
    #[serde(default)]
    drop_confidence: Option<f32>,
    #[serde(default)]
    next_drop_beat: Option<f32>,
    #[serde(default)]
    diagnostics: Option<DiagnosticsIn>,
}
pub struct MusicPlugin;
impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Music>()
            .add_systems(First, perf_begin)
            .add_systems(Update, (poll_bridge, update_music, push_hud).chain())
            .add_systems(Last, perf_end);
    }
}
fn poll_bridge(time: Res<Time>, mut music: ResMut<Music>) {
    music.poll_timer -= time.delta_secs();
    if music.poll_timer > 0.0 {
        return;
    }
    if time.elapsed_secs() - music.last_sse_at <= SSE_STALE_SECS {
        music.poll_timer = POLL_INTERVAL;
        return;
    }
    
    let bridge_recent = time.elapsed_secs() - music.last_ok_at <= DEMO_AFTER_SECS;
    music.poll_timer = if bridge_recent { POLL_INTERVAL } else { 1.0 };
    {
        let mut inflight = music.inflight.lock().unwrap();
        if *inflight {
            return;
        }
        *inflight = true;
    }
    let inbox = Arc::clone(&music.inbox);
    let inflight = Arc::clone(&music.inflight);
    let request = ehttp::Request::get(BRIDGE_URL);
    ehttp::fetch(request, move |result| {
        if let Ok(resp) = result {
            if resp.ok {
                if let Some(text) = resp.text() {
                    *inbox.lock().unwrap() = Some(text.to_owned());
                }
            }
        }
        *inflight.lock().unwrap() = false;
    });
}
pub(crate) fn update_music(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut music: ResMut<Music>,
) {
    if !music.offset_loaded {
        music.offset_loaded = true;
        music.sync_offset_ms = load_offset_ms().clamp(-300.0, 300.0);
    }
    let mut offset_changed = false;
    if keys.just_pressed(KeyCode::BracketRight) {
        music.sync_offset_ms = (music.sync_offset_ms + 10.0).min(300.0);
        offset_changed = true;
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        music.sync_offset_ms = (music.sync_offset_ms - 10.0).max(-300.0);
        offset_changed = true;
    }
    if keys.just_pressed(KeyCode::Digit0) {
        music.sync_offset_ms = 0.0;
        music.applied_auto_ms = 0.0;
        offset_changed = true;
    }
    if crate::qa_value("diag").is_some() {
        music.diag_on = true;
    }
    if keys.just_pressed(KeyCode::KeyD) {
        music.diag_on = !music.diag_on;
        music.hud_timer = 0.0;
    }
    
    if keys.just_pressed(KeyCode::KeyA) {
        if let Some(residual) = music.auto_suggestion() {
            music.sync_offset_ms = (music.sync_offset_ms + residual).clamp(-300.0, 300.0);
            if let Some(auto) = music.auto_offset_ms {
                music.applied_auto_ms = auto;
            }
            offset_changed = true;
        }
    }
    if offset_changed {
        save_offset_ms(music.sync_offset_ms);
    }
    let was_drop = music.drop;
    music.drop_edge = false;
    music.impact_edge = false;
    music.snare_edge = false;
    music.fired_cues.clear();
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    
    {
        let fast = (-dt * 6.0).exp();
        let slow = (-dt * 2.5).exp();
        let i = &mut music.instruments;
        i.kick *= fast;
        i.snare *= fast;
        i.hat *= fast;
        i.bass *= slow;
        i.vocal *= slow;
    }
    if music.started_at == 0.0 {
        music.started_at = now;
    }
    
    let mut candidates: Vec<(String, bool)> = Vec::new(); 
    if let Some(seq) = sse_seq() {
        if seq > music.last_sse_seq {
            music.last_sse_seq = seq;
            if let Some(text) = sse_json() {
                candidates.push((text, true));
            }
        }
    }
    if let Some(text) = music.inbox.lock().unwrap().take() {
        candidates.push((text, false));
    }
    for (text, from_sse) in candidates {
        if let Ok(upd) = serde_json::from_str::<MusicUpdate>(&text) {
            apply_update(&mut music, upd, now);
            if from_sse {
                
                music.last_sse_at = now;
            }
            break;
        }
    }
    let mut demo_mode = false;
    let qa_state = crate::qa_value("state");
    if qa_state.is_some() || now - music.last_ok_at > DEMO_AFTER_SECS {
        
        
        
        
        
        demo_mode = true;
        if music.connected {
            music.last_drop_edge_beat = -1000.0;
            music.pending_drop_now = false;
            music.scheduler = CueScheduler::default();
            music.silence = false;
            music.silence_stage = 0;
            music.silence_source_stage = 0;
            music.silence_suppressed_stage = 0;
            music.predicted_breath_until_beat = -1000.0;
        }
        music.connected = false;
        music.source = "demo interno".into();
        music.signal_quality = "demo".into();
        music.playing = true;
        music.bpm = DEMO_BPM;
        
        let beats = if let Some(qs) = &qa_state {
            crate::qa_value("beat").and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(match qs.as_str() {
                    "buildup" => 74.15,
                    "drop" => 82.15,
                    "breakdown" => 100.15,
                    "high" => 66.15,
                    "silence" => 109.15,
                    "breath" => 108.15,
                    _ => 66.15, 
                })
        } else {
            (now - music.started_at) * DEMO_BPM / 60.0
                - music.sync_offset_ms / 1000.0 * DEMO_BPM / 60.0
        };
        music.beat_phase = beats.rem_euclid(1.0);
        
        music.beat_total = beats;
        let cycle = (beats.floor() as i64).rem_euclid(64);
        let (base, state) = if let Some(qs) = &qa_state {
            match qs.as_str() {
                "buildup" => (0.72, "BUILDUP"),
                "drop" => (0.95, "DROP"),
                "breakdown" => (0.30, "BREAKDOWN"),
                "high" => (0.88, "HIGH_ENERGY"),
                
                "silence" => (0.05, "BREAKDOWN"),
                "breath" => (0.12, "BREAKDOWN"),
                _ => (0.62, "GROOVE"),
            }
        } else { match cycle {
            0..=7 => (0.35, "LOW_ENERGY"),
            8..=15 => (0.35 + 0.45 * (cycle - 8) as f32 / 8.0, "BUILDUP"),
            16..=31 => (0.95, "DROP"),
            32..=39 => (0.30, "BREAKDOWN"),
            40..=44 => (0.40 + 0.45 * (cycle - 40) as f32 / 8.0, "BUILDUP"),
            45..=47 => (0.05, "BREAKDOWN"), 
            _ => (0.95, "DROP"),
        } };
        let pulse = music.pulse();
        music.low = (base * (0.55 + 0.65 * pulse)).min(1.0);
        music.mid = base * 0.75;
        music.high = base * 0.55;
        music.overall = (0.55 * music.low + 0.30 * music.mid + 0.15 * music.high).min(1.0);
        music.festival_energy = music.overall * 100.0;
        music.musical_state = state.into();
        music.drop = state == "DROP";
        music.beats_to_drop = match cycle {
            0..=15 => Some(16.0 - beats.rem_euclid(64.0)),
            32..=47 => Some(48.0 - beats.rem_euclid(64.0)),
            _ => None,
        };
        music.drop_armed = state == "BUILDUP";
        let cycle_f = beats.rem_euclid(64.0);
        let demo_stage: u8 = match qa_state.as_deref() {
            Some("silence") => 2,
            Some("breath") => 1,
            Some(_) => 0,
            None if (45.0..46.5).contains(&cycle_f) => 1,
            None if (46.5..48.0).contains(&cycle_f) => 2,
            None => 0,
        };
        music.silence_source_stage = demo_stage;
        music.instruments =
            demo_instruments(&music, base, state, demo_stage > 0);
        music.instruments_live = false;
        if qa_state.as_deref() == Some("silence") {
            music.beats_to_drop = None; 
        }
        music.analysis_ready = true;
        music.beats_to_silence = if qa_state.is_none() && (40..=44).contains(&cycle) {
            Some(45.0 - beats.rem_euclid(64.0))
        } else {
            None
        };
        music.silence_duration_beats =
            music.beats_to_silence.map(|_| 3.0);
        music.analysis_beats_to_drop = music.beats_to_drop;
        music.analysis_next_drop_beat = music.beats_to_drop.map(|b| beats + b);
        music.hand_target = Hand::default();
        if qa_state.is_some() {
            let qf = |k: &str| crate::qa_value(k).and_then(|v| v.parse::<f32>().ok());
            if let Some(v) = qf("filter") { music.hand_target.filter = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("eq_low") { music.hand_target.eq_low = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("eq_mid") { music.hand_target.eq_mid = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("eq_high") { music.hand_target.eq_high = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("xf") { music.hand_target.crossfader = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("deck") { music.hand_target.deck_volume = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("vocal") { music.instruments.vocal = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("kick") { music.instruments.kick = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("snare") { music.instruments.snare = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("hat") { music.instruments.hat = v.clamp(0.0, 1.0); }
            if let Some(v) = qf("bass") { music.instruments.bass = v.clamp(0.0, 1.0); }
            music.auto_offset_ms = qf("auto");
            music.auto_offset_confidence = qf("conf").unwrap_or(0.0);
            music.hand = music.hand_target; 
        } else {
            music.auto_offset_ms = None;
            music.auto_offset_confidence = 0.0;
        }
        music.beats_to_next_cue = None;
        music.next_cue_name = None;
        music.track_title = None;
        music.track_artist = None;
        music.energy_trend = None;
        music.phrase_beat = Some(beats.rem_euclid(64.0));
    } else if music.playing && music.bpm > 20.0 {
        music.beat_phase = (music.beat_phase + dt * music.bpm / 60.0).fract();
    }
    
    
    if !demo_mode && music.playing && music.bpm > 20.0 {
        music.beat_total += dt * music.bpm / 60.0;
        let mut diff = music.beat_phase - music.beat_total.fract();
        if diff > 0.5 {
            diff -= 1.0;
        } else if diff < -0.5 {
            diff += 1.0;
        }
        music.beat_total += diff;
    }
    
    {
        let k = 1.0 - (-dt / 0.12).exp();
        let t = music.hand_target;
        let h = &mut music.hand;
        h.filter += (t.filter - h.filter) * k;
        h.eq_low += (t.eq_low - h.eq_low) * k;
        h.eq_mid += (t.eq_mid - h.eq_mid) * k;
        h.eq_high += (t.eq_high - h.eq_high) * k;
        h.crossfader += (t.crossfader - h.crossfader) * k;
        h.deck_volume += (t.deck_volume - h.deck_volume) * k;
    }
    
    music.instruments_live = !demo_mode && now - music.last_instruments_at <= 1.5;
    if !demo_mode && !music.instruments_live && music.connected {
        derive_instruments(&mut music, dt);
    }
    
    let bt = music.beat_total;
    if (bt - music.prev_beat_total).abs() > 4.0 {
        music.scheduler = CueScheduler::default();
        music.next_drop_target = None;
    }
    if music.playing {
        let next_bar = (bt / 4.0).floor() * 4.0 + 4.0;
        if next_bar - bt <= 2.5 {
            music.scheduler.schedule_boundary(CueKind::BarBoundary, next_bar);
        }
        let next_phrase = (bt / 16.0).floor() * 16.0 + 16.0;
        if next_phrase - bt <= 2.5 {
            music.scheduler.schedule_boundary(CueKind::PhraseBoundary, next_phrase);
        }
        
        let drop_target = if music.drop_confidence > 0.0
            && music.drop_confidence < 0.65
            && !music.scheduler.has_locked(CueKind::DropImpact)
        {
            None 
        } else if music.scheduler.has_locked(CueKind::DropImpact) {
            music.scheduler.peek(CueKind::DropImpact)
        } else if let Some(b) = music.beats_to_drop.filter(|b| b.is_finite()) {
            Some(bt + b)
        } else {
            music.analysis_next_drop_beat.filter(|t| *t > bt - 0.5 && *t < bt + 64.0)
        };
        match drop_target {
            Some(t) if t - bt <= 8.5 && t >= bt - 0.5 => {
                if t > bt + 0.25 || (t - music.last_drop_for).abs() >= 1.0 {
                    music.scheduler.schedule_provisional(CueKind::DropImpact, t, bt);
                }
                
                let bb = (t - 2.0).max(bt);
                let immediate = bb <= bt + 0.01;
                if (!immediate || (t - music.last_blackout_for).abs() >= 1.0)
                    && (music.scheduler.peek(CueKind::BlackoutStart).is_none()
                        || t - bt > CueScheduler::LOCK_WINDOW)
                {
                    music.scheduler.schedule_provisional(CueKind::BlackoutStart, bb, bt);
                }
            }
            Some(t) if t - bt > 8.5 => {
                
                music.scheduler.cancel_provisional(CueKind::DropImpact, bt + 0.25);
                music.scheduler.cancel_provisional(CueKind::BlackoutStart, bt + 0.25);
            }
            _ => {
                
                music.scheduler.cancel_provisional(CueKind::DropImpact, bt + 0.25);
                music.scheduler.cancel_provisional(CueKind::BlackoutStart, bt + 0.25);
            }
        }
        music.next_drop_target = music.scheduler.peek(CueKind::DropImpact).or(drop_target);
        
        
        
        let structural = music.silence_duration_beats
            .filter(|d| d.is_finite())
            .map(|d| {
                d >= 2.5
                    && (music.bpm <= 20.0 || d * 60.0 / music.bpm >= 1.35)
            })
            .unwrap_or(false);
        match music.beats_to_silence.filter(|b| b.is_finite()) {
            Some(b) if structural && b <= 8.5 && b >= -0.5 => {
                let st = bt + b.max(0.0);
                if st > bt + 0.25 || (st - music.last_silence_for).abs() >= 1.0 {
                    music.scheduler.schedule_provisional(
                        CueKind::SilenceBreath, st, bt);
                    music.predicted_breath_duration =
                        music.silence_duration_beats.unwrap_or(0.0);
                }
            }
            _ => music.scheduler
                .cancel_provisional(CueKind::SilenceBreath, bt + 0.25),
        }
    }
    music.scheduler.prune(bt);
    music.fired_cues = music.scheduler.poll(bt);
    if music.fired(CueKind::DropImpact) {
        music.last_drop_for = music.next_drop_target.unwrap_or(bt);
    }
    if music.fired(CueKind::BlackoutStart) {
        music.last_blackout_for = music.next_drop_target.unwrap_or(bt + 2.0);
    }
    if music.fired(CueKind::SilenceBreath) {
        music.last_silence_for = bt;
        music.predicted_breath_until_beat =
            bt + music.predicted_breath_duration.max(0.0);
    }
    
    
    
    let prev_stage = music.silence_stage;
    if music.silence_source_stage < music.silence_suppressed_stage {
        music.silence_suppressed_stage = 0;
    }
    let mut target_stage = if music.silence_suppressed_stage > 0
        && music.silence_source_stage >= music.silence_suppressed_stage
    {
        0
    } else {
        music.silence_source_stage
    };
    
    if bt < music.predicted_breath_until_beat
        && (music.instruments.kick >= 0.55 || music.overall >= 0.35)
        && music.silence_source_stage == 0
    {
        music.predicted_breath_until_beat = -1000.0;
    }
    if music.playing && bt < music.predicted_breath_until_beat {
        target_stage = target_stage.max(1);
    }
    if music.fired(CueKind::SilenceStart) {
        target_stage = 2;
    }
    if music.fired(CueKind::SilenceEnd) {
        target_stage = 0;
        music.predicted_breath_until_beat = -1000.0;
        if music.silence_source_stage > 0 {
            music.silence_suppressed_stage = music.silence_source_stage;
        }
    }
    
    let kick_back = match target_stage {
        2 => music.instruments.kick
            >= if music.silence_source_stage >= 2 { 0.80 } else { 0.65 },
        1 => music.instruments.kick >= 0.55,
        _ => false,
    };
    if kick_back {
        target_stage = 0;
        music.predicted_breath_until_beat = -1000.0;
        if music.silence_source_stage > 0 {
            music.silence_suppressed_stage = music.silence_source_stage;
        }
    }
    if !music.playing {
        target_stage = 0;
    }
    music.silence_stage = target_stage;
    music.silence = target_stage == 2;
    let silence_exited = prev_stage == 2 && target_stage < 2;
    if prev_stage < 2 && target_stage == 2 {
        music.silence_since_beat = bt;
        if !music.fired(CueKind::SilenceStart) {
            music.fired_cues.push(CueKind::SilenceStart);
        }
    }
    if silence_exited && !music.fired(CueKind::SilenceEnd) {
        music.fired_cues.push(CueKind::SilenceEnd);
    }
    if prev_stage == 0 && target_stage == 1
        && !music.fired(CueKind::SilenceBreath)
    {
        music.fired_cues.push(CueKind::SilenceBreath);
    }
    
    let delta_bt = bt - music.prev_beat_total;
    if silence_exited || delta_bt.abs() > 1.0 {
        music.chase_beat = bt;
    } else if !music.silence {
        music.chase_beat += delta_bt.clamp(-0.5, 0.5);
        if (music.chase_beat - bt).abs() > 1.0 {
            music.chase_beat = bt;
        }
    }
    music.prev_beat_total = bt;
    
    music.snare_edge = music.instruments.snare > 0.55 && music.prev_snare < 0.35 && !music.silence;
    music.prev_snare = music.instruments.snare;
    
    
    let mut event_edge = music.fired(CueKind::DropImpact);
    if music.pending_drop_now {
        music.pending_drop_now = false;
        event_edge = true;
    }
    let fallback_edge = music.drop && !was_drop;
    let since_last_edge = bt - music.last_drop_edge_beat;
    if (event_edge || fallback_edge)
        && music.playing
        && (since_last_edge >= DROP_EDGE_COOLDOWN_BEATS || since_last_edge < 0.0)
    {
        music.drop_edge = true;
        music.last_drop_edge_beat = bt;
    }
    music.impact_edge = music.drop_edge || silence_exited;
}
fn demo_instruments(music: &Music, base: f32, state: &str, silence: bool) -> Instruments {
    if silence {
        return Instruments::default();
    }
    let bt = music.beat_total;
    let snare_phase = (bt - 1.0).rem_euclid(2.0);
    let vocal_k = match state {
        "BREAKDOWN" => 0.85,
        "GROOVE" | "LOW_ENERGY" => 0.55,
        "BUILDUP" => 0.35,
        _ => 0.15,
    };
    Instruments {
        kick: (music.pulse() * (0.45 + 0.65 * base)).clamp(0.0, 1.0),
        snare: ((-snare_phase * 5.5).exp() * base).clamp(0.0, 1.0),
        hat: ((-(bt * 2.0).fract() * 6.0).exp() * base * 0.8).clamp(0.0, 1.0),
        bass: (base * (0.65 + 0.35 * music.pulse())).clamp(0.0, 1.0),
        vocal: (base * vocal_k).clamp(0.0, 1.0),
    }
}
fn derive_instruments(music: &mut Music, dt: f32) {
    let bt = music.beat_total;
    let pulse = music.pulse();
    let snare_phase = (bt - 1.0).rem_euclid(2.0);
    let slow = 1.0 - (-dt * 3.0).exp();
    let i = &mut music.instruments;
    i.kick = (pulse * (0.30 + 0.85 * music.low)).clamp(0.0, 1.0);
    i.snare = ((-snare_phase * 5.5).exp() * (0.25 + 0.85 * music.mid)).clamp(0.0, 1.0);
    i.hat = ((-(bt * 2.0).fract() * 6.0).exp() * (0.20 + 0.90 * music.high)).clamp(0.0, 1.0);
    i.bass += (music.low.clamp(0.0, 1.0) - i.bass) * slow;
    let vocal_target = (music.mid * 0.85).clamp(0.0, 1.0);
    i.vocal += (vocal_target - i.vocal) * slow;
    
}
fn apply_update(music: &mut Music, upd: MusicUpdate, now: f32) {
    let force_snap = !music.connected;
    music.connected = true;
    music.last_ok_at = now;
    if let Some(v) = upd.protocol_version {
        music.protocol_version = v;
    }
    let quality = non_empty(upd.signal_quality);
    let source = non_empty(upd.source);
    if let Some(q) = &quality {
        music.signal_quality = q.clone();
        if source.is_none() {
            music.source = source_from_quality(q).into();
        }
    }
    if let Some(s) = &source {
        music.source = s.clone();
        if quality.is_none() {
            music.signal_quality = quality_from_source(s).into();
        }
    }
    if let Some(p) = upd.playing {
        music.playing = p;
    }
    if let Some(bpm) = upd.bpm.filter(|b| *b > 20.0) {
        music.bpm = bpm;
    }
    if let Some(phase) = upd.beat_phase {
        
        let age_s = match upd.timestamp {
            Some(ts) if ts > 0.0 && music.playing => {
                ((epoch_now_s() - ts) as f32).clamp(0.0, 0.5)
            }
            _ => 0.0,
        };
        let projected =
            phase + (age_s - music.sync_offset_ms / 1000.0) * music.bpm / 60.0;
        
        let target = projected.rem_euclid(1.0);
        let mut diff = target - music.beat_phase;
        if diff > 0.5 {
            diff -= 1.0;
        } else if diff < -0.5 {
            diff += 1.0;
        }
        if diff.abs() > 0.22 || force_snap {
            music.beat_phase = target;
            
            if let Some(n) = upd.beat_number.filter(|n| *n != 0.0) {
                music.beat_total = n as f32 + target;
            }
        } else {
            music.beat_phase = (music.beat_phase + diff * 0.85).rem_euclid(1.0);
        }
    }
    let a = 0.85;
    let ar = 0.40;
    let sm = |cur: f32, v: f32| cur + (v - cur) * if v > cur { a } else { ar };
    if let Some(v) = upd.low_energy {
        music.low = sm(music.low, v);
    }
    if let Some(v) = upd.mid_energy {
        music.mid = sm(music.mid, v);
    }
    if let Some(v) = upd.high_energy {
        music.high = sm(music.high, v);
    }
    if let Some(v) = upd.overall_energy {
        music.overall = sm(music.overall, v);
    }
    if let Some(v) = upd.festival_energy {
        music.festival_energy = v;
    }
    let state_provided = upd.musical_state.is_some();
    if let Some(s) = non_empty(upd.musical_state) {
        music.musical_state = s;
    }
    if let Some(d) = upd.drop_detected {
        music.drop = d;
    } else if state_provided {
        music.drop = music.musical_state == "DROP";
    }
    music.beats_to_next_cue = upd.beats_to_next_cue.filter(|v| v.is_finite());
    music.next_cue_name = non_empty(upd.next_cue_name);
    music.track_title = non_empty(upd.track_title);
    music.track_artist = non_empty(upd.track_artist);
    music.energy_trend = upd.energy_trend.filter(|v| v.is_finite());
    music.phrase_beat = upd.phrase_beat.filter(|v| v.is_finite());
    
    match upd.analysis {
        Some(a) => {
            
            let ok = a.ready.unwrap_or(true);
            music.analysis_ready = ok;
            music.analysis_beats_to_drop = if ok { a.beats_to_drop.filter(|v| v.is_finite()) } else { None };
            music.analysis_next_drop_beat = if ok { a.next_drop_beat.filter(|v| v.is_finite()) } else { None };
            music.beats_to_silence = if ok { a.beats_to_silence.filter(|v| v.is_finite()) } else { None };
            music.silence_duration_beats = if ok {
                a.next_silence_duration_beats.filter(|v| v.is_finite())
            } else {
                None
            };
        }
        None => {
            music.analysis_ready = false;
            music.analysis_beats_to_drop = None;
            music.analysis_next_drop_beat = None;
            music.beats_to_silence = None;
            music.silence_duration_beats = None;
        }
    }
    if let Some(b) = upd.beats_to_silence.filter(|v| v.is_finite()) {
        music.beats_to_silence = Some(b);
    }
    if let Some(v) = non_empty(upd.bridge_version) {
        music.bridge_version = v;
    }
    if let Some(v) = non_empty(upd.state_reason) {
        music.state_reason = v;
    }
    if let Some(t) = upd.last_transition {
        music.last_transition_text = format!(
            "{} -> {} @beat {:.0}: {}",
            t.from.unwrap_or_default(),
            t.to.unwrap_or_default(),
            t.beat.unwrap_or(0.0),
            t.reason.unwrap_or_default()
        );
    }
    if let Some(v) = upd.drop_score.filter(|v| v.is_finite()) {
        music.drop_score = v;
    }
    music.drop_source = non_empty(upd.drop_source).unwrap_or_default();
    music.drop_confidence = upd.drop_confidence
        .filter(|v| v.is_finite()).unwrap_or(0.0);
    if let Some(d) = upd.diagnostics {
        if let Some(v) = non_empty(d.analysis_reason) {
            music.analysis_reason = v;
        }
        if let Some(v) = non_empty(d.analysis_path) {
            music.analysis_path = v;
        }
        if let Some(v) = d.disabled_verbs {
            music.disabled_verbs = v;
        }
        music.audio_device = non_empty(d.audio_device).unwrap_or_default();
        if let Some(v) = non_empty(d.audio_reason) {
            music.audio_reason = v;
        }
    }
    
    let abs_beats = upd.next_drop_beat.filter(|v| v.is_finite())
        .map(|t| t - music.beat_total)
        .filter(|b| *b > -0.5 && *b < 64.0);
    let cue_beats = abs_beats.or_else(
        || upd.beats_to_drop.filter(|v| v.is_finite()));
    let drop_from_analysis = cue_beats.is_none();
    music.beats_to_drop = cue_beats
        .or(music.analysis_beats_to_drop)
        .or_else(|| {
            music.analysis_next_drop_beat
                .map(|t| t - music.beat_total)
                .filter(|b| *b > -0.5 && *b < 64.0)
        });
    music.drop_armed = upd.drop_armed.unwrap_or(false)
        || (drop_from_analysis
            && music.beats_to_drop.map(|b| b > 0.0 && b <= 8.0).unwrap_or(false));
    
    match upd.silence_stage {
        Some(v) => music.silence_source_stage = v.clamp(0, 2) as u8,
        None => match upd.silence {
            Some(v) => music.silence_source_stage = if v { 2 } else { 0 },
            None if music.protocol_version < 3 => {
                music.silence_source_stage = 0
            }
            None => {}
        },
    }
    
    if let Some(inst) = upd.instruments {
        let i = &mut music.instruments;
        if let Some(v) = inst.kick.filter(|v| v.is_finite()) { i.kick = i.kick.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.snare.filter(|v| v.is_finite()) { i.snare = i.snare.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.hat.filter(|v| v.is_finite()) { i.hat = i.hat.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.bass.filter(|v| v.is_finite()) { i.bass = i.bass.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.vocal.filter(|v| v.is_finite()) { i.vocal = i.vocal.max(v.clamp(0.0, 1.0)); }
        music.last_instruments_at = now;
    }
    
    fn set_hand(slot: &mut f32, v: Option<Option<f32>>, neutral: f32) {
        match v {
            Some(Some(x)) if x.is_finite() => *slot = x.clamp(0.0, 1.0),
            Some(_) => *slot = neutral,
            None => {}
        }
    }
    {
        let t = &mut music.hand_target;
        set_hand(&mut t.filter, upd.filter, 0.5);
        set_hand(&mut t.eq_low, upd.eq_low, 0.5);
        set_hand(&mut t.eq_mid, upd.eq_mid, 0.5);
        set_hand(&mut t.eq_high, upd.eq_high, 0.5);
        set_hand(&mut t.crossfader, upd.crossfader, 0.5);
        set_hand(&mut t.deck_volume, upd.deck_volume, 1.0);
        if let Some(h) = upd.hand {
            set_hand(&mut t.filter, h.filter, 0.5);
            set_hand(&mut t.eq_low, h.eq_low, 0.5);
            set_hand(&mut t.eq_mid, h.eq_mid, 0.5);
            set_hand(&mut t.eq_high, h.eq_high, 0.5);
            set_hand(&mut t.crossfader, h.crossfader, 0.5);
            set_hand(&mut t.deck_volume, h.deck_volume, 1.0);
        }
    }
    
    match upd.auto_offset_ms {
        Some(Some(v)) if v.is_finite() => music.auto_offset_ms = Some(v),
        Some(_) => music.auto_offset_ms = None,
        None => {}
    }
    if let Some(c) = upd.auto_offset_confidence.filter(|v| v.is_finite()) {
        music.auto_offset_confidence = c.clamp(0.0, 1.0);
    }
    apply_events(music, upd.events, upd.event_seq);
}
fn apply_events(music: &mut Music, events: Option<Vec<MusicEvent>>, event_seq: Option<i64>) {
    let events = events.unwrap_or_default();
    let max_seq = events
        .iter()
        .filter_map(|e| e.seq)
        .chain(event_seq)
        .max();
    if !music.events_initialized {
        music.events_initialized = true;
        if let Some(m) = max_seq {
            music.last_event_seq = m;
        }
        return;
    }
    if let Some(es) = event_seq {
        if es < music.last_event_seq {
            music.last_event_seq = i64::MIN; 
        }
    }
    for ev in &events {
        let Some(seq) = ev.seq else { continue };
        if seq <= music.last_event_seq {
            continue; 
        }
        music.last_event_seq = music.last_event_seq.max(seq);
        let kind = match ev.kind.as_deref() {
            Some("drop_impact") | Some("drop") => CueKind::DropImpact,
            Some("silence_start") => CueKind::SilenceStart,
            Some("silence_end") => CueKind::SilenceEnd,
            
            _ => continue,
        };
        
        let age_s = ev
            .timestamp
            .filter(|ts| *ts > 0.0)
            .map(|ts| epoch_now_s() - ts);
        if age_s.is_some_and(|age| age > 2.0) {
            continue;
        }
        let fresh = age_s.is_some_and(|age| age <= 1.0);
        match ev.beat.filter(|b| b.is_finite()) {
            Some(beat) => {
                let delta = beat - music.beat_total;
                if (-0.5..=64.0).contains(&delta) {
                    
                    music.scheduler.schedule_locked(kind, beat);
                    if kind == CueKind::DropImpact && delta > 2.0 {
                        music.scheduler.schedule_locked(CueKind::BlackoutStart, beat - 2.0);
                    }
                } else if fresh {
                    
                    if kind == CueKind::DropImpact {
                        music.pending_drop_now = true;
                    } else {
                        music.scheduler.schedule_locked(kind, music.beat_total);
                    }
                }
            }
            None => {
                if fresh || age_s.is_none() {
                    if kind == CueKind::DropImpact {
                        music.pending_drop_now = true;
                    } else {
                        music.scheduler.schedule_locked(kind, music.beat_total);
                    }
                }
            }
        }
    }
    if let Some(m) = max_seq {
        music.last_event_seq = music.last_event_seq.max(m);
    }
}
fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}
fn quality_from_source(source: &str) -> &str {
    match source {
        "virtualdj+audio" => "vdj+audio",
        "virtualdj+spectrum" => "vdj+spectrum",
        "virtualdj" => "vdj",
        "audio" => "audio",
        _ => "demo",
    }
}
fn source_from_quality(quality: &str) -> &str {
    match quality {
        "vdj+audio" => "virtualdj+audio",
        "vdj+spectrum" => "virtualdj+spectrum",
        "vdj" => "virtualdj",
        "audio" => "audio",
        _ => "demo",
    }
}
fn fps_stats(music: &Music) -> (f32, f32, f32, f32) {
    let n = music.frame_ms_len;
    if n == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let frames = &music.frame_ms[..n];
    let avg_ms = frames.iter().sum::<f32>() / n as f32;
    let worst = frames.iter().copied().fold(0.0f32, f32::max);
    
    let k = ((n as f32 * 0.01).ceil() as usize).max(1);
    let mut slow_sum = 0.0f32;
    let mut slow_n = 0usize;
    let mut threshold = 100.0f32;
    while slow_n < k && threshold > 0.0 {
        for &ms in frames {
            if ms >= threshold && ms < threshold + 0.5 && slow_n < k {
                slow_sum += ms;
                slow_n += 1;
            }
        }
        threshold -= 0.5;
    }
    let low_ms = if slow_n > 0 { slow_sum / slow_n as f32 } else { avg_ms };
    (
        if avg_ms > 0.0 { 1000.0 / avg_ms } else { 0.0 },
        if low_ms > 0.0 { 1000.0 / low_ms } else { 0.0 },
        avg_ms,
        worst,
    )
}
fn perf_now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        #[wasm_bindgen::prelude::wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(js_namespace = performance, js_name = now)]
            fn now() -> f64;
        }
        now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }
}
fn perf_begin(mut music: ResMut<Music>) {
    music.perf_begin_ms = perf_now_ms();
}
fn perf_end(mut music: ResMut<Music>) {
    if music.perf_begin_ms > 0.0 {
        let ms = (perf_now_ms() - music.perf_begin_ms) as f32;
        if ms >= 0.0 && ms < 250.0 {
            music.perf_cpu_ms = if music.perf_cpu_ms <= 0.0 {
                ms
            } else {
                music.perf_cpu_ms * 0.92 + ms * 0.08
            };
        }
    }
}
fn push_hud(
    time: Res<Time>,
    mut music: ResMut<Music>,
    mut last_state: Local<String>,
    mut last_silence: Local<u8>,
    meshes_q: Query<(
        &ViewVisibility,
        &Mesh3d,
        Option<&MeshMaterial3d<StandardMaterial>>,
    )>,
    materials: Res<Assets<StandardMaterial>>,
) {
    
    let dt_ms = time.delta_secs() * 1000.0;
    if dt_ms > 0.0 && dt_ms < 250.0 {
        let pos = music.frame_ms_pos;
        music.frame_ms[pos] = dt_ms;
        music.frame_ms_pos = (pos + 1) % music.frame_ms.len();
        music.frame_ms_len = (music.frame_ms_len + 1).min(music.frame_ms.len());
    }
    music.hud_timer -= time.delta_secs();
    
    
    let state_changed = *last_state != music.musical_state
        || *last_silence != music.silence_stage;
    if music.hud_timer > 0.0 && !state_changed {
        return;
    }
    *last_state = music.musical_state.clone();
    *last_silence = music.silence_stage;
    music.hud_timer = 0.05;
    if music.diag_on {
        
        let mut entities = 0usize;
        let mut transparent = 0usize;
        let mut opaque_pairs: Vec<(AssetId<Mesh>, Option<AssetId<StandardMaterial>>)> =
            Vec::new();
        for (vis, mesh, mat) in &meshes_q {
            if !vis.get() {
                continue;
            }
            entities += 1;
            let alpha = mat
                .and_then(|m| materials.get(&m.0))
                .map(|m| m.alpha_mode);
            match alpha {
                Some(AlphaMode::Add) | Some(AlphaMode::Blend) => transparent += 1,
                _ => {
                    let key = (mesh.0.id(), mat.map(|m| m.0.id()));
                    if !opaque_pairs.contains(&key) {
                        opaque_pairs.push(key);
                    }
                }
            }
        }
        music.perf_entities = entities;
        music.perf_transparent = transparent;
        music.perf_draws = transparent + opaque_pairs.len();
    }
    let json = serde_json::json!({
        "bpm": music.bpm.round(),
        "state": music.musical_state,
        "energy": music.festival_energy.round(),
        "source": music.source,
        "quality": music.signal_quality,
        "playing": music.playing,
        "drop": music.drop,
        "extra": music.hud_extra,
        "offset": music.sync_offset_ms.round(),
        "countdown": music.beats_to_drop,
        "beats_to_drop": music.beats_to_drop,
        "next_cue": music.next_cue_name,
        "cue_beats": music.beats_to_next_cue,
        "title": music.track_title,
        "artist": music.track_artist,
        "silence": music.silence,
        "silence_stage": music.silence_stage,
        "auto_offset": music.auto_suggestion().map(|v| v.round()),
        "diag_on": music.diag_on,
        "diag": if music.diag_on {
            let (fps, fps_low, avg_ms, worst_ms) = fps_stats(&music);
            format!(
                "DIAGNÓSTICO (D fecha)\nFPS {:.0} · 1% low {:.0} · frame {:.1} ms · pior {:.0} ms (últimos ~10 s)\nentidades {} · draws ~{} (transparentes {}) · CPU update {:.1} ms\nBridge {} · {} · {}\nestado {} — {}\núltima: {}\nenergia {:.0} low {:.2} mid {:.2} high {:.2} trend {}\ndrop: fonte {} conf {:.2} score {:.2} em {:?} beats\ncaminho: {} · análise {}: {}\náudio: {} ({})\nverbos desligados: {}\noffset {} ms · auto {:?} conf {:.2}",
                fps, fps_low, avg_ms, worst_ms,
                music.perf_entities, music.perf_draws,
                music.perf_transparent, music.perf_cpu_ms,
                if music.bridge_version.is_empty() { "?" } else { &music.bridge_version },
                music.source, music.signal_quality,
                music.musical_state, music.state_reason,
                music.last_transition_text,
                music.festival_energy, music.low, music.mid, music.high,
                music.energy_trend.map(|v| format!("{:.2}", v)).unwrap_or_else(|| "-".into()),
                if music.drop_source.is_empty() { "-" } else { &music.drop_source },
                music.drop_confidence, music.drop_score,
                music.beats_to_drop.map(|v| (v * 10.0).round() / 10.0),
                if music.analysis_path.is_empty() { "-" } else { &music.analysis_path },
                if music.analysis_ready { "pronta" } else { "não" },
                music.analysis_reason,
                if music.audio_device.is_empty() { "-" } else { &music.audio_device },
                music.audio_reason,
                if music.disabled_verbs.is_empty() { "nenhum".into() } else { music.disabled_verbs.join(", ") },
                music.sync_offset_ms.round(), music.auto_offset_ms,
                music.auto_offset_confidence)
        } else { String::new() },
    })
    .to_string();
    send_hud(&json);
}
#[cfg(target_arch = "wasm32")]
fn send_hud(json: &str) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalHud)]
        fn festival_hud(json: &str);
    }
    festival_hud(json);
}
#[cfg(not(target_arch = "wasm32"))]
fn send_hud(_json: &str) {}
#[cfg(target_arch = "wasm32")]
fn sse_seq() -> Option<u64> {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalMusicSeq, getter)]
        static SEQ: f64;
    }
    let v = *SEQ;
    if v.is_finite() && v > 0.0 {
        Some(v as u64)
    } else {
        None
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn sse_seq() -> Option<u64> {
    None
}
#[cfg(target_arch = "wasm32")]
fn sse_json() -> Option<String> {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalMusicJson, getter)]
        static JSON: wasm_bindgen::JsValue;
    }
    JSON.as_string()
}
#[cfg(not(target_arch = "wasm32"))]
fn sse_json() -> Option<String> {
    None
}
#[cfg(target_arch = "wasm32")]
fn epoch_now_s() -> f64 {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = Date, js_name = now)]
        fn date_now_ms() -> f64;
    }
    date_now_ms() / 1000.0
}
#[cfg(not(target_arch = "wasm32"))]
fn epoch_now_s() -> f64 {
    0.0
}
#[cfg(target_arch = "wasm32")]
fn load_offset_ms() -> f32 {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalOffsetGet)]
        fn get() -> f64;
    }
    get() as f32
}
#[cfg(not(target_arch = "wasm32"))]
fn load_offset_ms() -> f32 {
    0.0
}
#[cfg(target_arch = "wasm32")]
fn save_offset_ms(v: f32) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = window, js_name = __festivalOffsetSet)]
        fn set(v: f64);
    }
    set(v as f64);
}
#[cfg(not(target_arch = "wasm32"))]
fn save_offset_ms(_v: f32) {}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scheduler_trava_na_janela_do_blackout() {
        let mut sch = CueScheduler::default();
        sch.schedule_provisional(CueKind::DropImpact, 10.0, 4.0);
        sch.schedule_provisional(CueKind::DropImpact, 10.4, 5.0);
        assert_eq!(sch.peek(CueKind::DropImpact), Some(10.4));
        sch.schedule_provisional(CueKind::DropImpact, 10.1, 8.6);
        assert_eq!(sch.peek(CueKind::DropImpact), Some(10.4));
        assert!(sch.poll(10.39).is_empty());
        assert_eq!(sch.poll(10.41), vec![CueKind::DropImpact]);
        assert!(sch.poll(10.5).is_empty());
    }
    #[test]
    fn scheduler_locked_vence_provisorio_e_cancelamento() {
        let mut sch = CueScheduler::default();
        sch.schedule_provisional(CueKind::DropImpact, 10.0, 4.0);
        sch.schedule_locked(CueKind::DropImpact, 12.0);
        sch.schedule_provisional(CueKind::DropImpact, 9.0, 5.0);
        sch.cancel_provisional(CueKind::DropImpact, 5.0);
        assert_eq!(sch.peek(CueKind::DropImpact), Some(12.0));
        assert!(sch.poll(13.0).is_empty());
    }
    #[test]
    fn hand_neutra_e_gradiente() {
        let h = Hand::default();
        assert_eq!(h.gradient(-1.0), 0.0);
        assert_eq!(h.gradient(1.0), 0.0);
        assert_eq!(h.tint([0.1, 0.3, 1.0], 1.0), [0.1, 0.3, 1.0]);
        assert!((h.eq_low_k() - 1.0).abs() < 0.01);
        let right = Hand { crossfader: 1.0, ..Hand::default() };
        assert!(right.gradient(1.0) > 0.8);
        assert_eq!(right.gradient(-1.0), 0.0);
        let lp = Hand { filter: 0.0, ..Hand::default() };
        let c = lp.tint([0.0, 0.4, 1.0], 1.0);
        assert!(c[0] > c[2], "lowpass avermelha: {c:?}");
    }
    #[test]
    fn parse_v3_null_safe() {
        let upd: MusicUpdate = serde_json::from_str(
            r#"{"protocol_version":3,"silence":false,"silence_stage":1,
                "instruments":{"kick":0.9,"vocal":null},
                "filter":null,"eq_low":0.1,
                "auto_offset_ms":42.0,"auto_offset_confidence":0.8,
                "analysis":{"ready":true,"beats_to_silence":4.0,
                            "next_drop_beat":128.0,"beats_to_drop":null,
                            "next_silence_duration_beats":4.0},
                "events":[{"seq":7,"type":"silence_breath","beat":64.0}]}"#,
        )
        .unwrap();
        assert_eq!(upd.silence, Some(false));
        assert_eq!(upd.silence_stage, Some(1));
        assert_eq!(upd.filter, Some(None)); 
        assert_eq!(upd.eq_mid, None); 
        assert_eq!(upd.instruments.unwrap().kick, Some(0.9));
        let a = upd.analysis.unwrap();
        assert_eq!(a.beats_to_silence, Some(4.0));
        assert_eq!(a.next_silence_duration_beats, Some(4.0));
        assert_eq!(a.next_drop_beat, Some(128.0));
        let old: MusicUpdate =
            serde_json::from_str(r#"{"bpm":126.0,"beat_phase":0.5}"#).unwrap();
        assert_eq!(old.silence, None);
        assert_eq!(old.silence_stage, None);
    }
    #[test]
    fn auto_suggestion_residuo() {
        let mut m = Music::default();
        m.auto_offset_ms = Some(42.0);
        m.auto_offset_confidence = 0.8;
        assert_eq!(m.auto_suggestion(), Some(42.0));
        m.applied_auto_ms = 42.0;
        assert_eq!(m.auto_suggestion(), None);
        m.auto_offset_confidence = 0.5;
        m.applied_auto_ms = 0.0;
        assert_eq!(m.auto_suggestion(), None);
    }
}
