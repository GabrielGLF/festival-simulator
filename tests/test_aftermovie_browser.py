"""Exercise the real page UI with synthetic display and loopback sources.
Run with Python Playwright installed and --executable pointing at an isolated
Chrome/Edge; inspect --output files with ffprobe. Does not drive the OS picker.
"""
from pathlib import Path
import argparse
from threading import Thread
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from functools import partial
from playwright.sync_api import sync_playwright
import re

p = argparse.ArgumentParser()
p.add_argument('--executable', required=True)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--late-drop', action='store_true', help='Confirm a real drop inside the cooldown after an expired false buildup.')
p.add_argument('--stall-hud', action='store_true', help='Discard a frozen clip and avoid replaying the stale drop on recovery.')
args = p.parse_args()
repo=Path(__file__).resolve().parents[1]
browser_dir=args.output
browser_dir.mkdir(parents=True, exist_ok=True)
source=re.sub(r'<script type="module">[\s\S]*?</script>','',(repo/'index.html').read_text())
server=ThreadingHTTPServer(('127.0.0.1',0),partial(SimpleHTTPRequestHandler,directory=repo))
Thread(target=server.serve_forever,daemon=True).start()
entry=f'http://localhost:{server.server_port}/'
with sync_playwright() as playwright:
    browser=playwright.chromium.launch(executable_path=args.executable, args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    page=browser.new_page(viewport={'width':1280,'height':720},accept_downloads=True)
    errs=[]
    page.on('pageerror',lambda error: errs.append(str(error)))
    page.route(entry,lambda route: route.fulfill(body=source,content_type='text/html'))
    page.route('http://127.0.0.1:5001/**',lambda route: route.abort())
    page.add_init_script('''
    window.__synthDisplay = 0;
    let allowed, last;
    window.__starts = 0;
    const start = MediaRecorder.prototype.start;
    MediaRecorder.prototype.start = function (...args) { window.__starts++; return start.apply(this, args); };
    navigator.mediaDevices.setCaptureHandleConfig = cfg => { allowed = cfg.handle; };
    navigator.mediaDevices.getDisplayMedia = async () => {
      const canvas = document.querySelector('#bevy');
      const stream = canvas.captureStream(30);
      last = stream.getVideoTracks()[0];
      last.getCaptureHandle=() => ({handle:window.__synthDisplay ? allowed : 'wrong'});
      window.__track = last;
      return stream;
    };
    navigator.mediaDevices.getUserMedia = async () => {
      const audio = new AudioContext(), output = audio.createMediaStreamDestination();
      const osc = audio.createOscillator(), gain = audio.createGain();
      osc.frequency.value = 440; gain.gain.value = .15;
      osc.connect(gain).connect(output);
      await audio.resume(); osc.start();
      window.__audioFixture = audio;
      return output.stream;
    };
    ''')
    page.set_default_timeout(12000)
    page.goto(entry)
    # Real browser module: four confirmed clips, including a visually
    # distinct fourth. The export tests below still exercise MediaRecorder.
    ranking = page.evaluate('''async () => {
      const {keepMoment} = await import('/public/aftermovie_moments.mjs');
      const m = (started,peak,shots) => ({started,kind:'pico',startEnergy:45,peak,shots:new Set(shots),drop:true});
      return [
        m(0,99,['frontal aberto','frontal monumental']),
        m(16000,96,['frontal aberto','frontal monumental']),
        m(32000,95,['frontal aberto','frontal monumental']),
        m(110000,88,['close da cabine','pista de celulares'])
      ].reduce(keepMoment,[]).map(c=>c.started);
    }''')
    assert ranking == [0,32000,110000], ranking
    page.evaluate('''() => {
      const canvas = document.querySelector('#bevy');
      document.querySelector("#loading")?.remove();
      canvas.width=1280; canvas.height=720;
      const c=canvas.getContext('2d');
      const frame=t=>{
        c.fillStyle='rgb(35,4,67)';c.fillRect(0,0,1280,720);
        c.fillStyle='rgb(5,205,255)';c.fillRect((t/4)%980,240,300,240);
        c.fillStyle='#fff';c.font='28px system-ui';c.fillText('FESTIVAL | CAPTURE QA',80,80);
        requestAnimationFrame(frame);
      }; requestAnimationFrame(frame);
      let currentHud = null;
      window.feed = (state,drop,countdown,energy,extra,drops=drop?1:0) => {
        currentHud = {bpm:128,state,drop,drops,countdown,energy,extra,playing:true,source:'demo',offset:0};
        window.__festivalHud(JSON.stringify(currentHud));
      };
      window.__freezeHud = false;
      setInterval(() => { if (currentHud && !window.__freezeHud) window.__festivalHud(JSON.stringify(currentHud)); }, 50);
      feed('BREAKDOWN',false,null,25,'câmera diretor: cabine');
    }''')
    page.click('#am-toggle')
    page.click('#am-start')
    page.wait_for_function("document.querySelector('#am-status').textContent.startsWith('Selecione esta aba')")
    assert page.evaluate('__track.readyState') == 'ended'
    page.evaluate("""() => {
      window.__synthDisplay = 1;
      const option = new Option('Fixture 440 Hz', 'fixture');
      document.querySelector('#am-sound-device').add(option);
      document.querySelector('#am-sound-device').value='fixture';
    }""")
    page.check('#am-with-audio')
    page.click('#am-start')
    page.wait_for_function("document.body.classList.contains('am-capture')")
    page.evaluate("feed('BUILDUP',false,6,48,'câmera diretor: cabine')")
    if args.stall_hud:
        page.wait_for_timeout(2500)
        page.evaluate("window.__freezeHud=true")
        page.wait_for_timeout(2100)
        # A confirmed drop while our HUD was frozen is only a baseline on recovery.
        page.evaluate("window.__freezeHud=false; feed('DROP',true,null,95,'câmera diretor: frontal aberto',1)")
        page.wait_for_timeout(2400)
        assert page.evaluate("__starts") == 1
        page.evaluate("feed('DROP',true,null,95,'câmera diretor: frontal aberto',2)")
    elif args.late_drop:
        # False forecast, no new cue while the clip finishes (~10.3 s at
        # 128 BPM). A real confirmation at 11 s is inside the old 15.5 s
        # lockout, and must still produce a second distinct recording.
        page.wait_for_timeout(600)
        page.evaluate("feed('BREAKDOWN',false,null,25,'câmera diretor: cabine')")
        page.wait_for_timeout(10700)
    else:
        page.wait_for_timeout(700)
    if not args.stall_hud:
        page.evaluate("feed('DROP',true,null,95,'câmera diretor: frontal aberto')")
    page.wait_for_timeout(2600)
    page.keyboard.press('Alt+Shift+KeyM')
    page.wait_for_function("document.querySelector('#am-downloads a') !== null")
    assert page.evaluate('__track.readyState') == 'ended'
    if args.stall_hud:
        assert page.evaluate("__starts") == 2
    links=page.locator('#am-downloads a')
    assert links.count() == (2 if args.late_drop else 1), links.all_inner_texts()
    assert 'drop' in links.first.inner_text(), links.all_inner_texts()
    with page.expect_download() as item:
        links.first.click()
    item.value.save_as(browser_dir/item.value.suggested_filename)
    page.click('#am-export')
    page.wait_for_function("Array.from(document.querySelectorAll('#am-downloads a')).some(a=>a.textContent==='Baixar aftermovie')", timeout=30000 if args.late_drop else 15000)
    with page.expect_download() as item:
        page.get_by_role('link',name='Baixar aftermovie').click()
    item.value.save_as(browser_dir/item.value.suggested_filename)
    assert not errs, errs
    print(page.locator('#am-status').inner_text(),item.value.suggested_filename,flush=True)
    browser.close()
server.shutdown()
