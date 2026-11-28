# Browser roadmap

The first milestone is a daily-use browser on Apple Silicon and Intel Macs.
A user should be able to install and update Heion, open links from other apps,
recover their Spaces and tabs after an interruption, use common sites with a
keyboard or VoiceOver, and understand what happened when a page fails.
[PARITY.md](PARITY.md) records the gaps in the current source.
[TESTING.md](TESTING.md) is the starting point for verifying a build.

Nothing here is assigned. If you want to take an item, coordinate in an issue
first.

## Next

1. **Improve web rendering compatibility.** Start with YouTube and GitHub
   and use the [rendering checklist](TESTING.md#page-rendering) to compare
   each affected page with a reference browser at the same viewport width.
   Reproduce engine failures in servoshell at the recorded Servo revision.
   Add a minimized regression fixture for each fix so later engine updates
   can be tested against it.
   The signed-out YouTube search for `servo browser engine` is a starting
   point. Servo creates the result elements, but the results container keeps
   its `hidden` attribute when `hideContents` is absent. Clearing the attribute
   in the test reveals the results. With the same user agent, a traced binding
   assigned the sanitizer fallback `zClosurez` in Servo and `undefined` in
   WebKit. Isolate the condition that selects the fallback.
2. **Tie page prompts to the requesting tab.** In
   [`AppState::request_permission`](../src/app.rs), Heion names the requesting
   view's top-level host. Bind each prompt to its requester in
   [`Controls`](../src/controls.rs), handle tab switches and navigation, and
   dismiss requests when their page goes away.
   Check which callbacks carry the requesting origin, including for iframes,
   before persisting grants. Cover background-tab requests and concurrent
   requests in a regression test.
3. **Exercise the installed macOS builds.** Keep the [fast core
   checks](../.github/workflows/check.yml) and make browser lint and tests
   report failures independently in the [macOS
   workflow](../.github/workflows/macos.yml). Add a packaged-app smoke test
   with a disposable profile and local fixtures for navigation, tab restore,
   downloads (including Cancel and Retry), and progressive and adaptive media.
   Verify the installed app and Sparkle update paths on both architectures.
   Use the existing [Developer ID and notarization
   path](PACKAGING.md#signing-and-notarizing-if-you-ever-want-to) when signing
   credentials are available, and verify a clean download opens through
   Gatekeeper.
4. **Implement page fullscreen.** Use Servo's fullscreen callback and
   `WebView::exit_fullscreen` to update the winit window and restore previous
   chrome and window state. Test entry from a video and an iframe, Escape,
   switching or closing the fullscreen tab, and returning to a window that
   was already fullscreen.
5. **Open links and files from macOS.** The bundle registers HTTP(S) and HTML
   types, and [startup](../src/main.rs) handles a command-line URL. Wire OS
   open events for both cold start and a running app. Test opening a link from
   another app and opening or dropping a local HTML file with spaces or
   non-ASCII characters in its name. Keep browser-scheme registration
   (`navigator.registerProtocolHandler`) as a separate follow-up with
   user consent and removal controls.
6. **Make web content reachable with VoiceOver.** Use Servo's tree updates,
   accessibility activation, and action forwarding with Heion's AccessKit
   chrome. Test moving focus from the address field into a page and back,
   reading headings, following links, and editing forms. Verify switching
   tabs drops the previous page from the accessible tree.

## Then

- **Recover from everyday mistakes.** Add ⌘⇧T to reopen a closed tab in its
  Space and folder where possible. Improve crash recovery so Retry keeps the
  original URL, including its path and query. Test pinned tabs and check that
  closing a tab or window respects a page's unsaved-form prompt.
- **Make site data manageable.** Build a per-site view for cookies and storage
  from Servo's site-data manager. Add cache clearing through the network
  manager and a way to inspect and revoke origin-scoped permissions after
  permission attribution is reliable. Confirm that clearing one site leaves
  unrelated sessions intact.
- **Show connection status and complete HTTP authentication.** The address
  badge currently reads the URL scheme. Drive secure and failed connection
  indicators from engine state as it becomes available. On a secure HTTP auth
  challenge, offer manual credential entry when no saved login matches.
- **Check real browsing workflows.** Record pass/fail by build and
  architecture for representative sign-in, docs, webmail, maps, media and
  conferencing flows. Use local fixtures for repeatable regressions and file
  engine failures against the tested Servo revision. Include keyboard and
  IME input, redirects, file uploads, and cross-origin sign-in.
- **Round out the desktop experience.** Add bookmark import/export, a native
  menu and multiple windows once window and tab ownership are explicit. Plan
  system notifications with activation back to the requesting tab and
  correct attribution. Keep the in-window notification history.
- **Validate isolated browsing.** Heion uses one persistent profile. Check
  whether a public Servo API can create a top-level private context and
  measure process isolation and sandbox support on both Mac architectures.
  Before shipping a private window, test separation of cookies, storage and
  permissions and verify that private history, tabs, favicons and recovery
  state stay off disk.
- **Revisit Linux and Windows after the Mac baseline.** The release workflows
  are [paused](../.github/paused-workflows/). Verify launch and navigation from
  packaged builds, using the [Linux Xvfb
  smoke test](../scripts/smoke-linux-package.sh) after checking its legacy
  window-title match. Exercise ANGLE on Windows.
  Check downloads, input and accessibility on each platform before resuming
  releases. Windows executable icon and `longPathAware` resources and manual
  AUR publication belong to that effort.

## Engine work and larger projects

- **Find in page and actionable load errors.** The current Servo baseline
  exposes no find API or typed top-level network and certificate failure
  callback. Find needs highlights and next/previous across frames. Load errors
  need to feed Heion's existing native error pages without replacing normal
  HTTP error responses. See [Parity](PARITY.md#engine-integration).
- **Location and calls.** Servo has a geolocation delegate that Heion can
  connect to a native location provider once permission attribution works.
  Camera and microphone need more engine work for consent and capture
  lifecycle before enabling the WebRTC preference in a general release.
- **Media and transfer follow-through.** The `media-source` build adds
  adaptive playback. Test seeking, refill and quality changes across sites
  and architectures. DRM playback, broader MSE coverage and resumable
  downloads need separate work. See [Media and downloads](PARITY.md#media-and-downloads).
- **Login capture, printing and devtools.** Investigate a reliable
  form-submission hook for saving logins and a usable page-to-print/PDF path.
  Connect Servo's devtools server to a developer workflow before building an
  integrated inspector. Sync, multiple persistent profiles and extensions
  are future product decisions.

## Polish and maintenance

- Let named Appearance presets define their light and dark base colours.
  Apply semantic corner tiers consistently and rename `Palette` to reflect
  its role as the resolved style. See [Theming](THEMING.md).
- Add UI coverage for sidebar drag-and-drop and cross-Space moves before
  splitting [`src/ui/mod.rs`](../src/ui/mod.rs). Move pure model actions out
  of `RunningApp::apply_action` and give tab and download IDs distinct types.
- Fix the display work area reported to pages so `screen.availWidth` and
  `screen.availHeight` account for platform chrome.
- Consider a notes widget and a downloads widget for New Tab. Revisit
  three- and four-finger swipes only when the platform can distinguish them
  from configured system gestures.
