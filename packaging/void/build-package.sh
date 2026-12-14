#!/bin/sh
set -eu

if [ "$(xbps-uhelper arch)" != x86_64 ]; then
    echo 'Build this package on Void Linux x86_64 (glibc).' >&2
    exit 1
fi

cd "$(dirname "$0")/../.."
revision=1
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
build_dir=$(mktemp -d)
trap 'rm -rf "$build_dir"' EXIT
trap 'exit 1' HUP INT TERM

make build
cargo test --locked --release --all-features
make install DESTDIR="$build_dir" PREFIX=/usr
install -Dm644 LICENSE "$build_dir/usr/share/licenses/nemo-de/LICENSE"

mkdir -p packaging/void/packages
cd packaging/void/packages
xbps-create -A x86_64 -n "nemo-de-${version}_${revision}" \
    -s 'Lightweight Wayland desktop environment based on labwc' \
    -l GPL-3.0-or-later -m 'NemoDE contributors' \
    -H https://github.com/goldchell-bra7/nemo-de \
    -D 'glib>=0 gtk+3>=0 gtk4>=0 gtk4-layer-shell>=0 labwc>=0.20 Waybar>=0.16 mako>=0 pcmanfm-qt>=2 qt6-wayland>=0 qt6-svg>=0 swaybg>=0 Thunar>=0 foot>=0 grim>=0 slurp>=0 wlr-randr>=0 wl-clipboard>=0 gtklock>=0 polkit-gnome>=0 font-awesome6>=0 papirus-icon-theme>=0 adwaita-icon-theme>=0 libpulseaudio>=0 pulseaudio-utils>=0 dbus>=0 elogind>=0' \
    "$build_dir"
xbps-rindex -fa "nemo-de-${version}_${revision}.x86_64.xbps"
