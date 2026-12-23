# ADR 0126 Task 001: The Link States Use The Shared Words

## Status

Implemented - 2026-12-12. Visual criterion V1 remains open.

## Goal

HitIt shows the words of musicindex ADR 0143 for a link state. A playlist in "Other playlists" with a one-way link shows "(claim)", not "(unverified link)".

## Authority

[ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decisions 11 and 26 own the words of the item pages and of Public playlists in HitIt. They restate musicindex ADR 0143 R-LINKSTATE-2 (musicindex commits `1c10054` and `e074914`) and musicindex ADR 0081 R-CURATOR-5 item 3. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end.

## Recorded Facts

Each fact is from HitIt `60be33d`, read on 2026-12-12 by the main session.

- `UNVERIFIED_LINK_NOTE` is `"(unverified link)"` in `src/view_models/playlist_curators.rs` (line 29). `src/view_models/public_playlists.rs` (near line 186) adds `", unverified link"` to the accessible label.
- `UNVERIFIED_ARTIST_NOTE` is `"Unverified artist"` in `src/view_models/entity_detail.rs` (line 1039) and in `src/view_models/track_detail.rs` (line 451). `entity_detail.rs` (near line 1070) gives the accessible label "Open the artist page of {artist}, unverified artist".
- `UNVERIFIED_ARTIST_LABEL` is `"Unverified artist"` in `src/view_models/publisher_page.rs` (line 587).
- `listed_only_heading` in `src/view_models/publisher_page.rs` (near line 1210) gives "Listed by {title} only", or "Listed by this feed only" with `LISTED_ONLY_FALLBACK_NAME`.
- `ArtistGroup::heading` in `src/view_models/artist_groups.rs` (line 57) gives "Inferred artists".
- The guard `adr_0085_feed_page_screen_reads_labels_from_view_model_only` in `tests/architecture_tests.rs` (near line 19233) forbids the literals `"Listed by "` and `"Unverified artist"` in `src/ui/shells/publisher.rs`.

## Change

| State of musicindex ADR 0143 | Words before | New words |
| --- | --- | --- |
| 2, role from the release | "Unverified artist" (note and level label) | "Artist · role from the release" |
| 2, role from the release | accessible text "unverified artist" | "artist, role from the release" |
| 2, role from the release | group heading "Inferred artists" | "Artists · role from the release" |
| 3, claim | note "(unverified link)" | "(claim)" |
| 3, claim | accessible text ", unverified link" | ", claim" |
| 3, claim | publisher page section "Listed by {title} only" | "Claims" |

1. Write `·` as `\u{b7}` with one space on each side, as `ArtistGroupHeadingVm::new` does.
2. Rename the constants to the new state: `CLAIM_NOTE`, `ROLE_FROM_RELEASE_NOTE`, `ROLE_FROM_RELEASE_LABEL` and `CLAIMS_HEADING`. Delete `listed_only_heading` and `LISTED_ONLY_FALLBACK_NAME` when no code uses them.
3. Keep the enum variants, the element ids and the slugs (`inferred`, `ListedOnly`, `UnverifiedArtist`). They are not shown.
4. Keep "Role not confirmed" and "Stated artists" with no change. musicindex ADR 0143 does not name them.
5. Keep the dots that HitIt shows now. A hollow dot stays hollow. Add no new marker.
6. In the guard of `tests/architecture_tests.rs`, replace `"Listed by "` with `"Claims"` and `"Unverified artist"` with `"role from the release"`.
7. Change each comment and test that gives an old word. A test name can stay.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Playlist claim note | extend | src/view_models/playlist_curators.rs | The note changes its words. |
| Public playlists row | extend | src/view_models/public_playlists.rs | The accessible label changes its words. |
| Entity page link note | extend | src/view_models/entity_detail.rs | The note changes its words. |
| Track page link note | extend | src/view_models/track_detail.rs | The note changes its words. |
| Publisher page sections and level | extend | src/view_models/publisher_page.rs | The level label and one heading change. |
| Artist groups | extend | src/view_models/artist_groups.rs | One heading changes. |
| Renderer word guard | extend | tests/architecture_tests.rs | The forbidden literals follow the new words. |

## Mechanical Criteria

1. A view model test: a playlist in "Other playlists" with a one-way link gives the secondary text "(claim)" and an accessible label that ends with ", claim".
2. A view model test: a link with no agreed role gives the note "Artist · role from the release" on the entity page and on the track page.
3. A view model test: a publisher page with a one-way link gives a section with the heading "Claims".
4. A view model test: the group heading of `ArtistGroup::Inferred` is "Artists · role from the release", and with a count it is "Artists · role from the release · 1,773".
5. `grep -rn "nverified artist\|nverified link\|Inferred artists\|Listed by" src tests` gives no shown string. A variant name, a slug or a fixture name can stay.
6. The commit checks of `AGENTS.md` pass, with zero warnings.

## Visual Criteria

- V1: Music, Public playlists, in Dark and Light. A row of "Other playlists" with a one-way link shows "(claim)" in the muted text color.
- V2: an artist page with no agreed role, in Dark and Light. The header shows "Artist · role from the release" next to the hollow dot.
- V3: Music, Artists, scope All. The second group has the heading "Artists · role from the release".

## Implementation Report

- The view models use the words of musicindex ADR 0143: "(claim)", "Claims", "Artist · role from the release" and "Artists · role from the release".
- The accessible label of a claim row ends with ", claim".
- The architecture guard of ADR 0116 now forbids the new words in the shell modules.
- The gate passed: 3648 unit tests, 426 architecture tests, Clippy with `-D warnings`, `cargo fmt --check`, the ADR link check and `cargo build --bin hitit`.
- The agent walked the screens on Xvfb with live data, in Dark and Light:
  - V2 passed on the page of ".Alexander William.". The header has the hollow dot, and the Confirmation row shows "Artist · role from the release". The release page shows the same note after the artist link.
  - V3 passed. The second group of Music, Artists, scope All, has the heading "Artists · role from the release".
  - The page of Sir Libre Records shows the section "Claims".
- V1 is open. No public playlist on api.musicindex.org has a one-way link, so no live row shows "(claim)". A unit test covers the view model.
- These items are outside this task and are not changed:
  - The rows of the group "Artists · role from the release" show a filled dot. R-LINKSTATE-3 gives a hollow dot for state 2.
  - The "(claim)" row of Public playlists shows the word but no hollow dot.
  - The section "Role not confirmed" keeps its words. ADR 0143 does not name that state.
