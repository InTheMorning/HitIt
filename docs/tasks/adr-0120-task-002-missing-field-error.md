# ADR 0120 Task 002: The Missing Field Shows Red And The Submit Stays Off

## Status

Implemented - 2026-12-03. The operator check of section 53 is open.

## Goal

The submit button of each form of ADR 0120 Decision 2 is off while a required field is empty. A required field that the operator leaves empty shows a red edge and an error line below it.

## Authority

[ADR 0120](../adr/0120-a-required-field-has-a-red-mark.md) Decisions 6 and 7. They apply musicindex ADR 0111 R-REQUIRED-6. [ADR 0118](../adr/0118-settings-has-a-tab-row-and-one-save-bar.md) Decision 11 lists the causes for Save to be off. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0120 do not give, the implementer stops and reports. Do not change `src/assets/tokens.json`.

## Recorded Facts

Each fact is from HitIt `3f36d9c` with task 001 in the working tree, read on 2026-12-03 by the main session.

- Task 001 adds `FormFieldLabel` (`src/view_models/form_field.rs`) and the primitives `field_label`, `caption_field_label` and `required_legend` (`src/ui/primitives/field_label.rs`). `ConfirmationDialogField` has `required`. `SettingsContent::draft_shows_marks` and `SettingsGroup::has_required_field` (`src/view_models/settings.rs`) give the Settings marks.
- `InputState` of gpui-component 0.6.1 sends `InputEvent::Change`, `InputEvent::PressEnter`, `InputEvent::Focus` and `InputEvent::Blur`. `src/app.rs`, near line 782, has a subscription example.
- "Add reserved event" (`src/app/show.rs`, near line 4630) sets `confirm_enabled: !finished`. "Make show instance" (`src/app/show_instance.rs`, near line 173) sets `confirm_enabled: !finished && state.selected.is_some()`.
- Database tools: the availability of each task (`src/view_models/startup/database.rs`, near lines 251 to 274) needs absolute paths. An empty path is not absolute.
- The Settings Save availability is in `src/view_models/settings.rs`, near line 530. It does not read the endpoint.
- The HitIt focus ring is 2 px with no gap (`src/ui/layouts.rs`, near line 29). ADR 0118 Decision 12 puts the focus ring on top of the teal edge of a changed field. Read how that code puts the ring on top, if it exists, and use the same method.

## Change

1. View model. Extend `src/view_models/form_field.rs`:
   - `FormFieldLabel` gets the words of its error line, from the table of ADR 0120 Decision 6 item 6.
   - Add `RequiredFieldState { touched: bool }` with `on_blur(value)`, `on_change(previous, value)`, `is_missing(value) -> bool` and `reset()`. A value of spaces only is empty. Follow ADR 0120 Decision 6 item 2 and item 4.
   - Add `fn form_can_submit(fields, values) -> bool`: false while a required field is empty.
   - Extend `accessibility_label` with the missing state: "Event ID, required. Add the event ID." (Decision 6 item 7).
2. Primitive. Add the red edge and the error line to `src/ui/primitives/field_label.rs`, or to a primitive beside it:
   - The edge is 2 px in `SemanticColor::Danger`, inside the shape of the input. Use a size token for 2 px. If no token has 2 px, use the token of the focus ring width.
   - The error line is below the input, in `SemanticColor::DangerLabel`, at the caption size. It has no element id.
   - The focus ring stays on top of the edge.
3. Dialogs. "Add reserved event" and "Make show instance":
   - Keep a `RequiredFieldState` for each required field in the dialog state. Subscribe to `InputEvent::Blur` and `InputEvent::Change` of each required input. Reset each state when the dialog opens.
   - `confirm_enabled` is also false while `form_can_submit` is false.
   - `ConfirmationDialogField` gets the missing state and the error line. `confirmation_form` renders them.
   - Enter in a field does not submit while `form_can_submit` is false.
