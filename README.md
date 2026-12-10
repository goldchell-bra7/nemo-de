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
cd nemo-de/arch
makepkg -si
```

Run `makepkg` as a regular user. After installation, choose **NemoDE** on the
sign-in screen. On systems without a display manager, sign in on a TTY and run
`exec nemo-de session`.

<details>
<summary>Audio, layout indicator, updates and removal</summary>

- Volume controls work with PulseAudio or PipeWire's PulseAudio server. On a
  system with no audio setup, install `pipewire-audio pipewire-pulse wireplumber`
  and sign in again.
- [xkb-monitor](https://github.com/drougas/xkb-monitor#installation) displays
  the active layout code in the panel. Building it creates a binary that you
  can install in `/usr/local/bin` or `~/.local/bin`. The layout menu shows
  `KB` until the panel finds the executable.
- To update, run `git pull --ff-only` and `makepkg -Cfsi` in `nemo-de/arch`.
  To uninstall, run `sudo pacman -R nemo-de`. Your user settings stay in place.

</details>

### Void Linux x86_64 (glibc)

Build an XBPS package as a regular user on an up-to-date Void installation:

```sh
sudo xbps-install -Su
sudo xbps-install -S git gcc make rust cargo pkg-config gtk4-devel gtk4-layer-shell-devel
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

## Make it yours

Open the menu with `Super+Space` or Settings with `Super+S`. Set your theme,
wallpaper, default apps and keyboard shortcuts there. If you prefer editing a
file, use `~/.config/nemo-de/config.toml` and run `nemo-de apply` from the
session. Wallpaper changes take effect at the next sign-in. Theme keys are also
written to your user GTK settings, so GTK apps in other sessions can pick them up.

Found a bug? [Open an issue](https://github.com/goldchell-bra7/nemo-de/issues)
with the steps to reproduce it and whether you signed in through a display
manager or a TTY. Relevant lines from `journalctl --user -b` help with startup
issues.

[GPL-3.0-or-later](LICENSE)
