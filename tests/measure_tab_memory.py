"""Measure open tabs or discarded documents in a disposable macOS Heion profile.

Run from any directory with Python 3.10+ and a path to Heion.app.
By default the page replaces itself to exclude Back history. Pass --tabs to
open twelve pages together and measure again after asking them to close.
Add --image to load the same full-resolution image in each of those tabs.
Use --peers alone to check that discarding a page stops its WebRTC workers.
"""

import argparse
import ctypes
import http.server
import json
import os
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
# Keep the entire fixture local. A failed asset or a changed website would
# otherwise change the amount of work between two builds.
ARTICLES = "".join(
    f"<article><h3>Story {i}</h3><p>A short story from the reading list.</p>"
    '<a href="#top">Back to top</a></article>'
    for i in range(750)
)
PAGE = """<!doctype html><meta charset="utf-8"><title>Reading list</title>
<link rel="icon" href="data:,">
<style>article{border-bottom:1px solid #ccc;padding:12px}</style>
<h1 id="top">Reading list</h1>"""
NEXT = """<script>
addEventListener('load', () => {
    const url = new URL(location);
    const step = Number(url.searchParams.get('step'));
    fetch('/seen/' + step);
    if (step < 12) setTimeout(() => {
        url.searchParams.set('step', step + 1);
        location.replace(url);
    }, 350);
});
</script>"""


# Deliberately keep peers alive until document teardown. The fourth page
# opens none so we can count workers after three rounds of navigation.
PEERS = """<!doctype html><title>WebRTC worker lifetime</title>
<script type="module">
const url = new URL(location);
const step = Number(url.searchParams.get("step"));
await new Promise(resolve => setTimeout(resolve, 1700));
await fetch('/seen/' + step);
if (step < 4) {
    window.peers = [];
    for (let n = 0; n < 5; n++) {
        const peer = new RTCPeerConnection({iceServers: []});
        peers.push(peer);
        peer.createDataChannel('lifetime');
        const offer = await peer.createOffer();
        if (!offer.sdp.includes("m=application")) throw Error("No data channel");
    }
    url.searchParams.set("step", step + 1);
    location.replace(url);
}
</script>"""


OPENER = """<!doctype html><title>Tab memory</title>
<script>
async function run() {
    for (let i = 1; i <= 12; ++i) {
        window.open('/page/'+i, '_blank', 'noopener');
        await fetch('/ready/'+i);
        await new Promise(resolve => setTimeout(resolve, 380));
    }
    await fetch('/close');
    for (let i = 12; i >= 1; --i) {
        localStorage.setItem('close', String(i));
        await fetch('/ack/'+i);
    }
}
run();
</script>"""
TAB = """<!doctype html><meta charset="utf-8"><title>Reading list</title>
<style>body{background:#e2eef7;color:#233;margin:3vw}
article{padding:9px;display:flex;gap:14px}
i{background:teal;display:block;width:40px;height:40px;border-radius:20px}</style>
<h1>Reading list</h1><input value=testing><main></main>
<script>
const id = location.pathname.split('/')[2];
document.title = 'Local '+id;
document.querySelector('main').innerHTML = Array.from({length:200}, (_,i) =>
    '<article><i></i><div><b>Article '+i+
    '</b><br>A simple page for testing tab switching.</div></article>').join('');
addEventListener('storage', async e => {
    if (e.key === 'close' && e.newValue === id) {
        await fetch('/closing/'+id);
        window.close();
    }
});
const picture = document.querySelector('img');
if (picture) {
    picture.onload = () => fetch('/seen/'+id);
    picture.src = '/shared.png';
} else {
    fetch('/seen/'+id);
}
</script>"""


def handler(seen, closing, close, image=False, peers=False):
    tab = TAB
    if image:
        # Count a tab only after the browser has actually loaded its image.
        picture = (ROOT / "assets/screenshots/heion-page-light.png").read_bytes()
        tab = TAB.replace("<main>", '<img width="220" height="160" alt=""><main>')
    index = (OPENER if closing else PAGE + ARTICLES + NEXT).encode()
    if peers:
        index = PEERS.encode()
    responses = {**seen, **closing}
    wait_for = {f"/ready/{i}": seen[f"/seen/{i}"] for i in range(1, len(seen) + 1)}
    # Sequence acknowledgements so a burst of simultaneous requests cannot
    # overflow the local HTTP server's listen queue.
    for path, event in closing.items():
        wait_for[path.replace("closing", "ack")] = event
    wait_for["/close"] = close

    class Page(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def handle(self):
            try:
                super().handle()
            except (ConnectionResetError, BrokenPipeError):
                pass  # The next navigation cancelled an image.

        def log_message(self, *_):
            pass

        def do_GET(self):
            path = urlsplit(self.path).path
            if path in responses or path in wait_for:
                if path in responses:
                    responses[path].set()
                elif not wait_for[path].wait(timeout=45):
                    self.send_error(504)
                    return
                self.send_response(204)
                self.end_headers()
                return
            content_type = "text/html; charset=utf-8"
            if path == "/":
                content = index
            elif closing and path.startswith("/page/"):
                content = tab.encode()
            elif image and path == "/shared.png":
                content = picture
                content_type = "image/png"
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(content)))
            self.end_headers()
            self.wfile.write(content)

    return Page


