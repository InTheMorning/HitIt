# ADR 0116 Task 004: A Sort Change Starts At The Top

## Status

Ready - 2026-12-11. It corrects defect 6 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

## Goal

After a sort change, a Music list shows its first row.

## Authority

[ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decision 5 owns the sorts. Section 12, packet 1 of the [pending human checks](../pending-human-checks.md) gives the expected result: "Oldest" starts at the oldest release. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `35d976c`, read or seen on 2026-12-11 by the main session.

- On Releases, "In Library", with the list at its top, "Newest" to "A to Z" shows "Jimmy V" first and not "Aged Friends & Old Whiskey". A change to "Oldest" shows the end of the list. It occurred again when the walk did the steps again.
- `MusicColumnList::sync` (`src/ui/composites/music_column_scroll.rs`) changes the list with `ListState::splice`, so the row at the top of the view stays there. This is correct when rows come or go. It is not correct when the sort changes, because that row moves to a different position.
- Public playlists and Artists, "In Library", showed their first row after a sort change. On Artists, the first heading is the same in each sort. Inference: Public playlists is empty while its new rows load.
- `set_list_sort` (`src/library/music_scopes.rs`) changes the sort of each list page.

## Change

1. Give `MusicColumnList` a function that scrolls to the first item after the next `sync`.
2. `set_list_sort` uses it for each list page that has a `MusicColumnList`. A change of the sort direction is also a sort change.
3. The tiles view and the other lists with a sort menu start at the top too. Find each of them, and give the result in the report.
4. A download, a removal or "Load more" keeps the row at the top of the view, as today. Back also restores the position, as today.
5. Documents in the same change: the status and the report of this file, and the line of packet 1 in section 12 of the pending human checks.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Virtual Music list | extend | src/ui/composites/music_column_scroll.rs | It gets the scroll to the first item. |
| List sort | extend | src/library/music_scopes.rs | `set_list_sort` asks for the scroll. |

## Mechanical Criteria

1. A test on `MusicColumnList`: the order of the ids changes after the request, and the first visible item is item 0.
2. A test on `MusicColumnList`: rows come in before the first visible row with no request, and the same row stays at the top of the view.
3. A test: `set_list_sort` with a new sort makes the request, and with the same sort it does not.
4. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: on Releases, "In Library", change Newest to A to Z, then to Oldest, then to Z to A. Each change shows the first row of the new sort. Do it again after a scroll to the middle of the list, and with Tiles.
