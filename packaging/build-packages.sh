#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Fundoku
# Build the distribution packages from an already-built release binary.
#
#   packaging/build-packages.sh deb 1.3.4 dist          # Ubuntu 24.04+, Debian 13+
#   packaging/build-packages.sh deb-engine 1.3.4 dist   # Debian 12: engine only
#   packaging/build-packages.sh rpm 1.3.4 dist          # Fedora 41+
#
# The output directory is relative to the repo root. When a tool is missing (the
# owner's Arch host has neither dpkg-deb nor rpmbuild), the same script re-runs
# itself in a throwaway container, so one command works everywhere.
#
# `deb-engine` is the mirror image: it *always* builds in a Debian 12 container,
# because that package exists to keep the glibc floor at 2.36 and the settings
# window (GTK 4.10 + libadwaita 1.5) is left out of it entirely.
set -eu

kind=${1:?usage: build-packages.sh deb|deb-engine|rpm VERSION [OUTDIR]}
version=${2:?usage: build-packages.sh deb|deb-engine|rpm VERSION [OUTDIR]}
out_arg=${3:-dist}

here=$(cd "$(dirname "$0")/.." && pwd)
out="$here/$out_arg"
full_bin="$here/target/release/ibus-engine-mangrs"

stage() {
    dest=$1
    binary=$2
    install -Dm755 "$binary" "$dest/usr/lib/ibus-mangrs/ibus-engine-mangrs"
    install -Dm644 "$here/data/system/mangrs.xml" "$dest/usr/share/ibus/component/mangrs.xml"
    install -Dm644 "$here/data/icons/logo.png" \
        "$dest/usr/share/icons/hicolor/512x512/apps/mangrs.png"
    install -Dm644 "$here/data/system/org.freedesktop.IBus.mangrs.desktop" \
        "$dest/usr/share/applications/org.freedesktop.IBus.mangrs.desktop"
    install -Dm644 "$here/data/rules/70-uinput.rules" \
        "$dest/usr/lib/udev/rules.d/70-uinput.rules"
    install -Dm644 "$here/README.md" "$dest/usr/share/ibus-mangrs/README.md"
}

deb_arch() {
    case $(uname -m) in
    x86_64) echo amd64 ;;
    aarch64 | arm64) echo arm64 ;;
    *) uname -m ;;
    esac
}

# $1 = binary, $2 = control template, $3 = output file name
make_deb() {
    binary=$1
    template=$2
    name=$3
    root=$(mktemp -d)
    trap 'rm -rf "$root"' EXIT
    stage "$root/pkg" "$binary"
    mkdir -p "$root/pkg/DEBIAN"
    sed -e "s/@VERSION@/$version/" -e "s/@ARCH@/$(deb_arch)/" \
        "$here/packaging/deb/DEBIAN/$template" >"$root/pkg/DEBIAN/control"
    for script in postinst postrm; do
        install -Dm755 "$here/packaging/deb/DEBIAN/$script" "$root/pkg/DEBIAN/$script"
    done
    mkdir -p "$out"
    dpkg-deb --root-owner-group -Zxz --build "$root/pkg" "$out/$name"
}

in_container() {
    image=$1
    setup=$2
    cmd=$3
    engine=$(command -v podman || command -v docker || true)
    [ -n "$engine" ] || {
        echo "no $kind tool and no podman/docker: cannot build the package here" >&2
        exit 1
    }
    "$engine" run --rm -v "$here:/w" -w /w "$image" sh -c "$setup && $cmd"
}

case $kind in
deb)
    [ -x "$full_bin" ] || {
        echo "missing $full_bin; build it first: cargo build --release --features gui" >&2
        exit 1
    }
    if command -v dpkg-deb >/dev/null 2>&1; then
        make_deb "$full_bin" control.in "ibus-mangrs_${version}_$(deb_arch).deb"
    else
        in_container ubuntu:24.04 \
            "apt-get update -qq && apt-get install -y --no-install-recommends dpkg-dev" \
            "packaging/build-packages.sh deb $version $out_arg"
    fi
    ;;
deb-engine)
    # Built inside Debian 12 so the binary only asks for glibc 2.36, and without
    # the `gui` feature so it asks for no GTK at all.
    in_container rust:1-slim-bookworm \
        "apt-get update -qq && apt-get install -y --no-install-recommends libdbus-1-dev pkg-config" \
        "packaging/build-packages.sh deb-engine-inside $version $out_arg"
    ;;
deb-engine-inside)
    # Runs in the Debian 12 container: compile into /tmp so the mounted checkout
    # keeps no root-owned target directory.
    cargo build --release --target-dir /tmp/engine-target
    # The Depends in control-engine.in stop at what this build links: glibc,
    # libdbus, libsystemd. No GTK, no libadwaita, because the gui feature is off.
    make_deb /tmp/engine-target/release/ibus-engine-mangrs control-engine.in \
        "ibus-mangrs_${version}.bookworm_$(deb_arch).deb"  # a dot, not "~": GitHub rewrites "~" in asset names
    ;;
rpm)
    [ -x "$full_bin" ] || {
        echo "missing $full_bin; build it first: cargo build --release --features gui" >&2
        exit 1
    }
    if command -v rpmbuild >/dev/null 2>&1; then
        root=$(mktemp -d)
        trap 'rm -rf "$root"' EXIT
        mkdir -p "$root/BUILD/stage" "$root/RPMS" "$root/SOURCES" "$root/SPECS" "$root/BUILDROOT"
        stage "$root/BUILD/stage" "$full_bin"
        sed -e "s/@VERSION@/$version/g" \
            "$here/packaging/rpm/ibus-mangrs.spec.in" >"$root/SPECS/ibus-mangrs.spec"
        rpmbuild -bb --define "_topdir $root" --define "stage_dir $root/BUILD/stage" \
            "$root/SPECS/ibus-mangrs.spec"
        mkdir -p "$out"
        find "$root/RPMS" -name '*.rpm' -exec cp {} "$out/" \;
    else
        in_container fedora:latest "dnf install -y rpm-build" \
            "packaging/build-packages.sh rpm $version $out_arg"
    fi
    ;;
*)
    echo "unknown package kind: $kind (expected deb, deb-engine or rpm)" >&2
    exit 1
    ;;
esac

ls -l "$out"
