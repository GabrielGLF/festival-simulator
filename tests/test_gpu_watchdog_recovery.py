"""Browser regression for forced WebGPU watchdog recovery, mocked renderer."""
import argparse
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from functools import partial
from threading import Thread
from playwright.sync_api import sync_playwright

p=argparse.ArgumentParser()
p.add_argument("--executable",required=True)
a=p.parse_args()
repo=Path(__file__).resolve().parents[1]
with ThreadingHTTPServer(("127.0.0.1",0),partial(SimpleHTTPRequestHandler,directory=repo)) as server:
    Thread(target=server.serve_forever,daemon=True).start()
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=a.executable,args=["--no-sandbox"])
        page=browser.new_page()
        errors=[]
        page.on("pageerror",lambda e:errors.append(str(e)))
        page.clock.install()
        page.route("http://127.0.0.1:5001/**",lambda r:r.abort())
        page.route("**/show3d_webgpu.js",lambda r:r.fulfill(content_type="text/javascript",body="""
          export default async function(){
            window.__qaPulse=()=>window.__festivalHud(JSON.stringify({playing:true,bpm:128,state:'GROOVE',energy:50,source:'demo'}));
            window.__qaPulse();
          }
        """))
        page.goto(f"http://127.0.0.1:{server.server_port}/?backend=webgpu&qa=watchdog-test")
        page.wait_for_function("typeof window.__qaPulse==='function'")
        link=page.locator("#festival-gpu-stall")
        assert link.count()==0
        page.clock.run_for(13000)
        assert link.count()==1,link.count()
        assert "backend=webgl2" in link.get_attribute("href")
        assert "qa=watchdog-test" in link.get_attribute("href")
        page.clock.run_for(5000)
        assert link.count()==1
        page.evaluate("window.__qaPulse()")
        assert link.count()==0,"Recovered renderer retained stale warning"
        page.clock.run_for(13000)
        assert link.count()==1,"Watchdog must rearm after recovery"
        page.evaluate("window.__qaPulse()")
        assert link.count()==0
        page.evaluate("""window.__qaHidden=true; Object.defineProperty(document,'hidden',{configurable:true,get:()=>window.__qaHidden});document.dispatchEvent(new Event('visibilitychange'));""")
        page.clock.run_for(30000)
        assert link.count()==0,"Hidden tab must not create false warning"
        page.evaluate("window.__qaHidden=false;document.dispatchEvent(new Event('visibilitychange'))")
        page.clock.run_for(1000)
        assert link.count()==0,"Resume should reset deadline"
        page.clock.run_for(13000)
        assert link.count()==1,"Persistent stall after resume must be reported"
        page.evaluate("window.__qaPulse()")
        assert link.count()==0
        assert page.evaluate("window.__festivalBackend")=="webgpu"
        assert not errors,errors
        browser.close()
    server.shutdown()
print("PASS: forced watchdog persists for real stall, clears on HUD recovery, re-arms, ignores hidden tab.")
