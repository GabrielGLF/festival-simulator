"""Browser smoke test against served WebGL2 WASM, not a GPU benchmark."""
import argparse
from playwright.sync_api import sync_playwright

cli = argparse.ArgumentParser(description=__doc__)
cli.add_argument("url")
cli.add_argument("--executable")
cli.add_argument("--software", action="store_true")
args = cli.parse_args()

cases = [
    ("", (640, 360), "msaa"),
    ("perfil=fiel&escala=0.75&aa=fxaa", (640, 360), "msaa"),
    ("perfil=60&look=eclipse&qa=eclipse", (640, 360), "msaa"),
    ("look=original", (640, 360), "msaa"),
]
with sync_playwright() as p:
    flags = ["--disable-dev-shm-usage"]
    if args.software:
        flags.extend(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
    browser = p.chromium.launch(executable_path=args.executable, args=flags)
    for query, (w, h), aa in cases:
        page = browser.new_page(viewport={"width": 640, "height": 360}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))

        def collect(msg):
            text = msg.text.lower()
            if ("%cerror" in text or msg.type == "error") and any(
                s in text for s in ("shader", "render pipeline", "panicked", "devicelost")
            ):
                errors.append(msg.text)

        page.on("console", collect)
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        page.goto(args.url + "?backend=webgl2&" + query,
                  wait_until="domcontentloaded", timeout=120_000)
        page.wait_for_function(
            "([w,h]) => bevy.width === w && bevy.height === h && !!window.__festivalLastHud",
            arg=[w, h], timeout=160_000,
        )
        assert page.locator("#look-switch").count() == 0
        assert page.evaluate("window.__festivalQa") == ""
        page.keyboard.press("d")
        # A frame sent from Bevy proves the UI isn't just running an idle
        # browser rAF while the renderer is stopped.
        page.wait_for_function("window.__festivalLastHud.diag_on", timeout=60_000)
        browser_state = page.evaluate("""() => ({
          canvas: [bevy.width, bevy.height],
          visible: [bevy.getBoundingClientRect().width, bevy.getBoundingClientRect().height],
          flags: window.__festivalRenderFlags(),
          aa: window.__festivalProfile.aa, backend: window.__festivalBackend,
          inGameFrameMs: window.__festivalLastHud.frame_ms,
          adapter: window.__festivalLastHud.adapter
        })""")
        assert browser_state["backend"] == "webgl2", browser_state
        assert browser_state["aa"] == aa, browser_state
        assert "fxaa" not in browser_state["flags"], browser_state
        assert (aa == "fxaa") == ("fxaa" in browser_state["flags"]), browser_state
        assert browser_state["inGameFrameMs"] > 0, browser_state
        assert all(abs(x-y) < 1 for x,y in zip(browser_state["visible"], (640,360))), browser_state
        assert not errors, errors
        print(query, browser_state, flush=True)
        page.close()
    browser.close()
