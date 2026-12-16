#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Testes do Festival Music Engine (Bridge v3) — só stdlib (numpy, se
presente, é usado num cenário e pulado sem ele).

  python3 tools/test_music_engine.py

Parte 1: máquina de estados pura com relógio/beat sintéticos
(buildup->drop por cue, drop por impacto, breakdown->groove sem falso
drop, deck audível sem ping-pong, groove estável, parsers/capability)
+ v3: silêncio estrutural em 2 estágios (respiro/blackout,
conservador: groove e breakdown curto sem falso positivo),
envelopes de instrumentos,
autocalibração com offset conhecido, análise de faixa com WAV
sintético e evidência da análise na máquina de estados.
Parte 2: integração — Bridge em modo demo e Bridge contra um mock do
NetworkControlPlugin do VirtualDJ (com get_filepath/get_loaded_song
apontando p/ um WAV sintético), conferindo /music, /health e
/events (SSE) e os campos do contrato v3.

Imprime métricas (erro de timing em ms/beats) e PASS/FAIL por cenário;
exit code 0 só se tudo passar.
"""

import http.client
import importlib.util
import json
import math
import os
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import wave
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
BRIDGE_PATH = os.path.join(HERE, "..", "bridge", "festival_bridge.py")

spec = importlib.util.spec_from_file_location("festival_bridge",
                                              BRIDGE_PATH)
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)  # import NÃO sobe servidor

RESULTS = []


def report(name, ok, detail):
    RESULTS.append((name, ok))
    print("[%s] %s — %s" % ("PASS" if ok else "FAIL", name, detail))


# ---------------------------------------------------------------------------
# Simulador sintético da máquina de estados
# ---------------------------------------------------------------------------
BPM = 128.0
BEAT_DUR = 60.0 / BPM
DT = 0.01


def simulate(total_beats, profile, cues=None):
    """profile(beatpos) -> dict(energy, low_base, mid, trend, filter,
    eq_low). low ganha pulso de kick por fase, como áudio real."""
    machine = bridge.MusicStateMachine()
    states = []       # (beatpos, state)
    armed_seen = []
    t = 0.0
    while t * BPM / 60.0 <= total_beats:
        beatpos = t * BPM / 60.0
        phase = beatpos - math.floor(beatpos)
        p = profile(beatpos)
        low = min(1.0, p["low_base"] * (0.55 + 0.65 * (1.0 - phase) ** 3))
        snap = machine.update({
            "now": t, "playing": True, "bpm": BPM, "beatpos": beatpos,
            "energy": p["energy"], "low": low, "mid": p["mid"],
            "high": p.get("high", 0.4), "trend": p.get("trend", 0.0),
            "flux": p.get("flux", 0.7 if phase < 0.1 else 0.1),
            "kick": p.get("kick", 0.85 if phase < 0.1 else 0.1),
            "filter": p.get("filter", 0.5), "eq_low": p.get("eq_low"),
            "cues": cues or [], "deck": p.get("deck", 1),
            "track_key": p.get("track_key", "sim|sim"),
        })
        states.append((beatpos, snap["musical_state"]))
        if snap["drop_armed"]:
            armed_seen.append((beatpos, snap["beats_to_drop"]))
        t += DT
    return machine, states, armed_seen


def drops(machine):
    return [e for e in machine.events if e["type"] == "drop_impact"]


def test_cue_drop():
    def profile(b):
        if b < 32:
            return dict(energy=60, low_base=0.60, mid=0.5)
        if b < 64:
            k = (b - 32) / 32.0
            return dict(energy=45 + 35 * k, low_base=0.30, mid=0.55,
                        trend=0.6, filter=0.30 + 0.20 * k, eq_low=0.3)
        return dict(energy=95, low_base=0.90, mid=0.8)
    cues = [{"pos": 16.0, "name": "Intro"}, {"pos": 64.0, "name": "Drop"}]
    machine, states, armed = simulate(84, profile, cues)
    d = drops(machine)
    buildups = [e for e in machine.events if e["type"] == "buildup_start"]
    if not d:
        report("1 buildup->drop por cue", False, "nenhum drop_impact")
        return
    err_beats = abs(d[0]["beat"] - 64.0)
    err_ms = abs(d[0]["timestamp"] - 64.0 * BEAT_DUR) * 1000.0
    ok = (len(d) == 1 and err_beats < 0.01 and err_ms < 25.0
          and buildups and 32.0 <= buildups[0]["beat"] <= 48.0
          and armed and states[-1][1] == "HIGH_ENERGY")
    report("1 buildup->drop por cue", ok,
           "buildup_start no beat %.0f, drop_impact beat %.3f "
           "(erro %.3f beats / %.1f ms), armado a partir do beat %.0f, "
           "estado final %s"
           % (buildups[0]["beat"] if buildups else -1, d[0]["beat"],
              err_beats, err_ms, armed[0][0] if armed else -1,
              states[-1][1]))


def test_impact_drop():
    def profile(b):
        if b < 48:
            return dict(energy=35, low_base=0.13, mid=0.40)
        return dict(energy=92, low_base=0.85, mid=0.80)
    machine, states, _ = simulate(68, profile)
    d = drops(machine)
    if not d:
        report("2 drop por impacto no downbeat", False,
               "nenhum drop_impact")
        return
    err_beats = abs(d[0]["beat"] - 48.0)
    err_ms = abs(d[0]["timestamp"] - 48.0 * BEAT_DUR) * 1000.0
    before = [s for b, s in states if 40 <= b < 47][-1]
    ok = len(d) == 1 and err_beats < 0.01 and err_ms < 25.0 \
        and before == "BREAKDOWN" and states[-1][1] == "HIGH_ENERGY"
    report("2 drop por impacto no downbeat", ok,
           "antes=%s, drop_impact beat %.3f (erro %.3f beats / %.1f ms), "
           "estado final %s" % (before, d[0]["beat"], err_beats, err_ms,
                                states[-1][1]))


def test_breakdown_groove():
    def profile(b):
        if b < 32:
            return dict(energy=30, low_base=0.09, mid=0.40)
        if b < 48:
            k = (b - 32) / 16.0
            return dict(energy=30 + 32 * k, low_base=0.09 + 0.41 * k,
                        mid=0.45, trend=0.2)
        return dict(energy=62, low_base=0.50, mid=0.50)
    machine, states, _ = simulate(72, profile)
    d = drops(machine)
    seen = {s for _, s in states}
    ok = not d and "BREAKDOWN" in seen and states[-1][1] == "GROOVE"
    report("3 breakdown->groove sem falso drop", ok,
           "drops=%d, estados vistos=%s, final=%s"
           % (len(d), sorted(seen), states[-1][1]))


def test_deck_selector():
    sel = bridge.AudibleDeckSelector()
    changes = []
    last = None

    def step(t, v1, v2):
        nonlocal last
        deck = sel.update(t, {1: {"playing": True, "volume": v1},
                              2: {"playing": True, "volume": v2}})
        if last is not None and deck != last:
            changes.append((t, deck))
        last = deck
        return deck

    t = 0.0
    while t < 2.0:                      # deck 1 manda
        step(t, 0.70, 0.65)
        t += 0.1
    while t < 8.0:                      # desafiante oscila: sem ping-pong
        step(t, 0.60, 0.80 if int(t * 2) % 2 == 0 else 0.55)
        t += 0.1
    while t < 11.0:                     # desafiante sustenta: troca 1x
        step(t, 0.60, 0.85)
        t += 0.1
    while t < 14.0:                     # deck 1 volta por cima: troca 1x
        step(t, 0.90, 0.60)
        t += 0.1
    ok = len(changes) == 2 and changes[0][1] == 2 and changes[1][1] == 1
    report("4 deck audível sem ping-pong", ok,
           "trocas=%s (esperado: 2, só nas sustentadas)"
           % [(round(t, 1), d) for t, d in changes])


def test_groove_stable():
    def profile(b):
        return dict(energy=62 + 3 * math.sin(b / 5.0), low_base=0.55,
                    mid=0.50, trend=0.05 * math.sin(b / 5.0))
    machine, states, _ = simulate(128, profile)
    after = {s for b, s in states if b >= 16}
    transitions = sum(1 for i in range(1, len(states))
                      if states[i][1] != states[i - 1][1]
                      and states[i][0] >= 16)
    ok = after == {"GROOVE"} and not drops(machine) and transitions == 0
    report("5 groove estável sem oscilar", ok,
           "estados após beat 16=%s, transições=%d, drops=%d"
           % (sorted(after), transitions, len(drops(machine))))


def test_parsers_capability():
    cache = bridge.CapabilityCache()
    script = "deck 1 get_song_event next volume"
    disabled_at = None
    for i in range(1, 6):
        if cache.record(script, False):
            disabled_at = i
    checks = [
        bridge.parse_normalized("0.75") == (True, 0.75),
        bridge.parse_normalized("75") == (True, 0.75),
        abs(bridge.parse_normalized("-12")[1] - 0.8) < 1e-9,
        bridge.parse_time_s("125000") == (True, 125.0),
        bridge.parse_time_s("2:05") == (True, 125.0),
        bridge.parse_float("lixo")[0] is False,
        bridge.parse_bool("true") == (True, True),
        disabled_at == 3 and cache.is_disabled(
            "deck 2 get_song_event current volume"),
    ]
    report("6 parsers tolerantes + capability cache", all(checks),
           "checks=%s, verbo desativado na falha nº %s"
           % (checks, disabled_at))


def test_silence_detector():
    """Fase 10: silêncio estrutural conservador em 2 estágios.
    (1) groove 128 BPM com gaps entre kicks + breakdown de 1 beat:
    zero falso positivo (nem respiro); gap de 2 beats: só respiro.
    (2) corte real >= 2 s: respiro antes do blackout. (3) saída no
    kick, sem tempo mínimo. Calibração: blackout exige >= 2,5 beats
    E >= 1,35 s desde o último som (o maior manda, por BPM)."""

    def run(bpm, total_beats, level_at, onset_at):
        det = bridge.SilenceDetector()
        stages = {}
        events = []
        b = 0.0
        while b <= total_beats:
            silence, stage, ev, ev_beat, _ = det.update(
                b * 60.0 / bpm, b, True, level_at(b),
                onset=onset_at(b), bpm=bpm)
            assert silence == (stage == 2)
            stages[round(b, 2)] = stage
            if ev:
                events.append((ev, round(ev_beat, 2)))
            b += 0.01
        return stages, events

    def groove_level(missing=()):
        def level_at(b):
            if math.floor(b) in missing:
                return 0.01
            return 0.75 if (b % 1.0) < 0.55 else 0.02
        return level_at

    def groove_onset(missing=()):
        def onset_at(b):
            if math.floor(b) in missing:
                return 0.0
            return 0.9 if (b % 1.0) < 0.06 else 0.0
        return onset_at

    # (1a) groove estável 128 BPM: gap quieto entre kicks toda batida
    stages, events = run(128.0, 32.0, groove_level(), groove_onset())
    ok_groove = max(stages.values()) == 0 and not events
    # (1b) breakdown curto: 1 kick perdido (beat 17), volta no 18
    stages1, events1 = run(128.0, 24.0, groove_level({17}),
                           groove_onset({17}))
    ok_one = max(stages1.values()) == 0 and not events1
    # (1c) 2 kicks perdidos: respiro (estágio 1), NUNCA blackout
    stages2, events2 = run(128.0, 24.0, groove_level({17, 18}),
                           groove_onset({17, 18}))
    ok_two = (max(stages2.values()) == 1
              and [e for e, _ in events2]
              == ["silence_breath", "silence_breath_end"]
              and abs(events2[1][1] - 19.0) < 0.05)
    report("7a silêncio: groove/breakdown curto sem falso positivo",
           ok_groove and ok_one and ok_two,
           "groove128 max_stage=%d eventos=%s | 1 kick perdido "
           "max_stage=%d eventos=%s | 2 kicks perdidos max_stage=%d "
           "eventos=%s"
           % (max(stages.values()), events, max(stages1.values()),
              events1, max(stages2.values()), events2))

    # (2)+(3) corte real: último kick no 16, quieto até o kick do 21
    # (4,45 beats quietos = ~2,1 s a 128 BPM): respiro -> blackout,
    # saída imediata no kick do 21
    def cut_level(b):
        if b < 16.0:
            return 0.75 if (b % 1.0) < 0.55 else 0.02
        if b < 16.55:
            return 0.75
        if b < 21.0:
            return 0.01
        return 0.80

    def cut_onset(b):
        return 0.9 if (b < 17.0 or b >= 21.0) and (b % 1.0) < 0.06 \
            else 0.0

    stages3, events3 = run(128.0, 24.0, cut_level, cut_onset)
    breath_at = [bt for e, bt in events3 if e == "silence_breath"]
    start_at = [bt for e, bt in events3 if e == "silence_start"]
    end_at = [bt for e, bt in events3 if e == "silence_end"]
    ok_cut = (len(breath_at) == 1 and 18.2 <= breath_at[0] <= 18.6
              and len(start_at) == 1 and 19.2 <= start_at[0] <= 19.7
              and breath_at[0] < start_at[0]
              and stages3[20.5] == 2 and stages3[21.1] == 0
              and len(end_at) == 1 and abs(end_at[0] - 21.0) < 0.05)
    # calibração por BPM: 90 BPM manda o beat (2,5 beats = 1,67 s);
    # 160 BPM manda o segundo (1,35 s = 3,6 beats)
    calib = {}
    for bpm in (90.0, 160.0):
        st, ev = run(bpm, 16.0,
                     lambda b: 0.70 if b < 8.0 else 0.01,
                     lambda b: 0.0)
        calib[bpm] = [bt for e, bt in ev if e == "silence_start"]
    ok_calib = (calib[90.0] and calib[90.0][0] >= 10.5
                and calib[160.0] and calib[160.0][0] >= 11.55)
    # consenso de fontes: uma fonte ouvindo música veta o silêncio
    ok_consensus = (
        bridge.combine_silence_level([0.01, 0.80]) == 0.80
        and bridge.combine_silence_level([0.01, 0.02]) == 0.02
        and bridge.combine_silence_level([None, 0.5]) == 0.5
        and bridge.combine_silence_level([]) is None)
    # onset moderado (0,4) encerra o respiro, mas não o blackout;
    # onset forte (0,9) encerra o blackout mesmo sem nível
    _, ev_breath = run(128.0, 22.0, groove_level({17, 18}),
                       lambda b: 0.4 if 19.0 <= b < 19.06
                       else groove_onset({17, 18})(b))
    _, ev_black = run(128.0, 24.0, cut_level,
                      lambda b: 0.4 if 20.0 <= b < 20.06
                      else cut_onset(b))
    ok_onset_exit = (
        [e for e, _ in ev_breath]
        == ["silence_breath", "silence_breath_end"]
        and [e for e, _ in ev_black]
        == ["silence_breath", "silence_start", "silence_end"])
    report("7b silêncio: corte real respiro->blackout, saída no kick",
           ok_cut and ok_calib and ok_consensus and ok_onset_exit,
           "eventos=%s (respiro ~18,4 blackout ~19,4 saída 21,0) "
           "blackout@90bpm=%s @160bpm=%s consenso_max=%s"
           % (events3, calib[90.0], calib[160.0], ok_consensus))


def test_instruments():
    env = bridge.InstrumentEnvelopes()
    dt = 0.02
    rec = []  # (beatpos, env)
    step = 0
    while step * dt < 5.0:  # 10 beats a 120 BPM
        t = step * dt
        beat = t * 2.0
        phase = beat % 1.0
        if beat < 6:  # kick no beat, snare no contratempo, hat/bass fixos
            levels = {"low": 0.85 if phase < 0.3 else 0.45,
                      "bass": 0.70, "mid": 0.30,
                      "snare": 0.70 if 0.5 <= phase < 0.8 else 0.25,
                      "hat": 0.75}
            fluxes = {"kick": 1.0 if phase < 0.04 else 0.01,
                      "snare": 1.0 if 0.5 <= phase < 0.54 else 0.01,
                      "hat": 0.35}
        else:         # vocal sustentado, sem kick
            levels = {"low": 0.15, "bass": 0.20, "mid": 0.75,
                      "snare": 0.20, "hat": 0.20}
            fluxes = {"kick": 0.01, "snare": 0.01, "hat": 0.05}
        rec.append((beat, env.update(dt, levels, fluxes=fluxes)))
        step += 1

    def peak(name, lo, hi):
        return max(e[name] for b, e in rec if lo <= b < hi)

    def mean(name, lo, hi):
        vals = [e[name] for b, e in rec if lo <= b < hi]
        return sum(vals) / len(vals)

    kick_peak = peak("kick", 2.0, 2.15)
    kick_tail = peak("kick", 2.75, 2.95)
    snare_peak = peak("snare", 2.5, 2.65)
    snare_at_kick = peak("snare", 2.0, 2.15)
    hat_mean = mean("hat", 2.0, 6.0)
    bass_mean = mean("bass", 2.0, 6.0)
    vocal_late = mean("vocal", 8.0, 10.0)
    vocal_early = mean("vocal", 2.0, 6.0)
    ok = (kick_peak > 0.65 and kick_tail < 0.4 * kick_peak
          and snare_peak > 0.55 and snare_at_kick < 0.35
          and hat_mean > 0.35 and bass_mean > 0.55
          and vocal_late > 0.5 and vocal_late > vocal_early + 0.2)
    report("8 instrumentos sintéticos (kick/snare/hat/bass/vocal)", ok,
           "kick pico=%.2f cauda=%.2f snare pico=%.2f no-kick=%.2f "
           "hat=%.2f bass=%.2f vocal=%.2f->%.2f"
           % (kick_peak, kick_tail, snare_peak, snare_at_kick,
              hat_mean, bass_mean, vocal_early, vocal_late))


def test_autocalibration():
    bpm = 128.0
    beat_dur = 60.0 / bpm
    results = {}
    for label, offset_ms in (("+40ms", 40.0), ("-35ms", -35.0)):
        cal = bridge.AutoCalibrator()
        jitter = [-6, -2, 3, 5, -4, 1, 0, 4, -5, 2, -1, 6, -3, 0, 2, -2]
        for i in range(16):
            beat = 100 + i
            err_s = (offset_ms + jitter[i]) / 1000.0
            cal.observe_kick(beat * beat_dur + err_s,
                             beat + err_s / beat_dur, bpm)
        results[label] = cal.snapshot(116 * beat_dur + 0.1)
    cal = bridge.AutoCalibrator()  # fases aleatórias: sem confiança
    for i in range(16):
        err_ms = ((i * 137) % 400) - 200
        cal.observe_kick(i * beat_dur + err_ms / 1000.0,
                         i + err_ms / 1000.0 / beat_dur, bpm)
    random_result = cal.snapshot(16 * beat_dur + 0.1)
    empty = bridge.AutoCalibrator().snapshot(1000.0)
    ok = (results["+40ms"][0] is not None
          and abs(results["+40ms"][0] - 40.0) <= 10.0
          and results["+40ms"][1] >= 0.6
          and results["-35ms"][0] is not None
          and abs(results["-35ms"][0] + 35.0) <= 10.0
          and random_result[0] is None and random_result[1] < 0.6
          and empty == (None, 0.0))
    report("9 autocalibração recupera offset conhecido", ok,
           "+40ms->%s -35ms->%s aleatório->%s vazio->%s"
           % (results["+40ms"], results["-35ms"], random_result, empty))


def make_wav(path, segments, rate=22050):
    """segments: [(dur_s, [(freq, amp), ...]), ...] -> WAV 16-bit mono"""
    frames = []
    t0 = 0.0
    for dur, tones in segments:
        n = int(dur * rate)
        for i in range(n):
            t = t0 + i / rate
            v = sum(amp * math.sin(2 * math.pi * f * t)
                    for f, amp in tones)
            frames.append(struct.pack(
                "<h", int(max(-1.0, min(1.0, v)) * 32767)))
        t0 += dur
    with wave.open(path, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(rate)
        wf.writeframes(b"".join(frames))


def test_track_analysis():
    tmp = tempfile.mkdtemp(prefix="festival-analysis-")
    wav_path = os.path.join(tmp, "track.wav")
    # 120 BPM: quieto 0-12 beats, silêncio estrutural 12-16
    # (4 beats = 2 s), drop grave no 16
    make_wav(wav_path, [(6.0, [(440, 0.12)]), (2.0, []),
                        (6.0, [(55, 0.75), (110, 0.25)])])
    samples, rate, decoder = bridge.decode_audio_file(wav_path)
    result = bridge.analyze_samples(samples, rate, 120.0, 0.0, 0.0) \
        if samples is not None else {"ready": False}
    payload, strength = bridge.analysis_payload(result, 8.0)
    # segmento curto (1 beat de silêncio) NÃO vira previsão
    short_path = os.path.join(tmp, "short.wav")
    make_wav(short_path, [(6.0, [(440, 0.12)]), (0.5, []),
                          (6.0, [(55, 0.75), (110, 0.25)])])
    s_samples, s_rate, _ = bridge.decode_audio_file(short_path)
    short_result = bridge.analyze_samples(s_samples, s_rate, 120.0,
                                          0.0, 0.0) \
        if s_samples is not None else {"ready": False}
    short_payload, _ = bridge.analysis_payload(short_result, 8.0)
    fake_mp3 = os.path.join(tmp, "track.mp3")
    with open(fake_mp3, "wb") as fh:
        fh.write(b"not an mp3 at all")
    no_samples, _, reason = bridge.decode_audio_file(fake_mp3)
    sil = result.get("silences") or [{}]
    ok = (result.get("ready") and result["drops"]
          and result["drops"][0]["beat"] == 16.0
          and abs(sil[0].get("start_beat", -99) - 12.0) <= 0.75
          and abs(sil[0].get("end_beat", -99) - 16.0) <= 0.75
          and sil[0].get("duration_beats", 0) >= 2.5
          and payload["ready"] and payload["next_drop_beat"] == 16.0
          and abs(payload["beats_to_drop"] - 8.0) < 0.01
          and abs(payload["beats_to_silence"] - 4.0) <= 0.75
          and payload["next_silence_duration_beats"] >= 2.5
          and not short_result.get("silences")
          and short_payload["beats_to_silence"] is None
          and short_payload["next_silence_duration_beats"] is None
          and no_samples is None)
    report("10 análise de faixa (WAV sintético: drop+silêncio)", ok,
           "decoder=%s drops=%s silêncios=%s payload@10=%s força=%s "
           "mp3-sem-decoder=%r"
           % (decoder, result.get("drops"), result.get("silences"),
              payload, strength, reason)
           + " curto1beat_silences=%s" % short_result.get("silences"))


def test_machine_silence_analysis():
    def run(cues, energy_after_18):
        machine = bridge.MusicStateMachine()
        armed_at_10 = None
        b = 0.0
        while b <= 40.0:
            if b < 16:
                energy, low_base, mid, sil = 62, 0.55, 0.5, 0.70
            elif b < 20:
                energy, low_base, mid, sil = 20, 0.05, 0.05, 0.01
            elif b < 36:
                energy, low_base, mid, sil = energy_after_18, 0.55, 0.5, 0.85
            else:
                energy, low_base, mid, sil = 92, 0.90, 0.8, 0.85
            phase = b % 1.0
            low = min(1.0, low_base * (0.55 + 0.65 * (1 - phase) ** 3))
            snap = machine.update({
                "now": b * 0.5, "playing": True, "bpm": 120.0,
                "beatpos": b, "energy": energy, "low": low, "mid": mid,
                "high": 0.4, "trend": 0.0, "filter": 0.5,
                "cues": cues, "deck": 1, "track_key": "sim|sim",
                "silence_level": sil, "silence_onset": 0.0,
                # analysis_payload mantém o drop até 0,5 beat após cruzar
                "analysis_next_drop_beat": 20.0 if b < 20.5 else None,
            })
            if abs(b - 10.0) < 0.005:
                armed_at_10 = (snap["drop_armed"], snap["beats_to_drop"],
                               snap["silence"])
            b += 0.01
        return machine, armed_at_10

    machine, armed = run([], 90)
    ev = {(e["type"], round(e["beat"], 1)) for e in machine.events}
    # respiro antes do blackout; silence_start é a DECLARAÇÃO do
    # estágio 2 (~18,7), não o início do trecho quieto (16)
    ok_analysis = (armed[0] and abs(armed[1] - 10.0) < 0.1
                   and any(e == "silence_breath" and 18.0 <= bt <= 18.6
                           for e, bt in ev)
                   and any(e == "silence_start" and 18.6 <= bt <= 19.0
                           for e, bt in ev)
                   and ("silence_end", 20.0) in ev
                   and ("drop_impact", 20.0) in ev)
    # energia pós-silêncio abaixo dos limiares de impacto/análise:
    # se disparar drop no 20, foi a previsão (não pode, cue manda)
    machine2, armed2 = run([{"pos": 32.0, "name": "Drop"}], 50)
    drop_beats = [round(e["beat"], 1) for e in machine2.events
                  if e["type"] == "drop_impact"]
    # cue manda: countdown vem do cue e a análise NÃO dispara no 20
    ok_cue = (abs(armed2[1] - 22.0) < 0.1 and 20.0 not in drop_beats
              and 32.0 in drop_beats)
    report("11 máquina: silêncio + análise (cue nomeado manda)",
           ok_analysis and ok_cue,
           "análise: armado@10=%s eventos=%s | com cue: beats_to_drop@10"
           "=%s drops=%s" % (armed, sorted(ev), armed2[1], drop_beats))


def test_audio_band_stats():
    try:
        import numpy as np
    except ImportError:
        report("12 bandas finas do áudio (FFT)", True,
               "numpy ausente neste ambiente; cenário pulado")
        return
    freqs = np.fft.rfftfreq(2048, d=1.0 / 48000)
    spectrum = np.zeros(len(freqs), dtype=np.float32)
    spectrum[(freqs >= 40) & (freqs < 100)] = 10.0  # só grave
    prev = np.zeros(len(freqs), dtype=np.float32)
    low_level, low_flux = bridge._spectrum_band_stats(
        spectrum, prev, (freqs >= 20) & (freqs < 120))
    hat_level, hat_flux = bridge._spectrum_band_stats(
        spectrum, prev, (freqs >= 6000) & (freqs < 14000))
    ok = low_level > 1.0 and low_flux > 0.5 \
        and hat_level == 0.0 and hat_flux == 0.0
    report("12 bandas finas do áudio (FFT)", ok,
           "grave nível=%.2f fluxo=%.2f | hat nível=%.2f fluxo=%.2f"
           % (low_level, low_flux, hat_level, hat_flux))


# ---------------------------------------------------------------------------
# Integração: Bridge real (subprocess) demo + mock do VirtualDJ
# ---------------------------------------------------------------------------
def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def get_json(port, path, timeout=3.0):
    with urllib.request.urlopen(
            "http://127.0.0.1:%d%s" % (port, path), timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8"))


def read_sse_frames(port, want=3, timeout=4.0):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=timeout)
    conn.request("GET", "/events")
    resp = conn.getresponse()
    headers = {k.lower(): v for k, v in resp.getheaders()}
    frames = []
    deadline = time.time() + timeout
    try:
        while len(frames) < want and time.time() < deadline:
            line = resp.readline().decode("utf-8", "replace").strip()
            if line.startswith("data:"):
                frames.append(json.loads(line[5:].strip()))
    finally:
        conn.close()
    return headers, frames


V2_FIELDS = ["protocol_version", "signal_quality", "track_title",
             "track_artist", "position_s", "remain_s", "total_s",
             "song_pos", "crossfader", "deck_volume", "master_level",
             "eq_low", "eq_mid", "eq_high", "filter", "next_cue_name",
             "beats_to_next_cue", "beats_to_drop", "drop_armed",
             "energy_trend", "phrase_beat", "events", "event_seq"]
V3_FIELDS = ["silence", "silence_stage", "instruments", "hand",
             "auto_offset_ms", "auto_offset_confidence", "analysis"]


def v3_shape_ok(music):
    return bool(music) and isinstance(music.get("silence"), bool) \
        and music.get("silence_stage") in (0, 1, 2) \
        and music["silence"] == (music["silence_stage"] == 2) \
        and set(music.get("instruments") or {}) == \
        {"kick", "snare", "hat", "bass", "vocal"} \
        and all(0.0 <= v <= 1.0 for v in music["instruments"].values()) \
        and set(music.get("hand") or {}) == \
        {"filter", "eq_low", "eq_mid", "eq_high", "crossfader",
         "deck_volume"} \
        and set(music.get("analysis") or {}) == \
        {"ready", "beats_to_drop", "beats_to_silence", "next_drop_beat",
         "next_silence_duration_beats", "segment_now", "segment_next"}
V1_FIELDS = ["type", "timestamp", "source", "playing", "bpm",
             "beat_phase", "beat_number", "beat_detected", "low_energy",
             "mid_energy", "high_energy", "overall_energy",
             "festival_energy", "musical_state", "drop_detected",
             "energy_estimated", "deck", "source_timestamp", "beat_age_ms"]


def start_bridge(env_extra):
    port = free_port()
    env = dict(os.environ)
    env.update({"FESTIVAL_BRIDGE_PORT": str(port),
                "FESTIVAL_NO_UPDATE": "1", "FESTIVAL_NO_AUDIO": "1"})
    env.update(env_extra)
    proc = subprocess.Popen(
        [sys.executable, BRIDGE_PATH], env=env,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    return proc, port


def wait_music(port, predicate, timeout=10.0):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        try:
            last = get_json(port, "/music", timeout=2.0)
            if predicate(last):
                return last
        except Exception:
            pass
        time.sleep(0.15)
    return last


def test_demo_integration():
    proc, port = start_bridge({"FESTIVAL_FORCE_DEMO": "1"})
    try:
        music = wait_music(port, lambda m: m["source"] == "demo"
                           and m["playing"])
        headers, frames = read_sse_frames(port)
        health = get_json(port, "/health")
        ok = bool(music) and music["protocol_version"] == 3 \
            and music["signal_quality"] == "demo" \
            and "DEMO" in (music["track_title"] or "") \
            and music["musical_state"] in bridge.MusicStateMachine.STATES \
            and all(f in music for f in V1_FIELDS + V2_FIELDS + V3_FIELDS) \
            and v3_shape_ok(music) \
            and music["auto_offset_ms"] is None \
            and music["analysis"]["ready"] is False \
            and music["hand"]["filter"] is not None \
            and len(frames) >= 3 \
            and "text/event-stream" in headers.get("content-type", "") \
            and headers.get("access-control-allow-private-network") == "true" \
            and health["ok"] and health["source"] == "demo"
        report("13 integração demo (/music /health /events SSE)", ok,
               "state=%s bpm=%s frames_sse=%d event_seq=%s silence=%s "
               "instruments=%s"
               % (music and music["musical_state"], music and music["bpm"],
                  len(frames), music and music["event_seq"],
                  music and music["silence"],
                  music and music["instruments"]))
    finally:
        proc.terminate()
        proc.wait(timeout=5)


class MockVdj(BaseHTTPRequestHandler):
    """Mock do NetworkControlPlugin: deck 1 tocando a 128 BPM a partir
    do beat 100, cue 'Drop' no beat 132, espectro/VU/EQ respondendo."""
    start = time.time()
    queries = 0
    lock = threading.Lock()
    filepath = ""  # WAV sintético; get_filepath vazio força o fallback

    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        qs = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
        script = (qs.get("script") or [""])[0]
        with MockVdj.lock:
            MockVdj.queries += 1
        elapsed = time.time() - MockVdj.start
        beatpos = 100.0 + elapsed * 128.0 / 60.0
        cues = {1: (132.0, "Drop"), 2: (116.0, "Intro")}
        body = self._answer(script, beatpos, cues, elapsed)
        data = body.encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _answer(self, script, beatpos, cues, elapsed):
        s = script.lower()
        deck2 = s.startswith("deck 2")
        if "get_beatpos" in s:
            return "50.0" if deck2 else "%.4f" % beatpos
        if "get_bpm" in s:
            return "128.0"
        if s.endswith(" play"):
            return "false" if deck2 else "true"
        if "get_volume" in s:
            return "0.0" if deck2 else "0.9"
        if s == "crossfader":
            return "0.25"
        if "get_vu_meter" in s:
            return "0.8"
        if "get_spectrum_band" in s:
            return "0.7"
        if "eq_low" in s or "eq_mid" in s or "eq_high" in s:
            return "0.5"
        if s.endswith(" filter"):
            return "0.5"
        if "get_time" in s and "elapsed" in s:
            return str(int(elapsed * 1000))
        if "get_time" in s and "remain" in s:
            return "180000"
        if "get_time" in s and "total" in s:
            return "240000"
        if "get_firstbeat" in s:
            return "0"
        if "get_songlength" in s:
            return "240"
        if "song_pos" in s:
            return "0.25"
        if "cue_countdown name" in s:
            future = [(p, n) for p, n in cues.values() if p > beatpos]
            return min(future)[1] if future else ""
        if "cue_countdown" in s:
            future = [p for p, _ in cues.values() if p > beatpos]
            return "%.3f" % (min(future) - beatpos) if future else "0"
        if "get_song_event next volume" in s:
            return "0.9"
        if "get_song_event current volume" in s:
            return "0.6"
        if "get_activedeck" in s:
            return "1"
        if "get_filepath" in s:
            return ""  # força o fallback get_loaded_song 'fullpath'
        if "get_loaded_song" in s:
            return MockVdj.filepath
        if "get_title" in s:
            return "Outra Faixa" if deck2 else "Mock Track"
        if "get_artist" in s:
            return "Mock Artist"
        if "cue_pos" in s:
            n = int(s.split()[3])
            return str(cues.get(n, (0.0, ""))[0])
        if "cue_name" in s:
            n = int(s.split()[3])
            return cues.get(n, (0.0, ""))[1]
        return ""


def test_mock_vdj_integration():
    # WAV da "faixa" do mock: beatpos 100 em t=0, 128 BPM ->
    # silêncio em t=6..7,5 s (beats 112,8..116), drop grave no beat 116
    tmp = tempfile.mkdtemp(prefix="festival-mock-")
    wav_path = os.path.join(tmp, "mock-track.wav")
    make_wav(wav_path, [(6.0, [(440, 0.12)]), (1.5, []),
                        (4.5, [(55, 0.75), (110, 0.25)])])
    MockVdj.filepath = wav_path
    MockVdj.start = time.time()
    MockVdj.queries = 0
    mock = ThreadingHTTPServer(("127.0.0.1", 0), MockVdj)
    mock_port = mock.server_address[1]
    threading.Thread(target=mock.serve_forever, daemon=True).start()
    proc, port = start_bridge({"VDJ_HOST": "127.0.0.1",
                               "VDJ_PORT": str(mock_port)})
    try:
        music = wait_music(
            port,
            lambda m: m["source"] == "virtualdj"
            and m["signal_quality"] == "vdj+spectrum"
            and m["track_title"] == "Mock Track"
            and m["crossfader"] is not None
            and m["beats_to_drop"] is not None
            and m.get("analysis", {}).get("next_drop_beat") == 116.0,
            timeout=15.0)
        headers, frames = read_sse_frames(port)
        health = get_json(port, "/health")
        q0 = MockVdj.queries
        time.sleep(2.0)
        qps = (MockVdj.queries - q0) / 2.0
        filled = [f for f in ("track_artist", "position_s", "remain_s",
                              "total_s", "song_pos", "deck_volume",
                              "master_level", "eq_low", "eq_mid",
                              "eq_high", "filter", "next_cue_name",
                              "beats_to_next_cue")
                  if music and music.get(f) is not None]
        analysis = (music or {}).get("analysis") or {}
        ok = bool(music) and music["source"] == "virtualdj" \
            and music["signal_quality"] == "vdj+spectrum" \
            and music["playing"] and music["deck"] == 1 \
            and abs(music["bpm"] - 128.0) < 0.1 \
            and music["drop_armed"] is True \
            and 0 < music["beats_to_drop"] <= 32.0 \
            and len(filled) >= 12 and len(frames) >= 3 \
            and health["vdj_connected"] is True and qps < 130.0 \
            and v3_shape_ok(music) and music["silence"] is False \
            and music["auto_offset_ms"] is None \
            and all(music["hand"][k] is not None for k in music["hand"]) \
            and analysis.get("ready") is True \
            and analysis.get("next_drop_beat") == 116.0 \
            and analysis.get("beats_to_silence") is not None \
            and (analysis.get("next_silence_duration_beats") or 0) >= 2.5 \
            and health.get("silence_stage") in (0, 1, 2) \
            and wav_path not in json.dumps(music)  # privacidade
        report("14 integração mock VirtualDJ (source/qualidade/v3/SSE)",
               ok,
               "source=%s quality=%s state=%s drop_armed=%s "
               "beats_to_drop=%s campos_v2_preenchidos=%d/13 "
               "frames_sse=%d queries/s=%.0f analysis=%s hand=%s"
               % (music and music["source"],
                  music and music["signal_quality"],
                  music and music["musical_state"],
                  music and music["drop_armed"],
                  music and music["beats_to_drop"], len(filled),
                  len(frames), qps, analysis,
                  music and music["hand"]))
    finally:
        proc.terminate()
        proc.wait(timeout=5)
        mock.shutdown()


def test_dirty_scenarios():
    """Mundo real sujo (Fase 12): o que os sintéticos limpos não
    pegavam. Erro de timing do drop_impact medido por cenário."""
    cases = []

    def run(name, total, profile, expect_drop=None, cues=None,
            expect_state=None, no_drop_before=None):
        machine, states, _ = simulate(total, profile, cues)
        d = drops(machine)
        if expect_drop is not None:
            err = abs(d[0]["beat"] - expect_drop) if d else 99.0
            ok = bool(d) and err < 0.01 and (
                no_drop_before is None
                or all(e["beat"] >= no_drop_before for e in d))
            detail = "drop@%s esperado %s erro %.3f beats (%.0f ms)" % (
                d[0]["beat"] if d else None, expect_drop, err,
                err * BEAT_DUR * 1000)
        else:
            ok = not d
            detail = "drops=%d" % len(d)
        if expect_state:
            ok = ok and states[-1][1] == expect_state
            detail += " final=%s" % states[-1][1]
        cases.append((name, ok, detail))

    # buildup longo 32 beats com riser, sem cue nomeado
    def long_build(b):
        if b < 16:
            return dict(energy=58, low_base=0.5, mid=0.5)
        if b < 48:
            k = (b - 16) / 32.0
            return dict(energy=42 + 34 * k, low_base=0.22 + 0.1 * k,
                        mid=0.5, high=0.3 + 0.6 * k, trend=0.35,
                        filter=0.32 + 0.18 * k, eq_low=0.3)
        return dict(energy=94, low_base=0.88, mid=0.8, high=0.8)
    run("buildup32+riser sem cue", 68, long_build, expect_drop=48.0,
        no_drop_before=48.0)

    # fake drop: 2 beats fortes e colapso p/ breakdown
    def fake(b):
        if b < 32:
            return dict(energy=40, low_base=0.18, mid=0.5, trend=0.3)
        if b < 34:
            return dict(energy=92, low_base=0.85, mid=0.8)
        return dict(energy=30, low_base=0.10, mid=0.45)
    machine, states, _ = simulate(56, fake)
    d = drops(machine)
    fake_ok = bool(d) and abs(d[0]["beat"] - 32.0) < 0.01 and \
        states[-1][1] == "BREAKDOWN"
    cases.append(("fake drop sai p/ breakdown", fake_ok,
                  "drop@%s final=%s" % (d[0]["beat"] if d else None,
                                        states[-1][1])))

    # drop após vocal sem kick: médio alto, grave zero, entra no 40
    def vocal(b):
        if b < 40:
            return dict(energy=48, low_base=0.05, mid=0.85, high=0.5,
                        kick=0.05, flux=0.2)
        return dict(energy=90, low_base=0.82, mid=0.8, high=0.7)
    run("drop após vocal sem kick", 60, vocal, expect_drop=40.0)

    # breakdown piano: sem drop falso, estado breakdown
    def piano(b):
        if b < 16:
            return dict(energy=88, low_base=0.85, mid=0.7)
        return dict(energy=34, low_base=0.06, mid=0.62, high=0.4,
                    kick=0.05, flux=0.15)
    run("breakdown piano", 56, piano, expect_state="BREAKDOWN")

    # escala comprimida (espectro 0,08..0,30, energia 18..44):
    # limiar absoluto antigo nunca disparava
    def compressed(b):
        if b < 32:
            return dict(energy=22, low_base=0.10, mid=0.16, trend=0.3)
        return dict(energy=44, low_base=0.30, mid=0.24)
    run("escala comprimida", 52, compressed, expect_drop=32.0)

    # drop em 2 tempos (beat 34, não downbeat)
    def half_bar(b):
        if b < 34:
            return dict(energy=38, low_base=0.15, mid=0.5, trend=0.3)
        return dict(energy=93, low_base=0.87, mid=0.8)
    run("drop em 2 tempos", 54, half_bar, expect_drop=34.0)

    # hotcue sem nome na frase + impacto confirma
    def unnamed(b):
        if b < 32:
            return dict(energy=44, low_base=0.20, mid=0.55, trend=0.25)
        return dict(energy=91, low_base=0.84, mid=0.8)
    run("cue sem nome + impacto", 52, unnamed, expect_drop=32.0,
        cues=[{"pos": 32.0, "name": ""}])
    # cue sem nome SEM impacto não dispara sozinho
    def unnamed_no_hit(b):
        return dict(energy=52, low_base=0.42, mid=0.5)
    run("cue sem nome sem impacto", 52, unnamed_no_hit,
        cues=[{"pos": 32.0, "name": ""}])

    # transição de deck no meio: sem drop fantasma do grid velho
    def transition(b):
        if b < 32:
            return dict(energy=62, low_base=0.55, mid=0.5, deck=1)
        return dict(energy=64, low_base=0.56, mid=0.5, deck=2,
                    track_key="outra|faixa")
    run("transição de deck", 64, transition)

    ok_all = all(ok for _, ok, _ in cases)
    report("15 cenários sujos de drop (Fase 12)", ok_all,
           " | ".join("%s: %s" % (n, d) for n, _, d in cases))


def test_library_auto_map():
    """Biblioteca simulada (Fase 12.1): faixas diferentes carregando
    em sequência, SEM nenhum hotcue nomeado. Mapa automático +
    cache persistente + dois decks + aprendizado ao vivo."""
    import tempfile, time as _time, wave as _wave
    tmp = tempfile.mkdtemp()
    rate = 11025
    # estruturas: (nome, beats_intro, beats_build, beats_drop)
    library = [("faixa-a", 16, 16, 32), ("faixa-b", 32, 32, 32),
               ("faixa-c", 8, 24, 48), ("faixa-d", 16, 8, 32)]
    paths = {}
    for name, intro, build, drop_len in library:
        total_beats = intro + build + drop_len
        frames = []
        for beat in range(total_beats):
            if beat < intro:
                amp, freq = 0.25, 220.0
            elif beat < intro + build:
                k = (beat - intro) / build
                amp, freq = 0.20 + 0.25 * k, 330.0 + 660.0 * k
            else:
                amp, freq = 0.95, 55.0
            for i in range(rate // 2):  # 120 BPM = 0,5 s/beat
                t = i / rate
                v = amp * math.sin(2 * math.pi * freq * t)
                if beat >= intro + build:  # kick no início do beat
                    v += 0.8 * math.exp(-t * 30) * math.sin(
                        2 * math.pi * 50 * t)
                frames.append(max(-1.0, min(1.0, v)))
        path = os.path.join(tmp, name + ".wav")
        with _wave.open(path, "wb") as w:
            w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
            w.writeframes(b"".join(
                struct.pack("<h", int(v * 30000)) for v in frames))
        paths[name] = (path, intro + build)

    cache_path = os.path.join(tmp, "cache.json")
    analyzer = bridge.TrackAnalyzer(cache_path=cache_path)
    results = {}
    for idx, (name, intro, build, _) in enumerate(library):
        path, drop_beat = paths[name]
        deck = 1 if idx % 2 == 0 else 2
        analyzer.request(path, 120.0, 0.0, 0.0, deck=deck)
        deadline = _time.time() + 20
        result = None
        while _time.time() < deadline:
            result = analyzer.current_result(deck=deck)
            if result and result.get("ready"):
                break
            _time.sleep(0.05)
        payload, _ = bridge.analysis_payload(result, 4.0)
        err = abs(payload["next_drop_beat"] - drop_beat) \
            if payload.get("next_drop_beat") is not None else 99
        results[name] = (bool(result and result.get("ready")), err,
                         len((result or {}).get("segments") or []))
    # segunda vez: cache persistente, instantâneo e reancorado
    analyzer2 = bridge.TrackAnalyzer(cache_path=cache_path)
    path, drop_beat = paths["faixa-b"]
    t0 = _time.time()
    analyzer2.request(path, 120.0, 100.0, 0.0, deck=1)
    cached = analyzer2.current_result(deck=1)
    cache_ms = (_time.time() - t0) * 1000
    payload2, _ = bridge.analysis_payload(cached, 104.0)
    cache_err = abs((payload2.get("next_drop_beat") or 0)
                    - (100.0 + drop_beat))
    # aprendizado ao vivo sem arquivo: toca, repete, antecipa
    learner = bridge.LiveLearner()
    for beat in range(64):
        e, lo = (40, 0.2) if beat < 32 else (92, 0.85)
        learner.observe("sem|arquivo", beat + 0.5, e, lo)
    learned = learner.next_drop_beat("sem|arquivo", 8.0)
    ok = all(v[0] and v[1] <= 4.0 and v[2] >= 3
             for v in results.values()) \
        and cached and cached.get("from_cache") and cache_err <= 4.0 \
        and learned == 32.0
    report("16 biblioteca: mapa automático sem hotcue + cache + "
           "aprendizado", ok,
           "faixas=%s cache=%.1fms erro_cache=%.1f beats "
           "aprendido@%s" % (results, cache_ms, cache_err, learned))


def test_real_diagnostic_regression():
    """Foto do overlay D do Gabriel (16/12): get_time desligado,
    análise 'ainda não começou', caminho reativo. A cadeia era
    get_time falhando -> position_s None -> request() nunca chamado
    -> motivo genérico. Cada elo tem teste aqui."""
    times = [
        bridge.parse_time_s("125000") == (True, 125.0),
        bridge.parse_time_s("125.5") == (True, 125.5),
        bridge.parse_time_s("2:05.500") == (True, 125.5),
        bridge.parse_time_s("1:02:05") == (True, 3725.0),
        bridge.parse_time_s("125000ms") == (True, 125.0),
        bridge.parse_time_s("125s") == (True, 125.0),
        bridge.parse_time_s("-1:23") == (True, -83.0),
        bridge.parse_time_s("error:-2147467259")[0] is False,
        bridge.parse_time_s("fail")[0] is False,
        bridge.parse_time_s("")[0] is False,
    ]
    paths = [
        bridge.parse_filepath('"C:\\Músicas\\faixa.mp3"')
        == (True, "C:\\Músicas\\faixa.mp3"),
        bridge.parse_filepath("file:///C:/M%C3%BAsicas/faixa.mp3")
        == (True, "C:/Músicas/faixa.mp3"),
        bridge.parse_filepath("error:-2147467259") == (True, None),
        bridge.parse_filepath("") == (True, None),
    ]
    # capability: pausa 60 s e RETENTA (não morre na sessão)
    cache = bridge.CapabilityCache(cooldown_s=60.0)
    script = "deck 1 get_time 'elapsed'"
    for _ in range(3):
        cache.record(script, False, now=1000.0)
    paused = cache.is_disabled("deck 2 get_time elapsed", now=1030.0)
    retried = not cache.is_disabled(script, now=1061.0)
    cache.record(script, True, now=1062.0)
    recovered = not cache.is_disabled(script, now=1062.0) \
        and cache.disabled_list(now=1062.0) == []
    # posição derivada sem get_time (song_pos e beatpos/firstbeat)
    by_pos = bridge.derived_position_s(
        {"position_s": None, "song_pos": 0.25, "songlength_s": 240.0,
         "beatpos": None}, now=0.0)
    by_beat = bridge.derived_position_s(
        {"position_s": None, "song_pos": None, "songlength_s": None,
         "beatpos": 436.0, "bpm_absolute": 128.0, "bpm": 130.0,
         "firstbeat_s": 0.5}, now=0.0)
    # motivo exato quando o arquivo não existe / caminho não veio
    tmp = tempfile.mkdtemp(prefix="festival-diag-")
    analyzer = bridge.TrackAnalyzer(
        cache_path=os.path.join(tmp, "cache.json"))
    analyzer.request(None, 128.0, 436.0, 200.0, deck=1)
    reason_no_path = analyzer.status(deck=1)["reason"]
    analyzer.request(os.path.join(tmp, "sumiu.mp3"), 128.0, 436.0,
                     200.0, deck=1)
    reason_missing = analyzer.status(deck=1)["reason"]
    ok = all(times) and all(paths) and paused and retried \
        and recovered and by_pos == 60.0 \
        and abs(by_beat - (0.5 + 436.0 * 60.0 / 128.0)) < 1e-9 \
        and "aguardando caminho" in reason_no_path \
        and "arquivo não encontrado" in reason_missing \
        and "sumiu.mp3" in reason_missing
    report("17 regressão diagnóstico real (get_time/análise/motivo)",
           ok, "tempos=%s caminhos=%s pausa/retenta=%s/%s "
           "pos=%.1f/%.1f motivos=%r | %r"
           % (times, paths, paused, retried, by_pos, by_beat,
              reason_no_path, reason_missing))


def main():
    test_cue_drop()
    test_impact_drop()
    test_breakdown_groove()
    test_deck_selector()
    test_groove_stable()
    test_parsers_capability()
    test_silence_detector()
    test_instruments()
    test_autocalibration()
    test_track_analysis()
    test_machine_silence_analysis()
    test_audio_band_stats()
    test_demo_integration()
    test_mock_vdj_integration()
    test_dirty_scenarios()
    test_library_auto_map()
    test_real_diagnostic_regression()
    failed = [n for n, ok in RESULTS if not ok]
    print("\n%d/%d cenários PASS%s" % (len(RESULTS) - len(failed),
                                       len(RESULTS),
                                       ("; falharam: " + ", ".join(failed))
                                       if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
