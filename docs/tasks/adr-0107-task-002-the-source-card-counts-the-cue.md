# ADR 0107 Task 002: The Source Card Counts The Cue

## Status

Implemented - 2026-12-11. Visual checks V1 and V2 remain open. It answers open point 1 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

Operator choice, 2026-12-11: when HitIt is the player, the Source card counts the tracks of the cue, not the full Library.

## Goal

With a cue of 2 tracks and a Library of 5 tracks, the Source card shows "2 tracks ready".

## Authority

[ADR 0107](../adr/0107-the-cards-hold-the-on-air-status.md) owns the status that the cards show. [ADR 0111](../adr/0111-show-instances-and-the-producer-switch.md) Decision 6 owns the player setting. [ADR 0106](../adr/0106-the-cue-changes-during-a-show.md) owns the cue. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `55472e8`, read on 2026-12-11 by the main session.

- `SourceReadinessDisplay::from_snapshot` (`src/view_models/show.rs`, near line 3444) counts `report.summary.ready` and `problem_count()` of the full report. The report holds each scanned Library track.
- `BroadcastReadinessReport::tracks` (`src/application/queries/broadcast.rs`, near line 36) holds `track_id` and `state` of each track.
- `track_ids` of the queue view model (`src/view_models/queue_now_playing.rs`, near line 469) gives the track of each cue entry. A text filter does not change it.
- `ShowPlayerFacts::player` gives `ShowPlayer::HitIt` or `ShowPlayer::Mixxx`. Mixxx does not use the cue of HitIt.

## Change

1. Readiness: add a function that gives a `BroadcastReadinessSummary` for a list of track ids. It reads the stored report and starts no new scan.
   - Each cue entry counts as one. A track that is two times in the cue counts as two.
   - A cue entry whose track is not in the report counts as not checked, and not as ready.
2. View model: with the player HitIt, the Source readiness comes from the cue. With the player Mixxx, it comes from the Library as today.
3. Words for the player HitIt:
   - All ready: "2 tracks ready", with the detail "Each track in the cue has payment routes."
   - Some not ready: "1 track not ready", with the present detail of the causes.
   - An empty cue: "No tracks in the cue". The state is `Empty`.
   - Some not checked: "1 track not checked". The state is not `Ready`.
4. The words for the player Mixxx name the Library, so the two counts are not confused: "5 Library tracks ready".
5. A change of the cue or of the player changes the count in place.
6. Documents in the same change: the status and the report of this file, and a section in [pending human checks](../pending-human-checks.md) with the visual criteria.

## Open Points

1. The action of the card opens the list of Library tracks that are not ready. With the player HitIt, the list can hold tracks that are not in the cue. This task does not change the list. The implementer reports what the list shows.
2. Operator choice, 2026-12-11: use the recommended words of steps 3 and 4.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Readiness report | extend | src/application/queries/broadcast.rs | It gets the summary for a list of track ids. |
| Source readiness display | extend | src/view_models/show.rs | It selects the cue or the Library. |
| Cue entries | reuse | src/view_models/queue_now_playing.rs | `track_ids` gives the cue with no filter. |
| Player setting | reuse | src/view_models/show.rs | `ShowPlayerFacts::player` gives the player. |

## Mechanical Criteria

1. A view model test: a Library of 5 ready tracks and a cue of 2 of them gives "2 tracks ready" for the player HitIt.
2. A view model test: the same facts give "5 Library tracks ready" for the player Mixxx.
3. A view model test: a Library track that is not ready and not in the cue does not change the HitIt count.
4. A view model test: one track that is two times in the cue counts as two.
5. A view model test: an empty cue gives the state `Empty`, and a cue track that is not in the report does not give the state `Ready`.
6. A view model test: a text filter on the cue does not change the count.
7. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: put 2 tracks of a larger Library in the cue. The Source card shows 2 tracks. Add one more. The count changes in place.
- V2: set the player to Mixxx. The card names the Library tracks.

## Implementation Report

The readiness report gives a summary for the requested track IDs without a new scan.
Each cue entry counts as one track.
Two entries for the same track count as two tracks.
An entry missing from the report counts as not checked.

The Source readiness display selects the cue for HitIt and the Library for Mixxx.
The Show projection supplies the current player and rebuilds the card count.
The existing cue and player changes rebuild this projection without navigation.
The cue text filter does not change the count.
The display uses the recommended words of steps 3 and 4.

The report and display extend the components in the table above.
The display uses the existing cue IDs and selected player.
No new component was necessary.

The Open control opens the Library readiness list in the Inbox.
That list can include tracks that are not in the cue.
An unchecked cue entry can be missing from that list.

The focused tests cover the player counts, duplicate entries, empty cue, unchecked entries, and filtered cue.
They also cover problems with tracks that are not in the cue.
Mechanical checks:

| Command | Result |
|---|---|
| `cargo fmt --check` | Green |
| `cargo clippy --all-targets -- -D warnings` | Green |
| `cargo test --lib view_models::show::tests` | Green: 114 tests |
| `cargo test --lib application::queries::broadcast::tests` | Green: 12 tests |
| `cargo test --test architecture_tests` | Green: 426 tests |
| `cargo build --bin hitit` | Green |

Visual checks V1 and V2 remain open in section 70 of [pending human checks](../pending-human-checks.md).

## Operator Visual Check

Requirements: a desktop session, a stopped Show, and a configured Source host.
The check needs a Library with five or more tracks with payment routes.
Keep the initial cue in a playlist before this check.
The check needs no broadcast or Studio connection.

1. In the HitIt directory, run `cargo build --bin hitit`.
2. Start `target/debug/hitit` in the desktop session.
3. Record the selected player and the initial cue playlist.
4. Make a test playlist with two Library tracks that have payment routes.
5. Use "Load into Show cue" on the test playlist.
6. Select HitIt as the player.
7. For V1, examine the Source card. It must show "2 tracks ready".
8. Open the Source panel. Its text must say "Each track in the cue has payment routes."
9. Add a third track with payment routes to the test playlist and use "Load into Show cue" again.
10. Examine the Source card without leaving Show. It must show "3 tracks ready".
11. For V2, select Mixxx as the player.
12. The card must name the full Library count, such as "5 Library tracks ready".
13. A stale count, a cue count for Mixxx, or a Library count for HitIt is incorrect.
14. Use "Load into Show cue" on the initial cue playlist.
15. Select the initial player again.
16. Remove the test playlist and close HitIt.
