# shellcheck shell=bash
# Helpers shared by every packaging script. Sourced, never executed.
#
#   . "$(dirname "$0")/lib/common.sh"
#
# Everything here has to work on both GNU userland and the bash 3.2 / BSD
# userland that ships with macOS, because bundle-macos.sh runs on a developer's
# Mac and package-linux.sh runs in a container. No associative arrays, no
# `${var,,}`, no `readarray`, no GNU-only flags outside the Linux-only helpers.

# ── Output ────────────────────────────────────────────────────────────────
# Sent to stderr so a helper that prints a value on stdout can still be used in
# a command substitution while narrating what it is doing.
say()  { printf '==> %s\n' "$*" >&2; }
note() { printf '    %s\n' "$*" >&2; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die()  { printf 'error: %s\n' "$*" >&2; exit 1; }

# Print a script's leading comment block as its usage message: every line after
# the shebang, up to the first that is not a comment. The scripts used to do
# this with `sed -n '2,26p'`, which meant every edit above the cut silently
# moved it — and which spilled `set -euo pipefail` into --help output more than
# once.
heion_usage() {
    # Takes no argument: the caller has already cd'd to the repository root, so
    # a path relative to wherever the user was standing no longer resolves.
    # BASH_SOURCE[1] is the script that called this, and every one of them
    # lives in scripts/.
    awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' \
        "scripts/$(basename -- "${BASH_SOURCE[1]}")"
}

need() {
    for _cmd in "$@"; do
        command -v "$_cmd" >/dev/null 2>&1 || die "$_cmd not found on PATH"
    done
}

# ── The repository ────────────────────────────────────────────────────────
# Every script cds to the repository root first, so paths below are relative to
# it. Resolved from this file's own location rather than $0, so sourcing works
# the same however the caller was invoked.
heion_repo_root() {
    CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd
}

# The version of the Heion binary package.
#
# Parsed out of the [package] section specifically. The old one-line
# `sed -n 's/^version = "\(.*\)"/\1/p' | head -1` took the first `version =` at
# column zero anywhere in the file, which is the right answer today only
# because nothing precedes [package]. Adding a [workspace.package] block — the
# ordinary way to share a version across a workspace — would have silently
# stamped the wrong number onto every package.
heion_version() {
    local version
    version="$(sed -n '/^\[package\]/,/^\[[a-z]/{
        s/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p
    }' Cargo.toml | head -1)"
    [ -n "$version" ] || die "no version in the [package] section of Cargo.toml"
    printf '%s\n' "$version"
}

# The version packages and file names carry: a fourth release component,
# stored in Cargo.toml as build metadata (0.2.6+1), written as 0.2.6.1, as
# the release tag and the Mac's disk images write it. Every packaging system
# orders that after 0.2.6, and it survives a release download URL.
heion_package_version() {
    local version
    version="$(heion_version)"
    printf '%s\n' "${version/+/.}"
}

# One version's section of a notes file: CHANGELOG.md, the full log
# developers read in the GitHub release, or RELEASE_NOTES.md, the plain notes
# people read in Heion and in its update prompts.
heion_notes_section() {
    local version="$1" file="$2" notes
    notes="$(awk -v version="$version" '
        /^## / {
            if (found) exit
            found = ($2 == version)
            next
        }
        found { print }
        END { if (!found) exit 1 }
    ' "$(heion_repo_root)/$file")" ||
        die "add a section for $version to $file before publishing"
    grep -q '[^[:space:]]' <<<"$notes" || die "the $version section of $file is empty"
    printf '%s\n' "$notes"
}

# The full changelog, for the GitHub release.
heion_release_notes() {
    heion_notes_section "$1" CHANGELOG.md
}

# The plain notes, for the signed update feeds people see when updating.
heion_user_notes() {
    # The in-app history styles section headings. Update prompts use plain text.
    heion_notes_section "$1" RELEASE_NOTES.md | sed 's/^### //'
}

