"""Smoke-test rendered lighting using the game's production music protocol."""
import argparse
from pathlib import Path
from playwright.sync_api import sync_playwright

cli = argparse.ArgumentParser(description=__doc__)
cli.add_argument("url")
cli.add_argument("--executable")
cli.add_argument("--shots", type=Path)
args = cli.parse_args()

frame = """args => {
    if (window.mockMusic) clearInterval(window.mockMusic);
    const [state, playing, silence, beat] = args;
    const update = () => {
        window.__festivalMusicJson = JSON.stringify({
            protocol_version: 2, source: 'VirtualDJ', signal_quality: 'LIVE',
            playing, silence, silence_stage: silence ? 2 : 0, musical_state: state,
            bpm: 120, beat_phase: 0.022, beat_number: beat, festival_energy: 85,
            low_energy: silence ? 0 : 0.75, mid_energy: 0.44, high_energy: 0.6,
            overall_energy: 0.72, drop_detected: state === 'DROP',
        });
        window.__festivalMusicSeq++;
    };
    update();
    window.mockMusic = setInterval(update, 35);
}"""

with sync_playwright() as p:
    browser = p.chromium.launch(executable_path=args.executable,
        args=["--enable-unsafe-swiftshader", "--use-angle=swiftshader", "--disable-dev-shm-usage"])
    for isolated in (False, True):
        page = browser.new_page(viewport={"width": 896, "height": 504})
        problems = []
        page.on("pageerror", lambda e: problems.append(str(e)))

        def console(msg):
            content = msg.text.lower()
            if ("%cerror" in content or msg.type == "error") and any(
                t in content for t in ("shader", "panicked", "devicelost", "render pipeline")
            ):
                problems.append(msg.text)
        page.on("console", console)
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        page.goto(args.url + "?backend=webgl2&perfil=60&qa=1,cam=17,lights=1"
                  + ("&isolar=feixes" if isolated else ""), wait_until="domcontentloaded")
        page.wait_for_selector("#loading", state="detached", timeout=150_000)

        def set_state(state, condition, *, beat, playing=True, silence=False):
            page.evaluate(frame, [state, playing, silence, beat])
            page.wait_for_function("""([state, condition, playing, silence]) => {
                const h = window.__festivalLastHud, l = window.__festivalLighting;
                return h?.state === state && h.playing === playing && h.silence === silence
                     && l && new Function('l', 'return '+condition)(l);
            }""", arg=[state, condition, playing, silence], timeout=50_000)
            print("isolate", isolated, state, page.evaluate("window.__festivalLighting"), flush=True)

        off = "l.sync === 0 && l.washes === 0"
        set_state("BREAKDOWN", off if isolated else "l.sync === 0 && l.washes === 2", beat=32)
        if args.shots and not isolated:
            args.shots.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=args.shots/"breakdown.png", timeout=120_000)
        set_state("DROP", off if isolated else "l.base > 0 && l.sync >= 6 && l.washes >= 4", beat=64)
        if args.shots:
            args.shots.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=args.shots/("isolado.png" if isolated else "drop.png"), timeout=120_000)
        set_state("DROP", off, beat=64, silence=True)
        set_state("IDLE", off, beat=72, playing=False)
        assert not problems, problems
        page.close()
    # Production opens the original show without a scene switch.
    page = browser.new_page(viewport={"width": 896, "height": 504})
    problems = []
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.on("console", console)
    page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
    page.goto(args.url + "?backend=webgl2&perfil=60", wait_until="domcontentloaded")
    page.wait_for_selector("#loading", state="detached", timeout=150_000)
    page.evaluate(frame, ["DROP", True, False, 64])
    page.wait_for_function("window.__festivalLastHud?.state === 'DROP'", timeout=30_000)
    assert page.locator("#look-switch").count() == 0
    assert page.evaluate("window.__festivalQa") == ""
    assert page.evaluate("[bevy.width, bevy.height]") == [896, 504]
    if args.shots:
        page.screenshot(path=args.shots/"original-drop.png", timeout=120_000)
    assert not problems, problems
    print("Show original: drop, WebGL2, 896 × 504", flush=True)
    browser.close()
