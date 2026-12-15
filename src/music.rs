//! Music Engine (cliente) — marco FIRST BEAT, protocolo v2 na Fase 6.
//!
//! Canal principal: push SSE do Festival Bridge
//! (`GET http://127.0.0.1:5001/events`, ~30 Hz). O JS da página
//! (index.html) mantém o EventSource e guarda o último JSON em
//! `window.__festivalMusicJson` + contador `window.__festivalMusicSeq`;
//! aqui só lemos via wasm_bindgen a cada frame e processamos quando o
//! contador muda (sem web-sys, sem crate nova).
//!
//! Fallback: polling ehttp em `/music` a ~25 Hz, mas SÓ quando o SSE
//! está sem dados há mais de 1 s (Bridge antigo sem /events, SSE caído).
//! Sem Bridge nenhum por mais de ~2,5 s, entra o demo interno
//! (126 BPM sintético), sempre rotulado no HUD.
//!
//! O Bridge projeta a fase até o instante de publicação e carimba
//! `timestamp`; aqui projetamos de novo pela idade do dado (mesmo
//! relógio do PC) até o frame atual, com ressincronização firme.
//! Calibração fina manual: teclas [ ] ajustam o atraso das luzes em
//! passos de 10 ms (0 zera), persistido em localStorage — cada
//! PC/saída de áudio tem sua latência. Sincronia e calibração são as
//! mesmas da Fase 5; o v2 é aditivo e tolerante (campo novo/null não
//! quebra, campo ausente mantém o valor atual).
//!
//! drop_edge: dispara pelo evento `drop_impact` novo (seq não visto),
//! alinhado ao grid — evento adiantado espera o beat dele, evento
//! atrasado com o beat passado há <0,5 beat dispara já. Fallback:
//! borda de subida de drop_detected/estado DROP, com cooldown de
//! 4 beats para evento+fallback não dispararem duas vezes.

use bevy::prelude::*;
use serde::Deserialize;
use std::sync::{Arc, Mutex};

pub const BRIDGE_URL: &str = "http://127.0.0.1:5001/music";
const POLL_INTERVAL: f32 = 0.04; // ~25 Hz (fallback)
const SSE_STALE_SECS: f32 = 1.0; // sem SSE há mais que isso -> polling
const DEMO_AFTER_SECS: f32 = 2.5;
const DEMO_BPM: f32 = 126.0;
/// Cooldown entre drop_edges (beats): evento e fallback do mesmo drop
/// chegam a <1 beat um do outro; drops reais são frases apartadas.
const DROP_EDGE_COOLDOWN_BEATS: f32 = 4.0;

/// Retrato musical consumido pelos sistemas visuais.
#[derive(Resource, Clone)]
pub struct Music {
    /// Bridge respondeu recentemente (SSE ou polling)?
    pub connected: bool,
    /// "virtualdj" | "virtualdj+audio" | "audio" | "demo" | "demo interno"
    pub source: String,
    /// v2: "vdj+audio" | "vdj+spectrum" | "vdj" | "audio" | "demo"
    /// (derivado de `source` quando o Bridge é v1).
    pub signal_quality: String,
    /// v2: versão do protocolo do último payload (1 se ausente).
    pub protocol_version: i64,
    pub playing: bool,
    pub bpm: f32,
    /// Fase do beat interpolada: 0.0 = no beat, avança até 1.0.
    pub beat_phase: f32,
    /// Beats acumulados (parte fracionária = beat_phase). É o relógio
    /// do grid musical: compasso = beat_total/4, frase = 4/8 compassos.
    /// O Light Engine agenda cues nele, nunca em tempo de parede.
    pub beat_total: f32,
    /// true só no frame em que o drop começa (borda de subida).
    pub drop_edge: bool,
    /// Linha extra do HUD (preset/câmera), escrita pelo Light Engine.
    pub hud_extra: String,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub overall: f32,
    /// Energy Engine 0..100.
    pub festival_energy: f32,
    /// IDLE | BREAKDOWN | LOW_ENERGY | GROOVE | BUILDUP | DROP | HIGH_ENERGY
    pub musical_state: String,
    pub drop: bool,
    /// Atraso manual das luzes em ms (teclas [ ] , 0 zera).
    pub sync_offset_ms: f32,
    // --- v2 (None quando o Bridge não sabe / não manda) ---
    /// Beats até o próximo drop conhecido (contagem do HUD).
    pub beats_to_drop: Option<f32>,
    pub beats_to_next_cue: Option<f32>,
    pub next_cue_name: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    /// Drop armado (cue de drop à frente, ainda não impactou).
    pub drop_armed: bool,
    pub energy_trend: Option<f32>,
    pub phrase_beat: Option<f32>,
    // --- internos ---
    offset_loaded: bool,
    inbox: Arc<Mutex<Option<String>>>,
    inflight: Arc<Mutex<bool>>,
    poll_timer: f32,
    hud_timer: f32,
    last_ok_at: f32,
    started_at: f32,
    /// Último __festivalMusicSeq processado e quando um SSE válido chegou.
    last_sse_seq: u64,
    last_sse_at: f32,
    /// Maior seq de evento já visto (dedup do drop_impact).
    last_event_seq: i64,
    events_initialized: bool,
    /// Impacto de drop agendado no grid (beat absoluto) / imediato.
    pending_drop_beat: Option<f32>,
    pending_drop_now: bool,
    last_drop_edge_beat: f32,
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
            pending_drop_beat: None,
            pending_drop_now: false,
            last_drop_edge_beat: -1000.0,
        }
    }
}

