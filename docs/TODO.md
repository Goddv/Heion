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
- [ ] **Attribute prompts to the requesting document.** Done: every
  prompt belongs to the tab that raised it and shows only over that tab;
  permission requests queue per tab instead of the second being denied;
  a tab's page dialogs and permission requests go when it starts a new
  page, and all its prompts go when it closes. The Heion fork tells
  Heion the requesting document's origin, so a frame is named as itself
  with the page around it. Download offers, sign-in challenges and
  leave-page prompts queue per tab as well, so a prompt in one tab no
  longer cancels another tab's, and a sign-in prompt goes when its tab
  starts loading another page. Left: answer prompts by hand in two tabs
  and check the decision reaches the frame that asked.
- [x] **Open links and files from macOS.** Heion takes the `GURL` and
  `odoc` Apple Events from launch on, so links and HTML files open in new
  tabs on a cold start and in a running window, and a file dropped on the
  window opens too. Verified with a file named with spaces, ü and 日本 and
  with a link, cold and running. Dropping a file is not verified by hand.
- [ ] **Complete tab and crash recovery.** Done: ⌘⇧T reopens the last 25
  closed tabs in their original Space, folder and position when these still
  exist, and a crashed tab retries its original URL, path and query
  included. Left: the unsaved-form prompt on tab and window close needs the
  engine to run `beforeunload` before a `WebView` is dropped, which Servo
  cannot do yet; then verify pinned tabs and session restore by hand.
- [ ] **Implement page fullscreen.** Done in code: a page's fullscreen
  request takes the window into macOS fullscreen (unless it already was)
  and hides the chrome; Escape, switching or closing the tab, and leaving
  macOS fullscreen take the page out and put the window back as it was. A
  page dialog brings the chrome back over the page. Left: verify by hand
  from a button, a video and an iframe; requests need a real click.
- [ ] **Connect web content to keyboard focus and VoiceOver.** Done in
  code: while an assistive technology is listening, the active tab's page
  builds Servo's AccessKit tree, grafted into Heion's over the page, and
  every other tab's is switched off, so VoiceOver reads the document on
  screen and follows tab switches. Actions on page nodes go to the engine.
  Left: verify with VoiceOver (headings, links, form fields) and move
  keyboard focus from the address field into the page and back.
- [ ] **Show useful connection and load errors.** Done: the Heion fork
  reports why a top-level load failed, and Heion shows its offline, no such
  site, can't reach and certificate pages over the tab, keeping the tab's
  history. Retry loads the full URL, a site's own HTTP error page is left
  alone, and invalid certificates stay blocked. Still to do: drive the
  connection indicator from the verified connection rather than the scheme,
  and check a real timeout and Wi-Fi turned off in packaged Heion.

## 2. Common browser workflows

- [ ] **Measure real-site compatibility.** In disposable profiles, exercise
  sign-in, docs, webmail, maps, media, and conferencing. Cover redirects,
  cross-origin sign-in, file upload, clipboard, IME, and keyboard navigation.
  Track each blocked flow with a reproducible URL or fixture, reference
  browser, and issue. Verify the entire flow after its fix.
- [ ] **Finish find in page.** ⌘F, ⌘G and ⌘⇧G, match counts, same-origin
  frames, scrolling to the current match, and highlighting every match in
  the Space's colour work, and so do Match case and Whole words toggles.
  Still to do: search cross-origin frames, which needs an engine find API.
- [ ] **Add print and Save as PDF.** Verify print styles, usable page breaks
  in a multi-page document, and that the exported PDF opens in Preview.
  Blocked on the engine: Servo lays pages out for the screen only, with no
  paged media, `@page` or print media queries, so this needs a paged
  layout mode in Servo before Heion can offer either.
- [ ] **Manage site data and permissions.** Done: Privacy settings list
  the sites keeping cookies or web storage, and remove one site's data
  without touching the others. Answers to notification, location, camera
  and microphone prompts are kept per origin in the profile's
  `site-permissions.json`, listed in Privacy settings and the connection
  popover, and can be forgotten from either. Left: the HTTP cache per site,
  which Servo has no API for; and taking a forgotten answer back from a
  page already open, which keeps it until it reloads because Servo holds
  it for the document. Check by hand that unrelated sessions survive.
