"""Check virtual FPV composition, cue continuity and native-frame timing."""
import argparse
from pathlib import Path
from urllib.parse import urlencode

from playwright.sync_api import sync_playwright

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("url")
p.add_argument("--backend", choices=("webgpu", "webgl2"))
p.add_argument("--shots", type=Path)
p.add_argument("--executable")
args = p.parse_args()
if args.shots:
    args.shots.mkdir(parents=True, exist_ok=True)

with sync_playwright() as playwright:
    b = playwright.chromium.launch(executable_path=args.executable, args=["--disable-dev-shm-usage"])

    def open_view(qa=None):
        page = b.new_page(viewport={"width": 1920, "height": 1080}, device_scale_factor=1)
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        query = {}
        if args.backend:
            query["backend"] = args.backend
        if qa is not None:
            query["qa"] = qa
        page.goto(args.url + ("&" if "?" in args.url else "?") + urlencode(query),
                  wait_until="domcontentloaded", timeout=90_000)
        page.wait_for_selector("#loading", state="detached", timeout=90_000)
        assert page.evaluate("bevy.width === 1920 && bevy.height === 1080")
        return page, errors

    if args.shots:
        for label, phase in [("rear", 0), ("crowd", 0.25), ("stage", 0.38),
                             ("rise", 0.62), ("wide", 1)]:
            page, errors = open_view(f"1,cam=18,fpv={phase},state=buildup")
            page.wait_for_function("window.__festivalLastHud?.extra?.includes('voo FPV')", timeout=15_000)
            page.screenshot(path=args.shots / f"fpv-{label}.jpg", type="jpeg", quality=92)
            assert not errors, errors
            page.close()

    # No QA override: music reaches the director as real Bridge-shaped JSON,
    # and the build holds the flight through the transition into the drop.
    page, errors = open_view()
    # Pin safely before starting the timed replay. Restarting a running
    # fixture at a lower beat can leave the player's local clock ahead.
    page.evaluate("""() => {
        window.__festivalMusicJson = JSON.stringify({
            protocol_version: 2, source: 'VirtualDJ', signal_quality: 'LIVE',
            timestamp: Date.now() / 1000, bpm: 120, playing: false,
            beat_number: 60, beat_phase: 0.5, musical_state: 'IDLE',
            drop_detected: false, festival_energy: 0
        });
        window.__festivalMusicSeq++;
    }""")
    page.wait_for_function("window.__festivalLastHud?.playing === false", timeout=15_000)
    page.evaluate("""() => {
        const t0 = performance.now();
        const update = () => {
          const beat = 61 + (performance.now() - t0) * 0.002;
          const drop = beat >= 80;
          window.__festivalMusicJson = JSON.stringify({
            protocol_version: 2, source: 'VirtualDJ', signal_quality: 'LIVE',
            timestamp: Date.now() / 1000, bpm: 120, playing: true,
            beat_number: Math.floor(beat), beat_phase: beat % 1,
            musical_state: drop ? 'DROP' : 'BUILDUP', drop_detected: drop,
            drop_armed: !drop, beats_to_drop: drop ? null : 80 - beat,
            festival_energy: drop ? 88 : 66, overall_energy: drop ? .74 : .53,
            low_energy: drop ? .76 : .50, mid_energy: .45, high_energy: .53
          });
          window.__festivalMusicSeq++;
        };
        update();
        setInterval(update, 34);
    }""")
    page.wait_for_function("window.__festivalLastHud?.extra?.includes('voo FPV')", timeout=15_000)
    result = page.evaluate("""() => new Promise(resolve => {
        const start = performance.now(), samples = [], states = new Set();
        let prev = null, replacedEarly = false, firstReturn = null;
        function frame(t) {
          const h = window.__festivalLastHud;
          const elapsed = t - start;
          const tracking = h?.extra?.includes('voo FPV');
          if (tracking) {
            states.add(h.state);
            if (prev !== null) samples.push(t - prev);
            prev = t;
          } else if (elapsed < 18_000) {
            replacedEarly = true;
          } else {
            firstReturn ??= elapsed;
          }
          if (firstReturn !== null || elapsed >= 32_000) resolve({
            replacedEarly, firstReturn, states: [...states],
            fps: samples.length * 1000 / samples.reduce((sum, dt) => sum + dt, 0),
            p95: [...samples].sort((a,b) => a-b)[Math.floor(samples.length*.95)],
            samples: samples.length, adapter: h.adapter
          });
          else requestAnimationFrame(frame);
        }
        requestAnimationFrame(frame);
    })""")
    assert not errors, errors
    assert not result["replacedEarly"], result
    assert "BUILDUP" in result["states"] and "DROP" in result["states"], result
    assert result["firstReturn"] is not None, result
    print(result, flush=True)
    b.close()
