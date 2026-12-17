# Roadmap

What is left to build or verify, most pressing first. Finished work lives in
the [changelog](../CHANGELOG.md), not here: when an item is done, delete it
and describe it there. [PARITY.md](PARITY.md) records the current gaps
against Safari and Firefox, and [TESTING.md](TESTING.md) is the smoke
checklist.

Heion 0.2.6.6 is the baseline: macOS (Apple Silicon and Intel), Linux and
Windows builds from one release. For each item, record the Heion build, the
OS and architecture, and the Servo revisions from `servo-revisions.txt`.
Verify in packaged Heion. For a web compatibility issue, reproduce it in
servoshell with the same user agent and viewport, then add a small
regression fixture and run the affected
[Servo Web Platform Tests](https://book.servo.org/contributing/testing.html#web-platform-tests-testswpt).

## 1. Release 0.3.0: Linux stores

- [ ] **Snap Store.** Register the `heion` name, add the store credentials
  to the repository secrets, and run `snap-store.yml` from a release. Move
  to `core26` once GitHub has a 26.04 runner for destructive-mode builds.
- [ ] **Flathub.** The owner writes and submits the manifest: Flathub does
  not accept AI-written submissions. `scripts/flatpak/` is the local build.
- [ ] **AppImageHub.** Open the pull request from the `add-heion` branch of
  the `appimage.github.io` fork.
- [ ] **Release notes and metainfo** for 0.3.0, then release on all
  platforms with the latest Servo merged into the fork.

## 2. Logins and passwords

- [ ] **Fill a saved login when a sign-in field gets focus.** Today filling
  is on request (⌘⇧L) only. Needs an engine hook for focus on a password or
  username field, and a chooser when the host has more than one login.
- [ ] **Tell a turned-down form login from an accepted one.** A page that
  loads to say the password was wrong still gets the save offer. Skip the
  offer when the next page shows the same sign-in form again.
- [ ] **Fill and save in cross-origin frames.** Filling runs in the
  top-level document only.
- [ ] **Verify by hand:** a form login on a site that navigates, one that
  signs in with `fetch()`, a changed password (Update), a Private Space (no
  offer), rejected HTTP-auth credentials, cancellation, and Keychain,
  Secret Service and DPAPI persistence. On Windows, check that a login
  saved before the hashed file names still reads and moves.

## 3. Daily browsing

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
- [ ] **Display work area.** The screen geometry callback reports the whole
  display as its available area; report the area without the menu bar and
  Dock or taskbar.
- [ ] **Downloads: pause and resume across restarts**, and dragging a
  finished file out on Linux and Windows. Test servers with and without
  byte ranges, a failed write, cancellation and duplicate names.
- [ ] **Native notifications.** Deliver through the OS, reopen the right
  tab on activation, and show notification images.
- [ ] **Protocol handlers.** Ask before registering a page's handler for a
  scheme such as `mailto:`, check the scheme, and list handlers in
  Settings with a way to remove them.
- [ ] **Location on Linux and Windows.** macOS answers from Core Location;
  the others have no provider.
- [ ] **Per-site HTTP cache clearing**, and taking back a forgotten
  permission from a page already open. Both need engine APIs.
- [ ] **Find in cross-origin frames.** Needs an engine find API.

## 4. Larger engine work

- [ ] **Print and Save as PDF.** Servo lays out for the screen only, with no
  paged media, `@page` or print media queries.
- [ ] **Video and audio calls.** Origin-scoped camera and microphone
  prompts, a capture indicator, device switching and cleanup when the tab
  closes. Check one real call.
- [ ] **Media gaps.** Broader MSE coverage (workers, `ManagedMediaSource`,
  `changeType`, AV1), screen sharing and DRM. Record the Servo issue and a
  regression test for each.
- [ ] **Process isolation and private sessions per Space.** Separate
  browsing contexts and sandboxing on every platform; check that a private
  session cannot read the regular profile's data.
- [ ] **Developer tools.** Servo's DevTools server works with Firefox's
  `about:debugging`. An inspector inside Heion is still to be designed.
- [ ] **Extensions and sync.** Define the extension API surface and the sync
  data model before building either.

## 5. Verify by hand

Done in code, waiting on a manual check in packaged Heion:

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
- Linux and Windows: launch, navigation, downloads, input and
  accessibility from the packages; the Xvfb smoke test against the current
  window title; the AUR packages.

## 6. Maintenance

- **Licence files in every package.** The packages carry Heion's licence and
  the Noto Sans JP and Web Animations licences, but not the Phosphor (MIT),
  Sparkle (MIT), GStreamer or FFmpeg (LGPL-2.1) texts. Copy those and
  `THIRD_PARTY_NOTICES.md` into the macOS bundle, the Linux staging tree
  (and the RPM's `%license` list) and the Windows stage.
- **Dependencies held back.** Windows GStreamer stays at 1.22.8 while Servo
  pins it; LLVM 23 on Windows once it has an x64 installer; zbus 6 (a major
  API change); glow 0.18 once `egui_glow` moves to it.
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
