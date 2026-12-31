# Smoke checklist

After an engine bump or a chrome change, walk this list. For a packaged build,
record the Heion version or commit, the OS and architecture, features, and
the Servo revisions from the release. Use a disposable profile for tests that
clear site data or terminate the app.
[TODO.md](TODO.md) tracks automated coverage and pending features.

Keep New Tab, Settings, Updates and a regular web page open in separate
tabs of one window. Switch between them as settings change. Restart for
persistence, migration, update and startup checks.
Record the display server and renderer from **About & Updates** where
available. See [platform validation](PARITY.md#platform-validation) for
which paths still need physical hardware.

## Keyboard and tab memory

On macOS, run [the local benchmark](PERFORMANCE.md) on both packages.
Keep the screen scale and build features the same across runs.

- [ ] In both themes try a light, dark and saturated Space accent. Traverse
      the sidebar in both directions. Each stop has a visible indicator.
      Resize the handle with arrows, switch tabs and check the new width.
      Repeat on the Split View divider in both orientations. Double-click
      to reset. Check the Mac title bar and empty wallpaper take no stops.
- [ ] Open the Space picker and use the address shortcut. The picker closes.
      Select Search, Open tabs and Actions. Read each label against its fill.
      Check focus on a selected tool and on a filled action in Updates.
- [ ] Move and resize a widget with arrow keys at the edge of the grid.
      Reposition a cropped picture. A picture that fits needs no crop stop.
- [ ] Open a dozen local pages, check titles after redirects, pushState
      and changes to document.title, then close them. Repeat within one
      tab with location.replace. Record resident memory, physical footprint
      and navigation times after 13 seconds idle. Repeat with Back history
      intact and check form values on Back. Use identical profiles and builds.
- [ ] In Tab Management, sleep background tabs during playback and loading.
      Check both split panes, pins, loading pages and media stay live.
      Select a sleeping page and confirm that it reloads at its saved URL.
      Repeat after moving a tab to another Space.

## Chrome
- [ ] In Settings, alternate between General and About & Updates, then
      reverse direction mid-slide. The selected row and outline stay together.
      Arrow keys move the selection. Tab moves focus independently. Repeat
      with Reduce Motion enabled and check that each change is immediate.
- [ ] Check the sidebar with and without the toolbar above the page.
      Navigation aligns with the window buttons even in a profile that
      previously disabled alignment. Narrow the sidebar and verify that
      the buttons move below the window controls before they overlap.
- [ ] Sidebar toggle collapses and restores; with autohide on, pushing the
      pointer to the left edge reveals it.
- [ ] Tabs: open (⌘T), close (⌘W), reopen (⌘⇧T) into its Space and folder, switch, right-click → Pin as Essential.
- [ ] Press ⇧⌘A (Ctrl+Shift+A elsewhere). Search for an open tab by
      title, address or Space. Use the arrow keys to reach a match below
      the first screen and press Return. The existing tab should open.
      Check Escape, duplicate addresses and separate regular and private results.
- [ ] Workspaces: create, switch, tab counts update.
- [ ] Address bar: ⌘L focuses; a URL navigates; a phrase searches.
- [ ] Address bar: `localhost:8000`, `[::1]:8000` and `devbox:8080` open over
      `http://`; `example.com` opens over `https://`; `3.14` and `me@example.com`
      search; `~/Desktop/a file.html` opens the file; `zervo://settings` opens
      Settings.
- [ ] Visit an HTTPS site twice. Type the first letters of its host. Check
      that only the suffix is selected. Backspace removes the suffix. Type
      more letters to replace it. Return opens the site root, Down then
      Return searches for the typed prefix, and ⌘Return opens a new tab.
      Check a pasted address, an IME composition and a command beginning
      with `>` for unwanted completion.
- [ ] Load a slow page. Stop it with the sidebar, ⌘. or Escape. Check that
      Escape in a page dialog still dismisses that dialog. In Split View
      only the focused pane should stop. Switch tabs with ⇧⌘[ and ⇧⌘].
- [ ] In a disposable profile only, truncate `spaces.json` while Heion is
      closed. Relaunch twice and verify a recovery copy holds the exact
      damaged bytes. An existing recovery copy must remain intact.
- [ ] Shortcuts: ⌘Y (Control-H elsewhere) opens History, ⌘D adds or removes
      the page from favourites, ⌘[ and ⌘] go back and forward, ⌃Tab and ⌃⇧Tab
      step through the Space's tabs in sidebar order (pins, open folders,
      loose tabs) and wrap round, ⌘1 to ⌘8 pick that tab and ⌘9 the last.
- [ ] Shortcuts with a chrome text field focused — the Settings search, the
      History search, the find bar, the address field: ⌘W, ⌘T, ⌘⇧T, ⌘L, ⌘S,
      ⌘,, ⌘Y and ⌘Q still work, and ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z and ⌘← still edit the
      field. With the address field focused on a web page, ⌘+, ⌘- and ⌘0 zoom
      the page, not the chrome.
- [ ] Zoom a site, open it in a second tab, quit and start again: it has the
      same zoom each time, and another site in the same tab is at 100%. In a
      private Space the change goes with the Space.
- [ ] ⌘-click (Control elsewhere) or middle-click a link: a new tab, and the
      page in front stays. The same from the right-click menu. With Shift the
      new tab comes to the front, as it does for a link that asks for a new
      window by itself.
- [ ] The mouse's Back and Forward buttons go back and forward, over the page
      and over the sidebar. A middle click on a tab closes it.
- [ ] Use ⌘L or Ctrl+L twice and type over the selection. Press Escape to
      restore the page address. Press Enter on an empty new-tab field.
- [ ] Shrink the window to its minimum size. Keep the address field clear of
      both button groups. Widen the window again and check that the saved
      field width returns.
- [ ] In a short window, the New Tab search pill stays accessible in the
      page.
- [ ] Switch between automatic, light and dark themes. Check the title bar
      and a page using `prefers-color-scheme`. Change the accent, then
      verify the selected controls and Fjord aurora follow it while Apple
      aerials keep their original colours.

## Settings in Heion 0.3

Use the [Settings guide](SETTINGS.md) and a disposable profile. Use Ctrl in
place of ⌘ for these shortcuts on Windows and Linux.

- [ ] Open Settings with ⌘, and visit all nine categories. Resize from a
      wide window to a narrow one, then a short one. The menu replaces the
      list and the selected category stays reachable. On a long page,
      check the group links and their **In this section** menu when the
      links no longer fit. Reach the first and last controls by keyboard.
- [ ] Press ⌘F. In English, search for `idle tabs`, `download folder`,
      `camera` and `edge to edge`. Open a result with the pointer and with
      ↑, ↓ and Enter. Check the intended control is visible. Use **Back to
      results** and check the same search is there. Try an unmatched query,
      clear it and repeat in another interface language with local terms.
- [ ] Give a test profile, login and bookmarked site distinct made-up names.
      Check none appears as a result in Find in Settings. Search for the
      login in **Passwords** and check that its site and username appear.
- [ ] Keep a search in one Space and navigate through Settings in another.
      Go back and forward, then switch Spaces. Check that the selected
      category, search and scroll position belong to the correct tab.
- [ ] Open `heion://settings/downloads` and `heion://settings/history` from
      the address bar. Check the saving preferences and history controls
      respectively. Compare with `heion://downloads` and `heion://history`.
- [ ] In **Privacy & Data**, start clearing history. Check that the
      confirmation identifies the profile and focuses Cancel. Cancel,
      verify the visits remain and repeat from the History page. Confirm
      once and check that only this profile’s history clears. Saved logins
      and cookies stay.
- [ ] Use **Home & New Tab** to choose a homepage and then the Heion page.
      Change the backdrop. Open a new tab and check the result. Disable
      motion in **Appearance**, then check the wallpaper controls explain
      why animation is paused. Restore motion and test after restarting.
- [ ] Change a Space colour with **Use the active Space’s accent colour**
      enabled. Check focus, hover and selected states in both themes.
      Sliders, switches and segmented controls should keep their positions
      as values change. Repeat with a long translated label.

## Servo integration

- [ ] Open a page that shows `screen.availWidth` × `screen.availHeight` next
      to `screen.width` × `screen.height`. The available height is smaller
      by the menu bar and Dock on macOS, the taskbar on Windows and the top
      bar or panels on X11 (run with `WAYLAND_DISPLAY` unset to check X11
      under a Wayland desktop); on Wayland the two match.
