# ADR 0118: Settings Has A Tab Row And One Save Bar

## Status

Accepted - 2026-11-29.

- Accepted: 2026-11-29. This ADR restates each live rule of ADR 0093 with the same decision numbers. It applies the three changes that ADR 0093 recorded, and the change of musicindex ADR 0105. The operator accepted ADR 0105 for HitIt on 2026-11-29, and the orchestrator session sent the request on the same day. This ADR changes no other rule.
- Supersedes: [ADR 0093](archive/0093-settings-has-a-tab-row-and-one-save-bar.md), Settings has a tab row and one Save bar.
- Bar: crosses repositories. The rules apply musicindex ADR 0059 and ADR 0105, which bind Studio and HitIt.
- Applies: [musicindex ADR 0059](../../../musicindex/docs/adr/0059-settings-has-a-tab-row-and-one-save-bar.md) R-SET-1 to R-SET-5, and [musicindex ADR 0105](../../../musicindex/docs/adr/0105-a-changed-value-has-a-teal-mark.md) R-CHANGED-1 and R-CHANGED-2. ADR 0105 changes R-SET-3 item 4 (Decision 12).
- Changed by: [ADR 0123](0123-hitit-manages-the-live-items-of-a-studio-feed.md), 2026-12-08, Decision 1. Settings gets the tab Studio after Library. The labels are General, Audio, Library, Studio and Diagnostics. This is 5 groups, the limit of Decision 1 item 2. The tab has no field of the Save bar.
- Changed by: [ADR 0120](0120-a-required-field-has-a-red-mark.md), 2026-12-03, Decision 11. An empty Music Index endpoint is one more cause for Save to be off (musicindex ADR 0111 R-REQUIRED-6).
- Changed by: [ADR 0130](0130-the-node-address-gives-the-service-bases.md), 2026-12-21, Decisions 7, 10 and 11. The row "Music Index endpoint" is "Node address", with the action Reset. The rows "Index override", "Image cache override" and "Lyrics override" are below it. The draft also holds the three overrides. While the node check of ADR 0130 Decision 5 runs, Save is off and the page bar says "Checking the node…".
- Uses: musicindex ADR 0051 R-SEG-1 for the tab row, and musicindex ADR 0032 R-DOT-1 for the type dot.
- Restates: [musicindex ADR 0064](../../../musicindex/docs/adr/0064-a-destructive-button-is-never-the-rightmost-button.md) R-ACT-8, R-ACT-9 and R-ACT-12 in Decisions 9, 10 and 13. The operator decided this on 2026-11-12.
- Restates: the operator decision of 2026-11-18 in [musicindex ADR 0083 task 001](../tasks/musicindex-adr-0083-task-001-version-line.md). The version line of musicindex ADR 0083 R-VERSION-4 is the first row of Diagnostics (Decisions 2 and 4).
- Restates: the operator decision of 2026-11-18 in [ADR 0093 task 003](../tasks/adr-0093-task-003-audio-cache-in-library.md). The audio cache list of [ADR 0100](0100-a-removal-moves-the-audio-file-to-the-audio-cache.md) Decision 6 is the section "Audio cache" of Library (Decisions 4 and 7).
- Restates: the changes of ADR 0093 to [ADR 0074](0074-repair-and-diagnostics-pages.md), which are the Settings group menu and the shared Settings header. ADR 0074 keeps its "Changed by" line for ADR 0093.
- Restates: the changes of ADR 0093 to [ADR 0069](0069-grouped-settings-and-selective-presets.md), which are the group navigation, "leaving Settings retains the working draft" and Cancel. ADR 0069 keeps its "Changed by" line for ADR 0093.
- Restates: the changes of ADR 0093 to [ADR 0069 task 002](../tasks/adr-0069-task-002-shared-guarded-editor.md), which are the names of the commands, the leave and the quit.

## Context

ADR 0093 held these rules from 2026-11-10 to 2026-11-29. It had three "Changed by" lines, the limit of the governance rules. musicindex ADR 0105 is a fourth change, so this ADR replaces ADR 0093.

- Each decision and invariant keeps its number. A citation of "ADR 0093 Decision 7" finds its rule in Decision 7 of this ADR.
- A code comment, a test name or a task file name that cites ADR 0093 stays as it is.
- Only Decision 12 has a changed rule. The pencil uses the color `changed`, and a changed field has a tint and an edge (musicindex ADR 0105).

