"""Actual Bridge process -> browser transport -> optional actual WASM HUD.

All VirtualDJ responses come from a read-only localhost fixture. Never use
a real plugin, sound card, user PC, credentials, or live VirtualDJ: the
Bridge is explicitly run with NO_AUDIO, NO_UPDATE, NO_PIP. Audio modes
replace only the capture endpoint with a generated stereo PCM stream. The test refuses
to start if its required localhost port is already occupied.
"""
import argparse
import json
import os
import re
import socket
import subprocess
import sys
import time
import urllib.request
from functools import partial
from http.server import BaseHTTPRequestHandler, SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Lock, Thread
from urllib.parse import parse_qs, urlparse
from playwright.sync_api import sync_playwright

p = argparse.ArgumentParser()
p.add_argument("--site", type=Path, required=True)
p.add_argument("--revision", required=True)
p.add_argument("--bridge", type=Path, required=True)
p.add_argument("--bridge-version",default="0.17.0")
p.add_argument("--executable", required=True)
p.add_argument("--mode", choices=["transport", "wasm", "audio-transport", "audio-wasm"], required=True)
p.add_argument("--out", type=Path, required=True)
a = p.parse_args()
is_audio = a.mode.startswith("audio-")
is_wasm = a.mode.endswith("wasm")
assert (a.site / "revision.txt").read_text().strip() == a.revision
a.out.mkdir(parents=True, exist_ok=True)
a.out = a.out.resolve()
a.bridge = a.bridge.resolve()
audio_mode_file = a.out / "audio-mode.txt"
a.site = a.site.resolve()
PORT = 5001
# Refuse to commandeer an existing Bridge before starting anything.
with socket.socket() as probe:
    probe.bind(("127.0.0.1", PORT))
lock = Lock()
mode = "active"
started = time.monotonic()
stopped_beat = 8.0
calls = []
observations = []
errors = []
console = []
processes = []

def set_mode(new):
    global mode, stopped_beat
    with lock:
        if mode in ("active", "neutral") and new not in ("active", "neutral"):
            stopped_beat = 8.0 + (time.monotonic() - started) * 2.1
        mode = new
    print("Fixture:", new, flush=True)

