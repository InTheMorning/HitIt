# ADR 0116 Task 005: The Sidebar Marks The List Of The Page

## Status

Implemented - 2026-12-11. Visual checks V1 to V4 are open. It corrects defects 7 and 8 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

## Goal

After Back and Forward, the sidebar marks the list that holds the page. A drag held over "My playlists" opens that list from each other page, also from a playlist page.

## Authority

- [ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decision 1: an item opens over its list. Decision 12: one navigation stack. The main session found no HitIt text that states the sidebar mark of an item page. This task uses the mark that a click path shows today.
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


## Implementation report

The page restore code gives the navigation root to `LibraryViewModel::restore_destination`.
This method sets the destination for a list root, a saved search, or a typed search.
An item page keeps the destination of its navigation root after Back and Forward.
The item page does not call `show_destination_list` or clear the list selections.

`SpringLoadVm::enter` receives `music_page_open` from `spring_load_pointer`.
A playlist page can thus start the timer for My playlists.
The My playlists list on the screen starts no timer.
The existing drag payload keeps its source playlist ID, so the source playlist refuses its own entries.

Components extended: page restore and spring-load state from the Base components table.
The existing navigation stack supplies its root without a change.
Searches covered these owners and `~/build/musicindex-lib` before the code change.
No new component was necessary.

### Readers of active_destination

Each production reader was examined.
The results below describe a Back move from a different destination to an item page.

| Reader | Result after Back |
|---|---|
| `LibraryApp::active_destination`, `TopApp::sidebar_row_for_mount` | They give and mark the restored root destination. |
| `spring_load_pointer` | It reads the restored destination and permits a timer over an open page. |
| `mark_row_for_keyboard_entry`, `reveal_focused_row`, `focused_row_keys` | They select the restored list and its focus state. |
| `move_focused_playlist`, `move_selection_focus`, `disclose_focused_group` | They use the restored list. The hidden list ignores keys. |
| `toggle_focused_selection`, `select_each_list_row`, `open_focused_selection_row`, `clear_focused_selection` | They use the restored list. The hidden list ignores keys. |
| `header_action_for_list_column`, `toggle_list_column_selection_mode` | They use the restored list and its selection mode. |
| `render_list_column` | Its content, row count, and focus state come from the restored list. |
| `set_music_list_scope`, `request_default_name_list` | They use the restored destination when called. An item restore starts no request. |
| `TopApp::view_menu_target` | The existing page and search checks select the menu target before the destination check. |
| `LibraryViewModel::active_destination` | It returns the restored field. Its existing default test expects Releases. |

The calls to `set_active_destination` in existing tests remain test setup.

### Verification

- `cargo fmt --check`: Green.
- `cargo clippy --all-targets -- -D warnings`: Green.
- `cargo test --lib adr_0116_task_005`: Green, 3 tests.
- `cargo test --test architecture_tests`: Green, 423 tests.
- `cargo test --lib adr_0083_track_drag`: Green, 10 tests.
- The component table check: Green.

The shared STE checker examined both changed documents.
Existing findings outside the changed prose were left unchanged.
The remaining findings in the added prose name software operations, controls, or state.
They were examined for technical meaning.
The app was not started, as requested.
Visual checks V1 to V4 remain open.

## Operator visual check

Needs: a desktop session, network access, and two local playlists with one or more entries in the first playlist.
The second playlist must not contain the selected entry.

1. Close each HitIt window.
2. Use these commands in a desktop terminal:

   ```bash
   cd ~/build/HitIt
   cargo build --bin hitit
   target/debug/hitit &
   ```

3. Open a release from Releases.
4. Select Artists, then Back. Make sure the sidebar marks Releases (V1).
5. Select Forward. Make sure the sidebar marks Artists.
6. Open the first playlist from My playlists.
7. Drag one entry by its handle onto My playlists in the sidebar.
8. Hold the entry there until the list opens (V2).
9. Hold the entry over its source playlist. Make sure this row refuses the drop (V4).
10. Drop the entry onto the second playlist. Its count must increase by one (V2).
11. Open the first playlist. Make sure its entries did not change (V2).
12. Open Releases and search for "haleen". Make sure the sidebar marks Search (V3).
13. Select Back. Make sure the sidebar marks Releases (V3).
14. Remove the test entry from the second playlist to undo the addition.
15. Close HitIt.
