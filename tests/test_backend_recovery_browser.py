"""Actual Chromium navigation and storage regression using mock WASM entrypoints.
Tests recovery logic only; GPU/VirtualDJ are not used.
"""
import argparse
import re
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from threading import Thread
from playwright.sync_api import sync_playwright

p=argparse.ArgumentParser()
p.add_argument("--executable",required=True)
args=p.parse_args()
root=Path(__file__).resolve().parents[1]
source=(root/"index.html").read_text()
# Keep the real bootstrap and HUD. In the fixture, production revision URLs
# use a different directory per build, just like GitHub Pages.
source=re.sub(r'<script type="module" src="[^"]+"></script>',"",source)
class Site(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path.split("?")[0] in ("/r1/","/r2/"):
            body=source.encode()
            self.send_response(200)
            self.send_header("Content-Type","text/html; charset=utf-8")
            self.send_header("Content-Length",str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else: self.send_error(404)

mock_gpu="""Object.defineProperty(navigator,'gpu',{configurable:true,value:{
  requestAdapter:async()=>({info:{isFallbackAdapter:false}})
}});"""
mock_storage="""const s=Storage.prototype;
for(const name of ['getItem','setItem','removeItem']){
 const original=s[name];s[name]=function(key,...args){
 if(key==='festivalWebgpuFailed')throw new Error('storage denied');
 return original.call(this,key,...args);
 }
}"""
good="""export default async function(){
 window.__mockLoaded=window.__festivalBackend;
 window.__festivalHud(JSON.stringify({playing:true,bpm:128,state:'GROOVE',energy:50,source:'demo'}));
}"""
bad="export default async function(){throw new Error('synthetic device fault');}"
with ThreadingHTTPServer(("127.0.0.1",0),Site) as site:
    Thread(target=site.serve_forever,daemon=True).start()
    base=f"http://127.0.0.1:{site.server_port}"
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=args.executable,args=["--no-sandbox"])
        def setup(deny=False):
            page=browser.new_page()
            page.add_init_script(mock_gpu+(mock_storage if deny else ""))
            state={"fail":True,"gpu":0,"gl":0,"stall_head":False}
            def assets(route):
                req=route.request
                if req.method=="HEAD":
                    if state["stall_head"]: return  # deliberately leave the request outstanding
                    route.fulfill(status=200,content_type="text/javascript",body="")
                elif "show3d_webgpu.js" in req.url:
                    state["gpu"]+=1
                    route.fulfill(content_type="text/javascript",body=bad if state["fail"] else good)
                else:
                    state["gl"]+=1
                    route.fulfill(content_type="text/javascript",body=good)
            page.route("**/show3d*.js",assets)
            page.route("http://127.0.0.1:5001/**",lambda r:r.abort())
            return page,state
        a,s=setup()
        a.goto(base+"/r1/?qa=1#stage",wait_until="commit")
        a.wait_for_function("window.__mockLoaded==='webgl2'")
        assert s["gpu"]==1 and s["gl"]==1,s
        assert a.evaluate("JSON.parse(sessionStorage.getItem('festivalWebgpuFailed')).revision")=="/r1/show3d_webgpu.js"
        s["fail"]=False
        a.reload(wait_until="commit")
        a.wait_for_function("window.__mockLoaded==='webgl2'")
        assert s["gpu"]==1 and s["gl"]==2,s
        # TTL expiry is checked only on navigation; it does not close or
        # restart a set already running in the fallback.
        a.evaluate("""let f=JSON.parse(sessionStorage.getItem('festivalWebgpuFailed'));f.at=Date.now()-120001;sessionStorage.setItem('festivalWebgpuFailed',JSON.stringify(f))""")
        a.wait_for_timeout(250)
        assert a.evaluate("window.__mockLoaded")=="webgl2"
        a.reload(wait_until="commit")
        a.wait_for_function("window.__mockLoaded==='webgpu'")
        assert s["gpu"]==2,s
        a.evaluate("""sessionStorage.setItem('festivalWebgpuFailed',JSON.stringify({revision:'/r1/show3d_webgpu.js',at:Date.now()}))""")
        a.goto(base+"/r2/",wait_until="commit")
        a.wait_for_function("window.__mockLoaded==='webgpu'")
        assert s["gpu"]==3,s
        a.close()

        b,t=setup(deny=True)
        b.goto(base+"/r1/?qa=1#stage",wait_until="commit")
        b.wait_for_function("window.__mockLoaded==='webgl2'")
        assert t["gpu"]==1 and t["gl"]==1,t
        assert b.url==base+"/r1/?qa=1#stage",b.url
        t["fail"]=False
        b.reload(wait_until="commit")
        b.wait_for_function("window.__mockLoaded==='webgpu'")
        assert t["gpu"]==2 and t["gl"]==1,t
        b.close()

        c,u=setup()
        c.goto(base+"/r1/?backend=webgpu",wait_until="commit")
        c.wait_for_function("document.querySelector('#loading p')?.textContent.includes('synthetic device fault')")
        assert u["gpu"]==1 and u["gl"]==0,u
        c.close()
        d,v=setup()
        v["stall_head"]=True
        d.goto(base+"/r1/",wait_until="commit")
        d.wait_for_function("window.__mockLoaded==='webgl2'",timeout=8000)
        assert v["gpu"]==0 and v["gl"]==1,v
        assert d.evaluate("sessionStorage.getItem('festivalWebgpuFailed')") is None
        d.close()
        browser.close()
    site.shutdown()
print("PASS: failed async init, one fallback, TTL retry, revision retry, denied storage, forced WebGPU and stalled HEAD.")
