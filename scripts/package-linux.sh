#!/usr/bin/env bash
# Package Heion for Linux.
#
#   ./scripts/package-linux.sh [options] <format>...
#
# Formats
#   --deb        Debian/Ubuntu package        (needs dpkg-deb)
#   --rpm        Fedora/RHEL package          (needs rpmbuild)
#   --tarball    portable .tar.gz             (what the AUR -bin package eats)
#   --appimage   single-file AppImage         (delegates to build-appimage.sh)
#   --flatpak    single-file Flatpak          (needs flatpak-builder and Flathub)
#   --snap       snap, packed on the host     (needs snapcraft and root; see build-snap.sh)
#   --pkgbuild   PKGBUILD + .SRCINFO for the AUR
#   --all        everything the machine has the tools for
#
# Options
#   --profile <name>    cargo profile, default release
#   --features <list>   cargo features, comma separated
#   --target <triple>   cross-compile, and look for the binary under it
#   --no-build          package a binary that is already built
#   --binary <path>     package this binary (implies --no-build); a GStreamer
#                       runtime in lib/heion beside it goes into the packages
#   --output <dir>      where the packages go, default target/linux
#   --version-suffix <s>  append "+<s>" to the .deb version, so packages built
#                       against different distributions can sit in one release
#                       without colliding. The .rpm needs no equivalent: its
#                       %{?dist} macro already puts .fc44 in the filename.
#
# Build each package on the distribution it targets. A binary linked against
# Ubuntu's libraries will not reliably run on Fedora, and both dpkg-shlibdeps
# and rpmbuild derive the package's dependencies from the binary, which means
# those dependencies have to be that distribution's sonames. CI builds the .deb
# on Ubuntu and the .rpm in a Fedora container rather than producing both from
# one build.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
. "$(dirname -- "${BASH_SOURCE[0]}")/lib/common.sh"
cd "$(heion_repo_root)"

PROFILE="release"
FEATURES=""
TRIPLE=""
BUILD=1
BUILT=""
VERSION_SUFFIX=""
OUTPUT="$(heion_target_dir)/linux"
WANT_DEB=0 WANT_RPM=0 WANT_TARBALL=0 WANT_APPIMAGE=0 WANT_FLATPAK=0 WANT_SNAP=0 WANT_PKGBUILD=0

while [ $# -gt 0 ]; do
    case "$1" in
        --profile)  PROFILE="${2:?--profile needs a value}"; shift 2 ;;
        --features) FEATURES="${2:?--features needs a value}"; shift 2 ;;
        --target)   TRIPLE="${2:?--target needs a value}"; shift 2 ;;
        --output)   OUTPUT="${2:?--output needs a value}"; shift 2 ;;
        --version-suffix) VERSION_SUFFIX="${2:?--version-suffix needs a value}"; shift 2 ;;
        --no-build) BUILD=0; shift ;;
        --binary)   BUILT="${2:?--binary needs a value}"; BUILD=0; shift 2 ;;
        --deb)      WANT_DEB=1; shift ;;
        --rpm)      WANT_RPM=1; shift ;;
        --tarball)  WANT_TARBALL=1; shift ;;
        --appimage) WANT_APPIMAGE=1; shift ;;
        --flatpak)  WANT_FLATPAK=1; shift ;;
        --snap)     WANT_SNAP=1; shift ;;
        --pkgbuild) WANT_PKGBUILD=1; shift ;;
        --all)
            WANT_TARBALL=1
            WANT_PKGBUILD=1
            command -v dpkg-deb >/dev/null 2>&1 && WANT_DEB=1
            command -v rpmbuild >/dev/null 2>&1 && WANT_RPM=1
            command -v flatpak-builder >/dev/null 2>&1 && WANT_FLATPAK=1
            # The AppImage needs no local tool — build-appimage.sh downloads
            # linuxdeploy and the runtime — but it does need Linux and a
            # network, so it is in only when this is Linux.
            [ "$(uname -s)" = "Linux" ] && WANT_APPIMAGE=1
            shift ;;
        -h|--help) heion_usage; exit 0 ;;
        *) die "unknown option: $1 (try --help)" ;;
    esac
