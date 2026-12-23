#!/usr/bin/env python3
"""Load the real Bevy browser entry point and force representative LED programs."""
import argparse
import json
import pathlib
import re
import time
from playwright.sync_api import sync_playwright

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("url")
p.add_argument("--chrome")
p.add_argument("--software", action="store_true")
p.add_argument("--shots", type=pathlib.Path)
p.add_argument("--backend", default="webgpu", choices=["webgpu", "webgl2"])
p.add_argument("--programs", default="0,9,10,12,18,19,20,21,22,23,24,25,26,27,28,29,30")
a = p.parse_args()
if a.shots:
    a.shots.mkdir(parents=True, exist_ok=True)

flags = ["--disable-dev-shm-usage", "--mute-audio"]
if a.software:
    flags += ["--enable-unsafe-swiftshader", "--enable-unsafe-webgpu", "--use-angle=swiftshader"]

with sync_playwright() as play:
    browser = play.chromium.launch(headless=True, executable_path=a.chrome, args=flags)
    context = browser.new_context(viewport={"width": 960 if a.software else 1920,
                                            "height": 540 if a.software else 1080},
                                  device_scale_factor=1)
    context.route(re.compile(r"^http://(127\.0\.0\.1|localhost):5001/"), lambda route: route.abort())
    context.route(re.compile(r"^https://"), lambda route: route.abort())
    context.add_init_script("localStorage.setItem('festivalHudHidden','1')")
    page = context.new_page()
    errors = []
    warnings = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: warnings.append(m.text) if m.type in ("error", "warning") else None)
    for program in map(int, a.programs.split(",")):
        errors.clear()
        warnings.clear()
        tag = f"{a.url.rstrip('/')}/?backend={a.backend}&qa=1,state=drop,program={program},cam=5"
        page.goto(tag, wait_until="domcontentloaded", timeout=25_000)
        program_check = page.evaluate("() => window.__festivalQa")
        assert f"program={program}" in program_check, program_check
        try:
            page.wait_for_function("window.__festivalLastHud && document.querySelector('#loading') === null", timeout=40_000)
        except Exception:
            raw = page.evaluate("""async () => {
              let adapter = null;
              try { const x = await navigator.gpu?.requestAdapter(); adapter = x ? {
                 vendor:x.info.vendor, architecture:x.info.architecture, fallback:x.info.isFallbackAdapter
              } : null; } catch {}
              return {adapter,backend: window.__festivalBackend, text:document.querySelector('#loading')?.innerText,
                      fetched:performance.getEntriesByType('resource').map(r=>r.name).filter(x=>x.includes('wasm'))}
            }""")
            print(json.dumps({"failure": raw, "errors": errors, "warnings": warnings[-8:]}), flush=True)
            raise
        hud = page.evaluate("""() => ({backend:window.__festivalBackend, state:window.__festivalLastHud?.state,
                     canvas:[document.querySelector('#bevy')?.width,document.querySelector('#bevy')?.height]})""")
        assert hud["backend"] == a.backend and hud["state"] == "DROP", hud
        assert not errors, errors
        if a.shots:
            page.screenshot(path=str(a.shots / f"led-{program:02}.jpg"),type="jpeg",quality=86,timeout=12_000)
        print(json.dumps({"program": program, **hud, "software": a.software}), flush=True)
    browser.close()
