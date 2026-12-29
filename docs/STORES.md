# Linux stores

Heion's Linux packages are built by the Linux workflow and attached to each
GitHub release. This page covers getting them into the stores where people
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
describes Heion in every store. Store screenshots should show Heion on Linux:
each Linux run uploads a `heion-linux-screenshots` artifact with the new tab
page in light and dark, taken by `scripts/linux-screenshots.sh`. Add the ones
you like to `assets/screenshots/` and to the metadata's `<screenshots>`, and
upload them in the Snap Store's listing page.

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

3. Publish the next release on GitHub, or run the Snap Store workflow by hand
   with an existing tag. The first upload may wait for a manual review.
4. `password-manager-service` and `removable-media` are not connected
   automatically. People can connect them with `snap connect`, or you can ask
   for automatic connection in the Snapcraft forum's store-requests category.

## AppImageHub

AppImageHub lists AppImages from a link to their GitHub releases. Its tests
start the newest AppImage on the oldest supported Ubuntu LTS, which is why the
Linux binary and the AppImage are built in Ubuntu 22.04 containers. Releases up
to 0.2.6.5 were built on 24.04 and would fail those tests, so submit after the
next release.

1. Fork [AppImage/appimage.github.io](https://github.com/AppImage/appimage.github.io).
2. Add a file named `data/Heion` with this one line, and nothing else in the
   pull request:

   ```text
   https://github.com/Goddv/Heion
   ```

3. Open the pull request. A bot starts the AppImage and comments with a
   screenshot or an error; a maintainer then reviews it.

Their checklist, as Heion meets it:

- A type 2 AppImage on a public URL, with update information: yes.
- Runs on Ubuntu 22.04 without extra packages: built there.
- Starts with no network and shows a window within 30 seconds: the new tab page.
- English and light by default: it follows the system's language and look.
- A desktop file and AppStream metadata that validate: checked in the Linux
  workflow.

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
- Servo, its Stylo and surfman, and every crate in `Cargo.lock` are sources
  of the manifest, at the revisions in `patches/servo/fork-revision`.
- A stable, non-nightly release.
- No other Flatpak of Heion published outside Flathub by its author, so the
  `.flatpak` on GitHub releases should stop once Flathub has it.

See Flathub's [requirements](https://docs.flathub.org/docs/for-app-authors/requirements)
and [submission guide](https://docs.flathub.org/docs/for-app-authors/submission).
