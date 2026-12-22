"""Real Chromium EventSource regression: an HTTP stream stalls, then recovers.

Uses only a synthetic localhost bridge in an isolated test process. Does not
start Bevy or connect to actual VirtualDJ. Run with --executable Chrome path.
"""
import argparse
from functools import partial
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
     ThreadingHTTPServer(("127.0.0.1",0), partial(SimpleHTTPRequestHandler,directory=root)) as site:
    for server in [bridge,site]:
        Thread(target=server.serve_forever,daemon=True).start()
    entry=f"http://127.0.0.1:{site.server_port}/"
    try:
        with sync_playwright() as pw:
            browser=pw.chromium.launch(executable_path=args.executable,args=["--no-sandbox"])
            tab=browser.new_page()
            errors=[]
            tab.on("pageerror",lambda error: errors.append(str(error)))
            tab.route(entry,lambda route: route.fulfill(body=page_html,content_type="text/html"))
            tab.goto(entry)
            tab.wait_for_function("window.__readFestivalSeq?.() === 2",timeout=5000)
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
