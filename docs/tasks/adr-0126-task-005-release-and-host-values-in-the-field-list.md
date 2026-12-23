# ADR 0126 Task 005: Release And Host Values In The Field List

## Status

Implemented - 2026-12-22. Operator visual checks V1 and V2 remain open.

## Goal

After `release:` with a typed prefix, the field list shows the release titles of the Library and of Music Index. After `host:` with a typed prefix, it shows the hosts of Music Index, when the node gives them.

## Authority

[ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decision 23, which applies musicindex ADR 0112 R-QUERY-19 and R-QUERY-20. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end. Before each Cargo command, run `. /tmp/claude-1000/s/475123854851/scratchpad/env.sh` in the same shell, and use `--offline --locked`. Do not change `Cargo.toml` or `Cargo.lock`. Do not run the app.

## Recorded Facts

The main session read these facts on 2026-12-22.

- `src/view_models/search_field_values.rs`: `artist_value_request_key(text, cursor)` gives the request key only for `artist:`. `IndexArtistValues` holds the state of the request, with a key that is only the sort key of the prefix. `IndexArtistValues::loaded` filters the rows. `LibraryFieldValues::matching` gives no entry for `host:`.
- `src/view_models/search_field_list.rs` (near line 452) adds the Index rows only for `QueryFieldName::Artist`. `index_rows` already takes the field.
- `src/app/search_field_list.rs`: `SearchFieldListView` holds the state, the pause and the run generation. `TopApp::dispatch_field_value_request` sends `FetchArtistNameValues` (`src/application/queries/name_lists.rs`).
- `Client::fetch_feeds_by_name` in `src/api.rs` sends `GET /v1/feeds/by-name` and takes `from`.
- `NodeSorts` in `src/view_models/list_page.rs` holds the node capabilities. The Library view model stores them (`set_index_sorts`). `SearchFieldListView` holds the `LibraryApp` entity.
- The shared field list of `musicindex-search` already gives a `NameRequest` for `artist:`, `release:`, `playlist:` and `host:`.
- `musicindex_api::generated::HostListResponse` gives the answer of `GET /v1/hosts`. A row has `host` and `feed_count`.
- The node sorts names with `musicindex_search::name_order::order_key`, which removes accents. `musicindex_search::name_order::sort_key` keeps them. The shared list `musicindex_api::ArtistNamesList` sends `order_key(prefix)` for artists and releases and `sort_key(prefix)` for hosts, and it filters the rows with `sort_key`.

## Change

1. Make the request state general. Rename `IndexArtistValues` to `IndexFieldValues`, and give each state a key type that holds the field and the prefix key. Thus an answer for `artist:x` never shows after `release:x`. Rename `artist_value_request_key` to match. Keep the generation rule and the pause.
2. The request key exists for `artist:` and `release:`, and for `host:` only when the node lists `host_list`. The rule for the scope does not change: a Library-only query or a conflict sends no request.
3. Add `host_list` to `NodeSorts`, with the capability name `host_list`. Its default is `false`. The field list view reads it from the Library view model.
4. Make one command for the three fields. Rename `FetchArtistNameValues` to `FetchFieldNameValues`. It gives a list of names:
   - `artist:` as now, with the class filter `classify_index_artist`.
   - `release:` reads `/v1/feeds/by-name` with no `include`, and gives the titles.
   - `host:` reads `/v1/hosts` with `from`, and gives the hosts. Decode `HostListResponse`. Never read `feed_count`.
   - `from` is `order_key(prefix)` for `artist:` and `release:`, and `sort_key(prefix)` for `host:`. This also corrects `artist:` for a prefix with an accent.
   - Add the request profiles in `src/application/request_profiles.rs`, and follow the guards of that registry.
5. Filter the names of each field in one function: a name shows when its sort key starts with the sort key of the prefix. Each sort key shows one time. The maximum is 8 rows. The usable text rule stays.
6. The Index rows of each field go after the Library rows of the field, with no title that a Library row shows. The source text "from Music Index" stays. The loading row and the error row work for each of the three fields.
7. `host:` shows no Library rows. `playlist:` stays a Library field and sends no request.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Request state and key | extend | src/view_models/search_field_values.rs | One state for three fields. |
| Field list rows | extend | src/view_models/search_field_list.rs | `index_rows` already takes the field. |
| Field list view and request | extend | src/app/search_field_list.rs | The pause, the generation and the answer stay. |
| Name value command | extend | src/application/queries/name_lists.rs | One command for the three routes. |
| Index client | extend | src/api.rs | `fetch_feeds_by_name` exists. The host read uses the same `get_json`. |
| Request profiles | extend | src/application/request_profiles.rs | The registry holds each request profile. |
| Node capabilities | extend | src/view_models/list_page.rs | `NodeSorts` holds each capability. |
| Host answer type | reuse | src/api.rs | The type comes from the crate `musicindex-api`. |

## Mechanical Criteria

1. A view model test: `release:ag` gives a request key, and `playlist:fri` gives none. `host:way` gives a request key only when the node lists `host_list`.
2. A view model test: an answer for `artist:` never gives rows after `release:` with the same prefix.
3. A view model test: two releases with one title give one row. A title that starts with a different case gives a row. A title that only contains the prefix gives no row.
4. A view model test: a Library title and the same Music Index title give one row, from the Library. The Library rows come first.
5. A view model test: no `host:` row holds a count.
6. A command test with a local server for each route: the path, `from` and `limit` are correct. For the prefix `Écho`, `from` is `echo` for `release:`.
7. A view test: an answer of an older generation or of a different field changes nothing.
8. The existing field list tests pass. A changed name in a test is permitted. A changed rule is not.
9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the tests `search_field`, `name_lists`, `request_profiles`, `list_page` and `architecture_tests` pass.

## Visual Criteria

- V1: The rows after `release:` show the Library titles, then the Music Index titles with their source, in Light and Dark.
- V2: The rows after `host:` show the hosts, with no count.

## Operator Visual Check

Use a desktop session with a reachable Music Index node that lists `host_list`.
Use a Library release and a different Music Index title with the same prefix.
Identify a host on the node before you start.

1. Close HitIt. Use these commands to start the updated app.

   ```bash
   cd ~/build/HitIt
   cargo build --offline --locked --bin hitit
   target/debug/hitit
   ```

2. Record the current Theme value. In Settings, General, select Light.
3. Open Music and press Ctrl+F. Type `release:` followed by the release prefix.
4. For V1, make sure the Library titles come first. Each Music Index title must show its source. Two rows with the same title fail the check.
5. In Settings, General, select Dark. Repeat steps 3 and 4.
6. For V2, remove the text from the search field. Type `host:` followed by the host prefix. Make sure each row shows a host name. A count fails the check.
7. Remove the text from the search field. Select the Theme value from step 2. Close HitIt.