4. Database tools. Keep a `RequiredFieldState` for each path field. Render the edge and the error line of a missing field. Reset the states when the task changes. Do not change the availability rule, which already obeys the rule.
5. Settings. Keep a `RequiredFieldState` for the endpoint. Save is off while the endpoint is empty. The Settings view model gives "Add the Music Index endpoint." as the cause. Render the edge and the error line on the endpoint row. When the row also has the teal edge, the red edge replaces it (ADR 0120 Decision 6 item 8).
6. Change the status line of this task file to "Implemented" with the date, and add a short report. Do not change other documents.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Form field view model | extend | src/view_models/form_field.rs | Task 001 adds it. It gets the error line, the touched state and the submit rule. |
| Field label primitive | extend | src/ui/primitives/field_label.rs | Task 001 adds it. It gets the red edge and the error line. |
| Confirmation dialog form | extend | src/ui/composites/confirmation_dialog.rs | `ConfirmationDialogField` gets the missing state. |
| Add reserved event dialog | extend | src/app/show.rs | It keeps the states and turns off the confirm button. |
| Make show instance dialog | extend | src/app/show_instance.rs | It keeps the states and turns off the confirm button. |
| Database tools form | extend | src/ui/composites/maintenance_forms.rs | It renders the red of a missing path. |
| Settings view model | extend | src/view_models/settings.rs | Save reads the endpoint. |
| Show view model | extend | src/view_models/show.rs | It gives the field labels of the two dialogs. |
| Database view model | extend | src/view_models/startup/database.rs | It gives the error words and keeps the touched flags. |
| Database tools entity | extend | src/presentation/database_tools.rs | It sends Blur and Change to the view model. |
| Settings screen | extend | src/app/settings.rs | It renders the red of the endpoint. |
| Token module | extend | src/ui/tokens.rs | It gives the radius of a text input. |

## Mechanical Criteria

1. A view model test: a new `RequiredFieldState` is not missing with an empty value.
2. A view model test: after `on_blur` with an empty value, `is_missing` is true. After `on_change` to "a", it is false. After `on_change` back to "", it is true.
3. A view model test: `on_change` from "" to "a" with no blur gives no missing state.
4. A view model test: `on_blur` with "   " gives a missing state.
5. A view model test: `form_can_submit` is false with an empty required field and true with an empty optional field.
6. A view model test: `accessibility_label` of a missing field gives "Event ID, required. Add the event ID."
7. A test: the confirm button of "Add reserved event" is off while Event ID or Token file path is empty.
8. A test: the Settings Save is off while the endpoint is empty, and the cause is "Add the Music Index endpoint."
9. The commit checks of AGENTS.md pass: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Visual Criteria

These go in section 53 of [pending human checks](../pending-human-checks.md). The main session writes that section.

- V6: A new "Add reserved event" shows no red, and Add is off.
- V7: Tab out of an empty Event ID. Its edge becomes red, and "Add the event ID." shows below it.
- V8: Type one character. The red goes away at once. Remove it. The red shows again.
- V9: The focus ring shows on top of the red edge.
- V10: Settings, group Library: clear the endpoint and Tab out. The row shows red, and Save is off.

## Report

Main session report, 2026-12-03:

- A ChatGPT run made the first change. It did not do steps 4 and 5, and it found the error words from the label text. The main session did these changes:
  - Each owner gives the error words through `FormFieldLabel::required`.
  - The red edge is a shape that covers the input, so it is inside the input shape. The focus ring of gpui-component is outside the input.
  - Database tools and Settings keep the touched flags in their view models. Settings Save is off while the endpoint is empty, and `SettingsVm::save_off_cause` gives the cause.
  - The dialogs redraw after Blur.
- Enter in a dialog field does not submit. That was already true before this task (`confirmation_dialog.rs`, `on_ok`).
- The tests of mechanical criteria 1 to 8 exist. Criterion 7 is a view model test of `reserved_event_fields` with `form_can_submit`, the same call that the dialog uses.
- `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo test --test architecture_tests`: Green. The guard `adr_0066_shared_guarded_config_repair` now looks for the endpoint argument of `edit_actions`.
- The agent walked V6 to V10 on Xvfb. The results are in section 53 of the pending human checks. The operator check is open.
