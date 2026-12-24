# Musicindex ADR 0162 Task 005: The Search Labels

Status: Implemented - 2026-12-24.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 005.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the search results, the field list and the saved searches comes from `src/assets/locales/en/search.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/search.ftl` | Searched `src/assets/locales/en/`: it has no file for search, and the first part of a key is the name of its file |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Library messages | reuse | `src/assets/locales/en/library.ftl` | A label with the same words and the same function has its key there |
| Item messages | reuse | `src/assets/locales/en/item.ftl` | A label with the same words and the same function has its key there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a key and a label | reuse | `src/view_models/publisher_page.rs` | `display_heading()` shows the label, and `heading` stays the English key |

## Scope

- `src/view_models/search_results/`: `saved_search.rs`, `saved_search_query.rs`, `saved_search_groups.rs`, `failure.rs`, `results.rs`, `rows.rs`, `tabs.rs`, `mod.rs`, `index_result_note.rs`, `index_detail.rs`, `search_run.rs`, `new_results.rs`, `empty_state.rs`.
- `src/view_models/`: `search_field_list.rs`, `search_field_values.rs`, `search_page.rs`.
- `src/app/`: `search_dispatch.rs`, `search_selection.rs`, `search_live.rs`, `saved_search_query_edit.rs`.
- `src/ui/shells/`: `search_result_rows.rs`, `search_results_inspector.rs`, `library/search_page_list.rs`.
- `src/library/saved_searches.rs`: its five error sentences. `src/library/app_impl.rs`: only "Saved search name".
- The users of `LibraryTrackRowVm::display_title()` in `src/library/downloads.rs`, `src/library/app_impl.rs`, `src/app/search_dispatch.rs` and `results.rs`.

## Special Cases

- A query stays as the person types it. Do not translate a field name, `in:library`, `in:index`, `kind:` or the text of an example query.
- The texts of the crate `musicindex-search` stay as they are. Packet 012 owns them. Report each location that shows one.
- The name of a saved search can go into the database. Find each value that HitIt stores, for example a default name or the text "Saved: {query}". A stored value stays the same in each language. Report each one.
- `tabs.rs` and `saved_search.rs`: a tab word or a scope word can also be a stored value, an ID or a compared text. Keep a type or a fixed English key for that use.
- `empty_state.rs`, `index_detail.rs`, `new_results.rs` and `results.rs` put a noun into a sentence. Write one message for each noun. Do not give a noun as a value to a message.
- `failure.rs`: translate the summary, the next step, the controls and their accessible names on the page. The text that "Copy report" copies stays in English (R-LANG-7). If one function gives the two texts, divide it.
- "Added {} track{}, downloaded {}" has two counts. Use complete messages with selectors.
- `search_field_list.rs` joins "Field {}, {}" and ", for example ". Write one message for each form.
- `display_title()` gives "Untitled" to a shown title and also to a job name. Find each user. If the text is only shown, use `page_title()`. If a code compares or stores the text, keep the English text there. If no code needs the English text, delete `display_title()` and give its name to `page_title()`.
- "Untitled Feed" in `results.rs` and in `src/library/app_impl.rs` has the same two uses. Examine it in the same way.
- "ContentList frame not found" has the key `item-feed-content-frame-missing`.

## Files To Change

- The files of the scope, `src/assets/locales/en/search.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or message type, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts, with one case for each noun.
- M4: the guards of task 001 pass.
- M5: the main session searches the scope for shown literals and finds none, other than those that the report names.
- M6: a test proves that the copied failure report has its English text.

A count of 1,000 or more now has a separator, for example "1,000". This change is correct (R-LANG-5). Report each existing assertion that it changes.

Checks, one Cargo run at a time:

```bash
cargo fmt -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked --lib
cargo test --offline --locked --test architecture_tests
```

Prose and comments use Simplified Technical English: `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.

## Report

Give each changed English text and each location where you stopped. Give each text that stays in the code, with its cause.

## Visual

- V1: the main session walks these screens on Xvfb: each result tab, the field list, a search with no result, and a saved search with its menu and its rename. The texts are the same as before.

## Result - 2026-12-24

- M1 to M4 and M6 are Green: 3,856 library tests, 437 guards, Clippy and the format check. No English text changed, other than the separator in a count of 1,000 or more.
- M5: the search found no shown literal in the scope. These texts stay: the copied failure report, the stored fallback "Untitled Feed" of a download, the names of saved searches, and each text of the crate `musicindex-search` (packet 012).
- The main session also moved two track counts and one accessible name of `src/application/queries/search.rs`. The search page shows them, and the counts had a plural made by hand.
- `display_title()` had no user that compares its text. Thus the packet deleted the English function and gave its name to `page_title()`.
- One guard changed its search text: `adr_0024_index_track_detail_uses_rich_track_view_path` now searches for the keys of "Source" and "ID".
- V1, agent walk on Xvfb: each result tab, the field list, a search with no result, and a saved search with its menu and its rename show the same words as before. No walk opened a failed search.
