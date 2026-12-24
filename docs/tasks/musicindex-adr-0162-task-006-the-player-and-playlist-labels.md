# Musicindex ADR 0162 Task 006: The Player And Playlist Labels

Status: Implemented - 2026-12-24.

- Owner: musicindex ADR 0162 R-LANG-1, R-LANG-2, R-LANG-4 and R-LANG-7 (musicindex commit `6289a45`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 006.
- Rules: the section "Area Rules" of [task 002](musicindex-adr-0162-task-002-the-shell-labels.md#area-rules).

## Goal

Each shown text of the player, the playlists, the Live page, the RSS check and the download queue comes from `src/assets/locales/en/playlist.ftl`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Label module | extend | `src/localization.rs` | `label` and `message` give each text. The list `ENGLISH_FILES` gets the new file |
| English file of the area | new | `src/assets/locales/en/playlist.ftl` | Searched `src/assets/locales/en/`: it has no file for the player and the playlists, and the first part of a key is the name of its file |
| Shell messages | reuse | `src/assets/locales/en/shell.ftl` | A label with the same words and the same function has its key there |
| Library messages | reuse | `src/assets/locales/en/library.ftl` | A label with the same words and the same function has its key there |
| Item messages | reuse | `src/assets/locales/en/item.ftl` | A label with the same words and the same function has its key there |
| Search messages | reuse | `src/assets/locales/en/search.ftl` | A label with the same words and the same function has its key there |
| Key guards | reuse | `tests/architecture_tests.rs` | The `adr_0162_*` guards of task 001 check each key |
| Example of a stored text and a shown text | reuse | `src/view_models/search_results/failure.rs` | It keeps the English report apart from the shown text |

## Scope

Run 1, the RSS check and the downloads:

- `src/view_models/playlist_rss_check.rs` and `src/runtime/playlist_rss_check.rs`.
- `src/library/downloads.rs` and `src/library/download_queue.rs`.
- `src/application/commands/playlist.rs`: only the sentence "The RSS check actor stopped, or it has too many waiting requests. Try again."

Run 2, the player, the playlists and the Live page:

- `src/view_models/`: `queue_now_playing.rs`, `public_playlists.rs`, `playlist_curators.rs`, `playlist_curation.rs`, `live_page.rs`.
- `src/app/playback_bar.rs`.
- `src/ui/shells/`: `queue_now_playing.rs`, `playlist.rs`, `library/public_playlists.rs`.
- `src/public_playlist_copy.rs`: only "Playlist name cannot be empty", if a view shows it.

## Special Cases

- The RSS check stores the result sentence of a feed in the column `rss_check_feed_results.message`. That sentence stays in English, because a stored value is the same in each language. The view shows it as a named value of a message. Follow each sentence of `src/runtime/playlist_rss_check.rs` to its destination: translate it only if no path stores it. Report the two lists.
- `failure_words` gives texts to the status bar event list. Find out if HitIt stores or compares that text. If it does neither, translate it.
- `failed_result` and `row` add " HTTP {status}." to a sentence, and the fallback "the feed host" goes into a sentence. Write one complete message for each form. Use a selector when the host or the status is absent.
- "{count} RSS {} … older data for {feeds} {}" and the lines with "{total} {}" have a noun and a count. Use complete messages with selectors. "Documents received: {}. Not modified: {}. Failed: {}. Not checked: {}." stays one message.
- The names of the compared fields in `src/view_models/playlist_rss_check.rs` ("Title", "Artwork", "Payment routes") are labels here. Make sure that no code compares or stores them. If a code does, keep the English key and translate only the shown text.
- A value from RSS stays as it is. "no value", "Yes" and "No" are labels.
- A sentence of `download_queue.rs` and `downloads.rs` that a view shows is a message. A text in lower case after a colon or in an error chain is a cause, and it stays in English.
- "Untitled release", "Untitled track", "Untitled playlist", "Untitled item" and "Untitled live item" can go into the database, a job identity or a comparison. Keep the English text in those uses, and translate the shown text.
- `public_playlists.rs` gives a default name for the copy of a playlist. The person can store it. The default name comes from the feed title. If the title is absent, the stored name is the shown default, as before in the language of the labels. Report the location.
- "{}, claim" uses the link state words of musicindex ADR 0143. Reuse the key that `library.ftl` or `item.ftl` has for them.
- `live_page.rs` has three forms of a start and an end. Keep three messages. The date stays a named value (packet 014).
- Command text of `CommandOutcome`, for example "Downloaded track", stays in English if no view shows it.

## Files To Change

- The files of the scope, `src/assets/locales/en/playlist.ftl`, `src/localization.rs` (only `ENGLISH_FILES`) and their unit tests.
- A caller of a changed `const`, `const fn` or message type, only for the type change.
- `tests/architecture_tests.rs`, only when a guard searches for a text that moved. Keep the meaning of the guard, and report it.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: each existing test of the scope passes with the same English text, except for the reported changes.
- M2: the tests give the full text of each message with a count, for 1 and 2, and for 0 when the code can give 0.
- M3: the tests give the full text of each message that replaces joined parts, with one case for each form.
- M4: the guards of task 001 pass.
- M5: the main session searches the scope for shown literals and finds none, other than those that the report names.
- M6, run 1: a test proves that the stored result sentence of the RSS check has its English text.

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

- V1, run 1: the main session walks a playlist page with "Check RSS" and its report on Xvfb. The texts are the same as before.
- V2, run 2: the main session walks the Show cue with the player, Public playlists with the copy form, and the Live page on Xvfb. The texts are the same as before.

## Result Of Run 1

Run 1 is implemented.

Changed English texts:

- A wait of one second is "1 second" in the report of a stopped host.
- For one feed, the RSS check says "1 of 1 feed has a result". Before, it said "have".
- A count of 1,000 or more has a separator.

Texts that stay in English, with their cause:

- The result sentences of `src/runtime/playlist_rss_check.rs` that the database stores. The report shows each one as a named value. Open point 3 of the plan owns their translation.
- The causes after "Database:" and the causes that start in lower case in `src/library/downloads.rs`.
- "Downloaded track", because the download queue does not show it.
- The session key "Playlist RSS check". The maintenance report can show it. The maintenance texts are not in this packet.

The status bar also showed the constant "Untitled release" as the name of a download. `index_release_title` in `src/view_models/releases_everything.rs` now gives the label, and the constant is deleted.

The checks are Green: 3,866 library tests and 437 guards. The main session walked V1 on 2026-12-24: the playlist page, "Check RSS", the report of a failed feed and the status bar line. The walk had no received document and no changed value. The tests cover those forms.

## Result Of Run 2

Run 2 is implemented.

Changed English texts: a count of 1,000 or more has a separator, and the item number 1,000 of a public playlist is "1,000".

Texts that stay in English, with their cause:

- The role words, the word "Feed" of a curator badge and the count "4 playlists" come from the crate `musicindex-publisher`. Packet 012 owns them.
- "No sound is selected. Select a player in Settings, Audio." and the two texts that refuse the test sound come from `src/view_models/audio_setup.rs`. Packet 009 owns them.
- "Select a playlist for your show." is in `src/view_models/show.rs`. Packet 007 owns it.
- "append copied track" and "database lock poisoned" are causes.
- The message of a playback command stays in English for the command result. `playback_command_status` in `src/app/playback_bar.rs` gives the shown text.

The checks are Green: 3,875 library tests and 437 guards. The main session walked V2 on 2026-12-24: the Show cue with the player bar, Public playlists, a public playlist page, the form "Copy to My Playlists" and the Live page. No show was live. The tests cover the rows of the Live page.
