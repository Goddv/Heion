# Browser feature parity roadmap

Start with a daily-use browser on Apple Silicon and Intel Macs. Heion 0.1.3
is the baseline. Compare user workflows with Safari on the same macOS version
and use Firefox as a second reference for web compatibility when behavior
differs. [PARITY.md](PARITY.md) records current gaps.
[TESTING.md](TESTING.md) is the smoke checklist.

For each item, record the Heion build, macOS version, architecture, and exact
Servo revisions from `servo-revisions.txt`. Check an item off after its
acceptance checks pass in packaged Heion. For web compatibility issues,
reproduce with the same user-agent setting and viewport in servoshell,
then add a small regression fixture and run the affected
[Servo Web Platform Tests](https://book.servo.org/contributing/testing.html#web-platform-tests-testswpt).

## 1. Daily browsing on macOS

- [ ] **Improve web compatibility across sites.** Reduce failures to small
  fixtures and fix the shared DOM, CSS, JavaScript, or embedder behavior.
  Verify YouTube search results, GitHub repository lists and file pages,
  and text and navigation on reference and documentation sites. Use the
  [rendering checks](TESTING.md#page-rendering) at narrow and wide viewports.
  GitHub's repository list shows ellipses on long commit titles in the local
  Apple Silicon build with Servo `f4bc574b8089`.
  Track the [Servo layout change](https://github.com/servo/servo/pull/42394)
  for upstream support and remaining CSS Overflow cases.
  In Gmail, verify that long subjects and previews share a baseline and that
  clicking a message in a signed-in inbox opens the thread.
  On GitHub's signed-out homepage, the animated section below the hero
  renders as a black block with two black squares in Heion 0.2.0.
- [ ] **Run packaged-app smoke tests on both Mac architectures.** Use a
  disposable profile to check navigation, session restore, download
  Cancel and Retry, and progressive and adaptive playback. Run browser
  lint and tests as separate steps so each reports its own result. Verify
  a fresh install and a Sparkle upgrade from the previous public build,
  including profile continuity. Test Gatekeeper with the
  [notarized installer](PACKAGING.md#signing-and-notarizing-if-you-ever-want-to)
  when Developer ID credentials are available.
- [ ] **Attribute prompts to the requesting document.** Bind each prompt
  to its `WebView` and document, show the verified requesting origin,
  and dismiss it on navigation or tab close. Test a cross-origin iframe,
  simultaneous requests in separate tabs, and switching tabs before
  answering. Verify the decision reaches the original document.
- [ ] **Open links and files from macOS.** Handle a cold start and a
  running window. Open an HTTPS link from another app and open or drop a
  local HTML file with spaces and non-ASCII characters in its name.
- [ ] **Complete tab and crash recovery.** Reopen closed tabs with ⌘⇧T in
  their original Space and folder when these still exist. Retry a crashed tab
  with its original URL, including its path and query. Verify pinned tabs,
  session restore, and the unsaved-form prompt on tab and window close.
- [ ] **Implement page fullscreen.** Enter from a video and an iframe.
  Exit via Escape, switch or close the fullscreen tab, and restore the
  previous chrome and window state, including macOS fullscreen.
- [ ] **Connect web content to keyboard focus and VoiceOver.** Move from
  the address field into a page and back, follow links, navigate headings,
  and edit forms. On tab switch, verify that VoiceOver tracks the visible
  document and returns focus to the right place.
- [ ] **Show useful connection and load errors.** Wire Servo's failure
  reporting to the existing Heion error pages. Test offline, DNS, timeout,
  and certificate failures while preserving a site's own HTTP error page.
  Drive the connection indicator from the verified connection. Check that
  retry preserves the full URL and invalid certificates remain blocked.

## 2. Common browser workflows

- [ ] **Measure real-site compatibility.** In disposable profiles, exercise
  sign-in, docs, webmail, maps, media, and conferencing. Cover redirects,
  cross-origin sign-in, file upload, clipboard, IME, and keyboard navigation.
  Track each blocked flow with a reproducible URL or fixture, reference
  browser, and issue. Verify the entire flow after its fix.
- [ ] **Add find in page.** Open it with ⌘F, find text across frames, report
  match counts, and highlight matches. Verify next and previous shortcuts.
- [ ] **Add print and Save as PDF.** Verify print styles, usable page breaks
  in a multi-page document, and that the exported PDF opens in Preview.
- [ ] **Manage site data and permissions.** Inspect and clear cookies,
  storage, and cache for a single site and revoke its grants. First
  complete requesting-origin attribution. Check that unrelated sessions
  survive and that the cleared origin asks again.
- [ ] **Complete login and HTTP authentication.** Offer to save an HTTPS
  login after successful submission, require a user action to fill it,
  and support manual entry on an HTTP-auth challenge. Test rejected
  credentials, cancellation, cross-origin frames, and Keychain persistence.
- [ ] **Complete media playback and downloads.** Check seeking, buffering
  recovery, adaptive quality, and audio/video sync on representative sites.
  Add download pause and resume across restarts. Test servers with and
  without byte-range support, a failed write, cancellation, and duplicate
  filenames.
- [ ] **Support video and audio calls.** Ship origin-scoped camera and
  microphone prompts and capture indicators. Verify one real call, device
  switching, permission denial, and cleanup when the requesting tab closes.
- [ ] **Provide location with consent.** Connect Servo's geolocation delegate
  to a native provider. Verify site and OS denial, a one-time position,
  stopping a position watch, and cleanup on navigation.
- [ ] **Add a native menu and multiple windows.** Verify keyboard commands,
  moving tabs between windows, independent fullscreen, and multi-window
  recovery.
- [ ] **Add bookmark transfer.** Import and export bookmark HTML with nested
  folders and duplicate entries. Verify the result by reimporting it into a
  clean profile.
- [ ] **Integrate notifications and protocol handlers with macOS.** Reopen
  the correct tab from a system notification and preserve the in-window
  history. Ask before registering a web handler, verify the requested
  scheme, and provide a way to remove it.

## 3. Advanced capabilities

- [ ] **Private windows and process isolation.** Establish separate browser
  contexts and validate sandbox support on both Mac targets. Verify that a
  private session cannot read the regular profile's cookies, permissions,
  or storage, and leaves no tabs, history, favicons, or recovery state on disk.
- [ ] **Developer tools.** Connect a supported inspector to Servo and
  verify the console, element inspection, CSS editing, and network requests
  on a local fixture. Make the connection explicit and local by default.
- [ ] **Evaluate extensions, profiles, and sync.** Define the supported
  extension API surface, per-profile storage and permissions, and the sync
  data model before implementing them. Verify that installing an extension
  requires consent, profiles keep logins and site data separate, and sync
  handles conflicting edits and deletion.
- [ ] **Track remaining engine and media gaps.** Prioritize missing APIs
  against the blocked workflows they affect, including broader MSE coverage,
  screen sharing, and DRM playback. Record the Servo issue or dependency
  and a playback or API regression test for each supported case. Use
  [PARITY.md](PARITY.md#engine-integration) for the current engine inventory.
- [ ] **Revalidate Linux and Windows after the macOS baseline.** Exercise
  packaged launch, navigation, downloads, input, and accessibility before
  resuming the [paused workflows](../.github/paused-workflows/). Check the
  [Linux Xvfb smoke test](../scripts/smoke-linux-package.sh) against the current
  window title, test ANGLE and executable resources on Windows, and validate
  the AUR packaging path.

## Polish and maintenance

- **Choose each Space's colour.** Setup picks the first Space's colour and
  later Spaces take the next of five presets by position. Let any Space pick
  a preset or a custom colour from its context menu and from Settings, keep
  the choice when Spaces are reordered, and use it for the Space accent.
- **Animate more browser interactions.** Grow and collapse tab rows when
  tabs open and close, slide rows when tabs are reordered or moved between
  Spaces and folders, slide content when switching Spaces, morph the
  address pill into the command bar and back, and ease the pinned sidebar
  in and out. Follow Reduce Motion and the Settle time setting, and keep
  each animation short enough not to delay input.
- Make Settings search match individual options, not only card headings.
  Searching "forward" or "shadow" should find the toolbar and frame
  switches.
- Keep the app icon legible at small sizes. In light appearance the H's
  crossbar fades out in the New Tab header and on the About page, so the
  mark reads as two bars.
- Stop a push to `main` and a release tag on the same commit from building
  twice. The preview build takes the Apple Silicon runner, and the release
  job waits until it is free.
- Fix the 13 clippy warnings in the app and enforce `-D warnings` for the
  app in CI. Remove unused translation messages such as
  `newtab-add-a-city-in-settings-layout`.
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
