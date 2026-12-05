# Musicindex ADR 0118 Task 001: Example Queries, `kind:playlist` And `role:`

## Status

Implemented - 2026-12-05. Mechanical checks are Green. Operator checks V1 and V2 remain open.

[Implementation and operator steps](../reviews/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md).

## Goal

HitIt applies musicindex ADR 0118 R-QUERY-21 to R-QUERY-23 with the crate `musicindex-search` at musicindex-lib `c6ef74a`. The Search page shows the example queries of the crate in place of "How to Search". The plan of each search gets the options of the node capabilities. `kind:playlist` finds playlists, and `role:` finds publisher feeds by role.

## Authority

[ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decision 3, Decision 22, Decision 23 and Decision 25, with the "Changed by" line of musicindex ADR 0118. Read these four decisions before you change code. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0116 do not give, the implementer stops and reports. Do not change a file in a different repository. Do not change `src/assets/tokens.json`. Do not change a file in `docs/plans/`.

## Recorded Facts

Each fact is from the working tree on 2026-12-05, read by the main session.

- `Cargo.toml` already pins `musicindex-search` to `c6ef74a429fde455266c72ae39f423443ffa1ec1`. The crate source is in `~/.cargo/git/checkouts/musicindex-lib-d3a722b7f39a8bb8/c6ef74a/search/src/`. Read `plan.rs` (`PlanOptions`, `IndexSearchPlan::for_query_with`, `FeedMedium`, `IndexSkip`), `note.rs` (`search_note_with`, `scope_note`), `field_list.rs` (`field_list_rows_with`), `examples.rs` (`example_queries`) and `query.rs` (`QueryFieldName::Role`, `RoleValue`, `KindValue::Playlist`).
- `cargo build` gives two errors: `src/application/queries/search.rs:458` (`ReleaseKind::from_query_kind` now gives an `Option`) and `src/view_models/search_field_values.rs:173` (`QueryFieldName::Role` is not covered).
- `SearchRun::new` in `src/view_models/search_results/search_run.rs` near line 85 calls `IndexSearchPlan::for_query`, with no options. `src/runtime/saved_search_counts.rs` near line 187 uses the plan of a run.
- `src/view_models/search_results/mod.rs` near line 531 calls `search_note(query, plan, Library::Present)` and near line 540 calls `scope_note`.
- `src/view_models/search_field_list.rs` line 23 calls `field_list_rows`.
- `NodeSorts` in `src/view_models/list_page.rs` near line 371 holds the capabilities `sort`, `artist_newest` and `playlist_links`, from `NodeSorts::from_capabilities`. `src/application/queries/node_sorts.rs` reads `GET /v1/node/capabilities`.
- "How to Search": `HOW_TO_SEARCH_STEPS`, `HOW_TO_SEARCH_TITLE`, `EXAMPLE_SEARCHES_TITLE`, `SearchExampleVm` and `HowToSearchDisclosure` in `src/view_models/search_page.rs`. The examples come from `QUERY_FIELDS` of `src/view_models/search_query.rs`. The renderer is `src/ui/shells/library/search_page_list.rs` (`render_how_to_search`, `how_to_search_disclosure_row`). The toggle is `toggle_how_to_search` in `src/library/saved_searches.rs` near line 338. The state is `how_to_search` in `src/library.rs` near line 460.
- `SearchResult` in `src/api.rs` has no `medium` field. The live node gives `"medium":"musicL"` on a playlist feed row of `GET /v1/search`.
- `DestinationListRowTarget::PublicPlaylist(feed_guid)` in `src/view_models/library.rs` opens the Index playlist page (`FrameNavigationEntry::PublicPlaylist`).
- On 2026-12-05 the live node `https://api.musicindex.org` lists `search_medium`, `search_role_filter` and `search_exclusion_only`.

## Open Defect

The example `kind:playlist after:2025-01-01` of the crate at `c6ef74a` gives 0 rows on `https://api.musicindex.org`. `GET /v1/search?type=feed&medium=musicL&after=2025-01-01` gives `[]`. The owner is musicindex-lib. The orchestrator session sent the defect to the lib session on 2026-12-05.

HitIt shows the crate list without a change (musicindex ADR 0118 R-QUERY-21 item 4). When the lib commit with the fix is pushed, HitIt moves the pin of `musicindex-search` to it. Do not remove the example in HitIt.

## Required Changes

1. **Compile.** Correct the two build errors. In `search.rs`, a `kind:` value with no release kind (`playlist`) matches no Library track. Use `filter_map`. In `search_field_values.rs`, `Role` gives no entry.
2. **The plan options.** Extend `NodeSorts` with `search_medium` and `search_role_filter`, read in `from_capabilities`. Add one method that gives `musicindex_search::plan::PlanOptions`: `search_medium` and `search_role_filter` from the two fields, and `send_exclusions_only: false` (ADR 0116 Decision 25). Do not make a second capability read. Do not copy `NodeSorts`.
3. **The plan of a run.** `SearchRun` gets the plan options and calls `IndexSearchPlan::for_query_with`. Pass the options from each caller, including the saved search counts. Until the capability read answers, the options are the default. When the read answers, a later run uses the new options. A run already shown does not change.
4. **The notes.** Use `search_note_with` with the same options. `scope_note` stays. The crate gives the notes of `IndexSkip::RoleUnavailable` and `IndexSkip::TooManyExclusions`. Do not write words for them in HitIt. Make sure that the page shows each new note in the same place as the other notes of the Index part.
5. **The field list.** Use `field_list_rows_with` with the same options, so the `role:` row shows only with `search_role_filter`. `kind:` shows `playlist` from the crate.
6. **The example queries.** Remove "How to Search", its four steps, `HOW_TO_SEARCH_STEPS`, `HOW_TO_SEARCH_TITLE` and the examples from `QUERY_FIELDS` if no other caller remains. The page shows `musicindex_search::examples::example_queries(options)` in that order, under the heading "Example searches". A click runs the example, as today. With no saved search, the list shows open. With a saved search, the disclosure row "Example searches" shows or hides it. Rename `HowToSearchDisclosure` and `toggle_how_to_search` to names of the examples. Keep the element ids stable where you can.
7. **A playlist row.** Add `medium: Option<String>` to `SearchResult`. A feed row with `medium` `musicL` opens `DestinationListRowTarget::PublicPlaylist(feed_guid)`, not the release page. Find the code that gives the target of an Index feed row of the search results, and extend it there. Map the field in the contract guard of `tests/architecture_tests.rs` if the guard needs it.
8. **Comments.** Correct each comment that cites ADR 0089 Decision 4 or ADR 0087 Decision 2 for "How to Search" or its examples. Cite musicindex ADR 0118 R-QUERY-21 and ADR 0116 Decision 3.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Node capabilities | extend | src/view_models/list_page.rs | `NodeSorts` gets the two search capabilities and gives the plan options. |
| Search run | extend | src/view_models/search_results/search_run.rs | The run plans with the options of the node. |
| Search page | extend | src/view_models/search_page.rs | The example list of the crate replaces "How to Search". |
| Search page renderer | extend | src/ui/shells/library/search_page_list.rs | It draws the example list and its disclosure. |
| Search result | extend | src/api.rs | It reads `medium`, so a playlist row opens the playlist page. |
| Example list, notes, field list | reuse | src/view_models/search_field_list.rs | The crate `musicindex-search` gives the words and the rows. |

## Do Not Change

- No change to a token or to `src/assets/tokens.json`.
- No change to `send_exclusions_only`. It stays `false`.
- No new words for a note or an example. The crate gives them.
- No change in another repository.

## Acceptance Criteria

Mechanical:

- M1: `NodeSorts::from_capabilities` with `search_medium` and `search_role_filter` gives plan options with both `true`, and `send_exclusions_only` `false`. With no capability, each option is `false`.
- M2: a `SearchRun` of `kind:playlist music` with `search_medium` sends a feed request with `medium=musicL`, and no track request. With no options, it sends no request. The crate sends no request for `kind:playlist` with no word, because `medium` is not a positive term (Stophammer ADR 0123 §1).
- M3: a `SearchRun` of `role:label` with `search_role_filter` sends only a publisher request with `role=label`. With no options, it gives `IndexSkip::RoleUnavailable`, and the page view model gives the note of the crate.
- M4: a query with 11 exclusions gives the note "Music Index takes up to 10 exclusions".
- M5: the Search page view model gives the examples of `example_queries(options)` in that order, and no "How to Search" text. With the default options, it gives no example with `role:` or `kind:playlist`.
- M6: the field list view model gives a `role:` row only with `search_role_filter`.
- M7: a search result feed row with `medium` `musicL` gives the target `PublicPlaylist`. A row with no `medium` gives the release target.
- M8: no file in `src` contains "How to Search".
- M9: the commit checks of AGENTS.md pass.

Visual (the main session and the operator judge these):

- V1: the Search page in Light and Dark shows "Example searches" with the examples of the crate, and no "How to Search". A click on each example runs it and shows rows from `https://api.musicindex.org`.
- V2: `role:` shows in the field list. `role:label` shows label feeds under Artists. `kind:playlist` with a word shows playlists under Releases, and a click opens the playlist page.

## Test Commands

- `cargo test --lib search`
- `cargo test --lib list_page`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each change. Give each test that you deleted and why. A delegate does not commit. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).
