#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
recipe=packaging/arch/PKGBUILD
version=$(sed -n 's/^pkgver=//p' "$recipe")
grep -Fxq "version = \"$version\"" Cargo.toml || { echo 'Check pkgver against Cargo.toml' >&2; exit 1; }
base=nemo-de-$version
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
out=$tmp/out
mkdir -p "$out" "$tmp/nemo-de"
# Exclude local packaging caches and build outputs.
shopt -s globstar
tar -cf - Cargo.toml Cargo.lock LICENSE Makefile README.md CHANGELOG.md docs/{arch,void}-linux.md nemo-de.desktop assets/nemode-{desktop,desktop-void,desktop-whitesur,lock}.png assets/nemode-start.svg assets/org.nemode.Monitor.desktop \
    src/**/*.rs packaging/void/{build-package,check-offline}.sh "$recipe" scripts/{dist,check-offline}.sh | tar -C "$tmp/nemo-de" -xf -
cd "$tmp/nemo-de"
archive() {
    XZ_OPT=-3 tar --sort=name --mtime="@${SOURCE_DATE_EPOCH:-0}" --owner=0 --group=0 --numeric-owner --mode=u+rwX,go+rX,go-w \
        -C "$tmp" -cJf "$out/$1.tar.xz" "${@:2}"
}
archive "$base" nemo-de
mkdir .cargo
"${CARGO:-cargo}" vendor --locked vendor > .cargo/config.toml
archive "$base-vendor" nemo-de/vendor nemo-de/.cargo
archive "$base-full" nemo-de
cd "$out"
sha256sum *.tar.xz > SHA256SUMS
sed -e '1d' -e '/^# BEGIN local checkout/,/^# END local checkout/d' "$tmp/nemo-de/$recipe" > PKGBUILD
cat >> PKGBUILD <<'RECIPE'

source=("$url/releases/download/v$pkgver/$pkgname-$pkgver.tar.xz"
        "$url/releases/download/v$pkgver/$pkgname-$pkgver-vendor.tar.xz")
RECIPE
printf "sha256sums=('%s'\n            '%s')\n" \
    "$(sha256sum "$base.tar.xz" | cut -d' ' -f1)" \
    "$(sha256sum "$base-vendor.tar.xz" | cut -d' ' -f1)" >> PKGBUILD
mkdir -p "$root/dist"
cp PKGBUILD SHA256SUMS *.tar.xz "$root/dist/"
