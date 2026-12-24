# Musicindex ADR 0162 Task 002: The Shell Labels

Status: Implemented - 2026-12-24. M1 to M5 are Green. V1 is Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `e06ebd4`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 002.

## Goal

Each shown text of the shell comes from `src/assets/locales/en/shell.ftl`: the sidebar, the toolbar, the status bar, the menus, the key names, the page titles, the event reports and the download progress.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | reuse | `src/localization.rs` | `label` and `message` give each text |
| English file of the shell | extend | `src/assets/locales/en/shell.ftl` | It gets the keys of this packet |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a converted view model | reuse | `src/view_models/inbox.rs` | It shows the form of the calls and of the tests |

## Area Rules

Each subsequent area packet uses these rules.

1. One sentence is one message with named values. No code joins translated parts into a sentence. If a sentence has optional parts, write one message for each form, or divide it into complete sentences.
2. No code makes a plural by hand. Use the Fluent selector. When a sentence has two counts, use two selectors or one message for each form.
3. A cause from a program, a server or the service layer stays in English as a named value. A cause that HitIt selects gets its own message.
4. The English text stays the same, also its capitals and its punctuation. An existing assertion about an English text does not change. If rule 1 or 2 makes a change necessary, report the old text and the new text.
5. These texts do not change: a log line on stderr, a panic or assertion text, a GPUI key context, a font name, an element ID, a file name, a value that HitIt writes to a file or to the database, and the CLI.
6. A text that the code compares, stores or uses as an ID stays English in the code. Translate it only where the view shows it. Search each use of a text before you move it. If you cannot separate the two uses in the files of this packet, stop and report the location.
7. The same words with a different function get a different key. The same words with the same function get one key and one function. Do not make a second function for the same label.
8. A key describes the function, for example `shell-sidebar-releases`, not the English words.
9. A `const` that contains a shown text becomes a function. Remove a `const fn` when it is necessary. Use `label` where a caller needs `&'static str`.
10. Put a Fluent comment above a message when a translator cannot know the meaning of a value or the place of the text.

## Scope

The files, with an approximate count of literals:

- `src/app.rs` (18), `src/app/keyboard.rs` (27), `src/app/menu.rs` (14), `src/app/page_title.rs` (7), `src/app/resize.rs` (1).
- `src/ui/composites/tab_bar.rs`, `src/ui/composites/frame_shell.rs`, `src/ui/primitives/context_menu.rs`, `src/ui/primitives/button.rs`, `src/ui/shells/workspace.rs` (1 to 3 each).
- `src/view_models/`: `app_events.rs` (14), `app_toolbar.rs` (6), `download_progress.rs` (22), `form_field.rs` (1), `format.rs` (2), `letter_bar.rs` (2), `live_status.rs` (3), `mod.rs` (2), `progress_count.rs` (1), `sidebar.rs` (11), `status_bar.rs` (10), `text_selection.rs` (2), `view_menu.rs` (3), `workspace/` (25).

Special cases:

- `src/view_models/button_row.rs` has only guard messages. Do not change it.
- `src/ui/fonts.rs` has only a font name and a log text. Do not change it.
- `WorkspaceError` texts in `src/view_models/workspace/mod.rs`: move them only if a screen shows them. Report what you find.
- `src/app/keyboard.rs`: the key context strings stay. If a label also identifies a command, rule 6 applies.
- `src/app/page_title.rs` and `src/app.rs` have the same page titles. If one function can give both, use one function.
- `src/view_models/app_events.rs`: "Removed {subject} from {place}." joins parts. Write a complete message for each form of the subject and the place. Names of tracks and playlists are values.
- `src/view_models/letter_bar.rs`: `{noun}` joins a part. Write a message for each noun.
- Do not change the date and time code of `format.rs` and `status_bar.rs`. A formatted date is a value of the message.

## Files To Change

- The files of the scope, `src/assets/locales/en/shell.ftl` and their unit tests.
- A caller of a changed `const`, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts.
- M4: the guards of task 001 pass.
- M5: the main session searches the scope for shown literals and finds none, other than those that the report names.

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

- V1: the main session walks the sidebar, the toolbar, a row menu, the status bar and a download on Xvfb. The texts are the same as before.

## Result - 2026-12-24

- No English text changed.
- `WorkspaceModelError::FrameNotFound` has a message, because Settings can show it. The other texts of this type report an incorrect internal state. They stay in English in the code.
- The key contexts in `src/app/keyboard.rs` and `src/ui/primitives/context_menu.rs` stay in the code.
- The guards that searched for a moved text now examine the key in the code and the English text in `shell.ftl`.

## Agent Walk - 2026-12-24

The main session walked the shell on Xvfb with a scratch Library and `LANGUAGE=fr_CA:en`. It showed the sidebar, the toolbar, the row menu of an album, the status bar and two downloads. The computer had no access to the media hosts, so each download failed. The walk showed "Downloaded 0 of 1, 1 failed. Finished 07:04", "1 report" and "3 reports". The tests prove the texts of a running and a completed download.
