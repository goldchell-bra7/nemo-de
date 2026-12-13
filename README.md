<div align="center">
  <img src="assets/nemode-start.svg" alt="NemoDE wave" width="92">
  <h1>NemoDE</h1>
  <p>A lightweight Wayland desktop for Arch Linux.</p>
  <p><a href="#try-nemode">Install</a> · <a href="#whats-inside">Features</a> · <a href="https://github.com/goldchell-bra7/nemo-de/issues">Report a bug</a></p>
</div>

![NemoDE on Arch Linux with its floating top panel and a terminal](assets/nemode-desktop.png)

<details>
<summary>See NemoDE with WhiteSur Dark</summary>

![NemoDE with WhiteSur Dark and three terminal windows](assets/nemode-desktop-whitesur.png)

</details>

NemoDE brings a familiar desktop to Wayland: a top panel, desktop icons, an
application menu, and graphical settings. The panel floats above regular
windows and sits flush with the screen edges when a window is maximized or
fullscreen.

**Current status:** Preview for Arch Linux x86_64.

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
- To update, run `git pull --ff-only` and `makepkg -Cfsi` in `nemo-de/arch`.
  To uninstall, run `sudo pacman -R nemo-de`. Your user settings stay in place.

</details>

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
session. Wallpaper changes take effect at the next sign-in. Theme keys are also
written to your user GTK settings, so GTK apps in other sessions can pick them up.

Found a bug? [Open an issue](https://github.com/goldchell-bra7/nemo-de/issues)
with the steps to reproduce it and whether you signed in through a display
manager or a TTY. Relevant lines from `journalctl --user -b` help with startup
issues.

[GPL-3.0-or-later](LICENSE)