done

if [ "$((WANT_DEB + WANT_RPM + WANT_TARBALL + WANT_APPIMAGE + WANT_FLATPAK + WANT_SNAP + WANT_PKGBUILD))" = 0 ]; then
    die "nothing to do: pass at least one of --deb --rpm --tarball --appimage --flatpak --snap --pkgbuild --all"
fi

# --pkgbuild renders two text files from templates. It reads no binary and no
# staging tree, so on its own it needs neither — and demanding an hour of Servo
# build to produce a PKGBUILD was absurd.
NEEDS_BINARY=$((WANT_DEB + WANT_RPM + WANT_TARBALL + WANT_APPIMAGE + WANT_FLATPAK + WANT_SNAP))

# Whether this build has media in it, which decides whether the packages ask
# for the GStreamer plugins. Normalised, because cargo takes both
# `--features a,b` and `--features "a b"`.
case " $(printf '%s' "$FEATURES" | tr ',' ' ') " in
    *" media "*|*" media-source "*) WITH_MEDIA=1 ;;
    *) WITH_MEDIA=0 ;;
esac

VERSION="$(heion_package_version)"
DEB_VERSION="$VERSION${VERSION_SUFFIX:++$VERSION_SUFFIX}"
# rpm splits Name-Version-Release on hyphens, so a version containing one — a
# `0.5.0-rc.1`, say — is not representable. Caught here rather than five
# minutes into rpmbuild, and only when an .rpm was actually asked for.
if [ "$WANT_RPM" = 1 ]; then
    case "$VERSION" in
        *-*) die "rpm cannot express a version containing a hyphen: $VERSION" ;;
    esac
fi

UNAME_ARCH="$(uname -m)"
# A --target triple names the architecture more reliably than the build host
# does, so prefer it when there is one.
[ -n "$TRIPLE" ] && UNAME_ARCH="${TRIPLE%%-*}"
SOURCE_DATE_EPOCH="$(heion_source_date_epoch)"
export SOURCE_DATE_EPOCH

say "Heion $VERSION for $UNAME_ARCH (profile: $PROFILE${FEATURES:+, features: $FEATURES})"

if [ "$NEEDS_BINARY" -gt 0 ]; then
    if [ "$BUILD" = 1 ]; then
        heion_cargo_build "$PROFILE" "$FEATURES" "$TRIPLE"
    fi
    BUILT="${BUILT:-$(heion_binary_path "$PROFILE" "$TRIPLE")}"
    [ -x "$BUILT" ] || die "no binary at $BUILT — build it first, or drop --no-build"
    # A binary that carries its own GStreamer has media in it, whatever
    # --features said, and needs only the codecs the bundle leaves out.
    if [ -d "$(dirname -- "$BUILT")/lib/heion" ]; then
        WITH_MEDIA=1
        HEION_DEB_MEDIA_RECOMMENDS="$HEION_DEB_BUNDLED_MEDIA_RECOMMENDS"
        HEION_RPM_MEDIA_RECOMMENDS="$HEION_RPM_BUNDLED_MEDIA_RECOMMENDS"
    fi
fi

# ── The install tree, shared by every format below ────────────────────────
# One temp root, cleaned up the moment it exists — including when a CI job is
# cancelled, which arrives as SIGTERM, and when someone presses Ctrl-C.
TMPROOT="$(mktemp -d)"
heion_cleanup_on_exit "$TMPROOT"
STAGE="$TMPROOT/stage"
WORK="$TMPROOT/work"
mkdir -p "$STAGE" "$WORK"
[ "$NEEDS_BINARY" -gt 0 ] && heion_stage_tree "$STAGE" "$BUILT"
mkdir -p "$OUTPUT"

