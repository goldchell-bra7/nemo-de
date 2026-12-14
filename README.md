<div align="center">
  <img src="assets/nemode-start.svg" alt="NemoDE wave" width="92">
  <h1>NemoDE</h1>
  <p>A lightweight Wayland desktop for Arch Linux and Void Linux.</p>
  <p><a href="#try-nemode">Install</a> · <a href="#whats-inside">Features</a> · <a href="https://github.com/goldchell-bra7/nemo-de/issues">Report a bug</a></p>
</div>

![NemoDE on Arch Linux with its floating top panel and a terminal](assets/nemode-desktop.png)

<details>
<summary>See NemoDE on Void Linux</summary>

![NemoDE on Void Linux with its top panel, htop and fastfetch](assets/nemode-desktop-void.png)

</details>

<details>
<summary>See NemoDE with WhiteSur Dark</summary>

![NemoDE with WhiteSur Dark and three terminal windows](assets/nemode-desktop-whitesur.png)

</details>

NemoDE brings a familiar desktop to Wayland: a top panel, desktop icons, an
application menu, and graphical settings. The panel floats above regular
windows and sits flush with the screen edges when a window is maximized or
fullscreen.

**Current status:** Preview for Arch Linux and experimental support for Void Linux x86_64 (glibc).

## What's inside

- **Panel** with an app launcher, task list, system tray, calendar, volume slider
  and keyboard layout switcher.
- **Desktop** with icons and shortcuts, four workspaces, notifications, and
  shortcuts for screenshots, locking and sleep.
- **Appearance settings** for themes, icons, cursors and wallpaper. Theme
  changes update the panel, window decorations and desktop menu.
- **Familiar tools.** labwc handles windows, Waybar draws the panel, PCManFM-Qt
  manages desktop icons, and Thunar opens folders. The NemoDE launcher and
  settings are built with Rust and GTK 4.

## Try NemoDE

### Arch Linux

Build and install from the repository on Arch Linux. No AUR package is needed.

```sh
sudo pacman -Syu --needed base-devel git
git clone https://github.com/goldchell-bra7/nemo-de.git
cd nemo-de/packaging/arch
makepkg -si
```

Run `makepkg` as a regular user. After installation, choose **NemoDE** on the
sign-in screen. On systems without a display manager, sign in on a TTY and run
`exec nemo-de session`.

<details>
<summary>Audio, layout indicator, updates and removal</summary>

- Click the network icon for a quick panel with interface status and visible
  Wi-Fi networks through NetworkManager. The same controls are in **Settings → Network**. With dhcpcd or static networking, the window
  shows interfaces and their addresses. **Network tools** opens the system
  manager's client when available. Click the Bluetooth icon to toggle adapters
  or reconnect paired devices. **Settings → Bluetooth** also supports discovery,
  pairing and forgetting devices through BlueZ.
- Volume controls work with PulseAudio or PipeWire's PulseAudio server. On a
  system with no audio setup, install `pipewire-audio pipewire-pulse wireplumber`
  and sign in again.
