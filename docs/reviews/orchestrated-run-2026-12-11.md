# Orchestrated Run - 2026-12-11

Status: record of a run. This record closes no gate. Each visual gate stays open until a person walks it.

## Scope

The run does the Ready fix tasks of the [agent walk of 2026-12-11](agent-walk-2026-12-11.md):

1. [ADR 0116 task 001](../tasks/adr-0116-task-001-a-failed-download-names-its-cause.md)
2. [ADR 0116 task 007](../tasks/adr-0116-task-007-a-release-download-takes-the-present-rss.md)
3. [ADR 0116 task 002](../tasks/adr-0116-task-002-an-http-error-shows-no-page-source.md)
4. [ADR 0116 task 003](../tasks/adr-0116-task-003-a-group-keeps-the-name-of-its-feed.md)
5. [ADR 0116 task 004](../tasks/adr-0116-task-004-a-sort-change-starts-at-the-top.md)
6. [ADR 0116 task 005](../tasks/adr-0116-task-005-the-sidebar-marks-the-list-of-the-page.md)
7. [ADR 0116 task 006](../tasks/adr-0116-task-006-each-submitted-search-keeps-its-page.md)
8. [ADR 0124 task 002](../tasks/adr-0124-task-002-an-animated-cover-moves-in-the-page-header.md)
9. [ADR 0124 task 003](../tasks/adr-0124-task-003-the-drag-preview-stays-at-the-pointer.md)
10. [ADR 0063 task 006](../tasks/adr-0063-task-006-show-cards-readable-beside-the-panel.md)
11. [ADR 0107 task 002](../tasks/adr-0107-task-002-the-source-card-counts-the-cue.md)

## Method

- ChatGPT does each task with `/etc/aiwrap-gpt do`. Only one run changes the checkout at a time, because the runs share
  one build folder.
- Tasks 001 and 007 change `src/subscribe_service.rs`, so task 007 comes after task 001. Tasks 005 and 006 change
  `src/view_models/workspace/nav.rs`. Tasks 063-006 and 107-002 change `src/view_models/show.rs`.
- The main session reads each diff, runs the checks and makes one commit for each task.
- The visual checks come at the end of the run, in one Xvfb walk.

## Decision Log

- The main session asked the operator no question at the start. Two open points use the recommendation of their task
  file: the panel placement of ADR 0063 task 006 and the words of ADR 0107 task 002. They stay open for the operator.

## Task Results

| Task | Model | Commit | Result |
| --- | --- | --- | --- |
| ADR 0116 task 001 | gpt-6.1-sol medium | 08ad89f | Green. The main session corrected the feed title and an ADR 0056 guard failure. |
| ADR 0116 task 007 | gpt-6.1-sol medium, review gpt-6-astra high | 7adc006 | Green. Astra found five defects, and Sol corrected them. The main session gave the feed routes to an RSS row with no MusicIndex track. |
| ADR 0116 task 002 | gpt-6.1-terra medium | 8d37919 | Green. The main session ran the full `cargo test`. |
| ADR 0116 task 003 | gpt-6.1-terra medium | 7df6c25 | Green with no main session change. |
| ADR 0116 task 004 | gpt-6.1-terra medium | 1be95f9 | Green. The main session kept the scroll request on an empty list and removed a `px` literal. |
| ADR 0116 task 005 | gpt-6.1-sol medium | f59079c | Green with no main session change. |
| ADR 0116 task 006 | gpt-6.1-sol medium | 56f374d | Green with no main session change to the code. |
| ADR 0124 task 002 | gpt-6.1-sol medium | c5a15dc | Green. The main session removed a wrong sentence that said the operator asked for no app run. |
| ADR 0124 task 003 | gpt-6.1-terra medium | c2f6155 | Green with no main session change. |
| ADR 0063 task 006 | gpt-6.1-sol medium | a93c2e1 | Green. The main session wrote the ADR 0063 sentence for the panel position and added the failure message of the new guard. |
| ADR 0107 task 002 | gpt-6.1-sol medium | see git log | Green with no main session change. |
