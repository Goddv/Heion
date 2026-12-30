#!/usr/bin/env bash
# Refresh the managed Servo, Stylo and surfman checkouts and apply Heion's patches.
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

# Merge fork main into upstream main without touching the checkout, printing
# what `git merge-tree --write-tree --name-only` prints: the tree, then any
# conflicted paths, then a blank line. It fails if anything conflicts.
merge_servo_trees() {
    local status=0
    servo -c merge.conflictStyle=merge merge-tree --write-tree --name-only \
        refs/heion/upstream refs/heion/fork 2>/dev/null || status=$?
    # Git before 2.38, as on Ubuntu 22.04, has no --write-tree and answers
    # with its usage (129), so merge in a throwaway worktree instead. Both
    # use the ort strategy, so a clean merge gives the same tree.
    [ "$status" = 129 ] || return "$status"
    local work="$scratch/merge" conflicts tree
    servo worktree add --quiet --detach "$work" refs/heion/upstream >&2
    status=0
    git -C "$work" -c merge.conflictStyle=merge -c user.name=Heion -c user.email=heion@invalid \
        merge --quiet --no-commit --no-ff refs/heion/fork >&2 || status=$?
    conflicts="$(git -C "$work" diff --name-only --diff-filter=U)"
    if [ "$status" != 0 ] && [ -z "$conflicts" ]; then
        die "could not merge Servo fork main with upstream main"
    fi
    # Label the conflict as merge-tree does, for the resolution patches.
    while IFS= read -r path; do
        [ -n "$path" ] || continue
        sed -i.orig 's/^<<<<<<< HEAD$/<<<<<<< refs\/heion\/upstream/' "$work/$path"
        rm -f "$work/$path.orig"
    done <<<"$conflicts"
    git -C "$work" add --all
    tree="$(git -C "$work" write-tree)"
    servo worktree remove --force "$work"
    printf '%s\n' "$tree"
    [ -z "$conflicts" ] || printf '%s\n' "$conflicts"
    printf '\n'
    [ -z "$conflicts" ]
}

fetch_revision() {
    local ref="refs/heion/$1" url="$2" revision="$3"
    if [ "$(servo rev-parse --verify -q "$ref" || true)" != "$revision" ]; then
        servo fetch --no-tags --depth=100 "$url" "+$revision:$ref" >&2
    fi
}

resolve_servo_conflict() {
    local conflict="$1" resolution
    case "$conflict" in
        components/servo/lib.rs) resolution=servo-public-exports ;;
        components/net/http_loader.rs) resolution=http-loader ;;
        components/script/dom/globalscope/globalscope.rs) resolution=global-storage ;;
        components/script/scripting/script_execution.rs) resolution=script-execution ;;
        components/storage/indexeddb/engines/sqlite.rs) resolution=indexeddb-sqlite ;;
        *) die "unhandled Servo merge conflict in $conflict" ;;
    esac
    servo apply --cached "$PWD/patches/servo/merge-resolutions/$resolution.patch" </dev/null >&2 ||
        die "could not resolve $conflict"
    if servo grep --cached -nE '^(<<<<<<<|=======|>>>>>>>)' -- "$conflict" >&2; then
        die "unresolved conflict in $conflict"
    elif [ "$?" -ne 1 ]; then
        die "could not check $conflict for remaining conflict markers"
    fi
    note "resolved overlapping changes in $conflict"
}

conflicts=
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
        if ! merge_result="$(merge_servo_trees)"; then
            conflicts="$(printf '%s\n' "$merge_result" | awk 'NR == 1 { next } /^$/ { exit } { print }')"
            if [ -z "$conflicts" ]; then
                printf '%s\n' "$merge_result" >&2
                die "could not merge Servo fork main with upstream main"
            fi
        fi
        source_tree="${merge_result%%$'\n'*}"
    fi
fi

# Prepare the patched tree in a separate index. Conflicts leave the checkout
# untouched, and an unchanged tree keeps all source mtimes for Cargo.
patched_tree="$(
    export GIT_INDEX_FILE="$scratch/index"
    servo read-tree "$source_tree"
    # Resolve each known overlap independently. The index is private, so an
    # unknown path or a changed hunk aborts the whole merge before checkout.
    if [ -n "$conflicts" ]; then
        while IFS= read -r conflict; do
            resolve_servo_conflict "$conflict"
        done <<<"$conflicts"
    fi
    # Engine changes live on the fork; a patch here is one not yet moved there.
    for patch in "$PWD"/patches/servo/*.patch; do
        [ -e "$patch" ] || continue
        # Extend only what this revision lacks. Servo gained match/matchAll
        # first, then add/addAll. Older pins still need the local implementations.
        if [ "${patch##*/}" = cache-storage.patch ]; then
            cache_types=components/shared/storage/cache_storage.rs
            if servo grep -q --cached '^pub enum CacheBatchError' -- "$cache_types"; then
                patch="$PWD/patches/servo/with-cache-add/cache-storage.patch"
            elif servo grep -q --cached '^pub enum CacheMatchMode' -- "$cache_types"; then
                patch="$PWD/patches/servo/with-cache-match/cache-storage.patch"
            fi
        fi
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

