# ADR 0116 Task 007: A Release Download Takes The Present RSS

## Status

Implemented - 2026-12-11. Operator visual check V1 remains open. It answers open point 1 of [ADR 0116 task 001](adr-0116-task-001-a-failed-download-names-its-cause.md).

Operator choice, 2026-12-11: a download takes the tracks of the present RSS. This applies when the MusicIndex copy of a feed is older than the RSS.

## Goal

A download of a release gets the items of the RSS document that it reads, also when MusicIndex lists an older item GUID.

## Authority

[ADR 0075](../adr/0075-metadata-ownership-and-completeness.md) Decision I: RSS is the source, and MusicIndex is a cache of RSS. [ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decision 14 owns the download queue. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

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

## Implementation Report - 2026-12-11

The release download uses the items of the fetched RSS document, in document sequence.
The download excludes stored rows of earlier documents.
The release uses the existing materialization and retains each RSS row for conversion recovery.
It does not fetch RSS again for each item.

A MusicIndex track adds facts only after a GUID or enclosure URL match with an item in the fetched RSS document.
The download uses the RSS identity and enclosure.
An unmatched MusicIndex track adds one to the skipped count.
The stderr report names that track through `MissingRssTrack`.
The queue reports success when the fetched RSS items download.

A single with no match uses the only RSS item when the document has one item.
A document with two or more items gives `MissingRssTrack` when the GUID and enclosure URL do not match.
The error names the requested track and host. No file is made.
`ReleaseDownloadError` and `MediaHttpError` keep their typed causes.

The tests reproduced the release and single errors before the service change.
The release test also stores an earlier RSS item and proves that its file is not downloaded.
The existing missing-track test checks the two-item refusal, the empty Library, and no music folder.

Base component search: examined `src/subscribe_service.rs`, `src/db.rs`, `src/rss/subscribe.rs`, and `src/subscribe_service/materialization.rs`.
Also examined `~/build/musicindex-lib/feed` and `~/build/musicindex-lib/fetch/src/download.rs`.
The release download and track match were extended. No new base component was made.
The existing RSS parser and track lookup were reused.

The earlier release matcher also used track number with title, then position with equal list lengths.
Those matches were removed because they can associate different items.

Deviation: the report of an unmatched MusicIndex track stays on stderr, with the skipped count in the outcome.
The queue does not show that track after the release download succeeds.
This preserves the partial-success behavior recorded by task 001.
No layout or presentation code changed. No operator files were written in `/tmp`.

### Review Corrections - 2026-12-11

The independent review is `/home/citizen/.local/share/aiwrap/codex/aiwrap-gpt/runs/20261211T204748Z-7.txt`.
This change corrects its five findings.

1. The release and single download paths keep MusicIndex payment routes for a matched track.
   Hydrated track routes take precedence, then request track routes, then feed routes through `track_with_feed_defaults`.
   The download context keeps the RSS identity and enclosure.
   The stored RSS route takes precedence during materialization.
   The test `adr_0116_task_007_matched_downloads_keep_payment_route_defaults` checks each path, stored routes, and file frames.
2. The RSS parser records the total item count. This count includes items without a GUID.
   The single fallback requires a total of one document item.
   The test `adr_0116_task_007_single_counts_items_without_a_guid` checks refusal with one GUID and one item without a GUID.
3. The release collector processes each stored GUID one time, in document sequence.
   The test `adr_0116_task_007_release_processes_duplicate_guids_once` checks the first download and a repeat with an existing file.
   Each run counts one download and no skips.
4. A release with no usable RSS item fails when MusicIndex lists tracks.
   The service clears the feed subscription.
   The test `adr_0116_task_007_release_without_usable_items_clears_subscription` checks empty RSS and RSS items without GUIDs.
5. The release stderr skip line gives the missing track title and GUID before the `MissingRssTrack` text.
   The shared error keeps the feed title from the main-session change.
   The test `adr_0116_task_007_release_skip_line_names_the_missing_track` checks the complete line and the existing error words.

The corrections extend the existing RSS parser and release collector.
They use `track_with_feed_defaults`, route storage, materialization, and the local HTTP fixture.
No new base component was made.
No commit was made. The `.git` folder was not changed.
V1 remains open.

Main session review, 2026-12-11: an RSS row with no MusicIndex track, and the fallback to the only item, also get the feed routes through `track_with_feed_defaults`. The full `cargo test` run is Green.

## Verification

Green: 71 focused tests, 10 conversion recovery tests, and all 422 architecture tests.
Formatting, strict clippy, `cargo check`, and the normal desktop build were Green.
The full unit suite was not run. The focused tests and complete architecture suite were run as requested.

The shared STE checker examined the changed documents and added comments.
Its findings include existing prose and technical terms such as single, base component, progress item, and failure.
Confirmed defects in the added text were corrected. Unrelated prose was not changed.
The base component guard and the whitespace check were Green.

```bash
cargo test --lib -- subscribe_service::tests remote_media::tests track_compare::tests library::download_queue adr_0116_task_001
cargo test --test architecture_tests
cargo test --lib application::conversion_recovery::tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo check
cargo build --bin hitit
```

The agent inspected startup screenshots on Xvfb :77 with openbox and scratch XDG folders.
The first run stopped at music folder setup. The next run used a scratch music folder.
Startup checks continued when the agent captured the screenshot. The agent could not check the download.

The screenshots are in `target/agent-checks/adr-0116-task-007/`.
This check does not close V1.

### Review Correction Verification

Green: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and all 422 architecture tests.
Green: `cargo test --lib subscribe_service`, with 40 tests and no failures.
The architecture command was `cargo test --test architecture_tests`.
Green: `cargo build --bin hitit` after the tests.
The added code comments pass the configured STE checks.
The document checker reports existing prose and technical terms. Confirmed defects in the added prose were corrected.
The base component guard and whitespace check are Green.

## Operator visual check

V1 remains open. This check needs a desktop session and a release with older item GUIDs in its MusicIndex copy.
It also needs network access to MusicIndex, the RSS host, and the audio host.
A live example is not guaranteed.

1. From `~/build/HitIt`, run `cargo build --bin hitit`.
2. Start `env -u WAYLAND_DISPLAY target/debug/hitit` in a desktop terminal.
3. Open the release with the older MusicIndex copy. Push its download button.
4. Examine the Library and the progress item after the download.
   The Library must contain the fetched RSS tracks. The progress item must show no failure.
   A missing RSS track or a failure for an older GUID is incorrect.
5. If this check added an unwanted release, remove it through HitIt.
   Removal moves its audio to the audio cache as specified by ADR 0100.
6. Close HitIt.
