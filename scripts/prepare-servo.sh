#!/usr/bin/env bash
# Refresh the managed Servo and Stylo checkouts and apply Heion's patches.
set -euo pipefail
# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

fork=https://github.com/Goddv/servo.git
upstream=https://github.com/servo/servo.git

main_revision() {
    git ls-remote --exit-code "$1" refs/heads/main | cut -f1
}

if [ "${1:-}" = --resolve ]; then
    [ "$#" = 1 ] || die "usage: prepare-servo.sh --resolve"
    upstream_revision="$(main_revision "$upstream")"
    fork_revision="$(main_revision "$fork")"
    printf 'upstream=%s\nfork=%s\n' "$upstream_revision" "$fork_revision"
    exit
fi

mode=latest
if [ "${1:-}" = --pinned ]; then
    mode=pinned
    shift
fi
[ "$#" -le 1 ] || die "usage: prepare-servo.sh [--pinned] [checkout]"
destination="${1:-$(heion_servo_checkout)}"

servo() { git -C "$destination" "$@"; }

if [ ! -e "$destination" ] && [ ! -L "$destination" ]; then
    mkdir -p "$(dirname "$destination")"
    mkdir "$destination"
    git init -q "$destination"
    servo config heion.managed true
fi
[ -d "$destination/.git" ] &&
    [ "$(servo config --local --get heion.managed || true)" = true ] ||
    die "$destination already exists and is not a Heion-managed Servo checkout"

# Only one preparation can change the checkout and its shallow history.
scratch="$destination/.git/heion-prepare.lock"
mkdir "$scratch" || die "Servo preparation is already running for $destination"
scratch="$(cd -- "$scratch" && pwd -P)"
heion_cleanup_on_exit "$scratch"

fetch_revision() {
    local ref="refs/heion/$1" url="$2" revision="$3"
    if [ "$(servo rev-parse --verify -q "$ref" || true)" != "$revision" ]; then
        servo fetch --no-tags --depth=100 "$url" "+$revision:$ref" >&2
    fi
}

merge_resolution=
if [ "$mode" = pinned ]; then
    # A commit of the Heion fork, which carries Heion's engine changes.
    revision="$(cat patches/servo/fork-revision)"
    if ! servo cat-file -e "$revision^{commit}" 2>/dev/null; then
        servo fetch --no-tags --depth=1 "$fork" "$revision" >&2
    fi
    base="$revision"
    source_tree="$revision"
    say "preparing pinned Servo $revision"
else
    base="${HEION_SERVO_UPSTREAM:-$(main_revision "$upstream")}"
    fork_main="${HEION_SERVO_FORK:-$(main_revision "$fork")}"
    [[ "$base" =~ ^[0-9a-f]{40}$ && "$fork_main" =~ ^[0-9a-f]{40}$ ]] ||
        die "expected Git commit IDs for Servo upstream and fork"
    fetch_revision upstream "$upstream" "$base"
    if [ "$fork_main" != "$base" ]; then
        fetch_revision fork "$fork" "$fork_main"
        if ! servo merge-base "$base" "$fork_main" >/dev/null &&
            [ "$(servo rev-parse --is-shallow-repository)" = true ]; then
            say "fetching more history to find the Servo fork point"
            servo fetch --no-tags --unshallow "$upstream" "$base" >&2
            if ! servo merge-base "$base" "$fork_main" >/dev/null &&
                [ "$(servo rev-parse --is-shallow-repository)" = true ]; then
                servo fetch --no-tags --unshallow "$fork" "$fork_main" >&2
            fi
        fi
    fi
    say "preparing Servo upstream $base with fork main $fork_main"

    if servo merge-base --is-ancestor "$fork_main" "$base"; then
        source_tree="$base"
    elif servo merge-base --is-ancestor "$base" "$fork_main"; then
        source_tree="$fork_main"
    else
        if ! merge_result="$(servo -c merge.conflictStyle=merge merge-tree --write-tree --name-only refs/heion/upstream refs/heion/fork)"; then
            conflicts="$(printf '%s\n' "$merge_result" | awk 'NR == 1 { next } /^$/ { exit } { print }')"
            if [ "$conflicts" != components/servo/lib.rs ]; then
                printf '%s\n' "$merge_result" >&2
                die "could not merge Servo fork main with upstream main"
            fi
            merge_resolution="$PWD/patches/servo/merge-resolutions/servo-public-exports.patch"
        fi
        source_tree="${merge_result%%$'\n'*}"
    fi
