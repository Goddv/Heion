# Living with the Servo engine

The macOS build refreshes [Goddv/servo main](https://github.com/Goddv/servo/tree/main)
and [Servo upstream main](https://github.com/servo/servo/tree/main) before
applying the patches below. It uses upstream directly when the fork is behind
and merges in fork commits when the branches have diverged. The build can
[preserve both public exports](../patches/servo/merge-resolutions/servo-public-exports.patch)
when the tooltip and download exports overlap. Other conflicts stop the build.
The build keeps its managed checkout beside the main
Heion checkout, for example at `../Heion-servo`. Cargo's output stays in
`CARGO_TARGET_DIR`.

## Patches carried by Heion

- [File downloads](../patches/servo/0001-embedder-file-downloads.patch) offers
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
- [Text-only web notifications](../patches/servo/0002-script-show-notification-without-resources.patch)
  delivers notifications that have no images, icons, or badges to fetch.
- [Media Source Extensions](../patches/servo/0003-media-source-extensions.patch)
  connects Servo's media elements to the GStreamer MSE backend. Heion enables
  it with the optional `media-source` feature.
- [Inline SVG color](../patches/servo/0004-preserve-inline-svg-color.patch)
  preserves the root SVG's color and simple fill and stroke values during
  rasterization. Icons that inherit these properties from the page keep their
  colors when the page changes themes.
- [Media device exposure](../patches/servo/0005-configure-media-device-exposure.patch)
  controls camera and microphone enumeration and capture separately from
  WebRTC peer connections.
- [WebRTC data channels](../patches/servo/0006-recover-webrtc-data-channel-errors.patch)
  loads the SCTP and SRTP plugins and turns backend data channel creation
  failures into JavaScript errors.
- [Legacy document collection](../patches/servo/0007-support-document-all.patch)
  implements `document.all` as a live, callable collection with the JavaScript
  behavior specified for legacy compatibility.
- [DOM collection property names](../patches/servo/0008-preserve-dom-collection-property-names.patch)
  preserves Unicode names when enumerating named properties on DOM collections.
- [CSS text overflow](../patches/servo/0009-render-text-overflow-ellipsis.patch)
  draws single-value `text-overflow: ellipsis` in horizontal text with hidden
  or clipped overflow. It retains the original text and geometry for selection
  and DOM queries. Vertical text, scrollable overflow, and other marker values
  still need layout support.
- [Inline SVG updates](../patches/servo/0010-refresh-inline-svg-after-dom-mutations.patch)
  redraws rasterized SVGs when their descendants change. This covers controls
  that update a path or retarget a `use` element as their state changes.
- [Non-wrapping text beside floats](../patches/servo/0011-align-nowrap-text-beside-floats.patch)
  keeps text on the same line as a leading float when wrapping is disabled,
  including when the float is wider than the available space.
- [Inline SVG strokes](../patches/servo/0012-preserve-inline-svg-stroke-styles.patch)
  preserves CSS stroke paint, width, and dashes when inline SVG is rasterized.
  A CSS state change can update these properties on an existing path.
- [Mouse click events](../patches/servo/0013-dispatch-mouse-clicks-as-pointer-events.patch)
  exposes `click` and `auxclick` from mouse input as `PointerEvent` instances.
- [Inline SVG paint variables](../patches/servo/0014-resolve-inline-svg-paint-variables.patch)
  resolves CSS variables in SVG fill and stroke attributes before rasterizing
  inline SVG.
- [Container queries](../patches/servo/0015-container-queries.patch) report
  each query container's content-box size from the previous layout to the
  style system. When a container's size changes in an axis it contains, layout
  restyles the container's subtree and lays out again, at most three extra
  times per reflow. The patch also exposes `@container` rules to scripts as
  `CSSContainerRule`. It needs the Stylo patch below.
- The [larger HTTP/2 header limit](https://github.com/servo/servo/pull/49981)
  comes from upstream.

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

Heion includes Servo's default web feature group and enables its experimental
web preferences for layout, storage, workers, and other implemented APIs.
WebRTC peer connections are available in GStreamer builds. For current
implementation and platform gaps, see [browser parity](PARITY.md).

Heion bundles the Apache-2.0 [Web Animations polyfill v2.3.2](https://github.com/web-animations/web-animations-js/tree/2.3.2).
It supplies playback controls for `Element.animate()` on Servo builds that
lack `Animation.pause()`, `play()`, or `cancel()`. Heion uses the native
implementation once those methods are available.

GitHub's public homepage gets a floating-label fallback for its sign-up form
when the engine cannot parse the page's `:has()` selector. The original styles
take over when the selector is supported.

## Build from a recorded revision

GitHub resolves the two Servo revisions once per run. Both architectures build
the same patched tree and use the same resolved Cargo lockfile. Each release
includes `servo-revisions.txt` and `Heion-Cargo.lock`. To rebuild the release
from its source tarball, copy that lockfile to `Cargo.lock` and use the two
commit IDs from `servo-revisions.txt`.

```sh
HEION_SERVO_UPSTREAM='<upstream commit>' HEION_SERVO_FORK='<fork commit>' HEION_LOCKED=1 \
  ./scripts/bundle-macos.sh --dmg --features engine-downloads,media-source
```

For engine development and new builds, use the default latest mode. It
resolves Servo upstream `main` and the Heion fork's `main` before applying
patches. Adapt patches that need changes against the current engine.

## Build the macOS streaming package

Install the [GStreamer 1.28.9 SDK](PACKAGING.md#audio-and-video). The bundler
downloads the matching source and builds the patched MSE library.
The [native patch](../patches/gstreamer/1.28.9-media-source.patch) fixes a
deadlock during separate audio and video initialization and corrects the
source-buffer update, abort, removal, and seek behavior needed for adaptive
playback. It gives compressed video a 128 MiB per-buffer limit and retains
the 16 MiB audio limit.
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

This build targets window-based MSE with fragmented MP4 and WebM. Worker MSE,
`ManagedMediaSource`, and switching the MIME type of an existing source buffer
remain outside the implementation. On macOS, the MSE capability check
reports H.264 and VP9 when supported by the runtime. AV1 via MSE remains
disabled while the decoder path is unstable.
