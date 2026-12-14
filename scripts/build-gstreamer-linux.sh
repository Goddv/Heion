#!/usr/bin/env bash
# Build the GStreamer that Linux packages of Heion carry inside them.
#
#   ./scripts/build-gstreamer-linux.sh [prefix]
#
# Media Source Extensions need GStreamer 1.26 or newer and Heion's patch to
# its MSE library, and the distributions the Linux packages support, from
# Ubuntu 22.04 on, ship older ones. So the packages bring their own: GStreamer
# 1.28.9 core, base, good and bad, built here with only the plugins Servo
# plays media through, with the MSE patch applied, into a prefix that
# package-linux.sh copies to lib/heion beside the binary. GStreamer 1.28 needs
# Orc 0.4.34 or newer and Ubuntu 22.04 has 0.4.32, so Orc is built first, into
# the same prefix, and the packages carry it as they already did the system's.
#
# The codecs that need a patent licence (gst-libav's FFmpeg decoders) are not
# built. Heion looks for them in the system's own GStreamer plugin directory,
# where the distribution's gstreamer1.0-libav or RPM Fusion's gstreamer1-libav
# puts them, as the packages' Recommends already ask.
#
# The prefix is kept between runs: a build that finds a prefix made from the
# same inputs prints it and stops. CI caches it the same way.
#
# Prints the prefix on stdout; progress goes to stderr.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

[ "$(uname -s)" = Linux ] || die "this builds GStreamer for Linux; run it on Linux"

VERSION_GST=1.28.9
PREFIX="${1:-${CARGO_TARGET_DIR:-$PWD/target}/gstreamer-linux}"
PATCH="$PWD/patches/gstreamer/$VERSION_GST-media-source.patch"
MODULES=(gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad)
VERSION_ORC=0.4.44
SHA256_ORC=4aeb97aea2b58224029dc2b23d7d064cfa990cb4fb8c4da440bcbe9c95bc5d2d
declare -A SHA256=(
    [gstreamer]=6dbf744f583131a34845cc641e803843766a9ba80ce00378a9043fd6d8d5fb38
    [gst-plugins-base]=c1fda668b520e6aef763c0eb962c032c9fe52bce322e8b00c69b4e9e847bddc1
    [gst-plugins-good]=e518cd97483706a252e95e60312a22d23dec6f5e7673af6f5bde719c3a9ca7f4
    [gst-plugins-bad]=4a4e0b7bf84f868378c48f143a7ac3a98923b488a5b74f1a35ba46bc3c43f6b1
)

# Everything not asked for stays off, so a library that happens to be on the
# build machine cannot pull a plugin, and a dependency, into the packages.
# The rpath lets the linker find each library's GStreamer dependencies in the
# prefix rather than the system's older copies when Heion links against it.
# heion_gstreamer_runtime replaces it with $ORIGIN for the packages.
COMMON=(
    --prefix="$PREFIX" --libdir=lib --buildtype=release -Db_ndebug=if-release
    -Dc_link_args="-Wl,-rpath,$PREFIX/lib"
    -Dauto_features=disabled -Dtests=disabled -Dexamples=disabled
    -Ddoc=disabled -Dnls=disabled
)
# shellcheck disable=SC2034 # read through ${!options} below
OPTIONS_gstreamer=(
    -Dintrospection=disabled
    -Dtools=enabled -Dgst_debug=true
    -Dcheck=disabled -Dbenchmarks=disabled -Dptp-helper=disabled
    -Dlibunwind=disabled -Dlibdw=disabled -Dbash-completion=disabled
)
# Servo's plugin list (components/servo/gstreamer_plugin_lists), plus the
# elements playbin and the sinks it picks need on Linux, less gst-libav (see
# above) and the WebRTC elements: webrtcbin needs a newer libnice than Ubuntu
# 24.04 has, and dtls, srtp and sctp serve only it. The WebRTC library the
# engine links is part of gst-plugins-bad either way.
# shellcheck disable=SC2034,SC2054 # read through ${!options}; meson takes comma lists
OPTIONS_gst_plugins_base=(
    -Dintrospection=disabled
    -Dapp=enabled -Daudioconvert=enabled -Daudiomixer=enabled
    -Daudiorate=enabled -Daudioresample=enabled -Daudiotestsrc=enabled
    -Dcompositor=enabled -Dencoding=enabled -Dgio=enabled
    -Dgio-typefinder=enabled -Doverlaycomposition=enabled -Dpbtypes=enabled
    -Dplayback=enabled -Drawparse=enabled -Dsubparse=enabled
    -Dtypefind=enabled -Dvideoconvertscale=enabled -Dvideorate=enabled
    -Dvideotestsrc=enabled -Dvolume=enabled
    -Dogg=enabled -Dopus=enabled -Dvorbis=enabled -Dtheora=enabled
    -Dalsa=enabled -Dorc=enabled -Dx11=enabled
    -Dgl=enabled -Dgl_api=opengl,gles2 -Dgl_platform=egl,glx
    -Dgl_winsys=x11,wayland,egl
)
# shellcheck disable=SC2034 # read through ${!options} below
OPTIONS_gst_plugins_good=(
    -Daudiofx=enabled -Daudioparsers=enabled -Dautodetect=enabled
    -Ddeinterlace=enabled -Dequalizer=enabled -Did3demux=enabled
    -Dicydemux=enabled -Dinterleave=enabled -Disomp4=enabled -Dlevel=enabled
    -Dmatroska=enabled -Drtp=enabled -Drtpmanager=enabled
    -Dvideofilter=enabled -Dwavparse=enabled -Dvpx=enabled -Dpulse=enabled
    -Dorc=enabled
)
# shellcheck disable=SC2034 # read through ${!options} below
OPTIONS_gst_plugins_bad=(
    -Dintrospection=disabled
    -Dmse=enabled -Daudiobuffersplit=enabled -Did3tag=enabled -Dproxy=enabled
    -Dvideoparsers=enabled -Dorc=enabled
)

