# ADR 0130 Task 001: The Node Address And The Service Bases

## Status

Implemented - 2026-12-21. The service list of `https://musicindex.org` gives
`"index": "https://api.musicindex.org"` (orchestrator, 2026-12-21). The main
session walked V1 and V2 on Xvfb on 2026-12-21, and both were Green. The
operator checks V1 and V2 are open in section 76 of
[the pending human checks](../pending-human-checks.md).

## Goal

The setting "Music Index endpoint" becomes "Node address", with three
overrides. HitIt gets its index base from the service list of the node, keeps
the last good bases, and checks a new node before Save. No source file holds a
fixed index host or image cache host.

## Authority

[ADR 0130](../adr/0130-the-node-address-gives-the-service-bases.md) owns each
rule of this task. It applies musicindex ADR 0157 R-NODE-1 to R-NODE-7. Read
ADR 0130 fully before you start. Use its words and its error lines without a
change. [ADR 0118](../adr/0118-settings-has-a-tab-row-and-one-save-bar.md) owns
the Save bar, and [ADR 0120](../adr/0120-a-required-field-has-a-red-mark.md)
owns the required mark and the error line. ADR 0040 owns the runtime actors.
ADR 0058 owns the HTTP clients.

The `rust-dev` and `drunk-user-design` skills apply. Write each comment in
Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and
reports. An implementer makes no architecture decision. If a rule of ADR 0130
does not fit the code, stop and report. `/tmp` is a RAM disk: put no file of
more than 100 MB there, and delete your temporary files at the end. Do not
run the desktop app. Do not change `src/assets/tokens.json`.

## Recorded Facts

Each fact is from HitIt `a0e9a2f`, read on 2026-12-21 by the main session and
a Claude search. Line numbers can move.

- musicindex-lib `1e3209f` has the crate `musicindex-node` in the folder
  `node/` (package name `musicindex-node`). Its API: `DEFAULT_NODE`,
  `check_base(&str) -> Result<String, AddressError>`,
  `service_list_url(&str)`, `parse_service_list(&[u8])`,
  `node_services(node, &ListResponse, &Overrides) -> Result<Services, ServicesError>`,
  `ListResponse::{Body, NotFound, Failed}`, `Overrides`, `Services`,
  `Service`, `ServiceListError`, `ServicesError`. `ffd2899` (the current pin
  of each musicindex-lib crate in `Cargo.toml`) is an ancestor of `1e3209f`.
- `src/config.rs`: `MusicIndexEndpoint` (line 371), the snapshot field
  `musicindex_endpoint` (line 553), its decode (lines 845-858), the default
  in `default_config_toml` (line 1521), `save_app_settings` (lines
  1210-1249), `load_musicindex_endpoint` (line 1175) and
  `normalize_musicindex_endpoint` (line 1381). `decode_field` (line 600) and
  `optional_path` are the examples of an optional field. `app_cache_dir`
  (line 978). The data folder holds `hitit.sqlite` (line 1460).
- `src/api.rs:11` `DEFAULT_BASE_URL`, and line 1090 uses it.
  `node_capabilities` (line 1165) calls `get_json`. Its callers are
  `src/application/queries/node_sorts.rs:40` and
  `src/application/queries/search.rs:587`.
- `src/http_client.rs`: `document()` (line 113) is the blocking client for a
  small JSON request.
- `src/view_models/settings.rs`: the field `Endpoint` (line 160), its label
  (line 232), its help (line 249), `DRAFT_FIELDS` (line 200),
  `endpoint_required` (line 373), `edit_actions` (lines 565-587),
  `save_off_cause` (lines 591-595), the touch, blur and change methods (lines
  598-615). The test `adr_0120_save_is_off_while_the_endpoint_is_empty`
  (lines 694-719) is the example of a test.
- `src/app.rs`: the endpoint input (lines 592-598, placeholder at line 595),
  and `TopApp::save_settings` (lines 1665-1720). The save is synchronous on
  the UI thread and makes no network call. On success it sets
  `self.musicindex_endpoint` and calls `library.set_musicindex_endpoint`
  (`src/library/app_impl.rs:1674`).
- `src/app/settings.rs`: `render_settings` (line 329), the endpoint row (lines
  439-445), Use Defaults (lines 266-268) and the reload after a correction
  (lines 299-309).
- `src/startup.rs:525` makes the `MusicIndexEndpoint` for the app.
- `src/runtime/saved_search_counts.rs:102-134` is the model of an actor:
  `session.spawn_actor`, a `watch` channel for snapshots and `spawn_blocking`.
- The relay base: `src/app/show.rs:2418` calls
  `config::load_musicindex_endpoint` for `BroadcastRegistry`.
  `src/cli.rs:238-258` gives `configured_musicindex_client`,
  `configured_musicindex_endpoint` and `configured_broadcast_registry`. The
  CLI commands `hitit liveitem latest` and `hitit liveitem health` call the
  relay route `INDEX/v1/liveitems/...` with the index base.