- [ ] **Complete login and HTTP authentication.** Done: an HTTP-auth
  challenge with no saved login asks for a username and password, warning
  when the site is plain HTTP, and once an HTTPS page loads without asking
  again Heion offers to save what was typed. A rejected login is never
  offered, and a saved one is only sent after the user agrees. Still to do:
  offer to save a login submitted through a page's own form, which needs
  an engine hook for form submission. Test rejected credentials,
  cancellation, and Keychain persistence by hand.
- [ ] **Complete media playback and downloads.** Check seeking, buffering
  recovery, adaptive quality, and audio/video sync on representative sites.
  Add download pause and resume across restarts (the list of finished
  downloads already survives a restart, and macOS can drag a finished file
  out; Linux and Windows drag-out is left). Test servers with and
  without byte-range support, a failed write, cancellation, and duplicate
  filenames.
- [ ] **Support video and audio calls.** Ship origin-scoped camera and
  microphone prompts and capture indicators. Verify one real call, device
  switching, permission denial, and cleanup when the requesting tab closes.
- [ ] **Provide location with consent.** Done in code: on macOS, Heion
  answers `navigator.geolocation` from Core Location once the page's
  permission prompt is allowed. Core Location runs only while a page waits
  for a position or watches one, macOS's own consent is asked the first
  time, and turning Location Services off for Heion reaches the page as a
  denial. Left: verify by hand a one-time position, a watch that stops on
  navigation and tab close, and both denials, in a build signed for
  location.
- [ ] **Add a native menu and multiple windows.** The macOS menu bar is
  done in code (`src/macos_menu.rs`): App, File, Edit, View, History,
  Spaces and Window menus run the same actions as the shortcuts, Edit
  reaches the page or the focused chrome field, and the menu shows each
  shortcut without taking the keystroke (only ⌘H, ⌥⌘H and ⌘M go to
  AppKit). Left: multiple windows, moving tabs between windows,
  independent fullscreen, and multi-window recovery.
- [ ] **Add bookmark transfer.** Done in code: Settings → Sidebar &
  Window → Bookmarks imports and exports the Netscape bookmark HTML other
  browsers use. An import adds bookmarks as tabs in folders in the active Space,
  naming nested folders by their path, and skips duplicates and
  non-web addresses; an export holds the favourites and each Space's
  pinned tabs and folders, marked so a reimport restores the same Spaces
  and favourites. Unit tests cover a Chrome-style file with nested and
  empty folders and duplicates, and a round trip into a clean profile.
  Left: import real Safari, Chrome and Firefox exports in packaged Heion,
  and reimport an export into a clean profile by hand.
- [ ] **Integrate notifications and protocol handlers with macOS.** Reopen
  the correct tab from a system notification and preserve the in-window
  history. Ask before registering a web handler, verify the requested
  scheme, and provide a way to remove it.

## 3. Advanced capabilities

- [ ] **Private windows and process isolation.** Private Spaces are done:
  separate in-memory cookies, cache and storage through Servo's private
  threads, nothing written to history, session, icons, closed tabs or
  permissions, and cleared when the last one closes. Left: separate
  private sessions per Space, and process isolation. Establish separate browser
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
  adding [`windows.yml`](../.github/workflows/windows.yml) to the release. Check the
  [Linux Xvfb smoke test](../scripts/smoke-linux-package.sh) against the current
  window title, test ANGLE and executable resources on Windows, and validate
  the AUR packaging path.

## Polish and maintenance

