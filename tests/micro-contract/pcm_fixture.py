"""Reuse production PCM detector and repository's accelerating audio test score."""
import json
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "tools"))
from test_micro_rhythm import bridge, np, performance

def phrase(band, rate=48000):
    signal = performance(rate, band)
    detector = bridge.MicroRhythm(np, rate, signal.shape[1])
    result, events = [], []
    index = 0
    sample_end = 0.0
    for tick in range(120):
        wire = tick / 30
        while index + 1024 <= len(signal) and (index + 1024) / rate <= wire:
            sample_end = (index + 1024) / rate
            events = detector.update(signal[index:index+1024], sample_end)
            index += 1024
        result.append({
            "bands": [0.46, 0.56, 0.22, 0.33, 0.42, 0.62, 0.76, 0.52],
            "wave": [0.25] * 16, "transients": [0.0] * 8, "level": 0.25,
            "silence": False, "sample_age_ms": round((wire-sample_end)*1000.0,1),
            "micro": events
        })
    return result

if __name__ == "__main__":
    if np is None:
        raise SystemExit("NumPy required to generate PCM fixtures")
    Path(sys.argv[1]).write_text(json.dumps([phrase(1), phrase(2)], separators=(",",":")))
