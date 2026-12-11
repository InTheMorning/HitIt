# ADR 0063 Task 006: The Show Cards Stay Readable With The Panel Open

## Status

Ready - 2026-12-11. It corrects defects 1 and 2 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

Operator choice, 2026-12-11: the two defects get a fix task.

## Goal

At each supported width, a person can read the cards Source, Live Metadata and Stream while the side panel is open. A status line that does not fit ends with an ellipsis.

## Authority

[ADR 0063](../adr/0063-show-dashboard-layout.md) owns the cards, the panel, the column count and the rule for column text. [ADR 0097](../adr/0097-the-fit-check-at-two-widths.md) Decision 1 gives the narrowest width of 390 px. [Column text truncation](../troubleshooting/column-text-truncation.md) gives the history of the ellipsis defect. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0063 do not give, the implementer stops and reports.

## Recorded Facts

Each fact is from HitIt `55472e8`, read on 2026-12-11 by the main session.

- `ShowShell::render` (`src/ui/shells/show.rs`, near line 500) puts the card area and the panel in one row. The card area has `flex_1()` and `min_w_0()`.
- `ShowDetailPanel::render` (`src/ui/composites/show_detail_panel.rs`, near line 362) gives the open panel the width `Size::ColumnRegular` (320 px) and `flex_shrink_0()`. At 390 px, the cards get less than 70 px.
- `ShowWidthClass::for_window_width` (`src/view_models/show.rs`, near line 2425) selects the column count from the width of the window. It does not subtract the panel (320 px) or the sidebar (`MUSIC_SIDEBAR_WIDTH`, 220 px, from 940 px). At 940 px, two card columns share approximately 400 px.
- `render_summary_line` (`src/ui/composites/show_card.rs`, near line 174) uses `whitespace_nowrap()` and `overflow_hidden()`. The line is clipped with no mark.
- ADR 0063 permits `truncate()` only where the element has a definite width, for example a row item with `flex_1()`. The guard `adr_0063_column_text_does_not_truncate` covers `show_card.rs`.
- The fit check `adr_0097_settings_show_and_recovery_fit_at_the_two_widths` did not report defect 1. The cause is not known.

## Change

1. View model: `ShowPageVm` gives the width of the card area: the width of the window, less the sidebar when it shows, less the panel when it is open beside the cards. `ShowWidthClass` uses this width. The limits 712 and 1056 stay.
2. View model: add a typed panel placement with two values, beside the cards and below the cards. The panel goes below the cards when the card area beside the panel would be narrower than 356 px. This is one half of the limit 712, which is the width of one card in the class Medium.
3. Shell: `ShowShell` reads the placement. With the panel below, the cards and the panel share the height, and each one scrolls in its own area (ADR 0063 §Card Viewport Reachability). The panel then has the full width. The shell adds no width limit of its own.
4. Card: put the text of each summary line in a row with a definite width, then use the ellipsis there. `render_header` of the same file has this row form. Do not call `truncate()` on an element of the flex column.
5. The accessibility label of a card holds the full text of its two lines. Examine this and add a line that is missing.
6. Find why the fit check did not report defect 1. If the check can find it, extend the check. If it cannot, give the reason in the report.
7. Documents in the same change: the status and the report of this file, a section in [pending human checks](../pending-human-checks.md) with the visual criteria, and one sentence for the placement in ADR 0063 §Detail Opens In The Side Panel. The main session writes the ADR text.

## Open Points

1. The panel goes below the cards at a narrow width. The main session selected this, because ADR 0063 rejects a sheet that covers the cards. The operator has not confirmed it.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Width class | extend | src/view_models/show.rs | It gets the card area width and the panel placement. |
| Show shell | extend | src/ui/shells/show.rs | It reads the placement. |
| Show detail panel | extend | src/ui/composites/show_detail_panel.rs | It gets the full width when it is below the cards. |
| Show card | extend | src/ui/composites/show_card.rs | Its summary lines get the ellipsis. |
| Sidebar width | reuse | src/ui/layouts.rs | `MUSIC_SIDEBAR_WIDTH` and `SHELL_TAB_BAR_BREAKPOINT` give the sidebar part. |
| Fit check | extend | src/app/fit_check/settings_and_recovery.rs | It must find a card that is too narrow. |

## Mechanical Criteria

1. A view model test: at 390 px with the panel open, the placement is below the cards and the column count is 1.
2. A view model test: at 940 px with the panel open, the placement is beside the cards and the column count is 1.
3. A view model test: at 1440 px, the column count with the panel open comes from the card area of 900 px, and the column count with the panel closed is 3.
4. A layout test: at 390 px with the panel open, each card has a minimum width of 320 px or the full width of the content area.
5. The guards `adr_0063_column_text_does_not_truncate` and `adr_0039_show_card_height_is_independent_of_summary_length` pass. If the first guard must change for step 4, its new form still refuses `truncate()` on an element of the flex column.
6. The commit checks of `AGENTS.md` pass.

## Visual Criteria

In Dark and Light:

- V1: at 390 px with the panel open, the three cards are readable, and the panel is below them. Scroll each area.
- V2: at 940, 1120 and 1440 px, a status line that does not fit ends with an ellipsis. No line shows only "...".
- V3: select a card, then close the panel. The cards keep their order, and the transport stays visible.
