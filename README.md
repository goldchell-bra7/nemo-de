# NemoDE

NemoDE is a lightweight Wayland desktop environment for Arch Linux. It uses
labwc for windows and workspaces, Waybar for the panel, PCManFM-Qt for desktop
icons, and Thunar for browsing files. The application menu and settings are
written in Rust and GTK 4.

This is a preview for **Arch Linux x86_64**. Try it in a VM first. It installs as
a separate session you can choose at sign-in.

## Install on Arch Linux

On an up-to-date Arch installation, install the build tools, then clone and build
the package:

```sh
sudo pacman -Syu --needed base-devel git
git clone https://github.com/goldchell-bra7/nemo-de.git
cd nemo-de/arch
makepkg -si
```

Run `makepkg` as your regular user. It will ask for administrator access to install
the dependencies and the finished package. The first build needs internet access
to fetch Rust dependencies. The AUR is not needed.

If the VM has no audio server yet, install PipeWire support and sign in again.
Keep your existing audio setup if you already use PulseAudio or PipeWire:

```sh
sudo pacman -S --needed pipewire-audio pipewire-pulse wireplumber
```

Log out and choose **NemoDE** in a Wayland-capable display manager. If you don't
have a display manager, sign in on a TTY and run `exec nemo-de session`. Start it
from the TTY itself, outside any existing graphical session.

To update, run `git pull --ff-only` and `makepkg -Cfsi` in `nemo-de/arch`. To remove
NemoDE, run `sudo pacman -R nemo-de`. User settings stay in your home directory.

## First run

| Action | Where to find it |
| --- | --- |
| Open the app menu | NemoDE icon or `Super+Space` |
| Open settings | Gear icon or `Super+S` |
| Open files or a terminal | `Super+E` or `Super+Enter` |
| Switch workspaces | `Super+1` through `Super+4` |
| Open the calendar | Click the clock |
| Change volume | Click the speaker for the slider, scroll over it, or right-click to mute |
| Change keyboard layout | Click the layout label after enabling multiple layouts in Settings, or press `Alt+Shift` |
| Copy a screenshot | `Print` for the screen, `Shift+Print` for a region |
| Lock or sleep | `Super+L` locks. **Sleep** in the app menu locks before suspending |

After waking from sleep, enter your sign-in password in the lock screen.
To show the active layout code in the panel, install
[xkb-monitor](https://github.com/drougas/xkb-monitor#installation) separately.
Without it, the layout menu still works under the label `KB`.

## Settings

Open **Settings** to change the theme, icons, cursor, wallpaper, shortcuts and
default applications. NemoDE stores its preferences in
`~/.config/nemo-de/config.toml`. If you edit that file yourself, run
`nemo-de apply` from the NemoDE session.

The panel, window decorations and desktop menu update after a theme change.
Some open apps need to be reopened. Wallpaper changes take effect at the next
sign-in. NemoDE generates component configs under
`~/.config/nemo-de/generated/` and updates theme keys in your GTK 3 and GTK 4
user settings. Those GTK settings also affect GTK apps in your other sessions.

## What to test in a fresh VM

1. Install with `makepkg -si`, then sign in to NemoDE.
2. Open an app from the panel. Change the theme and wallpaper, then sign out and
   back in to check that the changes persist.
3. Try volume, the calendar and keyboard switching. Lock and unlock the session.
   If the VM supports suspend, test sleep and wake as well.
4. Sign out and remove the package with `sudo pacman -R nemo-de`.

If something fails, report the Arch kernel and package versions, your display
manager or TTY setup, and the steps that reproduce it in the
[issue tracker](https://github.com/goldchell-bra7/nemo-de/issues). For a session
that fails to start, include any relevant lines from
`journalctl --user -b`.

NemoDE is licensed under [GPL-3.0-or-later](LICENSE).
