# ADR 0120: A Required Field Has A Red Mark

## Status

Accepted - 2026-12-03. The orchestrator session sent musicindex ADR 0111 (musicindex commit `a4c082a`) for HitIt on 2026-12-03, with the request to apply it. On the same day it sent R-REQUIRED-6 (musicindex commit `eaadc30`).

- Bar: crosses repositories. musicindex owns the rules, and musicindex.org and Studio obey the same rules.
- Changes: [ADR 0118](0118-settings-has-a-tab-row-and-one-save-bar.md) Decision 11. An empty Music Index endpoint is one more cause for Save to be off.
- Changed by: musicindex ADR 0120 R-REQUIRED-7 and R-REQUIRED-8 (musicindex commits `33899fc` and `3aee0f2`), 2026-12-05. Decisions 1, 2, 3 and 6 change, and Decision 8 is new.
- Changed by: [ADR 0130](0130-the-node-address-gives-the-service-bases.md), 2026-12-21, Decisions 2 and 6. The required field of Settings, group Library, is "Node address", with the error line "Add the node address." The fields "Index override", "Image cache override" and "Lyrics override" are optional.
- Applies: musicindex ADR 0111 R-REQUIRED-1, R-REQUIRED-3, R-REQUIRED-4 and R-REQUIRED-6, and musicindex ADR 0120 R-REQUIRED-7 and R-REQUIRED-8. This is the shared ADR "A required field has a red mark". It is not the HitIt [ADR 0111](0111-show-instances-and-the-producer-switch.md).

## Context

musicindex ADR 0111 gives a mark for each required field of a form. musicindex owns the text of the rules. The orchestrator session gave this summary:

- An asterisk "*" follows the label of each required field, with a space before it, in `SemanticColor::Danger`.
- The legend "* Required" is above the first field of a form with a mark. musicindex ADR 0120 R-REQUIRED-7 removes it.
- The control has the native required state. Assistive technology does not receive the asterisk.
- An optional field has no mark. A form with one field has no mark.
- The asterisk has a contrast of 4.5:1 or more on each form surface (R-REQUIRED-4).
- The submit button stays off while a required field is empty. A missing field gets a 2 px edge in `SemanticColor::Danger` inside its shape and a red error line below it, for example "Add a title.". The control gets the native invalid state and refers to the error line (R-REQUIRED-6).
- The red shows when the focus leaves an empty field, or when the person removes a value. A new form shows no red. The red goes away at once when the field gets a value. The focus ring stays on top of the edge.
- The time when the red shows is open point 1 of musicindex ADR 0111, for the operator. The orchestrator session asked HitIt to build the recommended time.

A ChatGPT survey of HitIt `3f36d9c` found the HitIt forms. The main session read the code of each form that this ADR names. These are the facts:

- No HitIt form marks a required field. No view model type holds a "required" flag for a field.
- The dialog "Add reserved event" (`src/app/show.rs`) has four fields: "Show name", "Event ID", "Token file path" and "Label (optional)". The submit refuses an empty Event ID and a path that is not absolute. It does not read "Show name". It gives no label for an empty "Label (optional)".
- The dialog "Make show instance" (`src/app/show_instance.rs`) has the fields "Instance name" and "Target name", and a list of reserved events with check boxes. The setup helper refuses an empty name.
- Database tools (`src/view_models/startup/database.rs`) has two path fields for the tasks Backup, Preserve files, Restore and Repair upgrade. Each task needs both paths. The task Check has one field.
- Settings, group Library, has the field "Music Index endpoint". Save refuses an empty endpoint (`normalize_musicindex_endpoint`, `src/config.rs`). The group General has no text field.
- These forms have one field: "New playlist", the playlist "Rename", "Create & Add" of Add to Playlist, "Copy to My Playlists", the saved search "Rename" and Configuration repair. The saved search name is optional.
- GPUI 0.3.1 (`gpui-pre`) gives no required state. The `Input` of gpui-component 0.6.1 gives `aria_label` only. Without it, the input uses its placeholder as its accessibility label.
- The `InputState` of gpui-component sends `InputEvent::Focus`, `InputEvent::Blur` and `InputEvent::Change`. GPUI has no invalid state and no reference from a control to its error line.
- The confirm button of "Add reserved event" is on while the dialog is not finished, also with empty fields. Database tools already turns off each task while a path is not absolute. The Settings Save does not read the endpoint.
- A GPUI text with no element id has no accessibility role, so assistive technology does not receive it.

