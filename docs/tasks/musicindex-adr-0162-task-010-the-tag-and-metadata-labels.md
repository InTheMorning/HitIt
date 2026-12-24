# Musicindex ADR 0162 Task 010: The Tag And Metadata Labels

Status: Implemented - 2026-12-24. Runs 1 and 2 are implemented. The main session walked V1 and V2.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 010 and its section "The Two Uses Of A Metadata Name".
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the tag update and of the metadata grid comes from `src/assets/locales/en/tag.ftl`. The metadata keys, the tag frames and each written value stay the same.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/tag.ftl` | Searched `src/assets/locales/en/`: it has no file for tags, and the first part of a key is the name of its file |
| Item messages | reuse | `src/assets/locales/en/item.ftl` | A label with the same words and the same function has its key there |
| Grid view model | extend | `src/view_models/track_metadata_grid.rs` | `field_label` already gives the shown name of a row |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |

## Scope

Run 1, the tag update:

- `src/view_models/tag_update.rs` and `src/ui/shells/tag_update_confirmation.rs`.
- `src/runtime/tag_update.rs`: only the texts that a view shows.

Run 2, the metadata grid:

- `src/view_models/track_metadata_grid.rs`, `src/view_models/musicbrainz_panel.rs`, `src/ui/composites/track_metadata_grid.rs`.
- `src/ui/shells/library/track_detail_metadata_grid.rs`, `track_detail_metadata_cells.rs`, `track_detail_metadata_values.rs` and `track_detail_metadata.rs` in the same folder.
- `src/metadata.rs`: only the shown texts.
- `src/track_compare.rs`: only a complete sentence that a view shows.

Not in this packet: the texts of a musicindex-lib crate (packet 012), and the form of each date (packet 014).

## Special Cases

Run 1:

- `files_text` and `frames_text` make a plural by hand. Each sentence with a count becomes one message with a plural selector. Delete the two functions.
- "Skipped tag changes ({n})" and "Skipped ({n})" are messages with a number.
- The text of the dialog can have two sentences: the write, and the files that the app does not write. Each is a complete message. A space between two complete sentences is permitted.
- The report "Tag update at {at}: the app wrote {n} files." has a second form for an unknown time. Do not give "an unknown time" as a value.
- "The Inbox has the report." is a complete sentence and one message.
- "{name}: {expected} (file: {value})" has one message for each form: change, add and remove, each with a file value and with "no value". Do not give "no value" as a value. The name of a frame is a value. "Payment route ({frame})" is one message.
- `frame_names` joins names with " and ". Write one message for two names. If a group can have three or more names, keep the same English result with that message.
- `IN_USE_MARK` and `UNREADABLE_MARK` become functions.
- In `src/runtime/tag_update.rs`, "The tag scan stopped: {error}" and its neighbors, and "The database lock is not available.", go to a report. Translate them if no file and no database table holds them. The `anyhow` cause stays in English.
- The reasons in `skipped` come from the tag crate. They stay in English as one value.

Run 2:

- The English field name is a key. It stays in `src/metadata.rs`, and each comparison stays. `TrackMetadataGridVm::field_label` selects the message for each known name. A test proves that each name that `src/metadata.rs` can put in a row has a label, and that the English label is the same as the name. The exception is "Value Routes", which shows "Payments".
- A name with a variable part, such as "Performer [{instrument}]" and "Website 2", is a message with a value. The instrument stays in English.
- A field name that is a tag frame or a MusicBrainz relation type stays as it is.
- The group headings: the key of the group selects the message, not the English words. "Other metadata" gets a message.
- "{label} ({n} unused)" is one message, and so is the accessible name "Toggle {label} metadata group". The label is a complete heading, so it can be a value. Keep one owner for the accessible name.
- "{field}, {source}: {value}" is one message for each source.
- "[{n} items]", "[{n} lines]", "{n} contributors", "Embedded transcript ({n} lines)" and "Embedded synced transcript ({n} lines)" are messages with a selector where the English text has two forms. If a function of `src/metadata.rs` gives such a text, first prove that no code compares it or writes it to a tag or to the database.
- The value "Yes" of the row "Explicit" stays in the row data, because a person can drag a value to a tag. Translate it only in the shown value.
- `pending_id3_conflict_descriptions` gives field names to a view. The view shows the translated names.
- `musicbrainz_release_summary`, `musicbrainz_release_option_label` and `musicbrainz_subtitle` have only the MusicBrainz panel as their user. Move their texts to messages. "{n} tracks" has one form now: write the correct singular and report it.
- The source names "RSS", "MusicBrainz" and "Music Index" are product names or standards. They stay the same, but a text that contains them is a message.
- "Untitled" and "Embedded id3" in `src/metadata.rs`: use an existing key if a view shows them. Delete a function that has no production user, with its test.
- A dragged value, a pending edit and a value for a tag always get the raw value. A test proves that a translated text cannot go into a `PendingId3Edit`.

If you cannot separate the shown use and the key use of a text, stop and report the location.

## Files To Change

- The files of the run, `src/assets/locales/en/tag.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or function, only for the type change or the shown name.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

