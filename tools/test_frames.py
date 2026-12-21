"""Contrato entre a fusão musical e a saída SSE. Sem rede ou dependências."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bridge"))
from festival_bridge import MusicState, TrackAnalyzer, parse_elapsed_s


class Frames(unittest.TestCase):
    def setUp(self):
        self.state = MusicState()

    def publish(self, beat):
        with self.state.lock:
            self.state.data = dict(event_seq=42, beat=beat, title="Ação")
            self.state.publish_locked()

    def test_snapshot_and_stream_match(self):
        self.publish(1)
        cursor, packet = self.state.next_frame(0, 0)
        body, event = self.state.snapshot_json()
        self.assertEqual(packet, ("data: " + body + "\n\n").encode())
        self.assertEqual(event, 42)
        self.assertEqual(self.state.next_frame(cursor, 0), (cursor, b": heartbeat\n\n"))

    def test_two_clients_and_slow_reader(self):
        self.publish(1)
        cursor, first = self.state.next_frame(0, 0)
        self.assertIs(self.state.next_frame(0, 0)[1], first)
        self.publish(2)
        self.publish(3)
        latest, packet = self.state.next_frame(cursor, 0)
        self.assertEqual(latest, cursor + 2)
        self.assertEqual(json.loads(packet[6:])["beat"], 3)


class Timeline(unittest.TestCase):
    def test_elapsed(self):
        for raw, seconds in [("65", .065), ("999", .999), ("1000", 1.0),
                             ("65s", 65.0), ("65.5", 65.5), ("1:05", 65.0)]:
            self.assertEqual(parse_elapsed_s(raw), (True, seconds))

    def test_reanchor_preserves_section_length(self):
        data = dict(ready=True, segments=[
            dict(start_s=4, start_beat=8, end_beat=40, kind="BUILDUP")])
        mapped = TrackAnalyzer._reanchor(data, 120, 100)["segments"][0]
        self.assertEqual((mapped["start_beat"], mapped["end_beat"]), (108, 140))

    def test_decks_do_not_share_results(self):
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            a = TrackAnalyzer(cache_path=str(Path(d) / "cache.json"))
            a._result = dict(ready=True)
            self.assertIsNone(a.current_result(deck=2))
            self.assertFalse(a.status(deck=2)["ready"])
            a._by_deck[1] = (("new",), a._result)
            with patch("festival_bridge.decode_audio_file", return_value=([0.0], 11025, "wav")):
                a._run_inner(("old",), "old.wav", 120, 0, 0, deck=1)
            self.assertIs(a.current_result(deck=1), a._result)


if __name__ == "__main__":
    unittest.main()