- [ ] Follow a redirect to a page. The address bar shows the final URL.
- [ ] With `engine-downloads` enabled, save a redirected attachment and check
      its filename and contents. Return to the original tab and follow
      another link. Cancel an attachment and check that the original page
      stays open.
- [ ] Turn off Save files without asking where. Accept an attachment and
      cancel the folder chooser. Check for stray files and download entries.
      Try again and choose a different folder containing a file with the same
      name. The original must survive and the next download must ask again.
- [ ] Follow a same-origin link with a `download` attribute and check the
      suggested filename.
- [ ] Allow notifications from a test page. A notification with only a title
      and body appears in the window and in the notification tray. Clicking
      it shows the tab that raised it.
- [ ] On a long page, pull down at the top, hold until the indicator fills,
      then release. The page reloads once. Release immediately in a second
      attempt after reaching the distance threshold. Repeat partway down the
      page and with a short pull. None of these attempts should reload.
- [ ] On a Wikipedia article and a blog post, press ⇧⌘R (F9 elsewhere): the article
      alone, in the app's theme, with the book in the address pill lit.
      Press it again: the page as it was. On a page without prose a toast
      says there is no article.
- [ ] On https://httpbin.org/headers open the site panel and set Present as
      to Chrome: the page reloads and its User-Agent says Chrome; another
      site still says Firefox. Back to Automatic: Firefox again. After a
      restart the choice is kept.
- [ ] Report a Broken Site on a page with a query: a new tab opens a GitHub
      issue whose page line has no query, and nothing is sent.
- [ ] In Split View drag the handle between the panes: both pages reflow;
      neither goes under a fifth. Double-click it: even again. Right-click,
      Stacked: one above the other, and clicks, scrolling and the ring follow
      each pane. Swap Panes trades them. The sidebar badges show which half.
- [ ] `⇧⌘N`: a Space named Private with a lock. Sign in to a site there:
      the same site in another Space is signed out, and the other way round.
      Visit pages: History lists none of them. Quit and relaunch: the
      Private Space is gone. Close Private Space, open a new one: the
      sign-in is gone too.
- [ ] Open regular and private Spaces. Check suggestions, Undo in a reopened
      address field, tab previews, tab manager search and bulk actions in
      both. A popup belongs to its opener even after you switch Spaces.
- [ ] Finish one private download and start another on a slow connection.
      Close the last private Space. The completed file remains, the active
      transfer stops and neither entry appears in regular Downloads after
      a restart. A sleeping tab in the returning Space wakes up.
- [ ] Run Put Idle Tabs to Sleep with a split open. Both panes should still
      be live. Switch a video to fullscreen, exit and check the other pane
      comes back. Move the window between displays with different scales.
- [ ] File › Share… and Share… in a tab's menu: the macOS share menu
      opens under the address or the tab, and Messages or Mail receive the
      page's link. On Windows and Linux: "Link copied", and the clipboard
      holds the address.
- [ ] Rest the pointer on a tab for half a second: its card shows beside the
      sidebar, with a picture for a tab seen this session. Moving to the next
      tab shows its card at once. Pressing or dragging hides it.