- The provider identity: `src/feed_service.rs` (lines 120, 433 and 501),
  `src/api.rs:1518` and `src/library/app_impl.rs:2963` take the index base as
  `provider_identity`.
- Fixed hosts outside tests: `src/api.rs:11`, `src/config.rs:853` and `1521`,
  `src/app.rs:595`, `src/app/settings.rs:268`,
  `src/view_models/settings.rs:249`. `src/config.rs:2371` holds
  `"api.musicindex.org/"`. Read it, and if it is in a test module, it stays.
  The page links in `src/view_models/musicindex_link.rs` and
  `src/ui/composites/identity_action.rs` stay (ADR 0130 Decision 7 item 2).
- Docs with the old host: `README.md:89`,
  `docs/runbooks/settings-foundation-check.md:147`,
  `docs/runbooks/broadcast-operations.md:50-51`,
  `docs/runbooks/workflows.md:352`.

## Base components

| Component | Status | Location | Reason |
| --- | --- | --- | --- |
| Address check and service bases | reuse | ~/build/musicindex-lib/node/src/lib.rs | ADR 0157 R-NODE-5 gives the one shared check. HitIt has no copy. |
| Blocking HTTP client | reuse | src/http_client.rs | ADR 0058: each blocking client comes from this file. |
| Capabilities request | extend | src/api.rs | `node_capabilities` exists. Extend it only to give the HTTP status of a failed answer. |
| Config fields and save | extend | src/config.rs | The key `musicindex_endpoint` stays. Add the three override keys. |
| Settings view model | extend | src/view_models/settings.rs | The draft, the Save bar and the required mark exist. |
| Settings screen | extend | src/app/settings.rs | The section Music Index exists. |
| Runtime actor | reuse | src/runtime/saved_search_counts.rs | The model of a background read with a `watch` snapshot. |
| Stored bases file | new | src/node_services.rs | Searched src/config.rs, src/config/, src/startup/ and src/http_client.rs: no store of a small JSON state file in the data folder. Searched ~/build/musicindex-lib node and fetch crates: they make no file I/O (ADR 0121 R-IO-1). |

## Steps

1. In `Cargo.toml`, pin each musicindex-lib crate to
   `1e3209f89bdb8d770eaca0e1d54dca2177c312ee`, and add
   `musicindex-node` at the same rev. Update `Cargo.lock`.
2. Config (ADR 0130 Decisions 1 and 2): the value of `musicindex_endpoint` is
   the node address, default `musicindex_node::DEFAULT_NODE`, checked by
   `check_base`. Replace `normalize_musicindex_endpoint` with a function that
   calls `check_base` and maps `AddressError` to the error lines of ADR 0130
   Decision 6. Delete the old normalizer and `DEFAULT_BASE_URL` when no caller
   stays. Add the three optional override keys. Save removes an empty
   override key.
3. Add `src/node_services.rs` with `#![warn(clippy::pedantic)]` and a `//!`
   comment that names ADR 0130. It owns:
   - A trait `NodeNetwork` with one method that reads the service list
     (gives `ListResponse` and a detail text for a failure) and one method
     that requests `INDEX/v1/node/capabilities` (gives the status or a
     transport error). The real type uses `http_client::document()`. Tests
     use a fake type.
   - `resolve(network, node, overrides, stored, now)` for ADR 0130 Decision
     4, and `check_change(network, node, overrides)` for Decision 5 item 1.
     Each gives a typed result. The error type has one variant for each row
     of the table of Decision 6, with the service for an override.
   - The read and the write of `node-services.json` in the data folder
     (Decision 4 item 1). A write uses a temporary file and a rename.
4. Startup (Decision 4 items 2 and 3): resolve the bases before the first
   index request. When the stored bases are 24 hours old or older, a runtime
   actor reads the list again and gives the new bases to the app. A good
   result replaces the index base in place, as `save_settings` does today.
   When the first read fails, the status bar gives the cause.
5. Each user of the index base takes the resolved index base: the index
   clients, the provider identity, `BroadcastRegistry` in
   `src/app/show.rs` and each CLI command (Decision 3, Decision 4 item 4). No
   code takes the config value as a base. The CLI option `--endpoint` stays an
   index base, checked by `check_base`.
6. Settings view model and screen (Decisions 1, 2, 5 and 6):
   - The label is "Node address", and the help is "The address of a Music
     Index node, for example https://musicindex.org." The error line of the
     empty field is "Add the node address."
   - The rows "Index override", "Image cache override" and "Lyrics override"
     are optional text fields below it. They are settings of the draft.
   - The action "Reset" at the end of the row "Node address" puts the default
     in the draft and makes each override empty. "Use Defaults" does the same.
   - Save with a changed node address or override starts the check in a
     runtime actor. While it runs, Save is off and the page bar says
     "Checking the node…". A failure keeps the saved values in the fields and
     gives the cause on the correct row. A good check saves, writes the stored
     bases and replaces the index base in place.
   - Typed action state gives the availability of Save and Reset. The view
     model owns each text.
