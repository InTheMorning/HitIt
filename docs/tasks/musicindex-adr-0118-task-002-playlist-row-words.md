# Musicindex ADR 0118 Task 002: The Words Of A Playlist Row In The Search Results

## Status

Implemented - 2026-12-05. Mechanical checks M1 to M5 are Green. Operator check V1 remains open.

Operator choice: none. The main session renamed the builder from `as_playlist()` to `playlist_row()`, because Clippy reads an `as_` method as a cheap reference conversion.

## Goal

In the search results, a `musicL` feed row shows "Playlist", not a release kind. The row has no track count and no download state. Today the UpBeats row shows "Album · Unknown Artist · 0 tracks" and the download icon.

## Authority

[ADR 0116](../adr/archive/0116-the-music-shell-pages-lists-and-search.md) Decision 25 makes `kind:playlist` find `musicL` feeds. Musicindex ADR 0119 lets HitIt select its own row text. The orchestrator session sent this choice on 2026-12-05: HitIt uses the words of the website (musicindex `search.html`), "Playlist · {artist}", or "Playlist" when `release_artist_source` is `placeholder`. No HitIt record gives other words.

Operator choice: none. This is a defect correction. No ADR is necessary.

The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. If a step needs a decision that this file does not give, the implementer stops and reports. Do not change a file in a different repository. Do not change `src/assets/tokens.json`. Do not change a file in `docs/`.

## Recorded Facts

Each fact is from HitIt `b062bd6`, read by the main session on 2026-12-05.

- `index_feed_result_display` in `src/application/queries/search.rs` near line 950 builds the row of an Index feed hit. It already gives the row id `index-playlist:{guid}` when `hit.medium` is `musicL`. It calls `with_release_key` with `ReleaseKind::resolve(None, track_count)`, and the secondary parts are `release_artist` and the track count.
- `SearchResult` in `src/api.rs` near line 58 has `medium` and `release_artist_source`. The live UpBeats hit gives `release_artist` "Unknown Artist", `release_artist_source` "placeholder", `episode_count` 0.
- `FeedResultDisplay` is in `src/view_models/search_results/results.rs` near line 140. `release_row_vm` in `src/view_models/search_results/rows.rs` near line 255 gives the type tag (`RowTypeTag`, Subtitle placement) or the badge (`SearchRowBadge::Release`, Badge placement on a saved search page), and the download state.
- `RowTypeKind::Playlist` exists in `src/view_models/library.rs` near line 2013. `SearchRowBadge` is in `rows.rs` near line 109. The renderer maps each badge to an `EntityKind` in `src/ui/shells/search_result_rows.rs` near line 313. `EntityKind::Playlist` exists.
- `ArtistResultDisplay` already has a `playlist_feed` flag (`results.rs` near line 52). That flag is for the Artists tab and does not change here.

## Required Changes

1. **The flag.** Add `playlist: bool` to `FeedResultDisplay`, with a builder `playlist_row()`. `new` sets `false`.
2. **The row of a `musicL` hit.** In `index_feed_result_display`, when `hit.medium` is `musicL`:
   - Call `playlist_row()`. Do not call `with_release_key`. A playlist is not a release. It has no release key, no checkbox and no Library match.
   - The accessibility label is `Playlist: {label}`.
   - The secondary parts are only `release_artist`, and only when it is not empty and `release_artist_source` is not `placeholder`. No track count.
   - Keep the thumbnail and the row id. Do not call `with_artist_text`.
   - A feed hit with another medium does not change.
3. **The row view model.** In `release_row_vm`, for a playlist row:
   - Subtitle placement: the type tag is `RowTypeTag { kind: RowTypeKind::Playlist, word: "Playlist" }`.
   - Badge placement: add `SearchRowBadge::Playlist` with the label "Playlist". Map it to `EntityKind::Playlist` in `search_result_rows.rs`.
   - The download state is `None`.
   - Put the word "Playlist" in one const in the view model. The renderer does not write it.
4. **Tests.** Add tests in the existing test modules:
   - A `musicL` hit with `release_artist_source` `placeholder` gives a row with the type word "Playlist", the second line empty after the word, no key and no download state.
   - A `musicL` hit with a real artist gives the parts `[artist]` and no track count.
   - The Badge placement of a playlist row gives `SearchRowBadge::Playlist` with the label "Playlist".
   - A feed hit with no `medium` keeps its release kind, its key and its track count.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Feed result display | extend | src/view_models/search_results/results.rs | It gets the playlist flag. |
| Index feed row builder | extend | src/application/queries/search.rs | It builds the playlist row from the hit. |
| Search release row view model | extend | src/view_models/search_results/rows.rs | It gives the playlist type tag and badge. |
| Search row badge renderer | extend | src/ui/shells/search_result_rows.rs | It maps the playlist badge to its entity kind. |
| Row type tag | reuse | src/view_models/library.rs | `RowTypeKind::Playlist` already exists. |

## Acceptance Criteria

Mechanical:

- M1: the view model of a `musicL` hit with the source `placeholder` gives the type word "Playlist", no secondary text, no key and no download state.
- M2: the view model of a `musicL` hit with a real artist gives the second line with that artist only.
- M3: the Badge placement gives `SearchRowBadge::Playlist`, and its label is "Playlist".
- M4: a feed hit with no `medium` gives the same row as before.
- M5: the commit checks of AGENTS.md pass.

Visual (the main session and the operator judge these):

- V1: in the search results of `kind:playlist upbeats`, the UpBeats row shows the playlist dot and "Playlist", with no artist, no track count and no download icon. A click opens the playlist page.

## Test Commands

- `cargo test --lib search`
- `cargo test --test architecture_tests`
- `cargo test`
- `cargo fmt -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo build --bin hitit`

## Report

Give the files changed and the method of each change. Give each test that you added. A delegate does not commit. Write the report in Simplified Technical English (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).
