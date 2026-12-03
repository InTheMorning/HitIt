# ADR 0120 Task 001: The Required Field Mark

## Status

Implemented - 2026-12-03. The operator check of section 53 is open.

## Goal

Each form of ADR 0120 Decision 2 shows a red asterisk after the label of each required field. It shows the legend "* Required" above its first field. The input of each field has an accessibility label with no asterisk.

## Authority

[ADR 0120](../adr/0120-a-required-field-has-a-red-mark.md) Decisions 1 to 5. It applies musicindex ADR 0111 R-REQUIRED-1 to R-REQUIRED-4. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0120 do not give, the implementer stops and reports. Do not change `src/assets/tokens.json`.

## Recorded Facts

Each fact is from HitIt `3f36d9c`, read on 2026-12-03 by the main session.

- `ConfirmationDialogField` (`src/ui/composites/confirmation_dialog.rs`, near line 73) has `label` and `input`. `confirmation_form` (near line 401) renders each label with `Label::new(field.label).variant(LabelVariant::Caption)` and the input with `settings_text_input`.
- `src/app/show.rs`, near line 4639: the fields of "Add reserved event" are "Show name", "Event ID", "Token file path" and "Label (optional)".
- `src/app/show_instance.rs`, near line 180: the fields of "Make show instance" are "Instance name" and "Target name".
- `database_tools` (`src/ui/composites/maintenance_forms.rs`, near line 289) renders the label of each `DatabaseField` as a caption div and the input with `Input::new`. `DatabaseTask::fields` (`src/view_models/startup/database.rs`, near line 129) gives one field for Check and two fields for each other task.
- `settings_row` (`src/ui/composites/settings_row.rs`) renders the name of a setting. `SettingsContent::Endpoint` uses `settings_text_input(&app.endpoint_input, cx)` (`src/app/settings.rs`, near line 399). `SettingsContent::label` (`src/view_models/settings.rs`, near line 197) gives "Music Index endpoint".
- `settings_text_input` (`src/ui/composites/settings.rs`, near line 318) sets no `aria_label`. The `Input` of gpui-component 0.6.1 then uses its placeholder as the accessibility label.
- `REQUIRED_PAIRS` (`src/ui/contrast.rs`, near line 105) is the contrast matrix. `check_matrix` and `check_profile_matrix` test each pair in each appearance and each theme profile.
- The Settings page uses `SystemBackground`. Database tools uses `SystemBackground` and `GroupBackground`. The dialog uses the `Dialog` of gpui-component, and `src/ui/theme_bridge.rs` gives its background.

## Change

1. View model. Add `src/view_models/form_field.rs`, with no renderer type:
   - `FormFieldLabel { text, required }`.
   - `fn shows_marks(fields: &[FormFieldLabel]) -> bool`: true when the form has two or more fields and one or more required fields.
   - The constant asterisk "*" and the legend words "Required".
   - `fn marked_label(&self, marks: bool) -> (String, Option<Range<usize>>)`: the text "Event ID *" and the byte range of the asterisk when `marks` and `required` are true. Else the text and `None`.
   - `fn legend() -> (String, Range<usize>)`: "* Required" and the range of the asterisk.
   - `fn accessibility_label(&self, marks: bool) -> String`: "Event ID, required" for a required field of a form with a mark. Else "Event ID".
2. Primitive. Add `src/ui/primitives/field_label.rs`: it renders a text with an optional mark range as a `StyledText` with a highlight of `SemanticColor::Danger` on the range. Give it no element id, so the text has no accessibility role (ADR 0120 Decision 3). The caller keeps its own size, weight and color.
3. Dialog. Extend `ConfirmationDialogField` with `required: bool`. `confirmation_form` makes the `FormFieldLabel` list, calls `shows_marks`, renders the legend above the first field when it is true, and renders each label through the primitive. Set the accessibility label of each input.
   - "Add reserved event": Event ID and Token file path are required. Show name and Label (optional) are optional.
   - "Make show instance": Instance name and Target name are required.
   - Each other caller of `ConfirmationDialogField` sets `required: false`.
