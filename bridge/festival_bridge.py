#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Festival Bridge — ponte de dados musicais do Festival Simulator
================================================================

O que isto faz
--------------
Lê a música que está tocando no PC e publica um retrato dela em JSON
para o jogo (Bevy) consumir:

    VirtualDJ (NetworkControlPlugin :8080) --+
    Áudio do sistema (WASAPI loopback) -------+--> festival_bridge.py
    Modo demo (beat sintético) ---------------+         |
                                              GET http://127.0.0.1:5001/music
                                                          |
                                                   jogo no navegador

Fontes de dados (fallback automático, nesta ordem):
  1. VirtualDJ — BPM, posição do beat e play/pause de cada deck, via
     /query do NetworkControlPlugin (o mesmo plugin já provado no
     DJ Remote). Scripts usados: "deck N get_bpm absolute",
     "deck N get_beatpos", "deck N play".
  2. Áudio do sistema — WASAPI loopback no Windows (pacote opcional
     pyaudiowpatch + numpy): FFT simples para energia low/mid/high e
     detecção de beat/BPM pelos graves. Sem os pacotes, esta fonte é
     simplesmente ignorada.
  3. Demo — beat sintético a 126 BPM com energia variando e drops
     periódicos, rotulado source="demo" no JSON. Serve para testar o
     jogo sem VirtualDJ.

O Bridge NUNCA trava por ausência de VirtualDJ ou de áudio: sem nada
disponível, ele cai para o modo demo e continua respondendo.

Como rodar
----------
    python festival_bridge.py        (Windows)
    python3 festival_bridge.py       (Mac / Linux — só demo/VDJ remoto)

Configuração por variáveis de ambiente (todas opcionais):
    FESTIVAL_BRIDGE_PORT   porta deste servidor (padrão: 5001)
    VDJ_HOST               host do VirtualDJ (padrão: 127.0.0.1)
    VDJ_PORT               porta do NetworkControlPlugin (padrão: 8080)
    VDJ_PASSWORD           senha do plugin, se configurada
    FESTIVAL_FORCE_DEMO    "1" força o modo demo (teste sem VDJ/áudio)
    FESTIVAL_NO_AUDIO      "1" desliga a captura de áudio do sistema

Endpoints
---------
    GET /music   -> JSON do protocolo music_update (ver docs/ARQUITETURA.md)
    GET /health  -> {ok, source, vdj_connected, audio_available}
    GET /        -> página simples de status (para abrir no navegador)

Só a biblioteca padrão do Python é obrigatória. pyaudiowpatch/numpy
são opcionais (ver requirements-optional.txt).