# Where cargo puts its output. Honours CARGO_TARGET_DIR, which CI sets on
# Windows to keep paths short.
heion_target_dir() {
    printf '%s\n' "${CARGO_TARGET_DIR:-target}"
}

# Keep the Servo Cargo workspace outside the Heion workspace. Git worktrees
# share the sibling checkout of the main Heion checkout.
heion_servo_checkout() {
    local root common_dir
    root="$(heion_repo_root)"
    if common_dir="$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)"; then
        root="$(dirname "$common_dir")"
    fi
    printf '%s-servo\n' "$root"
}

# The directory a given profile builds into.
#
# Cargo's rule: `dev` and `test` land in debug/, `release` and `bench` land in
# release/, and any custom profile lands in a directory of its own name. The
# old scripts special-cased `dev` and got `test` and `bench` wrong — which
# mattered less than it might have, but a packaging script that looks for a
# binary in the wrong place fails with "no binary at ...", not with anything
# that names the profile.
heion_profile_dir() {
    case "$1" in
        dev|test) printf 'debug\n' ;;
        release|bench) printf 'release\n' ;;
        *) printf '%s\n' "$1" ;;
    esac
}

# The built binary for a profile, and optionally a --target triple.
heion_binary_path() {
    local profile="$1" triple="${2:-}" dir
    dir="$(heion_target_dir)"
    [ -n "$triple" ] && dir="$dir/$triple"
    printf '%s/%s/heion%s\n' "$dir" "$(heion_profile_dir "$profile")" "${3:-}"
}

# ── Building ──────────────────────────────────────────────────────────────
# The crates Servo takes from Stylo's Git repository, and their directories.
# Keep in step with the Stylo [patch] in .cargo/config.toml.
HEION_STYLO_CRATES="selectors:selectors servo_arc:servo_arc stylo:style stylo_atoms:stylo_atoms
stylo_dom:stylo_dom stylo_malloc_size_of:malloc_size_of stylo_static_prefs:stylo_static_prefs
stylo_traits:style_traits"

heion_cargo() {
    if [ -n "${HEION_SERVO_CHECKOUT:-}" ]; then
        local checkout="${HEION_SERVO_CHECKOUT//\\/\\\\}" crate args
        checkout="${checkout//\"/\\\"}"
        args=(--config "patch.crates-io.servo.path=\"$checkout/components/servo\"")
        args+=(--config "patch.crates-io.servo-allocator.path=\"$checkout/components/allocator\"")
        # prepare-servo.sh keeps the patched Stylo beside the Servo checkout.
        for crate in $HEION_STYLO_CRATES; do
            args+=(--config "patch.\"https://github.com/servo/stylo\".${crate%%:*}.path=\"$checkout-stylo/${crate#*:}\"")
        done
        # And the patched surfman beside it.
        args+=(--config "patch.crates-io.surfman.path=\"$checkout-surfman\"")
        cargo "${args[@]}" "$@"
    else
        cargo "$@"
    fi
}

heion_resolve_servo() {
    local checkout="$1" platform="$2"
    shift 2
    heion_cargo metadata --format-version 1 --filter-platform "$platform" "$@" | \
        python3 -c '
import json
import sys
from pathlib import Path

manifest = (Path(sys.argv[1]) / "components/servo/Cargo.toml").resolve()
if not any(p["name"] == "servo" and Path(p["manifest_path"]).resolve() == manifest
           for p in json.load(sys.stdin)["packages"]):
    sys.exit(f"Cargo did not select the patched Servo at {manifest}")
' "$checkout"
}

# Release builds use the shared Cargo.lock. Local builds following Servo can
# opt into updating it when the engine dependency graph changes.
heion_cargo_build() {
    local profile="$1" features="$2" triple="${3:-}"
    local args
    args=(build --profile "$profile")
    [ "${HEION_LOCKED:-1}" = "1" ] && args+=(--locked)
    [ -n "$features" ] && args+=(--features "$features")
    [ -n "$triple" ] && args+=(--target "$triple")
    if [ -n "${HEION_CARGO_ARGS:-}" ]; then
        # Deliberate word splitting: this is a caller-supplied argument list.
        # shellcheck disable=SC2206
        local extra=(${HEION_CARGO_ARGS})
        # bash 3.2 — the /bin/bash on every Mac — treats "${empty[@]}" as an
        # unbound variable under `set -u`, and HEION_CARGO_ARGS=" " splits to
        # exactly that.
        if [ "${#extra[@]}" -gt 0 ]; then
            args+=("${extra[@]}")
        fi
    fi
    say "cargo ${args[*]}"
    heion_cargo "${args[@]}"
}

