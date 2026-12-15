#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Testes do Festival Music Engine (Bridge v2) — só stdlib.

  python3 tools/test_music_engine.py

Parte 1: máquina de estados pura com relógio/beat sintéticos
(buildup->drop por cue, drop por impacto, breakdown->groove sem falso
drop, deck audível sem ping-pong, groove estável, parsers/capability).
Parte 2: integração — Bridge em modo demo e Bridge contra um mock do
NetworkControlPlugin do VirtualDJ, conferindo /music, /health e
/events (SSE) e os campos do contrato v2.

Imprime métricas (erro de timing em ms/beats) e PASS/FAIL por cenário;
exit code 0 só se tudo passar.
"""

import http.client
import importlib.util
import json
import math
import os
import socket
import subprocess
import sys
import threading
import time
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
            "high": 0.4, "trend": p.get("trend", 0.0),
            "filter": p.get("filter", 0.5), "eq_low": p.get("eq_low"),
            "cues": cues or [], "deck": 1, "track_key": "sim|sim",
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
        ok = bool(music) and music["protocol_version"] == 2 \
            and music["signal_quality"] == "demo" \
            and "DEMO" in (music["track_title"] or "") \
            and music["musical_state"] in bridge.MusicStateMachine.STATES \
            and all(f in music for f in V1_FIELDS + V2_FIELDS) \
            and len(frames) >= 3 \
            and "text/event-stream" in headers.get("content-type", "") \
            and headers.get("access-control-allow-private-network") == "true" \
            and health["ok"] and health["source"] == "demo"
        report("7 integração demo (/music /health /events SSE)", ok,
               "state=%s bpm=%s frames_sse=%d event_seq=%s"
               % (music and music["musical_state"], music and music["bpm"],
                  len(frames), music and music["event_seq"]))
    finally:
        proc.terminate()
        proc.wait(timeout=5)


class MockVdj(BaseHTTPRequestHandler):
    """Mock do NetworkControlPlugin: deck 1 tocando a 128 BPM a partir
    do beat 100, cue 'Drop' no beat 132, espectro/VU/EQ respondendo."""
    start = time.time()
    queries = 0
    lock = threading.Lock()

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
        if "get_time elapsed" in s:
            return str(int(elapsed * 1000))
        if "get_time remain" in s:
            return "180000"
        if "get_time total" in s:
            return "240000"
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
            and m["beats_to_drop"] is not None,
            timeout=12.0)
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
        ok = bool(music) and music["source"] == "virtualdj" \
            and music["signal_quality"] == "vdj+spectrum" \
            and music["playing"] and music["deck"] == 1 \
            and abs(music["bpm"] - 128.0) < 0.1 \
            and music["drop_armed"] is True \
            and 0 < music["beats_to_drop"] <= 32.0 \
            and len(filled) >= 12 and len(frames) >= 3 \
            and health["vdj_connected"] is True and qps < 130.0
        report("8 integração mock VirtualDJ (source/qualidade/v2/SSE)",
               ok,
               "source=%s quality=%s state=%s drop_armed=%s "
               "beats_to_drop=%s campos_v2_preenchidos=%d/13 "
               "frames_sse=%d queries/s=%.0f"
               % (music and music["source"],
                  music and music["signal_quality"],
                  music and music["musical_state"],
                  music and music["drop_armed"],
                  music and music["beats_to_drop"], len(filled),
                  len(frames), qps))
    finally:
        proc.terminate()
        proc.wait(timeout=5)
        mock.shutdown()


def main():
    test_cue_drop()
    test_impact_drop()
    test_breakdown_groove()
    test_deck_selector()
    test_groove_stable()
    test_parsers_capability()
    test_demo_integration()
    test_mock_vdj_integration()
    failed = [n for n, ok in RESULTS if not ok]
    print("\n%d/%d cenários PASS%s" % (len(RESULTS) - len(failed),
                                       len(RESULTS),
                                       ("; falharam: " + ", ".join(failed))
                                       if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
