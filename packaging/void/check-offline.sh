#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
archive="nemo-de-$version-full.tar.xz"
(cd dist && grep -F "  $archive" SHA256SUMS | sha256sum -c -)

# Keep the release build off Void's often small /tmp tmpfs by default.
tmp=$(mktemp -d "${TMPDIR:-$PWD/dist}/nemo-offline.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM
tmp=$(realpath "$tmp")
mkdir "$tmp/home" "$tmp/cargo" "$tmp/work"
tar -xJf "dist/$archive" -C "$tmp/work"
(
    cd "$tmp/work/nemo-de"
    test -f .cargo/config.toml && test -d vendor || exit 1
    env -i PATH=/usr/bin:/bin HOME="$tmp/home" CARGO_HOME="$tmp/cargo" \
        CARGO_TARGET_DIR="$tmp/target" CARGO_NET_OFFLINE=true TMPDIR="$tmp" \
        unshare --map-current-user --net sh -ec '
            test -z "$(ls -A "$CARGO_HOME")"
            test ! -e "$CARGO_TARGET_DIR"
            echo "Empty Cargo home: $CARGO_HOME"
            cat /proc/net/dev
            sh packaging/void/build-package.sh
        '
)
mkdir -p dist/void
cp "$tmp/work/nemo-de/packaging/void/packages/"* dist/void/
