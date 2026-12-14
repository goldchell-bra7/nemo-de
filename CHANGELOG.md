# Changelog

## 0.2.0 (unreleased)

### Added

- Experimental support for Void Linux on x86_64 with glibc, including XBPS
  packaging, D-Bus session startup and power controls through elogind.
- Network and Bluetooth controls in the panel and Settings.
- Display settings with a 15-second confirmation window and automatic rollback.
- A system monitor with resource history, process search and process management.
- Keyboard shortcut recording, conflict resolution and shortcuts for apps
  and shell commands. Layouts and variants come from the system XKB catalog.
- Offline build archives and isolated packaging checks for Arch Linux and Void Linux.

### Changed

- Screenshots are saved to disk and copied to the clipboard. A notification
  shows the saved path.
- Distribution packaging now lives in `packaging/arch/` and `packaging/void/`.

### Fixed

- The wallpaper chooser works in sessions without a desktop portal.
- On Void, PCManFM-Qt can start without the GTK 3 platform theme that caused
  the desktop to hang before drawing the wallpaper.

## 0.1.0 — Arch Linux preview

- Wayland desktop based on labwc with a Waybar panel, application launcher,
  desktop icons, four workspaces and appearance settings.
