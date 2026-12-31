# Browser parity

This inventory covers **Heion 0.3.2** (codename Fjord).
Package and update records below retain their tested versions.
A tagged build resolves Servo upstream
and the Heion fork together and records both commits and the patched tree
in `servo-revisions.txt`. See [SERVO.md](SERVO.md) for engine changes and
[TODO.md](TODO.md) for open checks.

The [Settings guide](SETTINGS.md) covers the nine categories in Heion 0.3.
You can search by task, open a result and go back to the same search. Each
Settings tab owns its navigation history. The search index contains interface labels
and translated keywords. It excludes the contents of profiles, history and
saved logins.

## Available today

Heion has tabs, Spaces and folders, session restore, a command bar, history,
favourites, and a persistent favicon cache. Common embedding paths include
popups as tabs, page zoom, clipboard and IME, JavaScript dialogs, HTML file
inputs, context menus, and `beforeunload` on engine-driven navigation.
Notifications appear inside the window, and in the system's notification
centre while Heion is in the background; clicking one shows its tab. The
chrome has an AccessKit tree.

The address bar selects a suggested suffix when you type the beginning of a
previously visited HTTPS host. Return opens the site at its root. Down then
Return searches for what you typed. Command-Return opens the selected
address in a new tab. Private Spaces show no history suggestions. Open tabs
and tab manager actions stay within the current browsing mode.

The reload button changes to Stop while the page is loading. On macOS,
Command-period stops it too. Escape stops a load if the page leaves that
key unhandled. Shift-Command and the bracket keys switch tabs.

Quiet Mode (⇧⌘R, F9 on Windows and Linux, or the book in the address pill) shows a page's article
alone in Heion's type and colours, as Safari's Reader does. It reads the page
with a fixed script and copies only text, headings, lists, tables, links and
pictures; reloading leaves it. On a Mac with Apple Intelligence it puts the
article's key points at its top, written on the device.

