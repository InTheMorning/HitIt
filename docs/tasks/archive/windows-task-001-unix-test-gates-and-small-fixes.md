# Windows Task 001: Unix Test Gates And Small Fixes

Status: Implemented - 2026-12-18. The agent checks are Green. There is no visual check.

## Goal

The test code of HitIt compiles on a target that is not Unix. Three small run-time faults on Windows are corrected. The behavior on Linux does not change.

## Authority

- The orchestrator sent this work on 2026-12-18 at the request of the operator. The source is the Windows report in musicindex-research, commit `57dd629`, `research_notes/windows/README.md`, sections "HitIt: The Blockers" and "Phase 1".
- The operator did not make a decision about Windows support. Thus this task needs no ADR: it changes no Linux behavior and no architecture. Do not write a Windows platform ADR. Do not change the mpv driver, `src/broadcast/tokens.rs`, the host model of ADR 0113 or the Studio rules of ADR 0123.
- The `rust-dev` skill applies to each Rust change.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Encoder status | extend | `src/broadcast/encoder.rs` | It finds the `butt` binary and reads the process names. Add the Windows rules next to the Linux rules. |
| Path expansion | extend | `src/config.rs` | `normalize_music_dir` and `normalize_flac_path` expand `~`. Add the Windows prefix `~\`. |
| Unix test stubs | reuse | `src/startup.rs` | The tests keep their Unix stubs. Only a `#[cfg(unix)]` gate is added. |

## Required Changes

1. **The Unix test gates.** Each test that uses a Unix-only item gets `#[cfg(unix)]`, on the test function or on the `use` line and each test that needs it. A Unix-only item is `std::os::unix`, a `/bin/sh` stub, or a Unix socket. The report names these places. Examine each line number again at the current HEAD:
   - `src/startup.rs:516` and `:517` (`MpvDriver::with_runtime_dir`)
   - `src/track_compare/retained.rs:205` (`std::os::unix::fs::symlink`)
   - `src/application/conversion_recovery.rs:593` and `:651`
   - `src/subscribe_service/materialization.rs:522` and `:762`
   - `src/view_models/startup/correction.rs:513` and `:538`

   Search all of `src/` and `tests/` for other `std::os::unix` uses in test code, and gate them too. Do not gate production code in this task. Report each production use of a Unix-only item that you find, with its file and line.
2. **Line endings.** Add `.gitattributes` with `* text=auto eol=lf`. The architecture tests compare source text, so a Windows checkout must keep LF. Run `git ls-files --eol` and report each file that the attribute would change. Do not change the line endings of a file.
3. **The `butt` status** (`src/broadcast/encoder.rs`, near `binary_is_present`, `process_name_of` and `running_process_names`):
   - On Windows, `binary_is_present` also tries each extension of `PATHEXT` when the name has no extension.
   - On Windows, a path with `\` or `/` is a path, and `process_name_of` splits on both separators.
   - `running_process_names` reads `/proc` only on Linux (`cfg(target_os = "linux")`). On each other target it returns `None`.
   - Use `cfg` gates or a parameter for the platform, so that a Linux test can examine the Windows rules. A pure function that takes the separator set and the `PATHEXT` value is one method.
   - The Linux behavior stays the same.
4. **The home folder.** `normalize_music_dir` and `normalize_flac_path` in `src/config.rs` also expand `~\` on Windows. On Linux, `~\` stays a literal name, as before. Use one shared helper for the two functions, because the two functions have the same `~` code now.

## Do Not Change

- No change of Linux behavior. No change of a test that runs on Linux, other than a `cfg` gate.
- No change of `src/playback_driver/`, `src/broadcast/tokens.rs` or `src/broadcast/control.rs`.
- No new dependency in `Cargo.toml`.
- No `git commit`, `git add` or `git stash`.

## Acceptance Criteria

Mechanical:

- M1: no test in `src/` or `tests/` uses `std::os::unix` without a `#[cfg(unix)]` gate. A search proves it, and the report gives the search command.
- M2: `.gitattributes` holds `* text=auto eol=lf`. `git ls-files --eol` shows no file that changes.
- M3: a test proves that the Windows rule finds `butt.exe` for the name `butt` with `PATHEXT=.COM;.EXE`, and splits `C:\Tools\butt.exe` to `butt.exe`.
- M4: a test proves that the Windows rule expands `~\Music` to the home folder joined with `Music`, and that the Linux rule keeps `~\Music` as a literal path.
- M5: the existing encoder and config tests pass with no change.
- M6: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --bin hitit` pass.

There is no visual criterion. This task changes no screen.

## Test Commands

- `cargo test --lib broadcast::encoder`
- `cargo test --lib config`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

Use `set -o pipefail` for each command that you pipe.

## Report

Give the files changed, the tests of M3 and M4 by name, the search of M1, the result of `git ls-files --eol`, and each production use of a Unix-only item that you found.

A delegate does not commit. It leaves its change in the working tree and reports it. Write each comment and the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`). Put big files in `target/`, not in `/tmp`.

## Stop And Ask

- Stop if a change needs an architecture choice, for example a new trait for a platform.
- Stop if a Linux test must change for a reason other than a `cfg` gate.

## Result - 2026-12-18

The main session examined the diff and ran the checks.

- M1: Green. The Windows check below compiles each test target, so no test uses a Unix-only item without a `cfg(unix)` scope.
- M2: Green. `git ls-files --eol` shows no file with CRLF.
- M3: Green. Test `broadcast::encoder::tests::windows_binary_extensions_and_process_separators`.
- M4: Green. Test `config::tests::windows_home_prefix_expands_and_unix_keeps_literal`.
- M5 and M6: Green. `cargo test` passed 3,719 library tests, 428 guards and the CLI version test.

### Windows Compile Check

Command, with the rust-std of `x86_64-pc-windows-gnu` 1.97.1 in a local sysroot:

```bash
RUSTFLAGS="--sysroot target/wincheck/sysroot" CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc cargo check --target x86_64-pc-windows-gnu --target-dir target/wincheck/target --all-targets
```

- With the pinned musicindex-lib `fd5b0d3`, `musicindex-convert` does not compile (`std::os::unix`, `std::os::fd`). musicindex-lib `ffd2899` corrects it. That commit is not pushed, so the pin stays.
- With a command-line patch to the local `ffd2899` of `musicindex-convert`, HitIt compiles with 0 errors and 10 warnings. The patch changed no file.
- The 10 warnings are code that only Linux uses. They would stop `cargo clippy -- -D warnings` on Windows:
  - `src/ui/primitives/primary_selection.rs:6`, `:10`, `:22` and `:115`: unused imports and variables.
  - `src/playback_driver/mod.rs:29` and `:35`: `PlaybackPurpose` and `as_str` are not used.
  - `src/startup/fixture.rs:86`: `playback_runtime_directory` is not used.
  - `src/db/maintenance.rs:471` and `src/db/maintenance/preservation.rs:241`: a `mut` that is not necessary.

### Production Uses Of Unix-Only Items

These compile on Windows, but each has its own Windows behavior to decide in a later task: `src/db/maintenance.rs`, `src/db/maintenance/preservation.rs`, `src/db/maintenance/restore.rs`, `src/config/correction.rs`, `src/config.rs:1061`, `src/track_compare/retained.rs`, `src/broadcast/registry.rs:435`, `src/broadcast/tokens.rs` and `src/playback_driver/mpv.rs`.