On 2026-11-10 Settings had the groups General, Library and Diagnostics, with a compact menu for the group (ADR 0074). Save and Use Defaults were below the fields of General and Library. Use Defaults saved immediately, and there was no Discard. musicindex ADR 0059 gives one tab row, one row for each setting and one Save bar to Studio and HitIt.

On 2026-11-29, [ADR 0093 task 001](../tasks/adr-0093-task-001-settings-tab-row-and-rows.md) and [task 003](../tasks/adr-0093-task-003-audio-cache-in-library.md) are implemented. [ADR 0069 task 002](../tasks/adr-0069-task-002-shared-guarded-editor.md) gives the draft, and its implementation has not started. Thus HitIt has no Save bar, no Discard and no pencil on that date.

## Decision

### The tab row (R-SET-1)

1. A segmented control of musicindex ADR 0051 R-SEG-1, below the page bar, selects the group. It replaces the group menu of ADR 0074. The labels are General, Library and Diagnostics, in that sequence.
2. ADR 0069 adds Live Metadata and Audio between General and Library when their owners exist. The row then has 5 groups, which is the limit of R-SET-1 item 2. A sixth group needs a change to this record. The version line is the first row of Diagnostics, so that Live Metadata and Audio fit in the limit of 5 groups (operator decision, 2026-11-18). No group holds only the version line.
3. HitIt has no narrow layout for a tab row. On a narrow page, the tab row fills the width (musicindex ADR 0051 R-SEG-1 item 5). It does not become a menu or a side column.
4. Diagnostics holds tools, not settings. It keeps its page menu for Database, Configuration, Background tools and App session (ADR 0074). Each tool is an action of R-SET-5. The first row of Diagnostics, above the page menu content, is the version line of musicindex ADR 0083 R-VERSION-4 with "Copy". No other group shows the line.
5. A change of the group runs no command (ADR 0069 Invariant 1). It keeps the draft, and the focus and the scroll position of each group.

### The rows (R-SET-2)

6. Each setting is one row. The name and a hint of one line are at the start, and the control is at the end. The rows of a group are in sections, with the section heading of HitIt. When the row is too narrow for its control, the control goes below its name.
7. These are the rows:

    | Group | Section | Row | Control |
    | --- | --- | --- | --- |
    | General | Appearance | UI scale | The choices XS, S, M, L and XL |
    | General | Appearance | Theme | The five theme choices |
    | General | Defaults | Default values | The action Use Defaults |
    | Library | Music Index | Music Index endpoint | A text field below its name (R-SET-2 item 3) |
    | Library | Files | Music directory | The current path, and the action Configuration repair |
    | Library | Files | Audio converter | The saved FLAC path, and the action Converter setup |
    | Library | Audio cache | Cached files (N) | The action Delete All Cached. Below the row, the list of cached files has "Delete" on each file |

8. The FLAC path is a setting of the draft (ADR 0069 task 002 step 2). The user edits it in Converter setup, and the row shows its value and its mark. The Library row has no text field for it.

### The draft and the Save bar (R-SET-3)

9. The page bar shows the state of the draft, Discard and Save on each group, Diagnostics included. The state texts are those of R-SET-3 item 2: "No changes", "1 change not saved", "N changes not saved" and "Saved". Discard replaces Cancel of ADR 0069 and its task 002. Discard is the leftmost button, a larger space follows it, and Save is the rightmost button (musicindex ADR 0064 R-ACT-8).
10. The settings of the draft are UI scale, Theme, Music Index endpoint and FLAC path (ADR 0069 task 002 step 2). Use Defaults puts the default value of these four settings in the draft. It does not save.

    musicindex ADR 0064 R-ACT-12 makes "Use Defaults" destructive. Until ADR 0069 task 002, it saves immediately, so it has the red tint and a confirmation. After that task, it is an edit of the draft, and Discard undoes it. Then musicindex ADR 0080 R-ACT-3 item 4 removes the confirmation. The red tint and the first position stay (R-ACT-12).
11. When HitIt cannot save the draft, Save is off and the page bar gives the cause (R-SET-3 item 6). These are the causes in HitIt:
    - ADR 0066 pauses ordinary saves while a saved optional value is not correct.
    - Configuration repair has edits that are not saved (ADR 0069 task 002 step 2).
    - The Music Index endpoint is empty. The page bar gives the error line of ADR 0120 Decision 6 (ADR 0120).
