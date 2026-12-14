#!/usr/bin/env bash
# Print the Ubuntu packages behind Heion's libraries, as named on this host.
#
#   scripts/lib/runtime-packages.sh target/portable/runtime-packages.txt
#
# The list is written where Heion is built, Ubuntu 22.04, and read where it is
# packaged, which may be 24.04. 24.04 renamed many libraries for its 64-bit
# time_t move, libglib2.0-0 to libglib2.0-0t64 and so on, so a name this host
# has no candidate for is tried with that suffix before it is passed on as is.
set -euo pipefail

[ $# = 1 ] || { echo "usage: runtime-packages.sh <list>" >&2; exit 2; }

has_candidate() {
    apt-cache policy "$1" 2>/dev/null | grep -q '^  Candidate: [^(]'
}

while read -r package; do
    [ -n "$package" ] || continue
    if has_candidate "$package"; then
        printf '%s\n' "$package"
    elif has_candidate "${package}t64"; then
        printf '%s\n' "${package}t64"
    else
        printf '%s\n' "$package"
    fi
done < "$1"