fi

# Prepare the patched tree in a separate index. Conflicts leave the checkout
# untouched, and an unchanged tree keeps all source mtimes for Cargo.
patched_tree="$(
    export GIT_INDEX_FILE="$scratch/index"
    servo read-tree "$source_tree"
    if [ -n "$merge_resolution" ]; then
        servo apply --cached "$merge_resolution" >&2 || die "could not resolve Servo public exports"
        if servo show :components/servo/lib.rs | grep -E '^(<<<<<<<|=======|>>>>>>>)' >&2; then
            die "unresolved conflict in Servo public exports"
        fi
        note "resolved overlapping Servo tooltip and download exports"
    fi
    # Engine changes live on the fork; a patch here is one not yet moved there.
    for patch in "$PWD"/patches/servo/*.patch; do
        [ -e "$patch" ] || continue
        if servo apply --cached --reverse --check "$patch" 2>/dev/null; then
            note "already applied: ${patch##*/}"
        elif servo apply --cached --check "$patch" 2>/dev/null; then
            servo apply --cached "$patch"
        else
            servo apply --cached --3way "$patch" >&2 || die "could not apply ${patch##*/}"
        fi
    done
    servo write-tree
)"
servo diff --quiet || die "remove local edits from the managed Servo checkout"
old_tree="$(servo write-tree)"
if [ "$old_tree" != "$patched_tree" ]; then
    servo read-tree -m -u "$old_tree" "$patched_tree"
fi
servo update-ref --no-deref HEAD "$base"
servo config heion.forkRevision "${fork_main:-$base}"

# Stylo comes from Git at the revision Servo pins. Keep a patched copy beside the
# Servo checkout; Cargo's [patch] for it lives in .cargo/config.toml and
# heion_cargo, because only the workspace root's patches take effect.
stylo_url=https://github.com/servo/stylo
stylo_destination="$destination-stylo"
stylo_revision="$(servo show "$patched_tree:Cargo.toml" |
    sed -n 's|^stylo = { git = "'"$stylo_url"'", rev = "\([0-9a-f]\{40\}\)".*|\1|p')"
[[ "$stylo_revision" =~ ^[0-9a-f]{40}$ ]] || die "could not find the Stylo revision Servo pins"

stylo() { git -C "$stylo_destination" "$@"; }
if [ ! -e "$stylo_destination" ] && [ ! -L "$stylo_destination" ]; then
    mkdir "$stylo_destination"
    git init -q "$stylo_destination"
    stylo config heion.managed true
fi
[ -d "$stylo_destination/.git" ] &&
    [ "$(stylo config --local --get heion.managed || true)" = true ] ||
    die "$stylo_destination already exists and is not a Heion-managed Stylo checkout"
if ! stylo cat-file -e "$stylo_revision^{commit}" 2>/dev/null; then
    stylo fetch --no-tags --depth=1 "$stylo_url" "$stylo_revision" >&2
fi
say "preparing Stylo $stylo_revision"
# Build the patched tree in a separate index, as for Servo above.
stylo_scratch() { GIT_INDEX_FILE="$scratch/stylo-index" stylo "$@"; }
stylo_scratch read-tree "$stylo_revision"
for patch in "$PWD"/patches/stylo/*.patch; do
    [ -e "$patch" ] || continue
    if stylo_scratch apply --cached --reverse --check "$patch" 2>/dev/null; then
        note "already applied: ${patch##*/}"
    else
        stylo_scratch apply --cached "$patch" >&2 || die "could not apply ${patch##*/}"
    fi
done
patched_stylo_tree="$(stylo_scratch write-tree)"
stylo diff --quiet || die "remove local edits from the managed Stylo checkout"
old_stylo_tree="$(stylo write-tree)"
if [ "$old_stylo_tree" != "$patched_stylo_tree" ]; then
    stylo read-tree -m -u "$old_stylo_tree" "$patched_stylo_tree"
fi
stylo update-ref --no-deref HEAD "$stylo_revision"

printf '%s\n' "$(cd -- "$destination" && pwd -P)"
