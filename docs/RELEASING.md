# Releasing Heion

Heion is developed on macOS and released for macOS, Linux and Windows
together, from one tag. The codename for Heion 0.3 is Fjord. Use Heion as
the app name on all three platforms. Some features depend on the operating
system or hardware, including Apple aerials, Image Playground and Liquid Glass.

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
     plain text so Sparkle can display it without markup.
   - Update the Linux [AppStream entry](../assets/linux/io.github.Goddv.Heion.metainfo.xml)
     and [bug report versions](../.github/ISSUE_TEMPLATE/bug_report.yml).
     Check the [version and build number](UPDATES.md#release-versions).
2. Walk [TESTING.md](TESTING.md) on a Mac. Verify the bundled interactive
   `heion://updates` page without a checkout. Try the preview and setting
   links by pointer and keyboard in both themes and in a narrow window.
   Check the installed version, accent and focus rings. Release bundles
   use `app.heion.browser`. Omit the separate `local-fjord` preview feature.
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

Pushing the tag runs the Release workflow and prepares a draft. A push to
`main` alone does not run that workflow. For a macOS preview, run Release
manually on the chosen ref with the tag field blank.

1. **Verify ref and prepare release** checks the tag against the version and
   opens a draft.
2. **Resolve the Servo revisions** picks one Servo upstream and fork commit
   pair for the three platform builds.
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

## Review the draft

Leave **publish** off until the complete draft has been checked. A draft can
contain partial results. The manual Publish option for the official
repository requires all desktop jobs, packages and signed update feeds. Check the individual platform jobs
and compare their outputs with the files on the draft.

- Verify that the tag, chosen workflow commit and tested source agree.
  Compare `servo-revisions.txt` with the engine revisions used for testing.
- Check both macOS disk images, both Linux architectures and the Windows
  installers and zip. Confirm the expected packages appear in `SHA256SUMS`
  and verify the downloaded files. Run the packaged apps.
- For each macOS architecture, verify the signed appcast and apply each
  offered delta to its matching prior app. Compare the reconstructed
  target with the new bundle. Check the [upgrade path](UPDATES.md#smoke-test-a-release)
  in a disposable profile.
- Verify the signed Linux and Windows feeds against the packaged public
  key. Match each filename, size and digest to the corresponding draft
  asset. Test the applicable install, restart or manual download path.

Publish the reviewed draft once the checks pass. Corrections to a published
release require a new version.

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
