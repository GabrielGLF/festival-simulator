//! Music Engine (cliente) — marco FIRST BEAT.
//!
//! Busca o retrato musical do Festival Bridge
//! (`GET http://127.0.0.1:5001/music`, protocolo music_update v1 —
//! ver docs/ARQUITETURA.md) a ~12 Hz e interpola a fase do beat
//! localmente entre respostas, para o pulso visual ser suave e
//! sincronizado mesmo com polling.
//!
//! Sem Bridge acessível por mais de ~2,5 s, entra em demo interno
//! (126 BPM sintético), sempre rotulado no HUD. O jogo nunca trava
//! por falta de Bridge/VirtualDJ.

use bevy::prelude::*;
use serde::Deserialize;
use std::sync::{Arc, Mutex};

pub const BRIDGE_URL: &str = "http://127.0.0.1:5001/music";
const POLL_INTERVAL: f32 = 0.08; // ~12 Hz
const DEMO_AFTER_SECS: f32 = 2.5;
const DEMO_BPM: f32 = 126.0;

/// Retrato musical consumido pelos sistemas visuais.
#[derive(Resource, Clone)]
pub struct Music {
    /// Bridge respondeu recentemente?
    pub connected: bool,
    /// "virtualdj" | "virtualdj+audio" | "audio" | "demo" | "demo interno"
    pub source: String,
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
    pub musical_state: String,
    pub drop: bool,
    // --- internos ---
    inbox: Arc<Mutex<Option<String>>>,
    inflight: Arc<Mutex<bool>>,
    poll_timer: f32,
    hud_timer: f32,
    last_ok_at: f32,
    started_at: f32,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            connected: false,
            source: "conectando…".into(),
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
            inbox: Arc::new(Mutex::new(None)),
            inflight: Arc::new(Mutex::new(false)),
            poll_timer: 0.0,
            hud_timer: 0.0,
            last_ok_at: -100.0,
            started_at: 0.0,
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
            (1.0 - self.beat_phase).powi(3)
        } else {
            0.0
        }
    }
}

/// JSON do protocolo music_update v1 (campos que o cliente usa).
#[derive(Deserialize)]
struct MusicUpdate {
    source: String,
    playing: bool,
    bpm: f32,
    beat_phase: f32,
    low_energy: f32,
    mid_energy: f32,
    high_energy: f32,
    overall_energy: f32,
    festival_energy: f32,
    musical_state: String,
    drop_detected: bool,
}

pub struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Music>()
            .add_systems(Update, (poll_bridge, update_music, push_hud).chain());
    }
}

/// Dispara o fetch periódico (sem bloquear o frame).
fn poll_bridge(time: Res<Time>, mut music: ResMut<Music>) {
    music.poll_timer -= time.delta_secs();
    if music.poll_timer > 0.0 {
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

/// Consome respostas, interpola a fase e mantém o demo interno.
pub(crate) fn update_music(time: Res<Time>, mut music: ResMut<Music>) {
    let was_drop = music.drop;
    music.drop_edge = false;
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if music.started_at == 0.0 {
        music.started_at = now;
    }

    // resposta nova do Bridge?
    let payload = music.inbox.lock().unwrap().take();
    if let Some(text) = payload {
        if let Ok(upd) = serde_json::from_str::<MusicUpdate>(&text) {
            music.connected = true;
            music.last_ok_at = now;
            music.source = upd.source;
            music.playing = upd.playing;
            if upd.bpm > 20.0 {
                music.bpm = upd.bpm;
            }
            // ressincroniza a fase: snap se o erro for grande (troca de
            // deck/música), senão corrige suavemente para não tremer.
            let target = upd.beat_phase.fract();
            let mut diff = target - music.beat_phase;
            if diff > 0.5 {
                diff -= 1.0;
            } else if diff < -0.5 {
                diff += 1.0;
            }
            if diff.abs() > 0.22 {
                music.beat_phase = target;
            } else {
                music.beat_phase = (music.beat_phase + diff * 0.55).fract();
                if music.beat_phase < 0.0 {
                    music.beat_phase += 1.0;
                }
            }
            // energias com suavização leve
            let a = 0.55;
            music.low += (upd.low_energy - music.low) * a;
            music.mid += (upd.mid_energy - music.mid) * a;
            music.high += (upd.high_energy - music.high) * a;
            music.overall += (upd.overall_energy - music.overall) * a;
            music.festival_energy = upd.festival_energy;
            music.musical_state = upd.musical_state;
            music.drop = upd.drop_detected;
        }
    }

    if now - music.last_ok_at > DEMO_AFTER_SECS {
        // ---- demo interno (sem Bridge) ----
        music.connected = false;
        music.source = "demo interno".into();
        music.playing = true;
        music.bpm = DEMO_BPM;
        let beats = (now - music.started_at) * DEMO_BPM / 60.0;
        music.beat_phase = beats.fract();
        let cycle = (beats as i64).rem_euclid(64);
        let (base, state) = match cycle {
            0..=7 => (0.35, "LOW_ENERGY"),
            8..=15 => (0.35 + 0.45 * (cycle - 8) as f32 / 8.0, "BUILDUP"),
            16..=31 => (0.92, "HIGH_ENERGY"),
            32..=39 => (0.30, "BREAKDOWN"),
            40..=47 => (0.40 + 0.45 * (cycle - 40) as f32 / 8.0, "BUILDUP"),
            _ => (0.95, "HIGH_ENERGY"),
        };
        let pulse = music.pulse();
        music.low = (base * (0.55 + 0.65 * pulse)).min(1.0);
        music.mid = base * 0.75;
        music.high = base * 0.55;
        music.overall = (0.55 * music.low + 0.30 * music.mid + 0.15 * music.high).min(1.0);
        music.festival_energy = music.overall * 100.0;
        music.musical_state = state.into();
        music.drop = cycle == 16 || cycle == 48;
    } else if music.playing && music.bpm > 20.0 {
        // ---- interpolação local da fase entre polls ----
        music.beat_phase = (music.beat_phase + dt * music.bpm / 60.0).fract();
    }

    // ---- relógio do grid: beat_total avança com o BPM e a parte
    // fracionária é colada na fase ressincronizada (snap do Bridge
    // corrige o grid sem pular compassos) ----
    if music.playing && music.bpm > 20.0 {
        music.beat_total += dt * music.bpm / 60.0;
        let mut diff = music.beat_phase - music.beat_total.fract();
        if diff > 0.5 {
            diff -= 1.0;
        } else if diff < -0.5 {
            diff += 1.0;
        }
        music.beat_total += diff;
    }
    music.drop_edge = music.drop && !was_drop;
}

/// HUD em HTML (overlay da página), alimentado pelo estado do jogo —
/// fonte única da verdade, sem custo de UI dentro da engine nesta fase.
fn push_hud(time: Res<Time>, mut music: ResMut<Music>) {
    music.hud_timer -= time.delta_secs();
    if music.hud_timer > 0.0 {
        return;
    }
    music.hud_timer = 0.25;
    let json = format!(
        "{{\"bpm\":{:.0},\"state\":\"{}\",\"energy\":{:.0},\"source\":\"{}\",\"playing\":{},\"drop\":{},\"extra\":\"{}\"}}",
        music.bpm,
        music.musical_state,
        music.festival_energy,
        music.source,
        music.playing,
        music.drop,
        music.hud_extra
    );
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
