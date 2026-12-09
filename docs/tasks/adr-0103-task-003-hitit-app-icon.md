# ADR 0103 Task 003: The HitIt App Icon

Status: Done

## Goal

Install the new HitIt app icon in each Linux package. The window, the menu entry and the launcher show the new icon.

## Authority

- [ADR 0103](../adr/0103-the-linux-packages-and-the-release-workflow.md) Decisions 2 and 3: the files that each package installs.
- Operator request of 2026-12-09, through the orchestrator: use the new HitIt app icon.
- Orchestrator choice, 2026-12-09: use the dark icon. The light icon stays only in musicindex-assets.

## Recorded Facts

- The source is musicindex-assets commit `f029c2d`: `brand/hitit-icon-dark.svg` and `brand/hitit-icon-dark-1024.png`.
- `Cargo.toml` `[package.metadata.deb]` and `packaging/arch/PKGBUILD` install `src/assets/music_network_logo.png` as `usr/share/icons/hicolor/512x512/apps/hitit.png`.
- `packaging/appimage/build-appimage.sh` installs the same PNG as `hitit.png` in the AppDir.
- `packaging/arch/hitit.desktop` has `Icon=hitit`. `src/app/bootstrap.rs` sets `app_id` to `hitit` in `WindowOptions`. The window gets its icon from the desktop file. The app sets no window icon of its own.
- Two tests use `music_network_logo.png` only as PNG bytes: `src/media/image_cache.rs` and `src/application/queries/images.rs`. No entry point uses the file.
- The musicindex logo in the app is `src/assets/music_network_logo_vectorized.svg` with `logo_frame.rs`. It does not change.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Desktop file | reuse | `packaging/arch/hitit.desktop` | `Icon=hitit` names the icon. |
| Deb asset list | extend | `Cargo.toml` | Change the PNG source and add the SVG. |
| Arch package | extend | `packaging/arch/PKGBUILD` | Change the PNG source and add the SVG. |
| AppDir script | extend | `packaging/appimage/build-appimage.sh` | Change the PNG source. |

## Required Changes

1. Copy `brand/hitit-icon-dark.svg` and `brand/hitit-icon-dark-1024.png` from musicindex-assets `f029c2d` to `src/assets/`. Do not change their bytes.
2. Make `src/assets/hitit-icon-dark-512.png`, a 512 x 512 PNG made from `hitit-icon-dark-1024.png`.
3. `Cargo.toml` and `packaging/arch/PKGBUILD`: install the 512 px PNG as `usr/share/icons/hicolor/512x512/apps/hitit.png`, and the SVG as `usr/share/icons/hicolor/scalable/apps/hitit.svg`.
4. `packaging/appimage/build-appimage.sh`: install the 512 px PNG as `hitit.png`.
5. The two tests use `hitit-icon-dark-512.png` as their PNG bytes.
6. Delete `src/assets/music_network_logo.png`.

## Do Not Change

- `src/assets/music_network_logo_vectorized.svg` and `logo_frame.rs`.
- `src/assets/tokens.json`.

## Acceptance Criteria

Mechanical:

1. `cmp` shows that the two copied files equal the files of musicindex-assets `f029c2d`.
2. `file` shows that `hitit-icon-dark-512.png` is a 512 x 512 PNG.
3. `grep` finds no `music_network_logo.png` in `Cargo.toml`, `packaging/` or `src/`.
4. The full gate passes.

Visual:

1. The installed 512 px PNG shows the dark HitIt icon. A render of the PNG is sufficient when the test display cannot show the launcher.
