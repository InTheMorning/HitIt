# Musicindex ADR 0162 Task 011: The Startup, Repair And Diagnostics Labels

Status: Implemented - 2026-12-24. Runs 1 to 5 are implemented. V1 to V4 are Green in the agent walk.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 011.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

The labels, buttons, help texts, instructions and status lines of these areas come from Fluent files. Each report text stays in English, on the screen and in the copied text.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/startup.ftl` | Searched `src/assets/locales/en/`: it has no file for startup and repair, and the first part of a key is the name of its file |
| Settings messages | reuse | `src/assets/locales/en/settings.ftl` | The keys `settings-diagnostic-*`, `settings-converter-setup` and `settings-configuration-repair` give the titles that Settings shows |
| Tag messages | extend | `src/assets/locales/en/tag.ftl` | Its section "Download warnings" gets the other warnings of a download |
| Library messages | extend | `src/assets/locales/en/library.ftl` | The feed results show on the Library pages |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |

## The Label And The Report

This is the boundary for each run:

1. A **report** is a text that a "Copy" button copies. A text for stderr, the CLI or a log is also a report. It stays in English in the code, also when a screen shows it. Its headings, state words and hand-made plurals stay.
2. A **label** is each other shown text. Examples are a title, a menu item, a button, an accessible name, a help text and a notice. The summary above a report is also a label.
3. A text with the two uses gets two owners. The view gets the message, and the report keeps the English text. Give the report function a name that says `report`.
4. A cause stays in English as a named value: an `anyhow` text, a system error and the `cause` of a `StartupIssue`. The sentence around it is a message.
5. A `next_action` that the app selects shows on the recovery page. Make its shown text from a typed value if the type exists. If no type exists, keep the English text in this packet, and report the location. Do not make a new error type.

A translation of a shown text must not change a copied report. A test proves this for each area.

## Scope

Do one run at a time.

Run 1, startup and the recovery menu:

- `src/view_models/startup.rs`, `src/startup.rs`, `src/app/startup.rs`, `src/app/bootstrap.rs`, `src/presentation/startup_presenter.rs`.
- `src/view_models/maintenance.rs`, `src/ui/composites/maintenance_page.rs`, `src/ui/composites/startup_report.rs` (not its capability branch).

Run 2, the background tools:

- `src/view_models/startup/capabilities.rs`, `src/app/capabilities.rs` and the capability branch of `src/ui/composites/startup_report.rs`.

Run 3, configuration repair, converter, session and the log controls:

- `src/view_models/startup/correction.rs`, `converter.rs` and `session.rs`, `src/presentation/configuration_editor.rs`, `src/application/session_lifecycle.rs`.
- `src/view_models/log_view.rs`, `src/ui/composites/log_frame.rs`, `src/ui/primitives/section_header.rs`.
- The configuration and session branches of `src/ui/composites/maintenance_forms.rs`.

Run 4, the database tools:

- `src/view_models/startup/database.rs`, `src/presentation/database_tools.rs` and the database branch of `src/ui/composites/maintenance_forms.rs`.

Run 5, the texts of a download result:

- `src/application/conversion_recovery.rs`, `src/subscribe_service.rs`, `src/subscribe_service/materialization.rs`.
- `src/application/commands/feed.rs`, `metadata.rs` and `download.rs`, and the smallest change at each view that shows their texts.

## Special Cases

Run 1:

- `feedback` joins one of three subjects with a request number and a time. Write one message for each form. The time keeps its form until packet 014. The report has its own English line.
- `summary` joins the stage, the cause and the next action. Each complete sentence is one message, and the cause is a value.
- `format_report`, `preparation_report` and `preparation_failure_report` stay in English. The CLI and stderr use them.
- `PAGE_TITLE` and `MENU_LABEL` become functions.
- `PageMenu` uses the shown label in the ID of a button. Give each choice a stable ID first. The ID does not change with the language.
- `PageChoice::new` adds ", selected" to "Open {label}". Write one message for each form.
- `prepare_audition` gives a text to the Audition state label. The app sentence is a message, and the cause is a value.
- The window errors, the font warning and the accessibility warning go to stderr. They stay in English.

Run 2:

- `notice_summary` makes two plurals and joins them. Write one message for each form: issues only, actions only, and the two together. Each count has a selector.
- `run_help` builds a sentence from parts. Write one complete message for each form.
- `observation_text`, `dependency_title`, `recovery_title` and `recovery_summary` serve the view and the report. The Show cards also show `observation_text`. The view gets messages, and the report keeps English.
- `CapabilityReportVm::TITLE` has a function for the view and an English title for the report.

Run 3:

- The configuration names, for example `flac_path` and `playback.mpv_path`, stay as they are.
- `configured_converter` puts a path or a fallback text in a sentence. Write one message for each of the three forms.
- `SessionLifecycle::register` uses the names of the work and of its owner as map keys, and only the report shows them. They stay in English.
- "show" and "hide" of `SectionHeader` are two messages. Each heading that opens and closes shows them.

Run 4:

- `SCOPE` and `restore_confirmation` serve the instructions and the report. The report keeps English.
- `DatabaseTask::label`, `help`, `limits` and `destination_label` lose `const`. A choice gets a stable ID, as in run 1.
- PRAGMA names, table names, paths and operation values stay as they are.

Run 5:

- `items_without_guid_notice` also gives the text that `rss_check_feed_results.message` stores. The stored text stays in English. The download notice gets a message of its own.
- `incomplete_release_notice` and `feed_apply_message` make plurals by hand and join sentences. Write selectors and complete messages.
- `RemoveCachedFilesResult::new` selects "file" or "files" by hand. Settings shows the text. Write one message with a selector.
- The code joins download warnings with "; ". Use the message `tag-download-warnings` for two complete warnings.
- `ConversionReport.message` goes to a row of the background tools and to the copied report. Use the boundary of run 2. If the typed state cannot give the shown text, keep the English text and report it.
- `ReleaseDownloadError` and `MissingRssTrack` go into an `anyhow` chain, a log and a view. They stay in English as a cause.
- No view shows the success texts "Downloaded feed; …", "Removed feed", "Subscribed track", "Unsubscribed track", "Removed track" and "Original track retry finished". Prove this. Then delete each text and its accessor, with the test of the text only.

If you cannot separate the shown use and the report use of a text, stop and report the location.

## Files To Change

- The files of the run, the Fluent files of "Base components", `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or function, only for the type change or the shown text.
- `tests/architecture_tests.rs`, only when a guard searches for a text or a name that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

