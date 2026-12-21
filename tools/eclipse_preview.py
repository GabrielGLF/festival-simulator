"""Executar na pasta extraída do pacote eclipse-web."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
import webbrowser


def main():
    root = Path(__file__).resolve().parent
    handler = partial(SimpleHTTPRequestHandler, directory=str(root / "site"))
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        url = "http://127.0.0.1:%d/?look=eclipse" % server.server_port
        env = dict(os.environ, FESTIVAL_NO_UPDATE="1", FESTIVAL_BRIDGE_PORT="5001")
        bridge = subprocess.Popen([sys.executable, str(root / "festival_bridge.py")],
                                  cwd=root, env=env)
        try:
            print(url, "  |  Ctrl+C para encerrar")
            webbrowser.open(url)
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            if bridge.poll() is None:
                bridge.terminate()
            bridge.wait()


if __name__ == "__main__":
    main()
