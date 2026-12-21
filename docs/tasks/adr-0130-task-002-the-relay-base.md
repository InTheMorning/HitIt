# ADR 0130 Task 002: The Relay Base

## Status

Implemented - 2026-12-21. Operator visual check V1 remains open.

## Goal

HitIt gets its relay base from the service list of the node, with the
function of musicindex-lib. The order is the relay override, then the field
`relay` of the list, then the index base. Settings has the row "Relay
override" below the other overrides. Create of an event and the CLI commands
`hitit event` and `hitit liveitem` use the relay base.

## Authority

[ADR 0130](../adr/0130-the-node-address-gives-the-service-bases.md) owns each
rule of this task, mainly Decisions 2 and 3 and its "Changed by" line of
2026-12-21. It applies musicindex ADR 0157 R-NODE-4 item 1, R-NODE-7 item 5
and R-NODE-8 item 2 (`~/build/musicindex/docs/adr/0157-one-node-address-gives-the-service-addresses.md`).
Read ADR 0130 fully before you start.

The `rust-dev` skill applies. Write each comment in Simplified Technical
English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and
reports. An implementer makes no architecture decision. If a rule of ADR 0130
does not fit the code, stop and report. `/tmp` is a RAM disk: put no file of
more than 100 MB there, and delete your temporary files at the end.

Do not start the desktop app. Do not change `src/assets/tokens.json`. Do not change
`Cargo.toml` or `Cargo.lock`. A different agent changes the files of ADR 0126
task 003 at the same time: do not change `src/view_models/search_results/`,
`src/view_models/artists_everything.rs` or `src/ui/shells/search_result_rows.rs`.

## Recorded Facts

Each fact is from HitIt `f35c395` with the pin change in the working tree,
read on 2026-12-21 by the main session. Line numbers can move.

- `Cargo.toml` pins each musicindex-lib crate at `1350e0f`. Commit `9f5c964`
  of `musicindex-node` adds `Service::Relay`, `Overrides.relay:
  Option<String>`, `ServiceList.relay: Option<String>` and `Services.relay:
  String`. `node_services` gives `Services.relay` as the override, else the
  list field, else the index base. HitIt does not compute this order.
- The two musicindex-lib commits are not on GitHub yet. Run each Cargo
  command with these environment values, so that Cargo reads the local clone:

  ```bash
  export CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url./home/citizen/build/musicindex-lib.insteadOf GIT_CONFIG_VALUE_0=https://github.com/InTheMorning/musicindex-lib
  ```

- `cargo build` now fails with nine errors, each from the new relay field:
  `src/config.rs:933`, `src/node_services.rs` lines 42, 61, 69, 180 and 243,
  and `src/view_models/settings.rs:228`.
- `src/node_services.rs`: `NodeSettings::from_values` and `field_values` use
  `[String; 4]`. `StoredOverrides` and `StoredServices` are serde remote
  types. `read_stored` checks each stored base. `NodeError::ListBase`
  names the service in its `Display`.
- A file `node-services.json` from HitIt `f35c395` has no `relay` key. It must
  still load. Give the stored field a serde default. A stored file with no
  relay base is not equal to the config after this change only if its
  settings differ. Make sure that a file with no relay key gives
  `Services.relay` equal to its index base, or is read again. Select one,
  and say which in the report.
- `src/view_models/settings.rs`: the field list has `LyricsOverride` (label
  near line 272, help near line 296). Add `RelayOverride` after it, with the
  label "Relay override" and a help line in Simplified Technical English, for
  example "HitIt sends the live items of a show to this base."
- `src/app.rs` and `src/app/settings.rs` hold the inputs and the rows of the
  overrides. Add the relay row as the last override row.
- `src/config.rs`: the keys `musicindex_index_override`,
  `musicindex_image_cache_override` and `musicindex_lyrics_override`. Add
  `musicindex_relay_override` with the same rules (ADR 0130 Decision 2).