impl Music {
    /// Beat dentro do compasso 4/4: 0 = downbeat.
    pub fn beat_in_bar(&self) -> u32 {
        (self.beat_total.floor() as i64).rem_euclid(4) as u32
    }
    /// Compasso atual (contagem contínua).
    pub fn bar(&self) -> i64 {
        (self.beat_total / 4.0).floor() as i64
    }
    /// Pulso visual do beat: 1.0 no instante do beat, decai até 0.
    pub fn pulse(&self) -> f32 {
        if self.playing {
            // ataque instantaneo no beat, decaimento rapido (cue de luz)
            (-self.beat_phase * 5.5).exp()
        } else {
            0.0
        }
    }
}

/// Evento do protocolo v2 (só drop_impact interessa ao cliente hoje).
#[derive(Deserialize, Default)]
struct MusicEvent {
    #[serde(default)]
    seq: Option<i64>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    /// Beat absoluto do impacto, no mesmo grid de beat_number.
    #[serde(default)]
    beat: Option<f32>,
    #[serde(default)]
    timestamp: Option<f64>,
}

/// JSON do protocolo music_update v1/v2. Tudo Option/default: campo
/// ausente ou null não quebra nem apaga o estado atual (exceto os
/// campos v2 de HUD, onde null significa "não sabe mais" e limpa).
/// Campos v2 não consumidos (position_s, crossfader, eq_*, filter…)
/// são ignorados pelo serde — aditivo dos dois lados.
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
}

pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Music>()
            .add_systems(Update, (poll_bridge, update_music, push_hud).chain());
    }
}

