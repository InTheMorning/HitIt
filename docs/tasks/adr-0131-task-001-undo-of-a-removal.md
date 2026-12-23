# ADR 0131 Task 001: Undo Of A Removal

Status: Implemented - 2026-12-23. Operator visual checks V1 and V2 remain open.

Owner record: [ADR 0131](../adr/0131-the-status-bar-undoes-a-removal.md), Decisions 1 to 6. Read it first.

## Goal

Three removals get one undo: the status bar button "Undo" and Ctrl+Z (Cmd+Z on macOS).
The three removals are the first table of ADR 0131 Decision 4. No other removal changes.

## Rules For The Worker

- Read `AGENTS.md`, and `/home/citizen/.agents/skills/asd-ste100/SKILL.md` for comments and visible words.
- Do not commit. Do not run the app. Do not change files in `docs/`. The main session owns the documents.
- Before each Cargo command, run `. /tmp/claude-1000/s/475123854851/scratchpad/env.sh`. Add `--offline --locked`. Run one Cargo command at a time.
- Stop and report when a rule below conflicts with the code.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| App event list | extend | `src/view_models/app_events.rs` | A removal records an event with its undo id. |
| Status bar view model | extend | `src/view_models/status_bar.rs` | The latest event gets a typed action. |
| Status bar composite | extend | `src/ui/composites/status_bar.rs` | It draws the button "Undo" beside the event words. |
| Key binding registry | extend | `src/app/keyboard.rs` | It gets the command for Ctrl+Z. |
| Playlist remove functions | extend | `src/db.rs` | They return the rows before and after the removal. |
| Playlist commands | extend | `src/application/commands/playlist.rs` | They pass the removed rows to the caller. |
| Saved search store | extend | `src/db/saved_searches.rs` | The delete returns the row and its seen results. |
| Removal record | new | `src/db/removal_undo.rs` | Searched `src/db.rs`, `src/db/` and `~/build/musicindex-lib`. No code keeps deleted rows. |

## Behavior

### Store

1. `src/db/removal_undo.rs` owns the type `RemovedRows` and the function that puts the rows back.
   - Playlist form: for each changed playlist, its id, its `created_at`, its name, its rows before the removal and its rows after the removal. A row is `(track_id, position)`. Keep the raw positions. Do not calculate them again.
   - Saved search form: the stored row (id, query, start tab, time, name) and each row of `saved_search_seen`, with the initialised marker.
2. `playlist_remove_at`, `playlist_remove_entries`, `playlist_remove_track_everywhere` and `delete_saved_search` read the rows in the transaction of the delete. They return the removed rows. A call that deletes no row returns no removed rows. Extract one shared helper for the reads.
3. The undo function runs one transaction for all playlists of the removal. First it compares each playlist with the rows after the removal, and it compares `created_at`. A difference, a missing playlist or a missing track changes no row of any playlist and gives a typed result with the name of the playlist. A name change of the playlist is not a difference.
4. The undo of a saved search inserts the row with the same id, name, query, tab and time, and each seen row. When a different row holds the id or the name (the name check ignores case, as in this module), it changes no row and gives a typed result.
5. An undo sets `updated_at` of each playlist, as each other playlist write does.

### Library

1. `LibraryApp` holds at most one undo with an increasing id. A completed removal of the first table replaces it, and records an `AppEvent` that holds this id. Keep the undo type free of a renderer type.
2. The undo takes the record before it starts, so two fast presses do one undo. A refused undo or a database error puts the record back, unless a later removal set a new record. A successful undo ends it. There is no redo and no timer.
3. After a successful undo of playlist rows, do the same reloads as the removal: the playlists, the open playlist page, the RSS marks and the readiness report. The view updates in place.
4. After a successful undo of a saved search, reload the saved searches. If the present page is the page of that search and shows "This saved search was deleted.", restore the page through `restore_saved_search_page_for_nav`. Do not change the location.
5. When there is no undo, Ctrl+Z does nothing and records no event.
6. An undo of playlist rows uses the command runner, as the removal does.

### Words

The view model owns each text. Use these texts. Quote the title and the names with the characters `"`:

- `Removed "Title" from "Playlist".` for one track, and `Removed 3 tracks from "Playlist".` for more.
- `Removed "Title" from 2 playlists.` for "Remove from all playlists", and `Removed "Title" from "Playlist".` when one playlist held it.
- `Deleted the saved search "Name".`
- After the undo: `Put back "Title" in "Playlist".`, `Put back 3 tracks in "Playlist".`, `Put back "Title" in 2 playlists.` and `Put back the saved search "Name".`
- Refused: `Undo changed nothing. The playlist "Playlist" changed after the removal.` and `Undo changed nothing. The saved searches changed after the deletion.`
- A database error: `Undo changed nothing. ` and then the error text.