4. Input label. Extend `settings_text_input` with an argument for the accessibility label, `Option<SharedString>`. Each caller passes it. Do not make a second copy of the function.
5. Database tools. `DatabaseTask` gives a `FormFieldLabel` for each field. Each field is required. `database_tools` renders the legend and the marks through the primitive when `shows_marks` is true. Check has one field, so it shows no mark. Set the accessibility label of each input.
6. Settings. `SettingsContent::Endpoint` is a required field. The group Library shows the legend above its first row. The name of the endpoint row shows the mark. The endpoint input gets the accessibility label "Music Index endpoint, required". Extend `SettingsRowDisplay` for the mark. Do not add a second row type.
7. Contrast. Add `REQUIRED_PAIRS` entries at `ContrastLevel::NormalText` for `SemanticColor::Danger` on `SystemBackground`, on `GroupBackground` and on the token of the dialog background. The note of each entry names ADR 0120.
8. Change the status line of this task file to "Implemented" with the date, and add a short report. Do not change other documents.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Form field label view model | new | src/view_models/form_field.rs | Searched src/view_models, src/views.rs, src/ui/composites/confirmation_dialog.rs, src/ui/composites/settings_row.rs and ~/build/musicindex-lib: no type holds a field label with a required flag. |
| Field label primitive | new | src/ui/primitives/field_label.rs | Searched src/ui/primitives and src/ui/composites: no primitive colors one part of a label. |
| Confirmation dialog form | extend | src/ui/composites/confirmation_dialog.rs | `ConfirmationDialogField` gets `required`, and `confirmation_form` renders the marks. |
| Settings text input | extend | src/ui/composites/settings.rs | `settings_text_input` gets the accessibility label. |
| Settings row | extend | src/ui/composites/settings_row.rs | `SettingsRowDisplay` gets the mark. |
| Database tools form | extend | src/ui/composites/maintenance_forms.rs | `database_tools` renders the marks. |
| Database view model | extend | src/view_models/startup/database.rs | `DatabaseTask` gives the field labels. |
| Contrast matrix | extend | src/ui/contrast.rs | It gets the pairs of the asterisk. |

## Mechanical Criteria

1. A view model test: `shows_marks` is false for one required field, false for two optional fields, and true for one required and one optional field.
2. A view model test: `marked_label` of a required field in a form with a mark gives "Event ID *" and the range of "*". An optional field gives no range.
3. A view model test: `legend` gives "* Required" and the range of "*".
4. A view model test: `accessibility_label` gives "Event ID, required" for a required field of a form with a mark, and "Event ID" for a form with one field.
5. A view model test: the field labels of `DatabaseTask::Check` show no mark, and the field labels of each other task show a mark on both fields.
6. The contrast tests pass with the new pairs, in each appearance and each theme profile.
7. The commit checks of AGENTS.md pass: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Visual Criteria

These go in section 53 of [pending human checks](../pending-human-checks.md). The main session writes that section.

- V1: "Add reserved event" shows the legend "* Required" above "Show name". "Event ID" and "Token file path" have a red asterisk after a space. "Show name" and "Label (optional)" have no asterisk.
- V2: "Make show instance" shows the legend and an asterisk on both name fields.
- V3: Database tools, task Backup, shows the legend and two marks. Task Check shows no mark.
- V4: Settings, group Library, shows the legend above the first row and the mark on "Music Index endpoint".
- V5: The asterisk is clearly red on each form, in Light, Dark and the high-contrast profiles.

## Report

Main session report, 2026-12-03:

- The four forms of ADR 0120 Decision 2 show the marks, the legend and the accessibility labels. A ChatGPT run made the first change. The main session moved the legend to one primitive, moved the accessibility label words to the view model, and gave each caller an explicit required flag.
- The view model tests of mechanical criteria 1 to 5 and the contrast pairs of criterion 6 exist.
- `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`: Green, run by the main session after task 002.
- The agent walked V1 to V5 on Xvfb. The results are in section 53 of the pending human checks. The operator check is open.
