# ADR 0120 Task 003: No Legend, And A Press On The Off Button Shows Each Missing Field

## Status

Implemented - 2026-12-05. Mechanical verification is Green. The agent visual check is complete. The operator visual gate is open.

## Goal

No form shows the legend "* Required". Look at the forms of ADR 0120 Decision 2. While a required field is empty, the submit button looks off, but it keeps the focus and the press. A press does no action. It shows the red of each empty required field and moves the focus to the first missing field. The list of reserved events of "Make show instance" is a required selection.

## Authority

[ADR 0120](../adr/0120-a-required-field-has-a-red-mark.md) Decision 2 item 2, Decision 3 item 2, Decision 6 items 1, 6 and 10, and Decision 8. They apply musicindex ADR 0120 R-REQUIRED-7 and R-REQUIRED-8. Read all of ADR 0120 before you change code. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0120 do not give, the implementer stops and reports. Do not change `src/assets/tokens.json`. Do not change a file in a different repository.

## Recorded Facts

Each fact is from HitIt `1b6221f`, read on 2026-12-05 by the main session.

- The legend: `FormFieldLabel::LEGEND_WORDS` and `FormFieldLabel::legend` in `src/view_models/form_field.rs`, with the test `legend_gives_the_asterisk_range`. `required_legend` in `src/ui/primitives/field_label.rs` near line 84. Its callers are `src/ui/composites/confirmation_dialog.rs` near line 440, `src/ui/composites/maintenance_forms.rs` near line 341 and `src/app/settings.rs` near line 328. `SettingsGroup::has_required_field` in `src/view_models/settings.rs` near line 56 exists only for the legend.
- `Button::disabled` (`src/ui/primitives/button.rs`, render near line 838) sets the opacity to 0.4, removes the hover fill, the click, the Tab stop and the keyboard activation. `focus_target_when_disabled` moves the focus away from a disabled button.
- `ConfirmationDialogDisplay::confirm_enabled` (`src/ui/composites/confirmation_dialog.rs` near line 47) drives `.disabled(!display.confirm_enabled)` of the confirm button near line 340. The owner gives `on_confirm` through `ConfirmationDialogHandlers`.
- "Add reserved event": `src/app/show.rs` near line 4620. `can_submit` comes from `form_can_submit`. The dialog state holds `event_id_required` and `token_path_required`.
- "Make show instance": `src/app/show_instance.rs`, `make_display` near line 120. `confirm_enabled` is `!finished && state.selected.is_some() && form_can_submit(...)`. The list items have a `ConfirmationDialogCheck` with the id prefix `ROW_ID_PREFIX`.
- Database tools: `src/view_models/startup/database.rs` near lines 200 to 275 holds `required: [RequiredFieldState; 3]` and the task availability. The run button is in `src/ui/composites/maintenance_forms.rs` near line 305 (`.disabled(!enabled)`).
- Settings: `SettingsVm::save_off_cause` and `endpoint_required` in `src/view_models/settings.rs` near lines 594 to 613. Find the Save button render from there.
- gpui-component `InputState` has a focus method. `src/app.rs` near line 782 has an example of a subscription to an input.

## Required Changes

1. **Remove the legend.** Delete `LEGEND_WORDS`, `legend`, `required_legend`, each call of `required_legend`, `SettingsGroup::has_required_field` if no other caller remains, and the test `legend_gives_the_asterisk_range`. Correct each comment that cites ADR 0120 Decision 2 item 4 or the legend.
2. **The off look of the button.** Extend `Button` in `src/ui/primitives/button.rs` with one builder, for example `looks_off(bool)`. The off look has the opacity of `disabled` and no hover fill. The button keeps its Tab stop, its focus ring, its click, its keyboard activation and its handlers (ADR 0120 Decision 8 item 1).

   When `disabled` or `busy` is also true, `disabled` wins. Do not copy the button. Add a unit test in the existing test module of the button.
