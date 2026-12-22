"""Actual Chromium fetch regression: stalled body, fresh fallback, SSE takes over.
The localhost test server is synthetic; no VirtualDJ, GPU, or user PC.
"""
import argparse
from http.server import BaseHTTPRequestHandler, SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
from threading import Event, Lock, Thread
from playwright.sync_api import sync_playwright

p=argparse.ArgumentParser()
p.add_argument("--executable",required=True)
args=p.parse_args()
root=Path(__file__).resolve().parents[1]
page_html=re.sub(r'<script type="module">[\s\S]*?</script>', '', (root/"index.html").read_text())
stop=Event()
send_sse=Event()
lock=Lock()
requests=0
request_seen=[Event() for _ in range(3)]

class FestivalPage(SimpleHTTPRequestHandler):
    def __init__(self,*a,**kw): super().__init__(*a,directory=root,**kw)
    def do_GET(self):
        if self.path=="/":
            body=page_html.encode(); self.send_response(200)
            self.send_header("Content-Type","text/html; charset=utf-8")
            self.send_header("Content-Length",str(len(body)));self.end_headers();self.wfile.write(body)
        else: super().do_GET()

class Bridge(BaseHTTPRequestHandler):
    protocol_version="HTTP/1.1"
    def do_GET(self):
        global requests
        if self.path=="/events":
            self.send_response(200);self.send_header("Content-Type","text/event-stream")
            self.send_header("Access-Control-Allow-Origin","*");self.send_header("Cache-Control","no-cache");self.end_headers()
            try:
                self.wfile.write(b": open\n\n");self.wfile.flush()
                if send_sse.wait(10) and not stop.is_set():
                    self.wfile.write(b'data: {"beat_number":3}\n\n');self.wfile.flush()
                stop.wait(10)
            except (BrokenPipeError,ConnectionResetError): pass
            self.close_connection=True
            return
        if self.path!="/music":self.send_error(404);return
        with lock:
            requests+=1
            this=requests
            if this<=3: request_seen[this-1].set()
        body=(b'{"beat_number":2}' if this==2 else b'{"beat_number":999}')
        self.send_response(200);self.send_header("Content-Type","application/json")
        self.send_header("Access-Control-Allow-Origin","*")
        self.send_header("Cache-Control","no-store");self.send_header("Content-Length",str(len(body)));self.end_headers()
        try:
            if this!=2:
                self.wfile.write(body[:2]);self.wfile.flush()
                # Keep response body incomplete even when the client times out.
                stop.wait(10)
            self.wfile.write(body if this==2 else body[2:]);self.wfile.flush()
        except (BrokenPipeError,ConnectionResetError):pass
        self.close_connection=True

with ThreadingHTTPServer(("127.0.0.1",5001),Bridge) as bridge, ThreadingHTTPServer(("127.0.0.1",0),FestivalPage) as site:
    for server in (bridge,site):Thread(target=server.serve_forever,daemon=True).start()
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(executable_path=args.executable,args=["--no-sandbox"])
            tab=browser.new_page()
            errors=[]
            tab.on("pageerror",lambda e:errors.append(str(e)))
            tab.goto(f"http://127.0.0.1:{site.server_port}/")
            # Same JS imports called by Rust when SSE is stale; call twice,
            # confirm the first incomplete HTTP body remains the only request.
            tab.evaluate("window.__festivalPollMusic();window.__festivalPollMusic()")
            assert request_seen[0].wait(2)
            tab.wait_for_timeout(200)
            assert requests==1,requests
            assert tab.evaluate("window.__takeFestivalPollJson()") is None
            tab.wait_for_timeout(650)
            # Deadline passed, next request gets a complete fresh result.
            tab.evaluate("window.__festivalPollMusic()")
            result=tab.wait_for_function("window.__takeFestivalPollJson()",timeout=2000).json_value()
            assert result=='{"beat_number":2}',result
            assert tab.evaluate("window.__readFestivalSeq()")==0
            assert requests==2,requests
            tab.evaluate("window.__festivalPollMusic()")
            assert request_seen[2].wait(2);assert requests==3,requests
            send_sse.set()
            tab.wait_for_function("window.__readFestivalSeq()===1",timeout=2000)
            assert tab.evaluate("window.__readFestivalJson()")=='{"beat_number":3}'
            assert tab.evaluate("window.__takeFestivalPollJson()") is None
            assert not errors,errors
            print("PASS: Chromium recovered stalled HTTP response; fallback did not advance SSE; fresh SSE won.")
            browser.close()
    finally:
        stop.set();send_sse.set()
        site.shutdown();bridge.shutdown()