class MockVirtualDJ(BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        path = urlparse(self.path)
        script = parse_qs(path.query).get("script", [""])[0]
        with lock:
            state = mode
            frozen = stopped_beat
            calls.append((self.command, path.path, script))
        both = state in ("active", "neutral")
        active_deck = 1 if both else 2
        beat = 8.0 + (time.monotonic() - started) * 2.1
        body = None
        if script == "deck 1 get_beatpos":
            body = str(beat if both else frozen)
        elif script == "deck 2 get_beatpos":
            body = str(beat)
        elif script in ("deck 1 get_volume", "deck 2 get_volume"):
            body = ("0.8" if both else "0.0") if script[5] == "1" else ("0.3" if both else "0.9")
        elif "get_bpm" in script:
            body = "126"
        elif script in ("deck 1 play", "deck 2 play"):
            body = "true" if both or script[5] == "2" else "false"
        elif script == "get_activedeck":
            body = str(active_deck)
        elif script.startswith("get_text 'FESTCTRL1|"):
            deck = 1 if "`deck 1 filter`" in script else 2
            if state == "active":
                body = "FESTCTRL1|84%|on|on|on|1/4" if deck == 1 else "FESTCTRL1|16%|on|off|off|4"
            elif state == "neutral":
                body = "FESTCTRL1|50%|off|off|off|4"
            elif state in ("switched", "recovered"):
                body = "FESTCTRL1|16%|on|on|off|2" if deck == 2 else "FESTCTRL1|50%|off|off|off|4"
            # unsupported: return 404 for optional bundled controls and
            # all optional fallback commands, but leave normal beat alive.
        elif script.endswith(("filter", "eq_low", "eq_mid", "eq_high")):
            body = "50%"  # Legacy Hand data is independent of control_detail.
        elif script == "crossfader" or script == "get_vu_meter" or "get_spectrum_band" in script:
            body = "60%"
        elif script == "deck 1 get_title" or script == "deck 2 get_title":
            body = "Synthetic steady fixture"
        # Never supply a filesystem path, real metadata, cue, or track file.
        if path.path != "/query":
            body = None
        data = (body or "").encode()
        self.send_response(200 if body is not None else 404)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        try:
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            pass

class Site(SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        if not is_wasm and urlparse(self.path).path == "/":
            # Use the actual compiled site's JS, excluding ONLY its Bevy
            # module loader to isolate transport as in the existing tests.
            html = re.sub(r'<script type="module">[\s\S]*?</script>', "",
                          (a.site / "index.html").read_text())
            data = html.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        else:
            super().do_GET()

def stop_bridge(proc):
    if proc.poll() is None:
        proc.terminate()
        try: proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5)

def start_bridge(plugin_port):
    env = dict(os.environ, VDJ_HOST="127.0.0.1", VDJ_PORT=str(plugin_port),
        VDJ_PASSWORD="", FESTIVAL_BRIDGE_PORT=str(PORT), FESTIVAL_FORCE_DEMO="0",
        FESTIVAL_NO_AUDIO="1", FESTIVAL_NO_UPDATE="1", FESTIVAL_NO_PIP="1",
        FESTIVAL_DIAG_LOG=str(a.out / "bridge-diagnostics.jsonl"))
    # Audio QA substitutes ONLY a fake PyAudio endpoint, with an explicit
    # guard against any real sound-card capture from the Bridge.
    cmd=[sys.executable, str(a.bridge)]
    if is_audio:
        env["FESTIVAL_QA_AUDIO_MODE"]=str(audio_mode_file)
        cmd=[sys.executable, str(Path(__file__).with_name("run_synthetic_audio_bridge.py").resolve()),str(a.bridge)]
    # Use a log file rather than a pipe: no blocked child on verbose output.
    with (a.out / "bridge-process.log").open("ab") as log:
        proc = subprocess.Popen(cmd, env=env,
            cwd=a.out, stdout=log, stderr=subprocess.STDOUT)
    processes.append(proc)
    end = time.monotonic() + 10
    while time.monotonic() < end:
        if proc.poll() is not None:
            raise RuntimeError(f"Bridge exited: {proc.returncode}")
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/health", timeout=.4) as response:
                health = json.load(response)
            if health.get("ok") and health.get("bridge_version") == a.bridge_version:
                return proc
        except (OSError, ValueError):
            pass
        time.sleep(.05)
    raise AssertionError(f"Exact Bridge {a.bridge_version} did not open its health endpoint")

BASE = f"p.protocol_version===3 && p.bridge_version==={json.dumps(a.bridge_version)} && p.source==='virtualdj' && p.playing===true"
def wait_packet(tab, label, predicate, live=None):
    # Evaluate real EventSource JSON, not a fabricated window value.
    if live is not None:
        tab.evaluate("window.__e2eMatchedHud = undefined")
    script = """() => {
        try {
            const p=JSON.parse(window.__readFestivalJson?.()||'null');
            const h=window.__festivalLastHud;
            const d=p?.control_detail;
            if(p && (""" + BASE + """) && (""" + predicate + """)) {
                """ + (f"""
                // Wait for another actual WASM update after the matching
                // raw packet; an old HUD cannot satisfy a new transition.
                if (!h) return false;
                if (window.__e2eMatchedHud===undefined) {{
                    window.__e2eMatchedHud=h; return false;
                }}
                if(h===window.__e2eMatchedHud || h.source!=='virtualdj'
                    || h.control_detail_live!=={str(live).lower()}) return false;
                """ if live is not None else "") + """
                return {seq:window.__readFestivalSeq(),packet:p,hud:h||null};
            }
        } catch(e) {}
        return false;
    }"""
    timeout = 150_000 if is_wasm else 12_000
    obs = tab.wait_for_function(script, polling=100, timeout=timeout).json_value()
    packet = obs["packet"]
    detail = packet.get("control_detail")
    assert not packet["drop_detected"], (label, packet["state_reason"])
    assert isinstance(obs["seq"], (int, float)) and obs["seq"] > 0
    if detail is not None:
        assert detail["deck"] == packet["deck"] and 0 <= detail["sample_age_ms"] < 1250, detail
    # Keep only relevant, non-private synthetic telemetry in the evidence.
    summary = dict(label=label, seq=obs["seq"], source=packet["source"],
        quality=packet["signal_quality"], deck=packet["deck"], bpm=packet["bpm"],
        playing=packet["playing"], beat=packet["beat_number"], control_detail=detail,
        drop=packet["drop_detected"], hud=obs["hud"])
    observations.append(summary)
    print(json.dumps(summary, ensure_ascii=False), flush=True)
    (a.out / "observations.json").write_text(json.dumps(observations, indent=2, ensure_ascii=False))
    return summary

ACTIVE = "p.deck===1 && d?.deck===1 && d.filter_active===true && d.filter_position===0.84 && d.loop_active===true && d.loop_beats===0.25 && d.effects_active===true && d.mix_overlap===0.6"
NEUTRAL = "p.deck===1 && d?.deck===1 && d.filter_active===false && d.loop_active===false && d.effects_active===false && d.loop_beats===undefined && d.mix_overlap===0.6"
SWITCHED = "p.deck===2 && d?.deck===2 && d.filter_active===true && d.filter_position===0.16 && d.loop_active===true && d.loop_beats===2 && d.effects_active===false && d.mix_overlap===undefined"
UNSUPPORTED = "p.deck===2 && d===null"

def set_audio(mode):
    tmp=audio_mode_file.with_suffix(".new")
    tmp.write_text(mode)
    tmp.replace(audio_mode_file)
    print("PCM fixture:",mode,flush=True)

def save_audio(obs):
    observations.append(obs)
    print(json.dumps(obs,ensure_ascii=False),flush=True)
    (a.out/"observations.json").write_text(json.dumps(observations,indent=2,ensure_ascii=False))

def wait_audio(tab,label,predicate,live=None,lights=None):
    if live is not None: tab.evaluate("window.__e2eAudioMatchedHud=undefined")
    script="""() => {
        const p=JSON.parse(window.__readFestivalJson?.()||'null');
        const d=p?.audio_detail,h=window.__festivalLastHud,l=window.__festivalLighting;
        if(!p || p.protocol_version!==3 || p.bridge_version!==__EXPECTED_BRIDGE__
          || !p.playing || !p.source.startsWith('virtualdj') || !("""+predicate+""")) return false;
        """+(f"""
        if(!h) return false;
        if(window.__e2eAudioMatchedHud===undefined){{
            window.__e2eAudioMatchedHud=h;return false;
        }}
        if(h===window.__e2eAudioMatchedHud || !h.source.startsWith('virtualdj')
           || h.audio_detail_live!=={str(live).lower()})return false;
        """ if live is not None else "")+(f"if(!l || !(l.micro {lights}))return false;" if lights else "")+"""
        return {seq:window.__readFestivalSeq(),source:p.source,quality:p.signal_quality,
            playing:p.playing,beat:p.beat_number,drop:p.drop_detected,
            energyDomain:p.diagnostics?.energy_domain, dropEvents:(p.events||[]).filter(e=>e.type==='drop_impact'),
            detail:d,hud:h||null,lights:l||null};
    }"""
    script=script.replace("__EXPECTED_BRIDGE__",json.dumps(a.bridge_version))
    obs=tab.wait_for_function(script,polling=100,timeout=150_000 if is_wasm else 12_000).json_value()
    obs["label"]=label
    if a.bridge_version!="0.17.0":
        assert not obs["drop"] and not obs["dropEvents"], (label,obs)
        if label in ("true_zero_pcm","capture_stale_beat_alive"):
            assert obs["energyDomain"]=="spectrum",obs
        elif label in ("stereo_panned_bass_and_high","capture_recovers"):
            assert obs["energyDomain"]=="pcm",obs
    if obs["detail"] is not None:
        d=obs["detail"]
        assert 0<=d["sample_age_ms"]<=250 and len(d["bands"])==8 and len(d["wave"])==16
        assert len(d["transients"])==8
    save_audio(obs)
    return obs

def collect_phrase(tab,mode,band):
    set_audio(mode)
    # Sample the real latest EventSource packet, retaining sequence IDs
    # rather than counting a held onset repeatedly.
    result=tab.evaluate("""async band=>{
        let seen=new Map(), packets=0, lastSeq=-1, dropPackets=0;
        const t=performance.now();
        return await new Promise(resolve=>{
            const tick=setInterval(()=>{
                const ms=performance.now()-t;
                try{
                    const p=JSON.parse(window.__readFestivalJson?.()||'null');
                    const seq=window.__readFestivalSeq?.();
                    if(ms>350 && p?.audio_detail && seq!==lastSeq){
                        lastSeq=seq;packets++;
                        if(p.drop_detected)dropPackets++;
                        for(const h of p.audio_detail.micro||[]){
                            if(h.band===band && !seen.has(h.seq)){
                                seen.set(h.seq, {...h,packetAge:p.audio_detail.sample_age_ms,arrival:ms});
                            }
                        }
                    }
                }catch(e){}
                if(ms>=3800){clearInterval(tick);resolve({packets,dropPackets,hits:[...seen.values()]})}
            },10);
        });
    }""",band)
    # Real time scheduling and 30 Hz SSE may miss individual captures, but
    # the rapid final notes must still make it to the browser.
    good=[h for h in result["hits"] if .0<=h["packetAge"]<=250]
    assert len(good)>=10,(mode,result)
    assert min(h["gap_ms"] for h in good if h["gap_ms"]>0)<75,(mode,result)
    assert result["dropPackets"]==0,(mode,result)
    # No structural drop is required for a high/mid transient to arrive.
    record=dict(label=mode+"_accelerating",band=band,**result)
    save_audio(record)

def run_audio(tab):
    live=True if is_wasm else None
    panned="p.source==='virtualdj+audio' && d && !d.silence && d.bands[1]>.9 && d.bands[6]>.8"
    wait_audio(tab,"stereo_panned_bass_and_high",panned,live)
    for mode,band in (("mid",1),("high",2)):
        if not is_wasm:
            collect_phrase(tab,mode,band)
        else:
            set_audio(mode)
            # Actual batch telemetry: a physical micro lane is enabled,
            # with the matching spectral group in the same real SSE data.
            wait_audio(tab,mode+"_micro_laser_lane",
                f"p.source==='virtualdj+audio' && d && d.micro.some(x=>x.band==={band} && x.strength>.25)",
                True,">0")
    set_audio("quiet")
    wait_audio(tab,"true_zero_pcm",
        "d && d.silence && d.level===0 && d.wave.every(x=>x===0) && d.micro.length===0",
        live,"===0" if is_wasm else None)
    set_audio("stall")
    wait_audio(tab,"capture_stale_beat_alive","d===null && p.source==='virtualdj'",
        False if is_wasm else None,"===0" if is_wasm else None)
    set_audio("panned")
    wait_audio(tab,"capture_recovers",panned,live)
    if a.bridge_version!="0.17.0":
        # A reactive candidate may evaluate 0.38 beat after the crossing.
        # Observe well beyond that window; event history catches even a
        # short pulse missed by a slow software-rendered frame.
        tab.wait_for_timeout(3000)
        wait_audio(tab,"stable_after_recovery_no_delayed_drop",panned,live)

if is_audio: set_audio("panned")

with ThreadingHTTPServer(("127.0.0.1", 0), MockVirtualDJ) as plugin, \
     ThreadingHTTPServer(("127.0.0.1", 0), partial(Site, directory=a.site)) as site:
    for server in (plugin, site):
        Thread(target=server.serve_forever, daemon=True).start()
    origin = f"http://127.0.0.1:{site.server_port}"
    try:
        proc = start_bridge(plugin.server_port)
        with sync_playwright() as pw:
            flags = ["--no-sandbox", "--disable-dev-shm-usage", "--mute-audio",
                "--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
            browser = pw.chromium.launch(executable_path=a.executable, headless=True,
                                        args=flags, timeout=45_000)
            try:
                context = browser.new_context(viewport={"width":640,"height":360}, device_scale_factor=1)
                context.route("**/*", lambda route: route.continue_()
                    if route.request.url.startswith((origin+"/", f"http://127.0.0.1:{PORT}/"))
                    else route.abort())
                tab = context.new_page()
                tab.on("pageerror", lambda e: errors.append(str(e)))
                tab.on("console", lambda m: console.append(m.text[:1000]) if m.type in ("error","warning") else None)
                # Never force state=...; that would replace actual music with
                # a demo and clear control_detail in the Rust consumer.
                suffix = "/?backend=webgl2&qa=1,cam=5,program=3&crowd=off" if is_wasm else "/"
                if is_audio and is_wasm:
                    suffix="/?backend=webgl2&qa=1,cam=5,program=17,lights=1&crowd=off"
                tab.goto(origin+suffix, wait_until="domcontentloaded", timeout=35_000)
                if is_wasm:
                    tab.wait_for_function("window.__festivalLastHud && !document.querySelector('#loading')", timeout=150_000)
                if is_audio:
                    run_audio(tab)
                else:
                    live = True if is_wasm else None
                    first = wait_packet(tab, "active_filter_loop_fx_overlap", ACTIVE, live)
                    if a.mode=="transport":
                        set_mode("neutral")
                        wait_packet(tab, "controls_explicitly_off", NEUTRAL)
                    set_mode("switched")
                    wait_packet(tab, "deck2_new_controls_no_overlap", SWITCHED, live)
                    set_mode("unsupported")
                    unavailable = wait_packet(tab, "optional_controls_unavailable_beat_alive", UNSUPPORTED,
                                False if is_wasm else None)
                    if is_wasm:
                        assert unavailable["hud"]["drops"] == first["hud"]["drops"], observations
                    # A new real Bridge process (same port and actual endpoint)
                    # proves the existing browser EventSource reconnect path.
                    prev = observations[-1]["seq"]
                    stop_bridge(proc)
                    set_mode("recovered")
                    time.sleep(.65)
                    proc = start_bridge(plugin.server_port)
                    recovered = wait_packet(tab, "actual_bridge_restart_recovers_controls", SWITCHED, live)
                    assert recovered["seq"] > prev, (prev, recovered)
                assert all(method=="GET" and path=="/query" for method,path,_ in calls)
                if not is_audio: assert any("FESTCTRL1|" in script for _,_,script in calls)
                assert not errors, errors
                if is_wasm:
                    assert tab.evaluate("window.__festivalBackend")=="webgl2"
                    # Diagnostic only: prove the game, not just its HUD, is
                    # on screen. QA crowd off/640x360, not production quality.
                    from PIL import Image
                    image = a.out/"live-recovered.png"
                    tab.screenshot(path=str(image), timeout=60_000)
                    pixels = list(Image.open(image).convert("RGB").crop((70,45,570,315)).getdata())
                    assert sum(max(x)>48 for x in pixels)/len(pixels) > .012
                print(f"PASS {a.mode}: real Bridge, actual browser; {len(observations)} observations, {len(calls)} read-only queries.", flush=True)
            finally:
                try:
                    (a.out/"browser-diagnostic.json").write_text(json.dumps({
                        "errors":errors, "console":console[-40:],
                        "queries":len(calls), "read_only":all(m=="GET" and p=="/query" for m,p,_ in calls),
                        "last":tab.evaluate("""() => ({hud:window.__festivalLastHud,seq:window.__readFestivalSeq?.(),
                            json:window.__readFestivalJson?.(),backend:window.__festivalBackend})""")
                    },indent=2,ensure_ascii=False))
                except Exception as exc:
                    print("Diagnostic:",str(exc),flush=True)
                browser.close()
    finally:
        for proc in processes: stop_bridge(proc)
        site.shutdown();plugin.shutdown()
