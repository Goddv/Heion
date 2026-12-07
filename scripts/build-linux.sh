#!/usr/bin/env bash
# Build Heion for Linux on a Linux machine, from nothing:
#
#   curl -fsSL https://raw.githubusercontent.com/Goddv/Heion/heion/linux/scripts/build-linux.sh | bash
#
# or, inside a checkout, ./scripts/build-linux.sh. It installs the system
# packages (Fedora's dnf or Debian and Ubuntu's apt), installs Rust through
# rustup if there is none, clones or fast-forwards Heion, prepares the patched
# Servo fork beside it, and builds target/release/heion: the same egui
# interface as the Mac, running as a native Wayland client (X11 where there is
# no Wayland), with the desktop's own file chooser, theme, accent, font,
# notifications and keyring.
#
# Environment
#   HEION_DIR      where Heion is cloned when run through curl, default ~/Heion
#   HEION_BRANCH   branch to clone, default heion/linux (it tracks main)
#   HEION_FEATURES extra cargo features, comma separated: media plays audio
#                  and video through the system's GStreamer; media-source
#                  adds Media Source Extensions, building GStreamer 1.28 for
#                  Heion first (scripts/build-gstreamer-linux.sh)
#   HEION_RUN=1    start Heion when the build finishes
#   HEION_SERVO_UPSTREAM, HEION_SERVO_FORK
#                  Servo revisions to build on. Default: the pair this branch
#                  was checked against. Set both to "latest" for both mains.
set -euo pipefail

# ── Through curl: there is no checkout yet. Make one and hand over to it. ──
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]:-$0}")" 2>/dev/null && pwd -P || true)"
if [ -z "$here" ] || [ ! -f "$here/lib/common.sh" ]; then
    dir="${HEION_DIR:-$HOME/Heion}"
    branch="${HEION_BRANCH:-heion/linux}"
    if ! command -v git >/dev/null 2>&1; then
        if command -v dnf >/dev/null 2>&1; then sudo dnf install -y git
        elif command -v apt-get >/dev/null 2>&1; then sudo apt-get update && sudo apt-get install -y git
        else echo "install git first" >&2; exit 1
        fi
    fi
    if [ -d "$dir/.git" ]; then
        git -C "$dir" fetch origin "$branch"
        git -C "$dir" checkout "$branch"
        if ! git -C "$dir" merge --ff-only "origin/$branch"; then
            # The branch was rewritten upstream. A clone this script made has
            # nothing of its own, so follow it; one with changes is left alone.
            if [ -z "$(git -C "$dir" status --porcelain)" ] &&
                [ -z "$(git -C "$dir" log --oneline "origin/$branch..HEAD" --author="$(git -C "$dir" config user.email || echo none)")" ]; then
                git -C "$dir" reset --hard "origin/$branch"
            else
                echo "$dir has changes of its own; update it by hand" >&2
                exit 1
            fi
        fi
    else
        git clone --branch "$branch" https://github.com/Goddv/Heion.git "$dir"
    fi
    # stdin is the pipe curl writes this script into; give the real script
    # the terminal when there is one, so sudo can ask for a password.
    if (exec </dev/tty) 2>/dev/null; then
        exec bash "$dir/scripts/build-linux.sh" "$@" </dev/tty
    fi
    exec bash "$dir/scripts/build-linux.sh" "$@"
fi

# shellcheck source=scripts/lib/common.sh
. "$here/lib/common.sh"
cd "$(heion_repo_root)"

[ "$(uname -s)" = Linux ] || die "this builds Heion for Linux; run it on Linux"

# The pair of Servo revisions this branch was checked against. prepare-
# servo.sh otherwise takes the newest of both, which can move the engine API
# under the frontend between one run and the next.
: "${HEION_SERVO_UPSTREAM:=73ddfed28c42e47a67de7e116ea3dbda8cb508d4}"
: "${HEION_SERVO_FORK:=a070edb5a332d5a6764c7ecbfbdc2e5c166733a9}"
[ "$HEION_SERVO_UPSTREAM" = latest ] && unset HEION_SERVO_UPSTREAM
[ "$HEION_SERVO_FORK" = latest ] && unset HEION_SERVO_FORK
export HEION_SERVO_UPSTREAM HEION_SERVO_FORK

