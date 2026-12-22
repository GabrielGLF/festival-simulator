#!/usr/bin/env python3
"""PCM -> fast micro-rhythm regression and repeatable test-show fixture."""
import statistics
import unittest

from test_audio_detail import bridge, np

RHYTHM = (0.80, 1.20, 1.55, 1.86, 2.11, 2.30, 2.44, 2.545, 2.63,
          2.697, 2.750, 2.797, 2.840)


def performance(rate, band, seconds=4):
    """A dense, unchanging bed plus an increasingly quick syncopated phrase."""
    time = np.arange(int(seconds * rate)) / rate
    def tone(hz):
        return np.sin(2 * np.pi * hz * time)
    noise_spectrum = np.fft.rfft(np.random.default_rng(69).normal(size=len(time)))
    freq = np.fft.rfftfreq(len(time), 1 / rate)
    def noise(lo, hi):
        return np.fft.irfft(noise_spectrum * ((freq > lo) & (freq < hi)), n=len(time))
    bed = (.04 * tone(85) + .025 * tone(210) + .025 * tone(420)
           + .013 * tone(6200) + .007 * noise(2800, 13000))
    samples = bed.copy()
    for i, hit in enumerate(RHYTHM):
        x = np.maximum(0, time - hit)
        length = .052 if band == 1 else .04
        env = np.minimum(1, x * 800) * np.exp(-x * 3.5 / length) * (x < length)
        if band == 0:
            source = tone(120 + i * 4)
        elif band == 1:
            source = .55 * tone(960 + i * 60) + noise(600, 4300)
        else:
            source = .55 * tone(6992 + i * 73) + noise(5400, 14500)
        samples += env * source * (.09 + .018 * (i % 3))
    return np.column_stack([samples, -samples]).astype(np.float32)


def observe(samples, rate, publish_hz=30):
    detector = bridge.MicroRhythm(np, rate, samples.shape[1])
    recorded = {}
    latest = None
    for offset in range(0, len(samples) - 1023, 1024):
        end = (offset + 1024) / rate
        hits = detector.update(samples[offset:offset + 1024], end)
        latest = {"available": True, "detail_at": end, "detail": {"micro": hits}}
        # The rendering client receives a coarser stream than the PCM detector.
        # Keep packet age in the calculation and simulate a missed publication.
        phase = int(end * publish_hz)
        if phase % 11 == 7 or (offset / rate * publish_hz) >= phase:
            continue
        for hit in bridge._audio_detail_payload(latest, end + 0.010)["micro"]:
            stamp = end - hit["age_ms"] * 0.001
            recorded.setdefault(hit["seq"], (stamp, hit["band"], hit["gap_ms"], end + .010 - stamp))
    return sorted(recorded.values())


@unittest.skipIf(np is None, "NumPy not installed (optional in Bridge)")
class MicroRhythmTest(unittest.TestCase):
    def test_accelerating_mid_and_high_are_not_dependent_on_kick_or_bpm(self):
        for rate in (44100, 48000):
            for band in (1, 2):
                with self.subTest(rate=rate, band=band):
                    observed = observe(performance(rate, band), rate)
                    observed = [hit for hit in observed if hit[0] > .25]
                    matches = []
                    for onset in RHYTHM:
                        matches.extend(hit for hit in observed
                                       if -.001 < hit[0] - onset < .023 and hit[1] == band)
                    self.assertGreaterEqual(len(matches), 12, observed)
                    self.assertLessEqual(len(observed) - len(matches), 1, observed)
                    self.assertLess(statistics.median(hit[0]-at for hit, at in zip(matches, RHYTHM)), .012)
                    self.assertLess(matches[-1][2], 65.0)
                    self.assertLess(statistics.median(hit[3] for hit in matches), .048)

    def test_vibrato_and_steady_noise_dont_create_a_fake_roll(self):
        rate = 48000
        t = np.arange(rate * 3) / rate
        freq = 1930 + 38 * np.sin(2 * np.pi * 6 * t)
        vibrato = .09 * np.sin(2 * np.pi * np.cumsum(freq) / rate)
        white = np.random.default_rng(88).normal(0, .006, size=len(t))
        x = (vibrato + white).reshape(-1, 1)
        seen = observe(x, rate)
        self.assertFalse([hit for hit in seen if hit[0] > .32], seen)

    def test_stream_gap_drops_recent_history(self):
        rate = 48000
        detector = bridge.MicroRhythm(np, rate, 1)
        x = .16 * np.sin(2 * np.pi * 7200 * np.arange(1024) / rate).reshape(-1, 1)
        before = detector.update(x, 1.0)
        self.assertTrue(before)
        self.assertEqual(detector.update(np.zeros_like(x), 1.3), [])
        after = detector.update(x, 1.32)
        self.assertTrue(after)
        self.assertGreater(after[0]["seq"], before[-1]["seq"])
        self.assertEqual(after[0]["gap_ms"], 0)


if __name__ == "__main__":
    unittest.main()