Split View (`⌘\`, View › Split View, or Open in Split View on a tab) shows two
web tabs side by side or one above the other. Dragging the handle between them
shares the room differently, from a fifth to four fifths; a double-click makes
it even, and its menu stacks, swaps or closes the panes. A click on the other
pane brings it forward; the active pane wears a ring in the accent and owns
the address bar, and both tabs wear a two-pane badge in the sidebar with their
own half filled. The split is not kept across launches.

A private Space (New Private Space, `⇧⌘N`) wears a lock beside its name.
Servo gives its pages the engine's private network and storage threads:
their own cookie jar, HSTS list, authentication and HTTP caches, held in
memory, and web storage in a temporary directory. Heion keeps no history,
session entry, site icons, closed tabs or permission answers from it; its
Close Private Space menu closes every tab in it, and once no private Space is
left the private cookies and storage are cleared. All private Spaces share
one private session while any is open. Zoom changed in one is forgotten with
the last of them. Private downloads have a separate in-memory list.
Closing the last private Space cancels unfinished transfers and clears the
list. Completed files stay where you saved them. A choice made in Present as
in a private tab is kept.

Share… (File, or a web tab's menu) hands the page's address to the macOS
sharing services; on Windows and Linux it copies the address and says so.

Resting the pointer on a tab shows a card with a picture of its page as it
last looked in front, its host, and where it stands: in front, awake,
playing or asleep, in Split View, and when it was last seen. The picture is a
GPU copy of the page's top, retaken once the page settles, and is not kept
across launches. Private tabs have no preview image. Use **Settings →
Tabs & Sidebar → Sidebar** to turn previews off.

With per-tab volume support, select the speaker on an audible tab to open
the slider. Select the speaker again to mute or unmute the tab. The level
survives reloads and sleep. A silent video can keep a tab awake without
showing a speaker. A tab playing sound exclusively through Web Audio
has no speaker indicator yet.

The site panel (the lock in the address bar) chooses what a site is told this
browser is: Automatic (Firefox, or Servo with the global switch off), Firefox,
Chrome, Safari or Servo. The choice covers the site's subdomains, applies to
requests the site makes and to requests for its pages, and reaches
`navigator.userAgent`; the page loads again. Report a Broken Site opens a new
GitHub issue filled in with the page's address, without its query, fragment
or credentials, the Heion and Servo versions and that choice, for the reader
to check and send. Nothing is sent by itself.

**Privacy & Data** clears cookies and web storage separately from history.
Clearing history asks for confirmation and keeps cookies and saved logins.
**Passwords** manages saved logins. The macOS login vault uses Keychain,
and ⌘⇧L fills a saved login
on an HTTPS page when invoked by the user, for a login saved for that very
host (`www.` aside). The same logins are offered in a list under a sign-in
field when it gets focus. Both work in frames, including cross-origin ones:
the script runs in the frame's own document, with the logins saved for the
frame's host. Secrets reach
the macOS `security` tool on stdin, never in its arguments, and an export is
written only where the system save dialog says. A login sent through a page's
own form, in the page or a frame, is offered for saving or updating. On
Windows, PowerShell reads the secret
and its DPAPI blob from stdin, and each blob's file is named by a SHA-256 of
the site and username.

## Tab memory

Heion creates restored web views on demand. **Tab Management** can put
idle tabs to sleep and reload them when selected. Automatic sleep is
opt-in. Bulk and timed sleep skip the foreground, split panes, pins, loads
and playing media. Sleeping a page releases its view. Form contents can be
lost on reload and the memory indicator measures the whole process.

[Chrome Memory Saver](https://support.google.com/chrome/answer/12929150?hl=en)
accounts for partially completed forms and lets users exempt sites.
[Firefox](https://support.mozilla.org/en-US/kb/unload-inactive-tabs-save-system-memory-firefox)
also unloads inactive tabs when memory runs low. Heion needs reliable
form and capture signals, site exceptions and platform pressure handling
before enabling automatic unloading more widely. Keep Back/Forward state
and input latency in the [test matrix](TESTING.md#keyboard-and-tab-memory).
The [0.3.1 measurements](PERFORMANCE.md) separate live tabs from discarded
documents and describe how to reproduce both cases.

## Media and downloads

- **Adaptive playback.** The opt-in `media-source` feature is selected by the
  release builds for macOS, Linux and Windows. When a seek lands in a gap,
  playback waits for the missing segment. Rapid seeks use the most recent
  target. Appending data after `endOfStream()` can restart playback at the
  previous position. Closing the document releases buffered data.
  The [changelog](../CHANGELOG.md) records HD YouTube playback.
  [SERVO.md](SERVO.md#build-the-macos-streaming-package) documents window-based
  fragmented MP4 and WebM support, codec detection, and the current limits
  around workers, `ManagedMediaSource`, cross-codec `changeType` and AV1. DRM/Encrypted
  Media Extensions remain a separate gap.
- **Downloads.** With `engine-downloads`, accepted responses transfer in the
  background. Cancel stops the transfer and cleans up partial files. Retry
  starts a fresh request, and duplicate filenames are handled without
  overwriting. The list of finished downloads is kept per profile across
  restarts (`downloads.json`, the latest 200), and on macOS a finished file
  can be dragged out of the downloads card or page to Finder or Mail.
  Pause/resume and continuation after restarting need engine support and
  persistent transfer state.

## Heion integration

| Gap | Starting point |
| --- | --- |
| Fullscreen | A page's fullscreen request takes the window into native fullscreen and hides the chrome; Escape, switching or closing the tab, and leaving fullscreen put it back. Waiting on a check by hand from a button, a video and an iframe. |
| Web content accessibility | While an assistive technology is listening, the active tab's page builds Servo's AccessKit tree, grafted into Heion's own, and actions on page nodes go to the engine. Waiting on a check with VoiceOver. |
| OS links and dropped files | On macOS, Heion takes the `GURL` and `odoc` Apple Events from launch on, so links and HTML files open in new tabs whether Heion is running or not, and a file dropped on the window opens. On Linux and Windows, links and files arrive on the command line. |
| Site prompts | [The delegate](../src/app.rs) names the requesting view's top-level host, and the fork reports the requesting frame's origin for permissions. Every kind of prompt queues per tab, so one tab's never cancels another's, and a sign-in prompt goes when its tab starts loading another page. A page's own dialogs still go only on navigation, not when a frame that raised one is removed. |
| Site data controls | [Browsing data](../src/browsing_data.rs) can clear cookies or local/session storage globally or for one site. IndexedDB and cached files remain. Change [site permissions](../src/site_permissions.rs) in Settings › Websites or the connection popover. Settings can also forget a site. Camera and microphone permissions are checked on each request. Other features can keep the previous answer until reload. |
| Connection status and HTTP authentication | The address badge derives its lock from the URL scheme. Connection state needs engine reporting. The HTTPS authentication prompt offers a saved login. Without one it asks for a username and password, and offers to save them once the HTTPS page loads without asking again. A login sent through a page's own form is offered for saving or updating as well, unless the page that follows shows the same sign-in form again, which is how a site turns a login down. |
| Protocol handlers | A page's `registerProtocolHandler` offer raises a prompt, and the answer is kept ([protocol handlers](../src/protocol_handlers.rs)); a site is not asked twice, and a private Space's pages are turned down. Links of a handled scheme, in a page or typed, open on the handler page, and Settings › Websites lists each site with a way to forget it. A link the engine cannot load and no site handles, such as `mailto:` or `tel:`, goes to the system's app for it once the person says yes ([external links](../src/external_links.rs)). |
| Native notifications | In the window while Heion is in front; also Notification Centre, the freedesktop notification server, or a Windows toast while it is not. Clicking one shows the tab that raised it. Icons and images go with them. Action buttons and the page's `click` event are unimplemented. |
| Geolocation | On macOS, Heion answers the API from Core Location through [`GeolocationDelegate`][geolocation], after the page's permission prompt and macOS's own consent. Linux and Windows have no provider yet. |
| Crash recovery | `notify_crashed` replaces the tab with `heion://crashed`, whose retry loads the original URL in full. ⌘⇧T reopens the last 25 closed tabs where they were. |
| Everyday desktop actions | Reopen closed tab and bookmark import/export are in; the macOS menu bar is in; a trackpad pinch magnifies the page about the pointer, and the address pill shows any zoom with a click back to actual size. Multiple windows need app work. |
| Display work area | `screen.availWidth` and `screen.availHeight` leave out the menu bar and Dock on macOS, the taskbar on Windows, and the panels the window manager reserves on X11 ([work area](../src/work_area.rs)). Wayland tells clients nothing about panels, so there the whole screen stands in, as in Firefox and Chromium. |

## Engine integration

- **Find in page.** Servo's `WebView` has no find API, so Heion searches
  with a script in the page (`src/find.js`). Servo cannot paint more than one
  selection and has no CSS Custom Highlight API, so
  the fork's "Paint find highlights" commit lets that script hand the
  engine ranges and colours to paint behind the text, without touching the
  page's DOM. It reaches same-origin frames only, and `::first-letter` text
  is not highlighted. `Range.getBoundingClientRect`
  can report a match far from where it is drawn, and a scroll made while the
  embedder evaluates a script does not reach the screen; the script works
  around both.
- **Top-level load failures.** Upstream Servo has load-status updates but
  no typed failure callback. The Heion fork adds `notify_load_failed`, which
  Heion maps to its offline, no such site, can't reach and certificate pages.
  The engine still has no way to accept a certificate it rejected, so the
  certificate page offers no way past it, and the address badge still follows
  the URL's scheme rather than the verified connection. The lock's panel
  reads the certificate, protocol and cipher with a handshake of its own,
  to public addresses only, so it describes the site rather than the very
  connection that rendered the page. Pages from this computer, files and
  Heion's own pages are named as such rather than "not secure".
- **Capture and WebRTC.** GStreamer builds support local [data channels](../tests/webrtc-loopback.html)
  and [two-way synthetic calls](../tests/webrtc-call.html). Secure sites can
  supply a STUN server or TURN relays. Without servers, ICE stays on loopback.
  The browser filters host addresses and supports a relay-only policy.
  Camera and microphone grants are separate and require the active top-level
  origin. **Allow once** covers one `getUserMedia()` request. Reopening a
  device can prompt again on the same page. Forgetting a grant leaves live
  tracks running. Use the tab’s stop control to end capture.
  Only default devices are available. Device labels appear during capture.
  Sonora uses remote audio in the same document for echo cancellation.
  Heion 0.3.2 uses ropus to encode and decode Opus audio for calls.
  File and streaming playback continue to use the media pipeline’s codecs.
  Physical devices and calling services need separate tests. Flatpak still
  needs a camera portal. Canvas capture does not yet supply canvas frames.
- **Calling site compatibility.** A remote track can play in one media
  element at a time. A second view of the same participant can fail.
  The [tested engine revision](https://github.com/Goddv/servo/commit/5421287aff3) lacks sender
  `replaceTrack()` and peer connection `removeTrack()`, `getReceivers()`,
  `getStats()` and `restartIce()`. Sender `setParameters()` resolves without
  applying changes. Once negotiation starts, `setConfiguration()` throws
  `InvalidModificationError` even for updated TURN credentials. Sites need
  to signal candidates from `icecandidate` events separately because
  `localDescription` omits newly gathered candidates.
- **Partial APIs and devices.** Servo exposes parts of Web Animations,
  Service Workers, MathML, and WebXR. Immersive sessions, physical gamepad
  events, and Web Bluetooth require platform integration. Credential
  Management calls in Servo currently reject with `NotSupportedError`.
- **Process isolation.** Private Spaces use Servo's private network and
  storage threads (see above), but every page still runs in Servo's default
  single process, without a sandbox. Investigate isolated browsing contexts
  and sandboxing on every platform before making isolation claims.
- **Login capture and printing.** The Heion fork reports form submissions
  with a filled password (`notify_form_submitted`). A browser print or PDF workflow still needs an evaluation of
  paginated rendering options.
- **Developer tools.** Settings › Websites › Developer tools starts Servo's
  DevTools server on `127.0.0.1:6080` (⌘⌥I, or Control-Shift-I, opens the
  switch), and Firefox's `about:debugging` inspects pages through it, each
  connection asked about first. Heion has no inspector of its own.
- **Ad and tracker protection.** The browser checks subrequests and redirects
  against [bundled EasyList and EasyPrivacy snapshots](../assets/filter-lists/README.md).
  Cosmetic hiding covers site filters and a bounded scan for matching classes
  and IDs at load. Dynamic ad insertion, scriptlets and automatic list refresh
  remain gaps. Cosmetic filters and extension styles use an
  [inline style element](../src/blocking.rs). A site’s Content Security
  Policy can block these styles and trigger a violation report. Network
  filtering runs separately.

## Extensions and sync

Heion 0.3.2 supports a [subset of Manifest V2 and V3](EXTENSIONS.md).
Import a folder or install a compatible extension from the Chrome Web Store
or Firefox Add-ons. Each import starts disabled. A toolbar pin is a shortcut
and grants no site access. Extensions stay off in private Spaces.

| Feature | What works | Limits |
| --- | --- | --- |
| Toolbar | Interactive popups, packaged PNG icons, badges and titles | Heion draws supported controls and a subset of flex and grid layouts. |
| Background | V2 pages and scripts, V3 classic and module workers, messaging, ports, timers and alarms | Nonpersistent workers can stop when idle. Scripts run in a supervised, sandboxed process. |
| Matching sites | Scoped CSS, static V3 block rules and [content scripts](EXTENSIONS.md#content-scripts) | Scripts see a limited document copy and can make selected text and style changes. Each frame must match. Only script entries without CSS support `all_frames`. |
| Current page | [On-demand scripts](EXTENSIONS.md#running-scripts-on-demand) via V3 `scripting.executeScript` or V2 `tabs.executeScript` | Both require `activeTab` and an explicit toolbar invocation. V3 also requires `scripting`. Only the active tab’s top frame is eligible. The script runs in isolation. Navigation ends the grant. |
| Tab information | Permission-filtered tab queries, lookups, events and messages | Check the extension’s permissions. The `tabs` permission can reveal titles and addresses for regular web tabs. |
| Storage | Separate data per profile and installation | `storage.sync` stays on this device. Removing the extension deletes its data. |

The extension sandbox applies to the script host. Servo still renders web
pages in the browser process. Extensions cannot run scripts in a page’s
own JavaScript environment, read cookies or fetch network resources.
[Package and execution limits](EXTENSIONS.md#compatibility-and-limits)
can prevent an extension from working even if it installs. Automatic
extension updates and browser sync remain open work.

## Platform validation

The desktop targets are macOS on Apple Silicon and Intel, Linux on
x86_64 and aarch64, and Windows x64. The following tests used
virtual machines or software rendering on 29 December 2026.

| Environment | Observed in Heion 0.3 | Still to check |
| --- | --- | --- |
| Windows 11 in Parallels, x64 Heion | DWM accepted Mica and Acrylic. Switching material changed the sidebar in light and dark mode. All six animated backdrops moved. Pausing the wallpaper stopped its motion. | Physical GPU drivers, battery saver, system transparency changes and older Windows versions. |
| Ubuntu 24.04 arm64, X11 and Wayland, Mesa llvmpipe | Basic and Neutral rendered separately. Missing photos used Grid in New Tab and Settings. A selected photo retained its original colours. The three GPU scenes used still images. | Accelerated Fjord, Horizon and Wave on physical GPUs and different compositors. |
| Ubuntu 24.04 x86_64, X11, Mesa llvmpipe | Aurora, Tidelight and Afterglow moved. Turning off wallpaper animation stopped Aurora. A selected photo kept its colours in both themes. | Hardware acceleration and a native Wayland session on x86_64. |

These checks cover appearance. The [package checks](TESTING.md#packaging)
and [release checklist](RELEASING.md) also cover installation and updates.
The Windows build tested here runs as x64. See [Windows on ARM64](PACKAGING.md#arm64).

## Update validation

The [0.3.0 build](https://github.com/Goddv/Heion/actions/runs/52499963907/attempts/4)
used Heion `90985df`, Servo `10f7f5d` and fork `f4c5daa`. All 37 files
matched the signed build record. The update feeds verified with the key
from 0.2.9.3. These checks used downloaded files. The [live update
checklist](UPDATES.md#smoke-test-a-release) covers delivery after publication.

- **macOS.** On Apple silicon, both the native app and the Intel app under
  Rosetta opened the tour and played its recordings. On both architectures,
  applying the Sparkle patches from 0.2.9.1, 0.2.9.2 and 0.2.9.3 reproduced
  the app from the full disk image. The apps have ad hoc signatures and
  no Apple notarization.
- **Linux.** Both AppImages reconstructed byte for byte from 0.2.9.3 using
  zsync. On Ubuntu ARM64, upgrading and reinstalling the Debian package
  and AppImage preserved the test Space and both tabs. A separate process
  ran the 0.3.0 restart logic. After an apt upgrade from 0.2.9.3, you may
  need to open Heion once from the applications menu.
- **Windows.** The Windows runner installed and launched the MSIX and
  exercised install, update and removal of the classic installer. The
  portable x64 build in Windows 11 kept the test Space, tabs and accent
  when opening light and dark profiles from 0.2.9.3.

[geolocation]: https://github.com/servo/servo/blob/26c7868903247e686fa38d3f4aa970c7078f732c/components/servo/geolocation_delegate.rs
