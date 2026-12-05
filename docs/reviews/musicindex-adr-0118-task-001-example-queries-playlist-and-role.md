# Musicindex ADR 0118 Task 001 Review

Date: 2026-12-05.
Status: Implemented. Mechanical checks are Green. Operator checks V1 and V2 remain open.

Task: [Search examples and filters](../tasks/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md).
Authority: ADR 0116 Decisions 3, 22, 23 and 25, with musicindex ADR 0118 R-QUERY-21 to R-QUERY-23.

## Result

The Search page shows the example queries from `musicindex-search` in the crate sequence.
The node capabilities control the examples, the role field, and the search plan.
Each run records its plan options. A capability answer affects subsequent runs.
Saved search counts use the same options.

The crate gives each search note and field row.
The exclusion-only option stays false.

A feed hit with `medium` `musicL` opens the Index playlist page.
The search row keeps a playlist identifier through the existing row adapters.
A feed hit without that medium keeps its release target.
The stored API contract declares `SearchResponseItem.medium`.

The existing node capability reader, Search run, Search page, renderer, result adapters, field list, and saved count actor were extended.
The shared crate supplies the examples, notes, and field rows without changes.
No new base component was needed.

## Tests And Limits

The release-kind test checks `Option<ReleaseKind>` and the playlist value.
The former test was `adr_0087_library_fields_r87_2_06_query_kind_gives_the_release_kind`.
Its replacement is `adr_0116_query_kind_gives_an_optional_release_kind`.
The Search page test checks examples without the removed steps.
`search_page_with_no_saved_search_gives_the_steps_and_examples` became `search_page_with_no_saved_search_gives_the_examples` because the steps were removed.
The field and parser tests include `playlist` and the capability-dependent role field.

The entity projection test checks that the plan rejects exclusions-only queries.
The removed step-count assertion checked the deleted instructions.
No other test was deleted.

New regression tests check capabilities, requests, notes, example sequence, the role field and playlist navigation. The main session removed a guard test for the former help text, because no incident earned it.

The pinned crate requires a word or a different positive filter for a playlist request.
The main session corrected M2 of the task, so the M2 request check uses `kind:playlist music`.
Bare `kind:playlist` sends no request, with `search_medium` enabled.
HitIt preserves this crate behavior.

At 2026-12-05 22:44:48 UTC, the live API returned 20 playlist hits for `kind:playlist music` and two label feeds.
The playlist date example returned no rows.
This is the open crate defect recorded in the task.
HitIt keeps the crate example list unchanged.

The task prohibits changes in `docs/plans/`.
The operator gates stay open in the task and the pending-check index.

## Files Changed

| File | Change |
|---|---|
| `src/api.rs` | Decode the optional feed medium. |
| `src/app.rs` | Pass application context when a restored search starts. |
| `src/app/fit_check/overlays.rs` | Give the field-list fixture explicit default options. |
| `src/app/saved_search_dispatch.rs` | Pass application context when a saved search starts. |
| `src/app/saved_search_query_edit.rs` | Use node options when a saved query changes. |
| `src/app/search_dispatch.rs` | Use run options for plans and notes. Open playlist results. |
| `src/app/search_field_list.rs` | Give the field list the current node options. |
| `src/app/search_live.rs` | Record node options when each live run starts. |
| `src/application/queries/search.rs` | Handle optional release kinds and identify playlist hits. Add navigation tests. |
| `src/library.rs` | Rename the example disclosure state. |
| `src/library/app_impl.rs` | Expose search options and use the crate examples on the Search page. |
| `src/library/music_scopes.rs` | Start the existing capability reader when Search opens first. |
| `src/library/saved_searches.rs` | Give saved counts node options and rename the disclosure command. |
| `src/runtime/saved_search_counts.rs` | Record count-request options and use them for each search run. |
| `src/ui/shells/library/search_page_list.rs` | Remove the steps and draw the example disclosure. |
| `src/view_models/library.rs` | Expose the search options from the existing list state. |
| `src/view_models/list_page.rs` | Read both search capabilities and produce plan options. Add capability tests. |
| `src/view_models/release_kind.rs` | Check optional release kinds and the playlist value. |
| `src/view_models/releases_everything.rs` | Give playlist feed rows a public playlist target. |
| `src/view_models/search_field_list.rs` | Use the crate field rows with options. Check role visibility and playlist values. |
| `src/view_models/search_field_values.rs` | Return no Library value for the role field. |
| `src/view_models/search_page.rs` | Use the crate examples and rename the disclosure. Check the example sequence. |
| `src/view_models/search_query.rs` | Update parser tests for the role field and playlist value. |
| `src/view_models/search_results/mod.rs` | Use the crate notes with run options. |
| `src/view_models/search_results/results.rs` | Read playlist identifiers and preserve their page targets. |
| `src/view_models/search_results/search_run.rs` | Record plan options and check playlist and role requests. |
| `src/view_models/search_results/tests.rs` | Check the crate notes for unavailable roles and too many exclusions. |
| `docs/tasks/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md` | Record implementation status and open checks. |
| `docs/pending-human-checks.md` | Index the open checks in section 59. |
| `docs/reviews/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md` | Record the changes, verification, limits, and operator procedure. |

