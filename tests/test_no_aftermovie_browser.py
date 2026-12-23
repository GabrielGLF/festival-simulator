"""Real Chromium page and TikTok UI, mocked renderer only; no capture permission."""
import argparse
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from functools import partial
from threading import Thread
from playwright.sync_api import sync_playwright

p = argparse.ArgumentParser()
p.add_argument('--executable', required=True)
args = p.parse_args()
repo = Path(__file__).resolve().parents[1]
with ThreadingHTTPServer(('127.0.0.1',0), partial(SimpleHTTPRequestHandler, directory=repo)) as server:
    Thread(target=server.serve_forever,daemon=True).start()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.executable,args=['--no-sandbox'])
        page = browser.new_page()
        requests, errors = [], []
        page.on('request', lambda r: requests.append(r.url))
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.add_init_script("""
          window.__captureCalls=0;
          for (const method of ['getDisplayMedia','getUserMedia','setCaptureHandleConfig']) {
            if(navigator.mediaDevices) navigator.mediaDevices[method]=()=>{window.__captureCalls++; throw Error('Unexpected capture');}
          }
        """)
        page.route('**/show3d.js',lambda r:r.fulfill(content_type='text/javascript',body="""
          export default async function() {
            window.__festivalHud(JSON.stringify({playing:true,bpm:128,state:'GROOVE',energy:50,source:'demo'}));
          }
        """))
        page.route('http://127.0.0.1:5001/**',lambda r:r.abort())
        page.goto(f'http://127.0.0.1:{server.server_port}/?backend=webgl2')
        page.wait_for_function("window.__festivalLastHud?.state==='GROOVE'")
        page.wait_for_selector('#tt-toggle')
        page.keyboard.press('Alt+Shift+KeyM')
        page.wait_for_timeout(250)
        assert not page.locator('#aftermovie,#am-toggle,#am-panel').count()
        assert not page.evaluate("document.body.classList.contains('am-capture')")
        assert page.evaluate('window.__captureCalls')==0
        assert not any('aftermovie' in url.lower() for url in requests), requests
        page.click('#tt-toggle')
        page.click('#tt-demo')
        page.wait_for_function("document.querySelector('#tt-count').textContent.startsWith('6 ')")
        assert not errors, errors
        browser.close()
    server.shutdown()
print('PASS: no Aftermovie UI, shortcut, capture or module request; renderer HUD and TikTok demo still work.')
