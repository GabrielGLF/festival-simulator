"""Compare the same full-quality show with the old/new crowd renderer.

Serve the built site, then run with Playwright installed:
    python tools/crowd_benchmark.py http://localhost:8765 --backend webgl2
    python tools/crowd_benchmark.py http://localhost:8765 --backend webgpu
Use --software only for smoke tests (never as a discrete-GPU benchmark).
"""
import argparse
import json
import math
import statistics
from pathlib import Path
from urllib.parse import urlencode

from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("url")
parser.add_argument("--backend", choices=("webgl2", "webgpu"), default="webgl2")
parser.add_argument("--modes", nargs="+", choices=("baseline", "optimized", "off"),
                    default=("baseline", "optimized", "off"))
parser.add_argument("--look", choices=("eclipse", "original"), default="eclipse")
parser.add_argument("--width", type=int, default=1280)
parser.add_argument("--height", type=int, default=720)
parser.add_argument("--warm", type=float, default=8)
parser.add_argument("--seconds", type=float, default=12)
parser.add_argument("--software", action="store_true")
parser.add_argument("--headed", action="store_true")
parser.add_argument("--executable", help="Use an existing Chromium/Chrome executable")
parser.add_argument("--screenshots", type=Path)
args = parser.parse_args()

with sync_playwright() as p:
    launch_args = ["--disable-dev-shm-usage"]
    if args.software:
        launch_args += ["--enable-unsafe-swiftshader"]
        launch_args += (["--use-angle=swiftshader"] if args.backend == "webgl2" else
                        ["--enable-unsafe-webgpu", "--use-angle=swiftshader",
                         "--enable-features=Vulkan", "--disable-vulkan-surface"])
    browser = p.chromium.launch(executable_path=args.executable, headless=not args.headed, args=launch_args)
    for mode in args.modes:
        page = browser.new_page(
            viewport={"width": args.width, "height": args.height},
            device_scale_factor=1,
        )
        bugs = []
        page.on("pageerror", lambda exc: bugs.append(str(exc)))
        def collect_render_errors(msg):
            body = msg.text.lower()
            if (msg.type == "error" or "%cerror" in body) and any(
                word in body for word in ("shader", "render pipeline", "panicked")
            ):
                bugs.append(msg.text)
        page.on("console", collect_render_errors)
        # Keep the demo identical, independent of locally running VirtualDJ/Bridge.
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        url = args.url + "?" + urlencode(dict(look=args.look, backend=args.backend, crowd=mode))
        page.goto(url, wait_until="domcontentloaded", timeout=120_000)
        page.wait_for_selector("#loading", state="detached", timeout=180_000)
        page.wait_for_timeout(int(args.warm * 1000))
        page.keyboard.press("d")
        samples = page.evaluate("""ms => new Promise(resolve => {
          if (document.hidden) throw new Error('Benchmark tab is hidden');
          let begin, last; const samples = [];
          function frame(t) {
            if (begin === undefined) begin = t;
            if (last !== undefined) samples.push(t - last);
            last = t;
            if (t - begin >= ms) resolve(samples);
            else requestAnimationFrame(frame);
          }
          requestAnimationFrame(frame);
        })""", args.seconds * 1000)
        if not samples:
            raise RuntimeError(f"{mode}: no browser frame samples")
        diag = page.locator("#diag").text_content(timeout=10_000)
        backend = page.evaluate("window.__festivalBackend")
        if backend != args.backend or bugs:
            raise RuntimeError(f"{mode}: backend={backend}, browser errors={bugs}")
        ordered = sorted(samples)
        print(json.dumps({
            "mode": mode, "backend": backend, "software": args.software,
            "frames": len(samples), "fps": round(1000 / statistics.mean(samples), 2),
            "median_ms": round(statistics.median(samples), 2),
            "p95_ms": round(ordered[math.ceil(len(ordered) * 0.95) - 1], 2),
            "diagnostic": diag.splitlines()[:4],
        }, ensure_ascii=False), flush=True)
        if args.screenshots is not None:
            args.screenshots.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=args.screenshots / f"{args.backend}-{args.look}-{mode}.png",
                            timeout=120_000)
        page.close()
    browser.close()