## Verification

Mechanical checks are Green:

- `cargo test --lib search`: 421 tests.
- `cargo test --lib list_page`: 59 tests.
- `cargo test --test architecture_tests`: 417 tests.
- `cargo test`: 3,520 unit tests, 417 architecture tests, and one documentation test. Ten documentation examples stay ignored.
- `cargo check`.
- `cargo clippy --all-targets -- -D warnings`.
- `cargo fmt -- --check`.
- `cargo build --bin hitit`.
- The task base component guard and the diff whitespace check.

The final Search subset ran after the Search startup hook and the lint corrections.
Clippy, formatting, and the desktop build ran after the final renderer correction.
The normal desktop binary was rebuilt after the tests.

The shared prose checker reported dictionary findings for technical terms.
Confirmed paragraph defects were corrected. The prose checker result is not Green.
No existing prose outside the affected sections was corrected.

The primary agent inspected the Search page on Xvfb `:77`, with Openbox and scratch configuration, data, and cache folders.
The node was `https://api.musicindex.org`.
Both Light and Dark showed the five crate examples under "Example searches" without the former help steps.

Each example was clicked in Light and Dark. Four queries returned rows. The playlist date example showed no results.
The role field appeared in the field list in both themes.
The saved-search disclosure opened and closed. Its final rendering showed one heading in both themes.

The label example returned Sir Libre Records and Ph@fe in Labels.

V2 names Artists. ADR 0116 Decision 3 keeps the existing Labels tab, where these results appear.

The playlist search `kind:playlist music` returned playlists under Releases.
The first result opened the UpBeats Music Playlist page, with its curator and 1,094 items.

Responsiveness concern, 2026-12-05: this playlist page stopped responding to input during the Xvfb run.
The owner files are `src/library/public_playlists.rs` and `src/ui/shells/library/public_playlists.rs`.
The task prohibits changes in `docs/plans/`, so this concern is recorded here for the overhaul plan.
This result is limited to Xvfb. A desktop check must determine whether the same delay occurs there.

The screenshots have these recorded file times:

| Screenshot | Recorded time |
|---|---|
| `/tmp/hitit-query-dark-examples.png` | 2026-12-05 22:52:22 UTC |
| `/tmp/hitit-query-light-examples.png` | 2026-12-05 22:53:59 UTC |
| `/tmp/hitit-query-light-disclosure-open.png` | 2026-12-05 22:57:26 UTC |
| `/tmp/hitit-query-dark-disclosure-open.png` | 2026-12-05 22:57:38 UTC |
| `/tmp/hitit-query-light-role-field.png` | 2026-12-05 22:54:14 UTC |
| `/tmp/hitit-query-dark-role-field.png` | 2026-12-05 22:58:37 UTC |
| `/tmp/hitit-query-dark-playlists.png` | 2026-12-05 22:52:52 UTC |
| `/tmp/hitit-query-dark-playlist-page.png` | 2026-12-05 22:53:08 UTC |
| `/tmp/hitit-query-light-example-4.png` | 2026-12-05 22:54:42 UTC |
| `/tmp/hitit-query-dark-example-4.png` | 2026-12-05 22:58:08 UTC |
| `/tmp/hitit-query-dark-example-5.png` | 2026-12-05 22:58:14 UTC |

