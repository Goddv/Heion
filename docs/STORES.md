# Linux stores

The 0.3.0 preview (codename Fjord) is still under test. Use a published
release for store submissions. The Linux workflow builds packages for
x86_64 and aarch64. This page covers getting them into the stores where people
look for apps: the Snap Store, AppImageHub and Flathub. Each needs steps only
the project owner can take, listed below. Keep attaching the `.snap` and
`.flatpak` files to releases until the store listings are live.

The Linux app ID is `io.github.Goddv.Heion`. Flathub verifies an
`io.github.<user>` ID through the GitHub account, so no domain is needed. The
metadata says it replaces `app.heion.Heion`, the ID before.

A copy from Flathub or the Snap Store leaves updates to its store. Settings ›
About & Updates says so and Heion never checks its own feed. The `.flatpak` and `.snap`
attached to releases keep saying when a new version is out. See
[UPDATES.md](UPDATES.md).

The snap's listing text comes from the AppStream metadata, so one file
describes Heion in every store. The Linux x86_64 AppImage job captures New Tab in light and dark using
[`linux-screenshots.sh`](../scripts/linux-screenshots.sh). Review the
`heion-linux-screenshots` artifact for the release commit before updating
`assets/screenshots/`, the AppStream `<screenshots>` and the Snap listing.
Those captures use Xvfb with software GL. Fjord, Horizon and Wave appear
as still pictures.

## Snap Store

The snap is built from `scripts/snap/snapcraft.yaml` on every release. The
[Snap Store workflow](../.github/workflows/snap-store.yml) uploads a release's
snaps to the stable channel when the release is published on GitHub.

1. Sign in to the Snap Store and register the name:

   ```sh
   snapcraft login
   snapcraft register heion
   ```

2. Export credentials that can only upload and release Heion, and add them to
   the repository as the `SNAPCRAFT_STORE_CREDENTIALS` Actions secret:

   ```sh
   snapcraft export-login --snaps=heion \
     --acls=package_access,package_push,package_release -
   ```

3. After the GitHub release is public, check the Snap Store workflow.
   A manual run also accepts a published tag and a channel. The first
   upload may wait for a manual review.
4. `password-manager-service` and `removable-media` are not connected
   automatically. People can connect them with `snap connect`, or you can ask
   for automatic connection in the Snapcraft forum's store-requests category.

## AppImageHub

AppImageHub lists AppImages from a link to their GitHub releases. Its tests
start the newest AppImage on the oldest supported Ubuntu LTS, which is why the
Linux binary and the AppImage are built in Ubuntu 22.04 containers.
Check the latest public AppImage on a clean desktop before submitting.

1. Fork [AppImage/appimage.github.io](https://github.com/AppImage/appimage.github.io).
2. Add a file named `data/Heion` with this one line, and nothing else in the
   pull request:

   ```text
   https://github.com/Goddv/Heion
   ```

3. Open the pull request. A bot starts the AppImage and comments with a
   screenshot or an error; a maintainer then reviews it.

For each architecture, check the public type 2 AppImage, its update
information and the matching `.zsync` file. Launch offline and time the
first window. Verify light and dark appearance, the system language and
the [host display libraries](PACKAGING.md#the-appimage). The workflow
also validates the desktop file and AppStream metadata.

## Flathub

Flathub does not accept manifests written or assisted by AI, and disclosure
does not exempt them. It also asks submitters to disclose AI-generated code
and other material in the app, with the parts affected and roughly how much,
and AI tools must not open or write the submission. So the manifest, the
pull request and its description are yours to write. What is ready in this
repository:

- The ID `io.github.Goddv.Heion`, its desktop file, icons and
  [AppStream metadata](../assets/linux/io.github.Goddv.Heion.metainfo.xml),
  which name the newest release and validate with `appstreamcli`.
- Settings › About & Updates hands updates to Flathub when `HEION_UPDATES` is not
  `github`. Only the GitHub bundle's manifest sets it, so a Flathub manifest
  should not.
- The permissions the GitHub bundle uses, in
  `scripts/flatpak/io.github.Goddv.Heion.yml`, show what Heion needs.

What Flathub's rules ask of the build:

- An app with public source is built entirely from source, offline, on
  Flathub's builders. No prebuilt Heion binary can go in the submission.
- Include both Servo revisions, the applicable patches, Stylo, surfman and
  the locked crates. Read the selected build’s `servo-revisions.txt` and
  `Heion-Cargo.lock` as described in [Servo](SERVO.md#build-from-a-recorded-revision).
- A stable, non-nightly release.
- No other Flatpak of Heion published outside Flathub by its author, so the
  `.flatpak` on GitHub releases should stop once Flathub has it.

See Flathub's [requirements](https://docs.flathub.org/docs/for-app-authors/requirements)
and [submission guide](https://docs.flathub.org/docs/for-app-authors/submission).