# ── .deb ──────────────────────────────────────────────────────────────────
if [ "$WANT_DEB" = 1 ]; then
    # Also a check: refuses an architecture dpkg has no name for, rather than
    # writing it into the control file and producing something that installs
    # nowhere. Assigned rather than inlined, because `die` inside a command
    # substitution in argument position kills only the subshell.
    DEB_ARCH="$(heion_deb_arch "$UNAME_ARCH")"
    say ".deb ($DEB_ARCH)"
    need dpkg-deb

    DEBROOT="$WORK/deb"
    mkdir -p "$DEBROOT/DEBIAN"
    cp -a "$STAGE/." "$DEBROOT/"

    # Let dpkg work the library dependencies out from the binary itself rather
    # than maintaining a hand-written list that silently rots. It needs a
    # debian/ directory to run in, hence the stub.
    DEPENDS=""
    if command -v dpkg-shlibdeps >/dev/null 2>&1; then
        SHLIBDIR="$WORK/shlibs"
        mkdir -p "$SHLIBDIR/debian"
        # dpkg-shlibdeps opens debian/control unconditionally, even with -O and
        # even for a single prebuilt binary, and dies confusingly without it.
        # Build-Depends is deliberately absent: dpkg-shlibdeps raises the libc6
        # floor to whatever the declared build dependency provides, so declaring
        # nothing gives the tightest, most portable answer.
        printf 'Source: heion\n' > "$SHLIBDIR/debian/control"
        cp "$STAGE/usr/bin/heion" "$SHLIBDIR/heion"
        # The bundled GStreamer's libraries, plugins and scanner need system
        # libraries of their own (PulseAudio, ALSA, X11, EGL), and -l lets
        # dpkg-shlibdeps resolve the bundle's sonames to the bundle, rather
        # than failing when the system has no GStreamer.
        SHLIB_FILES=(./heion)
        SHLIB_DIRS=()
        if [ -d "$STAGE/usr/lib/heion" ]; then
            cp -a "$STAGE/usr/lib/heion" "$SHLIBDIR/bundle"
            SHLIB_DIRS=(-l"$SHLIBDIR/bundle" -l"$SHLIBDIR/bundle/gstreamer-1.0")
            while IFS= read -r -d '' file; do
                SHLIB_FILES+=("$file")
            done < <(cd "$SHLIBDIR" && find bundle -type f \( -name '*.so*' -o -name gst-plugin-scanner \) -print0)
        fi
        # `|| true`, and stderr to a file rather than /dev/null. dpkg-shlibdeps
        # exits non-zero for ordinary conditions, and under `set -e` with
        # `pipefail` that killed the whole script — silently, because the
        # warning below could never be reached and the error was discarded.
        DEPENDS="$( cd "$SHLIBDIR" \
            && { dpkg-shlibdeps -O --ignore-missing-info "${SHLIB_DIRS[@]}" "${SHLIB_FILES[@]}" \
                    2>"$WORK/shlibdeps.err" || true; } \
            | sed -n 's/^shlibs:Depends=//p' )"
    fi
    # dpkg-shlibdeps maps every soname to the system package that has it, and
    # takes the system's copy over a private one. A package carrying its own
    # GStreamer needs none of Ubuntu's.
    if [ -d "$STAGE/usr/lib/heion" ] && [ -n "$DEPENDS" ]; then
        DEPENDS="$(printf '%s\n' "$DEPENDS" | tr ',' '\n' | sed 's/^ *//' |
            grep -Ev '^libgstreamer|^(libnice10|libsrtp2-1)(:|[[:space:]]|$)' | paste -sd, - | sed 's/,/, /g')"
    fi
    # An answer without the C library is no answer: dpkg-shlibdeps stopped
    # part-way, and a .deb that installs without its libraries is worse than
    # none.
    if [ -n "$DEPENDS" ] && ! printf '%s\n' "$DEPENDS" | grep 'libc6' > /dev/null; then
        sed 's/^/    /' "$WORK/shlibdeps.err" >&2
        die "dpkg-shlibdeps did not finish: Depends is only '$DEPENDS'"
    fi
    if [ -z "$DEPENDS" ]; then
        warn "dpkg-shlibdeps produced nothing; using only explicit dependencies"
        if [ -s "$WORK/shlibdeps.err" ]; then
            sed 's/^/    /' "$WORK/shlibdeps.err" >&2
        fi
    fi

    # Keep any versioned dependency that dpkg-shlibdeps found, for example
    # libx11-xcb1 when the package includes GStreamer.
    for pkg in "${HEION_DEB_X11[@]}"; do
        case ", $DEPENDS," in
            *", $pkg,"*|*", $pkg ("*) ;;
            *) DEPENDS="${DEPENDS:+$DEPENDS, }$pkg" ;;
        esac
    done

    # Debian rounds Installed-Size to whole kibibytes and apt shows it before
    # downloading. du -sk is what dh_gencontrol uses.
    INSTALLED_SIZE="$(du -sk "$STAGE" | cut -f1)"

    {
        echo "Package: heion"
        echo "Version: $DEB_VERSION"
        echo "Architecture: $DEB_ARCH"
        echo "Maintainer: $HEION_MAINTAINER"
        echo "Homepage: $HEION_HOMEPAGE"
        echo "Section: web"
        echo "Priority: optional"
        echo "Installed-Size: $INSTALLED_SIZE"
        echo "Depends: ca-certificates${DEPENDS:+, $DEPENDS}"
        DEB_RECOMMENDS="$HEION_DEB_RECOMMENDS"
        [ "$WITH_MEDIA" = 1 ] && DEB_RECOMMENDS="$DEB_RECOMMENDS, $HEION_DEB_MEDIA_RECOMMENDS"
        echo "Recommends: $DEB_RECOMMENDS"
        echo "Provides: www-browser"
        echo "Description: $HEION_SUMMARY"
        printf '%s\n' "$HEION_DESCRIPTION" | sed 's/^$/./; s/^/ /'
    } > "$DEBROOT/DEBIAN/control"

    # Register with the x-www-browser alternative, which is how a Debian system
    # is told a browser exists. Priority 40 puts Heion below the established
    # graphical browsers, which is where something this young belongs.
    cat > "$DEBROOT/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
    update-alternatives --install /usr/bin/x-www-browser x-www-browser /usr/bin/heion 40