- [ ] With two web tabs, press `⌘\`: the active tab on the left and the
      other on the right, the left ringed. Click the right pane: its tab is
      selected, the ring moves and the address bar follows. Scroll, click a
      link and pinch-zoom in each pane. Close one tab: the other fills the
      page. Press `⌘\` again: one page.
- [ ] (Apple silicon, Apple Intelligence on) In Quiet Mode on a long
      article, "Summarising on this Mac…" turns into three to five points.
      Turn off Summarise articles in General → Quiet Mode. The box disappears.
- [ ] Press ⌘⌥I (Control-Shift-I elsewhere): Settings opens on Websites
      → Developer tools. Turn on "Let Firefox inspect pages", restart and check the
      section says it listens on `localhost:6080`. In Firefox's
      `about:debugging`, add `localhost:6080` and connect: Heion asks first.
      Deny refuses the client; Allow lists Heion's tabs for inspection.

## Page rendering

- [ ] Serve this repository over loopback with `python3 -m http.server 8000 --bind 127.0.0.1`.
      In a GStreamer build, open
      [the web API fixture](http://127.0.0.1:8000/tests/rendering/web-apis.html).
      Verify that a service worker becomes ready, web locks queue and share,
      and the page has no device access. The Cache Storage check reads a
      saved response twice, distinguishes two similar cache names and checks
      that a duplicate request rejects the entire batch without replacing
      the old response. The WebRTC offer must contain an application
      media section and a DTLS fingerprint.
- [ ] On a machine with WebGPU, open [the embedded previews test](http://127.0.0.1:8000/tests/rendering/webgpu-previews.html).
      Expect a pass after a regular frame and two sandboxed frames close
      and the parent page requests an adapter again. Reload and verify
      that the page still works.
- [ ] Open [the local WebRTC test](http://127.0.0.1:8000/tests/webrtc-loopback.html)
      in another tab. Expect a pass after rejecting an empty description,
      exchanging an offer and answer, checking the label and channel options,
      sending a greeting immediately in the incoming channel handler and
      exchanging text and binary data. The same peers open and close three
      channels, one at a time. Check that each side fires open and close
      exactly once per channel. Only the remote side gets a closing event.
      A fourth channel closes before opening. Only loopback UDP candidates
      should appear. No camera, microphone or third-party server is needed.
      On disposable Linux and Windows runners, dispatch the package workflows
      with `preview=true` to run this test in the staged browser.
- [ ] With two interfaces, check a controlled STUN or TURN server with
      and without a VPN. Verify that gathering uses only the default
      route for each available IP family, including before granting
      permission. Check that offline operation still supports local calls.
- [ ] From the checkout run `python3 scripts/smoke-webrtc-call.py /path/to/Heion`
      with a packaged executable on macOS or Linux. Windows uses a disposable
      hosted runner. Both processes must receive audio and video, advance
      both clocks and stop capture. The caller attaches the first remote
      track immediately. The answerer waits 700 ms so the decoder starts
      before the player. The two synthetic microphones request 48 and
      44.1 kHz. Both must keep their requested rate while sending Opus.
      Add `--turn-port 34987` with a loopback-only coturn server using the
      test account `test` and password `testpass` to require relay candidates.
      With an audio output available, add `--web-audio` to check the
      microphone meter at 44.1 and 48 kHz. After the track stops, the meter
      must read silence and the audio clock must continue to advance.
- [ ] On Linux, try the [portable packages](PACKAGING.md#media-source-extensions)
      on a host with only OpenSSL 4 by default. Check the Debian package's
      runtime dependencies. Run a relayed call using the AppImage, then
      repeat using the tarball with its required system libraries.
      Verify that each side receives sound and a moving picture. A connected
      status alone can hide a missing NSS module. Hang up while the other
      side is still starting its camera, then call again in the same tab.
- [ ] On **each** physical device run `python3 -m http.server 8000 --bind 127.0.0.1 --directory tests`
      and open [Test a call](http://127.0.0.1:8000/webrtc-devices.html) in Heion.
      This [standalone page](../tests/webrtc-devices.html) needs only a
      local web server and your own TURN service. Use short-lived test
      credentials. Start a call on one device, answer on the other and
      exchange the two messages privately. Never post call details in a bug report.
      Check both directions on separate networks with echo cancellation
      on and off, mute, camera pause and hang-up. Compare with an actual
      HTTPS calling site. Try denial and Allow once for both permissions.
      Switch tabs and Spaces. Stop from the tab indicator, reload, unplug
      and close the tab. System device indicators must clear after last use.
- [ ] With synthetic inputs and a saved grant on loopback, start camera
      and microphone in a head script. Hold back the body until both are
      live. Check that the device indicator stays visible when the page
      appears and disappears after both tracks stop.
- [ ] In light and dark windows, set the window accent independently of
      the Space. Start the microphone, then the camera. One button beside
      the shield should show both icons in contrast with the Space colour.
      Try bright and dark Spaces, compact zoom and a narrow sidebar. With
      Tab and Enter, open the list, stop sharing and check both tracks end.
      Repeat with the pointer. Check that a saved grant alone shows no device.
- [ ] When testing the published 0.3.1 build, try Tab memory, Camera & mic
      and Protection in Updates. Check they leave permissions and settings
      unchanged. For 0.3.2, use the [current preview checks](#updates-and-release-preview).
- [ ] With Reduce Motion on, switch tabs and check the marker jumps directly.
- [ ] In both address bar layouts, activate the shield beside the connection
      icon with a pointer and a keyboard. Click a page, then press F6, Tab
      and Enter. Check focus returns to the shield after Escape. Try F6
      with a menu open or a Settings text field active and check it leaves
      them alone. In Updates expect Ads & trackers
      in Settings. On a site check the host, count, switch and reload.
      Escape should dismiss the panel. Switch tabs and check the exception
      stays with its host. The connection icon still opens site information.
      A private Space must show no counts or editable exceptions.
- [ ] In Websites check blocking, a per-site exception, counts and reset.
      Reload after each change. Exercise both direct and redirected ad
      requests, ordinary content and a hidden placeholder. Private Spaces
      must ignore exceptions and leave counts unchanged. Import a
      [sample extension](EXTENSIONS.md), review its sites and verify that
      enabling it affects only matching regular tabs after a reload.

- [ ] In a GStreamer build, open [initial video duration](http://127.0.0.1:8000/tests/rendering/video-duration.html).
      All nine clips should report two seconds at the first metadata event
      and just one duration change each.
- [ ] Open [the responsive card fixture](../tests/rendering/aspect-ratio.html)
      in Heion. Expect `PASS` and two matching boxes in each row.
- [ ] Open [the legacy document collection fixture](../tests/rendering/legacy-document-collection.html).
      Expect `PASS` and a visible panel. The test exercises the JavaScript
      behavior sites rely on when passing unset values through compatibility guards.
- [ ] Open [the text overflow fixture](http://127.0.0.1:8000/tests/rendering/text-overflow-ellipsis.html)
      and compare it with [its reference](http://127.0.0.1:8000/tests/rendering/text-overflow-ellipsis.html?reference).
      Expect `PASS` and matching left-to-right and right-to-left ellipses.
- [ ] Open [the mask image fixture](../tests/rendering/mask-image.html).
      Each masked shape on the left matches its reference on the right: a
      tick, a small centred tick and a disc, never a solid square. The three
      `auto` rows show a tick as tall as its box, not a tiny one.
- [ ] Open [the gradient text fixture](../tests/rendering/gradient-text.html).
      The green text on the left matches the text on the right, and the colours
      below appear only inside the letters, also while they move and fade.
- [ ] Open [the numbered lists fixture](../tests/rendering/numbered-lists.html).
      In every group the numbers on the left match those written on the right,
      also in the last four, which the page's script changes after the first
      paint.
- [ ] Open [the `:has()` fixture](../tests/rendering/has-selector.html).
      Every box is green and says PASS, including the rows the page's script
      changes after the first paint.
- [ ] In a GStreamer build with `media-source`, open
      [the media source fixture](../tests/rendering/media-source.html).
      Expect 27 named PASS lines. Check metadata before media data arrives
      and a compatible H.264 `changeType()` between clips. The first duration change and the
      initial metadata must both report the page's 60-second duration.
      Cancelling the first fragment should keep
      the track ready for a later fragment. Test paused seeks and switching
      direction while buffering. A backward seek to 5.1 seconds should wait for
      the missing fragment, then play past 5.7 seconds. Check signed offsets,
      unstated duration, sequence mode, edit lists, replacement and the
      append window. Playback should resume after a gap, rapid seeks and
      an append after the end. The last five checks
      close and reopen an active stream, start appended video within 0.7
      seconds, close a stream without holding up the page and close it while
      it starts, jumps or gets broken data. A page that stops responding there
      has met a deadlock. The clip is silent. On macOS and Linux,
      `python3 scripts/smoke-media-source.py /path/to/Heion` runs the page in a
      temporary profile and checks that the threads of closed streams end.
      Preview builds do this for the `.deb` and on Windows.
- [ ] Open [the polygon clip-path fixture](../tests/rendering/clip-path-polygon.html).
      Each clipped shape on the left matches its reference on the right: a
      triangle, an arrow, an inset rectangle, a star with a hollow centre and a
      corner triangle. The last three rows show no red.
- [ ] Open [the non-wrapping float fixture](../tests/rendering/nowrap-float.html).
      Expect `PASS`. A non-wrapping preview stays beside its leading float.
- [ ] Open [Inline SVG namespace declarations](../tests/rendering/svg-namespace.html).
      Look for eight identical green check marks and a PASS for the live
      attributes. On YouTube, check the logo, menu, search, sign-in and
      player icons after the page finishes loading.
- [ ] Open [the IndexedDB rollback check](http://127.0.0.1:8000/tests/rendering/indexeddb-rollback.html).
      Expect twelve PASS lines. Aborted writes and upgrades should preserve
      existing data. Overlapping saves should get distinct automatic keys.
- [ ] In a disposable profile, interrupt the app while a local page repeatedly
      creates databases. Restart at the same origin. Check that committed
      databases still appear and unfinished ones do not. Reopen an unfinished
      name without a version. Expect an upgrade from 0 to 1, then verify
      that deleting and recreating it leaves the other databases intact.
- [ ] In a disposable profile, save a record at a fixed local origin and
      quit. Copy the full profile, open the copy and confirm the record is
      readable. Change it in the copy and restart. Before opening it again,
      check that `indexedDB.databases()` includes the database, then call
      `indexedDB.deleteDatabase(name)`. Check the copy starts empty and
      the original still contains the original value. Rename the
      original profile directory and read the record again at the same origin.
- [ ] Open [the IndexedDB navigation check](http://127.0.0.1:8000/tests/rendering/indexeddb-navigation.html).
      Expect PASS after it follows a link during an active write. The next
      page should read the saved marker and find no unfinished progress.
- [ ] In a fresh profile, open YouTube and dismiss the consent prompt. Open
      the menu next to the logo on Home and on a regular watch page. Check
      that Home, Shorts and Subscriptions have icons and labels. Expand More,
      close the menu and open it again after reloading the page.
- [ ] Open [Copied inline SVGs](../tests/rendering/svg-viewbox-copies.html).
      Expect PASS and five identical green circles. Removing and replacing
      the viewBox should update the intrinsic size.
- [ ] Open [the inline SVG color fixture](../tests/rendering/svg-current-color.html).
      Toggle the inherited color. Verify that the first two samples in the top
      row and the first three in the bottom row turn green. The remaining
      samples keep their original colors.
- [ ] Open [the inline SVG updates fixture](http://127.0.0.1:8000/tests/rendering/inline-svg-updates.html)
      and compare it with [its reference](http://127.0.0.1:8000/tests/rendering/inline-svg-updates.html?reference).
      After the update, all four shapes should show green on the right.
- [ ] Open [the changing SVG fixture](../tests/rendering/inline-svg-hover-trail.html).
      A blue square moves across a light panel with a green square in its
      corner. The panel never turns black or blank.
- [ ] Open [the inline SVG stroke fixture](http://127.0.0.1:8000/tests/rendering/inline-svg-strokes.html)
      and compare it with [its reference](http://127.0.0.1:8000/tests/rendering/inline-svg-strokes.html?reference).
      After the update, the first two squares show white checkmarks.
- [ ] Open [the SVG paint fixture](http://127.0.0.1:8000/tests/rendering/inline-svg-paint-variables.html)
      and compare it with [its reference](http://127.0.0.1:8000/tests/rendering/inline-svg-paint-variables.html?reference).
      Expect `PASS`, a green square, a purple border, and an unchanged blue
      square. The SVG paint should match the reference.
- [ ] Open [the Web Animations playback fixture](../tests/rendering/web-animation-playback.html).
      Expect `PASS` after the animation pauses, resumes, and cancels.
- [ ] Build [the animation checks](../tests/animation/README.md) and open
      the generated page in a second tab while a video plays. Expect all
      eleven markers to move, replay cleanly and leave the video running.
      Check the pictures as well as the reported positions.
- [ ] Open [GitHub's public homepage](https://github.com/) in a clean profile.
      Verify that the introductory headline and sign-up form appear.
      Focus the email field, enter a sample address without submitting, then
      blur and clear the field. The label must stay clear of the placeholder
      and typed text. Move the pointer across the page in Full Page mode and
      check for flashes.
- [ ] On YouTube, check thumbnail alignment across two viewport widths. On
      GitHub, open a repository and inspect the file list and a source file at
      the same widths. Record the page URL, viewport width, and what differs
      from Safari or Firefox. Reduce reproducible layout failures to a local
      fixture and check whether they also occur in servoshell.

## Extensions in Heion 0.3.2

Use a disposable profile. Keep Settings and a regular page in separate
tabs. Record the store, extension version and manifest version for each
test. Listings and packages can change independently of Heion.

- [ ] Load the [reader example](../tests/extensions/reader) in a temporary
      profile. Open Extensions after the address bar, pin the disabled entry
      and check it stays off. Enable it and open its pin. Expand the details
      and open the example link. Repeat with Tab, Enter and Escape. Check
      pin persistence, narrow windows, private Spaces and removal.
- [ ] Open **Settings → Websites → Extensions**. Choose a sample name
      and check that opening its listing alone starts no install. Try both
      store links in the puzzle menu. On a listing, choose **Install in
      Heion** next to the address bar or in the menu in a narrow window.
      Check that unrelated pages and consent screens offer no install.
- [ ] Install the [Reddit style for Chrome](https://chromewebstore.google.com/detail/mfgbjjpnjmihgfgccpflhgigcffopkin)
      with the pointer and the [X sidebar style for Firefox](https://addons.mozilla.org/firefox/addon/hide-x-sidebar/)
      with Enter. Try the optional link field too. Check the original listing
      and disabled state, then enable and reload. Restart and check the same
      sites and a private Space. Remove the imports.
- [ ] Try the direct **Install** buttons for
      [Simple Click Counter · V3](https://chromewebstore.google.com/detail/obmlbfmagbgddcnmhnegnljdmhfnfgmc)
      and [Click Counter · V2](https://addons.mozilla.org/firefox/addon/my-click-counter/).
      Verify both start disabled and show their listing, background scripts
      and storage access. Pin each, then enable it. Open one popup with the
      pointer and the other with Enter. Both should start at zero.
- [ ] Press **+** twice on one counter and once on the other. Close with
      Escape. After at least 30 seconds idle, reopen both and expect two
      and one. Verify **−**, then disable and re-enable one counter.
      Restart to check persistence. Confirm pins and panels disappear
      in a private Space. Remove and reinstall one counter and verify
      that only that counter starts over.
- [ ] Try an unsupported manifest requesting the `cookies` permission.
      Expect an explanation and no partial import. Check that existing
      extensions and their data stay intact.

### Local content scripts and permissions

Use the [Page tools walkthrough](EXTENSIONS.md#try-page-tools-locally) on
each desktop platform. Keep the two article tabs, an unrelated web tab
and Settings open together. Record the OS, build and the exact step of
any failure. Use the same checkout for the extension and Heion.

- [ ] Before enabling Page tools, confirm the article shows its comments.
      Enable it and reload the article. Open the pin and expect **Comments
      visible**. Choose **Hide comments**. Only the comments should disappear.
      Close the popup, reopen it with the keyboard and use **Show comments**.
      Check the action is reachable by Tab and the button label fits at
      narrow widths in both themes.
- [ ] Hide comments in just one article tab. Switch between tabs and verify
      the other copy stays visible. Navigate away and back, then reload.
      Look for stale edits, duplicated listeners and responses delivered
      to the wrong tab.
- [ ] Open <http://localhost:8765/article/>. It has the same article on a
      different host. Open the pin and expect **Open or reload the local
      article.** This copy of the article should stay unchanged. Repeat in a
      private Space with the original address. The pin should be absent there.
- [ ] Disable the extension and reload both articles. The comments must be
      visible and the popup inactive. Remove the extension. Check that
      reopening the profile leaves the extension absent.
- [ ] In a copy of the example, add `"world": "MAIN"` to the content script
      entry. In a separate copy, try `"all_frames": true` with CSS in the
      same entry. Heion should reject each import.
      For a JavaScript-only entry, check that `all_frames` runs only on
      matching frame URLs. Check store pages and internal URLs are excluded.
- [ ] Check that an action with only `activeTab` cannot read other tabs’
      titles or addresses. Compare with a test extension requesting `tabs`.
      Check tab queries, activation and removal events, message replies and
      port disconnection on navigation. Neither should see private tabs.
- [ ] Verify the packaged host starts with the system sandbox on each
      platform. If the sandbox cannot start, confirm the extension stops
      without running scripts. Record the platform and package type.
- [ ] On Windows, try [Pocket tally](../tests/extensions/tally) in the MSIX,
      the classic installation and the extracted zip. Pin it, choose
      **Add one** and reopen the popup. Check that the count matches the
      badge. Repeat in a disposable copy of the extracted zip with
      `heion-extension-host.exe` omitted. Heion should open and the popup
      should say **Extension stopped**.

### On-demand scripts and toolbar icons

- [ ] Use **Load unpacked…** to add [Reading mode](../tests/extensions/reading-mode)
      and review its access to the current page. Enable and pin it. Open
      two copies of the [local article](EXTENSIONS.md#try-page-tools-locally).
      Loading the page and opening the popup should leave the text unchanged.
- [ ] Choose **Change text size**. Check the first article grows to 22 px
      and the popup offers **Use 18 px text**. Activate it with Enter and
      expect the article to return to 18 px and the button to offer
      **Use 22 px text**. The second tab must stay unchanged.
- [ ] Navigate to a new page. Check the old grant cannot apply edits
      there. Try an internal page and a store listing. Neither should
      change. In a private Space the action should be absent.
- [ ] In separate copies, try the [packaged file forms](EXTENSIONS.md#running-scripts-on-demand)
      of V3 `scripting.executeScript` and V2 `tabs.executeScript`. Check the
      top document changes only after invoking the action. Verify a nested
      frame stays unchanged. Check a missing file cannot run.
- [ ] In a copy with a packaged PNG, switch the pin with `setIcon`. Check
      that only the packaged image appears. A remote URL or `imageData`
      should never supply a toolbar image.

### Optional live store checks

For examples with page scripts, review
[Also hide the likes · V3](https://chromewebstore.google.com/detail/fgjpmppidnklgkglimoihipcjimbkohe)
and [Hide Youtube Comments · V2](https://addons.mozilla.org/firefox/addon/hides-youtube-comments/).
Record the exact version, its requested sites and whether the package
imports. If enabled, compare a public YouTube watch page before and after
a reload with each extension separately. Check whether the target likes
or comments actually disappear and return after disabling and reloading.
Store packages and YouTube’s page structure can both change. Keep this
result separate from the local article check.

Run these in the same Bash session as the
[development build](../README.md#build-from-source). The first test checks
store installation and CSS scope. The second downloads and runs third-party
scripts in temporary profiles. Use a fresh browser build from the same
checkout. On Windows, build `heion-extension-host.exe` alongside `heion.exe`
with the same Cargo profile and target.

```bash
heion_cargo test --profile dev-fast --features engine-downloads public_store_packages_install_disabled -- --ignored
browser="$(heion_binary_path dev-fast)"
if [[ ${OS:-} == Windows_NT ]]; then
    browser="$(cygpath -aw "${browser}.exe")"
