# musicindex-lib Task 001: Pin ffd2899 And The Fetch Guard

Status: Implemented - 2026-12-19. The agent checks are Green. There is no visual check. The open point for the operator stays open.

## Goal

HitIt uses musicindex-lib `ffd2899947dda6c623ffd295ca3445489ca30731` and stophammer-parser `af314fba95be2322ab7626c8bcd53ab4d39cc340`. Each feed fetch and each download of HitIt uses the fetch guard of musicindex ADR 0136 with its defaults: only public addresses, and the default body limit. The tests permit their test servers at 127.0.0.1. The build holds one version of the RSS parser.

## Authority

- musicindex ADR 0136 R-PUBLIC-1 item 3: an app turns on the internal setting only for a source that the operator controls, "for example a test server on 127.0.0.1". The ADR 0136 Consequences section: "A source on a local network fails until the app turns on the internal setting for it."
- The orchestrator sent this task on 2026-12-18 and gave the three decisions from the records:
  1. The test servers set `internal_addresses: true`. Production code keeps the default `false`.
  2. Each feed fetch and each download of HitIt permits only public addresses. This task adds no LAN setting.
  3. HitIt moves stophammer-parser from `f3de2e2` to `af314fb`, the version of musicindex-lib `ffd2899`. `af314fb` adds only the item `podcast:chapters` URL and type.
- Main session choice: `src/http_client.rs` owns the guard setting, because AGENTS.md puts the construction of each blocking HTTP client in that file. One constant gives the setting: `true` in a test build of the crate, `false` in each other build.
- The section "The Pin Of musicindex-lib Stays At `fd5b0d3`" of `docs/tasks/archive/windows-task-001-unix-test-gates-and-small-fixes.md` gives the failures of the first try.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| HTTP clients | extend | `src/http_client.rs` | `feed_fetch` builds the feed client. Add the guard constant, the reader config and the download client here. |
| Enclosure download | extend | `src/track_compare.rs` | It calls `musicindex_fetch::enclosure_client` at line 458. It gets the client from `src/http_client.rs`. |
| Public playlist copy | extend | `src/public_playlist_copy.rs` | It builds a `ReaderConfig` at line 98. It gets the config from `src/http_client.rs`. |
| Client guard | extend | `tests/architecture_tests.rs` | Add a guard that no other file sets the guard or builds a musicindex-fetch client. |

## Required Changes

1. **The pins.** In `Cargo.toml`, replace each `fd5b0d3add1e82f73c25ce23a614f28475c3721f` with `ffd2899947dda6c623ffd295ca3445489ca30731`. Replace the stophammer-parser rev `f3de2e2a08ee34f3d9264c2d3a1900bc2788751e` with `af314fba95be2322ab7626c8bcd53ab4d39cc340`. Run `cargo update -p musicindex-convert` and `cargo update -p stophammer-parser`. After the update, `Cargo.lock` holds one `stophammer-parser` entry.
2. **The guard constant.** In `src/http_client.rs`, add one private constant, for example `const INTERNAL_ADDRESSES: bool = cfg!(test);`. Its doc comment cites musicindex ADR 0136 R-PUBLIC-1 item 3 and says that only the test servers at 127.0.0.1 need it.
3. **The feed reader config.** In `src/http_client.rs`, add `pub(crate) fn feed_reader_config(min_interval: Duration, musicindex_base_url: String) -> musicindex_fetch::ReaderConfig`. It sets the user agent and `internal_addresses: INTERNAL_ADDRESSES`, and `..ReaderConfig::default()` gives the other fields. `feed_fetch` and `src/public_playlist_copy.rs` use this function.
4. **The download client.** In `src/http_client.rs`, add `pub(crate) fn enclosure_client() -> Result<musicindex_fetch::EnclosureClient, musicindex_fetch::DownloadError>`. It calls `musicindex_fetch::enclosure_client_with` with an `EnclosureConfig` that has the HitIt user agent and `internal_addresses: INTERNAL_ADDRESSES`. `src/track_compare.rs` uses this function. Examine the `EnclosureConfig` fields at `ffd2899` before you write it.
5. **The parser.** If `af314fb` adds a field that HitIt builds or matches exhaustively, add the field with its empty value. Do not show the chapters in this task.
6. **The guard test.** In `tests/architecture_tests.rs`, add a guard: no file in `src/` other than `src/http_client.rs` contains `internal_addresses`, `enclosure_client(`, `enclosure_client_with(`, `HttpFetch::new(` or `ReaderConfig {`. The failure message names musicindex ADR 0136 R-PUBLIC-1 and the fix: "Get the client or the config from src/http_client.rs."