fi
POSTINST
    cat > "$DEBROOT/DEBIAN/prerm" <<'PRERM'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = deconfigure ]; then
    update-alternatives --remove x-www-browser /usr/bin/heion
fi
PRERM
    chmod 755 "$DEBROOT/DEBIAN/postinst" "$DEBROOT/DEBIAN/prerm"

    # The desktop database, icon cache and MIME cache are refreshed by dpkg
    # triggers that desktop-file-utils, hicolor-icon-theme and shared-mime-info
    # own; a maintainer script that calls them by hand is redundant and lintian
    # says so. Hence Recommends on the first two above.

    DEB="$OUTPUT/heion_${DEB_VERSION}_${DEB_ARCH}.deb"
    dpkg-deb --build --root-owner-group "$DEBROOT" "$DEB" > /dev/null
    note "$DEB"
fi

# ── .rpm ──────────────────────────────────────────────────────────────────
if [ "$WANT_RPM" = 1 ]; then
    # Assigned rather than inlined into the message. `die` inside a command
    # substitution in argument position kills the subshell and nothing else —
    # the error is printed, the exit status is thrown away, and the build
    # carries on to produce the uninstallable package the check exists to
    # prevent. An assignment's status is the substitution's, so `set -e` sees
    # it.
    RPM_ARCH="$(heion_rpm_arch "$UNAME_ARCH")"
    say ".rpm ($RPM_ARCH)"
    need rpmbuild

    TOP="$WORK/rpm"
    mkdir -p "$TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    mkdir -p "$TOP/SOURCES/tree"
    cp -a "$STAGE/." "$TOP/SOURCES/tree/"

    # rpmbuild checks the weekday against the date and fails the build when they
    # disagree, so it is derived rather than typed. The date is the commit's,
    # not today's, so rebuilding a tag gives the same spec.
    CHANGELOG_DATE="$(heion_rpm_changelog_date "$SOURCE_DATE_EPOCH")"

    RPM_RECOMMENDS="$HEION_RPM_RECOMMENDS"
    [ "$WITH_MEDIA" = 1 ] && RPM_RECOMMENDS="$RPM_RECOMMENDS $HEION_RPM_MEDIA_RECOMMENDS"
    RPM_RECOMMENDS_LINES=""
    for pkg in $RPM_RECOMMENDS; do
        RPM_RECOMMENDS_LINES="${RPM_RECOMMENDS_LINES}Recommends:     $pkg