A message holds its complete text. Do not divide it into Fluent terms.

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts, with one case for each form.
- M4: the guards of task 001 pass.
- M5: the view model gives a label for each field name and each group key of `src/metadata.rs`.
- M6: the main session searches the scope for shown literals and finds none, other than those that the report names.

Checks, one Cargo run at a time:

```bash
cargo fmt -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked --lib
cargo test --offline --locked --test architecture_tests
```

Prose and comments use Simplified Technical English: `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.

## Report

Give each changed English text and each location where you stopped. Give each text that stays in the code, with its cause.

## Visual

The main session walks these texts. They are the same as before.

- V1: the Inspect Sources sheet of a track, with its field names, its group headings and its summaries.
- V2: the button "Update n files" and its dialog, closed with "Cancel", when the test library can have a changed tag.

## Result Of Run 1

Run 1 is implemented. These English texts changed:

- The accessible name of the skipped section has a singular: "Show or hide the 1 skipped tag change. Select a change to write it".
- A count has the group separator of the number formatter, for example "Update 1,000 files" (R-LANG-5).

These texts stay in the code: the `anyhow` causes, the reasons of the tag crate, the frame names, the identifiers of controls and the actor name "Library tag update". Packet 011 examines the actor names, because the maintenance report shows them.

## Result Of Run 2

Run 2 is implemented. These English texts changed:

- The summary of one payment route is "[1 item]". It was "[1 items]".
- The MusicBrainz release picker shows "1 track". It was "1 tracks".
- A count has the group separator of the number formatter, for example "1,000 tracks" (R-LANG-5).

The row data keeps the English field keys and the raw value "Yes". The grid view model gives each shown name. The guard `local_track_pubdate_and_explicit_projection_path_is_guarded` now searches for the constant `EXPLICIT_METADATA_YES`. Its meaning is the same.

These functions had no production user and are deleted: `feed_title`, `track_title`, `id3_header_title`, `summarize_contributors`, `expanded_metadata_display_value` and `id3_field_display_label`.

These texts stay in the code: the frame identifiers, the MusicBrainz relation types, the instrument names and the `anyhow` causes.

Packet 011 owns the other texts of a download result. They are in `src/application/conversion_recovery.rs`, `src/subscribe_service.rs`, `src/subscribe_service/materialization.rs`, `src/application/commands/feed.rs` and `src/application/commands/metadata.rs`. The packet first finds out which of them a view shows.

Packet 011 also owns the words "show" and "hide" in `src/ui/primitives/section_header.rs`. The walk found them beside each group heading.

## Agent Walk - 2026-12-24

The main session walked the checks on Xvfb with a test library of one track. The language of the computer was Quebec French.

- V1: Green. The sheet shows the field names, the group headings, "[3 items]" and the transcript summaries. The test track has no contributor, and the walk did not start a MusicBrainz lookup. Unit tests give those texts.
- V2: Green. The button shows "Update 1 file", and the dialog shows each change with its file value. Escape closed the dialog, not "Cancel". The walk wrote no tag.