- The relay users: `src/cli.rs` `configured_broadcast_registry` (near line
  258) takes the index base. `src/app/show.rs` near lines 2418 and 5786 takes
  `self.index_base` for `BroadcastRegistry::with_token_directory`. The event
  check keeps `event.endpoint` (ADR 0130 Consequences). Trace how
  `index_base` reaches the Show code, and give the relay base to it in the same
  way. A change of the stored bases at run time must also change the relay
  base in place, as it changes the index base.
- `src/api.rs` `create_live_item` and `fetch_live_metadata*` send to the base
  of their `Client`. The registry makes that client from its endpoint.

## Base components

| Component | Status | Location | Reason |
| --- | --- | --- | --- |
| Service bases and relay order | reuse | `~/build/musicindex-lib/node/src/lib.rs` | `node_services` gives `Services.relay`. |
| Address check of an override | reuse | `~/build/musicindex-lib/node/src/lib.rs` | `check_base`, through `check_settings` in `src/node_services.rs`. |
| Stored bases | extend | `src/node_services.rs` | Add the relay base to the stored file. |
| Settings override rows | extend | `src/view_models/settings.rs` | Add one field after the lyrics override. |
| Event registry | reuse | `src/broadcast/registry.rs` | It takes a base. Give it the relay base. |

## Steps

1. Correct the nine build errors with the relay field. Add the relay override
   to `NodeSettings`, to the stored overrides, to `check_settings` and to the
   config.
2. Add the Settings field "Relay override" after "Lyrics override". A check
   error of the relay override shows on its own row (ADR 0130 Decision 6).
   Add `Service::Relay => "relay"` to the `ListBase` text.
3. Give the relay base to `BroadcastRegistry` for Create, and to the CLI
   commands. The index clients keep the index base.
4. Add the tests below.

## Acceptance criteria

Mechanical:

1. A test in `src/node_services.rs` with `FakeNetwork`: a list with
   `"relay"` gives that relay base. A list with no `relay` gives the index
   base. A relay override replaces the list value and changes no other base.
2. A test: a stored file with no relay key loads, as step "Recorded Facts"
   describes.
3. A test at the settings view model: the field "Relay override" is after
   "Lyrics override", and a bad relay override gives its error on its own row.
4. A test proves that Create of an event uses the relay base, not the index
   base, when the two differ. Use the existing registry or CLI test seams.
5. `NodeSettings::from_values` and `field_values` round trip five values.
6. The gate is Green: `cargo build`, `cargo test`,
   `cargo clippy --all-targets -- -D warnings` and `cargo fmt -- --check`,
   each with the environment values above.

Visual (operator, open until a person checks):

- V1. Settings, group Library, section Music Index shows "Relay override" as
  the last override row, with its help line.

## Report

Give the changed files, the selection for a stored file with no relay key,
and the output of the four gate commands.

## Operator visual check

Use a Linux desktop session.

1. Use these commands from the repository root.

   ```bash
   export CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url./home/citizen/build/musicindex-lib.insteadOf GIT_CONFIG_VALUE_0=https://github.com/InTheMorning/musicindex-lib
   cargo build --locked --bin hitit
   ```

2. Make a temporary folder for the check.

   ```bash
   relay_check_dir=$(mktemp -d)
   mkdir -p "$relay_check_dir/config/hitit" "$relay_check_dir/music"
   cat > "$relay_check_dir/config/hitit/config.toml" <<EOF
   music_dir = "$relay_check_dir/music"
   db_path = "$relay_check_dir/library.sqlite"
   musicindex_endpoint = "http://127.0.0.1:9"
   [playback]
   driver = "null"
   EOF
   ```

3. Start HitIt with the temporary configuration.

   ```bash
   XDG_CONFIG_HOME="$relay_check_dir/config" XDG_DATA_HOME="$relay_check_dir/data" \
     XDG_CACHE_HOME="$relay_check_dir/cache" target/debug/hitit
   ```

4. Open Settings, then Library. Find the Music Index section.
   Make sure "Relay override" is the last override row, immediately after "Lyrics override".
   The text below the field must say "HitIt uses this base to create broadcast events."
5. Close HitIt. Remove the temporary folder.

   ```bash
   rm -r -- "$relay_check_dir"
   ```
