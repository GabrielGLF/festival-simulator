#!/usr/bin/env python3
"""Render the actual candidate WASM in isolated Chromium software mode.

This is a correctness/visual smoke, not a performance benchmark. It never
uses the owner's Bridge, local VirtualDJ, camera/audio capture, or hardware.
"""
import argparse
import json
import re
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from playwright.sync_api import sync_playwright
from PIL import Image

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("--site", type=Path, required=True)
p.add_argument("--revision", required=True)
p.add_argument("--executable", required=True)
p.add_argument("--backend", choices=["webgpu","webgl2","auto"], required=True)
p.add_argument("--out", type=Path, required=True)
p.add_argument("--programs", default="28,29,30")
p.add_argument("--camera",type=int,default=5)
p.add_argument("--beat",type=float,default=100.15)
p.add_argument("--mature-updates",type=int,default=0,
    help="Wait for distinct real WASM HUD objects, not wall-clock sleep")
p.add_argument("--wristbands",choices=["on","off"],default="on")
p.add_argument("--state",choices=["drop","high","groove","breakdown"],default="drop")
p.add_argument("--character",choices=["psytrance","techno","progressive","bigroom"])
p.add_argument("--preset",type=int,choices=[0,1,2,3])
for key in ("kick","bass","snare","hat"):
    p.add_argument("--"+key,type=float,choices=[0.,1.],required=True)
p.add_argument("--expected-dialogue",choices=["positive","negative","neutral","protected","none"],default="none")
a = p.parse_args()
assert (a.site/"revision.txt").read_text().strip() == a.revision
a.out.mkdir(parents=True, exist_ok=True)
flags = ["--no-sandbox","--disable-dev-shm-usage","--mute-audio",
    "--enable-unsafe-swiftshader","--enable-unsafe-webgpu","--use-angle=swiftshader"]
programs = [None if v=="auto" else int(v) for v in a.programs.split(",")]
label_style={"psytrance":"hipnótica","techno":"industrial","progressive":"melódica","bigroom":"monumental"}
expected_state={"drop":"DROP","high":"HIGH_ENERGY","groove":"GROOVE","breakdown":"BREAKDOWN"}[a.state]
expected_backend="webgl2" if a.backend=="auto" else a.backend
results = []
class Handler(SimpleHTTPRequestHandler):
    def log_message(self, _format, *args): pass

