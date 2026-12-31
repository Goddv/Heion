# Releasing Heion

Heion is developed on macOS and released for macOS, Linux and Windows
together, from one tag. The codename for Heion 0.3 is Fjord. Use Heion as
the app name on all three platforms. Some features depend on the operating
system or hardware, including Apple aerials, Image Playground and Liquid Glass.

Compare each package with the previous stable release using the
[version and upgrade checks](UPDATES.md#release-versions).
The [interactive preview](https://goddv.github.io/Heion/#whats-new)
can show the new interface while the download buttons still point to the
latest published version.

## One codebase

- Merge shared work into `main`. Build every platform from the same commit.
- Gate platform-only code with `cfg(target_os = "macos")`,
  `cfg(target_os = "linux")` or `cfg(target_os = "windows")`, and give the
  other platforms a fallback that still compiles. Gate by architecture too where Apple does, as with Image
  Playground, which is Apple silicon only.
- `heion/linux` and `heion/windows` track `main`. Fast-forward both to
  `main` when you tag a release. When run outside a checkout,
  `scripts/build-linux.sh` clones `heion/linux` by default.

## Before tagging

1. Bump the version in `Cargo.toml`, `heion-core/Cargo.toml` and `Cargo.lock`,
   and give the `Unreleased` sections of `CHANGELOG.md` and
   `RELEASE_NOTES.md` their version and date.
   - `CHANGELOG.md` is the technical record. The Release workflow copies
     its versioned section into a new GitHub draft. Identify platform
     changes with the names macOS, Linux or Windows.
   - `RELEASE_NOTES.md` supplies the in-browser history and signed update
     feeds. Explain what people can now do and where to find it. Keep the
     notes in plain language. Group related changes with `###` headings.
     Feed generation strips the heading markers for Sparkle.
   - Update the interactive feature on `heion://updates` and bundle its
     assets. Feature only changes in this version. Keep older entries in
     Release History. Match the title and actions in the [website tour](https://goddv.github.io/Heion/#tour)
     and [README](../README.md). Check the [website staging rules](PACKAGING.md#project-website)
     before changing any download links.
   - Update the Linux [AppStream entry](../assets/linux/io.github.Goddv.Heion.metainfo.xml)
     and [bug report versions](../.github/ISSUE_TEMPLATE/bug_report.yml).
     Check the [version and build number](UPDATES.md#release-versions).
2. Walk [TESTING.md](TESTING.md) on a Mac. Verify the bundled interactive
   `heion://updates` page without a checkout. Try the preview and setting
   links by pointer and keyboard in both themes and in a narrow window.
   Check the installed version, accent and focus rings. Release bundles
   use `app.heion.browser`. Omit the separate `local-fjord` preview feature.
3. Build on Linux with `scripts/build-linux.sh`. On a Windows 11 VM,
   build, package and launch with `scripts/windows/vm-build.ps1` from an
   elevated PowerShell. On both platforms, open and scroll a few pages,
   switch tabs and Spaces, complete a download, open the file chooser
   and confirm the session returns after a restart.
4. Run the [appearance checks](TESTING.md#material) and [New Tab checks](TESTING.md#new-tab)
   in both themes on each platform. Exercise X11 and Wayland on Linux
   and the native and opaque paths on Windows. Record the graphics
   renderer and whether each scene moved or used its still fallback.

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
2. **Source tarball** archives the selected commit. **Resolve the Servo
   revisions** picks one Servo upstream and fork commit pair for the three
   platform builds.
3. **macOS** builds signed disk images for Apple silicon and Intel, then signs
   the Sparkle update feeds and deltas.
4. **Linux** builds `.deb`, `.rpm`, AppImage, snap and Flatpak packages, plus a
   tarball, for x86_64 and aarch64.
5. **Sign the Linux update feed** writes `heion-linux-feed.json` for the Linux
   packages that were built and signs it with the release key.
6. **Windows** builds the x64 MSIX, its one-step installer (`-install.exe`),
   the classic installer (`-setup.exe`) and a portable zip. The workflow
   uses Heion’s certificate from `WINDOWS_CERTIFICATE` to sign the binaries
   and package and includes the public `.cer` alongside them. It installs
   the MSIX on the runner and launches it.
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
`release-tag`. Select the same tag as the workflow ref. It attaches the
packages, signs the Linux feed and refreshes `SHA256SUMS`. Recheck every
asset and feed entry after a retry.

## Review the draft

Leave **publish** off until the complete draft has been checked. A draft can
contain partial results. The manual Publish option for the official
repository requires all desktop jobs, packages and signed update feeds. Check the individual platform jobs
and compare their outputs with the files on the draft.

- Verify that the tag, chosen workflow commit, source tarball and tested
  source agree. Compare `servo-revisions.txt` and `Heion-Cargo.lock` with
  the engine revisions and dependencies used for testing.
- Read the draft itself. A workflow retry keeps the existing description.
  Expand the preview and follow the screenshot link to the demo. Verify the
  version and links. Check keyboard focus, the Extensions demo and stream seeking
  with the [packaged previews](TESTING.md#updates-and-release-preview).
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
- Linux packages from GitHub check the signed `heion-linux-feed.json`. An
  AppImage replaces itself, and a `.deb` or `.rpm` installs the new package
  through polkit. Flatpak bundles, snaps and the tarball link to the new
  download. See [UPDATES.md](UPDATES.md#linux-updates).
- The AppImage also carries zsync update information for AppImageUpdate.
- Windows installs check the release's signed `heion-windows-feed.json`. The
  MSIX is registered by Windows as Heion quits, and the NSIS install runs the
  new setup silently on Restart to Update. The zip is told to download the new
  version. See [UPDATES.md](UPDATES.md#windows-updates).