- [xkb-monitor](https://github.com/drougas/xkb-monitor#installation) displays
  the active layout code in the panel. Building it creates a binary that you
  can install in `/usr/local/bin` or `~/.local/bin`. The layout menu shows
  `KB` until the panel finds the executable.
- To update, run `git pull --ff-only` and `makepkg -Cfsi` in `nemo-de/packaging/arch`.
  To uninstall, run `sudo pacman -R nemo-de`. Your user settings stay in place.

</details>

### Void Linux x86_64 (glibc)

Build an XBPS package as a regular user on an up-to-date Void installation:

```sh
sudo xbps-install -Su
sudo xbps-install -S git gcc make rust cargo pkg-config xz gtk4-devel gtk4-layer-shell-devel
sh void/build-package.sh
sudo xbps-install --repository="$PWD/void/packages" nemo-de
```

Run the last two commands from this repository's root. XBPS pulls in the desktop
dependencies from Void's repositories. Enable D-Bus and elogind if their
services are not already enabled:

```sh
sudo ln -s /etc/sv/dbus /var/service/
sudo ln -s /etc/sv/elogind /var/service/
```

If this installation added elogind, reboot once so Void applies its udev rules
and assigns the graphics and input devices to the local seat.
Choose **NemoDE** in a Wayland-capable display manager, or use
`exec nemo-de session` from the TTY. For a VM with a Mesa-backed graphics
adapter, install `mesa-dri`. For panel audio with no existing sound server,
install `pulseaudio`. To remove NemoDE, run `sudo xbps-remove nemo-de`.

With Void's default dhcpcd setup, Network settings show interface addresses.
Wi-Fi controls require a running NetworkManager with `nmcli`. Avoid running
multiple network managers on the same interface. For Bluetooth, install
`bluez` and enable the `bluetoothd` runit service.

To build without downloading crates, unpack the full release archive and run
`CARGO_NET_OFFLINE=true sh void/build-package.sh` from its root. Install the
native build dependencies first. A disconnected installation also needs
the runtime dependencies installed or available in a local XBPS repository.

To verify a release from a Void checkout, run `make dist` on a connected
machine first, or copy the full archive and `SHA256SUMS` into `dist/`.
Then run as a regular user on Void with util-linux and user namespaces enabled:

```sh
sh void/check-offline.sh
```

The check verifies the archive checksum, extracts into a fresh directory,
and builds and tests with an empty Cargo cache and an isolated network.
It writes the package and XBPS index to `dist/void/`. With runtime
dependencies already installed, use
`sudo xbps-install -i -R "$PWD/dist/void" nemo-de` to install from that
repository alone. Add `-f` to reinstall the same revision.

## Displays

Open **Settings → Display** to choose a connected display and change its
resolution, refresh rate, or scale. Select **Keep Changes** within 15 seconds
to save the new mode for future NemoDE sessions. The previous mode is restored
if you cancel or the confirmation expires.

## System monitor

Open **NemoDE System Monitor** from the application menu or run `nemo-de monitor`.
It shows CPU and memory history, swap, combined network traffic (excluding loopback),
and processes with search and sorting by CPU, memory, name or PID. CPU percentages
use total machine capacity. History covers two minutes at a two-second interval.
**End Process** asks for confirmation and sends SIGTERM with your current permissions.

## Screenshots

By default, press `Print` to capture the entire screen or `Shift+Print` to select an area.
NemoDE saves a PNG in the `Screenshots` folder under your Pictures directory,
copies it to the clipboard, and shows a notification with the saved path.
Press `Esc` to cancel area selection.

## Make it yours

Open the menu with `Super+Space` or Settings with `Super+S`. Set your theme,
wallpaper, default apps and keyboard shortcuts there. To change a shortcut,
select it under **Keyboard & Input**, press the new combination, then save.
If the shortcut is in use, Settings names its current action and lets you
reassign it or cancel. Use **Clear** to remove a shortcut or **Restore Default**
to restore it for that action. Use **Add Application Shortcut** to choose an
installed application and record a shortcut that launches it. Use
**Add Command Shortcut** to enter a shell command and bind it the same way. Use **Edit** on a custom
shortcut to change its application or command while keeping the same keys.
Keyboard layouts and variants come from the system XKB catalog and can be
searched by name or code. Change **Switch keyboard layout** under **Keyboard & Input** to use a different shortcut. If you prefer editing a file, use `~/.config/nemo-de/config.toml` and run `nemo-de apply` from the
session. If two active shortcuts use the same keys, `apply` reports the
conflict and leaves the generated files unchanged. Changing the order in
`keyboard_layout` selects the first layout. Applying unrelated changes keeps
the layout selected in the panel. The first time you apply settings after
upgrading from a version that did not track the configured order, NemoDE
starts with the first configured layout.

Wallpaper changes take effect at the next sign-in. Theme keys are also
written to your user GTK settings, so GTK apps in other sessions can pick them up.

Found a bug? [Open an issue](https://github.com/goldchell-bra7/nemo-de/issues)
with the steps to reproduce it and whether you signed in through a display
manager or a TTY. On Arch, include relevant lines from `journalctl --user -b`.
On Void, start the session from a TTY with
`nemo-de session >"$HOME/nemo-session.log" 2>&1` and check the log after logout.

[GPL-3.0-or-later](LICENSE)

## Offline builds and release packaging

Install the native dependencies in [the Arch recipe](packaging/arch/PKGBUILD)
and the build tools first. The archives include Rust crates only. Use GNU
make, GNU tar, xz, Bash, Rust and Cargo. From the project root run:

```sh
make dist
make check-offline
```

The first command uses the network or a populated Cargo cache. It writes
three archives to `dist/` along with SHA256SUMS and a standalone PKGBUILD.
Publish the source and vendor archives unchanged as release assets under
the GitHub tag matching the version (for example `v0.1.0`). The generated
recipe downloads both and verifies their hashes. For local packaging,
place both archives beside the generated PKGBUILD and run `makepkg`.
The recipe in `packaging/arch/` instead uses the checkout and fetches
locked dependencies during preparation.

The second command tests the generated recipe on Arch Linux. It needs
makepkg, util-linux and permission to create user and network namespaces.
It uses a temporary home, empty Cargo cache, fresh build directory and
no external network interface. It builds, tests and packages without
installing anything. The resulting Arch package is copied to `dist/`.
Set TMPDIR to a disk-backed directory with several
GiB free if needed.

For a standalone build on another distribution, unpack the full archive
on a machine with the required native libraries, headers and pkg-config.
Adjust the version to match the release:

```sh
tar -xf nemo-de-0.1.0-full.tar.xz
cd nemo-de
make build-offline
make test-offline
```

All archives extract under `nemo-de/`. Use a fresh directory for each
release. The source and vendor archives together provide the same files
as the full archive.
