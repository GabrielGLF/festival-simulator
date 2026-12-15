#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Festival Bridge — ponte de dados musicais do Festival Simulator (v3)
====================================================================

"Festival Music Engine": lê a música que está tocando no PC e publica um
retrato dela (JSON + SSE) para o jogo (Bevy) consumir, com detecção de
BUILDUP/DROP/BREAKDOWN sincronizada ao grid do VirtualDJ — inclusive
antecipando o drop pelos hot cues nomeados ("Drop", "Chorus", ...).
A v3 (aditiva sobre a v2) soma: silêncio com histerese (campo + eventos
silence_start/silence_end), envelopes de instrumentos
(kick/snare/hat/bass/vocal), objeto `hand` (filter/EQ/crossfader/volume
do deck audível), autocalibração de offset pelo onset de kick no áudio
real (auto_offset_ms) e análise da faixa inteira quando o arquivo local
é decodificável (analysis: beats até drop/silêncio previstos).

    VirtualDJ (NetworkControlPlugin :8080) --+
    Áudio do sistema (WASAPI loopback) -------+--> festival_bridge.py
    Modo demo (beat sintético) ---------------+         |
                                      GET http://127.0.0.1:5001/music
                                      GET http://127.0.0.1:5001/events (SSE)
                                                          |
                                                   jogo no navegador

Fontes (fallback automático):
  1. VirtualDJ — grid (get_beatpos/get_bpm), volumes, crossfader, VU,
     espectro do master, EQ/filter, posição, cues e eventos da música,
     via /query do NetworkControlPlugin. Verbos confirmados na doc
     oficial da Atomix; formatos incertos têm parse tolerante +
     capability cache (verbo que falha 3x seguidas é desligado na
     sessão e o campo vira null — nunca quebra o Bridge).
  2. Áudio do sistema — WASAPI loopback (Windows): FFT, bandas, fluxo
     espectral e onset de kick. Pacotes pyaudiowpatch+numpy são
     instalados automaticamente 1x/dia se faltarem (só no Windows;
     FESTIVAL_NO_PIP=1 desliga). Sem áudio, segue com espectro do VDJ.
  3. Demo — ciclo musical sintético coerente (drop no downbeat do
     ciclo), rotulado source="demo"/signal_quality="demo".

O Bridge NUNCA trava por ausência de VirtualDJ ou de áudio.

Como rodar:  python festival_bridge.py
Ambiente (tudo opcional):
    FESTIVAL_BRIDGE_PORT  porta deste servidor (padrão 5001)
    VDJ_HOST / VDJ_PORT   NetworkControlPlugin (padrão 127.0.0.1:8080)
    VDJ_PASSWORD          senha do plugin, se configurada
    FESTIVAL_FORCE_DEMO   "1" força demo
    FESTIVAL_NO_AUDIO     "1" desliga captura de áudio
    FESTIVAL_NO_PIP       "1" desliga auto-instalação dos pacotes
    FESTIVAL_NO_UPDATE    "1" desliga auto-atualização pelo GitHub

Endpoints:
    GET /music   JSON protocolo v3 (aditivo sobre a v1/v2)
    GET /events  SSE: mesmo JSON ~30 Hz + imediato em evento novo
    GET /health  {ok, source, signal_quality, vdj_connected, ...}
    GET /        página simples de status

Só a biblioteca padrão é obrigatória. Detalhes em docs/MUSIC_ENGINE.md.

