#!/usr/bin/env bash
# Take store screenshots of a Linux package: its new tab page in the light and
# the dark theme, each in a fresh profile, under Xvfb with software GL.
#
#   ./scripts/linux-screenshots.sh <output dir> <executable> [launcher options...]
#
# Writes heion-linux-light.png and heion-linux-dark.png. They show Heion as a
# Linux desktop draws it, for AppStream metadata and store listings, which
# should not show another system's window. Needs no network.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

[ "$#" -gt 1 ] || die "pass an output folder, then an AppImage or binary"
need xvfb-run xdotool import timeout
out="$1"
shift
mkdir -p "$out"
WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"
export LIBGL_ALWAYS_SOFTWARE=1

for theme in Light Dark; do
    file="$(cd "$out" && pwd -P)/heion-linux-$(printf %s "$theme" | tr '[:upper:]' '[:lower:]').png"
    export XDG_CONFIG_HOME="$WORK/$theme/config" XDG_CACHE_HOME="$WORK/$theme/cache"
    mkdir -p "$XDG_CONFIG_HOME/Heion" "$XDG_CACHE_HOME"
    # A fresh session opens the homepage, normally servo.org. Keep this
    # offline and show the same uncluttered New Tab as a new installation.
    printf '{"theme":"%s","homepage":"heion://newtab","seen_setup":true,"new_tab_show_widgets":false}\n' \
        "$theme" > "$XDG_CONFIG_HOME/Heion/settings.json"
    export HEION_SCREENSHOT_PATH="$file"
    # Variables here are expanded by the shell running under Xvfb.
    # shellcheck disable=SC2016
    timeout --kill-after=5s 90s xvfb-run -a -s '-screen 0 1440x900x24 +extension GLX' bash -euc '
        "$@" &
        app_pid=$!
        trap '\''kill "$app_pid" 2>/dev/null || true; wait "$app_pid" 2>/dev/null || true'\'' EXIT
        for attempt in {1..60}; do
            if window="$(xdotool search --onlyvisible --name "(^| )Heion$" | head -n 1)" && [ -n "$window" ]; then
                # Long enough for the new tab page to load and settle.
                sleep 12
                kill -0 "$app_pid"
                import -window "$window" "$HEION_SCREENSHOT_PATH"
                exit 0
            fi
            kill -0 "$app_pid" 2>/dev/null || { echo "Heion exited before showing a window" >&2; exit 1; }
            sleep 1
        done
        echo "Heion did not open a window within 60 seconds" >&2
        exit 1
    ' bash "$@"
    say "wrote $file"
done
