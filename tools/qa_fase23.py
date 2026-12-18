#!/usr/bin/env python3
"""QA Fase 22: BH estavel (groove/drop/silencio) + painel de drones.

Uso: DISPLAY=:98 tools/venv/bin/python tools/qa_fase22.py <base_url>
Captura via Page.captureScreenshot (inclui DOM do painel).
"""
import base64, json, os, subprocess, sys, time, urllib.request
import websocket

BASE = sys.argv[1].rstrip('/')
PORT = 9243
W, H = 854, 480

HOOK = """
(function(){
  const orig = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function(type, attrs) {
    if (type === 'webgl2' || type === 'webgl') {
      attrs = Object.assign({}, attrs || {}, {preserveDrawingBuffer: true});
    }
    return orig.call(this, type, attrs);
  };
  try { Object.defineProperty(window, 'devicePixelRatio',
        {get: function(){ return 0.5; }}); } catch(e) {}
  window.__frames = 0;
  const _raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => _raf((t) => { cb(t); window.__frames++; });
})();
"""

env = dict(os.environ)
env.setdefault("DISPLAY", ":98")
chrome = subprocess.Popen([
    "tools/chrome-linux64/chrome",
    "--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader",
    f"--window-size={W},{H}", f"--remote-debugging-port={PORT}",
    "--remote-debugging-address=127.0.0.1", "--disable-dev-shm-usage",
    "--no-first-run", "--user-data-dir=/tmp/chrome-qa-fase23",
    "--run-all-compositor-stages-before-draw",
    "--disable-threaded-animation", "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding", "--disable-gpu-watchdog",
    "--disable-gpu-process-crash-limit", "--mute-audio",
    "about:blank",
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)

try:
    tab = None
    for _ in range(60):
        try:
            req = urllib.request.Request(
                f"http://127.0.0.1:{PORT}/json/new?about:blank", method="PUT")
            tab = json.load(urllib.request.urlopen(req, timeout=2))
            break
        except Exception:
            time.sleep(0.3)
    ws = websocket.create_connection(tab["webSocketDebuggerUrl"], timeout=60)
    _id = 0
    pending = {}

    def pump(seconds):
        ws.settimeout(0.5)
        end = time.time() + seconds
        while time.time() < end:
            try:
                msg = json.loads(ws.recv())
            except Exception:
                continue
            if "id" in msg:
                pending[msg["id"]] = msg
            elif msg.get("method") == "Runtime.consoleAPICalled":
                print("CONSOLE:", json.dumps(msg)[:300], flush=True)
            elif msg.get("method") == "Runtime.exceptionThrown":
                print("EXCECAO:", json.dumps(msg)[:500], flush=True)

    def send(method, params=None, wait=90):
        global _id
        _id += 1
        mid = _id
        ws.send(json.dumps({"id": mid, "method": method, "params": params or {}}))
        end = time.time() + wait
        while time.time() < end:
            pump(0.5)
            if mid in pending:
                return pending.pop(mid)
        return None

    def ev(expr, wait=60):
        r = send("Runtime.evaluate",
                 {"expression": expr, "returnByValue": True}, wait=wait)
        res = (r or {}).get("result", {})
        if res.get("exceptionDetails"):
            print("JS ERRO:", json.dumps(res["exceptionDetails"])[:400], flush=True)
        return res.get("result", {}).get("value")

    def shot(out, dom=False):
        # canvas toDataURL (metodo provado dos harnesses anteriores);
        # p/ painel, captura da pagina via CDP com timeout curto e
        # cai p/ canvas se travar
        if dom:
            r = send("Page.captureScreenshot", {"format": "png"}, wait=45)
            data = (r or {}).get("result", {}).get("data")
            if data:
                open(out, "wb").write(base64.b64decode(data))
                print("salvo (dom)", out, flush=True)
                return
            print("captureScreenshot falhou, canvas", out, flush=True)
        shot_js = ev("(()=>{const c=document.querySelector('canvas#bevy');"
                     "return c?c.toDataURL('image/png'):null})()", wait=120)
        if shot_js:
            open(out, "wb").write(base64.b64decode(shot_js.split(",", 1)[1]))
            print("salvo", out, flush=True)
        else:
            print("sem captura", out, flush=True)

    def wait_frames(n=6, timeout=60):
        f0 = ev("window.__frames") or 0
        end = time.time() + timeout
        while time.time() < end:
            pump(1)
            if (ev("window.__frames") or 0) - f0 >= n:
                return True
        return False

    def goto(qa):
        send("Page.navigate", {"url": f"{BASE}/?qa={qa}"})
        start = time.time()
        while time.time() - start < 45:
            pump(1)
            if ev("!document.getElementById('loading')"):
                break
        print("init", qa, f"{time.time()-start:.0f}s", flush=True)
        pump(3)
        wait_frames(8)

    send("Page.enable")
    send("Runtime.enable")
    send("Emulation.setDeviceMetricsOverride",
         {"width": W, "height": H, "deviceScaleFactor": 1, "mobile": False})
    send("Page.addScriptToEvaluateOnNewDocument", {"source": HOOK})
    send("Page.bringToFront")
    send("Emulation.setFocusEmulationEnabled", {"enabled": True})

    shots = [
        ("1,state=drop,cam=12,beat=32.0,park=rocket", "qa/fase23-rocket-drop.png"),
    ]
    for qa, out in shots:
        goto(qa)
        shot(out)
    ws.close()
finally:
    chrome.terminate()
    try:
        chrome.wait(timeout=5)
    except Exception:
        chrome.kill()