## Do Not Change

- No LAN setting, no config field and no screen.
- No change of a test other than the changes that the new client functions need.
- No `git commit`, `git add` or `git stash`.

## Acceptance Criteria

Mechanical:

- M1: `Cargo.toml` holds no `fd5b0d3` and no `f3de2e2`. `cargo tree -i stophammer-parser` shows one version.
- M2: the new guard of item 6 passes, and it fails when a file outside `src/http_client.rs` holds `internal_addresses`. Prove the failure once with a temporary change, then remove the change.
- M3: a unit test in `src/http_client.rs` proves that `feed_reader_config` and the enclosure config give `internal_addresses == INTERNAL_ADDRESSES`, and that the other `ReaderConfig` fields except the user agent, the interval and the base URL equal the defaults.
- M4: the 20 download tests that failed in the first try pass. Examples are `track_compare::tests::downloads_selected_mp3_to_local_path` and `subscribe_service::tests::adr_0116_task_007_release_downloads_present_rss_items`.
- M5: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --bin hitit` pass.
- M6 (main session): `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` passes with no local patch.

Manual check that replaces a test: a test build cannot prove that a release build has `INTERNAL_ADDRESSES == false`, because the constant is `cfg!(test)`. The main session reads the constant in the diff.

There is no visual criterion. This task changes no screen.

## Test Commands

- `cargo test --lib http_client`
- `cargo test --lib track_compare`
- `cargo test --lib subscribe_service`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

Use `set -o pipefail` for each command that you pipe.

## Open For The Operator

- A feed or an enclosure on a local network fails with this guard (musicindex ADR 0136 Consequences). A HitIt setting that permits a LAN source is a separate operator choice. This task adds none.

## Report

Give the files changed, the tests of M3 by name, the result of M2 with the temporary failure, the `cargo tree -i stophammer-parser` output and each parser field that you added.

A delegate does not commit. It leaves its change in the working tree and reports it. Write each comment and the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`). Put big files in `target/`, not in `/tmp`.

## Stop And Ask

- Stop if a test can reach 127.0.0.1 only with a change of production behavior.
- Stop if `af314fb` changes a parse result that a HitIt test asserts.
- Stop if the guard of item 6 matches a production file that must build a client for a reason that this task does not name.

## Result - 2026-12-19

A ChatGPT run (`gpt-6.1-sol`, effort `medium`) made the change. The main session examined the diff and ran the checks.

- M1: Green. `cargo tree -i stophammer-parser` shows one version, `af314fb`.
- M2: Green. The guard is `musicindex_adr_0136_fetch_guard_has_one_owner`. The run reports that a temporary `internal_addresses` line made it fail.
- M3: Green. Tests `http_client::tests::adr_0136_feed_reader_config_keeps_the_guard_and_defaults` and `http_client::tests::adr_0136_enclosure_config_keeps_the_guard_and_default_limit`.
- M4 and M5: Green. `cargo test` passed each library test, each guard and the CLI version test.
- M6: Green. `cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings` passes with no local patch.
- Manual check: the main session read `const INTERNAL_ADDRESSES: bool = cfg!(test);` in `src/http_client.rs`.
- `af314fb` needed no new field in HitIt.
