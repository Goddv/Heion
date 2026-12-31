# Packaging and distribution

Build a macOS app and disk image for the current architecture.

```bash
./scripts/bundle-macos.sh --dmg --features engine-downloads,media-source
```

The command above builds Heion 0.3.2 for local testing without automatic
updates. To test with an isolated profile, opt in to the separate macOS
preview build.

```bash
./scripts/bundle-macos.sh --features engine-downloads,media-source,local-fjord
```

The preview has a separate name, bundle identifier (`app.heion.fjord`) and
profile. It cannot be bundled with Sparkle. Use the standard app identity
(`app.heion.browser`) to verify an upgrade.

The [Release workflow](../.github/workflows/release.yml) builds Apple
Silicon and Intel disk images. A version tag also starts the
[Linux](../.github/workflows/linux.yml) and [Windows](../.github/workflows/windows.yml)
workflows and prepares a draft with the source archive, checksums and
available update feeds.

## Extension host

In Heion 0.3.2, a scripted extension runs in a separate process. On
macOS and Linux, Heion starts another copy of the browser executable.
On Windows, it starts `heion-extension-host.exe` beside `Heion.exe`.
The [launcher](../src/extensions/runtime/sandbox.rs)
uses two pipes. The browser waits for confirmation of isolation before
sending the extension package, saved state or document data. If the
child cannot start or confirm isolation, the extension stops.

- **macOS** — Check the signed app launches its helper with the bundled
  libraries. The helper uses Seatbelt with a deny-by-default profile.
  Apple has deprecated the `sandbox_init` entry point.
- **Linux** — Verify seccomp filtering on x86_64 and aarch64. Exercise
  the installed app under the restrictions of each package format,
  including Flatpak and snap.
- **Windows** — Heion starts the extension host in an AppContainer with
  no requested capabilities. The host can run without loading GStreamer
  or ANGLE. Verify a popup opens in the MSIX, classic installation and
  extracted zip. The launcher leaves installation permissions unchanged.

