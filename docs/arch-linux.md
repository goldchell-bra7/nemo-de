# NemoDE on Arch Linux

These instructions cover the current x86_64 checkout. The older 0.1.0
preview uses a different directory layout.

## Build and install

Install the build tools, then run the remaining commands from the root of
your NemoDE checkout as a regular user.

```sh
sudo pacman -Syu --needed base-devel git
cd packaging/arch
makepkg -si
```

The [PKGBUILD](../packaging/arch/PKGBUILD) lists the dependencies.
The first build needs network access to fetch Rust crates. No AUR packages
are required.

Choose **NemoDE** in a Wayland display manager or sign in on a TTY and run
`exec nemo-de session`. For startup problems, check `journalctl --user -b`.

## Optional components

- For audio, use PulseAudio or PipeWire with PulseAudio support. On a system
  without an audio server, install `pipewire-audio pipewire-pulse wireplumber`
  and sign in again.
- For Bluetooth, install `bluez` and `bluez-utils` and enable `bluetooth.service`.
- For X11 applications, install `xorg-xwayland`.

## Update or remove

From `packaging/arch/`, run `git pull --ff-only` and then `makepkg -Cfsi`
to rebuild from a clean source directory. To remove the package, run
`sudo pacman -R nemo-de`. Your personal settings remain in your home directory.

## Offline packaging

Prepare the [release archives](../README.md#offline-builds) first.
Install the native dependencies and place the generated `PKGBUILD`, source
archive and vendor archive together in a fresh directory. Run `makepkg -i`
there. The generated recipe verifies the hashes of both archives.

For a release, publish both archives unchanged under the GitHub tag
`v<version>` that matches the new package version. The generated recipe uses
that tag to locate the downloads.

To test the recipe from a checkout, run `make check-offline` in the project
root after `make dist`. This requires makepkg, util-linux and permission to
create user and network namespaces. The check builds and tests with an empty
Cargo cache and no external network interface. It writes the package to
`dist/` without installing it. Set `TMPDIR` to a disk-backed directory with
several GiB free if needed.
