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

<img src="assets/screenshots/heion-macos.png" width="820" alt="Heion on macOS with Liquid Glass: the New Tab page and the sidebar of Spaces, dark on the left half and light on the right">

<sub><b>macOS</b> · Liquid Glass · dark and light</sub>

<table>
<tr>
<td align="center"><img src="assets/screenshots/heion-linux.png" width="400" alt="Heion on Linux: the New Tab page and sidebar, dark on the left half and light on the right"><br><sub><b>Linux</b> · frosted glass</sub></td>
<td align="center"><img src="assets/screenshots/heion-windows.png" width="400" alt="Heion on Windows with Mica and Acrylic: the New Tab page and sidebar, dark on the left half and light on the right"><br><sub><b>Windows</b> · Mica and Acrylic</sub></td>
</tr>
</table>

</div>

Heion (平穏, *heion*) means a steady, untroubled calm. It is a desktop browser
for macOS, Linux and Windows that keeps your tabs in **Spaces**, stays out of
the way while you read, and is built on [Servo][servo], an independent web
engine written in Rust.

> [!NOTE]
> Servo is still growing. Most sites work, but some render oddly or refuse to
> play video, and extensions and sync are not available yet. See
> [what works today](docs/PARITY.md).

## Install

Download the right file from the
[latest release](https://github.com/Goddv/Heion/releases/latest).

| System | Download | Notes |
| --- | --- | --- |
| **macOS 15 or later** | `Heion-…-arm64.dmg` (Apple Silicon) or `Heion-…-x86_64.dmg` (Intel) | Drag Heion into Applications. Updates arrive through **Settings → About**. |
| **Ubuntu, Debian** | `heion_…_amd64.deb` or `heion_…_arm64.deb` | Updates install from inside Heion. |
| **Fedora** | `heion-….x86_64.rpm` or `heion-….aarch64.rpm` | Updates install from inside Heion. |
| **Any Linux** | `Heion-….AppImage` (Ubuntu 22.04 or newer), `.flatpak`, `.snap` or a tarball | An AppImage updates itself; the others tell you when a new version is out. |
| **Arch Linux** | Not on the AUR yet | `./scripts/package-linux.sh --pkgbuild` makes PKGBUILDs for `heion-bin` and `heion` to build with `makepkg`. |
| **Windows 10 (1809) or later** | `Heion-…-windows-x64-install.exe` (recommended), or the classic `-setup.exe` | The install.exe trusts Heion's certificate once, then installs the MSIX, which updates itself. The builds are not code-signed by a public authority yet, so Windows warns on first run. |

Copies installed before 0.2.0 cannot update themselves: download a current
release once. More in [Installation and updates](docs/UPDATES.md).

## What it does

**Spaces for everything.** Give each project its own Space, with its own tabs,
folders and colour. Pin the pages you keep coming back to, drag tabs between
Spaces, or swipe the sidebar to switch. Heion reopens everything as you left it.

**A quiet way to browse.**

- **Command bar** (⌘L): search, go to an address, or type `>` for actions.
- **Split View** (⌘\\): two pages side by side, or one above the other.
- **Quiet Mode** (⇧⌘R): just the article, without the clutter. On a Mac with
  Apple Intelligence, a short summary sits on top.
- **Private Spaces** (⇧⌘N): a Space that forgets its history, cookies and tabs
  when you close it.
- **Tab previews**: rest the pointer on a tab to see it.
- **Full Page mode**: hide the sidebar and reveal it from the window's edge.

**A New Tab page that is yours.** Pick a search engine, a wallpaper (animated,
your own picture, or one made with Image Playground), and arrange widgets: a
clock, recent pages, pinned tabs, a checklist, a world clock or rotating
photos. On a Mac with Apple Intelligence you can describe a new widget in your
own words.

**Passwords and privacy.** Heion offers to save the password when you sign in,
keeps it in your system's keychain, and fills it when you ask (⌘⇧L). Site
permissions are remembered per site and easy to take back, and you can clear
one site's data without touching the others.

**It looks at home.** Frosted glass, Liquid Glass on macOS 26, Mica and
Acrylic on Windows, and your desktop's own buttons and dialogs on Linux. Pick
the window theme and accent in **Settings → Appearance**; the
[theming guide](docs/THEMING.md) explains the materials.

Heion is available in English, French, Japanese, Russian and Ukrainian.
[Help translate it](docs/TRANSLATING.md).

## See it in action

Each clip is the same steps recorded twice, dark mode on the left half and
light mode on the right.

<details open>
<summary><b>macOS</b> · Liquid Glass</summary>

**Command bar** (⌘L): search, or type `>` for actions.

<img src="assets/screenshots/heion-macos-command.gif" width="820" alt="Heion on macOS: the command bar opening, a search being typed, then the actions list filtered to Open Settings">

**Spaces** (⌘⌥↓) and the **sidebar** (⌘S): switch Space, then hide and show the sidebar.

<img src="assets/screenshots/heion-macos-spaces.gif" width="820" alt="Heion on macOS: switching to the next Space and back, then hiding and showing the sidebar">

**Split View** (⌘\\): two pages side by side.

<img src="assets/screenshots/heion-macos-split.gif" width="820" alt="Heion on macOS: a Wikipedia article and the Rust website opening side by side, then back to one page">

**Quiet Mode** (⇧⌘R): just the article.

<img src="assets/screenshots/heion-macos-quiet.gif" width="820" alt="Heion on macOS: a Wikipedia article turning into a clean reading view and back">

</details>

<details>
<summary><b>Linux</b> · frosted glass</summary>

**Command bar** (Ctrl+L): search, or type `>` for actions.

<img src="assets/screenshots/heion-linux-command.gif" width="820" alt="Heion on Linux: the command bar opening, a search being typed, then the actions list filtered to Open Settings">

**Spaces** (Ctrl+Alt+↓) and the **sidebar** (Ctrl+S): switch Space, then hide and show the sidebar.

<img src="assets/screenshots/heion-linux-spaces.gif" width="820" alt="Heion on Linux: switching to the next Space and back, then hiding and showing the sidebar">

**Split View** (Ctrl+\\): two pages side by side.

<img src="assets/screenshots/heion-linux-split.gif" width="820" alt="Heion on Linux: a Wikipedia article and the Rust website opening side by side, then back to one page">

**Quiet Mode** (F9): just the article.

<img src="assets/screenshots/heion-linux-quiet.gif" width="820" alt="Heion on Linux: a Wikipedia article turning into a clean reading view and back">

</details>

<details>
<summary><b>Windows</b> · Mica and Acrylic</summary>

**Command bar** (Ctrl+L): search, or type `>` for actions.

<img src="assets/screenshots/heion-windows-command.gif" width="820" alt="Heion on Windows: the command bar opening, a search being typed, then the actions list filtered to Open Settings">

**Spaces** (Ctrl+Alt+↓) and the **sidebar** (Ctrl+S): switch Space, then hide and show the sidebar.

<img src="assets/screenshots/heion-windows-spaces.gif" width="820" alt="Heion on Windows: switching to the next Space and back, then hiding and showing the sidebar">

**Split View** (Ctrl+\\): two pages side by side.

<img src="assets/screenshots/heion-windows-split.gif" width="820" alt="Heion on Windows: a Wikipedia article and the Rust website opening side by side, then back to one page">

**Quiet Mode** (F9): just the article.

<img src="assets/screenshots/heion-windows-quiet.gif" width="820" alt="Heion on Windows: a Wikipedia article turning into a clean reading view and back">

</details>
## Build from source

Heion compiles the Servo engine from source, so the first build takes about an
hour and needs plenty of disk space. After that, changes to Heion itself
rebuild in seconds.

1. Install Rust with [rustup](https://rustup.rs). The toolchain is pinned in
   [`rust-toolchain.toml`](rust-toolchain.toml) and installs itself.
2. Prepare the Servo checkout beside this one, as described in
   [Living with the Servo engine](docs/SERVO.md).
3. Build and run:

   ```bash
   git clone https://github.com/Goddv/Heion
   cd Heion
   cargo build --profile dev-fast --features engine-downloads
   ./target/dev-fast/heion
   ```

On Ubuntu or Fedora, [`scripts/build-linux.sh`](scripts/build-linux.sh)
installs the dependencies, prepares Servo and builds in one go; see
[Heion on Linux](docs/LINUX_NATIVE.md). To make installable packages for any
platform, see [Packaging and distribution](docs/PACKAGING.md).

## Documentation

| For | Read |
| --- | --- |
| Everyone | [What's new](RELEASE_NOTES.md) · [Installation and updates](docs/UPDATES.md) · [What works today](docs/PARITY.md) · [Roadmap](docs/TODO.md) |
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
