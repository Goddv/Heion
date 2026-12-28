#!/usr/bin/env bash
# Build the macOS fallback and the running Dock's dark icon. Keep the
# in-browser and other platforms' PNGs at their original scale.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"
need sips iconutil
WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"

build_heion_iconset() {
    local source="$1" canvas="$2" artwork="$3" name="$4"
    local iconset="$WORK/$name.iconset" width height size edge spec
    [ -f "$source" ] || die "missing $source"
    width="$(sips -g pixelWidth "$source" | awk '/pixelWidth/ { print $2 }')"
    height="$(sips -g pixelHeight "$source" | awk '/pixelHeight/ { print $2 }')"
    if [ "$width" != "$canvas" ] || [ "$height" != "$canvas" ]; then
        die "$source is ${width}x${height}, expected ${canvas}x${canvas}"
    fi

    # Remove the transparent border of the committed Icon Composer export
    # once. Set the border for each representation independently so small
    # sizes align to whole pixels like the layered macOS icon.
    mkdir -p "$iconset"
    sips -c "$artwork" "$artwork" "$source" --out "$WORK/art.png" >/dev/null
    for spec in 16:14 32:26 64:52 128:104 256:206 512:412 1024:824; do
        size="${spec%:*}"
        edge="${spec#*:}"
        sips -z "$edge" "$edge" "$WORK/art.png" --out "$WORK/tile.png" >/dev/null
        sips -p "$size" "$size" "$WORK/tile.png" --out "$WORK/icon.png" >/dev/null
        case "$size" in
            16|32|128|256|512)
                cp "$WORK/icon.png" "$iconset/icon_${size}x${size}.png" ;;
        esac
        case "$size" in
            32|64|256|512|1024)
                cp "$WORK/icon.png" "$iconset/icon_$((size / 2))x$((size / 2))@2x.png" ;;
        esac
    done
    iconutil -c icns "$iconset" -o "assets/icon/$name.icns"
    say "wrote assets/icon/$name.icns"
}

build_heion_iconset assets/icon/heion-1024.png 1024 928 Heion
build_heion_iconset assets/icon/heion-macos-dark-512.png 512 464 HeionDark
