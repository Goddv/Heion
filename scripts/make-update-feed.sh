#!/usr/bin/env bash
# Write and sign the Linux or Windows update feed for a release.
#
#   make-update-feed.sh PLATFORM SPARKLE_TOOLS PACKAGES_DIR VERSION BASE_URL OUTPUT_DIR
#
# PLATFORM is linux or windows. Writes heion-PLATFORM-feed.json and its .sig,
# the base64
# Ed25519 signature of the feed's exact bytes, made with the release key that
# signs the macOS feeds (SPARKLE_PRIVATE_ED_KEY) and Sparkle's own signing
# tool. Runs on macOS, where Sparkle's tools do.
set -euo pipefail
# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

platform="${1:?missing platform: linux or windows}"
tools="${2:?missing Sparkle tools directory}"
packages="${3:?missing directory of packages}"
version="${4:?missing release version}"
base="${5:?missing release download URL}"
output="${6:?missing output directory}"
case "$platform" in linux|windows) ;; *) die "unknown platform $platform" ;; esac
: "${SPARKLE_PRIVATE_ED_KEY:?missing Sparkle signing key}"
root="$(heion_repo_root)"

mkdir -p "$output"
feed="$output/heion-$platform-feed.json"
notes="$(mktemp)"
heion_cleanup_on_exit "$notes"
heion_release_notes "$version" > "$notes"
python3 "$root/scripts/lib/update-feed.py" "$platform" "$packages" "$version" "$base" "$notes" > "$feed"

signing_key="$SPARKLE_PRIVATE_ED_KEY"
unset SPARKLE_PRIVATE_ED_KEY
printf '%s\n' "$signing_key" | "$tools/sign_update" --ed-key-file - -p "$feed" > "$feed.sig"
unset signing_key
grep -q '^[A-Za-z0-9+/=]\{80,\}$' "$feed.sig" || die "sign_update did not print a signature"
say "$platform feed for $version: $(python3 -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["assets"]))' "$feed") packages"
