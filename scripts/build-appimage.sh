#!/usr/bin/env bash
# Build a Heion AppImage.
#
#   ./scripts/build-appimage.sh [--profile <name>] [--features <list>]
#                               [--target <triple>] [--output <dir>]
#                               [--no-build | --binary <path>] [--validate-appstream]
#
# An AppImage is a single executable file that runs on any distribution new
# enough for the glibc it was built against, so build it on the OLDEST
# distribution you intend to support — glibc is backwards compatible and not
# forwards. CI does this in an ubuntu:22.04 container.
#
# What is deliberately NOT bundled:
#
#   The graphics and display stack — libGL, libEGL, libGLdispatch, libglapi,
#   libgbm, libdrm, libX11, libxcb, libwayland-client — because those are
#   coupled to the host's video driver and its compositor. AppImage's own
#   excludelist says so, and the failure mode is not subtle: a bundled
#   libwayland-client against a newer host Mesa makes eglGetDisplay return
#   EGL_BAD_PARAMETER and the browser never draws a frame. linuxdeploy applies
#   that excludelist; the check at the end of this script confirms it did.
#
#   The host's GStreamer. A media build carries its own GStreamer in
#   usr/lib/heion (scripts/build-gstreamer-linux.sh), which finds its plugins
#   through its own scanner and registry (src/media.rs), so the host's
#   libgstreamer must not be bundled beside it. The host's glib, gio and
#   gobject stay the host's: the bundled GStreamer is built against Ubuntu
#   22.04's, the oldest any supported distribution has.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

PROFILE="release"
FEATURES=""
TRIPLE=""
BUILD=1
BUILT=""
VALIDATE_APPSTREAM=0
OUTPUT="$(heion_target_dir)/linux"

while [ $# -gt 0 ]; do
    case "$1" in
        --profile)  PROFILE="${2:?--profile needs a value}"; shift 2 ;;
        --features) FEATURES="${2:?--features needs a value}"; shift 2 ;;
        --target)   TRIPLE="${2:?--target needs a value}"; shift 2 ;;
        --output)   OUTPUT="${2:?--output needs a value}"; shift 2 ;;
        --no-build) BUILD=0; shift ;;
        --binary)   BUILT="${2:?--binary needs a value}"; BUILD=0; shift 2 ;;
        --validate-appstream) VALIDATE_APPSTREAM=1; shift ;;
        -h|--help) heion_usage; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

need file
[ "$(uname -s)" = "Linux" ] || die "AppImages are built on Linux"

# Absolute, before anything is handed to a tool that might not stay in this
# directory. linuxdeploy and its appimage plugin are packaged binaries that
# unpack themselves into a temporary directory to run, and a relative
# LDAI_OUTPUT or --runtime-file resolved from wherever they end up is either a
# file written somewhere nobody looks or one that cannot be found at all.
# makensis did exactly this on Windows and cost a release build to notice.
mkdir -p "$OUTPUT"
OUTPUT="$(CDPATH='' cd -- "$OUTPUT" && pwd)"

VERSION="$(heion_package_version)"
ARCH="$(heion_appimage_arch "${TRIPLE%%-*}")"
SOURCE_DATE_EPOCH="$(heion_source_date_epoch)"
export SOURCE_DATE_EPOCH

# appimagetool and linuxdeploy are themselves AppImages, and an AppImage needs
# FUSE to mount itself. Containers almost never have it. This makes them
# unpack into a temp directory and exec from there instead, which is the
# documented answer and costs a second.
export APPIMAGE_EXTRACT_AND_RUN=1
# linuxdeploy copies a copyright file for every library it bundles, which it
# looks up with dpkg-query. Harmless where dpkg exists and noisy where it does
# not, and none of it ends up mattering to a user.
export DISABLE_COPYRIGHT_FILES_DEPLOYMENT=1

# Neither linuxdeploy nor its appimage plugin publishes anything but a rolling
# `continuous` tag, so that is what gets downloaded. Override to pin.
LINUXDEPLOY_TAG="${HEION_LINUXDEPLOY_TAG:-continuous}"
RUNTIME_TAG="${HEION_APPIMAGE_RUNTIME_TAG:-continuous}"
TOOLS="${HEION_APPIMAGE_TOOLS:-$(heion_target_dir)/appimage-tools}"
mkdir -p "$TOOLS"
TOOLS="$(CDPATH='' cd -- "$TOOLS" && pwd)"

