"""Render deterministic fixture shots of the original show and check laser chapters."""
import argparse
from pathlib import Path
from urllib.parse import urlencode
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("url")
parser.add_argument("--backend", choices=("webgpu", "webgl2"), default="webgpu")
parser.add_argument("--executable")
parser.add_argument("--software", action="store_true")
parser.add_argument("--shots", type=Path)
args = parser.parse_args()
if args.shots:
    args.shots.mkdir(parents=True, exist_ok=True)

# Pin visual motifs independently from the Rust phrase-timing test. The
# stock runtime still exercises normal groove, drop and blackout states.
cases = (
    ("buildup-sweep", "buildup", 9.1, 0, None, "l.base > 0 && l.vertical > 0 && l.curve === 0"),
    ("buildup-rise", "buildup", 11.1, 0, None, "l.base > 0 && l.vertical > 0 && l.curve === 0"),
    ("drop-fan", "drop", 16.2, 0, "fan", "l.base <= 2 && l.sync === 16 && l.curve === 0"),
    ("drop-canopy", "drop", 21.2, 2, "canopy", "l.sync === 12 && l.washes === 4 && l.curve === 0"),
    ("drop-grid", "drop", 24.2, 2, "grid", "l.base === 0 && l.sync === 12 && l.curve === 0"),
    ("drop-tower-cross", "drop", 28.8, 0, "tower-cross", "l.curve === 0 && l.sync === 12"),
    ("legacy-arch-is-straight", "drop", 28.8, 0, "arch", "l.curve === 0 && l.sync > 0"),
    ("breakdown-phones", "breakdown", 10.8, 14, None, "l.vertical === 0 && l.curve === 0"),
    ("blackout", "silence", 10.8, 0, None, "l.base === 0 && l.sync === 0 && l.vertical === 0 && l.curve === 0"),
)

with sync_playwright() as p:
    flags = ["--disable-dev-shm-usage"]
    if args.software:
        flags.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
    browser = p.chromium.launch(executable_path=args.executable, args=flags)
    for name, state, beat, cam, motif, assertion in cases:
        page = browser.new_page(viewport={"width": 1280, "height": 720}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda m: errors.append(m.text) if m.type == "error" and any(
            key in m.text.lower() for key in ("panicked", "shader", "render pipeline", "devicelost")
        ) else None)
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        page.add_init_script("localStorage.setItem('festivalHudHidden','1')")
        fixture = f"1,cam={cam},state={state},beat={beat},lights=1"
        if motif:
            fixture += f",laser={motif}"
        qs = urlencode({"qa": fixture, "backend": args.backend})
        page.goto(args.url + ("&" if "?" in args.url else "?") + qs, wait_until="domcontentloaded")
        page.wait_for_selector("#loading", state="detached", timeout=150_000)
        page.wait_for_function(
            f"() => {{ const l = window.__festivalLighting; return !!l && ({assertion}); }}",
            timeout=45_000,
        )
        assert not errors, (name, errors)
        assert page.evaluate("window.__festivalBackend") == args.backend
        assert not page.locator("#look-switch").count()
        summary = page.evaluate("window.__festivalLighting")
        assert summary["base"] <= 30 and summary["sync"] <= 16 and summary["washes"] <= 10, summary
        if args.shots:
            page.screenshot(path=args.shots / f"{name}.jpg", type="jpeg", quality=92, timeout=120_000)
        print(name, summary, flush=True)
        page.close()
    browser.close()