A track with no title uses `this track`, with no quotation marks.

### Status bar and keyboard

1. The event display gets `action: Option<StatusEventAction>`. It is `Undo` with a label and an accessibility label only when the id of the latest event is the id of the held undo. A later event has no button. Ctrl+Z still works then.
2. The button is "Undo", with the accessibility label `Undo. ` and then the event words. It comes directly after the event words. The words truncate, and the button does not shrink. Use the same button primitive, style and Tab index as the other items.
3. Add the action `UndoRemoval` and a key binding spec with `cmd-z`, in each tab. The binding context is `!Input`, so a text field with the focus gets its own undo. Add a scope for this. The button and the key call the same function of `TopApp`.

### Confirmations

1. The deletion of a saved search and "Remove from all playlists" run at once, with no confirmation.
2. Delete the two confirmation presenters, their view model types and functions, their tests and their entries in `src/app/fit_check/overlays.rs`. Search for each name to find code that nothing uses then. `playlists_holding_track` goes too if nothing uses it.
3. A label of these two actions that ends with `…` loses that character, because the action asks for nothing. Correct the tests of those labels.
4. The playlist deletion, the Library removal, the cached files and the Show cue do not change.

## Mechanical criteria

Each name starts with `adr_0131_`.

- M1: for each of the four store calls, the rows of `playlist_tracks`, `saved_searches` and `saved_search_seen` after the undo equal the rows before the removal. Include one track that is in a playlist two times, two playlists, and a playlist whose positions do not start at 0.
- M2: after an append, a move, a second removal or a deletion of one playlist, the undo changes no row of any playlist, and the result names the playlist.
- M3: an undo of a saved search changes no row when a new row holds its id or its name.
- M4: one undo only. A second removal replaces the first record. A second undo after a successful undo does nothing. A refused undo keeps the record.
- M5: Ctrl+Z with the focus in a text field undoes the text and does not dispatch `UndoRemoval`. Ctrl+Z with the focus out of a text field dispatches it. Use a real `gpui_component` input in a GPUI test, as `adr_0071_button_enter_precedes_active_pane_shortcut` does. Also test the binding for macOS.
- M6: the status bar view model gives the action only when the latest event holds the id of the held undo. The words tests cover each text.
- M7: the status bar fits at the two widths of the fit check with a long event and "Undo".
- M8: the two actions open no dialog. The labels have no `…`.
- M9: `cargo fmt -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings` and `cargo test --offline --locked` give no finding.

## Visual criteria

- V1: the status bar shows the result and "Undo" at a normal width and at a narrow width.
- V2: after "Undo", the open playlist page shows the tracks at their earlier positions, with no navigation.

## Agent Walk - 2026-12-23

The main session walked V1 and V2 on Xvfb with a scratch Library. After each undo, a comparison of the database gave the same rows as before the removal. The walk found two defects, and this task corrects them:

- "Undo" made the status bar 9 px higher, so the page moved. The bar now always has the height of a button.
- After "Remove from All Playlists" in the "Remove…" menu, the control with the focus was gone. No key reached the app, so Ctrl+Z did nothing. The focus now goes to the nearest focusable parent. If none remains, it goes to a fallback element (`restore_lost_focus` in `src/app.rs`).

These results close no operator gate.

## Recorded Choices

- A refused undo keeps its record. The refusal message has no button, but Ctrl+Z tries again.
- An undo across more than one playlist changes all of them or none.
- After the deletion of a saved search, the focus goes to the search field. Ctrl+Z then belongs to that field, so use the button "Undo" there.

## Operator Visual Check

Use a copy of your data or two playlists that you make for this check.

1. In a terminal, run `cd ~/build/HitIt && cargo run --bin hitit`.
2. Make a playlist with three or more tracks. Open it.
3. V1: Select two tracks, then remove them from the playlist. The status bar shows `Removed 2 tracks from "…".` and "Undo". Make the window as narrow as possible. "Undo" stays visible, and the page does not move when the button shows. A cut button is wrong.
4. V2: Click "Undo". The tracks come back at their earlier positions on the same page. Remove a track again and press Ctrl+Z. The result must be the same.
5. Cleanup: delete the playlist of this check.
