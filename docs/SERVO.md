# Living with the Servo engine

Heion's engine changes live as commits on
[Goddv/servo main](https://github.com/Goddv/servo/tree/main), which tracks
[Servo upstream main](https://github.com/servo/servo/tree/main) by merging it
in. Every platform's build refreshes both: it uses the fork when it already contains
upstream, and merges the two when upstream has moved on. If they clash,
preparation stops before the checkout changes. Merge upstream into the fork,
settle the clash there and push it. Any `patches/servo/*.patch` file is applied
on top, for a change not yet moved to the fork. The build keeps its managed
checkout beside the main Heion checkout, for example at `../Heion-servo`.
Cargo's output stays in `CARGO_TARGET_DIR`.

Heion 0.3.2 applies two local patches in [patches/servo](../patches/servo)
on [Servo 0.10.0](https://github.com/servo/servo/commit/b7d21bd1a40), merged
into the [Heion fork](https://github.com/Goddv/servo/commit/8edf8a5784c). One handles
stream lifetimes, signed offsets, range intersection and Web Audio. The
other uses [ropus](https://docs.rs/ropus/0.14.0/ropus/) for both directions
of WebRTC audio. GStreamer still resamples input, carries standard Opus
packets over RTP and plays ordinary files. The call encoder uses 20 ms
frames at 48 kHz. Keep the system Opus plugin for ordinary playback and
interoperability tests.

The [merge for Heion 0.3.1](https://github.com/Goddv/servo/commit/5421287aff3)
on 31 December 2026 brought the fork up to upstream commit
[2c834529f92](https://github.com/servo/servo/commit/2c834529f92). It clashed
in ten files. Upstream's own `caches.match()` replaced the fork's, and its new
CSS Grid Lanes met the fork's line breaks in the layout code. A
[first merge](https://github.com/Goddv/servo/commit/af58658cea0) for 0.3.1, at
[76604307a60](https://github.com/servo/servo/commit/76604307a60) the day
before, clashed in three files, over the report of a module script that fails,
resource policy checks that upstream had moved, and key ranges in IndexedDB.
The ten changes that the 0.3.1 previews applied as patches followed it onto
the fork.

Heion 0.3.0 was tested on macOS with
[upstream 10f7f5d2441](https://github.com/servo/servo/commit/10f7f5d2441) and
[fork f4c5daab8a6](https://github.com/Goddv/servo/commit/f4c5daab8a6).
A release's `servo-revisions.txt` names the pair it was built from.

The [merge for Heion 0.2.9.3](https://github.com/Goddv/servo/commit/0dbadf70a7e)
on 28 December 2026 brought the fork up to upstream commit
[5e3bb32df57](https://github.com/servo/servo/commit/5e3bb32df57).
The [merge for Heion 0.2.9.2](https://github.com/Goddv/servo/commit/9ca05150a65),
the same day, was at
[3033ba4e93f](https://github.com/servo/servo/commit/3033ba4e93f). It clashed
with the fork's patches in six files, over text
decorations, the ellipsis of a clamped line and Web Locks in workers. An
[earlier merge](https://github.com/Goddv/servo/commit/817b8ec1a96), on
24 December, clashed over flexbox baselines and the report of an uncaught
script error. Each merge's message says how the clashes were settled.
Earlier merges are in the
[fork's history](https://github.com/Goddv/servo/commits/main), and
[CHANGELOG.md](../CHANGELOG.md) says what each Heion release brought.

Upstream dropped the HarfBuzz-backed `harfrust` feature and the
`dom_cookiestore_enabled` preference with it, so Heion no longer asks for
either.

## Changes carried on the fork

- [File downloads](https://github.com/Goddv/servo/commit/7ab8fbfeed26) offers
  attachments, unrenderable responses, and eligible `download` links to
  Heion. After consent, Servo streams the original response so redirects,
  authentication, and cookies still apply. Heion saves in the background and
  publishes the completed file without overwriting an existing file. Cancelling
  stops the fetch and discards the partial file. Retry sends a fresh GET as a
  download, including when the browser would normally show the response inline.
  The same patch gives desktop servoshell a native Save dialog and a cancellable
  transfer. Build Heion with `--features
  engine-downloads`. The downstream patch carries the prototype discussed in
  [Servo issue #40210](https://github.com/servo/servo/issues/40210).
- [Text-only web notifications](https://github.com/Goddv/servo/commit/7ab8fbfeed26)
  delivers notifications that have no images, icons, or badges to fetch.
- [Media Source Extensions](https://github.com/Goddv/servo/commit/7ab8fbfeed26)
  connects Servo's media elements to the GStreamer MSE backend. Heion enables
  it with the optional `media-source` feature.
- [The end of a stream](https://github.com/Goddv/servo/commit/4bf6a0260da)
  sets the position to the duration when the player reports the end, so
  `ended` and `paused` agree with their events.
- [Appending after `abort()`](https://github.com/Goddv/servo/commit/e1e142dbf63)
  clears `updating` at once and gives the cancelled append its own `abort`
  and `updateend`.
- [Silent playback](https://github.com/Goddv/servo/commit/92b801844684) adds
  `MediaSessionPlaybackState::PlayingSilently` for a webview that plays only
  media that is muted, has a volume of zero or has no audio track. Media sources
  and streams count as audible, since they can get audio at any time. Heion
  shows a tab's speaker only for `Playing`, but keeps the tab awake for both.
- [The volume of a webview](https://github.com/Goddv/servo/commit/2a377780901)
  adds `WebView::set_volume()`, which scales the players and audio contexts of
  a page and its frames on top of what the page sets. Each player has its own
  GStreamer `volume` element, since the volume of an audio sink can belong to
  the whole application. `build.rs` looks for this function and sets
  `servo_tab_volume`. With an engine that lacks it, a tab's speaker can't be
  clicked.
- [The Opus parser on macOS](https://github.com/Goddv/servo/commit/bb78d8bb500)
  is in the plugin list both macOS and Windows load, for Opus in WebM.
- [Inline SVG color](https://github.com/Goddv/servo/commit/5e8ff4d06950)
  preserves the root SVG's color and simple fill and stroke values during
  rasterization. Icons that inherit these properties from the page keep their
  colors when the page changes themes.
- [Media device exposure](https://github.com/Goddv/servo/commit/770a7ada0f8e)
  controls camera and microphone enumeration and capture separately from
  WebRTC peer connections.
- [WebRTC data channels](https://github.com/Goddv/servo/commit/8a151c74eeac)
  loads the SCTP and SRTP plugins and turns backend data channel creation
  failures into JavaScript errors.
- [Legacy document collection](https://github.com/Goddv/servo/commit/8cb2d0bcdb17)
  implements `document.all` as a live, callable collection with the JavaScript
  behavior specified for legacy compatibility.
- [CSS text overflow](https://github.com/Goddv/servo/commit/57d5cd661320)
  draws single-value `text-overflow: ellipsis` in horizontal text with hidden
  or clipped overflow. It retains the original text and geometry for selection
  and DOM queries. Vertical text, scrollable overflow, and other marker values
  still need layout support.
- [Inline SVG updates](https://github.com/Goddv/servo/commit/9d0cdc348983)
  redraws rasterized SVGs when their descendants change. This covers controls
  that update a path or retarget a `use` element as their state changes.
- [Non-wrapping text beside floats](https://github.com/Goddv/servo/commit/5918ab46a83d)
  keeps text on the same line as a leading float when wrapping is disabled,
  including when the float is wider than the available space.
- [Inline SVG strokes](https://github.com/Goddv/servo/commit/88753f78f01f)
  preserves CSS stroke paint, width, and dashes when inline SVG is rasterized.
  A CSS state change can update these properties on an existing path.
- [The `:has()` selector](https://github.com/Goddv/servo/commit/cdca89c091a)
  is backported from [servo/servo#50554](https://github.com/servo/servo/pull/50554),
  which is still in review upstream. It ports Gecko's relative selector
  invalidation, so `:has()` styles update when attributes, element state or
  children change, and [adapts it](https://github.com/Goddv/servo/commit/3c4b344d488)
  to the newer Stylo. Heion turns on `layout.css.has-selector.enabled`. Without
  it, a rule whose selector list mentions `:has()` is dropped entirely; GitLab
  hides its empty side panel that way, and the panel covered the page. Drop
  these commits when the pull request lands upstream.
- [Smooth wheel scrolling](https://github.com/Goddv/servo/commit/40e72d95f94)
  lets an embedder mark a wheel event as smooth. Script still gets one
  `wheel` event with the whole delta, but the renderer then glides the page
  by it over about 150 ms instead of jumping, adding notches that arrive
  meanwhile and keeping to the scroll container it started in. Heion marks
  mouse-wheel notches this way and leaves trackpad scrolling alone.
- [Line clamping](https://github.com/Goddv/servo/commit/1df8c45791c) lays
  out `display: -webkit-box` as a flex container and clamps the lines of a
  vertical `-webkit-box` with `-webkit-line-clamp`, as Chrome and Firefox do.
  Lines are counted across the box's in-flow blocks, its automatic height ends
  after the last line kept, and that line ends with an ellipsis when more of
  its paragraph follows. It needs the Stylo patch below. The unprefixed
  `line-clamp` stays off, as in Chrome. GitLab clamps its commit titles to one
  line this way.
- [Flex intrinsic sizes](https://github.com/Goddv/servo/commit/7f1addf2f6c)
  uses the Web-compatible intrinsic main sizes from css-flexbox 9.9.1.2:
  the sum of the items' contributions, or for a multi-line container the
  largest min-content contribution. Upstream still uses the ideal algorithm
  of 9.9.1.1. `row-005` and `row-008` now pass what Chrome passes.
- [The fork’s top-level await fix](https://github.com/Goddv/servo/commit/6d3462d2510)
  deferred error reporting for pending modules. On newer builds,
  [upstream’s asynchronous handler](https://github.com/servo/servo/commit/7b127267076)
  covers both pending and settled evaluations. Only one handler reports
  each rejection. In the packaged macOS preview, a local module using
  top-level `await` resolved to 42. The rejection case produced one error
  with the module URL and line number and no unhandled rejection.
- [Web Locks](https://github.com/Goddv/servo/commit/fe984769b83) implements
  `navigator.locks` for windows and workers. A thread in the storage component
  holds every origin's lock manager. Documents release their locks when they
  unload, workers when they shut down, and a global's dedicated workers with
  it. Not implemented: back-forward cache eviction, partitioned locks, storage
  buckets, service worker client ids, and names with lone surrogates.
  [Expectations](https://github.com/Goddv/servo/commit/4f1392f26c5) record those.
- [Close-delimited HTTPS bodies](https://github.com/Goddv/servo/commit/73f21f54722)
  accepts an HTTP/1 body without `Content-Length` or chunked coding that ends
  without TLS `close_notify`. Without it, no HTTPS WPT test loads locally.
- [Null promises](https://github.com/Goddv/servo/commit/1726a49d036) converts
  `null` to a resolved promise, and
  [unstringifiable errors](https://github.com/Goddv/servo/commit/7cd08ac4d6f)
  are reported instead of panicking.
- [Interface list](https://github.com/Goddv/servo/commit/5aba33e0434) adds
  `CSSContainerRule` and `HTMLAllCollection`, which the fork exposes, to
  Servo's exposed interface test.
- [Service worker ready](https://github.com/Goddv/servo/commit/e0b0fc00345)
  implements `navigator.serviceWorker.ready`, which Servo left out; Instagram
  stopped during startup without it. Registrations do not yet tell pages when
  their workers change, so a pending `ready` matches the page's registration
  again, after 250 ms and then less often, up to every 5 seconds, until it has
  an active worker. Registration objects also take their waiting and active
  workers now. Replace the retry with update registration state tasks when
  Servo queues them.
- [Service worker registration](https://github.com/Goddv/servo/commit/5c282c98b4d)
  keeps the workers a registration was given when its own service worker reads
  `registration`.
- [Polygon clip paths](https://github.com/Goddv/servo/commit/e550867a0c1)
  clip an element to `clip-path: polygon()`: its bounding box plus an alpha
  mask of the polygon, rasterized at device resolution with tiny-skia by the
  image cache, which keeps the 128 most recently used masks. WebRender and
  layout hit test against the polygon itself. A polygon with fewer than three
  points or no area clips everything, which is how eBay and others hide text
  meant only for screen readers; Servo used to ignore polygons and show it.
- [CSS mask images](https://github.com/Goddv/servo/commit/f2ec502a0ad0)
  paints the first `mask-image` layer that names an image, through a WebRender
  image-mask clip on the element's stacking context, with `mask-size`,
  `mask-position`, `mask-origin` and `mask-clip`. The image cache uploads the
  image's alpha channel once for it. Sites such as Wikipedia and MDN draw their
  icons this way. Gradient masks, several mask layers, and a mask repeated into
  a larger area are not painted yet. Heion turns on
  `layout.css.masking.enabled`.
- [Gradient text](https://github.com/Goddv/servo/commit/a4098fb6bed1)
  paints `background-clip: text`. Layout collects the glyphs, decorations and
  ellipses of a box and its in-flow and floated descendants, the fonts crate
  draws them into an alpha mask with WebRender's glyph rasterizer, so they
  match ordinary text, and the image cache keeps the masks that recent display
  lists use, up to 32 MB. WebRender takes image masks only on stacking contexts,
  so the background layers sit in one clipped to the mask. Dotted, dashed and
  wavy lines are drawn solid, rounded and polygon clips of descendants are
  ignored, and so is perspective. Heion turns on
  `layout.css.background-clip.text.enabled`.
- [SVG masks and backgrounds without a size](https://github.com/Goddv/servo/commit/9c6a6b14cb7a)
  sizes an SVG that has a `viewBox` but no `width` or `height` as `contain`
  when `mask-size` or `background-size` is `auto`. The image cache reads the
  root element's own dimensions for it, since usvg fills in missing ones from
  the `viewBox`. An SVG without a `viewBox` keeps the size usvg gives it. An
  image too large for whole pixels, as a
  [border image](https://github.com/Goddv/servo/commit/50deb317837) too, no
  longer panics.
- [SVG images without a size](https://github.com/Goddv/servo/commit/950623466609)
  gives `<img>` the same natural dimensions, so an SVG with only a `viewBox`
  is laid out by its aspect ratio like an inline `<svg>`. A grid item without
  a natural width takes it from its aspect ratio as well. An image from the
  CSS `content` property still takes the size of the `viewBox`.
- [SVG proportions](https://github.com/Goddv/servo/commit/d08226ab2f1a)
  draws an SVG at the size of its box by `preserveAspectRatio`. The image cache
  reverts the `viewBox` transform that usvg applied for the document's own
  size and applies the one for the box. It also paints the root element's
  `background-color` over the whole box, where usvg only covers the `viewBox`,
  [unless usvg does not support the color](https://github.com/Goddv/servo/commit/7d24564e7ff).
  An SVG without a `viewBox` is still stretched, as it should be, except
  inline, where it is not scaled. Links into a `<view>` element are not
  supported, so its `preserveAspectRatio` has no effect. An `<img>` whose SVG
  has `preserveAspectRatio="none"` still takes an automatic height from the
  `viewBox`, where Chromium uses 150 pixels.
- [Mouse click events](https://github.com/Goddv/servo/commit/44f3d130b96c)
  exposes `click` and `auxclick` from mouse input as `PointerEvent` instances.
- [Inline SVG paint variables](https://github.com/Goddv/servo/commit/fa44c843967a)
  resolves CSS variables in SVG fill and stroke attributes before rasterizing
  inline SVG.
- [Steady inline SVGs](https://github.com/Goddv/servo/commit/1d197282ffb)
  keeps painting the last rasterized image of an inline SVG until the one for
  its latest change is ready, so an SVG that keeps changing neither blinks nor
  stays blank. It also gives elements nested in an SVG computed styles, and
  resolves `stop-color` and `stop-opacity` through style. Heion turns on
  `layout_css_svg_properties_enabled` for the latter. GitHub's homepage draws
  its background grid this way. CSS `opacity` and animations inside an inline
  SVG are not applied yet.
- [Container queries](https://github.com/Goddv/servo/commit/76b59037e61e) report
  each query container's content-box size from the previous layout to the
  style system. When a container's size changes in an axis it contains, layout
  restyles the container's subtree and lays out again, at most three extra
  times per reflow. The patch also exposes `@container` rules to scripts as
  `CSSContainerRule`. It needs the Stylo patch below.
  [A follow-up](https://github.com/Goddv/servo/commit/0205b0f854fd) adapts it
  to upstream's `with_fragments` returning the callback's value.
- [Find highlights](https://github.com/Goddv/servo/commit/8d2f3986cc9e) let script the embedder evaluates
  hand back ranges and colours that layout paints behind the text, through
  hidden `textHighlights` and `textHighlightColors` properties on its result.
  Heion's find in page uses them to highlight every match.
- [The merge with servo/servo 40745e65b0d](https://github.com/Goddv/servo/commit/95e1c2c33665)
  carries upstream's response backpressure inside the download streaming
  above, and paints find highlights where upstream now paints the selection.
- [Load failures](https://github.com/Goddv/servo/commit/dd4a489ba022) adds
  `WebViewDelegate::notify_load_failed` with a `LoadFailure` that tells a
  certificate error, an unknown host, a timeout and a failed connection
  apart. Network errors from the HTTP client keep their chain of causes, which
  is what says a DNS lookup failed. Heion shows its own error pages from it.
- [Permission origin](https://github.com/Goddv/servo/commit/a3aa9b80ceab)
  adds `PermissionRequest::requesting_origin`, the origin of the document
  that asked, so Heion can name a frame that asks rather than the page
  around it.
- The [larger HTTP/2 header limit](https://github.com/servo/servo/pull/49981)
  and [Unicode property names on DOM collections](https://github.com/servo/servo/pull/50348)
  come from upstream. The fork carried its own fix for the second until
  upstream's landed.
- [Webview rects](https://github.com/Goddv/servo/commit/9031b162100) adds
  `WebView::set_rect`, which places a webview inside its rendering context
  rather than over all of it. Its frame starts at that rect's origin, so pinch
  zoom stays about the webview, and hit tests offset embedder points by it.
  Split View paints two pages of one context side by side with it.
- [Site user agents](https://github.com/Goddv/servo/commit/6f8a7ea6378) adds the
  `user_agent_site_overrides` preference: lines of a host, a tab and a user
  agent. A request takes the first named among its URL's host and its
  origin's; WebSocket handshakes go by their URL, and `navigator.userAgent`
  by the document's. Anything unnamed keeps `user_agent`. Heion's site panel
  writes it and sets it at run time.
- [Private webviews](https://github.com/Goddv/servo/commit/3cf7e131292) adds
  `WebViewBuilder::private`, carried to the constellation in
  `NewWebViewDetails`, so a top-level webview uses the private resource and
  storage threads Servo already keeps; a crashed page's replacement stays
  in its session. `SiteDataManager::clear_private_data` clears the private
  cookie jar and private web storage without touching public data.
- [Form submissions](https://github.com/Goddv/servo/commit/7e7bbafa1b2) adds
  `WebViewDelegate::notify_form_submitted` with a `FormSubmission`: the
  document URL, the resolved action and the form's enabled text-like and
  password inputs (type, name, id, `autocomplete`, value). It is sent once a
  user's submission validates and before the `submit` event fires, and when
  script calls `form.submit()`, only for forms with a filled password field.
  Its `Debug` leaves the values out. Heion offers to save the login.
- [Frames for the embedder](https://github.com/Goddv/servo/commit/af5211681c8)
  adds `WebView::frames`, which lists the fully active documents a webview
  shows (top-level first, each with its parent and URL), and
  `WebView::evaluate_javascript_in_frame`, which runs script in one of them
  with that document's origin and refuses one no longer shown.
  `EmbedderControlId::document` names a control's document. Evaluation
  callbacks run after the evaluator is released, so one can start another.
  Heion fills, offers and checks logins in the frame that holds the form.
- [Page color schemes](https://github.com/Goddv/servo/commit/6e2a84f27f2) gives
  a page only the schemes it says it supports, through `color-scheme` or
  `<meta name="color-scheme">`, and light when it says nothing. Upstream uses
  the preferred scheme for those pages, which put pale default text on white in
  dark mode. The canvas is painted in the root's `Canvas` color; a frame's only
  when its scheme differs from its `<iframe>`'s, which `ViewportDetails` now
  carries. It needs the Stylo patch below.
- [Bodies inserted later](https://github.com/Goddv/servo/commit/101166093f2) no
  longer put a loaded page back to `LoadStatus::HeadParsed`, from which it never
  completed again. `DOMParser` and script that replaces the body did that.
- [List numbers and counters](https://github.com/Goddv/servo/commit/6aebef877973)
  gives CSS counters their values, which were always zero. Boxes are built in
  parallel and often for a part of the page only, so a pass of its own counts
  through the whole flat tree. It first runs when a box shows a number, then
  before boxes are rebuilt, and dirties the elements that show an outdated one.
  Scopes follow the current CSS Lists draft, except that `ol`, `ul` and `menu`
  number their items even if the page replaces their `counter-reset`, as in
  Chrome and Safari. `@counter-style` rules and `contain: style` are not
  supported. Upstream tracks counters in
  [Servo issue #30365](https://github.com/servo/servo/issues/30365).
- [WebGPU event loops](https://github.com/Goddv/servo/commit/9ac8ab47c14) start
  a graphics worker on the first adapter request and release it with its
  script event loop. Two sandboxed frames on the same host can allocate
  the same adapter ID because their requests now go to different workers.
  Dedicated workers share their owner's IDs and reply port. Shared and
  service workers have no matching port, so requests there resolve to
  `null`.
- [Discarded documents](https://github.com/Goddv/servo/commit/5d26e86e9df)
  are collected on their script thread two seconds after a top-level document
  goes away. Other discards in that interval share the request. The callback
  holds no reference to the document. Cached history entries remain live and a
  change of tab alone schedules no collection.
- [Text runs and fragments](https://github.com/Goddv/servo/commit/338b250730d)
  keep their first entry inline, since most have only one.
- [Shared raster pixels](https://github.com/Goddv/servo/commit/8f6d6c42924)
  keep one copy of an image that several documents of the same origin have
  decoded, in a bounded index of weak references within each image cache
  factory. Private event loops have a separate factory.
- [Cache Storage](https://github.com/Goddv/servo/commit/a2ad76b3f14) compares
  the method of the request a page looks up, so a `POST` finds a stored
  response only with `ignoreMethod`. The `caches.match()` in that commit gave
  way to upstream's. Caches are in memory only and don't persist across
  restarts.
- [Redirects](https://github.com/Goddv/servo/commit/d91931bca42) reach a
  request interceptor with the address they lead to, so a blocked address stays
  blocked when another one redirects to it.
- [Media metadata](https://github.com/Goddv/servo/commit/f0ab3e6ccde) queries
  a seekable pipeline once when its first duration is unknown.
  [Media Source duration](https://github.com/Goddv/servo/commit/81c758ea3ca)
  reads the page's declared duration when the first player snapshot omits it.
- [WebRTC data channels between peers](https://github.com/Goddv/servo/commit/d29354caafc)
  and [camera and microphone](https://github.com/Goddv/servo/commit/4bc90175bdf)
  are described [below](#web-features-and-calls).

## Stylo patches

Servo takes Stylo from Git at the revision its `Cargo.toml` pins.
`prepare-servo.sh` keeps a patched copy beside the Servo checkout, for example
at `../Heion-servo-stylo`, and applies `patches/stylo/*.patch` to it. Cargo
only honours `[patch]` from the workspace root, so Heion points the Stylo
crates at that copy: `.cargo/config.toml` covers the `../servo` checkout that
CI uses, and the build scripts pass the same override for
`HEION_SERVO_CHECKOUT`.

- [Container queries](../patches/stylo/0001-enable-container-queries.patch)
  parse `@container` rules, the `container` shorthand, and the `cqw`, `cqh`,
  `cqi`, `cqb`, `cqmin`, and `cqmax` units in Servo builds when
  `layout.css.container-queries.enabled` is set. Heion enables it.
- [Legacy box and line clamp](../patches/stylo/0002-webkit-box-and-line-clamp.patch)
  parses `-webkit-line-clamp` and the `-webkit-box-*` properties in Servo
  builds when `layout.css.display-webkit-box.enabled` is set, which the fork
  sets. It turns a clamping vertical `-webkit-box` into a block container, as
  Gecko does, and maps `-webkit-box-orient`, `-direction`, `-pack`, `-align`,
  `-flex` and `-ordinal-group` onto their flexbox equivalents for any other
  `-webkit-box`, since Servo lays it out as a flex container. Servo's
  `ComputedValues` grows by one pointer for the style struct these
  properties live in.
- [Page color schemes](../patches/stylo/0003-page-color-schemes.patch) keeps the
  schemes a page supports on the `Device`, so `color-scheme: normal` uses them
  and falls back to light. The fork sets them from the page.
- [Script animations](../patches/stylo/0004-script-animations.patch) asks the
  element for its animation declarations after a cascade, so that those of
  `Element.animate()` stay in place next to CSS animations. It also stops a
  property that such an animation sets from starting a CSS transition with
  every new value.

## surfman patches

Servo takes surfman, its GL context and surface library, from crates.io.
`prepare-servo.sh` reads the version and checksum from Servo's `Cargo.lock`,
downloads that crate, checks it against the checksum, keeps it beside the
Servo checkout (for example `../Heion-servo-surfman`) and applies
`patches/surfman/*.patch`. Its `[patch]` works as Stylo's does.

- [DirectComposition on Windows](../patches/surfman/0001-angle-direct-composition.patch):
  with `SURFMAN_ANGLE_DIRECT_COMPOSITION` set, ANGLE presents the window
  through DirectComposition with a premultiplied-alpha swap chain, which is
  one way to show [Windows materials](WINDOWS-MATERIALS.md). ANGLE may
  omit the extension when using surfman’s D3D11 device. Heion keeps the
  redirection bitmap so the regular alpha surface can also show the DWM
  backdrop. A rejected backdrop request leaves the window opaque.

## Web features and calls

Heion includes Servo's default web feature group and enables its experimental
web preferences for layout, storage, workers, and other implemented APIs.
In GStreamer builds, the [data channel change](https://github.com/Goddv/servo/commit/d29354caafc)
selects the native controller and resolves or rejects SDP promises on the
script thread. ICE stays on loopback by default. With the
[capture and calls change](https://github.com/Goddv/servo/commit/4bc90175bdf),
a page can supply STUN or TURN servers for calls across devices. Before
gathering, bind libnice to the default source address selected by the OS for each available IP family. An empty
address list would trigger interface enumeration, so fail if no route is
available. A local relay test uses only loopback. Apply this restriction
even when the page has capture permission. See [RFC 8828, section 5.2](https://www.rfc-editor.org/rfc/rfc8828.html#section-5.2)
and [libnice address selection](https://libnice.freedesktop.org/libnice/NiceAgent.html#nice-agent-add-local-address).

The sender resamples microphone audio for Opus
independently of the site's capture rate. The receiving player waits until
it can accept stream metadata before forwarding decoded frames.
Builds missing the required ICE controls fail the operation.

For current implementation and platform gaps, see [browser parity](PARITY.md).

Heion bundles the Apache-2.0 [Web Animations polyfill v2.3.2](https://github.com/web-animations/web-animations-js/tree/2.3.2).
It supplies playback controls for `Element.animate()` on Servo builds that
lack `Animation.pause()`, `play()`, or `cancel()`. The fork implements them
natively since Heion 0.2.8.2, so with the fork the polyfill does not load.

The fork also draws them. Each element keeps the script animations that
affect it, in the order they were created (`effectstack.rs` in the script
crate). Before layout, `Window::reflow` updates the elements whose animations
or base style changed: it computes the keyframes against the element's style
without script animations, combines them, and stores the result as
declarations. Layout reads those in `animation_rule()`, above CSS animations
and below `!important`. An animation asks for frames only while it plays and,
if it never ends, only while its target is in the page and rendered.

Not there yet: effects on pseudo-elements keep time but are not drawn, and
`getAnimations()`, `iterationComposite` and the `KeyframeEffect` copy
constructor are missing.

GitHub's public homepage gets a floating-label fallback for its sign-up form
when the engine cannot parse the page's `:has()` selector. The original styles
take over when the selector is supported.

## Build from a recorded revision

The [release workflow](../.github/workflows/release.yml) resolves both
Servo commits once and passes the pair to macOS, Linux and Windows.
macOS and Linux each prepare a lockfile and patched tree for their two
architectures. Windows resolves its own lockfile against the same pair.
The draft includes the macOS preparation job’s `servo-revisions.txt` and
`Heion-Cargo.lock`. Compare the platform logs and lockfiles before using
those files to reproduce a build.

Standalone Linux and Windows workflows accept `servo-upstream` and
`servo-fork` together. With either missing they resolve both main branches
again. A standalone macOS run resolves the pair itself. Two runs of the
same Heion commit can therefore build different engines.

To rebuild from a source tarball, copy `Heion-Cargo.lock` to `Cargo.lock`
and use the two commits in `servo-revisions.txt`.

```sh
HEION_SERVO_UPSTREAM='<upstream commit>' HEION_SERVO_FORK='<fork commit>' HEION_LOCKED=1 \
  ./scripts/bundle-macos.sh --dmg --features engine-downloads,media-source
```

For engine development and new builds, use the default latest mode. It
resolves Servo upstream `main` and the Heion fork's `main` before applying
patches. Adapt patches that need changes against the current engine.

## Build the macOS streaming package

Install the [GStreamer 1.28.10 SDK](PACKAGING.md#audio-and-video). The bundler
downloads the matching source and builds the patched MSE and Play libraries.
The [native patch](../patches/gstreamer/1.28.10-media-source.patch) fixes a
deadlock during separate audio and video initialization and corrects the
source-buffer update, abort, removal, and seek behavior needed for adaptive
playback. It also keeps the duration a page sets, takes its locks in one order
when a seek meets an append, and waits for an element that is linked but not
started yet. Samples that arrive while the feed hands over earlier ones reach
the player at once instead of after the feed's one-second wait, and closing a
player ends its once-a-second readiness check instead of waiting for it. The
patch gives compressed video a 128 MiB per-buffer limit and retains the 16 MiB
audio limit.

Closing a player can meet its other threads at any moment, so three more
changes keep the order of their locks. A media source releases its own lock
before it detaches from the player, because a seek takes the two the other way
round. A failed append releases its source buffer's lock before it reports to
the media source, because closing takes those two the other way round.
GstPlay selects tracks from a streaming thread only when nobody changes the
player's state at the time. Otherwise its own thread selects them afterwards.

A track feed holds a reference to its source buffer for as long as it runs, so
a feed that kept waiting for data would keep a closed stream in memory. Once
its source buffer has left the media source, a feed hands over what it has,
ends and drops its media. It isn't cut short, because the macOS decoder can wait
for more input while the player stops.

The source tracks continuous playable ranges separately from the reported
duration. A gap pauses the pipeline and an append can resume it. Reopening
an ended source clears stale EOS state without superseding a newer seek.
Frame processing handles append windows, signed offsets, keyframe boundaries,
overlap and sequence mode. MP4 edit lists adjust the timeline. Unspecified
durations remain infinite until the page or the stream supplies an end.

During a seek, MSE wakes the track feed before joining it. GstPlay can
flush a stream when the pending pause needs data from the new position.
It waits for that data before reporting the seek complete. When supplying
`HEION_GSTREAMER_MSE_LIBRARY` on macOS, keep the matching patched
`libgstplay-1.0.0.dylib` beside it.
Keep `CARGO_TARGET_DIR` pointed to the same Heion target directory across
worktrees and rebuilds.

Use full Xcode for the native AI widget and Image Playground bridges. If the
SDK installs GStreamer plugins separately, set
`HEION_GSTREAMER_EXTRA_PLUGIN_DIR` to the directory containing its compatible
`libgstnice.dylib`.

```sh
export CARGO_TARGET_DIR="/absolute/path/to/existing/heion-target"
./scripts/bundle-macos.sh --dmg --features engine-downloads,media-source
```

This build targets window-based MSE with fragmented MP4 and WebM. It reads
initialization metadata before the first samples and supports compatible
`changeType()` calls. Permanent document unload releases the player and
its queued media. On macOS, stop wakes VideoToolbox before the decoder
deactivates its output pad, even when the source has already detached.
Worker MSE, `ManagedMediaSource` and mid-stream codec
switches remain outside the implementation. On macOS and Windows, the MSE capability
check reports H.264 and VP9 when supported by the runtime. AV1 via MSE remains
disabled while the decoder path is unstable.
