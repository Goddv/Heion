<div align="center">

<img src="assets/icon/heion-1024.png" width="128" alt="Heion icon">

# Heion

**A browser built on [Servo][servo], with a Space for each project.**

[![Latest release](https://img.shields.io/github/v/release/Goddv/Heion?label=release)](https://github.com/Goddv/Heion/releases/latest)
[![Check](https://github.com/Goddv/Heion/actions/workflows/check.yml/badge.svg)](https://github.com/Goddv/Heion/actions/workflows/check.yml)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue)](LICENSE)
[![Engine: Servo](https://img.shields.io/badge/engine-Servo-informational)](https://servo.org)

[Website](https://goddv.github.io/Heion/) ·
[Download](https://github.com/Goddv/Heion/releases/latest) ·
[Release notes](RELEASE_NOTES.md) ·
[Roadmap](docs/TODO.md) ·
[Discussions](https://github.com/Goddv/Heion/discussions)

<a href="https://goddv.github.io/Heion/#tour">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/preview/Heion-0.3.2-extensions-night.webp">
    <img src="docs/preview/Heion-0.3.2-extensions-day.webp" width="960" alt="The Extensions preview in Heion 0.3.2 shows a sample article with a fjord photo and a Hide comments button.">
  </picture>
</a>

**Heion 0.3.2 · Fjord** &nbsp; [Try the demos](https://goddv.github.io/Heion/#tour) · [Compare with 0.2.9.3](https://goddv.github.io/Heion/#compare) ·
[Try Settings](https://goddv.github.io/Heion/#motion) ·
[Watch Spaces on three desktops](https://goddv.github.io/Heion/#desktops)

[Extensions](#try-an-extension) ·
[Spaces & tab search](#find-a-tab-without-leaving-the-keyboard) ·
[Backdrops & window style](#make-the-window-yours) ·
[Settings by task](#find-a-setting-by-task) ·
[Updating Heion](docs/UPDATES.md)

</div>

Heion (平穏, *heion*) means a steady, untroubled calm. It runs on macOS,
Linux and Windows using [Servo][servo], an independent web engine written
in Rust. Switch projects from the sidebar, find a tab from the address bar
or adjust the volume of just one tab.

## What’s new in Heion 0.3.2

**Fjord** is the codename for Heion 0.3. Open `heion://updates` in 0.3.2
to try two examples offline. They leave your tabs and settings alone.

- **Extensions on the page** — Choose **Hide comments** to give the photo
  more room. Choose **Show comments** to bring the conversation back.
- **Streaming video** — Choose **Seek to 0:35**, then **Load next part**.
  The example shows how playback waits for missing video. If you seek
  several times, playback resumes at your last selection.

Heion also frees buffered video when you leave a page. Calls use ropus
for Opus audio. [Read the release notes](RELEASE_NOTES.md).

### Try an extension

Open **Extensions** next to the address bar. Browse the Chrome Web Store
or Firefox Add-ons, open a listing and choose **Install in Heion**.
Extensions start disabled. Review the sites and permissions before
enabling one. Reload an open page to apply changes.

For a quick test, open **Settings → Websites → Extensions**. Install
**Simple Click Counter** from Chrome or **Click Counter** from Firefox.
Enable it, [pin it to the toolbar](docs/EXTENSIONS.md#use-the-toolbar)
and press **+** in the popup. Reopen the popup to see your saved count.

Heion supports a [subset of Manifest V2 and V3](docs/EXTENSIONS.md).
Some extensions run on matching sites. Others can change the current
page [only when you invoke them](docs/EXTENSIONS.md#running-scripts-on-demand).
Check whether an extension can read tab titles and addresses. Extensions
stay off in private Spaces. Their saved data stays on this device.

> [!NOTE]
> Some sites display incorrectly or cannot play video. Camera and microphone
> calls are experimental. Browser sync and automatic extension updates remain
> unavailable. See [browser support and limitations](docs/PARITY.md).

<div align="center">

<img src="assets/screenshots/heion-macos.webp" width="820" alt="Heion on macOS with the same fjord at night on the left and at sunrise on the right.">

<sub><b>macOS</b> · Liquid Glass · dark and light</sub>

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/heion-linux.webp" width="400" alt="Heion on Linux with the dark theme on the left and the light theme on the right."><br><sub><b>Linux</b></sub></td>
    <td align="center"><img src="assets/screenshots/heion-windows.webp" width="400" alt="Heion on Windows 11 with the dark theme on the left and the light theme on the right."><br><sub><b>Windows 11</b> · Acrylic</sub></td>
  </tr>
</table>

</div>

## Install

Choose a file from the [latest published release](https://github.com/Goddv/Heion/releases/latest).
The version there may be earlier than this checkout.

| System | Download | Notes |
| --- | --- | --- |
| **macOS 15 or later** | `Heion-…-arm64.dmg` (Apple Silicon) or `Heion-…-x86_64.dmg` (Intel) | Drag Heion into Applications. Check **Settings → About & Updates** in 0.3, or open `heion://updates`. |
| **Ubuntu, Debian** | `heion_…_amd64.deb` or `heion_…_arm64.deb` | Updates install from inside Heion. |
| **Fedora** | `heion-….x86_64.rpm` or `heion-….aarch64.rpm` | Updates install from inside Heion. |
| **Other Linux installations** | `Heion-….AppImage` (Ubuntu 22.04 or newer), `.flatpak`, `.snap` or a tarball | An AppImage replaces itself. The Flatpak, snap and tarball from GitHub link to the new download. |
| **Arch Linux** | Not on the AUR yet | `./scripts/package-linux.sh --pkgbuild` makes PKGBUILDs for `heion-bin` and `heion` to build with `makepkg`. |
| **Windows 10 (1809) or later, x64** | `Heion-…-windows-x64-install.exe` (recommended), or the classic `-setup.exe` | The first option installs Heion’s certificate and the MSIX package. Windows may warn on first run because Heion uses a self-signed certificate. |

On Macs running a version earlier than 0.2.0, download a current release once.
See [Installation and updates](docs/UPDATES.md).

## Explore Heion 0.3

Try the original Fjord controls on the website. [Compare day and night](https://goddv.github.io/Heion/#whats-new),
[try Basic and Neutral](https://goddv.github.io/Heion/#appearance) or
[mix Rain and Chimes](https://goddv.github.io/Heion/#tab-volume).

### Find a tab without leaving the keyboard

Press **⌘L** on Mac or **Ctrl+L** on Linux and Windows. Enter an address,
search the web or type `>` for browser actions. **⇧⌘A** or **Ctrl+Shift+A**
opens tab search directly. Search by title, address or Space, then press
Return to switch to a result. Below, a search in **Travel** finds a page that
is open in **Studio**.

<picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/site/fjord-command.webp">
<img src="assets/screenshots/heion-macos-spaces.webp" width="820" alt="A short clip of Heion on macOS, dark on the left half and light on the right. The Space menu switches from Studio to Travel, the command bar lists the open tabs, typing fjord finds the Wikipedia page and Return opens it in its own Space.">
</picture>

<details>
<summary>See the same steps on Linux and Windows 11</summary>

<br>

<img src="assets/screenshots/heion-linux-spaces.webp" width="820" alt="The same steps in Heion on Linux, dark on the left half and light on the right.">

<br><br>

<img src="assets/screenshots/heion-windows-spaces.webp" width="820" alt="The same steps in Heion on Windows 11, dark on the left half and light on the right.">

</details>

- Give each project a **Space** with its own tabs, folders and colour. Select
  the Space name to switch projects. Use a separate **profile** when you
  want a different set of settings, logins and site data.
- In **Split View**, open two pages side by side or stack them. Use
  <kbd>⌘</kbd> + <kbd>\</kbd> or <kbd>Ctrl</kbd> + <kbd>\</kbd> to toggle the split.
- Click a playing tab’s speaker for its **volume** slider. Click again to
  mute. Heion remembers the level with the tab.
- Press **⇧⌘R** on Mac or **F9** elsewhere for **Quiet Mode**. Supported Macs
  can summarise articles on the device.
- Open a **Private Space** with **⇧⌘N** or **Ctrl+Shift+N**. Private Spaces share
  a temporary session until the last one closes. Downloaded files remain
  on disk.

### Make the window yours

In **Settings → Home & New Tab**, choose a backdrop, add widgets or switch
to your homepage. The Fjord landscape changes from day to night with your
theme. Your accent colours the aurora and its reflection in the water.
In light mode, Horizon shows sunrise over Earth and Wave traces moving
ridges in your accent colour. On software renderers these three scenes
use still pictures. Try Aurora, Tidelight or Afterglow for gentle motion.

For a quieter New Tab, select **Static → Match window**. In **Appearance
→ Base**, choose **Basic** for a plain window or **Neutral** for a hint
of accent colour. On supported Macs and Windows 11 PCs, you can also
pick the [window material](docs/SETTINGS.md#match-new-tab-to-the-window).
Linux uses an opaque window with the same two bases.

On Mac, use an Apple aerial already on your computer or download just the
movie you choose. The footage keeps its original colours.

### Find a setting by task

Press **⌘,** or **Ctrl+,** to open Settings. Try searching for `idle tabs`,
`download folder` or `camera`. In a small window a labelled menu takes the
place of the category list.

<img src="docs/site/fjord-settings.webp" width="820" alt="Heion Settings with a profile, Find in Settings and task categories">

**Passwords** holds your saved logins. **Websites** groups site permissions,
ad blocking, extensions and links opened by sites. **Privacy & Data** lets
you clear browsing history or review the data kept by a single site.
[Explore all nine Settings categories](docs/SETTINGS.md).

Heion includes Brazilian Portuguese, English, French, Japanese, Russian and
Ukrainian. [Help translate it](docs/TRANSLATING.md).

## Build from source

Install Rust with [rustup](https://rustup.rs). The repository pins the toolchain
in [rust-toolchain.toml](rust-toolchain.toml). The first build also compiles
[Servo and the local patches](docs/SERVO.md) and needs plenty of disk space.

For a development build with downloads, run these commands in Bash.

```bash
git clone https://github.com/Goddv/Heion
cd Heion
source scripts/lib/common.sh
HEION_SERVO_CHECKOUT="$(scripts/prepare-servo.sh)"
heion_cargo build --profile dev-fast --features engine-downloads
if [[ ${OS:-} == Windows_NT ]]; then
    triple="$(rustc --print host-tuple)"
    RUSTFLAGS="-C target-feature=+crt-static" heion_cargo build --locked --profile dev-fast \
        -p heion-extension-host --bin heion-extension-host --target "$triple"
    cp "$(heion_target_dir)/$triple/dev-fast/heion-extension-host.exe" "$(heion_target_dir)/dev-fast/"
fi
"$(heion_binary_path dev-fast)"
```

On Windows, use Git Bash and keep `heion-extension-host.exe` beside
`heion.exe` so [extensions](docs/EXTENSIONS.md) can run scripts.

This example omits media playback. See [Packaging](docs/PACKAGING.md) for a
macOS bundle with GStreamer and streaming support. On Ubuntu and Fedora,
[scripts/build-linux.sh](scripts/build-linux.sh) installs dependencies,
prepares Servo and builds Heion. See [Heion on Linux](docs/LINUX_NATIVE.md).

## Documentation

| For | Read |
| --- | --- |
| Everyone | [Settings guide](docs/SETTINGS.md) · [Extensions](docs/EXTENSIONS.md) · [What's new](RELEASE_NOTES.md) · [Installation and updates](docs/UPDATES.md) · [What works today](docs/PARITY.md) · [Roadmap](docs/TODO.md) |
| Contributors | [Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Tab memory measurements](docs/PERFORMANCE.md) · [Testing checklist](docs/TESTING.md) · [Translating](docs/TRANSLATING.md) · [Theming](docs/THEMING.md) |
| Engine and platforms | [Servo and the fork](docs/SERVO.md) · [Linux](docs/LINUX_NATIVE.md) · [Windows materials](docs/WINDOWS-MATERIALS.md) |
| Maintainers | [Packaging](docs/PACKAGING.md) · [Releasing](docs/RELEASING.md) · [Linux stores](docs/STORES.md) · [Full changelog](CHANGELOG.md) |

## Get involved

- **Found a bug?** [Open an issue](https://github.com/Goddv/Heion/issues/new/choose).
  The issue form helps you narrow down rendering problems.
- **Have a question or an idea?** Start a
  [discussion](https://github.com/Goddv/Heion/discussions).
- **Want to help?** Read [CONTRIBUTING.md](CONTRIBUTING.md). Heion is looking
  for a [Linux maintainer](https://github.com/Goddv/Heion/discussions/16), a
  [Windows maintainer](https://github.com/Goddv/Heion/discussions/17),
  [translators](https://github.com/Goddv/Heion/discussions/18), and help with
  [testing, design, docs and packaging](https://github.com/Goddv/Heion/discussions/19).
- **Found a security problem?** Please report it privately, as described in
  [SECURITY.md](SECURITY.md).

Everyone taking part is asked to follow the [code of conduct](CODE_OF_CONDUCT.md).

## Credits

- [Servo][servo], the engine, and the people who build it.
- [Phosphor Icons][phosphor] for the interface icons.
- [Zen Browser][zen] and Arc for the ideas behind the sidebar and Spaces.
- Everything else Heion is built from is listed in
  [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## License

Heion is free software under the [Mozilla Public License 2.0](LICENSE), the
same licence as Servo. Bundled third-party components keep their own licences.

[servo]: https://servo.org
[zen]: https://zen-browser.app
[phosphor]: https://phosphoricons.com
