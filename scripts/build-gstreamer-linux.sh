#!/usr/bin/env bash
# Build the GStreamer that Linux packages of Heion carry inside them.
#
#   ./scripts/build-gstreamer-linux.sh [prefix]
#
# Media Source Extensions need GStreamer 1.26 or newer and Heion's patch to
# its MSE library, and the distributions the Linux packages support, from
# Ubuntu 22.04 on, ship older ones. So the packages bring their own: GStreamer
# 1.28.10 core, base, good and bad, built here with only the plugins Servo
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

VERSION_GST=1.28.10
PREFIX="${1:-${CARGO_TARGET_DIR:-$PWD/target}/gstreamer-linux}"
PATCH="$PWD/patches/gstreamer/$VERSION_GST-media-source.patch"
MODULES=(gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad)
# webrtcbin needs libnice >= 0.1.23, newer than Ubuntu 22.04 and 24.04.
VERSION_NICE=0.1.23
SHA256_NICE=618fc4e8de393b719b1641c1d8eec01826d4d39d15ade92679d221c7f5e4e70d
VERSION_ORC=0.4.44
SHA256_ORC=4aeb97aea2b58224029dc2b23d7d064cfa990cb4fb8c4da440bcbe9c95bc5d2d
declare -A SHA256=(
    [gstreamer]=041320e1889a998af84084546dbc4028d977727c4b9e247e67b6716dc0e597f8
    [gst-plugins-base]=b8794b37bf24ab961444a32e4584d80718ef46f6172b5894a1cff472703520ab
    [gst-plugins-good]=1d5b4eadb355abebc73007431040802697331f50800b301369dcdbe1435ecd80
    [gst-plugins-bad]=d1f977b31a955f2e4056bf76e4140aedb6514dd4ac6cf827677053b6778b37ae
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
)
# shellcheck disable=SC2034 # read through ${!options} below
OPTIONS_gstreamer=(
    -Dintrospection=disabled
    -Dtools=enabled -Dgst_debug=true
    -Dcheck=disabled -Dbenchmarks=disabled -Dptp-helper=disabled
    -Dlibunwind=disabled -Dlibdw=disabled -Dbash-completion=disabled
)
# Servo's plugin list (components/servo/gstreamer_plugin_lists), plus the
# elements playbin and the sinks it picks need on Linux, less gst-libav.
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
    -Dv4l2=enabled -Dvideofilter=enabled -Dwavparse=enabled -Dvpx=enabled -Dpulse=enabled
    -Dorc=enabled
)
# shellcheck disable=SC2034 # read through ${!options} below
OPTIONS_gst_plugins_bad=(
    -Dintrospection=disabled
    -Dmse=enabled -Daudiobuffersplit=enabled -Did3tag=enabled -Dproxy=enabled
    -Dopus=enabled -Dvideoparsers=enabled -Dorc=enabled
    -Dwebrtc=enabled -Ddtls=enabled -Dsrtp=enabled -Dsctp=enabled
    -Dsctp-internal-usrsctp=enabled
)

# Every input that changes what lands in the prefix.
fingerprint="$(
    {
        sha256sum "$0" "$PATCH"
        for module in "${MODULES[@]}"; do printf '%s %s\n' "$module" "${SHA256[$module]}"; done
        printf 'orc %s\n' "$SHA256_ORC"
        printf 'libnice %s\n' "$SHA256_NICE"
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
[ "$(pkg-config --modversion orc-0.4)" = "$VERSION_ORC" ] ||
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

# libnice builds its ICE plugin against the new GStreamer core. The WebRTC
# plugin in gst-plugins-bad then links back to this same libnice.
build_libnice() {
    local archive="$DOWNLOADS/libnice-$VERSION_NICE.tar.gz"
    if [ ! -f "$archive" ]; then
        say "downloading libnice $VERSION_NICE"
        curl -fLsS --retry 5 --retry-all-errors -o "$archive.part" \
            "https://libnice.freedesktop.org/releases/libnice-$VERSION_NICE.tar.gz"
        mv "$archive.part" "$archive"
    fi
    printf '%s  %s\n' "$SHA256_NICE" "$archive" | sha256sum -c --quiet - ||
        die "$archive does not match its checksum"
    tar -xzf "$archive" -C "$SCRATCH"
    say "building libnice $VERSION_NICE"
    "$MESON" setup "$SCRATCH/build-nice" "$SCRATCH/libnice-$VERSION_NICE" \
        "${COMMON[@]}" -Dgstreamer=enabled -Dcrypto-library=openssl >&2
    ninja -C "$SCRATCH/build-nice" >&2
    "$MESON" install -C "$SCRATCH/build-nice" --quiet >&2
}

for module in "${MODULES[@]}"; do
    if [ "$module" = gst-plugins-bad ]; then build_libnice; fi
    say "building $module $VERSION_GST"
    options="OPTIONS_${module//-/_}[@]"
    "$MESON" setup "$SCRATCH/build-$module" "$SCRATCH/$module-$VERSION_GST" \
        "${COMMON[@]}" -Ddoc=disabled -Dnls=disabled "${!options}" >&2
    ninja -C "$SCRATCH/build-$module" >&2
    "$MESON" install -C "$SCRATCH/build-$module" --quiet >&2
done

# What a package carries: the libraries, the plugins and the scanner. Headers,
# pkg-config files and tools stay in the prefix for building against.
[ "$(pkg-config --modversion gstreamer-mse-1.0)" = "$VERSION_GST" ] ||
    die "the prefix has no GStreamer MSE $VERSION_GST"
# Check factory availability without opening a camera or microphone. Synthetic
# calls use the converters and transports but never exercise the native sources.
CALL_ELEMENTS=(
    v4l2src pulsesrc alsasrc videotestsrc audiotestsrc appsrc appsink
    videoconvert videoscale videorate audioconvert audioresample audiobuffersplit volume
    vp8enc vp8dec opusenc opusdec rtpopuspay rtpopusdepay rtpvp8pay rtpvp8depay
    rtpbin webrtcbin nicesrc nicesink dtlssrtpenc dtlssrtpdec srtpenc srtpdec sctpenc sctpdec
)
for element in "${CALL_ELEMENTS[@]}"; do
    GST_PLUGIN_SYSTEM_PATH_1_0="$PREFIX/lib/gstreamer-1.0" GST_PLUGIN_PATH_1_0="" \
        GST_REGISTRY_1_0="$SCRATCH/registry.bin" "$PREFIX/bin/gst-inspect-1.0" --exists "$element" ||
        die "the GStreamer prefix cannot load $element"
done
printf '%s\n' "$fingerprint" > "$PREFIX/.heion-inputs"
note "GStreamer $VERSION_GST built in $PREFIX"
printf '%s\n' "$PREFIX"
