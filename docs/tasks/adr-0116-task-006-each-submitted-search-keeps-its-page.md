# ADR 0116 Task 006: Each Submitted Search Keeps Its Page

## Status

Ready - 2026-12-11. It corrects open point 5 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md), which is check V4 of [ADR 0084 task 030](adr-0084-task-030-music-open-defects.md).

Operator choice, 2026-12-11: each search that the curator submits gets its own history entry. A run while the curator types adds no entry. This reads ADR 0116 Decision 24, "Enter, or a click on a result, keeps the page in the stack". It replaces the line "Enter on the mounted search page replaces its text in place" of [ADR 0087 task 003](adr-0087-task-003-live-results.md).

## Goal

Back after a second submitted search shows the first search.

## Authority

[ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) Decisions 12 and 24. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `9fe13d0`, read or seen on 2026-12-11 by the main session.

- Steps: search "deathdreams" with Enter, search "ledbetter" with Enter, Back. Artists shows, the page before the first search.
- `WorkspaceNav::replace_active_search_or_push` (`src/view_models/workspace/nav.rs`) replaces a current `Search` page in each case. `src/view_models/workspace/mod.rs` calls it for Enter and for a live run.
- The tests near lines 1024, 1529 and 1569 of `src/view_models/workspace/tests.rs` use it.

## Change

1. A `Search` location records whether the curator submitted it: Enter, or a click on a result.
2. A live run on a submitted `Search` page with a different text starts a new entry. Each later live run replaces the text of that new entry, as today.
3. Enter on a `Search` page that is not submitted replaces its text and marks it submitted. Enter with the same text as a submitted page adds no entry.
4. A live run on a page that is not submitted replaces its text, as today.
5. Back and Forward keep the toolbar text of each entry, as packet 030 gives today.
6. Documents in the same change: the status and the report of this file, and the D5 line and the navigation rule of ADR 0087 task 003. Also change the line of packet 030 in section 2 of the pending human checks.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Navigation stack | extend | src/view_models/workspace/nav.rs | The search entry records the submit. |
| Search open | extend | src/view_models/workspace/mod.rs | It tells a submit from a live run. |

## Mechanical Criteria

1. A test: Enter "a", Enter "b", Back gives the search "a". Forward gives "b".
2. A test: type "a" with no Enter, then type "ab". The history has one search entry.
3. A test: Enter "a", then a live run "b", then a live run "bc", Back. The search "a" shows.
4. A test: Enter "a", then Enter "a". The history has one search entry.
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: search "haleen" with Enter, then "survival guide" with Enter. Push Back. The field reads "haleen", and the list shows its results. Push Forward. The field reads "survival guide".
- V2: type "hal" and stop, then type "een" and stop. Push Back. The page before the search shows.
