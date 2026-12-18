# ADR 0101 Task 013: Sheet Width Report

Status: Mechanical checks are Green. The main session walked part of the visual check on Xvfb. The operator visual checks are open.

## Changes

The window margin function supplies 16 px below 940 px and 20 px at 940 px and above.
The sheet width function limits the design width to the window width less the two margins.
The dialog and sheet builders read the window width at each render.

Confirmation dialogs and Copy Public Playlist have bodies that can shrink.
Their button rows wrap between buttons.
Inspect Sources keeps the right window margin.
The search field list reserves the window margin in the height it calculates.
Its position and the pointer menu position use the shared gpui-base Positioner.
The GPUI `snap_to_window_with_margin` method applies its margin only after content crosses the window edge.

The Positioner clamps content between the two window margins.

The popup host of gpui-base keeps 8 px from the window edge, and no API changes that margin.
The popover adds the remaining distance as padding only on the two sides away from the trigger and its alignment edge.
Thus a popover stays at its trigger, and the alignment edge keeps 8 px.
The More menu of the tab bar aligns at the window edge. Its fault stays marked for task 011.

The surface keeps its design width.
The MusicBrainz release picker limits its width with its border.
Its wrapper adds the window margin and makes a new menu when the window width changes.
The playlist selections have a vertical scroll area with a 320 px height limit at `ScaleFactor::Medium`.
The popover and the row menu use this same list.

## Mechanical Checks

| Criterion | Test | Result |
|---|---|---|
| M1 | `ui::tokens::sheet_margin_tests::adr_0101_window_margin_changes_at_940_px` | Green |
| M2 | `ui::layouts::sheet_width_tests::adr_0101_sheet_width_keeps_the_window_margins` | Green |
| M2, picker | `ui::composites::musicbrainz_panel::tests::adr_0101_musicbrainz_picker_keeps_the_window_margin` | Green |
| M3 | `app::fit_check::overlays::adr_0097_the_overlays_fit_at_the_two_widths` | Green |
| M4 | `ui::composites::playlist_popover::tests::adr_0101_playlist_choices_scroll_above_320_px` | Green |
| M6 | `ui::primitives::popover::tests::adr_0101_a_popover_stays_at_its_trigger` | Green |
| M5 | Full tests, strict clippy, format check and desktop build | Green |

The architecture guards require Positioner and the window margin function.
The component margin has a named constant because gpui-base does not scale it.

The full test suite is Green: 3,716 unit tests and 428 architecture guards passed.
The 10 documentation examples remain ignored.
The CLI version test is Green.
The compiler, format check and strict clippy check are Green.
The desktop binary build is Green.

The M4 test scrolls 20 playlists and checks that the last button enters the scroll area.
The prose check reports recorded interface labels and technical terms.

## Widths At 390 px

These values are width limits at `ScaleFactor::Medium`. They are not screenshot measurements.
The menu and popover widths include their padding and border.
The MusicBrainz values include the outer border.

| Surface | Before | After |
|---|---|---|
| Inspect Sources | 560 px | 358 px |
| Update File Tags | 448 px | 358 px |
| Delete Playlist, row | 448 px | 358 px |
| Delete Playlist, page | 448 px | 358 px |
| Remove from All Playlists | 448 px | 358 px |
| Remove from Library, track | 448 px | 358 px |
| Remove from Library, release | 448 px | 358 px |
| Remove the selection | 448 px | 358 px |
| Delete Saved Search, row | 448 px | 358 px |
| Delete Saved Search, page | 448 px | 358 px |
| Use Defaults | 448 px | 358 px |
| Delete cached file | 448 px | 358 px |
| Clear the Show Cue | 448 px | 358 px |
| Start in Studio | 448 px | 358 px |
| End in Studio | 448 px | 358 px |
| Delete live item | 448 px | 358 px |
| All Live Items | 448 px | 358 px |
| Copy Public Playlist | 448 px | 358 px |
| Prepare Live Item | 352 px | 352 px |
| Edit Live Item | 352 px | 352 px |
| Search field list, fields | 480 px | 358 px |
| Search field list, matching fields | 480 px | 358 px |
| Search field list, error | 480 px | 358 px |
| MusicBrainz release picker | 322 to 522 px | 322 to 358 px |

| Surface | Before | After |
|---|---|---|
| Add to playlist, create | 238 px | 238 px |
| Page selector, Diagnostics | 230 px | 230 px |
| Page selector, Recovery | 230 px | 230 px |
| Page selector, database task | 230 px | 230 px |
| Menu, tab bar More | 238 px | 238 px |
| Menu, list sort | 238 px | 238 px |
| Menu, saved search row | 238 px | 238 px |
| Menu, release page | 238 px | 238 px |
| Menu, track page | 238 px | 238 px |
| Menu, Show More | 238 px | 238 px |
| Menu, Remove | 238 px | 238 px |
| Menu, selected text Copy | 238 px | 238 px |
| Menu, release row | 238 px | 238 px |
| Menu, track row | 238 px | 238 px |
| Menu, playlist row | 238 px | 238 px |
| Menu, playlist entry row | 238 px | 238 px |
| Menu, right-click row | 238 px | 238 px |
| Row menu, New Playlist | 238 px | 238 px |