fetch() {
    local url="$1" dest="$2"
    if [ -s "$dest" ]; then
        note "cached $(basename -- "$dest")"
        return 0
    fi
    note "fetching $url"
    # --retry, because a network flake three hours into a release build is the
    # most expensive kind.
    curl --fail --location --silent --show-error \
         --retry 5 --retry-delay 2 --retry-all-errors \
         -o "$dest.part" "$url"
    mv -- "$dest.part" "$dest"
}

say "tools"
LINUXDEPLOY="$TOOLS/linuxdeploy-$ARCH.AppImage"
PLUGIN="$TOOLS/linuxdeploy-plugin-appimage-$ARCH.AppImage"
RUNTIME="$TOOLS/runtime-$ARCH"
fetch "https://github.com/linuxdeploy/linuxdeploy/releases/download/$LINUXDEPLOY_TAG/linuxdeploy-$ARCH.AppImage" "$LINUXDEPLOY"
fetch "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/$LINUXDEPLOY_TAG/linuxdeploy-plugin-appimage-$ARCH.AppImage" "$PLUGIN"
# Pinning the runtime file keeps appimagetool from reaching out to github in
# the middle of the build, and makes the output reproducible.
fetch "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_TAG/runtime-$ARCH" "$RUNTIME"
chmod +x "$LINUXDEPLOY" "$PLUGIN"

if [ "$BUILD" = 1 ]; then
    heion_cargo_build "$PROFILE" "$FEATURES" "$TRIPLE"
fi
BUILT="${BUILT:-$(heion_binary_path "$PROFILE" "$TRIPLE")}"
[ -x "$BUILT" ] || die "no binary at $BUILT"

# ── AppDir ────────────────────────────────────────────────────────────────
WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"
APPDIR="$WORK/AppDir"
heion_stage_tree "$APPDIR" "$BUILT"

# appimagetool finds AppStream metadata by taking the desktop file's name and
# replacing .desktop with .appdata.xml — a `.metainfo.xml` is invisible to it.
# Both names are installed so the file is found by the AppImage tooling and by
# anything following the current freedesktop convention.
cp "$APPDIR/usr/share/metainfo/io.github.Goddv.Heion.metainfo.xml" \
   "$APPDIR/usr/share/metainfo/io.github.Goddv.Heion.appdata.xml"

# Keep GStreamer and GLib on the same side of the bundle as the host plugins
# and GStreamer scanner. linuxdeploy otherwise bundles their older core
# libraries while the host's plugins still load dynamically.
#
# The same goes for everything a host plugin can reach: PulseAudio and the
# codec libraries under it, and the system's own libraries. A bundled copy
# from the build host loads first and shadows the host's newer one, so on
# Fedora the host's libav plugin, which brings H.264 and AAC, failed to load:
# its libopenmpt needs a newer libmpg123 than Ubuntu 24.04's. Every desktop
# that runs Heion has these.
HOST_LIBRARIES=(
    'libpulse.so*' 'libpulse-simple.so*' 'libpulsecommon-*.so' 'libsndfile.so*'
    'libmpg123.so*' 'libmp3lame.so*' 'libFLAC.so*' 'libogg.so*' 'libvorbis*.so*'
    'libopus.so*' 'libasyncns.so*' 'libasound.so*'
    'libsystemd.so*' 'libdbus-1.so*' 'libgcrypt.so*' 'libgpg-error.so*'
    'libcap.so*' 'libapparmor.so*' 'liblz4.so*' 'liblzma.so*' 'libzstd.so*'
    'libbz2.so*' 'libz.so*'
    # libsrtp loads NSS, which in turn loads its crypto modules at runtime.
    # Mixing the build host's NSS with the user's modules connects ICE but
    # stops SRTP. Keep NSS and NSPR together on the host.
    'libnss3.so' 'libnssutil3.so' 'libnspr4.so' 'libplc4.so' 'libplds4.so'
    # Host GTK plugins need the host's Cairo and PNG symbols.
    'libcairo.so*' 'libpixman-1.so*' 'libpng16.so*'
    'libGL.so*' 'libEGL.so*' 'libGLdispatch.so*' 'libGLX.so*' 'libOpenGL.so*'
    'libglapi.so*' 'libgbm.so*' 'libdrm.so*' 'libvulkan.so*'
    'libX11.so*' 'libX11-xcb.so*' 'libxcb*.so*' 'libwayland-*.so*'
    'libc.so.6' 'libstdc++.so*' 'libgcc_s.so*'
    'libgst*.so*' 'libglib-2.0.so*' 'libgobject-2.0.so*' 'libgmodule-2.0.so*'
    'libgio-2.0.so*' 'libgthread-2.0.so*' 'liborc-0.4.so*' 'libffi.so*'
    'libpcre2-8.so*' 'libunwind.so*' 'libudev.so*' 'libgudev-1.0.so*'
    'libmount.so*' 'libblkid.so*' 'libselinux.so*'
)
EXCLUDES=()
for pattern in "${HOST_LIBRARIES[@]}"; do
    EXCLUDES+=("--exclude-library=$pattern")
