# NemoDE on Void Linux

Support is experimental and limited to x86_64 with glibc. The 0.1.0 Arch
preview predates Void support. Use a checkout that contains
[the XBPS build script](../packaging/void/build-package.sh).

## Build and install

Build an XBPS package as a regular user on an up-to-date Void installation:

```sh
sudo xbps-install -Su
sudo xbps-install -S git gcc make rust cargo pkg-config xz gtk4-devel gtk4-layer-shell-devel
sh packaging/void/build-package.sh
sudo xbps-install --repository="$PWD/packaging/void/packages" nemo-de
```

Run the last two commands from this repository's root. XBPS pulls in the desktop
dependencies from Void's repositories.

## Start a session

Run the command for each service that is not already enabled.

```sh
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/elogind /var/service/
```

If this installation added elogind, reboot once so Void applies its udev rules
and assigns the graphics and input devices to the local seat.
Choose **NemoDE** in a Wayland-capable display manager, or use
`exec nemo-de session` from the TTY. For a VM with a Mesa-backed graphics
adapter, install `mesa-dri`. For panel audio with no existing sound server,
install `pulseaudio`.

For startup diagnostics, run `nemo-de session >"$HOME/nemo-session.log" 2>&1`
from a TTY and check the log after logout.

With Void's default dhcpcd setup, Network settings show interface addresses.
Wi-Fi controls require a running NetworkManager with `nmcli`. Avoid running
multiple network managers on the same interface. For Bluetooth, install
`bluez` and enable the `bluetoothd` runit service.

## Update or remove

From the project root, run `git pull --ff-only`, rebuild the package and
repeat the installation command above. Sign out and back in to start the
updated session. To remove NemoDE, run `sudo xbps-remove nemo-de`.

## Offline packaging

Prepare the [release archives](../README.md#offline-builds) first.
To build without downloading crates, unpack the full release archive and run
`CARGO_NET_OFFLINE=true sh packaging/void/build-package.sh` from its root. Install the
native build dependencies first. A disconnected installation also needs
the runtime dependencies installed or available in a local XBPS repository.

To verify a release from a Void checkout, run `make dist` on a connected
machine first, or copy the full archive and `SHA256SUMS` into `dist/`.
Then run as a regular user on Void with util-linux and user namespaces enabled:

```sh
sh packaging/void/check-offline.sh
```

The check verifies the archive checksum, extracts into a fresh directory,
and builds and tests with an empty Cargo cache and an isolated network.
It writes the package and XBPS index to `dist/void/`. With runtime
dependencies already installed, use
`sudo xbps-install -i -R "$PWD/dist/void" nemo-de` to install from that
repository alone. Add `-f` to reinstall the same revision.
