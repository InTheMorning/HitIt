# Musicindex ADR 0162 Task 004: The Item Page Labels

Status: Implemented - 2026-12-24.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 004.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the release, track, artist, publisher and payment pages comes from `src/assets/locales/en/item.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/item.ftl` | Searched `src/assets/locales/en/`: it has no file for the item pages, and the first part of a key is the name of its file |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Library messages | reuse | `src/assets/locales/en/library.ftl` | A label with the same words and the same function has its key there |
| Message tone | extend | `src/view_models/mod.rs` | `ActionStatusMessageDisplay` gets its tone from a type, not from a word |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a converted view model | reuse | `src/view_models/library.rs` | It shows the status with a type and the division of a key and a label |

## Run 1: Track, Details And Payments

- `src/view_models/`: `entity_detail.rs` (69), `track_detail.rs` (44), `track_page.rs` (8), `value_routes.rs` (19), `musicbrainz_panel.rs` (2), `feed.rs` (4).
- `src/ui/composites/`: `track_detail_surface.rs`, `identity_action.rs`, `inspect_sources_sheet.rs`, `musicbrainz_panel.rs`, `playlist_popover.rs`.
- `src/ui/shells/`: `track_page.rs`, `library/track_detail_value_routes.rs`, `library/track_detail_metadata.rs`.
- The message of the track action (see "The Tone Of A Message").

## Run 2: Release, Feed And Name Pages

- `src/view_models/`: `publisher_page.rs` (38), `release_page.rs` (34), `name_level_page.rs` (15), `album_page.rs` (12), `detail_selection.rs` (5), `role_words.rs` (3).
- `src/ui/composites/tag_badge.rs` (17), `src/ui/shells/release_page.rs` (6), `src/app/publisher_dispatch.rs` (3).
- The shown labels of `src/library/app_impl.rs`. The count script put this file in the service layer, so no packet had it. Examine "Recent music unavailable", "Untitled Feed", "Playlist", "Release", "the release has no tracks.", "the track is no longer stored.", "Create a new playlist", "Back to playlist choices" and "Create playlist and add the selection". Move each text that a person sees and that no code compares or stores. "Saved search name" belongs to packet 005.

## The Tone Of A Message

`ActionStatusMessageDisplay::subscription` searches the text for the word "error" and then selects the danger color. A French text can have no such word. Give the message of the track action a type with a text and an error state. Then `subscription_error_message` in `src/view_models/library.rs` can use complete messages, one for the download and one for the removal. The queue word and the busy text are neutral. Change `subscription_message` in `src/library.rs`, `src/library/app_impl.rs` and `src/view_models/track_page.rs` for this type.

"Downloaded track" and "Removed track" come from the application commands. Show a label for each of these two results at the location that fills `subscription_message`. The command text stays in English.

## Special Cases

- A heading of `publisher_page.rs` is a shown text and also a key that the code compares, for example `heading == Self::CONFLICT_HEADING`. Search all users of each heading constant, also in `release_section_order.rs`, `detail_selection.rs`, `release_section_list.rs` and element IDs. Compare a type or a fixed English key, and show the label.
- `UNKNOWN_ARTIST` and `UNKNOWN_ALBUM` in `track_detail.rs`: one caller compares the result of `display_artist()` with the constant. Use an optional name for the comparison and `unknown_artist_label()` for the shown text.
- "Untitled" in `display_title()`: find each sort, comparison, tag and job name first. If the text is also stored or compared, keep the English text there.
- `ReleaseKind::noun()` in a sentence, for example "Download {}": write one message for each kind. Do not give a noun as a value to a message.
- The nine role words of `KnownRole::screen_word()`, `ReleaseKind::label()` and the date and payment texts of musicindex-lib wait for packet 012. Do not copy them. Give them as a named value where a sentence contains one, and report the location.
- "As {}" in `publisher_page.rs` and the list with "and" in `role_words.rs` use these lib words. Keep `role_list_text` in English, and report it.
- "The fees to {} and {last} come out of the payment" joins a list. Write one message for one name and one message for the list. The list of names is a value. Fluent has no list form, so the word between the last two names gets its own message with the two parts as values.
- `TagBadgeKind::label()` words that have the same function as a Library row word use the key of `library.ftl`.
- `src/metadata.rs`, `src/view_models/metadata.rs` and `src/view_models/track_metadata_grid.rs` belong to packet 010. Do not change them.
- A metadata row name such as "Duration" or "Description" can be a key of a different module. Search its comparisons before you move it.
- Do not change the date and time code. A formatted date is a value.

## Files To Change

- The files of the run, `src/assets/locales/en/item.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or message type, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts.
- M4: the guards of task 001 pass.
- M5: the main session searches the scope for shown literals and finds none, other than those that the report names.
- M6: a test gives an error message that does not contain the word "error", and the display has the danger tone. A neutral message that contains "error" has the neutral tone.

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

Give each changed English text, each text that stays in the code with its reason, and each location where you stopped.

## Visual

- V1: the main session walks a release page, a track page with its menu and its payments, an artist page and a name page on Xvfb. The texts are the same as before.

## Result Of Run 1 - 2026-12-24

- M1 to M4 and M6 are Green: 3,844 library tests, 437 guards, Clippy and the format check. No English text changed, other than the separator in a count of 1,000 or more.
- M5: the search found no shown literal in the files of run 1. These English texts stay as keys: "Not in the index yet" (action payload), "Unknown", "Contributor" and "Credit" (element IDs and comparisons), "Unknown Artist" (comparison), "Untitled" (job names, packet 005) and "Downloaded track" (command text).
- One guard changed its search text: `local_track_pubdate_and_explicit_projection_path_is_guarded` now searches for the two "Explicit" keys.
- V1, agent walk on Xvfb: the release page, the Library and index track pages, the track menu, the Inspect Sources sheet with "Compare ID3", and the payments show the same words as before. The artist page and the name page belong to run 2.

## Result Of Run 2 - 2026-12-24

- M1 to M4 are Green: 3,849 library tests, 437 guards, Clippy and the format check. No English text changed, other than the separator in a count of 1,000 or more.
- M5: the search found no shown literal in the files of run 2. These English texts stay: the section headings of `publisher_page.rs` (sort keys and element IDs) and the list with "and" in `role_words.rs` (packet 012). `display_heading()` shows the label of a section.
- The main session corrected the heading "Matched by name" on the singles and window group pages, which showed the key. It also moved three messages of `src/library/app_impl.rs`.
- "Untitled Feed" in `src/library/app_impl.rs` is a page title and a job name. Packet 005 divides the two uses.
- Two guards changed their search text: `playlist_reorder_display_contract_uses_drag_handle_and_menu_fallbacks` and `adr_0062_music_default_content_reuses_recent_feeds_pager`.
- V1, agent walk on Xvfb: the release page with its menu, two artist pages and a name page show the same words as before. No walk opened a group page with the heading "Matched by name".
