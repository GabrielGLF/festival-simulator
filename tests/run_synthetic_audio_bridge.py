"""A QA-only fake PyAudio endpoint feeding real 16-bit stereo PCM.
The exact Bridge capture loop, analyzer, fusion and HTTP/SSE run unmodified.
No sound device is opened. Requires NumPy only in the test runner.
"""
import importlib.util
import os
from pathlib import Path
import sys
import time
import numpy as np

RATE = int(os.environ.get("FESTIVAL_QA_RATE", "48000"))
CHANNELS = int(os.environ.get("FESTIVAL_QA_CHANNELS", "2"))
assert RATE in (44100,48000,96000) and CHANNELS in (1,2,8), "QA fixture only"
FRAMES = 1024
RHYTHM = (0.80, 1.20, 1.55, 1.86, 2.11, 2.30, 2.44, 2.545, 2.63,
          2.697, 2.750, 2.797, 2.840)
mode_path = Path(os.environ["FESTIVAL_QA_AUDIO_MODE"])
assert os.environ.get("FESTIVAL_NO_AUDIO") == "1"
assert os.environ.get("FESTIVAL_NO_UPDATE") == "1"
assert os.environ.get("FESTIVAL_NO_PIP") == "1"
assert os.environ.get("VDJ_HOST") == "127.0.0.1"

def pcm(samples):
    return np.clip(np.rint(samples * 32768), -32768, 32767).astype(np.int16)

def spread(x, other):
    if CHANNELS == 1: return pcm(x.reshape(-1,1) if other is None else (x+other).reshape(-1,1))
    out = np.zeros((len(x), CHANNELS))
    out[:,0] = x
    out[:,-1] = -x if other is None else other
    return pcm(out)

def performance(band):
    # Same deterministic escalating note pattern as the existing micro
    # regression; explicitly opposite phase to stress stereo preservation.
    t = np.arange(RATE * 4) / RATE
    def tone(hz): return np.sin(2 * np.pi * hz * t)
    spec = np.fft.rfft(np.random.default_rng(69).normal(size=len(t)))
    freq = np.fft.rfftfreq(len(t), 1 / RATE)
    def noise(lo, hi):
        return np.fft.irfft(spec * ((freq > lo) & (freq < hi)), n=len(t))
    x = (.04 * tone(85) + .025 * tone(210) + .025 * tone(420)
         + .013 * tone(6200) + .007 * noise(2800, 13000))
    for i, hit in enumerate(RHYTHM):
        u = np.maximum(0, t-hit)
        length = .052 if band==1 else .04
        env = np.minimum(1, u*800) * np.exp(-u*3.5/length) * (u<length)
        src = (.55*tone(960+i*60) + noise(600,4300)) if band==1 else (.55*tone(6992+i*73)+noise(5400,14500))
        x += env*src*(.09+.018*(i%3))
    return spread(x, None)

t = np.arange(RATE * 2) / RATE
signals = {
    "panned": spread(.41*np.sin(2*np.pi*110*t), .17*np.sin(2*np.pi*7500*t)),
    "mid": performance(1),
    "high": performance(2),
    "quiet": np.zeros((RATE*2,CHANNELS), dtype=np.int16),
}

class Stream:
    def __init__(self):
        self.mode = None
        self.pos = 0
        self.next_at = time.monotonic()
    def read(self, count, exception_on_overflow=False):
        assert count == FRAMES
        while True:
            mode = mode_path.read_text().strip()
            if mode != "stall": break
            # Simulate capture stopping, rather than injecting a null
            # payload. The production monotonic capture-age guard must act.
            time.sleep(.02)
        if mode not in signals: raise ValueError("Bad QA fixture mode")
        if mode != self.mode:
            self.mode = mode
            self.pos = 0
            self.next_at = time.monotonic()
        self.next_at = max(self.next_at, time.monotonic() - .015) + count/RATE
        time.sleep(max(0.,self.next_at-time.monotonic()))
        samples=signals[mode]
        indices=(np.arange(count)+self.pos)%len(samples)
        self.pos=(self.pos+count)%len(samples)
        return samples[indices].tobytes()
    def close(self): pass

class Endpoint:
    def get_host_api_info_by_type(self, _): return {"defaultOutputDevice": 1}
    def get_device_info_by_index(self, _):
        return {"name":"Synthetic QA [Loopback]", "isLoopbackDevice":True,
                "index":1,"defaultSampleRate":RATE,"maxInputChannels":CHANNELS}
    def open(self, **settings):
        assert settings["channels"] == CHANNELS and settings["rate"] == RATE
        assert settings["frames_per_buffer"] == FRAMES and settings["input"]
        return Stream()
    def terminate(self): pass

class FakePyAudio:
    paWASAPI = 1
    paInt16 = 8
    PyAudio = Endpoint

spec=importlib.util.spec_from_file_location("festival_bridge_exact",Path(sys.argv[1]))
bridge=importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)
# Only substitute the endpoint, not the actual capture or DSP logic.
bridge.audio_thread=lambda: bridge._audio_capture_loop(np, FakePyAudio)
bridge.main()