fi
HEION_EXTENSION_TEST_BINARY="$browser" \
  heion_cargo test --profile dev-fast --features engine-downloads live_scripted_extensions -- --ignored --nocapture
```

For another build, use its profile and features and set
`HEION_EXTENSION_TEST_BINARY` to the **browser executable**. Windows looks
for the host beside it. Check the printed names and versions. In addition
to both counters, the runtime test exercises temperature conversion, word
counts, a dice roll sent to a worker, a toolbar badge and a delayed coin
flip. Repeat interactions in the packaged UI to check layout, keyboard
access and focus.

Run `live_content_scripts` to check two Chrome packages and a Firefox
add-on against small fixture documents. Run
`live_action_updates_open_documents_and_icon` to check a Chrome extension
changing its toolbar icon and two open documents together.

To include those tests, the worker watchdog and the 30-second suspend and alarm check,
replace `live_scripted_extensions` with `extensions::` in the last command.
For an offline check, load [Pocket tally](../tests/extensions/tally) and
confirm **Add one** and **Reset** update both the popup and the pin.

## Updates and release preview

- [ ] From **Settings → About & Updates → Release Notes**, open
      `heion://updates`. Check the installed version and newest expanded
      release. In **01 Extensions**, choose **Hide comments** and check
      the picture expands into the comments row. **Show comments** brings
      the question back. Repeat with Tab, Enter and Space. With Reduce
      Motion on, the picture should resize immediately. The preview must
      leave installed extensions, settings and real pages unchanged.
