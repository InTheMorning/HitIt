# ADR 0097 Task 005 Fit Check

Date: 2026-12-05.

## Result

The test opens 39 overlay cases at 390 px and 940 px. It records 148 known faults.
[Task 011](../tasks/adr-0097-task-011-overlay-content-and-window-margins-fit.md) owns each fault.

The recorded faults are panel width, window margin, text overflow, word breaks and edge cuts. No control overlap occurs.
This task changes no layout or token. The test calls `App::set_reduce_motion(true)` to measure each panel after its entrance animation.
The operator prohibited Xvfb. This packet has no visual criterion.

The test uses the Figtree harness, an in-memory database and the existing Library fixture adapter.
Dialog handlers change no data. The test starts no broadcast service and writes no Library file.

## Inventory

Each entry names an opener in `src/app/fit_check/overlays.rs`.
The release, track, singles group and list bars use the same playlist popover.
The Settings groups use a tab row (ADR 0093). Thus the inventory has no Settings group popover.

- Inspect Sources.
- Update File Tags.
- Delete Playlist, row.
- Delete Playlist, page.
- Remove from All Playlists.
- Remove from Library, track.
- Remove from Library, release.
- Remove the selection.
- Delete Saved Search, row.
- Delete Saved Search, page.
- Use Defaults.
- Clear the Show Cue.
- Copy Public Playlist.
- Search field list, fields.
- Search field list, matching fields.
- Search field list, error.
- MusicBrainz release picker.
- Add to playlist, list.
- Add to playlist, create.
- Add to playlist, long list.
- Page selector, Diagnostics.
- Page selector, Recovery.
- Page selector, database task.
- Menu, tab bar More.
- Menu, list sort.
- Menu, saved search row.
- Menu, release page.
- Menu, track page.
- Menu, Show event picker.
- Menu, Show More.
- Menu, Remove.
- Menu, selected text Copy.
- Menu, release row.
- Menu, track row.
- Menu, playlist row.
- Menu, playlist entry row.
- Menu, right-click row.
- Row menu, Add to Playlist.
- Row menu, New Playlist.

## Components

The test extends the fit probe, window layers, popover, pointer menu and Library fixture adapter.
The dialog, copy dialog and Inspect Sources record test-only probes.
The search field list supplies its measured bounds to the test.
The native MusicBrainz picker shares its menu builder with the test.
The test reuses the release, track, saved-search, Show, sort, tab bar, removal and page-selector builders.
No new production component is necessary.

## Text Without Label Or Button Probes

These texts keep their current renderers. ADR 0097 task 006 owns their text probes.

| Surface | Text without a shared text probe |
|---|---|
| Native sheet | The title and native close control. |
| Native dialogs | The title and native input contents. Shared body labels and buttons have probes. |
| Search field list | Field labels, notices, source marks, values, examples and row notes use direct text children. |
| MusicBrainz release picker | Native menu item labels and native menu controls. Its panel geometry has a probe. |
| Playlist creation | The native input placeholder and entered name. The buttons have probes. |
| Empty playlist choices | The direct text "No playlists yet". The long-name fixtures have playlists. |
| Context menu with no actions | The direct text "No actions". The inventory uses menus with actions. |

A panel geometry probe proves that these native surfaces draw. It does not measure their text or control overlap.

## Verification

| Verification | Result |
|---|---|
| Fit probe unit tests | Green: 10 tests. |
| Overlay test | Green: 39 cases at 390 px and 940 px, with 148 known faults. |
| Architecture tests | Green: 416 guards. |
| Earlier fit tests | Seven pass. The Show test fails on two stale known fault entries. |
| `cargo test` | 3,506 library tests pass. One library test fails, and Cargo stops. |
| `cargo check` | Green. |
| `cargo fmt -- --check` | Green. |
| `cargo clippy --all-targets -- -D warnings` | Green. |
| `cargo build --bin hitit` | Green. The desktop binary follows the tests. |
| Packet component guards and local documentation links | Green. |

The Show test expects two overflows of the instance name. They no longer occur with the concurrent Show changes.
This task keeps those entries unchanged. ADR 0097 task 010 owns them.

Recorded test output:

```text
The known fault ""Show instance: Supercalifragilisticexpialidociousness40" overflows its area" of "Show, 390 px" no longer occurs. Remove its known_faults() entry, and update docs/tasks/adr-0097-task-010-show-page-name-and-transport-fit.md.

The known fault ""Show instance: Supercalifragilisticexpialidociousness40" overflows its area" of "Show, 940 px" no longer occurs. Remove its known_faults() entry, and update docs/tasks/adr-0097-task-010-show-page-name-and-transport-fit.md.
```

