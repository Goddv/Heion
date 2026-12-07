#!/usr/bin/env bash
# Build a single-file Heion Flatpak for the native Linux architecture.
#
#   ./scripts/build-flatpak.sh [--profile <name>] [--features <list>]
#                              [--output <dir>] [--binary <existing ELF>]
#
# Requires Flatpak, flatpak-builder and the Flathub remote. CI reuses the
# AppImage build's unmodified ELF. Build or supply a binary whose required
# sonames and symbol versions are available in the GNOME runtime.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

PROFILE=release
FEATURES=""
BINARY=""
OUTPUT="$(heion_target_dir)/linux"

while [ $# -gt 0 ]; do
    case "$1" in
        --profile) PROFILE="${2:?--profile needs a value}"; shift 2 ;;
        --features) FEATURES="${2:?--features needs a value}"; shift 2 ;;
        --binary) BINARY="${2:?--binary needs a value}"; shift 2 ;;
        --output) OUTPUT="${2:?--output needs a value}"; shift 2 ;;
        -h|--help) heion_usage; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

[ "$(uname -s)" = Linux ] || die "Flatpaks are built on Linux"
need flatpak flatpak-builder
ARCH="$(flatpak --default-arch)"
VERSION="$(heion_package_version)"
if [ -z "$BINARY" ]; then
    heion_cargo_build "$PROFILE" "$FEATURES" ""
    BINARY="$(heion_binary_path "$PROFILE" "")"
fi
[ -x "$BINARY" ] || die "no executable at $BINARY"

mkdir -p "$OUTPUT"
WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"
heion_stage_tree "$WORK/stage" "$BINARY" /app
mv -- "$WORK/stage/app" "$WORK/app"
APP="$WORK/app"
sed -i "s/^Icon=heion$/Icon=$HEION_APPID/" "$APP/share/applications/$HEION_APPID.desktop"
for icon in "$APP"/share/icons/hicolor/*/apps/heion.*; do
    mv -- "$icon" "${icon%/*}/$HEION_APPID.${icon##*.}"
done
cp "scripts/flatpak/$HEION_APPID.yml" "$WORK/$HEION_APPID.yml"

say "Building Flatpak for $ARCH"
flatpak-builder --user --install-deps-from=flathub --disable-updates \
    --state-dir="$WORK/state" --repo="$WORK/repo" \
    "$WORK/build" "$WORK/$HEION_APPID.yml"

OUT="$OUTPUT/Heion-$VERSION-$ARCH.flatpak"
flatpak build-bundle --arch="$ARCH" \
    --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$WORK/repo" "$OUT" "$HEION_APPID"
heion_sha256 "$OUT" >&2
note "$OUT"
