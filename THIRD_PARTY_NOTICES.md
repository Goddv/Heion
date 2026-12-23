# Third-party software

Heion itself is licensed under the [Mozilla Public License 2.0](LICENSE). It
is built from, and its packages include, work by many other people. This file
lists the larger pieces and their licences. Each one remains under its own
licence; nothing here changes those terms.

## Compiled into Heion

| Component | What it is for | Licence |
| --- | --- | --- |
| [Servo](https://servo.org), through [Heion's fork](https://github.com/Goddv/servo) | The web engine | MPL-2.0 |
| [Stylo](https://github.com/servo/stylo) | CSS styling, shared with Firefox | MPL-2.0 |
| [SpiderMonkey](https://spidermonkey.dev) (through `mozjs`) | JavaScript | MPL-2.0 |
| [egui](https://github.com/emilk/egui) | The browser's own interface | MIT or Apache-2.0 |
| [winit](https://github.com/rust-windowing/winit) | Windows and input | Apache-2.0 |
| [rustls](https://github.com/rustls/rustls) and [aws-lc-rs](https://github.com/aws/aws-lc-rs) | TLS | Apache-2.0, ISC and MIT |
| Other Rust crates | See `Cargo.lock` | Each crate's own; all permissive (see below) |

Every Rust dependency's licence is checked on each pull request by
[`cargo deny`](https://github.com/EmbarkStudios/cargo-deny) against the allow
list in [`deny.toml`](deny.toml): Apache-2.0, BSD, BSL-1.0, CC0, CDLA-Permissive,
ISC, MIT, MPL-2.0, OFL-1.1, the Ubuntu Font Licence, Unicode-3.0, the Unlicense
and Zlib. To list the licence of every crate in a build:

```bash
cargo tree --format '{p} {l}' --prefix none | sort -u
```

## Shipped beside Heion in its packages

| Component | Where | Licence |
| --- | --- | --- |
| [GStreamer](https://gstreamer.freedesktop.org) and its plugins | Audio and video, on every platform | LGPL-2.1-or-later |
| [FFmpeg](https://ffmpeg.org), through gst-libav | Video decoding on macOS and Windows; on Linux it comes from your distribution | LGPL-2.1-or-later |
| [dav1d](https://code.videolan.org/videolan/dav1d) | AV1 decoding on Windows | BSD-2-Clause |
| [Sparkle](https://sparkle-project.org) | Updates on macOS | MIT |
| [Noto Sans JP](https://fonts.google.com/noto/specimen/Noto+Sans+JP) | Japanese text in the interface | SIL Open Font License 1.1 |
| [Phosphor Icons](https://phosphoricons.com) | Interface icons | MIT |
| [Web Animations polyfill](https://github.com/web-animations/web-animations-js) 2.3.2 | Fills gaps in the engine's Web Animations support | Apache-2.0 |

GStreamer and FFmpeg are dynamically linked libraries, kept as separate files
inside the app, so they can be replaced with other builds of the same version.
Their source code is available from the projects linked above; Heion builds
GStreamer from the release tarballs named, with checksums, in
`scripts/build-gstreamer-linux.sh`, takes the official builds on macOS and
Windows, and applies one patch, [`patches/gstreamer/`](patches/gstreamer/), for
Media Source Extensions.

The licence texts are in [`assets/licenses/`](assets/licenses/). Every
package carries them, with Heion's own licence and this file: in the app's
`Contents/Resources` folder on macOS (with Sparkle's licence beside them),
in `/usr/share/licenses/heion/` on Linux, and beside `Heion.exe` on Windows.
`LGPL-2.1.txt` is the licence of GStreamer and FFmpeg.

## Search engine icons

The icons in [`assets/engines/`](assets/engines/) belong to DuckDuckGo, Google,
Microsoft (Bing) and Startpage, and are their trademarks. Heion shows them only
to say which engine a search goes to. None of these companies is affiliated
with Heion or endorses it. DuckDuckGo's, Google's and Startpage's come from
their own sites and Bing's from
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Bing_Fluent_Logo.svg).
They were resized, and the white square behind Startpage's was removed.

## Ideas and methods

- The icon morphing in `heion-core/src/morph.rs` follows the method published
  by morphicons; no code is copied. See
  [`assets/licenses/MORPHICONS-LICENSE`](assets/licenses/MORPHICONS-LICENSE).
- The sidebar and tab workflow take inspiration from
  [Zen Browser](https://zen-browser.app) and Arc.

If you think something is missing or wrongly credited here, please
[open an issue](https://github.com/Goddv/Heion/issues).
