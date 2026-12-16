# Arch Linux Package

## Purpose

Use this runbook to build and install the `hitit-git` Arch Linux package.
`packaging/arch/PKGBUILD` gets the source from GitHub. The package installs
the `hitit` binary, a desktop file, the app icon, the license and the README.

The package builds the commit at the top of `main` on GitHub. It does not
build local commits that nobody pushed.

For the `.deb` and AppImage, see the [Linux packages](linux-packages.md) runbook.

## Prerequisites

- An Arch Linux system with `base-devel`.
- `rustup`. The package build installs the toolchain in `rust-toolchain.toml`.
  `rustup` conflicts with the Arch `rust` package.
- Network access to GitHub and crates.io during the build.

## Build And Install

1. Copy the `packaging/arch/PKGBUILD` file to an empty folder.
2. Go to that folder.
3. Run this command:

   ```bash
   makepkg -si
   ```

`makepkg -s` installs the packages in `depends` and `makedepends`. The `check()`
step runs `cargo test`. The tests need no display, no network and no local
data. Add `--nocheck` to skip the tests.

## Start

1. Start HitIt from the app menu, or run `hitit`.
2. On the first start, choose `Speakers of this computer (mpv)` in `Show player` to turn on sound.
   Install `mpv` first. Select `Test sound` to hear a tone.
3. Select `Continue` to open Music. Change this selection in Settings, Audio, Show player.
   `No sound` is for tests and cannot start a show.

## Update

1. Go to the folder that contains the PKGBUILD.
2. Use `makepkg -si` again. The package builds and installs the current `main` commit.

## Remove

Use `sudo pacman -R hitit-git` to remove the package.

## Optional Packages

`musicindex-live-publisher` and `musicindex-mixxx-now-playing` are different
packages (ADR 0129). The Show page needs them on this machine only when the
publisher runs on this machine. Install `musicindex-live-publisher` to control
event targets and the `musicindex-live-publisher` user services from the Show
page. Install `musicindex-mixxx-now-playing` for a Mixxx show: it gives the
`mixxx-now-playing` user services and `setup-mixxx-musicindex`. A publisher on a remote
host needs `openssh` on this machine. The
[broadcast operations](broadcast-operations.md) runbook tells how to operate
the chain.

`flac` or `ffmpeg` converts WAV downloads. `mpv` is the playback driver.
`butt` is the stream encoder.

## For Package Maintainers

### Package Options

The PKGBUILD sets `options=('!lto')`. The makepkg default adds `-flto=auto` to
`CFLAGS`. The cc crate compiles the bundled SQLite and aws-lc C sources with
these flags. The result is GCC LTO bitcode, and the Rust linker cannot read it.
Without `!lto`, the link stops with `undefined symbol` errors for SQLite and
aws-lc.

### Package Checks

Run these commands in the folder of the PKGBUILD after a change to the
PKGBUILD:

```bash
namcap PKGBUILD
namcap hitit-git-*.pkg.tar.zst
```
