# ADR 0124 Task 003: The Drag Preview Stays At The Pointer

## Status

Ready - 2026-12-11. It corrects defect 9 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

## Goal

The preview of a drag shows near the pointer, at each grab position in the row.

## Authority

[ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 6 owns the drag. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `35d976c`, read or seen on 2026-12-11 by the main session.

- The preview of a track drag was approximately 100 to 190 px to the left of the pointer. The distance increased when the drag started farther to the right in the row.
- GPUI (`gpui-pre` 0.3.1, `src/window.rs`) draws the preview at the pointer position minus the offset of the pointer in the drag source. This is correct for a preview that has the dimensions of the row. The preview of HitIt is a small label.
- `on_drag` gives this offset to its function. The three functions in `src/ui/composites/track_drag.rs` and the one in `src/ui/shells/playlist.rs` ignore it.
- A drag from a drag handle has a small offset, so the fault is small there.

## Change

1. Give the offset to `TrackDragPreview::build`. The preview moves its label by this offset, plus a small space from a token, so the pointer does not cover the text.
2. Use the same function for the four drags.
3. Documents in the same change: the status and the report of this file.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Drag preview | extend | src/ui/composites/track_drag.rs | It gets the offset of the pointer. |
| Playlist entry drag | extend | src/ui/shells/playlist.rs | It gives the offset to the preview. |

## Mechanical Criteria

1. A render test: for two grab positions in one row, the left edge of the label has the same distance from the pointer.
2. Each `on_drag` of a row uses `TrackDragPreview::build` with the offset.
3. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: drag a track row from its left side, its middle and its right side. Each time, the label stays near the pointer.
- V2: do it again with a playlist entry, a row of My playlists and a cue row.
- V3: do V1 in Light and Dark. The label does not cover the mark of the drop target.
