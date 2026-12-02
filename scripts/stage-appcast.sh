#!/usr/bin/env bash
# Stage exact shipped DMGs for patch generation and record the signed candidate's build number.
set -euo pipefail
# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"

tag="${1:?missing release tag}"
arch="${2:?missing archive architecture}"
candidate="${3:?missing candidate DMG}"
stage="${4:?missing staging directory}"
: "${HEION_SPARKLE_PUBLIC_KEY:?missing Sparkle public key}"
case "$arch" in arm64|x86_64) ;; *) die "unsupported architecture: $arch" ;; esac
mkdir -p "$stage"
baselines="$stage/delta-baselines.txt"
: > "$baselines"
mount="$(mktemp -d)"
trap 'hdiutil detach "$mount" >/dev/null 2>&1 || true; rmdir "$mount"' EXIT
feed_url="https://github.com/Goddv/Heion/releases/latest/download/heion-appcast-$arch.xml"

find_mounted_app() {
    app="$mount/Heion.app"
    plist="$app/Contents/Info.plist"
    [ -f "$plist" ] || die "the disk image does not contain Heion.app"
    [ "$(plutil -extract CFBundleExecutable raw "$plist")" = Heion ] ||
        die "unexpected application executable"
    executable="$app/Contents/MacOS/Heion"
}

team_requirement=""
signature_kind() {
    local info
    info="$(codesign -dv --verbose=2 "$app" 2>&1)"
    if grep -Fxq 'Signature=adhoc' <<<"$info"; then
        printf '%s\n' adhoc
    elif grep -q '^Authority=Developer ID Application:' <<<"$info"; then
        printf '%s\n' developer-id
    else
        die "expected an ad-hoc or Developer ID Application signature"
    fi
}

# Whether the mounted app can patch itself to the candidate: the same bundle
# identifier, update key and feed. Releases before 0.2.0 differ and are served
# the retired feed instead, which only offers a manual download.
updates_like_candidate() {
    [ "$(plutil -extract CFBundleIdentifier raw "$plist")" = "$HEION_MACOS_BUNDLE_ID" ] &&
        [ "$(plutil -extract SUPublicEDKey raw "$plist" 2>/dev/null)" = "$HEION_SPARKLE_PUBLIC_KEY" ] &&
        [ "$(plutil -extract SUFeedURL raw "$plist" 2>/dev/null)" = "$feed_url" ]
}

verify_mounted_app() {
    codesign --verify --deep --strict "$app"
    if [ -n "$team_requirement" ]; then
        codesign --verify --strict --test-requirement "$team_requirement" "$app"
    fi
    if [ "$mode" = developer-id ]; then
        xcrun stapler validate "$app" >&2
    fi
    [ "$(lipo -archs "$executable")" = "$arch" ] || die "unexpected app architecture"
}

hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$candidate" >&2
find_mounted_app
mode="$(signature_kind)"
verify_mounted_app
updates_like_candidate ||
    die "the candidate's bundle identifier, update key or feed URL is not the configured one"
if [ "$mode" = developer-id ]; then
    team_requirement="$(codesign -dr - "$app" 2>&1 | sed -n 's/^designated => //p')"
    [ -n "$team_requirement" ] || die "candidate is missing a designated requirement"
fi
shasum -a 256 "$executable" | cut -d ' ' -f 1 > "$stage/target-executable.sha256"
plutil -extract CFBundleVersion raw "$plist"
hdiutil detach "$mount" >&2
# Keep the feed's installer name identical to the asset that gets uploaded.
cp "$candidate" "$stage/Heion-${tag#heion-v}-$arch.dmg"

previous_tags="$(gh release list --limit 20 --exclude-drafts --exclude-pre-releases \
    --json tagName --jq '.[].tagName')"
count=0
while IFS= read -r prior; do
    [[ "$prior" =~ ^heion-v[0-9]+\.[0-9]+\.[0-9]+(\.[0-9]+)?$ && "$prior" != "$tag" ]] || continue
    names="$(gh release view "$prior" --json assets --jq '.assets[].name')"
    grep -Fxq "heion-appcast-$arch.xml" <<<"$names" || continue
    version="${prior#heion-v}"
    baseline="$stage/Heion-$version-$arch-sparkle.dmg"
    gh release download "$prior" --pattern "Heion-$version-$arch.dmg" --output "$baseline" >&2
    hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$baseline" >&2
    find_mounted_app
    if [ "$(signature_kind)" != "$mode" ] || ! updates_like_candidate; then
        hdiutil detach "$mount" >&2
        rm "$baseline"
        continue
    fi
    verify_mounted_app
    plutil -extract CFBundleVersion raw "$plist" >> "$baselines"
    hdiutil detach "$mount" >&2
    count=$((count + 1))
    [ "$count" -lt 3 ] || break
done <<<"$previous_tags"
