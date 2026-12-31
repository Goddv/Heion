# Roadmap

What is left to build or verify, most pressing first. Finished work lives in
the [changelog](../CHANGELOG.md), not here: when an item is done, delete it
and describe it there. [PARITY.md](PARITY.md) records the current gaps
against Safari and Firefox, and [TESTING.md](TESTING.md) is the smoke
checklist.

This roadmap covers Heion 0.3.2 (Fjord) on macOS, Linux and Windows.
Use the [release checklist](RELEASING.md#review-the-draft) for package
and update checks before publication.
For each item, record the Heion build, the OS and architecture, and the
Servo revisions from `servo-revisions.txt`.
Verify in packaged Heion. For a web compatibility issue, reproduce it in
servoshell with the same user agent and viewport, then add a small
regression fixture and run the affected
[Servo Web Platform Tests](https://book.servo.org/contributing/testing.html#web-platform-tests-testswpt).

## 1. Desktop validation and Linux stores

- [ ] **Graphics on physical hardware.** Repeat the [virtual desktop
  checks](PARITY.md#platform-validation) on Linux with accelerated OpenGL
  and on Windows with both integrated and discrete graphics. Test reduced
  motion, changes to transparency and the opaque fallback.
- [ ] **Linux package replacement.** Exercise **Restart to Update** from
  inside Heion with the administrator prompt for apt and dnf. Repeat with
  an AppImage mounted through FUSE. Verify that cancelling the prompt keeps
  the current browser usable. The [package tests](PARITY.md#update-validation)
  used a separate process to restart Heion.
- [ ] **Live updates.** After publication, follow the [update checklist](UPDATES.md#smoke-test-a-release)
  from 0.3.1 to 0.3.2 on all three platforms. Record the version offered,
  the installer selected and whether the same profile reopens. Verify
  existing unpacked styles and block rules keep their sites and enabled
  state. Check both [offline previews](TESTING.md#updates-and-release-preview).

- [ ] **Snap Store.** Register the `heion` name, add the store credentials
  to the repository secrets, and run `snap-store.yml` from a published
  release. Check the `core26` build and runtime before migrating from `core24`.
- [ ] **Flathub.** The owner writes and submits the manifest: Flathub does
  not accept AI-written submissions. `scripts/flatpak/` is the local build.
- [ ] **AppImageHub.** Open the pull request from the `add-heion` branch of
  the `appimage.github.io` fork.

## 2. Logins and passwords

- [ ] **Verify by hand:** a form login on a site that navigates, one that
  signs in with `fetch()`, a changed password (Update), a Private Space (no
  offer), rejected HTTP-auth credentials, cancellation, and Keychain,
  Secret Service and DPAPI persistence. On Windows, check that a login
  saved before the hashed file names still reads and moves.

## 3. Daily browsing

- [ ] **Prevent loss of work during tab sleep.** Have the engine report
  edited forms, capture, active calls and pending uploads. Test a page
  with a draft beside an idle reader tab. Exempt the draft from automatic
  and bulk sleep and support a per-site exception. Keep automatic sleep
  opt-in until those protections and wake tests pass.
- [ ] **Memory under pressure.** Separate retained Back history, the HTTP
  cache and active pages in a repeatable browsing test. Test a byte budget
  for cached responses, then consider releasing safe background pages on
  OS memory warnings. Record navigation time and Back/Forward state as well
  as memory. Capture a VM map and graphics allocations if the
  [text tab footprint spike](PERFORMANCE.md#open-text-tabs-with-calls-and-blocking-enabled)
  recurs with stable RSS. Profile [repeated embedded previews](PERFORMANCE.md#repeated-embedded-previews)
  with and without a canvas to identify allocations that outlive frames.
  See [browser comparison](PARITY.md#tab-memory).
- [ ] **Desktop keyboard verification.** Repeat the [focus walk](TESTING.md#keyboard-and-tab-memory)
  on physical Linux and Windows systems and with VoiceOver on macOS. Cover
  high contrast, a dim custom accent, magnification and both split directions.

- [ ] **Site data controls.** Include IndexedDB and Cache Storage in the
  browser’s site list and clearing actions. Coordinate open connections,
  stop active transactions and test clearing one origin, all origins and
  private sessions without affecting other profiles.

- [ ] **IndexedDB indexes.** Implement `IDBIndex.get()` and populate indexes
  for existing records when a store is upgraded. Check that creating a
  unique index over duplicate data aborts the upgrade. In Servo’s IndexedDB
  web platform tests, rerun `idbtransaction_abort` and the index and multiple
  metadata cases in `transaction-abort-*`.

- [ ] **IndexedDB downgrade compatibility.** Write records with generated
  inline keys at `id` and `meta.id`, then open a copy of the profile in
  0.2.9.2. The old reader can omit those properties. Preserve them on disk
  without assigning keys before earlier transactions finish. Retest
  overlapping saves, canceled upgrades and forced shutdown.

- [ ] **Web Audio speaker indicator.** Play the [Rain and Chimes
  samples](https://goddv.github.io/Heion/#tab-volume) in a tab. Web Audio
  alone does not light the speaker. Track audible output, let the user
  adjust it and hide the indicator when playback stops. Check silence,
  mute and resume alongside a second playing tab.

- [ ] **Sustained playback and seeking.** On macOS, Linux and Windows,
  play a regular YouTube watch page at 1080p with sound. Seek beyond the
  buffered range and back several times. Switch tabs and check background
  audio. Compare the last seek target with playback after the gap fills.
  Repeat with a local Media Source fixture, append after end of stream
  and close during a seek. Log buffer ranges, player errors and memory
  after closing. Keep results separate from the offline Updates example.

- [ ] **WebRTC across devices.** Keep the [data test](../tests/webrtc-loopback.html)
  and [two-process call](../scripts/smoke-webrtc-call.py) green. Exercise
  TURN over TLS and UDP between physical machines on different networks.
  Check two-way Opus audio with ropus, microphone echo and recovery
  after a network interruption. Add mDNS host candidates and test renegotiation.
- [ ] **Calling sites.** Play one remote track in a thumbnail and a main
  view simultaneously. Detach either view without interrupting the other.
  Test camera switching with `replaceTrack()`, receiver and statistics
  queries, sender parameter changes and peer connection track removal.
- [ ] **ICE negotiation.** Include gathered candidates in `localDescription`
  for sites that send one description. Keep trickle ICE working. Support
  `restartIce()` and test refreshing TURN credentials during a call.
- [ ] **Lazy images after a jump.** Reduce the case where opening a URL
  with a fragment scrolls to the correct section but leaves its lazy
  images blank. Test two absolutely positioned images inside a clipped
  container. Compare a direct visit, a reload and an in-page link. The
  website tour loads its comparison images eagerly in the meantime.

- [ ] **Inline SVG and form controls.** Check stylesheet rules for
  `display`, `visibility`, `opacity` and `transform` on individual SVG
  paths. A speaker icon should show either sound waves or a mute mark.
  Test `appearance: none` on checkboxes and `accent-color` on sliders.
  The web tour uses SVG attributes and draws its own switch tracks.
- [ ] **Web compatibility.** Reduce failures to small fixtures and fix the
  shared DOM, CSS, JavaScript or embedder behaviour. Check YouTube search
  results, GitHub repository lists and file pages (long commit titles,
  the animated section on the signed-out homepage), Gmail (subjects and
  previews sharing a baseline, opening a thread) and documentation sites,
  at narrow and wide viewports, per [TESTING.md](TESTING.md#page-rendering).
- [ ] **Measure real-site flows.** In disposable profiles: sign-in, docs,
  webmail, maps, media and conferencing; redirects, cross-origin sign-in,
  file upload, clipboard, IME and keyboard navigation. Track each blocked
  flow with a URL or fixture and an issue.
- [ ] **Multiple windows.** Opening, moving tabs between windows,
  independent fullscreen, and restoring several windows after a crash.
- [ ] **Unsaved-form prompt on closing a tab or window.** Needs the engine
  to run `beforeunload` before a `WebView` is dropped.
- [ ] **Connection indicator from the verified connection** rather than the
  URL scheme, in the address badge and the certificate panel. Needs the
  engine to report the connection it used.
- [ ] **Downloads: pause and resume across restarts**, and dragging a
  finished file out on Linux and Windows. Test servers with and without
  byte ranges, a failed write, cancellation and duplicate names.
- [ ] **Location on Linux and Windows.** macOS answers from Core Location;
  the others have no provider.
- [ ] **Per-site HTTP cache clearing**, and taking back a forgotten
  permission from a page already open. Both need engine APIs.
- [ ] **Find in cross-origin frames.** Needs an engine find API.
- [ ] **SVG tab icons.** A site that offers only an SVG icon, such as
      astro.build, shows the globe. Servo rasterizes the icon but doesn't
      hand the finished picture to the document.
- [ ] **Icons on links that wrap.** Servo paints the background of an inline
  box anew on every line, so the icon after a wrapped link also covers the
  end of each earlier line, as in Wikipedia’s references. It belongs only at
  the end of the last one, as `box-decoration-break: slice` asks.
- [ ] **`blob:` addresses in local pages.** A page opened from a file cannot
  load the `blob:` addresses it creates: images, scripts, frames, workers,
  `fetch()` and media fail as “Blocked as mixed content”. Servo trusts the
  origin of a file, but not the `blob:null/…` addresses made there. Judge
  them by the origin that created them. Pages from a server are not affected.

## 4. Larger engine work

- [ ] **WebGPU in shared and service workers.** Give independent workers
  their own reply ports and test shutdown and restart. Until then, an
  adapter request there returns no adapter.
- [ ] **Print and Save as PDF.** Servo lays out for the screen only, with no
  paged media, `@page` or print media queries.
- [ ] **Capture on hardware.** Check camera and microphone prompts, unplug,
  revocation, per-tab stop and speaker echo on each desktop. Add Flatpak
  camera portal support without exposing all devices.
- [ ] **Allow once.** Test repeated capture requests in one tab, including
  after stopping a device. Review whether a grant should last for the
  document. Check navigation, revocation and Private Spaces separately.
- [ ] **WAV files are silent in a Web Audio graph.** A player that a page
  routes through `createMediaElementSource()` can be heard with Ogg and MP3
  files, but not with a WAV file. Seen with 48 kHz mono and stereo files.
- [ ] **Media gaps.** Broader MSE coverage (workers, `ManagedMediaSource`,
  cross-codec `changeType`, AV1), screen sharing and DRM. Record the Servo issue and a
  regression test for each. Check playback quality counters, track lists,
  network and decode end errors, MIME validation, buffered object identity
  and revocation before opening. Repeat call and streaming smoke tests on
  Linux and Windows with the local engine patches.
- [ ] **Custom number styles and containment.** Lists and counters work with
  the predefined styles. `@counter-style` rules, `contain: style` and
  `content-visibility`, which also limits counters, are still off in Servo.
- [ ] **Process isolation and private sessions per Space.** Extend process
  isolation beyond the extension host to web content. Verify that private
  sessions cannot read the regular profile’s data on each platform.
- [ ] **Developer tools.** Servo's DevTools server works with Firefox's
  `about:debugging`. An inspector inside Heion is still to be designed.
- [ ] **Content blocking.** Refresh the bundled lists, measure breakage,
  and cover dynamically inserted ads without polling every tab. Test
  cosmetic filters and extension styles under strict `style-src`. Evaluate
  a browser-owned stylesheet that preserves the site’s policy and avoids
  reports for browser styles.
- [ ] **Extension updates.** Check for updates and revocations from both
  stores. Review permission changes before updating and preserve local
  data across approved upgrades.
- [ ] **Extension compatibility.** Expand the [V2 and V3 subset](EXTENSIONS.md)
  with real store examples for additional popup layouts, document APIs
  and locale selection. Check large and frequently changing pages against
  the document size limits. Measure the cost of observers and timers in
  background tabs and verify cleanup across navigation and tab sleep.
- [ ] **Sync.** Define the sync data model and conflict handling.

## 5. Verify by hand

Done in code, waiting on a manual check in packaged Heion:

- On macOS, Linux and Windows, follow the [live store checks](TESTING.md#optional-live-store-checks)
  for both stores. Verify the [packaged host](PACKAGING.md#extension-host)
  starts under the platform sandbox and stops if isolation fails. Check
  keyboard and pointer access in styled popups, worker wake-up, persistence
  and removal. Record store versions and distinguish document fixtures
  from checks on live websites.
- Check [on-demand scripts and toolbar icons](TESTING.md#on-demand-scripts-and-toolbar-icons).
  Verify `activeTab` requires user invocation, targets only the current top
  document and expires on navigation. Verify automatic scripts only reach
  matching documents and frames. Repeat with private Spaces, store pages
  and disabled extensions.
- Prompts answered in two tabs reach the frame that asked.
- Page fullscreen from a button, a video and an iframe.
- VoiceOver reading headings, links and form fields, and keyboard focus
  moving from the address field into the page and back.
- Load-error pages on a real timeout and with Wi-Fi off.
- Location: a one-time position, a watch stopping on navigation and tab
  close, and both kinds of denial, in a build signed for location.
- Bookmark import from real Safari, Chrome and Firefox exports, and
  reimporting an export into a clean profile.
- Pinned tabs and session restore; dropping a file on the window.
- Media seeking, buffering recovery, adaptive quality and A/V sync.
- Site data removal leaving unrelated sessions signed in.
- A fresh install and a Sparkle upgrade on both Mac architectures, and
  Gatekeeper with a notarized build once Developer ID is available.
- Linux and Windows: downloads, input and accessibility from the
  packages; the AUR packages; a `mailto:` link opening the mail app from a
  Windows build with ShellExecute, which replaced `explorer.exe` after the
  check below; a page reading `screen` as it loads on Wayland, with the
  first-monitor fallback. Checked on 18 December 2026 in an Ubuntu 26.10
  arm64 VM (X11 and Wayland) and a Windows 11 VM: launch and navigation,
  `screen.availHeight` leaving out the taskbar and the X11 panels, sites
  registering link handlers, and a `mailto:` link opening the mail app
  through the portal on Linux. Going back once showed a blank page until
  a reload, on X11, and did not happen again.

## 6. Maintenance

- **Dependencies held back.** LLVM 23 on Windows once it has an x64
  installer; glow 0.18 once `egui_glow` moves to it. Newer major versions of
  `windows` (0.101), x11rb (0.14) and base64 (0.23) are out and have not been
  tried.
- **Engine tests in CI.** "Test the engine build" is `continue-on-error`, so
  a failing test does not fail a build. Make it blocking once it is green.
  If the nightly is too slow to catch drift, try sccache's GitHub Actions
  backend for a clippy job or a self-hosted Mac runner.
- **Code structure.** Move the pure model actions out of
  `RunningApp::apply_action`; add UI coverage for sidebar drag-and-drop and
  moves between Spaces; rename `Palette` to say it is the resolved style,
  with its bindings, as one change (see [Theming](THEMING.md)).
- **Ideas.** Notes and downloads widgets for New Tab. Three- and
  four-finger swipes once the platform can tell them from system gestures.