7. Remove each fixed host of the Recorded Facts list from the non-test
   source. The placeholder of the input is `DEFAULT_NODE`.
8. Add the guard `adr_0130_no_fixed_index_or_image_cache_host` to
   `tests/architecture_tests.rs` (Decision 7). It reads each `.rs` file under
   `src/`. It ignores each test module: a line `#[cfg(test)]` followed by a
   `mod NAME {` line, until the matching closing brace (count the braces).
   It also ignores a file named `tests.rs` and each file in a folder `tests/`
   under `src/`. A test module can come before the code, for example in
   `src/ui/composites/detail_grid.rs:92`. The guard fails on `api.musicindex.org`, `musicindex.org/v1`,
   `musicindex.org/art` or the text `"https://musicindex.org"`. Its failure
   message names ADR 0130 Decision 7 and the fix: "Take the base from the
   resolved services, or use musicindex_node::DEFAULT_NODE." Add a unit test
   of the skip function: a test module before the code does not hide a host
   in the code after it.
9. Update the four docs of the Recorded Facts list to the node address. In
   `AGENTS.md`, the section "Make your own visual check first" gives
   `allowed_domains: ["api.musicindex.org", "musicindex.org"]`, with one
   sentence: the app reads the service list at `musicindex.org`.

## Acceptance Criteria

Mechanical:

1. `node_services` tests with a fake network: a matching stored file is used
   with no request, a file 24 hours old gives one list request, a failed read
   keeps the stored bases, a 404 with no stored file gives the node address
   as the index base, and an override replaces only its service.
2. Settings view model tests with a fake network (musicindex ADR 0157 Check
   2): a bad list keeps the saved values and gives the error line of the
   list; a capabilities answer of 503 keeps the saved values and gives "The
   index at INDEX gave HTTP 503."; a good check saves; Reset gives
   `DEFAULT_NODE` and three empty overrides; Save is off while the check runs.
3. A config test: an old file with `musicindex_endpoint =
   "https://api.musicindex.org"` loads, and a file with no key gives
   `DEFAULT_NODE`.
4. The guard of step 8 passes, and it fails when a test adds
   `"https://api.musicindex.org"` to a fake source text.
5. `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and
   `cargo test` pass.

Visual, for the main session on Xvfb and then the operator:

1. Settings, group Library, shows "Node address" with "Reset", and the three
   override rows below it.
2. A change to `https://example.invalid` shows the cause, and the field gets
   the old value again.

## Report

List each changed file, the result of each check, and each point where the
code did not fit ADR 0130.

## Review Corrections - 2026-12-21

An independent review of the first implementation reported the items below.
For each item, first read the code and find out if the defect is real. If it
is real, correct it and add a unit test that fails without the correction. If
it is not real, give the evidence in the report. Do not change other code.

1. `src/config/correction.rs:24` and
   `src/application/commands/maintenance.rs:99`: the configuration repair can
   save an override with no node check. If the repair writes a new override
   value, the next start must resolve the bases again. If the repair only
   removes an invalid value, no change is necessary.
2. `src/api.rs:1162`: the capabilities check follows a redirect. A 3xx answer
   must fail the check with the line of `CapabilitiesStatus`. Build the client
   with no redirects in `src/http_client.rs` only.
3. `src/api.rs:1567` `build_url`: an index base with a path, for example
   `https://example.org/index`, must give `https://example.org/index/v1/...`
   with one slash. Use `pop_if_empty()` before the first `push`.
4. `src/node_services.rs:127` `override_service`: when the index override has
   a value, `CapabilitiesRequest` and `CapabilitiesStatus` show on the "Index
   override" row, not on the "Node address" row.
5. `src/app/settings.rs:275` and `src/app.rs:1731`: when Use Defaults fails the
   node check, each field that Use Defaults changed gets its old value again,
   not only the node fields.
6. `src/library/app_impl.rs:1683` and `saved_search_counts.rs:126`: after a
   change of the index base, the saved search counts use the new base.
7. `src/library/app_impl.rs:1682` and `public_playlists.rs:164`: after a change
   of the index base, Public playlists drops its old cursor and reads from the
   new base.
8. `src/node_services.rs:340` and `:416`: a CLI read must not replace a store
   that has a later `read_at` than the store that the CLI read first.
9. `src/config.rs:859` and `src/node_services.rs:257`: a node address with
   repeated end slashes must match its stored bases. Compare the normalized
   form on both sides.
10. `src/runtime/node_services.rs:41`: `read_at + READ_INTERVAL` can panic for
    an extreme stored `read_at`. Use a checked add. On overflow, read now.
11. The guard `adr_0130_no_fixed_index_or_image_cache_host`
    (`tests/architecture_tests.rs:25546`): a comment that holds `#[cfg(test)]`
    must not start a skipped block.
