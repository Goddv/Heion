"""Call between two isolated Heion processes with synthetic audio and video.

Use --turn-port with a loopback-only coturn server (test/testpass) for a
relay-only call. With no server, the test requires loopback host candidates.
Windows uses system known folders and is restricted to disposable CI accounts.
"""
import argparse
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
from queue import Empty, Queue
import subprocess
import sys
import tempfile
import threading
import time
import uuid
import shutil

ROOT = Path(__file__).resolve().parents[1]
PAGE = (ROOT / "tests/webrtc-call.html").read_bytes()


def handler(peer, config, inbox, outbox, reports, web_audio=False):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            if self.path == "/call":
                return self.respond(PAGE, "text/html; charset=utf-8")
            if self.path == "/config":
                result = dict(caller=peer == 0, config=config, webAudio=web_audio)
            elif self.path.startswith("/messages?"):
                result = []
                try:
                    while True:
                        result.append(inbox.get_nowait())
                except Empty:
                    pass
            else:
                return self.send_error(404)
            self.respond(json.dumps(result).encode(), "application/json")

        def respond(self, data, mime):
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_POST(self):
            length = int(self.headers.get("Content-Length", 0))
            if not 0 < length < 65536 or self.headers.get("Origin") != origin(self.server):
                return self.send_error(400)
            data = json.loads(self.rfile.read(length))
            if self.path == "/signal":
                outbox.put(data)
            elif self.path == "/report":
                reports.put((peer, data))
            else:
                return self.send_error(404)
            self.send_response(204)
            self.end_headers()

    return Handler


def origin(server):
    return f"http://127.0.0.1:{server.server_port}"


def prepare(stack, work, url):
    env = dict(os.environ, HOME=str(work), CFFIXED_USER_HOME=str(work),
               XDG_CONFIG_HOME=str(work), XDG_CACHE_HOME=str(work),
               HEION_TEST_CAPTURE="1", GST_REGISTRY_1_0=str(work / "registry.bin"))
    env.pop("HEION_PROFILE", None)
    if os.environ.get("GITHUB_ACTIONS") == "true":
        sdk = env.pop("GSTREAMER_1_0_ROOT_MSVC_X86_64", None)
        if sdk:
            env["PATH"] = os.pathsep.join(part for part in env["PATH"].split(os.pathsep)
                                         if Path(part) != Path(sdk) / "bin")
        env.pop("GST_PLUGIN_PATH", None)
        env.pop("GST_PLUGIN_PATH_1_0", None)
        env["GST_PLUGIN_SYSTEM_PATH_1_0"] = ""
    if sys.platform == "win32":
        if env.get("GITHUB_ACTIONS") != "true" or env.get("RUNNER_ENVIRONMENT") != "github-hosted":
            sys.exit("Use a disposable hosted Windows runner for this test")
        profiles = Path(env["APPDATA"]) / "Heion Profiles"
        profiles.mkdir(exist_ok=True)
        registry = profiles / "profiles.json"
        # The first process locks in its profile before we start the second.
        # Never replace an existing registry.
        profile = profiles / ("call-" + uuid.uuid4().hex)
        profile.mkdir()
        stack.callback(shutil.rmtree, profile, ignore_errors=True)
        with registry.open("x") as file:
            json.dump(dict(active=profile.name, profiles=[dict(id=profile.name)]), file)
        stack.callback(registry.unlink, missing_ok=True)
    else:
        root = work / "Library/Application Support" if sys.platform == "darwin" else work
        profile = root / "Heion"
        profile.mkdir(parents=True)
    settings = json.loads((ROOT / "assets/default-settings.json").read_text())
    settings.update(seen_setup=True, defaults_revision=2, suspend_tabs_after=0)
    grants = [dict(origin=url, kind=kind, decision="allow") for kind in ("camera", "microphone")]
    space = dict(name="Call", colour=[0, 181, 144], selected=0, tabs=[dict(url=url + "/call")])
    for name, value in [("settings", settings), ("site-permissions", dict(grants=grants)),
                        ("spaces", dict(active=0, spaces=[space]))]:
        (profile / (name + ".json")).write_text(json.dumps(value))
    return env


def stop(app):
    if app.poll() is None:
        app.terminate()
        try:
            app.wait(timeout=5)
        except subprocess.TimeoutExpired:
            app.kill()
            app.wait()


def run(args, stack):
    config = {}
    if args.turn_port:
        relay = dict(urls=f"turn:127.0.0.1:{args.turn_port}?transport=udp",
                     username="test", credential="testpass")
        config = dict(iceServers=[relay], iceTransportPolicy="relay")
    channels, reports, clients = [Queue(), Queue()], Queue(), []
    servers = []
    for peer in range(2):
        endpoint = handler(peer, config, channels[peer], channels[1 - peer], reports, args.web_audio)
        server = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), endpoint))
        servers.append(server)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        stack.callback(server.shutdown)

    def start(peer):
        work = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        env = prepare(stack, work, origin(servers[peer]))
        app = subprocess.Popen([args.executable], env=env)
        clients.append(app)
        stack.callback(stop, app)

    start(0)
    passed = set()
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        for i, app in enumerate(clients):
            if app.poll() is not None:
                sys.exit(f"Peer {i} exited early ({app.returncode})")
        try:
            peer, report = reports.get(timeout=0.25)
        except Empty:
            continue
        print(f"Peer {peer}: {report}", flush=True)
        if report.startswith("FAIL"):
            sys.exit(1)
        if report == "Inputs ready" and peer == 0 and len(clients) == 1:
            if sys.platform == "win32":
                (Path(os.environ["APPDATA"]) / "Heion Profiles/profiles.json").unlink()
            start(1)
        if report.startswith("PASS"):
            passed.add(peer)
            if len(passed) == 2:
                return
    sys.exit("Timed out waiting for both peers")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable")
    parser.add_argument("--turn-port", type=int)
    parser.add_argument("--web-audio", action="store_true",
                        help="Check microphone levels and hang-up with a working audio output")
    with ExitStack() as stack:
        run(parser.parse_args(), stack)