The STE checker findings refer to fixed UI labels, technical names, status terms and required table headings.
These words keep their source meanings. No glossary change is necessary.

## Recorded Fault Messages

These messages come from the reduced-motion test run. Coordinates describe that recorded draw.

```text
Inspect Sources, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "Compare ID3" overflows its area: 90 px wide from x = -153, and the window, panel or scroll area shows x = 0 to 390.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Inspect Sources, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Inspect Sources" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Inspect Sources, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Inspect Sources" is 560 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Update File Tags, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "Supercalifragilisticexpialidociousness40" overflows its area: 320 px wide from x = -12, and the window, panel or scroll area shows x = 0 to 308.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Update File Tags, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Review each change before the write.": it spans x = -12 to 308 and y = 117 to 138, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Update File Tags, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Review each change before the write." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Update File Tags, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Supercalifragilisticexpialidociousness40" enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Update File Tags, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Update File Tags" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Update File Tags, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Update File Tags" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Delete Playlist, row, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "It has 3 entries. The tracks stay in the Library.": it spans x = -12 to 308 and y = 133 to 154, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Delete Playlist, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "It has 3 entries. The tracks stay in the Library." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Delete Playlist, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Playlist, row" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Delete Playlist, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Playlist, row" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Delete Playlist, page, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "It has 3 entries. The tracks stay in the Library.": it spans x = -12 to 308 and y = 133 to 154, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Delete Playlist, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "It has 3 entries. The tracks stay in the Library." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Delete Playlist, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Playlist, page" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Delete Playlist, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Playlist, page" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "Supercalifragilisticexpialidociousness40" overflows its area: 320 px wide from x = -12, and the window, panel or scroll area shows x = 0 to 308.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "The app removes Supercalifragilisticexpialidociousness40 from 3 playlists. The track stays in the library.": it spans x = -12 to 308 and y = 133 to 196, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Supercalifragilisticexpialidociousness40" enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "The app removes Supercalifragilisticexpialidociousness40 from 3 playlists. The track stays in the library." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from All Playlists" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Remove from All Playlists, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from All Playlists" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Remove from Library, track, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Supercalifragilisticexpialidociousness40 is in 3 playlists.": it spans x = -12 to 308 and y = 117 to 159, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove from Library, track, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Supercalifragilisticexpialidociousness40 is in 3 playlists." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove from Library, track, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from Library, track" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Remove from Library, track, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from Library, track" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Remove from Library, release, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Supercalifragilisticexpialidociousness40 is in 3 playlists.": it spans x = -12 to 308 and y = 117 to 159, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove from Library, release, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Supercalifragilisticexpialidociousness40 is in 3 playlists." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove from Library, release, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from Library, release" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Remove from Library, release, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove from Library, release" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Remove the selection, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "In: Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40" overflows its area: 320 px wide from x = -12, and the window, panel or scroll area shows x = 0 to 308.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove the selection, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "Supercalifragilisticexpialidociousness40" overflows its area: 320 px wide from x = -12, and the window, panel or scroll area shows x = 0 to 308.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove the selection, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "This track is in 3 playlists." overflows its area: 320 px wide from x = -12, and the window, panel or scroll area shows x = 0 to 308.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove the selection, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Review each item below. "Remove" takes every one out of the Library.": it spans x = -12 to 308 and y = 117 to 159, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "In: Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40" enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Review each item below. "Remove" takes every one out of the Library." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Supercalifragilisticexpialidociousness40" enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "This track is in 3 playlists." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove the selection" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Remove the selection, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Remove the selection" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Delete Saved Search, row, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Delete the saved search "Supercalifragilisticexpialidociousness40"? The Library and the downloads do not change.": it spans x = -12 to 308 and y = 117 to 180, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Delete Saved Search, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Delete the saved search "Supercalifragilisticexpialidociousness40"? The Library and the downloads do not change." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Delete Saved Search, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Saved Search, row" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Delete Saved Search, row, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Saved Search, row" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Delete Saved Search, page, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Delete the saved search "Supercalifragilisticexpialidociousness40"? The Library and the downloads do not change.": it spans x = -12 to 308 and y = 117 to 180, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Delete Saved Search, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Delete the saved search "Supercalifragilisticexpialidociousness40"? The Library and the downloads do not change." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Delete Saved Search, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Saved Search, page" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Delete Saved Search, page, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Delete Saved Search, page" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Use Defaults, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "This resets the General and Library settings to the defaults and saves them. You cannot undo this.": it spans x = -12 to 308 and y = 117 to 159, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Use Defaults, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "This resets the General and Library settings to the defaults and saves them. You cannot undo this." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Use Defaults, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Use Defaults" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Use Defaults, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Use Defaults" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Clear the Show Cue, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "This removes the stored cue.": it spans x = -12 to 308 and y = 117 to 138, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Clear the Show Cue, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "This removes the stored cue." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Clear the Show Cue, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Clear the Show Cue" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Clear the Show Cue, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Clear the Show Cue" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Copy Public Playlist, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Copy Supercalifragilisticexpialidociousness40 to a new local playlist. The copy downloads no file.": it spans x = -12 to 308 and y = 117 to 159, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Copy Public Playlist, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content "Copy Supercalifragilisticexpialidociousness40 to a new local playlist. The copy downloads no file." enters the window margin of 16 px.
Move the content inside the window margin, and let each child shrink.
```

