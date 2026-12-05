# Musicindex ADR 0119 Task 001 Review

Date: 2026-12-05.
Status: The code is complete. Mechanical checks are Green. Operator checks V1 and V2 remain open.

Task: [One row for each curator](../tasks/musicindex-adr-0119-task-001-one-row-for-each-curator.md).
Authority: musicindex ADR 0119 R-CURATOR-7 to R-CURATOR-9 and HitIt ADR 0116 Decision 26.

## Changes

- `src/api.rs`: adds `PlaylistPublisherRow`, with a flattened `Feed` and its newest playlist date.
- `src/application/queries/public_playlists.rs`: reads each publisher page and stops at a cursor that occurs again.
- `src/view_models/playlist_curators.rs`: keeps the route state and sequence, count, date, image and role facts.
- `src/view_models/public_playlists.rs`: exposes curator rows first, then other playlists and the playlist page status.
- `src/library.rs` and `src/library/app_impl.rs`: remove the request flag. The curator route state owns the request state.
- `src/library/public_playlists.rs`: connects retries, sorting, artwork, rows and tiles to the existing navigation actions.
- `src/library/music_scopes.rs`: cites the current list decision in the capability callback.
- `src/ui/shells/library/public_playlists.rs`: reuses destination rows and playlist tiles for curator feeds.
- `src/ui/shells/library/destination_lists.rs`: accepts collection artwork with a role badge.
- `src/ui/composites/tag_badge.rs`: can show only the dot adjacent to title or role text.
- `src/ui/shells/library/destination_row_second_line.rs`: extends the shared second line to accept a supplied role badge.
- `tests/architecture_tests.rs`: maps the new contract type and checks flattened fields against composed schemas.
- The task, pending checks and delivery order record the open operator checks.

The existing `Feed.podroll` contract exception also applies to the flattened `Feed` in `PlaylistPublisherRow`.
ADR 0117 task 002 owns that exception.
The stored contract remains version 0.21.0.

The existing destination row, role badge, curator facts, publisher query, date formatter, playlist tile and grid supply the feature.
No new component was needed.
The playlist page Curator row keeps its existing behavior.
No token or file in a different repository changed.
The existing fit fixture compiles.

## Replaced Tests

These tests asserted curator groups that musicindex ADR 0119 replaces:

- `musicindex_adr_0081_curator_5_group_order_and_notes`
- `musicindex_adr_0081_curator_5_a_to_z_compares_numbers`
- `musicindex_adr_0081_curator_5_no_other_group_when_empty`
- `musicindex_adr_0081_curator_5_groups_only_with_the_capability`

The new tests check curator rows, natural title sequence, Reverse, null dates, counts, route states and the capability fallback.
They also check the other heading and the last page status.
The R-CURATOR-4 playlist page tests remain.

The query tests `musicindex_adr_0081_playlist_publishers_follow_the_cursor_up_to_five_pages` and `musicindex_adr_0081_playlist_publishers_stop_at_the_last_page` were replaced.
Their replacements check three pages, seven pages and a cursor cycle.

## Verification

Mechanical checks are Green:

- `cargo test --lib playlist`: 231 tests passed.
- `cargo test`: 3,507 unit tests, 417 architecture tests and one documentation test passed. Ten documentation examples remain ignored.
- `cargo clippy --all-targets -- -D warnings`: Green.
- `cargo check`: Green.
- `cargo fmt -- --check`: Green.
- `cargo build --bin hitit`: Green. The desktop binary was rebuilt after the test binary was compiled.
- The task base component guard and the diff whitespace check: Green.

The shared prose checker ran on the changed documents.
Its dictionary findings include technical names such as route state, request and Reverse.
These names keep their technical meanings. The checker result is not Green.

The primary agent inspected Public playlists on Xvfb `:77` in Light and Dark, with scratch configuration, data and cache folders.
The node was `https://api.musicindex.org`.
The rows and tiles showed four curator feeds before the full-width heading "Other playlists".
The row showed the playlist count and date one time, without a duplicate role word.
A row and a tile each opened the publisher page and its Playlists section.

The live node returned empty `agreed_roles` for these feeds.
The role of a curator row joins two sources.
The first source is the `agreed_roles` of the route row.
The second source is the `confirmed_publisher.role` tokens of each loaded playlist with `role_agreement` "both" for that feed.

The test `musicindex_adr_0119_curator_row_joins_link_roles` checks this join.
No role is inferred from the playlist count. A row with no role shows "Feed" with a hollow dot.
After the join, the primary agent inspected Public playlists again on Xvfb `:78` against the same node.
All four curator rows showed "Curator" with a filled dot: ChadF's musicL playlist, ChadF's playlists, Pyrohawk's playlists and Watusi's playlists.
The tiles showed the filled dot. "Other playlists" came after the curator rows.

The screenshots have these recorded file times:

| Screenshot | Recorded time |
|---|---|
| `/tmp/hitit-curators-dark-tiles.png` | 2026-12-05 21:17:06 UTC |
| `/tmp/hitit-curators-dark-rows.png` | 2026-12-05 21:17:14 UTC |
| `/tmp/hitit-curators-light-rows.png` | 2026-12-05 21:17:31 UTC |
| `/tmp/hitit-curators-light-tiles.png` | 2026-12-05 21:17:39 UTC |
| `/tmp/hitit-curators-feed.png` | 2026-12-05 21:17:23 UTC |
| `/tmp/hitit-curators-light-feed.png` | 2026-12-05 21:17:51 UTC |

The primary agent completed this inspection at 2026-12-05 21:17:51 UTC.
The operator checks V1 and V2 remain open.

## Operator Visual Check

This check needs a desktop session, Internet access and a node that lists `playlist_links`.
The default node is `https://api.musicindex.org`.

1. Use `cargo build --bin hitit` from `/home/citizen/build/HitIt`.
2. Use `target/debug/hitit` in the desktop terminal.
3. Open Public playlists in the sidebar.
4. In Tiles, check that curator tiles precede the full-width heading "Other playlists".
5. Open Rows. Examine the feed image, title, role dot, playlist count and newest playlist date.
6. Make sure confirmed playlists appear only on their publisher pages.
7. Set A to Z, then use Reverse. Make sure curator rows stay before "Other playlists".
8. Set Newest, then use Reverse. Make sure curator rows without dates stay last in the curator rows.
9. Click a curator row. Make sure its feed page opens and its Playlists section lists that feed's playlists.
10. Go back to Public playlists. Repeat step 9 with a curator tile.
11. Repeat steps 3 to 10 in Light and Dark through Settings.
12. Close HitIt. Set the initial theme, sort and view if necessary.

Incorrect: duplicate curator groups, confirmed playlists in the browse, missing role dots, duplicate role words, or a curator opening a playlist page.
Incorrect: "Other playlists" shares a grid line with a tile, or its rows precede a curator.
These steps create no Library entries and need no Library cleanup.