- [ ] With a non-blue accent, hover and Tab to **Extensions**. Check for
      one continuous outline following the button’s corners. Activate it
      with Enter and confirm the Extensions section opens in Websites.
      Resize until the two preview links stack. Repeat in both themes
      offline with the packaged app away from the source checkout.
- [ ] Switch to **02 Streaming video** by pointer and keyboard. Seek ahead,
      wait for the next part, then load it. The preview should continue
      at the selected point. Check the reset action and leave real tabs
      playing throughout.
- [ ] The update status immediately follows the two previews. Check its
      icon and message against Settings. On a local build, Tab from the
      last chapter to the GitHub releases link. On an updatable build,
      check any available install, restart and reminder controls.
- [ ] Check that the newest notes have topic headings in Release History
      and plain titles in the update feed. Expand a previous version,
      then close it by keyboard. Press Tab from the demo through the
      version headings, then Shift+Tab back to **Hide comments**. Each focused
      control should scroll into view. Open a heading at the bottom and
      check that the first lines appear. Repeat in a narrow window.
- [ ] Hover over the scrollbar next to the release cards. Drag it to the
      bottom and return to the top. Check that the card outlines, corners
      and focus rings remain visible at normal and narrow widths. Repeat
      in Settings, History, Downloads and Tab Management.
