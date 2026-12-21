#!/usr/bin/env python3
"""Exercise capture → fusion → HTTP/SSE with synthetic audio, no VirtualDJ session."""
import http.client
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import threading
import time
from http.server import ThreadingHTTPServer

import numpy as np


def check():
    root = Path(__file__).resolve().parents[1]
    spec = importlib.util.spec_from_file_location("bridge_signal_test", root / "bridge/festival_bridge.py")
    bridge = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bridge)
    bridge.FORCE_DEMO = False
    rate = 48_000
    lock = threading.Lock()
    state = {"hz": 110.0, "gain": 0.24, "sample": 0, "closed": False, "disconnected": False}

    class Stream:
        def read(self, count, **_kwargs):
            time.sleep(count / rate)
            with lock:
                if state["closed"] or state["disconnected"]:
                    raise OSError("fixture ended")
                samples = np.arange(state["sample"], state["sample"] + count)
                pcm = (32767 * state["gain"] * np.sin(2 * np.pi * state["hz"] * samples / rate)).astype("<i2")
                state["sample"] += count
                return np.repeat(pcm, 2).tobytes()

        def stop_stream(self):
            pass

        def close(self):
            pass

    class FakeAudio:
        def get_host_api_info_by_type(self, *_args):
            return {"defaultOutputDevice": 0}

        def get_device_info_by_index(self, _index):
            return {"index": 0, "isLoopbackDevice": True, "name": "fixture",
                    "defaultSampleRate": rate, "maxInputChannels": 2}

        def get_loopback_device_info_generator(self):
            yield self.get_device_info_by_index(0)

        def open(self, **_kwargs):
            return Stream()

        def terminate(self):
            pass

    class FakeWasapi:
        PyAudio = FakeAudio
        paWASAPI = 0
        paInt16 = 0

    def daemon(fn, *args):
        thread = threading.Thread(target=fn, args=args, daemon=True)
        thread.start()
        return thread

    def vdj_clock():
        start = time.time()
        while True:
            with lock:
                if state["closed"]:
                    return
            now = time.time()
            with bridge.STATE.lock:
                beat = (now - start) * 2
                deck = bridge.STATE.vdj["decks"][1]
                deck.update(playing=True, bpm=120.0, volume=1.0, beatpos=beat, beat_ts=now)
                bridge.STATE.vdj.update(last_success=now, active_hint=1, crossfader=0.0)
            time.sleep(0.02)

    def get(path, sse=False):
        conn = http.client.HTTPConnection("127.0.0.1", server.server_port, timeout=3)
        try:
            conn.request("GET", path)
            response = conn.getresponse()
            assert response.status == 200, response.status
            if not sse:
                return json.loads(response.read())
            for _ in range(8):
                line = response.fp.readline()
                if line.startswith(b"data: "):
                    return json.loads(line[6:])
            raise AssertionError("SSE never sent a JSON frame")
        finally:
            conn.close()

    def until(goal, label):
        deadline = time.monotonic() + 4
        packet = None
        while time.monotonic() < deadline:
            packet = get("/music")
            if goal(packet):
                return packet
            time.sleep(0.04)
        raise AssertionError(f"{label}: {packet}")

    def has_peak(packet, slot):
        detail = packet.get("audio_detail")
        return (packet.get("source") == "virtualdj+audio" and detail
                and len(detail["bands"]) == 8 and np.argmax(detail["bands"]) == slot
                and detail["bands"][slot] > .1 and not detail["silence"])

    with tempfile.TemporaryDirectory() as temp, ThreadingHTTPServer(("127.0.0.1", 0), bridge.Handler) as server:
        os.environ["FESTIVAL_DIAG_LOG"] = str(Path(temp) / "test.log")
        daemon(server.serve_forever)
        daemon(vdj_clock)
        daemon(bridge._audio_capture_loop, np, FakeWasapi)
        daemon(bridge.fusion_thread)
        try:
            bass = until(lambda p: has_peak(p, 1), "110 Hz in bass band")
            assert bass["bpm"] == 120 and bass["playing"] is True
            detail = bass["audio_detail"]
            for name, n in (("bands", 8), ("transients", 8), ("wave", 16)):
                assert len(detail[name]) == n and all(0 <= x <= 1 for x in detail[name])
            assert 0 <= detail["level"] <= 1 and 0 <= detail["sample_age_ms"] < 200
            assert get("/events", sse=True)["audio_detail"] is not None
            with lock:
                state["hz"] = 7500.0
            high = until(lambda p: has_peak(p, 6), "7500 Hz in brilliance band")
            assert high["bpm"] == 120
            with lock:
                state["gain"] = 0.0
            quiet = until(lambda p: p.get("audio_detail") and p["audio_detail"]["silence"],
                          "real silence travels with VirtualDJ clock still running")
            assert quiet["playing"] is True and quiet["audio_detail"]["level"] < 0.05
            with lock:
                state["disconnected"] = True
            lost = until(lambda p: "audio_detail" in p and p["audio_detail"] is None,
                         "capture loss clears audio detail")
            assert lost["playing"] is True and lost["bpm"] == 120
        finally:
            with lock:
                state["closed"] = True
            server.shutdown()
    print("PASS: synthetic WASAPI → VirtualDJ fusion → /music and SSE (bass, highs, silence, capture loss).")


if __name__ == "__main__":
    check()