"
    done

    # The bundled GStreamer is private: nothing else on the system should be
    # offered its sonames, and nothing in the package should ask the system for
    # the libraries it carries itself.
    RPM_BUNDLE_HEADER="" RPM_BUNDLE_FILES=""
    if [ -d "$STAGE/usr/lib/heion" ]; then
        RPM_BUNDLE_HEADER='%global __provides_exclude_from ^%{_prefix}/lib/heion/.*$
%global __requires_exclude ^(libgst[a-z0-9]*-1\\.0|liborc-0\\.4|libvpx|libopus|libogg|libvorbis|libvorbisenc|libtheoradec|libtheoraenc|libnice|libsrtp2)\\.so.*$'
        RPM_BUNDLE_FILES='%{_prefix}/lib/heion/'
    fi

    cat > "$TOP/SPECS/heion.spec" <<SPEC
Name:           heion
Version:        $VERSION
Release:        1%{?dist}
Summary:        $HEION_SUMMARY
License:        $HEION_LICENSE
URL:            $HEION_HOMEPAGE

# Built ahead of time by cargo; rpmbuild only assembles the package. It still
# works the library requirements out from the binary on its own.
#
# ExclusiveArch rather than BuildArch: BuildArch pins the package's
# architecture, which is what you want for a noarch package and wrong for one
# containing an ELF binary. rpmbuild derives the arch itself; this only says
# which arches are worth attempting.
ExclusiveArch:  x86_64 aarch64

# No -debuginfo subpackage: the binary comes from cargo, not from a %build
# section, so there are no sources to point the debug symbols at. Note the side
# effect — with __debug_package undefined, redhat-rpm-config runs brp-strip, so
# the shipped binary is stripped.
%global debug_package %{nil}
$RPM_BUNDLE_HEADER

# Owns the icon directories and carries the file trigger that rebuilds the icon
# cache; desktop-file-utils and shared-mime-info carry the equivalents for the
# desktop and MIME databases. That is why there are no %%post scriptlets here.
Requires:       ca-certificates, hicolor-icon-theme
# winit loads the X11 backend with dlopen. Require libraries of the same ISA.
Requires:       libX11-xcb%{?_isa}, libXcursor%{?_isa}, libXi%{?_isa}, libxkbcommon-x11%{?_isa}
$RPM_RECOMMENDS_LINES
%description
$HEION_DESCRIPTION

%install
cp -a %{_sourcedir}/tree/. %{buildroot}/

%check
# Both are validated on every pull request by .github/workflows/check.yml,
# where a failure costs seconds. Here they are a second opinion, not a gate —
# an appstream-util a version out from the one that passed should not fail a
# package that is otherwise correct. There is deliberately no BuildRequires
# for either: rpmbuild enforces those, and a validator that is only ever
# advisory must not be able to stop the build.
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.Goddv.Heion.desktop || :
appstream-util validate-relax --nonet \\
    %{buildroot}%{_metainfodir}/io.github.Goddv.Heion.metainfo.xml || :

%files
%{_bindir}/heion
$RPM_BUNDLE_FILES
%{_datadir}/applications/io.github.Goddv.Heion.desktop
%{_datadir}/icons/hicolor/scalable/apps/heion.svg
%{_datadir}/icons/hicolor/128x128/apps/heion.png
%{_datadir}/icons/hicolor/256x256/apps/heion.png
%{_datadir}/icons/hicolor/512x512/apps/heion.png
%{_metainfodir}/io.github.Goddv.Heion.metainfo.xml
%{_mandir}/man1/heion.1*
%dir %{_datadir}/doc/heion
%doc %{_datadir}/doc/heion/README.md
%doc %{_datadir}/doc/heion/CHANGELOG.md
%doc %{_datadir}/doc/heion/changelog.gz
# Debian's name for the licence, shipped for the .deb out of the same staging
# tree. rpmbuild fails the build on any file it was handed and not told about,
# so it is listed here even though %license below is the one Fedora reads.
%license %{_datadir}/doc/heion/copyright
%license %{_datadir}/licenses/heion/LICENSE
%license %{_datadir}/licenses/heion/NotoSansJP-OFL.txt
%license %{_datadir}/licenses/heion/web-animations-APACHE-2.0.txt
%license %{_datadir}/licenses/heion/Phosphor-MIT.txt
%license %{_datadir}/licenses/heion/LGPL-2.1.txt
%license %{_datadir}/licenses/heion/THIRD_PARTY_NOTICES.md