- Hardening pass, phase 1 (December 2026). Done: `zervo://` addresses are
  internal everywhere (history, trouble pages, the address bar); prompts
  queue per tab; saved sites normalise through the URL parser; ⌘⇧L fills
  only a login for the same host; password export goes through the save
  dialog; the macOS keychain never sees a secret in its arguments; the
  address bar takes local servers and ports as `http://` and numbers as
  searches; ⌘Y, ⌘D, ⌘[ ⌘], ⌃Tab, ⌘1–⌘9 and chrome-side zoom are bound, and
  app shortcuts work while a chrome text field has focus; media widgets
  forget a closed, crashed or sleeping tab; a live resize asks for frames
  instead of drawing each event; the loading strip stops sweeping in the
  background and with motion off; heion-core's HTTPS client sends the port
  and IPv6 brackets in `Host` and refuses NAT64, Teredo, 6to4 of private
  addresses, documentation, discard and IPv4-compatible IPv6. On Windows,
  secrets and DPAPI blobs reach PowerShell on stdin rather than in its
  script, and secret files are named by hash, so two logins can no longer
  share one. Left: walking the new [TESTING.md](TESTING.md) checks by hand,
  and on Windows: save, read back and delete a login, and check that one
  saved before this change still reads and moves to its new file.

- Hardening pass, phase 2 (December 2026). Done: the command bar ranks the
  whole history by host match and frecency, keeps that answer until the
  query or history changes, and its `>` list covers navigation, find,
  fill, pin, reopen, idle tabs, duplicates, clearing data and bookmarks;
  the lock's certificate panel keeps at most 64 answers for 30 minutes,
  forgets them with browsing data, never handshakes with a private or
  loopback address, reads every attribute of a name and decodes wide
  ASN.1 strings; local servers, files and Heion pages get their own
  badge and panel text. The locale test the plan asked for already
  existed (`catalogues_keep_english_ids_and_variables`). Left: the
  certificate panel should show the engine's own verified connection once
  Servo exposes it.
- Dead code (December 2026). Removed the preset picker that only Windows
  still drew: setup's Look step, the Appearance page's preset row and its
  "This arrangement" tools (reset, copy as material or JSON, saved looks),
  plus 30 locale keys no code read and `page_ground`/`page_veil`. Presets
  stay as the starting points defaults and migrations use. A saved
  `"saved"` list in an old `settings.json` is ignored on load.
- Windows Appearance (December 2026). Removed the Material section, the
  specimen and the extra page frames that only Windows still drew, so its
  Settings match macOS and Linux. On Linux and Windows a saved appearance
  keeps its frame, gap, ground, accent and motion; everything an older page
  set beyond those returns to the shipped Heion on load, as macOS already did.
- Engine checks (December 2026). Pull requests check only `heion-core`:
  caching the engine's `target/` does not fit, as its build scripts'
  output alone is about 15 GB, past GitHub's 10 GB cache for the whole
  repository. Done: `nightly.yml` runs the macOS build with `checks` each
  night `main` has moved. Left, if nightly is too slow to catch drift:
  sccache's GitHub Actions backend for a `cargo clippy` job, or a
  self-hosted Mac runner keeping one warm `target/`. "Test the engine
  build" is still `continue-on-error`, so a failing test does not fail a
  build.

- Rename `Palette` to reflect its role as the resolved style, together
  with the `palette` bindings that hold it, as one mechanical change. See
  [Theming](THEMING.md).
- Hardening phase 2.3 (December 2026). Done: `src/ui/mod.rs` (5,145 lines
  to 869), `settings_page.rs` (3,348 to 1,034) and `main.rs` (4,386 to
  512) split into one module per part, with the code moved unchanged;
  `TabId` and `DownloadId` are newtypes; the lock panel, "Open folder",
  the Space switch and the Tabs page's memory figure no longer start
  threads, read clocks or make system calls from `src/ui/`. The profiles
  and their photos are read by the app and handed to the chrome, which
  saves, erases and clears photos through actions. Left: pure model
  actions still live in `RunningApp::apply_action`, and there is no UI
  coverage for sidebar drag-and-drop or cross-Space moves.
- Consider a notes widget and a downloads widget for New Tab. Revisit
  three- and four-finger swipes only when the platform can distinguish them
  from configured system gestures.
