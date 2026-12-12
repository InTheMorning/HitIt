# Musicindex ADR 0119 Task 001: Public Playlists Gives Each Curator One Row

Status: Implemented - 2026-12-05. Mechanical checks are Green. Operator checks V1 and V2 remain open.

## Goal

The Public playlists list follows [ADR 0116 Decision 26](../adr/archive/0116-the-music-shell-pages-lists-and-search.md#26-public-playlists-gives-each-curator-one-row). When the node lists `playlist_links`, the list shows one curator row for each row of `GET /v1/feeds/playlist-publishers`, then the heading "Other playlists", then each playlist with no confirmed link. The curator groups of musicindex ADR 0081 R-CURATOR-5 item 1 go away.

## Authority

- [ADR 0116 Decision 26](../adr/archive/0116-the-music-shell-pages-lists-and-search.md), items 1 to 8. Read all of it before you change code.
- musicindex ADR 0119 R-CURATOR-7 to R-CURATOR-9: `/home/citizen/build/musicindex/docs/adr/0119-the-playlists-browse-gives-each-curator-one-row.md`. Read only. Do not change a file in that repository.

## Read First

- `src/view_models/playlist_curators.rs`: `PlaylistCurators`, `CuratorBadgeVm`, `playlist_groups`, `PlaylistGroupOrder` and their tests.
- `src/view_models/public_playlists.rs`: `PublicPlaylistListItemVm` and `public_playlist_list_items`.
- `src/library/public_playlists.rs`: `request_playlist_publishers`, `playlist_group_order`, `render_public_playlists_pane` and `render_public_playlists_tiles`.
- `src/ui/shells/library/public_playlists.rs`: `render_public_playlist_list_item`, `render_playlist_group_heading` and `render_public_playlist_tile`.
- `src/application/queries/public_playlists.rs`: `FetchPlaylistPublishers`.
- `src/api.rs`: `PlaylistPublishersResponse` and `fetch_playlist_publishers`.
- `src/view_models/artists_everything.rs` near line 306: a publisher row with `DestinationListRowTarget::IndexPublisher` and its role dot.
- `src/view_models/format.rs`: `fmt_date`.
- `tests/architecture_tests.rs`: `CONTRACT_TYPE_MAP` and the contract fixture `tests/fixtures/musicindex-openapi-0.21.0.json`.

## Required Changes

1. **The publisher row type.** The contract schema `PlaylistPublisherRow` is `FeedResponse` plus `newest_playlist_at`. Add a Rust type `PlaylistPublisherRow` in `src/api.rs` with the feed fields (use `#[serde(flatten)]` on a `Feed`) and `newest_playlist_at: Option<i64>`. `PlaylistPublishersResponse.data` holds this type. Map the type in `CONTRACT_TYPE_MAP` to the schema `PlaylistPublisherRow`. Do not add `newest_playlist_at` to `Feed`, because the schema `FeedResponse` does not have it. Correct the doc comment that says the app does not read `newest_playlist_at`.
2. **Read each page.** `FetchPlaylistPublishers` follows the cursor until the last page. It stops if the node sends a cursor that it sent before. Remove the limit of five pages. Keep `limit=200`. Update the two tests of the query.
3. **The load state of the route.** Replace `playlist_publishers_requested: bool` with a state that has Not requested, Loading, Loaded and Failed with its detail. `PlaylistCurators` keeps the rows in the sequence of the route, with `newest_playlist_at` and `two_way_playlist_link_count` of each row. The Curator row of a playlist page (R-CURATOR-4) keeps its current behavior.
4. **The list items.** In `public_playlist_list_items`, when the node lists `playlist_links`:
   - While the route read is Not requested or Loading, the items are only the loading status row.
   - When the read failed, the items are only the error status row. Its "Try again" reads the route again, and then the playlist list if that also failed.
   - When the read is Loaded, the items are one curator row for each route row with a feed GUID, then the heading "Other playlists", then the playlist rows with no confirmed publisher, then the status row of the page. A playlist with `unconfirmed_publisher` keeps the note "(unverified link)". Show the heading "Other playlists" only when it has one row or more, or when the page can load more rows.
   - Without `playlist_links`, the items do not change.
5. **The curator row.** Add the variant `PublicPlaylistListItemVm::Curator`. Use `DestinationListRowVm` for it, with `open: DestinationListRowTarget::IndexPublisher(feed_guid)`, the image of the feed (`image_url`), the title, and the role dot of `CuratorBadgeVm`. The second line is the badge word, the count and the date, joined with " · ", for example "Curator · 4 playlists · 3 Dec 2026". The count is `two_way_playlist_link_count`: "1 playlist", else "N playlists". Omit the count when it is null. Omit the date when `newest_playlist_at` is null. Use `fmt_date` for the date. The row has no menu and no selection. The element id is `music-public-playlist-curator-<feed GUID>`. The accessible label names the title, the badge word, the count and "Open the feed page".
6. **The sequence.**
   - Newest: the curator rows keep the sequence of the route. Reverse reverses the dated curator rows, and a row with a null date stays last.
   - A to Z: the curator rows follow `compare_names` of their titles, then the feed GUID. Reverse reverses them.
   - The curator rows always come before "Other playlists". The playlist rows keep the sequence of the page.
7. **The renderers.** The Rows view renders a curator row with `render_destination_list_row`. A click opens the publisher page with `LibraryAppEvent::OpenIndexPublisherPage` and `NavigationPathStart::ListRow`. The Tiles view renders a curator tile with the feed image, the title and the role dot, in the same grid as the playlist tiles. A click on the tile opens the publisher page. Reuse the tile primitive of `render_public_playlist_tile` or the artist tiles. Do not copy it. The heading "Other playlists" keeps its full line in the grid.
8. **Delete the groups.** Delete `playlist_groups`, `PlaylistGroupItem`, the curator variant of `PlaylistGroup` and the code that only they use. Delete each test that asserts the curator groups of R-CURATOR-5 item 1. Change each code comment that cites R-CURATOR-5 for the list to cite musicindex ADR 0119 R-CURATOR-7 and ADR 0116 Decision 26.
9. **The fit fixture.** If `src/library/fit_fixtures.rs` builds a Public playlists list, update it so that it compiles.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Destination list row | reuse | src/view_models/library.rs | The curator row is a `DestinationListRowVm` with the target `IndexPublisher`. |
| Curator badge | reuse | src/view_models/playlist_curators.rs | `CuratorBadgeVm` gives the dot and the role word. |
| Playlist curators | extend | src/view_models/playlist_curators.rs | It keeps the route rows in sequence, with the count and the date. |
| Publisher fetch | extend | src/application/queries/public_playlists.rs | It reads each page of the route. |
| Date text | reuse | src/view_models/format.rs | `fmt_date` gives the date text of a row. |
| Tile grid | reuse | src/ui/shells/library/releases_tiles.rs | `render_tile_grid` holds the curator tiles and the playlist tiles. |
| Public playlist list items | extend | src/view_models/public_playlists.rs | It gives the curator rows, the heading and the other rows. |


## Do Not Change

- No change to a token, and no change to `src/assets/tokens.json`.
- No change to the playlist page and its Curator row (R-CURATOR-4).
- No change to the sorts, the default sort or the default view.
- No change in another repository.

## Acceptance Criteria

Mechanical:

- M1: a view model test with three publisher rows and four playlists (two confirmed, one with `unconfirmed_publisher`, one with no link) gives three curator rows, the heading "Other playlists" and two playlist rows. No confirmed playlist is in the items.
- M2: the second line of a curator row with count 4 and a date is "<word> · 4 playlists · <fmt_date text>". With count 1, it says "1 playlist". With a null date, it has no date.
- M3: with Newest and Reverse on, a curator row with a null date is last. With A to Z, the curator rows follow their titles. In each case, the curator rows come before the heading.
- M4: while the route read is Loading, the items are only the loading row. When it failed, the items are only the error row.
- M5: without `playlist_links`, the items are the playlist rows with no heading and no curator row.
- M6: the query test reads three pages and stops at the last page. A repeated cursor stops the read.
- M7: the contract guard passes with `PlaylistPublisherRow` mapped.
- M8: the commit checks of AGENTS.md pass.

Visual (the main session and the operator judge these):

- V1: Public playlists in Tiles and in Rows, in Dark and in Light, on a node with `playlist_links`. The curator rows come first, with no heading. The heading "Other playlists" comes after them. A row shows a line such as "Curator · 4 playlists · 3 Dec 2026".
- V2: a click on a curator row or tile opens the publisher page, and its Playlists section lists the playlists of the feed.

## Test Commands

- `cargo test --lib playlist`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each change. Give each test that you deleted and why. A delegate does not commit. It leaves its change in the working tree and reports it. If a change needs an architecture decision that this task does not give, stop and report. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

## Implementation Record

The [review](../reviews/musicindex-adr-0119-task-001-one-row-for-each-curator.md) records the changes, verification and operator procedure.
The existing destination row, role badge, tile and grid components supply the interface.
No new base component was needed.
