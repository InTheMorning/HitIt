# ADR 0116 Task 001: A Failed Download Names Its Cause

## Status

Ready - 2026-12-11. It corrects defect 4 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md), which is check V3 of [ADR 0084 task 039](adr-0084-task-039-download-queue-host-limit.md).

Operator choice, 2026-12-11: the defect gets a fix task.

## Goal

The failure line of a download names the host, the HTTP status and what the app did. It does not show "feed command failed".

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
- The cause of the failed download in the walk is not known.

## Change

1. Media error: `src/remote_media.rs` returns a typed error for an HTTP status that is not a success. It holds the host and the status, and its text names the host and not the full URL.
2. Release download: `src/subscribe_service.rs` keeps the track errors. When no track succeeded, the returned error holds the first cause and the number of tracks. Example: "media.example.org sent HTTP 403 (Forbidden). The app got none of the 3 tracks and removed the release from the Library."
   - For tracks with different causes, the text gives the first cause and the number of the other failures.
   - An error with no HTTP status, for example a full disk or a tag write error, gives its own words.
3. Prefix: the download queue gets the words of `command_error_detail`, so no failure line has a "command failed" prefix. Find each path that makes a `DownloadOutcome::Failed`, and use one function for all of them.
4. A release that gets a part of its tracks stays as it is today. If no text tells the user which tracks failed, record it as an open point in the report. Do not change it here.
5. Keep the `eprintln!` line of each track.
6. Documents in the same change: the status and the report of this file, and the V3 line of section 8 in [pending human checks](../pending-human-checks.md).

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
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: make a download fail with HTTP 403. The progress item and the status bar event name the item, the host, the status and what the app did.