# Remove a working directory when the script ends, however it ends.
#
# Three traps rather than one on `EXIT INT TERM`: a signal handler runs and then
# execution *resumes* where it was interrupted, so a single combined trap
# deletes the working tree and then lets the rest of the script carry on using
# it. Exiting from the signal handlers is what reaches the EXIT trap, which is
# the one that actually cleans up. 130 and 143 are the conventional statuses
# for SIGINT and SIGTERM.
heion_cleanup_on_exit() {
    HEION_TMPDIR="$1"
    trap 'rm -rf -- "$HEION_TMPDIR"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
}

# ── Reproducibility ───────────────────────────────────────────────────────
# dpkg-deb, rpmbuild, tar and mksquashfs all honour SOURCE_DATE_EPOCH and
# stamp it instead of the wall clock, so two builds of the same commit produce
# byte-identical archives. Derived from the commit itself; falls back to the
# packaging script's own start time outside a git checkout.
heion_source_date_epoch() {
    if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
        printf '%s\n' "$SOURCE_DATE_EPOCH"
    elif git rev-parse --git-dir >/dev/null 2>&1; then
        git log -1 --pretty=%ct
    else
        date +%s
    fi
}

# RFC-2822-ish date for an RPM %changelog entry, in the C locale rpm insists
# on. rpmbuild checks the weekday against the date and fails the build if they
# disagree, which is exactly what a hand-written changelog line drifts into.
heion_rpm_changelog_date() {
    local epoch="$1"
    if date -u -r "$epoch" '+%a %b %d %Y' 2>/dev/null; then :   # BSD
    else LC_ALL=C date -u -d "@$epoch" '+%a %b %d %Y'; fi       # GNU
}

# ── Architecture ──────────────────────────────────────────────────────────
# uname's name for the machine, mapped into each packaging system's own.
# Each of these refuses to guess. dpkg-deb does not validate the Architecture
# field and rpmbuild is not much better, so passing an unrecognised name
# straight through produced a package that built cleanly, exited zero, and
# could not be installed anywhere.
heion_deb_arch() {
    case "${1:-$(uname -m)}" in
        x86_64|amd64) printf 'amd64\n' ;;
        aarch64|arm64) printf 'arm64\n' ;;
        armv7l|armhf) printf 'armhf\n' ;;
        i686|i386) printf 'i386\n' ;;
        *) die "no Debian architecture name for '${1:-$(uname -m)}'" ;;
    esac
}

heion_rpm_arch() {
    case "${1:-$(uname -m)}" in
        x86_64|amd64) printf 'x86_64\n' ;;
        aarch64|arm64) printf 'aarch64\n' ;;
        *) die "no RPM architecture name for '${1:-$(uname -m)}'" ;;
    esac
}

# The name AppImage's runtime is published under, which is uname's spelling.
# Only these two are published for the runtime and for linuxdeploy.
heion_appimage_arch() {
    case "${1:-$(uname -m)}" in
        x86_64|amd64) printf 'x86_64\n' ;;
        aarch64|arm64) printf 'aarch64\n' ;;
        *) die "no AppImage runtime is published for '${1:-$(uname -m)}'" ;;
    esac
}

