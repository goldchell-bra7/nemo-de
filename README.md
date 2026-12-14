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

## Supported distributions

| Distribution | Architecture | Status | Installation |
| --- | --- | --- | --- |
| Arch Linux | x86_64 | Preview | [PKGBUILD](docs/arch-linux.md) |
| Void Linux | x86_64 glibc | Experimental | [XBPS](docs/void-linux.md) |

This README describes NemoDE **0.2.0** (in development). The **0.1.0** preview was built
for Arch Linux. See the [changelog](CHANGELOG.md) for changes since that release.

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

Start in the root of a NemoDE checkout that includes the `packaging/`
directory. Follow the guide for your distribution to install dependencies.

- **[Arch Linux](docs/arch-linux.md)** — install the build tools, then run
  `makepkg -si` in `packaging/arch/`.
- **[Void Linux](docs/void-linux.md)** — install the build dependencies, run
  `sh packaging/void/build-package.sh` and install from the local XBPS repository.
  Check that D-Bus and elogind are enabled before signing in.

Select **NemoDE** in a Wayland display manager or run `exec nemo-de session`
from a TTY. Open the application menu with `Super+Space` and Settings with `Super+S`.

## Panel controls

- **Network** shows interface addresses with dhcpcd or static networking.
  With NetworkManager and `nmcli`, you can also select a Wi-Fi network.
  **Network tools** opens the available network manager's client.
- **Bluetooth** lets you toggle adapters and reconnect paired devices.
  Use **Settings → Bluetooth** to discover, pair or forget devices through BlueZ.
- **Keyboard layout** shows the active layout when
  [xkb-monitor](https://github.com/drougas/xkb-monitor#installation)
  is installed in `/usr/local/bin` or `~/.local/bin`. Otherwise it shows `KB`.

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

Open Settings to change the theme, wallpaper, default apps and keyboard shortcuts. To change a shortcut,
select it under **Keyboard & Input**, press the new combination, then save.
If the shortcut is in use, Settings names its current action and lets you
reassign it or cancel. Use **Clear** to remove a shortcut or **Restore Default**
to restore it for that action. Use **Add Application Shortcut** to choose an
installed application and record a shortcut that launches it. Use
**Add Command Shortcut** to enter a shell command and bind it the same way.
Use **Edit** on a custom shortcut to change its application or command while keeping the same keys.
Keyboard layouts and variants come from the system XKB catalog and can be
searched by name or code.
Change **Switch keyboard layout** under **Keyboard & Input** to use a different shortcut.

If you prefer editing a file, use `~/.config/nemo-de/config.toml` and run `nemo-de apply` from the
session. If two active shortcuts use the same keys, `apply` reports the
conflict and leaves the generated files unchanged. Changing the order in
`keyboard_layout` selects the first layout. Applying unrelated changes keeps
the layout selected in the panel. The first time you apply settings after
upgrading from a version that did not track the configured order, NemoDE
starts with the first configured layout.

Wallpaper changes take effect at the next sign-in. Theme keys are also
written to your user GTK settings, so GTK apps in other sessions can pick them up.

## Offline builds

A full archive includes the source and Rust dependencies. Install the native
build tools, libraries and headers for your distribution first. For package
installation, runtime dependencies must also be available locally.

To prepare the archives from a checkout, run `make dist` with GNU make,
GNU tar, xz, Bash, Rust and Cargo. This step requires network access or a
populated Cargo cache. The command writes three archives, `SHA256SUMS` and
a standalone Arch `PKGBUILD` to `dist/`.

For a standalone build, place the full archive in an empty directory and run
the following commands after verifying its checksum.

```sh
tar -xJf nemo-de-*-full.tar.xz
cd nemo-de
make build-offline
make test-offline
```

As an alternative to the full archive, extract the source and vendor archives
together into the same empty directory. For distribution packages,
see [Arch offline packaging](docs/arch-linux.md#offline-packaging) or
[Void offline packaging](docs/void-linux.md#offline-packaging).

## Reporting problems

[Open an issue](https://github.com/goldchell-bra7/nemo-de/issues) with your
distribution, package version or commit, sign-in method and steps to reproduce
the problem. The installation guides explain where to find startup logs.

[GPL-3.0-or-later](LICENSE)
