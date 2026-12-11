# ADR 0116 Task 005: The Sidebar Marks The List Of The Page

## Status

Ready - 2026-12-11. It corrects defects 7 and 8 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

## Goal

After Back and Forward, the sidebar marks the list that holds the page. A drag held over "My playlists" opens that list from each other page, also from a playlist page.

## Authority

- [ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decision 1: an item opens over its list. Decision 12: one navigation stack. The main session found no HitIt text that states the sidebar mark of an item page. This task uses the mark that a click path shows today.
- [ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 6: "While a track is held over it, the page opens My playlists, and the track drops on a playlist row there."

The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `35d976c`, read or seen on 2026-12-11 by the main session.

- Steps: Releases, a release page, Artists, Back. The release page shows, and the sidebar marks Artists.
- Steps: drag a track from a release page to "My playlists", drop it, Back. The release page shows, and the sidebar marks My playlists.
- `sidebar_row_for_mount` (`src/app.rs`) reads `active_destination` of the Library view model.
- `hydrate_detail_from_nav` (`src/library/app_impl.rs`) sets this destination only for the entries `Destination` and `SavedSearch`. For an item page, the destination of the page before stays.
- `WorkspaceNav` holds the path of each location, and `root` (`src/view_models/workspace/nav.rs`) gives its first page.
- `SpringLoadVm::enter` (`src/view_models/library.rs`) starts no timer when the destination is the active destination. It does not know if a page is open over that list. Thus a drag from a playlist page to "My playlists" opens nothing, and a track of one playlist cannot go to a different playlist by a drag. After the first defect, a drag from a release page also opens nothing.
- Many functions of `src/library/app_impl.rs` read `active_destination`, for example the keys of a list row.

## Change

1. When the app restores or opens a location, set the active destination from the root of its path, when that root is a destination or a saved search. Do this at one place for each entry type. Do not run the side effects of `show_destination_list` for an item page.
2. Give `spring_load_pointer` the fact that a page is open over the list. `SpringLoadVm::enter` starts no timer only when the list itself is on the screen.
3. A results page of a typed search sets the destination Search.
4. Examine each reader of `active_destination`, and report if its result changes after Back.
5. Documents in the same change: the status and the report of this file, and the two lines of section 2 in the pending human checks.

Operator choice, 2026-12-11: a results page marks "Search", as a saved search does.


## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Navigation stack | reuse | src/view_models/workspace/nav.rs | It holds the root of each location. |
| Page restore | extend | src/library/app_impl.rs | It sets the destination for each page. |
| Spring-load state | extend | src/view_models/library.rs | It needs the fact that a page is open over the list. |

## Mechanical Criteria

1. A test: the path Releases, release page, Artists, Back gives the active destination Releases. Forward gives Artists.
2. A test: the same for a playlist page under My playlists and for an artist page under Artists.
3. A test: a search from Releases gives the active destination Search, and Back gives Releases.
4. A test: `SpringLoadVm::enter` for My playlists starts a timer when a playlist page is open, and starts none when the list My playlists is on the screen.
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: open a release from Releases, click Artists, then Back. The sidebar marks Releases.
- V2: on a playlist page, drag an entry by its handle and hold it over "My playlists". The list opens. Drop the entry on a different playlist. Its count increases by 1, and the first playlist does not change.
- V3: open Releases and search "haleen". The sidebar marks Search. Push Back. The sidebar marks Releases.
- V4: during the same drag, the row of the first playlist accepts no drop (ADR 0083 task 008 V5).