# Every input that changes what lands in the prefix.
fingerprint="$(
    {
        sha256sum "$0" "$PATCH"
        for module in "${MODULES[@]}"; do printf '%s %s\n' "$module" "${SHA256[$module]}"; done
        printf 'orc %s\n' "$SHA256_ORC"
        uname -m
        cc --version | head -1
        if [ -r /etc/os-release ]; then grep -E '^(ID|VERSION_ID)=' /etc/os-release; fi
    } | sha256sum | cut -d' ' -f1
)"
if [ -f "$PREFIX/.heion-inputs" ] && [ "$(cat "$PREFIX/.heion-inputs")" = "$fingerprint" ]; then
    note "GStreamer $VERSION_GST already built in $PREFIX"
    printf '%s\n' "$PREFIX"
    exit
fi

# Meson 1.4 or newer, which Ubuntu 24.04 does not have: a private copy.
SCRATCH="$(mktemp -d)"
heion_cleanup_on_exit "$SCRATCH"
MESON=meson
if ! command -v meson >/dev/null 2>&1 ||
    ! printf '1.4\n%s\n' "$(meson --version)" | sort -V -C; then
    say "installing Meson in a private environment"
    python3 -m venv "$SCRATCH/venv"
    "$SCRATCH/venv/bin/pip" install --quiet 'meson==1.9.1' 'ninja==1.13.0'
    MESON="$SCRATCH/venv/bin/meson"
    export PATH="$SCRATCH/venv/bin:$PATH"
fi
command -v ninja >/dev/null 2>&1 || die "install ninja (ninja-build)"

rm -rf "$PREFIX"
mkdir -p "$PREFIX"
export PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig"
export LD_LIBRARY_PATH="$PREFIX/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PATH="$PREFIX/bin:$PATH"

DOWNLOADS="${HEION_GSTREAMER_DOWNLOADS:-${CARGO_TARGET_DIR:-$PWD/target}/gstreamer-downloads}"
mkdir -p "$DOWNLOADS"

archive="$DOWNLOADS/orc-$VERSION_ORC.tar.xz"
if [ ! -f "$archive" ]; then
    say "downloading Orc $VERSION_ORC"
    curl -fLsS --retry 5 --retry-all-errors -o "$archive.part" \
        "https://gstreamer.freedesktop.org/src/orc/orc-$VERSION_ORC.tar.xz"
    mv "$archive.part" "$archive"
fi
printf '%s  %s\n' "$SHA256_ORC" "$archive" | sha256sum -c --quiet - ||
    die "$archive does not match its checksum"
tar -xJf "$archive" -C "$SCRATCH"
say "building Orc $VERSION_ORC"
"$MESON" setup "$SCRATCH/build-orc" "$SCRATCH/orc-$VERSION_ORC" \
    --prefix="$PREFIX" --libdir=lib --buildtype=release -Db_ndebug=if-release \
    -Dorc-test=disabled -Dbenchmarks=disabled -Dexamples=disabled \
    -Dhotdoc=disabled -Dtests=disabled -Dtools=enabled >&2
ninja -C "$SCRATCH/build-orc" >&2
"$MESON" install -C "$SCRATCH/build-orc" --quiet >&2
pkg-config --modversion orc-0.4 | grep -qx "$VERSION_ORC" ||
    die "the prefix has no Orc $VERSION_ORC"

for module in "${MODULES[@]}"; do
    archive="$DOWNLOADS/$module-$VERSION_GST.tar.xz"
    if [ ! -f "$archive" ]; then
        say "downloading $module $VERSION_GST"
        curl -fLsS --retry 5 --retry-all-errors -o "$archive.part" \
            "https://gstreamer.freedesktop.org/src/$module/$module-$VERSION_GST.tar.xz"
        mv "$archive.part" "$archive"
    fi
    printf '%s  %s\n' "${SHA256[$module]}" "$archive" | sha256sum -c --quiet - ||
        die "$archive does not match its checksum"
    tar -xJf "$archive" -C "$SCRATCH"
done

# The patch is written against the monorepo; strip its subproject prefix.
(cd "$SCRATCH/gst-plugins-bad-$VERSION_GST" && patch -p3 --forward --quiet < "$PATCH") ||
    die "could not apply ${PATCH##*/}"

for module in "${MODULES[@]}"; do
    say "building $module $VERSION_GST"
    options="OPTIONS_${module//-/_}[@]"
    "$MESON" setup "$SCRATCH/build-$module" "$SCRATCH/$module-$VERSION_GST" \
        "${COMMON[@]}" "${!options}" >&2
    ninja -C "$SCRATCH/build-$module" >&2
    "$MESON" install -C "$SCRATCH/build-$module" --quiet >&2
done

# What a package carries: the libraries, the plugins and the scanner. Headers,
# pkg-config files and tools stay in the prefix for building against.
pkg-config --modversion gstreamer-mse-1.0 | grep -qx "$VERSION_GST" ||
    die "the prefix has no GStreamer MSE $VERSION_GST"
printf '%s\n' "$fingerprint" > "$PREFIX/.heion-inputs"
note "GStreamer $VERSION_GST built in $PREFIX"
printf '%s\n' "$PREFIX"