Auto-atualização: ao iniciar, o Bridge confere se há uma versão
nova dele mesmo no GitHub (GabrielGLF/festival-simulator) e, se
houver, baixa, substitui o próprio arquivo e reinicia sozinho.
Se qualquer passo falhar (sem internet, arquivo inválido), ele
simplesmente roda a versão atual — nunca trava por causa disso.
"""

import io
import json
import math
import os
import sys
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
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

PROTOCOL_VERSION = 1
UPDATE_URL = ("https://raw.githubusercontent.com/GabrielGLF/"
              "festival-simulator/main/bridge/festival_bridge.py")
DEMO_BPM = 126.0


def log(msg):
    print("[%s] %s" % (time.strftime("%H:%M:%S"), msg), flush=True)


# ---------------------------------------------------------------------------
# Estado compartilhado (escrito pelas threads de fonte, lido pelo HTTP)
# ---------------------------------------------------------------------------
class MusicState:
    def __init__(self):
        self.lock = threading.Lock()
        # retrato publicado em /music
        self.data = {
            "protocol_version": PROTOCOL_VERSION,
            "type": "music_update",
            "timestamp": 0.0,
            "source": "demo",          # virtualdj | virtualdj+audio | audio | demo
            "playing": False,
            "bpm": 0.0,
            "beat_phase": 0.0,         # 0.0 = no beat, avança até 1.0
            "beat_number": 0,
            "beat_detected": False,    # pulso: true só perto do beat
            "low_energy": 0.0,         # 0..1
            "mid_energy": 0.0,
            "high_energy": 0.0,
            "overall_energy": 0.0,     # 0..1
            "festival_energy": 0.0,    # 0..100 (Energy Engine)
            "musical_state": "IDLE",
            "drop_detected": False,    # pulso no instante do drop
            "energy_estimated": True,  # true quando não há análise de áudio real
            "deck": None,
            "source_timestamp": 0.0,  # quando a fase foi lida na fonte
            "beat_age_ms": 0.0,       # idade da leitura ao publicar
        }
        # dados brutos das fontes
        self.vdj = {"connected": False, "playing": False, "bpm": 0.0,
                    "beat_phase": 0.0, "beat_number": 0, "deck": None,
                    "updated_at": 0.0, "beat_ts": 0.0}
        self.audio = {"available": False, "signal": False,
                      "low": 0.0, "mid": 0.0, "high": 0.0, "overall": 0.0,
                      "bpm": 0.0, "beat_phase": 0.0, "beat_number": 0,
                      "updated_at": 0.0}
        self.demo = {"beat_phase": 0.0, "beat_number": 0,
                     "low": 0.0, "mid": 0.0, "high": 0.0, "overall": 0.0,
                     "updated_at": 0.0}
        # memória do Energy Engine / detector de drop
        self._energy_smooth = 0.0
        self._overall_history = []     # (t, overall)
        self._last_drop_at = 0.0
        self._drop_pulse_until = 0.0
        self._state_since = 0.0

    def snapshot(self):
        with self.lock:
            return dict(self.data)


STATE = MusicState()


# ---------------------------------------------------------------------------
# Fonte 1: VirtualDJ via NetworkControlPlugin (/query)
# ---------------------------------------------------------------------------
def vdj_query(script, timeout=0.45):
    """GET /query?script=... e devolve o corpo em texto puro.
    Levanta exceção se o VirtualDJ não responder."""
    url = "http://%s:%d/query?%s" % (
        VDJ_HOST, VDJ_PORT, urllib.parse.urlencode({"script": script}))
    req = urllib.request.Request(url, method="GET")
    if VDJ_PASSWORD:
        req.add_header("Authorization", "Bearer %s" % VDJ_PASSWORD)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read().decode("utf-8", errors="replace").strip()


def _parse_float(text):
    try:
        return float(str(text).strip().replace(",", "."))
    except (TypeError, ValueError):
        return None


def _parse_bool(text):
    t = str(text).strip().lower()
    if t in ("true", "1", "on", "yes"):
        return True
    if t in ("false", "0", "off", "no", ""):
        return False
    return None


def vdj_thread():
    """Consulta BPM/beat/play dos decks 1 e 2.

    Scripts (VDJScript documentado; ver docs/ARQUITETURA.md):
      deck N get_bpm absolute  -> BPM absoluto do deck (ex.: "127.999")
      deck N get_beatpos       -> posição em beats (float; fração = fase)
      deck N play              -> "true"/"false" (a validar no PC real;
                                  se não parsear, inferimos pelo avanço
                                  do get_beatpos entre consultas)
    """
    bpm_cache = {1: 0.0, 2: 0.0}
    play_cache = {1: False, 2: False}
    last_beatpos = {1: None, 2: None}
    last_change = {1: 0.0, 2: 0.0}
    was_connected = False
    next_bpm_poll = 0.0
    next_play_poll = 0.0

    while True:
        if FORCE_DEMO:
            time.sleep(0.5)
            continue
        try:
            now = time.time()
            # play/pause muda pouco: consulta a 2,5 Hz, nao a cada ciclo.
            # Antes eram 4 consultas HTTP sequenciais por ciclo e a fase
            # chegava velha (100-250 ms) ao jogo: luz atras do kick.
            if now >= next_play_poll:
                next_play_poll = now + 0.4
                for deck in (1, 2):
                    playing = _parse_bool(vdj_query("deck %d play" % deck))
                    if playing is not None:
                        play_cache[deck] = playing
            decks = {}
            for deck in (1, 2):
                t0 = time.time()
                beatpos = _parse_float(vdj_query("deck %d get_beatpos" % deck))
                # timestamp no PONTO MEDIO da query: a fase foi amostrada
                # em algum instante entre o pedido e a resposta; o meio
                # corta o pior caso de atraso pela metade (auditoria
                # mediu residuo constante de 1x a latencia da query).
                read_ts = (t0 + time.time()) / 2.0
                playing = play_cache[deck]
                if beatpos is not None:
                    if last_beatpos[deck] is None or \
                            abs(beatpos - last_beatpos[deck]) > 0.001:
                        last_change[deck] = read_ts
                    # beatpos avancando confirma tocando mesmo se o
                    # script "play" nao responder como esperado; parado
                    # por >300 ms confirma pausa pelo mesmo caminho
                    if last_beatpos[deck] is not None and \
                            (beatpos - last_beatpos[deck]) > 0.01:
                        playing = True
                        play_cache[deck] = True
                    elif read_ts - last_change[deck] > 0.3:
                        playing = False
                        play_cache[deck] = False
                    last_beatpos[deck] = beatpos
                decks[deck] = {"beatpos": beatpos, "playing": bool(playing),
                               "read_ts": read_ts}
            if now >= next_bpm_poll:
                next_bpm_poll = now + 0.5
                for deck in (1, 2):
                    bpm = _parse_float(
                        vdj_query("deck %d get_bpm absolute" % deck))
                    if bpm is None:  # tenta sem "absolute"
                        bpm = _parse_float(
                            vdj_query("deck %d get_bpm" % deck))
                    if bpm is not None and 40.0 <= bpm <= 260.0:
                        bpm_cache[deck] = bpm

            # deck ativo: o que está tocando; se os dois, o de maior BPM
            # (heurística simples p/ transição; documentada na arquitetura)
            playing_decks = [d for d in (1, 2)
                             if decks[d]["playing"]
                             and decks[d]["beatpos"] is not None]
            if playing_decks:
                active = max(playing_decks, key=lambda d: bpm_cache[d])
                beatpos = decks[active]["beatpos"]
                with STATE.lock:
                    STATE.vdj.update(
                        connected=True, playing=True,
                        bpm=bpm_cache[active],
                        beat_phase=beatpos - math.floor(beatpos),
                        beat_number=int(math.floor(beatpos)),
                        deck=active, updated_at=now,
                        beat_ts=decks[active]["read_ts"])
            else:
                # conectado, mas nada tocando: mantém último BPM conhecido
                any_bpm = max(bpm_cache.values())
                with STATE.lock:
                    STATE.vdj.update(connected=True, playing=False,
                                     bpm=any_bpm, deck=None,
                                     updated_at=now)
            if not was_connected:
                log("VirtualDJ conectado (NetworkControlPlugin %s:%d)."
                    % (VDJ_HOST, VDJ_PORT))
                was_connected = True
            time.sleep(0.033)  # ~25-30 Hz de fase; cliente projeta/interpola
        except Exception:
            if was_connected:
                log("VirtualDJ desconectou; tentando reconectar em segundo plano.")
                was_connected = False
            with STATE.lock:
                STATE.vdj["connected"] = False
                STATE.vdj["playing"] = False
            time.sleep(2.0)  # backoff: sem VDJ, não martela a porta


# ---------------------------------------------------------------------------
# Fonte 2: áudio do sistema (WASAPI loopback, opcional)
# ---------------------------------------------------------------------------
def audio_thread():
    """Captura o áudio que sai do PC (Windows, WASAPI loopback) e estima
    energia por banda + beat/BPM pelos graves.

    Requer os pacotes opcionais pyaudiowpatch e numpy. Sem eles (ou fora
    do Windows), esta fonte fica indisponível e o Bridge segue com
    VirtualDJ/demo. A API do pyaudiowpatch segue o exemplo oficial do
    pacote; a validação real só acontece no PC do usuário.
    """
    if NO_AUDIO or FORCE_DEMO:
        log("Captura de áudio desligada por configuração.")
        return
    try:
        import numpy as np
        import pyaudiowpatch as pyaudio
    except Exception as exc:
        log("Áudio do sistema indisponível (%s). "
            "Para ativar: pip install pyaudiowpatch numpy" % exc)
        return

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

    # normalização adaptativa por banda (pico com decaimento lento)
    peaks = {"low": 1e-6, "mid": 1e-6, "high": 1e-6}
    smooth = {"low": 0.0, "mid": 0.0, "high": 0.0}
    low_avg = 0.0
    last_onset = 0.0
    onset_intervals = []
    beat_number = 0
    beat_phase = 0.0
    bpm_est = 0.0
    last_t = time.time()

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
        rms = float(np.sqrt(np.mean(samples ** 2))) if samples.size else 0.0

        spectrum = np.abs(np.fft.rfft(samples * np.hanning(len(samples))))
        freqs = np.fft.rfftfreq(len(samples), d=1.0 / rate)

        def band(lo, hi):
            mask = (freqs >= lo) & (freqs < hi)
            return float(np.sqrt(np.mean(spectrum[mask] ** 2))) \
                if mask.any() else 0.0

        raw_bands = {"low": band(20, 150), "mid": band(150, 2000),
                     "high": band(2000, 12000)}
        for name, value in raw_bands.items():
            peaks[name] = max(value, peaks[name] * math.exp(-dt / 6.0), 1e-6)
            norm = min(1.0, value / peaks[name])
            # ataque rápido, soltura lenta
            alpha = 0.65 if norm > smooth[name] else 0.18
            smooth[name] += (norm - smooth[name]) * alpha

        overall = min(1.0, 0.55 * smooth["low"] + 0.30 * smooth["mid"]
                      + 0.15 * smooth["high"])
        signal = rms > 0.004

        # onset de grave => candidato a beat
        low_now = raw_bands["low"]
        low_avg += (low_now - low_avg) * 0.06
        if signal and low_now > low_avg * 1.45 and now - last_onset > 0.28:
            if last_onset > 0:
                interval = now - last_onset
                if 0.30 <= interval <= 1.0:  # 60..200 BPM
                    onset_intervals.append(interval)
                    onset_intervals = onset_intervals[-16:]
                    med = sorted(onset_intervals)[len(onset_intervals) // 2]
                    bpm_est = 60.0 / med
            last_onset = now
            beat_number += 1
            beat_phase = 0.0
        elif bpm_est > 0:
            beat_phase = min(1.0, beat_phase + dt * bpm_est / 60.0)

        with STATE.lock:
            STATE.audio.update(
                signal=signal, low=smooth["low"], mid=smooth["mid"],
                high=smooth["high"], overall=overall if signal else 0.0,
                bpm=bpm_est, beat_phase=beat_phase,
                beat_number=beat_number, updated_at=now)


# ---------------------------------------------------------------------------
# Fonte 3: demo sintético (sempre disponível)
# ---------------------------------------------------------------------------
def demo_thread():
    """Beat a 126 BPM com ciclo de 64 beats: intro -> build -> drop ->
    groove -> breakdown -> drop... Energia por banda plausível."""
    start = time.time()
    while True:
        now = time.time()
        beats = (now - start) * DEMO_BPM / 60.0
        beat_number = int(math.floor(beats))
        phase = beats - beat_number
        cycle = beat_number % 64
        if cycle < 8:        # intro
            base, state_hint = 0.35, "LOW_ENERGY"
        elif cycle < 16:     # build-up
            base, state_hint = 0.35 + 0.45 * (cycle - 8) / 8.0, "BUILDUP"
        elif cycle < 32:     # drop / alta energia
            base, state_hint = 0.92, "HIGH_ENERGY"
        elif cycle < 40:     # breakdown
            base, state_hint = 0.30, "BREAKDOWN"
        elif cycle < 48:     # build-up 2
            base, state_hint = 0.40 + 0.45 * (cycle - 40) / 8.0, "BUILDUP"
        else:                # drop final do ciclo
            base, state_hint = 0.95, "HIGH_ENERGY"
        pulse = (1.0 - phase) ** 3
        low = min(1.0, base * (0.55 + 0.65 * pulse))
        mid = min(1.0, base * 0.75)
        high = min(1.0, base * (0.45 + 0.35 * ((phase * 2) % 1.0)))
        overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
        with STATE.lock:
            STATE.demo.update(beat_phase=phase, beat_number=beat_number,
                              low=low, mid=mid, high=high, overall=overall,
                              state_hint=state_hint, updated_at=now)
        time.sleep(0.02)


# ---------------------------------------------------------------------------
# Fusão das fontes + Energy Engine + estados musicais
# ---------------------------------------------------------------------------
def fusion_thread():
    last_source = None
    while True:
        now = time.time()
        with STATE.lock:
            vdj = dict(STATE.vdj)
            audio = dict(STATE.audio)
            demo = dict(STATE.demo)

            audio_fresh = audio["available"] and audio["signal"] \
                and now - audio["updated_at"] < 1.0
            vdj_fresh = vdj["connected"] and now - vdj["updated_at"] < 1.5

            if FORCE_DEMO:
                source = "demo"
            elif vdj_fresh and audio_fresh:
                source = "virtualdj+audio"
            elif vdj_fresh:
                source = "virtualdj"
            elif audio_fresh:
                source = "audio"
            else:
                source = "demo"

            if source.startswith("virtualdj"):
                playing = vdj["playing"]
                bpm = vdj["bpm"]
                phase = vdj["beat_phase"]
                beat_number = vdj["beat_number"]
                deck = vdj["deck"]
                source_ts = vdj.get("beat_ts") or vdj["updated_at"]
            elif source == "audio":
                playing = True
                bpm = audio["bpm"]
                phase = audio["beat_phase"]
                beat_number = audio["beat_number"]
                deck = None
                source_ts = audio["updated_at"]
            else:
                playing = True
                bpm = DEMO_BPM
                phase = demo["beat_phase"]
                beat_number = demo["beat_number"]
                deck = None
                source_ts = demo.get("updated_at") or now

            # PROJECAO DE FASE: a fase lida vale para source_ts; avanca
            # ate o instante de publicacao para a luz pousar no kick
            # audivel, nao no kick de 100+ ms atras.
            beat_age_ms = max(0.0, (now - source_ts) * 1000.0)
            if playing and bpm and bpm > 20.0 and source_ts > 0:
                advance = min((now - source_ts) * bpm / 60.0, 2.0)
                if advance >= 0.0:
                    total = beat_number + phase + advance
                    beat_number = int(math.floor(total))
                    phase = total - beat_number

            if audio_fresh and source != "demo":
                low, mid, high = audio["low"], audio["mid"], audio["high"]
                overall = audio["overall"]
                estimated = False
            elif source == "demo":
                low, mid, high = demo["low"], demo["mid"], demo["high"]
                overall = demo["overall"]
                estimated = True
            else:
                # VirtualDJ sem análise de áudio: energia estimada pelo beat
                pulse = (1.0 - phase) ** 3 if playing else 0.0
                base = 0.85 if playing else 0.0
                low = min(1.0, base * (0.55 + 0.65 * pulse))
                mid = base * 0.75
                high = base * 0.55
                overall = min(1.0, 0.55 * low + 0.30 * mid + 0.15 * high)
                estimated = True

            if not playing:
                low = mid = high = overall = 0.0

            # Energy Engine: 0..100 com ataque rápido e soltura lenta
            target = overall * 100.0
            rate = 2.2 if target > STATE._energy_smooth else 0.55
            STATE._energy_smooth += (target - STATE._energy_smooth) \
                * min(1.0, rate * 0.05)
            festival_energy = STATE._energy_smooth

            # detector de drop: salto de energia após trecho mais baixo
            STATE._overall_history.append((now, overall))
            STATE._overall_history = [
                (t, o) for (t, o) in STATE._overall_history if now - t < 3.0]
            recent_min = min((o for (t, o) in STATE._overall_history
                              if now - t > 0.6), default=overall)
            if (playing and overall > 0.72 and overall - recent_min > 0.28
                    and now - STATE._last_drop_at > 4.0):
                STATE._last_drop_at = now
                STATE._drop_pulse_until = now + 0.6
                log("Drop detectado (fonte: %s)." % source)
            drop = now < STATE._drop_pulse_until

            # estado musical (heurística v1, com permanência mínima)
            if not playing:
                musical = "IDLE"
            elif drop:
                musical = "DROP"
            elif source == "demo":
                musical = demo.get("state_hint", "GROOVE")
            elif festival_energy >= 78:
                musical = "HIGH_ENERGY"
            elif festival_energy >= 55:
                musical = "GROOVE"
            elif festival_energy >= 32:
                musical = "LOW_ENERGY"
            else:
                musical = "BREAKDOWN"

            STATE.data.update(
                timestamp=now, source=source, playing=bool(playing),
                bpm=round(float(bpm), 2), beat_phase=round(float(phase), 4),
                beat_number=int(beat_number),
                beat_detected=bool(playing and phase < 0.12),
                low_energy=round(float(low), 4),
                mid_energy=round(float(mid), 4),
                high_energy=round(float(high), 4),
                overall_energy=round(float(overall), 4),
                festival_energy=round(float(festival_energy), 1),
                musical_state=musical, drop_detected=bool(drop),
                energy_estimated=bool(estimated), deck=deck,
                source_timestamp=round(float(source_ts), 4),
                beat_age_ms=round(float(beat_age_ms), 1))

        if source != last_source:
            log("Fonte de dados ativa: %s" % source)
            last_source = source
        time.sleep(0.02)  # fusao a 50 Hz (fase fresca)


# ---------------------------------------------------------------------------
# Servidor HTTP
# ---------------------------------------------------------------------------
class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def setup(self):
        super().setup()
        # sem Nagle: resposta pequena nao espera o delayed-ACK
        # (auditoria mediu +40 ms no /music com conexao reutilizada)
        try:
            import socket as _socket
            self.connection.setsockopt(
                _socket.IPPROTO_TCP, _socket.TCP_NODELAY, 1)
        except Exception:
            pass

    def log_message(self, fmt, *args):  # silencia o log padrão
        pass

    def _send(self, status, body, content_type):
        data = body.encode("utf-8") if isinstance(body, str) else body
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Methods", "GET, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "*")
        # Página pública (github.io) buscando 127.0.0.1: o Chrome exige
        # este cabeçalho no preflight de Private Network Access.
        self.send_header("Access-Control-Allow-Private-Network", "true")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == "/music":
            self._send(200, json.dumps(STATE.snapshot()),
                       "application/json; charset=utf-8")
        elif path == "/health":
            snap = STATE.snapshot()
            with STATE.lock:
                payload = {
                    "ok": True,
                    "source": snap["source"],
                    "vdj_connected": STATE.vdj["connected"],
                    "audio_available": STATE.audio["available"],
                    "protocol_version": PROTOCOL_VERSION,
                }
            self._send(200, json.dumps(payload),
                       "application/json; charset=utf-8")
        elif path == "/":
            snap = STATE.snapshot()
            html = (
                "<!doctype html><html lang='pt-BR'><head><meta charset='utf-8'>"
                "<title>Festival Bridge</title></head>"
                "<body style='font-family:system-ui;background:#0b0620;"
                "color:#e9e4ff;padding:32px'>"
                "<h1>Festival Bridge</h1>"
                "<p>O Bridge está rodando. Fonte atual: <b>%s</b> · "
                "BPM: <b>%s</b> · Estado: <b>%s</b></p>"
                "<p>Dados ao vivo em <a style='color:#19d3ff' "
                "href='/music'>/music</a>. Deixe esta janela do terminal "
                "aberta enquanto joga; para parar, aperte Ctrl+C nela.</p>"
                "</body></html>"
                % (snap["source"], snap["bpm"], snap["musical_state"]))
            self._send(200, html, "text/html; charset=utf-8")
        else:
            self._send(404, json.dumps({"error": "not found"}),
                       "application/json; charset=utf-8")

    def do_OPTIONS(self):  # preflight CORS, por segurança
        self.send_response(204)
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Methods", "GET, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "*")
        self.send_header("Access-Control-Allow-Private-Network", "true")
        self.send_header("Access-Control-Max-Age", "86400")
        self.send_header("Content-Length", "0")
        self.end_headers()


# ---------------------------------------------------------------------------
# Auto-atualização (GitHub) — nunca trava o Bridge
# ---------------------------------------------------------------------------
def self_update():
    """Se houver versão nova do Bridge no GitHub, baixa, troca o arquivo
    e reinicia o processo. Qualquer falha = segue com a versão atual."""
    if os.environ.get("FESTIVAL_NO_UPDATE", "") == "1":
        return
    if os.environ.get("FESTIVAL_BRIDGE_UPDATED", "") == "1":
        return  # já reiniciamos uma vez nesta execução; sem loop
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
        # sanidade: precisa parecer o Bridge e compilar como Python
        if b"Festival Bridge" not in new or b"def main" not in new:
            log("Auto-atualização ignorada: arquivo baixado não parece o Bridge.")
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
    log("Festival Bridge iniciando na porta %d..." % BRIDGE_PORT)
    if FORCE_DEMO:
        log("Modo demo FORÇADO (FESTIVAL_FORCE_DEMO=1).")
    for target, name in ((vdj_thread, "vdj"), (audio_thread, "audio"),
                         (demo_thread, "demo"), (fusion_thread, "fusion")):
        threading.Thread(target=target, name=name, daemon=True).start()
    server = ThreadingHTTPServer(("127.0.0.1", BRIDGE_PORT), Handler)
    log("Pronto: http://127.0.0.1:%d/music  (Ctrl+C para parar)" % BRIDGE_PORT)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        log("Festival Bridge encerrado.")


if __name__ == "__main__":
    main()