# ── Metadata every package repeats ────────────────────────────────────────
# Read by the scripts that source this file, not by this file itself.
# shellcheck disable=SC2034
HEION_SUMMARY="A sidebar-first browser built on the Servo engine"
# shellcheck disable=SC2034
HEION_HOMEPAGE="https://github.com/Goddv/Heion"
# shellcheck disable=SC2034
HEION_MAINTAINER="Goddv <habitat.cristal@gmail.com>"
# shellcheck disable=SC2034
HEION_LICENSE="MPL-2.0"
# shellcheck disable=SC2034
HEION_APPID="io.github.Goddv.Heion"
# shellcheck disable=SC2034
HEION_MACOS_BUNDLE_ID="app.heion.browser"
# shellcheck disable=SC2034
HEION_DESCRIPTION="Heion is a browser chrome — sidebar, workspaces, tabs, settings —
wrapped around Servo, the independent web engine written in Rust. There is no
Chromium and no Gecko underneath.

Servo is not yet a complete web engine, so some sites will not work. This is an
experiment rather than a browser to depend on."

# ── Checksums ─────────────────────────────────────────────────────────────
# sha256sum is GNU, shasum is everywhere else. Prints the usual
# "<digest>  <basename>" so the file can be verified from its own directory.
heion_sha256() {
    local file="$1" dir base
    dir="$(dirname -- "$file")"
    base="$(basename -- "$file")"
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "$dir" && sha256sum "$base")
    else
        (cd "$dir" && shasum -a 256 "$base")
    fi
}

