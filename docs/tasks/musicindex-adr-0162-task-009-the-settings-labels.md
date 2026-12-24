# Musicindex ADR 0162 Task 009: The Settings Labels

Status: Implemented - 2026-12-24. V1 is Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 009.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of Settings, the sound setup, the cached files and the DJ grants dialog comes from `src/assets/locales/en/settings.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/settings.ftl` | Searched `src/assets/locales/en/`: it has no file for Settings, and the first part of a key is the name of its file |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |

## Scope

Run 1, Settings, the sound setup and the cached files:

- `src/view_models/settings.rs`, `src/view_models/audio_setup.rs`, `src/view_models/cached_files.rs`.
- `src/app/settings.rs`, `src/ui/composites/settings.rs`, `src/ui/composites/settings_row.rs`.
- `src/ui/shells/settings_defaults_confirmation.rs`.
- `src/theme_profile.rs`: only `settings_label`.
- `src/node_services.rs`: only the text that Settings shows for a `NodeError`.
- `src/runtime/node_services.rs`, `src/app/capabilities.rs` and `src/app/bootstrap.rs`: only the notices that go to `record_node_notice`.

Run 2, the DJ grants:

- `src/view_models/dj_grants.rs`, `src/ui/composites/dj_grants.rs`.
- `src/app/show.rs`: only the module `dj_grants`.
- `src/broadcast/publisher_grants.rs`: only the texts of `PublisherGrantCommandError`.

The four names of the Diagnostics pages in `src/view_models/settings.rs` are part of run 1. Not in this packet: the content of the Diagnostics pages and the constants `TITLE` in `src/view_models/startup/` (packet 011).

## Special Cases

Run 1:

- "Delete {count} cached files?" is one message with a plural selector. Its accessible name has no question mark, so it is a message of its own. Do not remove a character from a translated text.
- The suffix " App is showing the last loaded list." makes one complete message for each state that can have it. Do not join two messages.
- "{size} UI scale" and "{name} theme profile" are one message for each choice. A size or a theme name is not a value.
- "{label}. {description}" of the player choices is one message for each choice.
- "mpv is not installed. {help}" is one message.
- "mpv did not start: the background worker is not available." is one message. Other errors of mpv are a cause after the colon and stay in English.
- `MPV_NOT_INSTALLED_PREFIX` is a key that the code compares. It stays in the code.
- `NO_SOUND_REASON` also goes into a command error that a view shows. Change the constant to a function. Do not compare the text to select an action.
- `settings_label` in `src/theme_profile.rs` has only Settings as its user. Move the labels to the view model of Settings and delete the function.
- The configuration reader and the command line also use the English `Display` text of `NodeError`. That text stays. Settings and the Inbox get the shown text from a new function in the view model of Settings. Write one message for each service in `ListBase`. A test proves that the English text of each variant is the same as the `Display` text.
- The button "Converter setup" and the button "Configuration repair" get keys in `settings.ftl`. Packet 011 uses the same keys for the page titles.
- The identifiers of controls and `CorrectionField` stay in the code. "HitIt", "mpv", "FLAC", "ffmpeg" and "Studio" are product names in a message.

Run 2:

- "Issued: {} · End time: {}" makes two messages: one with an end time and one with "no end time".
- "Revoke grant {label}?" and its accessible name are two messages.
- The texts of `PublisherGrantCommandError` are full sentences, and only the dialog shows them. No file holds them. First make sure of these two facts. Then `Display` gives the message, so that there is no second copy.
- Write one message for each `PublisherGrantCommandError` form, with the relay code and without it. The operation is a key: write one message for each operation or a selector.
- The cause that the publisher gives, such as `{error}` and `{detail}`, stays in English as a named value.
- For the target list, "publisher host is not reachable" and "publisher target commands are unavailable" are messages of the dialog. The other texts of `PublisherTargetCommandError` are causes and stay in English.
- The dates stay in their present form until packet 014.

ADR 0104, ADR 0118, ADR 0127 and ADR 0130 own the words. Keep each word.

## Files To Change

- The files of the run, `src/assets/locales/en/settings.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or message type, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

A message holds its complete text, also when it has two sentences. Do not divide it into Fluent terms, because the guard for absent translations does not examine a term.

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts, with one case for each form.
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

Give each changed English text and each location where you stopped. Give each text that stays in the code, with its cause.

## Visual

The main session walks these texts. They are the same as before.

- V1: the tabs General, Audio and Library of Settings, and the confirmation of "Use Defaults…", closed with "Cancel".

The DJ grants dialog needs a station with a publisher. The tests of M2 and M3 cover its texts. Section 74 of the [pending human checks](../pending-human-checks.md) holds its open operator checks.

## Result Of Run 1

Run 1 is implemented. These English texts changed:

- A count of cached files has the group separator of the number formatter, for example "Cached files (1,000)" (R-LANG-5).
- "has a index address" is now "has an index address", and "has a image cache address" is now "has an image cache address". The `Display` text of `NodeError` has the same correction.
- "HitIt could not save the service bases.: {cause}" is now "HitIt could not save the service bases: {cause}".

These texts stay in the code: the `Display` texts of `NodeError` and `NodeNotice` for the configuration reader and the command line, the causes of mpv, of commands and of files, `MPV_NOT_INSTALLED_PREFIX`, and the identifiers of controls and actors.

Agent walk on Xvfb: V1 is Green. The tabs General, Audio and Library showed each label and help text. The confirmation "Use the default settings?" closed with Escape and with "Cancel", and the settings did not change. The Diagnostics tab showed the page name "Database".

## Result Of Run 2

Run 2 is implemented. No shown English text changed. The accessible name "Issue a DJ grant" is deleted, because no state of the dialog showed it.

`Display` of `PublisherGrantCommandError` gives the messages. Only the dialog shows these texts, and no file holds them. Each fixed input error has its own variant, so its text is one message.

These texts stay in English:

- The causes from the publisher, from JSON and from the command runner.
- The other texts of `PublisherTargetCommandError`.
- The causes of `InvalidInput` for an instance name.

The dates stay in their present form until packet 014.

No agent walk of the dialog occurred, because it needs a station with a publisher. Its operator checks stay open in section 74.
