"""Real Chromium EventSource regression: an HTTP stream stalls, then recovers.

Uses only a synthetic localhost bridge in an isolated test process. Does not
start Bevy or connect to actual VirtualDJ. Run with --executable Chrome path.
"""
import argparse
from http.server import BaseHTTPRequestHandler, SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
from threading import Event, Lock, Thread
from playwright.sync_api import sync_playwright

p = argparse.ArgumentParser()
p.add_argument("--executable", required=True)
args = p.parse_args()
root = Path(__file__).resolve().parents[1]
page_html = re.sub(r'<script type="module">[\s\S]*?</script>', '', (root / "index.html").read_text())
class FestivalPage(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=root, **kwargs)

    def do_GET(self):
        if self.path == "/":
            body = page_html.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            super().do_GET()

stop = Event()
lock = Lock()
connections = 0

class StallBridge(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_GET(self):
        global connections
        if self.path != "/events":
            self.send_error(404)
            return
        with lock:
            connections += 1
            serial = connections
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Cache-Control", "no-cache")
        self.end_headers()
        def send(number):
            self.wfile.write(f'data: {{"beat_number":{number}}}\n\n'.encode())
            self.wfile.flush()
        try:
            if serial == 1:
                send(1)
                send(2)
                # No close and no heartbeat: HTTP remains open, no data.
                stop.wait(12)
            else:
                send(3)
                stop.wait(12)
        except (BrokenPipeError, ConnectionResetError):
            pass
        self.close_connection = True

# The actual entrypoint expects 5001, so fail rather than taking over a port
# which may already be used by a real Bridge.
with ThreadingHTTPServer(("127.0.0.1",5001), StallBridge) as bridge, \
     ThreadingHTTPServer(("127.0.0.1",0), FestivalPage) as site:
    for server in [bridge,site]:
        Thread(target=server.serve_forever,daemon=True).start()
    entry=f"http://127.0.0.1:{site.server_port}/"
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(executable_path=args.executable,args=["--no-sandbox"])
            tab=browser.new_page()
            errors=[]
            tab.on("pageerror",lambda error: errors.append(str(error)))
            tab.on("console", lambda msg: print("browser:", msg.type, msg.text, flush=True))
            tab.on("requestfailed", lambda request: print("failed request:", request.url, request.failure, flush=True))
            tab.on("request", lambda request: print("SSE request:", request.url, flush=True) if request.url.endswith("/events") else None)
            tab.goto(entry)
            try:
                tab.wait_for_function("window.__readFestivalSeq?.() === 2",timeout=5000)
            except Exception:
                print("initial state:", tab.evaluate("({seq: window.__readFestivalSeq?.(), hidden: document.hidden, json: window.__readFestivalJson?.()})"),
                      "connections:", connections, "page errors:", errors, flush=True)
                raise
            assert tab.evaluate("JSON.parse(window.__readFestivalJson()).beat_number") == 2
            tab.wait_for_function("window.__readFestivalSeq?.() === 3",timeout=6500)
            assert tab.evaluate("JSON.parse(window.__readFestivalJson()).beat_number") == 3
            assert connections == 2, connections
            assert not errors, errors
            print("PASS: actual EventSource stalled open stream recovered; 2 connections, 3 ordered packets.")
            browser.close()
    finally:
        stop.set()
        site.shutdown()
        bridge.shutdown()