# ── The install tree ──────────────────────────────────────────────────────
# One staging tree, laid out exactly as it lands on disk, shared by the .deb,
# the .rpm, the tarball and the AppDir. New formats reuse this rather than
# rebuilding the layout, which is what keeps them from drifting apart.
#
# GNU coreutils only (`install -D`), so Linux packaging only.
#
#   heion_stage_tree <destdir> <binary> [prefix]
heion_stage_tree() {
    local stage="$1" binary="$2" prefix="${3:-/usr}"

    install -Dm755 "$binary" "$stage$prefix/bin/heion"
    # Stripped, because that is what a distribution package is. rpmbuild does
    # it already — brp-strip runs whenever __debug_package is undefined, which
    # `%global debug_package %{nil}` leaves it — so without this the .deb and
    # the .rpm built from one tree disagreed, and lintian said so. There is
    # very little to remove either way: the release profile carries no debug
    # info, so this is a symbol table, not symbols.
    if command -v strip >/dev/null 2>&1; then
        strip --strip-unneeded "$stage$prefix/bin/heion" 2>/dev/null || true
    fi
    install -Dm644 assets/linux/io.github.Goddv.Heion.desktop \
        "$stage$prefix/share/applications/io.github.Goddv.Heion.desktop"
    # Scalable, so there is nothing to resize and no image tooling to depend on.
    install -Dm644 assets/icon/heion-icon-default.svg \
        "$stage$prefix/share/icons/hicolor/scalable/apps/heion.svg"
    # ...but a software centre wants a raster it can show without a renderer,
    # and appimagetool wants one at 256x256. The directory names in hicolor are
    # contractual — every icon cache takes them at their word — so each of
    # these really is the size it says. They are rendered from the same 1024px
    # master by scripts/make-icons.py.
    # 128, 256 and 512 only: hicolor's index.theme stops at 512, so a
    # 1024x1024 directory is one no package owns and no icon cache reads.
    for size in 128 256 512; do
        install -Dm644 "assets/icon/heion-$size.png" \
            "$stage$prefix/share/icons/hicolor/${size}x${size}/apps/heion.png"
    done
    install -Dm644 assets/linux/io.github.Goddv.Heion.metainfo.xml \
        "$stage$prefix/share/metainfo/io.github.Goddv.Heion.metainfo.xml"
    install -Dm644 assets/linux/heion.1 "$stage$prefix/share/man/man1/heion.1"
    gzip -9n -f "$stage$prefix/share/man/man1/heion.1"
    install -Dm644 LICENSE "$stage$prefix/share/licenses/heion/LICENSE"
    install -Dm644 assets/licenses/NotoSansJP-OFL.txt \
        "$stage$prefix/share/licenses/heion/NotoSansJP-OFL.txt"
    install -Dm644 assets/licenses/web-animations-APACHE-2.0.txt \
        "$stage$prefix/share/licenses/heion/web-animations-APACHE-2.0.txt"
    install -Dm644 assets/licenses/Phosphor-MIT.txt \
        "$stage$prefix/share/licenses/heion/Phosphor-MIT.txt"
    # GStreamer, and FFmpeg where it is bundled, are LGPL-2.1-or-later.
    install -Dm644 assets/licenses/LGPL-2.1.txt \
        "$stage$prefix/share/licenses/heion/LGPL-2.1.txt"
    install -Dm644 THIRD_PARTY_NOTICES.md \
        "$stage$prefix/share/licenses/heion/THIRD_PARTY_NOTICES.md"
    # Debian looks for the licence at a different path, and a package without
    # one is a policy violation lintian reports at error level. Same file,
    # both places — the .rpm ignores the second and the .deb ignores the first.
    install -Dm644 LICENSE "$stage$prefix/share/doc/heion/copyright"
    install -Dm644 README.md "$stage$prefix/share/doc/heion/README.md"
    install -Dm644 CHANGELOG.md "$stage$prefix/share/doc/heion/CHANGELOG.md"
    # Debian requires a changelog at this exact name, gzipped, and reports its
    # absence as an error. Same content, spelled the way policy asks.
    install -Dm644 CHANGELOG.md "$stage$prefix/share/doc/heion/changelog"
    gzip -9n -f "$stage$prefix/share/doc/heion/changelog"

    # The GStreamer Heion was built against, when it travels beside the
    # binary (see heion_gstreamer_runtime): lib/heion beside bin/heion, where
    # the binary's rpath and src/media.rs look for it.
    local bundle
    bundle="$(dirname -- "$binary")/lib/heion"
    if [ -d "$bundle" ]; then
        mkdir -p "$stage$prefix/lib/heion"
        cp -a "$bundle/." "$stage$prefix/lib/heion/"
        chmod 755 "$stage$prefix/lib/heion/gst-plugin-scanner"
        chmod 644 "$stage$prefix"/lib/heion/*.so.* "$stage$prefix"/lib/heion/gstreamer-1.0/*.so
        # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
        heion_set_rpath "$stage$prefix/bin/heion" '$ORIGIN/../lib/heion'
    fi
}

# DT_RPATH rather than the DT_RUNPATH patchelf writes by default: RUNPATH
# loses to LD_LIBRARY_PATH, which the snap's GNOME extension sets to a
# directory holding its own, older GStreamer.
heion_set_rpath() {
    need patchelf
    patchelf --force-rpath --set-rpath "$2" "$1"
}

# Turn a prefix from build-gstreamer-linux.sh into what a package carries in
# lib/heion: GStreamer's libraries, its plugins in gstreamer-1.0/, the plugin
# scanner, and the codec libraries whose sonames differ between distributions,
# each with an rpath that finds the others wherever the directory is.
#
#   heion_gstreamer_runtime <prefix> <out>
heion_gstreamer_runtime() {
    local prefix="$1" out="$2" file library
    need patchelf
    rm -rf "$out"
    mkdir -p "$out/gstreamer-1.0"
    # One file per library, under the soname the loader asks for: an upload
    # between CI jobs keeps neither symlinks nor modes.
    cp -L "$prefix"/lib/libgst*.so.0 "$prefix/lib/libnice.so.10" "$out/"
    cp -a "$prefix"/lib/gstreamer-1.0/*.so "$out/gstreamer-1.0/"
    install -m755 "$prefix/libexec/gstreamer-1.0/gst-plugin-scanner" "$out/"

    # The plugins' own dependencies. GLib, the C library, and the graphics
    # and sound stacks are on every desktop at a stable soname and
    # stay the system's; libvpx changes its soname every few releases, and
    # the rest are small enough that carrying them is simpler than asking.
    local bundled='^lib(vpx|opus|ogg|vorbis|vorbisenc|theoradec|theoraenc|srtp2|orc-0\.4)\.so'
    for file in "$out"/*.so.* "$out"/gstreamer-1.0/*.so "$out/gst-plugin-scanner"; do
        LD_LIBRARY_PATH="$out" ldd "$file" | awk '$3 ~ /^\// { print $1, $3 }'
    done | sort -u | while read -r name library; do
        if [[ "$name" =~ $bundled ]] && [ ! -e "$out/$name" ]; then
            cp -L "$library" "$out/$name"
        fi
    done

    for file in "$out"/*.so.* "$out/gst-plugin-scanner"; do
        # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
        heion_set_rpath "$file" '$ORIGIN'
    done
    for file in "$out"/gstreamer-1.0/*.so; do
        # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
        heion_set_rpath "$file" '$ORIGIN/..'
    done
    strip --strip-unneeded "$out"/*.so.* "$out"/gstreamer-1.0/*.so "$out/gst-plugin-scanner" 2>/dev/null || true

    # Every library a plugin needs is now either here or the system's.
    local missing
    missing="$(for file in "$out"/gstreamer-1.0/*.so "$out/gst-plugin-scanner"; do
        ldd "$file" | grep 'not found' || true
    done | sort -u)"
    [ -z "$missing" ] || die "bundled GStreamer is missing libraries:"$'\n'"$missing"
}

# winit opens these X11 libraries at runtime. Both the installed browser and
# the AppImage's Xvfb host need them even when ldd sees no direct link.
# shellcheck disable=SC2034
HEION_DEB_X11=(libx11-xcb1 libxcursor1 libxi6 libxkbcommon-x11-0)

# What Heion shells out to at runtime on Linux, per packaging system.
#
#   zenity      the file chooser for <input type=file>  (src/platform.rs)
#   xdg-open    opening a finished download              (src/downloads.rs)
#   secret-tool storing a password in the keyring        (src/passwords.rs)
#   portal      dark mode, accent, font and file dialogs through xdg-desktop-portal
#   fc-match    the desktop's interface and monospace fonts (fontconfig)
#   wayland, xkbcommon  dlopened by the windowing layer
#
# None of these are linked, so no dependency generator finds them; without them
# the feature silently does nothing, which is the worst way to be missing.
# shellcheck disable=SC2034
HEION_DEB_RECOMMENDS="zenity, xdg-utils, libsecret-tools, hicolor-icon-theme, desktop-file-utils, xdg-desktop-portal, fontconfig, libwayland-client0, libxkbcommon0"
# shellcheck disable=SC2034
HEION_RPM_RECOMMENDS="zenity xdg-utils libsecret hicolor-icon-theme xdg-desktop-portal fontconfig libwayland-client libxkbcommon"

# And the GStreamer plugins, when the build has media in it. These are dlopened
# by name at runtime, so nothing links them and neither dpkg-shlibdeps nor
# rpmbuild can see them: a package built with --features media, installed on a
# machine without them, plays nothing and says nothing about why. The engine's
# own library does get picked up by both generators; only the plugins are
# invisible.
# shellcheck disable=SC2034
HEION_DEB_MEDIA_RECOMMENDS="gstreamer1.0-gl, gstreamer1.0-nice, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad, gstreamer1.0-plugins-ugly, gstreamer1.0-libav"
# Fedora's free repositories only. gstreamer1-libav lives in RPM Fusion, and a
# weak dependency on something no enabled repository provides is skipped in
# silence, which is worse than not asking.
# shellcheck disable=SC2034
HEION_RPM_MEDIA_RECOMMENDS="libnice-gstreamer1 gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugins-ugly-free"
# A package that carries its own GStreamer (heion_gstreamer_runtime) needs only
# the codecs it leaves out: FFmpeg's, through the system's gst-libav. Fedora
# builds that one against ffmpeg-free in its own repositories.
# shellcheck disable=SC2034
HEION_DEB_BUNDLED_MEDIA_RECOMMENDS="gstreamer1.0-libav"
# shellcheck disable=SC2034
HEION_RPM_BUNDLED_MEDIA_RECOMMENDS="gstreamer1-plugin-libav"
