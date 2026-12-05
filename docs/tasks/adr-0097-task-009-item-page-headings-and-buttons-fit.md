# ADR 0097 Task 009: The Item Page Headings And Buttons Fit At 390 px

Status: Implemented - operator visual check open. Operator choice, 2026-12-04: commit the test of [task 003](archive/adr-0097-task-003-item-pages-fit.md) with its faults as known faults. This task fixes the faults. Operator choice, 2026-12-05: open point 1 is A.

## Goal

At a window width of 390 px, no heading of an item page breaks inside a word. No button text is wider than its button. The test `adr_0097_the_item_pages_fit_at_the_two_widths` then has no known fault of this task.

## Authority

- [ADR 0097](../adr/0097-the-fit-check-at-two-widths.md) and musicindex ADR 0065 R-FIT-3: a break inside a word and an overflow are faults.
- [ADR 0097 phase plan](../plans/adr-0097-fit-check-phase-plan.md), Non-Goals: a fault that a phase finds gets its own task.
- [ADR 0063](../adr/0063-show-dashboard-layout.md), Column Text Does Not Truncate: `truncate()` is not permitted on text in a flex column.

## Faults Found By Task 003

The test of task 003 found these faults on 2026-12-04, with the fixture word `LONG_TITLE` of 40 letters and no space. No fault occurred at 940 px. `known_faults()` in `src/app/fit_check/item_pages.rs` lists each fault.

| Page | Text | Fault | Owner file |
|---|---|---|---|
| Feed page, Library and Index context | "LONG_TITLE (LONG_TITLE)" and "LONG_TITLE" | A break inside a word | `src/ui/shells/publisher.rs` |
| Name level page, with Index data and with a failed request | "LONG_TITLE" | A break inside a word | `src/ui/shells/name_level_page.rs` |
| Singles group page | "Singles by LONG_TITLE" | A break inside a word | `render_heading` in `src/ui/shells/library/singles_group.rs` |
| Window group page | "LONG_TITLE · 4 singles" | A break inside a word | The heading of the window group page shell |
| Playlist page | The buttons "Check RSS" and "Load into Show Cue" | The text is wider than the button | `src/ui/shells/playlist.rs` |

The subagent of task 003 did not trace each feed page and name level label to its line. The implementer finds each line first.

## Open Points

1. The headings are in flex columns, so the fix of [task 007](adr-0097-task-007-list-rows-truncate-long-names.md) does not apply directly. A word of 40 letters is wider than the heading at 390 px, so the fix of [task 008](adr-0097-task-008-the-list-page-title-fits-at-390-px.md) alone does not stop the fault. The operator selects one of these:
   - A: the heading text goes into a block row item with `flex_1().min_w_0()`, and the `Label` calls `.truncated()`, as in task 007. The heading shows its first letters and an ellipsis.
   - B: a name in a heading can break at any letter, as with `Label::break_anywhere`. Task 008 gave this choice to a search query title only. This changes the operator choice of task 008, and it needs a new operator choice.
   - Recommendation: A. It keeps the heading on one line, and it uses a pattern that the list rows already use.
   - Operator choice, 2026-12-05: A.
   - Operator choice, 2026-12-05, after the agent walk: B, for each item page heading. Commit `24925f8` used A. The walk showed "Releases that name…" at 940 px, with no artist name. The headings of the detail header, the singles group page and the window group page now wrap at spaces. Only a word that is wider than the line breaks. The group headings use `Label::break_anywhere`. A release row in a list keeps `.truncated()`, as in task 007.
2. The playlist buttons: the row wraps when the buttons do not fit on one line, as the title row of task 008 does. No operator answer is necessary.

## Required Changes

1. Correct each fault in the table at its shared owner. Change a composite or a primitive only when more than one page uses it.
2. Remove each corrected fault from `known_faults()`. The test fails when a listed fault does not occur.
3. Do not remove the two playlist entries that cite task 006. Task 006 owns them.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label truncation | reuse | src/ui/primitives/label.rs | `.truncated()` gives one line with an ellipsis. |
| List page head | reuse | src/ui/composites/list_page_head.rs | The pattern of a row that wraps its controls to a second line (task 008). |
| Item page fit test | reuse | src/app/fit_check/item_pages.rs | `known_faults()` lists the faults of this task. |

## Do Not Change

- No change to a token.
- No change at 940 px or at wider windows.

## Acceptance Criteria

Mechanical:

- `known_faults()` holds no entry that cites this task.
- `adr_0097_the_item_pages_fit_at_the_two_widths` passes.
- The commit checks of AGENTS.md pass.

Visual:

- V1: in Light and Dark at 390 px, open pages that have a long name. Examine the headings of a feed page, a name level page, a singles group page and a window group page. Each heading shows the full name. A heading wraps at spaces. Only a word that is wider than the line breaks.
- V2: at 390 px on a playlist page, the buttons "Check RSS" and "Load into Show Cue" each show their full text.
- V3: at 940 px and at 1440 px, the headings and the buttons look as before.
- Incorrect: a heading ends with an ellipsis, a button text is cut, or a heading is higher at 940 px than before.

## Test Commands

- `cargo test --lib app::fit_check`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each fix. A delegate does not commit. It leaves its change in the working tree and reports it. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).
