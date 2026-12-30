# Updates

Open `heion://updates` to see your installed version and bundled release
notes. In **Heion 0.3**, codenamed **Fjord**, **Settings → About & Updates
→ Release Notes** opens the same page. The preview and notes work offline.

1. **Keyboard focus** — New in 0.3.1. Press Tab to highlight the handle
   beside the sample sidebar. Drag it or use the left and right arrow
   keys. Your real sidebar stays the same width. Open **Tab Management**
   to review open tabs and memory usage.
2. **Horizon** — Switch between sunrise over Earth and the night sky.
   The preview leaves your theme and New Tab unchanged. Select
   **Backdrop** to choose a scene for your own tabs.
3. **Match window** — Compare the plain Basic window with Neutral, which
   adds a hint of your accent. Open **Appearance** to set your preferred
   base. [Match window](SETTINGS.md#match-new-tab-to-the-window) carries
   that look into New Tab.
4. **Tab volume** — Adjust Rain and Chimes separately and try muting one.
   This is a silent preview. Your open tabs keep their volume. Open
   **Tab Management** to find a playing tab.
5. **Tab memory** — Put Horizon to sleep and wake it again. The count
   changes while the Rain sample keeps playing silently. Open **Tab
   Management** to see how many real tabs in your current results can sleep.
6. **Camera & mic** — Try allowing the camera once and blocking the
   microphone. The example uses no devices and saves no permissions.
7. **Protection** — Switch ad blocking and a reading style on a sample
   article. Open **Ads & trackers** or **Extensions** to change your
   real settings.

Below the previews, check the update status. Open **Release History**
to read what changed in each version. The current notes are grouped
by topic. Select a version or press Enter on its heading to expand it.

The [interactive web demo](https://goddv.github.io/Heion/#whats-new)
also works before you install Heion. Choose **Play samples** there to
hear the difference between the two volume levels.
[Compare the same window in 0.2.9.3 and 0.3](https://goddv.github.io/Heion/#compare),
[try Settings in slow motion](https://goddv.github.io/Heion/#motion)
or [watch a tab search across Spaces](https://goddv.github.io/Heion/#desktops)
on macOS, Windows and Linux.

How you receive updates depends on your platform and installation. Local
builds without an updater show a link to the published releases. A newer
version in the source tree may still be awaiting publication.

[![In Updates, Rain is muted while Chimes keeps its own volume.](preview/Heion-0.3-volume.webp)](https://goddv.github.io/Heion/#tab-volume)

## macOS updates

On a build with Sparkle enabled, open **Settings → About & Updates** and
choose **Check for Updates**. When an update is available, the Updates
page shows its size and release notes. The default is a daily check.
You can choose hourly, six-hourly or weekly checks and independently
enable installation on quit. Update notices appear inside Heion.
To receive macOS alerts, enable
**Show macOS update notifications** and allow them when prompted. **Remind Me
Tomorrow** schedules a reminder for the available release.

## Linux updates

The GitHub packages use the update paths below. Builds distributed through
a software store leave updates to that store. Heion recognises a store snap
by its numeric revision. The GitHub Flatpak sets `HEION_UPDATES` to `github`.
A store build leaves it unset. See [store availability](STORES.md).

Linux releases publish `heion-linux-feed.json` beside their packages. It lists
the version, its plain release notes, and the name, size and SHA-256 of every Linux
package. `heion-linux-feed.json.sig` is the feed's Ed25519 signature, made
with the same release key and Sparkle signing tool as the macOS feeds. Release
builds carry the public key. A feed that does not verify is ignored, and a
package must match the size and digest in the signed feed before it is used.

In **Settings → About & Updates**, choose **Check for Updates**, schedule
hourly, six-hourly, daily or weekly checks, or enable desktop notifications.
When an update is available, `heion://updates` offers **Remind Me Tomorrow**.

| Install | Update |
| --- | --- |
| AppImage | Heion replaces the image in its current folder. **Restart to Update** opens the new version. **Install updates automatically** can replace it in the background. The new version starts the next time you open it. |
| `.deb` | **Install Update** downloads the package and installs it with `pkexec apt-get install`, which asks for the administrator password. |
| `.rpm` | The same, through `pkexec dnf install`. |
| Flatpak bundle, snap, tarball | Says a new version exists and links to the download, because these cannot replace themselves. |

Starting with 0.3, **Restart to Update** reopens the installed program at
the path Heion saved on launch, even after apt or dnf has replaced the
running file. When upgrading from an earlier version, you may need to
open Heion again from the applications menu.

Preferences are kept in `~/.config/heion/updates.json`, shared by every
profile. Builds without the release key, such as forks and local builds, do
not check for updates.

## Windows updates

The x64 Windows release includes two installers. **`-install.exe`** installs
the MSIX package. **`-setup.exe`** installs the classic desktop version.
Heion checks for the corresponding package in the signed
`heion-windows-feed.json` feed. The one-step installer is only needed for
initial setup. Update preferences work as they do on Linux.

| Install | Update |
| --- | --- |
| MSIX | Windows registers the new package after you quit Heion. **Restart to Update** quits and opens the Start menu entry. **Install updates automatically** lets Heion stage the new package in the background. The new package must be signed with the same certificate. |
| NSIS installer | Downloads the new setup. **Restart to Update** quits, runs it silently over the existing install, and it starts Heion again. |
| Zip | Says a new version exists and links to the download. |

Preferences are kept in `%APPDATA%\heion\updates.json`, shared by every
profile. As on Linux, builds without the release key do not check for
updates.

## What an update changes

On macOS, Heion publishes a separate signed feed for Apple Silicon and Intel.
Sparkle builds a binary delta from each supported prior app bundle. An update downloads
that delta and reconstructs the new bundle in staging. The signed delta
includes the expected SHA-256 of the staged executable. For ad-hoc builds,
Heion also verifies the sealed bundle, nested code, app identifier, target
version, and embedded update key. Developer ID builds verify the staged app
against the installed app's Apple code-signing requirement. An atomic
filesystem swap replaces the app at its existing path. The browser profile
stays outside the bundle.

Heion 0.2.0 changed the app's bundle identifier to `app.heion.browser` and its
feed to `heion-appcast-<arch>.xml`. Copies installed before 0.2.0, including
Zervo 0.6.1.x, cannot patch across that change, because their updater accepts
only updates with the identifier they were built with. Releases up to 0.2.5
also published a signed feed under the earlier name, `zervo-appcast-<arch>.xml`,
that told those copies to download the new release by hand. Later releases no
longer publish it, so those copies need a manual download of the current
release. On first launch, the new app
moves the earlier `Zervo` profile folder to `Heion` and moves saved passwords to
the new keychain service as they are read. macOS treats the new bundle as a
different app, so the default browser choice and notification permission need
to be granted again.

Copy Heion from the disk image to Applications and launch the installed copy
before checking for updates. Sparkle needs a writable, installed app path.
An absent, invalid, or interrupted patch leaves the installed app in place.
Heion requires signatures on both the feed and patch, and disables Sparkle's
full-download and two-step installation fallbacks. If no delta matches, use
the GitHub installer linked from the Updates page. A regression discovered
after a successful installation can be recovered with the previous release's
DMG.

## Enable the GitHub release pipeline

1. Use Sparkle's `generate_keys` to create a dedicated Heion Ed25519 key.
   Save the public key as the repository variable `HEION_SPARKLE_PUBLIC_KEY`.
   Export the seed into the repository secret `SPARKLE_PRIVATE_ED_KEY` and keep
   an offline backup. If the key is lost, distributing a new trusted key
   requires a manually installed release.
2. Leave the Apple secrets empty to release ad-hoc builds. To ship notarized
   builds, configure the Developer ID Application certificate and notarization
   secrets listed in [packaging](PACKAGING.md). Switching signing modes
   requires installing a new baseline from its DMG.
3. Choose a version using the rules below and add a versioned entry in
   [CHANGELOG.md](../CHANGELOG.md) and
   [RELEASE_NOTES.md](../RELEASE_NOTES.md), whose plain notes the update
   prompt shows. Install the first updater-enabled release
   from its DMG. macOS evaluates that first download under its usual
   [Gatekeeper policy](https://support.apple.com/en-us/102445). Later releases
   can patch from up to three prior Heion releases with the same signing mode.
   Only releases built with the current bundle identifier, key, and feed
   serve as baselines. Keep each published Heion DMG intact.
4. Inspect the draft before publishing. Each architecture must have a verified
   appcast. Entries with eligible baselines also carry signed delta assets.
   The regular DMGs remain available for manual installation.

The Ed25519 private key is exposed only to the step that signs update assets.
Preview builds and releases without an enrolled public key show the bundled
release history and offer the manual installer link.

## Release versions

Heion uses `a.b.c.d`. A release increments the leftmost component that applies
and resets every component to its right to zero. Published versions omit the
fourth component when it is zero. Heion `0.1.0` is `0.1.0.0` in this scheme.

| Component | When to bump it | Example from `0.1.0` |
| --- | --- | --- |
| `a` | Adopt a new major Servo release line. Record the upstream version and exact revision in the changelog. | `1.0.0` |
| `b` | Ship a major Heion feature or a significant change to the browser experience. Routine Servo revision updates can ride along. | `0.2.0` |
| `c` | Ship scheduled fixes, such as UI regressions, translations, performance fixes, or Servo fixes within the current release line. | `0.1.1` |
| `d` | Ship an urgent correction to a published release, such as a startup crash, a broken updater, or a security fix. Keep the release focused on that correction. | `0.1.0.1` |

Hotfixes increment `d` through `99`. The next scheduled fix increments `c` and
resets `d`. A critical regression in the current stable release gets a new
hotfix version, even if the correction is a revert. Published tags and
installers are kept intact so installed copies can still serve as delta bases.

Use the full public version in `CHANGELOG.md`, `RELEASE_NOTES.md`, the GitHub release title and
tag, and the signed feed. Put `a.b.c` in the Cargo manifests for a regular
release and `a.b.c+d` for a hotfix, then refresh `Cargo.lock`. Sparkle orders
the numeric bundle build as `(a + 1).b.(100 × c + d)`. The offset keeps Heion builds above the
earlier Zervo builds. For example, `0.1.0.1` uses Cargo
version `0.1.0+1`, tag `heion-v0.1.0.1`, and Sparkle build `1.1.1`. The next
fix release `0.1.1` uses Sparkle build `1.1.100`.

Test the 0.3.1 candidate from the public 0.3.0 release. These are the
expected identifiers when preparing the next release.

| Identifier | Before Fjord | Fjord | Next fix |
| --- | --- | --- | --- |
| Public version and update feeds | `0.2.9.3` | `0.3.0` | `0.3.1` |
| Git tag | `heion-v0.2.9.3` | `heion-v0.3.0` | `heion-v0.3.1` |
| Cargo version | `0.2.9+3` | `0.3.0` | `0.3.1` |
| macOS bundle build | `1.2.903` | `1.3.0` | `1.3.100` |
| Windows MSIX version | `0.2.9.3` | `0.3.0.0` | `0.3.1.0` |

Verify bundle identity, updater key, architecture, feed and signing mode
before using a previous build as a delta source. The separate
`local-fjord` profile and app identity are for local testing only.

Feature and Servo releases are tested from the supported prior builds before
they reach the stable feed. Fix releases exercise the affected flows and the
update path. Hotfixes go through the same signing and delta verification and
can publish as soon as the targeted fix passes. Every release describes the
changes users will see and any action they need to take.

## Follow a release from source to update

- In Keychain Access, the dedicated Sparkle account is `zervo-release`. The
  key tool's `-p` flag prints its public key. The export flag `-x` writes
  sensitive material, so keep exports off shared folders and out of Git.
- GitHub embeds its public variable in each app. The signing job alone gets
  the private secret, verifies the release bundles, and signs the appcasts and
  any deltas. Verify that both signed appcasts contain patches from the
  supported releases and that those patches reconstruct each target bundle.
- Push a version tag to build a GitHub draft. Review both DMGs and both
  architecture-specific appcasts. Check Linux and Windows packages, signed
  feeds and `SHA256SUMS` using the [release checklist](RELEASING.md#review-the-draft).
  Leave **publish** off during review.
- Publishing makes the feeds reachable at the app's fixed GitHub URLs.
  When the following release is cut, the workflow uses the exact previous
  DMGs to calculate deltas and publishes them alongside the new feed.

## Smoke test a release

Use disposable installations and a copy of a profile with saved Spaces,
tabs and a picture. Keep the stable feed unchanged during draft review.
Verifying draft files checks what the release contains. Record a live
update separately, including the starting package, offered version and
size, installation method, version after restart and restored profile.

- **macOS** — Check manually and try the background install-on-quit path.
  Confirm the new bundle is at the original path after quitting.
- **Linux** — Verify the feed lists all six formats for both architectures.
  Exercise AppImage replacement and the administrator prompt for the Debian
  and RPM packages. Confirm the GitHub Flatpak, snap and tarball point to
  the correct download.
- **Windows** — Check that the signed feed lists the MSIX, classic setup
  and zip. Test registration on quit, classic setup on restart and the
  manual download offered by the portable copy.

In a test feed with separate keys, modify the XML, corrupt a delta, and make the
delta URL unavailable in turn. Each check should preserve the old signed app.
An interrupted staging operation should also leave the installed path usable.
