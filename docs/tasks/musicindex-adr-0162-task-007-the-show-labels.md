# Musicindex ADR 0162 Task 007: The Show Labels

Status: Implemented - 2026-12-24. V1 to V3 are Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 007.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the Show page, its cards, its panel, its dialogs, the Event report and the audition player comes from `src/assets/locales/en/show.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/show.ftl` | Searched `src/assets/locales/en/`: it has no file for the Show page, and the first part of a key is the name of its file |
| Player and playlist messages | reuse | `src/assets/locales/en/playlist.ftl` | A label with the same words and the same function has its key there |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Library messages | reuse | `src/assets/locales/en/library.ftl` | A label with the same words and the same function has its key there |
| Item messages | reuse | `src/assets/locales/en/item.ftl` | A label with the same words and the same function has its key there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a command text and a shown text | reuse | `src/app/playback_bar.rs` | `playback_command_status` keeps the English command message apart from the shown text |

## Scope

Run 1, the Show view model:

- `src/view_models/show.rs`.

Run 2, the Show commands, dialogs and panel:

- `src/app/show.rs`, `src/app/show_mixxx.rs`, `src/app/show_instance.rs`.
- `src/ui/composites/show_detail_panel.rs`, `src/ui/shells/show.rs`.
- `src/runtime/broadcast_service_watch.rs`: only the shown names "Configuration unavailable" and "Not configured". The panel of the Stream card shows them as the server name.

Run 3, the Event report and the audition player:

- `src/view_models/show/event_report.rs`.
- `src/view_models/audition.rs`, `src/audition_owner.rs`, `src/application/commands/audition.rs`, `src/runtime/audition_polling.rs`.

Not in this packet: the files `studio*.rs` (packet 008), and `src/view_models/audio_setup.rs` and the DJ grants panel (packet 009). The files in `src/broadcast/` give causes. Report a text of theirs that a view shows as a full sentence.

## Special Cases

- A state word can also be a key. Before you translate a word such as "Ready", "Failed", "Unknown", "Live", "Dead", "Producer" or "Relay sender", search each comparison, element ID, stored value and command argument that uses it. Keep the English key there, and translate only the shown text.
- The names of units, instances, targets, hosts, events and files stay as they are. Each one is a named value.
- A sentence with a service name, such as "Start {label} service" and "Stop the {} of station instance {}", needs one complete message for each service. Use a selector with a fixed English key, for example `relay-sender` and `producer`. Do not put a translated noun into a sentence.
- "Repair before {}" puts an action into a sentence. Write one complete message for each action.
- "{action} event {event_id} {direction} target {}" in the Event report is a part of three sentences. Write each sentence completely for attach and for detach.
- The readiness summary joins parts such as "{no_route_tag} without payment routes". Each part is one message with a count. The separator between the parts is a message too.
- "{count} Library {}", "{count} tracks", "{count} listeners" and "{} log lines" are messages with a plural selector.
- Two sentences that a line break joins stay two messages.
- "Listeners hear …" and each other text of the "Go on air" and "End show" dialogs is a full sentence. Keep each word: ADR 0105 owns the text.
- A text that starts with "ADR 0111 Decision 4:" or "ADR 0112 Decision 3:" keeps its English words, with the reference.
- A text in lower case in an error chain is a cause. It stays in English. "database lock poisoned" is an example.
- A field name in a form, for example "Event ID", is a label. The commands and the file names in a form stay as they are.
- Session choice of 2026-12-24: the Event report is translated completely. It is text for the operator, and the status bar and the Inbox show its sentences. HitIt does not store it. The comparison in `src/view_models/app_events.rs` uses two texts of one session, and the language does not change in a session.
- The log lines of a service stay as they are.
- "No sound is selected. Select a player in Settings, Audio." belongs to packet 009.

## Files To Change

- The files of the run, `src/assets/locales/en/show.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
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

Give each changed English text and each location where you stopped. Give each text that stays in the code, with its cause.

## Visual

The main session walks each run on Xvfb. The texts are the same as before. An agent check does not start, stop or change the private units (ADR 0111 Decision 4).

- V1, run 1: the Show page with an empty cue and with a cue, and each card with its open panel.
- V2, run 2: the dialogs "Clear the Show cue?", "Make show instance" and "Add reserved event", each closed with its cancel button.
- V3, run 3: the Event report in the panel of the Live Metadata card.

## Result Of Run 1

Run 1 is implemented.

Changed English texts:

- "1 need relay sender routes" is "1 needs relay sender routes".
- "1 log lines" is "1 log line", and "1 lines" is "1 line".
- A count of 1,000 or more has a separator.

Texts that stay in English, with their cause:

- The two refusals that start with "ADR 0111 Decision 4:" or "ADR 0112 Decision 3:".
- "Status unavailable" as the unit name of a log request. The request compares it. The panel shows the label.
- The names HitIt and Mixxx, the relay command and the feed tag.
- The causes from the services and the configuration.

The checks are Green: 3,885 library tests and 437 guards. The main session walked V1 on 2026-12-24: the Show page with an empty cue and with a cue, and the open panel of the cards Source, Live Metadata and Stream. No service and no encoder was connected. The tests cover those states.

## Result Of Run 2

Run 2 is implemented.

Changed English texts:

- "1 seconds left" is "1 second left".
- A count of 1,000 or more has a separator.

Texts that stay in English, with their cause:

- The causes in the technical detail of the Event report, for example "Event action is unavailable in the current state."
- The two refusals that start with "ADR 0111 Decision 4:".
- The causes from the services, the configuration and the database.
- The texts of the DJ grants panel. Packet 009 owns them.

The checks are Green: 3,891 library tests, 437 guards, format and Clippy. The main session walked V2 on 2026-12-24. The Cancel button closed "Clear the Show cue?", and the cue stayed. The Close button closed "Add reserved event". The Escape key closed "Make show instance", because the walk did not use its Close button. No service and no encoder was connected. The tests cover the service and encoder messages.

## Result Of Run 3

Run 3 is implemented. The Event report also translates the state words "No event", "Unknown", "Live" and "Dead".

Changed English texts, only for a report with no event:

- "App created event the selected event at relay the configured relay." is "App created an event at the configured relay."
- "App saved event the selected event as your selected event." is "App saved your event selection." The working form and the failed form change in the same way.
- "relay the configured relay" is "the configured relay", and "event the selected event" is "the selected event".

Texts that stay in English, with their cause:

- The technical detail of a failed action.
- The file errors and the lock errors of the audition commands. They are causes in a command result.
- "Audition player polling" is the name of a background task. The report of a maintenance timeout also shows it. `src/application/session_lifecycle.rs` owns that report. Packet 011 examines it.

The checks are Green: 3,896 library tests, 437 guards, format and Clippy. The main session walked V3 on 2026-12-24: the Event report with no event. The tests cover the reports with an event. The audition player has no page control, so only the tests cover its labels.
