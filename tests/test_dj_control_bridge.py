"""Synthetic read-only VDJ HTTP fixture + freshness/legacy packet tests."""
import importlib.util
import json
import os
import socket
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import threading
import time
import unittest
from unittest.mock import patch
from urllib.parse import urlparse, parse_qs

spec = importlib.util.spec_from_file_location("festival_bridge", Path(__file__).resolve().parents[1] / "bridge/festival_bridge.py")
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)


class ControlTests(unittest.TestCase):
    def fixture(self, now=100.0):
        vdj = bridge.MusicState().vdj
        for deck in (1, 2):
            vdj["decks"][deck].update(playing=True, beat_ts=now - 0.01,
                volume=0.40 if deck==1 else 0.30, volume_at=now - 0.04)
        vdj["decks"][1]["controls"] = {
            "filter": (0.91, now - 0.05), "filter_active": (True, now - 0.04),
            "loop_active": (True, now - 0.06), "loop_beats": (0.25, now - 0.2),
            "effects_active": (True, now - 0.05),
        }
        return vdj

    def test_bundle_and_strict_values(self):
        ok, data = bridge._parse_control_bundle("FESTCTRL1|92%|on|true|off|1/4")
        self.assertTrue(ok)
        self.assertEqual(data, dict(filter=.92, filter_active=True, loop_active=True,
                                    effects_active=False, loop_beats=.25))
        ok, data = bridge._parse_control_bundle("FESTCTRL1|not-a-value|on|off|bad|400%")
        self.assertEqual(data, dict(filter_active=True,loop_active=False))
        self.assertEqual(bridge._strict_unit("1%"), (True, .01))
        self.assertEqual(bridge._strict_unit("50"), (False, None))
        for bad in ("error 42", "400%", "100 ms", "0", "1/0", "65", "NaN", "9"*200):
            self.assertEqual(bridge._loop_beats(bad), (False,None))
        for bad in ("no", "OTHER|92%|on|true|off|4", "FESTCTRL1|"+"x"*300):
            self.assertEqual(bridge._parse_control_bundle(bad), (False,None))

    def test_only_actual_fresh_active_controls(self):
        vdj = self.fixture()
        result = bridge._control_detail_payload(vdj,1,"virtualdj+audio",True,100)
        self.assertTrue(result["loop_active"])
        self.assertEqual(result["loop_beats"],.25)
        self.assertEqual(result["filter_position"],.91)
        self.assertEqual(result["mix_overlap"],.6)
        self.assertTrue(result["effects_active"])
        self.assertEqual(result["sample_age_ms"],200.0)
        # No inference of a running loop from a getter's default size.
        vdj["decks"][1]["controls"]["loop_active"]=(False,99.99)
        result = bridge._control_detail_payload(vdj,1,"virtualdj",True,100)
        self.assertFalse(result["loop_active"])
        self.assertNotIn("loop_beats",result)
        # Inactive FX is not the same as missing/invalid.
        vdj["decks"][1]["controls"]["effects_active"]=(None,99.99)
        result = bridge._control_detail_payload(vdj,1,"virtualdj",True,100)
        self.assertNotIn("effects_active",result)
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"demo",True,100))
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"audio",True,100))
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"virtualdj",False,100))
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"virtualdj",True,102))
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"virtualdj",True,99))
        self.assertIsNone(bridge._control_detail_payload(vdj,None,"virtualdj",True,100))

    def test_deck_transition_uses_only_measured_overlap(self):
        vdj=self.fixture()
        # Opposite deck must not inherit old deck's filter/loop/FX.
        result=bridge._control_detail_payload(vdj,2,"virtualdj",True,100)
        self.assertEqual(set(result),{"deck","mix_overlap","sample_age_ms"})
        vdj["decks"][1]["playing"]=False
        self.assertIsNone(bridge._control_detail_payload(vdj,2,"virtualdj",True,100))
        vdj["decks"][1]["playing"]=True
        vdj["decks"][1]["volume_at"]=98
        self.assertIsNone(bridge._control_detail_payload(vdj,2,"virtualdj",True,100))
        # Stale controls with a fresh clock remain unavailable.
        vdj["decks"][1]["controls"]={"loop_active":(True,98),"loop_beats":(.25,98)}
        self.assertIsNone(bridge._control_detail_payload(vdj,1,"virtualdj",True,100))

    def test_real_http_method_and_capability_cache(self):
        calls=[]
        class MockPlugin(BaseHTTPRequestHandler):
            def log_message(self,*args): pass
            def do_GET(self):
                path=urlparse(self.path)
                script=parse_qs(path.query).get("script",[""])[0]
                calls.append((self.command,path.path,script))
                data = b"FESTCTRL1|80%|on|on|off|4" if script==bridge._control_bundle_script(2) else b"unsupported"
                self.send_response(200)
                self.end_headers()
                self.wfile.write(data)
        with ThreadingHTTPServer(("127.0.0.1",0),MockPlugin) as server:
            th=threading.Thread(target=server.serve_forever,daemon=True);th.start()
            with patch.object(bridge,"VDJ_HOST","127.0.0.1"), patch.object(bridge,"VDJ_PORT",server.server_port), patch.object(bridge,"VDJ_PASSWORD",""), patch.object(bridge,"CAPABILITIES",bridge.CapabilityCache()):
                client=bridge.VdjClient(timeout=.5,observe_connection=False)
                before=bridge.STATE.vdj["last_success"]
                try:
                    result, at=client.query(bridge._control_bundle_script(2),bridge._parse_control_bundle)
                    self.assertEqual(result["filter"],0.8)
                    self.assertEqual(result["loop_beats"],4)
                    self.assertAlmostEqual(at,time.time(),delta=1)
                    # New optional queries must not impersonate beat heartbeat.
                    self.assertEqual(before,bridge.STATE.vdj["last_success"])
                    for _ in range(3):
                        value,_=client.query("deck 2 loop",bridge.parse_bool)
                        self.assertIsNone(value)
                    count=len(calls)
                    value,_=client.query("deck 2 loop",bridge.parse_bool)
                    self.assertIsNone(value)
                    self.assertEqual(len(calls),count)
                finally:
                    client._close()
                    server.shutdown()
            self.assertEqual(calls[0],("GET","/query",bridge._control_bundle_script(2)))
            self.assertTrue(all(method=="GET" and path=="/query" for method,path,script in calls))

    def test_live_bridge_threads_with_synthetic_virtualdj_http(self):
        started = time.monotonic()
        calls=[]
        class MockPlugin(BaseHTTPRequestHandler):
            def log_message(self,*args): pass
            def do_GET(self):
                p=urlparse(self.path)
                script=parse_qs(p.query).get("script",[""])[0]
                calls.append((self.command,p.path))
                body=None
                if script.endswith("get_beatpos"):
                    body=str(8+(time.monotonic()-started)*2.1)
                elif script=="deck 1 get_volume":
                    body="0.8"
                elif script=="deck 2 get_volume":
                    body="0.3"
                elif "get_bpm" in script:
                    body="126"
                elif script in ("deck 1 play","deck 2 play"):
                    body="true"
                elif script=="get_activedeck":
                    body="1"
                elif script.startswith("get_text 'FESTCTRL1|"):
                    # A genuine control sample from our simulated plugin.
                    body="FESTCTRL1|84%|on|on|on|1/4"
                elif script.endswith("filter") or script.endswith("eq_low") or script.endswith("eq_mid") or script.endswith("eq_high"):
                    body="50%"
                elif script=="crossfader" or script=="get_vu_meter" or "get_spectrum_band" in script:
                    body="60%"
                self.send_response(200 if p.path=="/query" and body is not None else 404)
                self.end_headers()
                self.wfile.write((body or "").encode())
        with ThreadingHTTPServer(("127.0.0.1",0),MockPlugin) as plugin, tempfile.TemporaryDirectory() as tmp:
            threading.Thread(target=plugin.serve_forever,daemon=True).start()
            with socket.socket() as probe:
                probe.bind(("127.0.0.1",0));port=probe.getsockname()[1]
            env=dict(os.environ,VDJ_HOST="127.0.0.1",VDJ_PORT=str(plugin.server_port),
                VDJ_PASSWORD="",FESTIVAL_BRIDGE_PORT=str(port),FESTIVAL_FORCE_DEMO="0",
                FESTIVAL_NO_AUDIO="1",FESTIVAL_NO_UPDATE="1",FESTIVAL_NO_PIP="1",
                FESTIVAL_DIAG_LOG=str(Path(tmp)/"diag.log"))
            proc=subprocess.Popen([sys.executable,bridge.__file__],env=env,
                stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
            try:
                deadline=time.monotonic()+8.0
                data={}
                while time.monotonic()<deadline:
                    try:
                        with urllib.request.urlopen(f"http://127.0.0.1:{port}/music",timeout=.25) as response:
                            data=json.load(response)
                    except (OSError,ValueError):
                        pass
                    if data.get("source")=="virtualdj" and data.get("control_detail") and "mix_overlap" in data["control_detail"]:
                        break
                    time.sleep(.05)
                else:
                    self.fail(f"Control telemetry never reached /music: {data}")
                detail=data["control_detail"]
                self.assertEqual(detail["deck"],1)
                self.assertEqual(detail["filter_position"],.84)
                self.assertTrue(detail["filter_active"] and detail["loop_active"] and detail["effects_active"])
                self.assertEqual(detail["loop_beats"],.25)
                self.assertEqual(detail["mix_overlap"],.6)
                self.assertIn("hand",data)
                self.assertIn("audio_detail",data)
                self.assertLess(detail["sample_age_ms"],1250)
                self.assertTrue(all(method=="GET" and path=="/query" for method,path in calls))
            finally:
                proc.terminate()
                proc.communicate(timeout=5)
                plugin.shutdown()

    def test_legacy_public_packet_not_replaced(self):
        state=bridge.MusicState()
        packet=state.snapshot()
        self.assertIsNone(packet["control_detail"])
        self.assertIn("audio_detail",packet)
        self.assertIn("hand",packet)
        self.assertEqual(packet["protocol_version"],3)
        json.dumps(packet,allow_nan=False)


if __name__ == "__main__":
    unittest.main()
