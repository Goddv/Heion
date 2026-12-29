<div align="center">

<img src="assets/icon/heion-1024.png" width="128" alt="Heion icon">

# Heion

**A calm, workspace-oriented browser built on the [Servo][servo] engine.**

[![Latest release](https://img.shields.io/github/v/release/Goddv/Heion?label=release)](https://github.com/Goddv/Heion/releases/latest)
[![Check](https://github.com/Goddv/Heion/actions/workflows/check.yml/badge.svg)](https://github.com/Goddv/Heion/actions/workflows/check.yml)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue)](LICENSE)
[![Engine: Servo](https://img.shields.io/badge/engine-Servo-informational)](https://servo.org)

[Website](https://goddv.github.io/Heion/) ·
[Download](https://github.com/Goddv/Heion/releases/latest) ·
[What's new](RELEASE_NOTES.md) ·
[Roadmap](docs/TODO.md) ·
[Discussions](https://github.com/Goddv/Heion/discussions)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/site/fjord-night.webp">
  <img src="docs/site/fjord-day.webp" width="900" alt="Heion with the Spaces sidebar and the Fjord landscape on New Tab">
</picture>

<sub>Heion 0.3 on macOS with the Fjord backdrop</sub>

</div>

Heion (平穏, *heion*) means a steady, untroubled calm. It is a desktop browser
for macOS, Linux and Windows that keeps your tabs in **Spaces**, stays out of
the way while you read, and is built on [Servo][servo], an independent web
engine written in Rust.

**Heion 0.3 is codenamed Fjord.** Select a Space in the sidebar, find a
tab from the address bar or change the volume of a single tab. The
[Settings guide](docs/SETTINGS.md) shows where familiar controls have
moved. The [latest published release](https://github.com/Goddv/Heion/releases/latest)
may be earlier than this checkout.

> [!NOTE]
> Some sites display incorrectly or cannot play video. Extensions and sync
> are unavailable. See [browser support and limitations](docs/PARITY.md).

## Install

Download the right file from the
[latest release](https://github.com/Goddv/Heion/releases/latest).

| System | Download | Notes |
| --- | --- | --- |
| **macOS 15 or later** | `Heion-…-arm64.dmg` (Apple Silicon) or `Heion-…-x86_64.dmg` (Intel) | Drag Heion into Applications. Check **Settings → About & Updates** in 0.3, or open `heion://updates`. |
| **Ubuntu, Debian** | `heion_…_amd64.deb` or `heion_…_arm64.deb` | Updates install from inside Heion. |
| **Fedora** | `heion-….x86_64.rpm` or `heion-….aarch64.rpm` | Updates install from inside Heion. |
| **Any Linux** | `Heion-….AppImage` (Ubuntu 22.04 or newer), `.flatpak`, `.snap` or a tarball | An AppImage replaces itself. Other GitHub packages link to the new download. |
| **Arch Linux** | Not on the AUR yet | `./scripts/package-linux.sh --pkgbuild` makes PKGBUILDs for `heion-bin` and `heion` to build with `makepkg`. |
| **Windows 10 (1809) or later** | `Heion-…-windows-x64-install.exe` (recommended), or the classic `-setup.exe` | The install.exe trusts Heion's certificate once, then installs the MSIX, which updates itself. The builds are not code-signed by a public authority yet, so Windows warns on first run. |

For copies installed before 0.2.0, download a current release once.
See [Installation and updates](docs/UPDATES.md).

## Explore Heion 0.3

### Find a tab without leaving the keyboard

Press **⌘L** on Mac or **Ctrl+L** on Linux and Windows. Enter an address,
search the web or type `>` for browser actions. **⇧⌘A** or **Ctrl+Shift+A**
opens tab search directly. Search by title, address or Space, then press
Return to switch to a result.

<img src="docs/site/fjord-command.webp" width="820" alt="Heion’s command bar with Search, Open tabs and Actions">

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
ridges in your accent colour.

For a quieter New Tab, select **Static → Match window**. In **Appearance
→ Base**, choose **Basic** for a plain window or **Neutral** for a hint
of accent colour. On supported systems, choose the window material here too.

On Mac, use an Apple aerial already on your computer or download just the
movie you choose. The footage keeps its original colours.

### Find a setting by task

Press **⌘,** or **Ctrl+,** to open Settings. Try searching for `idle tabs`,
`download folder` or `camera`. In a small window a labelled menu takes the
place of the category list.

<img src="docs/site/fjord-settings.webp" width="820" alt="Heion Settings with a profile, Find in Settings and task categories">

**Passwords** holds your saved logins. **Websites** lists permissions and
links opened by sites. **Privacy & Data** lets you clear browsing history or
review the data kept by a single site.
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
./target/dev-fast/heion
```

This example omits media playback. See [Packaging](docs/PACKAGING.md) for a
macOS bundle with GStreamer and streaming support. On Ubuntu and Fedora,
[scripts/build-linux.sh](scripts/build-linux.sh) installs dependencies,
prepares Servo and builds Heion. See [Heion on Linux](docs/LINUX_NATIVE.md).

## Documentation

| For | Read |
| --- | --- |
| Everyone | [Settings guide](docs/SETTINGS.md) · [What's new](RELEASE_NOTES.md) · [Installation and updates](docs/UPDATES.md) · [What works today](docs/PARITY.md) · [Roadmap](docs/TODO.md) |
| Contributors | [Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing checklist](docs/TESTING.md) · [Translating](docs/TRANSLATING.md) · [Theming](docs/THEMING.md) |
| Engine and platforms | [Servo and the fork](docs/SERVO.md) · [Linux](docs/LINUX_NATIVE.md) · [Windows materials](docs/WINDOWS-MATERIALS.md) |
| Maintainers | [Packaging](docs/PACKAGING.md) · [Releasing](docs/RELEASING.md) · [Linux stores](docs/STORES.md) · [Full changelog](CHANGELOG.md) |

## Get involved

- **Found a bug?** [Open an issue](https://github.com/Goddv/Heion/issues/new/choose).
  If a page draws wrongly, it may be the engine; the issue form helps you tell.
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
