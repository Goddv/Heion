# Releasing Heion

Heion is developed on macOS and released for macOS, Linux and Windows
together, from one tag. Every release carries every feature on
every platform, except features gated to one platform, such as the macOS menu
bar, Image Playground profile photos and wallpapers or Liquid Glass.

## One codebase

- All work lands on `main`. There is no backport branch: shared code builds on
  every platform, so a release backports itself.
- Gate platform-only code with `cfg(target_os = "macos")`,
  `cfg(target_os = "linux")` or `cfg(target_os = "windows")`, and give the
  other platforms a fallback that still compiles. Gate by architecture too where Apple does, as with Image
  Playground, which is Apple silicon only.
- `heion/linux` and `heion/windows` track `main`: they point at the same
  commit, so every platform builds from the same code. `scripts/build-linux.sh`
  builds `heion/linux` by default. Fast-forward both to `main` when you tag a
  release, and do platform work on `main` behind `cfg` rather than on them.

## Before tagging

1. Bump the version in `Cargo.toml`, `heion-core/Cargo.toml` and `Cargo.lock`,
   and give the `Unreleased` sections of `CHANGELOG.md` and
   `RELEASE_NOTES.md` their version and date.
   - `CHANGELOG.md` is the full record for developers, and the GitHub
     release's notes. Mark items that apply to one platform with "(macOS)"
     or "(Linux)".
   - `RELEASE_NOTES.md` is what people read in Heion's Updates page and its
     update prompts. Write it for someone who uses a browser, not one who
     builds it: what they can now do and where to find it, in plain words,
     with no APIs, engine internals or environment variables. Lead with the
     biggest changes and fold small fixes into a line or two. Keep it to
     plain text: Sparkle shows it as text, so no bold or links.
2. Walk [TESTING.md](TESTING.md) on a Mac.
3. On a Linux desktop, build with `scripts/build-linux.sh` and check:
   - a few real pages open and scroll;
   - you can switch tabs and Spaces;
   - tabs and Spaces come back after a restart;
   - a download finishes and the file chooser opens;
   - the window follows the desktop's light or dark setting.
4. On a Windows 11 VM, build, package and launch with
   `scripts/windows/vm-build.ps1` from an elevated PowerShell (its header has
   the one-line forms), then check the same list.

## Tag and build

```sh
git tag -a heion-vX.Y.Z -m "Heion X.Y.Z"
git push origin main refs/tags/heion-vX.Y.Z
git push origin main:heion/linux main:heion/windows
```

Pushing the tag runs the Release workflow. Pushes to `main` build nothing; run
the workflow by hand to build a preview of a commit.

1. **Verify ref and prepare release** checks the tag against the version and
   opens a draft.
2. **Resolve the Servo revisions** picks one Servo upstream and fork commit
   pair, and both platforms build that same engine.
3. **macOS** builds signed disk images for Apple silicon and Intel, then signs
   the Sparkle update feeds and deltas.
4. **Linux** builds `.deb`, `.rpm`, AppImage, snap and Flatpak packages, plus a
   tarball, for x86_64 and aarch64.
5. **Sign the Linux update feed** writes `heion-linux-feed.json` for the Linux
   packages that were built and signs it with the release key.
6. **Windows** builds the MSIX, a zip and an NSIS installer for x86_64,
   signed with the `WINDOWS_CERTIFICATE` secret (Heion's own self-signed
   certificate, whose `.cer` is published beside them). It installs the MSIX
   on the runner and launches it.
7. **Sign the Windows update feed** writes `heion-windows-feed.json` the same
   way.
8. **Checksums, provenance and publish** gathers everything into the draft with
   one `SHA256SUMS`.

A macOS failure stops the release. The publish job waits for Linux and
Windows. It attaches the available Linux packages and warns about missing
ones. Windows packages and the Windows update feed require a successful
Windows workflow. A failed installer or launch check leaves those packages
available only for diagnosis in the workflow run.

To add Linux packages to a draft after a fix, run the Linux workflow by hand
with the release's tag as
`release-tag`. It attaches the packages and refreshes `SHA256SUMS`.

Look over the draft, then publish it. A published release cannot change, so a
fix after publishing needs a new version. A broken draft can be rebuilt from a
fixed commit by moving its tag and pushing it again.

## Updates

- macOS installs update themselves through Sparkle
  ([UPDATES.md](UPDATES.md)).
- Linux installs check the release's signed `heion-linux-feed.json`. An
  AppImage replaces itself, and a `.deb` or `.rpm` installs the new package
  through polkit. Flatpak bundles, snaps and the tarball are told to download
  the new version. See [UPDATES.md](UPDATES.md#linux-updates).
- The AppImage also carries zsync update information for AppImageUpdate.
- Windows installs check the release's signed `heion-windows-feed.json`. The
  MSIX is registered by Windows as Heion quits, and the NSIS install runs the
  new setup silently on Restart to Update. The zip is told to download the new
  version. See [UPDATES.md](UPDATES.md#windows-updates).
