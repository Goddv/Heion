# Changelog

## Unreleased

## 0.3.2 — 31 December 2026

### Extensions on the page

[Try hiding comments on an article](https://goddv.github.io/Heion/#extensions) · [Try seeking in a stream](https://goddv.github.io/Heion/#streaming-video)

[![Try a page extension in Heion 0.3.2](https://raw.githubusercontent.com/Goddv/Heion/main/docs/preview/Heion-0.3.2-extensions-night.webp)](https://goddv.github.io/Heion/#extensions)

[See the light theme](https://github.com/Goddv/Heion/blob/main/docs/preview/Heion-0.3.2-extensions-day.webp) · [Supported APIs and limits](https://github.com/Goddv/Heion/blob/main/docs/EXTENSIONS.md)

### Extensions

- The Extensions button after the address bar opens the installed list.
  Enable or disable an extension, or pin it to the toolbar independently
  of site access. Pins belong to the profile. Private Spaces exclude them.
- Render supported V3 `action` and V2 `browser_action` popups with native
  controls. Use Taffy for supported flex and grid layouts. Packaged scripts
  can respond to buttons, text fields and selections and change a badge
  or title, and switch between packaged toolbar icons.
- Run each active extension in a supervised QuickJS process. Require the
  platform sandbox before sending scripts, saved data or page content.
  Give popups, backgrounds and individual documents separate contexts.
- Support packaged V2 and V3 content scripts on explicitly matched HTTP
  and HTTPS pages. Provide a bounded copy of the document tree, mutation
  observers, timers and a limited set of text and style edits. Support
  `all_frames` for JavaScript-only entries. Exclude private Spaces, internal
  pages and store listings.
- Filter tab queries, lookups and events by access. Grant `activeTab` on
  user invocation. Route `tabs.sendMessage` and `tabs.connect` to an
  extension’s own content scripts. Read its default `i18n` catalogue.
- Run V3 `scripting.executeScript` functions and packaged files, or V2
  `tabs.executeScript` files, in an isolated copy of the active top document
  after a user action. Keep extension code out of the web page’s own global.
- Support V2 background pages and scripts, V3 classic and module workers,
  messaging, ports, timers and alarms. Reclaim idle nonpersistent workers.
  Limit execution time, memory and message size.
- Keep extension storage separate by profile and installation. The
  `storage.sync` area is local to this device. Remove stored data on
  uninstall.
- Open either store from the Extensions menu. Install compatible items
  from Chrome Web Store and Firefox Add-ons listings using **Install in
  Heion**. Settings → Websites → Extensions includes direct installs for
  two counters and two site styles, plus an optional link field. Check
  CRX3 signatures and the requested ID for Chrome, or the public listing’s
  SHA-256 and size for Firefox. Downloads use bounded HTTPS requests without
  browser cookies. Keep the listing link and leave imports disabled for review.
- Hide or restore comments on a sample article and seek in a buffered video
  on `heion://updates`. Both examples run locally without changing settings.

### Engine, calls and streaming

- Update the shared engine to Servo 0.10.0 on macOS, Linux and Windows.
  [Engine revisions and patches](https://github.com/Goddv/Heion/blob/heion-v0.3.2/docs/SERVO.md)
  describe the build used by this release.
- Encode and decode WebRTC audio with ropus, keeping the Opus RTP format.
  File and streaming playback retain the platform decoders.
- Media Source playback waits at gaps, resumes when more media arrives
  and honours the latest seek during rapid scrubbing. Appending after
  `endOfStream()` can restart the pipeline at the previous playhead.
- Read metadata from the initial segment. Preserve tracks across compatible
  `changeType()` calls. Handle MP4 edit lists, signed timestamp offsets,
  sequence appends, keyframe windows and replaced frames. Streams without
  a stated end report infinite duration until the end is known.
- Stop delaying page load on attachment. Deliver abort and update-end
  events when removing a buffer during an append. Keep buffered data
  and bound audio queues when routing a stream into Web Audio.
- Wake waiting feeds when samples arrive or a stream closes. Release
  queued media, sockets and threads on removal or permanent document
  unload. Avoid lock conflicts when closing during seeks, failed appends
  and track selection.

## 0.3.1 — 31 December 2026

### Try the sidebar handle

Open Updates and press Tab until the sample handle lights up. Use the
left and right arrow keys or drag the handle. Your own sidebar stays put.

[![Keyboard focus preview in Heion 0.3.1 at night](https://raw.githubusercontent.com/Goddv/Heion/main/docs/preview/Heion-0.3.1-focus-night.webp)](https://goddv.github.io/Heion/#focus)

[See the light theme](https://github.com/Goddv/Heion/blob/main/docs/preview/Heion-0.3.1-focus-day.webp) · [Keyboard controls](https://github.com/Goddv/Heion/blob/main/docs/SETTINGS.md#resize-and-manage-tabs-with-the-keyboard) · [Tab memory tests](https://github.com/Goddv/Heion/blob/main/docs/PERFORMANCE.md)

### Try a call prompt and a reading style

Open **Updates** and choose [Camera & mic](https://github.com/Goddv/Heion/blob/main/docs/preview/Heion-0.3.1-permissions.webp).
Choose **Allow once** for the camera, then block the microphone.
In [Protection](https://github.com/Goddv/Heion/blob/main/docs/preview/Heion-0.3.1-protection.webp),
turn blocking on and off and try the reading style. Both demos run
offline and leave your permissions and sites unchanged.

### Changes

- Merge Servo upstream `2c834529f92` into the Heion fork. The fork now
  carries Heion’s engine changes as commits.
- Lay out CSS Grid Lanes (`display: grid-lanes`), new in Servo. Intrinsic
  sizes and `fr` in `repeat(auto-fill)` are still missing.
- Limit the Updates tour to the four features introduced or improved in
  0.3.1. Use the same status controls as Settings and group release notes
  by topic. Older versions remain in Release History.
- Give the sidebar resize handle a keyboard stop, visible grip and arrow
  key controls. Keep the focussed tab and its sound control in view.
- Improve focus rings and label contrast on accent buttons, selected
  tools and segmented controls in light and dark windows.
- Give light and dark windows a quieter neutral base with a smaller share
  of the Space colour. Improve clock and search contrast without tinting
  the wallpaper.
- (Windows) Keep 70% of the tint under the address field, the sidebar’s
  tool strip and other text fields, and under pinned tabs while the
  sidebar slides out over a page. The bare Mica or Acrylic used to show
  there and stood out against the quieter base in the wallpaper’s colour.
- (Windows) Lay the wash that menus, panels, dialogs, notices and tooltips
  have on macOS under their ink, and outline them as on Linux. The small
  print of a dialog had a contrast of 3.3:1 on a vivid wallpaper.
- Lay such a wash under the dialogs, menus, find bar, notices and tab
  previews Heion draws itself, on Linux and with Frosted everywhere. The
  small print of a dark dialog on a white page had a contrast of 2.7:1.
- (Windows) Keep the window’s tint in the row above a website while the
  sidebar is hidden.
- Give each script event loop its own WebGPU worker on first use. This
  keeps adapter IDs and replies separate when a page opens a sandboxed
  preview from the same host.
- Give the Split View divider, photo crop and widget layout keyboard
  controls. Close the Space picker when opening the command bar.
- Request garbage collection on the affected script thread two seconds
  after discarding a top-level document. Batch nearby discards and return
  free pages promptly on builds using jemalloc.
- Update tab titles and addresses from browser events. Drop per-tab
  activity and page resources on close. Size tab previews for the display.
- Protect pinned, loading and playing tabs during bulk and automatic sleep.
  Read the Windows working set and Linux resident memory in Tab Management.
- Use Servo’s own Cache.add, Cache.addAll and CacheStorage.match. A request
  other than GET finds a stored response only with `ignoreMethod`.
- Reuse byte-identical decoded images across live tabs from the same
  origin. Keep private browsing separate and release the pixels when
  the last reader lets go.
- Filter by awake tabs and show how many results can sleep. Try the
  Tab memory demo in Updates. Use a Rune spring for the active tab
  marker and respect Reduce Motion.
- Offer Block, Ask each time and Allow for every saved site permission,
  in Settings › Websites and the connection popover. The new answer is
  `ask` in `site-permissions.json`, which earlier versions can’t read:
  they start without saved answers. The popover shows no saved answers
  in private windows.
- Support WebRTC data channels and two-way Opus and VP8 calls with site-provided
  STUN and TURN servers. Keep calls without a server on loopback, withhold
  interface addresses and honour relay-only routing. Limit ICE to the
  default route per IP family with external servers. Add synthetic call tests
  for two browser processes and bundled media plugins. Resample 44.1 kHz
  microphones on the encoder branch and handle late player attachment.
- Track data channels before negotiation can open them. Test three
  consecutive open, exchange and close cycles on one connection. Report
  the closing state to the remote peer and handle a cancelled open.
- Ask separately before opening the camera and microphone. Group active
  devices in one address bar button using the active Space colour. Keep
  per-tab stop controls available and keep capturing tabs awake. Process
  microphone echo with Sonora using the same document’s
  remote playback as a reference. Respect `echoCancellation: false`.
- Attach both inputs before starting a local call preview. Preserve the
  device indicator when capture starts before the page body arrives.
- Send stream metadata before decoded call frames, even when the remote
  player attaches late. Limit the queue to one video frame or about 40 ms
  of audio. Release incoming tracks even if a call ends during setup.
- Keep the AppImage’s NSS and NSPR libraries with their host modules so
  calls can exchange media after connecting. Use the host’s Cairo, Pixman
  and libpng for GTK plugins. Test calls in the AppImage on both Linux CPUs.
- Bound the Web Audio microphone queue and resample to the context rate.
  Keep the audio graph running after capture ends and clear stale meter samples.
- Use Brave’s adblock-rust with bundled EasyList and EasyPrivacy rules.
  Block matching subrequests and redirects and hide matching page elements.
  Use the requesting frame’s referrer for site rules when available.
  Add a shield beside the connection icon in both address bar layouts.
  Show per-host session counts and exceptions there, with a shortcut to
  the global controls on built-in pages. Let F6 focus the connection
  icon and Tab move to the shield.
- Import [unpacked Manifest V2 and V3 extensions](https://github.com/Goddv/Heion/blob/main/docs/EXTENSIONS.md)
  with scoped styles and a subset of V3 static domain blocking rules.
  Require a separate action to enable them and keep them out of private Spaces.
- Reduce inline layout allocations in regular tabs and adjust how the memory
  allocator returns unused pages on macOS. Share compiled filter data across tabs.
- Answer open page dialogs before the engine shuts down. Quitting during
  `alert()`, `confirm()` or `prompt()` never finished.
- Create the downloads folder when it is missing. A new account without
  one could not save a file.
- Update Linux D-Bus dependencies to zbus 6.11.0, zbus 5.19.2 and
  zvariant 5.15.2. Remove the earlier zbus audit exception. See
  [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html)
  and [RUSTSEC-2026-0741](https://rustsec.org/advisories/RUSTSEC-2026-0741.html).

## 0.3.0 — 29 December 2026

### Try Heion 0.3 · Fjord

[![Heion 0.3 in light mode with the sun rising over Earth in Horizon](https://raw.githubusercontent.com/Goddv/Heion/heion-v0.3.0/docs/preview/Heion-0.3.webp)](https://goddv.github.io/Heion/#whats-new)

[01 · Day and night](https://goddv.github.io/Heion/#whats-new) · [02 · Basic and Neutral](https://goddv.github.io/Heion/#appearance) · [03 · Tab volume](https://goddv.github.io/Heion/#tab-volume)

<details>
<summary>See Horizon at night</summary>

[![Horizon at night in Heion with the aurora above Earth](https://raw.githubusercontent.com/Goddv/Heion/heion-v0.3.0/docs/site/fjord-horizon-night.webp)](https://goddv.github.io/Heion/#whats-new)

</details>

<details>
<summary>Compare Basic and Neutral on Windows 11</summary>

| Basic · Plain | Neutral · Tinted |
| --- | --- |
| [![Plain window on Windows 11](https://raw.githubusercontent.com/Goddv/Heion/heion-v0.3.0/docs/site/windows-basic-light.webp)](https://goddv.github.io/Heion/#appearance) | [![Neutral window on Windows 11](https://raw.githubusercontent.com/Goddv/Heion/heion-v0.3.0/docs/site/windows-neutral-light.webp)](https://goddv.github.io/Heion/#appearance) |

[Switch between Linux and Windows, light and dark](https://goddv.github.io/Heion/#appearance)

</details>

<details>
<summary>Try two tabs at different volumes</summary>

[![Heion Updates with Rain muted and the Chimes slider at 77 percent](https://raw.githubusercontent.com/Goddv/Heion/heion-v0.3.0/docs/preview/Heion-0.3-volume.webp)](https://goddv.github.io/Heion/#tab-volume)

[Play Rain and Chimes on the web](https://goddv.github.io/Heion/#tab-volume)
or try the silent controls in Updates.

</details>

### Changes

- Try all three features offline in `heion://updates`. Switch Horizon
  from day to night, compare window bases and adjust two silent sample
  tabs. The demos leave profile settings and live tab audio untouched.
- Heion 0.3, codenamed Fjord, updates the desktop interface. The toolbar
  moves above the page when there is room. Space switching and New Tab stay
  in reach while tabs scroll. The local macOS preview uses its own profile.
- Appearance groups the Basic and Neutral bases with the window material.
  Crisp profiles move to Neutral. The old glass backdrops become Match
  window. On Mac, a saved Frosted backdrop keeps the more opaque material.
  Scenes and photos remain independent of this preference.
- Settings and search only offer native materials when the window can
  display them. Windows checks whether DWM accepts the material. Still
  scene fallbacks stop requesting animation frames after the intro.
  Horizon and Wave use portable highlight calculations on OpenGL ES.
- Missing photos fall back to Grid in New Tab, setup and Settings,
  including the selected tile. The saved photo returns once it loads.
- Light Horizon places the sunrise above a moving cloud layer with shadows
  and a reflection on the ocean. The preview in Updates switches between
  sunrise and night. Wave threads fine lines through the moving points.
  Aurora, Tidelight and Afterglow have distinct layers. Light mode keeps
  the Space accent away from the sky behind the clock.
- The Settings selection, border and keyboard focus move together. The
  inner highlight leads slightly and settles immediately with Reduce Motion.
- Settings groups controls into General, Home & New Tab, Appearance,
  Tabs & Sidebar, Privacy & Data, Passwords, Websites and About & Updates.
  Profiles has its own entry. History and Downloads keep their own pages.
- Settings search uses task labels and aliases. It no longer draws controls
  offscreen or reads the text of saved accounts and site records to find
  matches. Customise layout clears a previous search before navigating.
- Clearing history asks for confirmation and explains that it also resets
  saved site zoom levels.
- Updates, Tab Management and wallpaper downloads share icon buttons,
  including keyboard focus, hover feedback and wrapping for long labels.
  The primary action on Updates follows the current accent.
- Built-in pages reserve room for the expanded scrollbar beside the cards
  so it leaves their borders and controls visible.
- The sidebar toggle, tab search and tab overview sit together beside
  the window buttons. Their alignment is automatic across presets and
  existing profiles. If space runs out, they move below the window buttons.
- First run previews the current Space, window style and search engine.
  Keyboard and pointer users can revisit completed steps from the progress
  rail. Fjord shares Horizon’s animated aurora and reflects it on the water.
- On macOS, New Tab, Settings and setup can play local Apple aerials or
  download a selected movie to the profile cache. Video-only playback
  wakes a sleeping event loop when a frame is ready and pauses out of view.
  The original footage is rendered in sRGB without a colour overlay.
  Reduced motion keeps a single frame.
- The floating sidebar clips its glass to its rounded edge. Both upper
  corners sit flush under the toolbar in edge-to-edge mode. Page highlights
  and shadows use the same corners as the frame.
  Hover light stays inside rounded Settings cards.
- Filter History by date or site, search Downloads by file or site, and
  find a playing or sleeping tab by Space or folder. Page and tab
  searches stay within the current browsing mode.
- Switch between web search, open tabs and actions in the command
  palette. Controls respond to keyboard focus, reduced motion and long
  labels. New Tab follows the system appearance with paired landscapes.
- Settings keeps live layout previews and a labelled category picker in
  narrow windows. Find targets the current page. Tab Management keeps
  bulk actions within the filtered results and preserves the first copy.
- Follow desktop motion settings on Windows and Linux, retain the saved
  animation speed, and use Segoe UI Variable or Segoe UI on Windows.
- Cache Storage supports `match`, `matchAll`, `add` and `addAll`. Batch
  downloads commit together after all fetches and duplicate checks pass.
  Lookups respect request options, response filtering and exact cache names.
- For seekable files, GStreamer checks for a known duration before sending
  the initial metadata event. For Media Source, the element uses a finite
  duration supplied by the page if the first player update omits it.
  Open-ended streams still report an infinite duration.
- Debian, RPM and Arch packages declare the X11 libraries loaded by winit.
  The AppImage CI runner installs the same libraries. Launch checks wait
  for the local test page and tolerate legacy X11 window title encoding.
- On Linux, Restart to Update uses the path saved at launch. After apt or
  dnf replaces the running executable, Heion can reopen the new package
  even when the kernel marks the previous file as deleted.
- The build resolves the HTTP loader and module evaluation changes together.
  It keeps Servo’s asynchronous error reporting for JavaScript modules,
  including modules that use top-level `await`.
- Servo now computes ordered list markers and CSS counters. Layout updates
  affected boxes when the counter values change. Supported features include
  `start`, `reversed`, `value`, predefined number styles and `symbols()`.
  `@counter-style` rules and `contain: style` are not supported.
- The tab speaker reflects audible media across frames. Muted media, zero
  volume and video without an audio track report silent playback. Playing
  tabs stay awake either way. Web Audio alone still shows no speaker.
- Each tab has its own volume. Its speaker has fewer waves at a lower
  volume and opens a slider in place, like the zoom figure in the address
  field. A second click on the speaker mutes the tab. The arrow keys, a
  screen reader and the far end of the slider work too, and unmuting brings
  back the last level. The choice is saved with the tab. The engine gives
  every player its own GStreamer volume element and scales the output of
  Web Audio, on top of what the page sets. The slider’s position is squared
  first, so half way sounds about half as loud. Without
  `WebView::set_volume()` in the engine the speaker is only a sign. In Tab
  Management the same control replaces the mute button.

## 0.2.9.3 — 28 December 2026

- The interactive Updates page follows Heion’s light or dark appearance.
  Its action buttons use the platform field radius for the fill, hover
  outline and keyboard focus ring.
- The macOS dark Dock icon and the fallback ICNS now use the same margins
  as the layered app icon at each packaged size.
- After a seek, the GStreamer Media Source feed waits for the requested
  audio and video before queuing a later buffered range. This fixes a stall
  when seeking backward into a gap on YouTube. Added a local regression
  check that appends the missing fragment after seeking.
- IndexedDB now creates its tables and initial version in one transaction.
  A site can retry a first open after a crash. Empty or corrupt files no
  longer block listing healthy databases or explicit deletion. Opening a
  database with missing metadata never resets existing records. Listing
  databases after a crash lets SQLite recover a pending journal before
  reading the last committed version, without creating any missing files.
- After a restart, `indexedDB.databases()` includes committed databases
  on disk and `deleteDatabase()` removes them even before the first open.
  A site can start fresh if its database folder was removed externally.
- Privacy settings explain which storage types the browser clears.
- After moving or copying a profile, Servo resolves site databases under
  that profile’s current storage directory. Opening, measuring or deleting
  a database no longer follows the original profile’s saved path.
- Aborted IndexedDB transactions reject outstanding requests in order with
  `AbortError`. Late results cannot fire a success event, and the abort
  event bubbles from the transaction to its database.
- Servo now commits IndexedDB records, generated keys, schema changes and
  database versions together. Aborting a transaction or discarding a page
  rolls back unfinished writes. A commit already submitted still finishes.
- Overlapping writes allocate keys in storage order. Opening an older
  database advances stale counters past existing numeric keys. This repair
  cannot reconstruct records lost before the fix. On downgrade, older builds
  can omit generated key properties when reading new records.
- GStreamer keeps the Media Source feed lock alive until its playback task
  finishes. This fixes a crash when closing a playing stream or quitting.
- Close Duplicate Tabs preserves distinct paths, queries and fragments
  ending in a slash. An HTTP or HTTPS origin still matches its root URL.
- Updates includes an offline failed-save simulation and a shortcut to
  the privacy settings for stored site data.
- Servo releases unfinished IndexedDB transactions when a document or
  worker goes away. Overlapping reads can proceed after navigation, including
  the read that populates YouTube’s menu. Explicit commits finish first.
- Updates includes an interactive icon preview and shortcuts to try the
  YouTube controls and navigation in new tabs.
- Inline SVGs with explicit `xmlns` attributes render again. Servo removes
  redundant default namespace declarations from the copy it paints after
  expanding `<use>`, leaving the live DOM unchanged. This also covers nested
  SVGs and HTML inside `<foreignObject>`.
- Inline SVGs copied from templates, cloned or imported from another document
  retain their viewBox proportions. Removing the viewBox resets the ratio.
- Click a playing tab’s speaker or right-click a tab to mute it. Muting
  leaves playback running and preserves each player’s own sound setting.
  The tab stays muted through reloads and navigation.
- Press ⇧⌘A (Ctrl+Shift+A elsewhere) to find open tabs by title, address
  or Space. Regular and private Spaces have separate results.
- `Element.animate()` and `new Animation()` draw their in-between values, and
  `getComputedStyle()` reports them. The Servo fork computes keyframes against
  the element's style and combines all script animations of an element before
  layout, with per-keyframe and overall easing (including `linear()`), delays,
  iterations, direction, fill, `composite`, missing first and last keyframes,
  shorthands, logical and custom properties. They apply above CSS animations
  and below `!important`, and start no CSS transitions
  (`patches/stylo/0004-script-animations.patch`). `commitStyles()`,
  `persist()`, `replaceState` and the `remove` event work, and playback events
  are sent in the order they were scheduled. Effects on pseudo-elements are
  not drawn yet, and `getAnimations()` is still missing.
- `background-clip: text` and its `-webkit-` form paint a background only
  inside the letters. The Servo fork draws the text of the box and its
  descendants, with decorations and ellipses, into a mask with WebRender's own
  glyph rasterizer, and clips the background layers to it. Layers may mix
  `text` with other values, and the mask is rebuilt only when the text, its
  size or its position in the box changes. Emoji become silhouettes in the
  background's colours. Dotted, dashed and wavy decorations are drawn as
  solid lines (`layout.css.background-clip.text.enabled`).
- `background-blend-mode` blends the background images with the element's
  background colour too, not only with each other.
- Pinning a tab keeps it in Open tabs when the pinned grid is hidden.
  Sidebar tools wrap at narrow widths, and offscreen tabs no longer wake
  the window to draw loading spinners.
- The address bar accepts text pasted immediately after ⌘L. Zoom controls
  fold away after a reset, favourite names fit their tiles, and download
  menu commands remain clickable beyond the card.
- Playback state belongs to each tab. A title or position update in one
  tab can no longer move another tab's speaker or make it eligible for sleep.
- The tab speaker stays on while any player on the page or in an embedded
  frame is playing. It clears when the last player pauses, finishes,
  disappears or releases its source.
- The GStreamer player keeps the last frame and playback position at the
  end of the stream. It defers the backend pause that rewound the video
  until the page actually seeks. Looping and replay remain available.
- Seeking back in a stream can now interrupt a pending jump to a section
  that has yet to load. Repeated seeks wake the media feed immediately
  and no longer need another frame from the old position to finish pausing.
- History lays out only the rows in sight and keeps its grouping until the
  history, the query or the day changes, so a full history of 20,000 visits
  scrolls smoothly. Visits older than yesterday show their date, and a row
  stays highlighted while the pointer is on its remove button.
- Downloads, Tabs and Updates answer the pointer and show keyboard focus on
  every control. Download progress runs smoothly and has round ends, with a
  moving bar while the size is unknown, and rows out of sight are not drawn.
  A release opens from anywhere along the top of its card.
- Settings show the five animated backdrops in one row, place the language
  menu beside its name and keep the chosen base in line with the others. In
  light mode, finished first-start steps are clearer than those ahead.
- The offline fixture in `tests/animation` checks eleven JavaScript animation
  libraries during playback and tab switches. Its npm dependencies stay
  outside the app.
- An `<img>` with an SVG that has a `viewBox` but no `width` or `height` is
  sized by its shape alone, as in Chromium: it fills the width of its
  container. It took the size of the `viewBox`, so a logo drawn on a 24 by 24
  grid came out 24 pixels wide. `naturalWidth` and `naturalHeight` give the
  shape fitted into 300 by 150, `object-fit: none` and `scale-down` fit it
  into the box, and `srcset` density no longer shrinks it. In a CSS grid an
  inline `<svg>` like this fills its cell too, instead of being 300 pixels
  wide.
- An SVG in a box of another shape than its `viewBox` keeps its proportions
  and follows `preserveAspectRatio`, as in Chromium. This covers `<img>`,
  inline `<svg>`, backgrounds and masks. It was stretched to the box, so a
  wide logo in a square box came out narrow and tall. Percentages for the
  `width` and `height` of an SVG with a `viewBox` no longer distort it.
- Merged Servo upstream through `5e3bb32df57`, including queued script
  execution and the getter for `RTCPeerConnection.connectionState`.

## 0.2.9.2 — 28 December 2026

- (Windows) Adaptive video plays: Media Source Extensions, which YouTube and
  most video sites stream through, are on. Windows builds were held at
  GStreamer 1.22.8, Servo's own pin, and MSE needs 1.26. They now build with
  the official 1.28.10 (`scripts/windows/install-gstreamer.ps1`), the version
  macOS and Linux use, and ship its MSE library built with Heion's patch
  (`scripts/windows/build-gstreamer-mse.ps1`).
- (Windows) The engine also loads the Opus parser and the dav1d decoder.
  Without the parser `canPlayType` turned down WebM with Opus sound, though it
  played; without a decoder an AV1 file played its sound over an empty
  picture. AV1 through MSE stays off, as on macOS.
- (Windows) A package carries the GStreamer plugins the engine loads and the
  libraries they import, found with `dumpbin`, instead of the whole SDK. The
  launch check also fails a build that does not stream H.264 and VP9.
- (Windows, Linux) A double click on the top strip of the window maximises it
  and a right click there opens the window menu. The strip that moves the
  window took drags only, and egui gives no click to what lies under such a
  widget, so the title bar below never heard them.
- (Windows, Linux) The minimise, maximise and close buttons never cover a
  website. They stand in a top row of the window's own (`ui::WINDOW_ROW`, 40
  points), level with the sidebar's buttons and made of the same material,
  and a website starts below it in every layout and page frame. Before, that
  held only for the Card frame on Windows: on Linux the buttons lay over the
  page's top right corner, and Full Page and Edge to Edge put them there on
  both. A desktop that puts its buttons on the left gets the row only while
  the sidebar is away. Windows' buttons are as tall as the row, 40 points
  instead of 32, which puts their glyphs in line with the sidebar's. Heion's
  own pages still run to the top of the window in Full Page, and in a card
  they start 40 points higher than on Windows before, where they kept clear
  of the buttons twice. All of it is compiled for the two systems only
  (`cfg(not(target_os = "macos"))`); the Mac's page is as it was.
- Every element rounds the way its system does. An element says what it is (a
  `Tier`) and one table per system, `theme::CORNERS`, says how round that is:
  WinUI's 4 and 8 points on Windows, where nothing is a capsule any more,
  libadwaita's 9, 12 and 15 on Linux, and the Mac's own. Before, buttons,
  fields, cards, menus and tooltips on all three had the Mac's corners, many
  of them as numbers in the drawing code. The highlight under the pointer and
  the moving outline take the element's own corner.
- (macOS) A page flush with the window's edge rounds at 16 points, as windows
  have since macOS 26, and at 10 on older ones. It took 10 everywhere.
- Removed the corner scale (`Appearance.corners`, `Radii::scaled`), which no
  setting reached any more.
- (Windows, Linux) The first 14 points of a website take its drags again:
  the row above is there to move the window by.
- The command bar completes an address. When what is typed starts the host of
  a visited site, the rest is filled in as selected text and Return opens it;
  the search stays one row below. It searched for `git` before, however often
  github.com was visited. Nothing is completed right after a deletion, while
  an input method is composing, or after a space or `>`. Rows show the site's
  icon and host, and ⌘Return opens a row in a new tab.
- A page that is loading can be stopped (`UiAction::StopLoading`, Servo's new
  `WebView::stop`). The sidebar's reload button becomes Stop, and ⌘., Escape
  and View › Stop Loading do the same. Escape stops only what the page leaves
  unhandled. A click while the button changes does nothing, so a double click
  on Reload does not stop the page.
- A link opened with ⌘ (Control elsewhere), the middle button or the
  right-click menu loads behind the page in front; with Shift it comes to the
  front. Every new view came to the front before. Such a tab counts as just
  seen, so it is not put to sleep before it has loaded.
- A plain click no longer opens a link in a new tab after ⌘Tab or ⌘L. The
  engine counts a modifier as held from the keys a page gets, and never saw
  one released in another app or in the command bar. Choosing Undo, Redo or
  Select All from the Edit menu left ⌘ held the same way, and a ⌘ pressed
  outside the page was missed. Heion now corrects the engine before a click
  and when the window loses focus.
- Page zoom is kept per site (`src/site_zoom.rs`, `site-zoom.json`) and
  applied when a page's address changes, in every tab of that site. Zoom
  belonged to the tab before, so it followed the tab to other sites and was
  lost with it. Clearing the history or a site's data forgets it, and a
  private Space's changes go with the last private Space.
- In dark mode a page that declares no `color-scheme` is light. Servo gave it
  the user's preferred scheme, so its default text, links and form controls
  were made for dark whatever background it had, and a white page without a
  text colour showed `rgb(232, 232, 232)` on white. `<meta
  name="color-scheme">` now counts for the page's colours, with any value the
  property takes; only `dark` or `light` alone did anything before.
- A page without a background is painted on its scheme's `Canvas` colour, as
  the specification asks, not on Heion's own. So is a frame whose scheme
  differs from its `<iframe>`; other frames stay see-through. Until a page has
  something to show it keeps Heion's colour, so loading does not flash white.
  Plain text, pictures and the engine's own pages follow the chosen scheme.
- A tab no longer goes back to loading for good when a loaded page replaces its
  `<body>` or parses HTML with `DOMParser`.
- An image or frame is repainted with its element's new style when only colours
  or visibility changed; it kept the old one until the next layout.
- The mouse's Back and Forward buttons go back and forward anywhere in the
  window, and a middle click on a tab closes it.
- (macOS) ⇧⌘[ and ⇧⌘] select the previous and the next tab, matched by the
  keys' places.
- (Windows, Linux) The sidebar's tooltips and the note about saved logins name
  Control shortcuts. They showed the Mac's.
- A session file that does not parse is copied to `spaces.json.recovery-N`
  before a new one is written over it. If it cannot be read or copied, Heion
  leaves it alone and saves no session in that run.
- Private Spaces keep to themselves. Their downloads have a list of their own
  that is never written to the profile, and the ones still running stop when
  the last private Space closes. Permission answers from regular browsing are
  not used in them, the command bar offers nothing from the history or from
  regular tabs there, a tab cannot be moved in or out, and no tab pictures
  are taken. A new page joins the Space of the page that opened it, not the Space
  in front at that moment.
- Split View keeps both panes awake until it ends. A page going fullscreen
  hides the other pane, and moving the window to a display with another scale
  updates every tab.
- Tab pictures are taken only for tabs that show one, include a page that has
  stopped changing, and are let go after the frame that last used them.
- Turning off Save files without asking where now opens a folder chooser
  after you approve a download. Cancelling leaves the file unsaved. A
  one-time folder choice leaves the configured download folder unchanged.
- Downloads and History shorten long names to the room there is instead of
  letting them run under the buttons, say so when a filter or search finds
  nothing, and give every row and button a name for VoiceOver and the
  keyboard. The clear button is offered only when something has finished.
- A profile named Photos no longer shares its folder with the profiles'
  photos, which deleting it removed. The photos move to `.photos`.
- Remind Me Later about an update works with weekly checks and with automatic
  checks off, and reminds once.
- (Windows) The installer records the files it installs, and an update or
  uninstall removes only those. The uninstaller deleted the whole folder it
  was installed in, whatever else was there. A release leaves Windows out when
  one of its checks fails, instead of shipping what had been built.
- Known issue. YouTube often stops loading after about a minute of video, and
  a jump further on ends in an error: 10 of 13 runs on Windows, and one of
  seven on the Mac with the Opus parser added. Not tried on Linux. Every
  request in the logged runs succeeded, and Edge plays the same page. The
  likely cause is YouTube's own check of the player, which is not proven.
- (Windows) The one-step installer (`-install.exe`) works when it is started
  from PowerShell 7. It inherited that shell's `PSModulePath`, so the Windows
  PowerShell it runs had no `Cert:` drive and could not trust the certificate.
  CI started it that way and installed the MSIX directly when it failed; it now
  stops there and prints the installer's log.
- Merged Servo upstream at 3033ba4e93f. SVG images are read with usvg 0.51,
  which follows `pathLength` on more shapes and fixes several filters. A very
  large value in a month field no longer crashes the page, nor does loading
  `about:srcdoc`, and a sandboxed frame's limits are checked when it
  navigates. A WebGL page keeps its framebuffer bindings from one frame to
  the next. Site storage uses rusqlite 0.44. Fonts draw true small capitals,
  underlines no longer reach list markers outside the text, service workers
  get their `install` and `activate` events, and `Cache.delete()` works. Stylo
  moves to 6eb34ea2550; Heion's three patches apply unchanged.
- An inline block with an underline of its own does not take its parent's too,
  and a service worker reading `registration` keeps the workers it knew. Both
  came with this Servo merge and are fixed in the fork.
- Jumping ahead in a streamed video works when its file states no length, as
  fragmented H.264 often does not. GStreamer's MSE library put the demuxer's
  running count, 5 seconds after one fragment, in place of the duration the
  page had set, so `currentTime = 42` was cut to 5 and playback stayed there.
  An init segment now fills in a duration only while there is none. After
  that it only grows, to hold what was appended beyond it.
- A jump while the page appended data could freeze the page for good. The
  append held the source buffer's track lock while it asked the media source
  for its position, and the seek took the two locks the other way round.
- A stream no longer fails to start now and then, most often the first one
  after launch. `msesrc` handed its first buffer to an element that was linked
  but not started yet, took the refusal for a flush and stopped feeding both
  audio and video. It now offers the buffer again. With ten copies running at
  once, 5 of 24 starts stalled before and none of 90 after.
- (macOS, Linux) Opus streams through MSE, as it does on Windows.
  `MediaSource.isTypeSupported('audio/webm; codecs="opus"')` was false because
  MSE needs GStreamer's `opusparse`, which the macOS bundle left out and the
  Linux build of GStreamer did not enable. Both carry it, and the engine loads
  it on macOS from the plugin list it shares with Windows.
- `tests/rendering/media-source.html` checks the formats, the duration rules
  and a jump past the buffered end.
- Cancelling the first piece of a stream works when it is still being read.
  The demuxer's type detection could still hold the short init segment, so
  the cancel threw `InvalidStateError` and the next piece had no track. The
  append pipeline is told the MP4 or WebM type up front instead.
- `ended` and `paused` turn true when a stream ends between two of the
  player's position updates, as some Opus audio does. The `ended` event fired,
  but the position stayed a fraction of a millisecond short of the end.
- `SourceBuffer.abort()` ends an append at once, as the specification asks, so
  a player can append again in the same step. The cancelled append still gets
  its own `abort` and `updateend`, and `abort()` during `remove()` is refused.
- Brazilian Portuguese (`pt-BR`), complete, by
  [@jlucfarias](https://github.com/jlucfarias)
  ([#21](https://github.com/Goddv/Heion/pull/21)).
- (Linux) D-Bus goes through zbus 6.9, which fixes RUSTSEC-2026-0724: one
  message with an unknown header field cut Heion off from the desktop until it
  restarted. zbus 6 has no blocking API, so `src/freedesktop.rs` runs its
  async one with `zbus::block_on` on the threads it already had. It also
  listens before it asks: a theme change during startup, or an answer to the
  first notification, could be missed. AccessKit still needs zbus 5, so the
  audit excuses it; the exception for RUSTSEC-2026-0459 is gone.
- (macOS) Sparkle 2.11.1. It hardens the code that applies a delta update and
  decodes signatures against damaged input
  ([GHSA-gp69-q8j4-86h7](https://github.com/sparkle-project/Sparkle/security/advisories/GHSA-gp69-q8j4-86h7)).
  Both of Heion's Sparkle patches apply unchanged.
- Refreshed `Cargo.lock`: 117 compatible updates, among them tokio 1.55,
  hyper 1.13.1, aws-lc-rs 1.20 and usvg and resvg 0.51, which the lock file
  held at 0.50 while the engine asked for 0.51. The audit no longer excuses
  RUSTSEC-2023-0071: Servo uses rsa 0.10, which has the fix.
- An SVG with a `viewBox` but no `width` or `height`, used as a CSS mask or
  background with the default `auto` size, fills its box as `contain` does.
  It was drawn at the size of its `viewBox`, so an icon could shrink to a dot
  in the corner of its box or, as a background, to a grid of dots. One with
  an extreme aspect ratio no longer crashes the page as a background or a
  border image.

## 0.2.9.1 — 23 December 2026

- (Windows) The window follows the pointer however long a frame takes. A drag
  was only found once egui had drawn a frame with the press and another with
  the movement, so with frames of 80 to 160 ms, as in a virtual machine, a
  quick drag was over before it began and a longer one started late. The
  event loop now goes by the last frame's layout (`ui::moves_window`) and
  hands the drag to the system as soon as the pointer has moved, with the
  window put back under the point that was pressed. The backdrop holds still
  while the window moves if frames are slow.
- (Windows) A click can no longer stop the window from moving. A drag handed
  to winit once the button was already up started no move loop, so winit's
  `dragging` flag was never cleared and it ignored every drag and resize
  until a restart. A click on the top edge that ended before its frame was
  drawn was enough. `src/window_drag.rs` hands a drag over only while the
  button is held, and ends one that never began.
- (Windows) A drag that crosses the window's edge goes on, where it used to
  be taken for the start of a resize and dropped.
- The Servo fork merges upstream at f953ea50250. It ships CSS
  `field-sizing`, takes link colours from the system palette, lines buttons
  up by their text, honours `align` inside tables, adds `Cache.put()` and
  makes WebGL 1 vertex array objects work on macOS. The merge needed small
  conflicts resolved and no change to the fork's patches.
- A page whose load is given up counts as loaded. Servo now reports such a
  load as `Stopped`, as when a link turns out to be a download, and Heion
  took anything but `Complete` for still loading, which would have left the
  tab's spinner turning.

## 0.2.9 — 22 December 2026

- The new tab page has two scenes the GPU draws, Horizon and Wave, beside
  the backdrops it had. Horizon is a planet's rim under an aurora, with
  stars, town lights and a meteor now and then. Wave is a sheet of about
  ten thousand points lit from its crest. `src/scene` runs them in an egui
  paint callback: the sky is one fragment shader, over a haze drawn at a
  lower resolution, and the wave is a point grid moved in its vertex shader.
  A frame costs about 1.8 ms for Horizon and 1.1 ms for Wave at 3400 × 2014
  on Apple Silicon. Both follow the pointer, answer a click with a ripple
  and have a light variant. Where the shaders do not build, and in
  thumbnails, a still made on the CPU stands in.
- The page around them is new: a large thin clock (heavy, and set beside the
  cards, on Wave) that comes into focus digit by digit, the date and a
  greeting, and a search pill that unfolds. Cards arrive one after another,
  stand along the planet's curve or staggered on Wave, and lean with the
  pointer. New profiles start on Horizon with four cards in a row.
  `DEFAULTS_REVISION` 2 moves a profile once: a card layout that was never
  changed becomes the new one, and Grid becomes Horizon.
- First-run setup is rewritten as one continuous shot over the new tab
  page's own backdrop. It gains a Backdrop step, whose choice cross-fades in
  behind the page as it is picked, and a Search step for the default search
  engine. The camera moves with each step, the sun rises on the last, and
  the scene carries on into the first new tab. Return goes on and Escape
  goes back. With animation off or Reduce Motion on, each step is simply
  there.
- First-run steps are a title and their controls. The subtitles, notes and key
  hints are gone, with their strings in all five languages; the progress line
  names a step when it is pointed at. The setup screen now enables the window's
  own glass, so Frosted and Liquid Glass show the desktop there too.
- `Appearance::base` replaces the ground colours. The bases are Basic, Neutral
  and Crisp, in light and dark. Basic takes none of the accent; Neutral and
  Crisp take it at the default strength. The accent strength slider is gone,
  as the base decides this now: a saved strength of nought opens on Basic, and
  any other goes to the default. Of the saved ground colours only Crisp is
  kept; the rest open on Neutral.
- Search engines show their own icons (`src/engines.rs`): in the address pill
  on a new tab, the address bar while what is typed would be a search, the new
  tab page's field and its menu, first run, and Settings. An address gets a
  globe instead. The icons ship in `assets/engines`, so no engine is contacted
  to show one.
- The light theme is reworked. `Look::new` builds a scene's daytime colours
  from the accent and its neighbours on the colour wheel, where it used to mix
  the accent into teal, and Horizon's sky, aurora and sea and Wave's ground and
  points are painted from them at a strength that shows. Aurora, Tidelight and
  Afterglow (`newtab_wallpaper::stops`) get pale versions with some of the
  accent, so `NewTabBackground::pictured` is true of them only at night and the
  text on them is dark by day. Grid's dots are darker.
- Light pages have a ground of `mix(white, bg, 0.80)` under white cards, where
  it was 0.28 and nearly white itself, and hairlines are a step darker.
- `Palette::accent_ink` is the accent for words, icons and marks: by day it is
  deepened until it reads at 4.5:1 on the chrome. `Palette::ink_on` picks
  whichever ink reads better by day, so a button in a deep accent has white
  text rather than black.
- The Mac's glass gets a wash of the window's colour by day
  (`frame::day_wash`), in the sidebar and on the Frosted and Liquid Glass new
  tab pages. Over a dark desktop the glass was nearly as dark as the text on
  it. (macOS)
- Backdrops are grouped as animated, static and yours. Pictures are a library
  (`src/pictures.rs`): each can be renamed, dimmed, blurred, refocused,
  replaced or deleted. The one picture an older profile had becomes the first.
- One light follows the pointer across the interface
  (`heion-core/src/rim.rs`) and lights the edges near it in the accent colour:
  cards, fields, buttons, menus, tabs and the sidebar. It asks for frames only
  while a surface near it is changing.
- The new tab page and first run take their glass from the backdrop: frosted
  on Frosted, Liquid Glass on everything else.
- Settings, first run and the internal pages share one set of buttons, fields,
  switches, sliders and segmented controls (`src/widgets.rs`).
- `overlay_glass::Surface::fade` fades a native Liquid Glass or Mica surface
  with what stands on it. Pictures taken with `HEION_SHOT` draw their own
  glass, which macOS composites outside the window's picture.
- An inline SVG that changes no longer flickers. Every change to its subtree
  used to evict the rasterized image at once, so nothing was painted until the
  new one had been serialized, parsed and rasterized, and an SVG that kept
  changing restarted that work each time and stayed blank. The Servo fork now
  keeps painting the last finished image until its replacement is ready, and
  lets a load or rasterization in progress finish before it starts the next.
  The image cache keeps the two newest generations of each SVG.
- Elements nested inside an inline SVG get computed styles, and gradient
  stops resolve `var()` in `stop-color` and `stop-opacity`. Both used to fall
  back to black. The stop properties are behind a new
  `layout_css_svg_properties_enabled` preference, which Heion turns on. The
  background of GitHub's homepage, which adds and removes squares as the
  pointer moves, hit all of these and flashed between black and white. CSS
  `opacity` and CSS animations on elements inside an inline SVG are still not
  applied.
- The Servo fork merges upstream `cf784611a8f`: `Document.parseHTMLUnsafe()`
  and its relatives take `TrustedHTMLParserOptions`, attribute changes no
  longer copy the old value, and `_self` targets are told apart from the
  current navigable. `touch-action` follows the chain of elements under the
  finger, and `opacity`, `filter` and their like apply once to a table rather
  than twice. The merge needed no changes to the fork's patches.
- Elements inside an inline SVG can take focus, and `innerText` includes the
  SVG's text. Never-rendered elements such as `<defs>`, `<mask>` and
  `<title>`, and everything in them, stay out of focus, `innerText` and the
  accessibility tree.

## 0.2.8.2 — 21 December 2026

- Web Animations play. The Servo fork implements the playback model of
  `Animation`: `play()`, `pause()`, `finish()`, `cancel()`, `reverse()`,
  `updatePlaybackRate()`, `persist()` and `commitStyles()`, with `id`,
  `startTime`, `currentTime`, `playbackRate`, `playState`, `replaceState`,
  `pending`, the `ready` and `finished` promises, and the `finish` and
  `cancel` events as `AnimationPlaybackEvent`. `Element.animate()` now sets
  the animation's `id` and plays it, `KeyframeEffect` applies its timing
  options, and `getComputedTiming()` reports the effect's real end time,
  active duration, local time, progress and iteration. Animations made from
  script keep the document's animation frames running while they have a
  pending task or are heading for their end. Their effects are not yet
  composited into style, so an element is drawn with its own style while
  its animation runs; `commitStyles()` writes the keyframe nearest the
  animation's progress. With these methods in place, the bundled Web
  Animations polyfill no longer loads. GitHub's signed-out homepage calls
  `pause()` and `play()` on the fade-in it starts for each image; both used
  to throw, which sent React into an update loop that left the page blank,
  with or without the polyfill. The homepage's headline also waits for
  `document.fonts.ready`, which Servo resolves only after the load event,
  and the load event waits for the hero `<video>` to reach its first frame:
  a build without the `media` feature never gets there, so the headline
  stays hidden in such builds. Releases are built with media.
- A video plays after a seek. Seeking makes the GStreamer player buffer,
  which lowers the element's ready state to `HAVE_CURRENT_DATA`; the
  player's paused report when the seek completed raised it only from
  `HAVE_METADATA`, so the element stayed blocked, `play()` fired `waiting`
  and the player was never asked to play. The paused report now raises
  `HAVE_CURRENT_DATA` too. GitHub's homepage seeks its hero video to 0
  before playing it, so it froze before its first frame. The media-element
  WPT suite gives the same results as before the change.
- The Servo fork merges upstream `1884f3b2cd8`: `RTCPeerConnection` gains
  `getConfiguration()` and `setConfiguration()`, and servoshell gains a flag
  that checks the storage backend's SQL at startup. The merge needed no
  changes to the fork's patches.
- The Servo fork also merges upstream `e53adb5c1d0`, which turns a URL's
  scheme into an enum. The fork's spelling of the cross-origin resource
  policy and `Origin` header checks conflicted with it; they now compare
  against `Scheme::Https`. Upstream also updates the `RTCRtcpMuxPolicy`
  enum.
- The sidebar keeps its glass while the address is edited. Surfaces under an
  egui modal are drawn flat, so a flat dialog can cover them, and the command
  bar is a modal: the sidebar fell back to its flat tint, which on macOS has
  no blur behind it, and the page showed through sharp. A modal that is native
  glass itself is presented above the surfaces beneath it, so they now stay
  native under it (`overlay_glass`). Flat dialogs, such as Settings'
  confirmations, still flatten what is under them.

## 0.2.8.1 — 21 December 2026

- The engine allocates through jemalloc, as servoshell and Firefox do,
  rather than the platform's malloc. Heion depends on `servo-allocator` with
  `use-jemalloc`, which Servo itself already links but had left on the
  system allocator, since only servoshell turned the feature on. On an M-series
  Mac, building 20,000 DOM nodes takes about 10% less time and forced restyles
  about 20% less. Script-heavy work such as JSON is unchanged, because
  SpiderMonkey has its own allocator. Windows keeps the system allocator,
  because `servo-allocator` does not build jemalloc there.
- Frosted glass is blurred on the GPU. The page copy under a floating card,
  and the copy a page transition dissolves from, used to be read back with
  `glReadPixels` on every capture, blurred on the CPU, and uploaded again,
  about eight times a second while a card was open. It is now blitted
  down, run through a separable Gaussian shader, and handed to egui as a
  native texture (`src/blur.rs`), every frame and without a stall. Only the
  8×8 lightness map that picks the text colour still reaches the CPU: it is
  read from a 64-pixel copy through a pixel buffer and a fence, at most every
  120 ms, and never waited on. A mip level would be the obvious source, but
  on macOS's GL it returned the chrome's colour and none of the page. If the
  shader will not build, the old CPU path still runs. On macOS the native
  overlays draw most cards, so this path mostly serves Linux, Windows and
  page transitions.
- The Servo fork merges upstream `0288ad1aa96`: tighter WebGL extension
  checks and fewer copies when unpacking pixels, GStreamer started only when
  media first plays, `FontFaceSet.clear()` keeping CSS fonts and removed rules
  dropping their font faces, a disk cache that evicts oldest first, and
  validated WebRTC ICE server URLs. The merge needed no changes to the fork's
  patches.
- A mouse wheel scrolls smoothly: each notch glides the page to its next
  position over about 150 ms, rather than jumping 38 pixels at once, and
  notches in quick succession run together into one motion. Trackpads were
  already smooth and are unchanged. The Servo fork animates wheel events an
  embedder marks as smooth (`WheelEvent::with_smooth_scrolling`) in the
  renderer, after script has seen the event, and keeps an animation on the
  scroll container it started in. Heion marks line-based wheel input,
  unless the new Settings › Appearance › Motion › Smooth scrolling switch
  is off, Motion's settle time is zero, or macOS asks to reduce motion.
  Keyboard scrolling still jumps.

- `-webkit-line-clamp` works: text clamped to a number of lines stops after
  them and ends with an ellipsis, as in Chrome and Firefox. GitLab's commit
  titles, and the card titles and summaries many sites clamp the same way,
  wrapped over as many lines as they needed. The Servo fork now lays out the
  legacy `display: -webkit-box` as a flex container, which the clamp needs,
  and a new Stylo patch (`patches/stylo/0002-webkit-box-and-line-clamp.patch`)
  parses `-webkit-line-clamp` and the `-webkit-box-*` properties. 65 more
  web-platform tests pass in the clamp, legacy box and parsing suites; four
  that passed only because `-webkit-box` was ignored now fail, among them a
  `<fieldset>` with `display: -webkit-box`. An ellipsis is drawn only when
  the clamped paragraph continues, not when the content after the last kept
  line is in a later block.

- Flex rows no longer overflow when one item can wrap and another cannot
  shrink. The Servo fork computed a flex container's intrinsic width with the
  spec's ideal algorithm, which the spec itself calls not Web-compatible: one
  fixed item kept every other item at its full text width. It now sums the
  items' contributions, as the other browsers do. GitLab's last-commit title
  ran under its Verified badge.

- Module scripts that `await` at their top level no longer report
  "uncaught exception: undefined" as soon as they start. The Servo fork read
  the still-pending evaluation promise as if it had failed; it now reports the
  module's error only if the promise rejects, with the real message and
  location. X's entry module awaits at its top level and logged the error on
  every load. Microsoft's carousel and telemetry errors are the site's own:
  Chromium logs them too.

- Web Locks: the Servo fork implements `navigator.locks` in windows and
  workers, with `request()` (exclusive and shared modes, `ifAvailable`,
  `steal`, `signal`) and `query()`. Notion threw on `navigator.locks` being
  undefined. Each origin's lock manager runs on a thread in Servo's storage
  component, so tabs and workers in any process share it. A document releases
  its locks when it unloads, a worker when it shuts down, and a page's
  dedicated workers release theirs with it; `Worker.terminate()` now wakes an
  idle worker so that it does shut down. 479 web-locks WPT subtests pass; the
  rest need back-forward cache eviction, partitioning, storage buckets or
  service worker client ids. The web API fixture checks queueing, shared
  locks, `ifAvailable` and `query()`.
- HTTPS responses without a `Content-Length` that end when the server closes
  the connection no longer fail when the server skips TLS `close_notify`, as
  other browsers allow. The WPT server does this, so every HTTPS test failed
  locally before.
- Converting `null` to a promise now resolves it, as WebIDL says, instead of
  throwing; a lock callback that returned `null` threw a TypeError.
- Reporting an error value that cannot be turned into a string, for example
  when a worker is terminated meanwhile, no longer crashes the content process.

- `navigator.serviceWorker.ready`: the Servo fork implements it. Servo left the
  attribute commented out, so pages that wait on it read `undefined` and threw;
  Instagram stopped during startup on `e.ready is undefined`. The promise is
  made once and resolves with the registration that controls the page once it
  has an active worker. Registrations do not yet tell pages when their workers
  change, so a pending `ready` checks again after 250 ms, backing off to every
  5 seconds. Registration objects now also show their waiting and active
  workers, which Servo never filled in. The web API fixture registers a worker
  and waits for `ready`.

- `:has()`: the Servo fork carries servo/servo#50554, which is still in review
  upstream, and Heion turns on `layout.css.has-selector.enabled`. Stylo already
  parsed and matched `:has()`, but Servo left it off, so any rule whose selector
  list mentions it was dropped, including the parts that do not use it. GitLab
  hides its empty side panel with `:empty, :not(:has(> .vue-portal-target))`,
  and the panel covered the repository page. The pull request ports Gecko's
  relative selector invalidation, so `:has()` styles follow attribute, state
  and child changes; the fork adapts it to Stylo's renamed
  `has_invalidated_siblings_or_sibling_descendants` and updates 19 WPT
  expectations that now pass. In Servo's own `:has()` and selector
  invalidation tests, nothing that passed before fails.
  `tests/rendering/has-selector.html` covers first paint and script changes.

- `clip-path: polygon()`: the Servo fork clips to polygons instead of ignoring
  them. The element is clipped to the polygon's bounds and an alpha mask of the
  polygon that the image cache rasterizes with tiny-skia at device resolution,
  keeping the 128 most recently used masks so an animated polygon does not keep
  them all. Hit testing follows the polygon in WebRender and in layout. A
  polygon with no area hides the element, which fixes text that eBay and other
  sites hide with `polygon(0 0, 0 0)` showing over their header.
  `tests/rendering/clip-path-polygon.html` compares each shape with an SVG
  reference.

- CSS masks: the Servo fork paints `mask-image` (and `-webkit-mask-image` and
  the `mask` shorthand), and Heion turns on `layout.css.masking.enabled`. The
  first layer that names an image becomes a WebRender image-mask clip on the
  element's stacking context, placed by `mask-size`, `mask-position`,
  `mask-origin` and `mask-clip` through the background code's tile sizing; the
  image cache uploads the image's alpha channel once, since WebRender reads one
  channel of a mask. Icons on Wikipedia, MDN and other sites that draw them as
  a coloured box under an SVG mask were solid squares. Gradient masks, more
  than one layer, and repeating a mask into a larger area are left for later.
  `tests/rendering/mask-image.html` compares each case with a reference.

## 0.2.8 — 20 December 2026

- The Servo fork merges upstream `cb14bb0a343`: packed WebGL format sizes
  computed in one place, `<select>` contents centred with `min-height` or a
  vertical writing mode, borrowed strings for WebIDL string parameters,
  `urlpattern` 0.6, a fix for a truncation panic in the accessibility
  tree's debug output, and WebXR sessions that quit cleanly. The merge
  needed no changes to the fork's patches.

- A page's notification goes to the system as well as the window once
  Heion is not the window in front: Notification Centre on macOS
  (`UNUserNotificationCenter`, from `objc2-user-notifications`), the
  desktop's `org.freedesktop.Notifications` server on Linux, and a toast on
  Windows (WinRT `ToastNotificationManager`). Clicking it there, or the
  toast in the window, brings Heion forward on the tab that raised it, by
  way of `WakerEvent::NotificationActivated` and
  `AppState::show_notified_tab`. The page's icon and image go with it,
  shrunk to 512 px: one picture on macOS and Linux (`image-data`), the icon
  in place of Heion's and the image below the text on Windows. A tag
  replaces the earlier notification of the same tab, in the window and in
  the system, and `silent` drops the sound.
- On macOS the notification centre has one delegate, which the updater
  already set; Heion's own stands in front of it after the updater starts
  and passes on everything that is not a page's notification. A build run
  outside an app bundle keeps notifications in the window, since asking for
  the centre there throws.
- On Windows the MSIX package raises toasts under its identity. The
  installer and zip builds register `io.github.Goddv.Heion` under
  `HKCU\Software\Classes\AppUserModelId` with Heion's name and icon the
  first time a page notifies, and leave the process's own ID alone, so the
  taskbar still groups Heion with its shortcut.
- On Linux a notification now has a "Show tab" default action, replaces by
  tag through `replaces_id`, and is listened for on its own session-bus
  connection, since servers send `ActionInvoked` to the connection that
  raised it.
- A toast's tag no longer replaces another tab's toast with the same tag.

## 0.2.7 — 18 December 2026

- The Servo fork merges upstream `396ddcf8bf3`: `vello_cpu` 0.4 for 2D
  canvas, MathML defaulting to `writing-mode: horizontal-tb`, no dynamic
  imports in worklets and service workers, trusted types in
  `ServiceWorkerContainer.register`, and fewer pixel copies for flipped WebGL
  uploads. Upstream dropped the writing mode from `BoxFragment::baselines`,
  and turned the media element's play-or-pause choice into a `match`; the
  fork's rule that a blocked element still asked to play keeps its player
  going sits on its pause arm.
- On Wayland, a page that read `screen` while it loaded got a 0 × 0
  screen, because the window is on no monitor until its surface first
  enters one and Wayland has no primary monitor. `screen_geometry` now
  falls back to the first monitor there. Found in an Ubuntu 26.10 VM.
- The Linux screenshot script and the package smoke test find Heion's
  window by "Heion" or "<page> — Heion". They looked for "Heion" alone,
  which the window is called only until a page names itself, so the
  screenshot script found nothing.
- A link the engine cannot load and no site handles, such as `mailto:`,
  `tel:` or an app's own scheme, no longer ends on "Can't reach this site".
  `request_navigation` stops it and asks whether the system's app for it
  may have it, naming the app on macOS (`URLForApplicationToOpenURL`), the
  page and the link; one question per tab at a time, nothing remembered.
  Open hands it over through `NSWorkspace` on macOS, the desktop portal's
  `OpenURI` on Linux (with `xdg-open` where no portal answers), and
  `ShellExecuteW` on Windows. `explorer.exe`, which it used at first and
  which the Edge fallback for a page that will not load still used, takes
  a link with a query, such as `mailto:…?subject=…`, for a folder and opens
  Documents; both now go through ShellExecute, found in a Windows 11 VM.
  Where macOS knows no app for the scheme, the status line says so instead
  of asking.
- Sites can offer to open links of a scheme with
  `navigator.registerProtocolHandler`, such as a webmail site for `mailto:`.
  Servo already checked the scheme and the handler address and called
  `request_protocol_handler`, which Heion ignored. Now the offer raises a
  prompt like a permission's, and the answer is kept in
  `protocol-handlers.json`: one allowed handler per scheme, the newest, and
  blocked offers so a site is not asked again. `request_navigation` turns a
  link of a handled scheme into a load of the handler page, with the link
  percent-encoded in place of `%s`; the command bar does the same for a
  typed address. A page's `unregisterProtocolHandler` takes back an allowed
  handler but not a block, private Spaces are turned down, and Settings ›
  Privacy lists every answer under "Links opened by sites" with a way to
  forget it. Strings are in all five languages.
- `screen.availWidth` and `screen.availHeight` leave out the taskbar on
  Windows and the panels on X11, as they already left out the menu bar and
  Dock on macOS. A new `work_area` module answers for each platform:
  AppKit's visible frame; the monitor's work rectangle from
  `GetMonitorInfoW`; and on X11 the current desktop's `_NET_WORKAREA`, read
  on a connection of Heion's own (x11rb, already in the build through
  winit) and clipped to the window's monitor. Wayland has no protocol for
  it, so the whole screen still stands in there.
- The Servo fork merges upstream `8489354cc2d`; the fork's `document.all`
  field sits beside the class-name cache, which now hashes with
  `FxBuildHasher`.
- The Servo fork merges upstream `ffb86a05c7d`, which made line layout
  flow-relative; the fork's `text-overflow: ellipsis` reads the renamed line
  metrics. `mach2` moves to 0.8.1 and Servo gains `servo-pixels`.
- Logins are filled, offered and saved in frames, cross-origin ones
  included. The Servo fork gains `WebView::frames` and
  `WebView::evaluate_javascript_in_frame`, and `EmbedderControlId::document`.
  A focused field's document is looked up among the tab's frames, and the
  logins on offer are those saved for that document's own HTTPS host, not
  the page's; the sign-in check and the fill run in that document. ⌘⇧L tries
  each document with a login saved for its host, top-level first, until one
  has a sign-in field, and says what happened in the status line once the
  engine answers. After a sign-in, every document of the site it was sent
  from is asked whether it shows the form again (`FormShownAnswers`), so a
  password a framed form turns down is no longer offered for saving. The
  field check also starts after each engine turn rather than only on the
  next frame, which a covered window may not draw. In the fork, evaluation
  callbacks now run after the evaluator is released, so a callback that
  evaluates again no longer panics.
- Saved logins are offered when a sign-in field gets focus. Servo already
  tells the embedder about a focused text field (the input method control,
  with its type and rectangle), so no engine change is needed: on an HTTPS
  page with logins saved for its very host (`Vault::all_for_fill`, the
  ⌘⇧L rule), Heion asks the page whether the focused field is a sign-in
  form's username or password field (`focused_sign_in_field_script`: not a
  `new-password` field, and a username only if it is the last text-like
  input before the form's first password field, or marked
  `autocomplete=username`). If it is, a list of the logins drops below the
  field. It takes the pointer but not the keyboard: typing goes on into the
  field and closes the list, ↓ and ↑ move through it, Enter fills the
  highlighted login and Escape closes it; so does scrolling, a click
  elsewhere or the field losing focus. A pick fills the form the focused
  field is in, or the username alone on a sign-in that asks for the password
  on its next page. ⌘⇧L shares the new fill script (`fill_script`), which
  now skips hidden and `new-password` fields. Frames are still left out.
- The sidebar widget shelf is gone, with its clock, now-playing and player
  widgets, its grip, its right-click menu and the Widget shelf switch in the
  sidebar layout settings. `src/dashboard.rs` is removed with the
  `AddWidget`/`RemoveWidget`/`SwapWidgets`/`PlaceWidget`/`ResizeWidget` and
  `MediaAction` UI actions, the `show_sidebar_widgets`, `sidebar_widgets` and
  `sidebar_shelf_height` settings (old profiles that hold them still load;
  the keys are ignored), the play/pause morph icons and 27 strings in each
  language. The media state shrinks to whether the last media session plays
  (`media_playing`), which is all the tab's playing mark and tab sleeping
  read. The New Tab clock's date line moves into `newtab.rs`. Reset layout's
  description now says what it does: the sidebar's sections and width.
- A login a site turns down is no longer offered for saving. Once the page
  after a sign-in has loaded and settled (or, for a sign-in sent with
  `fetch()`, after three seconds), Heion asks it whether it still shows a
  visible password field other than a `new-password` one. If it does, the
  password was wrong and there is no offer; a tab still loading is waited
  for up to 15 seconds. `heion_core::form_login::asks_again` makes the call,
  with tests. Only the sign-in form that was sent counts: the same password
  field, by `name` or `id` (the engine's `FormField` reports both), in a form
  sent to the same address (query and fragment aside) or still holding every
  named input that was sent. A page that signs in and then asks to confirm
  the password still gets the offer, even when its field reuses the sign-in
  field's name, since it posts elsewhere and drops the username. A sent
  password field with neither attribute counts any password field.
- Every package now carries the licence texts of what it ships: Phosphor
  Icons (MIT) and the LGPL-2.1 that covers GStreamer and FFmpeg join Heion's
  licence and the Noto Sans JP and Web Animations licences, together with
  `THIRD_PARTY_NOTICES.md`. They are in `Contents/Resources` in the macOS
  app, `/usr/share/licenses/heion/` in the Linux packages (the RPM lists them
  as `%license`, and both AUR recipes install them), and beside `Heion.exe`
  on Windows.
- Heion offers to save the password when you sign in through a site's own
  form, and to update it when it changed. The offer comes once the next page
  loads, or after three seconds for sites that sign in without loading one.
  It reads the form's `autocomplete` hints first, then its shape: the field
  above the password, and the repeated new password in sign-up and
  change-password forms. A form whose password it cannot pick for sure gets
  no offer. Only for HTTPS sites (and plain HTTP on this machine), never in
  a Private Space, and never when the vault already holds that exact login.
  This builds on a new engine hook in Heion's Servo fork,
  `WebViewDelegate::notify_form_submitted`, sent before a form's `submit`
  event (so pages that cancel it and use `fetch()` are covered) and on
  `form.submit()`, only for forms with a filled password field.
- A password that could not be saved to the keychain, from the save prompt
  after an HTTP or form sign-in, is now reported in a notice that stays until
  dismissed, with the keychain's reason. Before, only the log said so.
- Documentation for every platform: the README covers installing on macOS,
  Linux and Windows and what Heion does; new `SECURITY.md`,
  `CODE_OF_CONDUCT.md` and `THIRD_PARTY_NOTICES.md`; issue forms and a pull
  request template; and the contributing guide, parity inventory and Servo,
  updates and releasing guides brought up to date with the code. The README
  shows each platform's New Tab page, half dark and half light: Liquid Glass
  on macOS, frosted glass on Linux, and Mica and Acrylic on Windows.
  A new "See it in action" section shows the command bar, Spaces and the
  sidebar, Split View and Quiet Mode as animated GIFs on each platform, also
  half dark and half light.
- The website shows the same pictures: the hero is the new macOS New Tab, and
  the tour compares macOS, Linux and Windows across New Tab, the command bar,
  Spaces, Split View and Quiet Mode, as animated WebP with still frames for
  reduced motion.
- Built on the latest Servo, merged into Heion's fork at upstream
  6949ca1036f: iframes marked `loading="lazy"` load as they near the view,
  MathML `<a>`-style links, `FontFaceSet.load()` waiting for matching faces,
  half-float WebGL 2 uploads, Taffy 0.17, a newer Stylo, `clearTimeout`
  cancelling a callback from the same batch, and the start of
  `RTCPeerConnection.createOffer()` and `createAnswer()`. Upstream moved
  `href` and `target` into the `HTMLHyperlinkElementUtils` mixin; the fork
  keeps `download` on `<a>` and `<area>`.
- GStreamer 1.28.10 on macOS and Linux, with the Media Source patch carried
  over unchanged.
- (macOS) Sparkle 2.11.0, which closes a sandbox-escape advisory and checks
  that links in release notes were clicked by the user. Heion also sets
  `SUAllowsPackageUpdates` to `NO`: it only ever ships apps.
- (Linux) The Flatpak uses the GNOME 51 runtime.
- (Windows) The MSIX installer runs the 64-bit PowerShell through
  `Sysnative`, since the 32-bit one it got before has no working Appx
  cmdlets, and a failed step now says why: in the details, in a message box
  unless silent, and in `%TEMP%\Heion-install.log`.
- egui 0.38.1, jiff 1.1.1 and rustls 0.23.49. rustls deprecated
  `ClientConfig::builder()`, so the wallpaper fetcher and the connection
  details popover share one builder that names the process's aws-lc-rs
  provider.
- ShellCheck 0.12.0 in CI, now over every tracked script rather than nine of
  them. Its new SC2337 check found three more `grep -q` reads under
  `pipefail`, the race that once made a package look missing; they read
  from a string now.
- `cargo fmt` over three files that had drifted, which had turned the Check
  workflow red on `main`.

## 0.2.6.6 — 14 December 2026

0.2.6.5 was tagged but its release build failed, so 0.2.6.6 is the first
release with its changes, which are included below.

- (Linux) The Ubuntu 22.04 build containers answer debconf themselves, as
  `sudo` drops `DEBIAN_FRONTEND`; `tzdata` had stopped every Linux job at its
  time zone question.
- (Linux) The bundled GStreamer builds Orc 0.4.44 into its prefix first:
  GStreamer 1.28 needs Orc 0.4.34 or newer and Ubuntu 22.04 has 0.4.32. The
  packages carry that Orc, as they carried the system's before.
- (Linux) The packaging jobs on Ubuntu 24.04 install the libraries the 22.04
  build lists, leaving out a package 24.04 has under neither its name nor its
  `t64` name, such as libflac8; another listed library brings its successor.
  The candidate check no longer uses `grep -q` under `pipefail`, which could
  report a package missing at random.
- (Linux) `prepare-servo.sh` merges a fork that is behind upstream with
  Ubuntu 22.04's Git 2.34 too, in a throwaway worktree, since
  `git merge-tree --write-tree` needs Git 2.38. Before, the 22.04 build
  failed whenever upstream gained a commit after the fork's last merge.
- (macOS) The Quiet Mode summary's script and JSON helper are compiled only
  where the summary is, Apple Silicon (and tests), so the Intel build's lint
  no longer fails on them as unused.
- (macOS) The Quiet Mode summary builds with Xcode 26's Foundation Models
  API (`GenerationOptions(sampling:)`) as well as the macOS 27 SDK's
  `samplingMode:`, which broke the Apple Silicon build of 0.2.6.5.
- (Linux) The snap takes its title, summary and description from the
  AppStream metadata (`adopt-info` with `parse-info`), so the Snap Store shows
  the same listing as Flathub and software centres, instead of the old
  "experiment" text in `snapcraft.yaml`.
- (Linux) `scripts/linux-screenshots.sh` starts a package under Xvfb in a
  fresh light and dark profile and saves the new tab page. The AppImage job
  runs it on x86_64 and uploads the `heion-linux-screenshots` artifact, for
  the AppStream screenshots and store listings.

- Built on the latest Servo, merged into Heion's fork at upstream
  9dc20c493ac: images marked `loading="lazy"` load as they near the view, a
  touch waits to leave the slop distance before sending `touchmove`, the
  document is the root of the accessibility tree, and `text-top` and
  `text-bottom` align with their content's own bounds.
- (Linux) A Linux build takes the newest Servo upstream and Heion fork, as
  the macOS build does, rather than a pinned pair from before 0.2.6.5 that
  lacked the fork's webview rects, site user agents, private webviews and
  named cursors. A release still passes its macOS pair, so every platform
  ships one engine.
- A page's own `cursor: url(…)` image is the pointer over it, made once and
  kept until the page lets it go. On macOS its pixels go to AppKit
  premultiplied, as its bitmap expects, so soft edges stay soft.
- (Linux) The app ID is now `io.github.Goddv.Heion`, which Flathub can verify
  through GitHub; the metadata says it replaces `app.heion.Heion`. The
  Flatpak keeps its data under the ID, so the GitHub `.flatpak` starts with a
  fresh profile.
- (Linux) The store listing metadata describes Heion as it is now, lists
  0.2.6.5 instead of two stale 0.4 releases, and is validated in the Linux
  workflow; a test checks it names the newest release.
- (Linux) A copy from Flathub or the Snap Store leaves updates to its store.
  The `.flatpak` on GitHub says it came from there in `HEION_UPDATES`, and a
  side-loaded snap has an `x` revision.
- (Linux) The binary every package shares is built in an `ubuntu:22.04`
  container, and the AppImage packaged in another, so both run on the oldest
  supported Ubuntu LTS as AppImageHub asks. The 24.04 jobs map its library
  packages to their `t64` names.
- Publishing a release uploads its snaps to the Snap Store's stable channel,
  once the `SNAPCRAFT_STORE_CREDENTIALS` secret is set. docs/STORES.md has
  the steps for the Snap Store, AppImageHub and Flathub.
- The Updates page and the update prompts read `RELEASE_NOTES.md`, plain
  notes for the people using Heion; the GitHub release keeps this full
  changelog. A release without plain notes shows its changelog entry.

- Built on the latest Servo, merged into Heion's fork on 14 December 2026,
  with upstream's Stylo of 1 December and its other fixes since 0.2.6.4.
  Downloads, notifications, media, private webviews, Split View's webview
  rects and site user agents now all live on the fork.
- Menus, cards, dialogs, notifications and tooltips are frosted glass: the
  page blurs beneath them under a wash of the window's own colour, so a busy
  page no longer shows sharp through a menu. Glass surfaces are stacked in the
  order they are drawn, so a later one is never covered by an earlier one.
- The page's site card closes on a click outside it again, and its Present as
  choices are laid out in the card instead of a dropdown that would not open.
- When the zoom figure in the address bar opens, the badge, bell and reader
  fade out and close up while the address stays in view, and they come back
  as it shuts.
- A sleeping tab wears a moon in the sidebar.
- The sidebar's shortcuts and profile picture sit on a pill like the address
  bar's, and the shortcut for the page in front is marked more strongly.
- The sidebar revealed over a page washes its glass in light appearance as in
  dark, so its text stays readable over any page.
- Settings has an Updates section: the installed and latest versions, Check
  for Updates, release notes, and how often and how quietly to update.
- Private Spaces: New Private Space (`⇧⌘N`, File, the sidebar's + menu or
  the command bar) opens a Space with a lock whose pages keep their cookies,
  cache and web storage apart from every other Space's and in memory. It
  leaves no history, saved session, site icons, closed tabs or permission
  answers, and closing the last private Space forgets its cookies and
  storage. Servo creates its pages private through a new
  `WebViewBuilder::private` on Heion's fork.
- Share… in File and in a tab's menu offers the page's link to Mail,
  Messages, AirDrop, Notes and the other macOS sharing services. Elsewhere
  it copies the link.
- Split View can stack its panes, and the handle between them resizes
  them: drag it, double-click it to even them, or right-click it to stack,
  swap or close. Both tabs wear a badge in the sidebar showing their pane.
- Resting on a tab shows a card with a picture of its page and where it
  stands: awake or asleep, in Split View, and when it was last seen.
- The site panel can tell a site this browser is Firefox, Chrome, Safari or
  Servo, for sites that turn a browser away by its name. It reaches the
  site's requests and `navigator.userAgent`, covers its subdomains, and is
  kept. Report a Broken Site opens a filled-in GitHub issue to check and
  send, with the page's address stripped of its query and credentials.
- Split View: `⌘\` (`Control-\` on Windows and Linux), View › Split View, or
  Open in Split View on a tab shows two web pages side by side. Click a pane
  to bring it forward; the one in front wears a ring in the accent and has
  the address bar. Servo paints both in one pass, through a new
  `WebView::set_rect` on Heion's fork.
- (macOS) Quiet Mode summarises the article at its top with Apple
  Intelligence, on this Mac. Settings › Privacy & Passwords turns it off.
- Quiet Mode: ⇧⌘R (F9 on Windows and Linux), or the book in the address pill, shows the article on
  the page alone, in Heion's type and colours, light or dark. Wikipedia's
  sections, blog posts and news stories are found by where their paragraphs
  gather; the page's scripts, styles, sidebars and boxes are left behind.
  Reload, or press it again, for the page.
- Developer tools: Settings › Privacy & Passwords can start Servo's
  DevTools server, on this computer only, so Firefox's `about:debugging`
  can inspect Heion's pages. Heion asks before each connection. ⌘⌥I, or
  Control-Shift-I on Windows and Linux, opens the switch.
- (Windows) Mica and Acrylic are on by default from Windows 11 22H2, with
  no `HEION_MICA=1` needed: Frosted shows Mica and Liquid Glass shows
  Acrylic. `HEION_MICA=0` turns them off; earlier Windows keeps the solid
  window.
- (Windows) A website runs on under the window's caption buttons again,
  rather than starting below them over a strip of its top row stretched
  upward. The strip the buttons sit in stays the window's: it moves the
  window, and its clicks never reach the site.

## 0.2.6.4 — 13 December 2026

- Built on the latest Servo, merged into Heion's fork on 13 December 2026,
  with upstream's vertically centred `<input>` text, `display: math` behind
  the MathML preference and its other fixes since 0.2.6.3. Downloads,
  notifications, media and the rest of Heion's engine changes carry over.
- (Windows) Updates install again from the MSIX. The package's path never
  reached Windows' installer, so every update stopped at "The update could
  not be completed".
- (Windows) A website starts below the window's caption buttons. The strip
  under them carries the page's own top colour, so the buttons never sit
  over a site's header and nothing looks different.
- (Windows) In the Card frame the page starts below the caption buttons,
  with Windows' 8pt gap round it. The gap slider is gone on Windows.
- (Windows) Notifications, the update notice among them, stack below the
  caption buttons rather than under them.

## 0.2.6.3 — 12 December 2026

- Built on the latest Servo, merged into Heion's fork on 12 December 2026,
  with vertical text, upstream's new line baseline handling and its other
  fixes since 0.2.6.2. Downloads, notifications, media and the rest of
  Heion's engine changes carry over.
- (Windows) Settings › Appearance matches macOS and Linux: the Material
  section, the specimen and the extra page frames are gone, and a material
  chosen on the old page returns to Heion's own on the next launch.
- (Windows) With `HEION_MICA=1`, Windows' materials stand where the Mac's
  do: Mica for Frosted and Acrylic for Liquid Glass, behind the window and in
  the sidebar switch. Menus, popups, tooltips, the address bar and the
  floating or peeking sidebar show the window's own Mica or Acrylic through
  them, with a hairline edge, instead of a flat fill.
- (Windows) The sidebar material picked in Settings holds on every page: a
  frosted New Tab background no longer changes the window's material.
- (Windows) With Mica or Acrylic on, Windows no longer draws a second set of
  caption buttons a few pixels off Heion's own, and Alt+F4 still closes
  Heion.
- (Windows) The page's rounded corners are cut again: the shader that cuts
  them did not compile on Windows' OpenGL ES.
- (Windows, Linux) The window moves from anywhere it has nothing else to
  do: any empty part of the sidebar, of the frame round the page and of
  Heion's own pages, and a band along the top edge of every page, websites
  included, with the sidebar pinned or hidden. Over that band a click still
  reaches the page; only a drag moves the window. A double click maximises,
  and a right click opens the window menu.
- (macOS) The top edge of the page moves the window with the sidebar pinned
  as well.
- (Windows) The window buttons no longer take the clicks meant for the right
  half of the page's top 32 points, such as a website's own menu there.
- (Windows, Linux) The New Tab's customise button sits below the window
  buttons rather than under the maximise button.
- (Windows, Linux) The minimise, maximise and close buttons over the top of
  the page work again: the page was taking their clicks.

## 0.2.6.2 — 7 December 2026

- (Windows) The first Windows release, for x86_64; Windows 11 on ARM runs it
  through its x64 emulation. The main package is an MSIX, with a one-step
  `-install.exe` that trusts Heion's self-signed certificate once and
  installs it, and a portable zip beside it. Heion draws its own title bar
  and caption buttons, as on Linux, and the exe carries its icon.
- (Windows) Heion updates itself from a signed feed published with each
  release, as on Linux: an MSIX or installer copy installs the new version
  and restarts into it, and a zip copy says when one is out.
- (macOS) A menu bar: App, File, Edit, View, History, Spaces and Window
  menus run the same actions as the keyboard shortcuts, in all five
  languages.
- The tab playing sound wears a speaker in the sidebar, and a pinned tab
  a small badge in its corner.
- Downloads are remembered across restarts: the latest 200 finished,
  stopped and failed ones, with a file that has since gone listed as moved
  or deleted. (macOS) Drag a finished download from the downloads card or
  page to Finder, Mail or anywhere else that takes a file.
- While a page is zoomed, the address pill shows the level; click it for
  − and +, a field to type a level and a reset to actual size. (macOS)
  Pinch the trackpad to magnify the page about the pointer.
- Heion remembers what you allowed or blocked when a site asked for
  notifications, your location, the camera or the microphone, so it asks
  once. **Settings › Privacy & Passwords** lists every answer, the
  connection popover shows the current site's, and either can forget one.
- New shortcuts: ⌘Y for History (Control-H on Linux), ⌘D to add or remove
  a favourite, ⌘[ and ⌘] for back and forward on macOS, ⌃Tab and ⌃⇧Tab
  to step through tabs, and ⌘1 to ⌘9 to pick one. App shortcuts such as
  ⌘W and ⌘T keep working while a search field or the find bar has focus.
- The address bar opens `localhost`, loopback addresses, `*.localhost`
  and any host typed with a port over `http://`, and treats a number such
  as 3.14 as a search.
- The command bar ranks history matches from your whole history by host,
  then by how often and how lately you visited, and `>` offers more
  browser actions.
- Download, sign-in and leave-page prompts queue per tab, so one tab's
  prompt no longer cancels another's.
- Exporting passwords asks where to save the file instead of writing it
  to Downloads. (macOS) Keychain secrets no longer appear in the process
  list, and ⌘⇧L fills only a login saved for the page's own host.
- Certificate details behind the lock are kept briefly and only fetched
  from public addresses; pages from this computer are no longer called
  "not secure".
- Fixes: light themes show styled controls from the first frame, media
  widgets let go of a tab that closed, a stalled load in the background no
  longer keeps the window redrawing, and old `zervo://` addresses are
  treated as Heion's own everywhere.

## 0.2.6.1 — 7 December 2026

- (Linux) The first release to arrive through Heion's own updater. An
  AppImage, `.deb` or `.rpm` of 0.2.6 offers it in **Settings › About**;
  Flatpak, snap and tarball installs say it is out.
- (Linux) The release's source now carries the packaging fixes 0.2.6's
  Linux packages were built with: the AppImage takes PulseAudio and the
  system's own libraries from your distribution, so its `libav` plugin
  loads and plays H.264 and AAC, and the `.deb` lists the libraries Heion
  and its GStreamer need.

## 0.2.6 — 7 December 2026

- Heion on Linux plays adaptive streams through Media Source Extensions, as
  on the Mac. The packages carry GStreamer 1.28 with Heion's MSE fix, about
  23 MB, and leave H.264 and AAC to your distribution's `gstreamer1.0-libav`
  or `gstreamer1-plugin-libav`.
- Heion on Linux updates itself. It checks a signed feed published with
  each release: an AppImage replaces itself and starts the new version on
  restart, and a `.deb` or `.rpm` installs the new package after asking for
  your password. Flatpak, snap and tarball installs say when a new version
  is out. Choose how often to check, and whether an AppImage installs on its
  own, in **Settings › About**.
- Releases no longer publish the `zervo-appcast` update feed. Copies
  installed before 0.2.0, including those still named Zervo, stop hearing
  about new versions. Download the current release once to move to Heion's
  own updates.
- Each release now ships for Linux too, as `.deb`, `.rpm`, AppImage, snap and
  Flatpak packages for x86_64 and aarch64, built from the same code and
  engine as the Mac release.
- Heion on Linux is a native Wayland client, with the same interface as
  on the Mac, and runs on X11 where there is no Wayland. The window carries
  Heion's application id, so the desktop shows its name and icon, and the
  sidebar runs to the top of the window with the window's buttons in it,
  the ones your desktop's button layout asks for, in its order. Drag the
  sidebar to move the window, double-click it to maximise, right-click it
  for the window menu, and resize from any edge.
- On Linux Heion follows the desktop through its portal: light or dark,
  the accent colour (turn on **Desktop accent** under Accent colour), and
  the interface font. File choosers, the downloads folder picker and pages'
  file inputs open the desktop's own dialog, GNOME's on GNOME and Plasma's
  on Plasma, without stopping the window. Revealing a download selects it in
  the file manager, and a page's notification reaches the desktop when
  Heion is not the window in front.

## 0.2.5 — 5 December 2026

- Profiles, in **Settings → General → Profiles**. Each profile keeps its
  own settings, Spaces and tabs, history, favourites, saved logins, cookies
  and website storage. Add, rename and remove profiles there; opening one
  reopens Heion on it. The profile you already had is the first one, so
  nothing moves. Erase Everything now erases only the profile in use.
- The Accent colour settings choose a colour the way setup does: an
  intensity, deep, classic or soft, then ten hues in it, with Mix your own
  for anything else. While the accent follows the active Space, the colour
  picked is that Space's.
- Base colour offers five choices instead of nine: Tinted, Neutral, Warm,
  Cool and Sage. Crisp, Blush, Midnight and Lavender are shades under the
  family they belong to, shown once it is picked, in Settings and in setup.
- Heion fits the window it is in. The sidebar gives way on a narrow window
  and returns to its width when the window grows; Settings, History and
  Downloads widen on a large window; the new tab page grows its widgets; and
  setup's card grows with the window, shows the welcome without its picture
  on a short one, and scrolls a step that does not fit.
- Settings has a new look. Each category opens with its name, a line on
  what is in it and the state of updates; sections have larger headings;
  options sit in rows with what they do written under them and the
  control on the right. Search heads the list of categories, with the
  versions of Heion and Servo at its foot, and Reset Heion is set apart in
  red. The profile in use leads the Profiles section.
- Choose where downloads are saved, in **Settings → Downloads**.
- Tab Management, a fixed row at the top of the sidebar's open tabs that
  cannot be closed or moved, opens a page of every tab in every Space
  (also at `heion://tabs` and in the command bar). It shows how many tabs
  are open and asleep and how much memory Heion is using, narrows to one
  Space or a search, and lists pinned and folder tabs as rows and open tabs
  as cards. Each tab can be put to sleep or woken, pinned, moved to another
  Space, gone to or closed. Sleep Background Tabs frees every tab not in
  front, Close Duplicates closes later copies of a page in the same Space,
  and background tabs can go to sleep by themselves after a set time, also
  in **Settings → Sidebar & Window**. A sleeping tab keeps its place and
  loads again when chosen; the tab in front and the one playing media are
  never put to sleep.
- New Tab opens the new tab page, then grows the address bar out of the
  address field over it to type where to go. Escape leaves the new tab
  page open.
- Open Folder in Downloads works when the folder does not exist yet,
  making it first, and is in **Settings → Downloads** too.
- History and Downloads are sections of Settings as well as pages of their
  own, each with a summary at the top: pages visited today and this week
  and the sites visited most, or downloads in progress, finished and their
  size, with a filter.
- Each Space keeps its own Settings, History and Downloads tabs, so opening
  one no longer carries you off to another Space.
- A profile button at the right of the sidebar's foot lists your profiles
  to switch between and add to. Each profile can have its own photo, chosen
  from a file or made with Image Playground.
- Click the lock in the address field for the connection: whether it is
  secure, who the certificate was issued to and by, how long it is valid,
  and the TLS version and cipher.
- The address field shows loading as a strip along its whole bottom edge.
- Folders take an icon from their name, such as a briefcase for Work or a
  book for Reading, in English, French, Russian, Ukrainian and Japanese.
- The tab in front is marked with a bar in the accent, as in Settings.
- A placeholder for Heion Sync heads **Settings → General**. Sync is still
  being built and the card does nothing yet.
- Fields, menus and buttons share one rounded style. Each of Settings'
  icons acts out its section while pointed at, and springs when chosen:
  the gear spins, the palette swings, the lock shakes, history winds back
  and downloads drop. Updates use a two-arrow icon. Pop-ups now
  cover what is under them, the Heion version card checks for updates, and
  the accent starts at 20% and follows the active Space.
- The buttons at the foot of the sidebar can be rearranged by dragging, and
  removed from their right-click menu. The + button adds them back, along
  with New Tab, New Space, New Folder, Reopen Closed Tab, Notifications,
  Updates and Customise Layout. Downloads shows its progress as a ring, and
  the button for the page in front is highlighted.

## 0.2.4 — 5 December 2026

- Import bookmarks from another browser and export yours, in
  **Settings → Sidebar & Window → Bookmarks**. Imported bookmarks become
  tabs in folders in the active Space, with a nested folder named by its
  path, such as "Work / Docs", and load when you first open them.
  Bookmarks already there are skipped, so importing twice adds nothing. An
  export holds your favourites and each Space's pinned tabs and folders,
  and importing it into Heion brings back the same Spaces and favourites.
- A new first-run setup. One glass card floats over the new tab page's dot
  grid, which lights up under the pointer and sends a ring across itself
  when clicked, while a glow in your first Space's colour drifts behind it
  and changes colour as soon as you pick one. Heion's features circle its
  icon on the welcome step, the Space step shows the sidebar as you name it,
  the layout cards act out their layout under the pointer, and the last
  step draws a tick and sums up your choices, each one a link back to its
  step. A stepper across the top marks each step done, the way forward
  turns from an arrow into a tick, and Skip, Return and Escape always work.
  With Reduce Motion on, it all simply appears.
- The colour you pick for your first Space in setup is now Heion's accent
  everywhere, from the first frame of setup on, rather than the default
  blue. Setup offers ten colours in three tones, deep, classic and soft, and
  asks for a base colour too.
- Heion now starts in light blue, the classic sky colour from setup, rather
  than a deep system blue.
- The accent now follows the active Space from the start, so each Space
  tints the window its own colour. Choosing a material in setup keeps this,
  and **Settings → Appearance → Use the active Space's accent colour** turns
  it off.
- Making a new Space asks for its colour under its name, with the next
  colour in turn already picked, so saving the name keeps it. The Spaces
  section in Settings now shows just the Space you are in, and the "First
  automatic colour" choice is gone. Any Space can still be recoloured from
  its menu in the sidebar.
- Base colour, in Settings → Appearance, shows each choice as a small window
  in its light and dark versions. Sage, Blush, Midnight and Tinted, which
  takes a breath of your accent, join the five there were.
- Menus, text fields and other standard controls now follow the accent when
  it comes from the active Space, instead of staying blue.
- Clicking an empty part of the new tab page sends a ring of light across
  the dot grid, as it does in setup.
- Choosing a file to import passwords or a wallpaper no longer quits
  Heion. The file panel now opens as a sheet on the window, as it does when
  a page asks for a file to upload.
- Built on the latest Servo (servo/servo 40745e65b0d). The data sites
  keep in your browser moves to the engine's new folder on first launch,
  so nobody is signed out by the update.

## 0.2.3 — 4 December 2026

- When a page cannot load, Heion now says why: you're offline, the site's
  name does not exist (with a suggestion from your history when it looks
  like a typo), the site did not answer or refused the connection, or its
  certificate is expired, untrusted or for another site. Try again loads the
  exact address again, path and query included, and Back still works. A
  site's own error pages, such as its 404 page, are shown as before.
- Links from other apps and HTML files opened with Heion, or dropped on its
  window, open in a new tab, including when they are what starts Heion.
- A site asking for a password with HTTP authentication now gets a sign-in
  prompt even without a saved login, with a warning when it is not HTTPS.
  Once an HTTPS site accepts what you typed, Heion offers to save it.
- Sites you allow to know your location get it from macOS's Location
  Services, which asks once whether Heion may use them. Location is only
  looked up while a page is waiting for it.
- Pages see the screen space the menu bar and Dock leave free as
  `screen.availWidth` and `screen.availHeight`, rather than the whole screen.
- Privacy settings list the sites keeping cookies or storage, and remove
  one site's data without signing you out of the rest.
- Find in page can match case and whole words, with two toggles in the bar.
- VoiceOver can read web pages: the page in the active tab is part of
  Heion's accessibility tree, and switching tabs switches what is read.
- A site's prompts stay with its tab: switching tabs no longer shows one
  tab's question over another, and closing or leaving the page withdraws
  them. A permission asked by an embedded frame names the frame's site and
  the page it is on.
- Pages can go fullscreen, for videos and games. Escape, switching tabs or
  leaving macOS fullscreen brings Heion back as it was.
- ⌘⇧T reopens the tab you just closed, back in its Space and folder and at
  the same place in the list. Up to 25 closed tabs are remembered.
- A crashed tab's Load it again button reloads the exact page that crashed,
  not just its site's front page.
- The game on the "can't render this" page lists printing instead of find in
  page, which has shipped.

## 0.2.2 — 3 December 2026

- Find in page. Press ⌘F to search the page you are reading. Heion
  highlights every match in the active Space's colour, marks the current one
  more strongly, shows how many there are and scrolls the current one into
  view, including inside scrolling boxes and frames from the same site. Press
  Return or ⌘G for the next match, Shift-Return or ⌘⇧G for the previous one,
  and Escape to close the bar. The current match is left selected, ready to
  copy.
- Heion now runs on the latest Servo engine, with its own engine changes
  carried as commits on the Heion Servo fork.

## 0.2.1 — 2 December 2026

- Choose each Space's colour from its menu in the sidebar or in
  **Settings → Sidebar & Window → Spaces**. Pick one of eight swatches or
  mix your own, or leave a Space on Automatic to take the next colour in
  turn. The colour marks the Space and becomes the accent when the accent
  follows the active Space.
- Choose which colour automatic Spaces start from in the same place, not
  only during setup.
- **Settings → General → Reset Heion** restores the default settings while
  keeping your Spaces, tabs, history, logins and site data, or erases
  everything Heion keeps, saved passwords included, and reopens at setup.
- Settings → Appearance → Theme offers a base colour: Neutral, Warm, Cool,
  Crisp or Lavender, used for the window and its surfaces in both light and
  dark. Each Appearance preset now brings its own on Linux and Windows.
- Settings cards, New Tab tiles and command results take their corners from
  the material, so the corner scale reaches them too.
- The Heion icon is now two glass towers, without the bridge between them,
  in light and dark and at every size.
- The confirmation dialogs for resetting Heion and clearing browsing data sit
  on a solid card, so the page no longer shows through them.
- The last step of setup centres its Start over and Start browsing buttons.
- Settings search finds individual options, choices and notes, not only
  section headings. Try "shadow" or "forward".
- Tabs grow into the sidebar when they open and fade out where they were
  when they close, and the rows around them slide when tabs open, close or
  move. Downloads grow in at the top of the Downloads page, and History rows
  slide into the place of one you forget. Settings fades between
  categories, and its navigation highlight eases instead of jumping.

## 0.2.0 — 2 December 2026

- **Copies installed before 0.2.0 cannot update themselves any more.**
  Download Heion 0.2.0 from the release page once, drag it to Applications,
  and replace the existing copy. Updates then continue as before. Tabs,
  history, favourites, settings and saved passwords carry over. Delete any
  copy still named Zervo afterwards.
- Complete the move from Zervo to Heion. The app now has its own identifier
  and update feed. On first launch, Heion moves the earlier profile and saved
  passwords, and `zervo://` addresses keep working. Set Heion as the default
  browser again and allow its notifications again if you use them.
- Build on Servo 0.9 from the latest upstream and Heion fork.
- Support CSS container queries, including `@container` rules, the
  `container` property, and container units. GitHub's homepage and other
  responsive layouts now match other browsers.
- Fix pages that use `document.all`, text-overflow ellipsis, inline SVG
  strokes and colour variables, text beside floats, and pointer clicks.
  Pull-to-refresh needs a held pull, so a quick overscroll no longer reloads.
- The app icon follows light and dark appearance in the Dock and inside
  Heion, and the light icon stands out more on white backgrounds.
- Refine the setup assistant with clearer layout previews, colour swatches,
  progress dots, and notes on protected video and extensions.
- Require macOS 15 or later, the oldest release Apple still updates.
- Update egui to 0.38, Rust to 1.100.1, and other dependencies to their
  latest releases.
- Settings is regrouped into General, Appearance, Sidebar & Window, New Tab,
  Privacy & Passwords, and About. Each group of options sits in its own card
  under a heading, and General opens first.
- Choose what the pinned sidebar is made of in **Settings → Sidebar &
  Window → Sidebar material**. Glass, the default, shows the desktop
  through the sidebar and the frame around the page. It uses Liquid Glass on macOS 26
  and later and the frosted sidebar material on earlier versions. Solid
  keeps the opaque background.
- Sidebar tabs sit on light or dark frosted glass that follows Heion's
  theme. The active tab takes a slight accent tint instead of a second
  marker.
- Native materials follow Heion's light or dark theme even when it differs
  from the system appearance.
- Menus use the macOS menu material, so a busy page no longer shows through
  them.
- The address field shows the site's name, or the page's name for Settings,
  History and the other built-in pages. The full address appears in its
  tooltip and when you edit it. The Downloads page shortens its folder path.
- New Tab has its own icon in the sidebar. History rows read as a list, with
  muted addresses and times.
- Settings keeps its navigation beside the options on wide windows, and the
  search field stands out on light pages. Switch labels no longer dim when
  the switch is off.

## 0.1.3 — 29 November 2026

- Fix collapsed responsive cards and missing inline SVG icons on dark pages,
  including controls on GitHub and YouTube.
- Enable more of Servo's web platform features, including IndexedDB,
  OffscreenCanvas, Service Workers, and parts of Web Animations and WebXR.
- Enable WebRTC peer connections and fix a crash when a data channel could
  not be created.
- Known issue. YouTube search results can still stay hidden.

## 0.1.2.2 — 28 November 2026

- Play adaptive video in Servo, including HD YouTube. Fix playback stalls
  when buffers refill, after seeking, and near the end of a stream.
- Save downloads in the background. Cancel removes the partial file, and
  Retry requests the download again without overwriting an existing file.
- Refresh Servo from the Heion fork and upstream main when each macOS build
  starts. GitHub uses one patched source tree and Cargo lockfile for both
  installers and includes those revisions with the release.

## 0.1.2.1 — 28 November 2026

- Create New Tab widgets from written or spoken prompts with Apple
  Intelligence on compatible Apple Silicon Macs running macOS 26 or later.
  Preview a widget and choose its size before adding it.
- Photo widgets created from a subject fetch a different Wikimedia Commons
  photo when New Tab opens or reloads. The last photo stays visible while a
  replacement loads. World clocks use each city's time zone.
- Move, resize, and remove widgets from their hover controls. Resize
  outlines stay visible when shrinking a card, and size menus and tooltips
  appear above the glass.
- Updated Servo to upstream main at `f6c9dcd13` with Heion's file download
  and notification patches.

## 0.1.2 — 27 November 2026

- Refreshed Servo to upstream main at `9c793b64a` and kept Heion's download
  and notification patches.
- Restored cached favicons for unloaded tabs and centered New Tab's pinned
  labels. Low-contrast monochrome icons get a backing when needed.
- New Tab widgets can be moved, resized, removed, and added from Customize.
  Layouts persist across restarts. Five grid sizes include a compact pill,
  and the Add card menu stays above native glass widgets.
- Frosted and Liquid Glass use separate native macOS materials and respect
  Reduce Transparency.
- Moved Favourites below the sidebar address bar, raised text contrast in
  both themes, and removed the sidebar transition sweep.
- Swiping down from the top of a web page refreshes it on release.
- New Tab's dotted grid glows near the pointer and leaves a short fading trail.

## 0.1.1.1 — 26 November 2026

- Fixed gaps around New Tab wallpapers in light and dark mode. Grid dots are
  easier to see and stay inside the page frame.
- Animated and imported New Tab wallpapers retain their original colors in
  light and dark mode. The title and Customize icon stay readable over them.
- New Tab card shadows now fade fully into the surrounding space.
- Frosted and Liquid Glass show the native macOS backdrop wherever supported.
- Corrected the installer URL in the signed update feed. Heion now explains
  how to install the app when it is running from a read-only disk image.
- New installers contain Heion.app. The command-line executable is `heion`,
  and internal pages use `heion://` addresses.

## 0.1.1 — 25 November 2026

- Customize wallpapers and choose which dashboard layout to show directly
  from New Tab. Import PNG, JPEG, or WebP images, or create a wallpaper with
  Image Playground on supported Macs.
- Added Aurora, Tidelight, and Afterglow. These animated wallpapers follow
  Reduce Motion and can also be paused in New Tab.
- Moved the search engine selector to the left side of the search capsule.
  The expanded address field keeps its text vertically centered.
- Restore Spaces, tabs, pins, folders, and the last selected tab in each Space
  after closing or restarting Heion.
- Clear cookies, session cookies, or cookies and website storage from
  Settings → General → Browsing data.
- Cache favicons locally so History, Favourites, and New Tab can show website
  icons across launches.

## 0.1.0 — 25 November 2026

- Renamed the browser to Heion. The Refraction icon adapts to light and dark
  appearances with white and midnight backgrounds.
- Simplified New Tab to a centered search pill. Choose Grid (the default),
  Frosted, or Liquid Glass under Settings → Layout.
- Animated the New Tab search field into the command bar. It expands to show
  all actions when there is room and scrolls in shorter windows.
- Existing updater-enabled Zervo 0.6.1.2 and 0.6.1.3 installs can update
  directly from Settings → About. Profiles and saved logins carry forward.
