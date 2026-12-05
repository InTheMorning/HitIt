# ADR 0097 Task 010: The Show Page Instance Name And Transport Buttons Fit

Status: Implemented - 2026-12-05. The mechanical criteria pass. The visual criteria are open in section 56 of the pending human checks. [Task 004](archive/adr-0097-task-004-settings-show-and-recovery-fit.md) recorded these faults as known faults. Operator choice, 2026-12-05: open point 1 is A.

## Goal

At 390 px and at 940 px, the Show page has no fault of musicindex ADR 0065 R-FIT-3. The test `adr_0097_settings_show_and_recovery_fit_at_the_two_widths` then has no known fault of this task.

## Authority

- [ADR 0097](../adr/0097-the-fit-check-at-two-widths.md) and musicindex ADR 0065 R-FIT-3: an overflow and an edge cut are faults.
- [ADR 0097 phase plan](../plans/adr-0097-fit-check-phase-plan.md), Non-Goals: a fault that a phase finds gets its own task.

## Faults Found By Task 004

The test of task 004 found these faults on 2026-12-05. The fixture instance name is `Supercalifragilisticexpialidociousness40`, one word with no space. The [run report](../reviews/adr-0097-task-004-fit-check.md) gives the full messages.

| Width | Text or control | Fault | Owner |
|---|---|---|---|
| 390 px and 940 px | The trigger label "Show instance: <name>" | The label is 347 px wide and overflows its area of 319 px | `src/ui/composites/show_detail_panel.rs:649` |
| 390 px | `queue-transport-previous` and `queue-transport-stop` | Each overflows an area of 70 px | The transport row. `src/view_models/queue_now_playing.rs:412` names the controls |
| 390 px | `queue-transport-next` and `queue-transport-playpause` | An edge of the 70 px area cuts each control | The transport row |

The implementer finds the area of 70 px first. The probe gives x = 0 to 70 at 390 px.

## Open Points

1. The instance name in the trigger label. The operator selects one of these:
   - A: the label truncates and ends with an ellipsis. The menu of the trigger shows each full name.
   - B: the label wraps at spaces, and a word that is wider than the line breaks, as with `Label::break_anywhere`. This is the choice of task 009 for item page headings.
   - Recommendation: A. A trigger is a control on one line, and its menu shows the full name. Task 009 chose B for a heading, which is not a control.
   - Operator choice, 2026-12-05: A.
2. The transport buttons: the row wraps, or the area gets the width of its four buttons. The implementer reports which area is 70 px wide before it changes the layout. No operator answer is necessary for a wrap.

## Required Changes

1. Correct each fault in the table at its shared owner. Change a composite or a primitive only when more than one page uses it.
2. Remove each corrected fault from the known faults of `src/app/fit_check/settings_and_recovery.rs`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label truncation | reuse | src/ui/primitives/label.rs | `.truncated()` gives one line with an ellipsis. `.break_anywhere()` marks a permitted break. |
| Show detail panel | extend | src/ui/composites/show_detail_panel.rs | It owns the trigger label of the instance. |
| Settings and recovery fit test | reuse | src/app/fit_check/settings_and_recovery.rs | Its known faults list the faults of this task. |

## Do Not Change

- No change to a token.
- No change at 1440 px.

## Acceptance Criteria

Mechanical:

- The known faults of `settings_and_recovery.rs` hold no entry that cites this task.
- `adr_0097_settings_show_and_recovery_fit_at_the_two_widths` passes.
- The commit checks of AGENTS.md pass.

Visual:

- V1: at 390 px in Dark and Light, open the Show page with a long instance name. The trigger shows the name as open point 1 selects. The four transport buttons are fully visible.
- V2: at 940 px and at 1440 px, the Show page looks as before, except the instance name.
- Incorrect: a transport button is cut or hidden, or the trigger is wider than its panel.

## Test Commands

- `cargo test --lib app::fit_check`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each fix. A delegate does not commit. It leaves its change in the working tree and reports it. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

## Implementation Notes - 2026-12-05

- `Button::truncate_label` and `ContextMenu::truncate_trigger_label` let a label truncate in its control. The instance trigger of `show_detail_panel` uses them, in a box with `min_w_0()` and `max_w_full()`.
- The transport row of `src/ui/shells/queue_now_playing.rs` wraps.
- The settings and recovery fit test has no known fault.
