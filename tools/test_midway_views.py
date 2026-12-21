"""Capture comparable park and booth views from one served Festival Simulator."""
import argparse
from pathlib import Path
from urllib.parse import urlencode

from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("url")
parser.add_argument("--shots", type=Path, required=True)
parser.add_argument("--backend", choices=("webgpu", "webgl2"), default="webgpu")
parser.add_argument("--executable")
parser.add_argument("--software", action="store_true")
args = parser.parse_args()
args.shots.mkdir(parents=True, exist_ok=True)

CASES = {
    "wheel": "1,cam=4,parkview=wheel,state=groove,beat=110.35",
    "midway": "1,cam=4,parkview=midway,state=groove,beat=110.35",
    "coaster": "1,cam=1,parkview=coaster,park=loop,state=groove,beat=110.35",
    "rocket-pad": "1,cam=0,parkview=rocket,park=rocket-pad,state=groove,beat=110.35",
    "rocket-launch": "1,cam=0,parkview=rocket,park=rocket-launch,state=drop,beat=82.15",
    "booth": "1,cam=3,state=groove,beat=110.35",
}

with sync_playwright() as pw:
    flags = ["--disable-dev-shm-usage"]
    if args.software:
        flags.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
    browser = pw.chromium.launch(executable_path=args.executable, args=flags)
    for name, qa in CASES.items():
        page = browser.new_page(viewport={"width": 1280, "height": 720}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error"
                and any(s in msg.text.lower() for s in ("panicked", "shader", "device lost")) else None)
        page.add_init_script("localStorage.setItem('festivalHudHidden','1')")
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        url = args.url + ("&" if "?" in args.url else "?") + urlencode({"backend": args.backend, "qa": qa})
        page.goto(url, wait_until="domcontentloaded", timeout=120_000)
        page.wait_for_function(
            "([qa, backend]) => window.__festivalQa === qa && window.__festivalBackend === backend"
            " && !!window.__festivalLastHud && bevy.width === 1280 && bevy.height === 720",
            arg=[qa, args.backend], timeout=150_000,
        )
        page.wait_for_selector("#loading", state="detached", timeout=150_000)
        page.screenshot(path=args.shots / f"{name}.jpg", type="jpeg", quality=92, timeout=120_000)
        assert not errors, (name, errors)
        assert not page.locator("#look-switch").count(), name
        print(name, page.evaluate("(window.__festivalLastHud || {}).adapter"), flush=True)
        page.close()
    browser.close()
