"""Open and close video streams in a packaged Heion on a test runner.

Exercise playback, seeks, timing and cleanup. Bound both the time to finish
and the number of threads still running after the streams close.

Pass the executable as the only argument. On Windows run in hosted CI,
where Heion gets its profile from the system's known folders.
"""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
from queue import Empty, Queue
import subprocess
import sys
import tempfile
import threading
import time

FIXTURE = Path(__file__).resolve().parents[1] / "tests" / "rendering" / "media-source.html"
# Report, then use up memory until the engine clears away the closed streams.
REPORTER = rb"""<script type="module">
  const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
  while (!/^(PASS|FAIL)/.test(document.title)) await pause(100);
  const body = document.title + "\n" + document.getElementById("result").textContent;
  await fetch("/result", { method: "POST", body });
  for (;;) {
    Array.from({ length: 60000 }, (_, k) => ({ k, text: "x" + k }));
    new Uint8Array(8 << 20).fill(1);
    await pause(50);
  }
</script>"""
# The page closes more than 100 streams. Each has five threads or more.
ALLOWED = 40


def threads(pid):
    if sys.platform == "linux":
        return len(os.listdir(f"/proc/{pid}/task"))
    if sys.platform == "win32":
        count = f"(Get-Process -Id {pid}).Threads.Count"
        command = ["powershell", "-NoProfile", "-Command", count]
        return int(subprocess.check_output(command))
    return len(subprocess.check_output(["ps", "-M", str(pid)]).splitlines()) - 1


def run(executable, work):
    page = FIXTURE.read_bytes() + REPORTER
    reports = Queue()
    opened = threading.Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            if self.path != "/media-source.html":
                self.send_error(404)
                return
            opened.set()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(page)))
            self.end_headers()
            self.wfile.write(page)

        def do_POST(self):
            length = int(self.headers.get("Content-Length", 0))
            if (self.path != "/result" or not 0 < length <= 8192
                    or self.headers.get("Origin") != origin):
                self.send_error(400)
                return
            reports.put(self.rfile.read(length).decode())
            self.send_response(204)
            self.end_headers()

    env = dict(os.environ, HOME=work, CFFIXED_USER_HOME=work, XDG_CONFIG_HOME=work,
               XDG_CACHE_HOME=work, GST_REGISTRY_1_0=str(Path(work) / "registry.bin"))
    env.pop("HEION_PROFILE", None)
    # Make the packaged DLLs prove sufficient without the build SDK. Linux
    # packages use the system's plugins for H.264.
    sdk = env.pop("GSTREAMER_1_0_ROOT_MSVC_X86_64", None)
    if sdk:
        env["PATH"] = os.pathsep.join(
            part for part in env["PATH"].split(os.pathsep)
            if Path(part) != Path(sdk) / "bin"
        )

    if sys.platform == "win32":
        if env.get("GITHUB_ACTIONS") != "true" or env.get("RUNNER_ENVIRONMENT") != "github-hosted":
            sys.exit("Use a disposable hosted Windows runner for this test")
        env.pop("GST_PLUGIN_PATH", None)
        env.pop("GST_PLUGIN_PATH_1_0", None)
        env["GST_PLUGIN_SYSTEM_PATH_1_0"] = ""

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        origin = f"http://127.0.0.1:{server.server_port}"
        threading.Thread(target=server.serve_forever, daemon=True).start()
        app = subprocess.Popen(
            [executable, f"{origin}/media-source.html"], env=env)

        def answer(problem, *, opening=False):
            # Include time for the first plugin scan on a cold Windows runner.
            deadline = time.monotonic() + 180
            while time.monotonic() < deadline:
                if app.poll() is not None:
                    sys.exit(f"Heion exited before the end ({app.returncode})")
                if opening:
                    if opened.wait(0.25):
                        return
                    continue
                try:
                    return reports.get(timeout=0.25)
                except Empty:
                    continue
            sys.exit(problem)

        try:
            answer("Timed out waiting for Heion to open the page", opening=True)
            before = threads(app.pid)
            result = answer("The page stopped responding")
            print(result)
            title, *checks = result.splitlines()
            if (not title.startswith("PASS:") or not checks
                    or not all(check.startswith("PASS  ") for check in checks)):
                sys.exit(1)
            deadline = time.monotonic() + 60
            while (extra := threads(app.pid) - before) > ALLOWED:
                if time.monotonic() > deadline:
                    sys.exit(f"Closed streams never ended: {extra} threads more than before")
                time.sleep(1)
            print(f"PASS  Closed streams end: {extra} threads more than before")
        finally:
            app.terminate()
            try:
                app.wait(timeout=5)
            except subprocess.TimeoutExpired:
                app.kill()
                app.wait()
            server.shutdown()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(f"Usage: {sys.argv[0]} <Heion executable>")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as work:
        run(sys.argv[1], work)