with ThreadingHTTPServer(("127.0.0.1",0),partial(Handler,directory=a.site)) as server:
    Thread(target=server.serve_forever,daemon=True).start()
    origin = f"http://127.0.0.1:{server.server_port}"
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=a.executable,
            headless=True,args=flags, timeout=45_000)
        try:
            context=browser.new_context(viewport={"width":960,"height":540},device_scale_factor=1)
            context.route("**/*",lambda route: route.continue_() if route.request.url.startswith(origin+"/") else route.abort())
            context.add_init_script("localStorage.setItem('festivalHudHidden','1')")
            for program in programs:
                page=context.new_page()
                errors=[]; warnings=[]; wrist_logs=[]; dialogue_logs=[]
                page.on("pageerror",lambda e: errors.append(str(e)))
                page.on("console",lambda m: warnings.append(m.text[:1000]) if m.type in ("error","warning") else None)
                page.on("console",lambda m: wrist_logs.append(m.text[:1000]) if "Audience wristbands by sector" in m.text else None)
                page.on("console",lambda m: dialogue_logs.append(m.text[:1000]) if "Beam dialogue trace" in m.text else None)
                try:
                    # Both backends run the same scene; viewport is smaller
                    # strictly for software CI, not a user quality profile.
                    tag = "auto" if program is None else f"{program:02}"
                    forced="" if a.backend=="auto" else f"backend={a.backend}&"
                    controls=f"qa=1,state={a.state},cam={a.camera},beat={a.beat}"
                    if a.wristbands=="off": controls+=",wristbands=off"
                    if program is not None: controls+=f",program={program}"
                    if a.character: controls+=f",character={a.character}"
                    if a.preset is not None: controls+=f",preset={a.preset}"
                    controls+="".join(f",{key}={getattr(a,key)}" for key in ("kick","bass","snare","hat"))
                    controls+=",dialogue=trace"
                    url=f"{origin}/?{forced}{controls}"
                    page.goto(url,wait_until="domcontentloaded",timeout=35_000)
                    page.wait_for_function("window.__festivalLastHud && document.querySelector('#loading')===null",timeout=120_000)
                    if a.mature_updates:
                        # Engine HUD is emitted at 50 ms simulation cadence.
                        # Count object changes; a CPU renderer might need
                        # much longer than one second to animate poses.
                        page.evaluate("window.__smokeHUDCount=0; window.__smokeHUDPrev=window.__festivalLastHud")
                        page.wait_for_function("""n => {
                            const cur=window.__festivalLastHud;
                            if(cur && cur!==window.__smokeHUDPrev){
                                window.__smokeHUDPrev=cur;window.__smokeHUDCount++;
                            }
                            return window.__smokeHUDCount>=n;
                        }""",arg=a.mature_updates,polling=100,timeout=240_000)
                    hud=page.evaluate("""() => ({backend:window.__festivalBackend,
                        state:window.__festivalLastHud?.state,
                        playing:window.__festivalLastHud?.playing,
                        energy:window.__festivalLastHud?.energy,
                        camera:window.__festivalLastHud?.extra,
                        matureHud:window.__smokeHUDCount??0,
                        canvas:[document.querySelector('#bevy')?.width,document.querySelector('#bevy')?.height],
                        qa:window.__festivalQa,
                        noAftermovie:!document.querySelector('#aftermovie,#am-toggle,#am-panel'),
                        tiktok:!!document.querySelector('#tt-toggle')})""")
                    assert hud["backend"]==expected_backend and hud["state"]==expected_state and hud["playing"],hud
                    assert hud["canvas"]==[960,540],hud
                    if program is not None: assert f"program={program}" in hud["qa"],hud
                    if a.character: assert label_style[a.character] in hud["camera"],hud
                    if a.preset is not None: assert f"preset={a.preset}" in hud["qa"],hud
                    assert hud["noAftermovie"] and hud["tiktok"],hud
                    # A successful HUD without visible pixels is not an
                    # accepted rendering. Give the first real frame time.
                    file=a.out/f"{a.backend}-program-{tag}.png"
                    bright=0; colors=0
                    for attempt in range(3):
                        page.wait_for_timeout(1250)
                        page.screenshot(path=str(file),timeout=35_000)
                        im=Image.open(file).convert("RGB")
                        # exclude HUD/controls in top/bottom 12% and borders.
                        area=im.crop((100,65,860,475))
                        pixels=list(area.getdata())
                        bright=sum(max(rgb)>48 for rgb in pixels)/len(pixels)
                        colors=len({tuple(v//16 for v in rgb) for rgb in pixels})
                        if bright>0.012 and colors>12: break
                    assert bright>0.012 and colors>12,(bright,colors)
                    assert not errors,errors
                    assert not any("panicked at" in m.lower() or "uncaught runtimeerror" in m.lower() for m in warnings),warnings[-10:]
                    trace=[]
                    for line in dialogue_logs:
                        match=re.search(r"Beam dialogue trace allowed=(true|false) beat=([-0-9.]+) balance=([-0-9.]+) left=([-0-9.]+) right=([-0-9.]+) pan=([-0-9.]+)",line)
                        if match:
                            allowed,beat,balance,left,right,pan=match.groups()
                            trace.append({"allowed":allowed=="true","beat":float(beat),"balance":float(balance),"left":float(left),"right":float(right),"pan":float(pan)})
                    if a.expected_dialogue!="none":
                        assert trace,dialogue_logs[-8:]
                        assert all(abs(x["left"]+x["right"]-2)<0.0002 for x in trace),trace[-8:]
                        assert all(abs(x["balance"])<=0.3001 and abs(x["pan"])<=5.4001 for x in trace),trace[-8:]
                        if a.expected_dialogue in ("positive","negative"):
                            sign=1 if a.expected_dialogue=="positive" else -1
                            assert any(x["allowed"] and sign*x["balance"]>0.12 and sign*x["pan"]>2 for x in trace),trace[-12:]
                        elif a.expected_dialogue=="neutral":
                            assert all(abs(x["balance"])<0.0001 and abs(x["pan"])<0.0001 for x in trace),trace[-8:]
                        else:
                            assert all(not x["allowed"] and abs(x["balance"])<0.0001 and abs(x["pan"])<0.0001 for x in trace),trace[-8:]
                    result={"expected_dialogue":a.expected_dialogue,"dialogue_trace":trace,"program":program, "hud":hud,"bright_fraction":bright,"quantized_colors":colors,
                        "status":"rendered","software_only":True,
                        "beat":a.beat,"mature_updates":a.mature_updates,"wristbands":a.wristbands,"preset":a.preset,
                        "instruments":{key:getattr(a,key) for key in ("kick","bass","snare","hat")},"wristband_logs":wrist_logs}
                    results.append(result)
                    print(json.dumps(result,ensure_ascii=False),flush=True)
                except Exception as exc:
                    diag={"program":program,"backend":a.backend,"error":str(exc),
                          "page_errors":errors[-10:],"console":warnings[-15:],"dialogue_logs":dialogue_logs[-20:]}
                    try:
                        diag["state"] = page.evaluate("""() => ({
                            matureHud:window.__smokeHUDCount??0,
                            loading:document.querySelector('#loading')?.innerText,
                            backend:window.__festivalBackend,lastHUD:window.__festivalLastHud,
                            wasm:performance.getEntriesByType('resource').map(r=>r.name).filter(x=>x.includes('wasm'))})""")
                        page.screenshot(path=str(a.out/f"{a.backend}-failure-{program}.png"),timeout=35_000)
                    except Exception as capture_error:
                        diag["capture_error"]=str(capture_error)
                    results.append(diag)
                    print(json.dumps(diag,ensure_ascii=False),flush=True)
                    raise
                finally:
                    (a.out/"results.json").write_text(json.dumps(results,ensure_ascii=False,indent=2))
                    page.close()
        finally:
            browser.close()
    server.shutdown()