3. **The accessibility label.** While the off look is on, the accessibility label of the button ends with ", unavailable" (Decision 8 item 2). Put the words in a view model or in a const of the button. One test checks the label with and without the off look.
4. **The view model of the press.** Extend `RequiredFieldState` in `src/view_models/form_field.rs` with `touch(&mut self)`, which sets the flag. Add a function that gives the index of the first missing field for a list of fields and values, for example `first_missing(fields, values) -> Option<usize>`. Test each new function.
5. **The confirmation dialog.** Replace or extend `confirm_enabled` so that the dialog has three states for the confirm button: on, looks off (a required field is empty) and disabled (another cause). Use a typed enum, not two booleans. The looks off state renders the button with the off look and keeps `on_confirm`. Update each `ConfirmationDialogDisplay` builder, including the tests near lines 737 and 793.
6. **"Add reserved event".** While a required field is empty and the dialog is not finished, the confirm button looks off. A press calls the confirm handler of the owner. The handler checks `form_can_submit`. When it is false, it does no action, touches `event_id_required` and `token_path_required`, and focuses the first missing input in the sequence of the form (Decision 8 item 3).
7. **"Make show instance".** The same as step 6 for "Instance name" and "Target name". The selection of a reserved event is a required selection:
   - Add a touched flag for the selection to `MakeDialogState`. A press with no selected event touches it. A selection does not reset it. The flag resets when the dialog opens.
   - While the selection is touched and no event is selected, the list of reserved events has the 2 px red edge of Decision 6 item 3 around its box, inside its shape, and the error line "Select a reserved event." below the box (Decision 6 items 6 and 10). Reuse the red edge and `missing_field` of `src/ui/primitives/field_label.rs`. Do not copy them. Give the words from a view model function next to `show_instance_fields` in `src/view_models/show.rs`.
   - The focus goes to the first missing field. When only the selection is missing, the focus goes to the check box of the first reserved event. If the check box cannot take the focus, stop and report.
   - With an empty registry, the press does no action and shows no error line for the selection (Decision 6 item 10).
   - The button looks off while a required field is empty or no event is selected. It is disabled while the helper runs or after "Made".
8. **Database tools.** The run button looks off while the task is not available because a required path is empty or not absolute. A press does no action, touches each required field of the task, and focuses the first missing field. If no field is missing, it focuses the first field with a path that is not absolute, with no red (Decision 8 item 6). A different cause of unavailability keeps `disabled`.
9. **Settings Save.** While `save_off_cause` gives the endpoint cause, Save looks off. A press does no action, touches `endpoint_required` and focuses the endpoint input. Each other cause of ADR 0118 Decision 11 keeps `disabled`.
10. **Keyboard.** Enter in a required input of a dialog follows the same path as a press, if the dialog already submits on Enter. Do not add Enter where it does not exist.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Button | extend | src/ui/primitives/button.rs | It gets the off look that keeps the press. |
| Required field state | extend | src/view_models/form_field.rs | It gets `touch` and the first missing field. |
| Missing field edge and error line | reuse | src/ui/primitives/field_label.rs | The required selection uses the same red edge and error line. |
| Confirmation dialog | extend | src/ui/composites/confirmation_dialog.rs | Its confirm button gets the typed state with the off look. |
| Database tools form | extend | src/ui/composites/maintenance_forms.rs | Its run button gets the off look and the press. |
| Settings view model | extend | src/view_models/settings.rs | Save gets the off look and the press for the endpoint cause. |
| Show instance fields | extend | src/view_models/show.rs | It gives the error line of the reserved event selection. |

## Do Not Change

- No change to a token or to `src/assets/tokens.json`.
- No change to the asterisk, the error line words of the other fields, or the time when the red shows after a blur or a change.
- No change to the one-field forms.
- No change in another repository.

## Acceptance Criteria

Mechanical:

- M1: no source file contains `required_legend`, `LEGEND_WORDS` or the text "* Required".
- M2: a button test shows that the off look keeps the click handler and the Tab stop, and that `disabled` removes them. The accessibility label ends with ", unavailable" only with the off look.
- M3: `RequiredFieldState::touch` makes an empty field missing. `first_missing` gives the first empty required field and `None` when each required field has a value.
- M4: the "Make show instance" view model gives "Select a reserved event." for a touched selection with no event, and no error line with an empty registry or with a selected event.
- M5: a test of each dialog display gives the looks off state with an empty required field, the on state with each value, and the disabled state while the form is finished.
- M6: the commit checks of AGENTS.md pass.

Visual (the main session and the operator judge these):

- V1: no form shows "* Required". The red asterisks stay.
- V2: a new "Add reserved event" shows no red. Add looks off. Tab reaches Add. A press shows red on "Event ID" and "Token file path", with their error lines, and the focus is in "Event ID".
- V3: "Make show instance" with names and no event: a press shows the red edge around the list and "Select a reserved event.", and the focus is on the first check box.
- V4: Database tools, task Backup, and Settings, group Library, with an empty endpoint: a press on the off button shows the red of each missing field and moves the focus.

## Test Commands

- `cargo test --lib form_field`
- `cargo test --lib button`
- `cargo test --lib confirmation_dialog`
- `cargo test --lib show_instance`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each change. Give each test that you deleted and why. A delegate does not commit. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

## Implementation record

The [review](../reviews/adr-0120-task-003-no-legend-and-off-button.md) lists the changes, verification, and operator steps.
The operator visual checks V1 to V4 are open in section 58 of the pending human checks.
