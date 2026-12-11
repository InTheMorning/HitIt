# ADR 0116 Task 001: A Failed Download Names Its Cause

## Status

Ready - 2026-12-11. It corrects defect 4 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md), which is check V3 of [ADR 0084 task 039](adr-0084-task-039-download-queue-host-limit.md).

Operator choice, 2026-12-11: the defect gets a fix task.

## Goal

The failure line of a download names the cause and what the app did. For an HTTP error, the cause is the host and the HTTP status. It does not show "feed command failed".

## Authority

[ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decision 14 owns the download queue and its failure list. Check V3 of ADR 0084 task 039 gives the content of the line. `AGENTS.md` §Working Rules, "Write reports for the operator", applies to the words. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `55472e8`, read on 2026-12-11 by the main session.

- `src/subscribe_service.rs`, near line 283: the download of a release writes each track error to stderr only (`eprintln!`). Near line 291, when no track succeeded, it returns "Downloaded feed had N tracks but none could be downloaded/tagged; reverted download". The cause is lost at this point.
- `src/remote_media.rs`, near line 71: a refused media request gives "download WHAT URL failed with HTTP STATUS" as text. The error has no type.
- `download_failed` (`src/application/ports/download_manager.rs`, near line 297) keeps a type for HTTP 429 of the RSS host. Each other error becomes text.
- `CommandError::fmt` (`src/application/errors/command.rs`, near line 188) adds "feed command failed:". `command_error_detail` (`src/library/app_impl.rs`, line 223) gives the message with no prefix.
- `DownloadFailure::words` (`src/view_models/download_progress.rs`, near line 244) makes "The app could not download LABEL: ERROR".
- The failed download of the walk had no HTTP error. The log of the app has "skip The Path: RSS did not identify the requested track; no file was materialized". That text comes from `subscribe_track_from_search_internal` in `src/subscribe_service.rs`.
- The cause: MusicIndex gave the track GUID `1c61b31b-ed12-55cb-8447-07bb3e0d6243`, and the RSS feed has the item GUID `6d034fed-e5ba-5824-9383-d92ae79ba650`. MusicIndex read the feed on 2026-12-06 at 13:48 UTC, and the RSS has a `lastBuildDate` of 2026-12-07 at 07:54 UTC. MusicIndex thus held an older copy. Inference: the artist replaced the item. In 10 other Wavlake feeds, all the GUIDs agreed.
- `db::find_track_id` (`src/db.rs`, near line 848) looks for the item GUID and then for the enclosure URL. The MusicIndex track of this feed had no enclosure URL.

## Change

1. Media error: `src/remote_media.rs` returns a typed error for an HTTP status that is not a success. It holds the host and the status, and its text names the host and not the full URL.
2. Release download: `src/subscribe_service.rs` keeps the track errors. When no track succeeded, the returned error holds the first cause and the number of tracks. Example: "media.example.org sent HTTP 403 (Forbidden). The app got none of the 3 tracks and removed the release from the Library."
   - For tracks with different causes, the text gives the first cause and the number of the other failures.
   - A track that the RSS feed does not hold has its own typed error and its own words. Example: "The feed of The Path at wavlake.com no longer holds this track. MusicIndex has an older copy of the feed. The app removed the release from the Library."
   - Another error with no HTTP status, for example a full disk or a tag write error, gives its own words.
3. Prefix: the download queue gets the words of `command_error_detail`, so no failure line has a "command failed" prefix. Find each path that makes a `DownloadOutcome::Failed`, and use one function for all of them.
4. A release that gets a part of its tracks stays as it is today. If no text tells the user which tracks failed, record it as an open point in the report. Do not change it here.
5. Keep the `eprintln!` line of each track.
6. Documents in the same change: the status and the report of this file, and the V3 line of section 8 in [pending human checks](../pending-human-checks.md).

## Open Points

1. A release download gets the tracks that MusicIndex lists. Must it get the tracks that the RSS feed holds now? RSS is the source, and MusicIndex is a cache of it (ADR 0075 Decision I). Recommendation: yes, in a separate task. This task changes only the words.
   Answer, 2026-12-11: yes. [ADR 0116 task 007](adr-0116-task-007-a-release-download-takes-the-present-rss.md) owns the change.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Media download | extend | src/remote_media.rs | It gets a typed HTTP status error. |
| Release download | extend | src/subscribe_service.rs | It keeps the cause of the track failures. |
| Error text | reuse | src/library/app_impl.rs | `command_error_detail` gives the words with no prefix. |
| Failure line | reuse | src/view_models/download_progress.rs | `DownloadFailure::words` makes the line. |
| Host words | reuse | src/application/errors/command.rs | `HostThrottled` has the form "HOST sent HTTP 429 (Too Many Requests)". |

## Mechanical Criteria

1. A test with a local HTTP server that sends 403 for the audio file: the error of the release download holds the host and "HTTP 403".
2. A test: a release of 3 tracks with the causes 403, 403 and 500 gives the first cause and the number of the other failures.
3. A test: the failure words of the queue for a `CommandError::Feed` do not contain "command failed".
4. A test: after the failure, the release is not in the Library.
5. A test with a feed document whose item GUID is different from the track GUID: the error says that the feed no longer holds the track, and it names the host.
6. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: make a download fail with HTTP 403. The progress item and the status bar event name the item, the host, the status and what the app did.
