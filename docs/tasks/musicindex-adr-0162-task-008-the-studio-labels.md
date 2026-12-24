# Musicindex ADR 0162 Task 008: The Studio Labels

Status: Implemented - 2026-12-24. V1 is Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 008.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the Studio connection, the live items, the edit sheet and the song part comes from `src/assets/locales/en/studio.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/studio.ftl` | Searched `src/assets/locales/en/`: it has no file for Studio, and the first part of a key is the name of its file |
| Show messages | reuse | `src/assets/locales/en/show.ftl` | The start and end sentences for Studio have their keys there |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |

## Scope

Run 1, the view models:

- `src/view_models/show/studio.rs`, `src/view_models/show/studio_edit.rs`.

Run 2, the app code and the service sentences:

- `src/app/studio_edit.rs`, `src/app/studio_settings.rs`, `src/app/studio_show.rs`, `src/app/studio_show_value.rs`.
- `src/runtime/studio_live_items.rs`, `src/presentation/studio_settings.rs`.
- `src/broadcast/studio.rs`: only the sentences of `StudioFailure::LocalFailure` and the refusal "Studio requires an HTTPS relay base.".

Not in this packet: the DJ grants panel (packet 009).

## Special Cases

- The refusal codes of Studio, such as `no_grant`, are keys. They stay in the code. A refusal message that Studio sends stays as Studio sends it.
- The item states `pending`, `live` and `ended` are keys. Only the shown words "Pending", "Live" and "Ended" are messages. An unknown state shows its key.
- The report "{time}: {feed} — {title}. {action}: {outcome}" gets its action from a text. Use a typed action with a fixed key. Write one message with a selector for the action. The outcome is a complete sentence and goes in as a value.
- The report titles "Live item list" and "Live items of the replaced event" are messages. First make sure that no code compares them.
- "Use a {kind} such as {}." needs one message for the date and one for the time.
- "{} ({} h {} min)" and "Show recipients get {} %" are messages with named values. Give each number as a number.
- "The Studio worker stopped. Open HitIt again." is in two files. Use one function. "Studio does not let HitIt manage {feed} now. …" is also in two files. Use one key.
- The sentences of `LocalFailure` are full sentences that a view shows. Session choice of 2026-12-24: translate them where the code makes them. HitIt does not store them. First make sure of this fact, and make sure that the CLI does not print them.
- "The Studio worker must run this command." reports a program error. It stays in English.
- The `chmod` text is a command. The names of an actor or a task, such as "Studio live item requests", are internal names. They stay in English.
- The placeholder host "Studio" and the name "Studio" are product names.
- ADR 0123 and ADR 0128 own the words. Keep each word.

## Files To Change

- The files of the run, `src/assets/locales/en/studio.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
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

The main session walks the texts that need no paired Studio. The texts are the same as before.

- V1: the Studio part of Settings with no connection, and the sheet "Connect to Studio", closed with "Cancel".

The live items and the edit sheet need a paired Studio. The tests of M2 and M3 cover their texts. Sections 60 to 63 and 75 of the [pending human checks](../pending-human-checks.md) hold the open operator checks of these views.

## Result Of Run 1

Run 1 is implemented. No English text changed.

- `StudioReportAction` in `src/broadcast/studio.rs` holds the action of a report. A start or an end from the dialog keeps the ellipsis of its button text, as before.
- The recorded time stays first in the message `studio-report`, because the Inbox compares the start of the report with its time.

## Result Of Run 2

Run 2 is implemented. No shown English text changed.

- HitIt keeps the sentences of `StudioFailure::LocalFailure` only in memory: the worker snapshot, the session event list and the Inbox. No file and no CLI output holds them.
- `src/app/studio_show_value.rs` makes the reports of the publisher show payments from messages. The function `for_instance` in `src/broadcast/publisher_show_value.rs` had no other user and is deleted. A test in `src/app/studio_show_value.rs` gives the full text of the eight reports.
- These texts stay in the code: the causes of commands and services, the refusal codes, "The Studio worker must run this command.", "The configuration path has no folder.", the technical text of `PublisherShowValueCommandError`, the `chmod` command and the name of the actor.

Agent walk on Xvfb: V1 is Green. The Studio tab showed "Not connected to Studio.". The sheet "Connect to Studio" showed the error "Add the pairing text." for an empty field, and "Cancel" closed it. The walk made no key file.