On 2026-12-05 the orchestrator session sent musicindex ADR 0120. R-REQUIRED-7 removes the legend "* Required" of R-REQUIRED-2. The red asterisk stays. R-REQUIRED-8 gives the submit button an off look, but the button keeps the focus and a press. A press does no action. It shows the red of each empty required field and moves the focus to the first missing field. Item 5 of R-REQUIRED-8 makes a required selection that is not a text field a required field. The main session read the HitIt code on 2026-12-05:

- `Button::disabled` of `src/ui/primitives/button.rs` removes the click, the Tab stop and the focus ring, and sets the opacity to 0.4. The button has no state that looks off and keeps the press.
- GPUI 0.3.1 gives no disabled state to assistive technology. The button gives only its accessibility label.

## Decision

### 1. The view model holds the required flag

1. Each field of a form with two or more fields has a label and a required flag in its view model. A field is required when the submit refuses the form while the field is empty.
2. The view model gives the asterisk. A renderer adds no glyph and no word.
3. A form shows the mark only when it has two or more fields and one or more required fields.

### 2. These forms have a mark

| Form | Required fields | Optional fields |
|---|---|---|
| Add reserved event | Event ID, Token file path | Show name, Label (optional) |
| Make show instance | Instance name, Target name | None |
| Database tools: Backup, Preserve files, Restore, Repair upgrade | Both path fields | None |
| Settings, group Library | Music Index endpoint | None |

1. The forms with one field have no mark. This includes Database tools: Check.
2. The list of reserved events of "Make show instance" is a required selection (musicindex ADR 0120 R-REQUIRED-8 item 5). It has no field label, so it has no asterisk. Its message tells the operator to select one event (agent choice). Decision 6 gives its red edge and its error line.
3. "Label (optional)" keeps its words (agent choice).

### 3. The mark

1. The asterisk follows the label, with a space before it, in `SemanticColor::Danger`. The label keeps its own color.
2. A form has no legend "* Required" (musicindex ADR 0120 R-REQUIRED-7).
3. The asterisk has no element id, so assistive technology does not receive it.

### 4. The control tells assistive technology that the field is required

1. The input of each field of a form with a mark has the label words as its accessibility label, with no asterisk.
2. GPUI has no required state. Until it has one, the accessibility label of a required input ends with ", required". Example: "Event ID, required". The view model gives these words.
3. When GPUI gives the required state, the input uses that state, and the label drops ", required".

### 5. The contrast of the asterisk

`SemanticColor::Danger` has a contrast of 4.5:1 or more on each surface of the forms in Decision 2, in each theme profile. The contrast test of `src/ui/contrast.rs` enforces this.

### 6. A missing field shows red, and the submit looks off

1. The submit button of a form in Decision 2 looks off while a required field is empty. A value of spaces only is empty. Decision 8 gives the look and the press. This changes the confirm button of "Add reserved event" and "Make show instance", the Settings Save and the run button of Database tools.
2. The view model holds a "touched" flag for each required field. The flag becomes true when the focus leaves the field while it is empty (`InputEvent::Blur`), or when a change removes the last character of its value (`InputEvent::Change`). A new form and a form that opens again have no touched field.
3. A required field that is touched and empty is missing. A missing field has a 2 px edge in `SemanticColor::Danger` inside its shape. The error line is below the field, in `SemanticColor::DangerLabel`.
4. The red goes away at the first change that gives the field a value. The touched flag stays, so the red shows again when the value is removed.
5. The focus ring stays on top of the red edge.
6. The view model gives the words of each error line:

