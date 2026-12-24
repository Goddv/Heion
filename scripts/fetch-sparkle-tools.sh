#!/usr/bin/env bash
# Fetch Sparkle's pinned, unmodified release signing tools.
set -euo pipefail
# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

output="${1:?usage: fetch-sparkle-tools.sh OUTPUT_DIRECTORY}"
version=2.11.1
sha=d1ab0b72bb04127d1bc3c530a65521a69399149c772d18937e4b5a18a73ade98
work="$(mktemp -d)"
heion_cleanup_on_exit "$work"
curl --fail --location --silent --show-error --retry 3 \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" \
    --output "$work/sparkle.tar.xz"
printf '%s  %s\n' "$sha" "$work/sparkle.tar.xz" | shasum -a 256 --check
mkdir -p "$output"
tar -xf "$work/sparkle.tar.xz" -C "$output" ./bin
