#!/usr/bin/env bash
# Start a Linux package in Xvfb, on a local HTML page, and check it opens
# its window and stays up.
#
#   ./scripts/smoke-linux-package.sh <executable> [launcher options...]
#
# A launcher may use HEION_SMOKE_DIR and HEION_SMOKE_URL to expose the fixture
# to a sandbox. No public site or real browser profile is needed.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

[ "$#" -gt 0 ] || die "pass an AppImage, Flatpak launcher or binary"
need xvfb-run xdotool timeout
WORK="$(mktemp -d)"
heion_cleanup_on_exit "$WORK"
export HEION_SMOKE_DIR="$WORK/page"
export HEION_SMOKE_URL="file://$HEION_SMOKE_DIR/test.html"
export XDG_CONFIG_HOME="$WORK/config"
export LIBGL_ALWAYS_SOFTWARE=1
mkdir -p "$HEION_SMOKE_DIR" "$XDG_CONFIG_HOME"
cat > "$HEION_SMOKE_DIR/test.html" <<'HTML'
<!doctype html><meta charset="utf-8"><title>Heion package smoke test</title>
<p>Servo loaded the packaged browser.</p>
HTML

# Variables here are expanded by the shell running under Xvfb.
# shellcheck disable=SC2016
timeout --kill-after=5s 90s xvfb-run -a -s '-screen 0 1280x800x24 +extension GLX' bash -euc '
    "$@" "$HEION_SMOKE_URL" &
    app_pid=$!
    trap '\''kill "$app_pid" 2>/dev/null || true; wait "$app_pid" 2>/dev/null || true'\'' EXIT
    # Match the fixture itself. The separator before the application name
    # can be misencoded in the legacy X11 WM_NAME property.
    page_visible() {
        xdotool search --onlyvisible --name "^Heion package smoke test( |$)" >/dev/null
    }
    for attempt in {1..60}; do
        if page_visible; then
            sleep 10
            kill -0 "$app_pid"
            page_visible || { echo "The test page closed during startup" >&2; exit 1; }
            echo "Packaged Heion opened its window and kept running"
            exit 0
        fi
        if ! kill -0 "$app_pid" 2>/dev/null; then
            wait "$app_pid" || exit "$?"
            echo "Heion exited before loading the page" >&2
            exit 1
        fi
        sleep 1
    done
    echo "Heion did not show the test page within 60 seconds" >&2
    exit 1
' bash "$@"
