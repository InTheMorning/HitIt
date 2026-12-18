# ADR 0097 Task 011: The Overlay Content And Window Margins Fit

Status: Ready - 2026-12-18. Task 013 corrects the width, window margin and scroll faults. The 78 text faults remain. The visual checks are open.

## Goal

At 390 px and 940 px, the overlays have no recorded fit fault. The overlay test then has no known fault of this task.

## Authority

- [ADR 0097](../adr/0097-the-fit-check-at-two-widths.md) Decisions 2, 4, 5 and 6 own the fit check.
- musicindex ADR 0065 R-FIT-3 owns text overflow, word breaks, edge cuts and control overlap.
- musicindex ADR 0077 R-SHEET-2 owns the panel width and the window margin.
- [ADR 0101 task 013](adr-0101-task-013-sheets-fit-the-window.md) also owns the panel width correction. Do the panel width correction in one task.

## Faults Found By Task 005

The test found these faults on 2026-12-05. The fixture uses `Supercalifragilisticexpialidociousness40`, with no space.

The [run report](../reviews/adr-0097-task-005-fit-check.md) gives each full fault message. Its inventory names each tested surface.

| Width | Text or control | Fault | Owner |
|---|---|---|---|
| 390 px | Inspect Sources | The 560 px panel exceeds the 358 px limit. A control does not show. | `src/ui/composites/inspect_sources_sheet.rs` |
| 940 px | Inspect Sources | The right sheet enters the 20 px window margin. | `src/ui/composites/inspect_sources_sheet.rs` |
| 390 px | The confirmation dialogs and Copy Public Playlist | Each 448 px panel exceeds the 358 px limit. Their content crosses the window edge and margin. | `src/ui/composites/confirmation_dialog.rs` and `src/ui/shells/library/public_playlists.rs` |
| 390 px | Search field list | The 480 px panel exceeds the 358 px limit. | `src/ui/composites/search_field_list.rs` |
| 390 px | The tab bar More menu and the Show More menu | Each panel enters the 16 px window margin. | `src/ui/primitives/popover.rs` |
| 390 px and 940 px | Long playlist names and the playlist submenu | Text overflows the control boxes. | `src/ui/composites/playlist_popover.rs` and `src/ui/composites/track_row_menu.rs` |
| 390 px and 940 px | The long playlist list | The window edge cuts a control when the list exceeds its height limit. | `src/ui/composites/playlist_popover.rs` |
| 390 px and 940 px | The Show event picker | Long event names break in a word. | `src/ui/composites/show_detail_panel.rs` |

### Studio Controls Of ADR 0123 - 2026-12-08

The overlay fit test records 24 more faults from packet d part 1 of ADR 0123 task 001.
The three confirmations and All Live Items use the 448 px dialog width. At 390 px, their content crosses the window edge and margin.
The Show feed menu has text overflow with a long feed name at 390 px and 940 px.
The shared dialog and menu corrections of this task own these faults. The test keeps each fault until its correction.

## Task 013 Corrections - 2026-12-18

[ADR 0101 task 013](adr-0101-task-013-sheets-fit-the-window.md) removes 98 corrected marks.
The [report](../reviews/adr-0101-task-013-sheets-fit-the-window.md#remaining-faults) lists all 78 remaining faults.
This task keeps their marks. They are long control text faults and word break faults.
The report procedure checks the width and scroll changes. The visual checks remain open.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Overlay fit test | reuse | src/app/fit_check/overlays.rs | Its known faults identify each fault of this task. |
| Fit probe | reuse | src/ui/primitives/fit_probe.rs | It checks one layer and the window margin. |
| Floating panel | extend | src/ui/primitives/popover.rs | Correct the same panel faults at their shared owner. |
| Confirmation dialog | extend | src/ui/composites/confirmation_dialog.rs | Correct the same dialog width and child faults. |
| Playlist choices | extend | src/ui/composites/playlist_popover.rs | Correct the list height and long selection text. |

## Required Changes

1. Examine each fault against the run report and its shared owner.
2. Correct each fault without a token change.
3. Keep the full text through the disclosure that the owning ADR permits.
4. Remove each corrected entry from `known_faults()` in `src/app/fit_check/overlays.rs`.
5. Update the run report and the pending human checks.

## Do Not Change

- No change to the fit rules or their tolerance.
- No removal of a fixture to hide a fault.
- No change to payment, Library files or broadcast services.

## Acceptance Criteria

Mechanical:

- The overlay test passes without a known fault that cites this task.
- The earlier fit tests pass.
- The tests, `cargo build`, format check and strict clippy check pass.

Visual:

- At 390 px and 940 px, each corrected overlay keeps its window margin in Light and Dark.
- Each control shows or can be reached through scrolling.
- No text crosses a control edge. No control overlaps a different control in its layer.
- The full name remains available through the disclosure that its owning ADR permits.

## Test Commands

- `cargo test --lib ui::primitives::fit_probe`
- `cargo test --lib app::fit_check`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Record the changed files and the method of each fix. Record the remaining known faults and operator checks.

## Operator visual check

This check remains open. Task 013 supplies the width and scroll fixes. It needs Library tracks, a public playlist and a stored Show Cue.
It needs a minimum of 30 playlists, with three long names. A Library track must be in more than one playlist.
The Show checks need a configured publisher host and stored events with long labels.

1. Use `cargo build --bin hitit` in a terminal.
2. Use `target/debug/hitit` in a desktop session.
3. Set the window width to 390 px.
4. Open Inspect Sources on a Library track.
5. Open each confirmation in the report inventory. Select Cancel after each check.
6. Open Copy Public Playlist. Select Cancel after the check.
7. Open the search field list and the playlist choices.
8. Open the playlist creation form. Examine the long playlist list and each long name.
9. Open the Show event picker and its More menu.
10. Repeat steps 4 to 9 at 940 px, in Light and Dark.
11. Examine the visual criteria above.
12. Close HitIt. Set the initial window width and theme if necessary.

Incorrect: an edge cuts text, controls overlap, or content enters the window margin.