Auto-atualização: ao iniciar, confere se há versão nova no GitHub
(GabrielGLF/festival-simulator); valida o arquivo, substitui e
reinicia. Qualquer falha = roda a versão atual.
"""

import array
import collections
import copy
import http.client
import html as html_mod
import io
import json
import math
import os
import re
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# ---------------------------------------------------------------------------
# Configuração
# ---------------------------------------------------------------------------
BRIDGE_PORT = int(os.environ.get("FESTIVAL_BRIDGE_PORT", "5001"))
VDJ_HOST = os.environ.get("VDJ_HOST", "127.0.0.1")
VDJ_PORT = int(os.environ.get("VDJ_PORT", "8080"))
VDJ_PASSWORD = os.environ.get("VDJ_PASSWORD", "")
FORCE_DEMO = os.environ.get("FESTIVAL_FORCE_DEMO", "") == "1"
NO_AUDIO = os.environ.get("FESTIVAL_NO_AUDIO", "") == "1"
NO_PIP = os.environ.get("FESTIVAL_NO_PIP", "") == "1"

PROTOCOL_VERSION = 3
UPDATE_URL = ("https://raw.githubusercontent.com/GabrielGLF/"
              "festival-simulator/main/bridge/festival_bridge.py")
DEMO_BPM = 126.0
DEMO_CYCLE_BEATS = 96  # ciclo demo: drop em 0 e 64, breakdown 32-48...

DROP_CUE_WORDS = ("drop", "chorus", "refrão", "refrao", "climax", "clímax")
BREAK_CUE_WORDS = ("break", "breakdown", "bridge", "ponte", "vocal")
BUILD_CUE_WORDS = ("build", "buildup", "build-up", "rise", "riser", "subida")


def log(msg):
    print("[%s] %s" % (time.strftime("%H:%M:%S"), msg), flush=True)


def _clamp(v, lo, hi):
    return lo if v < lo else hi if v > hi else v


# ---------------------------------------------------------------------------
# Parsers tolerantes (formato exato de alguns verbos é incerto no PC real)
# Cada parser devolve (ok, valor). ok=False conta p/ capability cache.
# ---------------------------------------------------------------------------
_NUM_RE = re.compile(r"[-+]?\d+(?:[.,]\d+)?")


def parse_float(text):
    if text is None:
        return (False, None)
    m = _NUM_RE.search(str(text).strip())
    if not m:
        return (False, None)
    try:
        return (True, float(m.group(0).replace(",", ".")))
    except ValueError:
        return (False, None)


def parse_bool(text):
    t = str(text).strip().lower() if text is not None else ""
    if t in ("true", "1", "on", "yes"):
        return (True, True)
    if t in ("false", "0", "off", "no"):
        return (True, False)
    return (False, None)


def parse_text(text):
    # Texto vazio é resposta válida (ex.: cue sem nome, sem título).
    if text is None:
        return (False, None)
    t = str(text).strip().strip('"').strip()
    return (True, t if t else None)


def parse_int(text):
    ok, v = parse_float(text)
    return (ok, int(v) if ok else None)


def parse_normalized(text):
    """Valor 0..1 tolerante: aceita 0..1, porcentagem 0..100 e dB
    negativo (-60..0 -> 0..1), conforme o verbo devolver."""
    ok, v = parse_float(text)
    if not ok:
        return (False, None)
    if v < 0.0:                      # provavelmente dB
        v = 1.0 + v / 60.0
    elif v > 1.0:                    # provavelmente porcentagem
        v = v / 100.0
    return (True, _clamp(v, 0.0, 1.0))


def parse_time_s(text):
    """get_time devolve ms (doc Atomix); aceita também 'mm:ss' e
    segundos puros pequenos demais para serem ms de uma música."""
    if text is None:
        return (False, None)
    t = str(text).strip()
    if ":" in t:
        parts = t.split(":")
        try:
            secs = 0.0
            for p in parts:
                secs = secs * 60.0 + float(p.replace(",", "."))
            return (True, secs)
        except ValueError:
            return (False, None)
    ok, v = parse_float(t)
    if not ok or v < 0:
        return (False, None)
    # ms é o documentado; valor < 3600 sem fração grande é ambíguo,
    # mas uma música tem >3,6 s, então tratamos como ms mesmo assim
    # quando v >= 1000; abaixo disso, segundos.
    return (True, v / 1000.0 if v >= 1000.0 else v)


def parse_song_pos(text):
    ok, v = parse_float(text)
    if not ok:
        return (False, None)
    if v > 1.0:
        v = v / 100.0
    return (True, _clamp(v, 0.0, 1.0))


# ---------------------------------------------------------------------------
# Capability cache: verbo que falha/parse inválido 3x seguidas é
# desligado na sessão (campo vira null). Falha de CONEXÃO não conta —
# só resposta HTTP recebida com conteúdo que não parseia / status ruim.
# ---------------------------------------------------------------------------
class CapabilityCache:
    def __init__(self, max_failures=3):
        self.max_failures = max_failures
        self._fails = {}
        self._disabled = set()
        self._lock = threading.Lock()

    @staticmethod
    def key_for(script):
        # "deck 1 cue_pos 3 beats" -> "deck # cue_pos # beats";
        # next/current do get_song_event são o mesmo verbo/formato
        key = re.sub(r"\d+", "#", script.strip().lower())
        return re.sub(r"\b(next|current)\b", "#", key)

    def is_disabled(self, script):
        with self._lock:
            return self.key_for(script) in self._disabled

    def record(self, script, ok):
        """Registra sucesso/falha; devolve True se acabou de desativar."""
        key = self.key_for(script)
        with self._lock:
            if ok:
                self._fails[key] = 0
                return False
            self._fails[key] = self._fails.get(key, 0) + 1
            if self._fails[key] >= self.max_failures \
                    and key not in self._disabled:
                self._disabled.add(key)
                return True
            return False

    def disabled_list(self):
        with self._lock:
            return sorted(self._disabled)


CAPABILITIES = CapabilityCache()


# ---------------------------------------------------------------------------
# Tendência de energia: inclinação (regressão) dos últimos ~3 s,
# normalizada para -1..1 (1 = subindo ~18 pontos de energia/segundo).
# ---------------------------------------------------------------------------
class EnergyTrend:
    def __init__(self, window_s=3.0):
        self.window_s = window_s
        self._hist = []

    def update(self, now, energy):
        self._hist.append((now, energy))
        cutoff = now - self.window_s
        while self._hist and self._hist[0][0] < cutoff:
            self._hist.pop(0)
        n = len(self._hist)
        if n < 4:
            return 0.0
        span = self._hist[-1][0] - self._hist[0][0]
        if span < 0.8:
            return 0.0
        mt = sum(t for t, _ in self._hist) / n
        me = sum(e for _, e in self._hist) / n
        num = sum((t - mt) * (e - me) for t, e in self._hist)
        den = sum((t - mt) ** 2 for t, _ in self._hist)
        if den <= 0:
            return 0.0
        slope = num / den  # pontos de energia por segundo
        return _clamp(slope / 18.0, -1.0, 1.0)


# ---------------------------------------------------------------------------
# Silêncio com histerese (v3) — classe pura, testável.
#
# Entrada: nível absoluto-ish 0..1 (RMS do áudio normalizado, overall do
# espectro, master_level; a fusão combina pelo MÍNIMO das fontes reais
# presentes — se qualquer fonte real diz "nada soando", é silêncio) e
# onset de kick 0..1. Limiares adaptativos ao pico recente do nível
# (decai em ~25 s), com pisos absolutos: assim a escala real do
# espectro/VU no PC não precisa ser perfeita.
#   entra: nível <= max(0,03, 7% do pico) sustentado por >= 0,45 beat
#          (pausa de groove entre kicks não pisca);
#   sai:   primeiro nível >= max(0,08, 16% do pico) ou onset de kick
#          >= 0,55, respeitando silêncio mínimo de 0,5 beat — salvo
#          retorno forte (nível >= max(0,22, 40% do pico) ou onset
#          >= 0,85), que sai na hora (drop depois de silêncio curto).
# O evento silence_start carrega beat/timestamp RETROATIVOS ao início
# do trecho quieto; silence_end, ao primeiro instante audível.
# playing=False encerra o silêncio (emite silence_end); nível None
# (sem fonte real, só estimativa) não entra nem sai: sem evidência.
# ---------------------------------------------------------------------------
class SilenceDetector:
    ENTER_BEATS = 0.45
    MIN_BEATS = 0.5

    def __init__(self):
        self.silence = False
        self._peak = 0.0
        self._last_now = None
        self._below_beat = None
        self._below_ts = None
        self._since_beat = None

    def reset(self):
        self.silence = False
        self._below_beat = None
        self._below_ts = None
        self._since_beat = None

    def note_jump(self):
        """Seek/troca de grid: zera o cronômetro de entrada (o estado
        de silêncio em si só sai por nível/onset)."""
        self._below_beat = None
        self._below_ts = None

    def thresholds(self):
        return (_clamp(0.07 * self._peak, 0.03, 0.07),
                _clamp(0.16 * self._peak, 0.08, 0.16),
                _clamp(0.40 * self._peak, 0.22, 0.40))

    def update(self, now, beatpos, playing, level, onset=0.0, bpm=0.0):
        """-> (silence, event_type|None, event_beat, event_ts)"""
        beat_dur = 60.0 / bpm if bpm and bpm > 20 else 0.5
        if self._last_now is not None and now > self._last_now:
            self._peak *= math.exp(-(now - self._last_now) / 25.0)
        self._last_now = now
        if not playing:
            self._below_beat = None
            if self.silence:
                self.silence = False
                self._since_beat = None
                return (False, "silence_end", beatpos, now)
            return (False, None, beatpos, now)
        if level is None:
            self._below_beat = None
            return (self.silence, None, beatpos, now)
        level = _clamp(float(level), 0.0, 1.0)
        onset = _clamp(float(onset or 0.0), 0.0, 1.0)
        self._peak = max(self._peak, level)
        enter, exit_level, strong = self.thresholds()
        if not self.silence:
            if level <= enter:
                if self._below_beat is None or beatpos < self._below_beat:
                    self._below_beat = beatpos
                    self._below_ts = now
                if beatpos - self._below_beat >= self.ENTER_BEATS and \
                        now - self._below_ts >= \
                        self.ENTER_BEATS * beat_dur * 0.8:
                    self.silence = True
                    self._since_beat = self._below_beat
                    ev_beat, ev_ts = self._below_beat, self._below_ts
                    self._below_beat = None
                    return (True, "silence_start", ev_beat, ev_ts)
            else:
                self._below_beat = None
                self._below_ts = None
            return (False, None, beatpos, now)
        # em silêncio: sai no primeiro retorno audível
        held = beatpos - (self._since_beat
                          if self._since_beat is not None else beatpos)
        loud = level >= exit_level or onset >= 0.55
        strong_return = level >= strong or onset >= 0.85
        if loud and (held >= self.MIN_BEATS or strong_return):
            self.silence = False
            self._since_beat = None
            self._below_beat = None
            return (False, "silence_end", beatpos, now)
        return (True, None, beatpos, now)


def combine_silence_level(candidates):
    """Mínimo das fontes reais presentes (None = sem evidência)."""
    vals = [_clamp(float(v), 0.0, 1.0) for v in candidates
            if v is not None]
    return min(vals) if vals else None


# ---------------------------------------------------------------------------
# Envelopes de instrumentos (v3) — classe pura, testável.
#
# Entrada: níveis por banda 0..1 {low, bass, mid, snare, hat} e, quando
# a fonte tem FFT real, fluxos de onset 0..1 {kick, snare, hat}. Sem
# fluxo explícito, o onset é estimado da subida do nível da banda
# (grosseiro de propósito: espectro de 8 bandas e low/mid/high não têm
# onset fino para inventar; snare/hat ainda levam um fator de
# confiança < 1 nessas fontes).
#   kick  = onset grave (fluxo low), ataque instantâneo, release ~0,14 s
#   snare = transitório médio-agudo FORA do kick (gate pelo kick)
#   hat   = agudo: onset fino + componente contínua do nível
#   bass  = grave sustentado (lowpass do nível bass; não pulsa c/ kick)
#   vocal = médios sustentados, atenuados quando o kick está presente
# Limiar de onset adaptativo por faixa: média móvel + desvio dos
# últimos ~3,6 s de fluxo (z-score); warmup curto usa o fluxo direto.
# ---------------------------------------------------------------------------
INSTRUMENTS = ("kick", "snare", "hat", "bass", "vocal")


class InstrumentEnvelopes:
    def __init__(self):
        self.env = {k: 0.0 for k in INSTRUMENTS}
        self._hist = {k: collections.deque(maxlen=180)
                      for k in ("kick", "snare", "hat")}
        self._prev_levels = {}
        self._bass_smooth = 0.0
        self._vocal_smooth = 0.0

    def reset(self):
        self.__init__()

    def _strength(self, key, flux):
        hist = self._hist[key]
        if len(hist) < 12:
            strength = _clamp(flux, 0.0, 1.0)
        else:
            mean = sum(hist) / len(hist)
            var = sum((v - mean) ** 2 for v in hist) / len(hist)
            sd = math.sqrt(var)
            z = (flux - mean) / (sd + 0.03)
            strength = _clamp((z - 0.4) / 2.2, 0.0, 1.0) \
                * _clamp(flux * 1.8, 0.0, 1.0)
        hist.append(flux)
        return strength

    def _flux(self, fluxes, name, levels, level_key, dt):
        if fluxes and fluxes.get(name) is not None:
            return _clamp(float(fluxes[name]), 0.0, 1.0)
        prev = self._prev_levels.get(level_key)
        if prev is None:
            return 0.0
        rise = max(0.0, levels[level_key] - prev)
        return _clamp(rise / max(dt, 0.01) * 0.10, 0.0, 1.0)

    @staticmethod
    def _follow(env, target, dt, tau):
        return max(env * math.exp(-dt / tau), target)

    def update(self, dt, levels, fluxes=None, snare_hat_scale=1.0):
        dt = _clamp(float(dt or 0.02), 0.001, 0.25)
        lv = {k: _clamp(float(levels.get(k) or 0.0), 0.0, 1.0)
              for k in ("low", "bass", "mid", "snare", "hat")}
        kick_flux = self._flux(fluxes, "kick", lv, "low", dt)
        snare_flux = self._flux(fluxes, "snare", lv, "snare", dt)
        hat_flux = self._flux(fluxes, "hat", lv, "hat", dt)
        self._prev_levels = dict(lv)

        kick = self._strength("kick", kick_flux) \
            * _clamp(lv["low"] * 1.8, 0.0, 1.0)
        snare = self._strength("snare", snare_flux) \
            * _clamp(lv["snare"] * 1.8, 0.0, 1.0) \
            * (1.0 - 0.60 * kick) * snare_hat_scale
        hat_onset = self._strength("hat", hat_flux) \
            * _clamp(lv["hat"] * 1.8, 0.0, 1.0) * snare_hat_scale
        hat = max(hat_onset, 0.55 * lv["hat"] * snare_hat_scale)

        # sustentados: ataque rápido/médio, release musical
        a = 1.0 - math.exp(-dt / (0.04 if lv["bass"] > self._bass_smooth
                                   else 0.22))
        self._bass_smooth += (lv["bass"] - self._bass_smooth) * a
        a = 1.0 - math.exp(-dt / (0.12 if lv["mid"] > self._vocal_smooth
                                   else 0.35))
        self._vocal_smooth += (lv["mid"] - self._vocal_smooth) * a

        self.env["kick"] = self._follow(self.env["kick"], kick, dt, 0.14)
        self.env["snare"] = self._follow(self.env["snare"], snare, dt, 0.16)
        self.env["hat"] = self._follow(self.env["hat"], hat, dt, 0.09)
        self.env["bass"] = _clamp(self._bass_smooth, 0.0, 1.0)
        self.env["vocal"] = _clamp(
            self._vocal_smooth * (1.0 - 0.45 * self.env["kick"]), 0.0, 1.0)
        return dict(self.env)


def instrument_levels_from_spectrum(bands):
    """8 bandas do VDJ (índices 1,4,7,10,14,18,23,28 de 32) -> níveis
    aproximados por instrumento. Bandas ausentes valem 0."""
    b = [_clamp(float(v), 0.0, 1.0) if v is not None else 0.0
         for v in (list(bands) + [None] * 8)[:8]]
    return {"low": (b[0] + b[1]) / 2.0, "bass": (b[0] + b[1]) / 2.0,
            "mid": (b[2] + b[3]) / 2.0, "snare": (b[3] + b[4]) / 2.0,
            "hat": (b[5] + b[6] + b[7]) / 3.0}


def instrument_levels_from_bands(low, mid, high):
    """Estimativa honesta a partir de low/mid/high: sem onset fino —
    snare/hat saem do nível médio/agudo com confiança reduzida na
    fusão (snare_hat_scale < 1)."""
    return {"low": low, "bass": low, "mid": mid, "snare": mid,
            "hat": high}


# ---------------------------------------------------------------------------
# Autocalibração de offset (v3) — classe pura, testável.
#
# Para cada onset de kick ouvido no áudio real, erro = fase do grid do
# VDJ naquele instante, enrolada para ±meio beat e convertida em ms.
#   erro > 0: o kick soou DEPOIS do beat do grid (áudio atrasado em
#             relação ao grid) -> a luz deve ATRASAR esse tanto.
#   auto_offset_ms = mediana robusta dos últimos ~16 erros; o cliente
#   SOMA ao offset manual (positivo = atrasar a luz).
# Confiança pela dispersão (IQR): publica offset só com confiança
# >= 0,6 e >= 8 kicks; sem áudio real / sem kicks recentes, null.
# Pressupõe kick no beat do grid (padrão house/techno); kicks fora do
# beat viram dispersão e derrubam a confiança, não um offset errado.
# ---------------------------------------------------------------------------
class AutoCalibrator:
    MAX_SAMPLES = 16
    MIN_SAMPLES = 8
    STALE_S = 20.0

    def __init__(self):
        self._samples = collections.deque(maxlen=self.MAX_SAMPLES)

    def reset(self):
        self._samples.clear()

    def observe_kick(self, kick_ts, beatpos_at_kick, bpm):
        if not bpm or bpm <= 20:
            return
        phase = float(beatpos_at_kick) - math.floor(float(beatpos_at_kick))
        err_beats = phase if phase < 0.5 else phase - 1.0
        if abs(err_beats) > 0.40:
            return  # provável kick fora do beat / falso onset
        err_ms = err_beats * 60000.0 / float(bpm)
        self._samples.append((float(kick_ts), err_ms))

    def snapshot(self, now):
        """-> (auto_offset_ms|None, confidence 0..1)"""
        while self._samples and now - self._samples[0][0] > 45.0:
            self._samples.popleft()
        n = len(self._samples)
        if n == 0 or now - self._samples[-1][0] > self.STALE_S:
            return (None, 0.0)
        errs = sorted(e for _, e in self._samples)
        median = errs[n // 2] if n % 2 else \
            (errs[n // 2 - 1] + errs[n // 2]) / 2.0
        q1 = errs[max(0, (n - 1) // 4)]
        q3 = errs[min(n - 1, (3 * (n - 1)) // 4)]
        iqr = q3 - q1
        base = _clamp(1.0 - iqr / 55.0, 0.0, 1.0)
        confidence = base * (0.55 + 0.45 * min(1.0, n / 16.0))
        if n < self.MIN_SAMPLES:
            confidence = min(confidence, 0.45)
        if confidence < 0.6:
            return (None, round(confidence, 3))
        return (round(median, 1), round(confidence, 3))


# ---------------------------------------------------------------------------
# Deck audível: tocando ponderado por get_volume (volume+crossfader já
# aplicados), com histerese — desafiante precisa estar bem mais alto
# por um tempo sustentado para roubar; sem ping-pong em transição.
# Classe pura, testável.
# ---------------------------------------------------------------------------
class AudibleDeckSelector:
    def __init__(self, margin=0.12, sustain_s=1.2):
        self.current = None
        self.margin = margin
        self.sustain_s = sustain_s
        self._candidate = None
        self._candidate_since = 0.0

    @staticmethod
    def _score(info, hint, deck):
        if not info or not info.get("playing"):
            return 0.0
        vol = info.get("volume")
        score = 0.6 if vol is None else _clamp(float(vol), 0.0, 1.0)
        if hint == deck:
            score += 0.03
        return score

    def update(self, now, decks, active_hint=None):
        """decks: {1: {playing, volume}, 2: {...}} -> deck audível ou
        o último conhecido (se nada toca) ou None."""
        scores = {d: self._score(decks.get(d), active_hint, d)
                  for d in (1, 2)}
        playing = [d for d in (1, 2) if scores[d] > 0.0]
        if not playing:
            self._candidate = None
            return self.current
        if self.current not in playing:
            # atual parou (ou nenhum): troca imediata p/ quem toca
            self.current = max(playing, key=lambda d: scores[d])
            self._candidate = None
            return self.current
        other = 2 if self.current == 1 else 1
        if other in playing and scores[other] > scores[self.current] \
                + self.margin:
            if self._candidate != other:
                self._candidate = other
                self._candidate_since = now
            # atual praticamente mudo: troca rápida; senão, sustentado
            needed = 0.3 if scores[self.current] < 0.05 else self.sustain_s
            if now - self._candidate_since >= needed:
                self.current = other
                self._candidate = None
        else:
            self._candidate = None
        return self.current


# ---------------------------------------------------------------------------
# Máquina de estados musical — classe PURA (sem I/O), testável com
# relógio/beat sintéticos. Ver tools/test_music_engine.py.
#
# Entrada (sample dict):
#   now, playing, bpm, beatpos (float contínuo no grid),
#   energy (0..100 suavizada), low/mid/high (0..1), trend (-1..1),
#   filter/eq_low (0..1 ou None), cues [{pos, name}] em beats,
#   next_cue_name, beats_to_next_cue (cue_countdown, ou None),
#   song_event_current_volume, song_event_next_volume (0..1 ou None),
#   deck, track_key (mudança gera evento + reset de rastreio),
#   silence_level (0..1 ou None), silence_onset (kick 0..1),
#   analysis_next_drop_beat (previsão da análise ou None)
#
# Regras:
#   * DROP/IDLE entram na hora; demais transições são quantizadas no
#     compasso (bar = 4 beats), com histerese e tempo mínimo por
#     estado; trocas fracas entre LOW/GROOVE/HIGH esperam a frase
#     (16 beats) ou persistência longa.
#   * DROP antecipado: cue nomeado drop/chorus/refrão à frente arma
#     (drop_armed/beats_to_drop); ao cruzar o beat exato do cue,
#     dispara DROP + drop_impact com timestamp interpolado no beat.
#   * DROP por impacto: grave no downbeat muito acima da média dos
#     graves nos beats do compasso anterior => DROP naquele downbeat
#     (timestamp retroativo ao downbeat), com cooldown.
#   * BUILDUP: trend positivo + (filter highpass abrindo, eq_low
#     cortado, cue de drop próximo ou próximo evento da música mais
#     alto que o atual).
# ---------------------------------------------------------------------------
class MusicStateMachine:
    STATES = ("IDLE", "BREAKDOWN", "LOW_ENERGY", "GROOVE",
              "BUILDUP", "DROP", "HIGH_ENERGY")
    MIN_BEATS = {"BREAKDOWN": 8.0, "LOW_ENERGY": 4.0, "GROOVE": 4.0,
                 "BUILDUP": 4.0, "HIGH_ENERGY": 4.0, "DROP": 8.0,
                 "IDLE": 0.0}

    def __init__(self):
        self.state = "IDLE"
        self.events = []          # recentes, com seq monotônico
        self.event_seq = 0
        self.drop_armed = False
        self.beats_to_drop = None
        self.next_cue_name = None
        self.beats_to_next_cue = None
        self.silence = False
        self._silence_detector = SilenceDetector()
        self._reset_tracking()
        self._deck = None
        self._track_key = None

    def _reset_tracking(self):
        self._prev_beatpos = None
        self._prev_now = None
        self._state_since_beat = None
        self._desired = None
        self._desired_since_beat = None
        self._last_drop_beat = -1e9
        self._drop_beat = None
        self._drop_pulse_until = 0.0
        self._beat_lows = {}      # beat inteiro -> low amostrado no beat
        self._pending_downbeat = None
        self._filter_hist = []    # (beatpos, filter)
        self._prev_countdown = None
        self._prev_countdown_name = None
        self._prev_countdown_beatpos = None
        self._prev_countdown_now = None
        self._was_high_recently_beat = -1e9
        self.drop_armed = False
        self.beats_to_drop = None

    def reset(self):
        """Troca de fonte: volta p/ IDLE sem zerar seq/eventos."""
        self.state = "IDLE"
        self.silence = False
        self._silence_detector.reset()
        self._reset_tracking()
        self._deck = None
        self._track_key = None

    # -- eventos ------------------------------------------------------
    def _emit(self, ev_type, beat, ts):
        self.event_seq += 1
        self.events.append({"seq": self.event_seq, "type": ev_type,
                            "beat": round(float(beat), 3),
                            "timestamp": round(float(ts), 4)})
        if len(self.events) > 256:
            self.events = self.events[-256:]

    def recent_events(self):
        # Retém os importantes mesmo com beat/bar/phrase frequentes.
        routine = [e for e in self.events
                   if e["type"] in ("beat", "bar", "phrase")][-12:]
        important = [e for e in self.events
                     if e["type"] not in ("beat", "bar", "phrase")][-12:]
        merged = sorted(routine + important, key=lambda e: e["seq"])
        return [dict(e) for e in merged]

    # -- drop ---------------------------------------------------------
    def _fire_drop(self, beat, ts, bpm):
        if beat - self._last_drop_beat < 8.0:
            return False
        self._last_drop_beat = beat
        self._drop_beat = beat
        beat_dur = 60.0 / bpm if bpm and bpm > 20 else 0.5
        self._drop_pulse_until = ts + max(0.6, beat_dur)
        self.state = "DROP"
        self._state_since_beat = beat
        self._desired = None
        self._pending_downbeat = None
        self._emit("drop_impact", beat, ts)
        return True

    @staticmethod
    def _cue_kind(name):
        if not name:
            return None
        n = str(name).lower()
        if any(w in n for w in DROP_CUE_WORDS):
            return "drop"
        if any(w in n for w in BREAK_CUE_WORDS):
            return "break"
        if any(w in n for w in BUILD_CUE_WORDS):
            return "build"
        return None

    # -- update -------------------------------------------------------
    def update(self, s):
        now = float(s.get("now", 0.0))
        playing = bool(s.get("playing"))
        bpm = float(s.get("bpm") or 0.0)
        beatpos = float(s.get("beatpos") or 0.0)
        energy = _clamp(float(s.get("energy") or 0.0), 0.0, 100.0)
        low = _clamp(float(s.get("low") or 0.0), 0.0, 1.0)
        mid = _clamp(float(s.get("mid") or 0.0), 0.0, 1.0)
        trend = _clamp(float(s.get("trend") or 0.0), -1.0, 1.0)
        filt = s.get("filter")
        eq_low = s.get("eq_low")
        cues = sorted([c for c in (s.get("cues") or [])
                       if c.get("pos") is not None],
                      key=lambda c: c["pos"])

        # --- silêncio (v3): histerese + eventos na mesma seq ----------
        self.silence, sil_ev, sil_beat, sil_ts = \
            self._silence_detector.update(
                now, beatpos, playing, s.get("silence_level"),
                onset=s.get("silence_onset") or 0.0, bpm=bpm)
        if sil_ev:
            self._emit(sil_ev, sil_beat, sil_ts)

        if not playing:
            if self.state != "IDLE":
                self.state = "IDLE"
                self._state_since_beat = beatpos
            self.drop_armed = False
            self.beats_to_drop = None
            self._prev_beatpos = beatpos
            self._prev_now = now
            self._pending_downbeat = None
            return self._snapshot(now, beatpos)

        # troca de deck/faixa: evento + não cruzar beats do grid velho
        deck = s.get("deck")
        if deck is not None and self._deck is not None and deck != self._deck:
            self._emit("deck_change", beatpos, now)
            self._prev_beatpos = None
            self._beat_lows = {}
            self._pending_downbeat = None
        if deck is not None:
            self._deck = deck
        track_key = s.get("track_key")
        if track_key and self._track_key and track_key != self._track_key:
            self._emit("track_change", beatpos, now)
            self._prev_beatpos = None
            self._beat_lows = {}
            self._pending_downbeat = None
        if track_key:
            self._track_key = track_key

        prev_bp, prev_now = self._prev_beatpos, self._prev_now
        jumped = prev_bp is not None and (
            beatpos < prev_bp - 0.5 or beatpos - prev_bp > 8.0)
        if jumped:  # seek/loop grande/troca de grid: recomeça rastreio
            prev_bp = None
            self._beat_lows = {}
            self._pending_downbeat = None
            self._silence_detector.note_jump()
            if self.state == "DROP":
                self.state = "GROOVE"
                self._state_since_beat = beatpos

        def ts_at(beat):
            """Timestamp interpolado de quando o grid cruzou `beat`."""
            if prev_bp is None or prev_now is None or beatpos <= prev_bp:
                return now
            frac = (beat - prev_bp) / (beatpos - prev_bp)
            return prev_now + _clamp(frac, 0.0, 1.0) * (now - prev_now)

        crossed_bar_beat = None
        if prev_bp is not None and beatpos > prev_bp:
            b = math.floor(prev_bp) + 1
            while b <= math.floor(beatpos):
                self._emit("beat", b, ts_at(b))
                self._beat_lows[b] = low
                if b % 4 == 0:
                    self._emit("bar", b, ts_at(b))
                    crossed_bar_beat = b
                    prev_lows = [self._beat_lows[k]
                                 for k in range(b - 4, b)
                                 if k in self._beat_lows]
                    if len(prev_lows) >= 3:
                        self._pending_downbeat = {
                            "beat": b, "ts": ts_at(b),
                            "prev_low_avg": sum(prev_lows) / len(prev_lows),
                            "max_low": low}
                if b % 16 == 0:
                    self._emit("phrase", b, ts_at(b))
                b += 1
            # poda beat_lows velhos
            for k in [k for k in self._beat_lows if k < beatpos - 16]:
                del self._beat_lows[k]

        # --- cues: armar drop / disparar no beat exato ----------------
        future = [c for c in cues if c["pos"] > beatpos + 0.001]
        drop_cues = [c for c in future if self._cue_kind(c.get("name"))
                     == "drop"]
        countdown = s.get("beats_to_next_cue")
        countdown_name = s.get("next_cue_name")
        self.beats_to_drop = None
        if drop_cues:
            self.beats_to_drop = drop_cues[0]["pos"] - beatpos
        elif countdown is not None and \
                self._cue_kind(countdown_name) == "drop":
            self.beats_to_drop = float(countdown)
        # análise da faixa (v3) como evidência: só sem cue nomeado de
        # drop — cue nomeado sempre manda sobre a previsão
        analysis_drop_beat = s.get("analysis_next_drop_beat")
        has_drop_cue = bool(drop_cues) or (
            countdown is not None
            and self._cue_kind(countdown_name) == "drop") or any(
                self._cue_kind(c.get("name")) == "drop" for c in cues)
        if self.beats_to_drop is None and analysis_drop_beat is not None \
                and float(analysis_drop_beat) > beatpos:
            self.beats_to_drop = float(analysis_drop_beat) - beatpos
        self.drop_armed = self.beats_to_drop is not None \
            and self.beats_to_drop <= 32.0

        if future:
            self.next_cue_name = future[0].get("name")
            self.beats_to_next_cue = future[0]["pos"] - beatpos
        elif countdown is not None:
            self.next_cue_name = countdown_name
            self.beats_to_next_cue = float(countdown)
        else:
            self.next_cue_name = countdown_name
            self.beats_to_next_cue = None

        fired = False
        if prev_bp is not None:
            for c in cues:
                if prev_bp < c["pos"] <= beatpos and \
                        self._cue_kind(c.get("name")) == "drop":
                    fired = self._fire_drop(c["pos"], ts_at(c["pos"]), bpm) \
                        or fired
        # sem cue_pos: countdown de cue "drop" que zera/volta p/ próximo
        if not fired and self._prev_countdown is not None \
                and self._cue_kind(self._prev_countdown_name) == "drop" \
                and self._prev_countdown <= 1.0 \
                and (countdown is None
                     or float(countdown) > self._prev_countdown + 4.0) \
                and energy >= 55.0:
            beat_dur = 60.0 / bpm if bpm > 20 else 0.5
            est_beat = round(self._prev_countdown_beatpos
                             + self._prev_countdown)
            est_ts = self._prev_countdown_now \
                + self._prev_countdown * beat_dur
            fired = self._fire_drop(est_beat, est_ts, bpm)
        # drop previsto pela análise: dispara ao cruzar o beat previsto
        # só sem cue nomeado e com energia confirmando o impacto
        if not fired and not has_drop_cue \
                and analysis_drop_beat is not None \
                and prev_bp is not None \
                and prev_bp < float(analysis_drop_beat) <= beatpos \
                and energy >= 55.0:
            fired = self._fire_drop(float(analysis_drop_beat),
                                    ts_at(float(analysis_drop_beat)), bpm)
        self._prev_countdown = float(countdown) if countdown is not None \
            else None
        self._prev_countdown_name = countdown_name
        self._prev_countdown_beatpos = beatpos
        self._prev_countdown_now = now

        # --- drop por impacto de graves no downbeat -------------------
        pend = self._pending_downbeat
        if pend and not fired:
            pend["max_low"] = max(pend["max_low"], low)
            if beatpos > pend["beat"] + 0.5:
                self._pending_downbeat = None
            elif self.state not in ("DROP", "HIGH_ENERGY") \
                    and energy >= 58.0 and pend["prev_low_avg"] <= 0.55:
                at_beat = self._beat_lows.get(pend["beat"], low)
                if (at_beat >= 0.60
                        and at_beat - pend["prev_low_avg"] >= 0.30) or \
                        (pend["max_low"] >= 0.65
                         and pend["max_low"] - pend["prev_low_avg"] >= 0.38):
                    fired = self._fire_drop(pend["beat"], pend["ts"], bpm)

        # --- indicadores de buildup -----------------------------------
        if filt is not None:
            self._filter_hist.append((beatpos, float(filt)))
            self._filter_hist = [(b, f) for b, f in self._filter_hist
                                 if beatpos - b <= 8.0]
        filter_opening = False
        if filt is not None and float(filt) < 0.48 and self._filter_hist:
            old = self._filter_hist[0][1]
            filter_opening = float(filt) - old > 0.03 or trend > 0.1
        eq_cut = eq_low is not None and float(eq_low) < 0.35
        cur_vol = s.get("song_event_current_volume")
        next_vol = s.get("song_event_next_volume")
        song_rise = cur_vol is not None and next_vol is not None \
            and float(next_vol) > float(cur_vol) + 0.15
        if energy >= 55.0:
            self._was_high_recently_beat = beatpos

        # --- estado desejado (histerese por estado atual) -------------
        desired = self._desired_state(
            energy, low, mid, trend, filter_opening, eq_cut, song_rise,
            beatpos)
        if self.silence and self.state not in ("IDLE", "DROP"):
            # durante o silêncio o estado congela (ex.: BUILDUP segura
            # até o drop); quem apaga a luz é o campo silence
            desired = self.state
        if desired != self._desired:
            self._desired = desired
            self._desired_since_beat = beatpos

        # --- aplicar transição (quantizada no compasso) ---------------
        if not fired and desired != self.state:
            since = self._state_since_beat
            held = beatpos - since if since is not None else 999.0
            min_beats = self.MIN_BEATS.get(self.state, 4.0)
            from_idle = self.state == "IDLE"
            weak_swap = desired in ("LOW_ENERGY", "GROOVE", "HIGH_ENERGY") \
                and self.state in ("LOW_ENERGY", "GROOVE", "HIGH_ENERGY")
            persisted = beatpos - (self._desired_since_beat or beatpos)
            phrase_ok = True
            if weak_swap and not from_idle and crossed_bar_beat is not None:
                # não troca no meio da frase sem evidência forte:
                # salto de 2 níveis (LOW<->HIGH), energia extrema ou
                # persistência de 2 compassos contam como forte
                level = {"LOW_ENERGY": 0, "GROOVE": 1, "HIGH_ENERGY": 2}
                strong = abs(level[desired] - level[self.state]) == 2 \
                    or energy >= 84.0 or energy <= 38.0 or persisted >= 8.0 \
                    or (desired == "GROOVE" and energy <= 66.0)
                phrase_ok = crossed_bar_beat % 16 == 0 or strong
            if held >= min_beats and phrase_ok and \
                    (from_idle or crossed_bar_beat is not None):
                at_beat = beatpos if from_idle else crossed_bar_beat
                at_ts = now if from_idle else ts_at(crossed_bar_beat)
                self.state = desired
                self._state_since_beat = at_beat
                if desired == "BUILDUP":
                    self._emit("buildup_start", at_beat, at_ts)
                elif desired == "BREAKDOWN":
                    self._emit("breakdown_start", at_beat, at_ts)

        self._prev_beatpos = beatpos
        self._prev_now = now
        return self._snapshot(now, beatpos)

    def _desired_state(self, energy, low, mid, trend, filter_opening,
                       eq_cut, song_rise, beatpos):
        cur = self.state
        if cur == "DROP":
            held = beatpos - (self._drop_beat or beatpos)
            if held < self.MIN_BEATS["DROP"]:
                return "DROP"
            return "HIGH_ENERGY" if energy >= 65.0 else "GROOVE"
        if low <= 0.18 and mid >= 0.25 and energy <= 60.0 \
                and trend < 0.10 and not filter_opening:
            return "BREAKDOWN"
        armed_soon = self.drop_armed
        armed_evidence = armed_soon and self.beats_to_drop is not None \
            and self.beats_to_drop <= 24.0 and 40.0 <= energy < 72.0 \
            and trend > -0.05
        buildup_evidence = trend >= 0.15 or filter_opening or eq_cut \
            or song_rise or armed_evidence
        if energy < 85.0 and energy >= 30.0 and buildup_evidence and (
                armed_soon
                or (trend >= 0.30 and (filter_opening or eq_cut or song_rise))):
            return "BUILDUP"
        # breakdown: graves somem com médio presente, ou energia baixa
        # sustentada depois de trecho alto, ou já está e não recuperou
        if cur == "BREAKDOWN" and energy < 48.0 and low < 0.32:
            return "BREAKDOWN"
        if low <= 0.18 and mid >= 0.25 and energy <= 60.0:
            return "BREAKDOWN"
        if energy <= 34.0 and beatpos - self._was_high_recently_beat <= 64.0 \
                and mid >= 0.15:
            return "BREAKDOWN"
        high_enter = 70.0 if cur == "HIGH_ENERGY" else 78.0
        if energy >= high_enter:
            return "HIGH_ENERGY"
        groove_enter = 46.0 if cur == "GROOVE" else \
            48.0 if cur == "HIGH_ENERGY" else 52.0
        if energy >= groove_enter and low >= 0.22:
            return "GROOVE"
        if energy >= groove_enter:
            return "LOW_ENERGY"
        return "LOW_ENERGY"

    def _snapshot(self, now, beatpos):
        return {
            "musical_state": self.state,
            "drop_detected": now < self._drop_pulse_until,
            "drop_armed": bool(self.drop_armed),
            "beats_to_drop": (round(self.beats_to_drop, 3)
                              if self.beats_to_drop is not None else None),
            "next_cue_name": self.next_cue_name,
            "beats_to_next_cue": (round(self.beats_to_next_cue, 3)
                                  if self.beats_to_next_cue is not None
                                  else None),
            "phrase_beat": int(math.floor(beatpos)) % 16,
            "silence": bool(self.silence),
            "events": self.recent_events(),
            "event_seq": self.event_seq,
        }


# ---------------------------------------------------------------------------
# Análise da faixa inteira (v3): drops/silêncios prováveis a partir do
# arquivo local do deck audível. O caminho NUNCA vai no payload (só os
# resultados em beats). Decoder sem dependência nova pesada:
#   WAV  -> módulo `wave` da stdlib (sempre);
#   MP3/FLAC/OGG -> soundfile ou miniaudio SE já estiverem instalados
#   (o Bridge não instala nada por isto); sem decoder, ready=False.
# A análise roda em thread de fundo com cache por (path, mtime, size,
# grid); nunca trava a fusão. Âncora grid<->tempo: beatpos e posição
# (segundos) amostrados juntos; drops são "snapados" no downbeat
# (múltiplo de 4), o que absorve erro pequeno da âncora.
# ---------------------------------------------------------------------------
def _percentile(sorted_vals, frac):
    if not sorted_vals:
        return 0.0
    idx = min(len(sorted_vals) - 1,
              max(0, int(round(frac * (len(sorted_vals) - 1)))))
    return sorted_vals[idx]


def _downsample_mono(samples, rate, target_rate=11025):
    """Média por blocos até ~11 kHz: basta p/ RMS e grave (20-180 Hz)
    e mantém a análise leve. samples: array('f') mono em -1..1."""
    factor = max(1, int(round(rate / float(target_rate))))
    if factor == 1:
        return samples, rate
    out = array.array("f")
    n = len(samples)
    for i in range(0, n - factor + 1, factor):
        out.append(sum(samples[i:i + factor]) / factor)
    return out, rate // factor


def _decode_wav(path):
    with wave.open(path, "rb") as wf:
        channels = max(1, wf.getnchannels())
        width = wf.getsampwidth()
        rate = wf.getframerate()
        total = wf.getnframes()
        mono = array.array("f")
        # teto de 20 min: faixa maior é analisada até aqui
        remaining = min(total, rate * 1200)
        while remaining > 0:
            frames = wf.readframes(min(65536, remaining))
            if not frames:
                break
            got = len(frames) // (width * channels)
            remaining -= got
            if width == 2:
                vals = array.array("h")
                vals.frombytes(frames[:got * channels * 2])
                if sys.byteorder == "big":
                    vals.byteswap()
                scale = 1.0 / 32768.0
                if channels == 1:
                    mono.extend(v * scale for v in vals)
                else:
                    mono.extend(
                        sum(vals[i:i + channels]) / channels * scale
                        for i in range(0, len(vals), channels))
            elif width == 1:
                scale = 1.0 / 128.0
                for i in range(0, got * channels, channels):
                    mono.append((sum(frames[i:i + channels]) / channels
                                 - 128) * scale)
            elif width == 4:
                vals = array.array("i")
                vals.frombytes(frames[:got * channels * 4])
                if sys.byteorder == "big":
                    vals.byteswap()
                scale = 1.0 / 2147483648.0
                mono.extend(
                    sum(vals[i:i + channels]) / channels * scale
                    for i in range(0, len(vals), channels))
            elif width == 3:
                scale = 1.0 / 8388608.0
                step = 3 * channels
                for i in range(0, got * step, step):
                    acc = 0
                    for c in range(channels):
                        j = i + c * 3
                        acc += int.from_bytes(frames[j:j + 3], "little",
                                              signed=True)
                    mono.append(acc / channels * scale)
            else:
                return (None, None, "wav: sample width %d" % width)
    if not mono or rate <= 0:
        return (None, None, "wav vazio")
    samples, rate = _downsample_mono(mono, rate)
    return (samples, rate, "wave (stdlib)")


def decode_audio_file(path):
    """-> (samples array('f') mono ~11 kHz, rate, decoder) ou
    (None, None, motivo). Nunca levanta."""
    if not path or not os.path.isfile(path):
        return (None, None, "arquivo não encontrado")
    ext = os.path.splitext(path)[1].lower()
    if ext == ".wav":
        try:
            return _decode_wav(path)
        except Exception as exc:
            return (None, None, "wav ilegível: %s" % exc)
    # formatos comprimidos: só se um decoder já estiver instalado
    try:
        import soundfile  # opcional, não instalado pelo Bridge
        data, rate = soundfile.read(path, always_2d=True)
        mono = array.array("f", (float(sum(row) / len(row))
                                 for row in data[:rate * 1200]))
        samples, rate = _downsample_mono(mono, int(rate))
        return (samples, rate, "soundfile")
    except ImportError:
        pass
    except Exception as exc:
        return (None, None, "soundfile falhou: %s" % exc)
    try:
        import miniaudio  # opcional, não instalado pelo Bridge
        decoded = miniaudio.decode_file(path)
        raw = array.array("f")
        raw.frombytes(decoded.samples.tobytes())
        channels = max(1, decoded.nchannels)
        if channels > 1:
            raw = array.array(
                "f", (sum(raw[i:i + channels]) / channels
                      for i in range(0, len(raw), channels)))
        samples, rate = _downsample_mono(raw, int(decoded.sample_rate))
        return (samples, rate, "miniaudio")
    except ImportError:
        return (None, None,
                "sem decoder p/ %s (instale soundfile ou miniaudio; "
                "WAV funciona sem nada)" % (ext or "formato"))
    except Exception as exc:
        return (None, None, "miniaudio falhou: %s" % exc)


def analyze_samples(samples, rate, bpm, anchor_beat, anchor_time_s):
    """Energia por compasso no grid conhecido -> drops/silêncios
    prováveis em beats do grid. Função pura (samples mono -1..1).
    Grave (20-180 Hz) via FFT quando numpy existe; sem numpy, o
    "grave" é o RMS total (documentado, menos preciso)."""
    result = {"ready": False, "drops": [], "silences": [],
              "duration_s": 0.0, "low_estimated": True}
    if not samples or not rate or not bpm or bpm <= 20:
        return result
    beat_dur = 60.0 / float(bpm)
    duration_s = len(samples) / float(rate)
    result["duration_s"] = round(duration_s, 2)
    hop = max(64, int(rate * beat_dur / 4.0))  # 4 frames por beat
    n_frames = len(samples) // hop
    if n_frames < 16:
        return result
    frame_beats = [anchor_beat + ((i * hop / float(rate))
                                  - anchor_time_s) / beat_dur
                   for i in range(n_frames)]
    rms = []
    low = []
    try:
        import numpy as np
        arr = np.frombuffer(samples.tobytes(), dtype=np.float32)
        blocks = arr[:n_frames * hop].reshape(n_frames, hop)
        rms = [float(v) for v in np.sqrt(np.mean(blocks ** 2, axis=1))]
        # grave por FFT em janelas de 1024 centradas no frame
        win = 1024
        freqs = np.fft.rfftfreq(win, d=1.0 / rate)
        mask = (freqs >= 20) & (freqs < 180)
        padded = np.concatenate([np.zeros(win // 2, dtype=np.float32),
                                 arr, np.zeros(win // 2, dtype=np.float32)])
        window = np.hanning(win).astype(np.float32)
        for i in range(n_frames):
            start = i * hop
            seg = padded[start:start + win]
            if len(seg) < win:
                seg = np.pad(seg, (0, win - len(seg)))
            spec = np.abs(np.fft.rfft(seg * window))
            low.append(float(np.sqrt(np.mean(spec[mask] ** 2)))
                       if mask.any() else 0.0)
        # normaliza o grave p/ escala comparável ao RMS (p90 -> p90)
        p90_rms = _percentile(sorted(rms), 0.90) or 1e-9
        p90_low = _percentile(sorted(low), 0.90) or 1e-9
        low = [v * p90_rms / p90_low for v in low]
        result["low_estimated"] = False
    except ImportError:
        for i in range(n_frames):
            seg = samples[i * hop:(i + 1) * hop:4]  # stride: rápido
            rms.append(math.sqrt(sum(v * v for v in seg)
                                 / max(1, len(seg))))
        low = list(rms)

    p90_rms = _percentile(sorted(rms), 0.90)
    p90_low = _percentile(sorted(low), 0.90)
    if p90_rms < 0.01:
        return result  # faixa praticamente muda: nada a prever

    # --- silêncios: RMS muito baixo sustentado >= 1 beat ------------
    silence_thr = max(0.012, 0.07 * p90_rms)
    silences = []
    run_start = None
    for i in range(n_frames + 1):
        quiet = i < n_frames and rms[i] < silence_thr
        if quiet and run_start is None:
            run_start = i
        elif not quiet and run_start is not None:
            if i - run_start >= 4:  # >= 1 beat
                silences.append({
                    "start_beat": round(frame_beats[run_start], 3),
                    "end_beat": round(frame_beats[i - 1]
                                      + beat_dur / 4.0 / beat_dur, 3)})
            run_start = None
    result["silences"] = silences

    # --- drops: salto de grave/energia num downbeat ------------------
    bars = {}
    for i in range(n_frames):
        bar = int(math.floor(frame_beats[i] / 4.0))
        acc = bars.setdefault(bar, [0.0, 0.0, 0])
        acc[0] += low[i]
        acc[1] += rms[i]
        acc[2] += 1
    bar_low = {b: v[0] / v[2] for b, v in bars.items() if v[2] >= 8}
    bar_rms = {b: v[1] / v[2] for b, v in bars.items() if v[2] >= 8}
    drops = []
    for bar in sorted(bar_low):
        prev = bar - 1
        if prev not in bar_low:
            continue
        cur_low, prev_low = bar_low[bar], bar_low[prev]
        ratio = cur_low / max(prev_low, 1e-6)
        if prev_low <= 0.45 * p90_low and cur_low >= 0.62 * p90_low \
                and cur_low - prev_low >= 0.30 * p90_low \
                and ratio >= 1.7 and bar_rms[bar] >= 0.5 * p90_rms:
            drops.append({"beat": float(bar * 4),
                          "strength": round(ratio, 2)})
    merged = []
    for d in drops:
        if merged and d["beat"] - merged[-1]["beat"] < 8.0:
            if d["strength"] > merged[-1]["strength"]:
                merged[-1] = d
        else:
            merged.append(d)
    result["drops"] = merged
    result["ready"] = True
    return result


def analysis_payload(result, beatpos):
    """Resultado da análise + beat atual -> bloco `analysis` do
    payload v3 (+ força do próximo drop, uso interno da fusão)."""
    empty = {"ready": False, "beats_to_drop": None,
             "beats_to_silence": None, "next_drop_beat": None}
    if not result or not result.get("ready"):
        return empty, None
    next_drop = None
    strength = None
    for d in result.get("drops") or []:
        # mantém o drop visível até 0,5 beat depois de cruzar, p/ a
        # máquina de estados enxergar o cruzamento e disparar
        if d["beat"] > beatpos - 0.5:
            next_drop = d["beat"]
            strength = d.get("strength")
            break
    beats_to_silence = None
    for seg in result.get("silences") or []:
        if seg["start_beat"] > beatpos + 0.25:
            beats_to_silence = seg["start_beat"] - beatpos
            break
        if seg["start_beat"] <= beatpos < seg["end_beat"]:
            beats_to_silence = 0.0
            break
    payload = {
        "ready": True,
        "beats_to_drop": (round(max(0.0, next_drop - beatpos), 3)
                          if next_drop is not None else None),
        "beats_to_silence": (round(beats_to_silence, 3)
                             if beats_to_silence is not None else None),
        "next_drop_beat": next_drop,
    }
    return payload, strength


class TrackAnalyzer:
    """Cache + thread de fundo. request() nunca bloqueia; o resultado
    só vale p/ a chave (arquivo+grid) mais recente pedida."""

    def __init__(self):
        self._lock = threading.Lock()
        self._cache = {}
        self._pending = set()
        self._current_key = None
        self._result = None
        self.last_reason = None

    def request(self, path, bpm, anchor_beat, anchor_time_s):
        if not path or not bpm or bpm <= 20:
            return
        try:
            st = os.stat(path)
        except OSError:
            return
        grid_offset = anchor_beat - anchor_time_s * bpm / 60.0
        key = (path, int(st.st_mtime), st.st_size, round(float(bpm), 1),
               round(grid_offset * 4) / 4.0)  # âncora a 1/4 de beat
        with self._lock:
            if key == self._current_key and \
                    (self._result is not None or key in self._pending):
                return
            self._current_key = key
            if key in self._cache:
                self._result = self._cache[key]
                return
            self._result = None
            if key in self._pending:
                return
            self._pending.add(key)
        threading.Thread(
            target=self._run, name="track-analysis", daemon=True,
            args=(key, path, float(bpm), float(anchor_beat),
                  float(anchor_time_s))).start()

    def _run(self, key, path, bpm, anchor_beat, anchor_time_s):
        result = {"ready": False, "drops": [], "silences": []}
        try:
            samples, rate, decoder = decode_audio_file(path)
            if samples is None:
                self.last_reason = decoder
                log("Análise da faixa indisponível: %s." % decoder)
            else:
                result = analyze_samples(samples, rate, bpm,
                                         anchor_beat, anchor_time_s)
                result["decoder"] = decoder
                if result.get("ready"):
                    log("Análise da faixa pronta (%s): %d drop(s) e "
                        "%d silêncio(s) prováveis."
                        % (decoder, len(result["drops"]),
                           len(result["silences"])))
        except Exception as exc:  # análise nunca derruba o Bridge
            self.last_reason = str(exc)
            log("Análise da faixa falhou (%s); seguindo sem ela." % exc)
        with self._lock:
            self._pending.discard(key)
            self._cache[key] = result
            while len(self._cache) > 8:
                self._cache.pop(next(iter(self._cache)))
            if key == self._current_key:
                self._result = result

    def current_result(self):
        with self._lock:
            return self._result


# ---------------------------------------------------------------------------
# Estado compartilhado (escrito pelas threads de fonte, lido pelo HTTP)
# ---------------------------------------------------------------------------
def _deck_defaults():
    return {
        "beatpos": None, "beat_ts": 0.0, "playing": False,
        "play_query": None, "last_change": 0.0, "bpm": 0.0,
        "volume": None, "eq_low": None, "eq_mid": None, "eq_high": None,
        "filter": None, "title": None, "artist": None,
        "position_s": None, "remain_s": None, "total_s": None,
        "song_pos": None, "next_cue_name": None, "beats_to_next_cue": None,
        "cues": [], "song_event_current_volume": None,
        "song_event_next_volume": None,
        # interno p/ análise da faixa — NUNCA vai no payload
        "filepath": None, "position_ts": 0.0,
    }


class MusicState:
    def __init__(self):
        self.lock = threading.Lock()
        self.data = {
            # --- v1 (mantidos) ---
            "protocol_version": PROTOCOL_VERSION,
            "type": "music_update",
            "timestamp": 0.0,
            "source": "demo",
            "playing": False,
            "bpm": 0.0,
            "beat_phase": 0.0,
            "beat_number": 0,
            "beat_detected": False,
            "low_energy": 0.0,
            "mid_energy": 0.0,
            "high_energy": 0.0,
            "overall_energy": 0.0,
            "festival_energy": 0.0,
            "musical_state": "IDLE",
            "drop_detected": False,
            "energy_estimated": True,
            "deck": None,
            "source_timestamp": 0.0,
            "beat_age_ms": 0.0,
            # --- v2 (aditivo) ---
            "signal_quality": "demo",
            "track_title": None,
            "track_artist": None,
            "position_s": None,
            "remain_s": None,
            "total_s": None,
            "song_pos": None,
            "crossfader": None,
            "deck_volume": None,
            "master_level": None,
            "eq_low": None,
            "eq_mid": None,
            "eq_high": None,
            "filter": None,
            "next_cue_name": None,
            "beats_to_next_cue": None,
            "beats_to_drop": None,
            "drop_armed": False,
            "energy_trend": 0.0,
            "phrase_beat": 0,
            "events": [],
            "event_seq": 0,
            # --- v3 (aditivo) ---
            "silence": False,
            "instruments": {k: 0.0 for k in INSTRUMENTS},
            "hand": {"filter": None, "eq_low": None, "eq_mid": None,
                     "eq_high": None, "crossfader": None,
                     "deck_volume": None},
            "auto_offset_ms": None,
            "auto_offset_confidence": 0.0,
            "analysis": {"ready": False, "beats_to_drop": None,
                         "beats_to_silence": None,
                         "next_drop_beat": None},
        }
        self.vdj = {
            "connected": False, "last_success": 0.0, "audible_deck": None,
            "active_hint": None, "crossfader": None, "master_level": None,
            "spectrum": [None] * 8, "spectrum_at": 0.0,
            "decks": {1: _deck_defaults(), 2: _deck_defaults()},
        }
        self.audio = {"available": False, "signal": False, "low": 0.0,
                      "mid": 0.0, "high": 0.0, "overall": 0.0, "rms": 0.0,
                      "flux": 0.0, "bpm": 0.0, "beat_phase": 0.0,
                      "beat_number": 0, "last_kick_ts": 0.0,
                      "updated_at": 0.0,
                      # bandas finas p/ instrumentos (FFT real)
                      "fine_levels": {"low": 0.0, "bass": 0.0, "mid": 0.0,
                                      "snare": 0.0, "hat": 0.0},
                      "fine_fluxes": {"kick": 0.0, "snare": 0.0,
                                      "hat": 0.0}}
        self.demo = {"beatpos": 0.0, "beat_phase": 0.0, "beat_number": 0,
                     "low": 0.0, "mid": 0.0, "high": 0.0, "overall": 0.0,
                     "filter": None, "cues": [], "updated_at": 0.0}
        self.queries_total = 0
        self.metadata_refresh = threading.Event()

    def snapshot(self):
        with self.lock:
            return copy.deepcopy(self.data)


STATE = MusicState()


# ---------------------------------------------------------------------------
# Cliente VirtualDJ: conexão HTTP persistente (keep-alive) por thread,
# reconexão automática, timeouts curtos. Orçamento total de queries:
#   rápida 30 Hz x2 beatpos = 60/s
#   média rotativa ~48/s (espectro 8 bandas a 4 Hz cada = 32/s;
#     volume/crossfader/VU a 2 Hz cada = 8/s; EQ/filter a 2 Hz = 8/s)
#   lenta ~6/s + metadados ~2/s  =>  total ~115 req/s no pior caso.
# Com áudio WASAPI ativo, o espectro cai para 1 Hz/banda (~90 req/s).
# ---------------------------------------------------------------------------
class VdjUnavailable(Exception):
    pass


class VdjClient:
    def __init__(self, timeout=0.35):
        self.timeout = timeout
        self._conn = None

    def _close(self):
        if self._conn is not None:
            try:
                self._conn.close()
            except Exception:
                pass
            self._conn = None

    def query_raw(self, script):
        """Devolve (texto, ts_ponto_médio). Levanta VdjUnavailable em
        falha de conexão; status HTTP ruim devolve (None, ts)."""
        path = "/query?" + urllib.parse.urlencode({"script": script})
        headers = {"Connection": "keep-alive"}
        if VDJ_PASSWORD:
            headers["Authorization"] = "Bearer " + VDJ_PASSWORD
        t0 = time.time()
        try:
            if self._conn is None:
                self._conn = http.client.HTTPConnection(
                    VDJ_HOST, VDJ_PORT, timeout=self.timeout)
            self._conn.request("GET", path, headers=headers)
            resp = self._conn.getresponse()
            body = resp.read().decode("utf-8", errors="replace").strip()
            status = resp.status
            if resp.will_close:
                self._close()
        except Exception as exc:
            self._close()
            raise VdjUnavailable(str(exc))
        read_ts = (t0 + time.time()) / 2.0  # ponto médio (como na v1)
        with STATE.lock:
            STATE.queries_total += 1
            STATE.vdj["last_success"] = time.time()
            STATE.vdj["connected"] = True
        if status != 200:
            return (None, read_ts)
        return (body, read_ts)

    def query(self, script, parser):
        """Query com capability cache. Devolve (valor|None, read_ts).
        Levanta VdjUnavailable só em falha de conexão."""
        if CAPABILITIES.is_disabled(script):
            return (None, time.time())
        body, read_ts = self.query_raw(script)
        if body is None:
            ok, value = False, None
        else:
            ok, value = parser(body)
        if CAPABILITIES.record(script, ok):
            log("VirtualDJ: verbo '%s' não respondeu como esperado 3x; "
                "desligado nesta sessão (campo fica vazio)."
                % CapabilityCache.key_for(script))
        return (value if ok else None, read_ts)


def _vdj_alive():
    with STATE.lock:
        return time.time() - STATE.vdj["last_success"] < 5.0


def _audible_deck():
    with STATE.lock:
        return STATE.vdj["audible_deck"] or 1


# --- thread rápida: só beatpos dos decks 1/2 a ~30 Hz -------------------
def vdj_fast_thread():
    client = VdjClient(timeout=0.25)
    was_connected = False
    last_beatpos = {1: None, 2: None}
    period = 1.0 / 30.0
    while True:
        if FORCE_DEMO:
            time.sleep(0.5)
            continue
        cycle_start = time.time()
        try:
            for deck in (1, 2):
                beatpos, read_ts = client.query(
                    "deck %d get_beatpos" % deck, parse_float)
                with STATE.lock:
                    d = STATE.vdj["decks"][deck]
                    if beatpos is not None:
                        prev = last_beatpos[deck]
                        if prev is None or abs(beatpos - prev) > 0.001:
                            d["last_change"] = read_ts
                        advancing = prev is not None \
                            and 0.005 < beatpos - prev < 4.0
                        d["beatpos"] = beatpos
                        d["beat_ts"] = read_ts
                        # tocando = beatpos avançando; parado >350 ms
                        # confirma pausa (inferência, como na v1)
                        if advancing:
                            d["playing"] = True
                        elif read_ts - d["last_change"] > 0.35:
                            d["playing"] = False
                        last_beatpos[deck] = beatpos
            if not was_connected:
                log("VirtualDJ conectado (NetworkControlPlugin %s:%d)."
                    % (VDJ_HOST, VDJ_PORT))
                was_connected = True
            elapsed = time.time() - cycle_start
            time.sleep(max(0.0, period - elapsed))
        except VdjUnavailable:
            if was_connected:
                log("VirtualDJ desconectou; tentando reconectar em "
                    "segundo plano.")
                was_connected = False
            with STATE.lock:
                STATE.vdj["connected"] = False
                for d in STATE.vdj["decks"].values():
                    d["playing"] = False
            time.sleep(1.5)  # backoff: sem VDJ, não martela a porta


# --- thread média: volumes/crossfader/VU/espectro/EQ/filter rotativos ---
_SPECTRUM_BANDS = (1, 4, 7, 10, 14, 18, 23, 28)  # de 32 bandas padrão


def vdj_medium_thread():
    client = VdjClient(timeout=0.35)
    band_idx = 0
    rot_idx = 0
    eq_idx = 0
    next_band = 0.0
    next_rot = 0.0
    next_eq = 0.0
    while True:
        if FORCE_DEMO or not _vdj_alive():
            time.sleep(0.3)
            continue
        now = time.time()
        try:
            if now >= next_band:
                with STATE.lock:
                    audio_on = STATE.audio["available"] \
                        and STATE.audio["signal"]
                # 1 banda por vez: cada banda a 4 Hz (1 Hz com áudio)
                next_band = now + (0.125 if audio_on else 0.03125)
                band = _SPECTRUM_BANDS[band_idx % len(_SPECTRUM_BANDS)]
                value, _ = client.query(
                    "deck master get_spectrum_band %d" % band,
                    parse_normalized)
                with STATE.lock:
                    STATE.vdj["spectrum"][band_idx % 8] = value
                    if value is not None:
                        STATE.vdj["spectrum_at"] = time.time()
                band_idx += 1
            if now >= next_rot:
                next_rot = now + 0.125  # 4 itens => cada um a 2 Hz
                item = rot_idx % 4
                rot_idx += 1
                if item in (0, 1):
                    deck = item + 1
                    value, _ = client.query(
                        "deck %d get_volume" % deck, parse_normalized)
                    with STATE.lock:
                        STATE.vdj["decks"][deck]["volume"] = value
                elif item == 2:
                    value, _ = client.query("crossfader", parse_normalized)
                    with STATE.lock:
                        STATE.vdj["crossfader"] = value
                else:
                    value, _ = client.query("get_vu_meter",
                                            parse_normalized)
                    with STATE.lock:
                        STATE.vdj["master_level"] = value
            if now >= next_eq:
                next_eq = now + 0.125  # eq_low/mid/high/filter a 2 Hz
                deck = _audible_deck()
                verb = ("eq_low", "eq_mid", "eq_high", "filter")[eq_idx % 4]
                eq_idx += 1
                value, _ = client.query("deck %d %s" % (deck, verb),
                                        parse_normalized)
                with STATE.lock:
                    STATE.vdj["decks"][deck][verb] = value
        except VdjUnavailable:
            time.sleep(0.5)
        time.sleep(0.005)


# --- thread lenta: BPM/play/posição/cue_countdown/eventos da música ----
def vdj_slow_thread():
    client = VdjClient(timeout=0.5)
    due = {}

    def is_due(key, interval):
        now = time.time()
        if now >= due.get(key, 0.0):
            due[key] = now + interval
            return True
        return False

    while True:
        if FORCE_DEMO or not _vdj_alive():
            time.sleep(0.3)
            continue
        deck = _audible_deck()
        try:
            for d in (1, 2):
                if is_due("bpm%d" % d, 2.0):
                    # get_bpm (com pitch) manda no grid; absolute é só
                    # referência e não é consultado (economia de budget)
                    value, _ = client.query("deck %d get_bpm" % d,
                                            parse_float)
                    if value is not None and 40.0 <= value <= 260.0:
                        with STATE.lock:
                            STATE.vdj["decks"][d]["bpm"] = value
                if is_due("play%d" % d, 2.0):
                    # único verbo de "ação" mantido da v1: em query
                    # devolve true/false; inferência por beatpos manda
                    value, _ = client.query("deck %d play" % d, parse_bool)
                    with STATE.lock:
                        STATE.vdj["decks"][d]["play_query"] = value
            if is_due("time_elapsed", 3.0):
                value, read_ts = client.query(
                    "deck %d get_time elapsed" % deck, parse_time_s)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["position_s"] = value
                    if value is not None:
                        # âncora posição<->beatpos p/ análise da faixa
                        STATE.vdj["decks"][deck]["position_ts"] = read_ts
            if is_due("time_remain", 3.0):
                value, _ = client.query(
                    "deck %d get_time remain" % deck, parse_time_s)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["remain_s"] = value
            if is_due("time_total", 6.0):
                value, _ = client.query(
                    "deck %d get_time total" % deck, parse_time_s)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["total_s"] = value
            if is_due("song_pos", 3.0):
                value, _ = client.query("deck %d song_pos" % deck,
                                        parse_song_pos)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["song_pos"] = value
            if is_due("cue_countdown", 1.0):
                value, _ = client.query("deck %d cue_countdown" % deck,
                                        parse_float)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["beats_to_next_cue"] = value
            if is_due("cue_countdown_name", 1.0):
                value, _ = client.query(
                    "deck %d cue_countdown name" % deck, parse_text)
                with STATE.lock:
                    STATE.vdj["decks"][deck]["next_cue_name"] = value
            if is_due("song_event_next", 4.0):
                value, _ = client.query(
                    "deck %d get_song_event next volume" % deck,
                    parse_normalized)
                with STATE.lock:
                    STATE.vdj["decks"][deck][
                        "song_event_next_volume"] = value
            if is_due("song_event_current", 4.0):
                value, _ = client.query(
                    "deck %d get_song_event current volume" % deck,
                    parse_normalized)
                with STATE.lock:
                    STATE.vdj["decks"][deck][
                        "song_event_current_volume"] = value
            if is_due("activedeck", 4.0):
                value, _ = client.query("get_activedeck", parse_int)
                with STATE.lock:
                    STATE.vdj["active_hint"] = value \
                        if value in (1, 2) else None
        except VdjUnavailable:
            time.sleep(0.5)
        time.sleep(0.05)


# --- metadados sob demanda: título/artista/cues (troca ou ~10 s) --------
def vdj_metadata_thread():
    client = VdjClient(timeout=0.5)
    while True:
        if FORCE_DEMO or not _vdj_alive():
            time.sleep(0.5)
            continue
        deck = _audible_deck()
        other = 2 if deck == 1 else 1
        try:
            title, _ = client.query("deck %d get_title" % deck, parse_text)
            artist, _ = client.query("deck %d get_artist" % deck,
                                     parse_text)
            other_title, _ = client.query("deck %d get_title" % other,
                                          parse_text)
            # caminho do arquivo p/ análise da faixa (interno, nunca
            # vai no payload): get_filepath, fallback get_loaded_song
            filepath, _ = client.query("deck %d get_filepath" % deck,
                                       parse_text)
            if not filepath:
                filepath, _ = client.query(
                    "deck %d get_loaded_song 'fullpath'" % deck,
                    parse_text)
            with STATE.lock:
                STATE.vdj["decks"][deck]["title"] = title
                STATE.vdj["decks"][deck]["artist"] = artist
                STATE.vdj["decks"][deck]["filepath"] = filepath
                STATE.vdj["decks"][other]["title"] = other_title
            cues = []
            for n in range(1, 9):
                pos, _ = client.query(
                    "deck %d cue_pos %d beats" % (deck, n), parse_float)
                name, _ = client.query(
                    "deck %d cue_name %d" % (deck, n), parse_text)
                if pos is not None and (pos > 0 or name):
                    cues.append({"pos": float(pos), "name": name})
                time.sleep(0.03)  # espalha o burst de queries
            with STATE.lock:
                STATE.vdj["decks"][deck]["cues"] = cues
        except VdjUnavailable:
            time.sleep(0.5)
        # espera ~10 s ou pedido de refresh (troca de deck detectada)
        STATE.metadata_refresh.wait(timeout=10.0)
        STATE.metadata_refresh.clear()


# ---------------------------------------------------------------------------
# Áudio do sistema (WASAPI loopback) + auto-instalação 1x/dia no Windows
# ---------------------------------------------------------------------------
def _pip_marker_path():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)),
                        ".festival_pip_attempt")


def _try_pip_install():
    """Tenta instalar pyaudiowpatch+numpy UMA vez por dia (marcador ao
    lado do script), em thread separada, sem travar o Bridge."""
    if NO_PIP or not sys.platform.startswith("win"):
        return False
    marker = _pip_marker_path()
    try:
        if os.path.exists(marker) and \
                time.time() - os.path.getmtime(marker) < 86400:
            log("Áudio: pacotes faltando e já tentei instalar hoje; "
                "seguindo sem áudio do sistema.")
            return False
        with io.open(marker, "w", encoding="utf-8") as fh:
            fh.write(time.strftime("%Y-%m-%d %H:%M:%S"))
    except Exception:
        pass  # sem marcador, tenta mesmo assim (1x nesta execução)
    log("Áudio: instalando pacotes de captura (pyaudiowpatch + numpy) "
        "em segundo plano; o Bridge segue funcionando...")
    try:
        proc = subprocess.run(
            [sys.executable, "-m", "pip", "install", "--quiet",
             "pyaudiowpatch", "numpy"],
            timeout=240, capture_output=True, text=True)
        if proc.returncode == 0:
            log("Áudio: pacotes instalados; ligando a captura.")
            return True
        log("Áudio: instalação falhou (sem internet?); seguindo sem "
            "áudio do sistema — o espectro do VirtualDJ cobre.")
    except Exception as exc:
        log("Áudio: instalação não rolou (%s); seguindo sem áudio." % exc)
    return False


def _spectrum_band_stats(spectrum, prev_spectrum, mask):
    """(nível RMS, fluxo positivo médio) de uma banda do espectro FFT.
    Duck-typing numpy; testável com arrays sintéticos."""
    seg = spectrum[mask]
    if seg.size == 0:
        return (0.0, 0.0)
    level = float((seg ** 2).mean() ** 0.5)
    if prev_spectrum is None:
        return (level, 0.0)
    flux = float((seg - prev_spectrum[mask]).clip(min=0.0).mean())
    return (level, flux)


def audio_thread():
    if NO_AUDIO or FORCE_DEMO:
        log("Captura de áudio desligada por configuração.")
        return
    while True:
        try:
            import numpy as np
            import pyaudiowpatch as pyaudio
            break
        except Exception as exc:
            log("Áudio do sistema indisponível (%s)." % exc)
            if _try_pip_install():
                try:
                    import importlib
                    importlib.invalidate_caches()
                except Exception:
                    pass
                continue  # tenta importar de novo e liga a captura
            return
    _audio_capture_loop(np, pyaudio)


def _audio_capture_loop(np, pyaudio):
    try:
        pa = pyaudio.PyAudio()
        wasapi = pa.get_host_api_info_by_type(pyaudio.paWASAPI)
        speakers = pa.get_device_info_by_index(wasapi["defaultOutputDevice"])
        if not speakers.get("isLoopbackDevice"):
            for loopback in pa.get_loopback_device_info_generator():
                if speakers["name"] in loopback["name"]:
                    speakers = loopback
                    break
        rate = int(speakers["defaultSampleRate"])
        channels = max(1, int(speakers["maxInputChannels"]))
        stream = pa.open(format=pyaudio.paInt16, channels=channels,
                         rate=rate, frames_per_buffer=1024, input=True,
                         input_device_index=speakers["index"])
        log("Áudio do sistema capturando via loopback: %s (%d Hz)"
            % (speakers["name"], rate))
    except Exception as exc:
        log("Não consegui abrir o loopback de áudio (%s); seguindo sem ele."
            % exc)
        return

    with STATE.lock:
        STATE.audio["available"] = True

    peaks = {"low": 1e-6, "mid": 1e-6, "high": 1e-6}
    smooth = {"low": 0.0, "mid": 0.0, "high": 0.0}
    buffer = np.zeros(2048, dtype=np.float32)  # janela FFT c/ overlap
    prev_spectrum = None
    flux_avg = 1e-6
    low_avg = 0.0
    last_onset = 0.0
    onset_intervals = []
    beat_number = 0
    beat_phase = 0.0
    bpm_est = 0.0
    last_t = time.time()
    window = np.hanning(2048).astype(np.float32)
    freqs = np.fft.rfftfreq(2048, d=1.0 / rate)
    masks = {"low": (freqs >= 20) & (freqs < 150),
             "mid": (freqs >= 150) & (freqs < 2000),
             "high": (freqs >= 2000) & (freqs < 12000)}
    # bandas finas p/ instrumentos (v3): nível + fluxo de onset
    fine_masks = {"low": (freqs >= 20) & (freqs < 120),      # kick
                  "bass": (freqs >= 40) & (freqs < 250),     # bass
                  "mid": (freqs >= 300) & (freqs < 3400),    # vocal
                  "snare": (freqs >= 1200) & (freqs < 6000),
                  "hat": (freqs >= 6000) & (freqs < 14000)}
    fine_peaks = {k: 1e-6 for k in fine_masks}
    fine_flux_peaks = {k: 1e-6 for k in fine_masks}
    fine_flux_of = {"low": "kick", "snare": "snare", "hat": "hat"}

    while True:
        try:
            raw = stream.read(1024, exception_on_overflow=False)
        except Exception as exc:
            log("Captura de áudio interrompida (%s)." % exc)
            with STATE.lock:
                STATE.audio["available"] = False
                STATE.audio["signal"] = False
            return
        now = time.time()
        dt = max(1e-3, now - last_t)
        last_t = now

        samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32)
        if channels > 1:
            samples = samples.reshape(-1, channels).mean(axis=1)
        samples /= 32768.0
        if samples.size < 1024:
            samples = np.pad(samples, (0, 1024 - samples.size))
        buffer = np.concatenate([buffer[1024:], samples[:1024]])
        rms = float(np.sqrt(np.mean(samples ** 2)))

        spectrum = np.abs(np.fft.rfft(buffer * window))
        # fluxo espectral: quanto o espectro cresceu vs frame anterior
        if prev_spectrum is not None:
            flux = float(np.sum(np.maximum(
                spectrum - prev_spectrum, 0.0))) / (2048.0)
        else:
            flux = 0.0
        prev_for_fine = prev_spectrum
        prev_spectrum = spectrum
        flux_avg += (flux - flux_avg) * 0.05

        # bandas finas normalizadas por pico adaptativo (nível+fluxo)
        fine_levels = {}
        fine_fluxes = {}
        for name, mask in fine_masks.items():
            level, band_flux = _spectrum_band_stats(
                spectrum, prev_for_fine, mask)
            fine_peaks[name] = max(level, fine_peaks[name]
                                   * math.exp(-dt / 6.0), 1e-6)
            fine_levels[name] = min(1.0, level / fine_peaks[name])
            if name in fine_flux_of:
                fine_flux_peaks[name] = max(
                    band_flux, fine_flux_peaks[name]
                    * math.exp(-dt / 6.0), 1e-6)
                fine_fluxes[fine_flux_of[name]] = min(
                    1.0, band_flux / fine_flux_peaks[name])

        raw_bands = {}
        for name, mask in masks.items():
            raw_bands[name] = float(np.sqrt(np.mean(spectrum[mask] ** 2))) \
                if mask.any() else 0.0
        for name, value in raw_bands.items():
            peaks[name] = max(value, peaks[name] * math.exp(-dt / 6.0), 1e-6)
            norm = min(1.0, value / peaks[name])
            alpha = 0.7 if norm > smooth[name] else 0.16
            smooth[name] += (norm - smooth[name]) * alpha

        overall = min(1.0, 0.55 * smooth["low"] + 0.30 * smooth["mid"]
                      + 0.15 * smooth["high"])
        signal = rms > 0.004

        # onset de kick: grave salta + fluxo espectral alto; timestamp
        # recuado de meia janela (o kick entrou no buffer antes de now)
        low_now = raw_bands["low"]
        low_avg += (low_now - low_avg) * 0.06
        kick_ts = now - 1024.0 / rate
        if signal and low_now > low_avg * 1.45 \
                and flux > flux_avg * 1.3 and now - last_onset > 0.25:
            if last_onset > 0:
                interval = kick_ts - last_onset
                if 0.30 <= interval <= 1.0:
                    onset_intervals.append(interval)
                    onset_intervals = onset_intervals[-16:]
                    med = sorted(onset_intervals)[len(onset_intervals) // 2]
                    bpm_est = 60.0 / med
            last_onset = kick_ts
            beat_number += 1
            beat_phase = 0.0
        elif bpm_est > 0:
            beat_phase = min(1.0, beat_phase + dt * bpm_est / 60.0)

        with STATE.lock:
            STATE.audio.update(
                signal=signal, low=smooth["low"], mid=smooth["mid"],
                high=smooth["high"], overall=overall if signal else 0.0,
                rms=rms, flux=flux, bpm=bpm_est, beat_phase=beat_phase,
                beat_number=beat_number, last_kick_ts=last_onset,
                updated_at=now, fine_levels=fine_levels,
                fine_fluxes=fine_fluxes)


# ---------------------------------------------------------------------------
# Demo sintético: ciclo de 96 beats coerente com a máquina de estados
#   0-16 DROP->HIGH (cue "Drop" no beat 0)   16-32 GROOVE
#   32-48 BREAKDOWN                          48-62 BUILDUP (filter abrindo)
#   62-64 SILÊNCIO rotulado (cue "Silence")  64-80 DROP->HIGH (cue no 64)
#   80-88 LOW_ENERGY                         88-96 BUILDUP curto -> drop no 96
# ---------------------------------------------------------------------------
def _demo_cues(beatpos):
    base = math.floor(beatpos / DEMO_CYCLE_BEATS) * DEMO_CYCLE_BEATS
    cues = []
    for cycle_start in (base, base + DEMO_CYCLE_BEATS):
        cues.append({"pos": float(cycle_start), "name": "Drop"})
        cues.append({"pos": float(cycle_start + 32), "name": "Break"})
        cues.append({"pos": float(cycle_start + 62), "name": "Silence"})
        cues.append({"pos": float(cycle_start + 64), "name": "Drop"})
    return cues


def demo_thread():
    # começa no beat 88 do ciclo (buildup curto): drop em ~4 s
    start = time.time() - 88.0 * 60.0 / DEMO_BPM
    while True:
        now = time.time()
        beatpos = (now - start) * DEMO_BPM / 60.0
        beat_number = int(math.floor(beatpos))
        phase = beatpos - beat_number
        cycle = beatpos % DEMO_CYCLE_BEATS
        pulse = (1.0 - phase) ** 3
        if cycle < 16:                       # drop / alta energia
            base, low_base, filt = 0.92, 0.95, 0.5
        elif cycle < 32:                     # groove
            base, low_base, filt = 0.62, 0.68, 0.5
        elif cycle < 48:                     # breakdown: graves somem
            base, low_base, filt = 0.30, 0.08, 0.5
        elif cycle < 62:                     # buildup: filter abrindo
            k = (cycle - 48) / 14.0
            base, low_base = 0.42 + 0.42 * k, 0.22 + 0.30 * k
            filt = 0.30 + 0.20 * k
        elif cycle < 64:                     # SILÊNCIO (2 beats pré-drop)
            base, low_base, filt = 0.01, 0.01, 0.5
        elif cycle < 80:                     # drop 2
            base, low_base, filt = 0.94, 0.96, 0.5
        elif cycle < 88:                     # low energy
            base, low_base, filt = 0.50, 0.45, 0.5
        else:                                # buildup curto p/ o ciclo
            k = (cycle - 88) / 8.0
            base, low_base = 0.50 + 0.28 * k, 0.40 + 0.20 * k
            filt = 0.32 + 0.18 * k
        low = min(1.0, low_base * (0.72 + 0.50 * pulse))
        mid = 0.38 if 32 <= cycle < 48 else min(1.0, base * 0.90)
        high = min(1.0, base * 0.75 * (0.8 + 0.4 * ((phase * 2) % 1.0)))
        overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
        with STATE.lock:
            STATE.demo.update(beatpos=beatpos, beat_phase=phase,
                              beat_number=beat_number, low=low, mid=mid,
                              high=high, overall=overall, filter=filt,
                              cues=_demo_cues(beatpos), updated_at=now)
        time.sleep(0.01)


# ---------------------------------------------------------------------------
# Fusão 50 Hz: grid do VDJ manda no tempo; intensidade por prioridade
# áudio real > espectro/VU do VDJ > estimativa. Alimenta a máquina de
# estados e publica o snapshot v2.
# ---------------------------------------------------------------------------
def fusion_thread():
    machine = MusicStateMachine()
    selector = AudibleDeckSelector()
    trend_tracker = EnergyTrend()
    instruments = InstrumentEnvelopes()
    calibrator = AutoCalibrator()
    analyzer = TrackAnalyzer()
    energy_smooth = 0.0
    last_source = None
    energy_init = True
    last_deck = None
    last_track_key = None
    last_kick_seen = 0.0
    last_analysis_request = 0.0
    last_tick = time.time()

    while True:
        now = time.time()
        dt = _clamp(now - last_tick, 0.001, 0.25)
        last_tick = now
        with STATE.lock:
            vdj = copy.deepcopy(STATE.vdj)
            audio = dict(STATE.audio)
            demo = copy.deepcopy(STATE.demo)

        audio_fresh = audio["available"] and audio["signal"] \
            and now - audio["updated_at"] < 1.0
        # captura viva mesmo em silêncio (signal=False): RMS/bandas
        # finas continuam sendo evidência real p/ silêncio/instrumentos
        audio_present = audio["available"] \
            and now - audio["updated_at"] < 1.0
        vdj_connected = (not FORCE_DEMO) \
            and now - vdj["last_success"] < 3.0
        spectrum_fresh = vdj_connected \
            and now - vdj["spectrum_at"] < 1.5 \
            and any(v is not None for v in vdj["spectrum"])

        # deck audível (histerese) a partir de playing + volume
        if vdj_connected:
            audible = selector.update(
                now, vdj["decks"], active_hint=vdj["active_hint"])
        else:
            audible = None
        with STATE.lock:
            STATE.vdj["audible_deck"] = audible
            STATE.vdj["connected"] = vdj_connected
        if audible != last_deck and audible is not None \
                and last_deck is not None:
            STATE.metadata_refresh.set()  # cues/título do novo deck já
        if audible is not None:
            last_deck = audible

        deck_info = vdj["decks"].get(audible) if audible else None
        vdj_playing = bool(vdj_connected and deck_info
                           and deck_info["playing"]
                           and deck_info["beatpos"] is not None)

        if FORCE_DEMO:
            source = "demo"
        elif vdj_connected:
            source = "virtualdj+audio" if audio_fresh else "virtualdj"
        elif audio_fresh:
            source = "audio"
        else:
            source = "demo"

        if source != last_source:
            if last_source is not None:
                machine.reset()
                instruments.reset()
                calibrator.reset()
            energy_init = True
            log("Fonte de dados ativa: %s" % source)
            last_source = source

        # --- tempo/grid + metadados por fonte -------------------------
        title = artist = None
        position_s = remain_s = total_s = song_pos = None
        crossfader = deck_volume = master_level = None
        eq_low = eq_mid = eq_high = filt = None
        cues = []
        countdown_name = countdown_beats = None
        song_cur = song_next = None
        track_key = None

        if source.startswith("virtualdj"):
            playing = vdj_playing
            bpm = deck_info["bpm"] if deck_info else 0.0
            deck = audible
            source_ts = deck_info["beat_ts"] if deck_info else now
            beatpos = deck_info["beatpos"] if deck_info else 0.0
            if beatpos is None:
                beatpos = 0.0
            # projeção de fase: a leitura vale p/ source_ts (ponto
            # médio da query); avança até agora p/ luz pousar no kick
            if playing and bpm > 20.0 and source_ts > 0:
                beatpos += min((now - source_ts) * bpm / 60.0, 2.0)
            if deck_info:
                title, artist = deck_info["title"], deck_info["artist"]
                position_s = deck_info["position_s"]
                remain_s = deck_info["remain_s"]
                total_s = deck_info["total_s"]
                song_pos = deck_info["song_pos"]
                deck_volume = deck_info["volume"]
                eq_low, eq_mid = deck_info["eq_low"], deck_info["eq_mid"]
                eq_high, filt = deck_info["eq_high"], deck_info["filter"]
                cues = deck_info["cues"]
                countdown_name = deck_info["next_cue_name"]
                countdown_beats = deck_info["beats_to_next_cue"]
                song_cur = deck_info["song_event_current_volume"]
                song_next = deck_info["song_event_next_volume"]
                if title:
                    track_key = "%s|%s" % (title, artist or "")
            crossfader = vdj["crossfader"]
            master_level = vdj["master_level"]
            quality = "vdj+audio" if audio_fresh else (
                "vdj+spectrum" if spectrum_fresh else "vdj")
        elif source == "audio":
            playing = True
            bpm = audio["bpm"]
            deck = None
            source_ts = audio["updated_at"]
            beatpos = audio["beat_number"] + audio["beat_phase"]
            if bpm > 20.0:
                beatpos += min((now - source_ts) * bpm / 60.0, 1.0)
            quality = "audio"
        else:
            playing = True
            bpm = DEMO_BPM
            deck = None
            source_ts = demo["updated_at"] or now
            beatpos = demo["beatpos"] \
                + min((now - source_ts) * DEMO_BPM / 60.0, 1.0)
            title = "DEMO — Festival Simulator (sem VirtualDJ)"
            cycle_s = DEMO_CYCLE_BEATS * 60.0 / DEMO_BPM
            position_s = (beatpos % DEMO_CYCLE_BEATS) * 60.0 / DEMO_BPM
            total_s = cycle_s
            remain_s = cycle_s - position_s
            song_pos = position_s / cycle_s
            filt = demo["filter"]
            cues = demo["cues"]
            quality = "demo"

        beat_number = int(math.floor(beatpos))
        phase = beatpos - beat_number
        beat_age_ms = max(0.0, (now - source_ts) * 1000.0)

        # --- intensidade por banda (prioridade de fonte) --------------
        spectrum_overall = None
        if spectrum_fresh and source.startswith("virtualdj"):
            _b = [v if v is not None else 0.0 for v in vdj["spectrum"]]
            spectrum_overall = min(
                1.0, 0.55 * (_b[0] + _b[1]) / 2.0
                + 0.30 * (_b[2] + _b[3] + _b[4]) / 3.0
                + 0.15 * (_b[5] + _b[6] + _b[7]) / 3.0)
        if not playing:
            low = mid = high = overall = 0.0
            estimated = quality in ("vdj", "demo")
        elif audio_fresh and source != "demo":
            low, mid, high = audio["low"], audio["mid"], audio["high"]
            overall = audio["overall"]
            estimated = False
        elif spectrum_fresh and source.startswith("virtualdj"):
            bands = [v if v is not None else 0.0 for v in vdj["spectrum"]]
            low = (bands[0] + bands[1]) / 2.0
            mid = (bands[2] + bands[3] + bands[4]) / 3.0
            high = (bands[5] + bands[6] + bands[7]) / 3.0
            overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
            if master_level is not None:
                overall = max(overall, 0.85 * master_level)
            estimated = False
        elif source == "demo":
            low, mid, high = demo["low"], demo["mid"], demo["high"]
            overall = demo["overall"]
            estimated = True
        else:
            # VDJ sem áudio/espectro: estimativa pelo volume do deck
            pulse = (1.0 - phase) ** 3
            base = 0.85 if deck_volume is None \
                else 0.30 + 0.60 * deck_volume
            low = min(1.0, base * (0.55 + 0.65 * pulse))
            mid = base * 0.75
            high = base * 0.55
            overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
            estimated = True

        # energia 0..100: ataque rápido, release musical
        target = overall * 100.0 if playing else 0.0
        if energy_init and playing:
            energy_smooth = target
            energy_init = False
        rate = 3.0 if target > energy_smooth else 0.7
        energy_smooth += (target - energy_smooth) \
            * (1.0 - math.exp(-rate * dt))
        trend = trend_tracker.update(now, energy_smooth)

        # --- instrumentos (v3): FFT real > espectro 8 bandas > bandas -
        if not playing:
            inst = instruments.update(
                dt, {"low": 0.0, "bass": 0.0, "mid": 0.0,
                     "snare": 0.0, "hat": 0.0})
        elif audio_present and source != "demo":
            inst = instruments.update(dt, audio["fine_levels"],
                                      fluxes=audio["fine_fluxes"])
        elif spectrum_fresh and source.startswith("virtualdj"):
            inst = instruments.update(
                dt, instrument_levels_from_spectrum(vdj["spectrum"]),
                snare_hat_scale=0.85)
        elif source == "demo":
            inst = instruments.update(
                dt, instrument_levels_from_bands(low, mid, high),
                snare_hat_scale=0.8)
        else:
            inst = instruments.update(
                dt, instrument_levels_from_bands(low, mid, high),
                snare_hat_scale=0.5)

        # --- nível p/ silêncio: só fontes reais (estimativa não conta)
        silence_candidates = []
        if audio_present and source != "demo":
            # RMS absoluto: música audível ~0,05+; silêncio ~0,001
            silence_candidates.append(_clamp(audio["rms"] / 0.05, 0, 1))
        if spectrum_overall is not None:
            silence_candidates.append(spectrum_overall)
        if master_level is not None and source.startswith("virtualdj"):
            silence_candidates.append(master_level)
        if source == "demo":
            silence_candidates.append(demo["overall"])
        silence_level = combine_silence_level(silence_candidates)

        # --- autocalibração: onset de kick (áudio) vs grid (VDJ) -----
        if track_key and last_track_key and track_key != last_track_key:
            calibrator.reset()
        if track_key:
            last_track_key = track_key
        kick_ts = audio["last_kick_ts"]
        if source.startswith("virtualdj") and audio_present and playing \
                and bpm > 20.0 and kick_ts > last_kick_seen \
                and now - kick_ts < 2.0:
            beatpos_at_kick = beatpos - (now - kick_ts) * bpm / 60.0
            calibrator.observe_kick(kick_ts, beatpos_at_kick, bpm)
        if kick_ts > last_kick_seen:
            last_kick_seen = kick_ts
        if source.startswith("virtualdj") and audio_present:
            auto_offset_ms, auto_conf = calibrator.snapshot(now)
        else:
            auto_offset_ms, auto_conf = None, 0.0  # sem áudio real: null

        # --- análise da faixa (thread de fundo, cache; caminho interno)
        analysis = {"ready": False, "beats_to_drop": None,
                    "beats_to_silence": None, "next_drop_beat": None}
        if source.startswith("virtualdj") and deck_info \
                and deck_info.get("filepath") and bpm > 20.0 \
                and position_s is not None \
                and position_s <= (total_s + 5.0 if total_s else 7200.0):
            # (posição > duração = parse ms/s ambíguo no início da
            # faixa; não ancora a análise num grid errado)
            if now - last_analysis_request >= 2.0:
                last_analysis_request = now
                anchor_time = position_s
                if playing and deck_info.get("position_ts"):
                    anchor_time += now - deck_info["position_ts"]
                analyzer.request(deck_info["filepath"], bpm, beatpos,
                                 anchor_time)
            analysis, _strength = analysis_payload(
                analyzer.current_result(), beatpos)

        snap = machine.update({
            "now": now, "playing": playing, "bpm": bpm,
            "beatpos": beatpos, "energy": energy_smooth,
            "low": low, "mid": mid, "high": high, "trend": trend,
            "filter": filt, "eq_low": eq_low, "cues": cues,
            "next_cue_name": countdown_name,
            "beats_to_next_cue": countdown_beats,
            "song_event_current_volume": song_cur,
            "song_event_next_volume": song_next,
            "deck": deck, "track_key": track_key,
            "silence_level": silence_level,
            "silence_onset": inst["kick"],
            "analysis_next_drop_beat": analysis["next_drop_beat"],
        })

        def rnd(v, digits=4):
            return round(float(v), digits) if v is not None else None

        with STATE.lock:
            STATE.data.update(
                timestamp=now, source=source, signal_quality=quality,
                playing=bool(playing), bpm=round(float(bpm), 2),
                beat_phase=round(float(phase), 4),
                beat_number=beat_number,
                beat_detected=bool(playing and phase < 0.12),
                low_energy=rnd(low), mid_energy=rnd(mid),
                high_energy=rnd(high), overall_energy=rnd(overall),
                festival_energy=round(float(energy_smooth), 1),
                musical_state=snap["musical_state"],
                drop_detected=snap["drop_detected"],
                energy_estimated=bool(estimated), deck=deck,
                source_timestamp=round(float(source_ts), 4),
                beat_age_ms=round(float(beat_age_ms), 1),
                track_title=title, track_artist=artist,
                position_s=rnd(position_s, 3), remain_s=rnd(remain_s, 3),
                total_s=rnd(total_s, 3), song_pos=rnd(song_pos),
                crossfader=rnd(crossfader), deck_volume=rnd(deck_volume),
                master_level=rnd(master_level), eq_low=rnd(eq_low),
                eq_mid=rnd(eq_mid), eq_high=rnd(eq_high),
                filter=rnd(filt),
                next_cue_name=snap["next_cue_name"],
                beats_to_next_cue=snap["beats_to_next_cue"],
                beats_to_drop=snap["beats_to_drop"],
                drop_armed=snap["drop_armed"],
                energy_trend=round(float(trend), 4),
                phrase_beat=snap["phrase_beat"],
                events=snap["events"], event_seq=snap["event_seq"],
                # --- v3 ---
                silence=snap["silence"],
                instruments={k: rnd(inst[k]) for k in INSTRUMENTS},
                # hand: mãos do DJ no deck AUDÍVEL (crossfader é
                # global); escala 0..1, filter/eq 0,5 = neutro,
                # crossfader 0 = deck 1, 1 = deck 2 (assumido VDJ)
                hand={"filter": rnd(filt), "eq_low": rnd(eq_low),
                      "eq_mid": rnd(eq_mid), "eq_high": rnd(eq_high),
                      "crossfader": rnd(crossfader),
                      "deck_volume": rnd(deck_volume)},
                auto_offset_ms=auto_offset_ms,
                auto_offset_confidence=auto_conf,
                analysis=analysis)
        time.sleep(0.02)  # fusão a 50 Hz


# ---------------------------------------------------------------------------
# Servidor HTTP + SSE
# ---------------------------------------------------------------------------
class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def setup(self):
        super().setup()
        try:
            import socket as _socket
            self.connection.setsockopt(
                _socket.IPPROTO_TCP, _socket.TCP_NODELAY, 1)
        except Exception:
            pass

    def log_message(self, fmt, *args):
        pass

    def _cors_headers(self):
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Methods", "GET, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "*")
        # Página pública (github.io) buscando 127.0.0.1: Private
        # Network Access do Chrome exige este cabeçalho.
        self.send_header("Access-Control-Allow-Private-Network", "true")

    def _send(self, status, body, content_type):
        data = body.encode("utf-8") if isinstance(body, str) else body
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self._cors_headers()
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def _send_sse(self):
        """GET /events: push ~30 Hz + imediato quando surge evento
        novo (drop_impact etc.), heartbeat comentário a cada 10 s."""
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream; charset=utf-8")
        self._cors_headers()
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "keep-alive")
        self.send_header("X-Accel-Buffering", "no")
        self.end_headers()
        last_seq = -1
        last_send = 0.0
        last_heartbeat = time.time()
        try:
            while True:
                snap = STATE.snapshot()
                now = time.time()
                if snap["event_seq"] != last_seq or now - last_send >= 1.0 / 30.0:
                    payload = "data: %s\n\n" % json.dumps(snap)
                    self.wfile.write(payload.encode("utf-8"))
                    self.wfile.flush()
                    last_seq = snap["event_seq"]
                    last_send = now
                if now - last_heartbeat >= 10.0:
                    self.wfile.write(b": heartbeat\n\n")
                    self.wfile.flush()
                    last_heartbeat = now
                time.sleep(0.008)
        except (BrokenPipeError, ConnectionResetError, OSError):
            pass

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == "/music":
            self._send(200, json.dumps(STATE.snapshot()),
                       "application/json; charset=utf-8")
        elif path == "/events":
            self._send_sse()
        elif path == "/health":
            snap = STATE.snapshot()
            with STATE.lock:
                payload = {
                    "ok": True,
                    "source": snap["source"],
                    "signal_quality": snap["signal_quality"],
                    "musical_state": snap["musical_state"],
                    "drop_armed": snap["drop_armed"],
                    "silence": snap["silence"],
                    "analysis_ready": snap["analysis"]["ready"],
                    "auto_offset_ms": snap["auto_offset_ms"],
                    "vdj_connected": STATE.vdj["connected"],
                    "audio_available": STATE.audio["available"],
                    "audio_signal": STATE.audio["signal"],
                    "protocol_version": PROTOCOL_VERSION,
                    "disabled_verbs": CAPABILITIES.disabled_list(),
                    "queries_total": STATE.queries_total,
                    "event_seq": snap["event_seq"],
                }
            self._send(200, json.dumps(payload),
                       "application/json; charset=utf-8")
        elif path == "/":
            snap = STATE.snapshot()
            title = html_mod.escape(snap["track_title"] or "—")
            armed = ""
            if snap["drop_armed"]:
                armed = " · <b>DROP armado</b> em %.1f beats" \
                    % (snap["beats_to_drop"] or 0)
            page = (
                "<!doctype html><html lang='pt-BR'><head>"
                "<meta charset='utf-8'><title>Festival Bridge</title></head>"
                "<body style='font-family:system-ui;background:#0b0620;"
                "color:#e9e4ff;padding:32px'>"
                "<h1>Festival Bridge</h1>"
                "<p>Fonte: <b>%s</b> (%s) · BPM: <b>%s</b> · "
                "Estado: <b>%s</b> · Energia: <b>%s</b>%s</p>"
                "<p>Faixa: %s</p>"
                "<p>Dados ao vivo em <a style='color:#19d3ff' "
                "href='/music'>/music</a> e <a style='color:#19d3ff' "
                "href='/events'>/events</a> (SSE). Deixe esta janela do "
                "terminal aberta enquanto joga; para parar, Ctrl+C.</p>"
                "</body></html>"
                % (snap["source"], snap["signal_quality"], snap["bpm"],
                   snap["musical_state"], snap["festival_energy"],
                   armed, title))
            self._send(200, page, "text/html; charset=utf-8")
        else:
            self._send(404, json.dumps({"error": "not found"}),
                       "application/json; charset=utf-8")

    def do_OPTIONS(self):
        self.send_response(204)
        self._cors_headers()
        self.send_header("Access-Control-Max-Age", "86400")
        self.send_header("Content-Length", "0")
        self.end_headers()


# ---------------------------------------------------------------------------
# Auto-atualização (GitHub) — nunca trava o Bridge
# ---------------------------------------------------------------------------
def self_update():
    if os.environ.get("FESTIVAL_NO_UPDATE", "") == "1":
        return
    if os.environ.get("FESTIVAL_BRIDGE_UPDATED", "") == "1":
        return
    try:
        here = os.path.abspath(__file__)
        with io.open(here, "rb") as fh:
            current = fh.read()
        req = urllib.request.Request(
            UPDATE_URL, headers={"User-Agent": "festival-bridge"})
        with urllib.request.urlopen(req, timeout=6) as resp:
            new = resp.read()
        if not new or new == current:
            return
        if b"Festival Bridge" not in new or b"def main" not in new:
            log("Auto-atualização ignorada: arquivo baixado não parece "
                "o Bridge.")
            return
        compile(new.decode("utf-8"), "festival_bridge.py", "exec")
        tmp = here + ".new"
        with io.open(tmp, "wb") as fh:
            fh.write(new)
        os.replace(tmp, here)
        log("Bridge atualizado pelo GitHub; reiniciando...")
        os.environ["FESTIVAL_BRIDGE_UPDATED"] = "1"
        os.execv(sys.executable, [sys.executable, here] + sys.argv[1:])
    except Exception as exc:
        log("Auto-atualização não rolou (%s); usando a versão atual." % exc)


def main():
    self_update()
    log("Festival Bridge v3 (Music Engine) iniciando na porta %d..."
        % BRIDGE_PORT)
    if FORCE_DEMO:
        log("Modo demo FORÇADO (FESTIVAL_FORCE_DEMO=1).")
    for target, name in ((vdj_fast_thread, "vdj-fast"),
                         (vdj_medium_thread, "vdj-medium"),
                         (vdj_slow_thread, "vdj-slow"),
                         (vdj_metadata_thread, "vdj-metadata"),
                         (audio_thread, "audio"),
                         (demo_thread, "demo"),
                         (fusion_thread, "fusion")):
        threading.Thread(target=target, name=name, daemon=True).start()
    server = ThreadingHTTPServer(("127.0.0.1", BRIDGE_PORT), Handler)
    log("Pronto: http://127.0.0.1:%d/music  (Ctrl+C para parar)"
        % BRIDGE_PORT)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        log("Festival Bridge encerrado.")


if __name__ == "__main__":
    main()
