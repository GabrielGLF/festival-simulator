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
//!
//! Fase 9 — protocolo v3 (tudo opcional/null-safe) + scheduler:
//! - `silence` (bool) e eventos `silence_start`/`silence_end`;
//! - Fase 10 — silêncio ESTRUTURAL em 2 estágios: `silence_stage`
//!   0=tocando, 1=respiro (dim parcial), 2=blackout (`silence` bool
//!   == estágio 2, compat). O Bridge só declara estágio 2 após
//!   >=2,5 beats E >=1,35 s quietos sem onset e com kicks esperados
//!   perdidos — entre batidas/breakdown curto nunca blackout. A
//!   previsão da `analysis` agenda só RESPIRO no início do segmento
//!   (e só se a duração prevista for estrutural); blackout visual
//!   exige confirmação do detector (estágio 2/evento), nunca a
//!   previsão sozinha. Saída imediata no kick de retorno;
//! - `instruments` {kick,snare,hat,bass,vocal} 0..1 (sem eles,
//!   deriva de low/mid/high + grid — fallback no fim do frame);
//! - mão do DJ: filter/eq_low/eq_mid/eq_high/crossfader/
//!   deck_volume (top-level ou aninhado em `hand`; null = neutro,
//!   ausente = mantém; suavizado ~120 ms aqui, gesto contínuo);
//! - `auto_offset_ms`/`auto_offset_confidence`: sugestão no HUD,
//!   tecla A soma ao offset manual (nunca aplica sozinho);
//! - `analysis` {ready, beats_to_drop, beats_to_silence,
//!   next_drop_beat, next_silence_duration_beats}: alimenta
//!   contagem/blackout/respiro quando não há cue nomeado (cue
//!   manda). Segmento previsto curto não vem mais do Bridge; sem
//!   duração no payload (Bridge antigo), nada é agendado.
//!
//! SCHEDULER LOOKAHEAD (`CueScheduler`): cues futuros conhecidos
//! entram numa fila no relógio calibrado (`beat_total`) até ~8
//! beats antes do alvo (janela da convergência pré-drop) e são
//! executados no frame em que `beat_total` cruza o beat alvo —
//! jitter de SSE/polling não move o impacto. Cues de evento
//! (drop_impact/silence_*) são `locked`: nunca cancelados por
//! contagem que some. Cues de contagem/análise são provisórios:
//! refinam enquanto o alvo está a >2 beats, TRAVAM a <=2 beats
//! (janela do blackout — a partir daí a estimativa não anda mais,
//! mesmo que o payload oscile) e são cancelados se a previsão
//! some ou o alvo foge >4 beats. Fronteiras de compasso (4) e
//! frase (16) são pré-agendadas a <=2,5 beats e consumidas pelo
//! diretor (CO2 na frase, realinhamento do chase no compasso).
//! A troca de campo de cor já é pré-transicionada por fórmula nos
//! 0,5 beat antes da fronteira (Fase 8.2) — o scheduler não a
//! duplica, só publica a fronteira p/ quem precisa do evento.
//! Consumidores leem `music.fired_cues` / `music.fired(kind)` no
//! mesmo frame (sistemas rodam depois de `update_music`).

use bevy::prelude::*;
use serde::{Deserialize, Deserializer};
use std::sync::{Arc, Mutex};

pub const BRIDGE_URL: &str = "http://127.0.0.1:5001/music";
const POLL_INTERVAL: f32 = 0.04; // ~25 Hz (fallback)
const SSE_STALE_SECS: f32 = 1.0; // sem SSE há mais que isso -> polling
const DEMO_AFTER_SECS: f32 = 2.5;
const DEMO_BPM: f32 = 126.0;
/// Cooldown entre drop_edges (beats): evento e fallback do mesmo drop
/// chegam a <1 beat um do outro; drops reais são frases apartadas.
const DROP_EDGE_COOLDOWN_BEATS: f32 = 4.0;

/// Instrumentos 0..1 (v3). Kick/snare/hat são transitórios
/// (ataque instantâneo, release ~6/s aqui); bass/vocal sustentam
/// (release ~2,5/s). Sem payload, derivados de low/mid/high.
#[derive(Clone, Copy, Default)]
pub struct Instruments {
    pub kick: f32,
    pub snare: f32,
    pub hat: f32,
    pub bass: f32,
    pub vocal: f32,
}

