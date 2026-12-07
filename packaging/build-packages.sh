#!/bin/sh
# Build the distribution packages from an already-built release binary.
#
#   packaging/build-packages.sh deb 1.3.4 dist
#   packaging/build-packages.sh rpm 1.3.4 dist
#
# The output directory is relative to the repo root. When dpkg-deb or rpmbuild
# is missing (the owner's Arch host has neither), the same script re-runs itself
# in a throwaway container, so one command works everywhere.
set -eu

kind=${1:?usage: build-packages.sh deb|rpm VERSION [OUTDIR]}
version=${2:?usage: build-packages.sh deb|rpm VERSION [OUTDIR]}
out_arg=${3:-dist}

here=$(cd "$(dirname "$0")/.." && pwd)
bin="$here/target/release/ibus-engine-mangrs"
out="$here/$out_arg"

[ -x "$bin" ] || {
    echo "missing $bin; build it first: cargo build --release --features gui" >&2
    exit 1
}

stage() {
    dest=$1
    install -Dm755 "$bin" "$dest/usr/lib/ibus-mangrs/ibus-engine-mangrs"
    install -Dm644 "$here/data/system/mangrs.xml" "$dest/usr/share/ibus/component/mangrs.xml"
    install -Dm644 "$here/data/icons/logo.png" \
        "$dest/usr/share/icons/hicolor/512x512/apps/mangrs.png"
    install -Dm644 "$here/data/system/org.freedesktop.IBus.mangrs.desktop" \
        "$dest/usr/share/applications/org.freedesktop.IBus.mangrs.desktop"
    install -Dm644 "$here/data/rules/70-uinput.rules" \
        "$dest/usr/lib/udev/rules.d/70-uinput.rules"
    install -Dm644 "$here/README.md" "$dest/usr/share/ibus-mangrs/README.md"
}

arch() {
    case $(uname -m) in
    x86_64) echo x86_64 ;;
    aarch64 | arm64) echo aarch64 ;;
    *) uname -m ;;
    esac
}

in_container() {
    image=$1
    setup=$2
    engine=$(command -v podman || command -v docker || true)
    [ -n "$engine" ] || {
        echo "no $kind tool and no podman/docker: cannot build the package here" >&2
        exit 1
    }
    "$engine" run --rm -v "$here:/w" -w /w "$image" \
        sh -c "$setup && packaging/build-packages.sh $kind $version $out_arg"
}

build_deb() {
    root=$(mktemp -d)
    trap 'rm -rf "$root"' EXIT
    stage "$root/pkg"
    mkdir -p "$root/pkg/DEBIAN"
    arch=$(arch)
    [ "$arch" = x86_64 ] && arch=amd64
    # The Depends in control.in carry version floors on purpose: Debian 12 has
    # glibc 2.36 and libadwaita 1.2, and a name-only dependency would install a
    # package whose binary cannot start.
    sed -e "s/@VERSION@/$version/" -e "s/@ARCH@/$arch/" \
        "$here/packaging/deb/DEBIAN/control.in" >"$root/pkg/DEBIAN/control"
    for script in postinst postrm; do
        install -Dm755 "$here/packaging/deb/DEBIAN/$script" "$root/pkg/DEBIAN/$script"
    done
    mkdir -p "$out"
    dpkg-deb --root-owner-group -Zxz --build "$root/pkg" \
        "$out/ibus-mangrs_${version}_${arch}.deb"
}

build_rpm() {
    root=$(mktemp -d)
    trap 'rm -rf "$root"' EXIT
    mkdir -p "$root/BUILD/stage" "$root/RPMS" "$root/SOURCES" "$root/SPECS" "$root/BUILDROOT"
    stage "$root/BUILD/stage"
    sed -e "s/@VERSION@/$version/g" \
        "$here/packaging/rpm/ibus-mangrs.spec.in" >"$root/SPECS/ibus-mangrs.spec"
    rpmbuild -bb --define "_topdir $root" --define "stage_dir $root/BUILD/stage" \
        "$root/SPECS/ibus-mangrs.spec"
    mkdir -p "$out"
    find "$root/RPMS" -name '*.rpm' -exec cp {} "$out/" \;
}

case $kind in
deb)
    if command -v dpkg-deb >/dev/null 2>&1; then
        build_deb
    else
        in_container ubuntu:24.04 \
            "apt-get update -qq && apt-get install -y --no-install-recommends dpkg-dev"
    fi
    ;;
rpm)
    if command -v rpmbuild >/dev/null 2>&1; then
        build_rpm
    else
        in_container fedora:latest "dnf install -y rpm-build"
    fi
    ;;
*)
    echo "unknown package kind: $kind (expected deb or rpm)" >&2
    exit 1
    ;;
esac

ls -l "$out"