12. A changed row shows a pencil in the color `changed` after its name, with the accessible name "Not saved". A tab with a pending change shows the same pencil after its label. This is the shared mark of musicindex ADR 0059 R-SET-3 item 4, with the color of musicindex ADR 0105 R-CHANGED-1. It is not the type dot. The accent color does not mark a changed value.

    A changed field has the fill `changed-tint` and the edge `changed-edge` (musicindex ADR 0105 R-CHANGED-2). The tint and the edge go away when the field gets its saved value again, and on Discard and Save. The focus ring stays on top of the edge. The pencil is the necessary mark.
13. The leave question opens before each of these with a pending change: a move to a different destination of the sidebar, End session, and the close of the window. The question is "Leave without saving?". It names the number of changes. The buttons are "Discard Changes" (destructive) on the left, with a larger space after it, and "Keep Editing" on the right (musicindex ADR 0064 R-ACT-8). A change of the group or of the Diagnostics page does not ask.

    "Keep Editing" has the first focus, and Enter does not start "Discard Changes" (musicindex ADR 0064 R-ACT-9).

### The preview (R-SET-4)

14. UI scale and Theme show immediately as a preview. Save keeps them. Discard, or "Discard Changes" of the leave question, puts back the saved values.

### The actions (R-SET-5)

15. The actions run immediately with their own confirmation, and Save and Discard do not include them. Configuration repair keeps its own review and Save of ADR 0066, because a core path needs the recovery route.
16. End session asks the leave question first (R-SET-5 item 3). Its explanation does not say that it discards the edits.

## Invariants

1. Settings has one tab row of at most 5 groups, and one Save bar.
2. A group change runs no command and loses no edit.
3. Save is the only route that writes a setting of the draft. No action writes the draft, and no save runs an action.
4. Nothing leaves Settings with a pending change and no question.

## How This Decision Is Checked

Mechanical, in the view-model tests of the tasks below:

- The view model gives one segmented group control with at most 5 groups, and the rows of one group.
- A change of a setting gives the state "1 change not saved", the mark on its row and on its tab, and no write.
- A changed setting has the tint, the edge and the pencil "Not saved" in the color `changed`. Discard removes them (ADR 0069 task 002 criterion M11).
- Save writes each pending value and gives "Saved". Discard puts back each saved value and the preview.
- Use Defaults changes the draft and does not write.
- A leave, End session and the close of the window with a pending change give the leave question.
- Each action runs with no Save, and Save runs no action.
- `shared_token_copy_equals_musicindex_assets` compares `src/assets/tokens.json` with musicindex-assets, which has the three `changed` keys in each theme.

Visual, for the operator: open Settings in the light and the dark theme, at the usual and the narrow width and at XL. Change a setting in two groups, then select Discard. Change them again, then select Save. Change a setting, then select a destination in the sidebar. A changed field shows a teal tint, a teal edge and a teal pencil.

## Delivery

[ADR 0093 task 001](../tasks/adr-0093-task-001-settings-tab-row-and-rows.md) gives Decisions 1 to 8, and [task 003](../tasks/adr-0093-task-003-audio-cache-in-library.md) gives the section "Audio cache". Both are implemented. [ADR 0069 task 002](../tasks/adr-0069-task-002-shared-guarded-editor.md) gives the draft with Decisions 9 to 16. The operator decides the priority.

## Alternatives Considered

musicindex ADR 0059 gives the alternatives: a list of groups, tabs in a column at the side, and one page with jump links. musicindex ADR 0105 gives the alternatives of the mark.

### Keep the draft when the user leaves Settings

ADR 0069 kept the draft across a leave. Then the preview of the scale shows on Music pages with no save, and the workspace writes of task 002 wait for an indefinite time. R-SET-3 item 5 asks the leave question.

### A text field for the FLAC path in Library

The row then has a second editor of the same value. Converter setup tests the path, and it is the owner of the edit (ADR 0069 task 002).

### Edit ADR 0093 with no "Changed by" line

The change of Decision 12 then goes around the limit of three "Changed by" lines. The orchestrator session found this defect in HitIt commit `9bafb2b`.