/// Mão do DJ, já suavizada (~120 ms) e sempre concreta: neutro é
/// filter/eq/crossfader = 0,5 (centro do knob no VirtualDJ) e
/// deck_volume = 1. Null no payload volta p/ o neutro suavemente.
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
    /// Desvio do filter: -1 = lowpass fechado, +1 = highpass aberto.
    pub fn filter_dev(&self) -> f32 {
        ((self.filter - 0.5) * 2.0).clamp(-1.0, 1.0)
    }
    /// Crossfader assinado: -1 esquerda, 0 centro, +1 direita.
    pub fn xf_signed(&self) -> f32 {
        ((self.crossfader - 0.5) * 2.0).clamp(-1.0, 1.0)
    }
    /// Master do deck: volume 0 não apaga o show (piloto de 25%).
    pub fn deck_k(&self) -> f32 {
        0.25 + 0.75 * self.deck_volume.clamp(0.0, 1.0)
    }
    /// EQ com centro 0,5 = ganho 1: kill (0) -> 0,15, boost (1)
    /// -> 1,35. É o ganho de asas/blinders p/ o eq_low.
    pub fn eq_low_k(&self) -> f32 {
        (0.15 + 1.7 * self.eq_low).clamp(0.15, 1.35)
    }
    pub fn eq_mid_k(&self) -> f32 {
        (0.30 + 1.4 * self.eq_mid).clamp(0.30, 1.25)
    }
    pub fn eq_high_k(&self) -> f32 {
        (0.30 + 1.4 * self.eq_high).clamp(0.30, 1.25)
    }
    /// Gradiente lateral do crossfader: quanto misturar do acento
    /// na posição u (-1 esquerda .. +1 direita). Centro = 0 (campo
    /// único intacto); crossfader todo p/ direita tinge o lado
    /// direito de acento (0,85) e mantém o esquerdo no campo.
    pub fn gradient(&self, u: f32) -> f32 {
        let xf = self.xf_signed();
        (0.5 * (1.0 + u.clamp(-1.0, 1.0) * xf) * xf.abs() * 0.85).clamp(0.0, 0.9)
    }
    /// Filter na cor do campo: lowpass fecha = escurece e avermelha
    /// (o grave que sobra é quente); highpass abre = clareia p/ um
    /// ciano pálido. `amt` < 1 p/ o acento (contraste preservado).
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
    /// Filter na intensidade: lowpass abafa (x0,65), highpass abre
    /// (x1,2). Multiplica feixes/wash junto do master.
    pub fn filter_k(&self) -> f32 {
        1.0 + 0.28 * self.filter_dev().max(0.0) + 0.35 * self.filter_dev().min(0.0)
    }
}

/// Cue agendável no grid. Ver o bloco do scheduler no topo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CueKind {
    DropImpact,
    BlackoutStart,
    SilenceStart,
    SilenceEnd,
    /// Respiro (silence_stage=1): dim parcial, sem blackout.
    SilenceBreath,
    BarBoundary,
    PhraseBoundary,
}

#[derive(Clone, Copy)]
struct ScheduledCue {
    beat: f32,
    kind: CueKind,
    /// Evento do Bridge: não cancela nem refina por contagem.
    locked: bool,
}

/// Fila simples de cues no relógio calibrado. Singleton por tipo
/// p/ drop/blackout/silêncio (o próximo é o que importa);
/// fronteiras coexistem por beat distinto.
#[derive(Clone, Default)]
pub struct CueScheduler {
    queue: Vec<ScheduledCue>,
}

impl CueScheduler {
    /// Janela em que o cue provisório trava (blackout): a <=2
    /// beats do alvo a estimativa não anda mais com o jitter.
    const LOCK_WINDOW: f32 = 2.0;