# surfman comes from crates.io at the version Servo locks. Keep a patched copy
# beside the Servo checkout too, for patches/surfman/*.patch; its [patch] is
# in .cargo/config.toml and heion_cargo, as Stylo's is.
surfman_destination="$destination-surfman"
# awk reads to the end: leaving early would stop git show with SIGPIPE.
surfman_lock="$(servo show "$patched_tree:Cargo.lock" | awk -F'"' '
    /^name = / { found = ($0 == "name = \"surfman\"") }
    found && /^version = / { version = $2 }
    found && /^checksum = / { print version, $2; found = 0 }')"
read -r surfman_version surfman_checksum <<<"$surfman_lock" || true
[[ "${surfman_version:-}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "${surfman_checksum:-}" =~ ^[0-9a-f]{64}$ ]] ||
    die "could not find the surfman version Servo locks"

surfman() { git -C "$surfman_destination" "$@"; }
if [ ! -e "$surfman_destination" ] && [ ! -L "$surfman_destination" ]; then
    mkdir "$surfman_destination"
    git init -q "$surfman_destination"
    surfman config heion.managed true
fi
[ -d "$surfman_destination/.git" ] &&
    [ "$(surfman config --local --get heion.managed || true)" = true ] ||
    die "$surfman_destination already exists and is not a Heion-managed surfman checkout"
surfman_ref="refs/heion/crate-$surfman_version"
if ! surfman rev-parse -q --verify "$surfman_ref^{commit}" >/dev/null; then
    say "fetching surfman $surfman_version from crates.io"
    crate="$scratch/surfman-crate"
    mkdir -p "$crate/source"
    curl -sSfL "https://static.crates.io/crates/surfman/surfman-$surfman_version.crate" \
        -o "$crate/surfman.crate" || die "could not download surfman $surfman_version"
    [ "$(heion_sha256 "$crate/surfman.crate" | cut -d' ' -f1)" = "$surfman_checksum" ] ||
        die "surfman $surfman_version does not match the checksum in Servo's Cargo.lock"
    # Through stdin: GNU tar on Windows reads C: in a file name as a host.
    (cd "$crate/source" && tar -xzf - --strip-components=1) <"$crate/surfman.crate"
    surfman_git_dir="$(cd -- "$surfman_destination/.git" && pwd -P)"
    surfman_import_tree="$(cd "$crate/source" &&
        GIT_DIR="$surfman_git_dir" GIT_WORK_TREE=. GIT_INDEX_FILE="$scratch/surfman-import" git add -A . &&
        GIT_DIR="$surfman_git_dir" GIT_INDEX_FILE="$scratch/surfman-import" git write-tree)"
    surfman_import="$(GIT_AUTHOR_NAME=crates.io GIT_AUTHOR_EMAIL=crates@heion.invalid \
        GIT_AUTHOR_DATE='1970-01-01T00:00:00Z' GIT_COMMITTER_NAME=crates.io \
        GIT_COMMITTER_EMAIL=crates@heion.invalid GIT_COMMITTER_DATE='1970-01-01T00:00:00Z' \
        surfman commit-tree "$surfman_import_tree" -m "surfman $surfman_version from crates.io")"
    surfman update-ref "$surfman_ref" "$surfman_import"
fi
say "preparing surfman $surfman_version"
surfman_scratch() { GIT_INDEX_FILE="$scratch/surfman-index" surfman "$@"; }
surfman_scratch read-tree "$surfman_ref"
for patch in "$PWD"/patches/surfman/*.patch; do
    [ -e "$patch" ] || continue
    if surfman_scratch apply --cached --reverse --check "$patch" 2>/dev/null; then
        note "already applied: ${patch##*/}"
    else
        surfman_scratch apply --cached "$patch" >&2 || die "could not apply ${patch##*/}"
    fi
done
patched_surfman_tree="$(surfman_scratch write-tree)"
surfman diff --quiet || die "remove local edits from the managed surfman checkout"
old_surfman_tree="$(surfman write-tree)"
if [ "$old_surfman_tree" != "$patched_surfman_tree" ]; then
    surfman read-tree -m -u "$old_surfman_tree" "$patched_surfman_tree"
fi
surfman update-ref --no-deref HEAD "$(surfman rev-parse "$surfman_ref")"

printf '%s\n' "$(cd -- "$destination" && pwd -P)"