checkout="$(heion_servo_checkout)"
say "preparing Servo in $checkout"
scripts/prepare-servo.sh "$checkout" >/dev/null
export HEION_SERVO_CHECKOUT="$checkout"

# ── System packages: Servo's own list, then what Heion adds ───────────────
packages="$checkout/python/servo/platform/linux_packages"
# Only what is missing is installed, so a rebuild on a machine that already
# has everything does not stop to ask sudo for a password.
if command -v dnf >/dev/null 2>&1; then
    # shellcheck disable=SC2046
    missing=$(rpm -q $(cat "$packages/dnf/dnf_base.txt") \
        protobuf-compiler fontconfig libsecret xdg-desktop-portal \
        git python3 curl | sed -n 's/^package \(.*\) is not installed$/\1/p')
    # Servo's list names a few packages a given Fedora release does not
    # carry, and none of those are needed to build: they stay missing, so
    # only ask for the ones the repositories have.
    # shellcheck disable=SC2086
    if [ -n "$missing" ] && [ -n "$(dnf -q repoquery --available $missing 2>/dev/null)" ]; then
        say "installing packages with dnf"
        # shellcheck disable=SC2086
        sudo dnf install -y --skip-unavailable $missing
    fi
elif command -v apt-get >/dev/null 2>&1; then
    missing=
    # shellcheck disable=SC2046
    for package in $(cat "$packages/apt/apt_common.txt") \
        protobuf-compiler fontconfig libsecret-tools xdg-desktop-portal \
        git python3 curl; do
        dpkg -s "$package" >/dev/null 2>&1 || missing="$missing $package"
    done
    if [ -n "$missing" ]; then
        say "installing packages with apt"
        sudo apt-get update
        # shellcheck disable=SC2086
        sudo apt-get install -y $missing
    fi
else
    warn "neither dnf nor apt: install Servo's build dependencies and protoc yourself"
fi

# ── Rust: rustup reads rust-toolchain.toml and fetches the pinned compiler ─
if ! command -v rustup >/dev/null 2>&1; then
    say "installing Rust with rustup"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# ── Media Source Extensions: GStreamer 1.28, built for Heion ──────────────
gstreamer=""
case ",${HEION_FEATURES:-}," in
    *,media-source,*)
        if command -v dnf >/dev/null 2>&1; then
            sudo dnf install -y --skip-unavailable python3 ninja-build flex bison \
                orc-devel orc-compiler alsa-lib-devel pulseaudio-libs-devel opus-devel \
                libvorbis-devel libogg-devel libtheora-devel libvpx-devel libX11-devel \
                libXv-devel wayland-protocols-devel mesa-libEGL-devel mesa-libGLES-devel \
                mesa-libgbm-devel libdrm-devel zlib-devel bzip2-devel patchelf
        elif command -v apt-get >/dev/null 2>&1; then
            sudo apt-get install -y python3-venv ninja-build flex bison liborc-0.4-dev \
                liborc-0.4-dev-bin libasound2-dev libpulse-dev libopus-dev libvorbis-dev \
                libogg-dev libtheora-dev libvpx-dev libx11-xcb-dev libxv-dev \
                wayland-protocols libegl-dev libgles-dev libgbm-dev libdrm-dev \
                zlib1g-dev libbz2-dev patchelf
        fi
        gstreamer="$(scripts/build-gstreamer-linux.sh)"
        export PKG_CONFIG_PATH="$gstreamer/lib/pkgconfig"
        ;;
esac

say "building Heion${HEION_FEATURES:+ ($HEION_FEATURES)}"
if [ -n "${HEION_FEATURES:-}" ]; then
    heion_cargo build --release --features "$HEION_FEATURES"
else
    heion_cargo build --release
fi

binary="$(heion_binary_path release "")"
if [ -n "$gstreamer" ]; then
    heion_gstreamer_runtime "$gstreamer" "$(dirname -- "$binary")/lib/heion"
    # shellcheck disable=SC2016 # $ORIGIN is for the loader, not the shell
    heion_set_rpath "$binary" '$ORIGIN/lib/heion'
fi
say "built $binary"
note "run it with: $binary"
note "under X11 instead of Wayland: env -u WAYLAND_DISPLAY $binary"
if [ "${HEION_RUN:-0}" = 1 ]; then
    exec "$binary"
fi
