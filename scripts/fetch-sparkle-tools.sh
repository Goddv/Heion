#!/usr/bin/env bash
# Fetch Sparkle's pinned, unmodified release signing tools.
set -euo pipefail
# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

output="${1:?usage: fetch-sparkle-tools.sh OUTPUT_DIRECTORY}"
version=2.11.0
sha=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
work="$(mktemp -d)"
heion_cleanup_on_exit "$work"
curl --fail --location --silent --show-error --retry 3 \
    "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz" \
    --output "$work/sparkle.tar.xz"
printf '%s  %s\n' "$sha" "$work/sparkle.tar.xz" | shasum -a 256 --check
mkdir -p "$output"
tar -xf "$work/sparkle.tar.xz" -C "$output" ./bin