Run [Pocket tally](../tests/extensions/tally) from a disposable profile.
Add one, check the toolbar badge and reopen the popup. Then test
[on-demand page access](TESTING.md#on-demand-scripts-and-toolbar-icons).
The bundled [Updates previews](TESTING.md#updates-and-release-preview)
run without an extension and cannot verify the host.

## macOS

### Two disk images, one per architecture

CI builds both architectures natively with the macOS 26 runner images and
includes the layered Icon Composer asset catalog.

```bash
./scripts/bundle-macos.sh --dmg                # this machine's architecture
./scripts/bundle-macos.sh --dmg --target x86_64-apple-darwin
./scripts/bundle-macos.sh --universal --dmg    # both, fused with lipo
```

`--universal` still works and is cheap: `mozjs` downloads a prebuilt
SpiderMonkey per target rather than compiling it, so the second
`cargo build --target` is minutes rather than hours, and every dylib in the
GStreamer framework Servo pins is *already* fat — which leaves exactly one file
for `lipo` to merge. It is not what a release ships, because two named
downloads beat one that runs on both, and because each of these is about 80 MB
smaller: a single-architecture bundle has its GStreamer libraries thinned to
match, and a universal one cannot be.

Cross-compiling with `--features media-source` needs one extra thing, and the script
sets it: `glib-sys` and `gstreamer-sys` refuse to run `pkg-config` for a target
that is not the host. `PKG_CONFIG_ALLOW_CROSS=1` is normally a loaded gun,
because one set of `.pc` files usually describes one architecture; here it does
not, because the framework is universal.

### The minimum macOS version

`.cargo/config.toml` sets `MACOSX_DEPLOYMENT_TARGET = "15.0"`, with
`force = true`, and `LSMinimumSystemVersion` in the bundle is derived from it.
Both halves of a universal binary have to claim the same floor, because `lipo`
fuses two that disagree without a warning.

Heion supports the macOS releases Apple still ships security updates for: the
current release and the two before it. Raise the floor when Apple stops
updating the oldest of them.

Updater-enabled bundles require a Heion Ed25519 public
key. The workflow can publish ad-hoc or notarized update-enabled releases.
See [macOS updates](UPDATES.md) for release setup.

The Apple Silicon release uses the macOS 26 SDK to bundle the optional
Foundation Models bridge for New Tab widget generation. Heion loads it on
compatible Macs with Apple Intelligence enabled. Use full Xcode when
packaging locally so Swift can expand the Foundation Models macros. Set
`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` for the packaging
command and use `--no-build` to reuse a Rust binary built with the same
profile and features. For isolated widget development, build with
`--features local-widget-test` to use the separate test bundle identifier,
profile, and keychain namespace.

### Unsigned builds — what your users will see

Preview builds and releases made without signing credentials use ad-hoc signatures.
A signing certificate costs $99/year, and notarization requires uploading each
build to Apple.

The bundler applies an *ad-hoc* signature (`codesign -s -`), signing the nested
libraries first and the bundle last. That is not optional: since Apple Silicon,
all executable code has to carry a signature, and a broken one is worse than
none. It is also not a Developer ID signature, and does not satisfy Gatekeeper.

The bundler signs nested code explicitly with the right options for each
component. It verifies the resulting signatures recursively.

Gatekeeper's verdict turns entirely on one thing: whether the app carries
`com.apple.quarantine`. Apple's own `gktool scan Heion.app` says *"Scan
completed and software is allowed by system policy"* for an unquarantined build
of Heion, and *"failed because the software is not signed by a distributor that
meets the system Gatekeeper requirements"* once the flag is on. The bundle is
fine either way; the flag is the whole story.

Do not use `spctl -a -t exec` to check this. It reports `rejected` for an
ad-hoc signed app whether or not it is quarantined, so it tells you nothing
about what a user will actually see.

The flag does not live on the app inside the disk image. The download stamps it
on the `.dmg`, the mounted volume then carries a `quarantine` mount flag, and
the attribute is written onto the copy when the app is dragged out. So the two
places worth clearing it are the `.dmg` before mounting, or the installed app
afterwards:

```bash
xattr -dr com.apple.quarantine /Applications/Heion.app
```

Without that, macOS can report that the app is damaged and cannot be opened, which reads
like a corrupt download and is not what has happened.

**That command is now the only way.** Do not tell users to Control-click →
Open: Apple removed that bypass for improperly signed apps in macOS Sequoia
([Updates to runtime protection in macOS Sequoia][sequoia]). And on macOS 26 and
later, a quarantined ad-hoc-signed app does not get an **Open Anyway** button in
System Settings either — it is offered to the Trash instead. The instruction in
the disk image's *READ ME FIRST* says so.

[sequoia]: https://developer.apple.com/news/?id=saqachfa

Building from source has no such problem: a locally built app is never
quarantined.

### Signing and notarizing, if you ever want to

The script already does it; it needs an identity.

```bash
./scripts/bundle-macos.sh --universal --dmg \
    --sign "Developer ID Application: NAME (TEAMID)" --notarize
```

`--sign` switches on the hardened runtime and a secure timestamp, both of which
notarization requires. Two things about that are easy to get wrong and give no
sign that they went wrong.

The argument order: `codesign --sign … --options runtime`, never the reverse.
`--options` before `--sign` is *silently ignored*, and the signature comes out
without the hardened runtime — which notarization then rejects with an error
that says nothing about argument order.

And the entitlements. The hardened runtime forbids writing to memory and then
executing it, which is precisely what a JavaScript JIT does, so a Developer ID
build without `com.apple.security.cs.allow-jit` crashes on the first page that
runs a script — which is every page. `assets/macos/entitlements.plist` carries
that and `allow-unsigned-executable-memory`, and the bundler passes it when
signing the bundle. The nested libraries do not get it: they are libraries and
they JIT nothing.

`--notarize` wants `APPLE_ID`, `APPLE_TEAM_ID` and `APPLE_APP_PASSWORD` in the
environment, submits the disk image with `notarytool` and staples the ticket, so
the result opens with no quarantine step at all.

CI picks this up on its own: `.github/workflows/macos.yml` imports a certificate
into a temporary keychain when the repository has these secrets, and falls back
to an ad-hoc signature when it does not.

| Secret | What it is |
| --- | --- |
| `MACOS_CERTIFICATE` | the `.p12`, base64-encoded |
| `MACOS_CERTIFICATE_PASSWORD` | its export password |
| `MACOS_SIGN_IDENTITY` | `Developer ID Application: NAME (TEAMID)` |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | notarization, optional |

### If a build will not start: `@rpath/libz.1.dylib`

```
dyld: Library not loaded: @rpath/libz.1.dylib … no LC_RPATH's found
```

This happens only on machines with the GStreamer framework installed, and only
to `cargo build --release` — the bundler handles it. GStreamer's `-sys` build
scripts put the framework's lib directory on the link path whether or not
`--features media` asked for it, so `-lz` finds the zlib in there before the
system one. That copy's install name is `@rpath/libz.1.dylib`, and nothing adds
an rpath.

`./scripts/bundle-macos.sh` repoints it at `/usr/lib/libz.1.dylib` before
signing. To fix a binary you built yourself:

```bash
install_name_tool -change @rpath/libz.1.dylib /usr/lib/libz.1.dylib target/release/heion
```

The obvious fix — a linker flag in `.cargo/config.toml` — is not used, for two
reasons: setting `rustflags` there is silently dropped when RUSTFLAGS is set in
the environment, which is what CI does, and changing it invalidates every
crate's fingerprint, so it costs a full rebuild of Servo.

### Audio and video

The GitHub macOS release enables `media-source` for adaptive streaming.
Install both the GStreamer 1.28.10 runtime and development packages to build
locally with the same SDK.

```bash
BASE=https://gstreamer.freedesktop.org/data/pkg/osx/1.28.10
curl -fL -o /tmp/gstreamer.pkg       "$BASE/gstreamer-1.0-1.28.10-universal.pkg"
curl -fL -o /tmp/gstreamer-devel.pkg "$BASE/gstreamer-1.0-devel-1.28.10-universal.pkg"
sudo installer -pkg /tmp/gstreamer.pkg -target /
sudo installer -pkg /tmp/gstreamer-devel.pkg -target /
```

`scripts/bundle-gstreamer.py` then copies the libraries and plugins into
`Heion.app/Contents/MacOS/lib` and rewrites their install names, so the bundle
runs on machines that have never heard of GStreamer. `bundle-macos.sh` calls it
for you. The plugins are loaded by name at runtime and never show up in `otool`
output, so they are listed explicitly in that script; if playback breaks after a
Servo update, check the list against `gstreamer_plugin_lists/` in the servo
crate.

Expect the bundle to grow by roughly 100 MB — 150 MB before thinning.

The bundler builds the patched MSE and Play libraries against the installed SDK.
Use `media` for progressive audio and video without MSE.

---

## Linux

```bash
./scripts/package-linux.sh --deb        # on Ubuntu or Debian
./scripts/package-linux.sh --rpm        # on Fedora
./scripts/package-linux.sh --tarball    # anywhere
./scripts/package-linux.sh --appimage   # with the host graphics libraries
./scripts/package-linux.sh --flatpak    # with flatpak-builder and the Flathub remote
./scripts/package-linux.sh --snap       # with snapcraft and root
./scripts/package-linux.sh --pkgbuild   # PKGBUILDs for the AUR
./scripts/package-linux.sh --all        # every format this machine can produce
```

`--pkgbuild` on its own renders two text files and builds nothing — no engine,
no staging tree. Every other format needs the binary.

One staging tree feeds all of them, so a file added for one format appears in
every format. It holds the binary, the desktop entry, a scalable and a 256×256
icon, the AppStream metainfo, a gzipped man page, the licence and the readme.

### Media Source Extensions

Linux packages play media through a GStreamer of their own, because Media
Source Extensions need GStreamer 1.26 or newer with Heion's MSE patch, and
Ubuntu 24.04 ships 1.24. `scripts/build-gstreamer-linux.sh` builds GStreamer
1.28.10 core, base, good and bad from the release tarballs, with the patch and
libnice 0.1.23, into `target/gstreamer-linux`. The build checks the isolated
prefix for V4L2, PulseAudio and ALSA capture, audio and video conversion,
Opus, VP8 and WebRTC transport. These checks do not open devices. Install
Linux video, PulseAudio, ALSA, OpenSSL and libsrtp2 development headers
along with the media build dependencies. Build Heion against that prefix
and put its runtime beside the binary.

```bash
prefix="$(./scripts/build-gstreamer-linux.sh)"
PKG_CONFIG_PATH="$prefix/lib/pkgconfig" cargo build --release --features engine-downloads,media-source
. scripts/lib/common.sh
heion_gstreamer_runtime "$prefix" target/release/lib/heion
./scripts/package-linux.sh --binary target/release/heion --deb
```

`build-linux.sh` does all of that when `HEION_FEATURES` includes
`media-source`. Every format then installs the runtime at `lib/heion` beside
`bin/heion`: GStreamer's libraries, its plugins and scanner, and the few codec
libraries whose sonames differ between distributions. At startup
`src/media.rs` points GStreamer at those plugins first and keeps its registry
in Heion's cache, so the system's registry is never touched. The system's
plugin directories come after Heion's, for FFmpeg's codecs: the packages leave
H.264 and AAC to the distribution's gst-libav, which they recommend.

The portable Linux tarball expects the OpenSSL runtime used by the
WebRTC plugins. For the 0.3.1 builds this means `libssl.so.3` and
`libcrypto.so.3`. On Ubuntu 26.10, the default OpenSSL 4 libraries alone
leave the call plugins unavailable. Use the AppImage, install the Debian
package through APT, or install Ubuntu's `libssl3t64` alongside OpenSSL 4.
Check a tarball from its extracted directory with
`ldd lib/heion/gstreamer-1.0/libgstdtls.so` and
`ldd lib/heion/gstreamer-1.0/libgstwebrtc.so` before testing a call.

Build each package on the distribution it targets. A binary linked against
Ubuntu's libraries will not reliably run on Fedora, and both `dpkg-shlibdeps`
and `rpmbuild` derive the package's requirements from the binary itself, which
means those requirements have to be that distribution's sonames.

The X11 backend loads libraries at runtime, so dependency scanners can
miss them. The Debian and RPM packages declare these requirements explicitly.
They also recommend `zenity` for the file chooser, `xdg-utils` for opening a
download and the distribution’s libsecret tools for the keyring.

Neither carries a `%post` scriptlet either: the desktop database, the icon cache
and the MIME cache are all refreshed by triggers that `desktop-file-utils`,
`hicolor-icon-theme` and `shared-mime-info` own, on both Debian and Fedora. The
`.deb` does register `/usr/bin/x-www-browser` through `update-alternatives`,
which is the only thing a maintainer script is genuinely needed for.

GStreamer is an ordinary system package on Linux, so `--features media` needs no
bundling — unlike macOS, where the framework has to be copied into the app.

Local `.deb` and `.rpm` packages are unsigned. The tagged build signs
[the Linux update feed](UPDATES.md#linux-updates), which records package
sizes and SHA-256 digests. In 0.3, **Restart to Update** uses the install
path recorded at launch. Test an upgrade while Heion is open so that apt
or dnf replaces the running executable before the restart.

### The AppImage

```bash
./scripts/build-appimage.sh --features engine-downloads,media
```

Built and packaged inside `ubuntu:22.04` containers, not on the runner. glibc
is backwards compatible and not forwards, so the oldest base still worth
supporting reaches furthest, and AppImageHub asks for one that runs on the
oldest supported Ubuntu LTS. A container outlives the `ubuntu-22.04` runner
label, whose deprecation started in September 2026. The Linux binary every
package shares is built in the same container, so the `.deb`, Flatpak and
snap carry it too.

The AppImage uses the host graphics and display libraries and the system CA
certificate bundle. Minimal X11 installations on Debian and Ubuntu need
`libx11-xcb1`, `libxcursor1`, `libxi6` and `libxkbcommon-x11-0`. The Fedora
equivalents are `libX11-xcb`, `libXcursor`, `libXi` and `libxkbcommon-x11`.

The AppImage uses the host’s NSS and NSPR libraries with their matching
runtime modules for encrypted call media. On minimal Debian and Ubuntu
systems install `libnss3`. On Fedora install `nss`. The host also supplies
Cairo, Pixman and libpng for compatibility with its GTK plugins. Preview
builds test a two-way call in the AppImage as well as the installed Debian
package on both architectures.

For builds using system GStreamer, the AppImage relies on the host’s GLib,
plugin scanner and plugins. On Debian-family systems with media enabled,
install `gstreamer1.0-gl`, `gstreamer1.0-plugins-{base,good,bad,ugly}`,
`gstreamer1.0-nice` and `gstreamer1.0-libav`. Builds carrying their own
GStreamer still use the host libav plugin for H.264 and AAC.

Tagged release AppImages include a `.zsync` file for delta updates. If FUSE is
unavailable, run the image with `--appimage-extract-and-run`:

```sh
chmod +x Heion-<version>-x86_64.AppImage
./Heion-<version>-x86_64.AppImage --appimage-extract-and-run
```

### The Flatpak

Download the `.flatpak` next to the AppImage in GitHub Releases or a preview
build. The bundle records Flathub as the source for its GNOME 51 runtime.

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./Heion-<version>-x86_64.flatpak
flatpak run io.github.Goddv.Heion
```

Flatpak and AppImage reuse the same Linux executable and Cargo features. The
Flatpak uses the runtime’s graphics libraries and includes the private
GStreamer runtime in media builds. It packages Zenity for file dialogs,
grants write access to Downloads and uses the desktop’s Secret Service for
saved passwords. CI tests the installed bundle inside its sandbox.

The Flatpak permits microphone access through PulseAudio. The sandbox
does not expose V4L2 cameras, so video calls with a physical camera need
a native package until Heion supports the camera portal.

### Arch and the AUR

`./scripts/package-linux.sh --pkgbuild` renders two packages from the templates
in `scripts/aur/`:

- **`heion-bin`** repackages the release tarball, keeping the private
  GStreamer runtime and its plugin scanner in `/usr/lib/heion/` when present.
- **`heion`** builds from source, which means compiling the Servo engine.

Both are rendered with the checksums of the artefacts that were actually built,
and CI attaches them to the release as `heion-aur-packages.tar.gz`, complete
with the `.SRCINFO` the AUR serves.

Publishing is not automated and will not be. The AUR is a git remote over SSH
tied to one person's account:

```bash
git -c init.defaultBranch=master clone ssh://aur@aur.archlinux.org/heion-bin.git
cp heion-bin/PKGBUILD heion-bin/.SRCINFO aur-checkout/
cd aur-checkout && git commit -am "heion-bin 0.4.1" && git push
```

Three things the AUR's server-side hook will reject a push for, all of which the
CI job checks in seconds: `.SRCINFO` missing or out of date with `PKGBUILD`, a
push to any branch other than `master`, and any subdirectory in the repository.

Servo's own `mach bootstrap` is a silent no-op on Arch — it accepts Arch as a
known distribution and then installs nothing — so the `makedepends` array in
`scripts/aur/PKGBUILD.in` is the only Arch dependency list that exists anywhere.

---

## Windows

```powershell
pwsh scripts/package-windows.ps1 -Features engine-downloads,media -Msix -Installer
```

This local example uses system GStreamer. The [Windows workflow](../.github/workflows/windows.yml)
builds with `media-source` and supplies `-GStreamerRoot` and `-MseLibrary`
for the patched streaming runtime.

The packaging script builds the Windows extension host separately with
the browser's Cargo profile and target. It links the C runtime statically
so the worker can launch without access to the browser's DLLs.
For a manual x64 release build, run these commands after building Heion
with the same `--target` in a fresh PowerShell session.

```powershell
$env:RUSTFLAGS = '-Ctarget-feature=+crt-static'
try {
    cargo build -p heion-extension-host --bin heion-extension-host --release --locked --target x86_64-pc-windows-msvc
} finally {
    Remove-Item Env:RUSTFLAGS
}
```

Keep both executables together. With `-NoBuild`, pass the same `-Target`
and `-CargoProfile` used for the build. When packaging a native build
without `-Target`, the script looks for the browser in `target/release`
and the worker in `target/<host-triple>/release` for the release profile.

The script produces a directory, a `.zip` of it, and with `-Msix` an MSIX package, which
is the main Windows package. `-Installer` adds the NSIS setup executable, kept
as a fallback until the MSIX has proved itself.

### MSIX

`scripts/windows/AppxManifest.xml` is filled in with the version (four parts:
Heion 0.3.2 uses `0.3.2.0`), the architecture and the publisher, and packed with
the staged folder and the logos in `assets/windows/msix/`
(`scripts/make-icons.py` renders them). It declares `http`, `https`, `.html`
and `.htm`, which puts Heion in Settings → Default apps, and a `heion` command.
File and registry virtualization are off, so the package uses the real
`%APPDATA%\Heion` and `%LOCALAPPDATA%\Heion`. The zip and the package share
one profile, and uninstalling keeps it.

An MSIX installs only when Windows trusts its signature. With a certificate
(`-CertificatePfx` and the password in `WINDOWS_CERTIFICATE_PASSWORD`, or the
`WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD` secrets in CI),
the script signs and timestamps both executables, unsigned DLLs, the NSIS
installer and its uninstaller, and the MSIX. Smart App Control checks each
library a process loads. The MSIX publisher is the certificate's subject.
The certificate is added to the user's store for the
build and removed after it, and signtool uses it by thumbprint, so the
password never appears on a command line. CI then checks every file with
`signtool verify /pa`.

Certificate authorities stopped issuing code-signing keys as exportable
`.pfx` files in June 2023; a trusted key now lives in a hardware token or a
cloud HSM. A `.pfx` secret therefore suits a certificate you made yourself or
one issued before then. A publicly trusted one would come through a signing
service such as Azure Artifact Signing, which signtool reaches through a
plug-in.
Without one, the package is signed with a self-signed certificate made for the
build, the counterpart of an ad-hoc signature. Heion's releases use a
long-lived self-signed certificate of their own, from the signing secrets, so a
machine trusts it once. Either way its `.cer` is published beside the package.

Nothing inside an MSIX can make Windows trust its certificate: the signature
is checked before anything in the package runs. So a self-signed MSIX also
comes as `Heion-<version>-windows-<arch>-install.exe`
(`scripts/windows/heion-msix-install.nsi`), which carries the package and the
certificate. It asks for administrator rights once, puts the certificate in
the machine's Trusted People store, installs the package and opens Heion.
Updates after that are MSIX packages signed with the same certificate and
install on their own. By hand, from an administrator PowerShell, it is:

```powershell
Import-Certificate -FilePath .\Heion-0.3.2-windows-x64.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople
Add-AppxPackage .\Heion-0.3.2-windows-x64.msix
```

CI installs through the `-install.exe`, silently, then starts Heion from `shell:AppsFolder`
and checks it opens its window.

Three things travel beside the exe because they have to:

**ANGLE.** Windows composites through EGL on Direct3D 11 rather than WGL, and
`mozangle` builds `libEGL.dll` and `libGLESv2.dll` into its own `OUT_DIR`, not
into the profile directory. The exe is linked against `libEGL`, so without them
it does not start at all. The script picks the *newest* copy under
`target/*/build`, because a target directory that has built more than one
`mozangle` contains several and a stale one is a crash at launch.

**The Visual C++ runtime.** Rust's MSVC targets link the CRT dynamically, so a
machine without the redistributable gets *"vcruntime140.dll was not found"* and
nothing else.

**GStreamer**, when `-GStreamerRoot` is given. The plugins in Servo's
`gstreamer_plugin_lists/` and every library they and the exe import are copied
*flat* beside the exe — flat because the engine looks for plugins next to the
binary, and a tidier layout means media silently stops working with no error to
point at. The engine gives up on all of them when one is missing, so the script
stops if the SDK lacks one. It also checks that the lists include Media
Foundation for camera capture, WASAPI for microphones and the audio, video
and transport plugins used on calls. `smoke-windows-package.ps1 -Media`
checks that the package streams H.264 and VP9.

The release builds with `media-source` and GStreamer 1.28.10, newer than the
1.22.8 Servo's own Windows builds use, because MSE needs 1.26. Two scripts get
it ready, on CI and in `vm-build.ps1 -Media` alike:

```powershell
scripts/windows/install-gstreamer.ps1 -Destination C:\gst
scripts/windows/build-gstreamer-mse.ps1 -GStreamerRoot C:\gst -Output C:\gst-mse
scripts/package-windows.ps1 -Features engine-downloads,media-source `
  -GStreamerRoot C:\gst -MseLibrary C:\gst-mse\gstmse-1.0-0.dll
```

The first unpacks the official SDK and changes nothing else on the machine. The
second builds the MSE and Play libraries with
[Heion's patch](../patches/gstreamer/1.28.10-media-source.patch).
Keep both DLLs together so the packager can find `gstplay-1.0-0.dll`
beside the file passed to `-MseLibrary`. For the build
itself, put the SDK's `bin` first on `PATH`: its `pkg-config` finds the rest.

### The installer

Per-user, into `%LOCALAPPDATA%\Programs\Heion`, registered under `HKCU`, with
`RequestExecutionLevel user`. That is deliberate: the build is unsigned, and an
unsigned installer asking for administrator rights is the combination Windows
objects to most loudly. Nothing in Heion needs to live outside the user's
profile.

It registers Heion's *capability* to handle `http` and `https`, which is what
puts it in Settings → Default apps. It does not make itself the default; an
installer may not, and should not.

Uninstalling removes the program and its registry entries and leaves
`%APPDATA%` alone. An uninstall is not a request to throw away bookmarks.

### SmartScreen

An unsigned binary shows *"Windows protected your PC"* on first run, and on a
machine with Smart App Control enabled it does not run at all.

Signing does not remove that prompt — reputation still has to accumulate — but
it is the only thing that lets reputation accumulate *across versions* rather
than resetting to zero on every release. Do not buy an EV certificate for this:
Microsoft's own documentation now says EV no longer bypasses SmartScreen. The
cheapest real option is Azure Artifact Signing (formerly Trusted Signing) at
about $10 a month, with the caveat that individual enrolment is limited to the
United States and Canada and identity validation takes days.

### ARM64

The Windows workflow builds x64 only. The x64 test build ran in Windows 11
under Parallels. On ARM machines Windows can run the x64 build through
emulation. A native ARM64 package still needs a compatible engine and
GStreamer runtime. For the `float16_t` header conflict, see
[glslopt-rs#11][glslopt] and [servo#42312][servoarm].

[glslopt]: https://github.com/jamienicol/glslopt-rs/pull/11
[servoarm]: https://github.com/servo/servo/pull/42312

---

## The release pipeline

For macOS preview artifacts, run
[Actions → Release](https://github.com/Goddv/Heion/actions/workflows/release.yml)
manually on the chosen ref with the tag field blank. The Release workflow
does not run on a push to `main` alone.

Pushing a `heion-v*` tag prepares a draft. A manual tagged run can also
publish when **publish** is selected. Leave it off while reviewing the
draft. Inspect all three platform jobs and the signed update assets.
A draft can contain partial Linux or Windows results. The workflow’s
explicit publication step requires all desktop packages and update feeds.
Check the signed provenance separately because the attestation step can
fail without failing the workflow.

The release resolves [one Servo revision pair](SERVO.md#build-from-a-recorded-revision)
for every platform. Standalone macOS builds omit the Sparkle key. A
standalone Linux run with an empty release tag keeps its artifacts in
Actions and omits the AppImage update metadata. Entering a release tag in
that workflow attaches packages to the named release.

### When clang moves under you

Ubuntu 26.04 carries several LLVM versions. `mozangle` runs bindgen over
ANGLE's shader translator, and bindgen loads `libclang` at runtime while
reading the headers that `clang` resolves to — but clang-sys picks the *newest*
libclang it can find. So bindgen parsed LLVM 21's headers with a newer
libclang, and every SSE builtin those headers name had been removed in the
meantime:

```
/usr/lib/llvm-21/lib/clang/21/include/xmmintrin.h:245:18:
    error: use of undeclared identifier '__builtin_ia32_sqrtss'
```

Twenty of those, then `fatal error: too many errors emitted`, then a panic in a
build script an hour into the job. The fix is to make the two the same version
by construction rather than by luck:

```bash
RESOURCE_DIR="$(clang -print-resource-dir)"     # /usr/lib/llvm-21/lib/clang/21
echo "LIBCLANG_PATH=${RESOURCE_DIR%/clang/*}"   # /usr/lib/llvm-21/lib
```

The `.deb` and AppImage jobs both do this; the Fedora one pins `/usr/lib64`
for the same reason, because `clang-libs` there ships only a versioned
`libclang.so.NN` and the unversioned symlink bindgen prefers lives in
`clang-devel`.

### Cutting a release

1. Refresh the [Servo pin and patches](SERVO.md#build-from-a-recorded-revision)
   against the current upstream and fork main branches.
2. Follow the [release version rules](UPDATES.md#release-versions). Update
   the manifests, lockfile, AppStream metadata, changelog, plain release
   notes and interactive Updates page.
3. Follow the [release checklist](RELEASING.md) to test the packages,
   push the matching `heion-v<version>` tag, verify the draft and publish.

### Project website

GitHub Actions deploys the landing page in `docs/index.html` to GitHub Pages.
[The staging script](../scripts/stage-website.py) checks that the installers
linked from the page are present on the latest stable release and updates
the version and links. While 0.3.1 is the latest published release,
keep its downloads and focus preview. Once the stable release reaches
0.3.2 and includes the required installers, check both themes of the
**Extensions on the page** preview and the **Streaming video** example.
If the release is older than the minimum tag in `docs/index.html`,
staging waits for a new release.
Run `python3 scripts/test_stage_website.py` to check the preview and
stable download links without publishing. To preview the site locally,
run `python3 -m http.server --directory docs`.

### What CI checks before any of that

`check.yml` runs on every pull request and compiles nothing heavier than
`heion-core`. It also lints the half of the repository that cannot be run on a
developer's machine at all: `shellcheck -x` over every script including the
shared library, `actionlint` over every workflow, PSScriptAnalyzer over the
PowerShell, `desktop-file-validate` and `appstreamcli` over the freedesktop
metadata, `mandoc -Tlint` over the man page, and a render-and-parse of both
PKGBUILDs.

None of that catches a broken package. All of it catches the typo that would
otherwise surface three hours into a release build.

---

## What is missing

- **Linux file pickers.** Check uploads inside each sandbox and on desktops
  without a working file chooser portal. Heion tries the [desktop
  portal](LINUX_NATIVE.md#what-comes-from-the-desktop) before falling back
  to `zenity` or `kdialog`.
- **Desktop materials vary.** Linux uses the portable renderer. On
  [supported Windows systems](WINDOWS-MATERIALS.md) the browser can request
  Mica or Acrylic. Test the opaque fallback on earlier Windows versions.
- **Wayland versus X11.** The Linux launch check uses Xvfb and software GL.
  The [Heion 0.3 checks](PARITY.md#platform-validation) also exercised
  Wayland with software rendering. Test both on physical GPUs.
- **Platform trust.** Check Gatekeeper on a notarized Mac build and
  Windows installation on a machine without the development certificate.
