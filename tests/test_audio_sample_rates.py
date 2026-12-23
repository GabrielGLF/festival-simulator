"""Exercise exact Bridge PCM capture + fuse + HTTP/SSE with fake WASAPI rates.
No real audio device or VirtualDJ; all servers bind loopback on ephemeral ports.
"""
import argparse, collections, concurrent.futures, json, math, os, queue, socket, subprocess, sys, time, urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.parse import parse_qs, urlparse

class Plugin(BaseHTTPRequestHandler):
    start=time.monotonic()
    def log_message(self,*_): pass
    def do_GET(self):
        path=urlparse(self.path);s=parse_qs(path.query).get("script",[""])[0];value=None
        if path.path=="/query":
            if s=="deck 1 get_beatpos":value=str(8+(time.monotonic()-self.start)*2.1)
            elif s=="deck 2 get_beatpos":value="8"
            elif s=="deck 1 play":value="true"
            elif s=="deck 2 play":value="false"
            elif s=="get_activedeck":value="1"
            elif "get_bpm" in s:value="126"
            elif s=="deck 1 get_volume":value="0.8"
            elif s=="deck 2 get_volume":value="0.0"
            elif s.endswith(("filter","eq_low","eq_mid","eq_high")):value="50%"
            elif s=="crossfader" or s=="get_vu_meter" or "get_spectrum_band" in s:value="60%"
            elif s=="deck 1 get_title":value="Synthetic rate fixture"
        body=(value or "").encode();self.send_response(200 if value is not None else 404)
        self.send_header("Content-Length",str(len(body)));self.end_headers()
        try:self.wfile.write(body)
        except OSError:pass

def unused_port():
    with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]