The scratch run used `/tmp/claude-1000/hitit-query-check.b0klfluj`.
The agent stopped its app, Openbox, and Xvfb processes after the inspection.

The review is the only new document. No document moved and no folder was created.
The new document links were checked. Root documents were unchanged.

## Operator Visual Check

This check needs a desktop session and Internet access.
The node must list `search_medium` and `search_role_filter`.
The default node is `https://api.musicindex.org`. No additional hardware is required.

1. Use `cargo build --bin hitit` from `/home/citizen/build/HitIt`.
2. Use `target/debug/hitit` in the desktop terminal.
3. Open Search. Check the "Example searches" heading and the crate sequence.
4. Click each example. Check that the toolbar shows its query and the page shows results or the documented empty result.
5. Return to Search after each query.
6. Save one example with "Save search", if no saved search exists.
7. Return to Search. Open and close "Example searches". Check that the heading appears one time.
8. Type `ro` in the toolbar. Check that the field list offers `role:`.
9. Run `role:label`. Check the label feeds and their role words. Record that V2 names Artists while the current result uses Labels.
10. Run `kind:playlist music`. Click a result. Check that its playlist page opens with its items and curator.
11. Run `kind:playlist upbeats` and open "UpBeats Music Playlist" (1,094 items). Click Back in the first 5 seconds. HitIt must show the search results in 3 seconds or less. Open the playlist again and scroll far down. The rows must show, and their covers must load.
12. Repeat steps 3 to 11 in Light and Dark through Settings.
13. Delete only the saved search created for this check, through its item menu.
14. Restore the initial theme and Search page. Close HitIt.

Incorrect: a query click runs different text, the role field is absent, a heading repeats, or a playlist opens a release page.
The playlist date example has a recorded empty result. That open crate defect prevents full V1 acceptance.
Keep V1 and V2 open until the operator records the result and resolves the stated differences.

## Main session check

The main session read the diff. It removed the guard test for "How to Search", because no incident earned that test. It corrected M2 to `kind:playlist music`, and V2 to "label feeds under Labels".

The full gate is Green: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (3,520 library tests, 417 architecture tests and one version test) and `cargo build --bin hitit`. The ADR link check with `--bar-from 0100` is Green.

The main session did not walk the Search page. Its scratch folders stopped at the startup check, because the sandbox cannot write the music path. The agent walk above is the only walk. The operator gate stays open.

## Defect: The Playlist Page With 1,094 Items

The orchestrator session asked for the cause before the operator check. The main session found it on 2026-12-05.

Cause: `render_public_playlist_page` in `src/library/public_playlists.rs` built a row for each entry in each frame. For each row, it asked for the cover art. UpBeats has 1,094 entries with 475 different cover URLs. Thus the page started about 475 cover loads at one time. Each completed load caused one more full build of the 1,094 rows.

Evidence:

- The Sol walk recorded `hitit` at 507% CPU on the page, and Back had no effect.
- The main session used the startup recovery fixture with `https://api.musicindex.org` on Xvfb `:81`, and an empty cover cache. With the old code, the page loaded 338 covers in 20 seconds and 490 in total. A click on Back had no effect for more than 3 seconds. The click took effect only after the loads stopped.
- With the change, the page loaded 38 covers. Back took effect in 3 seconds or less. A scroll to row 181 showed the rows and their covers.
- The view model is not the cause. A temporary test with the live data gave `from_feed` in 3 ms and `shown` in about 1 ms in the debug build. The main session deleted that test.

Correction: the page uses `windowed_track_rows` of `src/ui/composites/music_column_scroll.rs`, as the release pages do. It builds only the entries near the view, and it asks only for their covers. The page scroll has its own `ScrollHandle` and `ScrollReveal` in `LibraryApp`.

No guard test was added. A test without a display cannot measure the input delay. Operator step 11 is the manual check.
