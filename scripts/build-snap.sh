#!/usr/bin/env bash
# Build a Heion snap for the native Linux architecture.
#
#   ./scripts/build-snap.sh --binary <existing ELF> [--output <dir>]
#
# Needs snapcraft, and root: it packs in destructive mode, on the host rather
# than in an LXD or Multipass VM, so the host must be the Ubuntu 24.04 the
# core24 base is made from. Give it a binary built there or on something older.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

BINARY=""
OUTPUT="$(heion_target_dir)/linux"

while [ $# -gt 0 ]; do
    case "$1" in
        --binary) BINARY="${2:?--binary needs a value}"; shift 2 ;;
        --output) OUTPUT="${2:?--output needs a value}"; shift 2 ;;
        -h|--help) heion_usage; exit 0 ;;
        *) die "unknown option: $1" ;;
    esac
done

[ "$(uname -s)" = Linux ] || die "snaps are built on Linux"
need snapcraft
[ -x "$BINARY" ] || die "no executable at ${BINARY:-(none given)}; pass --binary"
mkdir -p "$OUTPUT"
OUTPUT="$(CDPATH='' cd -- "$OUTPUT" && pwd)"
BINARY="$(CDPATH='' cd -- "$(dirname -- "$BINARY")" && pwd)/$(basename -- "$BINARY")"
VERSION="$(heion_package_version)"
ARCH="$(heion_deb_arch)"

WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"
heion_stage_tree "$WORK/stage" "$BINARY"
# Inside a snap the desktop file names its icon by path, under $SNAP.
sed -i "s|^Icon=heion$|Icon=\${SNAP}/usr/share/icons/hicolor/scalable/apps/heion.svg|" \
    "$WORK/stage/usr/share/applications/$HEION_APPID.desktop"
mkdir -p "$WORK/snap"
sed "s/@VERSION@/$VERSION/" scripts/snap/snapcraft.yaml > "$WORK/snap/snapcraft.yaml"

OUT="$OUTPUT/heion_${VERSION}_$ARCH.snap"
say "Building snap for $ARCH"
# snapcraft writes only inside the project tree, so pack there and move it.
(cd "$WORK" && snapcraft pack --destructive-mode --output "$WORK/heion.snap")
mv -- "$WORK/heion.snap" "$OUT"
heion_sha256 "$OUT" >&2
note "$OUT"