done

say "AppDir"
"$LINUXDEPLOY" --appdir "$APPDIR" \
    --executable "$APPDIR/usr/bin/heion" \
    --desktop-file "$APPDIR/usr/share/applications/io.github.Goddv.Heion.desktop" \
    --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/heion.png" \
    --icon-filename heion "${EXCLUDES[@]}"

# linuxdeploy prefers the scalable icon. AppImage file managers also need
# a raster thumbnail at the root, reachable without the host icon theme.
ln -sfn usr/share/icons/hicolor/256x256/apps/heion.png "$APPDIR/heion.png"
ln -sfn heion.png "$APPDIR/.DirIcon"
[ -s "$APPDIR/.DirIcon" ] || die "the AppImage thumbnail is missing"

# Heion's own GStreamer in usr/lib/heion is meant to be there; anywhere else,
# one of these is a host library linuxdeploy should have left alone.
for pattern in "${HOST_LIBRARIES[@]}"; do
    bundled="$(find "$APPDIR" -path "$APPDIR/usr/lib/heion" -prune -o -name "$pattern" -print -quit)"
    [ -z "$bundled" ] || die "host library was bundled: $bundled"
done

# linuxdeploy points every ELF file it finds at usr/lib. Put back the paths
# the bundled GStreamer finds itself by, and keep usr/lib for what it added.
if [ -d "$APPDIR/usr/lib/heion" ]; then
    # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
    heion_set_rpath "$APPDIR/usr/bin/heion" '$ORIGIN/../lib/heion:$ORIGIN/../lib'
    for file in "$APPDIR"/usr/lib/heion/*.so.* "$APPDIR/usr/lib/heion/gst-plugin-scanner"; do
        # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
        heion_set_rpath "$file" '$ORIGIN:$ORIGIN/..'
    done
    for file in "$APPDIR"/usr/lib/heion/gstreamer-1.0/*.so; do
        # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
        heion_set_rpath "$file" '$ORIGIN/..:$ORIGIN/../..'
    done
fi

# ── The AppImage ──────────────────────────────────────────────────────────
say "AppImage"
OUT="$OUTPUT/Heion-$VERSION-$ARCH.AppImage"

# zsync update information, so `AppImageUpdate` and appimaged can offer an
# in-place delta update from the latest GitHub release. The glob has to match
# the .zsync file this run produces, and the .zsync has to be uploaded to the
# release beside the AppImage.
if [ "${HEION_APPIMAGE_UPDATES:-1}" = 1 ]; then
    export LDAI_UPDATE_INFORMATION="gh-releases-zsync|Goddv|Heion|latest|Heion-*-$ARCH.AppImage.zsync"
else
    unset LDAI_UPDATE_INFORMATION
fi
export LDAI_RUNTIME_FILE="$RUNTIME"
LDAI_OUTPUT="$WORK/${OUT##*/}"
export LDAI_OUTPUT
export LDAI_VERBOSE=1
export VERSION
export ARCH
# AppStream validation is done on every pull request by check.yml, where a
# failure costs seconds. Doing it again here would let an appstreamcli version
# difference fail a release build that has already spent three hours compiling
# the engine.
[ "$VALIDATE_APPSTREAM" = 1 ] || export LDAI_NO_APPSTREAM=1

# zsyncmake writes to the current directory. Use the temporary directory so
# a repeated build cannot pick up an unrelated or stale file in the checkout.
(cd "$WORK" && "$PLUGIN" --appdir "$APPDIR")

[ -s "$LDAI_OUTPUT" ] || die "the appimage plugin produced no file at $LDAI_OUTPUT"
mv -f -- "$LDAI_OUTPUT" "$OUT"
if [ "${HEION_APPIMAGE_UPDATES:-1}" = 1 ]; then
    ZSYNC="$(basename -- "$OUT").zsync"
    [ -s "$WORK/$ZSYNC" ] || die "the appimage plugin produced no $ZSYNC"
    mv -f -- "$WORK/$ZSYNC" "$OUTPUT/$ZSYNC"
    note "$OUTPUT/$ZSYNC"
fi
chmod +x "$OUT"
heion_sha256 "$OUT" >&2
note "$OUT"
ls -la "$OUTPUT"
