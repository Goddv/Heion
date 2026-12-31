# Architecture

The `heion` binary owns a winit window, runs Servo inside it and paints the
browser controls with egui. The `heion-core` library holds the parts that
work independently of Servo, including the theme and glass material, card
grid, gesture recogniser, atomic JSON store and a small HTTPS client.

Keeping engine-independent logic in `heion-core` lets CI run Clippy and
unit tests on every pull request without compiling Servo. The browser
re-exports the library’s modules at its crate root, so callers can use
paths such as `crate::theme::Palette`.

## Extension processes

Each scripted extension runs in a supervised QuickJS process. On macOS
and Linux, Heion starts another copy of the browser in host mode. Windows
uses the `heion-extension-host` workspace crate to build a separate
executable that can start inside an AppContainer without loading Servo,
ANGLE or GStreamer. The browser waits for the [host](PACKAGING.md#extension-host)
to confirm isolation before sending it any extension or page data.

## The frame pipeline

The interesting part is that the chrome and the engine **share a single GL
context**. That is what makes the browser feel like one surface rather than a
page in a box.

```
winit window
└── WindowRenderingContext            (surfman: the platform's GL backend)
    ├── EguiGlow                      built on the SAME glow context
    └── OffscreenRenderingContext     an FBO sized to the content rect
        └── Servo WebView(s)          one per tab
```

`RunningApp` is spread over three files beside [`main.rs`](../src/main.rs),
which keeps only `main`, the app structs and the waker:
[`events.rs`](../src/events.rs) is the winit `ApplicationHandler` and input
routing, [`redraw.rs`](../src/redraw.rs) composes and presents a frame, and
[`actions.rs`](../src/actions.rs) applies the `UiAction`s the chrome returns.
The chrome itself is [`src/ui/`](../src/ui/), one file per part (sidebar, tab
row, address pill, cards, pages) and the Settings controls under
[`src/ui/settings_page/`](../src/ui/settings_page/). `ChromeContext`
supplies browser state and desktop capabilities. The controls update that
state and return `UiAction`s for work such as navigation and persistence.

Each frame, in `RunningApp::redraw`:

1. `make_current` on the rendering context.
2. `EguiGlow::run` lays out the chrome. Inside that closure we
   - resize the active `WebView` to the content rect (× DPI scale),
   - call `webview.paint()`, rendering the page into the offscreen FBO,
   - register a `PaintCallback` on egui's **background** layer that blits the
     FBO into the frame, so every widget draws on top of the page.
3. `finish_content_frame` masks the blit's square corners and draws the card's
   shadow ring.
4. `prepare_for_rendering()` binds the window framebuffer, `EguiGlow::paint`
   runs (executing the blit callback first), then `present()`.

The backend under surfman is the platform's own: CGL with IOSurface and a
CALayer on macOS, EGL on X11 or Wayland, and ANGLE — EGL over Direct3D 11 — on
Windows. Windows takes ANGLE rather than WGL (the engine's `no-wgl` feature,
which is also what Servo's own Windows builds use): surfman's WGL backend hands
back a context nobody has made current, so the first `glGetString` call kills
the process, and it needs `WGL_NV_DX_interop2`, which plenty of drivers do not
have.

WebGPU is asked for the native API on each platform — Metal, Vulkan, Direct3D
12 — rather than wgpu's first choice; see `src/gpu.rs`. The same file reads the
driver's `GL_RENDERER`, `GL_VENDOR` and `GL_VERSION` once, with the context
current. Settings → About & Updates → Graphics displays these values.

Two consequences worth knowing:

- **A `WebView` is always exactly the size of its `RenderingContext`.** There is
  no per-view rect. "Putting the page in a sub-rect" means sizing the offscreen
  context to that rect and blitting it there.
- **Nothing clears the window framebuffer** — not surfman, not Servo. Heion
  clears it to transparent each frame, which is what lets the chrome be
  translucent over AppKit vibrancy or a supported Windows backdrop.

## Tabs

The browser writes the chrome session to `spaces.json` after changes. It saves
Spaces, tab order and URLs, a selection per Space, pins, and folder membership.
The loader reads profiles that saved only pins and folders. The active web tab
gets a `WebView` at launch. Other restored tabs get one the first time they
are selected.

[Tab](../src/state/tab.rs) owns its last activity time, page state and
optional Settings navigation. Moving a tab moves the time with it. Closing
a tab drops that state. Servo notifications supply the URL and title.
A popup may already have a title when adopted. The address field borrows
the active URL. The event loop still checks loading and navigation flags
because a reload can change them without another notification.

The active tab marker uses a pinned [Rune](https://github.com/anomalyco/rune)
`SpringTrack` in [the motion module](../src/ui/motion.rs). Retargeting keeps
its current position and velocity. Reduce Motion snaps to the selected row.
Only `rune-motion` and `rune-alloc` are linked. The window, event handling and
rendering still use Heion’s existing egui and Servo integration.

Loaded tabs share the window’s offscreen context. Switching shows and focuses
the selected view and hides the others. The last reference to a view closes it.
`favicons.rs` stores small thumbnails keyed by HTTP origin. Restored tabs,
History, Favourites, and New Tab reuse cached icons before a page loads.
Closing, sleeping or losing a view clears its per-page Quiet state and
queues cleanup of its live icon. The [preview cache](../src/tab_previews.rs)
holds up to 64 public pictures. At 1× a 272 × 170 texture covers the card.
At 2× and above it retains the previous 480 × 300 ceiling. That is 11.3 MiB
and 35.2 MiB respectively for 64 RGBA8 textures before driver overhead.

Heion keeps its current winit and egui integration. The [resize helpers](../src/ui/sidebar/resize.rs)
serve both splitters and the Updates demo. The [Split View module](../src/redraw/split.rs)
owns pane geometry and divider interaction. [Dashboard editing](../src/newtab/edit.rs)
uses the same placement rules for keys and drags. Servo already brings Tokio for
networking and Argon2 via WebCrypto. Neither needs another instance in
the chrome. Timer-based page cleanup runs on the existing script event loop.

Internal pages such as `heion://settings`, `heion://newtab`, and
`heion://history` are drawn by egui directly in the content rect.

Each Settings tab keeps [its own navigation state](../src/state/settings_navigation.rs),
including the selected section, query, result selection, scroll position
and back and forward history. [Settings search](../src/ui/settings_page/search.rs)
pairs stable address paths with translated labels, related controls and
keywords. A result and a direct address such as `heion://settings/backdrop`
use the same destination. The index never has to read the profile’s saved
logins or site list. [Settings](SETTINGS.md) describes the controls.

The Heion fork reports top-level load failures through
[`notify_load_failed`](../src/app.rs). Heion maps the network and certificate
errors to [built-in error pages](../src/trouble.rs), keeping the failed URL
for retry and the web view for Back. A crash drops the old view and opens
`heion://crashed`. Retrying creates a fresh view. Certificate failures have
no override.

### Release previews

The [Updates tour](../src/ui/updates_page/tour.rs) reuses the sidebar grip,
Horizon renderer, window palette and tab volume controls. Each example keeps its
state in the page UI. Only explicit navigation buttons send browser actions.
The website [runs its own examples](site/highlights.js) with captures of
the corresponding builds. Its Rain and Chimes samples start on request.
The [changelog](../CHANGELOG.md) links directly to the three demos. The
updater reads [plain text](../RELEASE_NOTES.md) and needs no web content.

## Between two pages

`transition.rs` chooses the transition from the page frame. In **Appearance
→ Page frame**, Card recedes and Edge to edge slides. The renderer also
supports a dissolving tint and motion under floating chrome.

The mechanism is one readback. A page is either an engine blit or an egui
drawing, and neither can be replayed after the fact — so at the one moment in
the frame where the framebuffer still holds the departing page (after
`EguiGlow::paint`, before `present`, which is where `shot.rs` also hooks in) a
scaled copy is read out, uploaded as a texture, and composited over the live
page for a couple of tenths of a second. `backdrop::PageBackdrop` does the
copying for both this and the frost; the two differ only in how large a copy
they take and how far it is blurred.

The copy is drawn in an `Area` at `Order::Background` — above the background
layer the page is painted into, below the `Order::Middle` the floating sidebar
uses — which is what puts the departing page *under* the chrome at the last
seam. It is clipped to the content rect rather than to the page rect: under
that seam the page runs on beneath the sidebar, and a readback of a composited
framebuffer cannot tell the page's pixels from the chrome's, so showing the
covered part would slide the chrome with it.

## Materials

`theme.rs` resolves a `Palette` — what colour things are — and carries a
`Material`, which is how they are built: fill, sheen, edge, lift, shadow reach,
glow, whether surfaces frost, and the row height, control padding and
animation time. `glass::shapes` reads all of it
from the palette it is already handed, so a material reaches every surface in
the application without a signature changing anywhere.

Surfaces have a class — `Surface::{Card, Menu, Input}` — the way an element has
one in CSS, and the class carries the weight rather than the call site. Corner
radii are named on the same principle, by `Tier`, and `theme::CORNERS` says how
round each is on the system Heion was built for: Windows has WinUI's corners,
Linux libadwaita's and the Mac its own. `Glass::of(surface)` and
`Glass::tier(tier)` are how to ask, and `palette.rounding(tier, rect)` where an
element may be too low for the tier's corner. `theme::apply` feeds egui's own widget styling from the same material,
so its popups and dropdowns are the same glass as everything drawn by hand.

This is the seam a theme for another platform is written against, and
[THEMING.md](THEMING.md) is the guide to it.

Frosting needs something from outside, because egui cannot blur a shape's
backdrop as it draws it. It does not have to: the palette carries a `Backdrop` —
an already-blurred texture, the rectangle it covers, the uv within it, a coarse
luminance map, and how far past its own edges it may be sampled — and every
glass surface inside that rectangle samples it through the same mapping. Nothing
at the call sites changes.

Three things supply one, and all three take it the same way: a copy of the
framebuffer, straight after whatever filled the content rect and before anything
sits on top of it. `src/backdrop.rs` does the taking — a `glBlitFramebuffer`
downsample, one small `glReadPixels`, a CPU blur, throttled to about eight a
second. The web page's copy is taken after the engine's blit, the new tab page's
after its backdrop is painted, and Settings' after its base and navigation
column.

The moment is the design. Shapes within a layer are drawn in the order they were
added, so taking the copy at that point is what keeps a surface from frosting
against its own previous reflection.

The window backdrop comes from AppKit on macOS and DWM on supported
Windows systems. [The redraw pass](../src/redraw.rs) checks availability
before resolving the material shared by the sidebar and **Match window**.
Linux uses an opaque window base. The blur sampled from page content is
independent of this choice. See [Theming](THEMING.md#glass-and-the-backdrop)
and [Windows materials](WINDOWS-MATERIALS.md).

## The new tab page

`newtab.rs` draws the native search capsule, optional dashboard, and wallpaper
picker. The dashboard reads the clock, history, pinned tabs, and Spaces locally.
The checklist persists in the profile alongside history and favourites.

`heion_core::newtab_widgets` handles grid placement, resizing, and overlap
checks. Older six-column placements migrate on load. The dotted backdrop
paints the pointer glow in the background layer before the glass surfaces
sample it. Its trail requests frames until it fades.

`scene` draws the Fjord, Horizon and Wave backdrops on the GPU in an egui
paint callback, and keeps their clock and camera. Fjord and Horizon share the
aurora shader. Fjord reflects the light in the water over two bundled
pictures, night and day. They are read on a thread
and only the one that shows stays in memory. `newtab_hero.rs` lays out and
draws the clock, date and greeting. First-run setup (`ui/setup.rs`) paints the
chosen backdrop through the same code and shares the scene's clock, so the
first new tab page carries on where setup ends. A scene restores the draw
framebuffer it was given because overlay glass redirects drawing into its own.

On a recognised software renderer or after shader creation fails, the
paint callback requests a frame for the still image. Horizon and Wave
share one renderer state. Fjord tracks its own. The scene clock stops
requesting idle frames for a still image while the opening animation
and pointer feedback can finish.

`newtab_wallpaper.rs` draws the procedural gradients and prepares custom images
on a worker before uploading a texture. `pictures.rs` keeps the reader's own
pictures: each is resized, stored inside the profile, and has a name, dim, blur
and focus that can be edited later. `ui/backdrops.rs` is the gallery they are
chosen from. If a custom picture cannot load, New Tab, setup and the
gallery use Grid without overwriting the saved picture. The Apple Silicon
bundle loads the Swift Image Playground
bridge only when the framework is available.

On macOS, `aerial` reads local wallpaper manifests and previews. Only an
explicit download saves a movie in the profile cache. An AVFoundation
worker reads video frames on demand and updates one sRGB texture, without
audio or an accent overlay. Worker repaint requests wake the event loop
even when the pointer is still. Once the page stops asking for frames the
worker releases its decoder and retains the last image and position.

Clicking the search capsule sends its bounds with `UiAction::OpenCommandFrom`.
`ui/command.rs` uses those bounds to animate the search field into place and
keeps the results scrollable when the window is short.

First run and Settings use the same controls (`widgets.rs`): the buttons,
fields, switches, sliders and segmented rows are drawn once and take their
material from the palette.

## Trackpad

The core gesture recognizer reads phased scroll events. `pull_refresh.rs`
checks the active page and its scroll container before tracking a downward
pull. It requests a reload on release when the threshold is reached and the
same page is still active.

## State and events

**Nothing in `src/ui/` touches the engine.** No `servo::` call, no filesystem, no
threads, no network, no clock. That rule is real and it is kept, and it is the
one to keep keeping: if you find yourself reaching for the engine there, add a
`UiAction` instead.

It used to say the interface code was *pure* — that it drew from state and returned a list
of actions. That half was never quite true. `ChromeContext` hands it `&mut
BrowserState`, `&mut Settings`, `&mut Library`, `&mut Vault` and `&mut
Controls`, and it writes through all of them: some two dozen assignments
straight into `chrome.settings.*` and `chrome.browser.*`. `UiAction::SettingsChanged` does not
mean "please change this"; it means "I have changed it — write the file and
re-apply the theme."

That is an ordinary immediate-mode arrangement and it works. It is written down
here because the difference matters: you cannot exercise the chrome by feeding
it a state and reading back the actions, since half of what it did never
appears in the list.

The engine talks back through `AppState`, which implements `WebViewDelegate` for
every tab. Delegate callbacks arrive on the main thread inside
`servo.spin_event_loop()`, which must be called after **every** winit event or
nothing repaints.

Because delegate callbacks fire while the engine holds its own borrows, work
that needs `&mut` state is queued (`pending_popups`, `pending_closes`,
`download_events`) and drained in `redraw`. Doing it inline is how you get a
`RefCell` panic.

**Drain into a `Vec` first.** A `drain` iterator holds the `RefMut` for the
whole loop body, and these loop bodies re-enter the engine — adopting a popup
focuses a webview, closing a tab drops the last handle to one. Either can
dispatch a delegate callback that pushes onto the queue being drained, and that
second `borrow_mut` panics. `AppState::sync` did exactly this for two years
before anyone noticed, which is a fair measure of how narrow the window is and
how little that helps once it opens.

## Rendering the chrome

- `theme.rs` resolves a `Palette` from the theme mode, system appearance and
  accent. Everything else takes colours from it; nothing hard-codes a colour.
- `glass.rs` builds the translucent material as a shape list, so callers can
  either paint it directly or reserve a slot and backfill it once a container's
  real size is known.
- `widgets.rs` replaces egui's stock checkbox/slider/radio with controls that
  share the chrome's radii, accent and animation timings.
- `icons.rs` renders [Phosphor](https://phosphoricons.com) glyphs from a
  vendored font, so icons are crisp at any size.

Gradients over translucent chrome must interpolate in **premultiplied** space;
`theme::mix` returns an opaque colour and will silently produce a black band if
used for that.

## Downloads

See [SERVO.md](SERVO.md). In short: with the engine patch, Servo offers the
embedder any response it cannot render, keeps performing the transfer, and
streams chunks to `AppState`; `downloads.rs` writes them to a `.part` file and
renames on completion.
