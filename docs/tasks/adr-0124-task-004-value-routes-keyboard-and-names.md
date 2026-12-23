# ADR 0124 Task 004: The Value Routes Panel Opens With The Keyboard

Status: Implemented - 2026-12-23. M1 to M7 are Green. V1 to V3 remain open for the operator.

- Owner: [ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 11, which adopts the shared interface rules. The rules are musicindex ADR 0082 R-ROUTES-1 items 7 and 8 and R-ROUTES-2 item 6, and musicindex ADR 0026 R-FOCUS-1. The invariant "a Music column must bring a focused control into view" is in ADR 0132.
- Source: operator choice of 2026-12-23, item 11 of [Decisions For The Operator](../pending-human-checks.md#decisions-for-the-operator).

## Goal

A person can open the payment routes in the Inspect Sources sheet with the keyboard. A screen reader gets a name for the payment cell, for each recipient row and for the share bar.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Row that opens and closes its details | new | `src/ui/composites/disclosure_group.rs` | Searched `src/ui/composites` and `src/ui/primitives`. `DisclosureGroup` is a section header with a click only. ADR 0094 owns its replacement |
| Focus ring state and focus probe | reuse | `src/ui/focus_ring.rs` | It shows the ring after a key press and gives the bounds of the focused control |
| Scroll column that shows the focused control | reuse | `src/ui/composites/music_column_scroll.rs` | The sheet body uses the column of the Music pages |
| Content inset of a scroll column | reuse | `src/ui/composites/page_scroll_content.rs` | It keeps the scrollbar away from the ring |
| Inspect Sources sheet | extend | `src/ui/composites/inspect_sources_sheet.rs` | The body scrolls its content itself |
| Payment cell of the compare grid | extend | `src/ui/shells/library/track_detail_metadata_values.rs` | The cell uses the new row |
| Recipient rows and share bar | extend | `src/ui/shells/library/track_detail_value_routes.rs` | The rows use the new row, and the bar has a role and a name |
| Names for the screen reader | extend | `src/view_models/value_routes.rs`, `src/view_models/track_metadata_grid.rs` | The view models own the text |

## Rules

1. Tab goes to the payment cell, then to each recipient row. Shift+Tab goes back.
2. Return and Space open and close the cell and the row. A mouse click continues to operate.
3. A focused cell or row shows the 2 px focus ring after a key press. A mouse click shows no ring.
4. The sheet scrolls to the control that takes the focus from a key.
5. The cell and each row have the role of a button, a name and an expanded state for a screen reader. The share bar has the role of an image, and its name gives each share. On Linux, the accessibility adapter of GPUI (`accesskit_atspi_common` 0.19.1) does not pass on the expanded state. A Linux screen reader thus gets the role and the name only.
6. The segments of the share bar get no keyboard focus. The rows give the same values. The operator accepted this difference from R-ROUTES-1 item 7.

The operator also accepted two more differences:

- The headings have no letter spacing and use 11 px (R-ROUTES-3 item 3).
- The open panel shows in a row under the compare row (R-ROUTES-8 item 1).

## Acceptance Criteria

Mechanical:

- M1: Tab, Return and Space open the payment cell and a recipient row (`value_routes_cell_and_rows_open_with_the_keyboard`).
- M2: the name of the payment cell gives the field, the source and the value (`expandable_cell_name_gives_field_source_and_value`).
- M3: each recipient row of the view model has a name.
- M4: the source of the share bar has a role and a name (`the_share_bar_has_a_role_and_a_name`). The GPUI test platform cannot start the accessibility tree, so a test cannot read the tree.
- M5: the sheet scrolls to a control below its visible part when the control takes the focus from a key. A click in the sheet hides the ring (`sheet_scrolls_to_a_control_that_takes_the_focus_from_a_key`).
- M6: the fit check passes at its two widths.
- M7: the architecture guards pass.

Visual:

- V1: the ring is complete and easy to see on the cell and on each row, in Light and in Dark.
- V2: a screen reader says the name of the cell, of a row and of the share bar.
- V3: after a mouse click on "Compare ID3", Tab moves the focus in the sheet, and Escape closes the sheet.

## Agent Walk - 2026-12-23

The main session walked the sheet on Xvfb with a scratch Library that has 13 recipients. The cases were Dark and Light at a window width of 1120 px, and Light at 480 px. Tab, Shift+Tab, Return and Space were correct. The sheet scrolled to each focused row, and the ring was complete.

The accessibility tree of the running app gave the role and the name of the cell, of each row and of the share bar.

The walk found three defects, and this task corrects them:

- The sheet did not scroll to the focused control.
- The scrollbar covered a part of the ring.
- A mouse click on a row showed the ring.

The walk also found a defect that is also in the version before this task. After a mouse click on "Compare ID3", Tab and Escape had no effect in the sheet. The press gives the focus to the button. A fast click disables the button before the next frame, so GPUI has no control that gets the focus back. The sheet body now takes the focus. The test `sheet_keeps_the_focus_after_a_mouse_click_disables_compare` failed before the correction. A second walk of the same click was correct: Tab showed the ring on "Hide Compare", and Escape closed the sheet.

These results close no operator gate.

## Operator Visual Check

The check needs a downloaded track whose file has payment routes, and a screen reader such as Orca for V2.

1. In a terminal, run `cd ~/build/HitIt && cargo run --bin hitit`.
2. Open the page of the track. Press "…" (More actions for this track), and select "Inspect Sources".
3. Press Tab until "Compare ID3" has the ring, then press Return.
4. V1: Press Tab until the cell of the row "Payments" has the ring. The sheet must scroll to it. A ring with a missing edge is wrong.
5. Press Return, then Tab. The panel opens, and the first recipient has the ring. Press Space. The details of the recipient show.
6. Click a different recipient with the mouse. It opens, and no ring shows.
7. Change the theme in Settings, and do steps 2 to 5 again.
8. V2: Start the screen reader, and do steps 2 to 5 again. It must say the name of the cell and the name and share of each recipient. Then use its review keys to go to the share bar. It must say each share.
9. V3: Close the sheet, and do step 2 again. Click "Compare ID3" or "Hide Compare" with a fast mouse click, then press Tab. A control in the sheet must have the ring. Press Escape. The sheet must close.
10. Cleanup: close the sheet with Close, stop the screen reader, and set the theme back to its value before the check. Do not press "Apply tags".
