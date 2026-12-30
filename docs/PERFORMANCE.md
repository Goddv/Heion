# Tab memory in Heion 0.3.1

Two workloads showed substantial savings on one Apple Silicon Mac. One
replaced a document repeatedly. The other kept twelve pages showing the
same large picture open. Twelve text-only tabs changed very little.
The numbers below measure the whole Heion process.

## Repeat the comparison

Use two local macOS release builds with the same features and display
scale. Run each command once per build, alternating the two versions.
Avoid unrelated workloads and keep the window state consistent.

```sh
python3 tests/measure_tab_memory.py /path/to/Heion.app
python3 tests/measure_tab_memory.py --tabs /path/to/Heion.app
python3 tests/measure_tab_memory.py --tabs --image /path/to/Heion.app
python3 tests/measure_tab_memory.py --peers /path/to/Heion.app
```

[The benchmark](../tests/measure_tab_memory.py) starts a loopback server
and a temporary profile with tab sleep off. It waits for the page scripts
to report each load, idles for 13 seconds, then samples the process 60
times over six seconds. It terminates only the process it started.

- **Page replacement** loads twelve versions of a 750-article page in
  one tab. Each uses `location.replace` so earlier pages leave history.
- **Open tabs** keeps a control page and twelve 200-article pages live.
  Each child reports when it has built its content. After measuring,
  the control page asks them to close. The script waits for all twelve
  acknowledgements before the next idle interval. An acknowledgement
  means the page received the request. Reclaiming the memory takes longer.
- **Repeated picture** uses the same open tabs, each loading the same
  2200 × 1600 PNG from one origin. Each must finish loading before it
  reports ready. A single decoded RGBA copy takes about 13.4 MiB.
- **Peer lifetime** creates five local WebRTC data channels on each of
  three successive pages. Each page navigates away without closing them.
  A fourth page opens none. Compare process thread counts before setup
  and after the fourth page settles. Some system workers may stay warm.

## Open text tabs with calls and blocking enabled

On the same Apple Silicon Mac, we compared the previous packaged runtime
at `f100997` with `3e4de40`. Both ran the open tabs workload above. The
new build had the bundled blocker on, with no active call or extension.
All twelve pages and the control stayed awake. Each value is the median
of seven runs per build, including the outlier described below.

| Whole-process measurement | Previous | With calls and blocking |
| --- | ---: | ---: |
| Physical footprint with tabs open | 283.2 MiB | 274.4 MiB |
| RSS with tabs open | 271.3 MiB | 269.7 MiB |
| Physical footprint after close requests | 268.9 MiB | 260.0 MiB |
| RSS after close requests | 267.7 MiB | 266.1 MiB |
| Time from first to last page | 11.47 s | 11.52 s |
| CPU time | 1.98 s | 2.14 s |

The median physical footprint fell by 8.8 MiB (3.1%). CPU time
increased by 0.16 seconds. The build reclaims idle allocator pages sooner,
keeps short lists of text fragments inline and reads compiled filters
directly from the bundled bytes. This comparison measures all of those
changes together. It does not predict savings for individual sites or
memory use during a call.

The previous build ranged from 281.9 to 284.3 MiB with tabs open. Six
runs of the new build ranged from 273.4 to 275.3 MiB. In its first run,
the new build reached 513.1 MiB with tabs open and 701.9 MiB after close
requests, while RSS stayed near 270 MiB. We have not isolated the cause.

Seven more runs with the packaged `63e96a1` build gave a median physical
footprint of 274.4 MiB open (272.8–307.2 MiB), and 259.5 MiB after close
requests. The median time to the last page was 11.48 seconds and CPU time
was 2.34 seconds. The lower median footprint came with higher CPU time
than in the original comparison.

During a separate run at `0cb77c3`, other browsing overlapped the
measurement. The process reached 951.2 MiB open and 1,983.9 MiB after
close requests. WebGPU reported a duplicate adapter ID. The
[embedded preview fixture](../tests/rendering/webgpu-previews.html)
reproduced the graphics failure and passed after the fix. We have
not established what caused that memory spike.

### Repeated embedded previews

In a separate stress test on `63e96a1`, one page opened and removed
sandboxed frames in batches of 100. We compared the same page with and
without a WebGPU canvas. Each cell below is one whole-process physical
footprint sample after 18 seconds idle, in MiB.

| Frames removed | Plain frames | Frames with a canvas |
| --- | ---: | ---: |
| 100 | 244.7 | 247.4 |
| 200 | 278.1 | 278.8 |
| 300 | 262.7 | 301.5 |

The parent could still request an adapter after all three batches. The process had
53–54 threads in the canvas run after each idle period. The macOS memory
maps showed 14 IOSurfaces totalling 39.8 MiB resident across all three
samples. Memory still grew as frames came and went, including in the
plain case. The tests do not establish which allocations remain live.

## Live tabs during 0.3.1 development

The first column is the initial 0.3.1 build at `b1057dc`. The second is a
packaged macOS arm64 build with shared raster pixels at `f100997`. Both
use the same Servo revisions, features and screen scale. These are medians of three trials
per workload. All twelve tabs stayed awake alongside the control page.
Some runs overlapped with compilation.

| Whole-process measurement | Initial 0.3.1 | Shared pixels |
| --- | ---: | ---: |
| RSS with repeated picture | 459.7 MiB | 312.2 MiB |
| Physical footprint with repeated picture | 493.2 MiB | 346.2 MiB |
| RSS with text only | 269.3 MiB | 270.0 MiB |
| Physical footprint with text only | 282.0 MiB | 283.2 MiB |