%changelog
* $CHANGELOG_DATE $HEION_MAINTAINER - $VERSION-1
- See $HEION_HOMEPAGE/blob/main/CHANGELOG.md
SPEC

    if ! rpmbuild --define "_topdir $TOP" -bb "$TOP/SPECS/heion.spec" > "$WORK/rpmbuild.log" 2>&1; then
        printf 'rpmbuild failed:\n' >&2
        tail -40 "$WORK/rpmbuild.log" >&2
        exit 1
    fi
    # rpmbuild writes into RPMS/<arch>/. Counted rather than assumed: rpmbuild
    # can exit zero having produced nothing at all, and the old code then
    # printed a filename with a literal asterisk in it and carried on.
    RPM_COUNT=0
    for built in "$TOP"/RPMS/*/*.rpm; do
        [ -f "$built" ] || continue
        cp "$built" "$OUTPUT/"
        note "$OUTPUT/$(basename -- "$built")"
        RPM_COUNT=$((RPM_COUNT + 1))
    done
    [ "$RPM_COUNT" -gt 0 ] || {
        echo "rpmbuild reported success but produced no package:" >&2
        tail -40 "$WORK/rpmbuild.log" >&2
        exit 1
    }
fi

# ── portable tarball ──────────────────────────────────────────────────────
# The thing the AUR -bin package, and anyone on a distribution nobody has
# packaged for, actually downloads. Laid out as a relocatable prefix so it can
# be unpacked anywhere, with the same tree the .deb installs.
if [ "$WANT_TARBALL" = 1 ]; then
    say "tarball"
    TARNAME="heion-${VERSION}-${UNAME_ARCH}-linux-gnu"
    TARDIR="$WORK/$TARNAME"
    mkdir -p "$TARDIR"
    cp -a "$STAGE/usr/." "$TARDIR/"

    # GNU tar only: everything here is reproducible given SOURCE_DATE_EPOCH.
    tar --sort=name \
        --mtime="@$SOURCE_DATE_EPOCH" \
        --owner=0 --group=0 --numeric-owner \
        --format=gnu \
        -C "$WORK" -czf "$OUTPUT/$TARNAME.tar.gz" "$TARNAME"
    note "$OUTPUT/$TARNAME.tar.gz"
fi

# ── AppImage ──────────────────────────────────────────────────────────────
if [ "$WANT_APPIMAGE" = 1 ]; then
    APPIMAGE_ARGS=(--profile "$PROFILE" --output "$OUTPUT" --binary "$BUILT")
    [ -n "$FEATURES" ] && APPIMAGE_ARGS+=(--features "$FEATURES")
    [ -n "$TRIPLE" ] && APPIMAGE_ARGS+=(--target "$TRIPLE")
    ./scripts/build-appimage.sh "${APPIMAGE_ARGS[@]}"
fi

# ── Flatpak ───────────────────────────────────────────────────────────────
if [ "$WANT_FLATPAK" = 1 ]; then
    [ -z "$TRIPLE" ] || die "build the Flatpak natively without --target"
    ./scripts/build-flatpak.sh --binary "$BUILT" --output "$OUTPUT"
fi

# ── snap ──────────────────────────────────────────────────────────────────
if [ "$WANT_SNAP" = 1 ]; then
    [ -z "$TRIPLE" ] || die "build the snap natively without --target"
    ./scripts/build-snap.sh --binary "$BUILT" --output "$OUTPUT"
fi

# ── PKGBUILD ──────────────────────────────────────────────────────────────
if [ "$WANT_PKGBUILD" = 1 ]; then
    ./scripts/make-aur.sh --output "$OUTPUT/aur" --artifacts "$OUTPUT"
fi

say "in $OUTPUT"
ls -la "$OUTPUT"
