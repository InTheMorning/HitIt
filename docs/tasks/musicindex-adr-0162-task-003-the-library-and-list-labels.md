# Musicindex ADR 0162 Task 003: The Library And List Labels

Status: Implemented - 2026-12-24. M1 to M5 are Green. V1 is Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 003.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the Library and the lists comes from `src/assets/locales/en/library.ftl`: the list pages, the rows, the selection, the removal, the groups and the Library actions.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/library.ftl` | Searched `src/assets/locales/en/`: it has only `shell.ftl`, and the first part of a key is the name of its file |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | The destination names and the letter bar have their keys there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a converted view model | reuse | `src/view_models/app_events.rs` | It shows one message for each form of a sentence |

## Run 1: The Lists

The files in `src/view_models/`, with an approximate count of literals: `list_page.rs` (35), `library_removal.rs` (31), `singles_group.rs` (28), `selection_action_bar.rs` (25), `index_name_list.rs` (15), `release_row_actions.rs` (10), `release_download_state.rs` (8), `artist_groups.rs` (6), `window_groups.rs` (5), `window_group_page.rs`, `releases_everything.rs`, `artists_everything.rs`, `artist_identity.rs`, `list_selection.rs`, `index_feed_singles.rs` and `release_count.rs` (2 to 3 each).

The files in `src/ui/`: `composites/selection_action_bar.rs`, `composites/release_section_list.rs`, `shells/library_removal_confirmation.rs`, `shells/library/my_playlists.rs` and `shells/library/destination_list_scroll.rs` (1 to 3 each).

## Run 2: The Library View Model

`src/view_models/library.rs` (150), and the texts of its callers that become a function.

## Special Cases

- `ListPageKey::noun()` is a part of an element ID. It stays English for the ID. A shown sentence gets one message for each noun, as in `src/view_models/letter_bar.rs`. Do not give a noun as a value to a message.
- `ListPageKey::title()` has the same words as the sidebar destinations. A title that is the name of a destination uses the function `label` of `src/view_models/sidebar.rs`. The other titles get their own keys.
- "Unknown Artist", "Untitled", "Unknown Album" and "by name": search each comparison and each write to a file or the database before you move them. Rule 6 of the Area Rules applies.
- `release_count.rs` can get a text from musicindex-lib. A lib text waits for packet 012. Do not copy it.
- `library_removal.rs` joins "cue entry" and "track is" into sentences. Write complete messages. A sentence with two counts uses two selectors.
- The mark `OPENS_DIALOG_MARK` ("…") goes into the message.
- A sort name in a sentence ("Sort releases by Newest"): write the sentence with the sort name as a named value only when the name is a label of its own that the control also shows. Add a Fluent comment that says so.
- "Error ...: {error:#}" gives the cause as a named value. The cause stays English.
- `Repairing payment-route tag.` and other texts of `library.rs` can also go to the log. Keep the log text in English, and translate only the shown text.
- Do not change the date and time code. A formatted date is a value.

## Files To Change

- The files of the run, `src/assets/locales/en/library.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const` or `const fn`, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts.
- M4: the guards of task 001 pass.
- M5: the main session searches the scope for shown literals and finds none, other than those that the report names.

A count of 1,000 or more now has a separator, for example "1,000". This change is correct (R-LANG-5). Report each existing assertion that it changes.

Checks, one Cargo run at a time:

```bash
cargo fmt -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked --lib
cargo test --offline --locked --test architecture_tests
```

Prose and comments use Simplified Technical English: `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.

## Report

Give each changed English text, each text that stays in the code with its reason, and each location where you stopped.

## Visual

- V1: the main session walks Releases, Artists, My playlists, a singles group, the selection bar and a removal dialog on Xvfb. The texts are the same as before.

## Result - 2026-12-24

- No English word changed. A count of 1,000 or more now has a separator.
- The key of the artist with no name stays "Unknown Artist" (`artist_group_name`). The row shows the label.
- These texts stay in English in `src/view_models/library.rs`:
  - "Unknown Album" is the key of an album group.
  - "Untitled" in `display_title()` is a sort value of Search. Packet 005 divides the two uses.
  - "Download error: …" and "Remove error: …" give the color of the message. `ActionStatusMessageDisplay::subscription` searches for the word "error". Packet 004 gives the message a type, and then translates it.
  - `set_status` reads the prefix "Error:" of a text from a different module. The Library errors of this packet have a type and do not use the prefix.

## Agent Walk - 2026-12-24

The main session walked Releases, Artists, My playlists, a singles group, the sort menu, the selection bar and a removal dialog on Xvfb after run 1. After run 2 it walked Releases, Artists, My playlists, the selection bar and the Library status in the sidebar. The texts are the same as before. The scratch Library had no playlist, so the tests prove the texts of a playlist row and of a playlist page.