Repeated pictures saved 147.5 MiB of RSS (32.1%). Text-only RSS changed
by under 1 MiB. Expect less benefit when each page has different images.
The [image cache patch](../patches/servo/share-raster-pixels.patch) checks the
requesting origin, URL and CORS mode, then compares every byte outside the
cache lock. Only readable, identical raster buffers of at least 64 KiB can
share storage. A separate pool handles private pages. Each pool holds at
most 1,024 weak references. The page still owns its request, render key
and animation state.

In one separate `--peers` run before the document cleanup fix, the process
went from 53 to 159 threads after the three pages were discarded. With the
fix, the packaged app started and finished with 53 threads. This compares
two builds with the WebRTC backend enabled. The initial `b1057dc` build
could not create the offers required by this test.

## Earlier comparison with 0.3.0

These are medians of three trials per build on macOS 27.4 arm64, using
optimised local bundles with Media Source Extensions and engine downloads.
[Servo revisions](SERVO.md) differ between builds. Resident set size (RSS)
includes shared pages. Activity Monitor and Tab Management on macOS show
physical footprint, which can move substantially while graphics buffers
are in use. Neither figure attributes bytes to individual tabs.

| Measurement | 0.3.0 | 0.3.1 |
| --- | ---: | ---: |
| RSS after replacing pages | 380.1 MiB | 242.8 MiB |
| Physical footprint after replacing pages | 384.4 MiB | 251.9 MiB |
| Elapsed time from first to last page | 4.22 s | 4.22 s |
| Process CPU time for the replacement test | 1.02 s | 1.07 s |
| RSS with twelve pages and their opener | 276.4 MiB | 269.6 MiB |
| RSS after the close requests | 279.2 MiB | 265.8 MiB |

With twelve live tabs, median RSS fell by 6.8 MiB (2.5%). After close
requests, the difference between versions was 13.4 MiB (4.8%). Closing
tabs does not guarantee that the process immediately returns all the
memory it was using.

The replacement runs saved 137.3 MiB of resident memory. They also used
0.05 seconds more CPU at the median. The elapsed time includes the fixture’s
350 ms pauses. Some measurements overlapped with build or test activity.
A check after repackaging the release notes gave 243.2 MiB RSS on the
replacement test. These short trials cannot establish input latency, battery
impact or likely savings on video calls, large web apps or live sites.
Repeat on other platforms before making a general claim.

## Where the memory goes

1. **Discarded documents.** A discard can leave native layout and DOM
   allocations waiting for JavaScript garbage collection. The
   [engine patch](../patches/servo/collect-discarded-documents.patch)
   schedules a collection on the affected script thread two seconds
   after a top-level document exits. Nearby exits share a timer. Builds
   using jemalloc return unused dirty pages promptly. Measure CPU and
   frame times under sustained navigation when changing either policy.
2. **Live tabs.** Each loaded tab still owns a web view. The browser
   takes titles and addresses from Servo events and seeds newly adopted
   popups. Repainting an unchanged tab list no longer copies every title
   and address or builds a fresh hash table for row animations. Closing
   a tab releases its activity record, live icon and reader state.
3. **Pictures.** The [preview cache](../src/tab_previews.rs) holds up to
   64 public tabs. At 1× the raw texture budget falls from 35.2 MiB to
   11.3 MiB. At 2× the previous resolution stays intact. This is a capacity
   calculation, separate from the measured process figures.
4. **Back history and sleep.** Back navigation can still retain a live
   document. Shortening history or sleeping tabs early risks losing edits.
   Automatic sleep stays opt-in. See the [parity review](PARITY.md#tab-memory)
   for the protections to add before changing that default.

## Code review and next investigations

Graphify mapped 238 source files before the refactor. The graph highlighted
shared UI actions, palette and icon code, New Tab and Spaces. We traced
those paths through the frame loop and Servo callbacks by hand. The graph
does not measure allocations or cover the engine patches. The
[architecture guide](ARCHITECTURE.md#tabs) links to the smaller modules
for tab state, keyboard resizing, Split View and widget editing.

Three paths matter when changing these controls again.

| Starting point | Follow the calls | Behaviour to preserve |
| --- | --- | --- |
| [Command bar](../src/ui/command.rs) | `scope_buttons` → `tool_ink` → `tool_colors` → `contrasting_ink` | Measure the label against the selected fill. Keep the accent when the text already reads. Check both bases and custom colours. |
| [Sleep policy](../src/state.rs) | `idle_tabs` and `suspendable_tabs` → `bulk_sleep_candidate` and `protected_from_sleep` | Timed sleep checks all Spaces. A bulk action in Tab Management respects the private and regular boundary. Both protect active and split views. |
| [View disposal](../src/app.rs) | `suspend_tabs` → `forget_view` → next frame’s `refresh_favicons` | Drop handles after releasing the browser state borrow. The delegate can re-enter while a view closes. Preserve site icons in the shared history cache. |

The current winit and egui integration owns a GL context shared with Servo.
Replacing the window loop with eframe would change that ownership. Consider
egui_extras for long lists if profiling shows a benefit. Servo already
brings Tokio and Argon2. This work needs no separate runtime, account tokens,
GraphQL service or Prometheus endpoint. The measurement tool uses local OS
counters and saves no browsing history.

Next, measure retained Back entries and cached response bodies separately.
Test a response byte limit, draft and capture protections, and platform
memory warnings against the [daily browsing checklist](TODO.md#3-daily-browsing).
Pair memory readings with Back/Forward state, peak frame times and wake
latency. Keep [keyboard and playback checks](TESTING.md#keyboard-and-tab-memory)
in the same test pass.