def exercise(bridge,root,rate,channels):
    out=root/f"{rate}-{channels}ch";out.mkdir(parents=True,exist_ok=True)
    mode=out/"mode.txt";mode.write_text("panned")
    plugin=ThreadingHTTPServer(("127.0.0.1",0),Plugin)
    Thread(target=plugin.serve_forever,daemon=True).start()
    port=unused_port();base=f"http://127.0.0.1:{port}"
    env=dict(os.environ,VDJ_HOST="127.0.0.1",VDJ_PORT=str(plugin.server_port),VDJ_PASSWORD="",
             FESTIVAL_BRIDGE_PORT=str(port),FESTIVAL_FORCE_DEMO="0",FESTIVAL_NO_AUDIO="1",
             FESTIVAL_NO_UPDATE="1",FESTIVAL_NO_PIP="1",FESTIVAL_AUDIO_DEVICE="",
             FESTIVAL_DIAG_LOG=str(out/"diagnostics.jsonl"),FESTIVAL_QA_AUDIO_MODE=str(mode),
             FESTIVAL_QA_RATE=str(rate),FESTIVAL_QA_CHANNELS=str(channels))
    fixture=Path(__file__).with_name("run_synthetic_audio_bridge.py").resolve()
    log=(out/"bridge.log").open("w")
    proc=subprocess.Popen([sys.executable,str(fixture),str(bridge)],env=env,cwd=out,stdout=log,stderr=subprocess.STDOUT)
    q=queue.Queue();history=[];drop_events=set()
    def reader():
        try:
            with urllib.request.urlopen(base+"/events",timeout=6) as res:
                for line in res:
                    if line.startswith(b"data:"):
                        packet=json.loads(line[5:])
                        for event in packet.get("events",[]):
                            if event.get("type")=="drop_impact":drop_events.add(event.get("seq"))
                        q.put((time.monotonic(),packet))
        except (OSError,ValueError):pass
    def set_mode(m):
        tmp=mode.with_suffix(".new");tmp.write_text(m);tmp.replace(mode)
        return time.monotonic()
    def wait_for(label,predicate,timeout=7):
        deadline=time.monotonic()+timeout
        while time.monotonic()<deadline:
            try:t,p=q.get(timeout=.2)
            except queue.Empty:continue
            if predicate(p):
                history.append({"label":label,"source":p.get("source"),"audio":p.get("audio_detail"),"drop":p.get("drop_detected")})
                return p
        raise AssertionError(f"{rate}/{channels} timeout: {label}")
    def collect(m,band):
        start=set_mode(m);seen={};packets=0;drops=0
        while time.monotonic()<start+3.85:
            try:t,p=q.get(timeout=.15)
            except queue.Empty:continue
            if t<start+.35 or p.get("source")!="virtualdj+audio":continue
            a=p.get("audio_detail")
            if not a:continue
            packets+=1;drops+=int(bool(p.get("drop_detected")))
            assert 0<=a["sample_age_ms"]<=250
            for h in a.get("micro",[]):
                if h["band"]==band:seen.setdefault(h["seq"],h)
        gaps=[h["gap_ms"] for h in seen.values() if h["gap_ms"]>0]
        r=dict(label=m,unique=len(seen),packets=packets,min_gap_ms=min(gaps) if gaps else None,drop_packets=drops)
        history.append(r);return r
    try:
        deadline=time.monotonic()+10
        health=None
        while time.monotonic()<deadline:
            if proc.poll() is not None:raise RuntimeError(f"Bridge exited {proc.returncode}")
            try:
                with urllib.request.urlopen(base+"/health",timeout=.5) as res:health=json.load(res)
                if health.get("bridge_version")=="0.17.1" and health.get("ok"):break
            except (OSError,ValueError):pass
            time.sleep(.05)
        assert health and health.get("bridge_version")=="0.17.1"
        Thread(target=reader,daemon=True).start()
        def panned(p):
            a=p.get("audio_detail")
            return p.get("source")=="virtualdj+audio" and a and not a["silence"] and a["bands"][1]>.9 and a["bands"][6]>.8
        first=wait_for("panned",panned)
        mid=collect("mid",1);high=collect("high",2)
        set_mode("quiet");wait_for("quiet",lambda p: (p.get("audio_detail") or {}).get("silence") is True and not p["audio_detail"].get("micro") and p["audio_detail"]["level"]==0)
        set_mode("stall");wait_for("stale",lambda p:p.get("source")=="virtualdj" and p.get("audio_detail") is None)
        set_mode("panned");wait_for("recovered",panned)
        # A delayed impact would survive in the Bridge event history even
        # if its brief pulse landed between SSE reads. Observe 3 more seconds.
        deadline=time.monotonic()+3.0
        recovery_drop_packets=0
        while time.monotonic()<deadline:
            try:_,packet=q.get(timeout=.15)
            except queue.Empty:continue
            recovery_drop_packets+=int(bool(packet.get("drop_detected")))
        # Original 48k real browser fixture required >=10/13 and min gap <75ms.
        musical=all(r["unique"]>=10 and r["min_gap_ms"] is not None and r["min_gap_ms"]<75 and not r["drop_packets"] for r in (mid,high)) and not recovery_drop_packets and not drop_events
        result=dict(rate=rate,channels=channels,transport="pass",micro="pass" if musical else "inspect",mid=mid,high=high,
                    panned_bands=[first["audio_detail"]["bands"][1],first["audio_detail"]["bands"][6]],quiet_stale_recovered=True,recovery_drop_packets=recovery_drop_packets,drop_events=len(drop_events))
    except Exception as e:
        result=dict(rate=rate,channels=channels,transport="fail",error=repr(e))
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=5)
            except subprocess.TimeoutExpired:proc.kill();proc.wait()
        log.close();plugin.shutdown();plugin.server_close()
        (out/"result.json").write_text(json.dumps(result,indent=2)+"\n")
        (out/"observations.json").write_text(json.dumps(history,indent=2)+"\n")
    return result

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--bridge",required=True,type=Path);p.add_argument("--out",required=True,type=Path)
    p.add_argument("--configs",default="44100:1,44100:2,48000:2,96000:2,96000:8")
    p.add_argument("--workers",type=int,default=2)
    a=p.parse_args();a.out.mkdir(parents=True,exist_ok=True)
    configs=[tuple(map(int,s.split(":"))) for s in a.configs.split(",")]
    with concurrent.futures.ThreadPoolExecutor(max_workers=a.workers) as ex:
        results=list(ex.map(lambda c:exercise(a.bridge.resolve(),a.out.resolve(),*c),configs))
    print(json.dumps(results,indent=2))
    (a.out/"summary.json").write_text(json.dumps(results,indent=2)+"\n")
    return 0 if all(x.get("transport")=="pass" and x.get("micro")=="pass" for x in results) else 1
if __name__=="__main__":raise SystemExit(main())
