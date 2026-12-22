#!/usr/bin/env python3
"""Drive the actual WebGPU entry point with Bridge 0.16 packets from PCM."""
import argparse
import json
from pathlib import Path
from playwright.sync_api import sync_playwright
from test_micro_rhythm import bridge, np, performance


def phrase(band, rate=48000):
    signal = performance(rate, band)
    micro = bridge.MicroRhythm(np, rate, signal.shape[1])
    # Match the bridge: four 256-sample analyses per audio buffer, 30 Hz SSE.
    packet = []
    index = 0
    sample_end = 0.0
    events = []
    for tick in range(120):
        wire = tick / 30
        while index + 1024 <= len(signal) and index / rate + 1024 / rate <= wire:
            sample_end = (index + 1024) / rate
            events = micro.update(signal[index:index + 1024], sample_end)
            index += 1024
        packet.append({"bands": [0.46, 0.56, 0.22, 0.33, 0.42, 0.62, 0.76, 0.52],
                       "wave": [0.25] * 16, "transients": [0.0] * 8,
                       "level": 0.25, "silence": False,
                       "sample_age_ms": round((wire - sample_end) * 1000.0, 1),
                       "micro": events})
    return packet


DRIVER = """([phrases, useNew, duration]) => {
    if (window.microPush) clearInterval(window.microPush);
    const start = performance.now();
    const publish = () => {
        const elapsed = (performance.now() - start) / 1000;
        const section = Math.floor(elapsed / 4);
        const t = elapsed % 4;
        const frame = Math.min(119, Math.floor(t * 30));
        const snapshot = phrases[section % 2][frame];
        const audio_detail = {...snapshot, micro: useNew ? snapshot.micro.map(
            h => ({...h, seq: 100 * section + h.seq,
                   age_ms: h.age_ms + (t - frame / 30) * 1000})) : [],
        };
        const silence = elapsed >= duration;
        const beat = (128/60) * elapsed + 4;
        // Zero kick, explicit audible non-bass score. No synthetic beat-edge
        // or snare-edge shortcuts can produce micro rays in this run.
        const packet = {timestamp: Date.now()/1000, protocol_version: 3,
          signal_quality:'LIVE', source:'VirtualDJ', bridge_version:'0.16.0',
          playing: true, silence, silence_stage: silence ? 2 : 0,
          bpm:128, beat_phase: beat % 1, beat_number: Math.floor(beat),
          musical_state:'BUILDUP', festival_energy:68, overall_energy:0.40,
          low_energy:0.04, mid_energy:0.56, high_energy:0.60,
          instruments:{kick:0, bass:0, snare:0, hat:0, vocal:0},
          audio_detail: silence ? {...audio_detail, silence:true, micro:[]} : audio_detail,
        };
        window.__festivalMusicJson = JSON.stringify(packet);
        window.__festivalMusicSeq++;
    };
    window.microPush = setInterval(publish, 1000/30);
    publish();
    window.microSamples = [];
    function sample(now) {
        window.microSamples.push([now-start, window.__festivalLighting?.micro ?? 0]);
        if (now-start < (duration + 1) * 1000) requestAnimationFrame(sample);
        else window.microDone = true;
    }
    requestAnimationFrame(sample);
}"""


def run(args):
    with sync_playwright() as p:
        flags = ["--disable-dev-shm-usage"]
        if args.software:
            flags += ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
        browser = p.chromium.launch(executable_path=args.executable, args=flags)
        page = browser.new_page(viewport={"width": args.width, "height": int(args.width * 9 / 16)})
        issues = []
        page.on("pageerror", lambda error: issues.append(str(error)))
        page.on("console", lambda m: issues.append(m.text) if m.type == "error" and any(
            s in m.text.lower() for s in ("panicked", "shader", "devicelost", "render pipeline")) else None)
        page.route("http://127.0.0.1:5001/**", lambda route: route.abort())
        page.add_init_script("localStorage.setItem('festivalHudHidden','1')")
        page.goto(args.url + "?backend=webgpu&qa=1,lights=1,cam=5", wait_until="domcontentloaded")
        page.wait_for_selector("#loading", state="detached", timeout=150_000)
        assert page.evaluate("window.__festivalBackend") == "webgpu"
        if args.shots:
            args.shots.mkdir(parents=True, exist_ok=True)
            print("Ready for captures", flush=True)
        page.evaluate(DRIVER, [[phrase(1), phrase(2)], not args.control, args.duration])
        if args.shots and not args.control:
            page.wait_for_function("window.__festivalLighting?.micro > 0", timeout=20_000)
            page.screenshot(path=str(args.shots / "side-rhythm.jpg"), timeout=20_000, type="jpeg")
        page.wait_for_function("window.microDone", timeout=int((args.duration + 10) * 1000))
        samples = page.evaluate("window.microSamples")
        pairs = [b[0]-a[0] for a, b in zip(samples, samples[1:])
                 if a[0] >= 650 and b[0] < args.duration * 1000]
        active = sum(bool(n) for t, n in samples if t < args.duration * 1000)
        active_mid = sum(bool(n) for t, n in samples if 890 < t < 3600)
        active_high = sum(bool(n) for t, n in samples if 4890 < t < 7600)
        assert not issues, issues
        assert all(n == 0 for t, n in samples if t > (args.duration + .45) * 1000), samples[-10:]
        if args.control:
            assert active == 0, active
        else:
            assert active_mid > 2 and active_high > 2, (active_mid, active_high)
        print(json.dumps({"frames_active": active, "mid": active_mid, "high": active_high,
                          "max_rays": max(n for _, n in samples),
                          "fps": round(1000 * len(pairs) / sum(pairs), 2),
                          "p95_ms": sorted(pairs)[int(len(pairs)*.95)],
                          "intervals_over_50ms": sum(dt > 50.1 for dt in pairs),
                          "curve": page.evaluate("window.__festivalLighting.curve")}))
        browser.close()


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("url", nargs="?")
    cli.add_argument("--software", action="store_true")
    cli.add_argument("--control", action="store_true")
    cli.add_argument("--duration", type=int, default=16)
    cli.add_argument("--width", type=int, default=1920)
    cli.add_argument("--executable")
    cli.add_argument("--shots", type=Path)
    cli.add_argument("--export", type=Path, help="Export the PCM-derived SSE fixture for CDP on Windows")
    args = cli.parse_args()
    if args.export:
        args.export.write_text(json.dumps({"driver": DRIVER, "phrases": [phrase(1), phrase(2)]}, separators=(",", ":")))
    else:
        run(args)