```text
Copy Public Playlist, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Copy Public Playlist" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Copy Public Playlist, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Copy Public Playlist" is 448 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Search field list, fields, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, fields" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Search field list, fields, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, fields" is 480 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Search field list, matching fields, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, matching fields" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Search field list, matching fields, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, matching fields" is 480 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Search field list, error, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, error" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Search field list, error, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Search field list, error" is 480 px wide, and the window allows 358 px.
Give the sheet the width min(design width, window width - 2 × margin), and let each child shrink.
```

```text
Add to playlist, list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 43 to 292.39197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 43 to 289.45398, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 43 to 291.42996, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "Supercalifragilisticexpialidociousness40 12": it spans x = 31 to 247 and y = 739 to 779, and the area shows x = 0 to 390 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 43 to 292.39197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 43 to 289.45398, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 10" overflows the control box: the text spans x = 43 to 297.83896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 11" overflows the control box: the text spans x = 43 to 294.90094, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 12" overflows the control box: the text spans x = 43 to 296.87695, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 13" overflows the control box: the text spans x = 43 to 296.61694, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 14" overflows the control box: the text spans x = 43 to 297.61795, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 15" overflows the control box: the text spans x = 43 to 296.96796, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 16" overflows the control box: the text spans x = 43 to 296.91595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 17" overflows the control box: the text spans x = 43 to 296.57794, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 18" overflows the control box: the text spans x = 43 to 297.42297, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 19" overflows the control box: the text spans x = 43 to 296.91595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 43 to 291.42996, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 20" overflows the control box: the text spans x = 43 to 299.81497, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 21" overflows the control box: the text spans x = 43 to 296.87695, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 22" overflows the control box: the text spans x = 43 to 298.85297, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 23" overflows the control box: the text spans x = 43 to 298.59296, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 24" overflows the control box: the text spans x = 43 to 299.59396, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 25" overflows the control box: the text spans x = 43 to 298.94397, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 26" overflows the control box: the text spans x = 43 to 298.89197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 27" overflows the control box: the text spans x = 43 to 298.55396, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 28" overflows the control box: the text spans x = 43 to 299.39896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 29" overflows the control box: the text spans x = 43 to 298.89197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 3" overflows the control box: the text spans x = 43 to 291.16995, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 4" overflows the control box: the text spans x = 43 to 292.17096, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 5" overflows the control box: the text spans x = 43 to 291.52097, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 6" overflows the control box: the text spans x = 43 to 291.46896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 7" overflows the control box: the text spans x = 43 to 291.13095, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 8" overflows the control box: the text spans x = 43 to 291.97595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 9" overflows the control box: the text spans x = 43 to 291.46896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Menu, tab bar More, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Menu, tab bar More" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Menu, Show event picker, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the label "Supercalifragilisticexpialidociousness40 · Selected" breaks inside the word "Supercalifragilisticexpialidociousness40".
Give the label more width, make the text shorter, or let the row wrap between the controls (musicindex ADR 0020 R-FIT-1 item 2). A URL or a GUID can use Label::break_anywhere (ADR 0097 Decision 4).
```

```text
Menu, Show event picker, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the label "Supercalifragilisticexpialidociousness40" breaks inside the word "Supercalifragilisticexpialidociousness40".
Give the label more width, make the text shorter, or let the row wrap between the controls (musicindex ADR 0020 R-FIT-1 item 2). A URL or a GUID can use Label::break_anywhere (ADR 0097 Decision 4).
```