A message holds its complete text. Do not divide it into Fluent terms. Give each key as a literal in the call.

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts, with one case for each form.
- M4: the guards of task 001 pass.
- M5: a report function calls no function of `src/localization.rs`, directly or through a shown label. A test or a guard proves this for each area of runs 1 to 4.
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

- V1: the recovery page with a bad music folder: its title, menu, summary and buttons.
- V2: Settings, Diagnostics: the background tools, their buttons and their help texts.
- V3: the pages Configuration repair, Converter setup, App session and Database tools of the recovery menu. The walk starts no repair and no restore.
- V4: the notice of deleted cached files in Settings, with a test library.

## Result Of Run 1

Run 1 is implemented. No English text changed. The guard `adr_0066_recorded_report_context` now proves that the startup report uses no message.

These texts stay in the code:

- The startup report, the two preparation reports and the texts for stderr. They are reports.
- The `cause` of each `StartupIssue`. Settings also shows the cause for the Artists folder.
- Each `next_action`. It has no type of its own, and the recovery page shows it in English (rule 5 of "The Label And The Report").

The main session walked V1 on Xvfb with a music folder that does not exist. The title, the menu, the summary, the buttons and the report are correct.

## Result Of Run 2

Run 2 is implemented. One English form changed: a count of 1,000 or more in the notice has a group separator.

The guard `adr_0162_capability_report_uses_only_report_text` proves that the report of the background tools uses no message. A test compares the complete report with its English text.

These texts stay in the code:

- The report of the background tools, with its consequences and its recovery instructions. "Show report" and "Copy report" give this text.
- The check lines that `src/app/capabilities.rs` records. Only the report shows them.
- The causes, the configuration names, and the names of an operation and a role. They are values in the messages.
- The result of a retry. Run 5 owns the conversion results.

The main session walked V2 on Xvfb with a `playback.driver` value that is not valid. The page Background tools, the Setup row of the Inbox and the Source card show the correct texts.

## Result Of Run 3

Run 3 is implemented. No English text changed.

Three guards prove that the configuration, converter and session reports use no message: `adr_0162_configuration_report_uses_only_report_text`, `adr_0162_converter_report_uses_only_report_text` and `adr_0162_session_report_uses_only_report_text`.

These texts stay in the code:

- The repair report, the converter report and the session report. The screen and the copy show the same text.
- The two texts for a busy maintenance worker in `src/presentation/configuration_editor.rs`. Only the report shows them.
- The names of the work and its owner in `src/application/session_lifecycle.rs`.
- The configuration names on the buttons of the editor.

The main session walked these parts of V3 on Xvfb, in Settings, Diagnostics: Configuration repair, its editor, Converter setup and App session. The texts are correct. The walk saved no configuration and ended no session. Unit tests cover the page that shows while a session ends.

## Result Of Run 4

Run 4 is implemented. No English text changed. The IDs of the task menu did not change.

The guard `adr_0162_database_report_uses_only_report_text` proves that the database report uses no message. A test compares the complete report of a restore review with its English text.

These texts stay in the code:

- The database report. The screen, the copy and stderr give the same text. It has its own English scope text and restore confirmation.
- The SQLite names, the paths and the migration names.

The main session walked the last part of V3 on Xvfb, in Settings, Diagnostics: the five database tasks and their menu. The texts are correct. The walk started no check, backup, repair or restore. Unit tests cover the text of a restore review.

## Result Of Run 5

Run 5 is implemented. One English form changed: a count of 1,000 or more has a group separator.

`ConversionReport`, `RecoveryResult::Conversion` and `DownloadWarning` have a report text and a view text. The guard `adr_0162_capability_report_uses_only_report_text` proves that the report functions use no message.

No view read the success texts of the download, feed and Library removal commands. The change deletes the texts, their accessors and the function `tmcl_errors`, which only a test used.

These texts stay in the code:

- The report texts of a conversion and of a download warning.
- `ReleaseDownloadError` and `MissingRssTrack`, which are causes.
- The stored RSS result sentence. Open point 3 of the plan owns it.

The main session walked V4 on Xvfb with a test library and one cached file. "Delete All" deleted the file and its database row. Settings showed "Deleted 1 cached file".