/// Fallback de polling: só busca /music quando o SSE está sem dados
/// há mais de 1 s (Bridge v1 sem /events ou SSE caído).
fn poll_bridge(time: Res<Time>, mut music: ResMut<Music>) {
    music.poll_timer -= time.delta_secs();
    if music.poll_timer > 0.0 {
        return;
    }
    if time.elapsed_secs() - music.last_sse_at <= SSE_STALE_SECS {
        // SSE vivo: nada de polling, só re-checa no ritmo do poll.
        music.poll_timer = POLL_INTERVAL;
        return;
    }
    // Sem Bridge, espaça as tentativas (evita spam de erro no console);
    // com Bridge, polling rápido para fase precisa.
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

/// Consome SSE/polling, interpola a fase e mantém o demo interno.
pub(crate) fn update_music(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut music: ResMut<Music>,
) {
    // calibracao fina de sincronia: [ ] +-10 ms, 0 zera (persistido)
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
        offset_changed = true;
    }
    if offset_changed {
        save_offset_ms(music.sync_offset_ms);
    }
    let was_drop = music.drop;
    music.drop_edge = false;
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if music.started_at == 0.0 {
        music.started_at = now;
    }

    // Payload novo? SSE primeiro; o inbox do polling é sempre drenado
    // (resposta velha em voo não pode sobrescrever um SSE mais novo).
    let mut candidates: Vec<(String, bool)> = Vec::new(); // (json, veio_do_sse)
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
                // Só conta como SSE vivo se o JSON prestou; senão o
                // fallback de polling entra depois de 1 s.
                music.last_sse_at = now;
            }
            break;
        }
    }

    let mut demo_mode = false;
    let qa_state = crate::qa_value("state");
    if qa_state.is_some() || now - music.last_ok_at > DEMO_AFTER_SECS {
        // ---- demo interno (sem Bridge) ----
        // Ciclo de 64 beats: BUILDUP de 2 compassos -> DROP de
        // 4 compassos no downbeat (beats 16 e 48 do ciclo).
        demo_mode = true;
        if music.connected {
            // transição Bridge -> demo: grid e cooldown recomeçam
            music.last_drop_edge_beat = -1000.0;
            music.pending_drop_beat = None;
            music.pending_drop_now = false;
        }
        music.connected = false;
        music.source = "demo interno".into();
        music.signal_quality = "demo".into();
        music.playing = true;
        music.bpm = DEMO_BPM;
        // QA: beat congelado representativo do estado pedido, p/
        // screenshots comparáveis entre iterações (sem Bridge).
        let beats = if let Some(qs) = &qa_state {
            crate::qa_value("beat").and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(match qs.as_str() {
                    "buildup" => 74.15,
                    "drop" => 82.15,
                    "breakdown" => 100.15,
                    "high" => 66.15,
                    _ => 66.15, // groove
                })
        } else {
            (now - music.started_at) * DEMO_BPM / 60.0
                - music.sync_offset_ms / 1000.0 * DEMO_BPM / 60.0
        };
        music.beat_phase = beats.rem_euclid(1.0);
        // beat_total colado no relógio do demo: o drop cai no downbeat
        // do grid (beat_in_bar == 0), não num compasso deslocado.
        music.beat_total = beats;
        let cycle = (beats.floor() as i64).rem_euclid(64);
        let (base, state) = if let Some(qs) = &qa_state {
            match qs.as_str() {
                "buildup" => (0.72, "BUILDUP"),
                "drop" => (0.95, "DROP"),
                "breakdown" => (0.30, "BREAKDOWN"),
                "high" => (0.88, "HIGH_ENERGY"),
                _ => (0.62, "GROOVE"),
            }
        } else { match cycle {
            0..=7 => (0.35, "LOW_ENERGY"),
            8..=15 => (0.35 + 0.45 * (cycle - 8) as f32 / 8.0, "BUILDUP"),
            16..=31 => (0.95, "DROP"),
            32..=39 => (0.30, "BREAKDOWN"),
            40..=47 => (0.40 + 0.45 * (cycle - 40) as f32 / 8.0, "BUILDUP"),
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
        // contagem coerente p/ HUD; durante o DROP não há contagem
        music.beats_to_drop = match cycle {
            0..=15 => Some(16.0 - beats.rem_euclid(64.0)),
            32..=47 => Some(48.0 - beats.rem_euclid(64.0)),
            _ => None,
        };
        music.drop_armed = state == "BUILDUP";
        music.beats_to_next_cue = None;
        music.next_cue_name = None;
        music.track_title = None;
        music.track_artist = None;
        music.energy_trend = None;
        music.phrase_beat = Some(beats.rem_euclid(64.0));
    } else if music.playing && music.bpm > 20.0 {
        // ---- interpolação local da fase entre payloads ----
        music.beat_phase = (music.beat_phase + dt * music.bpm / 60.0).fract();
    }

    // ---- relógio do grid: beat_total avança com o BPM e a parte
    // fracionária é colada na fase ressincronizada (snap do Bridge
    // corrige o grid sem pular compassos). No demo o beat_total já
    // veio do relógio sintético, sem avanço duplicado. ----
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

    // ---- drop_edge: evento drop_impact alinhado ao grid, com
    // fallback na borda de drop_detected/estado DROP ----
    let mut event_edge = false;
    if music.pending_drop_now {
        music.pending_drop_now = false;
        event_edge = true;
    }
    if let Some(target) = music.pending_drop_beat {
        let delta = target - music.beat_total;
        if delta <= 0.0 {
            // chegou o beat; se passou há <0,5 beat dispara já,
            // mais que isso é impacto velho e não re-dispara
            event_edge = event_edge || delta >= -0.5;
            music.pending_drop_beat = None;
        } else if delta > 64.0 {
            music.pending_drop_beat = None; // beat implausível: descarta
        }
        // delta em (0, 64]: espera o grid chegar no impacto
    }
    let fallback_edge = music.drop && !was_drop;
    let since_last_edge = music.beat_total - music.last_drop_edge_beat;
    if (event_edge || fallback_edge)
        && music.playing
        && (since_last_edge >= DROP_EDGE_COOLDOWN_BEATS || since_last_edge < 0.0)
    {
        music.drop_edge = true;
        music.last_drop_edge_beat = music.beat_total;
    }
}

/// Aplica um payload v1/v2 ao estado (projeção de fase e calibração
/// idênticas às da Fase 5).
fn apply_update(music: &mut Music, upd: MusicUpdate, now: f32) {
    // voltando do demo/primeira conexão: snap firme no grid da música
    let force_snap = !music.connected;
    music.connected = true;
    music.last_ok_at = now;
    if let Some(v) = upd.protocol_version {
        music.protocol_version = v;
    }
    // fonte/qualidade: um deriva do outro quando só um vem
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
        // PROJECAO: a fase do JSON vale para upd.timestamp (relogio
        // do mesmo PC); projeta pela idade do dado ate agora e
        // aplica o atraso manual de calibracao.
        let age_s = match upd.timestamp {
            Some(ts) if ts > 0.0 && music.playing => {
                ((epoch_now_s() - ts) as f32).clamp(0.0, 0.5)
            }
            _ => 0.0,
        };
        let projected =
            phase + (age_s - music.sync_offset_ms / 1000.0) * music.bpm / 60.0;
        // ressincroniza firme: snap se o erro for grande (troca de
        // deck/musica), senao ganho alto sem deriva acumulada.
        let target = projected.rem_euclid(1.0);
        let mut diff = target - music.beat_phase;
        if diff > 0.5 {
            diff -= 1.0;
        } else if diff < -0.5 {
            diff += 1.0;
        }
        if diff.abs() > 0.22 || force_snap {
            music.beat_phase = target;
            // seek/troca de musica: realinha tambem a parte inteira
            // do grid para o downbeat nao ficar deslocado
            if let Some(n) = upd.beat_number.filter(|n| *n != 0.0) {
                music.beat_total = n as f32 + target;
            }
        } else {
            music.beat_phase = (music.beat_phase + diff * 0.85).rem_euclid(1.0);
        }
    }
    // energias: ataque rapido, release suave (8.2: pico no beat)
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
        // sem drop_detected, o estado DROP sozinho sustenta o drop
        music.drop = music.musical_state == "DROP";
    }
    // v2 de HUD: null/ausente limpa (Bridge não sabe mais / faixa trocou)
    music.beats_to_drop = upd.beats_to_drop.filter(|v| v.is_finite());
    music.beats_to_next_cue = upd.beats_to_next_cue.filter(|v| v.is_finite());
    music.next_cue_name = non_empty(upd.next_cue_name);
    music.track_title = non_empty(upd.track_title);
    music.track_artist = non_empty(upd.track_artist);
    music.drop_armed = upd.drop_armed.unwrap_or(false);
    music.energy_trend = upd.energy_trend.filter(|v| v.is_finite());
    music.phrase_beat = upd.phrase_beat.filter(|v| v.is_finite());

    apply_events(music, upd.events, upd.event_seq);
}

