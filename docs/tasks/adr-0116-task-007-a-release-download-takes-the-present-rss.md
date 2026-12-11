# ADR 0116 Task 007: A Release Download Takes The Present RSS

## Status

Ready - 2026-12-11. It answers open point 1 of [ADR 0116 task 001](adr-0116-task-001-a-failed-download-names-its-cause.md).

Operator choice, 2026-12-11: a download takes the tracks of the present RSS. This applies when the MusicIndex copy of a feed is older than the RSS.

## Goal

A download of a release gets the items of the RSS document that it reads, also when MusicIndex lists an older item GUID.

## Authority

[ADR 0075](../adr/0075-metadata-ownership-and-completeness.md) Decision I: RSS is the source, and MusicIndex is a cache of RSS. [ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decision 14 owns the download queue. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `9fe13d0`, read on 2026-12-11 by the main session.

- ADR 0116 task 001 records the failed download: MusicIndex gave one item GUID, the RSS had a different one, and the log had "RSS did not identify the requested track". The release was a single of a window group.
- `subscribe_feed_retaining_observed` (`src/subscribe_service.rs`) reads the RSS and stores it. Then it walks the track list of the MusicIndex feed, not the stored RSS rows.
- `local_track_for_feed_download` finds the RSS row by GUID, enclosure URL, number and title, and then by position when the two lists have the same length.
- `subscribe_track_from_search_internal` finds the row with `db::find_track_id`, by GUID and then by enclosure URL. It has no other match, so it fails when the GUID changed and MusicIndex gives no enclosure URL.
- The main session did not prove which of the two paths ran in the walk. Find it first, with a test.

## Change

1. Reproduce the failure in a test, for a release download and for a single. Use a local RSS document whose item GUID is different from the MusicIndex track GUID.
2. A release download walks the items of the stored RSS document. A MusicIndex track adds its facts only when it matches an RSS item.
3. A single download with no GUID match takes the RSS item when the feed has one item. Otherwise it fails with the words of ADR 0116 task 001.
4. A MusicIndex track with no RSS item is not downloaded. The report of the download names it.
5. Documents in the same change: the status and the report of this file, and the open point of ADR 0116 task 001.

## Open Points

1. A feed with more than one item and a changed GUID gives no safe match. Step 3 does not guess. The implementer reports any other match that it finds in the code.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Release download | extend | src/subscribe_service.rs | It walks the RSS items. |
| Track match | extend | src/subscribe_service.rs | `local_track_for_feed_download` gives the RSS row. |
| Track lookup | reuse | src/db.rs | `find_track_id` finds a stored row. |

## Mechanical Criteria

1. A test: a release of 2 RSS items, where MusicIndex lists an older GUID for one item, downloads 2 tracks.
2. A test: a single with a changed GUID downloads the item of the RSS.
3. A test: in a feed of 2 items, neither GUID matches, and MusicIndex gives no enclosure URL. The download gets no file for the unmatched track, and the error names it.
4. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: download a release whose MusicIndex copy is older than the RSS. The release comes into the Library, and the progress item shows no failure. A person finds such a release only by chance, so this check stays open until one shows.
