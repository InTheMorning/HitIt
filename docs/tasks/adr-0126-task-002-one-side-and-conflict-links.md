# ADR 0126 Task 002: One-Side Links And Links That Disagree

## Status

Implemented - 2026-12-12. Operator visual checks V1 and V2 remain open.

## Goal

HitIt divides the links with no agreed role into the two cases of musicindex ADR 0132 items 83 and 84. A link with a role from one side only is the state "Role from the release". A link whose two sides give different roles does not count. A row of the artist group "Artists · role from the release" shows a hollow dot and the level words.

## Authority

[ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decisions 11.2, 11.3, 11.6, 11.7 and 11.8 own these rules. Its "Changed by" line of 2026-12-12 restates musicindex ADR 0132 items 83, 84 and 89, and musicindex ADR 0143 R-LINKSTATE-3. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end.

## Recorded Facts

Each fact is from HitIt `f4a35e0`, read on 2026-12-12 by the main session and a ChatGPT search.

- `PublisherPageVm::section_bucket` in `src/view_models/publisher_page.rs` (near line 1220) puts `RoleAgreement::OneSide`, `Conflict` and `Unknown(_)` in `SectionBucket::RoleNotConfirmed`. `playlist_bucket` (near line 1208) puts `Conflict` in `PlaylistBucket::RoleNotConfirmed`, and `OneSide` in `Confirmed`.
- `ROLE_NOT_CONFIRMED_HEADING` is `"Role not confirmed"` (near line 772). The page builds the section near line 1128. A row of that section has a `detail_line` from `stated_sides_text` (in `src/view_models/role_words.rs`, near line 216).
- `ReleaseDetailVm::named_feed_row` in `src/view_models/entity_detail.rs` (near line 1129) gives the label "Role not confirmed" and a stated-sides detail for `one_side` and `conflict`.
- Each Artists row is a `DestinationListRowVm` (`src/view_models/library.rs`, near line 1966). `type_tag()` (near line 2069) gives the word "Artist". `index_artist_row` in `src/view_models/artists_everything.rs` (near line 254) builds the row. The class `IndexArtistClass::UnverifiedArtist` puts a row in `ArtistGroup::Inferred` (`src/view_models/artist_groups.rs`, near line 100).
- `destination_row_second_line` in `src/ui/shells/library/destination_row_second_line.rs` draws the type with `TagBadge`. `TagBadge::hollow()` exists in `src/ui/composites/tag_badge.rs` (near line 305). The publisher page header uses it.
- The guard `adr_0085_feed_page_screen_reads_labels_from_view_model_only` in `tests/architecture_tests.rs` (near line 19217) forbids `"Role not confirmed"` in the shell.

## Change

1. Publisher page albums. Replace `SectionBucket::RoleNotConfirmed` with two buckets:
   - `OneSide` goes in a section with the heading "Role from the release".
   - `Conflict` and `Unknown(_)` go in a section with the heading "Links that disagree on the role".
   - The sequence of the sections is: "Albums and EPs", "Singles", each "As <roles>", "Role from the release", "Links that disagree on the role", "Claims".
   - The rows of the two sections keep the `detail_line` of `stated_sides_text`.
   - The section "Links that disagree on the role" has the note "The two feeds give different roles. These links do not count." Use the note field of a section if one exists.
   - If no section has a note field, add an optional note to the section view model. Draw it below the heading. The section "Artists on these releases" draws its note in the same way.
2. Publisher page playlists. `OneSide` stays in "Playlists". `Conflict` goes in "Links that disagree on the role", in the same section as the albums.
3. Release page. In `named_feed_row`:
   - `one_side` gives the label "Role from the release" with the stated-sides detail.
   - `conflict` gives the label "Disagrees on the role". Its detail is the stated-sides text, then `" \u{b7} the link does not count"`.
4. Artists rows:
   - A row of `ArtistGroup::Inferred` (class `UnverifiedArtist`) gets the type word `"Artist \u{b7} role from the release"` and a hollow dot.
   - Add a field such as `hollow: bool` to `RowTypeTag`. `destination_row_second_line` calls `TagBadge::hollow()` when the field is `true`.
   - Each other row keeps a filled dot and its word.
   - The accessible label of the row also gives "role from the release".
   - Apply the same rule to the Artists tab of the search results. Apply it to the tiles when they use the same row view model.
5. Delete `ROLE_NOT_CONFIRMED_HEADING` and `ROLE_NOT_CONFIRMED_LABEL` when no code uses them. Write each shown word as a constant in the view model. Write `·` as `\u{b7}`.
6. In the guard of `tests/architecture_tests.rs`, replace `"Role not confirmed"` with `"Links that disagree on the role"` and `"Disagrees on the role"`.
7. Change each comment and test that gives "Role not confirmed". A test name can stay.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Publisher page sections | extend | src/view_models/publisher_page.rs | One bucket becomes two buckets. |
| Release page named feed rows | extend | src/view_models/entity_detail.rs | The row label follows the agreement. |
| Destination row type tag | extend | src/view_models/library.rs | The tag gets a hollow flag. |
| Artist index rows | extend | src/view_models/artists_everything.rs | The inferred row gets the level words. |
| Row second line | extend | src/ui/shells/library/destination_row_second_line.rs | The badge reads the hollow flag. |
| Tag badge | reuse | src/ui/composites/tag_badge.rs | `TagBadge::hollow()` exists. |
| Stated sides text | reuse | src/view_models/role_words.rs | The detail line of the two sections. |
| Renderer word guard | extend | tests/architecture_tests.rs | The forbidden literals follow the new words. |

## Mechanical Criteria

1. A view model test: a publisher page with one `one_side` album and one `conflict` album gives the section "Role from the release" with the first, then the section "Links that disagree on the role" with the second. The second section has the note of Change item 1. Change the test `adr_0085_feed_page_sir_libre_records_sections_r85_8_03`: the conflict rows of Sir Libre Records are in "Links that disagree on the role".
2. A view model test: a `conflict` playlist goes in "Links that disagree on the role", and a `one_side` playlist goes in "Playlists".
3. A view model test: the release page gives the label "Role from the release" for a `one_side` named feed. It gives the label "Disagrees on the role" and a detail that ends with "· the link does not count" for a `conflict` named feed.
4. A view model test: the type tag of an `UnverifiedArtist` row has the word "Artist · role from the release" and `hollow` `true`. The type tag of a stated artist row has the word "Artist" and `hollow` `false`.
5. `grep -rn "Role not confirmed" src tests` gives no shown string.
6. The commit checks of `AGENTS.md` pass, with zero warnings.

## Visual Criteria

- V1: Music, Artists, scope All, in Dark and Light. Each row of the group "Artists · role from the release" shows a hollow dot and "Artist · role from the release", then its counts.
- V2: the page of Sir Libre Records, in Dark and Light. It shows "As label", "Links that disagree on the role" with its note, and "Claims".

## Implementation Report

- Publisher sections divide one-side links from links that disagree. Links that disagree share one section across albums and playlists.
- The section for links that disagree uses the existing section note field and renderer.
- Release rows give different labels for one-side links and links that disagree. Their text tells when a link does not count.
- Inferred Artists rows and search rows use the hollow type dot and the level words. A tile keeps its text line with no dot. It shows the level words from the same type tag.
- Tests cover the section sequence, notes, playlist buckets, release labels, artist type tags, accessibility labels and the tile text.
- `cargo check`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`: Green.
- `cargo test`: Green (3,650 unit tests, 426 architecture tests and one version test).
- `cargo build --bin hitit` after the tests: Green.
- The agent inspected screenshots on Xvfb `:77`, with scratch configuration, data, cache and music folders.
- V1 agent inspection: Green in Dark at 2026-12-12 18:06:40 UTC and Light at 2026-12-12 18:08:50 UTC.
  The inferred rows show hollow dots, level words and counts. Stated rows keep filled dots.
- The Artists search tab shows hollow dots and level words for the two Haleen feeds.
  The Dark screenshot was recorded at 2026-12-12 18:08:11 UTC.
- V2 agent inspection: Green in Dark at 2026-12-12 18:07:47 UTC and Light at 2026-12-12 18:09:31 UTC.
  Sir Libre Records shows the label section, the links that disagree with their note, and Claims, in the required sequence.
- Agent choice of the main session: the run also drew a dot badge on the Artists tiles. The task did not ask for a new tile layout, so the main session removed that change. The tiles keep their earlier text line.
- The main session walked V1 and V2 on Xvfb with live data, in Dark and Light, after that correction. Both passed. The release page of "Face Pale" shows "Disagrees on the role: Sir Libre Records" and a detail that ends with "the link does not count".
- The agent inspection closes no operator gate. V1 and V2 remain open.

## Operator visual check

A desktop session and access to `api.musicindex.org` are necessary. No audio hardware is necessary.
These checks use an empty scratch Library.

1. Open a terminal in the repository. Prepare the scratch folders:

   ```bash
   check_root=$(mktemp -d -t hitit-0126-002.XXXXXX)
   mkdir -p "$check_root/config/hitit" "$check_root/data" "$check_root/cache" "$check_root/music"
   cat > "$check_root/config/hitit/config.toml" <<EOF
   music_dir = "$check_root/music"
   db_path = "$check_root/data/hitit.sqlite"
   musicindex_endpoint = "https://api.musicindex.org"
   theme_profile = "dark"
   EOF
   ```

2. Compile HitIt. Open HitIt:

   ```bash
   cargo build --bin hitit
   XDG_CONFIG_HOME="$check_root/config" XDG_DATA_HOME="$check_root/data" XDG_CACHE_HOME="$check_root/cache" target/debug/hitit
   ```

3. For V1, open Artists and select All. Examine the group "Artists · role from the release".
   Each row must show a hollow dot and "Artist · role from the release" before its counts.
   A filled dot or missing level words in this group is incorrect.
   Select Tiles. The inferred tiles must show the words "Artist · role from the release".
4. Search for Sir Libre Records. Open its feed page for V2.
   Examine "As label", "Links that disagree on the role" and "Claims", in that sequence.
   The note must read: "The two feeds give different roles. These links do not count."
   Missing sections, a missing note or an incorrect sequence is incorrect.
5. Close HitIt. Change `theme_profile = "dark"` to `theme_profile = "light"` in the scratch configuration.
   Open HitIt with the command in step 2. Repeat steps 3 and 4.
6. Close HitIt. Remove the scratch folders:

   ```bash
   rm -rf -- "$check_root"
   ```
