# ADR 0119 Task 001: The Tag Write Report In The Status Bar And The Inbox

## Status

Implemented - 2026-12-02. The mechanical checks pass. The agent walked V1 to V5 on Xvfb. The operator check is open in section 52 of `docs/pending-human-checks.md`.

## Goal

After a tag write, the sidebar shows no report. The status bar shows one event with the summary. The Inbox holds the full report with a "Dismiss" button.

## Authority

[ADR 0119](../adr/0119-the-tag-write-report-goes-to-the-status-bar-and-the-inbox.md) Decisions 1 to 3. [ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 7 owns the status bar. [ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decision 2 owns the Inbox. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file and ADR 0119 do not give, the implementer stops and reports.

## Recorded Facts

Each fact is from HitIt `31db43d`, read on 2026-12-01 by the main session.

- `src/library/app_impl.rs`, near line 5941: `tag_update::report(...)` and `render_tag_update_report` put the report in the sidebar, as `.children(tag_update_report)` near line 6052.
- `src/library/app_impl.rs`, near line 1455: when `writes_ended` changes, the app emits one `AppEventOwner::TagWrite` event for each line of `failure_words`. Near line 1542, a refused request emits `request_failure_words`.
- `emit_app_event` (`src/library/app_impl.rs`, near line 1552) uses `AppEvent::now`, so the event time is the time of the emit.
- `TagUpdateWriteReport::finished_at_us` holds the finish time of the write. `write_report` (`src/view_models/tag_update.rs`, near line 761) formats it.
- `LibraryViewModel::inbox_page` (`src/view_models/library.rs`, near line 3514) makes the Inbox items from `update_items`. `render_updates_section` (`src/ui/shells/library/inbox.rs`) renders each item with one button.

## Change

1. Sidebar. Remove the tag update report from the sidebar: the call of `tag_update::report` near line 5941 and `.children(tag_update_report)`. If `render_tag_update_report` then has no caller, delete it. Keep the button "Update n files".
2. Event words. In `src/view_models/tag_update.rs`, add `event_words(snapshot) -> Option<String>`. It gives the words of the last finished write, with no per-file line:
   - All written: "The app wrote tags to N files. The Inbox has the report." Use `files_text` for "1 file".
   - Some not written: add "It did not write M files." before "The Inbox has the report."
   - A write error or a scan error: the summary of `report`, then "The Inbox has the report."
   - Replace `failure_words` with `event_words` where the app emits the events near line 1455. Delete `failure_words` if it has no other caller.
3. Event time. Add `AppEvent::at(owner, words, at)` in `src/view_models/app_events.rs`. The tag write event uses `finished_at_us` of the write. A scan error or a write error with no finish time uses `AppEvent::now`.
4. Inbox item. In `src/view_models/inbox.rs`, add `InboxUpdateKind::TagWriteReport`. Its item holds the summary, the time label, the file lines with their `TagUpdateReportRole`, the button label "Dismiss" and the accessibility label "Dismiss the tag update report". `changes_stored_data()` is `false`.
   - `update_items` takes the report display as one more argument. It puts the report item after the tag update item.
   - The report item counts as one item in `update_count`.
5. Dismiss. `LibraryApp` keeps the `finished_at_us` of the dismissed report, or a counter of the dismissed write. The Inbox shows no report item for a dismissed write. A new write gives a new item. Dismiss sends nothing to the tag runtime.
6. Inbox shell. In `src/ui/shells/library/inbox.rs`, render the report item: the summary, the time, then one line for each file with the color role of `render_tag_update_report` (Written: `SecondaryLabel`, NotWritten: `WarningLabel`, Failed: `DangerLabel`).
   - Do not rely on color alone: the words of each line give the result.
   - The "Dismiss" button uses `ControlStyle::by_result(false)`. A click calls the dismiss of item 5.
7. Change these documents in the same change:
   - The status line and the report of this task file.
   - `docs/pending-human-checks.md`: a new section 52 with the visual criteria below.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| App event list | extend | src/view_models/app_events.rs | It gets `AppEvent::at` for the recorded finish time. |
| Tag update view model | extend | src/view_models/tag_update.rs | It gets `event_words`. `report` and `write_report` give the lines of the Inbox item. |
| Inbox view model | extend | src/view_models/inbox.rs | It gets the kind `TagWriteReport` and its item. |
| Inbox page projection | extend | src/view_models/library.rs | `inbox_page` gives the report display to `update_items`. |
| Inbox shell | extend | src/ui/shells/library/inbox.rs | It renders the report item and the Dismiss button. |
| Library app | extend | src/library/app_impl.rs | It removes the sidebar report, emits the event and keeps the dismissed write. |
| Tag update report shell | reuse | src/ui/shells/tag_update_confirmation.rs | Its color roles of the report lines move to the Inbox shell. Delete `render_tag_update_report` if no caller stays. |

## Mechanical Criteria

1. A view model test: `event_words` of a write with 72 written files gives "The app wrote tags to 72 files. The Inbox has the report."
2. A view model test: `event_words` of a write with 2 written files and 1 file in use gives the count of the file not written.
3. A view model test: `event_words` of a write error gives the error summary.
4. An app event test: `AppEvent::at` keeps the given time, and the status bar display shows that time.
5. An Inbox view model test: with a report display, `update_items` gives one `TagWriteReport` item with the file lines and the label "Dismiss". `update_count` counts it as one.
6. An Inbox view model test: with no report display, `update_items` gives no `TagWriteReport` item.
7. A Library test: after a dismiss, the Inbox page has no report item for that write. After a new write, it has the new item.
8. A guard of ADR 0119 Decision 1 in `tests/architecture_tests.rs`: the sidebar code in `src/library/app_impl.rs` does not call `tag_update::report`. The failure message names ADR 0119 and the fix.
9. The commit checks of AGENTS.md pass.

## Visual Criteria

These go in section 52 of [pending human checks](../pending-human-checks.md).

- V1: after "Update n files", the sidebar shows no report below "Check all feeds".
- V2: the status bar shows the event with the finish time of the write.
- V3: the Inbox, section Updates, shows the report with one line for each file. Light and Dark.
- V4: "Dismiss" removes the report. The Inbox count falls by one. No file changes.
- V5: Tab reaches "Dismiss", and Space or Enter activates it.

## Report - 2026-12-02

ChatGPT made the first change. The main session examined the diff and corrected these defects:

- The scan error event named an Inbox report that is not there. `scan_error_words` gives the scan error with no Inbox words.
- `event_words` read `scan_error` before `last_write`. ChatGPT also changed `src/runtime/tag_update.rs` to hide this. The main session removed the runtime change. `event_words` reads `write_error`, then `last_write`.
- `app_impl.rs` formatted the time and made the report. This is against renderer portability. `inbox::tag_write_report` makes the report in the view model.
- The report showed the time two times. The summary gives the finish time, thus the item has no second time line. This is different from change step 4.
- Criterion 7 had no test. `adr_0119_dismiss_hides_the_report_until_a_new_write` tests it.

Checks by the main session: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` are Green.

The main session walked V1 to V5 on Xvfb. Section 52 of `docs/pending-human-checks.md` gives the results and two open points. Space does not operate a focused button on the Inbox page. This fault is not from this task, because the older "Update 1 file" button has the same fault.

The operator check is open in section 52.