The playlist list, playlist creation controls, menus and page selectors keep their design widths.
Their placement changes to keep the window margin.
At 940 px, each design width stays the same.

## Text With No Break Point

The fixture title is `Supercalifragilisticexpialidociousness40`.
It supplies track, playlist, release, feed and live item names.
The numbered playlist names append a space and a number to this title.
The long word remains in each numbered name.
The Show event picker also appends ` · Selected` to this title.

Source names can have the same structure.
The Inspect Sources content can contain URLs, GUIDs, paths, node keys and npubs.
This task changes no address. Task 004 owns the short form of an address.

## Remaining Faults

Task 011 owns the remaining text faults.
The width correction removes 98 marks. The 78 text fault marks remain.
The fixture word above identifies each text in this table.

| Surface | Widths | Text | Fault count | Fault |
|---|---|---|---|---|
| Menu, Show feed | 390 and 940 px | The fixture word | 2 | The text exceeds the control box. |
| Add to playlist, list | 390 and 940 px | The fixture word with each number from 0 through 2 | 6 | The text exceeds the control box. |
| Add to playlist, long list | 390 and 940 px | The fixture word with each number from 0 through 29 | 60 | The text exceeds the control box. |
| Row menu, Add to Playlist | 390 and 940 px | The fixture word with each number from 0 through 2 | 6 | The text exceeds the control box. |
| Menu, Show event picker | 390 and 940 px | The fixture word, with and without ` · Selected` | 4 | The label breaks in the word. |

## Changed Files

- `src/ui/tokens.rs`
- `src/ui/layouts.rs`
- `src/ui/composites/confirmation_dialog.rs`
- `src/ui/composites/inspect_sources_sheet.rs`
- `src/ui/composites/search_field_list.rs`
- `src/ui/composites/playlist_popover.rs`
- `src/ui/composites/musicbrainz_panel.rs`
- `src/ui/primitives/context_menu.rs`
- `src/ui/primitives/popover.rs`
- `src/ui/shells/library/public_playlists.rs`
- `src/library/public_playlists.rs`
- `src/app/studio_show.rs`
- `src/app/fit_check/overlays.rs`
- `tests/architecture_tests.rs`
- `AGENTS.md`
- `docs/tasks/adr-0101-task-013-sheets-fit-the-window.md`
- `docs/tasks/adr-0097-task-011-overlay-content-and-window-margins-fit.md`
- `docs/plans/adr-0101-design-language-phase-plan.md`
- `docs/pending-human-checks.md`
- `docs/reviews/adr-0101-task-013-sheets-fit-the-window.md`

## Agent Visual Check - 2026-12-18

The main session ran the app on Xvfb with scratch folders, in Dark, at 390 px and at 940 px.

- The search field list, the More menu and the "Use the default settings?" confirmation have 16 px on each side at 390 px. The text of the confirmation wraps.
- The first change put the popover padding on all four sides. The sort menu of Releases then moved 12 px down and 12 px left from its button at 940 px. The correction removed that move. At 940 px the sort menu is the same as at HitIt `c3c5146`. At 390 px it keeps 16 px from the left window edge, and at `c3c5146` it kept 8 px.
- At 390 px the More menu of the tab bar keeps 8 px at its right edge. This is the known fault above.
- At 390 px the arrow of the sort menu is not above its button. HitIt `c3c5146` shows the same arrow, so this change did not cause it.
- The agent did not walk Inspect Sources, Copy Public Playlist, All Live Items, the playlist scroll or the MusicBrainz picker. The scratch Library has no tracks, playlists or Studio connection.

## Operator visual check

These checks need a desktop session, Library tracks, a public playlist and a minimum of 20 local playlists.
The Studio checks also need a configured Studio connection with granted live items.

1. Use `cargo build --bin hitit` in the repository.
2. Use `target/debug/hitit` in a desktop terminal.
3. Set the window width to 390 px.
4. Open Inspect Sources on a Library track.
5. Open a confirmation dialog. Select Cancel after the check.
6. Open the search field list.
7. Examine a 16 px space on each side of these surfaces.
8. Open Copy Public Playlist. Select Cancel after the check.
9. Open All Live Items if the Studio connection is available.
10. Open Add to playlist with a minimum of 20 playlists.
11. Scroll to the last playlist.
12. Open the Add to Playlist level of a track row menu.
13. Scroll to the last playlist again.
14. Open the MusicBrainz release picker if candidates are available.
15. Set the window width to 940 px.
16. Do steps 4 to 14 again.
17. Make sure that the design widths stay the same at 940 px.
18. Do steps 3 to 17 in Dark and Light.
19. Examine cut controls, overlapping controls, or horizontal scrolling. These results are incorrect.
20. Close each surface without submitting a change.
21. Set the initial window dimensions and theme if necessary.
22. Close HitIt.

These procedures create no Library or Studio item. No data cleanup is necessary.