| Field | Error line |
|---|---|
| Event ID | "Add the event ID." |
| Token file path | "Add the token file path." |
| Instance name | "Add an instance name." |
| Target name | "Add a target name." |
| Existing database path | "Add the database path." |
| Chosen restore backup path | "Add the backup path." |
| New backup file | "Add the backup file path." |
| New preservation directory | "Add the directory path." |
| Music Index endpoint | "Add the Music Index endpoint." |
| Reserved event of "Make show instance" | "Select a reserved event." |

7. GPUI has no invalid state and no reference to the error line. Until it has them, the accessibility label of a missing field ends with the words of its error line. Example: "Event ID, required. Add the event ID." When GPUI gives the invalid state and the reference, the input uses them (agent choice).
8. Settings: when a changed field is also missing, the red edge replaces the teal edge of ADR 0118 Decision 12. The teal pencil stays (agent choice). The Save bar of ADR 0069 task 002 is not built yet.
9. The time of item 2 is the recommended time of open point 1 of musicindex ADR 0111. If the operator selects a different time, a HitIt change applies it.
10. The red edge of a required selection is around the box of the selection, inside its shape. Its error line is below the box. For "Make show instance", the box holds the list of reserved events. With an empty registry, the list has no event, and the message of the dialog tells the operator to add a reserved event first. The dialog then shows no error line for the selection (agent choice).

### 7. The change to ADR 0118

ADR 0118 Decision 11 lists the causes for Save to be off. This ADR adds one cause: the Music Index endpoint is empty. The page bar gives the cause with the error line of Decision 6.

### 8. A press on the off submit button shows each missing field

1. While a required field is empty, the submit button has the off look: the opacity of `Button::disabled` and no hover fill. It keeps its Tab stop, its focus ring, its click and its keyboard activation (musicindex ADR 0120 R-REQUIRED-8 item 1).
2. GPUI has no disabled state for assistive technology. Until it has one, the accessibility label of an off submit button ends with ", unavailable". Example: "Add the reserved event, unavailable" (agent choice). When GPUI gives the state, the button uses it, and the label drops these words.
3. A press on the off button does no action. It touches each required field of the form, so each empty one shows the red of Decision 6. The focus then moves to the first missing field in the sequence of the form. A required selection gets the focus on its first choice (R-REQUIRED-8 items 2 and 5).
4. A form opens with no touched field, as Decision 6 item 2 gives. The red shows only after a press, a blur or a removed value (R-REQUIRED-8 item 3).
5. When each required field has a value, the button has its usual look and its accessibility label has no ", unavailable" (R-REQUIRED-8 item 4).
6. A different cause keeps the button disabled with `Button::disabled`, for example a run of the setup helper, a finished form or a Settings group with no change. Database tools: a path that has a value and is not absolute keeps the off look. A press then moves the focus to the first such field, with no red (agent choice).
7. When the form opens again, the touched flags reset.

## Consequences

- An operator sees which fields a form needs before the submit.
- A submit with an empty required field cannot start. The red tells which field is missing.
- Each new form with two or more fields uses the shared field label of Decision 1.
- The required state waits for GPUI. The words ", required" in the accessibility label are the HitIt difference until then.

## Alternatives Considered

- **Add the rules to the table of ADR 0101 Decision 11.** Rejected. ADR 0101 has three "Changed by" lines. ADR 0101 Decision 11 lets another HitIt ADR adopt a shared rule and stay its owner.
- **Put the asterisk in the label text.** Rejected. The accessibility label then has the asterisk, against R-REQUIRED-3.
- **Mark the one-field forms.** Rejected by musicindex ADR 0111.

## Verification

- Mechanical: [task 003](../tasks/adr-0120-task-003-no-legend-and-a-press-on-the-off-button.md) gives the tests of Decision 8 and removes the legend tests. [Task 001](../tasks/adr-0120-task-001-required-field-mark.md) gives the view model tests and the contrast test. [Task 002](../tasks/adr-0120-task-002-missing-field-error.md) gives the tests of Decision 6.
- Visual: sections 53 and 58 of [pending human checks](../pending-human-checks.md). A person examines the mark, the red edge, the error line and the colors in the running app.
