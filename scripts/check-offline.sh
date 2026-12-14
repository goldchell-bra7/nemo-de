#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$PWD/dist
version=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp dist/{PKGBUILD,SHA256SUMS} dist/nemo-de-"$version"{,-vendor,-full}.tar.xz "$tmp/"
cd "$tmp"
sha256sum -c SHA256SUMS
export CARGO_HOME="$tmp/cargo" CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$tmp/target"
mkdir "$CARGO_HOME" "$tmp/home"
export HOME="$tmp/home" SRCDEST="$tmp" PKGDEST="$tmp" BUILDDIR="$tmp"
unshare --map-current-user --net -- bash -ec '
    test -z "$(ls -A "$CARGO_HOME")"
    echo "Empty Cargo home: $CARGO_HOME"
    cat /proc/net/dev
    makepkg --check
'
cp ./*.pkg.tar.zst "$out/"
