# ADR 0116 Task 003: A Group Keeps The Name Of Its Feed

## Status

Implemented - 2026-12-11. Visual check V1 remains open. It corrects open point 2 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

## Goal

The title of a singles group and of a window group does not change when one of its singles comes into the Library.

## Authority

[ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decision 9.3 gives the title: "The artist name of the key." Decision 8 gives the same for a singles group, and its key is the artist identity of Decision 10. The key of an artist feed is its GUID. The name of that key is thus the title of the feed. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `35d976c`, read on 2026-12-11 by the main session.

- The walk showed "zaza · 2 singles", then "Zazawowow · 2 singles" after the download of one single. The group and its key did not change.
- Window group: `row_window_facts` (`src/view_models/window_groups.rs`, near line 751) sets `library_title` to the artist name of the Library release. That name comes before the title of the named feed.
- Singles group: `src/view_models/singles_group.rs`, near lines 358 and 606, takes `display_artist` from the newest Library single. `index_group_label` (near line 626) gives the title of the named feed, and it is used only when the group has no Library single. The same fault is thus in the singles group. This part is from the code, not from the screen.
- `AlbumNode::named_feeds` (`src/view_models/library.rs`) holds the GUID and the title of each named feed. The title can be empty.
- In the copy of the operator database, the title is empty for the feeds of Elijah Lied, Jimmy V and Strange Love. For each other feed, the title and the artist name agree. The fallback of step 1 is thus necessary, and no group title of that Library changes.

## Change

1. Add one function that gives the title of a group from its key, its named feeds and a fallback name:
   - A key with a feed GUID gives the title of the named feed with that GUID.
   - If that title is empty or absent, the function gives the artist name of the release.
   - A name key gives the artist name of the release.
2. Use this function for a Library release and for an Index release, in the window groups and in the singles groups. Delete the code that it replaces.
3. If the members of a group disagree, the first member in the sort of the group that has a feed title gives the title. If none has one, the first member gives the artist name.
4. Documents in the same change: the status and the report of this file, and a section in [pending human checks](../pending-human-checks.md) with the visual criterion.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Named feeds | extend | src/view_models/named_feeds.rs | It gets the function of step 1. |
| Window groups | extend | src/view_models/window_groups.rs | `row_window_facts` uses the function. |
| Singles groups | extend | src/view_models/singles_group.rs | `display_artist` uses the function. |

## Mechanical Criteria

1. A view model test: a window group of two Index singles that name the feed "zaza" has the title "zaza". After one single becomes a Library release with the artist "Zazawowow", the title stays "zaza".
2. The same test for a singles group.
3. A view model test: a Library single whose named feed has no title gives the artist name of the release.
4. A view model test: a group with a name key gives the artist name.
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: on Releases, "All", "Newest", download one single of a window group. The title of the group stays the same.

## Implementation Report

The group title uses the named feed of the group key.
When no member supplies a feed title, the first member supplies the artist name.
The view model tests cover the download change and the fallback names.
The primary session will do the visual walk.

## Operator Visual Check

1. Use `cargo build --bin hitit` in the HitIt directory.
2. Use `target/debug/hitit` in a desktop session with network access.
3. Open Releases, select All, and select Newest.
4. Find a window group with a single that is not in the Library.
5. Record the group title and download that single.
6. Examine the group title again. A changed title is incorrect.
7. Remove the downloaded single from the Library if you do not want to keep it.
