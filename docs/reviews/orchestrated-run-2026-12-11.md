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
| ADR 0107 task 002 | gpt-6.1-sol medium | c62b824 | Green with no main session change. |

## Agent Walk At The End Of The Run

The agents walked the checks on Xvfb with the debug binary of c62b824 and scratch XDG folders. A ChatGPT walker
(gpt-6.1-terra high) did walk A and part of walk B. The main session examined each result in the table and walked the
remaining rows itself. These are agent results. They close no gate.

| Check | Agent result | Notes |
| --- | --- | --- |
| ADR 0116 task 001 V1 | Pass | The error names HTTP 403 from the host, and the release goes out of the Library. |
| ADR 0116 task 002 V1 | Pass | HTTP 503 shows "Try again" and no HTML. |
| ADR 0116 task 003 V1 | Pass | The group "zaza" keeps its feed title after a download. |
| ADR 0116 task 004 V1 | Pass | Releases "All", because the scratch Library has one release. After a scroll, each change to A to Z, Oldest and Z to A starts at the first row, in Rows and in Tiles. |
| ADR 0116 task 005 V1 and V3 | Pass | |
| ADR 0116 task 005 V2 and V4 | Pass | The list opens during the hold. Walk One shows no drop mark. After the drop, Walk Two has 1 track, and Walk One keeps 12. |
| ADR 0116 task 006 V1 and V2 | Pass | |
| ADR 0116 task 007 V1 | Not walked | The check needs a release that has a MusicIndex copy older than its RSS. |
| ADR 0124 task 002 V1 and V2 | Pass, with a note | The cover of "18 Sundays" is a GIF with 6 frames, and the differences between its frames are only small grain. The screenshots show the same small differences. A cover with large movement gives a better check. |
| ADR 0124 task 002 V3 | Not walked | The scratch session has no desktop settings portal, so reduced motion cannot be set. |
| ADR 0124 task 003 V1 | Pass in Dark | A release track row, from its left side, its middle and its right side. The label starts about 8 px right of and below the pointer each time. |
| ADR 0124 task 003 V2 | Not complete | A playlist entry passes. The handle is the only point that starts the drag of an entry, and a press in the middle of the entry opens the track page. A My playlists row and a cue row are not walked. |
| ADR 0124 task 003 V3 | Not walked | Light is not walked. |
| ADR 0063 task 006 V1 | Pass in Dark and Light | At 390 px, the panel is below the cards. The card area shows one card at a time, and each area scrolls alone. |
| ADR 0063 task 006 V2 | Pass in Dark and Light | At 940, 1120 and 1440 px, the long Live Metadata line ends with an ellipsis after text. Light is walked at 940 and 1440 px. |
| ADR 0063 task 006 V3 | Pass in Dark and Light | The cards keep the order Source, Live Metadata, Stream, and the transport stays visible. |
| ADR 0107 task 002 V1 and V2 | Not walked | The check needs Library tracks with payment routes and a player change. |

## Observations For The Operator

- In Light, two clicks on "Close show side panel" had no effect. A third click, after the pointer stayed on the control
  for 1 s, closed the panel. In Dark the first click closed it. The cause is not known. It can be the timing of the
  walk.
- A partial release download does not show the failed tracks in the queue. Only standard error names them.
- When MusicIndex has a track that the RSS does not have, only standard error names it.
