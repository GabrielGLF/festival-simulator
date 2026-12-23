"""Exact Bridge + SSE, plugin with only individual read queries (no bundle).
No physical audio device, real VirtualDJ, credentials or user PC.
"""
import argparse, collections, hashlib, json, os, queue, socket, subprocess, sys, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread, Lock
from urllib.parse import parse_qs, urlparse
p=argparse.ArgumentParser()
p.add_argument("--bridge",type=Path,required=True)
p.add_argument("--out",type=Path,required=True)
a=p.parse_args();a.out=a.out.resolve();a.out.mkdir(parents=True,exist_ok=True)
bridge_sha=hashlib.sha256(a.bridge.read_bytes()).hexdigest()
assert bridge_sha=="f3f44305a29a81acbd98d120e9aba200ae25436696e5ff1f479e765f1802a96e",bridge_sha
start=time.monotonic()
state={"mode":"initial"};lock=Lock();calls=collections.Counter()
class Plugin(BaseHTTPRequestHandler):
    def log_message(self,*_):pass
    def do_GET(self):
        u=urlparse(self.path);s=parse_qs(u.query).get("script",[""])[0]
        with lock:
            calls[s]+=1;mode=state["mode"]
        active=2 if mode=="second" else 1
        body=None
        if u.path=="/query":
            if s.startswith("get_text 'FESTCTRL1|"):
                body="unsupported" # HTTP succeeds but interpolation unavailable
            elif s.endswith("get_beatpos"):
                deck=int(s[5]);body=str(8+(time.monotonic()-start)*2.1 if deck==active else 8)
            elif s.endswith(" play"):
                body="true" if int(s[5])==active else "false"
            elif s=="get_activedeck":body=str(active)
            elif "get_bpm" in s:body="126"
            elif s.endswith("get_volume"):body="0.8" if int(s[5])==active else "0.0"
            elif s.endswith("filter_activate"):
                body="off" if mode=="neutral" else "on"
            elif s.endswith(" filter"):
                body={"initial":"82,5%","neutral":"50%","second":"16%","invalid":"invalid"}[mode]
            elif s.endswith(" loop"):
                body="off" if mode in ("neutral","invalid") else "on"
            elif s.endswith("get_loop"):
                body="4" if mode in ("neutral","invalid") else "1/4" if mode=="initial" else "2"
            elif s.endswith("effects_used 'deck'"):
                body="on" if mode=="initial" else "off"
            elif s.endswith(("eq_low","eq_mid","eq_high")):body="50%"
            elif s=="crossfader" or s=="get_vu_meter" or "get_spectrum_band" in s:body="60%"
            elif s.endswith("get_title"):body="Synthetic control legacy fixture"
        data=(body or "").encode()
        self.send_response(200 if body is not None else 404)
        self.send_header("Content-Length",str(len(data)));self.end_headers()
        try:self.wfile.write(data)
        except OSError:pass
def probe_port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
plugin=ThreadingHTTPServer(("127.0.0.1",0),Plugin)
Thread(target=plugin.serve_forever,daemon=True).start()
port=probe_port();base=f"http://127.0.0.1:{port}"
env=dict(os.environ,VDJ_HOST="127.0.0.1",VDJ_PORT=str(plugin.server_port),VDJ_PASSWORD="",
         FESTIVAL_BRIDGE_PORT=str(port),FESTIVAL_FORCE_DEMO="0",FESTIVAL_NO_AUDIO="1",
         FESTIVAL_NO_UPDATE="1",FESTIVAL_NO_PIP="1",FESTIVAL_DIAG_LOG=str(a.out/"diag.jsonl"))
q=queue.Queue();drops=set();observations=[];packet_count=0;drop_packets=0
def reader():
    try:
        with urllib.request.urlopen(base+"/events",timeout=8) as res:
            for line in res:
                if line.startswith(b"data:"):q.put(json.loads(line[5:]))
    except OSError:pass
def wait_for(mode,predicate,timeout=10):
    global packet_count,drop_packets
    with lock:state["mode"]=mode
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        try:packet=q.get(timeout=.15)
        except queue.Empty:continue
        packet_count+=1;drop_packets+=int(bool(packet.get("drop_detected")))
        for event in packet.get("events",[]):
            if event.get("type")=="drop_impact":drops.add(event.get("seq"))
        detail=packet.get("control_detail") or {}
        if detail:assert 0<=detail["sample_age_ms"]<=1250
        if packet.get("source")=="virtualdj" and packet.get("playing") and predicate(detail):
            observations.append({"phase":mode,"detail":detail});return
    raise AssertionError(f"{mode}: expected control detail not received")
with (a.out/"bridge.log").open("w") as log:
    proc=subprocess.Popen([sys.executable,str(a.bridge.resolve())],env=env,cwd=a.out,stdout=log,stderr=subprocess.STDOUT)
    try:
        end=time.monotonic()+10;health=None
        while time.monotonic()<end:
            try:
                with urllib.request.urlopen(base+"/health",timeout=.5) as res:health=json.load(res)
                if health.get("bridge_version")=="0.17.1" and health.get("ok"):break
            except (OSError,ValueError):pass
            time.sleep(.05)
        assert health and health.get("bridge_version")=="0.17.1"
        Thread(target=reader,daemon=True).start()
        wait_for("initial",lambda d:d.get("deck")==1 and d.get("filter_position")==.825 and d.get("filter_active") is True and d.get("loop_active") is True and d.get("loop_beats")==.25 and d.get("effects_active") is True)
        wait_for("invalid",lambda d:d.get("deck")==1 and "filter_position" not in d and d.get("loop_active") is False and "loop_beats" not in d and d.get("effects_active") is False)
        wait_for("neutral",lambda d:d.get("deck")==1 and d.get("filter_position")==.5 and d.get("filter_active") is False and d.get("loop_active") is False and "loop_beats" not in d and d.get("effects_active") is False)
        wait_for("second",lambda d:d.get("deck")==2 and d.get("filter_position")==.16 and d.get("filter_active") is True and d.get("loop_active") is True and d.get("loop_beats")==2 and d.get("effects_active") is False)
        bundle_calls=sum(n for s,n in calls.items() if s.startswith("get_text 'FESTCTRL1|"))
        assert bundle_calls==3, bundle_calls
        assert packet_count>0
        assert not drop_packets and not drops, (drop_packets,drops)
        result={"revision":"420be1b4bd21875571e0978997c063923edbd6fe","bridge_version":"0.17.1","bridge_sha256":bridge_sha,
                "fixture":"mock read-only VirtualDJ plugin without grouped query; actual SSE",
                "grouped_queries":bundle_calls,"packets_observed":packet_count,"drop_packets":drop_packets,"drop_events":len(drops),"phases":observations}
        (a.out/"summary.json").write_text(json.dumps(result,indent=2)+"\n")
        print(json.dumps(result,indent=2))
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=5)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
        plugin.shutdown();plugin.server_close()