    pub fn peek(&self, kind: CueKind) -> Option<f32> {
        self.queue.iter().filter(|c| c.kind == kind).map(|c| c.beat)
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }
    pub fn has_locked(&self, kind: CueKind) -> bool {
        self.queue.iter().any(|c| c.kind == kind && c.locked)
    }
    /// Cue de evento: substitui provisório do mesmo tipo, mantém o
    /// mais cedo se já houver outro locked.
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
    /// Cue de contagem/análise: refina longe do alvo, trava perto.
    pub fn schedule_provisional(&mut self, kind: CueKind, beat: f32, now: f32) {
        if self.has_locked(kind) {
            return; // evento manda
        }
        if let Some(cur) = self.peek(kind) {
            let locked_window = cur - now <= Self::LOCK_WINDOW && cur >= now - 0.5;
            // dentro da janela só anda se o alvo fugiu de verdade
            // (>1 beat antes / >2 depois), não por jitter de payload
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
    /// Fronteira de compasso/frase: dedup por beat, sem singleton.
    pub fn schedule_boundary(&mut self, kind: CueKind, beat: f32) {
        if self.queue.iter().any(|c| c.kind == kind && (c.beat - beat).abs() < 0.01) {
            return;
        }
        self.queue.push(ScheduledCue { beat, kind, locked: false });
    }
    pub fn cancel_provisional(&mut self, kind: CueKind, after: f32) {
        self.queue.retain(|c| !(c.kind == kind && !c.locked && c.beat > after));
    }
    /// Executa os cues cujo beat foi cruzado. Cue velho demais
    /// (seek/hitch) é descartado sem disparar: drop >0,5 beat,
    /// fronteira >1, silêncio/blackout >2 (tarde ainda vale).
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
    /// Efetivo: cue nomeado manda; sem cue, vem da `analysis` v3.
    pub beats_to_drop: Option<f32>,
    // --- v3 ---
    /// Blackout visual ativo (== silence_stage 2; compat).
    pub silence: bool,
    /// Estágio visual do silêncio estrutural (Fase 10):
    /// 0 = tocando, 1 = respiro (dim parcial ~0,35, chase segue),
    /// 2 = blackout dramático (piloto ~0,03, chase congela).
    /// Consumidores visuais devem usar ESTE campo p/ o dim do
    /// respiro; `silence` continua sendo só o blackout.
    pub silence_stage: u8,
    pub instruments: Instruments,
    /// true quando `instruments` veio do Bridge (não do fallback).
    pub instruments_live: bool,
    pub hand: Hand,
    /// Beat absoluto do próximo drop conhecido (scheduler/contagem).
    pub next_drop_target: Option<f32>,
    pub beats_to_silence: Option<f32>,
    /// Duração prevista do próximo segmento de silêncio (beats);
    /// None = Bridge antigo/sem previsão (nada é agendado).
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
    /// Cues executados NESTE frame pelo scheduler lookahead.
    pub fired_cues: Vec<CueKind>,
    /// Explosão neste frame: drop_edge OU saída do silêncio.
    pub impact_edge: bool,
    /// Borda de subida do snare neste frame (avanço do chase).
    pub snare_edge: bool,
    /// Fase do chase: anda com o grid, CONGELA no silêncio e
    /// ressincroniza na explosão de saída.
    pub chase_beat: f32,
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
    /// Impacto de drop imediato fora do grid (evento sem beat).
    pending_drop_now: bool,
    last_drop_edge_beat: f32,
    scheduler: CueScheduler,
    /// Último estágio declarado (payload/demo): 0/1/2.
    silence_source_stage: u8,
    /// Saída por kick/evento com o estágio declarado ainda alto:
    /// não re-entra naquele estágio (nem acima) até a declaração
    /// cair abaixo dele (sem flicker de respiro/blackout).
    silence_suppressed_stage: u8,
    silence_since_beat: f32,
    /// Respiro agendado pela previsão da analysis: válido até este
    /// beat (início + duração prevista); cancela se a música
    /// estiver claramente tocando (previsão errada não dimma groove).
    predicted_breath_until_beat: f32,
    predicted_breath_duration: f32,
    hand_target: Hand,
    last_instruments_at: f32,
    prev_snare: f32,
    prev_beat_total: f32,
    /// Quanto do auto_offset já foi aplicado via tecla A (o Bridge
    /// reporta a estimativa absoluta; a sugestão é o resíduo).
    applied_auto_ms: f32,
    /// Últimos alvos já disparados (anti re-disparo de provisório
    /// quando a contagem fica parada em ~0 depois do impacto).
    last_drop_for: f32,
    last_blackout_for: f32,
    last_silence_for: f32,
    analysis_beats_to_drop: Option<f32>,
    analysis_next_drop_beat: Option<f32>,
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
    /// Respiro ativo (dim parcial, sem blackout)? API p/ os
    /// diretores visuais (light/pyramid/main) consumirem o estágio 1.
    #[allow(dead_code)]
    pub fn silence_breath(&self) -> bool {
        self.silence_stage == 1
    }
    /// Cue executado neste frame pelo scheduler?
    pub fn fired(&self, kind: CueKind) -> bool {
        self.fired_cues.contains(&kind)
    }
    /// Beats até o drop pelo alvo travado no scheduler (imune a
    /// jitter na janela do blackout); sem alvo, a contagem crua.
    pub fn drop_beats_remaining(&self) -> Option<f32> {
        match self.next_drop_target {
            Some(t) => Some(t - self.beat_total),
            None => self.beats_to_drop,
        }
    }
    /// Sugestão de autocalibração a mostrar/aplicar (tecla A):
    /// resíduo da estimativa absoluta menos o já aplicado.
    pub fn auto_suggestion(&self) -> Option<f32> {
        let auto = self.auto_offset_ms?;
        let residual = auto - self.applied_auto_ms;
        if self.auto_offset_confidence >= 0.6 && residual.abs() >= 15.0 {
            Some(residual)
        } else {
            None
        }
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

/// Evento do protocolo v2/v3 (drop_impact, silence_start/end).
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

/// Double-option: ausente = None (mantém), null = Some(None)
/// (volta ao neutro), número = Some(Some(v)). É a distinção que o
/// contrato v3 pede p/ a mão do DJ e o auto_offset.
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

/// Mão do DJ aninhada (alternativa aos campos top-level).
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

/// JSON do protocolo music_update v1/v2/v3. Tudo Option/default:
/// campo ausente ou null não quebra nem apaga o estado atual
/// (exceto os campos v2 de HUD, onde null significa "não sabe
/// mais" e limpa). Aditivo dos dois lados.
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
    // --- v3 ---
    #[serde(default)]
    silence: Option<bool>,
    /// Fase 10: 0/1/2 (ausente em Bridge antigo: deriva do bool).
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
        // 0 zera TUDO: manual e o já aplicado da autocalibração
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
    // tecla A: aplica a sugestão de autocalibração (só com a
    // tecla; o manual [ ] continua soberano depois)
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
    // release dos instrumentos ANTES do payload/demo deste frame:
    // payload novo entra com max() (ataque instantâneo, 8.2)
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
        // 4 compassos no downbeat (beats 16 e 48 do ciclo). Fase 9:
        // silêncio dramático de 3 beats (45..47) antes do segundo
        // drop, em 2 estágios como o Bridge (Fase 10): respiro
        // 45..46,5, blackout 46,5..48 — a saída explode no impacto
        // do beat 48. QA: ?qa=1,state=silence congela o blackout e
        // state=breath congela o respiro p/ screenshot;
        // filter/xf/eq_low/eq_mid/eq_high/deck/vocal/auto/conf
        // forçam mão/instrumentos/autocalibração no screenshot.
        demo_mode = true;
        if music.connected {
            // transição Bridge -> demo: grid e cooldown recomeçam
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
        // QA: beat congelado representativo do estado pedido, p/
        // screenshots comparáveis entre iterações (sem Bridge).
        let beats = if let Some(qs) = &qa_state {
            crate::qa_value("beat").and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(match qs.as_str() {
                    "buildup" => 74.15,
                    "drop" => 82.15,
                    "breakdown" => 100.15,
                    "high" => 66.15,
                    "silence" => 109.15,
                    "breath" => 108.15,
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
                // silêncio: energia no chão (celulares da multidão),
                // estado interno BREAKDOWN; o HUD mostra SILÊNCIO
                "silence" => (0.05, "BREAKDOWN"),
                // respiro: energia baixa mas presente (dim parcial)
                "breath" => (0.12, "BREAKDOWN"),
                _ => (0.62, "GROOVE"),
            }
        } else { match cycle {
            0..=7 => (0.35, "LOW_ENERGY"),
            8..=15 => (0.35 + 0.45 * (cycle - 8) as f32 / 8.0, "BUILDUP"),
            16..=31 => (0.95, "DROP"),
            32..=39 => (0.30, "BREAKDOWN"),
            40..=44 => (0.40 + 0.45 * (cycle - 40) as f32 / 8.0, "BUILDUP"),
            45..=47 => (0.05, "BREAKDOWN"), // silêncio pré-drop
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
        // --- v3 sintético coerente com o estado ---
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
            music.beats_to_drop = None; // screenshot: silêncio puro
        }
        music.analysis_ready = true;
        music.beats_to_silence = if qa_state.is_none() && (40..=44).contains(&cycle) {
            Some(45.0 - beats.rem_euclid(64.0))
        } else {
            None
        };
        // segmento demo de 3 beats: estrutural, agenda respiro no 45
        music.silence_duration_beats =
            music.beats_to_silence.map(|_| 3.0);
        music.analysis_beats_to_drop = music.beats_to_drop;
        music.analysis_next_drop_beat = music.beats_to_drop.map(|b| beats + b);
        // mão neutra, salvo overrides de QA p/ screenshot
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
            music.hand = music.hand_target; // screenshot: sem rampa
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

    // ---- mão do DJ: lerp ~120 ms p/ o alvo (gesto contínuo,
    // sem tremida; null já virou neutro no alvo) ----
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

    // ---- instrumentos: sem payload fresco, deriva das bandas ----
    music.instruments_live = !demo_mode && now - music.last_instruments_at <= 1.5;
    if !demo_mode && !music.instruments_live && music.connected {
        derive_instruments(&mut music, dt);
    }

    // ---- SCHEDULER LOOKAHEAD: agenda o que é conhecido e executa
    // no cruzamento do beat calibrado (ver topo do arquivo) ----
    let bt = music.beat_total;
    if (bt - music.prev_beat_total).abs() > 4.0 {
        // seek/troca de faixa: cues do grid antigo não valem mais
        music.scheduler = CueScheduler::default();
        music.next_drop_target = None;
    }
    if music.playing {
        // fronteiras pré-agendadas a <=2,5 beats
        let next_bar = (bt / 4.0).floor() * 4.0 + 4.0;
        if next_bar - bt <= 2.5 {
            music.scheduler.schedule_boundary(CueKind::BarBoundary, next_bar);
        }
        let next_phrase = (bt / 16.0).floor() * 16.0 + 16.0;
        if next_phrase - bt <= 2.5 {
            music.scheduler.schedule_boundary(CueKind::PhraseBoundary, next_phrase);
        }
        // alvo do drop: cue/contagem manda; analysis alimenta.
        // Evento locked já na fila dispensa o provisório.
        let drop_target = if music.drop_confidence > 0.0
            && music.drop_confidence < 0.65
            && !music.scheduler.has_locked(CueKind::DropImpact)
        {
            None // previsão fraca: espera o impacto confirmado
        } else if music.scheduler.has_locked(CueKind::DropImpact) {
            music.scheduler.peek(CueKind::DropImpact)
        } else if let Some(b) = music.beats_to_drop.filter(|b| b.is_finite()) {
            Some(bt + b)
        } else {
            music.analysis_next_drop_beat.filter(|t| *t > bt - 0.5 && *t < bt + 64.0)
        };
        match drop_target {
            Some(t) if t - bt <= 8.5 && t >= bt - 0.5 => {
                // anti re-disparo: alvo já impactado não reagenda
                if t > bt + 0.25 || (t - music.last_drop_for).abs() >= 1.0 {
                    music.scheduler.schedule_provisional(CueKind::DropImpact, t, bt);
                }
                // blackout 2 beats antes; já dentro da janela,
                // dispara já p/ o diretor travar o alvo (1x por alvo)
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
                // alvo longe: provisório velho (previsão anterior)
                // não pode disparar no meio do caminho
                music.scheduler.cancel_provisional(CueKind::DropImpact, bt + 0.25);
                music.scheduler.cancel_provisional(CueKind::BlackoutStart, bt + 0.25);
            }
            _ => {
                // sem previsão: cancela provisório futuro (locked
                // de evento fica — ele sabe mais que a contagem)
                music.scheduler.cancel_provisional(CueKind::DropImpact, bt + 0.25);
                music.scheduler.cancel_provisional(CueKind::BlackoutStart, bt + 0.25);
            }
        }
        music.next_drop_target = music.scheduler.peek(CueKind::DropImpact).or(drop_target);
        // silêncio previsto pela analysis (Fase 10, conservador):
        // agenda só o RESPIRO no início do segmento, e só se a
        // duração prevista for estrutural (>=2,5 beats e >=1,35 s,
        // mesmo critério do detector). Blackout visual exige o
        // detector confirmar (silence_stage=2/evento) — previsão
        // sozinha nunca apaga a pista. Sem duração no payload
        // (Bridge antigo), nada é agendado.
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

    // ---- silêncio visual em 2 estágios (Fase 10) ----
    // Alvo = estágio declarado pelo detector; respiro previsto pela
    // analysis pode elevar 0->1 (nunca a 2); evento silence_start
    // (locked, do detector) eleva a 2 mesmo se o campo atrasar um
    // payload; silence_end/kick de retorno derrubam na hora, sem
    // tempo mínimo segurando dim/blackout com a música de volta.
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
    // previsão errada não dimma groove: música claramente tocando
    // cancela o respiro previsto (o declarado pelo detector, não)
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
    // kick de retorno sai já (limiar maior se o detector ainda
    // declara o estágio: pode ser bleed; sem espera mínima)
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

    // ---- chase: anda com o grid, congela no silêncio, ressincroniza
    // na saída (a explosão mascara o salto) e em seek ----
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

    // borda do snare (avanço do chase nos diretores)
    music.snare_edge = music.instruments.snare > 0.55 && music.prev_snare < 0.35 && !music.silence;
    music.prev_snare = music.instruments.snare;

    // ---- drop_edge: cue DropImpact do scheduler (evento locked
    // ou contagem travada), com fallback na borda de
    // drop_detected/estado DROP e cooldown anti-duplo ----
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

/// Instrumentos sintéticos do demo/QA, coerentes com o estado:
/// kick no beat, snare nos beats 2 e 4, hat em colcheias, bass
/// sustentado no grave, vocal no breakdown/groove. Silêncio = 0.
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

/// Fallback sem `instruments` no payload: deriva de low/mid/high
/// + grid. Kick segue o pulso ponderado pelo grave (breakdown sem
/// kick acalma), snare mora nos beats 2 e 4 com o médio, hat em
/// colcheias com o agudo, bass/vocal sustentam com release lento.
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
    // NOTA: no silêncio os instrumentos NÃO zeram aqui — é o kick
    // derivado que detecta o retorno da música p/ a explosão; os
    // consumidores visuais já estão gated pelo master de silêncio.
}

/// Aplica um payload v1/v2/v3 ao estado (projeção de fase e
/// calibração idênticas às da Fase 5).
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
    music.beats_to_next_cue = upd.beats_to_next_cue.filter(|v| v.is_finite());
    music.next_cue_name = non_empty(upd.next_cue_name);
    music.track_title = non_empty(upd.track_title);
    music.track_artist = non_empty(upd.track_artist);
    music.energy_trend = upd.energy_trend.filter(|v| v.is_finite());
    music.phrase_beat = upd.phrase_beat.filter(|v| v.is_finite());

    // --- v3: analysis (null/ausente limpa; cue nomeado manda) ---
    match upd.analysis {
        Some(a) => {
            // ready=false: previsão não alimenta nada (não confiável);
            // ready ausente com valores presentes: usa os valores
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
    // alvo absoluto do Bridge manda sobre contagem relativa (idade
    // do payload deslocava o provisório p/ tarde)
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

    // --- v3/Fase 10: estágio declarado (Bridge v1/v2: nunca) ---
    match upd.silence_stage {
        Some(v) => music.silence_source_stage = v.clamp(0, 2) as u8,
        None => match upd.silence {
            // Bridge antigo: bool true = blackout, false = tocando
            Some(v) => music.silence_source_stage = if v { 2 } else { 0 },
            None if music.protocol_version < 3 => {
                music.silence_source_stage = 0
            }
            None => {}
        },
    }

    // --- v3: instrumentos (ataque instantâneo sobre o release) ---
    if let Some(inst) = upd.instruments {
        let i = &mut music.instruments;
        if let Some(v) = inst.kick.filter(|v| v.is_finite()) { i.kick = i.kick.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.snare.filter(|v| v.is_finite()) { i.snare = i.snare.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.hat.filter(|v| v.is_finite()) { i.hat = i.hat.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.bass.filter(|v| v.is_finite()) { i.bass = i.bass.max(v.clamp(0.0, 1.0)); }
        if let Some(v) = inst.vocal.filter(|v| v.is_finite()) { i.vocal = i.vocal.max(v.clamp(0.0, 1.0)); }
        music.last_instruments_at = now;
    }

    // --- v3: mão do DJ (top-level e/ou aninhada; null = neutro) ---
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

    // --- v3: autocalibração (sugestão; tecla A aplica) ---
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

/// Eventos v2/v3: drop_impact e silence_start/end novos entram no
/// scheduler como cues locked (beat do evento manda; sem beat,
/// imediato). O primeiro payload só marca a linha de base
/// (histórico não dispara), e um event_seq que regrediu indica
/// Bridge reiniciado (seq recomeçou).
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
        let kind = match ev.kind.as_deref() {
            Some("drop_impact") | Some("drop") => CueKind::DropImpact,
            Some("silence_start") => CueKind::SilenceStart,
            Some("silence_end") => CueKind::SilenceEnd,
            // silence_breath/_end: quem dirige é o campo
            // silence_stage do payload; ignorar p/ não duplicar
            _ => continue,
        };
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
                    // agenda no grid (adiantado espera o beat dele,
                    // atrasado <0,5 dispara no poll deste frame)
                    music.scheduler.schedule_locked(kind, beat);
                    if kind == CueKind::DropImpact && delta > 2.0 {
                        music.scheduler.schedule_locked(CueKind::BlackoutStart, beat - 2.0);
                    }
                } else if fresh {
                    // beat fora do grid conhecido mas evento acabou
                    // de acontecer: dispara já em vez de perder
                    if kind == CueKind::DropImpact {
                        music.pending_drop_now = true;
                    } else {
                        music.scheduler.schedule_locked(kind, music.beat_total);
                    }
                }
                // senão: evento passado sem timestamp fresco = velho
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

/// HUD em HTML (overlay da página), alimentado pelo estado do jogo —
/// fonte única da verdade, sem custo de UI dentro da engine nesta fase.
fn push_hud(
    time: Res<Time>,
    mut music: ResMut<Music>,
    mut last_state: Local<String>,
    mut last_silence: Local<u8>,
) {
    music.hud_timer -= time.delta_secs();
    // SINCRONIA (8.2): rotulo de estado (GROOVE/DROP/...) vai no
    // MESMO frame em que o motor declara; o timer de 0,25 s
    // atrasava o texto ate 250 ms vs. telão/LEDs. Base 20 Hz.
    // Silêncio idem: o rótulo acompanha o blackout no frame.
    let state_changed = *last_state != music.musical_state
        || *last_silence != music.silence_stage;
    if music.hud_timer > 0.0 && !state_changed {
        return;
    }
    *last_state = music.musical_state.clone();
    *last_silence = music.silence_stage;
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
        // v3: silêncio discreto + sugestão de autocalibração
        "silence": music.silence,
        "silence_stage": music.silence_stage,
        "auto_offset": music.auto_suggestion().map(|v| v.round()),
        "diag_on": music.diag_on,
        "diag": if music.diag_on {
            format!(
                "DIAGNÓSTICO (D fecha)\nBridge {} · {} · {}\nestado {} — {}\núltima: {}\nenergia {:.0} low {:.2} mid {:.2} high {:.2} trend {}\ndrop: fonte {} conf {:.2} score {:.2} em {:?} beats\ncaminho: {} · análise {}: {}\náudio: {} ({})\nverbos desligados: {}\noffset {} ms · auto {:?} conf {:.2}",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_trava_na_janela_do_blackout() {
        let mut sch = CueScheduler::default();
        sch.schedule_provisional(CueKind::DropImpact, 10.0, 4.0);
        // refina longe do alvo
        sch.schedule_provisional(CueKind::DropImpact, 10.4, 5.0);
        assert_eq!(sch.peek(CueKind::DropImpact), Some(10.4));
        // a <=2 beats trava: jitter de payload não move mais
        sch.schedule_provisional(CueKind::DropImpact, 10.1, 8.6);
        assert_eq!(sch.peek(CueKind::DropImpact), Some(10.4));
        // executa no cruzamento, uma vez só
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
        // drop velho demais não dispara (seek/hitch)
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
        assert_eq!(upd.filter, Some(None)); // null = neutro
        assert_eq!(upd.eq_mid, None); // ausente = mantém
        assert_eq!(upd.instruments.unwrap().kick, Some(0.9));
        let a = upd.analysis.unwrap();
        assert_eq!(a.beats_to_silence, Some(4.0));
        assert_eq!(a.next_silence_duration_beats, Some(4.0));
        assert_eq!(a.next_drop_beat, Some(128.0));
        // payload v1 continua parseando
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
