# The native Linux frontend

On Linux, Heion draws its window with GTK 4 and libadwaita. The engine is the
same one every Heion build uses: Heion's Servo fork, with its patches, pinned
by `.cargo/config.toml`. macOS and Linux build from one tree, and Cargo
features choose the frontend:

| Build | Features | Window |
| --- | --- | --- |
| macOS, Windows | default (`chrome`) | egui chrome on winit, Servo in-process |
| Linux | `--no-default-features --features linux-gtk` | GTK 4 + libadwaita, Servo in a child process |
| Linux, for comparison | `--features linux-gtk` | GTK by default; `--frontend=egui` or `HEION_FRONTEND=egui` runs the egui chrome |

`scripts/package-linux.sh` builds the GTK frontend by default. Pass
`--frontend egui` to package the egui chrome instead.

## How it is put together

- **Engine.** [servo-gtk](https://github.com/nacho/servo-gtk) is vendored at
  `third_party/servo-gtk` (see its `VENDORED.md`). It asks for the published
  `servo` crate, and the crates-io patch in `.cargo/config.toml` replaces that
  with Heion's fork, so the GTK build gets the same engine and patches as
  macOS. servo-gtk runs Servo in a child process: the same `heion` executable
  started with `--servo-gtk-runner`. The child takes length-prefixed protobuf
  actions on stdin, writes events on stdout and sends software-rendered RGBA
  frames. Each tab gets its own runner, started the first time the tab is
  shown.
- **Browser model.** `src/linux/model.rs` holds Spaces, tabs, closed tabs,
  favourites, history and settings. The window sends it a `Command` and acts
  on the `Effect`s it returns, so the behaviour is tested without a display.
- **Profiles.** The GTK frontend reads and writes the same profile files as
  the egui chrome (`settings.json`, `spaces.json`, `library.json` in the
  active profile), so Spaces, tabs, favourites and history carry over between
  the two. Fields it does not use, such as folders or macOS appearance
  settings, are kept as they are. Cookies, storage and cache go in the
  profile's directories as well.
- **Window.** `src/linux/gtk/`: an `AdwOverlaySplitView` sidebar with the
  Space switcher, favourites and tabs, a header bar with navigation, the
  address field, the favourite star and the main menu, and one servo-gtk
  `WebView` per tab in a stack. Below 720sp the sidebar becomes an overlay.

## What it has

- Spaces: create, rename, remove, switch (Ctrl+Alt+←/→), each with its own
  tabs.
- Tabs: new, close, close others, reopen closed (Ctrl+Shift+T), pin,
  duplicate, drag to reorder, middle-click to close, Ctrl+1…9.
- Favourites (Ctrl+D) and a searchable history (Ctrl+H).
- The new tab page, with search, favourites and most visited.
- Per-tab zoom, with a default zoom in Preferences.
- Preferences: language, homepage, search engine, new tab page, theme,
  sidebar layout and width, toolbar buttons, history and the profile
  location. macOS-only settings (materials, vibrancy, AppKit options) are not
  shown, but are kept in `settings.json`.
- Script dialogs, HTTP authentication, permission prompts, the file chooser
  and context menus, through servo-gtk.

## Not done yet

- Downloads, find in page, input methods (IME) and favicons. The runner does
  not report them yet.
- Saved logins and the system keyring.
- Frames are copied from the runner over a pipe in CPU memory. Large windows
  will use more CPU than the macOS build.
- Wayland and X11 both need testing on real desktops, as do HiDPI and
  fractional scaling.

## Building on Linux

On Fedora, Debian or Ubuntu, one line installs everything and builds:

```sh
curl -fsSL https://raw.githubusercontent.com/Goddv/Heion/heion/linux/scripts/build-linux.sh | bash
```

It clones into `~/Heion`, prepares the patched Servo in `~/Heion-servo` and
builds `~/Heion/target/release/heion`. Run it again to update and rebuild.
`scripts/build-linux.sh` lists its options. By hand:

Fedora (including aarch64):

```sh
sudo dnf install gtk4-devel libadwaita-devel protobuf-compiler libepoxy-devel \
    clang cmake gperf git python3 \
    gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-bad-free-devel \
    fontconfig-devel freetype-devel harfbuzz-devel libX11-devel libxkbcommon-devel \
    dbus-devel openssl-devel mesa-libGL-devel mesa-libEGL-devel
```

Debian and Ubuntu:

```sh
sudo apt install libgtk-4-dev libadwaita-1-dev protobuf-compiler libepoxy-dev
```

On either, `./mach bootstrap` in the Servo checkout installs anything of
Servo's own that is still missing. libadwaita 1.5 or later is needed.

Then, from the repository root:

```sh
scripts/prepare-servo.sh ../servo
cargo build --release --no-default-features --features linux-gtk
target/release/heion
```