/// Eventos v2: só drop_impact novo agenda o drop_edge. O primeiro
/// payload só marca a linha de base (histórico não dispara), e um
/// event_seq que regrediu indica Bridge reiniciado (seq recomeçou).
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
            music.last_event_seq = i64::MIN; // Bridge reiniciou
        }
    }
    for ev in &events {
        let Some(seq) = ev.seq else { continue };
        if seq <= music.last_event_seq {
            continue; // já visto (ring buffer repetido a cada payload)
        }
        music.last_event_seq = music.last_event_seq.max(seq);
        if !matches!(ev.kind.as_deref(), Some("drop_impact") | Some("drop")) {
            continue;
        }
        // impacto velho reenviado (reconexão) não dispara; timestamp
        // no futuro = evento adiantado, o beat manda no agendamento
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
                    // agenda no grid (adiantado espera, atrasado <0,5
                    // beat dispara no fim deste frame)
                    let earlier = music.pending_drop_beat.map_or(beat, |p| p.min(beat));
                    music.pending_drop_beat = Some(earlier);
                } else if fresh {
                    // beat fora do grid conhecido mas evento acabou de
                    // acontecer: dispara já em vez de perder o drop
                    music.pending_drop_now = true;
                }
                // senão: impacto passado sem timestamp fresco = velho
            }
            None => {
                if fresh || age_s.is_none() {
                    music.pending_drop_now = true;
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

/// HUD em HTML (overlay da página), alimentado pelo estado do jogo —
/// fonte única da verdade, sem custo de UI dentro da engine nesta fase.
fn push_hud(time: Res<Time>, mut music: ResMut<Music>, mut last_state: Local<String>) {
    music.hud_timer -= time.delta_secs();
    // SINCRONIA (8.2): rotulo de estado (GROOVE/DROP/...) vai no
    // MESMO frame em que o motor declara; o timer de 0,25 s
    // atrasava o texto ate 250 ms vs. telão/LEDs. Base 20 Hz.
    let state_changed = *last_state != music.musical_state;
    if music.hud_timer > 0.0 && !state_changed {
        return;
    }
    *last_state = music.musical_state.clone();
    music.hud_timer = 0.05;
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
        // contagem p/ "drop em N beats" (null = sem previsão)
        "countdown": music.beats_to_drop,
        "beats_to_drop": music.beats_to_drop,
        "next_cue": music.next_cue_name,
        "cue_beats": music.beats_to_next_cue,
        "title": music.track_title,
        "artist": music.track_artist,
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

// ---------- SSE via JS (EventSource mora no index.html) ----------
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

// ---------- relogio do PC + persistencia do offset ----------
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