- [ ] In the [web tour](https://goddv.github.io/Heion/#tour), use the
      keyboard to search for Updates. Switch between all five comparisons
      with the arrow keys and enlarge both versions. In the Settings demo,
      try “idle tabs”, change the accent, play the tour and test Reduce
      Motion. Open the Mac recording. Play and seek each desktop clip.
      Switching platforms should stop the previous clip. When playback
      ends with focus on the video, press Enter to replay it. Check that the
      site fetches a recording only on play. On Linux without an H.264
      decoder, verify that both players advance using the WebM files.
- [ ] In the [website demo](https://goddv.github.io/Heion/#whats-new),
      compare sunrise and night by dragging the divider and using the
      arrow keys. Compare Basic and Neutral on Linux and Windows, then
      adjust the two tab volumes separately. Mute each sample and check
      that the cross replaces the sound waves. Sound should begin only
      after **Play samples**. Stop playback. Check the desktop download
      links still point to the latest published release.

## Material

Run on macOS, Linux under X11 and Wayland, and Windows. Record whether
the renderer is accelerated. Check light and dark mode separately.

- [ ] Open **Appearance → Base** with the sidebar docked and hidden. Try
      **Window material** in both themes over a light and a dark desktop.
      Check Frosted and Liquid Glass on macOS 26+, Solid and Glass on
      earlier Macs, and Mica and Acrylic on Windows 11 22H2+.
- [ ] Select **Home & New Tab → Backdrop → Static → Match window**.
      Follow its **Appearance** link by pointer and keyboard. Change the
      base and window material, switch between an open New Tab and a web
      page and verify the frame keeps its material. Check the tile, page
      and sidebar again after restart.
- [ ] With Reduce Transparency on Mac, on Linux or on Windows with
      `HEION_MICA=0`, check the material selector is hidden.
      **Match window** should stay opaque and follow each base. Search for
      **Window material**, **Acrylic** and **Frosted**. Hidden options
      should return no results. **Basic** and **Neutral** remain searchable.
- [ ] With a recognised software renderer such as Mesa llvmpipe, let
      Fjord, Horizon and Wave finish opening.
      Each shows a still image and stops continuous redraws. Switch tabs,
      change the accent and toggle light and dark to check it repaints.
      On hardware, check motion with animation on and off for each scene.
- [ ] Load older profiles with Crisp and each of the Plain, Frosted and
      Liquid Glass backdrops. Expect Neutral and Match window. On Mac,
      Plain and Frosted choose the more opaque material once. Liquid Glass
      keeps the saved material. On Windows all three keep it. Change the
      material, restart and verify the new choice persists.
- [ ] A hover card (favourites, downloads) over a *web page* is frosted, not a
      flat wash — the page behind it is visibly softened. Over the new tab page
      and over Settings too, and when the card hangs above the page rather
      than on it.
- [ ] Compare light and dark mode over both light and dark web pages. Chrome
      controls and text stay readable.
- [ ] In dark mode a page that declares no `color-scheme` is light: black text,
      blue links, and white where it sets no background. One with
      `<meta name="color-scheme" content="light dark">` is dark, and follows
      when the theme changes while it is open. A slow page does not flash white.
- [ ] Content card corners: with outline and shadow off, no seam,
      notch or pale patch at any of the four, on a web page and on an internal
      one. Worth a screen magnifier.
- [ ] In **Appearance → Page frame**, toggle the outline and shadow
      independently. Check that shadow strength appears with the shadow
      and changes its depth.

## New Tab

- [ ] In a new profile Fjord is the initial backdrop, with no cards on it. A
      profile from an older version keeps its own backdrop and its cards.
- [ ] Open the sliders at the top right of New Tab. In both themes try
      **Fjord**, **Horizon**, **Wave**, **Aurora**, **Tidelight**,
      **Afterglow**, **Grid** and **Match window**. Check the selected
      tile and preview in Settings against the open New Tab. Open
      another tab to confirm the same backdrop. Turn the cards on over
      Fjord and off again.
- [ ] On an accelerated renderer with motion enabled, check Fjord,
      Horizon and Wave in both themes. The scene follows the pointer
      and a click on it sends out a ripple. The first page of a session opens
      slowly, later ones faster, and switching back to a page shows it at
      once. Cards stand along the rim on Horizon and staggered on Wave.
- [ ] In light mode, compare Horizon and Wave with a warm and a cool accent.
      Look for sunlight on the ocean and clouds beneath Horizon’s sunrise.
      Check that the aurora and waves pick up the accent while the sky
      stays pale and the clock and search field remain legible.
      Switch back to dark mode and check both scenes again.
- [ ] Change the theme with Fjord showing. Morning spreads up from the water,
      the clock can be read all the way, and nothing blinks.
- [ ] Shorten and narrow the window: the clock shrinks before the search pill
      moves, and the cards go to two columns, then scroll.
- [ ] Import a local image. Remove the source file and verify the saved wallpaper
      still loads on restart. Invalid images leave the last wallpaper intact.
- [ ] Quit with the picture selected. In a disposable profile, move both
      `backdrops/<id>.jpg` and `backdrops/<id>-small.jpg` aside, keeping
      `backdrops.json`. Reopen Heion and verify New Tab, the preview and
      selected tile all show **Grid**. Quit without changing the selection,
      put the files back and reopen. The photo should return.
- [ ] On Mac, open the aerials in New Tab. Preview a local movie, cancel a
      download, then finish a download. Check for moving detail with the
      pointer still, after switching tabs and after restart. Changing the
      Space accent preserves the movie’s colours. Disable Animate wallpapers
      and compare the same area several seconds apart.
- [ ] In edge-to-edge layout, check that both corners below the toolbar
      are square over Settings and a white website. Reveal the floating
      sidebar over each and check for colour outside its rounded edge.
- [ ] On a Mac with Image Playground available, generate a wallpaper and apply
      it. Cancel a second generation and verify the first wallpaper stays.
- [ ] Turn off Animate wallpapers and enable system Reduce Motion separately.
      Each keeps the scenes, the animated presets and Grid dots still, and
      the page is there without its opening. With motion on,
      move across Grid in both themes and watch the trail fade.
- [ ] With **Animate wallpapers** on, set **Appearance → Motion →
      Animation speed** to **Off**. Check that the wallpaper preference
      stays on and the pause explanation appears. Restore **Standard**.
      Compare two frames of each animated wallpaper several seconds
      apart while the pointer is still. Exclude the clock and controls
      from the comparison. Record still fallbacks separately.
- [ ] Click the centered search pill. It moves into the command bar and the
      search field accepts typing immediately. Escape returns to the pill.
- [ ] At normal window height, all seven actions are visible. At minimum
      height, scroll the list and use the arrow keys to reach the last action.
- [ ] Check the dashboard and app icon in light and dark modes. Resize the
      window and scroll to reach all five cards.
- [ ] In Edit widgets, open Add card over the first card and choose an item.
      Remove an item, drag one into an empty slot, and resize one into a
      two-column pill. Restart and check that the layout returns.
- [ ] Choose a search engine, then search from the capsule. Open a pinned tab
      and a recent page from their cards.
- [ ] Add, complete, and remove checklist items. Reopen the browser and check
      that the changes persist.

## Sessions and browsing data

- [ ] Open tabs in two Spaces, including a pin, a collapsed folder, and an
      internal tab. Select a tab in each Space. Quit and relaunch, then repeat
      after terminating a disposable instance. Check order, folder state, and
      both selections. Launch with an explicit URL and check it opens beside
      the restored tabs.
- [ ] In a disposable profile, visit a page that sets both kinds of cookie,
      local storage, and session storage. Clear session cookies alone, then
      clear all cookies and website storage. Reload the page after each step.
- [ ] Visit, pin, and favourite a site with a favicon. Restart on New Tab and
      check the restored tab, dashboard pin, History, and Favourites before
      selecting the site. Each shows the saved icon.

## The chrome's own animations

These only exist in the middle of themselves, so the harness drives them rather
than waiting to catch one. Debug builds only.

- `HEION_SHOT_PEEK=1` holds the sidebar's reveal open — it is otherwise opened
  by the pointer, which the harness does not have. `HEION_SHOT_PEEK=<pass>`
  lets go at that pass, so the closing half can be photographed too.
- `HEION_SHOT_CYCLE=<n>` presses ⌘S every `n` frames.
- `HEION_SHOT_NAV=<url>` navigates `HEION_SHOT_NAV_BEFORE` frames before the
  picture, for the page transitions.
- `HEION_SHOT_HAND=<frame>:<x>,<y>` moves the pointer there on that frame, in
  points, and `<frame>:<x>,<y>!` presses it as well. `<frame>:"<words>` types
  the words into whatever has the keyboard. Several are parted by semicolons.
  It shows what lights up under the pointer, and opens menus.
- `HEION_SHOT_SETUP=<n>` opens the first run on that step. Every step after the
  first is reached by pressing a button, so without it only the welcome card
  can be photographed.

The two together are the fuzz that found the layer-id crash: a long run with
the reveal pinned open while the layout cycles underneath it puts the reveal and
the docked sidebar on screen at the same time, over and over, which by hand is a
matter of having the pointer in the right place at the right moment.

- [ ] Every preset × every starting layout, `HEION_SHOT_CYCLE=6
      HEION_SHOT_PEEK=1 HEION_SHOT_FRAME=260`, exits zero.

## Between two pages

Dock the sidebar, choose each style in **Settings → Appearance → Page frame**
and navigate between pages.

- [ ] **Card** — the page recedes, drops a little and dims; the one arriving is
      already there behind it.
- [ ] **Edge to edge** — the old frame slides off to the left going forward and
      to the right going back, and does not leave a bright line along the edge
      it left by.
- [ ] In **Appearance → Motion**, turn Animation speed off and check for
      an immediate change of page. Compare Quick and Relaxed.
- [ ] Navigate twice quickly, resize the window mid-crossing, and change the
      seam mid-crossing. None of the three should leave a page fragment behind.

## Corners and the window's edge

- [ ] Full-page mode, every preset: the page reaches all four window edges with
      no gap (on Linux and Windows a website stops at the window's top row),
      and its corner is one arc, the system's, not a second one beside it. On
      the Mac check macOS 26 or newer and an older one, whose windows are less
      round.
- [ ] Buttons, fields, list rows, cards, menus, dialogs and tooltips round as
      the system's own do: next to an app of the system, on the new tab page,
      in Settings, in the first-run pages and in the sidebar's menus. On
      Windows nothing is a capsule but switches and round swatches. Hover and
      focus each one: the highlight has the same corner as the element.
- [ ] With the sidebar docked, adjust the gap in Card style. Switch to
      Edge to edge and back. Verify the gap is restored. On Windows,
      check the fixed gap and space for the title bar buttons.
- [ ] Full-page mode, `heion://settings`, `heion://history` and
      `heion://downloads`: each page's heading clears the close, minimise and
      zoom buttons. On the Mac a web page is deliberately *not* inset.
- [ ] On Linux and Windows, a website with buttons in its top right corner:
      minimise, maximise and close stand above it, never on it, with the
      sidebar docked and hidden, in Card and Edge to Edge, in Split View and
      with the sidebar out over the page. Its own buttons there all work. On a
      new tab in full-page mode the backdrop runs to the top of the window.
- [ ] On Linux with the buttons on the left (`gsettings set
      org.gnome.desktop.wm.preferences button-layout close,minimize,maximize:`):
      docked, the page starts at the gap; hidden, it starts below the row.
- [ ] Check that Appearance includes Theme, Base, Accent colour, Spaces,
      Motion and Page frame on macOS, Linux and Windows. Page frame offers
      Card and Edge to edge.

## When a page will not load

Each is reachable by typing its address, which is how to check them without an
engine failure to hand. `heion://crashed` is constructed automatically. The
other screens still need failure reporting from the engine. See
[Parity](PARITY.md#engine-integration).

- [ ] `heion://unsupported` — the amber badge, the roadmap of bricks under the
      message, and a score that counts up as they are cleared. Press a brick
      directly; move the pointer into the panel and the paddle follows it and
      the ball plays. Move the pointer out and the ball parks rather than
      running in the background.
- [ ] `heion://unsupported?host=watch.example.com&detail=Media%20Source%20Extensions`
      — the host is set in monospace, the missing feature in monospace amber,
      and the three buttons appear. "Open in Safari" opens Safari and not
      Heion; "Try again" navigates *this* tab to the site.
- [ ] `heion://offline` — no buttons at all, and the count of waiting tabs is
      the real one. Toolbar Reload is enabled and is the only way to try again.
- [ ] `heion://certificate?host=mail.example.com&detail=*.cdn.net` — the danger
      colour, no glow on the card or the button, no game, and the way past is
      one line of plain text under the card. It is deliberately inert and says
      so on hover.
- [ ] `heion://notfound?host=srvo.org` — with `servo.org` in the history, the
      page offers it by name with the visit count and a button that goes there.
      With no history it says so instead of offering nothing.
- [ ] `heion://crashed?host=servo.org&detail=SIGSEGV` — the engine's own words
      are quoted in the danger colour, "Load it again" goes back to the host,
      and there is no game (a crash is not a wait). The real path: crash a
      content process and check the tab is rewritten in place, keeps its pin
      and its position, and that the dead page's last frame is gone rather than
      showing through.
- [ ] The address bar's own badge takes the page's icon and colour on all four
      — a padlock in red on the certificate page, not a globe.
- [ ] Pin one of them: the sidebar's tab row and the essentials grid show the
      same icon.
- [ ] Both themes, and a preset with no glow (Flat or Heion): the pages are
      readable and nothing rings or glows where the arrangement says it should
      not.

## Sidebar and Full Page

- [ ] Setup and Settings → Tabs & Sidebar → Customise layout offer Sidebar
      and Full Page.
- [ ] Toggle Full Page and hover the left edge. The sidebar reveals with its
      controls. Hovering the edge leaves the page size alone.
- [ ] Open a profile saved with the old layout or with sidebar widgets. It
      uses Sidebar, shows no widget shelf, and keeps its other settings.

## Cards that open on hover
- [ ] Favourites (the star) and downloads: the card opens on hover, stays open
      while the pointer is on it, and **clicking inside it does not reach the
      page underneath**.
- [ ] Favourites: rename commits on ✓ and on Enter, discards on ✗ and on Escape,
      and survives a restart. Remove works. Both list and tile views.
- [ ] Downloads: stop, start again, reveal, open. Right-click gives the menu.
      Hovering a row does not make its controls flicker.
- [ ] Corners: no doubled outline outside a rounded corner, no dark rim inside
      one, and the shadow falls off smoothly rather than in bands.

## History and logins
- [ ] History (sidebar or ⌘Y): search filters; rows group by day, week and month.
- [ ] In Settings → Passwords, add, find, delete, export and import a test
      login. On Mac, check that the secret is in
      the system keychain, not in `passwords.json` — check the file. Both it and
      the export are `rw-------`; check that too, since the export is every
      password in plaintext.
- [ ] Export asks where to save in the system save dialog, offering
      `heion-passwords.json`. Cancelling writes nothing; choosing an existing
      file asks before replacing it. Nothing lands in Downloads or `/tmp`
      unasked.
- [ ] While saving a login, `ps -Ao args | grep security` never shows the
      password or its hex: the command line is `security -i`.
- [ ] ⌘⇧L fills a login saved for `example.com` on `example.com` and
      `www.example.com`, and refuses on `other.example.com`.
- [ ] With two logins saved for an HTTPS sign-in page, clicking its username
      or password field drops a list of both below it. Typing goes into the
      field and closes the list; ↓/↑ highlight, Enter fills the highlighted
      login, Escape, a click elsewhere or scrolling closes it. Picking fills
      both fields of that form. A search box, a sign-up form's fields and
      any `http://` page get no list.
- [ ] On a page that frames another site's HTTPS sign-in form, focusing
      its field lists the logins saved for the framed site, and ⌘⇧L fills
      them there. Signing in inside the frame offers to save for the framed
      site; a wrong password, which brings the frame's form back, offers
      nothing.
- [ ] Two tabs each raise a sign-in challenge, a download offer and a
      leave-page prompt. Each tab shows its own when selected, in the order
      raised, and answering one never cancels the other tab's. Navigate a tab
      somewhere else while its sign-in prompt is up: the prompt goes.
- [ ] HTTP basic auth **asks** before sending a saved login, naming the host
      that raised the challenge and the login on offer. It never sends one over
      plain `http://`. With logins saved for both `example.com` and
      `sub.example.com`, a challenge from `deep.sub.example.com` is offered the
      *more specific* one.

## Command bar and connection details
- [ ] With a long history, type part of a site you visit often. Its address
      leads the history rows, ahead of pages that only mention the words, and
      each address appears once. Typing stays smooth while the bar animates.
- [ ] Type `>` alone. On a web page the list offers Back, Forward, Reload,
      Find in Page, Fill Saved Login, Pin Tab (or Unpin Tab on a pinned tab),
      Reopen Closed Tab, the page openers, Put Idle Tabs to Sleep, Close
      Duplicate Tabs, Clear Browsing Data, and Import and Export Bookmarks.
      On Settings the page commands are absent. Clear Browsing Data opens
      Privacy & Data and clears nothing.
- [ ] On `https://` click the lock: the panel names the certificate's
      subject, issuer, dates, protocol and cipher. On `http://localhost:8000`
      the badge is an info mark, and the panel reads "Connection to this
      computer", not "Not secure". A file page reads "File on this computer";
      a Heion page "Heion page".
- [ ] An `https://` name that resolves to this computer or a private address
      (`https://localtest.me`, a router) shows "Heion reads certificates only
      from sites on the public internet" and makes no connection of its own
      (check with Little Snitch or `nettop`).
- [ ] Open the lock on a site, clear browsing data, and open it again: the
      panel says it is reading the certificate afresh.

## Controls, setup and the chrome's own work
- [ ] In the light theme, on a fresh launch whose accent already matches
      the Space's colour, Settings fields and buttons are white with a thin
      border from the first frame, and a focused field has one unbroken
      outline. Repeat in the dark theme.
- [ ] First-run setup goes Welcome, Space, Base, Backdrop, Layout, Search,
      Heads-up, Ready on every platform. A backdrop fades in behind the page
      as it is picked, and the first new tab carries on from it. Try both
      bases with Match window and check the preview matches New Tab. The engine
      picked in Search is the one the new tab page and Settings show. Each step
      is a title and its controls, with no paragraphs; pointing at a dot on the
      progress line names its step. Return goes on, Escape goes back, and every
      step fits a small window.
- [ ] The search engine's icon is in front of the address pill on a new tab, in
      the new tab page's field and its menu, in Settings → General and in first
      run's Search and Ready steps. In the address bar it is there with nothing
      typed and while the words would be a search, and turns into a globe for an
      address such as example.com. Try each engine in light and dark.
- [ ] Try deep, pale and non-blue accents in light mode. Check contrast
      over each backdrop. White cards should stand out from the page in
      Settings, History and Tab Management, chosen buttons, links and icons can
      be read, and so can the docked sidebar, Frosted and Liquid Glass over a
      dark desktop picture.
- [ ] In **Appearance → Base**, try Basic and Neutral in both themes.
      Change the accent under each. Basic keeps the frame and sidebar plain.
      Neutral gives them a subtle tint. Check the selected tab, switches
      and focus ring retain their accent with either base.
- [ ] Move the pointer past cards, fields, buttons, the sidebar and open menus:
      the nearest edges light up in the accent colour and fade behind it. With
      the pointer still, Heion stops drawing frames.
- [ ] Try **Open folder** on the Downloads page and in **Settings →
      General → Saving files**. Both should reveal the configured folder.
      Check the live memory reading in Tab Management and the tab list
      transition when switching Spaces.
- [ ] macOS menu bar: every menu item does what its shortcut does; Edit ›
      Select All, Copy and Paste work in a page field and in the address
      field; typing and ⌘A/⌘C/⌘V still reach the page; ⌘H hides, ⌘M
      minimises, ⌘Q quits cleanly; menu titles follow the app language.
- [ ] Zoom: ⌘+ twice shows "120%" at the end of the address pill; a
      trackpad pinch over the page magnifies it about the pointer and the
      figure follows. Clicking the figure opens the pill into − at one end,
      + at the other, and the level with its reset in a small pill between
      them, all on one midline. − and + step by 10%; typing a level and
      Return applies it; reset, ⌘0 and View › Actual Size undo the pinch
      and the page zoom. A click on the page or Escape folds it. A pinch
      over the sidebar does nothing.

## Accessibility
- [ ] With VoiceOver on, the chrome is reachable: toggles, sliders and segmented
      controls announce what they are and what they are set to.
- [ ] A slider can be moved with the arrow keys once focused.

## Engine
- [ ] A content-heavy page renders and scrolls.
- [ ] Back/forward/reload behave.
- [ ] A link opening a new tab (`target=_blank`) is adopted as a tab.
- [ ] Favicons appear in tab rows.

## Notifications and permissions

- [ ] A page on `localhost` that calls
      `navigator.registerProtocolHandler('web+test', '/h?u=%s')` raises a
      prompt naming its host and the scheme. Allow it: a `web+test:` link,
      and the same address typed into the address bar, open `/h` with the
      link in `u`. Reload: no second prompt. In Settings › Websites the site
      is listed under "Links opened by sites"; forget it and the page asks
      again. Block it, and its links no longer go to `/h`. A private Space
      is never asked.
- [ ] A `mailto:` link no site handles asks "Open this mailto link in
      Mail?" (another app's name, or "another app", elsewhere), naming the
      page and showing the link. Cancel leaves the page as it was; Open
      starts a message in the mail app. A link of a scheme no app opens
      says so in the status line instead.

- [ ] With the test page notifying on a timer, switch to another app. The
      notification appears in Notification Centre, the desktop's
      notifications or as a Windows toast, with the page's icon. A second
      notification with the same tag replaces the first. Clicking it brings
      Heion forward on that page's tab, from another tab or Space. On
      macOS the first one asks whether Heion may notify.

A page is needed that raises them; `new Notification(...)` from the console is
not enough, because a notification only counts as user-initiated once the page
holds permission. Any local file with a few buttons on it does.

- [ ] `Notification.requestPermission()` raises a Heion prompt naming the host
      rather than the whole URL. Denying is respected — the promise resolves to
      `denied` and nothing appears.
- [ ] Granting, then raising one: it grows **out of the bell** in the address
      bar rather than appearing beside it, and the text fades in partway
      through rather than being there from the first frame.
- [ ] The bell appears in the address bar only once something has been raised,
      carries a count from two upward, and reads `9+` past nine.
- [ ] After about six seconds the toast hides itself and the bell stays. Click
      the bell: the notification is still there. This is the whole reason the
      bell exists — one missed by six seconds is the one worth going back for.
- [ ] Three notifications sharing a `tag`: only ever one on screen, showing the
      most recent, and its six seconds restart each time it is replaced.
- [ ] `requireInteraction: true` does not time out, however long you leave it.
- [ ] Clicking a toast dismisses that one and leaves the rest. Dismissing the
      last one takes the bell away with it.
- [ ] With the tray open and more than one in it, a "Clear all" row sits under
      the stack and empties it.
- [ ] Raise twenty-five: the history caps at twenty and keeps the newest, and
      at most six are drawn at once.
- [ ] An empty title, a four-hundred-character title and mixed scripts with an
      emoji all stay inside the card rather than spilling out of it.
- [ ] **Idle after.** Once everything has lingered out, CPU falls back to
      near zero. A notification that keeps the event loop awake forever is the
      same bug the repaint scheduler already had once.
- [ ] Notifications are drawn in the same glass as menus: switch theme and
      translucency and they follow.

### Remembered answers

- [ ] Allow a site's notification prompt, reload and ask again: no prompt,
      and the page reads `granted`. The answer is in the profile's
      `site-permissions.json` under the page's origin.
- [ ] The connection popover lists it under Permissions, with a note to
      reload the page after a change. Websites lists it under Site
      permissions. Both show Block, Ask each time and Allow, and a change in
      one shows in the other.
- [ ] Choose Block: after a reload the page reads `denied` with no prompt.
      Choose Ask each time: every reload brings the prompt back, and the row
      stays. Restart Heion: the choice is still there.
- [ ] Forget it in Websites: the row goes, and after a reload the site asks
      again.
- [ ] In a private window the popover shows no saved permissions for the
      same site, and the site asks.
- [ ] Escape on the prompt denies that request only; the next page load
      asks again.
- [ ] A frame from another origin cannot use a remembered permission.
      Camera and microphone requests from it are denied.
- [ ] Location, camera and microphone are remembered the same way; other
      kinds (MIDI, persistent storage and so on) ask every time.

## Downloads (`--features engine-downloads`)
- [ ] Navigating to a `.zip` **asks** before saving, naming the host and the
      filename it will land under. Cancelling writes nothing at all — check the
      downloads folder, including for a `.part`.
- [ ] A saved file carries `com.apple.quarantine` (`xattr -l`), so macOS warns
      before opening it.
- [ ] The saved filename honours `Content-Disposition`.
- [ ] A same-origin `<a download="name.txt">` saves under that name.
- [ ] A **cross-origin** `<a download="x">` saves under the *URL's* name — the
      page must not be able to choose it.
- [ ] A `text/plain` link without `download` still renders.
- [ ] Downloading the same file twice produces `file (1).ext`.
- [ ] Cancel, reveal and open work from `heion://downloads` and from the
      downloads card.
- [ ] While a slow download runs, another tab can navigate. Cancel after bytes
      have arrived and check that its partial file is removed. Retry starts a
      fresh transfer. A file already saved with that name is unchanged.
- [ ] Finished, stopped and failed downloads are still listed after quitting
      and reopening, in the same order; a finished file deleted meanwhile
      shows "File moved or deleted". A download running at quit comes back
      as stopped.
- [ ] macOS: drag a finished download from the card or the downloads page
      into Finder and into a Mail message. The file is copied, Heion's copy
      stays, and Heion answers clicks normally afterwards.

## Media

- [ ] On YouTube, click Pause and Play. Check that the video and the button
      icon switch state together after each click.
- [ ] Open a regular YouTube watch page in the packaged app and select 1080p
      from the player's Quality menu. Check the current resolution in Stats for
      nerds or the decoded frame dimensions in the media log. With sound on,
      switch to another tab for 30 seconds. Return after the first minute,
      seek beyond the buffer, then back to 0:12. Switch tabs again and check
      that sound continues. Pause and resume. Record any stalls and whether
      the test used a watch page or an embedded player.
- [ ] Serve this repository as described under “Page rendering”. Open
      [Listen across tabs](http://127.0.0.1:8000/tests/rendering/tab-audio.html)
      and follow the steps on the page. Repeat with a pinned tab. Right-click a
      silent tab to mute it before starting playback. Reload while muted
      and confirm that a new player stays silent. The muted speaker should
      remain available while paused. Other tabs should be unaffected.
- [ ] Click a playing tab's speaker. The slider opens in the row without
      moving the speaker, and over the tiles for a pinned tab. The speaker
      loses a wave below two thirds and the other below one third. Drag to
      the end to mute the tab, then click the speaker to bring back the
      level from before the drag. A click on the page, elsewhere in the
      sidebar or on another tab's speaker closes the slider. Check the
      narrowest and the floating sidebar, Split View, light and dark.
- [ ] Reach the speaker with Tab and open it with Space. The arrow keys move
      the slider by five percent, Tab goes on to the speaker, and Escape
      closes the slider and returns to the speaker. VoiceOver reads the
      slider's value and can change it.
- [ ] Set a tab to half volume and mute another. Quit and open Heion again.
      Both keep their volume, also after they sleep, reload or open a new page.
- [ ] A local or progressive `.mp4` plays, with sound.
- [ ] A tab that plays something you can hear shows a speaker in its sidebar
      row (left of the close button when that shows) and on its pinned tile;
      it goes when playback pauses, or when the page mutes its player or turns
      the volume to zero. VoiceOver reads the row as "…, playing". A muted
      video, or one without sound, shows no speaker, but the tab manager still
      lists the tab as playing and it stays awake.
- [ ] Play media in two tabs and open the tab manager. Both tabs keep
      their speakers and stay awake through bulk and automatic sleep. Pause
      one, then check only that tab becomes eligible for sleep. Changing
      the title or playback position in the paused tab leaves the other
      speaker in place.
- [ ] Run both modes in [Two media players](http://127.0.0.1:8000/tests/rendering/media-frames.html).
      The speaker stays on when only one player pauses. It disappears while
      the remaining player is muted and when that player's frame is removed or
      its source is cleared, returns when playback starts again, and disappears
      at the end. Repeat with another tab playing.
- [ ] A playing tab keeps its speaker through a same-page route change.
      Navigating to a new page, closing it or crashing its content process
      clears its speaker. Any other playing tab keeps its own.
- [ ] The media widgets clear the title of a closed or crashed player.
      Check again when a paused player goes to sleep.
- [ ] Let a short video finish and wait a second. Its final frame and
      position should stay put. Replay should start at the beginning.
      After another finish, seek back and check it stays paused until Play.
- [ ] In a packaged `media-source` build, play a non-DRM adaptive stream from a
      local fixture. Seek forward and backward, pause and resume, and let
      playback continue through a refill and to the end.
- [ ] In the same build, check HD playback and a quality change on YouTube.
      Record the selected codec, whether playback resumes after the switch,
      and the architecture tested.

## Packaging
- [ ] On macOS, mount the disk image, copy Heion to Applications and
      open it from there. Record any Gatekeeper prompt. Play a video
      using the bundled GStreamer libraries.
- [ ] Run the [upgrade checks](UPDATES.md#smoke-test-a-release) from the
      previous release. Distinguish a verified package or feed from an
      update installed and relaunched by the running browser.
- [ ] When validating a Linux preview, install the `.deb` or `.rpm`, start
      Heion and navigate to the local fixture.
- [ ] In a disposable Debian or RPM installation, update a running Heion
      0.3 or later through Install Update. Choose Restart to Update. Check
      that the old process exits, one new window opens with the same
      profile and About shows the new version.
- [ ] Extract the Linux AppImage with `--appimage-extract`. Its
      `squashfs-root/.DirIcon` should resolve to Heion’s 256 × 256 PNG.
      Launch the original AppImage and run the local WebRTC test.
- [ ] On a 1024 × 768 Windows desktop with the taskbar visible, start
      setup. Check that the caption buttons and the bottom row fit without
      dragging the window. Repeat with increased display scaling and a
      secondary monitor to the left. On a roomy desktop, check that the
      normal 1200 × 800 window retains its position.
- [ ] On Windows, test the one-step MSIX installer and classic setup in
      separate clean installations. Start each from its Start menu entry,
      check the version in Settings and navigate to the local fixture.
      Open the portable zip's `Heion.exe` and check that it starts without
      a console window and can open the same page.
- [ ] On Windows, click quickly ten times in the top few points of a new tab
      on Horizon and of a web page, then drag the window from there, from an
      empty part of the sidebar, and by an edge. It moves and resizes every
      time, and the point you pressed stays under the pointer. Do the same
      with quick flicks, and in a virtual machine, where frames are slow.
- [ ] On Windows and Linux, double-click the top few points of a new tab and
      of a web page: the window maximises, and goes back the second time. A
      right click there opens the window menu.

## Performance
- [ ] Drag a window corner around for a few seconds on a web page and on
      Settings. The window follows the pointer smoothly and the page
      redraws at the new size once the drag stops moving.
- [ ] Start a load that stalls (a local server that never answers) and
      switch to another app: CPU falls to near zero while the loading strip
      waits at the start of the address field. The same with Motion at zero
      in Appearance or Reduce Motion on.
- [ ] Idle CPU near zero with a static page and no animated background. Check
      the **new tab page** as well as a web page —
      that one was nineteen per cent until the engine's frame-ready signal
      stopped asking for a repaint on behalf of a tab with no webview.
- [ ] An animated backdrop still animates: Aurora should sit around ten to
      fifteen per cent, not one or two. Both halves matter — the fix for one is
      how you break the other.
