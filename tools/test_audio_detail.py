#!/usr/bin/env python3
"""Synthetic WASAPI feature tests; run with python tools/test_audio_detail.py."""
import importlib.util
import json
from pathlib import Path
import unittest

try:
    import numpy as np
except ImportError:
    np = None

spec = importlib.util.spec_from_file_location(
    "festival_bridge", Path(__file__).resolve().parents[1] / "bridge/festival_bridge.py"
)
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)


@unittest.skipIf(np is None, "NumPy not installed (optional in Bridge)")
class AudioDetailTest(unittest.TestCase):
    rate = 48000
    window = None

    def setUp(self):
        self.window = np.hanning(2048)
        self.freqs = np.fft.rfftfreq(2048, 1 / self.rate)
        self.t = np.arange(2048) / self.rate
        self.analyzer = self.make_analyzer()

    def make_analyzer(self):
        return bridge.AudioDetailAnalyzer(np, self.freqs, self.window)

    def measure(self, signal):
        spectrum = np.abs(np.fft.rfft(signal * self.window))
        return self.analyzer.update(
            spectrum, signal[1024:].reshape(-1, 1),
            float(np.linalg.norm(signal) / np.sqrt(signal.size)), 1024 / self.rate
        )

    def test_tones_locate_all_eight_bands(self):
        for band, hz in enumerate((42, 111, 243, 612, 1450, 3610, 7480, 13960)):
            with self.subTest(band=band, hz=hz):
                self.analyzer = self.make_analyzer()
                result = self.measure(0.2 * np.sin(2 * np.pi * hz * self.t))
                self.assertEqual(band, int(np.argmax(result["bands"])))
                self.assertGreater(result["bands"][band], 0.72)
                self.assertGreater(result["transients"][band], 0.90)
                self.assertFalse(result["silence"])

    def test_transients_survive_one_missed_publication_and_decay(self):
        signal = 0.2 * np.sin(2 * np.pi * 117 * self.t)
        results = [self.measure(signal)["transients"][1] for _ in range(18)]
        self.assertGreater(results[2], 0.45)
        self.assertGreater(results[0], results[2])
        self.assertLess(results[-1], 0.01)
        reset = self.measure(np.zeros(2048))
        self.assertTrue(reset["silence"])
        self.assertEqual(reset["transients"], [0.0] * 8)
        self.assertEqual(reset["bands"], [0.0] * 8)
        self.assertEqual(reset["wave"], [0.0] * 16)
        self.assertEqual(reset["level"], 0.0)

    def test_stereo_opposite_phase_and_channel_selection_hysteresis(self):
        mono = 0.31 * np.sin(2 * np.pi * 97 * self.t[1024:])
        opposite = np.column_stack([mono, -mono])
        channel, rms = bridge._analysis_samples(np, opposite, 1)
        self.assertEqual(channel, 1)
        self.assertAlmostEqual(rms, np.sqrt(np.mean(mono**2)))
        self.assertAlmostEqual(np.mean(opposite, axis=1).max(), 0.0)
        self.assertEqual(bridge._analysis_samples(np, np.column_stack([mono, mono * 0.2]), 1)[0], 0)

    def test_panned_bass_and_high_are_both_visible_in_one_snapshot(self):
        left = 0.41 * np.sin(2 * np.pi * 110 * self.t)
        right = 0.17 * np.sin(2 * np.pi * 7500 * self.t)
        buffer = np.vstack([left, right])
        legacy, combined = bridge._capture_spectra(np, buffer, self.window, np.empty_like(buffer), 0)
        self.assertGreater(legacy[5], legacy[320] * 100)
        self.assertGreater(combined[320], legacy[320] * 100)
        result = self.analyzer.update(combined, buffer[:, 1024:].T, 0.29, 1024 / self.rate)
        self.assertGreater(result["bands"][1], 0.9)
        self.assertGreater(result["bands"][6], 0.8)
        self.assertGreater(min(result["transients"][1], result["transients"][6]), 0.90)

    def test_wave_uses_absolute_peak_across_channels_without_raw_samples(self):
        samples = np.zeros((1024, 2))
        samples[384, 1] = -0.35
        result = self.analyzer.update(np.zeros(1025), samples, 0.01, 0.021)
        self.assertEqual(len(result["wave"]), 16)
        self.assertEqual(result["wave"][6], 0.35)
        self.assertEqual(sum(result["wave"]), 0.35)

    def test_payload_ages_out_even_when_legacy_vdj_signal_continues(self):
        result = self.measure(np.zeros(2048))
        state = {"available": True, "detail": result, "detail_at": 9.0}
        self.assertIsNone(bridge._audio_detail_payload(state, 8.0))
        fresh = bridge._audio_detail_payload(state, 9.025)
        self.assertEqual(fresh, dict(result, sample_age_ms=25.0))
        self.assertTrue(fresh["silence"])
        json.dumps(fresh, allow_nan=False)
        self.assertIsNone(bridge._audio_detail_payload(state, 9.251))
        self.assertIsNone(bridge._audio_detail_payload(dict(state, available=False), 9.025))


class EndpointTest(unittest.TestCase):
    class Backend:
        def get_device_info_by_index(self, _index):
            return {"name": "Speakers", "index": 0}
        def get_loopback_device_info_generator(self):
            yield {"name": "Speakers [Loopback]", "index": 1}
            yield {"name": "Festival Master [Loopback]", "index": 2}

    def test_default_and_exact_opt_in(self):
        self.assertEqual(bridge._select_loopback(self.Backend(), {"defaultOutputDevice": 0}, "")["index"], 1)
        self.assertEqual(bridge._select_loopback(self.Backend(), {}, "Festival Master")["index"], 2)
        self.assertEqual(bridge._select_loopback(self.Backend(), {}, "Festival Master [Loopback]")["index"], 2)
        with self.assertRaisesRegex(ValueError, "FESTIVAL_AUDIO_DEVICE"):
            bridge._select_loopback(self.Backend(), {}, "Festival")


if __name__ == "__main__":
    unittest.main(verbosity=2)
