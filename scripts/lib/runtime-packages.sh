#!/usr/bin/env bash
# Print the Ubuntu packages behind Heion's libraries, as named on this host.
#
#   scripts/lib/runtime-packages.sh target/portable/runtime-packages.txt
#
# The list is written where Heion is built, Ubuntu 22.04, and read where it is
# packaged, which may be 24.04. 24.04 renamed many libraries for its 64-bit
# time_t move, libglib2.0-0 to libglib2.0-0t64 and so on, so a name this host
# has no candidate for is tried with that suffix. A name with neither, such as
# 22.04's libflac8, is a library that moved to a new soname; the list holds
# every library ldd reaches, so it is one another listed library brings in,
# and on this host that library's own package pulls the new one. It is left
# out with a warning; the packaging jobs check with ldd that nothing is missing.
set -euo pipefail

[ $# = 1 ] || { echo "usage: runtime-packages.sh <list>" >&2; exit 2; }

# grep to /dev/null, not grep -q: -q stops reading at the first match, and
# under pipefail apt-cache's broken pipe would make a package look missing.
has_candidate() {
    apt-cache policy "$1" 2>/dev/null | grep '^  Candidate: [^(]' > /dev/null
}

while read -r package; do
    [ -n "$package" ] || continue
    if has_candidate "$package"; then
        printf '%s\n' "$package"
    elif has_candidate "${package}t64"; then
        printf '%s\n' "${package}t64"
    else
        echo "runtime-packages: no $package or ${package}t64 here; leaving it to its dependants" >&2
    fi
done < "$1"
