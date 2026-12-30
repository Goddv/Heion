# Tab memory in Heion 0.3.1

The biggest saving came after navigating away from a document that the
browser could discard. Keeping twelve pages open saved less. The numbers
below measure the whole Heion process on one Apple Silicon Mac.

## Repeat the comparison

Use two local macOS release builds with the same features and display
scale. Run each command once per build, alternating the two versions.
Avoid unrelated workloads and keep the window state consistent.

```sh
python3 tests/measure_tab_memory.py /path/to/Heion.app
python3 tests/measure_tab_memory.py --tabs /path/to/Heion.app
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

## What changed on this Mac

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
