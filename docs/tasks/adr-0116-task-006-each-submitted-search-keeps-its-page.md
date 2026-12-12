# ADR 0116 Task 006: Each Submitted Search Keeps Its Page

## Status

Implemented - 2026-12-11. Visual checks V1 and V2 are open. The agent did not start the app, as instructed.

It corrects open point 5 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md), which is check V4 of [ADR 0084 task 030](adr-0084-task-030-music-open-defects.md).

Operator choice, 2026-12-11: each search that the curator submits gets its own history entry. A run while the curator types adds no entry. This reads ADR 0116 Decision 24, "Enter, or a click on a result, keeps the page in the stack". It replaces the line "Enter on the mounted search page replaces its text in place" of [ADR 0087 task 003](adr-0087-task-003-live-results.md).

## Goal

Back after a second submitted search shows the first search.

## Authority

[ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decisions 12 and 24. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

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

## Implementation Report - 2026-12-11

The navigation stack records a submit flag when Enter or a result click keeps a search page.
A different query after a submitted search starts a new history entry.
Live runs replace the new entry until the curator submits it.
Enter with the same text keeps the entry and its location memory.
Back and Forward use the existing toolbar text restore path.

The change extends the navigation stack and search open components listed in this packet.
The existing search run trigger supplies the submit flag to the workspace model.
A retry runs without a new submit.
No new component was necessary.
The search of HitIt and `~/build/musicindex-lib/search` found the existing owners before the changes.

Seven regression tests cover submitted searches, live runs, successive Enter presses, toolbar text, result clicks, and history branches.
The existing workspace tests identify live runs explicitly.
The architecture guards check the updated workspace call and the existing search run trigger.

The ADR 0087 task 003 navigation rule and D5 give the submitted search behavior.
Section 2 of the pending human checks lists V1 and V2 as open.
The [plan](../plans/broadcast-chain-delivery-order.md) also records the open visual gate.

### Verification

- `cargo fmt --check`: Green.
- `cargo check`: Green.
- `cargo clippy --all-targets -- -D warnings`: Green.
- `cargo test --lib view_models::workspace::tests`: Green, 73 tests.
- `cargo test --lib adr_0087_live_results_`: Green, 18 tests.
- `cargo test --test architecture_tests`: Green, 423 tests.
- `cargo build --bin hitit`: Green, after the tests.

The first workspace test execution found four incorrect initial page expectations in the new tests.
The tests expected Search, but the default layout starts on Releases.
Each new test selects its initial page explicitly. The next execution was Green.

The shared STE checker examined each changed document.
Its reports include unchanged prose and Enter key names.
The Enter key names are necessary technical names.

## Operator visual check

V1 and V2 are open. The agent did not start the app, as instructed.
These checks need a Linux desktop session and a reachable MusicIndex service.

1. From the repository directory, run `cargo build --bin hitit` in a desktop terminal.
2. Start `target/debug/hitit`.
3. Open Artists. Type `haleen` in the search field and press Enter.
4. Type `survival guide` in the search field and press Enter.
5. Push Back. The field must read `haleen`, and the list must show its results.
6. Push Forward. The field must read `survival guide`, and the list must show its results.
7. Open Artists. Type `hal` in the search field and wait for results.
8. Add `een` and wait for results. Push Back. Artists must show without an earlier typed search page.
9. Close HitIt after the checks. These checks require no download or Library change.

An incorrect query, incorrect results, or an earlier typed query fails the applicable check.
