"""Run a WebRTC data channel loopback through the packaged Heion on a test runner.

Pass the executable as the only argument. Use a disposable account on Windows,
where Heion gets its profile from the system's known folders.
"""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
from queue import Empty, Queue
import subprocess
import sys
import tempfile
import time

FIXTURE = Path(__file__).resolve().parents[1] / "tests" / "webrtc-loopback.html"


def run(executable, work):
    page = FIXTURE.read_bytes()
    reports = Queue()

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != "/webrtc-loopback.html?report":
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)

        def do_POST(self):
            if self.path != "/result":
                self.send_error(404)
                return
            length = int(self.headers.get("Content-Length", 0))
            if not 0 < length <= 4096:
                self.send_error(400)
                return
            result = self.rfile.read(length).decode().strip()
            self.send_response(204)
            self.end_headers()
            reports.put(result)

    env = dict(os.environ, XDG_CONFIG_HOME=work, XDG_CACHE_HOME=work)
    # Make the packaged DLLs and plugins prove sufficient without the build SDK
    # or the Linux machine's own GStreamer plugins.
    sdk = env.pop("GSTREAMER_1_0_ROOT_MSVC_X86_64", None)
    if sdk:
        env["PATH"] = os.pathsep.join(
            part for part in env["PATH"].split(os.pathsep)
            if Path(part) != Path(sdk) / "bin"
        )
    env.pop("GST_PLUGIN_PATH", None)
    env.pop("GST_PLUGIN_PATH_1_0", None)
    env["GST_PLUGIN_SYSTEM_PATH_1_0"] = ""
    env["GST_REGISTRY_1_0"] = str(Path(work) / "registry.bin")

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        server.timeout = 0.25
        url = f"http://127.0.0.1:{server.server_port}/webrtc-loopback.html?report"
        # Include time for the first plugin scan on a cold Windows runner.
        deadline = time.monotonic() + 240
        app = subprocess.Popen([executable, url], env=env)
        try:
            while time.monotonic() < deadline:
                if app.poll() is not None:
                    sys.exit(f"Heion exited before reporting a result ({app.returncode})")
                server.handle_request()
                try:
                    result = reports.get_nowait()
                except Empty:
                    continue
                print(f"WebRTC loopback: {result}")
                if not result.startswith("PASS"):
                    sys.exit(1)
                return
            sys.exit("Timed out waiting for the packaged app to report WebRTC loopback")
        finally:
            app.terminate()
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
                app.wait()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(f"Usage: {sys.argv[0]} <Heion executable>")
    with tempfile.TemporaryDirectory() as work:
        run(sys.argv[1], work)
