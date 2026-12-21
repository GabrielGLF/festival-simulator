"""End-to-end from synthetic TikFinity websocket through the real browser UI.

Use the matching tested WASM distribution as URL (the fixture never connects
to TikTok). --ui-only drives the Wasm contract explicitly for fast JS/DOM smoke.
Requires pip install playwright websockets, and installed Chromium.
"""
import argparse
import json
from pathlib import Path
import re
from threading import Thread
from urllib.parse import urlparse
from playwright.sync_api import sync_playwright
from websockets.sync.server import serve

p = argparse.ArgumentParser()
p.add_argument('url')
p.add_argument('--executable')
p.add_argument('--ui-only', action='store_true')
p.add_argument('--pages-origin', action='store_true',
               help='Route the real public HTTPS origin to local fixtures to verify loopback permission/client')
args = p.parse_args()
repo = Path(__file__).resolve().parents[1]
connects = []

def fixture(socket):
    connects.append(1)
    payloads = [
        {'event':'chat', 'data':{'uniqueId':'teste_viewer', 'userId':'11', 'msgId':'111', 'comment':'UNTRUSTED_COMMENT_NOT_IN_DOM', 'nickname':'UNTRUSTED_NICKNAME_NOT_IN_DOM'}},
        {'event':'gift', 'data':{'uniqueId':'teste_presente', 'userId':'22', 'msgId':'211', 'giftId':1, 'giftType':1, 'repeatCount':1, 'repeatEnd':False}},
        {'event':'gift', 'data':{'uniqueId':'teste_presente', 'userId':'22', 'msgId':'212', 'giftId':1, 'giftType':1, 'repeatCount':50, 'repeatEnd':True}},
        {'event':'gift', 'data':{'uniqueId':'teste_presente', 'userId':'22', 'msgId':'212', 'giftId':1, 'giftType':1, 'repeatCount':50, 'repeatEnd':True}},
    ]
    for payload in payloads:
        socket.send(json.dumps(payload))
    try:
        socket.recv(timeout=13)
    except Exception:
        pass

def contract(page):
    return page.evaluate("""() => {
      const raw = window.__festivalTikTokSceneNext();
      if (!raw) return [];
      const slots = JSON.parse(raw);
      window.__festivalTikTokSceneLabels(JSON.stringify(slots.map((v,i) =>
          ({slot:v.slot,x:.12+i*.15,y:.78,visible:true}))));
      return slots;
    }""")

with serve(fixture, '127.0.0.1', 21213) as server:
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=args.executable, args=['--no-sandbox','--enable-unsafe-swiftshader'])
        page = browser.new_page(viewport={'width':1280,'height':720})
        errors = []
        page.on('pageerror', lambda e: errors.append(str(e)))
        page.route('http://127.0.0.1:5001/**', lambda route: route.abort())
        if args.ui_only:
            source = (repo/'index.html').read_text()
            source = re.sub(r'<script type="module">[\s\S]*?</script>', '', source)
            entry = args.url
            if args.pages_origin:
                entry = 'https://gabrielglf.github.io/festival-simulator/'
                page.route(re.compile(r'^https://gabrielglf\.github\.io/festival-simulator/public/(tiktok_\w+\.mjs)$'),
                           lambda route: route.fulfill(path=str(repo/'public'/urlparse(route.request.url).path.rsplit('/',1)[1]), content_type='text/javascript'))
            page.route(entry, lambda route: route.fulfill(body=source,content_type='text/html'))
        else:
            entry = args.url
        # Simulate the owner granting the site permission. Do not disable
        # the Local Network Access protection or change a normal profile.
        cdp = browser.new_browser_cdp_session()
        context_id = cdp.send('Target.getBrowserContexts')['browserContextIds'][0]
        u = urlparse(entry)
        for permission in ('loopback-network', 'local-network-access', 'local-network'):
            try:
                cdp.send('Browser.setPermission', {
                    'origin': f'{u.scheme}://{u.netloc}',
                    'permission': {'name': permission},
                    'setting': 'granted', 'browserContextId': context_id})
            except Exception:
                pass
        page.goto(entry, wait_until='domcontentloaded')
        if not args.ui_only:
            page.wait_for_selector('#loading', state='detached', timeout=100_000)
        else:
            page.evaluate("document.querySelector('#loading').remove()")
        page.click('#tt-toggle')
        page.click('#tt-demo')
        page.wait_for_function("document.querySelector('#tt-count').textContent.startsWith('6 ')")
        if args.ui_only:
            slots = contract(page)
            assert len(slots)==6 and sum(x['kind']=='gift' for x in slots)==2
        else:
            page.wait_for_function("Array.from(document.querySelectorAll('.tt-tag')).some(e => !e.hidden && e.textContent.includes('@demo_'))", timeout=15000)
        assert not connects, 'demo must not open a socket'
        assert page.locator('.tt-tag:not([hidden])').count()>0
        page.click('#tt-toggle')
        page.click('#tt-connect')
        page.wait_for_function("document.querySelector('#tt-status').textContent.includes('Recebendo')", timeout=12000)
        if args.ui_only:
            slots = contract(page)
            assert len(slots)==2 and sum(x['kind']=='gift' for x in slots)==1
            assert [v['strength'] for v in slots if v['kind']=='gift']==[3]
        else:
            page.wait_for_function("Array.from(document.querySelectorAll('.tt-tag')).some(e => !e.hidden && e.textContent.includes('@teste_'))", timeout=15000)
        assert len(connects)==1
        assert page.locator('#tt-count').inner_text().startswith('2 ')
        assert not page.get_by_text('UNTRUSTED_COMMENT_NOT_IN_DOM').count()
        assert not page.get_by_text('UNTRUSTED_NICKNAME_NOT_IN_DOM').count()
        page.uncheck('#tt-names')
        assert not page.locator('.tt-tag:not([hidden])').count()
        page.click('#tt-connect')
        assert page.locator('#tt-status').inner_text().startswith('Desconectado')
        assert not errors, errors
        print('PASS', 'UI/contract' if args.ui_only else 'actual Wasm scene',
              'public HTTPS loopback' if args.pages_origin else 'local loopback',
              'demo, chat, gift streak, duplicate, no raw comment, hiding, disconnect')
        browser.close()
    server.shutdown()
    thread.join(timeout=2)
