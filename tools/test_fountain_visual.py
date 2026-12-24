#!/usr/bin/env python3
"""Render the actual candidate WASM in isolated Chromium software mode.

This is a correctness/visual smoke, not a performance benchmark. It never
uses the owner's Bridge, local VirtualDJ, camera/audio capture, or hardware.
"""
import argparse
import json
import re
import math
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
p.add_argument("--parkview",choices=["fountain","fountain-wide","none"],default="none")
p.add_argument("--park",choices=["loop","none"],default="none")
p.add_argument("--chase-trace",action="store_true")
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
                errors=[]; warnings=[]; wrist_logs=[]; chase_logs=[]
                page.on("pageerror",lambda e: errors.append(str(e)))
                page.on("console",lambda m: warnings.append(m.text[:1000]) if m.type in ("error","warning") else None)
                page.on("console",lambda m: wrist_logs.append(m.text[:1000]) if "Audience wristbands by sector" in m.text else None)
                page.on("console",lambda m: chase_logs.append(m.text[:1000]) if "Coaster chase pose=" in m.text else None)
                try:
                    # Both backends run the same scene; viewport is smaller
                    # strictly for software CI, not a user quality profile.
                    tag = "auto" if program is None else f"{program:02}"
                    forced="" if a.backend=="auto" else f"backend={a.backend}&"
                    controls=f"qa=1,state={a.state},cam={a.camera},beat={a.beat}"
                    if a.parkview != "none": controls+=f",parkview={a.parkview}"
                    if a.park != "none": controls+=f",park={a.park}"
                    if a.wristbands=="off": controls+=",wristbands=off"
                    if program is not None: controls+=f",program={program}"
                    if a.character: controls+=f",character={a.character}"
                    if a.preset is not None: controls+=f",preset={a.preset}"
                    if a.chase_trace: controls+=",coastertrace=1"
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
                    result={"program":program, "hud":hud,"bright_fraction":bright,"quantized_colors":colors,
                        "status":"rendered","software_only":True,
                        "beat":a.beat,"mature_updates":a.mature_updates,"wristbands":a.wristbands,"preset":a.preset,
                        "wristband_logs":wrist_logs}
                    if a.chase_trace:
                        trace=[]
                        for line in chase_logs:
                            m=re.search(r"Coaster chase pose=([-\d.]+) length=([-\d.]+) levels=\[([^\]]+)\]",line)
                            if not m: continue
                            pose,length=float(m[1]),float(m[2])
                            levels=[int(v.strip()) for v in m[3].split(",")]
                            assert length>0 and len(levels)==6 and all(0<=v<=12 for v in levels),line
                            phase=(pose%length)/length
                            # Actual HUD energy is rounded. Require matching
                            # geometric envelope with bounded .65..1 strength,
                            # allowing one quantization step at the edges.
                            for i,v in enumerate(levels):
                                d=((i+.5)/6-phase+.5)%1-.5
                                width=.31 if d<0 else .20
                                u=max(0,min(1,1-abs(d)/width))
                                envelope=u*u*(3-2*u)*12
                                assert round(envelope*.65)-1<=v<=round(envelope)+1,(line,i,envelope)
                            assert max(levels)>=3,line
                            trace.append({"pose":pose,"length":length,"phase":phase,"levels":levels})
                        assert len(trace)>=2,(len(trace),chase_logs[-10:])
                        assert len({x["pose"] for x in trace})>=2,trace
                        assert (trace[-1]["phase"]>.45 if a.park=="loop" else trace[-1]["phase"]<.25),trace
                        result["chase_trace"]=trace
                    results.append(result)
                    print(json.dumps(result,ensure_ascii=False),flush=True)
                except Exception as exc:
                    diag={"program":program,"backend":a.backend,"error":str(exc),
                          "page_errors":errors[-10:],"console":warnings[-15:],"chase_logs":chase_logs[-20:]}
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