def snapshot(browser, label):
    lib = ctypes.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)
    # rusage_info_v0 begins with a 16-byte UUID followed by ten uint64 fields.
    usage = (ctypes.c_uint64 * 12)()
    time.sleep(13)
    samples = []
    for _ in range(60):
        if browser.poll() is not None or lib.proc_pid_rusage(browser.pid, 0, usage):
            raise RuntimeError("Could not read Heion memory")
        samples.append((usage[8] / 2**20, usage[9] / 2**20))
        time.sleep(0.1)
    rss, footprint = map(statistics.median, zip(*samples))
    print(f"{label}  RSS {rss:.1f} MiB  footprint {footprint:.1f} MiB", flush=True)


def wait_for_pages(browser, events):
    for path, event in events.items():
        if not event.wait(timeout=30):
            raise RuntimeError(f"No {path} response, process status {browser.poll()}")
        if path == "/seen/1":
            start = time.monotonic()
    if "/seen/1" in events:
        print(f"First to last page  {time.monotonic() - start:.2f} s")


def worker_count(browser):
    lines = subprocess.check_output(["ps", "-M", str(browser.pid)]).splitlines()
    return len(lines) - 1  # omit the column headings


def measure(app, home, server, seen, closing, close, peers=False):
    profile = home / "Library/Application Support/Heion"
    profile.mkdir(parents=True)
    settings = json.loads((ROOT / "assets/default-settings.json").read_text())
    settings.update(
        theme="Dark",
        language="en-US",
        seen_setup=True,
        defaults_revision=2,
        homepage="heion://newtab",
        suspend_tabs_after=0,
    )
    (profile / "settings.json").write_text(json.dumps(settings))
    url = f"http://127.0.0.1:{server.server_port}/?step=1"
    space = {
        "name": "Local",
        "colour": [0, 181, 144],
        "selected": 0,
        "tabs": [{"url": url}],
    }
    (profile / "spaces.json").write_text(json.dumps({"active": 0, "spaces": [space]}))
    env = {
        "HOME": str(home),
        "CFFIXED_USER_HOME": str(home),
        "TMPDIR": str(home),
        "LANG": "en_US.UTF-8",
        "PATH": os.defpath,
        "GST_REGISTRY": str(home / "gst.bin"),
    }
    print(app, flush=True)
    with subprocess.Popen([app / "Contents/MacOS/Heion"], cwd=home, env=env) as browser:
        try:
            if peers:
                if not seen["/seen/1"].wait(timeout=30):
                    raise RuntimeError("The first WebRTC page did not load")
                first = worker_count(browser)
            wait_for_pages(browser, seen)
            snapshot(browser, "12 tabs open" if closing else "Last page")
            if peers:
                last = worker_count(browser)
                print(f"Threads before {first}, after discard {last}")
            if closing:
                close.set()
                wait_for_pages(browser, closing)
                snapshot(browser, "After close requests")
        finally:
            browser.terminate()
            try:
                browser.wait(timeout=5)
            except subprocess.TimeoutExpired:
                browser.kill()
    # This process runs only the browser. os.times reports seconds on both
    # Intel and Apple Silicon, independent of the platform clock frequency.
    child = os.times()
    cpu = child.children_user + child.children_system
    print(f"CPU {cpu:.2f} s")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--peers", action="store_true", help="discard pages with open peers")
    mode.add_argument("--tabs", action="store_true", help="open and close 12 tabs")
    parser.add_argument("--image", action="store_true", help="repeat a PNG across tabs")
    args = parser.parse_args()
    if args.image and not args.tabs:
        parser.error("--image requires --tabs")
    if sys.platform != "darwin" or not (args.app / "Contents/MacOS/Heion").is_file():
        parser.error("Pass the path to a local Heion.app on macOS")
    pages = 4 if args.peers else 12
    events = {f"/seen/{n}": threading.Event() for n in range(1, pages + 1)}
    closing = (
        {f"/closing/{n}": threading.Event() for n in range(1, 13)} if args.tabs else {}
    )
    close = threading.Event()
    page_handler = handler(events, closing, close, args.image, args.peers)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), page_handler) as local:
        threading.Thread(target=local.serve_forever, daemon=True).start()
        try:
            with tempfile.TemporaryDirectory() as directory:
                measure(
                    args.app.resolve(), Path(directory), local, events, closing, close, args.peers
                )
        finally:
            local.shutdown()