```text
Menu, Show More, 390 px:
musicindex ADR 0077 R-SHEET-2: at 390 px the sheet "Menu, Show More" enters the window margin of 16 px.
Move the sheet and its content inside the window margin.
```

```text
Row menu, Add to Playlist, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 155 to 404.39197, and the control spans x = 143 to 359.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Row menu, Add to Playlist, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 155 to 401.45398, and the control spans x = 143 to 359.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Row menu, Add to Playlist, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 155 to 403.42996, and the control spans x = 143 to 359.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Inspect Sources, 940 px:
musicindex ADR 0077 R-SHEET-2: at 940 px the sheet "Inspect Sources" enters the window margin of 20 px.
Move the sheet and its content inside the window margin.
```

```text
Add to playlist, list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 43 to 292.39197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 43 to 289.45398, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 43 to 291.42996, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px an edge cuts "Supercalifragilisticexpialidociousness40 12": it spans x = 31 to 247 and y = 739 to 779, and the area shows x = 0 to 940 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 43 to 292.39197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 43 to 289.45398, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 10" overflows the control box: the text spans x = 43 to 297.83896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 11" overflows the control box: the text spans x = 43 to 294.90094, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 12" overflows the control box: the text spans x = 43 to 296.87695, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 13" overflows the control box: the text spans x = 43 to 296.61694, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 14" overflows the control box: the text spans x = 43 to 297.61795, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 15" overflows the control box: the text spans x = 43 to 296.96796, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 16" overflows the control box: the text spans x = 43 to 296.91595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 17" overflows the control box: the text spans x = 43 to 296.57794, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 18" overflows the control box: the text spans x = 43 to 297.42297, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 19" overflows the control box: the text spans x = 43 to 296.91595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 43 to 291.42996, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 20" overflows the control box: the text spans x = 43 to 299.81497, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 21" overflows the control box: the text spans x = 43 to 296.87695, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 22" overflows the control box: the text spans x = 43 to 298.85297, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 23" overflows the control box: the text spans x = 43 to 298.59296, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 24" overflows the control box: the text spans x = 43 to 299.59396, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 25" overflows the control box: the text spans x = 43 to 298.94397, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 26" overflows the control box: the text spans x = 43 to 298.89197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 27" overflows the control box: the text spans x = 43 to 298.55396, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 28" overflows the control box: the text spans x = 43 to 299.39896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 29" overflows the control box: the text spans x = 43 to 298.89197, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 3" overflows the control box: the text spans x = 43 to 291.16995, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 4" overflows the control box: the text spans x = 43 to 292.17096, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 5" overflows the control box: the text spans x = 43 to 291.52097, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 6" overflows the control box: the text spans x = 43 to 291.46896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 7" overflows the control box: the text spans x = 43 to 291.13095, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 8" overflows the control box: the text spans x = 43 to 291.97595, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Add to playlist, long list, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 9" overflows the control box: the text spans x = 43 to 291.46896, and the control spans x = 31 to 247.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Menu, Show event picker, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the label "Supercalifragilisticexpialidociousness40 · Selected" breaks inside the word "Supercalifragilisticexpialidociousness40".
Give the label more width, make the text shorter, or let the row wrap between the controls (musicindex ADR 0020 R-FIT-1 item 2). A URL or a GUID can use Label::break_anywhere (ADR 0097 Decision 4).
```

```text
Menu, Show event picker, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the label "Supercalifragilisticexpialidociousness40" breaks inside the word "Supercalifragilisticexpialidociousness40".
Give the label more width, make the text shorter, or let the row wrap between the controls (musicindex ADR 0020 R-FIT-1 item 2). A URL or a GUID can use Label::break_anywhere (ADR 0097 Decision 4).
```

```text
Row menu, Add to Playlist, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 0" overflows the control box: the text spans x = 705 to 954.39197, and the control spans x = 693 to 909.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Row menu, Add to Playlist, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 1" overflows the control box: the text spans x = 705 to 951.454, and the control spans x = 693 to 909.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

```text
Row menu, Add to Playlist, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px the text of the control "Supercalifragilisticexpialidociousness40 2" overflows the control box: the text spans x = 705 to 953.42993, and the control spans x = 693 to 909.
Give the control more width, make the text shorter, or let the row wrap (ADR 0097 Decision 4).
```

## Operator visual check

None for this packet. Task 011 and ADR 0101 task 013 keep the layout correction checks open.
