# ADR 0119: The Tag Write Report Goes To The Status Bar And The Inbox

## Status

Accepted - 2026-12-01. The operator chose the status bar and the Inbox on 2026-12-01.

- Bar: crosses modules, and an agent can make the opposite choice by mistake. The rule moves one report out of the sidebar. The report goes to the status bar of ADR 0101 Decision 7 and to the Inbox of ADR 0116 Decision 2. Without this record, an agent can read musicindex ADR 0026 R-NOTICE-1 item 1 and keep the report in the sidebar.
- Changes: [ADR 0116](archive/0116-the-music-shell-pages-lists-and-search.md) Decision 2. The Inbox also holds the report of the last tag write until the operator dismisses it.
- Changes: [ADR 0101](archive/0101-the-design-language-follows-the-shared-rules.md) Decision 7. The app event list also holds each tag write that ends, not only a tag write that fails. [ADR 0124](0124-the-design-language-follows-the-shared-rules.md) Decision 7 restates this change since 2026-12-08.
- Applies: musicindex ADR 0026 R-NOTICE-1 items 2 and 3, as ADR 0101 Decision 7 cites them.

## Context

- On 2026-12-01 the operator confirmed "Update 72 files". After the write, the sidebar showed the report below "Check all feeds": one summary line and one line for each file. The report had 73 lines and no control to dismiss it. It stayed until the next tag scan or write.
- `render_tag_update_report` (`src/ui/shells/tag_update_confirmation.rs`) renders the report in the sidebar (`src/library/app_impl.rs`). `report` and `write_report` (`src/view_models/tag_update.rs`) give its words. The same place shows a scan error, a write error and a request that the runtime refused.
- The runtime keeps the last write in `TagUpdateSnapshot::last_write` (`src/runtime/tag_update.rs`). It is not stored in the database, so it goes when the app closes.
- The status bar of ADR 0101 Decision 7 shows the latest event of the app event list (`src/view_models/app_events.rs`). The list has the owner `TagWrite`, for a tag write that fails.
- The Inbox (ADR 0116 Decision 2, `src/view_models/inbox.rs`) has the sections Tracks, Updates and Setup. Updates has an item for the files with tags that differ from the stored metadata.
- The confirm dialog closes when the write starts. The sidebar button "Update n files" is absent when no file differs (ADR 0076 Decision 8). After a full write, no control of the action stays on the screen.

## Decision

### 1. The sidebar shows no tag update report

1. The sidebar shows no report of a tag scan or a tag write. This includes a scan error, a write error and a request that the runtime refused.
2. The button "Update n files" stays in the sidebar while a file differs (ADR 0076 Decision 8).
3. The feed check result below "Check all feeds" does not change. This ADR does not move it.

### 2. The status bar shows one event for each tag write

1. When a tag write ends, the app records one event with the owner `TagWrite` in the app event list. A write that succeeds also records an event.
2. The event has the summary words of the report, with no per-file line. The time of the event is the recorded finish time of the write, not the time of the render.
3. The words name the result and the place of the full report. Example: "The app wrote tags to 72 files. The Inbox has the report." When some files are not written, the words give their count.
4. A scan error, a write error and a refused request also record one event, with the words of the report.

### 3. The Inbox holds the full report until the operator dismisses it

1. The Updates section of the Inbox has one item for the last tag write report. It shows the summary, the recorded finish time and one line for each file, with the roles Written, Not written and Failed.
2. The item has a "Dismiss" button. "Dismiss" removes the item. It does not change a file, a skip or the stored metadata.
3. A new tag write replaces the item. The Inbox holds one tag write report at most.
4. The item counts as one item in the Inbox count of the sidebar.
5. The report lives for the app session, as `last_write` does. The app does not store it in the database.

## Invariants

- The sidebar holds no tag update report.
- Each finished tag write gives one event in the app event list.
- "Dismiss" writes no file and changes no stored data.
- The status bar event does not go away on a timer. A newer event replaces it (musicindex ADR 0026 R-NOTICE-1 item 3).

## Alternatives

- **A short line in the sidebar with "Dismiss", and the Inbox only for files not written.** It obeys ADR 0116 Decision 2 with no change. The operator chose the status bar and the Inbox.
- **The full report in the Inbox, and nothing in the status bar.** The operator gets no sign that the write ended unless the Inbox is open.
- **The status bar only.** The status bar shows one event. It cannot show a report of 72 lines.

## Open Points

- musicindex ADR 0026 R-NOTICE-1 item 1 says that the result of an action shows where the action was. This ADR reads it so: the place of the tag write is the confirm dialog, and the dialog closes when the write starts. Thus the result has no place of its own, and item 2 applies. Resolved 2026-12-01: the orchestrator accepts the reading.

## Tasks

- [Task 001](../tasks/adr-0119-task-001-tag-write-report-in-status-bar-and-inbox.md): the event, the Inbox item and the removal of the sidebar report.

## Verification

Mechanical, each at the view model layer:

- The sidebar projection exposes no tag update report.
- A finished write records one `TagWrite` event with the finish time of the write.
- The Inbox view model exposes one report item with the file lines and a Dismiss action. A second write replaces it.
- Dismiss removes the item and leaves the snapshot files and skips unchanged.

Visual, for a person:

- After a write, the status bar shows the event, and the sidebar shows no report.
- The Inbox shows the report item with its lines, in Light and Dark. "Dismiss" removes it.
